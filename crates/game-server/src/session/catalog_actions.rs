//! The numbered actions of the catalog tables (spec 46 §30): what a map does when a fight of a kind ends on it
//! (`acoes-fim-luta.txt`), what an object does when it is used (`acoes-objeto.txt`) and the morphs (`morfos.txt`).
//!
//! Both tables name the actions by the game's numbers; here each number that has an effect becomes a [`Step`], and the
//! steps run for one character. A teleport is not made here: the caller makes it (a fight sends its winners to the place
//! when it ends, an object sends the character through the same map change as the dialogs).

use super::dialog::{give_items, give_kamas, im_message, job_refusal, learn_job_messages, JobRefusal};
use super::*;

/// One effect of an action row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    Teleport {
        map: u32,
        cell: i32,
    },
    SavePoint,
    Kamas(i64),
    Items {
        model: u32,
        quantity: i64,
    },
    StartQuest(u32),
    AdvanceQuest(u32),
    Morph(u32),
    Unmorph,
    /// Type 6: learns the spell at `level` (refused for an unknown spell or one already known).
    LearnSpell {
        spell: u32,
        level: u8,
    },
    /// Type 14: learns the job at level 1, with the rules of the job master (refused when they say no).
    LearnJob(u32),
    /// Type 9: forgets the job (refused when it is not known).
    ForgetJob(u32),
    /// Type 13: learns the emote (refused when it is known).
    Emote(u32),
    /// Type 24: teleports, but only a character with a side and only to a map whose subarea is held by that side.
    SideTeleport {
        map: u32,
        cell: i32,
    },
}

/// The map where the spell of type 6 is learned at its last level instead of the first.
const MAX_SPELL_LEVEL_MAP: u32 = 10129;

/// The item the job 27 asks for in the bag (it is only checked, not spent).
const JOB_27: u32 = 27;
const JOB_27_ITEM: u32 = 966;

fn number(text: &str) -> Option<i64> {
    text.trim().parse().ok()
}

fn pair(args: &str) -> Option<(i64, i64)> {
    let (a, b) = args.split_once(',')?;
    Some((number(a)?, number(b)?))
}

fn place(args: &str) -> Option<Step> {
    let (map, cell) = pair(args)?;
    Some(Step::Teleport { map: u32::try_from(map).ok()?, cell: i32::try_from(cell).ok()? })
}

fn items(args: &str) -> Option<Step> {
    let (model, quantity) = pair(args)?;
    Some(Step::Items { model: u32::try_from(model).ok()?, quantity })
}

/// The step of a row of `acoes-fim-luta.txt` (the numbers of the game's action list): 0 and 2 teleport (`map,cell`), 4
/// kamas, 5 objects (`model,quantity`), 7 the save point, 24 morph (the number of the morph), 25 back to the own figure,
/// 40 starts a quest and 42 moves a quest on (`quest;step`). Any other number has no effect here.
pub(crate) fn end_step(action: i64, args: &str) -> Option<Step> {
    match action {
        0 | 2 => place(args),
        4 => Some(Step::Kamas(number(args)?)),
        5 => items(args),
        7 => Some(Step::SavePoint),
        24 => Some(Step::Morph(u32::try_from(number(args)?).ok()?)),
        25 => Some(Step::Unmorph),
        40 => Some(Step::StartQuest(u32::try_from(number(args)?).ok()?)),
        42 => Some(Step::AdvanceQuest(u32::try_from(number(args.split(';').next()?)?).ok()?)),
        _ => None,
    }
}

