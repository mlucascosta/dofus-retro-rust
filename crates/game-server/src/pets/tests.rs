use super::*;

const H: i64 = 3_600_000;
/// Wisdom (124, `7c`) fed by item type 34, and the vitality (125, `7d`) by model 7101.
const TABLE: &str = "# pets\n7000:3:5,72:7c|34:80:1:7001:7200\n7002:2:5,72:7d|7101#7102;7c|7103:10:2:0:0\n7003:1:0,0:7c|31,5#32,2;7d|33,10:100:1:0:0\n7004:0:0,0::0:0:0:0\n";

fn template(model: u32) -> Template {
    Pets::parse(TABLE).unwrap().get(model).unwrap().clone()
}

#[test]
fn the_table_reads_the_four_kinds_and_refuses_bad_lines() {
    let pets = Pets::parse(TABLE).unwrap();
    assert_eq!(pets.len(), 4);
    let pet_7000 = pets.get(7000).unwrap();
    assert_eq!((pet_7000.min_hours, pet_7000.max_hours, pet_7000.ceiling, pet_7000.gain), (5, 72, 80, 1));
    assert_eq!((pet_7000.ghost, pet_7000.potion), (7001, 7200));
    assert_eq!(pet_7000.effect_for(1, 34), Some(0x7c));
    assert_eq!(pet_7000.effect_for(1, 35), None);
    let by_model = pets.get(7002).unwrap();
    assert_eq!(by_model.effect_for(7102, 0), Some(0x7d));
    assert_eq!(by_model.effect_for(7103, 0), Some(0x7c));
    assert_eq!(by_model.effect_for(7104, 0), None);
    let souls = pets.get(7003).unwrap();
    assert_eq!(souls.soul_effect(32), Some(0x7c));
    assert_eq!(souls.soul_effect(33), Some(0x7d));
    assert_eq!(souls.soul_effect(99), None);
    assert!(!souls.ages() && !pets.get(7004).unwrap().ages() && pet_7000.ages());
    for bad in ["7000:3:5,72:7c|34:80:1:0", "7000:9:0,0::0:0:0:0", "7000:2:0,0:7c|x:0:0:0:0", "7000:2:0,0:7c:0:0:0:0"] {
        assert!(Pets::parse(bad).is_err(), "{bad}");
    }
    assert!(Pets::parse("7000:0:0,0::0:0:0:0\n7000:0:0,0::0:0:0:0").unwrap_err().contains("line 2"));
    // an interval that does not read is 0 and 0
    assert_eq!(Pets::parse("7000:2:x:7c|1:0:0:0:0").unwrap().get(7000).unwrap().max_hours, 0);
}

#[test]
fn the_state_is_shown_in_the_effects_with_the_date_of_the_last_meal() {
    // 2024-03-05 14:07:30 UTC
    let ms = 1_709_647_650_000;
    let mut state = PetState::new(7000, ms);
    let shown = show("7c#5#0#0#0d0+5", &state);
    assert_eq!(shown, "7c#5#0#0#0d0+5,320#a#0#a,326#0#0#0,328#7e8#cd#57f");
    state.corpulence = 2;
    state.life = 3;
    state.potion = true;
    let shown = show(&shown, &state);
    assert_eq!(shown, "7c#5#0#0#0d0+5,320#3#0#3,326#7#7#7,328#7e8#cd#57f,3ac#1##1");
    state.corpulence = -2;
    assert!(show(&shown, &state).contains("326#7#0#7"), "a thin pet shows 7 and 0");
}

#[test]
fn the_weight_counts_each_characteristic_by_its_factor_and_skips_the_state() {
    // 3 of 7c (x3), 2 of 8a (x2), 1 of b2 (x8), 4 of d2 (x4), 5 of 7d (x1), plus the state and a soul
    let text =
        "7c#3#0#0#0d0+3,8a#2#0#0#0d0+2,b2#1#0#0#0d0+1,d2#4#0#0#0d0+4,7d#5#0#0#0d0+5,320#a#0#a,326#7#0#7,2cd#20#0#9";
    assert_eq!(weight(text), 9 + 4 + 8 + 16 + 5);
}

#[test]
fn a_pet_with_no_corpulence_eats_at_any_time_and_one_meal_gives_one_gain() {
    let t = template(7000);
    let mut state = PetState::new(7000, 0);
    let (text, out) = eat(&t, &mut state, "320#a#0#a", 0x7c, 55, 100);
    assert_eq!(out.notices, vec!["029"]);
    assert_eq!((state.corpulence, state.meals, state.last_meal), (1, 0, 100));
    assert_eq!(value_of(&text, 0x7c), Some(1));
    assert!(text.contains("327#37##37"), "the last meal is the model of the food in hexadecimal: {text}");
    assert_eq!(out.fate, Fate::Alive);
}

