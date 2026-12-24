# Gets the two pinned toolchains into %LOCALAPPDATA%\RattleEdit-dev, and refuses a file with another SHA-256.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$dev = Join-Path $env:LOCALAPPDATA 'RattleEdit-dev'
New-Item -ItemType Directory -Force "$dev\dl" | Out-Null
$tools = @(
    @{ Dir = 'rattle-x86_64-windows'; Hash = '3322bc405f150385acb5e304ddab8dc5dbf1b10bbc75e21187eb7cd05106ec1a'
       Url = 'https://github.com/rattle-foundation/rattle/releases/download/v0.1.0-preview.2/rattle-x86_64-windows.zip' }
    @{ Dir = 'llvm-mingw-20261215-ucrt-x86_64'; Hash = '3a8a99a53ba23f48e8f9c41214e3170a97aeb1b0b7d9dd2eb4e2c514669a2797'
       Url = 'https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-x86_64.zip' })
foreach ($t in $tools) {
    $zip = "$dev\dl\$(Split-Path $t.Url -Leaf)"
    if (-not (Test-Path $zip)) { Invoke-WebRequest $t.Url -OutFile $zip -UseBasicParsing }
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $t.Hash) { throw "$zip has another SHA-256 than the pinned one" }
    if (-not (Test-Path "$dev\$($t.Dir)")) { Expand-Archive $zip -DestinationPath $dev }
    "$($t.Dir): ok"
}
