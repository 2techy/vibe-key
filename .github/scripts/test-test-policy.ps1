$ErrorActionPreference = 'Stop'

$paths = @(
    'justfile'
    '.github/actions/workspace-check/action.yml'
    '.github/workflows/ci.yml'
)

$violations = @()
foreach ($path in $paths) {
    $lines = Get-Content -LiteralPath $path
    for ($index = 0; $index -lt $lines.Count; $index++) {
        if ($lines[$index] -notmatch 'cargo nextest run') { continue }

        $command = $lines[$index]
        for ($continuation = $index + 1; $continuation -lt $lines.Count; $continuation++) {
            if ($lines[$continuation] -match '^\s*$' -or $lines[$continuation] -match '^\s+- name:') {
                break
            }
            $command += " $($lines[$continuation].Trim())"
        }

        if ($command -match '--all-targets|--benches') {
            $violations += "${path}:$($index + 1): $command"
        }
    }
}

if ($violations.Count -gt 0) {
    throw "cargo-nextest correctness commands must exclude benchmarks:`n$($violations -join "`n")"
}

Write-Output 'Test command policy passed.'
