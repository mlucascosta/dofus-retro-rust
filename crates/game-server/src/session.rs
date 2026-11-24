//! State machine of one game connection. It takes one line and answers with typed messages; no sockets, so it is tested
//! with synthetic lines.
//!
//! Order the client follows: ticket (`AT`), regional version (`AV`), character list (`AL`), choice (`AS<id>`). The
//! answer to the choice is the end of this step (S2): the game map (`GDM`) comes later.

use crate::characters::{Character, Characters};
use retro_protocol::ids::{ServerId, SpriteId};
use retro_protocol::server::{CharacterSummary, CreationRefusal, SelectedCharacter};
use retro_protocol::{ClientMessage, ClientPhase, ServerMessage};
use server_common::TicketStore;

/// What to send after one line, and whether to close the connection after sending it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub messages: Vec<ServerMessage>,
    pub close: bool,
}

pub struct Session {
    server: ServerId,
    /// Account whose ticket was accepted. Nothing is answered before that.
    account: Option<String>,
}

impl Session {
    pub fn new(server: ServerId) -> Self {
        Session { server, account: None }
    }

    /// First message of the connection.
    pub fn greeting(&self) -> ServerMessage {
        ServerMessage::GameHello
    }

    /// Handles one line. Lines that do not parse or are not expected in this state get no answer.
    pub fn handle(&mut self, line: &str, characters: &Characters, tickets: &mut TicketStore) -> Reply {
        let Ok(message) = ClientMessage::read(line, ClientPhase::Normal) else {
            return Reply::default();
        };
        if let ClientMessage::SendTicket(ticket) = &message {
            return self.ticket(&ticket.0, tickets);
        }
        let Some(account) = self.account.clone() else {
            return Reply::default();
        };
        match message {
            ClientMessage::RequestRegionalVersion => {
                Reply { messages: vec![ServerMessage::RegionalVersion("0".into())], close: false }
            }
            ClientMessage::RequestCharacters => Reply {
                messages: vec![ServerMessage::CharacterList {
                    subscription_ms: 0,
                    characters: characters.of_account(&account).map(|c| summary(c, self.server)).collect(),
                }],
                close: false,
            },
            ClientMessage::SelectCharacter(id) => {
                let mine = characters.get(id).filter(|c| c.account == account);
                let messages = match mine {
                    Some(c) => vec![ServerMessage::SelectedCharacter(selected(c))],
                    None => vec![ServerMessage::SelectionRefused],
                };
                Reply { messages, close: false }
            }
            // Creating characters is not part of S2 yet: refused as a general failure.
            ClientMessage::CreateCharacter { .. } => {
                Reply { messages: vec![ServerMessage::CreationRefused(CreationRefusal::Failed)], close: false }
            }
            _ => Reply::default(),
        }
    }

    /// The ticket works once: it is taken out of the store whatever the answer. It must be for this server.
    fn ticket(&mut self, text: &str, tickets: &mut TicketStore) -> Reply {
        let refused = Reply { messages: vec![ServerMessage::TicketRefused], close: true };
        if self.account.is_some() {
            return refused;
        }
        match tickets.take(text) {
            Some(grant) if grant.server == self.server => {
                self.account = Some(grant.account);
                Reply { messages: vec![ServerMessage::TicketAccepted("0".into())], close: false }
            }
            _ => refused,
        }
    }
}

fn summary(c: &Character, server: ServerId) -> CharacterSummary {
    CharacterSummary {
        id: c.id,
        name: c.name.clone(),
        level: c.level,
        sprite: sprite(c),
        colors: c.colors,
        equipment: String::new(),
        merchant: false,
        server,
        rest: vec!["0".into()],
    }
}

fn selected(c: &Character) -> SelectedCharacter {
    SelectedCharacter {
        id: c.id,
        name: c.name.clone(),
        level: c.level,
        breed: i32::from(c.breed.0),
        gender: c.gender,
        sprite: sprite(c),
        colors: c.colors,
        inventory: String::new(),
    }
}

