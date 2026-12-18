//! Guilds (spec 53): creating one, the panels, the invitations, leaving and kicking, ranks and rights, the boosts, and
//! the experience the members give.

use super::*;
use crate::guilds::{self, CreateRefusal};

/// Seconds since the epoch (the clock of the last connections of the members).
fn unix_secs() -> u64 {
    u64::try_from(super::pet::unix_ms() / 1000).unwrap_or(0)
}

/// `gS` for a member: the guild's name, its emblem in four fields and the rights in base 36.
fn joined_message(guild: &guilds::Guild, rights: u32) -> ServerMessage {
    ServerMessage::GuildJoined {
        name: guild.name.clone(),
        rest: format!("{}|{}", guild.emblem.replace(',', "|"), guilds::to_base36(u64::from(rights))),
    }
}

impl Session {
    fn guild_me(&self) -> Option<CharacterId> {
        self.place?;
        self.selected
    }

    /// Busy with something else (a fight, a dialog, a shop, the bank or a workshop).
    fn guild_busy(&self) -> bool {
        self.fight.is_some() || self.talk.is_some() || self.shop.is_some() || self.bank || self.craft.is_some()
    }

    fn guild_reply(messages: Vec<ServerMessage>) -> Reply {
        Reply { messages, close: false }
    }

    /// `gS` for the character when it is in a guild, to be sent when it enters the game.
    pub(super) fn guild_welcome(&self, world: &World) -> Vec<ServerMessage> {
        let Some((guild, member)) = self.selected.and_then(|me| world.presence.guilds.member(me)) else {
            return Vec::new();
        };
        vec![joined_message(guild, member.rights)]
    }

    /// The connection closed: the last connection of the member is now (the panel counts the hours from it).
    pub(super) fn guild_seen(&mut self, world: &mut World) {
        let Some(me) = self.selected else {
            return;
        };
        let Some(member) = world.presence.guilds.of_mut(me).and_then(|g| g.members.get_mut(&me)) else {
            return;
        };
        member.last_seen = unix_secs();
        crate::persist::save_guilds(world);
    }

    /// The dialog answer that opens the creation panel (spec 53 §6.1): `gCEa` for a character with a guild, nothing
    /// without the guildalogema; otherwise `gn`, the item spent and its notice.
    pub(super) fn guild_panel_open(&mut self, world: &mut World) -> Vec<ServerMessage> {
        let Some(me) = self.guild_me() else {
            return Vec::new();
        };
        if self.guild_busy() {
            return Vec::new();
        }
        if world.presence.guilds.of(me).is_some() {
            return vec![ServerMessage::GuildCreateAnswer(CreateRefusal::HasGuild.code().into())];
        }
        let Some(owner) = world.characters.get(me).map(|c| c.name.clone()) else {
            return Vec::new();
        };
        if !world.inventories.of(&owner).iter().any(|i| i.model == guilds::GUILDALOGEM && i.quantity >= 1) {
            return Vec::new();
        }
        let mut messages = vec![ServerMessage::GuildPanelOpen];
        messages.extend(self.dialog_items(guilds::GUILDALOGEM, -1, world));
        messages
            .push(ServerMessage::Info { code: "022".to_owned(), params: Some(format!("-1~{}", guilds::GUILDALOGEM)) });
        crate::persist::save(world);
        messages
    }

