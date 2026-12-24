# Runs the app with -AppArgs, saves a picture of its own window only, and reports its idle CPU time.
param([string]$AppArgs, [string]$Png, [int]$After = 2, [string]$Keys = '')
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  public struct R { public int L, T, Rr, B; }
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
$null = [W]::SetProcessDPIAware()
$out = Join-Path (Split-Path $PSScriptRoot) 'out'
$start = @{ FilePath = "$out\rattleedit.exe"; WorkingDirectory = $out; PassThru = $true; RedirectStandardOutput = "$out\$Png.txt" }
if ($AppArgs) { $start.ArgumentList = $AppArgs }
$p = Start-Process @start
$null = $p.Handle
Start-Sleep $After
foreach ($k in $Keys.Split(',') | Where-Object { $_ }) { $null = [W]::PostMessage($p.MainWindowHandle, 0x100, [IntPtr][int]$k, [IntPtr]0); Start-Sleep -Milliseconds 400 }
$r = New-Object W+R
$null = [W]::GetClientRect($p.MainWindowHandle, [ref]$r)
$b = New-Object Drawing.Bitmap ([Math]::Max($r.Rr, 1)), ([Math]::Max($r.B, 1))
$g = [Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc()
$null = [W]::PrintWindow($p.MainWindowHandle, $dc, 3)
$g.ReleaseHdc($dc); $b.Save("$out\$Png"); $g.Dispose()
$p.Refresh(); $c0 = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 10; $p.Refresh()
"cpu in 10 s: $($p.TotalProcessorTime.TotalMilliseconds - $c0) ms; window $($r.Rr)x$($r.B); title '$($p.MainWindowTitle)'"
$null = $p.CloseMainWindow()
if (-not $p.WaitForExit(5000)) { $p.Kill(); 'did not close' } else { "closed with $($p.ExitCode)" }
Get-Content "$out\$Png.txt"
