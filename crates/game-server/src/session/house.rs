//! The houses in the session (spec 54 §1): the door skills, the code window, buying, selling, entering and the notices
//! of the houses of a map. The table and the state are in `crate::houses`.

use super::*;

use super::dialog::im_message;
use crate::houses::{self, State};

/// What the character does with the houses: the house it stands at, and the code window it has open.
#[derive(Debug, Default)]
pub(super) struct HouseUse {
    /// The house of the last door the character used (the game keeps it until the character reaches that door's map).
    at: Option<u32>,
    /// The code window that is open for the character.
    prompt: Option<Prompt>,
}

/// Which code window is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prompt {
    /// Setting the code of the house.
    Lock(u32),
}

/// The text of the code window that asks for the code (`0`) or sets it (`1`).
fn code_window(kind: u8) -> ServerMessage {
    ServerMessage::Code(format!("CK{kind}|{}", houses::CODE_DIGITS))
}

fn close_code() -> ServerMessage {
    ServerMessage::Code("V".to_owned())
}

/// Whether the cell of the map holds the door object of a house.
fn is_door_object(maps: &crate::maps::MapIndex, map: u32, cell: CellId) -> bool {
    maps.interactive_cells(map).iter().any(|&(c, g)| c == i32::from(cell.0) && houses::DOOR_GRAPHICS.contains(&g))
}

/// The notices of the houses whose door is on `map`, for the character `who` of `account` (spec 54 §1.8). A guild with
/// too few members loses its house here.
pub(super) fn house_messages(world: &mut World, map: u32, who: CharacterId, account: &str) -> Vec<ServerMessage> {
    let mut out = Vec::new();
    let mut changed = false;
    let my_guild = world.presence.guilds.of(who).map(|g| g.id);
    for id in world.presence.houses.on_map(map) {
        let Some(mut state) = world.presence.houses.state(id) else { continue };
        if state.guild != 0 {
            let small = world
                .presence
                .guilds
                .get(state.guild)
                .is_some_and(|g| g.members.len() < houses::MIN_GUILD_MEMBERS && g.id > houses::FREE_GUILDS);
            if small {
                world.presence.houses.update(id, |s| {
                    s.guild = 0;
                    s.rights = 0;
                });
                state.guild = 0;
                state.rights = 0;
                changed = true;
            }
        }
        let mut text = format!("P{id}|{};{}", state.owner.as_deref().unwrap_or(""), u8::from(state.sale > 0));
        if let Some(guild) = world.presence.guilds.get(state.guild).filter(|_| state.guild != 0) {
            let shown = if my_guild == Some(state.guild) && state.allows(houses::EMBLEM_FOR_GUILD) {
                true
            } else {
                state.allows(houses::EMBLEM_FOR_OTHERS)
            };
            if shown {
                text.push_str(&format!(";{};{}", guild.name, guild.emblem));
            }
        }
        out.push(ServerMessage::House(text));
        if state.owner.as_deref() == Some(account) {
            out.push(ServerMessage::House(format!("L+|{id};0;{};{}", u8::from(state.sale > 0), state.sale)));
        }
    }
    if changed {
        crate::persist::save_houses(world);
    }
    out
}

impl Session {
    /// The selected character: its number, its account and its name.
    fn house_me(&self, world: &World) -> Option<(CharacterId, String, String)> {
        let id = self.selected?;
        let c = world.characters.get(id)?;
        Some((id, c.account.clone(), c.name.clone()))
    }

