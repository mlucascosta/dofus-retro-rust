//! The moderation and lookup commands of the console (spec 51 §7): who is in the game, jail, bans, restart, blocks and a
//! few edits of a character. The replies are in the central text place (`retro_game::texts`).

use super::console::{line, pick};
use super::*;
use crate::commands::{self, Order};
use crate::moderation::{Block, Mark, JAIL_CELLS, JAIL_MAP};
use retro_game::texts;

/// How many players `WHO` lists before it counts the rest.
const WHO_LIMIT: usize = 30;

/// The part of `text` after its first `skip` words (words are separated by one space), empty when there is none.
fn after_words(text: &str, words: &[&str], skip: usize) -> String {
    let used: usize = words.iter().take(skip).map(|w| w.len() + 1).sum();
    text.get(used..).unwrap_or("").to_owned()
}

impl Session {
    /// Runs the console command `name` (in capitals) if it is one of this file; `None` for any other name.
    pub(super) fn console_admin(
        &mut self,
        name: &str,
        text: &str,
        words: &[&str],
        world: &mut World,
    ) -> Option<Vec<ServerMessage>> {
        Some(match name {
            "WHO" => self.console_who(world, Some(WHO_LIMIT), false),
            "WHOALL" => self.console_who(world, None, false),
            "WHOFIGHT" => self.console_who(world, None, true),
            "WHOIS" => self.console_whois(words, world),
            "MAPINFO" => self.console_map_info(world),
            "ETATSERVER" => {
                let state = words.get(1).and_then(|w| w.parse::<u8>().ok()).unwrap_or(1);
                world.presence.moderation.set_state(state);
                vec![line(0, &texts::admin_state_set(state))]
            }
            "SHOWITEM" => self.console_show_items(words, false, world),
            "SHOWBANK" => self.console_show_items(words, true, world),
            "JAIL" => self.console_jail(words, world),
            "UNJAIL" => self.console_unjail(words, world),
            "BAN" => self.console_ban(words, world),
            "BANACCOUNT" => self.console_ban_account(words, world),
            "BANBYID" => self.console_ban_by_id(words, world),
            "UNBAN" => self.console_unban(words, world),
            "KICKALL" => self.console_kick_all(world),
            "RES" => self.console_res(words, world),
            "SHUTDOWN" => self.console_shutdown(words, world),
            "EXIT" => {
                world.presence.moderation.request_exit();
                vec![line(0, texts::admin_restart_now())]
            }
            "FREEZE" => self.console_freeze(words, world),
            "NOAGRO" => self.console_no_aggro(words, world),
            "BLOCKFIGHT" => self.console_block(words, Block::Fights, world),
            "BLOCKMAP" => self.console_block(words, Block::Maps, world),
            "BLOCKTRADE" => self.console_block(words, Block::Trades, world),
            "SETMAX" => match words.get(1).and_then(|w| w.parse::<u32>().ok()) {
                Some(max) => {
                    world.presence.moderation.set_max_players(max);
                    vec![line(0, &texts::admin_max_players(max))]
                }
                None => vec![line(0, texts::admin_invalid_value())],
            },
            "SPELLPOINT" => self.console_points(words, false, world),
            "CAPITAL" => self.console_points(words, true, world),
            "DELINVENTORY" => self.console_del_inventory(words, world),
            "SEND" => match text.split_once(' ') {
                Some((_, packet)) => {
                    vec![ServerMessage::Unknown(packet.to_owned()), line(0, &texts::admin_packet_sent(packet))]
                }
                None => Vec::new(),
            },
            "SENDTO" => self.console_send_to(text, words, world),
            "SENDTOMAP" => self.console_send_to_map(text, words, world),
            "SHOWRIGHTGROUPE" => self.console_show_rights(words),
            "JOBLEFT" => {
                self.craft = None;
                self.craft_due = None;
                vec![line(0, texts::admin_job_action_cancelled())]
            }
            "WALKFAST" => self.console_toggle_self(Mark::WalkFast, texts::admin_walk_fast, world),
            "MPTOTP" => self.console_toggle_self(Mark::MessageToTeleport, texts::admin_message_to_teleport, world),
            _ => return None,
        })
    }

    /// Sends `message` to everyone in the game but the speaker, and returns it for the speaker.
    fn tell_everyone(&self, message: ServerMessage, world: &World) -> ServerMessage {
        let mine = self.link;
        for (conn, ..) in world.presence.playing() {
            if Some(conn) != mine {
                world.presence.send_to(conn, message.clone());
            }
        }
        message
    }

    /// `WHO`, `WHOALL` and `WHOFIGHT`: the characters in the game (`limit` of them, or only those in a fight).
    fn console_who(&self, world: &World, limit: Option<usize>, fighting_only: bool) -> Vec<ServerMessage> {
        let heading = if fighting_only { texts::admin_who_fighting_heading() } else { texts::admin_who_heading() };
        let mut out = vec![line(0, heading)];
        let mut listed = 0;
        let mut rest = 0;
        for (_, id, name, map) in world.presence.playing() {
            let fighting = world.presence.fight_conn(id.0).is_some();
            if fighting_only && !fighting {
                continue;
            }
            if limit.is_some_and(|l| listed >= l) {
                rest += 1;
                continue;
            }
            let Some(c) = world.characters.get(id) else { continue };
            listed += 1;
            out.push(line(
                0,
                &texts::admin_who_line(&name, id.0, c.breed.0 as u8, c.gender == 1, c.level, map, fighting),
            ));
        }
        if rest > 0 {
            out.push(line(0, &texts::admin_who_more(rest)));
        }
        if fighting_only && listed == 0 {
            out.push(line(0, texts::admin_nobody_fighting()));
        }
        out
    }

