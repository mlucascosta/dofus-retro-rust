use super::*;

/// A source of rolls that gives the numbers in order (clamped to the range asked), then the lowest.
fn rolls(values: &[i64]) -> impl FnMut(i64, i64) -> i64 + '_ {
    let mut at = 0;
    move |low, high| {
        let v = values.get(at).copied().unwrap_or(low);
        at += 1;
        v.clamp(low, high)
    }
}

fn grown(id: u32, sex: u8) -> Mount {
    let mut m = Mount::new(id, "Bow", 10, sex, false);
    m.maturity = m.max_maturity();
    m.energy = 100;
    m
}

fn object(model: u32, durability: i32, max: i32) -> ParkObject {
    ParkObject { model, owner: CharacterId(1), durability, max }
}

fn fecund(id: u32, sex: u8) -> Mount {
    let mut m = grown(id, sex);
    m.level = 6;
    m.love = 8000;
    m.endurance = 8000;
    m
}

#[test]
fn each_model_range_is_one_kind_of_object() {
    assert_eq!(kind_of(7590), Some(Kind::Maturity));
    assert_eq!(kind_of(7682), Some(Kind::Maturity));
    assert_eq!(kind_of(7606), Some(Kind::Energy));
    assert_eq!(kind_of(7690), Some(Kind::Energy));
    assert_eq!(kind_of(7634), Some(Kind::Love));
    assert_eq!(kind_of(7700), Some(Kind::Love));
    assert_eq!(kind_of(7628), Some(Kind::Serenity));
    assert_eq!(kind_of(7746), Some(Kind::Serenity));
    assert_eq!(kind_of(7775), Some(Kind::Endurance));
    assert_eq!(kind_of(7629), Some(Kind::Calm));
    assert_eq!(kind_of(7774), Some(Kind::Calm));
    assert_eq!(kind_of(1), None);
    assert_eq!(kind_of(7680), None, "a hole in the ranges");
}

#[test]
fn an_object_wears_by_one_per_use_unless_its_model_does_not_wear() {
    let mut o = object(7590, 2, 100);
    assert_eq!((o.wear(), o.durability), (100, 1));
    assert_eq!((o.wear(), o.durability), (0, 0), "worn out gives no potency");
    assert_eq!(o.wear(), 0);
    let mut eternal = object(7605, 5, 80);
    assert_eq!((eternal.wear(), eternal.durability), (80, 5));
}

#[test]
fn the_tiredness_factor_follows_the_table_and_stops_at_the_limit() {
    let cases =
        [(0, 1.0), (160, 1.0), (161, 1.15), (171, 1.3), (190, 1.5), (205, 1.8), (215, 2.1), (225, 2.5), (235, 3.0)];
    for (fatigue, factor) in cases {
        assert_eq!(fatigue_factor(fatigue), factor, "tiredness {fatigue}");
    }
    assert_eq!(fatigue_factor(240), 0.0);
}

#[test]
fn the_maturity_object_works_only_with_the_serenity_near_zero_and_makes_a_young_one_grow() {
    let mut m = Mount::new(1, "Bow", 10, 0, false);
    m.size = 50;
    m.state = 5000;
    let mut o = object(7590, 10, 1000);
    assert_eq!(m.use_object(&mut o), Used::Done { potency: 1000, grew: false });
    assert_eq!(m.maturity, 0, "the serenity is too high");
    m.state = 0;
    let used = m.use_object(&mut o);
    assert_eq!(m.maturity, 10, "potency 1000 / 100");
    assert_eq!(used, Used::Done { potency: 1000, grew: false });
    m.maturity = 600;
    assert_eq!(m.use_object(&mut o), Used::Done { potency: 1000, grew: true });
    assert_eq!((m.maturity, m.size), (610, 100), "close to the 1000 maximum the young one is grown: 1000 / 610 is 1");
    assert_eq!(m.fatigue, 3, "each use tires by one");
    assert_eq!(m.state, -4, "a male's serenity drifts down by two each use");
}

#[test]
fn the_endurance_object_works_only_below_zero_serenity() {
    let mut m = grown(1, 0);
    m.state = 0;
    let mut o = object(7775, 10, 500);
    m.use_object(&mut o);
    assert_eq!(m.endurance, 0);
    m.state = -100;
    m.use_object(&mut o);
    assert_eq!(m.endurance, 5);
    m.capacities = vec![5];
    m.use_object(&mut o);
    assert_eq!(m.endurance, 5 + 5 + 1, "the capacity adds one");
}

