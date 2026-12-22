# Contributing to VibeKey

You can help by reproducing a typing issue, improving the
[English](docs/en/README.md) or [Vietnamese](docs/vi/README.md) guides,
adding a test case or changing the implementation.

## Report a typing problem

Try the [troubleshooting steps](docs/en/troubleshooting.md) and search
[existing issues](https://github.com/2techy/vibe-key/issues) for the same
application and key sequence. If you can reproduce the problem, include
these details in the issue.

| Detail | Example |
| --- | --- |
| Environment | VibeKey version from Support, installer or Store, Windows build and CPU architecture |
| Target | App and version, specific editor, address bar or text field |
| Input | Vietnamese mode, Telex, traditional tone placement, no app profile |
| Steps | Open a blank document. Type `h`, `o`, `a`, `f` and press Space. |
| Result | Expected `hòa`. Describe the actual text, including any extra characters. |
| Comparison | Repeat the same sequence in Notepad and report whether it differs. |

Use invented text. Remove personal data from screenshots and reports. Keep
settings files, raw logs, tokens and keys out of issues. See the
[security reporting instructions](SECURITY.md) for sensitive problems.

## Build from source

On Windows 10 or 11, install Git, [rustup](https://rustup.rs/), the MSVC C++
build tools with the Windows SDK, and [just](https://github.com/casey/just).
The workspace pins Rust 1.95.0. Clone your fork and open PowerShell in its
root directory.

```powershell
just install
just check
just run
```

`just install` sets up the Rust toolchain, both Windows targets and the
development commands. Exit any installed VibeKey copy from the tray before
running a local build. Both can use the same settings and runtime instance.
Back up personal settings or use a separate test account for persistence
and migration work.

`just run` starts the application. To work on typing without the Settings
window, run `just run-runtime` instead. Open Notepad and try
[the sample words](docs/en/getting-started.md). Use **Quit VibeKey** in the
tray menu when finished.

Local development requires no release credentials. `just doctor` also checks
for the [packaging prerequisites](docs/en/releasing.md#build-locally).

Stop active builds before running `just prune`. Preview the cleanup with
`just prune --dry-run`. See [local build cache](docs/en/testing.md#local-build-cache)
for the cleanup thresholds.

## Find the right component

Start with the [source map](docs/en/README.md#work-on-the-code) and
[input pipeline](docs/en/architecture.md#input-pipeline).

- If a key sequence produces the wrong word in every editor, reproduce it
  through the [composition tests](crates/composition/tests) first.
- If a rule expands the wrong visible text, check the
  [input pipeline](crates/input/tests/pipeline.rs). Composition happens
  before expansion.
- If an issue occurs in one application, isolate [Windows input and delivery](docs/en/windows/runtime.md).
  Include the active profile and the target control in your report.
- For Settings and translation changes, review the [UI guide](docs/en/windows/ui-foundation.md)
  and both [locale catalogs](crates/localization/locales).

## Prepare a pull request

1. Branch from `master`. Keep the change focused on one behavior.
2. Add the smallest regression case that demonstrates the behavior. Use
   [the testing guide](docs/en/testing.md) to select the package and test layer.
   Run `just lint` for Rust changes and `just ci-fast` for work across packages.
3. Update the relevant documentation. For Windows behavior, describe the
   apps, architectures or display scales tested and any remaining QA gaps.
4. Use a Conventional Commit title such as `fix: reset composition on focus change`.
   Explain the user-visible effect, why the change works and how you tested it.
   Leave version bumps and changelog generation to [Release Please](docs/en/releasing.md#prepare-the-release-pull-request).

## Edit the documentation

Keep the main [README](README.md) short. Put user actions in the getting
started or troubleshooting guides, contracts in the component references
and release procedures in the [release guide](docs/en/releasing.md).
Link to the page that owns a fact instead of duplicating it.

English is the canonical technical reference. Update matching pages under
`docs/en` and `docs/vi` together. Use the labels from each locale. Check
examples against the implementation and run `just links` and `just spelling`.
Review Vietnamese wording separately because the spelling configuration
excludes `docs/vi`.

Describe the supported behavior directly. Keep release history in the
[changelog](CHANGELOG.md), design rationale in [decision records](docs/en/adr/README.md)
and manual compatibility evidence in the [Windows runtime guide](docs/en/windows/runtime.md).
Coding assistants should also follow [AGENTS.md](AGENTS.md).
