/* HTML §8.4.1 "Opening the input stream" and §8.4.2 "Closing the input stream" — THE INPUT STREAM'S LIFETIME.
 *
 * WHY IT IS A SEPARATE COMPONENT FROM §8.4.3. `document.write()` decides WHAT is written; these two decide
 * WHETHER THERE IS A STREAM TO WRITE INTO, and the second question is the one with the state in it. §8.4.1
 * REPLACES a Document in place — it erases every listener the page registered, empties the tree, resets the
 * readiness and mints a parser — while §8.4.3 is a value, a Trusted Types conversion and a hand-off. One
 * problem per file, and this file's problem is the stream, which is why §8.4.2's steps 3-6 are here beside the
 * steps that created what they close rather than beside the throws they share with `write`.
 *
 * WHAT MAKES IT REACHABLE AT ALL IS THAT THIS ENGINE PARSES AHEAD OF ITS SCRIPTS. A browser runs an inline
 * script with §13.2.3.5's insertion point DEFINED (§13.2.6.4.8 'The "text" insertion mode' sets it around
 * `prepare the script element` and restores it afterwards), so a parse-time `document.write` APPENDS. This
 * engine parses a document to completion and then seeds its scripts as flows, so the same call finds the
 * insertion point undefined and takes §8.4.3 step 9's other arm — the DESTRUCTIVE one. The two calls are not
 * interchangeable and the difference is the whole of what separates
 * html/browsers/history/the-location-interface/reload_document_write.html (a write from a parse-time script,
 * which must append) from reload_document_write_onload.html (a write from a `load` handler, which must
 * replace), so this component refuses the first rather than serving it out of the second's algorithm — see
 * step 5.
 *
 * THE SCRIPT-CREATED PARSER IS RECORDED PER FLOW, AND THAT IS A TWO-SIDED ASSERTION RATHER THAN BOOKKEEPING.
 * §8.4.2 step 3 is "if there is no script-created parser associated with this, then return", so `close()` has
 * to tell a parser §8.4.1 minted from one a document load left open. The fact is written as an ordinary
 * property on the Document's own wrapper under a Symbol this file mints and never publishes, which makes it
 * per-flow for free: the heap COW delta captures the write, so a sibling that never opened the stream reads
 * the baseline. LEXBOR'S PARSER STATE IS NOT IN THAT DELTA — it is one `lxb_html_parser_t` on the document —
 * so the record and `html_parse_insertion_point_defined` can DISAGREE, and they disagree in exactly one
 * situation: another flow opened the stream and this one is looking at it. That is a real isolation gap in the
 * parser rather than in this record, and the two answers are compared at every entry so it crashes at the
 * flow that would have written into a sibling's parser instead of silently doing it.
 * AND THAT SITUATION IS THE ORDINARY ONE, which the sentence above does not say and which is what decides how
 * much the gap is worth. §8.4.1 OPENS a stream and only §8.4.2's close ends one, so a document written into
 * once carries an open parser for the rest of its life; CLAUDE.md §Every-runtime-job makes each timer
 * callback, each reaction and each queued job its own flow. The second arrival is therefore not an
 * interleaving to be reproduced — it is what the scheduler does next, and a single `document.write` from a
 * single `setTimeout` callback is enough to reach it. Adding `document.close()` to that same callback removes
 * it, which is the discriminator: the assert is about a stream left OPEN across a flow boundary, never a write.
 *
 * WHAT §8.4.1 STILL OWES, NAMED HERE BECAUSE THE STEP THAT OWES IT IS HERE. Step 8's "stop loading" of a
 * navigable with an ongoing navigation is a write to state core/frame/navigable.c owns, and there is nothing
 * there to ask: that file exposes neither a navigable's ongoing navigation nor a stop. It is named rather than
 * approximated, because every approximation available is about the FLOW and the question is about the
 * NAVIGABLE — it would show as a `document.open()` racing a navigation of the same navigable, whose document
 * then arrives on top of the one these steps just built. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_DOCUMENT_OPEN_H
#define ENGINE_HOST_BROWSER_CORE_HTML_DOCUMENT_OPEN_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/dom/node_replace.h"
#include "core/events/event_target.h"   /* EventFireCb: step 18's `readystatechange` */
#include "core/html/html_script.h"   /* ScriptImmediate: the script a paused write hands back */

/* Declared ONCE PER AGENT, from document_write_init — the Symbol the script-created-parser record lives under.
   There is no per-realm install: §8.4.1 states the initial value ("Document objects have an active parser was
   aborted boolean … It is initially false" is its neighbour, and a Document has no parser until something
   creates one), and an ABSENT property is that initial value rather than a default filling a hole. */
