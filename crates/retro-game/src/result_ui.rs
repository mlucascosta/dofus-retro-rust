//! The end of fight screens, the options bar of a fight, the list of the fights of the map and the conquest window in
//! the [`crate::ui::Ui`] (C18, spec 16 §14): each one is drawn by [`template::draw`] from its mold (and the part molds
//! of it: the row of a player, the stars, the option buttons, the rows of the fights), its text comes from the state the
//! client keeps (the end of the fight the server sent, the challenges, the options and the list of the fights, the
//! alignment and the conquest) and a click goes back to the model of the screen ([`crate::fight_options`],
//! [`crate::conquest`]) and turns into a request. Pure data and draw list: no pixel logic, no window.
//!
//! Which control is which was read from the names in the pack and is **to be confirmed** by the author; so are the
//! columns of the result (name, level, experience, guild, mount, kamas, items), read from the order of the labels.

use crate::conquest::{self, Click, ConquestWindow};
use crate::fight_options::{self, Option4};
use crate::items_ui::{part, Place, Spec};
use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Scene};
use crate::state::GameState;
use crate::template::{self, Fill, Fills};
use crate::texts;
use retro_protocol::fight::FightEndEntry;
use retro_protocol::ClientMessage as C;

/// Depth of the screens of this module (above the questions of [`crate::help_ui`]).
const DEPTH: i64 = 300;

/// Depth of the bar of options (it sits under the windows).
const BAR_DEPTH: i64 = 2;

/// Height of a row of the result tables, and of a row of the list of fights.
const RESULT_ROW: f32 = 20.0;
const FIGHT_ROW: f32 = 25.0;
const PLAYER_ROW: f32 = 20.0;

/// Where the first team table hangs in the window of the result, and how far under its header its rows start.
const TEAM_AT: (f32, f32) = (21.0, 134.0);
const TEAM_ROWS_AT: f32 = 50.0;

/// How many stars the display holds.
const STARS: usize = 5;

/// Every template this module calls by name (the screens, their windows and their part molds), checked against the
/// pack by `tests/result_ui.rs`.
pub const MOLDS: [&str; 40] = [
    // the end of the fight
    "UI_GameOver",
    "UI_GameResult",
    "UI_GameResultLight",
    "UI_GameResultPlayer",
    "UI_GameResultPlayerLight",
    "UI_GameResultPlayerLightPVP",
    "UI_GameResultPlayerPVP",
    "UI_GameResultSeparator",
    "UI_GameResultTeam",
    "UI_GameResultTeamLight",
    "UI_GameResultTeamLightPVP",
    "UI_GameResultTeamPVP",
    "StarsDisplayer",
    "StarBorder",
    "StarSymbol",
    "UI_QuestXP",
    "UI_QuestKamaSymbol",
    // the options of a fight and the fights of the map
    "UI_FightOptionBlockJoinerUp",
    "UI_FightOptionBlockJoinerDown",
    "UI_FightOptionBlockJoinerExceptPartyMemberUp",
    "UI_FightOptionBlockJoinerExceptPartyMemberDown",
    "UI_FightOptionBlockSpectatorUp",
    "UI_FightOptionBlockSpectatorDown",
    "UI_FightOptionNeedHelpUp",
    "UI_FightOptionNeedHelpUp_TripleFramerate",
    "UI_FightOptionNeedHelpDown",
    "UI_FightOptionNeedHelpDown_TripleFramerate",
    "UI_FightOptionTacticModeUp",
    "UI_FightOptionTacticModeDown",
    "UI_FightOptionToggleSpritesUp",
    "UI_FightOptionToggleSpritesDown",
    "UI_FightOptionButtons",
    "UI_FightOptionButtonCell",
    "UI_FightsInfos",
    "UI_FightsInfosFightItem",
    "UI_FightsInfosPlayerItem",
    // the conquest
    "UI_Conquest",
    "RankViewerPvpActive",
    "RankViewerPvpInactive",
    "pic_IN_MULTI",
];

/// The screens of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The end of the fight, whole.
    Result,
    /// The end of the fight, in the small strip.
    ResultLight,
    /// The screen of the defeat.
    GameOver,
    /// The bar of the options of a fight (it shows by itself in a fight).
    Options,
    /// The list of the fights of the map.
    Fights,
    /// The alignment window.
    Conquest,
}

