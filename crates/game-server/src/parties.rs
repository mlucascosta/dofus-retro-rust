//! Groups of players (party, spec 41 §4w): the invitations, the members and the leader. Pure state: the session reads
//! the characters and writes the messages; this file only keeps who is in which group and who invited whom. A group
//! holds at most `MAX_MEMBERS` players; a group left with one player is dissolved. Membership is by connection and
//! character, not by map, so a map change keeps the group; only a closed connection or an explicit leave takes a player
//! out.

use crate::presence::ConnId;
use crate::trades::Player;
use retro_protocol::ids::CharacterId;
use retro_protocol::ServerMessage;

/// Most players in a group.
pub const MAX_MEMBERS: usize = 8;

/// A group: its leader (by character) and its members, the leader first when it was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub leader: CharacterId,
    pub members: Vec<Player>,
    /// The member the others follow (`.master`); `None` while the group has no master.
    pub master: Option<CharacterId>,
}

/// What a follower of a master keeps (`.pass`, `.interval`): whether it passes its turns, and the seconds it waits
/// before it does what the master did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowerOption {
    pub pass: bool,
    pub seconds: u8,
}

/// The shortest and the longest wait of a follower, in seconds.
pub const MIN_INTERVAL: u8 = 1;
pub const MAX_INTERVAL: u8 = 29;

/// An invitation waiting for an answer: `from` asked `to` to join.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invite {
    pub from: Player,
    pub to: Player,
}

/// Why an invitation or its acceptance is refused. `Unknown` is the code the protocol gives for a name that is not in
/// the game (for asking oneself); `Busy` for a player already in a group or invited; `Full` for a full group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Unknown,
    Busy,
    Full,
    NoInvite,
}

impl Refusal {
    /// The code of `PIE<code>`; `NoInvite` has none (nothing is sent for it).
    pub fn code(self) -> Option<&'static str> {
        match self {
            Refusal::Unknown => Some("n"),
            Refusal::Busy => Some("a"),
            Refusal::Full => Some("f"),
            Refusal::NoInvite => None,
        }
    }
}

/// An invitation accepted: the group now has `members` (`newcomer` among them); `created` when the group was made by
/// this acceptance (the inviter was alone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    pub created: bool,
    pub leader: CharacterId,
    pub members: Vec<Player>,
    pub newcomer: Player,
}

/// A player out of its group: who, the others still in it, the new leader when the leader left, whether the group
/// ended with this (one player left), and who took the player out (the leader, for `PV<leader>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    pub conn: ConnId,
    pub gone: CharacterId,
    pub remaining: Vec<Player>,
    pub new_leader: Option<CharacterId>,
    pub dissolved: bool,
    pub taken_by: Option<CharacterId>,
}

/// The groups of the server and the invitations waiting.
#[derive(Debug, Default)]
pub struct Parties {
    groups: Vec<Group>,
    invites: Vec<Invite>,
    /// Who follows whom (`PF`, `PG`): follower character → followed character.
    follows: std::collections::BTreeMap<i64, i64>,
    /// What each follower of a master keeps, by character.
    options: std::collections::BTreeMap<i64, FollowerOption>,
}

impl Parties {
    fn group_index(&self, conn: ConnId) -> Option<usize> {
        self.groups.iter().position(|g| g.members.iter().any(|m| m.conn == conn))
    }

    /// The group of `conn`, None when it is in none.
    pub fn group(&self, conn: ConnId) -> Option<&Group> {
        self.group_index(conn).map(|k| &self.groups[k])
    }

    /// The connections of the group of `conn` (itself included); empty when it is in no group.
    pub fn group_conns(&self, conn: ConnId) -> Vec<ConnId> {
        self.group(conn).map(|g| g.members.iter().map(|m| m.conn).collect()).unwrap_or_default()
    }

    /// `from` invites `to`. Refused as `Unknown` when they are the same connection; as `Busy` when `to` is in a group or
    /// already invited (either way); as `Full` when the group of `from` has `MAX_MEMBERS` players.
    pub fn invite(&mut self, from: Player, to: Player) -> Result<(), Refusal> {
        if from.conn == to.conn {
            return Err(Refusal::Unknown);
        }
        if self.group(to.conn).is_some() || self.invites.iter().any(|i| i.to.conn == to.conn || i.from.conn == to.conn)
        {
            return Err(Refusal::Busy);
        }
        if self.group(from.conn).is_some_and(|g| g.members.len() >= MAX_MEMBERS) {
            return Err(Refusal::Full);
        }
        self.invites.push(Invite { from, to });
        Ok(())
    }