void document_open_init(JSContext *ctx);
/* Given back from document_agent_free, by the declarer. */
void document_open_free(JSRuntime *rt);

/* HTML §8.4.1's document open steps, given a document, as a step machine. A member owes it a DocumentOpenState
   visited by document_open_visit, DOCUMENT_OPEN_ALGO_STAGES at `base`, a stage `after`, and
   document_open_script_forbidden over the block. `doc_obj` is the Document's wrapper, the member's receiver,
   which holds the script-created-parser record. */
#define DOCUMENT_OPEN_ALGO_STAGES(X, P, W) \
    X(P##_ERASE,  W " → HTML §8.4.1 document open steps step 9 (erase all event listeners and handlers, one " \
                    "shadow-including inclusive descendant of document per step)") \
    X(P##_WINDOW, W " → HTML §8.4.1 document open steps step 10 (erase all event listeners and handlers given " \
                    "the relevant global object)") \
    NODE_REPLACE_ALL_ALGO_STAGES(X, P##_RA, W " → HTML §8.4.1 document open steps step 11 (replace all with " \
                                            "null within document)") \
    X(P##_PARSER, W " → HTML §8.4.1 document open steps steps 12-17 (the URL; is initial about:blank; " \
                    "no-quirks mode; the script-created parser and its insertion point)") \
    X(P##_READINESS, W " → HTML §8.4.1 document open steps step 18 (update the current document readiness of " \
                       "document to \"loading\")")
enum { DOCUMENT_OPEN_ALGO_STAGES(JS_STEP_STAGE_ENUM, DOCUMENT_OPEN_PHASE, "") DOCUMENT_OPEN_PHASE_N };
typedef struct DocumentOpenState {
    lxb_dom_document_t *dom;
    lxb_dom_node_t *cursor;   /* step 9's walk */
    NodeReplaceAllState ra;   /* step 11 */
    int after;
    uint8_t fphase;           /* step 18's dispatch phase, held across a suspension */
    JSValue ev;               /* step 18's `readystatechange` (owned), or JS_UNDEFINED */
    EventFireCb cb;           /* step 18's dispatch request buffer */
} DocumentOpenState;
/* Steps 3-8, then step 9 started with the caller's next entry at `base`; where step 5 returns document, the
   machine stands at `after` with nothing opened. The caller ran steps 1-2 (asserted). `s` is zeroed. */
void document_open_start(JSContext *ctx, JSStepHdr *hdr, DocumentOpenState *s, JSValueConst doc_obj,
                         lxb_dom_document_t *dom, int base, int after);
/* One stage; JS_STEP_YIELD at every rest, with hdr->stage at `after` once step 18 is done, or step 18's
   dispatch request (return it; `in` is its answer and is consumed). -1 having thrown. */
int document_open_run(JSContext *ctx, JSStepHdr *hdr, DocumentOpenState *s, JSValueConst doc_obj, int base,
                      JSValue in, JSValue **out_cb, int *out_argc);
void document_open_visit(JSContext *ctx, DocumentOpenState *s, JSStepVisit *v);
const char *document_open_script_forbidden(int stage, int base);

/* HTML §8.4.2 "Closing the input stream" steps 3-6 — the script-created-parser test, the explicit "EOF"
   character and running the tokenizer to it. Steps 1 and 2 are `close()`'s own two throws and stay with the
   member (core/html/document_write.c), which shares them with §8.4.3. */
void document_close_input_stream(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom);

/* Does THIS FLOW hold an open script-created parser on `dom` — §8.4.2 step 3's question, and §8.4.3 step 9's.
   ASSERTS the record against §13.2.3.5's real insertion point on every call; see the header comment for the
   one state in which they differ and why it must crash rather than resolve to either answer. */
bool document_open_stream_is_ours(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom);

/* HTML §7.5.11 "Aborting a document load" step 4 over the script-created parser: whether this flow holds one open
   on the Document `doc_obj` wraps, and §13.2.7 "The end"'s abort a parser steps 3 and 8 over it, after which
   this flow's record holds no stream. */
bool document_open_stream_standing(JSContext *ctx, JSValueConst doc_obj);
void document_open_stream_abort(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom);

/* §8.4.3 steps 10-11 into the script-created parser this flow opened: the bytes are inserted and processed, and
   this flow's record advances to the parser's new write count. When a sibling arm of a fork has written since,
   the parser state this flow's last write left is put back first (core/html/html_parser_snapshot.h). The parse
   pauses at a script it must execute (core/html/html_parse.h's html_parse_document_write_to_script): the answer
   is the bytes consumed and `script` holds that script's report, for the caller to run before writing the rest. */
size_t document_open_stream_write(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom,
                                  const lxb_char_t *text, size_t size, ScriptImmediate *script);

#endif
