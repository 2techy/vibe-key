# Windows Typing Runtime

**English** · [Tiếng Việt](../../vi/windows/runtime.md)

The resident process runs the Windows message loop, dispatches tray commands,
and coordinates settings. Its hook backend handles physical input, runs the
shared typing pipeline, and delivers edits to the foreground application.
The Settings process owns WinUI.

Process ownership is defined in [Windows architecture](architecture.md).
Composition, expansion, injection, and shortcut policies are documented on
their owning pages.

## Responsibilities

The runtime owns:

- `WH_KEYBOARD_LL` and `WH_MOUSE_LL` hooks;
- interactive-session lock/unlock notifications and hook recovery;
- foreground-window change observation;
- physical-key and modifier state;
- one shared `InputPipeline` containing engine and expansion state and using
  the Windows hook adapter for output;
- hotkey manager state;
- physical key-down/key-up suppression pairing;
- output-profile selection and native plan execution;
- the tray window, commands, settings reload, and runtime shutdown.

The runtime does not own UI layout, Vietnamese language rules, expansion rule
editing, or release signing.

## Hook state

`HookState` combines the state required for one input decision.

| State | Purpose |
| --- | --- |
| `KeyboardState` | Current modifiers, Caps Lock interpretation, and physical transition state |
| `HotkeyManager` | Registered product actions and armed chord matchers |
| `InputPipeline` | Active logical config, Vietnamese composition, expansion token/table, ordering, and reset policy |
| Suppressed key-up table | Ensures a consumed key-down also consumes its release |
| `HookAdapter` | Cached foreground `OutputProfile`, reusable `InjectionPlan`, and native input sink |

Hook callbacks acquire this state with a non-blocking lock. If it is already in
use, the callback falls back to pass-through rather than wait inside the global
hook. A missed keyboard transition or mouse reset schedules recovery on the
next successful acquisition. Recovery refreshes sided modifiers and Caps Lock
from Windows, clears suppression and hotkey matchers, cancels shortcut
recording, and invalidates composition and expansion. It runs before the
adapter handles the next event.

## Keyboard event flow

After the injected-output filter, active shortcut recording takes priority and
suppresses captured events. Outside recording, the adapter consumes owned
key-up pairs, observes the physical transition once, and checks the hotkey
manager before normal typing classification. Inline prefixes preserve
composition; Restore Raw runs inline, while Switch Language and Open Settings
post deferred commands. Only unmatched events or unsuccessful inline restore
reach classification. See [Keyboard shortcuts](shortcuts.md) for the full
ordering and suppression contract.

Typing classification produces:

- pass-through;
- reset context;
- logical alphabetic character;
- unshifted main-row digit;
- backspace;
- expansion boundary.

Latin A-Z keys become engine characters while Vietnamese mode is active
(`LanguageMode::Vietnamese`). Unshifted main-row digits also enter the engine
in VNI mode. Shifted number symbols and numpad digits remain literal.

## Replacing a composed suffix

For a Telex modifier that changes visible text:

1. The hook filters VibeKey output and records the physical key-down.
2. Keyboard translation produces a logical character.
3. `InputPipeline` replays composition, updates expansion from the resulting
   visible text, and delivers the suffix replacement to `HookAdapter`.
4. The adapter selects native events using its cached foreground profile.
5. The adapter builds an `InjectionPlan`.
6. One `SendInput` batch submits Backspace and Unicode pairs.
7. The physical modifier key-down is suppressed and its virtual-key slot is
   marked.
8. The matching physical key-up updates modifier and shortcut state. It is
   suppressed before typing classification.

The exact event sequence belongs to [Windows text injection](injection.md).

## Context invalidation

The Windows adapter sends a typed `ContextInvalidation` whenever it cannot trust
text immediately before the caret. `InputPipeline` resets composition and
expansion together:

| Event | Reset behavior |
| --- | --- |
| Navigation or shortcut-modified typing | Reset composition and expansion |
| Mouse button or wheel input | Reset composition and expansion |
| Foreground-window change | Reset composition, expansion, and hotkey matchers; refresh output profile |
| Session lock or unlock | Reset physical modifiers, suppressed releases, composition, expansion, and hotkey matchers; reinstall hooks after unlock |
| Newer validated settings revision | Replace config, hotkey, and expansion table; reset transient state, then publish runtime snapshot |
| Vietnamese/English input-mode switch | Reset composition and expansion |
| Partial or failed native output | Reset composition and expansion after delivery, preserving physical suppression pairing |
| Runtime shutdown | Drop all runtime state and hook guards |