    /// `conn` accepts the invitation it got. The invitation ends either way. Joins the group of the inviter, or makes
    /// one of the two; `Full` when that group has filled meanwhile.
    pub fn accept(&mut self, conn: ConnId) -> Result<Joined, Refusal> {
        let k = self.invites.iter().position(|i| i.to.conn == conn).ok_or(Refusal::NoInvite)?;
        let invite = self.invites.remove(k);
        self.join(invite.from, invite.to)
    }

    /// `newcomer` enters the group of `host`, or the two make one with `host` as leader (no invitation: `.groupe`).
    /// `Busy` when the newcomer is in a group already; `Full` when the group of `host` has filled.
    pub fn join(&mut self, host: Player, newcomer: Player) -> Result<Joined, Refusal> {
        if host.conn == newcomer.conn || self.group(newcomer.conn).is_some() {
            return Err(Refusal::Busy);
        }
        match self.group_index(host.conn) {
            Some(gi) => {
                let group = &mut self.groups[gi];
                if group.members.len() >= MAX_MEMBERS {
                    return Err(Refusal::Full);
                }
                group.members.push(newcomer);
                Ok(Joined { created: false, leader: group.leader, members: group.members.clone(), newcomer })
            }
            None => {
                let group = Group { leader: host.character, members: vec![host, newcomer], master: None };
                let joined = Joined { created: true, leader: group.leader, members: group.members.clone(), newcomer };
                self.groups.push(group);
                Ok(joined)
            }
        }
    }

    /// Gives the lead of the group of `conn` to the member `to`; false when `conn` is in no group or `to` is no member.
    pub fn set_leader(&mut self, conn: ConnId, to: CharacterId) -> bool {
        let Some(gi) = self.group_index(conn) else { return false };
        if !self.groups[gi].members.iter().any(|p| p.character == to) {
            return false;
        }
        self.groups[gi].leader = to;
        true
    }

    /// The master of the group of `conn`.
    pub fn master(&self, conn: ConnId) -> Option<CharacterId> {
        self.group(conn)?.master
    }

    /// Sets (or, with `None`, clears) the master of the group of `conn`; false when it is in no group or the master is not
    /// a member. The options of the followers start again.
    pub fn set_master(&mut self, conn: ConnId, master: Option<CharacterId>) -> bool {
        let Some(gi) = self.group_index(conn) else { return false };
        if master.is_some_and(|m| !self.groups[gi].members.iter().any(|p| p.character == m)) {
            return false;
        }
        self.groups[gi].master = master;
        for member in &self.groups[gi].members {
            self.options.remove(&member.character.0);
        }
        true
    }

    /// The option of a follower: the default is not to pass and to wait one second.
    pub fn option(&self, character: CharacterId) -> FollowerOption {
        self.options.get(&character.0).copied().unwrap_or(FollowerOption { pass: false, seconds: MIN_INTERVAL })
    }

    /// `.pass`: turns the passing of the turns of the follower on or off; returns the new state.
    pub fn toggle_pass(&mut self, character: CharacterId) -> bool {
        let mut option = self.option(character);
        option.pass = !option.pass;
        self.options.insert(character.0, option);
        option.pass
    }

    /// `.interval`: sets the wait of the follower in seconds (kept between `MIN_INTERVAL` and `MAX_INTERVAL`); false
    /// when another member of its group has already set that wait.
    pub fn set_interval(&mut self, conn: ConnId, character: CharacterId, seconds: u8) -> bool {
        let seconds = seconds.clamp(MIN_INTERVAL, MAX_INTERVAL);
        let taken = self.group(conn).is_some_and(|g| {
            g.members.iter().any(|m| {
                m.character != character && self.options.get(&m.character.0).is_some_and(|o| o.seconds == seconds)
            })
        });
        if taken {
            return false;
        }
        let mut option = self.option(character);
        option.seconds = seconds;
        self.options.insert(character.0, option);
        true
    }

    /// The connection that invited `conn`, while its answer is awaited.
    pub fn inviter_of(&self, conn: ConnId) -> Option<ConnId> {
        self.invites.iter().find(|i| i.to.conn == conn).map(|i| i.from.conn)
    }

    /// The invitation of `conn` is refused (it got it) or cancelled (it made it). Returns the other side, to be told.
    pub fn refuse(&mut self, conn: ConnId) -> Option<ConnId> {
        let k = self.invites.iter().position(|i| i.to.conn == conn || i.from.conn == conn)?;
        let invite = self.invites.remove(k);
        Some(if invite.to.conn == conn { invite.from.conn } else { invite.to.conn })
    }

