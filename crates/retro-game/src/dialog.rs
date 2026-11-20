//! Dialog with an NPC (`ESPECIFICACOES/18-npc-e-dialogo.md`): the question the NPC says, the answers offered, and the
//! bubble that shows them. The texts come from the dialog lang by number; the server only sends numbers.

use crate::resources::Resources;
use crate::scene::{layer, DrawOrder, Drawing, Scene};
use crate::state::GameState;
use crate::texts;
use crate::ui::Widget;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub id: u32,
    /// Values that go into the text (`#1`, `#2`...).
    pub params: Vec<String>,
    pub answers: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialog {
    /// Actor number of the NPC on the map.
    pub npc: i64,
    /// None between the start of the dialog and its first question.
    pub question: Option<Question>,
}

/// Puts the params into a text: `#1` is the first one, `#2` the second...
pub fn fill(text: &str, params: &[String]) -> String {
    let mut out = text.to_owned();
    // from the last one, so `#1` does not eat the start of `#10`
    for (i, p) in params.iter().enumerate().rev() {
        out = out.replace(&format!("#{}", i + 1), p);
    }
    out
}

/// Breaks a text into lines of at most `max` characters, at spaces, keeping its own line breaks.
pub fn wrap(text: &str, max: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split(' ') {
            let fits = current.chars().count() + 1 + word.chars().count() <= max;
            if current.is_empty() {
                current = word.to_owned();
            } else if fits {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::replace(&mut current, word.to_owned()));
            }
        }
        lines.push(current);
    }
    lines
}

/// The bubble: place and sizes. Its box is the one of the dialog template of the original screens (left, under the
/// NPC picture), growing downwards with the text. **To be checked** with the original: line breaks are by character
/// count here, by pixel width there.
pub const LEFT: f32 = 10.0;
pub const TOP: f32 = 132.0;
pub const WIDTH: f32 = 340.0;
pub const TITLE_HEIGHT: f32 = 25.0;
pub const LINE: f32 = 14.0;
pub const MARGIN: f32 = 10.0;
/// Characters per line of the question and of an answer.
pub const QUESTION_CHARS: usize = 56;
pub const ANSWER_CHARS: usize = 52;

pub const FRAME: [u8; 4] = [0, 0, 0, 255];
pub const BORDER: [u8; 4] = [230, 230, 122, 255];
pub const PAPER: [u8; 4] = [255, 255, 206, 255];
pub const INK: [u8; 4] = [0, 0, 0, 255];
pub const ANSWER_INK: [u8; 4] = [153, 51, 0, 255];

/// What was laid out: the click boxes of the answers and of the close mark.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Boxes {
    pub answers: Vec<(u32, Widget)>,
    pub close: Option<Widget>,
    /// The whole bubble (a click on it stays in the dialog).
    pub bubble: Option<Widget>,
}

/// Name of the NPC of the dialog: the actor on the map carries the NPC number, the name is in the NPC lang.
pub fn npc_name(game: &GameState, rec: &Resources, d: &Dialog) -> String {
    game.actors
        .get(&d.npc)
        .and_then(|a| a.name.parse::<u32>().ok())
        .and_then(|n| rec.lang.npcs.npcs.get(&n))
        .map(|n| n.name.clone())
        .unwrap_or_default()
}

/// Draws the bubble of the open dialog and returns its click boxes.
pub fn draw(c: &mut Scene, rec: &mut Resources, game: &GameState) -> Boxes {
    let Some(d) = &game.dialog else { return Boxes::default() };
    let order = |depth| DrawOrder { layer: layer::UI, depth };
    let name = npc_name(game, rec, d);
    let question: Vec<String> = d
        .question
        .as_ref()
        .map(|q| {
            let text = rec.lang.dialogs.questions.get(&q.id).cloned().unwrap_or_else(|| texts::unknown_text(q.id));
            wrap(&fill(&text, &q.params), QUESTION_CHARS)
        })
        .unwrap_or_default();
    let answers: Vec<(u32, Vec<String>)> = d
        .question
        .iter()
        .flat_map(|q| q.answers.iter())
        .map(|a| {
            let text = rec.lang.dialogs.answers.get(a).cloned().unwrap_or_else(|| texts::unknown_text(*a));
            (*a, wrap(&text, ANSWER_CHARS))
        })
        .collect();
    let answer_lines: usize = answers.iter().map(|(_, l)| l.len()).sum();
    let gap = if answers.is_empty() { 0.0 } else { MARGIN };
    let height = TITLE_HEIGHT + MARGIN + question.len() as f32 * LINE + gap + answer_lines as f32 * LINE + MARGIN;
    let rect = |x: f32, y: f32, w: f32, h: f32, color| Drawing::Rect { x, y, width: w, height: h, color };
    c.push(order(200), rect(LEFT, TOP, WIDTH, height, FRAME));
    c.push(order(200), rect(LEFT + 2.0, TOP + 2.0, WIDTH - 4.0, height - 4.0, BORDER));
    c.push(order(200), rect(LEFT + 6.0, TOP + 6.0, WIDTH - 12.0, height - 12.0, PAPER));
    let label = |c: &mut Scene, x: f32, y: f32, t: &str, color, face: &str, size| {
        c.push(
            order(201),
            Drawing::Label {
                rect: (x, y, WIDTH - 2.0 * MARGIN, LINE),
                text: t.to_owned(),
                color,
                align: 0,
                face: face.to_owned(),
                size,
            },
        );
    };
    label(c, LEFT + MARGIN, TOP + 7.0, &name, INK, "Font2", 11);
    let close = Widget { x: LEFT + WIDTH - 22.0, y: TOP + 6.0, w: 16.0, h: 16.0 };
    label(c, close.x + 3.0, close.y, "x", INK, "Font2", 11);
    let mut y = TOP + TITLE_HEIGHT + MARGIN;
    for l in &question {
        label(c, LEFT + MARGIN, y, l, INK, "Font1", 10);
        y += LINE;
    }
    y += gap;
    let mut boxes = Vec::new();
    for (id, lines) in &answers {
        let top = y;
        for (i, l) in lines.iter().enumerate() {
            let mark = if i == 0 { "- " } else { "  " };
            label(c, LEFT + MARGIN, y, &format!("{mark}{l}"), ANSWER_INK, "Font1", 10);
            y += LINE;
        }
        boxes.push((*id, Widget { x: LEFT + MARGIN, y: top, w: WIDTH - 2.0 * MARGIN, h: y - top }));
    }
    Boxes { answers: boxes, close: Some(close), bubble: Some(Widget { x: LEFT, y: TOP, w: WIDTH, h: height }) }
}
