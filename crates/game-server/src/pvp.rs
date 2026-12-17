//! Duels and alignment fights between characters (spec 41 §29): who may ask whom, the asks waiting for an answer, and the
//! honor and dishonor a fight of alignment gives or takes. Pure rules: no connection, no packet.

use crate::alignment::NEUTRAL;
use retro_protocol::ServerMessage;

/// `GA;900;<asker>;<asked>`: a duel is asked (the whole map hears it).
pub fn duel_asked(asker: i64, asked: i64) -> ServerMessage {
    game_action(900, asker, asked)
}

/// `GA;901;<asker>;<asked>`: the duel is accepted and its fight begins.
pub fn duel_accepted(asker: i64, asked: i64) -> ServerMessage {
    game_action(901, asker, asked)
}

/// `GA;902;<first>;<second>`: the duel is refused or cancelled.
pub fn duel_cancelled(first: i64, second: i64) -> ServerMessage {
    game_action(902, first, second)
}

/// `GA;906;<attacker>;<target>`: an attack between sides begins (the whole map hears it).
pub fn aggression_started(attacker: i64, target: i64) -> ServerMessage {
    game_action(906, attacker, target)
}

/// `GA;903;<character>;<why>`: the duel cannot be asked: `o` when the asker is busy, `z` when the asked is.
pub fn duel_refused(character: i64, why: char) -> ServerMessage {
    ServerMessage::GameAction { action: None, kind: 903, fields: vec![character.to_string(), why.to_string()] }
}

fn game_action(kind: i32, first: i64, second: i64) -> ServerMessage {
    ServerMessage::GameAction { action: None, kind, fields: vec![first.to_string(), second.to_string()] }
}

/// The two kinds of fight between characters; their numbers are the fight kinds of the game (`GJK`, `GE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PvpKind {
    /// A duel: accepted by both, nothing is won or lost.
    Challenge,
    /// An attack between sides: honor, dishonor and energy.
    Aggression,
}

impl PvpKind {
    /// The fight kind the packets carry.
    pub fn number(self) -> i32 {
        match self {
            PvpKind::Challenge => 0,
            PvpKind::Aggression => 1,
        }
    }
}

/// Whether a character of `attacker` may attack one of `target`: the sides must differ (a neutral may attack a side and a
/// side a neutral, as the game lets them; two of the same side, or two neutrals, may not).
pub fn may_aggress(attacker: u8, target: u8) -> bool {
    attacker != target
}

/// Whether the attacker is dishonored by the attack: it attacked a neutral character (`Im084;1`).
pub fn dishonors(target: u8) -> bool {
    target == NEUTRAL
}

/// A fighter of an alignment fight as the honor counts see it: its level and its grade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combatant {
    pub level: u32,
    pub grade: u8,
}

