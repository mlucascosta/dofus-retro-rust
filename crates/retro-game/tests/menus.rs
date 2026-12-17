//! Chat, main menu, options, shortcuts, door code and the shortcut bar: the states (always run) and the layouts and
//! fills against the real templates of the pack (skipped without `DOFUS_RETRO_DADOS`, the pack folder).

use retro_data::typed_lang::{ShortcutAction, ShortcutKeys, Shortcuts};
use retro_game::menus::*;
use retro_game::resources::Resources;
use retro_game::template::{self, Fill};

fn real_pack() -> Option<Resources> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return None;
    }
    Resources::open(&pack, "pt").ok()
}

fn center(r: Rect) -> (f32, f32) {
    (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)
}

// ---------------------------------------------------------------- states

#[test]
fn the_chat_filters_start_as_the_lang_says_and_flip_on_their_buttons() {
    let mut chat = ChatBox::default();
    assert!(chat.shows(Filter::Common) && chat.shows(Filter::Guild) && chat.shows(Filter::Event));
    assert!(!chat.shows(Filter::Trade), "the trade channel starts off");
    assert_eq!(chat.on_control(Control::ChatFilter(7)), [Action::Filter { filter: 7, on: true }]);
    assert!(chat.shows_channel(':'));
    assert_eq!(chat.on_control(Control::ChatFilter(2)), [Action::Filter { filter: 2, on: false }]);
    assert!(!chat.shows_channel('*') && !chat.shows_channel('~'), "unknown channels count as common");
    assert!(chat.on_control(Control::ChatFilter(1)).is_empty(), "the error messages have no button");
    assert!(chat.shows(Filter::Error));
    assert_eq!(Filter::of_channel('%'), Filter::Guild);
    assert_eq!(Filter::of_channel('$'), Filter::Private);
    assert_eq!(Filter::of_channel('^'), Filter::Newbies);
    assert_eq!(FILTER_BUTTONS.len(), 9);
}

#[test]
fn the_chat_opens_the_smileys_and_closes_them_by_itself_when_the_option_says_so() {
    let mut chat = ChatBox::default();
    assert_eq!(chat.on_control(Control::ChatToggle), [Action::ChatExpand(true)]);
    assert_eq!(chat.on_control(Control::ChatSitDown), [Action::Emote(SIT_EMOTE)]);
    assert!(chat.pick(Control::SmileyGrid, 2).is_empty(), "the panel is closed");
    assert_eq!(chat.on_control(Control::ChatSmileys), [Action::ChatSmileys(true)]);
    assert_eq!(chat.pick(Control::SmileyGrid, 2), [Action::Smiley(3)]);
    assert!(chat.smileys_open);
    chat.auto_hide_smileys = true;
    assert_eq!(chat.pick(Control::EmoteGrid, 0), [Action::Emote(1), Action::ChatSmileys(false)]);
    assert!(!chat.smileys_open);
}

#[test]
fn the_main_menu_answers_its_buttons_and_shows_one_of_the_two_that_share_a_place() {
    let menu = MainMenu::default();
    assert_eq!(menu.on_control(Control::MenuOptions), [Action::OpenOptions]);
    assert_eq!(menu.on_control(Control::MenuQuit), [Action::Quit]);
    assert_eq!(menu.on_control(Control::MenuHelp), [Action::OpenManual]);
    assert_eq!(menu.on_control(Control::MenuSubscribe), [Action::Subscribe]);
    assert!(menu.on_control(Control::MenuBugs).is_empty(), "it is not on screen");
    let subscriber = MainMenu { subscriber: true };
    assert_eq!(subscriber.on_control(Control::MenuBugs), [Action::ReportBug]);
    assert!(subscriber.on_control(Control::MenuSubscribe).is_empty());
    let lang = std::collections::BTreeMap::from([("MAIN_MENU_HELP".to_owned(), "Ajuda do jogo".to_owned())]);
    assert_eq!(MainMenu::tip(Control::MenuHelp, &lang).as_deref(), Some("Ajuda do jogo"));
    assert!(MainMenu::tip(Control::MenuQuit, &lang).unwrap().contains("Desconectar"), "ours when the lang lacks it");
}