fn specs() -> Vec<Spec<Screen>> {
    let star = |n: usize| part(&format!("star{n}"), &format!("@3/_mcStar{n}"));
    let mut result = vec![
        part("close", "_btnClose"),
        part("cross", "_btnCross"),
        part("minimize", "_btnMinimize"),
        part("title", "@26"),
        part("duration", "@27"),
        part("challenges", "@28"),
        part("window", "_winBackground"),
    ];
    result.extend((0..STARS).map(star));
    let mut light = vec![
        part("cross", "_btnCross"),
        part("maximize", "_btnMaximize"),
        part("chest", "_ldrChest"),
        part("collector", "_ldrCollector"),
        part("window", "_winBackground"),
    ];
    light.extend((0..STARS).map(star));
    vec![
        Spec { screen: Screen::Result, template: "UI_GameResult", parts: result, hidden: vec![] },
        Spec { screen: Screen::ResultLight, template: "UI_GameResultLight", parts: light, hidden: vec![] },
        Spec {
            screen: Screen::GameOver,
            template: "UI_GameOver",
            parts: vec![part("label", "@43"), part("shape", "@11")],
            hidden: vec![],
        },
        Spec {
            screen: Screen::Options,
            template: "UI_FightOptionButtons",
            parts: vec![
                part("joiners", "@1"),
                part("party", "@2"),
                part("help", "_btnHelp"),
                part("spectators", "@4"),
                part("tactic", "@5"),
                part("sprites_alone", "@6"),
                part("tactic_alone", "@7"),
            ],
            hidden: vec![],
        },
        Spec {
            screen: Screen::Fights,
            template: fight_options::FIGHTS_MOLD,
            parts: vec![
                part("window", "@1"),
                part("close", "_btnClose"),
                part("close2", "_btnClose2"),
                part("join", "_btnJoin"),
                part("status", "@9"),
                part("first_list", "@10"),
                part("second_list", "@11"),
                part("second_label", "@12"),
                part("fights", "_dgFights"),
                part("first_label", "@14"),
                part("note", "@19"),
            ],
            hidden: vec![],
        },
        Spec {
            screen: Screen::Conquest,
            template: conquest::MOLD,
            parts: vec![
                part("window", "@2"),
                part("close", conquest::CLOSE),
                part("title", conquest::TITLE),
                part("alignment", conquest::ALIGNMENT_ICON),
                part("side_label", "@8"),
                part("grade_label", "@9"),
                part("side", "@10"),
                part("grade", "@11"),
                part("stats", conquest::TAB_STATS),
                part("zones", conquest::TAB_ZONES),
                part("join", conquest::TAB_JOIN),
                part("lines", "@15"),
                part("wings_on", "@16"),
                part("wings_off", "@21"),
            ],
            // the placer of the tab contents (an untinted rectangle the reference keeps out of sight)
            hidden: vec!["@28".to_owned()],
        },
    ]
}

/// What a screen of this module answers to a click.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Hit {
    Part(Screen, String),
    Inside(Screen),
}

/// The screens of this module, measured, with their state.
#[derive(Debug, Clone, Default)]
pub struct ResultUi {
    open: Vec<Screen>,
    places: Vec<Place<Screen>>,
    /// The result of the fight on screen was closed by the player (it comes back with the next fight).
    dismissed: bool,
    /// The fight the result was last opened for (the end text it showed).
    seen_end: bool,
    /// The tab of the conquest window and the fight picked on the list.
    pub tab: conquest::Tab,
    pub picked: Option<usize>,
    /// The two toggles that live in the client only.
    pub tactic_mode: bool,
    pub hide_sprites: bool,
    /// Draw the buttons of the pack made for the triple framerate where it has them.
    pub triple: bool,
}

/// Where a team table of the result hangs, below the one before it.
fn team_origin(rows_before: Option<usize>) -> (f32, f32) {
    match rows_before {
        None => TEAM_AT,
        Some(n) => (TEAM_AT.0, TEAM_AT.1 + TEAM_ROWS_AT + RESULT_ROW * n.max(1) as f32 + 8.0),
    }
}

