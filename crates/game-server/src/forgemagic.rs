//! Magic workshops (spec 48 §8): applying a rune to an item. The runes come from `runas.txt` (`model:weight:bonus`).
//! The rule is pure: the draws come from a closure, so a test can fix them.

/// The effect ids that are not stats of the item itself (who signed or changed it, the owner).
const SIGNED_BY: u32 = 985;
const OWNER: u32 = 987;
const BUILT_BY: u32 = 988;
/// The effects that take a characteristic away: an item with one of them is not forged.
const NEGATIVE: &[u32] = &[
    101, 116, 127, 145, 152, 153, 154, 155, 156, 157, 159, 162, 163, 168, 169, 171, 175, 177, 179, 215, 216, 217, 218,
    219, 245, 246, 247, 248, 249, 255, 256, 257, 258, 259,
];
/// The type of a rune, of a potion; the model of the signing rune.
pub const RUNE_TYPE: u32 = 78;
pub const POTION_TYPE: u32 = 26;
pub const SIGNING_RUNE: u32 = 7508;
/// The effect `112` (damage) is read as `121`.
const DAMAGE: u32 = 121;

/// The perícias of the magic workshops.
pub fn is_magic_skill(skill: u32) -> bool {
    matches!(skill, 1 | 113 | 115..=120 | 163..=169)
}

/// Whether the object type is the one the job of the workshop forges.
pub fn job_takes(job: u32, kind: u32) -> bool {
    match job {
        62 => matches!(kind, 10 | 11),
        63 => matches!(kind, 1 | 9),
        64 => matches!(kind, 16 | 17 | 81),
        43 => kind == 5,
        44 => kind == 6,
        45 => kind == 7,
        46 => kind == 8,
        47 => kind == 19,
        48 => kind == 2,
        49 => kind == 3,
        50 => kind == 4,
        _ => false,
    }
}

/// One rune: the characteristic it adds, its weight and its bonus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rune {
    pub characteristic: u32,
    weight_bits: u32,
    pub bonus: i32,
}

impl Rune {
    pub fn new(characteristic: u32, weight: f32, bonus: i32) -> Self {
        let characteristic = if characteristic == 112 { DAMAGE } else { characteristic };
        Rune { characteristic, weight_bits: weight.to_bits(), bonus }
    }

    pub fn weight(&self) -> f32 {
        f32::from_bits(self.weight_bits)
    }
}

/// The runes by model, in the order of the file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Runes(Vec<(u32, Rune)>);

impl Runes {
    /// Reads `model:weight:bonus` lines; `effects_of` gives the effect text of a model (its first effect is the
    /// characteristic). A rune whose model is unknown is skipped.
    pub fn parse(text: &str, effects_of: impl Fn(u32) -> Option<String>) -> Result<Self, String> {
        let mut runes = Vec::new();
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("runas.txt line {}: {what}", n + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 3 {
                return Err(bad("three fields expected"));
            }
            let model: u32 = f[0].parse().map_err(|_| bad("model is not a number"))?;
            let weight: f32 = f[1].parse().map_err(|_| bad("weight is not a number"))?;
            let bonus: i32 = f[2].parse().map_err(|_| bad("bonus is not a number"))?;
            let Some(first) = effects_of(model).and_then(|e| e.split('#').next().map(str::to_owned)) else { continue };
            let Ok(characteristic) = u32::from_str_radix(&first, 16) else { continue };
            runes.push((model, Rune::new(characteristic, weight, bonus)));
        }
        Ok(Runes(runes))
    }

    pub fn from_list(list: Vec<(u32, Rune)>) -> Self {
        Runes(list)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, model: u32) -> Option<Rune> {
        self.0.iter().find(|(m, _)| *m == model).map(|(_, r)| *r)
    }

    /// The first rune that adds the characteristic.
    fn of(&self, characteristic: u32) -> Option<Rune> {
        self.0.iter().map(|(_, r)| *r).find(|r| r.characteristic == characteristic)
    }

    /// The lightest rune that adds the characteristic (the first one on a tie).
    fn base(&self, characteristic: u32) -> Option<Rune> {
        let mut found: Option<Rune> = None;
        let mut weight = 999.0f32;
        for (_, r) in &self.0 {
            if r.characteristic == characteristic && weight > r.weight() {
                weight = r.weight();
                found = Some(*r);
            }
        }
        found
    }
}

