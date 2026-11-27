//! Crafting at a workshop (spec 45 §18, recipes in spec 46 §10): the recipes of the jobs, the chance, the experience and
//! the outcome of a creation, and the window of one craft. The rules here are pure: the session moves the items and
//! sends the packets. Nothing here reads the clock; the caller gives the seed of each draw.
use std::collections::BTreeMap;
use std::path::Path;

/// The file of the recipes, in the folder of the gathering tables (spec 46 §10.1).
pub const RECIPES_FILE: &str = "receitas.txt";

/// The top level of a job: a creation there always succeeds and gives no experience (spec 45 §18.6, §18.7).
pub const TOP_LEVEL: u32 = 100;

/// The skill that always succeeds (spec 45 §18.6).
pub const ALWAYS_SKILL: u32 = 109;

/// The salt of the draw of a creation, mixed into its seed.
pub const CRAFT_SALT: u64 = 0xC4;

/// One recipe: the job and skill that make the item, the item made, and the ingredients (model, quantity).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub job: u32,
    pub skill: u32,
    pub item: u32,
    pub ingredients: Vec<(u32, u32)>,
}

/// The recipes of the jobs, in the order of the file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Recipes {
    list: Vec<Recipe>,
}

impl Recipes {
    /// Reads the recipes of a text (spec 46 §10.1). Any line of the wrong form refuses the whole text.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut list = Vec::new();
        for (number, line) in text.lines().enumerate() {
            if line.is_empty() {
                continue;
            }
            let recipe = parse_line(line).map_err(|e| format!("{RECIPES_FILE} line {}: {e}", number + 1))?;
            list.push(recipe);
        }
        Ok(Recipes { list })
    }

    /// Reads the recipes from the folder of the gathering tables. No folder, or no file, gives no recipes.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else { return Ok(Self::default()) };
        let path = dir.join(RECIPES_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Whether `job` has recipes for `skill`.
    pub fn has_skill(&self, job: u32, skill: u32) -> bool {
        self.list.iter().any(|r| r.job == job && r.skill == skill)
    }

    /// The item a set of ingredients makes with `skill` of `job` (spec 45 §18.2): the first recipe of the skill whose
    /// ingredients are the same kinds, each in the same quantity. `ingredients` maps the model to the quantity.
    pub fn made(&self, job: u32, skill: u32, ingredients: &BTreeMap<u32, u32>) -> Option<u32> {
        self.list
            .iter()
            .filter(|r| r.job == job && r.skill == skill && r.ingredients.len() == ingredients.len())
            .find(|r| r.ingredients.iter().all(|(model, quantity)| ingredients.get(model) == Some(quantity)))
            .map(|r| r.item)
    }
}

fn parse_line(line: &str) -> Result<Recipe, String> {
    let fields: Vec<&str> = line.split(':').collect();
    let [job, skill, item, ingredients] = fields[..] else {
        return Err(format!("{} fields, not 4", fields.len()));
    };
    let mut list: Vec<(u32, u32)> = Vec::new();
    for part in ingredients.split(';') {
        let (model, quantity) = part.split_once('*').ok_or_else(|| format!("ingredient {part} has no quantity"))?;
        let model: u32 = model.parse().map_err(|_| format!("model {model} is not a number"))?;
        let quantity: u32 = quantity.parse().map_err(|_| format!("quantity {quantity} is not a number"))?;
        if quantity == 0 {
            return Err(format!("ingredient {model} has quantity 0"));
        }
        if list.iter().any(|(m, _)| *m == model) {
            return Err(format!("ingredient {model} repeated"));
        }
        list.push((model, quantity));
    }
    let number = |text: &str| text.parse::<u32>().map_err(|_| format!("{text} is not a number"));
    Ok(Recipe { job: number(job)?, skill: number(skill)?, item: number(item)?, ingredients: list })
}

/// The base chance of a creation at `level`, in percent (spec 45 §18.1).
pub fn base_chance(level: u32) -> u32 {
    if level == TOP_LEVEL {
        99
    } else if level < 10 {
        50
    } else {
        54 + (level / 10 - 1) * 5
    }
}

/// The chance of a creation with `kinds` kinds of ingredient, given the places of the level (spec 45 §18.6): 100
/// while the kinds fit with two places to spare, else the base chance.
pub fn chance(level: u32, kinds: usize, places: u32) -> u32 {
    if kinds as u64 + 2 <= u64::from(places) {
        100
    } else {
        base_chance(level)
    }
}

