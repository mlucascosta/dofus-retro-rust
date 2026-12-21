//! NPC dialog scripts (spec 41 §4h2, format in spec 46 §27): a small ordered list of rules per NPC model, read from
//! `roteiros-npc.txt` (`--scripts FILE`). A rule has a quest state, an answer and steps. The first rule whose state and
//! answer match decides what the NPC says and does; an NPC with no rules keeps the question and answer table.
//! One line per rule: `<npc>|<state>|<answer>|<steps>`, with only numbers and the keywords below.

use std::path::Path;

/// The quest state a rule asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Any state.
    Any,
    /// The character may start the quest now.
    Available(u32),
    /// The quest is in progress.
    Open(u32),
    /// The quest is finished.
    Done(u32),
    /// The quest is in progress and this objective of its current step is still open (quest, objective).
    Todo(u32, u32),
    /// The quest is in progress and this objective of its current step is done (quest, objective).
    Has(u32, u32),
    /// The quest is in progress and its current step is this one (quest, step).
    AtStep(u32, u32),
    /// The character is of this breed.
    Breed(u32),
    /// The bag holds at least one of this item model.
    Holds(u32),
    /// The character wears this item model (the keeper of the wabbit dungeon lets in only who wears the hat, the cloak and
    /// the staff of the set, spec 50).
    Wears(u32),
    /// The account of the character has at least this many friends (spec 23 §4).
    Friends(u32),
    /// The character stands on this map (a model that stands on several maps speaks differently on each: the door keeper
    /// of the first dungeon asks about the key on one map and about the way out on another, spec 50 §2, §4).
    OnMap(u32),
    /// The character stands on this cell of its map (the slab room of a dungeon talks only to who stands on one cell;
    /// the direction the character faces is not tracked and is not asked, spec 50 §9).
    OnCell(i32),
}

/// What a rule does, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Shows a question with these answers and waits for one; the run stops here.
    Ask { question: u32, answers: Vec<u32> },
    /// Starts the quest.
    Quest(u32),
    /// Tries to hand over the bring-item objectives of the quest to this NPC. When it fails the run goes on after `else`.
    Bring(u32),
    /// Ends the dialog; the run stops here.
    End,
    /// Completes this objective (quest, objective) of the current step: the step reward is paid and a finished step
    /// moves the quest on. Does nothing when the objective is not open.
    Complete { quest: u32, objective: u32 },
    /// Takes `count` of an item model from the bag. When the bag holds less the run goes on after `else`.
    Take { model: u32, count: u32 },
    /// Gives experience points.
    Xp(u64),
    /// Adds energy, a fixed `min` or a roll from `min` to `max` (the game's script action 21); `max` 0 means fixed.
    Energy { min: i64, max: i64 },
    /// Ends the dialog and moves the character to a map and cell; the run stops here.
    Teleport { map: u32, cell: i32 },
    /// Like `Ask`, with the name of the character as the one parameter of the question.
    AskNamed { question: u32, answers: Vec<u32> },
    /// Like `Ask`, but each answer comes with an item model and is shown only while the bag holds one of it (the wanted
    /// board of the guard 606: one answer for each trophy the character has).
    AskHeld { question: u32, answers: Vec<(u32, u32)> },
    /// Puts `count` of an item model in the bag.
    Give { model: u32, count: u32 },
    /// Points the compass of the client at the map at these world coordinates.
    Compass { x: i32, y: i32 },
    /// Ends the dialog and starts a fight against these monsters (model, grade), one foe each; the run stops here.
    Fight { monsters: Vec<(u32, u8)> },
}

/// One rule: `steps` run first; a failed `Bring` jumps to `otherwise`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// Conditions that must all hold; each is a state and whether it is negated.
    pub state: Vec<(State, bool)>,
    /// The clicked answer the rule needs; 0 is the conversation just opened. None means any answer.
    pub answer: Option<u32>,
    pub steps: Vec<Step>,
    pub otherwise: Vec<Step>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Scripts {
    rules: std::collections::BTreeMap<u32, Vec<Rule>>,
}

