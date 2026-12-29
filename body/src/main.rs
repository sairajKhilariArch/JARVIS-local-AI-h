mod audio;
mod config;
mod hotkey;
mod ipc;
mod logger;
mod supervisor;
mod tools;
mod tts;

use base64::Engine;
use config::Config;
use logger::Logger;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use supervisor::Supervisor;

#[cfg(windows)]
extern "system" {
    fn SetConsoleOutputCP(code: u32) -> i32;
    fn SetConsoleCP(code: u32) -> i32;
}

fn utf8_console() {
    #[cfg(windows)]
    unsafe {
        let _ = SetConsoleOutputCP(65001);
        let _ = SetConsoleCP(65001);
    }
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|item| item.as_millis())
        .unwrap_or(0)
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

struct MessagesRef(Arc<std::sync::Mutex<VecDeque<String>>>);

impl MessagesRef {
    fn push(&self, msg: &str) {
        self.0.lock().unwrap().push_back(msg.to_string());
    }
}

struct SharedState {
    messages: MessagesRef,
    input_tx: Sender<String>,
}

struct JarvisApp {
    state: SharedState,
    input_text: String,
}

impl eframe::App for JarvisApp {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        eframe::egui::TopBottomPanel::top("status").show(ctx, |ui| {
            ui.label("JARVIS Status: Waiting");
            if ui.button("Quit").clicked() {
                // Will stop via quit handling
            }
        });

        eframe::egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("JARVIS Console");
            // Display messages in a scrollable area
            eframe::egui::ScrollArea::vertical().show(ui, |ui| {
                let msgs = self.state.messages.0.lock().unwrap();
                for msg in msgs.iter() {
                    ui.label(msg);
                }
            });

            ui.horizontal(|ui| {
                let response = ui.text_edit_singleline(&mut self.input_text);
                if response.lost_focus() && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter)) {
                    if !self.input_text.trim().is_empty() {
                        let _ = self.state.input_tx.send(self.input_text.clone());
                        self.input_text.clear();
                    }
                }
                if ui.button("Send").clicked() && !self.input_text.trim().is_empty() {
                    let _ = self.state.input_tx.send(self.input_text.clone());
                    self.input_text.clear();
                }
            });
        });
    }
}

fn main() {
    utf8_console();
    let args: Vec<String> = std::env::args().collect();
    let config_path = if args.len() > 2 && args[1] == "--config" {
        PathBuf::from(&args[2])
    } else {
        PathBuf::from("config.toml")
    };

    let config = match Config::load(&config_path) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("body: {error}");
            return;
        }
    };

    let logger = Logger::new(&config.log_dir(), &config.logging.body_file);
    let mut supervisor = Supervisor::new(config.clone());

    let (input_tx, input_rx) = mpsc::channel::<String>();
    let messages = Arc::new(std::sync::Mutex::new(VecDeque::with_capacity(100)));

    let shared_state = SharedState {
        messages: MessagesRef(Arc::clone(&messages)),
        input_tx: input_tx.clone(),
    };

    let config_clone = config.clone();
    let logger_clone = logger.clone();
    let messages_clone = messages.clone();
    std::thread::spawn(move || {
        run_body_loop(
            config_clone,
            logger_clone,
            supervisor,
            input_rx,
            messages_clone,
        );
    });

    let app = JarvisApp {
        state: shared_state,
        input_text: String::new(),
    };

    let options = eframe::NativeOptions::default();
    eframe::run_native("JARVIS", options, Box::new(|_cc| Box::new(app))).ok();
}

