param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][string]$OutputParent,
    [string]$NodeExe='node',
    [string]$PositiveOcrFixture='',
    [string]$QuarterTurnOcrFixtures=''
)
# Opt-in own-app QA. Uses only a generated PNG, bundled models and a fresh profile.
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Executable).Path
$parent=(Resolve-Path -LiteralPath $OutputParent).Path
$profile=Join-Path $parent ('openphoto-qa-'+[guid]::NewGuid().ToString('N'))
$saved=@{}
foreach($key in @('OPENPHOTO_QA_PROFILE_DIRECTORY','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS')) {
    $saved[$key]=[Environment]::GetEnvironmentVariable($key,'Process')
}
$owned=$null
try {
    $listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
    $listener.Start(); $port=$listener.LocalEndpoint.Port; $listener.Stop()
    $env:OPENPHOTO_QA_PROFILE_DIRECTORY=$profile
    Remove-Item Env:WEBVIEW2_USER_DATA_FOLDER -ErrorAction SilentlyContinue
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$port --remote-debugging-address=127.0.0.1"
    $owned=Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
    $positiveArg=if($PositiveOcrFixture){$PositiveOcrFixture}else{'-'}
    $quarterArg=if($QuarterTurnOcrFixtures){$QuarterTurnOcrFixtures}else{'-'}
    & $NodeExe (Join-Path $PSScriptRoot 'check-native-profile.mjs') $port $profile $positiveArg $quarterArg
    if($LASTEXITCODE -ne 0) { throw 'Isolated native profile acceptance failed.' }
    if(!$owned.HasExited) { $owned.Kill(); $owned.WaitForExit() }
    $owned=$null
    # A second launch must refuse this profile, not reopen it or normal storage.
    $owned=Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
    if(!$owned.WaitForExit(10000)) { throw 'Existing QA profile was not rejected promptly.' }
    if($owned.ExitCode -ne 1) { throw 'Expected exit 1 for an existing QA profile.' }
    $owned=$null
    $conflict=Join-Path $parent ('openphoto-qa-conflict-'+[guid]::NewGuid().ToString('N'))
    $env:OPENPHOTO_QA_PROFILE_DIRECTORY=$conflict
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $conflict 'wrong-browser-profile'
    $owned=Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
    if(!$owned.WaitForExit(10000)) { throw 'Conflicting browser profile was not rejected promptly.' }
    if($owned.ExitCode -ne 1 -or (Test-Path -LiteralPath $conflict)) { throw 'Expected browser override rejection before profile reservation.' }
    $proof=Join-Path $profile 'startup-rejections.json'
    $bytes=[Text.Encoding]::UTF8.GetBytes('{"existingProfileExit":1,"browserOverrideExit":1,"conflictingDirectoryCreated":false}'+[Environment]::NewLine)
    $stream=[IO.File]::Open($proof,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
    try { $stream.Write($bytes,0,$bytes.Length) } finally { $stream.Dispose() }
    Write-Output 'Existing-profile and browser-override rejection: PASS'
    Write-Output "QA evidence: $profile"
} finally {
    if($owned -and !$owned.HasExited) { $owned.Kill(); $owned.WaitForExit() }
    foreach($key in $saved.Keys) { [Environment]::SetEnvironmentVariable($key,$saved[$key],'Process') }
}
