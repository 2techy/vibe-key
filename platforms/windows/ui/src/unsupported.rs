//! Non-Windows fallback for builds that expose the shared UI entrypoint.

pub(crate) fn run_app() {
    // TODO(macOS): add native macOS UI implementation in a future phase.
    eprintln!(
        "VibeKey UI is currently only available on Windows. macOS support will be added in the future."
    );
}
