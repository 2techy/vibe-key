#Requires -Version 7.4
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Assert-Equal($Actual, $Expected, [string] $Description) {
    if ($Actual -cne $Expected) { throw "Assertion failed for $Description. Expected '$Expected', got '$Actual'." }
}

function New-OldPackage([string] $Architecture) {
    return @{
        fileName = "VibeKey_1.0.0.0_$Architecture.msix"
        fileStatus = 'Uploaded'
        architecture = $Architecture
        version = '1.0.0.0'
        minimumDirectXVersion = 'None'
        minimumSystemRam = 'None'
    }
}

# Shadow the web cmdlet so every scenario runs without a network connection.
function Invoke-WebRequest {
    [CmdletBinding()]
    param(
        [string] $Method, [uri] $Uri, [string] $ContentType, $Body, [hashtable] $Headers, [string] $InFile,
        [switch] $SkipHttpErrorCheck, [int] $MaximumRedirection, [int] $ConnectionTimeoutSeconds,
        [int] $OperationTimeoutSeconds
    )

    $requestKey = "$Method $($Uri.Host)$($Uri.AbsolutePath)"
    $mock.requests.Add(@{ Key = $requestKey; Headers = $Headers; Redirections = $MaximumRedirection })
    $status = 200
    $data = $null
    switch ($requestKey) {
        "POST login.microsoftonline.com/$($mock.tenant)/oauth2/token" {
            $mock.oauthForm = $Body
            $data = @{ access_token = 'mock-bearer-token' }
            if ($mock.scenario -eq 'token-denied') {
                $status = 401
                $data = @{ error = 'mock-client-secret' }
            }
        }
        "GET $($mock.appPath)" {
            $data = @{
                id = '9PJ4SGJ4SW4R'
                packageIdentityName = '2Techy.VibeKey'
                lastPublishedApplicationSubmission = @{ id = '100' }
                pendingApplicationSubmission = $null
            }
            if ($mock.scenario -eq 'pending') { $data.pendingApplicationSubmission = @{ id = '200' } }
            if ($mock.scenario -eq 'wrong-product') { $data.packageIdentityName = 'Another.Product' }
            if ($mock.scenario -eq 'unpublished') { $data.lastPublishedApplicationSubmission = $null }
        }
        "GET $($mock.appPath)/submissions/100" {
            $old = New-OldPackage 'X64'
            if ($mock.scenario -eq 'current-version') { $old.version = '1.1.0.0' }
            if ($mock.scenario -eq 'unknown-version') { $old.version = '' }
            $data = @{ id = '100'; status = 'Published'; applicationPackages = @($old) }
        }
        "POST $($mock.appPath)/submissions" {
            $data = @{
                id = '201'
                status = 'PendingCommit'
                fileUploadUrl = 'https://testing.blob.core.windows.net/ingestion/test?sig=mock-sas-secret'
                applicationPackages = @((New-OldPackage 'X64'), (New-OldPackage 'ARM64'), (New-OldPackage 'X86'))
                pricing = @{ priceId = 'Free'; marketSpecificPricings = @{} }
                listings = @{ 'en-us' = @{ baseListing = @{ description = 'VibeKey description'; images = @() } } }
                visibility = 'Public'
                targetPublishMode = 'Manual'
                targetPublishDate = '1601-01-01T00:00:00Z'
            }
            if ($mock.scenario -eq 'competing-create') { $status = 409 }
            if ($mock.scenario -eq 'newer-clone') { $data.applicationPackages[0].version = '1.2.0.0' }
            if ($mock.scenario -eq 'bad-upload-uri') { $data.fileUploadUrl = 'https://example.invalid/?sig=mock-sas-secret' }
        }
        "PUT $($mock.appPath)/submissions/201" {
            $mock.stagedBody = $Body | ConvertFrom-Json -AsHashtable
            $packages = $mock.stagedBody.applicationPackages
            if ($mock.scenario -eq 'missing-package-reference') { $packages = @($packages[0]) }
            $data = @{ id = '201'; status = 'PendingCommit'; applicationPackages = $packages }
        }
        'PUT testing.blob.core.windows.net/ingestion/test' {
            if ($mock.scenario -eq 'upload-error') { throw "Transport exposed $Uri and mock-bearer-token" }
            $mock.archivePath = $InFile
            $archive = [IO.Compression.ZipFile]::OpenRead($InFile)
            try {
                $mock.archiveEntries = @(foreach ($entry in $archive.Entries) {
                    $reader = [IO.StreamReader]::new($entry.Open())
                    try { "$($entry.FullName)=$($reader.ReadToEnd())" }
                    finally { $reader.Dispose() }
                })
            }
            finally { $archive.Dispose() }
            $status = 201
        }
        default { throw "Unexpected mock request $requestKey." }
    }
    return @{ StatusCode = $status; Content = ConvertTo-Json -InputObject $data -Depth 20 }
}