/// The steps of a row of `acoes-objeto.txt`: its types are joined by `;` and its arguments by `|`, one argument for each
/// type (the last one is kept for the types that come after it). 0 teleports (`map,cell`), 1 goes to the save point, 2
/// gives kamas, 6 learns a spell (at level 6 on map 10129, else at level 1), 9 forgets a job, 13 learns an emote, 14 learns
/// a job, 24 teleports a character that has a side to a place held by its side and 26 gives objects (`model,quantity`).
/// `map` is where the character stands. The types 22 and 23 (prisms) are answered before the table is read
/// (`prism_place`, `prism_recall`); 25 (a group of monsters) is not read: the arguments of every row in the pack have
/// no group after the `@` the game looks for. Any other type has no effect here.
pub(crate) fn object_steps(kinds: &str, args: &str, map: u32) -> Vec<Step> {
    let parts: Vec<&str> = args.split('|').collect();
    kinds
        .split(';')
        .enumerate()
        .filter_map(|(turn, kind)| {
            let arg = parts.get(turn).or(parts.last()).copied().unwrap_or("");
            let whole = || u32::try_from(number(arg)?).ok();
            match number(kind)? {
                0 => place(arg),
                1 => Some(Step::SavePoint),
                2 => Some(Step::Kamas(number(arg)?)),
                6 => Some(Step::LearnSpell { spell: whole()?, level: if map == MAX_SPELL_LEVEL_MAP { 6 } else { 1 } }),
                9 => Some(Step::ForgetJob(whole()?)),
                13 => Some(Step::Emote(whole()?)),
                14 => Some(Step::LearnJob(whole()?)),
                24 => match place(arg)? {
                    Step::Teleport { map, cell } => Some(Step::SideTeleport { map, cell }),
                    _ => None,
                },
                26 => items(arg),
                _ => None,
            }
        })
        .collect()
}

/// What the steps did: the place the character is to go to (the last teleport) and what it is told.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Done {
    pub place: Option<(u32, i32)>,
    pub messages: Vec<ServerMessage>,
    /// A step said no: the steps after it did not run, and an object that ran them is not spent.
    pub refused: bool,
}

/// Runs the `steps` for the character `hero`.
pub(crate) fn run_steps(world: &mut World, hero: CharacterId, steps: &[Step]) -> Done {
    let mut done = Done::default();
    for step in steps {
        match step {
            Step::Teleport { map, cell } => {
                if world.maps.get(*map).is_some() {
                    done.place = Some((*map, *cell));
                }
            }
            Step::SavePoint => {
                let start = world.start_of(hero);
                done.place = world.characters.save_point_or(hero, start).filter(|p| world.maps.get(p.0).is_some());
            }
            Step::Kamas(amount) => done.messages.extend(give_kamas(world, hero, *amount)),
            Step::Items { model, quantity } => done.messages.extend(give_items(world, hero, *model, *quantity)),
            Step::StartQuest(quest) => {
                let level = world.characters.get(hero).map_or(1, |c| c.level);
                if world.quest_books.level_ok(*quest, level) && world.quest_books.begin(hero, *quest).is_some() {
                    done.messages.push(im_message("054", Some(quest.to_string())));
                }
            }
            Step::AdvanceQuest(quest) => {
                world.quest_books.advance(hero, *quest);
            }
            Step::Morph(id) => done.messages.extend(wear_full_morph(world, hero, *id)),
            Step::Unmorph => done.messages.extend(take_off_full_morph(world, hero)),
            Step::LearnSpell { spell, level } => match learn_spell(world, hero, *spell, *level) {
                Some(message) => done.messages.push(message),
                None => done.refused = true,
            },
            Step::LearnJob(job) => match learn_job(world, hero, *job) {
                Ok(messages) => done.messages.extend(messages),
                Err(messages) => {
                    done.messages.extend(messages);
                    done.refused = true;
                }
            },
            Step::ForgetJob(job) => {
                if world.gathering.jobs.unlearn(hero.0, *job) {
                    done.messages.push(ServerMessage::JobForgotten(*job));
                    if let Some(c) = world.characters.get(hero) {
                        done.messages
                            .push(ServerMessage::Stats(sheet(c, &worn_bonus(c, world.inventories, world.items))));
                    }
                } else {
                    done.messages.push(im_message(&format!("149{job}"), None));
                    done.refused = true;
                }
            }
            Step::Emote(emote) => {
                let known = world.presence.edits.emotes_of(hero.0) & (1u64 << emote.saturating_sub(1).min(63)) != 0;
                match world.presence.edits.add_emote(hero.0, *emote).filter(|_| !known) {
                    Some(mask) => done.messages.push(ServerMessage::EmoteList { mask, rest: "0".into() }),
                    None => done.refused = true,
                }
            }
            Step::SideTeleport { map, cell } => {
                let side = world.characters.get(hero).map_or(0, |c| c.standing.side);
                if !matches!(side, 1 | 2) {
                    done.refused = true;
                } else {
                    let held = world
                        .presence
                        .map_subareas
                        .get(map)
                        .is_some_and(|subarea| world.presence.conquest.side_of(*subarea) == side);
                    if held && world.maps.get(*map).is_some() {
                        done.place = Some((*map, *cell));
                    }
                }
            }
        }
        if done.refused {
            break;
        }
    }
    done
}

