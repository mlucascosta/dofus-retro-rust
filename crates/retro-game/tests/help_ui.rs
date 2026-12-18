//! The questions, the popups, the banner parts, the cards, the quest tracker, the knowledge base, the tips, Temporis,
//! the tutorial, the cinematic and the documents in the `Ui` (C18): what the draw list holds and where, and what a
//! click does to the state of each screen. Needs the real pack (`DOFUS_RETRO_DADOS`); no window, no image.

use retro_game::dialog::GuildInvite;
use retro_game::help_ui::{self, Prompt, QuantityFor, Screen};
use retro_game::resources::Resources;
use retro_game::scene::{Drawing, Scene};
use retro_game::state::GameState;
use retro_game::template::{self, Fills};
use retro_game::ui::{Event, Request, Ui};
use retro_protocol::inventory::{QuestEntry, QuestStatus};
use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

fn real_pack() -> Option<Resources> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return None;
    }
    Resources::open(&pack, "pt").ok()
}

fn texts(s: &Scene) -> Vec<String> {
    s.items()
        .into_iter()
        .filter_map(|(_, d)| match d {
            Drawing::Label { text, .. } | Drawing::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

struct World {
    ui: Ui,
    game: GameState,
}

fn world(rec: &mut Resources) -> World {
    let mut ui = Ui::new(Some(rec));
    ui.screen = retro_game::ui::Screen::Game;
    World { ui, game: GameState::new(1) }
}

impl World {
    fn shown(&self, rec: &mut Resources) -> Vec<String> {
        texts(&self.ui.scene(&self.game, Some(rec)))
    }

    fn drawings(&self, rec: &mut Resources) -> usize {
        self.ui.scene(&self.game, Some(rec)).items().len()
    }

    fn rect(&self, screen: Screen, key: &str) -> (f32, f32, f32, f32) {
        self.ui
            .help
            .place(screen)
            .unwrap_or_else(|| panic!("{screen:?} placed"))
            .rect(key)
            .unwrap_or_else(|| panic!("{key}"))
    }

    fn click_at(&mut self, at: (f32, f32)) -> Vec<C> {
        self.ui
            .event(Event::Click { x: at.0, y: at.1 }, &mut self.game)
            .into_iter()
            .filter_map(|r| if let Request::Send(m) = r { Some(m) } else { None })
            .collect()
    }

    fn press(&mut self, screen: Screen, key: &str) -> Vec<C> {
        let r = self.rect(screen, key);
        self.click_at((r.0 + r.2 / 2.0, r.1 + r.3 / 2.0))
    }

    /// A click on a row of a list part, `height` high each.
    fn row(&mut self, screen: Screen, key: &str, row: usize, height: f32) -> Vec<C> {
        let r = self.rect(screen, key);
        self.click_at((r.0 + r.2 / 2.0, r.1 + (row as f32 + 0.5) * height))
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.ui.event(Event::Text(c), &mut self.game);
        }
    }

    fn server(&mut self, m: S) {
        self.game.apply(&m);
        self.ui.message(&m, &mut self.game);
    }
}

#[test]
fn every_mold_the_module_calls_is_in_the_pack_and_in_the_families() {
    let Some(mut rec) = real_pack() else { return };
    let families: Vec<&str> = retro_game::extra_panels::molds().collect();
    for m in help_ui::MOLDS {
        assert!(template::measure(&mut rec, m, (0.0, 0.0), &Fills::default()).is_some(), "{m} opens");
        assert!(families.contains(&m), "{m} is one of the families");
    }
    let mut sorted = help_ui::MOLDS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), help_ui::MOLDS.len());
    // no template is drawn by two modules
    let others: Vec<&str> = retro_game::items_ui::MOLDS
        .iter()
        .chain(retro_game::window_ui::MOLDS.iter())
        .chain(retro_game::travel_ui::MOLDS.iter())
        .copied()
        .collect();
    assert!(help_ui::MOLDS.iter().all(|m| !others.contains(m)));
}

