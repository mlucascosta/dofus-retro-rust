//! Chat (S5b, spec 41 §4f): the nine channels with their reach and limits, private messages, silence, the away and
//! invisible states, the date, the who-is, smileys and the channel list. State and numbers are in `crate::chat`.

use super::*;
use crate::chat::{self, Chat};
use crate::session::dialog::im_message;

/// The chat text as the server passes it on: `None` when it is empty (nothing is said), else cut to `MAX_CHAT_CHARS`.
pub(super) fn chat_text(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return None;
    }
    Some(text.chars().take(MAX_CHAT_CHARS).collect())
}

impl Session {
    /// `BM$|<text>|`: the group channel. Only the members hear it, the speaker included (its line comes back as the
    /// reply). Outside a group it says nothing.
    pub(super) fn speak_group(&mut self, text: &str, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let (Some(text), Some(c)) = (chat_text(text), world.characters.get(me.character)) else {
            return Reply::default();
        };
        if world.presence.parties.group(me.conn).is_none() || !world.presence.chat.listens(me.character, chat::GROUP) {
            return Reply::default();
        }
        let message = ServerMessage::Chat(ChatMessage {
            channel: "$".into(),
            id: c.id.0,
            name: c.name.clone(),
            text,
            extra: vec![],
        });
        let messages = world
            .presence
            .parties
            .group_conns(me.conn)
            .into_iter()
            .map(|conn| (conn, message.clone()))
            .collect::<Vec<_>>();
        Reply { messages: Self::party_deliver(me.conn, messages, world), close: false }
    }

    /// Everything the speaker needs before it speaks: its number, name, account, level and staff group.
    fn speaker(&self, world: &World) -> Option<(CharacterId, String, i64, String, u32, i32)> {
        let id = self.selected?;
        self.place?;
        let c = world.characters.get(id)?;
        Some((id, c.name.clone(), c.id.0, c.account.clone(), c.level, c.group))
    }

    /// Sends `message` to each connection of `conns`; the part for this session comes back as its reply.
    fn say_to(&self, conns: Vec<ConnId>, message: ServerMessage, world: &World) -> Reply {
        let messages = conns.into_iter().map(|conn| (conn, message.clone())).collect::<Vec<_>>();
        let me = self.link.unwrap_or(ConnId::MAX);
        Reply { messages: Self::party_deliver(me, messages, world), close: false }
    }

    /// Sends `message` to the characters of this session's fight (all of them: a spectator or a fighter alike).
    fn say_in_fight(&self, message: ServerMessage, world: &World) -> Reply {
        let heroes = self.fight.and_then(|f| world.fights.get(f)).map(|f| f.heroes.clone()).unwrap_or_default();
        let me = self.hero();
        let mut mine = Vec::new();
        for hero in heroes {
            if hero == me {
                mine.push(message.clone());
            } else {
                world.presence.send_to_character(hero, message.clone());
            }
        }
        Reply { messages: mine, close: false }
    }

