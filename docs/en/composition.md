# Vietnamese composition engine

**English** · [Tiếng Việt](../vi/composition.md)

`vibekey-composition` processes one word at a time. It accepts logical input and
returns edits to the visible text before the caret. The default configuration
uses Telex with traditional tone placement.

```rust
use vibekey_composition::{Engine, EngineInput, OutputAction};

let mut engine = Engine::default();
assert_eq!(engine.process(EngineInput::Character('a')), OutputAction::PassThrough);
assert_eq!(
    engine.process(EngineInput::Character('s')),
    OutputAction::Replace { delete_count: 1, text: "á".into() }
);
assert_eq!(engine.composing_text(), "á");
```

Use `Engine::new(EngineConfig)` for an explicit method and placement policy.
`set_config` resets composition. `is_composing` checks for active letters
without rendering a string.

## Input methods

| Operation | Telex | Simple Telex | VNI |
| --- | --- | --- | --- |
| Acute, grave, hook, tilde, dot below | `s f r x j` | `s f r x j` | `1 2 3 4 5` |
| Circumflex | `aa ee oo` | `aa ee oo` | `6` |
| Horn, breve | `w` | `w` | `7`, `8` |
| Stroke | `dd` | `dd` | `9` |
| Remove tone | `z` | `z` | `0` |
| Standalone `w` | Can produce `ư` | Literal `w` | Literal `w` |

The [platform adapter](windows/runtime.md) decides which physical digits
qualify as VNI commands. The Rust variant is `InputMethod::Vni` and the
[settings](settings.md) value is `VNI`.

## Public edit contract

`EngineInput::Character` adds one logical character. `Backspace` removes the
input associated with one visible deletion and replays the remainder.
`RestoreRaw` compares the rendered word with the retained input and clears
the session. `Reset` discards composition without editing the host.

| `OutputAction` | Meaning |
| --- | --- |
| `PassThrough` | Let the current input reach the host normally. |
| `Replace` | Consume the input and replace the changed suffix. |
| `Restore` | Apply a suffix edit that restores literal characters. |
| `ClearBuffer` | Clear context with no visible edit, including a raw restore with identical text or an empty session. |

For both edit variants, `delete_count` counts Unicode scalar values immediately
before the caret. `text` contains only the new suffix in precomposed Unicode.
Unchanged prefixes stay in place. For example, restoring `việt` to `vieejt`
deletes two characters and inserts `eejt`.

The [input pipeline](architecture.md) observes the result for [text expansion](text-expansion.md)
and translates it to an `InputEffect`. [Native delivery](windows/injection.md)
and invalidation for focus changes, navigation or incomplete delivery belong
to the platform layer.

## Session and replay

The engine tracks at most 32 raw inputs, including modifiers. The canonical
buffer also holds up to 32 letters. An unsupported character or a key that
would exceed the raw limit clears the session and passes through.

Each step links raw input to letters and transforms. A new key can reuse
the previous replay state while its checkpoints remain valid. Backspace
replays from the beginning. For example, deleting the last character after
`cof` → `cò` leaves `c`. After `coff` → `cof`, deletion leaves `co` without
reactivating the tone.

A repeated modifier can restore a checkpoint and become literal. Repeating the
current tone after overrides removes the whole tone sequence and keeps the
last trigger, as in `asff` → `af`. A rollback replays a failed modifier as
literal. End-of-input horn promotion also forces a fresh replay on the next
key because more letters can change the decision. See
[Core concepts](concepts.md) for horn-pair states.

## Candidate selection and tone placement

1. Method policy maps a trigger to a shared command.
2. The transform produces possible target buffers in priority order.
3. Phonology classifies the candidates. Resolution prefers `Valid`, then
   `ValidPrefix`, retaining order within each class.
4. The engine commits a selected candidate and checkpoint. Without an
   acceptable candidate it keeps literal input or rolls back a provisional
   transform.

For Telex `dduowcj`, `dd` gives `đ`, `uo` adds two vowels, `w` forms the
horn pair, `c` closes the syllable and `j` adds the dot below to yield `được`.
Traditional and modern placement choose different target vowels for `hoaf`
(`hòa` and `hoà`). Syllables ending in `c`, `ch`, `p` or `t` admit only acute
and dot tones. If a later letter invalidates a VNI transform, the engine
restores the raw keys and ends composition. Thus `a1b` and `hu2t` remain
literal while `hu1t` gives `hút`.

## Source map and verification

| Under `crates/composition/src` | Responsibility |
| --- | --- |
| `engine.rs`, `composer.rs` | Public lifecycle and composer selection |
| `composition/` | Raw input, canonical state and replay outcomes |
| `methods/telex/`, `methods/vni/` | Input eligibility and method policy |
| `methods/common/` | Commands, transforms, candidate resolution and replay. The processor separates transitions, horn handling and edit traces. |
| `phonology/` | Syllable analysis and tone targets |
| `buffer.rs`, `unicode.rs`, `edit.rs` | Canonical letters, rendering and suffix edits |

```powershell
just test-unit "-p vibekey-composition"
just test "-p vibekey-composition -p vibekey-input"
```

Cover valid, partial and invalid syllables, restore, Backspace, reset, overflow,
`gi`/`qu`, `uơ`/`ươ`, typing order and word boundaries. See
[Testing](testing.md) and [Composition benchmarks](benchmarks.md).
