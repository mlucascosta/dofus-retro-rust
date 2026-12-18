//! The prisms (spec 41 §35): `GA512` opens the menu of the prisms of the side of the character, `GA912` attacks the prism
//! of the map, and the object that sets a prism (action 22 of the object table) puts one on the map the character stands
//! on. The attack starts the fight of kind 2 (the prism is the lone fighter of team 1, the characters of its side join it
//! with `CFJ`), and a prism that dies is taken: the subarea stays neutral for five minutes (spec 41 §35c).

use super::*;
use crate::alignment::BRAKMAR;
use crate::conquest::{PlaceRefusal, Prism, PrismState};
use crate::fight::PrismFoe;
use crate::session::alignment::subarea_of;
use crate::session::dialog::im_message;
use crate::session::zaap::trip_cost;

/// The dishonor from which the game refuses the menus of the prisms and the zaaps.
const DISHONOR_LIMIT: u32 = 3;

/// The dishonor from which the game refuses a trip to a prism (`Im183`).
const PRISM_USE_DISHONOR_LIMIT: u32 = 2;

/// What a trip to a prism costs when the count gives less than one kama (and on the map itself).
const PRISM_TRIP_MINIMUM: u64 = 100;

/// The lowest level that sets a prism.
const PLACE_LEVEL: u32 = 10;

/// The kind of the action of the object table that takes the character to the nearest prism of its side.
pub(super) const RECALL_ACTION: &str = "23";

/// The kind of the action of the object table that sets a prism.
pub(super) const PLACE_ACTION: &str = "22";