Accessibility focus events are not used as caret boundaries. Editor suggestion
popups can emit them without moving the text caret; explicit keyboard, mouse,
and foreground transitions are the supported reset signals.
Observed layout-switch gestures (Win+Space, Alt+Shift, and Ctrl+Shift) and
IME mode key presses also reset context. The low-level hook does not query
the active layout per key or detect independent layout changes without a
keyboard, mouse, or foreground signal.

## Sentence-start capitalization

When `input.auto_capitalize` is enabled in Vietnamese mode, `InputPipeline`
capitalizes the first ASCII letter after Enter or after `.`, `!`, or `?`
followed by a space. The runtime feeds the uppercase logical character into
composition and emits `CommitText` when the physical lowercase key must be
suppressed, so subsequent Telex or VNI input continues composing the uppercase
Vietnamese word. Digits and non-sentence punctuation cancel the pending state;
all context invalidations reset it.

Backspace restores up to 16 recent boundary states without storing typed text.
Deleting the only space after a period cancels capitalization (`.b`). Retyping
the space enables it again (`. B`). Deleting the entire active capitalized word
also re-enables capitalization for its replacement.

## Configurable raw-input restoration

`hotkeys.restore_raw` defaults to Escape and can be changed in Input or
Shortcuts. The hook invokes `InputPipeline::try_restore_raw()` inline
to restore the active Vietnamese composition to its retained raw keys. For
example, `việt` becomes `vieejt` and VNI `á` becomes `a1`. A real restore updates
expansion state, resets capitalization, emits `ReplaceSuffix`, and consumes the
keyed shortcut's main-key down/up pair. Modifier prefixes of an inline shortcut
preserve composition until matching can finish.

If composition is empty, already ended, or raw text equals visible text, the
API returns `None` and the Windows adapter falls through to normal typing
classification. Unmatched Escape, including a disabled Restore Raw binding or
English mode, clears transient typing state and passes through.
Space, Enter, punctuation, navigation, mouse and foreground changes, settings
reload, and partial output all end the restorable composition boundary.

## Expansion and smart restore

Expansion works in both language modes. It observes the visible edits produced
by composition in Vietnamese mode and literal input in English mode. At a
boundary, `InputPipeline` looks up the visible token before ending composition.
A match produces a suffix replacement. Punctuation that continues a configured
trigger can keep the token open. The boundary key itself reaches the target.
See [Text expansion](../text-expansion.md) for the matching rules.

With `input.smart_restore` enabled in Vietnamese mode, `@`, `_`, `/` and
`\` can restore the raw keys and start literal input. Expansion takes
precedence when a trigger matches or continues across that punctuation.
A lowercase letter followed by an uppercase letter can also start literal
input, except for uppercase Telex commands. Space, Enter, Tab or a context
reset ends literal input. Backspace can remove the marker.

## Per-application input profiles

VibeKey can override `language_mode`, `expansion_enabled`, and
`auto_capitalize` for an exact executable basename (ASCII case-insensitive). Missing
fields inherit the global setting. For example:

```yaml
app_profiles:
  - executable: chrome.exe
    executable_path: 'C:\Program Files\Google\Chrome\Application\chrome.exe'
    language_mode: English
    expansion_enabled: false
  - executable: notepad.exe
    auto_capitalize: true
