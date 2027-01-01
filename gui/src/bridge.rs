//! Text transport to the legacy Python JARVIS backend.
//! The Python assistant owns its existing tool policy; this transport does
//! not independently authorize, intercept, or deny backend-side actions.
//! Direct tool_call protocol events are ignored; the Python assistant retains its own policy.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command as ProcessCommand, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

pub enum Command {
    Connect,
    GetSettings,
    ListModels,
    ListModelOptions,
    SetModel(String),
    SetMemoryContext(bool),
    SetTemporaryChat(bool),
    ScreenRead,
    ScreenAction(String, String, String),
    ComputerAction(String, String, String, bool),
    SaarthiStatus,
    SaarthiAction(String, String, String, String),
    GetMemory,
    ListAgents,
    ListTools,
    GetTaskPlan,
    ReadAttachment(String),
    ManageMemory(String, String, String, i32),
    ListAudioDevices,
    SetAudioDevices(Option<i64>, Option<i64>),
    SetSpeechLanguage(String),
    SetSpeechEngine(String),
    SetVoice(String, String),
    PreviewVoice(String, String),
    SetVoiceParameters(i32, i32),
    ResolveApproval(String, bool),
    Text(String),
    TextWithSpeech(String),
    Cancel,
    VoiceInput,
    VoiceOutput(String),
    MicrophoneFinish,
    MicrophoneCancel,
    ContinuousStart,
    WakeStart,
    ContinuousStop,
    InterruptSpeech,
    Shutdown,
}
pub enum Event {
    Starting(u64),
    Scoped(u64, Box<Event>),
    Ready,
    Disconnected,
    Status(String),
    Error(String),
    Reply(String),
    Delta(String),
    Replace(String),
    Accepted(String),
    Rejected(String, String),
    VoiceTranscript(String),
    VoiceDone,
    SpeechLanguage(String),
    VoiceEngines(Vec<(String, String)>, String),
    VoiceList(String, Vec<(String, String)>, String),
    ProviderModels(String, String),
    ModelOptions(Vec<(String, String)>, String, String),
    MemoryContext(bool, bool),
    ScreenResult(String),
    SaarthiResult(String),
    Memory(String),
    Agents(Vec<(String, String, String, String)>),
    Tools(Vec<(String, String, String, String)>, Vec<String>),
    TaskPlan(String),
    Attachment(String, String),
    AttachmentError(String),
    ManagedMemory(String),
    MemoryPrivacy(bool),
    MemoryConfirmation(String, String),
    AudioDevices(Vec<(i64, String, bool, bool)>),
    AudioSelection(Option<i64>, Option<i64>),
    Approval(String, String, String),
    ApprovalCleared,
    Done,
    Cancelled,
    Failed,
}
type Writer = Arc<Mutex<ChildStdin>>;

