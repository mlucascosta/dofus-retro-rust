//! A script played through the application as a player would (`31-tutorial.md`): clicks on cells, on NPCs and on
//! dialog answers, waiting for the server between steps. It never sends messages by itself; everything goes through
//! the same events a window would send.

use crate::app::App;
use retro_game::ui::Event;
use retro_protocol::map::ActorKind;

/// One goal of the script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goal {
    /// Walks to an exit cell of the map; done when the server moves the character to `to`.
    Exit { map: u32, cell: i32, to: u32 },
    /// Walks to a cell of the map; done when the character stands on it.
    Walk { map: u32, cell: i32 },
    /// Clicks the NPC of this model; done when its first question arrives.
    Talk { npc: u32 },
    /// Waits for the question and clicks the answer; done when the question changes or the dialog closes.
    Answer { question: u32, answer: u32 },
    /// Done when no dialog is open.
    DialogClosed,
    /// Clicks a monster group with this monster model, plays the fight (ready, cast at the nearest enemy, walk
    /// toward it, pass) and is done when the fight is over; the log says whether it was won.
    Fight { monster: u32 },
    /// Clicks the close mark of the dialog bubble; done when no dialog is open.
    Leave,
    /// Fights groups with this monster, one fight after the other, until the bag holds `count` of the item model.
    /// With no group of the monster on the map, the character walks the `roam` exits (map, exit cell, map it leads
    /// to), round and round, looking for one; without `roam`, it fights the smallest group of another kind.
    Collect { monster: u32, item: u32, count: u32, roam: Vec<(u32, i32, u32)> },
    /// Fights only groups with this monster, walking the `roam` exits when there is none here; done once such a
    /// fight is won (a quest that asks to beat the monster).
    Hunt { monster: u32, roam: Vec<(u32, i32, u32)> },
    /// Sends a line to the administrator console once (on the test server only: a character with the rights).
    Console(String),
}

impl Goal {
    /// The monster the goal fights, if it fights.
    fn monster(&self) -> Option<u32> {
        match self {
            Goal::Fight { monster } | Goal::Collect { monster, .. } | Goal::Hunt { monster, .. } => Some(*monster),
            _ => None,
        }
    }
}

/// How many of an item model the bag holds.
pub fn carried(app: &App, model: u32) -> u32 {
    app.game.items.values().filter(|i| i.model == model).map(|i| i.quantity).sum()
}

/// How a step ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Running,
    Finished,
    Failed(String),
}

pub struct Script {
    goals: Vec<Goal>,
    at: usize,
    started_ms: Option<u64>,
    last_try_ms: Option<u64>,
    /// How many lines of the application traffic are already in the log.
    traffic_seen: usize,
    /// Where the roam of a [`Goal::Collect`] goes on from.
    roam_next: usize,
    /// Roam moves made since the last fight was started.
    roam_misses: usize,
    /// The fight of a [`Goal::Fight`]: seen started, and its result once known (true = won).
    fight_seen: bool,
    fight_won: Option<bool>,
    /// My turn being played (its number in the fight) and the spells tried in it.
    turn_seen: u32,
    turn_tries: std::collections::BTreeMap<u32, u32>,
    /// The fight going on was started on a group with the hunted monster.
    on_target: bool,
    /// Longest a step may take.
    pub step_limit_ms: u64,
    /// What happened, one line per event, in Portuguese for the report.
    pub log: Vec<String>,
}

