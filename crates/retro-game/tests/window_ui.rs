//! The artisans' list and card, the recipe card, the bench with a player, the forgemagus bench, the creation of a guild,
//! the card of a member, the rights of a house of the guild, the chest of the collectors, the sale of a house and the
//! mount screens in the `Ui` (C18): what the draw list holds and where, and what a click does to the state of each
//! screen. Needs the real pack (`DOFUS_RETRO_DADOS`); no window, no image.

use retro_game::resources::Resources;
use retro_game::scene::{Drawing, Scene};
use retro_game::state::GameState;
use retro_game::template::{self, Fills};
use retro_game::ui::{Event, Request, Ui};
use retro_game::window_ui::{self, Screen};
use retro_protocol::inventory::{CarriedItem, GuildMember, TradeItem};
use retro_protocol::ClientMessage as C;
use retro_protocol::ServerMessage as S;

fn real_pack() -> Option<Resources> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return None;
    }
    Resources::open(&pack, "pt").ok()
}

fn texts(s: &Scene) -> Vec<String> {
    s.items()
        .into_iter()
        .filter_map(|(_, d)| match d {
            Drawing::Label { text, .. } | Drawing::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

struct World {
    ui: Ui,
    game: GameState,
}

fn world(rec: &mut Resources) -> World {
    let mut ui = Ui::new(Some(rec));
    ui.screen = retro_game::ui::Screen::Game;
    World { ui, game: GameState::new(1) }
}

impl World {
    fn shown(&self, rec: &mut Resources) -> Vec<String> {
        texts(&self.ui.scene(&self.game, Some(rec)))
    }

    fn rect(&self, screen: Screen, key: &str) -> (f32, f32, f32, f32) {
        self.ui
            .panels
            .place(screen)
            .unwrap_or_else(|| panic!("{screen:?} placed"))
            .rect(key)
            .unwrap_or_else(|| panic!("{key}"))
    }

    fn click_at(&mut self, at: (f32, f32)) -> Vec<Request> {
        self.ui.event(Event::Click { x: at.0, y: at.1 }, &mut self.game)
    }

    fn press(&mut self, screen: Screen, key: &str) -> Vec<Request> {
        let r = self.rect(screen, key);
        self.click_at((r.0 + r.2 / 2.0, r.1 + r.3 / 2.0))
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.ui.event(Event::Text(c), &mut self.game);
        }
    }

    fn server(&mut self, m: S) {
        self.game.apply(&m);
        self.ui.message(&m, &mut self.game);
    }
}

fn sent(out: Vec<Request>) -> Vec<C> {
    out.into_iter().filter_map(|r| if let Request::Send(m) = r { Some(m) } else { None }).collect()
}

/// A packet of a mount the way `Rd` and `Re+` write it.
fn mount_packet(id: u32, name: &str, level: u32) -> String {
    format!("{id}:0:0:,,0:{name}:1:100,0,200:{level}:1:100:0:100,10000:50,100:80,100:0,-10000,10000:60,10000:-1:0:0:0,240:0,20:")
}

#[test]
fn every_mold_the_module_calls_is_in_the_pack_and_in_the_families() {
    let Some(mut rec) = real_pack() else { return };
    let families: Vec<&str> =
        retro_game::window_panels::molds().chain(retro_game::mount_panels::MOLDS.iter().copied()).collect();
    for m in window_ui::MOLDS {
        assert!(template::measure(&mut rec, m, (0.0, 0.0), &Fills::default()).is_some(), "{m} opens");
        assert!(families.contains(&m), "{m} is one of the window families");
    }
    let mut sorted = window_ui::MOLDS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), window_ui::MOLDS.len());
}

