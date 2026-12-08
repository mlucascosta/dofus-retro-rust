//! The zaap table (spec 46, section 11; the use of the zaaps is spec 41, section 24): for each map that has a zaap, the
//! cell of the zaap, the coordinates of the map (they price a trip) and its super area (a list shows only the zaaps of
//! the same super area). The importer writes `zaaps.txt`; the server reads it at start.
use retro_protocol::ids::CharacterId;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Mutex;

/// The file of the zaaps, in the folder of the gathering tables (spec 46 §11.1).
pub const ZAAPS_FILE: &str = "zaaps.txt";

/// The zaaps each character has learned, by character, in the order it learned them (the list shows them in that
/// order). Kept in memory: the character file does not keep them yet (spec 41, section 24, pending 1).
pub type KnownZaaps = Mutex<HashMap<CharacterId, Vec<u32>>>;

/// One zaap: the cell where the character arrives on the map, the coordinates of the map, and its super area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zaap {
    pub cell: i32,
    pub x: i32,
    pub y: i32,
    pub super_area: u32,
}

/// The zaaps of the maps, by map.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Zaaps {
    by_map: BTreeMap<u32, Zaap>,
}

impl Zaaps {
    /// Reads the zaaps of a text (spec 46 §11.1). A line of the wrong form, or a map given twice, refuses the whole text.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut by_map = BTreeMap::new();
        for (number, line) in text.lines().enumerate() {
            if line.is_empty() {
                continue;
            }
            let (map, zaap) = parse_line(line).map_err(|e| format!("{ZAAPS_FILE} line {}: {e}", number + 1))?;
            if by_map.insert(map, zaap).is_some() {
                return Err(format!("{ZAAPS_FILE} line {}: map {map} appears twice", number + 1));
            }
        }
        Ok(Zaaps { by_map })
    }

    /// Reads the zaaps from the folder of the gathering tables. No folder, or no file, gives no zaaps (no map has one).
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(ZAAPS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// The zaap of a map, if the map has one.
    pub fn get(&self, map: u32) -> Option<Zaap> {
        self.by_map.get(&map).copied()
    }

    pub fn len(&self) -> usize {
        self.by_map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_map.is_empty()
    }
}

/// `map:cell:x:y:super area`, all whole numbers. The map and the super area are never negative.
fn parse_line(line: &str) -> Result<(u32, Zaap), String> {
    let fields: Vec<&str> = line.split(':').collect();
    let [map, cell, x, y, super_area] = fields[..] else {
        return Err(format!("expected 5 fields, found {}", fields.len()));
    };
    let number = |text: &str, name: &str| -> Result<i64, String> {
        text.parse::<i64>().map_err(|_| format!("{name} {text} is not a whole number"))
    };
    let map = u32::try_from(number(map, "map")?).map_err(|_| format!("map {map} is out of range"))?;
    let cell = i32::try_from(number(cell, "cell")?).map_err(|_| format!("cell {cell} is out of range"))?;
    let x = i32::try_from(number(x, "x")?).map_err(|_| format!("x {x} is out of range"))?;
    let y = i32::try_from(number(y, "y")?).map_err(|_| format!("y {y} is out of range"))?;
    let super_area = u32::try_from(number(super_area, "super area")?)
        .map_err(|_| format!("super area {super_area} is out of range"))?;
    Ok((map, Zaap { cell, x, y, super_area }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("zaaps-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("creates the folder");
        for (file, text) in files {
            std::fs::write(dir.join(file), text).expect("writes the file");
        }
        dir
    }

    #[test]
    fn a_line_gives_the_cell_the_coordinates_and_the_super_area_of_its_map() {
        let zaaps = Zaaps::parse("1001:282:-3:5:2\n1100:330:4:-2:2\n").expect("parses");
        assert_eq!(zaaps.len(), 2);
        assert_eq!(zaaps.get(1001), Some(Zaap { cell: 282, x: -3, y: 5, super_area: 2 }));
        assert_eq!(zaaps.get(1100), Some(Zaap { cell: 330, x: 4, y: -2, super_area: 2 }));
        assert_eq!(zaaps.get(1002), None, "a map without a line has no zaap");
    }

    #[test]
    fn a_line_of_the_wrong_form_refuses_the_whole_text() {
        assert!(Zaaps::parse("1001:282:-3:5\n").is_err(), "a field less");
        assert!(Zaaps::parse("1001:282:-3:5:2:9\n").is_err(), "a field more");
        assert!(Zaaps::parse("1001:x:-3:5:2\n").is_err(), "a cell that is not a number");
        assert!(Zaaps::parse("-1001:282:0:0:2\n").is_err(), "a negative map");
        assert!(Zaaps::parse("1001:282:0:0:-2\n").is_err(), "a negative super area");
        let err = Zaaps::parse("1001:282:0:0:2\n1001:283:0:0:2\n").expect_err("twice");
        assert!(err.contains("line 2") && err.contains("twice"), "{err}");
    }

    #[test]
    fn an_empty_text_and_a_missing_folder_or_file_give_no_zaaps() {
        assert!(Zaaps::parse("").expect("parses").is_empty());
        assert!(Zaaps::load(None).expect("loads").is_empty());
        let dir = folder("missing", &[]);
        assert!(Zaaps::load(Some(&dir)).expect("loads").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_real_pack_has_the_zaap_of_astrub() {
        let Some(pack) = std::env::var_os("DOFUS_RETRO_DADOS") else { return };
        let dir = Path::new(&pack).join("servidor");
        let zaaps = Zaaps::load(Some(&dir)).expect("loads the pack zaaps");
        assert!(zaaps.len() > 1, "the pack has the zaaps of the world");
        let astrub = zaaps.get(7411).expect("Astrub has a zaap");
        assert_eq!(astrub.cell, 311);
    }

    #[test]
    fn the_file_is_read_from_the_folder() {
        let dir = folder("present", &[(ZAAPS_FILE, "1001:282:-3:5:2\n")]);
        let zaaps = Zaaps::load(Some(&dir)).expect("loads");
        assert_eq!(zaaps.get(1001).map(|z| z.cell), Some(282));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_of_the_wrong_form_is_refused_with_its_name() {
        let dir = folder("broken", &[(ZAAPS_FILE, "1001:282:-3\n")]);
        let err = Zaaps::load(Some(&dir)).expect_err("refused");
        assert!(err.contains(ZAAPS_FILE), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