/// Rounds as the reference does: halves go up (also the negative ones: -163.5 is -163).
fn round_half_up(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

/// The honor a fighter of `winners` (when `wins`) or of `losers` (otherwise) gets or loses, `me` being its own grade (the
/// loser's formula counts it). `factor` is the honor rate times the conquest factor of the fighter. A loser's answer is
/// negative. Integer divisions as the game's: the average level and grade are whole numbers.
pub fn honor_change(winners: &[Combatant], losers: &[Combatant], me: Combatant, wins: bool, factor: f64) -> i32 {
    let average = |side: &[Combatant], of: fn(&Combatant) -> i64| -> i64 {
        if side.is_empty() {
            0
        } else {
            side.iter().map(of).sum::<i64>() / side.len() as i64
        }
    };
    let level = |c: &Combatant| i64::from(c.level);
    let grade = |c: &Combatant| i64::from(c.grade);
    let (won_level, lost_level) = (average(winners, level), average(losers, level));
    let (won_count, lost_count) = (winners.len() as i64, losers.len() as i64);
    let (won_total, lost_total) = (won_level * won_count, lost_level * lost_count);
    // a winning side more than 20 levels above the other takes nothing, and the loser loses nothing
    if won_level > lost_level + 20 {
        return 0;
    }
    let mut diff_levels = won_level - lost_level;
    if wins {
        if won_total - lost_total > 20 * won_count {
            return 0;
        }
        if won_level < lost_level - 20 {
            diff_levels = -20;
        }
        let diff_grades = average(winners, grade) - average(losers, grade);
        return round_half_up(
            100.0 * factor - diff_levels as f64 + (3 * -diff_grades) as f64 + (15 * lost_count) as f64,
        );
    }
    if won_total - lost_total > 20 * lost_count {
        return 0;
    }
    let mut diff_grades = i64::from(me.grade) - average(winners, grade);
    if diff_levels <= 0 {
        diff_levels = 1;
    }
    if diff_grades <= 0 {
        diff_grades = 1;
    }
    let multiplier = match me.grade {
        3 => 1.5,
        4 => 2.0,
        5 => 2.5,
        6 => 3.0,
        7 => 4.0,
        8 => 6.0,
        9 => 8.0,
        10 => 12.0,
        _ => 1.0,
    };
    round_half_up(
        (-100.0 * factor - diff_levels as f64 - (3 * diff_grades) as f64 - (5 * won_count) as f64) * multiplier,
    )
}

/// The duels asked and not answered yet: who asked whom. A character is in one at most (as asker or as asked).
#[derive(Debug, Default)]
pub struct Duels {
    asks: Vec<(i64, i64)>,
}

/// What asking a duel did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Started,
    /// The asker is busy with another duel (`GA;903;<id>;o`).
    AskerBusy,
    /// The asked is busy with another duel (`GA;903;<id>;z`).
    TargetBusy,
}

impl Duels {
    /// Whether `id` has a duel waiting, as asker or as asked.
    pub fn busy(&self, id: i64) -> bool {
        self.asks.iter().any(|&(a, b)| a == id || b == id)
    }

    /// `from` asks `to`. Refused while either is in a duel waiting.
    pub fn ask(&mut self, from: i64, to: i64) -> Asked {
        if from == to || self.busy(from) {
            return Asked::AskerBusy;
        }
        if self.busy(to) {
            return Asked::TargetBusy;
        }
        self.asks.push((from, to));
        Asked::Started
    }

    /// `by` accepts the duel `from` asked of it: the ask is taken off and true is answered. False when there is none.
    pub fn accept(&mut self, by: i64, from: i64) -> bool {
        match self.asks.iter().position(|&ask| ask == (from, by)) {
            Some(i) => {
                self.asks.remove(i);
                true
            }
            None => false,
        }
    }

