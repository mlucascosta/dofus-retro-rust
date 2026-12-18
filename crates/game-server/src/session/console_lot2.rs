//! The second lot of the console commands (spec 51 §8): lookups of the shop and the stand, jobs, renaming, item
//! sets, the reset of the characteristics and a few switches. The replies are in `retro_game::texts`.

use super::console::{line, notice};
use super::*;
use crate::commands::{self, Order, PlayerCommand};
use crate::moderation::Mark;
use retro_game::texts;

impl Session {
    /// Runs the console command `name` (in capitals) if it is one of this file; `None` for any other name.
    pub(super) fn console_lot2(&mut self, name: &str, words: &[&str], world: &mut World) -> Option<Vec<ServerMessage>> {
        Some(match name {
            "SHOWPOINTS" => self.console_show_points(words, world),
            "SHOWSTORE" => self.console_show_store(words, world),
            "ONLINE" => self.console_online(words, world),
            "XPJOB" => self.console_xp_job(words, world),
            "LJOB" => self.console_learn_job(words, world),
            "DELJOB" => self.console_delete_job(words, world),
            "RENAMEGUILDE" => self.console_rename_guild(words, world),
            "RENAMEPERSO" => self.console_rename_character(words, world),
            "LISTEXTRA" => vec![line(0, texts::admin_no_extra_monsters())],
            "LISTTYPE" => console_list_type(words, world),
            "LISTMAP" => self.console_list_map(world),
            "ITEMSET" => self.console_item_set(words, world),
            "RESET" => self.console_reset(words, world),
            "RESETALL" => self.console_reset_all(world),
            "LOG" => {
                let on = world.presence.moderation.toggle_log();
                vec![line(0, texts::admin_log_toggled(on))]
            }
            _ => return None,
        })
    }

    /// Gives `messages` to `target`: in the reply of the speaker when it is the speaker, else through the presence.
    fn hand_to(&self, target: CharacterId, messages: Vec<ServerMessage>, world: &World, out: &mut Vec<ServerMessage>) {
        if Some(target) == self.selected {
            out.extend(messages);
        } else {
            for m in messages {
                world.presence.send_to_player(target, m);
            }
        }
    }

    /// `SHOWPOINTS [name]`: the shop points the account of the character keeps in the store (none without a store or
    /// without the account there).
    fn console_show_points(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((id, name)) = self.named_or_self(words.get(1), world) else {
            return vec![line(0, texts::admin_rename_missing())];
        };
        let points = world
            .characters
            .get(id)
            .and_then(|c| world.characters.account_secrets(&c.account))
            .map_or(0, |(_, points)| points);
        vec![line(0, &texts::admin_points_shop(&name, points))]
    }

    /// `SHOWSTORE <name>`: the objects on the stand of the character.
    fn console_show_store(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some(c) = words.get(1).and_then(|n| world.characters.named(n)) else {
            return vec![line(0, texts::admin_character_not_found())];
        };
        let mut out = vec![line(0, texts::admin_store_heading())];
        for item in world.inventories.of(&crate::merchants::owner(&c.name)) {
            out.push(line(0, &texts::admin_item_line(item.id, item.model, item.quantity)));
        }
        out.push(line(0, texts::admin_store_end()));
        out
    }

    /// `ONLINE [name]`: the character is sent away and its state is read again (a bugged character gets a fresh start).
    fn console_online(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((conn, _, name)) = (match words.get(1) {
            Some(n) => Self::playing_named(world, n),
            None => self.selected.and_then(|id| {
                let name = world.characters.get(id)?.name.clone();
                Some((self.link?, id, name))
            }),
        }) else {
            return vec![line(0, texts::admin_character_missing())];
        };
        crate::persist::save(world);
        if Some(conn) != self.link {
            world.presence.give_order(conn, Order::Kick { notice: "M04".into() });
        }
        vec![line(0, &texts::admin_online_reset(&name))]
    }

