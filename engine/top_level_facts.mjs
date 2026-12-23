/* HTML §7.5.1 "Shared document creation infrastructure"'s REMAINING FACTS, FOR A DOCUMENT THAT IS ITS
 * OWN TOP-LEVEL TRAVERSABLE — stated ONCE, for every host this engine is driven through.
 *
 * Four of `qjs_init`'s facts are per-run (the bytes, the address, the document's name, the response's header
 * block). The others are the same answers for every document nothing embeds, so they are stated here once and
 * rendered twice, named for the wasm entry (`topLevelFacts`) and ordered for the native `--abi` channel
 * (`topLevelFactFields`, `documentRecord`), so every host seats the same document from one statement.
 *
 * What each of them is, and why every one is a positive statement rather than a blank:
 *   · §8.1.3.1 "Environments"' TOP-LEVEL CREATION URL is this document's own address. §8.1.3.5 reads it to
 *     decide whether the document is a SECURE CONTEXT, and Web IDL §3.3.13's members exist in that realm or do
 *     not by that answer, so a wrong one is a different set of globals.
 *   · §7.1.7 "Policy containers"' inherited container is EMPTY IN BOTH HALVES — §7.1.7 clones a CREATOR's and
 *     a top-level traversable has none. Two halves because CSP §2.2 "Policies" makes a CSP list "a struct
 *     consisting of policies (a list of policies) and a self-origin" and §2.2.2 "Parse response's Content
 *     Security Policies" states the second from OUTSIDE the policy bytes, so it cannot be recovered from them.
 *   · §7.1.4 "Cross-origin embedder policies"' item of that same container has NO empty spelling: §7.1.7 gives
 *     every container one, so a container with no creator states that section's own initial value. The two
 *     values are §7.1.4's token strings, and main.c refuses one naming none of the three rather than reading
 *     it as a default.
 *   · §7.1.7's referrer policy item of that container likewise states its initial value, Referrer Policy §3
 *     "Referrer Policies"' default referrer policy, because the empty string is a policy value of its own.
 *   · §7.3.1.3 "Child navigables" defines "is a child navigable" as "its parent is non-null", so `u` —
 *     core/frame/remote_object.h's undefined — is the positive statement that this navigable has none.
 *   · Permissions Policy §9.5 "Create a Permissions Policy for a navigable" is given "null or an element
 *     (container) and an origin"; `null` is that grammar's word for the first, and nothing embeds this. It is
 *     a SEPARATE statement from the parent above it for the reason §7.3.1.3 defines the two links separately:
 *     a parent is a navigable and a container is the ELEMENT that presents it.
 *   · HTML §3.1.3 "Ancestor origins"' INTERNAL ANCESTOR ORIGIN OBJECTS LIST is `none` by the same sentence
 *     read one algorithm along — a THIRD statement about the same navigable and not a derivation of the two
 *     above it. An EMPTY FIELD is a different claim: it is the positive assertion that the Document is at the
 *     top of its own tree, which is what a host that stopped writing the field would silently tell a framed
 *     document.
 *   · HTML §7.1.5 "Sandboxing"'s CREATION SANDBOXING FLAG SET is EMPTY by that sentence read one algorithm
 *     further: the section fills a top-level browsing context's set from its POPUP sandboxing flag set, which
 *     is empty when the context is created and which only §7.3.1.7 "Navigable target names"'s rules for
 *     choosing a navigable ever populate — and nothing chose this one. `none` is that grammar's word for the
 *     empty set, stated rather than left blank because a navigable either carries flags or carries none and
 *     both are facts a host states.
 *
 * The order is walked off `qjs_init`'s declaration in engine/host/qjs_abi.h (renderer_abi.mjs's ABI_PARAMS),
 * from `topLevelUrl` onward, and is not written down here: the native channel's record is tab-joined in that
 * order, and a parameter inserted among them moves both renderings together.
 *
 * Named residual. Not covered: `engine/route.mjs` states the same facts as parameter defaults on `makeEngine`,
 * because it provisions child documents with a creator's real values. Next diff: `makeEngine` takes them as one
 * record defaulted from `topLevelFacts(url)`. Its absence shows as a document driven through route.mjs seated
 * under a different embedder policy or flag set than the same document through any other host. */
