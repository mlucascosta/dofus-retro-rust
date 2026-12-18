//! Obvijevans (spec 48 §12): an object that sits on a piece of equipment and changes its look. Its five effects are kept in
//! the effect text of the host: 970 the model the host looks like, 971 the level of the obvijevan, 972 the look it shows
//! (1 to 20), 973 the place and 974 its experience. The values are hexadecimal in the text. Everything here works on the
//! effect text; the session decides who may do what.

/// The effect numbers an obvijevan keeps on its host.
pub const LOOK_MODEL: u32 = 970;
pub const LEVEL: u32 = 971;
pub const SKIN: u32 = 972;
pub const PLACE: u32 = 973;
pub const EXPERIENCE: u32 = 974;

/// The experience an obvijevan keeps at most before it stops eating (the game's limit).
pub const MAX_EXPERIENCE: u32 = 500;

/// The looks an obvijevan can show.
pub const SKINS: std::ops::RangeInclusive<u32> = 1..=20;

/// The model of the obvijevan an equipment type gives back when it is taken off: amulet, ring, hat and cape.
pub fn model_for_type(kind: u32) -> Option<u32> {
    match kind {
        1 => Some(9255),
        9 => Some(9256),
        16 => Some(9234),
        17 => Some(9233),
        _ => None,
    }
}

fn effect_id(entry: &str) -> Option<u32> {
    u32::from_str_radix(entry.split('#').next()?, 16).ok()
}

fn value_of(entry: &str) -> Option<u32> {
    u32::from_str_radix(entry.split('#').nth(3)?, 16).ok()
}

fn with_value(entry: &str, value: u32) -> String {
    let mut parts: Vec<String> = entry.split('#').map(str::to_owned).collect();
    if parts.len() > 3 {
        parts[3] = format!("{value:x}");
    }
    parts.join("#")
}

/// Whether the effect text carries an obvijevan.
pub fn has_obvijevan(effects: &str) -> bool {
    effects.split(',').any(|e| effect_id(e).is_some_and(|id| (LOOK_MODEL..=EXPERIENCE).contains(&id)))
}

/// The host takes the obvijevan off: the effect text without the five effects, and the text of the obvijevan (the four
/// that stay with it: level, look, place and experience). None when there is no obvijevan to take, or nothing of it but
/// the model.
pub fn take_off(effects: &str) -> Option<(String, String)> {
    let mut host = Vec::new();
    let mut kept = Vec::new();
    for entry in effects.split(',').filter(|e| !e.is_empty()) {
        match effect_id(entry) {
            Some(LOOK_MODEL) => {}
            Some(LEVEL | SKIN | PLACE | EXPERIENCE) => kept.push(entry),
            _ => host.push(entry),
        }
    }
    if kept.is_empty() {
        return None;
    }
    Some((host.join(","), kept.join(",")))
}

/// The obvijevan eats an object of `level`: its experience grows by a third of the level (rounded down), unless it is
/// above the limit. The effect text as it is now; None when it has no experience effect.
pub fn feed(effects: &str, level: u32) -> Option<String> {
    let mut found = false;
    let out: Vec<String> = effects
        .split(',')
        .map(|e| match (effect_id(e), value_of(e)) {
            (Some(EXPERIENCE), Some(xp)) => {
                found = true;
                if xp > MAX_EXPERIENCE {
                    e.to_owned()
                } else {
                    with_value(e, xp + level / 3)
                }
            }
            _ => e.to_owned(),
        })
        .collect();
    found.then(|| out.join(","))
}

/// The obvijevan shows another look. None when the look is not one of the twenty or the host has no look effect.
pub fn set_skin(effects: &str, skin: u32) -> Option<String> {
    if !SKINS.contains(&skin) {
        return None;
    }
    let mut found = false;
    let out: Vec<String> = effects
        .split(',')
        .map(|e| {
            if effect_id(e) == Some(SKIN) {
                found = true;
                with_value(e, skin)
            } else {
                e.to_owned()
            }
        })
        .collect();
    found.then(|| out.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "7d#1#2#3#0d0+3,3ca#0#0#2b,3cb#0#0#1,3cc#0#0#5,3cd#0#0#a,3ce#0#0#1f4";

    #[test]
    fn the_four_equipment_types_give_back_their_own_obvijevan() {
        assert_eq!(model_for_type(1), Some(9255));
        assert_eq!(model_for_type(9), Some(9256));
        assert_eq!(model_for_type(16), Some(9234));
        assert_eq!(model_for_type(17), Some(9233));
        assert_eq!(model_for_type(2), None);
    }

    #[test]
    fn taking_it_off_splits_the_host_from_the_four_effects_that_stay_with_it() {
        assert!(has_obvijevan(HOST));
        let (host, obvi) = take_off(HOST).unwrap();
        assert_eq!(host, "7d#1#2#3#0d0+3");
        assert_eq!(obvi, "3cb#0#0#1,3cc#0#0#5,3cd#0#0#a,3ce#0#0#1f4");
        assert!(!has_obvijevan(&host));
        assert_eq!(take_off("7d#1#2#3#0d0+3"), None, "nothing on it");
        assert_eq!(take_off("3ca#0#0#2b"), None, "only the model of the look is not an obvijevan");
    }

    #[test]
    fn it_eats_a_third_of_the_level_up_to_the_limit() {
        let fed = feed(HOST, 100).unwrap();
        assert!(fed.contains("3ce#0#0#215"), "500 is not above the limit: it eats ({fed})");
        let fed = feed("3ce#0#0#a", 100).unwrap();
        assert_eq!(fed, "3ce#0#0#2b", "10 + 33");
        assert_eq!(feed("3ce#0#0#1f5", 100).unwrap(), "3ce#0#0#1f5", "501 is above the limit: it keeps what it has");
        assert_eq!(feed("7d#1#2#3", 100), None, "no experience effect");
    }

    #[test]
    fn the_look_is_one_to_twenty_and_only_changes_a_host_that_has_one() {
        assert_eq!(set_skin(HOST, 12).unwrap(), HOST.replace("3cc#0#0#5", "3cc#0#0#c"));
        assert_eq!(set_skin(HOST, 0), None);
        assert_eq!(set_skin(HOST, 21), None);
        assert!(set_skin(HOST, 20).is_some());
        assert_eq!(set_skin("7d#1#2#3", 5), None);
    }
}
