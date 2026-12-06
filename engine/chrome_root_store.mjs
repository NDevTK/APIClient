/* The followed Chrome's TLS trust anchors as one PEM file, the CA bundle a package's network process is handed.
 * Chrome verifies server certificates against the Chrome Root Store on Windows, macOS and Linux
 * (net/data/ssl/chrome_root_store/faq.md), which net/data/ssl/chrome_root_store holds at the followed tag:
 * root_store.textproto names each anchor by the SHA-256 of its certificate, root_store.certs and additional.certs
 * hold the certificates. Its TLS anchors are every `trust_anchors` entry and each `additional_certs` entry with
 * `tls_trust_anchor: true` (net/cert/root_store.proto, message RootStore). The directory is fetched by
 * chromium_dir.mjs, pinned by its git tree id.
 *
 *   node engine/chrome_root_store.mjs <out.pem>    writes the PEM and prints the anchor count */

import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromiumDir } from "./chromium_dir.mjs";

const PATH = "net/data/ssl/chrome_root_store";
/* The directory's git tree at the followed tag, 155.0.8059.84 (gitiles' listing of net/data/ssl). */
const TREE = "ca645c83af54a404ffce2822c170413993299131";

/* The certificates of a PEM text, by the hex SHA-256 of their DER, as the PEM block they were read from. */
function certificates(text) {
  const out = new Map();
  for (const m of text.matchAll(/-----BEGIN CERTIFICATE-----\n([A-Za-z0-9+/=\n]+?)-----END CERTIFICATE-----/g)) {
    const der = Buffer.from(m[1].replace(/\n/g, ""), "base64");
    out.set(createHash("sha256").update(der).digest("hex"), m[0] + "\n");
  }
  return out;
}

/* The textproto's top-level entries of `kind`: each `kind {` line at column 0 through the next `}` at column 0,
   since nested messages are indented. */
function entries(text, kind) {
  const found = [...text.matchAll(new RegExp("^" + kind + " \\{\\n([\\s\\S]*?)^\\}", "gm"))].map((m) => m[1]);
  const opened = text.match(new RegExp("^" + kind + " \\{$", "gm"))?.length ?? 0;
  if (found.length !== opened)
    throw new Error("[chrome_root_store] root_store.textproto opens " + opened + " " + kind + " and closes " + found.length);
  return found;
}

const sha256Of = (entry) => {
  const m = /^ {2}sha256_hex: "([0-9a-f]{64})"$/m.exec(entry);
  if (!m) throw new Error("[chrome_root_store] an anchor names no sha256_hex:\n" + entry);
  return m[1];
};

/* The PEM text of the followed Chrome's TLS anchors, in root_store.textproto's order. */
export function chromeRootStorePem() {
  const dir = mkdtempSync(join(tmpdir(), "chrome-root-store-"));
  try {
    chromiumDir(PATH, TREE, dir);
    const proto = readFileSync(join(dir, "root_store.textproto"), "utf8");
    const certs = new Map([...certificates(readFileSync(join(dir, "root_store.certs"), "utf8")),
                           ...certificates(readFileSync(join(dir, "additional.certs"), "utf8"))]);
    const anchors = [...entries(proto, "trust_anchors").map(sha256Of),
                     ...entries(proto, "additional_certs").filter((e) => /^ {2}tls_trust_anchor: true$/m.test(e))
                       .map(sha256Of)];
    if (new Set(anchors).size !== anchors.length) throw new Error("[chrome_root_store] an anchor is named twice");
    return anchors.map((h) => {
      if (!certs.has(h)) throw new Error("[chrome_root_store] no certificate in " + PATH + " hashes to anchor " + h);
      return certs.get(h);
    }).join("");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) {
    console.error("usage: node engine/chrome_root_store.mjs <out.pem>");
    process.exit(2);
  }
  const pem = chromeRootStorePem();
  writeFileSync(process.argv[2], pem);
  console.log("[chrome_root_store] " + (pem.match(/BEGIN CERTIFICATE/g) || []).length + " TLS anchors -> " +
              process.argv[2]);
}
