//! Platform-neutral contracts for cross-process VibeKey communication.
#![warn(missing_docs)]

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;
use vibekey_diagnostics::CompatibilityContext;
use vibekey_settings::{
    AppLanguage, LanguageMode, SettingsRevision, SettingsSnapshot, ThemeMode, TrayIconStyle,
};

/// Current version of the serialized IPC envelope.
pub const PROTOCOL_VERSION: u16 = 1;

/// Identifier used to correlate a request with related IPC activity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestId(pub u64);

/// Versioned wrapper around a platform-neutral IPC payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolEnvelope<T> {
    /// Version used to decode and validate the envelope.
    pub protocol_version: u16,
    /// Identifier supplied by the message producer.
    pub request_id: RequestId,
    /// Message-specific data carried by the envelope.
    pub payload: T,
}

impl<T> ProtocolEnvelope<T> {
    /// Wraps a payload using the current [`PROTOCOL_VERSION`].
    pub fn new(request_id: RequestId, payload: T) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id,
            payload,
        }
    }

    /// Verifies that the envelope uses the protocol version supported by this crate.
    ///
    /// # Errors
    ///
    /// Returns [`IpcError::UnsupportedProtocolVersion`] for an incompatible version.
    pub fn validate_version(&self) -> Result<(), IpcError> {
        if self.protocol_version == PROTOCOL_VERSION {
            Ok(())
        } else {
            Err(IpcError::UnsupportedProtocolVersion {
                expected: PROTOCOL_VERSION,
                actual: self.protocol_version,
            })
        }
    }
}

/// Runtime state exposed to other VibeKey processes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeStatus {
    /// Whether Vietnamese input processing is currently enabled.
    pub enabled: bool,
    /// Input language mode currently applied by the runtime.
    pub input_mode: LanguageMode,
}

/// Coarse runtime compatibility health published across process boundaries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityHealth {
    /// No runtime compatibility snapshot is available yet.
    #[default]
    Unknown,
    /// The runtime is available and the last known injection state is healthy.
    Ready,
    /// Runtime is active but the latest output was partial or another component is degraded.
    Degraded,
    /// A required runtime component failed.
    Failed,
}

/// Availability of hooks required by the resident runtime.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilityHooks {
    /// Low-level keyboard hook is installed.
    pub keyboard: bool,
    /// Low-level mouse hook is installed.
    pub mouse: bool,
    /// Foreground-window observer is installed.
    pub foreground: bool,
}

/// Last known native injection result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityInjectionState {
    /// No synthetic output has been attempted in this runtime session.
    #[default]
    Unknown,
    /// The most recent output plan was fully delivered.
    Succeeded,
    /// The most recent output plan was only partially delivered.
    Partial,
    /// The most recent output plan delivered no events.
    Failed,
}

/// Privacy-safe compatibility state published for diagnostics and Support warnings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilitySnapshot {
    /// Overall compatibility health.
    pub health: CompatibilityHealth,
    /// Required hook states.
    pub hooks: CompatibilityHooks,
    /// Last known native output result.
    pub last_injection: CompatibilityInjectionState,
    /// Current privacy-reviewed foreground and input context.
    pub context: Option<CompatibilityContext>,
    /// Unix milliseconds when this snapshot was published.
    pub updated_at_unix_ms: u64,
}

/// User-visible settings projected into a runtime snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsSummary {
    /// Language used by the application UI.
    pub app_language: AppLanguage,
    /// Theme selected for the application UI.
    pub theme: ThemeMode,
    /// Visual style used by the notification-area icon.
    pub tray_icon_style: TrayIconStyle,
    /// Whether the tray icon displays the active input mode.
    pub show_tray_status: bool,
}

impl From<&SettingsSnapshot> for SettingsSummary {
    fn from(snapshot: &SettingsSnapshot) -> Self {
        Self {
            app_language: snapshot.settings.appearance.app_language,
            theme: snapshot.settings.appearance.theme,
            tray_icon_style: snapshot.settings.appearance.tray_icon_style,
            show_tray_status: snapshot.settings.appearance.show_tray_status,
        }
    }
}

/// Last settings revision successfully applied by the resident runtime.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeSnapshot {
    /// Revision of the authoritative settings document that was applied.
    pub revision: SettingsRevision,
    /// Runtime-owned input state.
    pub runtime: RuntimeStatus,
    /// Settings values reflected by the running application.
    pub settings: SettingsSummary,
    /// Privacy-safe runtime compatibility state.
    #[serde(default)]
    pub compatibility: CompatibilitySnapshot,
}

/// Tracks the newest observed revision and rejects replayed snapshots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RevisionCursor {
    latest: Option<SettingsRevision>,
}

impl RevisionCursor {
    /// Creates a cursor that has not observed a revision yet.
    pub const fn new() -> Self {
        Self { latest: None }
    }

    /// Returns the newest accepted revision, if any.
    pub fn latest(&self) -> Option<SettingsRevision> {
        self.latest
    }

