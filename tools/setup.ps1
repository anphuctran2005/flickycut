# Gets the pinned C++ toolchain into %LOCALAPPDATA%\RattleEdit-dev, and refuses a file with another SHA-256. Rust comes
# from rustup.
$ErrorActionPreference = 'Stop'
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Rust is missing: get it from https://rustup.rs' }
$ProgressPreference = 'SilentlyContinue'
$dev = Join-Path $env:LOCALAPPDATA 'RattleEdit-dev'
New-Item -ItemType Directory -Force "$dev\dl" | Out-Null
$tools = @(
    @{ Dir = 'llvm-mingw-20261215-ucrt-x86_64'; Hash = '3a8a99a53ba23f48e8f9c41214e3170a97aeb1b0b7d9dd2eb4e2c514669a2797'
       Url = 'https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-x86_64.zip' })
foreach ($t in $tools) {
    $zip = "$dev\dl\$(Split-Path $t.Url -Leaf)"
    if (-not (Test-Path $zip)) { Invoke-WebRequest $t.Url -OutFile $zip -UseBasicParsing }
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $t.Hash) { throw "$zip has another SHA-256 than the pinned one" }
    if (-not (Test-Path "$dev\$($t.Dir)")) { Expand-Archive $zip -DestinationPath $dev }
    "$($t.Dir): ok"
}
