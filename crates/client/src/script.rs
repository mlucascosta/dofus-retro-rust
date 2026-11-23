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
    resumed: bool,
    /// The fight of a [`Goal::Fight`]: seen started, and its result once known (true = won).
    fight_seen: bool,
    fight_won: Option<bool>,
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
            resumed: false,
            fight_seen: false,
            fight_won: None,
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
            Goal::Fight { .. } => false,
        }
    }

    /// Tries the goal once (a click), when the game is ready for it.
    fn try_goal(goal: &Goal, app: &mut App) -> Option<String> {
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
            Goal::Leave => {
                app.game.dialog.as_ref()?;
                app.frame();
                let w = app.ui.dialog_boxes.borrow().close?;
                app.event(Event::Click { x: w.x + w.w / 2.0, y: w.y + w.h / 2.0 });
                Some("fecha o balão".into())
            }
            Goal::Fight { monster } => {
                if app.game.fight.is_some() || !idle {
                    return None;
                }
                let group = app.game.actors.values().find(|a| {
                    a.kind == Some(ActorKind::MonsterGroup)
                        && a.name.split(',').any(|m| m.trim() == monster.to_string())
                });
                let cell = group?.cell;
                Self::click_cell(app, cell);
                Some(format!("clique no grupo do monstro {monster} (casa {cell})"))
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
    fn fight_action(app: &mut App) -> Option<String> {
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
                let spell = app
                    .game
                    .spell_levels
                    .iter()
                    .find(|(_, l)| f.check_cast(grid, l, target).is_ok())
                    .map(|(id, _)| *id);
                if let Some(spell) = spell {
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
        self.resumed = true;
        let at = self.goals.iter().enumerate().rev().find_map(|(i, g)| match g {
            Goal::Exit { to, .. } if *to == here => Some(i + 1),
            Goal::Exit { map, .. } if *map == here => Some(i),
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
        if !self.resumed {
            self.resume(app);
        }
        let Some(goal) = self.goals.get(self.at).cloned() else { return Outcome::Finished };
        let started = *self.started_ms.get_or_insert(now_ms);
        if let Goal::Fight { .. } = goal {
            if let Some(f) = &app.game.fight {
                if !self.fight_seen {
                    self.fight_seen = true;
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
                self.log.push(format!("ok   {goal:?} em {} ms: {result}", now_ms - started));
                self.fight_seen = false;
                self.fight_won = None;
                self.at += 1;
                self.started_ms = None;
                self.last_try_ms = None;
                if !won {
                    return Outcome::Failed(format!("{goal:?}: derrota"));
                }
                return if self.at == self.goals.len() { Outcome::Finished } else { Outcome::Running };
            }
        }
        if Self::reached(&goal, app) {
            self.log.push(format!("ok   {goal:?} em {} ms", now_ms - started));
            self.at += 1;
            self.started_ms = None;
            self.last_try_ms = None;
            return if self.at == self.goals.len() { Outcome::Finished } else { Outcome::Running };
        }
        let limit = if matches!(goal, Goal::Fight { .. }) { self.step_limit_ms * 20 } else { self.step_limit_ms };
        if now_ms >= started + limit {
            let why = format!("{goal:?} não aconteceu em {limit} ms");
            self.log.push(format!("FALHA {why}"));
            return Outcome::Failed(why);
        }
        // one try every 2 s at most outside a fight (the server answers in between), every 0.8 s in it
        let in_fight = app.game.fight.is_some();
        let pause = if in_fight { 800 } else { 2000 };
        if self.last_try_ms.is_none_or(|t| now_ms >= t + pause) {
            let tried = if in_fight { Self::fight_action(app) } else { Self::try_goal(&goal, app) };
            if let Some(what) = tried {
                self.log.push(format!("     {what}"));
                self.last_try_ms = Some(now_ms);
            }
        }
        Outcome::Running
    }
}
