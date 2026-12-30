//! Bounded, in-memory diagnostics. Never record user or assistant text.
use std::{
    collections::VecDeque,
    time::{SystemTime, UNIX_EPOCH},
};
const LIMIT: usize = 100;
#[derive(Default)]
pub struct Activity {
    entries: VecDeque<String>,
}
impl Activity {
    pub fn push(&mut self, message: impl Into<String>) {
        let detail: String = message
            .into()
            .chars()
            .filter(|c| !c.is_control())
            .take(480)
            .collect();
        if detail.trim().is_empty() {
            return;
        }
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            % 86_400;
        let message = format!(
            "{:02}:{:02} UTC | {}",
            seconds / 3600,
            (seconds % 3600) / 60,
            detail
        );
        if !message.trim().is_empty() {
            if self.entries.len() == LIMIT {
                self.entries.pop_front();
            }
            self.entries.push_back(message);
        }
    }
    pub fn snapshot(&self) -> Vec<String> {
        self.entries.iter().rev().cloned().collect()
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn newest_first() {
        let mut a = Activity::default();
        a.push("one");
        a.push("two");
        let entries = a.snapshot();
        assert!(entries[0].ends_with("two"));
        assert!(entries[1].ends_with("one"));
    }
    #[test]
    fn bounded() {
        let mut a = Activity::default();
        for i in 0..150 {
            a.push(i.to_string());
        }
        let s = a.snapshot();
        assert_eq!(s.len(), 100);
        assert!(s[99].ends_with("50"));
    }
    #[test]
    fn strips_controls_and_limits_length() {
        let mut a = Activity::default();
        a.push(format!("hello\n{}", "x".repeat(600)));
        let s = a.snapshot();
        assert!(s[0].chars().count() <= 512);
        assert!(!s[0].contains('\n'));
        assert!(s[0].contains(" UTC | "));
    }
    #[test]
    fn blank_does_not_evict_valid_entry() {
        let mut a = Activity::default();
        for i in 0..100 {
            a.push(i.to_string());
        }
        a.push("   ");
        assert_eq!(a.snapshot().len(), 100);
        assert!(a.snapshot()[99].ends_with("0"));
    }
    #[test]
    fn clear_allows_new_entries() {
        let mut a = Activity::default();
        a.push("old");
        a.clear();
        a.push("new");
        assert!(a.snapshot()[0].ends_with("new"));
    }
    #[test]
    fn unicode_is_preserved() {
        let mut a = Activity::default();
        a.push("नमस्ते 👋");
        assert!(a.snapshot()[0].ends_with("नमस्ते 👋"));
    }
    #[test]
    fn clear() {
        let mut a = Activity::default();
        a.push("one");
        a.clear();
        assert!(a.snapshot().is_empty());
    }
}
