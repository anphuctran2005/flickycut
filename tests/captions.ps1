# Automatic captions in the real window, with a data folder of its own; FlickyCut must not be open. -Video is one of at
# least 5 minutes with Vietnamese speech, whose captions must have -Say in them. The first time, it downloads 68 MB.
# Exits with 1 if anything fails.
param([Parameter(Mandatory)][string]$Video, [string]$Say = '')
$ErrorActionPreference = 'Stop'
$out = Join-Path (Split-Path $PSScriptRoot) 'out'
if (Get-Process flickycut -ErrorAction SilentlyContinue) { 'close FlickyCut first'; exit 1 }
$failed = 0
$button = 'click 900 22'; $cancel = 'click 742 481'
# $want: the least and the most captions that there may be 2 s later.
function Test-Captions($name, $folder, $steps, $least, $most, [bool]$fetched) {
    $env:LOCALAPPDATA = "$out\$folder"; $data = "$out\$folder\FlickyCut"
    New-Item -ItemType Directory -Force $data | Out-Null
    Remove-Item "$data\recovery.flicky" -ErrorAction SilentlyContinue
    $said = @(& "$PSScriptRoot\drive.ps1" -Log captions -AppArgs "`"$Video`"" -Steps "wait 700;$steps")
    $bad = @($said | Where-Object { $_ -match 'no dialog|no helper|early|minimized|error|by itself' })
    $text = if (Test-Path "$data\recovery.flicky") { [IO.File]::ReadAllText("$data\recovery.flicky") } else { '' }
    $n = [regex]::Matches($text, '"lane":').Count
    if ($n -lt $least -or $n -gt $most) { $bad += "$n captions" }
    if ($n -and $Say -and $text -notlike "*$Say*") { $bad += "'$Say' is not in them" }
    if ((Test-Path "$data\captions\vi-1") -ne $fetched) { $bad += "fetched is not $fetched" }
    if (Test-Path "$data\captions\new") { $bad += 'half of a download is left' }
    Start-Sleep -Milliseconds 700
    if (Get-Process flickycut -ErrorAction SilentlyContinue) { $bad += 'a process is left' }
    $said | Where-Object { $_ -like 'the helper has*' }
    if ($bad) { $script:failed++; "${name}: FAILED: $($bad -join '; ')" } else { "${name}: ok, $n captions" }
}
Test-Captions 'no download wanted' 'captions-none' "$button;answer 7;wait 2300;kill" 0 0 $false
$env:HTTPS_PROXY = 'http://127.0.0.1:9'
Test-Captions 'no network' 'captions-none' "$button;answer 6;wait 2500;shot offline;answer 2;wait 2300;kill" 0 0 $false
$env:HTTPS_PROXY = $null
Test-Captions 'download stopped' 'captions-none' "$button;answer 6;wait 600;$cancel;wait 2600;kill" 0 0 $false
if (-not (Test-Path "$out\captions\FlickyCut\captions\vi-1")) { Test-Captions 'download' 'captions' "$button;answer 6;wait 45000;kill" 5 9999 $true }
Test-Captions 'captions' 'captions' "$button;wait 5000;helper memory;helper done;wait 2600;shot captions;kill" 5 9999 $true
Test-Captions 'undone' 'captions' "$button;wait 1500;helper done;wait 1000;ctrl 90;wait 2600;kill" 0 0 $true
Test-Captions 'stopped' 'captions' "$button;wait 1500;$cancel;wait 2600;kill" 0 0 $true
Test-Captions 'helper lost' 'captions' "$button;wait 1500;helper kill;wait 500;answer 2;wait 2300;kill" 0 0 $true
Test-Captions 'closed meanwhile' 'captions' "$button;wait 2800;close;answer 7" 0 0 $true
Test-Captions 'killed meanwhile' 'captions' "$button;wait 2800;kill" 0 0 $true
exit [int]($failed -gt 0)
