//! The conquest of the world (spec 41 §28 and §35): the prisms that stand on the maps and the side that holds each
//! subarea and each area. The `put_*` calls of [`crate::Store`] rewrite their table in one transaction, only the rows
//! that changed.

use crate::codec::{Reader, Writer};
use redb::TableDefinition;

/// Keyed by the absolute value of the number of the prism (the numbers are negative, spec 41 §35; format 13).
pub(crate) const PRISMS: TableDefinition<u64, &[u8]> = TableDefinition::new("prisms");
/// Keyed by the number of the subarea in the low half and 1 in the high half for an area (format 13).
pub(crate) const SIDES: TableDefinition<u64, &[u8]> = TableDefinition::new("conquest_sides");

const NEWEST: u8 = 1;

/// One prism: the side, the level, the place, the honor of who set it, the subarea and the area it stands for, and the
/// second (server clock) it was set at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrismRow {
    pub id: i32,
    pub side: u8,
    pub level: u32,
    pub map: u32,
    pub cell: u32,
    pub honor: u32,
    pub subarea: u32,
    /// The area this prism took (-1 when the area was already held).
    pub area: i32,
    pub placed_at: u64,
}

/// The side that holds a subarea (`area` false) or an area (`area` true); 0 is nobody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SideRow {
    pub area: bool,
    pub number: u32,
    pub side: u8,
}

impl SideRow {
    pub(crate) fn key(&self) -> u64 {
        u64::from(self.number) | (u64::from(self.area) << 32)
    }
}

pub(crate) fn encode_prism(p: &PrismRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u8(p.side).u32(p.level).u32(p.map).u32(p.cell).u32(p.honor).u32(p.subarea).i32(p.area).u64(p.placed_at);
    w.finish()
}

pub(crate) fn decode_prism(key: u64, bytes: &[u8]) -> Result<PrismRow, String> {
    let (mut r, _) = Reader::new("prisms", bytes, NEWEST)?;
    let id = -i32::try_from(key).map_err(|_| "prisms: number out of range".to_owned())?;
    let row = PrismRow {
        id,
        side: r.u8()?,
        level: r.u32()?,
        map: r.u32()?,
        cell: r.u32()?,
        honor: r.u32()?,
        subarea: r.u32()?,
        area: r.i32()?,
        placed_at: r.u64()?,
    };
    r.done("prisms")?;
    Ok(row)
}

pub(crate) fn encode_side(s: &SideRow) -> Vec<u8> {
    let mut w = Writer::new(NEWEST);
    w.u8(s.side);
    w.finish()
}

pub(crate) fn decode_side(key: u64, bytes: &[u8]) -> Result<SideRow, String> {
    let (mut r, _) = Reader::new("conquest_sides", bytes, NEWEST)?;
    let row = SideRow {
        area: key >> 32 != 0,
        number: u32::try_from(key & 0xffff_ffff).map_err(|_| "conquest_sides: number out of range".to_owned())?,
        side: r.u8()?,
    };
    r.done("conquest_sides")?;
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn prism(id: i32) -> PrismRow {
        PrismRow { id, side: 1, level: 1, map: 7411, cell: 300, honor: 1500, subarea: 12, area: 3, placed_at: 99 }
    }

    #[test]
    fn prisms_are_written_read_changed_and_removed() {
        let store = Store::in_memory().unwrap();
        let rows = [prism(-105), prism(-108)];
        assert_eq!(store.put_prisms(&rows).unwrap(), 2);
        assert_eq!(store.load().unwrap().prisms, rows.to_vec());
        assert_eq!(store.put_prisms(&rows).unwrap(), 0, "equal rows are not written");
        let changed = PrismRow { level: 2, ..prism(-105) };
        assert_eq!(store.put_prisms(&[changed.clone(), prism(-108)]).unwrap(), 1);
        assert_eq!(store.put_prisms(&[changed]).unwrap(), 1, "a prism that fell has no row");
        assert_eq!(store.load().unwrap().prisms.len(), 1);
    }

    #[test]
    fn the_sides_of_subareas_and_areas_are_written_and_read() {
        let store = Store::in_memory().unwrap();
        let rows = [
            SideRow { area: false, number: 12, side: 2 },
            SideRow { area: true, number: 12, side: 1 },
            SideRow { area: false, number: 13, side: 0 },
        ];
        assert_eq!(store.put_conquest_sides(&rows).unwrap(), 3);
        let mut got = store.load().unwrap().conquest_sides;
        got.sort_by_key(SideRow::key);
        assert_eq!(got, vec![rows[0], rows[2], rows[1]]);
        assert_eq!(store.put_conquest_sides(&rows).unwrap(), 0);
    }

    #[test]
    fn damaged_records_are_refused() {
        let bytes = encode_prism(&prism(-105));
        assert!(decode_prism(105, &bytes[..bytes.len() - 1]).is_err());
        let mut extra = encode_side(&SideRow { area: false, number: 1, side: 1 });
        extra.push(0);
        assert!(decode_side(1, &extra).is_err());
    }
}
