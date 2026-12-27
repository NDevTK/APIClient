// Compares the rectangles of every element of pages in Chrome (getClientRects) with those that `examples/places.rs` finds. Of a page only
// its elements are taken, and one sheet; no script of it runs and nothing leaves.
//
//   node renderer/layout/tests/places.mjs <chrome> <built examples/places> [--all] <page.html>,<sheet.css>...
//
// Of the pages of cases/, whose sheet is their own style element and whose font is Ahem, it writes what Chrome says beside them, for
// `cargo test -p renderer-layout`:
//
//   node renderer/layout/tests/places.mjs <chrome> --cases [<name>]...
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { ask } from "../../idl/ask.mjs";

const VIEWPORT = [1280, 720];
const [chrome, program, ...rest] = process.argv.slice(2);
const isAll = rest[0] === "--all" && rest.shift();
const embedded = value => JSON.stringify(value).replaceAll("<", "\\u003c");

// A row for each element: its name, its rectangles, its display and what it goes by.
const places = (html, css, font = "") => ask(chrome, `
    const [html, css, font, [width, height]] = ${embedded([html, css, font, VIEWPORT])};
    const frame = document.createElement("iframe");
    frame.style = "border:0;position:absolute;left:0;top:0;width:" + width + "px;height:" + height + "px";
    frame.srcdoc = "<!doctype html>";
    await new Promise(resolve => { frame.onload = resolve; document.body.append(frame); });
    const window = frame.contentWindow, document_ = window.document;
    const parsed = new window.DOMParser().parseFromString(html, "text/html");
    for (const e of parsed.querySelectorAll("style, script, noscript")) e.textContent = "";
    for (const e of parsed.querySelectorAll("link")) e.removeAttribute("href");
    for (const e of parsed.querySelectorAll("iframe, img, video")) e.removeAttribute("src");
    document_.replaceChild(document_.adoptNode(parsed.documentElement), document_.documentElement);
    if (font) document_.fonts.add(await new window.FontFace("Ahem", "url(data:font/ttf;base64," + font + ")").load());
    const made = text => { const sheet = new window.CSSStyleSheet({ baseURL: "http://a.test/" }); sheet.replaceSync(text); return sheet; };
    document_.adoptedStyleSheets = [made(css)];
    await document_.fonts.ready;
    return [...document_.querySelectorAll("*")].map(e =>
      [e.localName, [...e.getClientRects()].map(r => [r.x, r.y, r.width, r.height].join(",")).join(" "),
        window.getComputedStyle(e).display, e.id || e.className?.baseVal || e.className]);`);

if (program === "--cases") {
  const cases = fileURLToPath(new URL("cases/", import.meta.url));
  const font = readFileSync(new URL("Ahem.ttf", import.meta.url)).toString("base64");
  const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();
  for (const file of readdirSync(cases).filter(file => file.endsWith(".html") && (!rest.length || rest.includes(file.slice(0, -5))))) {
    const html = readFileSync(cases + file, "utf8");
    const rows = await places(html, /<style>(.*?)<\/style>/s.exec(html)?.[1] ?? "", font);
    writeFileSync(`${cases}${file.slice(0, -5)}.txt`, [`# ${version}`, ...rows.map(row => `${row[0]} ${row[1]}`), ""].join("\n"));
    console.log(`${file}: ${rows.length} elements`);
  }
  process.exit();
}

for (const pair of rest) {
  const [page, sheet] = pair.split(",");
  const theirs = await places(new TextDecoder().decode(readFileSync(page)), sheet ? readFileSync(sheet, "utf8") : "");
  const ran = spawnSync(program, [page, sheet ?? "none"], { encoding: "utf8", maxBuffer: 2 ** 30 });
  if (ran.status !== 0) throw new Error(ran.stderr);
  const ours = ran.stdout.trimEnd().split("\n").map(line => [line.slice(0, line.indexOf(" ")), line.slice(line.indexOf(" ") + 1)]);
  if (ours.length !== theirs.length) throw new Error(`${page}: ${theirs.length} elements in Chrome, ${ours.length} here`);
  let same = 0, sized = 0, shown = 0;
  const wrong = [];
  const size = rects => rects.split(" ").map(r => r.split(",").slice(2).join()).join(" ");
  theirs.forEach(([tag, rects, display, name], i) => {
    if (rects) shown++;
    if (rects === ours[i][1]) { if (rects) same++; return; }
    if (rects && size(rects) === size(ours[i][1])) sized++;
    wrong.push(`${i} ${tag} ${display} ${String(name).slice(0, 40)}\n    Chrome ${rects.slice(0, 160)}\n    here   ${ours[i][1].slice(0, 160)}`);
  });
  console.log(`${basename(page)}: of ${shown} elements with boxes ${same} are where Chrome has them, and ${sized} others are of the same size`);
  console.log(ran.stderr.trimEnd().replace(/^/gm, "  "));
  for (const line of isAll ? wrong : wrong.slice(0, 12)) console.log(`  ${line}`);
}
