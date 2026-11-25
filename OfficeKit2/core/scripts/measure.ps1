# OfficeKit 2.0 core: automated checks and measurements (Windows).
#
#   powershell -File scripts/measure.ps1 -Mode nosy            # fails (exit 1) unless every nosy check passes. Run after every Tauri upgrade.
#   powershell -File scripts/measure.ps1 -Mode auto            # memory stages, module_call speed, freeze + watchdog, idle unload
#   powershell -File scripts/measure.ps1 -Mode auto -Dummies   # same with 24 modules (scan time)
#   powershell -File scripts/measure.ps1 -Mode idle [-Popup]   # idle memory without / with the pop-up window
#   powershell -File scripts/measure.ps1 -Mode cold            # 6 cold starts
#   powershell -File scripts/measure.ps1 -Mode hotkey          # Quick Search + module pop-up hotkeys, 20,000 published items
#
# Pass -Exe to test another build. By default the "fast" profile build is used; build with
#   cargo build --profile fast --features tauri/custom-protocol     (quick)   or   npm run tauri build -- --no-bundle   (release)
# Memory = private working set (Task Manager "Details" default), summed over the app + every msedgewebview2.exe under it.
param(
  [ValidateSet("show","nosy", "auto", "idle", "cold", "hotkey")][string]$Mode = "nosy",
  [switch]$Dummies, [switch]$Popup, [string]$Exe = "", [int]$IdleSecs = 8
)
$ErrorActionPreference = "Stop"
$core = Split-Path -Parent $PSScriptRoot
$repoMods = Join-Path (Split-Path -Parent $core) "modules"
if (-not $Exe) {
  $rel = "$core\src-tauri\target\release\officekit2-core.exe"
  $fast = "$core\src-tauri\target\fast\officekit2-core.exe"
  $Exe = if ((Test-Path $rel) -and (-not (Test-Path $fast) -or (Get-Item $rel).LastWriteTime -gt (Get-Item $fast).LastWriteTime)) { $rel } else { $fast }
}
$run = Join-Path $core "test-run"
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint fl, UIntPtr ex);
}
"@

# --- a fresh "install": exe + OfficeKit2-data (portable mode) with the test modules, already approved
Get-Process officekit2-core -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 800
if (Test-Path $run) { Remove-Item $run -Recurse -Force }
New-Item -ItemType Directory "$run\OfficeKit2-data\modules" | Out-Null
Copy-Item $Exe $run
foreach ($m in "sample", "nosy", "freeze") { Copy-Item "$repoMods\$m" "$run\OfficeKit2-data\modules\$m" -Recurse }
if ($Dummies) {
  1..21 | ForEach-Object {
    $n = "dummy-{0:d2}" -f $_; $d = "$run\OfficeKit2-data\modules\$n"; New-Item -ItemType Directory $d | Out-Null
    '{"id":"' + $n + '","name":"Dummy ' + $_ + '","version":"0.1.0","api":1,"contributes":{"pages":[{"id":"main","title":"Dummy","entry":"index.html"}],"commands":[{"id":"go","title":"Dummy ' + $_ + ': go"}]}}' | Set-Content "$d\module.json" -Encoding ASCII
    '<!doctype html><title>d</title>' | Set-Content "$d\index.html" -Encoding ASCII
  }
}
$allPerms = '["clipboard","search","files:pick","files:save","notify"]'
$coreJson = '{"approvals":{"sample":{"version":"0.1.0","permissions":' + $allPerms + '},"freeze":{"version":"0.1.0","permissions":[]},"nosy":{"version":"0.1.0","permissions":["clipboard"]}},"enabled":{"sample":true,"freeze":true,"nosy":true},"idleMinutes":10}'
$coreJson | Set-Content "$run\OfficeKit2-data\core.json" -Encoding ASCII
$exe = "$run\officekit2-core.exe"
$log = "$run\OfficeKit2-data\core-log.txt"

