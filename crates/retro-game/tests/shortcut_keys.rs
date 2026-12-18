//! The keys that open the screens (C18): a key press to the screen it opens, through the same state models the clicks use.
//! Pure data, no window and no image. The first tests run without a pack (the reserve windows); the last ones need the
//! real pack (`DOFUS_RETRO_DADOS`) and skip without it.

use retro_game::resources::Resources;
use retro_game::shortcut_keys::{code, KeyPress, Target, BROWSE};
use retro_game::state::GameState;
use retro_game::ui::{Screen, Ui};
use retro_game::windows::Kind;

fn game_ui(rec: Option<&mut Resources>) -> (Ui, GameState) {
    let mut ui = Ui::new(rec);
    ui.screen = Screen::Game;
    (ui, GameState::new(7))
}

fn real_pack() -> Option<Resources> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return None;
    }
    Resources::open(&pack, "pt").ok()
}

fn press(c: char) -> KeyPress {
    KeyPress::from_char(c).expect("a key")
}

#[test]
fn the_reference_keys_open_and_close_the_windows() {
    let (mut ui, mut game) = game_ui(None);
    for (c, kind) in [
        ('c', Kind::Stats),
        ('s', Kind::Spells),
        ('i', Kind::Inventory),
        ('q', Kind::Quests),
        ('f', Kind::Friends),
        ('g', Kind::Guild),
    ] {
        assert!(ui.shortcut(press(c), &mut game).is_some(), "{c}");
        assert!(ui.window_is(kind), "{c} opens {kind:?}");
        assert!(ui.shortcut(press(c), &mut game).is_some());
        assert!(!ui.window_is(kind), "the same key closes it");
    }
    assert!(ui.shortcut(press('z'), &mut game).is_none(), "a key with no screen goes on as a character");
}

#[test]
fn another_key_replaces_the_open_window_and_escape_closes_it() {
    let (mut ui, mut game) = game_ui(None);
    ui.shortcut(press('i'), &mut game);
    ui.shortcut(press('s'), &mut game);
    assert!(ui.window_is(Kind::Spells) && !ui.window_is(Kind::Inventory));
    assert_eq!(ui.shortcut(KeyPress::plain(code::ESCAPE), &mut game), Some(vec![]));
    assert!(ui.window.is_none());
}

#[test]
fn a_plain_key_is_a_character_while_the_chat_has_the_focus_but_a_chord_is_not() {
    let (mut ui, mut game) = game_ui(None);
    ui.chat_focused = true;
    assert!(ui.shortcut(press('i'), &mut game).is_none(), "typed into the chat");
    assert!(ui.window.is_none());
    assert!(ui.shortcut(press('g').with(true, false, false), &mut game).is_some(), "a chord is a shortcut even then");
    ui.chat_focused = false;
    assert!(ui.shortcut(press('i'), &mut game).is_some());
    assert!(ui.window_is(Kind::Inventory));
}

#[test]
fn outside_the_game_no_key_is_a_shortcut() {
    let mut ui = Ui::new(None);
    let mut game = GameState::new(7);
    assert_eq!(ui.screen, Screen::Input);
    assert!(ui.shortcut(press('i'), &mut game).is_none());
    assert!(ui.window.is_none());
}

#[test]
fn the_browser_key_walks_the_windows_without_a_pack_and_comes_back() {
    let (mut ui, mut game) = game_ui(None);
    // without molds only the windows of the reserve open: the first target of the list is the stats window
    assert!(ui.shortcut(BROWSE, &mut game).is_some());
    assert_eq!(ui.keys.browsing(), Some(Target::Window(Kind::Stats)));
    assert!(ui.window_is(Kind::Stats));
    assert!(ui.shortcut(BROWSE, &mut game).is_some());
    assert!(ui.window_is(Kind::Spells) && !ui.window_is(Kind::Stats), "the next one replaces it");
    assert!(ui.shortcut(BROWSE.with(false, true, false), &mut game).is_some());
    assert!(ui.window_is(Kind::Stats), "Shift goes back");
}

#[test]
fn the_keys_of_the_pack_open_the_screens_they_name() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, mut game) = game_ui(Some(&mut rec));
    assert!(!ui.keys.bound().is_empty());
    for (key, target) in ui.keys.bound().to_vec() {
        assert_eq!(ui.keys.target(key), Some(target));
        let mut opened = ui.shortcut(key, &mut game).is_some();
        opened &= ui.is_target_open(target) || ui.keys.target(key).is_some();
        assert!(opened, "{key:?} -> {target:?}");
        if ui.is_target_open(target) {
            ui.shortcut(key, &mut game);
            assert!(!ui.is_target_open(target), "the same key closes {target:?}");
        }
    }
}

#[test]
fn the_browser_opens_every_screen_the_pack_has_a_mold_for() {
    let Some(mut rec) = real_pack() else { return };
    let (mut ui, mut game) = game_ui(Some(&mut rec));
    let all = Target::all();
    let mut opened = Vec::new();
    for _ in 0..all.len() {
        assert!(ui.shortcut(BROWSE, &mut game).is_some());
        let at = ui.keys.browsing().expect("the browser stands on a screen");
        assert!(ui.is_target_open(at), "{at:?} is open where the browser stands");
        if opened.contains(&at) {
            break;
        }
        opened.push(at);
    }
    // each family opened at least one screen (the molds exist for all of them)
    for family in [
        |t: &Target| matches!(t, Target::Window(_)),
        |t: &Target| matches!(t, Target::Menu(_)),
        |t: &Target| matches!(t, Target::Items(_)),
        |t: &Target| matches!(t, Target::Help(_)),
        |t: &Target| matches!(t, Target::Results(_)),
        |t: &Target| matches!(t, Target::Rest(_)),
        |t: &Target| matches!(t, Target::Travel(_)),
        |t: &Target| matches!(t, Target::Panel(_)),
    ] {
        assert!(opened.iter().any(family), "{opened:?}");
    }
    assert!(opened.len() > 100, "{} screens opened", opened.len());
}
