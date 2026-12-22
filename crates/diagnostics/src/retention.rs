//! Age and total-size retention for local diagnostic files.

use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use crate::DiagnosticsError;

/// Maximum age of retained diagnostic files.
pub const RETENTION: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Hard target for the approximate total size of retained diagnostic files.
pub const MAX_TOTAL_BYTES: u64 = 12 * 1024 * 1024;
/// Size to prune down to after the hard target is crossed.
const PRUNE_TARGET_BYTES: u64 = 10 * 1024 * 1024;

/// Returns the total byte size of diagnostic files below `directory`.
pub fn directory_size(directory: &Path) -> Result<u64, DiagnosticsError> {
    Ok(log_files(directory)?
        .into_iter()
        .try_fold(0_u64, |total, path| {
            Ok::<_, std::io::Error>(total.saturating_add(path.metadata()?.len()))
        })?)
}

/// Removes all local diagnostic files and empty diagnostic subdirectories.
pub fn clear(directory: &Path) -> Result<(), DiagnosticsError> {
    for path in log_files(directory)? {
        std::fs::remove_file(path)?;
    }
    remove_empty_directories(directory)?;
    Ok(())
}

/// Applies age and total-size retention to diagnostic files.
pub fn prune(directory: &Path, now: SystemTime) -> Result<(), DiagnosticsError> {
    remove_expired(directory, now)?;
    let mut files = log_files(directory)?;
    files.sort_by_key(|path| path.metadata().and_then(|meta| meta.modified()).ok());
    let mut total = directory_size(directory)?;
    if total <= MAX_TOTAL_BYTES {
        remove_empty_directories(directory)?;
        return Ok(());
    }
    for path in files {
        if total <= PRUNE_TARGET_BYTES {
            break;
        }
        let size = path.metadata()?.len();
        std::fs::remove_file(path)?;
        total = total.saturating_sub(size);
    }
    remove_empty_directories(directory)?;
    Ok(())
}

pub(super) fn log_files(directory: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    if !directory.exists() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    let mut pending = vec![directory.to_owned()];
    while let Some(current) = pending.pop() {
        for entry in std::fs::read_dir(current)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let path = entry.path();
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension == "jsonl")
            {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn remove_expired(directory: &Path, now: SystemTime) -> Result<(), DiagnosticsError> {
    for path in log_files(directory)? {
        let modified = path.metadata()?.modified()?;
        if now.duration_since(modified).unwrap_or_default() > RETENTION {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn remove_empty_directories(root: &Path) -> Result<(), std::io::Error> {
    if !root.exists() {
        return Ok(());
    }
    let mut directories = Vec::new();
    let mut pending = vec![root.to_owned()];
    while let Some(current) = pending.pop() {
        let children = child_directories(&current)?;
        pending.extend(children.iter().cloned());
        directories.extend(children);
    }
    directories.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for directory in directories {
        remove_if_empty(&directory)?;
    }
    Ok(())
}

fn child_directories(directory: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut children = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            children.push(entry.path());
        }
    }
    Ok(children)
}

fn remove_if_empty(directory: &Path) -> Result<(), std::io::Error> {
    if std::fs::read_dir(directory)?.next().is_none() {
        std::fs::remove_dir(directory)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs::File,
        sync::atomic::{AtomicU64, Ordering},
    };

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "vibekey-diagnostics-{name}-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn cases_clear_removes_nested_and_legacy_logs_but_preserves_other_files_and_clear_removes_empty_day_directories()
     {
        clear_removes_nested_and_legacy_logs_but_preserves_other_files();
        clear_removes_empty_day_directories();
    }

    fn clear_removes_nested_and_legacy_logs_but_preserves_other_files() {
        let directory = temp_dir("clear");
        let day = directory.join("2026-08-13");
        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(directory.join("runtime-v1.jsonl"), "{}\n").unwrap();
        std::fs::write(day.join("runtime-v2.jsonl"), "{}\n").unwrap();
        std::fs::write(day.join("keep.txt"), "keep").unwrap();
        clear(&directory).unwrap();
        assert_eq!(directory_size(&directory).unwrap(), 0);
        assert!(day.join("keep.txt").exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    fn clear_removes_empty_day_directories() {
        let directory = temp_dir("empty-day");
        let day = directory.join("2026-08-13");
        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(day.join("runtime.jsonl"), "{}\n").unwrap();
        clear(&directory).unwrap();
        assert!(!day.exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn prune_enforces_the_recursive_total_size_cap() {
        let directory = temp_dir("size");
        let day = directory.join("2026-08-13");
        std::fs::create_dir_all(&day).unwrap();
        let path = day.join("oversized.jsonl");
        File::create(&path)
            .unwrap()
            .set_len(MAX_TOTAL_BYTES + 1)
            .unwrap();
        prune(&directory, SystemTime::now()).unwrap();
        assert!(!path.exists());
        assert!(!day.exists());
        assert!(directory_size(&directory).unwrap() <= PRUNE_TARGET_BYTES);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
