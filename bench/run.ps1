# Size and speed of c64_go against rust64 (../c64_rust) and oscar64.
#
# Sizes: every example that exists on all three sides, as a .prg
# (c64_go build, cargo c64 build --release, oscar64 -Os).
# Speed: pi, mandelbrot, julia and drawing with their work measured by
# CIA 2's timers (timer A counts cycles, timer B its underflows). The
# timed programs are bench/<name> here, the examples with the feature
# `timed` (and bench/drawing/rust64-timed) in c64_rust, and the C ports in
# c64_rust/bench with -dTIMED. They run in mimic-headless; the printed
# numbers are read back from the snapshot of the screen. The checksum must
# be the same in every row of a program.
#
#   pwsh bench/run.ps1              everything
#   pwsh bench/run.ps1 -GoOnly      only the c64_go column (no Rust, no oscar64)
#
# Tools (override with the environment variables):
#   C64GO_RAT, C64GO_MIMIC_HEADLESS, C64GO_ROM_DIR   as for the tests
#   RUST64_REPO      the c64_rust checkout          (default: ../c64_rust)
#   OSCAR64          oscar64.exe                    (default: on the PATH)
#   node             reads the snapshots (c64_rust/bench/drawing/screen.js)
param([switch]$GoOnly)

$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repo = Resolve-Path "$here\.."
$go = "$repo\target\release\c64_go.exe"
$rat = if ($env:C64GO_RAT) { $env:C64GO_RAT } else { "$repo\..\rat\target\release\rat.exe" }
$mimic = if ($env:C64GO_MIMIC_HEADLESS) { $env:C64GO_MIMIC_HEADLESS } else { "$repo\..\mimic\target\release\mimic-headless.exe" }
$roms = if ($env:C64GO_ROM_DIR) { $env:C64GO_ROM_DIR } else { "$HOME\.mimic\roms" }
$rust = if ($env:RUST64_REPO) { $env:RUST64_REPO } else { "$repo\..\c64_rust" }
$oscar = if ($env:OSCAR64) { $env:OSCAR64 } else { 'oscar64' }
$cargoC64 = "$rust\target\release\cargo-c64.exe"
$chargen = Get-ChildItem "$roms\c64\chargen*" | Select-Object -First 1
$screen = "$rust\bench\drawing\screen.js"
$out = "$here\out"
New-Item -ItemType Directory -Force $out | Out-Null

Push-Location $repo
cargo build --release 2>&1 | Out-Null
Pop-Location

function Build-Go($dir, $name) {
    $prg = "$out\go-$name.prg"
    & $go build -rat $rat -o $prg $dir 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "c64_go build failed for $dir" }
    $prg
}

function Build-Rust($dir, $name, $features) {
    $a = if ($features) { @('--features', $features) } else { @() }
    Push-Location $dir
    & $cargoC64 build --release @a 2>&1 | Out-Null
    $ok = $LASTEXITCODE -eq 0
    Pop-Location
    if (-not $ok) { throw "cargo c64 build failed in $dir" }
    $prg = Get-ChildItem "$dir\target\mos-c64\release\*.prg" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    $copy = "$out\rust-$name.prg"
    Copy-Item $prg.FullName $copy -Force
    $copy
}

function Build-Oscar($source, $name, $defs) {
    $prg = "$out\oscar-$name.prg"
    & $oscar -Os @defs "-o=$prg" $source 2>&1 | Out-Null
    $prg
}

function Pct($a, $b) {
    if (-not $b) { return '' }
    $p = [math]::Round(($a - $b) * 100 / $b)
    if ($p -lt 0) { "$(-$p)% smaller" } elseif ($p -gt 0) { "$p% larger" } else { 'the same' }
}

# ---- sizes ----
$sources = [ordered]@{
    border     = 'examples\oscar64\border.c'
    hello      = 'examples\oscar64\hello.c'
    joystick   = 'examples\oscar64\joystick.c'
    ui         = 'examples\oscar64\ui.c'
    music      = 'examples\oscar64\music.c'
    sprites    = 'examples\oscar64\sprites.c'
    rasterbars = 'rasterbars\oscar64\rasterbars.c'
    scroller   = 'scroller\oscar64\scroller.c'
    drawing    = 'drawing\oscar64\drawing.c'
    diagonal   = 'diagonal\oscar64\diagonal.c'
    mandelbrot = 'math\oscar64\mandelbrot.c'
    julia      = 'math\oscar64\julia.c'
    pi         = 'math\oscar64\pi.c'
    dir        = 'examples\oscar64\dir.c'
    sd2iec     = 'examples\oscar64\sd2iec.c'
    cube3d     = $null
    perspective = $null
    icosahedron = $null
    uci        = $null
    wic64      = $null
}
"== size of the examples (.prg bytes)"
"{0,-12} {1,7} {2,7} {3,8}   {4,-22} {5}" -f 'example', 'c64_go', 'rust64', 'oscar64', 'c64_go against rust64', 'against oscar64 -Os'
$total = @(0, 0, 0)
$totalAll = @(0, 0)
foreach ($name in $sources.Keys) {
    $g = (Get-Item (Build-Go "$repo\examples\$name" $name)).Length
    $r = $null; $o = $null
    if (-not $GoOnly) {
        $r = (Get-Item (Build-Rust "$rust\examples\$name" $name $null)).Length
        if ($sources[$name]) { $o = (Get-Item (Build-Oscar "$rust\bench\$($sources[$name])" $name @())).Length }
    }
    if ($o) { $total[0] += $g; $total[1] += $r; $total[2] += $o }
    $totalAll[0] += $g; $totalAll[1] += $r
    "{0,-12} {1,7} {2,7} {3,8}   {4,-22} {5}" -f $name, $g, $r, $o, (Pct $g $r), (Pct $g $o)
}
"{0,-12} {1,7} {2,7} {3,8}   {4,-22} {5}" -f 'with C port', $total[0], $total[1], $total[2], (Pct $total[0] $total[1]), (Pct $total[0] $total[2])
"{0,-12} {1,7} {2,7} {3,8}   {4,-22}" -f 'all', $totalAll[0], $totalAll[1], '', (Pct $totalAll[0] $totalAll[1])

