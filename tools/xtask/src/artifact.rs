use std::{
    env, fs,
    io::{BufReader, Read},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use crate::{
    candidate::{Candidate, VerificationScope},
    cli::AuditPackageOptions,
    error::{Error, Result},
};

pub(crate) fn audit_package(root: &Path, options: AuditPackageOptions) -> Result<()> {
    let path = root.join(&options.artifact);
    match AuditKind::classify(&path) {
        AuditKind::Candidate(candidate) => audit_candidate(&candidate, &options)?,
        AuditKind::MsixPayload => crate::package_audit::audit_msix_payload(&path, options.arch)?,
        AuditKind::PeBinary => crate::package_audit::audit_pe(&path, required_arch(options.arch)?)?,
        AuditKind::ChecksummedArtifact => {
            verify_sidecar(&path)?;
        }
    }
    println!("Package audit passed: {}", path.display());
    Ok(())
}

enum AuditKind {
    Candidate(PathBuf),
    MsixPayload,
    PeBinary,
    ChecksummedArtifact,
}

impl AuditKind {
    fn classify(path: &Path) -> Self {
        if let Some(candidate) = candidate_path(path) {
            return Self::Candidate(candidate);
        }
        if is_msix_payload(path) {
            return Self::MsixPayload;
        }
        if is_pe_binary(path) {
            return Self::PeBinary;
        }
        Self::ChecksummedArtifact
    }
}

fn candidate_path(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        let candidate = path.join("candidate.json");
        return candidate.is_file().then_some(candidate);
    }
    file_name_is(path, "candidate.json").then(|| path.to_path_buf())
}

fn is_msix_payload(path: &Path) -> bool {
    path.is_dir() || file_name_starts_with(path, "AppxManifest.xml")
}

fn is_pe_binary(path: &Path) -> bool {
    if path.extension().is_none_or(|value| value != "exe") {
        return false;
    }
    !file_name_contains(path, "Setup")
}

fn file_name_is(path: &Path, expected: &str) -> bool {
    path.file_name().is_some_and(|name| name == expected)
}

fn file_name_starts_with(path: &Path, prefix: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(prefix))
}

fn file_name_contains(path: &Path, needle: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.contains(needle))
}

fn required_arch(arch: Option<crate::cli::Architecture>) -> Result<crate::cli::Architecture> {
    arch.ok_or_else(|| Error::Release("--arch is required when auditing a PE binary".into()))
}

fn audit_candidate(path: &Path, options: &AuditPackageOptions) -> Result<()> {
    let candidate = Candidate::load_and_verify(
        path,
        options.expected_commit.as_deref(),
        VerificationScope::CandidateArchive,
    )?;
    if options
        .expected_version
        .as_ref()
        .is_some_and(|version| version.to_string() != candidate.version)
    {
        return Err(Error::Release(format!(
            "candidate version {} does not match expected version",
            candidate.version
        )));
    }
    if options
        .expected_repository
        .as_ref()
        .is_some_and(|repository| repository != &candidate.source_repository)
    {
        return Err(Error::Release(format!(
            "candidate repository {} does not match expected repository",
            candidate.source_repository
        )));
    }
    emit_candidate_output(&candidate, options.github_output)
}

fn emit_candidate_output(candidate: &Candidate, enabled: bool) -> Result<()> {
    if !enabled {
        return Ok(());
    }
    let path = env::var_os("GITHUB_OUTPUT")
        .map(PathBuf::from)
        .ok_or_else(|| Error::Release("GITHUB_OUTPUT is required with --github-output".into()))?;
    use std::io::Write;
    let mut output = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
    writeln!(output, "candidate_commit={}", candidate.source_commit)
        .map_err(|source| Error::Io { path, source })
}

pub(crate) fn describe(path: &Path, target: &str) -> Result<Artifact> {
    let metadata = fs::metadata(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(Error::Release(format!(
            "artifact is missing or empty: {}",
            path.display()
        )));
    }
    Ok(Artifact {
        target: target.to_owned(),
        name: file_name(path)?,
        size: metadata.len(),
        sha256: sha256(path)?,
    })
}

pub(crate) fn verify_sidecar(path: &Path) -> Result<Artifact> {
    let target = infer_target(path)?;
    let artifact = describe(path, target)?;
    let sidecar = PathBuf::from(format!("{}.sha256", path.display()));
    let contents = fs::read_to_string(&sidecar).map_err(|source| Error::Io {
        path: sidecar.clone(),
        source,
    })?;
    let expected = contents.split_whitespace().next().unwrap_or_default();
    if expected != artifact.sha256 {
        return Err(Error::Release(format!(
            "checksum mismatch for {}: expected {}, found {}",
            artifact.name, expected, artifact.sha256
        )));
    }
    Ok(artifact)
}

pub(crate) fn sha256(path: &Path) -> Result<String> {
    let file = fs::File::open(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut reader = BufReader::new(file);
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer).map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    let bytes = digest.finalize();
    let mut encoded = String::with_capacity(bytes.len() * 2);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in bytes {
        encoded.push(HEX[usize::from(byte >> 4)] as char);
        encoded.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    Ok(encoded)
}

pub(crate) fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })?;
    fs::write(path, bytes).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn write_sidecar(path: &Path) -> Result<PathBuf> {
    let hash = sha256(path)?;
    let name = file_name(path)?;
    let sidecar = PathBuf::from(format!("{}.sha256", path.display()));
    fs::write(&sidecar, format!("{hash}  {name}\n")).map_err(|source| Error::Io {
        path: sidecar.clone(),
        source,
    })?;
    Ok(sidecar)
}

fn infer_target(path: &Path) -> Result<&'static str> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if name.contains("windows-x64") || name.contains("_x64") {
        Ok("windows-x64")
    } else if name.contains("windows-arm64") || name.contains("_arm64") {
        Ok("windows-arm64")
    } else {
        Err(Error::Release(format!(
            "could not infer target from artifact name: {name}"
        )))
    }
}

fn file_name(path: &Path) -> Result<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| Error::Release(format!("invalid artifact path: {}", path.display())))
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub(crate) struct Artifact {
    pub(crate) target: String,
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) sha256: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_supported_targets_from_release_names() {
        assert_eq!(
            infer_target(Path::new("VibeKey-1.5.0-windows-x64-Setup.exe")).unwrap(),
            "windows-x64"
        );
        assert_eq!(
            infer_target(Path::new("VibeKey_1.5.0.0_arm64.msix")).unwrap(),
            "windows-arm64"
        );
    }
}