impl Session {
    /// The side of the character when it can use the prisms: alive, in the game, not in a fight and aligned.
    fn prism_side(&self, world: &World) -> Option<u8> {
        let c = self.selected.and_then(|id| world.characters.get(id))?;
        let busy = self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || self.stable
            || self.collecting.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn));
        (c.energy > 0 && !busy && c.standing.side != 0).then_some(c.standing.side)
    }

    /// `GA512`: `Wp<this map>|<map>;<cost>...` with one entry for each prism of the side (the cost is the trip by the
    /// coordinates of the zaaps, zero on the map itself, and `*` for a prism in a fight). A neutral character or one in a
    /// fight gets nothing, and one with three dishonor or more gets `Im183`.
    pub(super) fn prism_menu(&mut self, world: &World) -> Reply {
        let (Some(side), Some((map, _))) = (self.prism_side(world), self.place) else {
            return Reply::default();
        };
        let dishonor = self.selected.and_then(|id| world.characters.get(id)).map_or(0, |c| c.standing.dishonor);
        if dishonor >= DISHONOR_LIMIT {
            return Reply { messages: vec![im_message("183", None)], close: false };
        }
        let here = world.zaaps.get(map).map_or((0, 0), |z| (z.x, z.y));
        let mut text = map.to_string();
        for prism in world.presence.conquest.prisms_of_side(side) {
            if prism.fighting {
                text.push_str(&format!("|{};*", prism.map));
                continue;
            }
            let there = world.zaaps.get(prism.map).map_or((0, 0), |z| (z.x, z.y));
            let cost = if prism.map == map { 0 } else { trip_cost(zaap_at(here), zaap_at(there)).max(0) };
            text.push_str(&format!("|{};{cost}", prism.map));
        }
        self.prism_menu = true;
        Reply { messages: vec![ServerMessage::PrismMenu(text)], close: false }
    }

    /// `Wp<map>`: a trip to the prism of that map, while the menu is open. The game turns away a character with two
    /// dishonor or more (`Im183`); the trip costs what the menu showed, but a cost under one (the map itself too) is a
    /// hundred; without the kamas nothing happens and the menu stays open. The character lands on the cell of the prism,
    /// pays, and the menu closes (`Ww`). A map without a prism of the side of the character, or with one in a fight, gives
    /// nothing.
    pub(super) fn prism_use(&mut self, destination: u32, world: &mut World) -> Reply {
        let (Some(id), Some((here, _)), true) = (self.selected, self.place, self.prism_menu && self.fight.is_none())
        else {
            return Reply::default();
        };
        let Some(c) = world.characters.get(id) else { return Reply::default() };
        if c.standing.dishonor >= PRISM_USE_DISHONOR_LIMIT {
            return Reply { messages: vec![im_message("183", None)], close: false };
        }
        let side = c.standing.side;
        let Some(prism) = world
            .presence
            .conquest
            .prisms_of_side(side)
            .into_iter()
            .find(|p| p.map == destination && !p.fighting)
            .cloned()
        else {
            return Reply::default();
        };
        let (from, to) = (
            world.zaaps.get(here).map_or((0, 0), |z| (z.x, z.y)),
            world.zaaps.get(prism.map).map_or((0, 0), |z| (z.x, z.y)),
        );
        let cost = if prism.map == here { 0 } else { trip_cost(zaap_at(from), zaap_at(to)) };
        let cost = u64::try_from(cost).ok().filter(|c| *c >= 1).unwrap_or(PRISM_TRIP_MINIMUM);
        if c.kamas < cost {
            return Reply::default();
        }
        if let Some(c) = world.characters.get_mut(id) {
            c.kamas -= cost;
        }
        let exit = Exit { map: prism.map, cell: prism.cell as i32, side: None };
        let mut messages = self.change_map(id, exit, world).messages;
        if let Some(c) = world.characters.get(id) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        messages.push(ServerMessage::PrismClosed);
        self.prism_menu = false;
        Reply { messages, close: false }
    }

    /// `Ww` from the client: the menu of the prisms is closed, and the client is told so.
    pub(super) fn prism_leave(&mut self) -> Reply {
        if !std::mem::take(&mut self.prism_menu) {
            return Reply::default();
        }
        Reply { messages: vec![ServerMessage::PrismClosed], close: false }
    }

    /// `GA912<prism>`: attacks the prism of that number. The checks of the game: the character is alive, free and
    /// aligned, the prism stands on the map of the character, and it belongs to the other side. A prism set less than an
    /// hour ago is announced (`Im1154`, the attack goes on all the same), and one next to no subarea of the side of the
    /// character is refused (`Im1157`). Then the fight begins: the character is team 0, the prism team 1, the map sees
    /// the prism leave, and the characters of the prism's side hear the attack (`CA`, `Cp`, `CP`).
    pub(super) fn prism_attack(&mut self, prism: i32, world: &mut World) -> Reply {
        if !self.prism_attack_allowed(prism, world) {
            return Reply::default();
        }
        let Some(p) = world.presence.conquest.prism(prism).cloned() else { return Reply::default() };
        let mut messages = Vec::new();
        if p.state(world.now) == PrismState::New {
            messages.push(im_message("1154", None));
        }
        let side = self.prism_side(world).unwrap_or(0);
        if !world.presence.conquest.owns_near(p.subarea, side) {
            messages.push(im_message("1157", None));
            return Reply { messages, close: false };
        }
        let (Some(me), Some((map, cell)), Some(grid)) = (self.selected, self.place, self.grid.as_ref()) else {
            return Reply { messages, close: false };
        };
        let prism_cell = p.cell as i32;
        let blocked = |c: i32| {
            c == prism_cell
                || world.maps.exit(map, c).is_some()
                || world.npcs.on(map).iter().any(|a| a.cell().is_some_and(|x| i32::from(x.0) == c))
        };
        let candidates = fight::placement_cells(grid, blocked);
        super::combat::recover_life(world, me);
        let Some(hero) =
            world.characters.get(me).map(|c| super::combat::hero_of(c, &worn_bonus(c, world.inventories, world.items)))
        else {
            return Reply { messages, close: false };
        };
        let foe = PrismFoe {
            id: p.id,
            side: p.side,
            level: p.level,
            grade: p.grade(),
            subarea: p.subarea,
            map: p.map,
            cell: p.cell,
        };
        let Some(mut fight) = Fight::against_prism(grid, me.0, cell, hero, foe, &candidates)
            .map(|f| f.with_summon_sheets(world.monsters.sheets()))
        else {
            return Reply { messages, close: false };
        };
        fight.start_placement(world.clock_ms);
        fight.map = map;
        let leaves = ServerMessage::MapActors(vec![ActorChange::Leave(i64::from(p.id))]);
        messages.extend([leaves.clone(), fight.join(), fight.places(), fight.gm_packet(), fight.positions()]);
        let conn = self.link;
        if let Some(conn) = conn {
            world.presence.leave(conn);
        }
        world.presence.send_to_map(map, conn, leaves);
        let fight_id = world.fights.create(fight);
        let look = format!("0;{}", p.side);
        super::fight_watch::announce_flag(
            world,
            fight_id,
            0,
            super::fight_watch::side(me.0, cell, &look),
            super::fight_watch::side(i64::from(p.id), prism_cell, &look),
        );
        self.fight = Some(fight_id);
        if let Some(conn) = conn {
            world.presence.join_fight(conn, me.0);
        }
        world.presence.conquest.set_fighting(p.id, true);
        let (x, y) = super::collector::coordinates(world, map);
        tell_side(world, p.side, ServerMessage::PrismNotice(format!("A{map}|{x}|{y}")));
        prism_lists(world, fight_id, p.side);
        Reply { messages, close: false }
    }

    /// `CFJ`: a character of the side of the prism joins the fight against it, whatever map it stands on (the game takes it
    /// to the map), while the placement goes on. It is team 1, ready. Anything else (no prism, not in a fight, another
    /// side, the character busy or dead, the fight begun or full) is answered `BN`.
    pub(super) fn prism_join(&mut self, world: &mut World) -> Reply {
        let nothing = Reply { messages: vec![ServerMessage::Nothing], close: false };
        let (Some(me), Some(conn), None) = (self.selected, self.link, self.fight) else { return nothing };
        let Some((subarea, _)) = self.subarea_here(world) else { return Reply::default() };
        let Some(p) = world.presence.conquest.prism_of(subarea).cloned() else { return Reply::default() };
        let Some(fight_id) = fight_of_prism(world, p.id) else { return Reply::default() };
        let alive = world.characters.get(me).is_some_and(|c| c.energy > 0 && c.standing.side == p.side);
        if !alive
            || self.pvp_busy_here(world)
            || world.fights.get(fight_id).is_none_or(|f| f.started)
            || !super::collector::bring_defender(world, fight_id, me, conn)
        {
            return nothing;
        }
        self.take_up_fight(world);
        prism_lists(world, fight_id, p.side);
        Reply::default()
    }

    /// Whether the character is busy with something else than the map (a fight, a talk, a shop, a bank, a craft, a trade).
    fn pvp_busy_here(&self, world: &World) -> bool {
        self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || self.stable
            || self.collecting.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn))
    }

    /// Whether `GA912<prism>` passes the checks of the game.
    pub(super) fn prism_attack_allowed(&self, prism: i32, world: &World) -> bool {
        let (Some(side), Some((map, _))) = (self.prism_side(world), self.place) else {
            return false;
        };
        world.presence.conquest.prism(prism).is_some_and(|p| p.map == map && p.side != side && !p.fighting)
    }

    /// The object that recalls (action 23): the character goes to the prism of its side that is nearest to its map (the
    /// square of the distance between the coordinates of the maps, the first of equal ones) and one object is spent.
    /// Nothing happens in a fight, for a neutral character or when the side has no prism.
    pub(super) fn prism_recall(&mut self, item: u32, world: &mut World) -> Reply {
        let (Some(id), Some((map, _)), None) = (self.selected, self.place, self.fight) else {
            return Reply::default();
        };
        let Some((side, owner)) = world.characters.get(id).map(|c| (c.standing.side, c.name.clone())) else {
            return Reply::default();
        };
        let (hx, hy) = super::collector::coordinates(world, map);
        let distance = |m: u32| {
            let (x, y) = super::collector::coordinates(world, m);
            i64::from(x - hx).pow(2) + i64::from(y - hy).pow(2)
        };
        let nearest = world.presence.conquest.prisms_of_side(side).into_iter().min_by_key(|p| distance(p.map));
        let Some((to, cell)) = nearest.filter(|_| side != 0).map(|p| (p.map, p.cell as i32)) else {
            return Reply::default();
        };
        let mut messages = Vec::new();
        if let Some(left) = world.inventories.take(&owner, item, 1) {
            messages.push(if left == 0 {
                ServerMessage::ItemRemoved(item)
            } else {
                ServerMessage::ItemQuantity { id: item, quantity: left }
            });
        }
        messages.extend(self.teleport_messages(to, cell, world));
        Reply { messages, close: false }
    }

    /// The object that sets a prism (action 22): the checks of the game in its order, `Im1155` for a character under
    /// level 10 or neutral or mercenary, `Im1148` without the wings, `Im1147` when no subarea next to this one is held
    /// by the side, `Im1146` for an area or subarea that takes no prism, `Im1149` when the subarea has a side or cannot be
    /// conquered, `Im1153` when the characters of the side in the subarea outnumber the others (the game's rule). Then the prism stands on the cell of the
    /// character, the subarea (and the area, if it had no side) takes the side, everybody hears of it (`am`, `aM`), the
    /// map sees the prism, one object is spent and `Im022;1~<model>` says so. Not ported: the prisms the map data forbids,
    /// maps with fewer than two fight places and maps with fixed monsters (the pack has no such flag).
    pub(super) fn prism_place(&mut self, item: u32, model: u32, world: &mut World) -> Reply {
        let (Some(id), Some((map, cell)), None) = (self.selected, self.place, self.fight) else {
            return Reply::default();
        };
        let Some((level, side, honor, wings)) =
            world.characters.get(id).map(|c| (c.level, c.standing.side, c.standing.honor, c.standing.wings))
        else {
            return Reply::default();
        };
        let refuse = |code: &str| Reply { messages: vec![im_message(code, None)], close: false };
        if cell < 0 {
            return Reply::default();
        }
        if level < PLACE_LEVEL || !matches!(side, 1 | 2) {
            return refuse("1155");
        }
        if !wings {
            return refuse("1148");
        }
        let Some((subarea, area)) = subarea_of(world, map) else { return refuse("1146") };
        if !world.presence.conquest.owns_near(subarea, side) {
            return refuse("1147");
        }
        if own_side_outnumbers(world, subarea, side) {
            return refuse("1153");
        }
        let placed = world.presence.conquest.place(subarea, side, (map, cell as u32), honor, world.now);
        let prism = match placed {
            Ok(prism) => prism,
            Err(PlaceRefusal::Forbidden) => return refuse("1146"),
            Err(PlaceRefusal::Held) => return refuse("1149"),
        };
        let took_area = prism.area >= 0;
        for (conn, character, _, _) in world.presence.playing() {
            let neutral = world.characters.get(character).is_some_and(|c| c.standing.side == 0);
            world
                .presence
                .send_to(conn, ServerMessage::SubareaSide { subarea, side: i32::from(side), n: i32::from(neutral) });
            if took_area {
                world.presence.send_to(conn, ServerMessage::AreaSide { area, side: i32::from(side) });
            }
        }
        let mut messages = Vec::new();
        if let Some(actor) = prism.actor() {
            let appears = ServerMessage::MapActors(vec![ActorChange::Enter(actor)]);
            world.presence.send_to_map(map, self.link, appears.clone());
            messages.push(appears);
        }
        if let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) {
            if let Some(left) = world.inventories.take(&owner, item, 1) {
                messages.push(if left == 0 {
                    ServerMessage::ItemRemoved(item)
                } else {
                    ServerMessage::ItemQuantity { id: item, quantity: left }
                });
            }
        }
        messages.push(im_message("022", Some(format!("1~{model}"))));
        crate::persist::save(world);
        crate::persist::save_conquest(world);
        Reply { messages, close: false }
    }
}

