# VibeKey architecture

**English** · [Tiếng Việt](../vi/architecture.md)

VibeKey translates physical input into edits to the text immediately before
the caret. The portable input pipeline owns the order of operations. Windows
owns the event source, the decision to trust the current context and delivery
to the foreground application.

## Input pipeline

```text
platform input → Input → composition/expansion → InputEffect → platform output
```

1. The Windows hook filters events marked as VibeKey output, tracks
   modifiers, handles [shortcuts](windows/shortcuts.md) and translates
   eligible keys to logical input. Only unshifted main-row digits can act as
   VNI commands. Numpad digits reach `InputPipeline::observe_literal`.
2. For Vietnamese text, `InputPipeline<A>` applies input preferences and calls
   the [composition engine](composition.md). If [text expansion](text-expansion.md)
   is active, it observes the resulting visible edit. English mode skips
   composition and can still expand text.
3. At a boundary, the pipeline checks the visible token **before** ending
   composition or applying smart restore. Punctuation may extend a trigger.
   Context invalidation instead discards the token without looking it up.
4. The pipeline gives its `InputAdapter` one `InputOutcome`, containing the
   event, its `InputEffect` and the resulting typing state. The adapter
   delivers the edit to the foreground application.

For example, with Telex and a rule for `as`, typing `as` produces `á`. Space
cannot match the ASCII rule. Restoring raw input before Space changes the
visible token back to `as`, so that same rule can match.

## Contracts and state

| Contract | Owner and lifetime |
| --- | --- |
| `Input` | Character, Backspace, boundary or typed invalidation from the platform. |
| `EngineInput` → `OutputAction` | One composition session. Engine edits count Unicode scalar values. |
| `ExpansionSession` | Visible token tracked across composition edits, literal characters and eligible punctuation. |
| `InputEffect` | Pass through, commit text, replace a suffix or reset platform composition. `ReplaceSuffix.delete_utf16` counts UTF-16 code units. Precomposed Vietnamese letters and ASCII triggers each use one unit per scalar. |
| `InputOutcome` | The event, its edit intent and a view of the typing state after the event. |
| `ContextInvalidation` | Navigation, mouse, foreground or session changes, new configuration or mode, partial output and shutdown clear composition, expansion, capitalization and smart restore together. |
| `InputConfig` | Typing settings shared by adapters. The platform identifies the active application and selects its profile. |

The engine never reads the host's text. When the platform loses track of the
caret it must invalidate context before allowing another replacement.
[Core concepts](concepts.md) defines the terms used by these contracts.

## Deliver text to a host

The Windows hook backend translates native events into logical input. It
creates an [`InputPipeline`](../../crates/input/src/pipeline.rs) with
[`HookAdapter`](../../platforms/windows/runtime/src/adapters/hook/delivery.rs),
the Windows implementation of the output contract
[`InputAdapter`](../../crates/input/src/adapter.rs).
The pipeline calls `apply` once per operation. The adapter selects a native
injection plan from the effect and uses the event to determine whether the
original key should pass through. For a boundary edit, the original separator
still reaches the application. See [Windows text injection](windows/injection.md).

When delivery fails, the adapter calls `outcome.request_invalidation` with
`ContextInvalidation::PartialOutput`. The pipeline clears transient typing
state before processing the next event.

## Configure a typing session

Use `InputConfig::try_from(&settings)` to prepare an `AppSettings`
snapshot. This maps the input method and tone placement and checks all
expansion rules, even when expansion is off globally. A profile can enable
those rules for a single application.

Keep the prepared configuration and call `with_profile(profile)` on it for
each context. Pass `None` for global preferences. A session with expansion
disabled omits the rule table, so always resolve the next profile from the
prepared configuration. Give each independent text context its own
pipeline, or invalidate the current session before switching contexts.

## Source layout and dependency direction

Portable crates live under `crates/`. Each row names the package suffix after
`vibekey-`. A portable crate must build without Windows APIs.

| Crate | Responsibility |
| --- | --- |
| `composition` | Telex, Simple Telex, VNI, phonology, replay, Unicode rendering and suffix edits. Uses only the Rust standard library in production. |
| `expansion` | Rule validation, trigger prefixes, case handling and visible tokens. |
| `input` | Coordinates composition and expansion. `contracts.rs` defines inputs and effects, and `typing_state.rs` owns the transient typing state. |
| `settings` | Product settings, revisions, YAML storage, profiles, shortcut validation and expansion transfer. Reuses expansion rules. |
| `ipc` | Versioned JSON envelopes and revision ordering. Shares settings and diagnostic types. |
| `diagnostics` | Typed events, background recording, retention and optional ZIP reports. |
| `localization` | Typed keys, embedded English and Vietnamese catalogs and language selection from a supplied system language. |
| `updater` | Manifest schema, update coordination, verified artifacts and an optional HTTP backend. |

The native components depend on these contracts.

- `apps/vibekey-windows` selects the executable mode and distribution. It
  supplies the product version to the internal crates.
- `platforms/windows/runtime` owns hooks, hotkeys, native output, the tray,
  startup registration, Windows language detection, IPC transport and update
  adapters. Keep blocking I/O out of hook callbacks.
- `platforms/windows/ui` owns the WinUI settings surface, reducer, import and
  export flows, and enables the `diagnostics` crate's `report` feature.
- `platforms/windows/distribution` holds Windows packaging assets.
  `tools/xtask` validates dependency boundaries, packages and release evidence.
  `tools/update-signer` signs update manifests during release.

See [Windows architecture](windows/architecture.md) for process and thread
ownership and [architecture decisions](adr/README.md) for rationale.

## Persistent state and services

The same executable runs as a launcher, resident process or Settings process.
The latter two exchange commands through registered messages. The resident
process applies validated [settings](settings.md) and publishes a versioned
JSON snapshot. It owns transient typing state. Settings controls startup
registration and reflects the state reported by Windows. Optional
[diagnostics](diagnostics.md) use a separate event schema.

Standalone and MSIX are mutually exclusive. Both use updater contracts.
Only standalone enables `vibekey-updater/http` and the Minisign verifier.
Its installer adapter requires a verified artifact. MSIX delegates distribution
to Microsoft Store. See the [release guide](releasing.md).

## Verification

Run `just architecture-check` to inspect production dependencies across Cargo
targets, including dependencies gated to another OS. The engine must use only
the standard library. The [portable package checks](../../tools/xtask/src/architecture.rs)
reject known Windows and Apple bindings and platform adapters. The input crate
also excludes listed networking and storage libraries. These checks
inspect the dependency graph. Review direct file and network access separately.

Use [Testing](testing.md) to select behavior tests. Verify host behavior using the
[Windows runtime matrix](windows/runtime.md).
