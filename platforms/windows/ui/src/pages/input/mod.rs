//! Vietnamese input mode, composition, and typing-assistance controls.

mod model;

use reactor::{
    Callback, GridLength, HorizontalAlignment, Symbol, TextWrapping, Thickness, ToggleSwitch,
    VerticalAlignment, View,
};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::{AppSettings, ShortcutAction, TonePlacement, TypingMethod};

use crate::components::detail_card::{DetailCardProps, detail_card};
use crate::components::page::{PageLayoutProps, page_layout};
use crate::components::row::{
    RowContent, RowDensity, SelectRowProps, ToggleRowProps, select_row, toggle_row,
};
use crate::components::section::{section, section_content, section_rows};
use crate::styles::{brushes, metrics};
use crate::widgets::{grid, text_block, vstack};

use super::{PageContext, shortcuts};

pub(crate) fn input_page(props: &PageContext, cx: &mut crate::hooks::RenderCx) -> View {
    let language = props.language;
    let (restore_expanded, set_restore_expanded) = cx.use_state(false);
    let restore = detail_card(DetailCardProps {
        key: "input-restore-raw-card",
        automation_name: language.text(LanguageKey::ShortcutsRestoreRawTitle),
        header: shortcuts::shortcut_row_for(props, language, ShortcutAction::RestoreRaw),
        header_toggle: None,
        details: smart_restore_row(props, language),
        stretch_details: true,
        expanded: restore_expanded,
        on_expanding: Callback::new(move |value| set_restore_expanded.call(value)),
    });
    page_layout(
        PageLayoutProps {
            key: "app-page-input",
            title: language.text(LanguageKey::NavInput),
            subtitle: language.text(LanguageKey::InputSubtitle),
        },
        (
            section(
                language.text(LanguageKey::InputModeGroup),
                (
                    language_mode_row(props, language),
                    shortcuts::shortcut_row_for(props, language, ShortcutAction::SwitchLanguage),
                ),
            ),
            section(
                language.text(LanguageKey::InputVietnameseGroup),
                (
                    encoding_row(language),
                    choice_row(
                        props,
                        language,
                        ChoiceTarget::TypingMethod(props.settings.input.typing_method),
                    ),
                    choice_row(
                        props,
                        language,
                        ChoiceTarget::TonePlacement(props.settings.input.tone_placement),
                    ),
                ),
            ),
            section_content(
                language.text(LanguageKey::InputAssistanceGroup),
                vstack((
                    section_rows((auto_capitalize_row(props, language),)),
                    restore,
                ))
                .spacing(metrics::INLINE_ACTION_GAP),
            ),
        ),
    )
}

pub(super) fn language_mode_row(props: &PageContext, language: LanguageConfig) -> View {
    let mode = props.settings.input.language_mode;
    let update = props.update_settings.clone();
    select_row(SelectRowProps {
        content: RowContent::new(
            Some(Symbol::Keyboard.into()),
            language.text(LanguageKey::InputModeTitle),
            model::language_mode_description(mode, language),
        ),
        automation_name: language.text(LanguageKey::InputModeAutomation).to_owned(),
        options: [
            language.text(LanguageKey::InputModeVietnamese),
            language.text(LanguageKey::InputModeEnglish),
        ]
        .map(str::to_owned)
        .to_vec(),
        selected_index: model::language_mode_index(mode),
        enabled: true,
        control_key: None,
        density: RowDensity::Normal,
        on_selection_changed: Some(Callback::new(move |index| {
            update.call(move |settings| {
                model::update_language_mode(settings, model::language_mode_from_index(index))
            });
        })),
    })
}

fn encoding_row(language: LanguageConfig) -> View {
    select_row(SelectRowProps {
        content: RowContent::new(
            Some(Symbol::Font.into()),
            language.text(LanguageKey::InputEncodingTitle),
            language.text(LanguageKey::InputEncodingDescription),
        ),
        automation_name: language
            .text(LanguageKey::InputEncodingAutomation)
            .to_owned(),
        options: vec!["Unicode".to_owned()],
        selected_index: 0,
        enabled: false,
        control_key: None,
        density: RowDensity::Normal,
        on_selection_changed: None,
    })
}

#[derive(Clone, Copy)]
enum ChoiceTarget {
    TypingMethod(TypingMethod),
    TonePlacement(TonePlacement),
}

impl ChoiceTarget {
    fn copy(self) -> (Symbol, LanguageKey, LanguageKey) {
        match self {
            Self::TypingMethod(_) => (
                Symbol::Keyboard,
                LanguageKey::InputTypingMethodTitle,
                LanguageKey::InputTypingMethodAutomation,
            ),
            Self::TonePlacement(_) => (
                Symbol::FontColor,
                LanguageKey::InputTonePlacementTitle,
                LanguageKey::InputTonePlacementAutomation,
            ),
        }
    }