#[test]
fn the_options_window_flips_checks_by_tab_scrolls_and_goes_back_to_the_defaults() {
    let list = (197.0, 146.0, 362.0, 60.0);
    let mut o = Options::default();
    assert!(o.get("TIPSONSTART") && !o.get("GRID") && !o.get("NO_SUCH"));
    assert_eq!(o.visible().len(), 13);
    assert_eq!(o.click_row(0), [Action::Option { key: "TIPSONSTART", on: false }]);
    assert!(!o.get("TIPSONSTART"));
    assert!(o.click_row(40).is_empty());
    assert!(o.on_control(Control::Tab(2)).is_empty());
    assert_eq!(o.visible().len(), 18);
    assert_eq!(Options::page(list), 3);
    o.scroll_by(100, list);
    assert_eq!(o.scroll, 15, "scrolled to the last page");
    assert_eq!(o.click_row(0), [Action::Option { key: "CHARACTERPREVIEW", on: false }]);
    o.scroll_by(-100, list);
    assert_eq!(o.scroll, 0);
    o.on_control(Control::Tab(1));
    assert_eq!((o.visible().len(), o.scroll), (2, 0));
    assert_eq!(Options::row_at(list, 146.0 + 41.0), Some(2));
    assert_eq!(Options::row_at(list, 100.0), None);
    assert_eq!(o.on_control(Control::Default), [Action::OptionsReset]);
    assert!(o.get("TIPSONSTART") && o.get("CHARACTERPREVIEW"));
    assert_eq!(o.on_control(Control::Confirm), [Action::Close(Kind::Options)]);
    assert!(o.set("GRID", true) && o.get("GRID") && !o.set("NO_SUCH", true));
}

fn shortcuts() -> Shortcuts {
    let action = |name: &str, d: &str, category| {
        (name.to_owned(), ShortcutAction { name: name.into(), description: d.into(), category, special: false })
    };
    let keys = |code: Option<u32>, label: &str, code2: Option<u32>, label2: &str| ShortcutKeys {
        codes: [code, code2],
        labels: [label.into(), label2.into()],
    };
    Shortcuts {
        actions: [
            action("CHARAC", "Características", 5),
            action("BUFF", "Efeitos", 4),
            action("SPELLS", "Feitiços", 5),
        ]
        .into(),
        categories: [(4, ("Interface".to_owned(), 6)), (5, ("Menus".to_owned(), 5)), (9, ("Vazio".to_owned(), 1))]
            .into(),
        keyboards: [(3, "Teclado B".to_owned()), (6, "Teclado C".to_owned())].into(),
        keys: [
            ((3, "CHARAC".to_owned()), keys(Some(67), "c", None, "")),
            ((3, "BUFF".to_owned()), keys(Some(109), "Shift+-", None, "")),
            ((3, "SPELLS".to_owned()), keys(Some(83), "Ctrl+S", Some(88), "x")),
            ((6, "CHARAC".to_owned()), keys(Some(75), "k", None, "")),
        ]
        .into(),
    }
}

