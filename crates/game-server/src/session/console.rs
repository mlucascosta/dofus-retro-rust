//! The administration console (`BA<line>`) and the dot commands of the chat (spec 51). The pure parts (groups, the
//! catalogue, the reading of a dot line) are in `crate::commands`; here the session runs their effects.

use super::*;
use crate::commands::{self, Order, PlayerCommand};

pub(super) fn notice(text: &str) -> ServerMessage {
    ServerMessage::ServerNotice(format!("<font color='#B9121B'>{text}</font>"))
}

pub(super) fn line(kind: u8, text: &str) -> ServerMessage {
    ServerMessage::AdminOutput { kind, rest: format!("|12||{text}") }
}

/// A number from 0 to `n - 1` drawn from the server clock (a fixed mixer: the same clock gives the same number).
pub(super) fn pick(clock_ms: u64, salt: i64, n: usize) -> usize {
    let mut z = clock_ms.wrapping_add(salt as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) % n as u64) as usize
}

impl Session {
    /// Moves the character to `cell` of `map` (a map change: the client asks for the content again).
    pub(super) fn teleport_self(&mut self, map: u32, cell: i32, world: &mut World) -> Vec<ServerMessage> {
        let Some(id) = self.selected else { return Vec::new() };
        self.change_map(id, Exit { map, cell, side: None }, world).messages
    }

    /// Runs the orders other sessions left for this one (see `Presence::give_order`).
    pub fn orders_tick(&mut self, world: &mut World) -> Reply {
        let Some(conn) = self.link else { return Reply::default() };
        let mut reply = Reply::default();
        for order in world.presence.take_orders(conn) {
            match order {
                Order::Teleport { map, cell } if self.fight.is_none() => {
                    reply.messages.extend(self.teleport_self(map, cell, world));
                }
                Order::Teleport { .. } => {}
                Order::JoinFight { target, due_ms } => {
                    if world.clock_ms < due_ms {
                        if let Some(conn) = self.link {
                            world.presence.give_order(conn, Order::JoinFight { target, due_ms });
                        }
                    } else if self.fight.is_none() {
                        reply.messages.extend(self.join_fight(target, world).messages);
                    }
                }
                Order::Kick { notice } => {
                    // the game shows the text as an `M` message (info text 18)
                    reply.messages.push(ServerMessage::Unknown(notice));
                    reply.close = true;
                }
            }
        }
        reply
    }

    /// True when orders wait for this session.
    pub fn orders_waiting(&self, world_presence: &Presence) -> bool {
        self.link.is_some_and(|conn| world_presence.has_orders(conn))
    }

    /// `BA<line>`: the console. Without a group the connection is closed; a command the group lacks is refused.
    pub(super) fn console(&mut self, text: &str, world: &mut World) -> Reply {
        let Some(me) = self.selected.and_then(|id| world.characters.get(id)) else {
            return Reply::default();
        };
        let Some(group) = commands::group(me.group) else {
            return Reply { messages: vec![], close: true };
        };
        eprintln!("game-server: console: {} > {} > {text}", me.account, me.name);
        let words: Vec<&str> = text.split(' ').collect();
        let name = words[0];
        if !group.allows(name) {
            return Reply { messages: vec![line(0, "Invalid command!")], close: false };
        }
        let messages = match name.to_uppercase().as_str() {
            "HELP" => commands::help_lines(group, words.get(1).copied().filter(|_| words.len() == 2))
                .iter()
                .map(|l| line(0, l))
                .collect(),
            "INFOS" => self.console_infos(world),
            "SAVE" => {
                crate::persist::save(world);
                vec![line(0, "Save started!")]
            }
            "TP" => self.console_tp(&words, world),
            "GON" | "GONAME" | "JOIN" => self.console_goto(&words, world),
            "NGO" => self.console_ngo(&words, world),
            "DEBUG" => self.console_debug(&words, world),
            "KICK" => self.console_kick(text, &words, world),
            "MUTE" => self.console_mute(&words, world),
            "UNMUTE" => self.console_unmute(&words, world),
            "MUTEMAP" => self.console_mute_map(world),
            "KAMAS" => self.console_kamas(&words, world),
            "LEVEL" => self.console_level(&words, world),
            "ITEM" => self.console_item(&words, world),
            "SETGROUPE" => self.console_set_group(&words, world),
            "ANAME" => self.console_aname(text, world),
            "STARTFIGHT" => self.console_start_fight(world),
            "INCARNAM" => self.console_go_to(commands::INCARNAM, "Incarnam", world),
            "ASTRUB" => self.console_go_to(commands::ASTRUB_CONSOLE, "Astrub", world),
            "A" => self.console_server_message(text, world),
            "ENERGIE" => self.console_energy(&words, world),
            "LIFE" => self.console_life(&words, world),
            "ALIGN" => self.console_align(&words, world),
            "ADDHONOR" => self.console_honor(&words, true, world),
            "HONOR" => self.console_honor(&words, false, world),
            other => self
                .console_admin(other, text, &words, world)
                .or_else(|| self.console_lot2(other, &words, world))
                .or_else(|| self.console_lot3(other, &words, world))
                .or_else(|| self.console_lot4(other, &words, world))
                .unwrap_or_default(),
        };
        Reply { messages, close: false }
    }

    fn console_infos(&self, world: &World) -> Vec<ServerMessage> {
        let online = world.presence.playing().len();
        let text = format!(
            "\n<u><b>Global information of the server:</b></u>\n\n<u>Uptime:</u> {}.\nOnline players: {online}\n",
            commands::uptime_text(commands::uptime_secs())
        );
        vec![line(0, &text)]
    }

    /// The character called `name` that is in the game: connection, number and name.
    pub(super) fn playing_named(world: &World, name: &str) -> Option<(ConnId, CharacterId, String)> {
        world.presence.find_playing(name)
    }

    /// `TP <map> <cell> [name]`.
    fn console_tp(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let map = words.get(1).and_then(|w| w.parse::<i16>().ok()).map(i32::from).unwrap_or(-1);
        let cell = words.get(2).and_then(|w| w.parse::<i32>().ok()).unwrap_or(-1);
        let grid = u32::try_from(map).ok().and_then(|m| world.maps.get(m).map(|_| m)).and_then(|m| world.maps.grid(m));
        let Some(grid) = grid.filter(|_| map != -1) else {
            return vec![line(0, "Invalid map id.")];
        };
        if cell == -1 || grid.cell(cell).is_none() {
            return vec![line(0, "Invalid cell id.")];
        }
        let map = map as u32;
        let Some(name) = words.get(3) else {
            let mut out = self.teleport_self(map, cell, world);
            out.push(line(0, "You were teleported."));
            return out;
        };
        let Some((conn, target, target_name)) = Self::playing_named(world, name) else {
            return vec![line(0, "The character was not found or is in a fight.")];
        };
        if world.presence.fight_conn(target.0).is_some() {
            return vec![line(0, "The character was not found or is in a fight.")];
        }
        if Some(conn) == self.link {
            let mut out = self.teleport_self(map, cell, world);
            out.push(line(0, &format!("The player {target_name} was teleported.")));
            return out;
        }
        world.presence.give_order(conn, Order::Teleport { map, cell });
        vec![line(0, &format!("The player {target_name} was teleported."))]
    }