#[test]
fn the_love_object_works_only_above_zero_serenity() {
    let mut m = grown(1, 1);
    m.state = 0;
    let mut o = object(7634, 10, 1000);
    m.use_object(&mut o);
    assert_eq!(m.love, 0, "serenity 0 is not above zero");
    assert_eq!(m.state, 2, "a female's serenity drifts up");
    m.use_object(&mut o);
    assert_eq!(m.love, 10);
    m.fatigue = 170;
    m.use_object(&mut o);
    assert_eq!(m.love, 10 + 11, "10 * 1.15 cut to 11");
}

#[test]
fn the_energy_object_takes_tiredness_off_and_stops_at_the_maximum() {
    let mut m = grown(1, 0);
    m.fatigue = 50;
    m.energy = m.max_energy() - 5;
    let mut o = object(7606, 10, 5000);
    m.use_object(&mut o);
    assert_eq!(m.fatigue, 30);
    assert_eq!(m.energy, m.max_energy());
    let mut m = grown(2, 0);
    m.energy = 0;
    m.use_object(&mut object(7607, 10, 500));
    assert_eq!(m.energy, 1, "500 / 500");
}

#[test]
fn the_serenity_object_raises_it_and_the_calm_object_lowers_it() {
    let mut m = grown(1, 0);
    m.use_object(&mut object(7733, 10, 1000));
    assert_eq!(m.state, 10 - 2, "10 up and the drift of a male");
    m.use_object(&mut object(7755, 10, 1000));
    assert_eq!(m.state, 8 - 10 - 2);
    m.state = -9999;
    m.use_object(&mut object(7755, 10, 100000));
    assert_eq!(m.state, -10_000, "never below the limit");
}

#[test]
fn a_worn_out_object_leaves_the_mount_as_it_was_but_for_the_drift() {
    let mut m = grown(1, 0);
    let mut o = object(7733, 1, 1000);
    assert_eq!(m.use_object(&mut o), Used::Done { potency: 0, grew: false });
    assert_eq!((m.state, m.fatigue), (-2, 1));
}

#[test]
fn a_mount_too_tired_or_ready_to_mate_ignores_the_object() {
    let mut tired = grown(1, 0);
    tired.fatigue = 240;
    let mut o = object(7733, 10, 1000);
    assert_eq!(tired.use_object(&mut o), Used::Refused);
    assert_eq!(o.durability, 10, "no wear either");
    assert_eq!(fecund(2, 0).use_object(&mut o), Used::Refused);
    assert_eq!(grown(3, 0).use_object(&mut object(1, 10, 10)), Used::Refused, "not a breeding object");
}

#[test]
fn an_hour_of_rest_takes_ten_off_and_stops_at_zero() {
    let mut m = grown(1, 0);
    m.fatigue = 25;
    m.rest_hour();
    assert_eq!(m.fatigue, 15);
    m.rest_hour();
    m.rest_hour();
    assert_eq!(m.fatigue, 0);
    let mut all = Mounts::default();
    let mut tired = grown(2, 0);
    tired.fatigue = 240;
    all.insert(tired);
    rest_all(&mut all);
    assert_eq!(all.get(2).unwrap().fatigue, 230);
}

#[test]
fn two_fecund_mounts_of_the_two_sexes_mate_and_pay_love_and_endurance() {
    let (mut f, mut m) = (fecund(1, 1), fecund(2, 0));
    assert_eq!(pair(&mut f, &mut m, 5_000), Some((1, 2)));
    assert_eq!((f.fecundated, f.couple), (Some(5_000), Some(2)));
    assert_eq!((f.love, f.endurance, m.love, m.endurance), (500, 500, 500, 500));
    assert_eq!((m.reproduction, f.reproduction), (1, 0), "the male counts it at once, the female at the birth");
    // the same sex, or one that is not fecund, or one that reproduced too much, does not mate
    assert_eq!(pair(&mut fecund(3, 0), &mut fecund(4, 0), 0), None);
    assert_eq!(pair(&mut fecund(3, 1), &mut grown(4, 0), 0), None);
    let mut old = fecund(5, 0);
    old.reproduction = 20;
    assert_eq!(pair(&mut fecund(6, 1), &mut old, 0), None);
    let mut castrated = fecund(7, 0);
    castrated.reproduction = -1;
    assert_eq!(pair(&mut fecund(8, 1), &mut castrated, 0), None);
}

