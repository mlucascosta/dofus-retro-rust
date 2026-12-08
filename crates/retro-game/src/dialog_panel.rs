//! The NPC dialog as a model: who speaks, the question and the answers on offer, from the dialog state the client
//! keeps (`dialog::Dialog`, fed by `DC`/`DQ`/`DV`). No pixels: the bubble and the tests read this.

use crate::dialog::{fill, Dialog};
use crate::texts;
use retro_data::typed_lang::Dialogs;
use retro_protocol::ClientMessage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerRow {
    pub id: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogPanel {
    pub npc_name: String,
    /// The question number the answers belong to (None between the start of the dialog and its first question).
    pub question_id: Option<u32>,
    /// The question text with its values in it; empty before the first question.
    pub question: String,
    pub answers: Vec<AnswerRow>,
}

impl DialogPanel {
    /// `None` when no dialog is open. `npc_name` is resolved by the caller (the actor on the map carries the NPC).
    pub fn build(dialog: Option<&Dialog>, npc_name: String, lang: &Dialogs) -> Option<Self> {
        let d = dialog?;
        let text = |t: Option<&String>, id| t.cloned().unwrap_or_else(|| texts::unknown_text(id));
        let question =
            d.question.as_ref().map_or_else(String::new, |q| fill(&text(lang.questions.get(&q.id), q.id), &q.params));
        let answers = d
            .question
            .iter()
            .flat_map(|q| q.answers.iter())
            .map(|a| AnswerRow { id: *a, text: text(lang.answers.get(a), *a) })
            .collect();
        Some(DialogPanel { npc_name, question_id: d.question.as_ref().map(|q| q.id), question, answers })
    }

    /// Choosing the answer in row `index`: the message that tells the server.
    pub fn choose(&self, index: usize) -> Option<ClientMessage> {
        let answer = self.answers.get(index)?.id;
        Some(ClientMessage::DialogAnswer { question: self.question_id?, answer })
    }

    /// Closing the dialog.
    pub fn close() -> ClientMessage {
        ClientMessage::DialogEnd
    }
}
