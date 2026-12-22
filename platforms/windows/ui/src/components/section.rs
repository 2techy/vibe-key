//! Titled Fluent card used to group related rows.

use crate::widgets::{border, text_block, vstack};
use reactor::{HorizontalAlignment, IntoViews, View};

use crate::styles::{brushes, metrics};

/// Renders a titled card and inserts dividers only between its rows.
pub(crate) fn section(title: &'static str, rows: impl IntoViews) -> View {
    vstack((
        text_block(title)
            .font_size(metrics::SETTING_GROUP_TITLE_SIZE)
            .font_weight(reactor::FontWeight::SEMI_BOLD),
        section_panel(rows),
    ))
    .spacing(metrics::SETTING_GROUP_TITLE_GAP)
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .into()
}

/// Renders rows inside the shared Fluent card without adding another title.
pub(crate) fn section_rows(rows: impl IntoViews) -> View {
    section_panel(rows)
}

/// Renders a localized group title above content that already owns its surface.
pub(crate) fn section_content(title: &'static str, content: impl Into<View>) -> View {
    vstack((
        text_block(title)
            .font_size(metrics::SETTING_GROUP_TITLE_SIZE)
            .font_weight(reactor::FontWeight::SEMI_BOLD),
        content.into(),
    ))
    .spacing(metrics::SETTING_GROUP_TITLE_GAP)
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .into()
}

fn section_panel(rows: impl IntoViews) -> View {
    let mut children = Vec::new();
    for (index, row) in rows.into_visuals().into_iter().enumerate() {
        if index > 0 {
            children.push(row_divider());
        }
        children.push(row);
    }

    panel(vstack(children))
}

/// Keep each dynamic row attached to its model across filtering and deletion.
pub(crate) fn keyed_section_rows(rows: Vec<(String, View)>) -> View {
    let mut children = Vec::new();
    for (key, row) in rows {
        if !children.is_empty() {
            children.push(reactor::keyed(format!("divider:{key}"), row_divider()));
        }
        children.push(reactor::keyed(format!("row:{key}"), row));
    }
    panel(reactor::StackPanel::new().keyed_children(children))
}

fn panel(content: reactor::StackPanel) -> View {
    border(content.spacing(0.0))
        .corner_radius(metrics::CARD_RADIUS)
        .border_brush(brushes::CARD_STROKE)
        .border_thickness(reactor::Thickness::uniform(
            metrics::SURFACE_BORDER_THICKNESS,
        ))
        .background(brushes::CARD_BACKGROUND)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .into()
}

fn row_divider() -> View {
    border(crate::widgets::empty())
        .height(metrics::DIVIDER_HEIGHT)
        .background(brushes::DIVIDER_STROKE)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .into()
}