    /// `BM<channel>|<text>|`: speaks in a channel. The checks go in the order of the game: silence of the account and of the
    /// map, then the rules of the channel (it listens to it, the wait between two messages, the conditions), then the
    /// reach (spec 41 §4f). What fails says nothing, or says why with an `Im` or a notice.
    pub(super) fn speak(&mut self, channel: char, text: &str, world: &mut World) -> Reply {
        let Some((id, name, number, account, level, group)) = self.speaker(world) else {
            return Reply::default();
        };
        let staff = group >= 0;
        if let Some(minutes) = world.presence.chat.silenced_minutes(&account, world.now) {
            return Reply { messages: vec![im_message("117", Some(format!("{account}~{minutes}")))], close: false };
        }
        if self.place.is_some_and(|(map, _)| world.presence.chat.map_is_silenced(map)) && !staff {
            return Reply { messages: vec![ServerMessage::ServerNotice(texts::MAP_SILENCED.into())], close: false };
        }
        let text: String = text.chars().filter(|c| !matches!(c, '<' | '>')).collect();
        if chat_text(&text).is_none() {
            return Reply::default();
        }
        // a dot command is a console line, not speech: it takes no part in the wait between two messages
        if channel == chat::MAP {
            if let Some(reply) = self.dot_command(&text, world) {
                return reply;
            }
        }
        let listens = |chat: &Chat| chat.listens(id, channel);
        let now = world.clock_ms;
        // the wait between two messages, for the channels that have one
        if matches!(channel, chat::MAP | chat::NEWBIES | chat::TRADE | chat::RECRUITMENT | chat::ALIGNMENT) {
            let exempt = staff && matches!(channel, chat::TRADE | chat::RECRUITMENT);
            let listening = channel == chat::NEWBIES || listens(&world.presence.chat);
            if channel == chat::MAP && !listening {
                return Reply::default();
            }
            if channel == chat::MAP {
                if world.presence.chat.wait(id, channel, now, exempt).is_some() {
                    return Reply { messages: vec![ServerMessage::Unknown("M10".into())], close: false };
                }
                world.presence.chat.spoke(id, channel, now);
            } else if listening {
                if channel == chat::ALIGNMENT {
                    let (alignment, dishonor) = alignment_of(world, id);
                    if alignment == 0 {
                        return Reply::default();
                    }
                    if dishonor >= 1 {
                        return Reply { messages: vec![im_message("183", None)], close: false };
                    }
                }
                if let Some(secs) = world.presence.chat.wait(id, channel, now, exempt) {
                    return Reply { messages: vec![im_message("0115", Some(secs.to_string()))], close: false };
                }
                world.presence.chat.spoke(id, channel, now);
            }
        }
        match channel {
            chat::MAP => {
                let Some(text) = chat_text(&text) else {
                    return Reply::default();
                };
                let message =
                    ServerMessage::Chat(ChatMessage { channel: String::new(), id: number, name, text, extra: vec![] });
                if self.fight.is_some() {
                    return self.say_in_fight(message, world);
                }
                if let Some(conn) = self.link {
                    world.presence.send_to_others(conn, message.clone());
                }
                Reply { messages: vec![message], close: false }
            }
            chat::GROUP => self.speak_group(&text, world),
            chat::TEAM => {
                let Some(text) = chat_text(&text).filter(|_| listens(&world.presence.chat) && self.fight.is_some())
                else {
                    return Reply::default();
                };
                self.say_in_fight(chat_message(chat::TEAM, number, name, text), world)
            }
            chat::NEWBIES => {
                let Some(text) = chat_text(&text) else {
                    return Reply::default();
                };
                let conns = Self::playing_where(world, |_, _, map| chat::area_of(map) == chat::NEWBIES_AREA);
                self.say_to(conns, chat_message(chat::NEWBIES, number, name, text), world)
            }
            chat::TRADE | chat::RECRUITMENT => {
                let Some(text) = chat_text(&text).filter(|_| listens(&world.presence.chat)) else {
                    return Reply::default();
                };
                if level < chat::MIN_LEVEL_FOR_ALL {
                    let notice = ServerMessage::ServerNotice(texts::LEVEL_TO_SPEAK.into());
                    return Reply { messages: vec![notice, ServerMessage::Nothing], close: false };
                }
                let conns = Self::playing_where(world, |_, _, _| true);
                self.say_to(conns, chat_message(channel, number, name, text), world)
            }
            chat::ADMIN => {
                let Some(text) = chat_text(&text).filter(|_| staff) else {
                    return Reply::default();
                };
                let conns =
                    Self::playing_where(world, |_, who, _| world.characters.get(who).is_some_and(|c| c.group >= 0));
                self.say_to(conns, chat_message(chat::ADMIN, number, name, text), world)
            }
            chat::GUILD => {
                let Some(text) = chat_text(&text).filter(|_| listens(&world.presence.chat)) else {
                    return Reply::default();
                };
                let Some(guild) = world.presence.guilds.of(id) else {
                    return Reply::default();
                };
                let conns = Self::playing_where(world, |_, who, _| guild.members.contains_key(&who));
                self.say_to(conns, chat_message(chat::GUILD, number, name, text), world)
            }
            chat::ALIGNMENT => {
                let Some(text) = chat_text(&text).filter(|_| listens(&world.presence.chat)) else {
                    return Reply::default();
                };
                let mine = alignment_of(world, id).0;
                let conns = Self::playing_where(world, |_, who, _| alignment_of(world, who).0 == mine);
                self.say_to(conns, chat_message(chat::ALIGNMENT, number, name, text), world)
            }
            _ => Reply::default(),
        }
    }

