use super::*;

fn grown(color: u32) -> Mount {
    let mut m = Mount::new(1, "Bow", color, 0, false);
    m.maturity = m.max_maturity();
    m.energy = 100;
    m
}

#[test]
fn a_new_mount_starts_as_the_game_makes_it() {
    let m = Mount::new(7, "Bow", 10, 1, false);
    assert_eq!((m.level, m.exp, m.fatigue, m.energy, m.size, m.reproduction), (1, 0, 0, 0, 100, 0));
    assert_eq!(m.name, "SansNom");
    assert_eq!(m.ancestors, "?,?,?,?,?,?,?,?,?,?,?,?,?,?");
    assert_eq!(Mount::new(7, "Bow", 75, 0, false).reproduction, -1);
    assert_eq!(Mount::new(7, "Bow", 88, 0, false).reproduction, -1);
}

#[test]
fn the_generation_gives_pods_energy_and_maturity() {
    // color 10 is generation 1, color 3 is generation 3, an unknown color is generation 1
    assert_eq!((generation(10), generation(3), generation(9999)), (1, 3, 1));
    let mut m = Mount::new(1, "Bow", 3, 0, false);
    m.level = 10;
    assert_eq!(m.max_pods(), (100 + 150 - 1) + (5 + 5) * 10);
    assert_eq!(m.max_energy(), 1000 + 300 - 1 + 10 + 5);
    assert_eq!(m.max_maturity(), 3000);
}

#[test]
fn the_color_scales_its_characteristics_with_the_level() {
    // color 3: vitality (125) lvl/2 and agility (119) lvl/1.25
    assert_eq!(stats(3, 100), vec![(119, 80), (125, 50)]);
    assert_eq!(stats(3, 1), vec![], "values of zero are not shown");
    // color 1 and a color that is not in the table give nothing
    assert!(stats(1, 100).is_empty() && stats(9999, 100).is_empty());
    // color 20: initiative lvl*10 and the summons lvl/50
    assert_eq!(stats(20, 100), vec![(174, 1000), (182, 2)]);
}

#[test]
fn the_experience_table_and_the_level_up() {
    assert_eq!((xp_floor(1), xp_ceiling(1)), (0, 1000));
    assert_eq!((xp_floor(2), xp_ceiling(2)), (1000, 125 * 3 * 4 + 250));
    assert_eq!(xp_floor(100), xp_ceiling(100), "the highest level has no more ceiling");
    let mut m = Mount::new(1, "Bow", 10, 0, false);
    m.add_xp(999);
    assert_eq!(m.level, 1);
    m.add_xp(1);
    assert_eq!(m.level, 2);
    m.add_xp(100_000);
    assert!(m.level > 10 && m.level <= 100);
    m.add_xp(u64::MAX / 4);
    assert_eq!(m.level, 100);
}

#[test]
fn riding_needs_a_grown_rested_mount_and_energy_for_the_tiredness() {
    let mut m = Mount::new(1, "Bow", 10, 0, false);
    assert_eq!(m.toggle(false), Ride::NotMountable, "not mature");
    let mut m = grown(10);
    m.savage = true;
    assert_eq!(m.toggle(false), Ride::NotMountable, "savage");
    let mut m = grown(10);
    m.fatigue = 240;
    assert_eq!(m.toggle(false), Ride::NotMountable, "exhausted");
    let mut m = grown(10);
    m.energy = 3;
    assert_eq!(m.toggle(false), Ride::Tired);
    assert_eq!(m.energy, 3);
    let mut m = grown(10);
    assert_eq!(m.toggle(false), Ride::Changed { riding: true, exhausted: false });
    assert_eq!(m.energy, 96, "the cost at tiredness 0 is 4");
    // getting off costs nothing but still needs the energy of the cost
    assert_eq!(m.toggle(true), Ride::Changed { riding: false, exhausted: false });
    assert_eq!(m.energy, 96);
    m.energy = 3;
    assert_eq!(m.toggle(true), Ride::Tired, "the check holds when getting off too");
    // the last energy is spent: the state changes and the mount is out of energy
    let mut m = grown(10);
    m.energy = 4;
    assert_eq!(m.toggle(false), Ride::Changed { riding: true, exhausted: true });
    assert_eq!(m.energy, 0);
}

#[test]
fn a_young_mount_of_size_fifty_grows_when_it_can_be_ridden() {
    let mut m = grown(10);
    m.size = 50;
    assert_eq!(m.mountable(), 1);
    assert_eq!(m.size, 100);
}

#[test]
fn the_cost_goes_up_with_the_tiredness() {
    let costs: Vec<i32> = [0, 170, 171, 179, 180, 199, 200, 209, 210, 219, 220, 229, 230, 240, 241]
        .iter()
        .map(|f| ride_cost(*f))
        .collect();
    assert_eq!(costs, vec![4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 10, 10, 12, 12, 10]);
}

#[test]
fn the_packet_of_a_mount_has_the_fields_in_order() {
    let mut m = grown(3);
    m.id = 12;
    m.level = 100;
    m.exp = 5;
    m.name = "Rex".into();
    m.capacities = vec![1, 8];
    m.love = 7500;
    m.endurance = 7500;
    m.energy = 50;
    m.fatigue = 9;
    let text = m.parse(10 * HOUR_MS, 4 * HOUR_MS);
    assert_eq!(
        text,
        format!(
            "12:3:?,?,?,?,?,?,?,?,?,?,?,?,?,?:,,1,8:Rex:0:5,{},{}:100:1:{}:0:7500,10000:3000,3000:50,{}:0,-10000,10000:7500,10000:7:10:77#50#0#0,7d#32#0#0:9,240:0,20:",
            xp_floor(100),
            xp_ceiling(100),
            m.max_pods(),
            m.max_energy()
        )
    );
}

