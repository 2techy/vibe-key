//! Controlled shortcut row backed by the shell-owned recorder.

use crate::widgets::{border, button, grid, hstack, text_block};
use reactor::{
    Button, Callback, GridLength, HorizontalAlignment, Symbol, ThemeBrush, Thickness,
    TooltipExt as _, VerticalAlignment, View,
};
use vibekey_settings::{ShortcutBinding, ShortcutKey};

use crate::styles::{brushes, icons::ICON_FONT_FAMILY, metrics};

use super::{RowContent, RowDensity, RowProps, render_row};

/// Display state and callbacks for one configurable shortcut action.
pub(crate) struct ShortcutRowProps {
    pub(crate) content: RowContent,
    pub(crate) binding: ShortcutBinding,
    pub(crate) disabled_label: String,
    pub(crate) change_automation_name: String,
    pub(crate) on_record: Callback<()>,
}

/// Renders the current chord as keycaps followed by an edit affordance.
pub(crate) fn shortcut_row(props: ShortcutRowProps) -> View {
    let action = hstack((
        keycap_strip(props.binding, &props.disabled_label, KeycapSize::Compact),
        shortcut_tool_button(Symbol::Edit, &props.change_automation_name)
            .on_click(props.on_record)
            .tooltip(&props.change_automation_name),
    ))
    .spacing(metrics::INLINE_ACTION_GAP)
    .vertical_alignment(VerticalAlignment::Center)
    .into();

    render_row(RowProps {
        content: props.content,
        action,
        density: RowDensity::Normal,
    })
}

/// An explicitly sized icon button with a readable tooltip and automation name.
pub(crate) fn shortcut_tool_button(icon: Symbol, label: &str) -> Button {
    button(reactor::SymbolIcon::new().symbol(icon))
        .width(metrics::STANDARD_CONTROL_HEIGHT)
        .height(metrics::STANDARD_CONTROL_HEIGHT)
        .padding(Thickness::uniform(0.0))
        .style(reactor::ButtonStyle::Subtle)
        .automation_name(label)
}

#[derive(Clone, Copy)]
pub(crate) enum KeycapSize {
    Compact,
    Dialog,
}

/// Renders one normalized binding as separate Fluent keycaps.
pub(crate) fn keycap_strip(
    binding: ShortcutBinding,
    disabled_label: &str,
    size: KeycapSize,
) -> View {
    let labels = binding_labels(binding, disabled_label);
    let caps = labels
        .into_iter()
        .map(|label| keycap(label, size))
        .collect::<Vec<_>>();
    hstack(caps)
        .spacing(match size {
            KeycapSize::Compact => metrics::SHORTCUT_KEYCAP_GAP,
            KeycapSize::Dialog => metrics::SHORTCUT_DIALOG_KEYCAP_GAP,
        })
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .into()
}

fn keycap(label: KeycapLabel, size: KeycapSize) -> View {
    let (height, min_width, font_size, horizontal_padding) = match size {
        KeycapSize::Compact => (
            metrics::STANDARD_CONTROL_HEIGHT,
            metrics::STANDARD_CONTROL_HEIGHT,
            metrics::SHORTCUT_KEYCAP_TEXT_SIZE,
            metrics::SHORTCUT_KEYCAP_PADDING,
        ),
        KeycapSize::Dialog => (
            metrics::SHORTCUT_DIALOG_KEYCAP_SIZE,
            metrics::SHORTCUT_DIALOG_KEYCAP_SIZE,
            metrics::SHORTCUT_DIALOG_KEYCAP_TEXT_SIZE,
            metrics::SHORTCUT_KEYCAP_PADDING,
        ),
    };
    border(keycap_content(&label, font_size))
        .background(ThemeBrush::Accent)
        .corner_radius(metrics::SHORTCUT_KEYCAP_RADIUS)
        .height(height)
        .min_width(min_width)
        .padding(Thickness {
            left: horizontal_padding,
            top: 0.0,
            right: horizontal_padding,
            bottom: 0.0,
        })
        .tooltip(label.name())
}

fn keycap_content(label: &KeycapLabel, font_size: f64) -> View {
    let text = match label {
        KeycapLabel::Windows => return windows_key_icon(),
        KeycapLabel::Shift => text_block("\u{E752}")
            .font_family(ICON_FONT_FAMILY)
            .font_size(metrics::SETTING_ROW_ICON_SIZE),
        KeycapLabel::Text(text) => text_block(text).font_size(font_size),
    };
    text.foreground(brushes::TEXT_ON_ACCENT)
        .automation_name(label.name())
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .into()
}

fn windows_key_icon() -> View {
    // Four native squares keep the Windows key recognizable on both Win10/11,
    // without relying on a version-specific logo glyph in the system font.
    let squares: Vec<View> = (0..4)
        .map(|index| {
            border(crate::widgets::empty())
                .background(brushes::TEXT_ON_ACCENT)
                .grid_row(index / 2)
                .grid_column(index % 2)
                .into()
        })
        .collect::<Vec<_>>();
    grid(squares)
        .rows([GridLength::STAR, GridLength::STAR])
        .columns([GridLength::STAR, GridLength::STAR])
        .row_spacing(metrics::SHORTCUT_WINDOWS_ICON_GAP)
        .column_spacing(metrics::SHORTCUT_WINDOWS_ICON_GAP)
        .width(metrics::SETTING_ROW_ICON_SIZE)
        .height(metrics::SETTING_ROW_ICON_SIZE)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .automation_name("Win")
        .into()
}

pub(crate) fn display_binding(binding: ShortcutBinding, disabled_label: &str) -> String {
    binding_labels(binding, disabled_label)
        .iter()
        .map(KeycapLabel::name)
        .collect::<Vec<_>>()
        .join(" + ")
}

enum KeycapLabel {
    Windows,
    Shift,
    Text(String),
}

impl KeycapLabel {
    fn name(&self) -> &str {
        match self {
            Self::Windows => "Win",
            Self::Shift => "Shift",
            Self::Text(text) => text,
        }
    }
}

fn binding_labels(binding: ShortcutBinding, disabled_label: &str) -> Vec<KeycapLabel> {
    let ShortcutBinding::Chord { modifiers, key } = binding else {
        return vec![KeycapLabel::Text(disabled_label.to_owned())];
    };
    let mut labels = [
        (modifiers.windows, KeycapLabel::Windows),
        (modifiers.control, KeycapLabel::Text("Ctrl".to_owned())),
        (modifiers.alt, KeycapLabel::Text("Alt".to_owned())),
        (modifiers.shift, KeycapLabel::Shift),
    ]
    .into_iter()
    .filter_map(|(enabled, label)| enabled.then_some(label))
    .collect::<Vec<_>>();
    labels.extend(key.map(main_key_label));
    labels
}

fn main_key_label(key: ShortcutKey) -> KeycapLabel {
    KeycapLabel::Text(match key {
        ShortcutKey::Character(character) => character.to_string(),
        ShortcutKey::Space => "Space".to_owned(),
        ShortcutKey::Escape => "Esc".to_owned(),
        ShortcutKey::Function(number) => format!("F{number}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_display_is_readable_and_localizes_disabled() {
        assert_eq!(
            display_binding(ShortcutBinding::parse("Ctrl+Alt+R").unwrap(), "Off"),
            "Ctrl + Alt + R"
        );
        assert_eq!(display_binding(ShortcutBinding::Disabled, "Off"), "Off");
        assert_eq!(
            display_binding(ShortcutBinding::parse("Win+Shift+D").unwrap(), "Off"),
            "Win + Shift + D"
        );
    }
}
