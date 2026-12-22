# Settings and process synchronization

**English** · [Tiếng Việt](../vi/settings.md)

Use Settings to change preferences. On Windows, the resident process and
Settings share `%APPDATA%\VibeKey\settings.yaml`. The file can contain private
expansion text and executable paths. Review it and its backups before sharing.

## YAML reference

The following example uses schema 1 and the default preferences. The repository
manages `revision`. Saving in Settings increments it and requests a reload.
Changing the file alone does not notify the running process.

```yaml
schema_version: 1
revision: 1
general:
  start_with_windows: false
  restore_previous_state: true
  show_settings_on_startup: true
  auto_check_updates: true
appearance:
  theme: System
  app_language: System
  accent_color: Blue
  tray_icon_style: Fluent
  show_tray_status: true
input:
  language_mode: Vietnamese
  encoding: Unicode
  typing_method: Telex
  tone_placement: Traditional
  auto_capitalize: false
  smart_restore: false
diagnostics:
  enabled: false
hotkeys:
  master_switch: Disabled
  switch_language: Ctrl+Shift
  open_settings: Ctrl+Alt+V
  restore_raw: Escape
  quick_disable: Ctrl+Alt+D
text_expansion_enabled: false
text_expansions:
  - { shortcut: dc, value: được }
  - { shortcut: ko, value: không }
  - { shortcut: tg, value: thời gian }
  - { shortcut: vs, value: với }
app_profiles: []
```

Missing fields use product defaults. An explicit `text_expansions: []` clears
the rule list. Use [text expansion import](text-expansion.md) to transfer
rules between installations.

