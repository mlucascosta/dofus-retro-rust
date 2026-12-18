//! What the moderation commands of the console leave behind (spec 51 §7): banned accounts, the characters marked by a
//! command, the blocks of fights, maps and trades, the state and limit of the server, and the countdown to a restart.
//! Everything lives in the memory of the server (the login refusal of a banned account and its record are the work of
//! the login side, S1). The session runs the effects; the clock gives the instants.

use retro_protocol::ids::CharacterId;
use std::collections::{BTreeMap, BTreeSet};

/// The map of the jail and the cells a jailed character is put on (one of them, drawn).
pub const JAIL_MAP: u32 = 666;
pub const JAIL_CELLS: [i32; 4] = [148, 156, 380, 388];

/// The start of the name of a ban row that holds an address (`BANIP`) and not an account.
const IP_ROW: &str = "ip:";

/// A restart announced with this many minutes or fewer blocks the fights at once.
pub const FIGHT_BLOCK_MINUTES: u64 = 15;

/// Seconds between two `.all` of a player without a group.
pub const ALL_PAUSE: u64 = 10;

/// A marker a command turns on and off on a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// `FREEZE`: the character does not walk.
    Frozen,
    /// `NOAGRO`: the character cannot be attacked.
    NoAggro,
    /// `WALKFAST`: instant walking for the staff member.
    WalkFast,
    /// `MPTOTP`: private messages take the staff member to the sender.
    MessageToTeleport,
    /// `.noall`: the character hears nothing of the general channel.
    NoAll,
}

/// A block that all the players feel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    Fights,
    Maps,
    Trades,
}

/// What the restart clock says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restart {
    /// Nothing is due.
    None,
    /// The server closes at this second of the server clock.
    At(u64),
    /// The server closes now.
    Now,
}

#[derive(Debug, Default)]
pub struct Moderation {
    /// Banned accounts and the second the ban ends (`None`: never).
    banned: BTreeMap<String, Option<u64>>,
    /// The addresses banned (`BANIP`, `BANBYIP`): no connection from them is taken.
    ip_bans: BTreeSet<String>,
    marks: BTreeSet<(i64, Mark)>,
    fights_blocked: bool,
    maps_blocked: bool,
    trades_blocked: bool,
    /// The state the console gave the server (`ETATSERVER`); 1 is online.
    state: Option<u8>,
    /// The most players the server takes (`SETMAX`).
    max_players: Option<u32>,
    shutdown_at: Option<u64>,
    exit_now: bool,
    /// The second of the last `.all` of each character (a player waits before the next one).
    last_all: BTreeMap<i64, u64>,
    /// `LOG`: the console records are on.
    log_on: bool,
}

impl Moderation {
    /// Bans `account` for `days` (0: unlimited) counting from `now` (seconds).
    pub fn ban(&mut self, account: &str, days: u64, now: u64) {
        let until = (days != 0).then(|| now + days * 86_400);
        self.banned.insert(account.to_owned(), until);
    }

    /// Lifts the ban of `account`; false when it had none.
    pub fn unban(&mut self, account: &str) -> bool {
        self.banned.remove(account).is_some()
    }

    /// Whether `account` is banned at `now`.
    pub fn is_banned(&self, account: &str, now: u64) -> bool {
        self.banned.get(account).is_some_and(|until| until.is_none_or(|u| u > now))
    }

    /// Bans the address `ip`; false when it was banned already.
    pub fn ban_ip(&mut self, ip: &str) -> bool {
        self.ip_bans.insert(ip.to_owned())
    }

    /// Lifts the ban of the address `ip`; false when it had none.
    pub fn unban_ip(&mut self, ip: &str) -> bool {
        self.ip_bans.remove(ip)
    }

    pub fn is_ip_banned(&self, ip: &str) -> bool {
        self.ip_bans.contains(ip)
    }

    /// The bans as rows (account, second the ban ends) for the store, in the order of the account names; an address
    /// ban is a row whose name is `ip:` and the address.
    pub fn ban_rows(&self) -> Vec<(String, Option<u64>)> {
        let mut rows: Vec<(String, Option<u64>)> = self.banned.iter().map(|(a, u)| (a.clone(), *u)).collect();
        rows.extend(self.ip_bans.iter().map(|ip| (format!("{IP_ROW}{ip}"), None)));
        rows
    }

    /// Takes the bans back from the rows the store kept.
    pub fn with_ban_rows(mut self, rows: &[(String, Option<u64>)]) -> Self {
        self.banned = rows.iter().filter(|(a, _)| !a.starts_with(IP_ROW)).cloned().collect();
        self.ip_bans = rows.iter().filter_map(|(a, _)| a.strip_prefix(IP_ROW)).map(str::to_owned).collect();
        self
    }

    /// Seconds a player without a group still waits before the next `.all`, `None` when it may speak.
    pub fn all_wait(&self, who: CharacterId, now: u64) -> Option<u64> {
        let last = *self.last_all.get(&who.0)?;
        (now < last + ALL_PAUSE).then(|| last + ALL_PAUSE - now)
    }

