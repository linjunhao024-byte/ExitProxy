param(
  [Parameter(Mandatory = $true)]
  [string]$ExePath,
  [int[]]$Nodes = @(260, 1000),
  [int]$IdleSeconds = 30,
  [int]$SettleSeconds = 6,
  [string]$FixtureRoot = "",
  [string]$OutputPath = "",
  [string]$Python = "python"
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($FixtureRoot)) {
  $FixtureRoot = Join-Path $env:TEMP "gatedock-bench-fixtures"
}
if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) {
  throw "GateDock executable not found: $ExePath"
}
$ExePath = (Resolve-Path -LiteralPath $ExePath).Path

function Get-DescendantProcessIds {
  param([int]$RootPid)
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name
  $byParent = @{}
  foreach ($p in $all) {
    $parent = [int]$p.ParentProcessId
    if (-not $byParent.ContainsKey($parent)) { $byParent[$parent] = New-Object System.Collections.Generic.List[int] }
    $byParent[$parent].Add([int]$p.ProcessId)
  }
  $result = New-Object System.Collections.Generic.List[int]
  $queue = New-Object System.Collections.Generic.Queue[int]
  $queue.Enqueue($RootPid)
  $seen = New-Object System.Collections.Generic.HashSet[int]
  [void]$seen.Add($RootPid)
  while ($queue.Count -gt 0) {
    $pidValue = $queue.Dequeue()
    $result.Add($pidValue)
    if ($byParent.ContainsKey($pidValue)) {
      foreach ($child in $byParent[$pidValue]) {
        if ($seen.Add($child)) { $queue.Enqueue($child) }
      }
    }
  }
  return $result
}

function Get-TreeMetrics {
  param([int[]]$ProcessIds)
  $workingSet = 0L
  $privateBytes = 0L
  $cpuMs = 0.0
  $count = 0
  foreach ($id in $ProcessIds) {
    $proc = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($null -eq $proc) { continue }
    $count += 1
    $workingSet += $proc.WorkingSet64
    $privateBytes += $proc.PrivateMemorySize64
    $cpuMs += $proc.TotalProcessorTime.TotalMilliseconds
  }
  return [pscustomobject]@{
    processCount = $count
    workingSetMb = [math]::Round($workingSet / 1MB, 2)
    privateMemoryMb = [math]::Round($privateBytes / 1MB, 2)
    cpuTimeMs = [math]::Round($cpuMs, 2)
  }
}

