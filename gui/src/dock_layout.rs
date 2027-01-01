//! Core data model for the future VS Code-style dockable view system.
//!
//! Phase 1 deliberately defines and validates layout metadata only. It does not
//! change the Slint UI, move panels, or implement docking interactions.

use serde_json::{json, Value};
use std::collections::HashSet;

pub const LAYOUT_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockLocation {
    Left,
    Right,
    Bottom,
}

impl DockLocation {
    fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Bottom => "bottom",
        }
    }

    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "bottom" => Ok(Self::Bottom),
            _ => Err(format!("Unknown dock location: {value}")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub id: String,
    pub title: String,
    pub container_id: String,
    pub visible: bool,
    pub collapsed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewContainer {
    pub id: String,
    pub title: String,
    pub location: DockLocation,
    /// Ordered view IDs; this is the authoritative display order within the dock.
    pub views: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutModel {
    pub version: u32,
    pub containers: Vec<ViewContainer>,
    pub views: Vec<View>,
    pub left_width: i32,
    pub right_dock_width: i32,
    pub system_panel_width: i32,
    pub bottom_height: i32,
}

impl Default for LayoutModel {
    fn default() -> Self {
        Self {
            version: LAYOUT_VERSION,
            containers: vec![
                ViewContainer {
                    id: "primary-sidebar".into(),
                    title: "Primary Side Bar".into(),
                    location: DockLocation::Left,
                    views: vec!["conversations".into()],
                },
                ViewContainer {
                    id: "secondary-sidebar".into(),
                    title: "Secondary Side Bar".into(),
                    location: DockLocation::Right,
                    views: vec![],
                },
                ViewContainer {
                    id: "bottom-panel".into(),
                    title: "Panel".into(),
                    location: DockLocation::Bottom,
                    views: vec!["activity".into()],
                },
            ],
            views: vec![
                View {
                    id: "conversations".into(),
                    title: "Conversations".into(),
                    container_id: "primary-sidebar".into(),
                    visible: true,
                    collapsed: false,
                },
                View {
                    id: "activity".into(),
                    title: "Activity".into(),
                    container_id: "bottom-panel".into(),
                    visible: false,
                    collapsed: false,
                },
            ],
            left_width: 244,
            right_dock_width: 280,
            system_panel_width: 264,
            bottom_height: 220,
        }
    }
}

impl LayoutModel {
    /// Registers a view in an existing container.
    ///
    /// Duplicate IDs, blank metadata, and unknown containers are rejected
    /// before the layout is modified.
    pub fn register_view(
        &mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        container_id: &str,
        visible: bool,
    ) -> Result<(), String> {
        let id = id.into();
        let title = title.into();
        if id.trim().is_empty() {
            return Err("View ID cannot be empty".into());
        }
        if title.trim().is_empty() {
            return Err("View title cannot be empty".into());
        }
        if self.view(&id).is_some() {
            return Err(format!("View is already registered: {id}"));
        }
        let container_index = self.containers.iter()
            .position(|container| container.id == container_id)
            .ok_or_else(|| format!("Unknown container: {container_id}"))?;

        self.containers[container_index].views.push(id.clone());
        self.views.push(View {
            id,
            title,
            container_id: container_id.to_owned(),
            visible,
            collapsed: false,
        });
        self.validate()
    }

    /// Removes a registered view and its container placement atomically.
    pub fn unregister_view(&mut self, view_id: &str) -> Result<View, String> {
        let view_index = self.views.iter().position(|view| view.id == view_id)
            .ok_or_else(|| format!("Unknown view: {view_id}"))?;
        let container_id = self.views[view_index].container_id.clone();
        let container_index = self.containers.iter()
            .position(|container| container.id == container_id)
            .ok_or_else(|| format!("View '{view_id}' references missing container"))?;
        let placement_index = self.containers[container_index].views.iter()
            .position(|id| id == view_id)
            .ok_or_else(|| format!("View '{view_id}' is not listed by its container"))?;

        let removed_view = self.views.remove(view_index);
        self.containers[container_index].views.remove(placement_index);
        if let Err(error) = self.validate() {
            self.views.insert(view_index, removed_view.clone());
            self.containers[container_index].views.insert(placement_index, view_id.to_owned());
            return Err(error);
        }
        Ok(removed_view)
    }

    /// Returns registered views in the display order of their container.
    pub fn views_in_container(&self, container_id: &str) -> Result<Vec<&View>, String> {
        let container = self.containers.iter().find(|container| container.id == container_id)
            .ok_or_else(|| format!("Unknown container: {container_id}"))?;
        container.views.iter().map(|view_id| {
            self.view(view_id).ok_or_else(|| format!("Container references missing view: {view_id}"))
        }).collect()
    }

    /// Returns a registered view by its stable ID.
    pub fn view(&self, view_id: &str) -> Option<&View> {
        self.views.iter().find(|view| view.id == view_id)
    }

    /// Changes whether a view is shown in its current container.
    pub fn set_view_visible(&mut self, view_id: &str, visible: bool) -> Result<(), String> {
        let view = self.views.iter_mut().find(|view| view.id == view_id)
            .ok_or_else(|| format!("Unknown view: {view_id}"))?;
        view.visible = visible;
        Ok(())
    }

    /// Changes a view's collapsed state without changing its visibility.
    pub fn set_view_collapsed(&mut self, view_id: &str, collapsed: bool) -> Result<(), String> {
        let view = self.views.iter_mut().find(|view| view.id == view_id)
            .ok_or_else(|| format!("Unknown view: {view_id}"))?;
        view.collapsed = collapsed;
        Ok(())
    }

    /// Toggles the collapsed state and returns the new state.
    pub fn toggle_view_collapsed(&mut self, view_id: &str) -> Result<bool, String> {
        let view = self.views.iter_mut().find(|view| view.id == view_id)
            .ok_or_else(|| format!("Unknown view: {view_id}"))?;
        view.collapsed = !view.collapsed;
        Ok(view.collapsed)
    }

    /// Reorders a view within its current container. The target index is the
    /// final index after moving; the order is retained by layout serialization.
    pub fn reorder_view(
        &mut self,
        container_id: &str,
        view_id: &str,
        target_index: usize,
    ) -> Result<(), String> {
        let container = self.containers.iter_mut().find(|c| c.id == container_id)
            .ok_or_else(|| format!("Unknown container: {container_id}"))?;
        let current_index = container.views.iter().position(|id| id == view_id)
            .ok_or_else(|| format!("View '{view_id}' is not in container '{container_id}'"))?;
        if target_index >= container.views.len() {
            return Err(format!("Target index {target_index} is out of range for container '{container_id}'"));
        }
        let view = container.views.remove(current_index);
        container.views.insert(target_index, view);
        self.validate()
    }

    /// Returns the container assigned to a docking location.
    pub fn container_at(&self, location: DockLocation) -> Option<&ViewContainer> {
        self.containers.iter().find(|container| container.location == location)
    }

    /// Moves a view to a target container and insertion index.
    ///
    /// The operation is atomic: invalid destinations or indexes leave the
    /// original layout unchanged. The destination index is measured after
    /// removing the view from its source container.
    pub fn move_view_to_container(
        &mut self,
        view_id: &str,
        target_container_id: &str,
        target_index: usize,
    ) -> Result<(), String> {
        let view_index = self.views.iter().position(|view| view.id == view_id)
            .ok_or_else(|| format!("Unknown view: {view_id}"))?;
        let target_container_index = self.containers.iter()
            .position(|container| container.id == target_container_id)
            .ok_or_else(|| format!("Unknown container: {target_container_id}"))?;
        let source_container_id = self.views[view_index].container_id.clone();
        let source_container_index = self.containers.iter()
            .position(|container| container.id == source_container_id)
            .ok_or_else(|| format!("View '{view_id}' references missing source container"))?;

        let source_position = self.containers[source_container_index].views.iter()
            .position(|id| id == view_id)
            .ok_or_else(|| format!("View '{view_id}' is not listed in its source container"))?;

        if source_container_index == target_container_index {
            let count = self.containers[target_container_index].views.len();
            if target_index >= count {
                return Err(format!("Target index {target_index} is out of range"));
            }
            return self.reorder_view(target_container_id, view_id, target_index);
        }

        let target_count = self.containers[target_container_index].views.len();
        if target_index > target_count {
            return Err(format!("Target index {target_index} is out of range"));
        }

        self.containers[source_container_index].views.remove(source_position);
        self.containers[target_container_index].views.insert(target_index, view_id.to_owned());
        self.views[view_index].container_id = target_container_id.to_owned();

        if let Err(error) = self.validate() {
            // Roll back the move if any invariant unexpectedly fails.
            self.containers[target_container_index].views.remove(target_index);
            self.containers[source_container_index].views.insert(source_position, view_id.to_owned());
            self.views[view_index].container_id = source_container_id;
            return Err(error);
        }
        Ok(())
    }

    /// Moves a view to the container assigned to the requested dock location.
    /// The view is appended after the destination container's existing views.
    pub fn move_view_to_location(
        &mut self,
        view_id: &str,
        location: DockLocation,
    ) -> Result<(), String> {
        let target = self.container_at(location)
            .ok_or_else(|| format!("No container is registered at the {:?} dock location", location))?;
        let target_id = target.id.clone();
        let source_id = self.view(view_id)
            .ok_or_else(|| format!("Unknown view: {view_id}"))?
            .container_id
            .clone();
        if source_id == target_id {
            // Dropping a view onto its current dock is a valid no-op.
            return Ok(());
        }
        let target_index = target.views.len();
        self.move_view_to_container(view_id, &target_id, target_index)
    }

    /// Updates a splitter dimension, clamped to the UI bounds.
    pub fn set_panel_size(&mut self, location: DockLocation, size: i32) -> Result<(), String> {
        match location {
            DockLocation::Left => self.left_width = size.clamp(190, 360),
            DockLocation::Right => self.right_dock_width = size.clamp(180, 480),
            DockLocation::Bottom => self.bottom_height = size.clamp(120, 360),
        }
        self.validate()
    }

    /// Updates the system information panel width, clamped to its UI bounds.
    pub fn set_system_panel_size(&mut self, size: i32) -> Result<(), String> {
        self.system_panel_width = size.clamp(210, 380);
        self.validate()
    }

    /// Checks identity, ownership, and ordering references before a layout is used.
    pub fn validate(&self) -> Result<(), String> {
        if self.version != LAYOUT_VERSION {
            return Err(format!("Unsupported layout version: {}", self.version));
        }

        if !(190..=360).contains(&self.left_width) { return Err("Left dock width out of range".into()); }
        if !(180..=480).contains(&self.right_dock_width) { return Err("Right dock width out of range".into()); }
        if !(210..=380).contains(&self.system_panel_width) { return Err("System panel width out of range".into()); }
        if !(120..=360).contains(&self.bottom_height) { return Err("Bottom dock height out of range".into()); }

        let mut container_ids = HashSet::new();
        for container in &self.containers {
            if container.id.trim().is_empty() {
                return Err("Container ID cannot be empty".into());
            }
            if !container_ids.insert(container.id.as_str()) {
                return Err(format!("Duplicate container ID: {}", container.id));
            }
        }

        let mut view_ids = HashSet::new();
        for view in &self.views {
            if view.id.trim().is_empty() {
                return Err("View ID cannot be empty".into());
            }
            if !view_ids.insert(view.id.as_str()) {
                return Err(format!("Duplicate view ID: {}", view.id));
            }
            if !container_ids.contains(view.container_id.as_str()) {
                return Err(format!(
                    "View '{}' references missing container '{}'",
                    view.id, view.container_id
                ));
            }
        }

        let mut placed_views = HashSet::new();
        for container in &self.containers {
            for view_id in &container.views {
                if !placed_views.insert(view_id.as_str()) {
                    return Err(format!("View is placed more than once: {view_id}"));
                }
                let view = self
                    .views
                    .iter()
                    .find(|view| view.id == *view_id)
                    .ok_or_else(|| format!("Container references missing view: {view_id}"))?;
                if view.container_id != container.id {
                    return Err(format!(
                        "View '{}' declares container '{}' but is listed in '{}'",
                        view.id, view.container_id, container.id
                    ));
                }
            }
        }

        for view in &self.views {
            if !placed_views.contains(view.id.as_str()) {
                return Err(format!("View is not listed by its container: {}", view.id));
            }
        }

        Ok(())
    }

    /// Encodes the model as versioned JSON. Disk persistence is intentionally
    /// deferred to the persistence phase.
    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        let value = json!({
            "version": self.version,
            "containers": self.containers.iter().map(|container| json!({
                "id": container.id,
                "title": container.title,
                "location": container.location.as_str(),
                "views": container.views,
            })).collect::<Vec<_>>(),
            "views": self.views.iter().map(|view| json!({
                "id": view.id,
                "title": view.title,
                "container_id": view.container_id,
                "visible": view.visible,
                "collapsed": view.collapsed,
            })).collect::<Vec<_>>(),
            "panel_sizes": {
                "left_width": self.left_width,
                "right_dock_width": self.right_dock_width,
                "system_panel_width": self.system_panel_width,
                "bottom_height": self.bottom_height,
            },
        });
        serde_json::to_string_pretty(&value).map_err(|error| error.to_string())
    }

    /// Decodes and validates a versioned layout without touching the filesystem.
    pub fn from_json(source: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(source).map_err(|error| error.to_string())?;
        let version = value
            .get("version")
            .and_then(Value::as_u64)
            .ok_or("Missing or invalid layout version")?;
        let version = u32::try_from(version).map_err(|_| "Layout version out of range")?;
        if version != LAYOUT_VERSION {
            return Err(format!("Unsupported layout version: {version}"));
        }

        let containers = value
            .get("containers")
            .and_then(Value::as_array)
            .ok_or("Missing or invalid containers")?
            .iter()
            .map(|item| {
                let id = required_string(item, "id")?;
                let title = required_string(item, "title")?;
                let location = DockLocation::parse(&required_string(item, "location")?)?;
                let views = item
                    .get("views")
                    .and_then(Value::as_array)
                    .ok_or("Missing or invalid container views")?
                    .iter()
                    .map(|view_id| {
                        view_id
                            .as_str()
                            .map(str::to_owned)
                            .ok_or_else(|| "Container view ID must be a string".to_string())
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(ViewContainer { id, title, location, views })
            })
            .collect::<Result<Vec<_>, String>>()?;

        let views = value
            .get("views")
            .and_then(Value::as_array)
            .ok_or("Missing or invalid views")?
            .iter()
            .map(|item| {
                Ok(View {
                    id: required_string(item, "id")?,
                    title: required_string(item, "title")?,
                    container_id: required_string(item, "container_id")?,
                    visible: required_bool(item, "visible")?,
                    collapsed: required_bool(item, "collapsed")?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        let sizes = value.get("panel_sizes");
        let left_width = optional_i32(sizes, "left_width", 244)?;
        let right_dock_width = optional_i32(sizes, "right_dock_width", 280)?;
        let system_panel_width = optional_i32(sizes, "system_panel_width", optional_i32(sizes, "right_width", 264)?)?;
        let bottom_height = optional_i32(sizes, "bottom_height", 220)?;
        let layout = Self { version, containers, views, left_width, right_dock_width, system_panel_width, bottom_height };
        layout.validate()?;
        Ok(layout)
    }
}

fn required_string(value: &Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("Missing or invalid '{key}'"))
}

fn optional_i32(value: Option<&Value>, key: &str, default: i32) -> Result<i32, String> {
    match value.and_then(|object| object.get(key)) {
        None => Ok(default),
        Some(number) => number.as_i64().and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| format!("Missing or invalid '{key}'")),
    }
}

fn required_bool(value: &Value, key: &str) -> Result<bool, String> {
    value
        .get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("Missing or invalid '{key}'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout_with_three_views() -> LayoutModel {
        let mut layout = LayoutModel::default();
        layout.containers[0].views.extend(["files".into(), "outline".into()]);
        layout.views.extend([
            View { id: "files".into(), title: "Files".into(), container_id: "primary-sidebar".into(), visible: true, collapsed: false },
            View { id: "outline".into(), title: "Outline".into(), container_id: "primary-sidebar".into(), visible: true, collapsed: false },
        ]);
        layout
    }

    #[test]
    fn splitter_sizes_are_clamped_and_persisted() {
        let mut layout = LayoutModel::default();
        layout.set_panel_size(DockLocation::Left, 500).unwrap();
        layout.set_panel_size(DockLocation::Right, 100).unwrap();
        layout.set_system_panel_size(180).unwrap();
        layout.set_panel_size(DockLocation::Bottom, 300).unwrap();
        assert_eq!(layout.left_width, 360);
        assert_eq!(layout.right_dock_width, 180);
        assert_eq!(layout.system_panel_width, 210);
        assert_eq!(layout.bottom_height, 300);
        assert_eq!(LayoutModel::from_json(&layout.to_json().unwrap()).unwrap(), layout);
    }

    #[test]
    fn legacy_layout_without_panel_sizes_uses_defaults() {
        let source = LayoutModel::default().to_json().unwrap();
        let mut value: Value = serde_json::from_str(&source).unwrap();
        value.as_object_mut().unwrap().remove("panel_sizes");
        let restored = LayoutModel::from_json(&value.to_string()).unwrap();
        assert_eq!((restored.left_width, restored.right_dock_width, restored.system_panel_width, restored.bottom_height), (244, 280, 264, 220));
    }

    #[test]
    fn previous_right_width_setting_migrates_to_system_panel_width() {
        let mut value: Value = serde_json::from_str(&LayoutModel::default().to_json().unwrap()).unwrap();
        let sizes = value.get_mut("panel_sizes").unwrap().as_object_mut().unwrap();
        sizes.remove("right_dock_width");
        sizes.remove("system_panel_width");
        sizes.insert("right_width".into(), Value::from(320));
        let restored = LayoutModel::from_json(&value.to_string()).unwrap();
        assert_eq!(restored.system_panel_width, 320);
        assert_eq!(restored.right_dock_width, 280);
    }

    #[test]
    fn registers_a_view_in_the_requested_container() {
        let mut layout = LayoutModel::default();
        layout.register_view("files", "Files", "primary-sidebar", true).unwrap();
        assert_eq!(layout.view("files").unwrap().title, "Files");
        assert!(layout.view("files").unwrap().visible);
        assert_eq!(layout.containers[0].views.last().unwrap(), "files");
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn rejects_duplicate_view_registration_without_mutating_layout() {
        let mut layout = LayoutModel::default();
        let before = layout.clone();
        assert!(layout.register_view("conversations", "Duplicate", "primary-sidebar", true).is_err());
        assert_eq!(layout, before);
    }

    #[test]
    fn rejects_invalid_registration_metadata_and_container() {
        let mut layout = LayoutModel::default();
        assert!(layout.register_view(" ", "Files", "primary-sidebar", true).is_err());
        assert!(layout.register_view("files", " ", "primary-sidebar", true).is_err());
        assert!(layout.register_view("files", "Files", "missing", true).is_err());
        assert_eq!(layout, LayoutModel::default());
    }

    #[test]
    fn unregisters_view_and_removes_its_container_placement() {
        let mut layout = LayoutModel::default();
        layout.register_view("files", "Files", "primary-sidebar", true).unwrap();
        let removed = layout.unregister_view("files").unwrap();
        assert_eq!(removed.id, "files");
        assert!(layout.view("files").is_none());
        assert!(!layout.containers[0].views.iter().any(|id| id == "files"));
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn returns_views_in_container_display_order() {
        let mut layout = LayoutModel::default();
        layout.register_view("files", "Files", "primary-sidebar", true).unwrap();
        let views = layout.views_in_container("primary-sidebar").unwrap();
        assert_eq!(views.iter().map(|view| view.id.as_str()).collect::<Vec<_>>(),
            vec!["conversations", "files"]);
    }

    #[test]
    fn can_hide_and_show_a_view_without_changing_its_collapse_state() {
        let mut layout = LayoutModel::default();
        layout.set_view_collapsed("conversations", true).unwrap();
        layout.set_view_visible("conversations", false).unwrap();
        assert!(!layout.view("conversations").unwrap().visible);
        assert!(layout.view("conversations").unwrap().collapsed);
        layout.set_view_visible("conversations", true).unwrap();
        assert!(layout.view("conversations").unwrap().visible);
        assert!(layout.view("conversations").unwrap().collapsed);
    }

    #[test]
    fn can_collapse_and_expand_a_view() {
        let mut layout = LayoutModel::default();
        layout.set_view_collapsed("conversations", true).unwrap();
        assert!(layout.view("conversations").unwrap().collapsed);
        layout.set_view_collapsed("conversations", false).unwrap();
        assert!(!layout.view("conversations").unwrap().collapsed);
    }

    #[test]
    fn toggle_returns_the_new_collapsed_state() {
        let mut layout = LayoutModel::default();
        assert!(layout.toggle_view_collapsed("conversations").unwrap());
        assert!(!layout.toggle_view_collapsed("conversations").unwrap());
    }

    #[test]
    fn can_reorder_views_inside_their_container() {
        let mut layout = layout_with_three_views();
        layout.reorder_view("primary-sidebar", "outline", 0).unwrap();
        assert_eq!(layout.containers[0].views, vec!["outline", "conversations", "files"]);
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn reordered_view_order_survives_layout_serialization() {
        let mut layout = layout_with_three_views();
        layout.reorder_view("primary-sidebar", "outline", 0).unwrap();
        let expected = vec!["outline", "conversations", "files"];
        assert_eq!(
            layout.views_in_container("primary-sidebar").unwrap()
                .iter().map(|view| view.id.as_str()).collect::<Vec<_>>(),
            expected
        );

        let restored = LayoutModel::from_json(&layout.to_json().unwrap()).unwrap();
        assert_eq!(
            restored.views_in_container("primary-sidebar").unwrap()
                .iter().map(|view| view.id.as_str()).collect::<Vec<_>>(),
            expected
        );
    }

    #[test]
    fn reordering_to_the_same_index_is_valid() {
        let mut layout = layout_with_three_views();
        layout.reorder_view("primary-sidebar", "files", 1).unwrap();
        assert_eq!(layout.containers[0].views, vec!["conversations", "files", "outline"]);
    }

    #[test]
    fn rejects_reordering_to_an_out_of_range_index() {
        let mut layout = layout_with_three_views();
        assert!(layout.reorder_view("primary-sidebar", "files", 3).unwrap_err().contains("out of range"));
    }

    #[test]
    fn rejects_reordering_a_view_from_another_container() {
        let mut layout = layout_with_three_views();
        assert!(layout.reorder_view("bottom-panel", "files", 0).unwrap_err().contains("is not in container"));
    }

    #[test]
    fn rejects_unknown_view_state_changes() {
        let mut layout = LayoutModel::default();
        assert!(layout.set_view_visible("missing", false).is_err());
        assert!(layout.set_view_collapsed("missing", true).is_err());
        assert!(layout.toggle_view_collapsed("missing").is_err());
    }

    #[test]
    fn visibility_and_collapse_state_survive_json_round_trip() {
        let mut layout = LayoutModel::default();
        layout.set_view_visible("conversations", false).unwrap();
        layout.set_view_collapsed("conversations", true).unwrap();
        let restored = LayoutModel::from_json(&layout.to_json().unwrap()).unwrap();
        assert_eq!(restored, layout);
    }

    #[test]
    fn moving_view_to_its_current_dock_is_a_no_op() {
        let mut layout = LayoutModel::default();
        layout.register_view("files", "Files", "primary-sidebar", true).unwrap();
        let before = layout.clone();
        layout.move_view_to_location("conversations", DockLocation::Left).unwrap();
        assert_eq!(layout, before);
    }

    #[test]
    fn moving_view_to_same_dock_does_not_break_shared_container_order() {
        let mut layout = LayoutModel::default();
        layout.register_view("files", "Files", "primary-sidebar", true).unwrap();
        layout.reorder_view("primary-sidebar", "files", 0).unwrap();
        let before = layout.containers[0].views.clone();
        layout.move_view_to_location("conversations", DockLocation::Left).unwrap();
        assert_eq!(layout.containers[0].views, before);
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn can_move_a_view_from_left_to_right_container() {
        let mut layout = LayoutModel::default();
        layout.move_view_to_location("conversations", DockLocation::Right).unwrap();
        assert_eq!(layout.view("conversations").unwrap().container_id, "secondary-sidebar");
        assert!(layout.containers[0].views.is_empty());
        assert_eq!(layout.containers[1].views, vec!["conversations"]);
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn can_move_a_view_from_left_to_bottom_container() {
        let mut layout = LayoutModel::default();
        layout.move_view_to_location("conversations", DockLocation::Bottom).unwrap();
        assert_eq!(layout.view("conversations").unwrap().container_id, "bottom-panel");
        assert_eq!(layout.containers[2].views, vec!["activity", "conversations"]);
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn can_move_a_view_from_bottom_to_right_container() {
        let mut layout = LayoutModel::default();
        layout.move_view_to_container("activity", "secondary-sidebar", 0).unwrap();
        assert_eq!(layout.view("activity").unwrap().container_id, "secondary-sidebar");
        assert_eq!(layout.containers[1].views, vec!["activity"]);
        assert!(layout.containers[2].views.is_empty());
    }

    #[test]
    fn can_insert_a_moved_view_at_a_specific_position() {
        let mut layout = layout_with_three_views();
        layout.move_view_to_container("activity", "primary-sidebar", 1).unwrap();
        assert_eq!(layout.containers[0].views, vec!["conversations", "activity", "files", "outline"]);
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn moving_to_the_same_container_uses_reorder_semantics() {
        let mut layout = layout_with_three_views();
        layout.move_view_to_container("outline", "primary-sidebar", 0).unwrap();
        assert_eq!(layout.containers[0].views, vec!["outline", "conversations", "files"]);
    }

    #[test]
    fn rejects_move_to_unknown_container_without_mutating_layout() {
        let mut layout = LayoutModel::default();
        let before = layout.clone();
        assert!(layout.move_view_to_container("conversations", "missing", 0).is_err());
        assert_eq!(layout, before);
    }

    #[test]
    fn rejects_move_of_unknown_view_without_mutating_layout() {
        let mut layout = LayoutModel::default();
        let before = layout.clone();
        assert!(layout.move_view_to_container("missing", "secondary-sidebar", 0).is_err());
        assert_eq!(layout, before);
    }

    #[test]
    fn rejects_out_of_range_cross_container_move_without_mutating_layout() {
        let mut layout = LayoutModel::default();
        let before = layout.clone();
        assert!(layout.move_view_to_container("conversations", "secondary-sidebar", 1).is_err());
        assert_eq!(layout, before);
    }

    #[test]
    fn rejects_move_to_unregistered_dock_location_without_mutating_layout() {
        let mut layout = LayoutModel::default();
        layout.containers.retain(|container| container.location != DockLocation::Right);
        let before = layout.clone();
        assert!(layout.move_view_to_location("conversations", DockLocation::Right).is_err());
        assert_eq!(layout, before);
    }

    #[test]
    fn dock_location_lookup_returns_the_matching_container() {
        let layout = LayoutModel::default();
        assert_eq!(layout.container_at(DockLocation::Left).unwrap().id, "primary-sidebar");
        assert_eq!(layout.container_at(DockLocation::Right).unwrap().id, "secondary-sidebar");
        assert_eq!(layout.container_at(DockLocation::Bottom).unwrap().id, "bottom-panel");
    }

    #[test]
    fn moved_view_keeps_visibility_and_collapse_state() {
        let mut layout = LayoutModel::default();
        layout.set_view_visible("conversations", false).unwrap();
        layout.set_view_collapsed("conversations", true).unwrap();
        layout.move_view_to_location("conversations", DockLocation::Right).unwrap();
        let view = layout.view("conversations").unwrap();
        assert!(!view.visible);
        assert!(view.collapsed);
        assert_eq!(view.container_id, "secondary-sidebar");
    }

    #[test]
    fn docked_layout_round_trips_through_json() {
        let mut layout = LayoutModel::default();
        layout.move_view_to_location("conversations", DockLocation::Right).unwrap();
        let restored = LayoutModel::from_json(&layout.to_json().unwrap()).unwrap();
        assert_eq!(restored, layout);
    }

    #[test]
    fn default_layout_is_valid_and_has_all_dock_locations() {
        let layout = LayoutModel::default();
        assert!(layout.validate().is_ok());
        assert_eq!(layout.containers.len(), 3);
        assert_eq!(layout.containers[0].location, DockLocation::Left);
        assert_eq!(layout.containers[1].location, DockLocation::Right);
        assert_eq!(layout.containers[2].location, DockLocation::Bottom);
    }

    #[test]
    fn default_layout_round_trips_through_json() {
        let layout = LayoutModel::default();
        let encoded = layout.to_json().unwrap();
        assert_eq!(LayoutModel::from_json(&encoded).unwrap(), layout);
    }

    #[test]
    fn rejects_duplicate_container_ids() {
        let mut layout = LayoutModel::default();
        layout.containers[1].id = layout.containers[0].id.clone();
        assert!(layout.validate().unwrap_err().contains("Duplicate container ID"));
    }

    #[test]
    fn rejects_duplicate_view_ids() {
        let mut layout = LayoutModel::default();
        layout.views[1].id = layout.views[0].id.clone();
        assert!(layout.validate().unwrap_err().contains("Duplicate view ID"));
    }

    #[test]
    fn rejects_missing_container_references() {
        let mut layout = LayoutModel::default();
        layout.views[0].container_id = "missing".into();
        assert!(layout.validate().unwrap_err().contains("missing container"));
    }

    #[test]
    fn rejects_duplicate_view_placement() {
        let mut layout = LayoutModel::default();
        layout.containers[2].views.push("conversations".into());
        assert!(layout.validate().unwrap_err().contains("placed more than once"));
    }

    #[test]
    fn rejects_container_and_view_ownership_mismatch() {
        let mut layout = LayoutModel::default();
        layout.containers[0].views.clear();
        layout.containers[2].views.push("conversations".into());
        assert!(layout.validate().unwrap_err().contains("declares container"));
    }

    #[test]
    fn rejects_unplaced_views() {
        let mut layout = LayoutModel::default();
        layout.containers[2].views.clear();
        assert!(layout.validate().unwrap_err().contains("not listed"));
    }

    #[test]
    fn rejects_unknown_dock_location() {
        let source = LayoutModel::default()
            .to_json()
            .unwrap()
            .replace("\"left\"", "\"center\"");
        assert!(LayoutModel::from_json(&source).unwrap_err().contains("Unknown dock location"));
    }

    #[test]
    fn rejects_unknown_layout_version() {
        let source = LayoutModel::default()
            .to_json()
            .unwrap()
            .replace("\"version\": 1", "\"version\": 2");
        assert!(LayoutModel::from_json(&source).unwrap_err().contains("Unsupported layout version"));
    }

    #[test]
    fn rejects_invalid_visibility_type() {
        let source = LayoutModel::default()
            .to_json()
            .unwrap()
            .replace("\"visible\": true", "\"visible\": \"yes\"");
        assert!(LayoutModel::from_json(&source).is_err());
    }
}
