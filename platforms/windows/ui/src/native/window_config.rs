//! Fixed client area, Mica backdrop and application theme.

use reactor::{SystemBackdrop, WindowConstraints, WindowTheme, WindowVisuals};

use crate::styles::metrics::{APP_WINDOW_HEIGHT, APP_WINDOW_WIDTH};

pub(crate) fn visuals(theme: WindowTheme) -> WindowVisuals {
    WindowVisuals::new()
        .client_size(APP_WINDOW_WIDTH, APP_WINDOW_HEIGHT)
        .constraints(WindowConstraints {
            min_width: Some(APP_WINDOW_WIDTH),
            min_height: Some(APP_WINDOW_HEIGHT),
            max_width: Some(APP_WINDOW_WIDTH),
            max_height: Some(APP_WINDOW_HEIGHT),
        })
        .maximizable(false)
        .backdrop(SystemBackdrop::Mica)
        .theme(theme)
}
