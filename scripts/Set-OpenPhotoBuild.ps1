# Run in the current PowerShell process. No compiler, download or cleanup is started.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Workspace)
$ErrorActionPreference = 'Stop'
$root = (Get-Item -LiteralPath $Workspace -Force).FullName
if ($root -notmatch '^[a-zA-Z]:\\' -or
    [IO.DriveInfo]::new([IO.Path]::GetPathRoot($root)).DriveType -ne 'Fixed' -or
    !(Test-Path -LiteralPath (Join-Path $root 'Build-OpenPhoto.ps1') -PathType Leaf)) {
    throw 'Choose the local Open Photo workspace containing Build-OpenPhoto.ps1.'
}
$target = Join-Path $root '.open-photo-build'
for ($dir = $root; $dir; $dir = Split-Path -Parent $dir) {
    if ((Get-Item -LiteralPath $dir -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw "Use the physical workspace path instead of a link: $dir"
    }
}
if (Test-Path -LiteralPath $target) {
    $folder = Get-Item -LiteralPath $target -Force
    if (!$folder.PSIsContainer -or ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unsafe build target: $target"
    }
}
[void][IO.Directory]::CreateDirectory($target)
[long]$bytes = 0
$pending = [Collections.Generic.Stack[string]]::new()
$pending.Push($target)
while ($pending.Count) {
    foreach ($item in Get-ChildItem -LiteralPath $pending.Pop() -Force) {
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "Review link in build cache before proceeding: $($item.FullName)"
        }
        if ($item.PSIsContainer) { $pending.Push($item.FullName) }
        else { $bytes += $item.Length }
        if ($bytes -ge 20GB) { throw 'Shared target reached 20 GiB. Stop and review generated files.' }
    }
}
$env:CARGO_TARGET_DIR = $target
$env:CARGO_INCREMENTAL = '0'
Write-Host ('Open Photo Cargo target {0} ({1:N2} GiB)' -f $target, ($bytes / 1GB))
