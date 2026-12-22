# Windows Architecture

**English** · [Tiếng Việt](../../vi/windows/architecture.md)

The Windows product assembles VibeKey's platform-independent engines with
low-level input, native output, a resident tray process, and an on-demand
WinUI/Reactor settings process.

Start with [Common architecture](../architecture.md). This page owns Windows
process and thread boundaries; component behavior belongs to:

- [Typing runtime](runtime.md)
- [Text injection](injection.md)
- [Keyboard shortcuts](shortcuts.md)
- [UI foundation](ui-foundation.md)
- [Settings architecture](../settings.md)

## Executable modes

One `vibekey-windows.exe` binary selects a mode from its arguments:

| Mode | Selection | Responsibility |
| --- | --- | --- |
| Normal launcher | No mode argument | Apply distribution startup work, read settings, then open Settings or spawn the resident runtime |
| Resident runtime | `--runtime` | Own hooks, composition and expansion state, injection, tray, hotkeys, startup update scheduling, and the runtime message loop |
| Settings | `--settings` | Own the single WinUI window, reducer state, persistence effects, startup requests, import/export, and update UI |

When no runtime is running, the launcher reads
`general.show_settings_on_startup`. The default is true, so Settings opens
and starts the resident process. When false, the launcher starts `--runtime`
and exits. If the resident process is already running, a normal launch opens
Settings regardless of this preference. The MSIX launcher first checks for
a conflicting runtime from another installation.

The runtime and Settings use separate named mutexes:

- `Local\VibeKeyTypingRuntime` permits one typing runtime across standalone and
  MSIX installations.
- `Local\VibeKeySettingsWindow` permits one settings window. A second Settings
  launch focuses the existing window and can forward an update-check request.

The resident process does not initialize WinUI. The settings process does not
own a composition engine.

## Component ownership

| Component | Windows responsibility |
| --- | --- |
| `vibekey-windows-app` | Mode selection, distribution startup work, process launch, named settings-window ownership |
| `vibekey-input` | Portable composition and expansion pipeline, typing configuration, context invalidation, and input effects |
| `vibekey-windows-runtime` | Runtime config mapping, hooks, keyboard translation, hotkeys, native effect delivery, tray, startup adapters, standalone signed-update and Store adapters, system UI language adapter |
| `vibekey-windows-ui` | Settings window presentation, reducer state, explicit effects, and Windows platform adapters |
| `vibekey-settings` | Versioned YAML model, validation/migration, and revisioned repositories |
| `vibekey-ipc` | Platform-neutral protocol envelopes and runtime snapshot schema |
| `vibekey-localization` | Embedded typed English/Vietnamese catalogs shared by runtime and UI |
| `vibekey-updater` | Platform-neutral manifest/coordinator contracts and optional GitHub/HTTP/Minisign backend |

Vietnamese composition stays in `vibekey-composition`; text-expansion matching stays
in `vibekey-expansion`.

The Windows sources follow the ownership table directly:

```text
apps/vibekey-windows/                 executable assembly
platforms/windows/runtime/            Win32 runtime and OS adapters
platforms/windows/ui/                 WinUI/Reactor presentation
platforms/windows/distribution/       Inno Setup, MSIX, and native scripts
```

The executable remains a thin composition root. Its internal modules separate
argument parsing and role dispatch from normal-launch, resident-runtime,
Settings-window, and distribution-specific assembly:

```text
apps/vibekey-windows/src/
  main.rs              feature guards and process entrypoint
  app.rs               composition root and role dispatch
  command.rs           mode and one-shot launch flags
  launcher.rs          normal-mode selection
  resident.rs          resident process bootstrap
  settings_window.rs   Settings single-instance ownership
  distribution.rs      standalone/MSIX startup policy
```

These modules do not replace `platforms/windows`: the app assembles process
roles, while the platform crates continue to implement runtime and UI behavior.

## Runtime process assembly