    /// `WHOIS <name>`: the other characters of the account of the character.
    fn console_whois(&self, words: &[&str], world: &World) -> Vec<ServerMessage> {
        let Some(name) = words.get(1) else { return Vec::new() };
        let Some(target) = world.characters.named(name) else {
            return vec![line(0, texts::admin_character_missing())];
        };
        let account = target.account.clone();
        let list: Vec<String> = world
            .characters
            .of_account(&account)
            .map(|c| match commands::group(c.group) {
                Some(g) => format!("{}:{}", c.name, g.name),
                None => c.name.clone(),
            })
            .collect();
        let banned = world.presence.moderation.is_banned(&account, world.now);
        vec![
            line(0, &texts::admin_whois_heading(&target.name, &account)),
            line(0, &texts::admin_whois_account_line(1, &account, &list.join(", "), banned)),
        ]
    }

    /// `MAPINFO`: the NPCs and the players of the map of the speaker.
    fn console_map_info(&self, world: &World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.place else { return Vec::new() };
        let players = world.presence.player_cells(map).len();
        let mut out = vec![line(0, &texts::admin_map_info_heading(map, players))];
        for actor in world.npcs_on(map) {
            if let (Some(id), Some(cell)) = (actor.id(), actor.cell()) {
                out.push(line(0, &texts::admin_map_info_npc(id, i32::from(cell.0))));
            }
        }
        out
    }

    /// `SHOWITEM <name>` and `SHOWBANK <name>`: what the character carries, or what the bank of its account holds.
    fn console_show_items(&self, words: &[&str], bank: bool, world: &World) -> Vec<ServerMessage> {
        let Some(c) = words.get(1).and_then(|n| world.characters.named(n)) else {
            return vec![line(0, texts::admin_character_not_found())];
        };
        let (owner, heading) = if bank {
            (crate::bank::owner(&c.account), texts::admin_bank_heading())
        } else {
            (c.name.clone(), texts::admin_items_heading())
        };
        let mut out = vec![line(0, heading)];
        for item in world.inventories.of(&owner) {
            out.push(line(0, &texts::admin_item_line(item.id, item.model, item.quantity)));
        }
        out.push(line(
            0,
            &if bank {
                let kamas = world.banks.lock().unwrap_or_else(|p| p.into_inner()).get(&c.account);
                texts::admin_bank_kamas_held(kamas)
            } else {
                texts::admin_kamas_held(c.kamas)
            },
        ));
        out
    }

    /// Sends `target` (a character in the game, on `conn`) to `map` and `cell`: now when it is the speaker, else by order.
    fn send_there(&mut self, conn: ConnId, map: u32, cell: i32, world: &mut World) -> Vec<ServerMessage> {
        if Some(conn) == self.link {
            return self.teleport_self(map, cell, world);
        }
        world.presence.give_order(conn, Order::Teleport { map, cell });
        Vec::new()
    }

    /// `JAIL <name>`: the character goes to the jail. A character with a group of administration cannot be jailed.
    fn console_jail(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(name) = words.get(1) else { return Vec::new() };
        let cell = JAIL_CELLS[pick(world.clock_ms, 0, JAIL_CELLS.len())];
        let grid = world.maps.grid(JAIL_MAP);
        if grid.is_none_or(|g| g.cell(cell).is_none()) {
            return vec![line(0, texts::admin_jail_invalid_place())];
        }
        if world.characters.named(name).is_some_and(|c| commands::group(c.group).is_some()) {
            return vec![line(0, texts::admin_jail_forbidden())];
        }
        let Some((conn, target, target_name)) = Self::playing_named(world, name) else {
            return vec![line(0, texts::admin_jail_not_found())];
        };
        if world.presence.fight_conn(target.0).is_some() {
            return vec![line(0, texts::admin_jail_not_found())];
        }
        let mut out = self.send_there(conn, JAIL_MAP, cell, world);
        out.push(line(0, &texts::admin_jailed(&target_name)));
        out
    }

