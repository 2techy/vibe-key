# Windows UI Foundation

**English** · [Tiếng Việt](../../vi/windows/ui-foundation.md)

The `vibekey-windows-ui` crate is an on-demand WinUI/Reactor process. It presents
`AppSettings`, owns temporary presentation state, persists complete settings
documents through `SettingsRepository`, and observes revisioned runtime
snapshots.

Process ownership is defined in [Windows architecture](architecture.md);
persistence semantics are defined in [Settings architecture](../settings.md).

## Responsibilities

The UI owns:

- fixed-window bootstrapping and the Mica-backed shell;
- navigation and active-page rendering;
- the displayed `AppSettings`, pending edits, and persistence worker;
- immediate theme and language presentation;
- startup-state requests and repair confirmation;
- text-expansion editing, import/export, and preview;
- unified update presentation and distribution-specific actions;
- local diagnostics consent, report packaging, feedback, and accessibility labels.

It does not execute hotkeys, process physical input, mutate resident composition
state directly, or own OS startup truth.

## Shell and state boundaries

| Component | Responsibility |
| --- | --- |
| `state` | Settings-window snapshots plus presentation-only startup/transfer state; update state is the shared `vibekey-updater::UpdateSnapshot` contract |
| `pages` | Routes and page rendering; pages emit effects instead of calling Windows adapters |
| `effects` | Explicit persistence, startup, import/export, update, and navigation effects |
| `native` | Windows process bootstrap and private OS adapters |
| `native::main_window` | Reactor window creation |
| `native::window_config` | Fixed inner constraints and Mica backdrop |
| `app_shell` | Navigation, displayed settings, edit submission, theme, and page context |
| `settings_edit` | Optimistic edits and reconciliation against confirmed snapshots |
| `native::settings_sync` | Ordered persistence and runtime snapshot validation |
| `AppPage` | Route tags, localized labels, icons, visible navigation, and lazy page render |
| `PageContext` | Current settings, reducer updater, page navigator, language, startup, update, and transfer state |
| `support::update` | Version card, persisted last-check metadata, status banners, and distribution-specific actions |
| `support::diagnostics` | Local consent, log controls, privacy-filtered report flow, passive compatibility warnings, and feedback entrypoint |
| `native::interop` | Private Windows implementation behind the root `effects` boundary |

Only the active page is mounted. Page-local editor or dialog state is discarded
when navigation unmounts that page.

Seven pages are visible: General, Input, Profiles, Text Expansion, Shortcuts, Appearance,
and Support. General is the default dashboard: it owns one quick input-mode
control, links with live summaries for the five detail pages, and application
lifecycle settings. Detailed composition controls belong to Input, while the
language shortcut is shared between Input and Shortcuts.

### Shortcut editor

`shell::shortcut_recorder` owns recording state, native-result subscription,
draft validation, and cancellation on navigation. Its `dialog` module renders
the native ContentDialog; `app_shell` only mounts the controller and passes an
opener callback to pages. Pages do not own recording sessions.

The Shortcuts page lists Switch Language, Open Settings, and Restore Raw.
General also shows Open Settings; Input shows Switch Language and Restore Raw.
All placements edit one settings reducer, so no secondary synchronization is
required. Master Switch and Quick Disable are reserved settings with no UI or
registered actions. Input also exposes Smart Restore, which keeps recognized
email addresses, paths, and code identifiers as typed. It is a composition
setting, separate from the Restore Raw shortcut.

Rows use compact keycaps and an edit icon. The dialog shows larger keycaps,
small Reset/Clear actions, conditional conflict feedback, and Save/Cancel.
Windows and Shift have readable automation names alongside their visual icons.
Capture continues after each combo: release every held key, then press another
combo to replace the draft. Reset/Clear edit only the draft; Save alone submits
the binding through the normal validated persistence path. Cancel, dialog
close, and page navigation discard the draft and stop recording.

The native bridge receives results from the resident runtime's existing hook.
Settings never installs its own keyboard hook. See [Keyboard shortcuts](shortcuts.md)
for the protocol and supported key set.

## Render and persistence lifecycle

```mermaid
flowchart TD
    Input["User changes a control"]
    Update["Shell queues a replayable settings edit"]
    Render["Apply edit immediately to the displayed settings"]
    Persist["Worker applies edit to confirmed settings and saves with expected revision"]
    Notify{"Save succeeds?"}
    Runtime["Post registered runtime reload command"]
    Result["Reconcile saved snapshot and replay pending edits"]

    Input --> Update
    Update --> Render
    Update --> Persist
    Persist --> Notify
    Notify -->|Yes| Runtime
    Runtime --> Result
    Notify -->|No| Result
```

