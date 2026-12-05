/* The import contract between the production ABI module and the native host: the module's import section must
 * be exactly its regime's set in host/engine/src/imports.rs (IMPORTS, and DEV_IMPORTS in the dev regime), every
 * function import with the type stated there, so a link that imports what the host has no entry for (or leaves an
 * entry no import needs) is refused at the link and not found by the first instantiation. The host asserts its
 * own regime's set against its entries and the module at every instantiation (imports.rs's assert_entries and
 * assert_declared).
 *
 *   node engine/abi_imports.mjs <qjs.wasm> <dev|release>   prints the differences and exits 1 on any. */

import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const IMPORTS_RS = join("host", "engine", "src", "imports.rs");

/* WebAssembly 3.0 §5.3.1 Number Types and §5.3.2 Vector Types; a reference type written as its abstract heap
   type's shorthand (§5.3.4 Reference Types: func 0x70, extern 0x6f, exn 0x69) is spelled `ref`, as instance.rs's
   spell does. */
const VALTYPE = { 0x7f: "i32", 0x7e: "i64", 0x7d: "f32", 0x7c: "f64", 0x7b: "v128" };

/* The imports of the wasm binary at `path` (WebAssembly 3.0 §5.5.5 Import Section), in order, each { module, name,
   kind, type }: a function's type is spelled `<results>(<params>)` from the type section (§5.5.4 Type Section),
   as instance.rs's spell spells wasmtime's. A type section entry other than a plain function type (§5.3.7
   Composite Types, 0x60) and a reference type spelled with a heap type (0x63, 0x64) are refused, not guessed. */
export function wasmImports(path) {
  const b = readFileSync(path);
  let i = 8;
  const leb = () => { let v = 0, m = 1, x; do { x = b[i++]; v += (x & 0x7f) * m; m *= 128; } while (x & 0x80); return v; };
  const name = () => { const n = leb(); const t = b.toString("utf8", i, i + n); i += n; return t; };
  const limits = () => { const f = b[i++]; leb(); if (f & 1) leb(); };
  const short = (t) => { if (t === 0x63 || t === 0x64) throw new Error("[abi_imports] " + path + " imports a typed reference"); };
  const valtype = () => {
    const t = b[i++];
    short(t);
    if (t === 0x70 || t === 0x6f || t === 0x69) return "ref";
    if (!VALTYPE[t]) throw new Error("[abi_imports] " + path + " has a value type 0x" + t.toString(16) + " this parse does not know");
    return VALTYPE[t];
  };
  if (b.readUInt32LE(0) !== 0x6d736100) throw new Error("[abi_imports] " + path + " is not a wasm binary");
  const types = [];
  while (i < b.length) {
    const id = b[i++], size = leb(), end = i + size;
    if (id === 1) {
      for (let n = leb(); n > 0; n--) {
        if (b[i] !== 0x60) throw new Error("[abi_imports] " + path + "'s type " + types.length + " is not a plain function type");
        i++;
        const params = []; for (let k = leb(); k > 0; k--) params.push(valtype());
        const results = []; for (let k = leb(); k > 0; k--) results.push(valtype());
        types.push(results.join(",") + "(" + params.join(",") + ")");
      }
    } else if (id === 2) {
      const imports = [];
      for (let n = leb(); n > 0; n--) {
        const module = name(), field = name(), kind = b[i++];
        let type = null;
        if (kind === 0) {
          const t = leb();
          if (t >= types.length) throw new Error("[abi_imports] " + path + " imports " + module + "." + field + " at type " + t + ", past its type section");
          type = types[t];
        } else if (kind === 1) { short(b[i++]); limits(); }
        else if (kind === 2) limits();
        else if (kind === 3) { short(b[i++]); i++; }
        else if (kind === 4) { i++; leb(); }
        else throw new Error("[abi_imports] " + path + " has an import of unknown kind " + kind);
        imports.push({ module, name: field, kind, type });
      }
      if (i !== end) throw new Error("[abi_imports] " + path + "'s import section did not parse to its stated size");
      return imports;
    }
    i = end;
  }
  return [];
}

/* The string literals of imports.rs's `pub const <name>: &[&str] = &[ ... ];` under `root`. */
function statedList(root, name) {
  const text = readFileSync(join(root, IMPORTS_RS), "utf8");
  const m = new RegExp("\npub const " + name + ": &\\[&str\\] = &\\[\n([^\\]]*)\n\\];\n").exec(text);
  if (!m) throw new Error("[abi_imports] " + IMPORTS_RS + " has no `pub const " + name + ": &[&str] = &[ ... ];`");
  const lines = m[1].split("\n").map((l) => l.trim()).filter((l) => l && !l.startsWith("//"));
  return lines.map((l) => {
    const s = /^"([^"\\]+)",$/.exec(l);
    if (!s) throw new Error("[abi_imports] " + IMPORTS_RS + "'s " + name + " has the line " + JSON.stringify(l) + ", not one string");
    return s[1];
  });
}

/* The imports imports.rs states for `regime` (check.h's "dev" or "release") under `root`: IMPORTS, and in the dev
   regime DEV_IMPORTS, the imports only a DCHECK or a DFAIL calls. */
export function hostImports(regime, root = ROOT) {
  if (regime !== "dev" && regime !== "release")
    throw new Error("[abi_imports] the regime " + JSON.stringify(regime) + " is neither check.h's \"dev\" nor \"release\"");
  return [...statedList(root, "IMPORTS"), ...(regime === "dev" ? statedList(root, "DEV_IMPORTS") : [])];
}

/* The differences between the module at `wasm`, linked in `regime`, and that regime's imports in imports.rs under
   `root`: { extra, missing }, the module's imports the set does not state and the set's lines the module does not
   import, each spelled as an IMPORTS line. A non-function import is always extra, since the host defines function
   imports only. */
export function importDifferences(wasm, regime, root = ROOT) {
  const stated = hostImports(regime, root);
  const statedSet = new Set(stated);
  if (statedSet.size !== stated.length)
    throw new Error("[abi_imports] " + IMPORTS_RS + " states an import twice, within or across IMPORTS and DEV_IMPORTS");
  const have = wasmImports(wasm).map((x) => x.module + "." + x.name + " " + (x.kind === 0 ? x.type : "kind-" + x.kind));
  const haveSet = new Set(have);
  const twice = have.filter((x, k) => have.indexOf(x) !== k);
  return { extra: [...have.filter((x) => !statedSet.has(x)), ...twice.map((x) => x + " (declared twice)")],
           missing: stated.filter((x) => !haveSet.has(x)) };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [wasm, regime] = process.argv.slice(2);
  if (!wasm || (regime !== "dev" && regime !== "release")) {
    console.error("usage: node engine/abi_imports.mjs <qjs.wasm> <dev|release>");
    process.exit(2);
  }
  const d = importDifferences(wasm, regime);
  for (const x of d.extra) console.log("imported, not stated for the " + regime + " regime: " + x);
  for (const x of d.missing) console.log("stated for the " + regime + " regime, not imported: " + x);
  console.log(d.extra.length + d.missing.length ? "DIFFER" : "MATCH (" + hostImports(regime).length + " imports)");
  process.exit(d.extra.length + d.missing.length ? 1 : 0);
}
