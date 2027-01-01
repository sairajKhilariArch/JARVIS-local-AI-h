//! Dockable view layout: locations, order, visibility, collapse and persistence.
//! The four JARVIS views are fixed; only their layout metadata is stored.

use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::PathBuf};

const VERSION: u64 = 1;
pub const VIEW_IDS: [&str; 4] = ["conversations", "system", "context", "activity"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockLocation {
    Left,
    Right,
    Bottom,
}

impl DockLocation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Bottom => "bottom",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Bottom => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockViewState {
    pub id: String,
    pub title: String,
    pub location: DockLocation,
    pub visible: bool,
    pub collapsed: bool,
    pub order: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockLayout {
    pub views: Vec<DockViewState>,
}

fn default_title(id: &str) -> &'static str {
    match id {
        "conversations" => "Conversations",
        "system" => "System",
        "context" => "Context",
        "activity" => "Activity",
        _ => "View",
    }
}

fn default_view(id: &str) -> DockViewState {
    let (location, order, collapsed) = match id {
        "conversations" => (DockLocation::Left, 0, false),
        "system" => (DockLocation::Right, 0, false),
        "context" => (DockLocation::Right, 1, false),
        "activity" => (DockLocation::Bottom, 0, true),
        _ => (DockLocation::Left, 0, false),
    };
    DockViewState {
        id: id.to_string(),
        title: default_title(id).to_string(),
        location,
        visible: true,
        collapsed,
        order,
    }
}

impl Default for DockLayout {
    fn default() -> Self {
        Self {
            views: VIEW_IDS.iter().map(|id| default_view(id)).collect(),
        }
    }
}

impl DockLayout {
    fn position(&self, id: &str) -> Option<usize> {
        self.views.iter().position(|view| view.id == id)
    }

    fn renumber(&mut self) {
        for location in [DockLocation::Left, DockLocation::Right, DockLocation::Bottom] {
            let mut indices: Vec<usize> = self
                .views
                .iter()
                .enumerate()
                .filter(|(_, view)| view.location == location)
                .map(|(index, _)| index)
                .collect();
            indices.sort_by_key(|&index| (self.views[index].order, index));
            for (order, index) in indices.into_iter().enumerate() {
                self.views[index].order = order;
            }
        }
    }

    /// Ensure all four views exist, drop unknown duplicates and repair order values.
    pub fn normalize(&mut self) {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for view in self.views.drain(..) {
            if !VIEW_IDS.contains(&view.id.as_str()) || !seen.insert(view.id.clone()) {
                continue;
            }
            let mut normalized = default_view(&view.id);
            normalized.location = view.location;
            normalized.visible = view.visible;
            normalized.collapsed = view.collapsed;
            normalized.order = view.order;
            out.push(normalized);
        }
        for id in VIEW_IDS {
            if !seen.contains(id) {
                out.push(default_view(id));
            }
        }
        self.views = out;
        self.renumber();
    }

    pub fn set_visible(&mut self, id: &str, visible: bool) -> bool {
        if let Some(index) = self.position(id) {
            if self.views[index].visible != visible {
                self.views[index].visible = visible;
                return true;
            }
        }
        false
    }

    pub fn set_collapsed(&mut self, id: &str, collapsed: bool) -> bool {
        if let Some(index) = self.position(id) {
            if !collapsed {
                self.views[index].visible = true;
            }
            if self.views[index].collapsed != collapsed {
                self.views[index].collapsed = collapsed;
                return true;
            }
            return !collapsed && self.views[index].visible;
        }
        false
    }

    /// Move a view to a location and append it to the end of that container.
    pub fn move_to_location(&mut self, id: &str, location: DockLocation) -> bool {
        let Some(index) = self.position(id) else {
            return false;
        };
        if self.views[index].location == location && self.views[index].visible {
            return false;
        }
        let next_order = self
            .views
            .iter()
            .filter(|view| view.id != id && view.location == location)
            .count();
        self.views[index].location = location;
        self.views[index].order = next_order;
        self.views[index].visible = true;
        self.renumber();
        true
    }

    /// Reorder a view inside its current container.
    pub fn reorder_view(&mut self, id: &str, target_index: usize) -> bool {
        let Some(index) = self.position(id) else {
            return false;
        };
        let location = self.views[index].location;
        let mut ids: Vec<(usize, String)> = self
            .views
            .iter()
            .filter(|view| view.location == location)
            .map(|view| (view.order, view.id.clone()))
            .collect();
        ids.sort_by_key(|(order, _)| *order);
        let mut ids: Vec<String> = ids.into_iter().map(|(_, id)| id).collect();
        let Some(current) = ids.iter().position(|item| item == id) else {
            return false;
        };
        ids.remove(current);
        let target = target_index.min(ids.len());
        ids.insert(target, id.to_string());
        for (order, view_id) in ids.iter().enumerate() {
            if let Some(view) = self.views.iter_mut().find(|view| &view.id == view_id) {
                view.order = order;
            }
        }
        self.renumber();
        true
    }

    /// Drop a dragged view onto another view header: insert it before the target.
    pub fn drop_before(&mut self, drag_id: &str, target_id: &str) -> bool {
        if drag_id == target_id {
            return false;
        }
        let Some(drag_index) = self.position(drag_id) else {
            return false;
        };
        let Some(target_index) = self.position(target_id) else {
            return false;
        };
        let target_location = self.views[target_index].location;
        let mut target_ids: Vec<(usize, String)> = self
            .views
            .iter()
            .filter(|view| view.location == target_location && view.id != drag_id)
            .map(|view| (view.order, view.id.clone()))
            .collect();
        target_ids.sort_by_key(|(order, _)| *order);
        let mut ids: Vec<String> = target_ids.into_iter().map(|(_, id)| id).collect();
        let insert_at = ids
            .iter()
            .position(|view_id| view_id == target_id)
            .unwrap_or(ids.len());
        ids.insert(insert_at, drag_id.to_string());
        self.views[drag_index].location = target_location;
        self.views[drag_index].visible = true;
        for (order, view_id) in ids.iter().enumerate() {
            if let Some(view) = self.views.iter_mut().find(|view| &view.id == view_id) {
                view.location = target_location;
                view.order = order;
            }
        }
        self.renumber();
        true
    }
}

fn path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("JARVIS_GUI_DOCK_LAYOUT") {
        return Some(path.into());
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_STATE_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))?;
    Some(base.join("jarvis").join("gui-dock-layout.json"))
}

