//! Dialogs with the NPCs: the table the game server reads from outside the repository (`--dialogs FILE`). The generator of
//! the dump (written outside the repository) writes it. The table has ids only;
//! the texts of the questions and of the answers are in the language pack of the client. One line per record:
//!
//! - `N<model>:<question>`: the first question of the NPC model (the model is the actor's name on the map);
//! - `Q<question>:<params>:<answers>[:<ifFalse>:<condition>]`: the parameters of the question (numbers, comma separated,
//!   may be empty) and the answers it offers (numbers, separated by `;`, may be empty: the player can only leave).
//!   `ifFalse` is another question, or empty. `condition` is the text of spec 48 §3 (it may contain `:`); empty always
//!   holds. Both fields come together. A character who does not meet the condition is shown `ifFalse` instead
//!   (spec 41 §4h);
//! - `R<answer>:<action>`: what the answer does (spec 46 §6.17): `P<question>` shows another question; `F` closes the
//!   dialog; `X` is a complex action not done yet, and closes it too; `J<job>[,<success>[,<failure>]]` learns a job;
//!   `G<item>,<quantity>` gives (above zero) or takes (below zero) items; `K<amount>` adds kamas; `T<map>,<cell>` is a
//!   teleport, not done yet (it closes the dialog); `S` opens the mount stable (spec 52 §5); `W` opens the wedding and `D` ends the
//!   marriage (spec 41 §35); `M<quest>` starts that
//!   quest and `A<quest>` moves a completed step on to the next one (spec 41 §26). Several actions are joined by `+` and
//!   run in order; the last one decides how the dialog goes on.
//!
//! An answer with no line closes the dialog. Lines starting with `#` and empty lines are skipped; any other line that
//! does not read is refused with its number, as the other tables do.

use crate::conditions::{self, Facts};
use std::collections::BTreeMap;
use std::path::Path;

/// What an answer does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Shows this question next.
    Ask(u32),
    /// Closes the dialog (also a complex action, not done yet).
    Close,
    /// Learns the job; `success` is shown when it is learned, `failure` when the character is not ready for it (spec 45
    /// §16). Without a question the dialog closes.
    LearnJob { job: u32, success: Option<u32>, failure: Option<u32> },
    /// Gives the items of a model when `quantity` is above zero, takes them when it is below zero.
    Items { model: u32, quantity: i64 },
    /// Adds kamas; a negative amount takes them.
    Kamas(i64),
    /// Teleport to a map and cell: the dialog ends, then the character changes map (spec 18 §7).
    Teleport { map: u32, cell: i32 },
    /// Joins a side (1 to 3); with `replace` also a character that already has one, else only a neutral one (spec 41 §28).
    /// The dialog ends.
    Alignment { side: u8, replace: bool },
    /// Opens the stable of the paddock (spec 52 §5.3); the dialog ends.
    Stable,
    /// Opens the guild creation panel (spec 53 §6.1); the dialog ends.
    GuildPanel,
    /// Starts this quest on its first step; the dialog ends (spec 41 §26).
    StartQuest(u32),
    /// Moves this quest to the next step when the current one is done; the dialog ends (spec 41 §26).
    AdvanceQuest(u32),
    /// The priest: opens the ceremony for the two who stand on the cells before him (spec 41 §35); the dialog ends.
    Wedding,
    /// The priest: ends the marriage of the character for 50 000 kamas (spec 41 §35); the dialog ends.
    Divorce,
}

/// A question: its parameters, the answers it offers, and who may see it (spec 41 §4h).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub params: Vec<String>,
    pub answers: Vec<u32>,
    /// Another question, shown when `condition` does not hold. None means there is no other question.
    pub if_false: Option<u32>,
    /// The condition text (spec 48 §3). Empty holds for every character.
    pub condition: String,
}

/// Dialogs the data pack gives no model: (NPC model, first question). The question has no answer and no condition, so the
/// dialog only opens (spec 41 §26 stand-in table). NPC 488 is the one step 5 of quest 3 asks to talk to; the pack has
/// neither a map nor a question for it, so the number of the question is a free one (the client shows no text for it).
pub const STAND_IN_DIALOGS: [(u32, u32); 1] = [(488, 90488)];

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Dialogs {
    starts: BTreeMap<u32, u32>,
    questions: BTreeMap<u32, Question>,
    actions: BTreeMap<u32, Vec<Action>>,
    /// NPC scripts (spec 41 §4h2); an NPC with rules here does not use the table above.
    pub scripts: crate::scripts::Scripts,
}