/// The start of the tutorial for a character of breed 8 born on its statue map (`31-tutorial.md` §2 and §3): the
/// exits up to the map of the first quest giver, the talk and the answers that accept the first quest.
pub fn tutorial_start() -> Vec<Goal> {
    vec![
        Goal::Exit { map: 10294, cell: 405, to: 10327 },
        Goal::Exit { map: 10327, cell: 434, to: 10273 },
        Goal::Exit { map: 10273, cell: 459, to: 10337 },
        Goal::Exit { map: 10337, cell: 447, to: 10258 },
        Goal::Exit { map: 10258, cell: 463, to: 10295 },
        Goal::Talk { npc: 843 },
        Goal::Answer { question: 3540, answer: 3135 },
        Goal::Answer { question: 3557, answer: 3120 },
        Goal::DialogClosed,
        // the first quest of breed 8: beat one monster 973 alone, then tell the quest giver
        Goal::Fight { monster: 973 },
        Goal::Talk { npc: 843 },
        Goal::Leave,
        // second quest (173): to its giver, accept, gather three wool from the small sheep of the next map, bring
        // them, then find the map it names
        Goal::Exit { map: 10295, cell: 26, to: 10288 },
        Goal::Exit { map: 10288, cell: 115, to: 10290 },
        Goal::Talk { npc: 846 },
        Goal::Answer { question: 3567, answer: 3150 },
        Goal::Answer { question: 3568, answer: 3152 },
        Goal::Answer { question: 3569, answer: 3154 },
        Goal::DialogClosed,
        Goal::Exit { map: 10290, cell: 24, to: 10286 },
        Goal::Collect {
            monster: 971,
            item: 384,
            count: 3,
            roam: vec![(10286, 115, 10282), (10282, 231, 10281), (10281, 218, 10282), (10282, 102, 10286)],
        },
        // back to the giver from wherever the roam ended
        Goal::Exit { map: 10281, cell: 218, to: 10282 },
        Goal::Exit { map: 10282, cell: 102, to: 10286 },
        Goal::Exit { map: 10286, cell: 459, to: 10290 },
        Goal::Talk { npc: 846 },
        Goal::Leave,
        Goal::Exit { map: 10290, cell: 24, to: 10286 },
        Goal::Exit { map: 10286, cell: 115, to: 10282 },
        Goal::Exit { map: 10282, cell: 231, to: 10281 },
        Goal::Exit { map: 10281, cell: 405, to: 10306 },
        Goal::Exit { map: 10306, cell: 260, to: 10307 },
        // third quest (174) accepted here; its fights come later
        Goal::Talk { npc: 847 },
        Goal::Answer { question: 3573, answer: 3158 },
        Goal::Answer { question: 3575, answer: 3159 },
        Goal::DialogClosed,
        // fourth quest (179): talk to three guards and come back
        Goal::Talk { npc: 855 },
        Goal::Answer { question: 3636, answer: 3208 },
        Goal::DialogClosed,
        Goal::Exit { map: 10307, cell: 376, to: 10308 },
        Goal::Exit { map: 10308, cell: 455, to: 10309 },
        Goal::Exit { map: 10309, cell: 453, to: 10314 },
        Goal::Exit { map: 10314, cell: 451, to: 10317 },
        Goal::Talk { npc: 860 },
        Goal::Leave,
        Goal::Exit { map: 10317, cell: 16, to: 10314 },
        Goal::Exit { map: 10314, cell: 18, to: 10309 },
        Goal::Exit { map: 10309, cell: 20, to: 10308 },
        Goal::Exit { map: 10308, cell: 363, to: 10307 },
        Goal::Exit { map: 10307, cell: 247, to: 10306 },
        Goal::Exit { map: 10306, cell: 392, to: 10281 },
        Goal::Talk { npc: 861 },
        Goal::Leave,
        Goal::Exit { map: 10281, cell: 405, to: 10306 },
        Goal::Exit { map: 10306, cell: 455, to: 10311 },
        Goal::Exit { map: 10311, cell: 456, to: 10312 },
        Goal::Exit { map: 10312, cell: 453, to: 10332 },
        Goal::Exit { map: 10332, cell: 452, to: 10333 },
        Goal::Exit { map: 10333, cell: 457, to: 10341 },
        Goal::Talk { npc: 862 },
        Goal::Leave,
        Goal::Exit { map: 10341, cell: 22, to: 10333 },
        Goal::Exit { map: 10333, cell: 17, to: 10332 },
        Goal::Exit { map: 10332, cell: 18, to: 10312 },
        Goal::Exit { map: 10312, cell: 19, to: 10311 },
        Goal::Exit { map: 10311, cell: 20, to: 10306 },
        Goal::Exit { map: 10306, cell: 260, to: 10307 },
        Goal::Talk { npc: 855 },
        Goal::Leave,
        // the fights of the third quest (174): one of each monster, each in a fight of its own
        Goal::Hunt { monster: 980, roam: vec![(10307, 376, 10308), (10308, 363, 10307)] },
        Goal::Exit { map: 10308, cell: 363, to: 10307 },
        Goal::Exit { map: 10307, cell: 247, to: 10306 },
        Goal::Exit { map: 10306, cell: 392, to: 10281 },
        Goal::Hunt { monster: 971, roam: vec![(10281, 218, 10282), (10282, 231, 10281)] },
        Goal::Exit { map: 10281, cell: 218, to: 10282 },
        Goal::Exit { map: 10282, cell: 102, to: 10286 },
        Goal::Exit { map: 10286, cell: 459, to: 10290 },
        Goal::Hunt { monster: 974, roam: vec![(10290, 131, 10288), (10288, 115, 10290)] },
        Goal::Exit { map: 10288, cell: 115, to: 10290 },
        Goal::Exit { map: 10290, cell: 260, to: 10291 },
        Goal::Exit { map: 10291, cell: 318, to: 10293 },
        Goal::Exit { map: 10293, cell: 453, to: 10302 },
        Goal::Exit { map: 10302, cell: 458, to: 10338 },
        // the 976 seldom shows on these maps: on the test server the console brings a group of it here
        Goal::Console("SPAWN 976,1,1".into()),
        Goal::Hunt { monster: 976, roam: vec![(10338, 457, 10339), (10339, 21, 10338)] },
        Goal::Exit { map: 10339, cell: 21, to: 10338 },
        Goal::Exit { map: 10338, cell: 24, to: 10302 },
        Goal::Exit { map: 10302, cell: 18, to: 10293 },
        Goal::Exit { map: 10293, cell: 16, to: 10281 },
        Goal::Exit { map: 10281, cell: 405, to: 10306 },
        Goal::Exit { map: 10306, cell: 260, to: 10307 },
        Goal::Talk { npc: 847 },
        Goal::Leave,
    ]
}

