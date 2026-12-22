/* HTML §7.5.11 "Aborting a document load": abort a Document, and abort a document and its descendants. See
 * document_abort.c. Both run in the running flow and act on its timeline only, since an abort is a fact in the
 * timeline whose task performed it. Both are sub-sequences of the caller's machine, because step 4's abort a
 * parser fires `readystatechange` twice in place (core/dom/document.h's document_active_parser_abort_run). */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_DOCUMENT_ABORT_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_DOCUMENT_ABORT_H

#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/events/event_target.h"   /* EventFireCb: abort a parser's two `readystatechange` dispatches */

/* The caller's state for either algorithm: zeroed before the first leg, and visited by document_abort_visit. */
typedef struct {
    uint8_t queued;   /* abort a document and its descendants steps 2-3 have run */
    uint8_t begun;    /* abort a Document steps 1-3 and step 4's test have run */
    uint8_t step;     /* abort a parser's readiness step being dispatched, 0 before it */
    uint8_t fphase;
    JSValue ev;
    EventFireCb cb;
} DocumentAbortRun;

void document_abort_visit(JSContext *ctx, DocumentAbortRun *a, JSStepVisit *v);

/* Abort a Document for document `doc`, whose realm is `realm`, or NULL for a navigable's unmaterialized initial
   about:blank, in which no code has run. Returns the step code the caller returns while parked (> 0), 0 when
   done, -1 having thrown; `in` is consumed (JS_UNDEFINED on the first leg). Its callers are §7.5.10's destroy a Document step 2 and the
   descendant form below. */
int document_abort_run(JSContext *realm, uint32_t doc, DocumentAbortRun *a, JSValue in, JSValue **out_cb,
                       int *out_argc);

/* Abort a document and its descendants given the active document of navigable `proxy`, a WindowProxy this agent
   holds: a global task per descendant navigable on the navigation and traversal task source, then the document
   itself, with document_abort_run's returns. Its caller is §7.4.2.2 "Beginning navigation" step 24.3's queued
   task (core/frame/navigable.c). */
int document_abort_and_descendants_run(JSContext *ctx, JSValueConst proxy, DocumentAbortRun *a, JSValue in,
                                       JSValue **out_cb, int *out_argc);

/* Registers the descendant abort task's machine, and forgets it with the runtime; from core/frame/navigable.c's
   init and free. */
void document_abort_init_agent(JSContext *ctx);
void document_abort_agent_free(void);

/* The WindowProxies of the descendant navigables of `realm`'s Document whose active document this agent holds and has
   materialized, in tree order, as an Array (owned). An unmaterialized navigable's initial about:blank has run no code
   and has no child navigables. */
JSValue document_descendant_navigables(JSContext *ctx, JSContext *realm);

#endif /* ENGINE_HOST_BROWSER_CORE_FRAME_DOCUMENT_ABORT_H */
