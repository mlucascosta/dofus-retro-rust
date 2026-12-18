//! Writing the player state to the store (`ESPECIFICACOES/49-gravacao.md`). Every action of a player that changes
//! something calls [`save`] once: the characters (with the quest book), their jobs, the bags, the bank and the known
//! zaaps go to the store in
//! ONE write transaction, so a crash never leaves half of an action.

use crate::bank::BankKamas;
use crate::characters::Characters;
use crate::gather::JobBook;
use crate::inventories::Inventories;
use crate::quests::QuestBooks;
use crate::session::{Places, World};
use crate::zaaps::KnownZaaps;
use retro_protocol::ids::CharacterId;
use std::collections::HashMap;
use std::sync::Arc;
use store::{Players, Store};

/// The store the player state is written to; empty for state kept in memory only (tests).
#[derive(Debug, Clone, Default)]
pub struct StoreHandle(Option<Arc<Store>>);

impl StoreHandle {
    pub fn new(store: Arc<Store>) -> Self {
        StoreHandle(Some(store))
    }

    pub fn get(&self) -> Option<&Arc<Store>> {
        self.0.as_ref()
    }
}

impl PartialEq for StoreHandle {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for StoreHandle {}

/// What the store held at the start, as game values.
pub struct Loaded {
    /// The millisecond of the last bandit pop the store kept (spec 49 §17).
    pub bandit_last: Option<i64>,
    pub characters: Characters,
    pub inventories: Inventories,
    pub banks: BankKamas,
    pub known_zaaps: HashMap<CharacterId, Vec<u32>>,
    pub accounts: Vec<store::Account>,
    /// The guilds (spec 53).
    pub guilds: crate::guilds::Guilds,
    pub collectors: crate::collectors::Collectors,
    /// What the store kept of the houses and of the chests (spec 54).
    pub house_rows: Vec<store::houses::HouseRow>,
    pub chest_rows: Vec<store::houses::ChestRow>,
    /// What the store kept of the objects for sale in the markets (spec 41 §32).
    pub market_rows: Vec<store::markets::ListingRow>,
    /// What the store kept of the stands and the merchants (spec 41 §33).
    pub merchant_rows: Vec<store::merchants::StandRow>,
    /// The marriages (spec 41 §35), the gifts of the accounts (§3c) and the objects the mimibiotes ate (spec 48 §12b).
    pub marriages: crate::marriages::Marriages,
    pub gifts: crate::gifts::Gifts,
    pub eaten: crate::mimibiotes::Eaten,
    /// The chat channels (spec 41 §4f) and the shortcut bars (§33) of the characters, the open public workshops (§33),
    /// the options of the jobs (spec 45 §15) and the sales of the markets (§32).
    pub channels: Vec<store::settings::ChannelsRow>,
    pub shortcuts: crate::shortcuts::Shortcuts,
    pub workshops: Vec<i64>,
    pub job_options: Vec<store::settings::JobOptionsRow>,
    pub sales: Vec<store::settings::SaleRow>,
    /// The prisms and the sides of the subareas and areas (spec 41 §28 and §35).
    pub prisms: Vec<store::prisms::PrismRow>,
    pub conquest_sides: Vec<store::prisms::SideRow>,
    /// The friends of the accounts (spec 23 §4).
    pub friends: crate::friends::Friends,
    /// The enemies of the accounts, kept the same way.
    pub enemies: crate::friends::Friends,
    /// The banned accounts (spec 51 §8).
    pub bans: Vec<(String, Option<u64>)>,
    /// Quest progress of each character (spec 41 §26). The catalog is not stored.
    pub quest_books: QuestBooks,
}

/// Reads the store: characters (with their jobs), bags, banks and known zaaps.
pub fn load(store: Arc<Store>) -> Result<Loaded, String> {
    let state = store.load()?;
    let players = state.players;
    let next = state.next_character;
    let known_zaaps = players.zaaps.iter().map(|(number, maps)| (CharacterId(*number as i64), maps.clone())).collect();
    let quest_books = QuestBooks::default();
    quest_books.restore(&players.characters);
    let mut inventories =
        Inventories::from_rows(&players.items).with_pet_rows(&players.pets).with_mount_rows(&players.mounts);
    inventories.mounts_mut().restore_parks(&state.paddocks);
    Ok(Loaded {
        characters: Characters::from_rows(store, &players.characters, &players.jobs, next),
        inventories,
        marriages: crate::marriages::Marriages::default().with_rows(&state.marriages),
        gifts: crate::gifts::Gifts::default().with_rows(&state.gifts),
        eaten: crate::mimibiotes::Eaten::default().with_rows(&state.eaten),
        channels: state.channels,
        shortcuts: crate::shortcuts::Shortcuts::default().with_rows(&state.shortcuts),
        workshops: state.workshops,
        job_options: state.job_options,
        sales: state.sales,
        prisms: state.prisms,
        conquest_sides: state.conquest_sides,
        banks: BankKamas::from_rows(&players.banks),
        known_zaaps,
        accounts: state.accounts,
        guilds: crate::guilds::Guilds::from_rows(&state.guilds),
        collectors: crate::collectors::Collectors::from_rows(&state.collectors),
        house_rows: state.houses,
        chest_rows: state.chests,
        market_rows: state.market_listings,
        merchant_rows: state.merchant_stands,
        friends: crate::friends::Friends::from_rows(&state.friends),
        enemies: crate::friends::Friends::from_rows(&state.enemies),
        bans: state.bans,
        bandit_last: state.bandit_last,
        quest_books,
    })
}

/// The snapshot of the player state.
pub fn snapshot(
    characters: &Characters,
    places: &Places,
    jobs: &JobBook,
    inventories: &Inventories,
    banks: &BankKamas,
    known: &KnownZaaps,
    quests: &QuestBooks,
) -> Players {
    let mut rows = characters.rows(places);
    for row in &mut rows {
        row.quests = quests.saved(CharacterId(row.number as i64));
    }
    let jobs = rows
        .iter()
        .map(|row| (row.number, jobs.saved(row.number as i64)))
        .filter(|(_, saved)| !saved.is_empty())
        .collect();
    let known = known.lock().unwrap_or_else(|p| p.into_inner());
    let mut zaaps: Vec<(u64, Vec<u32>)> =
        known.iter().filter(|(_, maps)| !maps.is_empty()).map(|(id, maps)| (id.0 as u64, maps.clone())).collect();
    zaaps.sort_by_key(|(number, _)| *number);
    Players {
        characters: rows,
        jobs,
        items: inventories.rows(),
        banks: banks.rows(),
        zaaps,
        pets: inventories.pet_rows(),
        mounts: inventories.mounts().rows(),
    }
}

/// Writes the state in one transaction, only the rows that changed; nothing without a store. Returns the error text for the caller to print.
pub fn save_parts(
    characters: &Characters,
    places: &Places,
    jobs: &JobBook,
    inventories: &Inventories,
    banks: &BankKamas,
    known: &KnownZaaps,
    quests: &QuestBooks,
) -> Result<store::Changes, String> {
    let Some(store) = characters.store() else {
        return Ok(store::Changes::default());
    };
    store.save_players(&snapshot(characters, places, jobs, inventories, banks, known, quests))
}

/// The one write of an action of a player: see the module. A failure is printed; the answer to the player stays.
pub fn save(world: &World) {
    let banks = world.banks.lock().unwrap_or_else(|p| p.into_inner());
    if let Err(error) = save_parts(
        world.characters,
        world.places,
        &world.gathering.jobs,
        world.inventories,
        &banks,
        world.known_zaaps,
        world.quest_books,
    ) {
        eprintln!("game-server: the player state was not written: {error}");
    }
}

/// Writes the guilds in one transaction, only the rows that changed (spec 53); nothing without a store. A failure is
/// printed; the answer to the player stays.
pub fn save_guilds(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_guilds(&world.presence.guilds.rows(), &world.presence.collectors.rows()) {
        eprintln!("game-server: the guilds were not written: {error}");
    }
}

/// Writes the houses (and the chests) in one transaction, only the rows that changed (spec 54); nothing without a
/// store. A failure is printed; the answer to the player stays.
pub fn save_houses(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_houses(&world.presence.houses.rows(), &world.presence.chests.rows()) {
        eprintln!("game-server: the houses were not written: {error}");
    }
}

/// Writes the listings of the markets, only the rows that changed (spec 41 §32); nothing without a store. A failure is
/// printed; the answer to the player stays.
pub fn save_markets(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_markets(&world.presence.markets.rows()) {
        eprintln!("game-server: the markets were not written: {error}");
    }
}

/// Writes the marriages, only the rows that changed (spec 41 §35); nothing without a store. A failure is printed; the
/// answer to the player stays.
pub fn save_marriages(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_marriages(&world.presence.marriages.rows()) {
        eprintln!("game-server: the marriages were not written: {error}");
    }
}

/// Writes the gifts of the accounts, only the rows that changed (spec 41 §3c); nothing without a store.
pub fn save_gifts(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_gifts(&world.presence.gifts.rows()) {
        eprintln!("game-server: the gifts were not written: {error}");
    }
}

/// Writes the objects the mimibiotes ate, only the rows that changed (spec 48 §12b); nothing without a store.
pub fn save_eaten(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_eaten(&world.presence.eaten.rows()) {
        eprintln!("game-server: the eaten objects were not written: {error}");
    }
}

/// Writes the chat channels of the characters, only the rows that changed (spec 41 §4f); nothing without a store.
pub fn save_channels(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_channels(&world.presence.chat.rows()) {
        eprintln!("game-server: the chat channels were not written: {error}");
    }
}

/// Writes the shortcut bars, only the rows that changed (spec 41 §33); nothing without a store.
pub fn save_shortcuts(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_shortcuts(&world.presence.shortcuts.rows()) {
        eprintln!("game-server: the shortcuts were not written: {error}");
    }
}

/// Writes the options of the jobs, only the rows that changed (spec 45 §15); nothing without a store.
pub fn save_job_options(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_job_options(&world.gathering.jobs.option_rows()) {
        eprintln!("game-server: the job options were not written: {error}");
    }
}

/// Writes who has a public workshop open (spec 41 §33); nothing without a store.
pub fn save_workshops(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_workshops(&world.presence.merchants.public_rows()) {
        eprintln!("game-server: the public workshops were not written: {error}");
    }
}

/// Writes the prisms and the sides of the subareas and areas, only the rows that changed (spec 41 §35); nothing without a
/// store.
pub fn save_conquest(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    let (prisms, sides) = world.presence.conquest.rows();
    if let Err(error) = store.put_prisms(&prisms).and_then(|_| store.put_conquest_sides(&sides)) {
        eprintln!("game-server: the conquest was not written: {error}");
    }
}

/// Writes the sales that make the average price of the markets (spec 41 §32); nothing without a store.
pub fn save_sales(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_sales(&world.presence.markets.sale_rows()) {
        eprintln!("game-server: the market sales were not written: {error}");
    }
}

/// Writes what the players changed in the paddocks (owner, guild, price, breeding objects), only the rows that changed
/// (spec 52 §7.1); nothing without a store. The mounts in the pens are in the mount table.
pub fn save_paddocks(world: &World) {
    save_paddocks_of(world.characters.store(), world.inventories.mounts());
}

/// Like [`save_paddocks`], for a caller that holds the parts and not the world (the clock of the pens).
pub fn save_paddocks_of(store: Option<&Arc<Store>>, mounts: &crate::mounts::Mounts) {
    let Some(store) = store else {
        return;
    };
    if let Err(error) = store.put_paddocks(&mounts.park_rows()) {
        eprintln!("game-server: the paddocks were not written: {error}");
    }
}

/// The merchants of the file, as the table keeps them.
pub fn merchants_from_rows(rows: &[store::merchants::StandRow]) -> crate::merchants::Merchants {
    let rows: Vec<crate::merchants::Row> = rows
        .iter()
        .map(|r| {
            let placed = r.placed.map(|(map, cell, direction)| crate::merchants::Placed { map, cell, direction });
            (r.character, r.prices.clone(), placed)
        })
        .collect();
    crate::merchants::Merchants::default().with_rows(&rows)
}

/// Writes the stands of the characters and the merchants, only the rows that changed (spec 41 §33); nothing without a
/// store. A failure is printed; the answer to the player stays.
pub fn save_merchants(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    let rows: Vec<store::merchants::StandRow> = world
        .presence
        .merchants
        .rows()
        .into_iter()
        .map(|(character, prices, placed)| store::merchants::StandRow {
            character,
            prices,
            placed: placed.map(|p| (p.map, p.cell, p.direction)),
        })
        .collect();
    if let Err(error) = store.put_merchants(&rows) {
        eprintln!("game-server: the merchants were not written: {error}");
    }
}

/// Writes the friends of the accounts, only the rows that changed (spec 23 §4); nothing without a store. A failure is
/// printed; the answer to the player stays.
pub fn save_friends(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_friends(&world.presence.friends.rows()) {
        eprintln!("game-server: the friends were not written: {error}");
    }
    if let Err(error) = store.put_enemies(&world.presence.enemies.rows()) {
        eprintln!("game-server: the enemies were not written: {error}");
    }
}

/// Writes the banned accounts, only the rows that changed (spec 51 §8); nothing without a store.
pub fn save_bans(world: &World) {
    let Some(store) = world.characters.store() else {
        return;
    };
    if let Err(error) = store.put_bans(&world.presence.moderation.ban_rows()) {
        eprintln!("game-server: the bans were not written: {error}");
    }
}

/// Writes the state of a running server in one transaction (used at start, after the `--give`s).
pub fn save_shared(shared: &crate::net::Shared) -> Result<(), String> {
    let characters = shared.characters.lock().unwrap_or_else(|p| p.into_inner());
    let inventories = shared.inventories.lock().unwrap_or_else(|p| p.into_inner());
    let banks = shared.banks.lock().unwrap_or_else(|p| p.into_inner());
    let gathering = shared.gathering.lock().unwrap_or_else(|p| p.into_inner());
    save_parts(
        &characters,
        &shared.places,
        &gathering.jobs,
        &inventories,
        &banks,
        &shared.known_zaaps,
        &shared.quest_books,
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_of_a_pet_is_written_with_its_object_and_read_back() {
        let (characters, store) = testing::stored("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut inventories = Inventories::default();
        let pet = inventories.give("Bow", 7000, 1, "");
        let state =
            crate::pets::PetState { life: 6, corpulence: -1, potion: true, ..crate::pets::PetState::new(7000, 12_345) };
        inventories.set_pet(pet, state.clone());
        // the state of an object that is gone is not kept
        inventories.set_pet(99, crate::pets::PetState::new(7000, 1));
        let (places, jobs, banks, known) =
            (Places::default(), JobBook::default(), BankKamas::default(), KnownZaaps::default());
        let changes =
            save_parts(&characters, &places, &jobs, &inventories, &banks, &known, &QuestBooks::default()).unwrap();
        assert_eq!(changes.pets, 1);
        let loaded = load(store).unwrap();
        assert_eq!(loaded.inventories.pet(pet), Some(&state));
        assert!(loaded.inventories.pet(99).is_none());
    }

    #[test]
    fn an_action_of_one_character_writes_only_its_own_rows() {
        let (mut characters, _store) =
            testing::stored("conta:Bow:2:0:5:-1:-1:-1\nconta:Ana:2:0:5:-1:-1:-1\nconta:Cid:2:0:5:-1:-1:-1\n");
        let mut inventories = Inventories::default();
        inventories.give("Ana", 7, 1, "");
        inventories.give("Cid", 8, 1, "");
        let (places, jobs, banks, known) =
            (Places::default(), JobBook::default(), BankKamas::default(), KnownZaaps::default());
        save_parts(&characters, &places, &jobs, &inventories, &banks, &known, &QuestBooks::default()).unwrap();
        // Bow gets an energy change and an object; Ana and Cid are not part of the write
        characters.set_energy(CharacterId(1), 3000);
        inventories.give("Bow", 9, 1, "");
        let changes =
            save_parts(&characters, &places, &jobs, &inventories, &banks, &known, &QuestBooks::default()).unwrap();
        assert_eq!(changes, store::Changes { characters: 1, items: 1, ..Default::default() });
    }
}

/// Helpers of the tests that read the state back from the store.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// Characters read from `text`, attached to a new in-memory store that already holds them.
    pub(crate) fn stored(text: &str) -> (Characters, Arc<Store>) {
        let store = Arc::new(Store::in_memory().expect("memory store"));
        let characters = Characters::parse(text).expect("parses").attach(store.clone());
        save_parts(
            &characters,
            &Places::default(),
            &JobBook::default(),
            &Inventories::default(),
            &BankKamas::default(),
            &KnownZaaps::default(),
            &QuestBooks::default(),
        )
        .expect("writes");
        (characters, store)
    }

    /// What the store holds now, as the game reads it at a start.
    pub(crate) fn reload(store: &Arc<Store>) -> Loaded {
        load(store.clone()).expect("reads")
    }
}
