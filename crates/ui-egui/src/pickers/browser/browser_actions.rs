//! Shared execution of browser actions and translation into domain commands.

use serde_json::{Value, json};

use crate::PhotocraftApp;
use crate::pickers::browser::action_plan::{PreparedAction, PreparedAfterCommand, PreparedCommand};
use crate::pickers::browser::action_transitions;
use crate::pickers::browser::asset_browser::BrowserAction;
use crate::pickers::browser::group_creation;
pub(crate) use crate::pickers::browser::hierarchy_actions::{FolderNodePath, expand_creation_destination, folder_creation_plan};
pub(crate) fn run(app: &mut PhotocraftApp, id: &str, p: Value) -> Option<Value> {
    match app.run(id, p) {
        Ok(v) => Some(v),
        Err(e) => {
            app.ui.status = e;
            app.ui.status_error = true;
            None
        }
    }
}

/// Shared handling for callers that temporarily own picker state while composing a panel menu.
pub(crate) fn apply_gradient_action(
    app: &mut PhotocraftApp,
    state: &mut crate::pickers::state::PresetUi,
    panel: &str,
    prefix: &str,
    action_adapter: crate::pickers::adapters::gradients_browser::GradientBrowserAdapter,
    e: &BrowserAction,
    new_params: Value,
) -> bool {
    let edit = format!("{prefix}.edit");
    if let Some(prepared) = prepare_gradient_action(state, panel, action_adapter, e, &edit) {
        return execute_prepared_action(app, state, panel, prepared);
    }
    if let BrowserAction::CreateGroup(name) = e {
        let selection = state
            .browser_selection_snapshot
            .get(panel)
            .filter(|selection| !selection.targets.is_empty())
            .cloned()
            .unwrap_or_else(|| action_transitions::gradient_active_selection(app, state, panel, action_adapter));
        if !selection.targets.is_empty() {
            state.browser_selection_snapshot.insert(panel.to_owned(), selection.clone());
        }
        let (command, params) = action_adapter.group_command(&edit, crate::pickers::adapters::gradients_browser::GradientGroupAction::Create, None, Some(name));
        return execute_prepared_action(
            app,
            state,
            panel,
            PreparedAction {
                commands: vec![PreparedCommand {
                    id: Some(command),
                    params,
                    transition: None,
                    after: Some(PreparedAfterCommand::CreatedGroup { adapter: action_adapter, prefix: prefix.to_owned(), selection }),
                    failure_remaining_targets: None,
                }],
                clear_deleted_group_selection: None,
            },
        );
    }
    match e {
        BrowserAction::BeginInlineRenameItem(group, item) => {
            state.item_rename_queue.clear();
            state.item_renaming = Some(crate::pickers::state::ItemRenameState {
                panel: panel.to_owned(),
                group: group.clone(),
                group_path: item.group_path.clone(),
                key: item.key.clone(),
                text: item.name.clone(),
                focused: false,
            });
            true
        }
        BrowserAction::CancelInlineRenameItem => {
            state.item_renaming = None;
            state.item_rename_queue.clear();
            true
        }
        BrowserAction::BeginInlineRenameGroup { group, group_path } => {
            state.item_renaming = None;
            state.item_rename_queue.clear();
            state.inline_group_renaming = Some(crate::pickers::state::InlineGroupRenameState {
                panel: panel.to_owned(),
                group: group.clone(),
                group_path: group_path.clone(),
                text: group_path.last().cloned().unwrap_or_else(|| group.clone()),
                focused: false,
            });
            true
        }
        BrowserAction::CancelInlineRenameGroup => {
            state.inline_group_renaming = None;
            true
        }
        // The shared popup layer consumes this combined request and presents card renames
        // before group renames; it should not reach domain dispatch.
        BrowserAction::BeginRenameSelection { .. } => true,
        BrowserAction::NewGroup => false,
        // Creation is normally handled by the prepared-action path above. Keep this arm
        // defensive: an unexpected future routing change must not turn a UI action into a panic.
        BrowserAction::CreateGroup(_) => false,
        BrowserAction::NewNamed(name) => {
            let mut params = new_params;
            params["name"] = json!(name);
            apply_gradient_action(app, state, panel, prefix, action_adapter, &BrowserAction::New, params)
        }
        BrowserAction::New => {
            // Selection order is authoritative: the final selected node determines the insertion
            // destination, whether it is a card, group, or folder.
            let destination = state
                .browser_selection_snapshot
                .get(panel)
                .filter(|selection| !selection.targets.is_empty())
                .and_then(|selection| selection.targets.last().cloned())
                .or_else(|| action_transitions::gradient_active_selection(app, state, panel, action_adapter).targets.into_iter().last());
            let destination_item = match &destination {
                Some(crate::pickers::browser::selection::SelectionTarget::Item { group, key, path }) => Some((group.clone(), key.clone(), path.clone())),
                _ => None,
            };
            let root_destination = destination.is_none();
            let selected_root_item = destination_item.as_ref().is_some_and(|(group, key, path)| {
                path.is_empty()
                    && state.layout.hierarchy_order.get(panel).and_then(|orders| orders.get("")).is_some_and(|entries| {
                        entries.contains(&crate::pickers::state::HierarchyOrderEntry::RootItem { group: group.clone(), key: key.clone() })
                    })
            });
            let root_owner = root_destination.then(|| action_adapter.root_item_group(app)).flatten();
            let (destination_group, destination_folder, insertion_index) = if let Some(owner) = root_owner.clone() {
                let len = action_adapter.group_len(app, &owner);
                (Some(owner), Vec::new(), Some(len))
            } else {
                match destination {
                    Some(crate::pickers::browser::selection::SelectionTarget::Group(group)) => {
                        let len = action_adapter.group_len(app, &group);
                        (Some(group), Vec::new(), Some(len))
                    }
                    Some(crate::pickers::browser::selection::SelectionTarget::Folder { group, path }) => {
                        let len = action_adapter.group_len(app, &group);
                        (Some(group), path, Some(len))
                    }
                    Some(crate::pickers::browser::selection::SelectionTarget::Item { group, key, path }) => {
                        let index = action_adapter.item_index(app, &group, &key).map(|index| index + 1);
                        (Some(group), path, index)
                    }
                    None => (None, Vec::new(), None),
                }
            };
            
            let new_group = destination_group.clone();
            let (command, params) = action_adapter.new_item_command(prefix, new_params, new_group.as_deref());
            execute_prepared_action(
                app,
                state,
                panel,
                PreparedAction {
                    commands: vec![PreparedCommand {
                        id: Some(command),
                        params,
                        transition: None,
                        after: Some(PreparedAfterCommand::CreatedItem {
                            adapter: action_adapter,
                            prefix: prefix.to_owned(),
                            destination_group,
                            destination_folder,
                            insertion_index,
                            insertion_anchor: destination_item,
                            root_destination,
                            selected_root_item,
                        }),
                        failure_remaining_targets: None,
                    }],
                    clear_deleted_group_selection: None,
                },
            )
        }
        BrowserAction::AppendDefault => action_adapter.append_default_command().is_some_and(|(command, params)| run(app, &command, params).is_some()),
        BrowserAction::SelectItem { .. }
        | BrowserAction::Drop(_, _)
        | BrowserAction::Import
        | BrowserAction::ExportSelected(_)
        | BrowserAction::ExportAll(_)
        | BrowserAction::CopyItem { .. } => false,
        _ => false,
    }
}