$results = @()
foreach ($nodeCount in $Nodes) {
  $fixtureDir = Join-Path $FixtureRoot ("fixture-{0}" -f $nodeCount)
  if (Test-Path -LiteralPath $fixtureDir) { Remove-Item -LiteralPath $fixtureDir -Recurse -Force }
  & $Python (Join-Path $repoRoot "scripts\make-v2rayn-fixture.py") $fixtureDir --nodes $nodeCount | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "Fixture generation failed for $nodeCount nodes" }

  $configDir = Join-Path $FixtureRoot ("config-{0}" -f $nodeCount)
  if (Test-Path -LiteralPath $configDir) { Remove-Item -LiteralPath $configDir -Recurse -Force }
  New-Item -ItemType Directory -Path $configDir -Force | Out-Null
  $settings = @{ v2raynPath = $fixtureDir } | ConvertTo-Json -Depth 4
  [IO.File]::WriteAllText((Join-Path $configDir "settings.json"), $settings, (New-Object Text.UTF8Encoding($false)))

  $autoExitMs = ($SettleSeconds + $IdleSeconds + 6) * 1000
  $oldConfigDir = $env:GATEDOCK_CONFIG_DIR
  $oldAutoExit = $env:GATEDOCK_AUTO_EXIT_MS
  $proc = $null
  try {
    $env:GATEDOCK_CONFIG_DIR = $configDir
    $env:GATEDOCK_AUTO_EXIT_MS = [string]$autoExitMs
    $stopwatch = [System.Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath $ExePath -PassThru -WorkingDirectory (Split-Path -Parent $ExePath)
    $coldStartMs = $null
    while ($stopwatch.ElapsedMilliseconds -lt 25000) {
      if ($proc.HasExited) { break }
      $proc.Refresh()
      if ($proc.MainWindowHandle -ne [IntPtr]::Zero) {
        $coldStartMs = $stopwatch.ElapsedMilliseconds
        break
      }
      Start-Sleep -Milliseconds 50
    }
    if ($null -eq $coldStartMs) { throw "Main window did not appear within 25s for $nodeCount nodes" }
    try { [void]$proc.WaitForInputIdle(5000) } catch {}
    $readyMs = $stopwatch.ElapsedMilliseconds

    Start-Sleep -Seconds $SettleSeconds
    $pids = @(Get-DescendantProcessIds -RootPid $proc.Id)
    $before = Get-TreeMetrics -ProcessIds $pids

    Start-Sleep -Seconds $IdleSeconds
    $after = Get-TreeMetrics -ProcessIds $pids

    $elapsedMs = $IdleSeconds * 1000.0
    $cpuDelta = [math]::Max(0.0, $after.cpuTimeMs - $before.cpuTimeMs)
    $oneCorePercent = [math]::Round(($cpuDelta / $elapsedMs) * 100.0, 3)
    $logicalCpus = [Environment]::ProcessorCount

    if (-not $proc.WaitForExit(15000)) {
      throw "Benchmark process did not exit within 15s after auto-exit deadline"
    }
    $exitCode = $proc.ExitCode
    $item = [ordered]@{
      nodes = $nodeCount
      exeBytes = (Get-Item -LiteralPath $ExePath).Length
      exeSha256 = (Get-FileHash -LiteralPath $ExePath -Algorithm SHA256).Hash.ToLowerInvariant()
      coldStartToWindowMs = $coldStartMs
      readyMs = $readyMs
      settleSeconds = $SettleSeconds
      idleSeconds = $IdleSeconds
      workingSetMb = $before.workingSetMb
      privateMemoryMb = $before.privateMemoryMb
      processCount = $before.processCount
      idleWindowWorkingSetMb = $after.workingSetMb
      idleCpuTimeMs = [math]::Round($cpuDelta, 2)
      idleCpuPercentOneCore = $oneCorePercent
      idleCpuPercentAllCores = [math]::Round($oneCorePercent / [math]::Max(1, $logicalCpus), 3)
      exitCode = $exitCode
    }
    $results += [pscustomobject]$item
    Write-Output ("nodes={0} coldStart={1}ms ready={2}ms workingSet={3}MB private={4}MB idleCpu={5}%/oneCore exit={6}" -f $nodeCount, $coldStartMs, $readyMs, $before.workingSetMb, $before.privateMemoryMb, $oneCorePercent, $exitCode)
  } finally {
    if ($null -ne $oldConfigDir) { $env:GATEDOCK_CONFIG_DIR = $oldConfigDir } else { Remove-Item Env:GATEDOCK_CONFIG_DIR -ErrorAction SilentlyContinue }
    if ($null -ne $oldAutoExit) { $env:GATEDOCK_AUTO_EXIT_MS = $oldAutoExit } else { Remove-Item Env:GATEDOCK_AUTO_EXIT_MS -ErrorAction SilentlyContinue }
    if ($null -ne $proc -and -not $proc.HasExited) {
      Write-Warning "Benchmark process $($proc.Id) is still running; waiting for its scheduled exit instead of terminating it."
      [void]$proc.WaitForExit(15000)
    }
  }
}

$report = [ordered]@{
  generatedAt = (Get-Date).ToString("o")
  machine = [ordered]@{
    os = [Environment]::OSVersion.VersionString
    logicalProcessors = [Environment]::ProcessorCount
    processor = $env:PROCESSOR_IDENTIFIER
    totalMemoryMb = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1MB, 0)
  }
  exe = [IO.Path]::GetFileName($ExePath)
  results = $results
}
$json = $report | ConvertTo-Json -Depth 6
if (-not [string]::IsNullOrWhiteSpace($OutputPath)) {
  $dir = Split-Path -Parent $OutputPath
  if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
  [IO.File]::WriteAllText($OutputPath, $json, (New-Object Text.UTF8Encoding($false)))
  Write-Output "Report written: $OutputPath"
} else {
  Write-Output $json
}