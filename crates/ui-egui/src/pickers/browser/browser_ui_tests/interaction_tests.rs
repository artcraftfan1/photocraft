use super::*;

fn pos2(x: f32, y: f32) -> Pos2 {
    Pos2::new(x, y)
}

fn nested_group_tree() -> Vec<GroupView> {
    vec![
        group("A", vec![item("a1", "A card 1", &[]), item("a2", "A card 2", &[]), item("a3", "A card 3", &[])]),
        group("B", vec![item("b1", "B card 1", &[]), item("b2", "B card 2", &[])]),
        group("C", vec![item("c1", "C card 1", &[])]),
    ]
}

fn with_b_nested_in_a() -> PresetUi {
    let mut state = PresetUi::default();
    state.layout.nest_group(PANEL, &["A".into(), "B".into(), "C".into()], "B", Some("A"));
    state.layout.set_hierarchy_order(
        PANEL,
        "A",
        vec![
            HierarchyOrderEntry::Group("B".into()),
            HierarchyOrderEntry::Item("a1".into()),
            HierarchyOrderEntry::Item("a2".into()),
            HierarchyOrderEntry::Item("a3".into()),
        ],
    );
    state
}

fn with_nested_item_before_group() -> PresetUi {
    let mut state = with_b_nested_in_a();
    state.layout.set_hierarchy_order(
        PANEL,
        "A",
        vec![
            HierarchyOrderEntry::Item("a1".into()),
            HierarchyOrderEntry::Group("B".into()),
            HierarchyOrderEntry::Item("a2".into()),
            HierarchyOrderEntry::Item("a3".into()),
        ],
    );
    state
}

fn with_root_item_between_groups(group: &str, key: &str) -> PresetUi {
    let mut state = PresetUi::default();
    state.layout.set_hierarchy_order(
        PANEL,
        "",
        vec![
            HierarchyOrderEntry::Group("A".into()),
            HierarchyOrderEntry::RootItem { group: group.into(), key: key.into() },
            HierarchyOrderEntry::Group("B".into()),
        ],
    );
    state
}

fn with_root_item_before_group(group: &str, key: &str, lower_group: &str) -> PresetUi {
    let mut state = PresetUi::default();
    state.layout.set_hierarchy_order(
        PANEL,
        "",
        vec![HierarchyOrderEntry::RootItem { group: group.into(), key: key.into() }, HierarchyOrderEntry::Group(lower_group.into())],
    );
    state
}

fn with_consecutive_root_cards_from_different_groups() -> PresetUi {
    let mut state = PresetUi::default();
    state.layout.set_hierarchy_order(
        PANEL,
        "",
        vec![
            HierarchyOrderEntry::RootItem { group: "A".into(), key: "a1".into() },
            HierarchyOrderEntry::RootItem { group: "B".into(), key: "b1".into() },
            HierarchyOrderEntry::Group("A".into()),
            HierarchyOrderEntry::Group("B".into()),
            HierarchyOrderEntry::Group("C".into()),
        ],
    );
    state
}

