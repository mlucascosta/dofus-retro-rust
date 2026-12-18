//! The stats of a new object (spec 48 §9): the game rolls each entry of the effect text of the model and writes the
//! text of the object with the rolled values. Weapon effects are not rolled as stats; they are kept as they are.

/// Effects of the weapons (damage, steal, heal): kept in the object, not rolled as a stat.
const WEAPON_EFFECTS: [i64; 12] = [91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 108];
/// Effects that are kept like a weapon effect and also rolled as a stat.
const KEPT_AND_ROLLED: [i64; 4] = [110, 139, 605, 614];
/// The id the game folds 112 into (damage).
const DAMAGE: i64 = 121;
/// The text stat a weapon of type 1 to 8 keeps from its model (spec 48 §9). A lost fight spends it (spec 41 §15).
const RESISTANCE: i64 = 812;

/// What a lost fight does to the resistance text of a worn weapon.
#[derive(Debug, PartialEq, Eq)]
pub enum ResistanceWear {
    /// The text has no resistance entry, so the weapon stays as it is.
    Untouched,
    /// One resistance was taken off. The string is the effect text afterwards.
    Lowered(String),
    /// The resistance reached zero, so the weapon is gone.
    Broken,
}

/// The shape of the resistance text the object stores.
enum ResistanceShape {
    /// `32c#0#0#0#value`, the text a new weapon keeps.
    Stored,
    /// `32c#value#0#0#0#value`, the text named in spec 48 §9.
    Named,
}

/// The resistance value of one effect entry, when it is the resistance text and not a rolled stat.
fn resistance_entry(entry: &str) -> Option<(i64, ResistanceShape)> {
    let fields: Vec<&str> = entry.split('#').collect();
    let id = i64::from_str_radix(fields.first()?, 16).ok()?;
    if id != RESISTANCE {
        return None;
    }
    let hex = |text: &str| i64::from_str_radix(text, 16).ok();
    if fields.len() == 5
        && fields[1] == "0"
        && fields[2] == "0"
        && fields[3] == "0"
        && !fields[4].contains('d')
        && !fields[4].contains('+')
    {
        return Some((hex(fields[4])?, ResistanceShape::Stored));
    }
    if fields.len() == 6 && fields[2] == "0" && fields[3] == "0" && fields[4] == "0" && fields[1] == fields[5] {
        return Some((hex(fields[1])?, ResistanceShape::Named));
    }
    None
}

fn write_resistance(shape: ResistanceShape, value: i64) -> String {
    match shape {
        ResistanceShape::Stored => format!("32c#0#0#0#{value:x}"),
        ResistanceShape::Named => format!("32c#{value:x}#0#0#0#{value:x}"),
    }
}

/// Takes one off the resistance text of `effects` (effect 812). At 1 or less the weapon breaks. A rolled stat of the
/// same id, and every other effect, stay. No resistance text leaves the object untouched (spec 41 §15, spec 48 §11).
pub fn wear_resistance(effects: &str) -> ResistanceWear {
    let parts: Vec<&str> = effects.split(',').filter(|part| !part.is_empty()).collect();
    let Some(at) = parts.iter().position(|part| resistance_entry(part).is_some()) else {
        return ResistanceWear::Untouched;
    };
    let Some((value, shape)) = resistance_entry(parts[at]) else {
        return ResistanceWear::Untouched;
    };
    if value <= 1 {
        return ResistanceWear::Broken;
    }
    let next = write_resistance(shape, value - 1);
    let mut out = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        if index == at {
            out.push(next.clone());
        } else {
            out.push((*part).to_owned());
        }
    }
    ResistanceWear::Lowered(out.join(","))
}