```

Foreground changes are handled on the resident message loop: VibeKey obtains
the basename, resolves the profile, applies the effective session config, and
resets transient composition state. The low-level foreground callback only
posts a message. The Settings page can create profiles by browsing to an EXE
or selecting a visible running application; the selected full path is stored
only for app-icon extraction and is not used for matching. The language hotkey
persists and updates the resident global mode when no profile matches, so later
foreground changes keep the selected mode. In a profiled app it changes only
the current session. The next foreground change clears the override, even
when switching between two windows of the same app.

Matching does not support paths, wildcards, window titles, or window classes.
UWP apps exposed through `ApplicationFrameHost.exe` and applications sharing a
basename remain known limitations. Settings caches PNG icons under
`%LOCALAPPDATA%\VibeKey\icons` and shows a fallback when no icon is available.

## Profiling

Reproducible input latency, long-running resource, and Settings startup
measurement procedures are in [Windows profiling](profiling.md). Existing
manual observations and their build conditions are summarized below.

## Message-loop services

Hooks post control messages to the resident thread. The same thread pumps
hook callbacks and the message loop, so slow file or process operations in
message handlers can still delay input. The loop handles these tasks.

- Save changes to the input mode and play confirmation audio for a hotkey switch.
- Update the tray icon, status and localized labels. Select a contrasting
  Fluent glyph using the Windows shell theme and refresh it on theme changes.
- Launch or close Settings.
- Load, validate and apply newer revisions of the settings document.
- Publish runtime and compatibility snapshots.
- Dispatch manual update actions and receive automatic update availability.
- Exit normally or prepare the standalone installer handoff.

Reload only accepts revisions newer than the active one. A successful reload
publishes the applied revision and effective input mode. Foreground and
injection-health changes can also update the snapshot without a YAML change.

### Compatibility observations

The message loop queries the executable basename for profile matching and
the window class for injection policy, even with diagnostics off. Only with
diagnostic consent can snapshots retain that identity, process architecture
and emulation state. Snapshots and diagnostic profile events exclude full
paths, window titles, command lines, typed text and exact output lengths.

The snapshot reports the effective input mode, method, output profile and
coarse injection result. Hook flags reflect the installed set assumed by the
runtime. A failed reinstall after unlock can leave these flags unchanged.
Injection-health changes reuse the cached foreground context and preserve
typing state. The snapshot does not test an application's compatibility.

The runtime and UI share the typed localization catalog. System language
resolves to Vietnamese only for a Vietnamese Windows display language and
otherwise uses English. Detection belongs to the `language` adapter in
`vibekey-windows-runtime`; catalogs and lookup stay in `vibekey-localization`.

## Startup and updates

Startup registration targets the unified executable in normal mode. Only
Settings changes OS registration:

- standalone uses an owned, quoted HKCU Run command with no arguments;
- MSIX uses `VibeKeyStartup`;
- ambiguous or foreign standalone commands are not overwritten without repair
  confirmation;
- disabled-by-user and disabled-by-policy MSIX states are not auto-repaired.

Both channels can check for updates in the background at startup. A successful
check suppresses automatic checks for 24 hours. A failed attempt can delay a
retry for 30 minutes. Standalone manual checks bypass those limits. MSIX
queries StoreContext for availability and opens the Store for delivery.

See [Settings architecture](../settings.md) and the
[release guide](../releasing.md) for the owning contracts.

## Limitations

- Other keyboard layouts and dead-key translation are not implemented.
- `SendInput` cannot cross Windows User Interface Privilege Isolation into a
  higher-integrity foreground application.
- Password fields and remote sessions are compatibility targets, not
  special-cased contexts.
- An app profile can select English and disable expansion. The hook and
  product shortcuts remain active.
- Text-expansion triggers are printable, non-whitespace ASCII and replacements
  are single-line Unicode.
- Global hooks may be unavailable or treated differently by games and
  anti-cheat software.
- ARM64 builds are cross-compiled from an x64 host. CI validates them through
  `cargo check`, Clippy cross-target, and PE machine-header audit. Automated
  runtime tests on ARM64 hardware are not part of the CI pipeline; runtime
  verification relies on manual testing.

## Compatibility matrix

Verify each target on Windows 10 and 11 x64 and on native Windows 11 ARM64.

| Target | Expectation | Manual verification |
| --- | --- | --- |
| Notepad | Required | All input methods, `gi`/`qu`, `uơ`/`ươ`, delayed modifiers, restore, backspace, shifted and numpad digits |
| Edge/Chrome/Brave | Required | Address-bar autocomplete, input, textarea, contenteditable, composition, expansion, and reset |
| VS Code | Required | All input methods, delayed modifiers, restore/backspace, expansion, and hotkeys |
| JetBrains IDEs | Required | All input methods, delayed modifiers, restore/backspace, expansion, and hotkeys |
| Windows Terminal | Best effort | Shell input without leaked composition or expansion state |
| PowerToys Mouse Without Borders | Required | Forwarded user input composes while VibeKey output remains filtered |
| League of Legends | Track | Client, fullscreen, borderless, chat states, Alt+Tab, and shortcut pass-through |
| Google Play Games on PC | Track | Check single and multiple Backspaces in an unsent chat draft, delayed tones, and switching back to an ordinary editor |
| Elevated applications | Known limitation | Check for blocked delivery to a higher-integrity target |
| Remote Desktop | Track | Local versus remote hook and output behavior |
| Password fields | Track | Predictable composition or pass-through without stale state |

Automated tests are not evidence of compatibility in these targets. Record
manual checks here when runtime behavior changes.

Shortcut manual QA must also compare an available modifier-plus-key chord with
one currently registered by Windows or another application. The Settings
warning is best-effort and must not be treated as coverage for application-local
accelerators, modifier-only or single-key bindings, or low-level-hook tools.

## Manual compatibility checks

These observations apply to the listed configurations. Use the
[release checklist](#release-compatibility-record) for the build under test.

| Target | Result | Scope |
| --- | --- | --- |
| Chrome 159 address bar | With `gs` selected after `chrome://fla`, replacing `a` with `à` gave `chrome://flaà` under Default and `chrome://flà` under Chromium. | Two attempts per profile. Nothing submitted. |
| VS Code 1.150.0 | All 512 words matched across two runs using both profiles. | Fresh profile, extensions disabled, plain text checked via autosave. Excludes terminals, webviews and extension popups. |
| Google Play Games on Windows 11 x64 | Simple Telex `af` left both `a` and `à` in chat. With an app-specific `scan_code_backspace` profile, typing `chafo moji nguowif` after `xin ` produced `xin chào mọi người`. | Unsent draft in one game under `crosvm.exe`. The shared scan-code path still needs verification. |
| Shortcut dialog | Keycaps, Reset, Clear and dismissal without saving were checked in the dark Vietnamese UI. | Development UI only. Recording, Win chords, cross-process save, cancellation and restoration need a matching runtime. |

