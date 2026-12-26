// Loads each page of cases/ in real Chrome and writes what its scripts print until a while after the load event: what
// `cargo test -p renderer-page` then expects of this crate. A page's scripts print by the line that stands for /*print*/, and a
// request answers with the file of its name after as many milliseconds as its query says, and one for `echo` with what it was asked. The
// window of a page that names sizes (`<!-- window 500x720 -->`) has each of them, a second after the other.
//
//   node renderer/page/tests/chrome.mjs <chrome> [<name>...]
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const [chrome, ...names] = process.argv.slice(2);
const cases = fileURLToPath(new URL("cases/", import.meta.url));
const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();
// What a document printed goes to the one that takes its place, which has the script print.js for it.
const PRINT = `const kept = sessionStorage.getItem("printed"), lines = JSON.parse(kept || "[]"); sessionStorage.removeItem("printed");
  let leaves = false; const keep = () => { if (leaves) { sessionStorage.setItem("printed", JSON.stringify(lines)); } };
  window.addEventListener("pagehide", () => { leaves = true; keep(); });
  window.print = (...values) => { lines.push(values.map(String).join(" ")); keep(); };
  window.addEventListener("load", () => setTimeout(() => fetch("/answer", { method: "POST", body: JSON.stringify(lines) }), 6500));`;
// The tests' font is one of the machine's for this Chrome, so a page has it from its first line on.
const FONTS = `<fontconfig><include ignore_missing="yes">/etc/fonts/fonts.conf</include><dir>${
  fileURLToPath(new URL("../../layout/tests/", import.meta.url))}</dir><cachedir prefix="xdg">fontconfig</cachedir></fontconfig>`;
const TYPES = { css: "text/css", json: "application/json", html: "text/html", js: "text/javascript", png: "image/png", svg: "image/svg+xml" };

// Has the page's window take the sizes, by Chrome's DevTools protocol over two pipes: messages that end in a zero byte.
async function resize(browser, sizes) {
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
  const wait = () => new Promise(resolve => setTimeout(resolve, 1000));
  const page = async () => (await send("Target.getTargets")).targetInfos.find(target => target.type === "page");
  while (!(await page())?.url.startsWith("http")) await wait();
  const { sessionId } = await send("Target.attachToTarget", { targetId: (await page()).targetId, flatten: true });
  const state = () => send("Runtime.evaluate", { expression: "document.readyState" }, sessionId);
  while ((await state()).result.value !== "complete") await wait();
  await wait();
  for (const [width, height] of sizes) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
    await wait();
  }
}

async function load(name) {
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
    if (pathname === "/print.js") { response.setHeader("content-type", TYPES.js); return response.end(`{${PRINT}}`); }
    const file = join(cases, pathname.slice(1));
    setTimeout(() => {
      if (pathname === "/favicon.ico" || !existsSync(file)) { response.statusCode = 404; return response.end(); }
      response.setHeader("content-type", TYPES[file.split(".").pop()]);
      if (file.endsWith(".png")) return response.end(readFileSync(file));
      response.end(readFileSync(file, "utf8").replace("/*print*/", () => `{${PRINT}}`));
    }, Number(search.slice(1)));
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const profile = mkdtempSync(join(tmpdir(), "renderer-page-"));
  writeFileSync(join(profile, "fonts.conf"), FONTS);
  const named = /<!-- window ([^>]*) -->/.exec(readFileSync(join(cases, `${name}.html`), "utf8"));
  const sizes = named?.[1].split(" ").map(size => size.split("x").map(Number));
  const browser = spawn(chrome, ["--headless=new", "--window-size=1280,807", "--disable-infobars", "--no-sandbox", "--no-proxy-server", "--host-resolver-rules=MAP * 127.0.0.1",
    ...sizes ? ["--remote-debugging-pipe"] : [], `--user-data-dir=${profile}`, `http://127.0.0.1:${server.address().port}/${name}.html`],
    { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"], env: { ...process.env, FONTCONFIG_FILE: join(profile, "fonts.conf") } });
  const ended = new Promise((_, reject) => browser.on("exit", () => reject(new Error("Chrome ended without an answer"))));
  if (sizes) resize(browser, sizes);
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
  const lines = await load(name);
  writeFileSync(`${cases}${name}.txt`, `${[`# ${version}`, ...lines].join("\n")}\n`);
  console.log(`${file}: ${lines.length} lines`);
}
