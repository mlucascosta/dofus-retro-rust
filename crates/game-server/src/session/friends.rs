//! The friends and the enemies of the account (spec 23): the lists (`FL`, `iL`), adding by character name (`FA%`) or by
//! account (`FA*`), taking off (`FD*`), the notice when a friend connects (`FO`).

use super::*;
use crate::friends::{Friends, Refusal};
use crate::presence::Presence;
use retro_protocol::inventory::FriendEntry;

fn book(presence: &mut Presence, enemy: bool) -> &mut Friends {
    if enemy {
        &mut presence.enemies
    } else {
        &mut presence.friends
    }
}

/// The entry of `other` in the list of `owner`: the nickname and, when a character of the account plays, who it is. Its
/// level and alignment show only when `other` has `owner` as a friend too (spec 23 section 1).
fn entry(world: &World, owner: &str, other: &str) -> FriendEntry {
    let playing = world
        .presence
        .playing()
        .into_iter()
        .find_map(|(_, id, ..)| world.characters.get(id).filter(|c| c.account == other));
    let details = playing.map_or_else(String::new, |c| {
        let (level, alignment) = if world.presence.friends.of(other).iter().any(|f| f == owner) {
            (c.level.to_string(), "0")
        } else {
            ("?".to_owned(), "-1")
        };
        format!("?;{};{level};{alignment};{};{};{}", c.name, c.breed.0, c.gender, super::login::figure(c).0)
    });
    FriendEntry { nickname: other.to_owned(), details }
}

impl Session {
    /// `FL` / `iL`: the list of the account. Nothing before the ticket.
    pub(super) fn friend_list(&mut self, enemy: bool, world: &mut World) -> Reply {
        let Some(account) = self.account.as_deref() else {
            return Reply::default();
        };
        let list = if enemy { &world.presence.enemies } else { &world.presence.friends };
        let entries = list.of(account).iter().map(|f| entry(world, account, f)).collect();
        Reply { messages: vec![ServerMessage::FriendList { enemy, entries }], close: false }
    }

    /// `FA%<name>`: the account of the character of that name goes on the list. A name of no character, or of a character
    /// of the same account, is refused with `f`; one already in the list with `a` (spec 23, spec 31 section 20).
    pub(super) fn friend_add(&mut self, enemy: bool, name: &str, world: &mut World) -> Reply {
        let friend = world.characters.named(name).map(|c| c.account.clone());
        self.add_account(enemy, friend, world)
    }

    /// `FA*<nickname>`: the account with that nickname goes on the list (same refusals).
    pub(super) fn friend_add_account(&mut self, enemy: bool, nickname: &str, world: &mut World) -> Reply {
        let friend = world.characters.of_account(nickname).next().map(|c| c.account.clone());
        self.add_account(enemy, friend, world)
    }

    fn add_account(&mut self, enemy: bool, friend: Option<String>, world: &mut World) -> Reply {
        let Some(account) = self.account.clone() else {
            return Reply::default();
        };
        let added = friend
            .ok_or(Refusal::NotFound)
            .and_then(|friend| book(world.presence, enemy).add(&account, &friend).map(|()| friend));
        let message = match added {
            Ok(friend) => {
                crate::persist::save_friends(world);
                ServerMessage::FriendAdded { enemy, entry: entry(world, &account, &friend) }
            }
            Err(refusal) => ServerMessage::FriendAddRefused { enemy, reason: refusal.letter().to_owned() },
        };
        Reply { messages: vec![message], close: false }
    }

    /// `FD*<nickname>`: takes the account off the list; `Ef` when it is not there.
    pub(super) fn friend_remove(&mut self, enemy: bool, nickname: &str, world: &mut World) -> Reply {
        let Some(account) = self.account.clone() else {
            return Reply::default();
        };
        let message = if book(world.presence, enemy).remove(&account, nickname) {
            crate::persist::save_friends(world);
            ServerMessage::FriendRemoved { enemy }
        } else {
            ServerMessage::FriendRemoveRefused { enemy }
        };
        Reply { messages: vec![message], close: false }
    }

    /// `FO+` / `FO-`: whether the account is told when a friend connects; answered with `BN`.
    pub(super) fn friend_notices(&mut self, on: bool, world: &mut World) -> Reply {
        let Some(account) = self.account.as_deref() else {
            return Reply::default();
        };
        world.presence.friends.set_notices(account, on);
        Reply { messages: vec![ServerMessage::Nothing], close: false }
    }

