//! Guilds (spec 53 §1, §2): the members, their ranks and rights, the experience the members give and the points the
//! guild spends on its collector. Pure state: the session reads the characters and writes the messages; this file keeps
//! who is in which guild and what the guild has. It reads and writes the rows of the store.

use crate::experience::Levels;
use retro_protocol::ids::CharacterId;
use std::collections::{BTreeMap, HashMap};

/// The rights of a member, as bits (spec 53 §1.4). The leader has `LEADER` instead of the bits.
pub const BOOST: u32 = 2;
pub const RIGHTS: u32 = 4;
pub const INVITE: u32 = 8;
pub const BAN: u32 = 16;
pub const ALL_XP: u32 = 32;
pub const RANKS: u32 = 64;
pub const PLACE_COLLECTOR: u32 = 128;
pub const OWN_XP: u32 = 256;
pub const COLLECT: u32 = 512;
pub const USE_PADDOCKS: u32 = 4096;
pub const SET_PADDOCKS: u32 = 8192;
pub const OTHERS_MOUNTS: u32 = 16384;
/// The value of the rights of the leader: everything.
pub const LEADER: u32 = 1;
/// Every right a member may hold.
pub const ALL_RIGHTS: u32 = BOOST
    | RIGHTS
    | INVITE
    | BAN
    | ALL_XP
    | RANKS
    | PLACE_COLLECTOR
    | OWN_XP
    | COLLECT
    | USE_PADDOCKS
    | SET_PADDOCKS
    | OTHERS_MOUNTS;
/// The rights a leader leaves with when it gives the lead to someone else (all of them).
pub const DEPUTY_RIGHTS: u32 = ALL_RIGHTS;
/// The rank of the leader and of the one who held the lead before.
pub const RANK_LEADER: u32 = 1;
pub const RANK_DEPUTY: u32 = 2;

/// The characteristics of the collector and the spells it starts with (spec 53 §1.3).
pub const STAT_PROSPECTING: u32 = 176;
pub const STAT_PODS: u32 = 158;
pub const STAT_WISDOM: u32 = 124;
const FIRST_SPELL: u32 = 451;
const LAST_SPELL: u32 = 462;
/// The top level of a guild and the top level of a collector spell.
pub const MAX_LEVEL: u32 = 200;
pub const MAX_SPELL_LEVEL: u32 = 5;
/// The most the experience share of a member can be, in percent.
pub const MAX_SHARE: u32 = 90;
/// The model of the item that makes a guild, and the map of the temple where it is asked for.
pub const GUILDALOGEM: u32 = 1575;
pub const TEMPLE_MAP: u32 = 2196;
/// A guild with this many members has "enough" of them (the panel marks it).
pub const ENOUGH_MEMBERS: usize = 10;

/// One member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub rank: u32,
    pub share: u32,
    pub given: u64,
    pub rights: u32,
    /// Seconds since the epoch of the last connection.
    pub last_seen: u64,
}

impl Member {
    /// Whether the member may do what the right `bit` allows: the leader may do everything.
    pub fn can(&self, bit: u32) -> bool {
        self.rights == LEADER || self.rights & bit != 0
    }
}

/// A guild.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guild {
    pub id: u32,
    pub name: String,
    pub emblem: String,
    pub level: u32,
    pub xp: u64,
    pub capital: u32,
    pub collectors: u32,
    pub spells: BTreeMap<u32, u32>,
    pub stats: BTreeMap<u32, u32>,
    pub created: u64,
    pub members: BTreeMap<CharacterId, Member>,
}

/// Why a guild is not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateRefusal {
    /// The character is in a guild already (`Ea`).
    HasGuild,
    /// The name is refused (`Ean`).
    Name,
    /// The emblem is used by another guild (`Eae`).
    Emblem,
}

impl CreateRefusal {
    pub fn code(self) -> &'static str {
        match self {
            CreateRefusal::HasGuild => "Ea",
            CreateRefusal::Name => "Ean",
            CreateRefusal::Emblem => "Eae",
        }
    }
}

