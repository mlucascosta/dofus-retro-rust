//! The fourth lot (spec 51 §11): the last console commands of the catalogue (`GETAREA`, `ITEMTYPE`, `LINEM`), the dot
//! commands that were left (`.groupe`, `.event`, `.auction`) and the mode of the master of the group (`.master`, `.pass`,
//! `.interval`). The replies are in `retro_game::texts`.

use super::console::{line, notice};
use super::*;
use crate::auctions::Pricing;
use crate::commands::{Order, PlayerCommand};
use crate::events::{Phase, Subscription};
use crate::moderation::JAIL_MAP;
use retro_game::texts;

/// The types of object that are never equipment for `ITEMTYPE` (the large jewels and the pets).
const NOT_EQUIPMENT: [u32; 2] = [crate::items::DOFUS_TYPE, 18];

fn say(text: &str) -> Vec<ServerMessage> {
    vec![line(0, text)]
}

impl Session {
    /// Runs the console command `name` (in capitals) if it is one of this file; `None` for any other name.
    pub(super) fn console_lot4(&mut self, name: &str, words: &[&str], world: &mut World) -> Option<Vec<ServerMessage>> {
        Some(match name {
            "GETAREA" => self.console_get_area(world),
            "ITEMTYPE" => console_item_types(words, world),
            "LINEM" => console_monster_levels(words, world),
            _ => return None,
        })
    }

    /// `GETAREA`: the sub-area of the map of the speaker, the area it belongs to (the table of the sub-areas) and the super-area of the map (the positions of the language file). Each reads -1
    /// when the data does not give it, as the game does for a map without them.
    fn console_get_area(&self, world: &World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.place else {
            return say(&texts::admin_area(-1, -1, -1));
        };
        let subarea = world.presence.map_positions.get(&map).map(|p| p.subarea);
        let area = subarea.and_then(|s| world.presence.conquest.area_of(s));
        let superarea = world.quest_books.super_area_of(map);
        let n = |v: Option<u32>| v.map_or(-1, i64::from);
        say(&texts::admin_area(n(subarea), n(area), n(superarea)))
    }

    /// The dot commands of this lot; the line is the text the player typed.
    pub(super) fn dot_lot4(&mut self, command: PlayerCommand, text: &str, world: &mut World) -> Vec<ServerMessage> {
        let in_jail = self.place.is_some_and(|(map, _)| map == JAIL_MAP);
        match command {
            PlayerCommand::Group if !in_jail && self.fight.is_none() => self.dot_group(world),
            PlayerCommand::Event if !in_jail => self.dot_event(world),
            PlayerCommand::Auction if !in_jail && self.fight.is_none() => self.dot_auction(text, world),
            PlayerCommand::Master => self.dot_master(text, in_jail, world),
            PlayerCommand::Pass => self.dot_pass(world),
            PlayerCommand::Interval => self.dot_interval(text, world),
            _ => Vec::new(),
        }
    }

    /// `.groupe`: makes a group with the other characters that play from the same address, up to the size of a group. Who
    /// is in a group, in a fight or in jail stays out.
    fn dot_group(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some(me) = self.party_me() else { return Vec::new() };
        let Some(ip) = world.presence.ip_of(me.conn).map(str::to_owned) else { return Vec::new() };
        let candidates: Vec<Player> = world
            .presence
            .playing()
            .into_iter()
            .filter(|(conn, id, _, map)| {
                *conn != me.conn
                    && *map != JAIL_MAP
                    && world.presence.ip_of(*conn) == Some(ip.as_str())
                    && world.presence.parties.group(*conn).is_none()
                    && world.presence.fight_conn(id.0).is_none()
            })
            .map(|(conn, character, ..)| Player { conn, character })
            .collect();
        let mut out = Vec::new();
        for other in candidates {
            let Ok(joined) = world.presence.parties.join(me, other) else { break };
            if let Some(messages) = Self::joined_messages(&joined, world) {
                out.extend(Self::party_deliver(me.conn, messages, world));
            }
        }
        out
    }

