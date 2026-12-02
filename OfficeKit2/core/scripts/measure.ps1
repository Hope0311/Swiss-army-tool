# OfficeKit 2.0 core: automated checks and measurements (Windows).
#
#   powershell -File scripts/measure.ps1 -Mode nosy            # fails (exit 1) unless every nosy check passes. Run after every Tauri upgrade.
#   powershell -File scripts/measure.ps1 -Mode auto            # memory stages, module_call speed, freeze + watchdog, idle unload
#   powershell -File scripts/measure.ps1 -Mode auto -Dummies   # same with 24 modules (scan time)
#   powershell -File scripts/measure.ps1 -Mode idle [-Popup]   # idle memory without / with the pop-up window
#   powershell -File scripts/measure.ps1 -Mode cold            # 6 cold starts
#   powershell -File scripts/measure.ps1 -Mode hotkey          # Quick Search + module pop-up hotkeys, 20,000 published items
#   powershell -File scripts/measure.ps1 -Mode notes           # Notes with 1,000 generated notes: open, typing, search, pop-up, typed command, memory
#   powershell -File scripts/measure.ps1 -Mode ui              # clicks through Settings, the prompts and the not-responding dialog, with screenshots in test-run/ui-*.png
#   powershell -File scripts/measure.ps1 -Mode datadir         # moves the data folder (Settings -> General -> Change), restarts, checks the data followed
#   powershell -File scripts/measure.ps1 -Mode everyday        # Phase 3: typed commands, the four pop-ups by keyboard, 5,000 contacts, alerts (Done / Snooze / Dismiss) with Reminders closed
#   powershell -File scripts/measure.ps1 -Mode missed          # Phase 3: jobs that came due while OfficeKit was closed -> ONE grouped "You missed 4 reminders" alert after the restart
#   powershell -File scripts/measure.ps1 -Mode everyday-idle   # Phase 3: all modules installed and closed + 50 scheduled jobs: memory and CPU
#   powershell -File scripts/measure.ps1 -Mode everyday-mem    # Phase 3: memory with each of the four new modules open
#   powershell -File scripts/measure.ps1 -Mode everyday-keys   # Phase 3: really presses Ctrl+Alt+R / D / T / C and checks each one opens its own pop-up
#   powershell -File scripts/measure.ps1 -Mode everyday-click  # Phase 3: a REAL mouse click on an alert button
#   powershell -File scripts/measure.ps1 -Mode files           # Phase 4: Images and PDF run for real (drop files, press buttons, look at the saved files)
#   powershell -File scripts/measure.ps1 -Mode notes-typed     # a typed command ("n buy toner") as the very first thing after a fresh start
#
# These checks need a TEST build: the test hooks (the OK_AUTOTEST switch and the autotest*.rs checks) are compiled out of the
# normal release exe so they cannot change what the shipped app does. Build the test exe with
#   npm run tauri build -- --no-bundle --features autotest -- --target-dir target/autotest
# which this script uses first. Pass -Exe to test another build (it must also have been built with --features autotest);
# otherwise it falls back to target\release, then the "fast" profile build:
#   cargo build --profile fast --features tauri/custom-protocol,autotest
# Memory = private working set (Task Manager "Details" default), summed over the app + every msedgewebview2.exe under it.
param(
  [ValidateSet("show","nosy", "auto", "idle", "cold", "hotkey", "notes", "notes-typed", "ui", "datadir", "everyday", "missed", "everyday-idle", "everyday-mem", "everyday-keys", "everyday-click", "files", "layout")][string]$Mode = "nosy",
  [switch]$Dummies, [switch]$Popup, [string]$Exe = "", [int]$IdleSecs = 8, [int]$NoteCount = 1000, [string[]]$Extra = @()
)
$ErrorActionPreference = "Stop"
$core = Split-Path -Parent $PSScriptRoot
$repoMods = Join-Path (Split-Path -Parent $core) "modules"
if (-not $Exe) {
  $rel = "$core\src-tauri\target\release\officekit2-core.exe"
  $fast = "$core\src-tauri\target\fast\officekit2-core.exe"
  $auto = "$core\src-tauri\target\autotest\release\officekit2-core.exe"
  $Exe = if (Test-Path $auto) { $auto } elseif ((Test-Path $rel) -and (-not (Test-Path $fast) -or (Get-Item $rel).LastWriteTime -gt (Get-Item $fast).LastWriteTime)) { $rel } else { $fast }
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
foreach ($m in "sample", "nosy", "freeze", "notes", "reminders", "todo", "templates", "contacts", "images", "pdf") { Copy-Item "$repoMods\$m" "$run\OfficeKit2-data\modules\$m" -Recurse }
if ($Dummies) {
  1..21 | ForEach-Object {
    $n = "dummy-{0:d2}" -f $_; $d = "$run\OfficeKit2-data\modules\$n"; New-Item -ItemType Directory $d | Out-Null
    '{"id":"' + $n + '","name":"Dummy ' + $_ + '","version":"0.1.0","api":1,"contributes":{"pages":[{"id":"main","title":"Dummy","entry":"index.html"}],"commands":[{"id":"go","title":"Dummy ' + $_ + ': go"}]}}' | Set-Content "$d\module.json" -Encoding ASCII
    '<!doctype html><title>d</title>' | Set-Content "$d\index.html" -Encoding ASCII
  }
}
$extraApprovals = ""; $extraEnabled = ""
foreach ($x in $Extra) {   # extra module folders to try (approved, no permissions), for example a module made from the starter
  $id = Split-Path $x -Leaf; Copy-Item $x "$run\OfficeKit2-data\modules\$id" -Recurse
  $extraApprovals += ',"' + $id + '":{"version":"0.1.0","permissions":[]}'; $extraEnabled += ',"' + $id + '":true'
}
$allPerms = '["clipboard","search","files:pick","files:save","notify"]'
$ap = @{
  "sample" = $allPerms; "freeze" = "[]"; "nosy" = '["clipboard","schedule","email"]'; "notes" = '["search"]';
  "reminders" = '["schedule","search"]'; "todo" = '["schedule","search"]'; "templates" = '["clipboard","search","uses:contacts/people"]';
  "contacts" = '["clipboard","search","email","files:pick","files:save"]'; "images" = '["files:pick","files:save"]'; "pdf" = '["files:pick","files:save"]'
}
$approvals = ($ap.Keys | Sort-Object | ForEach-Object { '"' + $_ + '":{"version":"0.1.0","permissions":' + $ap[$_] + '}' }) -join ","
$enabled = (($ap.Keys | Sort-Object | ForEach-Object { '"' + $_ + '":true' }) -join ",")
$coreJson = '{"approvals":{' + $approvals + $extraApprovals + '},"enabled":{' + $enabled + $extraEnabled + '},"idleMinutes":10}'
$coreJson | Set-Content "$run\OfficeKit2-data\core.json" -Encoding ASCII
$exe = "$run\officekit2-core.exe"
$log = "$run\OfficeKit2-data\core-log.txt"

# Generated notes (for the measurements only; they live inside test-run and are deleted afterwards)
function New-Notes($dir, $n) {
  New-Item -ItemType Directory $dir -Force | Out-Null
  $words = "report budget meeting toner invoice customer project plan review draft agenda minutes call email supplier order delivery price quote contract schedule deadline team update status risk cost payment office printer paper".Split(" ")
  $rnd = New-Object Random 42
  $now = Get-Date
  $utf8 = New-Object Text.UTF8Encoding $false
  for ($i = 0; $i -lt $n; $i++) {
    $when = $now.AddMinutes(-$rnd.Next(1, 60 * 24 * 400))
    $title = (1..($rnd.Next(2, 5)) | ForEach-Object { $words[$rnd.Next($words.Count)] }) -join " "
    $lines = @("# " + $title, "")
    foreach ($l in 1..($rnd.Next(3, 20))) { $lines += ((1..($rnd.Next(6, 14)) | ForEach-Object { $words[$rnd.Next($words.Count)] }) -join " ") + "." }
    $name = ("{0:yyyy-MM-dd_HHmmss} {1}.md" -f $when, $title)
    if (Test-Path "$dir\$name") { $name = ("{0:yyyy-MM-dd_HHmmss} {1} ({2}).md" -f $when, $title, $i) }
    [IO.File]::WriteAllText("$dir\$name", ($lines -join "`n") + "`n", $utf8)
    (Get-Item "$dir\$name").LastWriteTime = $when
  }
}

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
  $showId = if ($env:SHOW_MODULE) { $env:SHOW_MODULE } else { "sample" }; $env:OK_AUTOTEST = "open:$showId"; $env:OK_NOPOPUP = "1"; $env:OK_HOLD = "1"
  $p, $sw = Start-App
  Start-Sleep -Seconds 7
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [Windows.Forms.SystemInformation]::VirtualScreen
  $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
  $bmp.Save("$run/show-$showId.png")
  Stop-App $p
  Write-Output "saved $run/show-$showId.png"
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

function Run-Staged($scenario, $filter, [switch]$withPopup) {
  $env:OK_AUTOTEST = $scenario; $env:OK_IDLE_SECS = "$IdleSecs"
  if (-not $withPopup) { $env:OK_NOPOPUP = "1" } else { Remove-Item Env:OK_NOPOPUP -ErrorAction SilentlyContinue }
  $p, $sw = Start-App
  $done = @{}; $deadline = (Get-Date).AddSeconds(300); $mem = @{}
  while ((Get-Date) -lt $deadline) {
    if (Test-Path $log) {
      foreach ($l in Get-Content $log -ErrorAction SilentlyContinue) {
        if ($l -match "STAGE (\S+)" -and -not $done[$Matches[1]]) {
          $stage = $Matches[1]; $done[$stage] = 1
          if ($stage -ne "done") {
            Start-Sleep -Milliseconds 1200
            $m = Mem $p.Id; $mem[$stage] = $m
            Write-Host ("MEM @{0,-14} private {1,6} MB | {2} processes ({3} WebView2) | app responding={4}" -f $stage, $m.PrivateMB, $m.Procs, $m.WebView2, $p.Responding)
          }
        }
      }
      if ($done["done"]) { break }
    }
    if ($p.HasExited) { Write-Host "!! the app exited early (exit code $($p.ExitCode))"; break }
    Start-Sleep -Milliseconds 300
  }
  Write-Host "---- core log ----"
  if ($filter) { Get-Content $log | Where-Object { $_ -match $filter } | Out-Host } else { Get-Content $log | Out-Host }
  if (-not $p.HasExited) { Stop-App $p }
  return $mem
}

if ($Mode -eq "auto") {
  $null = Run-Staged "full" $null
}

if ($Mode -eq "notes") {
  New-Notes "$run\OfficeKit2-data\data\notes\files" $NoteCount
  Write-Output ("generated {0} notes in {1}" -f $NoteCount, "$run\OfficeKit2-data\data\notes\files")
  $mem = Run-Staged "notes" "NOTES|ITEM-OPEN|STAGE|READY|WEBVIEWS|HEADLESS|DENIED|failed|ERROR" -withPopup
  if ($mem["idle"] -and $mem["notes-open"]) { Write-Output ("Extra memory with Notes open: {0:N1} MB (idle {1} MB -> notes open {2} MB)" -f ($mem["notes-open"].PrivateMB - $mem["idle"].PrivateMB), $mem["idle"].PrivateMB, $mem["notes-open"].PrivateMB) }
  # remove everything that was generated (the whole test-run folder is rebuilt at the next run anyway)
  Start-Sleep -Milliseconds 800
  Remove-Item "$run\OfficeKit2-data\data\notes" -Recurse -Force -ErrorAction SilentlyContinue
  Write-Output ("removed the generated notes: {0}" -f $(if (Test-Path "$run\OfficeKit2-data\data\notes") { "FAILED" } else { "done" }))
}

if ($Mode -eq "ui") {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $env:OK_AUTOTEST = "ui"; Remove-Item Env:OK_NOPOPUP -ErrorAction SilentlyContinue
  $p, $sw = Start-App
  $shots = @{}; $deadline = (Get-Date).AddSeconds(300)
  while ((Get-Date) -lt $deadline) {
    $lines = if (Test-Path $log) { Get-Content $log -ErrorAction SilentlyContinue } else { @() }
    foreach ($l in $lines) {
      if ($l -match "SHOT (\S+)" -and -not $shots[$Matches[1]]) {
        $n = $Matches[1]; $shots[$n] = 1; Start-Sleep -Milliseconds 600
        $b = [Windows.Forms.SystemInformation]::VirtualScreen
        $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
        [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
        $bmp.Save("$run\ui-$n.png"); $bmp.Dispose()
      }
    }
    if ($lines -match "UI-DONE") { break }
    if ($p.HasExited) { Write-Output "!! the app exited early (exit code $($p.ExitCode))"; break }
    Start-Sleep -Milliseconds 250
  }
  $res = Get-Content $log | Where-Object { $_ -match "\] UI " -or $_ -match "UI-INFO" }
  $res | ForEach-Object { $_.Trim() }
  $fails = @($res | Where-Object { $_ -match "UI FAIL" }).Count; $passes = @($res | Where-Object { $_ -match "UI PASS" }).Count
  Stop-App $p
  Write-Output ("ui: {0} checks passed, {1} failed. Screenshots: {2}\ui-*.png" -f $passes, $fails, $run)
  if ($fails -gt 0 -or $passes -eq 0) { exit 1 }
}

if ($Mode -eq "datadir") {
  # A normal (not portable) install with a made-up home folder, so nothing real is touched.
  Remove-Item "$run\OfficeKit2-data" -Recurse -Force
  $fakeHome = "$run\home"; $fakeApp = "$run\appdata"; $target = "$run\moved\OfficeKit2data"
  New-Item -ItemType Directory "$fakeHome\Documents\OfficeKit2\data\notes\files", $fakeApp | Out-Null
  "seed note" | Set-Content "$fakeHome\Documents\OfficeKit2\data\notes\files\seed.md"
  $env:USERPROFILE = $fakeHome; $env:APPDATA = $fakeApp; $env:OK_NOPOPUP = "1"
  $env:OK_AUTOTEST = "datadir"; $env:OK_DATADIR_TARGET = $target
  $p, $sw = Start-App; $null = $p.WaitForExit(40000)
  $loc = "$fakeApp\OfficeKit2\location.json"
  $a = Test-Path $loc; $b = Test-Path "$target\data\notes\files\seed.md"; $c = Test-Path "$fakeHome\Documents\OfficeKit2\data\notes\files\seed.md"
  Write-Output ("pointer file written: {0} | data copied to the new folder: {1} | old copy left alone: {2}" -f $a, $b, $c)
  $env:OK_AUTOTEST = "idle"
  $p, $sw = Start-App; Start-Sleep -Seconds 6
  $rootLine = Select-String -Path "$target\core-log.txt" -Pattern "ROOT" -ErrorAction SilentlyContinue | Select-Object -Last 1
  Stop-App $p
  Write-Output ("after restart: " + $rootLine.Line.Trim())
  $good = $a -and $b -and $c -and $rootLine -and ($rootLine.Line -like "*moved*OfficeKit2data*")
  Write-Output ("datadir: " + $(if ($good) { "PASS" } else { "FAIL" }))
  if (-not $good) { exit 1 }
}

if ($Mode -eq "everyday") {
  $env:OK_AUTOTEST = "everyday"; Remove-Item Env:OK_NOPOPUP -ErrorAction SilentlyContinue
  $p, $sw = Start-App
  $deadline = (Get-Date).AddSeconds(300)
  while ((Get-Date) -lt $deadline -and -not $p.HasExited) { if ((Test-Path $log) -and (Select-String -Path $log -Pattern "P3-DONE" -Quiet)) { break }; Start-Sleep -Milliseconds 400 }
  $res = Get-Content $log | Where-Object { $_ -match "\] UI (PASS|FAIL)" -or $_ -match "P3-MEASURE|P3 " }
  $res | ForEach-Object { $_.Trim() }
  $fails = @($res | Where-Object { $_ -match "UI FAIL" }).Count; $passes = @($res | Where-Object { $_ -match "UI PASS" }).Count
  Stop-App $p
  Write-Output ("everyday: {0} checks passed, {1} failed" -f $passes, $fails)
  if ($fails -gt 0 -or $passes -eq 0) { exit 1 }
}

if ($Mode -eq "files" -or $Mode -eq "layout") {
  $env:OK_AUTOTEST = if ($Mode -eq "layout") { "p4-layout" } else { "p4-files" }; Remove-Item Env:OK_NOPOPUP -ErrorAction SilentlyContinue
  $p, $sw = Start-App
  $deadline = (Get-Date).AddSeconds(400)
  while ((Get-Date) -lt $deadline -and -not $p.HasExited) { if ((Test-Path $log) -and (Select-String -Path $log -Pattern "P4-DONE" -Quiet)) { break }; Start-Sleep -Milliseconds 400 }
  $res = Get-Content $log | Where-Object { $_ -match "\] UI (PASS|FAIL)" -or $_ -match "P4 " }
  $res | ForEach-Object { $_.Trim() }
  $fails = @($res | Where-Object { $_ -match "UI FAIL" }).Count; $passes = @($res | Where-Object { $_ -match "UI PASS" }).Count
  Stop-App $p
  Write-Output ("files: {0} checks passed, {1} failed" -f $passes, $fails)
  if ($fails -gt 0 -or $passes -eq 0) { exit 1 }
}

if ($Mode -eq "missed") {
  # run 1: schedule four jobs, then quit (they are saved by OfficeKit in data\<module>\.core\schedule.json)
  $env:OK_AUTOTEST = "p3-seed"; $env:OK_NOPOPUP = "1"
  $p, $sw = Start-App; $null = $p.WaitForExit(30000)
  # while OfficeKit "was closed" the jobs came due ten minutes ago
  $past = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - 600000
  foreach ($m in "reminders", "todo") {
    $f = "$run\OfficeKit2-data\data\$m\.core\schedule.json"
    if (Test-Path $f) {
      $j = @((Get-Content $f -Raw | ConvertFrom-Json) | ForEach-Object { $_ })
      foreach ($x in $j) { $x.at = $past; $x.anchor = $past }
      (ConvertTo-Json -InputObject $j -Depth 6) | Set-Content $f -Encoding UTF8
      Write-Output ("moved {0} saved job(s) of {1} ten minutes into the past" -f $j.Count, $m)
    } else { Write-Output "!! no schedule file for $m" }
  }
  Remove-Item $log -ErrorAction SilentlyContinue
  # run 2: a restart
  $env:OK_AUTOTEST = "p3-missed"; Remove-Item Env:OK_NOPOPUP -ErrorAction SilentlyContinue
  $startEpoch = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  $p, $sw = Start-App
  $deadline = (Get-Date).AddSeconds(60)
  while ((Get-Date) -lt $deadline -and -not $p.HasExited) { if ((Test-Path $log) -and (Select-String -Path $log -Pattern "P3-DONE" -Quiet)) { break }; Start-Sleep -Milliseconds 300 }
  $res = Get-Content $log | Where-Object { $_ -match "\] UI (PASS|FAIL)" -or $_ -match "ALERT-FIRE|ALERT-DRAWN|P3 " }
  $res | ForEach-Object { $_.Trim() }
  $drawn = ($res | Where-Object { $_ -match "ALERT-DRAWN 1 epoch (\d+)" } | Select-Object -First 1)
  if ($drawn -match "epoch (\d+)") { Write-Output ("the grouped alert was on screen {0:N0} ms after OfficeKit was started" -f ([double]$Matches[1] - $startEpoch)) }
  $fails = @($res | Where-Object { $_ -match "UI FAIL" }).Count; $passes = @($res | Where-Object { $_ -match "UI PASS" }).Count
  Stop-App $p
  Write-Output ("missed: {0} checks passed, {1} failed" -f $passes, $fails)
  if ($fails -gt 0 -or $passes -eq 0) { exit 1 }
}

if ($Mode -eq "everyday-idle") {
  $env:OK_AUTOTEST = "p3-idle"; Remove-Item Env:OK_NOPOPUP -ErrorAction SilentlyContinue
  $p, $sw = Start-App
  $deadline = (Get-Date).AddSeconds(90)
  while ((Get-Date) -lt $deadline -and -not $p.HasExited) { if ((Test-Path $log) -and (Select-String -Path $log -Pattern "STAGE idle50" -Quiet)) { break }; Start-Sleep -Milliseconds 300 }
  Start-Sleep -Seconds 8
  foreach ($i in 1..3) { $m = Mem $p.Id; Write-Output ("idle with all 8 modules installed and closed + 50 scheduled jobs (pop-up created): private {0} MB | {1} processes ({2} WebView2)" -f $m.PrivateMB, $m.Procs, $m.WebView2); Start-Sleep 1 }
  # CPU: ten samples of the whole process tree, one second apart
  $ids = Descendants $p.Id; $cpu = @()
  foreach ($i in 1..10) {
    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess }
    $cpu += ($perf | Measure-Object PercentProcessorTime -Sum).Sum; Start-Sleep -Seconds 1
  }
  $sorted = $cpu | Sort-Object
  Write-Output ("CPU while idle with 50 jobs scheduled (whole process tree, 10 samples, % of one core): median {0}, worst {1}, mean {2:N1}" -f $sorted[5], $sorted[9], (($cpu | Measure-Object -Average).Average))
  Get-Content $log | Where-Object { $_ -match "P3 |HEADLESS|failed|ERROR" } | ForEach-Object { $_.Trim() }
  Stop-App $p
}

if ($Mode -eq "everyday-mem") {
  $mem = Run-Staged "p3-memory" "STAGE|READY|WEBVIEWS|failed|ERROR|P3" -withPopup
  foreach ($m in "reminders", "todo", "templates", "contacts", "contacts5000") { if ($mem["idle"] -and $mem["$m-open"]) { Write-Output ("Extra memory with {0} open: {1:N1} MB (idle {2} MB -> open {3} MB)" -f $m, ($mem["$m-open"].PrivateMB - $mem["idle"].PrivateMB), $mem["idle"].PrivateMB, $mem["$m-open"].PrivateMB) } }
}

if ($Mode -eq "everyday-keys") {
  $env:OK_AUTOTEST = "idle"; Remove-Item Env:OK_NOPOPUP -ErrorAction SilentlyContinue
  $p, $sw = Start-App
  Start-Sleep -Seconds 7
  $combos = [ordered]@{ "reminders:quick" = 0x52; "todo:quick" = 0x44; "templates:quick" = 0x54; "contacts:quick" = 0x43 }
  $bad = 0
  foreach ($k in $combos.Keys) {
    $before = @(Select-String -Path $log -Pattern "HOTKEY $k" -ErrorAction SilentlyContinue).Count
    Press @(0x11, 0x12, $combos[$k])
    Start-Sleep -Milliseconds 2200
    $after = @(Select-String -Path $log -Pattern "HOTKEY $k" -ErrorAction SilentlyContinue).Count
    $created = @(Select-String -Path $log -Pattern "POPUP-READY mod-$($k.Split(':')[0])_u_quick" -ErrorAction SilentlyContinue).Count
    $okk = ($after -gt $before) -and ($created -ge 1)
    if (-not $okk) { $bad++ }
    Write-Output ("Ctrl+Alt+{0}: {1} -> {2}" -f [char]$combos[$k], $k, $(if ($okk) { "opened its pop-up (key press seen by OfficeKit, pop-up page ready)" } else { "FAILED (hotkey seen: $($after -gt $before), pop-up ready: $created)" }))
  }
  Get-Content $log | Where-Object { $_ -match "HOTKEY|POPUP-READY|failed" } | ForEach-Object { $_.Trim() }
  Stop-App $p
  Write-Output ("everyday-keys: " + $(if ($bad -eq 0) { "PASS" } else { "FAIL" }))
  if ($bad -gt 0) { exit 1 }
}

if ($Mode -eq "everyday-click") {
  Add-Type @"
using System; using System.Runtime.InteropServices;
public class M2 { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e); }
"@
  $env:OK_AUTOTEST = "p3-click"; Remove-Item Env:OK_NOPOPUP -ErrorAction SilentlyContinue
  $p, $sw = Start-App
  $clicked = $false; $deadline = (Get-Date).AddSeconds(60)
  while ((Get-Date) -lt $deadline -and -not $p.HasExited) {
    if (-not $clicked -and (Test-Path $log)) {
      $l = Select-String -Path $log -Pattern "CLICKME (\d+) (\d+)" -ErrorAction SilentlyContinue | Select-Object -First 1
      if ($l) { $x = [int]$l.Matches[0].Groups[1].Value; $y = [int]$l.Matches[0].Groups[2].Value; [M2]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 150; [M2]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [M2]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); $clicked = $true; Write-Output "clicked at $x,$y" }
    }
    if ((Test-Path $log) -and (Select-String -Path $log -Pattern "P3-DONE" -Quiet)) { break }
    Start-Sleep -Milliseconds 200
  }
  $res = Get-Content $log | Where-Object { $_ -match "\] UI (PASS|FAIL)" }
  $res | ForEach-Object { $_.Trim() }
  Stop-App $p
  if (@($res | Where-Object { $_ -match "UI PASS" }).Count -ne 1) { Write-Output "everyday-click: FAIL"; exit 1 } else { Write-Output "everyday-click: PASS" }
}

if ($Mode -eq "notes-typed") {
  $null = Run-Staged "notes-typed" "NOTES|HEADLESS|failed|ERROR" -withPopup
  Remove-Item "$run\OfficeKit2-data\data\notes" -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Output ("exe size: {0:N2} MB ({1})" -f ((Get-Item $exe).Length / 1MB), (Split-Path $Exe -Parent | Split-Path -Leaf))
