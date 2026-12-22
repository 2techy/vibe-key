use std::{collections::BTreeMap, fs, path::Path};

use serde::{Deserialize, Serialize};

use crate::{
    artifact::{self, Artifact},
    cli::CandidateOptions,
    command::CommandSpec,
    error::{Error, Result},
    timestamp,
    workspace::{Metadata, Package},
};

const SOURCE_REF: &str = "refs/heads/master";

#[derive(Clone, Copy)]
pub(crate) enum VerificationScope {
    CandidateArchive,
    PromotionDirectory,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Candidate {
    pub(crate) schema: u32,
    pub(crate) version: String,
    pub(crate) source_repository: String,
    pub(crate) source_commit: String,
    pub(crate) source_ref: String,
    pub(crate) workflow_run_id: String,
    pub(crate) created_at: String,
    pub(crate) artifacts: Vec<Artifact>,
    pub(crate) evidence: Vec<Evidence>,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Evidence {
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) sha256: String,
}

#[derive(Serialize)]
struct Sbom {
    #[serde(rename = "bomFormat")]
    format: &'static str,
    #[serde(rename = "specVersion")]
    spec_version: &'static str,
    version: u32,
    metadata: SbomMetadata,
    components: Vec<SbomComponent>,
}

#[derive(Serialize)]
struct SbomMetadata {
    timestamp: String,
    component: SbomComponent,
}

#[derive(Clone, Serialize)]
struct SbomComponent {
    #[serde(rename = "type")]
    kind: &'static str,
    name: String,
    version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    licenses: Option<Vec<SbomLicenseChoice>>,
}

#[derive(Clone, Serialize)]
#[serde(untagged)]
enum SbomLicenseChoice {
    License { license: SbomLicense },
    Expression { expression: String },
}

#[derive(Clone, Serialize)]
struct SbomLicense {
    id: String,
}

#[derive(Serialize)]
struct LicenseReport {
    schema: u32,
    generated_at: String,
    packages: Vec<LicensePackage>,
}

#[derive(Serialize)]
struct LicensePackage {
    name: String,
    version: String,
    license: String,
    source: String,
}

pub(crate) fn create(root: &Path, options: CandidateOptions) -> Result<()> {
    validate_version(root, &options.version)?;
    let directory = root.join(options.directory);
    fs::create_dir_all(&directory).map_err(|source| Error::Io {
        path: directory.clone(),
        source,
    })?;
    let created_at = timestamp::now();
    let metadata = Metadata::load(root, true)?;
    let evidence = generate_evidence(&directory, &metadata.packages, &created_at)?;
    let candidate = Candidate {
        schema: 1,
        version: options.version.to_string(),
        source_repository: options.repository,
        source_commit: resolve_commit(root, &options.source)?,
        source_ref: SOURCE_REF.to_owned(),
        workflow_run_id: options.workflow_run_id,
        created_at,
        artifacts: expected_installers(&directory, &options.version)?,
        evidence,
    };
    let output = directory.join("candidate.json");
    artifact::write_json(&output, &candidate)?;
    candidate.verify(&directory, None, VerificationScope::CandidateArchive)?;
    println!("Candidate provenance written to {}", output.display());
    Ok(())
}

impl Candidate {
    pub(crate) fn load_and_verify(
        path: &Path,
        expected_commit: Option<&str>,
        scope: VerificationScope,
    ) -> Result<Self> {
        let bytes = fs::read(path).map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let candidate = serde_json::from_slice::<Self>(&bytes).map_err(|source| Error::Json {
            path: path.to_path_buf(),
            source,
        })?;
        let directory = path.parent().unwrap_or_else(|| Path::new("."));
        candidate.verify(directory, expected_commit, scope)?;
        Ok(candidate)
    }

    fn verify(
        &self,
        directory: &Path,
        expected_commit: Option<&str>,
        scope: VerificationScope,
    ) -> Result<()> {
        if self.schema != 1 {
            return Err(Error::Release(format!(
                "unsupported candidate schema: {}",
                self.schema
            )));
        }
        semver::Version::parse(&self.version)
            .map_err(|error| Error::Release(format!("invalid candidate version: {error}")))?;
        if self.source_ref != SOURCE_REF || !is_commit(&self.source_commit) {
            return Err(Error::Release(
                "candidate must identify refs/heads/master and a full source commit".into(),
            ));
        }
        if expected_commit
            .is_some_and(|expected| !expected.eq_ignore_ascii_case(&self.source_commit))
        {
            return Err(Error::Release(
                "candidate commit does not match workflow commit".into(),
            ));
        }
        verify_allowlist(directory, self, scope)?;
        for artifact in &self.artifacts {
            verify_descriptor(directory, &artifact.name, artifact.size, &artifact.sha256)?;
        }
        for item in &self.evidence {
            verify_descriptor(directory, &item.name, item.size, &item.sha256)?;
        }
        Ok(())
    }
}

fn validate_version(root: &Path, version: &semver::Version) -> Result<()> {
    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err(Error::Release(
            "release version must be MAJOR.MINOR.PATCH".into(),
        ));
    }
    let application = Metadata::load(root, false)?.windows_application_version()?;
    if &application == version {
        Ok(())
    } else {
        Err(Error::Release(format!(
            "candidate version {version} does not match Windows application version {application}"
        )))
    }
}

fn expected_installers(directory: &Path, version: &semver::Version) -> Result<Vec<Artifact>> {
    ["x64", "arm64"]
        .map(|arch| {
            let name = format!("VibeKey-{version}-windows-{arch}-Setup.exe");
            artifact::verify_sidecar(&directory.join(name))
        })
        .into_iter()
        .collect()
}