    /// `.event`: subscribes to the open event, or unsubscribes. The ones already in hear how many places are left.
    fn dot_event(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let (Some(me), Some(conn)) = (self.selected, self.link) else { return Vec::new() };
        let ip = world.presence.ip_of(conn).map(str::to_owned);
        let name = world.presence.events.name().unwrap_or_default().to_owned();
        let own = |text: String| vec![notice(&text)];
        match world.presence.events.subscribe(me, ip.as_deref()) {
            Subscription::NoEvent => Vec::new(),
            Subscription::Full => own(texts::player_event_full(&name)),
            Subscription::Left => own(texts::player_event_left(&name)),
            Subscription::SameNetwork => vec![notice(texts::player_event_same_network())],
            Subscription::AlreadyStarted => own(texts::player_event_started(&name)),
            Subscription::Filled => own(texts::player_event_joined(&name)),
            Subscription::Joined { missing } => {
                let mut out = own(texts::player_event_joined(&name));
                let told = notice(&texts::player_event_missing(missing));
                for who in world.presence.events.participants() {
                    if who == me {
                        out.push(told.clone());
                    } else {
                        world.presence.send_to_player(who, told.clone());
                    }
                }
                out
            }
        }
    }

    /// `.auction show` tells how many objects wait; `.auction <price>` keeps the price of the object about to be put in the
    /// trade with the auctioneer. Nothing for who has no such trade open, is dead, or is a participant of a started event
    /// (the reference's `cantTP`, which also covers the prison and the no-teleport maps; those stay out: no such map flag).
    fn dot_auction(&mut self, text: &str, world: &mut World) -> Vec<ServerMessage> {
        let Some(me) = self.selected else { return Vec::new() };
        let alive = world.characters.get(me).is_some_and(|c| c.energy != energy::DEAD);
        let in_started_event = world.presence.events.phase() == Phase::Started && world.presence.events.contains(me);
        if !alive || in_started_event || !world.presence.auctions.is_open(me) {
            return Vec::new();
        }
        let Some(arg) = text.split(' ').nth(1).filter(|a| !a.is_empty()) else { return Vec::new() };
        if arg.eq_ignore_ascii_case("show") {
            return vec![notice(&texts::player_auction_waiting(world.presence.auctions.len()))];
        }
        vec![notice(&match world.presence.auctions.set_price(me, arg) {
            Pricing::Invalid => texts::player_auction_price().to_owned(),
            Pricing::TooMany => texts::player_auction_too_many().to_owned(),
            Pricing::Set(price) => texts::player_auction_confirm(price),
        })]
    }

    /// The name of a character, empty when it is unknown.
    fn name_of(world: &World, who: CharacterId) -> String {
        world.characters.get(who).map(|c| c.name.clone()).unwrap_or_default()
    }

    /// `.master [name]`: the leader makes the master of the group (itself, or the one named). The others follow it: they
    /// are taken to its place now and each time it changes map. With a master set, `.master` alone ends the mode. With
    /// one name only, any member makes that member the leader and the master.
    fn dot_master(&mut self, text: &str, in_jail: bool, world: &mut World) -> Vec<ServerMessage> {
        let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
        let (Some(me), Some(conn)) = (self.selected, self.link) else { return Vec::new() };
        if words.len() == 2 {
            return self.master_by_name(words[1], me, conn, world);
        }
        if in_jail {
            return Vec::new();
        }
        let Some(group) = world.presence.parties.group(conn).cloned() else {
            return vec![notice(texts::player_master_no_group())];
        };
        if group.leader != me {
            return vec![notice(texts::player_master_not_leader())];
        }
        if words.len() <= 1 {
            if let Some(master) = group.master {
                let told = notice(&texts::player_master_not_following(&Self::name_of(world, master)));
                for member in group.members.iter().filter(|m| m.character != master) {
                    Self::tell_other(self.link, member.conn, told.clone(), world);
                }
                world.presence.parties.set_master(conn, None);
                return vec![notice(texts::player_master_disabled())];
            }
        }
        let target = match words.get(1) {
            Some(name) => world.presence.find_playing(name).map(|(_, id, _)| id),
            None => Some(me),
        };
        let Some(target) = target else { return vec![notice(texts::player_master_unavailable())] };
        if !group.members.iter().any(|m| m.character == target) {
            return vec![notice(&texts::player_master_not_in_group(words.get(1).copied().unwrap_or_default()))];
        }
        world.presence.parties.set_master(conn, Some(target));
        let target_name = Self::name_of(world, target);
        let follow = notice(&texts::player_master_following(&target_name));
        let mut out = Vec::new();
        for member in group.members.iter().filter(|m| m.character != target) {
            if member.conn == conn {
                out.push(follow.clone());
            } else {
                world.presence.send_to(member.conn, follow.clone());
            }
        }
        Self::call_to(world, target, &group.members);
        let you = notice(texts::player_master_you());
        if target == me {
            out.push(you);
        } else {
            world.presence.send_to_player(target, you);
        }
        out
    }