/// Whether a creation succeeds, given the draw `roll` (0 to 100, every value as likely; spec 45 §18.6).
pub fn succeeds(level: u32, skill: u32, chance: u32, roll: u32) -> bool {
    level == TOP_LEVEL || skill == ALWAYS_SKILL || roll <= chance
}

/// The draw of a creation, from a seed: a number from 0 to 100 (the seed is mixed, so close seeds differ).
pub fn roll(seed: u64) -> u32 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z % 101) as u32
}

/// The experience of a creation with `kinds` kinds of ingredient, with or without success (spec 45 §18.7).
pub fn experience(level: u32, kinds: usize) -> u64 {
    if level >= TOP_LEVEL {
        return 0;
    }
    match kinds {
        1 if level < 40 => 1,
        2 if level < 60 => 10,
        3 if (10..80).contains(&level) => 25,
        4 if level > 19 => 50,
        5 if level > 39 => 100,
        6 if level > 59 => 250,
        7 if level > 79 => 500,
        8 if level > 99 => 1000,
        _ => 0,
    }
}

/// A craft window open for one character: the job and skill, the places the window has, and the bag items put in it
/// (item id to quantity put).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crafting {
    pub job: u32,
    pub skill: u32,
    pub places: u32,
    pub put: BTreeMap<u32, u32>,
}

impl Crafting {
    pub fn new(job: u32, skill: u32, places: u32) -> Self {
        Crafting { job, skill, places, put: BTreeMap::new() }
    }

    /// The number of kinds of ingredient put (each bag item is one kind).
    pub fn kinds(&self) -> usize {
        self.put.len()
    }

    /// Puts `quantity` more of the bag item `id`, which the bag holds `in_bag` of. The total is kept to what the bag
    /// holds. Refused (None) when the quantity is 0, when a new kind has no place left, or when nothing would be added.
    /// Returns the total put now.
    pub fn add(&mut self, id: u32, quantity: u32, in_bag: u32) -> Option<u32> {
        if quantity == 0 {
            return None;
        }
        let current = self.put.get(&id).copied();
        if current.is_none() && self.put.len() >= self.places as usize {
            return None;
        }
        let total = current.unwrap_or(0).saturating_add(quantity).min(in_bag);
        if total == 0 || current == Some(total) {
            return None;
        }
        self.put.insert(id, total);
        Some(total)
    }

    /// Takes `quantity` of the bag item `id` back out of the window. Returns the total left (0 when the kind is gone),
    /// None when the item is not in the window or the quantity is 0.
    pub fn take(&mut self, id: u32, quantity: u32) -> Option<u32> {
        let current = *self.put.get(&id)?;
        if quantity == 0 {
            return None;
        }
        let left = current.saturating_sub(quantity);
        if left == 0 {
            self.put.remove(&id);
        } else {
            self.put.insert(id, left);
        }
        Some(left)
    }

