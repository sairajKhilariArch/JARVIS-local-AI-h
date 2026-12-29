mod activity;
mod bridge;
mod history;
mod markdown;
mod session;
mod settings;
mod turn;
mod workspace;

use bridge::{Command, Event};
use session::Session;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::{Arc, Mutex};
use workspace::Workspace;
slint::include_modules!();

fn orb_state(status: &str) -> &'static str {
    let status = status.to_ascii_lowercase();
    if status.contains("error") || status.contains("failed") { "error" }
    else if status.contains("speaking") { "speaking" }
    else if status.contains("listening") { "listening" }
    else if status.contains("thinking") { "thinking" }
    else { "idle" }
}


fn refresh(ui:&MainWindow,w:&Workspace){
    let chat=&w.chats[w.selected];
    ui.set_messages(ModelRc::new(VecModel::from(chat.messages.iter().map(|m|ChatMessage{role:m.role.clone().into(),content:m.content.clone().into(),display:markdown::display(&m.content).into()}).collect::<Vec<_>>())));
    ui.set_chat_titles(ModelRc::new(VecModel::from(w.chats.iter().map(|c|slint::SharedString::from(c.title.clone())).collect::<Vec<_>>())));
    ui.set_chat_index(w.selected as i32);
    search(ui,w,&ui.get_search_query());
}
fn search(ui:&MainWindow,w:&Workspace,q:&str){
    ui.set_chat_matches(ModelRc::new(VecModel::from(w.search(q).iter().map(|i|*i as i32).collect::<Vec<_>>())));
}
fn log_activity(ui:&MainWindow,a:&Arc<Mutex<activity::Activity>>,message:&str){let mut a=a.lock().unwrap_or_else(|p|p.into_inner());a.push(message);ui.set_activity(ModelRc::new(VecModel::from(a.snapshot().into_iter().map(slint::SharedString::from).collect::<Vec<_>>())));}
fn persist(ui:&MainWindow,w:&Workspace){if let Err(e)=workspace::save(w){ui.set_status(format!("Workspace save failed: {e}").into());}}
fn main()->Result<(),slint::PlatformError>{
    let ui=MainWindow::new()?;
    let workspace=Arc::new(Mutex::new(match workspace::load(){Ok(w)=>w,Err(e)=>{ui.set_status(format!("Workspace load failed: {e}").into());Workspace::default()}}));
    refresh(&ui,&workspace.lock().unwrap_or_else(|poisoned|poisoned.into_inner()));
    let session=Arc::new(Mutex::new(Session::Disconnected));
    let pending=Arc::new(Mutex::new(None::<String>));
    let activity=Arc::new(Mutex::new(activity::Activity::default()));
    let retry=Arc::new(Mutex::new(false));
    let generation=Arc::new(Mutex::new(0u64));
    log_activity(&ui,&activity,"GUI started");
    let weak=ui.as_weak();let a=activity.clone();ui.on_clear_activity(move||{if let Some(ui)=weak.upgrade(){a.lock().unwrap_or_else(|p|p.into_inner()).clear();ui.set_activity(ModelRc::new(VecModel::from(Vec::<slint::SharedString>::new())));}});
    match settings::load(){Ok(s)=>ui.set_compact(s.compact),Err(e)=>ui.set_status(format!("Settings load failed: {e}").into())};
    let weak=ui.as_weak();ui.on_save_compact(move|compact|{if let Some(ui)=weak.upgrade(){if let Err(e)=settings::save(settings::Settings{compact}){ui.set_status(format!("Settings save failed: {e}").into());}}});
    let weak=ui.as_weak();
    ui.on_copy_text(move|text|{
        if let Some(ui)=weak.upgrade(){
            match arboard::Clipboard::new().and_then(|mut clipboard|clipboard.set_text(text.to_string())){
                Ok(())=>ui.set_status("Message copied".into()),
                Err(e)=>ui.set_status(format!("Clipboard failed: {e}").into()),
            }
        }
    });
    let weak=ui.as_weak();let w=workspace.clone();
    ui.on_search_chats(move|q|{if let Some(ui)=weak.upgrade(){let w=w.lock().unwrap_or_else(|p|p.into_inner());search(&ui,&w,&q);}});
    let weak=ui.as_weak();let w=workspace.clone();
    ui.on_copy_conversation(move||{if let Some(ui)=weak.upgrade(){let w=w.lock().unwrap_or_else(|p|p.into_inner());match arboard::Clipboard::new().and_then(|mut c|c.set_text(w.export_selected())){Ok(())=>ui.set_status("Conversation Markdown copied".into()),Err(e)=>ui.set_status(format!("Clipboard failed: {e}").into())}}});
    let (commands,events)=bridge::start();
    let connect=commands.clone();let state=session.clone();let weak=ui.as_weak();let a=activity.clone();ui.on_connect(move||{if let Some(ui)=weak.upgrade(){let mut state=state.lock().unwrap_or_else(|p|p.into_inner());if *state==Session::Disconnected{*state=state.connect();log_activity(&ui,&a,"Connection requested");ui.set_status("Connecting…".into());if connect.send(Command::Connect).is_err(){*state=state.disconnect();ui.set_locked(false);ui.set_ready(false);ui.set_status("Connection queue closed".into());}}}});
    let weak=ui.as_weak();let send=commands.clone();let state=session.clone();let pending_send=pending.clone();
    ui.on_send(move|text|{
        if text.trim().is_empty(){return;} let mut state=state.lock().unwrap_or_else(|p|p.into_inner());if !state.can_submit(){return;}*state=state.submit();*pending_send.lock().unwrap_or_else(|p|p.into_inner())=Some(text.to_string());if let Some(ui)=weak.upgrade(){ui.set_locked(true);ui.set_ready(false);ui.set_prompt("".into());}if send.send(Command::Text(text.to_string())).is_err(){*state=state.disconnect();pending_send.lock().unwrap_or_else(|p|p.into_inner()).take();if let Some(ui)=weak.upgrade(){ui.set_locked(false);ui.set_ready(false);ui.set_prompt(text);ui.set_status("Backend command queue closed".into());}}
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
        let weak=weak.clone();let w=w.clone();let turn=turn.clone();let state=session.clone();let pending=pending.clone();let activity=activity.clone();let generation=generation.clone();let retry=retry.clone();
        if slint::invoke_from_event_loop(move||{if let Some(ui)=weak.upgrade(){
            let event=match event{Event::Starting(id)=>{*generation.lock().unwrap_or_else(|p|p.into_inner())=id;return;},Event::Scoped(id,event)=>{if !bridge::current_generation(*generation.lock().unwrap_or_else(|p|p.into_inner()),id){return;}*event},other=>other};
            match event{
                Event::Starting(_)|Event::Scoped(_,_)=>{},
                Event::Ready=>{ui.set_orb_state("idle".into());log_activity(&ui,&activity,"Backend ready");let mut state=state.lock().unwrap_or_else(|p|p.into_inner());*state=state.connected();ui.set_locked(!state.can_submit());ui.set_ready(state.can_submit());},
                Event::Disconnected=>{ui.set_orb_state("offline".into());log_activity(&ui,&activity,"Backend disconnected; incomplete reply discarded");let mut state=state.lock().unwrap_or_else(|p|p.into_inner());*state=state.disconnect();turn.lock().unwrap_or_else(|p|p.into_inner()).discard();if let Some(text)=pending.lock().unwrap_or_else(|p|p.into_inner()).take(){if ui.get_prompt().is_empty(){ui.set_prompt(text.into());*retry.lock().unwrap_or_else(|p|p.into_inner())=true;}}ui.set_streaming_text("".into());ui.set_locked(false);ui.set_ready(false);},
                Event::Status(t)=>{ui.set_orb_state(orb_state(&t).into());ui.set_status(t.into());},
                Event::Accepted(t)=>{ui.set_orb_state("thinking".into());log_activity(&ui,&activity,"Request accepted");let mut w=w.lock().unwrap_or_else(|poisoned|poisoned.into_inner());if *retry.lock().unwrap_or_else(|p|p.into_inner()){w.append_retry(t);}else{w.append("YOU",t);}persist(&ui,&w);refresh(&ui,&w);},
                Event::Rejected(t,r)=>{log_activity(&ui,&activity,"Request rejected");pending.lock().unwrap_or_else(|p|p.into_inner()).take();let mut state=state.lock().unwrap_or_else(|p|p.into_inner());*state=state.complete();ui.set_locked(false);ui.set_ready(state.can_submit());if ui.get_prompt().is_empty(){ui.set_prompt(t.into());}ui.set_status(r.into());},
                Event::Delta(t)=>{let mut turn=turn.lock().unwrap_or_else(|p|p.into_inner());turn.delta(&t);ui.set_streaming_text(turn.preview().into());},
                Event::Reply(t)=>{let mut turn=turn.lock().unwrap_or_else(|p|p.into_inner());turn.reply(&t);ui.set_streaming_text(turn.preview().into());},
                Event::Done=>{ui.set_orb_state("idle".into());*retry.lock().unwrap_or_else(|p|p.into_inner())=false;log_activity(&ui,&activity,"Request completed");pending.lock().unwrap_or_else(|p|p.into_inner()).take();let mut state=state.lock().unwrap_or_else(|p|p.into_inner());*state=state.complete();let completed=turn.lock().unwrap_or_else(|p|p.into_inner()).finish();if let Some(t)=completed{let mut w=w.lock().unwrap_or_else(|poisoned|poisoned.into_inner());w.append("JARVIS",t);persist(&ui,&w);refresh(&ui,&w);}ui.set_streaming_text("".into());ui.set_locked(false);ui.set_ready(state.can_submit());},
            }
        }}).is_err(){break;}
    }});
    let result=ui.run();
    let _=commands.send(Command::Shutdown);
    result
}
