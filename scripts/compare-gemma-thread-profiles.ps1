#Requires -Version 7.0
param([Parameter(Mandatory=$true)][ValidateCount(3,3)][string[]]$RunDirectories)
$ErrorActionPreference='Stop'
$runs=@(foreach ($directory in $RunDirectories) {
    [pscustomobject]@{report=(Get-Content -Raw -LiteralPath (Join-Path $directory 'phase-profile.json') | ConvertFrom-Json); invocation=(Get-Content -Raw -LiteralPath (Join-Path $directory 'invocation.json') | ConvertFrom-Json)}
}) | Sort-Object {$_.report.intraThreads}
if ((@($runs.report.intraThreads) -join ',') -ne '1,2,4') {throw 'Require one completed run each for 1, 2 and 4 threads.'}
$baseline=$runs[0]
$names=@($baseline.invocation.sourceSha256.PSObject.Properties.Name)
$summary=@(foreach ($run in $runs) {
    $r=$run.report; $inv=$run.invocation
    if ($r.schema -ne 2 -or $r.device -ne 'cpu' -or !$r.syntheticOnly -or !$r.bundleReverified -or $r.releaseBenchmark -or $r.maxRepeatDelta -ge 1e-5) {throw 'Incomplete or unsupported profile.'}
    if ($r.imageEncodes -ne 6 -or $r.queryEncodes -ne 9 -or (@($r.cases.index) -join ',') -ne '0,1,2') {throw 'Workload mismatch.'}
    if ($r.key -ne $baseline.report.key -or $r.appVersion -ne $baseline.report.appVersion -or $r.buildLabel -ne 'optimized-hotpaths-test' -or $inv.variant -ne $r.buildLabel -or $inv.intraThreads -ne $r.intraThreads -or $inv.logicalProcessors -ne $baseline.invocation.logicalProcessors) {throw 'Model, build, machine or thread metadata mismatch.'}
    if (@(Compare-Object $names @($inv.sourceSha256.PSObject.Properties.Name)).Count) {throw 'Source scope mismatch.'}
    foreach ($name in $names) {if ($inv.sourceSha256.$name -ne $baseline.invocation.sourceSha256.$name) {throw ('Source mismatch: '+$name)}}
    if (($inv.configuredOptimizationOverrides -join '|') -ne ($baseline.invocation.configuredOptimizationOverrides -join '|')) {throw 'Optimization overrides differ.'}
    $maxDelta=0.0; $minCosine=1.0
    for ($case=0; $case -lt 3; $case++) {
        $a=$r.cases[$case]; $b=$baseline.report.cases[$case]
        if ($a.rgbSha256 -ne $b.rgbSha256 -or $a.width -ne $b.width -or $a.height -ne $b.height) {throw 'Fixture mismatch.'}
        foreach ($kind in @('image','query')) {
            if ($a.$kind.Count -ne 512 -or $b.$kind.Count -ne 512) {throw 'Embedding dimensions differ.'}
            $dot=0.0; $normA=0.0; $normB=0.0
            for ($i=0; $i -lt 512; $i++) {
                $x=[double]$a.$kind[$i]; $y=[double]$b.$kind[$i]
                if (![double]::IsFinite($x) -or ![double]::IsFinite($y)) {throw 'Nonfinite embedding.'}
                $maxDelta=[math]::Max($maxDelta,[math]::Abs($x-$y)); $dot+=$x*$y; $normA+=$x*$x; $normB+=$y*$y
            }
            if ([math]::Abs([math]::Sqrt($normA)-1) -gt 1e-5 -or [math]::Abs([math]::Sqrt($normB)-1) -gt 1e-5) {throw 'Non-normalized embedding.'}
            $minCosine=[math]::Min($minCosine,$dot/[math]::Sqrt($normA*$normB))
        }
    }
    if ($maxDelta -gt 1e-5 -or $minCosine -lt .9999) {throw 'Cross-thread vector parity failed.'}
    foreach ($step in $r.steps) {
        foreach ($field in @('workingSetBytes','privateBytes','processPeakWorkingSetBytes')) {
            $value=$step.memory.$field
            if ($null -eq $value -or ![double]::IsFinite([double]$value) -or [double]$value -le 0) {throw 'Missing Windows phase/memory evidence.'}
        }
    }
    $images=@($r.steps | Where-Object phase -eq 'image')
    $queries=@($r.steps | Where-Object phase -eq 'query')
    $final=@($r.steps | Where-Object phase -eq 'query-session-dropped')
    if ($images.Count -ne 6 -or $queries.Count -ne 6 -or $final.Count -ne 1 -or !$final[0].memory) {throw 'Missing Windows phase/memory evidence.'}
    [ordered]@{intraThreads=$r.intraThreads;meanImageMs=($images | Measure-Object milliseconds -Average).Average;meanVisionMs=($images.stages | Measure-Object vision_stage_ms -Average).Average;meanQueryMs=($queries | Measure-Object milliseconds -Average).Average;peakWorkingSetBytes=($r.steps.memory | Measure-Object processPeakWorkingSetBytes -Maximum).Maximum;finalWorkingSetBytes=$final[0].memory.workingSetBytes;finalPrivateBytes=$final[0].memory.privateBytes;maxComponentDelta=$maxDelta;minCosine=$minCosine}
})
[ordered]@{schema=1;kind='native-gemma-thread-comparison';logicalProcessors=$baseline.invocation.logicalProcessors;modelKey=$baseline.report.key;sourceHashesMatched=$true;fixtureHashesMatched=$true;parityPassed=$true;results=$summary;releaseBenchmark=$false;resourceAcceptance='unresolved';shippingIntraThreads=1} | ConvertTo-Json -Depth 8