### Replacement latency

Local release build, Telex `af`. Times in milliseconds run from adapter entry
through return of `SendInput`. The installed runtime stayed active. Other
hooks and host load affect timing. Small samples give rough tail estimates.

| Target | Profile | Verified | p50 | p95 | p99 |
| --- | --- | ---: | ---: | ---: | ---: |
| Win32 EDIT | Default | 256/256 | 1.36 | 2.07 | 2.48 |
| Notepad 11.2609.11.0 | Default | 64/64 | 4.51 | 6.99 | 8.20 |
| Chrome 159.0.8154.108 HTML input | Chromium | 64/64 | 6.23 | 8.92 | 10.04 |
| Same Chrome field in a separate run | Default | 64/64 | 1.95 | 3.20 | 4.14 |
| VS Code 1.150.0 | Chromium | 16/16 | 5.98 | 8.19 | 8.19 |

For EDIT, observing the final text took 4.11/5.48/6.33 ms at p50/p95/p99.
The [profiling guide](profiling.md) explains the measurement boundaries and
includes the VS Code comparison.

## Release compatibility record

Run these checks manually on an opt-in Windows test session. Copy the table
for the release under test and record the VibeKey version, build or commit,
distribution, Windows version and build, and processor architecture. Enter
`Pass`, `Fail`, or `Not run` for each check. Include the target application
version and any reproduction details. Record a fresh result for each build.

| VibeKey version/build and channel | Windows host/build and architecture | Target and check | Outcome | Notes |
| --- | --- | --- | --- | --- |
| `version / build / channel` | `Windows build / architecture` | Notepad, Chrome/Edge/Brave, and VS Code composition and replacement | Not run | Record one row per application and input method |
| `version / build / channel` | `Windows build / architecture` | Remaining compatibility targets above | Not run | Record one row per target |
| `version / build / channel` | `Windows build / architecture` | Foreground changes, layout switches, session unlock, and shortcut recording recovery | Not run | Include the gesture and expected reset |

## Verification

Run:

```powershell
just check-runtime
just test "-p vibekey-windows-runtime"
```

The package command runs Windows component tests; public portable pipeline
scenarios belong to `just test-integration "-p vibekey-input"`. See
[Testing](../testing.md).

Automated coverage should include settings mapping, keyboard classification,
suppressed key-up ownership, injected-event filtering, foreground and mouse
reset, hotkey dispatch, expansion interaction, partial-delivery recovery,
single-instance behavior, tray mappings, and cleanup.

## Related documents

- [Windows architecture](architecture.md)
- [Core engine](../composition.md)
- [Text expansion](../text-expansion.md)
- [Settings](../settings.md)
- [Text injection](injection.md)
- [Keyboard shortcuts](shortcuts.md)
