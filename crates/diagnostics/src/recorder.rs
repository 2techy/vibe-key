//! Bounded non-blocking background recorder.

use std::{
    fs::{self, File, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    DIAGNOSTIC_SCHEMA_VERSION, DiagnosticEnvironment, DiagnosticEvent, DiagnosticRecord,
    DiagnosticsError, ProcessRole, prune,
};

const QUEUE_CAPACITY: usize = 256;
const FLUSH_BATCH_SIZE: usize = 64;
const FLUSH_INTERVAL: Duration = Duration::from_secs(1);
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug)]
struct PendingRecord {
    timestamp_unix_ms: u64,
    sequence: u64,
    dropped_events: u64,
    event: DiagnosticEvent,
}

/// Non-blocking handle to the background diagnostic writer.
#[derive(Clone, Debug)]
pub struct DiagnosticsRecorder {
    inner: Option<Arc<RecorderInner>>,
}

#[derive(Debug)]
struct RecorderInner {
    sender: Option<SyncSender<PendingRecord>>,
    sequence: AtomicU64,
    dropped_events: AtomicU64,
    writer_thread: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Drop for RecorderInner {
    fn drop(&mut self) {
        self.sender.take();
        let writer_thread = self
            .writer_thread
            .get_mut()
            .unwrap_or_else(|poison| poison.into_inner())
            .take();
        if let Some(writer_thread) = writer_thread {
            let _ = writer_thread.join();
        }
    }
}

impl Default for DiagnosticsRecorder {
    fn default() -> Self {
        Self::disabled()
    }
}

impl DiagnosticsRecorder {
    /// Creates a disabled recorder that discards every event.
    pub fn disabled() -> Self {
        Self { inner: None }
    }

    /// Starts a bounded background writer rooted at `directory`.
    pub fn start(
        directory: PathBuf,
        app_version: impl Into<String>,
        process_role: ProcessRole,
        environment: DiagnosticEnvironment,
    ) -> Result<Self, DiagnosticsError> {
        Self::start_at(
            RecorderStart {
                directory,
                app_version: app_version.into(),
                process_role,
                environment,
            },
            unix_now_ms(),
        )
    }

    fn start_at(
        start: RecorderStart,
        session_started_at_unix_ms: u64,
    ) -> Result<Self, DiagnosticsError> {
        let RecorderStart {
            directory,
            app_version,
            process_role,
            environment,
        } = start;
        fs::create_dir_all(&directory)?;
        prune(&directory, SystemTime::now())?;
        let process_id = std::process::id();
        let session_time = utc_time(session_started_at_unix_ms);
        let session_started_at_utc = session_time.format(&Rfc3339)?;
        let writer = DailyWriter::open(&directory, process_role, process_id, session_time)?;
        let (sender, receiver) = sync_channel::<PendingRecord>(QUEUE_CAPACITY);
        let session = RecorderSession {
            app_version,
            environment,
            process_role,
            process_id,
            session_started_at_utc,
        };
        let writer_thread = thread::Builder::new()
            .name("vibekey-diagnostics".to_owned())
            .spawn(move || RecordWriter::new(writer, receiver, session).run())?;
        Ok(Self {
            inner: Some(Arc::new(RecorderInner {
                sender: Some(sender),
                sequence: AtomicU64::new(0),
                dropped_events: AtomicU64::new(0),
                writer_thread: Mutex::new(Some(writer_thread)),
            })),
        })
    }

    /// Attempts to enqueue an event without waiting when the queue is full.
    pub fn record(&self, event: DiagnosticEvent) {
        self.record_at(event, unix_now_ms());
    }

