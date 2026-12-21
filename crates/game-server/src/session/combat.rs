//! Fights seen from the connection: meeting a group, placement, turns, joining and the end of a fight.

use super::*;

/// The groups of `map` that are on it now: each one in the generation the presence has for it, left out while it is in a
/// fight or gone.
pub(super) fn visible_groups(world: &World, map: u32) -> Vec<Group> {
    visible_groups_of(world.monsters, world.maps, world.npcs, world.presence, map)
}

/// Group `k` of `map` as it is now: in the generation the presence has for it, on the cell it came back on when one
/// was drawn (spec 41 §25).
pub(super) fn group_now(
    monsters: &Monsters,
    maps: &MapIndex,
    npcs: &Npcs,
    presence: &Presence,
    map: u32,
    k: usize,
) -> Option<Group> {
    let id = group_id(k);
    let base = monsters.count(map);
    let group = if k >= base {
        presence.edits.spawned(map).get(k - base)?.clone()
    } else {
        monsters.group(map, k, presence.group_generation(map, id), maps, npcs)?
    };
    Some(match presence.group_cell(map, id) {
        Some(cell) => group.moved_to(cell),
        None => group,
    })
}

fn visible_groups_of(monsters: &Monsters, maps: &MapIndex, npcs: &Npcs, presence: &Presence, map: u32) -> Vec<Group> {
    (0..monsters.count(map) + presence.edits.spawned(map).len())
        .filter(|k| !presence.group_hidden(map, group_id(*k)))
        .filter_map(|k| group_now(monsters, maps, npcs, presence, map, k))
        .collect()
}

/// The clock of the fights, at `now_ms` (spec 41 §7 and §11): the turn of a fighter whose player is away counts one off when
/// it starts; when the count is at zero the fighter leaves the fight, and when its time is up its turn passes by itself.
/// The messages go to the characters of each fight, and a fight that ends this way gets its end (spec 41 §13).
pub fn away_ticks(now_ms: u64, world: &mut World) {
    for id in world.fights.ids() {
        let Some(fight) = world.fights.get_mut(id) else {
            continue;
        };
        let tick = fight.away_clock(now_ms);
        let mut messages = tick.messages;
        if tick.gone || tick.due {
            if let Some(grid) = world.maps.grid(fight.map) {
                if tick.gone {
                    messages.extend(fight.leave_away(&grid, &world.spells.table));
                } else {
                    messages.extend(fight.pass_away(&grid, &world.spells.table));
                }
            }
        }
        for hero in fight.audience() {
            for message in &messages {
                world.presence.send_to_character(hero, message.clone());
            }
        }
        end_without_action(world, id);
    }
}

