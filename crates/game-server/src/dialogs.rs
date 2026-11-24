//! Dialogs with the NPCs: the table the game server reads from outside the repository (`--dialogs FILE`). The generator of
//! the dump (`ferramentas/servidor/the table tool`, outside the repository) writes it. The table has ids only;
//! the texts of the questions and of the answers are in the language pack of the client. One line per record:
//!
//! - `N<model>:<question>`: the first question of the NPC model (the model is the actor's name on the map);
//! - `Q<question>:<params>:<answers>`: the parameters of the question (numbers, comma separated, may be empty) and the
//!   answers it offers (numbers, separated by `;`, may be empty: the player can only leave);
//! - `R<answer>:<action>`: what the answer does. `P<question>` shows another question; `F` closes the dialog; `X` is a
//!   complex action (give an item, teleport, mission) that is not done yet: it closes the dialog too.
//!
//! An answer with no line closes the dialog. Lines starting with `#` and empty lines are skipped; any other line that
//! does not read is refused with its number, as the other tables do.

use std::collections::BTreeMap;
use std::path::Path;

/// What an answer does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Shows this question next.
    Ask(u32),
    /// Closes the dialog (also a complex action, not done yet).
    Close,
}

/// A question: its parameters and the answers it offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub params: Vec<String>,
    pub answers: Vec<u32>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Dialogs {
    starts: BTreeMap<u32, u32>,
    questions: BTreeMap<u32, Question>,
    actions: BTreeMap<u32, Action>,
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
                ('Q', [question, params, answers]) => {
                    let question: u32 = question.parse().map_err(|_| at("question is not a number"))?;
                    let params = split_list(params, ",")
                        .map(|p| p.parse::<i64>().map(|_| p.to_owned()).map_err(|_| at("parameter is not a number")))
                        .collect::<Result<Vec<_>, _>>()?;
                    let answers = split_list(answers, ";")
                        .map(|a| a.parse::<u32>().map_err(|_| at("answer is not a number")))
                        .collect::<Result<Vec<_>, _>>()?;
                    dialogs.questions.insert(question, Question { params, answers });
                }
                ('R', [answer, action]) => {
                    let answer: u32 = answer.parse().map_err(|_| at("answer is not a number"))?;
                    let action = match action.chars().next() {
                        Some('P') => Action::Ask(action[1..].parse().map_err(|_| at("question is not a number"))?),
                        Some('F') | Some('X') if action.len() == 1 => Action::Close,
                        _ => return Err(at("action is P<question>, F or X")),
                    };
                    dialogs.actions.insert(answer, action);
                }
                _ => return Err(at("unknown record")),
            }
        }
        Ok(dialogs)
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

    /// The first question of an NPC model, when the model has a dialog whose question is in the table.
    pub fn start(&self, model: u32) -> Option<u32> {
        self.starts.get(&model).copied().filter(|q| self.questions.contains_key(q))
    }

    /// The question with this number.
    pub fn question(&self, question: u32) -> Option<&Question> {
        self.questions.get(&question)
    }

    /// What the answer does. An answer with no line closes the dialog.
    pub fn action(&self, answer: u32) -> Action {
        self.actions.get(&answer).copied().unwrap_or(Action::Close)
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
    fn starts_questions_and_actions_are_read() {
        let d = Dialogs::parse(TABLE).unwrap();
        assert_eq!((d.models(), d.questions()), (2, 4));
        assert_eq!(d.start(7001), Some(9001));
        assert_eq!(d.start(7999), None);
        let q = d.question(9001).unwrap();
        assert_eq!(
            (q.params.clone(), q.answers.clone()),
            (vec!["5".to_owned(), "12".to_owned()], vec![9101, 9102, 9103])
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
        for bad in
            ["X1:2\n", "N7001\n", "N7001:abc\n", "Q9001:a:\n", "Q9001::1;x\n", "R9101:Z\n", "R9101:P\n", "R9101:FF\n"]
        {
            let err = Dialogs::parse(&format!("N7000:9000\n{bad}")).unwrap_err();
            assert!(err.starts_with("dialogs line 2:"), "{bad:?} gave {err}");
        }
    }
}
