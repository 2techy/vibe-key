# Keyboard Shortcuts

**English** · [Tiếng Việt](../../vi/windows/shortcuts.md)

Open **Settings → Shortcuts**, choose an action, press the new combination
and select **Save**. Use **Reset** to restore the default or **Clear** to
disable the shortcut, then save. To replace an abbreviation with a longer
phrase, see [Text expansion](../text-expansion.md).

## Actions and defaults

| Settings field | Default | Production behavior |
| --- | --- | --- |
| `switch_language` | `Ctrl+Shift` | Switch Vietnamese/English mode |
| `open_settings` | `Ctrl+Alt+V` | Open or focus Settings |
| `restore_raw` | `Escape` | Restore the active composition's raw keys |
| `master_switch` | `Disabled` | Reserved; not registered or exposed in UI |
| `quick_disable` | `Ctrl+Alt+D` | Reserved; not registered or exposed in UI |

The three production actions appear on Shortcuts. General also exposes Open
Settings; Input exposes Switch Language and Restore Raw. All rows edit the
same `HotkeyConfig` through the Settings reducer.

Input also has Smart Restore under the expanded Restore raw input details. It
automatically keeps recognized email addresses, paths, and code identifiers as
typed when enabled. It is off by default and works independently of the
Restore Raw shortcut, which manually restores the active composition.

## Binding contract

`ShortcutAction`, `ShortcutBinding`, parsing, canonical string serialization,
and conflict validation live in `vibekey-settings`. Supported forms are:

- `Disabled`;
- one or more of Ctrl, Alt, Shift, and Win without a main key;
- a main key alone or with modifiers: A–Z, 0–9, Space, Escape, F1–F12.

Letters normalize to uppercase and modifiers serialize in canonical order.
Missing fields use their defaults. Invalid bindings and duplicate non-disabled
assignments fail validation; they are not silently replaced. Conflict checks
include all five configured actions, including the two reserved actions.
Use `hotkeys.restore_raw` to configure restoration.

`HotkeyChord::from_binding` maps typed keys to Windows virtual keys. A successful
configuration reload replaces the matchers and resets their transient state.
The UI never constructs matchers or executes product shortcuts.

## Matching and dispatch

After injected-output filtering, the Windows input adapter processes events in
this order:

1. Active recorder capture, if any, owns the event.
2. Consume a paired release for a previously suppressed key-down.
3. Observe the physical transition once.
4. Evaluate the hotkey manager.
5. Only unmatched events (or unsuccessful inline restore) reach normal typing
   classification.

`InlinePrefix` preserves composition while modifiers could still form an inline
Restore Raw chord. For example, Ctrl down must not clear composition before
Ctrl+Alt+R can restore it. An unrelated command such as Ctrl+C still reaches
normal context invalidation at the main key.

Switch Language and Open Settings are deferred to the resident message loop.
With an application profile, switching language only overrides the current
foreground session. Otherwise the change must save successfully to become
active. Open Settings launches or focuses the settings window. Restore Raw calls
`InputPipeline::try_restore_raw()` inline. The pipeline delivers any suffix
edit through the Windows hook adapter. If nothing can be restored, the key
returns to normal classification. An unmatched Escape resets context and passes
through.

Keyed matches consume their main-key down/up pair. Modifier-only matches pass
through and activate once on the first configured modifier release after the
complete chord was held. Extra modifiers or a regular key disarm a
modifier-only chord. Repeated main-key downs do not reactivate the action.
All matchers observe transitions; the first activation in registration order
wins. Foreground changes and config reloads reset matcher state.

File access, persistence, audio, tray changes, and UI launch do not run inside
the keyboard callback.

## Recorder lifecycle

The shell owns the dialog and draft through `shell::shortcut_recorder`; its
`dialog` module renders preview keycaps, Reset/Clear, warnings, and Save/Cancel.
Settings does not install a second keyboard hook or modify Reactor.

The native bridge sends `VibeKey.Shortcut.RecordingStart.v1` and
`VibeKey.Shortcut.RecordingCancel.v1` to the resident hidden window. The runtime
sends `VibeKey.Shortcut.RecordingComplete.v1` to Settings with modifier bits in
WPARAM and a virtual key in LPARAM. A zero key represents a modifier-only
chord; both words zero represent cancellation.

While recording, the fixed-size recorder suppresses captured key-down/up events
and bypasses normal typing and product hotkeys. A completed chord replaces the
dialog draft but does not end capture. After every held key is released, a new
combo can replace it without a rerecord button or another Start message.
Unsupported keys are consumed until release without replacing the draft.

Reset restores the action's default; Clear selects Disabled. Neither stops
capture or persists settings. Save validates the draft, updates the shared
reducer, and closes capture. Conflicts between configured actions disable Save;
the dialog does not claim to detect all Windows or third-party shortcut
conflicts. Escape is a valid binding, not a recording-cancel key.

Dialog close, page navigation, Settings losing foreground, session changes,
config reload, and runtime shutdown cancel recording. A failed Start message
shows runtime-unavailable feedback. Delivery to an older runtime that does not
implement recording is not a capability acknowledgement: UI and runtime must
be from compatible builds.

## Windows conflict probe

After a draft passes VibeKey's own conflict validation, Settings performs a
best-effort availability check against the Win32 global-hotkey registry. It
temporarily calls `RegisterHotKey` on the Settings thread and immediately calls
`UnregisterHotKey` after a successful registration. Windows reporting
`ERROR_HOTKEY_ALREADY_REGISTERED` produces a warning, but does not block Save:
VibeKey executes product shortcuts through its low-level hook, so an occupied
global registration is not proof that the VibeKey action cannot run.

The probe supports only chords containing both a modifier and a main key.
Modifier-only chords such as `Ctrl+Shift`, single keys such as `Escape`, and
`Disabled` do not claim system-conflict coverage. The probe cannot identify the
external owner and cannot detect application-local accelerators or shortcuts
implemented by another low-level hook, including Keyboard Manager or
AutoHotkey. Availability is observed only at probe time and is not cached.

## Verification

Run package tests for settings, input, Windows runtime, and UI;
also run `just check-runtime`, `just lint`, and `just ci-fast`.

Tests cover parsing/defaults/conflicts, modifier prefixes, restoration,
suppression pairing, repeat protection, successive recorded chords, payload
packing, cancellation boundaries, system-probe outcomes, and UI draft
validation. Manual verification must cover the resident-hook/Settings round
trip, occupied and available registered hotkeys, Win chords, Escape,
modifier-only chords, Save/reload, and foreground transitions. Global-hook and
cross-application compatibility are not established by unit tests.

See [Windows runtime](runtime.md) for recorded manual checks and
[UI foundation](ui-foundation.md) for the theme/language/scaling checklist.

## Related documents

- [Settings](../settings.md)
- [Windows architecture](architecture.md)
- [Typing runtime](runtime.md)
- [Text expansion](../text-expansion.md)
