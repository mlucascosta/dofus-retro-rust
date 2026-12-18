//! Gathering and crafting: skills, workshops and the craft window.

use super::*;

/// How long the game waits between the craft request and the craft (spec 45 §18.11).
const CRAFT_WAIT_MS: u64 = 500;

impl Session {
    /// `GA500<cell>;<skill>` (spec 45 §18.3): a craft skill opens the workshop; any other skill is a gathering.
    pub(super) fn use_skill(&mut self, cell: CellId, skill: u32, world: &mut World) -> Reply {
        if let Some(reply) = self.open_workshop(cell, skill, world) {
            return reply;
        }
        self.gather(cell, skill, world)
    }

    /// Opens the workshop for a craft skill when the character knows the job of the skill, the skill has recipes and the
    /// cell holds an object that is ready. `ECK3|<places>;<skill>` is the answer. None when the checks fail.
    pub(super) fn open_workshop(&mut self, cell: CellId, skill: u32, world: &mut World) -> Option<Reply> {
        let (Some(id), Some((map, _))) = (self.selected, self.place) else {
            return None;
        };
        let busy = self.fight.is_some() || self.talk.is_some() || self.shop.is_some() || self.craft.is_some();
        if busy || self.trading(world) || !gather::is_ready_at(world.gathering, world.maps, map, i32::from(cell.0)) {
            return None;
        }
        let graphic = world.gathering.objects.get(map, i32::from(cell.0)).map_or(0, |o| o.graphic);
        if !world.recipes.bench_offers(graphic, skill) {
            return None;
        }
        let known: Vec<u32> = world.gathering.jobs.saved(id.0).into_iter().map(|(job, _)| job).collect();
        for job in known {
            if !world.recipes.has_skill(job, skill) && !crate::forgemagic::is_magic_skill(skill) {
                continue;
            }
            let level = world.gathering.jobs.level(id.0, job);
            let Some(list) = gather::job_skill_list(job, level) else { continue };
            let Some(entry) = list.skills.iter().find(|s| s.skill == skill) else { continue };
            if entry.params[0] < 0 {
                continue;
            }
            let places = crafting::window_places(level);
            self.craft = Some(Crafting::new(job, skill, places));
            let opened = ServerMessage::CraftStarted { kind: EXCHANGE_CRAFT, slots: places, skill };
            return Some(Reply { messages: vec![opened], close: false });
        }
        None
    }

    /// `EMO+<item>|<quantity>` / `EMO-<item>|<quantity>` with a workshop open (spec 45 §18.4): puts a bag item in the
    /// window, or takes it back. Answered to the character only.
    pub(super) fn craft_item(&mut self, add: bool, item: u32, quantity: u32, world: &mut World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        if self.craft_due.is_some() {
            // The game takes puts and takes only while no craft is waiting.
            return Reply::default();
        }
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let in_bag = world
            .inventories
            .of(&owner)
            .into_iter()
            .find(|o| o.id == item && o.position.is_none())
            .map_or(0, |o| o.quantity);
        let Some(window) = self.craft.as_mut() else {
            return Reply::default();
        };
        let total = if add { window.add(item, quantity, in_bag) } else { window.take(item, quantity) };
        let Some(total) = total else {
            return Reply::default();
        };
        // Taking out leaves a rest that is told as a put with the total now; only an empty kind is told as a take.
        let item = TradeItem { add: add || total > 0, item, quantity: total, model: None, effects: String::new() };
        Reply { messages: vec![ServerMessage::TradeItem { mine: true, item }], close: false }
    }

    /// `EK` with a workshop open (spec 45 §18.11): the game does not craft at once; it waits half a second. Nothing is
    /// answered now, and a second `EK` while one waits is ignored.
    pub(super) fn craft_ask(&mut self, world: &mut World) -> Reply {
        if self.craft_due.is_none() {
            self.craft_due = Some(world.clock_ms.saturating_add(CRAFT_WAIT_MS));
        }
        Reply::default()
    }

    /// Whether a craft waits for its time.
    pub fn craft_waiting(&self) -> bool {
        self.craft_due.is_some()
    }

    /// The clock of the connection: when the waiting craft is due (server clock `world.clock_ms`), makes it and gives
    /// its packets; before that, nothing.
    pub fn craft_tick(&mut self, world: &mut World) -> Reply {
        match self.craft_due {
            Some(due) if due <= world.clock_ms => {
                self.craft_due = None;
                self.craft_ready(world)
            }
            _ => Reply::default(),
        }
    }

