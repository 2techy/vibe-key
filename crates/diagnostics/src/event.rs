//! Privacy-reviewed event and report metadata contracts.

use serde::{Deserialize, Serialize};

/// Current on-disk diagnostic record schema.
pub const DIAGNOSTIC_SCHEMA_VERSION: u16 = 2;

/// A privacy-reviewed operational event accepted by the recorder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticEvent {
    /// Product area that owns the operation.
    pub domain: DiagnosticDomain,
    /// Fixed operation being observed.
    pub operation: DiagnosticOperation,
    /// Fixed state reached by the operation.
    pub state: DiagnosticState,
    /// Optional fixed target for operations such as hook installation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<DiagnosticTarget>,
    /// Optional privacy-safe explanation for the state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<DiagnosticReason>,
    /// Optional privacy-reviewed foreground compatibility context.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compatibility: Option<CompatibilityContext>,
    /// Optional fixed reason for a composition-context reset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reset_reason: Option<ContextResetReason>,
}

impl DiagnosticEvent {
    /// Creates an event with no optional metadata.
    pub const fn new(
        domain: DiagnosticDomain,
        operation: DiagnosticOperation,
        state: DiagnosticState,
    ) -> Self {
        Self {
            domain,
            operation,
            state,
            target: None,
            reason: None,
            compatibility: None,
            reset_reason: None,
        }
    }

    /// Adds a fixed operation target.
    pub const fn with_target(mut self, target: DiagnosticTarget) -> Self {
        self.target = Some(target);
        self
    }

    /// Adds a fixed privacy-safe reason.
    pub const fn with_reason(mut self, reason: DiagnosticReason) -> Self {
        self.reason = Some(reason);
        self
    }

    /// Adds a privacy-reviewed foreground compatibility context.
    pub fn with_compatibility(mut self, compatibility: CompatibilityContext) -> Self {
        self.compatibility = Some(compatibility);
        self
    }

    /// Adds a fixed composition-context reset reason.
    pub const fn with_reset_reason(mut self, reason: ContextResetReason) -> Self {
        self.reset_reason = Some(reason);
        self
    }

    #[cfg(any(feature = "report", test))]
    pub(crate) fn is_privacy_safe(&self) -> bool {
        self.compatibility
            .as_ref()
            .is_none_or(CompatibilityContext::is_privacy_safe)
    }
}

/// Product areas that can emit diagnostic events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticDomain {
    /// Process lifecycle.
    Process,
    /// Settings persistence and runtime application.
    Settings,
    /// Native input hooks.
    Hook,
    /// Native text output.
    Output,
    /// Product updates.
    Update,
    /// Resident runtime behavior and coordination.
    Runtime,
    /// Windows startup registration.
    Startup,
    /// Text-expansion import and export.
    TextExpansion,
    /// Local diagnostic storage and reports.
    Diagnostics,
    /// Foreground application compatibility and profile selection.
    Compatibility,
}

/// Operations safe to include in diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticOperation {
    /// Start a process or operation.
    Start,
    /// Stop a process normally.
    Stop,
    /// Load persisted settings.
    Load,
    /// Reload a newer settings document.
    Reload,
    /// Save settings.
    Save,
    /// Apply settings to live state.
    Apply,
    /// Synchronize a settings revision between processes.
    Synchronize,
    /// Install a native hook.
    Install,
    /// Deliver native text output.
    Deliver,
    /// Check for an update.
    Check,
    /// Download and verify an update.
    Download,
    /// Launch an update installer.
    LaunchInstaller,
    /// Initialize the resident runtime.
    Initialize,
    /// Run a native process loop.
    RunLoop,
    /// Coordinate runtime and Settings processes.
    Coordinate,
    /// Open the Settings window.
    OpenSettings,
    /// Read or change startup registration.
    Register,
    /// Import or export text-expansion configuration.
    Transfer,
    /// Open or prepare diagnostic storage.
    OpenStorage,
    /// Generate a diagnostic report.
    GenerateReport,
    /// Clear local diagnostic data.
    ClearData,
    /// Select a foreground compatibility profile.
    SelectProfile,
    /// Reset transient typing context.
    ResetContext,
}

/// States safe to include in diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticState {
    /// An operation started.
    Started,
    /// An operation completed successfully.
    Succeeded,
    /// An operation failed.
    Failed,
    /// Output was only partially delivered.
    Partial,
    /// An update is available.
    Available,
    /// The installed version is current.
    UpToDate,
    /// An update is ready to install.
    ReadyToInstall,
}

