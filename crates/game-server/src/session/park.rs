//! The mount paddock in the session (spec 52 §7): buying and selling it (`Rb`, `Rs`, `Rv`), taking a breeding object off
//! (`Ro`), the notice of the paddock to the map, and the moves between the stable and the pen (`Ef`). The rules of what
//! happens to the mounts are in `crate::breeding`; the state of the mounts is in `crate::mounts`.

use super::*;
use crate::breeding::{self, Delivery};
use crate::guilds;
use crate::mounts;
use retro_game::texts;
use retro_protocol::map::GroundObject;

/// The effect of a breeding object that holds its durability (written as `32c####<hex>`).
const EFFECT_DURABILITY: &str = "32c";
/// A guild must be this old (seconds) before it buys a paddock.
const MINIMUM_GUILD_AGE: u64 = 3600;
/// How many levels of the guild give one paddock.
const LEVELS_PER_PADDOCK: u32 = 10;

fn info(code: &str) -> ServerMessage {
    ServerMessage::Info { code: code.into(), params: None }
}

/// The durability an object carries and the most it can have, from its effects (`32c#<most>#<now>#<most>`, in hexadecimal;
/// the form `32c####<now>` has only the durability, and then the most comes from the effects of the model). An object
/// with none is new: it has all the durability its model gives, and 0 for a model with none.
fn durability_of(effects: &str, model_effects: Option<&str>) -> (i32, i32) {
    let find = |text: &str| -> Option<Vec<String>> {
        text.split(',')
            .find(|e| e.split('#').next() == Some(EFFECT_DURABILITY))
            .map(|e| e.split('#').map(str::to_owned).collect())
    };
    let hex = |s: Option<&String>| s.filter(|s| !s.is_empty()).and_then(|s| i32::from_str_radix(s, 16).ok());
    let model_max = model_effects.and_then(find).and_then(|f| hex(f.get(1)));
    match find(effects) {
        Some(f) => {
            let now = hex(f.get(2)).or_else(|| hex(f.last())).unwrap_or(0);
            let max = hex(f.get(1)).or(model_max).unwrap_or(now);
            (now.min(max), max)
        }
        None => (model_max.unwrap_or(0), model_max.unwrap_or(0)),
    }
}

fn seconds() -> u64 {
    u64::try_from(super::pet::unix_ms() / 1000).unwrap_or(0)
}

impl Session {
    /// `gf<map>`: goes to a paddock of the guild, spending one item of model [`breeding::GUILD_PADDOCK_ITEM`] (spec 53 §5.6).
    pub(super) fn guild_paddock_teleport(&mut self, map: u32, world: &mut World) -> Reply {
        let Some(id) = self.selected else { return Reply::default() };
        let Some(name) = world.characters.get(id).map(|c| c.name.clone()) else { return Reply::default() };
        let refuse = |code: &str| Reply { messages: vec![info(code)], close: false };
        let my_guild = world.presence.guilds.of(id).map(|g| g.id);
        if my_guild.is_some() && (self.fight.is_some() || self.talk.is_some() || self.shop.is_some() || self.bank) {
            return Reply::default();
        }
        let Some(paddock) = world.paddocks.get(map).filter(|p| p.cell > 0) else { return Reply::default() };
        let item = world.inventories.of(&name).into_iter().find(|o| o.model == breeding::GUILD_PADDOCK_ITEM);
        let owner = world.inventories.mounts().park(map).and_then(|p| p.guild);
        if let Err(code) = breeding::guild_paddock_check(my_guild, owner, item.is_some()) {
            return refuse(code);
        }
        let Some(item) = item else { return Reply::default() };
        world.inventories.take(&name, item.id, 1);
        let gone =
            ServerMessage::Info { code: "022".into(), params: Some(format!("1~{}", breeding::GUILD_PADDOCK_ITEM)) };
        let mut reply = self.change_map(id, crate::maps::Exit { map, cell: paddock.cell, side: None }, world);
        reply.messages.insert(0, gone);
        crate::persist::save(world);
        reply
    }

    /// The mounts out in the pen of the paddock of `map`, as the actors of the map: they stand on the cell where the mounts
    /// of the paddock start.
    pub(super) fn pen_actors(world: &World, map: u32) -> Vec<ActorChange> {
        let Some(paddock) = world.paddocks.get(map) else { return Vec::new() };
        let mounts = world.inventories.mounts();
        mounts
            .raising_ids(map)
            .into_iter()
            .filter_map(|id| mounts.get(id))
            .map(|m| ActorChange::Enter(breeding::pen_actor(m, m.pen_cell.unwrap_or(paddock.mount_cell))))
            .collect()
    }