/// The character takes the full morph `id` of the table (spec 46 §30): the figure shows on the map, the spell list is
/// the morph's (the class's is kept and comes back with the figure) and a morph with a stat list imposes its sheet, life
/// full. The character is told with the new `SL` and `As`. A ghost refuses with `Im1185`; a morph the table does not have
/// changes nothing.
pub(crate) fn wear_full_morph(world: &mut World, hero: CharacterId, id: u32) -> Vec<ServerMessage> {
    let Some(morph) = world.presence.catalog.morphs.iter().find(|m| m.id == id).cloned() else { return Vec::new() };
    let Some(c) = world.characters.get(hero) else { return Vec::new() };
    if c.energy == 0 {
        return vec![im_message("1185", None)];
    }
    let own = figure(c).0;
    let stats = morph.imposed_stats();
    if let Some(c) = world.characters.get_mut(hero) {
        c.life = stats.as_ref().filter(|m| m.own_stats).map(|m| m.life).or(c.life);
        c.full_morph = Some(crate::characters::FullMorph { id, spells: morph.spell_list(), stats });
    }
    world.presence.show_morph(hero, u32::try_from(morph.gfx).ok(), own);
    sheets_of(world, hero)
}

/// The character takes its own figure, spells and sheet back (the morph's list and stats go away).
pub(crate) fn take_off_full_morph(world: &mut World, hero: CharacterId) -> Vec<ServerMessage> {
    let Some(c) = world.characters.get_mut(hero) else { return Vec::new() };
    let had = c.full_morph.take().is_some();
    let own = figure(c).0;
    world.presence.show_morph(hero, None, own);
    if had {
        sheets_of(world, hero)
    } else {
        Vec::new()
    }
}

/// `SL` and `As` of the character as they stand now.
fn sheets_of(world: &World, hero: CharacterId) -> Vec<ServerMessage> {
    let Some(c) = world.characters.get(hero) else { return Vec::new() };
    let worn = worn_bonus(c, world.inventories, world.items);
    vec![login::learned(world, c), ServerMessage::Stats(sheet(c, &worn))]
}

/// The character learns the spell at `level`: the line of the spell exists and the character does not know it yet. The
/// notice is `Im03;<spell>`. None when it is refused.
fn learn_spell(world: &mut World, hero: CharacterId, spell: u32, level: u8) -> Option<ServerMessage> {
    world.spells.table.level(spell, level)?;
    let c = world.characters.get_mut(hero)?;
    let known = c.known_spells(&world.spells.classes).iter().any(|k| k.spell == spell)
        || c.spell_levels.iter().any(|(s, _)| *s == spell);
    if known {
        return None;
    }
    c.spell_levels.push((spell, level));
    Some(ServerMessage::Info { code: "03".into(), params: Some(spell.to_string()) })
}

