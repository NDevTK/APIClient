/* The followed Chrome's CSS property facts, generated from its core/css/css_properties.json5 and
 * platform/runtime_enabled_features.json5 into the tables of three engine files:
 * - core/css/css_shipped_property.c's SHIPPED: every property an author can name, aliases included. A row that is
 *   no property, an `-internal-` or `alternative_of` row, and a row whose runtime flag is not stable are not.
 * - core/css/css_legacy_name_alias.c's ALIASES: the aliases among them, each with the property it names.
 * - core/animation/css_interpolation.c's INTERPOLABLE: those of them with `interpolable: true`, less
 *   NOT_INTERPOLATED and with JOINED's pairs as one.
 *
 *   node engine/csspropgen.mjs            writes both tables
 *   node engine/csspropgen.mjs --check    exits 1 when a committed table differs from the generated one */
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { curl, followedChromium } from "../tools/chromium_dir.mjs";

const HOST = join(import.meta.dirname, "host", "browser", "core");
const BLINK = "third_party/blink/renderer/";
const fail = (msg) => { throw new Error("[csspropgen] " + msg); };

/* Properties flagged interpolable that Chrome gives no transition: measured in Chrome 155.0.8059.84 and
   159.0.8154.112, flex-line-count from 1 to 5 under `transition: all 10s` starts none, as orphans does. */
const NOT_INTERPOLATED = new Set(["flex-line-count"]);

/* A pair of Chrome's longhands that this engine has as the one longhand CSS declares. */
const JOINED = new Map([["background-position-x", "background-position"], ["background-position-y", "background-position"],
                        ["-webkit-mask-position-x", "mask-position"], ["-webkit-mask-position-y", "mask-position"]]);

/* A JSON5 text's value, for the JSON5 the two files use: comments, bare keys, single- or double-quoted strings
   without escapes, integers, true, false and null, and trailing commas. */
export function json5(text, what) {
  const token = /\s+|\/\/[^\n]*|#[^\n]*|\/\*[\s\S]*?\*\/|("[^"\\\n]*"|'[^'\\\n]*'|[{}[\]:,]|-?\d+(?:\.\d+)?|[A-Za-z_$][\w$]*)/y;
  const tokens = [];
  while (token.lastIndex < text.length) {
    const at = token.lastIndex, m = token.exec(text);
    if (!m) fail(what + " holds " + JSON.stringify(text.slice(at, at + 40)) + ", which this reader does not read");
    if (m[1] !== undefined) tokens.push(m[1]);
  }
  let i = 0;
  const next = (want) => {
    const t = tokens[i++] ?? fail(what + " ends inside a value");
    if (want !== undefined && t !== want) fail(what + " has " + t + " where " + want + " belongs");
    return t;
  };
  const string = (t) => (/^["']/.test(t) ? t.slice(1, -1) : null);
  const list = (end, item) => {
    while (tokens[i] !== end) {
      item();
      if (tokens[i] !== end) next(",");
    }
    i++;
  };
  const value = () => {
    const t = next();
    if (t === "{") {
      const o = Object.create(null);
      list("}", () => { const k = next(); next(":"); o[string(k) ?? k] = value(); });
      return o;
    }
    if (t === "[") { const a = []; list("]", () => a.push(value())); return a; }
    if (string(t) !== null) return string(t);
    if (t === "true" || t === "false") return t === "true";
    if (t === "null") return null;
    if (/^-?\d/.test(t)) return Number(t);
    return fail(what + " has " + t + " where a value belongs");
  };
  const v = value();
  if (i !== tokens.length) fail(what + " goes on after its value");
  return v;
}

function read(tag, path) {
  const url = "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + tag + "/" + BLINK + path;
  return json5(Buffer.from(curl(url + "?format=TEXT", path).toString("latin1"), "base64").toString("utf8"), path);
}

function tables(tag) {
  const status = new Map(read(tag, "platform/runtime_enabled_features.json5").data.map((f) => [f.name, f.status]));
  const on = (flag) => {
    if (!status.has(flag)) fail("css_properties.json5 names the flag " + flag + ", which has no feature");
    const s = status.get(flag);
    if (typeof s === "object" && s !== null)
      fail("the flag " + flag + " differs by OS, so the property list needs a row per OS");
    return s === "stable";
  };
  const rows = read(tag, "core/css/css_properties.json5").data.filter((p) =>
    p.is_property !== false && !p.alternative_of && !p.name.startsWith("-internal-") &&
    (!p.runtime_flag || on(p.runtime_flag)));
  const names = (r) => r.map((p) => p.name).sort();
  for (const n of NOT_INTERPOLATED)
    if (!rows.some((p) => p.name === n && p.interpolable)) fail("NOT_INTERPOLATED names " + n + ", which is not flagged");
  const aliases = rows.filter((p) => p.alias_for).map((p) => [p.name, p.alias_for]).sort((a, b) => (a[0] < b[0] ? -1 : 1));
  const interpolable = names(rows.filter((p) => p.interpolable && !NOT_INTERPOLATED.has(p.name)));
  for (const n of JOINED.keys()) if (!interpolable.includes(n)) fail("JOINED names " + n + ", which is not interpolated");
  return { aliases, shipped: names(rows), interpolable: [...new Set(interpolable.map((n) => JOINED.get(n) ?? n))].sort() };
}

/* The names as a C initializer's lines, filled to 116 columns. */
function lines(names) {
  const out = [];
  let line = "   ";
  for (const n of names) {
    const item = ' "' + n + '",';
    if (line.length + item.length > 116) { out.push(line); line = "   "; }
    line += item;
  }
  return out.concat(line).join("\n") + "\n";
}

/* The aliases as a C initializer's `{ alias, target }` rows, filled to 116 columns. */
function pairs(rows) {
  const out = [];
  let line = "   ";
  for (const [a, t] of rows) {
    const item = ' { "' + a + '", "' + t + '" },';
    if (line.length + item.length > 116) { out.push(line); line = "   "; }
    line += item;
  }
  return out.concat(line).join("\n") + "\n";
}

const tag = followedChromium(), t = tables(tag), check = process.argv.includes("--check");
let stale = 0;
for (const [file, head, body] of [
  ["css/css_shipped_property.c", "static const char *const SHIPPED[] = {\n", lines(t.shipped)],
  ["css/css_legacy_name_alias.c", "static const struct { const char *alias, *target; } ALIASES[] = {\n", pairs(t.aliases)],
  ["animation/css_interpolation.c", "static const char *const INTERPOLABLE[] = {\n", lines(t.interpolable)]]) {
  const path = join(HOST, file), src = readFileSync(path, "utf8");
  const at = src.indexOf(head) + head.length;
  if (at < head.length) fail(path + " declares no " + head.trim());
  const now = src.slice(0, at) + body + src.slice(src.indexOf("};\n", at));
  if (now === src) continue;
  stale++;
  if (!check) writeFileSync(path, now);
  console.log("[csspropgen] " + (check ? "stale: " : "wrote ") + path);
}
console.log("[csspropgen] Chrome " + tag + ": " + t.shipped.length + " shipped properties, " + t.aliases.length + " aliases, " +
            t.interpolable.length + " interpolable");
process.exit(check && stale ? 1 : 0);
