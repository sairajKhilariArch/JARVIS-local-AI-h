//! Development-only, text-only adapter to the existing NDJSON brain.
//! It intentionally denies all tool calls: the GUI must not bypass Body policy.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command as ProcessCommand, Stdio},
    sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex},
    thread,
};

pub enum Command { Connect, Text(String) }
pub enum Event { Status(String), Reply(String) }
type Writer = Arc<Mutex<ChildStdin>>;

fn emit(tx: &mpsc::Sender<Event>, text: impl Into<String>) {
    let _ = tx.send(Event::Status(text.into()));
}
fn write_message(writer: &Writer, value: &Value) -> Result<(), String> {
    let mut out = writer.lock().map_err(|_| "stdin lock poisoned")?;
    writeln!(out, "{value}").and_then(|_| out.flush()).map_err(|e| e.to_string())
}
fn kind(value: &Value) -> &str {
    value.get("type").and_then(Value::as_str).unwrap_or("")
}
fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or("")
}
fn spawn_brain() -> Result<Child, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent()
        .ok_or("repository root unavailable")?.to_path_buf();
    let default_python = if cfg!(windows) {
        root.join(".venv/Scripts/python.exe")
    } else {
        root.join(".venv/bin/python")
    };
    let python = std::env::var_os("JARVIS_GUI_PYTHON")
        .map(PathBuf::from).unwrap_or(default_python);
    ProcessCommand::new(python)
        .arg("-u").arg(root.join("brain/main.py")).arg(root.join("config.toml"))
        .current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(Stdio::inherit()).spawn().map_err(|e| e.to_string())
}
fn reader(
    stdout: std::process::ChildStdout, writer: Writer, tx: mpsc::Sender<Event>,
    ready: Arc<AtomicBool>, busy: Arc<AtomicBool>,
) {
    for line in BufReader::new(stdout).lines() {
        let line = match line { Ok(line) => line, Err(e) => { emit(&tx, format!("Read error: {e}")); break; } };
        let value: Value = match serde_json::from_str(&line) {
            Ok(v) => v, Err(_) => { emit(&tx, "Invalid backend protocol message"); continue; }
        };
        match kind(&value) {
            "ready" => { ready.store(true, Ordering::SeqCst); emit(&tx, "Brain ready — text preview, tools disabled"); }
            "status" => emit(&tx, field(&value, "text")),
            "speak" => { let _ = tx.send(Event::Reply(field(&value, "text").to_owned())); }
            "turn_done" => { busy.store(false, Ordering::SeqCst); emit(&tx, "Brain ready — text preview, tools disabled"); }
            "tool_call" => {
                // Never execute or approve a tool from this experimental adapter.
                let result = json!({"type":"tool_result","call_id":field(&value,"call_id"),
                    "ok":false,"output":"","error":"Tool execution disabled in GUI preview"});
                if let Err(e) = write_message(&writer, &result) { emit(&tx, format!("Tool denial failed: {e}")); }
                emit(&tx, "Tool request denied — use the existing desktop application for tools");
            }
            _ => {}
        }
    }
    ready.store(false, Ordering::SeqCst);
    busy.store(false, Ordering::SeqCst);
    emit(&tx, "Brain disconnected");
}
pub fn start() -> (mpsc::Sender<Command>, mpsc::Receiver<Event>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();
    thread::spawn(move || {
        let mut session: Option<(Child, Writer, Arc<AtomicBool>, Arc<AtomicBool>)> = None;
        while let Ok(command) = cmd_rx.recv() {
            match command {
                Command::Connect => {
                    if let Some((child, _, ready, _)) = session.as_mut() {
                        match child.try_wait() {
                            Ok(None) => { emit(&event_tx, if ready.load(Ordering::SeqCst) { "Already connected" } else { "Brain starting" }); continue; }
                            Ok(Some(_)) => {}
                            Err(e) => { emit(&event_tx, format!("Process status error: {e}")); continue; }
                        }
                    }
                    session = None;
                    emit(&event_tx, "Starting configured brain…");
                    match spawn_brain() {
                        Ok(mut child) => {
                            let stdin = child.stdin.take();
                            let stdout = child.stdout.take();
                            match (stdin, stdout) {
                                (Some(stdin), Some(stdout)) => {
                                    let writer = Arc::new(Mutex::new(stdin));
                                    let ready = Arc::new(AtomicBool::new(false));
                                    let busy = Arc::new(AtomicBool::new(false));
                                    let args = (stdout, writer.clone(), event_tx.clone(), ready.clone(), busy.clone());
                                    thread::spawn(move || reader(args.0, args.1, args.2, args.3, args.4));
                                    session = Some((child, writer, ready, busy));
                                }
                                _ => { let _ = child.kill(); let _ = child.wait(); emit(&event_tx, "Could not open brain pipes"); }
                            }
                        }
                        Err(e) => emit(&event_tx, format!("Cannot start brain: {e}")),
                    }
                }
                Command::Text(text) => {
                    if text.trim().is_empty() { continue; }
                    if let Some((_, writer, ready, busy)) = session.as_ref() {
                        if !ready.load(Ordering::SeqCst) { emit(&event_tx, "Connect and wait for the brain first"); continue; }
                        if busy.swap(true, Ordering::SeqCst) { emit(&event_tx, "Wait for the current turn"); continue; }
                        let msg = json!({"type":"user_text","text":text});
                        if let Err(e) = write_message(writer, &msg) {
                            busy.store(false, Ordering::SeqCst);
                            emit(&event_tx, format!("Send failed: {e}"));
                        } else { emit(&event_tx, "Processing text…"); }
                    } else { emit(&event_tx, "Not connected"); }
                }
            }
        }
        if let Some((mut child, writer, _, _)) = session {
            let _ = write_message(&writer, &json!({"type":"shutdown"}));
            let _ = child.kill();
            let _ = child.wait();
        }
    });
    (cmd_tx, event_rx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_protocol_fields_without_panicking() {
        let v = json!({"type":"speak","text":"hello"});
        assert_eq!(kind(&v), "speak");
        assert_eq!(field(&v,"text"), "hello");
        assert_eq!(field(&v,"missing"), "");
    }
    #[test]
    fn tool_calls_are_distinct_from_text() {
        assert_eq!(kind(&json!({"type":"tool_call"})), "tool_call");
        assert_ne!(kind(&json!({"type":"tool_call"})), "speak");
    }
}
