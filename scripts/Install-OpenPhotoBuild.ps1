# Patch only the known local launcher. Preserve all toolchain paths.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Workspace)
$ErrorActionPreference = 'Stop'
$tools = Join-Path $Workspace 'audit-tools'
$launcher = Join-Path $tools 'native-env.ps1'
$helper = Join-Path $tools 'Set-OpenPhotoBuild.ps1'
$source = Join-Path $PSScriptRoot 'Set-OpenPhotoBuild.ps1'
foreach ($path in @($tools, $launcher, $helper)) {
    if ((Test-Path -LiteralPath $path) -and ((Get-Item -LiteralPath $path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected link: $path"
    }
}
$before = [IO.File]::ReadAllText($launcher)
$old = '$cargoTarget = Join-Path $storage.Scratch ''integration-native-target'''
$new = '& (Join-Path $PSScriptRoot ''Set-OpenPhotoBuild.ps1'') -Workspace (Split-Path -Parent $PSScriptRoot)' + [Environment]::NewLine + '$cargoTarget = $env:CARGO_TARGET_DIR'
if ($before.Contains($old)) {
    if ([regex]::Matches($before, [regex]::Escape($old)).Count -ne 1) { throw 'Ambiguous Cargo configuration.' }
    $after = $before.Replace($old, $new)
} elseif ($before.Contains($new)) { $after = $before }
else { throw 'Unrecognized launcher. Review it before changing the target.' }
$errors = $null
[void][Management.Automation.Language.Parser]::ParseInput($after, [ref]$null, [ref]$errors)
if ($errors -or $after.Contains('integration-native-target')) { throw 'Invalid launcher update.' }
$hash = (Get-FileHash -LiteralPath $source).Hash
if ((Test-Path -LiteralPath $helper) -and (Get-FileHash -LiteralPath $helper).Hash -ne $hash) {
    throw 'Review existing workspace helper before replacement.'
}
& $source -Workspace $Workspace
if (!(Test-Path -LiteralPath $helper)) { [IO.File]::Copy($source, $helper, $false) }
if ($before -cne $after) {
    $temp = $launcher + '.' + [guid]::NewGuid().ToString('N')
    [IO.File]::WriteAllText($temp, $after)
    if ([IO.File]::ReadAllText($launcher) -cne $before) { throw 'Launcher changed during installation.' }
    [IO.File]::Replace($temp, $launcher, ($temp + '.original'))
}
if ([IO.File]::ReadAllText($launcher) -cne $after -or (Get-FileHash -LiteralPath $helper).Hash -ne $hash) {
    throw 'Workspace verification failed.'
}
Write-Host 'Verified native-env.ps1 and the shared Cargo target.'