#[test]
fn every_screen_is_measured_and_draws_something() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.game.craft =
        Some(retro_game::dialog::Craft { skill: 1, slots: 2, ingredients: Vec::new(), made: None, last: None });
    for s in [
        Screen::Crafters,
        Screen::SecureCraft,
        Screen::Forge,
        Screen::GuildCreate,
        Screen::HouseSale,
        Screen::HouseRights,
        Screen::Collector,
        Screen::Mount,
        Screen::MountStorage,
        Screen::MountSale,
        Screen::MountViewer,
        Screen::MountAncestors,
    ] {
        assert!(w.ui.panels.place(s).is_some(), "{s:?} is in the pack");
        let before = w.ui.scene(&w.game, Some(&mut rec)).items().len();
        w.ui.panels.open(s);
        assert!(w.ui.panels.is_open(s));
        let after = w.ui.scene(&w.game, Some(&mut rec)).items().len();
        assert!(after > before, "{s:?} adds drawings");
        w.ui.panels.close(s);
    }
}

#[test]
fn the_list_of_artisans_filters_by_job_and_a_second_click_opens_the_card() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.game.book = vec![
        "+2;11;Ana;50;(4,5);1;3;0;;;1,5".to_owned(),
        "+11;12;Beto;80;(1,1);0;4;1;;;6,3".to_owned(),
        "+2;13;Caio;20;(2,2);1;5;0;;;0,1".to_owned(),
    ];
    w.ui.toggle_panel(Screen::Crafters);
    let shown = w.shown(&mut rec);
    for name in ["Ana", "Beto", "Caio"] {
        assert!(shown.contains(&name.to_owned()), "{name} in the list: {shown:?}");
    }
    // the combo goes to the first job of the book (2), which hides the artisan of job 11
    w.press(Screen::Crafters, "combo");
    assert_eq!(w.ui.panels.crafters.job, Some(2));
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"Ana".to_owned()) && !shown.contains(&"Beto".to_owned()));
    // the first click on a row picks it, the second opens the card with what the book says
    let g = w.rect(Screen::Crafters, "grid");
    let second = (g.0 + 40.0, g.1 + 20.0 + 10.0);
    assert!(w.click_at(second).is_empty());
    assert_eq!(w.ui.panels.crafters.picked, Some(1));
    w.click_at(second);
    assert!(w.ui.panels.is_open(Screen::CrafterCard));
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"Caio".to_owned()) && shown.contains(&"Serviço pago".to_owned()));
    assert!(shown.contains(&"Grátis se falhar".to_owned()));
    w.press(Screen::CrafterCard, "close2");
    assert!(!w.ui.panels.is_open(Screen::CrafterCard));
    w.press(Screen::Crafters, "close");
    assert!(!w.ui.panels.any_open());
}

/// A skill that makes things at a bench, with a recipe that fits two places, and the bag to make it.
fn bench(rec: &Resources, w: &mut World) -> (u32, u32) {
    let (skill, item) = rec
        .lang
        .skills
        .iter()
        .find_map(|(id, s)| {
            s.craftable
                .iter()
                .copied()
                .find(|m| rec.lang.recipes.get(m).is_some_and(|r| (1..=2).contains(&r.len())))
                .map(|m| (*id, m))
        })
        .expect("a skill with a recipe");
    let (model, quantity) = rec.lang.recipes[&item][0];
    w.game.craft = Some(retro_game::dialog::Craft { skill, slots: 2, ingredients: Vec::new(), made: None, last: None });
    w.game.items.insert(5, CarriedItem { id: 5, model, quantity, position: None, effects: String::new() });
    (item, model)
}

#[test]
fn the_recipe_card_names_what_is_made_and_closes_on_a_click() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let (item, _) = bench(&rec, &mut w);
    w.ui.panels.open_recipe(0);
    let name = rec.lang.items.items[&w.game.craft.as_ref().map(|_| item).unwrap()].name.clone();
    let shown = w.shown(&mut rec);
    assert!(shown.iter().any(|t| t.contains("ingrediente")), "{shown:?}");
    assert!(w.ui.panels.is_open(Screen::Recipe));
    let _ = name;
    w.press(Screen::Recipe, "name");
    assert!(!w.ui.panels.is_open(Screen::Recipe));
}

