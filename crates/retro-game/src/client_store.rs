//! What the client keeps for itself between sessions, per character: the saved equipment sets and the custom
//! shortcut keys. The server knows nothing of them (the reference client keeps them in a local file). A windowless
//! model: the text it reads and writes is JSON; the shell decides where the file lives.

use crate::help_ui::CustomKeys;
use crate::items_ui::{CustomSets, SavedSet, SET_PLACES};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The things kept for one character.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Kept {
    sets: Vec<Option<SavedSet>>,
    keys: CustomKeys,
}

/// What is kept, by character number.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClientStore {
    kept: BTreeMap<i64, Kept>,
}

fn set_to_json(s: &SavedSet) -> Value {
    json!({ "name": s.name, "icon": s.icon, "pieces": s.pieces.iter().map(|(p, m)| json!([p, m])).collect::<Vec<_>>() })
}

fn set_from_json(v: &Value) -> Option<SavedSet> {
    let pieces = v
        .get("pieces")?
        .as_array()?
        .iter()
        .filter_map(|p| Some((u8::try_from(p.get(0)?.as_u64()?).ok()?, u32::try_from(p.get(1)?.as_u64()?).ok()?)))
        .collect();
    Some(SavedSet {
        name: v.get("name")?.as_str()?.to_owned(),
        icon: v.get("icon").and_then(Value::as_u64).and_then(|i| u32::try_from(i).ok()),
        pieces,
    })
}

impl ClientStore {
    /// Reads the text a past session wrote; what is not understood is left out (an empty store is a new player).
    pub fn read(text: &str) -> Self {
        let mut store = ClientStore::default();
        let Ok(Value::Object(all)) = serde_json::from_str::<Value>(text) else { return store };
        for (id, v) in all {
            let Ok(id) = id.parse::<i64>() else { continue };
            let mut sets: Vec<Option<SavedSet>> = v
                .get("sets")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(set_from_json).collect())
                .unwrap_or_default();
            sets.resize(SET_PLACES, None);
            let keys = v
                .get("keys")
                .and_then(Value::as_object)
                .map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))).collect())
                .unwrap_or_default();
            store.kept.insert(id, Kept { sets, keys });
        }
        store
    }

    /// The text to write.
    pub fn write(&self) -> String {
        let all: serde_json::Map<String, Value> = self
            .kept
            .iter()
            .map(|(id, k)| {
                let sets: Vec<Value> = k.sets.iter().map(|s| s.as_ref().map_or(Value::Null, set_to_json)).collect();
                (id.to_string(), json!({ "sets": sets, "keys": k.keys }))
            })
            .collect();
        Value::Object(all).to_string()
    }

    /// Keeps what the character has now.
    pub fn capture(&mut self, character: i64, sets: &CustomSets, keys: &CustomKeys) {
        let empty = sets.places.iter().all(Option::is_none) && keys.is_empty();
        if empty && !self.kept.contains_key(&character) {
            return;
        }
        self.kept.insert(character, Kept { sets: sets.places.clone(), keys: keys.clone() });
    }

    /// Gives the character what was kept for it (nothing kept: nothing set).
    pub fn restore(&self, character: i64, sets: &mut CustomSets, keys: &mut CustomKeys) {
        let kept = self.kept.get(&character).cloned().unwrap_or_default();
        sets.places = if kept.sets.is_empty() { vec![None; SET_PLACES] } else { kept.sets };
        sets.picked = None;
        sets.edit = None;
        *keys = kept.keys;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_comes_back_after_a_round_trip() {
        let mut sets = CustomSets::default();
        sets.places[2] = Some(SavedSet { name: "Luta".into(), icon: Some(7), pieces: vec![(1, 10), (6, 20)] });
        let mut keys = CustomKeys::new();
        keys.insert("slot1".into(), "Q".into());
        let mut store = ClientStore::default();
        store.capture(42, &sets, &keys);
        let again = ClientStore::read(&store.write());
        assert_eq!(again, store);
        let (mut s2, mut k2) = (CustomSets::default(), CustomKeys::new());
        again.restore(42, &mut s2, &mut k2);
        assert_eq!(s2.places, sets.places);
        assert_eq!(k2, keys);
        // another character starts clean
        again.restore(43, &mut s2, &mut k2);
        assert!(s2.places.iter().all(Option::is_none) && k2.is_empty());
    }

    #[test]
    fn garbage_is_a_new_player() {
        assert_eq!(ClientStore::read("not json"), ClientStore::default());
        assert_eq!(ClientStore::read("[1]"), ClientStore::default());
    }

    #[test]
    fn an_empty_new_character_leaves_no_entry() {
        let mut store = ClientStore::default();
        store.capture(1, &CustomSets::default(), &CustomKeys::new());
        assert_eq!(store.write(), "{}");
    }
}