    /// Notes that the character spoke in the general channel at `now`.
    pub fn spoke_all(&mut self, who: CharacterId, now: u64) {
        self.last_all.insert(who.0, now);
    }

    /// `LOG`: turns the console records on or off; returns the new state.
    pub fn toggle_log(&mut self) -> bool {
        self.log_on = !self.log_on;
        self.log_on
    }

    /// Turns the marker on or off; returns the new state.
    pub fn toggle(&mut self, who: CharacterId, mark: Mark) -> bool {
        if self.marks.remove(&(who.0, mark)) {
            false
        } else {
            self.marks.insert((who.0, mark));
            true
        }
    }

    pub fn has(&self, who: CharacterId, mark: Mark) -> bool {
        self.marks.contains(&(who.0, mark))
    }

    pub fn set_block(&mut self, block: Block, on: bool) {
        match block {
            Block::Fights => self.fights_blocked = on,
            Block::Maps => self.maps_blocked = on,
            Block::Trades => self.trades_blocked = on,
        }
    }

    pub fn blocked(&self, block: Block) -> bool {
        match block {
            Block::Fights => self.fights_blocked,
            Block::Maps => self.maps_blocked,
            Block::Trades => self.trades_blocked,
        }
    }

    pub fn set_state(&mut self, state: u8) {
        self.state = Some(state);
    }

    /// The state of the server: 1 (online) until the console says otherwise.
    pub fn state(&self) -> u8 {
        self.state.unwrap_or(1)
    }

    pub fn set_max_players(&mut self, max: u32) {
        self.max_players = Some(max);
    }

    pub fn max_players(&self) -> Option<u32> {
        self.max_players
    }

    /// Schedules the restart in `minutes` from `now`; false when one is already scheduled.
    pub fn schedule_shutdown(&mut self, minutes: u64, now: u64) -> bool {
        if self.shutdown_at.is_some() {
            return false;
        }
        self.shutdown_at = Some(now + minutes * 60);
        true
    }

    /// Cancels the scheduled restart; false when none was.
    pub fn cancel_shutdown(&mut self) -> bool {
        self.shutdown_at.take().is_some()
    }

    pub fn shutdown_scheduled(&self) -> bool {
        self.shutdown_at.is_some()
    }

    /// The server closes at once (`EXIT`).
    pub fn request_exit(&mut self) {
        self.exit_now = true;
    }

    /// What is due at `now`: the server closes when `EXIT` was said or the countdown ran out.
    pub fn restart_due(&self, now: u64) -> Restart {
        if self.exit_now {
            Restart::Now
        } else if let Some(at) = self.shutdown_at {
            if now >= at {
                Restart::Now
            } else {
                Restart::At(at)
            }
        } else {
            Restart::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ban_lasts_its_days_or_forever_and_can_be_lifted() {
        let mut m = Moderation::default();
        m.ban("a", 2, 100);
        m.ban("b", 0, 100);
        assert!(m.is_banned("a", 100 + 86_399) && !m.is_banned("a", 100 + 2 * 86_400));
        assert!(m.is_banned("b", u64::MAX - 1));
        assert!(m.unban("a") && !m.unban("a") && !m.is_banned("a", 100));
    }

    #[test]
    fn bans_go_to_rows_and_come_back() {
        let mut m = Moderation::default();
        m.ban("a", 2, 100);
        m.ban("b", 0, 100);
        let back = Moderation::default().with_ban_rows(&m.ban_rows());
        assert_eq!(back.ban_rows(), vec![("a".to_owned(), Some(100 + 2 * 86_400)), ("b".to_owned(), None)]);
        assert!(back.is_banned("a", 101) && back.is_banned("b", u64::MAX - 1));
    }

    #[test]
    fn the_general_channel_makes_a_player_wait_and_the_log_toggles() {
        let mut m = Moderation::default();
        let who = CharacterId(7);
        assert_eq!(m.all_wait(who, 5), None);
        m.spoke_all(who, 5);
        assert_eq!(m.all_wait(who, 8), Some(7));
        assert_eq!(m.all_wait(who, 15), None);
        assert!(m.toggle_log() && !m.toggle_log());
    }

    #[test]
    fn marks_toggle_and_the_restart_counts_down() {
        let mut m = Moderation::default();
        assert!(m.toggle(CharacterId(1), Mark::Frozen) && m.has(CharacterId(1), Mark::Frozen));
        assert!(!m.toggle(CharacterId(1), Mark::Frozen) && !m.has(CharacterId(1), Mark::Frozen));
        assert_eq!(m.restart_due(0), Restart::None);
        assert!(m.schedule_shutdown(1, 10) && !m.schedule_shutdown(5, 10));
        assert_eq!(m.restart_due(69), Restart::At(70));
        assert_eq!(m.restart_due(70), Restart::Now);
        assert!(m.cancel_shutdown() && !m.cancel_shutdown());
        m.request_exit();
        assert_eq!(m.restart_due(0), Restart::Now);
    }
}