impl Script {
    pub fn new(goals: Vec<Goal>) -> Self {
        Script {
            goals,
            at: 0,
            started_ms: None,
            last_try_ms: None,
            traffic_seen: 0,
            roam_next: 0,
            roam_misses: 0,
            fight_seen: false,
            fight_won: None,
            turn_seen: 0,
            turn_tries: std::collections::BTreeMap::new(),
            on_target: false,
            step_limit_ms: 30_000,
            log: Vec::new(),
        }
    }

    /// Starts at goal `n` (1 = the first), for a character that already did the ones before.
    pub fn start_at(&mut self, n: usize) {
        self.at = n.saturating_sub(1).min(self.goals.len());
    }

    /// The goal being played, if any.
    pub fn current(&self) -> Option<&Goal> {
        self.goals.get(self.at)
    }

    fn map_of(app: &App) -> Option<u32> {
        app.game.map.as_ref().map(|m| m.id)
    }

    fn click_cell(app: &mut App, cell: i32) {
        let Some(map) = &app.game.map else { return };
        let (x, y) = map.grid.center(cell);
        app.event(Event::Click { x, y: y + 2.0 });
    }

    /// Whether the goal is reached now.
    fn reached(goal: &Goal, app: &App) -> bool {
        let me = app.game.own_actor();
        match goal {
            Goal::Exit { to, .. } => Self::map_of(app) == Some(*to) && me.is_some(),
            Goal::Walk { map, cell } => Self::map_of(app) == Some(*map) && me.is_some_and(|a| a.cell == *cell),
            Goal::Talk { .. } => app.game.dialog.as_ref().is_some_and(|d| d.question.is_some()),
            Goal::Answer { question, .. } => {
                app.game.dialog.as_ref().is_none_or(|d| d.question.as_ref().is_some_and(|q| q.id != *question))
            }
            Goal::DialogClosed | Goal::Leave => app.game.dialog.is_none(),
            // judged in `tick`, which follows the fight
            Goal::Fight { .. } | Goal::Hunt { .. } => false,
            // done once sent (judged in `tick`)
            Goal::Console(_) => true,
            Goal::Collect { item, count, .. } => app.game.fight.is_none() && carried(app, *item) >= *count,
        }
    }

