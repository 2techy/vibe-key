use std::{env, path::Path, process::Command};

use crate::{
    command::CommandSpec,
    error::{Error, Result},
};

const REQUIRED_RUSTC: &str = "rustc 1.95.0 ";
const REQUIRED_TARGETS: [&str; 2] = ["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"];
const REQUIRED_TOOLS: [&str; 9] = [
    "just",
    "cargo-nextest",
    "cargo-deny",
    "cargo-machete",
    "typos",
    "lychee",
    "cargo-watch",
    "cargo-outdated",
    "cargo-llvm-cov",
];

pub(crate) fn run(root: &Path) -> Result<()> {
    let mut problems = Vec::new();
    check_rustc(root, &mut problems);
    check_targets(root, &mut problems);
    check_tools(&mut problems);
    check_native_packagers(&mut problems);

    if problems.is_empty() {
        println!("Development environment is ready.");
        Ok(())
    } else {
        Err(Error::Doctor {
            problems: problems.join("\n"),
        })
    }
}

fn check_rustc(root: &Path, problems: &mut Vec<String>) {
    match CommandSpec::new("rustc").arg("--version").output(root) {
        Ok(version) if version.starts_with(REQUIRED_RUSTC) => {}
        Ok(version) => problems.push(format!(
            "rustc 1.95.0 is required, found {}",
            version.trim()
        )),
        Err(error) => problems.push(error.to_string()),
    }
}

fn check_targets(root: &Path, problems: &mut Vec<String>) {
    match CommandSpec::new("rustup")
        .args(["target", "list", "--installed"])
        .output(root)
    {
        Ok(output) => {
            for target in REQUIRED_TARGETS {
                if !output.lines().any(|line| line.trim() == target) {
                    problems.push(format!("Rust target {target} is not installed"));
                }
            }
        }
        Err(error) => problems.push(error.to_string()),
    }
}

fn check_tools(problems: &mut Vec<String>) {
    for tool in REQUIRED_TOOLS {
        if !command_exists(tool) {
            problems.push(format!("{tool} is not installed or not on PATH"));
        }
    }
}

fn check_native_packagers(problems: &mut Vec<String>) {
    if !cfg!(windows) {
        return;
    }
    if !command_exists("ISCC.exe") && !known_inno_paths().iter().any(|path| path.is_file()) {
        problems.push("Inno Setup 6 or 7 (ISCC.exe) was not found".to_owned());
    }
    if !windows_sdk_contains("MakeAppx.exe") {
        problems.push("Windows SDK MakeAppx.exe was not found".to_owned());
    }
    if !windows_sdk_contains("SignTool.exe") {
        problems.push("Windows SDK SignTool.exe was not found".to_owned());
    }
    if !command_exists("cl.exe") && !command_exists("clang") {
        problems.push(
            "ARM64 C compiler was not found; run from a Visual Studio Developer shell or install clang"
                .to_owned(),
        );
    }
}

fn command_exists(command: &str) -> bool {
    let locator = if cfg!(windows) { "where.exe" } else { "which" };
    Command::new(locator)
        .arg(command)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn known_inno_paths() -> Vec<std::path::PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(env::var_os)
        .flat_map(|root| {
            ["Inno Setup 7", "Inno Setup 6"]
                .map(|directory| Path::new(&root).join(directory).join("ISCC.exe"))
        })
        .collect()
}

fn windows_sdk_contains(name: &str) -> bool {
    let Some(program_files) = env::var_os("ProgramFiles(x86)") else {
        return false;
    };
    let root = Path::new(&program_files).join("Windows Kits/10/bin");
    let Ok(versions) = std::fs::read_dir(root) else {
        return false;
    };
    versions.filter_map(std::result::Result::ok).any(|entry| {
        ["x64", "arm64"]
            .into_iter()
            .any(|arch| entry.path().join(arch).join(name).is_file())
    })
}
