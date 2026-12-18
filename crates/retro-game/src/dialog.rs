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
    let Some(panel) = crate::dialog_panel::DialogPanel::build(game.dialog.as_ref(), name, &rec.lang.dialogs) else {
        return Boxes::default();
    };
    let question =
        wrap(&panel.question, QUESTION_CHARS).into_iter().filter(|_| !panel.question.is_empty()).collect::<Vec<_>>();
    let answers: Vec<(u32, Vec<String>)> = panel.answers.iter().map(|a| (a.id, wrap(&a.text, ANSWER_CHARS))).collect();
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
    label(c, LEFT + MARGIN, TOP + 7.0, &panel.npc_name, INK, "Font2", 11);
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

// ---------------------------------------------------------------- action menu and shop

/// Actions an NPC offers (numbers of the NPC lang).
pub mod action {
    pub const BUY_SELL: u32 = 1;
    pub const EXCHANGE: u32 = 2;
    pub const TALK: u32 = 3;
    pub const SELL: u32 = 5;
    pub const BUY: u32 = 6;
    /// Our own number for "trade", in the menu of another player (the lang numbers are for NPCs).
    pub const PLAYER_TRADE: u32 = 1000;
    pub const PLAYER_FRIEND: u32 = 1001;
    pub const PLAYER_ENEMY: u32 = 1002;
    pub const PLAYER_PARTY: u32 = 1003;
    pub const PLAYER_GUILD: u32 = 1004;
}

/// The guild of the character.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Guild {
    pub name: String,
    pub level: u32,
    /// Experience where the level starts, now, and where the next level starts.
    pub experience: (i64, i64, i64),
    pub members: Vec<retro_protocol::inventory::GuildMember>,
}

/// An invitation to a guild: who invites (number and name) and to which guild.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildInvite {
    pub inviter: i64,
    pub name: String,
    pub guild: String,
}

/// The group of the character.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Party {
    pub leader: Option<i64>,
    pub members: std::collections::BTreeMap<i64, retro_protocol::inventory::PartyMember>,
}

/// A job of the character.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Job {
    pub level: u32,
    /// Experience where the level starts, now, and where the next level starts.
    pub experience: (i64, i64, i64),
    pub skills: Vec<retro_protocol::inventory::JobSkill>,
}

/// A skill in use on an object: where, the action the server numbered it with and when its time is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gathering {
    pub cell: u16,
    pub action: u32,
    pub until_ms: u64,
    /// How long the skill takes in all (what the server said when it started).
    pub duration_ms: u64,
}

/// An open workbench: the skill in use, how many ingredients fit, what was put, the last item made and the result
/// of the last attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Craft {
    pub skill: u32,
    pub slots: u32,
    pub ingredients: Vec<retro_protocol::inventory::TradeItem>,
    pub made: Option<retro_protocol::inventory::TradeItem>,
    pub last: Option<retro_protocol::inventory::CraftResult>,
}

/// The bank of the account: what it holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bank {
    pub items: std::collections::BTreeMap<u32, retro_protocol::inventory::CarriedItem>,
    pub kamas: i64,
}

/// A trade with another player. Before `open` it is only the request, waiting for the answer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trade {
    pub partner: i64,
    pub asked_by_me: bool,
    pub open: bool,
    pub mine: Vec<retro_protocol::inventory::TradeItem>,
    pub theirs: Vec<retro_protocol::inventory::TradeItem>,
    pub my_kamas: i64,
    pub their_kamas: i64,
    pub ready_mine: bool,
    pub ready_theirs: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcMenu {
    pub npc: i64,
    pub cell: i32,
    pub actions: Vec<u32>,
}

/// What a click on an action of the menu asks the server (none: the action is not done yet).
/// What a click on an action of the menu of a player asks, when the action needs the name of the player.
pub fn named_action_request(name: &str, a: u32) -> Option<retro_protocol::ClientMessage> {
    use retro_protocol::ClientMessage as C;
    match a {
        action::PLAYER_FRIEND => Some(C::FriendAdd { enemy: false, name: name.to_owned() }),
        action::PLAYER_ENEMY => Some(C::FriendAdd { enemy: true, name: name.to_owned() }),
        action::PLAYER_PARTY => Some(C::PartyInvite(name.to_owned())),
        action::PLAYER_GUILD => Some(C::GuildInvite(name.to_owned())),
        _ => None,
    }
}

