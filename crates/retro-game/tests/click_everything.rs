//! Every bound control of the game screen, drawn from the real pack, gets a click: the bar's buttons, the tabs and the
//! cells of the shortcut bar, each window with its close button, tabs, rows, worn slots and bag cells, and the main
//! menu, options and shortcuts screens. Each click is recorded with what it changed and what it sent. A control that
//! should act and changes nothing and sends nothing is listed as a defect. Panics are caught and counted. Needs the
//! real pack (`DOFUS_RETRO_DADOS`); skips without it.

use retro_game::inventory_panel::bag_order;
use retro_game::menus::{Control, Kind as MenuKind};
use retro_game::resources::Resources;
use retro_game::scene::Drawing;
use retro_game::shortcut_keys::Target;
use retro_game::state::{GameState, ShortcutTab};
use retro_game::template::GRID_COLUMNS;
use retro_game::ui::{Event, Role, Screen, ScreenLayout, Ui};
use retro_game::windows::{Kind, Window};
use retro_protocol::inventory::{slot, CarriedItem};
use retro_protocol::map::{LearnedSpell, Stats};
use retro_protocol::ServerMessage as S;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Item models of the real pack (see `inventory_window.rs`): a ring and a potion in the bag, a hat worn.
const RING: u32 = 100;
const POTION: u32 = 282;
const HAT: u32 = 629;

/// Menus the click test opens and clicks.
const MENU_KINDS: [MenuKind; 7] = [
    MenuKind::Chat,
    MenuKind::Smileys,
    MenuKind::Options,
    MenuKind::MainMenu,
    MenuKind::Shortcuts,
    MenuKind::KeyCode,
    MenuKind::SlotBar,
];

fn real_pack() -> Option<Resources> {
    let pack = std::path::PathBuf::from(std::env::var_os("DOFUS_RETRO_DADOS")?);
    if !pack.join(retro_game::resources::PROGRAM_FOLDER).join("moldes").exists() {
        return None;
    }
    Resources::open(&pack, "pt").ok()
}

/// A character on the game screen: stats, two spells on the bar, a ring and a potion in the bag, a hat worn.
fn fresh(rec: &mut Resources) -> (Ui, GameState) {
    let mut game = GameState::new(1);
    let mut ui = Ui::new(Some(&mut *rec));
    ui.screen = Screen::Game;
    let mut stats = Stats::minimal((55, 55), 6, 3, 100);
    stats.groups[2] = "10".into();
    stats.groups[3] = "1".into();
    ui.message(&S::Stats(stats), &mut game);
    let spells = vec![
        LearnedSpell { id: 1, level: 1, position: "1".into() },
        LearnedSpell { id: 2, level: 2, position: "2".into() },
    ];
    ui.message(&S::Spells(spells), &mut game);
    let item = |id: u32, model: u32, position: Option<u8>| CarriedItem {
        id,
        model,
        quantity: 1,
        position,
        effects: String::new(),
    };
    let items = vec![item(1, RING, None), item(2, POTION, None), item(3, HAT, Some(slot::HAT))];
    for i in &items {
        if let Some(model) = rec.lang.items.items.get(&i.model) {
            game.item_kinds.insert(i.model, model.kind);
        }
    }
    ui.message(&S::ItemsAdded(items), &mut game);
    ui.message(&S::GuildJoined { name: "Guilda".into(), rest: String::new() }, &mut game);
    ui.message(&S::ExchangeStarted { kind: retro_protocol::inventory::EXCHANGE_PLAYER, target: Some(2) }, &mut game);
    (ui, game)
}

/// What the player sees and holds that a click can change: the window, the menus, the bar page, the chat focus and
/// the texts drawn.
#[derive(Clone)]
struct Snap {
    window: Option<Kind>,
    window_state: Option<String>,
    menus: Vec<MenuKind>,
    /// The state of the menus (options, shortcuts, tabs): their boxes are pictures, so a change does not show as text.
    menu_state: String,
    shortcut: ShortcutTab,
    chat: bool,
    texts: Vec<String>,
}