    /// The notice of the paddock of `map` as the players left it (spec 52 §7.1), None when the map has no paddock.
    pub(super) fn paddock_notice(world: &World, map: u32) -> Option<ServerMessage> {
        let state = world.inventories.mounts().park(map);
        let guild = state.and_then(|s| s.guild).and_then(|id| world.presence.guilds.get(id));
        world.paddocks.notice_for(map, state, guild).map(ServerMessage::PaddockNotice)
    }

    /// The notice goes to everybody on the map, the character included (the caller puts it in its own reply).
    fn paddock_refresh(&self, world: &World, map: u32) -> Option<ServerMessage> {
        let notice = Self::paddock_notice(world, map)?;
        world.presence.send_to_map(map, self.link, notice.clone());
        Some(notice)
    }

    /// `Rb`: the guild of the character buys the paddock of the map (spec 52 §7.1). The panel closes first.
    pub(super) fn park_buy(&mut self, world: &mut World) -> Reply {
        let mut out = vec![ServerMessage::MountPanelClosed];
        let (Some(me), Some((map, _))) = (self.selected, self.place) else { return Reply::default() };
        let Some(paddock) = world.paddocks.get(map) else { return Reply { messages: out, close: false } };
        let state = world.inventories.mounts().park(map).cloned().unwrap_or_default();
        let price = state.price_or(paddock.base_price);
        let refusal = (|| {
            if price == 0 {
                return Some(info("197"));
            }
            let Some((guild, member)) = world.presence.guilds.member(me) else { return Some(info("1135")) };
            if member.rank != guilds::RANK_LEADER {
                return Some(info("198"));
            }
            if seconds().saturating_sub(guild.created) <= MINIMUM_GUILD_AGE {
                return Some(ServerMessage::ServerNotice(texts::park_buy_wait().to_owned()));
            }
            let most = (guild.level / LEVELS_PER_PADDOCK) as usize;
            if world.inventories.mounts().parks_of_guild(guild.id) >= most {
                return Some(info("1103"));
            }
            if world.characters.get(me).is_none_or(|c| c.kamas < u64::from(price)) {
                return Some(info("182"));
            }
            None
        })();
        if let Some(message) = refusal {
            out.push(message);
            return Reply { messages: out, close: false };
        }
        let Some(guild) = world.presence.guilds.of(me).map(|g| g.id) else {
            return Reply { messages: out, close: false };
        };
        if let Some(c) = world.characters.get_mut(me) {
            c.kamas -= u64::from(price);
        }
        if let Some(seller) = state.owner {
            self.pay_seller(world, seller, price);
        }
        let park = world.inventories.mounts_mut().park_mut(map);
        park.price = Some(0);
        park.owner = Some(me);
        park.guild = Some(guild);
        out.extend(self.paddock_refresh(world, map));
        crate::persist::save(world);
        crate::persist::save_paddocks(world);
        Reply { messages: out, close: false }
    }

    /// The old owner is paid into the bank of its account and told if it is in the game.
    fn pay_seller(&self, world: &World, seller: CharacterId, price: u32) {
        let Some(account) = world.characters.get(seller).map(|c| c.account.clone()) else { return };
        {
            let mut banks = world.banks.lock().unwrap_or_else(|p| p.into_inner());
            let now = banks.get(&account);
            banks.set(&account, now + i64::from(price));
        }
        world.presence.send_to_player(seller, ServerMessage::ServerNotice(texts::park_sold(u64::from(price))));
    }

    /// `Rs<price>`: the owner puts the paddock up for sale (spec 52 §7.1); the paddock must be empty.
    pub(super) fn park_sell(&mut self, price: u32, world: &mut World) -> Reply {
        let mut out = vec![ServerMessage::MountPanelClosed];
        let (Some(me), Some((map, _))) = (self.selected, self.place) else { return Reply::default() };
        if world.paddocks.get(map).is_none() {
            return Reply { messages: out, close: false };
        }
        if world.inventories.mounts().in_park(map) > 0 {
            out.push(ServerMessage::ServerNotice(texts::park_not_empty().to_owned()));
            return Reply { messages: out, close: false };
        }
        match world.inventories.mounts().park(map).and_then(|p| p.owner) {
            None => out.push(info("194")),
            Some(owner) if owner != me => out.push(info("195")),
            Some(_) => {
                world.inventories.mounts_mut().park_mut(map).price = Some(price);
                out.extend(self.paddock_refresh(world, map));
                crate::persist::save(world);
                crate::persist::save_paddocks(world);
            }
        }
        Reply { messages: out, close: false }
    }

    /// `Rv`: the panel closes.
    pub(super) fn park_close_panel(&mut self) -> Reply {
        Reply { messages: vec![ServerMessage::MountPanelClosed], close: false }
    }

