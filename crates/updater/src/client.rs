use std::{
    fs::{self, File},
    io::{Read, Write},
    path::PathBuf,
};

use minisign_verify::{PublicKey, Signature};
use semver::Version;
use sha2::{Digest, Sha256};

use crate::{
    CheckOutcome, MANIFEST_ASSET_NAME, MAX_ARTIFACT_SIZE, SIGNATURE_ASSET_NAME, TargetManifest,
    UpdateError, UpdateInfo, UpdateManifest, manifest::validate_https_url,
};
use ureq::ResponseExt;

const MAX_METADATA_SIZE: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DownloadProgress {
    pub downloaded: u64,
    pub total: u64,
}

#[derive(Clone)]
pub struct UpdateClient {
    agent: ureq::Agent,
    base_url: String,
    public_key: String,
    cache_root: Option<PathBuf>,
    target_preferences: Vec<String>,
    artifact_file_name: String,
}

impl UpdateClient {
    /// Creates a client for a platform-owned update feed.
    pub fn new(base_url: impl Into<String>, public_key: impl Into<String>) -> Self {
        Self {
            agent: ureq::Agent::new_with_defaults(),
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            public_key: public_key.into(),
            cache_root: None,
            target_preferences: Vec::new(),
            artifact_file_name: "artifact.bin".to_owned(),
        }
    }

    /// Configures platform-specific target preference and cache policy.
    pub fn for_platform(
        mut self,
        cache_root: PathBuf,
        target_preferences: &[&str],
        artifact_file_name: impl Into<String>,
    ) -> Self {
        self.cache_root = Some(cache_root);
        self.target_preferences = target_preferences
            .iter()
            .map(|target| (*target).to_owned())
            .collect();
        self.artifact_file_name = artifact_file_name.into();
        self
    }

    pub fn check(&self, current_version: &str) -> Result<CheckOutcome<UpdateInfo>, UpdateError> {
        if self.public_key.trim().is_empty() {
            return Err(UpdateError::MissingPublicKey);
        }
        if self.base_url.trim().is_empty() {
            return Err(UpdateError::MissingReleaseEndpoint);
        }
        let current = Version::parse(current_version)
            .map_err(|_| UpdateError::InvalidVersion(current_version.to_owned()))?;

        let manifest_bytes = match self.fetch_manifest() {
            Ok(bytes) => bytes,
            Err(UpdateError::Network { .. } | UpdateError::Io(_)) => self.fetch_manifest()?,
            Err(error) => return Err(error),
        };

        let manifest: UpdateManifest = serde_json::from_slice(&manifest_bytes).map_err(|_| {
            UpdateError::InvalidManifest("manifest JSON structure is invalid".to_owned())
        })?;
        manifest.validate().map_err(UpdateError::from_manifest)?;

        let available = Version::parse(&manifest.version)
            .map_err(|_| UpdateError::InvalidVersion(manifest.version.clone()))?;
        if available <= current {
            return Ok(CheckOutcome::UpToDate);
        }

        let preferences = self
            .target_preferences
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        let target = manifest
            .select_target(&preferences)
            .ok_or(UpdateError::NoCompatibleTarget)?
            .clone();
        let artifact_url = target.url.clone();

        Ok(CheckOutcome::Available {
            version: manifest.version.clone(),
            candidate: UpdateInfo {
                manifest,
                target,
                artifact_url,
            },
        })
    }

    fn fetch_manifest(&self) -> Result<Vec<u8>, UpdateError> {
        let manifest_url = format!("{}/{MANIFEST_ASSET_NAME}", self.base_url);
        let signature_url = format!("{}/{SIGNATURE_ASSET_NAME}", self.base_url);

        let manifest_bytes = self.fetch(&manifest_url, MAX_METADATA_SIZE)?;
        let signature_bytes = self.fetch(&signature_url, MAX_METADATA_SIZE)?;
        verify_signature(&self.public_key, &manifest_bytes, &signature_bytes)?;
        Ok(manifest_bytes)
    }

