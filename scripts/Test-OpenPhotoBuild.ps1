$ErrorActionPreference = 'Stop'
$scriptPath = Join-Path $PSScriptRoot 'Set-OpenPhotoBuild.ps1'
$fixture = Join-Path ([IO.Path]::GetTempPath()) ('Open Photo test ' + [guid]::NewGuid().ToString('N'))
$previous = $env:CARGO_TARGET_DIR
$incremental = $env:CARGO_INCREMENTAL
$target = Join-Path $fixture '.open-photo-build'
try {
    [void][IO.Directory]::CreateDirectory($fixture)
    $env:CARGO_TARGET_DIR = 'stale'
    $env:CARGO_INCREMENTAL = '1'
    $rejected = $false
    try { & $scriptPath -Workspace $fixture } catch { $rejected = $_.Exception.Message -like 'Choose the local*' }
    if (!$rejected -or (Test-Path -LiteralPath $target)) { throw 'Unmarked workspace was accepted.' }
    [IO.File]::WriteAllText((Join-Path $fixture 'Build-OpenPhoto.ps1'), '')
    & $scriptPath -Workspace $fixture
    if ($env:CARGO_TARGET_DIR -ne $target -or $env:CARGO_INCREMENTAL -ne '0') { throw 'Wrong Cargo settings.' }
    [IO.File]::WriteAllText((Join-Path $target 'sentinel'), 'preserve')
    & $scriptPath -Workspace $fixture
    if ([IO.File]::ReadAllText((Join-Path $target 'sentinel')) -ne 'preserve') { throw 'Cache modified.' }
    # Exercise the exact boundary without allocating a 20 GiB test file.
    $small = [IO.File]::ReadAllText($scriptPath).Replace('20GB)', '8)')
    $blocked = $false
    try { & ([scriptblock]::Create($small)) -Workspace $fixture }
    catch { $blocked = $_.Exception.Message -like 'Shared target reached*' }
    if (!$blocked) { throw 'Size guard failed.' }
    Write-Host 'PASS: workspace validation, target override, incremental off, reuse and limit'
} finally {
    $env:CARGO_TARGET_DIR = $previous
    $env:CARGO_INCREMENTAL = $incremental
    [IO.File]::Delete((Join-Path $target 'sentinel'))
    [IO.File]::Delete((Join-Path $fixture 'Build-OpenPhoto.ps1'))
    if ([IO.Directory]::Exists($target)) { [IO.Directory]::Delete($target) }
    [IO.Directory]::Delete($fixture)
}
