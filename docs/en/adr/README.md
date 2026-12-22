# Architecture Decision Records

These records capture decisions that constrain more than one VibeKey component.
They explain why the current boundaries exist; current behavior remains documented
in the architecture and platform guides.

| ADR | Decision |
| --- | --- |
| [0001](0001-domain-platform-boundary.md) | Domain crates depend on policy, never OS adapters |
| [0002](0002-native-ui-per-platform.md) | Each operating system owns a native UI |
| [0003](0003-windows-process-model.md) | Windows keeps one executable with launcher, runtime, and settings modes |
| [0004](0004-ipc-ownership.md) | Portable schemas and native transports have separate owners |
| [0005](0005-update-trust-boundary.md) | Installation accepts only verified artifacts |
| [0006](0006-windows-distribution-isolation.md) | Standalone and MSIX dependencies remain mutually exclusive |
| [0007](0007-inputmethodkit-strategy.md) | A future macOS adapter starts with InputMethodKit |
| [0008](0008-windows-rs-policy.md) | Windows bindings and Reactor use the same crates.io release |

New records are append-only. Supersede an accepted decision with a new ADR rather
than rewriting its history.
