//! The inventory and equipment as a model: worn items by slot, the bag grouped by item kind, kamas, weight, the
//! requests to wear, take off and use, and the sheet with what equipment adds to each stat. It reads the state the
//! client keeps (`OAKO`/`OCO`/`OR`/`OQ`/`OM`/`As`/`Ow`); no pixels.

use crate::character::{bag_items, item_action, ItemAction};
use crate::state::GameState;
use crate::texts;
use retro_data::typed_lang::Items;
use retro_protocol::inventory::{slot, BaseStat, CarriedItem};
use retro_protocol::map::Stat;
use retro_protocol::ClientMessage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemView {
    pub id: u32,
    pub model: u32,
    pub name: String,
    pub quantity: u32,
    /// What the action button does with it now.
    pub action: ItemAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotView {
    pub position: u8,
    pub item: Option<ItemView>,
}

/// The bag items of one kind (the kind number of the items lang; `None` when the lang does not know the model).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub kind: Option<u32>,
    pub name: String,
    pub items: Vec<ItemView>,
}

/// A base stat on the sheet: what the character put in it, what worn items add, and the rest (gifts, effects).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatLine {
    pub stat: BaseStat,
    pub base: i64,
    pub equipment: i64,
    pub other: i64,
    pub total: i64,
}

/// A line of the list the reserve panel shows: a heading, or an item under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryLine {
    Header(String),
    Item(ItemView),
}

/// The bag items grouped by kind, in the order the panel shows them (kinds by number, the unknown ones last, items
/// by number inside a kind): the cells of the bag grid and the rows of the list follow it.
pub fn bag_order(game: &GameState) -> Vec<&CarriedItem> {
    let mut v = bag_items(game);
    v.sort_by_key(|i| {
        let kind = game.item_kinds.get(&i.model).copied();
        (kind.is_none(), kind)
    });
    v
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryPanel {
    /// Every worn position, `0..=slot::LAST_WORN`, filled or not.
    pub slots: Vec<SlotView>,
    pub categories: Vec<Category>,
    pub kamas: i64,
    pub pods: Option<(i64, i64)>,
    pub ap: Stat,
    pub mp: Stat,
    pub stats: Vec<StatLine>,
}

impl InventoryPanel {
    pub fn build(game: &GameState, items: &Items) -> Self {
        let view = |i: &CarriedItem| ItemView {
            id: i.id,
            model: i.model,
            name: items.items.get(&i.model).map_or_else(|| texts::unknown_text(i.model), |m| m.name.clone()),
            quantity: i.quantity,
            action: item_action(game, i),
        };
        let slots = (0..=slot::LAST_WORN)
            .map(|p| SlotView {
                position: p,
                item: game.items.values().find(|i| i.worn() && i.position == Some(p)).map(view),
            })
            .collect();
        let mut categories: Vec<Category> = Vec::new();
        for i in bag_order(game) {
            let kind = game.item_kinds.get(&i.model).copied();
            if !categories.iter().any(|c| c.kind == kind) {
                let name = kind
                    .map(|k| items.kinds.get(&k).cloned().unwrap_or_else(|| texts::unknown_text(k)))
                    .unwrap_or_else(|| texts::OTHER_ITEMS.to_owned());
                categories.push(Category { kind, name, items: Vec::new() });
            }
            if let Some(c) = categories.iter_mut().find(|c| c.kind == kind) {
                c.items.push(view(i));
            }
        }
        let s = game.stats.as_ref();
        let traits = s.map(|s| s.traits()).unwrap_or_default();
        let stats = BaseStat::ALL
            .into_iter()
            .map(|b| {
                let t = traits.get(usize::from(b.number() - 10)).copied().unwrap_or_default();
                StatLine { stat: b, base: t.base, equipment: t.equipment, other: t.gifts + t.effects, total: t.value() }
            })
            .collect();
        InventoryPanel {
            slots,
            categories,
            kamas: s.and_then(|s| s.kamas()).unwrap_or_default(),
            pods: game.pods,
            ap: s.and_then(|s| s.ap()).unwrap_or_default(),
            mp: s.and_then(|s| s.mp()).unwrap_or_default(),
            stats,
        }
    }

    /// How full the bag is, between 0 and 1.
    pub fn load(&self) -> f32 {
        match self.pods {
            Some((used, max)) if max > 0 => (used as f32 / max as f32).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// The text of the weight label.
    pub fn pods_text(&self) -> Option<String> {
        self.pods.map(|(used, max)| texts::pods(used, max))
    }

    /// The list the reserve panel shows: the worn items under their heading, then each kind of the bag under its name.
    pub fn lines(&self) -> Vec<InventoryLine> {
        let worn: Vec<InventoryLine> =
            self.slots.iter().filter_map(|s| s.item.clone()).map(InventoryLine::Item).collect();
        let mut v = Vec::new();
        if !worn.is_empty() {
            v.push(InventoryLine::Header(texts::WORN_ITEMS.to_owned()));
            v.extend(worn);
        }
        for c in &self.categories {
            v.push(InventoryLine::Header(c.name.clone()));
            v.extend(c.items.iter().cloned().map(InventoryLine::Item));
        }
        v
    }

    /// The item at line `row` of [`Self::lines`] (none on a heading).
    pub fn item_at(&self, row: usize) -> Option<ItemView> {
        match self.lines().into_iter().nth(row)? {
            InventoryLine::Item(i) => Some(i),
            InventoryLine::Header(_) => None,
        }
    }

    /// An item of the panel, worn or in the bag.
    pub fn find(&self, id: u32) -> Option<&ItemView> {
        self.slots
            .iter()
            .filter_map(|s| s.item.as_ref())
            .chain(self.categories.iter().flat_map(|c| c.items.iter()))
            .find(|i| i.id == id)
    }

    /// The action button of an item: wear it, take it off or use it.
    pub fn activate(&self, id: u32) -> Option<ClientMessage> {
        Some(match self.find(id)?.action {
            ItemAction::Wear(p) => ClientMessage::MoveItem { id, position: i32::from(p), quantity: None },
            ItemAction::TakeOff => ClientMessage::MoveItem { id, position: -1, quantity: None },
            ItemAction::Use => ClientMessage::UseItem(id),
        })
    }

    /// A click on a worn slot: the item there goes back to the bag.
    pub fn unequip(&self, position: u8) -> Option<ClientMessage> {
        let id = self.slots.iter().find(|s| s.position == position)?.item.as_ref()?.id;
        Some(ClientMessage::MoveItem { id, position: -1, quantity: None })
    }
}