/// The experience bar of an entry, from 0 to 1.
fn bar_of(e: &FightEndEntry) -> f32 {
    let span = (e.xp_max - e.xp_min).max(1) as f32;
    ((e.xp - e.xp_min) as f32 / span).clamp(0.0, 1.0)
}

/// How many challenges the fight met, and how many it set.
pub fn challenge_count(game: &GameState) -> (usize, usize) {
    game.fight
        .as_ref()
        .map_or((0, 0), |f| (f.challenges.iter().filter(|(_, met)| *met == Some(true)).count(), f.challenges.len()))
}

/// The row of an entry in the table of the result: fills by the paths of the row mold.
fn full_row(e: &FightEndEntry) -> Fills {
    let mut r = Fills::default();
    match &e.pvp {
        None => {
            r.set("@1", Fill::Text(e.name.clone()));
            r.set("@16", Fill::Text(e.level.to_string()));
            r.set("_pbXP", Fill::Gauge(bar_of(e)));
            r.set("@3", Fill::Text(texts::result_gain(e.xp_won)));
            r.set("@21", Fill::Text(texts::result_gain(e.kamas_won)));
            r.set("@24", Fill::Text(String::new()));
            r.set("@27", Fill::Text(String::new()));
        }
        Some(p) => {
            r.set("@1", Fill::Text(e.name.clone()));
            r.set("@14", Fill::Text(e.level.to_string()));
            r.set("@2", Fill::Gauge(bar_of(e)));
            r.set("@3", Fill::Text(texts::result_gain(e.xp_won)));
            r.set("@22", Fill::Text(p.grade.to_string()));
            r.set("@23", Fill::Gauge(0.0));
            r.set("@24", Fill::Text(texts::result_gain(p.dishonor_won)));
            r.set("@19", Fill::Text(texts::result_gain(e.kamas_won)));
        }
    }
    r
}

/// The row of the small strip: what I won.
fn light_row(e: &FightEndEntry) -> Fills {
    let mut r = Fills::default();
    match &e.pvp {
        None => {
            r.set("@2", Fill::Text(texts::result_gain(e.xp_won)));
            r.set("@8", Fill::Text(texts::result_gain(e.kamas_won)));
        }
        Some(p) => {
            r.set("_lblCurrentHonour", Fill::Text(e.xp.to_string()));
            r.set("@16", Fill::Text(texts::result_gain(e.xp_won)));
            r.set("@5", Fill::Text(texts::result_gain(e.kamas_won)));
            r.set("@12", Fill::Text(p.grade.to_string()));
        }
    }
    r
}

impl ResultUi {
    /// Measures the screens in the pack. A screen the pack lacks is just not drawn.
    pub fn from_pack(rec: &mut Resources) -> Self {
        let mut me = ResultUi::default();
        for spec in specs() {
            if let Some(p) = Place::measure(rec, &spec, (0.0, 0.0)) {
                me.places.push(p);
            }
        }
        me
    }

    pub fn place(&self, screen: Screen) -> Option<&Place<Screen>> {
        self.places.iter().find(|p| p.screen == screen)
    }

    pub fn is_open(&self, screen: Screen) -> bool {
        self.open.contains(&screen)
    }

    pub fn any_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// The screens open, the bottom one first.
    pub fn screens(&self) -> &[Screen] {
        &self.open
    }

    /// Opens a screen on top (a screen the pack has no mold for does not open). The windows that ask the server
    /// something (the fights, the conquest) come back with the requests of their first tab.
    pub fn open(&mut self, screen: Screen) -> Vec<C> {
        if screen == Screen::Options || self.place(screen).is_none() {
            return Vec::new();
        }
        self.open.retain(|s| *s != screen);
        self.open.push(screen);
        match screen {
            Screen::Fights => {
                self.picked = None;
                fight_options::questions()
            }
            Screen::Conquest => {
                self.tab = conquest::Tab::Stats;
                ConquestWindow::questions(self.tab)
            }
            _ => Vec::new(),
        }
    }

    pub fn close(&mut self, screen: Screen) {
        self.open.retain(|s| *s != screen);
    }

    /// Opens a screen, or closes it when it is open.
    pub fn toggle(&mut self, screen: Screen) -> Vec<C> {
        if self.is_open(screen) {
            self.close(screen);
            Vec::new()
        } else {
            self.open(screen)
        }
    }

