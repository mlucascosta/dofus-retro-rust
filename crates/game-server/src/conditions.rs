//! The condition text of an item model (spec 48 §3): a small expression over the character's facts. A text that does not
//! read, or names a fact the server does not keep, is not satisfied.

/// What the conditions ask about the character.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Facts {
    pub level: i64,
    pub kamas: i64,
    pub class: i64,
    pub gender: i64,
    /// Total characteristics (base plus worn objects): strength, vitality, wisdom, chance, agility, intelligence.
    pub total: [i64; 6],
    pub jobs: Vec<u32>,
    /// The level of each job the character knows, as (job, level); a job that is not here has level 0.
    pub job_levels: Vec<(u32, u32)>,
    /// Every model the character has, in the bag or worn.
    pub owned: Vec<u32>,
    /// Quests the character has and has not finished (spec 41 §26).
    pub quests_open: Vec<u32>,
    /// Quests the character has finished.
    pub quests_done: Vec<u32>,
    /// The current step of each quest in progress (not yet validated).
    pub quest_steps: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Name(String),
    Number(i64),
    Eq,
    Ne,
    /// The two-character `==` and `!=` (quest facts take only these).
    Eq2,
    Ne2,
    Lt,
    Gt,
    And,
    Or,
    Open,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Value {
    Number(i64),
    Bool(bool),
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            c if c.is_whitespace() => i += 1,
            '=' if chars.get(i + 1) == Some(&'=') => {
                out.push(Token::Eq2);
                i += 2;
            }
            '!' if chars.get(i + 1) == Some(&'=') => {
                out.push(Token::Ne2);
                i += 2;
            }
            '=' | '~' => {
                out.push(Token::Eq);
                i += 1;
            }
            '!' => {
                out.push(Token::Ne);
                i += 1;
            }
            '<' => {
                out.push(Token::Lt);
                i += 1;
            }
            '>' => {
                out.push(Token::Gt);
                i += 1;
            }
            '&' => {
                out.push(Token::And);
                i += if chars.get(i + 1) == Some(&'&') { 2 } else { 1 };
            }
            '|' => {
                out.push(Token::Or);
                i += if chars.get(i + 1) == Some(&'|') { 2 } else { 1 };
            }
            '(' => {
                out.push(Token::Open);
                i += 1;
            }
            ')' => {
                out.push(Token::Close);
                i += 1;
            }
            c if c.is_ascii_digit() => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                out.push(Token::Number(chars[start..i].iter().collect::<String>().parse().ok()?));
            }
            c if c.is_ascii_alphabetic() => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    i += 1;
                }
                out.push(Token::Name(chars[start..i].iter().collect()));
            }
            _ => return None,
        }
    }
    Some(out)
}

