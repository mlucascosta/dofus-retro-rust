//! Pets (spec 52 §1): the table of the pet models (`familiares.txt`, written by the importer), the state each pet object
//! keeps (life, corpulence, last meal), the meals, the loss of life, death into a ghost and the soul eaters. Everything
//! here is pure: the caller gives the clock (milliseconds) and the effects text of the object, and gets the new state,
//! the new text and the notices (`Im<code>`) to send.

use std::collections::BTreeMap;
use std::path::Path;

/// The file of the pet models, in the folder of the gathering tables.
pub const PETS_FILE: &str = "familiares.txt";
/// The item type of the pets (the ghost has it too).
pub const PET_KIND: u32 = 18;
/// The food that gives one life point back (it needs no entry of the table).
pub const RESTORE_FOOD: u32 = 2239;
/// The most life points a pet has (a new one starts with them).
pub const MAX_LIFE: i32 = 10;
const HOUR_MS: i64 = 3_600_000;
/// Meals in a row that give one gain (the game fixes it at 1).
const MEALS_PER_GAIN: u32 = 1;

/// The effects the pet state shows to the client (and the one that counts the souls).
pub mod effect {
    pub const LIFE: u32 = 800;
    pub const WEIGHT: u32 = 806;
    pub const MEAL: u32 = 807;
    pub const DATE: u32 = 808;
    pub const SOUL: u32 = 717;
    pub const POTION: u32 = 940;
}

/// What a pet eats and what each meal gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Diet {
    /// Eats nothing.
    None,
    /// Eats souls: by effect, the monsters and how many souls of each make one gain.
    Souls(BTreeMap<u32, Vec<(u32, u32)>>),
    /// Eats item models: by effect, the models.
    Models(BTreeMap<u32, Vec<u32>>),
    /// Eats item types: by effect, the types.
    Kinds(BTreeMap<u32, Vec<u32>>),
}

/// One pet model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub diet: Diet,
    /// Hours between meals: before `min` the pet gets fat, after `max` it loses life.
    pub min_hours: i64,
    pub max_hours: i64,
    /// The most each characteristic can have (and, summed with the weights, the weight of the pet).
    pub ceiling: i64,
    /// What a meal adds to a characteristic.
    pub gain: i64,
    /// The model the pet becomes when it dies (0: the object goes).
    pub ghost: u32,
    /// The item that gives the pet its potion (0: none).
    pub potion: u32,
}

impl Template {
    /// The effect a meal of `model` (of item type `kind`) gives, None when the pet does not eat it.
    pub fn effect_for(&self, model: u32, kind: u32) -> Option<u32> {
        let found = match &self.diet {
            Diet::Models(map) => map.iter().find(|(_, list)| list.contains(&model)),
            Diet::Kinds(map) => map.iter().find(|(_, list)| list.contains(&kind)),
            _ => None,
        };
        found.map(|(effect, _)| *effect).filter(|e| *e != 0)
    }

    /// The effect the souls of `monster` give, None when the pet does not eat them.
    pub fn soul_effect(&self, monster: u32) -> Option<u32> {
        match &self.diet {
            Diet::Souls(map) => map
                .iter()
                .find(|(_, list)| list.iter().any(|(m, _)| *m == monster))
                .map(|(e, _)| *e)
                .filter(|e| *e != 0),
            _ => None,
        }
    }

    /// True for the pets that get old and die of hunger (the ones that eat items).
    pub fn ages(&self) -> bool {
        matches!(self.diet, Diet::Models(_) | Diet::Kinds(_))
    }
}

/// The pet models by item model.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Pets(BTreeMap<u32, Template>);

fn numbers(list: &str) -> Option<Vec<u32>> {
    list.split('#').map(|n| n.parse::<u32>().ok()).collect()
}