/// One effect of the item as the text has it. A stat has a value; the others are kept as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    id: Option<u32>,
    value: i32,
    stat: bool,
    text: Option<String>,
}

/// The effects text of an item (`id#value###0d0+value,...`, numbers in hexadecimal).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stats(Vec<Entry>);

impl Stats {
    fn parse(text: &str) -> Self {
        let mut entries = Vec::new();
        for raw in text.split(',').filter(|e| !e.is_empty()) {
            let fields: Vec<&str> = raw.split('#').collect();
            let id = fields.first().and_then(|x| u32::from_str_radix(x, 16).ok());
            let field = |i: usize| fields.get(i).and_then(|x| i64::from_str_radix(x, 16).ok());
            let value = field(3).filter(|v| *v != 0).or_else(|| field(1));
            let stat = id.is_some() && value.is_some() && !matches!(id, Some(SIGNED_BY | OWNER | BUILT_BY));
            entries.push(Entry {
                id,
                value: value.and_then(|v| i32::try_from(v).ok()).unwrap_or(0),
                stat,
                text: Some(raw.to_owned()),
            });
        }
        Stats(entries)
    }

    fn encode(&self) -> String {
        let parts: Vec<String> = self
            .0
            .iter()
            .map(|e| match (&e.text, e.id) {
                (Some(t), _) => t.clone(),
                (None, id) => format!("{:x}#{:x}###0d0+{}", id.unwrap_or(0), e.value, e.value),
            })
            .collect();
        parts.join(",")
    }

    fn get(&self, id: u32) -> i32 {
        self.0.iter().find(|e| e.stat && e.id == Some(id)).map_or(0, |e| e.value)
    }

    /// Adds `delta` to a stat: a stat that falls to 0 or below goes away; a missing one is made only by a positive
    /// delta. Returns the value now.
    fn add(&mut self, id: u32, delta: i32) -> i32 {
        let at = self.0.iter().position(|e| e.stat && e.id == Some(id) && e.value != 0);
        match at {
            None => {
                if delta <= 0 {
                    return 0;
                }
                self.0.push(Entry { id: Some(id), value: delta, stat: true, text: None });
                delta
            }
            Some(i) => {
                let value = self.0[i].value + delta;
                if value <= 0 {
                    self.0.remove(i);
                    0
                } else {
                    self.0[i].value = value;
                    self.0[i].text = None;
                    value
                }
            }
        }
    }

    fn ids(&self) -> impl Iterator<Item = (u32, i32)> + '_ {
        self.0.iter().filter(|e| e.stat).filter_map(|e| e.id.map(|id| (id, e.value)))
    }
}

/// `XdY+Z`: the minimum `X+Z` and the maximum `X*Y+Z`. A part that is not a number gives -1; a text without its parts
/// is no jet (None).
fn jet_bounds(jet: &str) -> Option<(i32, i32)> {
    let (dice, rest) = jet.split_once('d')?;
    let (faces, add) = rest.split_once('+')?;
    let add = add.split('+').next().unwrap_or("");
    let (dice, faces, add) = (dice.parse::<i32>(), faces.parse::<i32>(), add.parse::<i32>());
    match (dice, faces, add) {
        (Ok(d), Ok(f), Ok(a)) => Some((d + a, d * f + a)),
        _ => Some((-1, -1)),
    }
}

/// One effect of the base text of the model: its id and its roll bounds (the fifth field).
#[derive(Debug, Clone, Copy)]
struct Original {
    id: u32,
    min: i32,
    max: i32,
}

fn originals(text: &str) -> Option<Vec<Original>> {
    let mut out = Vec::new();
    for raw in text.split(',').filter(|e| !e.is_empty()) {
        let fields: Vec<&str> = raw.split('#').collect();
        let id = u32::from_str_radix(fields.first()?, 16).ok()?;
        let (min, max) = jet_bounds(fields.get(4)?)?;
        out.push(Original { id, min, max });
    }
    Some(out)
}

/// The chances, in percent, of the three results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chances {
    pub critical: i32,
    pub neutral: i32,
    pub failure: i32,
}

fn to_byte(x: f64) -> i32 {
    i32::from((x as i32) as i8)
}

