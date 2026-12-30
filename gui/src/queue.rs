//! Bounded client-side message queue for sending while a turn is active.
use std::collections::VecDeque;

const LIMIT: usize = 20;

#[derive(Default)]
pub struct MessageQueue {
    items: VecDeque<String>,
}

impl MessageQueue {
    pub fn push(&mut self, text: String) -> bool {
        let text = text.trim().to_string();
        if text.is_empty() {
            return false;
        }
        if self.items.len() == LIMIT {
            self.items.pop_front();
        }
        self.items.push_back(text);
        true
    }

    pub fn push_front(&mut self, text: String) {
        self.items.push_front(text);
    }

    pub fn pop(&mut self) -> Option<String> {
        self.items.pop_front()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn preview(&self) -> String {
        let Some(next) = self.items.front() else {
            return String::new();
        };
        let line: String = next
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(80)
            .collect();
        if next.chars().count() > 80 {
            format!("{line}…")
        } else {
            line
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_fifo_order_and_clears() {
        let mut q = MessageQueue::default();
        assert!(q.push(" first ".into()));
        assert!(q.push("second".into()));
        assert!(!q.push("  ".into()));
        assert_eq!(q.len(), 2);
        assert_eq!(q.preview(), "first");
        assert_eq!(q.pop().as_deref(), Some("first"));
        assert_eq!(q.pop().as_deref(), Some("second"));
        assert_eq!(q.pop(), None);
        q.push("third".into());
        q.clear();
        assert_eq!(q.len(), 0);
    }

    #[test]
    fn drops_oldest_when_full() {
        let mut q = MessageQueue::default();
        for i in 0..LIMIT + 3 {
            q.push(i.to_string());
        }
        assert_eq!(q.len(), LIMIT);
        assert_eq!(q.preview(), "3");
    }

    #[test]
    fn preview_cleans_controls_and_truncates() {
        let mut q = MessageQueue::default();
        q.push(format!("a\nb{}", "x".repeat(100)));
        let preview = q.preview();
        assert!(!preview.contains('\n'));
        assert!(preview.ends_with('…'));
        assert!(preview.chars().count() <= 81);
    }
}
