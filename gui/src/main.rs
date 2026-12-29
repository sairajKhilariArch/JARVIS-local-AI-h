mod bridge;
mod history;

use bridge::{Command, Event};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

slint::include_modules!();

fn append_message(ui: &MainWindow, role: &str, content: String) {
    let old = ui.get_messages();
    let mut messages: Vec<ChatMessage> = (0..old.row_count()).filter_map(|i| old.row_data(i)).collect();
    messages.push(ChatMessage { role: role.into(), content: content.into() });
    let stored: Vec<history::Message> = messages.iter().map(|m| history::Message { role: m.role.to_string(), content: m.content.to_string() }).collect();
    if let Err(e) = history::save(&stored) { ui.set_status(format!("History save failed: {e}").into()); }
    ui.set_messages(ModelRc::new(VecModel::from(messages)));
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let messages = VecModel::from(match history::load() {
        Ok(messages) => messages.into_iter().map(|m| ChatMessage { role: m.role.into(), content: m.content.into() }).collect::<Vec<_>>(),
        Err(e) => { ui.set_status(format!("History load failed: {e}").into()); Vec::new() }
    });
    ui.set_messages(ModelRc::new(messages));
    let (commands, events) = bridge::start();
    let connect = commands.clone();
    ui.on_connect(move || { let _ = connect.send(Command::Connect); });
    ui.on_send(move |text| {
        let text = text.to_string();
        if !text.trim().is_empty() { let _ = commands.send(Command::Text(text)); }
    });
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        while let Ok(event) = events.recv() {
            let weak = weak.clone();
            if slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    match event {
                        Event::Status(text) => ui.set_status(text.into()),
                        Event::Accepted(text) => {
                            append_message(&ui, "YOU", text);
                        }
                        Event::Rejected(text, reason) => {
                            if ui.get_prompt().is_empty() { ui.set_prompt(text.into()); }
                            ui.set_status(reason.into());
                        }
                        Event::Reply(text) => {
                            append_message(&ui, "JARVIS", text);
                        }
                    }
                }
            }).is_err() { break; }
        }
    });
    ui.run()
}
