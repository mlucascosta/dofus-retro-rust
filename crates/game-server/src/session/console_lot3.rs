//! The third lot of the console commands (spec 51 §10): what the staff does to the looks of a character, to the fights, the
//! monster groups, the NPCs, the fight placement cells, the cells with a trigger and the addresses (IP). The replies are
//! in `retro_game::texts`; what the commands change lives in `Presence::edits` (see `crate::edits`).

use super::console::{line, pick};
use super::*;
use crate::commands::Order;
use crate::moderation::Mark;
use retro_game::texts;
use retro_protocol::map::GroundObject;

/// The most minutes a silence by address may last (the reference reads a 16-bit number).
const MAX_MUTE_MINUTES: i64 = 32_767;

fn say(text: &str) -> Vec<ServerMessage> {
    vec![line(0, text)]
}

impl Session {
    /// Runs the console command `name` (in capitals) if it is one of this file; `None` for any other name.
    pub(super) fn console_lot3(&mut self, name: &str, words: &[&str], world: &mut World) -> Option<Vec<ServerMessage>> {
        Some(match name {
            "KICKFIGHT" => self.console_kick_fight(words, world),
            "ENDFIGHT" => self.console_end_fight(words, world),
            "ENDFIGHTNULL" => self.console_end_fight_null(words, world),
            "ENDFIGHTALL" => self.console_end_fight_all(world),
            "CLEANFIGHT" => self.console_clean_fight(world),
            "SPAWN" => self.console_spawn(words, world),
            "RMOBS" => self.console_refresh_groups(world),
            "MOVEMOB" => self.console_move_group(world),
            "ADDMOBSUBAREA" => self.console_add_subarea_group(words, world),
            "GSMOBSUBAREA" => self.console_subarea_limits(words, world),
            "FINDEXTRAMONSTER" => self.console_find_extra(world),
            "MORPH" => self.console_morph(words, world),
            "FULLMORPH" => self.console_full_morph(words, world),
            "UNFULLMORPH" => self.console_unmorph(words, world),
            "DEMORPHALL" => self.console_demorph_all(world),
            "SIZE" => self.console_size(words, world),
            "INV" => self.console_invisible(world),
            "TITRE" => self.console_title(words, world),
            "EMOTE" => self.console_emote(words, world),
            "LSPELL" => self.console_learn_spell(words, world),
            "PETSRES" => self.console_pet_revive(words, world),
            "SHOWMOUNT" => self.console_show_mount(words, world),
            "ERASEMAP" => self.console_erase_map(world),
            "ERASEALLMAP" => self.console_erase_all_maps(world),
            "ADDTRIGGER" => self.console_add_trigger(words, world),
            "DELTRIGGER" => self.console_del_trigger(words, world),
            "SAVETHAT" | "STRIGGER" => self.console_save_place(world),
            "APPLYTHAT" => self.console_apply_that(world),
            "APTRIGGER" => self.console_apply_trigger(world),
            "RETURNTP" => self.console_return_tp(world),
            "ADDNPC" => self.console_add_npc(words, world),
            "DELNPC" => self.console_del_npc(words, world),
            "ADDNPCITEM" => self.console_npc_item(words, true, world),
            "DELNPCITEM" => self.console_npc_item(words, false, world),
            "SHOWFIGHTPOS" => self.console_show_fight_pos(world),
            "ADDFIGHTPOS" => self.console_add_fight_pos(words, world),
            "DELFIGHTPOS" => self.console_del_fight_pos(words, world),
            "DELALLFIGHTPOS" => self.console_del_all_fight_pos(world),
            "ADDSF" => self.console_add_schema(world),
            "RSF" => self.console_remove_schema(world),
            "MSF" => self.console_replace_schema(words, world),
            "SF" => self.console_apply_schema(words, world),
            "ISSF" => self.console_is_schema(words, world),
            "SHOWSF" => self.console_show_schemas(world),
            "HAVESF" => self.console_have_schema(world),
            "DALLSFBUG" => self.console_clean_schema_bugs(world),
            "APPLYALEASF" => self.console_apply_random_schemas(world),
            "GETCASES" | "B1" => self.console_get_cells(world),
            "A1" => self.console_park_mount_cell(world),
            "C1" => self.console_park_cells(world),
            "FLOOD" => self.console_flood(words, world),
            "MUTEIP" => self.console_mute_ip(words, world),
            "UNMUTEIP" => self.console_unmute_ip(words, world),
            "BANIP" => self.console_ban_ip(words, world),
            "BANBYIP" => self.console_ban_by_ip(words, world),
            "UNBANIP" => self.console_unban_ip(words, world),
            _ => return None,
        })
    }

    /// The map and cell of the speaker.
    fn here(&self) -> Option<(u32, i32)> {
        self.place
    }

    // ---------------------------------------------------------------- fights

    /// The character of that name that is in a fight: its number, its name and the fight.
    fn fighter_named(world: &World, name: &str) -> Option<(CharacterId, String, FightId)> {
        let c = world.characters.named(name)?;
        let fight = world.fights.find_by_hero(c.id.0)?;
        Some((c.id, c.name.clone(), fight))
    }

