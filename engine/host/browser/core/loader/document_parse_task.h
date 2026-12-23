/* HTML §7.5.2 "Loading HTML documents"' parse as a flow's task: "Each task that the networking task source places
 * on the task queue while fetching runs must then fill the parser's input byte stream with the fetched bytes,
 * cause the HTML parser to perform the appropriate processing of the input stream, and flush pending text."
 *
 * One fill is one rest unit of a §7.4.5 load (core/loader/document_load.h). A fill stops before a `script`
 * element's preparation, and the next fill begins with the microtask checkpoint the parser owes there; a fill
 * stops after a `script` end tag whose preparation owes §13.2.6.4.8's immediate execution or made the Document's
 * pending parsing-blocking script, and after a `link` in the body whose sheet holds the parser; the driver runs that
 * script, or waits, before the next fill (core/html/script_blocking_style_sheet.h states the waits).
 * The last fill and §13.2.7 "The end"'s EOF are one item, so no arm rests between them holding a token the
 * input ended inside. The two drivers are core/frame/navigable.c's §7.4 step 14 job, which opens the load at the
 * response, and the host-load job below, whose load the host opened on the baseline. */
#ifndef ENGINE_HOST_BROWSER_CORE_LOADER_DOCUMENT_PARSE_TASK_H
#define ENGINE_HOST_BROWSER_CORE_LOADER_DOCUMENT_PARSE_TASK_H

#include <stdint.h>

#include <lexbor/html/html.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/html/html_script.h"
#include "core/html/html_style_element.h"   /* StyleBlockUpdate: the update a style block a fill rests inside */
#include "core/loader/document_load.h"

/* One arm's parse: its position in the load, its record of the shared parser (core/html/html_parser_snapshot.h),
   the characters document.write inserted ahead of the response that the tokenizer has not reached (an ArrayBuffer,
   or undefined), and the script it paused at. While that script runs (not while the parser waits for it), the record and the kept characters are the
   Document's (core/html/document_open.h's document_parser_load_publish) and these hold none. `load` is NULL once
   §13.2.7 has run. `style` is HTML §4.2.6's update a style block for a `style` the parser popped, which the
   fills after that pop step before the tokenizer reads on. */
typedef struct {
    DocumentLoad        *load;
    lxb_html_document_t *dom;
    JSValue              psnap;
    uint64_t             pepoch;
    JSValue              kept;
    int64_t              opened_at;    /* the parse's open on its flow's reply clock (engine_speculative_begin) */
    ScriptExec           exec;
    bool                 running;      /* `exec`'s wait has ended and its Document holds this arm's parser record */
    bool                 task_owed;    /* a script the parser waited for has run: it reads on in a task of its own */
    StyleBlockUpdate     style;
} DocumentParseTask;

typedef enum {
    DOCUMENT_PARSE_FILLED,   /* a unit was filled, or of a popped `style`'s sheet built, and the parse goes on */
    DOCUMENT_PARSE_PAUSED,   /* a script is owed: document_parse_task_run until it answers 0 */
    DOCUMENT_PARSE_SPIN,     /* the parser waits (script_blocking_style_sheet.h): return JS_STEP_SPIN, fill again */
    DOCUMENT_PARSE_CHECKPOINT,   /* parked at a microtask checkpoint: return JS_STEP_CHECKPOINT, fill again */
    DOCUMENT_PARSE_ENDED,    /* §13.2.7 ran, then document_parsed */
    DOCUMENT_PARSE_ABORTED   /* §7.5.11 step 4 aborted the parser; neither ran */
} DocumentParseFill;

/* Takes `load`, opened over `dom` by the caller, and records this arm's open. */
void document_parse_task_open(JSContext *ctx, DocumentParseTask *t, lxb_html_document_t *dom, DocumentLoad *load);
/* One fill, or one rest unit of the owed update a style block. `hdr` is the driving machine's header, at which
   the checkpoint before a `script` element's preparation is asked (HTML §13.2.6.4.8, an end tag whose tag name
   is "script", step 1; §14.2). */
DocumentParseFill document_parse_task_fill(JSContext *ctx, DocumentParseTask *t, JSStepHdr *hdr);
/* html_script_exec_run's contract, in the paused script's realm. A driver declares catches_abrupt: the program's
   throw arrives here as JS_EXCEPTION and is reported (HTML §8.1.4.4 step 8, rethrow errors false), and the parse
   continues. */
int document_parse_task_run(DocumentParseTask *t, JSStepHdr *hdr, JSValue in, JSValue **out_cb, int *out_argc);
/* What the arm owns while its load stands, for the driver's visit; nothing once it has ended. */
void document_parse_task_visit(JSContext *ctx, DocumentParseTask *t, JSStepVisit *v);
void document_parse_task_fini(JSContext *ctx, DocumentParseTask *t);

/* A host-loaded document's parse: the root before the session, or a document joined to the agent during it. The
   host created `dom`, gave it its realm `ctx` and navigable, and opened `load` over it with no flow switched in,
   so the open is the baseline's, and so is the Document's standing load parser (core/dom/document.h's
   document_load_parser_stand); `load` and the decode it borrows are kept until document_parse_task_free_all.
   Returns the networking task (owned) that parses `dom`, which the host states to the engine for every timeline
   (solver/engine.h's engine_set_root_parse_task and engine_join_document_parse); each starts its own arm at the
   open. */
JSValue document_parse_task_new(JSContext *ctx, lxb_html_document_t *dom, DocumentLoad *load);
/* The agent's end: every baseline open is released. The streams they left open end with their Documents. */
void document_parse_task_free_all(JSContext *ctx);

#endif /* ENGINE_HOST_BROWSER_CORE_LOADER_DOCUMENT_PARSE_TASK_H */