#[test]
fn every_screen_is_measured_and_draws_something() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    for s in [
        Screen::AskYesNo,
        Screen::AskYesNoIgnore,
        Screen::AskOk,
        Screen::AskOkWait,
        Screen::AskCancel,
        Screen::AskMainMenu,
        Screen::AskPrivateChat,
        Screen::AskNickname,
        Screen::AskSecret,
        Screen::AskShortcut,
        Screen::AskAlert,
        Screen::AskPayZone,
        Screen::AskBegin,
        Screen::AskLink,
        Screen::AskReport,
        Screen::Hexa,
        Screen::Knowledge,
        Screen::Tips,
        Screen::FloatingTips,
        Screen::Temporis,
        Screen::Tutorial,
        Screen::Cinematic,
        Screen::Cards,
        Screen::Recycler,
        Screen::Upgrader,
        Screen::Tracker,
    ] {
        let before = w.drawings(&mut rec);
        if matches!(s, Screen::Hexa) || format!("{s:?}").starts_with("Ask") {
            w.ui.help.ask(Prompt::of(s, "texto"));
        } else {
            w.ui.help.open(s);
        }
        assert!(w.ui.help.is_open(s), "{s:?} opens");
        let after = w.drawings(&mut rec);
        assert!(after > before || s == Screen::Tracker, "{s:?} adds drawings");
        w.ui.help.close(s);
        assert!(!w.ui.help.is_open(s));
    }
    w.ui.help.ask_quantity(QuantityFor::Drop(1), 1, 9, "");
    assert!(w.ui.help.is_open(Screen::Quantity));
    w.ui.help.ask_quantity(QuantityFor::Drop(1), 1, 9, "descrição");
    assert!(w.ui.help.is_open(Screen::QuantityText) && !w.ui.help.is_open(Screen::Quantity));
}

#[test]
fn the_invitations_become_questions_that_answer_and_do_not_come_back() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.server(S::PartyInvited { from: "Ana".into(), to: "Eu".into() });
    assert!(w.ui.help.is_open(Screen::AskYesNo), "the question opens with the invitation");
    let shown = w.shown(&mut rec);
    for t in ["Ana convidou você para o grupo", "Sim", "Não"] {
        assert!(shown.iter().any(|s| s == t), "{t} in {shown:?}");
    }
    assert_eq!(w.press(Screen::AskYesNo, "yes"), vec![C::PartyAccept]);
    assert!(!w.ui.help.is_open(Screen::AskYesNo));
    // the state still holds the invitation until the server closes it: the question does not come back
    w.click_at((1.0, 1.0));
    assert!(!w.ui.help.is_open(Screen::AskYesNo));
    w.server(S::PartyInviteClosed);
    // a new one asks again, and the no refuses
    w.server(S::PartyInvited { from: "Bia".into(), to: "Eu".into() });
    assert!(w.ui.help.is_open(Screen::AskYesNo));
    assert_eq!(w.press(Screen::AskYesNo, "no"), vec![C::PartyRefuse]);
    w.server(S::PartyInviteClosed);
    // the guild comes first
    w.game.guild_invite = Some(GuildInvite { inviter: 7, name: "Cris".into(), guild: "Lua".into() });
    w.ui.help.sync(&w.game);
    assert_eq!(w.press(Screen::AskYesNo, "yes"), vec![C::GuildAnswer { accept: true, inviter: 7 }]);
    // the invitation going away closes the question that follows it
    w.game.guild_invite = None;
    w.server(S::PartyInvited { from: "Dani".into(), to: "Eu".into() });
    w.server(S::PartyInviteClosed);
    assert!(!w.ui.help.is_open(Screen::AskYesNo));
}

#[test]
fn a_question_takes_every_click_and_a_notice_closes_on_its_button() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.help.ask(Prompt::notice("O servidor vai reiniciar"));
    let shown = w.shown(&mut rec);
    assert!(shown.iter().any(|s| s == "O servidor vai reiniciar") && shown.iter().any(|s| s == "OK"), "{shown:?}");
    // a click far from the window is taken by it and does nothing
    assert!(w.ui.help.takes_click(1.0, 1.0));
    assert!(w.click_at((1.0, 1.0)).is_empty());
    assert!(w.ui.help.is_open(Screen::AskOk));
    assert!(w.press(Screen::AskOk, "ok").is_empty());
    assert!(!w.ui.help.is_open(Screen::AskOk));
    // a confirmation with its own answers, and the line under it that ignores
    let mut ask = Prompt::confirm("Apagar?", Some(C::PartyAccept), Some(C::PartyRefuse));
    ask.screen = Screen::AskYesNoIgnore;
    ask.on_ignore = Some(C::FriendAdd { enemy: true, name: "Ana".into() });
    w.ui.help.ask(ask);
    assert!(w.shown(&mut rec).iter().any(|s| s == "Ignorar"));
    assert_eq!(
        w.press(Screen::AskYesNoIgnore, "note"),
        vec![C::FriendAdd { enemy: true, name: "Ana".into() }, C::PartyRefuse]
    );
}