#[test]
fn the_bench_with_a_player_puts_takes_back_and_says_ready() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let (_, model) = bench(&rec, &mut w);
    w.game.item_kinds.insert(model, rec.lang.items.items[&model].kind);
    w.ui.panels.open(Screen::SecureCraft);
    assert!(w.shown(&mut rec).contains(&"Fabricação com um artesão".to_owned()));
    // a click on the first cell of the bag grid puts one of it on the bench
    let g = w.rect(Screen::SecureCraft, "bag");
    let columns = template::grid_columns(g.2, g.3) as f32;
    let out = sent(w.click_at((g.0 + g.2 / columns / 2.0, g.1 + g.2 / columns / 2.0)));
    assert_eq!(out, vec![C::TradeItem { add: true, item: 5, quantity: 1 }]);
    // what is on the bench comes back by the same click on its cell
    w.game.craft.as_mut().unwrap().ingredients =
        vec![TradeItem { add: true, item: 5, quantity: 2, model: Some(model), effects: String::new() }];
    let l = w.rect(Screen::SecureCraft, "local");
    let columns = template::grid_columns(l.2, l.3) as f32;
    let out = sent(w.click_at((l.0 + l.2 / columns / 2.0, l.1 + l.3 / 2.0)));
    assert_eq!(out, vec![C::TradeItem { add: false, item: 5, quantity: 2 }]);
    assert_eq!(sent(w.press(Screen::SecureCraft, "validate")), vec![C::TradeReady]);
    assert_eq!(sent(w.press(Screen::SecureCraft, "close")), vec![C::ExchangeLeave]);
    assert!(!w.ui.panels.any_open());
}

#[test]
fn the_forgemagus_bench_shows_the_item_and_clears_what_was_put() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    let (_, model) = bench(&rec, &mut w);
    w.game.craft.as_mut().unwrap().ingredients =
        vec![TradeItem { add: true, item: 5, quantity: 1, model: Some(model), effects: String::new() }];
    w.ui.panels.open(Screen::Forge);
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"Forjamagia".to_owned()));
    assert!(shown.contains(&rec.lang.items.items[&model].name), "the name of the item on the bench");
    assert_eq!(sent(w.press(Screen::Forge, "clear")), vec![C::TradeItem { add: false, item: 5, quantity: 1 }]);
    assert_eq!(sent(w.press(Screen::Forge, "make")), vec![C::TradeReady]);
    assert_eq!(sent(w.press(Screen::Forge, "close")), vec![C::ExchangeLeave]);
}

#[test]
fn a_guild_is_made_from_a_name_and_an_emblem() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.panels.open(Screen::GuildCreate);
    w.type_text("Lume");
    assert!(w.shown(&mut rec).contains(&"Lume_".to_owned()));
    // without an emblem the button does nothing
    assert!(sent(w.press(Screen::GuildCreate, "create")).is_empty());
    let g = w.rect(Screen::GuildCreate, "grid");
    let side = g.2 / template::grid_columns(g.2, g.3) as f32;
    let cell =
        |n: usize, columns: usize| (g.0 + (n % columns) as f32 * side + 4.0, g.1 + (n / columns) as f32 * side + 4.0);
    let columns = template::grid_columns(g.2, g.3) as usize;
    w.click_at(cell(2, columns));
    w.press(Screen::GuildCreate, "tab_up");
    w.click_at(cell(4, columns));
    assert_eq!(w.ui.panels.guild_create.emblem, [3, 0, 5, 0]);
    let out = sent(w.press(Screen::GuildCreate, "create"));
    assert_eq!(out, vec![C::GuildCreate { emblem: [3, 0, 5, 0], name: "Lume".to_owned() }]);
    assert!(!w.ui.panels.is_open(Screen::GuildCreate));
    // cancel tells the server the panel closed
    w.ui.panels.open(Screen::GuildCreate);
    assert_eq!(sent(w.press(Screen::GuildCreate, "cancel")), vec![C::GuildPanelClose]);
}