    /// `UNJAIL <name>`: a jailed character goes to its save point.
    fn console_unjail(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(name) = words.get(1) else { return Vec::new() };
        let Some((conn, target, target_name)) = Self::playing_named(world, name) else {
            return vec![line(0, texts::admin_jail_not_found())];
        };
        if world.presence.fight_conn(target.0).is_some() {
            return vec![line(0, texts::admin_jail_not_found())];
        }
        let jailed =
            world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&target).is_some_and(|p| p.0 == JAIL_MAP);
        if !jailed {
            return vec![line(0, &texts::admin_not_in_jail(&target_name))];
        }
        let Some((map, cell)) = world.characters.save_point_or(target, world.start_of(target)) else {
            return Vec::new();
        };
        let mut out = self.send_there(conn, map, cell, world);
        out.push(line(0, &texts::admin_freed(&target_name)));
        out
    }

    /// Bans the account of `target` and sends its player away (a player in a fight only gets the notice).
    pub(super) fn ban_character(&mut self, target: CharacterId, days: u64, world: &mut World) -> Vec<ServerMessage> {
        let Some(c) = world.characters.get(target) else { return Vec::new() };
        let account = c.account.clone();
        world.presence.moderation.ban(&account, days, world.now);
        crate::persist::save_bans(world);
        let me = self.selected.and_then(|id| world.characters.get(id)).map(|c| c.name.clone()).unwrap_or_default();
        let mut out = Vec::new();
        for (conn, id, ..) in world.presence.playing() {
            if world.characters.get(id).is_none_or(|c| c.account != account) {
                continue;
            }
            if world.presence.fight_conn(id.0).is_some() {
                let notice =
                    ServerMessage::Info { code: texts::ADMIN_BANNED_IN_FIGHT_CODE.into(), params: Some(me.clone()) };
                world.presence.send_to(conn, notice);
                continue;
            }
            let notice = format!("M018|{me};");
            if Some(conn) == self.link {
                out.push(ServerMessage::Unknown(notice));
            } else {
                world.presence.give_order(conn, Order::Kick { notice });
            }
        }
        out
    }

    /// `BAN <name> [days]`: bans the account of the character, for ever without days.
    fn console_ban(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(name) = words.get(1) else {
            return vec![line(1, texts::admin_name_missing())];
        };
        let Some((target, target_name, account)) =
            world.characters.named(name).map(|c| (c.id, c.name.clone(), c.account.clone()))
        else {
            return vec![line(1, texts::admin_character_not_found())];
        };
        let days = words.get(2).and_then(|w| w.parse::<u64>().ok());
        let mut out = Vec::new();
        if days.is_none() {
            out.push(line(0, texts::admin_ban_days_missing()));
        }
        let days = days.unwrap_or(0);
        out.extend(self.ban_character(target, days, world));
        out.push(line(2, &texts::admin_banned(&target_name, &account, days)));
        out
    }

    /// `BANACCOUNT <account>`: bans the account for ever.
    fn console_ban_account(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(account) = words.get(1) else {
            return vec![line(0, texts::admin_account_name_needed())];
        };
        let Some(target) = world.characters.all().find(|c| c.account.eq_ignore_ascii_case(account)).map(|c| c.id)
        else {
            return vec![line(0, texts::admin_account_missing())];
        };
        let mut out = self.ban_character(target, 0, world);
        out.push(line(0, &texts::admin_account_banned(account)));
        out
    }

    /// `BANBYID <id>`: bans the account of the character with that number, for ever.
    fn console_ban_by_id(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(id) = words.get(1).and_then(|w| w.parse::<i64>().ok()).filter(|id| *id > 0) else {
            return vec![line(0, texts::admin_id_needed())];
        };
        let Some((target, name)) = world.characters.get(CharacterId(id)).map(|c| (c.id, c.name.clone())) else {
            return vec![line(0, texts::admin_character_not_found())];
        };
        let mut out = self.ban_character(target, 0, world);
        out.push(line(0, &texts::admin_banned(&name, "", 0)));
        out
    }

    /// `UNBAN <name>`: lifts the ban of the account of the character.
    fn console_unban(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((name, account)) =
            words.get(1).and_then(|n| world.characters.named(n)).map(|c| (c.name.clone(), c.account.clone()))
        else {
            return vec![line(0, texts::admin_character_not_found())];
        };
        world.presence.moderation.unban(&account);
        crate::persist::save_bans(world);
        vec![line(0, &texts::admin_unbanned(&name))]
    }

    /// `KICKALL`: every character without a group of administration is sent away.
    fn console_kick_all(&mut self, world: &mut World) -> Vec<ServerMessage> {
        for (conn, id, ..) in world.presence.playing() {
            let staff = world.characters.get(id).is_some_and(|c| commands::group(c.group).is_some());
            if Some(conn) != self.link && !staff {
                world.presence.give_order(conn, Order::Kick { notice: "M04".into() });
            }
        }
        vec![line(0, texts::admin_kick_all())]
    }

    /// `RES [name]`: a character dead by energy gets 1000 energy; any other gets full life.
    fn console_res(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((target, name)) = self.named_or_self(words.get(1), world) else {
            return vec![line(1, texts::admin_character_not_found())];
        };
        if world.presence.fight_conn(target.0).is_some() {
            return vec![line(1, texts::admin_in_fight())];
        }
        let Some(c) = world.characters.get(target) else { return Vec::new() };
        if c.energy == energy::DEAD {
            world.characters.set_energy(target, 1000);
        } else {
            let max_life = hero_of(c, &worn_bonus(c, world.inventories, world.items)).max_life;
            world.characters.set_life(target, max_life);
        }
        crate::persist::save(world);
        let mut out = Vec::new();
        self.sheet_for(target, world, &mut out);
        out.push(line(0, &texts::admin_revived(&name)));
        out
    }

    /// `SHUTDOWN <1|0> [minutes]`: schedules a restart (30 minutes without a number) or cancels it. With 15 minutes or
    /// fewer the fights are blocked at once.
    fn console_shutdown(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let on = words.get(1).and_then(|w| w.parse::<i64>().ok()).unwrap_or(0) == 1;
        let minutes = words.get(2).and_then(|w| w.parse::<u64>().ok()).unwrap_or(30);
        let scheduled = world.presence.moderation.shutdown_scheduled();
        match (on, scheduled) {
            (true, true) => vec![line(0, texts::admin_restart_already())],
            (true, false) => {
                let mut out = Vec::new();
                if minutes <= crate::moderation::FIGHT_BLOCK_MINUTES {
                    world.presence.moderation.set_block(Block::Fights, true);
                    out.push(self.tell_everyone(
                        ServerMessage::ServerNotice(texts::admin_fights_blocked_notice().into()),
                        world,
                    ));
                }
                world.presence.moderation.schedule_shutdown(minutes, world.now);
                let info =
                    ServerMessage::Info { code: "115".into(), params: Some(texts::admin_restart_minutes(minutes)) };
                out.push(self.tell_everyone(info, world));
                out.push(line(0, texts::admin_restart_scheduled()));
                out
            }
            (false, true) => {
                world.presence.moderation.cancel_shutdown();
                world.presence.moderation.set_block(Block::Fights, false);
                let notice = ServerMessage::ServerNotice(texts::admin_fights_open_notice().into());
                vec![self.tell_everyone(notice, world), line(0, texts::admin_restart_cancelled())]
            }
            (false, false) => vec![line(0, texts::admin_restart_none())],
        }
    }

    /// `FREEZE [name]`: turns the movement block of the character on or off.
    fn console_freeze(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let target = match words.get(1) {
            Some(name) => world.characters.named(name).map(|c| c.id),
            None => self.selected,
        };
        let Some(target) = target else {
            return vec![line(0, texts::admin_character_missing())];
        };
        let on = world.presence.moderation.toggle(target, Mark::Frozen);
        vec![line(0, texts::admin_frozen(on))]
    }

    /// `NOAGRO <name>`: the character cannot be attacked, or can again.
    fn console_no_aggro(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((target, name)) = words.get(1).and_then(|n| world.characters.named(n)).map(|c| (c.id, c.name.clone()))
        else {
            return vec![line(0, texts::admin_character_missing())];
        };
        let protected = world.presence.moderation.toggle(target, Mark::NoAggro);
        vec![line(0, &texts::admin_aggro(&name, !protected))]
    }

    /// `BLOCKFIGHT`, `BLOCKMAP` and `BLOCKTRADE` with 1 (block) or 0 (free); the players hear of the fights.
    fn console_block(&mut self, words: &[&str], block: Block, world: &mut World) -> Vec<ServerMessage> {
        let on = match words.get(1).and_then(|w| w.parse::<i16>().ok()) {
            Some(1) => true,
            Some(0) => false,
            _ => return vec![line(0, texts::admin_no_information())],
        };
        world.presence.moderation.set_block(block, on);
        let said = match (block, on) {
            (Block::Fights, true) => texts::admin_fights_blocked(),
            (Block::Fights, false) => texts::admin_fights_unblocked(),
            (Block::Maps, true) => texts::admin_maps_blocked(),
            (Block::Maps, false) => texts::admin_maps_unblocked(),
            (Block::Trades, true) => texts::admin_trades_blocked(),
            (Block::Trades, false) => texts::admin_trades_unblocked(),
        };
        let mut out = Vec::new();
        if block == Block::Fights {
            let notice = if on { texts::admin_fights_blocked_notice() } else { texts::admin_fights_open_notice() };
            out.push(self.tell_everyone(ServerMessage::ServerNotice(notice.into()), world));
        }
        out.push(line(0, said));
        out
    }

    /// `SPELLPOINT <n> [name]` and `CAPITAL <n> [name]`: adds points (a negative number takes them, down to none).
    fn console_points(&mut self, words: &[&str], capital: bool, world: &mut World) -> Vec<ServerMessage> {
        let Some(points) = words.get(1).and_then(|w| w.parse::<i64>().ok()).filter(|p| *p != -1) else {
            return vec![line(0, texts::admin_invalid_value())];
        };
        let Some((target, name)) = self.named_or_self(words.get(2), world) else {
            return vec![line(0, texts::admin_character_not_found())];
        };
        let Some(c) = world.characters.get_mut(target) else { return Vec::new() };
        let field = if capital { &mut c.capital } else { &mut c.spell_points };
        *field = (i64::from(*field) + points).clamp(0, i64::from(u32::MAX)) as u32;
        crate::persist::save(world);
        let mut out = Vec::new();
        self.sheet_for(target, world, &mut out);
        out.push(line(
            0,
            &if capital {
                texts::admin_capital_added(points, &name)
            } else {
                texts::admin_spell_points_added(points, &name)
            },
        ));
        out
    }

    /// `DELINVENTORY <name>`: deletes every object the character carries.
    fn console_del_inventory(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((target, owner)) =
            words.get(1).and_then(|n| world.characters.named(n)).map(|c| (c.id, c.name.clone()))
        else {
            return vec![line(0, texts::admin_character_not_found())];
        };
        let items = world.inventories.of(&owner);
        let mut out = Vec::new();
        for item in &items {
            world.inventories.take(&owner, item.id, item.quantity);
            let removed = ServerMessage::ItemRemoved(item.id);
            if Some(target) == self.selected {
                out.push(removed);
            } else {
                world.presence.send_to_player(target, removed);
            }
        }
        crate::persist::save(world);
        self.sheet_for(target, world, &mut out);
        out.push(line(0, &texts::admin_inventory_cleared(items.len(), &owner)));
        out
    }

    /// `SENDTO <name> <packet>`: a raw packet to one player.
    fn console_send_to(&mut self, text: &str, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((conn, _, name)) = words.get(1).and_then(|n| Self::playing_named(world, n)) else {
            return vec![line(0, texts::admin_character_not_found())];
        };
        let packet = after_words(text, words, 2);
        if packet.is_empty() {
            return Vec::new();
        }
        let said = line(0, &texts::admin_packet_sent_to(&packet, &name));
        let message = ServerMessage::Unknown(packet);
        if Some(conn) == self.link {
            return vec![message, said];
        }
        world.presence.send_to(conn, message);
        vec![said]
    }

    /// `SENDTOMAP <packet>`: a raw packet to everyone on the map of the speaker.
    fn console_send_to_map(&mut self, text: &str, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let packet = after_words(text, words, 1);
        let Some((map, _)) = self.place.filter(|_| !packet.is_empty()) else { return Vec::new() };
        let message = ServerMessage::Unknown(packet.clone());
        world.presence.send_to_map(map, self.link, message.clone());
        vec![message, line(0, &texts::admin_packet_sent(&packet))]
    }

    /// `SHOWRIGHTGROUPE <group> [part]`: the commands of a group.
    fn console_show_rights(&self, words: &[&str]) -> Vec<ServerMessage> {
        let group = words.get(1).and_then(|w| w.parse::<i32>().ok()).filter(|n| *n > 0).and_then(commands::group);
        let Some(group) = group else {
            return vec![line(0, texts::admin_group_invalid())];
        };
        let part = words.get(2).map(|p| p.to_uppercase());
        let mut out = vec![line(0, &texts::admin_group_commands(group.name, part.is_some()))];
        for c in group.commands() {
            if part.as_deref().is_some_and(|p| !c.name.contains(p)) {
                continue;
            }
            let args = if c.args.is_empty() { String::new() } else { format!(" + {}", c.args) };
            out.push(line(0, &format!("<u>{}{args}</u> - {}", c.name, c.desc)));
        }
        out
    }

    /// `WALKFAST` and `MPTOTP`: a marker of the speaker, turned on or off.
    fn console_toggle_self(
        &mut self,
        mark: Mark,
        say: fn(bool) -> &'static str,
        world: &mut World,
    ) -> Vec<ServerMessage> {
        let Some(me) = self.selected else { return Vec::new() };
        let on = world.presence.moderation.toggle(me, mark);
        vec![line(0, say(on))]
    }
}

