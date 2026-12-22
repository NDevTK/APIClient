/* WHAT A COMPONENT ACTUALLY INSTALLS — the truthful half of the Web IDL gap audit.
 *
 * The audit in idlgen.mjs diffs a spec member list against the members a component installs. That diff is only
 * worth reading if the installed side is TRUE, and it was not: the installed side was a scan for ANY STRING
 * LITERAL in the component's .c. Both errors follow from that, and the dangerous one is silent.
 *
 *   FALSE COMPLETE. A file containing "required" for an unrelated reason — a content-attribute name, a
 *   DOMException name, an error message, an enum value — was credited with installing a member called
 *   `required`, and the audit then reported a real gap as filled. That is why html_form.c, input_value.c and
 *   constraint_validation.c could not be named in the interface map at all: those files are full of content
 *   attribute names ("required", "pattern", "min", "step", "size"), so naming them would have turned a false
 *   ABSENT into a false COMPLETE. An auditor that can be made to lie by adding a row is an auditor whose
 *   silence means nothing.
 *
 *   FALSE ABSENT. A member installed through a macro, a table or a shared install helper spells its name
 *   nowhere in the file that installs it, so it was reported missing while it was shipping. HTMLInputElement's
 *   `files`, `value`, `checked` and `validity` were all in that state.
 *
 * Both come from one root: installation was inferred from TEXT, when it is a STRUCTURED FACT. A member is
 * installed by a small, explicit vocabulary — an `idl_install_*` call, a `JSCFunctionListEntry` table handed to
 * JS_SetPropertyFunctionList, a JS_DefinePropertyGetSet, a reflection table handed to
 * element_declare_reflections, or a property write onto an install target — and this module reads THOSE, taking
 * the member name out of the install construct itself. A bare string is not a declaration of anything.
 *
 * IT FAILS LOUD RATHER THAN GUESSING. An install construct whose member name cannot be resolved statically is
 * reported as UNRESOLVED with its file and line. It is never silently dropped (which reads as a gap that is not
 * there) and never silently counted (which reads as a gap that is filled and is not). The UNRESOLVED list is
 * the audit's own gap report on itself, and it is the work queue for making the next name resolvable.
 *
 * WHAT COUNTS AS AN INSTALL TARGET — AND IT IS THE SAME QUESTION AS WHICH INTERFACE IT IS, ASKED ONCE.
 * `JS_SetPropertyStr` and `JS_DefinePropertyValueStr` are the two forms that are also how any ordinary object is
 * built, so resolving the NAME is not enough: the object has to be one a page can reach a member ON. fetch.c
 * writes "status", "statusText" and "body" onto a plain record and Window really does have a `status` member;
 * event_target.c writes "removed", "once" and "passive" onto a listener record; viewport.c writes §13.1's
 * "hasBeenRun" latch onto a per-realm record built with NO PROTOTYPE. Counting those is the false COMPLETE
 * above, and refusing to count `fetch`, `navigator`, `Node` and `Text` — installed on the global with the same
 * call — is the false ABSENT.
 *
 * There WAS a second solve for this — an object was a target if any unambiguous form named it, and the fact
 * flowed BIDIRECTIONALLY along assignments and along arguments into functions this corpus defines. Two-way
 * argument flow is what made it wrong: a shared helper's parameter is not one object, it is the union of every
 * caller's, so one real prototype handed to `realm_value_set` made EVERY other caller's record a target too, and
 * §13.1's resize latch, §6.4.1's activation timestamps, §6.6.7's autofocus list and a converted FocusEvent
 * dictionary were all read as objects with members installed on them. They then reported as UNATTRIBUTED — a
 * report whose entries are mostly noise, which is where the string-literal scan ended up too.
 *
 * That solve is DELETED, because the question it answered is already answered exactly by the one below: A PAGE
 * REACHES AN OBJECT BECAUSE THE CORPUS DECLARES AN INTERFACE FOR IT. Web IDL §3.7.3's `idl_interface_tag`,
 * §3.7.1's interface object, quickjs's per-realm class-prototype slot and §3.7.3's [Global] statement are the
 * four declarations, and an object none of them reaches is an INTERNAL RECORD: a write onto it installs nothing.
 * One graph decides both, so an install can no longer be "counted but unfilable", and the two failures stay
 * visible from BOTH sides rather than being allowlisted: an AMBIGUOUS write on an undeclared object is reported
 * by name (the caller prints it where the name is a member of the interface being audited, so a member really
 * installed as a plain own property cannot go silent), and an UNAMBIGUOUS install on an undeclared object stays
 * UNATTRIBUTED, named with file and line. The construction says the same thing from the other end and is
 * asserted: an object built with NO PROTOTYPE (`JS_NewObjectProto(ctx, JS_NULL)`, `idl_slots_new`) is reachable
 * from nothing the page holds, so an install form naming one is a CONTRADICTION — reported, never tolerated.
 *
 * WHICH INTERFACE THAT TARGET IS — the same solve, and the reason there is only one. Reading the install
 * construct fixed WHAT is installed and left WHERE untouched: the audit was FILE-granular, so a row credited
 * every member any of its files installed, and html_form.c's `value` — on HTMLTextAreaElement.prototype — counted
 * for HTMLInputElement. That is a false COMPLETE, which HIDES a gap rather than burying it in noise. So a
 * member is attributed to the interface its TARGET is, read out of Web IDL §3.7.3's @@toStringTag that the
 * component already installs on every interface prototype object (`idl_interface_tag`) and §3.7.3's [Global]
 * statement for the object a [Global] interface puts its members on directly (`idl_global_object`). A target
 * this cannot decide is UNATTRIBUTED — named with its file, line and member, never credited to its file, which
 * is the fallback the whole mechanism exists to remove.
 *
 * THE SUBSET A SHARED INSTALLER SELECTS IS READ, and it was the last place this guessed.
 * `event_target_install_handlers(ctx, target, EH_XHR)` walks HTML §8.1.7.2's ninety event handler IDL
 * attributes and installs the rows whose MIXIN bit the caller asked for; the guard is a `continue` at the top
 * of the loop rather than a condition over the site, so guardAt() reads nothing and all ninety were credited to
 * every prototype any caller ever handed it. That was defended here as honest — "a name over-credited to a
 * prototype is only a false COMPLETE when the IDL puts that name on that interface, and the masks and the
 * mixins agree today" — and both halves of that defence are wrong. It is exactly the case where the IDL DOES
 * put the name on the interface: XMLHttpRequestEventTarget declares seven of those names and Window declares
 * eighty-odd, so wherever two callers' interfaces share a name the mask IS the difference between installed and
 * credited. And "they agree today" is a fact about the corpus checked by nobody, in the ONE direction this
 * audit cannot catch from the other side — an over-credited member does not print as anything at all.
 * So the subset is resolved PER CALL SITE, where the caller supplies both the selector and the target: the name
 * column and the selector column are two columns of one X-list, the caller's argument is evaluated as a C
 * integer constant, and the rows whose bits intersect are the members that call installs on that target. A
 * selector this cannot evaluate — or a row filter in any other shape — is a REFUSAL with its file and line,
 * never a fallback to the union: a subset the audit cannot compute is a member list it does not know.
 *
 * AND A ROW FILTER THAT IS NOT A SELECTOR AT ALL IS ANSWERED BY THE ENGINE, NOT BY A SECOND READER OF THE C.
 * A dedup (`for (j = 0; j < i; j++) if (!strcmp(T[j].iface, T[i].iface)) break; if (j < i) continue;`) removes
 * repeated ROWS and no NAMES, so the set it installs is the set of the column — and the refusal above is still
 * correct, because nothing in the source says so and the two repairs a reader reaches for are both worse than
 * the refusal. Recognising the dedup by its TEXT is the "installation inferred from text" this header opens by
 * deleting, and it reads the one shape it was taught while the next shape goes on dropping names. Assuming
 * "the filter names no parameter, therefore every caller gets the union" is unsound in the ONE direction that
 * never prints: `if (!T[i].enabled) continue;` names no parameter and drops names, so the rule would convert a
 * loud refusal into a silent false COMPLETE.
 * So the C DECLARES THE RESULT and the engine checks it — `idl_install_covers_column(ctx, target,
 * IDL_NAME_COLUMN(TBL, field), why)` states that once the loop is done, `target` carries every name that column
 * holds, and asserts exactly that per realm as an own-property lookup of each name. A filter that removed a
 * name fires there, at the origin, naming the member. What is checked HERE is the other half: the declaration
 * is matched to an install site by that site's own arguments — same function, same target object, same column —
 * so a declaration nothing answers to is reported in the refusal's own category, and an install with no
 * declaration stays refused. That pair is the whole difference between reading a declaration and being told a
 * number, and it is the same pair idl_members_excluded has.
 */
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, extname, dirname } from "node:path";
import { fileURLToPath } from "node:url";

/* ---- source masking ------------------------------------------------------------------------------------- */

/* Comments and line-continuations removed WITHOUT MOVING ANY BYTE: every replacement is the same length, so an
   offset into the masked text is an offset into the original and a reported line number is the real one. A
   continued line becomes one logical line (the newline turns into a space), which is what makes a multi-line
   #define and a multi-line call one thing to match. String literals are left exactly as they are — they carry
   the member names.
   A BLOCK COMMENT'S NEWLINES GO TOO, because that is what the C preprocessor does: line splicing is phase 2
   and comment removal is phase 3, so a multi-line comment sitting inside a #define is whitespace and the macro
   continues past it. event_target.c's ninety event-handler names are one such macro with a four-line comment in
   the middle of it, and stopping at that comment read nine of them. */
function mask(src) {
  const out = src.split("");
  let i = 0;
  const n = src.length;
  while (i < n) {
    const c = src[i];
    if (c === "/" && src[i + 1] === "*") {
      let j = i + 2;
      while (j < n && !(src[j] === "*" && src[j + 1] === "/")) j++;
      for (let k = i; k < Math.min(j + 2, n); k++) out[k] = " ";
      i = j + 2;
      continue;
    }
    if (c === "/" && src[i + 1] === "/") {
      let j = i;
      while (j < n && src[j] !== "\n") j++;
      for (let k = i; k < j; k++) out[k] = " ";
      i = j;
      continue;
    }
    if (c === '"' || c === "'") {
      let j = i + 1;
      while (j < n && src[j] !== c) { if (src[j] === "\\") j++; j++; }
      i = j + 1;
      continue;
    }
    if (c === "\\" && src[i + 1] === "\n") { out[i] = " "; out[i + 1] = " "; i += 2; continue; }
    i++;
  }
  return out.join("");
}

const lineOf = (src, off) => {
  let line = 1;
  for (let i = 0; i < off && i < src.length; i++) if (src[i] === "\n") line++;
  return line;
};

/* ---- balanced scanning ---------------------------------------------------------------------------------- */

const PAIRS = { "(": ")", "[": "]", "{": "}" };

/* The index one past the closer that matches the opener at `open`. Strings are skipped, so a brace inside a
   literal never closes a block. Returns -1 when the text ends first, which is a source this cannot parse and
   therefore something to report rather than to assume about.
   THE CLOSER MUST MATCH THE OPENER'S KIND. Counting one depth across `(`, `[` and `{` let a `)` close a `[`,
   which does not return -1 — it returns a SPAN, and a plausible wrong span is the failure mode this whole
   file is built against, not a missing one. Every caller already treats -1 as "I could not read this", so
   refusing costs nothing and guessing cost everything. */
function matchAt(text, open) {
  if (!PAIRS[text[open]]) return -1;
  const stack = [];
  for (let i = open; i < text.length; i++) {
    const c = text[i];
    if (c === '"' || c === "'") {
      i++;
      while (i < text.length && text[i] !== c) { if (text[i] === "\\") i++; i++; }
      continue;
    }
    if (PAIRS[c]) stack.push(c);
    else if (c === ")" || c === "]" || c === "}") {
      if (PAIRS[stack.pop()] !== c) return -1;
      if (!stack.length) return i + 1;
    }
  }
  return -1;
}

/* PARSE INTEGRITY, ASKED ONCE PER FILE AND ANSWERED WITH A PLACE. Every span primitive in this reader —
   matchAt, splitTop, callSites, functions, localDefs — assumes the masked text's brackets balance and nest by
   kind, and each of them fails DIFFERENTLY and silently when they do not: matchAt now refuses, but splitTop
   returns a depth that never comes back to zero, callSites drops the call, functions drops a whole body. There
   is no useful place to report that per primitive, because by then the location is a span inside a span. So it
   is asked ONCE of the file, where the answer is a line a person can open — and it is the one question whose
   failure invalidates every other answer this file gives about that file. */
function bracketFault(masked) {
  const stack = [];
  for (let i = 0; i < masked.length; i++) {
    const c = masked[i];
    if (c === '"' || c === "'") {
      i++;
      while (i < masked.length && masked[i] !== c) { if (masked[i] === "\\") i++; i++; }
      continue;
    }
    if (PAIRS[c]) stack.push({ c, at: i });
    else if (c === ")" || c === "]" || c === "}") {
      const open = stack.pop();
      if (!open) return { at: i, why: `a closing \`${c}\` with nothing open` };
      if (PAIRS[open.c] !== c) return { at: i, why: `a \`${open.c}\` closed by \`${c}\`` };
    }
  }
  const last = stack[stack.length - 1];
  return last ? { at: last.at, why: `an unclosed \`${last.c}\`` } : null;
}

/* Split at top-level `sep` only — a comma inside `(…)`, `[…]`, `{…}` or a string belongs to the thing it is
   inside. This is how a struct row's fields and a call's arguments are separated, and the two are the same
   operation. */
function splitTop(text, sep = ",", braces = true) {
  const parts = [];
  let depth = 0, start = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === '"' || c === "'") {
      i++;
      while (i < text.length && text[i] !== c) { if (text[i] === "\\") i++; i++; }
      continue;
    }
    if (c === "(" || c === "[" || (braces && c === "{")) depth++;
    else if (c === ")" || c === "]" || (braces && c === "}")) depth--;
    else if (c === sep && depth === 0) { parts.push(text.slice(start, i)); start = i + 1; }
  }
  parts.push(text.slice(start));
  return parts;
}

/* ---- the preprocessor this needs (and no more) ----------------------------------------------------------- */

/* THE MACRO IS PART OF THE DECLARATION, so the auditor follows it to where it is defined rather than giving up.
   §4.10.21's ten validity states are one X-macro expanded into the ValidityState member names; §4.13.7.4's 44
   ARIAMixin members are another; the element-interface table's reflection lists are a third. Reading only the
   text of the file that installs them sees none of the names.
   Object-like and function-like #defines, expanded recursively with a depth ceiling. The ceiling is not a
   coverage bound — an expansion that hits it yields nothing and the install that needed it is reported
   UNRESOLVED by name, which is the loud failure this module exists to produce. */
const DEFINE_RE = /^[ \t]*#[ \t]*define[ \t]+([A-Za-z_]\w*)(\([^)]*\))?[ \t]*([^\n]*)/gm;

function parseDefines(masked, into) {
  DEFINE_RE.lastIndex = 0;
  let m;
  while ((m = DEFINE_RE.exec(masked))) {
    const [, name, params, body] = m;
    into.set(name, {
      params: params ? params.slice(1, -1).split(",").map((s) => s.trim()).filter(Boolean) : null,
      body: body.trim(),
    });
  }
}

/* An X-macro that a table `#undef`s after using it is SCOPED TO THAT TABLE — event_target.c defines `X` three
   times over the same handler list to build three parallel arrays. Kept in the file-wide table it would be one
   name with three meanings and whichever came last would expand every other file's `X`. So a macro the file
   undefines is not a file-wide macro; it is re-read from the initializer that defines it, where its one meaning
   is unambiguous. */
function collectMacros(masked, into) {
  const local = new Map();
  parseDefines(masked, local);
  for (const [, name] of masked.matchAll(/^[ \t]*#[ \t]*undef[ \t]+([A-Za-z_]\w*)/gm)) local.delete(name);
  for (const [k, v] of local) into.set(k, v);
}

function expand(text, macros, depth = 0) {
  if (depth > 12) return text;
  let changed = false;
  let out = "";
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    if (c === '"' || c === "'") {
      const s = i++;
      while (i < text.length && text[i] !== c) { if (text[i] === "\\") i++; i++; }
      out += text.slice(s, ++i);
      continue;
    }
    if (!/[A-Za-z_]/.test(c)) { out += c; i++; continue; }
    let j = i;
    while (j < text.length && /[\w]/.test(text[j])) j++;
    const word = text.slice(i, j);
    const def = macros.get(word);
    if (!def) { out += word; i = j; continue; }
    if (!def.params) { out += ` ${def.body} `; i = j; changed = true; continue; }
    let k = j;
    while (k < text.length && /\s/.test(text[k])) k++;
    if (text[k] !== "(") { out += word; i = j; continue; }
    const end = matchAt(text, k);
    if (end < 0) { out += word; i = j; continue; }
    const args = splitTop(text.slice(k + 1, end - 1)).map((s) => s.trim());
    let body = def.body;
    def.params.forEach((p, idx) => {
      body = body.replace(new RegExp(`\\b${p}\\b`, "g"), args[idx] === undefined ? "" : args[idx]);
    });
    out += ` ${body} `;
    i = end;
    changed = true;
  }
  return changed ? expand(out, macros, depth + 1) : out;
}

/* ---- the tables a member name can live in ---------------------------------------------------------------- */

/* `typedef struct { … } Name;` — the field ORDER is what turns `ARIA[i].member` and `HL_M[i].name` into a
   column of the table, so the names are read in declaration order and a positional row is read against them. */
function structFields(body) {
  const fields = [];
  for (const decl of splitTop(body, ";")) {
    const d = decl.trim();
    if (!d) continue;
    /* the declarator list past the type: `const char *member, *attr` → member, attr */
    for (const one of splitTop(d)) {
      const t = one.trim();
      /* A FUNCTION-POINTER field names itself inside `(*name)`, and reading only a trailing identifier found
         none — which does not drop that field, it SHIFTS every field after it. ByteReaderIface starts with two
         of them, so `readers` was read out of the `iface` column. */
      const fp = t.match(/\(\s*\*\s*([A-Za-z_]\w*)\s*\)/);
      const id = t.match(/([A-Za-z_]\w*)\s*(\[[^\]]*\])?$/);
      fields.push(fp ? fp[1] : id ? id[1] : null);
    }
  }
  return fields;
}

function collectTypedefs(masked, into) {
  const re = /typedef\s+struct\s*(?:[A-Za-z_]\w*\s*)?\{/g;
  let m;
  while ((m = re.exec(masked))) {
    const open = masked.indexOf("{", m.index);
    const end = matchAt(masked, open);
    if (end < 0) continue;
    const tail = masked.slice(end).match(/^\s*([A-Za-z_]\w*)\s*;/);
    if (!tail) continue;
    into.set(tail[1], structFields(masked.slice(open + 1, end - 1)));
  }
}

/* AN INITIALISED DEFINITION, wherever it is — file scope or inside the function that installs it (body.c builds
   its two-entry JSCFunctionListEntry on the stack, element.c's three plain reflections are a function-local
   static, and bar_prop.c's six BarProp names are another). An ARRAY's rows are its entries; a plain STRUCT is
   one row, which is what `static const ByteReaderIface BLOB_READER_IFACE = { … }` is and what lets the reader
   table it names be followed. The element TYPE decides how a row is read: a `char *` array's rows ARE the
   values, a struct array's rows are positional against the struct's fields.
   TABLES ARE KEYED PER FILE. Two files each declaring a function-local `NAMES[]` is not one table with two
   meanings — document.c's five element shortcuts and element_internals.c's three interface names both spell it
   that way, and one global map answered document.c's `NAMES[k]` with element_internals.c's list. */
function collectTables(masked, typedefs, into) {
  const re = /([A-Za-z_]\w*)\s*(\[[^\];{}]*\])?\s*=\s*\{/g;
  let m;
  while ((m = re.exec(masked))) {
    const name = m[1];
    const isArray = m[2] !== undefined;
    const open = masked.indexOf("{", m.index + name.length);
    const end = matchAt(masked, open);
    if (end < 0) continue;
    /* The type text: back to the previous statement boundary — stepping OVER a complete `{…}`, because an
       anonymous struct's own field declarations end in semicolons and stopping at one of them would throw away
       the very field list the rows are read against (`static const struct { const char *tag; … } HTML_IFACE[]`
       is the case that forces it). */
    let s = m.index;
    while (s > 0) {
      const prev = masked[s - 1];
      if (prev === "}") {
        let depth = 0, k = s - 1;
        for (; k >= 0; k--) {
          if (masked[k] === "}") depth++;
          else if (masked[k] === "{") { depth--; if (depth === 0) break; }
        }
        if (k < 0) break;
        s = k;
        continue;
      }
      if ("{;".includes(prev)) break;
      s--;
    }
    const typeText = masked.slice(s, m.index);
    let fields = null;
    /* `struct` AS A WORD. This was `lastIndexOf("struct")`, a SUBSTRING search, and platform.c contains
       `i_structured_clone(…) { (void)d; structured_clone_install(c, g); }` a few lines above its table — so the
       match landed inside an IDENTIFIER, the next `{` after it was a thunk's BODY, and PLATFORM's field list
       was read as ["d", null] out of `(void)d; page_reveal_install(c, g);`. Every column of that table then
       resolved to nothing, which is where the [Global] fact died: `PLATFORM[i].install(ctx, global, doc)` names
       the 72 functions every per-realm component is installed by, so Window's ninety handler attributes,
       `opener`, `closed`, `top`, `setTimeout`, `structuredClone` and `matchMedia` were all UNATTRIBUTED and all
       counted ABSENT. A table whose type is a real inline `struct { … }` still matches, because that is a
       keyword and this now asks for one. */
    let inlineStruct = -1;
    for (const sm of typeText.matchAll(/\bstruct\b/g)) inlineStruct = sm.index;
    if (inlineStruct >= 0 && typeText.indexOf("{", inlineStruct) >= 0) {
      const so = typeText.indexOf("{", inlineStruct);
      const se = matchAt(typeText, so);
      if (se > 0) fields = structFields(typeText.slice(so + 1, se - 1));
    } else {
      const words = typeText.replace(/[*]/g, " ").trim().split(/\s+/).filter(Boolean);
      for (let k = words.length - 1; k >= 0; k--) {
        if (typedefs.has(words[k])) { fields = typedefs.get(words[k]); break; }
      }
    }
    if (!into.has(name)) into.set(name, []);
    into.get(name).push({ fields, isArray, at: m.index, body: masked.slice(open + 1, end - 1) });
  }
}

/* The tables split into the scopes C gives them: one map per FUNCTION for the ones defined inside a body, one
   for the file's own. document.c declares `NAMES[]` twice — the document-readiness strings in one function and
   §3.1.5's five element shortcuts in another — and one map per file could only ever answer with one of them.
   Two definitions still in ONE scope after that split is a name this cannot decide, and it resolves to nothing
   so the install that needed it is reported UNRESOLVED rather than answered out of the wrong one. */
function scopeTables(masked, typedefs, fns) {
  const all = new Map();
  collectTables(masked, typedefs, all);
  const file = new Map(), perFn = new Map();
  const put = (map, name, t) => map.set(name, map.has(name) ? null : t);
  for (const [name, defs] of all)
    for (const t of defs) {
      const f = fns.find((x) => t.at >= x.start && t.at < x.end);
      if (!f) { put(file, name, t); continue; }
      if (!perFn.has(f.name)) perFn.set(f.name, new Map());
      put(perFn.get(f.name), name, t);
    }
  return { file, perFn };
}

/* ---- resolving an expression that stands in a member-name position --------------------------------------- */

const STRING_RE = /^\s*"((?:[^"\\]|\\.)*)"\s*$/;