    pub fn download(
        &self,
        update: &UpdateInfo,
        mut on_progress: impl FnMut(DownloadProgress),
    ) -> Result<PathBuf, UpdateError> {
        update
            .manifest
            .validate()
            .map_err(UpdateError::from_manifest)?;
        update
            .target
            .validate()
            .map_err(UpdateError::from_manifest)?;
        validate_https_url(&update.artifact_url).map_err(UpdateError::from_manifest)?;

        let directory = self
            .cache_root
            .as_ref()
            .ok_or(UpdateError::CacheUnavailable)?
            .join(&update.manifest.version)
            .join(&update.target.id);
        fs::create_dir_all(&directory)?;
        let destination = directory.join(&self.artifact_file_name);
        let partial = destination.with_extension("part");

        let mut response = self
            .agent
            .get(&update.artifact_url)
            .header("User-Agent", "VibeKey-Updater")
            .call()
            .map_err(|error| request_error(&update.artifact_url, error))?;

        // Validate the final URL after redirects.
        let final_url = response.get_uri().to_string();
        validate_https_url(&final_url).map_err(UpdateError::from_manifest)?;

        let mut reader = response.body_mut().as_reader();
        let mut output = File::create(&partial)?;
        let mut hasher = Sha256::new();
        let mut downloaded = 0_u64;
        let mut buffer = [0_u8; 64 * 1024];

        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            downloaded = downloaded.saturating_add(read as u64);
            if downloaded > update.target.size || downloaded > MAX_ARTIFACT_SIZE {
                drop(output);
                let _ = fs::remove_file(&partial);
                return Err(UpdateError::InstallerTooLarge);
            }
            output.write_all(&buffer[..read])?;
            hasher.update(&buffer[..read]);
            on_progress(DownloadProgress {
                downloaded,
                total: update.target.size,
            });
        }
        output.flush()?;
        drop(output);

        if downloaded != update.target.size {
            let _ = fs::remove_file(&partial);
            return Err(UpdateError::SizeMismatch);
        }
        let checksum = hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        if !checksum_matches(&checksum, &update.target.sha256) {
            let _ = fs::remove_file(&partial);
            return Err(UpdateError::ChecksumMismatch);
        }

        if destination.exists() {
            fs::remove_file(&destination)?;
        }
        fs::rename(partial, &destination)?;
        Ok(destination)
    }

    fn fetch(&self, url: &str, limit: u64) -> Result<Vec<u8>, UpdateError> {
        let is_http_fixture =
            url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost");
        if !is_http_fixture {
            validate_https_url(url).map_err(UpdateError::from_manifest)?;
        }

        let mut response = self
            .agent
            .get(url)
            .header("Accept", "application/octet-stream, application/json")
            .header("User-Agent", "VibeKey-Updater")
            .call()
            .map_err(|error| request_error(url, error))?;

        if !is_http_fixture {
            validate_https_url(&response.get_uri().to_string())
                .map_err(UpdateError::from_manifest)?;
        }

        let mut bytes = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            Err(UpdateError::MetadataTooLarge)
        } else {
            Ok(bytes)
        }
    }
}

fn request_error(url: &str, error: ureq::Error) -> UpdateError {
    match error {
        ureq::Error::StatusCode(status) => UpdateError::Http {
            status,
            url: url.to_owned(),
        },
        error => UpdateError::Network {
            url: url.to_owned(),
            message: error.to_string(),
        },
    }
}

fn checksum_matches(actual: &str, expected: &str) -> bool {
    actual.eq_ignore_ascii_case(expected)
}

pub fn verify_artifact_file(
    path: &std::path::Path,
    target: &TargetManifest,
) -> Result<(), UpdateError> {
    if target.size == 0 || target.size > MAX_ARTIFACT_SIZE {
        return Err(UpdateError::InstallerTooLarge);
    }
    let mut file = File::open(path)?;
    if file.metadata()?.len() != target.size {
        return Err(UpdateError::SizeMismatch);
    }
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let checksum = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if checksum_matches(&checksum, &target.sha256) {
        Ok(())
    } else {
        Err(UpdateError::ChecksumMismatch)
    }
}