    /// `EK` with a workshop open (spec 45 §18.5 to §18.7, §18.10): the ingredients leave the bag one by one before the
    /// recipe is looked up; one that is not in the bag stops it with `EI`, and what already left stays out. Without a
    /// recipe the answer is `EI` and the window is emptied, the ingredients gone. With a recipe the result is drawn,
    /// the item (or the failure) is given, and the job gets its experience.
    pub(super) fn craft_ready(&mut self, world: &mut World) -> Reply {
        let (Some(id), Some(window)) = (self.selected, self.craft.clone()) else {
            return Reply::default();
        };
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        if crate::forgemagic::is_magic_skill(window.skill) {
            return self.forge_ready(id, &owner, window, world);
        }
        let impossible = ServerMessage::CraftResult(CraftResult::Impossible);
        let mut messages = Vec::new();
        let mut models = std::collections::BTreeMap::<u32, u32>::new();
        let mut halted = false;
        for (item, quantity) in &window.put {
            let held = world.inventories.of(&owner).into_iter().find(|o| o.id == *item && o.position.is_none());
            let Some(held) = held.filter(|o| o.quantity >= *quantity) else {
                halted = true;
                break;
            };
            match world.inventories.take(&owner, *item, *quantity) {
                Some(left) if left > 0 => messages.push(ServerMessage::ItemQuantity { id: *item, quantity: left }),
                _ => messages.push(ServerMessage::ItemRemoved(*item)),
            }
            models.insert(held.model, *quantity);
        }
        let (job, skill) = (window.job, window.skill);
        let made = if halted { None } else { world.recipes.made(job, skill, &models) };
        let sheet = |world: &World| gather_sheet(world.characters, world.items, id.0, false, &*world.inventories);
        let Some(made) = made.filter(|_| !halted) else {
            if !halted {
                messages.extend(sheet(world));
                if let Some(window) = self.craft.as_mut() {
                    window.put.clear();
                }
            }
            messages.push(impossible);
            self.save_craft(world);
            return Reply { messages, close: false };
        };
        messages.extend(sheet(world));
        let level = world.gathering.jobs.level(id.0, job);
        let kinds = window.kinds();
        let seed = world.clock_ms ^ (id.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ crafting::CRAFT_SALT;
        let chance = crafting::chance(level, kinds);
        let success = crafting::succeeds(level, skill, chance, crafting::roll(seed));
        if success {
            let before: Vec<u32> = world.inventories.of(&owner).iter().map(|i| i.id).collect();
            let new_id = world.inventories.create(world.items, &owner, made, 1, false, world.clock_ms);
            let stacks = before.contains(&new_id);
            if stacks {
                let total = world.inventories.of(&owner).into_iter().find(|i| i.id == new_id).map_or(0, |i| i.quantity);
                messages.push(ServerMessage::ItemQuantity { id: new_id, quantity: total });
            } else if let Some(item) = world.inventories.of(&owner).into_iter().find(|i| i.id == new_id) {
                messages.push(ServerMessage::ItemsAdded(vec![item]));
            }
            messages.extend(sheet(world));
            messages.push(ServerMessage::CraftResult(CraftResult::Made(made)));
        } else {
            messages.push(ServerMessage::CraftResult(CraftResult::Failed));
            messages.push(ServerMessage::Info { code: "0118".to_owned(), params: None });
        }
        let xp = crafting::experience(level, kinds);
        messages.extend(job_experience(world, id.0, job, xp));
        if let Some(window) = self.craft.as_mut() {
            window.put.clear();
        }
        self.save_craft(world);
        Reply { messages, close: false }
    }

    /// Writes the bag and the characters after a craft took or gave something.
    fn save_craft(&self, world: &mut World) {
        crate::persist::save(world);
    }

    /// `EV` with a workshop open: closes it. Nothing in the bag has changed, since the ingredients only leave it on a craft.
    pub(super) fn leave_craft(&mut self) -> Reply {
        self.craft = None;
        self.craft_due = None;
        Reply { messages: vec![ServerMessage::ExchangeEnded(String::new())], close: false }
    }

    /// `GA500<cell>;<skill>`: starts a gathering of the object of the cell (spec 45 §12.4). A failed check answers nothing.
    /// The packets go to everyone on the map, the actor included, in the order of the game.
    pub(super) fn gather(&mut self, cell: CellId, skill: u32, world: &mut World) -> Reply {
        let (Some(id), Some((map, _))) = (self.selected, self.place) else {
            return Reply::default();
        };
        if self.fight.is_some() {
            return Reply::default();
        }
        if skill == 0 && (map, i32::from(cell.0)) == PHOENIX_STATUE {
            return self.resurrect(id, world);
        }
        let Some(owner) = world.characters.get(id).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        // a full bag refuses the gathering and says so (spec 45 §13.5)
        if let Some(c) = world.characters.get(id) {
            if let ServerMessage::Pods { used, max } = pods_of(c, world.items, &*world.inventories) {
                if used >= max {
                    return Reply {
                        messages: vec![ServerMessage::ServerNotice(super::merchant::texts::BAG_FULL.into())],
                        close: false,
                    };
                }
            }
        }
        let who = Gatherer { character: id.0, owner: &owner, map };
        let env = Env { table: world.gather, maps: world.maps, items: world.items, inventories: &*world.inventories };
        let hour = gather::server_hour(world.clock_ms);
        let Some(messages) = gather::start(world.gathering, &env, &who, i32::from(cell.0), skill, world.clock_ms, hour)
        else {
            return Reply::default();
        };
        if let Some(conn) = self.link {
            for message in &messages {
                world.presence.send_to_others(conn, message.clone());
            }
        }
        Reply { messages, close: false }
    }
}

impl Session {
    /// `JO<place>|<options>|<slots>`: the player sets the options and the public places of a job; the answer is the `JO`
    /// of what was kept. A place with no job answers nothing (spec 45 §15).
    pub(super) fn job_options(&mut self, position: u32, options: u32, slots: u32, world: &mut World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        match world.gathering.jobs.set_options(id.0, position, options, slots) {
            Some(message) => {
                crate::persist::save_job_options(world);
                Reply { messages: vec![message], close: false }
            }
            None => Reply::default(),
        }
    }
}

/// The packets of a job getting `xp` experience: the skills and the level when it rises, and the progress.
pub(super) fn job_experience(world: &mut World, id: i64, job: u32, xp: u64) -> Vec<ServerMessage> {
    let mut messages = Vec::new();
    if xp > 0 {
        if let Some(gain) = world.gathering.jobs.add_xp(world.gather, id, job, xp) {
            if gain.levelled {
                let level = gain.progress.level;
                messages.extend(gather::job_skill_list(job, level).map(|s| ServerMessage::JobSkills(vec![s])));
                messages.push(ServerMessage::JobLevelUp { job, level });
                messages.extend(gather_sheet(world.characters, world.items, id, true, &*world.inventories));
                messages.extend(world.gathering.jobs.options_message(id, job));
            }
            messages.push(ServerMessage::JobProgress(vec![gain.progress]));
        }
    }
    messages
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::session::test_support::*;

    use retro_protocol::ids::Color;

    #[test]
    fn the_options_of_a_job_survive_a_restart() {
        let (mut realm, mut s, _rx) = fisher(5, 2188);
        let store = with_store(&mut realm);
        let kept = realm.handle(&mut s, "JO0|13|2").messages;
        assert!(matches!(kept[..], [ServerMessage::JobOptions { position: 0, options: 5, slots: 2 }]), "{kept:?}");
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.job_options, realm.gathering.jobs.option_rows());
        // the next start: the jobs come from the characters, then the options
        let mut book = crate::gather::JobBook::default();
        book.restore(&crate::jobs::GatherTable::default(), 1, &[(36, 0)]);
        assert_eq!(book.options_message(1, 36), Some(ServerMessage::JobOptions { position: 0, options: 0, slots: 0 }));
        book.restore_options(&loaded.job_options);
        assert_eq!(book.options_message(1, 36), Some(ServerMessage::JobOptions { position: 0, options: 5, slots: 2 }));
    }