fn texts_of(ui: &Ui, game: &GameState, rec: &mut Resources) -> Vec<String> {
    ui.scene(game, Some(&mut *rec))
        .items()
        .into_iter()
        .filter_map(|(_, d)| match d {
            Drawing::Label { text, .. } | Drawing::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn snap(ui: &Ui, game: &GameState, rec: &mut Resources) -> Snap {
    Snap {
        window: ui.window.as_ref().map(|w: &Window| w.kind),
        window_state: ui.window.as_ref().map(|w| format!("{w:?}")),
        menus: MENU_KINDS.iter().copied().filter(|k| ui.menus.is_open(*k)).collect(),
        menu_state: format!("{:?}", ui.menus),
        shortcut: game.shortcut_tab,
        chat: ui.chat_focused,
        texts: texts_of(ui, game, rec),
    }
}

/// The effects of a click, in words (empty when it changed nothing).
fn diff(before: &Snap, after: &Snap) -> Vec<String> {
    let mut out = Vec::new();
    let name = |k: Option<Kind>| k.map_or("closed".to_owned(), |k| format!("{k:?}"));
    if before.window != after.window {
        out.push(format!("window {} -> {}", name(before.window), name(after.window)));
    } else if before.window_state != after.window_state {
        out.push("window state".into());
    }
    if before.menus != after.menus {
        out.push(format!("menus {:?} -> {:?}", before.menus, after.menus));
    }
    if before.menu_state != after.menu_state {
        out.push("menu state".into());
    }
    if before.shortcut != after.shortcut {
        out.push(format!("bar page {:?} -> {:?}", before.shortcut, after.shortcut));
    }
    if before.chat != after.chat {
        out.push("chat focus".into());
    }
    let added: Vec<&String> = after.texts.iter().filter(|t| !before.texts.contains(t)).collect();
    let removed = before.texts.iter().filter(|t| !after.texts.contains(t)).count();
    if !added.is_empty() || removed > 0 {
        let sample = added.first().map_or(String::new(), |t| format!(" e.g. {t:?}"));
        out.push(format!("texts +{} -{}{sample}", added.len(), removed));
    }
    out
}

/// One click of the run.
struct Row {
    place: String,
    control: String,
    effect: String,
    requests: Vec<String>,
    panicked: bool,
    /// The control should act and did nothing.
    defect: bool,
}

#[derive(Default)]
struct Log {
    rows: Vec<Row>,
    panics: usize,
    /// Holds that must hold (asserted at the end).
    failures: Vec<String>,
    /// Banner buttons that a window covers: reported, not asserted (the window's place is the pack's).
    blocked: Vec<String>,
}

struct Outcome {
    changed: bool,
}

/// Clicks at a point and records what changed and what was sent. `should_act` marks controls that must do something.
#[allow(clippy::too_many_arguments)]
fn act(
    log: &mut Log,
    place: &str,
    control: &str,
    should_act: bool,
    ui: &mut Ui,
    game: &mut GameState,
    rec: &mut Resources,
    at: (f32, f32),
) -> Outcome {
    let before = snap(ui, game, rec);
    let result = catch_unwind(AssertUnwindSafe(|| ui.event(Event::Click { x: at.0, y: at.1 }, game)));
    let panicked = result.is_err();
    let requests = result.unwrap_or_default();
    let after = snap(ui, game, rec);
    let effects = diff(&before, &after);
    let changed = !effects.is_empty();
    if panicked {
        log.panics += 1;
    }
    let acted = changed || !requests.is_empty();
    log.rows.push(Row {
        place: place.into(),
        control: control.into(),
        effect: if effects.is_empty() { "nothing".into() } else { effects.join("; ") },
        requests: requests.iter().map(|r| format!("{r:?}")).collect(),
        panicked,
        defect: should_act && !acted && !panicked,
    });
    Outcome { changed }
}

fn centre(w: retro_game::ui::Widget) -> (f32, f32) {
    (w.x + w.w / 2.0, w.y + w.h / 2.0)
}

/// Roles that only show something: a click on them is not expected to act.
fn is_display(role: Role) -> bool {
    matches!(
        role,
        Role::Life
            | Role::Ap
            | Role::Mp
            | Role::Chrono
            | Role::Value(_)
            | Role::Gauge(_)
            | Role::KamasOf(_)
            | Role::Details
            | Role::Viewer
            | Role::Picture
            | Role::SlotPicture(_)
            | Role::Info
            | Role::EmptyMark
            | Role::RowMark(_)
            | Role::RowPicture
            | Role::Rows
            | Role::Bag
            | Role::EndTurn
            | Role::GiveUp
    )
}

/// The screen a banner button opens.
fn banner_target(role: Role) -> Option<Target> {
    Some(match role {
        Role::OpenStats => Target::Window(Kind::Stats),
        Role::OpenSpells => Target::Window(Kind::Spells),
        Role::OpenInventory => Target::Window(Kind::Inventory),
        Role::OpenQuests => Target::Window(Kind::Quests),
        Role::OpenMap => Target::Window(Kind::WorldMap),
        Role::OpenFriends => Target::Window(Kind::Friends),
        Role::OpenGuild => Target::Window(Kind::Guild),
        Role::OpenPvp => Target::Results(retro_game::result_ui::Screen::Conquest),
        Role::OpenMount => Target::Panel(retro_game::window_ui::Screen::Mount),
        _ => return None,
    })
}

/// The bag cell of the item with this id (the grid of the inventory window).
fn bag_cell(layout: &ScreenLayout, game: &GameState, id: u32) -> Option<(f32, f32)> {
    let grid = layout.widget(Role::Bag)?;
    let index = bag_order(game).iter().position(|i| i.id == id)?;
    let side = grid.w / GRID_COLUMNS as f32;
    let (column, row) = (index as u32 % GRID_COLUMNS, index as u32 / GRID_COLUMNS);
    Some((grid.x + (column as f32 + 0.5) * side, grid.y + (row as f32 + 0.5) * side))
}

/// Roles whose click is not expected to act: the panel of a window (a click on it stays in the window), the chat
/// text, and the weapon place of the bar (it strikes in a fight).
fn acts(role: Role) -> bool {
    !matches!(role, Role::WindowPanel | Role::ChatLog | Role::Weapon)
}

/// The first tab of the layout that is not `n`: a click on it first, so that a click on `n` is a switch.
fn other_tab(layout: &ScreenLayout, n: u8) -> Option<Role> {
    layout.widgets.iter().map(|(r, _)| *r).find(|r| matches!(r, Role::Tab(t) if *t != n))
}

/// The window layouts the pack gives the game (drawn from their templates).
fn ui_windows(ui: &mut Ui) -> Vec<(Kind, ScreenLayout)> {
    ui.window_layouts.clone()
}

#[test]
fn every_control_of_the_game_screen_answers_a_click() {
    let Some(mut rec) = real_pack() else { return };
    let mut log = Log::default();

    // 1. the bar: every button on a fresh screen, the banner ones must open their screen
    let bar = fresh(&mut rec).0.layout(Screen::Game).clone();
    for (role, w) in bar.widgets.iter().copied() {
        if is_display(role) {
            continue;
        }
        let (mut ui, mut game) = fresh(&mut rec);
        // out of a fight a spell of the bar is not cast: a click on it changes nothing
        let should_act = acts(role) && !matches!(role, Role::Shortcut(_));
        act(&mut log, "bar", &format!("{role:?}"), should_act, &mut ui, &mut game, &mut rec, centre(w));
        if let Some(target) = banner_target(role) {
            if !ui.is_target_open(target) {
                log.failures.push(format!("banner {role:?} does not open its screen"));
            }
        }
    }

    // 2. the banner with a window already open (each window the pack draws, and an item picked in the bag): the other
    // buttons of the bar must still open their screens; the button of the open window closes it
    let window_kinds: Vec<Kind> = ui_windows(&mut fresh(&mut rec).0).into_iter().map(|(k, _)| k).collect();
    let mut scenes: Vec<(String, Kind, bool)> =
        window_kinds.iter().map(|k| (format!("{k:?} open"), *k, false)).collect();
    scenes.push(("Inventory with an item picked".into(), Kind::Inventory, true));
    for (name, kind, picked) in scenes {
        for (role, w) in bar.widgets.iter().copied() {
            let Some(target) = banner_target(role) else { continue };
            if target == Target::Window(kind) {
                continue;
            }
            let (mut ui, mut game) = fresh(&mut rec);
            ui.toggle(kind, &mut game);
            if picked {
                let layout = ui.window_layouts.iter().find(|(k, _)| *k == kind).map(|(_, l)| l.clone());
                if let Some(at) = layout.as_ref().and_then(|l| bag_cell(l, &game, 1)) {
                    act(&mut log, &name, "bag cell item 1 (pick)", false, &mut ui, &mut game, &mut rec, at);
                }
            }
            act(&mut log, &name, &format!("{role:?}"), true, &mut ui, &mut game, &mut rec, centre(w));
            if !ui.is_target_open(target) {
                log.blocked.push(format!("with {name}, {role:?} does not open its screen"));
            }
        }
    }

    // 3. the tabs and the pages of the bar: each tab switches the page, and the cells of each page are clicked on it
    let (mut ui, mut game) = fresh(&mut rec);
    if let Some(w) = bar.widget(Role::TabItems) {
        act(&mut log, "bar tab", "TabItems", true, &mut ui, &mut game, &mut rec, centre(w));
        if game.shortcut_tab != ShortcutTab::Items {
            log.failures.push("the items tab does not switch the bar page".into());
        }
    }
    for (role, w) in bar.widgets.iter().copied() {
        if let Role::Shortcut(n) = role {
            // an empty place of the bar has no item to use
            act(&mut log, "bar page items", &format!("Shortcut({n})"), false, &mut ui, &mut game, &mut rec, centre(w));
        }
    }
    if let Some(w) = bar.widget(Role::TabSpells) {
        act(&mut log, "bar tab", "TabSpells", true, &mut ui, &mut game, &mut rec, centre(w));
        if game.shortcut_tab != ShortcutTab::Spells {
            log.failures.push("the spells tab does not switch the bar page".into());
        }
    }
    for (role, w) in bar.widgets.iter().copied() {
        if let Role::Shortcut(n) = role {
            // out of a fight a spell of the bar is not cast: a click on it changes nothing
            act(&mut log, "bar page spells", &format!("Shortcut({n})"), false, &mut ui, &mut game, &mut rec, centre(w));
        }
    }

    // 4. each window the pack has a layout for: opened as its button opens it, then every control of its layout
    let windows: Vec<(Kind, ScreenLayout)> = ui_windows(&mut fresh(&mut rec).0);
    for (kind, layout) in &windows {
        let place = format!("{kind:?}");
        let mut tabs = 0;
        let mut tab_switched = false;
        for (role, w) in layout.widgets.iter().copied() {
            if is_display(role) {
                continue;
            }
            let (mut ui, mut game) = fresh(&mut rec);
            ui.toggle(*kind, &mut game);
            if let Role::Tab(n) = role {
                // the tab shown at first is not a switch: click another tab, then this one
                if let Some(other) = other_tab(layout, n) {
                    let at = centre(layout.widget(other).expect("the other tab"));
                    act(&mut log, &place, &format!("{other:?} (away first)"), false, &mut ui, &mut game, &mut rec, at);
                }
            }
            // a worn place with nothing in it has nothing to take off
            let worn_empty = matches!(role, Role::Worn(p) if p != slot::HAT);
            let out = act(
                &mut log,
                &place,
                &format!("{role:?}"),
                acts(role) && !worn_empty,
                &mut ui,
                &mut game,
                &mut rec,
                centre(w),
            );
            match role {
                Role::CloseWindow if ui.window.is_some() => {
                    log.failures.push(format!("the close button of {kind:?} does not close it"));
                }
                Role::Tab(_) => {
                    tabs += 1;
                    tab_switched |= out.changed;
                }
                _ => {}
            }
        }
        if tabs > 0 && !tab_switched {
            log.failures.push(format!("no tab of {kind:?} switches"));
        }
        // the rows of the list: the first two rows, each control of a row
        if let (Some(list), Some(row)) = (layout.widget(Role::Rows), layout.row.clone()) {
            for i in 0..2 {
                for (role, rw) in row.widgets.iter().copied() {
                    if is_display(role) {
                        continue;
                    }
                    let (mut ui, mut game) = fresh(&mut rec);
                    ui.toggle(*kind, &mut game);
                    let at = (list.x + rw.x + rw.w / 2.0, list.y + i as f32 * row.height + rw.y + rw.h / 2.0);
                    act(&mut log, &place, &format!("row {i} {role:?}"), true, &mut ui, &mut game, &mut rec, at);
                }
            }
        }
        // the bag: a first click picks an item, a second one uses or wears it
        if *kind == Kind::Inventory {
            let ids: Vec<u32> = fresh(&mut rec).1.items.keys().copied().collect();
            for id in ids {
                let (mut ui, mut game) = fresh(&mut rec);
                ui.toggle(*kind, &mut game);
                let Some(at) = bag_cell(layout, &game, id) else { continue };
                act(&mut log, &place, &format!("bag cell item {id} (pick)"), true, &mut ui, &mut game, &mut rec, at);
                act(&mut log, &place, &format!("bag cell item {id} (act)"), true, &mut ui, &mut game, &mut rec, at);
            }
        }
    }

    // 5. the friends window: a name typed in its field and the add button send the request
    let (mut ui, mut game) = fresh(&mut rec);
    ui.toggle(Kind::Friends, &mut game);
    let friends = ui.window_layouts.iter().find(|(k, _)| *k == Kind::Friends).map(|(_, l)| l.clone());
    if let Some(l) = friends {
        if let Some(field) = l.widget(Role::NameInput) {
            act(&mut log, "Friends", "NameInput", true, &mut ui, &mut game, &mut rec, centre(field));
            for c in "Ana".chars() {
                ui.event(Event::Text(c), &mut game);
            }
            if let Some(add) = l.widget(Role::Add) {
                act(&mut log, "Friends", "Add (name typed)", true, &mut ui, &mut game, &mut rec, centre(add));
            }
        }
    }

    // 6. the main menu, the options and the shortcuts screens: each control of them
    let controls = [
        Control::Tab(0),
        Control::Tab(1),
        Control::Tab(2),
        Control::Close,
        Control::Confirm,
        Control::Default,
        Control::List,
        Control::Scroll,
        Control::Keyboards,
        Control::MenuOptions,
        Control::MenuQuit,
        Control::MenuHelp,
        Control::MenuBugs,
        Control::MenuSubscribe,
    ];
    for kind in [MenuKind::Options, MenuKind::MainMenu, MenuKind::Shortcuts] {
        let mut tab_switched = false;
        let mut tabs = 0;
        for control in controls {
            let (mut ui, mut game) = fresh(&mut rec);
            ui.toggle_target(Target::Menu(kind), &mut game);
            let Some(r) = ui.menus.layout(kind).and_then(|l| l.rect(control)) else { continue };
            if let Control::Tab(n) = control {
                let other = if n == 0 { Control::Tab(1) } else { Control::Tab(0) };
                if let Some(o) = ui.menus.layout(kind).and_then(|l| l.rect(other)) {
                    act(
                        &mut log,
                        &format!("{kind:?}"),
                        &format!("{other:?} (away first)"),
                        false,
                        &mut ui,
                        &mut game,
                        &mut rec,
                        (o.0 + o.2 / 2.0, o.1 + o.3 / 2.0),
                    );
                }
            }
            let at = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
            let out =
                act(&mut log, &format!("{kind:?}"), &format!("{control:?}"), true, &mut ui, &mut game, &mut rec, at);
            match control {
                Control::Close if ui.menus.is_open(kind) => {
                    log.failures.push(format!("the close button of {kind:?} does not close it"));
                }
                Control::Tab(_) => {
                    tabs += 1;
                    tab_switched |= out.changed;
                }
                _ => {}
            }
        }
        if tabs > 0 && !tab_switched {
            log.failures.push(format!("no tab of {kind:?} switches"));
        }
    }

    // 7. the buttons of the bar and of each window template that no role binds: they cannot be clicked in the game
    let mut unbound = Vec::new();
    let mut probe = fresh(&mut rec).0;
    // a path is bound when a role uses it, or when the layout hides it on purpose
    let bound = |l: &ScreenLayout| -> Vec<String> {
        l.paths.iter().map(|(_, p)| p.clone()).chain(l.hidden.iter().cloned()).collect()
    };
    let mut templates: Vec<(String, Vec<String>)> = vec![("UI_Banner".into(), bound(&bar))];
    for (kind, layout) in ui_windows(&mut probe) {
        templates.push((kind.template().into(), bound(&layout)));
    }
    for (name, paths) in templates {
        let Some(t) = rec.template(&name) else { continue };
        for c in t.components.iter().filter(|c| c.kind == "Button") {
            let Some(button) = c.name.clone().filter(|b| !b.trim().is_empty()) else { continue };
            if !paths.iter().any(|p| p.rsplit('/').next() == Some(button.as_str())) {
                unbound.push(format!("{name} / {button}"));
            }
        }
    }
    unbound.sort();
    unbound.dedup();

    // report
    eprintln!("{:<26} | {:<26} | {:<72} | requests", "place", "control", "effect");
    for r in &log.rows {
        let flag = if r.panicked {
            " PANIC"
        } else if r.defect {
            " NO EFFECT"
        } else {
            ""
        };
        eprintln!("{:<26} | {:<26} | {:<72} | {}{flag}", r.place, r.control, r.effect, r.requests.join(", "));
    }
    let defects: Vec<&Row> = log.rows.iter().filter(|r| r.defect).collect();
    eprintln!("controls clicked: {}; panics: {}; no effect: {}", log.rows.len(), log.panics, defects.len());
    for d in &defects {
        eprintln!("  defect: {} / {}", d.place, d.control);
    }
    for f in &log.failures {
        eprintln!("  failure: {f}");
    }
    for b in &log.blocked {
        eprintln!("  blocked (not asserted): {b}");
    }
    for b in &unbound {
        eprintln!("  unbound button: {b}");
    }

    assert_eq!(log.panics, 0, "no click panics");
    assert!(log.failures.is_empty(), "the holds of the click test: {:#?}", log.failures);
}
