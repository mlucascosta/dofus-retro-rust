//! The workbench as a model: the recipes of the skill in use that fit its places, what is put, the item the put
//! ingredients make, the request to craft, and the result. It reads the state the client keeps (`ECK3`, `EMKO`, `Ec`);
//! no pixels.

use crate::state::{GameState, Output};
use crate::texts;
use retro_data::typed_lang::GameLang;
use retro_protocol::inventory::CraftResult;
use retro_protocol::ClientMessage as C;

/// One ingredient of a recipe, with how many of it the bag holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngredientRow {
    pub model: u32,
    pub name: String,
    pub needed: u32,
    pub owned: u32,
}

/// A recipe of the skill the places of the workbench allow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeRow {
    /// The item model it makes.
    pub item: u32,
    pub name: String,
    pub ingredients: Vec<IngredientRow>,
}

impl RecipeRow {
    /// Whether the bag holds everything the recipe asks for.
    pub fn affordable(&self) -> bool {
        self.ingredients.iter().all(|i| i.owned >= i.needed)
    }

    pub fn text(&self) -> String {
        let parts: Vec<String> = self.ingredients.iter().map(|i| texts::craft_ingredient(&i.name, i.needed)).collect();
        texts::craft_recipe_line(&self.name, &parts.join(", "))
    }
}

/// A kind of ingredient on the workbench.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotRow {
    /// The bag object put (what `EMO-` takes back).
    pub item: u32,
    pub model: u32,
    pub name: String,
    pub quantity: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftPanel {
    pub skill: u32,
    pub skill_name: String,
    pub job: u32,
    pub job_level: u32,
    /// How many kinds of ingredient fit.
    pub places: u32,
    pub slots: Vec<SlotRow>,
    /// The recipes of the skill with no more kinds than the places, in the order of the lang.
    pub recipes: Vec<RecipeRow>,
    /// The item model the put ingredients make, when a recipe of the list asks for exactly them.
    pub matching: Option<u32>,
    pub last: Option<CraftResult>,
    /// The item the server showed as made.
    pub made: Option<u32>,
}

impl CraftPanel {
    /// The panel of the open workbench; none when no workbench is open.
    pub fn build(game: &GameState, lang: &GameLang) -> Option<Self> {
        let c = game.craft.as_ref()?;
        let name =
            |model: u32| lang.items.items.get(&model).map_or_else(|| texts::unknown_text(model), |i| i.name.clone());
        let skill = lang.skills.get(&c.skill);
        let job = skill.map_or(0, |s| s.job);
        let slots: Vec<SlotRow> = c
            .ingredients
            .iter()
            .map(|i| {
                let model = game.items.get(&i.item).map_or(0, |x| x.model);
                SlotRow { item: i.item, model, name: name(model), quantity: i.quantity }
            })
            .collect();
        let owned = |model: u32| -> u32 {
            game.items.values().filter(|i| i.position.is_none() && i.model == model).map(|i| i.quantity).sum()
        };
        let recipes: Vec<RecipeRow> = skill
            .into_iter()
            .flat_map(|s| s.craftable.iter().copied())
            .filter_map(|item| {
                let r = lang.recipes.get(&item).filter(|r| r.len() as u32 <= c.slots)?;
                let ingredients =
                    r.iter().map(|&(m, q)| IngredientRow { model: m, name: name(m), needed: q, owned: owned(m) });
                Some(RecipeRow { item, name: name(item), ingredients: ingredients.collect() })
            })
            .collect();
        let mut put: Vec<(u32, u32)> = slots.iter().map(|s| (s.model, s.quantity)).collect();
        put.sort_unstable();
        let matching = (!put.is_empty())
            .then(|| {
                recipes.iter().find(|r| {
                    let mut need: Vec<(u32, u32)> = r.ingredients.iter().map(|i| (i.model, i.needed)).collect();
                    need.sort_unstable();
                    need == put
                })
            })
            .flatten()
            .map(|r| r.item);
        let made = match c.last {
            Some(CraftResult::Made(m)) => Some(m),
            _ => None,
        };
        Some(CraftPanel {
            skill: c.skill,
            skill_name: skill.map_or_else(|| texts::unknown_text(c.skill), |s| s.name.clone()),
            job,
            job_level: game.jobs.get(&job).map_or(0, |j| j.level),
            places: c.slots,
            slots,
            recipes,
            matching,
            last: c.last,
            made,
        })
    }

    /// The recipes of every skill of `job` (the "Receitas" tab of the job viewer): no workbench, nothing put.
    pub fn for_job(game: &GameState, lang: &GameLang, job: u32) -> Self {
        let name =
            |model: u32| lang.items.items.get(&model).map_or_else(|| texts::unknown_text(model), |i| i.name.clone());
        let owned = |model: u32| -> u32 {
            game.items.values().filter(|i| i.position.is_none() && i.model == model).map(|i| i.quantity).sum()
        };
        let mut seen = std::collections::BTreeSet::new();
        let recipes = lang
            .skills
            .values()
            .filter(|s| s.job == job)
            .flat_map(|s| s.craftable.iter().copied())
            .filter(|item| seen.insert(*item))
            .filter_map(|item| {
                let r = lang.recipes.get(&item)?;
                let ingredients =
                    r.iter().map(|&(m, q)| IngredientRow { model: m, name: name(m), needed: q, owned: owned(m) });
                Some(RecipeRow { item, name: name(item), ingredients: ingredients.collect() })
            })
            .collect();
        CraftPanel {
            skill: 0,
            skill_name: String::new(),
            job,
            job_level: game.jobs.get(&job).map_or(0, |j| j.level),
            places: 0,
            slots: Vec::new(),
            recipes,
            matching: None,
            last: None,
            made: None,
        }
    }

    /// Choosing the recipe in row `index`: puts, from the bag, what it asks for that is not on the workbench yet, one
    /// message per stack. Nothing while the bag lacks something, or for a row that does not exist.
    pub fn choose(&self, game: &GameState, index: usize) -> Vec<Output> {
        let Some(recipe) = self.recipes.get(index).filter(|r| r.affordable()) else { return vec![] };
        let mut sent = Vec::new();
        for ing in &recipe.ingredients {
            let put: u32 = self.slots.iter().filter(|s| s.model == ing.model).map(|s| s.quantity).sum();
            let mut missing = ing.needed.saturating_sub(put);
            for stack in game.items.values().filter(|i| i.position.is_none() && i.model == ing.model) {
                if missing == 0 {
                    break;
                }
                let used = self.slots.iter().find(|s| s.item == stack.id).map_or(0, |s| s.quantity);
                let take = missing.min(stack.quantity.saturating_sub(used));
                if take > 0 {
                    sent.push(Output::Send(C::TradeItem { add: true, item: stack.id, quantity: take }));
                    missing -= take;
                }
            }
        }
        sent
    }

    /// Takes back everything put.
    pub fn clear(&self) -> Vec<Output> {
        self.slots
            .iter()
            .map(|s| Output::Send(C::TradeItem { add: false, item: s.item, quantity: s.quantity }))
            .collect()
    }

    /// The request to craft, only with something put.
    pub fn make(&self) -> Option<Output> {
        (!self.slots.is_empty()).then_some(Output::Send(C::TradeReady))
    }

    /// The text of the last attempt, with the name of what was made.
    pub fn result_text(&self, lang: &GameLang) -> Option<String> {
        let made =
            self.made.map(|m| lang.items.items.get(&m).map_or_else(|| texts::unknown_text(m), |i| i.name.clone()));
        self.last.map(|r| texts::craft_result(r, made.as_deref()))
    }
}
