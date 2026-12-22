//! Controlled row backed by a toggle switch.

use crate::widgets::{hstack, text_block};
use reactor::{Callback, HorizontalAlignment, ToggleSwitch, VerticalAlignment, View};

use crate::styles::metrics;

use super::{RowContent, RowDensity, RowProps, render_row};

/// Display and boolean state for a toggle row.
pub(crate) struct ToggleRowProps {
    pub(crate) content: RowContent,
    pub(crate) automation_name: String,
    pub(crate) is_on: bool,
    pub(crate) on_label: String,
    pub(crate) off_label: String,
    pub(crate) density: RowDensity,
    pub(crate) on_toggled: Callback<bool>,
}

/// Renders a toggle without owning domain settings or reducer logic.
pub(crate) fn toggle_row(props: ToggleRowProps) -> View {
    let toggle = ToggleSwitch::new()
        .is_on(props.is_on)
        .on_toggled(props.on_toggled)
        .automation_name(props.automation_name);
    let action = toggle_action(props.is_on, props.on_label, props.off_label, toggle);

    render_row(RowProps {
        content: props.content,
        action,
        density: props.density,
    })
}

/// Renders the compact label-and-switch action used by setting rows and cards.
pub(crate) fn toggle_action(
    is_on: bool,
    on_label: impl Into<String>,
    off_label: impl Into<String>,
    toggle: ToggleSwitch,
) -> View {
    let label = if is_on {
        on_label.into()
    } else {
        off_label.into()
    };
    let toggle = toggle
        .on_content("")
        .off_content("")
        .width(metrics::TOGGLE_SWITCH_WIDTH)
        .min_width(metrics::TOGGLE_SWITCH_WIDTH)
        .max_width(metrics::TOGGLE_SWITCH_WIDTH)
        .vertical_alignment(VerticalAlignment::Center);
    hstack((
        text_block(label).vertical_alignment(VerticalAlignment::Center),
        toggle,
    ))
    .spacing(metrics::TOGGLE_LABEL_GAP)
    .horizontal_alignment(HorizontalAlignment::Right)
    .vertical_alignment(VerticalAlignment::Center)
    .into()
}
