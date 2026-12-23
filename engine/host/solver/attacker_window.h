/* solver/attacker_window.h — the attacker page's window in an attack world.
 *
 * An attack opens the victim from the attacker page (attack.h's `open` step), so in the candidate world that
 * reproduces it the victim's browsing context is auxiliary and its opener is the attacker page's window, where
 * the victim's policies leave that route (document_message_routes). The attacker page is a document of another
 * agent cluster that no instance hosts, so this component stands in for its window: a message posted to it is
 * received by HTML §9.3.3 "Posting messages"' queued task steps (window_message.c), and its receipt is where
 * the @S witness is read (solve_witness_received). */
#ifndef ENGINE_HOST_SOLVER_ATTACKER_WINDOW_H
#define ENGINE_HOST_SOLVER_ATTACKER_WINDOW_H

#include <stdbool.h>

#include "quickjs.h"

/* The attacker page's WindowProxy in `ctx`'s agent, minted through window_proxy_for_document's one door at the
   attacker page's origin (concolic_attacker_page). Owned. */
JSValue attacker_window_proxy(JSContext *ctx);
/* Whether `proxy` (a WindowProxy) is the attacker page's. */
bool attacker_window_is(JSValueConst proxy);
/* Whether `doc_name` names the attacker page's document, which no instance hosts and no host answers. */
bool attacker_window_names(const char *doc_name);
/* The attacker page's origin, serialized (HTML §7.1.1 "Origins"). Owned. */
char *attacker_window_origin(void);
/* The document the attacker page opens to reach `ctx`'s document: `ctx`'s own at a top-level traversable no page
   opened, else the outermost document of this agent that frames it, else, for a document of a window a page opened
   or of a navigable that is gone, the active document of this agent's traversable no page opened. `ctx` where this
   agent holds none of them. */
JSContext *attacker_window_opened(JSContext *ctx);
/* The routes by which the attacker page holds a handle to post `ctx`'s document a message: those of the document it
   opens (attacker_window_opened, document_message_routes), whose frames it reaches by WindowProxy's indexed access
   (HTML §7.2.3 The WindowProxy exotic object). */
void attacker_window_routes(JSContext *ctx, bool *frame, bool *opener);
/* The running candidate world's victim, opened by the attacker page: where `ctx`'s navigable is top-level, has
   no opener and is not yet auxiliary, and its policies leave the opener route, it becomes an auxiliary browsing
   context whose opener is the attacker page's window (window_proxy_become_auxiliary). A world where it already
   is one, or where the page has since disowned the opener, is left as it stands, so the call is idempotent over
   a world. Asserts a candidate flow is running. */
void attacker_window_open(JSContext *ctx);

#endif