#[test]
fn the_shortcuts_list_is_grouped_and_a_key_is_bound_after_a_click() {
    let mut w = ShortcutsWindow::new(&shortcuts(), DEFAULT_KEYBOARD);
    // groups by the position the lang gives, an empty group left out, actions by name
    let rows: Vec<String> = w
        .rows()
        .iter()
        .map(|r| match r {
            ShortcutRow::Heading(h) => format!("# {h}"),
            ShortcutRow::Action(a) => a.clone(),
        })
        .collect();
    assert_eq!(rows, ["# Menus", "CHARAC", "SPELLS", "# Interface", "BUFF"]);
    assert_eq!(w.key_text("SPELLS", 0), "Ctrl+S");
    assert_eq!(w.key_text("SPELLS", 1), "x");
    assert_eq!(w.description("CHARAC"), "Características");
    assert_eq!(w.action_for(KeyPress { code: 83, ctrl: true, shift: false }), Some("SPELLS"));
    assert_eq!(w.action_for(KeyPress { code: 83, ctrl: false, shift: false }), None);
    assert_eq!(w.action_for(KeyPress { code: 109, ctrl: false, shift: true }), Some("BUFF"));

    // a click on a heading binds nothing; on a key, the row waits
    assert!(w.click_key(0, 0).is_empty() && w.capturing.is_none());
    w.click_key(1, 0);
    assert_eq!(w.key_text("CHARAC", 0), "...");
    assert_eq!(w.action_for(KeyPress { code: 67, ctrl: false, shift: false }), None, "no action while a key is asked");
    // a key another action has is refused
    let used = KeyPress { code: 83, ctrl: true, shift: false };
    assert_eq!(w.press(used), [Action::Refused("Este atalho já é usado.".to_owned())]);
    assert_eq!(w.key_text("CHARAC", 0), "c");
    // Esc gives up; another key is bound with its modifiers in the name
    w.click_key(1, 0);
    assert!(w.press(KeyPress { code: 27, ctrl: false, shift: false }).is_empty());
    assert_eq!(w.key_text("CHARAC", 0), "c");
    w.click_key(1, 0);
    let new = KeyPress { code: 74, ctrl: true, shift: false };
    assert_eq!(w.press(new), [Action::Bound { action: "CHARAC".into(), slot: 0 }]);
    assert_eq!(w.key_text("CHARAC", 0), "Ctrl+j");
    assert_eq!(w.action_for(new), Some("CHARAC"));
    assert_eq!(w.action_for(KeyPress { code: 67, ctrl: false, shift: false }), None);
    // the second key of a row
    w.click_key(1, 1);
    assert_eq!(
        w.press(KeyPress { code: 112, ctrl: false, shift: false }),
        [Action::Bound { action: "CHARAC".into(), slot: 1 }]
    );
    assert_eq!(w.key_text("CHARAC", 1), "F1");
}

#[test]
fn the_default_keys_come_back_only_after_the_player_confirms() {
    let mut w = ShortcutsWindow::new(&shortcuts(), DEFAULT_KEYBOARD);
    w.click_key(1, 0);
    w.press(KeyPress { code: 74, ctrl: false, shift: false });
    assert_eq!(w.key_text("CHARAC", 0), "j");
    let ask = w.on_control(Control::Default);
    assert!(matches!(&ask[..], [Action::AskDefaults(t)] if t.contains("perderá")));
    assert_eq!(w.key_text("CHARAC", 0), "j", "nothing changes before the answer");
    assert_eq!(w.confirm_defaults(), [Action::DefaultsApplied { keyboard: 3 }]);
    assert_eq!(w.key_text("CHARAC", 0), "c");
    assert!(w.confirm_defaults().is_empty(), "asked once, answered once");
    // another keyboard type: asked, then its keys replace these (BUFF has none there)
    assert!(w.pick_keyboard(99).is_empty());
    assert!(matches!(&w.pick_keyboard(6)[..], [Action::AskDefaults(_)]));
    assert_eq!(w.keyboard, 3);
    assert_eq!(w.confirm_defaults(), [Action::DefaultsApplied { keyboard: 6 }]);
    assert_eq!((w.key_text("CHARAC", 0).as_str(), w.key_text("BUFF", 0).as_str()), ("k", ""));
    assert_eq!(w.keyboards().len(), 2);
}

#[test]
fn the_door_code_takes_eight_digits_and_validates_only_when_complete() {
    let mut code = KeyCode::default();
    assert_eq!(code.shown(), "________");
    for d in [1, 2, 3] {
        code.on_control(Control::Symbol(d));
    }
    assert_eq!((code.shown().as_str(), code.cursor), ("123_____", 3));
    assert_eq!(code.on_control(Control::Validate), [Action::Refused("O código tem oito dígitos.".to_owned())]);
    code.previous();
    code.clear_place();
    assert_eq!(code.shown(), "12______");
    code.press_symbol(9);
    assert_eq!(code.shown(), "129_____");
    for d in [4, 5, 6, 7, 8] {
        code.press_symbol(d);
    }
    assert_eq!(code.shown(), "12945678");
    assert_eq!(code.on_control(Control::Validate), [Action::Code(Some("12945678".to_owned()))]);
    assert_eq!(code.on_control(Control::NoCode), [Action::Code(None)]);
    assert_eq!(code.on_control(Control::Close), [Action::Close(Kind::KeyCode)]);
    code.next();
    assert_eq!(code.cursor, 7, "the cursor stays in the last place");
    code.press_symbol(10);
    assert_eq!(code.shown(), "12945678", "a symbol above 9 is ignored");
    code.press_symbol(0);
    assert_eq!(code.shown(), "12945670", "the last place is overwritten");
}

