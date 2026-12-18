//! Parties: invitations, answers and leaving.

use super::*;
use crate::parties::Joined;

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

/// The position of the map `map` on the world grid, (0, 0) for a map the table does not hold.
fn map_xy(world: &World, map: u32) -> (i32, i32) {
    world.presence.map_positions.get(&map).map_or((0, 0), |p| (p.x, p.y))
}

/// The members of the group of `conn` as (character, map), the connection of each one first.
fn group_places(world: &World, conn: ConnId) -> Vec<(ConnId, CharacterId, u32)> {
    let Some(group) = world.presence.parties.group(conn) else {
        return Vec::new();
    };
    let playing = world.presence.playing();
    group
        .members
        .iter()
        .filter_map(|m| playing.iter().find(|(_, id, ..)| *id == m.character).map(|(c, id, _, map)| (*c, *id, *map)))
        .collect()
}

/// What the live sheet of `character` shows (life, level) changed: the members of its group get its record again
/// (`PM~`). Nothing for a character outside a group.
pub(super) fn party_refresh(world: &World, character: CharacterId) {
    let Some(conn) = world.presence.conn_of(character).or_else(|| world.presence.fight_conn(character.0)) else {
        return;
    };
    let Some(record) = party_record(world, character) else {
        return;
    };
    for member in world.presence.parties.group_conns(conn) {
        world.presence.send_to(member, ServerMessage::PartyMembers { joined: false, members: vec![record.clone()] });
    }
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
        let Some(mut messages) = Self::joined_messages(&joined, world) else {
            return Reply::default();
        };
        if let Some(inviter) = inviter {
            messages.push((inviter, ServerMessage::PartyInviteClosed));
        }
        Reply { messages: Self::party_deliver(me.conn, messages, world), close: false }
    }

    /// What a join tells the group: the made group (or the newcomer) gets the leader and every member, the others only the
    /// newcomer (`PCK`, `PL`, `PM+`). `None` when the newcomer has no record.
    pub(super) fn joined_messages(joined: &Joined, world: &World) -> Option<Vec<(ConnId, ServerMessage)>> {
        let leader_name = world.characters.get(joined.leader).map(|c| c.name.clone()).unwrap_or_default();
        let records: Vec<_> = joined.members.iter().filter_map(|p| party_record(world, p.character)).collect();
        let newcomer = party_record(world, joined.newcomer.character)?;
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
        Some(messages)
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

    /// Points `follower` at `target`: the flag of the compass goes to the map of the target and `PF+` says who is followed.
    /// The one followed hears who follows it (`Im052`), or the plain notice of the group (`Im0178`).
    fn follow_one(
        follower: &Player,
        target: CharacterId,
        quiet: bool,
        world: &mut World,
    ) -> Vec<(ConnId, ServerMessage)> {
        let Some((target_conn, _, _, map)) = world.presence.playing().into_iter().find(|(_, id, ..)| *id == target)
        else {
            return Vec::new();
        };
        world.presence.parties.follow(follower.character, target);
        let (x, y) = map_xy(world, map);
        let name = world.characters.get(follower.character).map(|c| c.name.clone()).unwrap_or_default();
        let info = if quiet {
            ServerMessage::Info { code: "0178".into(), params: None }
        } else {
            ServerMessage::Info { code: "052".into(), params: Some(name) }
        };
        vec![
            (follower.conn, ServerMessage::Compass(Some((x, y)))),
            (follower.conn, ServerMessage::PartyFollowing(Some(target.0))),
            (target_conn, info),
        ]
    }

    /// Stops `follower` following: the flag goes off and the followed one hears it (`Im053`).
    fn unfollow_one(follower: &Player, target: CharacterId, world: &mut World) -> Vec<(ConnId, ServerMessage)> {
        world.presence.parties.unfollow(follower.character);
        let name = world.characters.get(follower.character).map(|c| c.name.clone()).unwrap_or_default();
        let mut out =
            vec![(follower.conn, ServerMessage::Compass(None)), (follower.conn, ServerMessage::PartyFollowing(None))];
        if let Some(conn) = world.presence.conn_of(target) {
            out.push((conn, ServerMessage::Info { code: "053".into(), params: Some(name) }));
        }
        out
    }

    /// `PF+<member>` / `PF-<member>`: follows a member of the group, or stops. Nothing outside a group or for a member
    /// that is not in the game.
    pub(super) fn party_follow(&mut self, on: bool, who: i64, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        if world.presence.parties.group(me.conn).is_none() || !world.presence.is_playing(CharacterId(who)) {
            return Reply::default();
        }
        let target = CharacterId(who);
        let messages = if on {
            world.presence.parties.unfollow(me.character);
            Self::follow_one(&me, target, false, world)
        } else {
            Self::unfollow_one(&me, target, world)
        };
        Reply { messages: Self::party_deliver(me.conn, messages, world), close: false }
    }

    /// `PG+<member>` / `PG-<member>`: every other member of the group follows that member, or stops.
    pub(super) fn party_follow_all(&mut self, on: bool, who: i64, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let Some(group) = world.presence.parties.group(me.conn).cloned() else {
            return Reply::default();
        };
        if !world.presence.is_playing(CharacterId(who)) {
            return Reply::default();
        }
        let target = CharacterId(who);
        let mut messages = Vec::new();
        for member in group.members.iter().filter(|m| m.character != target) {
            if on {
                world.presence.parties.unfollow(member.character);
                messages.extend(Self::follow_one(member, target, true, world));
            } else {
                messages.extend(Self::unfollow_one(member, target, world));
            }
        }
        Reply { messages: Self::party_deliver(me.conn, messages, world), close: false }
    }

    /// `PW`: where the members of the group are, one `x;y;map;2;id;name` each, in the list the client reads as `IH`.
    pub(super) fn party_where(&mut self, world: &mut World) -> Reply {
        let Some(me) = self.party_me() else {
            return Reply::default();
        };
        let list: Vec<String> = group_places(world, me.conn)
            .into_iter()
            .map(|(_, id, map)| {
                let (x, y) = map_xy(world, map);
                let name = world.characters.get(id).map(|c| c.name.clone()).unwrap_or_default();
                format!("{x};{y};{map};2;{};{name}", id.0)
            })
            .collect();
        if list.is_empty() {
            return Reply::default();
        }
        Reply { messages: vec![ServerMessage::PhoenixList(list.join("|"))], close: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::console_admin::tests::{pair, received, said};

    /// Bow (1) and Belle (2) in a group; Belle's receiver is emptied.
    fn grouped() -> (crate::session::test_support::Realm, Session, Session, std::sync::mpsc::Receiver<ServerMessage>) {
        let (mut realm, mut admin, mut other, rx) = pair(2);
        realm.handle(&mut admin, "PIBelle");
        realm.handle(&mut other, "PA");
        received(&rx);
        (realm, admin, other, rx)
    }

    #[test]
    fn pf_makes_a_member_follow_another_and_tells_the_followed_one() {
        let (mut realm, mut admin, _other, rx) = grouped();
        realm.presence.map_positions = crate::collectors::parse_map_positions("1001:5:-3:12\n").unwrap();
        let reply = realm.handle(&mut admin, "PF+2");
        assert_eq!(reply.messages, vec![ServerMessage::Compass(Some((5, -3))), ServerMessage::PartyFollowing(Some(2))]);
        assert_eq!(received(&rx), vec![ServerMessage::Info { code: "052".into(), params: Some("Bow".into()) }]);
        assert_eq!(realm.presence.parties.following(CharacterId(1)), Some(CharacterId(2)));
        let reply = realm.handle(&mut admin, "PF-2");
        assert_eq!(reply.messages, vec![ServerMessage::Compass(None), ServerMessage::PartyFollowing(None)]);
        assert_eq!(received(&rx), vec![ServerMessage::Info { code: "053".into(), params: Some("Bow".into()) }]);
        assert_eq!(realm.presence.parties.following(CharacterId(1)), None);
        assert!(realm.handle(&mut admin, "PF+9").messages.is_empty(), "a member that is not in the game");
    }

    #[test]
    fn pg_makes_the_whole_group_follow_a_member() {
        let (mut realm, mut admin, _other, rx) = grouped();
        let reply = realm.handle(&mut admin, "PG+1");
        assert_eq!(reply.messages, vec![ServerMessage::Info { code: "0178".into(), params: None }]);
        assert_eq!(received(&rx), vec![ServerMessage::Compass(Some((0, 0))), ServerMessage::PartyFollowing(Some(1)),]);
        assert_eq!(realm.presence.parties.following(CharacterId(2)), Some(CharacterId(1)));
        realm.handle(&mut admin, "PG-1");
        assert_eq!(realm.presence.parties.following(CharacterId(2)), None);
        assert!(received(&rx).contains(&ServerMessage::PartyFollowing(None)));
    }

    #[test]
    fn pw_lists_where_the_members_are() {
        let (mut realm, mut admin, _other, _rx) = grouped();
        realm.presence.map_positions = crate::collectors::parse_map_positions("1001:5:-3:12\n").unwrap();
        let reply = realm.handle(&mut admin, "PW");
        let [ServerMessage::PhoenixList(list)] = &reply.messages[..] else { panic!("one IH: {reply:?}") };
        let mut rows: Vec<&str> = list.split('|').collect();
        rows.sort_unstable();
        assert_eq!(rows, vec!["5;-3;1001;2;1;Bow", "5;-3;1001;2;2;Belle"]);
    }

    #[test]
    fn the_live_sheet_goes_to_the_group_when_the_life_changes() {
        let (mut realm, mut admin, _other, rx) = grouped();
        said(&mut realm, &mut admin, "LIFE 50 belle");
        let sent = received(&rx);
        let Some(ServerMessage::PartyMembers { joined: false, members }) =
            sent.iter().find(|m| matches!(m, ServerMessage::PartyMembers { .. }))
        else {
            panic!("a PM~: {sent:?}")
        };
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].fields[1], "Belle");
    }

    #[test]
    fn leaving_the_group_ends_the_following() {
        let (mut realm, mut admin, mut other, _rx) = grouped();
        realm.handle(&mut admin, "PF+2");
        realm.handle(&mut other, "PV");
        assert_eq!(realm.presence.parties.following(CharacterId(1)), None);
    }
}