/* A STRING CONSTANT IS A DECLARATION OF A NAME, and it is the third spelling of the one a macro and a table
   already are. The byte-stream controller component declares Streams §4.7.2 "Internal slots"' readable byte
   stream queue entry and pull-into descriptor fields as
   `static const char *const Q_BUFFER = "buffer";` and writes them thirty times, and this read a #define and an
   initialised table and not that — so thirty constructs reported UNRESOLVED, which is the audit's own gap report
   naming the form it had not learned.
   THE NARROWING THIS USED TO STATE IS REWRITTEN RATHER THAN DELETED BECAUSE IT WAS A CHOICE AND NOT AN
   OVERSIGHT — a reader who re-derives the rule from the pointer form will re-narrow it the same way. It read:
   only `const char *` declarations are read, an initialised pointer to char IS a name and nothing else is one.
   AND IT WAS FIRST RETIRED IN DOUBLE QUOTES, WHICH MANUFACTURED A FABRICATION FINDING AGAINST THIS TREE'S OWN
   PROSE — the quotation channel takes the NEAREST preceding anchor and this paragraph's is the `Streams §4.7.2`
   two lines up, so a nineteen-word run of our own sentence was judged against Streams and reported
   QUOTE-NOT-FOUND at word one. Setting retired prose off with `It read:` and NO surrounding double quotes is
   what the tree does everywhere (81 occurrences across 49 files), and backticks are not an alternative for a
   multi-line run: the code-span mask's single-backtick form admits exactly ONE newline, so a three-line span is
   judged anyway. THE MEASUREMENT MISSED IT FOR A REASON WORTH MORE THAN THE TYPO — the `--since` run was taken
   and THEN the paragraph was rewrapped, and the rewrap is the edit that introduced the quotes. A citation figure
   belongs to the bytes that are COMMITTED and not to the bytes that were measured, so it is re-taken after the
   last edit and never before it.
   C spells an initialised string constant TWO ways and the array is the commoner one: `static const char
   TIMER_SET_TIMEOUT_NAME[] = "setTimeout";`. Refusing it did not merely lose four constructs, it put ONE FACT
   ON BOTH LEDGERS — the four
   were reported UNRESOLVED (a statement about this run) and the four members they install were reported ABSENT
   on Window (a statement about the engine) — which is the one shape the findings/blind-spot split cannot catch,
   because the ABSENT predicate asks THIS AUDIT'S OWN RESOLVED SET and a name it could not read is missing from
   that set exactly as a name nobody installs is. Measured at 1a9cb17d in a frozen snapshot, the audit's OWN
   totals on both sides: UNRESOLVED 4 -> 0, Window's ABSENT row 50 -> 46, the Web IDL §3.7.6/§3.7.7 [Global]
   placements this run could ATTRIBUTE 160 -> 164, declaring pairs 686 -> 682 and all-interface pairs 3477 ->
   3473 — the four being `setTimeout`, `setInterval`, `requestAnimationFrame` and `requestIdleCallback`, every
   one of which a page reaches.
   AND THE DISTINCT COUNT MOVED 497 -> 496 AND NOT 497 -> 493, WHICH IS WORTH THE LINE BECAUSE THE OBVIOUS
   ARITHMETIC IS WRONG AND THE TOOL REFUTED IT: three of the four are STILL absent on WorkerGlobalScope and
   DedicatedWorkerGlobalScope, correctly, because the install this now reads is the per-DOCUMENT column's and a
   worker realm does not run it — so the DISTINCT set loses only `requestIdleCallback`, which Window alone
   declares. A distinct-member count is a union over interfaces and is therefore the ONE total here that a
   per-row repair does not move by the number of rows it repaired; the declaring and pair counts do, exactly.
   THE ATTRIBUTED-PLACEMENT RISE IS THE DISCRIMINATOR AND NOT THE FALLING FINDING COUNT.
   CLAUDE.md §A-FINDING-TOTAL-FALLS: a total falls both when defects are fixed and when the instrument stops looking, and
   those are told apart by what happened to COVERAGE — a blinding drives findings and coverage down together,
   and here findings fell by one while the placements this run could attribute rose by exactly the four blind
   spots it closed, with the audited set (282 interfaces, 153 from rows + 129 derived), the complete-row count
   (160), the reader refusals (0) and the dictionary totals (95/104/15) all byte-identical across the pair.
   THE BRACKET MUST BE EMPTY, and that is the one narrowing that stays. A SIZED array need not hold a C string
   at all — `const char X[10] = "setTimeout"` is a well-formed declaration of ten bytes with NO terminator — so
   its initialiser is a byte sequence and not a name, and reading one would credit a member whose install passes
   the C compiler and hands quickjs a pointer that runs off the end. The unsized form cannot be that.
   Two declarations of the same identifier in one file resolve to nothing, in EITHER spelling and across the two,
   which is the same answer a doubly-declared table gives, because neither can be decided. */
const CHAR_CONST_RE =
  /(?:^|[;{}])\s*(?:static\s+)?const\s+char\s*(?:\*\s*(?:const\s+)?([A-Za-z_]\w*)|([A-Za-z_]\w*)\s*\[\s*\])\s*=\s*((?:"(?:[^"\\]|\\.)*"\s*)+);/gm;

function collectCharConsts(masked, into) {
  CHAR_CONST_RE.lastIndex = 0;
  let m;
  while ((m = CHAR_CONST_RE.exec(masked))) {
    const name = m[1] || m[2];
    into.set(name, into.has(name) ? null : m[3].trim());
  }
}

/* ---- integer constants, for the SELECTOR a shared installer subsets its names by --------------------------- */

/* An INTEGER the C states as a constant. It is needed for exactly one question and it is not a small one: a
   shared installer that walks a table and installs the rows whose mask bit the CALLER asked for. Without the
   arithmetic there is no way to tell which rows a call site takes, and the only alternative to computing it is
   crediting every row to every caller — which is a false COMPLETE wherever the caller's interface really does
   declare a name the mask withholds, and a false COMPLETE is the one error this audit cannot catch from the
   other side, because the member it hides simply never prints. Only what a C constant expression holds is
   evaluated; anything else answers null and the site REFUSES rather than guessing. */
function evalInt(exprIn, consts, macros) {
  const text = macros ? expand(String(exprIn), macros) : String(exprIn);
  const toks = text.match(/0[xX][0-9a-fA-F]+|\d+[uUlL]*|[A-Za-z_]\w*|<<|>>|[()|&^~+]|\S/g);
  if (!toks) return null;
  let i = 0;
  const prim = () => {
    const t = toks[i];
    if (t === undefined) return null;
    if (t === "(") { i++; const v = or(); if (toks[i] !== ")") return null; i++; return v; }
    if (t === "~") { i++; const v = prim(); return v === null ? null : ~v; }
    if (t === "+") { i++; return prim(); }
    if (/^0[xX]/.test(t)) { i++; return parseInt(t, 16); }
    if (/^\d/.test(t)) { i++; return parseInt(t, 10); }
    if (/^[A-Za-z_]\w*$/.test(t)) { if (!consts.has(t) || consts.get(t) === null) return null; i++; return consts.get(t); }
    return null;
  };
  const bin = (next, ops) => () => {
    let v = next();
    while (v !== null && ops.includes(toks[i])) {
      const op = toks[i++], r = next();
      if (r === null) return null;
      v = op === "&" ? (v & r) : op === "^" ? (v ^ r) : op === "|" ? (v | r)
        : op === "<<" ? (v << r) : op === ">>" ? (v >> r) : (v + r);
    }
    return v;
  };
  const shift = bin(prim, ["<<", ">>"]);
  const add = bin(shift, ["+"]);
  const and = bin(add, ["&"]);
  const xor = bin(and, ["^"]);
  const or = bin(xor, ["|"]);
  const v = or();
  return v === null || i !== toks.length ? null : v;
}

/* THE ROW FILTER of a shared installer: `if (!(EH_MASK[i] & mask)) continue;` — a parallel column of the same
   list tested against one of the installer's own parameters. It is the ONE shape this can read, and that is
   stated rather than hidden: anything else with a `continue` in it REFUSES, because the alternative to reading
   the filter is crediting every row to every caller. */
const SELECT_RE = /\bif\s*\(\s*!\s*\(\s*([A-Za-z_]\w*)\s*\[\s*[A-Za-z_]\w*\s*\]\s*&\s*([A-Za-z_]\w*)\s*\)\s*\)\s*continue\s*;/;
function selectorOf(f, R) {
  const m = f.body.match(SELECT_RE);
  if (!m) return { why: "the names come from a table and the body filters rows with a `continue` this cannot " +
                        "read, so which rows a call installs is unknown" };
  const at = f.params.indexOf(m[2]);
  if (at < 0) return { why: `the row filter tests \`${m[2]}\`, which is not one of this installer's parameters` };
  const cells = R.column(m[1], null);
  if (!cells) return { why: `the selector column \`${m[1]}\` could not be read as a table` };
  return { cells, at, table: m[1] };
}

/* `enum { EH_GLOBAL = 1, EH_WINDOW = 2, … }` — a bare name is the previous value plus one, which is C's rule and
   is what makes a list nobody numbered still answerable. A name whose initializer this cannot evaluate is left
   UNKNOWN rather than given a plausible number, and every later bare name in that body is unknown with it. */
