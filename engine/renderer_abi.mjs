/* The production ABI as a Node driver of the wasm glue sees it: each entry's parameters, read from its
 * `QJS_EXPORT` declaration in engine/host/qjs_abi.h, and the operands a raw `ccall` places for them.
 *
 * The declaration is the one statement of the ABI (main.c's bodies and the native host's abi.rs are held to it),
 * so a driver names its values by the declaration's parameters and never keeps an ordered list of its own: a
 * value the declaration has no parameter for, a parameter with no value, and a built glue whose declared arity
 * differs from the walk each throw naming the entry. Emscripten's wrapper zero-fills a short call in silence. */
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readFileSync } from 'node:fs';

const ENGINE = dirname(fileURLToPath(import.meta.url));

/* The installed production ABI module (engine/build.mjs's install), which every wasm driver loads. */
export const GLUE_PATH = join(ENGINE, 'host', 'out', 'abi', 'qjs.mjs');

const camel = (s) => s.replace(/_([a-z0-9])/g, (_, c) => c.toUpperCase());

/* Each entry's parameters in declaration order, as { name, form }: `bytes` for a `const char *x` followed by its
   `unsigned x_len` (one value, the caller's (pointer, length) pair, since the sequence may hold a 0x00), and
   `string` for any other `const char *`. A parameter of any other type throws: no driver places one. */
export const ABI_PARAMS = (() => {
  const src = readFileSync(join(ENGINE, 'host', 'qjs_abi.h'), 'utf8');
  const entries = new Map();
  for (const m of src.matchAll(/^QJS_EXPORT\s+[^;(]*?\b(qjs_\w+)\s*\(([^)]*)\)\s*;/gm)) {
    const decls = m[2].trim() === 'void' ? [] : m[2].split(',').map((d) => d.trim());
    const params = [];
    for (let i = 0; i < decls.length; i++) {
      const s = /^const char \*(\w+)$/.exec(decls[i]);
      if (s === null) { params.push({ name: null, decl: decls[i] }); continue; }
      const len = i + 1 < decls.length && decls[i + 1] === `unsigned ${s[1]}_len`;
      params.push({ name: camel(s[1]), form: len ? 'bytes' : 'string' });
      if (len) i++;
    }
    entries.set(m[1], params);
  }
  if (!entries.has('qjs_init'))
    throw new Error('renderer_abi.mjs: engine/host/qjs_abi.h declares no `QJS_EXPORT ... qjs_init(...)`');
  return entries;
})();

/* The arity the built glue's wrapper declares for `entry`, read from its emitted text (the closure's `nargs` is
   not in the function object's source), with either quotation mark, as emscripten's releases differ. */
function glueArity(entry) {
  const src = readFileSync(GLUE_PATH, 'utf8');
  const m = src.match(
    new RegExp(`createExportWrapper\\((["'])${entry}\\1,\\s*wasmExports\\[\\1${entry}\\1\\],\\s*(\\d+)\\)`));
  const n = Number((m || [])[2]);
  if (!Number.isFinite(n))
    throw new Error(`renderer_abi.mjs could not read \`${entry}\`'s declared arity out of ${GLUE_PATH}; the ` +
                    "glue's shape changed, and an unanswerable check must say so rather than pass.");
  return n;
}

/* One raw `ccall`'s operands for `entry`. `values` is keyed by the declaration's parameter names (camelCase);
   a `bytes` value is the caller's (pointer, length) pair, since only the caller knows what it wrote into linear
   memory, and a `string` value is minted with `cs`, the driver's string-to-pointer mint into its module. */
/* The environment a driver of the raw ABI states before qjs_init (engine/host/main.c's qjs_adopt_environment): the
   platform and the random key, which the engine never draws for itself; the rest it draws. The key is a fixed one, so
   two runs of a document draw the same values. */
export function adoptEnvironment(M) {
  const refused = M.ccall('qjs_adopt_environment', 'string', ['string'], [`platform 0 linux-x86_64\nrandom-key 0 ${'5a'.repeat(32)}\n`]);
  if (refused !== '') throw new Error(`renderer_abi.mjs: the engine refused the environment this states: ${refused}`);
}

export function abiOperands(entry, values, cs) {
  const params = ABI_PARAMS.get(entry);
  if (params === undefined)
    throw new Error(`renderer_abi.mjs was asked to place \`${entry}\`, which engine/host/qjs_abi.h does not declare`);
  const declared = new Set(params.map((p) => p.name));
  for (const k of Object.keys(values))
    if (!declared.has(k))
      throw new Error(`renderer_abi.mjs: \`${entry}\` declares no parameter \`${k}\`; the driver is newer than ` +
                      'the declaration or misspells it');
  const operands = [];
  for (const p of params) {
    if (p.name === null)
      throw new Error(`renderer_abi.mjs: \`${entry}\` declares \`${p.decl}\`, which no Node driver places`);
    if (!Object.prototype.hasOwnProperty.call(values, p.name))
      throw new Error(`renderer_abi.mjs: no value for \`${entry}\`'s parameter \`${p.name}\`; the driver is older ` +
                      'than the declaration');
    const v = values[p.name];
    if (p.form === 'bytes') {
      if (!Array.isArray(v) || v.length !== 2)
        throw new Error(`renderer_abi.mjs: \`${p.name}\` of \`${entry}\` is a byte sequence, placed as the ` +
                        "caller's (pointer, length) pair");
      operands.push(...v);
    } else operands.push(cs(v));
  }
  const want = glueArity(entry);
  if (operands.length !== want)
    throw new Error(`renderer_abi.mjs places ${operands.length} operand(s) into \`${entry}\`, walked off ` +
                    `engine/host/qjs_abi.h, and the built glue declares ${want}. The glue is older or newer than ` +
                    'the declaration: rebuild with `node engine/build.mjs`, whose stamp (qjs.mjs.build.json) ' +
                    'names the revision the glue was built from.');
  return operands;
}
