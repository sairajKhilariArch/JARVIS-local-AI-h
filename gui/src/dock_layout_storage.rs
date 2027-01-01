//! Durable storage for the dock layout, with validation and a recovery backup.
use crate::dock_layout::LayoutModel;
use std::{fs, io::Write, path::{Path, PathBuf}};

fn path() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .ok_or("No local state directory")?;
    Ok(base.join("jarvis").join("dock-layout-v1.json"))
}
fn backup(path: &Path) -> PathBuf { path.with_extension("backup") }

fn decode(bytes: &[u8]) -> Result<LayoutModel, String> {
    let source = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
    LayoutModel::from_json(source)
}

fn load_at(path: &Path) -> Result<LayoutModel, String> {
    match fs::read(path) {
        Ok(bytes) => decode(&bytes).or_else(|primary| {
            fs::read(backup(path)).map_err(|recovery| format!("{primary}; backup: {recovery}"))
                .and_then(|bytes| decode(&bytes))
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => match fs::read(backup(path)) {
            Ok(bytes) => decode(&bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(LayoutModel::default()),
            Err(error) => Err(error.to_string()),
        },
        Err(error) => Err(error.to_string()),
    }
}

fn save_at(path: &Path, layout: &LayoutModel) -> Result<(), String> {
    let parent = path.parent().ok_or("Invalid dock layout path")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let json = layout.to_json()?;
    let temp = path.with_extension("tmp");
    let mut file = fs::File::create(&temp).map_err(|error| error.to_string())?;
    file.write_all(json.as_bytes()).and_then(|_| file.sync_all()).map_err(|error| error.to_string())?;
    drop(file);

    if path.exists() {
        let current = fs::read(path).map_err(|error| error.to_string())?;
        if decode(&current).is_ok() {
            let backup_temp = path.with_extension("backup.tmp");
            let mut file = fs::File::create(&backup_temp).map_err(|error| error.to_string())?;
            file.write_all(&current).and_then(|_| file.sync_all()).map_err(|error| error.to_string())?;
            drop(file);
            if backup(path).exists() { fs::remove_file(backup(path)).map_err(|error| error.to_string())?; }
            fs::rename(backup_temp, backup(path)).map_err(|error| error.to_string())?;
        } else {
            let previous = fs::read(backup(path)).map_err(|error| format!("Invalid dock layout; recovery backup: {error}"))?;
            decode(&previous).map_err(|error| format!("Invalid dock layout recovery backup: {error}"))?;
        }
        fs::remove_file(path).map_err(|error| error.to_string())?;
    }
    fs::rename(temp, path).map_err(|error| error.to_string())
}

/// Loads a validated saved layout, or the default layout on first launch.
pub fn load() -> Result<LayoutModel, String> { load_at(&path()?) }
/// Saves a validated layout and preserves the previous valid copy for recovery.
pub fn save(layout: &LayoutModel) -> Result<(), String> { save_at(&path()?, layout) }
/// Resets the persisted layout to the default arrangement.
fn reset_at(path: &Path) -> Result<LayoutModel, String> {
    let layout = LayoutModel::default();
    save_at(path, &layout)?;
    Ok(layout)
}
pub fn reset() -> Result<LayoutModel, String> { reset_at(&path()?) }

#[cfg(test)]
mod tests {
    use super::*;
    fn temp_path() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jarvis-dock-layout-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&dir).unwrap();
        dir.join("dock-layout.json")
    }
    #[test]
    fn missing_file_loads_default_layout() {
        let path = temp_path();
        assert_eq!(load_at(&path).unwrap(), LayoutModel::default());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
    #[test]
    fn saves_and_restores_view_state_and_dock_location() {
        let path = temp_path();
        let mut layout = LayoutModel::default();
        layout.set_view_visible("activity", true).unwrap();
        layout.move_view_to_location("activity", crate::dock_layout::DockLocation::Right).unwrap();
        save_at(&path, &layout).unwrap();
        assert_eq!(load_at(&path).unwrap(), layout);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
    #[test]
    fn recovers_from_corrupt_primary_using_backup() {
        let path = temp_path();
        let first = LayoutModel::default();
        let mut second = first.clone();
        second.set_view_visible("activity", true).unwrap();
        save_at(&path, &first).unwrap();
        save_at(&path, &second).unwrap();
        fs::write(&path, b"not json").unwrap();
        assert_eq!(load_at(&path).unwrap(), first);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
    #[test]
    fn reset_layout_is_saved_as_default() {
        let path = temp_path();
        let mut changed = LayoutModel::default();
        changed.set_view_visible("activity", true).unwrap();
        save_at(&path, &changed).unwrap();
        assert_eq!(reset_at(&path).unwrap(), LayoutModel::default());
        assert_eq!(load_at(&path).unwrap(), LayoutModel::default());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
    #[test]
    fn rejects_corrupt_primary_and_backup() {
        let path = temp_path();
        fs::write(&path, b"bad primary").unwrap();
        fs::write(backup(&path), b"bad backup").unwrap();
        assert!(load_at(&path).is_err());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