    /// `GON <destination> [who]`: `who` (or the speaker) goes to the map and cell of the destination.
    fn console_goto(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(destination) = words.get(1).and_then(|n| Self::playing_named(world, n)) else {
            return vec![line(0, "The destination character does not exist.")];
        };
        let place = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&destination.1).copied();
        let Some((map, cell)) = place else {
            return vec![line(0, "The destination character does not exist.")];
        };
        let who = match words.get(2) {
            None => None,
            Some(name) => match Self::playing_named(world, name) {
                None => return vec![line(0, "The character to teleport was not found.")],
                Some(found) if world.presence.fight_conn(found.1 .0).is_some() => {
                    return vec![line(0, "The character to teleport is in a fight.")];
                }
                found => found,
            },
        };
        match who {
            Some((conn, _, name)) if Some(conn) != self.link => {
                world.presence.give_order(conn, Order::Teleport { map, cell });
                vec![line(0, &format!("The player {name} was teleported to {}.", destination.2))]
            }
            _ => {
                let mut out = self.teleport_self(map, cell, world);
                let me =
                    self.selected.and_then(|id| world.characters.get(id)).map(|c| c.name.clone()).unwrap_or_default();
                out.push(line(0, &format!("The player {me} was teleported to {}.", destination.2)));
                out
            }
        }
    }

    /// The target of a command: the character called `name` that is in the game, else the speaker (the game falls back
    /// to the speaker). Returns its number and name.
    pub(super) fn target_or_self(&self, name: Option<&&str>, world: &World) -> Option<(CharacterId, String)> {
        let found = name.and_then(|n| Self::playing_named(world, n)).map(|(_, id, name)| (id, name));
        found.or_else(|| {
            let id = self.selected?;
            world.characters.get(id).map(|c| (id, c.name.clone()))
        })
    }

    /// The character named in the command, or the speaker when no name is given; None for a name nobody plays.
    pub(super) fn named_or_self(&self, name: Option<&&str>, world: &World) -> Option<(CharacterId, String)> {
        match name {
            Some(name) => Self::playing_named(world, name).map(|(_, id, name)| (id, name)),
            None => {
                let id = self.selected?;
                world.characters.get(id).map(|c| (id, c.name.clone()))
            }
        }
    }

    /// Tells `target` its new sheet: in the reply when it is the speaker, else through the presence.
    pub(super) fn sheet_for(&self, target: CharacterId, world: &mut World, out: &mut Vec<ServerMessage>) {
        super::party::party_refresh(world, target);
        let Some(c) = world.characters.get(target) else { return };
        let sheet = ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items)));
        if Some(target) == self.selected {
            out.push(sheet);
        } else {
            world.presence.send_to_player(target, sheet);
        }
    }

    /// `NGO <who> [destination]`: `who` goes to the destination (or to the speaker).
    fn console_ngo(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((conn, who, who_name)) = words.get(1).and_then(|n| Self::playing_named(world, n)) else {
            return vec![line(0, "The character to teleport does not exist.")];
        };
        if world.presence.fight_conn(who.0).is_some() {
            return vec![line(0, "The character to teleport is in a fight.")];
        }
        let destination = match words.get(2) {
            None => self
                .selected
                .and_then(|id| world.characters.get(id))
                .map(|c| (self.link.unwrap_or(0), c.id, c.name.clone())),
            Some(name) => match Self::playing_named(world, name) {
                Some(found) => Some(found),
                None => return vec![line(0, "The destination character was not found.")],
            },
        };
        let Some((_, dest_id, dest_name)) = destination else { return Vec::new() };
        let place = world.places.lock().unwrap_or_else(|p| p.into_inner()).get(&dest_id).copied();
        let Some((map, cell)) = place else {
            return vec![line(0, &format!("The player {dest_name} is not online."))];
        };
        let said = line(0, &format!("The player {who_name} was teleported to {dest_name}."));
        if Some(conn) == self.link {
            let mut out = self.teleport_self(map, cell, world);
            out.push(said);
            return out;
        }
        world.presence.give_order(conn, Order::Teleport { map, cell });
        vec![said]
    }

    /// `DEBUG <who>`: `who` goes to the save point.
    fn console_debug(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(name) = words.get(1) else { return Vec::new() };
        let Some((conn, who, who_name)) = Self::playing_named(world, name) else {
            return vec![line(0, "The character was not found.")];
        };
        if world.presence.fight_conn(who.0).is_some() {
            return vec![line(0, "The target is in a fight.")];
        }
        let Some((map, cell)) = world.characters.save_point_or(who, world.start_of(who)) else { return Vec::new() };
        let said = line(0, &format!("The player {who_name} was teleported to the save point."));
        if Some(conn) == self.link {
            let mut out = self.teleport_self(map, cell, world);
            out.push(said);
            return out;
        }
        world.presence.give_order(conn, Order::Teleport { map, cell });
        vec![said]
    }

    /// `KICK <name> [reason]`.
    fn console_kick(&mut self, text: &str, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(name) = words.get(1) else {
            return vec![line(1, "You need to give the name of the player!")];
        };
        let Some((conn, _, _)) = Self::playing_named(world, name) else {
            return vec![line(1, "The name of the player is invalid or non-existent!")];
        };
        let me = self.selected.and_then(|id| world.characters.get(id)).map(|c| c.name.clone()).unwrap_or_default();
        let reason = text.get(words[0].len() + name.len() + 1..).unwrap_or("");
        let notice = if reason.is_empty() { format!("M018|{me};") } else { format!("M018|{me};<br>{reason}") };
        if Some(conn) == self.link {
            return vec![ServerMessage::Unknown(notice), line(2, "The player have been kicked successfully.")];
        }
        world.presence.give_order(conn, Order::Kick { notice });
        vec![line(2, "The player have been kicked successfully.")]
    }

    /// `MUTE <name> <minutes>`: silences the account of the character for that long (spec 41 §4f).
    fn console_mute(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(name) = words.get(1) else {
            return vec![line(1, "You need to give the name of the player!")];
        };
        let Some((_, target, _)) = Self::playing_named(world, name) else {
            return vec![line(1, "The name of the player is invalid or non-existent!")];
        };
        let Some(minutes) = words.get(2).and_then(|w| w.parse::<u64>().ok()).filter(|m| *m > 0) else {
            return vec![line(1, "Invalid time.")];
        };
        let account = world.characters.get(target).map(|c| c.account.clone()).unwrap_or_default();
        world.presence.chat.silence(&account, world.now + minutes * 60);
        vec![line(2, &format!("You silenced {name} for {minutes} minute(s)."))]
    }

    /// `UNMUTE <name>`: lifts the silence of the account of the character.
    fn console_unmute(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(name) = words.get(1) else {
            return vec![line(1, "You need to give the name of the player!")];
        };
        let Some((_, target, _)) = Self::playing_named(world, name) else {
            return vec![line(1, "The name of the player is invalid or non-existent!")];
        };
        let account = world.characters.get(target).map(|c| c.account.clone()).unwrap_or_default();
        world.presence.chat.unsilence(&account);
        vec![line(2, &format!("{name} can speak again."))]
    }

    /// `MUTEMAP`: silences or frees the map of the staff member (the staff still speak there).
    fn console_mute_map(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some((map, _)) = self.place else {
            return Vec::new();
        };
        let on = !world.presence.chat.map_is_silenced(map);
        world.presence.chat.silence_map(map, on);
        vec![line(2, if on { "The map is silenced." } else { "The map can speak again." })]
    }

    /// `KAMAS <amount> [name]`.
    fn console_kamas(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(count) = words.get(1).and_then(|w| w.parse::<i32>().ok()) else {
            return vec![line(0, "Invalid value.")];
        };
        if count == 0 {
            return vec![line(0, "Useless value.")];
        }
        let Some((target, name)) = self.target_or_self(words.get(2).filter(|_| words.len() == 3), world) else {
            return Vec::new();
        };
        let Some(c) = world.characters.get_mut(target) else { return Vec::new() };
        c.kamas = commands::kamas_after(c.kamas, i64::from(count));
        crate::persist::save(world);
        let mut out = Vec::new();
        self.sheet_for(target, world, &mut out);
        let verb = if count < 0 { "removed" } else { "added" };
        out.push(line(0, &format!("You {verb} {} kamas to {name}.", count.unsigned_abs())));
        out
    }

    /// `LEVEL <level> [name]`: only raises.
    fn console_level(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(count) = words.get(1).and_then(|w| w.parse::<i32>().ok()) else {
            return vec![line(0, "You've send an invalid level.")];
        };
        let count = count.clamp(1, crate::experience::MAX_LEVEL as i32) as u32;
        let Some((target, name)) = self.target_or_self(words.get(2).filter(|_| words.len() == 3), world) else {
            return Vec::new();
        };
        let floor = world.levels.floor_xp(count);
        let has_table = !world.levels.is_empty();
        let Some(c) = world.characters.get_mut(target) else { return Vec::new() };
        let mut out = Vec::new();
        let raised = c.level < count;
        let before = c.level;
        if raised {
            c.level = count;
            c.xp = has_table.then_some(floor);
            c.life = None;
            // the reference raises one level at a time, and each one pays its characteristic and spell points
            c.grant_level_points(before);
        }
        if raised {
            crate::persist::save(world);
            let mut notices = vec![ServerMessage::LevelUp(count)];
            notices.extend(super::login::learned_on_level_up(world, target, before));
            for notice in notices {
                if Some(target) == self.selected {
                    out.push(notice);
                } else {
                    world.presence.send_to_player(target, notice);
                }
            }
        }
        out.push(line(2, &format!("You've fix the level of '{name}' to {count}.")));
        self.sheet_for(target, world, &mut out);
        out
    }

    /// `ITEM <model> [quantity] [jp]`: a new object in the bag of the speaker.
    fn console_item(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let model = words.get(1).and_then(|w| w.parse::<u32>().ok()).unwrap_or(0);
        let missing = || vec![line(0, &format!("The template {model} does not exist."))];
        if model == 0 || world.items.get(model).is_none() {
            return missing();
        }
        let quantity = if words.len() == 3 { words[2].parse::<i64>().unwrap_or(1).max(1) as u32 } else { 1 };
        let max = words.len() == 4 && words[3].eq_ignore_ascii_case("MAX");
        let Some(id) = self.selected else { return Vec::new() };
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else { return Vec::new() };
        let object = world.inventories.create(world.items, &owner, model, quantity, max, world.clock_ms);
        let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == object) else {
            return Vec::new();
        };
        crate::persist::save(world);
        let mut out = vec![ServerMessage::ItemsAdded(vec![item])];
        let max_text = if max { " with maximum stats" } else { "" };
        out.push(line(0, &format!("Item {model} created{max_text}.")));
        self.sheet_for(id, world, &mut out);
        if let Some(c) = world.characters.get(id) {
            out.push(pods_of(c, world.items, world.inventories));
        }
        out
    }

    /// `SETGROUPE <group> [name]`.
    fn console_set_group(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(number) = words.get(1).and_then(|w| w.parse::<i32>().ok()) else {
            return vec![line(1, "The group you've specified is invalid (it's a number).")];
        };
        let group = commands::group(number);
        if number != -1 && group.is_none() {
            let mut out = vec![line(1, "The group you've specified is invalid :")];
            out.extend(commands::groups().iter().map(|g| line(0, &format!("-> {} - {}", g.id, g.name))));
            return out;
        }
        let Some(name) = words.get(2) else {
            return vec![line(1, "No player specified, can't change anything.")];
        };
        let Some((_, target, target_name)) = Self::playing_named(world, name) else { return Vec::new() };
        let Some(c) = world.characters.get_mut(target) else { return Vec::new() };
        c.group = number;
        crate::persist::save(world);
        let (packet, said) = match group {
            Some(g) => {
                ("BAIO", format!("The player {target_name} has been assigned to group {} successfully.", g.name))
            }
            None => ("BAIC", format!("The player {target_name} has been removed from his admin group successfully.")),
        };
        let notice = ServerMessage::Unknown(packet.to_owned());
        let mut out = Vec::new();
        if Some(target) == self.selected {
            out.push(notice);
        } else {
            world.presence.send_to_player(target, notice);
        }
        out.push(line(2, &said));
        out
    }

    /// `ANAME <text>`: a message to everyone in the game, with the name and group of the speaker.
    fn console_aname(&mut self, text: &str, world: &mut World) -> Vec<ServerMessage> {
        let Some(suffix) = text.split_once(' ').map(|(_, rest)| rest) else { return Vec::new() };
        let Some(me) = self.selected.and_then(|id| world.characters.get(id)) else { return Vec::new() };
        let group = commands::group(me.group).map_or("", |g| g.name);
        let prefix = format!("<b><a href='asfunction:onHref,ShowPlayerPopupMenu,{0}'>[{group}] {0}</a></b>", me.name);
        let message = ServerMessage::Info {
            code: "116".into(),
            params: Some(format!("{prefix}~{}", commands::announcement_text(suffix))),
        };
        let mine = self.link;
        for (conn, ..) in world.presence.playing() {
            if Some(conn) != mine {
                world.presence.send_to(conn, message.clone());
            }
        }
        vec![message]
    }

    /// `STARTFIGHT`: the fight of the speaker starts now, whoever is not ready yet.
    fn console_start_fight(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some(fight) = self.fight.and_then(|id| world.fights.get_mut(id)) else {
            return vec![line(0, "You must be in a fight.")];
        };
        let heroes = fight.heroes.clone();
        let mut out = Vec::new();
        for hero in heroes {
            out.extend(fight.set_ready(hero, true));
        }
        if let (Some(grid), Some(fight)) = (self.grid.clone(), self.fight.and_then(|id| world.fights.get_mut(id))) {
            out.extend(fight.play_opening(&grid, &world.spells.table));
        }
        self.tell_others(&out, world);
        self.mark_turn(world);
        out.push(line(0, "The fight was started."));
        out
    }

    /// `INCARNAM` and `ASTRUB`: the speaker goes to a fixed place.
    fn console_go_to(&mut self, place: (u32, i32), name: &str, world: &mut World) -> Vec<ServerMessage> {
        let mut out = self.teleport_self(place.0, place.1, world);
        if !out.is_empty() {
            out.push(line(0, &format!("You were teleported to {name}.")));
        }
        out
    }

    /// `A <text>`: a message to everyone in the game under the name `Server`.
    fn console_server_message(&mut self, text: &str, world: &mut World) -> Vec<ServerMessage> {
        let Some(rest) = text.split_once(' ').map(|(_, rest)| rest) else {
            return vec![line(0, "Error: the message is missing.")];
        };
        let message = ServerMessage::Info { code: "116".into(), params: Some(format!("<b>Server</b>~{rest}")) };
        let mine = self.link;
        for (conn, ..) in world.presence.playing() {
            if Some(conn) != mine {
                world.presence.send_to(conn, message.clone());
            }
        }
        vec![message, line(0, "You sent a message to the whole server.")]
    }

    /// `ENERGIE <n> <name>`: adds energy, at most the maximum.
    fn console_energy(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let (Some(name), Some(add)) = (words.get(2), words.get(1).and_then(|w| w.parse::<i64>().ok())) else {
            return Vec::new();
        };
        let Some((_, target, target_name)) = Self::playing_named(world, name) else { return Vec::new() };
        let Some(c) = world.characters.get(target) else { return Vec::new() };
        let total = (c.energy + add).min(energy::MAX_ENERGY);
        if c.energy < 0 || total < 0 {
            return Vec::new();
        }
        world.characters.set_energy(target, total);
        crate::persist::save(world);
        let mut out = Vec::new();
        self.sheet_for(target, world, &mut out);
        out.push(line(0, &format!("You set the energy of {target_name} to {total}.")));
        out
    }

    /// `LIFE <percent> [name]`: life as a percentage of the maximum.
    fn console_life(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(percent) = words.get(1).and_then(|w| w.parse::<i32>().ok()) else {
            return vec![line(0, "Invalid value.")];
        };
        let percent = i64::from(percent.clamp(0, 100));
        let Some((target, name)) = self.target_or_self(words.get(2).filter(|_| words.len() == 3), world) else {
            return Vec::new();
        };
        let Some(c) = world.characters.get(target) else { return Vec::new() };
        let max_life = hero_of(c, &worn_bonus(c, world.inventories, world.items)).max_life;
        world.characters.set_life(target, max_life * percent / 100);
        crate::persist::save(world);
        let mut out = Vec::new();
        self.sheet_for(target, world, &mut out);
        out.push(line(0, &format!("You set the vitality of {name} to {percent}%.")));
        out
    }

    /// `ALIGN <side> [name]`: the character joins a side (1 Bonta, 2 Brakmar, 3 mercenary) or leaves it (0 or -1); honor and
    /// dishonor start again (spec 41 §28).
    fn console_align(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let side = words.get(1).and_then(|w| w.parse::<i32>().ok()).filter(|s| (-1..=3).contains(s));
        let Some(side) = side else {
            return vec![line(0, "Invalid value.")];
        };
        let Some((target, name)) = self.named_or_self(words.get(2), world) else {
            return vec![line(0, "The character was not found.")];
        };
        let mut out = Vec::new();
        self.change_side(target, side.max(0) as u8, world, &mut out);
        crate::persist::save(world);
        out.push(line(0, &format!("The alignment of {name} is now {}.", side.max(0))));
        out
    }

    /// `ADDHONOR <points> [name]` (mercenaries only, as the game has it) and `HONOR <points> [name]` (any aligned
    /// character): adds honor; a negative number takes it away.
    fn console_honor(&mut self, words: &[&str], mercenary_only: bool, world: &mut World) -> Vec<ServerMessage> {
        let points = words.get(1).and_then(|w| w.parse::<i64>().ok()).unwrap_or(0);
        let Some((target, name)) = self.named_or_self(words.get(2), world) else {
            return vec![line(0, "The character was not found.")];
        };
        let side = world.characters.get(target).map_or(0, |c| c.standing.side);
        if mercenary_only && side != crate::alignment::MERCENARY {
            return vec![line(0, "The player is not a mercenary: the action was cancelled.")];
        }
        if side == crate::alignment::NEUTRAL {
            return vec![line(0, "The player is neutral: the action was cancelled.")];
        }
        let mut out = Vec::new();
        self.change_honor(target, points.unsigned_abs().min(u64::from(u32::MAX)) as u32, points >= 0, world, &mut out);
        crate::persist::save(world);
        out.push(line(0, &format!("You added {points} honor points to {name}.")));
        out
    }

    /// A line of the chat that starts with a dot. `None` when it is speech.
    pub(super) fn dot_command(&mut self, text: &str, world: &mut World) -> Option<Reply> {
        let command = commands::player_command(text)?;
        let mut messages = Vec::new();
        let in_fight = self.fight.is_some();
        match command {
            PlayerCommand::Help | PlayerCommand::Unknown => messages.push(notice(commands::PLAYER_HELP)),
            PlayerCommand::Infos => {
                let online = world.presence.playing().len();
                let mut text = format!("Online since: {}.", commands::uptime_text(commands::uptime_secs()));
                if online > 0 {
                    text.push_str(&format!("\nPlayers online: {online}"));
                }
                messages.push(notice(&text));
            }
            PlayerCommand::Staff => {
                let mut text = String::from("List of the staff members connected:");
                let mut none = true;
                for (_, id, name, _) in world.presence.playing() {
                    let Some(group) = world.characters.get(id).and_then(|c| commands::group(c.group)) else {
                        continue;
                    };
                    text.push_str(&format!(
                        "\n- <b><a href='asfunction:onHref,ShowPlayerPopupMenu,{name}'>[{}] {name}</a></b>",
                        group.name
                    ));
                    none = false;
                }
                if none {
                    text = "There are no staff members connected.".into();
                }
                messages.push(notice(&text));
            }
            PlayerCommand::Deblo if !in_fight => messages.extend(self.deblo(world)),
            PlayerCommand::SavePos if !in_fight => {
                if let Some(id) = self.selected {
                    if let Some((map, cell)) = world.characters.save_point_or(id, world.start_of(id)) {
                        messages.extend(self.teleport_self(map, cell, world));
                    }
                }
            }
            PlayerCommand::Start if !in_fight => {
                let (map, cell) = commands::ASTRUB_DOT;
                messages.extend(self.teleport_self(map, cell, world));
            }
            PlayerCommand::Deblo | PlayerCommand::SavePos | PlayerCommand::Start => {}
            other => messages.extend(self.dot_lot2(other, text, world)),
        }
        messages.push(ServerMessage::Nothing);
        Some(Reply { messages, close: false })
    }

    /// `.deblo`: from a cell that does not walk, to a free cell of the same map chosen at random.
    fn deblo(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let (Some(id), Some((map, here)), Some(grid)) = (self.selected, self.place, self.grid.clone()) else {
            return Vec::new();
        };
        if grid.walkable(here, false) {
            return vec![notice("You are not blocked.")];
        }
        let taken: Vec<i32> = world.npcs.on(map).iter().filter_map(|a| a.cell().map(|c| i32::from(c.0))).collect();
        let free: Vec<i32> =
            (0..grid.count() as i32).filter(|c| grid.walkable(*c, false) && !taken.contains(c)).collect();
        if free.is_empty() {
            return Vec::new();
        }
        let cell = free[pick(world.clock_ms, id.0, free.len())];
        self.teleport_self(map, cell, world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;
    use retro_protocol::ids::CharacterId;

    /// The walking realm with Bow (1) in the game; `group` is the group of Bow.
    fn admin(group: i32) -> (Realm, Session, u32, i32) {
        let (mut realm, _grid, from) = walking();
        let map = realm.start.0;
        realm.characters.get_mut(CharacterId(1)).unwrap().group = group;
        let s = enter(&mut realm);
        (realm, s, map, from)
    }

    fn texts(reply: &Reply) -> Vec<String> {
        reply
            .messages
            .iter()
            .filter_map(|m| match m {
                ServerMessage::AdminOutput { rest, .. } => rest.strip_prefix("|12||").map(str::to_owned),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_console_line_without_a_group_closes_the_connection_and_nothing_runs() {
        for group in [-1, 0, 4] {
            let (mut realm, mut s, _, _) = admin(group);
            let kamas = realm.characters.get(CharacterId(1)).unwrap().kamas;
            let reply = realm.handle(&mut s, "BASAVE");
            assert!(reply.close && reply.messages.is_empty(), "group {group}");
            assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, kamas);
        }
    }

    #[test]
    fn a_group_with_a_list_refuses_what_is_not_in_it_and_a_group_of_all_accepts_any_name() {
        let (mut realm, mut s, _, _) = admin(3);
        assert_eq!(texts(&realm.handle(&mut s, "BALEVEL 200")), vec!["Invalid command!"]);
        assert_eq!(texts(&realm.handle(&mut s, "BAtp 1 2")), vec!["Invalid command!"], "exact, capitals included");
        assert!(!texts(&realm.handle(&mut s, "BAINFOS")).is_empty());
        let (mut realm, mut s, _, _) = admin(2);
        assert!(texts(&realm.handle(&mut s, "BANOSUCHTHING")).is_empty(), "no answer, no refusal");
        assert!(!texts(&realm.handle(&mut s, "BAinfos")).is_empty(), "the command itself ignores case");
    }

    #[test]
    fn help_lists_the_group_commands_or_filters_them() {
        let (mut realm, mut s, _, _) = admin(1);
        let all = texts(&realm.handle(&mut s, "BAHELP"));
        assert!(all[0].contains("Fondateur"));
        assert!(all.iter().any(|l| l.starts_with("<u>TP + [mapId] [cellId]</u>")));
        let some = texts(&realm.handle(&mut s, "BAHELP go"));
        assert_eq!(some.len(), 3, "the heading, GON and NGO");
        // the list of the Community Manager does not hold HELP: the game refuses it for that group
        let (mut realm, mut s, _, _) = admin(3);
        assert_eq!(texts(&realm.handle(&mut s, "BAHELP")), vec!["Invalid command!"]);
    }

    #[test]
    fn tp_checks_the_map_then_the_cell_and_then_moves_the_character() {
        let (mut realm, mut s, map, from) = admin(1);
        let bad_map = texts(&realm.handle(&mut s, "BATP 31000 5"));
        assert_eq!(bad_map, vec!["Invalid map id."]);
        assert_eq!(texts(&realm.handle(&mut s, &format!("BATP {map}"))), vec!["Invalid cell id."]);
        assert_eq!(texts(&realm.handle(&mut s, &format!("BATP {map} 99999"))), vec!["Invalid cell id."]);
        let to = (0..400).find(|c| *c != from && s.grid.as_ref().is_some_and(|g| g.walkable(*c, false))).unwrap();
        let reply = realm.handle(&mut s, &format!("BATP {map} {to}"));
        assert!(matches!(reply.messages[0], ServerMessage::MapData { .. }), "the map is sent again");
        assert_eq!(texts(&reply), vec!["You were teleported."]);
        assert_eq!(s.place, Some((map, to)));
        assert_eq!(realm.place_of(1), Some((map, to)));
    }

    #[test]
    fn tp_and_gon_of_another_player_leave_an_order_that_the_target_runs() {
        let (mut realm, grid, _from, _group) = three_heroes();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, _rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        realm.characters.get_mut(CharacterId(1)).unwrap().group = 2;
        let mut admin = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut admin, "GI");
        let mut target = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut target, "GI");
        let map = admin.place.unwrap().0;
        let to = (0..400).rev().find(|c| grid.walkable(*c, false)).unwrap();
        let said = texts(&realm.handle(&mut admin, &format!("BATP {map} {to} belle")));
        assert_eq!(said, vec!["The player Belle was teleported."]);
        assert_ne!(target.place.map(|p| p.1), Some(to), "the target has not moved yet");
        assert!(target.orders_waiting(&realm.presence));
        let moved = target.orders_tick(&mut world_of(&mut realm));
        assert!(matches!(moved.messages[0], ServerMessage::MapData { .. }));
        assert_eq!(target.place, Some((map, to)));
        assert!(!target.orders_waiting(&realm.presence));
        realm.handle(&mut target, "GI");
        // GON: the admin goes where the target is now
        let from_admin = admin.place.unwrap().1;
        assert_ne!(from_admin, to);
        let went = realm.handle(&mut admin, "BAGON Belle");
        assert_eq!(admin.place, Some((map, to)));
        assert_eq!(texts(&went), vec!["The player Bow was teleported to Belle."]);
        assert_eq!(texts(&realm.handle(&mut admin, "BAGON Nobody")), vec!["The destination character does not exist."]);
    }

    #[test]
    fn a_kick_order_closes_the_connection_of_the_target() {
        let (mut realm, mut s, _, _) = admin(1);
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(7, tx);
        let mut other = Session::linked(SERVER, 7);
        realm.presence.give_order(7, Order::Kick { notice: "M018|x;".into() });
        assert!(other.orders_waiting(&realm.presence));
        let reply = other.orders_tick(&mut world_of(&mut realm));
        assert!(reply.close);
        assert_eq!(reply.messages, vec![ServerMessage::Unknown("M018|x;".into())]);
        let _ = &mut s;
    }

    #[test]
    fn a_dot_line_is_a_command_and_never_reaches_the_map() {
        let (mut realm, mut s, _, _) = admin(-1);
        let reply = realm.handle(&mut s, "BM*|.help|");
        assert!(matches!(&reply.messages[0], ServerMessage::ServerNotice(t) if t.contains(".infos")));
        assert_eq!(reply.messages.last(), Some(&ServerMessage::Nothing));
        let said = realm.handle(&mut s, "BM*|hello|");
        assert!(matches!(&said.messages[0], ServerMessage::Chat(_)));
        let unknown = realm.handle(&mut s, "BM*|.nothing|");
        assert!(matches!(&unknown.messages[0], ServerMessage::ServerNotice(t) if t.contains(".help")));
        let not_ported = realm.handle(&mut s, "BM*|.event|");
        assert_eq!(not_ported.messages, vec![ServerMessage::Nothing]);
    }

    #[test]
    fn staff_lists_the_connected_characters_that_have_a_group() {
        let (mut realm, mut s, _, _) = admin(-1);
        let none = realm.handle(&mut s, "BM*|.staff|");
        assert!(matches!(&none.messages[0], ServerMessage::ServerNotice(t) if t.contains("no staff")));
        let (mut realm, grid, _, _) = three_heroes();
        let _ = grid;
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        realm.characters.get_mut(CharacterId(2)).unwrap().group = 3;
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        let (tx2, _rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        let list = realm.handle(&mut s1, "BM*|.admin|");
        let ServerMessage::ServerNotice(t) = &list.messages[0] else { panic!("{list:?}") };
        assert!(t.contains("[Community Manager] Belle") && !t.contains("Bow"), "{t}");
    }

    #[test]
    fn start_and_savepos_move_the_character_and_deblo_only_from_a_blocked_cell() {
        let (mut realm, mut s, map, from) = admin(-1);
        realm.maps = {
            let mut index = MapIndex::with(&[(map, "synthetic", "ab"), (952, "synthetic", "cd")]);
            index.set_grid(map, s.grid.clone().unwrap());
            index
        };
        let blocked = realm.handle(&mut s, "BM*|.deblo|");
        assert!(matches!(&blocked.messages[0], ServerMessage::ServerNotice(t) if t.contains("not blocked")));
        let start = realm.handle(&mut s, "BM*|.start|");
        assert!(matches!(start.messages[0], ServerMessage::MapData { .. }));
        assert_eq!(s.place, Some((952, 250)));
        realm.characters.set_save_point(CharacterId(1), (map, from));
        realm.handle(&mut s, "BM*|.savepos|");
        assert_eq!(s.place, Some((map, from)));
        assert_eq!(realm.place_of(1), Some((map, from)));
    }

    #[test]
    fn deblo_from_a_cell_that_does_not_walk_goes_to_a_walkable_free_cell() {
        let (mut realm, mut s, map, _) = admin(-1);
        let grid = s.grid.clone().unwrap();
        let blocked = (0..grid.count() as i32).find(|c| !grid.walkable(*c, false)).expect("a cell that does not walk");
        s.place = Some((map, blocked));
        let reply = realm.handle(&mut s, "BM*|.deblo|");
        assert!(matches!(reply.messages[0], ServerMessage::MapData { .. }));
        let (_, cell) = s.place.unwrap();
        assert!(grid.walkable(cell, false));
    }

    #[test]
    fn dot_commands_do_nothing_in_a_fight_but_still_take_the_line() {
        let (mut realm, mut s, _, _) = admin(-1);
        s.fight = Some(99);
        let place = s.place;
        let reply = s.dot_command(".start", &mut world_of(&mut realm)).expect("a command");
        assert_eq!(reply.messages, vec![ServerMessage::Nothing]);
        assert_eq!(s.place, place);
    }

    /// Two characters of the group realm in the game: Bow (1, group `group`) on connection 1 and Belle (2) on 2.
    fn pair(group: i32) -> (Realm, Session, Session, std::sync::mpsc::Receiver<ServerMessage>) {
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

    #[test]
    fn kamas_add_take_and_stay_between_zero_and_the_limit() {
        let (mut realm, mut s, _, _) = admin(1);
        let said = realm.handle(&mut s, "BAKAMAS 100");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, 100);
        assert!(matches!(said.messages[0], ServerMessage::Stats(_)), "the sheet goes with it");
        assert_eq!(texts(&said), vec!["You added 100 kamas to Bow."]);
        realm.handle(&mut s, "BAKAMAS -500");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, 0);
        realm.handle(&mut s, "BAKAMAS 2000000000");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, 1_000_000_000);
        assert_eq!(texts(&realm.handle(&mut s, "BAKAMAS abc")), vec!["Invalid value."]);
        assert_eq!(texts(&realm.handle(&mut s, "BAKAMAS 0")), vec!["Useless value."]);
        realm.handle(&mut s, "BAKAMAS 5 Nobody");
        assert_eq!(
            realm.characters.get(CharacterId(1)).unwrap().kamas,
            1_000_000_000,
            "an unknown name falls on the speaker"
        );
    }

    #[test]
    fn kamas_of_another_player_reach_that_player_through_the_presence() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        let said = realm.handle(&mut admin, "BAKAMAS 40 belle");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().kamas, 40);
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, 0);
        assert!(texts(&said)[0].ends_with("to Belle."));
        assert!(matches!(rx.try_recv(), Ok(ServerMessage::Stats(_))));
    }

    #[test]
    fn level_only_raises_and_clamps_to_the_limits() {
        let (mut realm, mut s, _, _) = admin(1);
        realm.levels = Levels::parse("1:0\n2:100\n3:300\n4:700\n5:1500\n6:3000\n7:6000\n").unwrap();
        let up = realm.handle(&mut s, "BALEVEL 7");
        assert_eq!(up.messages[0], ServerMessage::LevelUp(7));
        let c = realm.characters.get(CharacterId(1)).unwrap();
        assert_eq!((c.level, c.xp, c.life), (7, Some(6000), None));
        assert_eq!((c.capital, c.spell_points), (10, 2), "two levels from 5 pay their points");
        assert_eq!(texts(&up), vec!["You've fix the level of 'Bow' to 7."]);
        let down = realm.handle(&mut s, "BALEVEL 2");
        assert!(!down.messages.contains(&ServerMessage::LevelUp(2)));
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().level, 7, "never lowers");
        // a raise that teaches class spells sends the list again, as a real level-up does
        realm.spells.classes = crate::spells::ClassSpells::parse("2:143:1:1\n2:144:1:126:9\n").unwrap();
        realm.characters.get_mut(CharacterId(1)).unwrap().level = 7;
        let learned = realm.handle(&mut s, "BALEVEL 9");
        assert!(learned.messages.iter().any(|m| matches!(m, ServerMessage::Spells(_))), "{:?}", learned.messages);
        realm.handle(&mut s, "BALEVEL 9999");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().level, 200, "the highest level");
        assert_eq!(texts(&realm.handle(&mut s, "BALEVEL x")), vec!["You've send an invalid level."]);
        let (mut realm, mut s, _, _) = admin(1);
        realm.handle(&mut s, "BALEVEL -4");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().level, 5, "level 1 would lower it: nothing changes");
    }

    #[test]
    fn item_puts_the_object_in_the_bag_and_refuses_an_unknown_model() {
        let (mut realm, mut s, _, _) = admin(1);
        realm.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        assert_eq!(texts(&realm.handle(&mut s, "BAITEM 777")), vec!["The template 777 does not exist."]);
        assert_eq!(texts(&realm.handle(&mut s, "BAITEM 0")), vec!["The template 0 does not exist."]);
        let said = realm.handle(&mut s, "BAITEM 9101 3");
        let bag = realm.inventories.of("Bow");
        assert_eq!((bag.len(), bag[0].model, bag[0].quantity), (1, 9101, 3));
        assert!(matches!(&said.messages[0], ServerMessage::ItemsAdded(v) if v.len() == 1));
        assert!(said.messages.iter().any(|m| matches!(m, ServerMessage::Pods { .. })));
        realm.handle(&mut s, "BAITEM 9101 -4");
        assert_eq!(realm.inventories.of("Bow")[0].quantity, 4, "a quantity under 1 counts as 1");
        assert!(texts(&realm.handle(&mut s, "BAITEM 9101 1 MAX"))[0].ends_with("with maximum stats."));
    }

    #[test]
    fn item_rolls_the_stats_of_the_model_and_max_gives_the_maximum() {
        let (mut realm, mut s, _, _) = admin(1);
        realm.items = ItemTable::parse("9302:9:1:1:40:2:7b#1#a#0#1d10+0\n").unwrap();
        realm.handle(&mut s, "BAITEM 9302 1 MAX");
        assert_eq!(realm.inventories.of("Bow")[0].effects, "7b#a#0#0#0d0+10");
        realm.handle(&mut s, "BAITEM 9302 1");
        let effects = realm.inventories.of("Bow").into_iter().map(|i| i.effects).collect::<Vec<_>>();
        assert!(effects.iter().all(|e| e.starts_with("7b#") && e.contains("#0#0#0d0+")), "{effects:?}");
    }

    #[test]
    fn kick_sends_the_notice_to_the_target_and_closes_it() {
        let (mut realm, mut admin, mut other, _rx) = pair(1);
        assert_eq!(texts(&realm.handle(&mut admin, "BAKICK")), vec!["You need to give the name of the player!"]);
        assert_eq!(
            texts(&realm.handle(&mut admin, "BAKICK Nobody")),
            vec!["The name of the player is invalid or non-existent!"]
        );
        // the reason starts where the name ends, so the space before it stays (as the game cuts it)
        let said = realm.handle(&mut admin, "BAKICK belle too much noise");
        assert_eq!(texts(&said), vec!["The player have been kicked successfully."]);
        let reply = other.orders_tick(&mut world_of(&mut realm));
        assert_eq!(reply.messages, vec![ServerMessage::Unknown("M018|Bow;<br> too much noise".into())]);
        assert!(reply.close);
    }

    #[test]
    fn ngo_brings_the_target_and_debug_sends_it_to_the_save_point() {
        let (mut realm, mut admin, mut other, _rx) = pair(1);
        let map = admin.place.unwrap().0;
        let spot = (0..400).rev().find(|c| admin.grid.as_ref().unwrap().walkable(*c, false)).unwrap();
        realm.handle(&mut admin, &format!("BATP {map} {spot}"));
        realm.handle(&mut admin, "GI");
        let said = realm.handle(&mut admin, "BANGO Belle");
        assert_eq!(texts(&said), vec!["The player Belle was teleported to Bow."]);
        other.orders_tick(&mut world_of(&mut realm));
        assert_eq!(other.place, Some((map, spot)));
        realm.handle(&mut other, "GI");
        assert_eq!(texts(&realm.handle(&mut admin, "BANGO Nobody")), vec!["The character to teleport does not exist."]);
        realm.characters.set_save_point(CharacterId(2), (map, 5));
        assert_eq!(texts(&realm.handle(&mut admin, "BADEBUG")), Vec::<String>::new(), "no name, nothing");
        realm.handle(&mut admin, "BADEBUG Belle");
        other.orders_tick(&mut world_of(&mut realm));
        assert_eq!(other.place, Some((map, 5)));
    }

    #[test]
    fn setgroupe_changes_the_group_of_the_target_and_tells_it() {
        let (mut realm, mut admin, _other, rx) = pair(1);
        let listed = texts(&realm.handle(&mut admin, "BASETGROUPE 9 Belle"));
        assert_eq!(listed[0], "The group you've specified is invalid :");
        assert_eq!(&listed[1..], ["-> 1 - Fondateur", "-> 2 - Administrateur", "-> 3 - Community Manager"]);
        assert_eq!(
            texts(&realm.handle(&mut admin, "BASETGROUPE abc")),
            vec!["The group you've specified is invalid (it's a number)."]
        );
        assert_eq!(
            texts(&realm.handle(&mut admin, "BASETGROUPE 3")),
            vec!["No player specified, can't change anything."]
        );
        let said = texts(&realm.handle(&mut admin, "BASETGROUPE 3 belle"));
        assert_eq!(said, vec!["The player Belle has been assigned to group Community Manager successfully."]);
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().group, 3);
        assert_eq!(rx.try_recv(), Ok(ServerMessage::Unknown("BAIO".into())));
        realm.handle(&mut admin, "BASETGROUPE -1 Belle");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().group, -1);
        assert_eq!(rx.try_recv(), Ok(ServerMessage::Unknown("BAIC".into())));
        assert!(texts(&realm.handle(&mut admin, "BASETGROUPE 3 Nobody")).is_empty());
    }

    #[test]
    fn aname_reaches_everyone_in_the_game_with_the_name_and_group_of_the_speaker() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        let said = realm.handle(&mut admin, "BAANAME <b>open");
        let expected = ServerMessage::Info {
            code: "116".into(),
            params: Some(
                "<b><a href='asfunction:onHref,ShowPlayerPopupMenu,Bow'>[Administrateur] Bow</a></b>~bopen".into(),
            ),
        };
        assert_eq!(said.messages, vec![expected.clone()]);
        assert_eq!(rx.try_recv(), Ok(expected));
        assert!(realm.handle(&mut admin, "BAANAME").messages.is_empty());
    }

    #[test]
    fn incarnam_and_astrub_take_the_speaker_to_their_places() {
        let (mut realm, mut s, map, _) = admin(1);
        realm.maps = MapIndex::with(&[(map, "synthetic", "ab"), (10292, "synthetic", "cd"), (7411, "synthetic", "ef")]);
        let said = realm.handle(&mut s, "BAINCARNAM");
        assert_eq!(s.place, Some((10292, 284)));
        assert_eq!(texts(&said), vec!["You were teleported to Incarnam."]);
        realm.handle(&mut s, "BAASTRUB");
        assert_eq!(s.place, Some((7411, 311)));
    }

    #[test]
    fn a_sends_the_server_message_to_everyone() {
        let (mut realm, mut admin, _other, rx) = pair(2);
        let said = realm.handle(&mut admin, "BAA hello all");
        let expected = ServerMessage::Info { code: "116".into(), params: Some("<b>Server</b>~hello all".into()) };
        assert_eq!(said.messages[0], expected);
        assert_eq!(rx.try_recv(), Ok(expected));
        assert_eq!(texts(&realm.handle(&mut admin, "BAA")), vec!["Error: the message is missing."]);
    }

    #[test]
    fn energie_adds_up_to_the_maximum_and_needs_both_arguments() {
        let (mut realm, mut admin, _other, rx) = pair(1);
        realm.characters.set_energy(CharacterId(2), 9000);
        assert!(realm.handle(&mut admin, "BAENERGIE 500").messages.is_empty());
        assert!(realm.handle(&mut admin, "BAENERGIE 500 Nobody").messages.is_empty());
        let said = realm.handle(&mut admin, "BAENERGIE 500 Belle");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().energy, 9500);
        assert_eq!(texts(&said), vec!["You set the energy of Belle to 9500."]);
        assert!(matches!(rx.try_recv(), Ok(ServerMessage::Stats(_))));
        realm.handle(&mut admin, "BAENERGIE 5000 Belle");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().energy, 10000);
        realm.handle(&mut admin, "BAENERGIE -20000 Belle");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().energy, 10000, "below zero changes nothing");
    }

    #[test]
    fn align_and_the_honor_commands_change_the_side_and_the_honor_of_the_target() {
        let (mut realm, mut admin, _other, rx) = pair(1);
        assert_eq!(texts(&realm.handle(&mut admin, "BAALIGN 9")), vec!["Invalid value."]);
        assert_eq!(texts(&realm.handle(&mut admin, "BAALIGN 1 Nobody")), vec!["The character was not found."]);
        let said = realm.handle(&mut admin, "BAALIGN 1 Belle");
        assert_eq!(texts(&said), vec!["The alignment of Belle is now 1."]);
        let told: Vec<ServerMessage> = rx.try_iter().collect();
        assert!(told.contains(&ServerMessage::AlignmentChanged(1)), "{told:?}");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().standing.side, 1);
        assert_eq!(
            texts(&realm.handle(&mut admin, "BAADDHONOR 100 Belle")),
            vec!["The player is not a mercenary: the action was cancelled."]
        );
        let said = realm.handle(&mut admin, "BAHONOR 600 Belle");
        assert_eq!(texts(&said), vec!["You added 600 honor points to Belle."]);
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().standing.honor, 600);
        realm.handle(&mut admin, "BAHONOR -100 Belle");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().standing.honor, 500);
        assert_eq!(
            texts(&realm.handle(&mut admin, "BAHONOR 5")),
            vec!["The player is neutral: the action was cancelled."]
        );
        realm.handle(&mut admin, "BAALIGN 3 Belle");
        realm.handle(&mut admin, "BAADDHONOR 700 Belle");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().standing.honor, 700);
        realm.handle(&mut admin, "BAALIGN 0 Belle");
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().standing.side, 0);
    }

    #[test]
    fn life_sets_a_percentage_of_the_maximum_for_the_target_or_the_speaker() {
        let (mut realm, mut s, _, _) = admin(1);
        // level 5: 50 life plus 5 per level above 1 is 70
        let said = realm.handle(&mut s, "BALIFE 50");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().life, Some(35));
        assert_eq!(texts(&said), vec!["You set the vitality of Bow to 50%."]);
        realm.handle(&mut s, "BALIFE 500 Nobody");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().life, Some(70), "clamped to 100%");
        realm.handle(&mut s, "BALIFE -3");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().life, Some(0));
        assert_eq!(texts(&realm.handle(&mut s, "BALIFE x")), vec!["Invalid value."]);
    }

    #[test]
    fn startfight_outside_a_fight_says_so_and_in_placement_starts_it_for_everyone() {
        let (mut realm, mut s, _, _) = admin(1);
        assert_eq!(texts(&realm.handle(&mut s, "BASTARTFIGHT")), vec!["You must be in a fight."]);
        let (mut realm, grid, from, group) = three_heroes();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        realm.characters.get_mut(CharacterId(1)).unwrap().group = 1;
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        realm.handle(&mut s2, "GA903;1");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        assert!(!realm.fights.get(id).unwrap().started);
        while rx2.try_recv().is_ok() {}
        let said = realm.handle(&mut s1, "BASTARTFIGHT");
        assert!(realm.fights.get(id).unwrap().started, "nobody pressed ready");
        assert_eq!(texts(&said), vec!["The fight was started."]);
        assert!(rx2.try_iter().any(|m| matches!(m, ServerMessage::FightCells(_))), "the other one hears the start");
    }
}
