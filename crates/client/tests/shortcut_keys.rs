//! The keys of the client (C18): a key pressed in the game opens the screen the reference binds to it, through the same
//! `Ui` state models the clicks use. Pure data over `App::key`: no window, no socket, no image.

use client::app::{App, SoundPlayer};
use retro_game::shortcut_keys::{code, KeyPress, BROWSE};
use retro_game::sound::SoundCommand;
use retro_game::ui::Screen;
use retro_game::windows::Kind;

struct Quiet;
impl SoundPlayer for Quiet {
    fn play(&mut self, _: &SoundCommand) {}
}

fn app_in_the_game() -> App {
    let mut app = App::new(None, String::new(), Box::new(Quiet));
    app.ui.screen = Screen::Game;
    app
}

fn key(c: char) -> KeyPress {
    KeyPress::from_char(c).unwrap()
}

#[test]
fn a_key_opens_the_window_it_is_bound_to_and_the_same_key_closes_it() {
    let mut app = app_in_the_game();
    for (c, kind) in
        [('c', Kind::Stats), ('s', Kind::Spells), ('i', Kind::Inventory), ('q', Kind::Quests), ('f', Kind::Friends)]
    {
        assert!(app.key(key(c)), "{c} is a shortcut");
        assert!(app.ui.window_is(kind), "{c} opens {kind:?}");
        assert!(app.key(key(c)));
        assert!(!app.ui.window_is(kind));
    }
}

#[test]
fn a_key_that_is_not_a_shortcut_is_left_to_the_chat() {
    let mut app = app_in_the_game();
    assert!(!app.key(key('z')));
    assert!(!app.key(KeyPress::function(2).unwrap()));
    assert!(app.ui.window.is_none());
}

#[test]
fn outside_the_game_the_keys_type() {
    let mut app = App::new(None, String::new(), Box::new(Quiet));
    assert_eq!(app.ui.screen, Screen::Input);
    assert!(!app.key(key('i')));
}

#[test]
fn the_browser_key_opens_the_next_screen_and_escape_closes_it() {
    let mut app = app_in_the_game();
    assert!(app.key(BROWSE));
    assert!(app.ui.window_is(Kind::Stats), "the first screen of the list the reserve can open");
    assert!(app.key(KeyPress::plain(code::ESCAPE)));
    assert!(app.ui.window.is_none());
}
