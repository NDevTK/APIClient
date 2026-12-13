/* The followed Chrome's root store, from net/data/ssl/chrome_root_store at the followed tag: root_store.textproto
 * (net/cert/root_store.proto, message RootStore) names each certificate by the SHA-256 of its DER, and
 * root_store.certs and additional.certs hold the certificates. The directory is fetched by chromium_dir.mjs,
 * pinned by its git tree id. Two outputs:
 * - a PEM of the TLS anchors (every `trust_anchors` entry and each `additional_certs` entry with
 *   `tls_trust_anchor: true`), the CA bundle a package's network process is handed while curl sends;
 * - the Rust tables net_stack's verifier compiles in, as Chrome's net/tools/root_store_tool writes
 *   chrome-root-store-inc.cc and chrome-ev-roots-inc.cc from the same files, with every per-anchor field, and
 *   the test table it writes as chrome-root-store-test-data-inc.cc from test_store.textproto, test_store.certs
 *   and test_additional.certs, beside copies of those two certificate files, which the unittest also reads.
 *
 *   node engine/chrome_root_store.mjs <out.pem>        writes the PEM and prints the anchor count
 *   node engine/chrome_root_store.mjs --rust <dir>     writes the tables and test files into <dir>
 *   node engine/chrome_root_store.mjs --check <dir>    exits 1 when <dir>'s files differ from the generated ones
 * The tables live in host/net_stack/src/cert, checked in, since a build reaches no network. */

import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromiumDir, followedChromium } from "./chromium_dir.mjs";

const PATH = "net/data/ssl/chrome_root_store";
/* The directory's git tree at the followed tag, 155.0.8059.84 (gitiles' listing of net/data/ssl). */
const TREE = "ca645c83af54a404ffce2822c170413993299131";
const fail = (msg) => { throw new Error("[chrome_root_store] " + msg); };

/* The certificates of a PEM text, by the hex SHA-256 of their DER: { der, pem }. Every block must be a
   CERTIFICATE, as root_store_tool's DecodeCerts requires. */
function certificates(text, file) {
  const out = new Map();
  for (const m of text.matchAll(/-----BEGIN ([A-Z0-9 ]+)-----\n([A-Za-z0-9+/=\n]+?)-----END \1-----/g)) {
    if (m[1] !== "CERTIFICATE") fail(file + " holds a " + m[1] + " block");
    const der = Buffer.from(m[2].replace(/\n/g, ""), "base64");
    const hash = createHash("sha256").update(der).digest("hex");
    if (out.has(hash)) fail(file + " holds certificate " + hash + " twice");
    out.set(hash, { der, pem: m[0] + "\n" });
  }
  return out;
}

/* Protocol Buffers text format (protobuf.dev/reference/protobuf/textformat-spec) as root_store.textproto uses
   it: `#` comments, `name: scalar`, `name { ... }` or `name: { ... }`, decimal, hex and octal integers,
   true/false, and double-quoted strings with C escapes. A message is { name: [values] }; every field is kept as a list. */
