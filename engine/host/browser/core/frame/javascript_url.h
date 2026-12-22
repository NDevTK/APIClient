/* HTML §7.4.2.3.2 The javascript: URL special case: the navigate that queues the URL's task, the checks the task
   runs before its program, and what follows a program that makes no Document. See javascript_url.c.

   The program itself is a row of the running flow's sequence (solver/engine.h's engine_queue_javascript_url), since
   it is page code that may loop, await or recurse, and has to park. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_JAVASCRIPT_URL_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_JAVASCRIPT_URL_H
#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"

void javascript_url_init(JSContext *ctx);
void javascript_url_free(JSRuntime *rt);

/* §7.4.2.2 step 21 for a navigation that `source`'s realm begins: navigate to a javascript: URL's origin check and
   the source's half of CSP §4.2.4, then the task, queued for the active document of the navigable `proxy`, which
   this agent holds. `url` is the serialized URL. `initial_insertion` is §4.8.5's, for a frame's first navigation. */
void javascript_url_navigate(JSContext *source, JSValueConst proxy, const char *url, bool initial_insertion);

/* The task's first part, as a flow base in `target`, the realm of the target navigable's active document: that
   document's half of CSP §4.2.4 and Trusted Types §4.2.1.1. The frame's completion is the script source to run, or
   null for a refused navigation; it never completes abruptly. `url` is the row's bytes, borrowed. */
JSValue *javascript_url_check_flow(JSContext *target, const char *url, size_t url_n);

/* Evaluate a javascript: URL steps 8-10 over a program's normal completion: whether it is a String, from which a
   Document is made (navigable_script_result). An unknown is one where its example is.
   Named residual. Not covered: the other arm of an unknown whose type is unknown. Next diff builds: a fork at the
   completion over that question. Absence shows as: `javascript:x` for an unknown `x` with no example making no
   Document in any flow. */
bool javascript_url_is_string(JSContext *ctx, JSValueConst completion);

/* Navigate to a javascript: URL's "if newDocument is null" arm for initialInsertion true, over the realm of the
   target's active document: the iframe load event steps of its container, while it shows its initial about:blank. */
void javascript_url_null_document(JSContext *target);

/* Evaluate a javascript: URL steps 1-3: the script source of the serialized `url`, `*out_n` bytes of well-formed
   UTF-8 that may hold U+0000. Owned. The @S navigation derivation reads it too (solver/solve_url.c). */
char *javascript_url_script_source(const char *url, size_t *out_n);

#endif
