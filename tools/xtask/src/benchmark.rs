use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};

use serde::Deserialize;

use crate::error::{Error, Result};

#[derive(Deserialize)]
struct Estimates {
    median: Estimate,
}

#[derive(Deserialize)]
struct Estimate {
    point_estimate: f64,
    confidence_interval: ConfidenceInterval,
}

#[derive(Deserialize)]
struct ConfidenceInterval {
    lower_bound: f64,
    upper_bound: f64,
}

type Timings = BTreeMap<String, Estimate>;

pub(crate) fn run(
    baseline: &Path,
    candidate: &Path,
    baseline_revision: &str,
    candidate_revision: &str,
) -> Result<()> {
    let report = summarize(
        &read_timings(baseline)?,
        &read_timings(candidate)?,
        baseline_revision,
        candidate_revision,
    );
    writeln!(io::stdout().lock(), "{report}").map_err(|source| Error::Io {
        path: "stdout".into(),
        source,
    })
}

fn read_timings(root: &Path) -> Result<Timings> {
    let mut timings = Timings::new();
    match fs::read_dir(root) {
        Ok(entries) => collect_timings(root, root, entries, &mut timings)?,
        Err(source)
            if matches!(
                source.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) => {}
        Err(source) => {
            return Err(Error::Io {
                path: root.into(),
                source,
            });
        }
    }
    Ok(timings)
}

fn collect_timings(
    path: &Path,
    root: &Path,
    entries: fs::ReadDir,
    timings: &mut Timings,
) -> Result<()> {
    let io_error = |source| Error::Io {
        path: path.into(),
        source,
    };
    let is_estimate_directory = path != root && path.ends_with("new");
    for entry in entries {
        let entry = entry.map_err(io_error)?;
        let child = entry.path();
        if is_estimate_directory && entry.file_name() == "estimates.json" {
            timings.insert(workload_name(root, path), read_estimate(&child)?);
        } else if entry.file_type().map_err(io_error)?.is_dir() {
            let entries = fs::read_dir(&child).map_err(|source| Error::Io {
                path: child.clone(),
                source,
            })?;
            collect_timings(&child, root, entries, timings)?;
        }
    }
    Ok(())
}

fn workload_name(root: &Path, directory: &Path) -> String {
    let name = directory
        .parent()
        .and_then(|path| path.strip_prefix(root).ok())
        .unwrap_or(Path::new(""))
        .iter()
        .map(|component| component.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    if name.is_empty() {
        ".".to_owned()
    } else {
        name
    }
}

fn read_estimate(path: &Path) -> Result<Estimate> {
    let bytes = fs::read(path).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })?;
    let estimates: Estimates = serde_json::from_slice(&bytes).map_err(|source| Error::Json {
        path: path.to_owned(),
        source,
    })?;
    Ok(estimates.median)
}

fn summarize(
    baseline: &Timings,
    candidate: &Timings,
    base_rev: &str,
    candidate_rev: &str,
) -> String {
    let mut sections = vec![format!(
        "## Composition and input benchmarks\n\n\
         Baseline `{base_rev}` and candidate `{candidate_rev}` use the same runner and workload definitions. Timing differences are informational."
    )];

    let rows = baseline
        .iter()
        .filter_map(|(name, before)| {
            candidate
                .get(name)
                .map(|after| comparison_row(name, before, after))
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        sections.push("No matching Criterion workload estimates were produced.".to_owned());
    } else {
        sections.push(format!(
            "Median time per iteration, with Criterion's 95% confidence interval in brackets.\n\n\
             | Workload | Baseline (µs) | Candidate (µs) | Change |\n\
             | --- | ---: | ---: | ---: |\n{}",
            rows.join("\n")
        ));
    }

    for (label, timings, other) in [
        ("Baseline", baseline, candidate),
        ("Candidate", candidate, baseline),
    ] {
        let missing = timings
            .keys()
            .filter(|name| !other.contains_key(*name))
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            sections.push(format!("{label} only — {}", missing.join(", ")));
        }
    }
    sections.join("\n\n")
}

fn comparison_row(name: &str, before: &Estimate, after: &Estimate) -> String {
    let percent = (after.point_estimate / before.point_estimate - 1.0) * 100.0;
    let change = if before.point_estimate > 0.0 && percent.is_finite() {
        format!("{percent:+.1}%")
    } else {
        "n/a".to_owned()
    };
    format!(
        "| `{name}` | {} | {} | {change} |",
        format_timing(before),
        format_timing(after)
    )
}

fn format_timing(estimate: &Estimate) -> String {
    let [point, low, high] = [
        estimate.point_estimate,
        estimate.confidence_interval.lower_bound,
        estimate.confidence_interval.upper_bound,
    ]
    .map(|nanos| {
        format!("{:.5}", nanos / 1_000.0)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    });
    format!("{point} [{low}, {high}]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_lists_shared_and_missing_workloads() {
        fn timing(point_estimate: f64) -> Estimate {
            Estimate {
                point_estimate,
                confidence_interval: ConfidenceInterval {
                    lower_bound: point_estimate * 0.9,
                    upper_bound: point_estimate * 1.1,
                },
            }
        }
        let baseline = Timings::from([
            ("typing/word".into(), timing(500.0)),
            ("old".into(), timing(1_000.0)),
            ("zero".into(), timing(0.0)),
        ]);
        let candidate = Timings::from([
            ("typing/word".into(), timing(400.0)),
            ("new".into(), timing(1_000.0)),
            ("zero".into(), timing(5.0)),
        ]);
        let report = summarize(&baseline, &candidate, "base", "head");
        assert!(report.contains("Baseline `base` and candidate `head`"));
        assert!(
            report.contains("| `typing/word` | 0.5 [0.45, 0.55] | 0.4 [0.36, 0.44] | -20.0% |")
        );
        assert!(report.ends_with("Baseline only — `old`\n\nCandidate only — `new`"));
        assert!(report.contains("| `zero` | 0 [0, 0] | 0.005 [0.0045, 0.0055] | n/a |"));
    }
}