/// The clock of the fights for the characters who are connected, at `now_ms` (spec 41 §18 and §19): it marks the turn of
/// the fighter who plays, starts a fight whose placement time is up, and passes a turn whose time is up. The messages go
/// to the characters of the fight; a fight that ends this way gets its end (spec 41 §13). Runs after `away_ticks`.
pub fn connected_ticks(now_ms: u64, world: &mut World) {
    for id in world.fights.ids() {
        if world.fights.get(id).is_some_and(|f| f.placement_over(now_ms) && f.defenders_pending()) {
            world.clock_ms = now_ms;
            super::collector::collector_bring_defenders(world, id);
            super::fight_watch::refresh_known_spells(world, id);
        }
        let Some(fight) = world.fights.get_mut(id) else {
            continue;
        };
        // the placement time is up: a fight starts; a fight against a collector first calls its defenders (above) and
        // starts when their window is over (spec 53 §5.5)
        let start_fight =
            if fight.collector.is_some() { fight.defenders_window_over(now_ms) } else { fight.placement_over(now_ms) };
        let messages = if start_fight {
            let mut started = fight.start_on_time();
            if let Some(grid) = world.maps.grid(fight.map) {
                started.extend(fight.play_opening(&grid, &world.spells.table));
            }
            started
        } else if fight.turn_over(now_ms) {
            match world.maps.grid(fight.map) {
                Some(grid) => fight.pass_on_time(&grid, &world.spells.table),
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        // the turn that is now in play (a new one after a pass, or the first one) starts at `now_ms`
        fight.mark_clock(now_ms);
        for hero in fight.audience() {
            for message in &messages {
                world.presence.send_to_character(hero, message.clone());
            }
        }
        end_without_action(world, id);
    }
}

/// A lost fight takes one resistance (effect 812) off the weapon worn by `hero`. At zero the weapon leaves (`OR`) and
/// the client hears `Im160`. A weapon with no resistance text, and an object that is not a weapon, stay (spec 41 §15).
fn weapon_loses_fight(world: &mut World, hero: CharacterId) -> Vec<ServerMessage> {
    let Some(owner) = world.characters.get(hero).map(|c| c.name.clone()) else {
        return Vec::new();
    };
    let Some(&id) = world.inventories.worn_at(&owner, slot::WEAPON).first() else {
        return Vec::new();
    };
    let Some(item) = world.inventories.of(&owner).into_iter().find(|object| object.id == id) else {
        return Vec::new();
    };
    let kind = world.items.get(item.model).map(|model| model.kind);
    if !matches!(kind, Some(kind) if (1..=8).contains(&kind)) {
        return Vec::new();
    }
    match crate::item_roll::wear_resistance(&item.effects) {
        crate::item_roll::ResistanceWear::Untouched => Vec::new(),
        crate::item_roll::ResistanceWear::Lowered(text) => world
            .inventories
            .set_effects(&owner, id, &text)
            .map(|now| ServerMessage::ItemsChanged(vec![now]))
            .into_iter()
            .collect(),
        crate::item_roll::ResistanceWear::Broken => {
            world.inventories.take(&owner, id, item.quantity);
            let mut out =
                vec![ServerMessage::ItemRemoved(id), ServerMessage::Info { code: "160".to_owned(), params: None }];
            if let Some(c) = world.characters.get(hero) {
                out.push(pods_of(c, world.items, world.inventories));
            }
            out
        }
    }
}

/// The end of `fight`, already out of the registry (spec 41 §4n to §4r, §13): every character of it gets its share of the
/// win (experience, kamas, its drops), its level-ups and its entry of `GE` (the same message for all, its header names the
/// one it is for), and the map it goes back to. A won fight takes its group off the map until it respawns; a lost one
/// puts the same group back. Returns the packets of each character, the characters of the fight in order. Sending them
/// (and leaving the fight) is up to the caller.
pub(super) fn conclude(world: &mut World, fight: Fight) -> Vec<(i64, Vec<ServerMessage>)> {
    let level_of = |world: &World, hero: i64| world.characters.get(CharacterId(hero)).map_or(1, |c| c.level);
    let winners: Vec<(i64, u32)> = fight.heroes.iter().map(|&h| (h, level_of(world, h))).collect();
    let mut gains = fight.gains(&winners);
    // what a fight won against a collector takes from it (spec 53 §5.4)
    let spoils = super::collector::collector_spoils(world, &fight);
    if let Some(spoils) = &spoils {
        for (gain, &(hero, _)) in gains.iter_mut().zip(&winners) {
            gain.kamas = if fight.team_of_hero(hero) == 0 { spoils.kamas } else { 0 };
        }
    }
    let mut endings = Vec::new();
    let mut after: Vec<(i64, Option<ServerMessage>, Vec<ServerMessage>)> = Vec::new();
    let lost = fight.outcome() == Some(1);
    // a fight between characters has a winning side and a losing one; a fight against monsters or a collector, only the
    // characters' side (spec 41 §29)
    let pvp = fight.pvp;
    // defenders on the collector's side make two sides of it too (spec 53 §5.5)
    let two_sides = pvp.is_some() || !fight.team_heroes(1).is_empty();
    let hero_lost = |hero: i64| if two_sides { fight.hero_lost(hero) } else { lost };
    let mut honors = super::pvp::settle_honor(world, &fight);
    let mut pvp_endings: Vec<fight::PvpEnding> = Vec::new();
    // the losers with energy left go back to their save point (spec 41 §22)
    let mut returns: HashMap<i64, (u32, i32)> = HashMap::new();
    // the characters the loss kills by energy (spec 41 §23)
    let mut deaths: Vec<i64> = Vec::new();
    for (&hero, mut gain) in fight.heroes.iter().zip(gains) {
        let me = CharacterId(hero);
        // a lost fight takes energy from each character of it, and so does the character who left it dead (spec 41 §15);
        // a loser who keeps some energy is left with one point of life
        let mut loss_message = None;
        let mut life_left = None;
        let mut pet_messages = Vec::new();
        // nothing but the weapon is lost in a duel (spec 41 §29)
        let penalised = pvp != Some(crate::pvp::PvpKind::Challenge) && (hero_lost(hero) || fight.has_left(hero));
        if penalised || (pvp.is_some() && hero_lost(hero)) {
            if penalised {
                // the pet worn by a loser loses one life point (spec 52 §1.8)
                pet_messages = super::pet::pet_loses_fight(world, me, super::pet::now(world));
            }
            // a lost fight spends one resistance of the worn weapon (spec 41 §15)
            if hero_lost(hero) {
                pet_messages.extend(weapon_loses_fight(world, me));
            }
        }
        if penalised {
            let loss = energy::loss(level_of(world, hero));
            let before = world.characters.get(me).map_or(energy::MAX_ENERGY, |c| c.energy);
            let left = energy::after_loss(before, loss);
            world.characters.set_energy(me, left);
            loss_message = Some(ServerMessage::Info { code: "034".to_owned(), params: Some(loss.to_string()) });
            if left > 0 {
                life_left = Some(1);
            }
            if left == energy::DEAD {
                deaths.push(hero);
                // a character that dies gets off its mount (spec 52 §2.5)
                if let Some(owner) = world.characters.get(me).map(|c| c.name.clone()) {
                    pet_messages.extend(super::mount::dismount(world, &owner));
                }
            }
            if hero_lost(hero) && left > 0 {
                let start = world.start_of(me);
                if let Some(place) = world.characters.save_point_or(me, start).filter(|p| world.maps.get(p.0).is_some())
                {
                    returns.insert(hero, place);
                }
            }
        }
        // the items of the fight go to the bag of its character, and its entry lists them (`model~quantity`)
        let mut won = Vec::new();
        let mut announced = Vec::new();
        if let Some(owner) = world.characters.get(me).map(|c| c.name.clone()) {
            let from_collector = spoils.iter().flat_map(|s| s.items.iter()).find(|(h, _)| *h == hero);
            // the quest condition of a drop of action 4 is `QE==`: it holds unless the quest is in progress (spec 41 §26)
            let (open, _) = world.quest_books.states(me);
            // the other conditions of the drops ask about the bag and about who holds the subarea of the map
            let bag: std::collections::BTreeSet<u32> = world.inventories.of(&owner).iter().map(|i| i.model).collect();
            let owns = |model: u32| bag.contains(&model);
            let env = crate::fight::DropEnv {
                owns: Some(&owns),
                side: world.presence.map_subareas.get(&fight.map).map(|s| world.presence.conquest.side_of(*s)),
            };
            for (model, quantity) in fight
                .items_for_hunter_rate(
                    hero,
                    |quest| !open.contains(&quest),
                    world.gathering.jobs.level(me.0, crate::fight::HUNTER_JOB),
                    &env,
                    world.drop_rate,
                )
                .into_iter()
                .chain(from_collector.into_iter().flat_map(|(_, i)| i.clone()))
            {
                if world.items.get(model).is_none() {
                    continue;
                }
                let existing: Vec<u32> = world.inventories.of(&owner).iter().map(|i| i.id).collect();
                // a certificate of a mount carries a mount of its own, at its best (spec 52 §5.2)
                if super::stable::certificate_color(model).is_some() {
                    for _ in 0..quantity {
                        if let Some(object) = super::stable::win_certificate(world, &owner, model) {
                            if let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == object) {
                                announced.push(ServerMessage::ItemsAdded(vec![item]));
                            }
                        }
                    }
                    won.push((model, quantity));
                    continue;
                }
                let object = world.inventories.create(world.items, &owner, model, quantity, false, world.clock_ms);
                // a stack that grows is told by its new quantity (`OQ`), a new object by itself (`OAKO`)
                if let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == object) {
                    announced.push(if existing.contains(&object) {
                        ServerMessage::ItemQuantity { id: object, quantity: item.quantity }
                    } else {
                        ServerMessage::ItemsAdded(vec![item])
                    });
                }
                won.push((model, quantity));
            }
        }
        // the winners of a collector give their guild a share of what it held (spec 53 §5.4)
        if let Some(spoils) = spoils.as_ref().filter(|_| !fight.has_left(hero) && fight.team_of_hero(hero) == 0) {
            gain.guild_xp = super::guild::guild_gain(world, me, spoils.guild_xp);
        }
        // a character in a guild gives it a part of the experience (spec 53 §2.1), before the mount takes its part
        if !(if pvp.is_some() { lost } else { hero_lost(hero) }) && !fight.has_left(hero) && gain.xp > 0 {
            let (given, left) = super::guild::guild_after_fight(world, me, gain.xp);
            gain.guild_xp = given;
            gain.xp = left;
        }
        // a character that won on its mount gives a part of the experience to it (spec 52 §2.6)
        if !(if pvp.is_some() { lost } else { hero_lost(hero) }) && !fight.has_left(hero) && gain.xp > 0 {
            if let Some((owner, level)) = world.characters.get(me).map(|c| (c.name.clone(), c.level)) {
                let (left, messages) = super::mount::mount_after_fight(world, &owner, level, gain.xp);
                gain.xp = left;
                pet_messages.extend(messages);
            }
        }
        // a duel leaves the life of its characters as it was before it
        let life = life_left.unwrap_or_else(|| match pvp {
            Some(crate::pvp::PvpKind::Challenge) => world
                .characters
                .get(me)
                .and_then(|c| c.life)
                .unwrap_or_else(|| fight.fighters.iter().find(|f| f.id == hero).map_or(1, |f| f.max_life)),
            _ => fight.hero_life(hero).max(1),
        });
        let progress = world.characters.progress(me, life, gain.xp, gain.kamas, world.levels);
        world.characters.start_regen(me, world.clock_ms);
        // the entry shows the experience bar after the gain, at the level the character has now
        let who = world.characters.get(me).map_or_else(
            || Who { name: String::new(), figure: 0, level: 1, xp_min: 0, xp: 0, xp_max: 0 },
            |c| {
                let xp = c.xp.unwrap_or_else(|| world.levels.floor_xp(c.level));
                Who {
                    name: c.name.clone(),
                    figure: figure(c).0,
                    level: c.level,
                    xp_min: world.levels.floor_xp(c.level),
                    xp,
                    xp_max: world.levels.floor_xp(c.level + 1).max(xp),
                }
            },
        );
        let mut own = pet_messages;
        if fight.outcome() == Some(0) && (fight.group.is_some() || fight.scripted) && !fight.has_left(hero) {
            // a pet that eats souls eats those of the monsters of the group (spec 52 §1.9)
            let mut killed: Vec<(u32, u32)> = Vec::new();
            for monster in fight.fighters.iter().filter(|f| f.team == 1).filter_map(|f| f.template) {
                match killed.iter_mut().find(|(m, _)| *m == monster) {
                    Some((_, count)) => *count += 1,
                    None => killed.push((monster, 1)),
                }
            }
            own.extend(super::pet::pet_eats_souls(world, me, &killed, super::pet::now(world)));
            // an `auto` quest whose first step this kill would mark starts first, then the kill counts (spec 46 §28)
            let started = super::quests::begin_listed(world, me, &world.quest_books.kill_starts(&killed));
            own.extend(super::quests::start_notices(&started));
            // defeating that many of a model marks the objective for every winner, mates or not (spec 41 §26, spec 50 T208)
            let mut gains = world.quest_books.defeat(me, &killed);
            world.quest_books.withhold_wide_start(me, &started, &mut gains);
            // the reference moves a step on as soon as its last objective is done, a win included
            let moved: Vec<u32> = gains.iter().filter(|g| g.reward.is_some() && !g.finished).map(|g| g.quest).collect();
            own.extend(super::quests::quest_notices(world, me, gains));
            for quest in moved {
                world.quest_books.advance(me, quest);
            }
        }
        // the actions the map has for the end of a fight of this kind (`acoes-fim-luta.txt`) run for a winner
        if !(if pvp.is_some() { lost } else { hero_lost(hero) }) && !fight.has_left(hero) {
            let done =
                super::catalog_actions::end_of_fight(world, fight.map, super::catalog_actions::fight_kind(&fight), me);
            own.extend(done.messages);
            if let Some(place) = done.place {
                returns.insert(hero, place);
            }
        }
        // winning a duel marks the duel objective of the quest (spec 31 §24). An `auto` quest whose first step is a
        // duel starts on that same win (spec 46 §28).
        if pvp == Some(crate::pvp::PvpKind::Challenge) && !hero_lost(hero) && !fight.has_left(hero) {
            let started = super::quests::begin_listed(world, me, &world.quest_books.duel_starts());
            own.extend(super::quests::start_notices(&started));
            let mut gains = world.quest_books.duel_won(me);
            world.quest_books.withhold_wide_start(me, &started, &mut gains);
            let moved: Vec<u32> = gains.iter().filter(|g| g.reward.is_some() && !g.finished).map(|g| g.quest).collect();
            own.extend(super::quests::quest_notices(world, me, gains));
            for quest in moved {
                world.quest_books.advance(me, quest);
            }
        }
        if let Some((before, after_level)) = progress {
            own.extend((before + 1..=after_level).map(ServerMessage::LevelUp));
            if let Some(c) = world.characters.get(me) {
                own.push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
            }
            own.extend(super::login::learned_on_level_up(world, me, before));
        }
        // a won fight that puts items in the bag tells the new weight (spec 41 §4u)
        own.extend(announced);
        if !won.is_empty() {
            if let Some(c) = world.characters.get(me) {
                own.push(pods_of(c, world.items, world.inventories));
            }
        }
        // the honor of an attack between sides: its notices and the sheet, and its columns of the end
        let honor = honors.remove(&hero);
        if let Some((_, notices)) = &honor {
            own.extend(notices.iter().cloned());
        }
        if pvp.is_some() || fight.prism.is_some() {
            pvp_endings.push(fight::PvpEnding {
                hero,
                who: who.clone(),
                won: !hero_lost(hero),
                honor: honor.map(|(columns, _)| columns),
            });
        }
        after.push((hero, loss_message, own));
        endings.push(Ending { hero, gain, who, items: won });
    }
    super::collector::collector_fight_over(world, &fight);
    super::prism::prism_fight_over(world, &fight);
    // the collector of a guild on the map takes its share of a won fight (spec 53 §3.4)
    let collector_entry = super::collector::collector_after_fight(world, &fight);
    // the winners of a fight against monsters in a dungeon room go to the next room (spec 50 §3)
    if fight.outcome() == Some(0) && fight.group.is_some() {
        // the room may choose by the monsters of the group (spec 50 T223)
        let mut defeated: Vec<(u32, u32)> = Vec::new();
        for monster in fight.fighters.iter().filter(|f| f.team == 1).filter_map(|f| f.template) {
            match defeated.iter_mut().find(|(m, _)| *m == monster) {
                Some((_, count)) => *count += 1,
                None => defeated.push((monster, 1)),
            }
        }
        let next = world
            .dungeons
            .win_destination_after(fight.map, &defeated)
            .filter(|place| world.maps.get(place.0).is_some());
        if let Some(place) = next {
            for &hero in fight.heroes.iter().filter(|&&hero| !fight.has_left(hero)) {
                returns.insert(hero, place);
            }
        }
    }
    if let Some(group) = fight.group {
        let map = fight.map;
        if fight.outcome() == Some(0) {
            let generation = world.presence.group_generation(map, group);
            // A fixed group with no time never comes back: its wait ends after the end of time (spec 41 §21).
            let delay = world.monsters.respawn_wait(map, group, generation).unwrap_or(u64::MAX - world.now);
            world.presence.group_won(map, group, world.now, delay);
            world.presence.bandit_beaten(map, group, world.monsters);
            world.presence.boss_beaten(map, group, world.monsters);
        } else if let Some(back) =
            group_now(world.monsters, world.maps, world.npcs, world.presence, map, (GROUP_ID - group) as usize)
        {
            world.presence.group_lost(map, group, back.actor);
        }
    }
    // every character goes back to its cell of the map (the place is kept in memory and in the file)
    let map = fight.map;
    {
        let mut places = world.places.lock().unwrap_or_else(|p| p.into_inner());
        for &hero in &fight.heroes {
            let place = returns.get(&hero).copied().unwrap_or((map, fight.cell_of(hero)));
            places.insert(CharacterId(hero), place);
        }
    }
    // a loser that goes back leaves the map of the fight: the others there are told, and it enters the other map
    for &hero in returns.keys() {
        world.presence.leave_fighter(hero);
    }
    // one transaction: the characters, the objects won, the jobs
    crate::persist::save(world);
    let mut out = Vec::new();
    for (hero, loss_message, own) in after {
        // the map of the packets: the save point of a loser that goes back, else the map of the fight
        let arrival = returns.get(&hero).map_or(map, |place| place.0);
        let map_data = world.maps.get(arrival).map(|entry| ServerMessage::MapData {
            map: MapId(arrival),
            data: MapDate(entry.date.clone()),
            key: MapKey(entry.key.clone()),
        });
        let mut theirs: Vec<ServerMessage> = loss_message.into_iter().collect();
        let mut end = if pvp.is_some() || fight.prism.is_some() {
            fight.pvp_end_for(hero, &pvp_endings)
        } else {
            fight.end_for(hero, &endings)
        };
        if let (Some(entry), ServerMessage::FightEnded { raw, .. }) = (&collector_entry, &mut end) {
            raw.push_str(entry);
        }
        theirs.push(end);
        if deaths.contains(&hero) {
            theirs.extend(death_messages(world, hero, map, fight.cell_of(hero)));
        }
        theirs.extend(own);
        theirs.extend(map_data.clone());
        out.push((hero, theirs));
    }
    // the spectators hear the end and go back to the map of the fight
    let watching: Vec<ServerMessage> = out
        .first()
        .map(|(_, m)| m.iter().filter(|x| matches!(x, ServerMessage::FightEnded { .. })).cloned().collect())
        .unwrap_or_default();
    let back = world.maps.get(map).map(|entry| ServerMessage::MapData {
        map: MapId(map),
        data: MapDate(entry.date.clone()),
        key: MapKey(entry.key.clone()),
    });
    for &spectator in &fight.spectators {
        out.push((spectator, watching.iter().cloned().chain(back.clone()).collect()));
    }
    super::fight_watch::tell_fight_count(world, map);
    out
}