fn prepare_gradient_action(
    state: &crate::pickers::state::PresetUi,
    panel: &str,
    adapter: crate::pickers::adapters::gradients_browser::GradientBrowserAdapter,
    action: &BrowserAction,
    edit: &str,
) -> Option<PreparedAction> {
    use crate::pickers::adapters::gradients_browser::GradientGroupAction;

    let mut commands = Vec::new();
    let mut clear_deleted_group_selection = None;
    match action {
        BrowserAction::RenameItem { group, group_path, key, text } => {
            let (id, params) = adapter.rename_item_command(edit, group, key, text);
            commands.push(PreparedCommand {
                id: Some(id),
                params,
                transition: Some(action_transitions::PickerTransition::RenameItem {
                    adapter,
                    group: group.clone(),
                    group_path: group_path.clone(),
                    key: key.clone(),
                    new_name: text.clone(),
                }),
                after: None,
                failure_remaining_targets: None,
            });
        }
        BrowserAction::DeleteItem { group, group_path, key } => {
            let (id, params) = adapter.delete_item_command(edit, group, key);
            commands.push(PreparedCommand {
                id: Some(id),
                params,
                transition: Some(action_transitions::PickerTransition::DeleteItem {
                    adapter,
                    group: group.clone(),
                    group_path: group_path.clone(),
                    key: key.clone(),
                }),
                after: None,
                failure_remaining_targets: None,
            });
        }
        BrowserAction::Move(key, destination) => {
            let (id, params) = adapter.move_item_command(edit, key, None, destination, None);
            commands.push(PreparedCommand { id: Some(id), params, transition: None, after: None, failure_remaining_targets: None });
        }
        BrowserAction::RenameGroup(group, name) => {
            let (id, params) = adapter.group_command(edit, GradientGroupAction::Rename, Some(group), Some(name));
            commands.push(PreparedCommand {
                id: Some(id),
                params,
                transition: Some(action_transitions::PickerTransition::RenameGroup { old_name: group.clone(), new_name: name.clone() }),
                after: None,
                failure_remaining_targets: None,
            });
        }
        BrowserAction::RenameNestedGroup { group_path, text, .. } => {
            let group = group_path.last()?.clone();
            let (id, params) = adapter.group_command(edit, GradientGroupAction::Rename, Some(&group), Some(text));
            commands.push(PreparedCommand {
                id: Some(id),
                params,
                transition: Some(action_transitions::PickerTransition::RenameGroup { old_name: group, new_name: text.clone() }),
                after: None,
                failure_remaining_targets: None,
            });
        }
        BrowserAction::DeleteGroup(group) => {
            let deletion_order = state.layout.group_deletion_order(panel, group);
            for name in &deletion_order {
                let (id, params) = adapter.group_command(edit, GradientGroupAction::Delete, Some(name), None);
                commands.push(PreparedCommand {
                    id: Some(id),
                    params,
                    transition: Some(action_transitions::PickerTransition::DeleteGroup { group: name.clone() }),
                    after: None,
                    failure_remaining_targets: None,
                });
            }
            clear_deleted_group_selection = Some(deletion_order);
        }
        BrowserAction::DeleteNestedGroup { group_path, .. } => {
            let group = group_path.last()?;
            let deletion_order = state.layout.group_deletion_order(panel, group);
            for name in &deletion_order {
                let (id, params) = adapter.group_command(edit, GradientGroupAction::Delete, Some(name), None);
                commands.push(PreparedCommand {
                    id: Some(id),
                    params,
                    transition: Some(action_transitions::PickerTransition::DeleteGroup { group: name.clone() }),
                    after: None,
                    failure_remaining_targets: None,
                });
            }
            clear_deleted_group_selection = Some(deletion_order);
        }
        _ => return None,
    }
    Some(PreparedAction { commands, clear_deleted_group_selection })
}