#[test]
fn the_litter_is_one_or_two_and_the_reproductive_capacity_adds() {
    let (mother, father) = (fecund(1, 1), fecund(2, 0));
    assert_eq!(litter(&mother, Some(&father), &mut rolls(&[2])), 1);
    assert_eq!(litter(&mother, Some(&father), &mut rolls(&[7])), 2);
    assert_eq!(litter(&mother, Some(&father), &mut rolls(&[0])), 3);
    let mut reproductive = fecund(3, 0);
    reproductive.capacities = vec![3];
    assert_eq!(litter(&mother, Some(&reproductive), &mut rolls(&[2])), 2);
    assert_eq!(litter(&mother, Some(&reproductive), &mut rolls(&[7])), 3);
    assert_eq!(litter(&mother, Some(&reproductive), &mut rolls(&[0])), 4);
    let mut both = fecund(4, 1);
    both.capacities = vec![3];
    assert_eq!(litter(&both, Some(&reproductive), &mut rolls(&[2])), 4, "both reproductive double it");
}

#[test]
fn the_gestation_waits_gives_birth_and_is_lost_after_a_week() {
    let mut mother = fecund(1, 1);
    let term = mother.gestation_hours();
    assert_eq!(term, 24, "(36 + 12) / 2 for generation 1");
    assert_eq!(gestate(&mut mother, None, 0, &mut rolls(&[])), Gestation::Waiting, "not pregnant");
    mother.fecundated = Some(0);
    assert_eq!(gestate(&mut mother, None, (term - 1) * HOUR_MS, &mut rolls(&[])), Gestation::Waiting);
    assert_eq!(gestate(&mut mother, None, term * HOUR_MS, &mut rolls(&[2])), Gestation::Born(1));
    assert_eq!((mother.fecundated, mother.reproduction), (None, 1));
    mother.fecundated = Some(0);
    mother.love = 8000;
    let late = (term + 24 * 7) * HOUR_MS;
    assert_eq!(gestate(&mut mother, None, late, &mut rolls(&[])), Gestation::Lost);
    assert_eq!((mother.fecundated, mother.reproduction, mother.love), (None, 2, 500));
}

#[test]
fn the_generation_sets_the_gestation_time() {
    assert_eq!(Mount::new(1, "Bow", 3, 1, false).gestation_hours(), (36 + 36) / 2);
}

#[test]
fn the_foal_colour_comes_from_the_crossing_table() {
    let (mother, father) = (Mount::new(1, "Bow", 10, 1, false), Mount::new(2, "Bow", 18, 0, false));
    // no ancestors: each parent passes its own colour; 10 and 18 cross into 46; the last roll picks the crossing
    assert_eq!(foal_color(&mother, &father, &mut rolls(&[0, 0, 2])), 46);
    assert_eq!(foal_color(&mother, &father, &mut rolls(&[0, 0, 0])), 10);
    assert_eq!(foal_color(&mother, &father, &mut rolls(&[0, 0, 1])), 18);
    // the same colour twice has no draw of the crossing: the colour itself
    let twin = Mount::new(3, "Bow", 18, 1, false);
    assert_eq!(foal_color(&twin, &father, &mut rolls(&[0, 0, 2])), 18);
    // a wild 75 counts as 10
    let wild = Mount::new(4, "Bow", 75, 1, false);
    assert_eq!(foal_color(&wild, &father, &mut rolls(&[0, 0, 2])), 46);
}

#[test]
fn a_pair_without_a_crossing_takes_a_colour_of_the_ancestors() {
    let mut mother = Mount::new(1, "Bow", 5, 1, false);
    let mut father = Mount::new(2, "Bow", 6, 0, false);
    mother.ancestors = "20,?,?,?,?,?,?,?,?,?,?,?,?,?".into();
    father.ancestors = "21,?,?,?,?,?,?,?,?,?,?,?,?,?".into();
    // the pools hold 25 of the ancestor and 33 of the own colour; roll 0 gives each parent its ancestor (20 and 21 cross
    // into 35); the last roll 0 takes the lower of the pair
    assert_eq!(foal_color(&mother, &father, &mut rolls(&[0, 0, 0])), 20);
    // 5 and 6 have no crossing: the colour is drawn from the ancestors of the father, then of the mother
    assert_eq!(foal_color(&mother, &father, &mut rolls(&[40, 40, 0])), 21);
    assert_eq!(foal_color(&mother, &father, &mut rolls(&[40, 40, 25])), 20);
}