/// The three chances of applying `rune` to an item (the section 8 rule), or None when the game would stop on an error
/// (a roll that does not read, a maximum of 0).
fn chances(runes: &Runes, rune: &Rune, original: &[Original], actual: &Stats) -> Option<Chances> {
    let characteristic = rune.characteristic;
    let concerned = original.iter().rev().find(|o| o.id == characteristic);
    let j = actual.get(characteristic);
    let (min, max) = concerned.map_or((0, 1), |o| (o.min, o.max));
    // the game divides by this maximum; 0 aborts the forge and the item stays as it is (spec 48 §8)
    if concerned.is_some() && max == 0 {
        return None;
    }
    let p = rune.weight();
    let bonus = rune.bonus;
    let (mut g_min, mut g_max, mut g_actual, mut exotic) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (id, value) in actual.ids() {
        let base = runes.base(id);
        if let Some(b) = base {
            g_actual += b.weight() * value as f32;
        }
        if !original.iter().any(|o| o.id == id) {
            exotic += base.map_or(1.0, |b| b.weight()) * value as f32;
        }
    }
    for o in original {
        if let Some(b) = runes.base(o.id) {
            g_min += b.weight() * o.min as f32;
            g_max += b.weight() * o.max as f32;
        }
    }
    let pwr_rune = p / bonus as f32;
    let pwr_actual = j as f32 * pwr_rune;
    let pwr_max = max as f32 * pwr_rune;
    // `(actual / max) * 100 > n` is an integer division in the game: it is 0 until the actual reaches the maximum
    let reaches = |n: i32| j.checked_div(max).map(|q| q * 100 > n);
    let mut factor_jet: i32 = 47;
    let mut factor_object: i32 = 50;
    let level: f32 = 5.0;
    let state_jet_start = if max - min <= 0 { 0.0 } else { ((((j + bonus) - min) * 100) / (max - min)) as f32 };
    let mut state_jet: f32 = state_jet_start.max(60.0);
    let mut state_object: f32 =
        if g_max - g_min <= 0.0 { 0.0 } else { (((g_actual - g_min) * 100.0 / (g_max - g_min)) as f64).ceil() as f32 };
    if state_object < 15.0 {
        state_object = 15.0;
    }
    let mut success_jet = 1.0f32;
    let success_object: f32;
    let mut result: (i32, i32, i32);
    let split = |c: i32, neutral_now: i32| -> (i32, i32, i32) {
        let c = c.max(0);
        let n = if c > 50 {
            to_byte((100 - c) as f64)
        } else if c < 25 {
            to_byte((50 - (40 - c)) as f64)
        } else {
            neutral_now
        };
        (c, n, to_byte((100 - (n + c)) as f64))
    };
    let critical_of = |success_jet: f32, success_object: f32| -> i32 {
        to_byte(f64::from((100.0 - (success_jet + success_object + level)).ceil()))
    };
    if concerned.is_none() {
        if p < 50.0 {
            factor_jet = 40;
            factor_object = 54;
            state_jet = 100.0;
        }
        if p <= 3.0 && reaches(65)? && pwr_rune == 1.0 {
            state_jet = 150.0;
        }
        state_object = ((15.0 + pwr_actual + p * 3.0) as f64).ceil() as f32;
        if state_jet >= 80.0 {
            success_jet = factor_jet as f32 * state_jet / 100.0;
        }
        success_object = factor_object as f32 * state_object / 100.0;
        result = split(critical_of(success_jet, success_object), 50);
        if p > 50.0 {
            result = (1, 0, 99);
        }
        if exotic >= 101.0 {
            result = (0, 0, 100);
        }
    } else if pwr_actual + p > pwr_max && pwr_actual + p < 101.0 {
        factor_jet = 60;
        factor_object = 54;
        state_jet = 100.0;
        if p <= 3.0 && reaches(65)? && pwr_rune == 1.0 {
            state_jet = 150.0;
        }
        if p <= 3.0 && reaches(80)? && pwr_rune == 1.0 {
            state_jet = 300.0;
        }
        if p <= 3.0 && reaches(85)? && pwr_rune == 3.0 {
            state_jet = 200.0;
        }
        if state_jet >= 80.0 {
            success_jet = factor_jet as f32 * state_jet / 100.0;
        }
        success_object = if state_object >= 50.0 { factor_object as f32 * state_object / 100.0 } else { state_object };
        result = split(critical_of(success_jet, success_object), 50);
        if result.0 > 25 {
            result = (25, 25, 50);
        }
        if result.0 <= 1 {
            result = (1, 22, 77);
        }
    } else {
        if p <= 3.0 && reaches(65)? && pwr_rune == 1.0 {
            state_jet = 150.0;
        }
        if p <= 3.0 && reaches(80)? && pwr_rune == 1.0 {
            state_jet = 300.0;
        }
        if p <= 3.0 && reaches(85)? && pwr_rune == 3.0 {
            state_jet = 200.0;
        }
        success_jet = if state_jet >= 52.0 { factor_jet as f32 * state_jet / 100.0 } else { state_jet / 4.0 };
        success_object = if state_object >= 50.0 { factor_object as f32 * state_object / 100.0 } else { state_object };
        result = split(critical_of(success_jet, success_object), 50);
        if result.0 < 15 {
            result = (15, 50, 35);
        }
    }
    if pwr_actual + p > pwr_max && pwr_actual + p >= 101.0 {
        result = (0, 0, 100);
    }
    Some(Chances { critical: result.0, neutral: result.1, failure: result.2 })
}