/// Fixed operation targets safe to include in diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticTarget {
    /// Runtime module lookup.
    Module,
    /// Low-level keyboard hook.
    Keyboard,
    /// Low-level mouse hook.
    Mouse,
    /// Foreground-window observer.
    Foreground,
    /// Notification-area window.
    Tray,
    /// Console control handler.
    ConsoleControl,
    /// An unexpected fixed category from a newer runtime.
    Other,
}

/// Fixed failure reasons safe to include in diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticReason {
    /// A persisted or IPC revision was older than the active revision.
    StaleRevision,
    /// Revision tracking could not be advanced or acquired.
    RevisionTracking,
    /// Persisted data could not be read or written.
    Persistence,
    /// A runtime configuration was invalid or could not be applied.
    InvalidConfiguration,
    /// Cross-process state could not be read, written, or notified.
    InterprocessCommunication,
}

/// Privacy-reviewed foreground compatibility metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilityContext {
    /// Foreground executable basename without its path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable_name: Option<String>,
    /// Foreground native window class without its title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_class: Option<String>,
    /// Foreground process architecture.
    pub process_architecture: ProcessArchitecture,
    /// Whether the foreground process runs under architecture emulation.
    pub emulated: bool,
    /// Current Vietnamese or English input mode.
    pub input_mode: DiagnosticInputMode,
    /// Current Vietnamese input method.
    pub input_method: DiagnosticInputMethod,
    /// Native output strategy selected for the foreground application.
    pub output_profile: DiagnosticOutputProfile,
}

#[cfg(any(feature = "report", test))]
impl CompatibilityContext {
    fn is_privacy_safe(&self) -> bool {
        self.executable_name
            .as_deref()
            .is_none_or(|value| safe_identifier(value, 260))
            && self
                .window_class
                .as_deref()
                .is_none_or(|value| safe_identifier(value, 128))
    }
}

#[cfg(any(feature = "report", test))]
fn safe_identifier(value: &str, max_len: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_len
        && !value
            .chars()
            .any(|character| character.is_control() || matches!(character, '/' | '\\' | ':'))
}

/// Process architectures represented by the diagnostics contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessArchitecture {
    /// The architecture is unavailable or outside the supported contract.
    #[default]
    Unknown,
    /// 64-bit x86.
    X64,
    /// 64-bit Arm.
    Arm64,
}

/// Input language modes safe to include in diagnostics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticInputMode {
    /// Vietnamese composition is active.
    #[default]
    Vietnamese,
    /// Input passes through as English.
    English,
}

/// Vietnamese input methods safe to include in diagnostics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticInputMethod {
    /// Standard Telex.
    #[default]
    Telex,
    /// Telex with literal standalone `w`.
    SimpleTelex,
    /// Number-key-based VNI.
    Vni,
}

/// Native output profiles safe to include in diagnostics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticOutputProfile {
    /// Ordinary Backspace and Unicode input.
    #[default]
    Default,
    /// Chromium inline-autocomplete compatibility behavior.
    Chromium,
}

/// Fixed reasons for discarding transient typing context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextResetReason {
    /// Navigation or shortcut-modified input.
    Navigation,
    /// Mouse input.
    Mouse,
    /// Foreground application changed.
    ForegroundChanged,
    /// The interactive Windows session was locked or unlocked.
    SessionChanged,
    /// Runtime configuration changed.
    SettingsChanged,
    /// Vietnamese or English mode changed.
    InputModeChanged,
    /// Native output was only partially delivered.
    PartialOutput,
    /// Runtime shutdown.
    RuntimeShutdown,
}

/// Product process roles that can emit diagnostic events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessRole {
    /// Resident typing runtime.
    #[default]
    Runtime,
    /// Settings UI process.
    Settings,
}

impl ProcessRole {
    pub(super) const fn file_prefix(self) -> &'static str {
        match self {
            Self::Runtime => "runtime",
            Self::Settings => "settings",
        }
    }
}

/// Privacy-safe operating-system metadata supplied by the platform adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticEnvironment {
    /// Operating-system product name, for example `Windows`.
    pub os_name: String,
    /// Operating-system version, for example `10.0.22631`.
    pub os_version: String,
    /// Architecture of the VibeKey process, for example `x64` or `arm64`.
    pub arch: String,
}

