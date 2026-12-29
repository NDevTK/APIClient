// Starts a program with no arguments at all, as a double click on it does, waits for its window on the system's own screen, takes a picture of all
// that is there and closes the window as the system does. For a runner's screen, or one of Xvfb's: Windows has PowerShell for each of that, macOS
// osascript and screencapture, and X11 xdotool and ImageMagick.
//
// Whether it started is what it passes by. How it ended goes to a file.
//
//   node testing/ci/window_on_screen.mjs <apiclient-host> <picture.png> <ended>
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const [program, picture, how] = process.argv.slice(2).map((of) => resolve(of));
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const run = (command, ...args) => {
  const { stdout, stderr, status } = spawnSync(command, args, { encoding: 'utf8', timeout: 60000 });
  if (status !== 0) console.log(`${command}: ${status}: ${stderr}`);
  return (stdout ?? '').trim();
};
const shell = (script) => run('powershell', '-NoProfile', '-Command', script);

const SYSTEM = {
  /* Where the window of this process is, or nothing while there is none. */
  win32: {
    finds: (pid) => shell(`$w = (Get-Process -Id ${pid}).MainWindowTitle; if ($w) { $w }`),
    shoots: () => shell(`Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $b = [System.Windows.Forms.SystemInformation]::VirtualScreen;
      $p = New-Object System.Drawing.Bitmap $b.Width, $b.Height; $g = [System.Drawing.Graphics]::FromImage($p); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $p.Save('${picture}')`),
    closes: (host) => run('taskkill', '/pid', String(host.pid)),
  },
  darwin: {
    finds: (pid) => run('osascript', '-l', 'JavaScript', '-e', `ObjC.import('CoreGraphics'); ObjC.import('Foundation');
      const all = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo(1, 0)));
      JSON.stringify(all.filter((of) => of.kCGWindowOwnerPID === ${pid} && of.kCGWindowBounds.Height > 100).map((of) => of.kCGWindowBounds)[0] ?? '').replace('""', '')`),
    shoots: () => run('screencapture', '-x', picture),
    closes: (host) => host.kill('SIGTERM'),
  },
  linux: {
    finds: () => spawnSync('xdotool', ['search', '--onlyvisible', '--name', '^APIClient', 'getwindowgeometry'], { encoding: 'utf8' }).stdout.replace(/\s+/g, ' ').trim(),
    shoots: () => run('import', '-window', 'root', picture),
    closes: (host) => host.kill('SIGTERM'),
  },
}[process.platform];

const data = mkdtempSync(join(tmpdir(), 'on-screen-'));
const host = spawn(program, [], { stdio: 'ignore', env: { ...process.env, APICLIENT_DATA: data } });
let code = null;
const ended = new Promise((r) => host.on('close', (c, signal) => { code = signal ?? c; r(); }));
let there = '';
for (const end = Date.now() + 30000; !there && code === null && Date.now() < end;) { await nap(500); there = SYSTEM.finds(host.pid); }
console.log(there ? `its window: ${there}` : 'it has no window');
await nap(3000);
SYSTEM.shoots();
const wasThere = code === null, isKept = existsSync(join(data, 'profile', 'Default'));
SYSTEM.closes(host);
const late = setTimeout(() => host.kill('SIGKILL'), 20000);
await ended;
clearTimeout(late);
console.log(`its profile is ${isKept ? 'there' : `not there: ${readdirSync(data)}`}, the picture is ${existsSync(picture) ? 'taken' : 'not taken'}, and it ended with ${code}`);
rmSync(data, { recursive: true, force: true });
writeFileSync(how, `${code}\n`);
process.exit(there && wasThere && isKept && existsSync(picture) ? 0 : 1);
