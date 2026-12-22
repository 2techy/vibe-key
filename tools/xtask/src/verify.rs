use std::path::Path;

use crate::{
    architecture,
    cli::{Architecture, Distribution, VerifyProfile},
    command::CommandSpec,
    error::Result,
    format,
};

const WINDOWS_PACKAGES: &[&str] = &[
    "vibekey-windows-app",
    "vibekey-windows-ui",
    "vibekey-windows-runtime",
];
const PORTABLE_PACKAGES: &[&str] = &[
    "vibekey-composition",
    "vibekey-expansion",
    "vibekey-ipc",
    "vibekey-localization",
    "vibekey-input",
    "vibekey-settings",
    "vibekey-updater",
    "vibekey-update-signer",
];
const DENY_WARNINGS: [&str; 3] = ["--", "-D", "warnings"];
const ARM64: Option<Architecture> = Some(Architecture::Arm64);

#[derive(Clone, Copy)]
enum Build {
    Portable,
    Workspace,
    Windows(Distribution),
}

impl Build {
    const WINDOWS_STANDALONE: Self = Self::Windows(Distribution::Standalone);
    const WINDOWS_MSIX: Self = Self::Windows(Distribution::Msix);

    fn select(self, command: CommandSpec) -> CommandSpec {
        let packages = |names: &'static [&'static str]| names.iter().flat_map(|name| ["-p", *name]);
        let distribution =
            |channel: Distribution| ["--no-default-features", "--features", channel.feature()];
        match self {
            Self::Portable => command
                .args(packages(PORTABLE_PACKAGES))
                .args(["--features", "vibekey-updater/http"]),
            Self::Workspace => command
                .arg("--workspace")
                .args(distribution(Distribution::Standalone)),
            Self::Windows(channel) => command
                .args(packages(WINDOWS_PACKAGES))
                .args(distribution(channel)),
        }
    }

    fn all_targets(self, command: CommandSpec, target: Option<Architecture>) -> CommandSpec {
        let command = if let Some(target) = target {
            command.args(["--target", target.target()])
        } else {
            command
        };
        self.select(command.args(["--all-targets", "--locked"]))
    }

    fn clippy(self, target: Option<Architecture>) -> CommandSpec {
        self.all_targets(CommandSpec::cargo("clippy"), target)
            .args(DENY_WARNINGS)
    }

    fn nextest(self) -> CommandSpec {
        self.select(CommandSpec::cargo("nextest").args(["run", "--locked"]))
    }
}

pub(crate) fn check(root: &Path, arm64: bool) -> Result<()> {
    if !arm64 {
        return CommandSpec::cargo("clippy")
            .arg("--workspace")
            .args(DENY_WARNINGS)
            .run(root);
    }
    for build in [Build::Workspace, Build::WINDOWS_MSIX] {
        build
            .all_targets(CommandSpec::cargo("check"), ARM64)
            .run(root)?;
        build.clippy(ARM64).run(root)?;
    }
    Ok(())
}

pub(crate) fn lint(root: &Path) -> Result<()> {
    lint_distributions(root, None)?;
    format::run(root, true)
}

pub(crate) fn run(root: &Path, profile: VerifyProfile) -> Result<()> {
    if matches!(profile, VerifyProfile::Portable) {
        return verify_portable(root);
    }

    format::run(root, true)?;
    if matches!(profile, VerifyProfile::Fast) {
        verify_portable(root)?;
    }

    let full = matches!(profile, VerifyProfile::Full | VerifyProfile::WindowsFull);
    if full {
        lint_distributions(root, None)?;
    } else {
        Build::WINDOWS_STANDALONE.clippy(None).run(root)?;
        Build::WINDOWS_MSIX
            .all_targets(CommandSpec::cargo("check"), None)
            .run(root)?;
    }

    architecture::run(root)?;
    if full {
        Build::Workspace.nextest().run(root)?;
        Build::WINDOWS_MSIX.nextest().run(root)?;
    } else {
        Build::WINDOWS_STANDALONE.nextest().run(root)?;
    }

    if matches!(profile, VerifyProfile::Full) {
        verify_release(root)?;
    }
    Ok(())
}

fn verify_portable(root: &Path) -> Result<()> {
    Build::Portable.clippy(None).run(root)?;
    Build::Portable.nextest().run(root)
}

fn verify_release(root: &Path) -> Result<()> {
    CommandSpec::cargo("deny")
        .args(["check", "advisories", "bans", "licenses", "sources"])
        .run(root)?;
    CommandSpec::new("cargo-machete")
        .args(["apps", "crates", "platforms", "tools"])
        .run(root)?;
    CommandSpec::new("typos").run(root)?;
    lint_distributions(root, ARM64)?;
    CommandSpec::new("lychee")
        .args(["--config", "lychee.toml", "README.md", "docs/**/*.md"])
        .run(root)?;
    CommandSpec::cargo("test")
        .args(["-p", "vibekey-update-signer", "--locked", "--", "--ignored"])
        .run(root)
}

fn lint_distributions(root: &Path, target: Option<Architecture>) -> Result<()> {
    Build::Workspace.clippy(target).run(root)?;
    Build::WINDOWS_MSIX.clippy(target).run(root)
}

#[cfg(test)]
mod tests {
    use super::Build;

    #[test]
    fn nextest_commands_exclude_bench_targets() {
        for build in [
            Build::Portable,
            Build::WINDOWS_STANDALONE,
            Build::Workspace,
            Build::WINDOWS_MSIX,
        ] {
            let command = build.nextest().display();
            assert!(!command.contains("--all-targets"), "{command}");
            assert!(!command.contains("--benches"), "{command}");
        }
    }
}
