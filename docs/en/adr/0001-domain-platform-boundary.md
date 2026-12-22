# ADR 0001: Domain and platform boundary

- Status: Accepted
- Date: 2026-08-03

## Context

VibeKey must preserve one composition model while allowing Windows and future
platforms to observe different physical input and deliver different native output.

## Decision

Reusable policy lives in `crates`; OS adapters live in `platforms/<os>`; executable
assembly lives in `apps`. Dependencies point from apps to platform adapters and from
platform adapters to domain crates. Domain public APIs contain no Win32 or WinUI
types. `cargo xtask architecture-check` enforces package locations and forbidden
dependency edges.

## Consequences

Adding a platform does not move existing domain code. Platform adapters may map
native events into domain contracts, but platform exceptions cannot leak back into
the engine or portable input pipeline.
