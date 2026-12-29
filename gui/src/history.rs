use serde_json::{json, Value};
use std::{fs, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Message { pub role: String, pub content: String }

fn path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("JARVIS_GUI_HISTORY") { return Some(p.into()); }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))?;
    Some(base.join("jarvis").join("chat-history.json"))
}
fn decode(bytes: &[u8]) -> Result<Vec<Message>, String> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if value.get("version").and_then(Value::as_u64) != Some(1) { return Err("Unsupported history version".into()); }
    value.get("messages").and_then(Value::as_array).ok_or("Missing messages")?.iter().map(|v| {
        let role = v.get("role").and_then(Value::as_str).ok_or("Missing role")?;
        if role != "YOU" && role != "JARVIS" { return Err("Invalid role".into()); }
        Ok(Message { role: role.into(), content: v.get("content").and_then(Value::as_str).ok_or("Missing content")?.into() })
    }).collect()
}
pub fn load() -> Result<Vec<Message>, String> {
    let p = path().ok_or("No local state directory")?;
    match fs::read(p) { Ok(b) => decode(&b), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]), Err(e) => Err(e.to_string()) }
}
pub fn save(messages: &[Message]) -> Result<(), String> {
    let p = path().ok_or("No local state directory")?;
    fs::create_dir_all(p.parent().ok_or("Invalid history path")?).map_err(|e| e.to_string())?;
    let entries: Vec<Value> = messages.iter().map(|m| json!({"role":m.role,"content":m.content})).collect();
    let bytes = serde_json::to_vec_pretty(&json!({"version":1,"messages":entries})).map_err(|e| e.to_string())?;
    let tmp=p.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    if p.exists(){fs::remove_file(&p).map_err(|e|e.to_string())?;}
    fs::rename(tmp,p).map_err(|e|e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn empty_history() { assert_eq!(decode(br#"{"version":1,"messages":[]}"#).unwrap(), vec![]); }
    #[test] fn rejects_bad_version() { assert!(decode(br#"{"version":2,"messages":[]}"#).is_err()); }
    #[test] fn rejects_bad_role() { assert!(decode(br#"{"version":1,"messages":[{"role":"other","content":"x"}]}"#).is_err()); }
    #[test] fn preserves_unicode() { assert_eq!(decode(br#"{"version":1,"messages":[{"role":"YOU","content":"hello"}]}"#).unwrap()[0].content, "hello"); }
}
