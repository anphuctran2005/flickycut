# Runs the app and works it by messages to its own window; the real mouse isn't moved. -Steps is a list separated by ';':
#   click X Y | drag X1 Y1 X2 Y2 | down X Y | move X Y | up X Y | key CODE | wait MS | shot NAME | close | kill
#   answer ID (a message box: 6 yes, 7 no, 2 cancel) | file PATH (a file dialog) | drop PATH X Y
#   type TEXT (as an input method sends it; \uXXXX, \b and \r are understood)
#   size W H (of the window) | helper kill | helper memory | helper done (the process that makes captions; waits for it)
#   ctrl CODE: a key with Ctrl, set in the key state of the app's own thread only
# Shots go to out\shots.
param([string]$AppArgs = '', [string]$Steps, [string]$Log = 'log')
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  public struct R { public int L, T, Rr, B; }
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, E e, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint f, UIntPtr n);
  static string Name(IntPtr h) { var s = new System.Text.StringBuilder(64); GetClassName(h, s, 64); return s.ToString(); }
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
  [DllImport("user32.dll")] static extern bool SetKeyboardState(byte[] s);
  [DllImport("user32.dll")] static extern bool GetKeyboardState(byte[] s);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  public static bool Ctrl(IntPtr h, int code) {
    uint pid, t = GetWindowThreadProcessId(h, out pid), me = GetCurrentThreadId();
    if (!AttachThreadInput(me, t, true)) return false;
    byte[] s = new byte[256]; GetKeyboardState(s); s[0x11] = 0x80; SetKeyboardState(s);
    PostMessage(h, 0x100, (IntPtr)code, IntPtr.Zero); System.Threading.Thread.Sleep(250);
    s[0x11] = 0; SetKeyboardState(s); AttachThreadInput(me, t, false);
    return true;
  }
  public static IntPtr Dialog(uint pid) {
    IntPtr r = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h) && Name(h) == "#32770") r = h; return true; }, IntPtr.Zero);
    return r;
  }
  public static bool SetFile(IntPtr d, string path) {
    bool done = false;
    EnumChildWindows(d, (h, l) => { if (!done && Name(h) == "Edit" && IsWindowVisible(h)) { SendMessage(h, 0xC, IntPtr.Zero, path); done = true; } return true; }, IntPtr.Zero);
    return done;
  }
  public static void Drop(IntPtr w, string path, int x, int y) {
    byte[] s = System.Text.Encoding.Unicode.GetBytes(path + "\0\0"), b = new byte[20 + s.Length];
    b[0] = 20; BitConverter.GetBytes(x).CopyTo(b, 4); BitConverter.GetBytes(y).CopyTo(b, 8); b[16] = 1; s.CopyTo(b, 20);
    IntPtr g = GlobalAlloc(0, (UIntPtr)b.Length); Marshal.Copy(b, 0, g, b.Length); PostMessage(w, 0x233, g, IntPtr.Zero);
  }
}
'@
$null = [W]::SetProcessDPIAware()
$out = Join-Path (Split-Path $PSScriptRoot) 'out'
New-Item -ItemType Directory -Force "$out\shots" | Out-Null
$start = @{ FilePath = "$out\flickycut.exe"; WorkingDirectory = $out; PassThru = $true; RedirectStandardOutput = "$out\shots\$Log.txt" }
if ($AppArgs) { $start.ArgumentList = $AppArgs }
$p = Start-Process @start
$null = $p.Handle
Start-Sleep -Milliseconds 1800
$h = $p.MainWindowHandle
$null = [W]::SetWindowPos($h, [IntPtr]1, 0, 0, 0, 0, 0x13)   # under the other windows, out of the way of who uses the computer
function Send($m, $w, $x, $y) { $null = [W]::PostMessage($h, $m, [IntPtr][int]$w, [IntPtr](([int]$y -shl 16) -bor ([int]$x -band 0xFFFF))); Start-Sleep -Milliseconds 40 }
foreach ($s in $Steps.Split(';')) {
    $a = $s.Trim().Split(' ')
    if ($p.HasExited) { "exited early with $($p.ExitCode), before: $s"; break }
    if ([W]::IsIconic($h)) { "the window was minimized, before: $s"; $p.Kill(); break }
    switch ($a[0]) {
        'click' { Send 0x200 0 $a[1] $a[2]; Send 0x201 1 $a[1] $a[2]; Send 0x202 0 $a[1] $a[2] }
        'down' { Send 0x200 0 $a[1] $a[2]; Send 0x201 1 $a[1] $a[2] }
        'move' { Send 0x200 1 $a[1] $a[2] }
        'up' { Send 0x202 0 $a[1] $a[2] }
        'drag' {
            Send 0x200 0 $a[1] $a[2]; Send 0x201 1 $a[1] $a[2]
            foreach ($i in 1..8) { Send 0x200 1 ([int]$a[1] + ([int]$a[3] - [int]$a[1]) * $i / 8) ([int]$a[2] + ([int]$a[4] - [int]$a[2]) * $i / 8) }
            Send 0x202 0 $a[3] $a[4]
        }
        'key' { Send 0x100 $a[1] 0 0 }
        'type' { foreach ($c in [regex]::Unescape($s.Trim().Substring(5)).ToCharArray()) { Send 0x102 ([int]$c) 0 0 } }
        'ctrl' { if (-not [W]::Ctrl($h, [int]$a[1])) { "could not send: $s" }; Start-Sleep -Milliseconds 100 }
        'size' { $null = [W]::SetWindowPos($h, [IntPtr]1, 0, 0, [int]$a[1], [int]$a[2], 0x12); Start-Sleep -Milliseconds 200 }
        'wait' { Start-Sleep -Milliseconds $a[1] }
        'shot' {
            Start-Sleep -Milliseconds 250
            $r = New-Object W+R; $null = [W]::GetClientRect($h, [ref]$r)
            $b = New-Object Drawing.Bitmap $r.Rr, $r.B
            $g = [Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc()
            $null = [W]::PrintWindow($h, $dc, 3); $g.ReleaseHdc($dc); $b.Save("$out\shots\$($a[1]).png"); $g.Dispose()
        }
        'helper' {   # the process that the app started
            $c = Get-Process flickycut -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $p.Id }
            if (-not $c) { "no helper at: $s" } elseif ($a[1] -eq 'kill') { $c.Kill() } elseif ($a[1] -eq 'done') { if (-not $c.WaitForExit(90000)) { "helper error: still there after 90 s" } } else { "the helper has $([int]($c.PeakWorkingSet64 / 1MB)) MB, the app $([int]($p.PrivateMemorySize64 / 1MB)) MB private" }
        }
        'kill' { $p.Kill(); $p.WaitForExit() }
        'answer' {
            Start-Sleep -Milliseconds 400; $d = [W]::Dialog($p.Id)
            if ($d -eq [IntPtr]::Zero) { "no dialog at: $s" } else { $null = [W]::PostMessage($d, 0x111, [IntPtr][int]$a[1], [IntPtr]::Zero) }
            Start-Sleep -Milliseconds 300
        }
        'file' {
            Start-Sleep -Milliseconds 1500; $d = [W]::Dialog($p.Id)
            if ($d -eq [IntPtr]::Zero -or -not [W]::SetFile($d, $a[1])) { "no file dialog at: $s" } else { $null = [W]::PostMessage($d, 0x111, [IntPtr]1, [IntPtr]::Zero) }
            Start-Sleep -Milliseconds 500
        }
        'drop' { [W]::Drop($h, $a[1], [int]$a[2], [int]$a[3]); Start-Sleep -Milliseconds 300 }
        'close' { $null = $p.CloseMainWindow() }
    }
}
if (-not $p.WaitForExit(4000)) { $p.Kill(); 'did not close by itself' } else { "closed with $($p.ExitCode)" }
Get-Content "$out\shots\$Log.txt"
