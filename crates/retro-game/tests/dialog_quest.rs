//! The NPC dialog and the quest journal as models, driven by server messages (C20). Texts are made up here.

use retro_data::typed_lang::{Dialogs, Npc, Npcs, QuestObjective, QuestStep, Quests};
use retro_game::dialog_panel::DialogPanel;
use retro_game::quest_journal::QuestJournal;
use retro_game::state::GameState;
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn feed(g: &mut GameState, raw: &str) {
    g.apply(&S::read(raw).unwrap());
}

fn dialogs() -> Dialogs {
    let mut d = Dialogs::default();
    d.questions.insert(318, "Hello #1, you have #2 coins.".into());
    d.answers.insert(259, "Yes".into());
    d.answers.insert(260, "No".into());
    d
}

#[test]
fn the_dialog_panel_follows_the_server_messages() {
    let mut g = GameState::new(1);
    let lang = dialogs();
    assert!(DialogPanel::build(g.dialog.as_ref(), String::new(), &lang).is_none());

    feed(&mut g, "DCK-1");
    let p = DialogPanel::build(g.dialog.as_ref(), "Old Man".into(), &lang).unwrap();
    assert_eq!((p.npc_name.as_str(), p.question_id, p.question.as_str()), ("Old Man", None, ""));
    assert!(p.answers.is_empty() && p.choose(0).is_none());

    feed(&mut g, "DQ318;Ana,3|259;260");
    let p = DialogPanel::build(g.dialog.as_ref(), "Old Man".into(), &lang).unwrap();
    assert_eq!(p.question, "Hello Ana, you have 3 coins.");
    assert_eq!(p.answers.iter().map(|a| a.text.as_str()).collect::<Vec<_>>(), vec!["Yes", "No"]);
    assert_eq!(p.choose(1), Some(C::DialogAnswer { question: 318, answer: 260 }));
    assert!(p.choose(2).is_none());
    assert_eq!(DialogPanel::close(), C::DialogEnd);

    // a question the language data lacks still shows something
    feed(&mut g, "DQ999|259");
    let p = DialogPanel::build(g.dialog.as_ref(), String::new(), &lang).unwrap();
    assert!(!p.question.is_empty());

    feed(&mut g, "DV");
    assert!(DialogPanel::build(g.dialog.as_ref(), String::new(), &lang).is_none());
}

fn quest_lang() -> (Quests, Npcs) {
    let mut q = Quests::default();
    q.names.insert(185, "First steps".into());
    q.names.insert(12, "Old debt".into());
    q.steps.insert(318, QuestStep { name: "Meet the elder".into(), description: "Find him in the village.".into() });
    q.objectives.insert(771, QuestObjective { kind: 1, params: vec!["7".into()] });
    q.objectives.insert(772, QuestObjective { kind: 2, params: vec!["5".into(), "9".into()] });
    q.objective_texts.insert(1, "Talk to #1".into());
    q.objective_texts.insert(2, "Bring #1 of item #2".into());
    let mut n = Npcs::default();
    n.npcs.insert(7, Npc { id: 7, name: "The Elder".into(), actions: vec![] });
    (q, n)
}

#[test]
fn the_quest_journal_splits_quests_and_shows_the_step() {
    let mut g = GameState::new(1);
    let (lang, npcs) = quest_lang();
    feed(&mut g, "QL+185;0;;0;0|12;1;;1;0");
    let j = QuestJournal::build(&g.quests, &g.quest_status, &lang, &npcs, Some(185));
    assert_eq!(j.in_progress.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["First steps"]);
    assert_eq!(j.finished.iter().map(|r| (r.id, r.finished)).collect::<Vec<_>>(), vec![(12, true)]);
    assert!(j.detail.is_none(), "no status asked yet");

    feed(&mut g, "QS185;0;0|318|771,1;772,0|317|319|4840");
    let d = QuestJournal::build(&g.quests, &g.quest_status, &lang, &npcs, Some(185)).detail.unwrap();
    assert_eq!((d.name.as_str(), d.step_name.as_str()), ("First steps", "Meet the elder"));
    assert_eq!(d.description, "Find him in the village.");
    let o: Vec<_> = d.objectives.iter().map(|o| (o.text.as_str(), o.done)).collect();
    assert_eq!(o, vec![("Talk to The Elder", true), ("Bring 5 of item 9", false)]);
    // nothing picked: no detail
    assert!(QuestJournal::build(&g.quests, &g.quest_status, &lang, &npcs, None).detail.is_none());
}