/// The character learns the job at level 1 by the rules of the job master. Refused: the notice of the rule, if it has one.
fn learn_job(world: &mut World, hero: CharacterId, job: u32) -> Result<Vec<ServerMessage>, Vec<ServerMessage>> {
    let Some(owner) = world.characters.get(hero).map(|c| c.name.clone()) else { return Err(Vec::new()) };
    match job_refusal(&world.gathering.jobs, hero.0, job) {
        None => {}
        Some(JobRefusal::Unknown) => return Err(Vec::new()),
        Some(JobRefusal::Known | JobRefusal::BaseTooLow) => return Err(vec![im_message("111", None)]),
        Some(JobRefusal::Full) => return Err(vec![im_message("19", None)]),
        Some(JobRefusal::Level) => return Err(vec![im_message("18", Some("30".to_owned()))]),
    }
    let mut messages = Vec::new();
    if job == JOB_27 {
        if !world.inventories.of(&owner).iter().any(|i| i.model == JOB_27_ITEM) {
            return Err(Vec::new());
        }
        messages.push(im_message("022", Some(format!("{JOB_27_ITEM}~1"))));
    }
    messages.extend(learn_job_messages(world, hero, &owner, job));
    Ok(messages)
}

/// The fight kind of the table (`acoes-fim-luta.txt`, second field) of a finished fight: 0 a duel, 1 an attack between
/// sides, 4 monsters, 5 a collector.
pub(crate) fn fight_kind(fight: &Fight) -> i64 {
    match fight.pvp {
        Some(crate::pvp::PvpKind::Challenge) => 0,
        Some(crate::pvp::PvpKind::Aggression) => 1,
        None if fight.collector.is_some() => 5,
        None => 4,
    }
}

/// The actions the end of a fight of `kind` on `map` runs for the winner `hero`, in the order of the table. A row whose
/// condition does not hold for the character is left out.
pub(crate) fn end_of_fight(world: &mut World, map: u32, kind: i64, hero: CharacterId) -> Done {
    let Some(c) = world.characters.get(hero) else { return Done::default() };
    let facts = facts_of(
        c,
        &worn_bonus(c, world.inventories, world.items),
        world.inventories,
        world.quest_books,
        &world.gathering.jobs,
    );
    let steps: Vec<Step> = world
        .presence
        .catalog
        .end_fights
        .iter()
        .filter(|row| row.map == map && row.fight_type == kind && crate::conditions::holds(&row.cond, &facts))
        .filter_map(|row| end_step(row.action, &row.args))
        .collect();
    run_steps(world, hero, &steps)
}

