$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$cli = Join-Path $root 'target/release/engram.exe'
$daemon = Join-Path $root 'target/release/engram-daemon.exe'
$prior = $env:ENGRAM_HOME
$env:ENGRAM_HOME = Join-Path $root ('target/measurement-' + [Guid]::NewGuid())
$timer = [Diagnostics.Stopwatch]::StartNew()
$process = Start-Process -FilePath $daemon -PassThru -WindowStyle Hidden
try {
 while (!(Test-Path (Join-Path $env:ENGRAM_HOME 'session.json'))) {
   if ($timer.ElapsedMilliseconds -gt 10000 -or $process.HasExited) {throw 'Startup failed'}
   Start-Sleep -Milliseconds 5
 }
 $ready = $timer.Elapsed.TotalMilliseconds
 & $cli status | Out-Null
 if ($LASTEXITCODE -ne 0) { throw 'IPC failed' }
 $process.Refresh()
 $cpu = $process.TotalProcessorTime
 $idleTimer = [Diagnostics.Stopwatch]::StartNew()
 Start-Sleep -Seconds 12
 $process.Refresh()
 $idleMs = $idleTimer.Elapsed.TotalMilliseconds
 $usedMs = ($process.TotalProcessorTime - $cpu).TotalMilliseconds
 $resident = $process.WorkingSet64 / 1MB
 $agent = (& $cli agents add Benchmark | ConvertFrom-Json).id
 $taskId = (& $cli tasks create Sample --agent $agent | ConvertFrom-Json).id
 Start-Sleep -Milliseconds 300
 $task = (& $cli tasks get $taskId | ConvertFrom-Json).task
 if (!$task.started) {throw 'No dispatch'}
 [pscustomobject]@{OS=[Environment]::OSVersion.VersionString; LogicalCPUs=[Environment]::ProcessorCount; ReadyMilliseconds=$ready; IdleMilliseconds=$idleMs; CPUTimeMilliseconds=$usedMs; ResidentMiB=$resident; DispatchMilliseconds=$task.started - $task.created} | ConvertTo-Json
} finally {
 if (!$process.HasExited){ & $cli daemon stop | Out-Null }
 $env:ENGRAM_HOME = $prior
}
