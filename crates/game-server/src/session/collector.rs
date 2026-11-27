//! Collectors of the guilds (spec 53 §3): putting one on the map, taking it off, the panel of the guild, and what the
//! fights of the map give it.

use super::*;
use crate::collectors::{Collector, PlaceRefusal};
use crate::guilds;

fn now_ms() -> u64 {
    u64::try_from(super::pet::unix_ms()).unwrap_or(0)
}

/// A number from 1 to `top` for the name of a collector (the game draws it).
fn draw(top: u32) -> u32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::from(d.subsec_nanos()) ^ d.as_secs().wrapping_mul(0x9E37_79B9));
    (nanos.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as u32 % top + 1
}

/// The coordinates of a map as the notices give them: the ones the zaaps know, `0,0` for the others.
fn coordinates(world: &World, map: u32) -> (i32, i32) {
    world.zaaps.get(map).map_or((0, 0), |z| (z.x, z.y))
}

/// The panel of the collectors of a guild (`gITM`).
pub(super) fn collector_panel(world: &World, guild: u32) -> Option<ServerMessage> {
    let guild = world.presence.guilds.get(guild)?;
    Some(ServerMessage::GuildCollectors(world.presence.collectors.panel(guild, |map| coordinates(world, map))))
}

/// The members of a guild that are in the game, but `except`.
fn online_members(world: &World, guild: u32, except: Option<CharacterId>) -> Vec<CharacterId> {
    let Some(guild) = world.presence.guilds.get(guild) else {
        return Vec::new();
    };
    guild.members.keys().copied().filter(|id| Some(*id) != except && world.presence.is_playing(*id)).collect()
}

impl Session {
    /// The panel and the notice of a change of the collectors, to the members of the guild in the game: the one who did
    /// it gets them in its reply (the returned messages), the others by their connections.
    fn collector_tell(&self, world: &World, guild: u32, notice: String) -> Vec<ServerMessage> {
        let Some(panel) = collector_panel(world, guild) else {
            return Vec::new();
        };
        let messages = [panel, ServerMessage::GuildCollectorNotice(notice)];
        for member in online_members(world, guild, self.selected) {
            for message in &messages {
                world.presence.send_to_player(member, message.clone());
            }
        }
        messages.to_vec()
    }

    /// `gH`: puts a collector of the guild on the map of the character (spec 53 §3.2).
    pub(super) fn collector_place(&mut self, world: &mut World) -> Reply {
        let (Some(me), Some((map, cell))) = (self.selected, self.place) else {
            return Reply::default();
        };
        let Some((guild, member)) = world.presence.guilds.member(me) else {
            return Reply::default();
        };
        if self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || !member.can(guilds::PLACE_COLLECTOR)
            || !guild.has_enough_members()
        {
            return Reply::default();
        }
        let (guild_id, level, allowed, price) = (guild.id, guild.level, guild.collectors, guild.collector_price());
        let info = |code: &str, params: Option<String>| Reply {
            messages: vec![ServerMessage::Info { code: code.to_owned(), params }],
            close: false,
        };
        let kamas = world.characters.get(me).map_or(0, |c| c.kamas);
        if kamas < price {
            return info("182", None);
        }
        let now = now_ms();
        match world.presence.collectors.may_place(guild_id, level, allowed, map, now) {
            Err(PlaceRefusal::MapTaken) => return info("1168", Some("1".into())),
            Err(PlaceRefusal::Limit) => return Reply::default(),
            Err(PlaceRefusal::Wait(minutes)) => return info("1167", Some(minutes.to_string())),
            Ok(()) => {}
        }
        let Some(placer) = world.characters.get_mut(me) else {
            return Reply::default();
        };
        placer.kamas -= price;
        let placed_by = placer.name.clone();
        let number = world.presence.collectors.next_number();
        let collector = Collector {
            number,
            map,
            cell,
            guild: guild_id,
            name: (draw(129), draw(227)),
            placed_by: placed_by.clone(),
            placed_at: now,
            kamas: 0,
            xp: 0,
            items: Vec::new(),
        };
        let actor = world.presence.guilds.get(guild_id).map(|g| world.presence.collectors.place(collector).actor(g));
        let Some(actor) = actor else {
            return Reply::default();
        };
        let appears = ServerMessage::MapActors(vec![ActorChange::Enter(actor)]);
        world.presence.send_to_map(map, self.link, appears.clone());
        let (x, y) = coordinates(world, map);
        let full_name = world.presence.collectors.on_map(map).map(Collector::full_name).unwrap_or_default();
        let mut messages = vec![appears];
        if let Some(c) = world.characters.get(me) {
            messages.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
        }
        messages.extend(self.collector_tell(world, guild_id, format!("S{full_name}|{map}|{x}|{y}|{placed_by}")));
        crate::persist::save(world);
        crate::persist::save_guilds(world);
        Reply { messages, close: false }
    }

