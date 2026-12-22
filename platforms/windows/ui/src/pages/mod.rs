//! Settings routes, page context, and active-page rendering.

pub(crate) mod appearance;
pub(crate) mod general;
pub(crate) mod input;
pub(crate) mod profiles;
pub(crate) mod shortcuts;
pub(crate) mod support;
pub(crate) mod text_expansion;

use crate::hooks::{RenderCx, SetState, SettingsUpdater};
use crate::state::{DiagnosticsActionState, TextExpansionTransferState, UpdateViewState};
use crate::styles::FluentIcon;
use reactor::{Callback, Icon, NavigationViewItem, View};
use vibekey_localization::{LanguageConfig, LanguageKey, ResolvedLanguage};
use vibekey_settings::{AppSettings, ShortcutAction};
use vibekey_windows_runtime::StartupState;

/// Stable route identity for every Settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppPage {
    General,
    Input,
    Profiles,
    Shortcuts,
    TextExpansion,
    Appearance,
    Support,
}

impl AppPage {
    #[cfg(test)]
    const ALL: [Self; 7] = [
        Self::General,
        Self::Input,
        Self::Profiles,
        Self::Shortcuts,
        Self::TextExpansion,
        Self::Appearance,
        Self::Support,
    ];

    const VISIBLE: [Self; 7] = [
        Self::General,
        Self::Input,
        Self::Profiles,
        Self::TextExpansion,
        Self::Shortcuts,
        Self::Appearance,
        Self::Support,
    ];

