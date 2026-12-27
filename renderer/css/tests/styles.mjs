// Compares every longhand of getComputedStyle on every element of saved pages with what `examples/styles.rs` says of it. Of a page only its
// elements are taken, and one sheet with all of its rules; no script of it runs and nothing leaves. The root has `display: none`, so that
// Chrome gives computed values where layout would say others.
//
//   node renderer/css/tests/styles.mjs <chrome> <built examples/styles> [--pseudo <name>] <page.html>,<sheet.css>...
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { ask } from "../../idl/ask.mjs";

const VIEWPORT = [1280, 720];

// Differences whose reason is known, by the page's name (none: any page), the property, and both values. Everything else is printed.
const KNOWN = [
  { why: "Chrome has no style for what is in a video or an audio element, which are not in the flat tree", chrome: /^$/ },
  { why: "the root of the comparison is not shown", property: /^display$/, tag: /^html$/, chrome: /^none$/ },
  { why: "an img without an address and with an empty alt is a box of nothing in Chrome", tag: /^img$/,
    property: /^(width|height|inline-size|block-size|aspect-ratio)$/, chrome: /^auto$/ },
  { why: "the base of a constructed sheet does not reach what var() puts in, as that of a loaded one does", property: /-image$/, chrome: /127\.0\.0\.1/ },
  { why: "ch and ex are half an em until fonts are read", page: "mdn", property: /^margin-(left|inline-start)$/, mine: /^4px$/ },
  { why: "ch and ex are half an em until fonts are read", page: "deno", property: /^max-(width|inline-size)$/, chrome: /^(738\.105|574\.082)px$/, mine: /^(585|455)px$/ },
  { why: "ch and ex are half an em until fonts are read", page: "deno", property: /^grid-template-columns$/, chrome: /^7\.20117px /, mine: /^6px / },
  { why: "ch and ex are half an em until fonts are read", page: "wpd", property: /^padding-(left|inline-start)$/, mine: /^8\.4px$/ },
  { why: "ch and ex are half an em until fonts are read", page: "linear", property: /^max-(width|inline-size)$/, chrome: /^(565\.25|413\.125)px$/, mine: /^(448|320)px$/ },
  { why: "animations are not built", page: "linear", property: /^pointer-events$/, chrome: /^none$/, mine: /^auto$/ },
  { why: "animations are not built", page: "linear", property: /^(opacity|translate|filter|mask-image)$/, chrome: /^(0|0px .*|blur\(6px\)|radial-gradient\(200px .*)$/ },
  { why: "Chrome keeps the calc() of a presentation attribute's number", property: /^stroke-dasharray$/, chrome: /^calc\(12\.56px\)/ },
  { why: "animations are not built", page: "deno", property: /^(opacity|stroke-dashoffset)$/, chrome: /^(0|1px)$/ },
  { why: "an img takes the sizes of the picture's source that is chosen", page: "wikipedia", tag: /^img$/,
    property: /^(width|height|inline-size|block-size|aspect-ratio)$/, mine: /^(25px|auto 25 \/ 25)$/ },
];

const [chrome, program, ...rest] = process.argv.slice(2);
const pseudo = rest[0] === "--pseudo" ? rest.splice(0, 2)[1] : "";

const embedded = value => JSON.stringify(value).replaceAll("<", "\\u003c");
const number = /-?\d+\.?\d*(?:e[-+]?\d+)?/g;

// Chrome computes with single floats, whose last digits a sum in another order changes; a path has long ones.
function isRounding(a, b, property) {
  if (a.replace(number, "#") !== b.replace(number, "#")) return false;
  const [x, y] = [a, b].map(text => (text.match(number) ?? []).map(Number));
  return x.every((v, i) => Math.abs(v - y[i]) <= 2e-5 * Math.max(Math.abs(v), Math.abs(y[i]), property === "d" ? 1 : 0.05));
}

let unknown = 0;
for (const pair of rest) {
  const [page, sheet] = pair.split(",");
  const name = basename(page, ".html");
  const html = new TextDecoder().decode(readFileSync(page));
  const css = readFileSync(sheet, "utf8");
  const theirs = await ask(chrome, `
    const [html, css, pseudo, [width, height]] = ${embedded([html, css, pseudo && `::${pseudo}`, VIEWPORT])};
    const frame = document.createElement("iframe");
    frame.style = "border:0;width:" + width + "px;height:" + height + "px";
    frame.srcdoc = "<!doctype html>";
    await new Promise(resolve => { frame.onload = resolve; document.body.append(frame); });
    const window = frame.contentWindow, document_ = window.document;
    const parsed = new window.DOMParser().parseFromString(html, "text/html");
    for (const e of parsed.querySelectorAll("style, script, noscript")) e.textContent = "";
    for (const e of parsed.querySelectorAll("link")) e.removeAttribute("href");
    for (const e of parsed.querySelectorAll("iframe, img, video")) e.removeAttribute("src");
    document_.replaceChild(document_.adoptNode(parsed.documentElement), document_.documentElement);
    const made = text => { const sheet = new window.CSSStyleSheet({ baseURL: "http://a.test/" }); sheet.replaceSync(text); return sheet; };
    document_.adoptedStyleSheets = [made(css), made("html { display: none !important }")];
    const names = [...window.getComputedStyle(document_.documentElement)].filter(name => !name.startsWith("--"));
    const styles = new Map(), elements = [];
    for (const e of document_.querySelectorAll("*")) {
      const style = window.getComputedStyle(e, pseudo);
      const row = names.map(name => style.getPropertyValue(name)).join("\\t");
      if (!styles.has(row)) styles.set(row, styles.size);
      elements.push([styles.get(row), e.localName]);
    }
    return { names, elements, styles: [...styles.keys()] };`);
  const scratch = mkdtempSync(join(tmpdir(), "renderer-css-"));
  const names = join(scratch, "names");
  writeFileSync(names, `P ${theirs.names.join(" ")}\n`);
  const text = execFileSync(program, [page, sheet, names, ...(pseudo ? [pseudo] : [])], { encoding: "utf8", maxBuffer: 2 ** 30 });
  rmSync(scratch, { recursive: true });
  const elements = [], styles = [];
  for (const line of text.split("\n")) {
    if (line.startsWith("E ")) elements.push(line.split(" ").slice(1));
    if (line.startsWith("S ")) styles.push(line.slice(2).replaceAll("\\n", "\n").split("\t"));
  }
  if (elements.length !== theirs.elements.length) throw new Error(`${name}: ${theirs.elements.length} elements in Chrome, ${elements.length} here`);
  const rows = theirs.styles.map(style => style.split("\t"));
  const found = new Map(), known = new Map();
  let rounded = 0;
  theirs.elements.forEach(([style, tag], i) => {
    rows[style].forEach((value, at) => {
      const mine = styles[elements[i][0]][at], property = theirs.names[at];
      if (mine === value) return;
      if (isRounding(value, mine, property)) { rounded++; return; }
      const row = KNOWN.find(row => (row.page ?? name) === name && (row.property ?? /^/).test(property) && (row.tag ?? /^/).test(tag)
        && (row.chrome ?? /^/).test(value) && (row.mine ?? /^/).test(mine));
      const [to, key] = row ? [known, row.why] : [found, `${property}: ${value.slice(0, 80)} | here ${mine.slice(0, 80)}`];
      const [count, first] = to.get(key) ?? [0, `${tag} ${i}`];
      to.set(key, [count + 1, first]);
    });
  });
  const total = [...found.values()].reduce((sum, [count]) => sum + count, 0);
  unknown += total;
  console.log(`${name}: ${elements.length} elements, ${elements.length * theirs.names.length} values, ${total} differ without a reason, ${rounded} in the last digits`);
  for (const [why, [count]] of known) console.log(`  ${count}: ${why}`);
  for (const [what, [count, first]] of [...found].sort((a, b) => b[1][0] - a[1][0]).slice(0, 40)) console.log(`  ${count} at ${first}: ${what}`);
}
process.exitCode = unknown ? 1 : 0;
