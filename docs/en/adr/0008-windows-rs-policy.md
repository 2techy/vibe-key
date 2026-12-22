# ADR 0008: Windows bindings and Reactor releases

- Status: Accepted
- Updated: 2026-12-18

## Context

VibeKey previously carried a local Reactor patch for custom dialog bodies.
Reactor 0.101.0 accepts a view as dialog content, so settings can render
interactive controls using the published API.

## Decision

Use the same official crates.io release for Reactor, its setup helper, and
the Windows bindings. Declare the dependencies in the workspace manifest
and commit Cargo.lock with the registry checksums. The architecture check
verifies the release and registry using locked Cargo metadata. Older
`windows-sys` dependencies may also use the crates.io `windows-link` 0.2 shim.

## Consequences

Upgrade the workspace versions and the xtask release check together. Run
`just ci-fast`, lint both distributions, and complete the
[WinUI checklist](../windows/ui-foundation.md) before shipping.