#[test]
fn the_private_message_the_nickname_and_the_alert_use_what_is_typed() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.help.ask(Prompt::whisper("Ana"));
    assert!(w.shown(&mut rec).iter().any(|s| s == "Mensagem para Ana"));
    assert!(w.ui.help.wants_keys());
    // an empty message does not go and the window stays
    assert!(w.press(Screen::AskPrivateChat, "send").is_empty());
    assert!(w.ui.help.is_open(Screen::AskPrivateChat));
    w.type_text("oi");
    assert!(w.shown(&mut rec).iter().any(|s| s.trim_end_matches('_') == "oi"));
    assert_eq!(w.press(Screen::AskPrivateChat, "send"), vec![C::Whisper { name: "Ana".into(), text: "oi".into() }]);
    assert!(!w.ui.help.is_open(Screen::AskPrivateChat));
    w.ui.help.ask(Prompt::whisper("Bia"));
    assert_eq!(w.press(Screen::AskPrivateChat, "add_friend"), vec![C::FriendAdd { enemy: false, name: "Bia".into() }]);
    w.ui.help.ask(Prompt::of(Screen::AskNickname, "Escolha"));
    w.type_text("ab");
    w.ui.event(Event::Backspace, &mut w.game);
    w.type_text("c");
    assert_eq!(w.press(Screen::AskNickname, "ok"), vec![C::ChooseNickname("ac".into())]);
    w.ui.help.ask(Prompt::of(Screen::AskAlert, "Manutenção às 3 h"));
    assert!(w.press(Screen::AskAlert, "hide_next").is_empty());
    assert!(w.ui.help.prompt.as_ref().unwrap().hide_next && w.ui.help.is_open(Screen::AskAlert));
    assert!(w.press(Screen::AskAlert, "close").is_empty());
    assert!(!w.ui.help.is_open(Screen::AskAlert));
    // the hexadecimal popup keeps only hexadecimal digits
    w.ui.help.ask(Prompt::of(Screen::Hexa, ""));
    w.type_text("1g f");
    assert_eq!(w.ui.help.prompt.as_ref().unwrap().input, "1F");
}

#[test]
fn the_quantity_popup_holds_the_number_and_asks_what_it_is_for() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.help.ask_quantity(QuantityFor::Drop(5), 1, 50, "");
    assert!(w.ui.help.wants_keys());
    let shown = w.shown(&mut rec);
    assert!(shown.iter().any(|s| s.trim_end_matches('_') == "1") && shown.iter().any(|s| s == "Máx."), "{shown:?}");
    w.type_text("7");
    assert!(w.shown(&mut rec).iter().any(|s| s.trim_end_matches('_') == "17"), "typed after the one that was there");
    w.type_text("9");
    assert_eq!(w.ui.help.quantity.as_ref().unwrap().quantity.value, 50, "held at the bound");
    assert!(w.press(Screen::Quantity, "min").is_empty());
    assert_eq!(w.ui.help.quantity.as_ref().unwrap().quantity.value, 1);
    assert!(w.press(Screen::Quantity, "max").is_empty());
    assert_eq!(w.press(Screen::Quantity, "ok"), vec![C::DropItem { id: 5, quantity: 50 }]);
    assert!(!w.ui.help.is_open(Screen::Quantity) && w.ui.help.quantity.is_none());
    w.ui.help.ask_quantity(QuantityFor::Buy(7), 1, 3, "Comprar quantos?");
    assert!(w.shown(&mut rec).iter().any(|s| s == "Comprar quantos?"));
    assert_eq!(w.press(Screen::QuantityText, "ok"), vec![C::ShopBuy { model: 7, quantity: 1 }]);
}

