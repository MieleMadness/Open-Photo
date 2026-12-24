# Run one generated-photo benchmark mode and sample its CPU, memory and GPU use.
# Uses the verified local bundle. Writes only the report and optional reference.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$TestBinary,
    [ValidateSet('app-cpu', 'cpu4', 'gpu-vision', 'gpu-full')][string]$Mode = 'gpu-full',
    [ValidateRange(0, 8)][int]$Batch = 0,
    [ValidateRange(1, 8)][int]$Count = 8,
    # Created by a cpu4 run when missing. Other modes compare against it.
    [string]$Reference,
    [string]$Test = 'compare_mode',
    # Generated work in other processes for the whole measurement. Always ended here.
    [ValidateSet('none', 'cpu', 'gpu')][string]$Load = 'none',
    [ValidateRange(1, 4)][int]$LoadPrograms = 2,
    [ValidateRange(1, 8)][int]$LoadBatch = 8,
    # The gpu_benchmark program, when TestBinary is another one.
    [string]$LoadBinary = $TestBinary,
    [ValidateRange(10, 1800)][int]$TimeoutSeconds = 180
)
$ErrorActionPreference = 'Stop'
if (!$env:OPENPHOTO_GEMMA_BUNDLE) { throw 'Set OPENPHOTO_GEMMA_BUNDLE to the verified bundle.' }
$busy = Get-Process | Where-Object { $_.ProcessName -match '^(cargo|rustc|link|cl)$|^(gpu_benchmark|offline_native_ai|open_photo_lib)-' }
if ($busy) { throw "Another build or benchmark is running: $($busy.ProcessName -join ', ')" }
$loads = @(); $sampler = $null; $graphics = $null; $early = 0
function Start-Load {
    $load = [Diagnostics.Process]::new()
    $start = $load.StartInfo
    $start.FileName = (Resolve-Path -LiteralPath $LoadBinary).Path
    $start.Arguments = 'competing_load --exact --ignored --test-threads=1 --nocapture'
    $start.UseShellExecute = $false; $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true; $start.RedirectStandardOutput = $true
    $start.EnvironmentVariables['OPENPHOTO_LOAD'] = $script:Load
    $start.EnvironmentVariables['OPENPHOTO_BENCH_BATCH'] = "$LoadBatch"
    # A second limit, in case this script cannot end it.
    $start.EnvironmentVariables['OPENPHOTO_LOAD_SECONDS'] = "$([Math]::Min(1800, $TimeoutSeconds + 120))"
    [void]$load.Start()
    $load
}
$worker = [Diagnostics.Process]::new()
$info = $worker.StartInfo
$info.FileName = (Resolve-Path -LiteralPath $TestBinary).Path
$info.Arguments = "$Test --exact --ignored --test-threads=1 --nocapture"
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardOutput = $true
$info.RedirectStandardError = $true
$info.StandardOutputEncoding = [Text.Encoding]::UTF8
$info.EnvironmentVariables['OPENPHOTO_BENCH_MODE'] = $Mode
$info.EnvironmentVariables['OPENPHOTO_BENCH_BATCH'] = "$Batch"
$info.EnvironmentVariables['OPENPHOTO_BENCH_COUNT'] = "$Count"
if ($Reference) { $info.EnvironmentVariables['OPENPHOTO_BENCH_REFERENCE'] = $Reference }
$memory = [Diagnostics.PerformanceCounterCategory]::new('GPU Process Memory')
[long]$private = 0; [long]$working = 0; [long]$dedicated = 0; [long]$shared = 0
$cpu = 0.0
$processor = [Diagnostics.PerformanceCounter]::new('Processor', '% Processor Time', '_Total')
[void]$processor.NextValue()
$busyCpu = [Collections.Generic.List[double]]::new(); $allShared = [Collections.Generic.List[double]]::new()
$timer = [Diagnostics.Stopwatch]::StartNew()
$started = $false
try {
    if ($Load -ne 'none') {
        foreach ($i in 1..$LoadPrograms) {
            $loads += Start-Load
            if ($Load -eq 'cpu') { break } # One program already uses every processor.
        }
        foreach ($item in $loads) {
            # Ready means that it finished its first round.
            while ($true) {
                $line = $item.StandardOutput.ReadLineAsync()
                if (!$line.Wait(120000)) { throw 'The competing load did not start.' }
                if ($null -eq $line.Result) { throw 'The competing load ended early.' }
                if ($line.Result -match 'LOAD ready') { break }
            }
        }
    }
    if (Get-Command nvidia-smi -ErrorAction SilentlyContinue) {
        $sampler = [Diagnostics.Process]::new()
        $sampler.StartInfo.FileName = (Get-Command nvidia-smi).Source
        $sampler.StartInfo.Arguments = '--query-gpu=utilization.gpu,memory.used --format=csv,noheader,nounits -lms 500'
        $sampler.StartInfo.UseShellExecute = $false; $sampler.StartInfo.CreateNoWindow = $true
        $sampler.StartInfo.RedirectStandardOutput = $true
        [void]$sampler.Start()
        $graphics = $sampler.StandardOutput.ReadToEndAsync()
    }
    $timer.Restart(); [void]$processor.NextValue()
    [void]$worker.Start(); $started = $true
    $stdout = $worker.StandardOutput.ReadToEndAsync()
    $stderr = $worker.StandardError.ReadToEndAsync()
    while (!$worker.HasExited) {
        if ($timer.Elapsed.TotalSeconds -ge $TimeoutSeconds) { throw "Exceeded $TimeoutSeconds seconds." }
        try {
            $worker.Refresh()
            $private = [Math]::Max($private, $worker.PrivateMemorySize64)
            $working = [Math]::Max($working, $worker.PeakWorkingSet64)
            $cpu = $worker.TotalProcessorTime.TotalSeconds
        } catch { if (!$worker.HasExited) { throw } }
        $data = $memory.ReadCategory()
        [long]$d = 0; [long]$s = 0; [long]$all = 0
        foreach ($key in $data['Dedicated Usage'].Keys) {
            $all += $data['Shared Usage'][$key].RawValue
            if ($key -like "pid_$($worker.Id)_*") {
                $d += $data['Dedicated Usage'][$key].RawValue
                $s += $data['Shared Usage'][$key].RawValue
            }
        }
        $dedicated = [Math]::Max($dedicated, $d); $shared = [Math]::Max($shared, $s)
        $busyCpu.Add($processor.NextValue()); $allShared.Add($all / 1MB)
        [void]$worker.WaitForExit(100)
    }
    $worker.WaitForExit()
    $timer.Stop()
    $early = @($loads | Where-Object HasExited).Count
} finally {
    # Only ever the processes started above.
    if ($started -and !$worker.HasExited) { $worker.Kill(); $worker.WaitForExit() }
    if ($sampler -and !$sampler.HasExited) { $sampler.Kill(); $sampler.WaitForExit() }
    foreach ($item in $loads) { if (!$item.HasExited) { try { $item.StandardInput.Close() } catch { } } }
    foreach ($item in $loads) { if (!$item.WaitForExit(15000)) { $item.Kill(); $item.WaitForExit() } }
}
$text = $stdout.Result
$text -split "`n" | Where-Object { $_ -match 'RESULT |STOP |PHOTO |cycles per|prepared |stop (cpu|gpu) |steady|dedicated MiB|^test result|panicked' } | ForEach-Object { $_.Trim() }
$use = $null; $held = $null
if ($graphics) {
    $rows = @($graphics.Result -split "`n" | Where-Object { $_ -match '^\s*\d+, \d+' })
    $use = $rows | ForEach-Object { [int]($_ -split ',')[0] } | Measure-Object -Average
    $held = $rows | ForEach-Object { [int]($_ -split ',')[1] } | Measure-Object -Average -Maximum
}
$cpuUse = $busyCpu | Measure-Object -Average
'PC ' + ([ordered]@{
    load = $Load; programs = $loads.Count; loadBatch = $(if ($Load -eq 'gpu') { $LoadBatch } else { 0 })
    loadEndedEarly = $early; cpuPercent = [Math]::Round($cpuUse.Average)
    gpuPercent = $(if ($use) { [Math]::Round($use.Average) })
    gpuMiBMean = $(if ($held) { [Math]::Round($held.Average) }); gpuMiBMax = $(if ($held) { $held.Maximum })
} | ConvertTo-Json -Compress)
'SAMPLES ' + ([ordered]@{
    mode = $Mode; batch = $Batch; wallSeconds = [Math]::Round($timer.Elapsed.TotalSeconds, 1)
    cpuSeconds = [Math]::Round($cpu, 1)
    peakPrivateMiB = [Math]::Round($private / 1MB); peakWorkingSetMiB = [Math]::Round($working / 1MB)
    peakDedicatedGpuMiB = [Math]::Round($dedicated / 1MB); peakSharedGpuMiB = [Math]::Round($shared / 1MB)
    # All programs together. This grows when Windows moves data out of a full GPU.
    allSharedGpuMiBMean = [Math]::Round(($allShared | Measure-Object -Average).Average)
    allSharedGpuMiBMax = [Math]::Round(($allShared | Measure-Object -Maximum).Maximum)
} | ConvertTo-Json -Compress)
if ($early) { throw 'A competing load ended before the measurement did.' }
if ($worker.ExitCode) { $stderr.Result; throw "Benchmark failed with exit code $($worker.ExitCode)." }
