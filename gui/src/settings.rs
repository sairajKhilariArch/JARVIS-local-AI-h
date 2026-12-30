//! Small local UI preferences, separate from conversation history.
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub compact: bool,
    pub reduce_motion: bool,
    pub auto_speak: bool,
}

fn path() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .ok_or("No local state directory")?;
    Ok(base.join("jarvis").join("gui-settings-v1.json"))
}
fn decode(bytes: &[u8]) -> Result<Settings, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if !v.is_object() {
        return Err("Settings must be an object".into());
    }
    if v["version"].as_u64() != Some(1) {
        return Err("Unsupported settings version".into());
    }
    Ok(Settings {
        compact: v["compact"].as_bool().ok_or("Missing compact setting")?,
        auto_speak: match v.get("auto_speak") {
            None => false,
            Some(value) => value.as_bool().ok_or("Invalid auto_speak setting")?,
        },
        reduce_motion: match v.get("reduce_motion") {
            None => false,
            Some(value) => value.as_bool().ok_or("Invalid reduce_motion setting")?,
        },
    })
}
fn backup(p: &Path) -> PathBuf {
    p.with_extension("backup")
}
fn load_at(p: &Path) -> Result<Settings, String> {
    match fs::read(p) {
        Ok(bytes) => decode(&bytes).or_else(|e| {
            fs::read(backup(p))
                .map_err(|b| format!("{e}; backup: {b}"))
                .and_then(|b| decode(&b))
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match fs::read(backup(p)) {
            Ok(b) => decode(&b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(e.to_string()),
        },
        Err(e) => Err(e.to_string()),
    }
}
pub fn load() -> Result<Settings, String> {
    load_at(&path()?)
}
fn save_at(p: &Path, s: Settings) -> Result<(), String> {
    let parent = p.parent().ok_or("Invalid settings path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("tmp");
    let bytes=serde_json::to_vec(&serde_json::json!({"version":1,"compact":s.compact,"reduce_motion":s.reduce_motion,"auto_speak":s.auto_speak})).map_err(|e|e.to_string())?;
    use std::io::Write;
    let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    if p.exists() {
        let old = fs::read(p).map_err(|e| e.to_string())?;
        if decode(&old).is_ok() {
            let bt = p.with_extension("backup.tmp");
            let mut f = fs::File::create(&bt).map_err(|e| e.to_string())?;
            f.write_all(&old)
                .and_then(|_| f.sync_all())
                .map_err(|e| e.to_string())?;
            drop(f);
            if backup(p).exists() {
                fs::remove_file(backup(p)).map_err(|e| e.to_string())?;
            }
            fs::rename(bt, backup(p)).map_err(|e| e.to_string())?;
        } else {
            let saved = fs::read(backup(p))
                .map_err(|e| format!("Invalid settings; recovery backup: {e}"))?;
            decode(&saved).map_err(|e| format!("Invalid recovery backup: {e}"))?;
        }
        fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    fs::rename(tmp, p).map_err(|e| e.to_string())
}
pub fn save(s: Settings) -> Result<(), String> {
    save_at(&path()?, s)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "jarvis-settings-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir.join("settings.json")
    }
    #[test]
    fn defaults_when_absent() {
        let p = temp();
        assert_eq!(load_at(&p).unwrap(), Settings::default());
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn saves_and_loads() {
        let p = temp();
        let s = Settings {
            compact: true,
            reduce_motion: false,
            auto_speak: false,
        };
        save_at(&p, s).unwrap();
        assert_eq!(load_at(&p).unwrap(), s);
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn recovers_previous_value() {
        let p = temp();
        save_at(
            &p,
            Settings {
                compact: true,
                reduce_motion: false,
                auto_speak: false,
            },
        )
        .unwrap();
        save_at(
            &p,
            Settings {
                compact: false,
                reduce_motion: false,
                auto_speak: false,
            },
        )
        .unwrap();
        fs::write(&p, b"bad").unwrap();
        assert_eq!(
            load_at(&p).unwrap(),
            Settings {
                compact: true,
                reduce_motion: false,
                auto_speak: false
            }
        );
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn refuses_to_overwrite_two_corrupt_copies() {
        let p = temp();
        fs::write(&p, b"bad").unwrap();
        fs::write(backup(&p), b"also bad").unwrap();
        assert!(save_at(
            &p,
            Settings {
                compact: true,
                reduce_motion: false,
                auto_speak: false
            }
        )
        .is_err());
        assert_eq!(fs::read(&p).unwrap(), b"bad");
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn reads_legacy_settings() {
        let s = decode(br#"{"version":1,"compact":true}"#).unwrap();
        assert!(s.compact);
        assert!(!s.reduce_motion);
    }
    #[test]
    fn motion_roundtrip() {
        let p = temp();
        let s = Settings {
            compact: false,
            reduce_motion: true,
            auto_speak: false,
        };
        save_at(&p, s).unwrap();
        assert_eq!(load_at(&p).unwrap(), s);
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn rejects_invalid_motion_type() {
        assert!(decode(br#"{"version":1,"compact":true,"reduce_motion":"yes"}"#).is_err());
    }
    #[test]
    fn rejects_unknown_version() {
        assert!(decode(br#"{"version":2,"compact":true}"#).is_err());
    }
    #[test]
    fn auto_voice_roundtrip() {
        let p = temp();
        let s = Settings {
            compact: false,
            reduce_motion: false,
            auto_speak: true,
        };
        save_at(&p, s).unwrap();
        assert_eq!(load_at(&p).unwrap(), s);
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn rejects_invalid_auto_voice() {
        assert!(decode(br#"{"version":1,"compact":true,"auto_speak":"yes"}"#).is_err());
    }
}
