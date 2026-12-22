use std::{fs, io::Read, path::Path};

use crate::{
    cli::Architecture,
    error::{Error, Result},
};

const REQUIRED_MANIFEST: &[&str] = &[
    "Name=\"2Techy.VibeKey\"",
    "Publisher=\"CN=F4DBB00B-0559-4739-9B8B-D952B4B5D2A3\"",
    "Id=\"VibeKey\"",
    "Executable=\"vibekey-windows.exe\"",
    "TaskId=\"VibeKeyStartup\"",
    "Enabled=\"false\"",
    "Name=\"runFullTrust\"",
];
const FORBIDDEN_MANIFEST: &[&str] = &[
    "internetClient",
    "internetClientServer",
    "privateNetworkClientServer",
    "runFullTrustAndAllowElevation",
    "windows.azure.backgroundTask",
    "localhost",
    "127.0.0.1",
    "github.com/2techy/vibe-key/releases/latest/download",
];
const REQUIRED_PAYLOAD: &[&str] = &[
    "vibekey-windows.exe",
    "resources.pri",
    "AppxManifest.xml",
    "Assets/Square44x44Logo.png",
    "Assets/Square150x150Logo.png",
    "Assets/StoreLogo.png",
];

pub(crate) fn audit_msix_payload(path: &Path, arch: Option<Architecture>) -> Result<()> {
    let (manifest, payload) = if path.is_dir() {
        (path.join("AppxManifest.xml"), Some(path))
    } else {
        (path.to_path_buf(), None)
    };
    let raw = fs::read_to_string(&manifest).map_err(|source| Error::Io {
        path: manifest.clone(),
        source,
    })?;
    audit_manifest(&raw, arch)?;
    if let Some(directory) = payload {
        let architecture = arch.ok_or_else(|| {
            Error::Release("--arch is required when auditing an unpacked MSIX payload".into())
        })?;
        audit_payload_files(directory, architecture)?;
    }
    Ok(())
}

pub(crate) fn audit_pe(path: &Path, arch: Architecture) -> Result<()> {
    let mut file = fs::File::open(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut header = [0_u8; 64];
    file.read_exact(&mut header).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if &header[..2] != b"MZ" {
        return Err(Error::Release(format!(
            "invalid DOS header in {}",
            path.display()
        )));
    }
    let offset = u32::from_le_bytes(
        header[0x3c..0x40]
            .try_into()
            .map_err(|_| Error::Release(format!("invalid PE offset in {}", path.display())))?,
    ) as u64;
    use std::io::{Seek, SeekFrom};
    file.seek(SeekFrom::Start(offset))
        .map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })?;
    let mut pe = [0_u8; 6];
    file.read_exact(&mut pe).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let machine = u16::from_le_bytes([pe[4], pe[5]]);
    let expected = match arch {
        Architecture::X64 => 0x8664,
        Architecture::Arm64 => 0xaa64,
    };
    if &pe[..4] == b"PE\0\0" && machine == expected {
        Ok(())
    } else {
        Err(Error::Release(format!(
            "PE architecture mismatch in {}: expected {}, found 0x{machine:04x}",
            path.display(),
            arch.name()
        )))
    }
}

fn audit_manifest(raw: &str, arch: Option<Architecture>) -> Result<()> {
    audit_required_declarations(raw)?;
    audit_forbidden_declarations(raw)?;
    audit_restricted_capabilities(raw)?;
    audit_manifest_architecture(raw, arch)
}

fn audit_required_declarations(raw: &str) -> Result<()> {
    let missing = REQUIRED_MANIFEST
        .iter()
        .find(|declaration| !raw.contains(**declaration));
    if let Some(required) = missing {
        return Err(Error::Release(format!(
            "MSIX manifest is missing required declaration: {required}"
        )));
    }
    Ok(())
}

fn audit_forbidden_declarations(raw: &str) -> Result<()> {
    let present = FORBIDDEN_MANIFEST
        .iter()
        .find(|declaration| raw.contains(**declaration));
    if let Some(forbidden) = present {
        return Err(Error::Release(format!(
            "MSIX manifest contains forbidden declaration: {forbidden}"
        )));
    }
    Ok(())
}

fn audit_restricted_capabilities(raw: &str) -> Result<()> {
    if raw.matches("<rescap:Capability").count() != 1 {
        return Err(Error::Release(
            "MSIX manifest must declare exactly one restricted capability".into(),
        ));
    }
    Ok(())
}

fn audit_manifest_architecture(raw: &str, arch: Option<Architecture>) -> Result<()> {
    let Some(arch) = arch else {
        return Ok(());
    };
    if raw.contains("ProcessorArchitecture=\"@@ARCH@@\"") {
        return Ok(());
    }
    let expected = format!("ProcessorArchitecture=\"{}\"", arch.name());
    if raw.contains(&expected) {
        Ok(())
    } else {
        Err(Error::Release(format!(
            "MSIX manifest does not target {}",
            arch.name()
        )))
    }
}

fn audit_payload_files(directory: &Path, arch: Architecture) -> Result<()> {
    for required in REQUIRED_PAYLOAD {
        let path = required
            .split('/')
            .fold(directory.to_path_buf(), |path, part| path.join(part));
        if !path.is_file() {
            return Err(Error::Release(format!(
                "MSIX payload is missing {required}"
            )));
        }
    }
    audit_pe(&directory.join("vibekey-windows.exe"), arch)?;
    let runtime = directory.join("Microsoft.WindowsAppRuntime.dll");
    if runtime.is_file() {
        audit_pe(&runtime, arch)?;
    }
    walk_payload(directory, directory)
}

fn walk_payload(root: &Path, directory: &Path) -> Result<()> {
    for entry in fs::read_dir(directory).map_err(|source| Error::Io {
        path: directory.to_path_buf(),
        source,
    })? {
        let entry = entry.map_err(|source| Error::Io {
            path: directory.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            walk_payload(root, &path)?;
        } else {
            audit_payload_name(root, &path)?;
        }
    }
    Ok(())
}

fn audit_payload_name(root: &Path, path: &Path) -> Result<()> {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let normalized = relative.to_string_lossy().replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    let file = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let forbidden = lower.split('/').any(|part| part == "updates")
        || file.contains("setup") && file.ends_with(".exe")
        || file.contains("updater")
        || matches!(
            file.as_str(),
            "update.json" | "minisign.key" | "update.json.minisig"
        )
        || [".minisig", ".part", ".pfx", ".key", ".pdb", ".cer", ".p12"]
            .iter()
            .any(|extension| file.ends_with(extension));
    if forbidden {
        Err(Error::Release(format!(
            "MSIX payload contains forbidden file: {normalized}"
        )))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_template_manifest_passes_policy_and_manifest_rejects_network_capabilities() {
        template_manifest_passes_policy();
        manifest_rejects_network_capabilities();
    }

    fn template_manifest_passes_policy() {
        let manifest = include_str!(
            "../../../platforms/windows/distribution/installer/msix/AppxManifest.xml.in"
        );
        audit_manifest(manifest, Some(Architecture::X64)).unwrap();
    }

    fn manifest_rejects_network_capabilities() {
        let manifest = include_str!(
            "../../../platforms/windows/distribution/installer/msix/AppxManifest.xml.in"
        )
        .replace(
            "</Capabilities>",
            "<Capability Name=\"internetClient\" /></Capabilities>",
        );
        assert!(audit_manifest(&manifest, Some(Architecture::X64)).is_err());
    }
}