```mermaid
flowchart TD
    Entry["vibekey-windows --runtime"]
    Config["Load AppSettings and map RuntimeConfig"]
    Mutex["Acquire runtime mutex"]
    State["Create typing pipeline, Windows hook adapter, keyboard, and hotkey state"]
    Hooks["Install keyboard, mouse, and foreground hooks"]
    Tray["Install hidden tray window and icon"]
    Updates["Start distribution-specific automatic update action"]
    Loop["Run Windows message loop"]
    Cleanup["Drop hooks, tray, runtime state, and mutex"]

    Entry --> Config
    Config --> Mutex
    Mutex --> State
    State --> Hooks
    Hooks --> Tray
    Tray --> Updates
    Updates --> Loop
    Loop --> Cleanup
```

The runtime message loop owns hook installation and recovery after session
unlock, `RuntimeCommand` dispatch, configuration application, and teardown.
An ordered worker handles settings loads and saves and publishes IPC snapshots.
The tray owns and renders `TraySnapshot`. Native menu and click identifiers
map to commands before dispatch.
Hook callbacks perform only bounded input-state work and post product actions
back to that loop.

## Runtime module boundaries

Paths are relative to `platforms/windows/runtime/src`.

| Path | Responsibility |
| --- | --- |
| `resident/` | `TypingRuntime` entry, single-instance mutex, message loop, Windows session notifications, and ordered settings I/O and snapshot publication |
| `adapters/mod.rs` and `adapters/hook/mod.rs` | `HookRuntime`, exposed to the resident process as `InputRuntime`, manages hook installation, recovery, and typing sessions |
| `adapters/hook/callbacks.rs` | Native hook installation and teardown, keyboard and mouse callbacks, and foreground notifications |
| `adapters/hook/state.rs` | `HookState` for typing, hotkeys, recording, and paired suppression |
| `adapters/hook/foreground.rs` | Foreground inspection for application profile matching and output policy |
| `adapters/hook/keyboard/`, `hotkey/`, and `recorder.rs` | Physical key tracking, key classification, chord matching, and shortcut recording |
| `adapters/hook/delivery.rs`, `injection.rs`, and `latency.rs` | `InputOutcome` delivery and suppression decisions, native input plans and submission, and opt-in timing |
| `shortcut.rs` and `shortcut/conflict.rs` | Shortcut recording result codec and Windows shortcut availability probe shared with Settings |
| `application.rs` | `RuntimeCommand` and `ApplicationMetadata` |
| `tray/` | `TraySnapshot` rendering, notify-icon ownership, and native events mapped to `RuntimeCommand` |
| `startup/` and `updaters/` | Windows startup registration and distribution-specific update adapters |

The resident loop signals settings and context changes through
`InputRuntime`. The hook backend translates events into logical input, feeds
the portable pipeline, and delivers its result through `HookAdapter`.
`InputAdapter` is the portable output contract used by that pipeline.

## Settings and control lifecycle

```mermaid
sequenceDiagram
    participant UI as Settings persistence worker
    participant Repo as SettingsRepository
    participant Runtime as Runtime message loop
    participant Worker as Runtime settings worker
    participant JSON as runtime-snapshot JSON
    participant Hook as InputRuntime
    participant Tray as Tray/localization

    UI->>Repo: save edited AppSettings with expected revision
    alt save succeeds
        UI->>Runtime: registered reload command
        Runtime->>Worker: enqueue reload
        Worker->>Repo: load newer SettingsSnapshot
        Worker->>Worker: map and validate RuntimeConfig
        alt load and mapping succeed
            Worker-->>Runtime: prepared settings and config
            Runtime->>Hook: apply settings to active typing session
            Runtime->>Tray: refresh style, status, and language
            Runtime->>Worker: queue snapshot for publication
            Worker->>JSON: write versioned snapshot atomically
            Worker->>UI: registered snapshot-changed notification
        else loading or mapping fails
            Worker-->>Runtime: report failure and retain active configuration
        end
    else save fails
        UI-->>UI: report failure and reconcile displayed settings
    end
```

