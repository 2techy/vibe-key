# Changelog

## [v2.0.0](https://github.com/2techy/vibe-key/releases/tag/v2.0.0) (2026-12-22)

- Released the VibeKey source under the MIT license with English and Vietnamese documentation.
- Added a Smart Restore switch under **Input → Typing assistance → Restore raw input**. The existing feature remains off by default.
- Moved the language and restore shortcuts next to their related controls on the Input page.
- Moved settings writes off the keyboard and UI threads. Concurrent edits and language switches now retry against the latest settings.
- Fixed app profile matching when switching windows. Executable names now match consistently regardless of ASCII case or surrounding whitespace.
- Separated Vietnamese composition and text expansion behind a shared, platform-independent input pipeline.
- Centralized workspace checks, benchmark reporting and build cleanup in `xtask`.

## [v1.10.0](https://github.com/2techy/vibe-key/releases/tag/v1.10.0) (2026-12-19)

- Added opt-in smart restore for words that mix Vietnamese and other languages.
- Fixed VNI digit preservation and restored capitalization correctly when pressing Backspace.
- Fixed Settings initialization and improved recovery after missed keystrokes.
- Improved Backspace delivery across app profiles and skipped unnecessary autocomplete handling in VS Code.
- Reduced typing overhead by reusing composition state and input buffers.

## [v1.9.0](https://github.com/2techy/vibe-key/releases/tag/v1.9.0) (2026-12-18)

- Added shortcut management in Settings and warnings when a shortcut conflicts with a registered Windows hotkey.

## [v1.8.4](https://github.com/2techy/vibe-key/releases/tag/v1.8.4) (2026-08-27)

- Fixed repeated tone keys, vowel shape switching, and rollback for invalid tones.
- Fixed Backspace to delete the visible character.
- Made room for longer translated buttons in Settings.
- Limited diagnostic log volume and reduced write frequency.

## [v1.8.3](https://github.com/2techy/vibe-key/releases/tag/v1.8.3) (2026-08-25)

- Fixed tone-key handling after checked finals.
- Made Telex Z and VNI 0 remove only tone marks.

## [v1.8.2](https://github.com/2techy/vibe-key/releases/tag/v1.8.2) (2026-08-22)

- Preserved input mode when switching apps and restored keyboard input handling after unlocking Windows.

## [v1.8.1](https://github.com/2techy/vibe-key/releases/tag/v1.8.1) (2026-08-19)

- Fixed input mode resetting to a stale value when switching apps.
- Improved responsiveness during rapid Alt+Tab switching.

## [v1.8.0](https://github.com/2techy/vibe-key/releases/tag/v1.8.0) (2026-08-14)

- Added per-app profiles.
- Updated General Settings, app icons, and the text expansion editor.
- Fixed the width of the Diagnostics card and improved Windows version reporting in diagnostics.

## [v1.7.0](https://github.com/2techy/vibe-key/releases/tag/v1.7.0) (2026-08-13)

- Expanded compatibility diagnostics to include Windows version details.

## [v1.6.0](https://github.com/2techy/vibe-key/releases/tag/v1.6.0) (2026-08-11)

- Added automatic sentence capitalization and Esc to restore the original keystrokes.
- Added a Support page with opt-in local diagnostics and simplified update status.

## [v1.5.1](https://github.com/2techy/vibe-key/releases/tag/v1.5.1) (2026-08-04)

- Added a warning when standalone and Microsoft Store copies conflict.
- Removed VibeKey update notifications from Microsoft Store builds.

## [v1.5.0](https://github.com/2techy/vibe-key/releases/tag/v1.5.0) (2026-07-31)

- Moved standalone updates to GitHub Releases.
- Added support for multiple Windows processor architectures.

## v1.4.3 (2026-07-30)

- Made Settings open by default when launching the app.

## v1.4.2 (2026-07-30)

- Added a tray icon variant for Windows light mode.

## v1.4.1 (2026-07-30)

- Added support for keyboard input from Mouse Without Borders.

## v1.4.0 (2026-07-29)

- Added the VNI input method and a Settings option to select it.

## v1.3.1 (2026-07-29)

- Preserved pending vowel shapes after typing đ.
- Improved text delivery in Chromium apps.

## v1.3.0 (2026-07-25)

- Introduced a new Vietnamese composition engine with improved rollback.

## v1.2.4 (2026-07-24)

- Fixed a race condition when launching VibeKey.

## v1.2.3 (2026-07-24)

- Made startup changes explicit and handled them through Windows.
- Fixed a stack overflow and improved shutdown behavior.
- Corrected Settings header alignment and switched to an interactive installer.

## v1.2.2 (2026-07-23)

- Fixed a tray icon resource leak.
- Reduced startup overhead from text expansion and automatic update checks.

## v1.2.1 (2026-07-23)

- Improved Telex performance and matched popup appearance to the app theme.

## v1.2.0 (2026-07-23)

- Added a compact Fluent Mica title bar and a feedback dialog on the About page.
- Aligned Settings actions and toggle labels.

## v1.1.1 (2026-07-23)

- Moved the text expansion editor into a popup.

## v1.1.0 (2026-07-23)

- Added text expansion.
