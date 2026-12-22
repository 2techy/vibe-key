use std::path::Path;

use crate::{
    command::CommandSpec,
    error::{Error, Result},
    workspace::Metadata,
};

#[derive(Clone, Copy)]
enum Boundary {
    Composition,
    Portable(&'static str),
    Input,
    UpdaterCore,
    Msix,
}

impl Boundary {
    fn package(self) -> &'static str {
        match self {
            Self::Composition => "vibekey-composition",
            Self::Portable(package) => package,
            Self::Input => "vibekey-input",
            Self::UpdaterCore => "vibekey-updater",
            Self::Msix => "vibekey-windows-app",
        }
    }

    fn dependency_tree(self, root: &Path) -> Result<String> {
        let options: &[&str] = match self {
            Self::Msix => &["--no-default-features", "--features", "msix-distribution"],
            // Target-gated dependencies must be checked even on another host OS.
            _ => &["--target", "all"],
        };
        CommandSpec::new("cargo")
            .args([
                "tree",
                "-p",
                self.package(),
                "--edges",
                "normal",
                "--prefix",
                "none",
                "--locked",
            ])
            .args(options)
            .output(root)
    }

    fn forbids(self, name: &str) -> bool {
        match self {
            Self::Composition => true,
            Self::Portable(_) => is_native_dependency(name),
            Self::Input => {
                is_native_dependency(name)
                    || INPUT_IO_CRATES.contains(&name)
                    || name.starts_with("sqlx-")
            }
            Self::UpdaterCore => {
                is_native_dependency(name) || UPDATER_CORE_FORBIDDEN.contains(&name)
            }
            Self::Msix => MSIX_FORBIDDEN.contains(&name),
        }
    }

    fn check(self, tree: &str) -> Result<()> {
        let violations = tree
            .lines()
            .filter_map(package_name)
            .skip(1)
            .filter(|name| self.forbids(name))
            .collect::<Vec<_>>();
        if violations.is_empty() {
            return Ok(());
        }
        let package = self.package();
        let violations = violations.join(", ");
        let message = match self {
            Self::Composition => {
                format!("{package} must remain standard-library-only; found {violations}")
            }
            _ => format!("{package} depends on forbidden crates: {violations}"),
        };
        Err(Error::Architecture { message })
    }
}

struct PackageLayout<'a> {
    package: &'a str,
    manifest: &'a str,
}

const WINDOWS_CRATES: &[&str] = &[
    "winapi",
    "winreg",
    "winresource",
    "windows",
    "windows-bindgen",
    "windows-collections",
    "windows-composition",
    "windows-core",
    "windows-future",
    "windows-implement",
    "windows-interface",
    "windows-link",
    "windows-numerics",
    "windows-reactor",
    "windows-reactor-setup",
    "windows-reference",
    "windows-result",
    "windows-strings",
    "windows-sys",
    "windows-targets",
    "windows-threading",
    "windows-time",
    "windows-window",
];
const MACOS_CRATES: &[&str] = &[
    "block",
    "block2",
    "cocoa",
    "cocoa-foundation",
    "core-foundation",
    "core-foundation-sys",
    "core-graphics",
    "core-graphics-types",
    "objc",
    "objc2",
];
const WINDOWS_RS_CRATES: &[&str] = &[
    "windows",
    "windows-collections",
    "windows-core",
    "windows-future",
    "windows-link",
    "windows-numerics",
    "windows-reactor",
    "windows-reactor-setup",
    "windows-reference",
    "windows-result",
    "windows-strings",
    "windows-threading",
    "windows-time",
    "windows-window",
];
const BOUNDARIES: &[Boundary] = &[
    Boundary::Composition,
    Boundary::Portable("vibekey-expansion"),
    Boundary::Input,
    Boundary::Portable("vibekey-ipc"),
    Boundary::Portable("vibekey-localization"),
    Boundary::Portable("vibekey-settings"),
    Boundary::UpdaterCore,
    Boundary::Msix,
];
const INPUT_IO_CRATES: &[&str] = &[
    "curl",
    "diesel",
    "directories",
    "directories-next",
    "dirs",
    "hyper",
    "redb",
    "reqwest",
    "rusqlite",
    "sled",
    "socket2",
    "sqlx",
    "ureq",
];
const UPDATER_CORE_FORBIDDEN: &[&str] = &["ureq", "minisign", "minisign-verify"];
const MSIX_FORBIDDEN: &[&str] = &["ureq", "minisign", "minisign-verify"];
const DOMAIN_LAYOUT: &[PackageLayout<'_>] = &[
    PackageLayout {
        package: "vibekey-composition",
        manifest: "crates/composition/Cargo.toml",
    },
    PackageLayout {
        package: "vibekey-expansion",
        manifest: "crates/expansion/Cargo.toml",
    },
    PackageLayout {
        package: "vibekey-ipc",
        manifest: "crates/ipc/Cargo.toml",
    },
    PackageLayout {
        package: "vibekey-localization",
        manifest: "crates/localization/Cargo.toml",
    },
    PackageLayout {
        package: "vibekey-input",
        manifest: "crates/input/Cargo.toml",
    },
    PackageLayout {
        package: "vibekey-settings",
        manifest: "crates/settings/Cargo.toml",
    },
    PackageLayout {
        package: "vibekey-updater",
        manifest: "crates/updater/Cargo.toml",
    },
];
const WINDOWS_LAYOUT: &[PackageLayout<'_>] = &[
    PackageLayout {
        package: "vibekey-windows-runtime",
        manifest: "platforms/windows/runtime/Cargo.toml",
    },
    PackageLayout {
        package: "vibekey-windows-ui",
        manifest: "platforms/windows/ui/Cargo.toml",
    },
];

