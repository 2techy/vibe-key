# Core concepts

**English** · [Tiếng Việt](../vi/concepts.md)

Follow the input `dduowcj` through [VibeKey's pipeline](architecture.md).
With Telex, the user sees `được`. The engine keeps enough information to edit
that word. The expansion session sees the displayed text.

## Input and context

| Term | Meaning |
| --- | --- |
| Physical key | An operating-system key transition with modifier state. A main-row digit and a numpad digit can produce the same text through different physical events. |
| Logical character | A Unicode scalar supplied to the typing session after platform interpretation. The engine receives `EngineInput::Character` for eligible characters. |
| Input method | A policy mapping characters to commands. Telex uses letters, Simple Telex keeps standalone `w` literal, and VNI uses digits. |
| Boundary | Space, Enter, Tab or punctuation. Ends composition and can trigger expansion. A punctuation mark can also continue an abbreviation. |
| Context invalidation | A change such as navigation, loss of focus or partial output that makes the text before the caret uncertain. The input pipeline discards transient state without expanding anything. |

## Composition

A [composition session](composition.md) tracks a word while the user can still edit
it. The **raw input** is the logical sequence before Vietnamese transforms.
The **canonical buffer** stores each letter's base, case, shape and stroke,
plus tone and position information for the word. Rendering produces
precomposed Unicode.

A **command** requests a change such as a horn, breve, circumflex, stroke,
tone or tone removal. Each possible result is a **candidate**. Phonology
classifies candidates as complete (`Valid`), capable of becoming complete
(`ValidPrefix`) or unsupported (`Invalid`). The engine prefers valid results
over prefixes and uses a deterministic order within each class.
**Tone placement** selects the vowel carrying the mark, as in traditional
`hòa` and modern `hoà`.

### Horn pairs

Typing order determines which state the sequence `uo` passes through.

| State | Meaning |
| --- | --- |
| Pending horn | The buffer shows `uơ` and can still turn `u` into `ư`. |
| Pending pair | A horned `ư` waits for `o` to complete `ươ`. |
| Incomplete pair | VNI retains `ưo` until another shape command completes the pair. |
| Confirmed pair | The pair is complete. Later edits do not implicitly demote it. |

## Editing and recovery

- A **checkpoint** captures the state before a repeatable transform. Repeating
  a modifier can undo the transform and make the trigger literal. VNI `a11`
  gives `a1`.
- **Replay** rebuilds the word from retained input. Its trace links visible
  changes to raw inputs so Backspace removes the right keys.
- **Rollback** marks a trigger as literal during replay when a transform
  cannot be kept.
- **Restore** requests a visible edit that brings back literal characters.
  Explicit raw restoration ends the composition even if no edit is necessary.

An **output action** is the engine's request to pass the input through,
replace a visible suffix, restore literal text or clear the composition.
The input pipeline uses it to maintain the visible token and produce a platform
effect. See [Windows text injection](windows/injection.md) for delivery.

## Expansion

An [expansion rule](text-expansion.md) maps an ASCII abbreviation to a
single-line Unicode replacement. The **visible token** is the text expected
immediately before the caret, updated through ordinary typing and composition
edits. At a qualifying boundary the session looks up that entire token.
For example, a `dc` rule can replace `dc` but leaves `149dc` unchanged.