# ---- speed ----
# name, frames to run, the value that is the time, the value that is the checksum
$timed = @(
    @{ Name = 'pi'; Frames = 1500; Time = 'TIME'; Sum = 'SUM'; C = 'math\oscar64\pi.c' }
    @{ Name = 'mandelbrot'; Frames = 3000; Time = 'TIME'; Sum = 'SUM'; C = 'math\oscar64\mandelbrot.c' }
    @{ Name = 'julia'; Frames = 3000; Time = 'TIME'; Sum = 'SUM'; C = 'math\oscar64\julia.c' }
    @{ Name = 'drawing'; Frames = 900; Time = 'TOTAL'; Sum = $null; C = 'drawing\oscar64\drawing.c' }
)
$runs = foreach ($t in $timed) {
    $n = $t.Name
    [pscustomobject]@{ Name = $n; Build = 'c64_go'; Prg = (Build-Go "$here\$n" "$n-timed"); T = $t }
    if (-not $GoOnly) {
        $rprg = if ($n -eq 'drawing') { Build-Rust "$rust\bench\drawing\rust64-timed" "$n-timed" $null } else { Build-Rust "$rust\examples\$n" "$n-timed" 'timed' }
        [pscustomobject]@{ Name = $n; Build = 'rust64'; Prg = $rprg; T = $t }
        [pscustomobject]@{ Name = $n; Build = 'oscar64 -Os'; Prg = (Build-Oscar "$rust\bench\$($t.C)" "$n-timed" @('-dTIMED')); T = $t }
    }
}
if (-not $GoOnly) {
    # leave the Rust examples as a plain build makes them
    foreach ($t in $timed | Where-Object { $_.Name -ne 'drawing' }) {
        Push-Location "$rust\examples\$($t.Name)"; & $cargoC64 build --release 2>&1 | Out-Null; Pop-Location
    }
}
$results = $runs | ForEach-Object -ThrottleLimit 8 -Parallel {
    $png = [IO.Path]::ChangeExtension($_.Prg, '.png')
    & $using:mimic --machine c64 --rom-dir $using:roms --autostart --frames $_.T.Frames --prg $_.Prg --snapshot $png 2>&1 | Out-Null
    $text = node $using:screen $using:chargen.FullName $png
    $values = @{}
    foreach ($m in ($text | Select-String '^\s*([A-Z]+) (\d+)\s*$')) {
        $values[$m.Matches[0].Groups[1].Value] = [long]$m.Matches[0].Groups[2].Value
    }
    $detail = if ($_.Name -eq 'drawing') { 'setup {0}, lines {1}, rect {2}, circles {3}, cells {4}' -f $values['SETUP'], $values['LINES'], $values['RECT'], $values['CIRCLES'], $values['CELLS'] } else { '' }
    [pscustomobject]@{ Name = $_.Name; Build = $_.Build; Time = $values[$_.T.Time]; Sum = if ($_.T.Sum) { $values[$_.T.Sum] } else { $null }; Detail = $detail }
}
""
"== speed (CPU cycles of the measured work; less is better)"
"{0,-12} {1,-12} {2,12} {3,10}   {4}" -f 'program', 'build', 'cycles', 'checksum', 'c64_go needs'
foreach ($t in $timed) {
    $mine = ($results | Where-Object { $_.Name -eq $t.Name -and $_.Build -eq 'c64_go' }).Time
    foreach ($build in 'c64_go', 'rust64', 'oscar64 -Os') {
        $r = $results | Where-Object { $_.Name -eq $t.Name -and $_.Build -eq $build }
        if (-not $r) { continue }
        $word = ''
        if ($build -ne 'c64_go' -and $r.Time -and $mine) {
            $p = [math]::Round(($mine - $r.Time) * 1000 / $r.Time) / 10
            $word = if ($p -lt 0) { "$(-$p)% fewer" } elseif ($p -gt 0) { "$p% more" } else { 'the same' }
        }
        "{0,-12} {1,-12} {2,12} {3,10}   {4}" -f $t.Name, $build, $r.Time, $r.Sum, $word
        if ($r.Detail) { "             $($r.Detail)" }
    }
}
