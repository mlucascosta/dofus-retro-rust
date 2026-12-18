//! The one-time import of the old text files into the store (`ESPECIFICACOES/49-gravacao.md`, section 7).
//! `DIR` holds `accounts.txt` and `characters.txt`, and may hold `inventarios.txt` and `banco.txt`; a missing optional
//! file is an empty list. The text files are only read.

use game_server::bank::BankKamas;
use game_server::{Characters, Inventories};
use login_server::Accounts;
use std::path::Path;
use store::{Players, Store};

/// What the import wrote, for the message of the server.
#[derive(Debug, PartialEq, Eq)]
pub struct Imported {
    pub accounts: usize,
    pub characters: usize,
    pub objects: usize,
    pub banks: usize,
}

fn read(dir: &Path, name: &str, required: bool) -> Result<String, String> {
    match std::fs::read_to_string(dir.join(name)) {
        Ok(text) => Ok(text),
        Err(e) if !required && e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{}: {e}", dir.join(name).display())),
    }
}

/// Reads the text files of `dir` and writes them to `store` in one transaction.
pub fn import_text(store: &Store, dir: &Path) -> Result<Imported, String> {
    let accounts = Accounts::parse(&read(dir, "accounts.txt", true)?).map_err(|e| format!("accounts.txt: {e}"))?;
    let characters =
        Characters::parse(&read(dir, "characters.txt", true)?).map_err(|e| format!("characters.txt: {e}"))?;
    let inventories = Inventories::parse_text(&read(dir, "inventarios.txt", false)?)?;
    let banks = BankKamas::parse_text(&read(dir, "banco.txt", false)?)?;
    let players = Players {
        characters: characters.rows(&Default::default()),
        jobs: characters.all().map(|c| (c.id.0 as u64, c.jobs.clone())).filter(|(_, jobs)| !jobs.is_empty()).collect(),
        items: inventories.rows(),
        banks: banks.rows(),
        zaaps: Vec::new(),
        pets: Vec::new(),
        mounts: Vec::new(),
    };
    let rows = accounts
        .all()
        .iter()
        .map(|a| {
            let clear = a.clear_password().ok_or("accounts.txt: a text account without a clear password")?;
            let password_hash = store::password::hash(clear)?;
            Ok(store::Account {
                name: a.name.clone(),
                password_hash,
                nickname: a.nickname.clone(),
                question: String::new(),
                answer: String::new(),
                points: 0,
            })
        })
        .collect::<Result<Vec<store::Account>, String>>()?;
    store.import(&rows, &players)?;
    Ok(Imported {
        accounts: rows.len(),
        characters: players.characters.len(),
        objects: players.items.len(),
        banks: players.banks.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("server-import-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_old_text_files_land_in_the_store_and_a_second_import_is_refused() {
        let dir = folder("full");
        std::fs::write(dir.join("accounts.txt"), "# contas\nconta:senha:Nick\noutra:x:Other\n").unwrap();
        std::fs::write(
            dir.join("characters.txt"),
            "conta:Bow:2:0:5:1:2:-1:7:9:120:33:-1:4000:1002:77:j2,300;11,0\nconta:Breeze:4:1:1:-1:-1:-1\n",
        )
        .unwrap();
        std::fs::write(dir.join("inventarios.txt"), "# h\nBow:1:9001:2:6:1f#0#0#0\n@conta:2:9002:1::\n").unwrap();
        std::fs::write(dir.join("banco.txt"), "conta:500\n").unwrap();
        let store = Store::in_memory().unwrap();
        let done = import_text(&store, &dir).unwrap();
        assert_eq!(done, Imported { accounts: 2, characters: 2, objects: 2, banks: 1 });

        let state = store.load().unwrap();
        assert_eq!(state.accounts.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["conta", "outra"]);
        assert!(
            state.accounts.iter().all(|a| store::password::is_hash(&a.password_hash)),
            "no clear text in the store"
        );
        assert!(store::password::verify("senha", &state.accounts[0].password_hash));
        assert!(store::password::verify("x", &state.accounts[1].password_hash));
        let bow = &state.players.characters[0];
        assert_eq!(
            (bow.name.as_str(), bow.level, bow.place, bow.xp, bow.kamas, bow.life, bow.energy, bow.save_point),
            ("Bow", 5, Some((7, 9)), Some(120), 33, None, 4000, Some((1002, 77)))
        );
        assert_eq!(state.players.jobs, vec![(1, vec![(2, 300), (11, 0)])]);
        assert_eq!(state.players.items[0].effects, "1f#0#0#0");
        assert_eq!((state.players.items[1].owner.as_str(), state.players.items[1].position), ("@conta", None));
        assert_eq!(state.players.banks, vec![("conta".to_owned(), 500)]);
        assert!(state.players.zaaps.is_empty(), "the known zaaps did not exist in text");

        // the game reads it back as it reads any store
        let loaded = game_server::persist::load(std::sync::Arc::new(store)).unwrap();
        assert_eq!(loaded.characters.named("bow").unwrap().jobs, vec![(2, 300), (11, 0)]);
        assert_eq!(loaded.banks.get("conta"), 500);
        assert_eq!(loaded.inventories.of("Bow").len(), 1);
        assert!(import_text(&loaded.characters.store().unwrap().clone(), &dir).unwrap_err().contains("already has"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_optional_files_may_be_missing_and_the_required_ones_may_not() {
        let dir = folder("small");
        std::fs::write(dir.join("accounts.txt"), "conta:senha:Nick\n").unwrap();
        let store = Store::in_memory().unwrap();
        let err = import_text(&store, &dir).unwrap_err();
        assert!(err.contains("characters.txt"), "{err}");
        std::fs::write(dir.join("characters.txt"), "conta:Bow:2:0:1:-1:-1:-1\n").unwrap();
        assert_eq!(import_text(&store, &dir).unwrap(), Imported { accounts: 1, characters: 1, objects: 0, banks: 0 });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_bad_line_writes_nothing() {
        let dir = folder("bad");
        std::fs::write(dir.join("accounts.txt"), "conta:senha:Nick\n").unwrap();
        std::fs::write(dir.join("characters.txt"), "conta:Bow:2:0:1:-1:-1:-1\nconta:Bad:x\n").unwrap();
        let store = Store::in_memory().unwrap();
        assert!(import_text(&store, &dir).unwrap_err().starts_with("characters.txt: line 2"));
        let state = store.load().unwrap();
        assert!(state.accounts.is_empty() && state.players.characters.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