struct Parser<'a> {
    tokens: Vec<Token>,
    at: usize,
    facts: &'a Facts,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn or(&mut self) -> Option<Value> {
        let mut left = self.and()?;
        while self.peek() == Some(&Token::Or) {
            self.at += 1;
            let right = self.and()?;
            left = Value::Bool(truth(left)? | truth(right)?);
        }
        Some(left)
    }

    fn and(&mut self) -> Option<Value> {
        let mut left = self.compare()?;
        while self.peek() == Some(&Token::And) {
            self.at += 1;
            let right = self.compare()?;
            left = Value::Bool(truth(left)? & truth(right)?);
        }
        Some(left)
    }

    fn compare(&mut self) -> Option<Value> {
        let left = self.atom()?;
        let op = match self.peek() {
            Some(t @ (Token::Eq | Token::Ne | Token::Eq2 | Token::Ne2 | Token::Lt | Token::Gt)) => t.clone(),
            _ => return Some(left),
        };
        self.at += 1;
        let right = self.atom()?;
        let (Value::Number(a), Value::Number(b)) = (left, right) else { return None };
        Some(Value::Bool(match op {
            Token::Eq | Token::Eq2 => a == b,
            Token::Ne | Token::Ne2 => a != b,
            Token::Lt => a < b,
            _ => a > b,
        }))
    }

    fn atom(&mut self) -> Option<Value> {
        let token = self.peek()?.clone();
        self.at += 1;
        match token {
            Token::Number(n) => Some(Value::Number(n)),
            Token::Open => {
                let inner = self.or()?;
                (self.peek() == Some(&Token::Close)).then(|| self.at += 1)?;
                Some(inner)
            }
            Token::Name(name) => self.variable(&name),
            _ => None,
        }
    }

    /// The value of a fact. `PO` and `Pj` are asked as `PO=<model>`: the value is the number that follows when the
    /// character has it, else 0 (so `=` is "has" and `!` is "has not").
    fn variable(&mut self, name: &str) -> Option<Value> {
        let f = self.facts;
        let trait_of = |i: usize| Some(Value::Number(f.total[i]));
        match name {
            "PL" => Some(Value::Number(f.level)),
            "PK" => Some(Value::Number(f.kamas)),
            "PG" => Some(Value::Number(f.class)),
            "PS" => Some(Value::Number(f.gender)),
            "PZ" => Some(Value::Number(1)),
            "Ps" | "Pa" | "PP" | "Cs" | "Cv" | "Cw" | "Cc" | "Ca" | "Ci" => Some(Value::Number(0)),
            "CS" => trait_of(0),
            "CV" => trait_of(1),
            "CW" => trait_of(2),
            "CC" => trait_of(3),
            "CA" => trait_of(4),
            "CI" => trait_of(5),
            "Qa" | "QE" | "QT" => {
                // Written `QE==179` or `QT!=179`: the operator is two characters and the table is not a plain negation.
                let eq = match self.peek() {
                    Some(Token::Eq2) => true,
                    Some(Token::Ne2) => false,
                    _ => return None,
                };
                let Some(Token::Number(n)) = self.tokens.get(self.at + 1) else { return None };
                let m = u32::try_from(*n).ok();
                self.at += 2;
                let done = m.is_some_and(|m| f.quests_done.contains(&m));
                let had = done || m.is_some_and(|m| f.quests_open.contains(&m));
                Some(Value::Bool(match (name, had) {
                    // `QE!=n` is "n is neither in progress nor finished": the original table gates a start answer with it
                    // and sends everybody else to the "already done" question (spec 41 §26, T217).
                    ("QE", false) => true,
                    ("QE", true) => eq && done,
                    ("QT", false) => !eq,
                    ("QT", true) => !done,
                    (_, false) => !eq,
                    (_, true) => !done || !eq,
                }))
            }
            "QEt" => {
                // The character is at this step of a quest in progress; only `==` can hold.
                let eq = match self.peek() {
                    Some(Token::Eq2) => true,
                    Some(Token::Ne2) => false,
                    _ => return None,
                };
                let Some(Token::Number(n)) = self.tokens.get(self.at + 1) else { return None };
                self.at += 2;
                Some(Value::Bool(eq && u32::try_from(*n).is_ok_and(|n| f.quest_steps.contains(&n))))
            }
            "PO" | "Pj" => {
                let Some(Token::Eq | Token::Ne | Token::Eq2 | Token::Ne2) = self.peek() else { return None };
                let Some(Token::Number(n)) = self.tokens.get(self.at + 1) else { return None };
                let n = *n;
                let has = u32::try_from(n).is_ok_and(|m| match name {
                    "PO" => f.owned.contains(&m),
                    _ => f.jobs.contains(&m),
                });
                Some(Value::Number(if has { n } else { 0 }))
            }
            "JL" => {
                // Written `JL41>0`: the number after the letters is the job, and the value is its level (0 when unknown).
                let Some(Token::Number(job)) = self.tokens.get(self.at) else { return None };
                let job = u32::try_from(*job).ok()?;
                self.at += 1;
                let level = f.job_levels.iter().find(|(j, _)| *j == job).map_or(0, |(_, level)| *level);
                Some(Value::Number(i64::from(level)))
            }
            _ => None,
        }
    }
}

fn truth(v: Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(b),
        Value::Number(_) => None,
    }
}

