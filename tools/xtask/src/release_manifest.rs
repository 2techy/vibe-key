use std::path::{Path, PathBuf};

use vibekey_updater::{TargetManifest, UpdateManifest};

use crate::{
    artifact,
    candidate::{Candidate, VerificationScope},
    cli::ReleaseManifestOptions,
    error::{Error, Result},
};

pub(crate) fn create(root: &Path, options: ReleaseManifestOptions) -> Result<()> {
    validate_repository(&options.repository)?;
    let candidate_path = root.join(options.candidate);
    let candidate =
        Candidate::load_and_verify(&candidate_path, None, VerificationScope::PromotionDirectory)?;
    let tag = format!("v{}", candidate.version);
    let targets = candidate
        .artifacts
        .iter()
        .map(|item| TargetManifest {
            id: item.target.clone(),
            url: format!(
                "https://github.com/{}/releases/download/{tag}/{}",
                options.repository, item.name
            ),
            size: item.size,
            sha256: item.sha256.clone(),
        })
        .collect();
    let manifest = UpdateManifest {
        schema: 2,
        version: candidate.version,
        tag,
        published_at: candidate.created_at,
        targets,
    };
    manifest
        .validate()
        .map_err(|error| Error::Release(error.to_string()))?;
    let output = options
        .output
        .map(|path| root.join(path))
        .unwrap_or_else(|| sibling(&candidate_path, "update.json"));
    artifact::write_json(&output, &manifest)?;
    println!("Update manifest written to {}", output.display());
    Ok(())
}

fn validate_repository(repository: &str) -> Result<()> {
    let parts = repository.split('/').collect::<Vec<_>>();
    let [owner, name] = parts.as_slice() else {
        return invalid_repository(repository);
    };
    validate_repository_component(owner, repository)?;
    validate_repository_component(name, repository)
}

fn validate_repository_component(value: &str, repository: &str) -> Result<()> {
    if value.is_empty() {
        return invalid_repository(repository);
    }
    if value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    {
        Ok(())
    } else {
        invalid_repository(repository)
    }
}

fn invalid_repository<T>(repository: &str) -> Result<T> {
    Err(Error::Release(format!(
        "invalid GitHub repository identifier: {repository}"
    )))
}

fn sibling(path: &Path, name: &str) -> PathBuf {
    path.parent().unwrap_or_else(|| Path::new(".")).join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_owner_and_repository_only() {
        assert!(validate_repository("2techy/vibe-key").is_ok());
        assert!(validate_repository("vibe-key").is_err());
        assert!(validate_repository("owner/repo/extra").is_err());
        assert!(validate_repository("owner/repo name").is_err());
    }
}
