//! The chat rules that need no socket (S5b, spec 41 §4f): which channels a character listens to, how often it may
//! speak in each, silence of an account or of a map, and the away and invisible states. The handlers that speak are in
//! `session::chat`; this module only holds the state and the numbers, so it is tested with plain calls.

use retro_protocol::ids::CharacterId;
use std::collections::{HashMap, HashSet};

/// The nine channels, by the symbol the client sends after `BM` and the server puts after `cMK`.
pub const MAP: char = '*';
pub const TEAM: char = '#';
pub const GROUP: char = '$';
pub const GUILD: char = '%';
pub const ALIGNMENT: char = '!';
pub const RECRUITMENT: char = '?';
pub const TRADE: char = ':';
pub const NEWBIES: char = '^';
pub const ADMIN: char = '@';

/// The channels a new character listens to (the information, map, team, group, private, guild, recruitment,
/// alignment and trade channels); the newbies channel is always sent to the client, and the admin channel to staff.
pub const DEFAULT_CHANNELS: &str = "i*#$p%?!:";

/// The area of the newbies channel: its message reaches the characters whose map is in it.
pub const NEWBIES_AREA: i32 = 45;

/// The area of a map, or -1 when it is not known. Stand-in: the data pack has no area table, so only the maps of the
/// starting island (ids 10250 to 10370) are told, as area 45.
pub fn area_of(map: u32) -> i32 {
    if (10250..=10370).contains(&map) {
        NEWBIES_AREA
    } else {
        -1
    }
}

/// The least time (ms) between two messages of the same character in a channel; 0 for a channel without a limit.
pub fn gap_ms(channel: char) -> u64 {
    match channel {
        MAP => 500,
        NEWBIES | ALIGNMENT => 30_000,
        RECRUITMENT => 40_000,
        TRADE => 50_000,
        _ => 0,
    }
}

/// The level a character needs to speak to everyone (trade and recruitment channels).
pub const MIN_LEVEL_FOR_ALL: u32 = 6;

/// What the chat remembers about the characters in the game and their accounts.
#[derive(Debug, Default)]
pub struct Chat {
    channels: HashMap<CharacterId, String>,
    last_spoke: HashMap<(CharacterId, char), u64>,
    away: HashSet<CharacterId>,
    invisible: HashSet<CharacterId>,
    /// Seconds of the server clock until which an account is silenced.
    silenced: HashMap<String, u64>,
    quiet_maps: HashSet<u32>,
}

impl Chat {
    /// The channels the characters turned on or off, for the store (a character that never changed them has no row).
    pub fn rows(&self) -> Vec<store::settings::ChannelsRow> {
        let mut rows: Vec<store::settings::ChannelsRow> = self
            .channels
            .iter()
            .map(|(who, channels)| store::settings::ChannelsRow { character: who.0, channels: channels.clone() })
            .collect();
        rows.sort_by_key(|r| r.character);
        rows
    }

    /// Takes the channels back from the rows the store kept.
    pub fn with_rows(mut self, rows: &[store::settings::ChannelsRow]) -> Self {
        for r in rows {
            self.channels.insert(CharacterId(r.character), r.channels.clone());
        }
        self
    }

    /// The channels the character listens to, in the order they were turned on.
    pub fn channels(&self, who: CharacterId) -> &str {
        self.channels.get(&who).map_or(DEFAULT_CHANNELS, String::as_str)
    }

    /// The list the client gets when the character enters: the channels, the newbies channel, and the admin one for
    /// staff.
    pub fn entry_list(&self, who: CharacterId, staff: bool) -> String {
        format!("{}{NEWBIES}{}", self.channels(who), if staff { ADMIN.to_string() } else { String::new() })
    }

    pub fn listens(&self, who: CharacterId, channel: char) -> bool {
        self.channels(who).contains(channel)
    }