    /// `OU<object>|<target>|<cell>`: a breeding object is put on a cell of the paddock of the map (spec 52 §7.2); any other
    /// object is used as `OU<object>` is.
    pub(super) fn use_item_at(&mut self, id: u32, cell: i32, world: &mut World) -> Reply {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else { return Reply::default() };
        let Some(name) = world.characters.get(me).map(|c| c.name.clone()) else { return Reply::default() };
        let Some(item) = world.inventories.of(&name).into_iter().find(|i| i.id == id && i.position.is_none()) else {
            return Reply::default();
        };
        if breeding::kind_of(item.model).is_none() {
            return self.use_item(id, world);
        }
        let Some(paddock) = world.paddocks.get(map).cloned() else { return Reply::default() };
        if self.fight.is_some() {
            return Reply::default();
        }
        let (durability, max) = durability_of(&item.effects, world.items.get(item.model).map(|m| m.effects.as_str()));
        let (has_guild, may_arrange) =
            world.presence.guilds.member(me).map_or((false, false), |(_, m)| (true, m.can(guilds::SET_PADDOCKS)));
        let object = breeding::ParkObject { model: item.model, owner: me, durability, max };
        let placed = world.inventories.mounts_mut().park_mut(map).place(
            cell,
            object,
            &paddock.object_cells,
            paddock.most_objects,
            has_guild,
            may_arrange,
        );
        match placed {
            Err(breeding::PlaceRefusal::NoGuild | breeding::PlaceRefusal::BadCell) => {
                return Reply { messages: vec![ServerMessage::Nothing], close: false }
            }
            Err(breeding::PlaceRefusal::NoRight) => return Reply { messages: vec![info("193")], close: false },
            Err(breeding::PlaceRefusal::Full) => return Reply { messages: vec![info("1107")], close: false },
            Ok(()) => {}
        }
        let left = world.inventories.take(&name, id, 1).unwrap_or(0);
        let mut out = vec![
            ServerMessage::Info { code: "022".into(), params: Some(format!("1~{}", item.model)) },
            if left == 0 { ServerMessage::ItemRemoved(id) } else { ServerMessage::ItemQuantity { id, quantity: left } },
        ];
        let shown = ServerMessage::GroundObject(GroundObject {
            placed: true,
            cell: CellId(cell as u16),
            rest: vec![item.model.to_string(), "1".into(), durability.to_string(), max.to_string()],
        });
        world.presence.send_to_map(map, self.link, shown.clone());
        out.push(shown);
        out.extend(gather_sheet(world.characters, world.items, me.0, false, world.inventories));
        crate::persist::save(world);
        crate::persist::save_paddocks(world);
        Reply { messages: out, close: false }
    }