    /// The connections of the characters in the game for which `keep(conn, character, map)` holds.
    fn playing_where(world: &World, keep: impl Fn(ConnId, CharacterId, u32) -> bool) -> Vec<ConnId> {
        let mut conns = Vec::new();
        for (conn, who, _, map) in world.presence.playing() {
            if keep(conn, who, map) {
                conns.push(conn);
            }
        }
        conns
    }

    /// `BM<name>|<text>|`: private message to the character of that name, if it is in the game on any map. It gets `cMKF`
    /// (from the sender) and the speaker gets `cMKT` (with the target's name). Without such a character, or when it is
    /// invisible to the speaker, the speaker gets `cMEf<name>`; when it is away, invisible to a stranger or an enemy of
    /// the speaker's account, `Im114;<name>`; when its account is silenced the speaker is told (`Im0168`) but the message
    /// still goes (spec 41 §4f).
    pub(super) fn whisper(&mut self, name: &str, text: &str, world: &mut World) -> Reply {
        let Some((_, _, sender_id, account, _, group)) = self.speaker(world) else {
            return Reply::default();
        };
        if let Some(minutes) = world.presence.chat.silenced_minutes(&account, world.now) {
            return Reply { messages: vec![im_message("117", Some(format!("{account}~{minutes}")))], close: false };
        }
        let text: String = text.chars().filter(|c| !matches!(c, '<' | '>')).collect();
        let (Some(text), Some(me)) = (chat_text(&text), self.selected.and_then(|id| world.characters.get(id))) else {
            return Reply::default();
        };
        let sender_name = me.name.clone();
        let Some((target_conn, target_id, target_name)) = world.presence.find_playing(name) else {
            return Reply { messages: vec![ServerMessage::WhisperRefused(name.to_owned())], close: false };
        };
        let target_account = world.characters.get(target_id).map(|c| c.account.clone()).unwrap_or_default();
        let enemy = world.presence.enemies.of(&target_account).contains(&account);
        let friend = world.presence.friends.of(&target_account).contains(&account);
        if enemy || !world.presence.chat.is_available(target_id, friend) {
            return Reply { messages: vec![im_message("114", Some(target_name))], close: false };
        }
        if group < 0 && world.presence.chat.is_invisible(target_id) {
            return Reply { messages: vec![ServerMessage::WhisperRefused(name.to_owned())], close: false };
        }
        let received =
            ChatMessage { channel: "F".into(), id: sender_id, name: sender_name, text: text.clone(), extra: vec![] };
        world.presence.send_to(target_conn, ServerMessage::Chat(received));
        let echo = ChatMessage { channel: "T".into(), id: target_id.0, name: target_name.clone(), text, extra: vec![] };
        self.message_takes_to(target_id, world);
        let mut messages = vec![ServerMessage::Chat(echo)];
        if let Some(minutes) = world.presence.chat.silenced_minutes(&target_account, world.now) {
            messages.push(im_message("0168", Some(format!("{target_name}~{minutes}"))));
        }
        Reply { messages, close: false }
    }

    /// `BD`: the date and the time of the server (`BD<year>|<month>|<day>` and `BT<ms>`, an hour ahead as the game sends it).
    pub(super) fn ask_date(&self, world: &World) -> Reply {
        let (year, month, day) = chat::civil_date(world.clock_ms);
        let time = world.clock_ms + 3_600_000;
        Reply {
            messages: vec![ServerMessage::ServerDate { year, month, day }, ServerMessage::ServerTime(time)],
            close: false,
        }
    }

