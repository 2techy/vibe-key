# ADR 0002: Native UI per platform

- Status: Accepted
- Date: 2026-08-03

## Context

Settings surfaces need native lifecycle, accessibility, startup, and window behavior.
A shared widget abstraction would couple unrelated platform frameworks.

## Decision

Each OS owns its presentation implementation. Windows uses WinUI through Reactor in
`platforms/windows/ui`; a future macOS application may use SwiftUI/AppKit. UIs share
settings, IPC, localization, and updater contracts, not view types or widget trees.

## Consequences

Presentation code can follow platform conventions. Product behavior shared by two
UIs must first be expressed as a portable contract instead of copied into both views.