impl Dialogs {
    /// Reads the table. A line that does not read, or that refers to a question with no line, is refused.
    pub fn parse(text: &str) -> Result<Dialogs, String> {
        let mut dialogs = Dialogs::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |msg: &str| format!("dialogs line {}: {msg}", number + 1);
            let kind = line.chars().next().ok_or_else(|| at("empty line"))?;
            let fields: Vec<&str> = line[kind.len_utf8()..].split(':').collect();
            match (kind, fields.as_slice()) {
                ('N', [model, question]) => {
                    let model: u32 = model.parse().map_err(|_| at("model is not a number"))?;
                    let question: u32 = question.parse().map_err(|_| at("question is not a number"))?;
                    dialogs.starts.insert(model, question);
                }
                ('Q', [question, params, answers, rest @ ..]) => {
                    let question: u32 = question.parse().map_err(|_| at("question is not a number"))?;
                    let params = split_list(params, ",")
                        .map(|p| p.parse::<i64>().map(|_| p.to_owned()).map_err(|_| at("parameter is not a number")))
                        .collect::<Result<Vec<_>, _>>()?;
                    let answers = split_list(answers, ";")
                        .map(|a| a.parse::<u32>().map_err(|_| at("answer is not a number")))
                        .collect::<Result<Vec<_>, _>>()?;
                    if !rest.is_empty() && rest.len() < 2 {
                        return Err(at("question condition needs ifFalse and the condition"));
                    }
                    let if_false = match rest.first().map(|s| s.is_empty()) {
                        None | Some(true) => None,
                        Some(false) => Some(rest[0].parse::<u32>().map_err(|_| at("ifFalse is not a number"))?),
                    };
                    let condition = if rest.is_empty() { String::new() } else { rest[1..].join(":") };
                    dialogs.questions.insert(question, Question { params, answers, if_false, condition });
                }
                ('R', [answer, action]) => {
                    let answer: u32 = answer.parse().map_err(|_| at("answer is not a number"))?;
                    let actions = action
                        .split('+')
                        .map(|part| parse_action(part).map_err(|msg| at(&msg)))
                        .collect::<Result<Vec<_>, _>>()?;
                    dialogs.actions.insert(answer, actions);
                }
                _ => return Err(at("unknown record")),
            }
        }
        Ok(dialogs)
    }

    /// Gives the models of [`STAND_IN_DIALOGS`] that have no first question their question, with no answer (spec 41 §26).
    pub fn with_stand_ins(mut self) -> Dialogs {
        for (model, question) in STAND_IN_DIALOGS {
            if let std::collections::btree_map::Entry::Vacant(start) = self.starts.entry(model) {
                start.insert(question);
                self.questions.entry(question).or_insert(Question {
                    params: Vec::new(),
                    answers: Vec::new(),
                    if_false: None,
                    condition: String::new(),
                });
            }
        }
        self
    }

    /// Reads the table of `path`, if one is given (an empty table otherwise).
    pub fn load(path: Option<&Path>) -> Result<Dialogs, String> {
        match path {
            None => Ok(Dialogs::default()),
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
                Dialogs::parse(&text)
            }
        }
    }

    /// True when this NPC model already gives a quest: a reachable answer runs `M`, or a script rule of this NPC has a
    /// `quest:` step. Those models start nothing from `missoes-inicio.txt` (author 20/12/2026, spec 46 §28). A question
    /// the dialog table does not hold is not walked.
    pub fn gives_quest(&self, model: u32) -> bool {
        if self.scripts.starts_quest(model) {
            return true;
        }
        let Some(first) = self.start(model) else {
            return false;
        };
        let mut queue = vec![first];
        let mut seen = Vec::new();
        while let Some(question) = queue.pop() {
            if seen.contains(&question) {
                continue;
            }
            seen.push(question);
            let Some(row) = self.questions.get(&question) else {
                continue;
            };
            if let Some(other) = row.if_false {
                queue.push(other);
            }
            for answer in &row.answers {
                for action in self.actions(*answer) {
                    match action {
                        Action::StartQuest(_) => return true,
                        Action::Ask(next) => queue.push(*next),
                        _ => {}
                    }
                }
            }
        }
        false
    }

    /// The first question of an NPC model, when the model has a dialog whose question is in the table.
    pub fn start(&self, model: u32) -> Option<u32> {
        self.starts.get(&model).copied().filter(|q| self.questions.contains_key(q))
    }

    /// The question with this number.
    pub fn question(&self, question: u32) -> Option<&Question> {
        self.questions.get(&question)
    }

    /// The question to put on screen (spec 41 §4h). This one, when its condition holds for `facts`. Otherwise the
    /// question `ifFalse` names, and so on. A question the table does not have is returned as it is, so a dungeon
    /// keeper stays. None when the chain has no question left, or when it repeats.
    pub fn shown(&self, question: u32, facts: &Facts) -> Option<u32> {
        let mut question = question;
        let mut seen = Vec::new();
        loop {
            if seen.contains(&question) {
                return None;
            }
            let Some(row) = self.questions.get(&question) else {
                return seen.is_empty().then_some(question);
            };
            if conditions::holds(&row.condition, facts) {
                return Some(question);
            }
            seen.push(question);
            question = row.if_false?;
        }
    }

    /// What the answer does, when it has one action (the last one, when it has several). An answer with no line closes
    /// the dialog.
    pub fn action(&self, answer: u32) -> Action {
        self.actions(answer).last().copied().unwrap_or(Action::Close)
    }

    /// All the actions of the answer, in the order they run (spec 46 §6.17). Empty for an answer with no line.
    pub fn actions(&self, answer: u32) -> &[Action] {
        self.actions.get(&answer).map_or(&[], Vec::as_slice)
    }

    /// Number of NPC models with a first question.
    pub fn models(&self) -> usize {
        self.starts.len()
    }

    /// Number of questions in the table.
    pub fn questions(&self) -> usize {
        self.questions.len()
    }
}

