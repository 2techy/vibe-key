//! Add/Edit app profile editor dialog.

use crate::hooks::{SettingsUpdater, Updater};
use crate::widgets::{border, hstack, text_block, vstack};
use reactor::{
    Callback, ContentDialog, ContentDialogResult, HorizontalAlignment, Symbol, VerticalAlignment,
    View,
};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::{AppProfile, LanguageMode};

use super::super::icons;
use crate::components::row::{RowContent, RowDensity, SelectRowProps, select_row};
use crate::pages::PageContext;
use crate::styles::{brushes, metrics};

#[derive(Clone, PartialEq)]
pub(crate) struct EditorState {
    pub(crate) open: bool,
    pub(crate) index: Option<usize>,
    pub(crate) draft: AppProfile,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            open: false,
            index: None,
            draft: blank_profile(),
        }
    }
}

pub(crate) fn blank_profile() -> AppProfile {
    AppProfile {
        executable: String::new(),
        executable_path: None,
        language_mode: None,
        expansion_enabled: None,
        auto_capitalize: None,
    }
}

pub(crate) fn profile_from_path(executable: String, path: String) -> AppProfile {
    AppProfile {
        executable,
        executable_path: Some(path),
        language_mode: None,
        expansion_enabled: None,
        auto_capitalize: None,
    }
}

pub(crate) fn editor_dialog(
    props: &PageContext,
    language: LanguageConfig,
    state: EditorState,
    update: Updater<EditorState>,
) -> View {
    if !state.open {
        return crate::widgets::empty();
    }
    let draft = state.draft.clone();
    let index = state.index;
    let valid = is_profile_valid(&draft, index, &props.settings.app_profiles);

    let header_card = editor_header_card(&draft);
    let mode = language_selector(
        &draft,
        props.settings.input.language_mode,
        language,
        update.clone(),
    );
    let expansion = boolean_override_selector(
        LanguageKey::ProfileExpansion,
        draft.expansion_enabled,
        props.settings.text_expansion_enabled,
        language,
        update.clone(),
        |state, value| state.draft.expansion_enabled = value,
    );
    let capitalize = boolean_override_selector(
        LanguageKey::ProfileAutoCapitalize,
        draft.auto_capitalize,
        props.settings.input.auto_capitalize,
        language,
        update.clone(),
        |state, value| state.draft.auto_capitalize = value,
    );

    let save = props.update_settings.clone();
    let title_key = if index.is_some() {
        LanguageKey::ProfileEdit
    } else {
        LanguageKey::ProfileAdd
    };

    crate::widgets::dialog(
        ContentDialog::new()
            .title(language.text(title_key))
            .content(
                vstack((header_card, mode, expansion, capitalize))
                    .spacing(16.0)
                    .width(520.0),
            )
            .primary_button_text(language.text(LanguageKey::CommonSave))
            .close_button_text(language.text(LanguageKey::CommonCancel))
            .is_primary_button_enabled(valid)
            .is_open(true)
            .on_closed(move |result| {
                if result == ContentDialogResult::Primary && valid {
                    apply_save(&save, index, draft.clone());
                }
                update.call(|mut state| {
                    state.open = false;
                    state
                });
            }),
    )
}

fn apply_save(save: &SettingsUpdater, index: Option<usize>, draft: AppProfile) {
    save.call(move |mut settings| {
        if index.is_some() {
            if let Some(profile) = settings
                .app_profiles
                .iter_mut()
                .find(|profile| profile.executable.eq_ignore_ascii_case(&draft.executable))
            {
                *profile = draft.clone();
            }
        } else {
            settings.app_profiles.push(draft.clone());
        }
        settings
    });
}

fn is_profile_valid(draft: &AppProfile, index: Option<usize>, profiles: &[AppProfile]) -> bool {
    let name = draft.executable.trim();
    !name.is_empty()
        && !name.contains(['\\', '/'])
        && profiles
            .iter()
            .enumerate()
            .all(|(i, p)| index == Some(i) || !p.executable.eq_ignore_ascii_case(name))
}