A tray or hotkey mode switch changes the effective mode immediately. For a
global switch, the runtime worker loads the latest settings and saves the
toggle with a revision check. The message loop also applies other settings
included in the newer revision. On failure, it recalculates the mode from
the last committed configuration and any remaining queued switches. A switch
under a matching application profile is transient for the current foreground
session. The runtime snapshot carries the effective language mode. See
[Settings architecture](../settings.md).

## Input and output boundary

```text
WH_KEYBOARD_LL
  -> VibeKey marker filter
  -> KeyboardState::observe once
      |-> HotkeyManager -> optional product action -> message loop
      `-> KeyboardState::classify -> TypingAction
          -> InputPipeline<HookAdapter>
          -> shared composition/expansion -> InputOutcome -> HookAdapter
          -> InjectionPlan
          -> SendInput or pass-through
```

Hotkey dispatch and physical-key suppression are independent decisions.
Restore Raw runs inline. Switch Language and Open Settings are queued for
the message loop. The callback leaves persistence, audio, tray and UI work
to the loop.

Mouse clicks and wheel events invalidate text state directly. The foreground
hook posts a message. The loop asks the backend to inspect the active window,
resolve the input profile, reset typing state, and cache the output profile.

## Distribution boundary

`standalone-distribution` and `msix-distribution` are mutually exclusive
compile-time features:

| Concern | Standalone | MSIX |
| --- | --- | --- |
| Installation | Per-user Inno Setup | Microsoft Store package |
| Startup | Owned HKCU Run value | Package `StartupTask` |
| Updates | Signed GitHub Release | Microsoft Store |
| Update dependencies | `vibekey-updater` with `http`, `ureq` and `minisign-verify` | `vibekey-updater` core and Store APIs |

Distribution selection changes startup and update adapters, not composition,
expansion, keyboard, or injection contracts. Packaging and signing detail
belongs to the [release guide](../releasing.md).

Both channels use `vibekey-updater::UpdateCoordinator` and a revisioned
`UpdateSnapshot`. The Windows check adapter uses a cross-process mutex and
persists the result for the tray and Settings. Settings coordinates manual
operations in its own process. Automatic errors preserve the previous snapshot,
whereas manual errors are shown for retry. Standalone enables the common
`vibekey-updater/http` backend and may expose a `VerifiedArtifact` only after
signature, digest, size, and channel verification. MSIX uses updater core only.

## Safety invariants

- VibeKey-marked synthetic input is filtered before keyboard or hotkey state.
- Other injected input remains eligible so forwarded physical keyboards can
  compose.
- A suppressed transformed key-down owns suppression of its matching key-up.
- Hook callbacks do not perform file, network, audio, tray, or UI work.
- Foreground, navigation, mouse, config, input-mode, and partial-delivery
  uncertainty reset transient text state through the same input contract.
- Runtime configuration is replaced only after the complete settings document
  loads and maps successfully.
- Startup registration changes originate from an explicit Settings request.
- MSIX builds exclude the standalone HTTP and signature verification backend.
- A platform installer never receives an unverified standalone artifact.

## Verification

Automated tests cover mode parsing, runtime configuration, keyboard
classification, hotkeys, injection planning, tray mappings, startup adapters,
and distribution isolation. Use `just check-runtime` while changing the resident
path and `just lint` before handoff.

Cargo tests do not prove global-hook or foreground-application compatibility.
Record those results in the matrix in [Typing runtime](runtime.md).

## Related documents

- [Common architecture](../architecture.md)
- [Settings](../settings.md)
- [Typing runtime](runtime.md)
- [Text injection](injection.md)
- [Keyboard shortcuts](shortcuts.md)
- [UI foundation](ui-foundation.md)
- [Release guide](../releasing.md)