/// The fight `id` is over after a move that no character asked for (a disconnect, the clock; spec 41 §13): it leaves the
/// registry, and each character of it that is connected gets its end, as after an action. Nothing while it goes on.
pub(super) fn end_without_action(world: &mut World, id: FightId) {
    if !world.fights.get(id).is_some_and(|f| f.outcome().is_some()) {
        return;
    }
    let Some(fight) = world.fights.remove(id) else {
        return;
    };
    for (hero, messages) in conclude(world, fight) {
        for message in messages {
            world.presence.send_to_character(hero, message);
        }
        party::party_refresh(world, CharacterId(hero));
        world.presence.leave_fight(hero);
    }
}

/// Groups whose respawn time came (by `now`): they come back in their next composition, and the players on their map
/// are told (`GM|+`). Returns them (map, group id). Called by the server's clock.
pub fn respawn_groups(
    now: u64,
    monsters: &Monsters,
    maps: &MapIndex,
    npcs: &Npcs,
    presence: &mut Presence,
) -> Vec<(u32, i64)> {
    let mut due = presence.respawn_due(now);
    due.extend(presence.bandit_pop(now.saturating_mul(1000), monsters));
    due.extend(presence.boss_pop(monsters));
    for &(map, group) in &due {
        let generation = presence.group_generation(map, group);
        // A random group draws its cell now, among the free ones: the groups on the map at this moment are left out.
        let mut present: Vec<i32> = visible_groups_of(monsters, maps, npcs, presence, map)
            .iter()
            .filter(|g| g.id != group)
            .map(|g| g.cell)
            .collect();
        // The characters on the map stand on cells too (spec 41 §25): a group never comes back under one.
        present.extend(presence.player_cells(map));
        if let Some(cell) = monsters.respawn_cell(map, group, generation, maps, npcs, &present) {
            presence.set_group_cell(map, group, cell);
        }
        if let Some(g) = group_now(monsters, maps, npcs, presence, map, (GROUP_ID - group) as usize) {
            presence.announce_group(map, g.actor);
        }
    }
    due
}