#[test]
fn a_foal_is_young_and_has_the_ancestors_of_both_parents() {
    let mut mother = Mount::new(1, "Bow", 10, 1, false);
    let mut father = Mount::new(2, "Bow", 10, 0, false);
    mother.ancestors = "11,12,13,14,15,16,?,?,?,?,?,?,?,?".into();
    father.ancestors = "21,22,23,24,25,26,?,?,?,?,?,?,?,?".into();
    mother.stable = Some(7);
    let baby = foal(9, &mother, &father, &mut rolls(&[0, 0, 0, 1, 15000, 5]));
    assert_eq!(baby.id, 9);
    assert_eq!(baby.ancestors, "10,10,21,22,11,12,23,24,25,26,13,14,15,16");
    assert_eq!((baby.size, baby.level, baby.reproduction, baby.owner.as_str()), (50, 1, 0, "Bow"));
    assert_eq!((baby.sex, baby.state, baby.stable, baby.raising), (1, 5000, Some(7), false));
    assert!(baby.capacities.is_empty());
}

#[test]
fn a_foal_may_get_a_random_capacity_or_one_of_the_parents() {
    let (mother, mut father) = (Mount::new(1, "Bow", 10, 1, false), Mount::new(2, "Bow", 10, 0, false));
    let lucky = foal(9, &mother, &father, &mut rolls(&[0, 0, 0, 0, 10000, 0, 6]));
    assert_eq!(lucky.capacities, vec![6], "a 0 of 0 to 20 gives a capacity of 1 to 8");
    father.capacities = vec![2, 4];
    let inherited = foal(9, &mother, &father, &mut rolls(&[0, 0, 0, 0, 10000, 9, 0, 0, 1]));
    assert_eq!(inherited.capacities, vec![4], "the roll 0 of 0 to 10, the father's second capacity");
    let none = foal(9, &mother, &father, &mut rolls(&[0, 0, 0, 0, 10000, 9, 0, 1, 1]));
    assert!(none.capacities.is_empty(), "the half of the time takes none");
}

#[test]
fn an_object_is_placed_only_by_a_guild_member_with_the_right_on_a_free_cell_with_room() {
    let mut park = ParkState::default();
    let cells = [50, 51];
    let place =
        |park: &mut ParkState, cell, guild, right| park.place(cell, object(7590, 5, 5), &cells, 2, guild, right);
    assert_eq!(place(&mut park, 50, false, true), Err(PlaceRefusal::NoGuild));
    assert_eq!(place(&mut park, 50, true, false), Err(PlaceRefusal::NoRight));
    assert_eq!(place(&mut park, 99, true, true), Err(PlaceRefusal::BadCell));
    assert_eq!(place(&mut park, 50, true, true), Ok(()));
    assert_eq!(place(&mut park, 50, true, true), Err(PlaceRefusal::BadCell), "the cell is taken");
    assert_eq!(place(&mut park, 51, true, true), Ok(()));
    assert_eq!(park.place(51, object(7590, 5, 5), &[50, 51, 52], 2, true, true), Err(PlaceRefusal::BadCell));
    assert_eq!(park.place(52, object(7590, 5, 5), &[50, 51, 52], 2, true, true), Err(PlaceRefusal::Full));
}

#[test]
fn the_price_is_the_base_price_until_somebody_sets_it() {
    let mut park = ParkState::default();
    assert_eq!(park.price_or(800), 800);
    park.price = Some(0);
    assert_eq!(park.price_or(800), 0);
}

fn penned(id: u32, sex: u8, map: u32) -> Mount {
    let mut m = fecund(id, sex);
    m.stable = Some(map);
    m.raising = true;
    m
}