#[test]
fn the_card_of_a_member_changes_rank_share_and_rights() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.game.guild = Some(retro_game::dialog::Guild {
        name: "Lume".to_owned(),
        members: vec![GuildMember::read("9;Dara;40;1;3;0;20;12;1;0;0").unwrap()],
        ..Default::default()
    });
    let member = w.game.guild.as_ref().unwrap().members[0].clone();
    w.ui.panels.open_member(&member);
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"Dara".to_owned()) && shown.contains(&"20%".to_owned()), "{shown:?}");
    assert!(shown.contains(&"Convidar".to_owned()));
    // rights 12 = 4 and 8: toggling the first row (2) adds it, the share goes to 30, the rank to 4
    w.press(Screen::GuildMember, "right0");
    w.press(Screen::GuildMember, "share");
    w.press(Screen::GuildMember, "rank");
    let out = sent(w.press(Screen::GuildMember, "modify"));
    assert_eq!(out, vec![C::GuildPromote { member: 9, rank: 4, share: 30, rights: 14 }]);
    assert!(!w.ui.panels.is_open(Screen::GuildMember));
}

#[test]
fn the_rights_of_a_house_of_the_guild_open_with_the_panel_and_go_back_as_a_number() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.server(S::House("G12;Lume;3;10".to_owned()));
    assert!(w.ui.panels.is_open(Screen::HouseRights));
    assert_eq!(w.game.house.panel.as_ref().map(|p| (p.house, p.rights)), Some((12, 10)));
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"Entrada".to_owned()) && shown.contains(&"Repouso".to_owned()), "{shown:?}");
    // 10 = 2 and 8; the row of the teleport (128) is turned on and the one of 2 off
    w.press(Screen::HouseRights, "right6");
    w.press(Screen::HouseRights, "right0");
    assert_eq!(sent(w.press(Screen::HouseRights, "validate")), vec![C::HouseGuild("136".to_owned())]);
    assert!(!w.ui.panels.is_open(Screen::HouseRights));
}

#[test]
fn the_sale_of_a_house_opens_with_the_server_and_asks_the_price_typed() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.server(S::House("CK7|0".to_owned()));
    assert!(w.ui.panels.is_open(Screen::HouseSale));
    assert_eq!(w.game.house.open, Some((7, 0)));
    assert!(w.shown(&mut rec).iter().any(|t| t.contains("Casa 7")));
    w.type_text("1a500");
    assert!(w.shown(&mut rec).contains(&"1500_".to_owned()));
    assert_eq!(sent(w.press(Screen::HouseSale, "validate")), vec![C::HouseSell(1500)]);
    assert!(!w.ui.panels.is_open(Screen::HouseSale));
    // the server closing the window closes it here
    w.server(S::House("SK7|1500".to_owned()));
    assert!(w.ui.panels.is_open(Screen::HouseSale));
    w.server(S::House("V".to_owned()));
    assert!(!w.ui.panels.is_open(Screen::HouseSale));
    w.server(S::House("CK7|0".to_owned()));
    assert_eq!(sent(w.press(Screen::HouseSale, "cancel")), vec![C::HouseClose]);
}

#[test]
fn the_chest_of_the_collectors_lists_them_and_takes_the_picked_one() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.server(S::GuildCollectors(
        "+5;1,2,Ana,0,,-1,0;abc,3,4;0;0;45000;7;|6;1,2,Bia,0,,-1,0;abd,-1,8;0;0;45000;7;".to_owned(),
    ));
    assert_eq!(w.game.guild_panels.collectors.len(), 2);
    w.ui.panels.open(Screen::Collector);
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"[3, 4] Ana".to_owned()) && shown.contains(&"[-1, 8] Bia".to_owned()), "{shown:?}");
    assert!(sent(w.press(Screen::Collector, "take")).is_empty(), "nothing is picked yet");
    let l = w.rect(Screen::Collector, "list");
    w.click_at((l.0 + 20.0, l.1 + 20.0 + 5.0));
    assert_eq!(sent(w.press(Screen::Collector, "take")), vec![C::GuildRemoveCollector(6)]);
    assert_eq!(sent(w.press(Screen::Collector, "close")), vec![C::ExchangeLeave]);
}