function collectEnums(masked, into, macros) {
  const re = /\benum\b\s*(?:[A-Za-z_]\w*\s*)?\{/g;
  let m;
  while ((m = re.exec(masked))) {
    const open = masked.indexOf("{", m.index);
    const end = matchAt(masked, open);
    if (end < 0) continue;
    let next = 0;
    for (const item of splitTop(masked.slice(open + 1, end - 1))) {
      const eq = item.indexOf("=");
      const name = (eq < 0 ? item : item.slice(0, eq)).trim();
      if (!/^[A-Za-z_]\w*$/.test(name)) continue;
      const v = eq < 0 ? next : evalInt(item.slice(eq + 1), into, macros);
      if (v === null) { into.set(name, null); next = null; continue; }
      into.set(name, into.has(name) && into.get(name) !== v ? null : v);
      next = v + 1;
    }
    re.lastIndex = end;
  }
}

class Resolver {
  constructor(macros, typedefs, tablesByFile, headerTables, constsByFile, headerConsts, ints,
              file = null, fn = null) {
    this.macros = macros;
    this.typedefs = typedefs;
    this.tablesByFile = tablesByFile;
    this.headerTables = headerTables;
    this.constsByFile = constsByFile;
    this.headerConsts = headerConsts;
    this.ints = ints;
    this.file = file;
    this.fn = fn;
  }

  /* The same resolver reading ONE scope: the function's own tables, then the file's, then a header's — which
     is what C scoping already says, and the only reason two files may each spell a table `NAMES[]`. */
  for(file, fn = null) {
    return new Resolver(this.macros, this.typedefs, this.tablesByFile, this.headerTables, this.constsByFile,
                        this.headerConsts, this.ints, file, fn);
  }

  /* WHICH CELL A SUBSCRIPT NAMES — an integer, or null when it names every cell. Reading `T[…]` as the whole
     column is right for a LOOP variable (`EH_NAME[i]`, the shape this was written for: the loop installs every
     cell) and is not merely over-generous for a CONSTANT (`LOCATION_CROSS_ORIGIN[LOCATION_XO_HREF]`) — it
     FABRICATES. Every other cell is attributed to a line that never names it, carrying THAT line's install
     FORM, so one accessor install and one method install over a two-cell table each report the other's member
     as the wrong kind of property: two defects in a component that installs both exactly as §3.7.6 and §3.7.7
     say. C's own rule decides which one a subscript is — a name the enum and macro tables evaluate is a
     constant expression, a name the enclosing function declares is a variable — so a local shadowing an
     enumerator stays a variable and the answer stays the whole column. */
  constSubscript(expr, locals) {
    const s = String(expr).trim();
    if (!s) return null;
    if (locals && /^[A-Za-z_]\w*$/.test(s) && locals.has(s)) return null;
    return evalInt(s, this.ints, this.macros);
  }

  /* The cells an indexed read can evaluate to: one for a constant subscript, the whole column for a variable
     one, and null where the constant names a cell the table does not have — a read whose answer no revision of
     this table contains, which is the reader's UNDECIDED and never a neighbouring cell. */
  cellsAt(tableName, field, subscript, locals) {
    const cells = this.column(tableName, field);
    if (!cells) return null;
    const at = this.constSubscript(subscript, locals);
    if (at === null) return cells;
    return at < 0 || at >= cells.length ? null : [cells[at]];
  }

  charConst(name) {
    const scoped = this.file && this.constsByFile.get(this.file);
    if (scoped && scoped.has(name)) return scoped.get(name);
    return this.headerConsts.get(name) || null;
  }

  table(name) {
    const scoped = this.file && this.tablesByFile.get(this.file);
    if (scoped) {
      const inFn = this.fn && scoped.perFn.get(this.fn);
      if (inFn && inFn.has(name)) return inFn.get(name);
      if (scoped.file.has(name)) return scoped.file.get(name);
    }
    return this.headerTables.get(name) || null;
  }

  rows(tableName) {
    const t = this.table(tableName);
    if (!t) return null;
    /* A table that defines its own X-macro carries the meaning WITH it — `#define X(n, m) n,` immediately above
       `EVENT_HANDLERS(X)` is what makes that initializer a list of names rather than a list of pairs. Read it
       from the initializer, layered over the file-wide macros, so the same X-macro list expanded three ways
       gives three different tables and each is right. */
    const local = new Map(this.macros);
    parseDefines(t.body, local);
    const body = expand(t.body.replace(/^[ \t]*#[^\n]*/gm, ""), local);
    return { fields: t.fields, isArray: t.isArray, body,
             rows: splitTop(body).map((r) => r.trim()).filter((r) => r.length) };
  }

  /* One `{ a, b, c }` read against a field list. */
  readRow(row, fields, field) {
    const open = row.indexOf("{");
    const end = matchAt(row, open);
    if (end < 0 || field === null) return null;
    const cells = splitTop(row.slice(open + 1, end - 1)).map((s) => s.trim());
    const idx = fields ? fields.indexOf(field) : -1;
    return idx < 0 || idx >= cells.length ? null : [cells[idx]];
  }

  /* The values a table's COLUMN holds — `ARIA[i].member`, `HL_M[i].name` — or, with no field, the values of a
     flat array of strings: `VALIDITY_FLAG_NAMES[i]`, `DSD_ENUM_IDL[i]`, `EH_NAME[i]`. */
  column(tableName, field) {
    const t = this.rows(tableName);
    if (!t) return null;
    const out = [];
    /* A non-array definition is ONE row — `static const ByteReaderIface X = { … }` — so its fields are read
       straight off the initializer rather than off a row inside it. */
    if (t.isArray === false) return this.readRow(`{${t.body}}`, t.fields, field);
    for (const row of t.rows) {
      let cell = row;
      if (row.trim().startsWith("{")) {
        const one = this.readRow(row, t.fields, field);
        if (!one) return null;                        /* a struct row read as a bare value, or no such field */
        cell = one[0];
      } else if (field !== null) {
        return null;                                  /* a field asked of a flat array */
      }
      out.push(cell);
    }
    return out;
  }

  /* The member NAMES an expression can evaluate to, or null when it cannot be decided statically. `locals` maps
     an identifier to the expressions assigned to it in the enclosing function, which is what carries
     `a = JS_NewAtom(ctx, EH_NAME[i]); JS_DefinePropertyGetSet(ctx, target, a, …)`. */
  strings(exprIn, locals, depth = 0) {
    if (depth > 8) return null;
    let e = expand(exprIn, this.macros).trim();
    for (;;) {
      const before = e;
      e = e.trim();
      e = e.replace(/^\(\s*(?:JSValue|JSValueConst|const\s+char\s*\*|char\s*\*|void\s*\*)\s*\)\s*/, "");
      if (e.startsWith("(") && matchAt(e, 0) === e.length) e = e.slice(1, -1);
      if (e === before) break;
    }
    const lit = e.match(STRING_RE);
    if (lit) return [lit[1]];
    /* adjacent string-literal concatenation: "a" "b" */
    if (/^\s*"(?:[^"\\]|\\.)*"(\s*"(?:[^"\\]|\\.)*")+\s*$/.test(e))
      return [[...e.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((x) => x[1]).join("")];
    const wrap = e.match(/^(JS_NewAtom|JS_NewAtomLen|JS_ValueToAtom)\s*\(/);
    if (wrap) {
      const end = matchAt(e, e.indexOf("("));
      if (end < 0) return null;
      const args = splitTop(e.slice(e.indexOf("(") + 1, end - 1));
      return args.length >= 2 ? this.strings(args[1], locals, depth + 1) : null;
    }
    const cond = splitTop(e, "?");
    if (cond.length === 2) {
      const arms = splitTop(cond[1], ":");
      if (arms.length === 2) {
        const a = this.strings(arms[0], locals, depth + 1), b = this.strings(arms[1], locals, depth + 1);
        return a && b ? [...a, ...b] : null;
      }
    }
    const idx = e.match(/^([A-Za-z_]\w*)\s*\[([^\]]*)\]\s*(?:\.\s*([A-Za-z_]\w*))?$/);
    if (idx) {
      const cells = this.cellsAt(idx[1], idx[3] === undefined ? null : idx[3], idx[2], locals);
      if (!cells) return null;
      const out = [];
      for (const c of cells) {
        const v = this.strings(c, locals, depth + 1);
        if (!v) return null;
        out.push(...v);
      }
      return out;
    }
    const bare = e.match(/^[A-Za-z_]\w*$/);
    if (bare) {
      if (locals && locals.has(e)) {
        const out = [];
        for (const assigned of locals.get(e)) {
          const v = this.strings(assigned, locals, depth + 1);
          if (!v) return null;
          out.push(...v);
        }
        return out.length ? out : null;
      }
      /* the file's (or a header's) string constant — the third spelling of a declared name, after the macro
         and the table; a LOCAL of the same name is the nearer scope and answered above */
      const c = this.charConst(e);
      if (c) return this.strings(c, locals, depth + 1);
    }
    return null;
  }

  /* A TABLE handed to an install helper — `element_declare_reflections(ctx, R_INPUT, n)` names one directly,
     and `TBL[i].field` names a COLUMN of tables, one per row of TBL. It does NOT reach a column the C
     COMPUTES: an array a join fills is a plain subscript with no field, so it answers null here and the site is
     UNRESOLVED unless loadEnvironment's joinedColumns read the join. That is not a limitation to route around
     — the honest answer to "which table is this" is nothing, and the JOIN is a different question asked of the
     two tables it is over. Returns the table names, or null. */
  tableRefs(exprIn, depth = 0) {
    if (depth > 4) return null;
    let e = expand(exprIn, this.macros).trim();
    for (;;) {
      const before = e;
      e = e.trim();
      e = e.replace(/^\(\s*const\s+[A-Za-z_]\w*\s*\*\s*\)\s*/, "");
      if (e.startsWith("(") && matchAt(e, 0) === e.length) e = e.slice(1, -1);
      if (e === before) break;
    }
    if (/^&?\s*[A-Za-z_]\w*$/.test(e)) {
      const nm = e.replace(/^&\s*/, "");
      return this.table(nm) ? [nm] : null;
    }
    const idx = e.match(/^([A-Za-z_]\w*)\s*\[([^\]]*)\]\s*\.\s*([A-Za-z_]\w*)$/);
    if (idx) {
      /* the SAME subscript question as `strings`, asked from the one primitive, so a constant index here
         cannot start naming every reflection table while a constant index there names one member */
      const cells = this.cellsAt(idx[1], idx[3], idx[2], null);
      if (!cells) return null;
      const out = [];
      for (const c of cells) {
        const t = c.trim();
        if (/^\s*(NULL|0)\s*$/.test(t)) continue;     /* a row that declares no reflections */
        const refs = this.tableRefs(t, depth + 1);
        if (!refs) return null;
        out.push(...refs);
      }
      return out;
    }
    return null;
  }
}

/* ---- the install vocabulary ------------------------------------------------------------------------------ */

/* THE FORMS THAT DECLARE AN INSTALLATION. `target` and `name` are argument positions. `ambiguous` marks the two
   forms that are also how any ordinary object is built, and which therefore count only where the object they
   write on is one the corpus declares an interface for (see the header).
   `fn` is the position of the body, read only to catch a `js_noop` member — the lazy stub this audit exists to
   expose, and a ban that has to be expressed against the install FORM rather than against the file's text. */
/* WHAT KIND OF PROPERTY A FORM DEFINES, which is a second thing the IDL states and the audit was not reading.
   Web IDL §3.7.6 Attributes defines EVERY attribute as `PropertyDescriptor{[[Getter]], [[Setter]],
   [[Enumerable]]: true, [[Configurable]]: configurable}` — an ACCESSOR, with [LegacyUnforgeable] deciding
   only the `configurable` — while §3.7.7's operation and §3.7.5's constant are DATA properties. A member
   installed as the wrong one is INSTALLED: it fills its ABSENT row and the interface reads COMPLETE, while
   `Object.getOwnPropertyDescriptor(w, "document").get` is undefined where every browser has a function and
   `w.document = x` writes where the spec ignores it.
   THAT IS THE DEFECT CLASS NO GAP COUNT CAN HOLD: not a missing member, a wrong one. `typeof NodeFilter`
   answered "object" where §3.11.1 constructs a function, and nothing in this audit could have counted it —
   it was found by reading what the spec builds rather than which names were absent. This is the same
   question asked where the audit can answer it mechanically, for every member of every audited interface.
   A form whose kind this cannot state is left UNDECLARED and judged by nobody — the refusal every other
   unread fact in this file gets — and the caller counts those, because a form nobody can judge is a member
   nobody checks. */
const CALL_FORMS = new Map(Object.entries({
  idl_install_accessor:          { target: 1, name: 2, fn: 3, kind: "accessor" },
  /* Web IDL §3.4.10's [LegacyUnforgeable]: the same attribute, defined on the object that IMPLEMENTS the
     interface rather than on its prototype and non-configurable. It is an install like any other — where it
     LANDS is what differs, and the attribution graph already follows the object. */
  idl_install_accessor_unforgeable: { target: 1, name: 2, fn: 3, kind: "accessor" },
  /* WEB IDL §3.7.6 "Attributes"' RECEIVER-STATING ACCESSOR (`idl_install_accessor_this`) IS NOT A ROW HERE,
     AND THE MEASUREMENT IS WHY — the §3.8 row below ends by requiring a new install spelling to be given a row
     here in the same diff that writes it, and that instruction is TRUE OF A DOOR THIS FIXED POINT CANNOT REACH
     and FALSE OF A
     FORM THAT FORWARDS ITS OWN `name` PARAMETER INTO ONE IT ALREADY KNOWS. The new form does the second: it
     hands its `name` straight to core/idl_args.c's `idl_define_accessor`, which the derivation below already
     picks up, so a hand row would be the SECOND COPY of a fact this file computes — the same argument that
     deleted node.c's two rows a few lines down, where the copy's real cost was that it could not carry the
     door's `globalRef` mark.
     MEASURED WITH AN ARMED CONTROL, over the tree that converted core/dom/document_type.c's three members and
     core/dom/range.c's one, counting `installedMembers().records` and the four converted members by name and
     file. THE CONTROL SPEAKS: with ALL FOUR accessor seeds removed (`idl_install_accessor`,
     `idl_install_accessor_this`, `idl_install_accessor_step`, `JS_DefinePropertyGetSet`) records fall
     2965 -> 1814 and the four converted members read 0. THE ROW IS INERT: removing the `_this` row alone
     leaves records at 2965 and the four members at 4, and so does removing all three `idl_install_accessor*`
     rows together — `JS_DefinePropertyGetSet` alone carries the family through `idl_define_accessor`, and the
     three rows alone carry it without `JS_DefinePropertyGetSet` (2930, four members still 4). Every seed in
     this family is redundant with the others for it.
     SO THE QUESTION A NEW SPELLING MUST ANSWER IS NOT WHETHER IT IS LISTED BUT WHETHER IT FORWARDS A CALLER'S
     NAME INTO A FORM ALREADY HERE. Where it does, a row adds nothing and drifts; where it does not — a door
     that names
     the member itself, or one whose name argument is a table column the derivation cannot follow — the §3.8
     row's instruction stands unchanged and the row is owed. The way to tell them apart is the control above and
     not a reading of this map. */
  idl_install_accessor_step:     { target: 1, name: 2, kind: "accessor" },
  /* WEB IDL §3.4.2 [LegacyLenientSetter] — the same §3.7.6 accessor as the plain form, plus the no-op setter
     §3.4.2 asks for. It is registered with a MARK and not merely as another install spelling, because the mark
     is what lets the caller ask the extended attribute's own question in both directions: a member the corpus
     annotates that some component installed through a different form, and a member installed through this one
     that the corpus does not annotate. Neither side of that is stateable from a member list, which is why the
     annotation is read off the real .idl and never restated in C. */
  idl_install_accessor_lenient_setter: { target: 1, name: 2, kind: "accessor", lenientSetter: true },
  idl_install_method:            { target: 1, name: 2, kind: "data" },
  /* §3.4.10's [LegacyUnforgeable] for an OPERATION, the twin of the accessor form two rows up and registered
     with it for the same reason: what differs is where the property LANDS (the object that implements the
     interface, not its prototype) and its descriptor, neither of which changes that this is an install naming
     a member. Unregistered, HTML §7.2.4's `assign`, `replace` and `reload` would be members that SHIP and read
     ABSENT — the false-absent direction this file's own header calls the thing an auditor may not do. */
  idl_install_method_unforgeable: { target: 1, name: 2, kind: "data" },
  idl_install_step_method:       { target: 1, name: 2, kind: "data" },
  idl_install_replaceable:       { target: 1, name: 2, fn: 3, kind: "accessor" },
  idl_install_replaceable_value: { target: 1, name: 2, kind: "accessor" },
  JS_DefinePropertyGetSet:       { target: 1, name: 2, fn: 3, kind: "accessor" },
  /* Web IDL §3.7 "Interfaces" — "a corresponding property exists on the realm's global object. The name of
     the property is the identifier of the interface, and its value is an object called the interface object",
     whose characteristics §3.7.1 "Interface object" describes. A DATA property on the global. This comment used
     to say Web IDL states no descriptor for it, which was a claim about where the descriptor is rather than
     about whether there is one, and it is retired: §3.7 states none INLINE, and Web IDL §3.8 "Platform objects
     implementing interfaces" states it in `define the global property references` — "Perform
     DefineMethodProperty(target, id, interfaceObject, false)." — whose triple ECMAScript §10.2.8
     "DefineMethodProperty ( homeObj, name, closure, enumerable )" writes out. This audit still quotes no triple
     because it reads which members EXIST and what KIND of property each is, and never their attributes; the
     descriptor is stated once in core/idl_args.h and installed through the form below.
     core/dom/node.c's `node_install_interface` and `node_install_interface_ctor` USED TO BE TWO HAND-WRITTEN
     ROWS HERE, and their retired argument is worth keeping because it is still half true: the helper's own
     forwarding install takes the name from a PARAMETER, so unregistered, that line was reported UNRESOLVED
     against every interface whose row names node.c while the CALL SITES that do name one (`"HTMLElement"`,
     `"Element"`, `"Document"`, `"Node"` and thirty more literals) were read by nobody. What the argument
     missed is that the shared-helper derivation below ALREADY reaches both — `node_install_interface_ctor`
     forwards its `name` parameter into the door on the row below, and `node_install_interface` forwards into
     IT — so the rows were a SECOND COPY of a fact this file computes, and the copy could not carry the door's
     `globalRef` mark. Measured across the removal on one tree state: `records` 2826 and `offInstaller` 2157
     both sides, the two derived forms byte-identical to the rows deleted ({target:1, name:2, kind:"data"}),
     and the §3.8 population 182 with the rows and 340 without — which is the 158 installs the copy was
     hiding from the mark. */
  /* §3.8's `define the global property references`, as the engine spells it — the ONE door an interface object,
     a legacy factory function, a §3.11.1 legacy callback interface object or a §3.13.1 namespace object reaches
     the global through. It is NOT `ambiguous`: JS_SetPropertyStr and JS_DefinePropertyValueStr carry that mark
     because they are also how any ordinary object is built, and this form has exactly one meaning.
     IT IS HERE BECAUSE THE DIFF THAT INTRODUCED IT WOULD OTHERWISE HAVE MADE THIS AUDIT BLIND WHERE IT USED TO
     SEE: sixty-nine installs moved off JS_SetPropertyStr in one change, and a form this map does not know is a
     form it does not read. MEASURED rather than argued, by running installedMembers over the same tree with and
     without this row: `records` 2504 without against 2507 with, and `offInstaller` 1781 against 1778 — so three
     members that JS_SetPropertyStr had resolved would have moved to "installed on an object no interface
     declaration reaches", which is the false-absent direction this file's own header forbids, with the total
     still reading clean. THREE AND NOT SIXTY-NINE, because most of these installs put an interface OBJECT on
     the global rather than a MEMBER on an interface, and this audit counts members — the number is small and
     the direction is the one that matters. A new install spelling is a row here, in the same diff that writes
     it. */
  /* AND IT IS NOT A MEMBER INSTALL AT ALL, WHICH IS WHY THE ROW CARRIES A SECOND FIELD. The four things
     §3.8 reaches this call with — an interface object, a [LegacyWindowAlias] of one, a §3.7.2 legacy
     factory function, a §3.11.1 legacy callback interface object, a §3.13.1 namespace object — are
     properties OF A GLOBAL under the construct's own identifier, and no interface declares any of them
     as a member. Asking "which interface prototype does this land on" of one is the wrong question, and
     an auditor that asks it gets an answer it must then either credit (a member of Window named `Node`,
     which Window's IDL does not declare) or refuse (an UNATTRIBUTED line naming no disagreement anybody
     can act on). `globalRef` says which question this record is FOR; the caller asks §3.8's own — is
     this identifier one the corpus places on a global, and on one this realm could be — and never the
     member one. The mark rides the wrapper derivation exactly as `kind` does, so every helper that
     reaches this door is one too without anybody listing them. */
  idl_define_global_property_reference: { target: 1, name: 2, kind: "data", globalRef: true },
  /* Both write a DATA property, which is what makes them the two forms that can be an §3.7.6 violation: an
     IDL attribute is an accessor and nothing else. */
  JS_SetPropertyStr:             { target: 1, name: 2, fn: 3, ambiguous: true, kind: "data" },
  JS_DefinePropertyValueStr:     { target: 1, name: 2, fn: 3, ambiguous: true, kind: "data" },
}));

/* The forms that state an object is one a page reaches members ON without naming a member themselves. Which
   interface it is comes from the tag; these are read for the CONTRADICTION check the header describes — an
   object the C builds with no prototype and one of these nonetheless names cannot be both. */
const TARGET_FORMS = new Map(Object.entries({
  idl_interface_tag:          1,
  JS_SetPropertyFunctionList: 1,
  idl_install_members:        1,
  event_target_install_handlers: 1,
  byte_reader_install:        1,
}));

/* A `JSCFunctionListEntry` row. The name is the first argument of the entry macro; a table is read only when
   something hands it to idl_install_members or JS_SetPropertyFunctionList, so a table that is declared and never
   installed is not credited with anything. */
const ENTRY_RE = /\b(JS_C(?:FUNC|GETSET)\w*_DEF|JS_PROP_\w+_DEF|JS_ALIAS\w*_DEF|JS_OBJECT_DEF)\s*\(/g;
/* The same question of a JSCFunctionListEntry row, answered by the macro that builds it. `JS_ALIAS*_DEF` and
   `JS_OBJECT_DEF` are undeclared: an alias is a second name for a member defined elsewhere, and an object
   entry is a namespace rather than a member. */
const ENTRY_KIND = (macro) => macro.startsWith("JS_CGETSET") ? "accessor"
  : macro.startsWith("JS_CFUNC") || macro.startsWith("JS_PROP_") ? "data" : null;

/* THE TWO-HALVED INSTALL FORMS — a REGISTRY that is filled once per agent and installed once per realm. Both
   halves are named here because the names are only ever in the table the DECLARE half is handed; the install
   half carries a handle, which has nothing to read, and its own
   `idl_install_accessor(ctx, proto, g_reflect[base + i].idl, …)` is the forwarding line of a shared helper,
   audited at the declare site exactly like every other helper's forwarded parameter.
     - the REFLECTIONS: `element_declare_reflections(ctx, table, n)`, whose rows' `idl` field is literally the
       member's IDL name (every HTML content-attribute reflection this engine has).
     - the BYTE READERS: `byte_reader_declare(ctx, &iface)`, where the interface record's `readers` field names
       the table whose rows carry `text`, `json`, `arrayBuffer`, `blob` and `bytes` — the five members Blob,
       File, Request and Response all get from the one component. */
/* THE CONDITIONAL MEMBER — a member the flattened IDL has and the spec's PROSE makes conditional, under a
   condition this user agent does not meet. `idl_members_excluded(ctx, proto, "Iface", table, n, why)` is where
   the engine says so, and reading it is what keeps such a member out of the ABSENT list without the auditor
   holding any list of its own: the knowledge lives with the members, in the component, as code that asserts
   itself per realm. The caller checks it back against the corpus — a name declared here that the IDL no longer
   carries, or that the component nonetheless installs, is an error rather than a line nobody revisits. */
const EXCLUDED_FORM = { fn: "idl_members_excluded", iface: 2, table: 3, why: 5 };

/* THE ROW-FILTERED INSTALL LOOP — the mirror of the exclusion above, and the answer to the last thing this
   file refused. A loop installing `TBL[i].member` with a `continue` between the top and the install installs an
   unknown SUBSET as far as any reader of the source is concerned, and selectorOf refuses it: crediting the
   column would be a false COMPLETE, the one error that never prints. Neither repair the refusal invites is
   sound. Matching the filter's TEXT is the "installation inferred from text" this module's header exists to
   have removed, and it reads the ONE shape it was taught while a filter of any other shape goes on dropping
   names — `if (!TBL[i].enabled) continue;` mentions no parameter and drops names, so "the filter names no
   caller argument, therefore every caller gets the union" turns a loud refusal into a silent false COMPLETE.
   So the C declares the RESULT rather than the filter: `idl_install_covers_column(ctx, target,
   IDL_NAME_COLUMN(TBL, field), why)` says that once the loop is done, `target` carries every name that column
   holds. That is a claim about an OBJECT, so the engine checks it against the object — per realm, as an
   own-property lookup of every name, which fires at the origin naming the member a dropped row would have made
   this credit. THIS side checks the other half: the declaration is matched to an install site by the install's
   OWN arguments — same function, same target object, and a column resolving to the same names in the same
   order, which is the same column — so a declaration no install answers to is reported rather than believed,
   and an install with no declaration stays refused. Neither side can drift while the other stands. */
const COVERS_FORM = { fn: "idl_install_covers_column", target: 1, column: 2, why: 3 };
/* The C spells the column's address, length and stride from ONE table and ONE field through IDL_NAME_COLUMN,
   so the two identifiers this reads are the two the compiler reads. A column written any other way is not this
   declaration and is refused with it — the same rule the exclusion's table argument gets. */
const NAME_COLUMN_RE = /^\s*IDL_NAME_COLUMN\s*\(\s*([A-Za-z_]\w*)\s*,\s*([A-Za-z_]\w*)\s*\)\s*$/;

/* THE SAME COLUMN'S CONSTRUCTOR AXIS — `idl_install_constructs_column(ctx, target, IDL_NAME_COLUMN(TBL, field),
   refuses, n_refuses, why)`, and the SECOND thing a row-filtered minting loop hides. Web IDL §3.7 Interfaces
   puts a property on the realm's global for every exposed interface and Web IDL §3.7.1 Interface object gives
   that object construct steps only where the interface declares a constructor operation — so an interface
   object that CONSTRUCTS and one whose whole body is §3.7.1's TypeError are the SAME answer to COVERS_FORM and
   OPPOSITE answers to `new`. The `continue` deciding which cells reach the mint is C exactly as it is for
   coverage, so this reader does not evaluate it and must not: what it consumes is the C's DECLARATION OF THE
   PARTITION — every name the column holds reached §3.7.1's declared constructor mint EXCEPT the ones `refuses`
   names, which carry the throw. Reading the declaration is the whole of the job; re-deriving the filter is the
   "installation inferred from text" the coverage form's own banner exists to have removed.
   IT IS MATCHED TO THE READ THE LOOP HANDS THE MINT, not to an install. Section 1b already records, per
   forwarded name, WHICH FUNCTION read the column and WHAT THE WHOLE COLUMN RESOLVED TO, so the match is the
   one COVERS_FORM makes — same function, same names in the same order, which is the same column, read by the
   same `strings()` — with the TARGET absent from the key because a forwarded read is an ARGUMENT TO A MINT and
   carries no target. That half is the ENGINE's and not this reader's: idl_install_constructs_column asserts
   per realm that each name is an own property of the object in front of it, which is the one fact here that is
   about an OBJECT and so cannot be checked against source at all.
   AND IT IS RESOLVED AFTER THE WHOLE WALK RATHER THAN INSIDE THE FILE, because the two halves live in
   different files BY CONSTRUCTION: the mint is a shared helper's `idl_step_constructor` and the read is its
   caller's column, so the forwarded record is created while the MINT's file is scanned and the declaration
   while the READ's is. Matching per file, as the coverage form can, would answer differently depending on the
   order of `paths`.
   THE REFUSED HALF REMOVES THE NAME FROM `constructs` AND DOES NOT MERELY STOP HOLDING IT BACK. That is the
   whole difference between reading this declaration and mis-reading it, and the mis-reading is the one a
   reader arrives with: a forwarded read put EVERY cell of the column into `constructs`, and for a refused cell
   that read is now KNOWN WRONG — so clearing only its unproven mark leaves the name in `constructs` and hands
   it straight to the stray-construct charge, which is the accusation engine/idlgen.mjs's own banner records as
   having already cost a reader a hunt for a bug that is not there. A name leaves `constructs` only where EVERY
   forwarded read that contributed it is answered by a declaration that refuses it AND no mint named it
   directly; anything else abstains exactly as before, because a cell of two columns is a question about both.
   THE REFUSAL LIST IS NOT CHECKED BACK AGAINST THE COLUMN HERE, deliberately: idl_install_constructs_column
   does that itself, per realm, and a refusal the column does not hold changes nothing this reader computes —
   the partition it states is over the column's own names. The two-sidedness THIS side owes is the other one,
   below: a declaration no minting read answers to.
   THE RESIDUAL THAT ASKED FOR THIS READER WAS WRONG ABOUT WHAT IT WOULD CLOSE, AND WRONG IN BOTH DIRECTIONS.
   idl_args.c's named residual states, as its WHAT IS NOT COVERED, that this audit still abstains over EVERY
   name a filtered column hands to a shared constructing mint, so that such a name is neither charged as a
   stray construct nor credited as constructing. MEASURED over the one such column in the tree, at a5bd70b1:
   SEVENTY names reached `constructs` through a forwarded read and exactly ONE was abstained on, because the
   abstention is `strayForwarded`, which idlgen.mjs reaches only for a name the corpus declares with NO
   constructor operation. The other SIXTY-NINE are audited interfaces whose IDL declares [HTMLConstructor], so
   `constructs.has(n)` made `ctorMissing` false for each: they were CREDITED as constructing, on exactly the
   read this declaration exists to prove, with `htmlCtorAbsent` and `ctorUnproven` both zero. The clause is
   therefore false of 69 of its own 70, and it is false in the direction that matters — the credit side is the
   larger half AND the one whose wrong answer reports an interface constructible that a page cannot `new`. The
   tell is the one this project already names for a NOT-COVERED clause: it stated a POPULATION rather than a
   property, and the population it named is not the population it described.
   AND ITS NEXT-DIFF CLAUSE, FOLLOWED LITERALLY, IS A REGRESSION AND NOT A PARTIAL FIX. It says to make
   `constructsForwarded` resolve so that `strayForwarded` "stops holding those names back" — and for the ONE
   name in that band, being held back is the only thing between this audit and the charge idlgen.mjs's own
   banner records as having already cost a reader a hunt for a bug that is not there. The name sits in
   `constructs` on a read the declaration now proves wrong FOR IT, so clearing its unproven mark without taking
   it out moves it straight into the stray-construct category, whose row offers a misspelled identifier and an
   unindexed §3.7.2 legacy factory name as its two readings and neither is what happened. Measured by building
   exactly that reading: FINDINGS 3 categories / 455 items becomes 4 / 456, against an engine already right.
   WHAT THE RESIDUAL WAS RIGHT ABOUT is its HOW-ITS-ABSENCE-WOULD-SHOW clause — the band did hold a name of the
   declared column, and reading the declaration empties it — which held at a scale of one rather than of a
   column. That is the clause this project rates reliable and it was; the two that named a mechanism and a
   population are the two that moved. */
const CONSTRUCTS_COLUMN_FORM = { fn: "idl_install_constructs_column", target: 1, column: 2, refuses: 3, why: 5 };
/* A column where every name constructs passes NULL and 0, which the C's own DCHECK pairs — so an empty refusal
   list is the ORDINARY declaration and not one this could not read, and the two must not answer alike. */
const NO_REFUSALS_RE = /^\(?\s*(?:const\s+char\s*\*\s*const\s*\*\s*\)\s*)?NULL\s*$/;

/* The member names one COLUMN of a table holds, in row order. Every cell must resolve, because a column with a
   hole in it is a name list this does not know. */
function columnStrings(R, table, field) {
  const cells = R.column(table, field);
  if (!cells) return null;
  const out = [];
  for (const c of cells) {
    const v = R.strings(c, null);
    if (!v) return null;
    out.push(...v);
  }
  return out;
}

const TABLE_FORMS = [
  /* a reflection IS §3.7.6's attribute — [Reflect] changes where the value comes from, not what kind of
     property the member is — and a byte reader is one of §4's five operations.
     `arg` IS A POSITION AND A POSITION IS A CLAIM ABOUT A SIGNATURE, so it goes stale the day the C gains a
     parameter — and it goes stale QUIETLY, because a resolver handed the wrong argument reports the site as
     UNRESOLVED and this file's own header says an unresolved construct is a member it can neither count nor
     miss. Measured: `element_declare_reflections` gained an interface-name argument in front of its table, and
     with `arg` still 1 every reflection on every interface went ABSENT at once while the run stayed green. The
     tell is a whole family of members disappearing together, which is what a signature change looks like from
     here and what a real regression never does. */
  { declare: "element_declare_reflections", install: "element_install_reflections", arg: 2, field: "idl",
    target: 1, handle: 2, kind: "accessor" },
  { declare: "byte_reader_declare", install: "byte_reader_install", arg: 1, via: "readers", field: "name",
    target: 1, handle: 2, kind: "data" },
];

/* ---- THE GENERATED REGISTRY: a member list the SPEC does not spell either ---------------------------------
 *
 * Every form above takes the member's name out of the corpus, because the member has a name in the corpus. A
 * TABLE_FORMS row reads the very array the C hands its installer, which is what makes it a reading of the C
 * rather than a belief about it. CSSOM §6.6.1 The CSSStyleDeclaration Interface has no such array and cannot:
 * it declares three partial interfaces "for each CSS property property that is a supported CSS property", so
 * the member list is a FUNCTION of the user agent's property set, and the IDL's `_camel_cased_attribute` is a
 * placeholder standing for a hundred names rather than one member. The component answers that correctly — it
 * generates the attributes from lexbor's own property registry — and doing so put its install construct beyond
 * every resolver here: a `char[]` filled by element writes is not a literal, a table index or an identifier.
 *
 * SO THE SITE WAS REPORTED UNRESOLVED, AND THAT IS THE ONE ANSWER THAT MUST NOT STAND. This file's own header
 * says a construct it cannot resolve is a member it can neither count nor miss, so the ABSENT number beside it
 * is a number over a surface with holes in it — and this hole was the whole per-property surface of the three
 * interfaces every declaration block in the engine is. Making the C spell a hundred names would close it by
 * making the component worse: a second copy of lexbor's registry, free to disagree with the one the getters
 * read at run time. The other repair the audit names is the right one — teach the detector the construct.
 *
 * IT IS TAUGHT AS A READING, NOT AS A LIST. The auditor reads THE SAME FILE THE C READS — lexbor is vendored
 * in this tree, so `lxb_css_property_data` in engine/lexbor/…/property/res.h is the array
 * `lxb_css_property_by_id` indexes at run time, not a transcription of it — and it runs §6.6.1's own CSS
 * property to IDL attribute algorithm over it. That leaves exactly one thing it cannot read: whether the C
 * still runs the same algorithm with the same flag over the same rows. Three declarations below say what each
 * §6.6.1 partial interface's installer must be, and each is CHECKED against the C rather than assumed:
 *   - the installer must EXIST and be CALLED. A partial interface whose installer nothing calls is a partial
 *     interface this engine does not have, and crediting its names would be the false COMPLETE this file is
 *     built to remove — so it is a refusal, named with the component the declaration says it lives in.
 *   - the ALGORITHM CALL inside it is read, and its `lowercase first` flag EVALUATED. §6.6.1 gives the
 *     webkit-cased attribute the same algorithm as the camel-cased one and one flag's difference, so the flag
 *     IS the difference between two member lists; reading it off the C is what stops this declaration from
 *     being a second opinion about what the C does. The dashed attribute declares NO algorithm — §6.6.1 says
 *     "where dashed attribute is property" — so its installer running one is the same contradiction.
 * A registry that disagrees with itself (a row count that is not the enum's last entry, a row whose id is not
 * its index, a name whose declared length is not its own bytes) is a refusal too, for the reason every other
 * unread fact here is one: the alternative is a member list computed from data nobody checked. */
const CSS_PROPERTY_REGISTRY = {
  /* relative to this file: the VENDORED lexbor tree, whose res.h is what the engine compiles and links */
  dir: ["lexbor", "source", "lexbor", "css", "property"],
  table: "lxb_css_property_data",
  last: "LXB_CSS_PROPERTY__LAST_ENTRY",
  /* CSSOM §2 Terminology: "The term supported CSS property refers to a CSS property that the user agent
     implements, including any vendor-prefixed properties, but excluding custom properties." Lexbor states the
     two rows that are not properties as ids, and the component excludes them by those ids. */
  notProperties: ["LXB_CSS_PROPERTY__UNDEF", "LXB_CSS_PROPERTY__CUSTOM"],
};

/* CSSOM §6.6.1 The CSSStyleDeclaration Interface's CSS PROPERTY TO IDL ATTRIBUTE algorithm — the same five
   steps the component runs, over the same rows. */
function cssPropertyToIdlAttribute(property, lowercaseFirst) {
  let out = "", uppercaseNext = false;                                   /* steps 1-2 */
  for (const c of lowercaseFirst ? property.slice(1) : property) {       /* step 3, then step 4 */
    if (c === "-") { uppercaseNext = true; continue; }
    out += uppercaseNext ? c.toUpperCase() : c;
    uppercaseNext = false;
  }
  return out;                                                            /* step 5 */
}

const CSS_ALGORITHM = "cssom_css_property_to_idl_attribute";
const GENERATED_FORMS = [
  { fn: "cssom_install_camel_cased_attributes", target: 1, kind: "accessor",
    in: "core/css/css_style_declaration.c",
    partial: "CSSOM §6.6.1's camel-cased attribute",
    /* "For each CSS property property that is a supported CSS property" */
    applies: () => true,
    algorithm: { fn: CSS_ALGORITHM, arg: 1, flag: false },
    name: (p) => cssPropertyToIdlAttribute(p, false) },
  { fn: "cssom_install_webkit_cased_attributes", target: 1, kind: "accessor",
    in: "core/css/css_style_declaration.c",
    partial: "CSSOM §6.6.1's webkit-cased attribute",
    /* "and that begins with the string -webkit-" … "with the lowercase first flag set" */
    applies: (p) => p.startsWith("-webkit-"),
    algorithm: { fn: CSS_ALGORITHM, arg: 1, flag: true },
    name: (p) => cssPropertyToIdlAttribute(p, true) },
  { fn: "cssom_install_dashed_attributes", target: 1, kind: "accessor",
    in: "core/css/css_style_declaration.c",
    partial: "CSSOM §6.6.1's dashed attribute",
    /* "except for properties that have no "-" (U+002D) in the property name" … "where dashed attribute is
       property", which is why this one runs no algorithm at all */
    applies: (p) => p.includes("-"),
    algorithm: null,
    name: (p) => p },
];

/* THE SUPPORTED CSS PROPERTY SET, read from the array the engine links. Every disagreement the two files can
   hold is checked, because each one silently changes the member list this computes: a row count that is not
   the enum's last entry means `lxb_css_property_by_id` walks past the array or stops short of it, a row whose
   id is not its own index means the id the component stores as `magic` names a different property than the
   name it installed, and a declared length that is not the name's own bytes means the algorithm reads a
   truncated name or runs off the end (lexbor's custom-property marker is that row today — it is spelled with a
   Cyrillic С and its `length` is one short — which is exactly why it must be excluded by ID and not by text). */
let cssPropertiesCache = null;
export function cssProperties() {
  if (cssPropertiesCache) return cssPropertiesCache;
  const dir = join(dirname(fileURLToPath(import.meta.url)), ...CSS_PROPERTY_REGISTRY.dir);
  const refuse = (why) => (cssPropertiesCache = { rows: null, why });
  let res, konst;
  try {
    res = readFileSync(join(dir, "res.h"), "utf8");
    konst = readFileSync(join(dir, "const.h"), "utf8");
  } catch (e) {
    return refuse(`lexbor's CSS property registry could not be read: ${e.message}`);
  }
  if (!new RegExp(`\\b${CSS_PROPERTY_REGISTRY.table}\\s*\\[`).test(res))
    return refuse(`res.h no longer defines \`${CSS_PROPERTY_REGISTRY.table}\`, so the array the component ` +
                  `indexes by property id is not the one this read`);
  const ids = new Map();
  for (const m of konst.matchAll(/\b(LXB_CSS_PROPERTY[A-Za-z_0-9]*)\s*=\s*(0[xX][0-9a-fA-F]+|\d+)/g))
    ids.set(m[1], parseInt(m[2]));
  const last = ids.get(CSS_PROPERTY_REGISTRY.last);
  if (last === undefined) return refuse(`const.h no longer states \`${CSS_PROPERTY_REGISTRY.last}\``);
  /* a row: `{(lxb_char_t *) "align-content", 13, LXB_CSS_PROPERTY_ALIGN_CONTENT, …}` — name, byte length, id */
  const ROW = /\{\s*\(lxb_char_t\s*\*\)\s*"((?:[^"\\]|\\.)*)"\s*,\s*(\d+)\s*,\s*(LXB_CSS_PROPERTY\w*)\s*,/g;
  const rows = [...res.matchAll(ROW)].map((m) => ({ name: m[1], length: Number(m[2]), id: m[3] }));
  if (rows.length !== last)
    return refuse(`res.h holds ${rows.length} rows and const.h says ${CSS_PROPERTY_REGISTRY.last} is ${last}`);
  const out = [];
  for (let i = 0; i < rows.length; i++) {
    const r = rows[i];
    if (ids.get(r.id) !== i)
      return refuse(`res.h row ${i} carries the id \`${r.id}\`, which const.h numbers ${ids.get(r.id)} — the ` +
                    `array is not indexed by property id`);
    if (CSS_PROPERTY_REGISTRY.notProperties.includes(r.id)) continue;   /* CSSOM §2 Terminology */
    if (r.name.startsWith("#"))
      return refuse(`res.h row ${i} spells the marker \`${r.name}\` rather than a property name, and CSSOM ` +
                    `§2 Terminology's exclusions are ${CSS_PROPERTY_REGISTRY.notProperties.join(" and ")}`);
    if (Buffer.byteLength(r.name, "utf8") !== r.length || !/^[\x20-\x7e]+$/.test(r.name))
      return refuse(`res.h row ${i} declares \`${r.name}\` to be ${r.length} bytes long and it is not, or it ` +
                    `is not ASCII — §6.6.1's algorithm would not read the name the engine installs`);
    out.push({ id: i, name: r.name });
  }
  return (cssPropertiesCache = { rows: out, why: null });
}

/* ---- which INTERFACE an object is ------------------------------------------------------------------------ */

/* THE MEMBER IS THE INTERFACE'S, NOT THE FILE'S. Reading installation out of the install construct fixed WHAT
   is installed and left WHERE untouched: the audit credited every member any of a row's files installed to that
   row's interface, so html_form.c's `value` — installed on HTMLTextAreaElement.prototype — counted for
   HTMLInputElement, and element_internals.c could not be named in any row at all because its `validity`,
   `labels` and `form` land on ElementInternals. A false ABSENT buries a real gap in noise; a false COMPLETE
   HIDES one, which is strictly worse.
   The interface-scoped fact is already in the components, because Web IDL §3.7.3 makes every interface
   prototype object carry an @@toStringTag whose value is the interface's identifier — `idl_interface_tag(ctx,
   proto, "Element")` is that member, installed because the spec says so and not for this auditor's benefit.
   §3.7.3's [Global] rule puts a [Global] interface's members on the global OBJECT instead, which is an instance
   and therefore carries no tag of its own — the statement for it is already in the code and needs no second
   spelling: `JS_SetGlobalClass(ctx, g_window_class)` says the global IS that class, and the class's prototype
   slot holds the object window.c tagged "Window". Without that edge every member of the largest interface in
   the engine — `fetch`, `location`, `setTimeout`, the ninety handler attributes — would be unattributed.
   Two more forms carry the fact without stating it: `idl_interface_object(ctx, "Response", proto)` builds
   §3.7.1's interface OBJECT — where the STATIC members go — for a named interface, and `JS_SetConstructor(ctx,
   ctor, proto)` says two objects are the two halves of one interface. Neither is read as a NAME: they LINK the
   two objects, so the ctor's statics are attributed through the prototype's tag, and the name
   idl_interface_object was given is then a CHECK against it (see `tagChecks`) rather than a second source of
   truth that could disagree in silence. */
const IFACE_SEEDS = [
  { fn: "idl_interface_tag",  obj: 1, iface: 2 },
  /* §3.13.1's CLASS STRING ON A NAMESPACE OBJECT is the same KIND of statement seen from the other side, which
     is why it seeds the same table. An interface's members are installed on the object the §3.7.3 tag names —
     its interface prototype object — and a NAMESPACE's members are installed on the object the §3.13.1 tag
     names, the namespace object itself; §3.13.1 steps 2-4 put the attributes, the operations and the constants
     directly on it. So "properties installed on the tagged object are this definition's members" is true of
     both, and the two differ only in what the tagged object IS — which is exactly why the C says it with two
     functions instead of one, so a reader of either side can tell which kind it is looking at. */
  { fn: "idl_namespace_tag",  obj: 1, iface: 2 },
];
const IFACE_OBJECT = { fn: "idl_interface_object", iface: 1, obj: 2 };
/* WHICH INTERFACES THIS ENGINE LETS A PAGE `new`, AND WHY THAT IS NOT THE SAME QUESTION AS WHICH ONES HAVE AN
   INTERFACE OBJECT. Web IDL §3.7.1 Interface object gives EVERY exposed interface a property on the global,
   and gives it [[Construct]] steps only where the interface declares a constructor — so the presence of the
   property says nothing about whether `new X()` runs anything. In this engine the two are built by different
   calls and only ONE of them constructs: idl_interface_object mints `idl_illegal_ctor` (its own header says
   "whose call and construct both throw a TypeError"), node_install_interface mints `js_node_iface_ctor`, which
   is the same throw, and node_install_interface_ctor HANGS WHATEVER ITS CALLER MINTED — `Node` and
   `HTMLMediaElement` reach it carrying an idl_interface_object, so it is not a marker of anything. What is
   left is idl_step_constructor, whose own DCHECK ties its stepid to a declared member and which mints
   JS_CFUNC_step_ctor: the engine saying, about the identifier beside it, that this interface's §3.7.1 construct
   steps exist. Read as an install fact here rather than restated by a consumer, for the reason every other one
   is — a second copy of it is the copy that drifts.
   AND `idl_step_constructor` IS ONE OF THE FORMS AND WAS READ AS THE ONLY ONE, WHICH IS THE FALSE ABSENT THIS
   FILE EXISTS TO REFUSE. The paragraph above enumerates the REFUSING calls exhaustively and then names the one
   constructing call it happened to be looking at, and the two are not complements: a component that mints its
   interface object with a plain `JS_NewCFunction2(ctx, js_range_ctor, "Range", 0, JS_CFUNC_constructor, 0)`
   constructs perfectly well and appears in neither list. Read as the single form, SEVEN interfaces a page can
   construct today reported as refusals — AbortController, CustomElementRegistry, DocumentFragment, EventTarget,
   FileReader, Observable and Range — and `new Range()` was the worked example a hand-off carried as evidence
   that the population was unreported, which it was: the interface was already there. A false ABSENT sends
   someone to build what is already built, and it arrives wearing the auditor's authority.
   SO THE QUESTION IS ASKED OF THE MINT, WHICH IS THE THING THAT DECIDES IT. Every constructor in this engine
   is a `JS_NewCFunction2` with a constructing cproto, whatever helper wraps it, and what separates the two
   populations is the CALLBACK: `idl_illegal_ctor`, `js_node_iface_ctor`, each file's own `js_illegal_ctor` and
   abort.c's `js_abort_signal_ctor` are five spellings of ONE body — Web IDL §3.7.1's own "If I was not
   declared with a constructor operation, then throw a TypeError" and nothing else. That body is the engine's
   statement of a refusal, so it is what is read; a list of the five names is the second copy that drifts the
   day a sixth is written. A callback that does anything else CONSTRUCTS.
   The two reads are ordered, and the order is the point: CLASSIFY FIRST, then read the name only where the
   mint constructs. A refusal contributes to neither answer, so its name being a parameter (`idl_interface_object`
   and `node_install_interface` both mint under the `name` they were handed) is nothing to report — while an
   unreadable name on a CONSTRUCTING mint is exactly the false direction and is reported. Read the other way
   round, the two shared helpers produce two unresolved entries per run that no C change could ever clear. */
/* Its two spellings construct alike; the second is the interface whose §3.7.1 constructor steps are overridden. */
const CONSTRUCTING_FORMS = [{ fn: "idl_step_constructor", iface: 1 }, { fn: "idl_step_constructor_overridden", iface: 1 }];
const MINT_FORM = { fn: "JS_NewCFunction2", cb: 1, iface: 2, cproto: 4 };
/* The cprotos that give the minted object [[Construct]]. quickjs's own set plus this fork's JS_CFUNC_step_ctor;
   a cproto outside it makes an ordinary function and is not this question. */
const CTOR_PROTOS = new Set(["JS_CFUNC_constructor", "JS_CFUNC_constructor_magic",
                             "JS_CFUNC_constructor_or_func", "JS_CFUNC_constructor_or_func_magic",
                             "JS_CFUNC_step_ctor"]);
/* §3.7.1's refusal AS THE ENGINE WRITES IT: a body that is nothing but the TypeError, the `(void)` casts that
   silence its unused parameters aside. Deliberately exact rather than a search for the throw ANYWHERE in the
   body — a real constructor that throws a TypeError on a bad argument is not a refusal, and a test that
   matched one would report a built interface as absent. */
const REFUSING_BODY =
  /^\s*\{\s*(?:\(\s*void\s*\)\s*[A-Za-z_]\w*\s*;\s*)*return\s+JS_ThrowTypeError\s*\(\s*[A-Za-z_]\w*\s*,\s*"[^"]*"\s*\)\s*;\s*\}\s*$/;
/* §3.11.1's LEGACY CALLBACK INTERFACE OBJECT, which is a SEED and not a link. A callback interface has no
   interface prototype object — Web IDL §3.7.3's tag is that object's, so there is none anywhere on this one —
   and the constants §3.7.5 defines on it are real members a page reads (`NodeFilter.SHOW_ELEMENT`). So the
   call that builds it is the only statement of which interface those members belong to, and the object it
   states about is the call's RESULT rather than one of its arguments. */
const CALLBACK_IFACE_OBJECT = { fn: "idl_callback_interface_object", iface: 1 };
const CTOR_LINK = { fn: "JS_SetConstructor", ctor: 1, proto: 2 };

/* AN OBJECT THE CORPUS DECLARES IS NOT AN INTERFACE PROTOTYPE OBJECT. Web IDL gives three page-reachable
   objects whose properties are NOBODY'S IDL members — §3.7.4's named properties object, §3.7.9.2's iterator
   prototype object and §3.7.10.2's asynchronous iterator prototype object — and a property installed on one is
   neither a gap to implement nor a member to credit. Left unstated it is indistinguishable from a target the
   attribution FAILED on, which is exactly where §3.7.10.2's `next` and `return` sat: two rows of "installed
   members whose target interface could not be decided", for an object whose interface was never the question.
   So the C says which kind it is at the object's own construction, the same way §3.7.3's tag says an interface
   prototype's identity, and the statement is read here rather than guessed from a name.
   IT IS TWO-SIDED, which is what keeps it from being an allowlist: each kind names the members Web IDL defines
   on it, and anything else installed there is an error rather than a line nobody revisits. */
const NON_INTERFACE_FORMS = new Map(Object.entries({
  idl_async_iterator_tag: { obj: 1, kind: "§3.7.10.2 asynchronous iterator prototype object",
                            members: ["next", "return"] },
}));

/* ---- the scan ------------------------------------------------------------------------------------------- */

function callSites(masked, name) {
  const out = [];
  const re = new RegExp(`\\b${name}\\s*\\(`, "g");
  let m;
  while ((m = re.exec(masked))) {
    const open = masked.indexOf("(", m.index);
    const end = matchAt(masked, open);
    if (end < 0) continue;
    out.push({ at: m.index, args: splitTop(masked.slice(open + 1, end - 1)), text: masked.slice(m.index, end) });
  }
  return out;
}

/* The top-level function bodies, with their parameter names. A function is a `{` whose header ends in `)`;
   an array initializer's `{` follows a `=` and is skipped.
   A `{` THAT IS NEITHER IS THE ONE THIS MUST NOT SWALLOW. Dropping it drops a WHOLE FUNCTION BODY, and every
   install written in it then does not exist as far as the audit is concerned — which already happened once,
   when a `#define` between the last `;` and a function's header made that header unreadable and took
   navigator.c's thirteen environment members and screen.c's nine with it, each reported ABSENT while it was
   shipping. The C facts that make a top-level `{` genuinely not a function are stated below and dropped
   silently because there is nothing there; anything else is UNCLASSIFIED and recorded.
   Unlike localDefs' refusal, this one is counted WHERE IT IS PARSED and not where an answer is depended on,
   and the difference is not an inconsistency: a name whose value could not be read still EXISTS, so a later
   query can be told it is standing on unread ground, but a function that was never seen leaves no member to
   ask about. There is no dependency point to attach to, because the consequence is an absence. */
const AGGREGATE_HEADER = /(?:=|\bstruct\b[\w \t]*|\bunion\b[\w \t]*|\benum\b[\w \t]*|\btypedef\b[\s\S]*)\s*$/;
function functions(masked) {
  const out = [];
  out.unclassified = [];
  let depth = 0, bodyStart = -1, prevBoundary = 0;
  for (let i = 0; i < masked.length; i++) {
    const c = masked[i];
    if (c === '"' || c === "'") {
      i++;
      while (i < masked.length && masked[i] !== c) { if (masked[i] === "\\") i++; i++; }
      continue;
    }
    /* A PREPROCESSOR LINE ENDS THE HEADER. `#define NAV_UA_REST "…"` sits between the last `;` and the next
       function, and treating it as part of that function's header threw the function away — navigator.c's
       thirteen environment members and screen.c's nine went with it, reported ABSENT while they were shipping. */
    if (c === "#" && depth === 0 && /(^|\n)[ \t]*$/.test(masked.slice(Math.max(0, i - 40), i))) {
      while (i < masked.length && masked[i] !== "\n") i++;
      prevBoundary = i + 1;
      continue;
    }
    if (c === "{") {
      if (depth === 0) {
        const header = masked.slice(prevBoundary, i);
        /* a function's header ends in its parameter list; a `#define F(a) {…}` ends the same way and is not one */
        if (/\)\s*$/.test(header)) bodyStart = i;
        else {
          bodyStart = -1;
          if (!AGGREGATE_HEADER.test(header)) out.unclassified.push({ at: i, header: header.trim().slice(-80) });
        }
      }
      depth++;
    } else if (c === "}") {
      depth--;
      if (depth === 0) {
        if (bodyStart >= 0) {
          const header = masked.slice(prevBoundary, bodyStart);
          const po = header.lastIndexOf("(");
          const params = po >= 0
            ? splitTop(header.slice(po + 1, header.lastIndexOf(")")))
                .map((p) => (p.trim().match(/([A-Za-z_]\w*)\s*(\[[^\]]*\])?$/) || [])[1])
                .filter(Boolean)
            : [];
          const nameM = header.slice(0, po < 0 ? header.length : po).match(/([A-Za-z_]\w*)\s*$/);
          out.push({ name: nameM ? nameM[1] : "", params, start: bodyStart, end: i + 1,
                     body: masked.slice(bodyStart, i + 1) });
        }
        prevBoundary = i + 1;
        bodyStart = -1;
      }
    } else if (depth === 0 && c === ";") prevBoundary = i + 1;
  }
  return out;
}

