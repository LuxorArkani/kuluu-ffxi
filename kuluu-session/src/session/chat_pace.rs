//! The wait between two chat lines. The server drops a 0x0B5 that comes too soon after the last
//! one (`PACKET_RATE_LIMITS`, `GP_CLI_COMMAND_CHAT_STD` in `settings/default/network.lua` of
//! LandSandBoat), and the requests to the companion module are chat lines too.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The limit of the server is 200 ms. The rest is for a network that is not even.
const LINE_INTERVAL: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PacedLine {
    pub kind: u8,
    pub text: String,
    /// The companion that this line asks for the control of.
    pub control: Option<(u32, String)>,
}

#[derive(Debug, Default)]
pub(super) struct ChatPace {
    waiting: VecDeque<PacedLine>,
    sent_at: Option<Instant>,
}

impl ChatPace {
    pub fn push(&mut self, kind: u8, text: String) {
        self.waiting.push_back(PacedLine {
            kind,
            text,
            control: None,
        });
    }

    /// A control request goes before the other lines, and only the last one counts.
    pub fn push_control(&mut self, text: String, char_id: u32, name: String) {
        self.waiting.retain(|line| line.control.is_none());
        self.waiting.push_front(PacedLine {
            kind: 0,
            text,
            control: Some((char_id, name)),
        });
    }

    /// The time when the next line can go. `None` when no line waits.
    pub fn next_at(&self, now: Instant) -> Option<Instant> {
        self.waiting.front()?;
        Some(self.sent_at.map_or(now, |sent| sent + LINE_INTERVAL))
    }

    pub fn take_due(&mut self, now: Instant) -> Option<PacedLine> {
        if self.next_at(now)? > now {
            return None;
        }
        self.sent_at = Some(now);
        self.waiting.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_lines_together_go_one_interval_apart() {
        let start = Instant::now();
        let mut pace = ChatPace::default();
        assert_eq!(pace.next_at(start), None);
        pace.push(0, "!!view 5".into());
        pace.push(0, "!!gambits 5".into());
        assert_eq!(pace.take_due(start).unwrap().text, "!!view 5");
        assert_eq!(pace.take_due(start), None);
        let next = pace.next_at(start).unwrap();
        assert_eq!(next, start + LINE_INTERVAL);
        assert_eq!(pace.take_due(next).unwrap().text, "!!gambits 5");
        assert_eq!(pace.next_at(next), None);
    }

    #[test]
    fn the_last_control_request_goes_first() {
        let start = Instant::now();
        let mut pace = ChatPace::default();
        pace.push(0, "!!list".into());
        pace.push_control("!!control 5".into(), 5, "Embers".into());
        pace.push_control("!!control 9".into(), 9, "Cinder".into());
        assert_eq!(
            pace.take_due(start).unwrap().control,
            Some((9, "Cinder".into()))
        );
        let next = start + LINE_INTERVAL;
        assert_eq!(pace.take_due(next).unwrap().text, "!!list");
        assert_eq!(pace.next_at(next), None);
    }
}
