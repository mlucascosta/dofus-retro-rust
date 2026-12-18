//! A name for a new character (`AP`): syllables put together from three lists (spec 41 §3c). The lists are our own and
//! the draw takes a seed, so the same seed always gives the same name.

use crate::item_roll::ItemRng;

const START: [&str; 24] = [
    "bra", "cal", "dar", "el", "fen", "gor", "hal", "il", "jor", "kel", "lan", "mor", "nor", "or", "pal", "quen",
    "ron", "sal", "tor", "ul", "var", "wen", "yor", "zan",
];
const MIDDLE: [&str; 12] = ["a", "e", "i", "o", "u", "ar", "en", "il", "or", "an", "el", "ur"];
const END: [&str; 18] = [
    "dor", "mir", "nis", "rak", "sil", "tan", "vor", "wen", "bel", "dan", "gar", "lis", "mon", "nar", "rin", "sol",
    "tur", "zel",
];

/// The name drawn from `seed`: a start, up to two middles and an end, with a capital first letter.
pub fn compose(seed: u64) -> String {
    let mut rng = ItemRng::seeded(seed);
    let pick = |rng: &mut ItemRng, list: &[&'static str]| {
        list[usize::try_from(rng.range(0, list.len() as i64 - 1)).unwrap_or(0)]
    };
    let mut name = String::from(pick(&mut rng, &START));
    for _ in 0..rng.range(0, 2) {
        name.push_str(pick(&mut rng, &MIDDLE));
    }
    name.push_str(pick(&mut rng, &END));
    let mut letters = name.chars();
    letters.next().map(|c| c.to_ascii_uppercase().to_string() + letters.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_a_seed_is_always_the_same_and_always_a_good_name() {
        assert_eq!(compose(5), compose(5));
        let mut seen = std::collections::HashSet::new();
        for seed in 0..500 {
            let name = compose(seed);
            assert!(crate::characters::valid_name(&name), "{name}");
            assert!(name.chars().next().is_some_and(|c| c.is_ascii_uppercase()), "{name}");
            seen.insert(name);
        }
        assert!(seen.len() > 100, "the names differ: {}", seen.len());
    }
}