Pages submit replayable edits through the shell's updater and the root
`effects` boundary. The shell applies queued edits to the displayed settings,
so changes such as theme and language appear immediately. The worker processes
edits in order and retries revision conflicts by loading the latest settings
and replaying the edit. After a result arrives, the shell takes the confirmed
snapshot and reapplies edits still pending. A failed edit is dropped from the
display and only a successful revisioned save triggers a runtime reload.

Runtime-originated changes pass through the worker after validation of the
JSON envelope and matching settings revision. The initial snapshot and later
runtime snapshots update the view without queuing edits.

Startup registration runs in the background and can wait for Windows consent.
Once Windows confirms the state, the settings update enters the same ordered
worker as ordinary edits and text-expansion import commits. The worker notifies
the runtime after a successful write and publishes results back to the window.
The startup control reflects the confirmed Windows state even if saving fails.

## Localization

All product copy, dialog text, update state, tray-adjacent labels, and
accessibility names use typed `LanguageKey` values from
`vibekey-localization`.

`AppLanguage::System` resolves to Vietnamese only when the Windows display
language is Vietnamese; otherwise it resolves to English. Detection runs in the
`vibekey-windows-runtime` `language` adapter, which calls
`LanguageConfig::from_system_language` on the platform-independent localization
base. Both catalogs contain every key at build time.

Changing app language updates navigation tags, active page copy, dialogs,
update states, and accessibility labels without restarting the window.

## Layout ownership

- `page_layout` owns page gutters, header spacing, scrolling, and scroll-reset
  keys.
- `section` owns one titled Fluent surface and dividers between rows.
- `detail_card` owns the common native Expander surface; its chevron always reveals real details.
- `status_banner` maps semantic severity to the native InfoBar presentation.
- `row` owns the shared icon, copy, action columns, padding, and alignment.
- `toggle_row`, `select_row`, and `link_row` are controlled presentation
  components; page-specific reducers remain in the owning page module.
- `RowDensity` selects normal or compact vertical sizing without duplicating
  the row grid.
- Reusable dimensions belong in `styles/metrics.rs`.
- Reusable theme resources belong in `styles/brushes.rs`.

Rows use a shared right-side action lane. The lane keeps a 280-DIP minimum and
grows to the action's desired width so localized button labels stay inside the
row. A page may add spacing inside a control or a dedicated visual, but it must
not add a second outer gutter or page container.

Reactor `Grid` ignores `Padding`; row padding belongs on the surrounding
`Border`.

## Source layout

The crate path already establishes the Windows UI context. Presentation
modules live under `src/pages` and call product operations through the root
`effects` boundary. `src/native` implements window handling,
settings synchronization and the platform effects. The Profiles page also has
local Win32 adapters in `profiles/discovery.rs` and `profiles/icons.rs` for
executable selection and icon caching.

```text
src/
  shell.rs, state.rs, settings_edit.rs, effects.rs
  components/
  pages/
    appearance/, general/, input/, profiles/, shortcuts/, text_expansion/
    support/
      diagnostics.rs, product.rs, update/
  styles/
  native/
    diagnostics.rs, interop.rs, main_window.rs, settings_sync.rs,
    shortcut_recorder.rs, system.rs, update.rs, window_config.rs
```

Compatibility is runtime state, not a navigation destination. The shell owns
the latest snapshot, and `support::diagnostics` converts only actionable
degraded or failed state into a passive banner. Healthy and not-yet-checked
state has no dedicated presentation.

Pages, components, and the shell never import `native` directly. Rustdoc on
shared components, page state, and native boundaries records these ownership
contracts next to the code.

## Navigation and window sizing

VibeKey keeps Reactor's native `NavigationView` for selection, keyboard
navigation, accessibility, and compact mode. The expanded pane uses the shared
180-DIP metric. The shell remembers the native toggle state across navigation.

The Settings window is a single Reactor component. `hooks::RenderCx` keeps
shell state for the window lifetime and clears page state on navigation.
Each state declaration needs a distinct call site. Callbacks hold weak
references so a delayed edit cannot reach a newly opened page. Dialogs use
Reactor's `ContentDialogExt` with a view as the dialog body.

The window uses fixed `960 x 640` inner constraints. General and Input remain
scrollable so dashboard links, typing method, and tone placement are reachable
at supported display scales.