    /// `XPJOB <job> <xp> [name]`: experience for a job the character knows.
    fn console_xp_job(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let job = words.get(1).and_then(|w| w.parse::<i64>().ok()).filter(|j| *j != -1);
        let xp = words.get(2).and_then(|w| w.parse::<i64>().ok()).filter(|x| *x >= 0);
        let (Some(job), Some(xp)) = (job.and_then(|j| u32::try_from(j).ok()), xp.map(|x| x as u64)) else {
            return vec![line(0, texts::admin_job_values_invalid())];
        };
        let Some((target, name)) = self.named_or_self(words.get(3), world) else {
            return vec![line(0, texts::admin_character_not_found())];
        };
        if world.gathering.jobs.level(target.0, job) == 0 {
            return vec![line(0, texts::admin_job_not_known())];
        }
        let mut out = Vec::new();
        if let Some(gain) = world.gathering.jobs.add_xp(world.gather, target.0, job, xp) {
            let mut sent = Vec::new();
            if gain.levelled {
                sent.push(ServerMessage::JobLevelUp { job, level: gain.progress.level });
            }
            sent.push(ServerMessage::JobProgress(vec![gain.progress]));
            self.hand_to(target, sent, world, &mut out);
        }
        crate::persist::save(world);
        out.push(line(0, &texts::admin_job_xp_added(xp, job, &name)));
        out
    }

    /// `LJOB <job> [name]`: the character learns the job (level 1).
    fn console_learn_job(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let job = words.get(1).and_then(|w| w.parse::<u32>().ok());
        let Some(job) = job.filter(|j| crate::gather::job_skill_list(*j, 1).is_some()) else {
            return vec![line(0, texts::admin_job_invalid())];
        };
        let Some((target, name)) = self.named_or_self(words.get(2), world) else {
            return vec![line(0, texts::admin_character_not_found())];
        };
        world.gathering.jobs.learn(target.0, job, 1, 0);
        let mut sent = Vec::new();
        sent.extend(crate::gather::job_skill_list(job, 1).map(|s| ServerMessage::JobSkills(vec![s])));
        if let Some(gain) = world.gathering.jobs.add_xp(world.gather, target.0, job, 0) {
            sent.push(ServerMessage::JobProgress(vec![gain.progress]));
        }
        sent.extend(world.gathering.jobs.options_message(target.0, job));
        let mut out = Vec::new();
        self.hand_to(target, sent, world, &mut out);
        crate::persist::save(world);
        out.push(line(0, &texts::admin_job_learned(job, &name)));
        out
    }

    /// `DELJOB <job> [name]`: the character forgets the job.
    fn console_delete_job(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let job = words.get(1).and_then(|w| w.parse::<u32>().ok()).filter(|j| *j > 0);
        let target = match words.get(2) {
            Some(n) => Self::playing_named(world, n).map(|(_, id, name)| (id, name)),
            None => self.named_or_self(None, world),
        };
        let Some((target, name)) = target else {
            return vec![line(0, texts::admin_rename_missing())];
        };
        let Some(job) = job else { return Vec::new() };
        if !world.gathering.jobs.unlearn(target.0, job) {
            return Vec::new();
        }
        crate::persist::save(world);
        let mut out = Vec::new();
        self.hand_to(target, vec![line(0, texts::admin_job_forgotten_notice())], world, &mut out);
        out.push(line(0, &texts::admin_job_deleted(job, &name)));
        out
    }

    /// `RENAMEGUILDE <old> <new>`.
    fn console_rename_guild(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let (Some(old), Some(new)) = (words.get(1), words.get(2)) else { return Vec::new() };
        if world.presence.guilds.all().any(|g| g.name.eq_ignore_ascii_case(new)) {
            return vec![line(0, texts::admin_guild_name_taken())];
        }
        if !world.presence.guilds.rename(old, new) {
            return vec![line(0, texts::admin_guild_missing())];
        }
        crate::persist::save_guilds(world);
        vec![line(0, &texts::admin_guild_renamed(new))]
    }

