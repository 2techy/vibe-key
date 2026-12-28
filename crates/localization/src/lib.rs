//! Platform-independent typed UI strings for English and Vietnamese.
//!
//! Catalogs are generated at build time from `locales/*.yaml` into fixed
//! arrays indexed by [`LanguageKey`]. Lookup lives on [`LanguageConfig`].
//!
//! Platform crates supply the system-language flag when resolving
//! [`AppLanguage::System`] through [`LanguageConfig::from_system_language`].

use vibekey_settings::AppLanguage;

include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

macro_rules! language_keys {
    ($($variant:ident => $value:literal),+ $(,)?) => {
        /// Stable key for a localized UI string.
        ///
        /// Variant order must match `locales/en.yaml` so
        /// `key as usize` indexes the generated `EN` / `VI` arrays.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum LanguageKey { $($variant),+ }

        impl LanguageKey {
            /// Every declared key in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Dotted catalog identifier, for example `"nav.general"`.
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $value),+ }
            }
        }
    };
}

language_keys! {
    CommonOn => "common.on",
    CommonOff => "common.off",
    CommonDisabled => "common.disabled",
    CommonCurrent => "common.current",
    CommonSave => "common.save",
    CommonCancel => "common.cancel",
    CommonDelete => "common.delete",
    CommonEdit => "common.edit",
    CommonImport => "common.import",
    CommonExport => "common.export",
    CommonClose => "common.close",
    CommonReplace => "common.replace",
    CommonOpen => "common.open",
    CommonSelect => "common.select",
    CommonReset => "common.reset",
    CommonClear => "common.clear",
    NavGeneral => "nav.general",
    NavInput => "nav.input",
    NavProfiles => "nav.profiles",
    NavShortcuts => "nav.shortcuts",
    NavTextExpansion => "nav.text_expansion",
    NavAppearance => "nav.appearance",
    NavSupport => "nav.support",
    NavFeedback => "nav.feedback",
    FeedbackDescription => "feedback.description",
    FeedbackAboutDescription => "feedback.about_description",
    FeedbackEmailAutomation => "feedback.email_automation",
    FeedbackFeature => "feedback.feature",
    FeedbackBug => "feedback.bug",
    FeedbackHelp => "feedback.help",
    FeedbackOther => "feedback.other",
    GeneralSubtitle => "general.subtitle",
    GeneralQuickGroup => "general.quick.group",
    GeneralSettingsGroup => "general.settings.group",
    GeneralShortcutsGroup => "general.shortcuts.group",
    GeneralInputSummary => "general.summary.input",
    GeneralTextExpansionSummary => "general.summary.text_expansion",
    GeneralShortcutsSummary => "general.summary.shortcuts",
    GeneralShortcutsSummaryDisabled => "general.summary.shortcuts_disabled",
    GeneralProfilesSummary => "general.summary.profiles",
    GeneralProfilesSummaryEmpty => "general.summary.profiles_empty",
    GeneralAppearanceSummary => "general.summary.appearance",
    GeneralOpenPageAutomation => "general.open_page_automation",
    GeneralStartupGroup => "general.startup.group",
    GeneralStartWindows => "general.startup.start_windows",
    GeneralStartWindowsAutomation => "general.startup.start_windows_automation",
    GeneralStartupDescription => "general.startup.description",
    GeneralStartupDisabledByUser => "general.startup.disabled_by_user",
    GeneralStartupDisabledByPolicy => "general.startup.disabled_by_policy",
    GeneralStartupUnknown => "general.startup.unknown",
    GeneralStartupRepairTitle => "general.startup.repair_title",
    GeneralStartupRepairDescription => "general.startup.repair_description",
    GeneralOpenSettings => "general.startup.open_settings",
    GeneralOpenSettingsDescription => "general.startup.open_settings_desc",
    GeneralOpenSettingsAutomation => "general.startup.open_settings_automation",
    GeneralAutoUpdate => "general.startup.auto_update",
    GeneralAutoUpdateDescription => "general.startup.auto_update_desc",
    GeneralAutoUpdateAutomation => "general.startup.auto_update_automation",
    InputSubtitle => "input.subtitle",
    InputModeGroup => "input.mode.group",
    InputVietnameseGroup => "input.vietnamese.group",
    InputAssistanceGroup => "input.assistance.group",
    InputModeTitle => "input.mode.title",
    InputModeVietnamese => "input.mode.vietnamese",
    InputModeEnglish => "input.mode.english",
    InputModeVietnameseDescription => "input.mode.vietnamese_description",
    InputModeEnglishDescription => "input.mode.english_description",
    InputModeAutomation => "input.mode.automation",
    InputEncodingTitle => "input.encoding.title",
    InputEncodingDescription => "input.encoding.description",
    InputEncodingAutomation => "input.encoding.automation",
    InputTypingMethodTitle => "input.typing_method.title",
    InputTypingMethodSimpleTelex => "input.typing_method.simple_telex",
    InputTypingMethodTelexDescription => "input.typing_method.telex_description",
    InputTypingMethodSimpleDescription => "input.typing_method.simple_description",
    InputTypingMethodVniDescription => "input.typing_method.vni_description",
    InputTypingMethodAutomation => "input.typing_method.automation",
    InputTonePlacementTitle => "input.tone_placement.title",
    InputTonePlacementTraditional => "input.tone_placement.traditional",
    InputTonePlacementModern => "input.tone_placement.modern",
    InputTonePlacementTraditionalDescription => "input.tone_placement.traditional_description",
    InputTonePlacementModernDescription => "input.tone_placement.modern_description",
    InputTonePlacementAutomation => "input.tone_placement.automation",
    InputAutoCapitalizeTitle => "input.auto_capitalize.title",
    InputAutoCapitalizeDescription => "input.auto_capitalize.description",
    InputAutoCapitalizeAutomation => "input.auto_capitalize.automation",
    InputSmartRestoreTitle => "input.smart_restore.title",
    InputSmartRestoreDescription => "input.smart_restore.description",
    InputSmartRestoreAutomation => "input.smart_restore.automation",
    ProfilesTitle => "profiles.title",
    ProfilesSubtitle => "profiles.subtitle",
    ProfilesGroup => "profiles.group",
    ProfileAdd => "profiles.add",
    ProfileAddRunning => "profiles.add_running",
    ProfileAddManual => "profiles.add_manual",
    ProfileAddChooserTitle => "profiles.add_chooser.title",
    ProfileAddChooserDescription => "profiles.add_chooser.description",
    ProfileAddChooserRunning => "profiles.add_chooser.running",
    ProfileAddChooserRunningDescription => "profiles.add_chooser.running_description",
    ProfileAddChooserBrowse => "profiles.add_chooser.browse",
    ProfileAddChooserBrowseDescription => "profiles.add_chooser.browse_description",
    ProfileAddChooserManual => "profiles.add_chooser.manual",
    ProfileAddChooserManualDescription => "profiles.add_chooser.manual_description",
    ProfileBrowse => "profiles.browse",
    ProfileEdit => "profiles.edit",
    ProfileEmpty => "profiles.empty",
    ProfileEmptyDescription => "profiles.empty_description",
    ProfileInherit => "profiles.inherit",
    ProfileInheritAll => "profiles.inherit_all",
    ProfileInheritWithValue => "profiles.inherit_with_value",
    ProfileExecutable => "profiles.executable",
    ProfileLanguage => "profiles.language",
    ProfileExpansion => "profiles.expansion",
    ProfileAutoCapitalize => "profiles.auto_capitalize",
    ProfileSearchTitle => "profiles.search.title",
    ProfileSearchDescription => "profiles.search.description",
    ProfileSearchPlaceholder => "profiles.search.placeholder",
    ProfileSearchAutomation => "profiles.search.automation",
    ProfileDeleteTitle => "profiles.delete.title",
    ProfileDeleteDescription => "profiles.delete.description",
    ProfileNoResultsTitle => "profiles.no_results.title",
    ProfileNoResultsDescription => "profiles.no_results.description",
    ProfileEmptyAutomation => "profiles.empty.automation",
    ProfileNoResultsAutomation => "profiles.no_results.automation",
    ProfilePickerTitle => "profiles.picker.title",
    ProfilePickerDescription => "profiles.picker.description",
    ProfilePickerSearch => "profiles.picker.search",
    ProfilePickerEmpty => "profiles.picker.empty",
    ProfilePickerAdd => "profiles.picker.add",
    ProfilePickerSelected => "profiles.picker.selected",
    ShortcutsSubtitle => "shortcuts.subtitle",
    ShortcutsGroup => "shortcuts.group",
    ShortcutsSwitchTitle => "shortcuts.switch.title",
    ShortcutsSwitchDescription => "shortcuts.switch.description",
    ShortcutsSwitchAutomation => "shortcuts.switch.automation",
    ShortcutsOpenSettingsTitle => "shortcuts.open_settings.title",
    ShortcutsOpenSettingsDescription => "shortcuts.open_settings.description",
    ShortcutsOpenSettingsAutomation => "shortcuts.open_settings.automation",
    ShortcutsRestoreRawTitle => "shortcuts.restore_raw.title",
    ShortcutsRestoreRawDescription => "shortcuts.restore_raw.description",
    ShortcutsRestoreRawAutomation => "shortcuts.restore_raw.automation",
    ShortcutsMasterSwitchTitle => "shortcuts.master_switch.title",
    ShortcutsQuickDisableTitle => "shortcuts.quick_disable.title",
    ShortcutsRecorderTitle => "shortcuts.recorder.title",
    ShortcutsRecorderDescription => "shortcuts.recorder.description",
    ShortcutsRecorderConflict => "shortcuts.recorder.conflict",
    ShortcutsRecorderSystemConflict => "shortcuts.recorder.system_conflict",
    ShortcutsRecorderUnavailable => "shortcuts.recorder.unavailable",
    AppearanceSubtitle => "appearance.subtitle",
    AppearancePersonalizationGroup => "appearance.personalization.group",
    AppearanceThemeTitle => "appearance.theme.title",
    AppearanceThemeDescription => "appearance.theme.description",
    AppearanceThemeSystem => "appearance.theme.system",
    AppearanceThemeLight => "appearance.theme.light",
    AppearanceThemeDark => "appearance.theme.dark",
    AppearanceThemeAutomation => "appearance.theme.automation",
    AppearanceLanguageTitle => "appearance.language.title",
    AppearanceLanguageDescription => "appearance.language.description",
    AppearanceLanguageSystem => "appearance.language.system",
    AppearanceLanguageEnglish => "appearance.language.english",
    AppearanceLanguageVietnamese => "appearance.language.vietnamese",
    AppearanceLanguageAutomation => "appearance.language.automation",
    AppearanceTrayGroup => "appearance.tray.group",
    AppearanceTrayStyleTitle => "appearance.tray.style_title",
    AppearanceTrayStyleDescription => "appearance.tray.style_description",
    AppearanceTrayStyleModern => "appearance.tray.style_modern",
    AppearanceTrayStyleClassic => "appearance.tray.style_classic",
    AppearanceTrayStyleAutomation => "appearance.tray.style_automation",
    AppearanceTrayStatusTitle => "appearance.tray.status_title",
    AppearanceTrayStatusDescription => "appearance.tray.status_description",
    AppearanceTrayStatusAutomation => "appearance.tray.status_automation",
    AboutTagline => "about.tagline",
    AboutSubtitle => "about.subtitle",
    AboutInfoGroup => "about.info.group",
    AboutVersionTitle => "about.version.title",
    AboutVersionCurrent => "about.version.current",
    AboutVersionCheck => "about.version.check",
    AboutVersionCheckAutomation => "about.version.check_automation",
    AboutVersionChecking => "about.version.checking",
    AboutVersionCheckingButton => "about.version.checking_button",
    AboutVersionLatest => "about.version.latest",
    AboutVersionCheckAgain => "about.version.check_again",
    AboutVersionAvailable => "about.version.available",
    AboutVersionDownload => "about.version.download",
    AboutVersionDownloading => "about.version.downloading",
    AboutVersionDownloadingButton => "about.version.downloading_button",
    AboutVersionReady => "about.version.ready",
    AboutVersionInstall => "about.version.install",
    AboutVersionError => "about.version.error",
    AboutVersionRetry => "about.version.retry",
    AboutVersionStore => "about.version.store",
    AboutVersionStoreAvailable => "about.version.store_available",
    AboutVersionOpenStore => "about.version.open_store",
    AboutLegacyTitle => "about.legacy.title",
    AboutLegacyDescription => "about.legacy.description",
    AboutLegacyOpenApps => "about.legacy.open_apps",
    AboutAuthorTitle => "about.author.title",
    AboutOpenGithub => "about.author.open_github",
    AboutVersionWaitingForRuntimeExit => "about.version.waiting_for_runtime_exit",
    AboutVersionConfirmForceExit => "about.version.confirm_force_exit",
    AboutVersionForceExitInstall => "about.version.force_exit_install",
    AboutVersionLaunchingInstaller => "about.version.launching_installer",
    AboutVersionConfirmForceExitTitle => "about.version.confirm_force_exit_title",
    AboutVersionConfirmForceExitMsg1 => "about.version.confirm_force_exit_msg1",
    AboutVersionConfirmForceExitMsg2 => "about.version.confirm_force_exit_msg2",
    SupportSubtitle => "support.subtitle",
    SupportUpdatesGroup => "support.updates.group",
    SupportLastCheckedNever => "support.updates.last_checked_never",
    SupportLastChecked => "support.updates.last_checked",
    SupportReleaseNotes => "support.updates.release_notes",
    SupportUpToDateTitle => "support.updates.up_to_date_title",
    SupportAvailableTitle => "support.updates.available_title",
    SupportUnavailableTitle => "support.updates.unavailable_title",
    SupportDiagnosticsGroup => "support.diagnostics.group",
    SupportDiagnosticsTitle => "support.diagnostics.title",
    SupportDiagnosticsDescription => "support.diagnostics.description",
    SupportDiagnosticsAutomation => "support.diagnostics.automation",
    SupportDiagnosticsDetails => "support.diagnostics.details",
    SupportDiagnosticsRetention => "support.diagnostics.retention",
    SupportDiagnosticsOpenFolder => "support.diagnostics.open_folder",
    SupportDiagnosticsClear => "support.diagnostics.clear",
    SupportCompatibilityDegradedTitle => "support.compatibility.degraded_title",
    SupportCompatibilityDegradedMessage => "support.compatibility.degraded_message",
    SupportCompatibilityFailedTitle => "support.compatibility.failed_title",
    SupportCompatibilityFailedMessage => "support.compatibility.failed_message",
    SupportReportTitle => "support.report.title",
    SupportReportDescription => "support.report.description",
    SupportReportGenerate => "support.report.generate",
    SupportReportCreatedTitle => "support.report.created_title",
    SupportReportCreatedMessage => "support.report.created_message",
    SupportReportEmptyTitle => "support.report.empty_title",
    SupportReportEmptyMessage => "support.report.empty_message",
    SupportDataClearedTitle => "support.diagnostics.cleared_title",
    SupportDataClearedMessage => "support.diagnostics.cleared_message",
    SupportOperationErrorTitle => "support.operation.error_title",
    SupportOperationErrorMessage => "support.operation.error_message",
    SupportProductGroup => "support.product.group",
    SupportProductTitle => "support.product.title",
    TrayUpdateTitle => "tray.update.title",
    TrayUpdateMessage => "tray.update.message",
    TrayOpenSettings => "tray.menu.open_settings",
    TrayCheckUpdates => "tray.menu.check_updates",
    TrayOpenStore => "tray.menu.open_store",
    TrayQuit => "tray.menu.quit",
    TrayDisableVietnamese => "tray.menu.disable_vietnamese",
    TrayEnableVietnamese => "tray.menu.enable_vietnamese",
    TrayTipVietnamese => "tray.tip.vietnamese",
    TrayTipEnglish => "tray.tip.english",
    RuntimeAlreadyRunningTitle => "runtime.already_running.title",
    RuntimeAlreadyRunningMessage => "runtime.already_running.message",
    TextEnabledTitle => "text_expansion.enabled.title",
    TextEnabledDescription => "text_expansion.enabled.description",
    TextEnabledAutomation => "text_expansion.enabled.automation",
    TextTransferTitle => "text_expansion.transfer.title",
    TextTransferDescription => "text_expansion.transfer.description",
    TextImportPreviewTitle => "text_expansion.import.preview_title",
    TextImportPreviewMessage => "text_expansion.import.preview_message",
    TextImportOverwrite => "text_expansion.import.overwrite",
    TextImportSkip => "text_expansion.import.skip",
    TextImportSuccessTitle => "text_expansion.import.success_title",
    TextImportSuccessMessage => "text_expansion.import.success_message",
    TextExportSuccessTitle => "text_expansion.export.success_title",
    TextExportSuccessMessage => "text_expansion.export.success_message",
    TextTransferErrorTitle => "text_expansion.transfer.error_title",
    TextTransferErrorMessage => "text_expansion.transfer.error_message",
    TextSearchPlaceholder => "text_expansion.search.placeholder",
    TextSearchAutomation => "text_expansion.search.automation",
    TextAdd => "text_expansion.add",
    TextSearchTitle => "text_expansion.search.title",
    TextSearchDescription => "text_expansion.search.description",
    TextListGroup => "text_expansion.list.group",
    TextDeleteTitle => "text_expansion.delete.title",
    TextDeleteDescription => "text_expansion.delete.description",
    TextPageTitle => "text_expansion.page.title",
    TextPageSubtitle => "text_expansion.page.subtitle",
    TextManageGroup => "text_expansion.manage.group",
    TextEditorNew => "text_expansion.editor.new",
    TextEditorEdit => "text_expansion.editor.edit",
    TextEditorShortcut => "text_expansion.editor.shortcut",
    TextEditorShortcutPlaceholder => "text_expansion.editor.shortcut_placeholder",
    TextEditorValue => "text_expansion.editor.value",
    TextEditorValuePlaceholder => "text_expansion.editor.value_placeholder",
    TextEditorErrorAutomation => "text_expansion.editor.error_automation",
    TextEditorDescription => "text_expansion.editor.description",
    TextEmptyTitle => "text_expansion.empty.title",
    TextEmptyDescription => "text_expansion.empty.description",
    TextNoResultsTitle => "text_expansion.no_results.title",
    TextNoResultsDescription => "text_expansion.no_results.description",
    TextEmptyAutomation => "text_expansion.empty.automation",
    TextNoResultsAutomation => "text_expansion.no_results.automation",
    ValidationEmptyShortcut => "validation.empty_shortcut",
    ValidationEmptyValue => "validation.empty_value",
    ValidationShortcutTooLong => "validation.shortcut_too_long",
    ValidationShortcutUnsupported => "validation.shortcut_unsupported",
    ValidationValueTooLong => "validation.value_too_long",
    ValidationValueMultiline => "validation.value_multiline",
    ValidationDuplicateShortcut => "validation.duplicate_shortcut",
}

