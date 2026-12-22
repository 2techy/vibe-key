# Windows Runtime Profiling

**English** · [Tiếng Việt](../../vi/windows/profiling.md)

Use these procedures to measure input latency, runtime resource use, and
Settings startup. Record the executable build, Windows build, architecture,
target application version, and workload with each result. Compare equivalent
conditions; host load and installed hooks can affect timings.

## Input latency report

Profiling is off by default. Exit the resident instance first. Run the
following in PowerShell, type replacements such as Telex `af` in a scratch
document, then exit VibeKey from the tray to finish the report.

```powershell
$report = Join-Path $env:TEMP "vibekey-$([guid]::NewGuid()).csv"
$env:VIBEKEY_INPUT_LATENCY_REPORT = $report
try { just run-runtime } finally { Remove-Item Env:VIBEKEY_INPUT_LATENCY_REPORT }
Import-Csv $report
```

Use a new path. If the file already exists or cannot be created, typing
continues with profiling disabled. For representative timings launch a release
build with `--runtime` under the same environment variable. Compare the same
build profile, app and workload. Forced termination can leave an empty file.

With profiling disabled, hook and submission wrappers check thread-local
state and skip timing, sample allocation and report I/O. The hook thread keeps
durations for the first 8,192 attempted batches in preallocated memory. After
hooks are removed, the CSV reports counts and nearest-rank p50, p95 and p99 in
nanoseconds, without key or window data.

| Stage | Interval |
| --- | --- |
| `hook_to_send` | After marker filtering, before trying the state lock, through native batch preparation |
| `send_input` | Time inside the Windows submission call |
| `hook_to_send_complete` | Both intervals summed per batch before computing percentiles |

Pass-through keys contribute no samples. Failed and partial submissions count.
The measurement ends when Windows returns, before host processing can be
confirmed. The adapter tracks modifiers locally and reuses the foreground
profile. No per-key layout or foreground queries are needed. Each replacement
uses one submission, including any Chromium prefix.

For a repeatable test with simulated submission and no global hooks, run
`just test "-p vibekey-windows-runtime --release --no-capture latency_samples_follow"`.
It times adapter processing and native conversion for 2,048 Telex replacements.
Each profile processes 512 repetitions each of `af` and `uow` with spaces.
Default submits 4 and 8 events respectively; Chromium submits 8 and 12.
The simulated call excludes Windows delivery and acquisition of the state
lock used by hook callbacks.

To exercise real input on an unlocked Windows desktop, release modifiers and
leave the keyboard and mouse idle while running this opt-in test.

```powershell
just test "-p vibekey-windows-runtime --release --no-capture --run-ignored only live_win32_replacement_latency"
```

The test opens a private Win32 EDIT control, seeds `a` locally and feeds the
Telex transitions into the hook backend through its non-blocking state lock.
It uses real Backspace and Unicode events. A temporary hook checks focus
during dispatch.
The test stops on focus loss, a held modifier or unexpected text.
`edit_text_observed` measures from processing `f` until the control contains
exactly `à`, including message pumping and text queries. Physical key arrival,
screen paint and display latency are outside this interval.

## Interpret the measurements

An optimized Rust 1.95 probe measured about 4 ns median per pair of disabled
profiling checks over 11 paired runs of eight million calls per variant.
The callback was simulated and excluded hooks and input delivery.

In the [VS Code 1.150.0 check](runtime.md#manual-compatibility-checks),
the following p50/p95 values measure milliseconds per replacement batch
through `SendInput` for 64 words per profile. Autosave time is excluded.

| Telex | Batches per profile | Chromium | Default |
| --- | ---: | ---: | ---: |
| `af` | 64 | 5.03 / 7.08 | 2.59 / 3.99 |
| `uow` | 64 | 7.56 / 10.09 | 4.70 / 5.86 |
| `dduowcj` | 192 | 7.44 / 12.29 | 5.02 / 8.80 |

Reversing profile order in a 32-word sample gave Chromium and Default
medians of 4.78 and 3.59 ms for `af`, and 8.09 and 8.15 ms for `uow`.
Compare repeated runs before drawing conclusions from small differences.

## Resource soak

Build the standalone x64 executable with `just release x64` before starting
the test runtime. The executable is
`target\x86_64-pc-windows-msvc\release\vibekey-windows.exe`. Start it with
`--runtime` in a test session with no VibeKey resident instance. Use a fresh
report path and replace `1234` with the new resident process ID. Leave the
runtime idle for a baseline, or use the machine normally to capture a workload.

```powershell
$runtimePid = 1234
$soakReport = Join-Path $env:TEMP "vibekey-soak-$([guid]::NewGuid()).csv"
.\platforms\windows\scripts\measure-windows-runtime.ps1 -RuntimePid $runtimePid -ReportPath $soakReport -DurationSeconds 14400 -IntervalSeconds 60
```

The CSV records cumulative CPU time, interval CPU percentage relative to one
logical core, working set, private bytes, handle and thread counts. If the
process exits, the script writes a final status row with its exit code and
ends. Compare resource levels over the soak and check the end of each workload
period for persistent growth.

## Settings startup

Use the matching release executable and an interactive desktop with Settings
closed. Keep the designated runtime running throughout. The script checks that
the designated resident owns the tray window and Settings is closed before
each launch. It launches `--settings` with temporary application-data
directories, waits for the main window, closes the child process, and repeats.
Leave the test windows untouched while it runs.

```powershell
$settingsReport = Join-Path $env:TEMP "vibekey-settings-$([guid]::NewGuid()).csv"
.\platforms\windows\scripts\measure-windows-runtime.ps1 -RuntimePid $runtimePid -ReportPath $settingsReport -SettingsExe .\target\x86_64-pc-windows-msvc\release\vibekey-windows.exe -SettingsCycles 10
```

Startup measures elapsed time until the first visible main window is found by
25 ms polling. The CSV also includes Settings resource usage at discovery,
close time, and resident resource usage after each close. Inspect the cycle
series for startup changes and persistent resident growth.
