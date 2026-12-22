# ADR 0005: Update trust boundary

- Status: Accepted
- Date: 2026-08-03

## Context

Network metadata and downloaded installers are untrusted until release identity,
target, size, and digest checks complete.

## Decision

`vibekey-updater` owns signed manifest validation, operation coordination, and the
`VerifiedArtifact` boundary. Platform backends choose architecture, cache location,
and installer lifecycle. Installers accept only `VerifiedArtifact`; UI and tray only
request operations and observe status. Release signing remains isolated in
`tools/update-signer`. The portable crate keeps the `vibekey-updater` name because
GitHub/HTTP verification is reusable across operating systems. No update helper is
added until replacing a running executable proves that a constrained helper is
required.

## Consequences

No presentation path can install an arbitrary download. A platform may implement a
different delivery backend while preserving coordinator and verification semantics.
