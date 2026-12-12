//! Persistent and transient state shared by preset pickers and floating preset panels.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub(crate) use super::browser::data::HierarchyOrderEntry;
use super::browser::data::PickerBrowserData;
pub(crate) use super::browser::data::escape_hierarchy_key_part;
pub(crate) use super::browser::inline_rename::{InlineGroupRenameState, ItemRenameState};
#[cfg(test)]
pub(crate) use super::browser::path_identity_model::MAX_GROUP_DEPTH;

/// Shared asset-picker presentation. Dimensions include the two-pixel card border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PickerDisplayMode {
    TextOnly,
    #[default]
    SmallThumbnail,
    TinyThumbnail,
    LargeThumbnail,
    SmallList,
    LargeList,
}

impl PickerDisplayMode {
    pub(crate) const ALL: [Self; 5] = [Self::TextOnly, Self::SmallThumbnail, Self::LargeThumbnail, Self::SmallList, Self::LargeList];

    pub(crate) fn uses_list_layout(self) -> bool {
        matches!(self, Self::TextOnly | Self::SmallList | Self::LargeList)
    }

    pub(crate) fn is_list(self) -> bool {
        matches!(self, Self::TextOnly | Self::SmallList | Self::LargeList)
    }

    pub(crate) fn item_height(self) -> f32 {
        match self {
            Self::TextOnly | Self::SmallList => 20.0,
            Self::SmallThumbnail => 32.0,
            Self::TinyThumbnail => 24.0,
            Self::LargeList => 34.0,
            Self::LargeThumbnail => 64.0,
        }
    }

    pub(crate) fn list_width(self) -> Option<f32> {
        match self {
            Self::SmallList => Some(198.0),
            Self::TextOnly => Some(180.0),
            Self::LargeList => Some(247.0),
            _ => None,
        }
    }
}

/// Compatibility name for the browser-selection projection. Canonical opaque IDs live in
/// `browser_selection`; this cache is rebuilt from the current hierarchy and may temporarily hold
/// a context-menu fallback for an unselected hit target. It is invalidated when item identities
/// change rather than being patched independently.
pub(crate) type BrowserSelectionSnapshot = super::browser::selection::BrowserSelection;

