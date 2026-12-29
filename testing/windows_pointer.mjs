// The hand of a person on Windows, as x11_pointer.mjs is on X11: the pointer and the keys by SendInput, which goes the way of the devices' own from the system on,
// and what the screen shows. PowerShell has the system's calls, in one process for as long as the hand is there: each line that it reads is an act, which it
// answers with a line.
"use strict";
import { spawn } from 'node:child_process';
import { createServer } from 'node:net';

const CALLS = String.raw`
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices; using System.Text;
public static class Hand {
  [StructLayout(LayoutKind.Sequential)] struct Mouse { public int x, y; public uint data, flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential)] struct Key { public ushort code, scan; public uint flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit)] struct Either { [FieldOffset(0)] public Mouse mouse; [FieldOffset(0)] public Key key; }
  [StructLayout(LayoutKind.Sequential)] struct Input { public uint type; public Either of; }
  [StructLayout(LayoutKind.Sequential)] struct Rect { public int left, top, right, bottom; }
  delegate bool Each(IntPtr window, IntPtr more);
  [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint count, Input[] all, int size);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr more);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr window, out Rect of);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr window);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint one, uint other, bool joins);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadKeyboardLayout(string name, uint flags);
  [DllImport("user32.dll")] static extern IntPtr GetKeyboardLayout(uint thread);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  static void Sends(Input of) { if (SendInput(1, new[] { of }, Marshal.SizeOf(typeof(Input))) != 1) throw new Exception("SendInput: " + Marshal.GetLastWin32Error()); }
  static void Moves(uint flags, uint data) { var of = new Input(); of.of.mouse.flags = flags; of.of.mouse.data = data; Sends(of); }
  static readonly uint[] DOWN = { 0, 2, 0x20, 8 }, UP = { 0, 4, 0x40, 0x10 };
  static bool Fronts(IntPtr window) {
    for (int i = 0; i < 200 && GetForegroundWindow() != window; i++) {
      // Who has the front may give it away, and so may a thread that shares its input.
      uint of, own = GetCurrentThreadId(), front = GetWindowThreadProcessId(GetForegroundWindow(), out of);
      AttachThreadInput(own, front, true); BringWindowToTop(window); SetForegroundWindow(window); AttachThreadInput(own, front, false);
      System.Threading.Thread.Sleep(50);
    }
    return GetForegroundWindow() == window;
  }
  static IntPtr Finds(Func<IntPtr, bool> is_it) {
    var found = IntPtr.Zero;
    EnumWindows((window, more) => { if (IsWindowVisible(window) && is_it(window)) { found = window; return false; } return true; }, IntPtr.Zero);
    return found;
  }
  static string Does(string[] act) {
    var n = new int[act.Length];
    for (int i = 1; i < act.Length; i++) int.TryParse(act[i], out n[i]);
    switch (act[0]) {
      case "move": SetCursorPos(n[1], n[2]); Moves(1, 0); return "ok";
      case "button":
        // X11 has a wheel's notches as buttons.
        if (n[1] > 3) { if (n[2] == 1) Moves(n[1] > 5 ? 0x1000u : 0x800u, (uint)(n[1] == 4 || n[1] == 7 ? 120 : -120)); }
        else Moves(n[2] == 1 ? DOWN[n[1]] : UP[n[1]], 0);
        return "ok";
      case "key": {
        var of = new Input(); of.type = 1; of.of.key.scan = (ushort)n[1]; of.of.key.flags = 8u | (uint)n[2] | (n[3] == 1 ? 0u : 2u); Sends(of);
        return "ok";
      }
      case "size": return Fronts(Finds(w => { Rect of; return GetClientRect(w, out of) && of.right == n[1] && of.bottom == n[2]; })) ? "ok" : "none";
      case "process": return Fronts(Finds(w => { uint of; GetWindowThreadProcessId(w, out of); return of == n[1]; })) ? "ok" : "none";
      case "layout": {
        uint of; var window = GetForegroundWindow(); var layout = LoadKeyboardLayout(act[1], 0);
        PostMessage(window, 0x50, IntPtr.Zero, layout);
        for (int i = 0; i < 40; i++) { if (GetKeyboardLayout(GetWindowThreadProcessId(window, out of)) == layout) return "ok"; System.Threading.Thread.Sleep(50); }
        return "none";
      }
      case "picture": {
        using (var of = new Bitmap(n[3], n[4], PixelFormat.Format32bppRgb)) {
          using (var g = Graphics.FromImage(of)) g.CopyFromScreen(n[1], n[2], 0, 0, of.Size);
          var bits = of.LockBits(new Rectangle(0, 0, n[3], n[4]), ImageLockMode.ReadOnly, of.PixelFormat);
          var all = new byte[n[3] * n[4] * 4]; Marshal.Copy(bits.Scan0, all, 0, all.Length); of.UnlockBits(bits);
          return Convert.ToBase64String(all);
        }
      }
    }
    return "no such act";
  }
  public static void Runs() {
    SetProcessDPIAware();
    Console.Out.WriteLine("ready"); Console.Out.Flush();
    for (string line; (line = Console.In.ReadLine()) != null;) {
      string said; try { said = Does(line.Trim().Split(' ')); } catch (Exception e) { said = "failed " + e.Message.Replace('\n', ' '); }
      Console.Out.WriteLine(said); Console.Out.Flush();
    }
  }
}`;

