# VibeKey documentation

**English** · [Tiếng Việt](../vi/README.md)

## Use VibeKey

- [Install and try Telex, Simple Telex or VNI](getting-started.md)
- [Switch languages, restore raw input or change a shortcut](windows/shortcuts.md)
- [Configure text expansion and import rules](text-expansion.md)
- [Find settings and configure app profiles](settings.md)
- [Troubleshoot an application](troubleshooting.md) or [collect local diagnostics](diagnostics.md)
- [Report a typing problem](../../CONTRIBUTING.md#report-a-typing-problem) or [contact the project privately](../../SECURITY.md)

## Work on the code

[Build from source](../../CONTRIBUTING.md#build-from-source) and start with the
[terminology](concepts.md) and [input pipeline](architecture.md).
Use the [testing guide](testing.md) to choose automated and manual checks.

| Change | Source | Guide |
| --- | --- | --- |
| Vietnamese spelling, tone placement and edits | [composition](../../crates/composition) | [Composition](composition.md) |
| Abbreviation matching | [expansion](../../crates/expansion) | [Text expansion](text-expansion.md) |
| Ordering, resets and effects | [input](../../crates/input) | [Common architecture](architecture.md) |
| Schema, validation and persistence | [settings](../../crates/settings) | [Settings](settings.md) |
| Process roles and coordination | [app](../../apps/vibekey-windows), [IPC](../../crates/ipc) | [Windows architecture](windows/architecture.md) |
| Keyboard and native output | [Windows runtime](../../platforms/windows/runtime) | [Hooks](windows/runtime.md), [injection](windows/injection.md) |
| Settings pages and translations | [UI](../../platforms/windows/ui), [localization](../../crates/localization) | [UI and visual QA](windows/ui-foundation.md) |
| Event recording and reports | [diagnostics](../../crates/diagnostics) | [Diagnostics](diagnostics.md) |
| Update verification and packaging | [updater](../../crates/updater), [xtask](../../tools/xtask) | [Release guide](releasing.md) |

## Maintainer references

- [Composition benchmarks](benchmarks.md) and [Windows profiling](windows/profiling.md)
- [Packaging, signing and publication](releasing.md)
- [Architecture decision records](adr/README.md)
- [Open work and evaluation criteria](roadmap.md)

See [how to edit the documentation](../../CONTRIBUTING.md#edit-the-documentation).
