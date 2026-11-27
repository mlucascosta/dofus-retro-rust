//! Items the characters carry (`ESPECIFICACOES/17-personagem.md`, §3). The owner is the character's name (the ids of the
//! characters move when one is deleted), or `@<account>` for the bank. The list lives in memory and is written to the
//! store with the rest of the player state (`persist`, spec 49); the old text form, one line per object,
//! `owner:object:model:quantity:position:effects`, is still read by `Inventories::parse_text` (the one-time import).

use crate::characters::Characters;
use crate::items::ItemTable;
use retro_protocol::inventory::CarriedItem;
use store::ItemRow;

/// One object and the character it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owned {
    pub owner: String,
    pub item: CarriedItem,
}

#[derive(Debug, Default, Clone)]
pub struct Inventories {
    objects: Vec<Owned>,
    /// The well of the objects a magic workshop worked (spec 48 §8), by object id. Kept in memory only for now.
    wells: std::collections::HashMap<u32, i32>,
}

/// Reads the lines of the file; a bad one is refused with its number.
fn parse(text: &str) -> Result<Vec<Owned>, String> {
    let mut objects = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("inventory text line {}: {what}", n + 1);
        let f: Vec<&str> = line.splitn(6, ':').collect();
        if f.len() != 6 {
            return Err(bad("six fields expected"));
        }
        let num = |s: &str, name: &str| s.parse::<u32>().map_err(|_| bad(&format!("{name} is not a number")));
        let position = match f[4] {
            "" => None,
            p => Some(p.parse::<u8>().map_err(|_| bad("position is not a number"))?),
        };
        objects.push(Owned {
            owner: f[0].to_owned(),
            item: CarriedItem {
                id: num(f[1], "object")?,
                model: num(f[2], "model")?,
                quantity: num(f[3], "quantity")?,
                position,
                effects: f[5].to_owned(),
            },
        });
    }
    Ok(objects)
}

impl Inventories {
    /// The list of the old text form (the one-time import).
    pub fn parse_text(text: &str) -> Result<Self, String> {
        Ok(Inventories { objects: parse(text)?, wells: Default::default() })
    }

    /// The list of the store rows.
    pub fn from_rows(rows: &[ItemRow]) -> Self {
        let objects = rows
            .iter()
            .map(|r| Owned {
                owner: r.owner.clone(),
                item: CarriedItem {
                    id: r.id,
                    model: r.model,
                    quantity: r.quantity,
                    position: r.position,
                    effects: r.effects.clone(),
                },
            })
            .collect();
        Inventories { objects, wells: Default::default() }
    }

    /// The store rows of the list, in order.
    pub fn rows(&self) -> Vec<ItemRow> {
        self.objects
            .iter()
            .map(|o| ItemRow {
                owner: o.owner.clone(),
                id: o.item.id,
                model: o.item.model,
                quantity: o.item.quantity,
                position: o.item.position,
                effects: o.item.effects.clone(),
            })
            .collect()
    }

    /// How many objects the list holds, of all the characters.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Drops every object of `owner` (a deleted character).
    pub fn remove_owner(&mut self, owner: &str) {
        self.objects.retain(|o| o.owner != owner);
    }

    /// The objects of a character, in file order.
    pub fn of(&self, owner: &str) -> Vec<CarriedItem> {
        self.objects.iter().filter(|o| o.owner == owner).map(|o| o.item.clone()).collect()
    }

    /// The well of an object (0 when none was set).
    pub fn well(&self, id: u32) -> i32 {
        self.wells.get(&id).copied().unwrap_or(0)
    }

    pub fn set_well(&mut self, id: u32, well: i32) {
        if well > 0 {
            self.wells.insert(id, well);
        } else {
            self.wells.remove(&id);
        }
    }

    /// The first id no object has (ids are unique in the world).
    pub fn next_id(&self) -> u32 {
        self.objects.iter().map(|o| o.item.id).max().map_or(1, |m| m + 1)
    }

    /// Puts a new object of `model` in the bag of `owner`; returns its id.
    pub fn give(&mut self, owner: &str, model: u32, quantity: u32, effects: &str) -> u32 {
        let id = self.next_id();
        let item = CarriedItem { id, model, quantity, position: None, effects: effects.to_owned() };
        self.objects.push(Owned { owner: owner.to_owned(), item });
        id
    }

