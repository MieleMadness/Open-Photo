#Requires -Version 7.0
# Standalone collector. Uses the ordinary Automatic policy and never sets a GPU ID.
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or ![Environment]::Is64BitProcess) {
    throw 'Use 64-bit PowerShell on Windows.'
}
$manifest = Join-Path $PSScriptRoot 'kit.json'
$kit = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json
foreach ($item in $kit.files) {
    $file = Join-Path $PSScriptRoot $item.path
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $item.sha256) {
        throw "Kit file changed: $($item.path)"
    }
}
$run = Join-Path (Split-Path -Parent $PSScriptRoot) ('OpenPhoto-results-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $run | Out-Null
Write-Host "Local results folder: $run"
$adapters = @(Get-CimInstance -ClassName Win32_VideoController | Select-Object Name,DriverVersion,Status)
if (!$adapters.Count) { throw 'No Windows adapter inventory was returned.' }
$utf8 = New-Object System.Text.UTF8Encoding($false)
$machine = Join-Path $run 'machine.json'
$data = [ordered]@{
    startedUtc = [DateTime]::UtcNow.ToString('o')
    windows = [Environment]::OSVersion.VersionString
    adapters = $adapters
    kitSha256 = (Get-FileHash -LiteralPath $manifest -Algorithm SHA256).Hash
    hardwareSupport = 'Requires independent confirmation'
}
[IO.File]::WriteAllText($machine, ($data | ConvertTo-Json -Depth 4), $utf8)

$previousBundle = $env:OPENPHOTO_AI_BUNDLE_DIRECTORY
$previousFixtures = $env:OPENPHOTO_QUALITY_FIXTURES
$previousReport = $env:OPENPHOTO_QUALITY_REPORT
try {
    $env:OPENPHOTO_AI_BUNDLE_DIRECTORY = Join-Path $PSScriptRoot 'models'
    $env:OPENPHOTO_QUALITY_FIXTURES = Join-Path $PSScriptRoot 'fixtures'
    $env:OPENPHOTO_QUALITY_REPORT = Join-Path $run 'paired.json'
    $process = Start-Process -FilePath (Join-Path $PSScriptRoot 'probe.exe') -WorkingDirectory $PSScriptRoot -WindowStyle Hidden -Wait -PassThru -ArgumentList @(
        'ai_quality_tests::providers::paired_provider_probe','--exact','--ignored','--test-threads=1','--nocapture'
    ) -RedirectStandardOutput (Join-Path $run 'probe.log') -RedirectStandardError (Join-Path $run 'startup.log')
    if ($process.ExitCode -ne 0 -or !(Test-Path -LiteralPath $env:OPENPHOTO_QUALITY_REPORT -PathType Leaf)) {
        throw "Probe failed ($($process.ExitCode)). Keep the results folder and both logs."
    }
    $summary = [ordered]@{
        completedUtc = [DateTime]::UtcNow.ToString('o')
        reportSha256 = (Get-FileHash -LiteralPath $env:OPENPHOTO_QUALITY_REPORT).Hash
        machineSha256 = (Get-FileHash -LiteralPath $machine).Hash
        startupSha256 = (Get-FileHash -LiteralPath (Join-Path $run 'startup.log')).Hash
    }
    [IO.File]::WriteAllText((Join-Path $run 'collection.json'), ($summary | ConvertTo-Json), $utf8)
    Write-Host "Collection finished. Keep this folder for verification: $run"
} finally {
    $env:OPENPHOTO_AI_BUNDLE_DIRECTORY = $previousBundle
    $env:OPENPHOTO_QUALITY_FIXTURES = $previousFixtures
    $env:OPENPHOTO_QUALITY_REPORT = $previousReport
}
