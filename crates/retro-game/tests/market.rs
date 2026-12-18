//! The market window of the client, driven by the text of the packets the server sends.

use retro_game::state::GameState;
use retro_protocol::ServerMessage as S;

fn feed(g: &mut GameState, raw: &str) {
    g.apply(&S::read(raw).unwrap());
}

#[test]
fn the_window_follows_the_packets_and_leaving_closes_it() {
    let mut g = GameState::new(1);
    assert!(g.market.is_none());
    feed(&mut g, "EHl9101|1;7e#1;50;;;9101");
    assert!(g.market.is_none(), "no window open: the lines are not kept");
    feed(&mut g, "ECK11|1,10,100;10;1.0;2000;200;-1;1500");
    feed(&mut g, "EHL10|9101;9102");
    feed(&mut g, "EHl9101|1;7e#1;50;;;9101|2;7e#2;70;;900;9101");
    feed(&mut g, "EHm-1");
    feed(&mut g, "EHm+2|9101|7e#2|65||900");
    let w = g.market.as_ref().unwrap();
    assert!(!w.selling);
    assert_eq!(w.category, Some((10, vec![9101, 9102])));
    assert_eq!(w.lines.len(), 1);
    assert_eq!(w.price(2, 0), Some(65));
    assert_eq!(w.price(2, 2), Some(900));
    feed(&mut g, "EV");
    assert!(g.market.is_none());
}

#[test]
fn the_selling_window_keeps_the_list_of_the_account() {
    let mut g = GameState::new(1);
    feed(&mut g, "ECK10|1,10,100;10;1.0;2000;200;-1;1500");
    feed(&mut g, "EL4;10;9101;7e#1;300;1500");
    feed(&mut g, "EmK+5|1|9101|7e#1|20|1500");
    assert_eq!(g.market.as_ref().unwrap().mine.len(), 2);
    feed(&mut g, "EmK-4");
    let w = g.market.as_ref().unwrap();
    assert!(w.selling);
    assert_eq!(w.mine.iter().map(|e| e.id).collect::<Vec<_>>(), vec![5]);
}
