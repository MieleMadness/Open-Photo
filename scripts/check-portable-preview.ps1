#requires -Version 7.0
param([Parameter(Mandatory=$true)][string]$Directory)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $Directory).Path
$project=Split-Path $PSScriptRoot
$version=(Get-Content -LiteralPath (Join-Path $project 'package.json') -Raw | ConvertFrom-Json).version
$exe=Join-Path $root 'open-photo.exe'
if((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $version) { throw 'Portable executable version mismatch.' }
$models=Get-Content -LiteralPath (Join-Path $project 'config/ai-models.json') -Raw | ConvertFrom-Json
foreach($model in $models.models) {
    $path=Join-Path $root ('bundled-ai/'+$model.name)
    if((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $model.sha256) { throw "Portable model mismatch: $($model.kind)" }
}
$runtime=Get-Content -LiteralPath (Join-Path $root 'native-runtime.json') -Raw | ConvertFrom-Json
if(!$runtime.files -or $runtime.files.Count -gt 64) { throw 'Invalid native runtime manifest.' }
foreach($entry in $runtime.files) {
    if([IO.Path]::GetFileName($entry.name) -ne $entry.name -or $entry.name -notmatch '^[a-zA-Z0-9_.-]+\.dll$' -or $entry.sha256 -notmatch '^[a-fA-F0-9]{64}$') { throw 'Invalid runtime filename or hash.' }
    if((Get-FileHash -LiteralPath (Join-Path $root $entry.name) -Algorithm SHA256).Hash -ine $entry.sha256) { throw "Portable runtime mismatch: $($entry.name)" }
}
foreach($required in @('DirectML.dll','msvcp140.dll','msvcp140_1.dll','vcruntime140.dll','vcruntime140_1.dll')) {
    if($required -notin $runtime.files.name) { throw "Missing required runtime: $required" }
}
foreach($dll in (Get-ChildItem -LiteralPath $root -File -Filter '*.dll')) {
    if($dll.Name -notin $runtime.files.name) { throw "Unexpected root runtime DLL: $($dll.Name)" }
}
if((Get-FileHash -LiteralPath (Join-Path $root 'DirectML.dll') -Algorithm SHA256).Hash -ne '9C9E6D822561C6C41B90E6994B3E8857CF1D66DBFB1E0C4C799C7C89B4E92DA1') { throw 'DirectML pin mismatch.' }
# Compare video binaries directly with the verified cached archive, not just the
# generated engine.json beside them. Hold the archive read-only during hashing.
$pin='6c6167da57decb941a0466b60d95f7f51e4edd6b2d79c24dc4860c1c15701292'
$archivePath=Join-Path $project "src-tauri/target/ve/$pin.zip"
$stream=[IO.File]::Open($archivePath,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
$archive=$null
$videoCount=0
try {
    $actual=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)).ToLowerInvariant()
    if($actual -ne $pin) { throw 'Video archive pin mismatch.' }
    $stream.Position=0
    $archive=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Read,$true)
    foreach($entry in $archive.Entries) {
        if($entry.FullName -notmatch '/bin/[^/]+$') { continue }
        if($entry.Name -notin @('ffmpeg.exe','ffprobe.exe') -and [IO.Path]::GetExtension($entry.Name) -ne '.dll') { continue }
        $inputStream=$entry.Open()
        try { $expected=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($inputStream)) }
        finally { $inputStream.Dispose() }
        if((Get-FileHash -LiteralPath (Join-Path $root ('video-engine/'+$entry.Name)) -Algorithm SHA256).Hash -ne $expected) { throw "Video runtime mismatch: $($entry.Name)" }
        $videoCount++
    }
    if($videoCount -lt 2) { throw 'Video archive has no usable binaries.' }
} finally { if($archive){$archive.Dispose()}; $stream.Dispose() }
foreach($notice in @('bundled-ai/NOTICE.md','bundled-ai/LICENSE-OpenCLIP.txt','bundled-ai/LICENSE-YuNet.txt','bundled-ai/LICENSE-SFace.txt','bundled-ai/LICENSE-PaddleOCR.txt','bundled-ai/LICENSE-RapidOCR.txt','bundled-ai/MODEL-CARD-OpenCLIP.md','LICENSE-DirectML.txt','video-engine/LICENSE-FFmpeg.txt','video-engine/SOURCE-AND-NOTICES.md')) {
    if(!(Test-Path -LiteralPath (Join-Path $root $notice) -PathType Leaf)) { throw "Missing portable notice: $notice" }
}
[pscustomobject]@{version=$version;models=$models.models.Count;nativeDlls=$runtime.files.Count;videoBinaries=$videoCount;signature=(Get-AuthenticodeSignature -LiteralPath $exe).Status.ToString();exeSha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()}