/// Item types the game creates by their own rules (pets, certificates, soul stones, breeding and living items,
/// quests): their text stays the one of the model (spec 48 §11).
const OWN_RULES_TYPES: [u32; 8] = [18, 24, 77, 83, 85, 93, 97, 113];
/// The certificates of the twelve class doubles: a new one carries the date it was made (effect 805).
pub const CLASS_DOUBLE_CERTIFICATES: std::ops::RangeInclusive<u32> = 10289..=10300;
/// The one extra model that gets the date text of a certificate, of the type of the quest objects.
const DATED_EXTRA: u32 = 6653;
/// The models of the incarnation weapons: a new one starts with its incarnation level text (effect 962) at 1.
pub const INCARNATION_WEAPONS: [u32; 9] = [9544, 9545, 9546, 9547, 9548, 10125, 10126, 10127, 10133];
/// The quest object type the dated certificates belong to.
const QUEST_KIND: u32 = 24;
/// The text of the level of an incarnation weapon: effect 962 at level 1.
const INCARNATION_LEVEL: &str = "3c2#3c2#0#1";
/// Class item sets: the object keeps the effect text of the model, with no roll (spec 48 §9).
pub const CLASS_ITEM_SETS: std::ops::RangeInclusive<u32> = 81..=92;

/// A small seeded source for the rolls of a creation (splitmix64).
#[derive(Debug, Clone)]
pub struct ItemRng(u64);

