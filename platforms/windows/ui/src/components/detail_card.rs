//! Expandable Fluent card shared by feature pages.

use crate::widgets::grid;
use reactor::{Callback, Expander, HorizontalAlignment, Thickness, VerticalAlignment, View};

use crate::styles::metrics;

/// Presentation-only content for an expandable card.
pub(crate) struct DetailCardProps {
    pub(crate) key: &'static str,
    pub(crate) automation_name: &'static str,
    pub(crate) header: View,
    pub(crate) header_toggle: Option<View>,
    pub(crate) details: View,
    pub(crate) stretch_details: bool,
    pub(crate) expanded: bool,
    pub(crate) on_expanding: Callback<bool>,
}

/// Renders a native WinUI Expander without owning domain state.
pub(crate) fn detail_card(props: DetailCardProps) -> View {
    let header = grid((props.header,)).margin(Thickness {
        left: -metrics::EXPANDER_HEADER_INSET,
        top: 0.0,
        // Inline actions already have row padding and WinUI reserves the chevron slot.
        right: if props.header_toggle.is_none() {
            -(metrics::SETTING_ROW_PADDING_HORIZONTAL + metrics::EXPANDER_HEADER_INSET)
        } else {
            0.0
        },
        bottom: 0.0,
    });
    let expander = Expander::new()
        .content(props.details)
        .header(header)
        .automation_name(props.automation_name)
        .is_expanded(props.expanded)
        .on_is_expanded_changed(props.on_expanding)
        .horizontal_alignment(HorizontalAlignment::Stretch);
    let expander = if props.stretch_details {
        expander.horizontal_content_alignment(HorizontalAlignment::Stretch)
    } else {
        expander
    };
    let expander = reactor::Grid::new().keyed_children([reactor::keyed(props.key, expander)]);
    let Some(toggle) = props.header_toggle else {
        return expander.into();
    };
    // Keep the independent settings toggle outside the expander's hit test tree.
    let toggle = grid((toggle,))
        .horizontal_alignment(HorizontalAlignment::Right)
        .vertical_alignment(VerticalAlignment::Top)
        .margin(Thickness {
            left: 0.0,
            top: metrics::EXPANDER_TOGGLE_ACTION_TOP,
            right: metrics::EXPANDER_CHEVRON_SLOT_WIDTH,
            bottom: 0.0,
        });
    grid((expander, toggle))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .into()
}