#[test]
fn a_mount_in_a_pen_uses_an_object_of_its_paddock_and_the_object_wears() {
    let mut mounts = Mounts::default();
    let mut m = penned(1, 0, 7);
    m.love = 0;
    m.level = 1; // not fecund
    mounts.insert(m);
    mounts.park_mut(7).objects.insert(50, object(7733, 3, 1000));
    let (cell, o, grew) = graze(&mut mounts, 7, 1, &mut rolls(&[0])).unwrap();
    assert_eq!((cell, o.durability, grew), (50, 2, false));
    assert_eq!(mounts.park(7).unwrap().objects[&50].durability, 2, "the paddock keeps the wear");
    assert_eq!(mounts.get(1).unwrap().state, 10 - 2);
    assert!(graze(&mut mounts, 8, 1, &mut rolls(&[0])).is_none(), "another paddock has no objects");
    mounts.get_mut(1).unwrap().raising = false;
    assert!(graze(&mut mounts, 7, 1, &mut rolls(&[0])).is_none(), "a mount in the stable does not walk");
}

#[test]
fn the_pen_pairs_a_female_and_a_male_once_and_a_wild_male_leaves() {
    let mut mounts = Mounts::default();
    mounts.insert(penned(1, 1, 7));
    mounts.insert(penned(2, 0, 7));
    mounts.insert(penned(3, 0, 7));
    let mut wild = penned(4, 0, 7);
    wild.savage = true;
    mounts.insert(wild);
    assert_eq!(pair_up(&mut mounts, 7, 1_000), vec![(1, 2)], "one mate for the female");
    assert_eq!(mounts.get(1).unwrap().couple, Some(2));
    assert!(pair_up(&mut mounts, 7, 1_000).is_empty(), "the pregnant one is not paired again");
    let mut mounts = Mounts::default();
    mounts.insert(penned(1, 1, 7));
    let mut wild = penned(4, 0, 7);
    wild.savage = true;
    mounts.insert(wild);
    assert_eq!(pair_up(&mut mounts, 7, 1_000), vec![(1, 4)]);
    let gone = mounts.get(4).unwrap();
    assert_eq!((gone.raising, gone.stable, gone.owner.as_str()), (false, None, ""));
    assert!(!mounts.in_certificate(4), "it is nobody's certificate");
}

#[test]
fn a_birth_puts_the_foals_in_the_stable_and_a_wild_father_is_gone() {
    let mut mounts = Mounts::default();
    let mut mother = penned(1, 1, 7);
    mother.fecundated = Some(0);
    mother.couple = Some(2);
    mounts.insert(mother);
    let mut father = grown(2, 0);
    father.savage = true;
    mounts.insert(father);
    let due = 25 * HOUR_MS;
    let out = deliver(&mut mounts, 7, due, &mut rolls(&[7]));
    assert_eq!(out, vec![Delivery::Born { mother: 1, owner: "Bow".into(), young: vec![3, 4] }]);
    assert!(mounts.get(2).is_none(), "the wild father is deleted");
    for id in [3, 4] {
        let baby = mounts.get(id).unwrap();
        assert_eq!((baby.size, baby.stable, baby.raising, baby.owner.as_str()), (50, Some(7), false, "Bow"));
    }
    let mother = mounts.get(1).unwrap();
    assert_eq!((mother.fecundated, mother.couple, mother.reproduction), (None, None, 1));
    assert!(deliver(&mut mounts, 7, due, &mut rolls(&[7])).is_empty(), "nothing more is due");
}

#[test]
fn a_wild_mother_is_gone_after_the_birth_and_a_lost_litter_is_told() {
    let mut mounts = Mounts::default();
    let mut mother = penned(1, 1, 7);
    mother.savage = true;
    mother.fecundated = Some(0);
    mounts.insert(mother);
    deliver(&mut mounts, 7, 25 * HOUR_MS, &mut rolls(&[2]));
    assert!(mounts.get(1).is_none());
    let mut late = penned(9, 1, 7);
    late.fecundated = Some(0);
    mounts.insert(late);
    let out = deliver(&mut mounts, 7, 500 * HOUR_MS, &mut rolls(&[]));
    assert_eq!(out, vec![Delivery::Lost { mother: 9, owner: "Bow".into() }]);
}

#[test]
fn the_clock_gives_the_hour_of_rest_and_lets_the_pens_work() {
    let mut mounts = Mounts::default();
    let mut m = penned(1, 0, 7);
    m.level = 1;
    m.fatigue = 100;
    mounts.insert(m);
    mounts.park_mut(7).objects.insert(50, object(7733, 3, 1000));
    let mut schedule = Schedule::default();
    let start = 100 * HOUR_MS;
    let first = tick(&mut mounts, &mut schedule, start, &mut rolls(&[0]));
    assert_eq!(first.len(), 1, "the first look works the pen");
    assert_eq!(mounts.get(1).unwrap().fatigue, 101, "and sets the hour without resting");
    assert!(tick(&mut mounts, &mut schedule, start + 1_000, &mut rolls(&[0])).is_empty(), "too soon");
    let later = tick(&mut mounts, &mut schedule, start + 2 * HOUR_MS, &mut rolls(&[0]));
    assert_eq!(later.len(), 1);
    assert_eq!(mounts.get(1).unwrap().fatigue, 101 - 20 + 1, "two hours of rest and one more use");
}