impl ItemRng {
    pub fn seeded(seed: u64) -> Self {
        ItemRng(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform from `min` to `max` (both included); 0 when `max < min`, as the game does.
    pub fn range(&mut self, min: i64, max: i64) -> i64 {
        if max < min {
            return 0;
        }
        let span = (max - min) as u64 + 1;
        min + (self.next_u64() % span) as i64
    }
}

/// How a roll of a die text can fail.
enum JetError {
    /// A part is missing: the game keeps the value 1.
    Short,
    /// A number does not read: the roll is -1 (which the stat drops).
    NotNumber,
}

/// The roll of `NdF+S`: `N` rolls of 1 to `F`, plus `S`; with `F = 0` and `S = 0` one roll of 0 to `N`.
fn roll_die(text: &str, rng: &mut ItemRng) -> Result<i64, JetError> {
    let number = |s: &str| s.trim().parse::<i64>().map_err(|_| JetError::NotNumber);
    let mut by_d = text.split('d');
    let dice = number(by_d.next().unwrap_or(""))?;
    let rest = by_d.next().ok_or(JetError::Short)?;
    let mut by_plus = rest.split('+');
    let faces = number(by_plus.next().unwrap_or(""))?;
    let add = number(by_plus.next().ok_or(JetError::Short)?)?;
    let mut total = 0;
    if faces == 0 && add == 0 {
        total += rng.range(0, dice);
    } else {
        for _ in 0..dice {
            total += rng.range(1, faces);
        }
    }
    Ok(total + add)
}

/// The value of one entry: its die, or with `perfect` its maximum (its minimum when the maximum is 0).
fn entry_value(fields: &[&str], perfect: bool, rng: &mut ItemRng) -> i64 {
    let Some(die) = fields.get(4) else { return 1 };
    let rolled = match roll_die(die, rng) {
        Ok(v) => v,
        Err(JetError::Short) => return 1,
        Err(JetError::NotNumber) => -1,
    };
    if !perfect {
        return rolled;
    }
    let hex = |i: usize| fields.get(i).and_then(|x| i64::from_str_radix(x, 16).ok());
    match (hex(1), hex(2)) {
        (Some(min), Some(max)) => {
            if max != 0 {
                max
            } else {
                min
            }
        }
        _ => rolled,
    }
}

/// The stats of the object, by the rule of the game's map: adding to an absent id needs a positive value; a sum of 0 or
/// less removes the id. Kept in the order the game walks its map (bucket of the id, then entry order).
#[derive(Debug, Default)]
struct StatMap(Vec<(i64, i64)>);

impl StatMap {
    fn add(&mut self, id: i64, value: i64) {
        let id = if id == 112 { DAMAGE } else { id };
        let at = self.0.iter().position(|(i, _)| *i == id);
        match at {
            None => {
                if value > 0 {
                    self.0.push((id, value));
                }
            }
            Some(k) => {
                let sum = self.0[k].1 + value;
                if sum <= 0 {
                    self.0.remove(k);
                } else {
                    self.0[k].1 = sum;
                }
            }
        }
    }

    /// The entries in the walk order of the game's table (16 buckets, doubling when over 75 % full).
    fn walk(&self) -> Vec<(i64, i64)> {
        let mut size = 16usize;
        while self.0.len() * 4 > size * 3 {
            size *= 2;
        }
        let mut entries = self.0.clone();
        entries.sort_by_key(|(id, _)| (*id as usize) & (size - 1)); // stable: ties keep the entry order
        entries
    }
}

/// The effect text of a new object of an item of type `kind` whose model has the effect text `base`: each stat rolled
/// (or its maximum with `perfect`), weapon effects kept. Types the game makes by their own rules keep `base`.
pub fn roll_effects(kind: u32, base: &str, perfect: bool, rng: &mut ItemRng) -> String {
    // a new pet has no characteristic of its model (spec 52 §6); only its state exists, shown at the first use
    if kind == crate::pets::PET_KIND && !perfect {
        return String::new();
    }
    if base.is_empty() || OWN_RULES_TYPES.contains(&kind) {
        return base.to_owned();
    }
    let mut kept = Vec::new();
    let mut texts = Vec::new();
    let mut stats = StatMap::default();
    for entry in base.split(',').filter(|e| !e.is_empty()) {
        let fields: Vec<&str> = entry.split('#').collect();
        let Some(id) = i64::from_str_radix(fields[0], 16).ok() else { continue };
        if (1..=8).contains(&kind) && id == RESISTANCE {
            texts.push(format!("{:x}#0#0#0#{}", id, fields.get(1).copied().unwrap_or("")));
        }
        let weapon = WEAPON_EFFECTS.contains(&id);
        if weapon || KEPT_AND_ROLLED.contains(&id) {
            if let (Some(min), Some(max), Some(die)) = (fields.get(1), fields.get(2), fields.get(4)) {
                kept.push(format!("{id:x}#{min}#{max}#0#{die}"));
            }
        }
        if weapon {
            continue;
        }
        stats.add(id, entry_value(&fields, perfect, rng));
    }
    let mut out: Vec<String> = texts;
    out.extend(kept);
    for (id, value) in stats.walk() {
        if id == 615 {
            out.push(format!("{id:x}#0#0#{value:x}"));
        } else {
            out.push(format!("{id:x}#{value:x}#0#0#0d0+{value}"));
        }
    }
    out.join(",")
}

/// `325#<year>#<month and day>#<hour and minute>`, each number in hexadecimal: the date text of a dated certificate, with
/// the month counted from 0 and the month and day written as one number (`month * 100 + day`), and the hour and minute
/// as one number too (`hour * 100 + minute`). UTC, from the server clock in milliseconds.
fn date_text(clock_ms: u64) -> String {
    let (year, month, day) = crate::chat::civil_date(clock_ms);
    let minutes = clock_ms / 60_000;
    let (hour, minute) = ((minutes / 60) % 24, minutes % 60);
    format!("325#{year:x}#{:x}#{:x}", month * 100 + day, hour * 100 + minute)
}

/// The effect text of a new object of the model `model` and the type `kind`, the one `Inventories::create` writes: the
/// certificates of the class doubles get their date (spec 48 §9, `clock_ms` the server clock), an incarnation weapon gets its
/// level text after its kept effects, and every other model is rolled by `roll_effects`.
pub fn new_effects(model: u32, kind: u32, base: &str, perfect: bool, clock_ms: u64, rng: &mut ItemRng) -> String {
    if kind == QUEST_KIND && (CLASS_DOUBLE_CERTIFICATES.contains(&model) || model == DATED_EXTRA) {
        return date_text(clock_ms);
    }
    let rolled = roll_effects(kind, base, perfect, rng);
    if !INCARNATION_WEAPONS.contains(&model) {
        return rolled;
    }
    // the level text goes after the kept effects (those with a die: `id#min#max#0#die`) and before the rolled stats
    let mut parts: Vec<&str> = rolled.split(',').filter(|p| !p.is_empty()).collect();
    let kept = parts
        .iter()
        .take_while(|p| {
            let id = p.split('#').next().and_then(|id| i64::from_str_radix(id, 16).ok());
            id == Some(RESISTANCE) || (id.is_some_and(|id| WEAPON_EFFECTS.contains(&id)) && !p.contains("#0#0#0d0+"))
        })
        .count();
    parts.insert(kept, INCARNATION_LEVEL);
    parts.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng() -> ItemRng {
        ItemRng::seeded(7)
    }

    #[test]
    fn a_fixed_die_gives_its_add_and_a_range_stays_inside() {
        let text = roll_effects(9, "76#1#a#0#0d0+5", false, &mut rng());
        assert_eq!(text, "76#5#0#0#0d0+5");
        for seed in 0..200 {
            let t = roll_effects(9, "7b#1#a#0#1d10+0", false, &mut ItemRng::seeded(seed));
            let v = i64::from_str_radix(t.split('#').nth(1).unwrap(), 16).unwrap();
            assert!((1..=10).contains(&v), "{t}");
        }
    }

    #[test]
    fn two_dice_sum_and_every_value_of_a_range_comes_out() {
        let mut seen = std::collections::HashSet::new();
        for seed in 0..400 {
            let t = roll_effects(9, "7b#1#a#0#2d3+1", false, &mut ItemRng::seeded(seed));
            seen.insert(i64::from_str_radix(t.split('#').nth(1).unwrap(), 16).unwrap());
        }
        assert_eq!(seen, (3..=7).collect());
    }

    #[test]
    fn the_zero_dice_form_rolls_from_zero_to_the_count() {
        let mut seen = std::collections::HashSet::new();
        for seed in 0..300 {
            let mut r = ItemRng::seeded(seed);
            seen.insert(roll_die("3d0+0", &mut r).ok().unwrap());
        }
        assert_eq!(seen, (0..=3).collect());
    }

    #[test]
    fn perfect_takes_the_maximum_or_the_minimum_when_the_maximum_is_zero() {
        assert_eq!(roll_effects(9, "7b#1#a#0#1d10+0", true, &mut rng()), "7b#a#0#0#0d0+10");
        assert_eq!(roll_effects(9, "7b#5#0#0#0d0+5", true, &mut rng()), "7b#5#0#0#0d0+5");
    }

    #[test]
    fn weapon_effects_are_kept_and_not_rolled_and_110_is_both() {
        let t = roll_effects(6, "64#1#5#0#1d5+0,6e#a#14#0#1d11+9,7b#1#2#0#1d2+0", false, &mut rng());
        let parts: Vec<&str> = t.split(',').collect();
        assert_eq!(parts[0], "64#1#5#0#1d5+0", "kept as it is, first");
        assert_eq!(parts[1], "6e#a#14#0#1d11+9", "110 is kept too");
        assert_eq!(parts.len(), 4, "plus the two stats (110 and 7b): {t}");
        assert!(parts[2..].iter().any(|p| p.starts_with("7b#")) && parts[2..].iter().any(|p| p.starts_with("6e#")));
    }

    #[test]
    fn a_missing_die_is_one_a_bad_number_is_dropped_and_112_is_damage() {
        assert_eq!(roll_effects(9, "7b#1#2#0", false, &mut rng()), "7b#1#0#0#0d0+1");
        assert_eq!(roll_effects(9, "7b#1#2#0#xd1+0", false, &mut rng()), "");
        assert_eq!(roll_effects(9, "70#1#2#0#0d0+4", false, &mut rng()), "79#4#0#0#0d0+4");
        assert_eq!(
            roll_effects(9, "7e#1#2#0#0d0+3,7e#1#2#0#0d0+4", false, &mut rng()),
            "7e#7#0#0#0d0+7",
            "same id adds"
        );
        assert_eq!(roll_effects(9, "7e#1#2#0#0d0+-3", false, &mut rng()), "", "negative new stat is dropped");
    }

    #[test]
    fn the_resistance_text_of_a_weapon_comes_first_and_special_types_keep_the_model_text() {
        let t = roll_effects(6, "32c#7#0#0#0d0+7", false, &mut rng());
        assert!(t.starts_with("32c#0#0#0#7,"), "{t}");
        assert_eq!(roll_effects(24, "7b#1#2#0#1d2+0", false, &mut rng()), "7b#1#2#0#1d2+0");
        // a new pet carries no characteristic of the model (spec 52 §6); a perfect one keeps the text for now
        assert_eq!(roll_effects(18, "7b#1#2#0#1d2+0", false, &mut rng()), "");
        assert_eq!(roll_effects(18, "7b#1#2#0#1d2+0", true, &mut rng()), "7b#1#2#0#1d2+0");
        assert_eq!(roll_effects(9, "", false, &mut rng()), "");
    }

    #[test]
    fn the_walk_order_is_the_bucket_of_the_id() {
        // 0x7b = 123 -> bucket 11; 0x76 = 118 -> bucket 6; 0x7d = 125 -> bucket 13
        let t = roll_effects(9, "7d#0#0#0#0d0+1,7b#0#0#0#0d0+1,76#0#0#0#0d0+1", false, &mut rng());
        let ids: Vec<&str> = t.split(',').map(|p| p.split('#').next().unwrap()).collect();
        assert_eq!(ids, ["76", "7b", "7d"]);
    }

    #[test]
    fn a_lost_fight_spends_one_resistance_and_zero_breaks_the_weapon() {
        assert_eq!(
            wear_resistance("32c#0#0#0#7,32c#7#0#0#0d0+7"),
            ResistanceWear::Lowered("32c#0#0#0#6,32c#7#0#0#0d0+7".into()),
            "the stored text goes down; the rolled stat stays"
        );
        assert_eq!(
            wear_resistance("76#5#0#0#0d0+5,32c#0#0#0#a"),
            ResistanceWear::Lowered("76#5#0#0#0d0+5,32c#0#0#0#9".into())
        );
        assert_eq!(
            wear_resistance("32c#10#0#0#0#10"),
            ResistanceWear::Lowered("32c#f#0#0#0#f".into()),
            "hex, the named form"
        );
        assert_eq!(wear_resistance("32c#0#0#0#1,76#5#0#0#0d0+5"), ResistanceWear::Broken);
        assert_eq!(wear_resistance("32c#0#0#0#0"), ResistanceWear::Broken);
        assert_eq!(
            wear_resistance("32c#7#0#0#0d0+7"),
            ResistanceWear::Untouched,
            "a rolled stat is not the resistance text"
        );
        assert_eq!(wear_resistance("76#5#0#0#0d0+5"), ResistanceWear::Untouched);
    }

    #[test]
    fn one_seed_gives_one_result() {
        let a = roll_effects(9, "7b#1#a#0#1d10+0,7e#1#a#0#1d10+0", false, &mut ItemRng::seeded(99));
        let b = roll_effects(9, "7b#1#a#0#1d10+0,7e#1#a#0#1d10+0", false, &mut ItemRng::seeded(99));
        assert_eq!(a, b);
    }

    #[test]
    fn a_dated_certificate_carries_the_date_it_was_made() {
        // 2026-12-17 13:45 UTC: year 0x7ea, month 11 (counted from 0) and day 17 as 1117 = 0x45d, 13:45 as 1345 = 0x541
        let ms = 1_797_515_100_000_u64;
        assert_eq!(civil_date_of(ms), (2026, 11, 17));
        assert_eq!(new_effects(10290, 24, "", false, ms, &mut rng()), "325#7ea#45d#541");
        assert_eq!(new_effects(6653, 24, "", false, ms, &mut rng()), "325#7ea#45d#541");
        assert_eq!(
            new_effects(10290, 9, "7b#1#1#0#0d0+1", false, ms, &mut rng()),
            "7b#1#0#0#0d0+1",
            "only the quest type"
        );
        assert_eq!(new_effects(10301, 24, "7b#1#1#0#0d0+1", false, ms, &mut rng()), "7b#1#1#0#0d0+1", "another model");
    }

    fn civil_date_of(ms: u64) -> (u32, u32, u32) {
        crate::chat::civil_date(ms)
    }

    #[test]
    fn an_incarnation_weapon_starts_at_level_1_after_its_kept_effects_and_before_its_stats() {
        let base = "64#1#5#0#1d5+0,7b#a#a#0#0d0+10";
        let text = new_effects(9544, 1, base, false, 0, &mut rng());
        let parts: Vec<&str> = text.split(',').collect();
        assert_eq!(parts[0], "64#1#5#0#1d5+0", "kept effect first: {text}");
        assert_eq!(parts[1], "3c2#3c2#0#1", "{text}");
        assert!(parts[2].starts_with("7b#"), "{text}");
        let plain = new_effects(9549, 1, base, false, 0, &mut rng());
        assert!(!plain.contains("3c2#3c2"), "another weapon has no level text");
    }
}
