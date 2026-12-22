use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    artifact,
    cli::{Architecture, Distribution, PackageOptions},
    command::CommandSpec,
    error::{Error, Result},
    package_audit,
    workspace::Metadata,
};

const RUNTIME_EXTENSIONS: &[&str] = &["exe", "dll", "pri", "xaml"];
const EXCLUDED_FILES: &[&str] = &["Microsoft.WindowsAppRuntime.Bootstrap.dll"];
const EXCLUDED_DIRECTORIES: &[&str] = &["build", "deps", "examples", "incremental", ".fingerprint"];
const REQUIRED_STAGE_FILES: &[&str] = &[
    "vibekey-windows.exe",
    "Microsoft.WindowsAppRuntime.dll",
    "Microsoft.UI.Xaml.dll",
    "CoreMessagingXP.dll",
    "resources.pri",
    "assets/icons/logo.png",
];

struct PackagePlan {
    version: semver::Version,
    distribution: Distribution,
    arch: Architecture,
    release_dir: PathBuf,
    stage_dir: PathBuf,
    output_dir: PathBuf,
}

pub(crate) fn run(root: &Path, options: PackageOptions) -> Result<()> {
    let dry_run = options.dry_run;
    let plan = PackagePlan::new(root, options)?;
    validate_environment(&plan)?;
    reject_output_conflicts(&plan)?;
    if dry_run {
        println!(
            "Package plan is valid: {} {} {}",
            plan.version,
            plan.distribution.feature(),
            plan.arch.name()
        );
        return Ok(());
    }
    build(root, &plan)?;
    stage(root, &plan)?;
    invoke_native_packager(root, &plan)?;
    audit_outputs(root, &plan)?;
    Ok(())
}

fn reject_output_conflicts(plan: &PackagePlan) -> Result<()> {
    let outputs = match plan.distribution {
        Distribution::Standalone => vec![plan.standalone_path()],
        Distribution::Msix => {
            let base = plan.msix_base();
            ["msix", "msixupload"]
                .map(|extension| plan.output_dir.join(format!("{base}.{extension}")))
                .into_iter()
                .collect()
        }
    };
    if let Some(path) = outputs.into_iter().find(|path| path.exists()) {
        Err(Error::Release(format!(
            "refusing to overwrite existing package: {}",
            path.display()
        )))
    } else {
        Ok(())
    }
}

impl PackagePlan {
    fn new(root: &Path, options: PackageOptions) -> Result<Self> {
        let version = Metadata::load(root, false)?.windows_application_version()?;
        if let Some(expected) = &options.version
            && expected != &version
        {
            return Err(Error::Release(format!(
                "package version {expected} does not match Windows application version {version}"
            )));
        }
        let release_dir = root
            .join("target")
            .join(options.arch.target())
            .join("release");
        let output_dir = match options.distribution {
            Distribution::Standalone => root.join("dist"),
            Distribution::Msix => root.join("dist/msix"),
        };
        let stage_dir = output_dir.join(format!("stage-{}", options.arch.name()));
        Ok(Self {
            version,
            distribution: options.distribution,
            arch: options.arch,
            release_dir,
            stage_dir,
            output_dir,
        })
    }

    fn standalone_path(&self) -> PathBuf {
        self.output_dir.join(format!(
            "VibeKey-{}-windows-{}-Setup.exe",
            self.version,
            self.arch.name()
        ))
    }

    fn msix_base(&self) -> String {
        format!("VibeKey_{}.0_{}", self.version, self.arch.name())
    }
}

fn validate_environment(plan: &PackagePlan) -> Result<()> {
    let public_key_missing = env::var("VIBEKEY_UPDATE_PUBLIC_KEY")
        .map(|value| value.trim().is_empty())
        .unwrap_or(true);
    if plan.distribution == Distribution::Standalone && public_key_missing {
        return Err(Error::Release(
            "VIBEKEY_UPDATE_PUBLIC_KEY is required for standalone packaging".into(),
        ));
    }
    Ok(())
}

fn build(root: &Path, plan: &PackagePlan) -> Result<()> {
    CommandSpec::new("cargo")
        .args([
            "build",
            "-p",
            "vibekey-windows-app",
            "--release",
            "--target",
            plan.arch.target(),
            "--no-default-features",
            "--features",
            plan.distribution.feature(),
            "--locked",
        ])
        .run(root)
}