    #[test]
    fn the_sure_fish_always_works_and_its_catch_is_an_item_and_its_experience() {
        let (mut realm, mut s, rx) = fisher(1, 2188);
        let start = realm.handle(&mut s, "GA500200;136").messages;
        // level 1 at the minimum 0: the time is 15 900 ms, and a working fishing takes half
        assert_eq!(action_duration(&start), 7_950);
        tick(&mut realm, 7_950);
        let got = without_frames(heard(&rx));
        assert!(
            got.iter().any(|m| matches!(m, ServerMessage::QuantityGained { actor: 1, quantity: 1..=2 })),
            "a catch of 1 or 2 units"
        );
        assert!(realm.inventories.of("Bow").into_iter().any(|i| i.model == 2187), "the sure_fish gives its fish");
        assert!(
            got.contains(&ServerMessage::JobProgress(vec![retro_protocol::inventory::JobProgress {
                job: 36,
                level: 1,
                experience: (0, 5, 100),
            }])),
            "the experience of the sure_fish"
        );
    }

    #[test]
    fn a_failed_fishing_takes_its_full_time_and_gives_nothing_while_a_working_one_gives_its_catch() {
        let (mut realm, mut s, rx) = fisher(30, 4001);
        // hour 12 of the server clock: a chance of 66.6 for a level from 30 (spec 45 §11); each attempt uses its own
        // instant, so each draw is its own; the first failure is checked, and the others must each give their catch
        let noon = 12 * 3_600_000u64;
        let mut seen_failure = false;
        for i in 0..200u64 {
            let now = noon + i * 1_000;
            realm.clock_ms = now;
            let cell = 200 + i as i32;
            let messages = realm.handle(&mut s, &format!("GA500{cell};124")).messages;
            let duration = action_duration(&messages);
            let full = 13_000;
            assert!(duration == full || duration == full / 2, "the time is full or half");
            tick(&mut realm, now + duration);
            let got = without_frames(heard(&rx));
            let rewarded = got.iter().any(|m| matches!(m, ServerMessage::QuantityGained { .. }));
            if duration == full {
                assert!(!rewarded, "a failed fishing gives nothing");
                assert!(!got.iter().any(|m| matches!(m, ServerMessage::JobProgress(_))), "and no experience");
                seen_failure = true;
                break;
            }
            assert!(rewarded, "a working fishing gives its catch");
        }
        assert!(seen_failure, "a failure in 200 attempts at 66.6 percent");
    }