    /// Follows the state of the game: the end of a fight opens its result (and the screen of the defeat when I lost),
    /// the next fight clears what the player closed.
    pub fn sync(&mut self, game: &GameState) {
        let ended = game.fight.as_ref().is_some_and(|f| f.end.is_some());
        if ended && !self.seen_end {
            self.seen_end = true;
            self.dismissed = false;
            let lost = game
                .fight
                .as_ref()
                .and_then(|f| f.end.as_ref()?.entries.iter().find(|e| e.id == f.me))
                .is_some_and(|e| e.dead);
            self.open(Screen::Result);
            if lost {
                self.open(Screen::GameOver);
            }
        }
        if !ended {
            self.seen_end = false;
            if game.fight.is_none() {
                for s in [Screen::Result, Screen::ResultLight, Screen::GameOver] {
                    self.close(s);
                }
            }
        }
        if game.fight.is_none() {
            self.dismissed = false;
        }
    }

    /// The server messages that change a screen of this module (the list of the fights arrives by itself).
    pub fn message(&mut self, _m: &retro_protocol::ServerMessage, game: &GameState) {
        self.sync(game);
    }

    // ------------------------------------------------------------ drawing

    fn star_symbols(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, met: usize, depth: i64) {
        for n in 0..met.min(STARS) {
            if let Some((x, y, _, _)) = place.rect(&format!("star{n}")) {
                template::draw(c, rec, "StarSymbol", (x, y), &Fills::default(), depth + 3);
            }
        }
    }

    fn header(rec: &mut Resources, pvp: bool, title: &str) -> Fills {
        let _ = rec;
        let mut f = Fills::default();
        f.set("@3", Fill::Text(title.to_owned()));
        f.set("@4", Fill::Text(texts::RESULT_NAME.to_owned()));
        f.set("@5", Fill::Text(texts::RESULT_LEVEL.to_owned()));
        f.set("@6", Fill::Text(if pvp { texts::RESULT_HONOR } else { texts::RESULT_XP }.to_owned()));
        f.set("_lblItems", Fill::Text(texts::RESULT_ITEMS.to_owned()));
        f.set("@8", Fill::Text(texts::RESULT_KAMAS.to_owned()));
        if pvp {
            f.set("@10", Fill::Text(texts::RESULT_GRADE.to_owned()));
            f.set("@11", Fill::Text(texts::RESULT_DISHONOR.to_owned()));
        } else {
            f.set("@10", Fill::Text(texts::RESULT_GUILD_XP.to_owned()));
            f.set("@11", Fill::Text(texts::RESULT_MOUNT_XP.to_owned()));
        }
        f
    }

    /// One table of the result: the header, the rows, the loot written over each row.
    fn draw_team(
        &self,
        c: &mut Scene,
        rec: &mut Resources,
        entries: &[&FightEndEntry],
        title: &str,
        origin: (f32, f32),
        depth: i64,
    ) {
        let pvp = entries.iter().any(|e| e.pvp.is_some());
        let mold = if pvp { "UI_GameResultTeamPVP" } else { "UI_GameResultTeam" };
        let mut f = Self::header(rec, pvp, title);
        f.set("@9", Fill::Rows(entries.iter().map(|e| full_row(e)).collect()));
        template::draw(c, rec, mold, origin, &f, depth);
        // the symbols of the experience and of the kamas at the end of their headers
        template::draw(c, rec, "UI_QuestXP", (origin.0 + 120.0, origin.1 + 32.0), &Fills::default(), depth + 1);
        template::draw(c, rec, "UI_QuestKamaSymbol", (origin.0 + 366.0, origin.1 + 29.0), &Fills::default(), depth + 1);
        // the loot of each row, in the box the mold keeps for it
        let order = DrawOrder { layer: layer::UI, depth: depth + 2 };
        for (i, e) in entries.iter().enumerate() {
            let items = retro_protocol::fight::read_items(&e.items);
            if items.is_empty() {
                continue;
            }
            let names: Vec<String> = items
                .iter()
                .map(|(m, q)| {
                    let name = rec.lang.items.items.get(m).map_or_else(|| texts::item_model(*m), |x| x.name.clone());
                    format!("{name} x{q}")
                })
                .collect();
            let (x, w) = if pvp { (558.0, 140.0) } else { (432.0, 235.0) };
            let rect = (origin.0 + x, origin.1 + TEAM_ROWS_AT + i as f32 * RESULT_ROW + 2.0, w, 16.0);
            c.push(
                order,
                Drawing::Label {
                    rect,
                    text: names.join(", "),
                    color: [60, 40, 20, 255],
                    align: 0,
                    face: String::new(),
                    size: 10,
                },
            );
        }
    }

