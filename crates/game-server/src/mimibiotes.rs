//! Mimibiotes (spec 48 §12b): an object that puts the look of one piece of equipment on another. The host keeps the look
//! in the effect `969`, whose text is `<number>;<model>` in hexadecimal: the number names the object that gave its look
//! (kept in `Eaten` to be given back) and the model is the one the host looks like.

use std::collections::BTreeMap;

/// The model of the mimibiote.
pub const MODEL: u32 = 4;
/// The effect a host keeps the look in.
pub const EFFECT: u32 = 969;

/// Equipment types that take a look: hat, cape, backpack, shield (and the weapons, by the weapon sheet).
const TYPES: [u32; 4] = [16, 17, 81, 82];

/// Whether an object of type `kind` takes a look (`weapon`: the model has a weapon sheet).
pub fn takes_look(kind: u32, weapon: bool) -> bool {
    weapon || TYPES.contains(&kind)
}

fn is_look(entry: &str) -> bool {
    entry.split('#').next().and_then(|id| u32::from_str_radix(id, 16).ok()) == Some(EFFECT)
}

/// Whether the effect text carries a look.
pub fn has_look(effects: &str) -> bool {
    effects.split(',').any(is_look)
}

/// The number and the model of the look in the effect text.
pub fn look_of(effects: &str) -> Option<(u32, u32)> {
    let entry = effects.split(',').find(|e| is_look(e))?;
    let text = entry.split('#').nth(4)?;
    let (number, model) = text.split_once(';')?;
    Some((u32::from_str_radix(number, 16).ok()?, u32::from_str_radix(model, 16).ok()?))
}

/// The effect text with the look `number`/`model` added.
pub fn put_look(effects: &str, number: u32, model: u32) -> String {
    let entry = format!("{EFFECT:x}#0#0#0#{number:x};{model:x}");
    if effects.is_empty() {
        entry
    } else {
        format!("{effects},{entry}")
    }
}

/// The effect text without the look.
pub fn take_look(effects: &str) -> String {
    effects.split(',').filter(|e| !e.is_empty() && !is_look(e)).collect::<Vec<_>>().join(",")
}

/// The objects whose look sits on a host: number to (model, effect text). Kept in memory; a number the table does
/// not know gives back a new object of the model. Kept in the store (`eaten` table).
#[derive(Debug, Default)]
pub struct Eaten {
    next: u32,
    kept: BTreeMap<u32, (u32, String)>,
}

impl Eaten {
    /// First number handed out: far from the numbers of real objects.
    const FIRST: u32 = 0x4000_0000;

    /// Keeps an object and returns its number.
    pub fn keep(&mut self, model: u32, effects: &str) -> u32 {
        let number = Self::FIRST + self.next;
        self.next += 1;
        self.kept.insert(number, (model, effects.to_owned()));
        number
    }

    /// The kept objects as rows for the store.
    pub fn rows(&self) -> Vec<store::gifts::EatenRow> {
        self.kept
            .iter()
            .map(|(&number, (model, effects))| store::gifts::EatenRow {
                number,
                model: *model,
                effects: effects.clone(),
            })
            .collect()
    }

    /// Takes the kept objects back from the rows the store kept; the next number goes past the highest one.
    pub fn with_rows(mut self, rows: &[store::gifts::EatenRow]) -> Self {
        self.kept = rows.iter().map(|r| (r.number, (r.model, r.effects.clone()))).collect();
        self.next = rows.iter().map(|r| r.number.saturating_sub(Self::FIRST) + 1).max().unwrap_or(0);
        self
    }

    pub fn give_back(&mut self, number: u32) -> Option<(u32, String)> {
        self.kept.remove(&number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_is_written_read_and_taken_off() {
        let host = "76#1#a#0#0d0+5,7b#1#2#0#0d0+1";
        let dressed = put_look(host, 0x4000_0001, 0x2a);
        assert!(has_look(&dressed) && !has_look(host));
        assert_eq!(look_of(&dressed), Some((0x4000_0001, 0x2a)));
        assert_eq!(take_look(&dressed), host);
        assert_eq!(put_look("", 1, 2), "3c9#0#0#0#1;2");
        assert_eq!(look_of(host), None);
    }

    #[test]
    fn eaten_objects_come_back_once_with_their_own_effects() {
        let mut eaten = Eaten::default();
        let a = eaten.keep(30, "76#1#a#0#0d0+5");
        let b = eaten.keep(31, "");
        assert_ne!(a, b);
        assert_eq!(eaten.give_back(a), Some((30, "76#1#a#0#0d0+5".into())));
        assert_eq!(eaten.give_back(a), None);
    }

    #[test]
    fn eaten_objects_go_to_rows_and_come_back_with_the_numbers_going_on() {
        let mut eaten = Eaten::default();
        let a = eaten.keep(30, "76#1#a#0#0d0+5");
        let b = eaten.keep(31, "");
        let mut back = Eaten::default().with_rows(&eaten.rows());
        assert_eq!(back.keep(32, ""), b + 1);
        assert_eq!(back.give_back(a), Some((30, "76#1#a#0#0d0+5".into())));
    }

    #[test]
    fn only_hats_capes_backpacks_shields_and_weapons_take_a_look() {
        assert!(takes_look(16, false) && takes_look(17, false) && takes_look(81, false) && takes_look(82, false));
        assert!(takes_look(6, true));
        assert!(!takes_look(1, false) && !takes_look(9, false));
    }
}