/// Reads the action of an answer (spec 46 §6.17). Optional fields may be left out; a field that does not read refuses
/// the whole action.
fn parse_action(text: &str) -> Result<Action, String> {
    let Some(kind) = text.chars().next() else {
        return Err("action is empty".to_owned());
    };
    let args = &text[kind.len_utf8()..];
    let fields: Vec<&str> = args.split(',').collect();
    let id = |field: &str| field.parse::<u32>().map_err(|_| format!("{field:?} is not an id"));
    let amount = |field: &str| field.parse::<i64>().map_err(|_| format!("{field:?} is not a number"));
    match (kind, fields.as_slice()) {
        ('P', [question]) => Ok(Action::Ask(id(question)?)),
        ('F' | 'X', [""]) => Ok(Action::Close),
        ('S', [""]) => Ok(Action::Stable),
        ('C', [""]) => Ok(Action::GuildPanel),
        ('W', [""]) => Ok(Action::Wedding),
        ('D', [""]) => Ok(Action::Divorce),
        ('J', [job]) => Ok(Action::LearnJob { job: id(job)?, success: None, failure: None }),
        ('J', [job, success]) => Ok(Action::LearnJob { job: id(job)?, success: Some(id(success)?), failure: None }),
        ('J', [job, success, failure]) => {
            Ok(Action::LearnJob { job: id(job)?, success: Some(id(success)?), failure: Some(id(failure)?) })
        }
        ('G', [model, quantity]) => {
            let quantity = amount(quantity)?;
            if quantity == 0 {
                return Err("quantity is zero".to_owned());
            }
            Ok(Action::Items { model: id(model)?, quantity })
        }
        ('K', [amount_text]) => Ok(Action::Kamas(amount(amount_text)?)),
        ('T', [map, cell]) => {
            let cell = cell.parse::<i32>().map_err(|_| format!("{cell:?} is not a cell"))?;
            Ok(Action::Teleport { map: id(map)?, cell })
        }
        ('Y', [side]) | ('Y', [side, _]) => {
            let side = side.parse::<u8>().ok().filter(|s| crate::alignment::is_side(*s)).ok_or("side is 1, 2 or 3")?;
            let replace = fields.get(1).is_some_and(|f| *f == "1");
            Ok(Action::Alignment { side, replace })
        }
        ('M', [quest]) => Ok(Action::StartQuest(id(quest)?)),
        ('A', [quest]) => Ok(Action::AdvanceQuest(id(quest)?)),
        _ => Err("action is P<question>, F, X, J<job>[,<success>[,<failure>]], G<item>,<quantity>, K<amount>, \
                  T<map>,<cell>, S, W, D, Y<side>[,<replace>], M<quest> or A<quest>"
            .to_owned()),
    }
}