    /// Puts `quantity` of `model` in the bag of `owner`, for an item won in a fight. When the model has no effects, the
    /// quantity joins the bag object of the same model that has none; otherwise each unit is a new object with `effects`.
    pub fn add(&mut self, owner: &str, model: u32, quantity: u32, effects: &str) -> u32 {
        if effects.is_empty() {
            let same = self.objects.iter_mut().find(|o| {
                o.owner == owner && o.item.model == model && o.item.position.is_none() && o.item.effects.is_empty()
            });
            if let Some(o) = same {
                o.item.quantity += quantity;
                return o.item.id;
            }
        }
        // with effects every unit is an object of its own
        if effects.is_empty() {
            return self.give(owner, model, quantity, effects);
        }
        let mut last = 0;
        for _ in 0..quantity {
            last = self.give(owner, model, 1, effects);
        }
        last
    }

    /// Takes `quantity` of the object `id` of `owner` out of the bag: the object goes when none is left. Returns what is
    /// left (0 when it went), None when the owner has no such object.
    pub fn take(&mut self, owner: &str, id: u32, quantity: u32) -> Option<u32> {
        let k = self.objects.iter().position(|o| o.owner == owner && o.item.id == id)?;
        if quantity >= self.objects[k].item.quantity {
            self.objects.remove(k);
            return Some(0);
        }
        self.objects[k].item.quantity -= quantity;
        Some(self.objects[k].item.quantity)
    }

    /// The object of the bag of `owner` with this model and these effects (the one a same-kind object joins).
    pub fn similar(&self, owner: &str, model: u32, effects: &str) -> Option<CarriedItem> {
        self.objects
            .iter()
            .find(|o| {
                o.owner == owner && o.item.model == model && o.item.position.is_none() && o.item.effects == effects
            })
            .map(|o| o.item.clone())
    }

    /// Adds `quantity` to the object `id` of `owner`; returns the new total (None when the owner has no such object).
    pub fn grow(&mut self, owner: &str, id: u32, quantity: u32) -> Option<u32> {
        let o = self.objects.iter_mut().find(|o| o.owner == owner && o.item.id == id)?;
        o.item.quantity = o.item.quantity.saturating_add(quantity);
        Some(o.item.quantity)
    }

    /// Replaces the effects of the object `id` of `owner`; returns the object as it is now (None when there is no such one).
    pub fn set_effects(&mut self, owner: &str, id: u32, effects: &str) -> Option<CarriedItem> {
        let o = self.objects.iter_mut().find(|o| o.owner == owner && o.item.id == id)?;
        o.item.effects = effects.to_owned();
        Some(o.item.clone())
    }

    /// Puts an existing object (keeping its id) in the bag of `owner`.
    pub fn insert(&mut self, owner: &str, item: CarriedItem) {
        self.objects.push(Owned { owner: owner.to_owned(), item });
    }

    /// The ids of the objects of `owner` worn at `position`.
    pub fn worn_at(&self, owner: &str, position: u8) -> Vec<u32> {
        self.objects
            .iter()
            .filter(|o| o.owner == owner && o.item.position == Some(position))
            .map(|o| o.item.id)
            .collect()
    }

    /// Puts the object of `owner` at `position` (None: the bag). False when the owner has no such object.
    pub fn set_position(&mut self, owner: &str, id: u32, position: Option<u8>) -> bool {
        match self.objects.iter_mut().find(|o| o.owner == owner && o.item.id == id) {
            Some(o) => {
                o.item.position = position;
                true
            }
            None => false,
        }
    }
}

/// One `--give` of the server: an object of `model` and `quantity` for the character called `name`.
#[derive(Debug, PartialEq, Eq)]
pub struct Give {
    pub name: String,
    pub model: u32,
    pub quantity: u32,
}

/// `CHARACTER:MODEL:QUANTITY`. Only for tests of the server: the object goes to the bag when the server starts.
pub fn parse_give(text: &str) -> Result<Give, String> {
    let f: Vec<&str> = text.split(':').collect();
    let [name, model, quantity] = f[..] else {
        return Err(format!("--give {text}: CHARACTER:MODEL:QUANTITY expected"));
    };
    let model = model.parse().map_err(|_| format!("--give {text}: model is not a number"))?;
    let quantity: u32 = quantity.parse().map_err(|_| format!("--give {text}: quantity is not a number"))?;
    if name.is_empty() || quantity == 0 {
        return Err(format!("--give {text}: name and a quantity above zero expected"));
    }
    Ok(Give { name: name.to_owned(), model, quantity })
}

