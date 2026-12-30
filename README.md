# APIClient

A web browser that maps a site's API and finds its script-injection holes while you look at the page.

It loads an address as Chrome does and runs the page's own, unmodified JavaScript. Wherever a value the page cannot
know (part of the address, a server's reply, a stored key, a click) decides a branch, it runs both sides, each in its
own copy of the page that can be paused and resumed. One run gives two views:

- **The app's API**, including endpoints the page never called, with example keys and values and the input that reaches
  each one. A single-page app ships the same code to everyone, so this shows much of the logged-in API while logged out.
- **Security findings**: cross-site scripting, and requests that bring an attacker's server what only the page has, each proven by running the attack
  the engine built.

![The window: the sign-in page of a Directus without an account on the left, and on the right the requests of its code that have to do with "auth", with their fields](docs/screenshots/solver-panel-surface.png)

It fetches what the page's code would fetch, also behind checks that your visit does not pass, as you and with your cookies: GET requests, slowly,
up to a limit for each page. A site that does something at a GET does it then. A POST and its like are listed with their fields, for you to send.
`SECURITY.md` has the full model.

## The window

Each page has a tab on top, with its title: **+** or Ctrl+T opens one, its cross, the middle button or Ctrl+W closes it,
Ctrl+Tab goes to the next, and you can drag it to another place. A link opens in one behind with Ctrl or the middle button.
Below stand back, forward, reload or stop, and the address, which you can type in. The label before the address, or Ctrl+Shift+L,
takes words and a colour of yours for that exact origin, which stand before its address from then on. The button
at the address, or Ctrl+I, shows what holds for the page's site, to change it there: how its pages come, whether it may see the text that you copied, your
label, and what it keeps on your disk. It isolates a site too, with all below its domain: no other site can open it, show it or ask it for anything from then
on, and you reach it as ever. There you put one behind a password of yours too, which seals what it keeps here, asks for it before the site opens, and locks it
with its last tab, and on Windows as your screen locks or the machine goes to sleep. The count at the right of the address, or
F12, closes and opens the solver panel, which fills in while the run goes on; drag its left edge to make it wider. The switch in its head turns the
solver off for all sites, and the box at the address for one, such as your bank: then it runs nothing and sends nothing there. The page
stands beside it and takes clicks, the wheel and the keys, once you have clicked in it: select, copy and paste, find words with
Ctrl+F, zoom with Ctrl and +, - or the wheel, the menu of the second button, downloads, and the shortcuts of Chrome. You stay signed in to a site
from one start to the next; Ctrl+Shift+Delete lists the sites that keep something, and takes it away for one or for all. Of images it draws PNG, JPEG, GIF,
WebP, AVIF, JPEG XL, BMP, ICO and SVG, the first picture of an animation alone.

| Tab | What it lists |
|---|---|
| Findings | Attacks the solver ran in this browser and saw work. An empty list never means that a page is safe. |
| API | The requests of the page's code, a line for each endpoint with the number of its forms, and the pages it leads to. Each line says who sent it: the page, you, the solver, or nobody yet. The solver fetches each GET that it finds and goes on with the reply, up to a limit for each page; any other method, such as the POST of a form, waits for you to send it. One that the page does not send by itself and that an attacker's link or message has it send is marked "Attacker reachable", with what does it, and stands first: that is information, and no finding. **Attacker’s only** leaves those. |
| Gaps | The unbuilt engine features this page ran into. Results after one may be incomplete. |

A record opens to its details: what the request needs, such as a key, cookies or its origin, each field with a value to use and
where that comes from, whether the page sends it by itself or an attacker has it do so, through what and by which steps, and the questions of the page that lead there. A value that nobody has is
marked as made up. A request can be copied as an address, `curl`, `fetch()` or HTTP. **Send…** opens it as a form with a field for
each value. Where the page signs a request or puts a token or the time in it, **Compose** has the page's own code make it again with
what you changed. What you send goes out as the page would send it, after the window has shown it to you where it takes your cookies or
may change something.

![One of these requests as a form: the email, the password and the mode that the page's code sends with it, each with a value, and below what goes out](docs/screenshots/solver-panel-request.png)

**PoC page** copies the steps as one HTML file an attacker would host. Its buttons open the page and post the messages. What
the victim has to do, such as a click, is written out for you to do by hand, and nothing in the file runs on the site under
test. Its first lines say whether the attack has fired, what no run asked the server and where the file has to be hosted.

Not built yet: a value for each field of a request that the page never sent (many say "no value known"), lists in a
page's editors, dragging from one window of the browser to another, or out of it on macOS, the sound of Web Audio, sounds in Opus, Vorbis and FLAC, the pictures of videos in VP8, VP9 and AV1, videos of 60 pictures a second in 1080p without a stutter, printing, the system's own choice of files on Windows and macOS, the places that attacker input reached without a proof, the events that others can cause, and a view of the worlds a run forked.

## Running a downloaded build

**[Download it from the project's page](https://ndevtk.github.io/APIClient/)**, for Linux (x64, as new as Ubuntu 22.04 or Debian 12), Windows 10
and 11 (x64) and macOS (Apple silicon). It is built each night and put there once it opened a page on its own system. It is early software:
use it for sites you may test. The programs are not signed, so Windows and macOS have to be told once that you want to start them.

**Linux.** Unpack it and start it, with an address or without one:

```
tar -xzf apiclient-linux-x64.tar.gz
cd apiclient-linux-x64
./apiclient-host
```

Ubuntu 23.10 and later restrict what the browser's sandbox is built on, so it says so and does not start. Allow this directory's programs once,
as Ubuntu allows Chrome: `sudo bash apparmor/install.sh "$PWD/*"`. A minimal system may have to add `libxkbcommon-x11-0`.
`./menu/install.sh` puts the browser with its icon in the desktop's menu, and among the browsers that the system can open links with.

**Windows.** Extract the file and start `apiclient-host` with a double click. Windows marks what was downloaded, and asks about programs that are not
signed; in PowerShell, this takes the mark from those in the directory and starts the browser:

```
Get-ChildItem | Unblock-File
.\apiclient-host.exe
```

Smart App Control refuses programs that are not signed, so it has to be off.

**macOS.** Unpack it, lift the quarantine of a downloaded file once, and start it:

```
tar -xzf apiclient-macos-arm64.tar.gz
cd apiclient-macos-arm64
xattr -dr com.apple.quarantine .
./apiclient-host
```

The profile is kept in `~/.local/share/apiclient`, `%LOCALAPPDATA%\APIClient` or `~/Library/Application Support/APIClient`; `APICLIENT_DATA`
moves it. Behind a proxy that reads TLS, `APICLIENT_CA_BUNDLE` names a PEM file with its CA, which is added as Chrome's enterprise policy
would. The logins in it (what the sites keep: cookies, local storage, caches, service workers), the history, the last tabs and what you set for sites are sealed with a key that your system keeps, so a copied profile does not sign anybody in; on a Linux
without a keyring that key is a file beside them, which only you can read. The file `REVISION` says what it was built from, and `apiclient-host --sandbox-selftest` whether the sandbox holds here. Each build presents
itself as Chrome 159 on the system it runs on; on a system with no measured Chrome, such as an Intel Mac or Windows on Arm, it refuses to
start and says what is missing.

## Building

Rust is all a build needs: `rust-toolchain.toml` names the version. Node 22 runs the build script and the checks.

```
npm install
node tools/host_build.mjs        # the three programs into out/, for release
node tools/host_build.mjs dev    # the same with debug assertions armed
```

The downloads for Linux, Windows and macOS are built by GitHub (`.github/workflows/packages.yml`).

### Running it

```
out/apiclient-host [<address>] [--user-data-dir <profile directory>] [--additional-trust-anchors <pem>]
```

The page and the solver's work on it are two processes, so the page draws and scrolls while the solver runs, and either may end without
the other.

With `--seed <address>` in place of a plain address it runs without a window. `--user-data-dir` is the profile, as Chromium names it: what the host
keeps across sessions lives there. On Windows a browser that nobody reads from says nothing: `--enable-logging` has it write `apiclient_debug.log` in the profile.

The host writes its records to stderr as JSON lines: the requests it sends (`@SEND`), and of the pages it
solves what was proven (`@FOUND`), the requests their code composes (`@RECORD`) and what they came to that is not built (`@GAP`).

## Layout

| Path | What it is |
|---|---|
| `renderer/` | The engine: JavaScript, DOM, HTML, CSS, the event loop and the solver, in Rust, built so that a page's whole state can be forked, parked and resumed (`docs/renderer-design.md`). |
| `renderer_process/`, `messages/` | The engine as a program that seals itself in the sandbox, and the typed messages between it and the host. |
| `audio/` | What Web Audio renders, for the engine: each kind of node, as Blink computes it. |
| `media/`, `video/`, `sound/` | What is in a file of sound or video, and the decoders of its pictures and of its sound. |
| `raster/`, `fonts/`, `url/`, `unicode/`, `cookies/`, `csp/`, `mime_sniff/`, `request_headers/`, `encoding/`, `crypto/`, `math/` | What the engine and the host both build with: the rasterizer, the reader of fonts, the one parser of addresses, Unicode's tables, the rules of cookies, what a content security policy blocks, the types of files, the encodings of texts, cryptography ported from BoringSSL, and Math's functions. |
| `host/` | The program itself: the window and session (`src/`, `window`), the trusted zone that decides every request (`zone`), the network process (`net_process`) with its own TLS, HTTP and QUIC stack ported from Chromium (`net_stack`), the process that has the cookies (`cookies`), the one that makes the pictures and the sound of a page's videos (`films`), the way of sound to the system's device (`loudspeaker`), and the sandbox for Linux, Windows and macOS (`sandbox`). |
| `testing/` | Real-site runs, comparisons against real Chrome, and the CI scripts. `testing/README.md` is the guide. |
| `tools/` | Build, check and publish tools (Node). None of it ships. |

Pages run in the engine inside an operating-system sandbox, two processes for the page you visit: it, and the solver's work on it. No JavaScript runs in
the host. `docs/spec/host.md` and `docs/spec/network-stack.md` say more.

## Tests

GitHub Actions runs them, and <https://ndevtk.github.io/APIClient/> shows the results under the downloads. The raw tables are on the
`ci-results` branch under `ci/<revision>/`.

| Workflow | What it runs | When |
|---|---|---|
| `tests`, `heap` | Every test of the workspace and of the sandbox on Linux and Windows, and the heap under Miri | After each landing that reaches them |
| `test262` | The JavaScript standard's own tests, on the engine | Once a day, when the engine changed |
| `packages` | The three downloads, each built and opened on its own system, and on macOS the sandbox | Each night after a change |
| `hostile` | The browser against a renderer and servers that lie, and its parsers against made-up bytes | Daily |
| `chrome-roll` | Whether a newer major Chrome is out, and what differs | Daily |

## Contributing

`CLAUDE.md` is the specification every change follows, with rules for each area in `docs/spec/`. The licenses of the
work this builds on are in `THIRD_PARTY_LICENSES.md`.
