#Requires -Version 7.0
# Run from the local Windows development environment with the pinned dependencies cached.
# A CPU trace alone does not establish that a machine lacks DirectML support.
param(
    [Parameter(Mandatory)][string]$BundleDirectory,
    [Parameter(Mandatory)][string]$FixtureDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][ValidateSet('directml', 'fallback')][string]$ExpectedProvider
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'The paired provider check requires Windows.' }
$project = Split-Path -Parent $PSScriptRoot
$bundle = (Resolve-Path -LiteralPath $BundleDirectory).ProviderPath
$fixtures = (Resolve-Path -LiteralPath $FixtureDirectory).ProviderPath
$destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
$mode = $ExpectedProvider.ToLowerInvariant()
foreach ($root in @($bundle, $fixtures, $project)) {
    $relative = [IO.Path]::GetRelativePath($root, $destination)
    if (![IO.Path]::IsPathRooted($relative) -and $relative -ne '..' -and !$relative.StartsWith('..\')) {
        throw 'Keep reports outside the source, model and fixture directories.'
    }
}
$manifest = Join-Path $fixtures 'fixtures.json'
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $manifest).Hash.ToLowerInvariant()
if ($hash -ne '4844bf194b56af5acd7a7104b0ddfa9deca7d1441556fa50f2f1c7ea88784dda') {
    throw 'Select the pinned ai-people-ocr-real-v4 directory.'
}
foreach ($name in @('faces-yunet.onnx', 'faces-sface.onnx', 'ocr-detector.onnx', 'ocr-recognizer.onnx')) {
    if (!(Test-Path -LiteralPath (Join-Path $bundle $name) -PathType Leaf)) { throw "Missing $name" }
}
if (Test-Path -LiteralPath $destination) { throw 'Choose a new directory to preserve earlier evidence.' }
$adapters = @(Get-CimInstance -ClassName Win32_VideoController | Select-Object Name, DriverVersion)
if (!$adapters.Count) { throw 'No Windows adapter inventory was returned.' }
New-Item -ItemType Directory -Path $destination | Out-Null
$metadata = [ordered]@{
    startedUtc = [DateTime]::UtcNow.ToString('o')
    windows = [Environment]::OSVersion.VersionString
    adapters = $adapters
    expectedProvider = $mode
    fixtureSha256 = $hash
    hardwareSupport = 'Requires independent confirmation'
}
$metadata | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $destination 'machine.json') -Encoding utf8NoBOM

$previousBundle = $env:OPENPHOTO_AI_BUNDLE_DIRECTORY
$previousFixtures = $env:OPENPHOTO_QUALITY_FIXTURES
$previousReport = $env:OPENPHOTO_QUALITY_REPORT
try {
    $env:OPENPHOTO_AI_BUNDLE_DIRECTORY = $bundle
    $env:OPENPHOTO_QUALITY_FIXTURES = $fixtures
    $env:OPENPHOTO_QUALITY_REPORT = Join-Path $destination 'paired.json'
    $arguments = @('test', '--locked', '--offline', '--manifest-path', (Join-Path $project 'src-tauri/Cargo.toml'),
        '--lib', 'ai_quality_tests::providers::paired_provider_probe', '--', '--exact', '--ignored', '--test-threads=1')
    & cargo @arguments
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $env:OPENPHOTO_QUALITY_REPORT -PathType Leaf)) {
        throw 'The paired probe did not finish. Keep the output and record the startup error.'
    }
    & node (Join-Path $PSScriptRoot 'check-provider-traces.mjs') $env:OPENPHOTO_QUALITY_REPORT $mode
    if ($LASTEXITCODE -ne 0) { throw 'Provider traces or quality checks failed. Keep the run for review.' }
    $report = Get-Content -LiteralPath $env:OPENPHOTO_QUALITY_REPORT -Raw | ConvertFrom-Json
    [ordered]@{
        completedUtc = [DateTime]::UtcNow.ToString('o')
        appVersion = $report.appVersion
        runtime = $report.runtime
        machineSha256 = (Get-FileHash -LiteralPath (Join-Path $destination 'machine.json')).Hash
        reportSha256 = (Get-FileHash -LiteralPath $env:OPENPHOTO_QUALITY_REPORT).Hash
        tracesVerified = $true
        automaticCpuRetries = @($report.traces.PSObject.Properties | Where-Object { $_.Value.file -like '*-auto_cpu_retry_*' } | Select-Object -ExpandProperty Name)
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $destination 'verification.json') -Encoding utf8NoBOM
} finally {
    $env:OPENPHOTO_AI_BUNDLE_DIRECTORY = $previousBundle
    $env:OPENPHOTO_QUALITY_FIXTURES = $previousFixtures
    $env:OPENPHOTO_QUALITY_REPORT = $previousReport
}
