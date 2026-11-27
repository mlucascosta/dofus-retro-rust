//! Parties: invitations, answers and leaving.

use super::*;

/// Figure (look) of a character: the class times ten, plus one for the female (the client's own rule, `ui.rs`).
/// The record of a member in the group panel (`PM`): id, name, figure, the three colors (-1 for none), items (none in
/// this rule), life and the most it has, level, then initiative and prospecting at 100 and the side 0. The most life is
/// the base and the level's gain, without the worn bonus (not read here).
pub(super) fn party_record(world: &World, character: CharacterId) -> Option<PartyMember> {
    let c = world.characters.get(character)?;
    let max_life = START_LIFE + 5 * (i64::from(c.level) - 1).max(0);
    let life = c.life.unwrap_or(max_life).min(max_life);
    let color = |k: usize| c.colors[k].0.map_or(-1, i64::from).to_string();
    Some(PartyMember {
        fields: vec![
            c.id.0.to_string(),
            c.name.clone(),
            figure(c).0.to_string(),
            color(0),
            color(1),
            color(2),
            String::new(),
            format!("{life},{max_life}"),
            c.level.to_string(),
            "100".into(),
            "100".into(),
            "0".into(),
        ],
    })
}

impl Session {
    /// The player of this session when it is in the game (a connection and a selected character).
    pub(super) fn party_me(&self) -> Option<Player> {
        self.place?;
        Some(Player { conn: self.link?, character: self.selected? })
    }

    /// Sends each message to its connection; the ones for this session are returned as its reply.
    pub(super) fn party_deliver(
        me: ConnId,
        messages: Vec<(ConnId, ServerMessage)>,
        world: &World,
    ) -> Vec<ServerMessage> {
        let mut mine = Vec::new();
        for (conn, message) in messages {
            if conn == me {
                mine.push(message);
            } else {
                world.presence.send_to(conn, message);
            }
        }
        mine
    }

    /// `PI<name>`: invites the character of that name, if it is in the game. Both get `PIK<from>|<to>`; a refused
    /// invitation gets `PIE<code>` (n: not in the game or oneself, a: busy, f: full group) to the one who asked.
    pub(super) fn party_invite(&mut self, name: &str, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let refused = |r: Refusal| Reply {
            messages: r.code().map(|c| ServerMessage::PartyInviteRefused(c.to_owned())).into_iter().collect(),
            close: false,
        };
        let Some((other_conn, other_id, other_name)) = world.presence.find_playing(name) else {
            return refused(Refusal::Unknown);
        };
        let Some(my_name) = world.characters.get(me.character).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let to = Player { conn: other_conn, character: other_id };
        if let Err(r) = world.presence.parties.invite(me, to) {
            return refused(r);
        }
        let message = ServerMessage::PartyInvited { from: my_name, to: other_name };
        world.presence.send_to(other_conn, message.clone());
        Reply { messages: vec![message], close: false }
    }

    /// `PA`: accepts the invitation this session got. Made group: both get `PCK<leader>`, `PL<leader>` and the members
    /// (`PM+`). A newcomer to a group gets the same and the others get `PM+` with the newcomer only. The inviter gets
    /// `PR` (the invitation is closed, as the game does). A group filled meanwhile: the inviter gets
    /// `PIE f` and both get `PR`.
    pub(super) fn party_accept(&mut self, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let inviter = world.presence.parties.inviter_of(me.conn);
        let joined = match world.presence.parties.accept(me.conn) {
            Ok(joined) => joined,
            Err(Refusal::NoInvite) => return Reply::default(),
            Err(r) => {
                if let Some(inviter) = inviter {
                    world.presence.send_to(inviter, ServerMessage::PartyInviteRefused(r.code().unwrap_or("f").into()));
                    world.presence.send_to(inviter, ServerMessage::PartyInviteClosed);
                }
                return Reply { messages: vec![ServerMessage::PartyInviteClosed], close: false };
            }
        };
        let leader_name = world.characters.get(joined.leader).map(|c| c.name.clone()).unwrap_or_default();
        let records: Vec<_> = joined.members.iter().filter_map(|p| party_record(world, p.character)).collect();
        let Some(newcomer) = party_record(world, joined.newcomer.character) else {
            return Reply::default();
        };
        let mut messages = Vec::new();
        for member in &joined.members {
            if joined.created || member.conn == joined.newcomer.conn {
                messages.push((member.conn, ServerMessage::PartyCreated(leader_name.clone())));
                messages.push((member.conn, ServerMessage::PartyLeader(joined.leader.0)));
                messages.push((member.conn, ServerMessage::PartyMembers { joined: true, members: records.clone() }));
            } else {
                messages
                    .push((member.conn, ServerMessage::PartyMembers { joined: true, members: vec![newcomer.clone()] }));
            }
        }
        if let Some(inviter) = inviter {
            messages.push((inviter, ServerMessage::PartyInviteClosed));
        }
        Reply { messages: Self::party_deliver(me.conn, messages, world), close: false }
    }

    /// `PR`: refuses the invitation this session got, or cancels the one it made. The other side gets `PR` too.
    pub(super) fn party_refuse(&mut self, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let Some(other) = world.presence.parties.refuse(me.conn) else {
            return Reply::default();
        };
        world.presence.send_to(other, ServerMessage::PartyInviteClosed);
        Reply { messages: vec![ServerMessage::PartyInviteClosed], close: false }
    }

    /// `PV`: leaves the group. `PV<character>` (leader only) takes that member out. Everyone left in the group is
    /// told (`PM-`, `PL` when the lead changed, `PV` when the group ended for one of them).
    pub(super) fn party_leave(&mut self, target: Option<i64>, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let departure = match target {
            None => world.presence.parties.leave(me.conn),
            Some(id) => world.presence.parties.expel(me.conn, CharacterId(id)),
        };
        let Some(departure) = departure else {
            return Reply::default();
        };
        Reply { messages: Self::party_deliver(me.conn, departure_messages(&departure), world), close: false }
    }
}
