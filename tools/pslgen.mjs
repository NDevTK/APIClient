/* The Public Suffix List, generated from Chromium's `net/base/registry_controlled_domains` at a pinned release into
 * host/modules/public_suffix/src/table.rs, so the zone carries the list Chrome carries, matched as Chrome matches it: HTML §7.1.1.2's
 * `document.domain` setter and the cookie jar ask it, and the certificate name check asks it without the PRIVATE section.
 * effective_tld_names.gperf, tld_cleanup's rule map of the .dat that Chrome compiles into its DAFSA, gives the table: each rule with
 * its tags (exception 1, wildcard 2, PRIVATE 4) and the implied TLD rules. It is checked rule by rule against
 * effective_tld_names.dat (tools/psl_list.mjs). A build has no network and the list changes often, so both files are pinned by tag
 * and SHA-256 and re-pinned deliberately, as a commit of its own.
 *
 * Usage:  node tools/pslgen.mjs            writes the table
 *         node tools/pslgen.mjs --check    exits 1 when the committed table differs from the generated one
 */
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { parseList } from "./psl_list.mjs";

const OUT = join(import.meta.dirname, "..", "host", "modules", "public_suffix", "src", "table.rs");

/* The pin: the followed Chrome's tag, and the SHA-256 of each file's bytes there. Bytes that differ stop the
   generator. */
const CHROMIUM_TAG = "159.0.8154.112";
const DIR = "net/base/registry_controlled_domains";
const LIST_PATH = `${DIR}/effective_tld_names.dat`;
const GPERF_PATH = `${DIR}/effective_tld_names.gperf`;
const URL_SRC = `https://chromium.googlesource.com/chromium/src/+/refs/tags/${CHROMIUM_TAG}/${LIST_PATH}`;
const GPERF_SRC = `https://chromium.googlesource.com/chromium/src/+/refs/tags/${CHROMIUM_TAG}/${GPERF_PATH}`;
const SHA256 = "d4d5c24befb4a21306ace7f28cb04d35121d90f300f8c56c442937f9d1b5e278";
const GPERF_SHA256 = "f5c0db1d0a63875ef306cfa60fcf42eb3bada5cc964c6b01df71c98ec64bf6e8";

/* A file's bytes at the tag, which gitiles serves base64-encoded under `?format=TEXT`, refused unless they hash
   to `sha256`. */
function fetchPinned(url, path, sha256) {
  const r = spawnSync("curl", ["-fsSL", "--retry", "5", "--retry-all-errors", url + "?format=TEXT"],
                      { maxBuffer: 1 << 30 });
  if (r.status !== 0) { console.error(`[pslgen] curl ${url} failed (rc=${r.status})`); process.exit(1); }
  const bytes = Buffer.from(r.stdout.toString("utf8"), "base64");
  const sha = createHash("sha256").update(bytes).digest("hex");
  if (sha !== sha256) {
    console.error(`[pslgen] ${path} at ${CHROMIUM_TAG} hashes to ${sha} and this generator is pinned to ${sha256}; ` +
                  "re-pin deliberately, as a commit of its own, so the diff in results has one cause.");
    process.exit(1);
  }
  return bytes.toString("utf8");
}

/* The gperf's rule map: each line between the two `%%` lines is `domain, tags`. */
function parseGperf(text) {
  const body = text.split("\n%%\n");
  if (body.length !== 3) throw new Error("the gperf file does not have one %% section");
  const rules = new Map();
  for (const line of body[1].split("\n")) {
    const m = /^([^,\s]+), ([0-7])$/.exec(line);
    if (!m) throw new Error(`gperf line ${JSON.stringify(line)} is not \`domain, tags\``);
    if (rules.has(m[1])) throw new Error(`gperf lists ${m[1]} twice`);
    rules.set(m[1], +m[2]);
  }
  return rules;
}

/* tld_cleanup's map against the list: every listed rule with its kind and section, and nothing else but single-label
   implied TLD rules that no listed rule names. */
function crossCheck(listRules, gperf) {
  for (const [body, { kind, isPrivate }] of listRules) {
    const want = (kind === "exception" ? 1 : kind === "wildcard" ? 2 : 0) | (isPrivate ? 4 : 0);
    if (gperf.get(body) !== want)
      throw new Error(`rule ${body} is ${kind}${isPrivate ? " PRIVATE" : ""} in the list and tagged ` +
                      `${gperf.get(body)} in the gperf`);
  }
  for (const [body, tags] of gperf) {
    if (listRules.has(body)) continue;
    if (body.includes(".") || tags & 3)
      throw new Error(`gperf rule ${body} (tags ${tags}) is neither listed nor an implied TLD`);
  }
}

const check = process.argv.includes("--check");
const text = fetchPinned(URL_SRC, LIST_PATH, SHA256);
const gperf = parseGperf(fetchPinned(GPERF_SRC, GPERF_PATH, GPERF_SHA256));
const version = "Chromium " + CHROMIUM_TAG;

let N, W, E, RULES;
try {
  ({ N, W, E, rules: RULES } = parseList(text));
  crossCheck(RULES, gperf);
} catch (e) { console.error("[pslgen] " + e.message); process.exit(1); }

const table = rsText(gperf, version);
if (check) {
  const same = readFileSync(OUT, "utf8") === table;
  if (!same) console.log("[pslgen] " + OUT + " differs");
  process.exit(same ? 0 : 1);
}
writeFileSync(OUT, table);
console.log(`[pslgen] ${version} ${LIST_PATH} (sha256 ${SHA256}): ${N.length} ordinary + ${W.length} wildcard + ${E.length} exception rules, ` +
            `${gperf.size} tagged rules -> host/modules/public_suffix/src/table.rs`);

/* One rule per line; lib.rs keeps rustfmt off the module, so the file stays as written. */
function rsText(gperf, version) {
  const rules = [...gperf].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
  return [
    `// GENERATED by tools/pslgen.mjs; do not edit. The Public Suffix List as ${version} compiles it:`,
    `// ${GPERF_PATH}, sha256 ${GPERF_SHA256},`,
    `// tld_cleanup's rule map of ${LIST_PATH}, sha256 ${SHA256}.`,
    "// Each rule's A-label body and its tags (EXCEPTION 1, WILDCARD 2, PRIVATE 4), sorted by body; lib.rs answers",
    "// registry_controlled_domain.cc's lookups over it.",
    "",
    `pub const PSL_VERSION: &str = ${JSON.stringify(version)};`,
    `pub const PSL_SHA256: &str = ${JSON.stringify(SHA256)};`,
    "",
    "pub static PSL_RULES: &[(&str, u8)] = &[",
    ...rules.map(([body, tags]) => `    (${JSON.stringify(body)}, ${tags}),`),
    "];",
    "",
  ].join("\n");
}
