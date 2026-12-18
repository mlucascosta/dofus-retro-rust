//! The account windows that sit before the character list (`Register`, `ChooseNickName` and `Gifts` templates): what the
//! server said and the packets the controls send. A model built from the messages (no pixels); the drawing is the
//! template of the pack. Which control is which is to be confirmed by the author when the templates are drawn.

use crate::texts;
use retro_protocol::ids::CharacterId;
use retro_protocol::server::GiftEntry;
use retro_protocol::{ClientMessage as C, ServerMessage as S};

/// Longest nickname, as the client's own field allows.
pub const NICKNAME_MAX: usize = 29;
/// Shortest password the form accepts.
pub const PASSWORD_MIN: usize = 5;

/// Whether `text` only has letters, digits and `.`, `@`, `-` (what the login accepts for names).
fn plain(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '@' | '-'))
}

/// The nickname window (`AlEr` asks for it, `AlEs` refuses the one sent).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChooseNickName {
    pub text: String,
    /// What the last refusal said, for the window to show; empty when nothing went wrong.
    pub error: String,
    /// The window is open (the login asked for a nickname).
    pub open: bool,
}

impl ChooseNickName {
    /// Types in the field: what does not fit is cut.
    pub fn type_text(&mut self, text: &str) {
        self.text = text.chars().take(NICKNAME_MAX).collect();
        self.error.clear();
    }

    /// The `OK` control: the nickname to send, None (and the error) when it is not one the login would accept; the
    /// login is asked about the rest (a name that is taken).
    pub fn submit(&mut self, account: &str) -> Option<C> {
        if !plain(&self.text) {
            self.error = texts::NICKNAME_INVALID.to_owned();
            return None;
        }
        if self.text.eq_ignore_ascii_case(account) {
            self.error = texts::NICKNAME_IS_ACCOUNT.to_owned();
            return None;
        }
        self.error.clear();
        Some(C::ChooseNickname(self.text.clone()))
    }

    /// What the login answered: `AlEr` opens the window (the one sent was the account name), `AlEs` says it is taken
    /// or not valid, and the nickname the login accepted closes it.
    pub fn message(&mut self, message: &S) {
        match message {
            S::AccountRefused { reason: 'r', .. } => {
                self.open = true;
                if !self.text.is_empty() {
                    self.error = texts::NICKNAME_IS_ACCOUNT.to_owned();
                }
            }
            S::AccountRefused { reason: 's', .. } => {
                self.open = true;
                self.error = texts::NICKNAME_TAKEN.to_owned();
            }
            S::Nickname(_) => {
                self.open = false;
                self.error.clear();
            }
            _ => {}
        }
    }
}

/// The form of a new account (`Register`). The login has no packet to create one: the form only checks what the player
/// typed, so the account is made where the accounts are kept.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Register {
    pub account: String,
    pub password: String,
    pub confirmation: String,
    pub nickname: String,
}

impl Register {
    /// What is wrong with the form, in the order the fields come; None when it can go.
    pub fn problem(&self) -> Option<&'static str> {
        if !plain(&self.account) {
            Some(texts::REGISTER_ACCOUNT_INVALID)
        } else if self.password.chars().count() < PASSWORD_MIN {
            Some(texts::REGISTER_PASSWORD_SHORT)
        } else if self.password != self.confirmation {
            Some(texts::REGISTER_PASSWORD_DIFFERENT)
        } else if !plain(&self.nickname) || self.nickname.chars().count() > NICKNAME_MAX {
            Some(texts::NICKNAME_INVALID)
        } else if self.nickname.eq_ignore_ascii_case(&self.account) {
            Some(texts::NICKNAME_IS_ACCOUNT)
        } else {
            None
        }
    }
}

/// The gifts window (`Ag` fills it; `AG` takes one for a character).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Gifts {
    pub title: String,
    pub text: String,
    pub entries: Vec<GiftEntry>,
    /// The model the player chose in the list.
    pub chosen: Option<u32>,
}

impl Gifts {
    /// The server's answers: the list (a new one replaces the old) and the closing `AG`.
    pub fn message(&mut self, message: &S) {
        match message {
            S::Gifts { first, title, text, gifts } => {
                self.title.clone_from(title);
                self.text.clone_from(text);
                self.entries.clone_from(gifts);
                self.chosen = Some(*first).filter(|m| gifts.iter().any(|g| g.model == *m));
            }
            S::GiftsDone => {
                // an empty list closes the window; a chosen model that is gone is dropped
                if self.chosen.is_some_and(|m| !self.entries.iter().any(|g| g.model == m)) {
                    self.chosen = None;
                }
            }
            _ => {}
        }
    }