    pub(crate) const fn tag(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Input => "input",
            Self::Profiles => "profiles",
            Self::Shortcuts => "shortcuts",
            Self::TextExpansion => "text-expansion",
            Self::Appearance => "appearance",
            Self::Support => "support",
        }
    }

    pub(crate) fn label(self, language: LanguageConfig) -> &'static str {
        match self {
            Self::General => language.text(LanguageKey::NavGeneral),
            Self::Input => language.text(LanguageKey::NavInput),
            Self::Profiles => language.text(LanguageKey::NavProfiles),
            Self::Shortcuts => language.text(LanguageKey::NavShortcuts),
            Self::TextExpansion => language.text(LanguageKey::NavTextExpansion),
            Self::Appearance => language.text(LanguageKey::NavAppearance),
            Self::Support => language.text(LanguageKey::NavSupport),
        }
    }

    pub(crate) fn icon(self) -> Icon {
        self.fluent_icon().into()
    }
    pub(crate) fn fluent_icon(self) -> FluentIcon {
        match self {
            Self::General => FluentIcon::Settings,
            Self::Input => FluentIcon::Keyboard,
            Self::Profiles => FluentIcon::AllApps,
            Self::Shortcuts => FluentIcon::Shortcuts,
            Self::TextExpansion => FluentIcon::QuickNote,
            Self::Appearance => FluentIcon::Personalize,
            Self::Support => FluentIcon::Support,
        }
    }

    pub(crate) fn from_tag(tag: &str) -> Self {
        let route = tag.split_once(':').map_or(tag, |(route, _)| route);
        match route {
            "input" => Self::Input,
            "profiles" => Self::Profiles,
            "shortcuts" => Self::Shortcuts,
            "text-expansion" => Self::TextExpansion,
            "appearance" => Self::Appearance,
            "about" | "compatibility" | "support" => Self::Support,
            _ => Self::General,
        }
    }

    pub(crate) fn navigation_tag(self, language: LanguageConfig) -> String {
        let locale = match language.resolved() {
            ResolvedLanguage::English => "en",
            ResolvedLanguage::Vietnamese => "vi",
        };
        format!("{}:{locale}", self.tag())
    }

    pub(crate) fn navigation_items(self, language: LanguageConfig) -> [View; 7] {
        Self::VISIBLE.map(|page| {
            NavigationViewItem::new()
                .content(page.label(language))
                .is_selected(page == self)
                .tag(page.navigation_tag(language))
                .icon(page.icon())
                .into()
        })
    }

    pub(crate) fn render(self, context: &PageContext, cx: &mut RenderCx) -> View {
        cx.page(self as usize);
        match self {
            Self::General => general::general_page(context, cx),
            Self::Input => input::input_page(context, cx),
            Self::Profiles => profiles::profiles_page(context, cx),
            Self::Shortcuts => shortcuts::shortcuts_page(context, cx),
            Self::TextExpansion => text_expansion::text_expansion_page(context, cx),
            Self::Appearance => appearance::appearance_page(context, cx),
            Self::Support => support::support_page(context, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AppPage;
    use crate::styles::FluentIcon;

    #[test]
    fn cases_page_tags_round_trip_and_unknown_page_tag_falls_back_to_general() {
        page_tags_round_trip();
        unknown_page_tag_falls_back_to_general();
    }

    fn page_tags_round_trip() {
        for page in AppPage::ALL {
            assert_eq!(AppPage::from_tag(page.tag()), page);
        }
    }

    fn unknown_page_tag_falls_back_to_general() {
        assert_eq!(AppPage::from_tag("unknown"), AppPage::General);
    }

    #[test]
    fn cases_localized_page_tags_route_to_the_same_page_and_text_expansion_is_visible_in_navigation()
     {
        localized_page_tags_route_to_the_same_page();
        text_expansion_is_visible_in_navigation();
    }

    fn localized_page_tags_route_to_the_same_page() {
        for page in AppPage::ALL {
            for locale in ["en", "vi"] {
                assert_eq!(AppPage::from_tag(&format!("{}:{locale}", page.tag())), page);
            }
        }
    }

    fn text_expansion_is_visible_in_navigation() {
        assert!(AppPage::VISIBLE.contains(&AppPage::TextExpansion));
    }

    #[test]
    fn visible_navigation_has_the_expected_order() {
        assert_eq!(
            AppPage::VISIBLE,
            [
                AppPage::General,
                AppPage::Input,
                AppPage::Profiles,
                AppPage::TextExpansion,
                AppPage::Shortcuts,
                AppPage::Appearance,
                AppPage::Support,
            ]
        );
        assert_eq!(AppPage::Input.icon(), FluentIcon::Keyboard.as_icon());
        assert_eq!(AppPage::Shortcuts.icon(), FluentIcon::Shortcuts.as_icon());
        assert_eq!(AppPage::Profiles.icon(), FluentIcon::AllApps.as_icon());
        assert_eq!(AppPage::Support.icon(), FluentIcon::Support.as_icon());
        assert_eq!(AppPage::from_tag("shortcuts"), AppPage::Shortcuts);
    }
}

/// Immutable render snapshot and typed update handles supplied to a page.
///
/// Pages may update settings, navigate, or emit presentation effects, but do
/// not receive native Windows adapter handles.
#[derive(Clone)]
pub(crate) struct PageContext {
    pub(crate) settings: AppSettings,
    pub(crate) update_settings: SettingsUpdater,
    pub(crate) navigate: SetState<AppPage>,
    pub(crate) open_shortcut_recorder: Callback<ShortcutAction>,
    pub(crate) update_state: UpdateViewState,
    pub(crate) startup_state: StartupState,
    pub(crate) startup_repair_open: bool,
    pub(crate) set_startup_repair_open: SetState<bool>,
    pub(crate) language: LanguageConfig,
    pub(crate) text_expansion_transfer_state: TextExpansionTransferState,
    pub(crate) set_text_expansion_transfer_state: SetState<TextExpansionTransferState>,
    pub(crate) diagnostics_action_state: DiagnosticsActionState,
    pub(crate) compatibility_state: crate::state::CompatibilityViewState,
    #[cfg(feature = "msix-distribution")]
    pub(crate) legacy_install_detected: bool,
}
