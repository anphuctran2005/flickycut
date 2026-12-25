# Builds out\re_platform.dll, its test, and out\rattleedit.exe. -O3 optimizes the Rattle side (about 20 s instead of 1 s).
param([switch]$O3, [switch]$DllOnly)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$dev = Join-Path $env:LOCALAPPDATA 'RattleEdit-dev'
$cxx = Join-Path $dev 'llvm-mingw-20261215-ucrt-x86_64\bin\x86_64-w64-mingw32-clang++.exe'
$rattle = Join-Path $dev 'rattle-x86_64-windows'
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

$units = 'window', 'render', 'media', 'audio', 'export', 'test_platform'
Wait-Tool @($units | ForEach-Object {
    Start-Tool $cxx "-std=c++20 -O2 -Wall -fno-exceptions -fno-rtti -fms-extensions -c `"$root\platform\$_.cpp`" -o `"$obj\$_.o`"" "$obj\$_.log" })
$libs = 'd3d11 dxgi d2d1 dwrite mfplat mfreadwrite mfuuid mf ole32 uuid comdlg32 shell32 shlwapi user32 gdi32'.Split() | ForEach-Object { "-l$_" }
$objects = $units[0..4] | ForEach-Object { "`"$obj\$_.o`"" }
Wait-Tool @(Start-Tool $cxx "-shared -static -s $objects -o `"$out\re_platform.dll`" -Wl,--out-implib,`"$obj\re_platform.lib`" $libs" "$obj\link.log")
Wait-Tool @(Start-Tool $cxx "-static `"$obj\test_platform.o`" `"$obj\re_platform.lib`" -o `"$out\test_platform.exe`"" "$obj\link_test.log")
$names = 'core', 'os', 'access', 'heap', 'global', 'alloc', 'std'
$list = $names -join ','
$built = $names | ForEach-Object { "`"$_=$rattle\std\$_.rti`"" }
if (-not $DllOnly) {
Wait-Tool @('test_logic', 'test_engine' | ForEach-Object {
    $t = $_
    Start-Tool "$rattle\rattle.exe" "build --unproved --baseline --target x86_64-windows --library-crates $list --crate-name app --output `"$out\$t.exe`" --image `"$out\re_platform.dll`" $built `"app=$root\app\$t.rt,$list`"" "$obj\$t.log" })
$level = if ($O3) { '-O3 --whole-program' } else { '--baseline' }
$exe = "$out\rattleedit.exe"
Wait-Tool @(Start-Tool "$rattle\rattle.exe" "build --unproved $level --target x86_64-windows --library-crates $list --crate-name app --output `"$exe`" --image `"$out\re_platform.dll`" $built `"app=$root\app\main.rt,$list`"" "$obj\rattle.log")

# The linker always makes a console program. 2 is the GUI subsystem, so no console window opens.
$bytes = [IO.File]::ReadAllBytes($exe)
$pe = [BitConverter]::ToInt32($bytes, 0x3C)
if ([BitConverter]::ToUInt32($bytes, $pe) -ne 0x4550) { throw 'not a PE file' }
$bytes[$pe + 0x5C] = 2; $bytes[$pe + 0x5D] = 0
[IO.File]::WriteAllBytes($exe, $bytes)
}

# The test of the boundary alone, tests\ffi. After the app, since two compilers at once need too much memory.
Wait-Tool @(Start-Tool $cxx "-std=c++20 -O2 -shared -static -fno-exceptions -fno-rtti `"$root\tests\ffi\probe.cpp`" -o `"$out\re_probe.dll`"" "$obj\probe_dll.log")
Wait-Tool @(Start-Tool "$rattle\rattle.exe" "build --unproved --baseline --target x86_64-windows --library-crates $list --crate-name app --output `"$out\probe.exe`" --image `"$out\re_probe.dll`" $built `"app=$root\tests\ffi\probe.rt,$list`"" "$obj\probe.log")
