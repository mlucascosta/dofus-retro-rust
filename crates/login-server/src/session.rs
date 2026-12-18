//! State machine of one login connection. It takes one line from the client and answers with typed messages; it has
//! no sockets, so it is tested with synthetic lines.
//!
//! Order the client follows: version, account, encrypted password, queue (`Af`), server list (`Ax`), server choice
//! (`AX<id>`). Refusals are sent when the queue is requested, as the client waits for them there.

use crate::config::Config;
use crate::random::Random;
use crate::texts;
use crate::tickets::{Grant, TicketStore};
use retro_protocol::cipher;
use retro_protocol::server::ServerStatus;
use retro_protocol::{ClientMessage, ClientPhase, ServerMessage};

/// Whether `text` is a name the login accepts: letters, digits and `.`, `@`, `-`, not empty.
fn valid_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '@' | '-'))
}

/// The servers the login lists for an account, with the characters it has in each: the count the game server of the
/// same process gave (`TicketStore::set_characters`), and one while it gave none.
fn server_counts(config: &Config, account: &str, tickets: &TicketStore) -> Vec<(retro_protocol::ids::ServerId, u32)> {
    config.servers.iter().map(|s| (s.id, tickets.characters_of(account, s.id).unwrap_or(1))).collect()
}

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
    /// The client sent `#S`: its next line is the token to change character, not the account.
    switching: bool,
    /// The login asked for a nickname (`AlEr`): the next line is the nickname.
    asking_nickname: bool,
    /// The second of the clock the bans are judged by; None reads the system clock.
    now: Option<u64>,
    /// The address the client connected from; an authorized one enters without the password.
    peer: Option<String>,
    /// The connection entered with the token of a character that changes character: its game connection is still open.
    by_token: bool,
}

impl Session {
    /// `key` is the cipher key sent in the greeting; the client encrypts the password with it.
    pub fn new(key: String) -> Self {
        Session {
            key,
            phase: ClientPhase::AwaitingVersion,
            account: String::new(),
            logged_in: None,
            refusal: None,
            switching: false,
            asking_nickname: false,
            now: None,
            peer: None,
            by_token: false,
        }
    }

    /// The same session for a client that connected from `address`.
    pub fn from_address(mut self, address: &str) -> Self {
        self.peer = Some(address.to_owned());
        self
    }

    /// A session whose bans are judged at second `now` (tests).
    pub fn at(key: String, now: u64) -> Self {
        Session { now: Some(now), ..Session::new(key) }
    }

