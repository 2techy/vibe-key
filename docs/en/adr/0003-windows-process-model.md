# ADR 0003: Windows process model

- Status: Accepted
- Date: 2026-08-03

## Context

Typing must remain resident while Settings opens and closes, but shipping multiple
Windows executables would complicate startup, packaging, and upgrade ownership.

## Decision

`vibekey-windows.exe` remains one binary with launcher, `--runtime`, and `--settings`
modes. The resident runtime owns hooks, tray, active typing state, and update
operations. The on-demand settings mode owns one native window. Named mutexes enforce
one instance of each long-lived role.

## Consequences

Closing Settings does not stop typing or an update. Mode dispatch stays in the app
crate; Win32 runtime behavior stays in `vibekey-windows-runtime`.
