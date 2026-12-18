//! The state of the stable, the pen and the sale panel in the client, driven by server messages, and the mount windows as
//! a model; the templates of the real pack (skipped without `DOFUS_RETRO_DADOS`) have the controls the model names.

use retro_game::mount_panels::*;
use retro_game::state::GameState;
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn feed(g: &mut GameState, raw: &str) {
    g.apply(&S::read(raw).unwrap());
}

#[test]
fn the_stable_opens_with_its_mounts_and_the_pen_ones() {
    let mut g = GameState::new(1);
    feed(&mut g, "ECK16|1:a;2:b~3:c");
    assert!(g.mounts.open);
    assert_eq!((g.mounts.stable.len(), g.mounts.pen.len()), (2, 1));
    g.mounts.close();
    assert!(!g.mounts.open);
}

#[test]
fn a_mount_goes_from_the_stable_to_the_pen_and_back() {
    let mut g = GameState::new(1);
    feed(&mut g, "ECK16|1:a;2:b~");
    feed(&mut g, "Ee-1");
    assert_eq!(g.mounts.stable, ["2:b"]);
    feed(&mut g, "Ef+1:a");
    assert_eq!(g.mounts.pen, ["1:a"]);
    feed(&mut g, "Ef-1");
    assert!(g.mounts.pen.is_empty());
    feed(&mut g, "Ee+1:a");
    assert_eq!(g.mounts.stable.len(), 2);
}

#[test]
fn the_description_is_kept_and_the_sale_panel_closes_with_rv() {
    let mut g = GameState::new(1);
    feed(&mut g, "Rd7:x");
    assert_eq!(g.mounts.viewed.as_deref(), Some("7:x"));
    g.mounts.open_sale();
    assert!(g.mounts.sale_open);
    feed(&mut g, "Rv");
    assert!(!g.mounts.sale_open);
}

#[test]
fn the_clicks_ask_the_packets_of_the_paddock() {
    assert_eq!(move_mount(true, 5), C::PenMove { action: 'p', id: 5 });
    assert_eq!(move_mount(false, 5), C::PenMove { action: 'g', id: 5 });
    assert_eq!(on_sale_control(SALE_VALIDATE, 900), Click::Ask(C::MountSellPark(900)));
    assert_eq!(on_sale_control(SALE_CANCEL, 0), Click::Close(Some(C::MountClosePanel)));
    assert_eq!(on_sale_control(TITLE, 0), Click::None);
    assert_eq!(buy_paddock(), C::MountBuyPark);
    assert_eq!(describe_in_pen(4), C::MountDescribeInPark(4));
    assert_eq!(remove_object(50), C::MountRemoveObject(50));
}

#[test]
fn the_real_templates_have_the_controls_the_model_names() {
    use retro_game::resources::Resources;
    use retro_game::template;
    let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
    let pack = std::path::PathBuf::from(pack);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return;
    }
    let mut rec = Resources::open(&pack, "pt").unwrap();
    for mold in MOLDS {
        assert!(template::resolve(&mut rec, mold, CLOSE).is_some(), "{CLOSE} is in {mold}");
    }
    assert!(template::resolve(&mut rec, PANEL_MOLD, PANEL_ACTION).is_some());
    assert!(template::resolve(&mut rec, STORAGE_MOLD, TITLE).is_some());
    for name in [SALE_PRICE, SALE_VALIDATE, SALE_CANCEL] {
        assert!(template::resolve(&mut rec, SALE_MOLD, name).is_some(), "{name} is in {SALE_MOLD}");
    }
    assert!(template::resolve(&mut rec, PANEL_MOLD, INVENTORY).is_some());
}
