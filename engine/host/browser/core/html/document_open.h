/* HTML §8.4.1 "Opening the input stream" and §8.4.2 "Closing the input stream", and the Document's active parser
 * record that §8.4.3 "document.write()" and a load share.
 *
 * The record is per flow: an own slot of the Document's wrapper, which the COW delta captures. A flow holds one
 * exactly while HTML §13.2.3.5's insertion point is defined for it: from §8.4.1 steps 16-17 until §8.4.2's EOF for
 * a script-created parser, and while the load's parse task executes a script (HTML §13.2.6.4.8 'The "text"
 * insertion mode', a "script" end tag, and §13.2.6.4.8's execute the pending parsing-blocking scripts), published
 * by core/loader/document_parse_task.c and taken back after. It holds the arm record of the Document's one
 * lxb_html_parser_t (core/html/html_parser_snapshot.h), which no delta holds, so a flow puts its own state back
 * before it writes; the parser's script nesting level; the input stream characters the tokenizer has not reached,
 * with the insertion point among them; and a pending parsing-blocking script a write made at a nonzero nesting
 * level, which the outer parser executes.
 *
 * Unbuilt: §8.4.1 step 8's "stop loading" (navigable.c has no ongoing navigation), and step 16's replacement of a
 * load parser that still stands, where the open steps crash (document_open.c). */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_DOCUMENT_OPEN_H
#define ENGINE_HOST_BROWSER_CORE_HTML_DOCUMENT_OPEN_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/dom/node_replace.h"
#include "core/events/event_target.h"   /* EventFireCb: step 18's `readystatechange` */
#include "core/html/html_script.h"   /* ScriptImmediate: the script a paused write hands back */

/* Declared ONCE PER AGENT, from document_write_init — the Symbol the parser record lives under.
   There is no per-realm install: §8.4.1 states the initial value ("Document objects have an active parser was
   aborted boolean … It is initially false" is its neighbour, and a Document has no parser until something
   creates one), and an ABSENT property is that initial value rather than a default filling a hole. */
void document_open_init(JSContext *ctx);
/* Given back from document_agent_free, by the declarer. */
void document_open_free(JSRuntime *rt);

/* HTML §8.4.1's document open steps, given a document, as a step machine. A member owes it a DocumentOpenState
   visited by document_open_visit, DOCUMENT_OPEN_ALGO_STAGES at `base`, a stage `after`, and
   document_open_script_forbidden over the block. `doc_obj` is the Document's wrapper, the member's receiver,
   which holds the parser record. */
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
   character and running the tokenizer to it, which a parser that is paused or executing a script does later in its
   own turn. Steps 1 and 2 are `close()`'s own two throws and stay with the
   member (core/html/document_write.c), which shares them with §8.4.3. */
void document_close_input_stream(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom);

/* HTML §7.5.11 "Aborting a document load" step 4 over the script-created parser: whether this flow holds one open
   on the Document `doc_obj` wraps, and §13.2.7 "The end"'s abort a parser steps 3 and 8 over it, after which
   this flow's record holds no stream. */
bool document_open_stream_standing(JSContext *ctx, JSValueConst doc_obj);
void document_open_stream_abort(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom);

/* Is HTML §13.2.3.5's insertion point defined for this flow: does it hold the Document's parser record. §8.4.3
   step 9's question. */
bool document_insertion_point_defined(JSContext *ctx, JSValueConst doc_obj);
/* The parser's script nesting level. The functions from here on assert this flow holds the record. */
int64_t document_parser_nesting(JSContext *ctx, JSValueConst doc_obj);
/* The level a script the parser of `realm`'s Document prepares now stands at (HTML §13.2.6.4.8 increments it before
   "prepare the script element"): 1 for the load's parser, whose record is not on the Document while it tokenizes. */
int64_t document_parser_script_nesting(JSContext *realm);
/* The record itself, owned, undefined while this flow holds none: its identity is the parser's, which §8.4.1 step
   16 replaces. */
JSValue document_parser_record(JSContext *ctx, JSValueConst doc_obj);
/* Whether a script-created parser waits in its own task (script_created_parser.h), so a write only inserts, and
   whether the explicit EOF character (§8.4.2 step 4) stands at the end of its input. */
bool document_parser_paused(JSContext *ctx, JSValueConst doc_obj);
void document_parser_set_paused(JSContext *ctx, JSValueConst doc_obj, bool paused);
bool document_parser_eof_due(JSContext *ctx, JSValueConst doc_obj);
/* §8.4.3 step 10: insert `text` into the input stream just before the insertion point. */
void document_parser_insert(JSContext *ctx, JSValueConst doc_obj, const lxb_char_t *text, size_t size);
/* Is the Document's pending parsing-blocking script a write left to the outer parser not null. */
bool document_parser_pending(JSContext *ctx, JSValueConst doc_obj);
/* §8.4.3 step 11, with no pending parsing-blocking script: the parser processes the input stream until the
   tokenizer reaches the insertion point, or pauses after a `script` end tag whose preparation owes an immediate
   execution or made a pending parsing-blocking script (html_parse.h's html_parse_document_write_to_script); then
   `script` (empty on entry) holds that report. */
void document_parser_process(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom,
                             ScriptImmediate *script);
/* Whether the parser is inside that step, so what it parses is text a write put there and not the response's. */
bool document_parser_writing(void);
/* A pending parsing-blocking script moved onto the Document for the parser's own task: the outer parser's when a
   write at a nonzero script nesting level made it (HTML §13.2.6.4.8, "If the script nesting level is not zero"),
   and a script-created parser's (script_created_parser.h). It is taken back, if there is one, from the parser's
   record `rec` (document_parser_record) into `script` (empty on entry) by the one that executes it. */
void document_parser_hold_pending(JSContext *ctx, JSValueConst doc_obj, ScriptImmediate *script);
void document_parser_take_pending(JSContext *ctx, JSValueConst rec, ScriptImmediate *script);
/* Around a script the parser executes: "Let the old insertion point have the same value as the current insertion
   point. Let the insertion point be just before the next input character", the nesting level incremented, and
   after it decremented and the old insertion point restored. Enter answers the old one for leave. Leave over a
   stream the script closed restores nothing. */
int64_t document_parser_script_enter(JSContext *ctx, JSValueConst doc_obj);
void document_parser_script_leave(JSContext *ctx, JSValueConst doc_obj, int64_t old_ip);
/* The load's parser record, moved onto the Document while its parse task executes a script (nesting level 1, the
   insertion point just before the next input character), and moved back after with the pending parsing-blocking
   script its writes left, if any, in `pending` (empty on entry). `snap`, `epoch` and `kept` are the parse task's
   (document_parse_task.h); publish leaves them empty and take refills them. */
void document_parser_load_publish(JSContext *ctx, JSValueConst doc_obj, JSValue *snap, uint64_t *epoch,
                                  JSValue *kept);
void document_parser_load_take(JSContext *ctx, JSValueConst doc_obj, JSValue *snap, uint64_t *epoch, JSValue *kept,
                               ScriptImmediate *pending);

#endif