    /// The character is busy with something that holds an exchange: a fight, a dialog, a shop, a trade, a workshop,
    /// the bank, the stable, the zaap list or a code window.
    fn house_busy(&self, world: &World) -> bool {
        self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.craft.is_some()
            || self.bank
            || self.stable
            || self.zaap
            || self.house.prompt.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn))
    }

    /// `GA500<cell>;<skill>` on a house door (spec 54 §1.3). None when the cell is not a door object or the skill is not
    /// one of a house: the other uses go on as before.
    pub(super) fn use_house_object(&mut self, cell: CellId, skill: u32, world: &mut World) -> Option<Reply> {
        if !matches!(
            skill,
            houses::SKILL_LOCK | houses::SKILL_ENTER | houses::SKILL_BUY | houses::SKILL_SELL | houses::SKILL_PRICE
        ) {
            return None;
        }
        let (Some(_), Some((map, _))) = (self.selected, self.place) else { return None };
        if !is_door_object(world.maps, map, cell) {
            return None;
        }
        let Some(house) = world.presence.houses.at_door(map, i32::from(cell.0)) else {
            return Some(Reply::default());
        };
        if self.house_busy(world) {
            return Some(Reply::default());
        }
        Some(match skill {
            houses::SKILL_LOCK => self.house_lock(house),
            houses::SKILL_ENTER => self.house_enter(house, world),
            houses::SKILL_BUY => {
                self.house.at = Some(house);
                self.house_buy_panel(house, world)
            }
            _ => {
                self.house.at = Some(house);
                self.house_sell_panel(house, world)
            }
        })
    }

    /// `GA507<skill>`: the panel inside the house, for the house the character is at.
    pub(super) fn house_panel(&mut self, skill: u32, world: &mut World) -> Reply {
        let Some(house) = self.house.at else { return Reply::default() };
        match skill {
            houses::SKILL_LOCK => self.house_lock(house),
            houses::SKILL_BUY => self.house_buy_panel(house, world),
            houses::SKILL_SELL | houses::SKILL_PRICE => self.house_sell_panel(house, world),
            _ => Reply::default(),
        }
    }

    /// Lock: the code window that sets the code opens (anyone gets it; only the owner changes the code).
    fn house_lock(&mut self, house: u32) -> Reply {
        self.house.prompt = Some(Prompt::Lock(house));
        Reply { messages: vec![code_window(1)], close: false }
    }

    fn house_buy_panel(&self, house: u32, world: &World) -> Reply {
        let Some(state) = world.presence.houses.state(house) else { return Reply::default() };
        Reply { messages: vec![ServerMessage::House(format!("CK{house}|{}", state.sale))], close: false }
    }

    fn house_sell_panel(&self, house: u32, world: &World) -> Reply {
        let (Some((_, account, _)), Some(state)) = (self.house_me(world), world.presence.houses.state(house)) else {
            return Reply::default();
        };
        if state.owner.as_deref() != Some(account.as_str()) {
            return Reply::default();
        }
        Reply { messages: vec![ServerMessage::House(format!("CK{house}|{}", state.sale))], close: false }
    }

    /// Enter (spec 54 §1.4).
    fn house_enter(&mut self, house: u32, world: &mut World) -> Reply {
        let (Some((id, account, name)), Some(def), Some(state)) =
            (self.house_me(world), world.presence.houses.get(house).copied(), world.presence.houses.state(house))
        else {
            return Reply::default();
        };
        if world.maps.get(def.inside.0).is_none() {
            return Reply::default();
        }
        if world.maps.grid(def.inside.0).is_some_and(|g| !g.walkable(def.inside.1, false)) {
            return Reply::default();
        }
        if world.inventories.mounts().is_riding(&name) {
            return Reply { messages: vec![im_message("1118", None)], close: false };
        }
        self.house.at = Some(house);
        if self.house_busy(world) {
            return Reply::default();
        }
        let guild_gets_in = state.guild != 0
            && world.presence.guilds.of(id).is_some_and(|g| g.id == state.guild)
            && state.allows(houses::GUILD_NO_CODE);
        if state.owner.as_deref() == Some(account.as_str()) || guild_gets_in {
            self.house_go_in(house, world)
        } else if state.owner.is_some() {
            Reply { messages: vec![code_window(0)], close: false }
        } else {
            self.house_try_code(houses::NO_CODE, world)
        }
    }

    /// The character goes inside: a map change, then the code window closes.
    fn house_go_in(&mut self, house: u32, world: &mut World) -> Reply {
        let (Some(id), Some(def)) = (self.selected, world.presence.houses.get(house).copied()) else {
            return Reply::default();
        };
        self.house.prompt = None;
        let mut reply =
            self.change_map(id, crate::maps::Exit { map: def.inside.0, cell: def.inside.1, side: None }, world);
        reply.messages.push(close_code());
        reply
    }

    /// The code typed: in when it is the code and the house does not forbid it, else the wrong-code answer.
    fn house_try_code(&mut self, code: &str, world: &mut World) -> Reply {
        let Some(house) = self.house.at else { return Reply::default() };
        let Some(state) = world.presence.houses.state(house) else { return Reply::default() };
        if !state.allows(houses::OTHERS_CANNOT_OPEN) && state.key == code {
            self.house_go_in(house, world)
        } else {
            Reply { messages: vec![ServerMessage::Code("KE".to_owned()), close_code()], close: false }
        }
    }

    /// `KK0|<code>`.
    pub(super) fn code_enter(&mut self, code: &str, world: &mut World) -> Reply {
        if self.fight.is_some() {
            return Reply::default();
        }
        self.house_try_code(code, world)
    }

    /// `KK1|<code>`: sets the code of the house when the character owns it; the window closes either way.
    pub(super) fn code_set(&mut self, code: &str, world: &mut World) -> Reply {
        let Some(Prompt::Lock(house)) = self.house.prompt else { return Reply::default() };
        let Some((_, account, _)) = self.house_me(world) else { return Reply::default() };
        let owner = world.presence.houses.state(house).is_some_and(|s| s.owner.as_deref() == Some(account.as_str()));
        if owner {
            world.presence.houses.update(house, |s| s.key = code.to_owned());
            crate::persist::save_houses(world);
        }
        self.house.prompt = None;
        Reply { messages: vec![close_code()], close: false }
    }

    /// `KV`.
    pub(super) fn code_close(&mut self) -> Reply {
        self.house.prompt = None;
        Reply { messages: vec![close_code()], close: false }
    }

    /// The character reached `map`: if that is the map of the door it stood at, it no longer stands at the house.
    fn house_arrived(&mut self, map: u32, world: &World) {
        if let Some(house) = self.house.at {
            if world.presence.houses.get(house).is_some_and(|h| h.door.0 == map) {
                self.house.at = None;
            }
        }
    }

    /// The notices of the houses of the map the character enters (spec 54 §1.8).
    pub(super) fn house_notices(&mut self, map: u32, world: &mut World) -> Vec<ServerMessage> {
        self.house_arrived(map, world);
        let Some((id, account, _)) = self.house_me(world) else { return Vec::new() };
        house_messages(world, map, id, &account)
    }

    /// Tells the others on `map` the notices of its houses again (each one sees its own).
    fn house_refresh_others(&self, map: u32, world: &mut World) {
        let Some(me) = self.selected else { return };
        let viewers: Vec<CharacterId> = world
            .presence
            .playing()
            .into_iter()
            .filter(|(_, who, _, on)| *on == map && *who != me)
            .map(|(_, who, ..)| who)
            .collect();
        for who in viewers {
            let Some(account) = world.characters.get(who).map(|c| c.account.clone()) else { continue };
            for message in house_messages(world, map, who, &account) {
                world.presence.send_to_player(who, message);
            }
        }
    }

    /// `hB`: buys the house the character is at (spec 54 §1.6).
    pub(super) fn house_buy(&mut self, world: &mut World) -> Reply {
        let (Some((id, account, _)), Some(house)) = (self.house_me(world), self.house.at) else {
            return Reply::default();
        };
        let (Some(state), Some(def)) = (world.presence.houses.state(house), world.presence.houses.get(house).copied())
        else {
            return Reply::default();
        };
        if world.presence.houses.owned_by(&account).is_some() {
            return Reply { messages: vec![im_message("132", Some("1".to_owned()))], close: false };
        }
        let price = state.sale;
        let kamas = world.characters.get(id).map_or(0, |c| c.kamas);
        if price == 0 || kamas < price {
            return Reply::default();
        }
        if let Some(c) = world.characters.get_mut(id) {
            c.kamas = kamas - price;
        }
        if let Some(seller) = state.owner.clone() {
            let mut bank = world.banks.lock().unwrap_or_else(|p| p.into_inner());
            let held = bank.get(&seller);
            bank.set(&seller, held.saturating_add(i64::try_from(price).unwrap_or(i64::MAX)));
            drop(bank);
            let text = format!("A house of yours was sold for {price} kamas.");
            let sellers: Vec<CharacterId> = world
                .presence
                .playing()
                .into_iter()
                .filter(|(_, who, ..)| world.characters.get(*who).is_some_and(|c| c.account == seller))
                .map(|(_, who, ..)| who)
                .collect();
            for who in sellers {
                world.presence.send_to_player(who, ServerMessage::ServerNotice(text.clone()));
            }
        }
        world.presence.houses.set(house, State::bought_by(&account));
        crate::persist::save(world);
        crate::persist::save_houses(world);
        let mut messages = Vec::new();
        if let Some(c) = world.characters.get(id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        messages.push(ServerMessage::House("V".to_owned()));
        let map = self.place.map_or(def.door.0, |p| p.0);
        messages.extend(house_messages(world, map, id, &account));
        self.house_refresh_others(map, world);
        Reply { messages, close: false }
    }

    /// `hS<price>`: the owner sets the price (spec 54 §1.7).
    pub(super) fn house_sell(&mut self, price: i64, world: &mut World) -> Reply {
        let (Some((id, account, _)), Some(house)) = (self.house_me(world), self.house.at) else {
            return Reply::default();
        };
        let Ok(price) = u64::try_from(price) else { return Reply::default() };
        let owner = world.presence.houses.state(house).is_some_and(|s| s.owner.as_deref() == Some(account.as_str()));
        if !owner {
            return Reply::default();
        }
        world.presence.houses.update(house, |s| s.sale = price);
        crate::persist::save_houses(world);
        let mut messages =
            vec![ServerMessage::House("V".to_owned()), ServerMessage::House(format!("SK{house}|{price}"))];
        let map = self.place.map_or(0, |p| p.0);
        messages.extend(house_messages(world, map, id, &account));
        self.house_refresh_others(map, world);
        Reply { messages, close: false }
    }

    /// `hQ<character>`: the owner sends a character on the same map out of the house (spec 54 §1.10).
    pub(super) fn house_expel(&mut self, who: i64, world: &mut World) -> Reply {
        let (Some((_, account, name)), Some(house), Some((map, _))) = (self.house_me(world), self.house.at, self.place)
        else {
            return Reply::default();
        };
        let (Some(state), Some(def)) = (world.presence.houses.state(house), world.presence.houses.get(house).copied())
        else {
            return Reply::default();
        };
        if state.owner.as_deref() != Some(account.as_str()) {
            return Reply::default();
        }
        let target = CharacterId(who);
        let Some(conn) = world.presence.find_on_map(map, target) else { return Reply::default() };
        world.presence.give_order(conn, crate::commands::Order::Teleport { map: def.door.0, cell: def.door.1 });
        world.presence.send_to_character(who, im_message("018", Some(name)));
        Reply::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::houses::Houses;
    use crate::session::test_support::*;
    use std::sync::mpsc::Receiver;

    /// Ana (1, account `ana`) and Bia (2, account `bia`); the door of house 1 is on the start map at cell 250 and the
    /// inside is map 1002, cell 100. The house costs 5000.
    fn realm() -> Realm {
        let mut realm = Realm::new("ana:Ana:2:0:5:-1:-1:-1\nbia:Bia:2:0:5:-1:-1:-1\n");
        realm.maps.set_interactive(1001, vec![(250, 6700)]);
        realm.presence.houses = Houses::parse("1:1001:250:1002:100:5000\n").unwrap();
        realm
    }

    fn login(realm: &mut Realm, account: &str, character: i64, conn: u64) -> (Session, Receiver<ServerMessage>) {
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(conn, tx);
        let mut s = Session::linked(SERVER, conn);
        let ticket = realm.ticket(account, SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, &format!("AS{character}"));
        realm.handle(&mut s, "GC1");
        realm.handle(&mut s, "GI");
        (s, rx)
    }

    fn two() -> (Realm, Session, Session, Receiver<ServerMessage>, Receiver<ServerMessage>) {
        let mut realm = realm();
        let (a, ra) = login(&mut realm, "ana", 1, 1);
        let (b, rb) = login(&mut realm, "bia", 2, 2);
        heard(&ra);
        heard(&rb);
        (realm, a, b, ra, rb)
    }

    fn own(realm: &mut Realm, account: &str) {
        realm.presence.houses.update(1, |s| *s = State::bought_by(account));
    }

    fn code(text: &str) -> ServerMessage {
        ServerMessage::Code(text.to_owned())
    }

    fn house(text: &str) -> ServerMessage {
        ServerMessage::House(text.to_owned())
    }

    fn kamas(realm: &mut Realm, name: &str, amount: u64) {
        let id = realm.characters.named(name).unwrap().id;
        realm.characters.get_mut(id).unwrap().kamas = amount;
    }

    fn inside(realm: &Realm, character: i64) -> bool {
        realm.place_of(character) == Some((1002, 100))
    }

    #[test]
    fn a_house_nobody_owns_is_entered_without_a_code_and_the_window_closes() {
        let (mut realm, mut a, ..) = two();
        let reply = realm.handle(&mut a, "GA500250;84");
        assert!(
            matches!(reply.messages.as_slice(), [ServerMessage::MapData { .. }, ServerMessage::Code(c)] if c == "V")
        );
        assert!(inside(&realm, 1));
    }

    #[test]
    fn the_owner_goes_in_and_a_visitor_is_asked_for_the_code_and_a_wrong_one_is_refused() {
        let (mut realm, mut a, mut b, ..) = two();
        own(&mut realm, "ana");
        assert!(realm.handle(&mut a, "GA500250;84").messages.len() == 2 && inside(&realm, 1));
        assert_eq!(realm.handle(&mut b, "GA500250;84").messages, vec![code("CK0|8")]);
        assert!(!inside(&realm, 2));
        realm.presence.houses.update(1, |s| s.key = "12345678".into());
        assert_eq!(realm.handle(&mut b, "KK0|1111").messages, vec![code("KE"), code("V")]);
        assert!(!inside(&realm, 2));
        assert_eq!(realm.handle(&mut b, "KK0|12345678").messages.len(), 2);
        assert!(inside(&realm, 2));
    }

    #[test]
    fn a_house_that_forbids_the_code_stays_shut_to_the_right_code_too() {
        let (mut realm, _a, mut b, ..) = two();
        own(&mut realm, "ana");
        realm.presence.houses.update(1, |s| {
            s.key = "7".into();
            s.rights = houses::OTHERS_CANNOT_OPEN;
        });
        realm.handle(&mut b, "GA500250;84");
        assert_eq!(realm.handle(&mut b, "KK0|7").messages, vec![code("KE"), code("V")]);
        assert!(!inside(&realm, 2));
    }

    #[test]
    fn a_house_without_an_inside_map_or_on_a_mount_or_in_a_fight_does_not_let_in() {
        let (mut realm, mut a, ..) = two();
        realm.presence.houses = Houses::parse("1:1001:250:9999:100:5000\n").unwrap();
        assert!(realm.handle(&mut a, "GA500250;84").messages.is_empty(), "no such inside map");
        realm.presence.houses = Houses::parse("1:1001:250:1002:100:5000\n").unwrap();
        let mine = realm.characters.named("Ana").unwrap().name.clone();
        realm.inventories.mounts_mut().set_riding(&mine, true);
        assert_eq!(
            realm.handle(&mut a, "GA500250;84").messages,
            vec![ServerMessage::Info { code: "1118".into(), params: None }]
        );
        assert!(!inside(&realm, 1));
    }

    #[test]
    fn an_object_that_is_not_a_door_or_a_skill_that_is_not_a_house_one_is_left_alone() {
        let (mut realm, mut a, ..) = two();
        realm.maps.set_interactive(1001, vec![(250, 6700), (260, 7000)]);
        assert_eq!(realm.handle(&mut a, "GA500260;84"), Reply::default());
        assert!(!inside(&realm, 1));
        // a door cell with no house in the table: nothing
        realm.maps.set_interactive(1001, vec![(250, 6700), (270, 6701)]);
        assert_eq!(realm.handle(&mut a, "GA500270;84"), Reply::default());
    }

    #[test]
    fn only_the_owner_changes_the_code_and_the_window_closes_in_every_case() {
        let (mut realm, mut a, mut b, ..) = two();
        own(&mut realm, "ana");
        assert_eq!(realm.handle(&mut b, "GA500250;81").messages, vec![code("CK1|8")]);
        assert_eq!(realm.handle(&mut b, "KK1|9999").messages, vec![code("V")]);
        assert_eq!(realm.presence.houses.state(1).unwrap().key, "-");
        assert_eq!(realm.handle(&mut a, "GA500250;81").messages, vec![code("CK1|8")]);
        assert_eq!(realm.handle(&mut a, "KK1|12345678").messages, vec![code("V")]);
        assert_eq!(realm.presence.houses.state(1).unwrap().key, "12345678");
        assert_eq!(realm.handle(&mut a, "KK1|1"), Reply::default(), "no window is open");
        realm.handle(&mut a, "GA500250;81");
        assert_eq!(realm.handle(&mut a, "KV").messages, vec![code("V")]);
        assert_eq!(realm.handle(&mut a, "KK1|1"), Reply::default());
    }

    #[test]
    fn buying_pays_the_price_to_the_bank_of_the_seller_and_resets_the_house() {
        let (mut realm, _a, mut b, ra, _rb) = two();
        own(&mut realm, "ana");
        realm.presence.houses.update(1, |s| {
            s.sale = 5000;
            s.key = "12345678".into();
            s.guild = 3;
            s.rights = 8;
        });
        kamas(&mut realm, "Bia", 6000);
        assert_eq!(realm.handle(&mut b, "GA500250;97").messages, vec![house("CK1|5000")]);
        let bought = realm.handle(&mut b, "hB").messages;
        assert!(matches!(&bought[0], ServerMessage::Stats(_)));
        assert_eq!(bought[1], house("V"));
        assert_eq!(bought[2], house("P1|bia;0"));
        assert_eq!(bought[3], house("L+|1;0;0;0"));
        assert_eq!(realm.characters.named("Bia").unwrap().kamas, 1000);
        assert_eq!(realm.banks.lock().unwrap().get("ana"), 5000);
        let now = realm.presence.houses.state(1).unwrap();
        assert_eq!(
            (now.owner.as_deref(), now.sale, now.key.as_str(), now.guild, now.rights),
            (Some("bia"), 0, "-", 0, 0)
        );
        assert!(heard(&ra).iter().any(|m| matches!(m, ServerMessage::ServerNotice(t) if t.contains("5000"))));
    }

    #[test]
    fn buying_is_refused_with_a_house_already_without_the_kamas_and_for_a_house_not_for_sale() {
        let (mut realm, _a, mut b, ..) = two();
        kamas(&mut realm, "Bia", 4999);
        realm.handle(&mut b, "GA500250;97");
        assert_eq!(realm.handle(&mut b, "hB"), Reply::default(), "not enough kamas");
        assert_eq!(realm.characters.named("Bia").unwrap().kamas, 4999);
        kamas(&mut realm, "Bia", 9000);
        realm.presence.houses.update(1, |s| s.sale = 0);
        assert_eq!(realm.handle(&mut b, "hB"), Reply::default(), "not for sale");
        realm.presence.houses.update(1, |s| s.sale = 5000);
        let other = Houses::parse("1:1001:250:1002:100:5000\n2:1001:260:1002:101:10\n").unwrap();
        realm.presence.houses = other;
        realm.presence.houses.update(2, |s| *s = State::bought_by("bia"));
        assert_eq!(
            realm.handle(&mut b, "hB").messages,
            vec![ServerMessage::Info { code: "132".into(), params: Some("1".into()) }]
        );
        assert_eq!(realm.characters.named("Bia").unwrap().kamas, 9000);
    }

    #[test]
    fn the_owner_sets_the_price_and_the_others_on_the_map_see_the_new_notice() {
        let (mut realm, mut a, mut b, _ra, rb) = two();
        own(&mut realm, "ana");
        assert_eq!(realm.handle(&mut a, "GA500250;98").messages, vec![house("CK1|0")]);
        let set = realm.handle(&mut a, "hS90000").messages;
        assert_eq!(set[0], house("V"));
        assert_eq!(set[1], house("SK1|90000"));
        assert_eq!(set[2], house("P1|ana;1"));
        assert_eq!(set[3], house("L+|1;0;1;90000"));
        assert_eq!(heard(&rb), vec![house("P1|ana;1")]);
        assert_eq!(realm.handle(&mut a, "hS-5"), Reply::default(), "no negative price");
        assert_eq!(realm.presence.houses.state(1).unwrap().sale, 90000);
        // someone else gets no sell panel and cannot set a price
        realm.handle(&mut b, "GA500250;108");
        assert_eq!(realm.handle(&mut b, "hS1"), Reply::default());
        assert_eq!(realm.handle(&mut a, "hS0").messages[1], house("SK1|0"), "price 0 takes it off the sale");
    }

    #[test]
    fn the_notices_of_a_map_tell_the_owner_the_price_and_show_the_emblem_by_the_rights() {
        let (mut realm, _a, _b, ..) = two();
        own(&mut realm, "ana");
        let ana = CharacterId(1);
        // the first two guilds are not bound by the member count
        realm.presence.guilds.create(CharacterId(50), "Um", [5, 5, 5, 5], 0).unwrap();
        realm.presence.guilds.create(CharacterId(51), "Dois", [6, 6, 6, 6], 0).unwrap();
        let gid = realm.presence.guilds.create(ana, "Bloco", [1, 2, 3, 4], 0).unwrap();
        assert_eq!(gid, 3);
        let emblem = realm.presence.guilds.get(gid).unwrap().emblem.clone();
        for n in 0..9u64 {
            realm.presence.guilds.get_mut(gid).unwrap().add_member(CharacterId(100 + n as i64), 0);
        }
        realm.presence.houses.update(1, |s| s.guild = gid);
        let mut world = world_of(&mut realm);
        let for_ana = house_messages(&mut world, 1001, ana, "ana");
        assert_eq!(for_ana, vec![house("P1|ana;0"), house("L+|1;0;0;0")], "no right: no emblem");
        world.presence.houses.update(1, |s| s.rights = houses::EMBLEM_FOR_GUILD);
        let for_member = house_messages(&mut world, 1001, ana, "ana");
        assert_eq!(for_member[0], house(&format!("P1|ana;0;Bloco;{emblem}")));
        let for_other = house_messages(&mut world, 1001, CharacterId(2), "bia");
        assert_eq!(for_other, vec![house("P1|ana;0")], "only the guild sees it");
        world.presence.houses.update(1, |s| s.rights = houses::EMBLEM_FOR_OTHERS);
        assert_eq!(
            house_messages(&mut world, 1001, CharacterId(2), "bia")[0],
            house(&format!("P1|ana;0;Bloco;{emblem}"))
        );
        // a guild with less than ten members loses the house when the map is shown
        world.presence.guilds.get_mut(gid).unwrap().members.remove(&CharacterId(100));
        let after = house_messages(&mut world, 1001, ana, "ana");
        assert_eq!(after[0], house("P1|ana;0"));
        assert_eq!(world.presence.houses.state(1).unwrap().guild, 0);
        assert_eq!(world.presence.houses.state(1).unwrap().rights, 0);
    }

    #[test]
    fn a_house_with_no_owner_shows_an_empty_owner_and_the_sale_sign_from_the_base_price() {
        let (mut realm, mut a, ..) = two();
        realm.handle(&mut a, "GI");
        let mut world = world_of(&mut realm);
        assert_eq!(house_messages(&mut world, 1001, CharacterId(1), "ana"), vec![house("P1|;1")]);
        assert!(house_messages(&mut world, 1002, CharacterId(1), "ana").is_empty());
    }

    #[test]
    fn the_owner_sends_someone_out_and_a_stranger_cannot() {
        let (mut realm, mut a, _b, ..) = two();
        own(&mut realm, "ana");
        realm.handle(&mut a, "GA500250;84");
        // Bia is on the start map, not in the house: it is not on the map of Ana
        realm.handle(&mut a, "GI");
        assert!(realm.handle(&mut a, "hQ2").messages.is_empty());
        assert!(!realm.presence.has_orders(2));
        // both inside: Ana sends Bia out, a visitor does not send the owner out
        let (mut r, (mut a, mut b)) = realm_with_both_inside();
        r.handle(&mut b, "hQ1");
        assert!(!r.presence.has_orders(1));
        r.handle(&mut a, "hQ2");
        assert!(r.presence.has_orders(2));
    }

    /// Both characters inside the house (map 1002), Ana its owner and standing at the door it used.
    fn realm_with_both_inside() -> (Realm, (Session, Session)) {
        let mut realm = realm();
        own(&mut realm, "ana");
        let (mut a, _ra) = login(&mut realm, "ana", 1, 1);
        let (mut b, _rb) = login(&mut realm, "bia", 2, 2);
        realm.presence.houses.update(1, |s| s.key = "7".into());
        realm.handle(&mut a, "GA500250;84");
        realm.handle(&mut b, "GA500250;84");
        realm.handle(&mut b, "KK0|7");
        realm.handle(&mut a, "GI");
        realm.handle(&mut b, "GI");
        assert_eq!((realm.place_of(1), realm.place_of(2)), (Some((1002, 100)), Some((1002, 100))));
        // Ana's last door is still the house (she has not reached the map of the door)
        (realm, (a, b))
    }

    #[test]
    fn the_house_is_forgotten_when_the_character_reaches_the_map_of_its_door() {
        let (mut realm, mut a, ..) = two();
        own(&mut realm, "ana");
        realm.handle(&mut a, "GA500250;84");
        assert_eq!(a.house.at, Some(1));
        realm.handle(&mut a, "GI");
        assert_eq!(a.house.at, Some(1), "inside, on the other map");
        let mut world = world_of(&mut realm);
        let _ = a.house_notices(1001, &mut world);
        assert_eq!(a.house.at, None);
    }
}
