#![cfg(feature = "report")]

use std::{
    fs,
    io::Read,
    time::{SystemTime, UNIX_EPOCH},
};
use vibekey_diagnostics::{
    DIAGNOSTIC_SCHEMA_VERSION, DiagnosticDomain, DiagnosticEnvironment, DiagnosticEvent,
    DiagnosticOperation, DiagnosticState, DiagnosticsRecorder, ProcessRole, ReportManifest,
    create_report,
};

#[test]
fn recorded_windows_events_survive_report_export() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("vibekey-export-{}-{nonce}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let recorder = DiagnosticsRecorder::start(
        dir.clone(),
        "1.0.0",
        ProcessRole::Runtime,
        DiagnosticEnvironment {
            os_name: "Windows 11".into(),
            os_version: "10.0.26200.8894".into(),
            arch: "x64".into(),
        },
    )
    .unwrap();
    recorder.record(DiagnosticEvent::new(
        DiagnosticDomain::Process,
        DiagnosticOperation::Start,
        DiagnosticState::Succeeded,
    ));
    drop(recorder);

    let manifest = ReportManifest {
        app_version: "1.0.0".into(),
        os_version: "Windows".into(),
        distribution: "standalone".into(),
        created_at_unix: 0,
        diagnostic_schema_version: DIAGNOSTIC_SCHEMA_VERSION,
        privacy: "typed-operational-events-v2-only",
    };
    let path = dir.join("report.zip");
    assert_eq!(create_report(&dir, &path, &manifest).unwrap(), 1);
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut contents = String::new();
    archive
        .by_index(1)
        .unwrap()
        .read_to_string(&mut contents)
        .unwrap();
    let event: vibekey_diagnostics::DiagnosticRecord = serde_json::from_str(&contents).unwrap();
    assert_eq!(event.os_version, "10.0.26200.8894");
    assert_eq!(event.event.operation, DiagnosticOperation::Start);
    drop(archive);
    fs::remove_dir_all(dir).unwrap();
}
