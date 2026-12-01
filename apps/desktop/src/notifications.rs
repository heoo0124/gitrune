// @author: yangtaiwei
//! The notification centre: what the shell did, in the order it did it.
//!
//! Before this the app held two strings, `notice` and `error`, so a background operation's
//! result survived only until the next one started. A `Notice` keeps a short history instead:
//! the status bar shows the newest, the list keeps the recent ones, and a failure stays visible
//! until it is dismissed rather than being overwritten by the next success.

use std::collections::VecDeque;

/// How many notices the list keeps. A background operation can print a lot, and only the recent
/// history is worth holding.
const KEEP: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Something completed.
    Info,
    /// Something failed, or needs attention.
    Error,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub level: Level,
    pub text: String,
    /// A counter rather than a timestamp: the list only needs an order, and a counter is what a
    /// test can predict.
    pub seq: u64,
}

/// The shell's history of results, newest first.
#[derive(Default)]
pub struct Centre {
    items: VecDeque<Notice>,
    next: u64,
}

impl Centre {
    /// Records a result and returns it.
    pub fn push(&mut self, level: Level, text: impl Into<String>) -> Notice {
        let notice = Notice { level, text: text.into(), seq: self.next };
        self.next += 1;
        self.items.push_front(notice.clone());
        self.items.truncate(KEEP);
        notice
    }

    pub fn info(&mut self, text: impl Into<String>) -> Notice {
        self.push(Level::Info, text)
    }

    pub fn error(&mut self, text: impl Into<String>) -> Notice {
        self.push(Level::Error, text)
    }

    /// The newest notice, which the status bar shows.
    pub fn latest(&self) -> Option<&Notice> {
        self.items.front()
    }

    /// The most recent failure, which stays in the status bar until something replaces it.
    pub fn latest_error(&self) -> Option<&Notice> {
        self.items.iter().find(|n| n.level == Level::Error)
    }

    /// The newest first, for the list the pointer opens.
    pub fn items(&self) -> impl Iterator<Item = &Notice> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// How many failures are in the history, for the status bar's badge.
    pub fn error_count(&self) -> usize {
        self.items.iter().filter(|n| n.level == Level::Error).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_centre_has_no_latest() {
        let c = Centre::default();
        assert!(c.latest().is_none());
        assert!(c.latest_error().is_none());
        assert!(c.is_empty());
    }

    #[test]
    fn the_newest_notice_is_the_latest() {
        let mut c = Centre::default();
        c.info("first");
        c.info("second");
        assert_eq!(c.latest().map(|n| n.text.as_str()), Some("second"));
    }

    /// A failure outlives later successes in the status bar: it is still what the user has to
    /// deal with.
    #[test]
    fn a_failure_stays_findable_after_a_success() {
        let mut c = Centre::default();
        c.error("push failed");
        c.info("refresh done");
        assert_eq!(c.latest_error().map(|n| n.text.as_str()), Some("push failed"));
        assert_eq!(c.latest().map(|n| n.text.as_str()), Some("refresh done"));
    }

    #[test]
    fn the_oldest_falls_off_when_the_history_is_full() {
        let mut c = Centre::default();
        for i in 0..KEEP + 5 {
            c.info(format!("n{i}"));
        }
        assert_eq!(c.len(), KEEP);
        assert!(c.items().all(|n| n.text != "n0"), "the first five are gone");
        assert_eq!(c.latest().map(|n| n.text.as_str()), Some(format!("n{}", KEEP + 4).as_str()));
    }

    /// The sequence numbers keep counting past the truncation, so two notices never compare equal
    /// by mistake.
    #[test]
    fn sequence_numbers_do_not_repeat() {
        let mut c = Centre::default();
        let first = c.info("a");
        let second = c.info("b");
        assert!(second.seq > first.seq);
    }

    #[test]
    fn failures_are_counted_for_the_badge() {
        let mut c = Centre::default();
        c.info("ok");
        c.error("bad");
        c.error("worse");
        assert_eq!(c.error_count(), 2);
    }
}
