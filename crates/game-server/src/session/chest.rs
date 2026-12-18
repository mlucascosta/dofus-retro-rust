//! The chests of the houses in the session (spec 54 §2): opening with or without a code, the code of the chest, and the
//! items and kamas that go in and out. The table and the state are in `crate::chests`.

use super::*;

use super::dialog::im_message;
use super::house::Prompt;
use crate::chests::{self, owner_name};
use crate::houses;

/// The text that tells a character without a guild that the chest is for the guild (spec 54 §2.8, item 3).
const GUILD_ONLY: &str = "This chest can only be opened by the members of the guild.";

/// Whether the cell of the map holds a chest object.
fn is_chest_object(maps: &crate::maps::MapIndex, map: u32, cell: CellId) -> bool {
    maps.interactive_cells(map).iter().any(|&(c, g)| c == i32::from(cell.0) && chests::OBJECT_GRAPHICS.contains(&g))
}

/// Moves every object of `from` to `to`, joining an object that is the same (what the buyer of a house does to the
/// chests of the old owner).
pub(super) fn move_all_objects(inventories: &mut Inventories, from: &str, to: &str) {
    for item in inventories.of(from) {
        match inventories.similar(to, item.model, &item.effects) {
            Some(same) => {
                inventories.grow(to, same.id, item.quantity);
            }
            None => inventories.insert(to, item.clone()),
        }
        inventories.take(from, item.id, item.quantity);
    }
}

/// `EsKO+...` / `EsKO-<object>`: an object of the chest changed or left it.
fn chest_entry(item: &CarriedItem, add: bool) -> ServerMessage {
    ServerMessage::BankItem(TradeItem {
        add,
        item: item.id,
        quantity: item.quantity,
        model: add.then_some(item.model),
        effects: if add { item.effects.clone() } else { String::new() },
    })
}

impl Session {
    /// `GA500<cell>;<skill>` on a chest object (spec 54 §2.3). None when the cell is not a chest object.
    pub(super) fn use_chest_object(&mut self, cell: CellId, skill: u32, world: &mut World) -> Option<Reply> {
        let (Some(_), Some((map, _))) = (self.selected, self.place) else { return None };
        // a trash can is no chest object: its skill opens the chest the table keeps on its cell (spec 54 §2.9)
        if skill == chests::SKILL_TRASH {
            if self.house_is_busy(world) {
                return Some(Reply::default());
            }
            return Some(self.chest_trash(map, i32::from(cell.0), world));
        }
        if !is_chest_object(world.maps, map, cell) {
            return None;
        }
        if self.house_is_busy(world) {
            return Some(Reply::default());
        }
        let cell = i32::from(cell.0);
        Some(if skill == chests::SKILL_OPEN {
            self.chest_enter(map, cell, world)
        } else {
            self.chest_lock(map, cell, world)
        })
    }

    /// Skill 153: the chest of the table on the cell opens with no code and wherever it is; one that another character has
    /// open answers `Im120`; a cell with no chest in the table does nothing.
    fn chest_trash(&mut self, map: u32, cell: i32, world: &mut World) -> Reply {
        let Some(id) = world.presence.chests.at(map, cell) else { return Reply::default() };
        if !world.presence.chests.viewers(id).is_empty() {
            return Reply { messages: vec![im_message("120", None)], close: false };
        }
        self.chest_open(id, world)
    }

    /// The chest of the cell: the one of the table, or a new one in the house the character is at.
    fn chest_here(&self, map: u32, cell: i32, world: &mut World) -> Option<u32> {
        if let Some(id) = world.presence.chests.at(map, cell) {
            return Some(id);
        }
        let house = self.house.at?;
        let def = world.presence.houses.get(house)?;
        if def.inside.0 != map {
            return None;
        }
        let owner = world.presence.houses.state(house)?.owner;
        let id = world.presence.chests.create(house, map, cell, owner);
        crate::persist::save_houses(world);
        Some(id)
    }

    /// Skill 105: the window that sets the code of the chest opens.
    fn chest_lock(&mut self, map: u32, cell: i32, world: &mut World) -> Reply {
        let Some(id) = world.presence.chests.at(map, cell) else { return Reply::default() };
        self.house.prompt = Some(Prompt::LockChest(id));
        Reply { messages: vec![ServerMessage::Code(format!("CK1|{}", houses::CODE_DIGITS))], close: false }
    }

