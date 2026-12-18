//! The client leftovers of the final recount: the tabs of the guild window, the exits of the main menu, the answers
//! to the secret question and the custom keys, what the client keeps between sessions, the cost of a characteristic
//! point and the menu of an object. Pure data: no window, no image.

use retro_game::boost_cost::BoostCosts;
use retro_game::character;
use retro_game::help_ui::{Prompt, Screen};
use retro_game::items_ui::SavedSet;
use retro_game::state::GameState;
use retro_game::ui::{Request, Ui};
use retro_game::windows::{Kind, Window};
use retro_protocol::ids::CharacterId;
use retro_protocol::{ClientMessage as C, ServerMessage as S};

fn feed(g: &mut GameState, raw: &str) {
    g.apply(&S::read(raw).unwrap());
}

fn sent(out: retro_game::windows::WindowOutput) -> Vec<C> {
    out.requests.into_iter().filter_map(|r| if let Request::Send(m) = r { Some(m) } else { None }).collect()
}

fn guild_game() -> GameState {
    let mut g = GameState::new(1);
    g.me = Some(7);
    g.apply(&S::GuildJoined { name: "Guilda".into(), rest: "1|0|1|16777215|1".into() });
    feed(&mut g, "gIB5|2|500|5|1000|100|50|5|12|1000");
    feed(&mut g, "gITM+9;1,2,Ana;3,4,5|10;1,2,Bia;6,7,-3");
    feed(&mut g, "gIE+7411;2;5|7412;0;3");
    feed(&mut g, "gIH+3;Ana;5,-2;0;24|4;Bia;;0;0");
    g
}

#[test]
fn a_tab_of_the_guild_asks_the_server_for_its_content() {
    assert_eq!(character::guild_tab_requests(0), vec![C::GuildInfo('M')]);
    assert_eq!(character::guild_tab_requests(1), vec![C::GuildInfo('B')]);
    assert_eq!(character::guild_tab_requests(2), vec![C::GuildInfo('T')]);
    assert_eq!(character::guild_tab_requests(3), vec![C::GuildInfo('E')]);
    assert_eq!(character::guild_tab_requests(4), vec![C::GuildInfo('H')]);
    assert!(character::guild_tab_requests(9).is_empty());
}

#[test]
fn the_paddocks_of_the_guild_are_kept_from_the_server() {
    let g = guild_game();
    let p = &g.guild_panels.paddocks;
    assert_eq!(p.len(), 2);
    assert_eq!((p[0].map, p[0].mounts, p[0].capacity), (7411, 2, 5));
    assert_eq!((p[1].map, p[1].mounts, p[1].capacity), (7412, 0, 3));
}

#[test]
fn the_boost_tab_spends_a_point_only_with_points_left() {
    let mut g = guild_game();
    let (mut w, _) = Window::open(Kind::Guild, &mut g);
    w.tab = 1;
    let rows = character::guild_tab_rows(1, None, &g);
    assert_eq!(rows.len(), 5);
    assert!(rows[0].name.contains("12"));
    // the first click only picks the row; the second, on its action, spends the point (collectors k, pods o...)
    assert!(sent(character::guild_tab_click(&mut w, &g, 2, false)).is_empty());
    assert_eq!(w.selected, Some(2));
    assert_eq!(sent(character::guild_tab_click(&mut w, &g, 2, true)), vec![C::GuildBoost('o')]);
    assert!(sent(character::guild_tab_click(&mut w, &g, 4, false)).is_empty());
    assert_eq!(sent(character::guild_tab_click(&mut w, &g, 4, true)), vec![C::GuildBoost('x')]);
    // the line of the points left has no action
    character::guild_tab_click(&mut w, &g, 0, false);
    assert!(sent(character::guild_tab_click(&mut w, &g, 0, true)).is_empty());
    // no points left: nothing is spent
    feed(&mut g, "gIB5|2|500|5|1000|100|50|5|0|1000");
    character::guild_tab_click(&mut w, &g, 3, false);
    assert!(sent(character::guild_tab_click(&mut w, &g, 3, true)).is_empty());
}

#[test]
fn the_collector_tab_takes_a_collector_off() {
    let g = guild_game();
    let (mut w, _) = Window::open(Kind::Guild, &mut guild_game());
    w.tab = 2;
    let rows = character::guild_tab_rows(2, Some(1), &g);
    assert_eq!(rows.len(), 2);
    assert!(rows[1].selected && !rows[1].right.is_empty() && rows[0].right.is_empty());
    character::guild_tab_click(&mut w, &g, 1, false);
    assert_eq!(sent(character::guild_tab_click(&mut w, &g, 1, true)), vec![C::GuildRemoveCollector(10)]);
}

#[test]
fn the_paddock_and_house_tabs_go_to_the_place() {
    let g = guild_game();
    let (mut w, _) = Window::open(Kind::Guild, &mut guild_game());
    w.tab = 3;
    character::guild_tab_click(&mut w, &g, 1, false);
    assert_eq!(sent(character::guild_tab_click(&mut w, &g, 1, true)), vec![C::GuildPaddockTeleport(7412)]);
    w.tab = 4;
    character::guild_tab_click(&mut w, &g, 0, false);
    assert_eq!(sent(character::guild_tab_click(&mut w, &g, 0, true)), vec![C::GuildHouseTeleport(3)]);
    // a click under the last row picks nothing
    assert!(sent(character::guild_tab_click(&mut w, &g, 8, true)).is_empty());
    assert_eq!(w.selected, None);
}