fn pointer_drag<S>(h: &mut Harness<'static, S>, source: Pos2, target: Pos2) {
    h.event(Event::PointerMoved(source));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: source, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    for step in 1..=8 {
        h.event(Event::PointerMoved(source + (target - source) * (step as f32 / 8.0)));
        h.run_steps(1);
    }
    h.event(Event::PointerButton { pos: target, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

fn drag_labels(h: &mut Harness<'static, UiTestState>, source: &str, target: &str, offset: Vec2) {
    let from = h.get_by_label(source).rect().center();
    let to = h.get_by_label(target).rect().center() + offset;
    pointer_drag(h, from, to);
}

fn mixed_tree() -> Vec<GroupView> {
    vec![
        group("A", vec![item("a1", "A card 1", &[]), item("a2", "A card 2", &[]), item("a3", "A card 3", &[])]),
        group("B", vec![item("b1", "B card 1", &[]), item("b2", "B card 2", &[])]),
        group("C", vec![item("c1", "C card 1", &[])]),
    ]
}

/// Wheel input over the browser viewport must scroll the browser's content rather than being
/// consumed by its empty-space selection target.
#[test]
fn picker_merge_regression_wheel_scrolls_the_browser_viewport() {
    let groups = (0..12)
        .map(|group_index| {
            group(
                &format!("Group {group_index}"),
                (0..4).map(|item_index| item(&format!("g{group_index}-i{item_index}"), &format!("Group {group_index} item {item_index}"), &[])).collect(),
            )
        })
        .collect();
    let mut h = harness(groups, vec2(360.0, 240.0));
    let before = last_group_headers(&h.ctx, PANEL).into_iter().find(|(name, _)| name == "Group 0").map(|(_, rect)| rect.top()).expect("first group header");
    let viewport = last_browser_rect(&h.ctx, PANEL).expect("browser viewport");
    h.event(Event::PointerMoved(viewport.center()));
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Unknown,
        delta: vec2(0.0, -180.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
    let after = last_group_headers(&h.ctx, PANEL)
        .into_iter()
        .find(|(name, _)| name == "Group 0")
        .map(|(_, rect)| rect.top())
        .expect("first group header after scrolling");
    assert!(after < before - 20.0, "wheel input should move browser content upward: before={before:.1}, after={after:.1}");
    assert!(
        h.state().0.browser_selection.get(PANEL).is_none_or(|selection| selection.is_empty()),
        "wheel scrolling must not select a card or clear/replace the current selection"
    );
    assert!(h.state().1.iter().all(|action| !matches!(action, BrowserAction::SelectItem { .. })), "wheel scrolling must not emit item-selection actions");
}

#[test]
fn picker_merge_regression_group_headers_remain_clickable_after_wheel_scrolling() {
    let groups = (0..12)
        .map(|group_index| group(&format!("Group {group_index}"), vec![item(&format!("g{group_index}-i0"), &format!("Group {group_index} item"), &[])]))
        .collect();
    let mut h = harness(groups, vec2(360.0, 240.0));
    let viewport = last_browser_rect(&h.ctx, PANEL).expect("browser viewport");
    h.event(Event::PointerMoved(viewport.center()));
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Unknown,
        delta: vec2(0.0, -260.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);

    let (name, header) = last_group_headers(&h.ctx, PANEL)
        .into_iter()
        .find(|(name, rect)| name != "Group 0" && viewport.intersects(*rect))
        .expect("a scrolled group header remains visible in the viewport");
    let point = header.center();
    h.event(Event::PointerMoved(point));
    h.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    h.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    assert!(h.state().0.browser_node_selected(PANEL, &PickerId::group(&name)), "the visible group header remains an independent hit target after scrolling");
}

#[test]
fn picker_merge_regression_scrollbar_track_remains_interactive() {
    let groups = (0..12)
        .map(|group_index| group(&format!("Group {group_index}"), vec![item(&format!("g{group_index}-i0"), &format!("Group {group_index} item"), &[])]))
        .collect();
    let mut h = harness(groups, vec2(360.0, 240.0));
    let before = last_group_headers(&h.ctx, PANEL).into_iter().find(|(name, _)| name == "Group 0").map(|(_, rect)| rect.top()).expect("first group header");
    let scrollbar = h.get_by_role(egui::accesskit::Role::ScrollBar).rect();
    let point = pos2(scrollbar.center().x, scrollbar.bottom() - 8.0);
    h.event(Event::PointerMoved(point));
    h.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    h.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
    let after = last_group_headers(&h.ctx, PANEL)
        .into_iter()
        .find(|(name, _)| name == "Group 0")
        .map(|(_, rect)| rect.top())
        .expect("first group header after scrollbar interaction");
    assert!(after < before - 20.0, "clicking the scrollbar track should move the browser content: before={before:.1}, after={after:.1}");
}

#[path = "hierarchy_interaction_tests.rs"]
mod hierarchy_interaction_tests;

#[path = "layout_selection_tests.rs"]
mod layout_selection_tests;

#[path = "drag_selection_tests.rs"]
mod drag_selection_tests;

#[path = "drop_geometry_tests.rs"]
mod drop_geometry_tests;