    /// The ingredients as the recipes see them: the model of each bag item to its quantity. `model_of` gives the model
    /// of a bag item; None when the item is not a bag item any more.
    pub fn by_model(&self, model_of: impl Fn(u32) -> Option<u32>) -> Option<BTreeMap<u32, u32>> {
        let mut by_model: BTreeMap<u32, u32> = BTreeMap::new();
        for (id, quantity) in &self.put {
            let model = model_of(*id)?;
            *by_model.entry(model).or_insert(0) += quantity;
        }
        Some(by_model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "2:101:9001:9101*1;9102*2\n2:101:9003:9101*3\n\n3:47:9005:9102*1\n";

    fn ingredients(pairs: &[(u32, u32)]) -> BTreeMap<u32, u32> {
        pairs.iter().copied().collect()
    }

    #[test]
    fn a_recipe_line_has_job_skill_item_and_ingredients() {
        let recipes = Recipes::parse(TEXT).expect("parses");
        assert_eq!(recipes.len(), 3, "the empty line is skipped");
        assert!(recipes.has_skill(2, 101));
        assert!(recipes.has_skill(3, 47));
        assert!(!recipes.has_skill(2, 47), "the skill belongs to its job");
    }

    #[test]
    fn a_line_of_the_wrong_form_refuses_the_whole_text() {
        for bad in [
            "2:101:9001",
            "2:101:9001:9101",
            "2:101:9001:9101*0",
            "2:101:9001:9101*x",
            "2:101:9001:9101*1;9101*2",
            "2:101:9001:9101*1;",
            "2:x:9001:9101*1",
        ] {
            assert!(Recipes::parse(bad).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn the_first_recipe_whose_ingredients_are_the_same_makes_the_item() {
        let recipes = Recipes::parse(TEXT).expect("parses");
        assert_eq!(recipes.made(2, 101, &ingredients(&[(9101, 1), (9102, 2)])), Some(9001));
        assert_eq!(recipes.made(2, 101, &ingredients(&[(9101, 3)])), Some(9003));
        assert_eq!(recipes.made(2, 101, &ingredients(&[(9101, 1)])), None, "one kind less");
        assert_eq!(recipes.made(2, 101, &ingredients(&[(9101, 2), (9102, 2)])), None, "a quantity is exact");
        assert_eq!(recipes.made(3, 101, &ingredients(&[(9101, 3)])), None, "another job");
    }

    #[test]
    fn the_chance_is_full_while_the_kinds_fit_with_two_places_to_spare() {
        assert_eq!(chance(10, 1, 3), 100);
        assert_eq!(chance(10, 2, 3), 54);
        assert_eq!(chance(50, 3, 5), 100);
        assert_eq!(chance(50, 4, 5), base_chance(50), "four kinds leave no spare place");
    }

    #[test]
    fn the_base_chance_follows_the_level() {
        assert_eq!(base_chance(1), 50);
        assert_eq!(base_chance(9), 50);
        assert_eq!(base_chance(10), 54);
        assert_eq!(base_chance(20), 59);
        assert_eq!(base_chance(90), 94);
        assert_eq!(base_chance(100), 99);
    }

    #[test]
    fn a_creation_at_the_top_or_of_the_skill_109_always_succeeds_and_the_others_follow_the_roll() {
        assert!(succeeds(100, 101, 50, 100), "the top level always succeeds");
        assert!(succeeds(20, ALWAYS_SKILL, 50, 100), "the skill 109 always succeeds");
        assert!(succeeds(20, 101, 59, 59), "a roll equal to the chance succeeds");
        assert!(!succeeds(20, 101, 59, 60), "a roll above the chance fails");
    }

    #[test]
    fn the_roll_is_between_0_and_100_and_depends_on_the_seed() {
        let rolls: Vec<u32> = (0..2000u64).map(|s| roll(s * 7919)).collect();
        assert!(rolls.iter().all(|r| *r <= 100));
        assert!(rolls.contains(&0) && rolls.contains(&100), "both ends come out");
        assert_eq!(roll(42), roll(42), "the same seed, the same draw");
    }

    #[test]
    fn the_experience_grows_with_the_kinds_and_stops_at_the_top_level() {
        assert_eq!(experience(1, 1), 1);
        assert_eq!(experience(40, 1), 0);
        assert_eq!(experience(10, 2), 10);
        assert_eq!(experience(10, 3), 25);
        assert_eq!(experience(79, 3), 25);
        assert_eq!(experience(80, 3), 0);
        assert_eq!(experience(20, 4), 50);
        assert_eq!(experience(40, 5), 100);
        assert_eq!(experience(100, 5), 0, "no experience at the top");
        assert_eq!(experience(20, 9), 0);
    }

    #[test]
    fn the_window_puts_a_bag_item_up_to_what_the_bag_holds_and_takes_it_back() {
        let mut window = Crafting::new(2, 101, 2);
        assert_eq!(window.add(7, 3, 5), Some(3));
        assert_eq!(window.add(7, 9, 5), Some(5), "the total is kept to the bag");
        assert_eq!(window.add(8, 1, 1), Some(1));
        assert_eq!(window.add(9, 1, 1), None, "no place for a third kind");
        assert_eq!(window.add(8, 1, 1), None, "the bag has no more of it");
        assert_eq!(window.take(7, 2), Some(3));
        assert_eq!(window.take(8, 1), Some(0), "the kind goes when none is left");
        assert_eq!(window.kinds(), 1);
        assert_eq!(window.take(8, 1), None, "not in the window any more");
    }

    #[test]
    fn the_window_turns_its_items_into_models_for_the_recipes() {
        let mut window = Crafting::new(2, 101, 2);
        window.add(7, 2, 2);
        window.add(8, 1, 1);
        let models = |id: u32| match id {
            7 => Some(9101),
            8 => Some(9102),
            _ => None,
        };
        assert_eq!(window.by_model(models), Some(ingredients(&[(9101, 2), (9102, 1)])));
        assert_eq!(window.by_model(|_| None), None, "an item that left the bag refuses the set");
    }
}
