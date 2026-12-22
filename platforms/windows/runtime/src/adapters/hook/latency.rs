//! Opt-in timings owned by the hook thread. Only aggregate durations leave memory.

use std::{
    cell::RefCell,
    fs::File,
    io::{self, Write},
    time::{Duration, Instant},
};

const MAX_BATCHES: usize = 8192;

thread_local! {
    static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) };
}

struct Probe {
    started: Option<Instant>,
    batches: Vec<Batch>,
}

struct Batch {
    preparation: Duration,
    submission: Duration,
}

/// Allocate before installing hooks and write only after removing them.
pub(super) fn profile_runtime<T>(run: impl FnOnce() -> T) -> T {
    let Some(path) = std::env::var_os("VIBEKEY_INPUT_LATENCY_REPORT") else {
        return run();
    };
    let file = match File::create_new(path) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("Cannot create VibeKey latency report: {error}");
            return run();
        }
    };
    let (result, report) = profile_to(file, run);
    if let Err(error) = report {
        eprintln!("Cannot write VibeKey latency report: {error}");
    }
    result
}

pub(super) fn profile_to<T>(out: impl Write, run: impl FnOnce() -> T) -> (T, io::Result<()>) {
    let (result, mut batches) = capture(run);
    (result, write_report(out, &mut batches))
}

fn capture<T>(run: impl FnOnce() -> T) -> (T, Vec<Batch>) {
    PROBE.set(Some(Probe {
        started: None,
        batches: Vec::with_capacity(MAX_BATCHES),
    }));
    let result = run();
    let batches = PROBE.take().map(|probe| probe.batches).unwrap_or_default();
    (result, batches)
}

/// Start after marker filtering, before the non-blocking runtime lock.
/// A reentrant callback must not replace the outer hook's timestamp.
pub(super) fn measure_hook<T>(handle: impl FnOnce() -> T) -> T {
    let active = PROBE.with_borrow_mut(|slot| {
        let Some(probe) = slot else { return false };
        if probe.started.is_some() || probe.batches.len() >= MAX_BATCHES {
            return false;
        }
        probe.started = Some(Instant::now());
        true
    });
    let result = handle();
    if active {
        PROBE.with_borrow_mut(|slot| {
            if let Some(probe) = slot {
                probe.started = None;
            }
        });
    }
    result
}

pub(super) fn measure_send<T>(send: impl FnOnce() -> T) -> T {
    let Some(started) = PROBE.with_borrow(|slot| slot.as_ref()?.started) else {
        return send();
    };
    // SendInput may synchronously reenter the hook. Hold no borrow across it.
    let submitting = Instant::now();
    let result = send();
    let submission = submitting.elapsed();
    PROBE.with_borrow_mut(|slot| {
        if let Some(probe) = slot
            .as_mut()
            .filter(|probe| probe.batches.len() < MAX_BATCHES)
        {
            probe.batches.push(Batch {
                preparation: submitting.duration_since(started),
                submission,
            });
        }
    });
    result
}

fn write_report(mut out: impl Write, batches: &mut [Batch]) -> io::Result<()> {
    writeln!(out, "stage,batches,p50_ns,p95_ns,p99_ns")?;
    type Stage = (&'static str, fn(&Batch) -> Duration);
    let stages: [Stage; 3] = [
        ("hook_to_send", |b| b.preparation),
        ("send_input", |b| b.submission),
        ("hook_to_send_complete", |b| b.preparation + b.submission),
    ];
    for (name, duration) in stages {
        write_stage(&mut out, name, batches, duration)?;
    }
    Ok(())
}

pub(super) fn write_stage<T>(
    mut out: impl Write,
    name: &str,
    samples: &mut [T],
    duration: impl Fn(&T) -> Duration,
) -> io::Result<()> {
    let count = samples.len();
    if count == 0 {
        return Ok(());
    }
    samples.sort_unstable_by_key(&duration);
    let percentile = |p: usize| {
        let index = (count * p).div_ceil(100) - 1;
        duration(&samples[index]).as_nanos()
    };
    writeln!(
        out,
        "{name},{count},{},{},{}",
        percentile(50),
        percentile(95),
        percentile(99)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_use_paired_totals_and_nearest_rank() {
        let mut batches: Vec<_> = (1..=100)
            .rev()
            .map(|n| Batch {
                preparation: Duration::from_nanos(n),
                submission: Duration::from_nanos(100 - n),
            })
            .collect();
        let mut report = Vec::new();
        write_report(&mut report, &mut batches).unwrap();
        let rows = String::from_utf8(report).unwrap();
        assert!(rows.contains("hook_to_send,100,50,95,99"));
        assert!(rows.contains("send_input,100,49,94,98"));
        assert!(rows.contains("hook_to_send_complete,100,100,100,100"));
    }

    #[test]
    fn pass_through_and_reentry_do_not_add_samples() {
        let (_, batches) = capture(|| {
            measure_hook(|| {});
            measure_send(|| {});
            measure_hook(|| measure_send(|| measure_hook(|| {})));
        });
        assert_eq!(batches.len(), 1);
    }

    #[test]
    fn multiple_submissions_in_the_last_hook_cannot_grow_the_buffer() {
        let (_, batches) = capture(|| {
            for _ in 1..MAX_BATCHES {
                measure_hook(|| measure_send(|| {}));
            }
            measure_hook(|| {
                measure_send(|| {});
                measure_send(|| {});
            });
        });
        assert_eq!(batches.len(), MAX_BATCHES);
        assert_eq!(batches.capacity(), MAX_BATCHES);
    }
}
