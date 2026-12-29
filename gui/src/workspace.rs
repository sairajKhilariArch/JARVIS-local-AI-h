use crate::history::{self, Message};
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};

#[derive(Clone, Debug, PartialEq)]
pub struct Chat { pub title: String, pub messages: Vec<Message>, pub draft: String }
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace { pub selected: usize, pub chats: Vec<Chat> }
impl Default for Workspace {
    fn default() -> Self { Self { selected: 0, chats: vec![Chat { title: "New chat".into(), messages: vec![], draft: String::new() }] } }
}
pub fn title_from_text(text: &str, limit: usize) -> String {
    let cleaned: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let title: String = cleaned.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(limit).collect();
    if title.is_empty() { "New chat".into() } else { title }
}
impl Workspace {
    pub fn new_chat(&mut self) { self.chats.push(Chat { title: "New chat".into(), messages: vec![], draft: String::new() }); self.selected = self.chats.len()-1; }
    pub fn select(&mut self, index: usize) { if index < self.chats.len() { self.selected = index; } }
    pub fn draft(&self) -> &str { &self.chats[self.selected].draft }
    pub fn restore_draft(&mut self, draft: String) -> bool { if !self.draft().is_empty() { return false; } self.set_draft(draft); true }
    pub fn set_draft(&mut self, draft: String) { self.chats[self.selected].draft = draft; }
    pub fn delete(&mut self) { if self.chats.len() > 1 { self.chats.remove(self.selected); self.selected = self.selected.min(self.chats.len()-1); } else { *self = Self::default(); } }
    pub fn search(&self, query: &str) -> Vec<usize> {
        let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if terms.is_empty() { return (0..self.chats.len()).collect(); }
        self.chats.iter().enumerate().filter(|(_, c)| {
            let fields = std::iter::once(c.title.to_lowercase())
                .chain(c.messages.iter().map(|m| m.content.to_lowercase()))
                .collect::<Vec<_>>();
            terms.iter().all(|term| fields.iter().any(|field| field.contains(term)))
        }).map(|(i, _)| i).collect()
    }
    pub fn export_selected(&self) -> String {
        let c = &self.chats[self.selected];
        let mut out = format!("# {}\n", c.title);
        for m in &c.messages { out.push_str(&format!("\n## {}\n\n{}\n", m.role, m.content)); }
        out
    }
    pub fn append_retry(&mut self, content: String) {
        let last=self.chats[self.selected].messages.last();
        if last.is_some_and(|m|m.role=="YOU" && m.content==content){return;}
        self.append("YOU",content);
    }
    pub fn append(&mut self, role: &str, content: String) {
        let chat = &mut self.chats[self.selected];
        if role == "YOU" && chat.title == "New chat" && !content.trim().is_empty() { chat.title = title_from_text(&content,40); }
        chat.messages.push(Message { role: role.into(), content });
    }
}
fn path() -> Result<PathBuf,String> {
    if let Some(p)=std::env::var_os("JARVIS_GUI_HISTORY") { let mut p=PathBuf::from(p); p.set_file_name("workspace-v2.json"); return Ok(p); }
    let base=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or_else(||std::env::var_os("XDG_STATE_HOME").map(PathBuf::from)).or_else(||std::env::var_os("HOME").map(|p|PathBuf::from(p).join(".local/state"))).ok_or("No state directory")?;
    Ok(base.join("jarvis").join("workspace-v2.json"))
}
fn decode(bytes:&[u8])->Result<Workspace,String>{
    let v:Value=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    if v["version"].as_u64()!=Some(2){return Err("Unsupported workspace version".into());}
    let selected=usize::try_from(v["selected"].as_u64().ok_or("Missing selection")?).map_err(|_|"Selection out of range")?;
    let chats=v["chats"].as_array().ok_or("Missing chats")?.iter().map(|c|{
        let title=c["title"].as_str().ok_or("Missing title")?.to_string();
        let messages=c["messages"].as_array().ok_or("Missing messages")?.iter().map(|m|{
            let role=m["role"].as_str().ok_or("Missing role")?;
            if role!="YOU" && role!="JARVIS"{return Err("Invalid role".to_string());}
            Ok(Message{role:role.into(),content:m["content"].as_str().ok_or("Missing content")?.into()})
        }).collect::<Result<Vec<_>,String>>()?;
        let draft=c.get("draft").map(|v|v.as_str().ok_or("Invalid draft")).transpose()?.unwrap_or("").to_string();
        Ok(Chat{title,messages,draft})
    }).collect::<Result<Vec<_>,String>>()?;
    if chats.is_empty() || selected>=chats.len(){return Err("Invalid selection".into());}
    Ok(Workspace{selected,chats})
}
fn encode(w:&Workspace)->Result<Vec<u8>,String>{
    let chats:Vec<Value>=w.chats.iter().map(|c|json!({"title":c.title,"draft":c.draft,"messages":c.messages.iter().map(|m|json!({"role":m.role,"content":m.content})).collect::<Vec<_>>()})).collect();
    serde_json::to_vec_pretty(&json!({"version":2,"selected":w.selected,"chats":chats})).map_err(|e|e.to_string())
}
fn backup(p:&Path)->PathBuf{p.with_extension("backup")}
fn read_valid(p:&Path)->Result<Workspace,String>{
    let bytes=fs::read(p).map_err(|e|e.to_string())?;
    decode(&bytes)
}
fn load_at(p:&Path)->Result<Option<Workspace>,String>{
    match fs::read(p){
        Ok(bytes)=>decode(&bytes).or_else(|primary|{
            read_valid(&backup(p)).map_err(|secondary|format!("Primary: {primary}; backup: {secondary}"))
        }).map(Some),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{
            match fs::read(backup(p)){
                Ok(bytes)=>decode(&bytes).map(Some),
                Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),
                Err(e)=>Err(e.to_string())
            }
        },
        Err(e)=>Err(e.to_string())
    }
}
pub fn load()->Result<Workspace,String>{
    let p=path()?;
    if let Some(w)=load_at(&p)? { return Ok(w); }
    let messages=history::load()?;
    let mut w=Workspace::default();
    if !messages.is_empty(){w.chats[0].title="Imported chat".into();w.chats[0].messages=messages;}
    Ok(w)
}
fn save_at(p:&Path,w:&Workspace)->Result<(),String>{
    let bytes=encode(w)?;
    let parent=p.parent().ok_or("Invalid path")?;
    fs::create_dir_all(parent).map_err(|e|e.to_string())?;
    let tmp=p.with_extension("tmp");
    // A previous interrupted write must not be reused.
    let mut file=fs::OpenOptions::new().write(true).create(true).truncate(true).open(&tmp).map_err(|e|e.to_string())?;
    use std::io::Write;
    file.write_all(&bytes).and_then(|_|file.sync_all()).map_err(|e|e.to_string())?;
    drop(file);
    if let Ok(old)=fs::read(p){
        if decode(&old).is_ok(){
            let backup_tmp=p.with_extension("backup.tmp");
            let mut file=fs::File::create(&backup_tmp).map_err(|e|e.to_string())?;
            file.write_all(&old).and_then(|_|file.sync_all()).map_err(|e|e.to_string())?;
            drop(file);
            // Existing backup is removed only after a validated primary exists.
            if backup(p).exists(){fs::remove_file(backup(p)).map_err(|e|e.to_string())?;}
            fs::rename(backup_tmp,backup(p)).map_err(|e|e.to_string())?;
        }else{read_valid(&backup(p)).map_err(|e|format!("Corrupt primary; backup: {e}"))?;}
        fs::remove_file(p).map_err(|e|e.to_string())?;
    }
    // Windows cannot rename over an existing destination. If this step fails,
    // the validated backup remains available to load.
    fs::rename(tmp,p).map_err(|e|e.to_string())?;
    Ok(())
}
pub fn save(w:&Workspace)->Result<(),String>{save_at(&path()?,w)}
#[cfg(test)] mod tests{
    use super::*;
    #[test] fn roundtrip(){let mut w=Workspace::default();w.append("YOU","नमस्ते".into());w.new_chat();assert_eq!(decode(&encode(&w).unwrap()).unwrap(),w);}
    #[test] fn rejects_invalid_role(){assert!(decode(br#"{"version":2,"selected":0,"chats":[{"title":"x","messages":[{"role":"bad","content":"x"}]}]}"#).is_err());}
    #[test] fn retry_does_not_duplicate_last_user_message(){let mut w=Workspace::default();w.append("YOU","hello".into());w.append_retry("hello".into());assert_eq!(w.chats[0].messages.len(),1);w.append("JARVIS","reply".into());w.append_retry("hello".into());assert_eq!(w.chats[0].messages.len(),3);}
    #[test] fn whitespace_message_does_not_consume_auto_title(){let mut w=Workspace::default();w.append("YOU","   ".into());w.append("YOU","Actual title".into());assert_eq!(w.chats[0].title,"Actual title");}
    #[test] fn drafts_follow_conversations_and_roundtrip(){let mut w=Workspace::default();w.set_draft("first".into());w.new_chat();w.set_draft("second".into());w.select(0);assert_eq!(w.draft(),"first");let restored=decode(&encode(&w).unwrap()).unwrap();assert_eq!(restored,w);}
    #[test] fn restored_draft_survives_restart_and_does_not_overwrite_newer_text(){let mut w=Workspace::default();assert!(w.restore_draft("retry me".into()));assert!(!w.restore_draft("older".into()));assert_eq!(decode(&encode(&w).unwrap()).unwrap().draft(),"retry me");w.new_chat();assert!(w.restore_draft("second".into()));w.select(0);assert_eq!(w.draft(),"retry me");}
    #[test] fn legacy_workspace_has_empty_draft(){let w=decode(br#"{"version":2,"selected":0,"chats":[{"title":"x","messages":[]}]}"#).unwrap();assert_eq!(w.draft(),"");}
    #[test] fn invalid_draft_is_rejected(){assert!(decode(br#"{"version":2,"selected":0,"chats":[{"title":"x","messages":[],"draft":42}]}"#).is_err());}
    #[test] fn cannot_delete_last(){let mut w=Workspace::default();w.delete();assert_eq!(w.chats.len(),1);}
    #[test] fn empty_title_falls_back(){assert_eq!(title_from_text("   ",40),"New chat");assert_eq!(title_from_text("hello",0),"New chat");}
    #[test] fn title_removes_controls_without_joining_words(){assert_eq!(title_from_text("hello\u{1b}world",40),"hello world");}
    #[test] fn title_collapses_multiline_whitespace(){assert_eq!(title_from_text("  Hello\n  world  ",40),"Hello world");}
    #[test] fn markdown_source_survives_roundtrip(){
        let mut w=Workspace::default();let source="## Heading\n\n```rust\nfn main() {}\n```";
        w.append("JARVIS",source.into());
        assert_eq!(decode(&encode(&w).unwrap()).unwrap().chats[0].messages[0].content,source);
    }
    #[test] fn search_preserves_indices_and_matches_unicode() {
        let mut w=Workspace::default(); w.append("YOU","नमस्ते".into()); w.new_chat();
        assert_eq!(w.search("नमस्ते"),vec![0]); assert_eq!(w.search(""),vec![0,1]);
    }
    #[test] fn search_requires_all_terms(){let mut w=Workspace::default();w.append("YOU","alpha beta".into());w.new_chat();w.append("YOU","alpha gamma".into());assert_eq!(w.search("alpha beta"),vec![0]);assert_eq!(w.search("beta alpha"),vec![0]);}
    #[test] fn search_does_not_match_across_field_boundaries(){let mut w=Workspace::default();w.chats[0].title="alpha".into();w.append("YOU","beta".into());assert!(w.search("alpha beta").len()==1);assert!(w.search("alpha betaX").is_empty());w.chats[0].title="hel".into();w.chats[0].messages[0].content="lo".into();assert!(w.search("hello").is_empty());}
    #[test] fn export_preserves_source(){let mut w=Workspace::default();w.append("YOU","a\nb".into());assert!(w.export_selected().contains("a\nb"));}
    #[test] fn invalid_selection(){assert!(decode(br#"{"version":2,"selected":3,"chats":[]}"#).is_err());}
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    fn temp()->PathBuf{
        let p=std::env::temp_dir().join(format!("jarvis-workspace-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&p).unwrap();p.join("workspace.json")
    }
    #[test] fn recovers_missing_primary(){
        let p=temp();let w=Workspace::default();fs::write(backup(&p),encode(&w).unwrap()).unwrap();
        assert_eq!(load_at(&p).unwrap(),Some(w));let _=fs::remove_dir_all(p.parent().unwrap());
    }
    #[test] fn recovers_corrupt_primary(){
        let p=temp();let w=Workspace::default();fs::write(&p,b"broken").unwrap();fs::write(backup(&p),encode(&w).unwrap()).unwrap();
        assert_eq!(load_at(&p).unwrap(),Some(w));let _=fs::remove_dir_all(p.parent().unwrap());
    }
    #[test] fn saves_and_preserves_previous_version(){
        let p=temp();let mut w=Workspace::default();save_at(&p,&w).unwrap();let old=w.clone();w.new_chat();save_at(&p,&w).unwrap();
        assert_eq!(load_at(&p).unwrap(),Some(w));assert_eq!(read_valid(&backup(&p)).unwrap(),old);let _=fs::remove_dir_all(p.parent().unwrap());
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
