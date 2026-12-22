# ADR 0006: Windows distribution isolation

- Status: Accepted
- Date: 2026-08-03

## Context

Standalone releases need signed HTTP delivery and an installer. Store/MSIX builds
must use Store APIs and must not carry standalone networking or signature code.

## Decision

`standalone-distribution` and `msix-distribution` are mutually exclusive assembly
features. Standalone behavior is positively gated with
`#[cfg(feature = "standalone-distribution")]`. MSIX dependency graphs are audited to
exclude `ureq` and Minisign verification. Windows packaging sources live under
`platforms/windows/distribution`.

## Consequences

Each artifact has one update authority and a smaller dependency surface. Both feature
sets must pass lint, tests, architecture checks, and packaging audits independently.
