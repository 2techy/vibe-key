#Requires -Version 7.4
param(
    [Parameter(Mandatory)]
    [ValidatePattern('\A(?:0|[1-9][0-9]{0,4})\.(?:0|[1-9][0-9]{0,4})\.(?:0|[1-9][0-9]{0,4})\z')]
    [string] $Version,

    [Parameter(Mandatory, ParameterSetName='Stage')] [string] $Directory,
    [Parameter(Mandatory, ParameterSetName='Submit')]
    [ValidatePattern('\A[1-9][0-9]*\z')] [string] $SubmissionId,
    [Parameter(Mandatory, ParameterSetName='Submit')]
    [ValidateSet('Manual', 'Immediate', 'SpecificDate')] [string] $PublishMode
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Invoke-StoreRequest {
    param([string] $Operation, [hashtable] $Request, [switch] $Json)

    try {
        $response = Invoke-WebRequest @Request -SkipHttpErrorCheck -MaximumRedirection 0 `
            -ConnectionTimeoutSeconds 30 -OperationTimeoutSeconds 300 `
            -ProgressAction SilentlyContinue -Verbose:$false -Debug:$false
    }
    catch {
        # Transport errors can include credentials or the complete upload URI.
        throw "$Operation failed before a usable HTTP response was received."
    }
    if ($response.StatusCode -lt 200 -or $response.StatusCode -ge 300) {
        throw "$Operation failed with HTTP $([int] $response.StatusCode)."
    }
    if (!$Json) { return }
    $options = @{ AsHashtable = $true; NoEnumerate = $true }
    if ($PSVersionTable.PSVersion -ge [version] '7.5') { $options.DateKind = 'String' }
    try { $data = ConvertFrom-Json -InputObject $response.Content @options }
    catch { throw "$Operation returned invalid JSON." }
    if ($data -isnot [System.Collections.IDictionary]) { throw "$Operation expected a JSON object." }
    return $data
}

function Assert-OlderPackages {
    param($Packages, [version] $Candidate, [string] $Source)

    if ($Packages -isnot [array] -or $Packages.Count -eq 0) {
        throw "$Source has no published package versions to check."
    }
    foreach ($package in $Packages) {
        $previous = $null
        if ($package -isnot [System.Collections.IDictionary] -or
            $package['fileStatus'] -cne 'Uploaded' -or
            [string]::IsNullOrWhiteSpace($package['fileName']) -or
            [string]::IsNullOrWhiteSpace($package['architecture']) -or
            -not [version]::TryParse($package['version'], [ref] $previous) -or $previous.Revision -lt 0) {
            throw "$Source has package metadata that cannot be verified."
        }
        if ($Candidate -le $previous) { throw "MSIX version $Candidate must advance beyond $previous in $Source." }
    }
}

$candidate = [version] "$Version.0"
if ($candidate.Major -eq 0 -or $candidate.Major -gt 65535 -or
    $candidate.Minor -gt 65535 -or $candidate.Build -gt 65535) {
    throw 'The version must use valid Microsoft Store package version components.'
}

$architectures = @('x64', 'arm64')
$expectedFiles = foreach ($arch in $architectures) { "VibeKey_${candidate}_${arch}.msixupload" }

$tenant = [guid]::Empty
$client = [guid]::Empty
if (-not [guid]::TryParseExact($env:STORE_TENANT_ID, 'D', [ref] $tenant) -or $tenant -eq [guid]::Empty -or
    -not [guid]::TryParseExact($env:STORE_CLIENT_ID, 'D', [ref] $client) -or $client -eq [guid]::Empty -or
    [string]::IsNullOrWhiteSpace($env:STORE_CLIENT_SECRET)) {
    throw 'Set STORE_TENANT_ID and STORE_CLIENT_ID to the Microsoft Entra GUIDs and set STORE_CLIENT_SECRET.'
}

$productId = '9PJ4SGJ4SW4R'
$store = 'https://manage.devcenter.microsoft.com'
$appUri = "$store/v1.0/my/applications/$productId"
$token = Invoke-StoreRequest 'Microsoft Entra authentication' @{
    Method = 'POST'
    Uri = "https://login.microsoftonline.com/$tenant/oauth2/token"
    ContentType = 'application/x-www-form-urlencoded'
    Body = @{
        grant_type = 'client_credentials'; resource = $store
        client_id = $client.ToString(); client_secret = $env:STORE_CLIENT_SECRET
    }
} -Json
if ($token['access_token'] -cnotmatch '\A[A-Za-z0-9._~+/=-]+\z') {
    throw 'Microsoft Entra returned an invalid access token.'
}
$headers = @{ Authorization = "Bearer $($token['access_token'])" }

$app = Invoke-StoreRequest 'Read Store product' @{ Method = 'GET'; Uri = $appUri; Headers = $headers } -Json
if ($app['id'] -cne $productId -or $app['packageIdentityName'] -cne '2Techy.VibeKey') {
    throw 'Partner Center did not return the expected VibeKey Store product and package identity.'
}
$submit = $PSCmdlet.ParameterSetName -eq 'Submit'
$pending = $app['pendingApplicationSubmission']
if ($submit -and ${pending}?['id'] -cne $SubmissionId) {
    throw 'The approved submission is no longer the pending draft.'
}
if (!$submit -and $null -ne $pending) {
    throw 'Partner Center already has a pending submission. Review it before staging a new draft.'
}
$publishedId = $app['lastPublishedApplicationSubmission']?['id']
if ($publishedId -notmatch '\A[1-9][0-9]*\z') {
    throw 'Partner Center has no published submission to use as a baseline.'
}
$submissionsUri = "$appUri/submissions"
$published = Invoke-StoreRequest 'Read published Store submission' @{
    Method = 'GET'; Uri = "$submissionsUri/$publishedId"; Headers = $headers
} -Json
if ($published['id'] -cne $publishedId -or $published['status'] -cne 'Published') {
    throw 'Partner Center did not return the published submission.'
}
Assert-OlderPackages $published['applicationPackages'] $candidate 'the published submission'

function Read-StoreDraft([string] $Id) {
    $current = Invoke-StoreRequest 'Verify Store draft' @{
        Method = 'GET'; Uri = "$submissionsUri/$Id"; Headers = $headers
    } -Json
    if ($current['id'] -cne $Id -or $Id -eq $publishedId -or $current['status'] -cne 'PendingCommit') {
        throw 'Expected the exact uncommitted Store draft.'
    }
    $mode = $current['targetPublishMode']
    if ($mode -cnotin 'Manual','Immediate','SpecificDate') { throw 'Unknown Store publish mode.' }
    $packages = $current['applicationPackages']
    $uploads = @($packages | Where-Object fileStatus -CEQ 'PendingUpload' | ForEach-Object fileName)
    if (Compare-Object $expectedFiles $uploads -CaseSensitive) {
        throw 'The pending uploads do not match the expected x64 and ARM64 packages.'
    }
    $old = @($published['applicationPackages'] | Where-Object architecture -In $architectures | ForEach-Object fileName)
    $removed = @($packages | Where-Object fileStatus -CEQ 'PendingDelete' | ForEach-Object fileName)
    if ((Compare-Object $old $removed -CaseSensitive) -or
        ($packages | Where-Object { $_['fileStatus'] -eq 'Uploaded' -and $_['architecture'] -in $architectures })) {
        throw 'The draft does not replace the published x64 and ARM64 packages.'
    }
    Write-Host "Verified $Id ($mode) with $($uploads -join ', ')"
    return $mode
}

if ($submit) {
    $uri = "$submissionsUri/$SubmissionId"
    if ((Read-StoreDraft $SubmissionId) -cne $PublishMode) { throw 'Store publish mode changed after staging.' }
    # Never retry a commit. A lost response can still mean the Store accepted it.
    $result = Invoke-StoreRequest 'Commit Store submission' @{
        Method = 'POST'; Uri = "$uri/commit"; Headers = $headers; ContentType = 'application/json'
    } -Json
    for ($i = 0; $i -le 30; $i++) {
        $status = $result['status']
        Write-Host "Store submission $SubmissionId status = $status"
        if ($status -in 'PreProcessing','Certification','Release','PendingPublication','Publishing','Published') { return }
        if ($status -notin 'CommitStarted','PendingCommit') {
            throw "Store commit did not progress ($status). Check Partner Center before retrying."
        }
        if ($i -eq 30) { break }
        Start-Sleep -Seconds 10
        $result = Invoke-StoreRequest 'Read Store commit status' @{
            Method = 'GET'; Uri = "$uri/status"; Headers = $headers
        } -Json
    }
    throw 'Commit status unknown. Check Partner Center before retrying.'
}

$files = foreach ($name in $expectedFiles) {
    $path = Join-Path $Directory $name
    $file = Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
    if ($file -isnot [IO.FileInfo] -or !$file.Length) { throw "Missing Store package or empty file: $name." }
    $file
}

$archive = Join-Path ([IO.Path]::GetTempPath()) "vibekey-store-$([guid]::NewGuid()).zip"
try {
    Compress-Archive -LiteralPath $files.FullName -DestinationPath $archive -CompressionLevel NoCompression

    # Partner Center allows one pending submission per product and rejects a competing create.
    $draft = Invoke-StoreRequest 'Create Store draft' @{
        Method = 'POST'; Uri = $submissionsUri; Headers = $headers; ContentType = 'application/json'
    } -Json
    $submissionId = $draft['id']
    if ($submissionId -notmatch '\A[1-9][0-9]*\z' -or $submissionId -eq $publishedId -or
        $draft['status'] -cne 'PendingCommit') {
        throw 'Partner Center did not return a new pending submission. Check the product in Partner Center.'
    }
    Write-Host "Created Store draft $submissionId for $productId. Inspect this draft in Partner Center if staging fails."

    $sasUri = $null
    if (-not [uri]::TryCreate($draft['fileUploadUrl'], [UriKind]::Absolute, [ref] $sasUri) -or
        $sasUri.Scheme -cne 'https' -or -not $sasUri.IsDefaultPort -or $sasUri.UserInfo -or $sasUri.Fragment -or
        $sasUri.Host -notmatch '\A[a-z0-9]+\.blob\.core\.windows\.net\z' -or
        $sasUri.Query -cnotmatch '[?&]sig=[^&]+' -or $sasUri.AbsolutePath -eq '/') {
        throw 'Partner Center did not return an Azure Blob Storage upload URI.'
    }

    $packages = $draft['applicationPackages']
    Assert-OlderPackages $packages $candidate 'the cloned submission'
    foreach ($package in $packages) {
        if ($package['fileName'] -in $files.Name) { throw 'The clone already references a candidate filename.' }
        if ($package['architecture'] -in $architectures) { $package['fileStatus'] = 'PendingDelete' }
    }
    $draft['applicationPackages'] = $packages + @(foreach ($file in $files) {
        @{ fileName = $file.Name; fileStatus = 'PendingUpload'; minimumDirectXVersion = 'None'; minimumSystemRam = 'None' }
    })

    # Send the clone's settings back with the package changes and omit response-only fields.
    foreach ($key in @('id', 'status', 'statusDetails', 'fileUploadUrl', 'friendlyName')) {
        [void] $draft.Remove($key)
    }
    $saved = Invoke-StoreRequest 'Update Store draft package references' @{
        Method = 'PUT'; Uri = "$submissionsUri/$submissionId"; Headers = $headers
        ContentType = 'application/json; charset=utf-8'
        Body = ConvertTo-Json -InputObject $draft -Depth 100 -Compress -WarningAction Stop
    } -Json
    if ($saved['id'] -cne $submissionId -or $saved['status'] -cne 'PendingCommit') {
        throw 'Partner Center did not confirm the staged draft is pending.'
    }
    foreach ($file in $files) {
        $registered = @($saved['applicationPackages'] | Where-Object {
            $_['fileName'] -ceq $file.Name -and $_['fileStatus'] -ceq 'PendingUpload'
        })
        if ($registered.Count -ne 1) { throw "Partner Center did not register $($file.Name) for upload." }
    }

    Invoke-StoreRequest 'Upload Store draft ZIP' @{
        Method = 'PUT'; Uri = $sasUri; InFile = $archive; ContentType = 'application/zip'
        Headers = @{ 'x-ms-blob-type' = 'BlockBlob'; 'x-ms-version' = '2021-12-02' }
    }
    $mode = Read-StoreDraft $submissionId
    [pscustomobject] @{ SubmissionId = $submissionId; PublishMode = $mode }
}
finally {
    Remove-Item -LiteralPath $archive -ErrorAction SilentlyContinue
}