/// Panel state (serde, so the control channel can read and drive it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetUi {
    /// Floating panels.
    #[serde(default)]
    pub gradients: bool,
    #[serde(default)]
    pub swatches: bool,
    #[serde(default)]
    pub patterns: bool,
    pub styles: bool,
    pub shapes: bool,
    pub tool_presets: bool,
    pub clone_source: bool,
    /// Brush-picker card presentation. Rendering remains brush-adapter-specific; its preferences
    /// live with the common picker state so the browser has one persistence owner.
    #[serde(default, rename = "brushPicker", skip_serializing_if = "BrushPickerView::is_default")]
    pub brush_picker: BrushPickerView,
    /// Thumbnail size per panel (px; the minimum shows a list).
    pub sizes: BTreeMap<String, f32>,
    /// Optional custom grid-cell size for consumers with variable-size card painters.
    /// Transient geometry only; each adapter refreshes its value before drawing.
    #[serde(skip)]
    pub(crate) custom_item_sizes: BTreeMap<String, egui::Vec2>,
    /// Explicit shared display mode per asset picker. Missing values retain legacy sizing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) display_modes: BTreeMap<String, PickerDisplayMode>,
    /// Whether list modes use fixed-width, column-major wrapping. Missing preferences default to on.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) wrap_list: BTreeMap<String, bool>,
    /// Legacy compact-picker initialization markers, retained only to migrate old disclosure defaults.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) initialized_browsers: BTreeSet<String>,
    /// Selected preset per panel (by name / pattern id).
    pub selected: BTreeMap<String, String>,
    /// Owning root group for selections made by the shared browser. Missing entries preserve
    /// legacy key-only selection behavior for older persisted state and non-browser callers.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub selected_group: BTreeMap<String, String>,
    /// Nested folder path for a browser selection. Missing entries preserve legacy key-only state.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub selected_group_path: BTreeMap<String, Vec<String>>,
    /// Multi-selection owned by the shared browser. Transient because domain adapters still own
    /// the active preset used by commands; these identities describe only the visible UI selection.
    #[serde(skip)]
    pub(crate) browser_selection: BTreeMap<String, std::collections::BTreeSet<crate::pickers::browser::path_identity_model::PickerId>>,
    /// Derived domain-facing view for menus and batch operations. Never persisted; browser IDs
    /// remain the canonical selection and this projection is rebuilt against the live hierarchy.
    #[serde(skip)]
    pub(crate) browser_selection_snapshot: BTreeMap<String, BrowserSelectionSnapshot>,
    #[serde(skip)]
    pub(crate) browser_selection_anchor: BTreeMap<String, crate::pickers::browser::path_identity_model::PickerId>,
    /// Tool Presets: Current Tool Only.
    pub current_tool_only: bool,
    /// Custom Shape tool: the shape it draws.
    pub custom_shape: String,
    /// Ordered group/card membership, parent relationships and group-open state. Flattened to
    /// preserve the pre-existing top-level serialized `PresetUi` fields.
    #[serde(flatten)]
    pub(crate) layout: PickerBrowserData,
    /// Visibility of the search row per picker. Missing entries default to visible.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub search_visible: BTreeMap<String, bool>,
    /// Case-insensitive asset-name filter per picker.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub search: BTreeMap<String, String>,
    /// Recently selected asset identities, newest first, shared by every picker adapter.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) recent_items: BTreeMap<String, Vec<RecentPickerItem>>,
    /// Visibility of the recent-items strip per picker. Missing entries default to visible.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) recents_visible: BTreeMap<String, bool>,
    /// Legacy rename projection retained for compatibility at the control-channel boundary.
    /// Internal picker UI and workflows use the typed rename states below.
    #[serde(skip)]
    pub renaming: Option<(String, String, String)>,
    /// Typed item rename target; the legacy tuple above remains for external/legacy callers.
    #[serde(skip)]
    pub(crate) item_renaming: Option<ItemRenameState>,
    /// Remaining targets for a sequential multi-item rename. The browser edits one target at a time.
    #[serde(skip)]
    pub(crate) item_rename_queue: Vec<ItemRenameState>,
    /// Active inline group rename shared by root and nested group headers.
    #[serde(skip)]
    pub(crate) inline_group_renaming: Option<InlineGroupRenameState>,
    /// One-shot picker operation errors shown in the shared modal layer.
    #[serde(skip)]
    pub(crate) pending_error_dialogs: BTreeMap<String, String>,
}

/// Asset-neutral identity retained by the shared recent-items strip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RecentPickerItem {
    pub(crate) group: String,
    pub(crate) group_path: Vec<String>,
    pub(crate) key: String,
}

pub(crate) const MAX_RECENT_PICKER_ITEMS: usize = 15;

impl PresetUi {
    /// Keep persisted order and selected/recent keys in sync with a name-addressed engine rename.
    /// Browser IDs are transient and are cleared so the next projection assigns the renamed item
    /// a fresh opaque ID without retaining a stale selection token.
    pub(crate) fn rename_item_key(&mut self, from: &str, to: &str) {
        self.layout.rename_item_key(from, to);
        for key in self.selected.values_mut() {
            if key.as_str() == from {
                *key = to.to_owned();
            }
        }
        for recent in self.recent_items.values_mut() {
            for item in recent {
                if item.key == from {
                    item.key = to.to_owned();
                }
            }
        }
        if let Some(rename) = &mut self.item_renaming
            && rename.key == from
        {
            rename.key = to.to_owned();
        }
        if let Some((_, key, _)) = &mut self.renaming
            && key == from
        {
            *key = to.to_owned();
        }
        for rename in &mut self.item_rename_queue {
            if rename.key == from {
                rename.key = to.to_owned();
            }
        }
        let panels = self.browser_selection.keys().chain(self.browser_selection_snapshot.keys()).cloned().collect::<BTreeSet<_>>();
        for panel in panels {
            self.clear_browser_selection(&panel);
        }
    }

