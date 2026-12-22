# ADR 0004: IPC ownership

- Status: Accepted
- Date: 2026-08-03

## Context

Runtime and Settings exchange versioned state, while Windows messages and a future
XPC transport have different delivery constraints.

## Decision

`vibekey-ipc` owns portable envelopes, request identifiers, snapshots, protocol
versions, and codecs. A platform runtime owns transport, process discovery, retry,
and wake-up signals. Large snapshots use atomic files; small Windows messages only
signal commands or revision changes. The resident runtime is authority for active
state.

## Consequences

Transports can change without changing schemas. Receivers reject unsupported
protocol versions and stale revisions; UI persistence success precedes reload
notification.