    #[test]
    fn at_the_sure_hours_a_river_fish_always_works() {
        let (mut realm, mut s, _rx) = fisher(30, 4001);
        for (i, hour) in [23u64, 2, 6, 18].into_iter().enumerate() {
            let now = hour * 3_600_000;
            realm.clock_ms = now;
            let messages = realm.handle(&mut s, &format!("GA500{};124", 200 + i)).messages;
            assert_eq!(action_duration(&messages), 6_500, "hour {hour}: the chance is 100 and the time is halved");
            // the fishing ends before the next one starts: a character gathers one at a time
            tick(&mut realm, now + 6_500);
        }
    }

    #[test]
    fn a_fishing_needs_a_rod_of_its_skill_and_the_level_of_its_skill() {
        // an axe does not fish
        let (mut realm, mut s, _rx) = fisher(30, 2001);
        assert!(realm.handle(&mut s, "GA500200;124").messages.is_empty(), "an axe in hand");
        // a rod of the river fish works (4002 is in its list)
        let (mut realm, mut s, _rx) = fisher(30, 4002);
        assert!(!realm.handle(&mut s, "GA500200;124").messages.is_empty(), "a rod of the list");
        // the sure_fish takes its own rod only
        let (mut realm, mut s, _rx) = fisher(1, 4001);
        assert!(realm.handle(&mut s, "GA500200;136").messages.is_empty(), "the sure_fish does not take 4001");
        let (mut realm, mut s, _rx) = fisher(1, 2188);
        assert!(!realm.handle(&mut s, "GA500200;136").messages.is_empty(), "its own rod");
        // the level 10 fish is not for a fisher of level 9
        let (mut realm, mut s, _rx) = fisher(9, 4001);
        assert!(realm.handle(&mut s, "GA500200;125").messages.is_empty(), "level 9 is under the minimum 10");
        let (mut realm, mut s, _rx) = fisher(10, 4001);
        assert!(!realm.handle(&mut s, "GA500200;125").messages.is_empty(), "level 10 is enough");
    }