fn verify_signature(
    public_key: &str,
    manifest: &[u8],
    signature: &[u8],
) -> Result<(), UpdateError> {
    let public_key =
        PublicKey::from_base64(public_key.trim()).map_err(|_| UpdateError::InvalidSignature)?;
    let signature = std::str::from_utf8(signature)
        .ok()
        .and_then(|value| Signature::decode(value).ok())
        .ok_or(UpdateError::InvalidSignature)?;
    public_key
        .verify(manifest, &signature, false)
        .map_err(|_| UpdateError::InvalidSignature)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Cursor, net::TcpListener, thread};

    use minisign::{KeyAlgorithm, KeyPair};

    #[test]
    fn cases_documented_minisign_signature_verifies_and_tampering_fails_and_checksum_mismatch_is_rejected()
     {
        documented_minisign_signature_verifies_and_tampering_fails();
        checksum_mismatch_is_rejected();
    }

    fn documented_minisign_signature_verifies_and_tampering_fails() {
        let public_key = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
        let signature = b"untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1633700835\tfile:test\tprehashed\nwLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==\n";
        assert!(verify_signature(public_key, b"test", signature).is_ok());
        assert!(matches!(
            verify_signature(public_key, b"tampered", signature),
            Err(UpdateError::InvalidSignature)
        ));
    }

    fn checksum_mismatch_is_rejected() {
        assert!(checksum_matches(&"a".repeat(64), &"a".repeat(64)));
        assert!(!checksum_matches(&"a".repeat(64), &"b".repeat(64)));
    }

    #[test]
    fn cases_missing_public_distribution_endpoint_is_rejected_and_http_errors_keep_status_and_url()
    {
        missing_public_distribution_endpoint_is_rejected();
        http_errors_keep_status_and_url();
    }

    fn missing_public_distribution_endpoint_is_rejected() {
        assert!(matches!(
            UpdateClient::new("", "configured-public-key").check("0.1.0"),
            Err(UpdateError::MissingReleaseEndpoint)
        ));
    }

    fn http_errors_keep_status_and_url() {
        let error = request_error(
            "https://example.com/update.json",
            ureq::Error::StatusCode(404),
        );

        assert!(matches!(
            error,
            UpdateError::Http { status: 404, url } if url == "https://example.com/update.json"
        ));
    }

    #[test]
    fn cases_artifact_file_is_checked_again_before_execution_and_check_uses_signed_github_release_layout_from_http_fixture()
     {
        artifact_file_is_checked_again_before_execution();
        check_uses_signed_github_release_layout_from_http_fixture();
    }

    fn artifact_file_is_checked_again_before_execution() {
        let bytes = b"verified installer";
        let checksum = Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let path = std::env::temp_dir().join(format!(
            "vibekey-windows-update-test-{}-{}.exe",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::write(&path, bytes).unwrap();
        let target = TargetManifest {
            id: "windows-x64".to_owned(),
            url: "https://github.com/2techy/vibe-key/releases/download/v0.2.0/VibeKey-0.2.0-windows-x64-Setup.exe".to_owned(),
            size: bytes.len() as u64,
            sha256: checksum,
        };
        assert!(verify_artifact_file(&path, &target).is_ok());

        fs::write(&path, b"tampered installer").unwrap();
        assert!(matches!(
            verify_artifact_file(&path, &target),
            Err(UpdateError::SizeMismatch | UpdateError::ChecksumMismatch)
        ));
        let _ = fs::remove_file(path);
    }

    fn build_signed_manifest(
        sk: &minisign::SecretKey,
        version: &str,
        installer: &[u8],
    ) -> (Vec<u8>, Vec<u8>) {
        let installer_hash = Sha256::digest(installer)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let manifest = serde_json::to_vec(&UpdateManifest {
            schema: 2,
            version: version.to_owned(),
            tag: format!("v{version}"),
            published_at: "2026-08-01T00:00:00Z".to_owned(),
            targets: vec![
                TargetManifest {
                    id: "windows-x64".to_owned(),
                    url: format!(
                        "https://github.com/2techy/vibe-key/releases/download/v{version}/VibeKey-{version}-windows-x64-Setup.exe"
                    ),
                    size: installer.len() as u64,
                    sha256: installer_hash.clone(),
                },
                TargetManifest {
                    id: "windows-arm64".to_owned(),
                    url: format!(
                        "https://github.com/2techy/vibe-key/releases/download/v{version}/VibeKey-{version}-windows-arm64-Setup.exe"
                    ),
                    size: installer.len() as u64,
                    sha256: installer_hash,
                },
            ],
        })
        .unwrap();
        let signature = minisign::sign(None, sk, Cursor::new(&manifest), None, None)
            .unwrap()
            .into_string()
            .into_bytes();
        (manifest, signature)
    }

    fn spawn_mock_server(
        listener: TcpListener,
        manifest: Vec<u8>,
        signature: Vec<u8>,
    ) -> thread::JoinHandle<()> {
        thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0_u8; 2048];
                let length = stream.read(&mut request).unwrap();
                let first_line = String::from_utf8_lossy(&request[..length])
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let body = if first_line.contains(" /update.json.minisig ") {
                    &signature
                } else {
                    &manifest
                };
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                stream.write_all(body).unwrap();
            }
        })
    }

    fn check_uses_signed_github_release_layout_from_http_fixture() {
        let KeyPair { pk, sk } =
            KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let base = format!("http://{address}");
        let (manifest, signature) = build_signed_manifest(&sk, "0.2.0", b"fixture installer");
        let server = spawn_mock_server(listener, manifest, signature);

        let outcome = UpdateClient::new(&base, pk.to_base64())
            .for_platform(std::env::temp_dir(), &["windows-x64"], "installer.exe")
            .check("0.1.0")
            .unwrap();
        server.join().unwrap();
        let CheckOutcome::Available {
            candidate: update, ..
        } = outcome
        else {
            panic!("expected an available update");
        };
        assert_eq!(update.manifest.version, "0.2.0");
        assert_eq!(
            update.artifact_url,
            "https://github.com/2techy/vibe-key/releases/download/v0.2.0/VibeKey-0.2.0-windows-x64-Setup.exe"
        );
    }
}