## Background work and runtime feedback

Keep blocking work off the UI thread. The following operations use background
workers.

- text-expansion file read, parse, write, and import commit after the
  user-facing file dialog returns;
- ordinary settings saves and runtime snapshot reloads;
- startup-state query and update;
- standalone update check, download, runtime shutdown, and installer launch;
- diagnostic report generation, retention cleanup, and folder access;
- runtime compatibility snapshot reads.

Bootstrap loads the initial settings and checks for a legacy install on MSIX
before opening the window.
The Profiles page also reads and populates the icon cache during rendering.
Include lock contention and cold icon caches when checking responsiveness.

Reactor queues window setup once through `ComponentContext::run_window`.
On the owning UI thread, `native::interop::window` uses the supplied handle
to set the frame and icons and install the message subclass. It removes
the subclass on `WM_NCDESTROY`. Reopening Settings restores a minimized
window or shows a hidden one before requesting focus.

Results are published through window messages to registered UI state updaters.
The UI thread remains the sole owner of Reactor state updates, while
`UpdateCoordinator` owns update-operation sequencing and revisions.

Compatibility refresh is observational: it reads the runtime snapshot and does
not probe the foreground application. Support remains silent until a completed
read reports a failed runtime or degraded/failed injection health. This avoids
both permanent compatibility UI and a transient warning during Settings startup.

## Distribution-specific update UI

The Support page always shows the package version in a flat card with the
persisted last successful check time and a release-notes link. A semantic
status banner appears only after the current Settings session requests an
update operation:

- standalone builds expose check, download, verification, runtime-shutdown, and
  installer states backed by the private Windows standalone adapter;
- MSIX builds expose an action that opens the Microsoft Store and do not link
  standalone updater code.

An existing settings window can receive a request to start a manual update
check.

## Failure behavior

- A failed ordinary settings save does not notify the runtime.
- Failed import/export publishes an error state without replacing active rules.
- Startup failure refreshes OS state and never assumes enabled.
- Standalone updater errors remain visible and retryable in the Support page.
- Diagnostic report creation and cleanup run off the UI thread and publish only typed result state.
- Navigating away discards page-local state but not the shared settings reducer.
- Runtime communication is best effort; the persisted YAML document remains the
  cross-process source.

## Visual QA checklist

Run this checklist whenever the shell or shared components change:

- The window remains one fixed `960 x 640` shell with no console in release.
- Expanded and collapsed navigation leave the active page horizontally
  stretched and usable.
- All visible pages share header and group edges; navigation resets scroll to
  the top.
- General dashboard links and Input composition controls remain reachable at
  100%, 125%, and 150% display scaling.
- Light, Dark, and System preserve readable text, dividers, controls, focus, and
  disabled states.
- System, English, and Vietnamese update navigation, pages, dialogs, update
  states, and accessibility labels immediately.
- Keyboard traversal reaches navigation, controls, dialogs, and dialog actions
  in a sensible order.
- Saving does not add an extra render-state transition, and failed saves do not
  notify the runtime.
- Text-expansion preview reports new, conflicting, and invalid entries; direct
  edit/delete actions and skip/overwrite commits match the selected entry.
- Import/export, startup, and update work does not block rendering.
- Profile creation from a running app or an EXE, search, edit, and deletion
  target the expected entry. Missing icons leave the row usable.
- Shortcut rows and dialog actions fit the available width. Verify repeated
  capture, Reset, Clear, Save, Cancel and conflict warnings.
- Standalone Support supports its complete update state machine; MSIX Support opens
  the Store.
- Diagnostic consent defaults off; report generation never uploads data.
- Support stays quiet for healthy compatibility state and warns only for
  degraded or failed runtime, hook, or injection health.
- The embedded icon appears in Explorer, title bar, taskbar, and Alt+Tab.
- Runtime logs contain no ignored layout-property warnings.

## Verification

Automated coverage should include route mapping, visible page order, reducer
updates, successful and failed persistence, settings mappings, localization
catalog completeness, startup state, text-expansion validation and transfer
state, distribution-specific update presentation, and package version.

Automated tests do not replace the visual QA checklist.

## Related documents

- [Common architecture](../architecture.md)
- [Settings](../settings.md)
- [Text expansion](../text-expansion.md)
- [Windows architecture](architecture.md)
- [Keyboard shortcuts](shortcuts.md)
- [Release guide](../releasing.md)