    fn options(self, language: LanguageConfig) -> Vec<&'static str> {
        match self {
            Self::TypingMethod(_) => vec![
                "Telex",
                language.text(LanguageKey::InputTypingMethodSimpleTelex),
                "VNI",
            ],
            Self::TonePlacement(_) => vec![
                language.text(LanguageKey::InputTonePlacementTraditional),
                language.text(LanguageKey::InputTonePlacementModern),
            ],
        }
    }

    fn selected_index(self) -> i32 {
        match self {
            Self::TypingMethod(method) => model::typing_method_index(method),
            Self::TonePlacement(placement) => model::tone_placement_index(placement),
        }
    }

    fn description(self, language: LanguageConfig) -> &'static str {
        match self {
            Self::TypingMethod(method) => model::typing_method_description(method, language),
            Self::TonePlacement(placement) => {
                model::tone_placement_description(placement, language)
            }
        }
    }

    fn apply(self, settings: AppSettings, index: i32) -> AppSettings {
        match self {
            Self::TypingMethod(_) => {
                model::update_typing_method(settings, model::typing_method_from_index(index))
            }
            Self::TonePlacement(_) => {
                model::update_tone_placement(settings, model::tone_placement_from_index(index))
            }
        }
    }
}

fn choice_row(props: &PageContext, language: LanguageConfig, target: ChoiceTarget) -> View {
    let (icon, title, automation) = target.copy();
    let update = props.update_settings.clone();
    select_row(SelectRowProps {
        content: RowContent::new(
            Some(icon.into()),
            language.text(title),
            target.description(language),
        ),
        automation_name: language.text(automation).to_owned(),
        options: target
            .options(language)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        selected_index: target.selected_index(),
        enabled: true,
        control_key: None,
        density: RowDensity::Normal,
        on_selection_changed: Some(Callback::new(move |index| {
            update.call(move |settings| target.apply(settings, index));
        })),
    })
}

fn auto_capitalize_row(props: &PageContext, language: LanguageConfig) -> View {
    let update = props.update_settings.clone();
    toggle_row(ToggleRowProps {
        content: RowContent::new(
            Some(Symbol::FontIncrease.into()),
            language.text(LanguageKey::InputAutoCapitalizeTitle),
            language.text(LanguageKey::InputAutoCapitalizeDescription),
        ),
        automation_name: language
            .text(LanguageKey::InputAutoCapitalizeAutomation)
            .to_owned(),
        is_on: props.settings.input.auto_capitalize,
        on_label: language.text(LanguageKey::CommonOn).to_owned(),
        off_label: language.text(LanguageKey::CommonOff).to_owned(),
        density: RowDensity::Normal,
        on_toggled: Callback::new(move |enabled| {
            update.call(move |settings| model::update_auto_capitalize(settings, enabled));
        }),
    })
}

fn smart_restore_row(props: &PageContext, language: LanguageConfig) -> View {
    let explanation = language.text(LanguageKey::InputSmartRestoreDescription);
    let update = props.update_settings.clone();
    let toggle = ToggleSwitch::new()
        .is_on(props.settings.input.smart_restore)
        .on_content("")
        .off_content("")
        .min_width(metrics::TOGGLE_SWITCH_WIDTH)
        .max_width(metrics::TOGGLE_SWITCH_WIDTH)
        .vertical_alignment(VerticalAlignment::Center)
        .automation_name(language.text(LanguageKey::InputSmartRestoreAutomation))
        .automation_help_text(explanation)
        .on_toggled(move |enabled| {
            update.call(move |settings| model::update_smart_restore(settings, enabled));
        })
        .grid_column(1);
    let copy = vstack((
        text_block(language.text(LanguageKey::InputSmartRestoreTitle)),
        text_block(explanation)
            .text_wrapping(TextWrapping::Wrap)
            .font_size(metrics::SETTING_ROW_DESCRIPTION_SIZE)
            .foreground(brushes::SECONDARY_TEXT)
            .opacity(0.7),
    ))
    .spacing(metrics::PAGE_HEADER_TEXT_GAP)
    .vertical_alignment(VerticalAlignment::Center);
    grid((copy, toggle))
        .columns([GridLength::Star(1.0), GridLength::Auto])
        .column_spacing(metrics::SETTING_ROW_COLUMN_GAP)
        .min_height(metrics::EXPANDER_CHILD_MIN_HEIGHT)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .margin(Thickness {
            left: metrics::SETTING_ROW_PADDING_HORIZONTAL
                + metrics::SETTING_ROW_ICON_SLOT_WIDTH
                + metrics::SETTING_ROW_COLUMN_GAP
                - metrics::EXPANDER_CONTENT_INSET,
            top: metrics::EXPANDER_CHILD_VERTICAL_MARGIN,
            right: metrics::EXPANDER_CHEVRON_SLOT_WIDTH - metrics::EXPANDER_CONTENT_INSET,
            bottom: metrics::EXPANDER_CHILD_VERTICAL_MARGIN,
        })
        .into()
}

pub(super) fn typing_method_label(method: TypingMethod, language: LanguageConfig) -> &'static str {
    model::typing_method_label(method, language)
}

pub(super) fn tone_placement_label(
    placement: TonePlacement,
    language: LanguageConfig,
) -> &'static str {
    model::tone_placement_label(placement, language)
}
