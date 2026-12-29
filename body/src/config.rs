use serde::Deserialize;
use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub ollama: Ollama,
    pub ipc: Ipc,
    pub limits: Limits,
    pub audio: Audio,
    #[serde(default)]
    pub tts: Tts,
    pub hotkey: Hotkey,
    pub apps: Apps,
    pub folders: Folders,
    #[serde(default)]
    pub aliases: HashMap<String, String>,
    #[serde(default)]
    pub risk: Risk,
    pub logging: Logging,
    pub read: Read,
    #[serde(skip)]
    pub root: PathBuf,
    #[serde(skip)]
    pub path: PathBuf,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Ollama {
    pub base_url: String,
    pub model: String,
    #[serde(default = "default_timeout")]
    pub timeout_s: u64,
}

fn default_timeout() -> u64 { 120 }

#[derive(Debug, Clone, Deserialize)]
pub struct Ipc {
    #[serde(default = "default_heartbeat")]
    pub heartbeat_s: u64,
    #[serde(default = "default_miss")]
    pub heartbeat_miss_limit: u64,
    #[serde(default = "default_tool_timeout")]
    pub tool_timeout_s: u64,
    #[serde(default = "default_restart")]
    pub restart_limit: usize,
    #[serde(default = "default_window")]
    pub restart_window_s: u64,
    pub python_executable: String,
    #[serde(default)]
    pub python_args: Vec<String>,
}

fn default_heartbeat() -> u64 { 10 }
fn default_miss() -> u64 { 2 }
fn default_tool_timeout() -> u64 { 60 }
fn default_restart() -> usize { 3 }
fn default_window() -> u64 { 60 }

#[derive(Debug, Clone, Deserialize)]
pub struct Limits {
    #[serde(default = "default_steps")]
    pub max_steps: usize,
    #[serde(default = "default_task")]
    pub task_timeout_s: u64,
}

fn default_steps() -> usize { 8 }
fn default_task() -> u64 { 120 }

#[derive(Debug, Clone, Deserialize)]
pub struct Audio {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_rate")]
    pub sample_rate: u32,
    #[serde(default = "default_channels")]
    pub channels: u16,
    #[serde(default = "default_silence")]
    pub silence_ms: u64,
    #[serde(default = "default_utterance")]
    pub max_utterance_s: u64,
    #[serde(default = "default_energy")]
    pub energy_threshold: f32,
    #[serde(default)]
    pub device: String,
}

fn default_true() -> bool { true }
fn default_rate() -> u32 { 16000 }
fn default_channels() -> u16 { 1 }
fn default_silence() -> u64 { 1000 }
fn default_utterance() -> u64 { 15 }
fn default_energy() -> f32 { 0.012 }

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Tts {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_tts_rate")]
    pub rate: f32,
}

fn default_tts_rate() -> f32 { 1.0 }

#[derive(Debug, Clone, Deserialize)]
pub struct Hotkey {
    #[serde(default = "default_hotkey")]
    pub toggle: String,
}