import { ABI_PARAMS } from './renderer_abi.mjs';

/* The parameter the facts begin at, named rather than indexed, since the set grows. */
const FIRST = 'topLevelUrl';

/* THE NAMES, IN THE DECLARATION'S ORDER. */
export const TOP_LEVEL_FACT_NAMES = (() => {
  const params = ABI_PARAMS.get('qjs_init');
  const i = params.findIndex((p) => p.name === FIRST);
  if (i < 0)
    throw new Error(`top_level_facts.mjs: engine/host/qjs_abi.h's \`qjs_init\` declares no \`${FIRST}\` ` +
                    'parameter; the facts are the tail of that declaration beginning at it.');
  return Object.freeze(params.slice(i).map((p) => p.name));
})();

/* THE ONE STATEMENT. Every value is a string and every one is the answer the paragraph above argues for; the
   per-run members are the address and HTML §7.1.5's creation sandboxing flag set, which are the caller's: a
   document a person named has the empty set (a browsing context is created with an empty popup sandboxing
   flag set), and a top-level document the trusted zone provisions keeps its navigable's, from the zone's
   document record. */
function statement(url, creationSandboxFlags) {
  return {
    topLevelUrl: url,
    inheritedCsp: '',
    inheritedCspReportOnly: '',
    inheritedCspSelfOrigin: '',
    inheritedCoep: 'unsafe-none',
    inheritedCoepEndpoint: '',
    inheritedCoepReportOnly: 'unsafe-none',
    inheritedCoepReportOnlyEndpoint: '',
    inheritedReferrerPolicy: 'strict-origin-when-cross-origin',
    parentNavigable: 'u',
    openerNavigable: 'N',   // §7.2.2.4's opener, remote_object.h's null: nothing opened a page a person named
    containerPolicy: 'null',
    ancestorOrigins: 'none',
    frameOwner: '-,-',   // HTML §15.3.2: a document nothing embeds has no container frame element
    creationSandboxFlags,
    aboutBaseUrl: '',   // HTML §7.4.5: a document created from a response has none
    referrer: '-',   // no document navigated to it (qjs_init)
  };
}

/* BOTH DIRECTIONS OF THE SKEW, REFUSED HERE — which is `abiOperands`' pair of checks, owed at this composer
   because the NATIVE rendering below never goes through that function and therefore through neither of them.
   A declared parameter this statement has no value for is a module OLDER than the interface; a key the
   interface declares no parameter of is one NEWER than it, or a misspelling. Each is silent on its own: the
   first shifts every later field of the native record one slot, and the second crosses a value to a reader
   that never looks at it. */
function checked(url, creationSandboxFlags) {
  if (typeof url !== 'string' || url === '')
    throw new Error('top_level_facts.mjs: a top-level document was composed with no ADDRESS — §8.1.3.1 gives ' +
                    'every environment a top-level creation URL, `abi_main` refuses an empty one, and every ' +
                    'relative URL the page builds resolves against it, so an absent one is a document seated ' +
                    'nowhere rather than one seated badly.');
  if (typeof creationSandboxFlags !== 'string' || creationSandboxFlags === '')
    throw new Error('top_level_facts.mjs: a top-level document was composed with no §7.1.5 creation sandboxing ' +
                    'flag set — `none` is the empty set, and an absent one is a caller that skipped the question');
  const v = statement(url, creationSandboxFlags);
  const have = Object.keys(v);
  for (const name of TOP_LEVEL_FACT_NAMES)
    if (!Object.prototype.hasOwnProperty.call(v, name))
      throw new Error(`top_level_facts.mjs states no value for \`${name}\`, which ` +
                      '`qjs_init` declares in engine/host/qjs_abi.h — this module is OLDER than the declaration, and ' +
                      'the native channel would join its record one field short: `abi_take` refuses an ABSENT ' +
                      'field and nothing refuses a short record, so every field after the gap would be read ' +
                      'one slot early and arrive looking like a value.');
  for (const name of have)
    if (!TOP_LEVEL_FACT_NAMES.includes(name))
      throw new Error(`top_level_facts.mjs states \`${name}\`, which \`qjs_init\` declares ` +
                      'no parameter of among its trailing facts — this module is NEWER than the interface, ' +
                      'or the name is misspelled, and either way the value crosses to a reader that never ' +
                      'looks at it while the parameter it was meant for goes unstated.');
  for (const name of have)
    if (typeof v[name] !== 'string')
      throw new Error(`top_level_facts.mjs states \`${name}\` as a ${typeof v[name]} — every one of these ` +
                      'facts reaches the ABI as a C string, so a non-string is a value that would arrive ' +
                      'having been stringified by whichever host happened to compose it.');
  return v;
}