impl Scripts {
    /// Reads the rules. A line that does not read is refused with its number.
    pub fn parse(text: &str) -> Result<Scripts, String> {
        let mut scripts = Scripts::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("scripts line {}: {msg}", number + 1);
            let fields: Vec<&str> = line.split('|').collect();
            let [npc, state, answer, steps] = fields.as_slice() else {
                return Err(at("a rule has four fields: npc|state|answer|steps"));
            };
            let npc: u32 = npc.trim().parse().map_err(|_| at("npc is not a number"))?;
            let rule = Rule {
                state: state.trim().split('+').map(parse_state).collect::<Result<Vec<_>, _>>().map_err(|m| at(&m))?,
                answer: match answer.trim() {
                    "-" => None,
                    n => Some(n.parse().map_err(|_| at("answer is not a number or -"))?),
                },
                ..parse_steps(steps).map_err(|m| at(&m))?
            };
            scripts.rules.entry(npc).or_default().push(rule);
        }
        Ok(scripts)
    }

    /// Reads the file of `path`. No path or no file means no scripts.
    pub fn load(path: Option<&Path>) -> Result<Scripts, String> {
        let Some(path) = path.filter(|p| p.exists()) else {
            return Ok(Scripts::default());
        };
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Scripts::parse(&text)
    }

    /// Adds the rules of `more` after the ones held (a second table, such as the dungeon rules, joins the first).
    pub fn extend(&mut self, more: Scripts) {
        for (npc, rules) in more.rules {
            self.rules.entry(npc).or_default().extend(rules);
        }
    }

    /// True when the NPC model has at least one rule.
    pub fn has(&self, npc: u32) -> bool {
        self.rules.contains_key(&npc)
    }

    /// True when a rule of this NPC starts a quest (`quest:`), in the main steps or after a failed bring or take.
    pub fn starts_quest(&self, npc: u32) -> bool {
        self.rules.get(&npc).is_some_and(|rules| {
            rules.iter().any(|rule| rule.steps.iter().chain(&rule.otherwise).any(|step| matches!(step, Step::Quest(_))))
        })
    }

    /// The first rule of the NPC whose state `holds` and whose answer is `answer` (or any).
    pub fn pick(&self, npc: u32, answer: u32, holds: impl Fn(State) -> bool) -> Option<&Rule> {
        self.rules
            .get(&npc)?
            .iter()
            .find(|r| r.answer.is_none_or(|a| a == answer) && r.state.iter().all(|(state, not)| holds(*state) != *not))
    }

    /// The answers that only teleport the character, which the NPC offers on `map` besides the ones its keeper question
    /// calculates (the first dungeon's keeper always offers the way back: spec 50 §2).
    pub fn leave_answers(&self, npc: u32, map: u32) -> Vec<u32> {
        self.rules
            .get(&npc)
            .into_iter()
            .flatten()
            .filter(|r| {
                r.state == [(State::OnMap(map), false)] && matches!(r.steps.first(), Some(Step::Teleport { .. }))
            })
            .filter_map(|r| r.answer)
            .collect()
    }

    /// Every rule of every NPC, with the NPC model.
    pub fn all_rules(&self) -> impl Iterator<Item = (u32, &Rule)> {
        self.rules.iter().flat_map(|(npc, rules)| rules.iter().map(move |r| (*npc, r)))
    }

    /// How many NPC models have rules.
    pub fn models(&self) -> usize {
        self.rules.len()
    }
}

