# Automatic captions in the real window, with a data folder of its own; FlickyCut must not be open. -Video is one of at
# least 5 minutes with Vietnamese speech, whose captions must have -Say in them. The first time, it downloads 68 MB.
# Exits with 1 if anything fails.
param([Parameter(Mandatory)][string]$Video, [string]$Say = '')
$ErrorActionPreference = 'Stop'
$out = Join-Path (Split-Path $PSScriptRoot) 'out'
if (Get-Process flickycut -ErrorAction SilentlyContinue) { 'close FlickyCut first'; exit 1 }
$failed = 0
$button = 'click 900 22'; $undo = 'click 1031 22'; $cancel = 'click 742 481'
# $want: the least and the most captions that there may be 2 s later.
function Test-Captions($name, $folder, $steps, $least, $most, [bool]$fetched) {
    $env:LOCALAPPDATA = "$out\$folder"; $data = "$out\$folder\FlickyCut"
    New-Item -ItemType Directory -Force $data | Out-Null
    Remove-Item "$data\recovery.flicky" -ErrorAction SilentlyContinue
    $said = @(& "$PSScriptRoot\drive.ps1" -Log captions -AppArgs "`"$Video`"" -Steps "wait 700;$steps")
    $bad = @($said | Where-Object { $_ -match 'no dialog|no helper|early|minimized|error|by itself' })
    $text = if (Test-Path "$data\recovery.flicky") { [IO.File]::ReadAllText("$data\recovery.flicky") } else { '' }
    $n = [regex]::Matches($text, '"caption": true').Count; if ($name -eq 'captions') { $script:count = $n }
    if ($n -lt $least -or $n -gt $most) { $bad += "$n captions" }
    if ($n -and $Say -and $text -notlike "*$Say*") { $bad += "'$Say' is not in them" }
    if ((Test-Path "$data\captions\vi-1") -ne $fetched) { $bad += "fetched is not $fetched" }
    if (Test-Path "$data\captions\new") { $bad += 'half of a download is left' }
    # The listener of an app that was killed ends once it is through the piece of sound that it is at, after a second or so.
    $until = (Get-Date).AddSeconds(4)
    while ((Get-Process flickycut -ErrorAction SilentlyContinue) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 100 }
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
Test-Captions 'undone' 'captions' "$button;wait 1500;helper done;wait 1000;$undo;wait 2600;kill" 0 0 $true
# Again, with captions there. The least and the most are for one set of them, or two.
$one = $script:count; $again = "$button;wait 1500;helper done;wait 1000;$button"
Test-Captions 'replaced' 'captions' "$again;shot again;answer 6;wait 1500;helper done;wait 2600;shot replaced;kill" $one $one $true
Test-Captions 'replaced, undone twice' 'captions' "$again;answer 6;wait 1500;helper done;wait 1000;$undo;wait 200;$undo;wait 2600;kill" 0 0 $true
Test-Captions 'both kept' 'captions' "$again;answer 7;wait 1500;helper done;wait 2600;shot both;kill" (2 * $one) (2 * $one) $true
Test-Captions 'not again' 'captions' "$again;answer 2;wait 2600;kill" $one $one $true
Test-Captions 'replacing stopped' 'captions' "$again;answer 6;wait 1500;$cancel;wait 2600;kill" $one $one $true
Test-Captions 'stopped' 'captions' "$button;wait 1500;$cancel;wait 2600;kill" 0 0 $true
Test-Captions 'helper lost' 'captions' "$button;wait 1500;helper kill;wait 500;answer 2;wait 2300;kill" 0 0 $true
Test-Captions 'closed meanwhile' 'captions' "$button;wait 2800;close;answer 7" 0 0 $true
Test-Captions 'killed meanwhile' 'captions' "$button;wait 2800;kill" 0 0 $true
exit [int]($failed -gt 0)