/// The items of a list separated by `sep`; an empty text is an empty list.
fn split_list<'a>(text: &'a str, sep: &'a str) -> impl Iterator<Item = &'a str> {
    text.split(sep).filter(|item| !item.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Invented numbers: a table for the tests, not the data of the dump.
    const TABLE: &str = "# comment\n\n\
        N7001:9001\n\
        N7002:9100\n\
        Q9001:5,12:9101;9102;9103\n\
        Q9101::9104\n\
        Q9102::\n\
        Q9100::9199\n\
        R9101:P9102\n\
        R9102:X\n\
        R9103:F\n\
        R9104:P9101\n";

    #[test]
    fn the_stand_in_dialog_opens_for_a_model_with_no_question_and_leaves_a_real_one() {
        let d = Dialogs::parse(TABLE).unwrap().with_stand_ins();
        let (model, question) = STAND_IN_DIALOGS[0];
        assert_eq!(d.start(model), Some(question));
        let row = d.question(question).expect("the stand-in question");
        assert!(row.answers.is_empty() && row.condition.is_empty());
        assert_eq!(d.shown(question, &Facts::default()), Some(question));
        // a model that has its own first question keeps it
        let own = Dialogs::parse(&format!("N{model}:9001\nQ9001::\n")).unwrap().with_stand_ins();
        assert_eq!((own.start(model), own.questions()), (Some(9001), 1));
    }

    #[test]
    fn starts_questions_and_actions_are_read() {
        let d = Dialogs::parse(TABLE).unwrap();
        assert_eq!((d.models(), d.questions()), (2, 4));
        assert_eq!(d.start(7001), Some(9001));
        assert_eq!(d.start(7999), None);
        let q = d.question(9001).unwrap();
        assert_eq!(
            (q.params.clone(), q.answers.clone(), q.if_false, q.condition.as_str()),
            (vec!["5".to_owned(), "12".to_owned()], vec![9101, 9102, 9103], None, "")
        );
        assert_eq!(d.question(9102).unwrap().answers, Vec::<u32>::new(), "no answer: only leaving");
        assert_eq!(d.action(9101), Action::Ask(9102));
        assert_eq!(d.action(9102), Action::Close, "complex action closes");
        assert_eq!(d.action(9103), Action::Close);
        assert_eq!(d.action(9999), Action::Close, "answer with no line closes");
    }

    #[test]
    fn model_whose_question_is_not_in_the_table_has_no_dialog() {
        let d = Dialogs::parse("N7003:9555\nQ9001::\n").unwrap();
        assert_eq!(d.start(7003), None);
        assert!(Dialogs::load(None).unwrap().start(7001).is_none());
    }

    #[test]
    fn bad_lines_are_refused_with_their_number() {
        for bad in [
            "X1:2\n",
            "N7001\n",
            "N7001:abc\n",
            "Q9001:a:\n",
            "Q9001::1;x\n",
            "Q9001::1:2\n",
            "Q9001::1:x:PG=1\n",
            "R9101:Z\n",
            "R9101:P\n",
            "R9101:FF\n",
        ] {
            let err = Dialogs::parse(&format!("N7000:9000\n{bad}")).unwrap_err();
            assert!(err.starts_with("dialogs line 2:"), "{bad:?} gave {err}");
        }
    }

    #[test]
    fn new_actions_are_read_and_their_optional_fields_may_be_left_out() {
        // Invented numbers: the actions of spec 46 §6.17.
        let d = Dialogs::parse(
            "R1:J2\nR2:J14,9209\nR3:J14,9209,9210\nR4:G9101,3\nR5:G9101,-2\nR6:K-50\nR7:T1200,300\nR8:F\nR9:X\n\
             R10:M1\nR11:A1\n",
        )
        .unwrap();
        let learn = |job, success, failure| Action::LearnJob { job, success, failure };
        assert_eq!(d.action(1), learn(2, None, None));
        assert_eq!(d.action(2), learn(14, Some(9209), None));
        assert_eq!(d.action(3), learn(14, Some(9209), Some(9210)));
        assert_eq!(d.action(4), Action::Items { model: 9101, quantity: 3 });
        assert_eq!(d.action(5), Action::Items { model: 9101, quantity: -2 });
        assert_eq!(d.action(6), Action::Kamas(-50));
        assert_eq!(d.action(7), Action::Teleport { map: 1200, cell: 300 });
        assert_eq!((d.action(8), d.action(9)), (Action::Close, Action::Close));
        assert_eq!(d.action(10), Action::StartQuest(1));
        assert_eq!(d.action(11), Action::AdvanceQuest(1));
    }

    #[test]
    fn several_actions_of_one_answer_are_read_in_order() {
        let d = Dialogs::parse("R1:M182+P3664\nR2:G7,2+K5+J3\nR3:P9\n").unwrap();
        assert_eq!(d.actions(1), [Action::StartQuest(182), Action::Ask(3664)]);
        assert_eq!(
            d.actions(2),
            [
                Action::Items { model: 7, quantity: 2 },
                Action::Kamas(5),
                Action::LearnJob { job: 3, success: None, failure: None }
            ]
        );
        assert_eq!(d.action(1), Action::Ask(3664), "the last one decides");
        assert_eq!(d.actions(3), [Action::Ask(9)]);
        assert!(d.actions(99).is_empty());
        for bad in ["R1:M1+", "R1:+M1", "R1:M1+Z"] {
            assert!(Dialogs::parse(bad).unwrap_err().starts_with("dialogs line 1:"), "{bad}");
        }
    }

    #[test]
    fn a_question_that_starts_a_quest_is_shown_only_to_who_has_neither_started_nor_finished_it() {
        // Invented numbers, the shape of the original table: 9700 offers the start (`M97`) and needs `QE!=97`; whoever has the
        // quest, open or done, is shown 9701 (the "already done" question). Spec 41 §26, T217.
        let d = Dialogs::parse("N97:9700\nQ9700::9710:9701:QE!=97\nQ9701::\nR9710:M97\n").unwrap();
        let (open, done) =
            (Facts { quests_open: vec![97], ..Facts::default() }, Facts { quests_done: vec![97], ..Facts::default() });
        assert_eq!(d.shown(9700, &Facts::default()), Some(9700));
        assert_eq!(d.shown(9700, &open), Some(9701));
        assert_eq!(d.shown(9700, &done), Some(9701));
        assert_eq!(d.actions(9710), [Action::StartQuest(97)]);
    }

    #[test]
    fn a_question_the_facts_do_not_meet_shows_the_other_one() {
        // Invented numbers. 9400 is for class 1, else 9404; 9404 is for class 8, else 9401. 9500 has no other question.
        // 9600 and 9601 send each other.
        let d = Dialogs::parse(
            "Q9400::9410:9404:PG=1\nQ9404::9414:9401:PG=8\nQ9401::9411\nQ9500::::PG=8\n\
             Q9600:::9601:PG=8\nQ9601:::9600:PG=8\n",
        )
        .unwrap();
        let class = |class| Facts { class, ..Facts::default() };
        assert_eq!(d.shown(9400, &class(1)), Some(9400));
        assert_eq!(d.shown(9400, &class(8)), Some(9404));
        assert_eq!(d.shown(9400, &class(2)), Some(9401));
        assert_eq!(d.shown(9500, &class(8)), Some(9500));
        assert_eq!(d.shown(9500, &class(2)), None, "no other question");
        assert_eq!(d.shown(9600, &class(2)), None, "a cycle is not a question");
        assert_eq!(d.shown(9999, &class(2)), Some(9999), "a question the table does not have stays");
        assert_eq!(d.question(9404).unwrap().condition, "PG=8");
        assert_eq!(d.question(9500).unwrap().if_false, None);
    }

    #[test]
    fn the_priest_actions_are_read() {
        let d = Dialogs::parse("R1:W\nR2:D\n").unwrap();
        assert_eq!((d.action(1), d.action(2)), (Action::Wedding, Action::Divorce));
    }

    #[test]
    fn the_alignment_action_reads_a_side_and_an_optional_replace_flag() {
        let d = Dialogs::parse("R1:Y1\nR2:Y2,0\nR3:Y3,1\n").unwrap();
        assert_eq!(d.action(1), Action::Alignment { side: 1, replace: false });
        assert_eq!(d.action(2), Action::Alignment { side: 2, replace: false });
        assert_eq!(d.action(3), Action::Alignment { side: 3, replace: true });
    }

    #[test]
    fn bad_new_actions_are_refused_with_their_number() {
        for bad in [
            "R1:J",
            "R1:Jx",
            "R1:J-2",
            "R1:J2,9209,9210,9211",
            "R1:J2,x",
            "R1:G9101",
            "R1:G9101,0",
            "R1:Gx,1",
            "R1:K",
            "R1:Kx",
            "R1:T1200",
            "R1:T1200,x",
            "R1:M",
            "R1:Mx",
            "R1:M1,2",
            "R1:A",
            "R1:Ax",
            "R1:A1,2",
            "R1:Y",
            "R1:Y0",
            "R1:Y4",
            "R1:Yx",
            "R1:Y1,0,0",
        ] {
            let err = Dialogs::parse(&format!("N7000:9000\n{bad}\n")).unwrap_err();
            assert!(err.starts_with("dialogs line 2:"), "{bad:?} gave {err}");
        }
    }
}
