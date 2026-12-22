//! Privacy-filtered ZIP report generation.

use std::{
    fs::File,
    io::{BufRead, BufReader, Write},
    path::{Component, Path},
};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    DIAGNOSTIC_SCHEMA_VERSION, DiagnosticRecord, DiagnosticsError, ReportManifest,
    retention::log_files,
};

/// Creates a ZIP report containing only schema-v2 records that deserialize to the typed contract.
pub fn create_report(
    directory: &Path,
    destination: &Path,
    manifest: &ReportManifest,
) -> Result<(), DiagnosticsError> {
    let file = File::create(destination)?;
    let mut archive = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    archive.start_file("manifest.json", options)?;
    serde_json::to_writer_pretty(&mut archive, manifest)?;
    write_logs(directory, &mut archive, options)?;
    archive.finish()?;
    Ok(())
}

fn write_logs(
    directory: &Path,
    archive: &mut ZipWriter<File>,
    options: SimpleFileOptions,
) -> Result<(), DiagnosticsError> {
    for path in log_files(directory)? {
        let records = sanitized_records(&path)?;
        if records.is_empty() {
            continue;
        }
        let relative = path.strip_prefix(directory).unwrap_or(&path);
        let archive_path = archive_log_path(relative);
        archive.start_file(archive_path, options)?;
        for record in records {
            serde_json::to_writer(&mut *archive, &record)?;
            archive.write_all(b"\n")?;
        }
    }
    Ok(())
}

fn archive_log_path(relative: &Path) -> String {
    let components = relative
        .components()
        .filter_map(|component| match component {
            Component::Normal(value) => Some(value.to_string_lossy()),
            _ => None,
        });
    std::iter::once("logs".into())
        .chain(components)
        .collect::<Vec<_>>()
        .join("/")
}

fn sanitized_records(path: &Path) -> Result<Vec<DiagnosticRecord>, DiagnosticsError> {
    let reader = BufReader::new(File::open(path)?);
    Ok(reader
        .lines()
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_str::<DiagnosticRecord>(&line).ok())
        .filter(|record| record.schema_version == DIAGNOSTIC_SCHEMA_VERSION)
        .filter(DiagnosticRecord::is_privacy_safe)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        DiagnosticDomain, DiagnosticEvent, DiagnosticOperation, DiagnosticState, ProcessRole,
    };
    use std::{
        io::Read,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn record(timestamp: u64) -> DiagnosticRecord {
        DiagnosticRecord {
            schema_version: DIAGNOSTIC_SCHEMA_VERSION,
            timestamp_utc: "2026-08-13T00:00:00Z".into(),
            timestamp_unix_ms: timestamp,
            app_version: "1.0.0".into(),
            os_name: "Windows".into(),
            os_version: "10.0.22631".into(),
            arch: "x64".into(),
            process_role: ProcessRole::Runtime,
            process_id: 42,
            session_started_at_utc: "2026-08-13T00:00:00Z".into(),
            sequence: 0,
            dropped_events: 0,
            event: DiagnosticEvent::new(
                DiagnosticDomain::Output,
                DiagnosticOperation::Deliver,
                DiagnosticState::Partial,
            ),
        }
    }

    fn manifest() -> ReportManifest {
        ReportManifest {
            app_version: "1.0.0".into(),
            os_version: "Windows".into(),
            distribution: "standalone".into(),
            created_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            diagnostic_schema_version: DIAGNOSTIC_SCHEMA_VERSION,
            privacy: "typed-operational-events-v2-only",
        }
    }

    fn directory(name: &str) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "vibekey-report-{name}-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn cases_report_preserves_tree_and_rejects_v1_and_untyped_lines_and_report_paths_are_deterministic()
     {
        report_preserves_tree_and_rejects_v1_and_untyped_lines();
        report_paths_are_deterministic();
    }

    #[test]
    fn version_filter_accepts_only_controlled_legacy_windows_shapes() {
        let cases = [
            ("10.0.26200", true),
            ("10.0.26200.1", true),
            ("10H1 (build 22631)", true),
            ("10H2 (build 22631.1)", true),
            ("25H2 (build 26200.8894)", true),
            ("25H2 (build 26200.)", false),
            ("25H2 (build 26200)\\secret", false),
            ("25H2 (build 26200)\n", false),
            ("10H3 (build 22631)", false),
            ("10H2 (build 22a631)", false),
            ("10H2 build 22631", false),
            ("Windows 10H2 (build 22631)", false),
            ("10.0.26200 (build 26200)", true),
            ("10.0.26200 (build 26200.1)", false),
            ("10.0.26200 (build x26200)", false),
        ];
        for (version, expected) in cases {
            let mut value = record(1);
            value.os_version = version.to_owned();
            assert_eq!(value.is_privacy_safe(), expected, "{version}");
        }
    }

    fn report_preserves_tree_and_rejects_v1_and_untyped_lines() {
        let directory = directory("tree");
        let day = directory.join("2026-08-13");
        std::fs::create_dir_all(&day).unwrap();
        let mut legacy = record(3);
        legacy.os_version = "25H2 (build 26200.8894)".into();
        let mut unsafe_record = record(2);
        unsafe_record.os_name = "Windows\nsecret".into();
        std::fs::write(
            day.join("runtime.jsonl"),
            format!(
                "secret raw input\n{}\n{}\n{}\n",
                serde_json::to_string(&legacy).unwrap(),
                serde_json::to_string(&record(1)).unwrap(),
                serde_json::to_string(&unsafe_record).unwrap()
            ),
        )
        .unwrap();
        std::fs::write(
            directory.join("runtime-v1.jsonl"),
            r#"{"timestamp_unix":1,"app_version":"1.0.0","process_role":"runtime","event":{"kind":"partial_output"}}"#,
        )
        .unwrap();
        let destination = directory.join("report.zip");
        create_report(&directory, &destination, &manifest()).unwrap();
        let mut archive = zip::ZipArchive::new(File::open(&destination).unwrap()).unwrap();
        let names = archive.file_names().collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(
            names,
            vec!["manifest.json", "logs/2026-08-13/runtime.jsonl"]
        );
        let mut contents = String::new();
        archive
            .by_name("logs/2026-08-13/runtime.jsonl")
            .unwrap()
            .read_to_string(&mut contents)
            .unwrap();
        assert!(contents.contains("\"domain\":\"output\""));
        assert!(contents.contains("\"os_version\":\"10.0.22631\""));
        assert!(contents.contains("25H2 (build 26200.8894)"));
        assert_eq!(contents.lines().count(), 2);
        assert!(!contents.contains("secret raw input"));
        assert!(!contents.contains("Windows\\nsecret"));
        std::fs::remove_dir_all(directory).unwrap();
    }

    fn report_paths_are_deterministic() {
        let directory = directory("order");
        for day in ["2026-08-14", "2026-08-13"] {
            let path = directory.join(day);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(
                path.join("runtime.jsonl"),
                format!("{}\n", serde_json::to_string(&record(1)).unwrap()),
            )
            .unwrap();
        }
        let destination = directory.join("report.zip");
        create_report(&directory, &destination, &manifest()).unwrap();
        let archive = zip::ZipArchive::new(File::open(&destination).unwrap()).unwrap();
        let names = archive.file_names().collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(
            names,
            vec![
                "manifest.json",
                "logs/2026-08-13/runtime.jsonl",
                "logs/2026-08-14/runtime.jsonl"
            ]
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}