    /// `gC`: makes a guild (spec 53 §1.3).
    pub(super) fn guild_create(&mut self, emblem: [u32; 4], name: &str, world: &mut World) -> Reply {
        let Some(me) = self.guild_me() else {
            return Reply::default();
        };
        let answer = |code: &str| Self::guild_reply(vec![ServerMessage::GuildCreateAnswer(code.into())]);
        if world.presence.guilds.of(me).is_some() {
            return answer(CreateRefusal::HasGuild.code());
        }
        if self.guild_busy() {
            return Reply::default();
        }
        if let Err(refusal) = world.presence.guilds.check(me, name, emblem) {
            return answer(refusal.code());
        }
        let Some(owner) = world.characters.get(me).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let mut messages = Vec::new();
        if self.place.is_some_and(|(map, _)| map == guilds::TEMPLE_MAP) {
            let has = world.inventories.of(&owner).iter().any(|i| i.model == guilds::GUILDALOGEM && i.quantity >= 1);
            if !has {
                return Self::guild_reply(vec![ServerMessage::Info { code: "14".to_owned(), params: None }]);
            }
            messages.extend(self.dialog_items(guilds::GUILDALOGEM, -1, world));
        }
        let Ok(id) = world.presence.guilds.create(me, name, emblem, unix_secs()) else {
            return Reply::default();
        };
        if let Some(guild) = world.presence.guilds.get(id) {
            messages.push(joined_message(guild, guilds::LEADER));
        }
        messages.push(ServerMessage::GuildCreateAnswer("K".into()));
        messages.push(ServerMessage::GuildPanelClose);
        crate::persist::save(world);
        crate::persist::save_guilds(world);
        Self::guild_reply(messages)
    }

    /// `gI<what>`: the guild in general (`G`), the members (`M`), the boosts (`B`). The others (the paddocks, the
    /// houses, the collectors) are not answered yet.
    pub(super) fn guild_info(&mut self, what: char, world: &mut World) -> Reply {
        let Some(me) = self.guild_me() else {
            return Reply::default();
        };
        let Some((guild, _)) = world.presence.guilds.member(me) else {
            return Reply::default();
        };
        let message = match what {
            'G' => ServerMessage::GuildGeneral {
                valid: guild.has_enough_members(),
                level: guild.level,
                experience: (
                    guilds::floor_xp(world.levels, guild.level) as i64,
                    guild.xp as i64,
                    guilds::ceiling_xp(world.levels, guild.level) as i64,
                ),
            },
            'M' => {
                let rows = world.presence.guilds.members_panel(guild.id, unix_secs(), |id| {
                    let c = world.characters.get(id)?;
                    Some((c.name.clone(), c.level, figure(c).0, world.presence.is_playing(id)))
                });
                ServerMessage::GuildMembers(rows)
            }
            'B' => ServerMessage::GuildBoosts(guild.boost_panel(world.presence.collectors.count_of(guild.id))),
            'T' => match super::collector::collector_panel(world, guild.id) {
                Some(panel) => panel,
                None => return Reply::default(),
            },
            'H' => ServerMessage::GuildHouses(super::house::guild_house_list(world, guild.id)),
            'E' => {
                // the paddocks of this guild (spec 53 §2.4): `+<map>;<mounts>;<capacity>|...`, or `null`
                let guild_id = guild.id;
                let mounts = world.inventories.mounts();
                let mut entries = Vec::new();
                for (map, paddock) in world.paddocks.iter() {
                    if mounts.park(map).and_then(|p| p.guild) == Some(guild_id) {
                        entries.push(format!("{};{};{}", map, mounts.in_park(map), paddock.size));
                    }
                }
                if entries.is_empty() {
                    ServerMessage::GuildPaddocks("null".into())
                } else {
                    ServerMessage::GuildPaddocks(format!("+{}", entries.join("|")))
                }
            }
            _ => return Reply::default(),
        };
        Self::guild_reply(vec![message])
    }

    /// `gJR<name>`: invites a character to the guild (spec 53 §1.5).
    pub(super) fn guild_invite(&mut self, name: &str, world: &mut World) -> Reply {
        let Some(me) = self.guild_me() else {
            return Reply::default();
        };
        let refuse = |code: &str| Self::guild_reply(vec![ServerMessage::GuildInviteRefused(code.into())]);
        let Some((conn, other, other_name)) = world.presence.find_playing(name) else {
            return refuse("u");
        };
        let Some((guild, member)) = world.presence.guilds.member(me) else {
            return refuse("u");
        };
        if world.presence.fight_conn(other.0).is_some() {
            return refuse("o");
        }
        if world.presence.guilds.of(other).is_some() {
            return refuse("a");
        }
        if !member.can(guilds::INVITE) {
            return refuse("d");
        }
        if guild.members.len() >= guild.member_limit() {
            let params = Some(guild.member_limit().to_string());
            return Self::guild_reply(vec![ServerMessage::Info { code: "155".to_owned(), params }]);
        }
        let guild_name = guild.name.clone();
        let Some(my_name) = world.characters.get(me).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        world.presence.guilds.invite(me, other);
        world.presence.send_to(conn, ServerMessage::GuildInvited { inviter: me.0, name: my_name, guild: guild_name });
        let _ = other_name;
        Self::guild_reply(vec![ServerMessage::GuildInviteSent(name.to_owned())])
    }