    /// Takes `hero` out of the fight `fight`: it leaves dead, the others see it go, and it goes back to the map it fought
    /// on. A fight left without one side ends.
    fn take_out_of_fight(&mut self, fight: FightId, hero: CharacterId, world: &mut World) {
        let Some(f) = world.fights.get_mut(fight) else { return };
        let (map, others) = (f.map, f.heroes.clone());
        let messages = match world.maps.grid(map) {
            Some(grid) => f.leave(hero.0, &grid, &world.spells.table),
            None => Vec::new(),
        };
        for other in others.iter().filter(|h| **h != hero.0) {
            for m in &messages {
                world.presence.send_to_character(*other, m.clone());
            }
        }
        if let Some(conn) = world.presence.fight_conn(hero.0) {
            let cell = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&hero).map_or(world.start.1, |p| p.1);
            world.presence.send_to(conn, ServerMessage::FightLeft);
            world.presence.give_order(conn, Order::Teleport { map, cell });
        }
        world.presence.leave_fight(hero.0);
        if self.selected == Some(hero) {
            self.fight = None;
            self.pending = None;
        }
        combat::end_without_action(world, fight);
    }

    /// `KICKFIGHT <name>`: the character leaves its fight.
    fn console_kick_fight(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((hero, name, fight)) = words.get(1).and_then(|n| Self::fighter_named(world, n)) else {
            return say(texts::admin_not_in_fight());
        };
        self.take_out_of_fight(fight, hero, world);
        say(&texts::admin_kicked_from_fight(&name))
    }

    /// The fight of the character named in the word `at`, or of the speaker without a name: the fight, or the answer to give.
    fn fight_of_target(&self, at: Option<&&str>, world: &World) -> Result<FightId, Vec<ServerMessage>> {
        let id = match at {
            Some(name) => match world.characters.named(name) {
                Some(c) => c.id,
                None => return Err(say(texts::admin_character_missing())),
            },
            None => match self.selected {
                Some(id) => id,
                None => return Err(Vec::new()),
            },
        };
        world.fights.find_by_hero(id.0).ok_or_else(|| say(texts::admin_not_in_fight_stuck()))
    }

    /// Ends the fight `id`: `winner` is the team that wins (the others die), or none for no winner (the fight is
    /// dropped, every one goes back to its map and the group it fought is back).
    fn finish_fight(world: &mut World, id: FightId, winner: Option<u8>) {
        match winner {
            Some(team) => {
                if let Some(f) = world.fights.get_mut(id) {
                    for fighter in f.fighters.iter_mut().filter(|x| x.team != team) {
                        fighter.life = 0;
                    }
                }
                combat::end_without_action(world, id);
            }
            None => {
                let Some(f) = world.fights.remove(id) else { return };
                for &hero in &f.heroes {
                    if let Some(conn) = world.presence.fight_conn(hero) {
                        let cell = world
                            .places
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .get(&CharacterId(hero))
                            .map_or(world.start.1, |p| p.1);
                        world.presence.send_to(conn, ServerMessage::FightLeft);
                        world.presence.give_order(conn, Order::Teleport { map: f.map, cell });
                    }
                    world.presence.leave_fight(hero);
                }
                if let Some(group) = f.group {
                    let back = combat::group_now(
                        world.monsters,
                        world.maps,
                        world.npcs,
                        world.presence,
                        f.map,
                        (GROUP_ID - group) as usize,
                    );
                    if let Some(back) = back {
                        world.presence.group_lost(f.map, group, back.actor);
                    }
                }
            }
        }
    }

    /// `ENDFIGHT <0|1|2> [name]`: ends the fight of the character (or the speaker's) with no winner (0), the red team
    /// winning (1, the side of the monsters or of the challenged one) or the blue team (2).
    fn console_end_fight(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(kind) = words.get(1).and_then(|w| w.parse::<u8>().ok()).filter(|k| *k <= 2) else {
            return vec![line(1, texts::admin_fight_type_needed())];
        };
        let fight = match self.fight_of_target(words.get(2), world) {
            Ok(f) => f,
            Err(reply) => return reply,
        };
        let winner = match kind {
            0 => None,
            1 => Some(1),
            _ => Some(0),
        };
        Self::finish_fight(world, fight, winner);
        self.after_forced_end(world);
        vec![line(2, texts::admin_fight_ended())]
    }

    /// `ENDFIGHTNULL [name]`: ends the fight with no winner.
    fn console_end_fight_null(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let fight = match self.fight_of_target(words.get(1), world) {
            Ok(f) => f,
            Err(reply) => return reply,
        };
        Self::finish_fight(world, fight, None);
        self.after_forced_end(world);
        vec![line(2, texts::admin_fight_ended())]
    }

    /// The session of the speaker forgets its fight when the fight is gone.
    fn after_forced_end(&mut self, world: &World) {
        if self.fight.is_some_and(|id| world.fights.get(id).is_none()) {
            self.fight = None;
            self.pending = None;
        }
    }

    /// `ENDFIGHTALL`: ends the fights that have not started (the red team wins them).
    fn console_end_fight_all(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for id in world.fights.ids() {
            let Some(f) = world.fights.get(id).filter(|f| !f.started) else { continue };
            let names: Vec<String> =
                f.heroes.iter().filter_map(|h| world.characters.get(CharacterId(*h)).map(|c| c.name.clone())).collect();
            Self::finish_fight(world, id, Some(1));
            out.extend(names.iter().take(1).map(|n| line(0, &texts::admin_fight_of_ended(n))));
        }
        self.after_forced_end(world);
        out.push(line(0, texts::admin_all_fights_ended()));
        out
    }

    /// `CLEANFIGHT`: drops every fight of the map of the speaker.
    fn console_clean_fight(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.here() else { return Vec::new() };
        for id in world.fights.ids() {
            if world.fights.get(id).is_some_and(|f| f.map == map) {
                Self::finish_fight(world, id, None);
            }
        }
        self.after_forced_end(world);
        say(texts::admin_map_fights_cleaned())
    }

    // ---------------------------------------------------------------- monster groups

    /// `SPAWN <monster,min,max;...>`: a group of those monsters (grades from `min` to `max`) on the cell of the speaker.
    fn console_spawn(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let (Some(spec), Some((map, cell))) = (words.get(1), self.here()) else {
            return say(texts::admin_param_invalid());
        };
        let mut members = Vec::new();
        for item in spec.split(';').filter(|i| !i.is_empty()) {
            let n: Vec<u32> = item.split(',').filter_map(|p| p.parse().ok()).collect();
            let &[monster, min, max] = &n[..] else { continue };
            if let Some(grade) =
                world.monsters.grades_of(monster).into_iter().find(|g| (min..=max).contains(&u32::from(*g)))
            {
                members.push((monster, grade));
            }
        }
        let k = world.monsters.count(map) + world.presence.edits.spawned(map).len();
        let Some(group) = world.monsters.make_group(group_id(k), cell, &members) else {
            return say(texts::admin_param_invalid());
        };
        world.presence.announce_group(map, group.actor.clone());
        world.presence.edits.add_spawned(map, group);
        say(texts::admin_spawned())
    }

    /// `RMOBS`: the groups of the map are drawn again (the ones put there by hand go away).
    fn console_refresh_groups(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.here() else { return Vec::new() };
        let before = combat::visible_groups(world, map);
        for g in &before {
            world.presence.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Leave(g.id)]));
        }
        world.presence.edits.clear_spawned(map);
        world.presence.refresh_groups(map);
        for g in combat::visible_groups(world, map) {
            world.presence.announce_group(map, g.actor);
        }
        say(texts::admin_spawns_refreshed())
    }

    /// `MOVEMOB`: one group of the map takes a step to a free cell next to it.
    fn console_move_group(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.here() else { return Vec::new() };
        let groups = combat::visible_groups(world, map);
        let (Some(grid), false) = (world.maps.grid(map), groups.is_empty()) else {
            return say(texts::admin_group_moved());
        };
        let group = &groups[pick(world.clock_ms, i64::from(map), groups.len())];
        let taken: Vec<i32> = groups
            .iter()
            .map(|g| g.cell)
            .chain(world.presence.player_cells(map))
            .chain(world.npcs_on(map).iter().filter_map(|a| a.cell().map(|c| i32::from(c.0))))
            .collect();
        let step = (0..8u8)
            .map(|d| grid.neighbor(group.cell, d, false))
            .find(|c| *c >= 0 && grid.walkable(*c, false) && !taken.contains(c));
        if let Some(cell) = step {
            world.presence.set_group_cell(map, group.id, cell);
            let moved = group.clone().moved_to(cell);
            world.presence.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Leave(group.id)]));
            world.presence.announce_group(map, moved.actor);
        }
        say(texts::admin_group_moved())
    }

    /// `ADDMOBSUBAREA <group>`: the group goes on every map of the subarea of the speaker's map, on the first free cell.
    fn console_add_subarea_group(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let (Some(spec), Some((here, _))) = (words.get(1), self.here()) else {
            return say(texts::admin_param_invalid());
        };
        let Some(&subarea) = world.presence.map_subareas.get(&here) else {
            return say(texts::admin_subarea_unknown());
        };
        let mut members = Vec::new();
        for item in spec.split(';').filter(|i| !i.is_empty()) {
            let n: Vec<u32> = item.split(',').filter_map(|p| p.parse().ok()).collect();
            let &[monster, min, max] = &n[..] else { continue };
            if let Some(grade) =
                world.monsters.grades_of(monster).into_iter().find(|g| (min..=max).contains(&u32::from(*g)))
            {
                members.push((monster, grade));
            }
        }
        if members.is_empty() {
            return say(texts::admin_param_invalid());
        }
        world.presence.edits.set_subarea_group(subarea, spec);
        let maps: Vec<u32> =
            world.presence.map_subareas.iter().filter(|(_, s)| **s == subarea).map(|(m, _)| *m).collect();
        let mut placed = 0;
        for map in maps {
            let Some(grid) = world.maps.grid(map) else { continue };
            let taken: Vec<i32> = combat::visible_groups(world, map)
                .iter()
                .map(|g| g.cell)
                .chain(world.npcs_on(map).iter().filter_map(|a| a.cell().map(|c| i32::from(c.0))))
                .collect();
            let Some(cell) = (0..grid.count() as i32).find(|c| grid.walkable(*c, false) && !taken.contains(c)) else {
                continue;
            };
            let k = world.monsters.count(map) + world.presence.edits.spawned(map).len();
            if let Some(group) = world.monsters.make_group(group_id(k), cell, &members) {
                world.presence.announce_group(map, group.actor.clone());
                world.presence.edits.add_spawned(map, group);
                placed += 1;
            }
        }
        say(&texts::admin_subarea_group_set(subarea, placed))
    }

    /// `GSMOBSUBAREA <max groups> <min size> <fixed size> <max size>`: the numbers of the subarea of the speaker's map.
    fn console_subarea_limits(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let numbers: Vec<i32> = words.iter().skip(1).filter_map(|w| w.parse().ok()).collect();
        let (&[a, b, c, d], Some((here, _))) = (&numbers[..], self.here()) else {
            return say(texts::admin_param_invalid());
        };
        let Some(&subarea) = world.presence.map_subareas.get(&here) else {
            return say(texts::admin_subarea_unknown());
        };
        world.presence.edits.set_subarea_limits(subarea, [a, b, c, d]);
        say(&texts::admin_subarea_limits_set(subarea, [a, b, c, d]))
    }

    /// `FINDEXTRAMONSTER`: the maps where the extra monsters of the table can come out.
    fn console_find_extra(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let mut out: Vec<ServerMessage> = world
            .monsters
            .extra_maps()
            .into_iter()
            .map(|(map, monster)| line(0, &texts::admin_extra_found(map, monster)))
            .collect();
        out.push(line(0, texts::admin_extra_done()));
        out
    }

    // ---------------------------------------------------------------- looks

    /// The own figure of a character (class and gender).
    fn own_figure(world: &World, id: CharacterId) -> u32 {
        world.characters.get(id).map_or(0, |c| figure(c).0)
    }

    /// `MORPH <figure> [name]`: the character shows that figure; -1 gives its own back.
    fn console_morph(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(figure) = words.get(1).and_then(|w| w.parse::<i64>().ok()).filter(|f| *f >= -1) else {
            return say(texts::admin_morph_invalid());
        };
        let Some((target, name)) = self.named_or_self(words.get(2), world) else {
            return say(texts::admin_character_not_found());
        };
        let own = Self::own_figure(world, target);
        if figure == -1 {
            world.presence.show_morph(target, None, own);
            return say(&texts::admin_morph_original(&name));
        }
        world.presence.show_morph(target, u32::try_from(figure).ok(), own);
        say(&texts::admin_morphed(&name))
    }

    /// `FULLMORPH <figure>`: the speaker shows that figure.
    fn console_full_morph(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(figure) = words.get(1).and_then(|w| w.parse::<u32>().ok()) else {
            return say(texts::admin_morph_invalid());
        };
        let Some(me) = self.selected else { return Vec::new() };
        // a number the morphs table has is a full morph (figure, spells and stats); any other number is a figure
        let mut out = super::catalog_actions::wear_full_morph(world, me, figure);
        if out.is_empty() {
            let own = Self::own_figure(world, me);
            world.presence.show_morph(me, Some(figure), own);
        }
        out.extend(say(texts::admin_full_morphed()));
        out
    }

    /// `UNFULLMORPH [name]`: the character (or the speaker) shows its own figure.
    fn console_unmorph(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((target, name)) = self.target_or_self(words.get(1), world) else { return Vec::new() };
        let own = Self::own_figure(world, target);
        world.presence.show_morph(target, None, own);
        if let Some(c) = world.characters.get_mut(target) {
            c.full_morph = None;
        }
        say(&texts::admin_unfull_morphed(&name))
    }

    /// `DEMORPHALL`: everyone in the game shows its own figure.
    fn console_demorph_all(&mut self, world: &mut World) -> Vec<ServerMessage> {
        for (_, id, ..) in world.presence.playing() {
            let own = Self::own_figure(world, id);
            world.presence.show_morph(id, None, own);
        }
        say(texts::admin_demorph_all())
    }

    /// `SIZE <percent> [name]`.
    fn console_size(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(size) = words.get(1).and_then(|w| w.parse::<u32>().ok()) else {
            return say(texts::admin_size_invalid());
        };
        let Some((target, name)) = self.named_or_self(words.get(2), world) else {
            return say(texts::admin_character_not_found());
        };
        world.presence.show_size(target, size);
        say(&texts::admin_size_set(&name))
    }

    /// `INV`: the speaker turns invisible (size 0), or visible again.
    fn console_invisible(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some(me) = self.selected else { return Vec::new() };
        if world.presence.size_of(me.0) == 0 {
            world.presence.show_size(me, 100);
            say(texts::admin_visible())
        } else {
            world.presence.show_size(me, 0);
            say(texts::admin_invisible())
        }
    }

    /// `TITRE <title> [name]`.
    fn console_title(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let title = words.get(1).and_then(|w| w.parse::<u32>().ok()).unwrap_or(0);
        let Some((target, name)) = self.target_or_self(words.get(2), world) else { return Vec::new() };
        world.presence.show_title(target, title);
        say(&texts::admin_title_set(&name))
    }

    /// `EMOTE <emote> [name]`: the character knows the emote from now on (its list is sent again).
    fn console_emote(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let emote = words.get(1).and_then(|w| w.parse::<u32>().ok()).unwrap_or(0);
        let Some((target, name)) = self.target_or_self(words.get(2), world) else { return Vec::new() };
        let Some(mask) = world.presence.edits.add_emote(target.0, emote) else {
            return say(texts::admin_value_invalid());
        };
        let list = ServerMessage::EmoteList { mask, rest: "0".into() };
        let mut out = Vec::new();
        if Some(target) == self.selected {
            out.push(list);
        } else {
            world.presence.send_to_player(target, list);
        }
        out.push(line(0, &texts::admin_emote_added(emote, &name)));
        out
    }

    /// `LSPELL <spell> [name]`: the character learns the spell at level 1.
    fn console_learn_spell(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(spell) = words.get(1).and_then(|w| w.parse::<u32>().ok()) else {
            return say(texts::admin_value_invalid());
        };
        let Some((target, name)) = self.named_or_self(words.get(2), world) else {
            return say(texts::admin_character_not_found());
        };
        if world.spells.table.level(spell, 1).is_none() {
            return say(texts::admin_value_invalid());
        }
        let Some(c) = world.characters.get_mut(target) else { return Vec::new() };
        if !c.spell_levels.iter().any(|(s, _)| *s == spell) {
            c.spell_levels.push((spell, 1));
        }
        crate::persist::save(world);
        let learned = ServerMessage::Info { code: "03".into(), params: Some(spell.to_string()) };
        let mut out = Vec::new();
        if Some(target) == self.selected {
            out.push(learned);
        } else {
            world.presence.send_to_player(target, learned);
        }
        out.push(line(0, &texts::admin_spell_learned(spell, &name)));
        out
    }

    /// `PETSRES <object>`: the pet object is as a new one with one life point.
    fn console_pet_revive(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let id = words.get(1).and_then(|w| w.parse::<u32>().ok()).unwrap_or(1);
        let Some(mut state) = world.inventories.pet(id).cloned() else {
            return say(texts::admin_pet_missing());
        };
        crate::pets::resurrect(&mut state, i64::try_from(world.clock_ms).unwrap_or(i64::MAX));
        world.inventories.set_pet(id, state);
        say(texts::admin_pet_revived())
    }

    /// `SHOWMOUNT <name>`: what the mount of the character carries (the mount of this server carries no objects).
    fn console_show_mount(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(c) = words.get(1).and_then(|n| world.characters.named(n)) else {
            return say(texts::admin_character_not_found());
        };
        let _ = world.inventories.mounts().equipped_of(&c.name);
        vec![line(0, texts::admin_mount_heading()), line(0, texts::admin_store_end())]
    }

    // ---------------------------------------------------------------- the ground and the cells with a trigger

    /// Tells the map that the objects on `cells` are gone.
    fn ground_gone(world: &World, map: u32, cells: &[i32]) {
        for &cell in cells {
            let gone = GroundObject { placed: false, cell: CellId(u16::try_from(cell).unwrap_or(0)), rest: Vec::new() };
            world.presence.send_to_map(map, None, ServerMessage::GroundObject(gone));
        }
    }

    /// `ERASEMAP`: the objects on the ground of the map of the speaker go away.
    fn console_erase_map(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.here() else { return Vec::new() };
        let cells = world.presence.ground.clear_map(map);
        Self::ground_gone(world, map, &cells);
        say(texts::admin_ground_erased())
    }

    /// `ERASEALLMAP`: the objects on the ground of every map go away.
    fn console_erase_all_maps(&mut self, world: &mut World) -> Vec<ServerMessage> {
        for (map, cell) in world.presence.ground.clear_all() {
            Self::ground_gone(world, map, &[cell]);
        }
        say(texts::admin_ground_all_erased())
    }

    /// `ADDTRIGGER <map>,<cell>`: the cell of the speaker teleports whoever ends a walk on it to that place.
    fn console_add_trigger(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let dest = words.get(1).and_then(|w| w.split_once(','));
        let (Some((map, cell)), Some(here)) = (dest, self.here()) else {
            return say(texts::admin_trigger_dest_invalid());
        };
        let (Ok(map), Ok(cell)) = (map.parse::<u32>(), cell.parse::<i32>()) else {
            return say(texts::admin_trigger_dest_invalid());
        };
        Self::put_trigger(world, here, (map, cell));
        say(texts::admin_trigger_added())
    }

    fn put_trigger(world: &mut World, at: (u32, i32), to: (u32, i32)) {
        use crate::cell_actions::{Effect, Trigger};
        world.presence.cell_actions.add(at.0, at.1, Trigger::Step, vec![Effect::Teleport { map: to.0, cell: to.1 }]);
    }

    /// `DELTRIGGER <cell>`: the triggers of that cell of the map of the speaker go away.
    fn console_del_trigger(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let (Some(cell), Some((map, _))) = (words.get(1).and_then(|w| w.parse::<i32>().ok()), self.here()) else {
            return say(texts::admin_trigger_missing());
        };
        if world.presence.cell_actions.remove(map, cell) {
            say(texts::admin_trigger_removed())
        } else {
            say(texts::admin_trigger_missing())
        }
    }

    /// `SAVETHAT` and `STRIGGER`: the map and the cell of the speaker are kept.
    fn console_save_place(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let (Some(me), Some((map, cell))) = (self.selected, self.here()) else { return Vec::new() };
        world.presence.edits.save_place(me.0, (map, cell));
        say(&texts::admin_place_saved(map, cell))
    }

    /// `APPLYTHAT`: a trigger on the cell of the speaker that leads to the place kept.
    fn console_apply_that(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let (Some(me), Some(here)) = (self.selected, self.here()) else { return Vec::new() };
        let Some(saved) = world.presence.edits.saved_place(me.0) else {
            return say(texts::admin_place_not_saved());
        };
        Self::put_trigger(world, here, saved);
        say(texts::admin_trigger_added())
    }

    /// `APTRIGGER`: a trigger on the place kept that leads to the cell of the speaker.
    fn console_apply_trigger(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let (Some(me), Some(here)) = (self.selected, self.here()) else { return Vec::new() };
        let Some(saved) = world.presence.edits.saved_place(me.0) else {
            return say(texts::admin_place_not_saved());
        };
        Self::put_trigger(world, saved, here);
        say(texts::admin_trigger_added())
    }

    /// `RETURNTP`: everyone a private message took to someone goes back to where it was (not the ones in a fight).
    fn console_return_tp(&mut self, world: &mut World) -> Vec<ServerMessage> {
        for (id, (map, cell)) in world.presence.edits.take_returns() {
            let Some(conn) = world.presence.conn_of(CharacterId(id)) else { continue };
            if Some(conn) == self.link {
                self.teleport_self(map, cell, world);
            } else {
                world.presence.give_order(conn, Order::Teleport { map, cell });
            }
        }
        say(texts::admin_return_tp())
    }

    // ---------------------------------------------------------------- NPCs

    /// `ADDNPC <model>`: an NPC of that model on the cell of the speaker, facing where it faces.
    fn console_add_npc(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let model = words.get(1).and_then(|w| w.parse::<u32>().ok()).unwrap_or(0);
        let (Some(template), Some((map, cell))) = (world.npcs.template(model), self.here()) else {
            return say(texts::admin_npc_invalid());
        };
        let on = world.npcs_on(map);
        let floor = on.iter().filter_map(Actor::id).min().unwrap_or(0).min(0);
        let mut npc = template.clone();
        npc.fields[0] = cell.to_string();
        npc.fields[1] = self.direction.to_string();
        npc.fields[3] = (floor - 1).to_string();
        world.presence.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Enter(npc.clone())]));
        world.presence.edits.add_npc(map, npc);
        say(texts::admin_npc_added())
    }

    /// `DELNPC <number>`: the NPC of the map with that number goes away.
    fn console_del_npc(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let id = words.get(1).and_then(|w| w.parse::<i64>().ok()).unwrap_or(0);
        let Some((map, _)) = self.here() else { return Vec::new() };
        let table = world.npcs.on(map).to_vec();
        if id == 0 || !world.presence.edits.remove_npc(map, id, &table) {
            return say(texts::admin_npc_guid_invalid());
        }
        world.presence.send_to_map(map, None, ServerMessage::MapActors(vec![ActorChange::Leave(id)]));
        say(texts::admin_npc_removed())
    }

    /// `ADDNPCITEM <npc> <item>` and `DELNPCITEM <npc> <item>`: an item of the shop of that NPC of the map.
    fn console_npc_item(&mut self, words: &[&str], add: bool, world: &mut World) -> Vec<ServerMessage> {
        let numbers: Vec<i64> = words.iter().skip(1).filter_map(|w| w.parse().ok()).collect();
        let (&[npc, item], Some((map, _))) = (&numbers[..], self.here()) else {
            return say(texts::admin_param_invalid());
        };
        let model = world.npcs_on(map).iter().find(|a| a.id() == Some(npc)).and_then(|a| a.name().parse::<u32>().ok());
        let (Some(model), Ok(item)) = (model, u32::try_from(item)) else {
            return say(texts::admin_npc_guid_invalid());
        };
        if add {
            if world.items.get(item).is_none() {
                return say(texts::admin_value_invalid());
            }
            world.presence.edits.add_shop_item(model, item);
            say(texts::admin_npc_item_added())
        } else {
            world.presence.edits.remove_shop_item(model, item);
            say(texts::admin_npc_item_removed())
        }
    }

    // ---------------------------------------------------------------- fight placement cells and schemas

    /// `SHOWFIGHTPOS`: the placement cells of the map of the speaker.
    fn console_show_fight_pos(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.here() else { return Vec::new() };
        let mut out = vec![line(0, texts::admin_fightpos_heading())];
        match world.fight_places(map) {
            None => out.push(line(0, texts::admin_fightpos_none())),
            Some(places) => {
                for (team, cells) in places.iter().enumerate() {
                    let cells: Vec<String> = cells.iter().map(i32::to_string).collect();
                    out.push(line(0, &texts::admin_fightpos_team(team, &cells.join(","))));
                }
            }
        }
        out
    }

    /// The team and the cell of `ADDFIGHTPOS` and `DELFIGHTPOS`: the team 0 or 1, and the cell (the speaker's by default).
    fn fight_pos_args(&self, words: &[&str]) -> Option<(u32, usize, i32)> {
        let team = words.get(1).and_then(|w| w.parse::<usize>().ok()).filter(|t| *t < 2)?;
        let (map, here) = self.here()?;
        let cell = words.get(2).and_then(|w| w.parse::<i32>().ok()).unwrap_or(here);
        Some((map, team, cell))
    }

    /// `ADDFIGHTPOS <team> [cell]`: a placement cell for the team.
    fn console_add_fight_pos(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((map, team, cell)) = self.fight_pos_args(words) else {
            return say(texts::admin_param_invalid());
        };
        if world.maps.grid(map).is_some_and(|g| g.cell(cell).is_none()) {
            return say(texts::admin_param_invalid());
        }
        let mut places = world.fight_places(map).unwrap_or_default();
        if !places[team].contains(&cell) {
            places[team].push(cell);
        }
        world.presence.edits.set_places(map, Some(places));
        say(&texts::admin_fightpos_added(team, cell))
    }

    /// `DELFIGHTPOS <team> [cell]`: takes a placement cell of the team away.
    fn console_del_fight_pos(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((map, team, cell)) = self.fight_pos_args(words) else {
            return say(texts::admin_param_invalid());
        };
        let Some(mut places) = world.fight_places(map) else {
            return say(texts::admin_fightpos_none());
        };
        places[team].retain(|c| *c != cell);
        world.presence.edits.set_places(map, Some(places));
        say(&texts::admin_fightpos_removed(team, cell))
    }

    /// `DELALLFIGHTPOS`: the map is left with no placement cell.
    fn console_del_all_fight_pos(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.here() else { return Vec::new() };
        world.presence.edits.set_places(map, None);
        say(texts::admin_fightpos_cleared())
    }

    /// `ADDSF`: the placement cells of the map become a schema (and the map has it).
    fn console_add_schema(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.here() else { return Vec::new() };
        let Some(places) = world.fight_places(map) else {
            return say(texts::admin_fightpos_none());
        };
        let number = world.presence.edits.add_schema(places);
        world.presence.edits.apply_schema(map, number);
        say(&texts::admin_schema_added(number))
    }

    /// `RSF`: the schema of the map is taken away (and the placement cells of the maps that had it).
    fn console_remove_schema(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.here() else { return Vec::new() };
        let Some(number) = world.presence.edits.schema_of(map) else {
            return say(texts::admin_schema_missing());
        };
        world.presence.edits.remove_schema(number);
        say(&texts::admin_schema_removed(number))
    }

    /// `MSF <from> <to>`: every map with the schema `from` takes `to`.
    fn console_replace_schema(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let numbers: Vec<u32> = words.iter().skip(1).filter_map(|w| w.parse().ok()).collect();
        let &[from, to] = &numbers[..] else {
            return say(texts::admin_param_invalid());
        };
        if world.presence.edits.schema(to).is_none() {
            return say(texts::admin_schema_missing());
        }
        let count = world.presence.edits.replace_schema(from, to);
        say(&texts::admin_schema_replaced(from, to, count))
    }

    /// `SF <schema>`: the map of the speaker takes the schema.
    fn console_apply_schema(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let (Some(number), Some((map, _))) = (words.get(1).and_then(|w| w.parse::<u32>().ok()), self.here()) else {
            return say(texts::admin_param_invalid());
        };
        if world.presence.edits.apply_schema(map, number) {
            say(&texts::admin_schema_applied(number))
        } else {
            say(texts::admin_schema_missing())
        }
    }

    /// Whether every cell of the schema is a walkable cell of `map`.
    fn schema_fits(world: &World, map: u32, number: u32) -> bool {
        let (Some(places), Some(grid)) = (world.presence.edits.schema(number), world.maps.grid(map)) else {
            return false;
        };
        places.iter().flatten().all(|c| grid.cell(*c).is_some() && grid.walkable(*c, false))
    }

    /// `ISSF <schema>`: whether the schema can be put on the map of the speaker.
    fn console_is_schema(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let (Some(number), Some((map, _))) = (words.get(1).and_then(|w| w.parse::<u32>().ok()), self.here()) else {
            return say(texts::admin_param_invalid());
        };
        if world.presence.edits.schema(number).is_none() {
            return say(texts::admin_schema_missing());
        }
        say(texts::admin_schema_fits(Self::schema_fits(world, map, number)))
    }

    /// `SHOWSF`: the schemas, one line each.
    fn console_show_schemas(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let rows: Vec<ServerMessage> = world
            .presence
            .edits
            .schemas()
            .map(|(n, p)| {
                let cells = |t: &Vec<i32>| t.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
                line(0, &texts::admin_schema_row(n, &cells(&p[0]), &cells(&p[1])))
            })
            .collect();
        if rows.is_empty() {
            return say(texts::admin_schemas_none());
        }
        rows
    }

    /// `HAVESF`: the schema of the map of the speaker.
    fn console_have_schema(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.here() else { return Vec::new() };
        say(&texts::admin_schema_have(world.presence.edits.schema_of(map)))
    }

    /// The maps with monsters whose grid is 15 by 17 (the ones the schema commands work on).
    fn schema_maps(world: &World) -> Vec<u32> {
        world
            .monsters
            .map_ids()
            .into_iter()
            .filter(|m| world.maps.grid(*m).is_some_and(|g| g.width == 15 && g.height == 17))
            .collect()
    }

    /// `DALLSFBUG`: the maps with monsters that have a placement cell on a cell that cannot be walked lose their cells.
    fn console_clean_schema_bugs(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let mut cleaned = 0;
        for map in Self::schema_maps(world) {
            let (Some(places), Some(grid)) = (world.fight_places(map), world.maps.grid(map)) else { continue };
            if places.iter().flatten().any(|c| !grid.walkable(*c, false)) {
                world.presence.edits.set_places(map, None);
                cleaned += 1;
            }
        }
        say(&texts::admin_schema_cleaned(cleaned))
    }

    /// `APPLYALEASF`: the maps with monsters and no placement cell get a schema that fits them.
    fn console_apply_random_schemas(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let numbers: Vec<u32> = world.presence.edits.schemas().map(|(n, _)| n).collect();
        let mut given = 0;
        if !numbers.is_empty() {
            for map in Self::schema_maps(world) {
                if world.fight_places(map).is_some() {
                    continue;
                }
                let number = numbers[pick(world.clock_ms, i64::from(map), numbers.len())];
                if Self::schema_fits(world, map, number) && world.presence.edits.apply_schema(map, number) {
                    given += 1;
                }
            }
        }
        say(&texts::admin_schema_random(given))
    }

    // ---------------------------------------------------------------- paddock cells

    /// `GETCASES` and `B1`: starts capturing the cells the speaker walks on, or stops and says them.
    fn console_get_cells(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some(me) = self.selected else { return Vec::new() };
        match world.presence.edits.toggle_capture(me.0) {
            None => say(texts::admin_capture_on()),
            Some(cells) => {
                let list: Vec<String> = cells.iter().map(i32::to_string).collect();
                vec![line(0, texts::admin_capture_off()), line(0, &list.join(";"))]
            }
        }
    }

    /// `A1`: the cell of the speaker is where the mounts of the paddock of the map are put.
    fn console_park_mount_cell(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, cell)) = self.here() else { return Vec::new() };
        if world.paddocks.get(map).is_none() {
            return say(texts::admin_park_missing());
        }
        world.presence.edits.park_mut(map).mount_cell = Some(cell);
        say(&texts::admin_park_mount_cell(cell))
    }

    /// `C1`: the cells captured go into the object cells of the paddock of the map, and the capture stops.
    fn console_park_cells(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let (Some(me), Some((map, _))) = (self.selected, self.here()) else { return Vec::new() };
        if world.paddocks.get(map).is_none() {
            return say(texts::admin_park_missing());
        }
        let Some(cells) = world.presence.edits.toggle_capture(me.0) else {
            world.presence.edits.toggle_capture(me.0);
            return say(texts::admin_capture_not_on());
        };
        let count = cells.len();
        world.presence.edits.park_mut(map).object_cells.extend(cells);
        say(&texts::admin_park_cells(count))
    }

    /// `FLOOD <name> <count>`: the reference opens web pages on the player's computer; this server never does, so it only
    /// checks the words and says so.
    fn console_flood(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let found = words.get(1).and_then(|n| Self::playing_named(world, n));
        let count = words.get(2).and_then(|w| w.parse::<u32>().ok());
        match (found, count) {
            (Some(_), Some(_)) => say(texts::admin_flood_refused()),
            _ => say(texts::admin_param_invalid()),
        }
    }

    // ---------------------------------------------------------------- addresses

    /// The accounts that play from the address of the character `name`: the address and the accounts.
    fn accounts_of_address(world: &World, name: &str) -> Result<(String, Vec<String>), Vec<ServerMessage>> {
        let Some((conn, ..)) = Self::playing_named(world, name) else {
            return Err(say(texts::admin_ip_player_missing()));
        };
        let Some(ip) = world.presence.ip_of(conn).filter(|i| !i.is_empty()).map(str::to_owned) else {
            return Err(say(texts::admin_ip_none()));
        };
        let accounts = Self::accounts_at(world, &ip);
        Ok((ip, accounts))
    }

    /// The accounts of the characters in the game that came from `ip`.
    fn accounts_at(world: &World, ip: &str) -> Vec<String> {
        let mut accounts: Vec<String> = Vec::new();
        for conn in world.presence.conns_with_ip(ip) {
            let account = world
                .presence
                .playing()
                .into_iter()
                .find(|(c, ..)| *c == conn)
                .and_then(|(_, id, ..)| world.characters.get(id).map(|c| c.account.clone()));
            if let Some(a) = account.filter(|a| !accounts.contains(a)) {
                accounts.push(a);
            }
        }
        accounts
    }

    /// `MUTEIP <name> <minutes>`: every account that plays from the address of the character is silenced.
    fn console_mute_ip(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let minutes = words.get(2).and_then(|w| w.parse::<i64>().ok());
        let (Some(name), Some(minutes)) = (words.get(1), minutes) else {
            return vec![line(1, texts::admin_ip_args_invalid())];
        };
        if minutes <= 0 || minutes > MAX_MUTE_MINUTES {
            return vec![line(1, texts::admin_ip_player_missing())];
        }
        let (ip, accounts) = match Self::accounts_of_address(world, name) {
            Ok(found) => found,
            Err(reply) => return reply,
        };
        for account in &accounts {
            world.presence.chat.silence(account, world.now + minutes as u64 * 60);
        }
        vec![line(2, &texts::admin_ip_muted(&ip, minutes))]
    }

    /// `UNMUTEIP <name>`: every account that plays from the address of the character may speak again.
    fn console_unmute_ip(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(name) = words.get(1) else {
            return vec![line(1, texts::admin_ip_args_invalid())];
        };
        let (ip, accounts) = match Self::accounts_of_address(world, name) {
            Ok(found) => found,
            Err(reply) => return reply,
        };
        for account in &accounts {
            world.presence.chat.unsilence(account);
        }
        vec![line(2, &texts::admin_ip_unmuted(&ip))]
    }

    /// Bans the address `ip`: every account in the game from it is banned and sent away, and the address is refused.
    fn ban_address(&mut self, ip: &str, world: &mut World) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for account in Self::accounts_at(world, ip) {
            let Some(target) = world.characters.all().find(|c| c.account == account).map(|c| c.id) else { continue };
            out.extend(self.ban_character(target, 0, world));
            out.push(line(0, &texts::admin_ip_account_banned(&account)));
        }
        world.presence.moderation.ban_ip(ip);
        crate::persist::save_bans(world);
        out.push(line(0, &texts::admin_ip_banned(ip)));
        out
    }

    /// `BANIP <name>`: the address of the character is banned.
    fn console_ban_ip(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((conn, ..)) = words.get(1).and_then(|n| Self::playing_named(world, n)) else {
            return say(texts::admin_character_not_found());
        };
        let Some(ip) = world.presence.ip_of(conn).filter(|i| !i.is_empty()).map(str::to_owned) else {
            return say(texts::admin_ip_invalid());
        };
        self.ban_address(&ip, world)
    }

    /// `BANBYIP <ip>`: the address is banned.
    fn console_ban_by_ip(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        match words.get(1) {
            Some(ip) if !ip.is_empty() => {
                let ip = (*ip).to_owned();
                self.ban_address(&ip, world)
            }
            _ => say(texts::admin_ip_needed()),
        }
    }

    /// `UNBANIP <name or address>`: lifts the ban of the address of the character (or the one given).
    fn console_unban_ip(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(word) = words.get(1) else {
            return say(texts::admin_character_not_found());
        };
        let ip = match Self::playing_named(world, word) {
            Some((conn, ..)) => world.presence.ip_of(conn).unwrap_or_default().to_owned(),
            None if word.contains(['.', ':']) => (*word).to_owned(),
            None => return say(texts::admin_character_not_found()),
        };
        world.presence.moderation.unban_ip(&ip);
        crate::persist::save_bans(world);
        say(texts::admin_ip_unbanned())
    }

    /// A private message to a character with `MPTOTP` on takes that character to the sender (not from a fight): the place
    /// it left is kept for `RETURNTP`.
    pub(super) fn message_takes_to(&mut self, target: CharacterId, world: &mut World) {
        let Some(sender_place) = self.here() else { return };
        if !world.presence.moderation.has(target, Mark::MessageToTeleport)
            || world.presence.fight_conn(target.0).is_some()
        {
            return;
        }
        let place = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&target).copied();
        let (Some(place), Some(conn)) = (place, world.presence.conn_of(target)) else { return };
        if Some(conn) == self.link {
            return;
        }
        world.presence.edits.note_return(target.0, place);
        world.presence.give_order(conn, Order::Teleport { map: sender_place.0, cell: sender_place.1 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::console_admin::tests::{pair, said};
    use crate::session::test_support::*;

    fn spot(admin: &Session) -> (u32, i32) {
        admin.place.expect("the admin stands somewhere")
    }

    /// Bow (admin) and Belle in the placement of a duel on the synthetic map.
    fn duel() -> (Realm, Session, Session, [std::sync::mpsc::Receiver<ServerMessage>; 2]) {
        let (mut realm, _, _) = walking();
        realm.characters = Characters::parse("conta:Bow:2:0:5:-1:-1:-1\nconta:Belle:2:0:5:-1:-1:-1\n").unwrap();
        realm.characters.get_mut(CharacterId(1)).unwrap().group = 2;
        let (tx1, rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut admin = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut admin, "GI");
        let mut other = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut other, "GI");
        realm.handle(&mut admin, "GA9002");
        realm.handle(&mut other, "GA9011");
        assert!(realm.fights.find_by_hero(1).is_some() && realm.fights.find_by_hero(2).is_some());
        (realm, admin, other, [rx1, rx2])
    }

    #[test]
    fn kickfight_takes_the_character_out_of_its_fight() {
        let (mut realm, mut admin, other, _rx) = duel();
        let lines = said(&mut realm, &mut admin, "KICKFIGHT Belle");
        assert_eq!(lines, vec![texts::admin_kicked_from_fight("Belle")]);
        assert!(realm.fights.find_by_hero(2).is_none() || other.fight.is_some());
        assert!(realm.presence.fight_conn(2).is_none());
    }

    #[test]
    fn kickfight_without_a_fighter_says_so() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "KICKFIGHT Belle"), vec![texts::admin_not_in_fight()]);
    }

    #[test]
    fn endfight_ends_the_fight_with_a_winner() {
        let (mut realm, mut admin, _other, _rx) = duel();
        let lines = said(&mut realm, &mut admin, "ENDFIGHT 1 Belle");
        assert_eq!(lines, vec![texts::admin_fight_ended()]);
        assert!(realm.fights.find_by_hero(2).is_none());
        assert_eq!(said(&mut realm, &mut admin, "ENDFIGHT 7"), vec![texts::admin_fight_type_needed()]);
    }

    #[test]
    fn endfightnull_ends_the_fight_without_winners() {
        let (mut realm, mut admin, _other, _rx) = duel();
        let lines = said(&mut realm, &mut admin, "ENDFIGHTNULL Belle");
        assert_eq!(lines, vec![texts::admin_fight_ended()]);
        assert!(realm.fights.find_by_hero(2).is_none() && realm.fights.find_by_hero(1).is_none());
    }

    #[test]
    fn endfightall_ends_the_fights_not_started() {
        let (mut realm, mut admin, _other, _rx) = duel();
        let lines = said(&mut realm, &mut admin, "ENDFIGHTALL");
        assert_eq!(lines.last().map(String::as_str), Some(texts::admin_all_fights_ended()));
        assert!(realm.fights.find_by_hero(1).is_none());
    }

    #[test]
    fn cleanfight_drops_the_fights_of_the_map() {
        let (mut realm, mut admin, _other, _rx) = duel();
        assert_eq!(said(&mut realm, &mut admin, "CLEANFIGHT"), vec![texts::admin_map_fights_cleaned()]);
        assert!(realm.fights.find_by_hero(1).is_none());
    }

    #[test]
    fn spawn_puts_a_group_on_the_cell_of_the_speaker() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let (map, cell) = spot(&admin);
        let before = realm.presence.edits.spawned(map).len();
        assert_eq!(said(&mut realm, &mut admin, "SPAWN 9001,1,1"), vec![texts::admin_spawned()]);
        let spawned = realm.presence.edits.spawned(map);
        assert_eq!(spawned.len(), before + 1);
        assert_eq!(spawned[before].cell, cell);
        assert_eq!(said(&mut realm, &mut admin, "SPAWN 1,1,1"), vec![texts::admin_param_invalid()]);
    }

    #[test]
    fn rmobs_clears_the_groups_put_by_hand() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        said(&mut realm, &mut admin, "SPAWN 9001,1,1");
        assert_eq!(said(&mut realm, &mut admin, "RMOBS"), vec![texts::admin_spawns_refreshed()]);
        assert!(realm.presence.edits.spawned(spot(&admin).0).is_empty());
    }

    #[test]
    fn movemob_moves_a_group_of_the_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        assert_eq!(said(&mut realm, &mut admin, "MOVEMOB"), vec![texts::admin_group_moved()]);
        let moved = (0..realm.monsters.count(map)).filter(|k| realm.presence.group_cell(map, group_id(*k)).is_some());
        assert_eq!(moved.count(), 1);
    }

    #[test]
    fn addmobsubarea_puts_a_group_on_the_maps_of_the_subarea() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        assert_eq!(said(&mut realm, &mut admin, "ADDMOBSUBAREA 9001,1,1"), vec![texts::admin_subarea_unknown()]);
        realm.presence.map_subareas.insert(map, 5);
        assert_eq!(said(&mut realm, &mut admin, "ADDMOBSUBAREA 9001,1,1"), vec![texts::admin_subarea_group_set(5, 1)]);
        assert_eq!(realm.presence.edits.subarea_group(5), Some("9001,1,1"));
    }

    #[test]
    fn gsmobsubarea_keeps_the_numbers_of_the_subarea() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        realm.presence.map_subareas.insert(map, 5);
        assert_eq!(
            said(&mut realm, &mut admin, "GSMOBSUBAREA 4 1 3 8"),
            vec![texts::admin_subarea_limits_set(5, [4, 1, 3, 8])]
        );
        assert_eq!(realm.presence.edits.subarea_limits(5), Some([4, 1, 3, 8]));
    }

    #[test]
    fn findextramonster_lists_the_extras_and_ends() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let lines = said(&mut realm, &mut admin, "FINDEXTRAMONSTER");
        assert_eq!(lines.last().map(String::as_str), Some(texts::admin_extra_done()));
    }

    #[test]
    fn morph_changes_the_figure_and_minus_one_restores_it() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "MORPH 45 Belle"), vec![texts::admin_morphed("Belle")]);
        assert!(!rx.try_iter().collect::<Vec<_>>().is_empty());
        assert_eq!(said(&mut realm, &mut admin, "MORPH -1 Belle"), vec![texts::admin_morph_original("Belle")]);
        assert_eq!(said(&mut realm, &mut admin, "MORPH x"), vec![texts::admin_morph_invalid()]);
    }

    #[test]
    fn fullmorph_and_unfullmorph_change_and_restore_the_speaker() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "FULLMORPH 45"), vec![texts::admin_full_morphed()]);
        assert_eq!(said(&mut realm, &mut admin, "UNFULLMORPH"), vec![texts::admin_unfull_morphed("Bow")]);
    }

    #[test]
    fn demorphall_restores_everyone() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        said(&mut realm, &mut admin, "MORPH 45 Belle");
        rx.try_iter().for_each(drop);
        assert_eq!(said(&mut realm, &mut admin, "DEMORPHALL"), vec![texts::admin_demorph_all()]);
        assert!(!rx.try_iter().collect::<Vec<_>>().is_empty());
    }

    #[test]
    fn size_changes_the_size_of_the_character() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "SIZE 150 Belle"), vec![texts::admin_size_set("Belle")]);
        assert_eq!(realm.presence.size_of(2), 150);
        assert_eq!(said(&mut realm, &mut admin, "SIZE x"), vec![texts::admin_size_invalid()]);
    }

    #[test]
    fn inv_toggles_the_invisibility_of_the_speaker() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "INV"), vec![texts::admin_invisible()]);
        assert_eq!(realm.presence.size_of(1), 0);
        assert_eq!(said(&mut realm, &mut admin, "INV"), vec![texts::admin_visible()]);
        assert_eq!(realm.presence.size_of(1), 100);
    }

    #[test]
    fn titre_gives_a_title() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "TITRE 7 Belle"), vec![texts::admin_title_set("Belle")]);
        assert_eq!(realm.presence.title_of(2), 7);
    }

    #[test]
    fn emote_adds_an_emote_and_sends_the_list() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "EMOTE 3 Belle"), vec![texts::admin_emote_added(3, "Belle")]);
        assert_eq!(realm.presence.edits.emotes_of(2) & 0b100, 0b100);
        assert!(!rx.try_iter().collect::<Vec<_>>().is_empty());
    }

    #[test]
    fn lspell_teaches_a_spell_at_level_one() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n").unwrap();
        assert_eq!(said(&mut realm, &mut admin, "LSPELL 7 Belle"), vec![texts::admin_spell_learned(7, "Belle")]);
        assert!(realm.characters.get(CharacterId(2)).unwrap().spell_levels.contains(&(7, 1)));
        assert_eq!(said(&mut realm, &mut admin, "LSPELL 99999"), vec![texts::admin_value_invalid()]);
    }

    #[test]
    fn petsres_revives_a_pet_object() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "PETSRES 7"), vec![texts::admin_pet_missing()]);
        let mut pet = crate::pets::PetState::new(1, 0);
        pet.life = 0;
        realm.inventories.set_pet(7, pet);
        assert_eq!(said(&mut realm, &mut admin, "PETSRES 7"), vec![texts::admin_pet_revived()]);
        assert_eq!(realm.inventories.pet(7).unwrap().life, 1);
    }

    #[test]
    fn showmount_lists_what_the_mount_carries() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let lines = said(&mut realm, &mut admin, "SHOWMOUNT Belle");
        assert_eq!(lines, vec![texts::admin_mount_heading(), texts::admin_store_end()]);
        assert_eq!(said(&mut realm, &mut admin, "SHOWMOUNT Nobody"), vec![texts::admin_character_not_found()]);
    }

    fn drop_on(realm: &mut Realm, map: u32, cell: i32) {
        realm.presence.ground.put(
            map,
            cell,
            crate::ground::Dropped { model: 9101, quantity: 1, effects: String::new() },
        );
    }

    #[test]
    fn erasemap_clears_the_ground_of_the_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        drop_on(&mut realm, map, 100);
        assert_eq!(said(&mut realm, &mut admin, "ERASEMAP"), vec![texts::admin_ground_erased()]);
        assert!(realm.presence.ground.on(map).is_empty());
    }

    #[test]
    fn eraseallmap_clears_the_ground_of_every_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        drop_on(&mut realm, 1002, 100);
        assert_eq!(said(&mut realm, &mut admin, "ERASEALLMAP"), vec![texts::admin_ground_all_erased()]);
        assert!(realm.presence.ground.on(1002).is_empty());
    }

    fn step_effects(realm: &Realm, at: (u32, i32)) -> usize {
        realm.presence.cell_actions.effects_at(at.0, at.1, crate::cell_actions::Trigger::Step).len()
    }

    #[test]
    fn addtrigger_and_deltrigger_put_and_take_a_trigger() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let at = spot(&admin);
        assert_eq!(said(&mut realm, &mut admin, "ADDTRIGGER 1002,50"), vec![texts::admin_trigger_added()]);
        assert_eq!(step_effects(&realm, at), 1);
        assert_eq!(said(&mut realm, &mut admin, "ADDTRIGGER x"), vec![texts::admin_trigger_dest_invalid()]);
        assert_eq!(said(&mut realm, &mut admin, &format!("DELTRIGGER {}", at.1)), vec![texts::admin_trigger_removed()]);
        assert_eq!(step_effects(&realm, at), 0);
        assert_eq!(said(&mut realm, &mut admin, &format!("DELTRIGGER {}", at.1)), vec![texts::admin_trigger_missing()]);
    }

    #[test]
    fn savethat_keeps_the_place() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let at = spot(&admin);
        assert_eq!(said(&mut realm, &mut admin, "SAVETHAT"), vec![texts::admin_place_saved(at.0, at.1)]);
        assert_eq!(realm.presence.edits.saved_place(1), Some(at));
    }

    #[test]
    fn strigger_keeps_the_place() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let at = spot(&admin);
        assert_eq!(said(&mut realm, &mut admin, "STRIGGER"), vec![texts::admin_place_saved(at.0, at.1)]);
    }

    #[test]
    fn applythat_puts_a_trigger_here_to_the_saved_place() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let at = spot(&admin);
        assert_eq!(said(&mut realm, &mut admin, "APPLYTHAT"), vec![texts::admin_place_not_saved()]);
        realm.presence.edits.save_place(1, (1002, 77));
        assert_eq!(said(&mut realm, &mut admin, "APPLYTHAT"), vec![texts::admin_trigger_added()]);
        assert_eq!(step_effects(&realm, at), 1);
    }

    #[test]
    fn aptrigger_puts_a_trigger_on_the_saved_place_to_here() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        realm.presence.edits.save_place(1, (1002, 77));
        assert_eq!(said(&mut realm, &mut admin, "APTRIGGER"), vec![texts::admin_trigger_added()]);
        assert_eq!(step_effects(&realm, (1002, 77)), 1);
    }

    #[test]
    fn returntp_sends_back_the_ones_a_message_took_away() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        realm.presence.edits.note_return(2, (1002, 33));
        assert_eq!(said(&mut realm, &mut admin, "RETURNTP"), vec![texts::admin_return_tp()]);
        assert_eq!(realm.presence.take_orders(2), vec![Order::Teleport { map: 1002, cell: 33 }]);
    }

    #[test]
    fn mptotp_takes_the_staff_member_to_the_sender_of_a_message() {
        let (mut realm, mut admin, mut other, _rx) = pair(2);
        said(&mut realm, &mut admin, "MPTOTP");
        realm.places.lock().unwrap().insert(CharacterId(1), (1002, 40));
        realm.handle(&mut other, "BMBow|oi|");
        assert_eq!(realm.presence.take_orders(1), vec![Order::Teleport { map: spot(&other).0, cell: spot(&other).1 }]);
        assert_eq!(realm.presence.edits.take_returns(), vec![(1, (1002, 40))]);
    }

    const NPC: &str = "1001:250:2:7001:7101:100:1:-1:-1:-1:,,,,:-1\n";

    #[test]
    fn addnpc_puts_an_npc_on_the_cell_of_the_speaker() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let (map, cell) = spot(&admin);
        realm.npcs = Npcs::parse(&NPC.replacen("1001", &map.to_string(), 1)).unwrap();
        let before = realm.presence.edits.npcs_on(map, realm.npcs.on(map)).len();
        assert_eq!(said(&mut realm, &mut admin, "ADDNPC 7001"), vec![texts::admin_npc_added()]);
        let on = realm.presence.edits.npcs_on(map, realm.npcs.on(map));
        assert_eq!(on.len(), before + 1);
        assert_eq!(on.last().unwrap().cell().map(|c| i32::from(c.0)), Some(cell));
        assert_eq!(said(&mut realm, &mut admin, "ADDNPC 1"), vec![texts::admin_npc_invalid()]);
    }

    #[test]
    fn delnpc_takes_an_npc_off_the_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        realm.npcs = Npcs::parse(&NPC.replacen("1001", &map.to_string(), 1)).unwrap();
        let id = realm.npcs.on(map)[0].id().unwrap();
        assert_eq!(said(&mut realm, &mut admin, &format!("DELNPC {id}")), vec![texts::admin_npc_removed()]);
        assert!(realm.presence.edits.npcs_on(map, realm.npcs.on(map)).is_empty());
        assert_eq!(said(&mut realm, &mut admin, &format!("DELNPC {id}")), vec![texts::admin_npc_guid_invalid()]);
    }

    #[test]
    fn addnpcitem_and_delnpcitem_change_the_shop_of_an_npc() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        realm.npcs = Npcs::parse(&NPC.replacen("1001", &map.to_string(), 1)).unwrap();
        realm.items = ItemTable::parse("9101:16:30:1:40::7d#1#2#3#0d0+3\n").unwrap();
        let id = realm.npcs.on(map)[0].id().unwrap();
        assert_eq!(said(&mut realm, &mut admin, &format!("ADDNPCITEM {id} 9101")), vec![texts::admin_npc_item_added()]);
        assert!(realm.presence.edits.shop_has_added(7001, 9101));
        assert_eq!(
            said(&mut realm, &mut admin, &format!("DELNPCITEM {id} 9101")),
            vec![texts::admin_npc_item_removed()]
        );
        assert!(!realm.presence.edits.shop_items(7001, &[]).contains(&9101));
    }

    #[test]
    fn showfightpos_lists_the_placement_cells() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        realm.presence.edits.set_places(map, Some([vec![10, 11], vec![20]]));
        let lines = said(&mut realm, &mut admin, "SHOWFIGHTPOS");
        assert_eq!(lines[1], texts::admin_fightpos_team(0, "10,11"));
        assert_eq!(lines[2], texts::admin_fightpos_team(1, "20"));
    }

    #[test]
    fn addfightpos_adds_a_cell_to_a_team() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let (map, cell) = spot(&admin);
        assert_eq!(said(&mut realm, &mut admin, "ADDFIGHTPOS 1"), vec![texts::admin_fightpos_added(1, cell)]);
        assert!(world_of(&mut realm).fight_places(map).unwrap()[1].contains(&cell));
        assert_eq!(said(&mut realm, &mut admin, "ADDFIGHTPOS 5"), vec![texts::admin_param_invalid()]);
    }

    #[test]
    fn delfightpos_takes_a_cell_off_a_team() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let (map, cell) = spot(&admin);
        realm.presence.edits.set_places(map, Some([vec![cell], vec![]]));
        assert_eq!(said(&mut realm, &mut admin, "DELFIGHTPOS 0"), vec![texts::admin_fightpos_removed(0, cell)]);
        assert!(world_of(&mut realm).fight_places(map).unwrap()[0].is_empty());
    }

    #[test]
    fn delallfightpos_leaves_the_map_with_none() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        assert_eq!(said(&mut realm, &mut admin, "DELALLFIGHTPOS"), vec![texts::admin_fightpos_cleared()]);
        assert_eq!(realm.presence.edits.places(map), Some(&None));
    }

    fn with_places(realm: &mut Realm, map: u32) {
        realm.presence.edits.set_places(map, Some([vec![10, 11], vec![20, 21]]));
    }

    #[test]
    fn addsf_makes_a_schema_of_the_cells_of_the_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        assert_eq!(said(&mut realm, &mut admin, "ADDSF"), vec![texts::admin_fightpos_none()]);
        with_places(&mut realm, map);
        assert_eq!(said(&mut realm, &mut admin, "ADDSF"), vec![texts::admin_schema_added(1)]);
        assert_eq!(realm.presence.edits.schema_of(map), Some(1));
    }

    #[test]
    fn rsf_removes_the_schema_of_the_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        assert_eq!(said(&mut realm, &mut admin, "RSF"), vec![texts::admin_schema_missing()]);
        with_places(&mut realm, map);
        said(&mut realm, &mut admin, "ADDSF");
        assert_eq!(said(&mut realm, &mut admin, "RSF"), vec![texts::admin_schema_removed(1)]);
        assert!(realm.presence.edits.schema(1).is_none());
    }

    #[test]
    fn msf_replaces_a_schema_by_another() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        with_places(&mut realm, map);
        said(&mut realm, &mut admin, "ADDSF");
        realm.presence.edits.add_schema([vec![30], vec![31]]);
        assert_eq!(said(&mut realm, &mut admin, "MSF 1 2"), vec![texts::admin_schema_replaced(1, 2, 1)]);
        assert_eq!(realm.presence.edits.schema_of(map), Some(2));
    }

    #[test]
    fn sf_gives_the_schema_to_the_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = spot(&admin).0;
        realm.presence.edits.add_schema([vec![30], vec![31]]);
        assert_eq!(said(&mut realm, &mut admin, "SF 1"), vec![texts::admin_schema_applied(1)]);
        assert_eq!(realm.presence.edits.schema_of(map), Some(1));
        assert_eq!(said(&mut realm, &mut admin, "SF 9"), vec![texts::admin_schema_missing()]);
    }

    #[test]
    fn issf_says_whether_the_schema_fits_the_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        realm.presence.edits.add_schema([vec![999_999], vec![]]);
        assert_eq!(said(&mut realm, &mut admin, "ISSF 1"), vec![texts::admin_schema_fits(false)]);
        assert_eq!(said(&mut realm, &mut admin, "ISSF 4"), vec![texts::admin_schema_missing()]);
    }

    #[test]
    fn showsf_lists_the_schemas() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "SHOWSF"), vec![texts::admin_schemas_none()]);
        realm.presence.edits.add_schema([vec![30], vec![31, 32]]);
        assert_eq!(said(&mut realm, &mut admin, "SHOWSF"), vec![texts::admin_schema_row(1, "30", "31,32")]);
    }

    #[test]
    fn havesf_says_the_schema_of_the_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "HAVESF"), vec![texts::admin_schema_have(None)]);
        realm.presence.edits.add_schema([vec![30], vec![31]]);
        said(&mut realm, &mut admin, "SF 1");
        assert_eq!(said(&mut realm, &mut admin, "HAVESF"), vec![texts::admin_schema_have(Some(1))]);
    }

    #[test]
    fn dallsfbug_cleans_the_maps_with_bad_cells() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "DALLSFBUG").len(), 1);
    }

    #[test]
    fn applyaleasf_gives_schemas_to_the_maps_without_cells() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "APPLYALEASF").len(), 1);
    }

    #[test]
    fn getcases_captures_the_cells_and_says_them() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "GETCASES"), vec![texts::admin_capture_on()]);
        realm.presence.edits.capture_cell(1, 12);
        let lines = said(&mut realm, &mut admin, "GETCASES");
        assert_eq!(lines, vec![texts::admin_capture_off().to_owned(), "12".to_owned()]);
    }

    #[test]
    fn b1_works_as_getcases() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "B1"), vec![texts::admin_capture_on()]);
    }

    fn with_paddock(realm: &mut Realm, map: u32) {
        realm.paddocks = crate::paddocks::Paddocks::parse(&format!("{map}:1:1000:100:0:0:30:1\n")).unwrap_or_default();
    }

    #[test]
    fn a1_keeps_the_cell_of_the_mounts_of_a_paddock() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let (map, cell) = spot(&admin);
        assert_eq!(said(&mut realm, &mut admin, "A1"), vec![texts::admin_park_missing()]);
        with_paddock(&mut realm, map);
        if realm.paddocks.get(map).is_some() {
            assert_eq!(said(&mut realm, &mut admin, "A1"), vec![texts::admin_park_mount_cell(cell)]);
        }
    }

    #[test]
    fn c1_keeps_the_captured_cells_of_a_paddock() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "C1"), vec![texts::admin_park_missing()]);
    }

    #[test]
    fn flood_checks_its_words_and_refuses() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "FLOOD Belle 3"), vec![texts::admin_flood_refused()]);
        assert_eq!(said(&mut realm, &mut admin, "FLOOD Belle"), vec![texts::admin_param_invalid()]);
    }

    fn same_address(realm: &mut Realm) {
        realm.presence.set_ip(1, "10.0.0.7");
        realm.presence.set_ip(2, "10.0.0.7");
    }

    #[test]
    fn muteip_silences_the_accounts_of_the_address() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        same_address(&mut realm);
        let lines = said(&mut realm, &mut admin, "MUTEIP Belle 5");
        assert_eq!(lines, vec![texts::admin_ip_muted("10.0.0.7", 5)]);
        assert!(realm.presence.chat.silenced_minutes("conta", realm.now).is_some());
        assert_eq!(said(&mut realm, &mut admin, "MUTEIP Belle"), vec![texts::admin_ip_args_invalid()]);
    }

    #[test]
    fn unmuteip_frees_the_accounts_of_the_address() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        same_address(&mut realm);
        said(&mut realm, &mut admin, "MUTEIP Belle 5");
        assert_eq!(said(&mut realm, &mut admin, "UNMUTEIP Belle"), vec![texts::admin_ip_unmuted("10.0.0.7")]);
        assert!(realm.presence.chat.silenced_minutes("conta", realm.now).is_none());
    }

    #[test]
    fn banip_bans_the_address_and_its_accounts() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        same_address(&mut realm);
        let lines = said(&mut realm, &mut admin, "BANIP Belle");
        assert!(lines.contains(&texts::admin_ip_banned("10.0.0.7")), "{lines:?}");
        assert!(realm.presence.moderation.is_ip_banned("10.0.0.7"));
        assert!(realm.presence.moderation.ban_rows().iter().any(|(a, _)| a == "ip:10.0.0.7"));
    }

    #[test]
    fn banbyip_bans_the_given_address() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let lines = said(&mut realm, &mut admin, "BANBYIP 10.9.9.9");
        assert_eq!(lines.last(), Some(&texts::admin_ip_banned("10.9.9.9")));
        assert!(realm.presence.moderation.is_ip_banned("10.9.9.9"));
        assert_eq!(said(&mut realm, &mut admin, "BANBYIP"), vec![texts::admin_ip_needed()]);
    }

    #[test]
    fn unbanip_lifts_the_ban_of_the_address() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        said(&mut realm, &mut admin, "BANBYIP 10.9.9.9");
        assert_eq!(said(&mut realm, &mut admin, "UNBANIP 10.9.9.9"), vec![texts::admin_ip_unbanned()]);
        assert!(!realm.presence.moderation.is_ip_banned("10.9.9.9"));
    }
}