/* THE WASM ENTRY'S SHAPE — keyed by the declaration's own parameter names, to be spread into an
   `abiOperands("qjs_init", …)` record beside the four per-run facts that host states itself. */
export function topLevelFacts(url, creationSandboxFlags) { return checked(url, creationSandboxFlags); }

/* THE NATIVE `--abi` CHANNEL'S SHAPE — the same facts, in the declaration's order, with that channel's own
   encoding applied.
 *
 * THE ENCODING IS A FACT OF THE CHANNEL AND NOT OF THE INTERFACE, WHICH IS WHY IT IS STATED HERE AND NOT
 * DERIVED. `test_forced.c`'s `abi_main` takes exactly two of them through `abi_bytes` — the inherited
 * CSP list's enforce and report policies — and its own comment says why: "a raw CSP header field value may contain HTAB (RFC 9110 §5.5
 * "Field Values") and this channel splits on one — every other field below is a token, an origin
 * serialization or a grammar that asserts it has no tab". The interface declares all of them `string`, so
 * nothing in the declaration distinguishes them and a walk over it could not find this. It is one sentence
 * with one reader, which is the whole point of the module.
 *
 * AND THE ASSERT IS THE CHEAP HALF: a value that is not base64 reaches the child's `abi_bytes` as a `DCHECKF`
 * naming a grammar the two ends do not share, one process away from the composer that wrote it. */
const NATIVE_BASE64 = new Set(['inheritedCsp', 'inheritedCspReportOnly']);

export function topLevelFactFields(url, creationSandboxFlags) {
  const v = checked(url, creationSandboxFlags);
  const fields = TOP_LEVEL_FACT_NAMES.map((name) =>
    NATIVE_BASE64.has(name) ? Buffer.from(v[name]).toString('base64') : v[name]);
  /* NO FIELD MAY CONTAIN THE SEPARATOR, asserted where the record is composed rather than discovered where it
     is split. `abi_take` finds the NEXT tab, so a value carrying one becomes two fields and every field after
     it is read one slot early — the identical skew the two checks above refuse for the arity, arriving through
     a VALUE instead of through a count. The fields that could legitimately carry one are the CSP list's two
     halves, and they are the ones this channel base64s. */
  for (let i = 0; i < fields.length; i++)
    if (fields[i].includes('\t') || fields[i].includes('\n'))
      throw new Error(`top_level_facts.mjs: the value for \`${TOP_LEVEL_FACT_NAMES[i]}\` carries a TAB or a ` +
                      'NEWLINE, and the native `--abi` record is one line of tab-separated fields — so this ' +
                      'value would be split into two fields and every fact after it read one slot early, ' +
                      'which `abi_take` cannot see because the record it receives is well-formed.');
  return fields;
}

/* The whole `--abi` `document` record for a top-level document a person named, one line without its newline:
   the verb, the address, the document name, the response header block and the document bytes (both base64), the
   facts above for an empty creation sandboxing flag set, the peer reference `0` (no other agent holds a
   WindowProxy for it) and the arrival word solver/engine.h's engine_arrival_of_token CHECKs, `observed,undriven,
   unpinned` (a seed: observed, not driven, not pinned). test_forced.c's abi_main and the native host's
   host/src/main.rs both read it, so both are seated from this one statement. */
export function documentRecord(url, docName, headers, bytes) {
  return ['document', url, docName, Buffer.from(headers).toString('base64'), Buffer.from(bytes).toString('base64'),
          ...topLevelFactFields(url, 'none'), '0', 'observed,undriven,unpinned'].join('\t');
}