/// The name rule (spec 53 §1.3), without the check that the name is free.
pub fn name_is_valid(name: &str) -> bool {
    let lower = name.to_lowercase();
    if name.is_empty()
        || lower.chars().count() > 20
        || ["mj", "modo", "fuck", "admin"].iter().any(|bad| lower.contains(bad))
    {
        return false;
    }
    let mut separators = 0;
    for c in lower.chars() {
        match c {
            'a'..='z' | '\'' => {}
            '-' | ' ' => {
                if separators >= 3 {
                    return false;
                }
                separators += 1;
            }
            _ => return false,
        }
    }
    true
}

/// The emblem as the guild keeps it: the four numbers in base 36, joined by commas.
pub fn emblem_text(emblem: [u32; 4]) -> String {
    emblem.iter().map(|n| to_base36(u64::from(*n))).collect::<Vec<_>>().join(",")
}

/// A number in base 36, lower case (the protocol's own).
pub fn to_base36(mut n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut digits = Vec::new();
    while n > 0 {
        digits.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
    }
    digits.iter().rev().collect()
}

/// The experience a guild needs to be at `level`: ten times the experience of a character of that level (the guild table
/// is the character table times ten).
pub fn floor_xp(levels: &Levels, level: u32) -> u64 {
    10 * levels.floor_xp(level)
}

/// The experience at which the guild leaves `level`; at the top of the table it stays at the last value.
pub fn ceiling_xp(levels: &Levels, level: u32) -> u64 {
    let next = levels.floor_xp(level + 1);
    10 * if next == 0 { levels.floor_xp(level) } else { next }
}

/// What a member gives to the guild of the experience of a fight, and what is left for the character (spec 53 §2.1).
/// `share` is the percent the member chose. Returns (given to the guild, left for the character).
pub fn share_xp(xp: u64, character_level: u32, guild_level: u32, share: u32) -> (u64, u64) {
    let xp_f = xp as f64;
    let part = f64::from(share) / 100.0;
    let most = xp_f * part * 0.10;
    let gap = (f64::from(character_level) - f64::from(guild_level)).abs();
    let to_guild = if gap >= 70.0 {
        most * 0.10
    } else if gap >= 31.0 {
        most - (most * 0.10) * ((gap + 30.0) / 10.0).floor()
    } else if gap >= 10.0 {
        most - (most * 0.20) * (gap / 10.0).floor()
    } else {
        most
    };
    let to_guild = if to_guild > 1_000_000.0 { 1_486_215.0 } else { to_guild };
    let left = (xp_f - xp_f * part) as u64;
    ((to_guild + 0.5).floor().max(0.0) as u64, left)
}

impl Guild {
    fn new(id: u32, name: &str, emblem: String, leader: CharacterId, now: u64) -> Guild {
        let mut members = BTreeMap::new();
        members.insert(leader, Member { rank: RANK_LEADER, share: 0, given: 0, rights: LEADER, last_seen: now });
        Guild {
            id,
            name: name.to_owned(),
            emblem,
            level: 1,
            xp: 0,
            capital: 0,
            collectors: 0,
            spells: (FIRST_SPELL..=LAST_SPELL).map(|s| (s, 0)).collect(),
            stats: BTreeMap::from([(STAT_PROSPECTING, 100), (STAT_PODS, 1000), (STAT_WISDOM, 0)]),
            created: now,
            members,
        }
    }

    /// The most members the guild takes.
    pub fn member_limit(&self) -> usize {
        40 + self.level as usize
    }

    /// Whether the guild has enough members for the panel to say so.
    pub fn has_enough_members(&self) -> bool {
        self.members.len() >= ENOUGH_MEMBERS
    }

    /// The price of a collector, in kamas.
    pub fn collector_price(&self) -> u64 {
        1000 + 10 * u64::from(self.level)
    }

    pub fn stat(&self, id: u32) -> u32 {
        self.stats.get(&id).copied().unwrap_or(0)
    }

