//! Controlled row backed by a combo-box selection.

use reactor::{Callback, ComboBox, View};

use crate::styles::metrics;

use super::{RowContent, RowDensity, RowProps, render_row};

/// Display and selection state for a combo-box row.
pub(crate) struct SelectRowProps {
    pub(crate) content: RowContent,
    pub(crate) automation_name: String,
    pub(crate) options: Vec<String>,
    pub(crate) selected_index: i32,
    pub(crate) enabled: bool,
    pub(crate) control_key: Option<String>,
    pub(crate) density: RowDensity,
    pub(crate) on_selection_changed: Option<Callback<i32>>,
}

/// Renders a combo box without owning domain settings or reducer logic.
pub(crate) fn select_row(props: SelectRowProps) -> View {
    let mut selector = ComboBox::new()
        .items_source(props.options)
        .selected_index(usize::try_from(props.selected_index).ok())
        .is_enabled(props.enabled)
        .width(metrics::SETTING_CONTROL_WIDTH)
        .automation_name(props.automation_name);
    if let Some(callback) = props.on_selection_changed {
        selector = selector.on_selection_changed(move |index: Option<usize>| {
            callback.call(index.and_then(|n| i32::try_from(n).ok()).unwrap_or(-1))
        });
    }

    render_row(RowProps {
        content: props.content,
        action: match props.control_key {
            Some(key) => reactor::Grid::new()
                .keyed_children([reactor::keyed(key, selector)])
                .into(),
            None => selector.into(),
        },
        density: props.density,
    })
}
