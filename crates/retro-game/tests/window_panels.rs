//! The windows of the second third of the screens: the lists the server sends (zaap, zaapi, guild houses), the house
//! sale clicks (always run) and the layout of every template against the real pack (skipped without
//! `DOFUS_RETRO_DADOS`).

use retro_game::resources::Resources;
use retro_game::template::{self, Fills};
use retro_game::window_panels::*;
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn feed(g: &mut retro_game::state::GameState, raw: &str) {
    g.apply(&S::read(raw).unwrap());
}

fn real_pack() -> Option<Resources> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return None;
    }
    Resources::open(&pack, "pt").ok()
}

#[test]
fn the_families_hold_the_declared_count_without_repeats() {
    let all: Vec<&str> = molds().collect();
    assert_eq!(all.len(), COUNT);
    let mut sorted = all.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), COUNT, "no template is listed twice");
}

#[test]
fn the_zaap_list_opens_travels_and_closes() {
    let mut g = retro_game::state::GameState::new(1);
    feed(&mut g, "WC100|100;0|200;15|300;30");
    let w = &g.waypoints;
    assert!(w.open && w.kind == TravelKind::Zaap && w.current == 100);
    assert_eq!(w.destinations.len(), 3);
    assert_eq!(w.go(1), Some(C::ZaapUse(200)));
    assert_eq!(w.go(9), None);
    assert_eq!(w.row_text(2, "Mapa"), Some("Mapa (30 kamas)".to_owned()));
    assert_eq!(w.close(), C::ZaapLeave);
    feed(&mut g, "WUE");
    assert!(g.waypoints.refused);
    feed(&mut g, "WV");
    assert!(!g.waypoints.open && g.waypoints.destinations.is_empty());
}

#[test]
fn the_zaapi_list_uses_the_small_packets() {
    let mut g = retro_game::state::GameState::new(1);
    feed(&mut g, "Wc50|50;20|51;20");
    assert_eq!(g.waypoints.kind, TravelKind::Zaapi);
    assert_eq!(g.waypoints.go(1), Some(C::ZaapiUse(51)));
    assert_eq!(g.waypoints.close(), C::ZaapiLeave);
    feed(&mut g, "Wv");
    assert!(!g.waypoints.open);
}

#[test]
fn the_houses_of_the_guild_are_listed_and_teleport() {
    let mut g = retro_game::state::GameState::new(1);
    feed(&mut g, "gIH+7;ana;;0;128|9;beto;4,-3;0;1");
    let h = &g.guild_houses;
    assert_eq!(h.houses.len(), 2);
    assert_eq!(h.row_text(0).as_deref(), Some("Casa de ana"));
    assert_eq!(h.row_text(1).as_deref(), Some("Casa de beto [4,-3]"));
    assert_eq!(h.teleport(1), Some(C::GuildHouseTeleport(9)));
    feed(&mut g, "gIH+");
    assert!(g.guild_houses.houses.is_empty());
}

#[test]
fn the_house_sale_window_sells_cancels_and_buys() {
    assert_eq!(on_house_sale("validate", "1 500"), HouseClick::Ask(C::HouseSell(1500)));
    assert_eq!(on_house_sale("validate", ""), HouseClick::Ask(C::HouseSell(0)));
    assert_eq!(on_house_sale("validate", "-5"), HouseClick::Nothing);
    assert_eq!(on_house_sale("validate", "abc"), HouseClick::Nothing);
    assert_eq!(on_house_sale("cancel", ""), HouseClick::Ask(C::HouseClose));
    assert_eq!(on_house_sale("price", ""), HouseClick::Nothing);
    assert_eq!(house_buy(), C::HouseBuy);
}

#[test]
fn every_template_of_the_families_loads_and_has_a_layout() {
    let Some(mut rec) = real_pack() else { return };
    for mold in molds() {
        let placed = template::measure(&mut rec, mold, (0.0, 0.0), &Fills::default());
        assert!(placed.is_some_and(|p| !p.is_empty()), "{mold} opens and measures");
    }
}

#[test]
fn the_main_windows_have_the_controls_the_models_name() {
    let Some(mut rec) = real_pack() else { return };
    for screen in SCREENS {
        for (role, selector) in screen.controls {
            assert!(
                template::resolve(&mut rec, screen.mold, selector).is_some(),
                "{role} ({selector}) in {}",
                screen.mold
            );
        }
    }
}