#[test]
fn the_teleport_to_a_paddock_of_the_guild_needs_the_guild_the_paddock_and_the_item() {
    assert_eq!(guild_paddock_check(None, Some(3), true), Err("1135"), "no guild");
    assert_eq!(guild_paddock_check(Some(3), None, true), Err("1135"), "a paddock of nobody's guild");
    assert_eq!(guild_paddock_check(Some(3), Some(4), true), Err("1135"), "another guild");
    assert_eq!(guild_paddock_check(Some(3), Some(3), false), Err("1159"), "no item");
    assert_eq!(guild_paddock_check(Some(3), Some(3), true), Ok(()));
}

#[test]
fn the_clock_records_the_wild_male_that_left_the_pen_with_the_one_that_raised_it() {
    let mut mounts = Mounts::default();
    mounts.insert(penned(1, 1, 7));
    let mut wild = penned(4, 0, 7);
    wild.savage = true;
    mounts.insert(wild);
    let mut schedule = Schedule::default();
    tick(&mut mounts, &mut schedule, 100 * HOUR_MS, &mut rolls(&[0]));
    assert_eq!(schedule.left, vec![Departure { map: 7, mount: 4, owner: "Bow".into() }]);
    tick(&mut mounts, &mut schedule, 100 * HOUR_MS + 2 * GRAZE_EVERY_MS, &mut rolls(&[0]));
    assert_eq!(schedule.left.len(), 1, "it left once");
}

#[test]
fn a_pen_actor_shows_the_color_size_owner_and_level_of_the_mount() {
    let mut m = penned(4, 0, 7);
    m.name = "Trotter".into();
    m.color = 88;
    m.size = 80;
    m.level = 12;
    let actor = pen_actor(&m, 60);
    assert_eq!(actor.write(), "60;1;0;4;Trotter;-9;7005^80;Bow;12;88");
    m.owner = String::new();
    assert!(pen_actor(&m, 60).write().contains(";Sem dono;"));
}

fn open_grid() -> retro_game::grid::Grid {
    let synth = retro_game::synthetic::maps().remove(0);
    retro_game::grid::Grid::from_cells(synth.plain.width, synth.plain.height, &synth.plain.cells)
}

#[test]
fn a_mount_walks_up_to_three_cells_and_stops_before_a_door_an_object_or_a_blocked_cell() {
    let grid = open_grid();
    let from = 200;
    let ahead = |n: usize| (0..n).fold(from, |c, _| grid.neighbor(c, 1, false));
    let first = ahead(1);
    assert!(grid.walkable(first, false), "the synthetic map is open around the start");
    let none = BTreeMap::new();
    let (cell, notice) = walk_step(&grid, from, 1, -1, &none, 5, 7).expect("walks");
    assert_eq!(cell, ahead(3), "three cells");
    let retro_protocol::ServerMessage::Movement { action, actor, path } = notice else { panic!("a movement") };
    assert_eq!((action, actor, path.0.len()), (5, 7, 4), "the path has the start and the three cells");
    // the door stops it before the door, an object before the object, the first cell blocked gives no step
    assert_eq!(walk_step(&grid, from, 1, ahead(3), &none, 1, 7).map(|w| w.0), Some(ahead(2)));
    let mut objects = BTreeMap::new();
    objects.insert(ahead(2), object(7590, 10, 10));
    assert_eq!(walk_step(&grid, from, 1, -1, &objects, 1, 7).map(|w| w.0), Some(ahead(1)));
    assert!(walk_step(&grid, from, 1, first, &none, 1, 7).is_none(), "the door is the first cell");
}