/// The ready marks a change took back, one message per side that was ready (`EK0<character>`), to both sides.
pub(super) fn unready_messages(ready: &[bool], players: &[Player; 2]) -> Vec<ServerMessage> {
    ready
        .iter()
        .zip(players.iter())
        .filter(|(was, _)| **was)
        .map(|(_, p)| ServerMessage::TradeReady { ready: false, player: p.character.0 })
        .collect()
}

/// Gives the character the life its time outside fights earned (spec 41 §15b), before a sheet is made from it.
pub(super) fn recover_life(world: &mut World, id: CharacterId) -> i64 {
    let Some(max) =
        world.characters.get(id).map(|c| hero_of(c, &worn_bonus(c, world.inventories, world.items)).max_life)
    else {
        return 0;
    };
    world.characters.regain_life(id, max, world.clock_ms)
}

/// The sheet of the character for a fight or the map: its life now (after the last fight, full at first), its life at
/// most, its AP, MP and prospection with what the worn objects give.
pub(super) fn hero_of(c: &Character, worn: &Bonus) -> Hero {
    if let Some(m) = morph_stats(c) {
        return morph_hero(c, m);
    }
    let level = i64::from(c.level.max(1));
    // Vitality adds to the life at most, as the game does (its fighter: base life plus the vitality stat).
    let max_life = START_LIFE + 5 * (level - 1) + worn.life + worn.traits[1] + i64::from(c.vitality);
    let ap = base_ap(c) + worn.ap;
    let life = c.life.unwrap_or(max_life).min(max_life);
    // the base points bought with capital join what the worn objects give (strength, wisdom, chance, agility, intelligence)
    let mut stats = worn.stats.clone();
    for (slot, effect) in [(0, 118), (2, 124), (3, 123), (4, 119), (5, 126)] {
        if c.base_traits[slot] > 0 {
            stats.add(effect, i64::from(c.base_traits[slot]));
        }
    }
    // the initiative of the fight (the stat 174): the life, the objects and the four characteristics, as outside a fight
    let characteristics: i64 = [118, 123, 126, 119].iter().map(|&e| stats.effect(e)).sum();
    stats.add(174, crate::breeds::initiative(c.breed.0, life, max_life, worn.initiative, characteristics));
    Hero {
        life,
        max_life,
        ap,
        mp: START_MP + worn.mp,
        prospecting: crate::breeds::base_prospecting(c.breed.0) + worn.prospecting,
        stats,
        class_mods: worn.class_mods.clone(),
        weapon: worn.weapon.clone(),
        line: fighter_line(c, worn, level, life),
    }
}