    /// `gJK<id>` / `gJE<id>`: accepts or refuses the invitation of that character.
    pub(super) fn guild_answer(&mut self, accept: bool, inviter: i64, world: &mut World) -> Reply {
        let Some(me) = self.guild_me() else {
            return Reply::default();
        };
        if world.presence.guilds.inviter_of(me) != Some(CharacterId(inviter)) {
            return Reply::default();
        }
        let inviter = CharacterId(inviter);
        world.presence.guilds.clear_invite(me);
        if !accept {
            world.presence.send_to_player(inviter, ServerMessage::GuildInviteRefused("c".into()));
            return Reply::default();
        }
        let Some(guild_id) = world.presence.guilds.of(inviter).map(|g| g.id) else {
            return Reply::default();
        };
        if world.presence.guilds.of(me).is_some() {
            return Reply::default();
        }
        let Some(my_name) = world.characters.get(me).map(|c| c.name.clone()) else {
            return Reply::default();
        };
        let Some(guild) = world.presence.guilds.get_mut(guild_id) else {
            return Reply::default();
        };
        guild.add_member(me, unix_secs());
        let joined = joined_message(guild, 0);
        crate::persist::save_guilds(world);
        world.presence.send_to_player(inviter, ServerMessage::GuildInviteAccepted(format!("a{my_name}")));
        Self::guild_reply(vec![joined, ServerMessage::GuildInviteAccepted("j".into())])
    }

    /// `gK<name>`: takes a member out of the guild, or leaves it when the name is the character's own (spec 53 §1.6).
    pub(super) fn guild_kick(&mut self, name: &str, world: &mut World) -> Reply {
        let Some(me) = self.guild_me() else {
            return Reply::default();
        };
        let Some((guild, mine)) = world.presence.guilds.member(me) else {
            return Reply::default();
        };
        let Some(target) = world.characters.named(name).map(|c| c.id) else {
            return Reply::default();
        };
        let refuse = |code: &str| Self::guild_reply(vec![ServerMessage::GuildKickRefused(code.into())]);
        let Some(their_guild) = world.presence.guilds.of(target).map(|g| g.id) else {
            return Reply::default();
        };
        if their_guild != guild.id {
            return refuse("a");
        }
        if !mine.can(guilds::BAN) && target != me {
            return refuse("d");
        }
        let my_name = world.characters.get(me).map(|c| c.name.clone()).unwrap_or_default();
        if target != me {
            if guild.members.get(&target).is_some_and(|m| m.rank == guilds::RANK_LEADER) {
                return Reply::default();
            }
            let gone = world.presence.guilds.remove_member(target).is_some();
            super::house::guild_house_left(world, target, their_guild, gone);
            crate::persist::save_guilds(world);
            world
                .presence
                .send_to_player(target, ServerMessage::GuildKicked { by: my_name.clone(), who: String::new() });
            return Self::guild_reply(vec![ServerMessage::GuildKicked { by: my_name, who: name.to_owned() }]);
        }
        if mine.rank == guilds::RANK_LEADER && guild.members.len() > 1 {
            return Reply::default();
        }
        let guild_id = guild.id;
        let left = world.presence.guilds.remove_member(me);
        super::house::guild_house_left(world, me, guild_id, left.is_some());
        if let Some(gone) = left {
            super::collector::collectors_of_a_gone_guild(world, gone);
        }
        crate::persist::save_guilds(world);
        Self::guild_reply(vec![ServerMessage::GuildKicked { by: name.to_owned(), who: name.to_owned() }])
    }