    /// `BW<name>`: who is that character. Empty: the speaker itself. Answer `BWK<nickname>|1|<name>|<area>`: the area only
    /// to the speaker itself and to the friends of that account, else -1; no such character in the game: `PIEn<name>`.
    pub(super) fn who_is(&self, name: &str, world: &World) -> Reply {
        let Some(me) = self.selected.and_then(|id| world.characters.get(id)) else {
            return Reply::default();
        };
        let target = if name.is_empty() {
            Some(me)
        } else {
            world.presence.find_playing(name).and_then(|(_, id, _)| world.characters.get(id))
        };
        let Some(target) = target else {
            return Reply { messages: vec![ServerMessage::PartyInviteRefused(format!("n{name}"))], close: false };
        };
        let known = target.id == me.id || world.presence.friends.of(&me.account).contains(&target.account);
        let area = if known {
            world.presence.playing().iter().find(|p| p.1 == target.id).map_or(-1, |p| chat::area_of(p.3))
        } else {
            -1
        };
        let answer = ServerMessage::WhoIsAnswer { nickname: target.account.clone(), name: target.name.clone(), area };
        Reply { messages: vec![answer], close: false }
    }

    /// `BY<A|I>`: toggles away or invisible; the answer is the notice of the new state (`Im037` away, `Im038` back,
    /// `Im050` invisible, `Im051` visible).
    pub(super) fn set_state(&mut self, kind: char, world: &mut World) -> Reply {
        let Some(id) = self.selected.filter(|_| self.place.is_some()) else {
            return Reply::default();
        };
        let code = match kind {
            'A' if world.presence.chat.toggle_away(id) => "037",
            'A' => "038",
            'I' if world.presence.chat.toggle_invisible(id) => "050",
            'I' => "051",
            _ => return Reply::default(),
        };
        Reply { messages: vec![im_message(code, None)], close: false }
    }

    /// `BS<n>`: the speaker shows smiley `n` to its map (or to its fight).
    pub(super) fn smiley(&mut self, number: u32, world: &mut World) -> Reply {
        let Some((_, _, actor, ..)) = self.speaker(world) else {
            return Reply::default();
        };
        let message = ServerMessage::SmileyShown { actor, smiley: number };
        if self.fight.is_some() {
            return self.say_in_fight(message, world);
        }
        if let Some(conn) = self.link {
            world.presence.send_to_others(conn, message.clone());
        }
        Reply { messages: vec![message], close: false }
    }

    /// `cC+<c>` / `cC-<c>`: turns a channel on or off for the character. The answer repeats the change; turning on a
    /// channel that is on already answers nothing.
    pub(super) fn set_channel(&mut self, on: bool, channel: char, world: &mut World) -> Reply {
        let Some(id) = self.selected else {
            return Reply::default();
        };
        if on {
            if !world.presence.chat.subscribe(id, channel) {
                return Reply::default();
            }
        } else {
            world.presence.chat.unsubscribe(id, channel);
        }
        crate::persist::save_channels(world);
        Reply { messages: vec![ServerMessage::ChatChannels { on, channels: channel.to_string() }], close: false }
    }
}

/// A chat line of a channel, as the others hear it.
/// The side and the dishonor of a character (neutral and none for one the server does not know).
fn alignment_of(world: &World, id: CharacterId) -> (u8, u32) {
    world.characters.get(id).map_or((0, 0), |c| (c.standing.side, c.standing.dishonor))
}

fn chat_message(channel: char, id: i64, name: String, text: String) -> ServerMessage {
    ServerMessage::Chat(ChatMessage { channel: channel.to_string(), id, name, text, extra: vec![] })
}

/// What the player reads from the chat rules (pt-BR, all in this one place).
pub mod texts {
    pub const MAP_SILENCED: &str = "Este mapa está em silêncio no momento.";
    pub const LEVEL_TO_SPEAK: &str = "Você precisa ser pelo menos nível 6 para falar neste canal.";
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use std::sync::mpsc::Receiver;

    type Rx = Receiver<ServerMessage>;