fn editor_header_card(draft: &AppProfile) -> View {
    let icon_element: View =
        icons::app_icon_uri(draft.executable_path.as_deref(), &draft.executable)
            .and_then(|uri| reactor::Image::new().source(uri).ok())
            .map(|image| image.width(36.0).height(36.0).into())
            .unwrap_or_else(|| {
                text_block(crate::styles::FluentIcon::AllApps.glyph())
                    .font_family("Segoe Fluent Icons, Segoe MDL2 Assets")
                    .font_size(24.0)
                    .foreground(brushes::SECONDARY_TEXT)
                    .width(36.0)
                    .into()
            });

    let app_info = vstack((
        text_block(draft.executable.clone())
            .font_size(15.0)
            .font_weight(reactor::FontWeight::SEMI_BOLD),
        draft
            .executable_path
            .as_ref()
            .map(|path| {
                text_block(path.clone())
                    .font_size(metrics::SETTING_ROW_DESCRIPTION_SIZE)
                    .foreground(brushes::SECONDARY_TEXT)
                    .into()
            })
            .unwrap_or(crate::widgets::empty()),
    ))
    .spacing(2.0);

    border(
        hstack((icon_element, app_info))
            .spacing(12.0)
            .vertical_alignment(VerticalAlignment::Center),
    )
    .padding(12.0)
    .corner_radius(metrics::CARD_RADIUS)
    .border_brush(brushes::CARD_STROKE)
    .border_thickness(reactor::Thickness::uniform(
        metrics::SURFACE_BORDER_THICKNESS,
    ))
    .background(brushes::CARD_BACKGROUND)
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .into()
}

fn language_selector(
    draft: &AppProfile,
    global_mode: LanguageMode,
    language: LanguageConfig,
    update: Updater<EditorState>,
) -> View {
    let global_text = match global_mode {
        LanguageMode::Vietnamese => language.text(LanguageKey::InputModeVietnamese),
        LanguageMode::English => language.text(LanguageKey::InputModeEnglish),
    };
    let inherit_label = language.format(
        LanguageKey::ProfileInheritWithValue,
        &[("value", global_text)],
    );

    let selected = match draft.language_mode {
        Some(LanguageMode::Vietnamese) => 1,
        Some(LanguageMode::English) => 2,
        None => 0,
    };

    enum_select(
        language,
        LanguageKey::ProfileLanguage,
        selected,
        vec![
            inherit_label,
            language.text(LanguageKey::InputModeVietnamese).to_owned(),
            language.text(LanguageKey::InputModeEnglish).to_owned(),
        ],
        move |index| {
            update.call(move |mut state| {
                state.draft.language_mode = match index {
                    1 => Some(LanguageMode::Vietnamese),
                    2 => Some(LanguageMode::English),
                    _ => None,
                };
                state
            });
        },
    )
}

fn boolean_override_selector(
    key: LanguageKey,
    draft_value: Option<bool>,
    global_enabled: bool,
    language: LanguageConfig,
    update: Updater<EditorState>,
    on_change: fn(&mut EditorState, Option<bool>),
) -> View {
    let global_text = if global_enabled {
        language.text(LanguageKey::CommonOn)
    } else {
        language.text(LanguageKey::CommonOff)
    };
    let inherit_label = language.format(
        LanguageKey::ProfileInheritWithValue,
        &[("value", global_text)],
    );

    bool_select(language, key, inherit_label, draft_value, move |value| {
        update.call(move |mut state| {
            on_change(&mut state, value);
            state
        });
    })
}

fn enum_select(
    language: LanguageConfig,
    key: LanguageKey,
    selected: i32,
    options: Vec<String>,
    callback: impl Fn(i32) + 'static,
) -> View {
    select_row(SelectRowProps {
        content: RowContent::new(
            Some(profile_setting_icon(key).into()),
            language.text(key),
            language.text(LanguageKey::ProfileInherit),
        ),
        automation_name: language.text(key).to_owned(),
        options,
        selected_index: selected,
        enabled: true,
        control_key: None,
        density: RowDensity::Normal,
        on_selection_changed: Some(Callback::new(callback)),
    })
}

fn profile_setting_icon(key: LanguageKey) -> Symbol {
    match key {
        LanguageKey::ProfileLanguage => Symbol::Keyboard,
        LanguageKey::ProfileExpansion => Symbol::Edit,
        LanguageKey::ProfileAutoCapitalize => Symbol::Font,
        _ => Symbol::Document,
    }
}

fn bool_select(
    language: LanguageConfig,
    key: LanguageKey,
    inherit_label: String,
    value: Option<bool>,
    callback: impl Fn(Option<bool>) + 'static,
) -> View {
    enum_select(
        language,
        key,
        value.map(|value| if value { 1 } else { 2 }).unwrap_or(0),
        vec![
            inherit_label,
            language.text(LanguageKey::CommonOn).to_owned(),
            language.text(LanguageKey::CommonOff).to_owned(),
        ],
        move |index| {
            callback(match index {
                1 => Some(true),
                2 => Some(false),
                _ => None,
            })
        },
    )
}