/* `ident = expr` inside one function body — the single hop that carries a name from where it is built to where
   it is installed (`a = JS_NewAtom(ctx, EH_NAME[i])`). Read by statement and then by DECLARATOR, because
   `JSAtom a = JS_NewAtom(ctx, "aborted"), r = JS_NewAtom(ctx, "reason");` is two initialisations and reading it
   as one gave `a` a value with `r`'s whole declarator glued to the end of it. Every assignment to an identifier
   is kept, so a name built two ways resolves to both or to nothing. */
/* EVERY ASSIGNMENT WITH ITS OFFSET, because a variable is not one object. `element_internals_install_protos`
   spells `proto` three times over — ElementInternals.prototype, then CustomStateSet.prototype, then
   ValidityState.prototype — and one node per NAME made those one object carrying three interface tags, which
   credits every member of each to all three. That is the file-granular lie one level further down, so a
   variable is keyed by the ASSIGNMENT that produced the value: a use at offset X belongs to the last definition
   at or before X (version -1 is the value the variable arrived with, which for a parameter is the caller's). */
function localDefs(body) {
  const map = new Map();
  /* Statements at ANY depth — a `{ … }` block inside a function is still this function's code, and counting
     braces hid html_element.c's `JSAtom a = JS_NewAtom(ctx, "content")` inside the block that installs it. */
  const stmts = splitTop(body, ";", false);
  let stmtAt = 0;
  /* WHAT THIS SAW AND COULD NOT ATTRIBUTE TO A NAME — the ledger the analysis above reads so that "there is no
     definition here" and "there is one I could not read" stop being the same answer. An LHS that is not a bare
     identifier is one of two things, and which is a C FACT rather than a judgement:
       - a path through `->`, or a leading `*`, writes the object a POINTER points at. The variable's own value
         is unchanged, so there is genuinely no definition here and nothing to record. 3645 of the corpus's
         4628 such assignments are this. (A leading `*` with a TYPE before it — `JSValue *p = &v` — is a
         declaration and keeps its definition; the dereference is the one that starts with the `*`.)
       - a path of `[…]`/`.` on a bare name changes what that name holds if it is an ARRAY or a STRUCT and does
         not if it is a POINTER. This parser does not read declarations, so it cannot say which: 983 of them,
         over 223 distinct names. That is a REFUSAL, recorded by NAME and OFFSET so a query that depends on the
         name at or after this point can be told it is standing on something unread rather than on nothing. */
  const unread = new Map();
  const unreadable = (lhsText, at) => {
    const s = lhsText.trim();
    if (s.includes("->") || s.startsWith("*")) return;
    const base = s.match(/^([A-Za-z_]\w*)\s*[[.]/);
    if (!base) return;
    if (!unread.has(base[1])) unread.set(base[1], []);
    unread.get(base[1]).push(at);
  };
  /* The declarator list, split on commas — but NOT when the statement is an aggregate initialiser, whose
     commas separate ELEMENTS. Braces are not counted here either: a statement that opens a block carries an
     unmatched `{`, and counting it hid the second declarator of `JSAtom a = …, r = …` inside such a block. */
  const take = (text, base) => {
    const decls = /=\s*\{/.test(text) ? [text] : splitTop(text, ",", false);
    let declAt = base;
    for (const decl of decls) {
      const eq = decl.indexOf("=");
      if (eq >= 0 && !"=!<>+-*/&|^%".includes(decl[eq + 1]) && !"=!<>+-*/&|^%".includes(decl[eq - 1])) {
        const lhsText = decl.slice(0, eq);
        const deref = lhsText.trim().startsWith("*");
        const lhs = deref ? null : lhsText.trim().match(/([A-Za-z_]\w*)$/);
        if (lhs) {
          if (!map.has(lhs[1])) map.set(lhs[1], []);
          map.get(lhs[1]).push({ at: declAt + eq, rhs: decl.slice(eq + 1) });
        } else if (!deref) unreadable(lhsText, declAt + eq);
      }
      declAt += decl.length + 1;                  /* the comma splitTop removed */
    }
  };
  /* A CONTROL-FLOW HEADER IS ITS OWN STATEMENTS, AND WHAT FOLLOWS IT IS ANOTHER. `for (i = 0; i < n; i++)`
     keeps its semicolons INSIDE parens, so splitting the body on top-level semicolons leaves the whole header
     glued to the first declaration in the loop — and reading that statement's FIRST `=` then answered with the
     loop counter and lost the declaration entirely. `JSValue proto = realm_value_get(ctx,
     g_proto_slot[IFACES[i].slot])` and `JSValue proto = JS_GetClassProto(ctx, classes[i])` are exactly those
     statements, which is why css_rule.c's fourteen §6.4 interface objects and element_internals.c's three
     §4.13.7 ones were built over an object no §3.7.3 tag reached: the object had no definition at all, so
     there was nothing for a tag to travel along. The header's own parts are read too — dropping them would
     trade one lost definition for another. */
  const HEADER_RE = /^[\s{}]*(?:else\s+)?\b(?:for|if|while|switch)\s*\(/;
  for (const stmt of stmts) {
    let head = 0;
    for (;;) {
      const m = HEADER_RE.exec(stmt.slice(head));
      if (!m) break;
      const open = head + m[0].length - 1;
      const end = matchAt(stmt, open);
      if (end < 0) break;
      let partAt = open + 1;
      for (const part of splitTop(stmt.slice(open + 1, end - 1), ";", false)) {
        take(part, stmtAt + partAt);
        partAt += part.length + 1;
      }
      head = end;
    }
    take(stmt.slice(head), stmtAt + head);
    stmtAt += stmt.length + 1;                    /* the semicolon splitTop removed */
  }
  for (const defs of map.values()) defs.sort((a, b) => a.at - b.at);
  for (const ats of unread.values()) ats.sort((a, b) => a - b);
  map.unread = unread;                            /* the refusals, read by the query that would depend on them */
  return map;
}

/* `ident = expr` inside one function body — the single hop that carries a name from where it is built to where
   it is installed (`a = JS_NewAtom(ctx, EH_NAME[i])`). Read by statement and then by DECLARATOR, because
   `JSAtom a = JS_NewAtom(ctx, "aborted"), r = JS_NewAtom(ctx, "reason");` is two initialisations and reading it
   as one gave `a` a value with `r`'s whole declarator glued to the end of it. Every assignment to an identifier
   is kept, so a name built two ways resolves to both or to nothing. */
function localAssignments(body) {
  const map = new Map();
  for (const [name, defs] of localDefs(body)) map.set(name, defs.map((d) => d.rhs));
  return map;
}

/* A NAME A FUNCTION WAS GIVEN AND MINTED AN ATOM OUT OF IS STILL THE NAME IT WAS GIVEN, and which parameter it
   came from is the question the derivation below asks. Reading only the identifier standing AT the install
   site answered it for `nav_env(ctx, nav, name, …)` and not for this engine's own accessor installers, which
   write `JSAtom a = JS_NewAtom(ctx, name); JS_DefinePropertyGetSet(ctx, target, a, …)` — so idl_define_accessor
   and idl_define_replaceable were not derived as install forms, and their forwarding lines then reported
   themselves as constructs whose member name is not statically resolvable. Two of the audit's own install
   helpers, named by the audit's own gap report, for the sake of one hop.
   THE HOP IS AN IDENTITY AND NOTHING ELSE: an atom mint over a string is that string (the same rule
   Resolver.strings already reads for JS_NewAtom in the other direction), and a plain assignment carries it.
   An expression that BUILDS a different string — an snprintf, a concatenation, a suffix — reaches no parameter
   and the site stays UNRESOLVED, which is the honest answer and not a silent credit. Two assignments naming
   two different parameters is not one parameter either, and refuses. */
const ATOM_MINT_RE = /^(JS_NewAtom|JS_NewAtomLen|JS_ValueToAtom)\s*\(/;
function paramBehind(fn, locals, expr, depth = 0) {
  if (depth > 4) return -1;
  const e = stripCast(String(expr || ""));
  const direct = fn.params.indexOf(e);
  if (direct >= 0) return direct;
  if (ATOM_MINT_RE.test(e)) {
    const open = e.indexOf("("), end = matchAt(e, open);
    if (end !== e.length) return -1;
    const args = splitTop(e.slice(open + 1, end - 1));
    return args.length >= 2 ? paramBehind(fn, locals, args[1], depth + 1) : -1;
  }
  if (/^[A-Za-z_]\w*$/.test(e) && locals.has(e)) {
    let one = -1;
    for (const rhs of locals.get(e)) {
      const p = paramBehind(fn, locals, rhs, depth + 1);
      if (p < 0 || (one >= 0 && p !== one)) return -1;
      one = p;
    }
    return one;
  }
  return -1;
}

/* THIS KNOWS TWO TYPE NAMES OUT OF THE NINE THE CORPUS CASTS TO, and that narrowness is recorded here rather
   than in a verdict because it is measured to cost nothing TODAY: the census is three install-form target
   arguments carrying a cast this cannot strip, all three `(JSClassID)` in realm.c, all three on a PARAMETER
   rather than a named slot, so all three resolve to nothing either way. It cannot be widened to "any
   parenthesised identifier" without eating `(f)(x)`, and there is no lexical way to know a type name from a
   value name — so the honest state is a narrow stripper whose blind spot is written down and whose cost is a
   number somebody re-measured, not a TODO. If a target ever arrives behind `(JSValueConst *)` or a typedef,
   the install lands as UNRESOLVED with its file and line, which is the loud failure and not a silent one. */
function stripCast(e) {
  let s = e.trim();
  for (;;) {
    const before = s;
    s = s.replace(/^\(\s*(?:JSValue|JSValueConst)\s*\)\s*/, "").trim();
    if (s.startsWith("(") && matchAt(s, 0) === s.length) s = s.slice(1, -1).trim();
    if (s === before) return s;
  }
}

/* `JS_DupValue(ctx, x)` IS x — a reference count is not a different object, and `JS_SetClassProto(ctx, cls,
   JS_DupValue(ctx, html_p))` is the realm taking its own reference to the prototype it was just handed. */
function stripDup(e) {
  const s = stripCast(e);
  const m = s.match(/^JS_DupValue\s*\(/);
  if (!m) return s;
  const end = matchAt(s, s.indexOf("("));
  if (end !== s.length) return s;
  const args = splitTop(s.slice(s.indexOf("(") + 1, end - 1));
  return args.length === 2 ? stripDup(args[1]) : s;
}

/* String and char literals blanked to spaces WITHOUT moving a byte, so a brace inside a message ("a <template>
   element {…}") cannot be mistaken for a block. Every offset into this is an offset into the original, which is
   what lets the guard's own literals be read back out of the unblanked text. */
function blankLiterals(text) {
  const out = text.split("");
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c !== '"' && c !== "'") continue;
    let j = i + 1;
    while (j < text.length && text[j] !== c) { if (text[j] === "\\") j++; j++; }
    for (let k = i + 1; k < Math.min(j, text.length); k++) out[k] = " ";
    i = j;
  }
  return out.join("");
}

/* WHAT GUARDS THIS SITE. A member installed UNCONDITIONALLY on a target that is several tagged prototypes (a
   shared installer's parameter, a loop variable over the element-interface table) really does land on all of
   them, so crediting each is the truth. Under a condition it lands on SOME of them — html_element.c installs
   `relList` on four of the sixty prototypes its loop walks and `sizes` on one — and crediting all sixty would
   put `sizes` on HTMLImageElement, which is the false COMPLETE this whole mechanism exists to remove.
   So the guard is READ rather than merely noticed, the same way an install construct is: a condition made
   entirely of POSITIVE string equalities (`!strcmp(HTML_IFACE[i].iface, "HTMLAnchorElement") ||
   !strcmp(…, "HTMLAreaElement")`) names exactly which of them, and those names are the answer. A NEGATED
   comparison means every interface EXCEPT the one it names, so narrowing to it would be precisely backwards —
   a guard with one of those in it yields no names and the site is reported UNATTRIBUTED instead of guessed.
   Literals that are not interface names (a tag name, an enum value) simply intersect with nothing, which is
   the same answer.
   Returns null when nothing guards the site, otherwise `{ only }` — the names, or null for a guard whose
   subject this cannot read. A guard the ENCLOSING LOOP applies with a `continue` (`if (!(EH_MASK[i] & mask))
   continue;`) is not one of these, and is the coarseness the module header names. */
/* `TBL[…].field` — one cell of one COLUMN, the shape every per-row attribution in this file turns on. */
const COLUMN_REF_RE = /^([A-Za-z_]\w*)\s*\[[^\]]*\]\s*\.\s*([A-Za-z_]\w*)$/;

const PLAIN = new WeakMap();
const plainOf = (f) => {
  if (!PLAIN.has(f)) PLAIN.set(f, blankLiterals(f.body));
  return PLAIN.get(f);
};

/* THE STATEMENT HEADS AN OFFSET STANDS UNDER, innermost first — walked out block by block, so an assignment
   inside an `if` inside a `for` reports both. TWO readers ask different questions of the same walk: guardAt
   asks which interface NAMES a string-compared condition narrows to, and the join derivation below asks which
   two table COLUMNS a condition equates. Sharing the walk is what keeps them one answer about one C construct
   rather than two readings that can disagree about where a statement stands. */
function guardHeadsAt(body, plain, at) {
  const heads = [];
  let i = at;
  for (;;) {
    let s = i;
    while (s > 0 && !";{}".includes(plain[s - 1])) s--;
    heads.push(body.slice(s, i));
    if (s === 0) break;
    /* out to the enclosing block: back over balanced braces to the `{` that opened it */
    i = s - 1;
    if (plain[i] !== "{") {
      let d = 0, k = i;
      for (; k >= 0; k--) {
        if (plain[k] === "}") d++;
        else if (plain[k] === "{") { if (d === 0) break; d--; }
      }
      if (k < 0) break;
      i = k;
    }
    if (heads.length > 8) break;
  }
  return heads;
}

function guardAt(body, plain, at) {
  const guard = guardHeadsAt(body, plain, at).find((h) => /\bif\s*\(/.test(h));
  if (guard === undefined) return null;
  const only = [];
  let usable = false;
  const RE = /(!\s*)?\bstrcmp\s*\(/g;
  let m;
  while ((m = RE.exec(guard))) {
    const open = m.index + m[0].length - 1;
    const end = matchAt(guard, open);
    if (end < 0) return { only: null };
    const args = splitTop(guard.slice(open + 1, end - 1));
    const after = guard.slice(end).match(/^\s*([=!]=)\s*0/);
    if (!m[1] && !(after && after[1] === "==")) return { only: null };   /* a NEGATED comparison */
    const lit = (args[1] || "").trim().match(STRING_RE);
    if (!lit) return { only: null };
    only.push(lit[1]);
    usable = true;
  }
  return { only: usable ? only : null };
}

/* ---- the public answer ------------------------------------------------------------------------------------ */

/* Every .c and .h under `root`, so a macro or a table can be followed to the header it is defined in — the
   §4.10.21 validity-state list lives in constraint_validation.h and the members it names are installed from
   element_internals.c. */
export function loadEnvironment(root) {
  const macros = new Map(), typedefs = new Map(), sources = new Map();
  const walk = (dir) => {
    for (const ent of readdirSync(dir)) {
      const p = join(dir, ent);
      if (statSync(p).isDirectory()) { walk(p); continue; }
      if (![".c", ".h"].includes(extname(p))) continue;
      const orig = readFileSync(p, "utf8");
      const masked = mask(orig);
      sources.set(p, { orig, masked });
      collectMacros(masked, macros);
      collectTypedefs(masked, typedefs);
    }
  };
  walk(root);
  /* AFTER the walk, because an enumerator's initializer may name a macro from any file. */
  const ints = new Map();
  for (const { masked } of sources.values()) collectEnums(masked, ints, macros);
  const fnsOf = new Map();          /* path -> functions() */
  const byName = new Map();         /* function name -> its parameter list (for the argument edge) */
  for (const [path, { masked }] of sources) {
    const fs = functions(masked);
    fnsOf.set(path, fs);
    for (const f of fs) if (f.name && !byName.has(f.name)) byName.set(f.name, f.params);
  }
  /* A CALL SITE MAY SPELL A MACRO, AND THE FUNCTION IT REACHES IS THE ONE THE MACRO NAMES. This reader keys
     every edge it builds — the argument edge into a callee's parameter, the return edge out of it, the shared
     installer's own form — by the identifier AT THE CALL. That is the same identifier the C compiler sees only
     while no macro stands in front of the function, and core/idl_args.h now puts one in front of all twelve
     member-placing entries (and core/events/event_target.h in front of its handler installer) so that each
     call captures its own `__FILE__`/`__LINE__`: `idl_install_method(...)` expands to
     `idl_install_method_at(..., __FILE__, __LINE__)`.
     WITHOUT THIS THE READER LOSES THE FUNCTION ENTIRELY, and it loses it in the direction that reads as an
     improvement. Measured on the diff that introduced the macros, before this resolver existed: ABSENT rose
     455 → 629 and the BLIND SPOTS FELL 331 → 97, because a `byName` miss makes the argument edge vanish, the
     shared installer's `target` parameter then reaches no interface tag, and every member it installs stops
     being read at all — a member nobody reads is a member reported as a gap, and the blind-spot count falls
     because there is nothing left to be undecided about. A falling blind-spot count beside a rising finding
     count is this auditor going blind and never this auditor improving.
     IT IS DERIVED FROM THE `#define` AND NOT FROM A SPELLING. A rule that stripped a trailing `_at` would be a
     count of a spelling: this corpus already has ninety-odd functions whose names end that way — `list_remove_at`,
     `node_insert_at`, `tr_char_at` — and not one of them is this convention. What is read instead is the macro
     table this file already collects: a FUNCTION-LIKE macro whose whole replacement list is one call names the
     function that call reaches, which is what the preprocessor does and is true of any such macro rather than
     of these thirteen. Resolved to a fixed point, because a macro may name another. */
  const MACRO_CALL_RE = /^([A-Za-z_]\w*)\s*\(/;
  const callTarget = (n) => {
    for (let i = 0; i < 8; i++) {
      const d = macros.get(n);
      if (!d || !d.params) return n;
      const m = MACRO_CALL_RE.exec(d.body.trim());
      if (!m || m[1] === n || !byName.has(m[1])) return n;
      n = m[1];
    }
    return n;
  };
  /* THE SAME FACT READ BACKWARDS, computed once rather than by scanning the macro table per question: which
     identifiers a call site may spell to reach one function. `callersOf` needs this direction — it is handed a
     FUNCTION and must find every site that calls it — and a search for the function's own name alone finds
     only the sites that bypass the macro, which for these entries is the shared installers and never the
     components. */
  const macroSpellings = new Map();
  for (const [m, d] of macros) {
    if (!d || !d.params) continue;
    const t = callTarget(m);
    if (t === m) continue;
    macroSpellings.set(t, [...(macroSpellings.get(t) || []), m]);
  }
  const tablesByFile = new Map(), headerTables = new Map();
  const constsByFile = new Map(), headerConsts = new Map();
  for (const [p, { masked }] of sources) {
    const t = scopeTables(masked, typedefs, fnsOf.get(p));
    tablesByFile.set(p, t);
    if (extname(p) === ".h") for (const [k, v] of t.file) headerTables.set(k, headerTables.has(k) ? null : v);
    const c = new Map();
    collectCharConsts(masked, c);
    constsByFile.set(p, c);
    if (extname(p) === ".h") for (const [k, v] of c) headerConsts.set(k, headerConsts.has(k) ? null : v);
  }
  const resolver = new Resolver(macros, typedefs, tablesByFile, headerTables, constsByFile, headerConsts, ints);
  /* THE SHARED INSTALL HELPERS. A function that forwards one of its own PARAMETERS into a member-name position
     IS an install form, at that parameter's position — navigator.c's `nav_env(ctx, nav, "userAgent", …)`
     installs a member and spells the name only at the call site, and node.c's `mixin_install(ctx, proto,
     CHILD_NODE_MIXIN, n)` installs a whole mixin whose names are a column of the TABLE it is handed. Both
     shapes are the same fact — the name comes from the caller — so both are derived here rather than listed,
     and a wrapper around a wrapper is reached by iterating to a fixed point. */
  const forms = new Map(CALL_FORMS);
  /* AND THE FORM MAP IS KEYED BY WHAT A CALL SITE SPELLS, so it holds BOTH identifiers wherever a macro stands
     in front of an install entry — see callTarget above. The two spellings are one form because the site pair
     the macro appends is at the END of the argument list and every position read here (target, name, table,
     field) is counted from the FRONT.
     BOTH DIRECTIONS ARE NEEDED AND EACH ONE ALONE IS A REAL LOSS. A COMPONENT writes the macro, so the derived
     wrappers must be findable under it; a SHARED INSTALLER that forwards its caller's pair writes the `_at`
     function, because the macro would stamp the installer, so the fixed point must recognise that call as an
     install too. Measured on the diff that introduced the macros, with the forms map left keyed on one
     spelling: the `_exposed` and `no_user_code` wrappers stopped being derived at all and their members read
     ABSENT — `length` on DOMTokenList and NamedNodeMap, `get` and `getAll` on CookieStore, `operator` and
     `values` on the CSSMath interfaces — 48 members in total, reported as gaps in components that install
     every one of them.
     IT IS INSIDE THE FIXED POINT because a wrapper discovered on pass N is a form whose own two spellings pass
     N+1 must know. */
  const aliasSpellings = () => {
    let made = false;
    for (const [m] of macros) {
      const t = callTarget(m);
      if (t === m) continue;
      if (forms.has(m) && !forms.has(t)) { forms.set(t, forms.get(m)); made = true; }
      if (forms.has(t) && !forms.has(m)) { forms.set(m, forms.get(t)); made = true; }
    }
    return made;
  };
  for (let pass = 0; pass < 4; pass++) {
    let grew = aliasSpellings();
    for (const [path, { masked, orig }] of sources) {
      for (const fn of functions(masked)) {
        if (!fn.name || forms.has(fn.name)) continue;
        let fnLocals = null;
        const localsOf = () => (fnLocals || (fnLocals = localAssignments(fn.body)));
        for (const [callee, form] of forms) {
          for (const site of callSites(fn.body, callee)) {
            const nameArg = stripCast(site.args[form.name === undefined ? form.tableArg : form.name] || "");
            const col = nameArg.match(/^([A-Za-z_]\w*)\s*\[[^\]]*\]\s*\.\s*([A-Za-z_]\w*)$/);
            const via = col ? fn.params.indexOf(col[1]) : -1;
            const direct = via >= 0 ? -1 : paramBehind(fn, localsOf(), nameArg);
            if (direct < 0 && via < 0) continue;
            const tgt = stripCast(site.args[form.target] || "");
            /* A WRAPPER DEFINES WHAT ITS CALLEE DEFINES. The kind rides the derivation for the same reason
               the name position does: `nav_env` installs whatever idl_install_accessor installs. */
            const derived = { ambiguous: !!form.ambiguous, kind: form.kind, globalRef: !!form.globalRef };
            /* AND WHERE THE TARGET IS NAMED IS PART OF THE DERIVATION, BECAUSE A WRAPPER NEED NOT FORWARD ONE.
               `fn.params.indexOf(tgt)` was written straight into `target`, so a wrapper that installs on an
               object OF ITS OWN — a slot bag it allocated, a listener map it looked up, the object
               idl_global_member_target_at resolved for it — got the position -1. Nothing rejected that: the
               call site then read `site.args[-1]`, which is `undefined`, which `stripCast(… || "")` turns into
               the EMPTY STRING, and the empty string fails the named-object test — so every call of such a
               wrapper was answered `the install target `` is not a named object`, a sentence about an argument
               the caller never wrote, reported at the caller's line. The one consumer that already knew -1 was
               not a position is the record-contradiction check a few lines below, which guards `form.target >= 0`;
               this one indexed with it.
               IT COMPOUNDS, WHICH IS WHY THE POPULATION IS NOT THE ONE THE VERDICT SHOWED: a wrapper around
               such a wrapper reads `""` as ITS forwarded target and gets -1 too, so one unreadable object
               poisons a whole forwarding chain. MEASURED at 58e89cd5: 45 of 98 derived forms carried -1 and
               680 install sites reached one. ONE of them surfaced as a blind spot; the other 679 came through
               an `ambiguous` form, where an empty target makes both `ifaces` and `candidates` empty and the
               arm below files the site as installed on an object NO INTERFACE DECLARATION REACHES — a positive
               claim about an object this reader never looked at, wearing an exoneration's grammar instead of an
               accusation's, in the one bucket nobody counts as blindness.
               SO A TARGET THAT IS NOT A PARAMETER IS CARRIED AS THE SITE IT STANDS AT, and the interface
               question is asked THERE, in the wrapper's own file and function, by the same `interfacesOf` every
               other install goes through. A wrapper whose callee already carries one INHERITS it: the object is
               the callee's, and a further hop does not move it. */
            const tp = form.target === undefined ? -1 : fn.params.indexOf(tgt);
            if (tp >= 0) derived.target = tp;
            else if (form.targetAt) derived.targetAt = form.targetAt;
            else derived.targetAt = { path, rel: path.startsWith(root) ? path.slice(root.length + 1) : path,
                                      fn, expr: tgt, at: fn.start + site.at,
                                      line: lineOf(orig, fn.start + site.at) };
            if (direct >= 0) derived.name = direct;
            else { derived.tableArg = via; derived.field = col[2]; }
            forms.set(fn.name, derived);
            grew = true;
            break;
          }
          if (forms.has(fn.name)) break;
        }
      }
    }
    if (!grew) break;
  }

  /* EVERY FORM NAMES ITS TARGET EXACTLY ONE WAY — an argument POSITION, or the SITE the object stands at.
     This is the invariant the defect above violated, and it is asserted rather than described because the
     violation was not a wrong answer but an ABSENT one wearing an index: `fn.params.indexOf(tgt)` returns -1
     for "not a parameter", `args[-1]` is `undefined`, and every consumer downstream reasoned about the empty
     string it became. Nothing failed and nothing was refused — 680 install sites were answered about an object
     no reader had ever looked at. A form with BOTH names two objects; a form with NEITHER, or with a `target`
     that is not a real index, is that state returning, so it stops the run HERE rather than surfacing 2000
     lines later as a property of the components.
     THE CHECK IS OVER `target`'s PRESENCE and not over its value being -1, because -1 is only the spelling
     this defect happened to have: any expression that is not a parameter index leaves the same hole. */
  for (const [callee, form] of forms) {
    const stated = "target" in form;
    const index = Number.isInteger(form.target) && form.target >= 0;
    if (stated === !!form.targetAt || (stated && !index))
      throw new Error(`[idl-installed] the install form \`${callee}\` does not name its target exactly one ` +
                      `way: \`target\` is ${stated ? `\`${form.target}\`` : "absent"} and a site is ` +
                      `${form.targetAt ? `${form.targetAt.rel}:${form.targetAt.line}` : "absent"}. An argument ` +
                      `POSITION and a SITE are the two ways an object is named here — with both, the form ` +
                      `names two objects; with neither, every one of its call sites is answered about the ` +
                      `empty string`);
  }

  const key = (path, fnName, v) => `${path}::${fnName}::${v}`;

  /* ---- THE OBJECT WITH NO PROTOTYPE, and the assertion it makes ------------------------------------------ */

  /* WHICH objects a member can be installed on is decided by the interface solve below — an object a page can
     reach is an object the corpus DECLARES an interface for, and there is no second solve (see the header).
     The C states the same fact from the other end at the CONSTRUCTION, and that statement is worth asserting
     rather than believing: `JS_NewObjectProto(ctx, JS_NULL)` builds an object with NO PROTOTYPE, which is
     reachable from nothing the page holds — a field read off one cannot reach the page, which is exactly why
     the components build their per-realm state that way (viewport.c's §13.1 resize latch, user_activation.c's
     §6.4.1 timestamps, autofocus.c's §6.6.7 list, focus_event.c's converted dictionary, and `idl_slots_new`,
     which IS that call with a name on it).
     So an object built with no prototype can never be an interface prototype object, and an install form that
     names one is a CONTRADICTION — either the object should have been built as a prototype or the install is
     on the wrong object. It is reported with file, line and form and never tolerated. This is the second
     direction the classification is checked from: the declaration says an undeclared object is a record, and
     the construction says a no-prototype object is a record, and the two are read against each other. */
  const NULL_PROTO_RE = /^\s*JS_NewObjectProto\s*\(\s*[^,]+,\s*JS_NULL\s*\)\s*$/;
  const recordCtors = new Set();
  const isRecordExpr = (e) => {
    const s = stripCast(e);
    if (NULL_PROTO_RE.test(s)) return true;
    const call = s.match(/^([A-Za-z_]\w*)\s*\(/);
    return !!(call && recordCtors.has(call[1]) && matchAt(s, s.indexOf("(")) === s.length);
  };
  /* A function whose EVERY return is such a construction builds records and nothing else, which is what
     `idl_slots_new` is; a wrapper around one is reached by iterating to a fixed point. */
  for (let pass = 0; pass < 4; pass++) {
    let grew = false;
    for (const fs of fnsOf.values())
      for (const f of fs) {
        if (!f.name || recordCtors.has(f.name)) continue;
        const rets = [...f.body.matchAll(/\breturn\s+([^;]+);/g)].map((m) => m[1]);
        if (rets.length && rets.every((r) => isRecordExpr(r))) { recordCtors.add(f.name); grew = true; }
      }
    if (!grew) break;
  }
  /* A variable EVERY assignment of which is such a construction. Every, because a variable is not one object:
     a name reused for a record in one branch and a prototype in another is neither, and answering with the
     first would manufacture the contradiction this reports. */
  const noProtoVars = new Set();
  for (const [path] of sources)
    for (const f of fnsOf.get(path))
      for (const [lhs, rhss] of localAssignments(f.body))
        if (rhss.length && rhss.every((r) => isRecordExpr(r))) noProtoVars.add(key(path, f.name, lhs));

  const recordContradictions = [];
  for (const [path, { orig }] of sources)
    for (const f of fnsOf.get(path)) {
      const named = (t) => /^[A-Za-z_]\w*$/.test(t) && noProtoVars.has(key(path, f.name, t));
      const check = (callee, pos) => {
        for (const site of callSites(f.body, callee)) {
          const t = stripDup(site.args[pos] || "");
          if (named(t))
            recordContradictions.push({ file: path, line: lineOf(orig, f.start + site.at), form: callee, obj: t });
        }
      };
      for (const [callee, form] of forms)
        if (!form.ambiguous && form.target >= 0) check(callee, form.target);
      for (const [callee, pos] of TARGET_FORMS) check(callee, pos);
    }

  /* ---- WHICH INTERFACE EACH OBJECT IS, solved over the whole program ------------------------------------- */

  /* THE ONE SOLVE, and every question about an install target is asked of it: which interface a member lands
     on, and — because an object no declaration reaches is a record — whether it lands on an interface at all.
     A DELETED second solve carried "is this a target" as a SYMMETRIC fact, and symmetry is exactly what a
     shared installer's parameter cannot carry: that parameter is EVERY object its callers hand it, so the facts
     of those objects flow INTO it (and the members it installs land on all of them), but the union it
     accumulates must never flow back OUT to one particular caller's object — which is how one real prototype
     handed to `realm_value_set` told every per-realm record in the engine that it was a prototype too, and
     would tell window.c's global that it is also an HTMLElement. So the argument edge is FORWARD ONLY, and a
     tag that crossed a CONDITIONAL call carries that with it.
     A variable is keyed by the ASSIGNMENT that produced its value (see localDefs), so `proto` reused for three
     prototypes in one function is three objects and not one object with three interfaces. */
  const defsOf = new Map();                       /* path::fn -> Map(var -> [{at, rhs}]) */
  const defsFor = (path, f) => {
    const k = `${path}::${f.name}::${f.start}`;
    if (!defsOf.has(k)) defsOf.set(k, localDefs(f.body));
    return defsOf.get(k);
  };
  /* version -1 is the value the variable arrived with (a parameter's caller-supplied object) */
  const versionAt = (defs, v, at) => {
    const d = defs.get(v);
    if (!d) return -1;
    let i = -1;
    while (i + 1 < d.length && d[i + 1].at <= at) i++;
    return i;
  };
  /* ---- THE REFUSAL LEDGER ------------------------------------------------------------------------------- */

  /* A PRIMITIVE THAT CANNOT READ ITS INPUT MUST BE ABLE TO SAY SO, AND THE ANALYSIS ABOVE IT MUST NOT BE
     ABLE TO CONFUSE "there is nothing here" WITH "there is something I could not read". Every defect this
     reader has had is one instance of that confusion — a string scan crediting a member because the word
     appeared in the file, `lastIndexOf("struct")` matching inside a longer identifier, `PLATFORM[i].install`
     not matching an identifier-call pattern, a `for` header eaten by a top-level semicolon split. Each
     produced a PLAUSIBLE answer where a refusal was owed, and each was found by someone chasing a wrong
     number rather than by the gate. `matchAt` is the one primitive that already has the posture: it returns
     -1 and its header says why. This is that posture made general.
     A refusal is recorded WHERE THE ANSWER IS DEPENDED ON, never where it is parsed and never where it is
     merely keyed. The corpus has 983 assignments this parser cannot attribute; `tagKey` touches 195 of them
     because it keys EVERY named identifier an edge could run through, including `double rgb[3]` and `char
     out[N]` — asking about a name is not depending on the answer, and counting those would rebuild the noise
     this file deletes. The dependencies are the two questions whose answer is an INTERFACE: which interface a
     member's install target is (`interfacesOf`), and which interface a §3.7.1 interface object was built
     over (`ifaceObjects`). A refusal at either is a member or an identity decided on unread ground. */
  const refusals = [];
  const refusalSeen = new Set();
  const refuse = (primitive, path, off, fn, what, why) => {
    const k = `${primitive}|${path}|${fn}|${what}|${off}`;
    if (refusalSeen.has(k)) return;
    refusalSeen.add(k);
    refusals.push({ primitive, file: path, line: lineOf(sources.get(path).orig, Math.max(off, 0)), fn, what, why });
  };
  const refuseUnread = (path, f, v, at) => {
    const ats = defsFor(path, f).unread.get(v);
    if (!ats || ats[0] > at) return;
    refuse("localDefs", path, f.start + Math.max(at, 0), f.name, v,
           `which object \`${v}\` holds here is UNREAD — an earlier assignment writes it through an index or ` +
           `a member path, and whether that changes what \`${v}\` names depends on its declaration, which ` +
           `this parser does not read`);
  };
  /* A top-level `{` that is neither a function header nor a data aggregate — a whole body this reader may have
     dropped, counted at the parse because a member never seen leaves nothing to ask about. */
  for (const [path] of sources)
    for (const u of fnsOf.get(path).unclassified || [])
      refuse("functions", path, u.at, "(file scope)", u.header,
             `a top-level \`{\` whose header is neither a parameter list nor a data aggregate — if this opens ` +
             `a FUNCTION, its whole body and every install in it is invisible to this audit: \`…${u.header}\``);
  /* The file-level integrity question, asked before any answer about the file is believed. */
  for (const [path, { masked }] of sources) {
    const b = bracketFault(masked);
    if (b)
      refuse("brackets", path, b.at, "(file)", b.why,
             `this file's brackets do not nest — ${b.why}. Every span this reader takes from it (a call's ` +
             `arguments, a function's body, a statement) is measured from a delimiter that does not close ` +
             `where it appears to, so no answer about this file can be trusted, including a COMPLETE one`);
  }
  const tagKey = (path, f, v, at) => key(path, f.name, `${v}#${versionAt(defsFor(path, f), v, at)}`);
  const paramKey = (fnName, p) => key("", fnName, p);
  const classKey = (path, c) => key(path, "@class", c);
  const GLOBAL_OBJECT = key("", "@global", "object");

  const tedges = new Map();
  /* `guard` is null for an unconditional edge, `{only}` for a conditional one — `only` naming the interfaces
     the condition pins, or null when this could not read the condition's subject. */
  const tarrow = (a, b, guard) => {
    if (a === b) return;
    if (!tedges.has(a)) tedges.set(a, []);
    tedges.get(a).push({ to: b, guard: guard || null });
  };
  const tlink = (a, b) => { tarrow(a, b, null); tarrow(b, a, null); };
  const tagSeeds = [];            /* {node, ifaces} */
  /* WHICH INTERFACES A FILE DECLARES — not which members it installs. They are two different facts and the
     caller's row cross-check was reading the second where it meant the first: xml_http_request.c BUILDS and
     §3.7.3-TAGS XMLHttpRequestUpload.prototype and XMLHttpRequestEventTarget.prototype, and installs not one
     member on either — Upload declares no members of its own, and the seven handler attributes are
     event_target.c's shared installer's. So the file that IS that interface's component read as a stranger to
     it, and no change to the C could ever have made it stop: an interface with no members of its own has no
     member install to find. A component declares an interface by building its §3.7.3-tagged prototype or its
     §3.7.1 interface object, which is exactly the pair of statements already read below. */
  const declaresIface = new Map();
  const declares = (path, names) => {
    if (!declaresIface.has(path)) declaresIface.set(path, new Set());
    for (const n of names) declaresIface.get(path).add(n);
  };
  const tagIssues = [];           /* a tag whose interface name is not statically decidable */
  const nonIfaceNodes = new Map(); /* node -> the NON_INTERFACE_FORMS kind the C declares it to be */
  const ifaceObjects = [];        /* {node, ifaces, file, line} — checked back against the tag once solved */
  const interfaceTables = new Map();   /* table -> the field whose cells are interface identifiers */
  const columnEqualities = [];         /* {a,b} — two [table, field] pairs one strcmp compares */
  const arrayFills = new Map();        /* file -> name -> every `name[…] = rhs;` written in that file */

  /* THE NAMES ONE SLOT GOES BY. A class id is a VALUE, so the name a prototype was written under is not always
     the name it is read back under: element_internals.c copies §4.13.7's three class ids into a local
     `JSClassID classes[3]` and reads all three prototypes through `JS_GetClassProto(ctx, classes[i])`. The slot
     node is keyed by the identifier, so that copy has to be an edge or the three §3.7.1 interface objects are
     built over an object no tag reaches. Only identifiers this corpus actually USES as a slot are collected,
     so an ordinary assignment between two JSValues cannot manufacture a slot that is not one. */
  const SLOT_ARG = ["JS_SetClassProto", "JS_GetClassProto", "realm_value_set", "realm_value_get"];
  const slotBase = (e) => (stripCast(e || "").match(/^([A-Za-z_]\w*)/) || [])[1];
  /* A SPELLING'S OWN IMPLEMENTATION IS THE FORWARDING, AND THE SLOT IT NAMES IS THE CALLER'S. This is the rule
     the member axis already states at `forms.has(f.name) && fromParam(...)`: a site inside the shared helper a
     form was DERIVED from is the one line that cannot resolve by construction, and reporting it would hide the
     call sites that can, every one of which is read separately.
     UNGUARDED IT IS ONE NODE FOR EVERY PER-REALM VALUE IN THE PROGRAM, which is a different failure from a
     merely missed edge: `realm_value_set` expands to `realm_value_set_at`, whose body is
     `JS_SetClassProto(ctx, slot, v)` with BOTH arguments parameters — so the slot node keyed `slot` collected
     every value any file ever stored in any realm slot, and most of those are ENGINE RECORDS with no interface
     anywhere near them. `realm_value_get_at`'s `return` then handed that union back to every reader BY NAME,
     because the argument and @return edges are keyed on the function name with no path in them. The effect was
     not a blur but a confident wrong answer: a per-realm record read as forty interface prototypes at once, so
     a record field sharing an IDL member's name was CHARGED as that member installed as the wrong kind of
     property, and one C line was charged five times over.
     DERIVED FROM THE MACRO TABLE and never a hand-written name list — callTarget maps a spelling to the body it
     expands to, so a spelling added to SLOT_ARG above is guarded by this same line. A spelling that IS its own
     implementation has no forwarding body to skip, which is why those drop out rather than being listed.
     MEASURED ACROSS THIS GUARD ON ONE TREE STATE, at 0883fbff with this file the only thing changed: the node
     `core/realm.c::@class::slot` held FORTY interfaces and now holds none; 38 `@return` nodes and 189 locals
     inherited that set, and the tags summed over every local named `rec` in the engine fell from 2200 to 2.
     `wrongKind` 6 -> 0 and the undecidable-target blind spot 18 -> 0, both categories emptied, while the
     counts this could have cost did not move at all — ABSENT 500 distinct over 3480 pairs, 160 [Global] member
     placements, and the interfaces-install-every-member line byte-identical. The two-sided check that would
     have caught a LOST prototype is already here and reads zero on both sides: tagChecks `unreached` 0 and
     `contradicted` 0, which is the only reason the loss direction can be ruled out rather than argued.
     NOT CLOSED HERE, and this is the part that is narrower than the rule rather than wrong: a slot argument
     that is a parameter of an ORDINARY helper is still read as a slot node OF THAT HELPER'S FILE, so such a
     helper unions its own file's callers into one node instead of resolving each caller. It is bounded by the
     path, which is exactly what made the realm store a defect and leaves this a residual. The next diff
     resolves that argument in the CALLER's scope, the way `interfacesOf` is already hoisted out of the per-file
     loop so a SELECTED installer's target resolves in the caller's file and function. IT WOULD SHOW as an
     interface whose row reads `complete` while the member is installed only on a sibling built through the same
     helper — never as a refusal, because a union answers. Measured at the same revision, the three such
     helpers in this corpus carry ZERO tags on those nodes, so the shape is live and its population is not. */
  const SLOT_FORWARDING = new Set(SLOT_ARG.map((fn) => callTarget(fn)).filter((n) => !SLOT_ARG.includes(n)));
  const slotNames = new Map();
  for (const [path] of sources) {
    const set = new Set();
    for (const f of fnsOf.get(path)) {
      if (SLOT_FORWARDING.has(f.name)) continue;   /* its slot is the caller's — see SLOT_FORWARDING */
      for (const fn of SLOT_ARG)
        for (const site of callSites(f.body, fn)) {
          const c = slotBase(site.args[1]);
          if (c) set.add(c);
        }
    }
    slotNames.set(path, set);
  }

  for (const [path, { orig }] of sources) {
    for (const f of fnsOf.get(path)) {
      const R = resolver.for(path, f.name);
      const defs = defsFor(path, f);
      const locals = localAssignments(f.body);
      const at = (v, off) => tagKey(path, f, v, off);
      const named = (e) => /^[A-Za-z_]\w*$/.test(e);
      const lineAt = (off) => lineOf(orig, f.start + off);

      /* THE STATEMENT ITSELF: this object is that interface. */
      for (const spec of IFACE_SEEDS)
        for (const site of callSites(f.body, spec.fn)) {
          const obj = stripDup(site.args[spec.obj] || "");
          const expr = site.args[spec.iface] || "";
          const names = R.strings(expr, locals);
          if (!names) { tagIssues.push({ file: path, line: lineAt(site.at), form: spec.fn, expr: expr.trim() }); continue; }
          /* A tag read out of a COLUMN says the table's rows ARE interfaces — html_element.c tags sixty
             prototypes from HTML_IFACE[i].iface — which is what lets a per-row reflection table be attributed
             to the interface of ITS row rather than to all sixty. */
          const col = stripCast(expr).match(/^([A-Za-z_]\w*)\s*\[[^\]]*\]\s*\.\s*([A-Za-z_]\w*)$/);
          if (col) interfaceTables.set(col[1], col[2]);
          if (!named(obj)) { tagIssues.push({ file: path, line: lineAt(site.at), form: spec.fn, expr: obj }); continue; }
          tagSeeds.push({ node: at(obj, site.at), ifaces: names });
          declares(path, names);
        }
      /* TWO COLUMNS A `strcmp` EQUATES HOLD ONE KIND OF VALUE, which is the SECOND statement the C makes about
         which columns name interfaces and the only one that reaches a table no tag is written out of.
         `strcmp(IFACE_REFL[j].iface, HTML_IFACE[i].iface) == 0` says IFACE_REFL's `iface` column holds what
         HTML_IFACE's holds, and HTML_IFACE's is already known because html_element.c tags every per-tag
         prototype out of it. Read rather than listed: a table here naming which columns hold interface
         identifiers would be a second copy of a fact the C states, and the copy nobody runs against reality is
         the one that drifts. */
      for (const site of callSites(f.body, "strcmp")) {
        const a = COLUMN_REF_RE.exec(stripCast(site.args[0] || "").trim());
        const b = COLUMN_REF_RE.exec(stripCast(site.args[1] || "").trim());
        if (a && b) columnEqualities.push({ a: [a[1], a[2]], b: [b[1], b[2]] });
      }
      /* EVERY WRITE INTO AN INDEXED SLOT, kept per file and per name — the raw material the JOIN derivation
         below reads. Matched on the literal-blanked body so a `;` inside a string cannot end a statement, and
         the text is sliced back out of the real body so the right-hand side is the C's own. */
      {
        if (!arrayFills.has(path)) arrayFills.set(path, new Map());
        const perName = arrayFills.get(path);
        for (const m of plainOf(f).matchAll(/\b([A-Za-z_]\w*)\s*\[([^\][;{}]*)\]\s*=\s*([^;{}]*);/g)) {
          const rhsAt = m.index + m[0].length - 1 - m[3].length;
          if (!perName.has(m[1])) perName.set(m[1], []);
          perName.get(m[1]).push({ f, at: m.index, rhs: f.body.slice(rhsAt, rhsAt + m[3].length).trim() });
        }
      }
      /* The objects the corpus declares are NOT interface prototype objects — see NON_INTERFACE_FORMS. The
         node is exact and local: an object handed somewhere else reaches no such declaration and stays
         UNATTRIBUTED, which is the honest answer rather than a widened claim. */
      for (const [fnName, spec] of NON_INTERFACE_FORMS)
        for (const site of callSites(f.body, fnName)) {
          const obj = stripDup(site.args[spec.obj] || "");
          if (named(obj)) nonIfaceNodes.set(at(obj, site.at), spec);
          else tagIssues.push({ file: path, line: lineAt(site.at), form: fnName, expr: obj });
        }
      /* §3.7.1's interface OBJECT — linked to its prototype, and its NAME kept as a check on the tag. */
      for (const site of callSites(f.body, IFACE_OBJECT.fn)) {
        const obj = stripDup(site.args[IFACE_OBJECT.obj] || "");
        const names = R.strings(site.args[IFACE_OBJECT.iface] || "", locals);
        if (named(obj) && names) {
          refuseUnread(path, f, obj, site.at);
          ifaceObjects.push({ node: at(obj, site.at), ifaces: names, file: path, line: lineAt(site.at) });
          declares(path, names);
        }
      }
      for (const site of callSites(f.body, CTOR_LINK.fn)) {
        const c = stripDup(site.args[CTOR_LINK.ctor] || ""), p = stripDup(site.args[CTOR_LINK.proto] || "");
        if (named(c) && named(p)) tlink(at(c, site.at), at(p, site.at));
      }
      /* quickjs's own per-realm class-prototype slot: what a component puts in it is what every later
         JS_GetClassProto of that class hands back, which is how element.c's `element_proto()` answers with the
         object element.c tagged. An INDEXED slot (`g_iface_class[i]`) is read as the whole array, so the slot
         carries every interface the loop put in it — which is exactly what the caller's own name then picks
         one of (see the literal-narrowed return edge below). */
      /* AND `realm_value_set` IS THAT SAME CALL. realm.c holds a per-realm value in exactly this store —
         `realm_value_set` is `JS_SetClassProto(ctx, (JSClassID)slot, v)` and `realm_value_get` is
         `JS_GetClassProto`, over a class declared for the SLOT that nothing is ever constructed with. So the
         engine has two spellings of one mechanism, and reading only quickjs's left css_rule.c's fourteen §6.4
         prototypes and css_style_sheet.c's §6.1.1 StyleSheet.prototype — every one of them §3.7.3-tagged where
         it is built — unreachable from the interface objects built over them. */
      for (const fn of SLOT_FORWARDING.has(f.name) ? [] : ["JS_SetClassProto", "realm_value_set"])
        for (const site of callSites(f.body, fn)) {
          const c = slotBase(site.args[1]);
          const v = stripDup(site.args[2] || "");
          if (c && named(v)) tarrow(at(v, site.at), classKey(path, c), null);
        }
      /* A SLOT ID COPIED TO ANOTHER NAME IS THE SAME SLOT, and the edge runs FORWARD — from the name the
         prototype was written under to the name it is read back under — like every other edge in this graph. */
      for (const m of f.body.matchAll(/\b([A-Za-z_]\w*)\s*(?:\[[^\][;]*\])?\s*=\s*([A-Za-z_]\w*)\s*;/g))
        if (slotNames.get(path).has(m[1]) && slotNames.get(path).has(m[2]))
          tarrow(classKey(path, m[2]), classKey(path, m[1]), null);
      /* A class prototype asserted to hold the members of an object implementing a named interface
         (idl_assert_class_proto_mirrors) is that interface's: HTML §7.2.3's surface, which has no interface
         object and no class string, holds Window's. */
      for (const site of callSites(f.body, "idl_assert_class_proto_mirrors")) {
        const c = slotBase(site.args[1]), expr = site.args[3] || "", names = R.strings(expr, locals);
        if (!c || !names) {
          tagIssues.push({ file: path, line: lineAt(site.at), form: "idl_assert_class_proto_mirrors", expr: expr.trim() });
          continue;
        }
        tagSeeds.push({ node: classKey(path, c), ifaces: names });
        declares(path, names);
      }
      /* §3.7.3's [Global] rule, read off the statement the engine already makes: the global object is an
         INSTANCE of this class, so the interface whose prototype the class's slot holds is the interface whose
         members go directly on it. */
      for (const site of callSites(f.body, "JS_SetGlobalClass")) {
        const c = stripCast(site.args[1] || "");
        if (named(c)) tarrow(classKey(path, c), GLOBAL_OBJECT, null);
      }
      /* WHERE AN EXPRESSION'S OBJECT COMES FROM. Three sources answer with an object that is somewhere else's:
         a name, a class's per-realm prototype slot, and the one global object. */
      const sourceOf = (expr, off) => {
        const e = stripDup(expr);
        if (named(e)) return at(e, off);
        const cp = e.match(/^(?:JS_GetClassProto|realm_value_get)\s*\(\s*[^,]+,\s*([A-Za-z_]\w*)/);
        if (cp) return SLOT_FORWARDING.has(f.name) ? null : classKey(path, cp[1]);
        /* one realm, one global object — every JS_GetGlobalObject in the program answers with it, so the
           [Global] fact reaches the `global` every component installs on. */
        if (/^JS_GetGlobalObject\s*\(/.test(e)) return GLOBAL_OBJECT;
        return null;
      };
      for (const [lhs, ds] of defs)
        for (const d of ds) {
          const r = stripDup(d.rhs);
          /* the RHS is read at the value the variable had BEFORE this definition */
          const src = sourceOf(d.rhs, d.at - 1);
          if (src) { if (named(r)) tlink(at(lhs, d.at), src); else tarrow(src, at(lhs, d.at), null); }
          const io = r.match(/^idl_interface_object\s*\(\s*[^,]+,\s*([^,]+),\s*([^)]*)\)/);
          if (io && named(stripDup(io[2]))) tlink(at(lhs, d.at), tagKey(path, f, stripDup(io[2]), d.at - 1));
          /* §3.11.1's legacy callback interface object — the seed for an interface that has no prototype
             object to tag. Unreadable, it is reported like any other undecidable interface statement rather
             than dropped: the members installed on the object would otherwise be attributed to nothing. */
          if (r.match(/^([A-Za-z_]\w*)\s*\(/)?.[1] === CALLBACK_IFACE_OBJECT.fn) {
            const open = r.indexOf("("), end = matchAt(r, open);
            const cargs = end < 0 ? [] : splitTop(r.slice(open + 1, end - 1));
            const cnames = R.strings(cargs[CALLBACK_IFACE_OBJECT.iface] || "", locals);
            if (cnames) { tagSeeds.push({ node: at(lhs, d.at), ifaces: cnames }); declares(path, cnames); }
            else tagIssues.push({ file: path, line: lineAt(d.at), form: CALLBACK_IFACE_OBJECT.fn,
                                  expr: (cargs[CALLBACK_IFACE_OBJECT.iface] || "").trim() });
          }
          /* AN INSTANCE IS ITS PROTOTYPE'S INTERFACE. `JS_NewObjectProtoClass(ctx, proto, cls)` builds a
             PLATFORM OBJECT over an interface prototype object, so what it implements is whatever that
             prototype was tagged with — and TWO of Web IDL's rules put an interface's members on such an
             object rather than on the prototype: §3.4.10's [LegacyUnforgeable] (HTML §7.2.4's Location marks
             every member of the interface that way) and §3.7.3's [Global]. Without this edge those members are
             UNATTRIBUTED, which the audit reports as a gap that is not there — MessageChannel's `port1` and
             `port2` were in exactly that state, defined as [SameObject] own properties of the channel.
             ONE-WAY, for the reason the return edge is: the interface flows from the prototype to the instance
             built over it, and never back — an instance is one of many, so what is written on one says nothing
             about what its prototype carries. */
          const inst = r.match(/^JS_NewObjectProtoClass\s*\(\s*[^,]+,\s*([^,]+),/);
          if (inst && named(stripDup(inst[1])))
            tarrow(tagKey(path, f, stripDup(inst[1]), d.at - 1), at(lhs, d.at), null);
          const call = r.match(/^([A-Za-z_]\w*)\s*\(/);
          if (call && byName.has(callTarget(call[1]))) {
            /* A CALL THAT NAMES AN INTERFACE GETS THAT INTERFACE'S OBJECT. `html_iface_proto(ctx,
               "HTMLInputElement")` hands back one of the sixty prototypes its table holds, and which one is
               the argument — so the literal picks it out of what the callee's return carries. Without this the
               four prototypes html_element.c hands the forms component are one undecidable blur, and
               html_form.c's `value` on HTMLTextAreaElement.prototype is exactly the member this whole
               attribution exists to stop crediting to HTMLInputElement. The contract is asserted from the
               other side too: html_iface_proto DFAILs on a name its table does not list. */
            const open = r.indexOf("("), end = matchAt(r, open);
            const lits = end < 0 ? [] : splitTop(r.slice(open + 1, end - 1))
              .map((a) => (a.trim().match(STRING_RE) || [])[1]).filter(Boolean);
            tarrow(key("", callTarget(call[1]), "@return"), at(lhs, d.at), lits.length ? { only: lits } : null);
          }
        }
      for (const m of f.body.matchAll(/\breturn\s+([^;]+);/g)) {
        const src = sourceOf(m[1], m.index);
        if (src) tarrow(src, key("", f.name, "@return"), null);
      }
      for (const p of f.params) tarrow(paramKey(f.name, p), tagKey(path, f, p, -1), null);
      const argEdges = (callees, open, site) => {
        const end = matchAt(f.body, open);
        if (end < 0) return;
        const args = splitTop(f.body.slice(open + 1, end - 1));
        /* A CONDITIONAL CALL CARRIES ITS CONDITION. The object a shared installer is handed under
           `if (!strcmp(HTML_IFACE[i].iface, "HTMLAnchorElement") || …)` is not every prototype the loop walks,
           it is those two — so hyperlink.c's twelve members reach HTMLAnchorElement and HTMLAreaElement and
           nothing else, which neither the old file-granular audit nor a plain "conditional, give up" could say. */
        const guard = guardAt(f.body, plainOf(f), site);
        for (const spelled of callees) {
          const callee = callTarget(spelled);
          const params = byName.get(callee);
          if (!params) continue;
          args.forEach((a, k) => {
            const v = stripDup(a);
            if (k < params.length && named(v))
              tarrow(at(v, site), paramKey(callee, params[k]), guard ? { only: guard.only } : null);
          });
        }
      };
      const CALL_RE = /\b([A-Za-z_]\w*)\s*\(/g;
      let cm;
      while ((cm = CALL_RE.exec(f.body))) {
        const callee = cm[1];
        if (!byName.has(callTarget(callee)) || forms.has(callee) || callTarget(callee) === f.name) continue;
        if (IFACE_SEEDS.some((s) => s.fn === callee) || callee === IFACE_OBJECT.fn) continue;
        argEdges([callee], f.body.indexOf("(", cm.index), cm.index);
      }
      /* A CALL THROUGH A TABLE OF FUNCTION POINTERS IS A CALL TO EVERY FUNCTION THAT COLUMN HOLDS, and until
         this edge existed it was a call to NOTHING — the callee is not an identifier, so the direct edge above
         never matched and the arguments reached no parameter. That one gap is where the [Global] fact died:
         `PLATFORM[i].install(ctx, global, doc)` is how every per-realm component in this engine is installed,
         so `global` — which carries Window through §3.7.3's [Global] rule, `JS_SetGlobalClass` and the class's
         prototype slot — reached the `g` of `i_window`, `i_timer`, `i_bar_prop` and 119 others as an untagged
         object. Every member Window installs ON the global was therefore UNATTRIBUTED: the ninety event handler
         IDL attributes, `opener`, `closed`, `top`, `parent`, `setTimeout`, `structuredClone`, `matchMedia`,
         `getComputedStyle`, `requestAnimationFrame` — the largest interface in the engine, attributed to
         nothing, and its ABSENT list inflated by every one of them.
         The column is read the same way every other table in this file is, and it is the FORWARD direction
         only: the callee's parameter is the union of what its callers pass, which is what a function-pointer
         column means. A column this cannot resolve makes no edge, exactly as before. */
      const IND_CALL_RE = /\b([A-Za-z_]\w*)\s*\[[^\]]*\]\s*\.\s*([A-Za-z_]\w*)\s*\(/g;
      let im;
      while ((im = IND_CALL_RE.exec(f.body))) {
        const cells = R.column(im[1], im[2]);
        if (!cells) continue;
        const names = [...new Set(cells.map((c) => stripCast(c).trim())
          .filter((c) => /^[A-Za-z_]\w*$/.test(c) && byName.has(callTarget(c)) && callTarget(c) !== f.name))];
        if (names.length) argEdges(names, im.index + im[0].length - 1, im.index);
      }
    }
  }
  /* The closure. A tag that crossed a CONDITIONAL edge arrives UNCERTAIN — the object may be that interface,
     so the candidate is kept and named — EXCEPT where the condition NAMES it, which pins it as firmly as an
     unconditional edge would. */
  const tags = new Map();
  const put = (node, iface, certain) => {
    let m = tags.get(node);
    if (!m) tags.set(node, m = new Map());
    if (m.get(iface) === true || (m.has(iface) && !certain)) return false;
    m.set(iface, !!certain);
    return true;
  };
  const tqueue = [];
  for (const s of tagSeeds) for (const n of s.ifaces) if (put(s.node, n, true)) tqueue.push(s.node);
  while (tqueue.length) {
    const v = tqueue.pop();
    const outs = tedges.get(v) || [];
    if (!outs.length) continue;
    for (const [iface, certain] of [...tags.get(v)])
      for (const e of outs) {
        const through = !e.guard ? certain : !!(e.guard.only && e.guard.only.includes(iface));
        if (put(e.to, iface, through)) tqueue.push(e.to);
      }
  }

  /* THE EQUALITIES, CLOSED. An interface column reached through any chain of string equalities is an interface
     column; the walk is to a fixpoint because a join can be two hops (a table keyed against a table keyed
     against the tagged one) and stopping at one would be a rule that happens to fit today's C. A table that
     already has a column recorded is left alone — two answers for one table is a fact this cannot decide, and
     the first is the one a tag made. */
  for (let moved = true; moved;) {
    moved = false;
    for (const { a, b } of columnEqualities)
      for (const [from, to] of [[a, b], [b, a]])
        if (interfaceTables.get(from[0]) === from[1] && !interfaceTables.has(to[0])) {
          interfaceTables.set(to[0], to[1]);
          moved = true;
        }
  }

  /* A COLUMN THE C COMPUTES RATHER THAN WRITES — the JOIN, read as the relational operation it is.
     html_element.c keeps §4's per-interface reflection sets in a table of their own and joins it onto the
     element-interface rows once per agent (`g_iface_refl[i] = IFACE_REFL[j].refl` under
     `strcmp(IFACE_REFL[j].iface, HTML_IFACE[i].iface) == 0`), then hands `g_iface_refl[i]` to the declare. Read
     as an ordinary subscript that is neither a literal, a table cell nor a plain identifier, that argument
     resolves to nothing and the whole per-interface HTML reflection surface is UNRESOLVED — every one of those
     members neither counted nor missed, so each HTML interface's ABSENT row listed reflections it installs.
     WHAT IS READ IS THE JOIN AND NOT ITS RESULT: the array IS the column `B.F` KEYED BY `B.K`, because the
     guard says which row of B each cell was taken from. The INDEX side drops out entirely — a cell is filed
     under the interface its OWN row names — which is the same rule the table's-own-row attribution states, and
     it is why the two tables being ordered differently cannot matter. The index side is kept for one thing: the
     set of interfaces some row actually WEARS, so a set declared for an interface no row wears is refused
     instead of credited, which is the false COMPLETE this file exists to make impossible.
     Every condition below is a REFUSAL when unmet, so a C rewritten into a shape this cannot read goes back to
     UNRESOLVED — loud — rather than to a silent credit. */
  const joinedColumns = new Map();
  for (const [path, perName] of arrayFills) for (const [name, fills] of perName) {
    /* A FILE-SCOPE array and not a local: the join is a fact about the program, and a local of the same name in
       some other function is a different object. The declaration is the one occurrence of `name[` outside
       every function body in the file. */
    const src = sources.get(path);
    if (!src) continue;
    const fns = fnsOf.get(path) || [];
    let declared = false;
    for (const m of src.masked.matchAll(new RegExp(`\\b${name}\\s*\\[`, "g")))
      if (!fns.some((f) => m.index >= f.start && m.index < f.end)) { declared = true; break; }
    if (!declared) continue;

    let table = null, field = null, keyField = null, against = null, real = 0, bad = false;
    for (const fill of fills) {
      if (/^(NULL|0)$/.test(fill.rhs)) continue;       /* the default the join overwrites */
      const c = COLUMN_REF_RE.exec(fill.rhs);
      if (!c) { bad = true; break; }
      if (table === null) { table = c[1]; field = c[2]; }
      else if (table !== c[1] || field !== c[2]) { bad = true; break; }
      /* THE GUARD IS WHAT MAKES IT A JOIN. Without it the assignment says only that some cell of the array is
         some cell of the column, which is a fact about INDICES and names no key at all. */
      let keyed = null;
      for (const head of guardHeadsAt(fill.f.body, plainOf(fill.f), fill.at)) {
        for (const site of callSites(head, "strcmp")) {
          const x = COLUMN_REF_RE.exec(stripCast(site.args[0] || "").trim());
          const y = COLUMN_REF_RE.exec(stripCast(site.args[1] || "").trim());
          if (!x || !y) continue;
          for (const [k, other] of [[x, y], [y, x]])
            if (k[1] === c[1] && interfaceTables.get(k[1]) === k[2]) keyed = { k, other };
        }
        if (keyed) break;
      }
      if (!keyed) { bad = true; break; }
      if (keyField !== null && (keyField !== keyed.k[2] || against.table !== keyed.other[1])) { bad = true; break; }
      keyField = keyed.k[2];
      against = { table: keyed.other[1], field: keyed.other[2] };
      real++;
    }
    if (bad || !real || !table) continue;
    joinedColumns.set(`${path}\u0000${name}`, { table, field, key: keyField, against });
  }

  /* THE CHECK BACK. §3.7.1's interface object was built for a NAMED interface; §3.7.3's tag says what the
     prototype behind it IS. They are two statements about one interface, made in two places, so either one can
     catch the other being wrong: a DISAGREEMENT means one of them names the wrong interface, which nothing else
     in the build would notice. A prototype this reaches no tag from is NOT an accusation that the tag is
     missing — it is this detector saying it could not follow the object, the same admission the UNRESOLVED list
     makes, and it is reported as such rather than as a gap in the component. */
  const tagChecks = [];
  for (const o of ifaceObjects) {
    const m = tags.get(o.node);
    const have = m ? [...m.keys()] : [];
    if (!have.length) tagChecks.push({ kind: "unreached", ifaces: o.ifaces, have, file: o.file, line: o.line });
    else if (!o.ifaces.some((n) => have.includes(n)))
      tagChecks.push({ kind: "contradicted", ifaces: o.ifaces, have, file: o.file, line: o.line });
  }

  return { macros, typedefs, sources, resolver, forms, fnsOf, callTarget, macroSpellings,
           tags, tagKey: (path, f, v, at) => tagKey(path, f, v, at), tagIssues, tagChecks, interfaceTables,
           joinedColumns, nonIfaceNodes,
           recordContradictions, declaresIface, ints, refusals, refuseUnread };
}

/* EVERY INSTALLED MEMBER, ATTRIBUTED TO THE INTERFACE ITS TARGET IS — one record per (member, site), carrying
   the interfaces it lands on or, when the target's interface cannot be decided, nothing and the reason. A
   record with no interface is NOT credited to the file it was written in: that fallback is exactly the false
   COMPLETE this attribution exists to remove, and the caller reports it as its own category instead.
   `paths` are absolute; pass the whole program, since which interface a member belongs to is a fact about the
   object it is installed on and not about which row named the file. */
/* WHAT THE GENERATED INSTALLER ACTUALLY RUNS, read out of its body: the §6.6.1 algorithm call and its
   `lowercase first` flag, which is the ONE fact the registry read cannot supply and the whole difference
   between the camel-cased member list and the webkit-cased one. Returns null when the C says what the
   declaration says, and the sentence to refuse with otherwise. */
function generatedRefusal(form, env) {
  let body = null;
  for (const fns of env.fnsOf.values()) {
    const f = fns.find((x) => x.name === form.fn);
    if (f) { body = f.body; break; }
  }
  if (body === null) return `\`${form.fn}\` is declared as ${form.partial}'s installer and no such function exists`;
  const runs = callSites(body, CSS_ALGORITHM);
  if (!form.algorithm) {
    return runs.length === 0 ? null
      : `${form.partial} is the property name itself, and \`${form.fn}\` runs ${CSS_ALGORITHM} over it`;
  }
  if (runs.length !== 1)
    return `${form.partial} is named by one run of ${CSS_ALGORITHM} and \`${form.fn}\` runs it ${runs.length} time(s)`;
  const arg = String(runs[0].args[form.algorithm.arg] ?? "").trim();
  const flag = arg === "true" || arg === "1" ? true : arg === "false" || arg === "0" ? false : null;
  if (flag === null)
    return `\`${form.fn}\` passes \`${arg}\` as ${CSS_ALGORITHM}'s lowercase first flag, which is not a ` +
           `constant this can evaluate, so which of two member lists it installs is unknown`;
  if (flag !== form.algorithm.flag)
    return `${form.partial} is obtained with the lowercase first flag ${form.algorithm.flag ? "SET" : "UNSET"} ` +
           `and \`${form.fn}\` passes \`${arg}\``;
  return null;
}

export function installedMembers(paths, env) {
  const records = [], unresolved = [], offInstaller = [], excluded = [], unselected = [];
  /* Every interface a page can actually `new` in this engine — the identifiers CONSTRUCTING_FORMS name and the
     identifiers a MINT_FORM whose callback is not §3.7.1's refusal names. Both, because either alone is a
     false ABSENT: read as CONSTRUCTING_FORMS only, seven built interfaces reported as refusals. */
  const constructs = new Set();
  /* THE CONSTRUCTING MINTS THIS SCAN COULD NOT READ, kept as their own list beside `unresolved` rather than
     recovered from it by matching a form name — the caller must not re-derive which unresolved entries were
     constructor mints, because that would be a second copy of the rule this file owns. `constructs` is a set of
     NAMES, so a site that produced none makes it incomplete by an unknown amount: while this list is non-empty
     NO interface's absence from `constructs` proves anything, and a consumer that charges one ABSENT anyway is
     the false direction section 1b's header names. */
  const constructsUnread = [];
  /* HOW EACH NAME WAS READ, because the two readings do not prove the same thing and the difference is
     REPORTABLE rather than decidable here. A literal beside the mint names ONE interface and proves it. A name
     read out of a table COLUMN through a helper's parameter is one CELL of the set the caller's loop iterates,
     and a C loop may `continue` past a row for a reason no static reader can evaluate — so the column proves
     the mint REACHES these names and not that it runs for each of them. That is the same rule the member axis
     already states out loud: `idl_install_covers_column` exists exactly because a loop's row filter can remove
     a name, and it is the C that declares it does not. Nothing here guesses which way an unread filter went;
     the caller prints the provenance wherever a credited name contradicts the IDL, which is where the
     difference can matter. */
  const constructsDirect = new Set();
  const constructsForwarded = new Map();
  /* THE DISTINCT READS BEHIND THOSE NAMES, AND WHICH READ CONTRIBUTED EACH — the two things a constructor-axis
     column declaration is matched against (see CONSTRUCTS_COLUMN_FORM). `constructsForwarded` keeps ONE record
     per name because the row it prints wants one address; whether the mint reaches a name that is a cell of
     TWO columns is a question about both, so the resolution after the walk reads every contributor rather than
     the first. Keyed by the read's own file, line and expression, because one read pushes one entry per ROW
     and a table naming an interface under two tags pushes that name twice. */
  const forwardedReads = new Map();
  const forwardedOf = new Map();
  /* The constructor-axis partitions the corpus declares, collected across the whole walk for the reason the
     form's banner gives: the read a declaration answers is recorded while a different file is scanned. */
  const constructsColumns = [];
  const { forms } = env;
  /* which GENERATED_FORMS installers the corpus calls at all — see the loop after the file walk */
  const called = new Set();

  /* WHICH INTERFACE THIS TARGET IS — hoisted out of the per-file loop because a SELECTED installer's target is
     resolved in the CALLER's file and function, not in the one the install is written in. */
  const interfacesOf = (path, f, targetExpr, off) => {
    const v = stripDup(targetExpr || "");
    if (!/^[A-Za-z_]\w*$/.test(v))
      return { ifaces: [], candidates: [], why: `the install target \`${(targetExpr || "").trim()}\` is not a named object` };
    env.refuseUnread(path, f, v, off - f.start);
    /* AN OBJECT THE C DECLARES IS NOT AN INTERFACE PROTOTYPE OBJECT — asked FIRST, because "which interface
       is this" is not the question there and an unanswered question is what this whole file refuses to fake. */
    const kind = env.nonIfaceNodes.get(env.tagKey(path, f, v, off - f.start));
    if (kind) return { ifaces: [], candidates: [], nonInterface: kind, why: null };
    const m = env.tags.get(env.tagKey(path, f, v, off - f.start));
    if (!m || !m.size)
      return { ifaces: [], candidates: [], why: `no interface tag reaches \`${v}\`` };
    const certain = [...m].filter(([, c]) => c).map(([n]) => n);
    const all = [...m.keys()];
    /* ONE interface is one interface however the site was reached — a conditional call changes WHETHER the
       member is installed, which is not what this asks; it asks WHICH interface it lands on. */
    const one = certain.length ? certain : all;
    if (one.length === 1) return { ifaces: one, candidates: [], why: null };
    if (!certain.length)
      return { ifaces: [], candidates: all, why: `\`${v}\` is reached conditionally from ${all.length} tagged prototype(s)` };
    /* SEVERAL tagged prototypes and a conditional site: the member lands on some of them, not on all. The
       guard is read (see guardAt) — where it names them, those are the answer; where it does not, this is
       named UNATTRIBUTED rather than guessed, because crediting all of them is the false COMPLETE. */
    const guard = guardAt(f.body, plainOf(f), off - f.start);
    if (guard) {
      const named = guard.only ? certain.filter((n) => guard.only.includes(n)) : [];
      if (named.length) return { ifaces: named, candidates: [], why: null };
      return { ifaces: [], candidates: certain,
               why: `\`${v}\` is ${certain.length} tagged prototypes and this install is under a condition ` +
                    `that does not name which` };
    }
    return { ifaces: certain, candidates: [], why: null };
  };

  /* WHICH INTERFACE A WRAPPER'S OWN TARGET IS — the mirror of the hoist above. That one exists because a
     SELECTED installer's target is resolved in the CALLER's file and function; this one because a wrapper that
     installs on an object it holds itself resolves in the CALLEE's. Both are `interfacesOf` asked in the scope
     the expression actually stands in, which is the only scope that can answer it.
     THE REASON TRAVELS WITH THE ANSWER. A refusal composed in the wrapper's scope names an identifier the
     caller never wrote, so read at the caller's line it is a sentence about the wrong file — the
     mis-addressed-assert defect arriving in a blind spot's text. Every `why` from here therefore says whose
     object it is and where that object is held, so the line a reader is sent to is the line that decides it. */
  const wrapperTarget = (w) => {
    const a = interfacesOf(w.path, w.fn, w.expr, w.at);
    if (!a.why) return a;
    return { ...a, why: `${a.why} — the object installed on is \`${w.expr || "(nothing)"}\`, which ` +
                        `\`${w.fn.name}\` holds at ${w.rel}:${w.line}, so no argument at this call site names it` };
  };

  /* EVERY CALL OF A FUNCTION, corpus-wide, with the function and file it stands in — what a SELECTED
     installer's subset is resolved against. */
  const callersOf = (name) => {
    const out = [];
    /* EVERY IDENTIFIER THAT REACHES THIS FUNCTION, not only its own name — see loadEnvironment's callTarget
       for why a call site may spell a macro instead. The self-exclusion stays keyed on the FUNCTION's own name,
       because what it excludes is a body finding itself and a macro name is never a body's name. */
    const spellings = [name, ...(env.macroSpellings.get(name) || [])];
    for (const p of paths) {
      if (!env.sources.get(p)) continue;
      for (const cf of env.fnsOf.get(p) || []) {
        if (cf.name === name) continue;
        for (const spelled of spellings)
          for (const site of callSites(cf.body, spelled)) out.push({ path: p, fn: cf, site });
      }
    }
    return out;
  };

  /* Keyed by the FUNCTION RECORD, so it is the same answer wherever it is asked from — the caller-side reader
     below resolves a name in a function belonging to another file than the one being walked. */
  const localsCache = new Map();
  const localsFor = (f) => {
    if (!f) return null;
    if (!localsCache.has(f)) localsCache.set(f, localAssignments(f.body));
    return localsCache.get(f);
  };

  /* A MINT WHOSE INTERFACE IDENTIFIER IS A PARAMETER OF THE FUNCTION IT STANDS IN — read at the CALLERS,
     because that is where the name is. `fromParam` above answers the MEMBER axis's version of this question by
     SKIPPING the forwarding line, and that is sound there for a reason that does not hold here: a shared member
     installer forwards to a form the audit reads at every caller too, so the names are collected anyway. A
     constructing mint reached through a helper is not: `custom_elements_element_constructor(ctx, iface)` is not
     `idl_step_constructor`, so no caller of it is a site this scan reads, and the parameter was the only place
     the name could have come from. Skipping it there loses the name; reporting it loses nothing but proves
     nothing, and section 1b's own header says which direction that error runs in — an unread constructing mint
     reads as an interface the engine REFUSES to construct, which is the false ABSENT.
     THE RULE IS DERIVED AND NOT RESTATED: the parameter's POSITION comes from the function's own parameter
     list, the argument at that position is read by the SAME `strings()` every other name goes through, and a
     caller whose own argument is a parameter forwards again. Nothing here knows a helper's name.
     IT ABSTAINS RATHER THAN CREDITING A SUBSET, at every step: a helper the corpus never calls, a caller whose
     argument cannot be read, a caller whose argument COUNT does not match the parameter list (the parse drops
     an unnamed parameter, so the positions cannot be aligned and an index would name the wrong argument), and
     a forwarding cycle all answer null, which leaves the site UNRESOLVED exactly as before. */
  const throughCallers = (f, expr, seen, via) => {
    const v = String(expr).trim();
    if (!f || !/^[A-Za-z_]\w*$/.test(v)) return null;
    const at = f.params.indexOf(v);
    if (at < 0 || seen.has(f)) return null;
    seen.add(f);
    const callers = callersOf(f.name);
    if (!callers.length) return null;
    const out = [];
    for (const c of callers) {
      if (c.site.args.length !== f.params.length) return null;
      const arg = c.site.args[at];
      if (arg === undefined) return null;
      const R = env.resolver.for(c.path, c.fn.name);
      const src = env.sources.get(c.path);
      /* `callersOf` scans a function BODY, so its offsets are body-relative and the file offset is the
         function's start plus that — the same conversion the SELECTED-installer reader below makes. Reading
         the raw offset names a line near the top of the file, which is a coordinate that looks plausible and
         sends the reader nowhere. */
      const where = { file: c.path, line: src ? lineOf(src.orig, c.fn.start + c.site.at) : 0,
                      expr: String(arg).trim().replace(/\s+/g, " ") };
      const direct = R.strings(arg, localsFor(c.fn));
      const names = direct || throughCallers(c.fn, arg, seen, via);
      if (!names) return null;
      if (direct) {
        /* WHICH FUNCTION READ THE COLUMN AND WHAT THE WHOLE READ RESOLVED TO, carried with every name it
           produced — a `via` entry is one NAME and a constructor-axis declaration is about the COLUMN, so the
           column has to travel with the name or the two could only be matched by re-reading the expression,
           which is a second copy of `strings()` free to disagree with this one. `key` is the READ's identity:
           one read pushes one entry per row, so a name is not a key. */
        where.fn = c.fn.name;
        where.names = direct;
        where.key = `${where.file}:${where.line}:${where.expr}`;
        for (const n of names) via.push({ name: n, ...where });
      }
      out.push(...names);
    }
    return out.length ? out : null;
  };
  /* One writer of `constructs`, so the provenance cannot be recorded at one site and forgotten at the other. */
  const noteConstructs = (got, file, line, form) => {
    for (const n of got.names) constructs.add(n);
    if (!got.via) { for (const n of got.names) constructsDirect.add(n); return; }
    for (const v of got.via) {
      if (!constructsForwarded.has(v.name))
        constructsForwarded.set(v.name, { mint: { file, line, form }, read: v });
      /* Every `via` entry comes from the branch above, which sets all three — so a missing key would mean that
         branch had stopped being the only writer, and merging two reads under `undefined` is exactly the
         silent wrong answer this whole file refuses. */
      if (v.key === undefined)
        throw new Error(`[idl-audit] a forwarded constructing mint recorded ${v.name} with no read identity — ` +
                        `throughCallers is meant to be the only writer of a via entry`);
      if (!forwardedReads.has(v.key)) forwardedReads.set(v.key, v);
      let ks = forwardedOf.get(v.name);
      if (!ks) forwardedOf.set(v.name, ks = new Set());
      ks.add(v.key);
    }
  };

  /* The one reader both constructing-mint sites use, so the two cannot disagree about what a name is. */
  const mintNames = (path, f, expr) => {
    const direct = env.resolver.for(path, f ? f.name : null).strings(expr, localsFor(f));
    if (direct) return { names: direct, via: null };
    const via = [];
    const names = throughCallers(f, expr, new Set(), via);
    return names ? { names, via } : null;
  };

  for (const path of paths) {
    const src = env.sources.get(path);
    if (!src) { unresolved.push({ file: path, line: 0, form: "(file)", expr: "not found" }); continue; }
    const { orig, masked } = src;
    const fns = env.fnsOf.get(path);
    const fnAt = (off) => fns.find((f) => off >= f.start && off < f.end);
    /* A NAME THIS FUNCTION WAS GIVEN, however many hops it took to reach the install. The forwarding line of a
       shared installer resolves to nothing by construction — the name is the CALLER's, and every caller is
       audited — but only `nav_env`-shaped helpers spell the parameter AT the install. `idl_install_accessor_step`
       writes `a = JS_NewAtom(ctx, name); JS_DefinePropertyGetSet(ctx, target, a, …)`, and a rule that read only
       the identifier at the site reported three of this engine's OWN install helpers as unresolvable constructs
       — the forwarding lines of the very forms the audit is built out of. Literals are blanked first, so a
       member whose name happens to spell a parameter is not mistaken for one. */
    const fromParam = (f, expr, depth = 0) => {
      if (!f || depth > 4) return false;
      const locals = localsFor(f) || new Map();
      for (const m of blankLiterals(String(expr)).matchAll(/[A-Za-z_]\w*/g)) {
        if (f.params.includes(m[0])) return true;
        if (locals.has(m[0]) && locals.get(m[0]).some((rhs) => fromParam(f, rhs, depth + 1))) return true;
      }
      return false;
    };
    /* Every name is resolved in the SCOPE the construct stands in — the enclosing function's tables, then the
       file's, then a header's. */
    const scoped = (f) => env.resolver.for(path, f ? f.name : null);

    const report = (off, form, expr) =>
      unresolved.push({ file: path, line: lineOf(orig, off), form, expr: expr.trim().replace(/\s+/g, " ") });

    const emitWith = (names, stub, a, off, form, where, kind) => {
      const at = where || { file: path, line: lineOf(orig, off) };
      /* §3.8's DEFINE, carried on the record rather than re-derived by the caller — the mark is a property of
         the FORM, and reading it off `env.forms` here is the same lookup the derivation already made, so the
         caller cannot hold a second list of which helpers reach the door. A form this map has never heard of
         (an entry macro, a synthetic label) is not one. */
      const globalRef = !!(env.forms.get(form) || {}).globalRef;
      const lenientSetter = !!(env.forms.get(form) || {}).lenientSetter;
      for (const name of names)
        records.push({ name, stubbed: !!stub, file: at.file, line: at.line, form,
                       ifaces: a.ifaces, candidates: a.candidates, why: a.why,
                       nonInterface: a.nonInterface || null, kind: kind || null, globalRef, lenientSetter });
    };
    const emit = (names, stub, f, targetExpr, off, form, kind) =>
      emitWith(names, stub, interfacesOf(path, f, targetExpr, off), off, form, null, kind);

    /* The member names one DECLARATION of a two-halved registry carries — a table of rows whose `field` column
       is the member's IDL name, reached either directly or (the byte readers) through the interface record that
       names the table. */
    const membersOfDeclare = (R, form, expr) => {
      let refs = R.tableRefs(expr);
      if (refs && form.via) {
        const inner = [];
        for (const ref of refs) {
          const cells = R.column(ref, form.via);
          const got = cells && cells.map((c) => R.tableRefs(c));
          if (!got || got.some((g) => !g)) return null;
          for (const g of got) inner.push(...g);
        }
        refs = inner;
      }
      if (!refs) return null;
      const names = [];
      for (const ref of refs) {
        const cells = R.column(ref, form.field);
        if (!cells) return null;
        for (const c of cells) {
          const v = R.strings(c, null);
          if (!v) return null;
          names.push(...v);
        }
      }
      return names;
    };

    /* 0. THE INSTALL-COVERAGE DECLARATIONS this file makes, read BEFORE the installs they answer — see
       COVERS_FORM. Each is matched below by an install site in the same function, and one that matches nothing
       is reported at the end of this file's scan: a declaration is only worth reading because the thing it
       describes can contradict it, so one describing no install is a claim nothing tests. */
    const covers = [];
    for (const site of callSites(masked, COVERS_FORM.fn)) {
      const f = fnAt(site.at);
      if (!f) continue;                       /* a site outside every body is the form's own declaration */
      const R = scoped(f);
      const colExpr = String(site.args[COVERS_FORM.column] || "");
      const col = colExpr.match(NAME_COLUMN_RE);
      const why = R.strings(site.args[COVERS_FORM.why] || "", null);
      const rec = { fn: f.name, at: site.at, target: stripCast(site.args[COVERS_FORM.target] || ""),
                    table: col ? col[1] : null, field: col ? col[2] : null, names: null, bad: null,
                    used: false };
      if (!col)
        rec.bad = `the covered column \`${colExpr.trim().replace(/\s+/g, " ")}\` is not ` +
                  `IDL_NAME_COLUMN(table, field), so which names this declares covered is unknown`;
      else if (!(rec.names = columnStrings(R, col[1], col[2])))
        rec.bad = `the covered column \`${col[1]}[].${col[2]}\` could not be read as a list of member names`;
      else if (!why || why.length !== 1)
        rec.bad = `the coverage declaration for \`${col[1]}[].${col[2]}\` states no readable reason — the ` +
                  `reason is the sentence saying why the loop's row filter cannot remove a NAME`;
      if (rec.bad) rec.names = null;
      covers.push(rec);
    }

    /* 0c. THE CONSTRUCTOR-AXIS PARTITIONS this file declares — see CONSTRUCTS_COLUMN_FORM. Read here, where the
       declaration's own scope resolves its two tables, and ANSWERED after the whole walk, where the forwarded
       reads it is about have all been recorded. */
    for (const site of callSites(masked, CONSTRUCTS_COLUMN_FORM.fn)) {
      const f = fnAt(site.at);
      if (!f) continue;                       /* a site outside every body is the form's own declaration */
      const R = scoped(f);
      const colExpr = String(site.args[CONSTRUCTS_COLUMN_FORM.column] || "");
      const col = colExpr.match(NAME_COLUMN_RE);
      const refExpr = String(site.args[CONSTRUCTS_COLUMN_FORM.refuses] || "").trim().replace(/\s+/g, " ");
      const why = R.strings(site.args[CONSTRUCTS_COLUMN_FORM.why] || "", null);
      const rec = { file: path, fn: f.name, line: lineOf(orig, site.at),
                    target: stripCast(site.args[CONSTRUCTS_COLUMN_FORM.target] || ""),
                    table: col ? col[1] : null, field: col ? col[2] : null,
                    names: null, refuses: [], bad: null, used: false };
      if (!col) {
        rec.bad = `the constructing column \`${colExpr.trim().replace(/\s+/g, " ")}\` is not ` +
                  `IDL_NAME_COLUMN(table, field), so which names this declares reach §3.7.1's mint is unknown`;
      } else if (!(rec.names = columnStrings(R, col[1], col[2]))) {
        rec.bad = `the constructing column \`${col[1]}[].${col[2]}\` could not be read as a list of names`;
      } else {
        const refuses = NO_REFUSALS_RE.test(refExpr) ? [] : columnStrings(R, refExpr, null);
        if (!refuses)
          rec.bad = `the refusal list \`${refExpr}\` could not be read as a list of names, so which cells of ` +
                    `\`${col[1]}[].${col[2]}\` carry §3.7.1's throw instead of construct steps is unknown`;
        else if (!why || why.length !== 1)
          rec.bad = `the constructor-axis declaration for \`${col[1]}[].${col[2]}\` states no readable reason ` +
                    `— the reason is the sentence saying why the loop's row filter cannot move a name across ` +
                    `§3.7.1's partition`;
        else rec.refuses = refuses;
      }
      if (rec.bad) { rec.names = null; rec.refuses = []; }
      constructsColumns.push(rec);
    }

    /* 1. the call forms */
    for (const [callee, form] of forms) {
      for (const site of callSites(masked, callee)) {
        const f = fnAt(site.at);
        /* A site outside every function body is a DECLARATION of the form, not a use of it. */
        if (!f) continue;
        /* A site inside the shared install helper that this form was DERIVED from is the forwarding itself —
           its name is the caller's, and every caller is audited. Reporting it would name the one line that
           cannot resolve by construction, and hide the call sites that can. */
        const pos = form.name === undefined ? form.tableArg : form.name;
        if (forms.has(f.name) && fromParam(f, site.args[pos] || "")) continue;
        if (TABLE_FORMS.some((t) => t.install === f.name)) continue;
        /* The same rule for a GENERATED registry's installer: the names it writes are the registry's, read in
           section 5 from the array the C reads, so the install line inside it names nothing on its own. */
        if (GENERATED_FORMS.some((g) => g.fn === f.name)) continue;
        const target = stripCast(site.args[form.target] || "");
        /* A DERIVED WRAPPER MAY INSTALL ON AN OBJECT OF ITS OWN — see `targetAt`'s block in loadEnvironment.
           Where it does, no argument here names the target and the question belongs in the wrapper's scope. */
        const a = form.targetAt ? wrapperTarget(form.targetAt) : interfacesOf(path, f, target, site.at);
        const targetShown = form.targetAt ? form.targetAt.expr : target;
        if (form.ambiguous && !a.ifaces.length && !a.candidates.length) {
          /* AN OBJECT NO INTERFACE DECLARATION REACHES — see the header. §3.7.3's tag, §3.7.1's interface
             object, the per-realm class-prototype slot and [Global] are how the corpus says a page can reach an
             object, and this write lands on one none of them names: a listener registration, a response
             summary, an event's internal slot bag, a per-realm record built with no prototype at all. It
             installs nothing, so it is not counted and it is not a gap.
             It is recorded by NAME, because this is also where the classification can be WRONG in the other
             direction — a real IDL member written as a plain own property of an instance, which `document.title`
             is — and the caller prints it whenever the name is a member the interface being audited is
             otherwise missing. Neither answer is silent. */
          const names = scoped(f).strings(site.args[pos] || "", localsFor(f));
          for (const n of names || [])
            offInstaller.push({ name: n, file: path, line: lineOf(orig, site.at), target: targetShown,
                                form: callee, why: a.why });
          continue;
        }
        if (site.args[pos] === undefined) { report(site.at, callee, "(no argument)"); continue; }
        const noop = form.fn !== undefined && /\bjs_noop\b/.test(site.args[form.fn] || "");
        const R = scoped(f);
        let names;
        if (form.name !== undefined) {
          names = R.strings(site.args[pos], localsFor(f));
        } else {
          const refs = R.tableRefs(site.args[pos]);
          names = refs ? [] : null;
          for (const ref of refs || []) {
            const cells = R.column(ref, form.field);
            if (!cells) { names = null; break; }
            for (const c of cells) {
              const v = R.strings(c, null);
              if (!v) { names = null; break; }
              names.push(...v);
            }
            if (!names) break;
          }
        }
        if (!names) { report(site.at, callee, site.args[pos]); continue; }
        /* THE COVERAGE DECLARATION THAT ANSWERS THIS SITE, matched by the site's OWN arguments: the same
           function, the same object, and a column resolving to the same names in the same order — which is the
           same column, read the same way. Marked used HERE rather than in the refusal branch below, because a
           declaration over a loop that needs no refusal is still a true assertion the engine makes per realm. */
        const cover = covers.find((c) => !c.bad && c.fn === f.name && c.target === target &&
                                         c.names.length === names.length &&
                                         c.names.every((n, k) => n === names[k]));
        if (cover) cover.used = true;
        /* A SHARED INSTALLER THAT SELECTS A SUBSET OF ITS NAMES BY A CALLER'S ARGUMENT installs a DIFFERENT set
           per call, and reading it as one set is the audit's only remaining false COMPLETE — the error it
           cannot catch from the other side, because the member it hides never prints as anything.
           `event_target_install_handlers(ctx, target, EH_XHR)` is the case: it walks HTML §8.1.7.2's ninety
           event handler IDL attributes and installs the rows whose MIXIN bit the caller asked for, and this
           credited all ninety to every prototype any caller ever handed it. XMLHttpRequestEventTarget declares
           seven of those names, Window declares eighty-odd, MessagePort two — so the mask is the whole
           difference between installed and credited wherever two callers' interfaces share a name.
           It is resolved PER CALL SITE, where both facts are: the caller supplies the selector AND the target,
           so the subset and the interface it lands on come from the same line. The name column and the
           selector column are two columns of ONE list (`EH_NAME[i]` and `EH_MASK[i]` are both `EVENT_HANDLERS`
           expanded), which is why they can be read positionally — and that is CHECKED rather than assumed: a
           length disagreement refuses the whole installer.
           A SELECTOR THIS CANNOT EVALUATE IS A REFUSAL, never a fallback to the union. It is named with its
           file and line in its own failing category, because a subset the audit cannot compute is a member
           list it does not know — and the one thing it must never do here is answer anyway. */
        const tgtIdx = f.params.indexOf(target);
        if (names.length > 1 && tgtIdx >= 0 && /\bcontinue\s*;/.test(f.body)) {
          /* THE ENGINE HAS DECLARED WHAT THIS LOOP LEAVES ON THE TARGET, and asserts it per realm against the
             object itself — so the filter's shape is not a thing this has to read, and a filter that removes a
             name fires there instead of being credited here. The whole column is the member list. */
          if (cover) { emitWith(names, noop, a, site.at, callee, null, form.kind); continue; }
          const sel = selectorOf(f, R);
          const line = lineOf(orig, site.at);
          if (sel.why) { unselected.push({ file: path, line, fn: f.name, why: sel.why }); continue; }
          if (sel.cells.length !== names.length) {
            unselected.push({ file: path, line, fn: f.name,
                              why: `the selector column \`${sel.table}\` has ${sel.cells.length} rows and the ` +
                                   `name column has ${names.length} — they are not two columns of one list` });
            continue;
          }
          for (const c of callersOf(f.name)) {
            const off = c.fn.start + c.site.at;
            const cline = lineOf(env.sources.get(c.path).orig, off);
            const arg = c.site.args[sel.at];
            const mv = arg === undefined ? null : evalInt(arg, env.ints, env.macros);
            if (mv === null) {
              unselected.push({ file: c.path, line: cline, fn: f.name,
                                why: `the selector argument \`${String(arg).trim()}\` is not a constant this ` +
                                     `can evaluate, so which of ${names.length} names this call installs is unknown` });
              continue;
            }
            const chosen = [], bad = [];
            names.forEach((n, k) => {
              const bits = evalInt(sel.cells[k], env.ints, env.macros);
              if (bits === null) bad.push(n);
              else if (bits & mv) chosen.push(n);
            });
            if (bad.length) {
              unselected.push({ file: path, line, fn: f.name,
                                why: `${bad.length} row(s) of \`${sel.table}\` hold a selector this cannot ` +
                                     `evaluate — ${bad.slice(0, 4).join(", ")}` });
              continue;
            }
            emitWith(chosen, noop, interfacesOf(c.path, c.fn, stripCast(c.site.args[tgtIdx] || ""), off),
                     off, callee, { file: c.path, line: cline }, form.kind);
          }
          continue;
        }
        emitWith(names, noop, a, site.at, callee, null, form.kind);
      }
    }

    /* 1b. Which interfaces this file makes constructible — see CONSTRUCTING_FORMS. The identifier is the
       argument, so a table-driven install (`idl_step_constructor(ctx, NAMES[i], …)`) resolves through the same
       reader every other name here goes through, and one it CANNOT read is reported rather than dropped: an
       unread constructor mint would read as an interface the engine refuses to construct, which is the false
       direction — it would make a dictionary that IS reachable report as unreachable. The definition's own
       header sits in no function body and so is never a call site. */
    for (const CONSTRUCTING_FORM of CONSTRUCTING_FORMS)
    for (const site of callSites(masked, CONSTRUCTING_FORM.fn)) {
      const f = fnAt(site.at);
      if (!f) continue;
      const got = mintNames(path, f, site.args[CONSTRUCTING_FORM.iface] || "");
      if (!got) {
        report(site.at, CONSTRUCTING_FORM.fn, site.args[CONSTRUCTING_FORM.iface] || "");
        constructsUnread.push({ file: path, line: lineOf(orig, site.at), form: CONSTRUCTING_FORM.fn,
                                expr: String(site.args[CONSTRUCTING_FORM.iface] || "").trim() });
        continue;
      }
      noteConstructs(got, path, lineOf(orig, site.at), CONSTRUCTING_FORM.fn);
    }

    /* 1c. THE SAME QUESTION ASKED OF THE MINT ITSELF — see MINT_FORM. `idl_step_constructor` is one way this
       engine gives an interface object [[Construct]] and 1b read it as the only one; a component that mints
       its own (`JS_NewCFunction2(ctx, js_range_ctor, "Range", 0, JS_CFUNC_constructor, 0)`) constructs just as
       well. Classified by the CALLBACK's body rather than by its name, and only a CONSTRUCTING mint has its
       identifier read — the two shared refusing helpers mint under a `name` parameter, which is unreadable
       here and is also nothing to say. */
    for (const site of callSites(masked, MINT_FORM.fn)) {
      const f = fnAt(site.at);
      if (!f) continue;
      const cproto = stripCast(site.args[MINT_FORM.cproto] || "").trim();
      if (!CTOR_PROTOS.has(cproto)) continue;
      /* THE CALLBACK SLOT IS THE ONE PLACE A POINTER CAST IS UNAMBIGUOUS, so it is stripped HERE and not in the
         shared stripCast, whose own header records why it cannot be widened: `(f)(x)` is a CALL and no lexical
         rule tells a type name from a value name. It does not apply at this argument. `JS_NewCFunction2`
         declares its second parameter `JSCFunction *`, so a parenthesised text ending in `*` there is a type
         and can be nothing else — and three of the seven mints spell it that way, `(JSCFunction *)js_range_ctor`
         among them, so a reader that skipped them reported Range, DocumentFragment and CustomElementRegistry
         as refusals while they construct. */
      const cb = stripCast(site.args[MINT_FORM.cb] || "").replace(/^\(\s*[A-Za-z_][\w \t]*\*\s*\)\s*/, "").trim();
      /* A STEP CTOR CARRIES NO CALLBACK — its behaviour is the stepid beside it, so there is no body to read
         and no refusal to find: JS_CFUNC_step_ctor IS the construct steps. Every other cproto runs `cb`. */
      if (cproto !== "JS_CFUNC_step_ctor") {
        const body = (fns.find((g) => g.name === cb) || {}).body;
        /* A callback this file does not define is one whose body cannot be classified. Reported, never
           assumed: guessing "constructs" credits an interface that throws, guessing "refuses" sends someone
           to build what is there, and both are the false bill this file exists to refuse. */
        if (body === undefined) {
          /* UNCLASSIFIABLE IS UNREAD FOR THIS AXIS TOO. The mint has a constructing cproto, so it either
             constructs or is §3.7.1's refusal, and a body this file cannot see decides neither — which is the
             same false-ABSENT exposure as an unreadable identifier, one question earlier. */
          report(site.at, MINT_FORM.fn, `${cb} is not a function this file defines`);
          constructsUnread.push({ file: path, line: lineOf(orig, site.at), form: MINT_FORM.fn,
                                  expr: `${cb} is not a function this file defines` });
          continue;
        }
        if (REFUSING_BODY.test(body)) continue;
      }
      const got = mintNames(path, f, site.args[MINT_FORM.iface] || "");
      if (!got) {
        report(site.at, MINT_FORM.fn, site.args[MINT_FORM.iface] || "");
        constructsUnread.push({ file: path, line: lineOf(orig, site.at), form: MINT_FORM.fn,
                                expr: String(site.args[MINT_FORM.iface] || "").trim() });
        continue;
      }
      noteConstructs(got, path, lineOf(orig, site.at), MINT_FORM.fn);
    }

    /* 2. the JSCFunctionListEntry tables, read only where one is installed */
    for (const form of ["idl_install_members", "JS_SetPropertyFunctionList"]) for (const site of callSites(masked, form)) {
      const f = fnAt(site.at);
      if (!f) continue;
      const R = scoped(f);
      const tableExpr = stripCast(site.args[2] || "");
      const t = /^[A-Za-z_]\w*$/.test(tableExpr) ? R.rows(tableExpr) : null;
      if (!t) { report(site.at, form, tableExpr); continue; }
      for (const row of t.rows) {
        ENTRY_RE.lastIndex = 0;
        const m = ENTRY_RE.exec(row);
        if (!m) { report(site.at, `${form}/${tableExpr}`, row); continue; }
        const open = row.indexOf("(", m.index);
        const end = matchAt(row, open);
        const args = splitTop(row.slice(open + 1, end - 1));
        const names = R.strings(args[0] || "", null);
        if (!names) { report(site.at, `${m[1]} in ${tableExpr}`, args[0] || ""); continue; }
        const noop = /\bjs_noop\b/.test(row);
        emit(names, noop, f, stripCast(site.args[1] || ""), site.at, `${form}/${tableExpr}`,
             ENTRY_KIND(m[1]));
      }
    }

    /* 3. THE TWO-HALVED REGISTRIES: reflections and byte readers. The DECLARE half carries the names and no
       object; the INSTALL half carries the object and a handle. So the interface comes from joining the halves,
       two ways, in this order:
         (a) THE TABLE'S OWN ROW. A declare handed `TBL[i].field`, where TBL is a table whose interface column
             is what a component tags its prototypes out of, declares one member table PER ROW — so row r's
             members are row r's interface, and the element interfaces get exactly their own instead of all of
             them getting all of them.
         (a′) THE SAME ROW, REACHED THROUGH A JOIN. Where the member tables are a table of their OWN, joined
             onto the interface rows once per agent (`g_iface_refl[i] = IFACE_REFL[j].refl` under
             `strcmp(IFACE_REFL[j].iface, HTML_IFACE[i].iface) == 0`), the declare is handed `g_iface_refl[i]` —
             a column the C COMPUTES rather than writes, which is a plain subscript with no field and so names
             no table at all. loadEnvironment reads the JOIN and answers with the joined table's own rows, which
             is (a)'s question asked of the table that really holds the pairs. Read as an ordinary subscript
             instead, the argument resolves to nothing and the ENTIRE per-interface reflection surface is
             UNRESOLVED — neither counted nor missed — so every one of those interfaces reports the members it
             installs as ABSENT, which is this file's own false direction arriving through a refactor of the C
             rather than through a rule.
         (b) THE HANDLE. `g_html_refl_base = element_declare_reflections(ctx, R_HTML, …)` and
             `element_install_reflections(ctx, html_p, g_html_refl_base, …)` are the same registration named by
             the same identifier, so the declaration's members belong to the object the install names. Where
             the handle is not an identifier (body.c keeps it in a per-interface record) a file with exactly
             ONE declaration of that registry has only one thing its installs can be installing.
       Anything left is UNATTRIBUTED, named, and not credited to the file. */
    for (const form of TABLE_FORMS) {
      const declares = callSites(masked, form.declare).filter((s) => fnAt(s.at));
      const installs = callSites(masked, form.install).filter((s) => fnAt(s.at));
      for (const site of declares) {
        const f = fnAt(site.at);
        const R = scoped(f);
        const arg = site.args[form.arg] || "";
        /* (a) the argument IS a cell of a table whose rows are interfaces, or (a′) a cell of a column the C
           JOINED out of one. Both answer with the same three things — the member table per row, the interface
           per row, and the interfaces some row of the joined-against table actually WEARS (nothing to check on
           the direct form, where the row IS the wearer). */
        const col = stripCast(arg).match(COLUMN_REF_RE);
        const sub = stripCast(arg).match(/^([A-Za-z_]\w*)\s*\[[^\]]*\]$/);
        const joined = sub ? env.joinedColumns.get(`${path}\u0000${sub[1]}`) : null;
        const perRow = col && env.interfaceTables.get(col[1])
          ? { table: col[1], field: col[2], iface: env.interfaceTables.get(col[1]), against: null }
          : joined
            ? { table: joined.table, field: joined.field, iface: joined.key, against: joined.against }
            : null;
        if (perRow) {
          const tables = R.column(perRow.table, perRow.field), ifaces = R.column(perRow.table, perRow.iface);
          if (!tables || !ifaces || tables.length !== ifaces.length) { report(site.at, form.declare, arg); continue; }
          let worn = null;
          if (perRow.against) {
            const cells = R.column(perRow.against.table, perRow.against.field);
            if (!cells) { report(site.at, form.declare, `${perRow.against.table}.${perRow.against.field}`); continue; }
            worn = new Set();
            for (const c of cells) for (const n of R.strings(c, null) || []) worn.add(n);
          }
          for (let r = 0; r < tables.length; r++) {
            const cell = tables[r].trim();
            if (/^(NULL|0)$/.test(cell)) continue;      /* a row that declares no members */
            const names = membersOfDeclare(R, form, cell);
            const iname = R.strings(ifaces[r], null);
            if (!names || !iname) { report(site.at, `${form.declare}/${perRow.table}[${r}]`, cell); continue; }
            /* A SET DECLARED FOR AN INTERFACE THE JOIN NEVER MATCHES INSTALLS NOTHING, so crediting it is the
               false COMPLETE — the one error that never prints. The C DCHECKs the same thing at the join; this
               is that claim checked from the corpus side, and the two cannot drift while both stand. */
            const unworn = worn ? iname.filter((n) => !worn.has(n)) : [];
            if (unworn.length) {
              report(site.at, `${form.declare}/${perRow.table}[${r}]`,
                     `declares members for ${unworn.join(", ")}, which no \`${perRow.against.table}\` row wears`);
              continue;
            }
            emitWith(names, false, { ifaces: iname, candidates: [], why: null }, site.at, form.declare, null,
                     form.kind);
          }
          continue;
        }
        const names = membersOfDeclare(R, form, arg);
        if (!names) { report(site.at, form.declare, arg); continue; }
        /* the handle this declaration was stored in, if it was stored in a name at all */
        const stmt = masked.slice(Math.max(0, site.at - 200), site.at);
        const lhs = (stmt.match(/([A-Za-z_]\w*)\s*=\s*$/) || [])[1];
        let chosen = lhs ? installs.filter((s) => stripCast(s.args[form.handle] || "") === lhs) : [];
        if (!chosen.length && declares.length === 1) chosen = installs;
        const parts = chosen.map((s) => interfacesOf(path, fnAt(s.at), stripCast(s.args[form.target] || ""), s.at));
        const a = parts.length
          ? { ifaces: [...new Set(parts.flatMap((p) => p.ifaces))],
              candidates: [...new Set(parts.flatMap((p) => p.candidates))],
              why: parts.some((p) => !p.why) ? null : parts[0].why }
          : { ifaces: [], candidates: [],
              why: `nothing in this file installs the ${form.declare} registration` +
                   (lhs ? ` held in \`${lhs}\`` : " (it is not held in a named handle)") };
        emitWith(names, false, a, site.at, form.declare, null, form.kind);
      }
    }

    /* 4. the conditional members this user agent must NOT have */
    for (const site of callSites(masked, EXCLUDED_FORM.fn)) {
      const f = fnAt(site.at);
      if (!f) continue;
      const R = scoped(f);
      const iface = R.strings(site.args[EXCLUDED_FORM.iface] || "", null);
      const names = R.tableRefs(site.args[EXCLUDED_FORM.table] || "");
      const why = R.strings(site.args[EXCLUDED_FORM.why] || "", null);
      if (!iface || iface.length !== 1 || !names || !why) {
        report(site.at, EXCLUDED_FORM.fn, site.args[EXCLUDED_FORM.table] || "");
        continue;
      }
      for (const ref of names) {
        const cells = R.column(ref, null);
        if (!cells) { report(site.at, `${EXCLUDED_FORM.fn}/${ref}`, "(not a name table)"); continue; }
        for (const c of cells) {
          const one = R.strings(c, null);
          if (!one) { report(site.at, `${EXCLUDED_FORM.fn}/${ref}`, c); continue; }
          for (const n of one)
            excluded.push({ iface: iface[0], name: n, why: why[0], file: path, line: lineOf(orig, site.at) });
        }
      }
    }

    /* 5. THE GENERATED REGISTRIES — see GENERATED_FORMS. The member list is computed from the array the C
       reads; what is read HERE is the call, so the target is the caller's object like every other install. */
    for (const form of GENERATED_FORMS) {
      for (const site of callSites(masked, form.fn)) {
        const f = fnAt(site.at);
        if (!f) continue;
        called.add(form.fn);
        const reg = cssProperties();
        if (!reg.rows) { report(site.at, form.fn, reg.why); continue; }
        const why = generatedRefusal(form, env);
        if (why) { report(site.at, form.fn, why); continue; }
        const names = reg.rows.filter((r) => form.applies(r.name)).map((r) => form.name(r.name));
        emit(names, false, f, stripCast(site.args[form.target] || ""), site.at, form.fn, form.kind);
      }
    }

    /* 6. A COVERAGE DECLARATION NO INSTALL IN ITS FUNCTION ANSWERS TO. The engine's own per-realm assert checks
       the declaration against the OBJECT; this is the half that checks it against the CORPUS, and it is the
       same pair the exclusion gets. A declaration whose column no install takes its names from, whose target no
       install writes on, or whose own arguments could not be read, describes a loop that is not there — so it
       credits a member list nothing produced, which is exactly the false COMPLETE the refusal it removes exists
       to prevent. It is named in the refusal's own category, never dropped. */
    for (const c of covers) {
      if (c.used) continue;
      unselected.push({ file: path, line: lineOf(orig, c.at), fn: c.fn,
                        why: c.bad || `declares \`${c.table}[].${c.field}\` covered on \`${c.target}\`, and no ` +
                             `install in this function takes its member name from that column and writes on ` +
                             `that object — a coverage declaration is checked by the install it answers, so ` +
                             `one that answers nothing is a claim nothing tests` });
    }
  }
  /* THE CONSTRUCTOR-AXIS PARTITIONS, ANSWERED — see CONSTRUCTS_COLUMN_FORM for why this is here and not in the
     file loop. A declaration is matched to a READ and marked used by that read rather than by a name, so a
     column whose every name some other component also mints directly still answers its own declaration. */
  const declOf = new Map();
  for (const [key, r] of forwardedReads) {
    const ds = constructsColumns.filter((c) => !c.bad && c.file === r.file && c.fn === r.fn &&
                                               c.names.length === r.names.length &&
                                               c.names.every((n, k) => n === r.names[k]));
    for (const d of ds) d.used = true;         /* answered, so none of them is a claim nothing tests */
    if (ds.length === 1) { declOf.set(key, ds[0]); continue; }
    /* TWO PARTITIONS OVER ONE READ ARE A DISAGREEMENT AND NOT A CHOICE. They can name different refusals, and
       picking one is this reader arbitrating between two things the engine said — so it abstains, which leaves
       the names exactly as unproven as they were before either declaration existed, and says so. */
    if (ds.length > 1)
      unselected.push({ file: r.file, line: r.line, fn: r.fn,
                        why: `${ds.length} constructor-axis declarations in this function state a partition ` +
                             `over the column \`${r.expr}\` this read hands a constructing mint — they can ` +
                             `name different refusals, so which of its names reach §3.7.1's mint is what the ` +
                             `engine says twice and this cannot arbitrate` });
  }
  for (const [name, keys] of forwardedOf) {
    /* A name some mint spells as a LITERAL is already proven by that mint, and no partition over a column it
       also happens to sit in can unsay it. */
    if (constructsDirect.has(name)) continue;
    let proven = false, refusedByAll = keys.size > 0;
    for (const key of keys) {
      const d = declOf.get(key);
      if (!d) { refusedByAll = false; continue; }
      if (d.refuses.includes(name)) continue;
      proven = true;
      refusedByAll = false;
    }
    /* THE MINT DOES NOT REACH THIS CELL. The forwarded read that put the name in `constructs` is known wrong
       for it, so the name comes back OUT — leaving it there and only clearing its unproven mark is the false
       accusation the form's banner names, and it is a charge against an engine that is already right. */
    if (refusedByAll) { constructs.delete(name); constructsForwarded.delete(name); }
    /* THE MINT REACHES IT AND THE ENGINE SAYS SO. The name is now evidence about the engine exactly as a
       literal beside the mint is, so nothing downstream has anything left to hold back. */
    else if (proven) constructsForwarded.delete(name);
  }
  /* THE OTHER SIDE OF THE PAIR. A partition declaration no minting read answers to is stated over a loop that
     is not there, so it is a claim nothing tests — the same failure the unanswered coverage declaration is, and
     it is named in the same category for that reason.
     WITH A MINT THIS SCAN COULD NOT READ THERE IS NOTHING TO CONCLUDE: `constructsUnread` makes the whole
     constructor axis abstain, and an unread mint is exactly a read that would have answered this declaration —
     so naming it stale then reports the scan's own stopping point as the engine's error. A declaration whose
     OWN arguments could not be read is a different fact and is named either way. */
  for (const d of constructsColumns) {
    if (d.used || (!d.bad && constructsUnread.length)) continue;
    unselected.push({ file: d.file, line: d.line, fn: d.fn,
                      why: d.bad || `declares \`${d.table}[].${d.field}\` minted through Web IDL §3.7.1's ` +
                           `construct steps on \`${d.target}\`, and no constructing mint in this corpus is ` +
                           `handed that column by this function — a partition declaration is checked by the ` +
                           `mint it answers, so one that answers nothing is a claim nothing tests` });
  }
  /* A DECLARED INSTALLER NOTHING CALLS. The three §6.6.1 partial interfaces are three contracts that can go
     absent one at a time, and an installer with no call site installs nothing — so crediting its hundred names
     would be a false COMPLETE with the auditor's own name on it, and saying nothing at all would be this
     file's other failure, a member it can neither count nor miss. It is named, with the component the
     declaration says it lives in, in the category the audit reports about ITSELF. */
  for (const form of GENERATED_FORMS) {
    if (called.has(form.fn)) continue;
    /* named against the COMPONENT the declaration says it lives in, resolved in the corpus so the refusal
       lands on that interface's row rather than in the "no row names this file" tail — and so a declaration
       naming a component that does not exist says so instead of going quiet */
    const where = paths.find((p) => p.endsWith(form.in));
    unresolved.push({ file: where || form.in, line: 0, form: form.fn,
                      expr: where ? `${form.partial} has no installer this corpus calls`
                                  : `${form.partial}'s installer is declared to live in \`${form.in}\`, and ` +
                                    `this corpus has no such file` });
  }
  return { records, unresolved, offInstaller, excluded, unselected, constructs, constructsUnread,
           constructsDirect, constructsForwarded };
}