    /// Adds experience; the guild goes up while it has what the level asks, to the top (each level gives five points).
    /// Without a table the level stays.
    pub fn add_xp(&mut self, xp: u64, levels: &Levels) {
        self.xp += xp;
        if levels.is_empty() {
            return;
        }
        while self.level < MAX_LEVEL && self.xp >= ceiling_xp(levels, self.level) {
            self.level += 1;
            self.capital += 5;
        }
    }

    /// The members take a new member (rank 0, share 0, no rights).
    pub fn add_member(&mut self, who: CharacterId, now: u64) {
        self.members.insert(who, Member { rank: 0, share: 0, given: 0, rights: 0, last_seen: now });
    }

    /// Changes the rank, the share and the rights of `target` as `changer` asks (spec 53 §1.7). A value of -1 (any
    /// negative) means "leave it". Returns false when one of them is not in the guild.
    pub fn promote(&mut self, changer: CharacterId, target: CharacterId, rank: i32, share: i32, rights: i32) -> bool {
        let (Some(by), Some(to)) = (self.members.get(&changer).cloned(), self.members.get(&target).cloned()) else {
            return false;
        };
        let (mut rank, mut share, mut rights) = (rank, share, rights);
        let mut deputy = None;
        if by.rank == RANK_LEADER {
            if changer == target {
                rank = -1;
                rights = -1;
            } else if rank == RANK_LEADER as i32 {
                deputy = Some(changer);
                share = -1;
                rights = LEADER as i32;
            }
        } else {
            if to.rank == RANK_LEADER {
                rank = -1;
                rights = -1;
            } else {
                if !by.can(RANKS) || rank == RANK_LEADER as i32 {
                    rank = -1;
                }
                if !by.can(RIGHTS) || rights == LEADER as i32 {
                    rights = -1;
                }
                if !by.can(OWN_XP) && !by.can(ALL_XP) && changer == target {
                    share = -1;
                }
            }
            if !by.can(ALL_XP) && changer != target {
                share = -1;
            }
        }
        if let Some(old_leader) = deputy {
            if let Some(m) = self.members.get_mut(&old_leader) {
                m.rank = RANK_DEPUTY;
                m.rights = DEPUTY_RIGHTS;
            }
        }
        if let Some(m) = self.members.get_mut(&target) {
            if rank >= 0 {
                m.rank = rank as u32;
            }
            if share >= 0 {
                m.share = (share as u32).min(MAX_SHARE);
            }
            if rights >= 0 {
                m.rights = if rights as u32 == LEADER { LEADER } else { rights as u32 & ALL_RIGHTS };
            }
        }
        true
    }

    /// Spends a point on a characteristic of the collector (`p` prospecting up to 500, `x` wisdom up to 400, `o` pods
    /// 20 for a point up to 5000, `k` one more collector for ten points up to 50). Returns whether it was spent.
    pub fn boost(&mut self, what: char) -> bool {
        let (cost, stat, add, cap) = match what {
            'p' => (1, STAT_PROSPECTING, 1, 500),
            'x' => (1, STAT_WISDOM, 1, 400),
            'o' => (1, STAT_PODS, 20, 5000),
            'k' => {
                if self.capital < 10 || self.collectors >= 50 {
                    return false;
                }
                self.capital -= 10;
                self.collectors += 1;
                return true;
            }
            _ => return false,
        };
        if self.capital < cost || self.stat(stat) >= cap {
            return false;
        }
        self.capital -= cost;
        *self.stats.entry(stat).or_insert(0) += add;
        true
    }

    /// Spends five points to raise a spell of the collector by one level, up to the fifth. Returns whether it was spent.
    pub fn boost_spell(&mut self, spell: u32) -> bool {
        let Some(level) = self.spells.get(&spell).copied() else {
            return false;
        };
        if self.capital < 5 || level >= MAX_SPELL_LEVEL {
            return false;
        }
        self.capital -= 5;
        self.spells.insert(spell, level + 1);
        true
    }