fn default_hotkey() -> String { "CONTROL+SPACE".to_string() }

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Apps {
    #[serde(default)]
    pub allowed: Vec<String>,
    #[serde(default)]
    pub windows: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub linux: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub macos: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Folders {
    #[serde(default)]
    pub documents: String,
    #[serde(default)]
    pub downloads: String,
    #[serde(default)]
    pub desktop: String,
    #[serde(default)]
    pub linux: HashMap<String, String>,
    #[serde(default)]
    pub macos: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Risk {
    #[serde(default)]
    pub automatic: Vec<String>,
    #[serde(default)]
    pub confirm: Vec<String>,
    #[serde(default)]
    pub never: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Logging {
    pub directory: String,
    pub body_file: String,
    pub brain_file: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Read {
    #[serde(default = "default_file")]
    pub max_file_bytes: usize,
    #[serde(default = "default_entries")]
    pub max_list_entries: usize,
}

fn default_file() -> usize { 200000 }
fn default_entries() -> usize { 200 }

pub fn expand(value: &str) -> String {
    let mut text = value.to_string();

    if text.starts_with("~/") || text.starts_with("~\\") {
        if let Ok(home) = env::var("USERPROFILE").or_else(|_| env::var("HOME")) {
            text = format!("{}{}", home, &text[1..]);
        }
    }

    for (key, item) in env::vars() {
        let marker = format!("%{}%", key);
        text = text.replace(&marker, &item);
        let dollar = format!("${}", key);
        text = text.replace(&dollar, &item);
    }

    text
}

impl Config {
    pub fn load(path: &Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read config: {error}"))?;
        let mut config: Config = toml::from_str(&text)
            .map_err(|error| format!("cannot parse config: {error}"))?;
        let parent = path.parent().unwrap_or(Path::new("."));
        let parent = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        config.root = std::fs::canonicalize(parent).unwrap_or_else(|_| {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        });
        config.path = std::fs::canonicalize(path)
            .unwrap_or_else(|_| config.root.join(path));
        // Validate shared configuration at startup instead of silently accepting
        // invalid values that would otherwise fail later in a subsystem.
        if config.ollama.base_url.trim().is_empty() || config.ollama.model.trim().is_empty()
            || config.ollama.timeout_s == 0 {
            return Err("ollama base_url, model and positive timeout_s are required".into());
        }
        if config.ipc.tool_timeout_s == 0 || config.limits.max_steps == 0
            || config.limits.task_timeout_s == 0 {
            return Err("tool timeout and task limits must be positive".into());
        }
        if config.audio.channels != 1 {
            return Err("Body audio currently supports mono input only".into());
        }
        // The optional device name is consumed by Python audio configuration;
        // reject control characters before passing shared configuration onward.
        if config.audio.device.chars().any(char::is_control) {
            return Err("audio device contains control characters".into());
        }
        if !config.tts.rate.is_finite() || !(0.25..=4.0).contains(&config.tts.rate) {
            return Err("tts rate must be finite and between 0.25 and 4.0".into());
        }
        if config.aliases.iter().any(|(key, value)| key.trim().is_empty() || value.trim().is_empty()) {
            return Err("aliases must have nonempty keys and values".into());
        }
        if config.risk.automatic.iter().any(|item| config.risk.confirm.contains(item) || config.risk.never.contains(item))
            || config.risk.confirm.iter().any(|item| config.risk.never.contains(item)) {
            return Err("risk automatic, confirm and never lists must not overlap".into());
        }
        if config.logging.brain_file.trim().is_empty() {
            return Err("brain log filename must not be empty".into());
        }
        config.ipc.python_executable = expand(&config.ipc.python_executable);
        Ok(config)
    }

    pub fn python_path(&self) -> PathBuf {
        let path = PathBuf::from(&self.ipc.python_executable);
        if path.is_absolute() {
            path
        } else {
            self.root.join(path)
        }
    }

    pub fn apps_for_os(&self) -> HashMap<String, Vec<String>> {
        if cfg!(windows) {
            self.apps.windows.clone()
        } else if cfg!(target_os = "macos") {
            self.apps.macos.clone()
        } else {
            self.apps.linux.clone()
        }
    }

    pub fn app_paths(&self, name: &str) -> Vec<String> {
        self.apps_for_os()
            .get(&name.to_lowercase())
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|item| expand(&item))
            .collect()
    }

    pub fn folder_map(&self) -> HashMap<String, String> {
        let mut result = HashMap::new();
        for (key, value) in [
            ("documents", &self.folders.documents),
            ("downloads", &self.folders.downloads),
            ("desktop", &self.folders.desktop),
        ] {
            if !value.trim().is_empty() {
                result.insert(key.to_string(), expand(value));
            }
        }
        let platform = if cfg!(windows) {
            HashMap::new()
        } else if cfg!(target_os = "macos") {
            self.folders.macos.clone()
        } else {
            self.folders.linux.clone()
        };
        for (key, value) in platform {
            result.insert(key, expand(&value));
        }
        result
    }

    pub fn log_dir(&self) -> PathBuf {
        self.root.join(&self.logging.directory)
    }
}
