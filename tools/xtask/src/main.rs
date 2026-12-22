mod architecture;
mod artifact;
mod benchmark;
mod candidate;
mod cli;
mod command;
mod doctor;
mod error;
mod format;
mod package;
mod package_audit;
mod prune;
mod release_manifest;
mod timestamp;
mod verify;
mod workspace;

use std::process::ExitCode;

use clap::Parser;
use cli::{Cli, Task};
use error::Result;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let root = workspace_root();
    match cli.task {
        Task::Doctor => doctor::run(&root),
        Task::Check { arm64 } => verify::check(&root, arm64),
        Task::Lint => verify::lint(&root),
        Task::Format { check } => format::run(&root, check),
        Task::Verify { profile } => verify::run(&root, profile),
        Task::ArchitectureCheck => architecture::run(&root),
        Task::Prune { dry_run } => prune::run(&root, dry_run),
        Task::ReportBenchmarks {
            baseline,
            candidate,
            baseline_revision,
            candidate_revision,
        } => benchmark::run(
            &baseline,
            &candidate,
            &baseline_revision,
            &candidate_revision,
        ),
        Task::Candidate(options) => candidate::create(&root, options),
        Task::ReleaseManifest(options) => release_manifest::create(&root, options),
        Task::AuditPackage(options) => artifact::audit_package(&root, options),
        Task::Package(options) => package::run(&root, options),
    }
}

fn workspace_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("xtask must remain under tools/xtask")
        .to_path_buf()
}