    /// Skill 104 (spec 54 §2.4).
    fn chest_enter(&mut self, map: u32, cell: i32, world: &mut World) -> Reply {
        if self.house.at.is_none() {
            return Reply::default();
        }
        let Some(id) = self.chest_here(map, cell, world) else { return Reply::default() };
        let (Some(me), Some(chest)) = (self.selected, world.presence.chests.get(id).cloned()) else {
            return Reply::default();
        };
        let Some(account) = world.characters.get(me).map(|c| c.account.clone()) else { return Reply::default() };
        let Some(state) = world.presence.houses.state(chest.house) else { return Reply::default() };
        if state.owner.as_deref() == Some(account.as_str()) && chest.owner.as_deref() != Some(account.as_str()) {
            if let Some(c) = world.presence.chests.get_mut(id) {
                c.owner = Some(account.clone());
            }
        }
        let owns = world.presence.chests.get(id).is_some_and(|c| c.owner.as_deref() == Some(account.as_str()));
        let my_guild = world.presence.guilds.of(me).map(|g| g.id);
        let in_guild = state.guild != 0 && my_guild == Some(state.guild);
        let ask = ServerMessage::Code(format!("CK0|{}", houses::CODE_DIGITS));
        if owns || (in_guild && state.allows(houses::CHEST_GUILD_NO_CODE)) {
            self.chest_open(id, world)
        } else if in_guild {
            self.house.prompt = Some(Prompt::Chest(id));
            Reply { messages: vec![ask], close: false }
        } else if my_guild.is_none() && state.allows(houses::CHEST_OTHERS_CANNOT_OPEN) {
            Reply { messages: vec![ServerMessage::ServerNotice(GUILD_ONLY.to_owned())], close: false }
        } else if world.presence.chests.get(id).is_some_and(|c| c.owner.is_some()) {
            // the game does not mark this window as the window of the chest: the code goes to the door (spec 54 §2.8)
            Reply { messages: vec![ask], close: false }
        } else {
            Reply::default()
        }
    }

    /// The chest opens for the character: `ECK5`, its contents, and the code window closes.
    fn chest_open(&mut self, id: u32, world: &mut World) -> Reply {
        let (Some(me), Some(chest)) = (self.selected, world.presence.chests.get(id)) else { return Reply::default() };
        let kamas = i64::try_from(chest.kamas).unwrap_or(i64::MAX);
        world.presence.chests.open_by(id, me);
        self.house.prompt = None;
        self.house.chest = Some(id);
        let items = world.inventories.of(&owner_name(id));
        Reply {
            messages: vec![
                ServerMessage::ExchangeStarted { kind: retro_protocol::inventory::EXCHANGE_BANK, target: None },
                ServerMessage::BankContents { items, kamas },
                ServerMessage::Code("V".to_owned()),
            ],
            close: false,
        }
    }

    /// `KK0|<code>` while the window of a chest is open: opens when the code is the code of the chest (spec 54 §2.4).
    pub(super) fn chest_code(&mut self, id: u32, code: &str, world: &mut World) -> Reply {
        if world.presence.chests.get(id).is_some_and(|c| c.key == code) {
            self.chest_open(id, world)
        } else {
            self.house.prompt = None;
            Reply {
                messages: vec![ServerMessage::Code("KE".to_owned()), ServerMessage::Code("V".to_owned())],
                close: false,
            }
        }
    }

    /// `KK1|<code>` for a chest: only the owner of the chest changes it; the window closes either way.
    pub(super) fn chest_set_code(&mut self, id: u32, code: &str, world: &mut World) -> Reply {
        let account = self.selected.and_then(|me| world.characters.get(me)).map(|c| c.account.clone());
        let mine = world.presence.chests.get(id).is_some_and(|c| c.owner.is_some() && c.owner == account);
        if mine {
            if let Some(c) = world.presence.chests.get_mut(id) {
                c.key = code.to_owned();
            }
            crate::persist::save_houses(world);
        }
        self.house.prompt = None;
        Reply { messages: vec![ServerMessage::Code("V".to_owned())], close: false }
    }

    /// `EV` with a chest open.
    pub(super) fn chest_leave(&mut self, world: &mut World) -> Reply {
        self.chest_closed(world);
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }

    /// The character no longer has a chest open (it left, or the connection closed).
    pub(super) fn chest_closed(&mut self, world: &mut World) {
        self.house.chest = None;
        if let Some(me) = self.selected {
            world.presence.chests.close_for(me);
        }
    }

