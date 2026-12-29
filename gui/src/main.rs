mod bridge;
mod history;
mod markdown;
mod turn;
mod workspace;

use bridge::{Command, Event};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::{Arc, Mutex};
use workspace::Workspace;
slint::include_modules!();

fn refresh(ui:&MainWindow,w:&Workspace){
    let chat=&w.chats[w.selected];
    ui.set_messages(ModelRc::new(VecModel::from(chat.messages.iter().map(|m|ChatMessage{role:m.role.clone().into(),content:m.content.clone().into(),display:markdown::display(&m.content).into()}).collect::<Vec<_>>())));
    ui.set_chat_titles(ModelRc::new(VecModel::from(w.chats.iter().map(|c|slint::SharedString::from(c.title.clone())).collect::<Vec<_>>())));
    ui.set_chat_index(w.selected as i32);
}
fn persist(ui:&MainWindow,w:&Workspace){if let Err(e)=workspace::save(w){ui.set_status(format!("Workspace save failed: {e}").into());}}
fn copy_to_clipboard(ui:&MainWindow,text:String){
    match arboard::Clipboard::new().and_then(|mut clipboard|clipboard.set_text(text)){
        Ok(())=>ui.set_status("Copied to clipboard".into()),
        Err(e)=>ui.set_status(format!("Clipboard failed: {e}").into()),
    }
}
fn main()->Result<(),slint::PlatformError>{
    let ui=MainWindow::new()?;
    let workspace=Arc::new(Mutex::new(match workspace::load(){Ok(w)=>w,Err(e)=>{ui.set_status(format!("Workspace load failed: {e}").into());Workspace::default()}}));
    refresh(&ui,&workspace.lock().unwrap_or_else(|poisoned|poisoned.into_inner()));
    let weak=ui.as_weak();
    ui.on_copy_text(move|text|{
        if let Some(ui)=weak.upgrade(){
            copy_to_clipboard(&ui,text.to_string());
        }
    });
    let weak=ui.as_weak();let w=workspace.clone();
    ui.on_export_chat(move||{if let Some(ui)=weak.upgrade(){let w=w.lock().unwrap_or_else(|p|p.into_inner());copy_to_clipboard(&ui,w.transcript());}});
    let weak=ui.as_weak();let w=workspace.clone();
    ui.on_reuse_message(move|index|{if let Some(ui)=weak.upgrade(){if !ui.get_locked() && index>=0{let w=w.lock().unwrap_or_else(|p|p.into_inner());if let Some(m)=w.chats[w.selected].messages.get(index as usize){if m.role=="YOU"{ui.set_prompt(m.content.clone().into());ui.set_status("Previous prompt loaded for editing".into());}}}}});
    let (commands,events)=bridge::start();
    let connect=commands.clone();ui.on_connect(move||{let _=connect.send(Command::Connect);});
    let weak=ui.as_weak();let send=commands.clone();
    let active_prompt=Arc::new(Mutex::new(None::<String>));
    ui.on_send(move|text|{
        if !text.trim().is_empty(){if send.send(Command::Text(text.to_string())).is_ok(){if let Some(ui)=weak.upgrade(){ui.set_locked(true);}}}
    });
    let weak=ui.as_weak();let w=workspace.clone();
    ui.on_new_chat(move||{if let Some(ui)=weak.upgrade(){if !ui.get_locked(){let mut w=w.lock().unwrap_or_else(|poisoned|poisoned.into_inner());w.new_chat();persist(&ui,&w);refresh(&ui,&w);ui.set_prompt("".into());ui.set_title_draft("".into());}}});
    let weak=ui.as_weak();let w=workspace.clone();
    ui.on_select_chat(move|i|{if let Some(ui)=weak.upgrade(){if !ui.get_locked() && i>=0{let mut w=w.lock().unwrap_or_else(|poisoned|poisoned.into_inner());w.select(i as usize);persist(&ui,&w);refresh(&ui,&w);ui.set_prompt("".into());}}});
    let weak=ui.as_weak();let w=workspace.clone();
    ui.on_delete_chat(move||{if let Some(ui)=weak.upgrade(){if !ui.get_locked(){let mut w=w.lock().unwrap_or_else(|poisoned|poisoned.into_inner());w.delete();persist(&ui,&w);refresh(&ui,&w);ui.set_prompt("".into());}}});
    let weak=ui.as_weak();let w=workspace.clone();
    ui.on_rename_chat(move|title|{if let Some(ui)=weak.upgrade(){if !ui.get_locked() && !title.trim().is_empty(){let mut w=w.lock().unwrap_or_else(|poisoned|poisoned.into_inner());let i=w.selected;w.chats[i].title=workspace::title_from_text(&title,80);persist(&ui,&w);refresh(&ui,&w);}}});
    let weak=ui.as_weak();let w=workspace.clone();
    let turn=Arc::new(Mutex::new(turn::Turn::default()));
    std::thread::spawn(move||{while let Ok(event)=events.recv(){
        let weak=weak.clone();let w=w.clone();let turn=turn.clone();let active_prompt=active_prompt.clone();
        if slint::invoke_from_event_loop(move||{if let Some(ui)=weak.upgrade(){
            match event{
                Event::Status(t)=>ui.set_status(t.into()),
                Event::Ready=>ui.set_connected(true),
                Event::Accepted(t)=>{*active_prompt.lock().unwrap_or_else(|p|p.into_inner())=Some(t.clone());let mut w=w.lock().unwrap_or_else(|poisoned|poisoned.into_inner());w.append("YOU",t);persist(&ui,&w);refresh(&ui,&w);},
                Event::Rejected(t,r)=>{ui.set_locked(false);if ui.get_prompt().is_empty(){ui.set_prompt(t.into());}ui.set_status(r.into());},
                Event::Delta(t)=>{let mut turn=turn.lock().unwrap_or_else(|p|p.into_inner());turn.delta(&t);ui.set_streaming_text(turn.preview().into());},
                Event::Reply(t)=>{let mut turn=turn.lock().unwrap_or_else(|p|p.into_inner());turn.reply(&t);ui.set_streaming_text(turn.preview().into());},
                Event::Disconnected=>{ui.set_connected(false);ui.set_locked(false);turn.lock().unwrap_or_else(|p|p.into_inner()).abort();ui.set_streaming_text("".into());if let Some(t)=active_prompt.lock().unwrap_or_else(|p|p.into_inner()).take(){if ui.get_prompt().is_empty(){ui.set_prompt(t.into());}}},
                Event::Done=>{active_prompt.lock().unwrap_or_else(|p|p.into_inner()).take();let completed=turn.lock().unwrap_or_else(|p|p.into_inner()).finish();if let Some(t)=completed{let mut w=w.lock().unwrap_or_else(|poisoned|poisoned.into_inner());w.append("JARVIS",t);persist(&ui,&w);refresh(&ui,&w);}ui.set_streaming_text("".into());ui.set_locked(false);},
            }
        }}).is_err(){break;}
    }});
    let result=ui.run();
    let _=commands.send(Command::Shutdown);
    result
}
