# Local diagnostics

**English** · [Tiếng Việt](../vi/diagnostics.md)

Recording is off by default. Enable diagnostics in Settings when you need a
record of runtime or Settings operations. Files stay on the device unless you
share them. Turning recording off leaves existing files in place.

## Collect a report

1. Under **Support**, enable **Diagnostic data**, reproduce the issue and
   note the time and application.
2. Open Support. Check for a runtime, hook or output warning. The check reads
   the latest compatibility snapshot without sending input to the application.
3. Select **Generate package** and choose where to save the ZIP. Check that `logs/` contains
   records for the period of interest. A ZIP containing only `manifest.json`
   has no usable event data. Use the option to open the diagnostics folder to
   check whether local records exist.
4. Review the report before sharing it. You can turn off recording and clear
   local logs from Support. Keep track of any exported ZIP files separately.

The report filter can omit local records when the Windows version includes
a display label such as `25H2 (build 26200.8894)`. An empty report alone
does not show that recording was disabled. Avoid sharing unfiltered logs.

## Privacy and report contents

The event schema omits keystrokes, raw and composed text, expansion values,
clipboard contents, window titles, command lines and full executable paths.
Compatibility events may identify the foreground application by executable
basename and window class. They can also include process architecture,
emulation status, input mode, typing method and output profile. Operational
events describe hook and output health.

The report writer parses JSONL records, selects schema 2, checks metadata
and serializes accepted records under `logs/` in sorted path order. It skips
files with no qualifying records. The checks reject path separators, control
characters and excessive lengths in application identifiers. The ZIP manifest
lists the application version, platform, distribution, creation time, schema
version and privacy identifier. VibeKey does not upload reports or collect
crash dumps.

## Storage and retention

Windows stores logs in `%APPDATA%\VibeKey\diagnostics`. Each process writes
separate JSONL files under UTC date directories. Names include the process
role, UTC time and process ID. The writer rotates at a date change and starts
a numbered segment before the file exceeds approximately 4 MiB.

At startup and rotation, the recorder prunes `.jsonl` files older than seven
days. Above 12 MiB it removes the oldest files down to 10 MiB. Pruning and
clearing include nested and older-format logs and remove empty directories.
The limits are checked at those points, so usage can temporarily exceed them.

## Reading an event

Each operation owner supplies a typed event. For example, a successful
settings application has this payload.

```json
{
  "domain": "settings",
  "operation": "apply",
  "state": "succeeded"
}
```

The optional fields are `target`, `reason`, `reset_reason` and `compatibility`.
The enclosing record includes the schema and app versions, UTC and Unix
timestamps, OS information, architecture, process role and ID, recorder start
time, sequence number and cumulative count of events dropped by a full queue.

Each recorder has a bounded queue of 256 entries. Producers do not wait for
capacity. The background writer requests a flush after 64 records, one idle
second, rotation or shutdown. Frequent successful mouse and navigation resets
are rate-limited per reason. A new recorder session can begin within the same
process when recording is enabled.

See [Settings](settings.md) and [Windows runtime](windows/runtime.md) for the
settings revision and foreground context associated with these events.