fn stage(root: &Path, plan: &PackagePlan) -> Result<()> {
    reset_stage(root, &plan.stage_dir)?;
    copy_file(
        &root.join("assets/icons/logo.png"),
        &plan.stage_dir.join("assets/icons/logo.png"),
    )?;
    for entry in read_dir(&plan.release_dir)? {
        let entry = entry.map_err(|source| Error::Io {
            path: plan.release_dir.clone(),
            source,
        })?;
        let path = entry.path();
        let name = entry.file_name();
        if path.is_file() && should_copy_runtime(&path) {
            copy_file(&path, &plan.stage_dir.join(name))?;
        } else if path.is_dir() && !EXCLUDED_DIRECTORIES.contains(&name.to_string_lossy().as_ref())
        {
            copy_tree(&path, &plan.stage_dir.join(name))?;
        }
    }
    copy_file(&root.join("README.md"), &plan.stage_dir.join("README.md"))?;
    copy_file(&root.join("LICENSE"), &plan.stage_dir.join("LICENSE"))?;
    for required in REQUIRED_STAGE_FILES {
        if !join_portable(&plan.stage_dir, required).is_file() {
            return Err(Error::Release(format!(
                "self-contained release output is missing {required}"
            )));
        }
    }
    Ok(())
}

fn invoke_native_packager(root: &Path, plan: &PackagePlan) -> Result<()> {
    let script = match plan.distribution {
        Distribution::Standalone => "platforms/windows/distribution/scripts/package-release.ps1",
        Distribution::Msix => "platforms/windows/distribution/scripts/package-msix.ps1",
    };
    let mut args = vec![
        OsString::from("-NoLogo"),
        OsString::from("-NoProfile"),
        OsString::from("-ExecutionPolicy"),
        OsString::from("Bypass"),
        OsString::from("-File"),
        root.join(script).into_os_string(),
        OsString::from("-Version"),
        OsString::from(plan.version.to_string()),
        OsString::from("-Arch"),
        OsString::from(plan.arch.name()),
        OsString::from("-StageDir"),
        plan.stage_dir.clone().into_os_string(),
        OsString::from("-OutputDir"),
        plan.output_dir.clone().into_os_string(),
    ];
    if plan.distribution == Distribution::Msix {
        let executable = env::current_exe().map_err(|source| Error::Io {
            path: PathBuf::from("current xtask executable"),
            source,
        })?;
        args.extend([OsString::from("-XtaskPath"), executable.into_os_string()]);
    }
    CommandSpec::new("powershell.exe").args(args).run(root)
}

fn audit_outputs(root: &Path, plan: &PackagePlan) -> Result<()> {
    package_audit::audit_pe(&plan.release_dir.join("vibekey-windows.exe"), plan.arch)?;
    match plan.distribution {
        Distribution::Standalone => {
            let path = plan.standalone_path();
            artifact::write_sidecar(&path)?;
            artifact::verify_sidecar(&path)?;
        }
        Distribution::Msix => {
            let base = plan.msix_base();
            for extension in ["msix", "msixupload"] {
                let path = plan.output_dir.join(format!("{base}.{extension}"));
                artifact::write_sidecar(&path)?;
            }
        }
    }
    println!(
        "Packaged {} {} in {}",
        plan.distribution.feature(),
        plan.arch.name(),
        plan.output_dir
            .strip_prefix(root)
            .unwrap_or(&plan.output_dir)
            .display()
    );
    Ok(())
}

fn reset_stage(root: &Path, stage: &Path) -> Result<()> {
    let dist = root.join("dist");
    if !stage.starts_with(&dist) || stage == dist {
        return Err(Error::Release(format!(
            "unsafe staging path outside dist: {}",
            stage.display()
        )));
    }
    if stage.exists() {
        fs::remove_dir_all(stage).map_err(|source| Error::Io {
            path: stage.to_path_buf(),
            source,
        })?;
    }
    fs::create_dir_all(stage).map_err(|source| Error::Io {
        path: stage.to_path_buf(),
        source,
    })
}

fn should_copy_runtime(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    RUNTIME_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
        && !EXCLUDED_FILES.contains(&name)
}

fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination).map_err(|source| Error::Io {
        path: destination.to_path_buf(),
        source,
    })?;
    for entry in read_dir(source)? {
        let entry = entry.map_err(|source_error| Error::Io {
            path: source.to_path_buf(),
            source: source_error,
        })?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target)?;
        } else if path.is_file() {
            copy_file(&path, &target)?;
        }
    }
    Ok(())
}

fn copy_file(source: &Path, destination: &Path) -> Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|source| Error::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    fs::copy(source, destination).map_err(|source_error| Error::Io {
        path: source.to_path_buf(),
        source: source_error,
    })?;
    Ok(())
}

fn read_dir(path: &Path) -> Result<fs::ReadDir> {
    fs::read_dir(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn join_portable(root: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(root.to_path_buf(), |path, part| path.join(part))
}
