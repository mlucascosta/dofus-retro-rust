//! Guilds and collectors (spec 53), kept apart from the player tables: a guild is shared by its members and a collector
//! stands on a map, so neither belongs to one character. [`crate::Store::put_guilds`] rewrites both tables in one
//! transaction, only the rows that changed.

use crate::codec::{Reader, Writer};
use redb::TableDefinition;

/// Keyed by the number of the guild (format 9).
pub(crate) const GUILDS: TableDefinition<u64, &[u8]> = TableDefinition::new("guilds");
/// Keyed by the number of the collector (format 9).
pub(crate) const COLLECTORS: TableDefinition<u64, &[u8]> = TableDefinition::new("collectors");

const NEWEST: u8 = 1;

/// One member of a guild.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildMemberRow {
    /// The number of the character.
    pub character: u64,
    pub rank: u32,
    /// The percent of the experience of the fights the member gives (0 to 90).
    pub share: u32,
    /// How much experience the member has given so far.
    pub given: u64,
    pub rights: u32,
    /// Seconds since the epoch of the last connection.
    pub last_seen: u64,
}

/// One guild.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildRow {
    pub id: u32,
    pub name: String,
    /// `background,color,emblem,color`, each in base 36.
    pub emblem: String,
    pub level: u32,
    pub xp: u64,
    /// Boost points left to spend.
    pub capital: u32,
    /// How many collectors the guild may have.
    pub collectors: u32,
    /// (spell, level) of the spells of the collector.
    pub spells: Vec<(u32, u32)>,
    /// (characteristic, value) of the collector.
    pub stats: Vec<(u32, u32)>,
    /// Seconds since the epoch.
    pub created: u64,
    pub members: Vec<GuildMemberRow>,
}

/// One collector standing on a map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectorRow {
    pub id: u32,
    pub map: u32,
    pub cell: i32,
    pub guild: u32,
    /// The two numbers of its name.
    pub name: (u32, u32),
    /// The name of the character that put it there.
    pub placed_by: String,
    /// Milliseconds since the epoch.
    pub placed_at: u64,
    pub kamas: u64,
    pub xp: u64,
    /// (model, quantity) of what it holds.
    pub items: Vec<(u32, u32)>,
}

pub(crate) fn encode_guild(g: &GuildRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u32(g.id).text(&g.name).text(&g.emblem).u32(g.level).u64(g.xp).u32(g.capital).u32(g.collectors);
    w.list(&g.spells, |w, (a, b)| {
        w.u32(*a).u32(*b);
    });
    w.list(&g.stats, |w, (a, b)| {
        w.u32(*a).u32(*b);
    });
    w.u64(g.created);
    w.list(&g.members, |w, m| {
        w.u64(m.character).u32(m.rank).u32(m.share).u64(m.given).u32(m.rights).u64(m.last_seen);
    });
    w.finish()
}

pub(crate) fn decode_guild(bytes: &[u8]) -> Result<GuildRow, String> {
    let (mut r, _) = Reader::new("guilds", bytes, NEWEST)?;
    let id = r.u32()?;
    let name = r.text()?;
    let emblem = r.text()?;
    let level = r.u32()?;
    let xp = r.u64()?;
    let capital = r.u32()?;
    let collectors = r.u32()?;
    let spells = r.list(|r| Ok((r.u32()?, r.u32()?)))?;
    let stats = r.list(|r| Ok((r.u32()?, r.u32()?)))?;
    let created = r.u64()?;
    let members = r.list(|r| {
        Ok(GuildMemberRow {
            character: r.u64()?,
            rank: r.u32()?,
            share: r.u32()?,
            given: r.u64()?,
            rights: r.u32()?,
            last_seen: r.u64()?,
        })
    })?;
    r.done("guilds")?;
    Ok(GuildRow { id, name, emblem, level, xp, capital, collectors, spells, stats, created, members })
}

pub(crate) fn encode_collector(c: &CollectorRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u32(c.id).u32(c.map).i32(c.cell).u32(c.guild).u32(c.name.0).u32(c.name.1).text(&c.placed_by).u64(c.placed_at);
    w.u64(c.kamas).u64(c.xp);
    w.list(&c.items, |w, (a, b)| {
        w.u32(*a).u32(*b);
    });
    w.finish()
}

pub(crate) fn decode_collector(bytes: &[u8]) -> Result<CollectorRow, String> {
    let (mut r, _) = Reader::new("collectors", bytes, NEWEST)?;
    let row = CollectorRow {
        id: r.u32()?,
        map: r.u32()?,
        cell: r.i32()?,
        guild: r.u32()?,
        name: (r.u32()?, r.u32()?),
        placed_by: r.text()?,
        placed_at: r.u64()?,
        kamas: r.u64()?,
        xp: r.u64()?,
        items: r.list(|r| Ok((r.u32()?, r.u32()?)))?,
    };
    r.done("collectors")?;
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn guild() -> GuildRow {
        GuildRow {
            id: 3,
            name: "Bloco Velho".into(),
            emblem: "9,6o5nc,2c,0".into(),
            level: 4,
            xp: 12_345,
            capital: 7,
            collectors: 2,
            spells: vec![(451, 0), (452, 3)],
            stats: vec![(124, 5), (158, 1000), (176, 100)],
            created: 1_700_000_000,
            members: vec![
                GuildMemberRow { character: 1, rank: 1, share: 10, given: 99, rights: 1, last_seen: 5 },
                GuildMemberRow { character: 2, rank: 0, share: 0, given: 0, rights: 2 | 8, last_seen: 6 },
            ],
        }
    }

    fn collector() -> CollectorRow {
        CollectorRow {
            id: 8,
            map: 7411,
            cell: 300,
            guild: 3,
            name: (14, 26),
            placed_by: "Mestre".into(),
            placed_at: 1_700_000_000_000,
            kamas: 40,
            xp: 9,
            items: vec![(312, 2)],
        }
    }

    #[test]
    fn guilds_and_collectors_are_written_read_and_only_changed_rows_count() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.put_guilds(&[guild()], &[collector()]).unwrap(), 2);
        let state = store.load().unwrap();
        assert_eq!(state.guilds, vec![guild()]);
        assert_eq!(state.collectors, vec![collector()]);
        assert_eq!(store.put_guilds(&[guild()], &[collector()]).unwrap(), 0, "equal rows are not written");
        let mut grown = guild();
        grown.xp += 1;
        assert_eq!(store.put_guilds(&[grown], &[]).unwrap(), 2, "one changed, one removed");
        assert!(store.load().unwrap().collectors.is_empty());
    }
}