/// What the server starts with: the item table (`items`, none without a path), and the `--give`s put in `inventories`
/// (the caller writes them to the store).
pub fn start(
    inventories: &mut Inventories,
    characters: &Characters,
    items: Option<&std::path::Path>,
    gives: &[String],
) -> Result<ItemTable, String> {
    let table = ItemTable::load(items)?;
    for text in gives {
        let give = parse_give(text)?;
        let owner = characters
            .named(&give.name)
            .map(|c| c.name.clone())
            .ok_or_else(|| format!("--give: no character called {}", give.name))?;
        if table.get(give.model).is_none() {
            return Err(format!("--give: model {} is not in the items table", give.model));
        }
        // the object comes with the base effects of its model, as an item won in a fight does (spec 41 4s)
        let effects = table.get(give.model).map(|m| m.effects.clone()).unwrap_or_default();
        inventories.add(&owner, give.model, give.quantity, &effects);
    }
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_list_is_empty() {
        let inv = Inventories::default();
        assert!(inv.of("Ana").is_empty());
        assert_eq!(inv.next_id(), 1);
    }

    #[test]
    fn objects_go_to_the_store_rows_and_come_back_with_their_places() {
        let mut inv = Inventories::default();
        let hat = inv.give("Ana", 9001, 1, "1f#0#0#0");
        let sword = inv.give("Ana", 9002, 2, "");
        inv.give("Bia", 9001, 1, "");
        assert!(inv.set_position("Ana", hat, Some(6)));
        assert!(!inv.set_position("Bia", hat, Some(6)), "another character's object is not moved");
        let again = Inventories::from_rows(&inv.rows());
        let ana = again.of("Ana");
        assert_eq!(ana.len(), 2);
        assert_eq!(
            ana[0],
            CarriedItem { id: hat, model: 9001, quantity: 1, position: Some(6), effects: "1f#0#0#0".into() }
        );
        assert_eq!(ana[1], CarriedItem { id: sword, model: 9002, quantity: 2, position: None, effects: String::new() });
        assert_eq!(again.of("Bia").len(), 1);
        assert_eq!(again.next_id(), 4);
        assert_eq!(again.worn_at("Ana", 6), vec![hat]);
    }

    #[test]
    fn give_is_name_model_and_quantity() {
        assert_eq!(parse_give("Ana:9001:2").unwrap(), Give { name: "Ana".into(), model: 9001, quantity: 2 });
        assert!(parse_give("Ana:9001").is_err());
        assert!(parse_give("Ana:9001:0").is_err());
        assert!(parse_give("Ana:x:1").is_err());
        assert!(parse_give(":9001:1").is_err());
    }

    #[test]
    fn a_won_item_without_effects_joins_the_stack_and_one_with_effects_is_a_new_object() {
        // invented models 9201 (no effects) and 9202 (with effects)
        let mut list = Inventories::default();
        let first = list.add("Ana", 9201, 2, "");
        assert_eq!(list.add("Ana", 9201, 3, ""), first, "the same model without effects stacks");
        assert_eq!(list.of("Ana")[0].quantity, 5);
        let worn = list.add("Ana", 9202, 1, "1f#0#0#0");
        let again = list.add("Ana", 9202, 1, "1f#0#0#0");
        assert_ne!(worn, again, "with effects each object is its own");
        assert_eq!(list.of("Ana").len(), 3);
        let again = list.add("Ana", 9202, 2, "1f#0#0#0");
        assert_eq!(list.of("Ana").iter().filter(|i| i.model == 9202).count(), 4, "two more units, one object each");
        assert_eq!(list.of("Ana").iter().find(|i| i.id == again).map(|i| i.quantity), Some(1));
        assert!(list.add("Bruno", 9201, 1, "") != first, "another owner has its own stack");
    }

    #[test]
    fn a_bad_line_is_refused_and_comments_are_skipped() {
        assert!(parse("# c\nAna:1:9001:1::").unwrap().len() == 1);
        assert!(parse("Ana:1:9001:1:x:").unwrap_err().contains("position"));
        assert!(parse("Ana:1:9001").unwrap_err().contains("line 1"));
    }
}
