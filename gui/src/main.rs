mod bridge;

use bridge::{Command, Event};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let messages = Rc::new(VecModel::from(vec![ChatMessage {
        role: "JARVIS".into(),
        content: "GUI migration preview. Tools and voice are disabled.".into(),
    }]));
    ui.set_messages(ModelRc::from(messages.clone()));
    let (commands, events) = bridge::start();
    let connect = commands.clone();
    ui.on_connect(move || { let _ = connect.send(Command::Connect); });
    ui.on_send(move |text| {
        let _ = commands.send(Command::Text(text.to_string()));
    });
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        while let Ok(event) = events.recv() {
            let weak = weak.clone();
            let messages = messages.clone();
            if slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    match event {
                        Event::Status(text) => ui.set_status(text.into()),
                        Event::Accepted(text) => {
                            let old = ui.get_transcript();
                            ui.set_transcript(format!("{old}\nYOU: {text}\n").into());
                        }
                        Event::Rejected(text, reason) => {
                            if ui.get_prompt().is_empty() { ui.set_prompt(text.into()); }
                            ui.set_status(reason.into());
                        }
                        Event::Reply(text) => {
                            let old = ui.get_transcript();
                            ui.set_transcript(format!("{old}\nJARVIS: {text}\n").into());
                        }
                    }
                }
            }).is_err() { break; }
        }
    });
    ui.run()
}