#[test]
fn an_empty_tab_says_so() {
    let mut g = GameState::new(1);
    g.apply(&S::GuildJoined { name: "Guilda".into(), rest: "1|0|1|16777215|1".into() });
    for tab in 1..=4 {
        let rows = character::guild_tab_rows(tab, None, &g);
        assert_eq!(rows.len(), 1, "tab {tab}");
        assert!(rows[0].right.is_empty());
    }
}

#[test]
fn what_the_client_keeps_follows_the_character() {
    let mut ui = Ui::new(None);
    let mut game = GameState::new(1);
    // without a character nothing is kept
    assert_eq!(ui.sync_store(&game), None);
    game.me = Some(7);
    // the first look at a character brings in what was kept for it
    assert_eq!(ui.sync_store(&game), None);
    ui.items.sets.places[0] = Some(SavedSet { name: "Luta".into(), icon: None, pieces: vec![(1, 10)] });
    ui.help.keys.insert("slot1".into(), "Q".into());
    let text = ui.sync_store(&game).expect("changed");
    assert_eq!(ui.sync_store(&game), None);
    // a new session reads it back for the same character only
    let mut again = Ui::new(None);
    again.load_store(&text);
    again.sync_store(&game);
    assert_eq!(again.items.sets.places[0].as_ref().map(|s| s.name.as_str()), Some("Luta"));
    assert_eq!(again.help.keys.get("slot1").map(String::as_str), Some("Q"));
    let mut other = GameState::new(1);
    other.me = Some(8);
    again.sync_store(&other);
    assert!(again.items.sets.places[0].is_none() && again.help.keys.is_empty());
}

#[test]
fn the_cost_of_a_point_comes_from_the_table_of_the_breed() {
    let mut g = GameState::new(1);
    g.breed = 1;
    g.boost_costs = BoostCosts::read("1:10:0,2,1;50,3,1\n1:11:0,1,1\n");
    let panel = character::inventory_panel(&g, None);
    // strength with base 0 costs 2; vitality 1; a stat without a line costs one
    assert_eq!(character::raise_cost(&g, &panel, 10), 2);
    assert_eq!(character::raise_cost(&g, &panel, 11), 1);
    assert_eq!(character::raise_cost(&g, &panel, 13), 1);
    // the click only goes when the capital pays: no stats, no capital
    assert!(sent(character::raise_click(&g, 10)).is_empty());
}

#[test]
fn the_prompts_of_the_account_carry_what_they_answer() {
    let p = Prompt::secret(42);
    assert_eq!(p.screen, Screen::AskSecret);
    assert_eq!(p.target, "42");
    let s = Prompt::shortcut("slot1", "Q");
    assert_eq!((s.screen, s.input.as_str(), s.target.as_str()), (Screen::AskShortcut, "Q", "slot1"));
    assert_eq!(CharacterId(42).0, 42);
}

use retro_data::map::Cell;
use retro_game::state::CurrentMap;
use retro_game::synthetic;
use retro_protocol::inventory::JobSkill;

/// A game on the synthetic map where the character stands on `from` and an object takes the cell `object`.
fn gathering_game(from: i32, object: i32, skills: &[u32]) -> GameState {
    let m = synthetic::maps().remove(1);
    let mut plain = m.plain;
    let mut f = plain.cells[object as usize].fields();
    f.object2 = 10;
    f.interactive = true;
    plain.cells[object as usize] = Cell::build(&f);
    let grid = retro_game::grid::Grid::from_cells(plain.width, plain.height, &plain.cells);
    let mut g = GameState::new(1);
    g.me = Some(5);
    g.map = Some(CurrentMap { id: plain.id, plain, grid });
    g.object_skills.insert(10, ("Objeto".into(), skills.to_vec()));
    g.jobs.insert(
        2,
        retro_game::dialog::Job {
            level: 3,
            experience: (0, 0, 10),
            skills: skills.iter().map(|s| JobSkill { skill: *s, params: [0; 4] }).collect(),
        },
    );
    feed(&mut g, &format!("GM|+{from};1;0;5;Nome;1;11^100;0;ff0000;2d0000;130000;0,0,0,0,0;0;0"));
    g
}

#[test]
fn an_object_with_two_skills_opens_its_menu_and_one_with_a_single_skill_does_not() {
    let m = synthetic::maps().remove(1);
    let walkable: Vec<i32> =
        (0..m.plain.cells.len() as i32).filter(|c| m.plain.cells[*c as usize].fields().movement != 0).collect();
    let (from, object) = (m.input, *walkable.iter().find(|c| **c != m.input).unwrap());
    let mut two = gathering_game(from, object, &[101, 102]);
    assert_eq!(two.usable_skills(object), vec![101, 102]);
    assert!(two.click_cell(object).is_empty());
    assert_eq!(two.gather_menu, Some((object, vec![101, 102])));
    let mut one = gathering_game(from, object, &[101]);
    one.click_cell(object);
    assert_eq!(one.gather_menu, None);
}
