//! State machine of one login connection. It takes one line from the client and answers with typed messages; it has
//! no sockets, so it is tested with synthetic lines.
//!
//! Order the client follows: version, account, encrypted password, queue (`Af`), server list (`Ax`), server choice
//! (`AX<id>`). Refusals are sent when the queue is requested, as the client waits for them there.

use crate::config::Config;
use crate::random::Random;
use crate::tickets::{Grant, TicketStore};
use retro_protocol::cipher;
use retro_protocol::server::ServerStatus;
use retro_protocol::{ClientMessage, ClientPhase, ServerMessage};

/// What to send after one line, and whether to close the connection after sending it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub messages: Vec<ServerMessage>,
    pub close: bool,
}

pub struct Session {
    key: String,
    phase: ClientPhase,
    /// The account name the client sent (not checked until the password arrives).
    account: String,
    /// The account whose password matched, once it did.
    logged_in: Option<String>,
    /// Reason of the refusal, the first one found (`f`, `v`...). Sent when the queue is requested.
    refusal: Option<char>,
}

impl Session {
    /// `key` is the cipher key sent in the greeting; the client encrypts the password with it.
    pub fn new(key: String) -> Self {
        Session { key, phase: ClientPhase::AwaitingVersion, account: String::new(), logged_in: None, refusal: None }
    }

    /// First message of the connection.
    pub fn greeting(&self) -> ServerMessage {
        ServerMessage::LoginKey(self.key.clone())
    }

    /// Handles one line. Lines that do not parse or are not expected in this state get no answer.
    pub fn handle(&mut self, line: &str, config: &Config, tickets: &mut TicketStore, rng: &mut Random) -> Reply {
        let Ok(message) = self.parse(line) else {
            return Reply::default();
        };
        match message {
            ClientMessage::Version(version) => {
                self.phase = ClientPhase::AwaitingAccount;
                if version != config.version {
                    self.refuse('v');
                }
                Reply::default()
            }
            ClientMessage::Account(name) => {
                self.account = name;
                Reply::default()
            }
            ClientMessage::Password(encrypted) => {
                self.phase = ClientPhase::Normal;
                if self.password_matches(&encrypted, config) {
                    self.logged_in = Some(self.account.clone());
                } else {
                    self.refuse('f');
                }
                Reply::default()
            }
            ClientMessage::RequestQueue => self.queue(config),
            ClientMessage::RequestServers => match &self.logged_in {
                Some(_) => Reply {
                    messages: vec![ServerMessage::AccountServers {
                        subscription_ms: 0,
                        // Characters per server are not stored yet (S2): every server shows one.
                        servers: config.servers.iter().map(|s| (s.id, 1)).collect(),
                    }],
                    close: false,
                },
                None => Reply::default(),
            },
            ClientMessage::SelectServer(id) => self.select(id, config, tickets, rng),
            _ => Reply::default(),
        }
    }

    /// Lines without prefix are the version, the account and the password. The client sends them in that order and
    /// then only prefixed messages (or the queue request `Af`), so the account is the first line after the version
    /// and the password is the next one that starts with the cipher prefix.
    fn parse(&self, line: &str) -> Result<ClientMessage, retro_protocol::ProtocolError> {
        match self.phase {
            ClientPhase::AwaitingVersion => ClientMessage::read(line, ClientPhase::AwaitingVersion),
            ClientPhase::AwaitingAccount if self.account.is_empty() => Ok(ClientMessage::Account(line.to_owned())),
            ClientPhase::AwaitingAccount if line.starts_with(cipher::PREFIX) => {
                Ok(ClientMessage::Password(line.to_owned()))
            }
            ClientPhase::AwaitingAccount | ClientPhase::Normal => ClientMessage::read(line, ClientPhase::Normal),
        }
    }

    fn refuse(&mut self, reason: char) {
        self.refusal.get_or_insert(reason);
    }

