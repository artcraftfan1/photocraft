//! Small UI helpers local to the migrated gradient browser.

pub(crate) fn menu_item_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(enabled, egui::Button::new(label))
}

#[cfg(test)]
pub(crate) fn menu_row_text(checked: bool, label: &str) -> String {
    format!("{}  {label}", if checked { "✓" } else { " " })
}

pub(crate) fn elided_label(ui: &mut egui::Ui, label: &str, width: f32) {
    ui.add_sized([width.max(0.0), ui.spacing().interact_size.y], egui::Label::new(label).truncate());
}

/// Paint a framework catalog icon in a fixed rectangle, using the same icon source as the
/// existing preset browsers rather than approximating it with a text glyph.
pub(crate) fn paint_icon(ui: &mut egui::Ui, rect: egui::Rect, name: &'static str, tint: egui::Color32) {
    use craft::ui::contract::Show as _;
    let mut icon_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    icon_ui.set_min_size(rect.size());
    icon_ui.set_max_size(rect.size());
    let spec = craft::ui::primitives::IconSpec::svg(craft::behavior::IconId::new(name)).color(craft::ui::style::StyleColor(tint));
    craft::ui::display::Icon::new(spec).show(&mut icon_ui);
}

