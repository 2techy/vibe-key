//! Controlled row that invokes a navigation or external-link action.

use crate::widgets::button;
use reactor::{Callback, View};

use super::{RowContent, RowDensity, RowProps, render_row};

/// Display copy and callback for a link-style row.
pub(crate) struct LinkRowProps {
    pub(crate) content: RowContent,
    pub(crate) button_label: String,
    pub(crate) automation_name: String,
    pub(crate) on_click: Callback<()>,
}

/// Renders a base row with one right-aligned action button.
pub(crate) fn link_row(props: LinkRowProps) -> View {
    let action = button(props.button_label)
        .on_click(props.on_click)
        .automation_name(props.automation_name)
        .into();

    render_row(RowProps {
        content: props.content,
        action,
        density: RowDensity::Normal,
    })
}
