//! Chat: map, group and private messages.

use super::*;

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
        if world.presence.parties.group(me.conn).is_none() {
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

    /// `BM*|<text>|`: the map channel. Everyone on the map hears it, the speaker included (as the game does).
    /// The other channels are not handled yet (spec 41 §4f) and get no answer.
    pub(super) fn speak(&mut self, channel: char, text: &str, world: &mut World) -> Reply {
        if channel == '$' {
            return self.speak_group(text, world);
        }
        let (Some(id), Some(_), '*') = (self.selected, self.place, channel) else {
            return Reply::default();
        };
        if let Some(reply) = self.dot_command(text, world) {
            return reply;
        }
        let (Some(text), Some(c)) = (chat_text(text), world.characters.get(id)) else {
            return Reply::default();
        };
        let message = ServerMessage::Chat(ChatMessage {
            channel: String::new(),
            id: c.id.0,
            name: c.name.clone(),
            text,
            extra: vec![],
        });
        if let Some(conn) = self.link {
            world.presence.send_to_others(conn, message.clone());
        }
        Reply { messages: vec![message], close: false }
    }

    /// `BM<name>|<text>|`: private message to the character of that name, if it is in the game on any map. It gets
    /// `cMKF` (from the sender) and the speaker gets `cMKT` (with the target's name). Without such a character the
    /// speaker gets `cMEf<name>` (spec 41 §4f).
    pub(super) fn whisper(&mut self, name: &str, text: &str, world: &mut World) -> Reply {
        let (Some(id), Some(_)) = (self.selected, self.place) else {
            return Reply::default();
        };
        let (Some(text), Some(me)) = (chat_text(text), world.characters.get(id)) else {
            return Reply::default();
        };
        let (sender_id, sender_name) = (me.id.0, me.name.clone());
        let Some((target_conn, target_id, target_name)) = world.presence.find_playing(name) else {
            return Reply { messages: vec![ServerMessage::WhisperRefused(name.to_owned())], close: false };
        };
        let received =
            ChatMessage { channel: "F".into(), id: sender_id, name: sender_name, text: text.clone(), extra: vec![] };
        world.presence.send_to(target_conn, ServerMessage::Chat(received));
        let echo = ChatMessage { channel: "T".into(), id: target_id.0, name: target_name, text, extra: vec![] };
        Reply { messages: vec![ServerMessage::Chat(echo)], close: false }
    }
}
