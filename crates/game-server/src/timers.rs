//! A queue of things due at a later instant, in milliseconds. The caller gives the instant of each call (the clock of the
//! server, or a fake clock in tests), so the queue never reads the time itself and gives the same answers on every run.
//! Events come out in the order of their instant; events due at the same instant come out in the order they were put.
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timers<T> {
    /// Key: (due instant, order of entry). The order makes two events at one instant come out as they went in.
    queue: BTreeMap<(u64, u64), T>,
    entered: u64,
}

impl<T> Default for Timers<T> {
    fn default() -> Self {
        Timers { queue: BTreeMap::new(), entered: 0 }
    }
}

impl<T> Timers<T> {
    /// Puts `event` in the queue, due at `at_ms`.
    pub fn schedule(&mut self, at_ms: u64, event: T) {
        self.queue.insert((at_ms, self.entered), event);
        self.entered += 1;
    }

    /// Takes out, in order, every event whose instant is at or before `now_ms`.
    pub fn due(&mut self, now_ms: u64) -> Vec<T> {
        self.due_entries(now_ms).into_iter().map(|(_, event)| event).collect()
    }

    /// As [`Timers::due`], with the instant each event was due at: what follows an event is counted from that instant,
    /// not from the moment the caller looked.
    pub fn due_entries(&mut self, now_ms: u64) -> Vec<(u64, T)> {
        let later = self.queue.split_off(&(now_ms.saturating_add(1), 0));
        let ready = std::mem::replace(&mut self.queue, later);
        ready.into_iter().map(|((at, _), event)| (at, event)).collect()
    }

    /// The instant of the next event, if there is one.
    pub fn next_due(&self) -> Option<u64> {
        self.queue.keys().next().map(|(at, _)| *at)
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_due_before_its_instant() {
        let mut t = Timers::default();
        t.schedule(100, "a");
        assert!(t.due(99).is_empty());
        assert_eq!(t.next_due(), Some(100));
        assert_eq!(t.due(100), vec!["a"], "due at the instant itself");
        assert!(t.is_empty());
    }

    #[test]
    fn events_come_out_in_instant_order_then_entry_order() {
        let mut t = Timers::default();
        t.schedule(300, "c");
        t.schedule(100, "a");
        t.schedule(100, "b");
        t.schedule(200, "x");
        assert_eq!(t.due(1_000), vec!["a", "b", "x", "c"]);
    }

    #[test]
    fn a_later_call_takes_only_what_is_due_and_keeps_the_rest() {
        let mut t = Timers::default();
        t.schedule(10, 1);
        t.schedule(20, 2);
        t.schedule(30, 3);
        assert_eq!(t.due(15), vec![1]);
        assert_eq!(t.len(), 2);
        assert_eq!(t.due(25), vec![2]);
        assert_eq!(t.due(25), Vec::<i32>::new(), "taken once");
        assert_eq!(t.due(30), vec![3]);
    }

    #[test]
    fn an_event_put_later_for_an_earlier_instant_still_comes_first() {
        let mut t = Timers::default();
        t.schedule(500, "late");
        assert!(t.due(400).is_empty());
        t.schedule(450, "early");
        assert_eq!(t.due(600), vec!["early", "late"]);
    }

    #[test]
    fn due_entries_keep_the_instant_each_event_was_due_at() {
        let mut t = Timers::default();
        t.schedule(40, "a");
        t.schedule(90, "b");
        assert_eq!(t.due_entries(100), vec![(40, "a"), (90, "b")], "the caller looked at 100, not at their instants");
        assert!(t.is_empty());
    }

    #[test]
    fn the_same_inputs_give_the_same_outputs_on_a_fake_clock() {
        let run = || {
            let mut t = Timers::default();
            let mut out = Vec::new();
            for (i, at) in [7u64, 3, 3, 9, 1].into_iter().enumerate() {
                t.schedule(at, i);
            }
            for now in (0..=10).step_by(2) {
                out.extend(t.due(now));
            }
            out
        };
        assert_eq!(run(), run());
        assert_eq!(run(), vec![4, 1, 2, 0, 3]);
    }
}
