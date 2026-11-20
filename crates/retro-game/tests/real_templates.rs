//! The role table against the real templates of the data pack (structure only; no art needed): every role of every
//! screen resolves to a component, and every template reads and measures without error. Skipped without
//! `DOFUS_RETRO_DADOS` (the pack folder, with `interface/programa/loader/moldes`).

use retro_game::resources::{Resources, PROGRAM_FOLDER};
use retro_game::template::{self, Fills};
use retro_game::ui_roles;

#[test]
fn roles_resolve_in_the_real_templates() {
    let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
    let pack = std::path::PathBuf::from(pack);
    let folder = pack.join(PROGRAM_FOLDER).join("moldes");
    if !folder.exists() {
        eprintln!("no templates in {}", folder.display());
        return;
    }
    let mut rec = Resources::open(&pack, "pt").unwrap();
    let mut missing = Vec::new();
    for st in ui_roles::SCREENS {
        for (role, sel) in st.roles {
            match template::resolve(&mut rec, st.template, sel) {
                Some(p) => {
                    let placed = template::measure(&mut rec, st.template, st.origin, &Fills::default()).unwrap();
                    let b = placed.iter().find(|x| x.path == p).map(|x| x.rect);
                    eprintln!("{} {role:?} {sel} -> {p} {b:?}", st.template);
                }
                None => missing.push(format!("{} {role:?} {sel}", st.template)),
            }
        }
    }
    let mut n = 0;
    for e in std::fs::read_dir(&folder).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().trim_end_matches(".json").to_owned();
        assert!(template::measure(&mut rec, &name, (0.0, 0.0), &Fills::default()).is_some(), "{name}");
        n += 1;
    }
    eprintln!("{n} templates measured");
    assert!(missing.is_empty(), "roles without a component: {missing:#?}");
}
