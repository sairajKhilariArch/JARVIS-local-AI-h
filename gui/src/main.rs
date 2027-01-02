mod activity;
mod bridge;
mod dock;
mod history;
mod markdown;
mod queue;
mod session;
mod settings;
mod turn;
mod workspace;
// Conversation storage is owned by the Rust workspace.

use bridge::{Command, Event};
use queue::MessageQueue;
use session::Session;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::{mpsc, Arc, Mutex};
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
fn message_blocks(source: &str) -> ModelRc<MessageBlock> {
    ModelRc::new(VecModel::from(
        markdown::blocks(source)
            .into_iter()
            .map(|block| MessageBlock {
                kind: block.kind.into(),
                text: block.text.into(),
                language: block.language.into(),
                level: block.level,
            })
            .collect::<Vec<_>>(),
    ))
}
fn context_usage(messages: &[history::Message]) -> (String, i32) {
    let chars: usize = messages
        .iter()
        .map(|message| message.content.chars().count())
        .sum();
    let tokens = (chars + 3) / 4;
    let limit: usize = 8192;
    let percent = (tokens.min(limit) * 100) / limit;
    (format!("{tokens} / {limit} tokens ({percent}%)"), percent as i32)
}
fn refresh(ui: &MainWindow, w: &Workspace) {
    let chat = &w.chats[w.selected];
    let filter = ui.get_chat_filter_query().trim().to_lowercase();
    let terms: Vec<&str> = filter.split_whitespace().collect();
    let mut messages = Vec::new();
    let mut minimap = Vec::new();
    let mut minimap_positions = Vec::new();
    for message in &chat.messages {
        let haystack = format!("{} {}", message.role, message.content).to_lowercase();
        let matches = terms.is_empty() || terms.iter().all(|term| haystack.contains(term));
        if !matches {
            continue;
        }
        messages.push(ChatMessage {
            role: message.role.clone().into(),
            content: message.content.clone().into(),
            display: markdown::display(&message.content).into(),
            blocks: message_blocks(&message.content),
        });
        if message.role == "YOU" {
            let clean: String = message.content.split_whitespace().collect::<Vec<_>>().join(" ");
            minimap_positions.push(messages.len() - 1);
            minimap.push(MinimapItem {
                preview: clean.into(),
                fraction: 0.0,
            });
        }
    }
    let filtered_count = messages.len();
    for (index, item) in minimap.iter_mut().enumerate() {
        item.fraction = if filtered_count == 0 {
            0.0
        } else {
            (minimap_positions[index] as f32 + 0.5) / filtered_count as f32
        };
    }
    ui.set_messages(ModelRc::new(VecModel::from(messages)));
    ui.set_minimap_items(ModelRc::new(VecModel::from(minimap)));
    ui.set_chat_filter_active(!terms.is_empty());
    ui.set_chat_filter_count(if terms.is_empty() {
        0
    } else {
        filtered_count as i32
    });
    ui.set_chat_temporary(chat.temporary);
    let (context_label, context_percent) = context_usage(&chat.messages);
    ui.set_chat_context_label(context_label.into());
    ui.set_chat_context_percent(context_percent);
    ui.set_chat_message_count(chat.messages.len() as i32);
    ui.set_chat_titles(ModelRc::new(VecModel::from(
        w.chats
            .iter()
            .map(|c| slint::SharedString::from(c.title.clone()))
            .collect::<Vec<_>>(),
    )));
    ui.set_chat_temporary_flags(ModelRc::new(VecModel::from(
        w.chats.iter().map(|c| c.temporary).collect::<Vec<_>>(),
    )));
    let metadata = w.chat_list_metadata();
    ui.set_chat_timestamps(ModelRc::new(VecModel::from(
        metadata
            .iter()
            .map(|(timestamp, _, _)| slint::SharedString::from(timestamp.clone()))
            .collect::<Vec<_>>(),
    )));
    ui.set_chat_index(w.selected as i32);
    ui.set_chat_scroll_token(ui.get_chat_scroll_token() + 1);
    search(ui, w, &ui.get_search_query());
}
fn refresh_dock(ui: &MainWindow, layout: &dock::DockLayout) {
    let make = |view: &dock::DockViewState| DockView {
        id: view.id.clone().into(),
        title: view.title.clone().into(),
        location: view.location.as_str().into(),
        visible: view.visible,
        collapsed: view.collapsed,
        order_index: layout
            .views
            .iter()
            .filter(|other| other.location == view.location && other.order < view.order)
            .count() as i32,
        order_count: layout
            .views
            .iter()
            .filter(|other| other.location == view.location)
            .count() as i32,
    };
    let mut all: Vec<&dock::DockViewState> = layout.views.iter().collect();
    all.sort_by_key(|view| (view.location.rank(), view.order));
    ui.set_dock_views(ModelRc::new(VecModel::from(
        all.into_iter().map(make).collect::<Vec<_>>(),
    )));
    let container = |location: dock::DockLocation| {
        let mut views: Vec<&dock::DockViewState> = layout
            .views
            .iter()
            .filter(|view| view.location == location && view.visible && !view.collapsed)
            .collect();
        views.sort_by_key(|view| view.order);
        ModelRc::new(VecModel::from(
            views.into_iter().map(make).collect::<Vec<_>>(),
        ))
    };
    ui.set_dock_left_views(container(dock::DockLocation::Left));
    ui.set_dock_right_views(container(dock::DockLocation::Right));
    ui.set_dock_bottom_views(container(dock::DockLocation::Bottom));
    ui.set_dock_left_width(layout.sizes.left);
    ui.set_dock_right_width(layout.sizes.right);
    ui.set_dock_conversations_visible(
        layout
            .views
            .iter()
            .any(|view| view.id == "conversations" && view.visible && !view.collapsed),
    );
    let bottom: Vec<&dock::DockViewState> = layout
        .views
        .iter()
        .filter(|view| view.location == dock::DockLocation::Bottom && view.visible && !view.collapsed)
        .collect();
    let height = if bottom.is_empty() {
        0
    } else {
        layout.sizes.bottom
    };
    ui.set_dock_bottom_height(height);
}
fn persist_dock(ui: &MainWindow, layout: &dock::DockLayout) {
    if let Err(error) = dock::save(layout) {
        ui.set_status(format!("Dock layout save failed: {error}").into());
    }
    refresh_dock(ui, layout);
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
fn pick_file(filter: &str) -> String {
    let safe = filter.replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.OpenFileDialog; $d.Filter='{safe}'; if($d.ShowDialog() -eq 'OK'){{$d.FileName}}"
    );
    match std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-Command", &script])
        .output()
    {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }
        _ => String::new(),
    }
}
fn save_file(default_name: &str, filter: &str) -> String {
    let safe_name = default_name.replace('\'', "''");
    let safe_filter = filter.replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.SaveFileDialog; $d.FileName='{safe_name}'; $d.Filter='{safe_filter}'; if($d.ShowDialog() -eq 'OK'){{$d.FileName}}"
    );
    match std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-Command", &script])
        .output()
    {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }
        _ => String::new(),
    }
}
fn refresh_queue(ui: &MainWindow, q: &Arc<Mutex<MessageQueue>>) {
    let q = q.lock().unwrap_or_else(|p| p.into_inner());
    ui.set_queue_count(q.len() as i32);
    ui.set_queue_preview(q.preview().into());
}
fn flush_queue(
    ui: &MainWindow,
    state: &Arc<Mutex<Session>>,
    queue: &Arc<Mutex<MessageQueue>>,
    commands: &mpsc::Sender<Command>,
    pending: &Arc<Mutex<Option<String>>>,
    accepted: &Arc<Mutex<bool>>,
) -> bool {
    let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
    if !state.can_submit() {
        return false;
    }
    let Some(text) = queue.lock().unwrap_or_else(|p| p.into_inner()).pop() else {
        return false;
    };
    *state = state.submit();
    *pending.lock().unwrap_or_else(|p| p.into_inner()) = Some(text.clone());
    *accepted.lock().unwrap_or_else(|p| p.into_inner()) = false;
    apply_session(ui, *state);
    let command = if ui.get_auto_speak() {
        Command::TextWithSpeech(text.clone())
    } else {
        Command::Text(text.clone())
    };
    if commands.send(command).is_err() {
        *state = state.disconnect();
        pending.lock().unwrap_or_else(|p| p.into_inner()).take();
        queue
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push_front(text);
        apply_session(ui, *state);
        ui.set_status("Backend command queue closed".into());
        refresh_queue(ui, queue);
        return false;
    }
    refresh_queue(ui, queue);
    true
}
fn voice_rows(
    rows: Vec<(String, String)>,
    selected: &str,
) -> (ModelRc<slint::SharedString>, ModelRc<slint::SharedString>, i32) {
    let mut names = Vec::new();
    let mut ids = Vec::new();
    let mut row = 0i32;
    for (index, (id, name)) in rows.into_iter().enumerate() {
        if id == selected {
            row = index as i32;
        }
        ids.push(slint::SharedString::from(id));
        names.push(slint::SharedString::from(name));
    }
    (
        ModelRc::new(VecModel::from(names)),
        ModelRc::new(VecModel::from(ids)),
        row,
    )
}
fn main() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .with_winit_window_attributes_hook(|attrs| {
            // Only the HUD window is transparent, frameless, and always-on-top.
            // The main window keeps normal decorations and stacking.
            if attrs.title == "J.A.R.V.I.S. | HUD" {
                attrs
                    .with_transparent(true)
                    .with_decorations(false)
                    .with_window_level(slint::winit_030::winit::window::WindowLevel::AlwaysOnTop)
            } else {
                attrs
            }
        })
        .select()
        .ok();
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
    let ui_weak = ui.as_weak();
    ui.on_pick_workspace_folder(move || {
        // Run PowerShell folder browser dialog on a background thread.
        let ui_weak = ui_weak.clone();
        std::thread::spawn(move || {
            let output = std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-Command",
                    "Add-Type -AssemblyName System.Windows.Forms; \
                     $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
                     $d.Description = 'Select a folder for the workspace'; \
                     $d.ShowNewFolderButton = $false; \
                     if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $d.SelectedPath }",
                ])
                .output();
            if let Ok(out) = output {
                let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !path.is_empty() {
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.set_workspace_folder(path.into());
                    }
                }
            }
        });
    });
    let ui_weak2 = ui.as_weak();
    ui.on_use_workspace_folder(move || {
        if let Some(ui) = ui_weak2.upgrade() {
            let folder = ui.get_workspace_folder();
            if !folder.is_empty() {
                ui.invoke_send(format!("Use folder: {}", folder).into());
            }
        }
    });
    let main_weak = ui.as_weak();
    let main_weak_for_connect = main_weak.clone();
    hud.on_connect(move || {
        if let Some(ui) = main_weak_for_connect.upgrade() {
            ui.invoke_connect();
        }
    });
    let hud_weak = hud.as_weak();
    let hud_weak_for_dismiss = hud_weak.clone();
    hud.on_dismiss(move || {
        if let Some(hud) = hud_weak_for_dismiss.upgrade() {
            let _ = hud.hide();
        }
    });
    let hud_weak_for_send = hud.as_weak();
    let main_weak_for_send = main_weak.clone();
    hud.on_send(move |text| {
        if let (Some(hud), Some(ui)) = (hud_weak_for_send.upgrade(), main_weak_for_send.upgrade()) {
            ui.invoke_send(text);
            hud.set_prompt("".into());
        }
    });
    let main_weak_for_voice = main_weak.clone();
    hud.on_voice_input(move || {
        if let Some(ui) = main_weak_for_voice.upgrade() {
            ui.invoke_voice_input();
        }
    });
    let main_weak_for_model = main_weak.clone();
    hud.on_select_model(move |model| {
        if let Some(ui) = main_weak_for_model.upgrade() {
            ui.invoke_select_model(model);
        }
    });
    let main_weak_for_chat = main_weak.clone();
    hud.on_select_chat(move |index| {
        if let Some(ui) = main_weak_for_chat.upgrade() {
            ui.invoke_select_chat(index);
        }
    });
    let main_weak_for_newchat = main_weak.clone();
    hud.on_new_chat(move || {
        if let Some(ui) = main_weak_for_newchat.upgrade() {
            ui.invoke_new_chat();
        }
    });
    let main_weak_for_voice_sel = main_weak.clone();
    hud.on_select_voice(move |id| {
        if let Some(ui) = main_weak_for_voice_sel.upgrade() {
            ui.invoke_select_language_voice("en".into(), id);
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
    let dock_layout = Arc::new(Mutex::new(dock::load()));
    {
        let layout = dock_layout
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        refresh_dock(&ui, &layout);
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
    let queue = Arc::new(Mutex::new(MessageQueue::default()));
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
        let _ = privacy_commands.send(Command::ManageMemory(
            "list".into(),
            String::new(),
            String::new(),
            0,
        ));
    });
    let tool_commands = commands.clone();
    ui.on_refresh_tools(move || {
        let _ = tool_commands.send(Command::ListTools);
    });
    let task_commands = commands.clone();
    ui.on_refresh_tasks(move || {
        let _ = task_commands.send(Command::GetTaskPlan);
    });
    let attach_commands = commands.clone();
    let attach_ui = ui.as_weak();
    ui.on_attach_file(move || {
        if attach_ui.upgrade().is_none() {
            return;
        }
        let commands = attach_commands.clone();
        std::thread::spawn(move || {
            let path = pick_file(
                "Text and code|*.txt;*.md;*.py;*.json;*.rs;*.js;*.ts;*.html;*.css;*.toml;*.yaml;*.yml;*.log;*.csv;*.bat;*.sh;*.sql|All files|*.*",
            );
            if !path.is_empty() {
                let _ = commands.send(Command::ReadAttachment(path));
            }
        });
    });
    let clear_queue_commands = queue.clone();
    let clear_queue_ui = ui.as_weak();
    ui.on_clear_queue(move || {
        if let Some(ui) = clear_queue_ui.upgrade() {
            clear_queue_commands
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clear();
            refresh_queue(&ui, &clear_queue_commands);
        }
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
    let picker_commands = commands.clone();
    ui.on_pick_image(move || {
        if picker_ui.upgrade().is_none() {
            return;
        }
        let weak = picker_ui.clone();
        let commands = picker_commands.clone();
        std::thread::spawn(move || {
            let path = pick_file("Images|*.png;*.jpg;*.jpeg;*.webp");
            if path.is_empty() {
                return;
            }
            let shown = path.clone();
            let _ = weak.upgrade_in_event_loop(move |ui| ui.set_image_path_value(shown.into()));
            let _ = commands.send(Command::ScreenAction(
                "vision_image".into(),
                path,
                "Describe this image".into(),
            ));
        });
    });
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
        let _ = model_commands.send(Command::ListModelOptions);
    });
    let filter_ui = ui.as_weak();
    let filter_workspace = workspace.clone();
    ui.on_filter_messages(move |value| {
        if let Some(ui) = filter_ui.upgrade() {
            ui.set_chat_filter_query(value);
            let w = filter_workspace.lock().unwrap_or_else(|p| p.into_inner());
            refresh(&ui, &w);
        }
    });
    let export_ui = ui.as_weak();
    let export_workspace = workspace.clone();
    ui.on_export_chat(move |format| {
        let Some(ui) = export_ui.upgrade() else {
            return;
        };
        let (name, content) = {
            let w = export_workspace.lock().unwrap_or_else(|p| p.into_inner());
            match w.export_selected_as(&format) {
                Ok(value) => value,
                Err(e) => {
                    ui.set_status(e.into());
                    return;
                }
            }
        };
        let filter = match format.as_str() {
            "md" => "Markdown|*.md",
            "txt" => "Text|*.txt",
            "json" => "JSON|*.json",
            "html" => "HTML|*.html",
            _ => "All files|*.*",
        };
        let weak = export_ui.clone();
        std::thread::spawn(move || {
            let path = save_file(&name, filter);
            if path.is_empty() {
                return;
            }
            let message = match std::fs::write(&path, content) {
                Ok(()) => format!("Chat exported: {path}"),
                Err(e) => format!("Export failed: {e}"),
            };
            let _ = weak.upgrade_in_event_loop(move |ui| ui.set_status(message.into()));
        });
    });
    let model_select_commands = commands.clone();
    ui.on_select_model(move |id| {
        if !id.trim().is_empty() {
            let _ = model_select_commands.send(Command::SetModel(id.to_string()));
        }
    });
    let memory_commands = commands.clone();
    ui.on_save_memory_context(move |enabled| {
        let _ = memory_commands.send(Command::SetMemoryContext(enabled));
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
    let engine_commands = commands.clone();
    ui.on_select_speech_engine(move |engine| {
        if !engine.is_empty() {
            let _ = engine_commands.send(Command::SetSpeechEngine(engine.to_string()));
        }
    });
    let voice_commands = commands.clone();
    ui.on_select_language_voice(move |language, voice| {
        if !language.is_empty() && !voice.is_empty() {
            let _ = voice_commands.send(Command::SetVoice(language.to_string(), voice.to_string()));
        }
    });
    let preview_commands = commands.clone();
    ui.on_preview_language_voice(move |language, voice| {
        if !language.is_empty() && !voice.is_empty() {
            let _ = preview_commands.send(Command::PreviewVoice(language.to_string(), voice.to_string()));
        }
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
    let queue_send = queue.clone();
    let activity_send = activity.clone();
    ui.on_send(move |text| {
        let text = text.to_string();
        if text.trim().is_empty() {
            return;
        }
        let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
        let can_queue = matches!(*state, Session::Working | Session::NeedsApproval);
        if !state.can_submit() && !can_queue {
            return;
        }
        if can_queue {
            drop(state);
            queue_send
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .push(text);
            if let Some(ui) = weak.upgrade() {
                {
                    let mut w = workspace_for_send.lock().unwrap_or_else(|p| p.into_inner());
                    w.set_draft(String::new());
                    persist(&ui, &w);
                }
                ui.set_prompt("".into());
                refresh_queue(&ui, &queue_send);
                log_activity(&ui, &activity_send, "Message queued");
            }
            return;
        }
        *state = state.submit();
        *pending_send.lock().unwrap_or_else(|p| p.into_inner()) = Some(text.clone());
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
            Command::TextWithSpeech(text.clone())
        } else {
            Command::Text(text.clone())
        };
        if send.send(command).is_err() {
            *state = state.disconnect();
            pending_send
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take();
            if let Some(ui) = weak.upgrade() {
                apply_session(&ui, *state);
                restore_draft(&ui, &workspace_for_send, text);
                ui.set_status("Backend command queue closed".into());
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    let temp_commands = commands.clone();
    ui.on_new_chat(move || {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_locked() {
                let mut w = w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                w.set_draft(ui.get_prompt().to_string());
                w.new_chat();
                persist(&ui, &w);
                ui.set_chat_filter_query("".into());
                ui.set_chat_filter_open(false);
                ui.set_export_open(false);
                ui.set_chat_menu_open(false);
                refresh(&ui, &w);
                ui.set_prompt(w.draft().into());
                ui.set_title_draft("".into());
                let _ = temp_commands.send(Command::SetTemporaryChat(w.chats[w.selected].temporary));
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    let temp_commands = commands.clone();
    ui.on_new_temporary_chat(move || {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_locked() {
                let mut w = w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                w.set_draft(ui.get_prompt().to_string());
                w.new_temporary_chat();
                persist(&ui, &w);
                ui.set_chat_filter_query("".into());
                ui.set_chat_filter_open(false);
                ui.set_export_open(false);
                ui.set_chat_menu_open(false);
                refresh(&ui, &w);
                ui.set_prompt(w.draft().into());
                ui.set_title_draft("".into());
                ui.set_page("Chat".into());
                let _ = temp_commands.send(Command::SetTemporaryChat(w.chats[w.selected].temporary));
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    let temp_commands = commands.clone();
    ui.on_select_chat(move |i| {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_locked() && i >= 0 {
                let mut w = w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                w.set_draft(ui.get_prompt().to_string());
                w.select(i as usize);
                persist(&ui, &w);
                ui.set_chat_filter_query("".into());
                ui.set_chat_filter_open(false);
                ui.set_export_open(false);
                ui.set_chat_menu_open(false);
                refresh(&ui, &w);
                ui.set_prompt(w.draft().into());
                let _ = temp_commands.send(Command::SetTemporaryChat(w.chats[w.selected].temporary));
            }
        }
    });
    let weak = ui.as_weak();
    let w = workspace.clone();
    let temp_commands = commands.clone();
    ui.on_delete_chat(move || {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_locked() {
                let mut w = w.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                w.delete();
                persist(&ui, &w);
                ui.set_chat_filter_query("".into());
                ui.set_chat_filter_open(false);
                ui.set_export_open(false);
                ui.set_chat_menu_open(false);
                refresh(&ui, &w);
                ui.set_prompt(w.draft().into());
                let _ = temp_commands.send(Command::SetTemporaryChat(w.chats[w.selected].temporary));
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
    let layout_state = dock_layout.clone();
    ui.on_dock_set_visibility(move |id, visible| {
        if let Some(ui) = weak.upgrade() {
            let mut layout = layout_state.lock().unwrap_or_else(|p| p.into_inner());
            if layout.set_visible(&id, visible) {
                persist_dock(&ui, &layout);
            }
        }
    });
    let weak = ui.as_weak();
    let layout_state = dock_layout.clone();
    ui.on_dock_set_collapsed(move |id, collapsed| {
        if let Some(ui) = weak.upgrade() {
            let mut layout = layout_state.lock().unwrap_or_else(|p| p.into_inner());
            if layout.set_collapsed(&id, collapsed) {
                persist_dock(&ui, &layout);
            }
        }
    });
    let weak = ui.as_weak();
    let layout_state = dock_layout.clone();
    ui.on_dock_move_view(move |id, location| {
        if let Some(ui) = weak.upgrade() {
            let target = match location.as_str() {
                "left" => Some(dock::DockLocation::Left),
                "right" => Some(dock::DockLocation::Right),
                "bottom" => Some(dock::DockLocation::Bottom),
                _ => None,
            };
            if let Some(target) = target {
                let mut layout = layout_state.lock().unwrap_or_else(|p| p.into_inner());
                if layout.move_to_location(&id, target) {
                    persist_dock(&ui, &layout);
                }
            }
        }
    });
    let weak = ui.as_weak();
    let layout_state = dock_layout.clone();
    ui.on_dock_reorder_view(move |id, target_index| {
        if let Some(ui) = weak.upgrade() {
            if target_index < 0 {
                return;
            }
            let mut layout = layout_state.lock().unwrap_or_else(|p| p.into_inner());
            if layout.reorder_view(&id, target_index as usize) {
                persist_dock(&ui, &layout);
            }
        }
    });
    let weak = ui.as_weak();
    let layout_state = dock_layout.clone();
    ui.on_dock_drop_view(move |drag_id, target_id| {
        if let Some(ui) = weak.upgrade() {
            let mut layout = layout_state.lock().unwrap_or_else(|p| p.into_inner());
            if layout.drop_before(&drag_id, &target_id) {
                persist_dock(&ui, &layout);
            }
        }
    });
    let weak = ui.as_weak();
    let layout_state = dock_layout.clone();
    ui.on_dock_reset_layout(move || {
        if let Some(ui) = weak.upgrade() {
            let mut layout = layout_state.lock().unwrap_or_else(|p| p.into_inner());
            *layout = dock::DockLayout::default();
            let _ = dock::reset();
            persist_dock(&ui, &layout);
        }
    });
    let weak = ui.as_weak();
    let layout_state = dock_layout.clone();
    ui.on_dock_splitter_drag_start(move |rail, pressed| {
        if let Some(ui) = weak.upgrade() {
            ui.set_dock_splitter_dragging(rail.clone());
            let layout = layout_state.lock().unwrap_or_else(|p| p.into_inner());
            let size = match rail.as_str() {
                "left" => layout.sizes.left,
                "right" => layout.sizes.right,
                "bottom" => layout.sizes.bottom,
                _ => 0,
            };
            ui.set_dock_splitter_drag_start_size(size);
            ui.set_dock_splitter_drag_pressed_x(pressed);
            // Freeze the splitter position during drag so mouse tracking
            // stays correct while the panel resizes in real time.
            if rail.as_str() == "left" {
                ui.set_dock_splitter_frozen_x(ui.get_dock_left_width() - 6);
            }
        }
    });
    let weak = ui.as_weak();
    let layout_state = dock_layout.clone();
    ui.on_dock_splitter_drag(move |rail, delta| {
        if let Some(ui) = weak.upgrade() {
            let start_size = ui.get_dock_splitter_drag_start_size();
            let signed_delta = match rail.as_str() {
                "right" => -delta,
                "bottom" => -delta,
                _ => delta,
            };
            let new_size = start_size + signed_delta;
            let mut layout = layout_state.lock().unwrap_or_else(|p| p.into_inner());
            let location = match rail.as_str() {
                "left" => Some(dock::DockLocation::Left),
                "right" => Some(dock::DockLocation::Right),
                "bottom" => Some(dock::DockLocation::Bottom),
                _ => None,
            };
            if let Some(location) = location {
                if layout.set_rail_size(location, new_size) {
                    let _ = dock::save(&layout);
                    // Update the UI in real-time so the panel resizes as the
                    // mouse moves, not only after the drag ends.
                    match location {
                        dock::DockLocation::Left => ui.set_dock_left_width(layout.sizes.left),
                        dock::DockLocation::Right => ui.set_dock_right_width(layout.sizes.right),
                        dock::DockLocation::Bottom => ui.set_dock_bottom_height(layout.sizes.bottom),
                    }
                }
            }
        }
    });
    let weak = ui.as_weak();
    let layout_state = dock_layout.clone();
    ui.on_dock_splitter_drag_finish(move |_rail| {
        if let Some(ui) = weak.upgrade() {
            ui.set_dock_splitter_dragging("".into());
            let layout = layout_state.lock().unwrap_or_else(|p| p.into_inner());
            refresh_dock(&ui, &layout);
        }
    });
    let dock_transfer = ui.global::<DockTransferApi>();

    dock_transfer.on_make_transfer(|view_id| slint::DataTransfer::from(view_id));
    dock_transfer.on_read_transfer(|transfer| transfer.plain_text().unwrap_or_default());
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
            let session_arc = session.clone();
            let queue_events = queue.clone();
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
                            let _ = settings_commands.send(Command::ListModelOptions);
                            let temporary = {
                                let guard = w.lock().unwrap_or_else(|p| p.into_inner());
                                guard.chats[guard.selected].temporary
                            };
                            let _ = settings_commands.send(Command::SetTemporaryChat(temporary));
                            let _ = settings_commands.send(Command::ListAgents);
                            let _ = settings_commands.send(Command::ListTools);
                            let _ = settings_commands.send(Command::GetTaskPlan);
                            log_activity(&ui, &activity, "Backend ready");
                            let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
                            *state = state.connected();
                            apply_session(&ui, *state);
                            drop(state);
                            refresh_queue(&ui, &queue_events);
                            flush_queue(
                                &ui,
                                &session_arc,
                                &queue_events,
                                &settings_commands,
                                &pending,
                                &accepted,
                            );
                        }
                        Event::Disconnected => {
                            ui.set_continuous_voice(false);
                            ui.set_audio_device_count(0);
                            ui.set_agents(ModelRc::new(VecModel::from(Vec::<AgentRow>::new())));
                            ui.set_tools(ModelRc::new(VecModel::from(Vec::<ToolRow>::new())));
                            ui.set_tool_recent(ModelRc::new(VecModel::from(Vec::<
                                slint::SharedString,
                            >::new(
                            ))));
                            ui.set_task_plan_text("No task plan loaded.".into());
                            queue_events
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .clear();
                            refresh_queue(&ui, &queue_events);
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
                            ui.set_streaming_display("".into());
                            ui.set_streaming_blocks(message_blocks(""));
                            apply_session(&ui, *state);
                        }
                        Event::VoiceDone => {
                            ui.set_voice_state("idle".into());
                            if ui.get_connection_state() == "Connected" {
                                ui.set_status("Connected".into());
                            }
                        }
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
                        Event::VoiceEngines(engines, active) => {
                            let (names, ids, row) = voice_rows(engines, &active);
                            ui.set_voice_engine_names(names);
                            ui.set_voice_engine_ids(ids);
                            ui.set_voice_engine_row(row);
                        }
                        Event::VoiceList(language, voices, selected) => {
                            let (names, ids, row) = voice_rows(voices, &selected);
                            match language.as_str() {
                                "en" => {
                                    ui.set_voice_en_names(names);
                                    ui.set_voice_en_ids(ids);
                                    ui.set_voice_en_row(row);
                                }
                                "hi" => {
                                    ui.set_voice_hi_names(names);
                                    ui.set_voice_hi_ids(ids);
                                    ui.set_voice_hi_row(row);
                                }
                                "mr" => {
                                    ui.set_voice_mr_names(names);
                                    ui.set_voice_mr_ids(ids);
                                    ui.set_voice_mr_row(row);
                                }
                                _ => {}
                            }
                        }
                        Event::ProviderModels(lmstudio, ollama) => {
                            ui.set_lmstudio_models(lmstudio.into());
                            ui.set_ollama_models(ollama.into());
                        }
                        Event::ModelOptions(models, active, provider) => {
                            let (names, ids, row) = voice_rows(models, &active);
                            ui.set_model_names(names);
                            ui.set_model_ids(ids);
                            ui.set_model_row(row);
                            ui.set_model_active(active.clone().into());
                            ui.set_model_provider(provider.into());
                            if !active.is_empty() {
                                log_activity(&ui, &activity, &format!("Model selected: {active}"));
                            }
                        }
                        Event::MemoryContext(enabled, active) => {
                            ui.set_memory_context(enabled);
                            ui.set_memory_context_active(active);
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
                        Event::Tools(rows, recent) => {
                            ui.set_tools(ModelRc::new(VecModel::from(
                                rows.into_iter()
                                    .map(|(name, kind, status, hint)| ToolRow {
                                        name: name.into(),
                                        kind: kind.into(),
                                        status: status.into(),
                                        hint: hint.into(),
                                    })
                                    .collect::<Vec<_>>(),
                            )));
                            ui.set_tool_recent(ModelRc::new(VecModel::from(
                                recent
                                    .into_iter()
                                    .map(slint::SharedString::from)
                                    .collect::<Vec<_>>(),
                            )));
                        }
                        Event::TaskPlan(text) => ui.set_task_plan_text(text.into()),
                        Event::Attachment(name, text) => {
                            let block =
                                format!("[Attached file: {name}]\n{text}\n[End of attachment]");
                            let existing = ui.get_prompt().to_string();
                            let combined = if existing.trim().is_empty() {
                                block
                            } else {
                                format!("{}\n\n{block}", existing.trim_end())
                            };
                            ui.set_prompt(combined.clone().into());
                            let mut workspace = w.lock().unwrap_or_else(|p| p.into_inner());
                            workspace.set_draft(combined);
                            persist(&ui, &workspace);
                            ui.set_status(format!("Attached {name}").into());
                            log_activity(&ui, &activity, "Text file attached");
                        }
                        Event::AttachmentError(text) => {
                            ui.set_error_message(text.clone().into());
                            ui.set_status(text.clone().into());
                            log_activity(&ui, &activity, "Attachment refused");
                        }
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
                            let text = t.trim().to_string();
                            if !text.is_empty() {
                                let mut state =
                                    session_arc.lock().unwrap_or_else(|p| p.into_inner());
                                if state.can_submit() {
                                    *state = state.submit();
                                    *pending.lock().unwrap_or_else(|p| p.into_inner()) =
                                        Some(text.clone());
                                    *accepted.lock().unwrap_or_else(|p| p.into_inner()) = false;
                                    apply_session(&ui, *state);
                                    ui.set_prompt("".into());
                                    ui.set_error_message("".into());
                                    let command = if ui.get_auto_speak() {
                                        Command::TextWithSpeech(text.clone())
                                    } else {
                                        Command::Text(text.clone())
                                    };
                                    if let Err(error) = settings_commands.send(command) {
                                        *state = state.disconnect();
                                        pending.lock().unwrap_or_else(|p| p.into_inner()).take();
                                        apply_session(&ui, *state);
                                        ui.set_error_message(
                                            format!("Voice send failed: {error}").into(),
                                        );
                                        ui.set_status("Backend command queue closed".into());
                                    } else {
                                        log_activity(&ui, &activity, "Voice message accepted");
                                    }
                                } else {
                                    let existing = ui.get_prompt().to_string();
                                    let combined = if existing.trim().is_empty() {
                                        text
                                    } else {
                                        format!("{} {}", existing.trim_end(), text)
                                    };
                                    ui.set_prompt(combined.clone().into());
                                    let mut workspace = w.lock().unwrap_or_else(|p| p.into_inner());
                                    workspace.set_draft(combined);
                                    persist(&ui, &workspace);
                                }
                            }
                        }
                        Event::Error(t) => {
                            ui.set_voice_state("idle".into());
                            ui.set_error_message(t.clone().into());
                            ui.set_status(t.clone().into());
                            log_activity(&ui, &activity, "Backend error");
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
                                "Speech finished" | "Speech stopped" => {
                                    ui.set_voice_state("idle".into())
                                }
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
                            }
                        }
                        Event::Accepted(t) => {
                            *accepted.lock().unwrap_or_else(|p| p.into_inner()) = true;
                            turn.lock().unwrap_or_else(|p| p.into_inner()).discard();
                            ui.set_streaming_text("".into());
                            ui.set_streaming_display("".into());
                            ui.set_streaming_blocks(message_blocks(""));
                            {
                                let mut session = state.lock().unwrap_or_else(|p| p.into_inner());
                                if session.can_submit() {
                                    *session = session.submit();
                                    apply_session(&ui, *session);
                                }
                            }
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
                            let preview = turn.preview();
                            ui.set_streaming_display(markdown::display(&preview).into());
                            ui.set_streaming_blocks(message_blocks(&preview));
                            ui.set_streaming_text(preview.into());
                            ui.set_chat_follow_token(ui.get_chat_follow_token() + 1);
                        }
                        Event::Replace(t) => {
                            let mut turn = turn.lock().unwrap_or_else(|p| p.into_inner());
                            turn.replace(&t);
                            let preview = turn.preview();
                            ui.set_streaming_display(markdown::display(&preview).into());
                            ui.set_streaming_blocks(message_blocks(&preview));
                            ui.set_streaming_text(preview.into());
                            ui.set_chat_follow_token(ui.get_chat_follow_token() + 1);
                        }
                        Event::Reply(t) => {
                            let mut turn = turn.lock().unwrap_or_else(|p| p.into_inner());
                            turn.reply(&t);
                            let preview = turn.preview();
                            ui.set_streaming_display(markdown::display(&preview).into());
                            ui.set_streaming_blocks(message_blocks(&preview));
                            ui.set_streaming_text(preview.into());
                            ui.set_chat_follow_token(ui.get_chat_follow_token() + 1);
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
                            ui.set_streaming_display("".into());
                            ui.set_streaming_blocks(message_blocks(""));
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
                            drop(state);
                            flush_queue(
                                &ui,
                                &session_arc,
                                &queue_events,
                                &settings_commands,
                                &pending,
                                &accepted,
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
                            ui.set_streaming_display("".into());
                            ui.set_streaming_blocks(message_blocks(""));
                            apply_session(&ui, *state);
                            drop(state);
                            flush_queue(
                                &ui,
                                &session_arc,
                                &queue_events,
                                &settings_commands,
                                &pending,
                                &accepted,
                            );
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
                    hud.set_activity(ui.get_activity());
                    hud.set_model_names(ui.get_model_names());
                    hud.set_model_ids(ui.get_model_ids());
                    hud.set_model_row(ui.get_model_row());
                    hud.set_chat_titles(ui.get_chat_titles());
                    hud.set_chat_index(ui.get_chat_index());
                    hud.set_voice_en_names(ui.get_voice_en_names());
                    hud.set_voice_en_ids(ui.get_voice_en_ids());
                    hud.set_voice_en_row(ui.get_voice_en_row());
                    hud.set_reduced_motion(ui.get_reduce_motion());
                    hud.set_hud_opacity(ui.get_hud_opacity());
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