#[test]
fn the_mounts_in_the_pen_walk_on_the_beat_of_the_clock_and_keep_their_cell() {
    let grid = open_grid();
    let mut mounts = Mounts::default();
    let mut mount = grown(1, 0);
    mount.stable = Some(4000);
    mount.raising = true;
    mounts.insert(mount);
    let mut schedule = Schedule::default();
    let grid_of = |_: u32| Some(grid.clone());
    let place = |_: u32| Some((200, -1));
    let now = 10 * GRAZE_EVERY_MS;
    let walked = walk_pens(&mut mounts, &mut schedule, now, &grid_of, &place, &mut rolls(&[0]));
    assert_eq!(walked.len(), 1);
    let cell = mounts.get(1).unwrap().pen_cell.expect("walked");
    assert_ne!(cell, 200);
    // too soon: nothing; on the next beat it goes on from where it is
    assert!(walk_pens(&mut mounts, &mut schedule, now + 1, &grid_of, &place, &mut rolls(&[0])).is_empty());
    let again = walk_pens(&mut mounts, &mut schedule, now + GRAZE_EVERY_MS, &grid_of, &place, &mut rolls(&[2]));
    assert_eq!(again.len(), 1);
    assert_ne!(mounts.get(1).unwrap().pen_cell, Some(cell));
    // a pen without a grid keeps its mounts still
    let mut still = Mounts::default();
    let mut other = grown(2, 1);
    other.stable = Some(4000);
    other.raising = true;
    still.insert(other);
    assert!(walk_pens(&mut still, &mut Schedule::default(), now, &|_| None, &place, &mut rolls(&[0])).is_empty());
}

/// Walks a mount once in direction 1 from the start cell with one object two cells ahead. Returns the mounts, the cell
/// just before the object, the object cell and the walk notices.
fn walk_toward_object(
    object: ParkObject,
    prepare: impl FnOnce(&mut Mount),
) -> (Mounts, i32, i32, Vec<(u32, retro_protocol::ServerMessage)>) {
    let grid = open_grid();
    let before = grid.neighbor(200, 1, false);
    let object_cell = grid.neighbor(before, 1, false);
    let mut mounts = Mounts::default();
    let mut mount = grown(1, 0);
    mount.stable = Some(7);
    mount.raising = true;
    prepare(&mut mount);
    mounts.insert(mount);
    mounts.park_mut(7).objects.insert(object_cell, object);
    let mut schedule = Schedule::default();
    let grid_of = |_: u32| Some(grid.clone());
    let place = |_: u32| Some((200, -1));
    let now = 10 * GRAZE_EVERY_MS;
    let walked = walk_pens(&mut mounts, &mut schedule, now, &grid_of, &place, &mut rolls(&[0]));
    (mounts, before, object_cell, walked)
}

#[test]
fn a_mount_walking_next_to_an_object_uses_it_and_the_object_wears() {
    let (mounts, before, cell, walked) = walk_toward_object(object(7590, 10, 1000), |m| {
        m.maturity = 0;
        m.size = 100;
    });
    assert_eq!(walked.len(), 1);
    let mount = mounts.get(1).unwrap();
    assert_eq!(mount.pen_cell, Some(before), "stops on the cell before the object, not on it");
    assert_ne!(mount.pen_cell, Some(cell));
    assert_eq!(mounts.park(7).unwrap().objects.get(&cell).unwrap().durability, 9, "one use wears one point");
    assert_eq!(mount.maturity, 10, "the maturity object raised the maturity");
    assert_eq!(mount.fatigue, 1, "one use adds one fatigue");
}

#[test]
fn a_mount_next_to_a_calm_object_lowers_its_serenity_and_the_object_wears() {
    let (mounts, before, cell, walked) = walk_toward_object(object(7755, 10, 1000), |m| m.state = 0);
    assert_eq!(walked.len(), 1);
    let mount = mounts.get(1).unwrap();
    assert_eq!(mount.pen_cell, Some(before), "stops before the object");
    assert_eq!(mount.state, -12, "10 down and the drift of a male");
    assert_eq!(mount.fatigue, 1);
    assert_eq!(mounts.park(7).unwrap().objects.get(&cell).unwrap().durability, 9);
}

#[test]
fn a_mount_next_to_a_serenity_object_raises_its_serenity_and_the_object_wears() {
    let (mounts, before, cell, walked) = walk_toward_object(object(7733, 10, 1000), |m| m.state = 0);
    assert_eq!(walked.len(), 1);
    let mount = mounts.get(1).unwrap();
    assert_eq!(mount.pen_cell, Some(before), "stops before the object");
    assert_eq!(mount.state, 8, "10 up and the drift of a male");
    assert_eq!(mount.fatigue, 1);
    assert_eq!(mounts.park(7).unwrap().objects.get(&cell).unwrap().durability, 9);
}