    /// The duel of `id` ends (refused by the asked, cancelled by the asker, or lost with a map change or a disconnection):
    /// answers the other character of it, None when `id` had none.
    pub fn cancel(&mut self, id: i64) -> Option<i64> {
        let i = self.asks.iter().position(|&(a, b)| a == id || b == id)?;
        let (a, b) = self.asks.remove(i);
        Some(if a == id { b } else { a })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(level: u32, grade: u8) -> Combatant {
        Combatant { level, grade }
    }

    #[test]
    fn only_two_different_sides_may_fight_and_a_neutral_target_dishonors() {
        assert!(may_aggress(1, 2));
        assert!(may_aggress(0, 1), "a neutral may attack a side");
        assert!(may_aggress(2, 0), "a side may attack a neutral");
        assert!(!may_aggress(1, 1));
        assert!(!may_aggress(0, 0));
        assert!(dishonors(0));
        assert!(!dishonors(2));
    }

    #[test]
    fn a_winner_of_equal_level_and_grade_takes_a_hundred_and_fifteen_for_the_foe() {
        let (w, l) = ([c(50, 3)], [c(50, 3)]);
        assert_eq!(honor_change(&w, &l, w[0], true, 1.0), 115);
        assert_eq!(honor_change(&w, &l, w[0], true, 1.1), 125, "the factor scales the hundred");
    }

    #[test]
    fn a_winner_more_than_twenty_levels_above_takes_nothing() {
        assert_eq!(honor_change(&[c(80, 3)], &[c(50, 3)], c(80, 3), true, 1.0), 0);
        assert_eq!(
            honor_change(&[c(70, 3)], &[c(50, 3)], c(70, 3), true, 1.0),
            100 - 20 + 15,
            "twenty is still allowed"
        );
    }

    #[test]
    fn a_winner_far_below_counts_the_gap_as_twenty() {
        assert_eq!(honor_change(&[c(20, 3)], &[c(50, 3)], c(20, 3), true, 1.0), 100 + 20 + 15);
    }

    #[test]
    fn the_grades_and_the_number_of_foes_move_the_winner_take() {
        // grade gap of 2 above: three less for each; two foes: fifteen more for each
        assert_eq!(honor_change(&[c(50, 5)], &[c(50, 3)], c(50, 5), true, 1.0), 100 - 6 + 15);
        assert_eq!(honor_change(&[c(50, 3)], &[c(50, 3), c(50, 3)], c(50, 3), true, 1.0), 100 + 30);
    }

    #[test]
    fn a_loser_loses_a_hundred_plus_the_gaps_times_its_grade_multiplier() {
        // equal levels and grades: the gaps count as one, five for the winner: -(100 + 1 + 3 + 5) * 1.5 at grade 3
        let (w, l) = ([c(50, 3)], [c(50, 3)]);
        assert_eq!(honor_change(&w, &l, l[0], false, 1.0), -163, "-163.5 rounds up to -163");
        let low = [c(50, 2)];
        assert_eq!(honor_change(&[c(50, 2)], &low, low[0], false, 1.0), -109, "grade 2 has no multiplier");
    }

    #[test]
    fn a_loser_far_stronger_than_the_winner_or_far_weaker_loses_nothing_by_the_level_rules() {
        // the winner more than 20 levels above: nothing is lost
        assert_eq!(honor_change(&[c(80, 2)], &[c(50, 2)], c(50, 2), false, 1.0), 0);
        // the winners' total more than 20 per loser above the losers': nothing is lost
        assert_eq!(honor_change(&[c(70, 2)], &[c(49, 2)], c(49, 2), false, 1.0), 0);
        assert_ne!(honor_change(&[c(69, 2)], &[c(49, 2)], c(49, 2), false, 1.0), 0);
    }

    #[test]
    fn the_multiplier_of_a_loser_grows_with_its_grade() {
        let base = honor_change(&[c(50, 1)], &[c(50, 1)], c(50, 1), false, 1.0);
        let at = |grade: u8| honor_change(&[c(50, 1)], &[c(50, grade)], c(50, grade), false, 1.0);
        assert!(at(5) < at(4) && at(4) < at(3) && at(3) < base, "{base} {} {} {}", at(3), at(4), at(5));
        assert_eq!(at(10), -1596, "(100 + 1 + 3 * 9 + 5) * 12");
    }

    #[test]
    fn a_duel_asked_is_answered_by_the_asked_only_and_a_busy_character_refuses() {
        let mut duels = Duels::default();
        assert_eq!(duels.ask(1, 2), Asked::Started);
        assert!(duels.busy(1) && duels.busy(2));
        assert_eq!(duels.ask(1, 3), Asked::AskerBusy, "the asker waits for its duel");
        assert_eq!(duels.ask(3, 2), Asked::TargetBusy, "the asked has one");
        assert!(!duels.accept(1, 2), "the asker does not accept its own ask");
        assert!(duels.accept(2, 1));
        assert!(!duels.busy(1) && !duels.busy(2), "an accepted duel is no ask any more");
    }

    #[test]
    fn a_duel_cancelled_by_either_one_frees_both_and_names_the_other() {
        let mut duels = Duels::default();
        duels.ask(1, 2);
        assert_eq!(duels.cancel(2), Some(1), "the asked refuses");
        assert_eq!(duels.cancel(2), None);
        duels.ask(1, 2);
        assert_eq!(duels.cancel(1), Some(2), "the asker cancels");
        assert_eq!(duels.ask(1, 1), Asked::AskerBusy, "nobody asks itself");
    }
}