    /// The text of `gIB` after the tag (spec 53 §2.3), `placed` being how many collectors the guild has on the maps.
    pub fn boost_panel(&self, placed: usize) -> String {
        let spells: Vec<String> = self.spells.iter().map(|(id, level)| format!("{id};{level}")).collect();
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.collectors,
            placed,
            100 * self.level,
            self.level,
            self.stat(STAT_PODS),
            self.stat(STAT_PROSPECTING),
            self.stat(STAT_WISDOM),
            self.collectors,
            self.capital,
            self.collector_price(),
            spells.join("|"),
        )
    }
}

/// The guilds of the server, who invited whom, and which character is in which guild.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Guilds {
    guilds: BTreeMap<u32, Guild>,
    /// invited character -> who invited it
    invites: HashMap<CharacterId, CharacterId>,
}

impl Guilds {
    pub fn get(&self, id: u32) -> Option<&Guild> {
        self.guilds.get(&id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Guild> {
        self.guilds.get_mut(&id)
    }

    /// The guild of a character.
    pub fn of(&self, who: CharacterId) -> Option<&Guild> {
        self.guilds.values().find(|g| g.members.contains_key(&who))
    }

    pub fn of_mut(&mut self, who: CharacterId) -> Option<&mut Guild> {
        self.guilds.values_mut().find(|g| g.members.contains_key(&who))
    }

    /// The member record of a character in its guild.
    pub fn member(&self, who: CharacterId) -> Option<(&Guild, &Member)> {
        let guild = self.of(who)?;
        Some((guild, guild.members.get(&who)?))
    }

    /// Gives the guild called `old` the name `new` (any letter case matches `old`); false when no guild has the old
    /// name or another one has the new name.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        if new.is_empty() || self.all().any(|g| g.name.eq_ignore_ascii_case(new)) {
            return false;
        }
        let Some(guild) = self.guilds.values_mut().find(|g| g.name.eq_ignore_ascii_case(old)) else { return false };
        guild.name = new.to_owned();
        true
    }

    pub fn all(&self) -> impl Iterator<Item = &Guild> {
        self.guilds.values()
    }

    pub fn is_empty(&self) -> bool {
        self.guilds.is_empty()
    }

    /// Whether `leader` may make a guild with this name and emblem (spec 53 §1.3); the emblem in the text the guild
    /// keeps, when it may.
    pub fn check(&self, leader: CharacterId, name: &str, emblem: [u32; 4]) -> Result<String, CreateRefusal> {
        if self.of(leader).is_some() {
            return Err(CreateRefusal::HasGuild);
        }
        if !name_is_valid(name) || self.guilds.values().any(|g| g.name.eq_ignore_ascii_case(name)) {
            return Err(CreateRefusal::Name);
        }
        let emblem = emblem_text(emblem);
        if self.guilds.values().any(|g| g.emblem == emblem) {
            return Err(CreateRefusal::Emblem);
        }
        Ok(emblem)
    }

    /// Makes a guild with `leader` as its leader (spec 53 §1.3). `name` and `emblem` are as the client sent them.
    pub fn create(
        &mut self,
        leader: CharacterId,
        name: &str,
        emblem: [u32; 4],
        now: u64,
    ) -> Result<u32, CreateRefusal> {
        let emblem = self.check(leader, name, emblem)?;
        let id = self.guilds.keys().next_back().map_or(1, |last| last + 1);
        self.guilds.insert(id, Guild::new(id, name, emblem, leader, now));
        Ok(id)
    }

    /// Takes a member out; a guild left with nobody is removed (its id is returned then).
    pub fn remove_member(&mut self, who: CharacterId) -> Option<u32> {
        let id = self.of(who)?.id;
        let guild = self.guilds.get_mut(&id)?;
        guild.members.remove(&who);
        if guild.members.is_empty() {
            self.guilds.remove(&id);
            return Some(id);
        }
        None
    }

    /// Records the invitation of `invited` by `inviter` (each keeps the other's number).
    pub fn invite(&mut self, inviter: CharacterId, invited: CharacterId) {
        self.invites.insert(invited, inviter);
    }

