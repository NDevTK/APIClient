// Compares pictures of pages by Chrome, without a graphics processor, with those of `examples/picture.rs`. Of a page only its elements
// are taken, and one sheet; no script of it runs and nothing leaves.
//
//   node renderer/paint/tests/pictures.mjs <chrome> <built examples/picture> [--out <directory>] [--font <file>] <page.html>[,<sheet.css>]...
//
// A sheet that is not named is the page's own first style element. --font has both draw all texts with that one. --out writes for each
// page three pictures: Chrome's, ours, and one that is white where they are equal.
//
// Of the pages of cases/, drawn with Ahem alone, it writes the corner of Chrome's picture beside them, for `cargo test -p renderer-paint`:
//
//   node renderer/paint/tests/pictures.mjs <chrome> --cases [<name>]...
//
// With --in renderer/page/tests/pictures it does so for the pages there, whose frames and canvases are drawn as well,
// and with --carets instead of --cases it writes where the caret is in each case of the page that is named. With --zoom 1.25 it goes to the
// file `<name>@1.25.txt`, for a page that a person has so many times as large.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync, inflateSync } from "node:zlib";

const [WIDTH, HEIGHT] = [1280, 720];
const args = process.argv.slice(2);
const option = name => { const at = args.indexOf(name); return at < 0 ? undefined : args.splice(at, 2)[1]; };
const out = option("--out"), font = option("--font"), folder = option("--in"), zoom = option("--zoom");
const [chrome, program, ...pages] = args;

// Chrome's DevTools protocol over two pipes: messages that end in a zero byte.
async function browser() {
  const profile = mkdtempSync(join(tmpdir(), "pictures-"));
  if (zoom) {
    // chrome/browser/ui/zoom/chrome_zoom_level_prefs.h: the zoom of all sites, by the partition, as a power of 1.2.
    mkdirSync(join(profile, "Default"));
    const default_zoom_level = { x: Math.log(zoom) / Math.log(1.2) };
    writeFileSync(join(profile, "Default", "Preferences"), JSON.stringify({ partition: { default_zoom_level } }));
  }
  const child = spawn(chrome, ["--headless", "--no-sandbox", "--disable-gpu", "--force-color-profile=srgb", "--no-proxy-server",
    "--host-resolver-rules=MAP * 127.0.0.1", "--remote-debugging-pipe", `--user-data-dir=${profile}`, "about:blank"],
    { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
  const waiting = new Map();
  let rest = Buffer.alloc(0), last = 0;
  child.stdio[4].on("data", part => {
    rest = Buffer.concat([rest, part]);
    for (let end; (end = rest.indexOf(0)) >= 0; rest = rest.subarray(end + 1)) {
      const { id, result, error } = JSON.parse(rest.subarray(0, end));
      if (error) throw new Error(JSON.stringify(error));
      waiting.get(id)?.(result);
      waiting.delete(id);
    }
  });
  const send = (method, params = {}, sessionId) => new Promise(resolve => {
    waiting.set(++last, resolve);
    child.stdio[3].write(JSON.stringify({ id: last, method, params, sessionId }) + "\0");
  });
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
  const page = (method, params) => send(method, params, sessionId);
  await page("Emulation.setDeviceMetricsOverride", { width: WIDTH, height: HEIGHT, deviceScaleFactor: 1, mobile: false });
  const end = async () => {
    child.kill();
    await new Promise(resolve => child.on("exit", resolve));
    rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
  };
  return { page, end };
}

const show = async (html, css, font) => {
  document.open();
  document.write("<!doctype html>");
  document.close();
  const parsed = new DOMParser().parseFromString(html, "text/html");
  // Those of a case are its own, and draw on its canvases.
  const scripts = font ? [...parsed.querySelectorAll("script")].map(e => e.textContent) : [];
  for (const e of parsed.querySelectorAll("style, script, noscript")) e.textContent = "";
  for (const e of parsed.querySelectorAll("link")) e.removeAttribute("href");
  for (const e of parsed.querySelectorAll("iframe, video, img:not([src^='data:'])")) e.removeAttribute("src");
  document.replaceChild(document.adoptNode(parsed.documentElement), document.documentElement);
  if (font) document.fonts.add(await new FontFace("Given", `url(data:font/ttf;base64,${font})`).load());
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(css + (font ? "* { font-family: Given !important }" : ""));
  document.adoptedStyleSheets = [sheet];
  await document.fonts.ready;
  for (const text of scripts) document.body.append(Object.assign(document.createElement("script"), { textContent: text }));
  const isThere = frame => frame.contentDocument.readyState === "complete" && (!frame.srcdoc || frame.contentDocument.URL === "about:srcdoc")
    && [...frame.contentDocument.querySelectorAll("iframe")].every(isThere);
  while (![...document.querySelectorAll("iframe")].every(isThere)) await new Promise(resolve => setTimeout(resolve, 10));
  await Promise.all([...document.images].map(image => image.decode().catch(() => {})));
  // Of a change Chrome draws anew only what it touched, cut there, and an edge at an angle is then another one by a little. So the last
  // change is one of the whole page.
  for (const opacity of ["0", ""]) {
    document.documentElement.style.opacity = opacity;
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  }
};

// The pixels of a PNG of eight bits without interlace, four bytes each.
function decode(png) {
  let at = 8, head;
  const parts = [];
  while (at < png.length) {
    const length = png.readUInt32BE(at), type = png.toString("latin1", at + 4, at + 8), data = png.subarray(at + 8, at + 8 + length);
    if (type === "IHDR") head = data;
    if (type === "IDAT") parts.push(data);
    at += 12 + length;
  }
  const [width, height, colors] = [head.readUInt32BE(0), head.readUInt32BE(4), { 2: 3, 6: 4 }[head[9]]];
  const bytes = inflateSync(Buffer.concat(parts)), pixels = Buffer.alloc(width * height * 4, 255), row = width * colors;
  let above = Buffer.alloc(row);
  for (let y = 0; y < height; y++) {
    const kind = bytes[y * (row + 1)], own = bytes.subarray(y * (row + 1) + 1, (y + 1) * (row + 1));
    for (let x = 0; x < row; x++) {
      const a = x < colors ? 0 : own[x - colors], b = above[x], c = x < colors ? 0 : above[x - colors];
      const p = a + b - c, [pa, pb, pc] = [a, b, c].map(v => Math.abs(p - v));
      own[x] += [0, a, b, (a + b) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? b : c][kind];
    }
    for (let x = 0; x < width; x++) own.copy(pixels, (y * width + x) * 4, x * colors, x * colors + colors);
    above = own;
  }
  return pixels;
}

function encode(width, height, pixels) {
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]), ends = Buffer.alloc(8);
    ends.writeUInt32BE(data.length);
    ends.writeUInt32BE(crc32(body), 4);
    return Buffer.concat([ends.subarray(0, 4), body, ends.subarray(4)]);
  };
  const head = Buffer.from([0, 0, 0, 0, 0, 0, 0, 0, 8, 6, 0, 0, 0]), rows = [];
  head.writeUInt32BE(width);
  head.writeUInt32BE(height, 4);
  for (let y = 0; y < height; y++) rows.push(Buffer.of(0), pixels.subarray(y * width * 4, (y + 1) * width * 4));
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", head), chunk("IDAT", deflateSync(Buffer.concat(rows))), chunk("IEND", Buffer.alloc(0))]);
}

