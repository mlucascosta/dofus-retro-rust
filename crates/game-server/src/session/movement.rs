//! The map of a character: its content, walks and map changes.

use super::*;

/// Sends `theirs` to the other connection of a trade and returns `mine` as the reply of this one.
pub(super) fn route(mine: Vec<ServerMessage>, other: ConnId, theirs: Vec<ServerMessage>, world: &World) -> Reply {
    for message in theirs {
        world.presence.send_to(other, message);
    }
    Reply { messages: mine, close: false }
}

/// The energy a stay in a tavern gives (spec 41 §15, item 7), counted when the character enters a map: a character with
/// energy left but not full starts the stay when it enters a tavern map, and ends it on the next map it enters, with the
/// energy of the seconds it stayed and `Im092;<energy>` (the sheet follows). Nothing for a ghost or a dead character.
pub(super) fn tavern_visit(world: &mut World, id: CharacterId, map: u32) -> Vec<ServerMessage> {
    let Some(energy) = world.characters.get(id).map(|c| c.energy) else { return Vec::new() };
    if energy <= 0 || energy >= crate::energy::MAX_ENERGY {
        return Vec::new();
    }
    match world.characters.tavern_since(id) {
        None if crate::energy::is_tavern(map) => {
            world.characters.set_tavern(id, Some(world.clock_ms));
            Vec::new()
        }
        None => Vec::new(),
        Some(since) => {
            let gain = crate::energy::tavern_gain(energy, since, world.clock_ms);
            world.characters.set_energy(id, energy + gain);
            world.characters.set_tavern(id, None);
            let Some(c) = world.characters.get(id) else { return Vec::new() };
            vec![
                ServerMessage::Info { code: "092".to_owned(), params: Some(gain.to_string()) },
                ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))),
            ]
        }
    }
}

impl Session {
    /// `GI`: the character stands on its cell (as an actor), with the characters already on the map; the others on the
    /// map get its entry. Then the map content is complete.
    /// The place of a character as the table of places has it (spec 41 §22): a fight of another connection can have
    /// moved it to its save point. The grid follows the map.
    pub(super) fn follow_table(&mut self, id: CharacterId, world: &World) {
        let Some(place) = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied() else {
            return;
        };
        if self.place.map(|p| p.0) != Some(place.0) {
            self.grid = world.maps.grid(place.0);
        }
        self.place = Some(place);
    }

