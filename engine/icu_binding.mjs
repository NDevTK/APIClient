/* The engine's C++ units over ICU4C's C++ API, compiled with the compiler, dialect and public configuration the
 * pinned ICU tree is built with (engine/icu.mjs) into one archive of the object store, `icubind-<32 hex>`, named by
 * a hash of this file, the units' bytes, the ICU tree's name and the compiler's identity. Every native and wasm
 * link of the host takes the archive before ICU's own (icuLinked), so they link one program. A unit is C++ only
 * because the ICU API it binds is; its header is a C contract, and the C side asserts on what it answers. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { icu, ICU_CONFIG_DEFINES, ICU_CXXFLAGS } from "./icu.mjs";
import { toolIdentity } from "./obj_store.mjs";

const SELF = fileURLToPath(import.meta.url);
const HOST = join(dirname(SELF), "host"), BROWSER = join(HOST, "browser");
/* The units, and the headers they include from engine/host, relative to engine/host. */
const UNITS = ["browser/core/intl/unicode_locale_id.cc", "browser/core/intl/case_map.cc",
               "browser/core/editing/text_boundary.cc"];
const HEADERS = ["browser/core/intl/unicode_locale_id.h", "browser/core/intl/case_map.h",
                 "browser/core/editing/text_boundary.h"];

function must(r, what) {
  if (r.status !== 0)
    throw new Error("[icu-binding] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") +
                    ")\n" + (r.stderr || "").slice(-4000));
}

/* The archive for `target` (engine/icu.mjs's { name, cxx, ar, flags, unroot }) over the ICU tree `tree` that
   icu() answered, built first on a miss. */
function icuBinding(store, target, tree) {
  const h = createHash("sha256").update(readFileSync(SELF)).update("\0" + basename(dirname(tree.include)))
    .update("\0" + target.name)
    .update(toolIdentity(target.name + " c++", target.cxx, ["-v"], /clang version/, target.flags, target.unroot));
  for (const f of [...UNITS, ...HEADERS]) h.update("\0" + f + "\0").update(readFileSync(join(HOST, f)));
  const name = "icubind-" + h.digest("hex").slice(0, 32);
  const hit = store.pinTree(name);
  if (hit) { console.log("[icu-binding] " + target.name + " (stored) -> " + hit); return join(hit, "lib", "libicubind.a"); }

  const tmp = store.tmp("icubind"), objs = store.tmp("icubind-obj");
  mkdirSync(join(tmp, "lib"), { recursive: true });
  mkdirSync(objs, { recursive: true });
  const out = UNITS.map((u, i) => join(objs, i + "-" + u.split("/").pop().replace(/\.cc$/, ".o")));
  UNITS.forEach((u, i) =>
    must(spawnSync(target.cxx, [...target.flags, ...ICU_CXXFLAGS, ...ICU_CONFIG_DEFINES.map((d) => "-D" + d),
                                "-isystem", tree.include, "-I", BROWSER, "-c", join(HOST, u), "-o", out[i]],
                   { encoding: "utf8" }), target.cxx + " " + u));
  must(spawnSync(target.ar, ["rcs", join(tmp, "lib", "libicubind.a"), ...out], { encoding: "utf8" }), "ar libicubind");
  rmSync(objs, { recursive: true, force: true });
  const pin = store.publishTree(tmp, name);
  console.log("[icu-binding] " + target.name + " " + UNITS.length + " unit(s) -> " + pin);
  return join(pin, "lib", "libicubind.a");
}

/* The pinned ICU tree for `target` with the binding archive first in its link order: { include, libs, version }. */
export async function icuLinked(store, target) {
  const tree = await icu(store, target);
  return { ...tree, libs: [icuBinding(store, target, tree), ...tree.libs] };
}