// What Chrome draws of a page.
async function draw(page, name, css, font) {
  const html = readFileSync(name, "utf8"), own = /<style>(.*?)<\/style>/s.exec(html)?.[1] ?? "";
  const given = [html, css ?? own, font && readFileSync(font).toString("base64")].map(v => JSON.stringify(v) ?? "undefined").join();
  const { exceptionDetails } = await page("Runtime.evaluate", { expression: `(${show})(${given})`, awaitPromise: true });
  if (exceptionDetails) throw new Error(JSON.stringify(exceptionDetails));
  return { css: css ?? own, pixels: decode(Buffer.from((await page("Page.captureScreenshot", { format: "png" })).data, "base64")) };
}

async function writeCases(page, names) {
  // As large as every case is, which tests/pictures.rs has as well.
  const [width, height] = [200, 240];
  const cases = folder ? join(folder, "/") : fileURLToPath(new URL("cases/", import.meta.url)), ahem = fileURLToPath(new URL("../../layout/tests/Ahem.ttf", import.meta.url));
  const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();
  for (const file of readdirSync(cases).filter(file => file.endsWith(".html") && (!names.length || names.includes(file.slice(0, -5))))) {
    const { pixels } = await draw(page, cases + file, undefined, ahem);
    const rows = Array.from({ length: height }, (_, y) => {
      const runs = [];
      for (let x = 0; x < width;) {
        const at = x, color = pixels.readUInt32BE((y * WIDTH + x) * 4);
        while (x < width && pixels.readUInt32BE((y * WIDTH + x) * 4) === color) x++;
        runs.push((color >>> 8).toString(16).padStart(6, "0") + (x - at > 1 ? `*${x - at}` : ""));
      }
      return runs.join(" ");
    });
    writeFileSync(`${cases}${file.slice(0, -5)}${zoom ? `@${zoom}` : ""}.txt`, [`# ${version}, drawn in software`, ...rows, ""].join("\n"));
    console.log(file);
  }
}