/// Takes a prism out of the conquest (a prism that lost its fight): the area it took goes back to nobody, the subarea goes
/// to `new_side` (0 for nobody), everybody hears it (`am`, and `aM` for the area) and the map sees the prism leave.
fn prism_remove(id: i32, world: &mut World) -> bool {
    let now = world.now;
    let Some(prism) = world.presence.conquest.remove(id, now) else {
        return false;
    };
    let area = world.presence.conquest.area_of(prism.subarea);
    for (conn, _) in world.presence.everyone() {
        let side = ServerMessage::SubareaSide { subarea: prism.subarea, side: 0, n: 0 };
        world.presence.send_to(conn, side);
        if let (true, Some(area)) = (prism.area >= 0, area) {
            world.presence.send_to(conn, ServerMessage::AreaSide { area, side: 0 });
        }
    }
    let leaves = ServerMessage::MapActors(vec![ActorChange::Leave(i64::from(prism.id))]);
    world.presence.send_to_map(prism.map, None, leaves);
    crate::persist::save_conquest(world);
    true
}

/// A fight against a prism is over (spec 41 §35c): a prism that stood is a map actor again and its side hears it (`CS`);
/// one that died is taken: its side hears it (`CD`) and the subarea stays neutral for five minutes (nobody holds it).
pub(super) fn prism_fight_over(world: &mut World, fight: &Fight) {
    let Some(foe) = fight.prism.as_ref() else {
        return;
    };
    let (x, y) = super::collector::coordinates(world, foe.map);
    let place = format!("{}|{x}|{y}", foe.map);
    if fight.outcome() != Some(0) {
        world.presence.conquest.set_fighting(foe.id, false);
        if let Some(actor) = world.presence.conquest.prism(foe.id).and_then(Prism::actor) {
            world.presence.send_to_map(foe.map, None, ServerMessage::MapActors(vec![ActorChange::Enter(actor)]));
        }
        tell_side(world, foe.side, ServerMessage::PrismNotice(format!("S{place}")));
        return;
    }
    tell_side(world, foe.side, ServerMessage::PrismNotice(format!("D{place}")));
    prism_remove(foe.id, world);
}

/// Sends `message` to every character in the game that is of `side`.
fn tell_side(world: &mut World, side: u8, message: ServerMessage) {
    for (conn, character) in world.presence.everyone() {
        if world.characters.get(character).is_some_and(|c| c.standing.side == side) {
            world.presence.send_to(conn, message.clone());
        }
    }
}

/// The fight in which the prism of that number is the foe.
fn fight_of_prism(world: &World, prism: i32) -> Option<FightId> {
    world
        .fights
        .ids()
        .into_iter()
        .find(|&id| world.fights.get(id).and_then(|f| f.prism.as_ref()).is_some_and(|p| p.id == prism))
}

/// A number in base 36 as the game writes it, with the sign of a negative one.
fn base36(n: i64) -> String {
    let digits = crate::guilds::to_base36(n.unsigned_abs());
    if n < 0 {
        format!("-{digits}")
    } else {
        digits
    }
}

/// The lists of the fight against a prism for its side: `Cp+<prism>|<id>;<name>;<level>;0;...` the attackers (team 0)
/// and `CP+<prism>|<id>;<name>;<figure>;<level>;<three colors>;<crowded>...` the defenders (team 1).
fn prism_list_messages(world: &World, fight_id: FightId) -> Vec<ServerMessage> {
    let Some(fight) = world.fights.get(fight_id) else { return Vec::new() };
    let Some(prism) = fight.prism.as_ref().map(|p| p.id) else { return Vec::new() };
    let mut attackers = format!("+{}", base36(i64::from(prism)));
    for hero in fight.team_heroes(0) {
        if let Some(c) = world.characters.get(CharacterId(hero)) {
            attackers.push_str(&format!("|{};{};{};0;", base36(hero), c.name, c.level));
        }
    }
    let defenders_of = fight.team_heroes(1);
    let crowded = u8::from(defenders_of.len() > 7);
    let mut defenders = format!("+{}", base36(i64::from(prism)));
    for hero in defenders_of {
        if let Some(c) = world.characters.get(CharacterId(hero)) {
            defenders.push_str(&format!(
                "|{};{};{};{};-1;-1;-1;{crowded};",
                base36(hero),
                c.name,
                figure(c).0,
                c.level
            ));
        }
    }
    vec![ServerMessage::PrismNotice(format!("p{attackers}")), ServerMessage::PrismNotice(format!("P{defenders}"))]
}

/// Tells the side of the prism the lists of its fight.
fn prism_lists(world: &mut World, fight_id: FightId, side: u8) {
    for message in prism_list_messages(world, fight_id) {
        tell_side(world, side, message);
    }
}

impl Session {
    /// The lists of attackers and defenders of the prism of `subarea` when it is in a fight and the character is of its
    /// side (`CIJ` brings them before the state).
    pub(super) fn prism_fight_lists(&self, subarea: u32, world: &World) -> Vec<ServerMessage> {
        let side = self.selected.and_then(|id| world.characters.get(id)).map_or(0, |c| c.standing.side);
        let Some(prism) = world.presence.conquest.prism_of(subarea).filter(|p| p.fighting && p.side == side) else {
            return Vec::new();
        };
        fight_of_prism(world, prism.id).map(|id| prism_list_messages(world, id)).unwrap_or_default()
    }
}