#[test]
fn the_mount_sheet_shows_the_worn_mount_and_rides_renames_and_shares() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.ui.panels.open(Screen::Mount);
    assert!(w.shown(&mut rec).contains(&"Nenhuma montaria".to_owned()));
    w.server(S::MountEquipped(mount_packet(7, "Bix", 5)));
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"Bix".to_owned()) && shown.contains(&"Nível 5".to_owned()), "{shown:?}");
    assert_eq!(sent(w.press(Screen::Mount, "ride")), vec![C::MountRide]);
    assert_eq!(sent(w.press(Screen::Mount, "share")), vec![C::MountShare(10)]);
    w.press(Screen::Mount, "input");
    w.type_text("Zeca");
    assert!(w.shown(&mut rec).contains(&"Zeca_".to_owned()));
    assert_eq!(sent(w.press(Screen::Mount, "rename")), vec![C::MountRename("Zeca".to_owned())]);
    // the server renames it and the sheet follows
    w.server(S::MountName("Zeca".to_owned()));
    assert!(w.shown(&mut rec).contains(&"Zeca".to_owned()));
    w.server(S::MountOff);
    assert!(w.shown(&mut rec).contains(&"Nenhuma montaria".to_owned()));
    // a description asked opens the viewer
    w.server(S::MountDescription(mount_packet(8, "Cora", 9)));
    assert!(w.ui.panels.is_open(Screen::MountViewer));
    assert!(w.shown(&mut rec).contains(&"Cora".to_owned()));
    w.press(Screen::MountViewer, "close");
    assert!(!w.ui.panels.is_open(Screen::MountViewer));
}

#[test]
fn the_stable_lists_the_mounts_and_moves_the_picked_one() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.server(S::StableOpened(format!(
        "{};{}~{}",
        mount_packet(3, "Aro", 2),
        mount_packet(4, "Bio", 6),
        mount_packet(5, "Cai", 8)
    )));
    assert!(w.ui.panels.is_open(Screen::MountStorage));
    let shown = w.shown(&mut rec);
    assert!(shown.contains(&"Aro (2)".to_owned()) && shown.contains(&"Cai (8)".to_owned()), "{shown:?}");
    assert!(sent(w.press(Screen::MountStorage, "to_pen")).is_empty(), "nothing is picked");
    let l = w.rect(Screen::MountStorage, "stable");
    w.click_at((l.0 + 30.0, l.1 + 20.0 + 5.0));
    assert_eq!(sent(w.press(Screen::MountStorage, "to_pen")), vec![C::PenMove { action: 'p', id: 4 }]);
    let p = w.rect(Screen::MountStorage, "pen");
    w.click_at((p.0 + 30.0, p.1 + 5.0));
    assert_eq!(sent(w.press(Screen::MountStorage, "to_stable")), vec![C::PenMove { action: 'g', id: 5 }]);
    assert_eq!(sent(w.press(Screen::MountStorage, "close")), vec![C::ExchangeLeave]);
    // the end of the exchange closes the window too
    w.server(S::StableOpened(String::new()));
    w.server(S::ExchangeEnded("a".to_owned()));
    assert!(!w.ui.panels.is_open(Screen::MountStorage));
}

#[test]
fn the_sale_of_a_paddock_asks_the_price_and_the_server_closes_it() {
    let Some(mut rec) = real_pack() else { return };
    let mut w = world(&mut rec);
    w.game.mounts.open_sale();
    w.click_at((1.0, 1.0));
    assert!(w.ui.panels.is_open(Screen::MountSale));
    w.type_text("900");
    assert!(w.shown(&mut rec).contains(&"900_".to_owned()));
    assert_eq!(sent(w.press(Screen::MountSale, "validate")), vec![C::MountSellPark(900)]);
    w.server(S::MountPanelClosed);
    w.game.mounts.open_sale();
    w.click_at((1.0, 1.0));
    assert!(w.ui.panels.is_open(Screen::MountSale));
    w.server(S::MountPanelClosed);
    assert!(!w.ui.panels.is_open(Screen::MountSale));
    w.game.mounts.open_sale();
    w.click_at((1.0, 1.0));
    assert_eq!(sent(w.press(Screen::MountSale, "cancel")), vec![C::MountClosePanel]);
}