/// Placeholder look: the breed number. The real look per breed and gender comes with S5.
fn sprite(c: &Character) -> SpriteId {
    SpriteId(u32::from(c.breed.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_protocol::ids::{BreedId, CharacterId, Color, Gender};
    use server_common::random::Random;
    use server_common::tickets::Grant;

    const SERVER: ServerId = ServerId(601);

    fn characters() -> Characters {
        Characters::parse("conta:Arco:2:0:5:-1:-1:-1\nconta:Brisa:4:1:1:255:-1:-1\noutra:Estranho:1:0:1:-1:-1:-1\n")
            .unwrap()
    }

    /// A ticket for `account` on `server`, in a store the test owns.
    fn ticket_for(store: &mut TicketStore, account: &str, server: ServerId) -> String {
        let grant = Grant { account: account.into(), server };
        store.issue(grant, &mut Random::with_seed(5)).0
    }

    #[test]
    fn greeting_is_game_hello() {
        assert_eq!(Session::new(SERVER).greeting(), ServerMessage::GameHello);
    }

    #[test]
    fn nothing_is_answered_before_the_ticket() {
        let mut s = Session::new(SERVER);
        let mut store = TicketStore::default();
        assert_eq!(s.handle("AL", &characters(), &mut store), Reply::default());
        assert_eq!(s.handle("AS1", &characters(), &mut store), Reply::default());
    }

    #[test]
    fn ticket_then_list_shows_only_the_accounts_characters() {
        let mut store = TicketStore::default();
        let ticket = ticket_for(&mut store, "conta", SERVER);
        let mut s = Session::new(SERVER);
        let c = characters();
        assert_eq!(
            s.handle(&format!("AT{ticket}"), &c, &mut store),
            Reply { messages: vec![ServerMessage::TicketAccepted("0".into())], close: false }
        );
        assert_eq!(s.handle("AV", &c, &mut store).messages, vec![ServerMessage::RegionalVersion("0".into())]);
        let list = s.handle("AL", &c, &mut store).messages;
        let [ServerMessage::CharacterList { characters: names, .. }] = &list[..] else {
            panic!("expected the list, got {list:?}");
        };
        let names: Vec<&str> = names.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Arco", "Brisa"]);
    }

    #[test]
    fn choice_of_own_character_is_accepted_and_of_another_is_refused() {
        let mut store = TicketStore::default();
        let ticket = ticket_for(&mut store, "conta", SERVER);
        let mut s = Session::new(SERVER);
        let c = characters();
        s.handle(&format!("AT{ticket}"), &c, &mut store);
        let ok = s.handle("AS2", &c, &mut store).messages;
        let [ServerMessage::SelectedCharacter(sel)] = &ok[..] else { panic!("expected ASK, got {ok:?}") };
        assert_eq!((sel.id, sel.name.as_str(), sel.breed, sel.level), (CharacterId(2), "Brisa", 4, 1));
        assert_eq!(s.handle("AS3", &c, &mut store).messages, vec![ServerMessage::SelectionRefused]);
        assert_eq!(s.handle("AS99", &c, &mut store).messages, vec![ServerMessage::SelectionRefused]);
    }

    #[test]
    fn unknown_ticket_is_refused_and_closes() {
        let mut store = TicketStore::default();
        let mut s = Session::new(SERVER);
        let reply = s.handle(&format!("AT{}", "x".repeat(32)), &characters(), &mut store);
        assert_eq!(reply, Reply { messages: vec![ServerMessage::TicketRefused], close: true });
        assert_eq!(s.handle("AL", &characters(), &mut store), Reply::default());
    }

    #[test]
    fn used_ticket_is_refused() {
        let mut store = TicketStore::default();
        let ticket = ticket_for(&mut store, "conta", SERVER);
        let c = characters();
        let mut first = Session::new(SERVER);
        assert!(!first.handle(&format!("AT{ticket}"), &c, &mut store).close);
        let mut second = Session::new(SERVER);
        assert!(second.handle(&format!("AT{ticket}"), &c, &mut store).close);
        assert_eq!(store.pending(), 0);
    }

    #[test]
    fn ticket_of_another_server_is_refused_and_spent() {
        let mut store = TicketStore::default();
        let ticket = ticket_for(&mut store, "conta", ServerId(602));
        let mut s = Session::new(SERVER);
        assert!(s.handle(&format!("AT{ticket}"), &characters(), &mut store).close);
        assert_eq!(store.pending(), 0);
    }

    #[test]
    fn second_ticket_on_the_same_connection_is_refused() {
        let mut store = TicketStore::default();
        let first = ticket_for(&mut store, "conta", SERVER);
        let second = ticket_for(&mut store, "outra", SERVER);
        let mut s = Session::new(SERVER);
        let c = characters();
        s.handle(&format!("AT{first}"), &c, &mut store);
        assert!(s.handle(&format!("AT{second}"), &c, &mut store).close);
    }

    #[test]
    fn creation_is_refused_for_now() {
        let mut store = TicketStore::default();
        let ticket = ticket_for(&mut store, "conta", SERVER);
        let mut s = Session::new(SERVER);
        let c = characters();
        s.handle(&format!("AT{ticket}"), &c, &mut store);
        let create = ClientMessage::CreateCharacter {
            name: "Nome".into(),
            breed: BreedId(1),
            gender: Gender::Male,
            colors: [Color::NONE; 3],
        }
        .write();
        let reply = s.handle(&create, &c, &mut store);
        assert_eq!(reply.messages, vec![ServerMessage::CreationRefused(CreationRefusal::Failed)]);
    }
}