    /// `gF<id>`: takes a collector of the guild off its map (spec 53 §3.3).
    pub(super) fn collector_remove(&mut self, actor: i64, world: &mut World) -> Reply {
        let Some(me) = self.selected else {
            return Reply::default();
        };
        let Some((guild, member)) = world.presence.guilds.member(me) else {
            return Reply::default();
        };
        if self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || !member.can(guilds::PLACE_COLLECTOR)
        {
            return Reply::default();
        }
        let guild_id = guild.id;
        let Some(number) = world.presence.collectors.by_actor(actor).filter(|c| c.guild == guild_id).map(|c| c.number)
        else {
            return Reply::default();
        };
        let Some(gone) = world.presence.collectors.remove(number) else {
            return Reply::default();
        };
        let leaves = ServerMessage::MapActors(vec![ActorChange::Leave(gone.actor_id())]);
        world.presence.send_to_map(gone.map, self.link, leaves.clone());
        let (x, y) = coordinates(world, gone.map);
        let my_name = world.characters.get(me).map(|c| c.name.clone()).unwrap_or_default();
        let mut messages = vec![leaves];
        messages.extend(self.collector_tell(
            world,
            guild_id,
            format!("R{}|{}|{x}|{y}|{my_name}", gone.full_name(), gone.map),
        ));
        crate::persist::save_guilds(world);
        Reply { messages, close: false }
    }
}

/// The guild is gone: its collectors leave the maps (spec 53 §1.6).
pub(super) fn collectors_of_a_gone_guild(world: &mut World, guild: u32) {
    for gone in world.presence.collectors.remove_guild(guild) {
        let leaves = ServerMessage::MapActors(vec![ActorChange::Leave(gone.actor_id())]);
        world.presence.send_to_map(gone.map, None, leaves);
    }
}

/// The collectors standing on `map`, as the actors a character entering it sees.
pub(super) fn collector_actors(world: &World, map: u32) -> Vec<ActorChange> {
    let Some(collector) = world.presence.collectors.on_map(map) else {
        return Vec::new();
    };
    world
        .presence
        .guilds
        .get(collector.guild)
        .map(|guild| vec![ActorChange::Enter(collector.actor(guild))])
        .unwrap_or_default()
}

