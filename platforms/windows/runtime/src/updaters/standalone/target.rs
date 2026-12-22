//! Windows target preference policy for the shared HTTP updater.

use std::fmt;

use vibekey_updater::UpdateError;

/// Windows processor architecture targeted by an installer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetArchitecture {
    X64,
    Arm64,
}

impl TargetArchitecture {
    /// Detects the architecture of the running Windows process.
    pub fn current() -> Result<Self, UpdateError> {
        match std::env::consts::ARCH {
            "x86_64" => Ok(Self::X64),
            "aarch64" => Ok(Self::Arm64),
            other => Err(UpdateError::UnsupportedArchitecture(other.to_owned())),
        }
    }

    /// Returns the canonical platform target preference.
    pub fn preferred_targets(&self) -> &'static [&'static str] {
        match self {
            Self::X64 => &["windows-x64"],
            Self::Arm64 => &["windows-arm64"],
        }
    }
}

impl fmt::Display for TargetArchitecture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::X64 => formatter.write_str("x64"),
            Self::Arm64 => formatter.write_str("arm64"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_preferences_are_windows_specific() {
        assert_eq!(
            TargetArchitecture::X64.preferred_targets(),
            &["windows-x64"]
        );
        assert_eq!(
            TargetArchitecture::Arm64.preferred_targets(),
            &["windows-arm64"]
        );
    }
}
