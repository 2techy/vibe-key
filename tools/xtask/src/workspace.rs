use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    command::CommandSpec,
    error::{Error, Result},
};

const INTERNAL_PACKAGE_VERSION: &str = "1.0.0";
const WINDOWS_APPLICATION_PACKAGE: &str = "vibekey-windows-app";

#[derive(Debug, Deserialize)]
pub(crate) struct Metadata {
    pub(crate) packages: Vec<Package>,
    pub(crate) target_directory: PathBuf,
    pub(crate) build_directory: PathBuf,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Package {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) license: Option<String>,
    pub(crate) source: Option<String>,
    pub(crate) manifest_path: PathBuf,
}

impl Metadata {
    pub(crate) fn load(root: &Path, include_dependencies: bool) -> Result<Self> {
        let mut command =
            CommandSpec::cargo("metadata").args(["--format-version", "1", "--locked"]);
        if !include_dependencies {
            command = command.arg("--no-deps");
        }
        let output = command.output(root)?;
        serde_json::from_str(&output).map_err(|source| Error::Json {
            path: root.join("Cargo.toml"),
            source,
        })
    }

    pub(crate) fn windows_application_version(&self) -> Result<semver::Version> {
        let package = self
            .packages
            .iter()
            .find(|package| package.name == WINDOWS_APPLICATION_PACKAGE)
            .ok_or_else(|| Error::Release("vibekey-windows-app is missing from metadata".into()))?;
        semver::Version::parse(&package.version).map_err(|error| {
            Error::Release(format!("invalid Windows application version: {error}"))
        })
    }
}

pub(crate) fn verify_release_versions(root: &Path) -> Result<()> {
    let metadata = Metadata::load(root, false)?;
    let version = metadata.windows_application_version()?.to_string();
    let applications = root.join("apps");
    let mismatched = metadata
        .packages
        .iter()
        .filter(|package| {
            !package.manifest_path.starts_with(&applications)
                && package.version != INTERNAL_PACKAGE_VERSION
        })
        .map(|package| format!("{} {}", package.name, package.version))
        .collect::<Vec<_>>();
    if !mismatched.is_empty() {
        return Err(Error::Release(format!(
            "internal packages must keep technical version {INTERNAL_PACKAGE_VERSION}: {}",
            mismatched.join(", ")
        )));
    }
    let manifest_path = root.join(".github/release-please/windows-manifest.json");
    let manifest = std::fs::read(&manifest_path).map_err(|source| Error::Io {
        path: manifest_path.clone(),
        source,
    })?;
    let manifest: std::collections::BTreeMap<String, String> = serde_json::from_slice(&manifest)
        .map_err(|source| Error::Json {
            path: manifest_path,
            source,
        })?;
    let version_path = root.join(".github/release-please/windows-version.txt");
    let version_file = std::fs::read_to_string(&version_path).map_err(|source| Error::Io {
        path: version_path,
        source,
    })?;
    if manifest.get(".").is_some_and(|value| value == &version) && version_file.trim() == version {
        Ok(())
    } else {
        Err(Error::Release(format!(
            "Windows release metadata does not match application version {version}"
        )))
    }
}