    #[test]
    fn entering_the_game_sends_the_skills_the_progress_and_the_options_of_the_jobs() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.gather = fishing_tables();
        realm.gathering.jobs.learn(1, 2, 1, 0);
        realm.gathering.jobs.learn(1, 36, 30, 2_000);
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(5, tx);
        let (mut s, got) = log_in_entry(&mut realm, 5);
        realm.handle(&mut s, "GI");
        let skills = got.iter().find_map(|m| match m {
            ServerMessage::JobSkills(list) => Some(list.clone()),
            _ => None,
        });
        let skills = skills.expect("the skills of the jobs");
        assert_eq!(skills.iter().map(|j| j.job).collect::<Vec<_>>(), vec![2, 36], "the woodcutter, then the fisher");
        assert!(
            got.contains(&ServerMessage::JobOptions { position: 0, options: 0, slots: 0 }),
            "the woodcutter's place"
        );
        assert!(got.contains(&ServerMessage::JobOptions { position: 1, options: 0, slots: 0 }), "the fisher's place");
        let sheet = got.iter().position(|m| matches!(m, ServerMessage::SelectedCharacter(_))).expect("the sheet");
        let jobs = got.iter().position(|m| matches!(m, ServerMessage::JobSkills(_))).unwrap();
        assert!(sheet < jobs, "the jobs come after the sheet");
        assert_eq!(got.last(), Some(&ServerMessage::LifeRegenInterval(2000)), "the entry ends with the interval");
    }

    #[test]
    fn a_craft_skill_on_a_cell_without_an_object_or_without_the_job_opens_nothing() {
        let (mut realm, mut s, _rx) = craftsman();
        assert!(realm.handle(&mut s, "GA500201;101").messages.is_empty(), "no object on the cell");
        assert!(s.craft.is_none());
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.recipes = craft_recipes();
        realm.maps.set_interactive(1001, vec![(200, 7500)]);
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(5, tx);
        let mut s = log_in(&mut realm, 5);
        realm.handle(&mut s, "GI");
        assert!(realm.handle(&mut s, "GA500200;101").messages.is_empty(), "the job is not known");
        assert!(s.craft.is_none());
    }

    #[test]
    fn a_single_kind_at_level_10_is_always_made_and_the_job_gets_its_experience() {
        let (mut realm, mut s, _rx) = craftsman();
        let ingredient = realm.inventories.give("Bow", 9101, 1, "");
        realm.handle(&mut s, "GA500200;101");
        let put = realm.handle(&mut s, &format!("EMO+{ingredient}|1"));
        assert!(matches!(
            put.messages.as_slice(),
            [ServerMessage::TradeItem { mine: true, item: TradeItem { add: true, quantity: 1, .. } }]
        ));
        let made = realm.craft_after_wait(&mut s);
        assert!(made.messages.contains(&ServerMessage::CraftResult(CraftResult::Made(9001))));
        assert!(made.messages.contains(&ServerMessage::ItemRemoved(ingredient)));
        assert!(made.messages.iter().any(|m| matches!(m, ServerMessage::ItemsAdded(v) if v[0].model == 9001)));
        assert!(made.messages.iter().any(|m| matches!(m, ServerMessage::JobProgress(_))), "the job gets experience");
        assert_eq!(bag_of_bow(&realm), vec![(9001, 1)], "the ingredient is gone, the item is in the bag");
        assert_eq!(realm.gathering.jobs.saved(1).iter().find(|(j, _)| *j == 2).map(|(_, xp)| *xp), Some(1));
    }

    #[test]
    fn a_missing_recipe_takes_the_ingredients_empties_the_window_and_answers_ei() {
        let (mut realm, mut s, _rx) = craftsman();
        let first = realm.inventories.give("Bow", 9101, 1, "");
        let second = realm.inventories.give("Bow", 9102, 1, "");
        realm.handle(&mut s, "GA500200;101");
        realm.handle(&mut s, &format!("EMO+{first}|1"));
        realm.handle(&mut s, &format!("EMO+{second}|1"));
        realm.recipes = Recipes::parse("2:101:9001:9101*1\n").expect("parses");
        let refused = realm.craft_after_wait(&mut s);
        assert_eq!(refused.messages.last(), Some(&ServerMessage::CraftResult(CraftResult::Impossible)));
        assert!(refused.messages.contains(&ServerMessage::ItemRemoved(first)), "the ingredients left the bag first");
        assert!(refused.messages.contains(&ServerMessage::ItemRemoved(second)));
        assert!(s.craft.as_ref().is_some_and(|w| w.put.is_empty()), "the window is emptied");
        assert!(bag_of_bow(&realm).is_empty(), "the ingredients are gone");
    }

    #[test]
    fn a_missing_ingredient_in_the_middle_stops_the_craft_and_keeps_what_was_taken() {
        let (mut realm, mut s, _rx) = craftsman();
        let first = realm.inventories.give("Bow", 9101, 1, "");
        let second = realm.inventories.give("Bow", 9102, 1, "");
        let third = realm.inventories.give("Bow", 9103, 1, "");
        realm.handle(&mut s, "GA500200;101");
        for item in [first, second, third] {
            realm.handle(&mut s, &format!("EMO+{item}|1"));
        }
        realm.inventories.take("Bow", second, 1);
        let stopped = realm.craft_after_wait(&mut s);
        assert_eq!(
            stopped.messages,
            vec![ServerMessage::ItemRemoved(first), ServerMessage::CraftResult(CraftResult::Impossible)],
            "the first leaves, then EI, and the third is not looked at"
        );
        assert_eq!(bag_of_bow(&realm), vec![(9103, 1)], "the first is gone, the third stays");
        assert_eq!(s.craft.as_ref().map(|w| w.put.len()), Some(3), "the window is not emptied");
    }

    #[test]
    fn the_window_opens_with_the_level_over_20_plus_4_places_and_a_kind_beyond_them_goes_in() {
        let (mut realm, mut s, _rx) = craftsman();
        let opened = realm.handle(&mut s, "GA500200;101");
        assert!(matches!(opened.messages.as_slice(), [ServerMessage::CraftStarted { slots: 4, .. }]), "level 10");
        let items: Vec<u32> = (9201..9206).map(|m| realm.inventories.give("Bow", m, 1, "")).collect();
        for item in &items {
            let put = realm.handle(&mut s, &format!("EMO+{item}|1"));
            assert_eq!(put.messages.len(), 1, "every kind goes in, five kinds in four places");
        }
        assert_eq!(s.craft.as_ref().map(|w| w.kinds()), Some(5));
    }

    #[test]
    fn two_puts_may_pass_the_bag_together_but_each_is_cut_to_it_and_the_craft_then_answers_ei() {
        let (mut realm, mut s, _rx) = craftsman();
        let item = realm.inventories.give("Bow", 9101, 2, "");
        realm.handle(&mut s, "GA500200;101");
        let first = realm.handle(&mut s, &format!("EMO+{item}|9"));
        assert!(matches!(
            first.messages.as_slice(),
            [ServerMessage::TradeItem { item: TradeItem { quantity: 2, .. }, .. }]
        ));
        let second = realm.handle(&mut s, &format!("EMO+{item}|9"));
        assert!(
            matches!(
                second.messages.as_slice(),
                [ServerMessage::TradeItem { item: TradeItem { quantity: 4, .. }, .. }]
            ),
            "the second packet is cut to the bag (2) and added to the window (2)"
        );
        let craft = realm.craft_after_wait(&mut s);
        assert_eq!(
            craft.messages,
            vec![ServerMessage::CraftResult(CraftResult::Impossible)],
            "the bag has 2, the window 4"
        );
        assert_eq!(bag_of_bow(&realm), vec![(9101, 2)], "nothing left the bag");
    }

    #[test]
    fn taking_out_tells_the_rest_as_a_put_and_an_empty_kind_as_a_take_and_too_much_is_ignored() {
        let (mut realm, mut s, _rx) = craftsman();
        let item = realm.inventories.give("Bow", 9101, 5, "");
        realm.handle(&mut s, "GA500200;101");
        realm.handle(&mut s, &format!("EMO+{item}|5"));
        assert!(realm.handle(&mut s, &format!("EMO-{item}|6")).messages.is_empty(), "more than the window holds");
        let rest = realm.handle(&mut s, &format!("EMO-{item}|2"));
        assert!(matches!(
            rest.messages.as_slice(),
            [ServerMessage::TradeItem { item: TradeItem { add: true, quantity: 3, .. }, .. }]
        ));
        let none = realm.handle(&mut s, &format!("EMO-{item}|3"));
        assert!(matches!(
            none.messages.as_slice(),
            [ServerMessage::TradeItem { item: TradeItem { add: false, .. }, .. }]
        ));
    }

    #[test]
    fn the_craft_answers_nothing_for_half_a_second_and_then_gives_the_packets() {
        let (mut realm, mut s, _rx) = craftsman();
        let ingredient = realm.inventories.give("Bow", 9101, 1, "");
        realm.handle(&mut s, "GA500200;101");
        realm.handle(&mut s, &format!("EMO+{ingredient}|1"));
        realm.clock_ms = 10_000;
        assert!(realm.handle(&mut s, "EK").messages.is_empty(), "nothing at once");
        assert!(s.craft_waiting());
        assert_eq!(bag_of_bow(&realm), vec![(9101, 1)], "the bag is not touched while it waits");
        realm.clock_ms = 10_499;
        assert!(realm.craft_tick(&mut s).messages.is_empty(), "499 ms is too early");
        realm.clock_ms = 10_500;
        let made = realm.craft_tick(&mut s);
        assert!(made.messages.contains(&ServerMessage::CraftResult(CraftResult::Made(9001))));
        assert!(!s.craft_waiting());
        assert!(realm.craft_tick(&mut s).messages.is_empty(), "made once");
    }

    #[test]
    fn while_a_craft_waits_puts_and_a_second_ek_are_ignored_and_leaving_cancels_it() {
        let (mut realm, mut s, _rx) = craftsman();
        let first = realm.inventories.give("Bow", 9101, 1, "");
        let second = realm.inventories.give("Bow", 9102, 1, "");
        realm.handle(&mut s, "GA500200;101");
        realm.handle(&mut s, &format!("EMO+{first}|1"));
        realm.handle(&mut s, "EK");
        assert!(realm.handle(&mut s, &format!("EMO+{second}|1")).messages.is_empty(), "no puts while it waits");
        assert!(realm.handle(&mut s, "EK").messages.is_empty());
        realm.handle(&mut s, "EV");
        assert!(!s.craft_waiting(), "leaving cancels it");
        realm.clock_ms += 1_000;
        assert!(realm.craft_tick(&mut s).messages.is_empty());
        assert_eq!(bag_of_bow(&realm).len(), 2, "nothing was made or taken");
    }

    #[test]
    fn the_chance_counts_the_level_over_20_plus_3_places_and_not_the_window_places() {
        // level 20 opens a window of 5 places but gives 4 places to the chance: two kinds are sure, three are not
        assert_eq!(crafting::chance(20, 2), 100);
        assert_eq!(crafting::chance(20, 3), crafting::base_chance(20));
    }

    #[test]
    fn a_woodcutter_with_an_axe_cuts_the_tree_gets_the_wood_and_the_tree_comes_back() {
        let (mut realm, mut s, rx) = woodcutter();
        let start = realm.handle(&mut s, "GA500200;6").messages;
        assert_eq!(
            start,
            vec![
                tree_frame(2),
                ServerMessage::GameAction { action: Some(0), kind: 501, fields: vec!["1".into(), "200,11900".into()] },
            ],
            "locked, then the action of 11.9 s (level 1, minimum 0)"
        );
        assert!(heard(&rx).is_empty(), "the actor hears its own packets from the reply, not from the map");
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "the tree is locked now");

        tick(&mut realm, 11_899);
        assert!(heard(&rx).is_empty(), "nothing before the duration");
        tick(&mut realm, 11_900);
        let got = heard(&rx);
        let quantity = got
            .iter()
            .find_map(|m| match m {
                ServerMessage::QuantityGained { actor: 1, quantity } => Some(*quantity),
                _ => None,
            })
            .expect("the gain is shown on the map");
        assert!((1..=2).contains(&quantity), "1 to 2 + difference / 5 with difference 1");
        assert!(got.contains(&ServerMessage::JobProgress(vec![retro_protocol::inventory::JobProgress {
            job: 2,
            level: 1,
            experience: (0, 10, 100),
        }])));
        assert_eq!(frames(&got), vec![3], "in use after the reward");
        let wood = realm.inventories.of("Bow").into_iter().find(|i| i.model == 303).map(|i| i.quantity);
        assert_eq!(wood, Some(quantity), "the wood is in the bag");

        tick(&mut realm, 12_532);
        assert!(heard(&rx).is_empty());
        tick(&mut realm, 12_533);
        assert_eq!(frames(&heard(&rx)), vec![4], "not ready after the animation of 633 ms");

        // the respawn is drawn from 6000 to 10000 ms after the reward; then the tree readies for 1000 ms
        let mut seen = Vec::new();
        for ms in 12_534..=23_000 {
            tick(&mut realm, ms);
            seen.extend(frames(&heard(&rx)).into_iter().map(|f| (ms, f)));
        }
        let [(readying_at, 5), (ready_at, 1)] = seen[..] else { panic!("readying then ready, got {seen:?}") };
        assert!((17_900..=21_900).contains(&readying_at), "respawn of 6000 to 10000 ms after the reward at 11900");
        assert_eq!(ready_at, readying_at + 1000);

        let again = realm.handle(&mut s, "GA500200;6").messages;
        assert_eq!(again.first(), Some(&tree_frame(2)), "the tree can be cut again");
    }

    #[test]
    fn a_harvest_that_levels_the_job_up_sends_the_level_then_the_sheet_then_the_progress() {
        let (mut realm, mut s, rx) = woodcutter();
        realm.gathering.jobs.learn(1, 2, 1, 95);
        realm.handle(&mut s, "GA500200;6");
        tick(&mut realm, 11_900);
        let [ServerMessage::ItemsAdded(_), ServerMessage::Info { .. }, ServerMessage::QuantityGained { actor: 1, .. }, ServerMessage::JobSkills(list), ServerMessage::JobLevelUp { job: 2, level: 2 }, ServerMessage::Stats(_), ServerMessage::Pods { .. }, ServerMessage::JobOptions { position: 0, options: 0, slots: 0 }, ServerMessage::JobProgress(progress)] =
            &without_frames(heard(&rx))[..]
        else {
            panic!("the reward, then the skills (JS), the level (JN), the sheet and the pods, the options (JO), then the progress (JX)");
        };
        assert_eq!(list.iter().map(|j| j.job).collect::<Vec<_>>(), vec![2], "the job that went up, at its new level");
        assert_eq!(
            progress,
            &vec![retro_protocol::inventory::JobProgress { job: 2, level: 2, experience: (100, 105, 300) }]
        );
    }

    #[test]
    fn cancelling_or_leaving_the_map_does_not_stop_the_harvest_and_the_reward_follows_the_character() {
        let (mut realm, mut s, rx) = woodcutter();
        realm.handle(&mut s, "GA500200;6");
        assert!(realm.handle(&mut s, "GKE0|200").messages.is_empty(), "a cancel has no answer and stops nothing");
        // the character goes to map 1002 before the end: the object is told to map 1001 only
        let actor = retro_protocol::map::Actor::character(
            1,
            "Bow",
            2,
            0,
            CellId(40),
            1,
            retro_protocol::ids::SpriteId(2),
            [Color::NONE; 3],
            &[],
        );
        realm.presence.enter(5, 1002, CharacterId(1), actor);
        tick(&mut realm, 11_900);
        let got = heard(&rx);
        assert!(frames(&got).is_empty(), "nobody on map 1001 is told, the character is on 1002");
        assert!(
            got.iter().any(|m| matches!(m, ServerMessage::QuantityGained { actor: 1, .. })),
            "the reward and its notice still reach the character"
        );
        assert!(realm.inventories.of("Bow").iter().any(|i| i.model == 303), "the wood is in the bag");
    }

    #[test]
    fn a_harvest_ends_in_the_bag_when_the_character_has_disconnected() {
        let (mut realm, mut s, _rx) = woodcutter();
        realm.handle(&mut s, "GA500200;6");
        realm.presence.close(5);
        tick(&mut realm, 11_900);
        assert!(realm.inventories.of("Bow").iter().any(|i| i.model == 303), "the wood is in the bag");
    }

    #[test]
    fn a_job_and_its_experience_are_back_after_a_log_out_and_a_new_start() {
        let (characters, store) = crate::persist::testing::stored("conta:Bow:2:0:5:-1:-1:-1\n");
        let (mut realm, mut s, _rx) = woodcutter();
        realm.characters = characters;
        realm.gathering.jobs = crate::gather::JobBook::default();
        realm.gathering.jobs.learn(1, 2, 1, 0);
        realm.handle(&mut s, "GA500200;6");
        tick(&mut realm, 11_900);
        let gathered = realm.gathering.jobs.saved(1);
        assert!(gathered[0].1 > 0, "the harvest gives experience to the job");
        disconnect(&mut realm, &mut s);

        // a new start reads the store: the job and its experience come back, and the game sends them on entering
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.characters.get(CharacterId(1)).unwrap().jobs, gathered);
        let mut newer = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        newer.gather = woodcutting_tables();
        newer.characters = loaded.characters;
        crate::gather::restore_jobs(&mut newer.gathering.jobs, &newer.gather, newer.characters.all());
        assert_eq!(newer.gathering.jobs.saved(1), gathered);
        let (tx, _rx) = std::sync::mpsc::channel();
        newer.presence.open(5, tx);
        let (_s2, entering) = log_in_entry(&mut newer, 5);
        assert!(
            entering.iter().any(|m| matches!(m, ServerMessage::JobProgress(v)
                if v.iter().any(|p| p.job == 2 && p.level == newer.gathering.jobs.level(1, 2) && p.experience.1 == gathered[0].1 as i64))),
            "the progress of the job is sent on entering"
        );
    }

    #[test]
    fn the_gathering_needs_an_axe_a_job_a_skill_an_object_and_a_ready_cell() {
        let (mut realm, mut s, rx) = woodcutter();
        let axe = realm.inventories.of("Bow").into_iter().find(|i| i.model == 2001).unwrap().id;

        assert!(realm.inventories.set_position("Bow", axe, None));
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "no axe in hand");
        assert!(realm.inventories.set_position("Bow", axe, Some(retro_protocol::inventory::slot::WEAPON)));

        realm.gathering.jobs = crate::gather::JobBook::default();
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "the job is not known");
        realm.gathering.jobs.learn(1, 2, 0, 0);
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "level 0 is not known either");
        realm.gathering.jobs.learn(1, 2, 1, 0);

        assert!(realm.handle(&mut s, "GA500200;7").messages.is_empty(), "a skill the object does not take");
        assert!(realm.handle(&mut s, "GA500201;6").messages.is_empty(), "a cell without an object");
        assert!(heard(&rx).is_empty(), "a refusal sends nothing to anyone");

        assert!(!realm.handle(&mut s, "GA500200;6").messages.is_empty(), "all the checks pass now");
    }

    #[test]
    fn a_wrong_tool_is_refused_and_a_character_entering_the_map_is_told_the_objects_out_of_ready() {
        let (mut realm, mut s, _rx) = woodcutter();
        let axe = realm.inventories.of("Bow").into_iter().find(|i| i.model == 2001).unwrap().id;
        assert!(realm.inventories.set_position("Bow", axe, None));
        let pick = realm.inventories.give("Bow", 2002, 1, "");
        assert!(realm.inventories.set_position("Bow", pick, Some(retro_protocol::inventory::slot::WEAPON)));
        assert!(realm.handle(&mut s, "GA500200;6").messages.is_empty(), "a pickaxe does not cut wood");

        assert!(realm.inventories.set_position("Bow", pick, None));
        assert!(realm.inventories.set_position("Bow", axe, Some(retro_protocol::inventory::slot::WEAPON)));
        assert!(!realm.handle(&mut s, "GA500200;6").messages.is_empty());

        let mut again = Session::new(SERVER);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut again, &format!("AT{ticket}"));
        realm.handle(&mut again, "AS1");
        realm.handle(&mut again, "GC1");
        let entered = realm.handle(&mut again, "GI").messages;
        assert!(entered.contains(&tree_frame(2)), "the locked tree comes in the map content");
    }
}
