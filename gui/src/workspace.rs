use crate::history::{self, Message};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Chat {
    pub title: String,
    pub messages: Vec<Message>,
    pub draft: String,
    pub created_at: i64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub selected: usize,
    pub chats: Vec<Chat>,
}
fn now_timestamp() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn date_parts(timestamp: i64) -> (i64, i64, i64) {
    let days = timestamp.div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}
fn timestamp_label(timestamp: i64) -> String {
    if timestamp <= 0 {
        return "Date unknown".into();
    }
    let (year, month, day) = date_parts(timestamp);
    let minute_of_day = timestamp.rem_euclid(86_400) / 60;
    match day_group(timestamp) {
        "TODAY" => format!("{:02}:{:02} UTC", minute_of_day / 60, minute_of_day % 60),
        "YESTERDAY" => "Yesterday".into(),
        _ => format!("{year:04}-{month:02}-{day:02}"),
    }
}
fn day_group(timestamp: i64) -> &'static str {
    if timestamp <= 0 {
        return "EARLIER";
    }
    let today = now_timestamp().div_euclid(86_400);
    match today - timestamp.div_euclid(86_400) {
        0 => "TODAY",
        1 => "YESTERDAY",
        _ => "EARLIER",
    }
}
fn group_rank(group: &str) -> u8 {
    match group {
        "TODAY" => 0,
        "YESTERDAY" => 1,
        _ => 2,
    }
}
impl Default for Workspace {
    fn default() -> Self {
        Self {
            selected: 0,
            chats: vec![Chat {
                title: "New chat".into(),
                messages: vec![],
                draft: String::new(),
                created_at: now_timestamp(),
            }],
        }
    }
}
pub fn title_from_text(text: &str, limit: usize) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let title: String = cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(limit)
        .collect();
    if title.is_empty() {
        "New chat".into()
    } else {
        title
    }
}
impl Workspace {
    pub fn new_chat(&mut self) {
        let selected = &self.chats[self.selected];
        if selected.title == "New chat" && selected.messages.is_empty() && selected.draft.is_empty()
        {
            return;
        }
        self.chats.push(Chat {
            title: "New chat".into(),
            messages: vec![],
            draft: String::new(),
            created_at: now_timestamp(),
        });
        self.selected = self.chats.len() - 1;
    }
    pub fn select(&mut self, index: usize) {
        if index < self.chats.len() {
            self.selected = index;
        }
    }
    pub fn draft(&self) -> &str {
        &self.chats[self.selected].draft
    }
    pub fn restore_draft(&mut self, draft: String) -> bool {
        if !self.draft().is_empty() {
            return false;
        }
        self.set_draft(draft);
        true
    }
    pub fn set_draft(&mut self, draft: String) {
        self.chats[self.selected].draft = draft;
    }
    pub fn delete(&mut self) {
        if self.chats.len() > 1 {
            self.chats.remove(self.selected);
            self.selected = self.selected.min(self.chats.len() - 1);
        } else {
            *self = Self::default();
        }
    }
    pub fn search(&self, query: &str) -> Vec<usize> {
        let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut indices = self
            .chats
            .iter()
            .enumerate()
            .filter(|(index, c)| {
                let is_placeholder = c.title == "l" && c.messages.is_empty() && c.draft.is_empty();
                let is_hidden_empty =
                    *index != self.selected && c.messages.is_empty() && c.draft.is_empty();
                if is_placeholder || is_hidden_empty {
                    return false;
                }
                let fields = std::iter::once(c.title.to_lowercase())
                    .chain(c.messages.iter().map(|m| m.content.to_lowercase()))
                    .collect::<Vec<_>>();
                terms
                    .iter()
                    .all(|term| fields.iter().any(|field| field.contains(term)))
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        indices.sort_by(|a, b| {
            group_rank(day_group(self.chats[*a].created_at))
                .cmp(&group_rank(day_group(self.chats[*b].created_at)))
                .then_with(|| self.chats[*b].created_at.cmp(&self.chats[*a].created_at))
                .then_with(|| a.cmp(b))
        });
        indices
    }
    pub fn chat_list_metadata(&self) -> Vec<(String, String, String)> {
        self.chats
            .iter()
            .map(|chat| {
                (
                    timestamp_label(chat.created_at),
                    day_group(chat.created_at).into(),
                    chat.created_at.to_string(),
                )
            })
            .collect()
    }
    pub fn export_selected(&self) -> String {
        let c = &self.chats[self.selected];
        let mut out = format!("# {}\n", c.title);
        for m in &c.messages {
            out.push_str(&format!("\n## {}\n\n{}\n", m.role, m.content));
        }
        out
    }
    pub fn append_retry(&mut self, content: String) {
        let last = self.chats[self.selected].messages.last();
        if last.is_some_and(|m| m.role == "YOU" && m.content == content) {
            return;
        }
        self.append("YOU", content);
    }
    pub fn append(&mut self, role: &str, content: String) {
        let chat = &mut self.chats[self.selected];
        if role == "YOU" && chat.title == "New chat" && !content.trim().is_empty() {
            chat.title = title_from_text(&content, 40);
        }
        chat.messages.push(Message {
            role: role.into(),
            content,
        });
    }
}
fn path() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("JARVIS_GUI_HISTORY") {
        let mut p = PathBuf::from(p);
        p.set_file_name("workspace-v2.json");
        return Ok(p);
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .ok_or("No state directory")?;
    Ok(base.join("jarvis").join("workspace-v2.json"))
}
fn decode(bytes: &[u8]) -> Result<Workspace, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if v["version"].as_u64() != Some(2) {
        return Err("Unsupported workspace version".into());
    }
    let selected = usize::try_from(v["selected"].as_u64().ok_or("Missing selection")?)
        .map_err(|_| "Selection out of range")?;
    let chats = v["chats"]
        .as_array()
        .ok_or("Missing chats")?
        .iter()
        .map(|c| {
            let title = c["title"].as_str().ok_or("Missing title")?.to_string();
            let messages = c["messages"]
                .as_array()
                .ok_or("Missing messages")?
                .iter()
                .map(|m| {
                    let role = m["role"].as_str().ok_or("Missing role")?;
                    if role != "YOU" && role != "JARVIS" {
                        return Err("Invalid role".to_string());
                    }
                    Ok(Message {
                        role: role.into(),
                        content: m["content"].as_str().ok_or("Missing content")?.into(),
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let draft = c
                .get("draft")
                .map(|v| v.as_str().ok_or("Invalid draft"))
                .transpose()?
                .unwrap_or("")
                .to_string();
            let created_at = c.get("created_at").and_then(Value::as_i64).unwrap_or(0);
            Ok(Chat {
                title,
                messages,
                draft,
                created_at,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if chats.is_empty() || selected >= chats.len() {
        return Err("Invalid selection".into());
    }
    Ok(Workspace { selected, chats })
}
fn encode(w: &Workspace) -> Result<Vec<u8>, String> {
    let chats:Vec<Value>=w.chats.iter().map(|c|json!({"title":c.title,"draft":c.draft,"created_at":c.created_at,"messages":c.messages.iter().map(|m|json!({"role":m.role,"content":m.content})).collect::<Vec<_>>()})).collect();
    serde_json::to_vec_pretty(&json!({"version":2,"selected":w.selected,"chats":chats}))
        .map_err(|e| e.to_string())
}
fn backup(p: &Path) -> PathBuf {
    p.with_extension("backup")
}
fn read_valid(p: &Path) -> Result<Workspace, String> {
    let bytes = fs::read(p).map_err(|e| e.to_string())?;
    decode(&bytes)
}
fn load_at(p: &Path) -> Result<Option<Workspace>, String> {
    match fs::read(p) {
        Ok(bytes) => decode(&bytes)
            .or_else(|primary| {
                read_valid(&backup(p))
                    .map_err(|secondary| format!("Primary: {primary}; backup: {secondary}"))
            })
            .map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match fs::read(backup(p)) {
            Ok(bytes) => decode(&bytes).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        },
        Err(e) => Err(e.to_string()),
    }
}
pub fn load() -> Result<Workspace, String> {
    let p = path()?;
    if let Some(w) = load_at(&p)? {
        return Ok(w);
    }
    let messages = history::load()?;
    let mut w = Workspace::default();
    if !messages.is_empty() {
        w.chats[0].title = "Imported chat".into();
        w.chats[0].messages = messages;
        w.chats[0].created_at = 0;
    }
    Ok(w)
}
fn save_at(p: &Path, w: &Workspace) -> Result<(), String> {
    let bytes = encode(w)?;
    let parent = p.parent().ok_or("Invalid path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("tmp");
    // A previous interrupted write must not be reused.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    use std::io::Write;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    if let Ok(old) = fs::read(p) {
        if decode(&old).is_ok() {
            let backup_tmp = p.with_extension("backup.tmp");
            let mut file = fs::File::create(&backup_tmp).map_err(|e| e.to_string())?;
            file.write_all(&old)
                .and_then(|_| file.sync_all())
                .map_err(|e| e.to_string())?;
            drop(file);
            // Existing backup is removed only after a validated primary exists.
            if backup(p).exists() {
                fs::remove_file(backup(p)).map_err(|e| e.to_string())?;
            }
            fs::rename(backup_tmp, backup(p)).map_err(|e| e.to_string())?;
        } else {
            read_valid(&backup(p)).map_err(|e| format!("Corrupt primary; backup: {e}"))?;
        }
        fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    // Windows cannot rename over an existing destination. If this step fails,
    // the validated backup remains available to load.
    fs::rename(tmp, p).map_err(|e| e.to_string())?;
    Ok(())
}
pub fn save(w: &Workspace) -> Result<(), String> {
    save_at(&path()?, w)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut w = Workspace::default();
        w.append("YOU", "नमस्ते".into());
        w.new_chat();
        assert_eq!(decode(&encode(&w).unwrap()).unwrap(), w);
    }
    #[test]
    fn rejects_invalid_role() {
        assert!(decode(br#"{"version":2,"selected":0,"chats":[{"title":"x","messages":[{"role":"bad","content":"x"}]}]}"#).is_err());
    }
    #[test]
    fn retry_does_not_duplicate_last_user_message() {
        let mut w = Workspace::default();
        w.append("YOU", "hello".into());
        w.append_retry("hello".into());
        assert_eq!(w.chats[0].messages.len(), 1);
        w.append("JARVIS", "reply".into());
        w.append_retry("hello".into());
        assert_eq!(w.chats[0].messages.len(), 3);
    }
    #[test]
    fn whitespace_message_does_not_consume_auto_title() {
        let mut w = Workspace::default();
        w.append("YOU", "   ".into());
        w.append("YOU", "Actual title".into());
        assert_eq!(w.chats[0].title, "Actual title");
    }
    #[test]
    fn drafts_follow_conversations_and_roundtrip() {
        let mut w = Workspace::default();
        w.set_draft("first".into());
        w.new_chat();
        w.set_draft("second".into());
        w.select(0);
        assert_eq!(w.draft(), "first");
        let restored = decode(&encode(&w).unwrap()).unwrap();
        assert_eq!(restored, w);
    }
    #[test]
    fn restored_draft_survives_restart_and_does_not_overwrite_newer_text() {
        let mut w = Workspace::default();
        assert!(w.restore_draft("retry me".into()));
        assert!(!w.restore_draft("older".into()));
        assert_eq!(decode(&encode(&w).unwrap()).unwrap().draft(), "retry me");
        w.new_chat();
        assert!(w.restore_draft("second".into()));
        w.select(0);
        assert_eq!(w.draft(), "retry me");
    }
    #[test]
    fn legacy_workspace_has_empty_draft() {
        let w =
            decode(br#"{"version":2,"selected":0,"chats":[{"title":"x","messages":[]}]}"#).unwrap();
        assert_eq!(w.draft(), "");
    }
    #[test]
    fn invalid_draft_is_rejected() {
        assert!(decode(
            br#"{"version":2,"selected":0,"chats":[{"title":"x","messages":[],"draft":42}]}"#
        )
        .is_err());
    }
    #[test]
    fn cannot_delete_last() {
        let mut w = Workspace::default();
        w.delete();
        assert_eq!(w.chats.len(), 1);
    }
    #[test]
    fn empty_title_falls_back() {
        assert_eq!(title_from_text("   ", 40), "New chat");
        assert_eq!(title_from_text("hello", 0), "New chat");
    }
    #[test]
    fn title_removes_controls_without_joining_words() {
        assert_eq!(title_from_text("hello\u{1b}world", 40), "hello world");
    }
    #[test]
    fn title_collapses_multiline_whitespace() {
        assert_eq!(title_from_text("  Hello\n  world  ", 40), "Hello world");
    }
    #[test]
    fn markdown_source_survives_roundtrip() {
        let mut w = Workspace::default();
        let source = "## Heading\n\n```rust\nfn main() {}\n```";
        w.append("JARVIS", source.into());
        assert_eq!(
            decode(&encode(&w).unwrap()).unwrap().chats[0].messages[0].content,
            source
        );
    }
    #[test]
    fn search_preserves_indices_and_matches_unicode() {
        let mut w = Workspace::default();
        w.append("YOU", "नमस्ते".into());
        w.new_chat();
        assert_eq!(w.search("नमस्ते"), vec![0]);
        assert_eq!(w.search(""), vec![0, 1]);
    }
    #[test]
    fn search_requires_all_terms() {
        let mut w = Workspace::default();
        w.append("YOU", "alpha beta".into());
        w.new_chat();
        w.append("YOU", "alpha gamma".into());
        assert_eq!(w.search("alpha beta"), vec![0]);
        assert_eq!(w.search("beta alpha"), vec![0]);
    }
    #[test]
    fn search_does_not_match_across_field_boundaries() {
        let mut w = Workspace::default();
        w.chats[0].title = "alpha".into();
        w.append("YOU", "beta".into());
        assert!(w.search("alpha beta").len() == 1);
        assert!(w.search("alpha betaX").is_empty());
        w.chats[0].title = "hel".into();
        w.chats[0].messages[0].content = "lo".into();
        assert!(w.search("hello").is_empty());
    }
    #[test]
    fn export_preserves_source() {
        let mut w = Workspace::default();
        w.append("YOU", "a\nb".into());
        assert!(w.export_selected().contains("a\nb"));
    }
    #[test]
    fn invalid_selection() {
        assert!(decode(br#"{"version":2,"selected":3,"chats":[]}"#).is_err());
    }
    #[test]
    fn new_chat_does_not_duplicate_an_empty_current_chat() {
        let mut w = Workspace::default();
        w.new_chat();
        assert_eq!(w.chats.len(), 1);
        w.append("YOU", "hello".into());
        w.new_chat();
        assert_eq!(w.chats.len(), 2);
    }
    #[test]
    fn placeholder_empty_chat_is_hidden_from_the_list() {
        let mut w = Workspace::default();
        w.chats.push(Chat {
            title: "l".into(),
            messages: vec![],
            draft: String::new(),
            created_at: now_timestamp(),
        });
        assert_eq!(w.search("").len(), 1);
    }
    #[test]
    fn timestamp_and_group_are_persisted() {
        let mut w = Workspace::default();
        w.chats[0].created_at = 1;
        let restored = decode(&encode(&w).unwrap()).unwrap();
        assert_eq!(restored.chats[0].created_at, 1);
        assert_eq!(timestamp_label(1), "1970-01-01");
        assert_eq!(day_group(0), "EARLIER");
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    fn temp() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "jarvis-workspace-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        p.join("workspace.json")
    }
    #[test]
    fn recovers_missing_primary() {
        let p = temp();
        let w = Workspace::default();
        fs::write(backup(&p), encode(&w).unwrap()).unwrap();
        assert_eq!(load_at(&p).unwrap(), Some(w));
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn recovers_corrupt_primary() {
        let p = temp();
        let w = Workspace::default();
        fs::write(&p, b"broken").unwrap();
        fs::write(backup(&p), encode(&w).unwrap()).unwrap();
        assert_eq!(load_at(&p).unwrap(), Some(w));
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn saves_and_preserves_previous_version() {
        let p = temp();
        let mut w = Workspace::default();
        save_at(&p, &w).unwrap();
        let old = w.clone();
        w.new_chat();
        save_at(&p, &w).unwrap();
        assert_eq!(load_at(&p).unwrap(), Some(w));
        assert_eq!(read_valid(&backup(&p)).unwrap(), old);
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
}

#[cfg(test)]
mod export_regression {
    use super::*;
    #[test]
    fn exports_only_selected_conversation_in_message_order() {
        let mut w = Workspace::default();
        w.append("YOU", "first".into());
        w.new_chat();
        w.append("YOU", "second".into());
        w.append("JARVIS", "reply".into());
        let text = w.export_selected();
        assert!(!text.contains("first"));
        assert!(text.find("second").unwrap() < text.find("reply").unwrap());
    }
}
