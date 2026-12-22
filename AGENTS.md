# AI Agent Instructions

These instructions apply to AI coding assistants working in this repository.
Follow them unless the user's request explicitly requires otherwise.

## Project Context & Stack

- **Language:** Rust 2024 with Rust 1.95 as the minimum supported version.
- **Workspace:** Cargo workspace; the Windows application is the default member.
- **Desktop UI:** WinUI through official Windows Reactor crates from crates.io.
- **Platform API:** `windows-rs` for keyboard hooks, text injection, tray
  integration, startup registration, and native window behavior.
- **Configuration:** YAML settings shared by the resident runtime and settings
  UI.
- **Primary platform:** Windows 10 and Windows 11.
- **Distribution:** Mutually exclusive `standalone-distribution` (default; Inno
  Setup and CDN updater) and `msix-distribution` (Store/MSIX without updater).

Preserve the input pipeline:

```text
platform input -> logical input -> composition/expansion -> input effect -> platform output
```

`vibekey-composition` and `vibekey-input` must remain platform-independent. Windows APIs
and keyboard handling belong in `platforms/windows/runtime`; WinUI behavior
belongs in `platforms/windows/ui`; native packaging belongs in
`platforms/windows/distribution`.

## Code Style Guidelines

- Keep `cargo fmt` formatting and resolve all Clippy warnings.
- Use `snake_case` for modules, files, functions, and variables; `PascalCase`
  for types and traits; and `SCREAMING_SNAKE_CASE` for constants.
- Prefer small modules, focused functions, short meaningful names, and explicit
  ownership boundaries.
- Reuse domain types across layers. Avoid duplicate UI models, mutable global
  state, and abstractions without a current consumer.
- Use typed errors and propagate recoverable failures with `Result`.
- Keep production paths panic-free. Use `unwrap` or `expect` only for a local,
  documented invariant; they are acceptable in tests.
- Handle fallible Windows API, file, network, and deserialization operations
  explicitly.
- Keep `unsafe` blocks minimal and document every non-obvious safety invariant.
- Reuse dependencies declared in the workspace root when multiple crates need
  the same capability.
- Add focused tests for composition rules, settings, updater behavior, and
  testable platform adapters.
- Update relevant documentation when architecture, commands, settings, or
  user-visible behavior changes.

## Executable Commands

Use the repository commands as defined; do not substitute unrelated toolchains.

- Install tools: `just install`
- Fast check: `just check`
- Runtime-only check: `just check-runtime`
- Format and lint: `just lint`
- Apply automatic fixes: `just fix`
- Run unit/component tests: `just test-unit`
- Run public integration tests: `just test-integration`
- Run ordinary unit + integration tests: `just test`
- Run composition benchmarks: `just bench`
- Run input pipeline benchmarks: `just bench-input`
- Run signing smoke test: `just test-signing`
- Run security checks: `just safety`
- Run the application: `just run`
- Run resident runtime: `just run-runtime`
- Build a release: `just release`

Pass package selectors as one quoted argument, for example
`just test-unit "-p vibekey-composition"`. Select commands by test boundary:

| Change | Required iteration command |
| --- | --- |
| Private algorithm, parser, or state machine | `just test-unit "-p <package>"` |
| Public API or cross-module workflow | `just test-integration "-p <package>"`; also run unit tests when implementation changed |
| Composition, settings, or input contract | `just test "-p <owner> -p <direct-dependent>"` as applicable |
| Windows runtime | Package test plus `just check-runtime` |
| WinUI behavior | Package test, `just lint`, and the UI visual QA checklist |
| Benchmark or performance code | `just bench` or `just bench-input` for the affected crate |

Use `just ci-fast` before handoff when a change spans packages. Reserve
`just ci-full` for scheduled/release validation or an explicit request. Lint
both distribution channels through `just lint`; do not use `--all-features`.
Never pass `--all-targets` or `--benches` to `cargo nextest`; benchmarks are not
correctness tests.

Before adding a test, identify the invariant and the lowest layer that owns it.
Prefer named case tables over one test function per equivalent input. Do not add
tests that only restate a getter, constant, type mapping, or behavior already
owned by another layer. Keep public workflows in integration tests and private
branch/error behavior in unit tests.

## Strict Boundaries & Anti-Patterns

- Keep Reactor and Windows bindings on the same official crates.io release.
  Update the workspace dependencies, lockfile, and xtask version check together.
- Do not put Windows, WinUI, persistence, or networking concerns in
  `crates/composition` or `crates/input`.
- Do not add dependencies before checking whether the workspace already
  provides the capability.
- Do not perform blocking I/O on the keyboard hook or UI thread.
- Do not broaden an `unsafe` block beyond the Windows API call that requires it.
- Do not remove injected-event filtering; VibeKey must not process its own
  output.
- Reset composition state whenever the platform context becomes uncertain.
- Do not scatter app-specific compatibility exceptions through the runtime;
  prefer centralized, configuration-driven profiles.
- Do not claim cross-application compatibility from unit tests alone. Record
  manual checks in `docs/en/windows/runtime.md`.
- Do not enable the `vibekey-updater/http` feature or link `ureq`/Minisign into
  `msix-distribution` builds.
- Do not use `#[cfg(not(feature = "msix-distribution"))]` for distribution
  behavior. Gate standalone behavior with
  `#[cfg(feature = "standalone-distribution")]`.

## Change-Specific Checks

- **Composition:** Read `docs/en/composition.md`; test valid, partial, invalid, restore, and
  word-boundary behavior.
- **Input pipeline:** Read `docs/en/architecture.md` and
  `docs/en/windows/runtime.md`; preserve composition-before-expansion ordering,
  typed context invalidation, and platform-neutral public APIs.
- **Windows runtime:** Read `docs/en/windows/architecture.md` and
  `docs/en/windows/runtime.md`; verify injected input, buffer reset,
  single-instance behavior, and cleanup.
- **UI:** Read `docs/en/windows/ui-foundation.md`; preserve shared layout
  boundaries and complete its visual QA checklist.
- **Release and updater:** Read `docs/en/releasing.md`; preserve signature
  verification, distribution isolation, and private signing-key boundaries.