pub fn action_request(npc: i64, a: u32) -> Option<retro_protocol::ClientMessage> {
    use retro_protocol::inventory::EXCHANGE_NPC_SHOP;
    use retro_protocol::ClientMessage as C;
    match a {
        action::TALK => Some(C::DialogStart(npc)),
        action::BUY_SELL | action::SELL | action::BUY => {
            Some(C::ExchangeRequest { kind: EXCHANGE_NPC_SHOP, target: npc })
        }
        action::PLAYER_TRADE => {
            Some(C::ExchangeRequest { kind: retro_protocol::inventory::EXCHANGE_PLAYER, target: npc })
        }
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shop {
    pub npc: i64,
    pub offers: Vec<retro_protocol::inventory::ShopOffer>,
}

pub const MENU_WIDTH: f32 = 150.0;
pub const MENU_ROW: f32 = 16.0;

/// Draws the action menu next to the NPC and returns the click box of each action.
pub fn draw_menu(c: &mut Scene, rec: &Resources, game: &GameState) -> Vec<(u32, Widget)> {
    let (Some(m), Some(map)) = (&game.npc_menu, &game.map) else { return Vec::new() };
    let order = |depth| DrawOrder { layer: layer::UI, depth };
    let (cx, cy) = map.grid.center(m.cell);
    let height = m.actions.len() as f32 * MENU_ROW + 6.0;
    let (x, y) = (cx + 12.0, (cy - 40.0).max(4.0));
    let rect = |x: f32, y: f32, w: f32, h: f32, color| Drawing::Rect { x, y, width: w, height: h, color };
    c.push(order(190), rect(x, y, MENU_WIDTH, height, FRAME));
    c.push(order(190), rect(x + 1.0, y + 1.0, MENU_WIDTH - 2.0, height - 2.0, PAPER));
    let mut boxes = Vec::new();
    for (i, a) in m.actions.iter().enumerate() {
        let w = Widget { x: x + 2.0, y: y + 3.0 + i as f32 * MENU_ROW, w: MENU_WIDTH - 4.0, h: MENU_ROW };
        let name = match *a {
            action::PLAYER_TRADE => texts::TRADE.to_owned(),
            action::PLAYER_FRIEND => texts::ADD_FRIEND.to_owned(),
            action::PLAYER_ENEMY => texts::ADD_ENEMY.to_owned(),
            action::PLAYER_PARTY => texts::INVITE_TO_PARTY.to_owned(),
            action::PLAYER_GUILD => texts::INVITE_TO_GUILD.to_owned(),
            a => rec.lang.npcs.actions.get(&a).cloned().unwrap_or_else(|| texts::unknown_text(a)),
        };
        let done = action_request(m.npc, *a).is_some() || named_action_request("", *a).is_some();
        let color = if done { INK } else { [130, 130, 110, 255] };
        c.push(
            order(191),
            Drawing::Label {
                rect: (w.x + 4.0, w.y, w.w, w.h),
                text: name,
                color,
                align: 0,
                face: "Font1".into(),
                size: 10,
            },
        );
        boxes.push((*a, w));
    }
    boxes
}

/// Draws the menu of the skills of an object next to it and returns the click box of each skill, with the name of the
/// skill from the lang and the one of its job.
pub fn draw_gather_menu(c: &mut Scene, rec: &Resources, game: &GameState) -> Vec<(u32, Widget)> {
    let (Some((cell, skills)), Some(map)) = (&game.gather_menu, &game.map) else { return Vec::new() };
    let order = |depth| DrawOrder { layer: layer::UI, depth };
    let (cx, cy) = map.grid.center(*cell);
    let height = skills.len() as f32 * MENU_ROW + 6.0;
    let (x, y) = (cx + 12.0, (cy - 40.0).max(4.0));
    let rect = |x: f32, y: f32, w: f32, h: f32, color| Drawing::Rect { x, y, width: w, height: h, color };
    c.push(order(190), rect(x, y, MENU_WIDTH, height, FRAME));
    c.push(order(190), rect(x + 1.0, y + 1.0, MENU_WIDTH - 2.0, height - 2.0, PAPER));
    let mut boxes = Vec::new();
    for (i, skill) in skills.iter().enumerate() {
        let w = Widget { x: x + 2.0, y: y + 3.0 + i as f32 * MENU_ROW, w: MENU_WIDTH - 4.0, h: MENU_ROW };
        let name = rec.lang.skills.get(skill).map_or_else(|| texts::unknown_text(*skill), |s| s.name.clone());
        c.push(
            order(191),
            Drawing::Label {
                rect: (w.x + 4.0, w.y, w.w, w.h),
                text: name,
                color: INK,
                align: 0,
                face: "Font1".into(),
                size: 10,
            },
        );
        boxes.push((*skill, w));
    }
    boxes
}

/// The bar over the head of the character while a skill runs on an object: how much of its time went. Nothing when
/// no skill runs.
pub fn draw_gather_bar(c: &mut Scene, game: &GameState) {
    let (Some(g), Some(map), Some(me)) = (&game.gathering, &game.map, game.own_actor()) else { return };
    let panel =
        crate::gather_panel::Waiting { remaining_ms: g.until_ms.saturating_sub(game.now_ms), total_ms: g.duration_ms };
    let (cx, cy) = map.grid.center(me.cell);
    let (w, h) = (36.0, 5.0);
    let (x, y) = (cx - w / 2.0, cy - 58.0);
    let order = |depth| DrawOrder { layer: layer::UI, depth };
    let rect = |x: f32, y: f32, w: f32, h: f32, color| Drawing::Rect { x, y, width: w, height: h, color };
    c.push(order(188), rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, FRAME));
    c.push(order(189), rect(x, y, w * panel.fraction(), h, [120, 180, 70, 255]));
}

// ---------------------------------------------------------------- new level

/// Place of the box of a new level (the middle of the game screen, a bit up). Our own box: the original has its own art.
pub const LEVEL_UP_LEFT: f32 = 201.0;
pub const LEVEL_UP_TOP: f32 = 170.0;
/// Size of the OK button, at the bottom right of the box.
pub const LEVEL_UP_BUTTON: (f32, f32) = (60.0, 18.0);

/// Draws the box of a new level while the game has one, and gives the click box of its OK button.
pub fn draw_level_up(c: &mut Scene, game: &GameState) -> Option<Widget> {
    let level = game.level_up?;
    // the lang text with the level in it, the paragraphs kept; without the lang, a short line
    let text = game
        .notice_texts
        .get("NEW_LEVEL")
        .map(|t| texts::without_tags(&t.replace("%1", &level.to_string())))
        .unwrap_or_else(|| format!("Level {level}."));
    let lines = wrap(&text, QUESTION_CHARS);
    let (button_w, button_h) = LEVEL_UP_BUTTON;
    let height = TITLE_HEIGHT + MARGIN + lines.len() as f32 * LINE + MARGIN + button_h + MARGIN;
    let (left, top) = (LEVEL_UP_LEFT, LEVEL_UP_TOP);
    let order = |depth| DrawOrder { layer: layer::UI, depth };
    let rect = |x: f32, y: f32, w: f32, h: f32, color| Drawing::Rect { x, y, width: w, height: h, color };
    c.push(order(200), rect(left, top, WIDTH, height, FRAME));
    c.push(order(200), rect(left + 2.0, top + 2.0, WIDTH - 4.0, height - 4.0, BORDER));
    c.push(order(200), rect(left + 6.0, top + 6.0, WIDTH - 12.0, height - 12.0, PAPER));
    let label = |c: &mut Scene, x: f32, y: f32, w: f32, t: &str, color, face: &str, size| {
        c.push(
            order(201),
            Drawing::Label { rect: (x, y, w, LINE), text: t.to_owned(), color, align: 0, face: face.to_owned(), size },
        );
    };
    label(c, left + MARGIN, top + 7.0, WIDTH - 2.0 * MARGIN, texts::LEVEL_UP_TITLE, INK, "Font2", 11);
    let mut y = top + TITLE_HEIGHT + MARGIN;
    for l in &lines {
        label(c, left + MARGIN, y, WIDTH - 2.0 * MARGIN, l, INK, "Font1", 10);
        y += LINE;
    }
    let ok =
        Widget { x: left + WIDTH - MARGIN - button_w, y: top + height - MARGIN - button_h, w: button_w, h: button_h };
    c.push(order(201), rect(ok.x, ok.y, ok.w, ok.h, BORDER));
    label(c, ok.x, ok.y + 2.0, ok.w, texts::LEVEL_UP_OK, INK, "Font2", 10);
    Some(ok)
}
