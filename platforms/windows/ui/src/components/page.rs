//! Shared scrollable shell for a Settings page.

use crate::widgets::{border, scroll_viewer, text_block, vstack};
use reactor::{HorizontalAlignment, IntoViews, ScrollBarVisibility, Thickness, View};

use crate::styles::{brushes, metrics};

/// Stable identity and localized heading copy for a page shell.
pub(crate) struct PageLayoutProps {
    pub(crate) key: &'static str,
    pub(crate) title: &'static str,
    pub(crate) subtitle: &'static str,
}

/// Renders a page header and content inside the standard scrollable gutter.
pub(crate) fn page_layout(props: PageLayoutProps, content: impl IntoViews) -> View {
    let page = border(
        vstack((
            vstack((
                text_block(props.title)
                    .font_size(metrics::PAGE_TITLE_SIZE)
                    .font_weight(reactor::FontWeight::SEMI_BOLD),
                text_block(props.subtitle)
                    .font_size(metrics::PAGE_SUBTITLE_SIZE)
                    .foreground(brushes::SECONDARY_TEXT)
                    .opacity(0.7),
            ))
            .spacing(metrics::PAGE_HEADER_TEXT_GAP),
            vstack(content).spacing(metrics::PAGE_GROUP_STACK_GAP),
        ))
        .spacing(metrics::PAGE_HEADER_CONTENT_GAP),
    )
    .padding(Thickness {
        left: metrics::PAGE_GUTTER_LEFT,
        top: metrics::PAGE_GUTTER_TOP,
        right: metrics::PAGE_GUTTER_RIGHT,
        bottom: metrics::PAGE_GUTTER_BOTTOM,
    })
    .horizontal_alignment(HorizontalAlignment::Stretch);

    let scroll = scroll_viewer(page)
        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
        .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto);
    reactor::Grid::new()
        .keyed_children([reactor::keyed(props.key, scroll)])
        .into()
}