    fn password_matches(&self, encrypted: &str, config: &Config) -> bool {
        let Some(account) = config.accounts.get(&self.account) else {
            return false;
        };
        cipher::decrypt_password(encrypted, &self.key).is_ok_and(|typed| account.password_is(&typed))
    }

    fn queue(&mut self, config: &Config) -> Reply {
        let reason = match (self.refusal, &self.logged_in) {
            (Some(reason), _) => Some(reason),
            (None, None) => Some('f'),
            (None, Some(_)) => None,
        };
        if let Some(reason) = reason {
            return Reply {
                messages: vec![ServerMessage::AccountRefused { reason, detail: String::new() }],
                close: true,
            };
        }
        let Some(account) = self.logged_in.as_deref().and_then(|name| config.accounts.get(name)) else {
            return Reply {
                messages: vec![ServerMessage::AccountRefused { reason: 'f', detail: String::new() }],
                close: true,
            };
        };
        let statuses = config
            .servers
            .iter()
            .map(|s| ServerStatus { id: s.id, state: 1, completeness: 0, can_enter: true })
            .collect();
        Reply {
            messages: vec![
                ServerMessage::Nickname(account.nickname.clone()),
                ServerMessage::Community(0),
                ServerMessage::ServerStatuses(statuses),
                ServerMessage::AccountAccepted { moderator: false },
            ],
            close: false,
        }
    }