    /// `RENAMEPERSO <old> <new>`: the objects and the stand go with the new name; whoever is in the game sees the old
    /// name until it comes in again.
    fn console_rename_character(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let (Some(old), Some(new)) = (words.get(1), words.get(2)) else { return Vec::new() };
        let Some((id, old_name)) = world.characters.named(old).map(|c| (c.id, c.name.clone())) else {
            return vec![line(0, texts::admin_rename_missing())];
        };
        if !world.characters.rename(id, new) {
            return vec![line(0, &texts::admin_rename_taken(new))];
        }
        world.inventories.rename_owner(&old_name, new);
        crate::persist::save(world);
        vec![line(0, &texts::admin_renamed(&old_name, new))]
    }

    /// `ITEMSET <set> [MAX]`: one object of each piece of the set in the bag of the speaker.
    fn console_item_set(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let set = words.get(1).and_then(|w| w.parse::<u32>().ok()).unwrap_or(0);
        let Some(models) = world.items.sets().get(set).filter(|_| set != 0).map(|s| s.models.clone()) else {
            return vec![line(0, &texts::admin_item_set_missing(set))];
        };
        let max = words.get(2) == Some(&"MAX");
        let Some((id, owner)) = self.selected.and_then(|id| world.characters.get(id).map(|c| (id, c.name.clone())))
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for model in models.into_iter().filter(|m| world.items.get(*m).is_some()) {
            let object = world.inventories.create(world.items, &owner, model, 1, max, world.clock_ms);
            if let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == object) {
                out.push(ServerMessage::ItemsAdded(vec![item]));
            }
        }
        crate::persist::save(world);
        self.sheet_for(id, world, &mut out);
        if let Some(c) = world.characters.get(id) {
            out.push(pods_of(c, world.items, world.inventories));
        }
        out.push(line(0, &texts::admin_item_set_created(set)));
        out
    }

    /// Takes back the bought points of the character: five capital points for each level after the first.
    fn reset_character(world: &mut World, id: CharacterId) {
        if let Some(c) = world.characters.get_mut(id) {
            c.base_traits = [0; 6];
            c.vitality = 0;
            c.capital = c.level.saturating_sub(1) * 5;
        }
    }

    /// `RESET [name]`.
    fn console_reset(&mut self, words: &[&str], world: &mut World) -> Vec<ServerMessage> {
        let Some((target, name)) = self.named_or_self(words.get(1), world) else {
            return vec![line(0, texts::admin_rename_missing())];
        };
        Self::reset_character(world, target);
        crate::persist::save(world);
        let mut out = Vec::new();
        self.sheet_for(target, world, &mut out);
        out.push(line(0, &texts::admin_reset_done(&name)));
        out
    }

    /// `RESETALL`: every character of the server.
    fn console_reset_all(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let ids: Vec<CharacterId> = world.characters.all().map(|c| c.id).collect();
        for id in &ids {
            Self::reset_character(world, *id);
        }
        crate::persist::save(world);
        let mut out = Vec::new();
        for (_, id, ..) in world.presence.playing() {
            self.sheet_for(id, world, &mut out);
        }
        out.push(line(0, texts::admin_reset_all_done()));
        out
    }
}

/// `LISTTYPE <type>`: the numbers of the models of that type.
fn console_list_type(words: &[&str], world: &World) -> Vec<ServerMessage> {
    let Some(kind) = words.get(1).and_then(|w| w.parse::<u32>().ok()) else { return Vec::new() };
    let mut models: Vec<u32> = world.items.models().filter(|(_, m)| m.kind == kind).map(|(n, _)| n).collect();
    models.sort_unstable();
    let list: Vec<String> = models.iter().map(u32::to_string).collect();
    vec![line(0, &texts::admin_type_list(&list.join(",")))]
}

impl Session {
    /// `LISTMAP`: the numbers of the maps that stand on the same position of the world grid as the map of the speaker
    /// (spec 51 §8), from the positions the importer read from the dump (spec 46 §31).
    fn console_list_map(&self, world: &World) -> Vec<ServerMessage> {
        let Some(position) = self.place.and_then(|(map, _)| world.presence.map_positions.get(&map)) else {
            return vec![line(0, texts::admin_map_position_unknown())];
        };
        let list: String = crate::collectors::maps_at(&world.presence.map_positions, position.x, position.y)
            .iter()
            .map(|m| format!("{m} | "))
            .collect();
        vec![line(0, &texts::admin_map_list(position.x, position.y, &list))]
    }
}

