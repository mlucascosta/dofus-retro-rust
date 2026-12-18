//! The stand window, the merchant tax and the shortcut bar of the client, driven by the text of the packets.

use retro_game::state::GameState;
use retro_protocol::ServerMessage as S;

fn feed(g: &mut GameState, raw: &str) {
    g.apply(&S::read(raw).unwrap());
}

#[test]
fn the_stand_window_follows_the_packets_and_leaving_closes_it() {
    let mut g = GameState::new(1);
    feed(&mut g, "EL7;3;9101;;500");
    assert!(g.stand.is_none(), "no window open: the list is not kept");
    feed(&mut g, "ECK4|9");
    feed(&mut g, "EL7;3;9101;7e#1;500|8;1;9102;;60");
    let w = g.stand.as_ref().unwrap();
    assert_eq!(w.seller, Some(9));
    assert_eq!(w.lines.len(), 2);
    assert_eq!(w.lines[0].price, 500);
    feed(&mut g, "EL8;1;9102;;60");
    assert_eq!(g.stand.as_ref().unwrap().lines.len(), 1);
    feed(&mut g, "EV");
    assert!(g.stand.is_none());
    feed(&mut g, "ECK6");
    assert_eq!(g.stand.as_ref().unwrap().seller, None, "the own stand");
}

#[test]
fn the_tax_and_the_shortcut_bar_are_kept() {
    let mut g = GameState::new(1);
    feed(&mut g, "Eq1|1|15");
    assert_eq!(g.merchant_tax, Some(15));
    feed(&mut g, "OrA4;9101;7e#1");
    feed(&mut g, "OrA6;9102;");
    feed(&mut g, "OrR4");
    assert_eq!(g.shortcuts.len(), 1);
    assert_eq!(g.shortcuts[&6], (9102, String::new()));
}