    fn draw_result(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let Some(f) = game.fight.as_ref() else { return };
        let Some(end) = f.end.as_ref() else { return };
        let (met, total) = challenge_count(game);
        let won = end.entries.iter().any(|e| e.id == f.me && !e.dead);
        let mut fills = place.base_fills();
        place.set(&mut fills, "title", Fill::Text(texts::fight_end_title(won).to_owned()));
        place.set(&mut fills, "duration", Fill::Text(texts::result_duration(end.duration_ms)));
        let summary = if total == 0 { String::new() } else { texts::result_challenges(met, total) };
        place.set(&mut fills, "challenges", Fill::Text(summary));
        place.set(&mut fills, "close", Fill::Text(texts::RESULT_CLOSE.to_owned()));
        template::draw(c, rec, place.template, place.origin, &fills, depth);
        self.star_symbols(c, rec, place, met, depth);
        let winners: Vec<&FightEndEntry> = end.entries.iter().filter(|e| !e.dead).collect();
        let losers: Vec<&FightEndEntry> = end.entries.iter().filter(|e| e.dead).collect();
        self.draw_team(c, rec, &winners, texts::FIGHT_END_WINNERS, team_origin(None), depth + 1);
        if !losers.is_empty() {
            self.draw_team(c, rec, &losers, texts::FIGHT_END_LOSERS, team_origin(Some(winners.len())), depth + 1);
        }
    }

    fn draw_light(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let Some(f) = game.fight.as_ref() else { return };
        let Some(end) = f.end.as_ref() else { return };
        let (met, total) = challenge_count(game);
        let mut fills = place.base_fills();
        if total == 0 {
            place.set(&mut fills, "chest", Fill::Hidden);
        }
        place.set(&mut fills, "collector", Fill::Hidden);
        template::draw(c, rec, place.template, place.origin, &fills, depth);
        self.star_symbols(c, rec, place, met, depth);
        let mine: Vec<&FightEndEntry> = end.entries.iter().filter(|e| e.id == f.me).collect();
        let pvp = mine.iter().any(|e| e.pvp.is_some());
        let mold = if pvp { "UI_GameResultTeamLightPVP" } else { "UI_GameResultTeamLight" };
        let mut rows = Fills::default();
        rows.set("@1", Fill::Rows(mine.iter().map(|e| light_row(e)).collect()));
        template::draw(c, rec, mold, (0.0, 0.0), &rows, depth + 1);
    }

