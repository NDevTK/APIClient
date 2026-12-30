// Loads each page of cases/ in real Chrome and writes what its scripts print until a while after the load event: what
// `cargo test -p renderer-page` then expects of this crate. A page's scripts print by the line that stands for /*print*/, and a
// request answers with the file of its name after as many milliseconds as its query says, and one for `echo` with what it was asked. The
// person does to a page what it names, one act after the other: `<!-- person size 500x720; move 10 20; press; release -->`. A file
// that begins with lines as `<!-- header Name: value -->` comes with these headers, and `to?address` is a redirect. `<!-- lasts 9000 -->` has
// a page wait longer than others. `<!-- at 1.25x1 1x1.5 -->` has it loaded once more for each of these, whose lines go to a file of that name:
// so many times as large by the person's zoom, on a screen with so many pixels for each of its own.
//
//   node renderer/page/tests/chrome.mjs <chrome> [<name>...]
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

const [chrome, ...names] = process.argv.slice(2);
const FILES = mkdtempSync(join(tmpdir(), "files-"));
process.on("exit", () => rmSync(FILES, { recursive: true, force: true }));
const cases = fileURLToPath(new URL("cases/", import.meta.url));
const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();
// What a document printed goes to the one that takes its place, which has the script print.js for it.
// One without an origin has no storage.
const PRINT = milliseconds => `const store = origin === "null" ? { getItem() {}, removeItem() {}, setItem() {} } : sessionStorage;
  const kept = store.getItem("printed"), lines = JSON.parse(kept || "[]"); store.removeItem("printed");
  let leaves = false; const keep = () => { if (leaves) { store.setItem("printed", JSON.stringify(lines)); } };
  window.addEventListener("pagehide", () => { leaves = true; keep(); });
  window.print = (...values) => { lines.push(values.map(String).join(" ")); keep(); };
  window.addEventListener("load", () => setTimeout(() => fetch("/answer", { method: "POST", body: JSON.stringify(lines) }), ${milliseconds}));`;
// The tests' font is one of the machine's for this Chrome, so a page has it from its first line on.
const FONTS = `<fontconfig><include ignore_missing="yes">/etc/fonts/fonts.conf</include><dir>${
  fileURLToPath(new URL("../../layout/tests/", import.meta.url))}</dir><cachedir prefix="xdg">fontconfig</cachedir></fontconfig>`;
const TYPES = { css: "text/css", json: "application/json", html: "text/html", js: "text/javascript", wrong: "text/javascript", png: "image/png", svg: "image/svg+xml", wav: "audio/wav", webm: "video/webm", mp4: "video/mp4", txt: "text/plain", xhtml: "application/xhtml+xml", xml: "text/xml" };

