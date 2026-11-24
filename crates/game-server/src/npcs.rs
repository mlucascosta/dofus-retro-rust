//! NPCs of the maps: the table the game server reads from outside the repository (`--npcs FILE`), one NPC per line:
//! `map:cell:direction:model:figure:size:sex:color1:color2:color3:accessories:extraClip`. The generator of the dump
//! (`ferramentas/servidor/the table tool`, outside the repository) writes it. Colors are hexadecimal, `-1`
//! for none; accessories are hexadecimal, comma separated, empty for none; `extraClip` is `-1` for none.
//!
//! An NPC on a map is an actor with a negative id (`-1`, `-2`, ... in file order on that map, as Retro does), so it never
//! clashes with a character. The actor is built in the field order of an NPC `GM` item (see `retro_protocol::map::Actor`).
//! Lines whose map is not in the pack are left out (`keep_maps_of`); a line that does not read is refused with its
//! number, as the other tables do.

use crate::maps::MapIndex;
use retro_protocol::ids::Color;
use retro_protocol::map::Actor;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Npcs {
    by_map: BTreeMap<u32, Vec<Actor>>,
}

impl Npcs {
    /// Reads the table. Empty lines and lines starting with `#` are skipped; any other line that does not read is refused.
    pub fn parse(text: &str) -> Result<Npcs, String> {
        let mut by_map: BTreeMap<u32, Vec<Actor>> = BTreeMap::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("npcs line {}: {msg}", number + 1);
            let fields: Vec<&str> = line.split(':').collect();
            let [map, cell, direction, model, figure, size, sex, c1, c2, c3, accessories, clip] = fields[..] else {
                return Err(at("expected 12 fields"));
            };
            let map: u32 = map.parse().map_err(|_| at("map is not a number"))?;
            let cell: u16 = cell.parse().map_err(|_| at("cell is not a number"))?;
            let direction: u8 = direction.parse().ok().filter(|d| *d < 8).ok_or_else(|| at("direction is 0 to 7"))?;
            let model: u32 = model.parse().map_err(|_| at("model is not a number"))?;
            let figure: u32 = figure.parse().map_err(|_| at("figure is not a number"))?;
            let size: u32 = size.parse().ok().filter(|s| *s > 0).ok_or_else(|| at("size is not a number"))?;
            let sex: u8 = sex.parse().ok().filter(|s| *s < 2).ok_or_else(|| at("sex is 0 or 1"))?;
            let colors = [c1, c2, c3].map(|c| Color::from_hex(c).map(|_| c));
            let [Some(c1), Some(c2), Some(c3)] = colors else {
                return Err(at("color is not hexadecimal"));
            };
            let accessories_ok = accessories
                .split(',')
                .all(|a| a.is_empty() || u32::from_str_radix(a.split('~').next().unwrap_or(""), 16).is_ok());
            if !accessories_ok {
                return Err(at("accessory is not hexadecimal"));
            }
            let clip: i64 = clip.parse().map_err(|_| at("extraClip is not a number"))?;

            let list = by_map.entry(map).or_default();
            let id = -(list.len() as i64) - 1;
            // NPC item, in the field order of the protocol: cell;direction;0;id;model;-4;figure^size;sex;colors;accessories;clip;0
            let item = format!(
                "{cell};{direction};0;{id};{model};-4;{figure}^{size};{sex};{c1};{c2};{c3};{accessories};{clip};0"
            );
            list.push(Actor::read(&item));
        }
        Ok(Npcs { by_map })
    }

    /// Reads the table of `path`, if one is given (an empty table otherwise).
    pub fn load(path: Option<&Path>) -> Result<Npcs, String> {
        match path {
            None => Ok(Npcs::default()),
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
                Npcs::parse(&text)
            }
        }
    }

    /// Leaves out the NPCs of the maps that are not in the index. Returns how many were left out.
    pub fn keep_maps_of(&mut self, index: &MapIndex) -> usize {
        let mut left_out = 0;
        self.by_map.retain(|map, npcs| {
            if index.get(*map).is_some() {
                true
            } else {
                left_out += npcs.len();
                false
            }
        });
        left_out
    }

    /// The NPCs on `map`, as actors (none for a map without NPCs).
    pub fn on(&self, map: u32) -> &[Actor] {
        self.by_map.get(&map).map_or(&[], Vec::as_slice)
    }

    /// Number of NPCs in the table.
    pub fn len(&self) -> usize {
        self.by_map.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.by_map.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_protocol::ids::CellId;
    use retro_protocol::map::ActorKind;

    // Invented numbers: a table for the tests, not the data of the dump.
    const TABLE: &str = "# comment\n\n\
        5001:296:1:7001:7101:100:1:a1120a:-1:501c1c:,,,,:-1\n\
        5001:278:3:7002:7102:90:0:-1:-1:-1:1ac:12\n\
        5002:10:0:7001:7101:100:0:ffffff:-1:-1:,,,,:-1\n";

    #[test]
    fn npcs_are_actors_with_negative_ids_in_file_order() {
        let npcs = Npcs::parse(TABLE).unwrap();
        assert_eq!((npcs.len(), npcs.on(5001).len(), npcs.on(5002).len()), (3, 2, 1));
        let [first, second] = npcs.on(5001) else { panic!("two NPCs on 5001") };
        assert_eq!((first.id(), first.cell()), (Some(-1), Some(CellId(296))));
        assert_eq!((second.id(), second.cell(), second.direction()), (Some(-2), Some(CellId(278)), Some(3)));
        assert_eq!(first.kind(), Some(ActorKind::Npc));
        assert_eq!(first.name(), "7001");
        assert_eq!(first.sprite().map(|s| (s.sprite.0, s.scale)), Some((7101, (100, 100))));
        assert_eq!(first.gender(), Some(1));
        assert_eq!(first.extra_clip(), None, "-1 is no clip");
        assert_eq!(second.extra_clip(), Some(12));
        assert_eq!(second.accessories(), vec![Some(0x1ac)]);
        assert_eq!(first.accessories(), vec![None; 5]);
        // the ids restart on each map
        assert_eq!(npcs.on(5002)[0].id(), Some(-1));
    }

    #[test]
    fn map_without_npcs_is_empty() {
        let npcs = Npcs::parse(TABLE).unwrap();
        assert!(npcs.on(9999).is_empty());
        assert!(Npcs::default().is_empty());
        assert!(Npcs::load(None).unwrap().on(5001).is_empty());
    }

    #[test]
    fn bad_lines_are_refused_with_their_number() {
        let good = "5001:296:1:7001:7101:100:1:-1:-1:-1:,,,,:-1\n";
        assert!(Npcs::parse(good).is_ok());
        for bad in [
            "5001:296:1:7001:7101:100:1:-1:-1:-1:,,,,\n",      // 11 fields
            "5001:296:9:7001:7101:100:1:-1:-1:-1:,,,,:-1\n",   // direction 9
            "5001:296:1:7001:7101:100:2:-1:-1:-1:,,,,:-1\n",   // sex 2
            "5001:296:1:7001:7101:100:1:zz:-1:-1:,,,,:-1\n",   // color not hex
            "5001:296:1:7001:7101:100:1:-1:-1:-1:,xyz,,:-1\n", // accessory not hex
            "5001:296:1:7001:7101:100:1:-1:-1:-1:,,,,:clip\n", // clip not a number
            "cinco:296:1:7001:7101:100:1:-1:-1:-1:,,,,:-1\n",  // map not a number
        ] {
            let err = Npcs::parse(&format!("{good}{bad}")).unwrap_err();
            assert!(err.starts_with("npcs line 2:"), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn npcs_of_maps_outside_the_pack_are_left_out() {
        let mut npcs = Npcs::parse(TABLE).unwrap();
        let index = MapIndex::with(&[(5002, "sintetico", "ab")]);
        assert_eq!(npcs.keep_maps_of(&index), 2);
        assert!(npcs.on(5001).is_empty());
        assert_eq!(npcs.on(5002).len(), 1);
        assert_eq!(npcs.len(), 1);
    }
}
