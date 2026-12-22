set shell := ["bash", "-c"]
set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"]

# ------------------------------------------------------------------------------
# GENERAL & HELP
# ------------------------------------------------------------------------------

# List available recipes
default:
    @just help

help:
    @just --list

# ------------------------------------------------------------------------------
# DEVELOPMENT
# ------------------------------------------------------------------------------

# Install CLI development tools via cargo-binstall and Rust cross-compilation targets
install:
    @echo "Installing development tools and cross-compilation targets..."
    rustup toolchain install 1.95.0 --profile minimal --component clippy --component rustfmt --target x86_64-pc-windows-msvc --target aarch64-pc-windows-msvc
    cargo install cargo-binstall --version 1.21.1 --locked
    cargo binstall -y cargo-watch@8.5.3 cargo-nextest@0.9.140 cargo-deny@0.20.2 cargo-outdated@0.19.0 cargo-llvm-cov@0.8.7 cargo-machete@0.9.2 typos-cli@1.48.0 lychee@0.24.2

# Verify the pinned Rust toolchain and native/package development tools.
doctor:
    cargo xtask doctor

# Enforce domain/platform and standalone/MSIX dependency boundaries.
architecture-check:
    cargo xtask architecture-check

# Stop VibeKey executables launched from this workspace's target directory.
# Required because WinUI memory-maps resources.pri while running.
_stop-dev-app:
    @$targetRoot = [IO.Path]::GetFullPath('{{justfile_directory()}}\target\'); Get-Process vibekey-windows -ErrorAction Ignore | Where-Object { $_.Path -and $_.Path.StartsWith($targetRoot, [StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force; exit 0

# Run the unified app with optional arguments
run *args: _stop-dev-app
    cargo run -p vibekey-windows-app {{args}}

# Run tray/runtime mode through the unified app
run-runtime: _stop-dev-app
    cargo run -p vibekey-windows-app -- --runtime

# Hot-reload development (requires cargo-watch)
watch: _stop-dev-app
    cargo watch -x run

# Fast check for errors during development
check:
    cargo xtask check

# Check domain contracts, Windows runtime, and app path
check-runtime:
    cargo check -p vibekey-composition -p vibekey-settings -p vibekey-ipc -p vibekey-input -p vibekey-updater -p vibekey-windows-runtime -p vibekey-windows-app

# Cross-check ARM64 compilation and clippy locally (standalone + msix)
cross-check-arm64:
    cargo xtask check --arm64

# Strict linting for both distribution channels and formatting
lint:
    cargo xtask lint

# Auto-fix formatting and clippy suggestions
fix:
    cargo xtask format
    cargo clippy --workspace --fix --allow-dirty --allow-staged

# Local equivalent of pull-request quality gates.
ci-fast:
    cargo xtask verify --profile fast

# Full local verification before a release candidate.
ci-full:
    cargo xtask verify --profile full

# ------------------------------------------------------------------------------
# TESTING & COVERAGE
# ------------------------------------------------------------------------------

# Run ordinary unit and integration tests; benchmarks have a separate recipe.
test args='--workspace':
    cargo nextest run {{args}}

# Run library and binary unit/component tests only.
test-unit args='--workspace':
    cargo nextest run {{args}} -E "kind(lib) | kind(bin)"

# Run public integration-test targets only.
test-integration args='--workspace':
    cargo nextest run {{args}} -E "kind(test)"

# Run performance benchmarks explicitly, outside the correctness suite.
bench *args:
    cargo bench -p vibekey-composition --bench composition -- {{args}}

alias bench-runtime := bench-input

bench-input *args:
    cargo bench -p vibekey-input --bench typing -- {{args}}

# Exercise encrypted key generation and release-signing smoke test explicitly
test-signing:
    cargo test -p vibekey-update-signer -- --ignored

# Generate and open HTML coverage report
cov:
    cargo llvm-cov --workspace --no-default-features --features standalone-distribution --open

# Run coverage and show summary in terminal
cov-summary:
    cargo llvm-cov --workspace --no-default-features --features standalone-distribution

# ------------------------------------------------------------------------------
# BUILDING & PACKAGING
# ------------------------------------------------------------------------------

# Public key embedded in local standalone builds.
export VIBEKEY_UPDATE_PUBLIC_KEY := env("VIBEKEY_UPDATE_PUBLIC_KEY", "RWRdwkp1QzvVNaGpkWi3JgMoQzt5LQI+Xf7l0PL4xvRJ6Yz8/niiJ4ZT")

# Build production release binary for the specified architecture
release arch='x64': _stop-dev-app
    cargo build -p vibekey-windows-app --release --target {{if arch == "arm64" { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }}} --no-default-features --features standalone-distribution --locked
    @echo "Built release executable for {{arch}}"

# Build the self-contained Inno Setup installer
package version arch='x64': _stop-dev-app
    cargo xtask package --distribution standalone --arch {{arch}} --version {{version}}

# Build unsigned MSIX and MSIXUPLOAD artifacts for Partner Center
package-msix version arch='x64': _stop-dev-app
    cargo xtask package --distribution msix --arch {{arch}} --version {{version}}

# Exercise an MSIX package with an ephemeral certificate from an elevated shell
test-msix version arch='x64': (package-msix version arch)
    platforms/windows/distribution/scripts/test-msix.ps1 -Version {{version}} -Arch {{arch}}

# Ephemeral sign, install, and keep a local MSIX for manual testing (elevated shell)
sideload-msix version arch='x64': (package-msix version arch)
    platforms/windows/distribution/scripts/test-msix.ps1 -Version {{version}} -Arch {{arch}} -Keep

# Audit PE architecture of a compiled binary (.exe or .dll)
audit-pe path arch='arm64':
    cargo xtask audit-package {{path}} --arch {{arch}}

# ------------------------------------------------------------------------------
# SECURITY & MAINTENANCE
# ------------------------------------------------------------------------------

# Run security and dependency-source checks
safety:
    cargo deny check advisories bans licenses sources

# Check for dependencies declared but not used by a package.
deps:
    cargo-machete apps crates platforms tools

# Check spelling in source, documentation, configuration, and scripts.
spelling:
    typos

# Check links in user and developer documentation.
links:
    lychee --config lychee.toml README.md "docs/**/*.md"

# Audit dependencies for security vulnerabilities
audit:
    cargo deny check advisories

# Check for banned dependencies
bans:
    cargo deny check bans

# Check for outdated dependencies
outdated:
    cargo outdated -R

# Update dependencies
update:
    cargo update

# Windows cannot remove the running xtask executable, so build it separately.
prune_command := if os() == "windows" {
    "cargo run --package xtask --target-dir .cargo/xtask-target --config \"build.build-dir='.cargo/xtask-target'\" --"
} else {
    "cargo xtask"
}

# Prune an oversized Cargo target directory. Pass --dry-run to preview.
prune option='':
    @{{prune_command}} prune {{if option == "--dry-run" { "--dry-run" } else if option == "" { "" } else { error("Usage: just prune [--dry-run]") }}}

# Clean cargo build artifacts and distribution output
clean:
    cargo clean
    @if (Test-Path dist) { Remove-Item -Recurse -Force dist }
    @echo "Cleaned target and dist directories."