    fn select(
        &mut self,
        id: retro_protocol::ids::ServerId,
        config: &Config,
        tickets: &mut TicketStore,
        rng: &mut Random,
    ) -> Reply {
        let refused = || Reply { messages: vec![ServerMessage::ServerRefused("r".into())], close: false };
        let Some(account) = self.logged_in.clone() else {
            return refused();
        };
        let Some(server) = config.servers.iter().find(|s| s.id == id) else {
            return refused();
        };
        let ticket = tickets.issue(Grant { account, server: id }, rng);
        Reply {
            messages: vec![ServerMessage::GameAddress { host: server.host.clone(), port: server.port, ticket }],
            close: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Accounts, ServerEntry};
    use retro_protocol::ids::ServerId;
    use retro_protocol::CLIENT_VERSION;

    const KEY: &str = "abcdefghijklmnopqrstuvwxyzABCDEF";

    fn config() -> Config {
        Config {
            version: CLIENT_VERSION.into(),
            accounts: Accounts::parse("conta:password:Nick").unwrap(),
            servers: vec![ServerEntry::parse("601@127.0.0.1:5555").unwrap()],
        }
    }

    struct Rig {
        session: Session,
        config: Config,
        tickets: TicketStore,
        rng: Random,
    }

    impl Rig {
        fn new() -> Self {
            Rig {
                session: Session::new(KEY.into()),
                config: config(),
                tickets: TicketStore::default(),
                rng: Random::with_seed(9),
            }
        }

        fn say(&mut self, line: &str) -> Reply {
            self.session.handle(line, &self.config, &mut self.tickets, &mut self.rng)
        }

        fn login_with(&mut self, account: &str, password: &str) {
            let encrypted = cipher::encrypt_password(password, KEY).unwrap();
            self.say(CLIENT_VERSION);
            self.say(account);
            self.say(&encrypted);
        }
    }

    #[test]
    fn an_account_kept_as_a_hash_in_the_store_enters_with_the_right_password_only() {
        let store = store::Store::in_memory().unwrap();
        let hash = store::password::hash("password").unwrap();
        store
            .put_accounts(&[store::Account {
                name: "conta".into(),
                password_hash: hash.clone(),
                nickname: "Nick".into(),
            }])
            .unwrap();
        let from_store = Accounts::from_store(&store).unwrap();
        assert!(!format!("{from_store:?}").contains("\"password\""), "the clear text is nowhere to be found");
        for (typed, enters) in [("password", true), ("passwore", false)] {
            let mut h = Rig::new();
            h.config.accounts = from_store.clone();
            h.login_with("conta", typed);
            let accepted = h.say("Af").messages.contains(&ServerMessage::AccountAccepted { moderator: false });
            assert_eq!(accepted, enters, "{typed}");
        }
    }

    #[test]
    fn greeting_carries_the_key() {
        assert_eq!(Session::new(KEY.into()).greeting(), ServerMessage::LoginKey(KEY.into()));
    }

    #[test]
    fn right_password_is_accepted_with_the_server_list() {
        let mut h = Rig::new();
        h.login_with("conta", "password");
        let reply = h.say("Af");
        assert!(!reply.close);
        assert_eq!(
            reply.messages,
            vec![
                ServerMessage::Nickname("Nick".into()),
                ServerMessage::Community(0),
                ServerMessage::ServerStatuses(vec![ServerStatus {
                    id: ServerId(601),
                    state: 1,
                    completeness: 0,
                    can_enter: true
                }]),
                ServerMessage::AccountAccepted { moderator: false },
            ]
        );
    }

    #[test]
    fn server_list_then_choice_gives_address_and_ticket() {
        let mut h = Rig::new();
        h.login_with("conta", "password");
        h.say("Af");
        assert_eq!(
            h.say("Ax").messages,
            vec![ServerMessage::AccountServers { subscription_ms: 0, servers: vec![(ServerId(601), 1)] }]
        );
        let reply = h.say("AX601");
        let [ServerMessage::GameAddress { host, port, ticket }] = &reply.messages[..] else {
            panic!("expected the game address, got {:?}", reply.messages);
        };
        assert_eq!((host.as_str(), *port), ("127.0.0.1", 5555));
        assert_eq!(h.tickets.take(&ticket.0), Some(Grant { account: "conta".into(), server: ServerId(601) }));
    }

    #[test]
    fn wrong_password_is_refused_on_queue_and_closes() {
        let mut h = Rig::new();
        h.login_with("conta", "wrong");
        assert_eq!(
            h.say("Af"),
            Reply { messages: vec![ServerMessage::AccountRefused { reason: 'f', detail: String::new() }], close: true }
        );
    }

    #[test]
    fn unknown_account_is_refused_like_a_wrong_password() {
        let mut h = Rig::new();
        h.login_with("other", "password");
        assert_eq!(h.say("Af").messages, vec![ServerMessage::AccountRefused { reason: 'f', detail: String::new() }]);
    }

    #[test]
    fn other_version_is_refused_with_v() {
        let mut h = Rig::new();
        h.say("1.0.0");
        let enc = cipher::encrypt_password("password", KEY).unwrap();
        h.say("conta");
        h.say(&enc);
        assert_eq!(
            h.say("Af"),
            Reply { messages: vec![ServerMessage::AccountRefused { reason: 'v', detail: String::new() }], close: true }
        );
    }

    #[test]
    fn queue_before_password_is_refused() {
        let mut h = Rig::new();
        h.say(CLIENT_VERSION);
        h.say("conta");
        assert_eq!(h.say("Af").messages, vec![ServerMessage::AccountRefused { reason: 'f', detail: String::new() }]);
    }

    #[test]
    fn choice_without_login_and_unknown_server_are_refused_with_r() {
        let mut h = Rig::new();
        h.say(CLIENT_VERSION);
        h.say("conta");
        assert_eq!(h.say("AX601").messages, vec![ServerMessage::ServerRefused("r".into())]);
        h.say(&cipher::encrypt_password("password", KEY).unwrap());
        h.say("Af");
        let reply = h.say("AX999");
        assert_eq!(reply.messages, vec![ServerMessage::ServerRefused("r".into())]);
        assert!(!reply.close);
        assert_eq!(h.tickets.pending(), 0);
    }

    #[test]
    fn unexpected_lines_get_no_answer() {
        let mut h = Rig::new();
        h.login_with("conta", "password");
        h.say("Af");
        assert_eq!(h.say("ZZ"), Reply::default());
        assert_eq!(h.say("GI"), Reply::default());
    }
}