    /// Tells the other characters that have the chest open.
    fn chest_tell_others(&self, id: u32, message: ServerMessage, world: &World) {
        for viewer in world.presence.chests.viewers(id) {
            if Some(viewer) != self.selected {
                world.presence.send_to_player(viewer, message.clone());
            }
        }
    }

    /// `EMG<kamas>` (spec 54 §2.6).
    pub(super) fn chest_kamas(&mut self, kamas: i64, world: &mut World) -> Reply {
        let (Some(me), Some(id)) = (self.selected, self.house.chest) else { return Reply::default() };
        if kamas == 0 {
            return Reply::default();
        }
        let mine = world.characters.get(me).map_or(0, |c| c.kamas);
        let held = world.presence.chests.get(id).map_or(0, |c| c.kamas);
        let moved = kamas.unsigned_abs().min(if kamas > 0 { mine } else { held });
        let (mine, held) = if kamas > 0 { (mine - moved, held + moved) } else { (mine + moved, held - moved) };
        if let Some(c) = world.characters.get_mut(me) {
            c.kamas = mine;
        }
        if let Some(c) = world.presence.chests.get_mut(id) {
            c.kamas = held;
        }
        crate::persist::save(world);
        crate::persist::save_houses(world);
        let total = ServerMessage::BankKamas(i64::try_from(held).unwrap_or(i64::MAX));
        self.chest_tell_others(id, total.clone(), world);
        let mut messages = Vec::new();
        if let Some(c) = world.characters.get(me) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        messages.push(total);
        Reply { messages, close: false }
    }