    /// Remove deleted item keys from every panel's saved order and transient selection state.
    pub(crate) fn delete_item_key(&mut self, key: &str) {
        self.layout.delete_item_key(key);
        self.selected.retain(|_, selected| selected.as_str() != key);
        for recent in self.recent_items.values_mut() {
            recent.retain(|item| item.key != key);
        }
        if self.item_renaming.as_ref().is_some_and(|rename| rename.key == key) {
            self.item_renaming = None;
        }
        self.item_rename_queue.retain(|rename| rename.key != key);
        if self.renaming.as_ref().is_some_and(|(_, selected, _)| selected == key) {
            self.renaming = None;
        }
        let panels = self.browser_selection.keys().chain(self.browser_selection_snapshot.keys()).cloned().collect::<BTreeSet<_>>();
        for panel in panels {
            self.clear_browser_selection(&panel);
        }
    }

    pub(crate) fn recents_visible(&self, panel: &str) -> bool {
        self.recents_visible.get(panel).copied().unwrap_or(true)
    }

    pub(crate) fn record_recent_item(&mut self, panel: &str, group: &str, group_path: &[String], key: &str) {
        let items = self.recent_items.entry(panel.to_owned()).or_default();
        items.retain(|item| item.group != group || item.group_path != group_path || item.key != key);
        items.insert(0, RecentPickerItem { group: group.to_owned(), group_path: group_path.to_vec(), key: key.to_owned() });
        items.truncate(MAX_RECENT_PICKER_ITEMS);
    }

    pub(crate) fn reorder_recent_items(&mut self, panel: &str, from: usize, to: usize) {
        let Some(items) = self.recent_items.get_mut(panel) else { return };
        if from >= items.len() || to >= items.len() || from == to {
            return;
        }
        let item = items.remove(from);
        items.insert(to, item);
    }
}

/// Brush adapter presentation options stored alongside the shared asset-browser state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BrushPickerView {
    pub show_name: bool,
    pub show_stroke: bool,
    pub show_tip: bool,
    pub scale: f32,
}

impl Default for BrushPickerView {
    fn default() -> Self {
        Self { show_name: true, show_stroke: false, show_tip: true, scale: 1.0 }
    }
}

impl BrushPickerView {
    fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// Preferences key for the shared picker-browser state. The browser hierarchy lives in `UiState`
/// for the control channel, but that state is not itself part of the preferences file.
const PERSISTED_GRADIENT_BROWSER_UI: &str = "gradientPickerBrowserUi";

/// Persist only the gradients browser's layout and presentation. Other picker panels continue
/// to use their existing main-branch state and preference keys.
pub(crate) fn persist_gradients(app: &mut crate::PhotocraftApp, ctx: &egui::Context) {
    if ctx.input(|input| input.pointer.any_down()) {
        return;
    }
    let Ok(now) = serde_json::to_value(&app.ui.gradient_browser) else { return };
    if app.session.prefs().dialogs.get(PERSISTED_GRADIENT_BROWSER_UI) != Some(&now) {
        app.session.prefs.edit(|prefs| {
            prefs.dialogs.insert(PERSISTED_GRADIENT_BROWSER_UI.into(), now);
        });
    }
}

/// Restore the gradients-only browser state without migrating or replacing any other picker state.
pub(crate) fn restore_gradients(app: &mut crate::PhotocraftApp) {
    if let Some(saved) = app.session.prefs().dialogs.get(PERSISTED_GRADIENT_BROWSER_UI)
        && let Ok(state) = serde_json::from_value(saved.clone())
    {
        app.ui.gradient_browser = state;
    }
}

impl PresetUi {
    pub(crate) fn display_mode(&self, panel: &str) -> PickerDisplayMode {
        self.display_modes.get(panel).copied().unwrap_or_else(|| match self.sizes.get(panel).copied() {
            Some(size) if size <= 20.5 => PickerDisplayMode::SmallList,
            Some(size) if size >= 48.0 => PickerDisplayMode::LargeThumbnail,
            _ => PickerDisplayMode::SmallThumbnail,
        })
    }
    pub(crate) fn wrap_list_enabled(&self, panel: &str) -> bool {
        self.display_mode(panel).is_list() && self.wrap_list.get(panel).copied().unwrap_or(true)
    }

