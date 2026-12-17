//! Alignment, honor, dishonor, grades and wings of a character (spec 41 §28). Pure rules: no connection, no packet.
//! The session turns the answers into `ZC`, `As`, `GM`, `GIP` and `Im` messages.

use retro_protocol::map::SheetAlignment;
use store::AlignmentRow;

/// No alignment.
pub const NEUTRAL: u8 = 0;
/// The two cities and the mercenaries.
pub const BONTA: u8 = 1;
pub const BRAKMAR: u8 = 2;
pub const MERCENARY: u8 = 3;

/// The honor a grade starts at: grade `n` is the last entry at or below the honor (grade 1 from 0, grade 10 from 17500).
pub const GRADE_HONOR: [u32; 10] = [0, 500, 1500, 3000, 5000, 7500, 10000, 12500, 15000, 17500];
/// The most honor a character holds.
pub const MAX_HONOR: u32 = 18000;
/// The percent of the honor that turning the wings off costs.
pub const WINGS_LOSS_PERCENT: u32 = 5;

/// Whether `side` is one a character can have.
pub fn is_side(side: u8) -> bool {
    matches!(side, BONTA | BRAKMAR | MERCENARY)
}

/// The grade of a character of `side` with `honor`: 0 for the neutral, else 1 to 10.
pub fn grade_of(side: u8, honor: u32) -> u8 {
    if side == NEUTRAL {
        return 0;
    }
    GRADE_HONOR.iter().filter(|start| honor >= **start).count().clamp(1, 10) as u8
}

/// What a gain or a loss of honor did, for the notices (`Im080` or `Im081` with the amount, `Im082` or `Im083` with the
/// new grade).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HonorChange {
    pub amount: u32,
    pub new_grade: Option<u8>,
}

/// What `GP<kind>` answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WingsAnswer {
    /// A neutral character, or a kind the game does not know: `BN`.
    Refused,
    /// `*`: the honor that turning the wings off would cost (`GIP`).
    Cost(u32),
    /// `+` or `-`: the wings changed, so the map and the sheet are told again.
    Changed,
}

/// Where a character stands in its alignment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Standing {
    pub side: u8,
    pub honor: u32,
    pub dishonor: u32,
    pub wings: bool,
}

impl Standing {
    /// A character that just joined `side`: no honor, no dishonor, the wings out (the game turns them on at once).
    pub fn joined(side: u8) -> Self {
        Standing { side, honor: 0, dishonor: 0, wings: true }
    }

    pub fn is_aligned(&self) -> bool {
        self.side != NEUTRAL
    }

    pub fn grade(&self) -> u8 {
        grade_of(self.side, self.honor)
    }

    /// The grade the others see: none while the wings are off.
    pub fn shown_grade(&self) -> u8 {
        if self.wings {
            self.grade()
        } else {
            0
        }
    }

    /// Whether the others see the dishonor mark.
    pub fn shown_dishonor(&self) -> bool {
        self.wings && self.dishonor > 0
    }

    /// The honor lost when the wings go off.
    pub fn wings_cost(&self) -> u32 {
        self.honor * WINGS_LOSS_PERCENT / 100
    }

    /// Honor won. Nothing for a neutral character; the honor stops at `MAX_HONOR` (the notice still says the amount won).
    pub fn gain_honor(&mut self, amount: u32) -> Option<HonorChange> {
        if !self.is_aligned() {
            return None;
        }
        let before = self.grade();
        self.honor = self.honor.saturating_add(amount).min(MAX_HONOR);
        Some(HonorChange { amount, new_grade: Some(self.grade()).filter(|g| *g != before) })
    }

    /// Honor lost, down to zero at the least. Nothing for a neutral character.
    pub fn lose_honor(&mut self, amount: u32) -> Option<HonorChange> {
        if !self.is_aligned() {
            return None;
        }
        let before = self.grade();
        self.honor = self.honor.saturating_sub(amount);
        Some(HonorChange { amount, new_grade: Some(self.grade()).filter(|g| *g != before) })
    }

    pub fn add_dishonor(&mut self, amount: u32) {
        self.dishonor = self.dishonor.saturating_add(amount);
    }

    pub fn remove_dishonor(&mut self, amount: u32) {
        self.dishonor = self.dishonor.saturating_sub(amount);
    }

    /// `GP*` asks the cost, `GP+` puts the wings out, `GP-` takes them in and pays the cost. A neutral character, and any
    /// other kind, is refused. Wings already in that state change nothing (and cost nothing).
    pub fn toggle_wings(&mut self, kind: char) -> WingsAnswer {
        if !self.is_aligned() {
            return WingsAnswer::Refused;
        }
        match kind {
            '*' => WingsAnswer::Cost(self.wings_cost()),
            '+' => {
                self.wings = true;
                WingsAnswer::Changed
            }
            '-' => {
                if self.wings {
                    self.honor -= self.wings_cost();
                    self.wings = false;
                }
                WingsAnswer::Changed
            }
            _ => WingsAnswer::Refused,
        }
    }