    /// Tries the goal once (a click), when the game is ready for it.
    fn try_goal(&mut self, goal: &Goal, app: &mut App) -> Option<String> {
        let idle = app.game.own_actor().is_some_and(|a| a.movement.is_none());
        match goal {
            Goal::Exit { map, cell, .. } | Goal::Walk { map, cell } => {
                // standing on the cell already (waiting for the server to move it): a click there would be a click
                // on the own character, which opens the emotes panel
                let here = app.game.own_actor().is_some_and(|a| a.cell == *cell);
                if Self::map_of(app) != Some(*map) || !idle || here {
                    return None;
                }
                Self::click_cell(app, *cell);
                Some(format!("clique na casa {cell} do mapa {map}"))
            }
            Goal::Talk { npc } => {
                if app.game.dialog.is_some() || !idle {
                    return None;
                }
                let found = app
                    .game
                    .actors
                    .values()
                    .find(|a| a.kind == Some(ActorKind::Npc) && a.name.parse::<u32>().ok() == Some(*npc))
                    .map(|a| a.cell);
                let cell = found?;
                Self::click_cell(app, cell);
                Some(format!("clique no NPC {npc} (casa {cell})"))
            }
            Goal::Answer { question, answer } => {
                let asked =
                    app.game.dialog.as_ref().and_then(|d| d.question.as_ref()).is_some_and(|q| q.id == *question);
                if !asked {
                    return None;
                }
                // the boxes are the ones of the last frame drawn, as on screen
                app.frame();
                let w = app.ui.dialog_boxes.borrow().answers.iter().find(|(a, _)| a == answer).map(|(_, w)| *w);
                let Some(w) = w else { return Some(format!("a resposta {answer} não está na pergunta {question}")) };
                app.event(Event::Click { x: w.x + w.w / 2.0, y: w.y + w.h / 2.0 });
                Some(format!("resposta {answer} à pergunta {question}"))
            }
            Goal::DialogClosed => None,
            Goal::Console(line) => {
                // on the map, standing (the server acts where the character is)
                if app.game.map.is_none() || !idle {
                    return None;
                }
                app.admin(line);
                Some(format!("console: {line}"))
            }
            Goal::Leave => {
                app.game.dialog.as_ref()?;
                app.frame();
                let w = app.ui.dialog_boxes.borrow().close?;
                app.event(Event::Click { x: w.x + w.w / 2.0, y: w.y + w.h / 2.0 });
                Some("fecha o balão".into())
            }
            Goal::Fight { monster } | Goal::Collect { monster, .. } | Goal::Hunt { monster, .. } => {
                if app.game.fight.is_some() || !idle {
                    return None;
                }
                let groups = || app.game.actors.values().filter(|a| a.kind == Some(ActorKind::MonsterGroup));
                let wanted = groups().find(|a| a.name.split(',').any(|m| m.trim() == monster.to_string()));
                // collecting with no group of that monster here: the smallest group (two monsters at most) of another
                // kind, so that the map brings new groups (one may be the wanted one)
                let size = |a: &&retro_game::actors::MapActor| a.name.split(',').count();
                let other = || groups().filter(|a| size(a) <= 2).min_by_key(size);
                // groups only come back after being beaten: after a whole round of the roam without the monster,
                // one fight against the smallest group here makes the map bring a new one
                let round_done = match goal {
                    Goal::Collect { roam, .. } | Goal::Hunt { roam, .. } => self.roam_misses >= roam.len().max(1),
                    _ => false,
                };
                let group = match goal {
                    Goal::Collect { roam, .. } if roam.is_empty() => wanted.or_else(other),
                    Goal::Collect { .. } | Goal::Hunt { .. } if round_done => wanted.or_else(other),
                    _ => wanted,
                };
                let Some(group) = group else {
                    // no group to fight here: the next exit of the roam that starts on this map
                    let (Goal::Collect { roam, .. } | Goal::Hunt { roam, .. }) = goal else { return None };
                    let here = Self::map_of(app)?;
                    let n = roam.len();
                    let i = (0..n).map(|k| (self.roam_next + k) % n).find(|i| roam[*i].0 == here)?;
                    let (_, cell, to) = roam[i];
                    if app.game.own_actor().is_some_and(|a| a.cell == cell) {
                        return None;
                    }
                    self.roam_next = i + 1;
                    self.roam_misses += 1;
                    Self::click_cell(app, cell);
                    return Some(format!(
                        "nenhum grupo com o monstro {monster} aqui: vai para o mapa {to} (casa {cell})"
                    ));
                };
                let (cell, monsters) = (group.cell, group.name.clone());
                // standing on the group's cell (where the last fight left the character): a click there is a click
                // on the own character, so first a step off it
                if app.game.own_actor().is_some_and(|a| a.cell == cell) {
                    let grid = &app.game.map.as_ref()?.grid;
                    let off = (0..grid.cells.len() as i32)
                        .find(|c| grid.distance(*c, cell) == 1 && grid.walkable(*c, false))?;
                    Self::click_cell(app, off);
                    return Some(format!("sai da casa do grupo para a casa {off}"));
                }
                Self::click_cell(app, cell);
                self.on_target = monsters.split(',').any(|m| m.trim() == monster.to_string());
                Some(format!("clique no grupo {monsters} (casa {cell}; alvo {monster})"))
            }
        }
    }