    /// Turns a channel on. False (and no answer owed) when it was on already.
    pub fn subscribe(&mut self, who: CharacterId, channel: char) -> bool {
        if self.listens(who, channel) {
            return false;
        }
        let mut list = self.channels(who).to_owned();
        list.push(channel);
        self.channels.insert(who, list);
        true
    }

    /// Turns a channel off (the answer is owed even when it was off).
    pub fn unsubscribe(&mut self, who: CharacterId, channel: char) {
        let list = self.channels(who).replace(channel, "");
        self.channels.insert(who, list);
    }

    /// The seconds the character must still wait to speak in `channel` (`Im0115` shows it): None when it may speak. The
    /// wait counts the whole seconds left plus one, as the game shows it. `exempt` skips the limit (staff on the trade
    /// and recruitment channels).
    pub fn wait(&self, who: CharacterId, channel: char, now_ms: u64, exempt: bool) -> Option<u64> {
        let gap = gap_ms(channel);
        let since = now_ms.saturating_sub(*self.last_spoke.get(&(who, channel))?);
        (!exempt && since < gap).then(|| (gap - since) / 1000 + 1)
    }

    /// Notes that the character spoke in `channel` at `now_ms`.
    pub fn spoke(&mut self, who: CharacterId, channel: char, now_ms: u64) {
        self.last_spoke.insert((who, channel), now_ms);
    }

    /// Silences an account until `until` (seconds of the server clock).
    pub fn silence(&mut self, account: &str, until: u64) {
        self.silenced.insert(account.to_owned(), until);
    }

    /// Lifts the silence of an account; false when it had none.
    pub fn unsilence(&mut self, account: &str) -> bool {
        self.silenced.remove(account).is_some()
    }

    /// The whole minutes of silence the account still has at `now` (seconds), None when it may speak.
    pub fn silenced_minutes(&self, account: &str, now: u64) -> Option<u64> {
        let until = *self.silenced.get(account)?;
        (until > now).then(|| (until - now) / 60)
    }

    /// Silences or frees a map: only staff speak in a silenced map.
    pub fn silence_map(&mut self, map: u32, on: bool) {
        if on {
            self.quiet_maps.insert(map);
        } else {
            self.quiet_maps.remove(&map);
        }
    }

    pub fn map_is_silenced(&self, map: u32) -> bool {
        self.quiet_maps.contains(&map)
    }

    /// Toggles the away state; the new state.
    pub fn toggle_away(&mut self, who: CharacterId) -> bool {
        !self.away.remove(&who) && self.away.insert(who)
    }

    /// Toggles the invisible state; the new state.
    pub fn toggle_invisible(&mut self, who: CharacterId) -> bool {
        !self.invisible.remove(&who) && self.invisible.insert(who)
    }

    pub fn is_invisible(&self, who: CharacterId) -> bool {
        self.invisible.contains(&who)
    }

    /// Whether a private message may reach the character: not away, and not invisible unless the sender is its friend.
    pub fn is_available(&self, who: CharacterId, sender_is_friend: bool) -> bool {
        !self.away.contains(&who) && (!self.invisible.contains(&who) || sender_is_friend)
    }

    /// Forgets what is only for one stay in the game (states and limits), not the channels nor the silence.
    pub fn forget(&mut self, who: CharacterId) {
        self.away.remove(&who);
        self.invisible.remove(&who);
        self.last_spoke.retain(|(c, _), _| *c != who);
    }
}