    fn now(&self) -> u64 {
        self.now.unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
        })
    }

    /// First message of the connection.
    pub fn greeting(&self) -> ServerMessage {
        ServerMessage::LoginKey(self.key.clone())
    }

    /// Handles one line. Lines that do not parse or are not expected in this state get no answer.
    pub fn handle(&mut self, line: &str, config: &Config, tickets: &mut TicketStore, rng: &mut Random) -> Reply {
        if self.phase == ClientPhase::AwaitingAccount && self.account.is_empty() && line == "#S" {
            self.switching = true;
            return Reply::default();
        }
        if self.switching && self.logged_in.is_none() {
            return self.switch(line, config, tickets);
        }
        if self.asking_nickname {
            return self.choose_nickname(line, config);
        }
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
                let skipped = self.peer.as_deref().is_some_and(|a| config.accounts.is_authorized(a))
                    && config.accounts.get(&self.account).is_some();
                if skipped || self.password_matches(&encrypted, config) {
                    self.logged_in = Some(self.account.clone());
                } else {
                    self.refuse('f');
                }
                Reply::default()
            }
            ClientMessage::RequestQueue => self.queue(config, tickets),
            ClientMessage::RequestServers => match &self.logged_in {
                Some(_) => Reply {
                    messages: vec![ServerMessage::AccountServers {
                        subscription_ms: 0,
                        servers: server_counts(config, self.logged_in.as_deref().unwrap_or_default(), tickets),
                    }],
                    close: false,
                },
                None => Reply::default(),
            },
            ClientMessage::FriendServers(name) => self.friend_servers(&name, config, tickets),
            ClientMessage::AdminCommand(text) => self.administer(&text, config),
            // `Ai` and `Ap` are read and left without an answer
            ClientMessage::Identity(_) => Reply::default(),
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

    fn queue(&mut self, config: &Config, tickets: &mut TicketStore) -> Reply {
        let reason = match (self.refusal, &self.logged_in) {
            (Some(reason), _) => Some(reason),
            (None, None) => Some('f'),
            (None, Some(_)) => None,
        };
        let refused = |reason: char, detail: String| Reply {
            messages: vec![ServerMessage::AccountRefused { reason, detail }],
            close: true,
        };
        if let Some(reason) = reason {
            return refused(reason, String::new());
        }
        let Some(account) = self.logged_in.as_deref().and_then(|name| config.accounts.get(name)) else {
            return refused('f', String::new());
        };
        // a ban that still holds refuses the account: forever (`b`) or with the time left (`k`)
        if let Some(ban) = account.ban.filter(|ban| ban.holds(self.now())) {
            return match ban.until {
                None => refused('b', String::new()),
                Some(end) => {
                    let left = end.saturating_sub(self.now());
                    refused('k', format!("{}|{}|{}", left / 86_400, left / 3_600 % 24, left / 60 % 60 + 1))
                }
            };
        }
        // an account with a character in a game server is refused (`d`) and the game is asked to close that connection
        if tickets.connected_on(&account.name).is_some() {
            tickets.ask_kick(&account.name);
            return refused('d', String::new());
        }
        if config.accounts.nickname_of(&account.name).is_empty() {
            self.asking_nickname = true;
            return Reply {
                messages: vec![ServerMessage::AccountRefused { reason: 'r', detail: String::new() }],
                close: false,
            };
        }
        self.information(config)
    }

    /// What the client gets once the account is accepted: the queue, the nickname, the community, the servers, the
    /// right to play as a moderator and the secret question.
    fn information(&self, config: &Config) -> Reply {
        let Some(account) = self.logged_in.as_deref().and_then(|name| config.accounts.get(name)) else {
            return Reply {
                messages: vec![ServerMessage::AccountRefused { reason: 'f', detail: String::new() }],
                close: true,
            };
        };
        let statuses = config
            .servers
            .iter()
            .map(|s| {
                let state = config.accounts.server_state(s.id);
                ServerStatus { id: s.id, state, completeness: 0, can_enter: state == 1 }
            })
            .collect();
        Reply {
            messages: vec![
                ServerMessage::Queue(["0", "0", "0", "1", "-1"].map(str::to_owned).to_vec()),
                ServerMessage::Nickname(config.accounts.nickname_of(&account.name)),
                ServerMessage::Community(0),
                ServerMessage::ServerStatuses(statuses),
                ServerMessage::AccountAccepted { moderator: account.moderator },
                ServerMessage::SecretQuestion(config.accounts.question_of(&account.name)),
            ],
            close: false,
        }
    }

    /// The line after `AlEr`: the nickname. The account name, a name with a symbol outside letters, digits and `.@-`,
    /// or one that is taken is refused (`AlEs`); a good one is kept and the account goes on as if it had one.
    fn choose_nickname(&mut self, line: &str, config: &Config) -> Reply {
        let refuse = |reason: char| Reply {
            messages: vec![ServerMessage::AccountRefused { reason, detail: String::new() }],
            close: false,
        };
        if line.eq_ignore_ascii_case(&self.account) {
            return refuse('r');
        }
        if !valid_name(line) || config.accounts.nickname_taken(line) {
            return refuse('s');
        }
        config.accounts.set_nickname(&self.account, line);
        self.asking_nickname = false;
        self.information(config)
    }

    /// `AF<account>`: the servers where that account has characters; an empty list for a name that is not valid or not known.
    fn friend_servers(&self, name: &str, config: &Config, tickets: &TicketStore) -> Reply {
        let known = valid_name(name) && config.accounts.get(&name.to_lowercase()).is_some();
        let list = if known { server_counts(config, &name.to_lowercase(), tickets) } else { Vec::new() };
        Reply { messages: vec![ServerMessage::FriendServers(list)], close: false }
    }

    /// The token line after `#S`: a token the game gave to a character that wants to change character takes the
    /// connection straight to the logged state, without the password.
    fn switch(&mut self, token: &str, config: &Config, tickets: &mut TicketStore) -> Reply {
        let grant = tickets.take(token).filter(|g| config.accounts.get(&g.account).is_some());
        let Some(grant) = grant else {
            return Reply {
                messages: vec![ServerMessage::AccountRefused { reason: 'f', detail: String::new() }],
                close: true,
            };
        };
        self.account = grant.account.clone();
        self.logged_in = Some(grant.account);
        self.phase = ClientPhase::Normal;
        self.switching = false;
        self.by_token = true;
        Reply::default()
    }

    /// `BA<command>`: the commands of a moderator on the addresses that skip the password; others are left unanswered.
    fn administer(&self, text: &str, config: &Config) -> Reply {
        let moderator =
            self.logged_in.as_deref().and_then(|name| config.accounts.get(name)).is_some_and(|a| a.moderator);
        if !moderator {
            return Reply::default();
        }
        let words: Vec<&str> = text.split(' ').collect();
        let command = words[0].to_uppercase();
        let say = |kind: u8, text: String| ServerMessage::AdminOutput { kind, rest: text };
        let accounts = &config.accounts;
        let messages = match (command.as_str(), words.get(1)) {
            ("AUTHORIZED", Some(address)) => {
                accounts.authorize(address);
                vec![say(2, texts::fill(texts::AUTHORIZED, address))]
            }
            ("UNAUTHORIZED", Some(address)) => {
                if accounts.unauthorize(address) {
                    vec![say(2, texts::fill(texts::UNAUTHORIZED, address))]
                } else {
                    vec![say(1, texts::fill(texts::NOT_AUTHORIZED, address))]
                }
            }
            ("AUTHORIZED" | "UNAUTHORIZED", None) => vec![say(1, texts::fill(texts::SYNTAX_ADDRESS, &command))],
            ("LISTAUTHORIZED", _) => {
                let list = accounts.authorized();
                if list.is_empty() {
                    vec![say(1, texts::LIST_EMPTY.to_owned())]
                } else {
                    let mut lines = vec![say(0, texts::LIST_HEADER.to_owned())];
                    lines.extend(list.iter().map(|a| say(0, format!("- {a}"))));
                    lines
                }
            }
            ("EMPTYAUTHORIZED", _) => {
                vec![say(2, texts::fill(texts::CLEARED, &accounts.clear_authorized().to_string()))]
            }
            ("SERVERSTATE", _) => self.set_server_state(&words, config),
            _ => Vec::new(),
        };
        Reply { messages, close: false }
    }

    /// `SERVERSTATE <server> <state>`: sets the state the list shows and the choice checks; a server that is not
    /// offered gets the list of the ones that are.
    fn set_server_state(&self, words: &[&str], config: &Config) -> Vec<ServerMessage> {
        let say = |kind: u8, text: String| ServerMessage::AdminOutput { kind, rest: text };
        let (Some(server), Some(state)) =
            (words.get(1).and_then(|w| w.parse::<u16>().ok()), words.get(2).and_then(|w| w.parse::<u8>().ok()))
        else {
            return vec![say(1, texts::SERVER_STATE_SYNTAX.to_owned())];
        };
        let id = retro_protocol::ids::ServerId(server);
        if !config.servers.iter().any(|s| s.id == id) {
            let mut lines = vec![say(0, texts::SERVER_UNKNOWN.to_owned())];
            lines.extend(config.servers.iter().map(|s| say(0, texts::fill(texts::SERVER_LINE, &s.id.0.to_string()))));
            return lines;
        }
        config.accounts.set_server_state(id, state);
        vec![say(2, texts::fill2(texts::SERVER_STATE_SET, &server.to_string(), &state.to_string()))]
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
        if config.accounts.server_state(id) != 1 {
            return Reply { messages: vec![ServerMessage::ServerRefused("d".into())], close: false };
        }
        if !self.by_token && tickets.connected_on(&account).is_some() {
            tickets.ask_kick(&account);
            return Reply {
                messages: vec![ServerMessage::AccountRefused { reason: 'd', detail: String::new() }],
                close: true,
            };
        }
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
    use crate::config::{Account, Accounts, Secret, ServerEntry};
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
                question: String::new(),
                answer: String::new(),
                points: 0,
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
                ServerMessage::Queue(["0", "0", "0", "1", "-1"].map(str::to_owned).to_vec()),
                ServerMessage::Nickname("Nick".into()),
                ServerMessage::Community(0),
                ServerMessage::ServerStatuses(vec![ServerStatus {
                    id: ServerId(601),
                    state: 1,
                    completeness: 0,
                    can_enter: true
                }]),
                ServerMessage::AccountAccepted { moderator: false },
                ServerMessage::SecretQuestion(String::new()),
            ]
        );
    }

    fn with_account(h: &mut Rig, edit: impl FnOnce(&mut Account)) {
        let mut account = h.config.accounts.get("conta").unwrap().clone();
        edit(&mut account);
        h.config.accounts = h.config.accounts.clone().with(account);
    }

    fn refusal(reason: char, detail: &str, close: bool) -> Reply {
        Reply { messages: vec![ServerMessage::AccountRefused { reason, detail: detail.into() }], close }
    }

    #[test]
    fn an_account_without_a_nickname_is_asked_for_one_and_the_good_one_is_kept() {
        let mut h = Rig::new();
        with_account(&mut h, |a| a.nickname = String::new());
        h.login_with("conta", "password");
        assert_eq!(h.say("Af"), refusal('r', "", false));
        let accepted = h.say("Novo-Apelido.1");
        assert!(accepted.messages.contains(&ServerMessage::Nickname("Novo-Apelido.1".into())), "{accepted:?}");
        assert!(accepted.messages.contains(&ServerMessage::AccountAccepted { moderator: false }));
        assert_eq!(h.config.accounts.nickname_of("conta"), "Novo-Apelido.1");
    }

    #[test]
    fn the_nickname_and_the_question_survive_a_restart_of_the_login() {
        let store = std::sync::Arc::new(store::Store::in_memory().unwrap());
        let hash = store::password::hash("password").unwrap();
        let blank = store::Account {
            name: "conta".into(),
            password_hash: hash,
            nickname: String::new(),
            question: String::new(),
            answer: String::new(),
            points: 0,
        };
        store.put_accounts(&[blank]).unwrap();
        let mut h = Rig::new();
        h.config.accounts = Accounts::from_store(&store).unwrap().attach(store.clone());
        h.login_with("conta", "password");
        assert_eq!(h.say("Af"), refusal('r', "", false));
        h.say("Novo-Apelido.1");
        h.config.accounts.set_question("conta", "pergunta");
        // a new login process reads the file again
        let mut again = Rig::new();
        again.config.accounts = Accounts::from_store(&store).unwrap().attach(store);
        again.login_with("conta", "password");
        let reply = again.say("Af");
        assert!(reply.messages.contains(&ServerMessage::Nickname("Novo-Apelido.1".into())), "{reply:?}");
        assert!(reply.messages.contains(&ServerMessage::SecretQuestion("pergunta".into())), "{reply:?}");
    }

    #[test]
    fn a_nickname_equal_to_the_account_is_asked_again_and_a_bad_or_taken_one_is_refused() {
        let mut h2 = Rig::new();
        with_account(&mut h2, |a| a.nickname = String::new());
        h2.config.accounts =
            h2.config.accounts.clone().with(Account::new("outra", Secret::Clear("x".into()), "Ocupado"));
        h2.login_with("conta", "password");
        h2.say("Af");
        assert_eq!(h2.say("CONTA"), refusal('r', "", false), "the account name");
        assert_eq!(h2.say("com espaco"), refusal('s', "", false), "a symbol outside the set");
        assert_eq!(h2.say("ocupado"), refusal('s', "", false), "taken, whatever the case");
        assert_eq!(h2.say(""), refusal('s', "", false), "empty");
        assert!(h2.say("Livre").messages.contains(&ServerMessage::Nickname("Livre".into())));
    }

    #[test]
    fn the_friend_servers_list_the_servers_of_a_known_account_only() {
        let mut h = Rig::new();
        h.login_with("conta", "password");
        h.say("Af");
        assert_eq!(h.say("AFconta").messages, vec![ServerMessage::FriendServers(vec![(ServerId(601), 1)])]);
        assert_eq!(h.say("AFnao-existe").messages, vec![ServerMessage::FriendServers(vec![])]);
        assert_eq!(h.say("AFcom espaco").messages, vec![ServerMessage::FriendServers(vec![])]);
    }

    #[test]
    fn a_ban_for_ever_refuses_with_b_and_a_timed_one_says_the_time_left() {
        let mut h = Rig::new();
        with_account(&mut h, |a| a.ban = Some(crate::config::Ban { until: None }));
        h.login_with("conta", "password");
        assert_eq!(h.say("Af"), refusal('b', "", true));
        let mut h = Rig::new();
        h.session = Session::at(KEY.into(), 1_000);
        // 1 day, 2 hours and 30 minutes left: the minutes count one more, as the reference does
        let end = 1_000 + 86_400 + 2 * 3_600 + 30 * 60;
        with_account(&mut h, |a| a.ban = Some(crate::config::Ban { until: Some(end) }));
        h.login_with("conta", "password");
        assert_eq!(h.say("Af"), refusal('k', "1|2|31", true));
    }

    #[test]
    fn a_ban_that_ended_lets_the_account_in() {
        let mut h = Rig::new();
        h.session = Session::at(KEY.into(), 5_000);
        with_account(&mut h, |a| a.ban = Some(crate::config::Ban { until: Some(4_000) }));
        h.login_with("conta", "password");
        assert!(h.say("Af").messages.contains(&ServerMessage::AccountAccepted { moderator: false }));
    }

    #[test]
    fn the_secret_question_and_the_moderator_flag_go_with_the_answer() {
        let mut h = Rig::new();
        with_account(&mut h, |a| {
            a.question = "pergunta".into();
            a.moderator = true;
        });
        h.login_with("conta", "password");
        let messages = h.say("Af").messages;
        assert!(messages.contains(&ServerMessage::AccountAccepted { moderator: true }));
        assert_eq!(messages.last(), Some(&ServerMessage::SecretQuestion("pergunta".into())));
    }

    #[test]
    fn a_token_from_the_game_logs_in_without_the_password() {
        let mut h = Rig::new();
        let token = h.tickets.issue(Grant { account: "conta".into(), server: ServerId(601) }, &mut h.rng);
        h.say(CLIENT_VERSION);
        assert_eq!(h.say("#S"), Reply::default());
        assert_eq!(h.say(&token.0), Reply::default());
        assert!(h.say("Af").messages.contains(&ServerMessage::AccountAccepted { moderator: false }));
        // the token worked once
        let mut other = Rig::new();
        other.tickets = std::mem::take(&mut h.tickets);
        other.say(CLIENT_VERSION);
        other.say("#S");
        assert_eq!(other.say(&token.0), refusal('f', "", true));
    }

    #[test]
    fn the_administration_command_works_for_a_moderator_only() {
        let mut h = Rig::new();
        h.login_with("conta", "password");
        h.say("Af");
        assert_eq!(h.say("BAAUTHORIZED 10.0.0.1"), Reply::default(), "not a moderator");
        assert!(h.config.accounts.authorized().is_empty());
        let mut h = Rig::new();
        with_account(&mut h, |a| a.moderator = true);
        h.login_with("conta", "password");
        h.say("Af");
        assert_eq!(h.say("BAAUTHORIZED 10.0.0.1").messages.len(), 1);
        assert_eq!(h.config.accounts.authorized(), vec!["10.0.0.1".to_owned()]);
        assert_eq!(h.say("BALISTAUTHORIZED").messages.len(), 2);
        assert_eq!(h.say("BAUNAUTHORIZED 10.0.0.1").messages.len(), 1);
        assert!(h.config.accounts.authorized().is_empty());
        h.say("BAAUTHORIZED a");
        h.say("BAAUTHORIZED b");
        assert_eq!(
            h.say("BAEMPTYAUTHORIZED").messages,
            vec![ServerMessage::AdminOutput { kind: 2, rest: "2 endereço(s) removido(s) da lista.".into() }]
        );
    }

    #[test]
    fn an_account_with_a_character_in_a_game_server_is_refused_with_d_and_the_game_is_asked_to_close_it() {
        let mut h = Rig::new();
        h.tickets.enter("conta", ServerId(601));
        h.login_with("conta", "password");
        assert_eq!(h.say("Af"), refusal('d', "", true));
        assert!(h.tickets.take_kick("conta"), "the game server hears the request");
        // the same account in the choice of a server, after the list
        let mut h = Rig::new();
        h.login_with("conta", "password");
        assert!(h.say("Af").messages.contains(&ServerMessage::AccountAccepted { moderator: false }));
        h.tickets.enter("conta", ServerId(601));
        assert_eq!(h.say("AX601"), refusal('d', "", true));
        assert!(h.tickets.take_kick("conta"));
        // once it left, the account goes in
        h.tickets.leave("conta");
        let mut h2 = Rig::new();
        h2.tickets = std::mem::take(&mut h.tickets);
        h2.login_with("conta", "password");
        assert!(h2.say("Af").messages.contains(&ServerMessage::AccountAccepted { moderator: false }));
    }

    #[test]
    fn the_list_shows_the_characters_the_game_server_counted() {
        let mut h = Rig::new();
        h.tickets.set_characters("conta", ServerId(601), 3);
        h.login_with("conta", "password");
        h.say("Af");
        assert_eq!(
            h.say("Ax").messages,
            vec![ServerMessage::AccountServers { subscription_ms: 0, servers: vec![(ServerId(601), 3)] }]
        );
        assert_eq!(
            h.say("AFconta").messages,
            vec![ServerMessage::FriendServers(vec![(ServerId(601), 3)])],
            "the friend search counts the same way"
        );
    }

    #[test]
    fn serverstate_changes_the_list_and_a_server_that_is_not_on_refuses_the_choice_with_d() {
        let mut h = Rig::new();
        with_account(&mut h, |a| a.moderator = true);
        h.login_with("conta", "password");
        h.say("Af");
        assert_eq!(
            h.say("BASERVERSTATE 601 0").messages,
            vec![ServerMessage::AdminOutput { kind: 2, rest: "O servidor 601 passou ao estado 0.".into() }]
        );
        let listed = h.session.information(&h.config).messages;
        let Some(ServerMessage::ServerStatuses(list)) =
            listed.iter().find(|m| matches!(m, ServerMessage::ServerStatuses(_)))
        else {
            panic!("{listed:?}")
        };
        assert_eq!((list[0].state, list[0].can_enter), (0, false));
        assert_eq!(h.say("AX601").messages, vec![ServerMessage::ServerRefused("d".into())]);
        let unknown = h.say("BASERVERSTATE 999 1").messages;
        assert_eq!(unknown.len(), 2, "the refusal and the list of the servers");
        assert!(matches!(h.say("BASERVERSTATE x").messages[..], [ServerMessage::AdminOutput { kind: 1, .. }]));
        h.say("BASERVERSTATE 601 1");
        assert!(matches!(h.say("AX601").messages[..], [ServerMessage::GameAddress { .. }]));
    }

    #[test]
    fn an_authorized_address_enters_without_the_right_password_and_others_do_not() {
        let mut h = Rig::new();
        h.config.accounts.authorize("10.0.0.1");
        h.session = Session::new(KEY.into()).from_address("10.0.0.1");
        h.login_with("conta", "wrong");
        assert!(h.say("Af").messages.contains(&ServerMessage::AccountAccepted { moderator: false }));
        let mut other = Rig::new();
        other.config.accounts.authorize("10.0.0.1");
        other.session = Session::new(KEY.into()).from_address("10.0.0.2");
        other.login_with("conta", "wrong");
        assert_eq!(other.say("Af"), refusal('f', "", true));
        let mut unknown = Rig::new();
        unknown.config.accounts.authorize("10.0.0.1");
        unknown.session = Session::new(KEY.into()).from_address("10.0.0.1");
        unknown.login_with("nao", "wrong");
        assert_eq!(unknown.say("Af"), refusal('f', "", true), "an address does not open an account that is not there");
    }

    #[test]
    fn identity_and_ap_are_read_without_an_answer() {
        let mut h = Rig::new();
        h.login_with("conta", "password");
        h.say("Af");
        assert_eq!(h.say("Aiabc"), Reply::default());
        assert_eq!(h.say("Ap"), Reply::default());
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
