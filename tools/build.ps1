# Builds out\fc_platform.dll and out\flickycut.exe, and their tests.
param([switch]$DllOnly)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$dev = Join-Path $env:LOCALAPPDATA 'FlickyCut-dev'
$cxx = Join-Path $dev 'llvm-mingw-20261215-ucrt-x86_64\bin\x86_64-w64-mingw32-clang++.exe'
$rc  = Join-Path $dev 'llvm-mingw-20261215-ucrt-x86_64\bin\x86_64-w64-mingw32-windres.exe'
$out = Join-Path $root 'out'; $obj = Join-Path $out 'obj'
New-Item -ItemType Directory -Force $obj | Out-Null

function Start-Tool($exe, $arguments, $log) {
    $p = Start-Process $exe $arguments -NoNewWindow -PassThru -RedirectStandardError $log -RedirectStandardOutput "$log.out"
    $null = $p.Handle   # keeps the exit code readable
    $p | Add-Member Log $log -PassThru
}
function Wait-Tool($all) {
    $failed = $false
    foreach ($p in $all) {
        $p.WaitForExit()
        Get-Content $p.Log, "$($p.Log).out" | Where-Object { $_ -and $_ -notlike 'note:*' } | Write-Host
        if ($p.ExitCode) { $failed = $true }
    }
    if ($failed) { throw 'build failed' }
}

$units = 'window', 'render', 'picture', 'media', 'audio', 'export', 'test_platform'
Wait-Tool @($units | ForEach-Object {
    Start-Tool $cxx "-std=c++20 -O2 -Wall -fno-exceptions -fno-rtti -fms-extensions -c `"$root\platform\$_.cpp`" -o `"$obj\$_.o`"" "$obj\$_.log" })
$libs = 'd3d11 dxgi d2d1 dwrite dwmapi mfplat mfreadwrite mfuuid mf ole32 uuid comdlg32 shell32 shlwapi user32 gdi32'.Split() | ForEach-Object { "-l$_" }
$objects = $units[0..5] | ForEach-Object { "`"$obj\$_.o`"" }
Wait-Tool @(Start-Tool $cxx "-shared -static -s $objects -o `"$out\fc_platform.dll`" -Wl,--out-implib,`"$obj\fc_platform.lib`" $libs" "$obj\link.log")
Wait-Tool @(Start-Tool $cxx "-static `"$obj\test_platform.o`" `"$obj\fc_platform.lib`" -o `"$out\test_platform.exe`"" "$obj\link_test.log")
Wait-Tool @(Start-Tool $cxx "-std=c++20 -O2 -shared -static -fno-exceptions -fno-rtti `"$root\tests\ffi\probe.cpp`" -o `"$out\fc_probe.dll`" -Wl,--out-implib,`"$obj\fc_probe.lib`"" "$obj\probe_dll.log")
if ($DllOnly) { return }
if (Test-Path "$root\assets\flickycut.rc") {
    Wait-Tool @(Start-Tool $rc "-I `"$root\assets`" -O res `"$root\assets\flickycut.rc`" -o `"$obj\flickycut.res`"" "$obj\res.log")
}
Push-Location $root
try { & cargo build --release --locked --quiet; if ($LASTEXITCODE) { throw 'build failed' } } finally { Pop-Location }
foreach ($name in 'flickycut', 'test_logic', 'test_engine', 'probe') { Copy-Item "$root\target\release\$name.exe" $out -Force }