fn emit(tx: &mpsc::Sender<Event>, text: impl Into<String>) {
    let _ = tx.send(Event::Status(text.into()));
}
fn kind(value: &Value) -> &str {
    value.get("type").and_then(Value::as_str).unwrap_or("")
}
fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or("")
}
fn parse_rows(value: Option<&Value>) -> Vec<(String, String, String, String)> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    (
                        field(item, "name").to_owned(),
                        field(item, "kind").to_owned(),
                        field(item, "status").to_owned(),
                        field(item, "hint").to_owned(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}
fn spawn_body() -> Result<Child, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("repository root unavailable")?
        .to_path_buf();
    let executable = std::env::var_os("JARVIS_GUI_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            root.join(".venv").join(if cfg!(windows) {
                "Scripts/python.exe"
            } else {
                "bin/python"
            })
        });
    if !executable.is_file() {
        return Err(format!(
            "Project Python not found: {}",
            executable.display()
        ));
    }
    ProcessCommand::new(executable)
        .arg("-u")
        .arg(root.join("brain").join("native_gui_bridge.py"))
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| e.to_string())
}
pub fn current_generation(active: u64, incoming: u64) -> bool {
    active == incoming && incoming != 0
}
fn scoped(tx: &mpsc::Sender<Event>, generation: u64, event: Event) {
    let _ = tx.send(Event::Scoped(generation, Box::new(event)));
}
fn reader<R: std::io::Read, W: Write>(
    stdout: R,
    writer: Arc<Mutex<W>>,
    tx: mpsc::Sender<Event>,
    ready: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
    generation: u64,
) {
    for line in BufReader::new(stdout).lines() {
        let line = match line {
            Ok(line) => line,
            Err(e) => {
                scoped(&tx, generation, Event::Status(format!("Read error: {e}")));
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let value: Value = match serde_json::from_str::<Value>(&line) {
            Ok(v)
                if v.is_object()
                    && v.get("type")
                        .and_then(Value::as_str)
                        .is_some_and(|t| !t.is_empty()) =>
            {
                v
            }
            _ => {
                scoped(
                    &tx,
                    generation,
                    Event::Status("Invalid backend protocol message".into()),
                );
                continue;
            }
        };
        // Serialize backend events with submission acknowledgement.
        let _guard = match writer.lock() {
            Ok(g) => g,
            Err(_) => break,
        };
        if !ready.load(Ordering::SeqCst) && kind(&value) != "ready" {
            continue;
        }
        match kind(&value) {
            "ready" => {
                if value.get("protocol_version").and_then(Value::as_u64) != Some(1) {
                    scoped(
                        &tx,
                        generation,
                        Event::Status("Unsupported backend protocol version".into()),
                    );
                    break;
                }
                if ready.swap(true, Ordering::SeqCst) {
                    continue;
                }
                scoped(&tx, generation, Event::Ready);
                scoped(&tx, generation, Event::Status("Python JARVIS ready".into()));
            }
            "status" => scoped(&tx, generation, Event::Status(field(&value, "text").into())),
            "error" => {
                scoped(&tx, generation, Event::Error(field(&value, "text").into()));
            }
            "text_delta" => {
                scoped(
                    &tx,
                    generation,
                    Event::Delta(field(&value, "text").to_owned()),
                );
            }
            "text_replace" => {
                scoped(
                    &tx,
                    generation,
                    Event::Replace(field(&value, "text").to_owned()),
                );
            }
            "speak" => {
                scoped(
                    &tx,
                    generation,
                    Event::Reply(field(&value, "text").to_owned()),
                );
            }
            "turn_done" => {
                busy.store(false, Ordering::SeqCst);
                scoped(
                    &tx,
                    generation,
                    if value
                        .get("cancelled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        Event::Cancelled
                    } else if value
                        .get("failed")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                    {
                        Event::Failed
                    } else {
                        Event::Done
                    },
                );
            }
            "voice_done" => scoped(&tx, generation, Event::VoiceDone),
            "approval_requested" => scoped(
                &tx,
                generation,
                Event::Approval(
                    field(&value, "token").into(),
                    field(&value, "tool").into(),
                    field(&value, "message").into(),
                ),
            ),
            "approval_cleared" => scoped(&tx, generation, Event::ApprovalCleared),
            "audio_devices" => {
                let input = value.get("input_device").and_then(Value::as_i64);
                let output = value.get("output_device").and_then(Value::as_i64);
                scoped(&tx, generation, Event::AudioSelection(input, output));
            }
            "audio_device_list" => {
                let devices = value
                    .get("devices")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|item| {
                                let index = item.get("index")?.as_i64()?;
                                if index < 0 {
                                    return None;
                                }
                                Some((
                                    index,
                                    field(item, "name").to_owned(),
                                    item.get("input").and_then(Value::as_bool).unwrap_or(false),
                                    item.get("output").and_then(Value::as_bool).unwrap_or(false),
                                ))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                scoped(&tx, generation, Event::AudioDevices(devices));
            }
            "memory_privacy" => scoped(
                &tx,
                generation,
                Event::MemoryPrivacy(value["enabled"].as_bool().unwrap_or(false)),
            ),
            "memory_result" => scoped(
                &tx,
                generation,
                Event::ManagedMemory(value["rows"].to_string()),
            ),
            "memory_error" => scoped(
                &tx,
                generation,
                Event::ManagedMemory(field(&value, "text").to_owned()),
            ),
            "memory_confirmation" => scoped(
                &tx,
                generation,
                Event::MemoryConfirmation(
                    field(&value, "token").into(),
                    format!(
                        "{}: {} {}",
                        field(&value, "operation"),
                        field(&value, "id"),
                        field(&value, "text")
                    ),
                ),
            ),
            "screen_result" => scoped(
                &tx,
                generation,
                Event::ScreenResult(value["data"].to_string()),
            ),
            "saarthi_result" => scoped(
                &tx,
                generation,
                Event::SaarthiResult(value["data"].to_string()),
            ),
            "memory_snapshot" => {
                scoped(&tx, generation, Event::Memory(field(&value, "text").into()))
            }
            "agents" => {
                let rows = parse_rows(value.get("agents"));
                scoped(&tx, generation, Event::Agents(rows));
            }
            "tools" => {
                let rows = parse_rows(value.get("tools"));
                let recent = value
                    .get("recent")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                scoped(&tx, generation, Event::Tools(rows, recent));
            }
            "task_plan" => {
                scoped(
                    &tx,
                    generation,
                    Event::TaskPlan(field(&value, "text").to_owned()),
                );
            }
            "attachment" => scoped(
                &tx,
                generation,
                Event::Attachment(
                    field(&value, "name").to_owned(),
                    field(&value, "text").to_owned(),
                ),
            ),
            "attachment_error" => scoped(
                &tx,
                generation,
                Event::AttachmentError(field(&value, "text").to_owned()),
            ),
            "settings" => {
                let language = field(&value, "speech_language");
                if matches!(language, "auto" | "en" | "hi" | "mr") {
                    scoped(&tx, generation, Event::SpeechLanguage(language.into()));
                }
            }
            "voice_engines" => {
                let engines = value
                    .get("engines")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .map(|item| {
                                (field(item, "id").to_owned(), field(item, "name").to_owned())
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                scoped(
                    &tx,
                    generation,
                    Event::VoiceEngines(engines, field(&value, "active").to_owned()),
                );
            }
            "voice_list" => {
                let voices = value
                    .get("voices")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .map(|item| {
                                (field(item, "id").to_owned(), field(item, "name").to_owned())
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                scoped(
                    &tx,
                    generation,
                    Event::VoiceList(
                        field(&value, "language").to_owned(),
                        voices,
                        field(&value, "selected").to_owned(),
                    ),
                );
            }
            "provider_models" => scoped(
                &tx,
                generation,
                Event::ProviderModels(
                    field(&value, "lmstudio").into(),
                    field(&value, "ollama").into(),
                ),
            ),
            "model_options" => {
                let models = value
                    .get("models")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|item| {
                                let id = field(item, "id");
                                if id.is_empty() {
                                    return None;
                                }
                                let name = field(item, "name");
                                Some((
                                    id.to_owned(),
                                    if name.is_empty() { id.to_owned() } else { name.to_owned() },
                                ))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                scoped(
                    &tx,
                    generation,
                    Event::ModelOptions(
                        models,
                        field(&value, "active").to_owned(),
                        field(&value, "provider").to_owned(),
                    ),
                );
            }
            "memory_context" => scoped(
                &tx,
                generation,
                Event::MemoryContext(
                    value.get("enabled").and_then(Value::as_bool).unwrap_or(true),
                    value.get("active").and_then(Value::as_bool).unwrap_or(true),
                ),
            ),
            "voice_transcript" => scoped(
                &tx,
                generation,
                Event::VoiceTranscript(field(&value, "text").to_owned()),
            ),
            "tool_call" => scoped(
                &tx,
                generation,
                Event::Status("Unexpected direct tool call; ignored".into()),
            ),
            _ => {}
        }
    }
    let _guard = writer.lock().ok();
    ready.store(false, Ordering::SeqCst);
    busy.store(false, Ordering::SeqCst);
    scoped(&tx, generation, Event::Disconnected);
}
pub fn start() -> (mpsc::Sender<Command>, mpsc::Receiver<Event>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();
    thread::spawn(move || {
        let mut generation = 0u64;
        let mut session: Option<(Child, Writer, Arc<AtomicBool>, Arc<AtomicBool>)> = None;
        while let Ok(command) = cmd_rx.recv() {
            match command {
                command @ (Command::VoiceInput
                | Command::MicrophoneFinish
                | Command::MicrophoneCancel
                | Command::ContinuousStart
                | Command::WakeStart
                | Command::ContinuousStop
                | Command::InterruptSpeech
                | Command::VoiceOutput(_)) => {
                    if let Some((_, writer, ready, _)) = &session {
                        if !ready.load(Ordering::SeqCst) {
                            emit(&event_tx, "Connect before using voice");
                            continue;
                        }
                        let msg = match command {
                            Command::VoiceInput => json!({"type":"voice_input"}),
                            Command::MicrophoneFinish => json!({"type":"microphone_finish"}),
                            Command::MicrophoneCancel => json!({"type":"microphone_cancel"}),
                            Command::ContinuousStart => json!({"type":"continuous_start"}),
                            Command::WakeStart => json!({"type":"wake_start"}),
                            Command::ContinuousStop => json!({"type":"continuous_stop"}),
                            Command::InterruptSpeech => json!({"type":"interrupt_speech"}),
                            Command::VoiceOutput(text) => {
                                json!({"type":"voice_output","text":text})
                            }
                            _ => unreachable!(),
                        };
                        if let Ok(mut out) = writer.lock() {
                            if let Err(e) = writeln!(out, "{msg}").and_then(|_| out.flush()) {
                                emit(&event_tx, format!("Voice send failed: {e}"));
                            }
                        }
                    } else {
                        emit(&event_tx, "Not connected");
                    }
                }
                Command::Shutdown => break,
                Command::GetSettings
                | Command::ListModels
                | Command::ListModelOptions
                | Command::SetModel(_)
                | Command::SetMemoryContext(_)
                | Command::SetTemporaryChat(_)
                | Command::ScreenRead
                | Command::ScreenAction(_, _, _)
                | Command::ComputerAction(_, _, _, _)
                | Command::SaarthiStatus
                | Command::SaarthiAction(_, _, _, _)
                | Command::GetMemory
                | Command::ListAgents
                | Command::ListTools
                | Command::GetTaskPlan
                | Command::ReadAttachment(_)
                | Command::ManageMemory(_, _, _, _)
                | Command::ListAudioDevices
                | Command::SetAudioDevices(_, _)
                | Command::SetSpeechLanguage(_)
                | Command::SetSpeechEngine(_)
                | Command::SetVoice(_, _)
                | Command::PreviewVoice(_, _)
                | Command::SetVoiceParameters(_, _)
                | Command::ResolveApproval(_, _) => {
                    if let Some((_, writer, ready, _)) = &session {
                        if !ready.load(Ordering::SeqCst) {
                            emit(&event_tx, "Connect before using settings");
                            continue;
                        }
                        if matches!(&command, Command::ListModels) {
                            if let Ok(mut out) = writer.lock() {
                                let _ = writeln!(out, "{}", json!({"type":"list_models"}))
                                    .and_then(|_| out.flush());
                            }
                            continue;
                        }
                        let msg = match command {
                            Command::ComputerAction(action, operation, data, approved) => {
                                if action == "prepare" {
                                    match serde_json::from_str::<serde_json::Value>(&data) {
                                        Ok(arguments) => {
                                            json!({"type":"computer_action","action":action,"operation":operation,"arguments":arguments})
                                        }
                                        Err(_) => {
                                            emit(&event_tx, "Invalid computer action JSON");
                                            continue;
                                        }
                                    }
                                } else {
                                    json!({"type":"computer_action","action":action,"token":data,"approved":approved})
                                }
                            }
                            Command::ScreenAction(action, path, question) => {
                                json!({"type":action,"path":path,"question":question})
                            }
                            Command::ScreenRead => json!({"type":"screen_read"}),
                            Command::GetSettings => json!({"type":"get_settings"}),
                            Command::ListModelOptions => json!({"type":"list_model_options"}),
                            Command::SetModel(model) => {
                                if model.trim().is_empty() {
                                    emit(&event_tx, "Invalid model selection");
                                    continue;
                                }
                                json!({"type":"set_model","model":model})
                            }
                            Command::SetMemoryContext(enabled) => {
                                json!({"type":"set_memory_context","enabled":enabled})
                            }
                            Command::SetTemporaryChat(temporary) => {
                                json!({"type":"set_temporary_chat","temporary":temporary})
                            }
                            Command::SaarthiAction(action, id, text, token) => {
                                json!({"type":"saarthi_action","action":action,"payload":{"id":id,"name":text,"text":text,"token":token}})
                            }
                            Command::SaarthiStatus => json!({"type":"saarthi_status"}),
                            Command::GetMemory => json!({"type":"get_memory"}),
                            Command::ListAgents => json!({"type":"list_agents"}),
                            Command::ListTools => json!({"type":"list_tools"}),
                            Command::GetTaskPlan => json!({"type":"get_task_plan"}),
                            Command::ReadAttachment(path) => {
                                json!({"type":"attachment_read","path":path})
                            }
                            Command::ManageMemory(action, text, token, id) => {
                                if action == "privacy" {
                                    json!({"type":"memory_manage","action":action,"enabled":id==1})
                                } else if action == "prepare" {
                                    let operation = token.clone();
                                    json!({"type":"memory_manage","action":action,"operation":operation,"text":text,"id":id})
                                } else {
                                    json!({"type":"memory_manage","action":action,"query":text,"token":token})
                                }
                            }
                            Command::ListAudioDevices => json!({"type":"list_audio_devices"}),
                            Command::SetAudioDevices(input, output) => {
                                json!({"type":"set_audio_devices","input_device":input,"output_device":output})
                            }
                            Command::SetVoiceParameters(speed, volume) => {
                                json!({"type":"set_voice_parameters","speed":speed as f64/100.0,"volume":volume as f64/100.0})
                            }
                            Command::ResolveApproval(token, approved) => {
                                json!({"type":"resolve_approval","token":token,"approved":approved})
                            }
                            Command::SetSpeechLanguage(language) => {
                                if !matches!(language.as_str(), "auto" | "en" | "hi" | "mr") {
                                    emit(&event_tx, "Unsupported speech language");
                                    continue;
                                }
                                json!({"type":"set_speech_language","language":language})
                            }
                            Command::SetSpeechEngine(engine) => {
                                if !matches!(engine.as_str(), "piper" | "maya") {
                                    emit(&event_tx, "Unsupported speech engine");
                                    continue;
                                }
                                json!({"type":"set_speech_engine","engine":engine})
                            }
                            Command::SetVoice(language, voice) => {
                                if !matches!(language.as_str(), "en" | "hi" | "mr") || voice.is_empty() {
                                    emit(&event_tx, "Invalid voice selection");
                                    continue;
                                }
                                json!({"type":"set_voice","language":language,"voice":voice})
                            }
                            Command::PreviewVoice(language, voice) => {
                                if !matches!(language.as_str(), "en" | "hi" | "mr") || voice.is_empty() {
                                    emit(&event_tx, "Invalid voice preview");
                                    continue;
                                }
                                json!({"type":"preview_voice","language":language,"voice":voice})
                            }
                            _ => unreachable!(),
                        };
                        if let Ok(mut out) = writer.lock() {
                            if let Err(e) = writeln!(out, "{msg}").and_then(|_| out.flush()) {
                                emit(&event_tx, format!("Settings send failed: {e}"));
                            }
                        }
                    } else {
                        emit(&event_tx, "Not connected");
                    }
                }
                Command::Connect => {
                    if let Some((child, _, ready, _)) = session.as_mut() {
                        match child.try_wait() {
                            Ok(None) => {
                                if ready.load(Ordering::SeqCst) {
                                    let _ = event_tx.send(Event::Ready);
                                } else {
                                    emit(&event_tx, "Brain starting");
                                }
                                continue;
                            }
                            Ok(Some(status)) => {
                                emit(&event_tx, format!("Previous Body exited: {status}"));
                            }
                            Err(e) => {
                                emit(&event_tx, format!("Process status error: {e}"));
                                continue;
                            }
                        }
                    }
                    if let Some((mut child, _, _, _)) = session.take() {
                        let _ = child.wait();
                    }
                    generation = generation.saturating_add(1);
                    let _ = event_tx.send(Event::Starting(generation));
                    scoped(
                        &event_tx,
                        generation,
                        Event::Status("Starting Python JARVIS…".into()),
                    );
                    match spawn_body() {
                        Ok(mut child) => {
                            let stdin = child.stdin.take();
                            let stdout = child.stdout.take();
                            match (stdin, stdout) {
                                (Some(stdin), Some(stdout)) => {
                                    let writer = Arc::new(Mutex::new(stdin));
                                    let ready = Arc::new(AtomicBool::new(false));
                                    let busy = Arc::new(AtomicBool::new(false));
                                    let args = (
                                        stdout,
                                        writer.clone(),
                                        event_tx.clone(),
                                        ready.clone(),
                                        busy.clone(),
                                        generation,
                                    );
                                    thread::spawn(move || {
                                        reader(args.0, args.1, args.2, args.3, args.4, args.5)
                                    });
                                    session = Some((child, writer, ready, busy));
                                }
                                _ => {
                                    let _ = child.kill();
                                    let _ = child.wait();
                                    scoped(&event_tx, generation, Event::Disconnected);
                                    scoped(
                                        &event_tx,
                                        generation,
                                        Event::Status("Could not open Body pipes".into()),
                                    );
                                }
                            }
                        }
                        Err(e) => {
                            scoped(&event_tx, generation, Event::Disconnected);
                            scoped(
                                &event_tx,
                                generation,
                                Event::Status(format!("Cannot start Body: {e}")),
                            );
                        }
                    }
                }
                Command::Cancel => {
                    if let Some((_, writer, _, _)) = session.as_ref() {
                        if let Ok(mut out) = writer.lock() {
                            if let Err(e) = writeln!(out, "{}", json!({"type":"cancel"}))
                                .and_then(|_| out.flush())
                            {
                                scoped(
                                    &event_tx,
                                    generation,
                                    Event::Status(format!("Cancel failed: {e}")),
                                );
                            }
                        }
                    }
                }
                command @ (Command::Text(_) | Command::TextWithSpeech(_)) => {
                    let (text, auto_speak) = match command {
                        Command::Text(t) => (t, false),
                        Command::TextWithSpeech(t) => (t, true),
                        _ => unreachable!(),
                    };
                    if text.trim().is_empty() {
                        let _ = event_tx.send(Event::Rejected(text, "Empty message".into()));
                        continue;
                    }
                    if text.len() > 200_000 {
                        let _ = event_tx
                            .send(Event::Rejected(text, "Message exceeds size limit".into()));
                        continue;
                    }
                    if let Some((_, writer, ready, busy)) = session.as_ref() {
                        if busy.swap(true, Ordering::SeqCst) {
                            let _ = event_tx
                                .send(Event::Rejected(text, "Wait for the current turn".into()));
                            continue;
                        }
                        let msg = json!({"type":"user_text","text":text,"auto_speak":auto_speak});
                        let mut out = match writer.lock() {
                            Ok(out) => out,
                            Err(_) => {
                                busy.store(false, Ordering::SeqCst);
                                let _ = event_tx
                                    .send(Event::Rejected(text, "Body input lock failed".into()));
                                continue;
                            }
                        };
                        if !ready.load(Ordering::SeqCst) {
                            busy.store(false, Ordering::SeqCst);
                            let _ = event_tx.send(Event::Rejected(
                                text,
                                "Connect and wait for the Body first".into(),
                            ));
                            continue;
                        }
                        let result = writeln!(out, "{msg}").and_then(|_| out.flush());
                        if let Err(e) = result {
                            busy.store(false, Ordering::SeqCst);
                            let _ =
                                event_tx.send(Event::Rejected(text, format!("Send failed: {e}")));
                        } else {
                            scoped(&event_tx, generation, Event::Accepted(text));
                        }
                    } else {
                        let _ = event_tx.send(Event::Rejected(text, "Not connected".into()));
                    }
                }
            }
        }
        if let Some((mut child, writer, _, _)) = session {
            if let Ok(mut out) = writer.try_lock() {
                let _ = writeln!(out, "{}", json!({"type":"shutdown"})).and_then(|_| out.flush());
            }
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(25))
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
        }
    });
    (cmd_tx, event_rx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocol_stream_preserves_text_and_terminal_events() {
        let input = [
            r#"{"type":"ready","protocol_version":1}"#,
            r#"{"type":"text_delta","text":"Hello"}"#,
            r#"{"type":"text_replace","text":"Hello world"}"#,
            r#"{"type":"speak","text":"Hello world"}"#,
            r#"{"type":"turn_done","cancelled":false}"#,
        ]
        .join("\n");
        let (tx, rx) = mpsc::channel();
        let ready = Arc::new(AtomicBool::new(false));
        let busy = Arc::new(AtomicBool::new(true));
        reader(
            input.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            ready.clone(),
            busy.clone(),
            9,
        );
        let events: Vec<_> = rx
            .try_iter()
            .filter_map(|event| match event {
                Event::Scoped(9, inner) => Some(*inner),
                _ => None,
            })
            .collect();
        assert!(matches!(&events[0], Event::Ready));
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::Delta(t) if t == "Hello")));
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::Replace(t) if t == "Hello world")));
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::Reply(t) if t == "Hello world")));
        assert!(events.iter().any(|e| matches!(e, Event::Done)));
        assert!(matches!(events.last(), Some(Event::Disconnected)));
        assert!(!ready.load(Ordering::SeqCst));
        assert!(!busy.load(Ordering::SeqCst));
    }

    #[test]
    fn malformed_protocol_values_do_not_block_handshake() {
        let data = concat!(
            "[]\n",
            "null\n",
            r#"{"type":""}"#,
            "\n",
            r#"{"type":"ready","protocol_version":1}"#
        );
        let (tx, rx) = mpsc::channel();
        reader(
            data.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            10,
        );
        let events: Vec<_> = rx.try_iter().collect();
        assert_eq!(events.iter().filter(|e| matches!(e,Event::Scoped(_,inner) if matches!(inner.as_ref(),Event::Status(s) if s=="Invalid backend protocol message"))).count(),3);
        assert!(events
            .iter()
            .any(|e| matches!(e,Event::Scoped(_,inner) if matches!(inner.as_ref(),Event::Ready))));
    }
    #[test]
    fn prehandshake_reply_is_ignored() {
        let data = concat!(
            r#"{"type":"speak","text":"stale"}"#,
            "\n",
            r#"{"type":"ready","protocol_version":1}"#,
            "\n",
            r#"{"type":"speak","text":"valid"}"#
        );
        let (tx, rx) = mpsc::channel();
        reader(
            data.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            8,
        );
        let events: Vec<_> = rx.try_iter().collect();
        assert!(!events.iter().any(|e| matches!(e,Event::Scoped(_,inner) if matches!(inner.as_ref(),Event::Reply(t) if t=="stale"))));
        assert!(events.iter().any(|e| matches!(e,Event::Scoped(_,inner) if matches!(inner.as_ref(),Event::Reply(t) if t=="valid"))));
    }
    #[test]
    fn handshake_emits_ready_before_status() {
        let (tx, rx) = mpsc::channel();
        reader(
            br#"{"type":"ready","protocol_version":1}"#.as_slice(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            11,
        );
        let events: Vec<_> = rx.try_iter().collect();
        assert!(
            matches!(&events[0],Event::Scoped(11,inner) if matches!(inner.as_ref(),Event::Ready))
        );
        assert!(
            matches!(&events[1],Event::Scoped(11,inner) if matches!(inner.as_ref(),Event::Status(s) if s=="Python JARVIS ready"))
        );
    }
    #[test]
    fn agent_rows_keep_real_backend_data() {
        let data = concat!(
            r#"{"type":"ready","protocol_version":1}"#,
            "\n",
            r#"{"type":"agents","agents":[{"name":"Memory","kind":"MemoryAgent","status":"Ready","hint":"Remember facts"}]}"#
        );
        let (tx, rx) = mpsc::channel();
        reader(
            data.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            13,
        );
        assert!(rx.try_iter().any(|e| matches!(e, Event::Scoped(13, inner)
            if matches!(inner.as_ref(), Event::Agents(rows)
                if rows.len() == 1 && rows[0].0 == "Memory" && rows[0].2 == "Ready"))));
    }
    #[test]
    fn voice_transcript_preserves_unicode() {
        let data = concat!(
            r#"{"type":"ready","protocol_version":1}"#,
            "\n",
            r#"{"type":"voice_transcript","text":"नमस्ते"}"#
        );
        let (tx, rx) = mpsc::channel();
        reader(
            data.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            12,
        );
        assert!(rx.try_iter().any(|e| matches!(e,Event::Scoped(12,inner) if matches!(inner.as_ref(),Event::VoiceTranscript(t) if t=="नमस्ते"))));
    }
    #[test]
    fn voice_done_is_distinct_from_text_completion() {
        let data = concat!(
            r#"{"type":"ready","protocol_version":1}"#,
            "\n",
            r#"{"type":"voice_done","operation":"speech"}"#
        );
        let (tx, rx) = mpsc::channel();
        reader(
            data.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            13,
        );
        let events: Vec<_> = rx.try_iter().collect();
        assert!(events.iter().any(
            |e| matches!(e,Event::Scoped(_,inner) if matches!(inner.as_ref(),Event::VoiceDone))
        ));
        assert!(!events
            .iter()
            .any(|e| matches!(e,Event::Scoped(_,inner) if matches!(inner.as_ref(),Event::Done))));
    }
    #[test]
    fn duplicate_ready_emits_once() {
        let line = br#"{"type":"ready","protocol_version":1}"#;
        let data = [line.as_slice(), b"\n", line.as_slice(), b"\n"].concat();
        let (tx, rx) = mpsc::channel();
        reader(
            data.as_slice(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            6,
        );
        assert_eq!(rx.try_iter().filter(|e| matches!(e, Event::Scoped(_, inner) if matches!(inner.as_ref(), Event::Ready))).count(), 1);
    }
    #[test]
    fn incompatible_protocol_never_becomes_ready() {
        let (tx, rx) = mpsc::channel();
        let ready = Arc::new(AtomicBool::new(false));
        reader(
            br#"{"type":"ready","protocol_version":2}"#.as_slice(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            ready.clone(),
            Arc::new(AtomicBool::new(false)),
            3,
        );
        assert!(!ready.load(Ordering::SeqCst));
        assert!(!rx
            .try_iter()
            .any(|e| matches!(e, Event::Scoped(_, inner) if matches!(*inner, Event::Ready))));
    }
    #[test]
    fn failed_turn_never_emits_done() {
        let input = concat!(
            r#"{"type":"ready","protocol_version":1}"#,
            "\n",
            r#"{"type":"turn_done","cancelled":false,"failed":true}"#
        );
        let (tx, rx) = mpsc::channel();
        reader(
            input.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(true)),
            5,
        );
        let events: Vec<_> = rx.try_iter().collect();
        assert!(events.iter().any(
            |e| matches!(e, Event::Scoped(_, inner) if matches!(inner.as_ref(), Event::Failed))
        ));
        assert!(!events.iter().any(
            |e| matches!(e, Event::Scoped(_, inner) if matches!(inner.as_ref(), Event::Done))
        ));
        assert!(events.iter().any(
            |e| matches!(e, Event::Scoped(_, inner) if matches!(inner.as_ref(), Event::Ready))
        ));
    }
    #[test]
    fn cancelled_stream_does_not_emit_done() {
        let input = concat!(
            r#"{"type":"ready","protocol_version":1}"#,
            "\n",
            r#"{"type":"turn_done","cancelled":true}"#
        );
        let (tx, rx) = mpsc::channel();
        reader(
            input.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(true)),
            4,
        );
        let events: Vec<_> = rx.try_iter().collect();
        assert!(events.iter().any(
            |e| matches!(e, Event::Scoped(4, inner) if matches!(inner.as_ref(), Event::Cancelled))
        ));
        assert!(!events.iter().any(
            |e| matches!(e, Event::Scoped(_, inner) if matches!(inner.as_ref(), Event::Done))
        ));
    }

    #[test]
    fn reads_protocol_fields_without_panicking() {
        let v = json!({"type":"speak","text":"hello"});
        assert_eq!(kind(&v), "speak");
        assert_eq!(field(&v, "text"), "hello");
        assert_eq!(field(&v, "missing"), "");
    }
    #[test]
    fn stale_generations_are_rejected() {
        assert!(!current_generation(2, 1));
        assert!(current_generation(2, 2));
        assert!(!current_generation(0, 0));
        assert!(!current_generation(2, 3));
    }
    #[test]
    fn scoped_events_preserve_generation() {
        let (tx, rx) = mpsc::channel();
        scoped(&tx, 7, Event::Disconnected);
        assert!(
            matches!(rx.recv().unwrap(),Event::Scoped(7,event) if matches!(*event,Event::Disconnected))
        );
    }
    #[test]
    fn tool_calls_are_distinct_from_text() {
        assert_eq!(kind(&json!({"type":"tool_call"})), "tool_call");
        assert_ne!(kind(&json!({"type":"tool_call"})), "speak");
    }
    #[test]
    fn backend_error_is_distinct_from_status() {
        let input = concat!(
            r#"{"type":"ready","protocol_version":1}"#,
            "\n",
            r#"{"type":"error","text":"No speech recognized"}"#
        );
        let (tx, rx) = mpsc::channel();
        reader(
            input.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            1,
        );
        let events: Vec<_> = rx.try_iter().collect();
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Scoped(_, inner)
                if matches!(inner.as_ref(), Event::Error(text) if text == "No speech recognized")
        )));
    }
    #[test]
    fn parses_tools_plan_and_attachment_events() {
        let input = concat!(
            r#"{"type":"ready","protocol_version":1}"#,
            "\n",
            r#"{"type":"tools","tools":[{"name":"read_files","kind":"files","status":"Allowed","hint":"Reads"}],"recent":["12:00:00 read_files — ok"]}"#,
            "\n",
            r#"{"type":"task_plan","text":"Goal: test"}"#,
            "\n",
            r#"{"type":"attachment","name":"notes.txt","text":"hello"}"#,
            "\n",
            r#"{"type":"attachment_error","text":"Too large"}"#
        );
        let (tx, rx) = mpsc::channel();
        reader(
            input.as_bytes(),
            Arc::new(Mutex::new(Vec::<u8>::new())),
            tx,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            2,
        );
        let events: Vec<_> = rx.try_iter().collect();
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Scoped(_, inner)
                if matches!(inner.as_ref(), Event::Tools(rows, recent)
                    if rows == &vec![("read_files".into(), "files".into(), "Allowed".into(), "Reads".into())]
                    && recent.len() == 1)
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Scoped(_, inner)
                if matches!(inner.as_ref(), Event::TaskPlan(text) if text == "Goal: test")
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Scoped(_, inner)
                if matches!(inner.as_ref(), Event::Attachment(name, text)
                    if name == "notes.txt" && text == "hello")
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Scoped(_, inner)
                if matches!(inner.as_ref(), Event::AttachmentError(text) if text == "Too large")
        )));
    }
}
