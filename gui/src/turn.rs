//! In-memory transcript draft. Persist only after the backend completes a turn.
#[derive(Default)]
pub struct Turn {
    committed: Vec<String>,
    pending: String,
}
impl Turn {
    pub fn delta(&mut self, text: &str) {
        self.pending.push_str(text);
    }
    pub fn reply(&mut self, text: &str) {
        // The authoritative reply replaces only the current streamed segment,
        // not earlier completed speech segments from this planner turn.
        self.pending.clear();
        if !text.trim().is_empty() { self.committed.push(text.to_owned()); }
    }
    pub fn preview(&self) -> String {
        let mut parts = self.committed.clone();
        if !self.pending.is_empty() { parts.push(self.pending.clone()); }
        parts.join("\n")
    }
    pub fn abort(&mut self) {
        self.committed.clear();
        self.pending.clear();
    }
    pub fn finish(&mut self) -> Option<String> {
        let text = self.preview();
        self.committed.clear();
        self.pending.clear();
        if text.trim().is_empty() { None } else { Some(text) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn multiple_replies_form_one_turn() {
        let mut t=Turn::default(); t.reply("first"); t.reply("second");
        assert_eq!(t.finish().as_deref(),Some("first\nsecond"));
    }
    #[test] fn final_reply_replaces_only_current_partial_text() {
        let mut t=Turn::default(); t.reply("first"); t.delta("hel"); t.delta("lo");
        t.reply("hello"); assert_eq!(t.finish().as_deref(),Some("first\nhello"));
    }
    #[test] fn unfinished_draft_is_not_a_completed_turn() {
        let mut t=Turn::default(); assert!(t.finish().is_none()); t.delta("नमस्ते");
        assert_eq!(t.preview(),"नमस्ते"); assert_eq!(t.finish().as_deref(),Some("नमस्ते"));
        assert!(t.finish().is_none());
    }
    #[test] fn disconnect_discards_every_segment_and_next_turn_starts_clean() {
        let mut t=Turn::default(); t.reply("completed segment"); t.delta("partial");
        t.abort(); assert_eq!(t.preview(), ""); assert!(t.finish().is_none());
        t.reply("new turn"); assert_eq!(t.finish().as_deref(),Some("new turn"));
    }
    #[test] fn unicode_and_whitespace_deltas_are_preserved() {
        let mut t=Turn::default(); t.delta("Hello "); t.delta("🌍");
        assert_eq!(t.preview(),"Hello 🌍"); t.reply("Hello 🌍");
        assert_eq!(t.finish().as_deref(),Some("Hello 🌍"));
    }
}
