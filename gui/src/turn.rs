//! In-memory transcript draft. Persist only after the backend completes a turn.
#[derive(Default)]
pub struct Turn {
    committed: Vec<String>,
    pending: String,
}
impl Turn {
    pub fn delta(&mut self, text: &str) {
        if !text.is_empty() {
            self.pending.push_str(text);
        }
    }
    pub fn replace(&mut self, text: &str) {
        self.pending = text.to_owned();
    }
    pub fn reply(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        self.pending.clear();
        self.committed.push(text.to_owned());
    }
    pub fn preview(&self) -> String {
        self.committed
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(self.pending.as_str()).filter(|s| !s.is_empty()))
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn finish(&mut self) -> Option<String> {
        let text = self.preview();
        self.committed.clear();
        self.pending.clear();
        if text.trim().is_empty() {
            None
        } else {
            Some(text)
        }
    }
    pub fn discard(&mut self) {
        self.committed.clear();
        self.pending.clear();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_delta_is_noop() {
        let mut t = Turn::default();
        t.delta("hello");
        t.delta("");
        assert_eq!(t.preview(), "hello");
    }
    #[test]
    fn multiple_replies() {
        let mut t = Turn::default();
        t.reply("one");
        t.reply("two");
        assert_eq!(t.finish().as_deref(), Some("one\ntwo"));
    }
    #[test]
    fn final_replaces_only_current_delta() {
        let mut t = Turn::default();
        t.reply("first");
        t.delta("hel");
        t.delta("lo");
        t.reply("hello");
        assert_eq!(t.finish().as_deref(), Some("first\nhello"));
    }
    #[test]
    fn preview_keeps_committed_and_pending() {
        let mut t = Turn::default();
        t.reply("first");
        t.delta("नमस्ते");
        assert_eq!(t.preview(), "first\nनमस्ते");
    }
    #[test]
    fn empty_reply_does_not_erase_previous() {
        let mut t = Turn::default();
        t.reply("first");
        t.reply(" ");
        assert_eq!(t.finish().as_deref(), Some("first"));
    }
    #[test]
    fn discard_clears_all() {
        let mut t = Turn::default();
        t.reply("one");
        t.delta("two");
        t.discard();
        assert!(t.finish().is_none());
    }
    #[test]
    fn discarded_turn_cannot_leak_into_next() {
        let mut t = Turn::default();
        t.delta("old");
        t.discard();
        t.delta("new");
        assert_eq!(t.finish().as_deref(), Some("new"));
    }
    #[test]
    fn finishing_twice_is_empty() {
        let mut t = Turn::default();
        t.delta("one");
        assert_eq!(t.finish().as_deref(), Some("one"));
        assert!(t.finish().is_none());
    }
    #[test]
    fn unicode_stream_roundtrip() {
        let mut t = Turn::default();
        t.delta("नमस्ते");
        t.delta(" 👋");
        assert_eq!(t.finish().as_deref(), Some("नमस्ते 👋"));
    }
    #[test]
    fn replacement_overwrites_pending_only() {
        let mut t = Turn::default();
        t.reply("first");
        t.delta("wrong");
        t.replace("right");
        assert_eq!(t.finish().as_deref(), Some("first\nright"));
    }
    #[test]
    fn empty_replacement_clears_pending() {
        let mut t = Turn::default();
        t.delta("old");
        t.replace("");
        assert!(t.finish().is_none());
    }
    #[test]
    fn unicode_replacement_roundtrip() {
        let mut t = Turn::default();
        t.delta("नम");
        t.replace("नमस्ते 👋");
        assert_eq!(t.finish().as_deref(), Some("नमस्ते 👋"));
    }
    #[test]
    fn discard_after_replace_clears_preview() {
        let mut t = Turn::default();
        t.delta("old");
        t.replace("new");
        t.discard();
        assert!(t.preview().is_empty());
    }
    #[test]
    fn empty_final_preserves_stream() {
        let mut t = Turn::default();
        t.delta("hello");
        t.reply("");
        assert_eq!(t.finish().as_deref(), Some("hello"));
    }
    #[test]
    fn stream_only_turn_is_committed() {
        let mut t = Turn::default();
        t.delta("hello");
        assert_eq!(t.finish().as_deref(), Some("hello"));
    }
    #[test]
    fn empty_reply_is_idempotent() {
        let mut t = Turn::default();
        t.delta("hello");
        t.reply("");
        t.reply("");
        assert_eq!(t.finish().as_deref(), Some("hello"));
    }
    #[test]
    fn whitespace_only_turn_is_empty() {
        let mut t = Turn::default();
        t.delta(" \n ");
        assert!(t.finish().is_none());
    }
}