    /// The player chooses a gift of the list; false for a model that is not there.
    pub fn choose(&mut self, model: u32) -> bool {
        let there = self.entries.iter().any(|g| g.model == model);
        if there {
            self.chosen = Some(model);
        }
        there
    }

    /// The control that gives the chosen gift to `character`. The gift stays in the list until the server says.
    pub fn take(&self, character: CharacterId) -> Option<C> {
        Some(C::GiftAttribute { model: self.chosen?, character })
    }

    /// The window has nothing to show.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gift(model: u32, quantity: u32) -> GiftEntry {
        GiftEntry { model, quantity, effects: String::new() }
    }

    fn list(first: u32, gifts: Vec<GiftEntry>) -> S {
        S::Gifts { first, title: "T".into(), text: "X".into(), gifts }
    }

    #[test]
    fn the_nickname_window_opens_on_alr_and_sends_a_good_nickname() {
        let mut w = ChooseNickName::default();
        w.message(&S::AccountRefused { reason: 'r', detail: String::new() });
        assert!(w.open && w.error.is_empty());
        w.type_text("Ap elido");
        assert_eq!(w.submit("conta"), None);
        assert_eq!(w.error, texts::NICKNAME_INVALID);
        w.type_text("Apelido-1");
        assert_eq!(w.submit("conta"), Some(C::ChooseNickname("Apelido-1".into())));
        w.message(&S::Nickname("Apelido-1".into()));
        assert!(!w.open);
    }

    #[test]
    fn the_nickname_window_refuses_the_account_name_and_shows_what_the_login_refused() {
        let mut w = ChooseNickName::default();
        w.type_text("CONTA");
        assert_eq!(w.submit("conta"), None);
        assert_eq!(w.error, texts::NICKNAME_IS_ACCOUNT);
        w.type_text("Ocupado");
        w.message(&S::AccountRefused { reason: 's', detail: String::new() });
        assert_eq!(w.error, texts::NICKNAME_TAKEN);
        w.type_text(&"a".repeat(40));
        assert_eq!(w.text.chars().count(), NICKNAME_MAX);
        assert!(w.error.is_empty(), "typing clears the old refusal");
    }

    #[test]
    fn the_register_form_names_the_first_thing_that_is_wrong() {
        let mut r = Register::default();
        assert_eq!(r.problem(), Some(texts::REGISTER_ACCOUNT_INVALID));
        r.account = "conta".into();
        r.password = "1234".into();
        assert_eq!(r.problem(), Some(texts::REGISTER_PASSWORD_SHORT));
        r.password = "12345".into();
        assert_eq!(r.problem(), Some(texts::REGISTER_PASSWORD_DIFFERENT));
        r.confirmation = "12345".into();
        assert_eq!(r.problem(), Some(texts::NICKNAME_INVALID));
        r.nickname = "Conta".into();
        assert_eq!(r.problem(), Some(texts::NICKNAME_IS_ACCOUNT));
        r.nickname = "Apelido".into();
        assert_eq!(r.problem(), None);
    }

    #[test]
    fn the_gifts_window_lists_chooses_and_gives() {
        let mut g = Gifts::default();
        assert!(g.is_empty());
        assert_eq!(g.take(CharacterId(1)), None, "nothing chosen");
        g.message(&list(10, vec![gift(10, 2), gift(11, 1)]));
        assert_eq!((g.title.as_str(), g.entries.len(), g.chosen), ("T", 2, Some(10)));
        assert!(g.choose(11) && !g.choose(99));
        assert_eq!(g.take(CharacterId(3)), Some(C::GiftAttribute { model: 11, character: CharacterId(3) }));
    }

    #[test]
    fn a_new_list_replaces_the_old_one_and_the_chosen_gift_that_left_is_dropped() {
        let mut g = Gifts::default();
        g.message(&list(10, vec![gift(10, 1), gift(11, 1)]));
        g.choose(11);
        g.message(&list(10, vec![gift(10, 1)]));
        g.message(&S::GiftsDone);
        assert_eq!((g.entries.len(), g.chosen), (1, Some(10)), "the first of the new list is chosen");
        g.chosen = Some(77);
        g.message(&S::GiftsDone);
        assert_eq!(g.chosen, None);
    }
}
