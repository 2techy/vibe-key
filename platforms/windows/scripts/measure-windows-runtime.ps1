[CmdletBinding(DefaultParameterSetName = 'Soak')]
param(
    [Parameter(Mandatory)]
    [ValidateRange(1, 2147483647)]
    [int]$RuntimePid,

    [Parameter(Mandatory)]
    [string]$ReportPath,

    [Parameter(ParameterSetName = 'Soak')]
    [ValidateRange(1, 604800)]
    [int]$DurationSeconds = 14400,

    [Parameter(ParameterSetName = 'Soak')]
    [ValidateRange(1, 3600)]
    [int]$IntervalSeconds = 60,

    [Parameter(Mandatory, ParameterSetName = 'Settings')]
    [string]$SettingsExe,

    [Parameter(ParameterSetName = 'Settings')]
    [ValidateRange(1, 1000)]
    [int]$SettingsCycles = 10,

    [Parameter(ParameterSetName = 'Settings')]
    [ValidateRange(1, 60)]
    [int]$WindowTimeoutSeconds = 15
)

$ErrorActionPreference = 'Stop'

function Write-Sample($Report, $Sample) {
    $lines = [pscustomobject]$Sample | ConvertTo-Csv -NoTypeInformation
    if ($report.BaseStream.Position -eq 0) {
        $report.WriteLine($lines[0])
    }
    $report.WriteLine($lines[1])
}

function Add-ProcessResources($Sample, $Process, $Prefix = '', $Suffix = '') {
    $Sample["${Prefix}working_set_bytes${Suffix}"] = $Process.WorkingSet64
    $Sample["${Prefix}private_bytes${Suffix}"] = $Process.PrivateMemorySize64
    $Sample["${Prefix}handles${Suffix}"] = $Process.HandleCount
    $Sample["${Prefix}threads${Suffix}"] = $Process.Threads.Count
}

function Get-SoakSample($Runtime, $Clock) {
    $sample = [ordered]@{
        timestamp_utc = [DateTime]::UtcNow.ToString('o')
        elapsed_seconds = $Clock.Elapsed.TotalSeconds
        runtime_pid = $Runtime.Id
        status = 'running'
        cpu_seconds = $null
        cpu_percent_one_core = $null
        working_set_bytes = $null
        private_bytes = $null
        handles = $null
        threads = $null
        exit_code = $null
    }
    try {
        $runtime.Refresh()
        if (!$runtime.HasExited) {
            $sample.cpu_seconds = $runtime.TotalProcessorTime.TotalSeconds
            Add-ProcessResources $sample $runtime
        }
    } catch {
        if (!$runtime.HasExited) { throw }
    }
    if ($runtime.HasExited) {
        $sample.status = 'exited'
        $sample.exit_code = $runtime.ExitCode
    }
    $sample
}

function Measure-Soak($Runtime, $Report) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $previousCpu = $null
    $previousTime = 0
    while ($true) {
        $sample = Get-SoakSample $runtime $clock
        if ($sample.status -eq 'exited') {
            Write-Sample $report $sample
            throw "Runtime PID $RuntimePid exited with code $($sample.exit_code) during sampling."
        }
        if ($null -ne $previousCpu) {
            $interval = $sample.elapsed_seconds - $previousTime
            $sample.cpu_percent_one_core = [Math]::Round(
                100 * ($sample.cpu_seconds - $previousCpu) / $interval, 3)
        }
        Write-Sample $report $sample
        $previousCpu = $sample.cpu_seconds
        $previousTime = $sample.elapsed_seconds
        $remainingMs = ($DurationSeconds * 1000) - $clock.ElapsedMilliseconds
        if ($remainingMs -le 0) { break }
        [void]$runtime.WaitForExit([int][Math]::Min($remainingMs, $IntervalSeconds * 1000))
    }
}

function Assert-SettingsReadyToLaunch($Runtime) {
    $tray = [VibeKey.MeasurementWindows]::FindWindow('VibeKeyRuntimeTrayWindow', [IntPtr]::Zero)
    $ownerPid = [uint32]0
    if ($tray -ne [IntPtr]::Zero) {
        [void][VibeKey.MeasurementWindows]::GetWindowThreadProcessId($tray, [ref]$ownerPid)
    }
    if ($runtime.HasExited -or $ownerPid -ne $runtime.Id) {
        throw "Runtime PID $RuntimePid must own the active VibeKey tray window."
    }

    try {
        $mutex = [Threading.Mutex]::OpenExisting('Local\VibeKeySettingsWindow')
    } catch [Threading.WaitHandleCannotBeOpenedException] {
        return
    }
    $mutex.Dispose()
    throw 'A Settings window already owns the VibeKey mutex.'
}

