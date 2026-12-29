//! Development-only, text-only adapter to the existing NDJSON Body.
//! It intentionally denies all tool calls: the GUI must not bypass Body policy.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command as ProcessCommand, Stdio},
    sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

pub enum Command { Connect, Text(String), Shutdown }
pub enum Event { Status(String), Reply(String), Delta(String), Accepted(String), Rejected(String, String), Done, Disconnected, Ready }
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
fn spawn_body() -> Result<Child, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent()
        .ok_or("repository root unavailable")?.to_path_buf();
    let executable = std::env::var_os("JARVIS_GUI_BODY").map(PathBuf::from).unwrap_or_else(|| {
        root.join("body").join("target").join("debug")
            .join(if cfg!(windows) { "jarvis-body.exe" } else { "jarvis-body" })
    });
    ProcessCommand::new(executable)
        .arg("--gui-stdio").arg("--config").arg(root.join("config.toml"))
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
        // Serialize backend events with submission acknowledgement.
        let _guard = match writer.lock() { Ok(g) => g, Err(_) => break };
        match kind(&value) {
            "ready" => { ready.store(true, Ordering::SeqCst); let _ = tx.send(Event::Ready); emit(&tx, "Body ready — text preview, tools disabled"); }
            "status" => emit(&tx, field(&value, "text")),
            "text_delta" => { let _ = tx.send(Event::Delta(field(&value, "text").to_owned())); }
            "speak" => { let _ = tx.send(Event::Reply(field(&value, "text").to_owned())); }
            "turn_done" => { busy.store(false, Ordering::SeqCst); let _ = tx.send(Event::Done); emit(&tx, "Brain ready — text preview, tools disabled"); }
            "tool_call" => emit(&tx, "Unexpected direct tool call; ignored"),
            _ => {}
        }
    }
    let _guard = writer.lock().ok();
    ready.store(false, Ordering::SeqCst);
    busy.store(false, Ordering::SeqCst);
    let _ = tx.send(Event::Disconnected);
    emit(&tx, "Body disconnected — unfinished response discarded; reconnect to retry");
}
pub fn start() -> (mpsc::Sender<Command>, mpsc::Receiver<Event>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();
    thread::spawn(move || {
        let mut session: Option<(Child, Writer, Arc<AtomicBool>, Arc<AtomicBool>, thread::JoinHandle<()>)> = None;
        while let Ok(command) = cmd_rx.recv() {
            match command {
                Command::Shutdown => break,
                Command::Connect => {
                    if let Some((child, _, ready, _, _)) = session.as_mut() {
                        match child.try_wait() {
                            Ok(None) => { emit(&event_tx, if ready.load(Ordering::SeqCst) { "Already connected" } else { "Brain starting" }); continue; }
                            Ok(Some(_)) => {}
                            Err(e) => { emit(&event_tx, format!("Process status error: {e}")); continue; }
                        }
                    }
                    if let Some((mut old, _, _, _, reader)) = session.take() {
                        let _ = old.wait();
                        let _ = reader.join();
                    }
                    emit(&event_tx, "Starting Rust Body…");
                    match spawn_body() {
                        Ok(mut child) => {
                            let stdin = child.stdin.take();
                            let stdout = child.stdout.take();
                            match (stdin, stdout) {
                                (Some(stdin), Some(stdout)) => {
                                    let writer = Arc::new(Mutex::new(stdin));
                                    let ready = Arc::new(AtomicBool::new(false));
                                    let busy = Arc::new(AtomicBool::new(false));
                                    let args = (stdout, writer.clone(), event_tx.clone(), ready.clone(), busy.clone());
                                    let reader = thread::spawn(move || reader(args.0, args.1, args.2, args.3, args.4));
                                    session = Some((child, writer, ready, busy, reader));
                                }
                                _ => { let _ = child.kill(); let _ = child.wait(); emit(&event_tx, "Could not open brain pipes"); }
                            }
                        }
                        Err(e) => emit(&event_tx, format!("Cannot start Body: {e}")),
                    }
                }
                Command::Text(text) => {
                    if text.trim().is_empty() { let _ = event_tx.send(Event::Rejected(text, "Empty message".into())); continue; }
                    if let Some((_, writer, ready, busy, _)) = session.as_ref() {
                        if busy.swap(true, Ordering::SeqCst) { let _ = event_tx.send(Event::Rejected(text, "Wait for the current turn".into())); continue; }
                        let msg = json!({"type":"user_text","text":text});
                        let mut out = match writer.lock() { Ok(out) => out, Err(_) => { busy.store(false, Ordering::SeqCst); let _ = event_tx.send(Event::Rejected(text, "Body input lock failed".into())); continue; } };
                        if !ready.load(Ordering::SeqCst) { busy.store(false, Ordering::SeqCst); let _ = event_tx.send(Event::Rejected(text, "Connect and wait for the Body first".into())); continue; }
                        let result = writeln!(out, "{msg}").and_then(|_| out.flush());
                        if let Err(e) = result {
                            busy.store(false, Ordering::SeqCst);
                            let _ = event_tx.send(Event::Rejected(text, format!("Send failed: {e}")));
                        } else { let _ = event_tx.send(Event::Accepted(text)); emit(&event_tx, "Processing text…"); }
                    } else { let _ = event_tx.send(Event::Rejected(text, "Not connected".into())); }
                }
            }
        }
        if let Some((mut child, writer, _, _, reader)) = session {
            if let Ok(mut out) = writer.try_lock() { let _ = writeln!(out, "{}", json!({"type":"shutdown"})).and_then(|_| out.flush()); }
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(25)),
                    _ => { let _ = child.kill(); let _ = child.wait(); break; }
                }
            }
            let _ = reader.join();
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
