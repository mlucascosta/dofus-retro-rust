//! The levels of the learned spells come from the lang, but the `SL` message can arrive after the map is loaded (on
//! entering the game); the levels must then be filled on the next sync, or no spell is ever castable.

use retro_data::typed_lang::{GameLang, Spell, SpellLevel};
use retro_game::state::GameState;
use retro_protocol::map::LearnedSpell;
use retro_protocol::ServerMessage as S;

fn level(n: u8) -> SpellLevel {
    SpellLevel {
        level: n,
        effects: Vec::new(),
        critical_effects: Vec::new(),
        ap_cost: 5,
        range_min: 1,
        range_max: 5,
        critical_hit: 0,
        critical_failure: 0,
        line_only: false,
        line_of_sight: true,
        free_cell: false,
        boostable_range: false,
        undeciphered_11: 0,
        casts_per_turn: 0,
        casts_per_target: 0,
        cooldown: 0,
        zones: String::from("PaPa"),
        required_states: Vec::new(),
        forbidden_states: Vec::new(),
        required_level: 1,
        failure_ends_turn: false,
        id: 101,
    }
}

fn lang() -> GameLang {
    let mut lang = GameLang::default();
    lang.spells.insert(
        21,
        Spell { id: 21, name: String::from("synthetic"), description: String::new(), levels: vec![level(1)] },
    );
    lang
}

#[test]
fn spell_levels_are_filled_after_the_spell_list_arrives() {
    let lang = lang();
    let mut game = GameState::new(1);
    // the map is loaded first (its sync sees no spells yet), then the spell list arrives
    game.sync_spell_levels(&lang);
    assert!(game.spell_levels.is_empty());
    game.apply(&S::Spells(vec![LearnedSpell { id: 21, level: 1, position: String::from("2") }]));
    game.sync_spell_levels(&lang);
    assert_eq!(game.spell_levels.get(&21).map(|l| l.ap_cost), Some(5), "the learned spell has its level");
}

#[test]
fn a_new_spell_list_drops_the_old_levels() {
    let lang = lang();
    let mut game = GameState::new(1);
    game.apply(&S::Spells(vec![LearnedSpell { id: 21, level: 1, position: String::from("2") }]));
    game.sync_spell_levels(&lang);
    game.apply(&S::Spells(Vec::new()));
    assert!(game.spell_levels.is_empty());
}