#[test]
fn the_banner_draws_its_icons_slots_and_the_clock_or_the_compass() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let count = |w: &World, rec: &mut Resources, pointer| {
        let mut c = Scene::new(742, 556, [0; 4]);
        w.ui.help.draw(&mut c, rec, &w.game, pointer);
        c.items().len()
    };
    let plain = count(&w, &mut rec, None);
    assert!(plain > 0, "the icons and the slots are drawn without any window open");
    // the pointer over a slot adds its highlight
    let slot = (w.ui.help.banner_slots()[0].0 + 3.0, w.ui.help.banner_slots()[0].1 + 3.0);
    assert!(count(&w, &mut rec, Some(slot)) > plain);
    // the clock arrows are drawn once the clock is told; the compass replaces them
    let none = plain;
    w.ui.help.clock = Some((10, 30));
    let clock = count(&w, &mut rec, None);
    assert_ne!(clock, none);
    w.game.compass = Some((1, 1));
    let compass = count(&w, &mut rec, None);
    assert_ne!(compass, clock);
}

#[test]
fn the_knowledge_base_lists_categories_then_articles_then_the_text_and_searches() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let first = rec.lang.knowledge.categories.first().expect("a category").clone();
    w.ui.help.open(Screen::Knowledge);
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&first.name), "{first:?} in {shown:?}");
    // the first row opens the category and lists its articles
    assert!(w.row(Screen::Knowledge, "categories", 0, 50.0).is_empty());
    assert_eq!(w.ui.help.knowledge.category, Some(first.id));
    let listed = w.ui.help.listed_articles();
    let articles: Vec<_> = rec.lang.knowledge.articles.iter().filter(|a| a.category == first.id).cloned().collect();
    assert_eq!(listed.len(), articles.len());
    assert!(!listed.is_empty(), "the first category has articles");
    let shown = w.shown(&mut rec);
    assert!(shown.iter().any(|s| *s == articles[0].title));
    // the article opens with its title and its text
    w.row(Screen::Knowledge, "articles", 0, 25.0);
    assert_eq!(w.ui.help.knowledge.article, Some(articles[0].id));
    assert!(w.shown(&mut rec).iter().any(|s| s.contains(articles[0].body.split_whitespace().next().unwrap())));
    // the header goes back one step, then to the categories
    w.press(Screen::Knowledge, "header");
    assert_eq!(w.ui.help.knowledge.article, None);
    w.press(Screen::Knowledge, "header");
    assert_eq!(w.ui.help.knowledge.category, None);
    // a search needs every word and lists across the categories
    let title = &articles[0].title;
    w.type_text(&title.to_lowercase());
    assert!(w.ui.help.listed_articles().contains(&articles[0].id));
    assert!(w.shown(&mut rec).iter().any(|s| s == title));
    w.type_text(" zzzzqq");
    assert!(w.ui.help.listed_articles().is_empty());
    assert!(w.press(Screen::Knowledge, "close").is_empty());
    assert!(!w.ui.help.is_open(Screen::Knowledge));
}

/// A document of the pack of a kind, with at least `pages` pages when it is a book.
fn document_of(kind: &str, pages: usize) -> Option<(u32, help_ui::DocView)> {
    let root = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    for entry in std::fs::read_dir(root.join("documentos")).ok()?.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_prefix("pt_").and_then(|n| n.split('_').next()).and_then(|n| n.parse().ok()) else {
            continue;
        };
        if let Some(d) = help_ui::load_document(&root, id).filter(|d| d.kind == kind && d.pages.len() >= pages) {
            return Some((id, d));
        }
    }
    None
}