/// What a rune did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Critical,
    Neutral,
    Failure,
}

/// The new item after a rune: its effects text, its well, and what happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forged {
    pub kind: Kind,
    pub effects: String,
    pub well: i32,
    pub chances: Chances,
}

/// The effects the item may lose: those that have a rune, the ones above the original first. `blacklist` is the neutral
/// result's list (it also leaves out the characteristic of the rune).
fn to_lose(
    runes: &Runes,
    rune: &Rune,
    actual: &Stats,
    original: &[Original],
    blacklist: Option<&[u32]>,
) -> Vec<(u32, i32)> {
    let (mut high, mut low) = (Vec::new(), Vec::new());
    for (id, value) in actual.ids() {
        if id == SIGNED_BY || id == BUILT_BY {
            continue;
        }
        let Some(r1) = runes.of(id) else { continue };
        if blacklist.is_some_and(|b| r1.characteristic == rune.characteristic || b.contains(&id)) {
            continue;
        }
        let (mut exist, mut over) = (false, false);
        for o in original.iter().filter(|o| o.id == id) {
            exist = true;
            let weight = runes.base(id).map_or(1.0, |b| b.weight());
            if weight * value as f32 > weight * o.max as f32 {
                over = true;
            }
        }
        if !exist || over {
            high.push((id, value));
        } else {
            low.push((id, value));
        }
    }
    if high.is_empty() {
        low
    } else {
        high
    }
}

fn below_range(draw: &mut dyn FnMut(u32) -> u32, a: i32, b: i32) -> i32 {
    if b < a {
        0
    } else {
        draw((b - a + 1) as u32) as i32 + a
    }
}