    pub(crate) fn browser_node_selected(&self, panel: &str, id: &crate::pickers::browser::path_identity_model::PickerId) -> bool {
        self.browser_selection.get(panel).is_some_and(|selection| selection.contains(id))
    }

    pub(crate) fn clear_browser_selection(&mut self, panel: &str) {
        self.browser_selection.entry(panel.to_owned()).or_default().clear();
        self.browser_selection_anchor.remove(panel);
        self.browser_selection_snapshot.remove(panel);
    }

    pub(crate) fn select_browser_node(&mut self, panel: &str, id: crate::pickers::browser::path_identity_model::PickerId, additive: bool) {
        let selection = self.browser_selection.entry(panel.to_owned()).or_default();
        if !additive {
            selection.clear();
        }
        if additive && !selection.insert(id.clone()) {
            selection.remove(&id);
        } else if !additive {
            selection.insert(id.clone());
        }
        if !additive {
            self.browser_selection_anchor.insert(panel.to_owned(), id);
        }
    }

    pub(crate) fn select_browser_range(
        &mut self,
        panel: &str,
        visible: &[crate::pickers::browser::path_identity_model::PickerId],
        target: &crate::pickers::browser::path_identity_model::PickerId,
    ) {
        let Some(anchor) = self.browser_selection_anchor.get(panel) else {
            self.select_browser_node(panel, target.clone(), false);
            return;
        };
        let (Some(start), Some(end)) = (visible.iter().position(|id| id == anchor), visible.iter().position(|id| id == target)) else {
            self.select_browser_node(panel, target.clone(), false);
            return;
        };
        let selection = self.browser_selection.entry(panel.to_owned()).or_default();
        selection.clear();
        selection.extend(visible[start.min(end)..=start.max(end)].iter().cloned());
    }

    pub(crate) fn set_selected(&mut self, panel: &str, key: &str) {
        self.selected.insert(panel.to_string(), key.to_string());
        self.selected_group.remove(panel);
        self.selected_group_path.remove(panel);
    }

    pub(crate) fn set_selected_item(&mut self, panel: &str, group: &str, group_path: &[String], key: &str) {
        self.selected.insert(panel.to_string(), key.to_string());
        self.selected_group.insert(panel.to_string(), group.to_string());
        self.selected_group_path.insert(panel.to_string(), group_path.to_vec());
    }

    pub(crate) fn is_selected_item(&self, panel: &str, group: &str, group_path: &[String], key: &str) -> bool {
        self.selected.get(panel).is_some_and(|selected| selected == key)
            && match (self.selected_group.get(panel), self.selected_group_path.get(panel)) {
                (Some(selected_group), Some(selected_path)) => selected_group == group && selected_path == group_path,
                (None, None) => true,
                // A legacy group-only selection does not identify a nested folder safely.
                _ => false,
            }
    }

    pub(crate) fn clear_selected(&mut self, panel: &str) {
        self.selected.remove(panel);
        self.selected_group.remove(panel);
        self.selected_group_path.remove(panel);
    }

    pub fn shape(&self) -> &str {
        if self.custom_shape.is_empty() { tl!("Heart") } else { &self.custom_shape }
    }
}