function Start-App { $sw = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $exe -PassThru; return @($p, $sw) }
function Stop-App($p) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 800 }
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
  $web = @($perf | Where-Object { $_.Name -like "msedgewebview2*" }).Count
  return [pscustomobject]@{ PrivateMB = [math]::Round($priv, 1); Procs = @($perf).Count; WebView2 = $web }
}
function WaitVisible($title, $sw, $timeoutMs) {
  while ($sw.ElapsedMilliseconds -lt $timeoutMs) { $h = [W]::FindWindow([NullString]::Value, $title); if ($h -ne [IntPtr]::Zero -and [W]::IsWindowVisible($h)) { return $sw.Elapsed.TotalMilliseconds } }
  return -1
}
function Press($vks) {
  foreach ($k in $vks) { [W]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }
  Start-Sleep -Milliseconds 30
  foreach ($k in ($vks | Sort-Object -Descending)) { [W]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
}

if ($Mode -eq "show") {   # opens the sample module in the main window and saves a screenshot to test-run/show.png
  $env:OK_AUTOTEST = "open:sample"; $env:OK_NOPOPUP = "1"; $env:OK_HOLD = "1"
  $p, $sw = Start-App
  Start-Sleep -Seconds 7
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [Windows.Forms.SystemInformation]::VirtualScreen
  $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
  $bmp.Save("$run/show.png")
  Stop-App $p
  Write-Output "saved $run/show.png"
  exit 0
}

if ($Mode -eq "nosy") {
  $env:OK_AUTOTEST = "nosy"; $env:OK_NOPOPUP = "1"
  $p, $sw = Start-App
  $null = $p.WaitForExit(90000)
  if (-not $p.HasExited) { Stop-App $p; Write-Output "TIMEOUT: nosy never finished"; Get-Content $log; exit 1 }
  Get-Content $log | Where-Object { $_ -match "NOSY|BLOCKED|WEBVIEWS" }
  if ($p.ExitCode -eq 0) { Write-Output "nosy: ALL PASS"; exit 0 } else { Write-Output "nosy: FAILED"; exit 1 }
}

if ($Mode -eq "idle") {
  $env:OK_AUTOTEST = "idle"
  if (-not $Popup) { $env:OK_NOPOPUP = "1" }
  $p, $sw = Start-App
  Start-Sleep -Seconds 8
  foreach ($i in 1..3) { $m = Mem $p.Id; Write-Output ("idle (pop-up {0}): private {1} MB | {2} processes ({3} WebView2)" -f $(if ($Popup) { "created" } else { "not created" }), $m.PrivateMB, $m.Procs, $m.WebView2); Start-Sleep 1 }
  Get-Content $log | Where-Object { $_ -match "SCAN|SHELL|WINDOW" }
  Stop-App $p
}

if ($Mode -eq "cold") {
  foreach ($i in 1..6) {
    Remove-Item $log -ErrorAction SilentlyContinue
    $env:OK_AUTOTEST = "idle"; $env:OK_NOPOPUP = "1"
    $p, $sw = Start-App
    $t = WaitVisible "OfficeKit" $sw 15000
    Start-Sleep -Seconds 2
    $ready = (Select-String -Path $log -Pattern "SHELL-READY|WINDOW-SHOWN" -ErrorAction SilentlyContinue | ForEach-Object { $_.Line.Trim() }) -join " | "
    Write-Output ("run {0}: main window visible after {1:N0} ms (seen from outside) | {2}" -f $i, $t, $ready)
    Stop-App $p
    Remove-Item "$run\OfficeKit2-data\core-log.txt" -ErrorAction SilentlyContinue
  }
}

if ($Mode -eq "hotkey") {
  $env:OK_AUTOTEST = "search"
  $p, $sw = Start-App
  Start-Sleep -Seconds 7
  $pop = [W]::FindWindow([NullString]::Value, "OfficeKit Quick Search")
  Write-Output "pop-up window handle: $pop"
  $times = @()
  foreach ($i in 1..8) {
    [W]::ShowWindow($pop, 0) | Out-Null; Start-Sleep -Milliseconds 1500
    $t = [Diagnostics.Stopwatch]::StartNew()
    Press @(0x11, 0x12, 0x20)   # Ctrl + Alt + Space
    $ms = -1
    while ($t.ElapsedMilliseconds -lt 3000) { if ([W]::IsWindowVisible($pop)) { $ms = $t.Elapsed.TotalMilliseconds; break } }
    $times += $ms
    Write-Output ("Quick Search hotkey {0}: pop-up window visible after {1:N1} ms (seen from outside, includes key delivery and polling)" -f $i, $ms)
    if ($i -eq 1) { Start-Sleep -Seconds 4 }
  }
  $sorted = $times | Sort-Object
  Write-Output ("  median {0:N1} ms, worst {1:N1} ms" -f $sorted[3], $sorted[7])
  # the sample module's pop-up (Ctrl+Alt+S): the module page is a child webview inside the pop-up window
  foreach ($i in 1..4) {
    [W]::ShowWindow($pop, 0) | Out-Null; Start-Sleep -Milliseconds 1500
    Press @(0x11, 0x12, 0x53)   # Ctrl + Alt + S
    Start-Sleep -Milliseconds 1500
  }
  Start-Sleep -Seconds 2
  # Timings come from the app itself (HOTKEY line = key press arrived; POPUP-SHOWN = window shown; POPUP-DRAWN = results on screen)
  Get-Content $log | Where-Object { $_ -match "HOTKEY|POPUP|SEARCH|STAGE|READY|failed" }
  Stop-App $p
}

if ($Mode -eq "auto") {
  $env:OK_AUTOTEST = "full"; $env:OK_NOPOPUP = "1"; $env:OK_IDLE_SECS = "$IdleSecs"
  $p, $sw = Start-App
  $done = @{}; $deadline = (Get-Date).AddSeconds(240); $mem = @{}
  while ((Get-Date) -lt $deadline) {
    if (Test-Path $log) {
      foreach ($l in Get-Content $log -ErrorAction SilentlyContinue) {
        if ($l -match "STAGE (\S+)" -and -not $done[$Matches[1]]) {
          $stage = $Matches[1]; $done[$stage] = 1
          if ($stage -ne "done") {
            Start-Sleep -Milliseconds 1200
            $m = Mem $p.Id; $mem[$stage] = $m
            Write-Output ("MEM @{0,-14} private {1,6} MB | {2} processes ({3} WebView2) | app responding={4}" -f $stage, $m.PrivateMB, $m.Procs, $m.WebView2, $p.Responding)
          }
        }
      }
      if ($done["done"]) { break }
    }
    if ($p.HasExited) { Write-Output "!! the app exited early (exit code $($p.ExitCode))"; break }
    Start-Sleep -Milliseconds 300
  }
  Write-Output "---- core log ----"
  Get-Content $log
  if (-not $p.HasExited) { Stop-App $p }
}
Write-Output ("exe size: {0:N2} MB ({1})" -f ((Get-Item $exe).Length / 1MB), (Split-Path $Exe -Parent | Split-Path -Leaf))
