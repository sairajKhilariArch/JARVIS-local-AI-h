mod bridge;

use bridge::{Command, Event};
use slint::ComponentHandle;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let (commands, events) = bridge::start();
    let connect = commands.clone();
    ui.on_connect(move || { let _ = connect.send(Command::Connect); });
    let send_ui = ui.as_weak();
    ui.on_send(move |text| {
        if let Some(ui) = send_ui.upgrade() {
            let old = ui.get_transcript();
            ui.set_transcript(format!("{old}\\nYOU: {text}\\n").into());
        }
        let _ = commands.send(Command::Text(text.to_string()));
    });
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        while let Ok(event) = events.recv() {
            let weak = weak.clone();
            if slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    match event {
                        Event::Status(text) => ui.set_status(text.into()),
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