/// The stats a full morph imposes on the character, when it wears one whose sheet replaces its own.
pub(super) fn morph_stats(c: &Character) -> Option<&crate::characters::MorphStats> {
    c.full_morph.as_ref()?.stats.as_ref().filter(|m| m.own_stats)
}

/// The sheet of a character in a full morph (spec 46 §30): the life, points and characteristics of the morph's list, no
/// worn object, no weapon, 100 of prospecting; the initiative adds the characteristics to the list's own number.
fn morph_hero(c: &Character, m: &crate::characters::MorphStats) -> Hero {
    let none = Bonus::default();
    let life = c.life.unwrap_or(m.life).min(m.life);
    let mut stats = none.stats.clone();
    for (effect, value) in
        [(118, m.strength), (124, m.wisdom), (126, m.intelligence), (123, m.chance), (119, m.agility)]
    {
        stats.add(effect, value);
    }
    stats.add(174, m.initiative + m.strength + m.wisdom + m.intelligence + m.chance + m.agility);
    Hero {
        life,
        max_life: m.life,
        ap: m.ap,
        mp: m.mp,
        prospecting: 100,
        stats,
        class_mods: Vec::new(),
        weapon: None,
        line: fighter_line(c, &none, i64::from(c.level.max(1)), life),
    }
}

/// The character's fighter line for a fight (spec 43 R8-O1). The alignment, the grade, the wings and the dishonour come
/// from the standing of the character (spec 41 §28); the record keeps no equipment text, so it is written empty; the characteristics are only what the worn objects give (the base is not kept).
pub(super) fn fighter_line(c: &Character, worn: &Bonus, level: i64, life: i64) -> HeroLine {
    let effects = [111, 128, 214, 210, 213, 211, 212, 160, 161];
    HeroLine {
        cell: 0,
        id: 0,
        name: c.name.clone(),
        class: i32::from(c.breed.0),
        figure: figure(c).0 as i32,
        size: 100,
        sex: i32::from(c.gender),
        level: level as i32,
        alignment: i32::from(c.standing.side),
        grade: i32::from(c.standing.grade()),
        show_wings: c.standing.wings,
        dishonoured: c.standing.dishonor > 0,
        colors: c.colors.map(|color| color.0),
        stuff: String::new(),
        life,
        stats: effects.map(|effect| worn.stats.get(effect)),
        team: 0,
        mount: None,
    }
}

/// AP of a turn without objects: 6, and 7 from level 100.
pub(super) fn base_ap(c: &Character) -> i64 {
    START_AP + i64::from(c.level.max(1) >= 100)
}

