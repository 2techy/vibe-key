# Text expansion

**English** · [Tiếng Việt](../vi/text-expansion.md)

## Create an abbreviation

1. Open **Text expansion** and turn on **Enable text expansion**.
2. Choose **Add text expansion**. Enter `brb` in **Shortcut** and
   `be right back` in **Replacement text**. Choose **Save**.
3. In English mode, type `brb` followed by Space in Notepad. You should
   see **be right back** followed by a space.

The default rules include `dc` → `được`. The full token must match, so
`149dc` stays unchanged. To transfer rules, see [Import and export](#import-and-export).

## Rules and case

| Field | Constraint |
| --- | --- |
| `shortcut` | 1–64 printable ASCII characters without whitespace. Unique ignoring ASCII case. |
| `value` | 1–1,024 Unicode scalar values, at least one non-whitespace character, no CR or LF. |

The editor and importer trim surrounding whitespace. Use the same conventions
when writing YAML. Lookup ignores ASCII case and examines only letters when
choosing how to capitalize the replacement.

| Typed | Result | Rule |
| --- | --- | --- |
| `dc` | được | Lowercase or no letters preserves the replacement. |
| `Dc` | Được | Initial capital followed by lowercase letters uppercases the first replacement character. |
| `DC` | ĐƯỢC | All capitals, including a single uppercase letter, uppercase the entire replacement. |
| `dC` | được | Mixed case preserves the replacement. |

## Composition and boundaries

`vibekey-input` coordinates the [engine](composition.md) and `vibekey-expansion`.
In Vietnamese mode the expansion session observes the **visible result** of
typing, restoring and deleting. For example, Telex turns `as` into `á`, so an
`as` shortcut cannot match until you restore the raw text. In English mode the
session follows ordinary characters and Backspace directly.

- Space, Enter and Tab finish a token and trigger an exact lookup.
- Punctuation that extends a configured prefix continues the token, even if
  it completes the shortcut. A rule for `->` expands on the next boundary.
- Otherwise the session looks up the token before the punctuation. The same
  punctuation can start another token if it begins a trigger such as `#hcm`.

The input pipeline evaluates the token before ending composition or applying
smart restore. When a structural marker continues a trigger, smart restore
keeps the prefix visible and subsequent characters literal. On a match, the
pipeline returns `InputEffect::ReplaceSuffix`. The [Windows output adapter](windows/injection.md)
handles replacement and the boundary key.

## Session limits

`ExpansionTable` stores rules and normalized prefixes. Windows builds this
table when mapping settings, even if expansion is disabled globally. A profile
can enable it for a specific app. A disabled session receives an empty table.

`ExpansionSession` observes characters, suffix edits and Backspace. An edit
that deletes more than the tracked token clears the session. After the token
exceeds 64 characters, tracking stops until the next boundary or reset.
Deleting part of an overflowing token cannot produce a suffix match.

Context invalidation, configuration changes and partial delivery discard
composition and expansion together. See [Architecture](architecture.md).

## Import and export

In **Text expansion → Import or export**, choose **Export** to back up your
rules or **Import** to preview a file before saving changes.
Export produces a UTF-8 YAML document. The file contains rules only.
Keep personal text out of shared exports.

```yaml
format: vibekey-text-expansions
version: 1
entries:
  - shortcut: dc
    value: được
  - shortcut: "#hcm"
    value: Hồ Chí Minh
```

Import accepts this format and UTF-8 text with one `shortcut:value` per line.
In text files, blank lines and lines beginning with `;` are ignored. The first
colon separates the fields. Write `::colon` to map `:` to `colon`.

The parser accepts up to 1 MiB and 10,000 parsed entries. Invalid UTF-8,
malformed native documents and unsupported versions reject the import.
The preview counts new rules, conflicts with saved rules and invalid rows.
Only the first valid occurrence of each shortcut in the file is retained.
Choose Skip to preserve existing matches or Overwrite to replace them.
[Settings](settings.md) saves the merged document before notifying the runtime.

## Verification

```powershell
just test "-p vibekey-expansion -p vibekey-settings -p vibekey-input"
```

Cover validation limits, case, punctuation prefixes, overflow, visible edits,
Backspace and import conflicts. Use the [Windows matrix](windows/runtime.md)
for delivery in real applications.