function Initialize-WindowQuery {
    if (-not ('VibeKey.MeasurementWindows' -as [type])) {
        Add-Type -Namespace VibeKey -Name MeasurementWindows -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
public static extern System.IntPtr FindWindow(string className, System.IntPtr title);
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern uint GetWindowThreadProcessId(System.IntPtr window, out uint processId);
'@
    }
}

function Wait-SettingsWindow($Child, $Startup, $TimeoutMs) {
    while ($Startup.ElapsedMilliseconds -lt $TimeoutMs) {
        $Child.Refresh()
        if ($Child.HasExited) {
            throw "Settings exited with code $($Child.ExitCode) before the window appeared."
        }
        if ($Child.MainWindowHandle -ne [IntPtr]::Zero) { return }
        Start-Sleep -Milliseconds 25
    }
    throw "Settings window did not appear within $WindowTimeoutSeconds seconds."
}

function Close-SettingsWindow($Child, $TimeoutMs) {
    $close = [Diagnostics.Stopwatch]::StartNew()
    if (!$Child.CloseMainWindow() -or !$Child.WaitForExit($TimeoutMs)) {
        throw 'Settings window did not close normally.'
    }
    if ($Child.ExitCode -ne 0) {
        throw "Settings exited with code $($Child.ExitCode)."
    }
    $close.ElapsedMilliseconds
}

function Measure-SettingsCycle($Runtime, $StartInfo, $Cycle) {
    Assert-SettingsReadyToLaunch $runtime
    $timeoutMs = $WindowTimeoutSeconds * 1000
    $startup = [Diagnostics.Stopwatch]::StartNew()
    $child = [Diagnostics.Process]::Start($StartInfo)
    try {
        # Keep the handle for this launch so cleanup always targets the child.
        [void]$child.Handle
        Wait-SettingsWindow $child $startup $timeoutMs
        $sample = [ordered]@{
            timestamp_utc = [DateTime]::UtcNow.ToString('o')
            cycle = $Cycle
            settings_pid = $child.Id
            startup_ms = $startup.ElapsedMilliseconds
        }
        Add-ProcessResources $sample $child 'settings_'
        $sample.close_ms = Close-SettingsWindow $child $timeoutMs
        $runtime.Refresh()
        if ($runtime.HasExited) { throw "Runtime PID $RuntimePid exited during the cycle." }
        Add-ProcessResources $sample $runtime 'runtime_' '_after_close'
        $sample
    } catch {
        throw "Settings cycle ${Cycle}: $_"
    } finally {
        try {
            if (!$child.HasExited) {
                $child.Kill()
                [void]$child.WaitForExit($timeoutMs)
            }
        } finally {
            $child.Dispose()
        }
    }
}

function Measure-Settings($Runtime, $Report) {
    $exe = Get-Item -LiteralPath $SettingsExe
    if ($exe -isnot [IO.FileInfo] -or $exe.Name -ne 'vibekey-windows.exe') {
        throw 'SettingsExe must be a vibekey-windows.exe file.'
    }
    Initialize-WindowQuery
    Assert-SettingsReadyToLaunch $runtime
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
    $profile = Join-Path $tempRoot ('vibekey-settings-measurement-' + [guid]::NewGuid())
    $scratch = [IO.Directory]::CreateDirectory($profile)
    try {
        $startInfo = New-Object Diagnostics.ProcessStartInfo $exe.FullName, '--settings'
        $startInfo.UseShellExecute = $false
        $startInfo.EnvironmentVariables['APPDATA'] = $scratch.FullName
        $startInfo.EnvironmentVariables['LOCALAPPDATA'] = $scratch.FullName
        for ($cycle = 1; $cycle -le $SettingsCycles; $cycle++) {
            $sample = Measure-SettingsCycle $runtime $startInfo $cycle
            Write-Sample $report $sample
        }
    } finally {
        if ($scratch.Parent.FullName.TrimEnd('\') -eq $tempRoot.TrimEnd('\') -and
            $scratch.Name -like 'vibekey-settings-measurement-*') {
            $scratch.Delete($true)
        }
    }
}

function Open-Report($Path) {
    $provider = $null
    $drive = $null
    $output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath(
        $Path, [ref]$provider, [ref]$drive)
    if ($provider.Name -ne 'FileSystem') { throw 'ReportPath must be a filesystem path.' }
    [IO.File]::Open($output, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::Read)
}

$runtime = [Diagnostics.Process]::GetProcessById($RuntimePid)
try {
    # Keep a handle to the original process to observe exit across PID reuse.
    [void]$runtime.Handle
    $stream = Open-Report $ReportPath
    try {
        $report = New-Object IO.StreamWriter $stream
        $report.AutoFlush = $true
        try {
            if ($PSCmdlet.ParameterSetName -eq 'Settings') { Measure-Settings $runtime $report }
            else { Measure-Soak $runtime $report }
        } finally {
            $report.Dispose()
        }
    } finally {
        $stream.Dispose()
    }
} finally {
    $runtime.Dispose()
}