    /// Won: no fighter of the other team is standing.
    fn won(f: &retro_game::fight::FightState) -> bool {
        let me = f.my_fighter();
        !f.fighters.values().any(|x| !x.dead && x.life > 0 && x.team.is_some() && me.is_some_and(|m| x.team != m.team))
    }

    /// One action of mine in the fight: ready in the placement; in my turn, a spell that reaches the nearest enemy,
    /// else a step toward it, else passing.
    fn fight_action(&mut self, app: &mut App) -> Option<String> {
        use retro_game::fight::FightPhase;
        let f = app.game.fight.as_ref()?;
        let grid = &app.game.map.as_ref()?.grid;
        match f.phase {
            FightPhase::Placement => {
                if f.my_fighter().is_some_and(|m| m.ready) {
                    return None;
                }
                app.event(Event::Confirm);
                Some("pronto".into())
            }
            FightPhase::Running if f.my_turn() => {
                if app.game.own_actor().is_some_and(|a| a.movement.is_some()) {
                    return None;
                }
                let me = f.my_fighter()?.clone();
                let target = f
                    .fighters
                    .values()
                    .filter(|x| !x.dead && x.life > 0 && x.team.is_some() && x.team != me.team)
                    .min_by_key(|x| grid.distance(me.cell, x.cell))
                    .map(|x| x.cell)?;
                // a new turn of mine: nothing tried yet
                if self.turn_seen != f.my_turns {
                    self.turn_seen = f.my_turns;
                    self.turn_tries.clear();
                }
                let actions: u32 = self.turn_tries.values().sum();
                // damage first (effects 91 to 100 take life), then any other spell; each one twice a turn at most,
                // since the server may still refuse what the client allows
                let hurts =
                    |l: &retro_data::typed_lang::SpellLevel| l.effects.iter().any(|e| (91..=100).contains(&e.effect));
                let usable = |id: &u32, l: &retro_data::typed_lang::SpellLevel| {
                    f.check_cast(grid, l, target).is_ok()
                        && f.check_limits(*id, l, target).is_ok()
                        && self.turn_tries.get(id).copied().unwrap_or(0) < 2
                };
                let levels = &app.game.spell_levels;
                let spell = levels
                    .iter()
                    .filter(|(_, l)| hurts(l))
                    .find(|(id, l)| usable(id, l))
                    .or_else(|| levels.iter().find(|(id, l)| usable(id, l)))
                    .map(|(id, _)| *id);
                if let (Some(spell), true) = (spell, actions < 12) {
                    *self.turn_tries.entry(spell).or_default() += 1;
                    app.game.select_spell(spell);
                    Self::click_cell(app, target);
                    return Some(format!("feitiço {spell} na casa {target}"));
                }
                let step = f
                    .reachable(grid)
                    .into_iter()
                    .filter(|c| grid.distance(*c, target) >= 1)
                    .min_by_key(|c| grid.distance(*c, target))
                    .filter(|c| grid.distance(*c, target) < grid.distance(me.cell, target));
                if let Some(cell) = step {
                    Self::click_cell(app, cell);
                    return Some(format!("anda para a casa {cell}"));
                }
                app.event(Event::Confirm);
                Some("passa a vez".into())
            }
            _ => None,
        }
    }

    /// Starts from where the character already is along the exits: on the map of an exit, from that exit; on the
    /// map an exit leads to, after it.
    fn resume(&mut self, app: &App) {
        let Some(here) = Self::map_of(app) else { return };
        // only a trip that does not start here is moved along; any other goal is played where it is
        if !matches!(self.goals.get(self.at), Some(Goal::Exit { map, .. }) if *map != here) {
            return;
        }
        // the first exit from here on that starts on this map or leads to it (a route may pass a map twice)
        let at = self.goals.iter().enumerate().skip(self.at).find_map(|(i, g)| match g {
            Goal::Exit { map, .. } if *map == here => Some(i),
            Goal::Exit { to, .. } if *to == here => Some(i + 1),
            _ => None,
        });
        if let Some(at) = at.filter(|a| *a > self.at) {
            self.log.push(format!("     já no mapa {here}: começa no passo {}", at + 1));
            self.at = at;
        }
    }