/// The group a walk that ended on `end` starts a fight with, among the groups of the map given as (cell, reach) in the
/// order of the map (the order of their ids): the first one whose distance to `end` is within its reach, the greatest
/// aggression distance of its monsters (zero on its own cell only, spec 41 §27).
fn picked_group(groups: &[(i32, i32)], end: i32, distance: impl Fn(i32, i32) -> i32) -> Option<usize> {
    groups.iter().position(|&(cell, reach)| distance(end, cell) <= reach)
}

/// The cells where a walk of a character stops because a group of the map reaches them (aggression distance above zero
/// and the cell within it, spec 41 §27); empty on a map without placement cells, where the game never aggresses.
pub(super) fn aggression_cells(world: &World, map: u32, grid: &Grid) -> HashSet<i32> {
    let mut cells = HashSet::new();
    if world.fight_places_in_use(map).is_none() {
        return cells;
    }
    for group in visible_groups(world, map) {
        let reach = world.monsters.aggression(&group);
        if reach > 0 {
            cells.extend((0..grid.cells.len() as i32).filter(|&c| grid.distance(c, group.cell) <= reach));
        }
    }
    cells
}

impl Session {
    /// The walk ended on the cell of a monster group of the map or next to it: the fight starts with that group. The
    /// character leaves the map (the others there are told `GM|-`), the group leaves it too, and the answer is the join
    /// (`GJK`), the placement cells (`GP`) and the fighters' cells (`GIC`). Nothing when no group on the map is next to
    /// the walk, or the character has no fight to start.
    pub(super) fn meet_group(&mut self, id: CharacterId, map: u32, end: i32, world: &mut World) -> Reply {
        let nothing = Reply::default();
        // `NOAGRO` and `BLOCKFIGHT`: no group starts a fight (spec 51 §11)
        if world.presence.moderation.has(id, Mark::NoAggro) || world.presence.moderation.blocked(Block::Fights) {
            return nothing;
        }
        let Some(grid) = self.grid.as_ref() else {
            return nothing;
        };
        let groups = visible_groups(world, map);
        let cells: Vec<i32> = groups.iter().map(|g| g.cell).collect();
        // a reach above zero counts only on a map with placement cells; a group on the cell itself is met on any map
        let places = world.fight_places_in_use(map).is_some();
        let reaches: Vec<(i32, i32)> =
            groups.iter().map(|g| (g.cell, if places { world.monsters.aggression(g) } else { 0 })).collect();
        let Some(group) = picked_group(&reaches, end, |a, b| grid.distance(a, b)).map(|k| &groups[k]) else {
            return nothing;
        };
        let blocked = |c: i32| {
            cells.contains(&c)
                || world.maps.exit(map, c).is_some()
                || world.npcs.on(map).iter().any(|a| a.cell().is_some_and(|x| i32::from(x.0) == c))
        };
        let candidates = fight::placement_cells(grid, blocked);
        recover_life(world, id);
        let Some(hero) = world.characters.get(id).map(|c| hero_of(c, &worn_bonus(c, world.inventories, world.items)))
        else {
            return Reply::default();
        };
        let Some(mut fight) = Fight::new_on(
            grid,
            id.0,
            end,
            group.cell,
            hero,
            &group.members,
            &candidates,
            world.fight_places_in_use(map).as_ref(),
        )
        .map(|f| {
            f.with_summon_sheets(world.monsters.sheets())
                .with_challenges(world.fight_challenges)
                .with_challenge_table(world.presence.catalog.challenge_table())
                .with_initiative_order(world.fight_by_initiative)
        }) else {
            return nothing;
        };
        fight.start_placement(world.clock_ms);
        let messages = vec![
            ServerMessage::MapActors(vec![ActorChange::Leave(group.id)]),
            fight.join(),
            fight.places(),
            fight.gm_packet(),
            fight.positions(),
        ];
        let conn = self.link;
        if let Some(conn) = conn {
            world.presence.leave(conn);
        }
        world.presence.take_group(conn, map, group.id);
        fight.map = map;
        fight.group = Some(group.id);
        let fight_id = world.fights.create(fight);
        super::fight_watch::announce_flag(
            world,
            fight_id,
            4,
            super::fight_watch::side(id.0, end, "0;-1"),
            super::fight_watch::side(group.id, group.cell, "1;-1"),
        );
        self.fight = Some(fight_id);
        if let Some(conn) = conn {
            world.presence.join_fight(conn, id.0);
        }
        Reply { messages, close: false }
    }

    /// An NPC script starts a fight against `monsters` (model, grade; spec 41 §4h2): the group is not on the map, so
    /// nothing is taken off it and nothing comes back on a loss. The foes are placed on the placement cells nearest to the
    /// one farthest from the character; the answer is the join, the placement cells and the fighters' cells, as
    /// `meet_group`. Nothing when the character is already in a fight or has no place, or the table has no sheet for one
    /// of the grades.
    pub(super) fn scripted_fight(&mut self, monsters: &[(u32, u8)], world: &mut World) -> Vec<ServerMessage> {
        let (Some(id), Some((map, end)), None, Some(grid)) =
            (self.selected, self.place, self.fight, self.grid.as_ref())
        else {
            return Vec::new();
        };
        let mut members = Vec::new();
        for &(monster, grade) in monsters {
            let Some(sheet) = world.monsters.sheet(monster, grade).cloned() else {
                return Vec::new();
            };
            members.push((monster, grade, sheet));
        }
        let blocked = |c: i32| {
            world.maps.exit(map, c).is_some()
                || world.npcs.on(map).iter().any(|a| a.cell().is_some_and(|x| i32::from(x.0) == c))
        };
        let candidates = fight::placement_cells(grid, blocked);
        let foe_cell = candidates.iter().copied().max_by_key(|&c| grid.distance(end, c)).unwrap_or(end);
        recover_life(world, id);
        let Some(hero) = world.characters.get(id).map(|c| hero_of(c, &worn_bonus(c, world.inventories, world.items)))
        else {
            return Vec::new();
        };
        let Some(mut fight) = Fight::new_on(
            grid,
            id.0,
            end,
            foe_cell,
            hero,
            &members,
            &candidates,
            world.fight_places_in_use(map).as_ref(),
        )
        .map(|f| {
            f.with_summon_sheets(world.monsters.sheets())
                .with_challenges(world.fight_challenges)
                .with_challenge_table(world.presence.catalog.challenge_table())
                .with_initiative_order(world.fight_by_initiative)
        }) else {
            return Vec::new();
        };
        fight.start_placement(world.clock_ms);
        let messages = vec![fight.join(), fight.places(), fight.gm_packet(), fight.positions()];
        let conn = self.link;
        if let Some(conn) = conn {
            world.presence.leave(conn);
        }
        fight.map = map;
        fight.scripted = true;
        let fight_id = world.fights.create(fight);
        self.fight = Some(fight_id);
        if let Some(conn) = conn {
            world.presence.join_fight(conn, id.0);
        }
        messages
    }