/// Whether the characters of `side` in the subarea outnumber the others, counted as the game counts them (and the game
/// then refuses the prism): the side 2 count starts at one, so a tie is not a win for it.
fn own_side_outnumbers(world: &World, subarea: u32, side: u8) -> bool {
    let (mut light, mut dark) = (0u32, 1u32);
    for (_, character, _, map) in world.presence.playing() {
        if subarea_of(world, map).is_none_or(|(s, _)| s != subarea) {
            continue;
        }
        match world.characters.get(character).map(|c| c.standing.side) {
            Some(1) => light += 1,
            Some(BRAKMAR) => dark += 1,
            _ => {}
        }
    }
    if side == BRAKMAR {
        dark > light
    } else {
        light > dark
    }
}

fn zaap_at((x, y): (i32, i32)) -> crate::zaaps::Zaap {
    crate::zaaps::Zaap { cell: 0, x, y, super_area: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::Standing;
    use crate::catalogs::ObjectAction;
    use crate::collectors::MapPosition;
    use crate::session::test_support::*;
    use std::sync::mpsc::Receiver;

    /// Bow in the game on map 10294 (area 45), aligned to `side`.
    fn bow(side: u8) -> (Realm, Session) {
        let (realm, s, _rx) = bow_listening(side);
        (realm, s)
    }

    fn bow_listening(side: u8) -> (Realm, Session, Receiver<ServerMessage>) {
        let mut realm = Realm::new("conta:Bow:2:0:7:-1:-1:-1\n");
        realm.maps = MapIndex::with(&[(10294, "synthetic", "ab"), (1002, "synthetic", "")]);
        realm.start = (10294, 200);
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut s = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s, "GI");
        realm.characters.get_mut(CharacterId(1)).unwrap().standing = Standing::joined(side);
        (realm, s, rx)
    }

    /// Bow of level 20 and side `side` on map 10294, which the positions put in subarea 600 of area 60; subarea 601 is
    /// next to it and held by side 1, 602 is held by nobody and next to nothing, and Bow carries two prism objects.
    fn setting(side: u8) -> (Realm, Session, Receiver<ServerMessage>, u32) {
        let (mut realm, s, rx) = bow_listening(side);
        realm.characters.get_mut(CharacterId(1)).unwrap().level = 20;
        realm.presence.map_positions.insert(10294, MapPosition { x: 1, y: 2, subarea: 600 });
        realm.presence.conquest.load_subareas("600:60:1:0:601\n601:60:1:1:600\n602:61:1:0:\n").unwrap();
        realm
            .presence
            .catalog
            .object_actions
            .insert(8990, vec![ObjectAction { template: 8990, kind: "22".into(), args: "Empty effect".into() }]);
        let item = realm.inventories.give("Bow", 8990, 2, "");
        (realm, s, rx, item)
    }

    fn codes(messages: &[ServerMessage]) -> Vec<String> {
        messages
            .iter()
            .filter_map(|m| match m {
                ServerMessage::Info { code, .. } => Some(code.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_prism_menu_lists_the_prisms_of_the_side_with_the_cost() {
        let (mut realm, mut s) = bow(1);
        realm.presence.conquest.hold(45, 45, 1, 10294);
        realm.presence.conquest.hold(46, 45, 1, 1002);
        realm.presence.conquest.hold(47, 45, 2, 777);
        let got = realm.handle(&mut s, "GA512").messages;
        assert_eq!(got, vec![ServerMessage::PrismMenu("10294|10294;0|1002;0".into())]);
    }

    #[test]
    fn a_prism_in_a_fight_shows_a_star_instead_of_the_cost_in_the_menu() {
        let (mut realm, mut s) = bow(1);
        realm.presence.conquest.hold(45, 45, 1, 10294);
        realm.presence.conquest.hold(46, 45, 1, 1002);
        let id = realm.presence.conquest.prism_of(46).unwrap().id;
        realm.presence.conquest.set_fighting(id, true);
        let got = realm.handle(&mut s, "GA512").messages;
        assert_eq!(got, vec![ServerMessage::PrismMenu("10294|10294;0|1002;*".into())]);
    }

    #[test]
    fn the_prism_menu_is_refused_to_a_neutral_and_warns_a_dishonored_one() {
        let (mut realm, mut s) = bow(0);
        realm.presence.conquest.hold(45, 45, 1, 10294);
        assert!(realm.handle(&mut s, "GA512").messages.is_empty(), "neutral");
        let (mut realm, mut s) = bow(1);
        realm.characters.get_mut(CharacterId(1)).unwrap().standing.dishonor = 3;
        assert_eq!(realm.handle(&mut s, "GA512").messages, vec![im_message("183", None)]);
    }

    #[test]
    fn a_trip_to_a_prism_needs_the_open_menu_the_kamas_and_a_prism_of_the_side() {
        let (mut realm, mut s) = bow(1);
        realm.presence.conquest.hold(46, 45, 1, 1002);
        realm.presence.conquest.hold(47, 45, 2, 10294);
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 150;
        assert!(realm.handle(&mut s, "Wp1002").messages.is_empty(), "the menu is not open");
        realm.handle(&mut s, "GA512");
        assert!(realm.handle(&mut s, "Wp10294").messages.is_empty(), "the prism of the other side");
        realm.characters.get_mut(CharacterId(1)).unwrap().standing.dishonor = 2;
        assert_eq!(realm.handle(&mut s, "Wp1002").messages, vec![im_message("183", None)], "two dishonor");
        realm.characters.get_mut(CharacterId(1)).unwrap().standing.dishonor = 0;
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 99;
        assert!(realm.handle(&mut s, "Wp1002").messages.is_empty(), "under the hundred of a trip");
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 150;
        let said = realm.handle(&mut s, "Wp1002").messages;
        assert_eq!(said.last(), Some(&ServerMessage::PrismClosed), "{said:?}");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, 50);
        assert!(realm.handle(&mut s, "Ww").messages.is_empty(), "the menu closed with the trip");
        realm.handle(&mut s, "GA512");
        assert_eq!(realm.handle(&mut s, "Ww").messages, vec![ServerMessage::PrismClosed]);
    }

    #[test]
    fn the_prism_attack_passes_for_the_prism_of_the_other_side_on_the_map() {
        let (mut realm, s) = bow(1);
        realm.presence.conquest.hold(45, 45, 2, 10294);
        let id = realm.presence.conquest.prism_of(45).unwrap().id;
        let world = world_of(&mut realm);
        assert!(s.prism_attack_allowed(id, &world), "an enemy prism on this map");
    }

    #[test]
    fn the_prism_attack_is_refused_for_own_prism_other_map_neutral_unknown_and_in_a_fight() {
        let (mut realm, mut s) = bow(1);
        realm.presence.conquest.hold(45, 45, 1, 10294);
        realm.presence.conquest.hold(46, 45, 2, 1002);
        realm.presence.conquest.hold(47, 45, 2, 10294);
        let ids: Vec<i32> = [45, 46, 47].iter().map(|n| realm.presence.conquest.prism_of(*n).unwrap().id).collect();
        realm.presence.conquest.set_fighting(ids[2], true);
        {
            let world = world_of(&mut realm);
            assert!(!s.prism_attack_allowed(ids[0], &world), "own side");
            assert!(!s.prism_attack_allowed(ids[1], &world), "another map");
            assert!(!s.prism_attack_allowed(ids[2], &world), "already in a fight");
            assert!(!s.prism_attack_allowed(-999, &world), "no such prism");
        }
        assert!(realm.handle(&mut s, &format!("GA912{}", ids[1])).messages.is_empty(), "another map");
        let (mut realm, s) = bow(0);
        realm.presence.conquest.hold(45, 45, 2, 10294);
        let id = realm.presence.conquest.prism_of(45).unwrap().id;
        let world = world_of(&mut realm);
        assert!(!s.prism_attack_allowed(id, &world), "neutral");
    }

    #[test]
    fn a_new_prism_is_announced_and_one_far_from_the_side_is_refused_on_attack() {
        let (mut realm, mut s, _rx, _item) = setting(2);
        // the prism of side 1 is set on this map, in subarea 600 next to nothing of side 2
        realm.presence.conquest.hold(601, 60, 0, 0);
        let prism = realm.presence.conquest.place(600, 1, (10294, 200), 0, 100).unwrap();
        realm.now = 200;
        let said = realm.handle(&mut s, &format!("GA912{}", prism.id)).messages;
        assert_eq!(codes(&said), vec!["1154", "1157"], "set an hour ago or less, and no neighbour of the side");
        realm.presence.conquest.hold(601, 60, 2, 0);
        realm.now = 100 + crate::conquest::NEW_SECONDS;
        let said = realm.handle(&mut s, &format!("GA912{}", prism.id)).messages;
        assert!(said.is_empty(), "a normal prism next to the side: nothing is said (this map has no grid to fight on)");
    }

    #[test]
    fn the_object_sets_a_prism_on_the_map_and_the_subarea_and_the_area_take_the_side() {
        let (mut realm, mut s, rx, item) = setting(1);
        realm.presence.conquest.hold(601, 60, 1, 0);
        realm.presence.conquest.load_subareas("603:60:1:1:600\n").unwrap();
        realm.now = 77;
        let said = realm.handle(&mut s, &format!("OU{item}")).messages;
        let prism = realm.presence.conquest.prism_of(600).cloned().expect("set");
        assert_eq!((prism.id, prism.side, prism.map, prism.placed_at), (-105, 1, 10294, 77));
        assert_eq!(realm.presence.conquest.side_of(600), 1);
        assert_eq!(prism.area, 60, "the area had no side, so the prism took it");
        assert!(said.contains(&ServerMessage::ItemQuantity { id: item, quantity: 1 }), "{said:?}");
        assert!(said.contains(&im_message("022", Some("1~8990".into()))));
        assert!(said.iter().any(|m| matches!(m, ServerMessage::MapActors(_))), "the map sees the prism");
        let heard: Vec<ServerMessage> = rx.try_iter().collect();
        assert!(heard.contains(&ServerMessage::SubareaSide { subarea: 600, side: 1, n: 0 }), "{heard:?}");
        assert!(heard.contains(&ServerMessage::AreaSide { area: 60, side: 1 }));
        assert_eq!(realm.presence.conquest.state_text(600), "-1");
    }

    #[test]
    fn the_object_that_sets_a_prism_is_refused_by_each_rule_of_the_game_with_its_notice() {
        let refused = |change: &dyn Fn(&mut Realm)| {
            let (mut realm, mut s, _rx, item) = setting(1);
            change(&mut realm);
            let said = realm.handle(&mut s, &format!("OU{item}")).messages;
            assert!(realm.presence.conquest.prism_of(600).is_none(), "nothing was set");
            assert_eq!(realm.inventories.of("Bow")[0].quantity, 2, "the object is kept");
            codes(&said)
        };
        let bow = |realm: &mut Realm| realm.characters.get_mut(CharacterId(1)).unwrap().standing;
        assert_eq!(refused(&|r| r.characters.get_mut(CharacterId(1)).unwrap().level = 9), vec!["1155"], "level");
        assert_eq!(
            refused(&|r| r.characters.get_mut(CharacterId(1)).unwrap().standing = Standing::default()),
            vec!["1155"],
            "neutral"
        );
        assert_eq!(
            refused(&|r| {
                let mut standing = bow(r);
                standing.wings = false;
                r.characters.get_mut(CharacterId(1)).unwrap().standing = standing;
            }),
            vec!["1148"],
            "no wings"
        );
        assert_eq!(refused(&|r| r.presence.conquest.hold(601, 60, 0, 0)), vec!["1147"], "no neighbour of the side");
        assert_eq!(
            refused(&|r| {
                r.presence.map_positions.insert(10294, MapPosition { x: 1, y: 2, subarea: 9 });
                r.presence.conquest.load_subareas("9:60:1:0:601\n").unwrap();
            }),
            vec!["1146"],
            "a subarea that takes no prism"
        );
        assert_eq!(refused(&|r| r.presence.conquest.hold(600, 60, 1, 0)), vec!["1149"], "it has a side");
    }

    #[test]
    fn the_object_is_refused_when_the_side_outnumbers_the_others_in_the_subarea() {
        let (mut realm, mut s, _rx, item) = setting(1);
        let alone = codes(&realm.handle(&mut s, &format!("OU{item}")).messages);
        assert_eq!(alone, vec!["022"], "alone: 1 against the 1 the count starts with is a tie, and the prism is set");
        // two of side 1 on the subarea: 2 against the 1 the Brakmar count starts with
        let mut realm = Realm::new("ana:Bow:2:0:7:-1:-1:-1\nbia:Cris:2:0:7:-1:-1:-1\n");
        realm.maps = MapIndex::with(&[(10294, "synthetic", "ab")]);
        realm.start = (10294, 200);
        realm.presence.map_positions.insert(10294, MapPosition { x: 1, y: 2, subarea: 600 });
        realm.presence.conquest.load_subareas("600:60:1:0:601\n601:60:1:1:600\n").unwrap();
        realm
            .presence
            .catalog
            .object_actions
            .insert(8990, vec![ObjectAction { template: 8990, kind: "22".into(), args: String::new() }]);
        let mut sessions = Vec::new();
        for (i, account) in ["ana", "bia"].into_iter().enumerate() {
            let (tx, _rx) = std::sync::mpsc::channel();
            realm.presence.open(i as u64 + 1, tx);
            let mut session = Session::linked(SERVER, i as u64 + 1);
            let ticket = realm.ticket(account, SERVER);
            realm.handle(&mut session, &format!("AT{ticket}"));
            realm.handle(&mut session, &format!("AS{}", i + 1));
            realm.handle(&mut session, "GC1");
            realm.handle(&mut session, "GI");
            let c = realm.characters.get_mut(CharacterId(i as i64 + 1)).unwrap();
            c.standing = Standing::joined(1);
            c.level = 20;
            sessions.push(session);
        }
        let item = realm.inventories.give("Bow", 8990, 1, "");
        assert_eq!(codes(&realm.handle(&mut sessions[0], &format!("OU{item}")).messages), vec!["1153"]);
        assert!(realm.presence.conquest.prism_of(600).is_none());
    }

    #[test]
    fn prism_numbers_go_down_by_three_and_a_removed_prism_frees_the_subarea_and_the_area() {
        let (mut realm, _s, rx, _item) = setting(1);
        realm.presence.conquest.load_subareas("603:60:1:1:600\n604:60:1:0:603\n").unwrap();
        let a = realm.presence.conquest.place(600, 1, (10294, 300), 0, 0).unwrap();
        let b = realm.presence.conquest.place(604, 1, (1002, 301), 0, 0).unwrap();
        assert_eq!((a.id, b.id), (-105, -108));
        assert_eq!((a.area, b.area), (60, -1), "only the first of an area takes it");
        assert!(!realm.presence.conquest.conquerable(999));
        let mut world = world_of(&mut realm);
        let now = world.now;
        assert!(prism_remove(a.id, &mut world));
        assert!(!prism_remove(a.id, &mut world), "gone");
        let heard: Vec<ServerMessage> = rx.try_iter().collect();
        assert!(heard.contains(&ServerMessage::SubareaSide { subarea: 600, side: 0, n: 0 }));
        assert!(heard.contains(&ServerMessage::AreaSide { area: 60, side: 0 }));
        assert_eq!(realm.presence.conquest.side_of(600), 0);
        assert!(realm.presence.conquest.prism(-105).is_none() && realm.presence.conquest.prism(-108).is_some());
        assert_eq!(
            realm.presence.conquest.place(600, 2, (10294, 300), 0, now + crate::conquest::NEUTRAL_SECONDS - 1),
            Err(PlaceRefusal::Held),
            "neutral for five minutes after the prism fell"
        );
        let c = realm.presence.conquest.place(600, 2, (10294, 300), 0, now + crate::conquest::NEUTRAL_SECONDS).unwrap();
        assert_eq!(c.id, -111, "the next number goes three below the lowest standing one");
    }

    #[test]
    fn the_state_of_a_prism_is_new_for_an_hour_then_normal_and_the_fight_marks_it() {
        let (mut realm, _s, _rx, _item) = setting(1);
        let mut prism = realm.presence.conquest.place(600, 1, (10294, 300), 0, 1000).unwrap();
        assert_eq!(prism.state(1000), PrismState::New);
        assert!(!prism.vulnerable(1000 + crate::conquest::NEW_SECONDS - 1));
        assert_eq!(prism.state(1000 + crate::conquest::NEW_SECONDS), PrismState::Normal);
        assert!(prism.vulnerable(1000 + crate::conquest::NEW_SECONDS));
        prism.fighting = true;
        assert_eq!(prism.state(1000 + crate::conquest::NEW_SECONDS), PrismState::Fighting);
        assert!(!prism.vulnerable(1000 + crate::conquest::NEW_SECONDS));
    }

    #[test]
    fn cij_answers_by_the_real_state_of_the_prism_of_the_subarea_of_the_map() {
        let (mut realm, mut s, _rx, _item) = setting(1);
        assert_eq!(realm.handle(&mut s, "CIJ").messages, vec![ServerMessage::PrismState("-3".into())]);
        let prism = realm.presence.conquest.place(600, 1, (10294, 300), 0, 0).unwrap();
        assert_eq!(realm.handle(&mut s, "CIJ").messages, vec![ServerMessage::PrismState("-1".into())]);
        realm.presence.conquest.set_fighting(prism.id, true);
        assert_eq!(realm.handle(&mut s, "CIJ").messages, vec![ServerMessage::PrismState("-2".into())]);
    }

    #[test]
    fn the_prism_actor_is_the_gm_line_with_the_sprite_of_its_side_and_is_hidden_in_a_fight() {
        let (mut realm, _s, _rx, _item) = setting(1);
        let mut prism = realm.presence.conquest.place(600, 1, (10294, 300), 17_500, 0).unwrap();
        assert_eq!(prism.actor().unwrap().fields, ["300", "1", "0", "-105", "1111", "-10", "8101^100", "1", "10", "1"]);
        prism.side = 2;
        assert_eq!(prism.actor().unwrap().fields[4..7], ["1112", "-10", "8100^100"]);
        prism.fighting = true;
        assert!(prism.actor().is_none());
    }

    #[test]
    fn a_character_entering_the_map_sees_its_prism() {
        let (mut realm, mut s, _rx, _item) = setting(1);
        realm.presence.conquest.place(600, 1, (10294, 300), 0, 0).unwrap();
        let world = world_of(&mut realm);
        let seen = world.presence.conquest.prism_on(10294).and_then(|p| p.actor());
        assert!(seen.is_some());
        let entered = realm.handle(&mut s, "GI").messages;
        let actors: Vec<&ServerMessage> = entered.iter().filter(|m| matches!(m, ServerMessage::MapActors(_))).collect();
        assert!(
            actors.iter().any(|m| matches!(m, ServerMessage::MapActors(list)
                if list.iter().any(|c| matches!(c, ActorChange::Enter(a) if a.fields.get(5).map(String::as_str) == Some("-10"))))),
            "{actors:?}"
        );
    }

    #[test]
    fn the_subarea_of_the_map_comes_from_the_positions_and_the_area_from_the_table() {
        let (mut realm, mut s, _rx, _item) = setting(1);
        // area 60 has the subareas 600 (neutral), 601 (side 1), and a new 603 (side 1): two of three for side 1
        realm.presence.conquest.load_subareas("603:60:1:1:600\n").unwrap();
        assert_eq!(
            realm.handle(&mut s, "Cb").messages,
            vec![ServerMessage::ConquestBalance { world: 0, area: 67 }],
            "the area of the subarea, not the area of the map"
        );
        realm.presence.map_positions.clear();
        assert_eq!(
            realm.handle(&mut s, "Cb").messages,
            vec![ServerMessage::ConquestBalance { world: 0, area: 0 }],
            "without positions the area of the map stands for both again"
        );
    }

    #[test]
    fn the_subarea_file_gives_the_area_the_neighbours_and_what_cannot_be_conquered() {
        let mut c = crate::conquest::Conquest::default();
        c.load_subareas("# subarea:area:conquerable:side:neighbours\n10:1:1:2:11,12\n11:1:0:0:\n12:1:1:0:10\n")
            .unwrap();
        assert_eq!((c.area_of(10), c.side_of(10), c.conquerable(11), c.conquerable(12)), (Some(1), 2, false, true));
        assert!(c.owns_near(12, 2) && !c.owns_near(12, 1) && !c.owns_near(11, 2));
        assert_eq!(c.balance_area(1, 2), 50, "the subarea that cannot be conquered is not counted");
        assert!(c.load_subareas("10:1:1:2\n").is_err() && c.load_subareas("a:1:1:0:\n").is_err());
        assert_eq!(
            c.place(11, 1, (1, 1), 0, 0),
            Err(PlaceRefusal::Held),
            "a subarea that cannot be conquered refuses the prism"
        );
        assert_eq!(c.place(10, 1, (1, 1), 0, 0), Err(PlaceRefusal::Held), "it has a side");
        assert_eq!(c.place(99, 1, (1, 1), 0, 0), Err(PlaceRefusal::Forbidden), "not in the table");
        assert!(c.load(None).is_ok());
    }

    #[test]
    fn prisms_and_sides_survive_a_restart() {
        let (mut realm, mut s, _rx, item) = setting(1);
        let store = with_store(&mut realm);
        realm.now = 500;
        realm.handle(&mut s, &format!("OU{item}"));
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!((loaded.prisms.len(), loaded.prisms[0].id, loaded.prisms[0].subarea), (1, -105, 600));
        let mut fresh = crate::conquest::Conquest::default();
        fresh.load_subareas("600:60:1:0:601\n601:60:1:1:600\n602:61:1:0:\n").unwrap();
        let back = fresh.with_rows(&loaded.prisms, &loaded.conquest_sides);
        let prism = back.prism_of(600).expect("the prism is back");
        assert_eq!((prism.side, prism.map, prism.cell, prism.placed_at, prism.area), (1, 10294, 200, 500, 60));
        assert_eq!(back.side_of(600), 1);
        assert_eq!(back.state_text(600), "-1");
        assert_eq!(back, realm.presence.conquest, "the same conquest after the restart");
    }

    /// The prism fight: Bow (side 1, 1), Belle (side 2, 2) and Chris (side 1, 3) on the start map, which is subarea 600
    /// (next to 601, held by side 1); a normal prism of side 2 stands on the cell of the group. Each one listens.
    struct Siege {
        realm: Realm,
        bow: Session,
        belle: Session,
        chris: Session,
        heard: [Receiver<ServerMessage>; 3],
        prism: i32,
    }

    fn siege() -> Siege {
        let (mut realm, _grid, _from, group) = three_heroes();
        let map = realm.start.0;
        realm.presence.map_positions.insert(map, MapPosition { x: 1, y: 2, subarea: 600 });
        realm.presence.conquest.load_subareas("600:60:1:0:601\n601:60:1:1:600\n").unwrap();
        let prism = realm.presence.conquest.place(600, 2, (map, group as u32), 0, 0).unwrap().id;
        realm.now = crate::conquest::NEW_SECONDS + 1;
        let mut sessions = Vec::new();
        let mut heard = Vec::new();
        for (i, side) in [1u8, 2, 1].into_iter().enumerate() {
            let (tx, rx) = std::sync::mpsc::channel();
            realm.presence.open(i as u64 + 1, tx);
            let mut s = log_in_as(&mut realm, i as u64 + 1, i as i64 + 1);
            realm.handle(&mut s, "GI");
            realm.characters.get_mut(CharacterId(i as i64 + 1)).unwrap().standing = Standing::joined(side);
            sessions.push(s);
            heard.push(rx);
        }
        let [bow, belle, chris]: [Session; 3] = sessions.try_into().ok().unwrap();
        let heard: [Receiver<ServerMessage>; 3] = heard.try_into().ok().unwrap();
        for rx in &heard {
            let _ = rx.try_iter().count();
        }
        Siege { realm, bow, belle, chris, heard, prism }
    }

    fn notices(rx: &Receiver<ServerMessage>) -> Vec<String> {
        rx.try_iter()
            .filter_map(|m| match m {
                ServerMessage::PrismNotice(t) => Some(t),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn attacking_a_prism_starts_a_fight_of_kind_2_with_the_prism_alone_in_team_1_and_tells_its_side() {
        let mut t = siege();
        let started = t.realm.handle(&mut t.bow, &format!("GA912{}", t.prism)).messages;
        assert_eq!(started[0], ServerMessage::MapActors(vec![ActorChange::Leave(i64::from(t.prism))]));
        let ServerMessage::FightJoined(join) = &started[1] else { panic!("{started:?}") };
        assert_eq!((join.kind, join.time_ms), (2, 45_000));
        assert_eq!(t.realm.presence.conquest.state_text(600), "-2");
        let fight = t.realm.fights.get(t.bow.fight.unwrap()).unwrap();
        let foe = fight.fighters.iter().find(|f| f.team == 1).unwrap();
        assert_eq!((foe.max_life, foe.max_ap, foe.max_mp, foe.template, foe.ia), (10_000, 6, 0, None, 0));
        let ServerMessage::MapActors(lines) = fight.gm_packet() else { panic!() };
        let text: Vec<String> = lines.iter().map(|l| format!("{l:?}")).collect();
        assert!(
            text.iter().any(|l| l.contains(";1112;-2;8100^100;1;-1;-1;-1;0,0,0,0;10000;6;0;9;9;9;9;9;9;9;1")),
            "{text:?}"
        );
        // the side of the prism hears the attack and the lists; the attackers' side hears nothing
        let heard = notices(&t.heard[1]);
        assert!(heard[0].starts_with('A') && heard[0].ends_with("|1|2"), "{heard:?}");
        assert!(heard.iter().any(|n| n.starts_with("p+-") && n.contains("|1;Bow;5;0;")), "{heard:?}");
        assert!(heard.iter().any(|n| n.starts_with("P+-") && !n.contains('|')), "no defender yet: {heard:?}");
        assert!(notices(&t.heard[2]).is_empty());
        // the map sees the prism leave and the menu shows it in a fight
        assert!(t.realm.presence.conquest.prism(t.prism).is_some_and(|p| p.fighting));
    }

    #[test]
    fn a_prism_next_to_nothing_of_the_attackers_side_is_refused_with_no_fight() {
        let mut t = siege();
        t.realm.presence.conquest.hold(601, 60, 0, 0);
        let said = t.realm.handle(&mut t.bow, &format!("GA912{}", t.prism)).messages;
        assert_eq!(said, vec![im_message("1157", None)]);
        assert!(t.bow.fight.is_none() && t.realm.fights.ids().is_empty());
    }

    #[test]
    fn the_characters_of_the_prism_side_join_team_1_with_cfj_and_the_others_are_refused() {
        let mut t = siege();
        t.realm.handle(&mut t.bow, &format!("GA912{}", t.prism));
        let _ = notices(&t.heard[1]);
        assert_eq!(t.realm.handle(&mut t.chris, "CFJ").messages, vec![ServerMessage::Nothing], "the attackers' side");
        let said = t.realm.handle(&mut t.belle, "CFJ").messages;
        assert!(said.is_empty(), "{said:?}");
        let id = t.bow.fight.unwrap();
        assert_eq!(t.belle.fight, Some(id));
        let fight = t.realm.fights.get(id).unwrap();
        assert_eq!(fight.team_heroes(1), vec![2]);
        assert!(!fight.started, "the fight waits for the attackers");
        // the defenders list of the side now has her, and CIJ brings the lists first to the side
        let lists = notices(&t.heard[1]);
        assert!(lists.iter().any(|n| n.starts_with("P+-") && n.contains("|2;Belle;")), "{lists:?}");
        // the defender is ready already: the last attacker's mark starts the fight
        t.realm.handle(&mut t.bow, "GR1");
        assert!(t.realm.fights.get(id).unwrap().started, "a defender is ready on joining");
    }

    #[test]
    fn nobody_joins_the_fight_against_the_prism_once_it_has_begun_or_when_it_has_no_fight() {
        let mut t = siege();
        assert!(t.realm.handle(&mut t.belle, "CFJ").messages.is_empty(), "no fight: no answer");
        t.realm.handle(&mut t.bow, &format!("GA912{}", t.prism));
        t.realm.handle(&mut t.bow, "GR1");
        assert!(t.realm.fights.get(t.bow.fight.unwrap()).unwrap().started);
        assert_eq!(t.realm.handle(&mut t.belle, "CFJ").messages, vec![ServerMessage::Nothing]);
        assert!(t.belle.fight.is_none());
    }

    #[test]
    fn the_team_of_a_prism_fight_is_chosen_by_the_side_of_who_joins_by_ga903() {
        let mut t = siege();
        t.realm.handle(&mut t.bow, &format!("GA912{}", t.prism));
        assert_eq!(t.realm.handle(&mut t.belle, "GA903;1").messages, vec![ServerMessage::ActionRefused]);
        let said = t.realm.handle(&mut t.chris, "GA903;1").messages;
        assert!(matches!(said.first(), Some(ServerMessage::FightJoined(_))), "{said:?}");
        assert_eq!(t.realm.fights.get(t.bow.fight.unwrap()).unwrap().team_heroes(0), vec![1, 3]);
    }

    /// The fight of `siege` started, and everything of team 1 dead (or everything of team 0 when `prism_wins`): ended.
    fn finish(t: &mut Siege, prism_wins: bool) -> Vec<ServerMessage> {
        t.realm.handle(&mut t.bow, &format!("GA912{}", t.prism));
        t.realm.handle(&mut t.bow, "GR1");
        let id = t.bow.fight.unwrap();
        t.realm.handle(&mut t.bow, "Gt");
        let dying = u8::from(!prism_wins);
        for f in t.realm.fights.get_mut(id).map(|f| f.fighters.iter_mut().filter(|f| f.team == dying)).unwrap() {
            f.life = 0;
        }
        t.realm.handle(&mut t.bow, "Gt").messages
    }

    #[test]
    fn a_prism_that_dies_is_taken_the_subarea_stays_neutral_for_five_minutes_and_its_side_hears_it() {
        let mut t = siege();
        let ended = finish(&mut t, false);
        let raw = ended.iter().find_map(|m| match m {
            ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
            _ => None,
        });
        assert!(raw.is_some_and(|r| r.contains("|2|")), "the end names the fight kind 2");
        assert!(t.realm.presence.conquest.prism(t.prism).is_none(), "removed");
        assert_eq!(t.realm.presence.conquest.side_of(600), 0, "nobody holds the subarea");
        assert_eq!(t.realm.presence.conquest.state_text(600), "-3", "and it has no prism");
        let now = t.realm.now;
        assert!(t.realm.presence.conquest.is_waiting(600, now));
        assert!(!t.realm.presence.conquest.is_waiting(600, now + crate::conquest::NEUTRAL_SECONDS));
        let heard: Vec<ServerMessage> = t.heard[1].try_iter().collect();
        assert!(heard.contains(&ServerMessage::SubareaSide { subarea: 600, side: 0, n: 0 }), "{heard:?}");
        assert!(heard.iter().any(|m| matches!(m, ServerMessage::PrismNotice(n) if n.starts_with('D'))));
        assert_eq!(t.realm.characters.get(CharacterId(1)).unwrap().standing.honor, 0, "a lone prism gives no honor");
    }

    #[test]
    fn a_prism_that_wins_stands_again_and_the_attackers_lose_energy() {
        let mut t = siege();
        let before = t.realm.characters.get(CharacterId(1)).unwrap().energy;
        let ended = finish(&mut t, true);
        assert!(ended.iter().any(|m| matches!(m, ServerMessage::FightEnded { .. })));
        assert!(t.realm.characters.get(CharacterId(1)).unwrap().energy < before);
        let prism = t.realm.presence.conquest.prism(t.prism).expect("still there");
        assert!(!prism.fighting);
        assert_eq!(t.realm.presence.conquest.side_of(600), 2);
        assert_eq!(t.realm.presence.conquest.state_text(600), "-1");
        let heard = notices(&t.heard[1]);
        assert!(heard.iter().any(|n| n.starts_with('S')), "{heard:?}");
    }

    #[test]
    fn with_defenders_the_honor_of_the_fight_is_given_to_the_winners_and_taken_from_the_losers() {
        let mut t = siege();
        t.realm.characters.get_mut(CharacterId(2)).unwrap().standing.honor = 500;
        t.realm.handle(&mut t.bow, &format!("GA912{}", t.prism));
        t.realm.handle(&mut t.belle, "CFJ");
        t.realm.handle(&mut t.bow, "GR1");
        let id = t.bow.fight.unwrap();
        t.realm.handle(&mut t.bow, "Gt");
        for f in t.realm.fights.get_mut(id).map(|f| f.fighters.iter_mut().filter(|f| f.team == 1)).unwrap() {
            f.life = 0;
        }
        t.realm.handle(&mut t.bow, "Gt");
        assert!(t.realm.characters.get(CharacterId(1)).unwrap().standing.honor > 0, "the attacker won honor");
        assert!(t.realm.characters.get(CharacterId(2)).unwrap().standing.honor < 500, "the defender lost some");
        assert_eq!(t.realm.presence.conquest.side_of(600), 0);
    }

    #[test]
    fn the_object_of_action_23_takes_the_character_to_the_nearest_prism_of_its_side() {
        let (mut realm, mut s, _rx, _item) = setting(1);
        realm.maps = MapIndex::with(&[(10294, "synthetic", "ab"), (1002, "synthetic", ""), (1003, "synthetic", "")]);
        realm.presence.map_positions.insert(1002, MapPosition { x: 5, y: 5, subarea: 601 });
        realm.presence.map_positions.insert(1003, MapPosition { x: 2, y: 2, subarea: 602 });
        realm.presence.conquest.hold(601, 60, 1, 1002);
        realm.presence.conquest.hold(602, 61, 1, 1003);
        realm.presence.conquest.hold(603, 61, 2, 10294);
        realm
            .presence
            .catalog
            .object_actions
            .insert(8991, vec![ObjectAction { template: 8991, kind: "23".into(), args: String::new() }]);
        let item = realm.inventories.give("Bow", 8991, 1, "");
        let said = realm.handle(&mut s, &format!("OU{item}")).messages;
        assert!(said.contains(&ServerMessage::ItemRemoved(item)), "{said:?}");
        assert!(said.iter().any(|m| matches!(m, ServerMessage::MapData { map, .. } if map.0 == 1003)), "{said:?}");
        // a neutral one, or a side with no prism, goes nowhere and keeps the object
        let (mut realm, mut s, _rx, _item) = setting(2);
        realm
            .presence
            .catalog
            .object_actions
            .insert(8991, vec![ObjectAction { template: 8991, kind: "23".into(), args: String::new() }]);
        let item = realm.inventories.give("Bow", 8991, 1, "");
        assert!(realm.handle(&mut s, &format!("OU{item}")).messages.is_empty());
        assert_eq!(realm.inventories.of("Bow").iter().find(|i| i.id == item).map(|i| i.quantity), Some(1));
    }
}
