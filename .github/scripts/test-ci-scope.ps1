$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/ci-scope.ps1"

function Assert-Scope {
    param(
        [Parameter(Mandatory)]
        [string] $Name,

        [Parameter(Mandatory)]
        [System.Collections.IDictionary] $Expected,

        [Parameter(Mandatory)]
        [System.Collections.IDictionary] $Actual
    )

    foreach ($key in @('portable_core', 'windows_x64', 'workflow_quality', 'release_metadata')) {
        if ($Actual[$key] -ne $Expected[$key]) {
            throw "$Name expected $key=$($Expected[$key]), got $($Actual[$key])"
        }
    }
}

$none = @{
    portable_core = $false
    windows_x64 = $false
    workflow_quality = $false
    release_metadata = $false
}

Assert-Scope -Name 'docs only' -Expected $none -Actual (
    Get-CiScope -EventName pull_request -Files @('README.md', 'docs/en/runtime.md')
)

Assert-Scope -Name 'portable crate' -Expected @{
    portable_core = $true
    windows_x64 = $true
    workflow_quality = $false
    release_metadata = $false
} -Actual (Get-CiScope -EventName pull_request -Files @('crates/composition/src/lib.rs'))

Assert-Scope -Name 'Windows only' -Expected @{
    portable_core = $false
    windows_x64 = $true
    workflow_quality = $false
    release_metadata = $false
} -Actual (Get-CiScope -EventName pull_request -Files @('platforms/windows/ui/src/app.rs'))

Assert-Scope -Name 'dependency metadata' -Expected @{
    portable_core = $true
    windows_x64 = $true
    workflow_quality = $false
    release_metadata = $false
} -Actual (Get-CiScope -EventName pull_request -Files @('Cargo.toml', 'Cargo.lock'))

Assert-Scope -Name 'test command configuration' -Expected @{
    portable_core = $true
    windows_x64 = $true
    workflow_quality = $false
    release_metadata = $false
} -Actual (Get-CiScope -EventName pull_request -Files @('justfile', '.config/nextest.toml'))

Assert-Scope -Name 'workflow and PowerShell' -Expected @{
    portable_core = $false
    windows_x64 = $true
    workflow_quality = $true
    release_metadata = $false
} -Actual (Get-CiScope -EventName pull_request -Files @('.github/workflows/ci.yml', 'platforms/windows/scripts/measure-windows-runtime.ps1'))

Assert-Scope -Name 'Release Please metadata' -Expected @{
    portable_core = $false
    windows_x64 = $false
    workflow_quality = $false
    release_metadata = $true
} -Actual (
    Get-CiScope `
        -EventName pull_request `
        -Files @('apps/vibekey-windows/Cargo.toml', 'Cargo.lock', 'CHANGELOG.md', '.github/release-please/windows-manifest.json') `
        -HeadRef 'release-please--branches--master--components--vibekey' `
        -HeadRepository 'owner/repo' `
        -Repository 'owner/repo'
)

Assert-Scope -Name 'invalid diff' -Expected @{
    portable_core = $true
    windows_x64 = $true
    workflow_quality = $true
    release_metadata = $false
} -Actual (Get-CiScope -EventName pull_request -Files @() -DiffValid $false)

Assert-Scope -Name 'unknown path' -Expected @{
    portable_core = $true
    windows_x64 = $true
    workflow_quality = $false
    release_metadata = $false
} -Actual (Get-CiScope -EventName pull_request -Files @('new-area/file.txt'))

Write-Output 'CI scope classification tests passed.'