    /// The character `id` chose to play: each character in the game whose account has this one as a friend, and wants
    /// the notice, is told (`Im0143`).
    pub(super) fn tell_friends_of(&self, id: retro_protocol::ids::CharacterId, world: &World) {
        let Some(c) = world.characters.get(id) else {
            return;
        };
        let notice = ServerMessage::Info {
            code: "0143".to_owned(),
            params: Some(format!(
                "{} (<b><a href='asfunction:onHref,ShowPlayerPopupMenu,{name}'>{name}</a></b>)",
                c.account,
                name = c.name
            )),
        };
        for (conn, other, ..) in world.presence.playing() {
            let Some(other) = world.characters.get(other).map(|o| o.account.as_str()) else {
                continue;
            };
            if other != c.account
                && world.presence.friends.of(other).contains(&c.account)
                && world.presence.friends.notices(other)
            {
                world.presence.send_to(conn, notice.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;

    fn nick(name: &str) -> FriendEntry {
        FriendEntry { nickname: name.to_owned(), details: String::new() }
    }

    fn realm() -> Realm {
        Realm::new("conta:Bow:2:0:5:-1:-1:-1\nconta:Breeze:2:0:5:-1:-1:-1\noutra:Cris:2:0:7:-1:-1:-1\n")
    }

    #[test]
    fn a_friend_is_added_by_character_name_listed_and_refused_when_the_account_is_the_same() {
        let mut realm = realm();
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
            vec![ServerMessage::FriendAdded { enemy: false, entry: nick("outra") }]
        );
        assert_eq!(realm.handle(&mut s, "FA%cris").messages, refused("a"));
        assert_eq!(realm.handle(&mut s, "FA*outra").messages, refused("a"), "by account too");
        assert_eq!(realm.handle(&mut s, "FA*conta").messages, refused("f"), "the own account");
        assert_eq!(realm.handle(&mut s, "FA*ninguem").messages, refused("f"), "no such account");
        let listed = vec![ServerMessage::FriendList { enemy: false, entries: vec![nick("outra")] }];
        assert_eq!(realm.handle(&mut s, "FL").messages, listed);
        assert!(realm.presence.friends.of("outra").is_empty(), "the list is one way");
    }

    #[test]
    fn friends_are_removed_by_account_and_enemies_are_a_separate_list() {
        let mut realm = realm();
        let mut s = log_in(&mut realm, 1);
        assert_eq!(realm.handle(&mut s, "FDK").messages, vec![], "not a message of the client");
        assert_eq!(
            realm.handle(&mut s, "FD*outra").messages,
            vec![ServerMessage::FriendRemoveRefused { enemy: false }]
        );
        assert_eq!(realm.handle(&mut s, "iD*outra").messages, vec![ServerMessage::FriendRemoveRefused { enemy: true }]);
        realm.handle(&mut s, "iA*outra");
        assert_eq!(
            realm.handle(&mut s, "iL").messages,
            vec![ServerMessage::FriendList { enemy: true, entries: vec![nick("outra")] }]
        );
        assert_eq!(
            realm.handle(&mut s, "FL").messages,
            vec![ServerMessage::FriendList { enemy: false, entries: vec![] }],
            "an enemy is no friend"
        );
        assert_eq!(
            realm.handle(&mut s, "iA%Cris").messages,
            vec![ServerMessage::FriendAddRefused { enemy: true, reason: "a".into() }]
        );
        realm.handle(&mut s, "FA%Cris");
        assert_eq!(realm.handle(&mut s, "FD*outra").messages, vec![ServerMessage::FriendRemoved { enemy: false }]);
        assert!(realm.presence.friends.of("conta").is_empty());
        assert_eq!(realm.presence.enemies.of("conta"), ["outra".to_owned()]);
        assert_eq!(realm.handle(&mut s, "iD*outra").messages, vec![ServerMessage::FriendRemoved { enemy: true }]);
        assert!(realm.presence.enemies.of("conta").is_empty());
    }

    #[test]
    fn a_friend_who_plays_shows_its_character_and_the_level_only_when_the_friendship_is_mutual() {
        let mut realm = realm();
        let (tx, rx) = std::sync::mpsc::channel();
        realm.presence.open(9, tx);
        let actor = retro_protocol::map::Actor::character(
            3,
            "Cris",
            2,
            0,
            CellId(40),
            1,
            retro_protocol::ids::SpriteId(20),
            [Color::NONE; 3],
            &[],
        );
        realm.presence.enter(9, 1001, CharacterId(3), actor);
        let mut s = log_in(&mut realm, 1);
        realm.handle(&mut s, "FA%Cris");
        let details = |realm: &mut Realm, s: &mut Session| match &realm.handle(s, "FL").messages[..] {
            [ServerMessage::FriendList { entries, .. }] => entries[0].details.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(details(&mut realm, &mut s), "?;Cris;?;-1;2;0;20");
        realm.presence.friends.add("outra", "conta").unwrap();
        assert_eq!(details(&mut realm, &mut s), "?;Cris;7;0;2;0;20");
        // the friend plays: told of the connection of Bow (a notice for friends that asked for none is not sent)
        let notice = |rx: &std::sync::mpsc::Receiver<ServerMessage>| rx.try_iter().collect::<Vec<_>>();
        let _ = notice(&rx);
        realm.handle(&mut s, "AS1");
        assert_eq!(
            notice(&rx),
            vec![ServerMessage::Info {
                code: "0143".into(),
                params: Some("conta (<b><a href='asfunction:onHref,ShowPlayerPopupMenu,Bow'>Bow</a></b>)".into())
            }]
        );
        realm.handle(&mut s, "FO-");
        realm.handle(&mut s, "AS1");
        assert_eq!(notice(&rx).len(), 1, "the switch of Bow is about the notices Bow gets, not Cris");
        realm.presence.friends.set_notices("outra", false);
        realm.handle(&mut s, "AS1");
        assert!(notice(&rx).is_empty());
    }

    #[test]
    fn the_notice_switch_is_answered_with_bn_and_kept_for_the_account() {
        let mut realm = realm();
        let mut s = log_in(&mut realm, 1);
        assert_eq!(realm.handle(&mut s, "FO-").messages, vec![ServerMessage::Nothing]);
        assert!(!realm.presence.friends.notices("conta"));
        assert_eq!(realm.handle(&mut s, "FO+").messages, vec![ServerMessage::Nothing]);
        assert!(realm.presence.friends.notices("conta"));
    }
}
