# Test VibeKey

**English** · [Tiếng Việt](../vi/testing.md)

Start with the smallest test that observes the behavior. Give a private
parser or state machine a unit test. Exercise a public workflow through an
integration test. Use named cases for equivalent inputs. A Windows hook,
a host application's response and a rendered WinUI window need manual checks.

The [input equivalence tests](../../crates/input/tests/backend_equivalence.rs)
compare the visible text produced by simulated suffix edits and marked text.

## Run checks from the workspace root

Pass a package selection as one quoted argument. For example, when changing
how the engine restores a word, check its private rules and the effect the
input pipeline sends to an adapter.

```powershell
just test-unit "-p vibekey-composition"
just test-integration "-p vibekey-input"
just test "-p vibekey-composition -p vibekey-input"
```

| Change | What to verify | Checks |
| --- | --- | --- |
| Composition | Valid, partial, invalid and restored words, edits and boundaries | Composition and input tests above |
| Expansion and input pipeline | Visible text after composition, boundary matching, invalidation and mode switches | `just test "-p vibekey-expansion -p vibekey-input"` |
| Settings | Schema, validation, atomic save, recovery and reload by consumers | `just test "-p vibekey-settings -p vibekey-windows-runtime -p vibekey-windows-ui"` |
| Windows runtime | Injected input, partial output, resets, single instance and shutdown | `just test "-p vibekey-windows-runtime"`, `just check-runtime` and [manual checks](windows/runtime.md) |
| Settings UI | Reducers, commands, layout and native interaction | `just test "-p vibekey-windows-ui"`, `just lint` and [visual QA](windows/ui-foundation.md) |
| Update verification and packaging | Signature, file digest, provenance and channel isolation | `just test "-p vibekey-updater --features vibekey-updater/http -p xtask"`, `just test-signing`, `just architecture-check` and [package checks](releasing.md) |

`just test` runs ordinary workspace tests. To exercise Store-specific code,
run the Windows tests with the MSIX feature selected explicitly.

```powershell
just test "-p vibekey-windows-app -p vibekey-windows-runtime -p vibekey-windows-ui --locked --no-default-features --features msix-distribution"
```

Nextest skips ignored tests by default and excludes doctests and benchmarks.
Keep `--all-targets` and `--benches` out of nextest commands. The signing
smoke test generates disposable keys. Use `just bench` and `just bench-input`
for [performance measurements](benchmarks.md).

## Local build cache

Development builds keep incremental compilation and use limited debug
information. For full variable and type information in a debugger, set
`$env:CARGO_PROFILE_DEV_DEBUG = "full"` in your PowerShell session.

Stop active builds, preview the cleanup with `just prune --dry-run`, then
run `just prune`. When `target/` exceeds 12 GiB, pruning runs
`cargo clean --workspace`. Above 24 GiB, it runs a full `cargo clean`,
including Criterion results. Both cleanup modes are scoped to `target/`.
On Windows, use `just prune` to build the cleanup helper in
`.cargo/xtask-target/` so it can clean `target/` while running.

## Choose the validation scope

- Run `just ci-fast` before handing off cross-package work. It checks formatting,
  selected portable and standalone Windows packages, MSIX compilation and
  architecture. Run tests for any affected packages outside this selection,
  including `xtask` or `vibekey-diagnostics`. `just lint` checks both channels.
- [Pull request CI](../../.github/workflows/ci.yml) uses the
  [changed paths](../../.github/scripts/ci-scope.ps1) to select jobs. The
  aggregate check is **CI success**. Changes confined to the root README or
  `docs/` skip Rust builds. Run `just links` and `just spelling` locally.
  To repeat the Rust checks locally, run `cargo xtask verify --profile portable`
  or `cargo xtask verify --profile windows-pr`.
- For release preparation, `just ci-full` checks both channels, dependency
  policy, unused dependencies, spelling, ARM64 Clippy, links and signing.
  [Scheduled CI](../../.github/workflows/ci-scheduled.yml) also runs doctests,
  package audits and a benchmark comparison on the default branch.
  Its full Windows workspace check is `cargo xtask verify --profile windows-full`.

Record which applications, architectures and display scales you tested.
When consolidating tests, compare per-crate line coverage with `just cov-summary`
and investigate a drop greater than one percentage point.
