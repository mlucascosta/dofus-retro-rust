//! The last third of the screens: the ask, quantity, document and Temporis models (always run) and the layout of
//! every template against the real pack, so that every template of the pack is in use (skipped without
//! `DOFUS_RETRO_DADOS`).

use retro_game::extra_panels::*;
use retro_game::resources::{Resources, PROGRAM_FOLDER};
use retro_game::template::{self, Fills};
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn real_pack() -> Option<(Resources, std::path::PathBuf)> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    let folder = pack.join(PROGRAM_FOLDER).join("moldes");
    if !folder.exists() {
        return None;
    }
    Some((Resources::open(&pack, "pt").ok()?, folder))
}

#[test]
fn the_families_hold_the_declared_count_without_repeats() {
    let all: Vec<&str> = molds().collect();
    assert_eq!(all.len(), COUNT);
    let mut sorted = all.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), COUNT);
    assert!(retro_game::window_panels::molds().all(|m| !all.contains(&m)), "no template in two modules");
}

#[test]
fn invitations_become_questions_with_their_answers() {
    let mut g = retro_game::state::GameState::new(1);
    assert!(ask_from(&g).is_none());
    g.party_invite = Some(("ana".into(), "eu".into()));
    let a = ask_from(&g).unwrap();
    assert_eq!(a.click("yes"), Some(C::PartyAccept));
    assert_eq!(a.click("no"), Some(C::PartyRefuse));
    assert_eq!(a.click("text"), None);
}

#[test]
fn the_quantity_is_held_between_its_bounds() {
    let mut q = Quantity::new(1, 50);
    q.type_text("abc");
    assert_eq!(q.value, 1);
    q.type_text("1 000");
    assert_eq!(q.value, 50);
    q.type_text("7");
    assert_eq!(q.value, 7);
    assert!(!q.click("min") && q.value == 1);
    assert!(!q.click("max") && q.value == 50);
    assert!(q.click("ok"));
}

#[test]
fn the_search_needs_every_word() {
    let t = vec!["Como lutar".to_owned(), "Como pescar".to_owned(), "Zaap".to_owned()];
    assert_eq!(search_articles(&t, "como PES"), vec![&t[1]]);
    assert_eq!(search_articles(&t, "").len(), 3);
}

#[test]
fn the_document_opens_turns_pages_and_closes() {
    let mut g = retro_game::state::GameState::new(1);
    g.apply(&S::read("dCK12_2026").unwrap());
    assert!(g.document.open && g.document.id == 12);
    assert_eq!(g.document.click("next", 2), None);
    assert_eq!(g.document.page, 1);
    g.document.click("next", 2);
    assert_eq!(g.document.page, 1);
    assert_eq!(g.document.click("close", 2), Some(C::DocumentClose));
    g.apply(&S::read("dV").unwrap());
    assert!(!g.document.open);
}

#[test]
fn the_tabs_and_the_banner_icons_resolve() {
    assert_eq!(TemporisTab::of("tab_drop"), Some(TemporisTab::Drop));
    assert_eq!(TemporisTab::of("x"), None);
    assert_eq!(banner_target("UI_BannerGuildIcon"), Some(BannerTarget::Guild));
    assert!(BANNER_ICONS.iter().all(|(m, _)| molds().any(|x| x == *m)));
}

#[test]
fn every_template_of_the_families_loads_and_has_a_layout() {
    let Some((mut rec, _)) = real_pack() else { return };
    let mut empty = Vec::new();
    for mold in molds() {
        let placed = template::measure(&mut rec, mold, (0.0, 0.0), &Fills::default());
        let placed = placed.unwrap_or_else(|| panic!("{mold} opens and measures"));
        if placed.is_empty() {
            empty.push(mold);
        }
    }
    // templates that are only a frame for art loaded at run time have no component of their own
    println!("{} templates without a component: {empty:?}", empty.len());
    assert!(empty.len() <= 3, "too many empty templates: {empty:?}");
}

#[test]
fn the_main_windows_have_the_controls_the_models_name() {
    let Some((mut rec, _)) = real_pack() else { return };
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

#[test]
fn every_template_of_the_pack_is_in_use() {
    let Some((_, folder)) = real_pack() else { return };
    let used: Vec<&str> = molds().chain(retro_game::window_panels::molds()).collect();
    let mut missing = Vec::new();
    for e in std::fs::read_dir(folder).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().trim_end_matches(".json").to_owned();
        let src = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))
            .unwrap()
            .flatten()
            .any(|f| std::fs::read_to_string(f.path()).is_ok_and(|s| s.contains(&format!("\"{name}\""))));
        if !src && !used.contains(&name.as_str()) {
            missing.push(name);
        }
    }
    assert!(missing.is_empty(), "templates nobody names: {missing:?}");
}