    /// `Gp<cell>`: the character picks its placement cell in its team (refused silently otherwise).
    pub(super) fn place_fighter(&mut self, cell: CellId, world: &mut World) -> Reply {
        let hero = self.hero();
        let messages: Vec<ServerMessage> = self
            .fight
            .and_then(|id| world.fights.get_mut(id))
            .and_then(|f| f.place(hero, i32::from(cell.0)))
            .into_iter()
            .collect();
        self.tell_others(&messages, world);
        Reply { messages, close: false }
    }

    /// `GR1` / `GR0`: the character is (not) ready; ready starts the fight (see `Fight::set_ready`).
    pub(super) fn ready(&mut self, ready: bool, world: &mut World) -> Reply {
        let hero = self.hero();
        // the last attacker ready in a fight against a collector calls its defenders into team 1, which opens their
        // placement window; the fight starts at its end or when every fighter is ready again (spec 53 §5.5)
        let defenders = self.fight.filter(|&id| {
            ready && world.fights.get(id).is_some_and(|f| f.heroes.contains(&hero) && f.defenders_due_on_ready(hero))
        });
        if let Some(id) = self.fight.filter(|_| ready) {
            super::fight_watch::refresh_known_spells(world, id);
        }
        let grid = self.grid.clone();
        let mut messages =
            self.fight.and_then(|id| world.fights.get_mut(id)).map_or_else(Vec::new, |f| f.set_ready(hero, ready));
        if let Some(id) = defenders {
            super::collector::collector_bring_defenders(world, id);
            super::fight_watch::refresh_known_spells(world, id);
        }
        if let (Some(grid), Some(fight)) = (grid, self.fight.and_then(|id| world.fights.get_mut(id))) {
            messages.extend(fight.play_opening(&grid, &world.spells.table));
        }
        self.tell_others(&messages, world);
        self.mark_turn(world);
        Reply { messages, close: false }
    }

    /// `GA300<spell>;<cell>` in a fight: the spell on a monster of the cell (see `Fight::cast`). Nothing outside a fight.
    pub(super) fn cast(&mut self, spell: u32, cell: CellId, world: &mut World) -> Reply {
        if self.turn_expired(world) {
            return self.pass_turn(world);
        }
        let known =
            self.selected.and_then(|id| world.characters.get(id)).map(|c| c.known_spells(&world.spells.classes));
        let known = known.unwrap_or_default();
        let hero = self.hero();
        let messages = match (self.fight.and_then(|id| world.fights.get_mut(id)), self.grid.as_ref()) {
            (Some(fight), Some(grid)) => {
                fight.cast_watched(hero, grid, spell, i32::from(cell.0), &world.spells.table, &known)
            }
            _ => return Reply::default(),
        };
        self.after_fight(messages, world)
    }

    /// `GA303<cell>` in a fight: the weapon strike on the cell (see `Fight::strike`). Nothing outside a fight.
    pub(super) fn strike(&mut self, cell: CellId, world: &mut World) -> Reply {
        if self.turn_expired(world) {
            return self.pass_turn(world);
        }
        let hero = self.hero();
        let messages = match (self.fight.and_then(|id| world.fights.get_mut(id)), self.grid.as_ref()) {
            (Some(fight), Some(grid)) => fight.strike_watched(hero, grid, i32::from(cell.0), &world.spells.table),
            _ => return Reply::default(),
        };
        self.after_fight(messages, world)
    }

    /// `Gt`: the character passes its turn; the monsters play (see `Fight::pass`). Nothing outside a fight.
    /// Marks at the present moment the turn that is in play in the fight of this session (spec 41 §18): the clock of the
    /// fights starts counting from the action that began it.
    pub(super) fn mark_turn(&self, world: &mut World) {
        if let Some(fight) = self.fight.and_then(|id| world.fights.get_mut(id)) {
            fight.mark_clock(world.clock_ms);
        }
    }

    /// The turn of the character has run its time before this action: the turn ends in its place (spec 41 §18, item 3).
    pub(super) fn turn_expired(&self, world: &World) -> bool {
        let hero = self.hero();
        self.fight.and_then(|id| world.fights.get(id)).is_some_and(|f| f.turn_expired(hero, world.clock_ms))
    }

    /// `Gt`: the character passes its turn; the monsters play (see `Fight::pass`). Nothing outside a fight.
    pub(super) fn pass_turn(&mut self, world: &mut World) -> Reply {
        let hero = self.hero();
        let messages = match (self.fight.and_then(|id| world.fights.get_mut(id)), self.grid.as_ref()) {
            (Some(fight), Some(grid)) => fight.pass(hero, grid, &world.spells.table),
            _ => return Reply::default(),
        };
        self.after_fight(messages, world)
    }

