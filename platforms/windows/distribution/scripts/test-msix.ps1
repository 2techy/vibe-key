[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$Version,

    [ValidateSet('x64', 'arm64')]
    [string]$Arch = 'x64',

    [string]$SignToolPath,

    # Keep the sideloaded package and temporary trust certificates for manual testing.
    [switch]$Keep
)

$ErrorActionPreference = 'Stop'
$isAdministrator = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)
if (-not $isAdministrator) {
    throw 'MSIX smoke testing requires an elevated terminal so the temporary certificate can be trusted in LocalMachine. No certificate or package was changed.'
}

function Add-TestCertificateToStore {
    param(
        [Parameter(Mandatory = $true)]
        [Security.Cryptography.X509Certificates.X509Certificate2]$Certificate,
        [Parameter(Mandatory = $true)]
        [Security.Cryptography.X509Certificates.StoreName]$Name,
        [Parameter(Mandatory = $true)]
        [Security.Cryptography.X509Certificates.StoreLocation]$Location
    )

    $store = [Security.Cryptography.X509Certificates.X509Store]::new($Name, $Location)
    try {
        $store.Open([Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite)
        $store.Add($Certificate)
    }
    finally {
        $store.Dispose()
    }
}

function Remove-TestCertificateFromStore {
    param(
        [Parameter(Mandatory = $true)] [string]$Thumbprint,
        [Parameter(Mandatory = $true)] [Security.Cryptography.X509Certificates.StoreName]$Name,
        [Parameter(Mandatory = $true)] [Security.Cryptography.X509Certificates.StoreLocation]$Location
    )

    $store = [Security.Cryptography.X509Certificates.X509Store]::new($Name, $Location)
    try {
        $store.Open([Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite)
        $matches = $store.Certificates.Find(
            [Security.Cryptography.X509Certificates.X509FindType]::FindByThumbprint,
            $Thumbprint,
            $false
        )
        foreach ($match in $matches) {
            $store.Remove($match)
        }
    }
    finally {
        $store.Dispose()
    }
}

$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..\..'))
$msixDir = Join-Path $repoRoot 'dist\msix'
$msixVersion = "$Version.0"
$sourcePackage = Join-Path $msixDir "VibeKey_${msixVersion}_${Arch}.msix"
$testDir = Join-Path $msixDir 'test'
$testPackage = Join-Path $testDir "VibeKey_${msixVersion}_${Arch}.test.msix"
$publisher = 'CN=F4DBB00B-0559-4739-9B8B-D952B4B5D2A3'
$packageName = '2Techy.VibeKey'

if (-not (Test-Path -LiteralPath $sourcePackage)) {
    throw "MSIX package was not found: $sourcePackage"
}
if (Get-AppxPackage -Name $packageName -ErrorAction SilentlyContinue) {
    throw 'VibeKey is already installed as an MSIX package. Refusing to replace or remove an existing user installation.'
}

if ([string]::IsNullOrWhiteSpace($SignToolPath)) {
    $sdkBin = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $sdkArchDir = if ([Environment]::Is64BitOperatingSystem -and $env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
    $SignToolPath = Get-ChildItem -LiteralPath $sdkBin -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
        Sort-Object { [Version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "$sdkArchDir\signtool.exe" } |
        Where-Object { Test-Path -LiteralPath $_ } |
        Select-Object -First 1
}
if ([string]::IsNullOrWhiteSpace($SignToolPath) -or -not (Test-Path -LiteralPath $SignToolPath)) {
    throw 'SignTool.exe was not found. Install the Windows SDK or pass -SignToolPath.'
}

New-Item -ItemType Directory -Force -Path $testDir | Out-Null
Copy-Item -LiteralPath $sourcePackage -Destination $testPackage -Force
$certificate = $null
$certificateThumbprint = $null
$privateKey = $null
$rsa = $null
$installedPackage = $null
try {
    $rsa = [Security.Cryptography.RSA]::Create(2048)
    $request = [Security.Cryptography.X509Certificates.CertificateRequest]::new(
        $publisher,
        $rsa,
        [Security.Cryptography.HashAlgorithmName]::SHA256,
        [Security.Cryptography.RSASignaturePadding]::Pkcs1
    )
    $request.CertificateExtensions.Add(
        [Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($false, $false, 0, $true)
    )
    $request.CertificateExtensions.Add(
        [Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new(
            [Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature,
            $true
        )
    )
    $codeSigningOids = [Security.Cryptography.OidCollection]::new()
    [void]$codeSigningOids.Add([Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.3'))
    $request.CertificateExtensions.Add(
        [Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new($codeSigningOids, $true)
    )
    $generatedCertificate = $request.CreateSelfSigned(
        [DateTimeOffset]::Now.AddMinutes(-5),
        [DateTimeOffset]::Now.AddDays(7)
    )
    try {
        $storageFlags = [Security.Cryptography.X509Certificates.X509KeyStorageFlags]::PersistKeySet `
            -bor [Security.Cryptography.X509Certificates.X509KeyStorageFlags]::UserKeySet `
            -bor [Security.Cryptography.X509Certificates.X509KeyStorageFlags]::Exportable
        $certificate = [Security.Cryptography.X509Certificates.X509Certificate2]::new(
            $generatedCertificate.Export([Security.Cryptography.X509Certificates.X509ContentType]::Pfx),
            [string]::Empty,
            $storageFlags
        )
    }
    finally {
        $generatedCertificate.Dispose()
    }
    $certificate.FriendlyName = 'VibeKey MSIX temporary test certificate'
    $certificateThumbprint = $certificate.Thumbprint
    Add-TestCertificateToStore -Certificate $certificate -Name My -Location CurrentUser

    $cerPath = Join-Path $testDir 'VibeKey-MSIX-Test.cer'
    $publicBytes = $certificate.Export([Security.Cryptography.X509Certificates.X509ContentType]::Cert)
    [IO.File]::WriteAllBytes($cerPath, $publicBytes)
    $publicCertificate = [Security.Cryptography.X509Certificates.X509Certificate2]::new($publicBytes)
    try {
        Add-TestCertificateToStore -Certificate $publicCertificate -Name TrustedPeople -Location LocalMachine
        Add-TestCertificateToStore -Certificate $publicCertificate -Name Root -Location LocalMachine
    }
    finally {
        $publicCertificate.Dispose()
    }

    & $SignToolPath sign /fd SHA256 /sha1 $certificateThumbprint $testPackage
    if ($LASTEXITCODE -ne 0) {
        throw 'SignTool failed to sign the test package'
    }
    & $SignToolPath verify /pa /v $testPackage
    if ($LASTEXITCODE -ne 0) {
        throw 'SignTool failed to verify the test package'
    }

    Add-AppxPackage -Path $testPackage
    $installedPackage = Get-AppxPackage -Name $packageName -ErrorAction Stop
    $installedExe = Join-Path $installedPackage.InstallLocation 'vibekey-windows.exe'
    $previousMigrationSetting = $env:VIBEKEY_SKIP_MSIX_MIGRATION
    $env:VIBEKEY_SKIP_MSIX_MIGRATION = '1'
    try {
        Start-Process -FilePath $installedExe
    }
    finally {
        if ($null -eq $previousMigrationSetting) {
            Remove-Item Env:VIBEKEY_SKIP_MSIX_MIGRATION -ErrorAction SilentlyContinue
        }
        else {
            $env:VIBEKEY_SKIP_MSIX_MIGRATION = $previousMigrationSetting
        }
    }
    Start-Sleep -Seconds 3
    $running = Get-Process vibekey-windows -ErrorAction SilentlyContinue | Where-Object {
        $_.Path -and ($_.Path.IndexOf("WindowsApps\$($installedPackage.Name)_", [StringComparison]::OrdinalIgnoreCase) -ge 0)
    }
    if (-not $running) {
        throw 'The packaged VibeKey process did not start'
    }
}
finally {
    if (-not $Keep) {
        if ($installedPackage) {
            Get-Process vibekey-windows -ErrorAction SilentlyContinue | Where-Object {
                $_.Path -and ($_.Path.IndexOf("WindowsApps\$($installedPackage.Name)_", [StringComparison]::OrdinalIgnoreCase) -ge 0)
            } | Stop-Process -Force
            Remove-AppxPackage -Package $installedPackage.PackageFullName -ErrorAction Continue
        }
        if ($certificateThumbprint) {
            Remove-TestCertificateFromStore -Thumbprint $certificateThumbprint -Name TrustedPeople -Location LocalMachine
            Remove-TestCertificateFromStore -Thumbprint $certificateThumbprint -Name Root -Location LocalMachine
            Remove-TestCertificateFromStore -Thumbprint $certificateThumbprint -Name My -Location CurrentUser
        }
        if ($certificate) {
            $privateKey = [Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPrivateKey($certificate)
            try {
                if ($privateKey -is [Security.Cryptography.RSACng] -and -not $privateKey.Key.IsEphemeral) {
                    $privateKey.Key.Delete()
                }
                elseif ($privateKey -is [Security.Cryptography.RSACryptoServiceProvider]) {
                    $privateKey.PersistKeyInCsp = $false
                    $privateKey.Clear()
                }
            }
            finally {
                if ($privateKey) {
                    $privateKey.Dispose()
                }
                $certificate.Dispose()
            }
        }
    }
    elseif ($certificate) {
        $certificate.Dispose()
    }
    if ($rsa) {
        $rsa.Dispose()
    }
}

$cleanupStatus = if ($Keep) { 'Skipped (package and test certificates kept)' } else { 'Passed' }
[PSCustomObject]@{
    Package = $testPackage
    Install = 'Passed'
    Launch = 'Passed'
    Cleanup = $cleanupStatus
}
if ($Keep) {
    Write-Host "Sideloaded package kept. Remove later with: Remove-AppxPackage -Package (Get-AppxPackage -Name '$packageName').PackageFullName"
}
