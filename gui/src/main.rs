mod activity;
mod bridge;
mod history;
mod markdown;
mod session;
mod settings;
mod turn;
mod workspace;
// Conversation storage is owned by the Rust workspace.

use bridge::{Command, Event};
use session::Session;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::{Arc, Mutex};
use workspace::Workspace;
slint::include_modules!();

fn apply_session(ui: &MainWindow, state: Session) {
    ui.set_locked(state == Session::Connecting);
    ui.set_busy(state == Session::Working || state == Session::NeedsApproval);
    ui.set_ready(
        state == Session::Connected || state == Session::Working || state == Session::NeedsApproval,
    );
    ui.set_connection_state(state.label().into());
    ui.set_status(state.label().into());
}
fn is_connection_error(status: &str) -> bool {
    status.starts_with("Cannot start Body:")
        || status.starts_with("Could not open Body pipes")
        || status.starts_with("Connection queue closed")
        || status.starts_with("Invalid backend protocol message")
        || status.starts_with("Unsupported backend protocol version")
        || status.starts_with("Read error:")
}
fn refresh(ui: &MainWindow, w: &Workspace) {
    let chat = &w.chats[w.selected];
    ui.set_messages(ModelRc::new(VecModel::from(
        chat.messages
            .iter()
            .map(|m| ChatMessage {
                role: m.role.clone().into(),
                content: m.content.clone().into(),
                display: markdown::display(&m.content).into(),
            })
            .collect::<Vec<_>>(),
    )));
    ui.set_chat_titles(ModelRc::new(VecModel::from(
        w.chats
            .iter()
            .map(|c| slint::SharedString::from(c.title.clone()))
            .collect::<Vec<_>>(),
    )));
    let metadata = w.chat_list_metadata();
    ui.set_chat_timestamps(ModelRc::new(VecModel::from(
        metadata
            .iter()
            .map(|(timestamp, _, _)| slint::SharedString::from(timestamp.clone()))
            .collect::<Vec<_>>(),
    )));
    ui.set_chat_index(w.selected as i32);
    search(ui, w, &ui.get_search_query());
}
fn search(ui: &MainWindow, w: &Workspace, q: &str) {
    let matches = w.search(q);
    let metadata = w.chat_list_metadata();
    let mut headings = vec![slint::SharedString::new(); w.chats.len()];
    let mut previous = String::new();
    for index in &matches {
        let group = metadata[*index].1.clone();
        if group != previous {
            headings[*index] = group.clone().into();
            previous = group;
        }
    }
    ui.set_chat_headings(ModelRc::new(VecModel::from(headings)));
    ui.set_chat_matches(ModelRc::new(VecModel::from(
        matches.iter().map(|i| *i as i32).collect::<Vec<_>>(),
    )));
}
fn saarthi_label(data: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
        if let Some(error) = value.get("error").and_then(serde_json::Value::as_str) {
            return format!("Unavailable: {error}");
        }
        if value.get("ready").and_then(serde_json::Value::as_bool) == Some(true) {
            return "Connected".into();
        }
    }
    if data.trim().is_empty() {
        "Not checked".into()
    } else {
        data.into()
    }
}
fn log_activity(ui: &MainWindow, a: &Arc<Mutex<activity::Activity>>, message: &str) {
    let mut a = a.lock().unwrap_or_else(|p| p.into_inner());
    a.push(message);
    ui.set_activity(ModelRc::new(VecModel::from(
        a.snapshot()
            .into_iter()
            .map(slint::SharedString::from)
            .collect::<Vec<_>>(),
    )));
}
fn persist(ui: &MainWindow, w: &Workspace) {
    if let Err(e) = workspace::save(w) {
        ui.set_status(format!("Workspace save failed: {e}").into());
    }
}
fn restore_draft(ui: &MainWindow, w: &Arc<Mutex<Workspace>>, text: String) -> bool {
    if !ui.get_prompt().is_empty() {
        return false;
    }
    let mut w = w.lock().unwrap_or_else(|p| p.into_inner());
    if !w.restore_draft(text) {
        return false;
    }
    ui.set_prompt(w.draft().into());
    persist(ui, &w);
    true
}
fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    if let Ok(size) = std::env::var("JARVIS_GUI_WINDOW_SIZE") {
        let mut parts = size.split('x');
        if let (Some(w), Some(h)) = (
            parts.next().and_then(|v| v.parse::<f32>().ok()),
            parts.next().and_then(|v| v.parse::<f32>().ok()),
        ) {
            ui.window().set_size(slint::LogicalSize::new(w, h));
        }
    }
    let hud = HudWindow::new()?;
    let hud_weak = hud.as_weak();
    ui.on_open_hud(move || {
        if let Some(hud) = hud_weak.upgrade() {
            let _ = hud.show();
        }
    });
    let main_weak = ui.as_weak();
    hud.on_connect(move || {
        if let Some(ui) = main_weak.upgrade() {
            ui.invoke_connect();
        }
    });
    let hud_weak = hud.as_weak();
    hud.on_dismiss(move || {
        if let Some(hud) = hud_weak.upgrade() {
            let _ = hud.hide();
        }
    });
    let workspace = Arc::new(Mutex::new(match workspace::load() {
        Ok(w) => w,
        Err(e) => {
            ui.set_status(format!("Workspace load failed: {e}").into());
            Workspace::default()
        }
    }));
    {
        let w = workspace
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        refresh(&ui, &w);
        ui.set_prompt(w.draft().into());
    }
    let draft_timer = std::rc::Rc::new(slint::Timer::default());
    let weak = ui.as_weak();
    let w = workspace.clone();
    let timer = draft_timer.clone();
    ui.on_edit_draft(move |text| {
        {
            let mut w = w.lock().unwrap_or_else(|p| p.into_inner());
            w.set_draft(text.to_string());
        }
        let weak = weak.clone();
        let w = w.clone();
        timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(800),
            move || {
                if let Some(ui) = weak.upgrade() {
                    let w = w.lock().unwrap_or_else(|p| p.into_inner());
                    persist(&ui, &w);
                }
            },
        );
    });
    let session = Arc::new(Mutex::new(Session::Disconnected));
    let pending = Arc::new(Mutex::new(None::<String>));
    let activity = Arc::new(Mutex::new(activity::Activity::default()));
    let retry = Arc::new(Mutex::new(false));
    let accepted = Arc::new(Mutex::new(false));
    let generation = Arc::new(Mutex::new(0u64));
    log_activity(&ui, &activity, "GUI started");
    let weak = ui.as_weak();
    let a = activity.clone();
    ui.on_clear_activity(move || {
        if let Some(ui) = weak.upgrade() {
            a.lock().unwrap_or_else(|p| p.into_inner()).clear();
            ui.set_activity(ModelRc::new(VecModel::from(
                Vec::<slint::SharedString>::new(),
            )));
        }
    });
    match settings::load() {
        Ok(s) => {
            ui.set_compact(s.compact);
            ui.set_reduce_motion(s.reduce_motion);
            ui.set_auto_speak(s.auto_speak)
        }
        Err(e) => ui.set_status(format!("Settings load failed: {e}").into()),
    };
    let weak = ui.as_weak();
    ui.on_save_compact(move |compact| {
        if let Some(ui) = weak.upgrade() {
            if let Err(e) = settings::save(settings::Settings {
                compact,
                reduce_motion: ui.get_reduce_motion(),
                auto_speak: ui.get_auto_speak(),
            }) {
                ui.set_status(format!("Settings save failed: {e}").into());
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_save_auto_speak(move |auto_speak| {
        if let Some(ui) = weak.upgrade() {
            if let Err(e) = settings::save(settings::Settings {
                compact: ui.get_compact(),
                reduce_motion: ui.get_reduce_motion(),
                auto_speak,
            }) {
                ui.set_status(format!("Settings save failed: {e}").into());
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_save_motion(move |reduce_motion| {
        if let Some(ui) = weak.upgrade() {
            if let Err(e) = settings::save(settings::Settings {
                compact: ui.get_compact(),
                reduce_motion,
                auto_speak: ui.get_auto_speak(),
            }) {
                ui.set_status(format!("Settings save failed: {e}").into());
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_copy_text(move |text| {
        if let Some(ui) = weak.upgrade() {
            match arboard::Clipboard::new()
                .and_then(|mut clipboard| clipboard.set_text(text.to_string()))
            {
                Ok(()) => ui.set_status("Message copied".into()),
                Err(e) => ui.set_status(format!("Clipboard failed: {e}").into()),
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    ui.on_search_chats(move |q| {
        if let Some(ui) = weak.upgrade() {
            let w = w.lock().unwrap_or_else(|p| p.into_inner());
            search(&ui, &w, &q);
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    ui.on_copy_conversation(move || {
        if let Some(ui) = weak.upgrade() {
            let w = w.lock().unwrap_or_else(|p| p.into_inner());
            match arboard::Clipboard::new().and_then(|mut c| c.set_text(w.export_selected())) {
                Ok(()) => ui.set_status("Conversation Markdown copied".into()),
                Err(e) => ui.set_status(format!("Clipboard failed: {e}").into()),
            }
        }
    });
    let (commands, events) = bridge::start();
    let privacy_commands = commands.clone();
    ui.on_refresh_memory(move || {
        let _ = privacy_commands.send(Command::GetMemory);
    });
    let quick_commands = commands.clone();
    ui.on_quick_control(move |op, target| {
        let key = if op == "app_open" {
            "name"
        } else if op == "website" {
            "url"
        } else {
            "title"
        };
        let data = serde_json::json!({(key):target.to_string()}).to_string();
        let _ = quick_commands.send(Command::ComputerAction(
            "prepare".into(),
            op.to_string(),
            data,
            false,
        ));
    });
    let computer_commands = commands.clone();
    ui.on_computer_action(move |action, operation, data, approved| {
        let _ = computer_commands.send(Command::ComputerAction(
            action.to_string(),
            operation.to_string(),
            data.to_string(),
            approved,
        ));
    });
    let picker_ui = ui.as_weak();
    ui.on_pick_image(move||{if picker_ui.upgrade().is_some(){let weak=picker_ui.clone();std::thread::spawn(move||{let result=std::process::Command::new("powershell.exe").args(["-NoProfile","-STA","-Command","Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.OpenFileDialog; $d.Filter=\u{27}Images|*.png;*.jpg;*.jpeg;*.webp\u{27}; if($d.ShowDialog() -eq \u{27}OK\u{27}){$d.FileName}"]).output();if let Ok(output)=result{if output.status.success(){let path=String::from_utf8_lossy(&output.stdout).trim().to_owned();if !path.is_empty(){let _=weak.upgrade_in_event_loop(move|ui|ui.set_image_path_value(path.into()));}}}});}});
    let vision_commands = commands.clone();
    ui.on_screen_action(move |action, path, question| {
        let _ = vision_commands.send(Command::ScreenAction(
            action.to_string(),
            path.to_string(),
            question.to_string(),
        ));
    });
    let screen_commands = commands.clone();
    ui.on_read_screen(move || {
        let _ = screen_commands.send(Command::ScreenRead);
    });
    let saarthi_actions = commands.clone();
    ui.on_saarthi_action(move |action, id, text, token| {
        let _ = saarthi_actions.send(Command::SaarthiAction(
            action.to_string(),
            id.to_string(),
            text.to_string(),
            token.to_string(),
        ));
    });
    let saarthi_commands = commands.clone();
    ui.on_refresh_saarthi(move || {
        let _ = saarthi_commands.send(Command::SaarthiStatus);
    });
    let managed_commands = commands.clone();
    ui.on_manage_memory(move |action, text, token, id| {
        let _ = managed_commands.send(Command::ManageMemory(
            action.to_string(),
            text.to_string(),
            token.to_string(),
            id,
        ));
    });

    let approval_commands = commands.clone();
    let approval_ui = ui.as_weak();
    let approval_state = session.clone();
    ui.on_resolve_approval(move |approved| {
        if let Some(ui) = approval_ui.upgrade() {
            let token = ui.get_approval_token().to_string();
            if !token.is_empty()
                && approval_commands
                    .send(Command::ResolveApproval(token, approved))
                    .is_ok()
            {
                let mut state = approval_state.lock().unwrap_or_else(|p| p.into_inner());
                *state = state.approval_resolved();
                apply_session(&ui, *state);
            }
        }
    });
    let audio_select = commands.clone();
    ui.on_select_audio_devices(move |input, output| {
        let _ = audio_select.send(Command::SetAudioDevices(
            if input < 0 { None } else { Some(input as i64) },
            if output < 0 {
                None
            } else {
                Some(output as i64)
            },
        ));
    });
    let audio_commands = commands.clone();
    ui.on_refresh_audio_devices(move || {
        let _ = audio_commands.send(Command::ListAudioDevices);
    });
    let model_commands = commands.clone();
    ui.on_refresh_models(move || {
        let _ = model_commands.send(Command::ListModels);
    });
    let agent_commands = commands.clone();
    ui.on_refresh_agents(move || {
        let _ = agent_commands.send(Command::ListAgents);
    });
    let voice_parameters = commands.clone();
    ui.on_set_voice_parameters(move |speed, volume| {
        let _ = voice_parameters.send(Command::SetVoiceParameters(speed, volume));
    });
    let language_commands = commands.clone();
    ui.on_set_speech_language(move |language| {
        let _ = language_commands.send(Command::SetSpeechLanguage(language.to_string()));
    });
    let settings_commands = commands.clone();
    let connect = commands.clone();
    let state = session.clone();
    let weak = ui.as_weak();
    let a = activity.clone();
    ui.on_connect(move || {
        if let Some(ui) = weak.upgrade() {
            let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
            if matches!(*state, Session::Disconnected | Session::Error) {
                *state = state.connect();
                apply_session(&ui, *state);
                log_activity(&ui, &a, "Connection requested");
                ui.set_status("Connecting…".into());
                if connect.send(Command::Connect).is_err() {
                    *state = state.fail();
                    apply_session(&ui, *state);
                    ui.set_status("Connection queue closed".into());
                }
            }
        }
    });
    let workspace_for_send = workspace.clone();
    let send = commands.clone();
    let state = session.clone();
    let pending_send = pending.clone();
    let accepted_send = accepted.clone();
    let speech = commands.clone();
    ui.on_voice_output(move |text| {
        if !text.trim().is_empty() {
            let _ = speech.send(Command::VoiceOutput(text.to_string()));
        }
    });
    let voice = commands.clone();
    ui.on_voice_input(move || {
        let _ = voice.send(Command::VoiceInput);
    });
    let continuous = commands.clone();
    let weak = ui.as_weak();
    ui.on_continuous_voice_start(move || {
        if let Some(ui) = weak.upgrade() {
            if continuous.send(Command::ContinuousStart).is_ok() {
                ui.set_continuous_voice(true);
            }
        }
    });
    let wake = commands.clone();
    let weak = ui.as_weak();
    ui.on_wake_voice_start(move || {
        if let Some(ui) = weak.upgrade() {
            if wake.send(Command::WakeStart).is_ok() {
                ui.set_continuous_voice(true);
            }
        }
    });
    let interrupt = commands.clone();
    ui.on_interrupt_speech(move || {
        let _ = interrupt.send(Command::InterruptSpeech);
    });
    let continuous = commands.clone();
    let weak = ui.as_weak();
    ui.on_continuous_voice_stop(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_continuous_voice(false);
            let _ = continuous.send(Command::ContinuousStop);
        }
    });
    let finish = commands.clone();
    ui.on_microphone_finish(move || {
        let _ = finish.send(Command::MicrophoneFinish);
    });
    let mic_cancel = commands.clone();
    ui.on_microphone_cancel(move || {
        let _ = mic_cancel.send(Command::MicrophoneCancel);
    });
    let cancel = commands.clone();
    ui.on_cancel(move || {
        let _ = cancel.send(Command::Cancel);
    });
    let weak = ui.as_weak();
    ui.on_send(move |text| {
        if text.trim().is_empty() {
            return;
        }
        let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
        if !state.can_submit() {
            return;
        }
        *state = state.submit();
        *pending_send.lock().unwrap_or_else(|p| p.into_inner()) = Some(text.to_string());
        *accepted_send.lock().unwrap_or_else(|p| p.into_inner()) = false;
        if let Some(ui) = weak.upgrade() {
            apply_session(&ui, *state);
            ui.set_prompt("".into());
            ui.set_error_message("".into());
        }
        let command = if weak
            .upgrade()
            .map(|ui| ui.get_auto_speak())
            .unwrap_or(false)
        {
            Command::TextWithSpeech(text.to_string())
        } else {
            Command::Text(text.to_string())
        };
        if send.send(command).is_err() {
            *state = state.disconnect();
            pending_send
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take();
            if let Some(ui) = weak.upgrade() {
                apply_session(&ui, *state);
                restore_draft(&ui, &workspace_for_send, text.to_string());
                ui.set_status("Backend command queue closed".into());
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    ui.on_new_chat(move || {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_locked() {
                let mut w = w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                w.set_draft(ui.get_prompt().to_string());
                w.new_chat();
                persist(&ui, &w);
                refresh(&ui, &w);
                ui.set_prompt(w.draft().into());
                ui.set_title_draft("".into());
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    ui.on_select_chat(move |i| {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_locked() && i >= 0 {
                let mut w = w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                w.set_draft(ui.get_prompt().to_string());
                w.select(i as usize);
                persist(&ui, &w);
                refresh(&ui, &w);
                ui.set_prompt(w.draft().into());
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    ui.on_delete_chat(move || {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_locked() {
                let mut w = w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                w.delete();
                persist(&ui, &w);
                refresh(&ui, &w);
                ui.set_prompt(w.draft().into());
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    ui.on_rename_chat(move |title| {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_locked() && !title.trim().is_empty() {
                let mut w = w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                let i = w.selected;
                w.chats[i].title = workspace::title_from_text(&title, 80);
                persist(&ui, &w);
                refresh(&ui, &w);
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    let turn = Arc::new(Mutex::new(turn::Turn::default()));
    std::thread::spawn(move || {
        while let Ok(event) = events.recv() {
            let settings_commands = settings_commands.clone();
            let settings_commands = settings_commands.clone();
            let weak = weak.clone();
            let w = w.clone();
            let turn = turn.clone();
            let state = session.clone();
            let pending = pending.clone();
            let activity = activity.clone();
            let generation = generation.clone();
            let retry = retry.clone();
            let accepted = accepted.clone();
            if slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    let event = match event {
                        Event::Starting(id) => {
                            *generation.lock().unwrap_or_else(|p| p.into_inner()) = id;
                            return;
                        }
                        Event::Scoped(id, event) => {
                            if !bridge::current_generation(
                                *generation.lock().unwrap_or_else(|p| p.into_inner()),
                                id,
                            ) {
                                return;
                            }
                            *event
                        }
                        other => other,
                    };
                    match event {
                        Event::Starting(_) | Event::Scoped(_, _) => {}
                        Event::Ready => {
                            let _ = settings_commands.send(Command::GetSettings);
                            let _ = settings_commands.send(Command::ListAudioDevices);
                            let _ = settings_commands.send(Command::ListModels);
                            let _ = settings_commands.send(Command::ListAgents);
                            log_activity(&ui, &activity, "Backend ready");
                            let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
                            *state = state.connected();
                            apply_session(&ui, *state);
                        }
                        Event::Disconnected => {
                            ui.set_continuous_voice(false);
                            ui.set_audio_device_count(0);
                            ui.set_agents(ModelRc::new(VecModel::from(Vec::<AgentRow>::new())));
                            ui.set_memory_text("".into());
                            ui.set_managed_rows("".into());
                            ui.set_memory_token("".into());
                            ui.set_approval_token("".into());
                            ui.set_approval_tool("".into());
                            ui.set_approval_message("".into());
                            ui.set_voice_state("idle".into());
                            *retry.lock().unwrap_or_else(|p| p.into_inner()) = false;
                            log_activity(
                                &ui,
                                &activity,
                                "Backend disconnected; incomplete reply discarded",
                            );
                            let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
                            *state = state.disconnect();
                            turn.lock().unwrap_or_else(|p| p.into_inner()).discard();
                            if let Some(text) =
                                pending.lock().unwrap_or_else(|p| p.into_inner()).take()
                            {
                                if restore_draft(&ui, &w, text) {
                                    *retry.lock().unwrap_or_else(|p| p.into_inner()) =
                                        *accepted.lock().unwrap_or_else(|p| p.into_inner());
                                }
                            }
                            ui.set_streaming_text("".into());
                            apply_session(&ui, *state);
                        }
                        Event::VoiceDone => ui.set_voice_state("idle".into()),
                        Event::Approval(token, tool, message) => {
                            ui.set_approval_token(token.into());
                            ui.set_approval_tool(tool.into());
                            ui.set_approval_message(message.into());
                            ui.set_approval_result("".into());
                            let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
                            *state = state.needs_approval();
                            apply_session(&ui, *state);
                            log_activity(&ui, &activity, "Tool approval requested");
                        }
                        Event::ApprovalCleared => {
                            ui.set_approval_token("".into());
                            ui.set_approval_tool("".into());
                            ui.set_approval_message("".into());
                        }
                        Event::SpeechLanguage(language) => ui.set_speech_language(language.into()),
                        Event::ProviderModels(lmstudio, ollama) => {
                            ui.set_lmstudio_models(lmstudio.into());
                            ui.set_ollama_models(ollama.into());
                        }
                        Event::ScreenResult(data) => {
                            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&data) {
                                if let Some(c) = value.get("confirmation") {
                                    ui.set_computer_token(c["token"].as_str().unwrap_or("").into());
                                    ui.set_computer_preview(c.to_string().into());
                                } else {
                                    ui.set_computer_token("".into());
                                }
                            }
                            ui.set_screen_result(data.into());
                        }
                        Event::SaarthiResult(data) => {
                            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&data) {
                                if let Some(c) = value.get("confirmation") {
                                    ui.set_saarthi_token(c["token"].as_str().unwrap_or("").into());
                                    ui.set_saarthi_preview(c["preview"].to_string().into());
                                } else {
                                    ui.set_saarthi_token("".into());
                                }
                            }
                            ui.set_saarthi_status(saarthi_label(&data).into());
                        }
                        Event::Memory(text) => ui.set_memory_text(text.into()),
                        Event::Agents(rows) => ui.set_agents(ModelRc::new(VecModel::from(
                            rows.into_iter()
                                .map(|(name, kind, status, hint)| AgentRow {
                                    name: name.into(),
                                    kind: kind.into(),
                                    status: status.into(),
                                    hint: hint.into(),
                                })
                                .collect::<Vec<_>>(),
                        ))),
                        Event::MemoryPrivacy(enabled) => {
                            ui.set_memory_enabled(enabled);
                            ui.set_managed_rows("".into());
                            ui.set_memory_token("".into());
                        }
                        Event::ManagedMemory(rows) => {
                            ui.set_managed_rows(rows.into());
                            ui.set_memory_token("".into());
                        }
                        Event::MemoryConfirmation(token, preview) => {
                            ui.set_memory_token(token.into());
                            ui.set_memory_confirmation(preview.into());
                        }
                        Event::AudioSelection(input, output) => ui.set_status(
                            format!(
                                "Audio selection applied: input {}, output {}",
                                input.map_or("default".to_string(), |i| i.to_string()),
                                output.map_or("default".to_string(), |i| i.to_string())
                            )
                            .into(),
                        ),
                        Event::AudioDevices(devices) => {
                            let mut input_ids = vec![-1];
                            let mut output_ids = vec![-1];
                            let mut input_names = vec![slint::SharedString::from("System default")];
                            let mut output_names =
                                vec![slint::SharedString::from("System default")];
                            for (id, name, is_input, is_output) in &devices {
                                let Ok(id) = i32::try_from(*id) else {
                                    continue;
                                };
                                if id < 0 {
                                    continue;
                                }
                                if *is_input {
                                    input_ids.push(id);
                                    input_names.push(name.as_str().into());
                                }
                                if *is_output {
                                    output_ids.push(id);
                                    output_names.push(name.as_str().into());
                                }
                            }
                            ui.set_audio_input_ids(ModelRc::new(VecModel::from(input_ids)));
                            ui.set_audio_input_names(ModelRc::new(VecModel::from(input_names)));
                            ui.set_audio_output_ids(ModelRc::new(VecModel::from(output_ids)));
                            ui.set_audio_output_names(ModelRc::new(VecModel::from(output_names)));
                            ui.set_audio_device_count(devices.len() as i32);
                            ui.set_status(if devices.is_empty() {
                                "No audio devices available".into()
                            } else {
                                format!("Audio devices available: {}", devices.len()).into()
                            });
                        }
                        Event::VoiceTranscript(t) => {
                            ui.set_voice_state("idle".into());
                            if !t.trim().is_empty() {
                                let existing = ui.get_prompt().to_string();
                                let combined = if existing.trim().is_empty() {
                                    t
                                } else {
                                    format!("{} {}", existing.trim_end(), t)
                                };
                                ui.set_prompt(combined.clone().into());
                                let mut workspace = w.lock().unwrap_or_else(|p| p.into_inner());
                                workspace.set_draft(combined);
                                persist(&ui, &workspace);
                            }
                        }
                        Event::Status(t) => {
                            match t.as_str() {
                                "Listening" | "Waiting for Hey JARVIS" => {
                                    ui.set_voice_state("listening".into())
                                }
                                "Continuous voice stopped" => {
                                    ui.set_continuous_voice(false);
                                    ui.set_voice_state("idle".into());
                                }
                                "Transcribing" => ui.set_voice_state("transcribing".into()),
                                "Speaking" => ui.set_voice_state("speaking".into()),
                                "Microphone cancelled" | "No speech recognized" => {
                                    ui.set_voice_state("idle".into())
                                }
                                _ => {}
                            }
                            if is_connection_error(&t) {
                                let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
                                *state = state.fail();
                                apply_session(&ui, *state);
                                log_activity(&ui, &activity, "Backend connection error");
                            } else if state.lock().unwrap_or_else(|p| p.into_inner()).label()
                                == "Working"
                                && !matches!(
                                    t.as_str(),
                                    "Listening" | "Transcribing" | "Speaking" | "Cancelling"
                                )
                            {
                                ui.set_error_message(t.into());
                            }
                        }
                        Event::Accepted(t) => {
                            *accepted.lock().unwrap_or_else(|p| p.into_inner()) = true;
                            turn.lock().unwrap_or_else(|p| p.into_inner()).discard();
                            ui.set_streaming_text("".into());
                            log_activity(&ui, &activity, "Request accepted");
                            let mut w = w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                            w.set_draft(String::new());
                            if *retry.lock().unwrap_or_else(|p| p.into_inner()) {
                                w.append_retry(t);
                            } else {
                                w.append("YOU", t);
                            }
                            persist(&ui, &w);
                            refresh(&ui, &w);
                        }
                        Event::Rejected(t, r) => {
                            *retry.lock().unwrap_or_else(|p| p.into_inner()) = false;
                            log_activity(&ui, &activity, "Request rejected");
                            pending.lock().unwrap_or_else(|p| p.into_inner()).take();
                            let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
                            *state = state.complete();
                            apply_session(&ui, *state);
                            restore_draft(&ui, &w, t);
                            ui.set_status(r.into());
                        }
                        Event::Delta(t) => {
                            let mut turn = turn.lock().unwrap_or_else(|p| p.into_inner());
                            turn.delta(&t);
                            ui.set_streaming_text(turn.preview().into());
                        }
                        Event::Replace(t) => {
                            let mut turn = turn.lock().unwrap_or_else(|p| p.into_inner());
                            turn.replace(&t);
                            ui.set_streaming_text(turn.preview().into());
                        }
                        Event::Reply(t) => {
                            let mut turn = turn.lock().unwrap_or_else(|p| p.into_inner());
                            turn.reply(&t);
                            ui.set_streaming_text(turn.preview().into());
                        }
                        event @ (Event::Cancelled | Event::Failed) => {
                            ui.set_voice_state("idle".into());
                            let failed = matches!(event, Event::Failed);
                            *retry.lock().unwrap_or_else(|p| p.into_inner()) = false;
                            pending.lock().unwrap_or_else(|p| p.into_inner()).take();
                            turn.lock().unwrap_or_else(|p| p.into_inner()).discard();
                            let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
                            *state = if failed {
                                state.fail()
                            } else {
                                state.complete()
                            };
                            ui.set_streaming_text("".into());
                            log_activity(
                                &ui,
                                &activity,
                                if failed {
                                    "Request failed; partial reply discarded"
                                } else {
                                    "Request cancelled; partial reply discarded"
                                },
                            );
                            apply_session(&ui, *state);
                            ui.set_status(
                                if failed {
                                    "Backend request failed"
                                } else {
                                    "Request cancelled"
                                }
                                .into(),
                            );
                        }
                        Event::Done => {
                            ui.set_voice_state("idle".into());
                            *retry.lock().unwrap_or_else(|p| p.into_inner()) = false;
                            log_activity(&ui, &activity, "Request completed");
                            pending.lock().unwrap_or_else(|p| p.into_inner()).take();
                            let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
                            *state = state.complete();
                            let completed = turn.lock().unwrap_or_else(|p| p.into_inner()).finish();
                            if let Some(t) = completed {
                                let mut w =
                                    w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                                w.append("JARVIS", t);
                                persist(&ui, &w);
                                refresh(&ui, &w);
                            }
                            ui.set_streaming_text("".into());
                            apply_session(&ui, *state);
                        }
                    }
                }
            })
            .is_err()
            {
                break;
            }
        }
    });
    // Keep the timer alive for the entire event loop; reduced motion disables pulses.
    let reactor_timer = slint::Timer::default();
    let reactor_ui = ui.as_weak();
    let reactor_hud = hud.as_weak();
    reactor_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(600),
        move || {
            if let Some(ui) = reactor_ui.upgrade() {
                let animated = (ui.get_busy()
                    || ui.get_connection_state() == "Error"
                    || (ui.get_connection_state() == "Connected"
                        && ui.get_voice_state() == "idle"))
                    && !ui.get_reduce_motion();
                let next = animated && !ui.get_reactor_phase();
                ui.set_reactor_phase(next);
                if let Some(hud) = reactor_hud.upgrade() {
                    hud.set_status(ui.get_connection_state());
                    hud.set_ready(ui.get_ready());
                    hud.set_busy(ui.get_busy());
                    hud.set_locked(ui.get_locked());
                    hud.set_error(ui.get_connection_state() == "Error");
                    hud.set_voice_state(ui.get_voice_state());
                    hud.set_reduced_motion(ui.get_reduce_motion());
                    hud.set_phase(next);
                }
            }
        },
    );
    ui.invoke_connect();
    let result = ui.run();
    draft_timer.stop();
    {
        let w = workspace.lock().unwrap_or_else(|p| p.into_inner());
        persist(&ui, &w);
    }
    reactor_timer.stop();
    let _ = commands.send(Command::Shutdown);
    result
}