    /// `GA903;<id>`: the character joins the fight of the character `target` during its placement (see
    /// `fight::join_refusal`: another map, a fight already started, a full team; a dead target is refused too). The joiner
    /// gets the join (`GJK`), the placement cells (`GP`) and the fighters' cells (`GIC`); the other characters of the fight
    /// hear its cell, and its map hears it leave (`GM|-`). A refusal is `GA;0`, as for a refused walk (the game's
    /// own refusal code is not checked yet).
    pub(super) fn join_fight(&mut self, target: i64, world: &mut World) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::ActionRefused], close: false };
        let (Some(me), Some((map, _)), None) = (self.selected, self.place, self.fight) else {
            return refused;
        };
        if world.presence.moderation.blocked(Block::Fights) {
            return Reply::default(); // `BLOCKFIGHT`
        }
        if self.trading(world) {
            return refused;
        }
        let Some(fight_id) = world.fights.find_by_hero(target) else {
            return refused;
        };
        let Some(c) = world.characters.get(me) else {
            return refused;
        };
        let stats = hero_of(c, &worn_bonus(c, world.inventories, world.items));
        let my_side = c.standing.side;
        let my_conn = self.link;
        let Some(fight) = world.fights.get(fight_id) else {
            return refused;
        };
        let team = fight.team_of_hero(target);
        let refusal = fight::join_refusal(fight.started, fight.team_heroes(team).len(), fight.map == map);
        if refusal.is_some() || !fight.is_alive(target) || fight.heroes.contains(&me.0) {
            return refused;
        }
        // the options of the chief of the team and the sides of an attack (spec 41 §30): refused with `GA;903;<target>;f`
        let blocked = Reply { messages: vec![crate::pvp::duel_refused(target, 'f')], close: false };
        let options = fight.options.teams[usize::from(team)];
        let chief = fight.chief(team);
        let sides_differ = fight.pvp == Some(crate::pvp::PvpKind::Aggression)
            && chief
                .and_then(|c| world.characters.get(CharacterId(c)))
                .is_some_and(|c| my_side == 0 || c.standing.side != my_side);
        let outside_party = options.party_only
            && chief
                .and_then(|c| world.presence.fight_conn(c))
                .and_then(|conn| world.presence.parties.group(conn))
                .is_some_and(|group| !group.members.iter().any(|m| Some(m.conn) == my_conn));
        if options.block_joiners || outside_party || sides_differ {
            return blocked;
        }
        // a fight against a prism takes the side of the prism in its team and the others in the other one
        if !fight.prism_joinable_by(team, my_side) {
            return refused;
        }
        let Some(fight) = world.fights.get_mut(fight_id) else {
            return refused;
        };
        let Some(cell) = fight.join_hero_in(team, me.0, stats) else {
            return refused;
        };
        let gm = fight.gm_packet();
        let messages = vec![fight.join(), fight.places_of(me.0), gm.clone(), fight.positions()];
        let others: Vec<i64> = fight.heroes.iter().copied().filter(|&h| h != me.0).collect();
        for hero in others {
            world.presence.send_to_character(hero, gm.clone());
            world.presence.send_to_character(hero, ServerMessage::FightCells(vec![(me.0, CellId(cell as u16))]));
        }
        if let Some(conn) = self.link {
            world.presence.leave(conn);
            world.presence.join_fight(conn, me.0);
        }
        self.fight = Some(fight_id);
        self.call_followers_to_fight(me, target, map, world);
        Reply { messages, close: false }
    }

    /// The master of the group joined the fight of `target` on `map`: each follower of the group that stands on that map,
    /// out of a fight, joins it after the seconds of its interval (`.interval`).
    pub(super) fn call_followers_to_fight(&self, master: CharacterId, target: i64, map: u32, world: &mut World) {
        let Some(conn) = self.link else { return };
        let Some(group) = world.presence.parties.group(conn).filter(|g| g.master == Some(master)) else { return };
        let members = group.members.clone();
        for member in members.iter().filter(|m| m.character != master) {
            let there = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&member.character).copied();
            if there.map(|(m, _)| m) == Some(map) && world.presence.fight_conn(member.character.0).is_none() {
                let wait = u64::from(world.presence.parties.option(member.character).seconds) * 1000;
                let due_ms = world.clock_ms + wait;
                world.presence.give_order(member.conn, crate::commands::Order::JoinFight { target, due_ms });
            }
        }
    }

    /// The character of this session (the hero of its fight actions); -1 without one.
    pub(super) fn hero(&self) -> i64 {
        self.selected.map_or(-1, |c| c.0)
    }

    /// Sends the messages of an action of the fight of this session to the other characters in it (`ActionRefused` is
    /// only for the one who acted). With one character in a fight there is no other one: nothing is sent.
    pub(super) fn tell_others(&self, messages: &[ServerMessage], world: &World) {
        let Some(fight) = self.fight.and_then(|id| world.fights.get(id)) else {
            return;
        };
        let me = self.hero();
        for hero in fight.audience().into_iter().filter(|&h| h != me) {
            for message in messages.iter().filter(|m| !matches!(m, ServerMessage::ActionRefused)) {
                world.presence.send_to_character(hero, message.clone());
            }
        }
    }

    /// After an action of a fight: when a team has no fighter alive, the fight ends (see [`conclude`]). The others of the
    /// fight hear it on their connections (see `Presence::send_to_character`), and the character of this session gets its
    /// own packets in its answer; it goes back to its cell of the map.
    pub(super) fn after_fight(&mut self, mut messages: Vec<ServerMessage>, world: &mut World) -> Reply {
        self.tell_others(&messages, world);
        self.mark_turn(world);
        let finished = self.fight.and_then(|id| world.fights.get(id)).is_some_and(|f| f.outcome().is_some());
        if !finished {
            return Reply { messages, close: false };
        }
        let Some(fight_id) = self.fight.take() else {
            return Reply { messages, close: false };
        };
        let Some(fight) = world.fights.remove(fight_id) else {
            return Reply { messages, close: false };
        };
        let mine = self.selected.filter(|id| fight.heroes.contains(&id.0));
        let me = self.hero();
        for (hero, packets) in conclude(world, fight) {
            if hero == me {
                messages.extend(packets);
            } else {
                for message in packets {
                    world.presence.send_to_character(hero, message);
                }
            }
            party::party_refresh(world, CharacterId(hero));
            world.presence.leave_fight(hero);
        }
        if let Some(id) = mine {
            self.pending = None;
            self.follow_table(id, world);
        }
        Reply { messages, close: false }
    }
}

#[cfg(test)]
mod tests;