#[test]
fn the_shortcut_bar_uses_the_slot_of_its_tab() {
    let mut bar = SlotBar::default();
    assert_eq!(bar.on_control(Control::Slot(3)), [Action::UseSlot { tab: 0, slot: 3 }]);
    assert!(bar.on_control(Control::SlotTab(1)).is_empty());
    assert_eq!(bar.on_control(Control::Slot(14)), [Action::UseSlot { tab: 1, slot: 14 }]);
    assert!(bar.on_control(Control::SlotTab(5)).is_empty());
    assert_eq!(bar.tab, 1);
}

#[test]
fn key_names_read_as_the_lang_writes_them() {
    assert_eq!(retro_game::texts::key_name(67), "c");
    assert_eq!(retro_game::texts::key_name(49), "1");
    assert_eq!(retro_game::texts::key_name(112), "F1");
    assert_eq!(retro_game::texts::key_name(39), "Direita");
    assert_eq!(retro_game::texts::key_name(500), "Tecla 500");
    assert_eq!(MOLDS.len(), 34);
    let mut names = MOLDS.to_vec();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 34, "no mold twice");
    assert!(SCREENS.iter().all(|s| MOLDS.contains(&s.template)));
}

// ---------------------------------------------------------------- against the real templates

#[test]
fn every_mold_opens_and_every_control_has_a_box() {
    let Some(mut rec) = real_pack() else { return };
    for name in MOLDS {
        let placed = template::measure(&mut rec, name, (0.0, 0.0), &Default::default());
        assert!(placed.is_some_and(|p| !p.is_empty()), "{name}");
    }
    for screen in SCREENS {
        let layout = MenuLayout::from_pack(&mut rec, screen, (0.0, 0.0)).expect(screen.template);
        for (control, selector) in screen.controls {
            let r = layout
                .rect(*control)
                .unwrap_or_else(|| panic!("{}: {control:?} ({selector}) has no box", screen.template));
            assert!(r.2 > 0.5 && r.3 > 0.5, "{}: {control:?} {r:?}", screen.template);
        }
        for h in screen.hidden {
            assert!(template::resolve(&mut rec, screen.template, h).is_some(), "{}: hidden {h}", screen.template);
        }
    }
    for n in 0..10 {
        let t = symbol_template(n);
        assert!(template::measure(&mut rec, &t, (0.0, 0.0), &Default::default()).is_some(), "{t}");
    }
}

