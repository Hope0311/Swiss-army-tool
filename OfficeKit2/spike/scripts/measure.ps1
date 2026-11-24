# Spike measurements. Usage: powershell -File scripts/measure.ps1 -Mode cold|hotkey|auto [-Dummies]
param([ValidateSet("cold","hotkey","auto")][string]$Mode, [switch]$Dummies)
$ErrorActionPreference = "Stop"
$spike = Split-Path -Parent $PSScriptRoot
$run = Join-Path $spike "test-run"
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint fl, UIntPtr ex);
}
"@

# fresh copy of exe + modules into test-run (simulates a release install: modules next to the exe)
if (Test-Path $run) { Get-Process officekit2-spike -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1; Remove-Item $run -Recurse -Force }
New-Item -ItemType Directory $run | Out-Null
Copy-Item "$spike\src-tauri\target\release\officekit2-spike.exe" $run
Copy-Item "$spike\modules" "$run\modules" -Recurse
if ($Dummies) { node "$spike\scripts\gen-dummies.mjs" add 20 "$run\modules" | Out-Null }
$exe = "$run\officekit2-spike.exe"
$log = "$run\spike-log.txt"

function Start-App { $sw = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $exe -PassThru; return @($p, $sw) }
function Stop-App($p) { Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -eq $p.Id } | Out-Null; Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 800 }
function Descendants($rootPid) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
  $ids = @($rootPid); $grow = $true
  while ($grow) { $grow = $false; foreach ($x in $all) { if ($ids -contains $x.ParentProcessId -and -not ($ids -contains $x.ProcessId)) { $ids += $x.ProcessId; $grow = $true } } }
  return $ids
}
function Mem($rootPid) {
  $ids = Descendants $rootPid
  $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess }
  $priv = ($perf | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
  $ws = ($perf | Measure-Object WorkingSet -Sum).Sum / 1MB
  if ($script:Breakdown) { $perf | ForEach-Object { Write-Host ("    {0,-24} pid {1,-6} private {2,6:N1} MB" -f $_.Name, $_.IDProcess, ($_.WorkingSetPrivate / 1MB)) } }
  return [pscustomobject]@{ PrivateMB = [math]::Round($priv, 1); WorkingSetMB = [math]::Round($ws, 1); Procs = @($perf).Count }
}
function WaitVisible($title, $sw, $timeoutMs) {
  while ($sw.ElapsedMilliseconds -lt $timeoutMs) { $h = [W]::FindWindow([NullString]::Value, $title); if ($h -ne [IntPtr]::Zero -and [W]::IsWindowVisible($h)) { return $sw.Elapsed.TotalMilliseconds } }
  return -1
}

if ($Mode -eq "cold") {
  foreach ($i in 1..6) {
    Remove-Item $log -ErrorAction SilentlyContinue
    $p, $sw = Start-App
    $t = WaitVisible "OfficeKit2 spike" $sw 15000
    Start-Sleep 3
    $mounted = (Select-String -Path $log -Pattern "shell mounted" -ErrorAction SilentlyContinue | Select-Object -First 1).Line
    Write-Output ("run {0}: window visible after {1:N0} ms | {2}" -f $i, $t, $mounted)
    Stop-App $p
  }
}

if ($Mode -eq "hotkey") {
  $env:OK_AUTOTEST = "1"  # popup auto-hides; shell autotest runs too, harmless
  Remove-Item $log -ErrorAction SilentlyContinue
  $p, $sw = Start-App
  Start-Sleep 5
  $pop = [W]::FindWindow([NullString]::Value, "OK Popup")
  Write-Output "popup hwnd: $pop"
  $times = @()
  foreach ($i in 1..8) {
    [W]::ShowWindow($pop, 0) | Out-Null; Start-Sleep -Milliseconds 1500
    $t = [Diagnostics.Stopwatch]::StartNew()
    [W]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); [W]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [W]::keybd_event(0x4B, 0, 0, [UIntPtr]::Zero)
    $ms = -1
    while ($t.ElapsedMilliseconds -lt 3000) { if ([W]::IsWindowVisible($pop)) { $ms = $t.Elapsed.TotalMilliseconds; break } }
    [W]::keybd_event(0x4B, 0, 2, [UIntPtr]::Zero); [W]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero); [W]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
    $times += $ms
    Write-Output ("press {0}: popup visible after {1:N1} ms (external, incl. OS key delivery + poll)" -f $i, $ms)
  }
  Start-Sleep 2
  Get-Content $log | Where-Object { $_ -match "hotkey|popup" }
  Stop-App $p
}

if ($Mode -eq "auto") {
  $env:OK_AUTOTEST = "1"
  Remove-Item $log -ErrorAction SilentlyContinue
  $p, $sw = Start-App
  $done = @{}; $deadline = (Get-Date).AddSeconds(150)
  while ((Get-Date) -lt $deadline) {
    if (Test-Path $log) {
      foreach ($l in Get-Content $log -ErrorAction SilentlyContinue) {
        if ($l -match "STAGE (\S+)" -and -not $done[$Matches[1]]) {
          $stage = $Matches[1]; $done[$stage] = 1
          if ($stage -ne "done") { Start-Sleep -Milliseconds 2500; $script:Breakdown = ($stage -in @("idle","heavy-open")); $m = Mem $p.Id; Write-Output ("MEM @{0}: private {1} MB | working-set {2} MB | {3} processes | responding={4}" -f $stage, $m.PrivateMB, $m.WorkingSetMB, $m.Procs, $p.Responding) }
        }
      }
      if ($done["done"]) { break }
    }
    Start-Sleep -Milliseconds 300
  }
  Write-Output "---- log ----"
  Get-Content $log
  Stop-App $p
}
Write-Output ("exe size: {0:N2} MB" -f ((Get-Item $exe).Length / 1MB))