// Does the acts to the page by Chrome's DevTools protocol over two pipes: messages that end in a zero byte.
async function act(browser, acts) {
  const waiting = new Map();
  let rest = Buffer.alloc(0), last = 0;
  browser.stdio[4].on("data", part => {
    rest = Buffer.concat([rest, part]);
    for (let end; (end = rest.indexOf(0)) >= 0; rest = rest.subarray(end + 1)) {
      const { id, result } = JSON.parse(rest.subarray(0, end));
      waiting.get(id)?.(result);
    }
  });
  const send = (method, params = {}, sessionId) => new Promise(resolve => {
    waiting.set(++last, resolve);
    browser.stdio[3].write(`${JSON.stringify({ id: last, method, params, sessionId })}\0`);
  });
  const wait = milliseconds => new Promise(resolve => setTimeout(resolve, milliseconds));
  const page = async () => (await send("Target.getTargets")).targetInfos.find(target => target.type === "page");
  while (!(await page())?.url.startsWith("http")) await wait(1000);
  const { sessionId } = await send("Target.attachToTarget", { targetId: (await page()).targetId, flatten: true });
  const state = () => send("Runtime.evaluate", { expression: "document.readyState" }, sessionId);
  while ((await state()).result.value !== "complete") await wait(1000);
  await wait(1000);
  // Where the pointer is, which of its buttons are down, and which keys that change the others.
  const pointer = { x: 0, y: 0, buttons: 0 };
  let modifiers = 0;
  const BUTTONS = { left: 1, right: 2, middle: 4 }, MODIFIERS = { Alt: 1, Control: 2, Meta: 4, Shift: 8 };
  const KEYS = { Tab: [9, "\t"], Enter: [13, "\r"], Space: [32, " "], Escape: [27], Backspace: [8], Delete: [46], ArrowLeft: [37], ArrowUp: [38],
    ArrowRight: [39], ContextMenu: [93], F10: [121], ArrowDown: [40], Home: [36], End: [35], F2: [113], F4: [115], F8: [119], F9: [120], "-": [189, "-"], ".": [190, "."], "@": [50, "@"], ",": [188, ","], "+": [187, "+"], Process: [229], PageUp: [33], PageDown: [34], Alt: [18], Control: [17], Meta: [91], Shift: [16] };
  const SIGNS = { "-": "Minus", ".": "Period", "@": "Digit2", ",": "Comma", "+": "Equal" };
  const mouse = (type, more) => send("Input.dispatchMouseEvent", { type, ...pointer, modifiers, pointerType: "mouse", ...more }, sessionId);
  const key = (type, name) => {
    const [code, text] = KEYS[name] ?? [name.toUpperCase().charCodeAt(0), name];
    const typed = type === "keyDown" && text && !(modifiers & ~8) && name !== "Tab" ? { text } : {};
    const place = name in SIGNS ? SIGNS[name] : name in KEYS ? (name in MODIFIERS ? `${name}Left` : name) : /\d/.test(name) ? `Digit${name}` : `Key${name.toUpperCase()}`;
    return send("Input.dispatchKeyEvent", { type, key: name === "Space" ? " " : name, code: place, windowsVirtualKeyCode: code, modifiers, ...typed }, sessionId);
  };
  // The control whose files the person is to choose: `choose a.txt b.png` gives it files that have their names in them, and `choose` nothing.
  let asks = null;
  browser.stdio[4].on("data", part => { const [, node] = /"Page\.fileChooserOpened".*?"backendNodeId":(\d+)/s.exec(part) ?? []; if (node) asks = +node; });
  if (acts.some(([name]) => name === "choose")) {
    await send("Page.enable", {}, sessionId);
    await send("Page.setInterceptFileChooserDialog", { enabled: true }, sessionId);
  }
  const DO = {
    // What the person allows the page's site.
    permit: (name, setting) => send("Browser.setPermission", { permission: { name }, setting }),
    choose: (...names) => {
      const files = names.map(name => join(FILES, name));
      for (const file of files) { writeFileSync(file, basename(file)); utimesSync(file, 1e9, 1e9); }
      return send("DOM.setFileInputFiles", { files, backendNodeId: asks }, sessionId);
    },
    size: size => {
      const [width, height] = size.split("x").map(Number);
      return send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId).then(() => wait(1000));
    },
    move: (x, y) => { Object.assign(pointer, { x: +x, y: +y }); return mouse("mouseMoved"); },
    // As a real one, which says of each move which button is held: by that Blink knows it for a drag.
    drag: (x, y) => {
      Object.assign(pointer, { x: +x, y: +y });
      return mouse("mouseMoved", { button: Object.keys(BUTTONS).find(name => pointer.buttons & BUTTONS[name]) ?? "left" });
    },
    press: (button = "left", clickCount = 1) => { pointer.buttons |= BUTTONS[button]; return mouse("mousePressed", { button, clickCount: +clickCount }); },
    release: (button = "left", clickCount = 1) => { pointer.buttons &= ~BUTTONS[button]; return mouse("mouseReleased", { button, clickCount: +clickCount }); },
    // Both at once, for what goes on while a button is held.
    click: async () => { await Promise.all([DO.press(), DO.release()]); await wait(600); },
    wheel: (deltaX, deltaY) => mouse("mouseWheel", { deltaX: +deltaX, deltaY: +deltaY }),
    // The keys of the menu do it by the event of the system alone.
    down: name => { modifiers |= MODIFIERS[name] ?? 0; return key(["ContextMenu", "F10", "Process"].includes(name) ? "rawKeyDown" : "keyDown", name); },
    // What an input method has them compose, with what of it is selected, and what it has them write then.
    compose: (text = "", from = text.length, to = from) => send("Input.imeSetComposition", { text, selectionStart: +from, selectionEnd: +to }, sessionId),
    commit: (text = "") => send("Input.insertText", { text }, sessionId),
    up: name => { modifiers &= ~(MODIFIERS[name] ?? 0); return key("keyUp", name); },
  };
  for (const [name, ...given] of acts) {
    await DO[name](...given);
    await wait(150);
  }
}

