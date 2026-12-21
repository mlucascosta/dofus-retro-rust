//! Frame animation, with events (sound, end, stop, remove) fired once when the frame is reached, and the choice of the
//! animation by direction. Specification: `ESPECIFICACOES/13-cena-e-desenho.md`.

use retro_data::sheet::{Event, FrameSheet, SheetAnimation};

/// Protocol direction (0 to 7) → animation letter on the sheet and whether it flips. Sheets have five directions
/// (`S R L F B`); the other three come from flipping. **To be checked with the original client open** (open item
/// in `05-figura.md`): this is the only place of this rule.
/// Frame rate of every clip timeline: a movie loaded by the program plays at the rate of the root movie (the preloader,
/// 60 frames a second), whatever rate its own file declares (spec 13).
pub const PLAYER_FRAME_RATE: f64 = 60.0;

pub const SHEET_DIRECTION: [(&str, bool); 8] =
    [("R", false), ("F", false), ("S", false), ("F", true), ("R", true), ("B", true), ("L", false), ("B", false)];

/// Animation name for the action (`static`, `walk`, `run`...) and direction, with the flip; looks it up on the sheet
/// and falls back (the same letter flipped from the opposite side, then `S`, then the first one of the action).
pub fn select(sheet: &FrameSheet, action: &str, direction: u8, suffix: &str) -> Option<(usize, bool)> {
    let (letter, flip) = SHEET_DIRECTION[usize::from(direction % 8)];
    let find_sheet = |l: &str| sheet.animations.iter().position(|a| a.name == format!("{action}{l}{suffix}"));
    if let Some(i) = find_sheet(letter) {
        return Some((i, flip));
    }
    // the opposite direction flipped (e.g. R is missing, use L flipped)
    let opposite = SHEET_DIRECTION[usize::from((8 - direction % 8) % 8)];
    if let Some(i) = find_sheet(opposite.0) {
        return Some((i, !opposite.1));
    }
    find_sheet("S").map(|i| (i, false)).or_else(|| {
        sheet.animations.iter().position(|a| a.action == action && a.name.ends_with(suffix)).map(|i| (i, flip))
    })
}

/// Event an animation fired while advancing.
#[derive(Debug, Clone, PartialEq)]
pub enum Trigger {
    /// Sound by sound index id (or only the name, when the converter did not find the id).
    Sound {
        name: String,
        sound: Option<String>,
    },
    /// The animation reported it has finished (`fim` event), or reached the last frame without looping.
    End,
    Stop,
    Remove,
}

/// State of a running animation. The frame comes from time (milliseconds), not from how many frames were drawn: the
/// result does not depend on the window pace.
#[derive(Debug, Clone, PartialEq)]
pub struct Animator {
    pub start_ms: u64,
    pub looped: bool,
    /// Frame where the animation starts (map graphics with a random start).
    pub offset: usize,
    /// Stopped on a frame (`parar` event).
    pub stopped_at: Option<usize>,
    /// How many frames were visited since the start (fire each event once per loop).
    visited: u64,
    finished: bool,
}

impl Animator {
    pub fn new(start_ms: u64, looped: bool) -> Self {
        Animator { start_ms, looped, offset: 0, stopped_at: None, visited: 0, finished: false }
    }

    fn passed(&self, now_ms: u64, fps: f64) -> u64 {
        let fps = if fps > 0.0 { fps } else { 12.0 };
        (now_ms.saturating_sub(self.start_ms) as f64 * fps / 1000.0) as u64
    }

    /// Frame to draw now.
    pub fn frame(&self, anim: &SheetAnimation, fps: f64, now_ms: u64) -> usize {
        let n = anim.frames.len().max(1) as u64;
        if let Some(q) = self.stopped_at {
            return q.min(n as usize - 1);
        }
        let p = self.passed(now_ms, fps) + self.offset as u64;
        if self.looped {
            (p % n) as usize
        } else {
            p.min(n - 1) as usize
        }
    }

    /// Advances to `now_ms` and returns the events of the frames reached since the last call (frame 0 counts on the
    /// first call).
    pub fn advance(&mut self, anim: &SheetAnimation, fps: f64, now_ms: u64) -> Vec<Trigger> {
        let mut out = Vec::new();
        if self.stopped_at.is_some() || self.finished {
            return out;
        }
        let n = anim.frames.len().max(1) as u64;
        let target = self.passed(now_ms, fps) + 1; // frames reached, counting the current one
        let target = if self.looped { target } else { target.min(n) };
        while self.visited < target {
            let q = ((self.visited + self.offset as u64) % n) as usize;
            self.visited += 1;
            for e in anim.events.iter().filter(|e| e.frame == q) {
                match &e.event {
                    Event::Sound { name, sound } => {
                        out.push(Trigger::Sound { name: name.clone(), sound: sound.clone() })
                    }
                    Event::End => out.push(Trigger::End),
                    Event::Stop => {
                        self.stopped_at = Some(q);
                        out.push(Trigger::Stop);
                        return out;
                    }
                    Event::Remove => out.push(Trigger::Remove),
                }
            }
            if !self.looped && self.visited >= n {
                self.finished = true;
                if !out.contains(&Trigger::End) {
                    out.push(Trigger::End);
                }
                break;
            }
        }
        out
    }
}

/// Random start frame of a graphic with a random start: depends only on the cell, the number and the seed (the same
/// map draws the same way on every run with the same seed).
pub fn random_frame(seed: u64, cell: usize, number: u32, frames: usize) -> usize {
    let mut x = seed ^ ((cell as u64) << 20) ^ u64::from(number);
    x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    (x % frames.max(1) as u64) as usize
}
