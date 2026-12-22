//! User actions for update availability and installation states.

use crate::widgets::button;
use reactor::{Symbol, View};
use vibekey_localization::{LanguageConfig, LanguageKey};

#[cfg(feature = "standalone-distribution")]
use crate::state::UpdateOperation;
use crate::state::{UpdateAvailability, UpdateDelivery};

use super::super::super::PageContext;

const RELEASES_URL: &str = "https://github.com/2techy/vibe-key/releases";

pub(super) fn release_notes_action(language: LanguageConfig) -> View {
    button(language.text(LanguageKey::SupportReleaseNotes))
        .style(reactor::ButtonStyle::TextLink)
        .on_click(|| crate::effects::open_url(RELEASES_URL))
        .into()
}

pub(super) fn update_action(language: LanguageConfig, props: &PageContext) -> View {
    #[cfg(feature = "standalone-distribution")]
    if let Some(action) = operation_action(language, &props.update_state.snapshot.operation) {
        return action;
    }
    match &props.update_state.snapshot.availability {
        UpdateAvailability::Checking => {
            button(language.text(LanguageKey::AboutVersionCheckingButton))
                .is_enabled(false)
                .into()
        }
        UpdateAvailability::Available { .. } => {
            delivery_action(language, AvailabilityAction::Download)
        }
        UpdateAvailability::UpToDate => delivery_action(language, AvailabilityAction::Refresh),
        UpdateAvailability::Error => crate::widgets::icon_button(
            language.text(LanguageKey::AboutVersionRetry),
            Symbol::Refresh,
        )
        .on_click(crate::effects::check_updates)
        .into(),
        UpdateAvailability::Unknown | UpdateAvailability::Unavailable => {
            delivery_action(language, AvailabilityAction::Check)
        }
    }
}

#[derive(Clone, Copy)]
enum AvailabilityAction {
    Download,
    Refresh,
    Check,
}

fn delivery_action(language: LanguageConfig, _action: AvailabilityAction) -> View {
    match UpdateDelivery::current() {
        #[cfg(feature = "standalone-distribution")]
        UpdateDelivery::Installer => installer_action(language, _action),
        #[cfg(feature = "msix-distribution")]
        UpdateDelivery::MicrosoftStore => crate::widgets::icon_button(
            language.text(LanguageKey::AboutVersionOpenStore),
            Symbol::World,
        )
        .on_click(|| crate::effects::open_url(vibekey_settings::STORE_PRODUCT_URI))
        .into(),
    }
}

#[cfg(feature = "standalone-distribution")]
fn installer_action(language: LanguageConfig, action: AvailabilityAction) -> View {
    match action {
        AvailabilityAction::Download => crate::widgets::icon_button(
            language.text(LanguageKey::AboutVersionDownload),
            Symbol::Download,
        )
        .on_click(crate::effects::run_update_action)
        .into(),
        AvailabilityAction::Refresh => crate::widgets::icon_button(
            language.text(LanguageKey::AboutVersionCheckAgain),
            Symbol::Refresh,
        )
        .on_click(crate::effects::check_updates)
        .into(),
        AvailabilityAction::Check => crate::widgets::icon_button(
            language.text(LanguageKey::AboutVersionCheck),
            Symbol::Refresh,
        )
        .on_click(crate::effects::check_updates)
        .automation_name(language.text(LanguageKey::AboutVersionCheckAutomation))
        .into(),
    }
}

#[cfg(feature = "standalone-distribution")]
fn operation_action(language: LanguageConfig, operation: &UpdateOperation) -> Option<View> {
    match operation {
        UpdateOperation::Idle => None,
        UpdateOperation::Downloading { .. } => Some(
            button(language.text(LanguageKey::AboutVersionDownloadingButton))
                .is_enabled(false)
                .into(),
        ),
        UpdateOperation::ReadyToInstall => Some(
            button(language.text(LanguageKey::AboutVersionInstall))
                .on_click(crate::effects::run_update_action)
                .into(),
        ),
        UpdateOperation::WaitingForRuntime | UpdateOperation::LaunchingInstaller => Some(
            button(language.text(LanguageKey::AboutVersionInstall))
                .is_enabled(false)
                .into(),
        ),
        UpdateOperation::ConfirmForceExit => Some(
            button(language.text(LanguageKey::AboutVersionForceExitInstall))
                .on_click(crate::effects::force_exit_and_install)
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_notes_uses_canonical_repository() {
        assert!(RELEASES_URL.ends_with("/vibe-key/releases"));
    }
}