#[test]
fn a_meal_before_the_minimum_fattens_and_from_the_second_costs_life() {
    let t = template(7000);
    let mut state = PetState { corpulence: 1, ..PetState::new(7000, 10 * H) };
    // 2 hours after the last meal, the minimum is 5
    let (text, out) = eat(&t, &mut state, "", 0x7c, 55, 12 * H);
    assert_eq!(out.notices, vec!["027"], "corpulence 2: it loses a life point");
    assert_eq!((state.corpulence, state.life), (2, 9));
    assert_eq!(value_of(&text, 0x7c), None, "no gain: the meals in a row stay 0");
    // the first excess (corpulence 0 going to 1 is the thin case; here 1 -> 2 above); a pet at 0 that is fed too soon is thin
    let mut state = PetState { corpulence: 0, ..PetState::new(7000, 10 * H) };
    let (_, out) = eat(&t, &mut state, "", 0x7c, 55, 11 * H);
    assert_eq!(out.notices, vec!["029"]);
}

#[test]
fn a_meal_after_the_minimum_gives_a_gain_without_changing_the_corpulence() {
    let t = template(7000);
    let mut state = PetState { corpulence: 1, ..PetState::new(7000, 0) };
    let (text, out) = eat(&t, &mut state, "7c#5#0#0#0d0+5", 0x7c, 55, 6 * H);
    assert_eq!(out.notices, vec!["032"]);
    assert_eq!((state.corpulence, state.meals, state.life), (1, 0, 10));
    assert_eq!(value_of(&text, 0x7c), Some(6));
    // exactly at the minimum nothing happens: neither too early nor late enough
    let mut state = PetState { corpulence: 1, ..PetState::new(7000, 0) };
    let (text, out) = eat(&t, &mut state, "", 0x7c, 55, 5 * H);
    assert!(out.notices.is_empty() && value_of(&text, 0x7c).is_none());
    assert_eq!(state.last_meal, 0);
}

#[test]
fn the_gain_stops_at_the_ceiling_of_the_characteristic_and_of_the_weight() {
    let t = template(7002); // ceiling 10, gain 2
    let state = PetState { corpulence: 1, ..PetState::new(7002, 0) };
    let at = |text: &str, state: &PetState| {
        let mut s = state.clone();
        eat(&t, &mut s, text, 0x7d, 7101, 6 * H).0
    };
    assert_eq!(value_of(&at("7d#9#0#0#0d0+9", &state), 0x7d), Some(10), "cut at the ceiling");
    // the weight is already the ceiling: nothing more
    assert_eq!(value_of(&at("7d#8#0#0#0d0+8,7c#2#0#0#0d0+2", &state), 0x7d), Some(8));
    // with the potion the limit is 110 per cent of the ceiling: weight 10 is below 11
    let potion = PetState { potion: true, ..state.clone() };
    assert_eq!(value_of(&at("7d#8#0#0#0d0+8,7c#0#0#0#0d0+0,7e#2#0#0#0d0+2", &potion), 0x7d), Some(10));
    // a characteristic the pet does not have yet starts at the gain with no cut
    let cheap = Template { ceiling: 1, gain: 5, ..t.clone() };
    let mut s = PetState { corpulence: 1, ..PetState::new(7002, 0) };
    assert_eq!(value_of(&eat(&cheap, &mut s, "", 0x7d, 7101, 6 * H).0, 0x7d), Some(5));
}

#[test]
fn a_pet_that_loses_its_last_life_point_eating_dies_into_its_ghost() {
    let t = template(7000);
    let mut state = PetState { corpulence: 2, life: 1, ..PetState::new(7000, 10 * H) };
    let (text, out) = eat(&t, &mut state, "", 0x7c, 55, 11 * H);
    assert_eq!(out.notices, vec!["027", "154"]);
    assert_eq!(out.fate, Fate::Ghost(7001));
    assert_eq!(state.life, 0);
    assert!(text.contains("320#0#0#0"));
    // without a ghost the object goes
    let no_ghost = template(7002);
    let mut state = PetState { corpulence: 2, life: 1, ..PetState::new(7002, 10 * H) };
    assert_eq!(eat(&no_ghost, &mut state, "", 0x7d, 7101, 11 * H).1.fate, Fate::Gone);
}

#[test]
fn the_life_food_gives_one_point_up_to_ten_and_nothing_to_the_dead() {
    let mut state = PetState { life: 4, ..PetState::new(7000, 0) };
    assert_eq!(restore_life(&mut state), Some("032"));
    assert_eq!(state.life, 5);
    state.life = 10;
    assert_eq!(restore_life(&mut state), Some("032"));
    assert_eq!(state.life, 10);
    state.life = 0;
    assert_eq!(restore_life(&mut state), None);
    assert_eq!(state.life, 0);
}

#[test]
fn the_potion_marks_the_item_and_not_the_state() {
    // the game puts effect 940 on the item only; the state's potion comes from a pet born with the effect
    let mut state = PetState::new(7000, 0);
    assert_eq!(give_potion(&state, "").as_deref(), Some("3ac#1##1"));
    assert!(!state.potion);
    state.potion = true;
    assert_eq!(give_potion(&state, ""), None);
}