#[test]
fn the_packet_without_capacities_says_zero_and_without_a_gestation_minus_one() {
    let mut m = Mount::new(1, "Bow", 10, 0, false);
    let text = m.parse(0, -1);
    assert!(text.starts_with("1:10:?,?,?,?,?,?,?,?,?,?,?,?,?,?:,,0:SansNom:0:0,0,1000:1:0:"), "{text}");
    assert!(text.contains(":-1:0:"), "{text}");
}

#[test]
fn the_fight_share_follows_the_levels_and_the_percent() {
    // 0 percent: p = 0.2, k = 0.1 when the levels are 0 to 9 apart: the mount gets 2 per cent of the xp, the character all
    assert_eq!(fight_share(1000, 0, 60, 55), (20, 1000));
    // 50 percent: p = 0.7; the mount gets 70 and the character keeps xp - xp*0.5 = 500
    assert_eq!(fight_share(1000, 50, 60, 60), (70, 500));
    // the levels far apart use the smaller coefficient
    assert_eq!(fight_share(1000, 0, 100, 1), (2, 1000));
    assert_eq!(fight_share(1000, 0, 100, 45).0, (1000.0_f64 * 0.2 * 0.02).round() as u64);
    // more than 90 percent counts as 90
    assert_eq!(fight_share(1000, 200, 60, 60), fight_share(1000, 90, 60, 60));
}

#[test]
fn the_mounts_keep_the_equipped_one_by_owner_and_who_rides() {
    let mut all = Mounts::default();
    let mut a = Mount::new(all.next_id(), "Bow", 10, 0, false);
    a.equipped = true;
    all.insert(a);
    let b = Mount::new(all.next_id(), "Bow", 10, 0, false);
    all.insert(b);
    assert_eq!(all.next_id(), 3);
    assert_eq!(all.equipped_of("Bow").map(|m| m.id), Some(1));
    assert!(all.equipped_of("Ana").is_none());
    all.set_riding("Bow", true);
    assert!(all.is_riding("Bow"));
    all.set_riding("Bow", false);
    assert!(!all.is_riding("Bow"));
    let rows = all.rows();
    assert_eq!(Mounts::from_rows(&rows).rows(), rows);
}

#[test]
fn the_breeding_fields_are_kept_in_the_row() {
    let mut m = Mount::new(5, "Bow", 10, 1, false);
    m.stable = Some(7);
    m.raising = true;
    m.fecundated = Some(1_700_000_000_000);
    m.couple = Some(6);
    let row = m.to_row();
    assert_eq!((row.raising, row.fecundated, row.couple), (true, 1_700_000_000_000, 6));
    assert_eq!(Mount::from_row(&row), m);
    let plain = Mount::new(6, "Bow", 10, 0, false).to_row();
    assert_eq!((plain.raising, plain.fecundated, plain.couple), (false, -1, -1));
    assert_eq!((Mount::from_row(&plain).fecundated, Mount::from_row(&plain).couple), (None, None));
}

#[test]
fn the_stable_the_pen_and_the_certificate_are_three_different_places() {
    let mut all = Mounts::default();
    let mut stabled = Mount::new(1, "Bow", 10, 0, false);
    stabled.stable = Some(7);
    let mut penned = Mount::new(2, "Bow", 10, 0, false);
    penned.stable = Some(7);
    penned.raising = true;
    let certificate = Mount::new(3, "Bow", 10, 0, false);
    for m in [stabled, penned, certificate] {
        all.insert(m);
    }
    assert_eq!(all.stabled("Bow", 7).iter().map(|m| m.id).collect::<Vec<_>>(), vec![1]);
    assert_eq!(all.raised("Bow", 7).iter().map(|m| m.id).collect::<Vec<_>>(), vec![2]);
    assert_eq!((all.raising_ids(7), all.in_park(7), all.raising_maps()), (vec![2], 2, vec![7]));
    assert_eq!((all.in_certificate(1), all.in_certificate(2), all.in_certificate(3)), (false, false, true));
}

#[test]
fn a_guild_counts_the_paddocks_it_owns() {
    let mut all = Mounts::default();
    all.park_mut(7).guild = Some(2);
    all.park_mut(8).guild = Some(2);
    all.park_mut(9).guild = Some(3);
    assert_eq!((all.parks_of_guild(2), all.parks_of_guild(3), all.parks_of_guild(4)), (2, 1, 0));
}

#[test]
fn the_state_of_the_paddocks_goes_to_rows_and_comes_back() {
    use crate::breeding::ParkObject;
    let mut all = Mounts::default();
    all.park_mut(7).guild = Some(2);
    all.park_mut(7).owner = Some(CharacterId(4));
    all.park_mut(7).price = Some(900);
    all.park_mut(7).objects.insert(50, ParkObject { model: 7590, owner: CharacterId(4), durability: 3, max: 5 });
    all.park_mut(8);
    let rows = all.park_rows();
    assert_eq!(rows.len(), 1, "a paddock nobody changed has no row");
    let mut back = Mounts::default();
    back.restore_parks(&rows);
    assert_eq!(back.park(7), all.park(7));
    assert!(back.park(8).is_none());
}
