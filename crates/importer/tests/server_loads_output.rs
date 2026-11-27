//! Loads the output folder named by `DOFUS_RETRO_SERVER_DATA_DUMP` with the server's own loaders. The folder is
//! written by `retro-importer` outside the repository. The test is skipped when the variable is not set, so the
//! default test run never needs real data.
//!
//! The monster files are read with the server's readers. The server's full monster loader also needs
//! `grupos-mapas.txt`, which the importer does not write yet (spec 46, P-M1): without that file the test reads the
//! three monster files with the parts of the loader that read them, and says so.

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
        if dir.join("grupos-mapas.txt").exists() {
            game_server::monsters::Table::load(Some(&dir)).expect("the server loads the monsters");
        } else {
            eprintln!("grupos-mapas.txt is not in the folder: the monster files are read with the parts only (P-M1)");
            let read = |name: &str| std::fs::read_to_string(dir.join(name)).expect("the monster file is there");
            let table = game_server::monsters::Table::parse(&read("monstros.txt"), "")
                .expect("the server reads the monster templates")
                .with_sheets(&read("monstros-fichas.txt"))
                .expect("the server reads the monster sheets");
            if dir.join("monstros-recompensas.txt").exists() {
                table.with_rewards(&read("monstros-recompensas.txt")).expect("the server reads the rewards");
            }
        }
    }
}