/// Applies `rune` to the item whose effects are `effects` (base text `base`) with the well `well`. `draw(n)` gives a
/// number in `0..n`. None when the game would stop on an error.
pub fn forge(
    runes: &Runes,
    rune: &Rune,
    base: &str,
    effects: &str,
    well: i32,
    draw: &mut dyn FnMut(u32) -> u32,
) -> Option<Forged> {
    let original = originals(base)?;
    let mut stats = Stats::parse(effects);
    let chances = chances(runes, rune, &original, &stats)?;
    let total = chances.critical.max(0) + chances.neutral.max(0) + chances.failure.max(0);
    if total <= 0 {
        return None;
    }
    let at = draw(total as u32) as i32;
    let kind = if at < chances.critical.max(0) {
        Kind::Critical
    } else if at < chances.critical.max(0) + chances.neutral.max(0) {
        Kind::Neutral
    } else {
        Kind::Failure
    };
    let p = rune.weight();
    if kind == Kind::Critical {
        stats.add(rune.characteristic, rune.bonus);
        return Some(Forged { kind, effects: stats.encode(), well, chances });
    }
    let mut well = well;
    let mut loss = p;
    if well > 0 {
        well = (well as f32 - loss).round_ties_up();
    }
    if well < 0 {
        loss = -well as f32;
        well = 0;
    }
    if well > 0 {
        well = (well as f32 - loss).round_ties_up();
    }
    let mut cancel = false;
    if kind == Kind::Neutral {
        let entries = stats.0.len();
        cancel = entries == 0 || (entries == 1 && stats.0[0].id == Some(rune.characteristic));
    }
    if !cancel {
        let mut blacklist: Vec<u32> = Vec::new();
        let neutral = kind == Kind::Neutral;
        let list = |stats: &Stats, blacklist: &[u32]| {
            to_lose(runes, rune, stats, &original, if neutral { Some(blacklist) } else { None })
        };
        let mut candidates = list(&stats, &blacklist);
        while loss > 0.0 && !candidates.is_empty() {
            let (id, value) = candidates[draw(candidates.len() as u32) as usize];
            let Some(r) = runes.base(id) else { break };
            let jet_rune = r.weight() * r.bonus as f32;
            let jet_weight = r.weight() * value as f32;
            let blocked = neutral && {
                let k = if p > 50.0 {
                    20.0
                } else if p >= 10.0 {
                    50.0
                } else {
                    100.0
                };
                let broke = (10.0 + (p * k) / jet_rune).round_ties_up();
                below_range(draw, 1, 100) > broke
            };
            if blocked {
                blacklist.push(id);
            } else {
                let lose = below_range(draw, 1, (loss / jet_rune).ceil() as i32);
                let mut old = stats.get(id);
                let now = stats.add(id, -lose);
                old -= lose;
                loss -= jet_weight - r.weight() * now as f32;
                if old < 0 {
                    loss += -old as f32 * r.weight();
                }
            }
            candidates = list(&stats, &blacklist);
        }
        well = -(loss.ceil() as i32);
    }
    if well < 0 {
        well = 0;
    }
    if kind == Kind::Neutral && !cancel {
        stats.add(rune.characteristic, rune.bonus);
    }
    Some(Forged { kind, effects: stats.encode(), well, chances })
}

/// Whether an item has any characteristic that is negative (it is not forged).
pub fn has_negative(effects: &str) -> bool {
    Stats::parse(effects).ids().any(|(id, _)| NEGATIVE.contains(&id))
}

/// The experience of the job for a rune of weight `weight` on an item of level `level`.
pub fn experience(level: u32, weight: f32) -> u64 {
    let w = weight.floor() as u32;
    match level {
        0..=1 => {
            if w <= 10 {
                10
            } else if w <= 50 {
                25
            } else {
                50
            }
        }
        2..=25 => {
            if w <= 10 {
                10
            } else {
                50
            }
        }
        26..=50 => match w {
            0..=1 => 10,
            2..=10 => 25,
            11..=50 => 50,
            _ => 100,
        },
        51..=75 => match w {
            0..=3 => 25,
            4..=10 => 50,
            11..=50 => 100,
            _ => 250,
        },
        76..=100 => match w {
            0..=3 => 50,
            4..=10 => 100,
            11..=50 => 250,
            _ => 500,
        },
        101..=125 => match w {
            0..=3 => 100,
            4..=10 => 250,
            11..=50 => 500,
            _ => 1000,
        },
        126..=150 => {
            if w <= 10 {
                250
            } else {
                1000
            }
        }
        151..=175 => match w {
            0..=1 => 250,
            2..=10 => 500,
            _ => 1000,
        },
        _ => {
            if w <= 1 {
                500
            } else {
                1000
            }
        }
    }
}

trait RoundUp {
    fn round_ties_up(self) -> i32;
}

impl RoundUp for f32 {
    /// Java's `Math.round` for a float: the nearest, a half going up.
    fn round_ties_up(self) -> i32 {
        (self + 0.5).floor() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Strength (118 = 0x76) runes of weight 1 and 3, vitality (125 = 0x7d) weight 1, and a heavy one.
    fn runes() -> Runes {
        Runes::from_list(vec![
            (1, Rune::new(118, 1.0, 1)),
            (2, Rune::new(118, 3.0, 3)),
            (3, Rune::new(125, 1.0, 1)),
            (4, Rune::new(111, 100.0, 1)),
        ])
    }

    const BASE: &str = "76#a#14#0#1d11+9";

    fn scripted(values: &[u32]) -> impl FnMut(u32) -> u32 + '_ {
        let mut at = 0;
        move |n| {
            let v = values.get(at).copied().unwrap_or(0);
            at += 1;
            v % n
        }
    }