/// `effect|list;effect|list` with the effect in hexadecimal.
fn diet(kind: u32, text: &str) -> Result<Diet, String> {
    if kind == 0 {
        return Ok(Diet::None);
    }
    let mut simple: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut souls: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
    for part in text.split(';') {
        let (effect, list) = part.split_once('|').ok_or("a characteristic without its list")?;
        let effect = u32::from_str_radix(effect, 16).map_err(|_| "the effect is not hexadecimal")?;
        if kind == 1 {
            let pairs = list
                .split('#')
                .map(|p| {
                    let (m, q) = p.split_once(',')?;
                    Some((m.parse::<u32>().ok()?, q.parse::<u32>().ok()?))
                })
                .collect::<Option<Vec<_>>>()
                .ok_or("a soul is not `monster,quantity`")?;
            souls.insert(effect, pairs);
        } else {
            simple.insert(effect, numbers(list).ok_or("a number of the list does not read")?);
        }
    }
    Ok(match kind {
        1 => Diet::Souls(souls),
        2 => Diet::Models(simple),
        _ => Diet::Kinds(simple),
    })
}

impl Pets {
    /// Reads the text; a bad line, or a model given twice, refuses the whole text with the line number.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut out = BTreeMap::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what: &str| format!("{PETS_FILE} line {}: {what}", n + 1);
            let f: Vec<&str> = line.split(':').collect();
            if f.len() != 8 {
                return Err(bad("eight fields expected"));
            }
            let num = |s: &str, name: &str| s.parse::<u32>().map_err(|_| bad(&format!("{name} is not a number")));
            let model = num(f[0], "model")?;
            let kind = num(f[1], "type")?;
            if kind > 3 {
                return Err(bad("the type is 0 to 3"));
            }
            // the interval that does not read is 0 and 0
            let hours: Vec<i64> = f[2].split(',').filter_map(|h| h.parse().ok()).collect();
            let (min_hours, max_hours) = if hours.len() == 2 { (hours[0], hours[1]) } else { (0, 0) };
            let template = Template {
                diet: diet(kind, f[3]).map_err(|e| bad(&e))?,
                min_hours,
                max_hours,
                ceiling: i64::from(num(f[4], "ceiling")?),
                gain: i64::from(num(f[5], "gain")?),
                ghost: num(f[6], "ghost model")?,
                potion: num(f[7], "potion item")?,
            };
            if out.insert(model, template).is_some() {
                return Err(bad("the model is given twice"));
            }
        }
        Ok(Pets(out))
    }

    /// Reads `familiares.txt` of `dir`; without the folder or the file there are no pets.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(PETS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn get(&self, model: u32) -> Option<&Template> {
        self.0.get(&model)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What a pet object keeps besides its effects (spec 52 §1.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetState {
    /// The model of the living pet.
    pub model: u32,
    /// Milliseconds since the epoch.
    pub last_meal: i64,
    pub meals: u32,
    pub life: i32,
    pub corpulence: i32,
    pub potion: bool,
}

impl PetState {
    /// A new pet: full life, normal corpulence, fed now.
    pub fn new(model: u32, now: i64) -> Self {
        PetState { model, last_meal: now, meals: 0, life: MAX_LIFE, corpulence: 0, potion: false }
    }

    pub fn from_row(row: &store::PetRow) -> Self {
        PetState {
            model: row.model,
            last_meal: row.last_meal,
            meals: row.meals,
            life: row.life,
            corpulence: row.corpulence,
            potion: row.potion,
        }
    }

    pub fn to_row(&self, item: u32) -> store::PetRow {
        store::PetRow {
            item,
            model: self.model,
            last_meal: self.last_meal,
            meals: self.meals,
            life: self.life,
            corpulence: self.corpulence,
            potion: self.potion,
        }
    }
}

/// What happens to the object after a change of life.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    Alive,
    /// The object becomes this model (and goes to the bag when it was worn).
    Ghost(u32),
    /// The object goes.
    Gone,
}

/// The result of a meal, a loss or a login update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The notices (`Im<code>`) to send, in order.
    pub notices: Vec<&'static str>,
    pub fate: Fate,
}

// ---- the effects text ----

fn entry_id(entry: &str) -> Option<u32> {
    u32::from_str_radix(entry.split('#').next()?, 16).ok()
}