fn parse_state(text: &str) -> Result<(State, bool), String> {
    let text = text.trim();
    let (not, text) = text.strip_prefix('!').map_or((false, text), |rest| (true, rest));
    if text == "-" {
        return Ok((State::Any, not));
    }
    let number = |s: &str| s.parse::<u32>().map_err(|_| format!("{s} is not a number"));
    let parts: Vec<&str> = text.split(':').collect();
    let state = match parts.as_slice() {
        ["avail", q] => State::Available(number(q)?),
        ["open", q] => State::Open(number(q)?),
        ["done", q] => State::Done(number(q)?),
        ["todo", q, o] => State::Todo(number(q)?, number(o)?),
        ["has", q, o] => State::Has(number(q)?, number(o)?),
        ["step", q, n] => State::AtStep(number(q)?, number(n)?),
        ["breed", b] => State::Breed(number(b)?),
        ["item", m] => State::Holds(number(m)?),
        ["wear", m] => State::Wears(number(m)?),
        ["friends", n] => State::Friends(number(n)?),
        ["map", m] => State::OnMap(number(m)?),
        ["cell", c] => State::OnCell(c.parse().map_err(|_| format!("{c} is not a number"))?),
        _ => return Err(format!("unknown state {text}")),
    };
    Ok((state, not))
}

