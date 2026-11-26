//! Loads the output folder named by `DOFUS_RETRO_SERVER_DATA_DUMP` with the server's own loaders. The folder is
//! written by `retro-importer` outside the repository. The test is skipped when the variable is not set, so the
//! default test run never needs real data.

#[test]
fn server_loads_the_importer_output() {
    let Some(dir) = std::env::var_os("DOFUS_RETRO_SERVER_DATA_DUMP") else {
        eprintln!("DOFUS_RETRO_SERVER_DATA_DUMP is not set: skipped");
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    game_server::spells::load(Some(&dir)).expect("the server loads the spell files");
}