#[test]
fn a_lost_fight_takes_one_life_point_and_the_last_one_kills() {
    let t = template(7000);
    let mut state = PetState::new(7000, 0);
    let (text, out) = lose_fight(&t, &mut state, "");
    assert_eq!((state.life, out.fate, out.notices.len()), (9, Fate::Alive, 0));
    assert!(text.contains("320#9#0#9"));
    state.life = 1;
    let (_, out) = lose_fight(&t, &mut state, &text);
    assert_eq!((out.fate, out.notices), (Fate::Ghost(7001), vec!["154"]));
}

#[test]
fn the_entry_into_the_game_thins_a_pet_that_was_not_fed_and_warns_one_that_was() {
    let t = template(7000); // max 72 hours
    let mut state = PetState { corpulence: 2, ..PetState::new(7000, 0) };
    let (_, out) = on_login(&t, &mut state, "", 150 * H).unwrap();
    // 150 / 72 = 2 meals forgotten
    assert_eq!((state.corpulence, state.life, state.last_meal), (0, 9, 150 * H));
    assert!(out.notices.is_empty());
    let mut state = PetState::new(7000, 0);
    let (_, out) = on_login(&t, &mut state, "", 10 * H).unwrap();
    assert_eq!((out.notices, state.life), (vec!["025"], 10));
    // the kinds that do not age are left alone
    let mut state = PetState::new(7003, 0);
    assert!(on_login(&template(7003), &mut state, "", 1000 * H).is_none());
    // the last life point dies
    let mut state = PetState { life: 1, ..PetState::new(7000, 0) };
    let (_, out) = on_login(&t, &mut state, "", 100 * H).unwrap();
    assert_eq!((out.fate, out.notices), (Fate::Ghost(7001), vec!["154"]));
}

#[test]
fn a_resurrection_makes_a_new_pet_with_one_life_point() {
    let mut state = PetState { life: 0, corpulence: -3, meals: 1, ..PetState::new(7000, 0) };
    resurrect(&mut state, 99);
    assert_eq!((state.life, state.corpulence, state.meals, state.last_meal), (1, 0, 0, 99));
}

#[test]
fn the_ghost_pet_comes_back_for_one_resurrection_item() {
    use crate::inventories::Inventories;
    let mut inventories = Inventories::default();
    let ghost = inventories.give("Bow", 7001, 1, "");
    inventories.set_pet(ghost, PetState { life: 0, corpulence: -3, meals: 4, ..PetState::new(7000, 0) });
    assert!(resurrect_ghost(&mut inventories, "Bow", ghost, 99).is_none(), "no resurrection item in the bag");
    let potion = inventories.give("Bow", RESURRECTION_ITEM, 2, "");
    let item = resurrect_ghost(&mut inventories, "Bow", ghost, 99).expect("it comes back");
    assert_eq!(item.model, 7000);
    assert!(item.effects.contains("#1#0#1"), "the life shown is 1: {}", item.effects);
    let state = inventories.pet(ghost).unwrap();
    assert_eq!((state.life, state.corpulence, state.meals, state.last_meal), (1, 0, 0, 99));
    assert_eq!(inventories.of("Bow").iter().find(|i| i.id == potion).unwrap().quantity, 1, "one item was spent");
    assert!(resurrect_ghost(&mut inventories, "Bow", ghost, 99).is_none(), "a living pet is not resurrected");
    assert!(resurrect_ghost(&mut inventories, "Bow", 999, 99).is_none(), "an object that is not a pet");
}

#[test]
fn souls_are_counted_by_monster_and_give_points_by_the_quantity_of_each() {
    let t = template(7003); // gain 1, ceiling 100; 7c: monster 31 needs 5, monster 32 needs 2
    let text = eat_souls(&t, "", &[(31, 7), (32, 5), (99, 3)]);
    assert!(text.contains("2cd#1f#0#7") && text.contains("2cd#20#0#5") && !text.contains("2cd#63"), "{text}");
    // 7c: 7/5 + 5/2 = 1 + 2 = 3; 7d: monster 33 is not killed, the souls of 31 and 32 count in full (quantity 1): 7 + 5 = 12
    assert_eq!(value_of(&text, 0x7c), Some(3));
    assert_eq!(value_of(&text, 0x7d), Some(12));
    // a second fight adds to the counters and never lowers a value
    let more = eat_souls(&t, &text, &[(32, 1)]);
    assert!(more.contains("2cd#20#0#6"), "{more}");
    assert_eq!(value_of(&more, 0x7c), Some(4), "7/5 + 6/2 = 4");
}

#[test]
fn a_pet_made_without_effects_shows_only_its_state_and_gets_its_characteristics_from_meals() {
    let state = PetState::new(7000, 1_700_000_000_000);
    let shown = show("", &state);
    assert_eq!(value_of(&shown, 0x7c), None, "no characteristic at birth");
    assert!(shown.contains("320#a#0#a"), "life 10: {shown}");
    assert!(shown.contains("326#0#0#0"), "no corpulence: {shown}");
    assert!(shown.contains("328#"), "the date of the last meal: {shown}");
}
