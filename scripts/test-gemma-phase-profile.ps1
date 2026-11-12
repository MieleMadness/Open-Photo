#Requires -Version 7.0
param(
    [Parameter(Mandatory=$true)][string]$BundleDirectory,
    [Parameter(Mandatory=$true)][string]$OutputDirectory,
    [ValidateSet('ordinary-test','optimized-hotpaths-test')][string]$Variant='ordinary-test',
    [ValidateSet(1,2,4)][int]$IntraThreads=1
)
$ErrorActionPreference='Stop'
$projectRoot=Split-Path $PSScriptRoot
if (!$env:CARGO_TARGET_DIR) { throw 'Set CARGO_TARGET_DIR to the chosen generated-build location first.' }
$bundle=(Resolve-Path -LiteralPath $BundleDirectory).ProviderPath.TrimEnd('\','/')
$parent=(Resolve-Path -LiteralPath (Split-Path -Parent ([IO.Path]::GetFullPath($OutputDirectory)))).ProviderPath
foreach ($directory in @($bundle,$parent)) {
    $cursor=$directory
    while ($cursor) {
        $item=Get-Item -LiteralPath $cursor -Force
        if (!$item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Use ordinary directories without linked ancestors for models and reports.' }
        $ancestor=[IO.Directory]::GetParent($cursor)
        $cursor=if ($ancestor) { $ancestor.FullName } else { $null }
    }
}
$output=Join-Path $parent (Split-Path -Leaf ([IO.Path]::GetFullPath($OutputDirectory)))
if ($output.Equals($bundle,[StringComparison]::OrdinalIgnoreCase) -or $output.StartsWith($bundle+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)) { throw 'Reports must be outside the model directory.' }
if (Test-Path -LiteralPath $output) { throw 'Choose a new output directory; previous evidence will not be overwritten.' }
New-Item -ItemType Directory -Path $output | Out-Null
$arguments=@('test','--offline','--manifest-path',(Join-Path $projectRoot 'src-tauri/Cargo.toml'),'--lib')
$overrides=@()
if ($Variant -eq 'optimized-hotpaths-test') {
    $overrides=@('profile.test.package.open-photo.opt-level=2','profile.test.package.miele-photo-ai-core.opt-level=2','profile.test.package.miele-photo-ai-native.opt-level=2','profile.test.package.sha2.opt-level=3','profile.test.package.image.opt-level=3','profile.test.package.tokenizers.opt-level=3','profile.test.package.serde_json.opt-level=3')
    foreach ($item in $overrides) { $arguments+=@('--config',$item) }
}
$arguments+=@('ai_gemma::profile_tests::native_cpu_phase_profile','--','--ignored','--exact','--test-threads=1','--nocapture')
$sources=@('src-tauri/src/ai_gemma.rs','src-tauri/src/ai_gemma_profile_tests.rs','src-tauri/src/ai_gemma_lifetime_tests.rs','src-tauri/src/ai_runtime.rs','src-tauri/Cargo.lock','crates/miele-photo-ai-native/models/gemma-models.json','crates/miele-photo-ai-core/Cargo.toml','crates/miele-photo-ai-core/src/lib.rs','crates/miele-photo-ai-native/Cargo.toml','crates/miele-photo-ai-native/src/lib.rs')
$hashes=@{}
foreach ($source in $sources) { $hashes[$source]=(Get-FileHash -LiteralPath (Join-Path $projectRoot $source) -Algorithm SHA256).Hash.ToLowerInvariant() }
$metadata=[ordered]@{variant=$Variant;intraThreads=$IntraThreads;logicalProcessors=[Environment]::ProcessorCount;cargoArguments=$arguments;configuredOptimizationOverrides=$overrides;sourceSha256=$hashes;bundleDirectory=$bundle;targetDirectory=$env:CARGO_TARGET_DIR;releaseBenchmark=$false;syntheticOnly=$true}
$metadata | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $output 'invocation.json') -Encoding utf8
$previousBundle=$env:OPENPHOTO_GEMMA_BUNDLE
$previousOutput=$env:OPENPHOTO_GEMMA_PHASE_OUTPUT
$previousLabel=$env:OPENPHOTO_GEMMA_PROFILE_LABEL
$previousThreads=$env:OPENPHOTO_GEMMA_PROFILE_THREADS
try {
    $env:OPENPHOTO_GEMMA_BUNDLE=$bundle
    $env:OPENPHOTO_GEMMA_PHASE_OUTPUT=Join-Path $output 'phase-profile.json'
    $env:OPENPHOTO_GEMMA_PROFILE_LABEL=$Variant
    $env:OPENPHOTO_GEMMA_PROFILE_THREADS=[string]$IntraThreads
    & cargo @arguments 2>&1 | Tee-Object -FilePath (Join-Path $output 'test.log')
    if ($LASTEXITCODE -ne 0) { throw "Native phase probe failed: $LASTEXITCODE" }
    if (!(Test-Path -LiteralPath $env:OPENPHOTO_GEMMA_PHASE_OUTPUT)) { throw 'Native probe did not publish its report.' }
} finally {
    $env:OPENPHOTO_GEMMA_BUNDLE=$previousBundle
    $env:OPENPHOTO_GEMMA_PHASE_OUTPUT=$previousOutput
    $env:OPENPHOTO_GEMMA_PROFILE_LABEL=$previousLabel
    $env:OPENPHOTO_GEMMA_PROFILE_THREADS=$previousThreads
}
