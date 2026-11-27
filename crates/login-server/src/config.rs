//! Accounts and servers. The accounts come from the store (`Accounts::from_store`, spec 49) or from text
//! (`Accounts::parse`, tests and the one-time import).

use retro_protocol::ids::ServerId;

/// One account. The password is kept as typed; the cipher is only used to check it against what the client sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    pub password: String,
    pub nickname: String,
}

/// The accounts known to the login.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Accounts(Vec<Account>);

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
            out.push(Account { name: name.into(), password: password.into(), nickname: nickname.into() });
        }
        Ok(Accounts(out))
    }

    /// The accounts the store holds.
    pub fn from_store(store: &store::Store) -> Result<Self, String> {
        let accounts = store.load()?.accounts;
        Ok(Accounts(
            accounts
                .into_iter()
                .map(|a| Account { name: a.name, password: a.password, nickname: a.nickname })
                .collect(),
        ))
    }

    /// Every account, in name order when it comes from the store.
    pub fn all(&self) -> &[Account] {
        &self.0
    }

    pub fn get(&self, name: &str) -> Option<&Account> {
        self.0.iter().find(|a| a.name == name)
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
        assert_eq!(a.get("outra").unwrap().password, "x");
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