fn parse_steps(text: &str) -> Result<Rule, String> {
    let mut rule = Rule { state: Vec::new(), answer: None, steps: Vec::new(), otherwise: Vec::new() };
    let mut failed = false;
    for token in text.split(';').map(str::trim).filter(|t| !t.is_empty()) {
        if token == "else" {
            if failed || !rule.steps.iter().any(|s| matches!(s, Step::Bring(_) | Step::Take { .. })) {
                return Err("else needs one earlier bring or take and may appear once".into());
            }
            failed = true;
            continue;
        }
        let number = |s: &str| s.parse::<u32>().map_err(|_| format!("{s} is not a number"));
        let parts: Vec<&str> = token.split(':').collect();
        let step = match parts.as_slice() {
            ["end"] => Step::End,
            ["quest", q] => Step::Quest(number(q)?),
            ["bring", q] => Step::Bring(number(q)?),
            ["obj", q, o] => Step::Complete { quest: number(q)?, objective: number(o)? },
            ["take", m, n] => Step::Take { model: number(m)?, count: number(n)? },
            ["xp", n] => Step::Xp(n.parse().map_err(|_| format!("{n} is not a number"))?),
            ["energy", a] => Step::Energy { min: a.parse().map_err(|_| format!("{a} is not a number"))?, max: 0 },
            ["energy", a, b] => Step::Energy {
                min: a.parse().map_err(|_| format!("{a} is not a number"))?,
                max: b.parse().map_err(|_| format!("{b} is not a number"))?,
            },
            ["tp", m, c] => {
                Step::Teleport { map: number(m)?, cell: c.parse().map_err(|_| format!("{c} is not a number"))? }
            }
            ["give", m, n] => Step::Give { model: number(m)?, count: number(n)? },
            ["compass", x, y] => Step::Compass {
                x: x.parse().map_err(|_| format!("{x} is not a number"))?,
                y: y.parse().map_err(|_| format!("{y} is not a number"))?,
            },
            ["fight", rest @ ..] if !rest.is_empty() => {
                let pair = |text: &str| match text.split_once(':') {
                    Some((m, g)) => Ok((number(m)?, g.parse::<u8>().map_err(|_| format!("{g} is not a grade"))?)),
                    None => Err(format!("fight needs model:grade, got {text}")),
                };
                Step::Fight { monsters: rest.join(":").split(',').map(pair).collect::<Result<Vec<_>, _>>()? }
            }
            ["ask", q, list, "name"] => Step::AskNamed {
                question: number(q)?,
                answers: list.split(',').filter(|a| !a.is_empty()).map(number).collect::<Result<Vec<_>, _>>()?,
            },
            ["ask", q, list, "held"] => Step::AskHeld {
                question: number(q)?,
                answers: list
                    .split(',')
                    .map(|pair| match pair.split_once('=') {
                        Some((answer, model)) => Ok((number(answer)?, number(model)?)),
                        None => Err(format!("held needs answer=model, got {pair}")),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            },
            ["ask", q] => Step::Ask { question: number(q)?, answers: vec![] },
            ["ask", q, list] => {
                Step::Ask { question: number(q)?, answers: list.split(',').map(number).collect::<Result<Vec<_>, _>>()? }
            }
            _ => return Err(format!("unknown step {token}")),
        };
        if failed { &mut rule.otherwise } else { &mut rule.steps }.push(step);
    }
    if rule.steps.is_empty() {
        return Err("a rule needs at least one step".into());
    }
    Ok(rule)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NPC_870: &str = "# 870\n\
        870|avail:185|0|ask:3718:3258,3257\n\
        870|avail:185|3257|end\n\
        870|avail:185|3258|quest:185;end\n\
        870|open:185|-|bring:185;ask:3719:3259;else;ask:3720\n\
        870|-|3259|end\n\
        870|done:185|-|ask:3721\n";

    #[test]
    fn rules_are_read_in_order_with_their_steps() {
        let scripts = Scripts::parse(NPC_870).unwrap();
        assert!(scripts.has(870) && !scripts.has(871) && scripts.models() == 1);
        let rule = scripts.pick(870, 0, |s| s == State::Available(185)).unwrap();
        assert_eq!(rule.steps, vec![Step::Ask { question: 3718, answers: vec![3258, 3257] }]);
        let rule = scripts.pick(870, 3258, |s| s == State::Available(185)).unwrap();
        assert_eq!(rule.steps, vec![Step::Quest(185), Step::End]);
        let rule = scripts.pick(870, 0, |s| s == State::Open(185)).unwrap();
        assert_eq!(rule.steps.first(), Some(&Step::Bring(185)));
        assert_eq!(rule.otherwise, vec![Step::Ask { question: 3720, answers: vec![] }]);
        assert!(scripts
            .pick(870, 3259, |s| matches!(s, State::Any | State::Done(185)))
            .is_some_and(|r| r.steps == vec![Step::End]));
        assert!(scripts.pick(870, 5, |_| false).is_none());
    }

    #[test]
    fn a_fight_step_reads_a_list_of_monsters_with_grades() {
        let scripts = Scripts::parse("524|avail:43|1878|quest:43;fight:469:2,469:3,469:4\n").unwrap();
        let rule = scripts.pick(524, 1878, |_| true).unwrap();
        assert_eq!(rule.steps[1], Step::Fight { monsters: vec![(469, 2), (469, 3), (469, 4)] });
    }

    #[test]
    fn extra_states_read_alone_negated_and_joined() {
        let scripts = Scripts::parse(
            "5|open:181+has:181:745+!has:181:744|0|end\n5|todo:180:754|-|end\n5|step:173:346+breed:8|-|end\n",
        )
        .unwrap();
        let rule = scripts.pick(5, 0, |s| matches!(s, State::Open(181) | State::Has(181, 745))).unwrap();
        assert_eq!(
            rule.state,
            vec![(State::Open(181), false), (State::Has(181, 745), false), (State::Has(181, 744), true)]
        );
        assert!(scripts.pick(5, 0, |s| matches!(s, State::Open(181) | State::Has(181, 745 | 744))).is_none());
        assert!(scripts.pick(5, 9, |s| s == State::Todo(180, 754)).is_some());
        assert!(scripts.pick(5, 9, |s| matches!(s, State::AtStep(173, 346) | State::Breed(8))).is_some());
        assert!(scripts.pick(5, 9, |s| s == State::AtStep(173, 346)).is_none());
    }

    #[test]
    fn the_friends_state_reads_and_joins_other_states() {
        let scripts = Scripts::parse("9|open:189+friends:1|0|obj:189:782;ask:3793\n9|open:189|0|ask:3795\n").unwrap();
        let both = |s: State| matches!(s, State::Open(189) | State::Friends(1));
        assert_eq!(
            scripts.pick(9, 0, both).unwrap().steps.last(),
            Some(&Step::Ask { question: 3793, answers: vec![] })
        );
        let alone = |s: State| s == State::Open(189);
        assert_eq!(scripts.pick(9, 0, alone).unwrap().steps, vec![Step::Ask { question: 3795, answers: vec![] }]);
    }

    #[test]
    fn the_cell_state_reads_and_joins_the_map_state() {
        let scripts = Scripts::parse("797|map:10154+cell:142|0|ask:3274:2928\n797|map:10154|0|ask:3273\n").unwrap();
        let at = |cell: i32| move |s: State| matches!(s, State::OnMap(10154)) || s == State::OnCell(cell);
        assert_eq!(
            scripts.pick(797, 0, at(142)).unwrap().steps,
            vec![Step::Ask { question: 3274, answers: vec![2928] }]
        );
        assert_eq!(scripts.pick(797, 0, at(7)).unwrap().steps, vec![Step::Ask { question: 3273, answers: vec![] }]);
        assert!(Scripts::parse("1|cell:x|0|end\n").is_err());
    }

    #[test]
    fn the_map_state_tells_the_same_npc_model_apart_on_two_maps() {
        let scripts = Scripts::parse("886|map:10364|0|ask:3829:3360,3361\n886|map:10364|3360|tp:10335:267\n").unwrap();
        let on = |map: u32| move |s: State| s == State::OnMap(map);
        assert_eq!(
            scripts.pick(886, 0, on(10364)).unwrap().steps,
            vec![Step::Ask { question: 3829, answers: vec![3360, 3361] }]
        );
        assert!(scripts.pick(886, 0, on(10359)).is_none(), "no rule on another map: the keeper question follows");
        assert_eq!(scripts.pick(886, 3360, on(10364)).unwrap().steps, vec![Step::Teleport { map: 10335, cell: 267 }]);
    }

    #[test]
    fn a_gate_with_two_key_rooms_and_a_keyless_way_picks_by_the_key_held() {
        // the rules the maze dungeon converter writes for the gate of the second level (spec 50, T246)
        let scripts = Scripts::parse(
            "778|item:8142|0|ask:3176:2798,2799,2800\n778|-|0|ask:3176:2800\n778|item:8142|2798|take:8142:1;tp:9528:462\n\
             778|item:8142|2799|take:8142:1;tp:9529:422\n778|-|2800|tp:9530:90\n",
        )
        .unwrap();
        let with_key = |s: State| matches!(s, State::Any | State::Holds(8142));
        let without = |s: State| s == State::Any;
        assert_eq!(
            scripts.pick(778, 0, with_key).unwrap().steps,
            vec![Step::Ask { question: 3176, answers: vec![2798, 2799, 2800] }]
        );
        assert_eq!(
            scripts.pick(778, 0, without).unwrap().steps,
            vec![Step::Ask { question: 3176, answers: vec![2800] }]
        );
        assert_eq!(
            scripts.pick(778, 2799, with_key).unwrap().steps,
            vec![Step::Take { model: 8142, count: 1 }, Step::Teleport { map: 9529, cell: 422 }]
        );
        assert!(scripts.pick(778, 2799, without).is_none(), "no key, no room");
        assert_eq!(scripts.pick(778, 2800, without).unwrap().steps, vec![Step::Teleport { map: 9530, cell: 90 }]);
    }

    #[test]
    fn effect_steps_read_with_their_numbers() {
        let scripts = Scripts::parse("7|-|-|take:8529:1;obj:182:746;xp:20;else;ask:3666;end\n").unwrap();
        let rule = scripts.pick(7, 0, |_| true).unwrap();
        assert_eq!(
            rule.steps,
            vec![Step::Take { model: 8529, count: 1 }, Step::Complete { quest: 182, objective: 746 }, Step::Xp(20),]
        );
        assert_eq!(rule.otherwise, vec![Step::Ask { question: 3666, answers: vec![] }, Step::End]);
        let scripts = Scripts::parse("8|-|3286|tp:10302:296\n").unwrap();
        assert_eq!(scripts.pick(8, 3286, |_| true).unwrap().steps, vec![Step::Teleport { map: 10302, cell: 296 }]);
    }

    #[test]
    fn the_energy_step_reads_a_fixed_value_or_a_range() {
        let scripts = Scripts::parse("9|-|-|energy:500\n10|-|-|energy:100:300\n").unwrap();
        assert_eq!(scripts.pick(9, 0, |_| true).unwrap().steps, vec![Step::Energy { min: 500, max: 0 }]);
        assert_eq!(scripts.pick(10, 0, |_| true).unwrap().steps, vec![Step::Energy { min: 100, max: 300 }]);
        assert!(Scripts::parse("9|-|-|energy:x\n").is_err());
    }

    #[test]
    fn give_compass_fight_item_and_named_question_read_with_their_numbers() {
        let scripts = Scripts::parse(
            "9|open:181+!item:8528|0|give:8528:1;compass:-2:3;ask:3653\n9|-|3224|fight:1002:2\n9|-|0|ask:3766:3397,7659:name\n9|-|1|ask:3766::name\n",
        )
        .unwrap();
        let rule = scripts.pick(9, 0, |s| matches!(s, State::Any | State::Open(181))).unwrap();
        assert_eq!(rule.state, vec![(State::Open(181), false), (State::Holds(8528), true)]);
        assert_eq!(
            rule.steps,
            vec![
                Step::Give { model: 8528, count: 1 },
                Step::Compass { x: -2, y: 3 },
                Step::Ask { question: 3653, answers: vec![] }
            ]
        );
        assert_eq!(scripts.pick(9, 3224, |_| true).unwrap().steps, vec![Step::Fight { monsters: vec![(1002, 2)] }]);
        let named = scripts.pick(9, 0, |s| matches!(s, State::Any | State::Holds(8528))).unwrap();
        assert_eq!(named.steps, vec![Step::AskNamed { question: 3766, answers: vec![3397, 7659] }]);
        assert_eq!(
            scripts.pick(9, 1, |_| true).unwrap().steps,
            vec![Step::AskNamed { question: 3766, answers: vec![] }]
        );
    }

    #[test]
    fn an_ask_held_step_reads_answers_with_the_item_each_one_needs() {
        let scripts = Scripts::parse("606|-|0|ask:2450:2113=6875,2109=6871:held\n").unwrap();
        let rule = scripts.pick(606, 0, |_| true).unwrap();
        assert_eq!(rule.steps, vec![Step::AskHeld { question: 2450, answers: vec![(2113, 6875), (2109, 6871)] }]);
        for bad in ["606|-|0|ask:2450:2113:held", "606|-|0|ask:2450:2113=x:held"] {
            assert!(Scripts::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn bad_lines_are_refused_with_their_number() {
        for bad in [
            "1|-|-",
            "x|-|-|end",
            "1|bad:1|-|end",
            "1|-|z|end",
            "1|-|-|jump:1",
            "1|-|-|else;end",
            "1|-|-|",
            "1|todo:1|-|end",
            "1|has:1:x|-|end",
            "1|-|-|tp:1:x",
            "1|-|-|xp:-3",
            "1|item:x|-|end",
            "1|-|-|give:1",
            "1|-|-|compass:1:x",
            "1|-|-|fight:1:300",
            "1|-|-|fight:1:2,3",
        ] {
            let error = Scripts::parse(&format!("# c\n{bad}\n")).unwrap_err();
            assert!(error.starts_with("scripts line 2:"), "{bad}: {error}");
        }
    }

    #[test]
    fn a_missing_file_means_no_scripts() {
        let scripts = Scripts::load(Some(Path::new("/nonexistent/roteiros-npc.txt"))).unwrap();
        assert_eq!(scripts.models(), 0);
    }
}