    /// Records a revision when it is newer than every previously observed revision.
    ///
    /// # Errors
    ///
    /// Returns [`IpcError::DuplicateRevision`] or [`IpcError::StaleRevision`]
    /// when the revision must not be applied.
    pub fn observe(&mut self, revision: SettingsRevision) -> Result<(), IpcError> {
        match self.latest {
            Some(latest) if revision == latest => Err(IpcError::DuplicateRevision(revision.0)),
            Some(latest) if revision < latest => Err(IpcError::StaleRevision {
                latest: latest.0,
                received: revision.0,
            }),
            _ => {
                self.latest = Some(revision);
                Ok(())
            }
        }
    }
}

/// Errors produced while validating or serializing IPC data.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum IpcError {
    /// The envelope uses a protocol version this process cannot decode.
    #[error("unsupported protocol version {actual}; expected {expected}")]
    UnsupportedProtocolVersion {
        /// Protocol version supported by this process.
        expected: u16,
        /// Protocol version found in the envelope.
        actual: u16,
    },
    /// The revision has already been observed.
    #[error("duplicate snapshot revision {0}")]
    DuplicateRevision(u64),
    /// The revision predates the newest observed revision.
    #[error("stale snapshot revision {received}; latest is {latest}")]
    StaleRevision {
        /// Newest revision previously accepted by the cursor.
        latest: u64,
        /// Older revision that was rejected.
        received: u64,
    },
    /// The envelope could not be serialized.
    #[error("failed to serialize IPC envelope")]
    Serialize,
    /// The envelope could not be deserialized.
    #[error("failed to deserialize IPC envelope")]
    Deserialize,
}

/// Serializes and validates an IPC envelope as JSON bytes.
///
/// # Errors
///
/// Returns an [`IpcError`] when the version is unsupported or serialization fails.
pub fn encode_envelope<T: Serialize>(envelope: &ProtocolEnvelope<T>) -> Result<Vec<u8>, IpcError> {
    envelope.validate_version()?;
    serde_json::to_vec(envelope).map_err(|_| IpcError::Serialize)
}

/// Deserializes a JSON IPC envelope and validates its protocol version.
///
/// # Errors
///
/// Returns an [`IpcError`] when the bytes are invalid or the version is unsupported.
pub fn decode_envelope<T: DeserializeOwned>(bytes: &[u8]) -> Result<ProtocolEnvelope<T>, IpcError> {
    let envelope: ProtocolEnvelope<T> =
        serde_json::from_slice(bytes).map_err(|_| IpcError::Deserialize)?;
    envelope.validate_version()?;
    Ok(envelope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibekey_settings::SettingsSnapshot;

    fn runtime_snapshot(revision: u64) -> RuntimeSnapshot {
        let settings = SettingsSnapshot::defaults();
        RuntimeSnapshot {
            revision: SettingsRevision(revision),
            runtime: RuntimeStatus {
                enabled: true,
                input_mode: LanguageMode::Vietnamese,
            },
            settings: SettingsSummary::from(&settings),
            compatibility: CompatibilitySnapshot::default(),
        }
    }

    #[test]
    fn cases_envelope_round_trips_without_platform_types_and_legacy_runtime_snapshot_defaults_compatibility_state()
     {
        envelope_round_trips_without_platform_types();
        legacy_runtime_snapshot_defaults_compatibility_state();
    }

    fn envelope_round_trips_without_platform_types() {
        let envelope = ProtocolEnvelope::new(RequestId(42), runtime_snapshot(7));
        let encoded = encode_envelope(&envelope).unwrap();
        let decoded: ProtocolEnvelope<RuntimeSnapshot> = decode_envelope(&encoded).unwrap();
        assert_eq!(decoded, envelope);
    }

    fn legacy_runtime_snapshot_defaults_compatibility_state() {
        let mut value = serde_json::to_value(runtime_snapshot(7)).unwrap();
        value.as_object_mut().unwrap().remove("compatibility");
        let decoded: RuntimeSnapshot = serde_json::from_value(value).unwrap();
        assert_eq!(decoded.compatibility, CompatibilitySnapshot::default());
    }

    #[test]
    fn cases_unsupported_protocol_version_is_rejected_and_stale_and_duplicate_revisions_are_rejected()
     {
        unsupported_protocol_version_is_rejected();
        stale_and_duplicate_revisions_are_rejected();
    }

    fn unsupported_protocol_version_is_rejected() {
        let mut envelope = ProtocolEnvelope::new(RequestId(1), runtime_snapshot(1));
        envelope.protocol_version = PROTOCOL_VERSION + 1;
        let encoded = serde_json::to_vec(&envelope).unwrap();
        assert_eq!(
            decode_envelope::<RuntimeSnapshot>(&encoded),
            Err(IpcError::UnsupportedProtocolVersion {
                expected: PROTOCOL_VERSION,
                actual: PROTOCOL_VERSION + 1,
            })
        );
    }

    fn stale_and_duplicate_revisions_are_rejected() {
        let mut cursor = RevisionCursor::default();
        cursor.observe(SettingsRevision(3)).unwrap();
        assert_eq!(
            cursor.observe(SettingsRevision(3)),
            Err(IpcError::DuplicateRevision(3))
        );
        assert_eq!(
            cursor.observe(SettingsRevision(2)),
            Err(IpcError::StaleRevision {
                latest: 3,
                received: 2,
            })
        );
        cursor.observe(SettingsRevision(4)).unwrap();
        assert_eq!(cursor.latest(), Some(SettingsRevision(4)));
    }
}