    /// `gP`: changes the rank, the share of the experience and the rights of a member (spec 53 §1.7).
    pub(super) fn guild_promote(
        &mut self,
        member: i64,
        rank: i32,
        share: i32,
        rights: i32,
        world: &mut World,
    ) -> Reply {
        let Some(me) = self.guild_me() else {
            return Reply::default();
        };
        if !(-128..=127).contains(&share) {
            return Reply::default();
        }
        let Some(mine) = world.presence.guilds.of(me).map(|g| g.id) else {
            return Reply::default();
        };
        let target = CharacterId(member);
        match world.presence.guilds.of(target).map(|g| g.id) {
            None => return Reply::default(),
            Some(id) if id != mine => {
                return Self::guild_reply(vec![ServerMessage::GuildKickRefused("a".into())]);
            }
            Some(_) => {}
        }
        let Some(guild) = world.presence.guilds.get_mut(mine) else {
            return Reply::default();
        };
        guild.promote(me, target, rank, share, rights);
        let mut messages = Vec::new();
        let for_me = guild.members.get(&me).map(|m| joined_message(guild, m.rights));
        messages.extend(for_me);
        if target != me {
            if let Some(message) = guild.members.get(&target).map(|m| joined_message(guild, m.rights)) {
                world.presence.send_to_player(target, message);
            }
        }
        crate::persist::save_guilds(world);
        Self::guild_reply(messages)
    }

    /// `gB<what>` and `gb<spell>`: spends boost points (spec 53 §2.3); the panel is sent again.
    pub(super) fn guild_boost(&mut self, what: Result<char, u32>, world: &mut World) -> Reply {
        let Some(me) = self.guild_me() else {
            return Reply::default();
        };
        let Some(guild) = world.presence.guilds.of_mut(me) else {
            return Reply::default();
        };
        if !guild.members.get(&me).is_some_and(|m| m.can(guilds::BOOST)) {
            return Reply::default();
        }
        let spent = match what {
            Ok(stat) => guild.boost(stat),
            Err(spell) => guild.boost_spell(spell),
        };
        if !spent {
            return Reply::default();
        }
        let panel = guild.boost_panel(world.presence.collectors.count_of(guild.id));
        crate::persist::save_guilds(world);
        Self::guild_reply(vec![ServerMessage::GuildBoosts(panel)])
    }
}

/// The fight gave `xp` to the character: the part it gives to its guild goes to the guild (which may go up a level) and
/// the character keeps the rest (spec 53 §2.1). Returns (given to the guild, left for the character); a character with
/// no guild keeps everything.
pub(super) fn guild_after_fight(world: &mut World, who: CharacterId, xp: u64) -> (u64, u64) {
    let Some(level) = world.characters.get(who).map(|c| c.level) else {
        return (0, xp);
    };
    let Some((guild, member)) = world.presence.guilds.member(who) else {
        return (0, xp);
    };
    let (given, left) = guilds::share_xp(xp, level, guild.level, member.share);
    if given == 0 {
        return (0, left);
    }
    let id = guild.id;
    let levels = world.levels;
    if let Some(guild) = world.presence.guilds.get_mut(id) {
        guild.add_xp(given, levels);
        if let Some(member) = guild.members.get_mut(&who) {
            member.given += given;
        }
    }
    crate::persist::save_guilds(world);
    (given, left)
}

