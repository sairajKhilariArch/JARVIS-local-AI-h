use crate::history::{self, Message};
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};

#[derive(Clone, Debug, PartialEq)]
pub struct Chat { pub title: String, pub messages: Vec<Message> }
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace { pub selected: usize, pub chats: Vec<Chat> }
impl Default for Workspace {
    fn default() -> Self { Self { selected: 0, chats: vec![Chat { title: "New chat".into(), messages: vec![] }] } }
}
impl Workspace {
    pub fn new_chat(&mut self) { self.chats.push(Chat { title: "New chat".into(), messages: vec![] }); self.selected = self.chats.len()-1; }
    pub fn select(&mut self, index: usize) { if index < self.chats.len() { self.selected = index; } }
    pub fn delete(&mut self) { if self.chats.len() > 1 { self.chats.remove(self.selected); self.selected = self.selected.min(self.chats.len()-1); } else { *self = Self::default(); } }
    pub fn append(&mut self, role: &str, content: String) {
        let chat = &mut self.chats[self.selected];
        if role == "YOU" && chat.title == "New chat" { chat.title = content.chars().take(40).collect(); }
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
    let selected=v["selected"].as_u64().ok_or("Missing selection")? as usize;
    let chats=v["chats"].as_array().ok_or("Missing chats")?.iter().map(|c|{
        let title=c["title"].as_str().ok_or("Missing title")?.to_string();
        let messages=c["messages"].as_array().ok_or("Missing messages")?.iter().map(|m|{
            let role=m["role"].as_str().ok_or("Missing role")?;
            if role!="YOU" && role!="JARVIS"{return Err("Invalid role".to_string());}
            Ok(Message{role:role.into(),content:m["content"].as_str().ok_or("Missing content")?.into()})
        }).collect::<Result<Vec<_>,String>>()?;
        Ok(Chat{title,messages})
    }).collect::<Result<Vec<_>,String>>()?;
    if chats.is_empty() || selected>=chats.len(){return Err("Invalid selection".into());}
    Ok(Workspace{selected,chats})
}
fn encode(w:&Workspace)->Result<Vec<u8>,String>{
    let chats:Vec<Value>=w.chats.iter().map(|c|json!({"title":c.title,"messages":c.messages.iter().map(|m|json!({"role":m.role,"content":m.content})).collect::<Vec<_>>()})).collect();
    serde_json::to_vec_pretty(&json!({"version":2,"selected":w.selected,"chats":chats})).map_err(|e|e.to_string())
}
fn backup(p:&Path)->PathBuf{p.with_extension("backup")}
pub fn load()->Result<Workspace,String>{
    let p=path()?;
    match fs::read(&p){
        Ok(b)=>decode(&b).or_else(|e|fs::read(backup(&p)).map_err(|_|e.clone()).and_then(|b|decode(&b))),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{
            let messages=history::load()?;
            let mut w=Workspace::default();
            if !messages.is_empty(){w.chats[0].title="Imported chat".into();w.chats[0].messages=messages;}
            Ok(w)
        },
        Err(e)=>Err(e.to_string())
    }
}
pub fn save(w:&Workspace)->Result<(),String>{
    let p=path()?; fs::create_dir_all(p.parent().ok_or("Invalid path")?).map_err(|e|e.to_string())?;
    let bytes=encode(w)?;
    if let Ok(old)=fs::read(&p){
        if decode(&old).is_ok(){fs::write(backup(&p),old).map_err(|e|e.to_string())?;}
        else {let saved=fs::read(backup(&p)).map_err(|_|"Corrupt workspace and no backup")?;decode(&saved)?;}
    }
    fs::write(p,bytes).map_err(|e|e.to_string())
}
#[cfg(test)] mod tests{
    use super::*;
    #[test] fn roundtrip(){let mut w=Workspace::default();w.append("YOU","नमस्ते".into());w.new_chat();assert_eq!(decode(&encode(&w).unwrap()).unwrap(),w);}
    #[test] fn rejects_invalid_role(){assert!(decode(br#"{\"version\":2,\"selected\":0,\"chats\":[{\"title\":\"x\",\"messages\":[{\"role\":\"bad\",\"content\":\"x\"}]}]}"#).is_err());}
    #[test] fn cannot_delete_last(){let mut w=Workspace::default();w.delete();assert_eq!(w.chats.len(),1);}
    #[test] fn invalid_selection(){assert!(decode(br#"{"version":2,"selected":3,"chats":[]}"#).is_err());}
}