    /// Sends `message` to `conn`, which is not this session.
    fn tell_other(own: Option<ConnId>, conn: ConnId, message: ServerMessage, world: &World) {
        if Some(conn) != own {
            world.presence.send_to(conn, message);
        }
    }

    /// `.master <name>`: the named member of the group becomes its leader and its master.
    fn master_by_name(&mut self, name: &str, me: CharacterId, conn: ConnId, world: &mut World) -> Vec<ServerMessage> {
        let Some((_, target, _)) = world.presence.find_playing(name).filter(|(_, id, _)| *id != me) else {
            return Vec::new();
        };
        let Some(group) = world.presence.parties.group(conn).cloned() else { return Vec::new() };
        if !group.members.iter().any(|m| m.character == target) {
            return vec![notice(&texts::player_master_not_in_group(name))];
        }
        world.presence.parties.set_leader(conn, target);
        world.presence.parties.set_master(conn, Some(target));
        let mut out = Vec::new();
        for member in &group.members {
            let message = ServerMessage::PartyLeader(target.0);
            if member.conn == conn {
                out.push(message);
            } else {
                world.presence.send_to(member.conn, message);
            }
        }
        Self::call_to(world, target, &group.members);
        out
    }

    /// Takes the members of the group to the place of the master, but the ones in a fight or already there.
    fn call_to(world: &mut World, master: CharacterId, members: &[Player]) {
        let place = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&master).copied();
        let Some((map, cell)) = place else { return };
        for member in members.iter().filter(|m| m.character != master) {
            let there = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&member.character).copied();
            if there != Some((map, cell)) && world.presence.fight_conn(member.character.0).is_none() {
                world.presence.give_order(member.conn, Order::Teleport { map, cell });
            }
        }
    }

    /// The master of the group came to `cell` of `map`: the others follow it (they get a teleport order).
    pub(super) fn call_followers(&mut self, id: CharacterId, map: u32, cell: i32, world: &mut World) {
        let Some(conn) = self.link else { return };
        let Some(group) = world.presence.parties.group(conn).filter(|g| g.master == Some(id)) else { return };
        let members = group.members.clone();
        for member in members.iter().filter(|m| m.character != id) {
            if world.presence.fight_conn(member.character.0).is_none() {
                world.presence.give_order(member.conn, Order::Teleport { map, cell });
            }
        }
    }

    /// The master option of this session, `None` when the group has no master or this character is the master. The reply
    /// to give instead is in the error.
    fn follower_option(
        &self,
        world: &World,
        no_master: &'static str,
    ) -> Result<(ConnId, CharacterId), Vec<ServerMessage>> {
        let (Some(me), Some(conn)) = (self.selected, self.link) else { return Err(Vec::new()) };
        match world.presence.parties.master(conn) {
            None => Err(vec![notice(no_master)]),
            Some(master) if master == me => Err(Vec::new()),
            Some(_) => Ok((conn, me)),
        }
    }

    /// `.pass`: a follower of the master passes its turns in the fights, or plays them again.
    fn dot_pass(&mut self, world: &mut World) -> Vec<ServerMessage> {
        match self.follower_option(world, texts::player_pass_no_master()) {
            Ok((_, me)) => vec![notice(texts::player_pass_toggled(world.presence.parties.toggle_pass(me)))],
            Err(reply) => reply,
        }
    }

    /// `.interval <seconds>`: the wait of a follower before it does what the master did, from 1 to 29 seconds, different
    /// from the ones the others set.
    fn dot_interval(&mut self, text: &str, world: &mut World) -> Vec<ServerMessage> {
        let (conn, me) = match self.follower_option(world, texts::player_interval_no_master()) {
            Ok(found) => found,
            Err(reply) => return reply,
        };
        let seconds = text.split(' ').nth(1).and_then(|w| w.parse::<u8>().ok());
        match seconds {
            Some(s) if world.presence.parties.set_interval(conn, me, s) => {
                vec![notice(&texts::player_interval_set(world.presence.parties.option(me).seconds))]
            }
            _ => vec![notice(texts::player_interval_error())],
        }
    }
}

