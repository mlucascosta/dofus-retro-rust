//! A fight seen from outside its teams (spec 41 §38): the character that watches it from the map (`GA903<fight>`), the
//! flag and the fight count the map shows (`Gc+`, `Gc-`, `fC`), the spells of the characters the challenges read, and the
//! energy a character loses by leaving its fight in the placement.

use super::*;
use crate::fight::FightFlag;
use retro_protocol::map::FlagSide;

/// One side of a flag: the character or group that stands for it, its cell and the two numbers it is drawn with.
pub(super) fn side(id: i64, cell: i32, look: &str) -> FlagSide {
    FlagSide { id, cell, look: look.to_owned() }
}

/// The fight `id` was just created on its map: the map sees the flag, and the fight in its count (`Gc+`).
pub(super) fn announce_flag(world: &mut World, id: FightId, kind: u8, chief: FlagSide, other: FlagSide) {
    let Some(fight) = world.fights.get_mut(id) else {
        return;
    };
    let map = fight.map;
    let message = ServerMessage::FightFlag { kind, chief: chief.clone(), other: other.clone() };
    fight.flag = Some(FightFlag { kind, chief, other, gone: false });
    world.presence.send_to_map(map, None, message);
}

/// The flags of the fights that started leave their maps (`Gc-`); the count of fights goes to the map too (`fC`).
pub(super) fn sweep_flags(world: &mut World) {
    for id in world.fights.ids() {
        let Some(fight) = world.fights.get_mut(id) else {
            continue;
        };
        let started = fight.started;
        let map = fight.map;
        let Some(flag) = fight.flag.as_mut().filter(|f| !f.gone && started) else {
            continue;
        };
        flag.gone = true;
        let gone = ServerMessage::FightFlagGone(flag.chief.id);
        world.presence.send_to_map(map, None, gone);
    }
}

/// The map hears how many fights are on it (a fight ended or was cancelled).
pub(super) fn tell_fight_count(world: &World, map: u32) {
    let count = world.fights.ids().into_iter().filter_map(|id| world.fights.get(id)).filter(|f| f.map == map).count();
    world.presence.send_to_map(map, None, ServerMessage::FightsOnMap(u32::try_from(count).unwrap_or(0)));
}

/// The characters of the fight `id` give the fight the spells they know (the challenges 7, 12, 14 and 15 read them).
pub(super) fn refresh_known_spells(world: &mut World, id: FightId) {
    let Some(heroes) = world.fights.get(id).map(|f| f.heroes.clone()) else {
        return;
    };
    let known: Vec<(i64, Vec<u32>)> = heroes
        .into_iter()
        .filter_map(|h| {
            let c = world.characters.get(CharacterId(h))?;
            Some((h, c.known_spells(&world.spells.classes).iter().map(|k| k.spell).collect()))
        })
        .collect();
    if let Some(fight) = world.fights.get_mut(id) {
        fight.known_spells.extend(known);
    }
}

/// The spectators of the fight `id` are sent back to the map (`GV`): the chiefs blocked them.
pub(super) fn kick_spectators(world: &mut World, id: FightId) {
    let Some(fight) = world.fights.get_mut(id) else {
        return;
    };
    for spectator in std::mem::take(&mut fight.spectators) {
        world.presence.send_to_character(spectator, ServerMessage::FightLeft);
        world.presence.leave_fight(spectator);
    }
}

/// What a character that leaves its fight in the placement (or cancels it) pays: energy, unless the fight is a duel. The
/// notice, the death packets when the energy ends, and one point of life otherwise.
pub(super) fn leave_penalty(world: &mut World, id: FightId, hero: i64, map: u32, cell: i32) -> Vec<ServerMessage> {
    let me = CharacterId(hero);
    let Some(fight) = world.fights.get(id) else {
        return Vec::new();
    };
    if fight.pvp == Some(crate::pvp::PvpKind::Challenge) {
        return Vec::new();
    }
    let collector = fight.collector.is_some();
    let level = world.characters.get(me).map_or(1, |c| c.level);
    let loss = energy::leave_loss(level, collector);
    let before = world.characters.get(me).map_or(energy::MAX_ENERGY, |c| c.energy);
    let left = energy::after_loss(before, loss);
    world.characters.set_energy(me, left);
    let mut out = vec![ServerMessage::Info { code: "034".to_owned(), params: Some(loss.to_string()) }];
    if left == energy::DEAD {
        out.extend(super::login::death_messages(world, hero, map, cell));
    } else {
        world.characters.set_life(me, 1);
    }
    out
}

impl Session {
    /// `GA903<fight>`: the character watches the fight from the map. It needs a fight of its map that started and did not
    /// block the spectators, and the character must be free and alive; a refusal is `Im157`. The map sees it leave, the
    /// fight hears `Im036` with its name, and what happens in the fight reaches it from then on.
    pub(super) fn spectate_fight(&mut self, number: u32, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![super::dialog::im_message("157", None)], close: false };
        let (Some(me), Some((map, _)), None) = (self.selected, self.place, self.fight) else {
            return refused;
        };
        let dead = world.characters.get(me).is_none_or(|c| c.energy == energy::DEAD);
        let Some(fight) = world.fights.get(number).filter(|f| f.map == map) else {
            return refused;
        };
        if dead || self.trading(world) || fight.heroes.contains(&me.0) {
            return refused;
        }
        let Some(messages) = fight.spectate_messages() else {
            return refused;
        };
        let name = world.characters.get(me).map(|c| c.name.clone());
        let notice = super::dialog::im_message("036", name);
        let Some(fight) = world.fights.get_mut(number) else {
            return refused;
        };
        for hero in fight.audience() {
            world.presence.send_to_character(hero, notice.clone());
        }
        fight.spectators.push(me.0);
        if let Some(conn) = self.link {
            world.presence.leave(conn);
            world.presence.join_fight(conn, me.0);
        }
        self.fight = Some(number);
        Reply { messages, close: false }
    }

    /// `GQ` by a spectator: it goes back to the map (`GV`).
    pub(super) fn stop_spectating(&mut self, world: &mut World) -> Reply {
        let me = self.hero();
        if let Some(fight) = self.fight.and_then(|id| world.fights.get_mut(id)) {
            fight.spectators.retain(|&s| s != me);
        }
        world.presence.leave_fight(me);
        self.fight = None;
        if let Some(id) = self.selected {
            self.follow_table(id, world);
        }
        Reply { messages: vec![ServerMessage::FightLeft], close: false }
    }
}