/// Year, month (from 0) and day of the month of a moment in milliseconds since the epoch (UTC), as `BD` carries them.
pub fn civil_date(ms: u64) -> (u32, u32, u32) {
    let days = (ms / 86_400_000) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as u32;
    (year, month - 1, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: CharacterId = CharacterId(1);

    #[test]
    fn a_new_character_listens_to_the_default_channels_and_the_list_adds_newbies_and_admin() {
        let mut chat = Chat::default();
        assert_eq!(chat.channels(A), DEFAULT_CHANNELS);
        assert_eq!(chat.entry_list(A, false), "i*#$p%?!:^");
        assert_eq!(chat.entry_list(A, true), "i*#$p%?!:^@");
        assert!(chat.listens(A, ':'));
        chat.unsubscribe(A, ':');
        assert!(!chat.listens(A, ':'));
        assert!(chat.subscribe(A, ':'), "turned on again");
        assert!(!chat.subscribe(A, ':'), "on already: no answer owed");
        assert!(chat.channels(A).ends_with(':'));
    }

    #[test]
    fn the_wait_is_the_whole_seconds_left_plus_one_and_each_channel_has_its_own_gap() {
        let mut chat = Chat::default();
        assert_eq!(chat.wait(A, MAP, 1_000, false), None, "first message");
        chat.spoke(A, MAP, 1_000);
        assert_eq!(chat.wait(A, MAP, 1_300, false), Some(1), "map: 500 ms gap");
        assert_eq!(chat.wait(A, MAP, 1_500, false), None);
        chat.spoke(A, TRADE, 0);
        assert_eq!(chat.wait(A, TRADE, 10_000, false), Some(41), "trade: 50 s gap, 40 s left");
        assert_eq!(chat.wait(A, TRADE, 10_000, true), None, "staff are not limited");
        chat.spoke(A, RECRUITMENT, 0);
        assert_eq!(chat.wait(A, RECRUITMENT, 39_999, false), Some(1));
        assert_eq!(chat.wait(A, RECRUITMENT, 40_000, false), None);
        chat.spoke(A, NEWBIES, 0);
        assert_eq!(chat.wait(A, NEWBIES, 1, false), Some(30));
        chat.spoke(A, ALIGNMENT, 0);
        assert_eq!(chat.wait(A, ALIGNMENT, 29_000, false), Some(2));
        chat.spoke(A, GUILD, 0);
        assert_eq!(chat.wait(A, GUILD, 0, false), None, "guild and group have no gap");
    }

    #[test]
    fn silence_counts_whole_minutes_and_ends() {
        let mut chat = Chat::default();
        assert_eq!(chat.silenced_minutes("ana", 0), None);
        chat.silence("ana", 600);
        assert_eq!(chat.silenced_minutes("ana", 0), Some(10));
        assert_eq!(chat.silenced_minutes("ana", 541), Some(0), "less than a minute left");
        assert_eq!(chat.silenced_minutes("ana", 600), None, "over");
        assert!(chat.unsilence("ana"));
        assert!(!chat.unsilence("ana"));
        chat.silence_map(7, true);
        assert!(chat.map_is_silenced(7) && !chat.map_is_silenced(8));
        chat.silence_map(7, false);
        assert!(!chat.map_is_silenced(7));
    }

    #[test]
    fn away_and_invisible_toggle_and_decide_who_can_be_whispered() {
        let mut chat = Chat::default();
        assert!(chat.is_available(A, false));
        assert!(chat.toggle_away(A));
        assert!(!chat.is_available(A, true), "away: nobody");
        assert!(!chat.toggle_away(A));
        assert!(chat.toggle_invisible(A));
        assert!(!chat.is_available(A, false));
        assert!(chat.is_available(A, true), "a friend still reaches an invisible one");
        chat.forget(A);
        assert!(chat.is_available(A, false));
    }

    #[test]
    fn the_date_of_the_epoch_and_of_a_known_day() {
        assert_eq!(civil_date(0), (1970, 0, 1));
        assert_eq!(civil_date(1_000_000_000_000), (2001, 8, 9));
        assert_eq!(civil_date(1_798_070_400_000), (2026, 11, 24));
        assert_eq!(civil_date(951_782_400_000), (2000, 1, 29), "leap day");
    }

    #[test]
    fn the_newbies_area_is_the_island_maps() {
        assert_eq!(area_of(10292), NEWBIES_AREA);
        assert_eq!(area_of(7411), -1);
    }
}