/// `ITEMTYPE <types>`: the models of equipment of the levels 2 to 50 whose type is in the list (the numbers each followed
/// by a comma, as the game reads it); a model made only for the staff, an ethereal one and the Dofus and pets are left out.
fn console_item_types(words: &[&str], world: &World) -> Vec<ServerMessage> {
    let types = words.get(1).copied().unwrap_or_default();
    let mut models: Vec<u32> = world
        .items
        .models()
        .filter(|(_, m)| {
            types.contains(&format!("{},", m.kind))
                && (2..=50).contains(&m.level)
                && !m.effects.is_empty()
                && !m.positions.is_empty()
                && !NOT_EQUIPMENT.contains(&m.kind)
                && !m.effects.contains("32c#")
                && !m.conditions.contains("BI")
        })
        .map(|(n, _)| n)
        .collect();
    models.sort_unstable();
    let list: Vec<String> = models.iter().map(u32::to_string).collect();
    say(&texts::admin_item_types(types, models.len(), &list.join(",")))
}

/// `LINEM <monsters>`: `|monster,level|` for each grade of each monster in the list (the numbers separated by commas).
fn console_monster_levels(words: &[&str], world: &World) -> Vec<ServerMessage> {
    let Some(list) = words.get(1) else { return say(texts::admin_value_invalid()) };
    let mut out = String::from("|");
    for monster in list.split(',').filter_map(|w| w.parse::<u32>().ok()) {
        for grade in world.monsters.grades_of(monster) {
            if let Some(sheet) = world.monsters.sheet(monster, grade) {
                out.push_str(&format!("{monster},{}|", sheet.level));
            }
        }
    }
    say(&texts::admin_monster_levels(&out))
}

#[cfg(test)]
mod tests {
    use super::super::console_admin::tests::{pair, received, said};
    use super::*;
    use crate::session::test_support::*;
    use retro_protocol::ids::CharacterId;
    use retro_protocol::ClientMessage;

    fn dot(realm: &mut Realm, s: &mut Session, line: &str) -> Vec<ServerMessage> {
        realm.handle(s, &format!("BM*|{line}|")).messages
    }

    fn notice_text(messages: &[ServerMessage]) -> Option<&str> {
        messages.iter().find_map(|m| match m {
            ServerMessage::ServerNotice(t) => Some(t.as_str()),
            _ => None,
        })
    }

    /// Bow and Belle in a group, Bow the leader.
    fn grouped() -> (Realm, Session, Session, std::sync::mpsc::Receiver<ServerMessage>) {
        let (mut realm, mut bow, mut belle, rx) = pair(-1);
        realm.handle(&mut bow, "PIBelle");
        realm.handle(&mut belle, "PA");
        received(&rx);
        (realm, bow, belle, rx)
    }

    /// Bow (a group of the staff, the leader) and Belle in a group.
    fn grouped_admin() -> (Realm, Session, Session, std::sync::mpsc::Receiver<ServerMessage>) {
        let (mut realm, mut bow, mut belle, rx) = pair(2);
        realm.handle(&mut bow, "PIBelle");
        realm.handle(&mut belle, "PA");
        received(&rx);
        (realm, bow, belle, rx)
    }