fn resolve_commit(root: &Path, source: &str) -> Result<String> {
    let commit = CommandSpec::new("git")
        .args(["rev-parse", source])
        .output(root)?
        .trim()
        .to_owned();
    if is_commit(&commit) {
        Ok(commit)
    } else {
        Err(Error::Release(format!(
            "could not resolve a full commit for {source}"
        )))
    }
}

fn is_commit(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn generate_evidence(
    directory: &Path,
    packages: &[Package],
    created_at: &str,
) -> Result<Vec<Evidence>> {
    let sbom_path = directory.join("sbom.cdx.json");
    artifact::write_json(&sbom_path, &build_sbom(packages, created_at))?;
    let licenses_path = directory.join("licenses.json");
    artifact::write_json(&licenses_path, &build_license_report(packages, created_at))?;
    [("sbom", sbom_path), ("licenses", licenses_path)]
        .into_iter()
        .map(|(kind, path)| {
            let descriptor = artifact::describe(&path, kind)?;
            Ok(Evidence {
                kind: kind.to_owned(),
                name: descriptor.name,
                size: descriptor.size,
                sha256: descriptor.sha256,
            })
        })
        .collect()
}

fn build_sbom(packages: &[Package], timestamp: &str) -> Sbom {
    let components = packages.iter().map(sbom_component).collect::<Vec<_>>();
    let component = components
        .iter()
        .find(|item| item.name == "vibekey-windows-app")
        .cloned()
        .unwrap_or_else(|| SbomComponent {
            kind: "application",
            name: "VibeKey".into(),
            version: "unknown".into(),
            licenses: None,
        });
    Sbom {
        format: "CycloneDX",
        spec_version: "1.5",
        version: 1,
        metadata: SbomMetadata {
            timestamp: timestamp.to_owned(),
            component: SbomComponent {
                kind: "application",
                ..component
            },
        },
        components,
    }
}

fn sbom_component(package: &Package) -> SbomComponent {
    SbomComponent {
        kind: "library",
        name: package.name.clone(),
        version: package.version.clone(),
        licenses: package
            .license
            .as_ref()
            .map(|license| vec![sbom_license(license)]),
    }
}

fn sbom_license(value: &str) -> SbomLicenseChoice {
    if is_spdx_expression(value) {
        SbomLicenseChoice::Expression {
            expression: value.to_owned(),
        }
    } else {
        SbomLicenseChoice::License {
            license: SbomLicense {
                id: value.to_owned(),
            },
        }
    }
}

fn is_spdx_expression(value: &str) -> bool {
    [" OR ", " AND ", " WITH "]
        .iter()
        .any(|operator| value.contains(operator))
}

fn build_license_report(packages: &[Package], timestamp: &str) -> LicenseReport {
    let unique = packages
        .iter()
        .map(|package| {
            (
                (package.name.clone(), package.version.clone()),
                LicensePackage {
                    name: package.name.clone(),
                    version: package.version.clone(),
                    license: package.license.clone().unwrap_or_else(|| "UNKNOWN".into()),
                    source: package.source.clone().unwrap_or_else(|| "workspace".into()),
                },
            )
        })
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect();
    LicenseReport {
        schema: 1,
        generated_at: timestamp.to_owned(),
        packages: unique,
    }
}

fn verify_allowlist(
    directory: &Path,
    candidate: &Candidate,
    scope: VerificationScope,
) -> Result<()> {
    let mut expected = candidate
        .artifacts
        .iter()
        .flat_map(|item| [item.name.clone(), format!("{}.sha256", item.name)])
        .chain(candidate.evidence.iter().map(|item| item.name.clone()))
        .chain(["candidate.json".to_owned()])
        .collect::<Vec<_>>();
    expected.sort();
    let mut actual = fs::read_dir(directory)
        .map_err(|source| Error::Io {
            path: directory.to_path_buf(),
            source,
        })?
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect::<Vec<_>>();
    if matches!(scope, VerificationScope::PromotionDirectory) {
        actual.retain(|name| name != "update.json" && name != "update.json.minisig");
    }
    actual.sort();
    if actual == expected {
        Ok(())
    } else {
        Err(Error::Release(format!(
            "candidate file allowlist mismatch; expected {expected:?}, found {actual:?}"
        )))
    }
}

fn verify_descriptor(directory: &Path, name: &str, size: u64, sha256: &str) -> Result<()> {
    let actual = artifact::describe(&directory.join(name), "evidence")?;
    if actual.size == size && actual.sha256 == sha256 {
        Ok(())
    } else {
        Err(Error::Release(format!(
            "candidate evidence mismatch for {name}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_accepts_only_full_hex_commits_and_distinguishes_spdx_expressions_from_license_ids() {
        accepts_only_full_hex_commits();
        distinguishes_spdx_expressions_from_license_ids();
    }

    fn accepts_only_full_hex_commits() {
        assert!(is_commit(&"a".repeat(40)));
        assert!(!is_commit(&"g".repeat(40)));
        assert!(!is_commit("abc"));
    }

    fn distinguishes_spdx_expressions_from_license_ids() {
        assert!(is_spdx_expression("MIT OR Apache-2.0"));
        assert!(is_spdx_expression(
            "GPL-2.0-only WITH Classpath-exception-2.0"
        ));
        assert!(!is_spdx_expression("Apache-2.0"));
    }
}