#[cfg(test)]
pub(in crate::session) mod tests {
    use super::*;
    use crate::moderation::Restart;
    use crate::session::test_support::*;
    use std::sync::mpsc::Receiver;

    pub(in crate::session) fn texts_of(reply: &Reply) -> Vec<String> {
        reply
            .messages
            .iter()
            .filter_map(|m| match m {
                ServerMessage::AdminOutput { rest, .. } => rest.strip_prefix("|12||").map(str::to_owned),
                _ => None,
            })
            .collect()
    }

    /// Bow (1, group `group`) on connection 1 and Belle (2, no group) on connection 2, whose messages arrive in the receiver.
    pub(in crate::session) fn pair(group: i32) -> (Realm, Session, Session, Receiver<ServerMessage>) {
        let (mut realm, _grid, _from, _group) = three_heroes();
        realm.characters.get_mut(CharacterId(1)).unwrap().group = group;
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut admin = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut admin, "GI");
        let mut other = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut other, "GI");
        (realm, admin, other, rx2)
    }

    pub(in crate::session) fn said(realm: &mut Realm, s: &mut Session, line: &str) -> Vec<String> {
        texts_of(&realm.handle(s, &format!("BA{line}")))
    }

    pub(in crate::session) fn received(rx: &Receiver<ServerMessage>) -> Vec<ServerMessage> {
        rx.try_iter().collect()
    }

    /// The jail map is in the index, with the grid of the map where the characters stand.
    fn with_jail(realm: &mut Realm, grid: &retro_game::grid::Grid) -> u32 {
        let map = realm.start.0;
        let mut index = MapIndex::with(&[(map, "synthetic", "ab"), (JAIL_MAP, "synthetic", "cd")]);
        index.set_grid(map, grid.clone());
        index.set_grid(JAIL_MAP, grid.clone());
        realm.maps = index;
        map
    }

    #[test]
    fn who_lists_the_players_in_the_game() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let lines = said(&mut realm, &mut admin, "WHO");
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[0].contains("Lista dos jogadores em linha"));
        assert!(lines.iter().any(|l| l.starts_with("Belle (2) classe 2 M 5 mapa ")), "{lines:?}");
    }

    #[test]
    fn whoall_lists_everyone_without_a_limit() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "WHOALL").len(), 3);
    }

    #[test]
    fn whofight_lists_only_the_players_in_a_fight() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "WHOFIGHT")[1], "Nenhum jogador em luta.");
        realm.presence.join_fight(2, 2);
        let lines = said(&mut realm, &mut admin, "WHOFIGHT");
        assert_eq!(lines.len(), 2);
        assert!(lines[1].starts_with("Belle (2)") && lines[1].ends_with(" Luta"), "{lines:?}");
    }

    #[test]
    fn whois_shows_the_characters_of_the_account() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let lines = said(&mut realm, &mut admin, "WHOIS belle");
        assert!(lines[0].contains("Belle") && lines[0].contains("conta"));
        assert!(lines[1].contains("Bow:Administrateur") && lines[1].contains("Chris"), "{lines:?}");
        assert_eq!(said(&mut realm, &mut admin, "WHOIS Nobody"), vec!["O personagem não existe."]);
    }

    #[test]
    fn mapinfo_counts_the_players_of_the_map() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let map = admin.place.unwrap().0;
        let lines = said(&mut realm, &mut admin, "MAPINFO");
        assert!(lines[0].contains(&format!("Mapa {map}: 2 jogador(es)")), "{lines:?}");
    }

    #[test]
    fn etatserver_sets_the_state_of_the_server() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(realm.presence.moderation.state(), 1);
        assert_eq!(said(&mut realm, &mut admin, "ETATSERVER 3"), vec!["Você mudou o estado do servidor para 3."]);
        assert_eq!(realm.presence.moderation.state(), 3);
    }

    #[test]
    fn showitem_lists_what_the_character_carries_and_its_kamas() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let id = realm.inventories.give("Belle", 7000, 2, "");
        realm.characters.get_mut(CharacterId(2)).unwrap().kamas = 40;
        let lines = said(&mut realm, &mut admin, "SHOWITEM Belle");
        assert!(lines.iter().any(|l| *l == format!("{id} || modelo 7000 || 2")), "{lines:?}");
        assert!(lines.last().unwrap().contains("40 kamas"));
        assert_eq!(said(&mut realm, &mut admin, "SHOWITEM Nobody"), vec!["O personagem não foi encontrado."]);
    }

    #[test]
    fn showbank_lists_the_bank_items_and_kamas_of_the_account() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        realm.inventories.give(&crate::bank::owner("conta"), 7001, 3, "");
        realm.banks.lock().unwrap().set("conta", 55);
        let lines = said(&mut realm, &mut admin, "SHOWBANK Belle");
        assert!(lines.iter().any(|l| l.ends_with("|| modelo 7001 || 3")), "{lines:?}");
        assert!(lines.last().unwrap().contains("55 kamas no banco"));
    }

    /// The pair with the jail map known; the admin stands where `Belle` stands.
    fn jail_pair() -> (Realm, Session, Session, Receiver<ServerMessage>, u32) {
        let (mut realm, mut admin, other, rx) = pair(2);
        let grid = admin.grid.clone().unwrap();
        let map = with_jail(&mut realm, &grid);
        let _ = &mut admin;
        (realm, admin, other, rx, map)
    }

    #[test]
    fn jail_sends_a_player_to_the_jail_but_never_a_staff_member() {
        let (mut realm, mut admin, mut other, _rx, _map) = jail_pair();
        assert_eq!(
            said(&mut realm, &mut admin, "JAIL bow"),
            vec!["É proibido prender um personagem que tem direitos de administração."]
        );
        assert_eq!(said(&mut realm, &mut admin, "JAIL belle"), vec!["O jogador Belle foi teleportado e preso."]);
        other.orders_tick(&mut world_of(&mut realm));
        let (map, cell) = other.place.unwrap();
        assert_eq!(map, JAIL_MAP);
        assert!(JAIL_CELLS.contains(&cell));
    }

    #[test]
    fn jail_without_the_jail_map_says_so() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "JAIL belle"), vec!["O mapa ou a célula da prisão é inválido."]);
    }

    #[test]
    fn unjail_takes_a_jailed_player_to_the_save_point() {
        let (mut realm, mut admin, mut other, _rx, map) = jail_pair();
        assert_eq!(said(&mut realm, &mut admin, "UNJAIL belle"), vec!["O jogador Belle não está preso."]);
        said(&mut realm, &mut admin, "JAIL belle");
        other.orders_tick(&mut world_of(&mut realm));
        realm.handle(&mut other, "GI");
        assert_eq!(
            said(&mut realm, &mut admin, "UNJAIL belle"),
            vec!["O jogador Belle foi teleportado ao ponto de salvamento."]
        );
        other.orders_tick(&mut world_of(&mut realm));
        assert_eq!(other.place.unwrap().0, map);
    }

    #[test]
    fn ban_bans_the_account_and_sends_its_player_away() {
        let (mut realm, mut admin, mut other, _rx) = pair(2);
        let lines = said(&mut realm, &mut admin, "BAN belle 2");
        assert_eq!(lines.last().unwrap(), "Você expulsou e baniu o jogador Belle (conta conta) por 2 dia(s).");
        assert!(realm.presence.moderation.is_banned("conta", 0));
        assert!(!realm.presence.moderation.is_banned("conta", 3 * 86_400));
        assert!(other.orders_waiting(&realm.presence));
        assert!(other.orders_tick(&mut world_of(&mut realm)).close);
        let without_days = said(&mut realm, &mut admin, "BAN belle");
        assert!(without_days[0].contains("sem prazo") && without_days.last().unwrap().contains("sem prazo"));
        // a banned account cannot choose a character any more
        let mut late = Session::linked(SERVER, 9);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut late, &format!("AT{ticket}"));
        assert!(realm.handle(&mut late, "AS2").close);
    }

    #[test]
    fn bans_are_written_to_the_store_and_read_back() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let store = std::sync::Arc::new(store::Store::in_memory().unwrap());
        realm.characters = std::mem::take(&mut realm.characters).attach(store.clone());
        said(&mut realm, &mut admin, "BAN belle 2");
        let rows = crate::persist::testing::reload(&store).bans;
        assert_eq!(rows, vec![("conta".to_owned(), Some(realm.now + 2 * 86_400))]);
        said(&mut realm, &mut admin, "UNBAN belle");
        assert!(crate::persist::testing::reload(&store).bans.is_empty());
    }

    #[test]
    fn banaccount_bans_the_account_by_name() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "BANACCOUNT nada"), vec!["A conta não foi encontrada."]);
        assert_eq!(said(&mut realm, &mut admin, "BANACCOUNT conta"), vec!["Você baniu a conta conta."]);
        assert!(realm.presence.moderation.is_banned("conta", u64::MAX - 1));
    }

    #[test]
    fn banbyid_bans_the_account_of_the_character_number() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "BANBYID 0"), vec!["É preciso dar o número do personagem."]);
        said(&mut realm, &mut admin, "BANBYID 2");
        assert!(realm.presence.moderation.is_banned("conta", 1));
    }

    #[test]
    fn unban_lifts_the_ban() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        said(&mut realm, &mut admin, "BANACCOUNT conta");
        assert_eq!(said(&mut realm, &mut admin, "UNBAN belle"), vec!["Você desbaniu Belle."]);
        assert!(!realm.presence.moderation.is_banned("conta", 1));
    }

    #[test]
    fn kickall_sends_away_everyone_without_a_group() {
        let (mut realm, mut admin, mut other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "KICKALL"), vec!["Todos serão expulsos."]);
        assert!(!admin.orders_waiting(&realm.presence));
        let reply = other.orders_tick(&mut world_of(&mut realm));
        assert!(reply.close);
        assert_eq!(reply.messages, vec![ServerMessage::Unknown("M04".into())]);
    }

    #[test]
    fn res_brings_back_a_character_dead_by_energy_or_fills_the_life() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        realm.characters.set_energy(CharacterId(2), energy::DEAD);
        assert_eq!(said(&mut realm, &mut admin, "RES belle"), vec!["O jogador 'Belle' foi ressuscitado."]);
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().energy, 1000);
        assert!(received(&rx).iter().any(|m| matches!(m, ServerMessage::Stats(_))));
        realm.characters.set_life(CharacterId(1), 1);
        said(&mut realm, &mut admin, "RES");
        assert!(realm.characters.get(CharacterId(1)).unwrap().life.unwrap() > 1);
        realm.presence.join_fight(2, 2);
        assert_eq!(said(&mut realm, &mut admin, "RES belle"), vec!["O personagem está em luta."]);
    }

    #[test]
    fn shutdown_schedules_blocks_the_fights_and_cancels() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "SHUTDOWN 0"), vec!["Nenhum reinício está programado."]);
        let reply = realm.handle(&mut admin, "BASHUTDOWN 1 10");
        assert_eq!(texts_of(&reply), vec!["Reinício programado."]);
        assert!(reply.messages.contains(&info("115", "10 minutos")));
        assert!(realm.presence.moderation.blocked(Block::Fights));
        assert_eq!(realm.presence.moderation.restart_due(0), Restart::At(600));
        assert!(received(&rx).contains(&info("115", "10 minutos")));
        assert_eq!(said(&mut realm, &mut admin, "SHUTDOWN 1 5"), vec!["Um reinício já está programado."]);
        assert_eq!(said(&mut realm, &mut admin, "SHUTDOWN 0"), vec!["Reinício cancelado."]);
        assert!(!realm.presence.moderation.blocked(Block::Fights));
        assert_eq!(realm.presence.moderation.restart_due(10_000), Restart::None);
    }

    #[test]
    fn exit_asks_the_server_to_close_now() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "EXIT"), vec!["O reinício começou."]);
        assert_eq!(realm.presence.moderation.restart_due(0), Restart::Now);
    }

    #[test]
    fn freeze_blocks_and_frees_a_player() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "FREEZE belle"), vec!["O jogador está bloqueado."]);
        assert!(realm.presence.moderation.has(CharacterId(2), Mark::Frozen));
        assert_eq!(said(&mut realm, &mut admin, "FREEZE belle"), vec!["O jogador não está mais bloqueado."]);
        assert_eq!(said(&mut realm, &mut admin, "FREEZE Nobody"), vec!["O personagem não existe."]);
    }

    #[test]
    fn noagro_protects_and_exposes_a_player() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "NOAGRO belle"), vec!["Belle não pode mais ser agredido."]);
        assert_eq!(said(&mut realm, &mut admin, "NOAGRO belle"), vec!["Belle pode ser agredido agora."]);
    }

    #[test]
    fn blockfight_blocks_the_fights_and_tells_the_players() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "BLOCKFIGHT 2"), vec!["Nenhuma informação."]);
        assert_eq!(said(&mut realm, &mut admin, "BLOCKFIGHT 1"), vec!["Os combates foram bloqueados."]);
        assert!(realm.presence.moderation.blocked(Block::Fights));
        assert!(matches!(received(&rx)[0], ServerMessage::ServerNotice(_)));
        assert_eq!(said(&mut realm, &mut admin, "BLOCKFIGHT 0"), vec!["Os combates foram desbloqueados."]);
        assert!(!realm.presence.moderation.blocked(Block::Fights));
    }

    #[test]
    fn blockmap_blocks_and_frees_the_maps() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "BLOCKMAP 1"), vec!["Os mapas foram bloqueados."]);
        assert!(realm.presence.moderation.blocked(Block::Maps));
        assert_eq!(said(&mut realm, &mut admin, "BLOCKMAP 0"), vec!["Os mapas foram desbloqueados."]);
    }

    #[test]
    fn blocktrade_blocks_and_frees_the_trades() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "BLOCKTRADE 1"), vec!["Todas as trocas foram bloqueadas."]);
        assert!(realm.presence.moderation.blocked(Block::Trades));
        assert_eq!(said(&mut realm, &mut admin, "BLOCKTRADE 0"), vec!["As trocas foram desbloqueadas."]);
    }

    #[test]
    fn setmax_sets_the_player_limit() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "SETMAX x"), vec!["Valor inválido."]);
        assert_eq!(said(&mut realm, &mut admin, "SETMAX 150"), vec!["O máximo de jogadores foi fixado em 150."]);
        assert_eq!(realm.presence.moderation.max_players(), Some(150));
    }

    #[test]
    fn spellpoint_adds_spell_points_and_sends_the_sheet() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        let before = realm.characters.get(CharacterId(2)).unwrap().spell_points;
        assert_eq!(
            said(&mut realm, &mut admin, "SPELLPOINT 3 belle"),
            vec!["Você adicionou 3 ponto(s) de feitiço a Belle."]
        );
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().spell_points, before + 3);
        assert!(received(&rx).iter().any(|m| matches!(m, ServerMessage::Stats(_))));
        assert_eq!(said(&mut realm, &mut admin, "SPELLPOINT abc"), vec!["Valor inválido."]);
    }

    #[test]
    fn capital_adds_characteristic_points() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let before = realm.characters.get(CharacterId(1)).unwrap().capital;
        said(&mut realm, &mut admin, "CAPITAL 7");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().capital, before + 7);
        said(&mut realm, &mut admin, "CAPITAL -1000000");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().capital, 0);
    }

    #[test]
    fn delinventory_deletes_everything_the_character_carries() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        let a = realm.inventories.give("Belle", 7000, 2, "");
        realm.inventories.give("Belle", 7001, 1, "");
        let lines = said(&mut realm, &mut admin, "DELINVENTORY Belle");
        assert_eq!(lines, vec!["Você apagou 2 objeto(s) de Belle."]);
        assert!(realm.inventories.of("Belle").is_empty());
        assert!(received(&rx).contains(&ServerMessage::ItemRemoved(a)));
    }

    #[test]
    fn send_gives_the_speaker_a_raw_packet() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        let reply = realm.handle(&mut admin, "BASEND AbC|1");
        assert_eq!(reply.messages[0], ServerMessage::Unknown("AbC|1".into()));
        assert_eq!(texts_of(&reply), vec!["O pacote foi enviado: AbC|1"]);
    }

    #[test]
    fn sendto_gives_another_player_a_raw_packet() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "SENDTO belle XY 1"), vec!["O pacote foi enviado: XY 1 a Belle."]);
        assert_eq!(received(&rx), vec![ServerMessage::Unknown("XY 1".into())]);
    }

    #[test]
    fn sendtomap_reaches_the_others_on_the_map() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "SENDTOMAP Zz"), vec!["O pacote foi enviado: Zz"]);
        assert_eq!(received(&rx), vec![ServerMessage::Unknown("Zz".into())]);
    }

    #[test]
    fn showrightgroupe_lists_the_commands_of_a_group() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "SHOWRIGHTGROUPE 9"), vec!["O grupo é inválido."]);
        let lines = said(&mut realm, &mut admin, "SHOWRIGHTGROUPE 3 sho");
        assert!(lines[0].contains("Community Manager") && lines[0].contains("encontrados"));
        assert_eq!(lines.len(), 5, "the heading, SHOWITEM, SHOWBANK, SHOWPOINTS and SHOWSTORE: {lines:?}");
    }

    #[test]
    fn jobleft_drops_the_craft_that_waits() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        admin.craft_due = Some(5);
        assert_eq!(said(&mut realm, &mut admin, "JOBLEFT"), vec!["A ação de ofício foi cancelada."]);
        assert_eq!(admin.craft_due, None);
    }

    #[test]
    fn walkfast_turns_the_instant_walk_on_and_off() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "WALKFAST"), vec!["A marcha instantânea foi ativada."]);
        assert!(realm.presence.moderation.has(CharacterId(1), Mark::WalkFast));
        assert_eq!(said(&mut realm, &mut admin, "WALKFAST"), vec!["A marcha instantânea foi desativada."]);
    }

    #[test]
    fn mptotp_turns_the_message_teleport_on_and_off() {
        let (mut realm, mut admin, _other, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "MPTOTP"), vec!["Você ativou o MP para TP."]);
        assert!(realm.presence.moderation.has(CharacterId(1), Mark::MessageToTeleport));
        assert_eq!(said(&mut realm, &mut admin, "MPTOTP"), vec!["Você desativou o MP para TP."]);
    }
}