    fn chances_of(rune: u32, effects: &str) -> Chances {
        let runes = runes();
        let r = runes.get(rune).unwrap();
        chances(&runes, &r, &originals(BASE).unwrap(), &Stats::parse(effects)).unwrap()
    }

    #[test]
    fn the_normal_case_gives_the_chances_of_the_two_states() {
        // strength 15 of 10..20, rune weight 1: state of the roll 60, state of the item 50
        assert_eq!(chances_of(1, "76#f###0d0+15"), Chances { critical: 42, neutral: 50, failure: 8 });
    }

    #[test]
    fn a_characteristic_the_item_does_not_have_is_the_exotic_case() {
        assert_eq!(chances_of(3, "76#f###0d0+15"), Chances { critical: 46, neutral: 50, failure: 4 });
        // a heavy exotic rune is almost sure to fail
        assert_eq!(chances_of(4, "76#f###0d0+15"), Chances { critical: 1, neutral: 0, failure: 99 });
    }

    #[test]
    fn an_original_effect_whose_maximum_is_zero_stops_the_forge() {
        // spec 48 §8: the game divides by the maximum of the rune's own effect and aborts at 0
        let r = Runes::from_list(vec![(1, Rune::new(118, 1.0, 1)), (2, Rune::new(118, 10.0, 1))]);
        let base = "76#0#0#0#0d0+0";
        let effects = "76#0###0d0+0";
        assert!(forge(&r, &r.get(1).unwrap(), base, effects, 4, &mut scripted(&[0])).is_none());
        assert!(forge(&r, &r.get(2).unwrap(), base, effects, 4, &mut scripted(&[0])).is_none());
        // a maximum of 0 on another effect does not stop a rune of a different characteristic
        let other = Runes::from_list(vec![(3, Rune::new(125, 1.0, 1))]);
        let out = forge(&other, &other.get(3).unwrap(), base, effects, 0, &mut scripted(&[0])).unwrap();
        assert_eq!(out.kind, Kind::Critical);
    }

    #[test]
    fn at_the_maximum_the_overmax_case_cuts_the_chances_and_at_100_weight_nothing_works() {
        // the critical value wraps in the byte like the game's, then the overmax cut makes it 25/25/50
        assert_eq!(chances_of(1, "76#14###0d0+20"), Chances { critical: 25, neutral: 25, failure: 50 });
        assert_eq!(chances_of(1, "76#64###0d0+100"), Chances { critical: 0, neutral: 0, failure: 100 });
    }

    #[test]
    fn the_draw_picks_the_result_by_the_chances_in_the_order_critical_neutral_failure() {
        let r = runes();
        let rune = r.get(1).unwrap();
        let go = |first: u32| forge(&r, &rune, BASE, "76#f###0d0+15", 0, &mut scripted(&[first]));
        assert_eq!(go(41).unwrap().kind, Kind::Critical);
        assert_eq!(go(42).unwrap().kind, Kind::Neutral);
        assert_eq!(go(91).unwrap().kind, Kind::Neutral);
        assert_eq!(go(92).unwrap().kind, Kind::Failure);
    }

    #[test]
    fn a_critical_success_adds_the_bonus_and_keeps_the_well() {
        let r = runes();
        let rune = r.get(1).unwrap();
        let out = forge(&r, &rune, BASE, "76#f###0d0+15,7d#3###0d0+3", 7, &mut scripted(&[0])).unwrap();
        assert_eq!(out.kind, Kind::Critical);
        assert_eq!(out.effects, "76#10###0d0+16,7d#3###0d0+3");
        assert_eq!(out.well, 7);
    }

    #[test]
    fn a_neutral_success_takes_one_point_from_the_other_characteristic_and_adds_the_bonus() {
        let r = runes();
        let rune = r.get(1).unwrap();
        // draws: the result, the stat to lose, the roll against the break chance, the points
        let out = forge(&r, &rune, BASE, "76#f###0d0+15,7d#3###0d0+3", 0, &mut scripted(&[50, 0, 0, 0])).unwrap();
        assert_eq!(out.kind, Kind::Neutral);
        assert_eq!(out.effects, "76#10###0d0+16,7d#2###0d0+2");
        assert_eq!(out.well, 0);
    }