pub fn encode(layout: &DockLayout) -> Vec<u8> {
    let views: Vec<Value> = layout
        .views
        .iter()
        .map(|view| {
            json!({
                "id": view.id,
                "location": view.location.as_str(),
                "visible": view.visible,
                "collapsed": view.collapsed,
                "order": view.order,
            })
        })
        .collect();
    serde_json::to_vec(&json!({"version": VERSION, "views": views}))
        .unwrap_or_else(|_| b"{}".to_vec())
}

pub fn decode(bytes: &[u8]) -> Result<DockLayout, String> {
    let value: Value = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    if value.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return Err("Unsupported dock layout version".into());
    }
    let entries = value
        .get("views")
        .and_then(Value::as_array)
        .ok_or("Missing dock views")?;
    let mut views = Vec::new();
    for entry in entries {
        let id = entry
            .get("id")
            .and_then(Value::as_str)
            .ok_or("Missing dock view id")?;
        if !VIEW_IDS.contains(&id) {
            continue;
        }
        let location = entry
            .get("location")
            .and_then(Value::as_str)
            .and_then(DockLocation::parse)
            .unwrap_or_else(|| default_view(id).location);
        views.push(DockViewState {
            id: id.to_string(),
            title: default_title(id).to_string(),
            location,
            visible: entry
                .get("visible")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            collapsed: entry
                .get("collapsed")
                .and_then(Value::as_bool)
                .unwrap_or_else(|| default_view(id).collapsed),
            order: entry.get("order").and_then(Value::as_u64).unwrap_or(0) as usize,
        });
    }
    let mut layout = DockLayout { views };
    layout.normalize();
    Ok(layout)
}