/// What the collector of the map took of the fight, written as the entry the end message adds for it (spec 53 §3.4);
/// None when the fight gave it nothing to show (no collector on the map, a lost fight or one with no monsters).
pub(super) fn collector_after_fight(world: &mut World, fight: &Fight) -> Option<String> {
    if fight.outcome() != Some(0) || fight.group.is_none() {
        return None;
    }
    let collector = world.presence.collectors.on_map(fight.map)?;
    let guild = world.presence.guilds.get(collector.guild)?;
    let winners: Vec<u32> = fight
        .heroes
        .iter()
        .filter(|&&h| !fight.has_left(h))
        .filter_map(|&h| world.characters.get(CharacterId(h)).map(|c| c.level))
        .collect();
    let wisdom = f64::from(guild.level) * 0.5 + f64::from(guild.stat(guilds::STAT_WISDOM));
    let (xp, kamas, items) = fight.collector_share(&winners, wisdom, guild.stat(guilds::STAT_PROSPECTING));
    let (level, guild_xp, ceiling) = (guild.level, guild.xp, guilds::ceiling_xp(world.levels, guild.level));
    let max_pods = u64::from(guild.stat(guilds::STAT_PODS));
    let table = world.items;
    let held_before = collector.items.clone();
    let collector = world.presence.collectors.on_map_mut(fight.map)?;
    collector.take(xp, kamas, &items, max_pods, table);
    let taken: Vec<String> = collector
        .items
        .iter()
        .filter_map(|(model, held)| {
            let before = held_before.iter().find(|(m, _)| m == model).map_or(0, |(_, q)| *q);
            (*held > before).then(|| format!("{model}~{}", held - before))
        })
        .collect();
    let entry = format!(
        "5;{};{};{level};0;{level};{guild_xp};{ceiling};;{xp};;{};{kamas}|",
        collector.actor_id(),
        collector.full_name(),
        taken.join(",")
    );
    crate::persist::save_guilds(world);
    Some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;

    /// A guild of Bow with ten members, room for one collector, and kamas for it; Bow on the start map.
    fn realm_with_guild() -> (Realm, Session) {
        let (mut realm, _grid, _from, _group) = three_heroes();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        for id in 10..19 {
            guild.add_member(CharacterId(id), 0);
        }
        guild.collectors = 1;
        guild.level = 3;
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 5000;
        (realm, s1)
    }

    fn info(code: &str, params: Option<&str>) -> ServerMessage {
        ServerMessage::Info { code: code.into(), params: params.map(str::to_owned) }
    }

    #[test]
    fn placing_a_collector_costs_kamas_needs_room_and_tells_the_map_and_the_guild() {
        let (mut realm, mut s1) = realm_with_guild();
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 1000;
        assert_eq!(realm.handle(&mut s1, "gH").messages, vec![info("182", None)], "1030 kamas are needed at level 3");
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 5000;
        let placed = realm.handle(&mut s1, "gH").messages;
        let [ServerMessage::MapActors(appears), ServerMessage::Stats(_), ServerMessage::GuildCollectors(panel), ServerMessage::GuildCollectorNotice(notice)] =
            &placed[..]
        else {
            panic!("{placed:?}")
        };
        let ActorChange::Enter(actor) = &appears[0] else { panic!() };
        assert_eq!((actor.id(), actor.kind()), (Some(-10_000), Some(retro_protocol::map::ActorKind::Other(-6))));
        assert!(panel.starts_with("+-10000;") && panel.ends_with(";0;0;45000;7;"), "{panel}");
        assert!(notice.starts_with('S') && notice.ends_with("|1001|0|0|Bow"), "{notice}");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, 5000 - 1030);
        // the other character on the map sees it appear
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(heard.contains(&ServerMessage::MapActors(appears.clone())), "{heard:?}");
        // one per map, and the guild only has the one it paid for
        assert_eq!(realm.handle(&mut s1, "gH").messages, vec![info("1168", Some("1"))]);
        s1.place = Some((1002, 100));
        assert!(realm.handle(&mut s1, "gH").messages.is_empty(), "the guild may have one");
        // the boost panel counts it
        let ServerMessage::GuildBoosts(boosts) = realm.handle(&mut s1, "gIB").messages.remove(0) else { panic!() };
        assert!(boosts.starts_with("1|1|"), "{boosts}");
        let ServerMessage::GuildCollectors(again) = realm.handle(&mut s1, "gIT").messages.remove(0) else { panic!() };
        assert_eq!(&again, panel);
    }

    #[test]
    fn a_member_needs_the_right_and_the_guild_ten_members() {
        let (mut realm, mut s1) = realm_with_guild();
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        guild.members.get_mut(&CharacterId(1)).unwrap().rank = 5;
        guild.members.get_mut(&CharacterId(1)).unwrap().rights = guilds::BOOST;
        assert!(realm.handle(&mut s1, "gH").messages.is_empty(), "no right to put one");
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        guild.members.get_mut(&CharacterId(1)).unwrap().rights = guilds::LEADER;
        for id in 10..13 {
            guild.members.remove(&CharacterId(id));
        }
        assert!(realm.handle(&mut s1, "gH").messages.is_empty(), "fewer than ten members");
    }

    #[test]
    fn taking_it_off_makes_the_map_wait_and_a_character_entering_sees_the_collector() {
        let (mut realm, mut s1) = realm_with_guild();
        realm.handle(&mut s1, "gH");
        let (tx2, _rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s2 = log_in_as(&mut realm, 2, 2);
        let entered = realm.handle(&mut s2, "GI").messages;
        let ServerMessage::MapActors(actors) = &entered[0] else { panic!("{entered:?}") };
        assert!(actors.iter().any(|a| matches!(a, ActorChange::Enter(x) if x.id() == Some(-10_000))), "{actors:?}");
        let removed = realm.handle(&mut s1, "gF-10000").messages;
        let [ServerMessage::MapActors(leaves), ServerMessage::GuildCollectors(panel), ServerMessage::GuildCollectorNotice(notice)] =
            &removed[..]
        else {
            panic!("{removed:?}")
        };
        assert_eq!(leaves, &vec![ActorChange::Leave(-10_000)]);
        assert_eq!(panel, "null");
        assert!(notice.starts_with('R') && notice.ends_with("|Bow"), "{notice}");
        // the map waits thirty minutes (level 3) from when it was put
        let waited = realm.handle(&mut s1, "gH").messages;
        let [ServerMessage::Info { code, params: Some(minutes) }] = &waited[..] else { panic!("{waited:?}") };
        assert_eq!(code, "1167");
        assert!(["29", "30"].contains(&minutes.as_str()), "{minutes}");
    }

    #[test]
    fn a_guild_that_is_gone_takes_its_collectors_off_the_maps_and_the_store_keeps_the_rest() {
        let (characters, store) = crate::persist::testing::stored("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut realm = Realm::new("");
        realm.characters = characters;
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        for id in 10..19 {
            guild.add_member(CharacterId(id), 0);
        }
        guild.collectors = 1;
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 5000;
        realm.handle(&mut s1, "gH");
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.collectors.rows(), realm.presence.collectors.rows());
        assert_eq!(loaded.collectors.count_of(1), 1);
        // everybody leaves: the guild and its collector are gone
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        for id in 10..19 {
            guild.members.remove(&CharacterId(id));
        }
        realm.handle(&mut s1, "gKBow");
        assert!(realm.presence.guilds.is_empty());
        assert_eq!(realm.presence.collectors.count_of(1), 0);
        assert!(crate::persist::testing::reload(&store).collectors.rows().is_empty());
    }

    #[test]
    fn a_won_fight_on_the_map_of_a_collector_fills_it_and_the_end_message_has_its_entry() {
        let (mut realm, grid, from, group) = three_heroes();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let guild = realm.presence.guilds.of_mut(CharacterId(1)).unwrap();
        for id in 10..19 {
            guild.add_member(CharacterId(id), 0);
        }
        guild.collectors = 1;
        realm.characters.get_mut(CharacterId(1)).unwrap().kamas = 5000;
        realm.handle(&mut s1, "gH");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        realm.handle(&mut s1, "GR1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        realm.handle(&mut s1, "Gt");
        for f in realm.fights.get_mut(id).map(|f| f.fighters.iter_mut().filter(|f| f.team == 1)).unwrap() {
            f.life = 0;
        }
        let ended = realm.handle(&mut s1, "Gt").messages;
        let raw = ended
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
                _ => None,
            })
            .expect("the end");
        let collector = realm.presence.collectors.on_map(1001).unwrap();
        assert!(collector.xp > 0, "a tenth of what a winner would get");
        assert!(raw.contains("|5;-10000;"), "{raw}");
        let entry = raw.split("|5;").nth(1).unwrap();
        assert!(entry.contains(&format!(";{};", collector.xp)), "{entry}");
    }
}
