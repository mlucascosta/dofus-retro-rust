//! Accounts and servers. The accounts come from the store (`Accounts::from_store`, spec 49) or from text
//! (`Accounts::parse`, tests and the one-time import).

use retro_protocol::ids::ServerId;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// What an account keeps to check the password with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Secret {
    /// The password as typed in a text line (`Accounts::parse`: tests and the one-time import). Never read from the store.
    Clear(String),
    /// The Argon2 hash the store holds (spec 49, section 12).
    Hash(String),
}

/// One account. The client sends the password under the cipher of the connection; the login decrypts it and checks it
/// against the secret, so the server never needs to keep the clear text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    pub secret: Secret,
    /// The nickname; empty until the player chooses one (the login then asks for it).
    pub nickname: String,
    /// The secret question the login sends (`AQ`); empty for none.
    pub question: String,
    /// A game master: the login sends `AlK1` and takes the `BA` commands.
    pub moderator: bool,
    /// The ban on the account, if any.
    pub ban: Option<Ban>,
}

/// A ban on an account: `until` is the second it ends (None: it never ends).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ban {
    pub until: Option<u64>,
}

impl Ban {
    /// Whether the ban still holds at second `now`.
    pub fn holds(&self, now: u64) -> bool {
        self.until.is_none_or(|end| end > now)
    }
}

impl Account {
    /// An account with no question, no ban and no rights.
    pub fn new(name: &str, secret: Secret, nickname: &str) -> Self {
        Account {
            name: name.into(),
            secret,
            nickname: nickname.into(),
            question: String::new(),
            moderator: false,
            ban: None,
        }
    }
}

impl Account {
    /// Whether `typed` is the password of the account.
    pub fn password_is(&self, typed: &str) -> bool {
        match &self.secret {
            Secret::Clear(clear) => clear == typed,
            Secret::Hash(hash) => store::password::verify(typed, hash),
        }
    }

    /// The text line password, when the account came from text (for the import, which hashes it).
    pub fn clear_password(&self) -> Option<&str> {
        match &self.secret {
            Secret::Clear(clear) => Some(clear),
            Secret::Hash(_) => None,
        }
    }
}

/// The accounts known to the login.
#[derive(Debug, Clone, Default)]
pub struct Accounts {
    list: Vec<Account>,
    /// What the connections change while the login runs: the nicknames chosen and the authorized addresses.
    live: Arc<Mutex<Live>>,
    /// The store the nicknames and the questions are written to; none for accounts built from text.
    store: Option<Arc<store::Store>>,
}

#[derive(Debug, Default)]
struct Live {
    nicknames: BTreeMap<String, String>,
    questions: BTreeMap<String, String>,
    authorized: Vec<String>,
    /// The state a moderator set for a server (`SERVERSTATE`); a server not here is on.
    states: BTreeMap<ServerId, u8>,
}

impl PartialEq for Accounts {
    fn eq(&self, other: &Self) -> bool {
        self.list == other.list
    }
}

impl Eq for Accounts {}

