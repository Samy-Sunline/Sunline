# Sunline performance lab: runs Darner's own unattended benchmark (scripts\bench.ps1) once per
# variant of engine switches, from the same save and route, and puts the results side by side.
# Every run uses the picture settings chosen in Sunline (the F1 menu's file) and our patches.
param(
  [Parameter(Mandatory)] [string]$Repo,
  [Parameter(Mandatory)] [string]$Exe,
  [string]$Cache = '',
  [switch]$Quick,
  [int]$Seconds = 120
)
$ErrorActionPreference = 'Continue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$Host.UI.RawUI.WindowTitle = 'Sunline - performance lab'
$root = Split-Path -Parent $PSScriptRoot
$logs = Join-Path $root 'logs'
New-Item -ItemType Directory -Force -Path $logs | Out-Null
$env:PATH = "$env:PATH;$env:USERPROFILE\.cargo\bin"
$env:DARNER_GAME_DIR = Split-Path -Parent $Exe
if ($Cache -and $Cache -ne '-') { $env:DARNER_CACHE_DIR = $Cache }
$sl = Join-Path $Repo 'nvidia-sdk\Streamline\bin\x64'
if (Test-Path $sl) { $env:DARNER_STREAMLINE_DIR = $sl }

# Our patches, as Sunline starts the game (frame generation is off in the lab: rendered frames only).
$base = @{
  DARNER_SKIP_BINK = '1'; DARNER_VRAM_STEADY = '1'; DARNER_RING_INIT_GUARD = '1'; DARNER_NEUTRAL_VIEWS = '0'
}
# The variants: what each adds to the base. The write-watch ones move the 7-8 ms a frame the
# submitting thread spends asking Windows which memory the game wrote (measured on this PC).
$variants = [ordered]@{
  'base'          = @{}
  'cap-120'       = @{ DARNER_FRAME_INTERVAL_MS = '8.333' }
  'ask-line'      = @{ DARNER_ASK_LINE = '1' }
  'ask-fast'      = @{ DARNER_ASK_FAST = '1' }
  'submit-split'  = @{ DARNER_SUBMIT_SPLIT = '1'; DARNER_PRESENT_QUEUE = '1' }
  'ask-first'     = @{ DARNER_ASK_FIRST = '1' }
  'submit-pipe'   = @{ DARNER_SUBMIT_PIPE = '1' }
  'line+fast'     = @{ DARNER_ASK_LINE = '1'; DARNER_ASK_FAST = '1' }
  'split+line'    = @{ DARNER_SUBMIT_SPLIT = '1'; DARNER_PRESENT_QUEUE = '1'; DARNER_ASK_LINE = '1' }
  'engine-fast'   = @{ DARNER_LOD_SCALE = '0.35'; DARNER_LOW_SHADOWS = '1280'; DARNER_LOW_VOLUMETRIC = '1'; DARNER_SMALL_CULL = '2.0'; DARNER_VEHICLE_LOD_BIAS = '0.5'; DARNER_GRASS_SHADOWS = '0'; DARNER_SHADOW_EXTRAS = '0' }
  # From CNF, aimed at the CPU (off in Darner, not measured yet).
  'record-8'      = @{ DARNER_RECORD_THREADS = '8' }
  'cores-fast'    = @{ DARNER_CORES = 'fast' }
  'compute-q'     = @{ DARNER_COMPUTE_QUEUE = '1' }
  'shared-alloc'  = @{ DARNER_SHARED_ALLOCATORS = '1'; DARNER_LIST_REUSE = '1' }
  'barriers'      = @{ DARNER_ENHANCED_BARRIERS = '1' }
  # Darner's own, off: work off the submitting thread (as ReVIctory's PRELUDE_ASIDE / SYNC_ASIDE).
  'send-beside'   = @{ DARNER_SEND_BESIDE = '1' }
  'pass-away'     = @{ DARNER_SEND_PASS_AWAY = '1' }
  # Clean-up without the 1.5 s stop of the card (larp dropped it on 2026-12-06).
  'sweep-ahead'   = @{ DARNER_SWEEP_AHEAD = '1' }
  'sweep-thread'  = @{ DARNER_SWEEP_OFF_THREAD = '1' }
  # Frame memory kept on the card before plain textures (as larp's tiered residency priorities).
  'vram-priority' = @{ DARNER_RESIDENCY_HIGH = '1' }
  # RAM drain (Darner's soft trim): idle pages handed back a few MB a frame.
  'ram-soft'      = @{ DARNER_RAM_TRIM = 'soft'; DARNER_RAM_TRIM_SHADER_IDLE_S = '600' }
  'ram-need'      = @{ DARNER_RAM_TRIM = 'soft'; DARNER_RAM_TRIM_FREE_MB = '4096'; DARNER_RAM_TRIM_SET_MB = '1048576'; DARNER_RAM_TRIM_SHADER_IDLE_S = '600' }
  'cnf-all'       = @{ DARNER_RECORD_THREADS = '8'; DARNER_CORES = 'fast'; DARNER_COMPUTE_QUEUE = '1'; DARNER_SHARED_ALLOCATORS = '1'; DARNER_LIST_REUSE = '1'; DARNER_ENHANCED_BARRIERS = '1' }
}
if ($Quick) {
  # Quick: the base, the CNF switches one by one and together, and the best earlier guess.
  $keep = @('base', 'record-8', 'cores-fast', 'shared-alloc', 'cnf-all', 'send-beside', 'sweep-ahead', 'vram-priority', 'ask-line')
  foreach ($k in @($variants.Keys)) { if ($keep -notcontains $k) { $variants.Remove($k) } }
}
# Walk forward, turn the camera (J/L), walk: the same steps every run, through the measured window.
$route = '5-30:W,30-32:L,32-60:W,60-62:J,62-90:W,90-92:L,92-120:W,120-122:J,122-155:W'
$bench = Join-Path $Repo 'scripts\bench.ps1'
$diag = Join-Path $Repo 'target\diag\darner.exe'