    /// Who invited this character, if the invitation is waiting.
    pub fn inviter_of(&self, invited: CharacterId) -> Option<CharacterId> {
        self.invites.get(&invited).copied()
    }

    pub fn clear_invite(&mut self, invited: CharacterId) {
        self.invites.remove(&invited);
    }

    /// The members of the guild, as `gIM+` writes them. `lookup` gives (name, level, figure, in the game) of a
    /// character; one it does not know is left out. `now` is in seconds.
    pub fn members_panel(
        &self,
        guild: u32,
        now: u64,
        lookup: impl Fn(CharacterId) -> Option<(String, u32, u32, bool)>,
    ) -> Vec<retro_protocol::inventory::GuildMember> {
        let Some(guild) = self.guilds.get(&guild) else {
            return Vec::new();
        };
        guild
            .members
            .iter()
            .filter_map(|(id, m)| {
                let (name, level, figure, online) = lookup(*id)?;
                let hours = if online { 0 } else { now.saturating_sub(m.last_seen) / 86_400 * 24 };
                Some(retro_protocol::inventory::GuildMember {
                    fields: vec![
                        id.0.to_string(),
                        name,
                        level.to_string(),
                        figure.to_string(),
                        m.rank.to_string(),
                        m.given.to_string(),
                        m.share.to_string(),
                        m.rights.to_string(),
                        u8::from(online).to_string(),
                        "0".into(),
                        hours.to_string(),
                    ],
                })
            })
            .collect()
    }

    /// The rows the store keeps.
    pub fn rows(&self) -> Vec<store::guilds::GuildRow> {
        use store::guilds::{GuildMemberRow, GuildRow};
        self.guilds
            .values()
            .map(|g| GuildRow {
                id: g.id,
                name: g.name.clone(),
                emblem: g.emblem.clone(),
                level: g.level,
                xp: g.xp,
                capital: g.capital,
                collectors: g.collectors,
                spells: g.spells.iter().map(|(a, b)| (*a, *b)).collect(),
                stats: g.stats.iter().map(|(a, b)| (*a, *b)).collect(),
                created: g.created,
                members: g
                    .members
                    .iter()
                    .map(|(id, m)| GuildMemberRow {
                        character: id.0 as u64,
                        rank: m.rank,
                        share: m.share,
                        given: m.given,
                        rights: m.rights,
                        last_seen: m.last_seen,
                    })
                    .collect(),
            })
            .collect()
    }

