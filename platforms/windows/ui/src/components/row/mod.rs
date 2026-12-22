//! Shared row layout and controlled row variants.

mod link;
mod select;
mod shortcut;
mod toggle;

pub(crate) use link::{LinkRowProps, link_row};
pub(crate) use select::{SelectRowProps, select_row};
pub(crate) use shortcut::{
    KeycapSize, ShortcutRowProps, display_binding, keycap_strip, shortcut_row,
};
pub(crate) use toggle::toggle_action;
pub(crate) use toggle::{ToggleRowProps, toggle_row};

use crate::widgets::{border, grid, text_block, vstack};
use reactor::{GridLength, HorizontalAlignment, Image, Symbol, Thickness, VerticalAlignment, View};

use crate::styles::{brushes, metrics};

/// Localized copy and optional icon displayed by a settings row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RowContent {
    pub(crate) icon: Option<RowIcon>,
    pub(crate) title: String,
    pub(crate) description: Option<String>,
}

impl RowContent {
    /// Creates row copy, normalizing an empty description to `None`.
    pub(crate) fn new(
        icon: Option<RowIcon>,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        let description = description.into();
        Self {
            icon,
            title: title.into(),
            description: (!description.is_empty()).then_some(description),
        }
    }

    /// Creates a dense row containing only a title.
    #[allow(dead_code)]
    pub(crate) fn compact(icon: Option<RowIcon>, title: impl Into<String>) -> Self {
        Self {
            icon,
            title: title.into(),
            description: None,
        }
    }
}

/// Vertical sizing policy shared by all settings rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RowDensity {
    #[default]
    Normal,
    #[allow(dead_code)]
    Compact,
}

struct RowProps {
    content: RowContent,
    action: View,
    density: RowDensity,
}

/// Renders the base icon, copy, and action grid for a page-specific action.
pub(crate) fn row(
    icon: Option<RowIcon>,
    title: impl Into<String>,
    description: impl Into<String>,
    action: View,
) -> View {
    render_row(RowProps {
        content: RowContent::new(icon, title, description),
        action,
        density: RowDensity::Normal,
    })
}

fn render_row(props: RowProps) -> View {
    let icon = props
        .content
        .icon
        .clone()
        .map_or_else(crate::widgets::empty, |icon| icon.0);
    let copy = row_copy(props.content);
    let (min_height, vertical_padding) = match props.density {
        RowDensity::Normal => (
            metrics::SETTING_ROW_MIN_HEIGHT,
            metrics::SETTING_ROW_PADDING,
        ),
        RowDensity::Compact => (
            metrics::COMPACT_ROW_MIN_HEIGHT,
            metrics::COMPACT_ROW_PADDING_VERTICAL,
        ),
    };

    border(
        grid((
            grid((icon,))
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .grid_column(0),
            grid((copy,)).grid_column(1),
            grid((right_aligned_action(props.action),)).grid_column(2),
        ))
        .columns([
            GridLength::Pixel(metrics::SETTING_ROW_ICON_SLOT_WIDTH),
            GridLength::Star(1.0),
            GridLength::Auto,
        ])
        .column_spacing(metrics::SETTING_ROW_COLUMN_GAP)
        .horizontal_alignment(HorizontalAlignment::Stretch),
    )
    .min_height(min_height)
    .padding(Thickness {
        left: metrics::SETTING_ROW_PADDING_HORIZONTAL,
        top: vertical_padding,
        right: metrics::SETTING_ROW_PADDING_HORIZONTAL,
        bottom: vertical_padding,
    })
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .into()
}

fn row_copy(content: RowContent) -> View {
    match content.description {
        Some(description) => vstack((
            text_block(content.title).font_weight(reactor::FontWeight::SEMI_BOLD),
            text_block(description)
                .text_wrapping(reactor::TextWrapping::Wrap)
                .font_size(metrics::SETTING_ROW_DESCRIPTION_SIZE)
                .foreground(brushes::SECONDARY_TEXT)
                .opacity(0.7),
        ))
        .spacing(metrics::PAGE_HEADER_TEXT_GAP)
        .vertical_alignment(VerticalAlignment::Center)
        .into(),
        None => text_block(content.title)
            .font_weight(reactor::FontWeight::SEMI_BOLD)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
    }
}

fn right_aligned_action(action: View) -> View {
    grid((grid((action,))
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1),))
    .columns([GridLength::Star(1.0), GridLength::Auto])
    .min_width(metrics::SETTING_ROW_ACTION_MIN_WIDTH)
    .vertical_alignment(VerticalAlignment::Center)
    .into()
}

/// Standalone icon views for settings rows. Reactor's Icon is a property value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RowIcon(View);

impl From<crate::styles::FluentIcon> for RowIcon {
    fn from(icon: crate::styles::FluentIcon) -> Self {
        Self(
            text_block(icon.glyph())
                .font_family(crate::styles::icons::ICON_FONT_FAMILY)
                .font_size(metrics::SETTING_ROW_ICON_SIZE)
                .opacity(0.7)
                .into(),
        )
    }
}

impl From<Symbol> for RowIcon {
    fn from(symbol: Symbol) -> Self {
        Self(
            reactor::SymbolIcon::new()
                .symbol(symbol)
                .opacity(0.7)
                .into(),
        )
    }
}

impl From<Image> for RowIcon {
    fn from(image: Image) -> Self {
        Self(
            image
                .width(metrics::SETTING_ROW_ICON_WIDTH)
                .height(metrics::SETTING_ROW_ICON_WIDTH)
                .into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_description_is_normalized() {
        assert_eq!(RowContent::new(None, "Title", "").description, None);
        assert_eq!(RowContent::compact(None, "Title").description, None);
    }
}
