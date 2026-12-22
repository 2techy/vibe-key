function Get-CiScope {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]
        [string] $EventName,

        [string[]] $Files = @(),

        [bool] $DiffValid = $true,

        [string] $HeadRef = '',

        [string] $HeadRepository = '',

        [string] $Repository = ''
    )

    $fullScope = [ordered]@{
        portable_core = $true
        windows_x64 = $true
        workflow_quality = $true
        release_metadata = $false
    }

    if ($EventName -ne 'pull_request') {
        return $fullScope
    }

    if (-not $DiffValid -or $Files.Count -eq 0) {
        return $fullScope
    }

    $releaseMetadataPattern = '^(\.github/release-please/windows-(manifest\.json|version\.txt)|CHANGELOG\.md|Cargo\.lock|apps/vibekey-windows/Cargo\.toml)$'
    $ownedReleaseBranch =
        $HeadRepository -eq $Repository -and
        $HeadRef.StartsWith('release-please--branches--master', [StringComparison]::Ordinal)
    $releaseMetadataOnly =
        $ownedReleaseBranch -and
        @($Files | Where-Object { $_ -notmatch $releaseMetadataPattern }).Count -eq 0

    if ($releaseMetadataOnly) {
        return [ordered]@{
            portable_core = $false
            windows_x64 = $false
            workflow_quality = $false
            release_metadata = $true
        }
    }

    $portablePattern = '^(Cargo\.(toml|lock)|rust-toolchain\.toml|rustfmt\.toml|clippy\.toml|\.cargo/|\.config/nextest\.toml|crates/|tools/(update-signer|xtask)/|justfile$|\.github/actions/setup-rust/)'
    $windowsPattern = '^(Cargo\.(toml|lock)|rust-toolchain\.toml|rustfmt\.toml|clippy\.toml|\.cargo/|\.config/nextest\.toml|apps/|crates/|platforms/windows/|tools/|assets/|justfile$|\.github/actions/(setup-rust|workspace-check)/)'
    $workflowPattern = '^(\.github/(workflows/|actions/|scripts/)|.*\.ps1$)'
    $nonBuildPattern = '^(README\.md$|docs/|CHANGELOG\.md$|LICENSE$|\.gitignore$|\.github/(dependabot\.yml$|release-please/)|deny\.toml$|lychee\.toml$|typos\.toml$|clippy\.toml$|rustfmt\.toml$|.*\.md$)'

    $portable = @($Files | Where-Object { $_ -match $portablePattern }).Count -gt 0
    $windows = @($Files | Where-Object { $_ -match $windowsPattern }).Count -gt 0
    $workflow = @($Files | Where-Object { $_ -match $workflowPattern }).Count -gt 0
    $unknown = @(
        $Files | Where-Object {
            $_ -notmatch $portablePattern -and
            $_ -notmatch $windowsPattern -and
            $_ -notmatch $workflowPattern -and
            $_ -notmatch $nonBuildPattern
        }
    ).Count -gt 0

    if ($unknown) {
        $portable = $true
        $windows = $true
    }

    return [ordered]@{
        portable_core = $portable
        windows_x64 = $windows
        workflow_quality = $workflow
        release_metadata = $false
    }
}
