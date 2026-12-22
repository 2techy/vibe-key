# VibeKey roadmap

**English only** · [Documentation](README.md)

These are areas for evaluation. Use the [technical guides](README.md) for
supported behavior and the [changelog](../../CHANGELOG.md) for shipped changes.

## Windows compatibility

- Reproduce editing issues across browsers, editors, terminals and Office.
  Record the input sequence, visible result and application version in the
  [manual test matrix](windows/runtime.md).
- Evaluate alternative [injection strategies](windows/injection.md) against
  those cases. Keep application-specific policy in profiles and test that a
  focus change discards stale composition.
- Test the [Settings UI](windows/ui-foundation.md) at supported display
  scales and both [distribution channels](releasing.md) on clean machines.

## Input and expansion

Measure accidental conversions on a mixed Vietnamese and English corpus
before adding more automatic restoration rules. Evaluate any shortcut or
dictionary proposal against literal input, case handling, word boundaries
and the [typing benchmarks](benchmarks.md).

## Other platforms

A macOS feasibility test would connect InputMethodKit to the existing runtime
and verify marked text, commit and cancellation. See [ADR 0007](adr/0007-inputmethodkit-strategy.md)
for the proposed adapter. Windows remains the supported desktop platform.