    /// Three characters of three accounts in the game on map 1001: Bow (1, level 7), Cris (2, level 7) and Nova (3,
    /// level 3), each with the messages it hears.
    fn crowd() -> (Realm, [Session; 3], [Rx; 3]) {
        let mut realm = Realm::new("ana:Bow:2:0:7:-1:-1:-1\nbia:Cris:2:0:7:-1:-1:-1\ncai:Nova:2:0:3:-1:-1:-1\n");
        let mut sessions = Vec::new();
        let mut rxs = Vec::new();
        for (i, account) in ["ana", "bia", "cai"].into_iter().enumerate() {
            let (tx, rx) = std::sync::mpsc::channel();
            realm.presence.open(i as u64 + 1, tx);
            let mut s = Session::linked(SERVER, i as u64 + 1);
            let ticket = realm.ticket(account, SERVER);
            realm.handle(&mut s, &format!("AT{ticket}"));
            realm.handle(&mut s, &format!("AS{}", i + 1));
            realm.handle(&mut s, "GC1");
            realm.handle(&mut s, "GI");
            sessions.push(s);
            rxs.push(rx);
        }
        for rx in &rxs {
            heard(rx);
        }
        let [a, b, c] = <[Session; 3]>::try_from(sessions).ok().unwrap();
        let [x, y, z] = <[Rx; 3]>::try_from(rxs).ok().unwrap();
        (realm, [a, b, c], [x, y, z])
    }

    fn said(channel: &str, id: i64, name: &str, text: &str) -> ServerMessage {
        ServerMessage::Chat(ChatMessage {
            channel: channel.into(),
            id,
            name: name.into(),
            text: text.into(),
            extra: vec![],
        })
    }

    #[test]
    fn the_entry_lists_the_channels_and_staff_get_the_admin_one() {
        let mut realm = Realm::new("conta:Bow:2:0:7:-1:-1:-1\n");
        realm.characters.get_mut(CharacterId(1)).unwrap().group = 1;
        let (_, entry) = log_in_entry(&mut realm, 1);
        assert!(entry.contains(&ServerMessage::ChatChannels { on: true, channels: "i*#$p%?!:^@".into() }));
    }

    #[test]
    fn the_map_channel_reaches_the_map_and_waits_half_a_second() {
        let (mut realm, [mut a, ..], [_, rb, rc]) = crowd();
        realm.clock_ms = 10_000;
        let r = realm.handle(&mut a, "BM*|oi|");
        assert_eq!(r.messages, vec![said("", 1, "Bow", "oi")]);
        assert_eq!(heard(&rb), vec![said("", 1, "Bow", "oi")]);
        assert_eq!(heard(&rc), vec![said("", 1, "Bow", "oi")]);
        realm.clock_ms = 10_300;
        assert_eq!(realm.handle(&mut a, "BM*|de novo|").messages, vec![ServerMessage::Unknown("M10".into())]);
        assert_eq!(heard(&rb), vec![]);
        realm.clock_ms = 10_500;
        assert_eq!(
            realm.handle(&mut a, "BM*|<b>x</b>|").messages,
            vec![said("", 1, "Bow", "bx/b")],
            "angle brackets go"
        );
    }

    #[test]
    fn a_channel_turned_off_is_silent_and_the_client_hears_each_change() {
        let (mut realm, [mut a, ..], _) = crowd();
        assert_eq!(
            realm.handle(&mut a, "cC-*").messages,
            vec![ServerMessage::ChatChannels { on: false, channels: "*".into() }]
        );
        assert_eq!(realm.handle(&mut a, "BM*|oi|").messages, vec![], "it does not listen to the map");
        assert_eq!(
            realm.handle(&mut a, "cC+*").messages,
            vec![ServerMessage::ChatChannels { on: true, channels: "*".into() }]
        );
        assert_eq!(realm.handle(&mut a, "cC+*").messages, vec![], "on already");
        assert_eq!(realm.handle(&mut a, "BM*|oi|").messages.len(), 1);
    }

