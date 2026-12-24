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
    [ValidateRange(10, 600)][int]$TimeoutSeconds = 180
)
$ErrorActionPreference = 'Stop'
if (!$env:OPENPHOTO_GEMMA_BUNDLE) { throw 'Set OPENPHOTO_GEMMA_BUNDLE to the verified bundle.' }
$busy = Get-Process | Where-Object { $_.ProcessName -match '^(cargo|rustc|link|cl)$|^(gpu_benchmark|offline_native_ai|open_photo_lib)-' }
if ($busy) { throw "Another build or benchmark is running: $($busy.ProcessName -join ', ')" }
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
$timer = [Diagnostics.Stopwatch]::StartNew()
[void]$worker.Start()
try {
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
        [long]$d = 0; [long]$s = 0
        foreach ($key in $data['Dedicated Usage'].Keys) {
            if ($key -like "pid_$($worker.Id)_*") {
                $d += $data['Dedicated Usage'][$key].RawValue
                $s += $data['Shared Usage'][$key].RawValue
            }
        }
        $dedicated = [Math]::Max($dedicated, $d); $shared = [Math]::Max($shared, $s)
        [void]$worker.WaitForExit(100)
    }
    $worker.WaitForExit()
} finally {
    # Only ever the test process started above.
    if (!$worker.HasExited) { $worker.Kill(); $worker.WaitForExit() }
}
$text = $stdout.Result
$text -split "`n" | Where-Object { $_ -match 'RESULT |STOP |prepared |^test result|panicked' } | ForEach-Object { $_.Trim() }
if ($worker.ExitCode) { $stderr.Result; throw "Benchmark failed with exit code $($worker.ExitCode)." }
'SAMPLES ' + ([ordered]@{
    mode = $Mode; batch = $Batch; wallSeconds = [Math]::Round($timer.Elapsed.TotalSeconds, 1)
    cpuSeconds = [Math]::Round($cpu, 1)
    peakPrivateMiB = [Math]::Round($private / 1MB); peakWorkingSetMiB = [Math]::Round($working / 1MB)
    peakDedicatedGpuMiB = [Math]::Round($dedicated / 1MB); peakSharedGpuMiB = [Math]::Round($shared / 1MB)
} | ConvertTo-Json -Compress)