    /// Takes out every invitation of `conn` (it closed). Returns the other sides, to be told.
    pub fn drop_invites(&mut self, conn: ConnId) -> Vec<ConnId> {
        let mut others = Vec::new();
        self.invites.retain(|i| {
            let involved = i.from.conn == conn || i.to.conn == conn;
            if involved {
                others.push(if i.from.conn == conn { i.to.conn } else { i.from.conn });
            }
            !involved
        });
        others
    }

    /// `follower` follows `target` (`PF+`); the follower follows one member at a time.
    pub fn follow(&mut self, follower: CharacterId, target: CharacterId) {
        self.follows.insert(follower.0, target.0);
    }

    /// `follower` follows no one; true when it did.
    pub fn unfollow(&mut self, follower: CharacterId) -> bool {
        self.follows.remove(&follower.0).is_some()
    }

    /// Who `follower` follows.
    pub fn following(&self, follower: CharacterId) -> Option<CharacterId> {
        self.follows.get(&follower.0).map(|t| CharacterId(*t))
    }

    /// `conn` leaves its group (`PV`).
    pub fn leave(&mut self, conn: ConnId) -> Option<Departure> {
        self.depart(conn, None)
    }

    /// The leader `by` takes `character` out of its group (`PV<character>`). Only the leader can; None otherwise.
    pub fn expel(&mut self, by: ConnId, character: CharacterId) -> Option<Departure> {
        let group = self.group(by)?;
        let me = group.members.iter().find(|m| m.conn == by)?;
        if group.leader != me.character {
            return None;
        }
        let target = group.members.iter().find(|m| m.character == character)?.conn;
        let leader = group.leader;
        self.depart(target, Some(leader))
    }

    fn depart(&mut self, conn: ConnId, taken_by: Option<CharacterId>) -> Option<Departure> {
        let gi = self.group_index(conn)?;
        let group = &mut self.groups[gi];
        let k = group.members.iter().position(|m| m.conn == conn)?;
        let gone = group.members.remove(k);
        self.follows.retain(|f, t| *f != gone.character.0 && *t != gone.character.0);
        let mut new_leader = None;
        if gone.character == group.leader && !group.members.is_empty() {
            group.leader = group.members[0].character;
            new_leader = Some(group.leader);
        }
        if group.master == Some(gone.character) {
            group.master = None;
        }
        self.options.remove(&gone.character.0);
        let dissolved = group.members.len() <= 1;
        let remaining = group.members.clone();
        if dissolved {
            self.groups.remove(gi);
        }
        Some(Departure {
            conn,
            gone: gone.character,
            remaining,
            new_leader: if dissolved { None } else { new_leader },
            dissolved,
            taken_by,
        })
    }
}

