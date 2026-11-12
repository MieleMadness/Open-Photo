param([string]$GemmaSourceDirectory=$env:OPENPHOTO_GEMMA_SOURCE_DIRECTORY,[string]$LocalModelDirectory=$env:OPENPHOTO_AI_LOCAL_MODEL_DIRECTORY,[string]$DestinationDirectory=$env:OPENPHOTO_AI_BUNDLE_STAGE,[string]$CacheDirectory,[switch]$Offline)
$ErrorActionPreference='Stop'
$env:PSModulePath=(Join-Path $PSHOME 'Modules')+';'+[Environment]::GetEnvironmentVariable('PSModulePath','Machine')
$ProgressPreference='SilentlyContinue'
$projectRoot=Split-Path $PSScriptRoot
$manifestPath=Join-Path $projectRoot 'config/ai-models.json'
$manifest=Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
if (!$DestinationDirectory) {$DestinationDirectory=Join-Path $projectRoot 'src-tauri/resources/ai-models'}
if (!$CacheDirectory) {$CacheDirectory=if($env:CARGO_TARGET_DIR){Join-Path $env:CARGO_TARGET_DIR 'ai-model-cache'}else{Join-Path $projectRoot 'src-tauri/target/ai-model-cache'}}
New-Item -ItemType Directory -Force -Path $DestinationDirectory,$CacheDirectory | Out-Null
$assets=@($manifest.models)+@($manifest.supportFiles)
$assetIndex=0
foreach ($model in $assets) {
    $assetIndex++
    $parts=$model.name.Split('/')
    if ($model.sha256 -notmatch '^[a-f0-9]{64}$' -or [IO.Path]::IsPathRooted($model.name) -or @($parts | Where-Object {$_ -notmatch '^[A-Za-z0-9._-]+$' -or $_ -eq '.' -or $_ -eq '..'}).Count) {throw 'Invalid AI bundle manifest'}
    $destination=Join-Path $DestinationDirectory $model.name
    if (Test-Path -LiteralPath $destination) {
        if ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant() -ne $model.sha256) {throw "Existing AI artifact differs; use a fresh generated destination: $($model.name)"}
        Write-Output "[AI $assetIndex/$($assets.Count)] Already verified $($model.kind)"
        continue
    }
    $source=$null
    if ($GemmaSourceDirectory -and $model.name.StartsWith('gemma2/')) {$source=Join-Path $GemmaSourceDirectory $model.name.Substring(7)}
    elseif ($LocalModelDirectory) {$source=Join-Path $LocalModelDirectory $model.name}
    if (!$source -or !(Test-Path -LiteralPath $source)) {
        $source=Join-Path $CacheDirectory $model.sha256
        if (!(Test-Path -LiteralPath $source)) {
            if ($Offline) {throw "Offline AI artifact unavailable: $($model.name)"}
            $temporary=Join-Path $CacheDirectory ($model.sha256+'.'+[guid]::NewGuid().ToString('N')+'.tmp')
            try {
                Invoke-WebRequest -Uri $model.url -OutFile $temporary -UseBasicParsing
                if ((Get-FileHash -LiteralPath $temporary -Algorithm SHA256).Hash.ToLowerInvariant() -ne $model.sha256) {throw "AI asset checksum mismatch: $($model.kind)"}
                Move-Item -LiteralPath $temporary -Destination $source
            } finally {if (Test-Path -LiteralPath $temporary) {Remove-Item -LiteralPath $temporary}}
        }
    }
    if ((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash.ToLowerInvariant() -ne $model.sha256) {throw "AI source checksum mismatch: $($model.kind)"}
    New-Item -ItemType Directory -Force -Path (Split-Path $destination) | Out-Null
    Copy-Item -LiteralPath $source -Destination $destination
    if ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant() -ne $model.sha256) {throw "Bundled AI copy failed verification: $($model.kind)"}
    Write-Output "[AI $assetIndex/$($assets.Count)] Verified $($model.kind)"
}
Copy-Item -LiteralPath $manifestPath -Destination (Join-Path $DestinationDirectory 'manifest.json') -Force
$notices=Join-Path $projectRoot 'third_party/ai'
foreach ($name in @('NOTICE.md','LICENSE-EmbeddingGemma2.txt','LICENSE-YuNet.txt','LICENSE-SFace.txt','LICENSE-PaddleOCR.txt','LICENSE-RapidOCR.txt')) {if (!(Test-Path -LiteralPath (Join-Path $notices $name))) {throw "Missing AI notice: $name"}}
Copy-Item -Path (Join-Path $notices '*') -Destination $DestinationDirectory -Force
Write-Output "Verified bundled AI assets: $($assets.Count)"
