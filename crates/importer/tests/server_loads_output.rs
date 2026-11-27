//! Loads the output folder named by `DOFUS_RETRO_SERVER_DATA_DUMP` with the server's own loaders. The folder is
//! written by `retro-importer` outside the repository. The test is skipped when the variable is not set, so the
//! default test run never needs real data.
//!
//! The monster files are read with the server's full monster loader, which also reads `grupos-mapas.txt` (spec 46
//! §6.14). The workshop recipes are read the same way (spec 46 §10), and so are the zaaps (spec 46 §11).

#[test]
fn server_loads_the_importer_output() {
    let Some(dir) = std::env::var_os("DOFUS_RETRO_SERVER_DATA_DUMP") else {
        eprintln!("DOFUS_RETRO_SERVER_DATA_DUMP is not set: skipped");
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    game_server::spells::load(Some(&dir)).expect("the server loads the spell files");

    if dir.join("experiencia.txt").exists() {
        game_server::experience::Levels::load(Some(&dir)).expect("the server loads the levels");
    }

    if dir.join("monstros.txt").exists() {
        game_server::monsters::Table::load(Some(&dir)).expect("the server loads the monsters and their groups");
    }

    if dir.join("receitas.txt").exists() {
        game_server::crafting::Recipes::load(Some(&dir)).expect("the server loads the workshop recipes");
    }

    if dir.join("zaaps.txt").exists() {
        game_server::zaaps::Zaaps::load(Some(&dir)).expect("the server loads the zaaps");
    }
}
