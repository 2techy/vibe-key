//! Privacy-filtered ZIP report generation.

use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Write},
    path::{Component, Path},
    time::{SystemTime, UNIX_EPOCH},
};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    DIAGNOSTIC_SCHEMA_VERSION, DiagnosticRecord, DiagnosticsError, ReportManifest,
    retention::log_files,
};

/// Saves a privacy-filtered ZIP and returns the number of schema-2 events written.
/// A count of zero means that the archive contains only the manifest.
pub fn create_report(
    directory: &Path,
    destination: &Path,
    manifest: &ReportManifest,
) -> Result<usize, DiagnosticsError> {
    // Keep a previous report intact if reading a log or finalizing the ZIP fails.
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary =
        destination.with_file_name(format!(".vibekey-{}-{nonce}.tmp", std::process::id()));
    let file = File::create_new(&temporary)?;
    let result = write_archive(directory, file, manifest).and_then(|count| {
        fs::rename(&temporary, destination)?;
        Ok(count)
    });
    if result.is_err() {
        // Only remove our own file, preserving the original failure.
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_archive(
    directory: &Path,
    file: File,
    manifest: &ReportManifest,
) -> Result<usize, DiagnosticsError> {
    let mut archive = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    archive.start_file("manifest.json", options)?;
    serde_json::to_writer_pretty(&mut archive, manifest)?;
    let count = write_logs(directory, &mut archive, options)?;
    archive.finish()?.sync_all()?;
    Ok(count)
}

fn write_logs(
    directory: &Path,
    archive: &mut ZipWriter<File>,
    options: SimpleFileOptions,
) -> Result<usize, DiagnosticsError> {
    let mut count = 0;
    for path in log_files(directory)? {
        let records = sanitized_records(BufReader::new(File::open(&path)?))?;
        if records.is_empty() {
            continue;
        }
        let relative = path.strip_prefix(directory).unwrap_or(&path);
        let archive_path = archive_log_path(relative);
        archive.start_file(archive_path, options)?;
        for record in records {
            serde_json::to_writer(&mut *archive, &record)?;
            archive.write_all(b"\n")?;
            count += 1;
        }
    }
    Ok(count)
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

fn sanitized_records<R: BufRead>(reader: R) -> Result<Vec<DiagnosticRecord>, DiagnosticsError> {
    let mut records = Vec::new();
    for line in reader.split(b'\n') {
        let line = line?;
        if let Ok(record) = serde_json::from_slice::<DiagnosticRecord>(&line)
            && record.schema_version == DIAGNOSTIC_SCHEMA_VERSION
            && record.is_privacy_safe()
        {
            records.push(record);
        }
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        DiagnosticDomain, DiagnosticEvent, DiagnosticOperation, DiagnosticState, ProcessRole,
    };
    use std::{
        io::{self, Read},
        sync::atomic::{AtomicU64, Ordering},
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
        assert_eq!(
            create_report(&directory, &destination, &manifest()).unwrap(),
            2
        );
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

    #[test]
    fn empty_and_filtered_logs_emit_zero_records() {
        let directory = directory("empty-filtered");
        let destination = directory.join("report.zip");
        assert_eq!(
            create_report(&directory, &destination, &manifest()).unwrap(),
            0
        );
        let mut old_schema = record(1);
        old_schema.schema_version = 1;
        let mut unsafe_record = record(2);
        unsafe_record.arch = "x64\nsecret".into();
        std::fs::write(
            directory.join("runtime.jsonl"),
            format!(
                "not json\n{}\n{}\n",
                serde_json::to_string(&old_schema).unwrap(),
                serde_json::to_string(&unsafe_record).unwrap()
            ),
        )
        .unwrap();
        assert_eq!(
            create_report(&directory, &destination, &manifest()).unwrap(),
            0
        );
        let archive = zip::ZipArchive::new(File::open(destination).unwrap()).unwrap();
        assert_eq!(archive.len(), 1);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_export_preserves_existing_report_and_removes_temporary_file() {
        let root = directory("failed-export");
        let destination = root.join("report.zip");
        let invalid_source = root.join("not-a-directory");
        fs::write(&destination, b"previous report").unwrap();
        fs::write(&invalid_source, b"").unwrap();

        assert!(matches!(
            create_report(&invalid_source, &destination, &manifest()),
            Err(DiagnosticsError::Io(_))
        ));
        assert_eq!(fs::read(&destination).unwrap(), b"previous report");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn line_read_errors_are_returned() {
        struct FailingReader;

        impl Read for FailingReader {
            fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("read failed"))
            }
        }

        let error = sanitized_records(BufReader::new(FailingReader)).unwrap_err();
        assert!(matches!(error, DiagnosticsError::Io(_)));
    }
}
