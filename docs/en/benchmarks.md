# Measure typing performance

**English only** · [Documentation](README.md)

The [composition suite](../../crates/composition/benches/composition.rs) measures Vietnamese
composition. The [input suite](../../crates/input/benches/typing.rs)
includes expansion. Both use logical input. For end-to-end replacement
latency in a real application, see [Windows profiling](windows/profiling.md).

## Compare a change locally

Use the same machine, Rust toolchain and power settings for both runs.
Save the baseline before changing the implementation.

```powershell
just bench --save-baseline before
just bench-input --save-baseline before
```

After the change, run the same workloads against the baseline.

```powershell
just bench --baseline before
just bench-input --baseline before
```

Criterion writes reports to `target/criterion`. Use `--quick` for a smoke
run. Compare the same workload and unit across revisions. Include the
commits, machine, toolchain, median and confidence interval when reporting a
change. Repeat noisy measurements before attributing them to the code.

## Interpret the workloads

| Workload | Timed work |
| --- | --- |
| Typing | Reset a reused engine and feed the word using Telex, Simple Telex or VNI. Throughput counts logical keys. |
| Reuse | Type `được` and reset 100 times. Throughput counts sessions. |
| Backspace | Delete the four visible characters of `được` with setup outside the timer. Empty-session Backspace is measured separately. |
| Long literals | Replay 8, 16, 24, 32 or 33 copies of `b` around the composition limit. |
| Input pipeline | Type `được`, `hello` or `dc` including the final Space in a reused session. A table size of zero disables expansion. The other sizes are 1,000, 10,000 and 100,000 rules with only `dc` matching. Table construction is excluded. |

## Read the scheduled comparison

[Scheduled CI](../../.github/workflows/ci-scheduled.yml) runs the candidate
workloads against the default branch commit and its first parent. Both run
sequentially on one runner with separate build directories. Check the spelling
corpus and edit property results before comparing times. The summary records
baseline failures separately. Timing changes are informational.

To render the same Markdown report from two separate Criterion output
directories, pass the baseline directory, candidate directory and revision
labels in that order.

```powershell
cargo xtask report-benchmarks baseline/criterion candidate/criterion BASE_REV CAND_REV
```