/// Execute prepared commands in order, applying each generic state transition only
/// after its corresponding command succeeds. Earlier successful steps remain applied
/// if a later command in a multi-command action fails.
fn execute_prepared_action(app: &mut PhotocraftApp, state: &mut crate::pickers::state::PresetUi, panel: &str, prepared: PreparedAction) -> bool {
    let mut successfully_deleted_groups = Vec::new();
    for command in prepared.commands {
        let result = if let Some(id) = command.id.as_deref() { run(app, id, command.params) } else { Some(Value::Null) };
        let Some(result) = result else {
            if let Some(remaining) = command.failure_remaining_targets {
                app.ui.status_error = true;
                state.pending_error_dialogs.insert(panel.to_owned(), format!("There was an error while creating the group. {}", app.ui.status));
                action_transitions::retain_browser_selection_targets(state, panel, &remaining);
                return true;
            }
            if let Some(PreparedAfterCommand::CreatedGroup { selection, .. }) = command.after.as_ref() {
                state.pending_error_dialogs.insert(panel.to_owned(), format!("There was an error while creating the group. {}", app.ui.status));
                if !selection.targets.is_empty() {
                    state.browser_selection_snapshot.insert(panel.to_owned(), selection.clone());
                }
            }
            action_transitions::clear_deleted_group_selection(state, panel, &successfully_deleted_groups);
            return false;
        };
        if let Some(transition) = command.transition {
            if let action_transitions::PickerTransition::DeleteGroup { group } = &transition {
                successfully_deleted_groups.push(group.clone());
            }
            action_transitions::apply_picker_transition(state, panel, transition);
        }
        if let Some(after) = command.after {
            match after {
                PreparedAfterCommand::CreatedItem {
                    adapter,
                    prefix,
                    destination_group,
                    destination_folder,
                    insertion_index,
                    mut insertion_anchor,
                    root_destination,
                    selected_root_item,
                } => {
                    let Some(name) = result
                        .get("name")
                        .and_then(Value::as_str)
                        .filter(|name| !name.trim().is_empty())
                        .or_else(|| result.get("pattern").and_then(Value::as_str).filter(|name| !name.trim().is_empty()))
                        .map(str::to_owned)
                    else {
                        app.ui.status_error = true;
                        state.pending_error_dialogs.insert(panel.to_owned(), "The item was created, but the command returned no item identity.".to_owned());
                        action_transitions::clear_deleted_group_selection(state, panel, &successfully_deleted_groups);
                        return true;
                    };
                    let group = result
                        .get("group")
                        .and_then(Value::as_str)
                        .filter(|group| !group.trim().is_empty())
                        .map(str::to_owned)
                        .or_else(|| destination_group.filter(|group| !group.trim().is_empty()))
                        .or_else(|| adapter.item_group(app, &name).filter(|group| !group.trim().is_empty()));
                    if adapter.moves_created_item()
                        && let (Some(group), Some(index)) = (group.as_deref(), insertion_index)
                        && let Some((id, params)) = adapter.move_created_item_command(&format!("{prefix}.edit"), &name, group, index)
                        && run(app, &id, params).is_none()
                    {
                        insertion_anchor = None;
                    }
                    action_transitions::apply_created_item_transition(
                        state,
                        action_transitions::CreatedItemTransition {
                            app,
                            panel,
                            adapter,
                            name: &name,
                            group: group.as_deref(),
                            destination_folder: &destination_folder,
                            destination_item: insertion_anchor.as_ref(),
                            root_destination,
                            selected_root_item,
                        },
                    );
                }
                PreparedAfterCommand::CreatedGroup { adapter, prefix, selection } => {
                    let Some(group) = result.get("group").and_then(Value::as_str).filter(|group| !group.trim().is_empty()).map(str::to_owned) else {
                        app.ui.status_error = true;
                        state.pending_error_dialogs.insert(panel.to_owned(), "The group was created, but the command returned no group identity.".to_owned());
                        if !selection.targets.is_empty() {
                            state.browser_selection_snapshot.insert(panel.to_owned(), selection);
                        }
                        action_transitions::clear_deleted_group_selection(state, panel, &successfully_deleted_groups);
                        return true;
                    };
                    app.ui.status_error = false;
                    let moves = group_creation::prepare_group_creation_moves(app, state, panel, &prefix, adapter, &group, &selection);
                    if !execute_prepared_action(app, state, panel, moves) {
                        let error = app.ui.status.clone();
                        app.ui.status_error = true;
                        state.pending_error_dialogs.insert(panel.to_owned(), format!("There was an error while creating the group. {error}"));
                        return true;
                    }
                    if app.ui.status_error {
                        continue;
                    }
                    state.clear_browser_selection(panel);
                    state.clear_selected(panel);
                    state.selected_group.insert(panel.to_owned(), group.clone());
                    state.selected_group_path.insert(panel.to_owned(), Vec::new());
                    expand_creation_destination(state, panel, adapter, &group, &[]);
                    state.inline_group_renaming = Some(crate::pickers::state::InlineGroupRenameState {
                        panel: panel.to_owned(),
                        group: group.clone(),
                        group_path: Vec::new(),
                        text: group,
                        focused: false,
                    });
                }
            }
        }
    }
    if prepared.clear_deleted_group_selection.is_some() {
        action_transitions::clear_deleted_group_selection(state, panel, &successfully_deleted_groups);
    }
    true
}





