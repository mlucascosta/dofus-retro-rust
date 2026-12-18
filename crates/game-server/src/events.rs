//! The events of the server and who subscribed to the open one (spec 51 §11, `.event`). Pure state: an event is opened
//! with a name and a limit of players, collects subscriptions until it is full, and then starts. The games of the events
//! themselves are not here (the server has no table of them), so nothing opens an event yet but the code that gets them.

use retro_protocol::ids::CharacterId;

/// Where the open event is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// No event is open.
    #[default]
    Waiting,
    /// The event takes subscriptions.
    Gathering,
    /// The event has started: no subscription any more.
    Started,
}

/// What a subscription did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subscription {
    /// No event is open: the line is not for the events.
    NoEvent,
    /// The event is full.
    Full,
    /// The character was subscribed and is now out.
    Left,
    /// Another character of the same address is in.
    SameNetwork,
    /// The character is in; this many places are still free.
    Joined { missing: usize },
    /// The character is in and filled the last place: the event starts.
    Filled,
    /// The event started already.
    AlreadyStarted,
}

/// The events of the server.
#[derive(Debug, Default)]
pub struct Events {
    current: Option<(String, usize)>,
    phase: Phase,
    participants: Vec<(CharacterId, Option<String>)>,
}

impl Events {
    /// Opens the event `name` for `max` players (it takes subscriptions at once).
    pub fn open(&mut self, name: &str, max: usize) {
        self.current = Some((name.to_owned(), max));
        self.phase = Phase::Gathering;
        self.participants.clear();
    }

    /// Ends the event: nobody is subscribed any more.
    pub fn finish(&mut self) {
        *self = Events::default();
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The name of the open event.
    pub fn name(&self) -> Option<&str> {
        self.current.as_ref().map(|(n, _)| n.as_str())
    }

    pub fn participants(&self) -> Vec<CharacterId> {
        self.participants.iter().map(|(c, _)| *c).collect()
    }

    pub fn contains(&self, who: CharacterId) -> bool {
        self.participants.iter().any(|(c, _)| *c == who)
    }

    /// `.event`: subscribes `who` (from the address `ip`), or takes it out when it was in. An address of the machine itself
    /// (`127.0.0.1`) never counts as the same network.
    pub fn subscribe(&mut self, who: CharacterId, ip: Option<&str>) -> Subscription {
        let Some((_, max)) = self.current.clone() else { return Subscription::NoEvent };
        match self.phase {
            Phase::Waiting => Subscription::NoEvent,
            Phase::Started => Subscription::AlreadyStarted,
            Phase::Gathering => {
                if self.participants.len() >= max {
                    return Subscription::Full;
                }
                if let Some(k) = self.participants.iter().position(|(c, _)| *c == who) {
                    self.participants.remove(k);
                    return Subscription::Left;
                }
                let same = ip.is_some_and(|ip| {
                    ip != "127.0.0.1" && self.participants.iter().any(|(_, other)| other.as_deref() == Some(ip))
                });
                if same {
                    return Subscription::SameNetwork;
                }
                self.participants.push((who, ip.map(str::to_owned)));
                if self.participants.len() >= max {
                    self.phase = Phase::Started;
                    return Subscription::Filled;
                }
                Subscription::Joined { missing: max - self.participants.len() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_happens_without_an_open_event() {
        let mut e = Events::default();
        assert_eq!(e.subscribe(CharacterId(1), None), Subscription::NoEvent);
    }

    #[test]
    fn subscribing_twice_leaves_and_the_last_place_starts_the_event() {
        let mut e = Events::default();
        e.open("x", 2);
        assert_eq!(e.subscribe(CharacterId(1), Some("1.1.1.1")), Subscription::Joined { missing: 1 });
        assert_eq!(e.subscribe(CharacterId(1), Some("1.1.1.1")), Subscription::Left);
        assert_eq!(e.subscribe(CharacterId(1), Some("1.1.1.1")), Subscription::Joined { missing: 1 });
        assert_eq!(e.subscribe(CharacterId(2), Some("1.1.1.1")), Subscription::SameNetwork);
        assert_eq!(e.subscribe(CharacterId(2), Some("2.2.2.2")), Subscription::Filled);
        assert_eq!(e.phase(), Phase::Started);
        assert_eq!(e.subscribe(CharacterId(3), None), Subscription::AlreadyStarted);
    }
}