| Preference | Accepted values or behavior |
| --- | --- |
| `general.start_with_windows` | Mirrors startup registration. Change registration through Settings so Windows can confirm the result. |
| `general.show_settings_on_startup` | Opens Settings on launch when the resident process is absent. |
| `general.restore_previous_state` | Stored in YAML. The launcher and runtime do not consult this flag. |
| `general.auto_check_updates` | Enables background update checks. See [Windows startup and updates](windows/runtime.md#startup-and-updates). |
| `appearance.theme` | `System`, `Light`, `Dark` |
| `appearance.app_language` | `System`, `English`, `Vietnamese` for the interface |
| `appearance.accent_color` | `Blue`, `Purple`, `Green`, `Orange`, `Red` |
| `appearance.tray_icon_style` | `Fluent`, `Classic` |
| `input.language_mode` | `Vietnamese` or `English` for typing |
| `input.encoding` | `Unicode` |
| `input.typing_method` | `Telex`, `SimpleTelex`, `VNI` |
| `input.tone_placement` | `Traditional` (`hòa`), `Modern` (`hoà`) |
| `diagnostics.enabled` | Opt in to [local operational logs](diagnostics.md). |

[Keyboard shortcuts](windows/shortcuts.md) use canonical strings or `Disabled`.
Active bindings must be unique. `hotkeys.restore_raw` controls raw restoration.
`master_switch` and `quick_disable` are reserved.

## Input behavior

In Vietnamese mode, `auto_capitalize` uppercases the first ASCII letter after
Enter or after `.`, `!` or `?` followed by a space. Typing a digit cancels
pending capitalization. The composition engine receives the capitalized letter,
so restoring raw input keeps that capital.

In Settings, open **Input** → **Typing assistance** and expand
**Restore raw input** to reveal **Smart Restore**. Smart Restore is off by
default and works automatically when enabled, independently of the restore
shortcut.

`smart_restore` recognizes `@`, `_`, `/` and `\` as clues for email addresses,
identifiers and paths. It restores the current word's raw input and continues
literally. A lowercase to uppercase transition can also start a literal segment
in `camelCase`. Uppercase Telex commands remain eligible for composition.
An initial capital or a colon alone does not trigger restoration.

At punctuation a matching expansion or a continuing trigger prefix takes
priority. Literal input ends at Space, Enter, Tab, a context reset or when
Backspace removes the first marker. Unmarked domains and ambiguous words may
still compose.

## Per-application overrides

Replace `app_profiles: []` with entries such as the following.

```yaml
app_profiles:
  - executable: Code.exe
    language_mode: English
    expansion_enabled: true
    auto_capitalize: false
```

Only these three preferences can be overridden. Omitted fields inherit global
values. Use unique executable basenames. At startup and on foreground changes,
VibeKey trims surrounding whitespace and compares the entire name ignoring
ASCII case. The optional `executable_path` supplies an icon in Settings. See
[Windows runtime](windows/runtime.md) for foreground changes and shortcut scope.

## Storage and recovery

`vibekey-settings` exposes `SettingsRepository::load` and `save`.
Both the file and in-memory repositories return a `SettingsSnapshot` containing
the revision, validated `AppSettings` and any warnings. The file repository
handles these cases on load.

| Document | Result |
| --- | --- |
| Missing | Write defaults at revision 1. |
| Schema 0 or no schema | Back up to `settings.yaml.v0.bak` before rewriting valid settings as schema 1. |
| Zero or missing revision | Repair to 1. |
| Malformed YAML or invalid settings values | Back up to `settings.yaml.invalid.bak`, write defaults at revision 1 and return an error for that load. |
| Unsupported newer schema | Reject the document without applying it. |

Save the entire document with the expected revision. A conflict requires
reloading and reconciling changes. Passing `None` skips the revision check.
A cross-process lock protects the read, comparison and replacement. The file
repository syncs a temporary file in the same directory before renaming it over
the target. A failed save does not trigger reload.

The operating system releases the settings lock when the process exits, even
after a crash. Leave the reusable `.settings.yaml.os-lock` file in place.
Current versions ignore the old `.settings.yaml.lock` marker. Close older
versions before using a current version with the same settings directory,
since the two versions use different locks.

If the runtime rejects a rule list, look for shortcuts that differ only in
ASCII case, such as `dc` and `DC`, or contain surrounding whitespace. The
runtime validates the list even when expansion is disabled.

## Runtime synchronization

1. Settings applies user edits to the view immediately and queues them for an
   ordered worker. The worker checks the revision when saving, and reloads
   and replays the edit if there is a revision conflict. A successful write
   posts a registered Windows reload message. At startup, Settings can launch
   the resident process and retry notification for up to two seconds.
2. The resident worker loads a newer revision, maps `AppSettings` to
   `RuntimeConfig`, and returns it to the message loop for application. A
   failed load or mapping leaves the active configuration in place.
3. The resident worker publishes a `ProtocolEnvelope<RuntimeSnapshot>` at
   `%LOCALAPPDATA%\VibeKey\runtime-snapshot.v1.json` and notifies Settings.
   Protocol 1 carries a request ID and a payload with the settings revision,
   runtime status, appearance summary and compatibility snapshot.
4. The Settings worker checks the protocol version and takes the YAML
   snapshot when its revision matches the runtime snapshot and is at least
   as recent as the last confirmed revision. The view reapplies pending edits
   to the confirmed snapshot. Applying a snapshot to the view queues no save.

Tray and hotkey switches change the effective input mode immediately. The
resident worker saves a global switch against the latest YAML revision. A
failed save rolls back that switch while preserving other queued switches.
If a profile matches the foreground application, the switch applies only to
that foreground session.

The runtime snapshot describes the active configuration. Update status uses a
separate `UpdateSnapshot`. See [Windows architecture](windows/architecture.md)
and [UI foundation](windows/ui-foundation.md).

## Verification

```powershell
just test "-p vibekey-settings -p vibekey-ipc -p vibekey-input -p vibekey-windows-runtime"
just check-runtime
```

Exercise default creation, migration, invalid input, revision conflicts,
failed writes, stale notifications and configuration resets. See
[Testing](testing.md) for test boundaries.