    /// Advances the script at `now_ms`.
    pub fn tick(&mut self, app: &mut App, now_ms: u64) -> Outcome {
        // the messages of the moment go to the log, so a failed step shows what the server said
        for line in app.traffic.iter().skip(self.traffic_seen) {
            self.log.push(format!("       {}", line.chars().take(120).collect::<String>()));
        }
        self.traffic_seen = app.traffic.len();
        let Some(goal) = self.goals.get(self.at).cloned() else { return Outcome::Finished };
        let started = *self.started_ms.get_or_insert(now_ms);
        if goal.monster().is_some() {
            if let Some(f) = &app.game.fight {
                if !self.fight_seen {
                    self.fight_seen = true;
                    // a fight started: the roam counts again from zero after it
                    self.roam_misses = 0;
                    self.log.push("     a luta começou".into());
                }
                if f.phase == retro_game::fight::FightPhase::Ended && self.fight_won.is_none() {
                    self.fight_won = Some(Self::won(f));
                }
            }
            // the end and the map coming back may arrive together: the game keeps the fight that ended
            if self.fight_seen && self.fight_won.is_none() && app.game.fight.is_none() {
                self.fight_won = app.game.last_fight.as_ref().map(Self::won);
            }
            if self.fight_seen && app.game.fight.is_none() && app.game.own_actor().is_some() {
                let won = self.fight_won.unwrap_or(false);
                let result = if won { "vitória" } else { "derrota" };
                let target = !matches!(goal, Goal::Hunt { .. }) || self.on_target;
                let mark = if target { "ok  " } else { "    " };
                self.log.push(format!("{mark} luta de {goal:?} em {} ms: {result}", now_ms - started));
                self.fight_seen = false;
                self.fight_won = None;
                self.last_try_ms = None;
                if !won {
                    return Outcome::Failed(format!("{goal:?}: derrota"));
                }
                let on_target = std::mem::take(&mut self.on_target);
                if let Goal::Collect { item, .. } = goal {
                    // one more fight, unless the bag already has enough (checked below)
                    self.log.push(format!("     na bolsa: {} do item {item}", carried(app, item)));
                } else if matches!(goal, Goal::Hunt { .. }) && !on_target {
                    // a fight that was not with the hunted monster (a group that attacked on the way): go on hunting
                    self.log.push("     luta sem o monstro caçado: continua".into());
                } else {
                    self.at += 1;
                    self.started_ms = None;
                    return if self.at == self.goals.len() { Outcome::Finished } else { Outcome::Running };
                }
            }
        }
        // an answer counts only once it was clicked (no dialog at all is not an answer given)
        let answered = !matches!(goal, Goal::Answer { .. } | Goal::Console(_)) || self.last_try_ms.is_some();
        if answered && Self::reached(&goal, app) {
            self.log.push(format!("ok   {goal:?} em {} ms", now_ms - started));
            self.at += 1;
            self.started_ms = None;
            self.last_try_ms = None;
            return if self.at == self.goals.len() { Outcome::Finished } else { Outcome::Running };
        }
        // a trip that does not start where the character is (a start further on, or a roam that ended elsewhere)
        let before = self.at;
        self.resume(app);
        if self.at != before {
            self.started_ms = None;
            self.last_try_ms = None;
            return Outcome::Running;
        }
        let limit = match goal {
            Goal::Fight { .. } => self.step_limit_ms * 20,
            Goal::Collect { .. } | Goal::Hunt { .. } => self.step_limit_ms * 80,
            _ => self.step_limit_ms,
        };
        if now_ms >= started + limit {
            let why = format!("{goal:?} não aconteceu em {limit} ms");
            self.log.push(format!("FALHA {why}"));
            return Outcome::Failed(why);
        }
        // one try every 2 s at most outside a fight (the server answers in between), every 0.8 s in it
        let in_fight = app.game.fight.is_some();
        let pause = if in_fight { 800 } else { 2000 };
        if self.last_try_ms.is_none_or(|t| now_ms >= t + pause) {
            let tried = if in_fight { self.fight_action(app) } else { self.try_goal(&goal, app) };
            if let Some(what) = tried {
                self.log.push(format!("     {what}"));
                self.last_try_ms = Some(now_ms);
            }
        }
        Outcome::Running
    }
}