#[test]
fn a_click_in_the_middle_of_a_control_finds_it() {
    let Some(mut rec) = real_pack() else { return };
    let check = |rec: &mut Resources, screen: &MenuScreen, origin: (f32, f32), controls: &[Control]| {
        let layout = MenuLayout::from_pack(rec, screen, origin).unwrap();
        for c in controls {
            let (x, y) = center(layout.rect(*c).unwrap());
            assert_eq!(layout.control_at(x, y), Some(*c), "{} {c:?}", screen.template);
        }
        layout
    };
    let chat = check(
        &mut rec,
        &CHAT,
        (0.0, 400.0),
        &[
            Control::ChatToggle,
            Control::ChatSmileys,
            Control::ChatFilter(0),
            Control::ChatFilter(8),
            Control::ChatFilter(10),
        ],
    );
    // what the chat hides does not answer: the panel of smileys is not open
    let (x, y) = center(chat.rect(Control::SmileyPanel).unwrap());
    assert_ne!(chat.control_at(x, y), Some(Control::SmileyPanel));
    check(
        &mut rec,
        &OPTIONS,
        (0.0, 0.0),
        &[Control::Tab(0), Control::Tab(1), Control::Tab(2), Control::Default, Control::Confirm, Control::List],
    );
    let menu = check(
        &mut rec,
        &MAIN_MENU,
        (0.0, 0.0),
        &[Control::MenuOptions, Control::MenuQuit, Control::MenuHelp, Control::MenuBugs],
    );
    let (x, y) = center(menu.rect(Control::MenuSubscribe).unwrap());
    assert_eq!(menu.control_at(x, y), Some(Control::MenuBugs), "the subscribe button is hidden, the bug one answers");
    check(&mut rec, &SHORTCUTS, (0.0, 0.0), &[Control::Default, Control::Confirm, Control::List]);
    check(
        &mut rec,
        &KEY_CODE,
        (0.0, 0.0),
        &[Control::Symbol(0), Control::Symbol(9), Control::Validate, Control::NoCode],
    );
    check(&mut rec, &SLOT_BAR, (0.0, 0.0), &[Control::Slot(1), Control::Slot(14)]);
    check(&mut rec, &SMILEYS, (0.0, 0.0), &[Control::SmileyGrid, Control::EmoteGrid]);
}

#[test]
fn a_click_on_the_real_screens_runs_through_the_state() {
    let Some(mut rec) = real_pack() else { return };
    // the options window: a tab, then a row of the list
    let layout = MenuLayout::from_pack(&mut rec, &OPTIONS, (0.0, 0.0)).unwrap();
    let mut options = Options::default();
    let (x, y) = center(layout.rect(Control::Tab(2)).unwrap());
    options.on_control(layout.control_at(x, y).unwrap());
    assert_eq!(options.tab, OptionTab::Display);
    let list = layout.rect(Control::List).unwrap();
    let row = Options::row_at(list, list.1 + ITEM_ROW_HALF).unwrap();
    assert_eq!(options.click_row(row), [Action::Option { key: "GRID", on: true }]);
    let lang = rec.lang.texts.clone();
    let fills = options.fills(&layout, &lang);
    let Some(Fill::ItemRows(rows)) = fills.get(layout.path(Control::List).unwrap()).first() else { panic!("rows") };
    assert_eq!(rows.len(), 18);
    assert_eq!((rows[0].right.as_str(), rows[1].right.as_str()), ("Sim", "Sim"));
    assert!(!rows[0].name.is_empty() && rows[0].name != "Opção", "the name comes from the lang: {}", rows[0].name);
    assert!(fills.get(layout.path(Control::Tab(2)).unwrap()).contains(&Fill::Pressed));
    assert!(fills.get(layout.path(Control::Tab(0)).unwrap()).contains(&Fill::Released));

    // the main menu: the bug button and the subscribe one swap
    let layout = MenuLayout::from_pack(&mut rec, &MAIN_MENU, (0.0, 0.0)).unwrap();
    let plain = MainMenu::default().fills(&layout);
    assert!(!plain.get(layout.path(Control::MenuSubscribe).unwrap()).contains(&Fill::Hidden));
    assert!(plain.get(layout.path(Control::MenuBugs).unwrap()).contains(&Fill::Hidden));
    let paying = MainMenu { subscriber: true }.fills(&layout);
    assert!(paying.get(layout.path(Control::MenuSubscribe).unwrap()).contains(&Fill::Hidden));
    assert!(!paying.get(layout.path(Control::MenuBugs).unwrap()).contains(&Fill::Hidden));

    // the chat: the smiley panel shows when open, a filter button is pressed when on
    let layout = MenuLayout::from_pack(&mut rec, &CHAT, (0.0, 400.0)).unwrap();
    let mut chat = ChatBox::default();
    let closed = chat.fills(&layout);
    let panel = layout.path(Control::SmileyPanel).unwrap();
    assert!(closed.get(panel).contains(&Fill::Hidden));
    chat.on_control(Control::ChatSmileys);
    assert!(!chat.fills(&layout).get(panel).contains(&Fill::Hidden));
    let trade = layout.path(Control::ChatFilter(7)).unwrap();
    assert!(closed.get(trade).contains(&Fill::Released));
    assert!(closed.get(layout.path(Control::ChatFilter(0)).unwrap()).contains(&Fill::Pressed));

    // the door code: the typed places go to the display
    let layout = MenuLayout::from_pack(&mut rec, &KEY_CODE, (0.0, 0.0)).unwrap();
    let mut code = KeyCode::default();
    let (x, y) = center(layout.rect(Control::Symbol(7)).unwrap());
    code.on_control(layout.control_at(x, y).unwrap());
    let fills = code.fills(&layout);
    assert_eq!(fills.get(layout.path(Control::Display).unwrap()), [Fill::Text("7_______".into())]);

    // the shortcuts window with the real lang: the default keyboard type, grouped, with the keys of the lang
    let layout = MenuLayout::from_pack(&mut rec, &SHORTCUTS, (0.0, 0.0)).unwrap();
    let w = ShortcutsWindow::new(&rec.lang.shortcuts, DEFAULT_KEYBOARD);
    assert!(w.rows().len() > 70, "{} rows", w.rows().len());
    assert!(matches!(w.rows()[0], ShortcutRow::Heading(_)));
    assert_eq!(w.key_text("CHARAC", 0), "c");
    assert_eq!(w.action_for(KeyPress { code: 67, ctrl: false, shift: false }), Some("CHARAC"));
    let fills = w.fills(&layout);
    let Some(Fill::ItemRows(rows)) = fills.get(layout.path(Control::List).unwrap()).first() else { panic!("rows") };
    assert!(!rows.is_empty() && rows.len() <= Options::page(layout.rect(Control::List).unwrap()));

    // a fight effect row of the panel that replaces the chat
    let f = effect_row(&mut rec, "Dano", "10 a 12", "Fogo");
    assert_eq!(f.get(&template::resolve(&mut rec, EFFECT_ROW, "Label#0").unwrap()), [Fill::Text("Dano".into())]);
}

