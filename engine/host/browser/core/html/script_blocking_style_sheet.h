/* HTML §4.2.7 "Interactions of styling and scripting": each Document's script-blocking style sheet set, and the
   HTML parser's waits on it. The behaviour is Chrome 159.0.8154.112's where it is not the standard's.

   A `link` the parser inserted, whose `media` matches, joins at its fetch. It leaves when its sheet is processed, its
   load is cancelled or it is removed, so an unanswered fetch holds the set for ever while other tasks run. A
   `style` never joins, where §4.2.6 holds scripts until its `load` task. The container document's sheets do not hold
   a child's scripts.

   The parser waits in a spin of the event loop (quickjs-step.h's step_spin_run) under the Document's key: until the
   set is empty, before a script and after a sheet in the body, and once more after a script it waited for, whose
   tasks run before the markup that follows it is parsed. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_SCRIPT_BLOCKING_STYLE_SHEET_H
#define ENGINE_HOST_BROWSER_CORE_HTML_SCRIPT_BLOCKING_STYLE_SHEET_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"

void script_blocking_init(JSContext *ctx);      /* the per-realm slot; declared from document_init */
void script_blocking_install(JSContext *ctx);   /* this realm's empty set; from document_install_proto */
void script_blocking_free(void);                /* from document_agent_free */

/* The set of `el`'s node document. Remove is a no-op for an element outside the set; the removal that empties it
   is the arrival of the task that continues a parser waiting on it. */
void script_blocking_append(lxb_dom_element_t *el);
void script_blocking_remove(lxb_dom_element_t *el);

/* "Has a style sheet that is blocking scripts", of `realm`'s Document. */
bool script_blocking_document_has(JSContext *realm);

/* A sheet in the body: the parser reads nothing more until the set is empty. `held` answers whether that wait
   still stands, and lowers it when the set has emptied. */
void script_blocking_hold_parser(JSContext *realm);
bool script_blocking_parser_held(JSContext *realm);

/* The two spins, for the parser of `realm`'s Document. */
int script_blocking_spin(JSContext *ctx, JSContext *realm, JSStepHdr *hdr);
int script_blocking_spin_task(JSContext *ctx, JSContext *realm, JSStepHdr *hdr);
/* The parser of `realm`'s Document was aborted (HTML §13.2.7's abort a parser): its spin ends. */
void script_blocking_parser_aborted(JSContext *realm);

/* A spin's key names its Document by a value below 0, where no park's slot is (solver/engine.c's flow_spin_due). */
#define SCRIPT_BLOCKING_SPIN_KEY(doc) (-1 - (int64_t)(doc))
#define SCRIPT_BLOCKING_SPIN_DOC(key) ((uint32_t)(-1 - (key)))
/* The scheduler's reading of the spin of `realm`'s Document: the arrival stamp of the task that continues it, 0
   while the event loop spins. The scheduler says when it has ended it. */
uint64_t script_blocking_spin_due(JSContext *realm);
void script_blocking_spin_ended(JSContext *realm);

#endif