    #[test]
    fn a_neutral_success_on_an_item_with_only_that_characteristic_changes_nothing() {
        let r = runes();
        let rune = r.get(1).unwrap();
        let out = forge(&r, &rune, BASE, "76#f###0d0+15", 5, &mut scripted(&[50])).unwrap();
        assert_eq!(out.kind, Kind::Neutral);
        assert_eq!(out.effects, "76#f###0d0+15", "cancelled: no loss and no gain");
        assert_eq!(out.well, 3, "the well goes down twice by the weight");
    }

    #[test]
    fn a_failure_takes_points_until_the_weight_is_paid_and_gives_nothing() {
        let r = runes();
        let rune = r.get(2).unwrap();
        // weight 3, vitality 5 loses 1 point a time (the draws give the least): three rounds
        let out = forge(&r, &rune, BASE, "76#f###0d0+15,7d#5###0d0+5", 0, &mut scripted(&[99])).unwrap();
        assert_eq!(out.kind, Kind::Failure);
        assert!(out.effects.contains("7d#2###0d0+2"), "{}", out.effects);
        assert!(out.effects.starts_with("76#f###0d0+15"));
        assert_eq!(out.well, 0);
        // a well of 2 pays two of the three points
        let out = forge(&r, &rune, BASE, "76#f###0d0+15,7d#5###0d0+5", 2, &mut scripted(&[99])).unwrap();
        assert!(out.effects.contains("7d#4###0d0+4"), "{}", out.effects);
    }

    #[test]
    fn a_stat_that_falls_to_zero_goes_away() {
        let r = runes();
        let rune = r.get(2).unwrap();
        let out = forge(&r, &rune, BASE, "76#f###0d0+15,7d#1###0d0+1", 0, &mut scripted(&[99])).unwrap();
        // the vitality is paid first (it is not in the original), the rest of the weight comes from the strength
        assert_eq!(out.effects, "76#d###0d0+13");
    }

    #[test]
    fn the_same_draws_give_the_same_item() {
        let r = runes();
        let rune = r.get(1).unwrap();
        let a = forge(&r, &rune, BASE, "76#f###0d0+15,7d#3###0d0+3", 0, &mut scripted(&[60, 0, 5, 0]));
        let b = forge(&r, &rune, BASE, "76#f###0d0+15,7d#3###0d0+3", 0, &mut scripted(&[60, 0, 5, 0]));
        assert_eq!(a, b);
    }

    #[test]
    fn the_rune_file_reads_its_characteristic_from_the_effects_of_the_model() {
        let effects = |m: u32| match m {
            10 => Some("76#1#0#0#0d0+1".to_owned()),
            11 => Some("70#1#0#0#0d0+1".to_owned()),
            _ => None,
        };
        let runes = Runes::parse("# runes\n10:1:1\n11:2.5:1\n12:1:1\n", effects).unwrap();
        assert_eq!(runes.len(), 2, "a model that is not known is skipped");
        assert_eq!(runes.get(10).unwrap().characteristic, 118);
        assert_eq!(runes.get(11).unwrap().characteristic, 121, "112 is read as 121");
        assert!(Runes::parse("10:1", effects).is_err());
    }

    #[test]
    fn negative_characteristics_are_found_and_the_experience_follows_the_level_and_the_weight() {
        assert!(has_negative("9b#5###0d0+5"));
        assert!(!has_negative("76#5###0d0+5"));
        assert_eq!(experience(1, 3.0), 10);
        assert_eq!(experience(30, 1.0), 10);
        assert_eq!(experience(30, 5.0), 25);
        assert_eq!(experience(60, 100.0), 250);
        assert_eq!(experience(200, 1.0), 500);
    }

    #[test]
    fn the_jobs_take_their_own_object_types() {
        assert!(job_takes(62, 10) && job_takes(63, 9) && job_takes(64, 81) && job_takes(43, 5));
        assert!(!job_takes(43, 6) && !job_takes(1, 5));
        assert!(is_magic_skill(1) && is_magic_skill(163) && !is_magic_skill(2));
    }
}
