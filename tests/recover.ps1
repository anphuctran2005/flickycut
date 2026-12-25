# Unsaved work that waits for recovery must not be lost, however the app is opened next. Works the real window, with a
# data folder of its own; RattleEdit must not be open. Exits with 1 if anything fails.
$ErrorActionPreference = 'Stop'
$out = Join-Path (Split-Path $PSScriptRoot) 'out'
if (Get-Process rattleedit -ErrorAction SilentlyContinue) { 'close RattleEdit first'; exit 1 }
$data = "$out\recover\RattleEdit"; $file = "$data\recovery.rtedit"; $media = "$out\media" -replace '\\', '\\'
New-Item -ItemType Directory -Force $data | Out-Null
$env:LOCALAPPDATA = "$out\recover"
function Get-Project($name) { "{`"version`": 7, `"frame`": `"auto`", `"media`": [{`"id`": 1, `"path`": `"$media\\$name`", `"duration`": 2822400000, `"width`": 1920, `"height`": 1080, `"audio`": true}], `"clips`": [{`"id`": 2, `"media`": 1, `"from`": 0, `"length`": 2822400000, `"muted`": false, `"volume`": 100, `"speed`": 100}], `"music`": [], `"titles`": []}" }
[IO.File]::WriteAllText("$out\recover\other.rtedit", (Get-Project 'hd60.mp4'))
$failed = 0
# $want: what the file must name afterwards, or nothing if it must be gone.
function Test-Opening($name, $arguments, $steps, [string[]]$want, [string[]]$not) {
    [IO.File]::WriteAllText($file, (Get-Project 'ntsc.mp4'))
    $said = @(& "$PSScriptRoot\drive.ps1" -Log recover -AppArgs $arguments -Steps $steps | Where-Object { $_ -match 'no dialog|early|minimized|error|by itself' })
    $text = if (Test-Path $file) { [IO.File]::ReadAllText($file) } else { '' }
    $bad = @($said) + @($want | Where-Object { $_ -and $text -notlike "*$_*" } | ForEach-Object { "$_ is lost" }) + @($not | Where-Object { $_ -and $text -like "*$_*" } | ForEach-Object { "$_ is still there" })
    if ($bad) { $script:failed++; "${name}: FAILED: $($bad -join '; ')" } else { "${name}: ok" }
}
Test-Opening 'alone, yes' '' 'answer 6;wait 2600;kill' 'ntsc.mp4'
Test-Opening 'with a video, yes' 'media\fs.mp4' 'answer 6;wait 3000;kill' 'ntsc.mp4', 'fs.mp4'
Test-Opening 'with a video, no answer yet' 'media\fs.mp4' 'wait 3000;kill' 'ntsc.mp4' 'fs.mp4'
Test-Opening 'with a video, no' 'media\fs.mp4' 'answer 7;wait 3000;kill' 'fs.mp4' 'ntsc.mp4'
Test-Opening 'with a project, yes, then stay' 'recover\other.rtedit' 'answer 6;answer 2;wait 2600;kill' 'ntsc.mp4' 'hd60.mp4'
Test-Opening 'with a project, no' 'recover\other.rtedit' 'answer 7;wait 500;close' @() 'ntsc.mp4'
Test-Opening 'measuring' 'media\fs.mp4 --idle 4' 'wait 100' 'ntsc.mp4' 'fs.mp4'
exit [int]($failed -gt 0)
