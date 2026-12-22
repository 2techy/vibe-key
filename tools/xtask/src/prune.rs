use std::{
    fs::{self, Metadata},
    io,
    path::Path,
};

use crate::{
    command::CommandSpec,
    error::{Error, Result},
    workspace::Metadata as CargoMetadata,
};

const GIB: u64 = 1024 * 1024 * 1024;

pub(crate) fn run(root: &Path, dry_run: bool) -> Result<()> {
    let target = root.join("target");
    let metadata = match fs::symlink_metadata(&target) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(source) => return Err(io_error(&target, source)),
    };
    reject_link(&target, &metadata)?;
    if !metadata.is_dir() {
        return Err(Error::Prune(format!(
            "{} is not a directory",
            target.display()
        )));
    }

    require_local_target(&CargoMetadata::load(root, false)?, &target)?;

    let bytes = target_size(&target)?;
    println!("target: {:.2} GiB", bytes as f64 / GIB as f64);
    let Some(command) = cleanup_for_size(bytes) else {
        return Ok(());
    };

    if dry_run {
        println!("Would run {}", command.display());
        return Ok(());
    }
    #[cfg(windows)]
    require_executable_outside(&target)?;
    // Keep cleanup scoped to the directory we inspected if Cargo config changes.
    command
        .args([
            "--target-dir",
            "target",
            "--config",
            "build.build-dir='target'",
        ])
        .run(root)
}

fn require_local_target(metadata: &CargoMetadata, target: &Path) -> Result<()> {
    if metadata.target_directory != target || metadata.build_directory != target {
        return Err(Error::Prune(
            "Cargo's target and build directories must both be the workspace's target directory"
                .into(),
        ));
    }
    Ok(())
}

fn cleanup_for_size(bytes: u64) -> Option<CommandSpec> {
    if bytes > 24 * GIB {
        Some(CommandSpec::cargo("clean"))
    } else if bytes > 12 * GIB {
        Some(CommandSpec::cargo("clean").arg("--workspace"))
    } else {
        None
    }
}

fn target_size(target: &Path) -> Result<u64> {
    let mut directories = vec![target.to_path_buf()];
    let mut bytes: u64 = 0;
    while let Some(path) = directories.pop() {
        let metadata = fs::symlink_metadata(&path).map_err(|source| io_error(&path, source))?;
        reject_link(&path, &metadata)?;
        for entry in fs::read_dir(&path).map_err(|source| io_error(&path, source))? {
            let entry = entry.map_err(|source| io_error(&path, source))?;
            let child = entry.path();
            let metadata = entry
                .metadata()
                .map_err(|source| io_error(&child, source))?;
            reject_link(&child, &metadata)?;
            if metadata.is_dir() {
                directories.push(child);
            } else {
                bytes = bytes.saturating_add(metadata.len());
            }
        }
    }
    Ok(bytes)
}

fn reject_link(path: &Path, metadata: &Metadata) -> Result<()> {
    #[cfg(windows)]
    let is_reparse_point = {
        use std::os::windows::fs::MetadataExt;

        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    };
    #[cfg(not(windows))]
    let is_reparse_point = false;

    if metadata.is_symlink() || is_reparse_point {
        return Err(Error::Prune(format!("{} is a linked path", path.display())));
    }
    Ok(())
}

#[cfg(windows)]
fn require_executable_outside(target: &Path) -> Result<()> {
    // Windows locks the executable and its hard links until the process exits.
    let executable =
        std::env::current_exe().map_err(|source| io_error(Path::new("xtask"), source))?;
    let resolved_executable = executable
        .canonicalize()
        .map_err(|source| io_error(&executable, source))?;
    let resolved_target = target
        .canonicalize()
        .map_err(|source| io_error(target, source))?;
    if resolved_executable.starts_with(resolved_target) {
        return Err(Error::Prune(
            "xtask is running inside target. Run `just prune` instead".into(),
        ));
    }
    Ok(())
}

fn io_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_cleanup_after_each_threshold() {
        for (bytes, expected) in [
            (0, None),
            (12 * GIB, None),
            (12 * GIB + 1, Some("cargo clean --workspace")),
            (24 * GIB, Some("cargo clean --workspace")),
            (24 * GIB + 1, Some("cargo clean")),
        ] {
            let command = cleanup_for_size(bytes).as_ref().map(CommandSpec::display);
            assert_eq!(command.as_deref(), expected, "{bytes} bytes");
        }
    }

    #[test]
    fn requires_both_cargo_directories_to_be_local() {
        let local = Path::new("target");
        for (target, build, allowed) in [
            ("target", "target", true),
            ("shared", "target", false),
            ("target", "shared", false),
            ("shared", "shared", false),
        ] {
            let metadata = CargoMetadata {
                packages: Vec::new(),
                target_directory: target.into(),
                build_directory: build.into(),
            };
            assert_eq!(require_local_target(&metadata, local).is_ok(), allowed);
        }
    }
}
