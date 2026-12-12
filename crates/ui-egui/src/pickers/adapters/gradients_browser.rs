//! Gradient-specific command policy used by the shared asset-browser interaction layer.

use photocraft_engine::presets::PresetsExt;

#[derive(Clone, Copy)]
pub(crate) enum GradientGroupAction {
    Rename,
    Delete,
    Create,
}

/// Keeps gradient command payloads and hierarchy transitions next to the gradient adapter.
/// The shared browser owns interaction mechanics, not domain policy for unrelated pickers.
#[derive(Clone, Copy)]
pub(crate) struct GradientBrowserAdapter;

impl GradientBrowserAdapter {
    pub(crate) fn rename_item_command(self, edit: &str, group: &str, key: &str, name: &str) -> (String, serde_json::Value) {
        (edit.into(), serde_json::json!({"action":"rename", "preset":key, "group":group, "name":name}))
    }

    pub(crate) fn delete_item_command(self, edit: &str, group: &str, key: &str) -> (String, serde_json::Value) {
        (edit.into(), serde_json::json!({"action":"delete", "preset":key, "group":group}))
    }

    pub(crate) fn move_item_command(self, edit: &str, key: &str, group: Option<&str>, destination: &str, index: Option<usize>) -> (String, serde_json::Value) {
        let mut params = serde_json::json!({"action":"move", "preset":key, "to":destination});
        if let Some(group) = group {
            params["group"] = serde_json::json!(group);
        }
        if let Some(index) = index {
            params["index"] = serde_json::json!(index);
        }
        (edit.into(), params)
    }

    pub(crate) fn new_item_command(
        self,
        prefix: &str,
        mut params: serde_json::Value,
        group: Option<&str>,
    ) -> (String, serde_json::Value) {
        if let Some(group) = group {
            params["group"] = serde_json::json!(group);
        }
        (format!("{prefix}.new"), params)
    }

    pub(crate) fn moves_created_item(self) -> bool {
        true
    }

    pub(crate) fn move_created_item_command(self, edit: &str, key: &str, group: &str, index: usize) -> Option<(String, serde_json::Value)> {
        Some(self.move_item_command(edit, key, Some(group), group, Some(index)))
    }

    pub(crate) fn renames_created_item(self) -> bool {
        true
    }

    pub(crate) fn renames_item_identity(self) -> bool {
        true
    }

    pub(crate) fn deletes_item_by_group(self) -> bool {
        false
    }

    pub(crate) fn append_default_command(self) -> Option<(String, serde_json::Value)> {
        None
    }

    pub(crate) fn group_names(self, app: &crate::PhotocraftApp) -> Vec<String> {
        app.session.presets().gradients.iter().map(|group| group.name.clone()).filter(|name| name != "__photocraft_root_items__").collect()
    }

    pub(crate) fn root_item_group(self, _app: &crate::PhotocraftApp) -> Option<String> {
        Some("__photocraft_root_items__".into())
    }

    pub(crate) fn has_hidden_root_group(self) -> bool {
        true
    }

    pub(crate) fn root_item_keys(self, app: &crate::PhotocraftApp) -> Vec<String> {
        self.group_item_keys(app, "__photocraft_root_items__")
    }

    pub(crate) fn item_group(self, app: &crate::PhotocraftApp, key: &str) -> Option<String> {
        self.group_names(app).into_iter().find(|group| {
            app.session.presets().gradients.iter().find(|candidate| candidate.name == *group).is_some_and(|candidate| candidate.items.iter().any(|item| item.name == key))
        })
    }

    pub(crate) fn group_item_keys(self, app: &crate::PhotocraftApp, group: &str) -> Vec<String> {
        app.session.presets().gradients.iter().find(|candidate| candidate.name == group).map(|candidate| candidate.items.iter().map(|item| item.name.clone()).collect()).unwrap_or_default()
    }

    pub(crate) fn item_index(self, app: &crate::PhotocraftApp, group: &str, key: &str) -> Option<usize> {
        self.group_item_keys(app, group).iter().position(|item| item == key)
    }

    pub(crate) fn group_len(self, app: &crate::PhotocraftApp, group: &str) -> usize {
        self.group_item_keys(app, group).len()
    }

    pub(crate) fn group_command(self, edit: &str, action: GradientGroupAction, group: Option<&str>, name: Option<&str>) -> (String, serde_json::Value) {
        let action = match action {
            GradientGroupAction::Rename => "renameGroup",
            GradientGroupAction::Delete => "deleteGroup",
            GradientGroupAction::Create => "newGroup",
        };
        let mut params = serde_json::json!({"action": action});
        if let Some(group) = group {
            params["group"] = serde_json::json!(group);
        }
        if let Some(name) = name {
            params["name"] = serde_json::json!(name);
        }
        (edit.into(), params)
    }
}