    /// `EMO+<object>|<quantity>` puts an object of the bag in the chest, `EMO-` takes one out (spec 54 §2.6).
    pub(super) fn chest_item(&mut self, add: bool, item: u32, quantity: u32, world: &mut World) -> Reply {
        let (Some(me), Some(id)) = (self.selected, self.house.chest) else { return Reply::default() };
        let Some(name) = world.characters.get(me).map(|c| c.name.clone()) else { return Reply::default() };
        if quantity == 0 {
            return Reply::default();
        }
        let vault = owner_name(id);
        let (from, to) = if add { (&name, &vault) } else { (&vault, &name) };
        let Some(source) =
            world.inventories.of(from).into_iter().find(|o| o.id == item && (!add || o.position.is_none()))
        else {
            return Reply::default();
        };
        if add {
            if chests::has_owner_effect(&source.effects) {
                return Reply::default();
            }
            let more_kind = world.inventories.similar(to, source.model, &source.effects).is_none();
            if more_kind && world.inventories.of(to).len() >= chests::MOST_OBJECTS {
                return Reply { messages: vec![im_message("1153", None)], close: false };
            }
        }
        let moved = quantity.min(source.quantity);
        let whole = moved == source.quantity;
        let same = world.inventories.similar(to, source.model, &source.effects);
        let arrived = match (&same, whole) {
            (Some(s), _) => {
                world.inventories.grow(to, s.id, moved);
                s.id
            }
            (None, true) => {
                world.inventories.insert(to, source.clone());
                source.id
            }
            (None, false) => world.inventories.give(to, source.model, moved, &source.effects),
        };
        let left = world.inventories.take(from, source.id, moved).unwrap_or(0);
        let Some(now) = world.inventories.of(to).into_iter().find(|o| o.id == arrived) else {
            return Reply::default();
        };
        let mut messages = Vec::new();
        let in_chest = if add {
            messages.push(if left == 0 {
                ServerMessage::ItemRemoved(source.id)
            } else {
                ServerMessage::ItemQuantity { id: source.id, quantity: left }
            });
            chest_entry(&now, true)
        } else {
            messages.push(if same.is_some() {
                ServerMessage::ItemQuantity { id: now.id, quantity: now.quantity }
            } else {
                ServerMessage::ItemsAdded(vec![now.clone()])
            });
            if left == 0 {
                chest_entry(&CarriedItem { quantity: 0, ..source.clone() }, false)
            } else {
                chest_entry(&CarriedItem { quantity: left, ..source.clone() }, true)
            }
        };
        self.chest_tell_others(id, in_chest.clone(), world);
        messages.push(in_chest);
        if let Some(c) = world.characters.get(me) {
            messages.push(pods_of(c, world.items, world.inventories));
        }
        crate::persist::save(world);
        Reply { messages, close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::chests::Chests;
    use crate::houses::{Houses, State};
    use crate::session::test_support::*;
    use std::sync::mpsc::Receiver;

    const KEY: &str = "12345678";

    /// Ana (1, account `ana`) and Bia (2, account `bia`); house 1 has its door on the start map (cell 250) and the inside
    /// on map 1002, where chest 1 stands on cell 300 (a chest object) and cell 310 has a chest object the table lacks.
    fn realm_of_chests() -> Realm {
        let mut realm = Realm::new("ana:Ana:2:0:5:-1:-1:-1\nbia:Bia:2:0:5:-1:-1:-1\n");
        realm.maps.set_interactive(1001, vec![(250, 6700), (260, 7350)]);
        realm.maps.set_interactive(1002, vec![(300, 7350), (310, 7351), (320, 7000)]);
        realm.presence.houses = Houses::parse("1:1001:250:1002:100:5000\n").unwrap();
        realm.presence.chests = Chests::parse("1:1:1002:300\n").unwrap();
        realm.items = ItemTable::parse("9101:10:1:1:40::\n9102:10:1:1:100::\n").unwrap();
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

    /// Ana (the owner of the house) and Bia are both inside the house.
    fn inside() -> (Realm, Session, Session, Receiver<ServerMessage>, Receiver<ServerMessage>) {
        let mut realm = realm_of_chests();
        realm.presence.houses.update(1, |s| *s = State::bought_by("ana"));
        realm.presence.houses.update(1, |s| s.key = "7".into());
        let (mut a, ra) = login(&mut realm, "ana", 1, 1);
        let (mut b, rb) = login(&mut realm, "bia", 2, 2);
        realm.handle(&mut a, "GA500250;84");
        realm.handle(&mut b, "GA500250;84");
        realm.handle(&mut b, "KK0|7");
        realm.handle(&mut a, "GI");
        realm.handle(&mut b, "GI");
        heard(&ra);
        heard(&rb);
        (realm, a, b, ra, rb)
    }

    fn code(text: &str) -> ServerMessage {
        ServerMessage::Code(text.to_owned())
    }

    fn kamas(realm: &mut Realm, name: &str, amount: u64) {
        let id = realm.characters.named(name).unwrap().id;
        realm.characters.get_mut(id).unwrap().kamas = amount;
    }

    fn kamas_of(realm: &Realm, name: &str) -> u64 {
        realm.characters.named(name).unwrap().kamas
    }

    /// Ana and Bia in one guild that owns the house and lets its members into the chests without a code.
    fn share_with_bia(realm: &mut Realm) {
        let gid = realm.presence.guilds.create(CharacterId(1), "Bloco", [1, 2, 3, 4], 0).unwrap();
        realm.presence.guilds.get_mut(gid).unwrap().add_member(CharacterId(2), 0);
        realm.presence.houses.update(1, |s| {
            s.guild = gid;
            s.rights = houses::CHEST_GUILD_NO_CODE;
        });
    }

    fn open_by_ana(realm: &mut Realm, a: &mut Session) -> Vec<ServerMessage> {
        realm.handle(a, "GA500300;104").messages
    }

    #[test]
    fn the_owner_opens_the_chest_without_a_code_and_it_becomes_hers() {
        let (mut realm, mut a, ..) = inside();
        let opened = open_by_ana(&mut realm, &mut a);
        assert_eq!(
            opened,
            vec![
                ServerMessage::ExchangeStarted { kind: 5, target: None },
                ServerMessage::BankContents { items: vec![], kamas: 0 },
                code("V"),
            ]
        );
        assert_eq!(realm.presence.chests.get(1).unwrap().owner.as_deref(), Some("ana"));
        assert_eq!(realm.presence.chests.viewers(1), vec![CharacterId(1)]);
        assert_eq!(realm.handle(&mut a, "EV").messages, vec![ServerMessage::ExchangeEnded(String::new())]);
        assert!(realm.presence.chests.viewers(1).is_empty());
    }

    #[test]
    fn a_chest_the_table_lacks_is_made_in_the_house_the_character_is_at_and_only_inside_it() {
        let (mut realm, mut a, ..) = inside();
        assert_eq!(realm.handle(&mut a, "GA500310;104").messages.len(), 3);
        let made = realm.presence.chests.at(1002, 310).expect("made");
        assert_eq!(made, 2);
        assert_eq!(realm.presence.chests.get(2).unwrap().house, 1);
        // a chest object on another map than the inside is not made
        let (mut realm2, mut a2, ..) = inside();
        realm2.handle(&mut a2, "GA500260;104");
        assert_eq!(realm2.presence.chests.at(1001, 260), None);
        // not at any house: nothing
        let mut realm3 = realm_of_chests();
        let (mut c, _rc) = login(&mut realm3, "ana", 1, 1);
        realm3.maps.set_interactive(1001, vec![(260, 7350)]);
        assert_eq!(realm3.handle(&mut c, "GA500260;104"), Reply::default());
    }

    #[test]
    fn a_trash_can_opens_the_chest_of_its_cell_with_no_code_and_not_while_another_has_it_open() {
        let (mut realm, mut a, mut b, ..) = inside();
        // the trash can has no chest graphic; its chest is in the table, with an owner and a code Ana never typed
        realm.maps.set_interactive(1002, vec![(300, 7350), (310, 7351), (320, 7000), (330, 1531)]);
        realm.presence.chests = crate::chests::Chests::parse("1:1:1002:300\n2:0:1002:330\n").unwrap();
        realm.presence.chests.get_mut(2).unwrap().key = KEY.into();
        assert_eq!(realm.handle(&mut a, "GA500320;153"), Reply::default(), "a cell with no chest in the table");
        let opened = realm.handle(&mut a, "GA500330;153");
        assert!(matches!(opened.messages[0], ServerMessage::ExchangeStarted { .. }), "{opened:?}");
        assert_eq!(a.house.chest, Some(2));
        let busy = realm.handle(&mut b, "GA500330;153");
        assert_eq!(busy.messages, vec![im_message("120", None)]);
        assert_eq!(b.house.chest, None);
    }

    #[test]
    fn an_object_that_is_not_a_chest_is_left_alone() {
        let (mut realm, mut a, ..) = inside();
        assert_eq!(realm.handle(&mut a, "GA500320;104"), Reply::default());
    }

    #[test]
    fn kamas_go_in_and_out_cut_at_what_there_is_and_the_others_with_the_chest_open_hear() {
        let (mut realm, mut a, mut b, _ra, rb) = inside();
        kamas(&mut realm, "Ana", 100);
        share_with_bia(&mut realm);
        open_by_ana(&mut realm, &mut a);
        realm.handle(&mut b, "GA500300;104");
        heard(&rb);
        let put = realm.handle(&mut a, "EMG250").messages;
        assert!(matches!(put[0], ServerMessage::Stats(_)));
        assert_eq!(put[1], ServerMessage::BankKamas(100));
        assert_eq!(kamas_of(&realm, "Ana"), 0);
        assert_eq!(heard(&rb), vec![ServerMessage::BankKamas(100)]);
        let back = realm.handle(&mut a, "EMG-30").messages;
        assert_eq!(back[1], ServerMessage::BankKamas(70));
        assert_eq!(kamas_of(&realm, "Ana"), 30);
        assert_eq!(realm.handle(&mut a, "EMG0"), Reply::default());
        let all = realm.handle(&mut a, "EMG-999").messages;
        assert_eq!(all[1], ServerMessage::BankKamas(0));
        assert_eq!(kamas_of(&realm, "Ana"), 100);
    }

    #[test]
    fn items_go_in_and_out_stack_and_the_other_viewer_hears_each_change() {
        let (mut realm, mut a, mut b, _ra, rb) = inside();
        share_with_bia(&mut realm);
        let item = realm.inventories.give("Ana", 9101, 5, "");
        open_by_ana(&mut realm, &mut a);
        realm.handle(&mut b, "GA500300;104");
        heard(&rb);
        let put = realm.handle(&mut a, &format!("EMO+{item}|2")).messages;
        let in_chest = realm.inventories.of("#1");
        assert_eq!(in_chest.len(), 1);
        let (id, vault) = (in_chest[0].id, in_chest[0].clone());
        assert_eq!(put[0], ServerMessage::ItemQuantity { id: item, quantity: 3 });
        let entry = chest_entry(&vault, true);
        assert_eq!(put[1], entry);
        assert!(matches!(put[2], ServerMessage::Pods { .. }));
        assert_eq!(heard(&rb), vec![entry.clone()]);
        // the rest joins the chest object; the bag object leaves
        let rest = realm.handle(&mut a, &format!("EMO+{item}|99")).messages;
        assert_eq!(rest[0], ServerMessage::ItemRemoved(item));
        assert_eq!(realm.inventories.of("#1")[0].quantity, 5);
        assert!(realm.inventories.of("Ana").is_empty());
        heard(&rb);
        // two out: a new bag object; the chest keeps three
        let out = realm.handle(&mut a, &format!("EMO-{id}|2")).messages;
        let bag = realm.inventories.of("Ana");
        assert_eq!(out[0], ServerMessage::ItemsAdded(bag.clone()));
        assert_eq!(realm.inventories.of("#1")[0].quantity, 3);
        assert_eq!(heard(&rb).len(), 1);
        // the last three: the chest object leaves (EsKO-)
        let last = realm.handle(&mut a, &format!("EMO-{id}|50")).messages;
        assert_eq!(last[0], ServerMessage::ItemQuantity { id: bag[0].id, quantity: 5 });
        assert_eq!(
            last[1],
            ServerMessage::BankItem(TradeItem {
                add: false,
                item: id,
                quantity: 0,
                model: None,
                effects: String::new()
            })
        );
        assert!(realm.inventories.of("#1").is_empty());
    }

    #[test]
    fn a_worn_object_an_object_with_an_owner_written_on_it_and_a_zero_quantity_do_not_go_in() {
        let (mut realm, mut a, ..) = inside();
        let worn = realm.inventories.give("Ana", 9101, 1, "");
        realm.inventories.set_position("Ana", worn, Some(1));
        let bound = realm.inventories.give("Ana", 9102, 1, "3db#0#0#0#Ana");
        let plain = realm.inventories.give("Ana", 9102, 1, "");
        open_by_ana(&mut realm, &mut a);
        assert_eq!(realm.handle(&mut a, &format!("EMO+{worn}|1")), Reply::default());
        assert_eq!(realm.handle(&mut a, &format!("EMO+{bound}|1")), Reply::default());
        assert_eq!(realm.handle(&mut a, &format!("EMO+{plain}|0")), Reply::default());
        assert_eq!(realm.handle(&mut a, "EMO+999|1"), Reply::default());
        assert_eq!(realm.handle(&mut a, &format!("EMO-{plain}|1")), Reply::default(), "not in the chest");
        assert!(realm.inventories.of("#1").is_empty());
    }

    #[test]
    fn a_chest_with_ten_thousand_kinds_takes_no_new_kind_but_still_takes_more_of_one_it_has() {
        let (mut realm, mut a, ..) = inside();
        for model in 0..10_000u32 {
            realm.inventories.give("#1", 20_000 + model, 1, "");
        }
        let new_kind = realm.inventories.give("Ana", 9101, 1, "");
        open_by_ana(&mut realm, &mut a);
        let refused = realm.handle(&mut a, &format!("EMO+{new_kind}|1")).messages;
        assert_eq!(refused.len(), 1);
        assert_eq!(realm.inventories.of("Ana").len(), 1);
        let known = realm.inventories.give("Ana", 20_000, 2, "");
        assert!(realm.handle(&mut a, &format!("EMO+{known}|2")).messages.len() > 1);
    }

    #[test]
    fn the_owner_sets_the_code_of_the_chest_and_another_account_cannot() {
        let (mut realm, mut a, mut b, ..) = inside();
        realm.presence.chests.get_mut(1).unwrap().owner = Some("ana".into());
        assert_eq!(realm.handle(&mut b, "GA500300;105").messages, vec![code("CK1|8")]);
        assert_eq!(realm.handle(&mut b, "KK1|9999").messages, vec![code("V")]);
        assert_eq!(realm.presence.chests.get(1).unwrap().key, "-");
        realm.handle(&mut a, "GA500300;105");
        assert_eq!(realm.handle(&mut a, &format!("KK1|{KEY}")).messages, vec![code("V")]);
        assert_eq!(realm.presence.chests.get(1).unwrap().key, KEY);
        assert_eq!(realm.handle(&mut a, "KK1|1"), Reply::default(), "no window is open");
    }

    #[test]
    fn a_member_of_the_house_guild_opens_by_the_rights_and_the_code_of_the_chest() {
        let (mut realm, mut a, mut b, ..) = inside();
        let gid = realm.presence.guilds.create(CharacterId(1), "Bloco", [1, 2, 3, 4], 0).unwrap();
        realm.presence.guilds.get_mut(gid).unwrap().add_member(CharacterId(2), 0);
        realm.presence.houses.update(1, |s| s.guild = gid);
        realm.presence.chests.get_mut(1).unwrap().owner = Some("ana".into());
        realm.presence.chests.get_mut(1).unwrap().key = KEY.into();
        // without the right: asked for the code of the chest; a wrong one fails, the right one opens
        assert_eq!(realm.handle(&mut b, "GA500300;104").messages, vec![code("CK0|8")]);
        assert_eq!(realm.handle(&mut b, "KK0|0000").messages, vec![code("KE"), code("V")]);
        realm.handle(&mut b, "GA500300;104");
        assert_eq!(realm.handle(&mut b, &format!("KK0|{KEY}")).messages.len(), 3);
        realm.handle(&mut b, "EV");
        // with the right: opens at once
        realm.presence.houses.update(1, |s| s.rights = houses::CHEST_GUILD_NO_CODE);
        assert_eq!(realm.handle(&mut b, "GA500300;104").messages.len(), 3);
        realm.handle(&mut b, "EV");
        let _ = &mut a;
    }

    #[test]
    fn a_visitor_without_a_guild_is_told_it_is_for_the_guild_or_gets_a_window_whose_code_goes_to_the_door() {
        let (mut realm, _a, mut b, ..) = inside();
        realm.presence.chests.get_mut(1).unwrap().owner = Some("ana".into());
        realm.presence.chests.get_mut(1).unwrap().key = KEY.into();
        // the chest code window: the code is read as the code of the door
        assert_eq!(realm.handle(&mut b, "GA500300;104").messages, vec![code("CK0|8")]);
        assert_eq!(realm.handle(&mut b, &format!("KK0|{KEY}")).messages, vec![code("KE"), code("V")]);
        assert!(realm.presence.chests.viewers(1).is_empty());
        realm.presence.houses.update(1, |s| s.rights = houses::CHEST_OTHERS_CANNOT_OPEN);
        let told = realm.handle(&mut b, "GA500300;104").messages;
        assert!(matches!(told.as_slice(), [ServerMessage::ServerNotice(_)]));
        // a chest with nobody as owner does nothing
        realm.presence.houses.update(1, |s| s.rights = 0);
        realm.presence.chests.get_mut(1).unwrap().owner = None;
        assert_eq!(realm.handle(&mut b, "GA500300;104"), Reply::default());
    }

    #[test]
    fn buying_the_house_empties_its_chests_into_the_bank_of_the_old_owner_and_resets_them() {
        let mut realm = realm_of_chests();
        realm.presence.houses.update(1, |s| {
            *s = State::bought_by("ana");
            s.sale = 5000;
        });
        {
            let c = realm.presence.chests.get_mut(1).unwrap();
            c.owner = Some("ana".into());
            c.key = KEY.into();
            c.kamas = 300;
        }
        realm.inventories.give("#1", 9101, 4, "");
        realm.inventories.give("@ana", 9101, 1, "");
        kamas(&mut realm, "Bia", 6000);
        let (mut b, _rb) = login(&mut realm, "bia", 2, 2);
        realm.handle(&mut b, "GA500250;97");
        realm.handle(&mut b, "hB");
        assert_eq!(realm.banks.lock().unwrap().get("ana"), 5300);
        assert!(realm.inventories.of("#1").is_empty());
        assert_eq!(
            realm.inventories.of("@ana").iter().map(|i| (i.model, i.quantity)).collect::<Vec<_>>(),
            vec![(9101, 5)]
        );
        let c = realm.presence.chests.get(1).unwrap();
        assert_eq!((c.owner.as_deref(), c.key.as_str(), c.kamas), (Some("bia"), "-", 0));
    }

    #[test]
    fn leaving_or_closing_forgets_the_open_chest_and_the_moves_then_go_to_the_ordinary_trade() {
        let (mut realm, mut a, ..) = inside();
        let item = realm.inventories.give("Ana", 9101, 1, "");
        open_by_ana(&mut realm, &mut a);
        realm.handle(&mut a, "EV");
        assert_eq!(realm.handle(&mut a, &format!("EMO+{item}|1")), Reply::default(), "no chest and no trade open");
        open_by_ana(&mut realm, &mut a);
        let mut world = world_of(&mut realm);
        a.disconnected(&mut world);
        assert!(realm.presence.chests.viewers(1).is_empty());
    }
}