/// One serialized schema-v2 diagnostic event with non-sensitive process metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticRecord {
    /// On-disk record schema version.
    pub schema_version: u16,
    /// RFC 3339 UTC timestamp.
    pub timestamp_utc: String,
    /// Unix timestamp in milliseconds.
    pub timestamp_unix_ms: u64,
    /// Product version that emitted the event.
    pub app_version: String,
    /// Operating-system product name supplied by the platform adapter.
    pub os_name: String,
    /// Operating-system version supplied by the platform adapter.
    pub os_version: String,
    /// Architecture of the VibeKey process that emitted the event.
    pub arch: String,
    /// Fixed product process role.
    pub process_role: ProcessRole,
    /// Operating-system process identifier.
    pub process_id: u32,
    /// RFC 3339 UTC time at which this recorder session started.
    pub session_started_at_utc: String,
    /// Monotonic sequence within one recorder session.
    pub sequence: u64,
    /// Total queue records dropped earlier in this recorder session.
    pub dropped_events: u64,
    /// Typed operational payload.
    pub event: DiagnosticEvent,
}

#[cfg(feature = "report")]
impl DiagnosticRecord {
    pub(crate) fn is_privacy_safe(&self) -> bool {
        safe_identifier(&self.os_name, 64)
            && safe_version(&self.os_version)
            && safe_identifier(&self.arch, 32)
            && self.event.is_privacy_safe()
    }
}

#[cfg(feature = "report")]
fn safe_version(value: &str) -> bool {
    if value.is_empty() || value.len() > 64 {
        return false;
    }
    if value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    {
        return true;
    }

    // Older schema-2 writers stored a Windows display label or a kernel version
    // followed by the build. Keep spaces and parentheses confined to these forms.
    let Some((release, build)) = value
        .strip_suffix(')')
        .and_then(|s| s.split_once(" (build "))
    else {
        return false;
    };
    let numeric = |s: &str| {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u32>().is_ok()
    };
    match release.as_bytes() {
        [b'0'..=b'9', b'0'..=b'9', b'H', b'1' | b'2'] => match build.split_once('.') {
            Some((number, revision)) => numeric(number) && numeric(revision),
            None => numeric(build),
        },
        _ => release.split('.').count() == 3 && release.split('.').all(numeric) && numeric(build),
    }
}

/// Metadata written into every diagnostic report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportManifest {
    /// Product version creating the report.
    pub app_version: String,
    /// Windows version supplied by the platform adapter.
    pub os_version: String,
    /// Distribution channel, either standalone or MSIX.
    pub distribution: String,
    /// Report creation time in Unix seconds.
    pub created_at_unix: u64,
    /// Diagnostic record schema included in the report.
    pub diagnostic_schema_version: u16,
    /// Privacy contract applied to the package.
    pub privacy: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_compatibility_event_uses_normalized_privacy_safe_shape_and_compatibility_context_rejects_paths_and_control_characters()
     {
        compatibility_event_uses_normalized_privacy_safe_shape();
        compatibility_context_rejects_paths_and_control_characters();
    }

    fn compatibility_event_uses_normalized_privacy_safe_shape() {
        let event = DiagnosticEvent::new(
            DiagnosticDomain::Compatibility,
            DiagnosticOperation::SelectProfile,
            DiagnosticState::Succeeded,
        )
        .with_compatibility(CompatibilityContext {
            executable_name: Some("Code.exe".into()),
            window_class: Some("Chrome_WidgetWin_1".into()),
            process_architecture: ProcessArchitecture::X64,
            output_profile: DiagnosticOutputProfile::Chromium,
            ..CompatibilityContext::default()
        });
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("\"domain\":\"compatibility\""));
        assert!(json.contains("\"executable_name\":\"Code.exe\""));
        assert!(!json.contains("kind"));
        assert!(!json.contains("C:\\\\"));
    }

    fn compatibility_context_rejects_paths_and_control_characters() {
        let mut event = DiagnosticEvent::new(
            DiagnosticDomain::Compatibility,
            DiagnosticOperation::SelectProfile,
            DiagnosticState::Succeeded,
        )
        .with_compatibility(CompatibilityContext {
            executable_name: Some(r"C:\Program Files\Editor\Code.exe".into()),
            ..CompatibilityContext::default()
        });
        assert!(!event.is_privacy_safe());
        event.compatibility.as_mut().unwrap().executable_name = Some("Code.exe".into());
        event.compatibility.as_mut().unwrap().window_class = Some("bad\nclass".into());
        assert!(!event.is_privacy_safe());
    }
}