impl Session {
    /// The object `model` has rows in `acoes-objeto.txt`: they run for the character, the object is spent when one of them
    /// did something, and a teleport changes the map. None when the table has no step for the model.
    pub(super) fn object_action(&mut self, id: u32, model: u32, world: &mut World) -> Option<Reply> {
        let hero = self.selected?;
        let here = self.place.map_or(0, |p| p.0);
        let steps: Vec<Step> = world
            .presence
            .catalog
            .object_actions
            .get(&model)?
            .iter()
            .flat_map(|row| object_steps(&row.kind, &row.args, here))
            .collect();
        if steps.is_empty() {
            return None;
        }
        let owner = world.characters.get(hero)?.name.clone();
        let done = run_steps(world, hero, &steps);
        if done.refused {
            return Some(Reply { messages: done.messages, close: false });
        }
        let left = world.inventories.take(&owner, id, 1)?;
        let mut messages = vec![if left == 0 {
            ServerMessage::ItemRemoved(id)
        } else {
            ServerMessage::ItemQuantity { id, quantity: left }
        }];
        messages.extend(done.messages);
        if let Some((map, cell)) = done.place {
            messages.extend(self.teleport_messages(map, cell, world));
        }
        crate::persist::save(world);
        Some(Reply { messages, close: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogs::{parse_end_fights, parse_morphs, parse_object_actions};
    use crate::session::test_support::*;

    #[test]
    fn the_numbers_of_the_two_tables_become_steps() {
        assert_eq!(end_step(0, "625,332"), Some(Step::Teleport { map: 625, cell: 332 }));
        assert_eq!(end_step(42, "979;2"), Some(Step::AdvanceQuest(979)));
        assert_eq!(end_step(24, "6"), Some(Step::Morph(6)));
        assert_eq!(end_step(525, "1"), None, "a number with no effect here");
        assert_eq!(
            object_steps("2;26", "300|9101,2", 0),
            vec![Step::Kamas(300), Step::Items { model: 9101, quantity: 2 }]
        );
        assert_eq!(object_steps("0", "1002,100", 0), vec![Step::Teleport { map: 1002, cell: 100 }]);
        assert_eq!(object_steps("7", "1", 0), vec![], "a type with no effect here");
    }

    #[test]
    fn an_object_with_rows_runs_them_is_spent_and_a_teleport_changes_the_map() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        realm.presence.catalog.object_actions =
            parse_object_actions("9201:2;26:300|9101,2\n9202:0:1002,100\n").unwrap();
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let name = realm.characters.get(id).expect("the character").name.clone();
        let gift = realm.inventories.give(&name, 9201, 1, "");
        let said = realm.handle(&mut s, &format!("OU{gift}")).messages;
        assert_eq!(said[0], ServerMessage::ItemRemoved(gift), "the object is spent");
        assert_eq!(realm.characters.get(id).map(|c| c.kamas), Some(300), "the kamas of the row");
        assert!(
            realm.inventories.of(&name).iter().any(|i| i.model == 9101 && i.quantity == 2),
            "the objects of the row"
        );
        let portal = realm.inventories.give(&name, 9202, 1, "");
        let said = realm.handle(&mut s, &format!("OU{portal}")).messages;
        assert_eq!(said[0], ServerMessage::ItemRemoved(portal));
        assert_eq!(realm.place_of(id.0).map(|p| p.0), Some(1002), "the teleport of the row");
        // a model with no row keeps the old way: no life effect, nothing happens
        let plain = realm.inventories.give(&name, 9203, 1, "");
        assert!(realm.handle(&mut s, &format!("OU{plain}")).messages.is_empty());
    }

    #[test]
    fn the_new_types_of_the_object_table_become_steps() {
        assert_eq!(object_steps("6", "350", 1), vec![Step::LearnSpell { spell: 350, level: 1 }]);
        assert_eq!(
            object_steps("6", "350", MAX_SPELL_LEVEL_MAP),
            vec![Step::LearnSpell { spell: 350, level: 6 }],
            "on the map of the last level the spell comes at level 6"
        );
        assert_eq!(object_steps("9", "2", 0), vec![Step::ForgetJob(2)]);
        assert_eq!(object_steps("13", "3", 0), vec![Step::Emote(3)]);
        assert_eq!(object_steps("14", "2", 0), vec![Step::LearnJob(2)]);
        assert_eq!(object_steps("24", "1002,100", 0), vec![Step::SideTeleport { map: 1002, cell: 100 }]);
        assert_eq!(object_steps("25", "true;1;265,16,20", 0), vec![], "a group of monsters is not read");
    }

    /// Uses the object of `model` and tells whether it was spent, with the messages.
    fn use_model(realm: &mut Realm, s: &mut Session, model: u32) -> (bool, Vec<ServerMessage>) {
        let id = s.selected.expect("a chosen character");
        let name = realm.characters.get(id).expect("the character").name.clone();
        let object = realm.inventories.give(&name, model, 1, "");
        let said = realm.handle(s, &format!("OU{object}")).messages;
        (said.contains(&ServerMessage::ItemRemoved(object)), said)
    }

    #[test]
    fn an_object_that_teaches_a_spell_is_spent_once_and_kept_when_the_spell_is_known() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.spells.table = crate::spells::SpellTable::parse("7:1:3:1:6:0:100,4,4\n").unwrap();
        realm.presence.catalog.object_actions = parse_object_actions("9301:6:7\n9302:6:99\n").unwrap();
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let (spent, said) = use_model(&mut realm, &mut s, 9301);
        assert!(spent);
        assert!(said.contains(&ServerMessage::Info { code: "03".into(), params: Some("7".into()) }));
        assert!(realm.characters.get(id).unwrap().spell_levels.contains(&(7, 1)));
        assert!(!use_model(&mut realm, &mut s, 9301).0, "the spell is known: the object stays in the bag");
        assert!(!use_model(&mut realm, &mut s, 9302).0, "a spell the table does not have: the object stays");
    }

    #[test]
    fn an_object_that_teaches_a_job_follows_the_rules_of_the_job_master_and_one_that_forgets_it_needs_the_job() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.presence.catalog.object_actions = parse_object_actions("9311:14:2\n9312:9:2\n").unwrap();
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let (spent, said) = use_model(&mut realm, &mut s, 9312);
        assert!(!spent, "a job it does not know cannot be forgotten");
        assert!(said.contains(&im_message("1492", None)));
        let (spent, said) = use_model(&mut realm, &mut s, 9311);
        assert!(spent);
        assert!(said.contains(&im_message("02", Some("2".into()))));
        assert_eq!(realm.gathering.jobs.level(id.0, 2), 1);
        let (spent, said) = use_model(&mut realm, &mut s, 9311);
        assert!(!spent && said.contains(&im_message("111", None)), "a job it knows is refused");
        let (spent, said) = use_model(&mut realm, &mut s, 9312);
        assert!(spent && said.contains(&ServerMessage::JobForgotten(2)));
        assert_eq!(realm.gathering.jobs.level(id.0, 2), 0);
    }