/// The objects `.transfert` never moves (the tools of the jobs that are not for the bank).
const KEPT_IN_BAG: [u32; 5] = [491, 493, 494, 495, 496];

impl Session {
    /// The dot commands of the second lot (spec 51 §9); the line is the text the player typed.
    pub(super) fn dot_lot2(&mut self, command: PlayerCommand, text: &str, world: &mut World) -> Vec<ServerMessage> {
        let in_jail = self.place.is_some_and(|(map, _)| map == crate::moderation::JAIL_MAP);
        match command {
            PlayerCommand::All if !in_jail => self.dot_all(text, world),
            PlayerCommand::NoAll => {
                let Some(me) = self.selected else { return Vec::new() };
                let off = world.presence.moderation.toggle(me, Mark::NoAll);
                vec![notice(if off { texts::player_all_off() } else { texts::player_all_on() })]
            }
            PlayerCommand::WalkFast => {
                if let Some(me) = self.selected {
                    world.presence.moderation.toggle(me, Mark::WalkFast);
                }
                Vec::new()
            }
            PlayerCommand::Vip => vec![notice(texts::player_vip())],
            PlayerCommand::Bank if !in_jail && self.fight.is_none() => self.dot_bank(world),
            PlayerCommand::Transfer if !in_jail && self.fight.is_none() => self.dot_transfer(text, world),
            PlayerCommand::Master
            | PlayerCommand::Pass
            | PlayerCommand::Interval
            | PlayerCommand::Group
            | PlayerCommand::Event
            | PlayerCommand::Auction => self.dot_lot4(command, text, world),
            _ => Vec::new(),
        }
    }

    /// `.all <text>`: a line in the general channel for everyone who has not turned it off. A player without a group
    /// waits ten seconds between two lines.
    fn dot_all(&mut self, text: &str, world: &mut World) -> Vec<ServerMessage> {
        let Some(me) = self.selected else { return Vec::new() };
        let Some((name, group)) = world.characters.get(me).map(|c| (c.name.clone(), c.group)) else {
            return Vec::new();
        };
        if world.presence.moderation.has(me, Mark::NoAll) {
            return vec![notice(texts::player_channel_off())];
        }
        if commands::group(group).is_none() {
            if let Some(wait) = world.presence.moderation.all_wait(me, world.now) {
                return vec![notice(&texts::player_all_wait(wait))];
            }
        }
        world.presence.moderation.spoke_all(me, world.now);
        let clean: String = text.chars().filter(|c| *c != '|').skip(5).collect();
        let body: String = clean.replace(';', ":").chars().filter(|c| !"~<>".contains(*c)).collect();
        let prefix = texts::player_all_prefix(world.now / 3600 % 24, world.now / 60 % 60, &name);
        let message = ServerMessage::Info { code: "116".into(), params: Some(format!("{prefix}~{body}</font>")) };
        let mut mine = Vec::new();
        for (conn, id, ..) in world.presence.playing() {
            if world.presence.moderation.has(id, Mark::NoAll) {
                continue;
            }
            if Some(conn) == self.link {
                mine.push(message.clone());
            } else {
                world.presence.send_to(conn, message.clone());
            }
        }
        mine
    }