/// Language selected after resolving [`AppLanguage`] against the system UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvedLanguage {
    English,
    Vietnamese,
}

/// Lookup handle for the active UI language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageConfig {
    language: ResolvedLanguage,
}

impl LanguageConfig {
    /// Resolves `preference` with an explicit system-language flag.
    ///
    /// Platform crates detect whether the system UI is Vietnamese and pass that
    /// flag here. This crate stays free of platform APIs.
    pub const fn from_system_language(preference: AppLanguage, system_is_vietnamese: bool) -> Self {
        let language = match preference {
            AppLanguage::Vietnamese => ResolvedLanguage::Vietnamese,
            AppLanguage::System if system_is_vietnamese => ResolvedLanguage::Vietnamese,
            AppLanguage::System | AppLanguage::English => ResolvedLanguage::English,
        };
        Self { language }
    }

    /// Builds a config from an already resolved language.
    pub const fn from_resolved(language: ResolvedLanguage) -> Self {
        Self { language }
    }

    /// Returns the language this config will look up.
    pub const fn resolved(self) -> ResolvedLanguage {
        self.language
    }

    /// Returns the localized string for `key`.
    ///
    /// Both catalogs contain every [`LanguageKey`]; build.rs rejects mismatched
    /// YAML before compilation, so this is a direct array index.
    pub fn text(self, key: LanguageKey) -> &'static str {
        let index = key as usize;
        match self.language {
            ResolvedLanguage::English => EN[index],
            ResolvedLanguage::Vietnamese => VI[index],
        }
    }

    /// Formats `key` by replacing `{name}` placeholders with `values`.
    ///
    /// When `values` is empty, returns the same string as [`Self::text`].
    pub fn format(self, key: LanguageKey, values: &[(&str, &str)]) -> String {
        if values.is_empty() {
            return self.text(key).to_owned();
        }
        let mut output = self.text(key).to_owned();
        for (name, value) in values {
            output = output.replace(&format!("{{{name}}}"), value);
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_key_order_matches_enum_and_all_keys_resolve_non_empty() {
        key_order_matches_enum();
        all_keys_resolve_non_empty();
    }

    fn key_order_matches_enum() {
        let enum_keys: Vec<&str> = LanguageKey::ALL.iter().map(|key| key.as_str()).collect();
        assert_eq!(KEY_ORDER.as_slice(), enum_keys.as_slice());
    }

    fn all_keys_resolve_non_empty() {
        assert_eq!(EN.len(), LanguageKey::ALL.len());
        assert_eq!(VI.len(), LanguageKey::ALL.len());
        let english = LanguageConfig::from_resolved(ResolvedLanguage::English);
        let vietnamese = LanguageConfig::from_resolved(ResolvedLanguage::Vietnamese);
        for key in LanguageKey::ALL {
            assert!(
                !english.text(*key).is_empty(),
                "empty English string for {}",
                key.as_str()
            );
            assert!(
                !vietnamese.text(*key).is_empty(),
                "empty Vietnamese string for {}",
                key.as_str()
            );
        }
    }

    #[test]
    fn cases_preferences_resolve_with_english_fallback_and_format_replaces_multiple_placeholders() {
        preferences_resolve_with_english_fallback();
        format_replaces_multiple_placeholders();
    }

    fn preferences_resolve_with_english_fallback() {
        assert_eq!(
            LanguageConfig::from_system_language(AppLanguage::System, false).resolved(),
            ResolvedLanguage::English
        );
        assert_eq!(
            LanguageConfig::from_system_language(AppLanguage::System, true).resolved(),
            ResolvedLanguage::Vietnamese
        );
        assert_eq!(
            LanguageConfig::from_system_language(AppLanguage::English, true).resolved(),
            ResolvedLanguage::English
        );
    }

    fn format_replaces_multiple_placeholders() {
        let language = LanguageConfig::from_resolved(ResolvedLanguage::English);
        let formatted = language.format(
            LanguageKey::AboutVersionAvailable,
            &[("available", "2.0.0"), ("current", "1.0.0")],
        );
        assert_eq!(
            formatted,
            "Version 2.0.0 is available. Current version: 1.0.0."
        );
    }

    #[test]
    fn format_with_empty_values_returns_text() {
        let language = LanguageConfig::from_resolved(ResolvedLanguage::English);
        assert_eq!(
            language.format(LanguageKey::CommonOn, &[]),
            language.text(LanguageKey::CommonOn)
        );
    }
}