/// The value of one effect entry: the fourth field when it is not zero, else the second (as the sheet reads them).
fn entry_value(entry: &str) -> Option<i64> {
    let fields: Vec<&str> = entry.split('#').collect();
    let field = |i: usize| fields.get(i).and_then(|x| i64::from_str_radix(x, 16).ok());
    field(3).filter(|v| *v != 0).or_else(|| field(1))
}

/// The effects text with the entry of `id` replaced by `entry` (added at the end when it is not there). An empty `entry`
/// takes the effect out.
fn with_entry(effects: &str, id: u32, entry: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut put = entry.is_empty();
    for e in effects.split(',').filter(|e| !e.is_empty()) {
        if entry_id(e) == Some(id) {
            if !put {
                out.push(entry.to_owned());
                put = true;
            }
        } else {
            out.push(e.to_owned());
        }
    }
    if !put {
        out.push(entry.to_owned());
    }
    out.join(",")
}

/// The value of characteristic `id` in the text, None when it has none.
fn value_of(effects: &str, id: u32) -> Option<i64> {
    effects.split(',').find(|e| entry_id(e) == Some(id)).and_then(entry_value)
}

/// The weight of the pet: each characteristic times its factor; the effects of the state and of the souls do not count.
pub fn weight(effects: &str) -> i64 {
    let mut total = 0;
    for entry in effects.split(',').filter(|e| !e.is_empty()) {
        let Some(id) = entry_id(entry) else { continue };
        if matches!(id, effect::LIFE | effect::WEIGHT | effect::MEAL | effect::DATE | effect::POTION | effect::SOUL) {
            continue;
        }
        let value = entry_value(entry).unwrap_or(0);
        total += match id {
            0x8a => 2 * value,
            0x7c => 3 * value,
            0xd2..=0xd6 => 4 * value,
            0xb2 | 0x70 => 8 * value,
            _ => value,
        };
    }
    total
}

/// The civil date of a day count since 1970-01-01.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// The date entry (`328#<year>#<month-day>#<hour-minute>`, hexadecimal; the month counts from 0, the second and third
/// fields are the numbers written in decimal digits).
fn date_entry(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let (year, month, day) = civil(secs.div_euclid(86_400));
    let in_day = secs.rem_euclid(86_400);
    let (hour, minute) = (in_day / 3600, in_day % 3600 / 60);
    format!("{:x}#{:x}#{:x}#{:x}", effect::DATE, year, (month - 1) * 100 + day, hour * 100 + minute)
}

/// The effects text with the state of the pet shown (spec 52 §1.3).
pub fn show(effects: &str, state: &PetState) -> String {
    let life = format!("{:x}#{:x}#0#{:x}", effect::LIFE, state.life.max(0), state.life.max(0));
    let shown = if state.corpulence != 0 { 7 } else { 0 };
    let weight = format!("{:x}#{shown}#{}#{shown}", effect::WEIGHT, if state.corpulence > 0 { shown } else { 0 });
    let mut out = with_entry(effects, effect::LIFE, &life);
    out = with_entry(&out, effect::WEIGHT, &weight);
    out = with_entry(&out, effect::DATE, &date_entry(state.last_meal));
    if state.potion {
        out = with_entry(&out, effect::POTION, &format!("{:x}#1##1", effect::POTION));
    }
    out
}

// ---- the rules ----

fn dies(template: &Template, state: &mut PetState) -> Fate {
    state.life = 0;
    if template.ghost == 0 {
        Fate::Gone
    } else {
        Fate::Ghost(template.ghost)
    }
}

/// The gain of a meal that fed characteristic `stat`: one `gain` when the weight is below the ceiling (110 per cent of it
/// with the potion). The characteristic is cut at the ceiling when it had a value.
fn gain(template: &Template, state: &PetState, effects: &str, stat: u32) -> String {
    let below =
        if state.potion { template.ceiling * 11 > weight(effects) * 10 } else { template.ceiling > weight(effects) };
    if !below {
        return effects.to_owned();
    }
    let value = match value_of(effects, stat) {
        Some(old) => (old + template.gain).min(template.ceiling),
        None => template.gain,
    };
    with_entry(effects, stat, &format!("{stat:x}#{value:x}#0#0#0d0+{value}"))
}