// Where a caret is drawn in each of the cases that a page of --in has, which its script tells apart by `which`: what differs from the same
// page with `hides`, by its left and upper edge, its size and the colour of its first pixel, or nothing.
async function writeCarets(page, name) {
  const file = join(folder, `${name}.html`), markup = readFileSync(file, "utf8");
  const ahem = readFileSync(fileURLToPath(new URL("../../layout/tests/Ahem.ttf", import.meta.url))).toString("base64");
  const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();
  await page("Emulation.setFocusEmulationEnabled", { enabled: true });
  const lines = [];
  for (let which = 0, count = 1; which < count; which++) {
    const drawn = async hides => {
      const html = markup.replace("which = 0, hides = false", `which = ${which}, hides = ${hides}`);
      const given = [html, /<style>(.*?)<\/style>/s.exec(html)[1], ahem].map(v => JSON.stringify(v)).join();
      const { exceptionDetails } = await page("Runtime.evaluate", { expression: `(${show})(${given})`, awaitPromise: true });
      if (exceptionDetails) throw new Error(JSON.stringify(exceptionDetails));
      count = Number((await page("Runtime.evaluate", { expression: "document.title" })).result.value);
      return decode(Buffer.from((await page("Page.captureScreenshot", { format: "png" })).data, "base64"));
    };
    const without = await drawn(true);
    let found;
    // It may be out of sight by its blinking.
    for (let i = 0; i < 4 && !found; i++) {
      const pixels = await drawn(false), all = [];
      for (let i = 0; i < pixels.length; i += 4) if (pixels.readUInt32BE(i) !== without.readUInt32BE(i)) all.push([i / 4 % WIDTH, Math.floor(i / 4 / WIDTH), pixels.readUInt32BE(i) >>> 8]);
      if (!all.length) continue;
      const [xs, ys] = [0, 1].map(axis => all.map(of => of[axis]));
      const [left, top] = [Math.min(...xs), ys[0]], size = [Math.max(...xs) - left + 1, ys.at(-1) - top + 1];
      found = [left, top, ...size, all[0][2].toString(16).padStart(6, "0")].join(" ") + (size[0] * size[1] === all.length ? "" : " in parts");
    }
    lines.push(found ?? "none");
  }
  writeFileSync(join(folder, `${name}.txt`), [`# ${version}, drawn in software`, ...lines, ""].join("\n"));
}

// The colour that most pixels have, which is the page's background.
function ground(pixels) {
  const counts = new Map();
  for (let i = 0; i < pixels.length; i += 4) {
    const color = pixels.readUInt32BE(i) >>> 8;
    counts.set(color, (counts.get(color) ?? 0) + 1);
  }
  return [...counts].reduce((most, one) => one[1] > most[1] ? one : most)[0];
}

const work = mkdtempSync(join(tmpdir(), "pictures-"));
const { page, end } = await browser();
try {
  if (program === "--cases") await writeCases(page, pages);
  else if (program === "--carets") await writeCarets(page, pages[0]);
  else for (const pair of pages) {
    const [name, sheet] = pair.split(",");
    const { css, pixels: theirs } = await draw(page, name, sheet && readFileSync(sheet, "utf8"), font);
    writeFileSync(join(work, "sheet.css"), css);
    const ran = spawnSync(program, [name, join(work, "sheet.css"), `${WIDTH}x${HEIGHT}`, ...font ? [font] : []], { maxBuffer: 2 ** 30 });
    if (ran.status !== 0) throw new Error(String(ran.stderr));
    const ours = ran.stdout, counts = [0, 0, 0, 0], drawn = Buffer.alloc(theirs.length, 255), empty = ground(theirs);
    // Of the pixels that show more than the background in one of the two, how many are equal: what an empty page cannot flatter.
    const shown = [0, 0];
    for (let i = 0; i < theirs.length; i += 4) {
      const by = Math.max(...[0, 1, 2].map(c => Math.abs(theirs[i + c] - ours[i + c])));
      counts[by === 0 ? 0 : by <= 8 ? 1 : by <= 64 ? 2 : 3]++;
      if (theirs.readUInt32BE(i) >>> 8 !== empty || ours.readUInt32BE(i) >>> 8 !== empty) shown[by === 0 ? 0 : 1]++;
      drawn.fill(255 - by, i, i + 3);
    }
    const share = (count, of) => `${(100 * count / of).toFixed(2)}%`;
    const all = counts.map(count => share(count, WIDTH * HEIGHT));
    console.log(`${basename(name)}: of what is not the background ${share(shown[0], shown[0] + shown[1])} is equal; of all pixels ${all[0]}, and ${all[1]} within 8, ${all[2]} within 64, ${all[3]} further`);
    console.log(`  not built: ${String(ran.stderr).trim()}`);
    if (out) for (const [kind, pixels] of [["chrome", theirs], ["ours", ours], ["difference", drawn]])
      writeFileSync(join(out, `${basename(name, ".html")}.${kind}.png`), encode(WIDTH, HEIGHT, pixels));
  }
} finally {
  await end();
  rmSync(work, { recursive: true });
}
