//! In-memory transcript draft. Persist only after the backend completes a turn.
#[derive(Default)]
pub struct Turn {
    text: String,
    received_delta: bool,
}
impl Turn {
    pub fn delta(&mut self, text: &str) {
        if !text.is_empty() { self.received_delta = true; self.text.push_str(text); }
    }
    pub fn reply(&mut self, text: &str) {
        // A final reply following deltas is authoritative; avoid duplication.
        if self.received_delta { self.text.clear(); self.received_delta = false; }
        if !self.text.is_empty() && !text.is_empty() { self.text.push('\n'); }
        self.text.push_str(text);
    }
    pub fn preview(&self) -> &str { &self.text }
    pub fn finish(&mut self) -> Option<String> {
        self.received_delta = false;
        let text = std::mem::take(&mut self.text);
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
    #[test] fn final_reply_replaces_partial_text() {
        let mut t=Turn::default(); t.delta("hel"); t.delta("lo"); t.reply("hello");
        assert_eq!(t.finish().as_deref(),Some("hello"));
    }
    #[test] fn unfinished_draft_is_not_a_completed_turn() {
        let mut t=Turn::default(); assert!(t.finish().is_none()); t.delta("नमस्ते");
        assert_eq!(t.preview(),"नमस्ते"); assert_eq!(t.finish().as_deref(),Some("नमस्ते"));
    }
}