/// A meal (spec 52 §1.5) of a pet that eats items: `stat` is the characteristic the food feeds, `food` the model eaten.
/// Returns the new effects text too.
pub fn eat(
    template: &Template,
    state: &mut PetState,
    effects: &str,
    stat: u32,
    food: u32,
    now: i64,
) -> (String, Outcome) {
    let mut text = effects.to_owned();
    let mut notices = Vec::new();
    let min = template.min_hours * HOUR_MS;
    let feed = |state: &mut PetState, text: &mut String| {
        if state.meals >= MEALS_PER_GAIN {
            *text = gain(template, state, text, stat);
            state.meals = 0;
        }
    };
    if state.corpulence <= 0 {
        state.last_meal = now;
        state.corpulence += 1;
        state.meals += 1;
        notices.push("029");
        feed(state, &mut text);
    } else if state.last_meal + min > now {
        state.last_meal = now;
        state.corpulence += 1;
        if state.corpulence == 1 {
            state.meals += 1;
            notices.push("026");
        } else {
            state.life -= 1;
            notices.push("027");
        }
        feed(state, &mut text);
    } else if state.last_meal + min < now {
        state.last_meal = now;
        if stat == 0 {
            return (text, Outcome { notices, fate: Fate::Alive });
        }
        state.meals += 1;
        feed(state, &mut text);
        notices.push("032");
    }
    let mut fate = Fate::Alive;
    if state.life <= 0 {
        fate = dies(template, state);
        notices.push("154");
    }
    text = with_entry(&text, effect::MEAL, &format!("{:x}#{food:x}##{food:x}", effect::MEAL));
    (show(&text, state), Outcome { notices, fate })
}

/// The food that gives life back (spec 52 §1.6). The notice, None when the pet is dead and nothing happens.
pub fn restore_life(state: &mut PetState) -> Option<&'static str> {
    if state.life >= MAX_LIFE {
        Some("032")
    } else if state.life > 0 {
        state.life += 1;
        Some("032")
    } else {
        None
    }
}

/// The potion (spec 52 §1.7): the effects with the potion entry (940) put on the item, or None when the pet's state
/// already has the potion. The game marks only the item: the state's potion, which the weight ceiling reads, stays as
/// it was.
pub fn give_potion(state: &PetState, effects: &str) -> Option<String> {
    if state.potion {
        return None;
    }
    Some(with_entry(effects, effect::POTION, &format!("{:x}#1##1", effect::POTION)))
}

/// The loss of a fight takes one life point (spec 52 §1.8).
pub fn lose_fight(template: &Template, state: &mut PetState, effects: &str) -> (String, Outcome) {
    state.life -= 1;
    let mut notices = Vec::new();
    let mut fate = Fate::Alive;
    if state.life <= 0 {
        fate = dies(template, state);
        notices.push("154");
    }
    (show(effects, state), Outcome { notices, fate })
}

/// What the entry into the game does to a pet that eats items (spec 52 §1.8): forgotten meals thin it and cost a life
/// point. None when nothing about the pet changes (it is not one that ages, or its interval is 0).
pub fn on_login(template: &Template, state: &mut PetState, effects: &str, now: i64) -> Option<(String, Outcome)> {
    if !template.ages() || template.max_hours <= 0 {
        return None;
    }
    let span = template.max_hours * HOUR_MS;
    let mut notices = Vec::new();
    let mut fate = Fate::Alive;
    if state.last_meal + span < now {
        let missed = (now - state.last_meal) / span;
        state.corpulence -= i32::try_from(missed).unwrap_or(i32::MAX);
        state.life -= 1;
        state.last_meal = now;
    } else if state.life > 0 {
        notices.push("025");
    }
    if state.life <= 0 {
        fate = dies(template, state);
        notices.push("154");
    }
    Some((show(effects, state), Outcome { notices, fate }))
}

/// A resurrection (spec 52 §1.8): the pet is as a new one with one life point.
pub fn resurrect(state: &mut PetState, now: i64) {
    state.life = 1;
    state.corpulence = 0;
    state.meals = 0;
    state.last_meal = now;
}