pub(crate) fn run(root: &Path) -> Result<()> {
    crate::workspace::verify_release_versions(root)?;
    check_package_layout(root)?;
    for &boundary in BOUNDARIES {
        boundary.check(&boundary.dependency_tree(root)?)?;
    }
    check_windows_rs(root)?;
    println!("Architecture boundaries are valid.");
    Ok(())
}

fn is_native_dependency(name: &str) -> bool {
    WINDOWS_CRATES.contains(&name)
        || MACOS_CRATES.contains(&name)
        || ["objc2-", "vibekey-windows-", "vibekey-macos-"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

fn check_package_layout(root: &Path) -> Result<()> {
    let metadata = Metadata::load(root, false)?;
    DOMAIN_LAYOUT
        .iter()
        .chain(WINDOWS_LAYOUT)
        .try_for_each(|layout| verify_package_layout(&metadata, layout))
}

fn verify_package_layout(metadata: &Metadata, layout: &PackageLayout<'_>) -> Result<()> {
    let package = metadata
        .packages
        .iter()
        .find(|package| package.name == layout.package)
        .ok_or_else(|| Error::Architecture {
            message: format!("{} is missing from workspace metadata", layout.package),
        })?;
    let expected = Path::new(layout.manifest);
    if package.manifest_path.ends_with(expected) {
        Ok(())
    } else {
        Err(Error::Architecture {
            message: format!(
                "{} must be located at {}; found {}",
                layout.package,
                expected.display(),
                package.manifest_path.display()
            ),
        })
    }
}

fn package_name(line: &str) -> Option<&str> {
    let (name, version) = line.trim().split_once(' ')?;
    version.starts_with('v').then_some(name)
}

fn check_windows_rs(root: &Path) -> Result<()> {
    let metadata = Metadata::load(root, true)?;
    for name in WINDOWS_RS_CRATES {
        check_windows_package(&metadata, name)?;
    }
    Ok(())
}

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

// Older windows-sys releases also use the crates.io windows-link 0.2 shim.
fn is_legacy_link_shim(package: &crate::workspace::Package) -> bool {
    package.name == "windows-link"
        && package.version.starts_with("0.2.")
        && package.source.as_deref() == Some(CRATES_IO)
}

fn check_windows_package(metadata: &Metadata, name: &str) -> Result<()> {
    const VERSION: &str = "0.101.0";
    let mut found = false;
    for package in metadata
        .packages
        .iter()
        .filter(|package| package.name == name)
        .filter(|package| !is_legacy_link_shim(package))
    {
        let source = package.source.as_deref().unwrap_or("local path");
        if found {
            return Err(Error::Architecture {
                message: format!("duplicate Windows package: {name}"),
            });
        }
        if (package.version.as_str(), source) != (VERSION, CRATES_IO) {
            return Err(Error::Architecture {
                message: format!(
                    "expected a single {name} {VERSION} from crates.io, found {name} {} from {source}",
                    package.version
                ),
            });
        }
        found = true;
    }
    if !found {
        return Err(Error::Architecture {
            message: format!("missing {name} {VERSION} from crates.io"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Package;

    #[test]
    fn portable_boundary_rejects_native_bindings_and_keeps_io_rules_package_specific() {
        for (boundary, dependency, expected_violation) in [
            (Boundary::Input, "windows-sys", true),
            (
                Boundary::Portable("vibekey-settings"),
                "core-foundation-sys",
                true,
            ),
            (
                Boundary::Portable("vibekey-expansion"),
                "objc2-app-kit",
                true,
            ),
            (
                Boundary::Portable("vibekey-ipc"),
                "vibekey-macos-runtime",
                true,
            ),
            (Boundary::Input, "ureq", true),
            (Boundary::Input, "sqlx-sqlite", true),
            (Boundary::Input, "directories-next", true),
            (Boundary::Input, "serde_yaml", false),
            (Boundary::Input, "vibekey-settings", false),
            (Boundary::Input, "serde_json", false),
            (
                Boundary::Portable("vibekey-settings"),
                "directories-next",
                false,
            ),
            (Boundary::UpdaterCore, "minisign-verify", true),
        ] {
            let package = boundary.package();
            let tree = format!("{package} v1.0.0\n{dependency} v1.0.0");
            let result = boundary.check(&tree);
            if expected_violation {
                let error = result.unwrap_err().to_string();
                assert!(
                    error.contains(package) && error.contains(dependency),
                    "{error}"
                );
            } else {
                assert!(result.is_ok(), "{package} must permit {dependency}");
            }
        }
    }

    #[test]
    fn msix_allows_updater_contracts_without_linking_http_or_signing_crates() {
        let contracts = "vibekey-windows-app v1.0.0\nvibekey-updater v1.0.0";
        assert!(Boundary::Msix.check(contracts).is_ok());
        for dependency in ["ureq", "minisign", "minisign-verify"] {
            let tree = format!("{contracts}\n{dependency} v1.0.0");
            let error = Boundary::Msix.check(&tree).unwrap_err().to_string();
            assert!(error.ends_with(dependency), "{error}");
        }
    }

    #[test]
    fn windows_release_requires_registry_origin_and_allows_only_the_legacy_link_shim() {
        let link = Package {
            name: "windows-link".into(),
            version: "0.101.0".into(),
            source: Some("registry+https://github.com/rust-lang/crates.io-index".into()),
            license: None,
            manifest_path: Default::default(),
        };
        let shim = Package {
            version: "0.2.1".into(),
            ..link.clone()
        };
        let local = Package {
            source: None,
            ..link.clone()
        };
        let stale = Package {
            version: "0.100.0".into(),
            ..link.clone()
        };
        for (case, packages, accepted) in [
            ("legacy shim", vec![shim.clone(), link.clone()], true),
            ("shim alone", vec![shim], false),
            ("local replacement", vec![local], false),
            ("mixed releases", vec![link.clone(), stale], false),
            ("duplicate", vec![link.clone(), link], false),
        ] {
            let metadata = Metadata {
                packages,
                target_directory: "target".into(),
                build_directory: "target".into(),
            };
            let result = check_windows_package(&metadata, "windows-link");
            assert_eq!(result.is_ok(), accepted, "{case}");
        }
    }

    #[test]
    fn cases_extracts_cargo_tree_package_names_and_layout_contract_covers_unique_packages() {
        extracts_cargo_tree_package_names();
        layout_contract_covers_unique_packages();
    }

    fn extracts_cargo_tree_package_names() {
        assert_eq!(package_name("windows-core v0.101.0"), Some("windows-core"));
        assert_eq!(
            package_name("vibekey-input v1.5.0 (*)"),
            Some("vibekey-input")
        );
        assert_eq!(package_name("[build-dependencies]"), None);
    }

    fn layout_contract_covers_unique_packages() {
        let packages = DOMAIN_LAYOUT
            .iter()
            .chain(WINDOWS_LAYOUT)
            .map(|layout| layout.package)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(packages.len(), DOMAIN_LAYOUT.len() + WINDOWS_LAYOUT.len());
    }
}