    #[test]
    fn an_object_that_teaches_an_emote_is_kept_when_the_emote_is_known() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.presence.catalog.object_actions = parse_object_actions("9321:13:3\n").unwrap();
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let (spent, said) = use_model(&mut realm, &mut s, 9321);
        assert!(spent);
        assert!(said.iter().any(|m| matches!(m, ServerMessage::EmoteList { .. })));
        assert_eq!(realm.presence.edits.emotes_of(id.0) & 0b100, 0b100);
        assert!(!use_model(&mut realm, &mut s, 9321).0, "the emote is known: the object stays");
    }

    #[test]
    fn the_object_of_the_village_of_the_side_needs_a_side_and_a_place_held_by_it() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.presence.catalog.object_actions = parse_object_actions("9331:24:1002,100\n").unwrap();
        realm.presence.map_subareas.insert(1002, 5);
        let mut s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        assert!(!use_model(&mut realm, &mut s, 9331).0, "a neutral character is refused");
        realm.characters.get_mut(id).unwrap().standing.side = 1;
        assert!(use_model(&mut realm, &mut s, 9331).0, "the object is spent");
        assert_ne!(realm.place_of(id.0).map(|p| p.0), Some(1002), "the subarea is not held by the side: no trip");
        realm.presence.conquest.hold(5, 1, 1, 1002);
        assert!(use_model(&mut realm, &mut s, 9331).0);
        assert_eq!(realm.place_of(id.0).map(|p| p.0), Some(1002));
    }

    #[test]
    fn the_end_of_a_fight_runs_the_rows_of_its_map_and_kind_for_a_winner() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.items = ItemTable::parse("9101:10:1:1:40::\n").unwrap();
        realm.presence.catalog.end_fights = parse_end_fights(
            "1001:4:0:1002,50:\n1001:4:4:25:\n1001:4:5:9101,3:\n1001:0:4:999:\n1002:4:4:777:\n1001:4:4:5:PL>=100\n",
        )
        .unwrap();
        let s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let mut world = world_of(&mut realm);
        let done = end_of_fight(&mut world, 1001, 4, id);
        assert_eq!(done.place, Some((1002, 50)), "the teleport of the row of a fight against monsters");
        assert_eq!(
            world.characters.get(id).map(|c| c.kamas),
            Some(25),
            "only the rows of that map, that kind, and a condition that holds"
        );
        assert!(world.inventories.of("Bow").iter().any(|i| i.model == 9101 && i.quantity == 3));
        assert_eq!(end_of_fight(&mut world, 1001, 1, id), Done::default(), "no row for a fight of another kind");
    }

    #[test]
    fn a_morph_changes_the_figure_of_the_character_and_it_goes_back() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.presence.catalog.morphs = parse_morphs("6:8035:1541;1;b:0\n").unwrap();
        let s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let mut world = world_of(&mut realm);
        run_steps(&mut world, id, &[Step::Morph(6)]);
        assert_eq!(world.presence.morph_of(id.0), Some(8035));
        run_steps(&mut world, id, &[Step::Morph(7)]);
        assert_eq!(world.presence.morph_of(id.0), Some(8035), "a morph the table does not have changes nothing");
        run_steps(&mut world, id, &[Step::Unmorph]);
        assert_eq!(world.presence.morph_of(id.0), None);
    }
    fn spells_of(messages: &[ServerMessage]) -> Option<Vec<(u32, u8, String)>> {
        messages.iter().find_map(|m| match m {
            ServerMessage::Spells(list) => Some(list.iter().map(|l| (l.id, l.level, l.position.clone())).collect()),
            _ => None,
        })
    }

    #[test]
    fn a_full_morph_swaps_the_spell_list_and_taking_it_off_brings_the_class_list_back() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.presence.catalog.morphs = parse_morphs("6:8035:1541;1;b,1542;2;c:0\n").unwrap();
        let s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let mut world = world_of(&mut realm);
        let worn = run_steps(&mut world, id, &[Step::Morph(6)]).messages;
        assert_eq!(spells_of(&worn), Some(vec![(1541, 1, "1".into()), (1542, 2, "2".into())]));
        let back = run_steps(&mut world, id, &[Step::Unmorph]).messages;
        assert_eq!(spells_of(&back), Some(Vec::new()), "the class list (empty without a spell folder) is back");
        assert!(run_steps(&mut world, id, &[Step::Unmorph]).messages.is_empty(), "nothing to take off the second time");
    }

    #[test]
    fn a_morph_with_a_stat_list_imposes_its_sheet_with_full_life_and_the_own_sheet_comes_back() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.presence.catalog.morphs = parse_morphs("6:8035:1541;1;b:1@500,9,5,20,10,30,40,50,60,7,1,0\n").unwrap();
        let s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        let mut world = world_of(&mut realm);
        let stats = |m: &[ServerMessage]| {
            m.iter().find_map(|m| if let ServerMessage::Stats(s) = m { Some(s.clone()) } else { None })
        };
        let own = stats(&sheets_of(&world, id)).expect("a sheet");
        let worn = stats(&run_steps(&mut world, id, &[Step::Morph(6)]).messages).expect("a sheet");
        assert_eq!(worn.life(), Some((500, 500)));
        assert_eq!(worn.ap().map(|a| a.value()), Some(9));
        assert_eq!(worn.mp().map(|a| a.value()), Some(5));
        let hero = super::super::combat::hero_of(world.characters.get(id).unwrap(), &Default::default());
        assert_eq!((hero.max_life, hero.ap, hero.mp, hero.prospecting), (500, 9, 5, 100));
        assert_eq!(hero.stats.effect(174), 7 + 30 + 10 + 40 + 50 + 60, "the initiative adds the characteristics");
        let back = stats(&run_steps(&mut world, id, &[Step::Unmorph]).messages).expect("a sheet");
        assert_eq!(back.write(), own.write(), "the own sheet is back");
    }

    #[test]
    fn a_ghost_does_not_wear_a_full_morph() {
        let mut realm = Realm::new("conta:Bow:2:0:5:-1:-1:-1\n");
        realm.presence.catalog.morphs = parse_morphs("6:8035:1541;1;b:0\n").unwrap();
        let s = enter(&mut realm);
        let id = s.selected.expect("a chosen character");
        realm.characters.get_mut(id).unwrap().energy = 0;
        let mut world = world_of(&mut realm);
        let told = run_steps(&mut world, id, &[Step::Morph(6)]).messages;
        assert_eq!(told, vec![im_message("1185", None)]);
        assert!(world.characters.get(id).unwrap().full_morph.is_none());
        assert_eq!(world.presence.morph_of(id.0), None);
    }
}