#[test]
fn a_mount_next_to_an_endurance_object_raises_its_endurance_below_zero_serenity_and_the_object_wears() {
    let (mounts, before, cell, walked) = walk_toward_object(object(7775, 10, 1000), |m| m.state = -100);
    assert_eq!(walked.len(), 1);
    let mount = mounts.get(1).unwrap();
    assert_eq!(mount.pen_cell, Some(before), "stops before the object");
    assert_eq!(mount.endurance, 10);
    assert_eq!(mount.state, -102, "the drift of a male");
    assert_eq!(mount.fatigue, 1);
    assert_eq!(mounts.park(7).unwrap().objects.get(&cell).unwrap().durability, 9);
}

#[test]
fn a_mount_next_to_an_energy_object_raises_its_energy_and_the_object_wears() {
    let (mounts, before, cell, walked) = walk_toward_object(object(7607, 10, 5000), |m| {
        m.fatigue = 100;
        m.energy = 0;
    });
    assert_eq!(walked.len(), 1);
    let mount = mounts.get(1).unwrap();
    assert_eq!(mount.pen_cell, Some(before), "stops before the object");
    assert_eq!(mount.energy, 10, "5000 / 500");
    assert_eq!(mount.fatigue, 80, "the energy object takes 20 tiredness off");
    assert_eq!(mount.state, -2, "the drift of a male");
    assert_eq!(mounts.park(7).unwrap().objects.get(&cell).unwrap().durability, 9);
}

#[test]
fn a_mount_next_to_a_love_object_raises_its_love_above_zero_serenity_and_the_object_wears() {
    let (mounts, before, cell, walked) = walk_toward_object(object(7635, 10, 1000), |m| {
        m.state = 100;
        m.love = 0;
    });
    assert_eq!(walked.len(), 1);
    let mount = mounts.get(1).unwrap();
    assert_eq!(mount.pen_cell, Some(before), "stops before the object");
    assert_eq!(mount.love, 10);
    assert_eq!(mount.state, 98, "the drift of a male");
    assert_eq!(mount.fatigue, 1);
    assert_eq!(mounts.park(7).unwrap().objects.get(&cell).unwrap().durability, 9);
}

#[test]
fn a_mount_at_fatigue_240_stops_before_an_object_and_does_not_use_it() {
    let (mounts, before, cell, walked) = walk_toward_object(object(7755, 10, 1000), |m| m.fatigue = 240);
    assert_eq!(walked.len(), 1);
    let mount = mounts.get(1).unwrap();
    assert_eq!(mount.pen_cell, Some(before), "stops before the object");
    assert_eq!((mount.fatigue, mount.state), (240, 0), "no use at 240");
    assert_eq!(mounts.park(7).unwrap().objects.get(&cell).unwrap().durability, 10, "no wear either");
}

#[test]
fn a_mount_at_fatigue_239_uses_the_object_next_to_it() {
    let (mounts, before, cell, walked) = walk_toward_object(object(7755, 10, 1000), |m| m.fatigue = 239);
    assert_eq!(walked.len(), 1);
    let mount = mounts.get(1).unwrap();
    assert_eq!(mount.pen_cell, Some(before), "stops before the object");
    assert_ne!(mount.state, 0, "used below 240");
    assert_eq!(mount.fatigue, 240, "tired by one more");
    assert_eq!(mounts.park(7).unwrap().objects.get(&cell).unwrap().durability, 9);
}

#[test]
fn a_fecund_mount_stops_before_an_object_and_does_not_use_it() {
    let (mounts, before, cell, walked) = walk_toward_object(object(7755, 10, 1000), |m| {
        m.level = 6;
        m.love = 8000;
        m.endurance = 8000;
    });
    assert_eq!(mounts.get(1).unwrap().fecund(), 10);
    assert_eq!(walked.len(), 1);
    let mount = mounts.get(1).unwrap();
    assert_eq!(mount.pen_cell, Some(before), "stops before the object");
    assert_eq!((mount.fatigue, mount.state), (0, 0), "no use when fecund");
    assert_eq!(mounts.park(7).unwrap().objects.get(&cell).unwrap().durability, 10, "no wear either");
}