    #[test]
    fn getarea_reads_the_subarea_of_the_map() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "GETAREA"), vec![texts::admin_area(-1, -1, -1)]);
        let map = admin.place.unwrap().0;
        realm.presence.map_positions = crate::collectors::parse_map_positions(&format!("{map}:5:-3:12\n")).unwrap();
        assert_eq!(said(&mut realm, &mut admin, "GETAREA"), vec![texts::admin_area(12, -1, -1)]);
        // the area comes from the table of the sub-areas and the super-area from the positions of the map
        realm.presence.conquest.load_subareas("12:60:1:0:\n").unwrap();
        realm.quest_books.set_positions([(map, (5, -3, 7))].into_iter().collect());
        assert_eq!(said(&mut realm, &mut admin, "GETAREA"), vec![texts::admin_area(12, 60, 7)]);
    }

    #[test]
    fn itemtype_lists_the_equipment_of_the_types_between_the_levels_2_and_50() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        realm.items = crate::items::ItemTable::parse(
            "9102:10:5:1:100:1:1d6\n9101:10:1:1:40:1:1d6\n9302:9:5:1:40::\n9303:23:5:1:40:1:1d6\n9304:10:60:1:40:1:1d6\n",
        )
        .unwrap();
        assert_eq!(
            said(&mut realm, &mut admin, "ITEMTYPE 10,9,23,"),
            vec![texts::admin_item_types("10,9,23,", 1, "9102")]
        );
        assert_eq!(said(&mut realm, &mut admin, "ITEMTYPE"), vec![texts::admin_item_types("", 0, "")]);
    }

    #[test]
    fn linem_gives_the_level_of_each_grade() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "LINEM 999999"), vec!["|".to_owned()]);
        assert_eq!(said(&mut realm, &mut admin, "LINEM"), vec![texts::admin_value_invalid().to_owned()]);
    }

    #[test]
    fn groupe_joins_the_characters_of_the_same_address() {
        let (mut realm, mut bow, _belle, rx) = pair(-1);
        realm.presence.set_ip(1, "10.0.0.1");
        assert!(dot(&mut realm, &mut bow, ".groupe").iter().all(|m| *m == ServerMessage::Nothing), "no one shares it");
        realm.presence.set_ip(2, "10.0.0.2");
        dot(&mut realm, &mut bow, ".groupe");
        assert!(realm.presence.parties.group(1).is_none(), "another address stays out");
        realm.presence.set_ip(2, "10.0.0.1");
        let reply = dot(&mut realm, &mut bow, ".groupe");
        assert!(reply.iter().any(|m| matches!(m, ServerMessage::PartyCreated(_))), "{reply:?}");
        assert_eq!(realm.presence.parties.group(1).map(|g| g.leader), Some(CharacterId(1)));
        assert_eq!(realm.presence.parties.group(2).map(|g| g.members.len()), Some(2));
        assert!(received(&rx).iter().any(|m| matches!(m, ServerMessage::PartyCreated(_))));
    }

    #[test]
    fn event_subscribes_unsubscribes_and_tells_the_ones_inside() {
        let (mut realm, mut bow, mut belle, _rx) = pair(-1);
        assert_eq!(dot(&mut realm, &mut bow, ".event"), vec![ServerMessage::Nothing], "no event is open");
        realm.presence.events.open("x", 3);
        let joined = dot(&mut realm, &mut bow, ".event");
        assert!(notice_text(&joined).unwrap().contains("inscreveu"), "{joined:?}");
        assert!(notice_text(&joined[1..]).unwrap().contains("Faltam 2"));
        let second = dot(&mut realm, &mut belle, ".event");
        assert!(notice_text(&second).unwrap().contains("inscreveu"));
        assert!(notice_text(&second[1..]).unwrap().contains("Faltam 1"), "{second:?}");
        let left = dot(&mut realm, &mut bow, ".event");
        assert!(notice_text(&left).unwrap().contains("desistiu"));
        assert!(!realm.presence.events.contains(CharacterId(1)));
    }

    #[test]
    fn auction_needs_the_trade_open_and_keeps_a_price_in_the_limits() {
        let (mut realm, mut bow, _o, _rx) = pair(-1);
        assert_eq!(dot(&mut realm, &mut bow, ".auction 500"), vec![ServerMessage::Nothing], "no trade open");
        realm.presence.auctions.set_open(CharacterId(1), true);
        assert!(notice_text(&dot(&mut realm, &mut bow, ".auction show")).unwrap().contains("0 leilão"));
        assert!(notice_text(&dot(&mut realm, &mut bow, ".auction 5")).unwrap().contains("entre 10"));
        assert!(notice_text(&dot(&mut realm, &mut bow, ".auction 500")).unwrap().contains("500 kamas"));
        assert_eq!(realm.presence.auctions.pending_price(CharacterId(1)), Some(500));
    }

    #[test]
    fn auction_is_refused_inside_a_started_event_only() {
        let (mut realm, mut bow, _o, _rx) = pair(-1);
        realm.presence.auctions.set_open(CharacterId(1), true);
        realm.presence.events.open("x", 2);
        assert!(notice_text(&dot(&mut realm, &mut bow, ".auction 500")).unwrap().contains("500 kamas"));
        assert!(
            notice_text(&dot(&mut realm, &mut bow, ".event")).unwrap().contains("inscreveu"),
            "subscribed while the event gathers"
        );
        assert_eq!(realm.presence.events.phase(), Phase::Gathering);
        assert!(notice_text(&dot(&mut realm, &mut bow, ".auction show")).is_some(), "a gathering event does not block");
        realm.presence.events.open("x", 1);
        dot(&mut realm, &mut bow, ".event");
        assert_eq!(realm.presence.events.phase(), Phase::Started);
        assert_eq!(
            dot(&mut realm, &mut bow, ".auction show"),
            vec![ServerMessage::Nothing],
            "started event blocks show"
        );
        assert_eq!(
            dot(&mut realm, &mut bow, ".auction 300"),
            vec![ServerMessage::Nothing],
            "started event blocks price"
        );
        assert_eq!(realm.presence.auctions.pending_price(CharacterId(1)), Some(500), "the price kept before stays");
    }

    #[test]
    fn master_makes_the_leader_the_master_and_calls_the_others() {
        let (mut realm, mut bow, _belle, rx) = grouped();
        realm.places.lock().unwrap().insert(CharacterId(1), (77, 100));
        let reply = dot(&mut realm, &mut bow, ".master");
        assert!(notice_text(&reply).unwrap().contains("mestre do grupo"), "{reply:?}");
        assert_eq!(realm.presence.parties.master(1), Some(CharacterId(1)));
        assert!(received(&rx).iter().any(|m| matches!(m, ServerMessage::ServerNotice(t) if t.contains("segue"))));
        let orders = realm.presence.take_orders(2);
        assert_eq!(orders, vec![Order::Teleport { map: 77, cell: 100 }]);
        let off = dot(&mut realm, &mut bow, ".master");
        assert!(notice_text(&off).unwrap().contains("desativado"));
        assert_eq!(realm.presence.parties.master(1), None);
        assert!(received(&rx)
            .iter()
            .any(|m| matches!(m, ServerMessage::ServerNotice(t) if t.contains("não segue mais"))));
    }

    #[test]
    fn master_with_a_name_gives_the_lead_and_refuses_who_is_not_in_the_group() {
        let (mut realm, mut bow, _belle, rx) = grouped();
        let reply = dot(&mut realm, &mut bow, ".master Belle");
        assert!(reply.contains(&ServerMessage::PartyLeader(2)), "{reply:?}");
        assert_eq!(realm.presence.parties.master(1), Some(CharacterId(2)));
        assert_eq!(realm.presence.parties.group(1).map(|g| g.leader), Some(CharacterId(2)));
        assert!(received(&rx).contains(&ServerMessage::PartyLeader(2)));
    }

    #[test]
    fn the_followers_go_with_the_master_when_it_changes_map() {
        let (mut realm, mut bow, _belle, _rx) = grouped_admin();
        dot(&mut realm, &mut bow, ".master");
        realm.presence.take_orders(2);
        let map = bow.place.unwrap().0;
        let to = (0..400)
            .find(|c| bow.place.map(|p| p.1) != Some(*c) && bow.grid.as_ref().is_some_and(|g| g.walkable(*c, false)))
            .unwrap();
        said(&mut realm, &mut bow, &format!("TP {map} {to}"));
        assert_eq!(realm.presence.take_orders(2), vec![Order::Teleport { map, cell: to }]);
    }

    #[test]
    fn the_followers_join_the_fight_of_the_master_after_their_interval() {
        let (mut realm, mut bow, mut belle, _rx) = grouped();
        dot(&mut realm, &mut bow, ".master");
        dot(&mut realm, &mut belle, ".interval 3");
        realm.presence.take_orders(2);
        let map = bow.place.unwrap().0;
        realm.places.lock().unwrap().insert(CharacterId(2), (map, 100));
        realm.clock_ms = 10_000;
        bow.call_followers_to_fight(CharacterId(1), 1, map, &mut world_of(&mut realm));
        assert_eq!(realm.presence.take_orders(2), vec![Order::JoinFight { target: 1, due_ms: 13_000 }]);
        // before the wait is over the order stays; afterwards it is carried out (here the fight is gone: refused)
        realm.presence.give_order(2, Order::JoinFight { target: 1, due_ms: 13_000 });
        assert!(belle.orders_tick(&mut world_of(&mut realm)).messages.is_empty());
        assert!(realm.presence.has_orders(2));
        realm.clock_ms = 13_000;
        assert_eq!(belle.orders_tick(&mut world_of(&mut realm)).messages, vec![ServerMessage::ActionRefused]);
        assert!(!realm.presence.has_orders(2));
        // a follower on another map stays out
        realm.places.lock().unwrap().insert(CharacterId(2), (map + 1, 100));
        bow.call_followers_to_fight(CharacterId(1), 1, map, &mut world_of(&mut realm));
        assert!(realm.presence.take_orders(2).is_empty());
    }

    #[test]
    fn pass_toggles_for_a_follower_and_answers_without_a_master() {
        let (mut realm, mut bow, mut belle, _rx) = grouped();
        assert!(notice_text(&dot(&mut realm, &mut belle, ".pass")).unwrap().contains("não tem um mestre"));
        dot(&mut realm, &mut bow, ".master");
        assert!(notice_text(&dot(&mut realm, &mut belle, ".pass")).unwrap().contains("passa os turnos"));
        assert!(realm.presence.parties.option(CharacterId(2)).pass);
        assert!(notice_text(&dot(&mut realm, &mut belle, ".pass")).unwrap().contains("joga os seus turnos"));
        assert_eq!(dot(&mut realm, &mut bow, ".pass"), vec![ServerMessage::Nothing], "the master has no option");
    }

    #[test]
    fn interval_sets_the_wait_of_a_follower_within_the_limits() {
        let (mut realm, mut bow, mut belle, _rx) = grouped();
        assert!(notice_text(&dot(&mut realm, &mut belle, ".interval 4")).unwrap().contains("mestre"));
        dot(&mut realm, &mut bow, ".master");
        assert!(notice_text(&dot(&mut realm, &mut belle, ".interval 4")).unwrap().contains("4 segundo"));
        assert_eq!(realm.presence.parties.option(CharacterId(2)).seconds, 4);
        assert!(notice_text(&dot(&mut realm, &mut belle, ".interval 99")).unwrap().contains("29 segundo"));
        assert!(notice_text(&dot(&mut realm, &mut belle, ".interval x")).unwrap().contains("inválido"));
    }

    fn first_step(grid: &retro_game::grid::Grid, from: i32) -> i32 {
        neighbours(grid, from).into_iter().find(|(_, _, walkable)| *walkable).map(|(_, cell, _)| cell).unwrap()
    }

    #[test]
    fn freeze_refuses_the_walk_of_the_frozen_character() {
        let (mut realm, grid, from) = walking();
        let mut s = enter(&mut realm);
        let walk = ClientMessage::RequestMove(walk_to(&grid, from, first_step(&grid, from))).write();
        realm.presence.moderation.toggle(CharacterId(1), Mark::Frozen);
        assert_eq!(realm.handle(&mut s, &walk).messages, vec![ServerMessage::ActionRefused]);
        realm.presence.moderation.toggle(CharacterId(1), Mark::Frozen);
        assert!(matches!(realm.handle(&mut s, &walk).messages[..], [ServerMessage::Movement { .. }]));
    }

    #[test]
    fn walkfast_ends_the_walk_at_once() {
        let (mut realm, grid, from) = walking();
        let mut s = enter(&mut realm);
        let to = first_step(&grid, from);
        realm.presence.moderation.toggle(CharacterId(1), Mark::WalkFast);
        let reply = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, to)).write());
        assert_eq!(reply.messages.first(), Some(&ServerMessage::ActionRefused));
        assert_eq!(s.place, Some((realm.start.0, to)), "the character stands there without GKK");
    }

    #[test]
    fn noagro_and_blockfight_keep_a_group_from_starting_a_fight() {
        for mark in [true, false] {
            let (mut realm, grid, from, group) = group_realm();
            let mut s = enter(&mut realm);
            if mark {
                realm.presence.moderation.toggle(CharacterId(1), Mark::NoAggro);
            } else {
                realm.presence.moderation.set_block(Block::Fights, true);
            }
            let walk = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, group)).write());
            if let Some(ServerMessage::Movement { action, .. }) = walk.messages.first() {
                realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
            }
            assert!(s.fight.is_none(), "mark {mark}");
        }
    }

    #[test]
    fn blockmap_leaves_the_object_on_the_ground() {
        let (mut realm, grid, from) = walking();
        let item = realm.inventories.give("Bow", 9201, 5, "");
        let mut s = enter(&mut realm);
        let map = realm.start.0;
        realm.handle(&mut s, &format!("OD{item}|2"));
        let landing = realm.presence.ground.on(map)[0].0;
        realm.presence.moderation.set_block(Block::Maps, true);
        let walk = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, landing)).write());
        let [ServerMessage::Movement { action, .. }] = &walk.messages[..] else { panic!("{walk:?}") };
        realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
        assert!(realm.presence.ground.has(map, landing), "the object stays");
    }

    #[test]
    fn blocktrade_refuses_the_asking_of_a_trade() {
        let (mut realm, mut bow, _belle, _rx) = pair(-1);
        realm.presence.moderation.set_block(Block::Trades, true);
        assert_eq!(realm.handle(&mut bow, "ER1|2").messages, vec![ServerMessage::ExchangeRefused("E".into())]);
        realm.presence.moderation.set_block(Block::Trades, false);
        assert_ne!(realm.handle(&mut bow, "ER1|2").messages, vec![ServerMessage::ExchangeRefused("E".into())]);
    }

    #[test]
    fn blockfight_takes_the_asking_of_a_duel_in_silence() {
        let (mut realm, mut bow, _belle, _rx) = pair(-1);
        realm.presence.moderation.set_block(Block::Fights, true);
        assert!(realm.handle(&mut bow, "GA9002").messages.is_empty());
        realm.presence.moderation.set_block(Block::Fights, false);
        assert!(!realm.handle(&mut bow, "GA9002").messages.is_empty());
    }

    #[test]
    fn setmax_refuses_a_character_without_a_group_when_the_server_is_full() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "SETMAX 2").len(), 1);
        let mut third = Session::linked(SERVER, 3);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut third, &format!("AT{ticket}"));
        assert_eq!(realm.handle(&mut third, "AS3").messages, vec![ServerMessage::SelectionRefused]);
        assert_eq!(said(&mut realm, &mut admin, "SETMAX 3").len(), 1);
        assert_ne!(realm.handle(&mut third, "AS3").messages, vec![ServerMessage::SelectionRefused]);
    }
}