fn run_body_loop(
    config: Config,
    logger: Logger,
    mut supervisor: Supervisor,
    input_rx: mpsc::Receiver<String>,
    messages: Arc<std::sync::Mutex<VecDeque<String>>>,
) {
    let (audio_tx, audio_rx) = mpsc::channel::<Vec<i16>>();
    let listening = Arc::new(AtomicBool::new(true));
    let mut audio_rate = config.audio.sample_rate;

    if config.audio.enabled {
        match audio::start(config.audio.clone(), audio_tx) {
            Ok(rate) => audio_rate = rate,
            Err(error) => eprintln!("body: audio unavailable: {error}"),
        }
    }

    let (hotkey_tx, hotkey_rx) = mpsc::channel::<()>();
    let _hotkey_manager = match hotkey::start(&config.hotkey.toggle, hotkey_tx) {
        Ok(manager) => Some(manager),
        Err(error) => {
            eprintln!("body: hotkey unavailable: {error}");
            None
        }
    };

    let heartbeat = Duration::from_secs(config.ipc.heartbeat_s.max(1));
    let miss_limit = config.ipc.heartbeat_miss_limit.max(1);
    let mut last_ping = Instant::now();
    let mut last_pong = Instant::now();
    let mut task_counter = 0u64;
    let mut current_task = String::new();
    let mut pending_console: VecDeque<String> = VecDeque::new();
    let mut pending_confirm: Option<(String, String, String)> = None;
    let (tool_tx, tool_rx) = mpsc::channel::<Value>();

    loop {
        let now = Instant::now();

        if supervisor.child_exited() {
            if supervisor.restart().is_ok() {
                last_pong = Instant::now();
            }
        }

        if supervisor.ready {
            if now.duration_since(last_ping) >= heartbeat {
                last_ping = now;
                let _ = supervisor.send("ping", json!({}));
            }

            if now.duration_since(last_pong) >= heartbeat * (miss_limit as u32) {
                eprintln!("brain heartbeat missed; restarting");
                if supervisor.restart().is_ok() {
                    last_pong = Instant::now();
                }
            }
        }

        if let Some(message) = supervisor.recv_timeout(Duration::from_millis(40)) {
            if field(&message, "type") == "pong" {
                last_pong = Instant::now();
            } else if let Some(message_type) = message.get("type").and_then(Value::as_str) {
                let mut msgs = messages.lock().unwrap();
                handle_brain_message(
                    message_type,
                    &message,
                    &config,
                    &logger,
                    &mut supervisor,
                    &mut current_task,
                    &tool_tx,
                    &mut pending_confirm,
                    &mut *msgs,
                );
            }
        }

        // Handle input from GUI
        while let Ok(line) = input_rx.try_recv() {
            let text = line.trim().to_string();
            if text.is_empty() {
                continue;
            }

            if let Some((call_id, app, task_id)) = pending_confirm.take() {
                let approved = matches!(text.to_lowercase().as_str(), "yes" | "y" | "confirm");

                if approved {
                    let result = tools::execute("close_app", &json!({"name": app}), &config, |_| true);
                    send_tool_result(&mut supervisor, &logger, &task_id, &call_id, result);
                } else {
                    send_tool_result(
                        &mut supervisor,
                        &logger,
                        &task_id,
                        &call_id,
                        tools::ToolResult {
                            ok: false,
                            output: String::new(),
                            error: "denied by user".to_string(),
                        },
                    );
                }
                continue;
            }

            if matches!(text.to_lowercase().as_str(), "quit" | "exit") {
                supervisor.stop();
                return;
            }

            if text.to_lowercase() == "listen" {
                listening.store(!listening.load(Ordering::Relaxed), Ordering::Relaxed);
                continue;
            }

            if !supervisor.ready {
                pending_console.push_back(text);
                continue;
            }

            task_counter += 1;
            let task_id = format!("t-{}-{}", task_counter, now_ms());
            current_task = task_id.clone();

            if let Err(error) = supervisor.send("user_text", json!({"text": text, "task_id": task_id})) {
                eprintln!("body: send failed: {error}");
            }
        }

        if supervisor.ready {
            while let Some(text) = pending_console.pop_front() {
                task_counter += 1;
                let task_id = format!("t-{}-{}", task_counter, now_ms());
                let _ = supervisor.send("user_text", json!({"text": text, "task_id": task_id}));
            }
        }

        while let Ok(pcm) = audio_rx.try_recv() {
            if !listening.load(Ordering::Relaxed) || !supervisor.ready {
                continue;
            }

            let mut bytes = Vec::with_capacity(pcm.len() * 2);
            for sample in pcm {
                bytes.extend_from_slice(&sample.to_le_bytes());
            }
            let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
            task_counter += 1;
            let task_id = format!("t-{}-{}", task_counter, now_ms());
            current_task = task_id.clone();
            if let Err(error) = supervisor.send("user_audio", json!({
                "pcm_b64": encoded,
                "sample_rate": audio_rate,
                "task_id": task_id,
            })) {
                eprintln!("body: send user_audio failed: {error}");
            }
        }

        while let Ok(result) = tool_rx.try_recv() {
            if let (Some(call_id), Some(ok), Some(output), Some(error), Some(task_id)) = (
                result.get("call_id").and_then(Value::as_str),
                result.get("ok").and_then(Value::as_bool),
                result.get("output").and_then(Value::as_str),
                result.get("error").and_then(Value::as_str),
                result.get("task_id").and_then(Value::as_str),
            ) {
                let _ = supervisor.send("tool_result", json!({
                    "call_id": call_id,
                    "ok": ok,
                    "output": output,
                    "error": error,
                }));
            }
        }

        while hotkey_rx.try_recv().is_ok() {
            // toggle listening - handled in GUI
        }
    }
}