    /// Reads the rows of the store.
    pub fn from_rows(rows: &[store::guilds::GuildRow]) -> Guilds {
        let guilds = rows
            .iter()
            .map(|r| {
                let members = r
                    .members
                    .iter()
                    .map(|m| {
                        let member = Member {
                            rank: m.rank,
                            share: m.share,
                            given: m.given,
                            rights: m.rights,
                            last_seen: m.last_seen,
                        };
                        (CharacterId(m.character as i64), member)
                    })
                    .collect();
                let guild = Guild {
                    id: r.id,
                    name: r.name.clone(),
                    emblem: r.emblem.clone(),
                    level: r.level,
                    xp: r.xp,
                    capital: r.capital,
                    collectors: r.collectors,
                    spells: r.spells.iter().copied().collect(),
                    stats: r.stats.iter().copied().collect(),
                    created: r.created,
                    members,
                };
                (r.id, guild)
            })
            .collect();
        Guilds { guilds, invites: HashMap::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: CharacterId = CharacterId(1);
    const B: CharacterId = CharacterId(2);
    const C: CharacterId = CharacterId(3);

    fn made() -> Guilds {
        let mut guilds = Guilds::default();
        guilds.create(A, "Bloco Velho", [9, 7, 12, 0], 100).unwrap();
        guilds
    }

    fn levels() -> Levels {
        Levels::parse("1:0\n2:100\n3:600\n4:1200\n").unwrap()
    }

    #[test]
    fn names_follow_the_rule_of_the_game() {
        assert!(name_is_valid("Bloco Velho"));
        assert!(name_is_valid("D'Artagnan-Rei"));
        assert!(!name_is_valid(""), "empty");
        assert!(!name_is_valid("Vinte e um caracteres ok"), "more than twenty");
        assert!(!name_is_valid("Admin dos Blocos"), "a refused word, in any case");
        assert!(!name_is_valid("Blocos2"), "a digit");
        assert!(!name_is_valid("Café"), "an accent");
        assert!(name_is_valid("a-b c-d"), "three separators");
        assert!(!name_is_valid("a-b c-d e"), "the fourth separator");
    }

    #[test]
    fn a_made_guild_has_the_start_of_the_game() {
        let guilds = made();
        let (guild, leader) = guilds.member(A).unwrap();
        assert_eq!((guild.level, guild.xp, guild.capital, guild.collectors), (1, 0, 0, 0));
        assert_eq!(guild.emblem, "9,7,c,0");
        assert_eq!(guild.spells.len(), 12);
        assert!(guild.spells.values().all(|l| *l == 0));
        assert_eq!(guild.stats.get(&176), Some(&100));
        assert_eq!(guild.stats.get(&158), Some(&1000));
        assert_eq!(guild.stats.get(&124), Some(&0));
        assert_eq!((leader.rank, leader.rights, leader.share), (1, LEADER, 0));
    }

    #[test]
    fn a_guild_is_refused_for_a_second_guild_a_taken_name_or_a_taken_emblem() {
        let mut guilds = made();
        assert_eq!(guilds.create(A, "Outra", [1, 1, 1, 1], 1), Err(CreateRefusal::HasGuild));
        assert_eq!(guilds.create(B, "bloco velho", [1, 1, 1, 1], 1), Err(CreateRefusal::Name));
        assert_eq!(guilds.create(B, "Outra", [9, 7, 12, 0], 1), Err(CreateRefusal::Emblem));
        assert_eq!(guilds.create(B, "Outra", [9, 7, 12, 1], 1), Ok(2));
    }

    #[test]
    fn the_leader_changes_himself_only_in_his_share_and_gives_the_lead_with_all_rights_left() {
        let mut guilds = made();
        let g = guilds.of_mut(A).unwrap();
        g.add_member(B, 1);
        assert!(g.promote(A, A, 5, 25, 8));
        assert_eq!((g.members[&A].rank, g.members[&A].share, g.members[&A].rights), (1, 25, LEADER));
        assert!(g.promote(A, B, 1, 70, 5));
        assert_eq!((g.members[&A].rank, g.members[&A].rights), (2, DEPUTY_RIGHTS), "the old leader keeps everything");
        assert_eq!((g.members[&B].rank, g.members[&B].rights, g.members[&B].share), (1, LEADER, 0));
        assert_eq!(g.members[&A].share, 25, "the share of the old leader is not touched");
    }

    #[test]
    fn a_member_changes_only_what_the_rights_allow() {
        let mut guilds = made();
        let g = guilds.of_mut(A).unwrap();
        g.add_member(B, 1);
        g.add_member(C, 1);
        g.members.get_mut(&B).unwrap().rights = RANKS | OWN_XP;
        // B may change the rank of C and its own share, not the rights of C nor the share of C
        assert!(g.promote(B, C, 4, 50, ALL_RIGHTS as i32));
        assert_eq!((g.members[&C].rank, g.members[&C].share, g.members[&C].rights), (4, 0, 0));
        assert!(g.promote(B, B, -1, 120, -1));
        assert_eq!(g.members[&B].share, MAX_SHARE, "the share stops at ninety");
        // nobody makes a leader or gives the leader rights, and the leader's rank and rights are not touched
        assert!(g.promote(B, C, 1, -1, 1));
        assert_eq!(g.members[&C].rank, 4);
        assert!(g.promote(B, A, 9, 0, 0));
        assert_eq!((g.members[&A].rank, g.members[&A].rights), (1, LEADER));
    }

    #[test]
    fn the_share_the_guild_gets_falls_with_the_gap_of_levels() {
        // a tenth of the part the member gives, at most
        assert_eq!(share_xp(10_000, 50, 50, 50), (500, 5_000));
        assert_eq!(share_xp(10_000, 50, 50, 0), (0, 10_000));
        // ten levels apart: a fifth less; thirty-one: six tenths less; seventy: only a tenth is left
        assert_eq!(share_xp(10_000, 60, 50, 50), (400, 5_000));
        assert_eq!(share_xp(10_000, 81, 50, 50), (200, 5_000));
        assert_eq!(share_xp(10_000, 120, 50, 50), (50, 5_000));
        // a very large gift stops at a fixed value
        assert_eq!(share_xp(100_000_000_000, 50, 50, 90).0, 1_486_215);
    }

    #[test]
    fn experience_levels_the_guild_up_and_each_level_gives_five_points() {
        let mut guilds = made();
        let g = guilds.of_mut(A).unwrap();
        g.add_xp(999, &levels());
        assert_eq!((g.level, g.capital), (1, 0));
        g.add_xp(1, &levels());
        assert_eq!((g.level, g.capital), (2, 5), "ten times 100 is a thousand");
        g.add_xp(100_000, &levels());
        assert_eq!(g.level, MAX_LEVEL, "past the last value of the table the guild goes to the top, as the game does");
        let mut none = made();
        none.of_mut(A).unwrap().add_xp(10_000_000, &Levels::default());
        assert_eq!(none.of(A).unwrap().level, 1, "without a table the level stays");
    }

    #[test]
    fn boosts_cost_what_the_game_asks_and_stop_at_their_tops() {
        let mut guilds = made();
        let g = guilds.of_mut(A).unwrap();
        assert!(!g.boost('p'), "no points");
        g.capital = 40;
        assert!(g.boost('p') && g.boost('x') && g.boost('o'));
        assert_eq!((g.stat(176), g.stat(124), g.stat(158), g.capital), (101, 1, 1020, 37));
        assert!(g.boost('k'));
        assert_eq!((g.collectors, g.capital), (1, 27));
        assert!(g.boost_spell(451));
        assert_eq!((g.spells[&451], g.capital), (1, 22));
        assert!(!g.boost_spell(100), "not a spell of the collector");
        g.capital = 100;
        for _ in 0..4 {
            assert!(g.boost_spell(451));
        }
        assert!(!g.boost_spell(451), "the fifth level is the last");
        assert_eq!(g.capital, 80, "nothing is taken at the top");
        g.stats.insert(176, 500);
        assert!(!g.boost('p'));
        g.collectors = 50;
        assert!(!g.boost('k'));
    }

    #[test]
    fn the_boost_panel_lists_the_numbers_and_the_spells() {
        let mut guilds = made();
        let g = guilds.of_mut(A).unwrap();
        g.capital = 3;
        g.collectors = 2;
        g.spells.insert(452, 3);
        let panel = g.boost_panel(1);
        assert!(panel.starts_with("2|1|100|1|1000|100|0|2|3|1010|451;0|452;3|453;0"), "{panel}");
        assert!(panel.ends_with("|462;0"), "{panel}");
    }

    #[test]
    fn the_last_member_out_takes_the_guild_with_it_and_the_rows_come_back() {
        let mut guilds = made();
        guilds.of_mut(A).unwrap().add_member(B, 5);
        let back = Guilds::from_rows(&guilds.rows());
        assert_eq!(back.rows(), guilds.rows());
        assert_eq!(guilds.remove_member(B), None);
        assert_eq!(guilds.remove_member(A), Some(1));
        assert!(guilds.is_empty());
    }

    #[test]
    fn the_members_panel_has_eleven_fields_and_counts_days_in_hours() {
        let mut guilds = made();
        guilds.of_mut(A).unwrap().add_member(B, 0);
        let rows = guilds.members_panel(1, 3 * 86_400 + 5, |id| Some((format!("p{}", id.0), 20, 11, id == A)));
        assert_eq!(rows[0].write(), "1;p1;20;11;1;0;0;1;1;0;0");
        assert_eq!(rows[1].write(), "2;p2;20;11;0;0;0;0;0;0;72");
    }
}