/// `xp` goes to the guild of the character as experience it gave (spec 53 §5.4); returns what was given (0 without a guild).
pub(super) fn guild_gain(world: &mut World, who: CharacterId, xp: u64) -> u64 {
    let Some(id) = world.presence.guilds.of(who).map(|g| g.id) else {
        return 0;
    };
    let levels = world.levels;
    if let Some(guild) = world.presence.guilds.get_mut(id) {
        guild.add_xp(xp, levels);
        if let Some(member) = guild.members.get_mut(&who) {
            member.given += xp;
        }
    }
    crate::persist::save_guilds(world);
    xp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;
    use std::sync::mpsc::Receiver;

    fn heroes() -> (Realm, Session, Session, Session, Receiver<ServerMessage>, Receiver<ServerMessage>) {
        let (mut realm, _grid, _from, _group) = three_heroes();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let (tx3, rx3) = std::sync::mpsc::channel();
        realm.presence.open(3, tx3);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        let mut s3 = log_in_as(&mut realm, 3, 3);
        realm.handle(&mut s3, "GI");
        (realm, s1, s2, s3, rx2, rx3)
    }

    fn only(reply: Reply) -> ServerMessage {
        assert_eq!(reply.messages.len(), 1, "{reply:?}");
        reply.messages.into_iter().next().unwrap()
    }

    #[test]
    fn creating_a_guild_makes_the_leader_and_refuses_bad_names_emblems_and_a_second_guild() {
        let (mut realm, mut s1, mut s2, ..) = heroes();
        let bad = realm.handle(&mut s1, "gC9|7|12|0|Admin dos Blocos");
        assert_eq!(only(bad), ServerMessage::GuildCreateAnswer("Ean".into()));
        let made = realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho").messages;
        assert_eq!(
            made,
            vec![
                ServerMessage::GuildJoined { name: "Bloco Velho".into(), rest: "9|7|c|0|1".into() },
                ServerMessage::GuildCreateAnswer("K".into()),
                ServerMessage::GuildPanelClose,
            ]
        );
        assert_eq!(only(realm.handle(&mut s1, "gC1|1|1|1|Outra")), ServerMessage::GuildCreateAnswer("Ea".into()));
        assert_eq!(
            only(realm.handle(&mut s2, "gC1|1|1|1|bloco velho")),
            ServerMessage::GuildCreateAnswer("Ean".into())
        );
        assert_eq!(only(realm.handle(&mut s2, "gC9|7|12|0|Outra")), ServerMessage::GuildCreateAnswer("Eae".into()));
    }

    #[test]
    fn in_the_temple_the_item_is_needed_and_spent() {
        let (mut realm, mut s1, ..) = heroes();
        s1.place = Some((guilds::TEMPLE_MAP, 100));
        let refused = realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        assert_eq!(only(refused), ServerMessage::Info { code: "14".into(), params: None });
        assert!(realm.presence.guilds.is_empty());
        realm.items = crate::items::ItemTable::parse("1575:10:1:1:40::\n").unwrap();
        realm.inventories.give("Bow", guilds::GUILDALOGEM, 1, "");
        let made = realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho").messages;
        assert!(made.contains(&ServerMessage::GuildCreateAnswer("K".into())), "{made:?}");
        assert!(realm.inventories.of("Bow").is_empty(), "the item is spent");
    }

    #[test]
    fn inviting_joining_and_the_panels_follow_the_rules() {
        let (mut realm, mut s1, mut s2, mut s3, rx2, rx3) = heroes();
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        assert_eq!(only(realm.handle(&mut s1, "gJRNinguem")), ServerMessage::GuildInviteRefused("u".into()));
        assert_eq!(only(realm.handle(&mut s2, "gJRBow")), ServerMessage::GuildInviteRefused("u".into()), "no guild");
        assert_eq!(only(realm.handle(&mut s1, "gJRBelle")), ServerMessage::GuildInviteSent("Belle".into()));
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert!(
            heard.contains(&ServerMessage::GuildInvited {
                inviter: 1,
                name: "Bow".into(),
                guild: "Bloco Velho".into()
            }),
            "{heard:?}"
        );
        // an answer for somebody else's invitation does nothing
        assert!(realm.handle(&mut s2, "gJK9").messages.is_empty());
        let joined = realm.handle(&mut s2, "gJK1").messages;
        assert_eq!(
            joined,
            vec![
                ServerMessage::GuildJoined { name: "Bloco Velho".into(), rest: "9|7|c|0|0".into() },
                ServerMessage::GuildInviteAccepted("j".into())
            ]
        );
        assert_eq!(realm.presence.guilds.of(CharacterId(2)).unwrap().members.len(), 2);
        // a guilded character cannot be invited; a new member has no right to invite
        assert_eq!(only(realm.handle(&mut s1, "gJRBelle")), ServerMessage::GuildInviteRefused("a".into()));
        assert_eq!(only(realm.handle(&mut s2, "gJRChris")), ServerMessage::GuildInviteRefused("d".into()));
        // a refusal tells the inviter
        realm.handle(&mut s1, "gJRChris");
        assert!(realm.handle(&mut s3, "gJE1").messages.is_empty());
        assert!(realm.presence.guilds.inviter_of(CharacterId(3)).is_none());
        assert!(rx3.try_iter().any(|m| matches!(m, ServerMessage::GuildInvited { .. })));
        // the panels
        let ServerMessage::GuildMembers(rows) = only(realm.handle(&mut s1, "gIM")) else { panic!() };
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name(), "Bow");
        let ServerMessage::GuildGeneral { valid, level, .. } = only(realm.handle(&mut s2, "gIG")) else { panic!() };
        assert_eq!((valid, level), (false, 1));
    }

    #[test]
    fn the_paddocks_of_the_guild_are_listed_over_g_ie() {
        let (mut realm, mut s1, mut s2, ..) = heroes();
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        realm.handle(&mut s1, "gJRBelle");
        realm.handle(&mut s2, "gJK1");
        let guild_id = realm.presence.guilds.of(CharacterId(1)).unwrap().id;
        realm.paddocks.insert(
            7411,
            crate::paddocks::Paddock {
                cell: 300,
                size: 20,
                base_price: 800000,
                mount_cell: 60,
                door: 70,
                object_cells: Vec::new(),
                most_objects: 5,
            },
        );
        realm.inventories.mounts_mut().park_mut(7411).guild = Some(guild_id);
        let ServerMessage::GuildPaddocks(text) = only(realm.handle(&mut s1, "gIE")) else { panic!() };
        assert_eq!(text, "+7411;0;20");
    }

    #[test]
    fn the_paddocks_of_the_guild_are_null_when_none() {
        let (mut realm, mut s1, ..) = heroes();
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let ServerMessage::GuildPaddocks(text) = only(realm.handle(&mut s1, "gIE")) else { panic!() };
        assert_eq!(text, "null");
    }

    #[test]
    fn kicking_needs_the_right_and_the_leader_leaves_only_alone() {
        let (mut realm, mut s1, mut s2, ..) = heroes();
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        realm.handle(&mut s1, "gJRBelle");
        realm.handle(&mut s2, "gJK1");
        assert_eq!(only(realm.handle(&mut s2, "gKBow")), ServerMessage::GuildKickRefused("d".into()));
        assert!(realm.handle(&mut s1, "gKBow").messages.is_empty(), "the leader stays while others are in");
        let out = realm.handle(&mut s1, "gKBelle").messages;
        assert_eq!(out, vec![ServerMessage::GuildKicked { by: "Bow".into(), who: "Belle".into() }]);
        assert!(realm.presence.guilds.of(CharacterId(2)).is_none());
        let alone = realm.handle(&mut s1, "gKBow").messages;
        assert_eq!(alone, vec![ServerMessage::GuildKicked { by: "Bow".into(), who: "Bow".into() }]);
        assert!(realm.presence.guilds.is_empty(), "a guild with nobody is gone");
    }

    #[test]
    fn a_member_leaves_and_a_kicked_one_hears_who_did_it() {
        let (mut realm, mut s1, mut s2, _s3, rx2, _rx3) = heroes();
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        realm.handle(&mut s1, "gJRBelle");
        realm.handle(&mut s2, "gJK1");
        rx2.try_iter().for_each(drop);
        realm.handle(&mut s1, "gKBelle");
        let heard: Vec<ServerMessage> = rx2.try_iter().collect();
        assert_eq!(heard, vec![ServerMessage::GuildKicked { by: "Bow".into(), who: String::new() }]);
        realm.handle(&mut s1, "gJRBelle");
        realm.handle(&mut s2, "gJK1");
        let left = realm.handle(&mut s2, "gKBelle").messages;
        assert_eq!(left, vec![ServerMessage::GuildKicked { by: "Belle".into(), who: "Belle".into() }]);
    }

    #[test]
    fn rights_and_the_share_are_changed_by_the_leader_and_the_member_hears_them() {
        let (mut realm, mut s1, mut s2, ..) = heroes();
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        realm.handle(&mut s1, "gJRBelle");
        realm.handle(&mut s2, "gJK1");
        // all rights but the leader's: 8 invite and 16 ban are 24, in base 36 "o"
        let mine = realm.handle(&mut s1, "gP2|3|40|24").messages;
        assert_eq!(mine, vec![ServerMessage::GuildJoined { name: "Bloco Velho".into(), rest: "9|7|c|0|1".into() }]);
        let member = &realm.presence.guilds.of(CharacterId(2)).unwrap().members[&CharacterId(2)];
        assert_eq!((member.rank, member.share, member.rights), (3, 40, 24));
        assert_eq!(only(realm.handle(&mut s2, "gJRChris")), ServerMessage::GuildInviteSent("Chris".into()));
        // a member cannot give itself more rights
        realm.handle(&mut s2, "gP2|1|90|29694");
        let member = &realm.presence.guilds.of(CharacterId(2)).unwrap().members[&CharacterId(2)];
        assert_eq!((member.rank, member.rights), (3, 24));
    }

    #[test]
    fn boosts_need_the_right_and_the_points_and_send_the_panel_again() {
        let (mut realm, mut s1, ..) = heroes();
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        assert!(realm.handle(&mut s1, "gBp").messages.is_empty(), "no points");
        realm.presence.guilds.of_mut(CharacterId(1)).unwrap().capital = 12;
        let ServerMessage::GuildBoosts(panel) = only(realm.handle(&mut s1, "gBo")) else { panic!() };
        assert!(panel.starts_with("0|0|100|1|1020|100|0|0|11|1010|451;0"), "{panel}");
        let ServerMessage::GuildBoosts(panel) = only(realm.handle(&mut s1, "gb452")) else { panic!() };
        assert!(panel.contains("|6|1010|451;0|452;1|"), "{panel}");
        assert!(realm.handle(&mut s1, "gb999").messages.is_empty());
        let ServerMessage::GuildBoosts(again) = only(realm.handle(&mut s1, "gIB")) else { panic!() };
        assert_eq!(again, panel);
    }

    #[test]
    fn a_guild_is_kept_in_the_store_and_comes_back() {
        let (characters, store) = crate::persist::testing::stored("conta:Bow:2:0:5:-1:-1:-1\n");
        let mut realm = Realm::new("");
        realm.characters = characters;
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let loaded = crate::persist::testing::reload(&store);
        assert_eq!(loaded.guilds.rows(), realm.presence.guilds.rows());
        assert_eq!(loaded.guilds.of(CharacterId(1)).unwrap().name, "Bloco Velho");
    }

    #[test]
    fn a_member_of_a_guild_hears_its_gs_when_it_enters_the_game() {
        let (mut realm, mut s1, ..) = heroes();
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        let mut again = Session::linked(SERVER, 1);
        let ticket = realm.ticket("conta", SERVER);
        realm.handle(&mut again, &format!("AT{ticket}"));
        realm.handle(&mut again, "AS1");
        let entry = realm.handle(&mut again, "GC1").messages;
        assert!(entry.contains(&ServerMessage::GuildJoined { name: "Bloco Velho".into(), rest: "9|7|c|0|1".into() }));
    }

    #[test]
    fn a_won_fight_gives_the_guild_the_part_the_member_chose_and_the_end_message_shows_it() {
        let (mut realm, grid, from, group) = three_heroes();
        let (tx1, _rx1) = std::sync::mpsc::channel();
        realm.presence.open(1, tx1);
        let (tx2, _rx2) = std::sync::mpsc::channel();
        realm.presence.open(2, tx2);
        let mut s1 = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s1, "GI");
        let mut s2 = log_in_as(&mut realm, 2, 2);
        realm.handle(&mut s2, "GI");
        // Bow makes a guild and gives half of what it wins; Belle has none
        realm.handle(&mut s1, "gC9|7|12|0|Bloco Velho");
        realm.handle(&mut s1, "gP1|-1|50|-1");
        realm.handle(&mut s1, &format!("GA001{}", walk_to(&grid, from, group)));
        realm.handle(&mut s1, "GKK1");
        realm.handle(&mut s2, "GA903;1");
        realm.handle(&mut s1, "GR1");
        realm.handle(&mut s2, "GR1");
        realm.handle(&mut s1, "Gt");
        let id = realm.fights.find_by_hero(1).expect("the fight");
        for f in realm.fights.get_mut(id).unwrap().fighters.iter_mut().filter(|f| f.team == 1) {
            f.life = 0;
        }
        let ended = realm.handle(&mut s2, "Gt").messages;
        let end = ending_of(&ended);
        let (bow, belle) = (&end.entries[0], &end.entries[1]);
        assert_eq!((bow.name.as_str(), belle.name.as_str()), ("Bow", "Belle"));
        let total = belle.xp_won;
        assert!(total > 1, "{end:?}");
        assert_eq!(bow.xp_won, total / 2, "half of what the fight gave is left for Bow (rounded down)");
        let guild = realm.presence.guilds.of(CharacterId(1)).unwrap();
        let (given, _) = guilds::share_xp(total as u64, 5, 1, 50);
        assert!(given > 0 || total < 20, "a tenth of the half, at most");
        assert_eq!(guild.xp, given, "the guild got what the member gave");
        assert_eq!(guild.members[&CharacterId(1)].given, given);
        let raw = ended
            .iter()
            .find_map(|m| match m {
                ServerMessage::FightEnded { raw, .. } => Some(raw.clone()),
                _ => None,
            })
            .expect("the end");
        let bow_line = raw.split('|').find(|l| l.contains(";Bow;")).expect("Bow's line");
        let fields: Vec<&str> = bow_line.split(';').collect();
        assert_eq!(fields[10], if given == 0 { String::new() } else { given.to_string() }, "{bow_line}");
    }

    /// Bow at the teacher, whose answer 9301 opens the guild creation panel.
    fn guild_dialog() -> (Realm, Session) {
        let (mut realm, s) = teaching();
        realm.dialogs = crate::dialogs::Dialogs::parse("N7004:9201\nQ9201::9301\nR9301:C\n").unwrap();
        realm.items = crate::items::ItemTable::parse("1575:20:1:1:0::\n").unwrap();
        (realm, s)
    }

    #[test]
    fn the_answer_that_opens_the_creation_panel_spends_the_guildalogema_and_sends_gn() {
        let (mut realm, mut s) = guild_dialog();
        // without the item nothing but the end of the dialog
        let none = answer_first(&mut realm, &mut s, 9301);
        assert!(!none.contains(&ServerMessage::GuildPanelOpen), "{none:?}");
        let (mut realm, mut s) = guild_dialog();
        realm.inventories.give("Bow", 1575, 2, "");
        let opened = answer_first(&mut realm, &mut s, 9301);
        assert!(opened.contains(&ServerMessage::GuildPanelOpen), "{opened:?}");
        assert!(opened.contains(&ServerMessage::Info { code: "022".into(), params: Some("-1~1575".into()) }));
        assert_eq!(realm.inventories.of("Bow").iter().find(|i| i.model == 1575).map(|i| i.quantity), Some(1));
        // with a guild: gCEa, and the item stays
        realm.handle(&mut s, "gC9|7|12|0|Bloco Velho");
        let (mut realm2, mut s2) = guild_dialog();
        realm2.inventories.give("Bow", 1575, 1, "");
        realm2.handle(&mut s2, "gC9|7|12|0|Bloco Velho");
        let refused = answer_first(&mut realm2, &mut s2, 9301);
        assert!(refused.contains(&ServerMessage::GuildCreateAnswer("Ea".into())), "{refused:?}");
        assert_eq!(realm2.inventories.of("Bow").iter().find(|i| i.model == 1575).map(|i| i.quantity), Some(1));
    }
}
