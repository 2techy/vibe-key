# Windows Text Injection

**English** · [Tiếng Việt](../../vi/windows/injection.md)

The injection component translates platform-independent edit intent into one
bounded batch of synthetic Windows keyboard events.

`vibekey-input` owns the edit intent and passes it to `HookAdapter`.
The hook backend caches the selected output profile, pairs suppressed keys,
and records delivery diagnostics. [`injection.rs`](../../../platforms/windows/runtime/src/adapters/hook/injection.rs)
constructs the plan, converts it to native events, and submits it.

## Responsibilities

Injection owns:

- mapping `InputEffect` to ordered Backspace and Unicode events;
- application-specific output profiles for text insertion behavior;
- UTF-16 encoding;
- the marker attached to every VibeKey-generated event;
- one-call `SendInput` submission and complete-delivery detection.

It does not inspect settings, query focused controls, perform process lookup,
sleep, retry, or add compatibility exceptions to the engine.

## Edit contract

`InputEffect::ReplaceSuffix` provides:

- `delete_utf16`: the suffix length to remove; current engine output and
  expansion triggers use one UTF-16 code unit per deleted visible character;
- `insert`: the suffix to insert.

`CommitText` uses the same native delivery path without deletion. `PassThrough`
and `ResetPlatformComposition` produce no Windows injection plan.

| Action shape | Native intent |
| --- | --- |
| Delete count and text | Delete the suffix, then insert text |
| Delete count only | Delete |
| Text only | Insert |
| No edit | Submit nothing |

The engine does not specify Backspace, selection, or `SendInput`. These are
Windows adapter decisions.

## Planning pipeline

```mermaid
flowchart LR
    Action["InputEffect"]
    Profile["Cached OutputProfile"]
    Plan["InjectionPlan of PlannedInput"]
    Native["Reusable INPUT array"]
    Send["One SendInput call"]
    Result{"All events accepted?"}
    Reset["Runtime resets text context"]

    Action --> Plan
    Profile --> Plan
    Plan --> Native
    Native --> Send
    Send --> Result
    Result -->|No| Reset
```

`InjectionPlan` stores abstract Backspace and Unicode key-down/key-up events.
`SendInputSink` is the only boundary that constructs Windows `INPUT` unions.
Both plan and native buffers retain capacity between edits.

Replacement text is encoded as UTF-16 because `KEYEVENTF_UNICODE` carries one
UTF-16 code unit in `KEYBDINPUT.wScan`. A supplementary character therefore
produces a surrogate pair, with key-down and key-up for each unit.

Every native event:

- uses `INPUT_KEYBOARD`;
- has `time = 0`;
- carries `VIBEKEY_INPUT_MARKER` in `dwExtraInfo`;
- adds `KEYEVENTF_KEYUP` for its release;
- uses the `KEYEVENTF_SCANCODE` Backspace encoding for deletion and
  `KEYEVENTF_UNICODE` for text.

## Output profiles

The runtime chooses a profile when the foreground top-level window changes and
caches it in `HookAdapter`. Planning does not query windows or processes on
each key.

### Default

```text
KEYEVENTF_SCANCODE down/up × delete_count
 wVk = 0, wScan = 0x0E
Unicode down/up × replacement UTF-16 units
```

Every synthetic Backspace uses the hardware scan code for the Backspace key,
regardless of the foreground application. Both key-down and key-up carry
`KEYEVENTF_SCANCODE`, `wVk = 0`, and `wScan = 0x0E`. Only key-up adds
`KEYEVENTF_KEYUP`. This applies to every deletion, including Chromium's extra
Backspace used to remove its temporary autocomplete-breaking character.

### Chromium

A top-level class beginning with `Chrome_WidgetWin_` normally uses Chromium.
Stable VS Code (`Code.exe`, case-insensitive basename) uses Default across
its windows. This removes four events per replacement that deletes and
inserts text. The runtime reuses the foreground process lookup. Browsers,
other Electron apps, Code Insiders and unknown executables with this class
retain Chromium, including when the process lookup fails.
The class-prefix check operates directly on the UTF-16 buffer returned by
`GetClassNameW`. An unavailable class falls back to Default.
For an action that both deletes and inserts:

```text
U+202F down/up
Backspace down/up × (delete_count + 1)
Unicode down/up × replacement UTF-16 units
```

The temporary U+202F NARROW NO-BREAK SPACE breaks Chromium inline autocomplete;
the additional Backspace removes it before insertion. Delete-only and
insert-only actions use the ordinary path.

This profile applies to both browser chrome and editable page content. VibeKey
does not inspect whether focus is in the address bar, an input, a textarea, or
contenteditable.

## Replacing `a` with `á`

For `InputEffect::ReplaceSuffix { delete_utf16: 1, insert: "á" }` under the
default profile:

1. The plan adds Backspace down and up.
2. UTF-16 encoding produces one unit for `á`.
3. The plan adds Unicode down and up with that unit.
4. Native conversion marks all four events with the VibeKey marker.
5. One `SendInput` call submits the complete array.
6. The hook sees the marker on re-entry and passes those events through without
   keyboard, hotkey, engine, or expansion processing.

The runtime separately suppresses the original physical modifier key-down and
its matching key-up.

## Injected-event filtering

Filtering checks the exact `dwExtraInfo` marker before any runtime consumer.
The general `LLKHF_INJECTED` flag is intentionally insufficient: tools such as
PowerToys Mouse Without Borders synthesize events that still represent a user's
physical keyboard and should remain eligible for composition.

Removing or moving marker filtering can cause VibeKey to process its own
Backspace and replacement events recursively.

## Delivery and recovery

Submission is complete only when `SendInput` reports accepting the full plan.
That count confirms Windows accepted the events for injection. It does not
confirm that the target application processed them. If Windows accepts only
part of the batch or rejects it, the adapter requests a context reset. The
pipeline clears composition and expansion after the adapter returns.
A transformation that consumed the physical key still suppresses its release.
A boundary such as Space continues to the application.

The runtime does not retry a suffix. Without knowing which events the target
control handled, retrying could duplicate or delete user text.

`SendInput` is subject to User Interface Privilege Isolation. A normal VibeKey
process cannot inject into a higher-integrity foreground application, and
Windows does not reliably report UIPI as the failure reason.

## Bounded-path invariants

- Plan and native buffers are reused after their first allocation.
- One edit is submitted in one `SendInput` call.
- No delay, synchronization, I/O, accessibility query, or process lookup occurs
  in planning or submission.
- Plan growth is proportional to bounded delete and replacement sizes.
- Physical suppression remains owned by the runtime, not injection.
- Partial delivery and foreground uncertainty reset transient text state.

Splitting batches or adding delays requires measured compatibility evidence and
an updated manual matrix.

## Verification

Automated coverage should include:

- default Backspace and Unicode ordering;
- UTF-16 surrogate pairs;
- delete-only and insert-only actions;
- Chromium prefix and additional Backspace;
- pass-through and clear producing no plan;
- buffer reuse;
- partial-delivery detection;
- exact marker filtering.

Manual browser checks must cover Chrome, Edge, and Brave address bars, input,
textarea, contenteditable, single- and multi-character composition, restore,
and expansion. Confirm there is no visible selection, leaked U+202F, caret
error, lost key, or duplicated text.

When adding an output profile, keep detection outside the planner, document the
event sequence and fallback, add plan tests, and extend the matrix in
[Windows runtime](runtime.md).

## Related documents

- [Common architecture](../architecture.md)
- [Core engine](../composition.md)
- [Text expansion](../text-expansion.md)
- [Windows architecture](architecture.md)
- [Typing runtime](runtime.md)