fn handle_brain_message(
    message_type: &str,
    message: &Value,
    config: &Config,
    logger: &Logger,
    supervisor: &mut Supervisor,
    current_task: &mut String,
    tool_tx: &Sender<Value>,
    pending_confirm: &mut Option<(String, String, String)>,
    messages: &mut VecDeque<String>,
) {
    let task_id = field(message, "task_id");

    match message_type {
        "speak" => {
            let text = field(message, "text");
            messages.push_front(format!("JARVIS: {text}"));
            tts::speak(text, config);
            logger.log(task_id, "speak", json!({"result": text}));
        }
        "status" => {
            let text = field(message, "text");
            messages.push_front(format!("[status] {text}"));
            logger.log(task_id, "status", json!({"result": text}));
        }
        "tool_call" => {
            let call_id = field(message, "call_id");
            let tool = field(message, "tool");
            let args = message.get("args").cloned().unwrap_or_else(|| json!({}));
            let task = if task_id.is_empty() {
                current_task.clone()
            } else {
                task_id.to_string()
            };

            if tool == "close_app" {
                let name = field(&args, "name").to_string();
                messages.push_front(format!("Close {name}? yes/no"));
                *pending_confirm = Some((call_id.to_string(), name, task.clone()));
                return;
            }

            if tool == "wait" {
                let seconds = args
                    .get("seconds")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .clamp(0, 10);
                let tx = tool_tx.clone();
                let call = call_id.to_string();
                let task_clone = task.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(seconds as u64));
                    let _ = tx.send(json!({
                        "call_id": call,
                        "ok": true,
                        "output": format!("Waited {seconds} seconds."),
                        "error": "",
                        "task_id": task_clone,
                        "tool": "wait",
                    }));
                });
                return;
            }

            let result = tools::execute(tool, &args, config, |_| true);
            send_tool_result(supervisor, logger, &task, call_id, result);
        }
        "pong" => {}
        "turn_done" => {
            messages.push_front("[turn complete]".to_string());
            logger.log(task_id, "turn_done", json!({}));
            current_task.clear();
        }
        "ready" => {}
        other => eprintln!("body: unknown brain type ignored: {other}"),
    }
}

fn send_tool_result(
    supervisor: &mut Supervisor,
    logger: &Logger,
    task_id: &str,
    call_id: &str,
    result: tools::ToolResult,
) {
    let _ = supervisor.send("tool_result", json!({
        "call_id": call_id,
        "ok": result.ok,
        "output": result.output,
        "error": result.error,
    }));
    logger.log(task_id, "tool_result", json!({
        "tool": "",
        "result": result.output,
        "error": result.error,
        "ok": result.ok,
    }));
}