function parseTextproto(text) {
  let at = 0;
  const skip = () => {
    for (;;) {
      while (at < text.length && /\s/.test(text[at])) at++;
      if (text[at] !== "#") return;
      while (at < text.length && text[at] !== "\n") at++;
    }
  };
  const string = () => {
    const bytes = [];
    at++;
    while (text[at] !== '"') {
      if (at >= text.length) fail("an unterminated string");
      if (text[at] !== "\\") { bytes.push(...Buffer.from(text[at++], "utf8")); continue; }
      const e = text[++at];
      if (e === "x") { bytes.push(parseInt(text.substr(at + 1, 2), 16)); at += 3; continue; }
      if (/[0-7]/.test(e)) { bytes.push(parseInt(text.substr(at, 3), 8)); at += 3; continue; }
      const simple = { n: 10, t: 9, r: 13, '"': 34, "'": 39, "\\": 92 }[e];
      if (simple === undefined) fail("an unknown escape \\" + e);
      bytes.push(simple);
      at++;
    }
    at++;
    return Buffer.from(bytes);
  };
  const message = (closing) => {
    const fields = {};
    for (;;) {
      skip();
      if (at >= text.length) { if (closing) fail("an unclosed message"); return fields; }
      if (text[at] === "}") { if (!closing) fail("a stray }"); at++; return fields; }
      const name = /^[A-Za-z_][A-Za-z0-9_]*/.exec(text.slice(at))?.[0] ?? fail("a field name at offset " + at);
      at += name.length;
      skip();
      if (text[at] === ":") { at++; skip(); }
      let value;
      if (text[at] === "{") { at++; value = message(true); }
      else if (text[at] === '"') value = string();
      else {
        const token = /^[^\s#{}]+/.exec(text.slice(at))[0];
        at += token.length;
        if (token === "true" || token === "false") value = token === "true";
        else if (/^-?(0|[1-9][0-9]*)$/.test(token)) value = BigInt(token);
        else if (/^-?0[xX][0-9a-fA-F]+$/.test(token)) value = (token[0] === "-" ? -1n : 1n) * BigInt(token.replace("-", ""));
        else if (/^-?0[0-7]+$/.test(token)) value = (token[0] === "-" ? -1n : 1n) * BigInt("0o" + token.replace(/^-?0/, ""));
        else fail("a scalar `" + token + "` the root store does not use");
      }
      (fields[name] ??= []).push(value);
    }
  };
  return message(false);
}

/* The one value of a non-repeated field, or undefined. */
function one(msg, name) {
  const v = msg[name];
  if (v && v.length !== 1) fail("field " + name + " repeats");
  return v?.[0];
}

/* root_store.proto's fields, so a field this generator would drop is refused. */
const KNOWN = {
  RootStore: ["trust_anchors", "version_major", "additional_certs", "mtc_anchors"],
  TrustAnchor: ["der", "sha256_hex", "ev_policy_oids", "constraints", "display_name", "eutl", "enforce_anchor_expiry",
                "enforce_anchor_constraints", "tls_trust_anchor", "trust_anchor_id", "crs_root_id"],
  MtcAnchor: ["log_id", "constraints", "tls_trust_anchor", "crs_root_id"],
  ConstraintSet: ["sct_not_after_sec", "sct_all_after_sec", "min_version", "max_version_exclusive",
                  "permitted_dns_names", "index_not_after", "index_after", "validity_starts_not_after_sec",
                  "validity_starts_after_sec"],
};
function checkFields(msg, type) {
  for (const k of Object.keys(msg)) if (!KNOWN[type].includes(k)) fail(type + " has field " + k + ", not in root_store.proto");
}

/* The production store's files and the test store's, as BUILD.gn's gen_root_store_inc and
   gen_root_store_test_inc pass them to root_store_tool. */
const STORE = { textproto: "root_store.textproto", certs: "root_store.certs", additional: "additional.certs" };
const TEST_STORE = { textproto: "test_store.textproto", certs: "test_store.certs", additional: "test_additional.certs" };

/* The fetched store: the parsed RootStore with each anchor's DER in place of its sha256_hex, as
   ReplaceTrustAnchors does, refusing a missing, repeated or unused certificate. */
function readRootStore(dir, files) {
  const store = parseTextproto(readFileSync(join(dir, files.textproto), "utf8"));
  checkFields(store, "RootStore");
  const replace = (anchors, file) => {
    const certs = certificates(readFileSync(join(dir, file), "utf8"), file);
    for (const a of anchors) {
      checkFields(a, "TrustAnchor");
      for (const c of a.constraints ?? []) checkFields(c, "ConstraintSet");
      if (one(a, "der") !== undefined) continue;
      const hash = one(a, "sha256_hex")?.toString() ?? fail("an anchor has neither der nor sha256_hex");
      const cert = certs.get(hash) ?? fail("no certificate in " + file + " hashes to " + hash);
      a.der = [cert.der];
      a.pem = cert.pem;
      certs.delete(hash);
    }
    if (certs.size) fail("unused certificate " + [...certs.keys()][0] + " in " + file);
  };
  replace(store.trust_anchors ?? [], files.certs);
  replace(store.additional_certs ?? [], files.additional);
  for (const m of store.mtc_anchors ?? []) {
    checkFields(m, "MtcAnchor");
    for (const c of m.constraints ?? []) checkFields(c, "ConstraintSet");
  }
  for (const a of store.trust_anchors ?? [])
    if (one(a, "tls_trust_anchor") !== undefined) fail("a trust_anchors entry sets tls_trust_anchor");
  return store;
}

/* `f` of the fetched directory. */
function fetched(f) {
  const dir = mkdtempSync(join(tmpdir(), "chrome-root-store-"));
  try {
    chromiumDir(PATH, TREE, dir);
    return f(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/* The TLS anchors in WriteRootCppFile's order: trust_anchors, then additional_certs marked tls_trust_anchor. */
const tlsAnchors = (store) => [...(store.trust_anchors ?? []).map((a, i) => ({ a, name: "CHROME_ROOT_CERT_" + i })),
  ...(store.additional_certs ?? []).map((a, i) => ({ a, name: "ADDITIONAL_CERT_" + i }))
    .filter(({ a }) => one(a, "tls_trust_anchor") === true)];

/* The PEM text of the followed Chrome's TLS anchors. */
export function chromeRootStorePem() {
  return fetched((dir) => tlsAnchors(readRootStore(dir, STORE)).map(({ a }) => a.pem).join(""));
}

const rustStr = (s) => JSON.stringify(s.toString("utf8"));
const time = (v) => v === undefined ? "None" : "Some(Time::from_time_t(" + v + "))";
const optional = (v, f) => v === undefined ? "None" : "Some(" + f(v) + ")";

/* MaybeWriteConstraintsConstant's StaticChromeRootCertConstraints list. */
function constraints(list) {
  if (!list?.length) return "&[]";
  return "&[" + list.map((c) => "StaticChromeRootCertConstraints {" +
    " sct_not_after: " + time(one(c, "sct_not_after_sec")) + "," +
    " sct_all_after: " + time(one(c, "sct_all_after_sec")) + "," +
    " min_version: " + optional(one(c, "min_version"), rustStr) + "," +
    " max_version_exclusive: " + optional(one(c, "max_version_exclusive"), rustStr) + "," +
    " permitted_dns_names: &[" + (c.permitted_dns_names ?? []).map(rustStr).join(", ") + "]," +
    " index_not_after: " + optional(one(c, "index_not_after"), String) + "," +
    " index_after: " + optional(one(c, "index_after"), String) + "," +
    " validity_starts_not_after: " + time(one(c, "validity_starts_not_after_sec")) + "," +
    " validity_starts_after: " + time(one(c, "validity_starts_after_sec")) + " }").join(", ") + "]";
}

const bytes = (b) => "&[" + [...(b ?? [])].map((x) => "0x" + x.toString(16).padStart(2, "0")).join(", ") + "]";
const header = (what) => "// Generated by engine/chrome_root_store.mjs from Chromium " + PATH + " at " +
  followedChromium() + " (tree " + TREE + "), as net/tools/root_store_tool writes " + what + ". Do not edit.\n\n";

/* chrome-root-store-inc.cc as Rust (or, for the test store, chrome-root-store-test-data-inc.cc): each
   referenced certificate's DER as a hex constant, the TLS anchor list, the EUTL list, the MTC anchor list and
   the version, which is version_major's proto3 default, 0, where the textproto has none. */
function rootStoreRust(store, what) {
  const tls = tlsAnchors(store);
  const eutl = [...(store.trust_anchors ?? []).map((a, i) => ({ a, name: "CHROME_ROOT_CERT_" + i })),
                ...(store.additional_certs ?? []).map((a, i) => ({ a, name: "ADDITIONAL_CERT_" + i }))]
    .filter(({ a }) => one(a, "eutl") === true);
  let out = header(what) +
    "use crate::base::time::Time;\nuse crate::cert::internal::trust_store_chrome::{\n    ChromeMtcAnchorInfo, " +
    "ChromeRootCertInfo, StaticChromeRootCertConstraints, hex,\n};\n\n";
  const written = new Set();
  for (const { a, name } of [...tls, ...eutl]) {
    if (written.has(name)) continue;
    written.add(name);
    const der = one(a, "der");
    out += "const " + name + ": [u8; " + der.length + "] = hex(\"" + der.toString("hex") + "\");\n";
  }
  out += "\n/// kChromeRootCertList.\npub static CHROME_ROOT_CERT_LIST: &[ChromeRootCertInfo] = &[\n";
  for (const { a, name } of tls)
    out += "    ChromeRootCertInfo { root_cert_der: &" + name + ", constraints: " + constraints(a.constraints) +
      ", enforce_anchor_expiry: " + (one(a, "enforce_anchor_expiry") === true) +
      ", enforce_anchor_constraints: " + (one(a, "enforce_anchor_constraints") === true) +
      ", trust_anchor_id: " + bytes(one(a, "trust_anchor_id")) +
      ", crs_root_id: " + optional(one(a, "crs_root_id"), String) + " },\n";
  out += "];\n\n/// kEutlRootCertList.\npub static EUTL_ROOT_CERT_LIST: &[&[u8]] = &[\n";
  for (const { name } of eutl) out += "    &" + name + ",\n";
  out += "];\n\n/// kChromeTrustedMtcAnchorList.\npub static CHROME_TRUSTED_MTC_ANCHOR_LIST: &[ChromeMtcAnchorInfo] = &[\n";
  for (const m of store.mtc_anchors ?? []) {
    if (one(m, "tls_trust_anchor") !== true) continue;
    out += "    ChromeMtcAnchorInfo { log_id: " + bytes(one(m, "log_id")) + ", constraints: " + constraints(m.constraints) +
      ", crs_root_id: " + optional(one(m, "crs_root_id"), String) + " },\n";
  }
  out += "];\n\n/// kRootStoreVersion.\npub const ROOT_STORE_VERSION: i64 = " + (one(store, "version_major") ?? 0n) + ";\n";
  return out;
}

/* chrome-ev-roots-inc.cc as Rust: each trust anchor with EV policy OIDs, by its certificate's SHA-256, with at
   most two OIDs as WriteEvCppFile allows. */
function evRootsRust(store) {
  let out = header("chrome-ev-roots-inc.cc") + "use crate::cert::ev_root_ca_metadata::EvMetadata;\n\n" +
    "/// kEvRootCaMetadata.\npub static EV_ROOT_CA_METADATA: &[EvMetadata] = &[\n";
  for (const a of store.trust_anchors ?? []) {
    const oids = (a.ev_policy_oids ?? []).map((o) => o.toString("utf8"));
    if (!oids.length) continue;
    if (oids.length > 2) fail(one(a, "sha256_hex") + " has more than two EV policy OIDs");
    const fingerprint = createHash("sha256").update(one(a, "der")).digest();
    out += "    EvMetadata { fingerprint: [" + [...fingerprint].map((x) => "0x" + x.toString(16).padStart(2, "0")).join(", ") +
      "], policy_oids: &[" + oids.map((o) => JSON.stringify(o)).join(", ") + "] },\n";
  }
  return out + "];\n";
}

/* The Rust tables and the test store's certificate files, by path under net_stack's cert directory. */
export function chromeRootStoreRust() {
  return fetched((dir) => {
    const store = readRootStore(dir, STORE);
    if (one(store, "version_major") === undefined) fail("the production store has no version_major");
    return {
      "chrome_root_store_inc.rs": rootStoreRust(store, "chrome-root-store-inc.cc"),
      "chrome_ev_roots_inc.rs": evRootsRust(store),
      "chrome_root_store_test_data_inc.rs": rootStoreRust(readRootStore(dir, TEST_STORE),
                                                          "chrome-root-store-test-data-inc.cc"),
      ["testdata/chrome_root_store/" + TEST_STORE.certs]: readFileSync(join(dir, TEST_STORE.certs), "utf8"),
      ["testdata/chrome_root_store/" + TEST_STORE.additional]: readFileSync(join(dir, TEST_STORE.additional), "utf8"),
    };
  });
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [mode, dir] = process.argv.slice(2);
  if (process.argv.length === 3 && !mode.startsWith("--")) {
    const pem = chromeRootStorePem();
    writeFileSync(mode, pem);
    console.log("[chrome_root_store] " + (pem.match(/BEGIN CERTIFICATE/g) || []).length + " TLS anchors -> " + mode);
  } else if (process.argv.length === 4 && (mode === "--rust" || mode === "--check")) {
    let differ = 0;
    for (const [name, text] of Object.entries(chromeRootStoreRust())) {
      const to = join(dir, name);
      if (mode === "--rust") {
        mkdirSync(dirname(to), { recursive: true });
        writeFileSync(to, text);
        console.log("[chrome_root_store] wrote " + to);
      } else if (!existsSync(to) || readFileSync(to, "utf8") !== text) { console.log("[chrome_root_store] " + name + " differs"); differ++; }
    }
    process.exit(differ ? 1 : 0);
  } else {
    console.error("usage: node engine/chrome_root_store.mjs <out.pem> | --rust <dir> | --check <dir>");
    process.exit(2);
  }
}