pub fn load() -> DockLayout {
    path()
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| decode(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(layout: &DockLayout) -> Result<(), String> {
    let path = path().ok_or("No local state directory")?;
    let parent = path.parent().ok_or("Invalid dock layout path")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let temp = path.with_extension("tmp");
    fs::write(&temp, encode(layout)).map_err(|error| error.to_string())?;
    fs::rename(&temp, &path).map_err(|error| error.to_string())?;
    Ok(())
}

pub fn reset() -> Result<(), String> {
    let Some(path) = path() else {
        return Ok(());
    };
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view<'a>(layout: &'a DockLayout, id: &str) -> &'a DockViewState {
        layout.views.iter().find(|view| view.id == id).unwrap()
    }

    #[test]
    fn default_layout_has_all_four_views() {
        let layout = DockLayout::default();
        assert_eq!(layout.views.len(), 4);
        assert_eq!(view(&layout, "conversations").location, DockLocation::Left);
        assert_eq!(view(&layout, "system").location, DockLocation::Right);
        assert_eq!(view(&layout, "context").location, DockLocation::Right);
        assert_eq!(view(&layout, "activity").location, DockLocation::Bottom);
        assert!(view(&layout, "activity").collapsed);
        assert_eq!(view(&layout, "system").order, 0);
        assert_eq!(view(&layout, "context").order, 1);
    }

    #[test]
    fn visibility_and_collapse_toggle() {
        let mut layout = DockLayout::default();
        assert!(layout.set_visible("system", false));
        assert!(!view(&layout, "system").visible);
        assert!(layout.set_collapsed("activity", false));
        assert!(!view(&layout, "activity").collapsed);

        layout.set_visible("context", false);
        assert!(layout.set_collapsed("context", false));
        assert!(view(&layout, "context").visible);
        assert!(!view(&layout, "context").collapsed);
    }

    #[test]
    fn move_appends_to_target_container() {
        let mut layout = DockLayout::default();
        assert!(layout.move_to_location("conversations", DockLocation::Bottom));
        assert_eq!(
            view(&layout, "conversations").location,
            DockLocation::Bottom
        );
        assert_eq!(view(&layout, "conversations").order, 1);
        assert_eq!(view(&layout, "activity").order, 0);
        assert_eq!(
            view(&layout, "system").location,
            DockLocation::Right
        );
        assert_eq!(view(&layout, "system").order, 0);
        assert_eq!(view(&layout, "context").order, 1);
    }

    #[test]
    fn reorder_inside_container() {
        let mut layout = DockLayout::default();
        layout.move_to_location("activity", DockLocation::Right);
        assert_eq!(view(&layout, "activity").order, 2);

        assert!(layout.reorder_view("activity", 0));
        assert_eq!(view(&layout, "activity").order, 0);
        assert_eq!(view(&layout, "system").order, 1);
        assert_eq!(view(&layout, "context").order, 2);

        assert!(layout.reorder_view("activity", 2));
        assert_eq!(view(&layout, "activity").order, 2);
        assert_eq!(view(&layout, "system").order, 0);
        assert_eq!(view(&layout, "context").order, 1);
    }

    #[test]
    fn drop_before_reorders_and_moves_views() {
        let mut layout = DockLayout::default();
        layout.move_to_location("activity", DockLocation::Right);
        assert_eq!(view(&layout, "activity").order, 2);

        assert!(layout.drop_before("activity", "system"));
        assert_eq!(view(&layout, "activity").order, 0);
        assert_eq!(view(&layout, "system").order, 1);
        assert_eq!(view(&layout, "context").order, 2);

        assert!(layout.drop_before("conversations", "context"));
        assert_eq!(
            view(&layout, "conversations").location,
            DockLocation::Right
        );
        assert_eq!(view(&layout, "conversations").order, 2);
        assert_eq!(view(&layout, "context").order, 3);

        assert!(!layout.drop_before("system", "system"));
        assert!(!layout.drop_before("missing", "system"));
    }

    #[test]
    fn move_keeps_other_container_order_clean() {
        let mut layout = DockLayout::default();
        layout.move_to_location("activity", DockLocation::Left);
        assert!(layout.drop_before("system", "conversations"));
        assert_eq!(
            view(&layout, "system").location,
            DockLocation::Left
        );
        assert_eq!(view(&layout, "system").order, 0);
        assert_eq!(view(&layout, "conversations").order, 1);
        assert_eq!(view(&layout, "activity").order, 2);
        assert_eq!(view(&layout, "context").order, 0);
    }

    #[test]
    fn encode_decode_roundtrip() {
        let mut layout = DockLayout::default();
        layout.set_visible("context", false);
        layout.set_collapsed("activity", false);
        layout.move_to_location("activity", DockLocation::Left);
        layout.drop_before("activity", "conversations");

        let encoded = encode(&layout);
        let decoded = decode(&encoded).unwrap();
        assert_eq!(decoded, layout);
    }

    #[test]
    fn decode_fills_missing_views_and_ignores_unknown() {
        let encoded = br#"{
            "version": 1,
            "views": [
                {"id": "system", "location": "bottom", "visible": false, "collapsed": true, "order": 3},
                {"id": "unknown", "location": "left", "visible": true, "collapsed": false, "order": 0},
                {"id": "system", "location": "left", "visible": true, "collapsed": false, "order": 0}
            ]
        }"#;
        let layout = decode(encoded).unwrap();
        assert_eq!(layout.views.len(), 4);
        assert_eq!(view(&layout, "system").location, DockLocation::Bottom);
        assert!(!view(&layout, "system").visible);
        assert!(view(&layout, "system").collapsed);
        assert_eq!(view(&layout, "conversations").location, DockLocation::Left);
        assert!(view(&layout, "conversations").visible);
    }

    #[test]
    fn decode_rejects_wrong_version_or_bad_json() {
        assert!(decode(br#"{"version": 2, "views": []}"#).is_err());
        assert!(decode(br#"not json"#).is_err());
    }
}