$mock = @{}
$mock.tenant = '11111111-1111-1111-1111-111111111111'
$mock.appPath = 'manage.devcenter.microsoft.com/v1.0/my/applications/9PJ4SGJ4SW4R'
$directory = [IO.Directory]::CreateTempSubdirectory('vibekey-store-test-')
$originalTenant = $env:STORE_TENANT_ID
$originalClient = $env:STORE_CLIENT_ID
$originalSecret = $env:STORE_CLIENT_SECRET
try {
    $env:STORE_TENANT_ID = $mock.tenant
    $env:STORE_CLIENT_ID = '22222222-2222-2222-2222-222222222222'
    $env:STORE_CLIENT_SECRET = 'mock-client-secret'
    $mock.requests = [Collections.Generic.List[hashtable]]::new()
    $stage = Join-Path $PSScriptRoot 'stage-store-draft.ps1'
    $x64 = Join-Path $directory.FullName 'VibeKey_1.1.0.0_x64.msixupload'
    $arm64 = Join-Path $directory.FullName 'VibeKey_1.1.0.0_arm64.msixupload'
    [IO.File]::WriteAllText($x64, 'x64 test payload')

    $expectedRequests = @(
        "POST login.microsoftonline.com/$($mock.tenant)/oauth2/token"
        "GET $($mock.appPath)"
        "GET $($mock.appPath)/submissions/100"
        "POST $($mock.appPath)/submissions"
        "PUT $($mock.appPath)/submissions/201"
        'PUT testing.blob.core.windows.net/ingestion/test'
    )
    $cases = @(
        @{ Name = 'missing-package'; Count = 0; Error = 'Missing Store package' }
        @{ Name = 'token-denied'; Count = 1; Error = 'authentication failed with HTTP 401' }
        @{ Name = 'wrong-product'; Count = 2; Error = 'expected VibeKey Store product' }
        @{ Name = 'pending'; Count = 2; Error = 'already has a pending submission' }
        @{ Name = 'unpublished'; Count = 2; Error = 'no published submission' }
        @{ Name = 'current-version'; Count = 3; Error = 'must advance beyond' }
        @{ Name = 'unknown-version'; Count = 3; Error = 'metadata that cannot be verified' }
        @{ Name = 'competing-create'; Count = 4; Error = 'Create Store draft failed with HTTP 409' }
        @{ Name = 'newer-clone'; Count = 4; Error = 'must advance beyond' }
        @{ Name = 'bad-upload-uri'; Count = 4; Error = 'did not return an Azure Blob Storage upload URI' }
        @{ Name = 'missing-package-reference'; Count = 5; Error = 'did not register' }
        @{ Name = 'upload-error'; Count = 6; Error = 'Upload Store draft ZIP failed' }
        @{ Name = 'success'; Count = 6; Error = '' }
    )
    foreach ($case in $cases) {
        $mock.scenario = $case.Name
        $mock.requests.Clear()
        if ($case.Name -eq 'token-denied') { [IO.File]::WriteAllText($arm64, 'arm64 test payload') }
        $failure = ''
        try { $result = & $stage -Version 1.1.0 -Directory $directory.FullName 6>$null }
        catch { $failure = $_.ToString() }
        if ($failure -match 'mock-.*-secret|mock-bearer-token') { throw "Sensitive output for $($case.Name)." }
        if ($case.Error) {
            if (-not $failure.Contains($case.Error)) { throw "Unexpected failure for $($case.Name). $failure" }
        }
        else { Assert-Equal $failure '' "$($case.Name) error" }
        Assert-Equal $mock.requests.Count $case.Count "$($case.Name) request count"
        for ($index = 0; $index -lt $case.Count; $index++) {
            Assert-Equal $mock.requests[$index].Key $expectedRequests[$index] "$($case.Name) request $index"
            Assert-Equal $mock.requests[$index].Redirections 0 'redirect limit'
        }
    }

    Assert-Equal $mock.oauthForm.resource 'https://manage.devcenter.microsoft.com' 'OAuth resource'
    Assert-Equal $mock.oauthForm.grant_type 'client_credentials' 'OAuth grant'
    foreach ($index in 1..4) {
        Assert-Equal $mock.requests[$index].Headers.Authorization 'Bearer mock-bearer-token' 'Store authentication'
    }
    Assert-Equal $mock.requests[5].Headers['Authorization'] $null 'no bearer token on ZIP upload'
    Assert-Equal $mock.requests[5].Headers['x-ms-blob-type'] 'BlockBlob' 'ZIP blob type'
    Assert-Equal $result.SubmissionId '201' 'new submission ID'
    Assert-Equal $result.Status 'PendingCommit' 'draft status'
    Assert-Equal $mock.stagedBody.listings['en-us'].baseListing.description 'VibeKey description' 'inherited listing'
    Assert-Equal $mock.stagedBody.pricing.priceId 'Free' 'inherited pricing'
    Assert-Equal $mock.stagedBody.visibility 'Public' 'inherited audience'
    Assert-Equal ($mock.stagedBody.applicationPackages.fileStatus -join ',') `
        'PendingDelete,PendingDelete,Uploaded,PendingUpload,PendingUpload' 'package changes'
    Assert-Equal ($mock.archiveEntries -join ',') `
        'VibeKey_1.1.0.0_x64.msixupload=x64 test payload,VibeKey_1.1.0.0_arm64.msixupload=arm64 test payload' `
        'ZIP contents and relative names'
    Assert-Equal (Test-Path -LiteralPath $mock.archivePath) $false 'temporary ZIP cleanup'
    Write-Host "Passed $($cases.Count) Store draft scenarios."
}
finally {
    $env:STORE_TENANT_ID = $originalTenant
    $env:STORE_CLIENT_ID = $originalClient
    $env:STORE_CLIENT_SECRET = $originalSecret
    [IO.File]::Delete((Join-Path $directory.FullName 'VibeKey_1.1.0.0_x64.msixupload'))
    [IO.File]::Delete((Join-Path $directory.FullName 'VibeKey_1.1.0.0_arm64.msixupload'))
    $directory.Delete()
}
