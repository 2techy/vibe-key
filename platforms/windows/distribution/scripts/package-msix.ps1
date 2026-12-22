[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$Version,

    [ValidateSet('x64', 'arm64')]
    [string]$Arch = 'x64',

    [Parameter(Mandatory = $true)]
    [string]$StageDir,

    [Parameter(Mandatory = $true)]
    [string]$OutputDir,

    [Parameter(Mandatory = $true)]
    [string]$XtaskPath,

    [string]$MakeAppxPath
)

$ErrorActionPreference = 'Stop'
$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..\..'))
$distributionRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$msixDir = [IO.Path]::GetFullPath($OutputDir)
$stageDir = [IO.Path]::GetFullPath($StageDir)
$msixVersion = "$Version.0"
$baseName = "VibeKey_${msixVersion}_${Arch}"
$msixPath = Join-Path $msixDir "$baseName.msix"
$uploadPath = Join-Path $msixDir "$baseName.msixupload"

if (-not (Test-Path -LiteralPath $stageDir -PathType Container)) {
    throw "Pre-staged release directory was not found: $stageDir"
}
foreach ($path in @($msixPath, $uploadPath)) {
    if (Test-Path -LiteralPath $path) {
        throw "Refusing to overwrite existing MSIX artifact: $path"
    }
}

$manifestTemplate = Get-Content -Raw (Join-Path $distributionRoot 'installer\msix\AppxManifest.xml.in')
$manifest = $manifestTemplate.Replace('@@VERSION@@', $msixVersion).Replace('@@ARCH@@', $Arch)
$manifestPath = Join-Path $stageDir 'AppxManifest.xml'
$manifest | Set-Content -Encoding utf8 $manifestPath
& $XtaskPath audit-package $manifestPath --arch $Arch
if ($LASTEXITCODE -ne 0) {
    throw 'Generated MSIX manifest failed policy audit'
}

Add-Type -AssemblyName System.Drawing
$sourceLogo = Join-Path $repoRoot 'assets\icons\logo.png'
$assetsDir = Join-Path $stageDir 'Assets'
New-Item -ItemType Directory -Force -Path $assetsDir | Out-Null

function New-MsixLogo {
    param(
        [Parameter(Mandatory = $true)] [string]$Destination,
        [Parameter(Mandatory = $true)] [int]$Width,
        [Parameter(Mandatory = $true)] [int]$Height
    )

    $source = [System.Drawing.Image]::FromFile($sourceLogo)
    try {
        $bitmap = New-Object System.Drawing.Bitmap($Width, $Height, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try {
            $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
            try {
                $graphics.Clear([System.Drawing.Color]::Transparent)
                $graphics.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceOver
                $graphics.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
                $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
                $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
                $contentWidth = [Math]::Max(1, [int][Math]::Round($Width * 0.80))
                $contentHeight = [Math]::Max(1, [int][Math]::Round($Height * 0.80))
                $left = [int](($Width - $contentWidth) / 2)
                $top = [int](($Height - $contentHeight) / 2)
                $graphics.DrawImage($source, $left, $top, $contentWidth, $contentHeight)
            }
            finally {
                $graphics.Dispose()
            }
            $bitmap.Save($Destination, [System.Drawing.Imaging.ImageFormat]::Png)
        }
        finally {
            $bitmap.Dispose()
        }
    }
    finally {
        $source.Dispose()
    }
}

$assets = @(
    @{ Name = 'Square44x44Logo.png'; Width = 44; Height = 44 },
    @{ Name = 'Square44x44Logo.scale-200.png'; Width = 88; Height = 88 },
    @{ Name = 'Square44x44Logo.scale-400.png'; Width = 176; Height = 176 },
    @{ Name = 'Square150x150Logo.png'; Width = 150; Height = 150 },
    @{ Name = 'Square150x150Logo.scale-200.png'; Width = 300; Height = 300 },
    @{ Name = 'Square150x150Logo.scale-400.png'; Width = 600; Height = 600 },
    @{ Name = 'StoreLogo.png'; Width = 50; Height = 50 },
    @{ Name = 'StoreLogo.scale-200.png'; Width = 100; Height = 100 },
    @{ Name = 'StoreLogo.scale-400.png'; Width = 200; Height = 200 }
)
foreach ($asset in $assets) {
    New-MsixLogo -Destination (Join-Path $assetsDir $asset.Name) -Width $asset.Width -Height $asset.Height
}

if ([string]::IsNullOrWhiteSpace($MakeAppxPath)) {
    $sdkBin = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $sdkArchDir = if ([Environment]::Is64BitOperatingSystem -and $env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
    $MakeAppxPath = Get-ChildItem -LiteralPath $sdkBin -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
        Sort-Object { [Version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "$sdkArchDir\makeappx.exe" } |
        Where-Object { Test-Path -LiteralPath $_ } |
        Select-Object -First 1
}
if ([string]::IsNullOrWhiteSpace($MakeAppxPath) -or -not (Test-Path -LiteralPath $MakeAppxPath)) {
    throw 'MakeAppx.exe was not found. Install the Windows SDK or pass -MakeAppxPath.'
}

& $MakeAppxPath pack /o /d $stageDir /p $msixPath
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $msixPath)) {
    throw 'MakeAppx failed to create the MSIX package'
}

$auditUnpack = Join-Path $msixDir "audit-unpacked-$Arch"
if (Test-Path -LiteralPath $auditUnpack) {
    Remove-Item -LiteralPath $auditUnpack -Recurse -Force
}
& $MakeAppxPath unpack /o /p $msixPath /d $auditUnpack
if ($LASTEXITCODE -ne 0) {
    throw 'MakeAppx failed to unpack the MSIX package for audit'
}
& $XtaskPath audit-package $auditUnpack --arch $Arch
if ($LASTEXITCODE -ne 0) {
    throw 'Unpacked MSIX payload failed policy audit'
}
Remove-Item -LiteralPath $auditUnpack -Recurse -Force

$uploadZip = Join-Path $msixDir "$baseName.zip"
if (Test-Path -LiteralPath $uploadZip) {
    Remove-Item -LiteralPath $uploadZip -Force
}
Compress-Archive -LiteralPath $msixPath -DestinationPath $uploadZip -CompressionLevel Optimal
Move-Item -LiteralPath $uploadZip -Destination $uploadPath

[PSCustomObject]@{
    Version = $Version
    Arch = $Arch
    MsixVersion = $msixVersion
    Package = $msixPath
    Upload = $uploadPath
    PackageFamilyName = '2Techy.VibeKey_a7fp6zbsh6rnj'
    StoreId = '9PJ4SGJ4SW4R'
}
