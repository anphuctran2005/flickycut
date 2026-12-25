# Builds the app and packs it into out\RattleEdit-<version>-windows-x64.zip, ready to unzip and run.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot; $out = Join-Path $root 'out'
& "$PSScriptRoot\build.ps1"
$version = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
$name = "RattleEdit-$version-windows-x64"; $folder = "$out\package\RattleEdit"; $zip = "$out\$name.zip"
if (Test-Path "$out\package") { Remove-Item "$out\package" -Recurse -Force }
New-Item -ItemType Directory "$folder\giay-phep" | Out-Null
Copy-Item "$out\rattleedit.exe", "$out\re_platform.dll", "$PSScriptRoot\package\*" $folder
# The program holds parts of Rust's library and of llvm-mingw's, so their licenses go with it.
Copy-Item "$root\LICENSE" "$folder\giay-phep\RattleEdit.txt"
Copy-Item "$(& rustc --print sysroot)\share\doc\rust\COPYRIGHT-library.html" "$folder\giay-phep\Rust.html"
Copy-Item "$env:LOCALAPPDATA\RattleEdit-dev\llvm-mingw-20261215-ucrt-x86_64\LICENSE.TXT" "$folder\giay-phep\llvm-mingw.txt"
if (Test-Path $zip) { Remove-Item $zip }
# Not Compress-Archive: it writes \ into the names, which other programs cannot unzip.
& "$env:SystemRoot\System32\tar.exe" -a -c -f $zip -C "$out\package" RattleEdit; if ($LASTEXITCODE) { throw 'zip failed' }
"$zip`n$([math]::Round((Get-Item $zip).Length / 1KB)) KB, SHA-256 $((Get-FileHash $zip).Hash.ToLower())"
