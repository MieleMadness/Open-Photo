$ErrorActionPreference='Stop'
$root=Join-Path $PSScriptRoot '../vendor/local-ai-contract'
$metadata=Get-Content -LiteralPath (Join-Path $root 'PROVENANCE.json') -Raw | ConvertFrom-Json
$expected=@('Cargo.toml','README.md','src/lib.rs')
if($metadata.source -ne 'MieleMadness/offline' -or $metadata.files.Count -ne $expected.Count) { throw 'Invalid shared AI provenance.' }
if(@(Compare-Object ($metadata.files.path | Sort-Object) ($expected | Sort-Object)).Count) { throw 'Unexpected shared AI snapshot files.' }
foreach($file in $metadata.files) {
    if($file.sha256 -cnotmatch '^[a-f0-9]{64}$') { throw 'Invalid shared AI fingerprint.' }
    $actual=(Get-FileHash -LiteralPath (Join-Path $root $file.path) -Algorithm SHA256).Hash.ToLowerInvariant()
    if($actual -cne $file.sha256) { throw "Shared AI snapshot differs from reviewed provenance: $($file.path)" }
}
Write-Output 'Shared AI snapshot fingerprints match reviewed provenance.'