/// The item an NPC takes with a ghost pet to bring it back (spec 52 §1.8).
pub const RESURRECTION_ITEM: u32 = 8012;

/// The resurrection of a ghost pet in the bag of `owner` (spec 52 §1.8): one resurrection item is spent, the object goes
/// back to the living model with one life point, no corpulence and a fresh meal, and its effects show it. Returns the
/// object as it is now, or None when `ghost` is not a ghost pet of the bag or no resurrection item is there.
pub fn resurrect_ghost(
    inventories: &mut crate::inventories::Inventories,
    owner: &str,
    ghost: u32,
    now: i64,
) -> Option<retro_protocol::inventory::CarriedItem> {
    let state = inventories.pet(ghost).cloned()?;
    let item = inventories.of(owner).into_iter().find(|i| i.id == ghost)?;
    if item.model == state.model || state.life > 0 {
        return None;
    }
    let payment = inventories.of(owner).into_iter().find(|i| i.model == RESURRECTION_ITEM)?;
    inventories.take(owner, payment.id, 1);
    let mut state = state;
    resurrect(&mut state, now);
    let effects = show(&item.effects, &state);
    inventories.set_pet(ghost, state.clone());
    inventories.set_model(owner, ghost, state.model);
    inventories.set_effects(owner, ghost, &effects)
}

/// The soul entry for `monster` with `count` souls.
fn soul_entry(monster: u32, count: i64) -> String {
    format!("{:x}#{monster:x}#0#{count:x}", effect::SOUL)
}

/// The souls an effects text holds, as (monster, count).
fn souls_of(effects: &str) -> Vec<(u32, i64)> {
    effects
        .split(',')
        .filter(|e| entry_id(e) == Some(effect::SOUL))
        .filter_map(|e| {
            let f: Vec<&str> = e.split('#').collect();
            Some((u32::from_str_radix(f.get(1)?, 16).ok()?, i64::from_str_radix(f.get(3)?, 16).ok()?))
        })
        .collect()
}

/// The souls of a won fight (spec 52 §1.9): `killed` is (monster, how many). Returns the new effects text.
pub fn eat_souls(template: &Template, effects: &str, killed: &[(u32, u32)]) -> String {
    let Diet::Souls(map) = &template.diet else { return effects.to_owned() };
    let mut text = effects.to_owned();
    for &(monster, count) in killed {
        if template.soul_effect(monster).is_none() {
            continue;
        }
        let had = souls_of(&text).into_iter().find(|(m, _)| *m == monster).map_or(0, |(_, c)| c);
        text = with_entry_soul(&text, monster, had + i64::from(count));
    }
    let souls = souls_of(&text);
    for (stat, list) in map {
        let quantity_of = |monster: u32| list.iter().find(|(m, _)| *m == monster).map_or(0, |(_, q)| *q);
        if list.iter().all(|(_, q)| *q == 0) {
            continue;
        }
        let points: i64 = souls
            .iter()
            .map(|(monster, count)| {
                let q = i64::from(quantity_of(*monster)).max(1);
                count / q * template.gain
            })
            .sum();
        if points > 0 {
            let mut points = points.min(template.ceiling);
            if let Some(old) = value_of(&text, *stat) {
                points = points.max(old);
            }
            text = with_entry(&text, *stat, &format!("{stat:x}#{points:x}#0#0#0d0+{points}"));
        }
    }
    text
}

/// Sets the soul counter of one monster (the entry is told apart by its monster, not by its effect).
fn with_entry_soul(effects: &str, monster: u32, count: i64) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut put = false;
    for e in effects.split(',').filter(|e| !e.is_empty()) {
        let same = entry_id(e) == Some(effect::SOUL)
            && e.split('#').nth(1).and_then(|m| u32::from_str_radix(m, 16).ok()) == Some(monster);
        if same {
            if !put {
                out.push(soul_entry(monster, count));
                put = true;
            }
        } else {
            out.push(e.to_owned());
        }
    }
    if !put {
        out.push(soul_entry(monster, count));
    }
    out.join(",")
}

#[cfg(test)]
mod tests;
