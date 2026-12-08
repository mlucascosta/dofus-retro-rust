//! The friends of the account (spec 23): the list (`FL`) and adding a character by name (`FA%`).

use super::*;
use retro_protocol::inventory::FriendEntry;

fn entry(account: &str) -> FriendEntry {
    FriendEntry { nickname: account.to_owned(), details: String::new() }
}

impl Session {
    /// `FL`: the friends of the account. Nothing before the ticket.
    pub(super) fn friend_list(&mut self, world: &mut World) -> Reply {
        let Some(account) = self.account.as_deref() else {
            return Reply::default();
        };
        let entries = world.presence.friends.of(account).iter().map(|f| entry(f)).collect();
        Reply { messages: vec![ServerMessage::FriendList { enemy: false, entries }], close: false }
    }

    /// `FA%<name>`: the account of the character of that name becomes a friend. A name of no character, or of a character
    /// of the same account, is refused with `f`; one already in the list with `a` (spec 23, spec 31 section 20).
    pub(super) fn friend_add(&mut self, name: &str, world: &mut World) -> Reply {
        let Some(account) = self.account.clone() else {
            return Reply::default();
        };
        let added = world
            .characters
            .named(name)
            .map(|c| c.account.clone())
            .ok_or(crate::friends::Refusal::NotFound)
            .and_then(|friend| world.presence.friends.add(&account, &friend).map(|()| friend));
        let message = match added {
            Ok(friend) => {
                crate::persist::save_friends(world);
                ServerMessage::FriendAdded { enemy: false, entry: entry(&friend) }
            }
            Err(refusal) => ServerMessage::FriendAddRefused { enemy: false, reason: refusal.letter().to_owned() },
        };
        Reply { messages: vec![message], close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;

    #[test]
    fn a_friend_is_added_by_character_name_listed_and_refused_when_the_account_is_the_same() {
        let mut realm =
            Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:2:0:5:-1:-1:-1\noutra:Cris:2:0:5:-1:-1:-1\n");
        let mut s = log_in(&mut realm, 1);
        let refused = |letter: &str| vec![ServerMessage::FriendAddRefused { enemy: false, reason: letter.into() }];
        assert_eq!(
            realm.handle(&mut s, "FL").messages,
            vec![ServerMessage::FriendList { enemy: false, entries: vec![] }]
        );
        assert_eq!(realm.handle(&mut s, "FA%Breeze").messages, refused("f"), "same account");
        assert_eq!(realm.handle(&mut s, "FA%Ninguem").messages, refused("f"), "no such character");
        assert_eq!(
            realm.handle(&mut s, "FA%Cris").messages,
            vec![ServerMessage::FriendAdded { enemy: false, entry: entry("outra") }]
        );
        assert_eq!(realm.handle(&mut s, "FA%cris").messages, refused("a"));
        let listed = vec![ServerMessage::FriendList { enemy: false, entries: vec![entry("outra")] }];
        assert_eq!(realm.handle(&mut s, "FL").messages, listed);
        assert!(realm.presence.friends.of("outra").is_empty(), "the list is one way");
    }
}