/// The messages a departure makes, each to the connection that gets it. The one who left (or was taken out) gets
/// `PV` (with the leader's id when it was taken out); the others get `PM-<who>` and the new leader's `PL`; a group left
/// with one player ends for that one with `PV`.
pub fn departure_messages(departure: &Departure) -> Vec<(ConnId, ServerMessage)> {
    let taken = departure.taken_by.map_or(String::new(), |c| c.0.to_string());
    let mut out = vec![(departure.conn, ServerMessage::PartyLeft(taken))];
    if departure.dissolved {
        out.extend(departure.remaining.iter().map(|m| (m.conn, ServerMessage::PartyLeft(String::new()))));
        return out;
    }
    for m in &departure.remaining {
        out.push((m.conn, ServerMessage::PartyMemberLeft(departure.gone.0)));
        if let Some(leader) = departure.new_leader {
            out.push((m.conn, ServerMessage::PartyLeader(leader.0)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(conn: ConnId, character: i64) -> Player {
        Player { conn, character: CharacterId(character) }
    }

    fn group_of_two(p: &mut Parties) {
        p.invite(player(1, 1), player(2, 2)).unwrap();
        p.accept(2).unwrap();
    }

    #[test]
    fn an_accepted_invitation_makes_the_group_with_the_inviter_as_leader() {
        let mut p = Parties::default();
        p.invite(player(1, 1), player(2, 2)).unwrap();
        let joined = p.accept(2).unwrap();
        assert!(joined.created);
        assert_eq!(joined.leader, CharacterId(1));
        assert_eq!(joined.members, vec![player(1, 1), player(2, 2)]);
        assert_eq!(p.group_conns(2), vec![1, 2]);
    }

    #[test]
    fn a_third_one_joins_the_group_and_a_full_group_refuses() {
        let mut p = Parties::default();
        group_of_two(&mut p);
        p.invite(player(1, 1), player(3, 3)).unwrap();
        let joined = p.accept(3).unwrap();
        assert!(!joined.created);
        assert_eq!(joined.members.len(), 3);
        for c in 4..=8 {
            p.invite(player(1, 1), player(c, c as i64)).unwrap();
            p.accept(c).unwrap();
        }
        assert_eq!(p.group(1).unwrap().members.len(), MAX_MEMBERS);
        assert_eq!(p.invite(player(1, 1), player(9, 9)), Err(Refusal::Full));
    }

    #[test]
    fn a_player_in_a_group_or_already_invited_is_busy_and_asking_oneself_is_unknown() {
        let mut p = Parties::default();
        group_of_two(&mut p);
        assert_eq!(p.invite(player(3, 3), player(2, 2)), Err(Refusal::Busy));
        p.invite(player(3, 3), player(4, 4)).unwrap();
        assert_eq!(p.invite(player(5, 5), player(4, 4)), Err(Refusal::Busy));
        assert_eq!(p.invite(player(3, 3), player(3, 3)), Err(Refusal::Unknown));
    }

    #[test]
    fn a_refused_or_cancelled_invitation_tells_the_other_side_and_frees_both() {
        let mut p = Parties::default();
        p.invite(player(1, 1), player(2, 2)).unwrap();
        assert_eq!(p.refuse(2), Some(1));
        assert_eq!(p.accept(2), Err(Refusal::NoInvite));
        p.invite(player(1, 1), player(2, 2)).unwrap();
        assert_eq!(p.refuse(1), Some(2), "the inviter cancels with the same answer");
        p.invite(player(1, 1), player(2, 2)).unwrap();
    }

    #[test]
    fn only_the_leader_expels_and_a_leaver_hands_the_lead_over() {
        let mut p = Parties::default();
        group_of_two(&mut p);
        p.invite(player(1, 1), player(3, 3)).unwrap();
        p.accept(3).unwrap();
        assert!(p.expel(2, CharacterId(3)).is_none(), "a member is not the leader");
        let out = p.expel(1, CharacterId(3)).unwrap();
        assert_eq!((out.conn, out.taken_by), (3, Some(CharacterId(1))));
        assert!(!out.dissolved);
        let left = p.leave(1).unwrap();
        assert_eq!(left.new_leader, None, "one player left: the group ends");
        assert!(left.dissolved);
        assert!(p.group(2).is_none(), "the one left is in no group");
    }

    #[test]
    fn a_leader_who_leaves_a_bigger_group_passes_the_lead_on() {
        let mut p = Parties::default();
        group_of_two(&mut p);
        p.invite(player(1, 1), player(3, 3)).unwrap();
        p.accept(3).unwrap();
        p.invite(player(1, 1), player(4, 4)).unwrap();
        p.accept(4).unwrap();
        let out = p.leave(1).unwrap();
        assert_eq!(out.new_leader, Some(CharacterId(2)));
        assert!(!out.dissolved);
        let msgs = departure_messages(&out);
        assert!(msgs.contains(&(1, ServerMessage::PartyLeft(String::new()))));
        assert!(msgs.contains(&(3, ServerMessage::PartyLeader(2))));
        assert!(msgs.contains(&(4, ServerMessage::PartyMemberLeft(1))));
    }

    #[test]
    fn a_closed_connection_leaves_its_group_and_its_invitations() {
        let mut p = Parties::default();
        group_of_two(&mut p);
        p.invite(player(1, 1), player(3, 3)).unwrap();
        assert_eq!(p.drop_invites(1), vec![3]);
        let out = p.leave(2).unwrap();
        assert!(out.dissolved && out.remaining.iter().all(|m| m.conn == 1));
        assert!(p.group_conns(1).is_empty());
    }

    #[test]
    fn join_makes_a_group_without_an_invitation_and_the_master_and_options_follow_the_members() {
        let mut p = Parties::default();
        let joined = p.join(player(1, 1), player(2, 2)).unwrap();
        assert!(joined.created && joined.leader == CharacterId(1));
        assert_eq!(p.join(player(3, 3), player(2, 2)), Err(Refusal::Busy), "already in a group");
        assert!(p.set_master(1, Some(CharacterId(1))));
        assert!(!p.set_master(1, Some(CharacterId(9))), "not a member");
        assert_eq!(p.master(2), Some(CharacterId(1)));
        assert!(p.toggle_pass(CharacterId(2)) && !p.toggle_pass(CharacterId(2)));
        assert!(p.set_interval(2, CharacterId(2), 40) && p.option(CharacterId(2)).seconds == MAX_INTERVAL);
        p.join(player(1, 1), player(3, 3)).unwrap();
        assert!(!p.set_interval(3, CharacterId(3), 29), "another member has it");
        assert!(p.set_leader(1, CharacterId(2)) && p.group(1).unwrap().leader == CharacterId(2));
        assert!(p.leave(1).is_some() && p.master(2).is_none(), "the master leaving ends the mode");
    }
}