Write-Host '=== Sunline performance lab ===' -ForegroundColor Cyan
Write-Host "Runs: $($variants.Count) (+1 to warm the shaders), about $([math]::Round(($variants.Count + 1) * ($Seconds + 150) / 60)) minutes. Leave the PC alone; close other programs first."
if (-not (Test-Path $diag)) {
  Write-Host 'Building the measuring build of Darner (once, about 5-10 minutes)...' -ForegroundColor Yellow
  Push-Location $Repo
  & cargo build --locked --profile diag -p darner --features diagnostics
  $ok = $LASTEXITCODE -eq 0
  Pop-Location
  if (-not $ok) { Write-Host 'Build failed.' -ForegroundColor Red; Read-Host 'Enter to close'; exit 1 }
}
$out = Join-Path $logs ('lab-' + (Get-Date -Format 'yyyyMMdd-HHmm'))
New-Item -ItemType Directory -Force -Path $out | Out-Null

function Run-One([string]$label, [hashtable]$extra, [int]$secs) {
  $sw = @{}; foreach ($k in $base.Keys) { $sw[$k] = $base[$k] }; foreach ($k in $extra.Keys) { $sw[$k] = $extra[$k] }
  $dir = Join-Path $out $label
  Write-Host ''; Write-Host "--- $label ---" -ForegroundColor Cyan
  try {
    & $bench -Label $label -Switches $sw -Seconds $secs -Warmup 30 -Route $route -AllowMenuFile -Out $dir | Out-Host
  } catch { Write-Host "$label failed: $_" -ForegroundColor Red }
  $json = Join-Path $dir 'summary.json'
  if (Test-Path $json) { return (Get-Content -Raw $json | ConvertFrom-Json) }
  return $null
}

Run-One 'warm' @{} 60 | Out-Null
$rows = @()
foreach ($name in $variants.Keys) {
  $s = Run-One $name $variants[$name] $Seconds
  if ($s) {
    $fps = if ($s.median.fps) { [math]::Round([double]$s.median.fps, 1) } else { $null }
    $rows += [pscustomobject]@{
      variant = $name; fps = $fps; prep_ms = $s.median.prep; low1 = $s.low1_fps; p99_ms = $s.p99_ms
      pauses_min = $s.smoothness.pauses_per_min; hitches_min = $s.smoothness.hitches_per_min
      crashes = $s.crashes; notes = ($s.notes -join '; ')
    }
  } else {
    $rows += [pscustomobject]@{ variant = $name; fps = $null; prep_ms = $null; low1 = $null; p99_ms = $null; pauses_min = $null; hitches_min = $null; crashes = $null; notes = 'no result (see its folder)' }
  }
  $rows | Export-Csv -NoTypeInformation -Encoding UTF8 (Join-Path $out 'results.csv')
}
$baseFps = ($rows | Where-Object variant -eq 'base').fps
$md = @('| variant | fps | vs base | submit prep ms | 1% low | p99 ms | pauses/min | hitches/min | crashes |', '|---|---|---|---|---|---|---|---|---|')
foreach ($r in $rows) {
  $vs = if ($baseFps -and $r.fps) { '{0:+0.0;-0.0}%' -f ((($r.fps / $baseFps) - 1) * 100) } else { '' }
  $md += "| $($r.variant) | $($r.fps) | $vs | $($r.prep_ms) | $($r.low1) | $($r.p99_ms) | $($r.pauses_min) | $($r.hitches_min) | $($r.crashes) |"
}
$md | Set-Content -Encoding UTF8 (Join-Path $out 'results.md')
$md | Set-Content -Encoding UTF8 (Join-Path $logs 'lab-results.md')
Write-Host ''; Write-Host '=== Results ===' -ForegroundColor Green
$md | ForEach-Object { Write-Host $_ }
Write-Host ''; Write-Host "Saved: $out\results.md (and logs\lab-results.md)"
Read-Host 'Enter to close'