/* X11's keycodes are the kernel's of Linux and eight, and those are a PC keyboard's scan codes for all but the keys that came later, which Windows has
 * behind a byte of its own. */
const LATER = { 96: 0x1c, 97: 0x1d, 98: 0x35, 100: 0x38, 102: 0x47, 103: 0x48, 104: 0x49, 105: 0x4b, 106: 0x4d, 107: 0x4f, 108: 0x50, 109: 0x51, 110: 0x52, 111: 0x53, 125: 0x5b };
function scan(code) {
  const own = code - 8;
  if (LATER[own]) return [LATER[own], 1];
  if (own < 1 || own > 88) throw new Error(`no key of a PC keyboard: ${code}`);
  return [own, 0];
}

/** Waits for the desktop, on which one hand is at work at a time and no other window comes to the front: a pipe that one process has and that goes with it. */
export async function desktop() {
  for (;;) {
    const server = createServer();
    const has = await new Promise((r) => server.once('error', () => r(false)).listen('\\\\.\\pipe\\apiclient-desktop', () => r(true)));
    if (has) { server.unref(); return () => server.close(); }
    await new Promise((r) => setTimeout(r, 500));
  }
}

/** The same as `pointerOf` of x11_pointer.mjs, but for `enters`: a key enters what the layout has for it, and `layout(name)` gives the window in front another,
 *  by its number in the registry. */
export async function pointerOf(pid) {
  const shell = spawn('powershell', ['-NoProfile', '-Command', `Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition ([Console]::In.ReadLine() | % { [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($_)) }); [Hand]::Runs()`], { stdio: ['pipe', 'pipe', 'inherit'] });
  const waits = [];
  let had = '';
  shell.stdout.setEncoding('latin1').on('data', (of) => {
    const lines = (had += of).split(/\r?\n/);
    had = lines.pop();
    for (const line of lines) waits.shift()?.(line);
  });
  shell.on('close', () => { for (const told of waits.splice(0)) told('the hand ended'); });
  const asks = (line) => new Promise((r) => { waits.push(r); shell.stdin.write(`${line}\n`); });
  const does = async (line) => { const said = await asks(line); if (said !== 'ok') throw new Error(`${line}: ${said}`); };
  if (await asks(Buffer.from(CALLS).toString('base64')) !== 'ready') throw new Error('PowerShell has no hand');
  if (await asks(`process ${pid}`) !== 'ok') throw new Error(`${pid} has no window in front`);
  return {
    env: {},
    move: (x, y) => does(`move ${Math.round(x)} ${Math.round(y)}`),
    button: (number, isDown) => does(`button ${number} ${Number(isDown)}`),
    key: (code, isDown) => does(`key ${scan(code).join(' ')} ${Number(isDown)}`),
    focus: async (width, height) => await asks(`size ${width} ${height}`) === 'ok',
    layout: (name) => does(`layout ${name}`),
    picture: async (x, y, width, height) => {
      const all = Buffer.from(await asks(`picture ${x} ${y} ${width} ${height}`), 'base64');
      if (all.length !== width * height * 4) throw new Error('no picture of the screen');
      const out = Buffer.alloc(width * height * 3);
      for (let i = 0; i < width * height; i++) for (let k = 0; k < 3; k++) out[i * 3 + k] = all[i * 4 + 2 - k];
      return out;
    },
    close: () => shell.stdin.end(),
  };
}
