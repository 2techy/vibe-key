//! Settings window shell, navigation, reducers, and persistence effects.

mod shortcut_recorder;

use crate::hooks::{RenderCx, SettingsUpdater};
use crate::settings_edit::SettingsView;
use crate::widgets::{grid, hstack, text_block};
use reactor::{
    FontWeight, GridLength, HorizontalAlignment, Image, NavigationView,
    NavigationViewBackButtonVisible, NavigationViewPaneDisplayMode, TitleBar, VerticalAlignment,
    View, WindowTheme,
};
use vibekey_settings::{SettingsSnapshot, ThemeMode};
use vibekey_windows_runtime::{StartupState, language_config};

use crate::assets;
use crate::pages::{AppPage, PageContext};
use crate::state::{CompatibilityViewState, DiagnosticsActionState, TextExpansionTransferState};
use crate::styles::metrics;

/// Product title shared by the native window and custom title bar.
pub(crate) const WINDOW_TITLE: &str = "VibeKey";

/// Mounts the Settings navigation shell from the initial persisted snapshot.
pub(crate) fn app_shell(
    cx: &mut RenderCx,
    initial_settings: &SettingsSnapshot,
    _legacy_install_detected: bool,
) -> View {
    let (page, navigate) = cx.use_state(initial_page());
    let (settings_view, reconcile_settings) = cx.use_reducer(SettingsView::new(initial_settings));
    let update_settings = SettingsUpdater(reconcile_settings.clone());
    let settings = settings_view.settings;
    let recorder = shortcut_recorder::ShortcutRecorder::mount(cx, page, &settings);
    let (update_state, set_update_state) = cx.use_state(crate::effects::update_view_state());
    let (startup_state, set_startup_state) = cx.use_state(StartupState::Disabled);
    let (startup_repair_open, set_startup_repair_open) = cx.use_state(false);
    let (text_expansion_transfer_state, set_text_expansion_transfer_state) =
        cx.use_state(TextExpansionTransferState::default());
    let (diagnostics_action_state, set_diagnostics_action_state) =
        cx.use_state(DiagnosticsActionState::default());
    let (compatibility_state, set_compatibility_state) =
        cx.use_state(CompatibilityViewState::default());
    crate::effects::register_settings_updater(reconcile_settings);
    crate::effects::register_update_state_updater(set_update_state);
    crate::effects::register_page_navigator(navigate.clone());
    crate::effects::register_startup_state_updater(set_startup_state);
    crate::effects::register_startup_repair_updater(set_startup_repair_open.clone());
    crate::effects::register_text_expansion_transfer_updater(
        set_text_expansion_transfer_state.clone(),
    );
    crate::effects::register_diagnostics_action_updater(set_diagnostics_action_state);
    crate::effects::register_compatibility_updater(set_compatibility_state);
    cx.use_effect((), crate::effects::refresh_startup_state);
    cx.use_effect((), crate::effects::refresh_compatibility);
    check_updates_on_open(cx);

    apply_theme(cx, settings.appearance.theme);
    let language = language_config(settings.appearance.app_language);
    let open_shortcut_recorder = recorder.opener(page, settings.clone());

    let context = PageContext {
        settings: settings.clone(),
        update_settings: update_settings.clone(),
        navigate: navigate.clone(),
        open_shortcut_recorder,
        update_state,
        startup_state,
        startup_repair_open,
        set_startup_repair_open,
        language,
        text_expansion_transfer_state,
        set_text_expansion_transfer_state,
        diagnostics_action_state,
        compatibility_state,
        #[cfg(feature = "msix-distribution")]
        legacy_install_detected: _legacy_install_detected,
    };

    let recorder_dialog = recorder.dialog(settings, update_settings, language);
    let navigation = navigation_view(page, context, cx);

    grid((title_bar(), navigation, recorder_dialog))
        .rows([GridLength::Auto, GridLength::STAR])
        .into()
}

fn navigation_view(page: AppPage, context: PageContext, cx: &mut RenderCx) -> View {
    let language = context.language;
    let navigate = context.navigate.clone();
    let (pane_open, set_pane_open) = cx.use_state(true);
    NavigationView::new()
        .menu_items(page.navigation_items(language))
        .content(page.render(&context, cx))
        .on_selected_tag_changed(move |tag: Option<std::rc::Rc<str>>| {
            if let Some(tag) = tag.filter(|tag| !tag.is_empty()) {
                let selected = AppPage::from_tag(&tag);
                if selected != page {
                    navigate.call(selected);
                }
            }
        })
        .pane_display_mode(NavigationViewPaneDisplayMode::Left)
        .open_pane_length(metrics::NAV_PANE_WIDTH)
        .is_pane_open(pane_open)
        .on_is_pane_open_changed(set_pane_open)
        .is_settings_visible(false)
        .is_pane_toggle_button_visible(true)
        .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
        .grid_row(1)
        .into()
}

fn initial_page() -> AppPage {
    if std::env::args().any(|arg| arg == "--page=about" || arg == "--page=support") {
        AppPage::Support
    } else {
        AppPage::General
    }
}

fn check_updates_on_open(cx: &mut RenderCx) {
    let requested = std::env::args().any(|arg| arg == "--check-update");
    cx.use_effect(requested, move || {
        if requested {
            crate::effects::check_updates();
        }
    });
}

fn apply_theme(cx: &mut RenderCx, theme: ThemeMode) {
    cx.set_theme(match theme {
        ThemeMode::System => WindowTheme::System,
        ThemeMode::Light => WindowTheme::Light,
        ThemeMode::Dark => WindowTheme::Dark,
    });
}

fn title_bar() -> View {
    let content = hstack((
        Image::new()
            .source(assets::logo_uri())
            .unwrap_or_else(|error| {
                eprintln!("Cannot load Settings logo: {error}");
                Image::new()
            })
            .width(metrics::TITLE_BAR_ICON_SIZE)
            .height(metrics::TITLE_BAR_ICON_SIZE)
            .vertical_alignment(VerticalAlignment::Center),
        text_block(WINDOW_TITLE)
            .font_size(metrics::TITLE_BAR_TITLE_SIZE)
            .font_weight(FontWeight::SEMI_BOLD)
            .vertical_alignment(VerticalAlignment::Center),
    ))
    .spacing(metrics::TITLE_BAR_CONTENT_GAP)
    .width(metrics::TITLE_BAR_CONTENT_WIDTH)
    .horizontal_alignment(HorizontalAlignment::Left)
    .vertical_alignment(VerticalAlignment::Center)
    .automation_name(WINDOW_TITLE);

    TitleBar::new()
        .content(content)
        .height(metrics::TITLE_BAR_HEIGHT)
        .grid_row(0)
        .into()
}
