$ErrorActionPreference = 'Stop'
$files = @()
if ($env:GITHUB_EVENT_NAME -eq 'pull_request') {
    $files = @(git diff --name-only "$env:BASE_SHA...$env:HEAD_SHA")
    if ($LASTEXITCODE) { $files = @() }
}

$shared = 'Cargo\.(toml|lock)|rust-toolchain\.toml|rustfmt\.toml|clippy\.toml|\.cargo/|\.config/nextest\.toml|crates/|justfile$|\.github/actions/setup-rust/'
$portablePattern = "^($shared|tools/(update-signer|xtask)/)"
$windowsPattern = "^($shared|apps/|platforms/windows/|tools/|assets/|\.github/actions/workspace-check/)"
$workflowPattern = '^(\.github/(workflows|actions|scripts)/|.*\.ps1$)'
$nonBuildPattern = '^(docs/|LICENSE$|\.gitignore$|\.github/(dependabot\.yml$|release-please/)|(deny|lychee|typos)\.toml$|.*\.md$)'
$releasePattern = '^(\.github/release-please/windows-(manifest\.json|version\.txt)|CHANGELOG\.md|Cargo\.lock|apps/vibekey-windows/Cargo\.toml)$'
$releaseOnly = $files.Count -gt 0 -and $env:HEAD_REPOSITORY -eq $env:GITHUB_REPOSITORY -and
    $env:GITHUB_HEAD_REF -clike 'release-please--branches--master*' -and !($files -notmatch $releasePattern)

# A missing diff or unfamiliar path must not skip builds.
$unknown = $files -notmatch "$portablePattern|$windowsPattern|$workflowPattern|$nonBuildPattern"
$buildAll = $files.Count -eq 0 -or $unknown.Count -gt 0
$scope = @{
    portable_core = !$releaseOnly -and ($buildAll -or ($files -match $portablePattern))
    windows_x64 = !$releaseOnly -and ($buildAll -or ($files -match $windowsPattern))
    workflow_quality = $files.Count -eq 0 -or ($files -match $workflowPattern)
    release_metadata = $releaseOnly
}
foreach ($name in $scope.Keys) {
    "$name=$($scope[$name].ToString().ToLowerInvariant())" | Add-Content -LiteralPath $env:GITHUB_OUTPUT
}
