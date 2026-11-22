/* Document script inventory + bundle IDENTITY — Blink core/loader (the document's <script> set and its stable
 * hash). A PURE Lexbor DOM scan: collect the page's <script> elements, decide executability, and compute the
 * bundle id (FNV-1a over the OWN executable scripts) WITHOUT running anything. Extracted from main.c so identity
 * is a COMPONENT with a clean interface, not scheduler-monolith state — the first step of dissolving the boot
 * entanglement (identity no longer requires execution; the host reads the frontier key from a pure scan). */
#ifndef ENGINE_HOST_BROWSER_DOCUMENT_SCRIPTS_H
#define ENGINE_HOST_BROWSER_DOCUMENT_SCRIPTS_H
#include <stdbool.h>
#include <stdint.h>
#include <lexbor/html/html.h>
#include <lexbor/dom/dom.h>
#include "core/loader/script_type.h"

struct scr_ctx { lxb_dom_element_t **els; int n, cap; };   /* collected <script> elements (caller frees .els) */

/* Collect `dom`'s <script> elements into `out` (document order); caller frees out->els. Empty on any failure. */
void dom_collect_scripts(lxb_html_document_t *dom, struct scr_ctx *out);
/* HTML §4.12.1.1's TYPE-STRING STEPS: which of the four algorithms this <script>'s content is (script_type.h).
   The `type` attribute is stripped of leading and trailing ASCII whitespace and matched ASCII
   case-insensitively; an absent or empty one is "text/javascript", i.e. a classic script. */
ScriptType script_block_type(lxb_dom_element_t *el);
/* The same steps over a `type` attribute's value (`ty` NULL when the attribute is absent), for a caller that holds
   a token rather than an element (core/html/html_preload_scanner.h). */
ScriptType script_type_of(const lxb_char_t *ty, size_t tyl);
/* HTML §4.12.1.1's LAST STEPS: which of the Document's script queues `el` joins — see ScriptSchedule.
   `force_async` is the element's `force async` boolean and `parser_inserted` is its `parser document` being
   non-null; both are element STATE the DOM cannot be asked for, so the caller states them. A parse product is
   parser-inserted with force async false ("It is set to false by the HTML parser … on script elements they
   insert"), which is why a scan of a parsed tree answers with three of the five. */
ScriptSchedule script_block_schedule(lxb_dom_element_t *el, ScriptType ty, bool parser_inserted,
                                     bool force_async);
/* The document's stable bundle id = FNV-1a over its OWN executable scripts (external src URLs + inline JS
   bodies), a pure DOM scan that runs NO script. The frontier key the host reads synchronously. */
unsigned document_bundle_id(lxb_html_document_t *dom);
/* That id fed one `<script>` at a time, in tree order: whether it has a `src` attribute, the attribute's value, and
   its §4.12.1.1 type. One hasher for the tree walk above and core/html/html_preload_scanner.h's token scan, so
   the two cannot disagree about what a script contributes. */
typedef struct { uint32_t h; int at; } BundleId;
void bundle_id_begin(BundleId *b);
void bundle_id_script(BundleId *b, bool has_src, const lxb_char_t *src, size_t sl, ScriptType ty);
unsigned bundle_id_value(const BundleId *b);

/* The document's OWN executable scripts IN THE ORDER THE DOCUMENT RUNS THEM, each its own program body — NEVER
   concatenated (that would leak per-<script> let/const scope and cannot represent scripts loaded later). Entry i
   is EITHER inline (bodies[i] is its text, srcs[i] NULL) OR external (srcs[i] is its URL, bodies[i] NULL until
   the host supplies it).
   THE TWO COLUMNS ARE INDEPENDENT AND THAT LAST CLAUSE IS WHY. `bodies[i]` answers HAVE I GOT THE SOURCE TEXT
   and `srcs[i]` answers WHERE DID THE BYTES COME FROM — HTML §8.1.4.1 "Scripts" gives a script both, its base
   URL being "either the URL from which the script was obtained, for external scripts, or the document base URL
   of the containing document, for inline scripts" — so a host that fetches an external entry into `bodies[i]`
   MUST leave `srcs[i]` standing beside it: that address is what §8.1.4.2 "Fetching scripts" makes the script's
   base URL ("creating a classic script given sourceText, settingsObject, response's URL, …") and, for a
   module, its module map key. A consumer that read the EITHER/OR as exclusive rejected exactly that row.
   What no entry may be is NEITHER — §4.12.1.1's failed encoding-parse takes the element out of the sequence
   altogether. External scripts used to be skipped outright, with a comment calling the fetch "later"
   — which meant a real page's own bundle, always a <script src>, was never run at all: the engine explored
   whatever inline glue the page happened to have and reported that as the page's surface. They occupy their
   POSITION here because classic scripts run in that order, and an external one between two inline ones must not
   be reordered.
   THE ORDER IS §13.2.7's AND NOT THE TREE'S, and it is stated HERE because every consumer of this table RUNS
   it and none of them wants document order. It used to be document order with `sched` beside it for the
   consumer to sort by, and only one consumer ever did: the three hosts hand this table straight to the
   scheduler, which walks it as a flat sequence — so a `defer`red script ran at its parse position and an
   `async` external BLOCKED the inline script written after it, on the root document of every page this product
   analyses. A column three callers must remember to apply is a column two of them will drop (the same drift
   that left script seeding in one host of three), so the run order is the producer's answer and the schedule
   stays for the one question the order does not answer — see script_sched_run_rank and script_sched_is_ordered.
   `types[i]` is entry i's HTML §4.12.1.1 type — CLASSIC, MODULE or inline IMPORTMAP — and it decides which
   of §8.1.4.4's two algorithms runs a program, or registers the map ("run a classic script", a COMPLETION, vs
   "run a module script", which produces a PROMISE). It is here rather than recomputed at the compile because
   the element is the only thing that knows: by the time the scheduler holds a body, the <script> it came from
   is behind it, and a kind recomputed from the TEXT would be a guess about a fact the DOM already stated.
   `sched[i]` is entry i's §4.12.1.1 SCHEDULE (script_type.h), here by the same argument and for the ORDER rather
   than the algorithm: a consumer holding only "external" cannot tell a parser-blocking script — which every
   later script in the document waits for — from an `async` one, which nothing waits for. With the rows already
   in run order, what it still decides is whether an entry holds a POSITION at all: a member of the ASAP SET has
   none (§13.2.7 waits for that set only before the load event), so a seam that can express "park on this and
   run it whenever it arrives" reads `sched` to do so.
   `els[i]` is entry i's `script` ELEMENT, and it is here for the reason `types[i]` is: by the time the
   scheduler holds a body the element is behind it, and HTML §4.12.1.1 "Processing model"'s "execute the script
   element" needs the element itself — its classic arm sets `document`'s §3.1.7 `currentScript` to it, and a page
   reads `document.currentScript.getAttribute("src")` to derive its own asset prefix. It is a BORROWED pointer
   into the tree `dom` owns, never freed by doc_scripts_free, and it must never outlive that tree or cross a
   park: it names a node, and a node has no identity outside this session.
   Caller frees via doc_scripts_free. */
typedef struct {
    char **bodies; char **srcs; ScriptType *types; ScriptSchedule *sched; lxb_dom_element_t **els; int n;
} DocScripts;
DocScripts document_exec_scripts(lxb_html_document_t *dom);
void       doc_scripts_free(DocScripts *ds);

#endif