#[test]
fn a_document_opens_by_its_kind_shows_its_title_and_text_and_closes() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    for (kind, screen) in
        [("parchment", Screen::Parchment), ("roadsignleft", Screen::SignLeft), ("roadsignright", Screen::SignRight)]
    {
        let (id, doc) = document_of(kind, 0).expect("a document of the kind");
        w.server(S::read(&format!("dCK{id}_2026")).unwrap());
        assert!(w.ui.help.is_open(screen), "{kind} opens {screen:?}");
        assert!(w.shown(&mut rec).contains(&doc.title), "{kind}: the title");
        assert_eq!(w.press(screen, "close"), vec![C::DocumentClose]);
        assert!(!w.game.document.open && !w.ui.help.is_open(screen));
    }
    // a book turns its pages two by two and its numbers follow
    let (id, doc) = document_of("book", 3).expect("a book with pages");
    w.server(S::read(&format!("dCK{id}_2026")).unwrap());
    assert!(w.ui.help.is_open(Screen::Book));
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&doc.title) && shown.iter().any(|s| s == "1") && shown.iter().any(|s| s == "2"));
    assert!(w.press(Screen::Book, "next").is_empty());
    assert_eq!(w.game.document.page, 1);
    assert!(w.shown(&mut rec).iter().any(|s| s == "3"));
    assert!(w.press(Screen::Book, "previous").is_empty());
    assert_eq!(w.game.document.page, 0);
    assert_eq!(w.press(Screen::Book, "close"), vec![C::DocumentClose]);
    // the server closing it takes it off the screen
    w.server(S::read(&format!("dCK{id}_2026")).unwrap());
    w.server(S::read("dV").unwrap());
    assert!(!w.ui.help.is_open(Screen::Book));
}

#[test]
fn temporis_the_tips_the_tutorial_the_cinematic_and_the_cards_answer_their_buttons() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.help.open(Screen::Temporis);
    assert!(w.shown(&mut rec).iter().any(|s| s == "Drops"));
    w.press(Screen::Temporis, "tab_drop");
    assert_eq!(w.ui.help.temporis, retro_game::extra_panels::TemporisTab::Drop);
    w.press(Screen::Temporis, "close");
    assert!(!w.ui.help.is_open(Screen::Temporis));
    // the tips turn and the box keeps the choice
    w.ui.help.open(Screen::Tips);
    let first = w.shown(&mut rec);
    w.press(Screen::Tips, "next");
    assert_eq!(w.ui.help.tip, 1);
    assert_ne!(first, w.shown(&mut rec));
    w.press(Screen::Tips, "previous");
    assert_eq!(w.ui.help.tip, 0);
    assert!(w.ui.help.tips_on_start);
    w.press(Screen::Tips, "on_start");
    assert!(!w.ui.help.tips_on_start);
    w.press(Screen::Tips, "close2");
    // the floating tip opens the knowledge base from its learn more line
    w.ui.help.open(Screen::FloatingTips);
    assert!(w.shown(&mut rec).iter().any(|s| s == "Saiba mais"));
    w.press(Screen::FloatingTips, "learn");
    assert!(w.ui.help.is_open(Screen::Knowledge) && !w.ui.help.is_open(Screen::FloatingTips));
    w.ui.help.close(Screen::Knowledge);
    // the tutorial and the cinematic stop on their button
    w.ui.help.open(Screen::Tutorial);
    w.press(Screen::Tutorial, "cancel");
    assert!(!w.ui.help.is_open(Screen::Tutorial));
    w.ui.help.play_cinematic("Há muito tempo...");
    assert!(w.shown(&mut rec).iter().any(|s| s == "Há muito tempo..."));
    assert!(w.ui.help.takes_click(1.0, 1.0), "the cinematic takes every click");
    w.press(Screen::Cinematic, "cancel");
    assert!(!w.ui.help.is_open(Screen::Cinematic));
    // the cards pick a slot and a family; the other two windows close
    w.ui.help.open(Screen::Cards);
    assert!(w.shown(&mut rec).iter().any(|s| s == "0/0"));
    let g = w.rect(Screen::Cards, "grid");
    w.click_at((g.0 + 46.0 + 5.0, g.1 + 5.0));
    assert_eq!(w.ui.help.cards.picked, Some(1));
    let f = w.rect(Screen::Cards, "families");
    w.click_at((f.0 + 90.0, f.1 + 5.0));
    assert_eq!(w.ui.help.cards.family, Some(1));
    w.press(Screen::Cards, "close");
    for s in [Screen::Recycler, Screen::Upgrader] {
        w.ui.help.open(s);
        w.press(s, "close");
        assert!(!w.ui.help.is_open(s));
    }
}