    /// `.bank`: opens the bank of the account from anywhere (the server has no subscription: all accounts have it).
    fn dot_bank(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some(c) = self.selected.and_then(|id| world.characters.get(id)) else { return Vec::new() };
        let busy = self.bank
            || self.shop.is_some()
            || self.craft.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn));
        if busy {
            return Vec::new();
        }
        let account = c.account.clone();
        let kamas = world.banks.lock().unwrap_or_else(|p| p.into_inner()).get(&account);
        self.bank = true;
        vec![
            ServerMessage::ExchangeStarted { kind: retro_protocol::inventory::EXCHANGE_BANK, target: None },
            ServerMessage::BankContents { items: world.inventories.of(&crate::bank::owner(&account)), kamas },
        ]
    }

    /// `.transfert`: with the bank open, every loose object of the bag goes to the bank; `.transfert bank` brings the
    /// objects without effects back. The bank is shown again with the count.
    fn dot_transfer(&mut self, text: &str, world: &mut World) -> Vec<ServerMessage> {
        if !self.bank {
            return vec![notice(texts::player_not_in_bank())];
        }
        let Some((id, bag, account)) =
            self.selected.and_then(|id| world.characters.get(id).map(|c| (id, c.name.clone(), c.account.clone())))
        else {
            return Vec::new();
        };
        let vault = crate::bank::owner(&account);
        let back = text.split(' ').nth(1).is_some_and(|w| w.eq_ignore_ascii_case("bank"));
        let (from, to) = if back { (&vault, &bag) } else { (&bag, &vault) };
        let mut count = 0;
        for item in world.inventories.of(from) {
            if item.position.is_some() || KEPT_IN_BAG.contains(&item.model) || (back && !item.effects.is_empty()) {
                continue;
            }
            match world.inventories.similar(to, item.model, &item.effects) {
                Some(same) => {
                    world.inventories.grow(to, same.id, item.quantity);
                }
                None => world.inventories.insert(to, item.clone()),
            }
            world.inventories.take(from, item.id, item.quantity);
            count += 1;
        }
        crate::persist::save(world);
        let kamas = world.banks.lock().unwrap_or_else(|p| p.into_inner()).get(&account);
        let mut out = vec![ServerMessage::ExchangeEnded(String::new()), notice(&texts::player_transferred(count))];
        out.push(ServerMessage::ExchangeStarted { kind: retro_protocol::inventory::EXCHANGE_BANK, target: None });
        out.push(ServerMessage::BankContents { items: world.inventories.of(&vault), kamas });
        if let Some(c) = world.characters.get(id) {
            out.push(pods_of(c, world.items, world.inventories));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::console_admin::tests::{pair, said};
    use super::*;
    use crate::items::ItemTable;
    use crate::session::test_support::*;

    fn dot(realm: &mut Realm, s: &mut Session, line: &str) -> Vec<ServerMessage> {
        realm.handle(s, &format!("BM*|{line}|")).messages
    }

    #[test]
    fn showpoints_says_the_account_has_none() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "SHOWPOINTS belle"), vec!["Belle possui 0 ponto(s) de loja."]);
        assert_eq!(said(&mut realm, &mut admin, "SHOWPOINTS nobody"), vec!["O personagem não existe."]);
    }

    #[test]
    fn showpoints_reads_the_points_of_the_account_from_the_store() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        let store = std::sync::Arc::new(store::Store::in_memory().expect("memory store"));
        let account = realm.characters.get(CharacterId(2)).unwrap().account.clone();
        store
            .put_accounts(&[store::Account {
                name: account,
                password_hash: store::password::hash("password").unwrap(),
                nickname: String::new(),
                question: String::new(),
                answer: String::new(),
                points: 37,
            }])
            .unwrap();
        realm.characters = std::mem::take(&mut realm.characters).attach(store);
        assert_eq!(said(&mut realm, &mut admin, "SHOWPOINTS belle"), vec!["Belle possui 37 ponto(s) de loja."]);
    }

    #[test]
    fn showstore_lists_the_objects_on_the_stand() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        let id = realm.inventories.give(&crate::merchants::owner("Belle"), 9101, 4, "");
        let lines = said(&mut realm, &mut admin, "SHOWSTORE belle");
        assert_eq!(lines.len(), 3);
        assert!(lines[1].contains(&id.to_string()) && lines[1].contains("9101") && lines[1].contains('4'), "{lines:?}");
        assert_eq!(said(&mut realm, &mut admin, "SHOWSTORE nobody"), vec!["O personagem não foi encontrado."]);
    }

    #[test]
    fn online_sends_the_player_away_for_a_fresh_start() {
        let (mut realm, mut admin, mut other, _rx) = pair(2);
        assert_eq!(
            said(&mut realm, &mut admin, "ONLINE belle"),
            vec!["As variáveis do jogador Belle foram reiniciadas."]
        );
        assert!(other.orders_tick(&mut world_of(&mut realm)).close);
        assert_eq!(said(&mut realm, &mut admin, "ONLINE nobody"), vec!["O personagem não existe."]);
    }

    #[test]
    fn xpjob_adds_experience_to_a_known_job() {
        let (mut realm, mut admin, _o, rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "XPJOB x 5"), vec!["Valores inválidos."]);
        assert_eq!(said(&mut realm, &mut admin, "XPJOB 2 5 belle"), vec!["O jogador não possui o ofício pedido."]);
        realm.gathering.jobs.learn(2, 2, 1, 0);
        let lines = said(&mut realm, &mut admin, "XPJOB 2 5 belle");
        assert_eq!(lines, vec!["Você adicionou 5 ponto(s) de experiência ao ofício 2 de Belle."]);
        assert!(rx.try_iter().any(|m| matches!(m, ServerMessage::JobProgress(_))));
    }

    #[test]
    fn ljob_teaches_a_job_and_refuses_a_number_that_is_no_job() {
        let (mut realm, mut admin, _o, rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "LJOB 99999"), vec!["Valor inválido."]);
        assert_eq!(said(&mut realm, &mut admin, "LJOB 2 belle"), vec!["O ofício 2 foi aprendido por Belle."]);
        assert_eq!(realm.gathering.jobs.level(2, 2), 1);
        assert!(rx.try_iter().any(|m| matches!(m, ServerMessage::JobSkills(_))));
    }

    #[test]
    fn deljob_makes_the_player_forget_the_job() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        realm.gathering.jobs.learn(2, 2, 5, 0);
        assert!(said(&mut realm, &mut admin, "DELJOB 7 belle").is_empty(), "a job it does not know: nothing");
        assert_eq!(said(&mut realm, &mut admin, "DELJOB 2 belle"), vec!["Você apagou o ofício 2 do personagem Belle."]);
        assert_eq!(realm.gathering.jobs.level(2, 2), 0);
        assert_eq!(said(&mut realm, &mut admin, "DELJOB 2 nobody"), vec!["O personagem não existe."]);
    }

    #[test]
    fn renameguilde_renames_a_guild_and_refuses_a_taken_name() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        realm.presence.guilds.create(CharacterId(1), "Alfa", [9, 7, 12, 0], 1).unwrap();
        realm.presence.guilds.create(CharacterId(2), "Beta", [9, 7, 13, 0], 1).unwrap();
        assert_eq!(said(&mut realm, &mut admin, "RENAMEGUILDE nada Gama"), vec!["A guilda não existe."]);
        assert_eq!(said(&mut realm, &mut admin, "RENAMEGUILDE alfa Beta"), vec!["Já existe uma guilda com esse nome."]);
        assert_eq!(said(&mut realm, &mut admin, "RENAMEGUILDE alfa Gama"), vec!["Você renomeou a guilda para Gama."]);
        assert_eq!(realm.presence.guilds.of(CharacterId(1)).unwrap().name, "Gama");
    }

    #[test]
    fn renameperso_renames_the_character_and_takes_its_objects_along() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        realm.inventories.give("Belle", 9101, 1, "");
        assert_eq!(said(&mut realm, &mut admin, "RENAMEPERSO nada Zed"), vec!["O personagem não existe."]);
        assert_eq!(said(&mut realm, &mut admin, "RENAMEPERSO belle chris"), vec!["O personagem chris já existe."]);
        assert_eq!(said(&mut realm, &mut admin, "RENAMEPERSO belle Zed"), vec!["Você renomeou Belle para Zed."]);
        assert_eq!(realm.characters.get(CharacterId(2)).unwrap().name, "Zed");
        assert_eq!(realm.inventories.of("Zed").len(), 1);
        assert!(realm.inventories.of("Belle").is_empty());
    }

    #[test]
    fn listextra_says_there_are_no_extra_monsters() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "LISTEXTRA"), vec!["Não existe nenhum monstro extra."]);
    }

    #[test]
    fn listmap_lists_the_maps_on_the_position_of_the_map_of_the_speaker() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "LISTMAP"), vec!["A posição deste mapa não é conhecida."]);
        let map = admin.place.unwrap().0;
        realm.presence.map_positions =
            crate::collectors::parse_map_positions(&format!("{map}:5:-3:12\n7:5:-3:12\n8:6:-3:12\n")).unwrap();
        assert_eq!(said(&mut realm, &mut admin, "LISTMAP"), vec![format!("Mapas na posição (5,-3): 7 | {map} | ")],);
    }

    #[test]
    fn listtype_lists_the_models_of_a_type() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        realm.items = ItemTable::parse("9102:10:1:1:100::\n9101:10:1:1:40::\n9302:9:1:1:40::\n").unwrap();
        assert_eq!(said(&mut realm, &mut admin, "LISTTYPE 10"), vec!["Modelos do tipo: 9101,9102"]);
        assert!(said(&mut realm, &mut admin, "LISTTYPE x").is_empty());
    }

    #[test]
    fn itemset_gives_one_object_of_each_piece() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        realm.items = ItemTable::parse("9101:10:1:1:40::\n9102:10:1:1:100::\n")
            .unwrap()
            .with_sets(crate::sets::ItemSets::parse("7:9101,9102:\n").unwrap());
        assert_eq!(said(&mut realm, &mut admin, "ITEMSET 99"), vec!["A panóplia 99 não existe."]);
        assert_eq!(said(&mut realm, &mut admin, "ITEMSET 7"), vec!["Criação da panóplia 7 concluída."]);
        let models: Vec<u32> = realm.inventories.of("Bow").iter().map(|i| i.model).collect();
        assert_eq!(models, vec![9101, 9102]);
    }

    #[test]
    fn reset_gives_the_capital_back_and_resetall_does_it_for_everyone() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        for id in [1, 2] {
            let c = realm.characters.get_mut(CharacterId(id)).unwrap();
            c.level = 11;
            c.base_traits = [5, 0, 0, 0, 0, 0];
            c.vitality = 3;
            c.capital = 1;
        }
        assert_eq!(said(&mut realm, &mut admin, "RESET belle"), vec!["Você reiniciou as características de Belle."]);
        let belle = realm.characters.get(CharacterId(2)).unwrap();
        assert_eq!((belle.base_traits, belle.vitality, belle.capital), ([0; 6], 0, 50));
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().capital, 1);
        said(&mut realm, &mut admin, "RESETALL");
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().capital, 50);
        assert_eq!(said(&mut realm, &mut admin, "RESET nobody"), vec!["O personagem não existe."]);
    }

    #[test]
    fn log_turns_the_records_on_and_off() {
        let (mut realm, mut admin, _o, _rx) = pair(2);
        assert_eq!(said(&mut realm, &mut admin, "LOG"), vec!["Os registros do console foram ativados."]);
        assert_eq!(said(&mut realm, &mut admin, "LOG"), vec!["Os registros do console foram desativados."]);
    }

    fn notice_text(messages: &[ServerMessage]) -> Option<&str> {
        messages.iter().find_map(|m| match m {
            ServerMessage::ServerNotice(t) => Some(t.as_str()),
            _ => None,
        })
    }

    #[test]
    fn dot_all_reaches_everyone_but_those_who_turned_it_off_and_a_player_waits() {
        let (mut realm, mut bow, mut belle, rx) = pair(-1);
        realm.now = 3600 * 5 + 60 * 7;
        let mine = dot(&mut realm, &mut bow, ".all hello; <b>there</b>");
        let ServerMessage::Info { code, params } = &mine[0] else { panic!("{mine:?}") };
        assert_eq!(code, "116");
        assert_eq!(params.as_deref(), Some("<font color='#C35617'>[05:07] (Geral) Bow~hello: bthere/b</font>"));
        assert!(rx.try_iter().any(|m| matches!(m, ServerMessage::Info { .. })));
        let wait = dot(&mut realm, &mut bow, ".all again");
        assert!(notice_text(&wait).unwrap().contains("10 segundo"), "{wait:?}");
        realm.now += 10;
        assert!(matches!(dot(&mut realm, &mut bow, ".all again")[0], ServerMessage::Info { .. }));
        dot(&mut realm, &mut belle, ".noall");
        rx.try_iter().for_each(drop);
        realm.now += 10;
        dot(&mut realm, &mut bow, ".all quiet");
        assert!(rx.try_iter().next().is_none(), "Belle turned the channel off");
    }

    #[test]
    fn dot_noall_turns_the_channel_off_and_on_and_blocks_speaking() {
        let (mut realm, mut bow, _o, _rx) = pair(-1);
        assert!(notice_text(&dot(&mut realm, &mut bow, ".noall")).unwrap().contains("desativado"));
        assert!(notice_text(&dot(&mut realm, &mut bow, ".all hi")).unwrap().contains("desativado"));
        assert!(notice_text(&dot(&mut realm, &mut bow, ".noall")).unwrap().contains("ativado"));
    }

    #[test]
    fn dot_walkfast_turns_the_instant_walk_on_and_off_for_anyone() {
        let (mut realm, mut bow, _o, _rx) = pair(-1);
        dot(&mut realm, &mut bow, ".walkfast");
        assert!(realm.presence.moderation.has(CharacterId(1), Mark::WalkFast));
        dot(&mut realm, &mut bow, ".walkfast");
        assert!(!realm.presence.moderation.has(CharacterId(1), Mark::WalkFast));
    }

    #[test]
    fn dot_vip_tells_what_the_vip_gives() {
        let (mut realm, mut bow, _o, _rx) = pair(-1);
        assert!(notice_text(&dot(&mut realm, &mut bow, ".vip")).unwrap().contains("VIP"));
    }

    #[test]
    fn dot_banque_opens_the_bank_from_anywhere_once() {
        let (mut realm, mut bow, _o, _rx) = pair(-1);
        realm.inventories.give(&crate::bank::owner("conta"), 9101, 2, "");
        let first = dot(&mut realm, &mut bow, ".banque");
        assert!(matches!(first[0], ServerMessage::ExchangeStarted { .. }), "{first:?}");
        assert!(matches!(&first[1], ServerMessage::BankContents { items, .. } if items.len() == 1), "{first:?}");
        assert!(bow.bank);
        assert_eq!(dot(&mut realm, &mut bow, ".banque"), vec![ServerMessage::Nothing], "open already: nothing");
    }

    #[test]
    fn dot_transfert_moves_the_bag_to_the_bank_and_back() {
        let (mut realm, mut bow, _o, _rx) = pair(-1);
        let outside = dot(&mut realm, &mut bow, ".transfert");
        assert!(notice_text(&outside).unwrap().contains("banco"));
        realm.inventories.give("Bow", 9101, 3, "");
        realm.inventories.give("Bow", 491, 1, "");
        let worn = realm.inventories.give("Bow", 9102, 1, "");
        realm.inventories.set_position("Bow", worn, Some(1));
        dot(&mut realm, &mut bow, ".banque");
        let moved = dot(&mut realm, &mut bow, ".transfert");
        assert!(notice_text(&moved).unwrap().contains("1 objeto"), "{moved:?}");
        let vault = crate::bank::owner("conta");
        assert_eq!(realm.inventories.of(&vault).len(), 1);
        assert_eq!(realm.inventories.of("Bow").len(), 2, "the kept tool and the worn object stay");
        let back = dot(&mut realm, &mut bow, ".transfert bank");
        assert!(notice_text(&back).unwrap().contains("1 objeto"));
        assert!(realm.inventories.of(&vault).is_empty());
    }

    #[test]
    fn dot_master_pass_and_interval_answer_without_a_group_or_a_master() {
        let (mut realm, mut bow, _o, _rx) = pair(-1);
        assert!(notice_text(&dot(&mut realm, &mut bow, ".master")).unwrap().contains("nenhum grupo"));
        assert!(notice_text(&dot(&mut realm, &mut bow, ".pass")).unwrap().contains("não tem um mestre"));
        assert!(notice_text(&dot(&mut realm, &mut bow, ".interval 4")).unwrap().contains("mestre"));
        assert_eq!(dot(&mut realm, &mut bow, ".master Belle"), vec![ServerMessage::Nothing]);
    }
}