/// Whether the character meets the condition text. An empty text always holds.
pub fn holds(text: &str, facts: &Facts) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return true;
    }
    if text.contains("BI") {
        return false;
    }
    if text.contains("Sc") {
        return true;
    }
    if text.contains("Pg") {
        return false;
    }
    let Some(tokens) = tokens(text) else { return false };
    let mut parser = Parser { tokens, at: 0, facts };
    match parser.or() {
        Some(Value::Bool(b)) if parser.at == parser.tokens.len() => b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            level: 60,
            kamas: 1000,
            class: 12,
            gender: 1,
            total: [150, 10, 0, 20, 114, 40],
            jobs: vec![43],
            job_levels: vec![(41, 30)],
            owned: vec![12805],
            quests_open: vec![179],
            quests_done: vec![174],
            quest_steps: vec![745],
        }
    }

    #[test]
    fn comparisons_on_the_facts() {
        let f = facts();
        assert!(holds("", &f));
        assert!(holds("PL>59", &f));
        assert!(!holds("PL>60", &f));
        assert!(holds("PL>59\r\n", &f), "line breaks at the end are ignored");
        assert!(holds("PG=12", &f));
        assert!(holds("PG!11", &f));
        assert!(holds("CA>113", &f));
        assert!(!holds("CI>49", &f));
        assert!(holds("PL<61", &f));
        assert!(holds("PZ=1", &f));
        assert!(holds("PS~1", &f), "~ is the same as =");
    }

    #[test]
    fn and_or_and_parentheses() {
        let f = facts();
        assert!(holds("PL>59&PG=12", &f));
        assert!(!holds("PL>59&PG=11", &f));
        assert!(holds("PG=11|PL>59", &f));
        assert!(holds("PG=11&PL>1|PL>59", &f), "and binds before or");
        assert!(!holds("PG=11&(PL>1|PL>59)", &f));
        assert!(holds("(PG=11|PG=12)&PL>59", &f));
    }

    #[test]
    fn owning_and_jobs() {
        let f = facts();
        assert!(holds("PO=12805", &f));
        assert!(!holds("PO=1", &f));
        assert!(holds("PO!1", &f));
        assert!(holds("Pj=43|Pj=44", &f));
        assert!(!holds("Pj=44", &f));
    }

    #[test]
    fn job_level_is_read_from_the_facts_and_unknown_jobs_are_level_zero() {
        let f = facts();
        assert!(holds("JL41>0", &f));
        assert!(holds("JL41>29", &f));
        assert!(!holds("JL41>30", &f));
        assert!(holds("JL41<31", &f));
        assert!(!holds("JL24>0", &f), "a job the character does not know has level 0");
        assert!(!holds("JL", &f), "the job number is required");
        assert!(!holds("JLx>0", &f), "the job number is required");
        assert!(!holds("JL41>0", &Facts::default()));
    }

    #[test]
    fn quest_state() {
        // 180 never had, 179 in progress, 174 finished; each row is (code, none, in progress, finished) for `==` then `!=`.
        let f = facts();
        let table = [
            ("QE", [true, false, true], [true, false, false]),
            ("QT", [false, true, false], [true, true, false]),
            ("Qa", [false, true, false], [true, true, true]),
        ];
        for (code, eq, ne) in table {
            for (i, quest) in [180, 179, 174].into_iter().enumerate() {
                assert_eq!(holds(&format!("{code}=={quest}"), &f), eq[i], "{code}=={quest}");
                assert_eq!(holds(&format!("{code}!={quest}"), &f), ne[i], "{code}!={quest}");
            }
        }
        assert!(holds("QT!=179&PL>59", &f));
        assert!(!holds("QT=179", &f), "the old one-character form does not read");
        assert!(!holds("QE!179", &f));
    }

    #[test]
    fn a_start_answer_gated_on_not_having_the_quest_is_shown_to_a_character_who_never_had_it() {
        // The original table gates the question that offers a start (`M<quest>`) with `QE!=<quest>` and sends everybody else to
        // the "already done" question: the condition is "neither in progress nor finished".
        let f = facts();
        assert!(holds("QE!=180", &f), "never had it: the start is offered");
        assert!(!holds("QE!=179", &f), "in progress: not offered again");
        assert!(!holds("QE!=174", &f), "finished: not offered again");
        assert!(holds("QE==180", &f), "the equality reading of the trophy drops is unchanged");
    }

    #[test]
    fn two_character_operators_and_doubled_connectives() {
        let f = facts();
        assert!(holds("PG==12", &f));
        assert!(!holds("PG!=12", &f));
        assert!(holds("PL>59&&PG==12", &f));
        assert!(holds("PG==11||PL>59", &f));
        assert!(!holds("PG==11&&(PL>1||PL>59)", &f));
        assert!(holds("PO==12805", &f));
        assert!(holds("PO!=1", &f));
        assert!(holds("QT!=179&&PL>59", &f));
    }

    #[test]
    fn the_step_in_progress() {
        let f = facts();
        assert!(holds("QEt==745", &f));
        assert!(!holds("QEt==746", &f));
        assert!(!holds("QEt!=746", &f), "only == can hold");
        assert!(!holds("QEt!=745", &f));
        assert!(!holds("QEt=745", &f), "the one-character form does not read");
        assert!(holds("QEt==745&&PL>59", &f));
        assert!(!holds("QEt==745&&QEt==746", &f));
    }

    #[test]
    fn the_letter_shortcuts() {
        let f = facts();
        assert!(!holds("BI=non équipable", &f));
        assert!(holds("Sc=997", &f));
        assert!(!holds("Pg=10", &f));
        assert!(!holds("Pg>10,3", &f));
    }

    #[test]
    fn what_does_not_read_or_is_unknown_is_not_satisfied() {
        let f = facts();
        assert!(!holds("PB=86", &f), "subarea is not kept");
        assert!(!holds("PL>", &f));
        assert!(!holds("PL>5 5", &f));
        assert!(!holds("(PL>5", &f));
        assert!(!holds("PL", &f), "a number is not a truth");
        assert!(!holds("PL>5$", &f));
    }
}