impl Accounts {
    /// Reads lines `account:password:nickname`. Empty lines and lines starting with `#` are ignored. A password
    /// cannot contain `:`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut out = Vec::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split(':').collect();
            let [name, password, nickname] = parts[..] else {
                return Err(format!("line {}: expected account:password:nickname", number + 1));
            };
            if name.is_empty() || password.is_empty() || nickname.is_empty() {
                return Err(format!("line {}: empty field", number + 1));
            }
            out.push(Account::new(name, Secret::Clear(password.into()), nickname));
        }
        Ok(Accounts { list: out, live: Arc::default(), store: None })
    }

    /// The accounts the store holds, with the bans it keeps (spec 49).
    pub fn from_store(store: &store::Store) -> Result<Self, String> {
        let state = store.load()?;
        let list = state
            .accounts
            .into_iter()
            .map(|a| {
                let mut account = Account::new(&a.name, Secret::Hash(a.password_hash), &a.nickname);
                account.question = a.question;
                account.ban = state.bans.iter().find(|(who, _)| *who == a.name).map(|(_, until)| Ban { until: *until });
                account
            })
            .collect();
        Ok(Accounts { list, live: Arc::default(), store: None })
    }

    /// The same accounts, writing the nicknames and the questions they change to `store` from now on (spec 49 §14).
    pub fn attach(mut self, store: Arc<store::Store>) -> Self {
        self.store = Some(store);
        self
    }

    /// The same accounts with `account` added or replaced (tests and the caller that builds the list by hand).
    pub fn with(mut self, account: Account) -> Self {
        self.list.retain(|a| a.name != account.name);
        self.list.push(account);
        self
    }

    /// Every account, in name order when it comes from the store.
    pub fn all(&self) -> &[Account] {
        &self.list
    }

    pub fn get(&self, name: &str) -> Option<&Account> {
        self.list.iter().find(|a| a.name == name)
    }

    fn live(&self) -> std::sync::MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The nickname of the account: the one chosen while the login runs, else the one it holds.
    pub fn nickname_of(&self, name: &str) -> String {
        self.live()
            .nicknames
            .get(name)
            .cloned()
            .or_else(|| self.get(name).map(|a| a.nickname.clone()))
            .unwrap_or_default()
    }

    /// Whether `nickname` is an account name or the nickname of an account (letter case does not matter).
    pub fn nickname_taken(&self, nickname: &str) -> bool {
        let same = |other: &str| other.eq_ignore_ascii_case(nickname);
        self.list.iter().any(|a| same(&a.name) || same(&self.nickname_of(&a.name)))
    }

    /// Keeps the nickname chosen for the account, and writes it to the store when there is one. A failure is printed;
    /// the answer to the player stays.
    pub fn set_nickname(&self, name: &str, nickname: &str) {
        self.live().nicknames.insert(name.to_owned(), nickname.to_owned());
        if let Some(Err(error)) = self.store.as_ref().map(|s| s.set_account_nickname(name, nickname)) {
            eprintln!("login-server: the nickname was not written: {error}");
        }
    }

    /// The secret question of the account: the one set while the login runs, else the one it holds.
    pub fn question_of(&self, name: &str) -> String {
        self.live()
            .questions
            .get(name)
            .cloned()
            .or_else(|| self.get(name).map(|a| a.question.clone()))
            .unwrap_or_default()
    }

    /// Keeps the secret question of the account, and writes it to the store when there is one.
    pub fn set_question(&self, name: &str, question: &str) {
        self.live().questions.insert(name.to_owned(), question.to_owned());
        if let Some(Err(error)) = self.store.as_ref().map(|s| s.set_account_question(name, question)) {
            eprintln!("login-server: the question was not written: {error}");
        }
    }

    /// The state of a server for the list and for the choice: 1 on, 0 off, 2 saving. A moderator sets it with `SERVERSTATE`.
    pub fn server_state(&self, id: ServerId) -> u8 {
        self.live().states.get(&id).copied().unwrap_or(1)
    }

    pub fn set_server_state(&self, id: ServerId, state: u8) {
        self.live().states.insert(id, state);
    }

    /// Whether the address skips the password: a moderator authorized it.
    pub fn is_authorized(&self, address: &str) -> bool {
        self.live().authorized.iter().any(|a| a == address)
    }

    /// The addresses the moderators authorized (`BA` commands).
    pub fn authorized(&self) -> Vec<String> {
        self.live().authorized.clone()
    }

    pub fn authorize(&self, address: &str) {
        let mut live = self.live();
        if !live.authorized.iter().any(|a| a == address) {
            live.authorized.push(address.to_owned());
        }
    }

    /// Takes one address out; false when it was not there.
    pub fn unauthorize(&self, address: &str) -> bool {
        let mut live = self.live();
        let before = live.authorized.len();
        live.authorized.retain(|a| a != address);
        live.authorized.len() != before
    }

    /// Empties the list; returns how many were in it.
    pub fn clear_authorized(&self) -> usize {
        std::mem::take(&mut self.live().authorized).len()
    }
}

/// A game server the login offers. Its state is always "available" for now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerEntry {
    pub id: ServerId,
    pub host: String,
    pub port: u16,
}

impl ServerEntry {
    /// Reads `id@host:port`, for example `601@127.0.0.1:5555`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (id, address) = text.split_once('@').ok_or("game: expected id@host:port")?;
        let (host, port) = address.rsplit_once(':').ok_or("game: expected id@host:port")?;
        Ok(ServerEntry {
            id: ServerId(id.parse().map_err(|_| format!("game: bad id {id:?}"))?),
            host: host.to_owned(),
            port: port.parse().map_err(|_| format!("game: bad port {port:?}"))?,
        })
    }
}

/// Everything the login needs to answer: the client version it accepts, the accounts and the servers.
#[derive(Debug, Clone)]
pub struct Config {
    pub version: String,
    pub accounts: Accounts,
    pub servers: Vec<ServerEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_skip_blank_and_comment_lines() {
        let a = Accounts::parse("# comment\n\nconta:password:Nick\n  outra:x:Other \n").unwrap();
        assert_eq!(a.get("conta").unwrap().nickname, "Nick");
        assert!(a.get("outra").unwrap().password_is("x"));
        assert!(a.get("nao").is_none());
    }

    #[test]
    fn accounts_reject_bad_lines() {
        assert!(Accounts::parse("so-conta").is_err());
        assert!(Accounts::parse("a:b:c:d").is_err());
        assert!(Accounts::parse("a::c").is_err());
    }

    #[test]
    fn server_entry_parses_id_host_port() {
        let s = ServerEntry::parse("601@127.0.0.1:5555").unwrap();
        assert_eq!(s, ServerEntry { id: ServerId(601), host: "127.0.0.1".into(), port: 5555 });
        assert!(ServerEntry::parse("601-127.0.0.1:5555").is_err());
        assert!(ServerEntry::parse("601@127.0.0.1").is_err());
        assert!(ServerEntry::parse("x@127.0.0.1:5555").is_err());
    }
}
