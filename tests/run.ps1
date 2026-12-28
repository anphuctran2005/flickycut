# Runs every test, those that measure nothing in processes of their own and all at once. Exits with 1 if any fails.
$ErrorActionPreference = 'Stop'
$out = Join-Path (Split-Path $PSScriptRoot) 'out'
Set-Location $out
$cases = [ordered]@{
    ffi = ''; logic = ''; core = 'core'; locks = 'locks'; hd = 'video media/fs.mp4 602 0'; ntsc = 'video media/ntsc.mp4 150 0'
    vfr = "video media/vfr_silent.mp4 $((& ffprobe -v error -count_packets -select_streams v -show_entries stream=nb_read_packets -of csv=p=0 media/vfr_silent.mp4).Trim()) 0"
    rotated = 'video media/rot90.mp4 120 3'; truncated = 'video media/truncated.mp4 0 0'; no_index = 'video media/cut_nomoov.mp4 0 0'
    audio48 = 'audio media/fs.mp4 10'; audio44 = 'audio media/ntsc.mp4 5'; silent = 'audio media/vfr_silent.mp4 0'
    pictures = 'pictures'; music = 'music'; titles = 'titles'; sync = 'sync'; voice = 'voice'; exporting = 'exporting'; joins = 'joins'; poses = 'poses'; layers = 'layers'; keyed = 'keyed'; motion = 'motion'; fx = 'fx'; helped = 'helped'
}
$running = foreach ($name in $cases.Keys) {
    $start = if ($name -eq 'ffi') { @{ FilePath = '.\probe.exe' } } elseif ($name -eq 'logic') { @{ FilePath = '.\test_logic.exe' } } elseif ($cases[$name] -eq $name -and $name -ne 'core') { @{ FilePath = '.\test_engine.exe'; ArgumentList = $name } } else { @{ FilePath = '.\test_platform.exe'; ArgumentList = $cases[$name] } }
    $p = Start-Process @start -NoNewWindow -PassThru -RedirectStandardOutput "obj\t_$name.txt"
    $null = $p.Handle
    [pscustomobject]@{ Name = $name; P = $p }
}
$failed = 0
foreach ($r in $running) {
    if (-not $r.P.WaitForExit(60000)) { $r.P.Kill(); $code = 'timeout' } else { $code = $r.P.ExitCode }
    if ($code -ne 0) { $failed++ }
    "== $($r.Name): $(if ($code -eq 0) { 'ok' } else { "FAILED ($code)" })"
    Get-Content "obj\t_$($r.Name).txt"
}
# These measure, so each runs alone.
foreach ($name in 'playing', 'joined', 'stacked', 'scrubbing', 'losing', 'light') {
    & .\test_engine.exe $name
    if ($LASTEXITCODE) { $failed++; "== ${name}: FAILED ($LASTEXITCODE)" } else { "== ${name}: ok" }
}
# What is seen and heard in the videos that it exported.
$looks = foreach ($name in 'titles', 'speeds', 'joins', 'layers', 'keys', 'motion', 'fx') {
    $p = Start-Process python "..\tests\$name.py" -NoNewWindow -PassThru -RedirectStandardOutput "obj\t_$name.py.txt"
    $null = $p.Handle
    [pscustomobject]@{ Name = $name; P = $p }
}
foreach ($r in $looks) {
    if (-not $r.P.WaitForExit(60000)) { $r.P.Kill(); $code = 'timeout' } else { $code = $r.P.ExitCode }
    Get-Content "obj\t_$($r.Name).py.txt"
    if ($code -ne 0) { $failed++ }
    "== $($r.Name).py: $(if ($code -eq 0) { 'ok' } else { "FAILED ($code)" })"
}
exit [int]($failed -gt 0)