// Answers a WebSocket, of which `?refuse` is none. It takes the last subprotocol, says each message again and closes as it is told:
// `bytes 3` brings three bytes, `close 3000 why` a close frame, and `drop` an end without one.
function speak(request, socket) {
  if (request.url.endsWith("?refuse")) { return socket.end("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n"); }
  const accept = createHash("sha1").update(`${request.headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest("base64");
  const protocol = request.headers["sec-websocket-protocol"]?.split(", ").pop();
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n${
    protocol ? `Sec-WebSocket-Protocol: ${protocol}\r\n` : ""}\r\n`);
  const send = (first, body) => socket.write(Buffer.concat([Buffer.from([first, body.length]), body]));
  let closes = false;
  const close = (code, reason) => {
    closes = true;
    const body = Buffer.alloc(2 + Buffer.byteLength(reason));
    body.writeUInt16BE(code);
    body.write(reason, 2);
    send(0x88, code ? body : Buffer.alloc(0));
  };
  let rest = Buffer.alloc(0);
  socket.on("error", () => {}).on("data", part => {
    rest = Buffer.concat([rest, part]);
    // No page sends more than 125 bytes at a time.
    for (let size; rest.length >= 6 && rest.length >= (size = 6 + (rest[1] & 127)); rest = rest.subarray(size)) {
      const mask = rest.subarray(2, 6), body = Buffer.from(rest.subarray(6, size).map((byte, i) => byte ^ mask[i % 4]));
      const [does, ...given] = body.toString().split(" ");
      if ((rest[0] & 15) === 8) { if (!closes) send(0x88, body); socket.end(); }
      else if (does === "bytes") send(0x82, Buffer.from([...Array(+given[0]).keys()]));
      else if (does === "close") close(+given[0], given.slice(1).join(" "));
      else if (does === "drop") socket.destroy();
      else send(rest[0], body);
    }
  });
}

// Sends the pieces of an event stream one after another, as `/events?status=…&type=…&stays&parts=…|…` names them, and ends behind the last
// unless it `stays`. `$last` is the last event's id that the request says.
async function streams(request, response, search) {
  const given = Object.fromEntries(search.slice(1).split("&").map(of => [of.split("=")[0], of.slice(of.indexOf("=") + 1)]));
  response.writeHead(+(given.status ?? 200), { "content-type": unescape(given.type ?? "text/event-stream") });
  for (const part of given.parts.split("|")) {
    response.write(Buffer.from(unescape(part).replace("$last", request.headers["last-event-id"] ?? "none"), "latin1"));
    await new Promise(done => setTimeout(done, 20));
  }
  if (!("stays" in given)) response.end();
}

// Sends the head of an answer, and each of its pieces so many milliseconds behind the one before, as
// `/pieces?gap=…&type=…&status=…&length=…&store=…&ends=…&parts=…|…` names them: it ends with the last, or is `cut`, or `stays`.
async function comes(response, search) {
  const given = Object.fromEntries(search.slice(1).split("&").map(of => [of.split("=")[0], of.slice(of.indexOf("=") + 1)]));
  response.writeHead(+(given.status ?? 200), { "content-type": given.type ?? "application/x-a", ...given.length && { "content-length": given.length }, ...given.store && { "cache-control": given.store } });
  response.flushHeaders();
  for (const part of given.parts?.split("|") ?? []) {
    await new Promise(done => setTimeout(done, +(given.gap ?? 100)));
    response.write(Buffer.from(unescape(part), "latin1"));
  }
  if (given.ends === "cut") setTimeout(() => response.destroy(), 20);
  else if (given.ends !== "stays") response.end();
}

// The Chrome that runs, which ends with this program, also where that is stopped from outside.
let running = null;
process.on("exit", () => running?.kill());
for (const signal of ["SIGTERM", "SIGINT", "SIGHUP"]) process.on(signal, () => process.exit(1));