    fn draw_game_over(&self, c: &mut Scene, rec: &mut Resources, place: &Place<Screen>, depth: i64) {
        let mut f = place.base_fills();
        place.set(&mut f, "label", Fill::Text(texts::GAME_OVER_CONTINUE.to_owned()));
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    /// The bar of the options: the five buttons of the chief during the placement, the two of the client the rest of
    /// the fight. The face of each is the "up" or "down" mold of its state.
    fn draw_options(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>) {
        let Some(fight) = game.fight.as_ref() else { return };
        let placement = fight.phase == crate::fight::FightPhase::Placement;
        let mut f = place.base_fills();
        let keys: [&str; 7] = ["joiners", "party", "help", "spectators", "tactic", "sprites_alone", "tactic_alone"];
        let shown: &[&str] = if placement { &keys[..5] } else { &["sprites_alone", "tactic_alone"] };
        for key in keys {
            if !shown.contains(&key) {
                place.set(&mut f, key, Fill::Hidden);
            }
        }
        template::draw(c, rec, place.template, place.origin, &f, BAR_DEPTH);
        let owner = fight.me;
        let faces = fight_options::buttons(&game.fights, owner);
        let mut cells: Vec<(&str, &str)> = Vec::new();
        if placement {
            for (option, mold) in &faces {
                let key = match option {
                    Option4::BlockJoiners => "joiners",
                    Option4::PartyOnly => "party",
                    Option4::AskHelp => "help",
                    Option4::BlockSpectators => "spectators",
                };
                cells.push((key, mold));
            }
            cells.push(("tactic", self.tactic_mold()));
        } else {
            cells.push(("sprites_alone", self.sprites_mold()));
            cells.push(("tactic_alone", self.tactic_mold()));
        }
        for (key, mold) in cells {
            let mold = match (self.triple, mold) {
                (true, "UI_FightOptionNeedHelpUp") => "UI_FightOptionNeedHelpUp_TripleFramerate",
                (true, "UI_FightOptionNeedHelpDown") => "UI_FightOptionNeedHelpDown_TripleFramerate",
                _ => mold,
            };
            if let Some((x, y, _, _)) = place.rect(key) {
                template::draw(c, rec, "UI_FightOptionButtonCell", (x, y), &Fills::default(), BAR_DEPTH + 1);
                template::draw(c, rec, mold, (x, y), &Fills::default(), BAR_DEPTH + 2);
            }
        }
    }

    fn tactic_mold(&self) -> &'static str {
        if self.tactic_mode {
            "UI_FightOptionTacticModeDown"
        } else {
            "UI_FightOptionTacticModeUp"
        }
    }

