# ADR 0007: Future InputMethodKit strategy

- Status: Accepted
- Date: 2026-08-03

## Context

macOS provides an input-method lifecycle and marked-text model that differs from
Windows global hooks and `SendInput`.

## Decision

A future macOS typing adapter starts with InputMethodKit. It translates callbacks
to `Input` and maps `InputEffect` to marked or committed text. XPC may carry the
portable IPC schema, while native status and settings surfaces use macOS frameworks.
CGEventTap is not the primary input architecture.

## Consequences

The macOS spike validates an end-to-end adapter before choosing packaging or updater
technology. No unused Swift, Xcode project, or macOS cfg is added during Windows
structure work.