#[test]
fn the_quest_tracker_shows_the_quest_its_step_and_its_marks() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.help.open(Screen::Tracker);
    assert!(w.shown(&mut rec).iter().any(|s| s == "Nenhuma missão em andamento."));
    let q = &rec.lang.quests;
    let (step_id, step) = q.steps.iter().find(|(_, s)| !s.name.is_empty()).map(|(i, s)| (*i, s.clone())).unwrap();
    let (quest, name) = q.names.iter().find(|(_, n)| !n.is_empty()).map(|(i, n)| (*i, n.clone())).unwrap();
    let objective = *q.objectives.keys().next().unwrap();
    w.game.quests = vec![QuestEntry { id: quest, finished: false, rest: "0;1;1".into() }];
    w.game.quest_status.insert(
        quest,
        QuestStatus { quest, flags: String::new(), step: step_id, objectives: vec![(objective, false)], rest: vec![] },
    );
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&name), "{name} in {shown:?}");
    assert!(shown.contains(&step.name), "the step");
    // the marks add drawings: the same quest without them draws less
    let marked = w.drawings(&mut rec);
    w.game.quests[0].rest = String::new();
    assert!(w.drawings(&mut rec) < marked);
    // the tracker answers no click
    assert!(!w.ui.help.takes_click(TRACKER_X + 1.0, 9.0));
}

const TRACKER_X: f32 = 742.0 - 340.0;

fn requests(out: Vec<Request>) -> Vec<Request> {
    out
}

#[test]
fn the_main_menu_leaves_the_way_each_button_says() {
    let Some(mut rec) = real_pack() else { return };
    for (key, expected) in [
        ("disconnect", vec![Request::Disconnect]),
        ("change", vec![Request::Send(C::SwitchCharacter)]),
        ("quit", vec![Request::Quit]),
        ("cancel", vec![]),
    ] {
        let mut w = world(&mut rec);
        w.ui.help.ask(Prompt::of(Screen::AskMainMenu, ""));
        let r = w.rect(Screen::AskMainMenu, key);
        let out = requests(w.ui.event(Event::Click { x: r.0 + r.2 / 2.0, y: r.1 + r.3 / 2.0 }, &mut w.game));
        assert_eq!(out, expected, "{key}");
        assert!(!w.ui.help.is_open(Screen::AskMainMenu), "{key} closes the menu");
        assert!(w.ui.help.exits.is_empty());
    }
}

#[test]
fn the_secret_answer_goes_with_the_deletion_of_the_character() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.help.ask(Prompt::secret(42));
    // an empty answer sends nothing and the question stays
    assert!(w.press(Screen::AskSecret, "ok").is_empty());
    assert!(w.ui.help.is_open(Screen::AskSecret));
    w.type_text("azul");
    assert_eq!(
        w.press(Screen::AskSecret, "ok"),
        vec![C::DeleteCharacter { id: retro_protocol::ids::CharacterId(42), answer: "azul".into() }]
    );
    assert!(!w.ui.help.is_open(Screen::AskSecret));
}

#[test]
fn the_custom_key_is_the_last_one_pressed_and_two_slots_do_not_share_it() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.help.ask(Prompt::shortcut("slot1", ""));
    assert!(w.ui.help.wants_keys());
    w.type_text("q");
    w.type_text("w");
    // a character with no key does not count
    w.type_text("\u{e9}");
    assert_eq!(w.ui.help.prompt.as_ref().unwrap().input, "W");
    assert!(w.press(Screen::AskShortcut, "ok").is_empty());
    assert_eq!(w.ui.help.keys.get("slot1").map(String::as_str), Some("W"));
    // another slot cannot take the same key: the question stays
    w.ui.help.ask(Prompt::shortcut("slot2", ""));
    w.type_text("w");
    assert!(w.press(Screen::AskShortcut, "ok").is_empty());
    assert!(w.ui.help.is_open(Screen::AskShortcut));
    assert!(!w.ui.help.keys.contains_key("slot2"));
    // "none" clears the key and the slot goes back to having none
    w.ui.help.ask(Prompt::shortcut("slot1", "W"));
    assert!(w.press(Screen::AskShortcut, "none").is_empty());
    assert!(w.press(Screen::AskShortcut, "ok").is_empty());
    assert!(!w.ui.help.keys.contains_key("slot1"));
}