const ITEM_ROW_HALF: f32 = template::ITEM_ROW / 2.0;

#[test]
fn the_chat_state_follows_the_channels_and_sends_the_chat_packets() {
    use retro_game::state::{GameState, Output};
    use retro_protocol::{ClientMessage as C, ServerMessage as S};
    let mut game = GameState::new(1);
    game.apply(&S::ChatChannels { on: true, channels: "i*#$".into() });
    game.apply(&S::ChatChannels { on: true, channels: "$:".into() });
    assert_eq!(game.channels, "i*#$:");
    game.apply(&S::ChatChannels { on: false, channels: "#".into() });
    assert_eq!(game.channels, "i*$:");
    game.apply(&S::ServerDate { year: 2026, month: 11, day: 17 });
    assert_eq!(game.server_date, Some((2026, 11, 17)));
    game.apply(&S::WhoIsAnswer { nickname: "ana".into(), name: "Bow".into(), area: 45 });
    assert_eq!(game.who_is, Some(("ana".into(), "Bow".into(), 45)));
    game.apply(&S::SmileyShown { actor: 7, smiley: 3 });
    assert_eq!(game.smileys, vec![(7, 3)]);
    let sent = |out: Vec<Output>| match &out[..] {
        [Output::Send(m)] => m.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(sent(game.speak_in(':', " vendo ")), C::Speak { channel: ':', text: "vendo".into() });
    assert_eq!(sent(game.speak_in('*', "/Cris oi")), C::Whisper { name: "Cris".into(), text: "oi".into() });
    assert!(game.speak_in('*', "  ").is_empty());
    assert_eq!(sent(game.set_channel(false, '%')), C::Channel { on: false, channel: '%' });
    assert_eq!(sent(game.ask_date()), C::AskDate);
    assert_eq!(sent(game.ask_who_is("")), C::WhoIs(String::new()));
    assert_eq!(sent(game.toggle_state(true)), C::SetState('I'));
    assert_eq!(sent(game.toggle_state(false)), C::SetState('A'));
    assert_eq!(sent(game.show_smiley(4)), C::Smiley(4));
}