    fn sprites_mold(&self) -> &'static str {
        if self.hide_sprites {
            "UI_FightOptionToggleSpritesDown"
        } else {
            "UI_FightOptionToggleSpritesUp"
        }
    }

    fn draw_fights(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let list = &game.fights.list;
        let mut f = place.base_fills();
        place.set(&mut f, "close2", Fill::Text(texts::CLOSE_BUTTON.to_owned()));
        place.set(&mut f, "join", Fill::Text(texts::FIGHTS_JOIN.to_owned()));
        place.set(&mut f, "first_label", Fill::Text(texts::FIGHTS_FIRST_TEAM.to_owned()));
        place.set(&mut f, "second_label", Fill::Text(texts::FIGHTS_SECOND_TEAM.to_owned()));
        let rows: Vec<Fills> = list
            .iter()
            .map(|l| {
                let mut r = Fills::default();
                r.set("@8", Fill::Text(l.teams[0].size.to_string()));
                r.set("@10", Fill::Text(l.teams[1].size.to_string()));
                let state = if l.started.is_some() { texts::FIGHTS_BEGAN } else { texts::FIGHTS_PREPARING };
                r.set("@11", Fill::Text(state.to_owned()));
                r
            })
            .collect();
        place.set(&mut f, "fights", Fill::Rows(rows));
        let picked = self.picked.and_then(|i| list.get(i));
        let status = match picked {
            Some(l) => texts::fight_listing(l.id, l.started.is_some(), l.teams[0].size, l.teams[1].size),
            None if list.is_empty() => texts::FIGHTS_EMPTY.to_owned(),
            None => texts::FIGHTS_PICK.to_owned(),
        };
        place.set(&mut f, "status", Fill::Text(status));
        let details = game.fights.details.as_ref().filter(|d| picked.is_some_and(|l| l.id == d.id));
        for (n, key) in ["first_list", "second_list"].into_iter().enumerate() {
            let rows: Vec<Fills> = details
                .map(|d| {
                    d.teams[n]
                        .iter()
                        .map(|(name, level)| {
                            let mut r = Fills::default();
                            r.set("@1", Fill::Text(texts::fight_player(name)));
                            r.set("@2", Fill::Text(level.to_string()));
                            r
                        })
                        .collect()
                })
                .unwrap_or_default();
            place.set(&mut f, key, Fill::Rows(rows));
        }
        // the join button works for a fight still in placement
        let can_join = picked.is_some_and(|l| l.started.is_none());
        if can_join {
            place.set(&mut f, "join", Fill::Released);
        } else {
            place.set(&mut f, "join", Fill::Hidden);
        }
        template::draw(c, rec, place.template, place.origin, &f, depth);
    }

    fn draw_conquest(&self, c: &mut Scene, rec: &mut Resources, game: &GameState, place: &Place<Screen>, depth: i64) {
        let w = ConquestWindow::from_state(game, self.tab);
        let a = &w.alignment;
        let mut f = place.base_fills();
        place.set(&mut f, "title", Fill::Text(texts::CONQUEST_TITLE.to_owned()));
        place.set(&mut f, "side_label", Fill::Text(texts::CONQUEST_SIDE_LABEL.to_owned()));
        place.set(&mut f, "grade_label", Fill::Text(texts::CONQUEST_GRADE_LABEL.to_owned()));
        place.set(&mut f, "side", Fill::Text(a.side.to_string()));
        place.set(&mut f, "grade", Fill::Text(a.grade.to_string()));
        for (key, label, tab) in [
            ("stats", texts::CONQUEST_TAB_STATS, conquest::Tab::Stats),
            ("zones", texts::CONQUEST_TAB_ZONES, conquest::Tab::Zones),
            ("join", texts::CONQUEST_TAB_JOIN, conquest::Tab::Join),
        ] {
            place.set(&mut f, key, Fill::Text(label.to_owned()));
            place.set(&mut f, key, if tab == self.tab { Fill::Pressed } else { Fill::Released });
        }
        let lines = w.lines();
        let skip = usize::from(self.tab == conquest::Tab::Stats && w.is_aligned()) * 2;
        let shown: Vec<&String> = lines.iter().skip(skip).collect();
        place.set(&mut f, "lines", Fill::Text(shown.first().map(|s| (*s).clone()).unwrap_or_default()));
        place.set(&mut f, if a.wings { "wings_off" } else { "wings_on" }, Fill::Hidden);
        template::draw(c, rec, place.template, place.origin, &f, depth);
        // the rank of the alignment (lit when the character is aligned) and the picture of the group fights
        let rank = if w.is_aligned() { "RankViewerPvpActive" } else { "RankViewerPvpInactive" };
        template::draw(c, rec, rank, (place.origin.0 + 20.0, place.origin.1 + 60.0), &Fills::default(), depth + 1);
        template::draw(
            c,
            rec,
            "pic_IN_MULTI",
            (place.origin.0 + 20.0, place.origin.1 + 30.0),
            &Fills::default(),
            depth + 1,
        );
        // the mold keeps one line under the tabs: the others are written under it
        if let Some((x, y, width, _)) = place.rect("lines") {
            let order = DrawOrder { layer: layer::UI, depth: depth + 1 };
            for (i, line) in shown.iter().enumerate().skip(1) {
                c.push(
                    order,
                    Drawing::Label {
                        rect: (x, y + i as f32 * 16.0, width, 16.0),
                        text: (*line).clone(),
                        color: [255, 255, 255, 255],
                        align: 0,
                        face: String::new(),
                        size: 11,
                    },
                );
            }
        }
    }

    /// Draws the open screens, each over the one opened before, and the bar of the options in a fight.
    pub fn draw(&self, c: &mut Scene, rec: &mut Resources, game: &GameState) {
        if let Some(place) = self.place(Screen::Options) {
            self.draw_options(c, rec, game, place);
        }
        for (i, screen) in self.open.iter().enumerate() {
            let Some(place) = self.place(*screen) else { continue };
            let depth = DEPTH + i as i64 * 8;
            match screen {
                Screen::Result => self.draw_result(c, rec, game, place, depth),
                Screen::ResultLight => self.draw_light(c, rec, game, place, depth),
                Screen::GameOver => self.draw_game_over(c, rec, place, depth),
                Screen::Fights => self.draw_fights(c, rec, game, place, depth),
                Screen::Conquest => self.draw_conquest(c, rec, game, place, depth),
                Screen::Options => {}
            }
        }
    }

    // ------------------------------------------------------------ clicks

    fn hit_at(&self, game: &GameState, x: f32, y: f32) -> Option<Hit> {
        for screen in self.open.iter().rev() {
            let Some(place) = self.place(*screen) else { continue };
            if let Some(key) = place.part_at(x, y) {
                return Some(Hit::Part(*screen, key.to_owned()));
            }
            // the screen of the defeat takes every click until it is answered
            if *screen == Screen::GameOver || place.contains(x, y) {
                return Some(Hit::Inside(*screen));
            }
        }
        // the bar of the options, in a fight
        let place = self.place(Screen::Options)?;
        game.fight.as_ref()?;
        place.part_at(x, y).map(|k| Hit::Part(Screen::Options, k.to_owned()))
    }

    /// Whether a click at the point lands on one of the screens.
    pub fn takes_click(&self, game: &GameState, x: f32, y: f32) -> bool {
        self.hit_at(game, x, y).is_some()
    }

    /// A click: the part under it answers; the requests it makes for the server come back.
    pub fn click(&mut self, x: f32, y: f32, game: &GameState) -> Vec<C> {
        let Some(hit) = self.hit_at(game, x, y) else { return Vec::new() };
        let Hit::Part(screen, key) = hit else {
            // a click inside the screen of the defeat only closes it
            if let Hit::Inside(Screen::GameOver) = hit {
                self.close(Screen::GameOver);
            }
            return Vec::new();
        };
        // the two bars share their places: in the placement the first reading of a place is the one of the chief
        let placement = game.fight.as_ref().is_some_and(|f| f.phase == crate::fight::FightPhase::Placement);
        let key = match (screen, key.as_str(), placement) {
            (Screen::Options, "sprites_alone", true) => "help".to_owned(),
            (Screen::Options, "tactic_alone", true) => "spectators".to_owned(),
            (Screen::Options, "help", false) => "sprites_alone".to_owned(),
            (Screen::Options, "spectators", false) => "tactic_alone".to_owned(),
            _ => key,
        };
        match (screen, key.as_str()) {
            (Screen::GameOver, _) => self.close(Screen::GameOver),
            (Screen::Result, "close" | "cross") => {
                self.dismissed = true;
                self.close(Screen::Result);
            }
            (Screen::Result, "minimize") => {
                self.close(Screen::Result);
                self.open(Screen::ResultLight);
            }
            (Screen::ResultLight, "cross") => {
                self.dismissed = true;
                self.close(Screen::ResultLight);
            }
            (Screen::ResultLight, "maximize") => {
                self.close(Screen::ResultLight);
                self.open(Screen::Result);
            }
            (Screen::Options, "tactic" | "tactic_alone") => self.tactic_mode = !self.tactic_mode,
            (Screen::Options, "sprites_alone") => self.hide_sprites = !self.hide_sprites,
            (Screen::Options, k) => {
                let option = match k {
                    "joiners" => Option4::BlockJoiners,
                    "party" => Option4::PartyOnly,
                    "help" => Option4::AskHelp,
                    "spectators" => Option4::BlockSpectators,
                    _ => return Vec::new(),
                };
                return vec![option.click()];
            }
            (Screen::Fights, "close" | "close2") => self.close(Screen::Fights),
            (Screen::Fights, "fights") => {
                let Some((_, ry, _, _)) = self.place(Screen::Fights).and_then(|p| p.rect("fights")) else {
                    return Vec::new();
                };
                let row = ((y - ry) / FIGHT_ROW) as usize;
                if let Some(l) = game.fights.list.get(row) {
                    self.picked = Some(row);
                    return vec![fight_options::details_of(l.id)];
                }
            }
            (Screen::Fights, "join") => {
                if let Some(l) = self.picked.and_then(|i| game.fights.list.get(i)).filter(|l| l.started.is_none()) {
                    return vec![C::JoinFight(l.id)];
                }
            }
            (Screen::Conquest, k) => {
                let control = match k {
                    "stats" => conquest::TAB_STATS,
                    "zones" => conquest::TAB_ZONES,
                    "join" => conquest::TAB_JOIN,
                    "close" => conquest::CLOSE,
                    _ => return Vec::new(),
                };
                match ConquestWindow::from_state(game, self.tab).on_control(control) {
                    Some(Click::Tab(tab)) => {
                        self.tab = tab;
                        return ConquestWindow::questions(tab);
                    }
                    Some(Click::Close) => self.close(Screen::Conquest),
                    Some(Click::Ask(v)) => return v,
                    None => {}
                }
            }
            _ => {}
        }
        Vec::new()
    }

    /// Row height of the list of the players of a team (for the tests that place a click).
    pub const fn player_row() -> f32 {
        PLAYER_ROW
    }

    /// Row height of the list of the fights.
    pub const fn fight_row() -> f32 {
        FIGHT_ROW
    }
}
