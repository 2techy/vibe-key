[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$Version,

    [Parameter(Mandatory = $true)]
    [ValidateSet('x64', 'arm64')]
    [string]$Arch,

    [Parameter(Mandatory = $true)]
    [string]$StageDir,

    [Parameter(Mandatory = $true)]
    [string]$OutputDir,

    [string]$IsccPath
)

$ErrorActionPreference = 'Stop'
$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..\..'))
$distributionRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$installerName = "VibeKey-$Version-windows-$Arch-Setup.exe"
$installerPath = Join-Path $OutputDir $installerName

if (-not (Test-Path -LiteralPath $StageDir -PathType Container)) {
    throw "Pre-staged release directory was not found: $StageDir"
}
if (Test-Path -LiteralPath $installerPath) {
    throw "Refusing to overwrite existing installer: $installerPath"
}

if ([string]::IsNullOrWhiteSpace($IsccPath)) {
    $candidates = @(
        (Join-Path $env:ProgramFiles 'Inno Setup 7\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 7\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe')
    )
    $IsccPath = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}
if ([string]::IsNullOrWhiteSpace($IsccPath) -or -not (Test-Path -LiteralPath $IsccPath)) {
    throw 'ISCC.exe was not found. Install Inno Setup or pass -IsccPath.'
}

& $IsccPath "/DAppVersion=$Version" "/DArch=$Arch" "/DRepoRoot=$repoRoot" "/DStageDir=$StageDir" "/DOutputDir=$OutputDir" (Join-Path $distributionRoot 'installer\vibekey.iss')
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $installerPath)) {
    throw 'Inno Setup compilation failed'
}

[PSCustomObject]@{
    Version = $Version
    Arch = $Arch
    Installer = $installerPath
}