    #[test]
    fn the_channels_a_character_turned_off_survive_a_restart() {
        let (mut realm, [mut a, ..], _) = crowd();
        let store = with_store(&mut realm);
        realm.handle(&mut a, "cC-*");
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.channels, realm.presence.chat.rows());
        let back = crate::chat::Chat::default().with_rows(&loaded.channels);
        assert!(!back.listens(CharacterId(1), '*'), "the map stays off after the restart");
        assert!(back.listens(CharacterId(1), 'i'));
        realm.handle(&mut a, "cC+*");
        let after = crate::persist::testing::reload(&store);
        assert!(crate::chat::Chat::default().with_rows(&after.channels).listens(CharacterId(1), '*'));
    }

    #[test]
    fn trade_and_recruitment_reach_everyone_from_level_six_with_their_own_waits() {
        let (mut realm, [mut a, _, mut c], [_, rb, rc]) = crowd();
        realm.clock_ms = 100_000;
        assert_eq!(realm.handle(&mut a, "BM:|vendo|").messages, vec![said(":", 1, "Bow", "vendo")]);
        assert_eq!(heard(&rb), vec![said(":", 1, "Bow", "vendo")]);
        assert_eq!(heard(&rc), vec![said(":", 1, "Bow", "vendo")]);
        realm.clock_ms = 110_000;
        assert_eq!(realm.handle(&mut a, "BM:|mais|").messages, vec![im_message("0115", Some("41".into()))]);
        assert_eq!(realm.handle(&mut a, "BM?|grupo|").messages, vec![said("?", 1, "Bow", "grupo")], "its own wait");
        realm.clock_ms = 140_000;
        assert_eq!(realm.handle(&mut a, "BM?|outra|").messages, vec![im_message("0115", Some("11".into()))]);
        realm.clock_ms = 150_000;
        assert_eq!(realm.handle(&mut a, "BM:|agora|").messages.len(), 1, "50 s passed");
        // under level 6: told so, and nobody hears
        heard(&rb);
        let low = realm.handle(&mut c, "BM:|oi|").messages;
        assert_eq!(low, vec![ServerMessage::ServerNotice(texts::LEVEL_TO_SPEAK.into()), ServerMessage::Nothing]);
        assert_eq!(heard(&rb), vec![]);
    }

    #[test]
    fn staff_have_no_wait_on_trade_and_the_admin_channel_is_for_staff_only() {
        let (mut realm, [mut a, mut b, _], [_, rb, _]) = crowd();
        realm.characters.get_mut(CharacterId(1)).unwrap().group = 1;
        realm.clock_ms = 5_000;
        assert_eq!(realm.handle(&mut a, "BM:|a|").messages.len(), 1);
        assert_eq!(realm.handle(&mut a, "BM:|b|").messages.len(), 1, "no wait for staff");
        heard(&rb);
        assert_eq!(realm.handle(&mut b, "BM@|oi|").messages, vec![], "not staff");
        assert_eq!(heard(&rb), vec![]);
        assert_eq!(realm.handle(&mut a, "BM@|equipe|").messages, vec![said("@", 1, "Bow", "equipe")]);
        assert_eq!(heard(&rb), vec![], "Cris is no staff: it does not hear");
        realm.characters.get_mut(CharacterId(2)).unwrap().group = 3;
        realm.handle(&mut a, "BM@|equipe|");
        assert_eq!(heard(&rb), vec![said("@", 1, "Bow", "equipe")]);
    }

    #[test]
    fn the_guild_channel_reaches_the_members_only() {
        let (mut realm, [mut a, mut b, _], [_, rb, rc]) = crowd();
        assert_eq!(realm.handle(&mut a, "BM%|oi|").messages, vec![], "no guild");
        let id = realm.presence.guilds.create(CharacterId(1), "Gremio", [1, 2, 3, 4], 0).unwrap();
        realm.presence.guilds.get_mut(id).unwrap().add_member(CharacterId(2), 0);
        assert_eq!(realm.handle(&mut a, "BM%|oi|").messages, vec![said("%", 1, "Bow", "oi")]);
        assert_eq!(heard(&rb), vec![said("%", 1, "Bow", "oi")]);
        assert_eq!(heard(&rc), vec![], "Nova is not a member");
        realm.handle(&mut b, "cC-%");
        assert_eq!(realm.handle(&mut b, "BM%|oi|").messages, vec![], "it left the channel");
    }

    #[test]
    fn the_alignment_channel_needs_an_alignment_without_dishonor_and_reaches_the_same_one() {
        let (mut realm, [mut a, ..], [_, rb, rc]) = crowd();
        realm.clock_ms = 50_000;
        assert_eq!(realm.handle(&mut a, "BM!|oi|").messages, vec![], "no alignment");
        let set = |realm: &mut Realm, id: i64, dishonor: u32| {
            let c = realm.characters.get_mut(CharacterId(id)).unwrap();
            c.standing = crate::alignment::Standing { dishonor, ..crate::alignment::Standing::joined(1) };
        };
        set(&mut realm, 1, 2);
        assert_eq!(realm.handle(&mut a, "BM!|oi|").messages, vec![im_message("183", None).clone()], "dishonor");
        set(&mut realm, 1, 0);
        set(&mut realm, 2, 0);
        assert_eq!(realm.handle(&mut a, "BM!|oi|").messages, vec![said("!", 1, "Bow", "oi")]);
        assert_eq!(heard(&rb), vec![said("!", 1, "Bow", "oi")]);
        assert_eq!(heard(&rc), vec![], "another alignment");
        realm.clock_ms = 70_000;
        assert_eq!(realm.handle(&mut a, "BM!|oi|").messages, vec![im_message("0115", Some("11".into()))]);
    }

    #[test]
    fn the_newbies_channel_reaches_the_area_and_waits_thirty_seconds() {
        let (mut realm, [mut a, ..], [_, rb, _]) = crowd();
        realm.clock_ms = 60_000;
        assert_eq!(realm.handle(&mut a, "BM^|oi|").messages, vec![], "map 1001 is out of the area; nobody there hears");
        assert_eq!(heard(&rb), vec![]);
        assert_eq!(realm.handle(&mut a, "BM^|oi|").messages, vec![im_message("0115", Some("31".into()))]);
    }

    #[test]
    fn a_group_message_needs_the_channel_on() {
        let (mut realm, [mut a, mut b, _], [_, rb, _]) = crowd();
        realm.handle(&mut a, "PICris");
        heard(&rb);
        realm.handle(&mut b, "PA");
        heard(&rb);
        realm.handle(&mut a, "cC-$");
        assert_eq!(realm.handle(&mut a, "BM$|oi|").messages, vec![]);
        realm.handle(&mut a, "cC+$");
        assert_eq!(realm.handle(&mut a, "BM$|oi|").messages, vec![said("$", 1, "Bow", "oi")]);
        assert_eq!(heard(&rb).last(), Some(&said("$", 1, "Bow", "oi")));
    }

    #[test]
    fn a_silenced_account_cannot_speak_in_any_channel_and_the_rest_of_its_time_is_told() {
        let (mut realm, [mut a, ..], [_, rb, _]) = crowd();
        realm.now = 1_000;
        realm.presence.chat.silence("ana", 1_000 + 600);
        let told = vec![im_message("117", Some("ana~10".into()))];
        assert_eq!(realm.handle(&mut a, "BM*|oi|").messages, told);
        assert_eq!(realm.handle(&mut a, "BM:|oi|").messages, told);
        assert_eq!(realm.handle(&mut a, "BMCris|oi|").messages, told);
        assert_eq!(heard(&rb), vec![]);
        realm.now = 1_600;
        assert_eq!(realm.handle(&mut a, "BM*|oi|").messages.len(), 1, "the silence is over");
    }

    #[test]
    fn a_silenced_map_hears_only_staff() {
        let (mut realm, [mut a, mut b, _], _) = crowd();
        realm.presence.chat.silence_map(1001, true);
        assert_eq!(
            realm.handle(&mut b, "BM*|oi|").messages,
            vec![ServerMessage::ServerNotice(texts::MAP_SILENCED.into())]
        );
        realm.characters.get_mut(CharacterId(1)).unwrap().group = 1;
        assert_eq!(realm.handle(&mut a, "BM*|oi|").messages.len(), 1);
    }

    #[test]
    fn a_private_message_is_refused_for_an_absent_a_hidden_or_an_enemy() {
        let (mut realm, [mut a, mut b, _], [_, rb, _]) = crowd();
        assert_eq!(
            realm.handle(&mut a, "BMNinguem|oi|").messages,
            vec![ServerMessage::WhisperRefused("Ninguem".into())]
        );
        assert_eq!(realm.handle(&mut a, "BMCris|oi|").messages, vec![said("T", 2, "Cris", "oi")]);
        assert_eq!(heard(&rb), vec![said("F", 1, "Bow", "oi")]);
        // away: Im114
        assert_eq!(realm.handle(&mut b, "BYA").messages, vec![im_message("037", None)]);
        assert_eq!(realm.handle(&mut a, "BMCris|oi|").messages, vec![im_message("114", Some("Cris".into()))]);
        assert_eq!(realm.handle(&mut b, "BYA").messages, vec![im_message("038", None)]);
        // invisible: a stranger is told it is busy; a friend passes the first check but only staff reach an invisible one
        assert_eq!(realm.handle(&mut b, "BYI").messages, vec![im_message("050", None)]);
        assert_eq!(realm.handle(&mut a, "BMCris|oi|").messages, vec![im_message("114", Some("Cris".into()))]);
        realm.presence.friends.add("bia", "ana").unwrap();
        assert_eq!(realm.handle(&mut a, "BMCris|oi|").messages, vec![ServerMessage::WhisperRefused("Cris".into())]);
        realm.characters.get_mut(CharacterId(1)).unwrap().group = 1;
        assert_eq!(realm.handle(&mut a, "BMCris|oi|").messages, vec![said("T", 2, "Cris", "oi")], "staff reach it");
        realm.characters.get_mut(CharacterId(1)).unwrap().group = -1;
        assert_eq!(realm.handle(&mut b, "BYI").messages, vec![im_message("051", None)]);
        // enemy
        realm.presence.enemies.add("bia", "ana").unwrap();
        assert_eq!(realm.handle(&mut a, "BMCris|oi|").messages, vec![im_message("114", Some("Cris".into()))]);
    }

    #[test]
    fn whispering_to_a_silenced_account_tells_the_speaker_but_the_message_goes() {
        let (mut realm, [mut a, ..], [_, rb, _]) = crowd();
        realm.now = 100;
        realm.presence.chat.silence("bia", 100 + 180);
        let r = realm.handle(&mut a, "BMCris|oi|");
        assert_eq!(r.messages, vec![said("T", 2, "Cris", "oi"), im_message("0168", Some("Cris~3".into()))]);
        assert_eq!(heard(&rb), vec![said("F", 1, "Bow", "oi")]);
    }

    #[test]
    fn the_date_the_who_is_and_the_smiley_answer_as_the_game_does() {
        let (mut realm, [mut a, ..], [_, rb, _]) = crowd();
        realm.clock_ms = 1_798_070_400_000 + 5_000;
        assert_eq!(
            realm.handle(&mut a, "BD").messages,
            vec![
                ServerMessage::ServerDate { year: 2026, month: 11, day: 24 },
                ServerMessage::ServerTime(realm.clock_ms + 3_600_000)
            ]
        );
        let who = |nick: &str, name: &str, area: i32| ServerMessage::WhoIsAnswer {
            nickname: nick.into(),
            name: name.into(),
            area,
        };
        assert_eq!(realm.handle(&mut a, "BW").messages, vec![who("ana", "Bow", -1)], "oneself");
        assert_eq!(realm.handle(&mut a, "BWCris").messages, vec![who("bia", "Cris", -1)]);
        assert_eq!(
            realm.handle(&mut a, "BWNinguem").messages,
            vec![ServerMessage::PartyInviteRefused("nNinguem".into())]
        );
        heard(&rb);
        assert_eq!(realm.handle(&mut a, "BS5").messages, vec![ServerMessage::SmileyShown { actor: 1, smiley: 5 }]);
        assert_eq!(heard(&rb), vec![ServerMessage::SmileyShown { actor: 1, smiley: 5 }]);
    }

    #[test]
    fn the_console_silences_and_frees_an_account_and_a_map() {
        let (mut realm, [mut a, mut b, _], _) = crowd();
        realm.characters.get_mut(CharacterId(1)).unwrap().group = 1;
        realm.now = 10;
        realm.handle(&mut a, "BAMUTE Cris 5");
        assert_eq!(realm.presence.chat.silenced_minutes("bia", 10), Some(5));
        assert_eq!(realm.handle(&mut b, "BM*|oi|").messages, vec![im_message("117", Some("bia~5".into()))]);
        realm.handle(&mut a, "BAUNMUTE Cris");
        assert_eq!(realm.presence.chat.silenced_minutes("bia", 10), None);
        realm.handle(&mut a, "BAMUTEMAP");
        assert!(realm.presence.chat.map_is_silenced(1001));
        realm.handle(&mut a, "BAMUTEMAP");
        assert!(!realm.presence.chat.map_is_silenced(1001));
    }
}