    pub(super) fn map_content(&mut self, world: &mut World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        self.follow_table(id, world);
        let Some((map, cell)) = self.place else {
            return Reply::default();
        };
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        let name = c.name.clone();
        let stats = ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items)));
        if let Some(reply) = self.rejoin(id, &name, stats, world) {
            return reply;
        }
        let tavern = tavern_visit(world, id, map);
        let Some(c) = world.characters.get(id) else {
            return Reply::default();
        };
        let mut actor = Actor::character(
            c.id.0,
            &c.name,
            c.breed.0,
            c.gender,
            CellId(cell as u16),
            self.direction,
            world.presence.morph_of(c.id.0).map_or_else(|| figure(c), SpriteId),
            c.colors,
            &worn_looks(&c.name, world.inventories),
        );
        if let Some(look) = super::mount::rider_look(world, &name) {
            actor.set_mount(&look);
        }
        let sheet_message = ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items)));
        world.presence.dress(&mut actor, id);
        let others = match self.link {
            Some(conn) => world.presence.enter(conn, map, id, actor.clone()),
            None => Vec::new(),
        };
        self.escort_sync(id, map, cell, world);
        let mut changes = vec![ActorChange::Enter(actor)];
        changes.extend(others.into_iter().map(ActorChange::Enter));
        changes.extend(world.npcs_on(map).into_iter().map(ActorChange::Enter));
        changes.extend(world.presence.escort_actors(map).into_iter().map(ActorChange::Enter));
        changes.extend(visible_groups(world, map).into_iter().map(|g| ActorChange::Enter(g.actor)));
        changes.extend(super::collector::collector_actors(world, map));
        changes.extend(world.presence.conquest.prism_on(map).and_then(|p| p.actor()).map(ActorChange::Enter));
        changes.extend(super::merchant::merchant_actors(world, map));
        changes.extend(Self::pen_actors(world, map));
        let mut messages = vec![ServerMessage::MapActors(changes), sheet_message];
        messages.extend(tavern);
        messages.extend(Self::paddock_notice(world, map));
        messages.extend(super::object::ground_entry(world, map));
        messages.extend(self.house_notices(map, world));
        messages.push(ServerMessage::MapComplete);
        let objects = gather::map_states(world.gathering, world.maps, map);
        if !objects.is_empty() {
            messages.insert(messages.len() - 1, ServerMessage::MapObjects(objects));
        }
        let doors = world.gathering.doors.entry_messages(world.maps, map, world.clock_ms);
        let end = messages.len() - 1;
        messages.splice(end..end, doors);
        Reply { messages, close: false }
    }

    /// What the game sends between the sheet (`ASK`) and the last packet of the entry, in its order (spec 41 §15b): the
    /// item sets worn, the jobs (spec 45 §15), the guild (`gS`), the state of a ghost or a dead one, the pods and the
    /// spells. The chat channels (`cC+`) come after the jobs. The side (`ZS`) comes first, for an aligned character only (a neutral one
    /// is the client's default). Not sent yet: shortcuts, emotes, friends and the welcome notices (no data).
    pub(super) fn entry_packets(&self, chosen: CharacterId, world: &World) -> Vec<ServerMessage> {
        let Some(c) = world.characters.get(chosen) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if c.standing.is_aligned() {
            out.push(ServerMessage::AlignmentSide(i32::from(c.standing.side)));
        }
        out.extend(set_windows(&c.name, world.inventories, world.items));
        out.extend(world.gathering.jobs.login_packets(world.gather, c.id.0));
        let channels = world.presence.chat.entry_list(c.id, c.group >= 0);
        out.push(ServerMessage::ChatChannels { on: true, channels });
        out.extend(self.guild_welcome(world));
        out.extend(state_messages(c));
        out.push(pods_of(c, world.items, world.inventories));
        out.extend(self.shortcut_messages(chosen, world));
        out.push(learned(world, c));
        out
    }

    /// The character of this session comes back into the fight it was in (spec 41 §8): the map is ready, the fight is sent
    /// to it alone (the sheet after the join, as the game does), and it fights through this connection, not on its map.
    /// None when the character is in no fight in progress; the map is then sent as usual.
    pub(super) fn rejoin(
        &mut self,
        id: CharacterId,
        name: &str,
        stats: ServerMessage,
        world: &mut World,
    ) -> Option<Reply> {
        let fight_id = world.fights.find_by_hero(id.0)?;
        let fight = world.fights.get_mut(fight_id)?;
        if fight.outcome().is_some() {
            return None;
        }
        let mut packets = fight.rejoin(id.0, world.clock_ms);
        let in_placement = !fight.started;
        let states = fight.placement_states(id.0);
        let others: Vec<i64> = fight.heroes.iter().copied().filter(|&h| h != id.0).collect();
        for hero in others {
            let info = ServerMessage::Info { code: "1184".to_owned(), params: Some(name.to_owned()) };
            world.presence.send_to_character(hero, info);
            if in_placement {
                for state in &states {
                    world.presence.send_to_character(hero, state.clone());
                }
            }
        }
        if let Some(conn) = self.link {
            world.presence.leave(conn);
            world.presence.join_fight(conn, id.0);
        }
        self.fight = Some(fight_id);
        // the join is the first packet of the fight, and the sheet follows it, as in the game
        let after_team =
            packets.iter().position(|m| matches!(m, ServerMessage::FightTeamMember { .. })).map_or(1, |i| i + 1);
        packets.insert(after_team, stats);
        let mut messages = vec![ServerMessage::MapComplete];
        messages.extend(packets);
        Some(Reply { messages, close: false })
    }

    /// `GA001<path>`: the path is checked against the grid of the map (`check`: straight segments, walkable cells). A
    /// valid path, or the part of it that can be walked, is answered to this connection and shown to the others on
    /// its map with the same action; its end is kept until `GKK`. Anything else is refused with `GA;0`. An exit does not
    /// stop a walk: the change of map comes on `GKK`.
    pub(super) fn walk(&mut self, path: &MovePath, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ActionRefused], close: false };
        if self.trading(world) || self.craft.is_some() {
            return refused;
        }
        if self.fight.is_none() && self.selected.is_some_and(|id| world.presence.marriages.is_blocked(id.0)) {
            return refused; // held before the priest (spec 41 §35)
        }
        // `FREEZE`: the character does not walk (spec 51 §11)
        if self.fight.is_none() && self.selected.is_some_and(|id| world.presence.moderation.has(id, Mark::Frozen)) {
            return refused;
        }
        if self.turn_expired(world) {
            return self.pass_turn(world);
        }
        let hero = self.hero();
        let messages = match (self.fight.and_then(|id| world.fights.get_mut(id)), self.grid.as_ref()) {
            (Some(fight), Some(grid)) => Some(fight.walk_watched(hero, grid, path)),
            _ => None,
        };
        if let Some(messages) = messages {
            return self.after_fight(messages, world);
        }
        if self.fight.is_some() {
            return refused;
        }
        let (Some(id), Some((map, from)), Some(grid), None) =
            (self.selected, self.place, self.grid.as_ref(), self.pending)
        else {
            return refused;
        };
        // a sliding door that stands open lets the walk through (spec 50 §7)
        let opened = world.gathering.doors.walkable(map, world.clock_ms, grid);
        // a group that reaches a cell on the way stops the walk there (spec 41 §27)
        // `NOAGRO`: no group stops the walk of a character that cannot be aggressed
        let stops = if world.presence.moderation.has(id, Mark::NoAggro) {
            HashSet::new()
        } else {
            aggression_cells(world, map, grid)
        };
        let (walked, end) = match check(opened.as_ref().unwrap_or(grid), from, path, &stops) {
            PathCheck::Accepted { path: walked, .. } => {
                let end = walked.destination().map_or(from, |c| i32::from(c.0));
                (walked, end)
            }
            PathCheck::Stopped { steps, cell, path: walked } if steps > 0 => (walked, cell),
            _ => return refused,
        };
        let direction = walked.0.last().map_or(self.direction, |s| s.direction.number());
        let action = self.next_action;
        self.next_action += 1;
        self.pending = Some((action, end, direction));
        // the notice starts on the cell the character leaves, with direction 0 as the game writes it
        let notice = MovePath::read(&format!("a{}{walked}", encode_cell(CellId(from as u16)))).unwrap_or_default();
        let movement = ServerMessage::Movement { action, actor: id.0, path: notice };
        if let Some(conn) = self.link {
            world.presence.send_to_others(conn, movement.clone());
        }
        // `WALKFAST`: the walk ends at once, without the animation of the walker (`GA;0`)
        if world.presence.moderation.has(id, Mark::WalkFast) {
            let mut reply = self.finish(action, world);
            reply.messages.insert(0, ServerMessage::ActionRefused);
            return reply;
        }
        Reply { messages: vec![movement], close: false }
    }

    /// `GKK<action>`: the client has played its walk. Only the walk that is pending moves the character.
    pub(super) fn finish(&mut self, action: u32, world: &mut World) -> Reply {
        let Some((pending, end, direction)) = self.pending else {
            return Reply::default();
        };
        if pending != action {
            return Reply::default();
        }
        self.pending = None;
        self.direction = direction;
        if let (Some(id), Some((map, _))) = (self.selected, self.place) {
            if let Some(exit) = world.maps.exit(map, end) {
                return self.change_map(id, exit, world);
            }
            self.place = Some((map, end));
            world.places.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (map, end));
            crate::persist::save(world);
            if let Some(conn) = self.link {
                world.presence.set_place(conn, CellId(end as u16), direction);
            }
            world.gathering.doors.stepped(world.presence, world.maps, map, end, world.clock_ms);
            let mut picked = self.pick_up(id, map, end, world);
            picked.extend(self.escort_walk(id, map, end, world));
            if let Some(mut reply) = self.cell_step(id, map, end, world) {
                reply.messages.splice(0..0, picked);
                return reply;
            }
            let mut reply = self.meet_group(id, map, end, world);
            reply.messages.splice(0..0, picked);
            reply.messages.extend(self.read_sign(map, end, world));
            return reply;
        }
        Reply::default()
    }

    /// The walk ended on an exit: the character leaves its map (the others there are told `GM|-`) and the answer is the
    /// map it leads to (`GDM`). Arriving on a map a current objective asks to discover marks it (`Im055` after the
    /// `GDM`, spec 41 §26). The client then asks for the content (`GI`), which enters it on the arrival cell. The
    /// arrival cell is the place kept in memory and in the characters file, so a new connection starts there too.
    pub(super) fn change_map(&mut self, id: CharacterId, exit: Exit, world: &mut World) -> Reply {
        let Some(entry) = world.maps.get(exit.map) else {
            return Reply::default();
        };
        if let Some(conn) = self.link {
            world.presence.leave(conn);
        }
        let from = self.place.map(|(map, _)| map);
        self.place = Some((exit.map, exit.cell));
        self.direction = ENTRY_DIRECTION;
        self.grid = world.maps.grid(exit.map);
        world.places.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (exit.map, exit.cell));
        crate::persist::save(world);
        self.call_followers(id, exit.map, exit.cell, world);
        let map = exit.map;
        let mut messages = vec![ServerMessage::MapData {
            map: MapId(map),
            data: MapDate(entry.date.clone()),
            key: MapKey(entry.key.clone()),
        }];
        // an `auto` quest whose first step this arrival would mark starts first, then the arrival counts (spec 46 §28)
        let started = super::quests::begin_listed(world, id, &world.quest_books.arrival_starts(map, from));
        messages.extend(super::quests::start_notices(&started));
        // arriving on the map a current objective asks for marks it (spec 41 §26)
        let mut gains = world.quest_books.arrive(id, map, from);
        world.quest_books.withhold_wide_start(id, &started, &mut gains);
        // the reference moves a step on as soon as its last objective is done, an arrival included
        let moved: Vec<u32> = gains.iter().filter(|g| g.reward.is_some() && !g.finished).map(|g| g.quest).collect();
        messages.extend(super::quests::quest_notices(world, id, gains));
        for quest in moved {
            world.quest_books.advance(id, quest);
        }
        Reply { messages, close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::session::test_support::*;

    use retro_protocol::path::{Direction, Step};

    #[test]
    fn game_is_created_with_the_map_then_the_character_is_an_actor() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1:1002:44\n");
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        assert_eq!(realm.handle(&mut s, "GC1"), Reply::default(), "no character chosen yet");
        realm.handle(&mut s, "AS1");
        let created = realm.handle(&mut s, "GC1").messages;
        assert_eq!(
            created,
            vec![
                ServerMessage::GameCreated { state: 1, name: "Bow".into() },
                ServerMessage::MapData {
                    map: MapId(1001),
                    data: MapDate("synthetic".into()),
                    key: MapKey("ab".into())
                },
            ]
        );
        let entered = realm.handle(&mut s, "GI").messages;
        let [ServerMessage::MapActors(changes), ServerMessage::Stats(sheet), ServerMessage::MapComplete] = &entered[..]
        else {
            panic!("expected the actor, the sheet and GDK, got {entered:?}");
        };
        let [ActorChange::Enter(actor)] = &changes[..] else { panic!("one actor, got {changes:?}") };
        assert_eq!((actor.id(), actor.cell()), (Some(1), Some(CellId(200))));
        // the figure is the class times ten plus the gender (Bow: class 2, male); the sheet has the start values
        assert_eq!(actor.sprite().map(|s| s.sprite), Some(SpriteId(20)));
        // Bow is level 5: 50 life plus 5 per level above 1
        // its initiative is the game's formula: (70 - 55) / 4 = 3 with no characteristic
        assert_eq!(sheet, &Stats::minimal((70, 70), START_AP, START_MP, 0).with_initiative_and_prospecting(3, 100));
        // messages after entering get no answer and do not close the connection
        assert_eq!(realm.handle(&mut s, "GA001;1;1;x"), Reply::default());
    }

    #[test]
    fn the_npcs_of_the_map_come_after_the_character_as_actors() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        // invented NPC lines: one on the map the character enters, one on the other map
        realm.npcs =
            Npcs::parse("1001:250:2:7001:7101:100:1:-1:-1:-1:,,,,:-1\n1002:10:0:7002:7102:100:0:-1:-1:-1:,,,,:-1\n")
                .unwrap();
        let mut s = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut s, &format!("AT{ticket}"));
        realm.handle(&mut s, "AS1");
        realm.handle(&mut s, "GC1");
        let entered = realm.handle(&mut s, "GI").messages;
        let [ServerMessage::MapActors(changes), ServerMessage::Stats(_), ServerMessage::MapComplete] = &entered[..]
        else {
            panic!("expected the actors, the sheet and GDK, got {entered:?}");
        };
        let [ActorChange::Enter(me), ActorChange::Enter(npc)] = &changes[..] else {
            panic!("the character then the NPC of the map, got {changes:?}")
        };
        assert_eq!(me.id(), Some(1));
        assert_eq!(
            (npc.id(), npc.cell(), npc.kind()),
            (Some(-1), Some(CellId(250)), Some(retro_protocol::map::ActorKind::Npc))
        );
    }

    #[test]
    fn walk_end_is_written_to_the_store_and_a_new_server_starts_there() {
        let text = "# personagens\nconta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:4:1:1:-1:-1:-1\n";
        let (characters, store) = crate::persist::testing::stored(text);
        let (mut realm, grid, from) = walking();
        let map = realm.start.0;
        realm.characters = characters;
        let (_, target, _) = neighbours(&grid, from).into_iter().find(|n| n.2).unwrap();
        let mut s = enter(&mut realm);
        let walk = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, target)).write());
        let [ServerMessage::Movement { action, .. }] = &walk.messages[..] else { panic!("{walk:?}") };
        realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
        // a new server reads the store, and its character enters on the saved cell
        let reopened = crate::persist::testing::reload(&store).characters;
        assert_eq!(reopened.get(CharacterId(1)).unwrap().place, Some((map, target)));
        assert_eq!(reopened.get(CharacterId(2)).unwrap().place, None, "the other character is as it was");
        let mut newer = Realm::new(text);
        newer.characters = reopened;
        newer.maps = realm.maps.clone();
        let s2 = enter(&mut newer);
        assert_eq!(s2.place, Some((map, target)));
    }

    /// A character steps on the trigger of a sliding door: the map is told the door is opening; the door cell is a wall until
    /// it stands open, is walkable while it does, and is a wall again when it closes (spec 50 §7).
    #[test]
    fn a_sliding_door_opens_when_a_trigger_is_stepped_on_and_closes_after_its_time() {
        let (mut realm, grid, from) = walking();
        let map = realm.start.0;
        let (_, trigger, _) = *neighbours(&grid, from).iter().find(|n| n.2).unwrap();
        let door = neighbours(&grid, trigger).into_iter().find(|n| n.2 && n.1 != from).unwrap().1;
        let mut blocked = grid.clone();
        blocked.cells[door as usize].movement = 0;
        realm.maps.set_grid(map, blocked);
        realm.gathering.doors =
            crate::doors::Doors::parse(&format!("{map}|{door}|{trigger}|1|30000|3333|3700\n")).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(5, tx);
        let mut s = log_in(&mut realm, 5);
        realm.handle(&mut s, "GI");
        let heard = |rx: &std::sync::mpsc::Receiver<ServerMessage>| frames(&rx.try_iter().collect::<Vec<_>>());
        let _ = heard(&rx);

        realm.clock_ms = 1_000;
        let to_trigger = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, trigger)).write());
        let [ServerMessage::Movement { action, .. }] = &to_trigger.messages[..] else { panic!("{to_trigger:?}") };
        realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
        assert_eq!(heard(&rx), vec![2], "the door starts to open: frame 2");
        let through = |realm: &mut Realm, s: &mut Session| {
            realm.handle(s, &ClientMessage::RequestMove(walk_to(&grid, trigger, door)).write()).messages
        };
        assert_eq!(through(&mut realm, &mut s), vec![ServerMessage::ActionRefused], "a door that is opening is a wall");

        tick(&mut realm, 1_000 + 3_333);
        assert_eq!(heard(&rx), vec![3], "open: frame 3");
        assert_eq!(
            realm.gathering.doors.entry_messages(&realm.maps, map, 4_400).len(),
            1,
            "who enters now sees it open"
        );
        let walk = through(&mut realm, &mut s);
        let [ServerMessage::Movement { action, .. }] = &walk[..] else { panic!("an open door is walkable: {walk:?}") };
        realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
        assert_eq!(realm.place_of(1).map(|p| p.1), Some(door));

        tick(&mut realm, 1_000 + 34_700);
        assert_eq!(heard(&rx), vec![4, 1], "the door closes (frame 4) and is closed again (frame 1)");
        assert!(realm.gathering.doors.entry_messages(&realm.maps, map, 40_000).is_empty());
    }

    #[test]
    fn walk_into_a_wall_or_off_the_line_is_refused() {
        let (mut realm, grid, from) = walking();
        let around = neighbours(&grid, from);
        let (wall_d, wall, _) = *around.iter().find(|n| !n.2).unwrap();
        let mut s = enter(&mut realm);
        let into_wall = MovePath(vec![Step { direction: Direction::new(wall_d).unwrap(), cell: CellId(wall as u16) }]);
        let reply = realm.handle(&mut s, &ClientMessage::RequestMove(into_wall).write());
        assert_eq!(reply.messages, vec![ServerMessage::ActionRefused]);
        // a cell next to the start declared with another direction: the segment never reaches it
        let (ok_d, ok_cell, _) = *around.iter().find(|n| n.2 && n.0 != 0).unwrap();
        let other_d = around.iter().map(|n| n.0).find(|d| *d != ok_d).unwrap();
        let off_line =
            MovePath(vec![Step { direction: Direction::new(other_d).unwrap(), cell: CellId(ok_cell as u16) }]);
        let reply = realm.handle(&mut s, &ClientMessage::RequestMove(off_line).write());
        assert_eq!(reply.messages, vec![ServerMessage::ActionRefused]);
        assert_eq!(realm.place_of(1), None, "a refused walk moves nothing");
    }

    #[test]
    fn a_second_walk_waits_for_the_first_and_an_unknown_action_moves_nothing() {
        let (mut realm, grid, from) = walking();
        let around = neighbours(&grid, from);
        let (_, first, _) = *around.iter().find(|n| n.2).unwrap();
        let mut s = enter(&mut realm);
        let walk = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, first)).write());
        let [ServerMessage::Movement { action, .. }] = &walk.messages[..] else { panic!("{walk:?}") };
        let again = realm.handle(&mut s, &ClientMessage::RequestMove(walk_to(&grid, from, first)).write());
        assert_eq!(again.messages, vec![ServerMessage::ActionRefused]);
        realm.handle(&mut s, &ClientMessage::ActionFinished(action + 5).write());
        assert_eq!(realm.place_of(1), None, "another action does not end this walk");
        realm.handle(&mut s, &ClientMessage::ActionFinished(*action).write());
        assert_eq!(realm.place_of(1).map(|p| p.1), Some(first));
    }
}