    fn record_at(&self, event: DiagnosticEvent, timestamp_unix_ms: u64) {
        let Some(inner) = &self.inner else { return };
        let Some(sender) = &inner.sender else { return };
        let record = PendingRecord {
            timestamp_unix_ms,
            sequence: inner.sequence.fetch_add(1, Ordering::Relaxed),
            dropped_events: inner.dropped_events.load(Ordering::Relaxed),
            event,
        };
        match sender.try_send(record) {
            Ok(()) | Err(TrySendError::Disconnected(_)) => {}
            Err(TrySendError::Full(_)) => {
                inner.dropped_events.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Returns whether this handle can enqueue diagnostic events.
    pub fn is_enabled(&self) -> bool {
        self.inner.is_some()
    }
}

struct RecorderStart {
    directory: PathBuf,
    app_version: String,
    process_role: ProcessRole,
    environment: DiagnosticEnvironment,
}

struct DailyWriter {
    root: PathBuf,
    process_role: ProcessRole,
    process_id: u32,
    day: String,
    file_time: String,
    segment: u32,
    bytes_written: u64,
    writer: BufWriter<File>,
}

struct LogFileCoordinates<'a> {
    day: &'a str,
    process_role: ProcessRole,
    process_id: u32,
    file_time: &'a str,
    segment: u32,
}

impl DailyWriter {
    fn open(
        root: &Path,
        process_role: ProcessRole,
        process_id: u32,
        timestamp: OffsetDateTime,
    ) -> Result<Self, DiagnosticsError> {
        let day = utc_day(timestamp);
        let file_time = utc_file_time(timestamp);
        let (writer, bytes_written) = Self::open_file(
            root,
            LogFileCoordinates {
                day: &day,
                process_role,
                process_id,
                file_time: &file_time,
                segment: 0,
            },
        )?;
        Ok(Self {
            root: root.to_owned(),
            process_role,
            process_id,
            day,
            file_time,
            segment: 0,
            bytes_written,
            writer,
        })
    }

    fn open_file(
        root: &Path,
        coordinates: LogFileCoordinates<'_>,
    ) -> Result<(BufWriter<File>, u64), DiagnosticsError> {
        let LogFileCoordinates {
            day,
            process_role,
            process_id,
            file_time,
            segment,
        } = coordinates;
        let directory = root.join(day);
        fs::create_dir_all(&directory)?;
        let name = if segment == 0 {
            format!(
                "{}-{file_time}-{process_id}.jsonl",
                process_role.file_prefix()
            )
        } else {
            format!(
                "{}-{file_time}-{process_id}-{segment:03}.jsonl",
                process_role.file_prefix()
            )
        };
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(directory.join(name))?;
        let bytes_written = file.metadata()?.len();
        Ok((BufWriter::new(file), bytes_written))
    }

    fn rotate_if_needed(&mut self, timestamp: OffsetDateTime) -> Result<(), DiagnosticsError> {
        let day = utc_day(timestamp);
        if day == self.day {
            return Ok(());
        }
        self.writer.flush()?;
        *self = Self::open(&self.root, self.process_role, self.process_id, timestamp)?;
        prune(&self.root, SystemTime::now())?;
        Ok(())
    }

    fn write_line(
        &mut self,
        timestamp: OffsetDateTime,
        line: &[u8],
    ) -> Result<(), DiagnosticsError> {
        self.write_line_with_limit(timestamp, line, MAX_FILE_BYTES)
    }

    fn write_line_with_limit(
        &mut self,
        timestamp: OffsetDateTime,
        line: &[u8],
        max_file_bytes: u64,
    ) -> Result<(), DiagnosticsError> {
        self.rotate_if_needed(timestamp)?;
        let additional = u64::try_from(line.len())
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        if self.bytes_written > 0 && self.bytes_written.saturating_add(additional) > max_file_bytes
        {
            self.writer.flush()?;
            self.segment = self.segment.saturating_add(1);
            let (writer, bytes_written) = Self::open_file(
                &self.root,
                LogFileCoordinates {
                    day: &self.day,
                    process_role: self.process_role,
                    process_id: self.process_id,
                    file_time: &self.file_time,
                    segment: self.segment,
                },
            )?;
            self.writer = writer;
            self.bytes_written = bytes_written;
            prune(&self.root, SystemTime::now())?;
        }
        self.writer.write_all(line)?;
        self.writer.write_all(b"\n")?;
        self.bytes_written = self.bytes_written.saturating_add(additional);
        Ok(())
    }

    fn flush(&mut self) -> Result<(), DiagnosticsError> {
        self.writer.flush()?;
        Ok(())
    }
}

struct RecorderSession {
    app_version: String,
    environment: DiagnosticEnvironment,
    process_role: ProcessRole,
    process_id: u32,
    session_started_at_utc: String,
}

struct RecordWriter {
    daily: DailyWriter,
    receiver: Receiver<PendingRecord>,
    session: RecorderSession,
}

impl RecordWriter {
    fn new(
        daily: DailyWriter,
        receiver: Receiver<PendingRecord>,
        session: RecorderSession,
    ) -> Self {
        Self {
            daily,
            receiver,
            session,
        }
    }

    fn run(mut self) {
        let mut pending_flush = 0_usize;
        loop {
            match self.receiver.recv_timeout(FLUSH_INTERVAL) {
                Ok(pending) => {
                    if self.write(pending) {
                        pending_flush = pending_flush.saturating_add(1);
                    }
                    if pending_flush >= FLUSH_BATCH_SIZE {
                        let _ = self.daily.flush();
                        pending_flush = 0;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if pending_flush > 0 {
                        let _ = self.daily.flush();
                        pending_flush = 0;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let _ = self.daily.flush();
                    break;
                }
            }
        }
    }

    fn write(&mut self, pending: PendingRecord) -> bool {
        let timestamp = utc_time(pending.timestamp_unix_ms);
        let Ok(timestamp_utc) = timestamp.format(&Rfc3339) else {
            return false;
        };
        let record = DiagnosticRecord {
            schema_version: DIAGNOSTIC_SCHEMA_VERSION,
            timestamp_utc,
            timestamp_unix_ms: pending.timestamp_unix_ms,
            app_version: self.session.app_version.clone(),
            os_name: self.session.environment.os_name.clone(),
            os_version: self.session.environment.os_version.clone(),
            arch: self.session.environment.arch.clone(),
            process_role: self.session.process_role,
            process_id: self.session.process_id,
            session_started_at_utc: self.session.session_started_at_utc.clone(),
            sequence: pending.sequence,
            dropped_events: pending.dropped_events,
            event: pending.event,
        };
        let Ok(line) = serde_json::to_vec(&record) else {
            return false;
        };
        self.daily.write_line(timestamp, &line).is_ok()
    }
}

fn unix_now_ms() -> u64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    u64::try_from(millis).unwrap_or(u64::MAX)
}

fn utc_time(timestamp_unix_ms: u64) -> OffsetDateTime {
    let nanos = i128::from(timestamp_unix_ms).saturating_mul(1_000_000);
    OffsetDateTime::from_unix_timestamp_nanos(nanos).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

fn utc_day(value: OffsetDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        value.year(),
        u8::from(value.month()),
        value.day()
    )
}

fn utc_file_time(value: OffsetDateTime) -> String {
    format!(
        "{:02}{:02}{:02}.{:03}Z",
        value.hour(),
        value.minute(),
        value.second(),
        value.millisecond()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DiagnosticDomain, DiagnosticOperation, DiagnosticState};
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn environment() -> DiagnosticEnvironment {
        DiagnosticEnvironment {
            os_name: "Windows".into(),
            os_version: "10.0.22631".into(),
            arch: "x64".into(),
        }
    }

    fn unique_directory() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "vibekey-recorder-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn event() -> DiagnosticEvent {
        DiagnosticEvent::new(
            DiagnosticDomain::Process,
            DiagnosticOperation::Start,
            DiagnosticState::Succeeded,
        )
    }

    fn wait_for_lines(path: &Path, expected: usize) -> String {
        for _ in 0..750 {
            let contents = std::fs::read_to_string(path).unwrap_or_default();
            if contents.lines().count() == expected {
                return contents;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("diagnostic writer did not flush {expected} lines");
    }

    #[test]
    fn cases_disabled_recorder_is_a_noop_and_records_v2_metadata_and_monotonic_sequence() {
        disabled_recorder_is_a_noop();
        records_v2_metadata_and_monotonic_sequence();
    }

    fn disabled_recorder_is_a_noop() {
        let recorder = DiagnosticsRecorder::disabled();
        assert!(!recorder.is_enabled());
        recorder.record(event());
    }

    fn records_v2_metadata_and_monotonic_sequence() {
        let directory = unique_directory();
        let started = 1_786_608_000_123;
        let recorder = DiagnosticsRecorder::start_at(
            RecorderStart {
                directory: directory.clone(),
                app_version: "1.0.0".to_owned(),
                process_role: ProcessRole::Runtime,
                environment: environment(),
            },
            started,
        )
        .unwrap();
        recorder.record_at(event(), started + 1);
        recorder.record_at(event(), started + 2);
        let day = utc_day(utc_time(started));
        let path = directory.join(day).join(format!(
            "runtime-{}-{}.jsonl",
            utc_file_time(utc_time(started)),
            std::process::id()
        ));
        let contents = wait_for_lines(&path, 2);
        let records = contents
            .lines()
            .map(|line| serde_json::from_str::<DiagnosticRecord>(line).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(records[0].schema_version, DIAGNOSTIC_SCHEMA_VERSION);
        assert_eq!(records[0].timestamp_unix_ms, started + 1);
        assert_eq!(records[0].sequence, 0);
        assert_eq!(records[0].dropped_events, 0);
        assert_eq!(records[1].sequence, 1);
        assert_eq!(records[0].process_id, std::process::id());
        assert_eq!(records[0].os_name, "Windows");
        assert_eq!(records[0].os_version, "10.0.22631");
        assert_eq!(records[0].arch, "x64");
        assert!(records[0].timestamp_utc.ends_with('Z'));
        drop(recorder);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn dropping_the_last_recorder_flushes_and_joins_the_writer() {
        let directory = unique_directory();
        let started = 1_786_608_000_123;
        let recorder = DiagnosticsRecorder::start_at(
            RecorderStart {
                directory: directory.clone(),
                app_version: "1.0.0".to_owned(),
                process_role: ProcessRole::Runtime,
                environment: environment(),
            },
            started,
        )
        .unwrap();
        let clone = recorder.clone();
        recorder.record_at(event(), started + 1);
        drop(recorder);
        clone.record_at(event(), started + 2);
        drop(clone);

        let path = directory.join(utc_day(utc_time(started))).join(format!(
            "runtime-{}-{}.jsonl",
            utc_file_time(utc_time(started)),
            std::process::id()
        ));
        let contents = std::fs::read_to_string(path).unwrap();
        assert_eq!(contents.lines().count(), 2);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn rotates_when_an_event_crosses_a_utc_day() {
        let directory = unique_directory();
        let day_one = 1_786_665_599_999;
        let day_two = day_one + 1;
        let recorder = DiagnosticsRecorder::start_at(
            RecorderStart {
                directory: directory.clone(),
                app_version: "1.0.0".to_owned(),
                process_role: ProcessRole::Settings,
                environment: environment(),
            },
            day_one,
        )
        .unwrap();
        recorder.record_at(event(), day_one);
        recorder.record_at(event(), day_two);
        let first_day = directory.join(utc_day(utc_time(day_one)));
        let second_day = directory.join(utc_day(utc_time(day_two)));
        for _ in 0..100 {
            if log_file_count(&second_day) == 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(log_file_count(&first_day), 1);
        assert_eq!(log_file_count(&second_day), 1);
        drop(recorder);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn rotates_segments_before_a_file_crosses_its_size_limit() {
        let directory = unique_directory();
        let timestamp = utc_time(1_786_608_000_123);
        let mut writer = DailyWriter::open(
            &directory,
            ProcessRole::Runtime,
            std::process::id(),
            timestamp,
        )
        .unwrap();

        writer.write_line_with_limit(timestamp, b"1234", 5).unwrap();
        writer.write_line_with_limit(timestamp, b"5678", 5).unwrap();
        writer.flush().unwrap();

        assert_eq!(log_file_count(&directory.join(utc_day(timestamp))), 2);
        drop(writer);
        std::fs::remove_dir_all(directory).unwrap();
    }

    fn log_file_count(directory: &Path) -> usize {
        std::fs::read_dir(directory)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .filter(|entry| {
                        entry
                            .path()
                            .extension()
                            .is_some_and(|value| value == "jsonl")
                    })
                    .count()
            })
            .unwrap_or_default()
    }
}
