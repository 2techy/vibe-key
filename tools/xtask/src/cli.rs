use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(name = "cargo xtask", about = "VibeKey workspace automation")]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) task: Task,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Task {
    /// Validates the pinned Rust and native packaging environment.
    Doctor,
    /// Runs the fast workspace check, or cross-checks both ARM64 distributions.
    Check {
        #[arg(long)]
        arm64: bool,
    },
    /// Lints both Windows distributions and checks workspace formatting.
    Lint,
    /// Formats workspace packages.
    Format {
        #[arg(long)]
        check: bool,
    },
    /// Runs a named repository verification profile.
    Verify {
        #[arg(long, value_enum, default_value_t = VerifyProfile::Fast)]
        profile: VerifyProfile,
    },
    /// Enforces portable-core and distribution dependency boundaries.
    ArchitectureCheck,
    /// Prunes local Cargo build artifacts above the size limits.
    Prune {
        #[arg(long)]
        dry_run: bool,
    },
    /// Compares Criterion benchmark artifacts from two revisions.
    ReportBenchmarks {
        baseline: PathBuf,
        candidate: PathBuf,
        baseline_revision: String,
        candidate_revision: String,
    },
    /// Assembles and verifies release-candidate provenance.
    Candidate(CandidateOptions),
    /// Generates a deterministic Schema 2 update manifest from a candidate.
    ReleaseManifest(ReleaseManifestOptions),
    /// Audits a package, checksum sidecar, or candidate directory.
    AuditPackage(AuditPackageOptions),
    /// Builds and packages one Windows distribution for one architecture.
    Package(PackageOptions),
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum VerifyProfile {
    Fast,
    Full,
    Portable,
    WindowsPr,
    WindowsFull,
}

#[derive(Debug, Args)]
pub(crate) struct CandidateOptions {
    #[arg(long)]
    pub(crate) version: semver::Version,
    #[arg(long, default_value = "dist")]
    pub(crate) directory: PathBuf,
    #[arg(long, default_value = "HEAD")]
    pub(crate) source: String,
    #[arg(long, env = "GITHUB_REPOSITORY", default_value = "local/vibe-key")]
    pub(crate) repository: String,
    #[arg(long, env = "GITHUB_RUN_ID", default_value = "local")]
    pub(crate) workflow_run_id: String,
}

#[derive(Debug, Args)]
pub(crate) struct ReleaseManifestOptions {
    pub(crate) candidate: PathBuf,
    #[arg(long, default_value = "2techy/vibe-key")]
    pub(crate) repository: String,
    #[arg(long)]
    pub(crate) output: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct AuditPackageOptions {
    pub(crate) artifact: PathBuf,
    #[arg(long, value_enum)]
    pub(crate) arch: Option<Architecture>,
    #[arg(long)]
    pub(crate) expected_commit: Option<String>,
    #[arg(long)]
    pub(crate) expected_version: Option<semver::Version>,
    #[arg(long)]
    pub(crate) expected_repository: Option<String>,
    #[arg(long)]
    pub(crate) github_output: bool,
}

#[derive(Debug, Args)]
pub(crate) struct PackageOptions {
    #[arg(long, value_enum)]
    pub(crate) distribution: Distribution,
    #[arg(long, value_enum)]
    pub(crate) arch: Architecture,
    #[arg(long)]
    pub(crate) version: Option<semver::Version>,
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub(crate) enum Architecture {
    X64,
    Arm64,
}

impl Architecture {
    pub(crate) const fn target(self) -> &'static str {
        match self {
            Self::X64 => "x86_64-pc-windows-msvc",
            Self::Arm64 => "aarch64-pc-windows-msvc",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::X64 => "x64",
            Self::Arm64 => "arm64",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub(crate) enum Distribution {
    Standalone,
    Msix,
}

impl Distribution {
    pub(crate) const fn feature(self) -> &'static str {
        match self {
            Self::Standalone => "standalone-distribution",
            Self::Msix => "msix-distribution",
        }
    }
}
