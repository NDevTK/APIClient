param([string]$program, [string]$to)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class U {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct A { public int size; public IntPtr h; public uint m; public uint e; public R r; public IntPtr l; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool p);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
  [DllImport("shell32.dll")] public static extern IntPtr SHAppBarMessage(uint m, ref A a);
  [StructLayout(LayoutKind.Sequential)] public struct LUID { public uint lo; public int hi; }
  [StructLayout(LayoutKind.Sequential)] public struct SCALE { public int type; public uint size; public LUID adapter; public uint id; public int by; }
  [StructLayout(LayoutKind.Sequential)] public struct SCALES { public int type; public uint size; public LUID adapter; public uint id; public int min; public int cur; public int max; }
  [DllImport("user32.dll")] public static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32.dll")] public static extern int QueryDisplayConfig(uint f, ref uint p, byte[] ps, ref uint m, byte[] ms, IntPtr t);
  [DllImport("user32.dll")] public static extern int DisplayConfigSetDeviceInfo(ref SCALE s);
  [DllImport("user32.dll")] public static extern int DisplayConfigGetDeviceInfo(ref SCALES s);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  public static string Scale(int by) {
    uint p, m; GetDisplayConfigBufferSizes(2, out p, out m); byte[] ps = new byte[72 * p], ms = new byte[64 * m];
    int r = QueryDisplayConfig(2, ref p, ps, ref m, ms, IntPtr.Zero);
    LUID a = new LUID(); a.lo = BitConverter.ToUInt32(ps, 0); a.hi = BitConverter.ToInt32(ps, 4); uint id = BitConverter.ToUInt32(ps, 8);
    SCALES g = new SCALES(); g.type = -3; g.size = (uint)Marshal.SizeOf(g); g.adapter = a; g.id = id; int q = DisplayConfigGetDeviceInfo(ref g);
    SCALE s = new SCALE(); s.type = -4; s.size = (uint)Marshal.SizeOf(s); s.adapter = a; s.id = id; s.by = by; int t = DisplayConfigSetDeviceInfo(ref s);
    return "paths " + p + " query " + r + " scales " + q + ": " + g.min + ".." + g.cur + ".." + g.max + ", set " + by + ": " + t;
  }
  public static string Rect(IntPtr h) { R r; GetWindowRect(h, out r); return r.l + "," + r.t + "," + r.r + "," + r.b + " zoomed " + IsZoomed(h); }
  public static void Hides(bool y) { A a = new A(); a.size = Marshal.SizeOf(a); a.l = (IntPtr)(y ? 1 : 2); SHAppBarMessage(10, ref a); }
}
"@
[void][U]::SetProcessDPIAware()
New-Item -ItemType Directory -Force $to | Out-Null
function Shoot($name) {
  $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $p = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($p); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $p.Save((Join-Path $to "$name.png")); Write-Host "shot $name"
}
function To($x, $y) { [void][U]::SetCursorPos($x, $y); [U]::mouse_event(1, 1, 0, 0, 0); Start-Sleep -Milliseconds 300 }
function Down { [U]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 200 }
function Up { [U]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 700 }
function Twice { foreach ($k in 1..2) { [U]::mouse_event(2, 0, 0, 0, 0); [U]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 60 }; Start-Sleep 1 }
function Drag($x, $y, $a, $b) { To $x $y; Down; for ($k = 1; $k -le 10; $k++) { To ($x + ($a - $x) * $k / 10) ($y + ($b - $y) * $k / 10) }; Up }
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force; Start-Sleep 3 } catch { Write-Host "resolution: $_" }
$screen = [System.Windows.Forms.SystemInformation]::PrimaryMonitorSize
function Looks($name, $file, $arguments) {
  $all = @{ FilePath = $file; PassThru = $true }
  if ($arguments) { $all.ArgumentList = $arguments }
  $own = Start-Process @all
  Start-Sleep 12
  $w = (Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and ($_.Id -eq $own.Id -or $_.ProcessName -eq [IO.Path]::GetFileNameWithoutExtension($file)) } | Select-Object -First 1).MainWindowHandle
  Write-Host "$name window $w $([U]::Rect($w))"
  Shoot "$name-1-start"
  [void][U]::SetForegroundWindow($w)
  [void][U]::ShowWindow($w, 9); Start-Sleep 1
  [void][U]::MoveWindow($w, 100, 60, 760, 560, $true); Start-Sleep 1
  To 400 400
  Shoot "$name-2-restored"
  $right = 860 - 8
  To ($right - 70) 74; Start-Sleep 2; Shoot "$name-3-over-enlarge"
  To ($right - 20) 74; Start-Sleep -Milliseconds 600; Shoot "$name-4-over-close"
  To ($right - 115) 74; Start-Sleep -Milliseconds 600; Shoot "$name-5-over-minimise"
  Drag 600 78 640 178; Write-Host "$name dragged by 40,100: $([U]::Rect($w))"
  To 640 178; [U]::mouse_event(8, 0, 0, 0, 0); [U]::mouse_event(16, 0, 0, 0, 0); Start-Sleep 1; Shoot "$name-6-second-button"
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep -Milliseconds 500
  [U]::keybd_event(0x12, 0, 0, 0); [U]::keybd_event(0x20, 0, 0, 0); [U]::keybd_event(0x20, 0, 2, 0); [U]::keybd_event(0x12, 0, 2, 0); Start-Sleep 1; Shoot "$name-7-alt-space"
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep -Milliseconds 500
  To 640 178; Twice; Write-Host "$name twice: $([U]::Rect($w))"; Shoot "$name-8-large"
  [U]::Hides($true); Start-Sleep 4; Shoot "$name-9-large-hidden-taskbar"
  To 500 ($screen.Height - 1); Start-Sleep 2; Shoot "$name-10-taskbar-comes"
  [U]::Hides($false); Start-Sleep 2
  To 600 14; Twice; Write-Host "$name twice again: $([U]::Rect($w))"
  [System.Windows.Forms.SendKeys]::SendWait("{F11}"); Start-Sleep 2; Shoot "$name-13-full"; [System.Windows.Forms.SendKeys]::SendWait("{F11}"); Start-Sleep 2; Shoot "$name-14-back"
  Drag 640 178 2 300; Start-Sleep 1; Write-Host "$name to the left edge: $([U]::Rect($w))"; Shoot "$name-11-half"
  To 700 300
  $back = Start-Process notepad -PassThru; Start-Sleep 3; Shoot "$name-12-behind"; Stop-Process -Id $back.Id
  [void][U]::SetForegroundWindow($w); [void][U]::ShowWindow($w, 9); [void][U]::MoveWindow($w, 100, 60, 760, 560, $true); Start-Sleep 2; Shoot "$name-15-front"
  foreach ($by in 1, 2) {
    Write-Host "$name scale ${by}: $([U]::Scale($by))"; Start-Sleep 4; Write-Host "$name dpi $([U]::GetDpiForWindow($w)) $([U]::Rect($w))"; Shoot "$name-16-scale-$by"
    $r = [U]::Rect($w).Split(' ')[0].Split(','); $mid = [int]$r[2] - 40; To ($mid - 60) ([int]$r[1] + 20); Start-Sleep 2; Shoot "$name-17-scale-$by-over-enlarge"; To 500 500
  }
  Write-Host "$name scale back: $([U]::Scale(0))"; Start-Sleep 4; Write-Host "$name dpi $([U]::GetDpiForWindow($w)) $([U]::Rect($w))"
  Get-Process | Where-Object { $_.Id -eq $own.Id -or $_.ProcessName -eq [IO.Path]::GetFileNameWithoutExtension($file) } | Stop-Process -Force
  Start-Sleep 2
}
$env:APICLIENT_DATA = Join-Path $env:RUNNER_TEMP "look"
Looks "own" $program $null
$chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"
Write-Host (Get-Item $chrome).VersionInfo.ProductVersion
Looks "chrome" $chrome @("--user-data-dir=$env:RUNNER_TEMP\chrome-look", "--no-first-run", "--no-default-browser-check", "about:blank")