    /// The alignment group of the sheet (`As`).
    pub fn sheet(&self) -> SheetAlignment {
        SheetAlignment {
            side: i64::from(self.side),
            level: i64::from(self.is_aligned()),
            grade: i64::from(self.grade()),
            honor: i64::from(self.honor),
            dishonor: i64::from(self.dishonor),
            wings: self.wings,
        }
    }

    pub fn row(&self) -> AlignmentRow {
        AlignmentRow { side: self.side, honor: self.honor, dishonor: self.dishonor, wings: self.wings }
    }

    pub fn of_row(row: AlignmentRow) -> Self {
        Standing { side: row.side, honor: row.honor, dishonor: row.dishonor, wings: row.wings }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grade_follows_the_honor_thresholds_and_the_neutral_has_none() {
        assert_eq!(grade_of(NEUTRAL, 18000), 0);
        assert_eq!(grade_of(BONTA, 0), 1);
        assert_eq!(grade_of(BONTA, 499), 1);
        assert_eq!(grade_of(BONTA, 500), 2);
        assert_eq!(grade_of(BRAKMAR, 4999), 4);
        assert_eq!(grade_of(BRAKMAR, 5000), 5);
        assert_eq!(grade_of(MERCENARY, 17499), 9);
        assert_eq!(grade_of(MERCENARY, 17500), 10);
        assert_eq!(grade_of(BONTA, MAX_HONOR), 10);
    }

    #[test]
    fn joining_starts_at_grade_one_with_the_wings_out() {
        let s = Standing::joined(BONTA);
        assert_eq!((s.side, s.honor, s.dishonor, s.wings, s.grade()), (1, 0, 0, true, 1));
        assert_eq!(s.sheet().level, 1);
        assert_eq!(Standing::default().sheet().level, 0);
        assert!(is_side(3) && !is_side(0) && !is_side(4));
    }

    #[test]
    fn honor_rises_to_the_ceiling_falls_to_zero_and_tells_the_grade_change() {
        let mut s = Standing::joined(BONTA);
        assert_eq!(s.gain_honor(499), Some(HonorChange { amount: 499, new_grade: None }));
        assert_eq!(s.gain_honor(1), Some(HonorChange { amount: 1, new_grade: Some(2) }));
        assert_eq!(s.gain_honor(100_000), Some(HonorChange { amount: 100_000, new_grade: Some(10) }));
        assert_eq!(s.honor, MAX_HONOR);
        assert_eq!(s.lose_honor(400), Some(HonorChange { amount: 400, new_grade: None }));
        assert_eq!(s.honor, 17_600);
        assert_eq!(s.lose_honor(20_000), Some(HonorChange { amount: 20_000, new_grade: Some(1) }));
        assert_eq!(s.honor, 0);
        assert_eq!(Standing::default().gain_honor(5), None, "the neutral has no honor");
        assert_eq!(Standing::default().lose_honor(5), None);
    }

    #[test]
    fn the_wings_cost_five_percent_of_the_honor_and_only_an_aligned_character_has_them() {
        let mut s = Standing::joined(BRAKMAR);
        s.honor = 2000;
        assert_eq!(s.toggle_wings('*'), WingsAnswer::Cost(100));
        assert_eq!(s.toggle_wings('-'), WingsAnswer::Changed);
        assert_eq!((s.wings, s.honor), (false, 1900));
        assert_eq!(s.toggle_wings('-'), WingsAnswer::Changed);
        assert_eq!(s.honor, 1900, "wings already in cost nothing");
        assert_eq!((s.shown_grade(), s.grade()), (0, 3), "the others see no grade without the wings");
        assert_eq!(s.toggle_wings('+'), WingsAnswer::Changed);
        assert_eq!((s.wings, s.shown_grade()), (true, 3));
        assert_eq!(s.toggle_wings('?'), WingsAnswer::Refused);
        assert_eq!(Standing::default().toggle_wings('+'), WingsAnswer::Refused);
    }

    #[test]
    fn dishonor_shows_only_with_the_wings_and_never_goes_below_zero() {
        let mut s = Standing::joined(BONTA);
        assert!(!s.shown_dishonor());
        s.add_dishonor(2);
        assert!(s.shown_dishonor());
        s.toggle_wings('-');
        assert!(!s.shown_dishonor());
        s.remove_dishonor(5);
        assert_eq!(s.dishonor, 0);
    }

    #[test]
    fn a_standing_goes_to_the_row_and_back() {
        let s = Standing { side: 2, honor: 3100, dishonor: 4, wings: false };
        assert_eq!(Standing::of_row(s.row()), s);
        assert_eq!(s.sheet().grade, 4);
    }
}