async function load(name, [zoom, scale] = [1, 1]) {
  const page = readFileSync(join(cases, `${name}.html`), "utf8");
  const named = /<!-- person ([^>]*) -->/.exec(page), lasts = /<!-- lasts (\d+) -->/.exec(page);
  const acts = named?.[1].split(/;\s*/).map(act => act.trim().split(/\s+/));
  const print = PRINT(acts ? 5000 + 200 * acts.length + 1000 * acts.filter(([act]) => act === "size").length : +(lasts?.[1] ?? 6500));
  let answered;
  const answer = new Promise(resolve => { answered = resolve; });
  const server = createServer((request, response) => {
    if (request.method === "POST" && request.url === "/answer") {
      const parts = [];
      request.on("data", part => parts.push(part)).on("end", () => { response.end(); answered(JSON.parse(Buffer.concat(parts))); });
      return;
    }
    const { pathname, search } = new URL(request.url, "http://localhost");
    if (pathname === "/echo") {
      const parts = [];
      return request.on("data", part => parts.push(part)).on("end", () => setTimeout(() => {
        const headers = Object.fromEntries(Object.entries(request.headers).filter(([name]) => name.startsWith("x-") || name === "content-type").sort());
        response.setHeader("content-type", "application/json");
        response.end(JSON.stringify({ method: request.method, url: request.url, headers, body: Buffer.concat(parts).toString() }));
      }, parseInt(search.slice(1)) || 0));
    }
    if (pathname === "/to") { response.writeHead(302, { location: decodeURIComponent(search.slice(1)), "access-control-allow-origin": "*" }); return response.end(); }
    if (pathname === "/pieces") return comes(response, search);
    if (pathname === "/events") return streams(request, response, search);
    if (pathname === "/print.js") { response.setHeader("content-type", TYPES.js); return response.end(`{${print}}`); }
    const file = join(cases, pathname.slice(1));
    setTimeout(() => {
      if (pathname === "/favicon.ico" || !existsSync(file)) { response.statusCode = 404; return response.end(); }
      response.setHeader("content-type", TYPES[file.split(".").pop()]);
      const range = /^bytes=(\d+)-$/.exec(request.headers.range || "");
      if (range) {
        const bytes = readFileSync(file);
        response.writeHead(206, { "accept-ranges": "bytes", "content-range": `bytes ${range[1]}-${bytes.length - 1}/${bytes.length}` });
        return response.end(bytes.subarray(Number(range[1])));
      }
      if (/\.(png|mp4|webm)$/.test(file)) return response.end(readFileSync(file));
      for (const [, name, value] of readFileSync(file, "utf8").matchAll(/^(?:<!--|\/\/) header ([\w-]+): (.*?)(?: -->)?$/gm)) response.appendHeader(name, value);
      response.end(readFileSync(file, "utf8").replace("/*print*/", () => `{${print}}`));
    }, Number(search.slice(1)));
  });
  server.on("upgrade", speak);
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const profile = mkdtempSync(join(tmpdir(), "renderer-page-"));
  writeFileSync(join(profile, "fonts.conf"), FONTS);
  if (zoom !== 1) {
    // chrome/browser/ui/zoom/chrome_zoom_level_prefs.h: the zoom of all sites, by the partition, as a power of 1.2.
    mkdirSync(join(profile, "Default"));
    const default_zoom_level = { x: Math.log(zoom) / Math.log(1.2) };
    writeFileSync(join(profile, "Default", "Preferences"), JSON.stringify({ partition: { default_zoom_level } }));
  }
  const browser = spawn(chrome, ["--headless=new", "--window-size=1280,807", "--disable-infobars", "--no-sandbox", "--no-proxy-server", "--host-resolver-rules=MAP * 127.0.0.1",
    ...acts ? ["--remote-debugging-pipe"] : [], ...scale !== 1 ? [`--force-device-scale-factor=${scale}`] : [], `--user-data-dir=${profile}`, `http://127.0.0.1:${server.address().port}/${name}.html`],
    { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"], env: { ...process.env, FONTCONFIG_FILE: join(profile, "fonts.conf") } });
  const ended = new Promise((_, reject) => browser.on("exit", () => reject(new Error("Chrome ended without an answer"))));
  running = browser;
  if (acts) act(browser, acts);
  const lines = await Promise.race([answer, ended]);
  const exit = ended.catch(() => {});
  browser.kill();
  await exit;
  server.closeAllConnections();
  server.close();
  try { rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 }); } catch { /* Chrome still writes there. */ }
  return lines;
}

for (const file of readdirSync(cases).filter(file => file.endsWith(".html"))) {
  const name = file.slice(0, -5);
  if (names.length && !names.includes(name)) continue;
  const sizes = /<!-- at ([^>]*) -->/.exec(readFileSync(join(cases, file), "utf8"))?.[1].split(" ") ?? [];
  for (const size of ["", ...sizes]) {
    const lines = await load(name, size ? size.split("x").map(Number) : undefined);
    writeFileSync(`${cases}${name}${size && `@${size}`}.txt`, `${[`# ${version}`, ...lines].join("\n")}\n`);
    console.log(`${file} ${size}: ${lines.length} lines`);
  }
}