    /// `Ro<cell>`: a member with the right to arrange the paddock takes the breeding object off the cell; it comes back to
    /// the bag with the durability it has left, and the map is told the cell is empty (spec 52 §7.2).
    pub(super) fn park_remove_object(&mut self, cell: i32, world: &mut World) -> Reply {
        let (Some(me), Some((map, _))) = (self.selected, self.place) else { return Reply::default() };
        if world.paddocks.get(map).is_none() {
            return Reply::default();
        }
        let Some((_, member)) = world.presence.guilds.member(me) else {
            return Reply { messages: vec![ServerMessage::Nothing], close: false };
        };
        if !member.can(guilds::SET_PADDOCKS) {
            return Reply { messages: vec![info("193")], close: false };
        }
        let Some(object) = world.inventories.mounts_mut().park_mut(map).objects.remove(&cell) else {
            return Reply::default();
        };
        let Some(owner) = world.characters.get(me).map(|c| c.name.clone()) else { return Reply::default() };
        let effects = format!("{EFFECT_DURABILITY}####{:x}", object.durability.max(0));
        let id = world.inventories.add(&owner, object.model, 1, &effects);
        let mut out = Vec::new();
        if let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == id) {
            out.push(ServerMessage::ItemsAdded(vec![item]));
        }
        let gone = ServerMessage::GroundObject(GroundObject {
            placed: true,
            cell: CellId(cell as u16),
            rest: vec!["0".to_owned(), "0".to_owned()],
        });
        world.presence.send_to_map(map, self.link, gone.clone());
        out.push(gone);
        crate::persist::save(world);
        crate::persist::save_paddocks(world);
        Reply { messages: out, close: false }
    }

    /// Whether the stable of the paddock is full for the character: 100 mounts of its own (nobody owns the paddock) or 100
    /// in all (somebody does).
    fn stable_is_full(&self, world: &World, map: u32, who: &str) -> bool {
        let mounts = world.inventories.mounts();
        let owned = mounts.park(map).is_some_and(|p| p.owner.is_some());
        let held = if owned {
            mounts.in_park_ids(map).iter().filter(|id| mounts.get(**id).is_some_and(|m| !m.raising)).count()
        } else {
            mounts.stabled(who, map).len()
        };
        held >= mounts::STABLE_SIZE
    }

    /// Whether the pen of the paddock is full for the character: as many mounts out as the paddock has room for (its own
    /// when nobody owns the paddock).
    fn pen_is_full(&self, world: &World, map: u32, who: &str) -> bool {
        let mounts = world.inventories.mounts();
        let size = world.paddocks.get(map).map_or(0, |p| p.size as usize);
        let owned = mounts.park(map).is_some_and(|p| p.owner.is_some());
        let out = if owned { mounts.raising_ids(map).len() } else { mounts.raised(who, map).len() };
        out >= size
    }

    /// The map of the paddock sees a mount go out to the pen or come back (`GM|+`, `GM|-`). The character itself is told in
    /// its reply when it stands on that map.
    fn tell_pen_map(&self, world: &World, map: u32, change: ActorChange, out: &mut Vec<ServerMessage>) {
        let message = ServerMessage::MapActors(vec![change]);
        if self.place.map(|p| p.0) == Some(map) {
            out.push(message.clone());
        }
        match self.link {
            Some(conn) => world.presence.send_to_map(map, Some(conn), message),
            None => world.presence.send_to_map(map, None, message),
        }
    }

    /// `Ef<action><number>` with the stable open: `p` sends a mount of the stable out to the pen, `g` takes it back.
    pub(super) fn pen_move(&mut self, action: char, number: u32, world: &mut World) -> Reply {
        if !self.stable {
            return Reply::default();
        }
        let (Some(cid), Some(map)) = (self.selected, self.stable_paddock(world)) else { return Reply::default() };
        let Some(owner) = world.characters.get(cid).map(|c| c.name.clone()) else { return Reply::default() };
        let now = super::pet::now(world);
        let mut out = Vec::new();
        match action {
            'p' => {
                let in_stable = world.inventories.mounts().stabled(&owner, map).iter().any(|m| m.id == number);
                if !in_stable {
                    return Reply::default();
                }
                if self.pen_is_full(world, map, &owner) {
                    return Reply { messages: vec![info("1107")], close: false };
                }
                if let Some(m) = world.inventories.mounts_mut().get_mut(number) {
                    m.raising = true;
                    m.pen_cell = None;
                    out.push(ServerMessage::PenEntry { kind: '+', text: m.packet(now) });
                }
                out.push(ServerMessage::StableEntry { kind: '-', text: number.to_string() });
                let cell = world.paddocks.get(map).map_or(0, |p| p.mount_cell);
                let actor = world.inventories.mounts().get(number).map(|m| breeding::pen_actor(m, cell));
                if let Some(actor) = actor {
                    self.tell_pen_map(world, map, ActorChange::Enter(actor), &mut out);
                }
            }
            'g' => {
                let in_pen = world.inventories.mounts().raised(&owner, map).iter().any(|m| m.id == number);
                if !in_pen {
                    return Reply::default();
                }
                if self.stable_is_full(world, map, &owner) {
                    return Reply { messages: vec![info("1105")], close: false };
                }
                out.push(ServerMessage::PenEntry { kind: '-', text: number.to_string() });
                if let Some(m) = world.inventories.mounts_mut().get_mut(number) {
                    m.raising = false;
                    let kind = if m.size == 50 { '~' } else { '+' };
                    out.push(ServerMessage::StableEntry { kind, text: m.packet(now) });
                }
                self.tell_pen_map(world, map, ActorChange::Leave(i64::from(number)), &mut out);
            }
            _ => return Reply::default(),
        }
        crate::persist::save(world);
        Reply { messages: out, close: false }
    }

    /// The young that are due when the stable opens (spec 52 §7.4): for each mother of the paddock, the birth (`Im1111`
    /// with how many), and the loss (`Im1112`); a wild mother is told by `Im0112`.
    pub(super) fn park_births(&mut self, world: &mut World, map: u32, who: &str) -> Vec<ServerMessage> {
        let now = super::pet::now(world);
        let mut rng = crate::item_roll::ItemRng::seeded(now as u64);
        let deliveries = breeding::deliver(world.inventories.mounts_mut(), map, now, &mut |lo, hi| rng.range(lo, hi));
        let mut out = Vec::new();
        for delivery in deliveries {
            match delivery {
                Delivery::Born { owner, young, mother } => {
                    if owner != who {
                        continue;
                    }
                    out.push(ServerMessage::Info { code: "1111".into(), params: Some(young.len().to_string()) });
                    if self.stable_is_full(world, map, who) {
                        out.push(info("1105"));
                    }
                    if world.inventories.mounts().get(mother).is_none() {
                        out.push(ServerMessage::Info { code: "0112".into(), params: Some(String::new()) });
                    }
                }
                Delivery::Lost { owner, .. } if owner == who => out.push(info("1112")),
                Delivery::Lost { .. } => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::breeding::ParkObject;
    use crate::mounts::Mount;
    use retro_protocol::ClientMessage as C;

    const BASE: u32 = 800_000;

    /// A realm with a paddock on the map where Bow stands (base price 800000, size 2, 3 objects at most, the cell 50
    /// takes an object), Bow with a million kamas, level 60, leader of a guild founded long ago and of level 30.
    fn realm_with_paddock() -> (Realm, Session, u32) {
        let mut realm = Realm::new("conta:Bow:2:0:60:-1:-1:-1\n");
        let mut s = enter(&mut realm);
        let map = s.place.unwrap().0;
        realm.paddocks = crate::paddocks::Paddocks::parse(&format!("{map}:50:2:{BASE}:60:70:50;51:3\n")).unwrap();
        let bow = realm.characters.named("Bow").unwrap().id;
        realm.characters.get_mut(bow).unwrap().kamas = 1_000_000;
        let guild = realm.presence.guilds.create(bow, "Guilda", [1, 2, 3, 4], 0).unwrap();
        realm.presence.guilds.get_mut(guild).unwrap().level = 30;
        s.stable = false;
        (realm, s, map)
    }

    fn sent(realm: &mut Realm, s: &mut Session, msg: C) -> Vec<ServerMessage> {
        realm.handle(s, &msg.write()).messages
    }

    fn info_codes(messages: &[ServerMessage]) -> Vec<String> {
        messages
            .iter()
            .filter_map(|m| match m {
                ServerMessage::Info { code, .. } => Some(code.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn rv_closes_the_panel() {
        let (mut realm, mut s, _) = realm_with_paddock();
        assert_eq!(sent(&mut realm, &mut s, C::MountClosePanel), vec![ServerMessage::MountPanelClosed]);
    }

    #[test]
    fn rb_buys_the_paddock_for_the_guild_and_tells_the_map() {
        let (mut realm, mut s, map) = realm_with_paddock();
        let bow = realm.characters.named("Bow").unwrap().id;
        let out = sent(&mut realm, &mut s, C::MountBuyPark);
        assert_eq!(out[0], ServerMessage::MountPanelClosed);
        let emblem = realm.presence.guilds.of(bow).unwrap().emblem.clone();
        assert!(out.contains(&ServerMessage::PaddockNotice(format!("{};0;2;3;Guilda;{emblem}", bow.0))), "{out:?}");
        assert_eq!(realm.characters.get(bow).unwrap().kamas, 1_000_000 - u64::from(BASE));
        let park = realm.inventories.mounts().park(map).unwrap();
        assert_eq!((park.owner, park.price), (Some(bow), Some(0)));
        // bought and not for sale: a second purchase says so
        let again = sent(&mut realm, &mut s, C::MountBuyPark);
        assert_eq!(info_codes(&again), vec!["197"]);
    }

    #[test]
    fn rb_refuses_without_guild_rank_age_room_or_kamas() {
        let (mut realm, mut s, _) = realm_with_paddock();
        let bow = realm.characters.named("Bow").unwrap().id;
        realm.characters.get_mut(bow).unwrap().kamas = 10;
        assert_eq!(info_codes(&sent(&mut realm, &mut s, C::MountBuyPark)), vec!["182"]);
        realm.characters.get_mut(bow).unwrap().kamas = 1_000_000;
        realm.presence.guilds.of_mut(bow).unwrap().level = 9;
        assert_eq!(info_codes(&sent(&mut realm, &mut s, C::MountBuyPark)), vec!["1103"]);
        realm.presence.guilds.of_mut(bow).unwrap().level = 30;
        let created = realm.presence.guilds.of(bow).unwrap().created;
        realm.presence.guilds.of_mut(bow).unwrap().created = seconds();
        let young = sent(&mut realm, &mut s, C::MountBuyPark);
        assert!(young.contains(&ServerMessage::ServerNotice(texts::park_buy_wait().into())), "{young:?}");
        realm.presence.guilds.of_mut(bow).unwrap().created = created;
        realm.presence.guilds.of_mut(bow).unwrap().members.get_mut(&bow).unwrap().rank = 3;
        assert_eq!(info_codes(&sent(&mut realm, &mut s, C::MountBuyPark)), vec!["198"]);
        realm.presence.guilds.remove_member(bow);
        assert_eq!(info_codes(&sent(&mut realm, &mut s, C::MountBuyPark)), vec!["1135"]);
    }

    #[test]
    fn rs_sells_only_an_empty_paddock_of_the_owner() {
        let (mut realm, mut s, map) = realm_with_paddock();
        assert_eq!(info_codes(&sent(&mut realm, &mut s, C::MountSellPark(5))), vec!["194"], "nobody owns it");
        sent(&mut realm, &mut s, C::MountBuyPark);
        let out = sent(&mut realm, &mut s, C::MountSellPark(900_000));
        assert!(out.iter().any(|m| matches!(m, ServerMessage::PaddockNotice(t) if t.contains(";900000;"))), "{out:?}");
        assert_eq!(realm.inventories.mounts().park(map).unwrap().price, Some(900_000));
        // a mount in the stable blocks the sale
        let mut mount = Mount::new(1, "Bow", 10, 0, false);
        mount.stable = Some(map);
        realm.inventories.mounts_mut().insert(mount);
        let blocked = sent(&mut realm, &mut s, C::MountSellPark(1));
        assert!(blocked.contains(&ServerMessage::ServerNotice(texts::park_not_empty().into())), "{blocked:?}");
        realm.inventories.mounts_mut().park_mut(map).owner = Some(CharacterId(99));
        realm.inventories.mounts_mut().remove(1);
        assert_eq!(info_codes(&sent(&mut realm, &mut s, C::MountSellPark(1))), vec!["195"]);
    }

    #[test]
    fn rb_pays_the_old_owner_into_the_bank_of_its_account() {
        let mut realm = Realm::new("conta:Bow:2:0:60:-1:-1:-1\nvende:Seller:2:0:60:-1:-1:-1\n");
        let mut s = enter(&mut realm);
        let map = s.place.unwrap().0;
        realm.paddocks = crate::paddocks::Paddocks::parse(&format!("{map}:50:2:{BASE}:60:70:50;51:3\n")).unwrap();
        let (bow, seller) = (realm.characters.named("Bow").unwrap().id, realm.characters.named("Seller").unwrap().id);
        realm.characters.get_mut(bow).unwrap().kamas = 2_000_000;
        let guild = realm.presence.guilds.create(bow, "Guilda", [1, 2, 3, 4], 0).unwrap();
        realm.presence.guilds.get_mut(guild).unwrap().level = 30;
        let park = realm.inventories.mounts_mut().park_mut(map);
        (park.owner, park.price) = (Some(seller), Some(1_500_000));
        sent(&mut realm, &mut s, C::MountBuyPark);
        assert_eq!(realm.banks.lock().unwrap().get("vende"), 1_500_000);
        assert_eq!(realm.characters.get(bow).unwrap().kamas, 500_000);
    }

    #[test]
    fn ro_takes_the_object_off_with_its_durability_and_needs_the_right() {
        let (mut realm, mut s, map) = realm_with_paddock();
        let bow = realm.characters.named("Bow").unwrap().id;
        let object = ParkObject { model: 7590, owner: bow, durability: 12, max: 100 };
        realm.inventories.mounts_mut().park_mut(map).objects.insert(50, object);
        let set_rights = |realm: &mut Realm, r: u32| {
            realm.presence.guilds.of_mut(bow).unwrap().members.get_mut(&bow).unwrap().rights = r;
        };
        set_rights(&mut realm, 0);
        assert_eq!(info_codes(&sent(&mut realm, &mut s, C::MountRemoveObject(50))), vec!["193"]);
        set_rights(&mut realm, guilds::SET_PADDOCKS);
        let out = sent(&mut realm, &mut s, C::MountRemoveObject(50));
        assert!(out
            .iter()
            .any(|m| matches!(m, ServerMessage::GroundObject(o) if o.cell == CellId(50) && o.rest == ["0", "0"])));
        let item = realm.inventories.of("Bow").into_iter().find(|i| i.model == 7590).expect("the object is in the bag");
        assert_eq!(item.effects, "32c####c");
        assert!(realm.inventories.mounts().park(map).unwrap().objects.is_empty());
        assert!(sent(&mut realm, &mut s, C::MountRemoveObject(50)).is_empty(), "nothing on the cell now");
    }

    #[test]
    fn ro_without_a_guild_gets_the_empty_answer() {
        let (mut realm, mut s, _) = realm_with_paddock();
        let bow = realm.characters.named("Bow").unwrap().id;
        realm.presence.guilds.remove_member(bow);
        assert_eq!(sent(&mut realm, &mut s, C::MountRemoveObject(50)), vec![ServerMessage::Nothing]);
    }

    #[test]
    fn rp_describes_a_mount_like_rd() {
        let (mut realm, mut s, _) = realm_with_paddock();
        realm.inventories.mounts_mut().insert(Mount::new(4, "Bow", 10, 0, false));
        let by_park = sent(&mut realm, &mut s, C::MountDescribeInPark(4));
        assert_eq!(by_park, sent(&mut realm, &mut s, C::MountDescribe(4)));
        assert!(matches!(by_park[0], ServerMessage::MountDescription(_)));
    }

    #[test]
    fn ef_moves_a_mount_between_the_stable_and_the_pen() {
        let (mut realm, mut s, map) = realm_with_paddock();
        let mut mount = Mount::new(4, "Bow", 10, 0, false);
        mount.stable = Some(map);
        realm.inventories.mounts_mut().insert(mount);
        assert!(sent(&mut realm, &mut s, C::PenMove { action: 'p', id: 4 }).is_empty(), "the stable is closed");
        s.stable = true;
        let out = sent(&mut realm, &mut s, C::PenMove { action: 'p', id: 4 });
        assert!(matches!(&out[0], ServerMessage::PenEntry { kind: '+', .. }), "{out:?}");
        assert_eq!(out[1], ServerMessage::StableEntry { kind: '-', text: "4".into() });
        assert!(realm.inventories.mounts().get(4).unwrap().raising);
        let back = sent(&mut realm, &mut s, C::PenMove { action: 'g', id: 4 });
        assert_eq!(back[0], ServerMessage::PenEntry { kind: '-', text: "4".into() });
        assert!(matches!(&back[1], ServerMessage::StableEntry { kind: '+', .. }));
        assert!(!realm.inventories.mounts().get(4).unwrap().raising);
        assert!(sent(&mut realm, &mut s, C::PenMove { action: 'g', id: 4 }).is_empty(), "not in the pen");
    }

    #[test]
    fn ef_refuses_a_full_pen_with_im1107() {
        let (mut realm, mut s, map) = realm_with_paddock();
        s.stable = true;
        for id in 1..=3 {
            let mut mount = Mount::new(id, "Bow", 10, 0, false);
            mount.stable = Some(map);
            realm.inventories.mounts_mut().insert(mount);
        }
        for id in [1, 2] {
            assert!(!sent(&mut realm, &mut s, C::PenMove { action: 'p', id }).is_empty());
        }
        assert_eq!(info_codes(&sent(&mut realm, &mut s, C::PenMove { action: 'p', id: 3 })), vec!["1107"]);
    }

    #[test]
    fn the_notice_of_a_map_shows_the_owner_and_the_guild_of_the_paddock() {
        let (mut realm, mut s, map) = realm_with_paddock();
        sent(&mut realm, &mut s, C::MountBuyPark);
        let bow = realm.characters.named("Bow").unwrap().id;
        let emblem = realm.presence.guilds.of(bow).unwrap().emblem.clone();
        let again = Session::paddock_notice(&world_of(&mut realm), map);
        assert_eq!(again, Some(ServerMessage::PaddockNotice(format!("{};0;2;3;Guilda;{emblem}", bow.0))));
    }

    #[test]
    fn the_paddock_bought_survives_a_restart_with_owner_price_and_objects() {
        let (mut realm, mut s, map) = realm_with_paddock();
        let store = std::sync::Arc::new(store::Store::in_memory().unwrap());
        realm.characters = std::mem::take(&mut realm.characters).attach(store.clone());
        let bow = realm.characters.named("Bow").unwrap().id;
        sent(&mut realm, &mut s, C::MountBuyPark);
        let loaded = crate::persist::testing::reload(&store);
        let park = loaded.inventories.mounts().park(map).unwrap();
        assert_eq!((park.owner, park.price), (Some(bow), Some(0)));
        let guild = realm.presence.guilds.of(bow).unwrap().id;
        assert_eq!(park.guild, Some(guild));
        // an object and an asking price are written too, and the removal of the object
        let object = ParkObject { model: 7590, owner: bow, durability: 3, max: 5 };
        realm.inventories.mounts_mut().park_mut(map).objects.insert(50, object.clone());
        sent(&mut realm, &mut s, C::MountSellPark(900_000));
        let park = crate::persist::testing::reload(&store).inventories.mounts().park(map).cloned().unwrap();
        assert_eq!((park.price, park.objects.get(&50)), (Some(900_000), Some(&object)));
    }

    #[test]
    fn a_mount_in_the_pen_is_an_actor_of_the_map_for_who_enters_and_who_is_there() {
        let (mut realm, mut s, map) = realm_with_paddock();
        let mut mount = Mount::new(4, "Bow", 10, 0, false);
        mount.stable = Some(map);
        realm.inventories.mounts_mut().insert(mount);
        s.stable = true;
        let out = sent(&mut realm, &mut s, C::PenMove { action: 'p', id: 4 });
        let enters = |messages: &[ServerMessage]| {
            messages
                .iter()
                .filter_map(|m| match m {
                    ServerMessage::MapActors(changes) => Some(changes.clone()),
                    _ => None,
                })
                .flatten()
                .filter_map(|c| match c {
                    ActorChange::Enter(a) if a.id() == Some(4) => Some((a.cell(), a.name().to_owned())),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(enters(&out), vec![(Some(CellId(60)), "SansNom".to_owned())], "{out:?}");
        let entry = sent(&mut realm, &mut s, C::RequestMapContent);
        assert_eq!(enters(&entry), vec![(Some(CellId(60)), "SansNom".to_owned())], "{entry:?}");
        s.stable = true;
        let back = sent(&mut realm, &mut s, C::PenMove { action: 'g', id: 4 });
        assert!(
            back.iter().any(|m| matches!(m, ServerMessage::MapActors(c) if c == &[ActorChange::Leave(4)])),
            "{back:?}"
        );
        assert!(
            enters(&sent(&mut realm, &mut s, C::RequestMapContent)).is_empty(),
            "back in the stable: not on the map"
        );
    }

    /// Bow with a breeding object (7590, effect `32c#64#14#64`: 20 of 100) in the bag.
    fn with_object(realm: &mut Realm) -> u32 {
        realm.items = crate::items::ItemTable::parse("7590:12:1:1:0::\n").unwrap();
        realm.inventories.give("Bow", 7590, 2, "32c#64#14#64")
    }

    #[test]
    fn ou_on_a_cell_of_the_paddock_places_the_breeding_object_and_the_map_is_told() {
        let (mut realm, mut s, map) = realm_with_paddock();
        let item = with_object(&mut realm);
        let bow = realm.characters.named("Bow").unwrap().id;
        let out = sent(&mut realm, &mut s, C::UseItemAt { id: item, target: -1, cell: 50 });
        assert!(out.contains(&ServerMessage::ItemQuantity { id: item, quantity: 1 }), "{out:?}");
        assert!(
            out.iter().any(|m| matches!(m, ServerMessage::GroundObject(o)
            if o.placed && o.cell == CellId(50) && o.rest == ["7590", "1", "20", "100"])),
            "{out:?}"
        );
        let placed = realm.inventories.mounts().park(map).unwrap().objects.get(&50).cloned().unwrap();
        assert_eq!((placed.model, placed.owner, placed.durability, placed.max), (7590, bow, 20, 100));
        // the same cell, a cell that takes no object, and a paddock with the objects it takes: refused, the bag keeps it
        assert_eq!(
            sent(&mut realm, &mut s, C::UseItemAt { id: item, target: -1, cell: 50 }),
            vec![ServerMessage::Nothing]
        );
        assert_eq!(
            sent(&mut realm, &mut s, C::UseItemAt { id: item, target: -1, cell: 99 }),
            vec![ServerMessage::Nothing]
        );
        let bag = realm.inventories.of("Bow").into_iter().find(|i| i.id == item).unwrap();
        assert_eq!(bag.quantity, 1);
        let state = realm.inventories.mounts_mut().park_mut(map);
        for cell in [200, 201] {
            state.objects.insert(cell, ParkObject { model: 7590, owner: bow, durability: 1, max: 1 });
        }
        assert_eq!(
            info_codes(&sent(&mut realm, &mut s, C::UseItemAt { id: item, target: -1, cell: 51 })),
            vec!["1107"]
        );
        // without the right to arrange the paddock
        realm.inventories.mounts_mut().park_mut(map).objects.retain(|c, _| *c != 200);
        realm.presence.guilds.of_mut(bow).unwrap().members.get_mut(&bow).unwrap().rights = 0;
        assert_eq!(info_codes(&sent(&mut realm, &mut s, C::UseItemAt { id: item, target: -1, cell: 51 })), vec!["193"]);
    }

    #[test]
    fn the_objects_of_a_paddock_are_sent_to_who_enters_its_map() {
        let (mut realm, mut s, map) = realm_with_paddock();
        let bow = realm.characters.named("Bow").unwrap().id;
        realm
            .inventories
            .mounts_mut()
            .park_mut(map)
            .objects
            .insert(50, ParkObject { model: 7590, owner: bow, durability: 12, max: 100 });
        let entry = sent(&mut realm, &mut s, C::RequestMapContent);
        assert!(
            entry.iter().any(|m| matches!(m, ServerMessage::GroundObject(o)
            if o.placed && o.cell == CellId(50) && o.rest == ["7590", "1", "12", "100"])),
            "{entry:?}"
        );
    }

    #[test]
    fn a_wild_mount_that_mated_and_left_is_told_to_the_map_and_to_its_raiser() {
        let (mut realm, _, map) = realm_with_paddock();
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let _bow = trader(&mut realm, 1, 1);
        heard(&rx);
        realm.presence.map_positions.insert(map, crate::collectors::MapPosition { x: 4, y: -7, subarea: 1 });
        let left = [breeding::Departure { map, mount: 12, owner: "Bow".into() }];
        breeding::tell_departures(&realm.presence, &realm.characters, &left);
        let got = heard(&rx);
        assert!(got.contains(&ServerMessage::MapActors(vec![ActorChange::Leave(12)])), "{got:?}");
        assert!(got.contains(&ServerMessage::Info { code: "0111".into(), params: Some("~4,-7".into()) }), "{got:?}");
        assert!(got.contains(&ServerMessage::PenEntry { kind: '-', text: "12".into() }));
    }
}
