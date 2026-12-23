/* HTML §7.4.6.4 "Scrolling to a fragment": a document's indicated part, its target element, and the scroll and the focus that go
 * with them.
 *
 * Named residual. Not covered: the ancestor revealing algorithm's `hidden=until-found` half, whose `beforematch` event asks the
 * page, and the sequential focus navigation starting point. Next diff builds: the event as a stage of the machine here, and
 * the starting point as a slot core/html/focus.c's §6.6.5 reads. Absence shows as: a fragment into a `hidden=until-found`
 * element scrolling to nothing, and the Tab key after it starting at the top of the document. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_FRAGMENT_SCROLL_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_FRAGMENT_SCROLL_H
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Once per agent, before the IDL pool is sealed; and its release. */
void fragment_scroll_init(JSContext *ctx);
void fragment_scroll_free(void);

/* The target element of the document the realm presents, NULL for none: the one that `:target` matches. A slot on the
   document's record, so it is the running flow's. */
lxb_dom_node_t *fragment_scroll_target(JSContext *ctx);

/* "Scroll to the fragment given document", for the realm's Document: a request, since it focuses. `phase` and `cb` are the
   calling machine's, which visits them; `in` is its re-entry value and is consumed. A step code for the caller to return, or
   0 when finished. */
#define FRAGMENT_SCROLL_CB_SLOTS (2 + 1)
int fragment_scroll_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValue in, JSValue **out_cb, int *out_argc);

/* "Try to scroll to the fragment": queues it as a task where the realm's address has a fragment, or the position its history
   entry kept (core/frame/session_history.h), which Chrome 159.0.8154.112 scrolls to in the fragment's place. Asked when the parse has ended
   and again when the document has loaded, which scrolls once more where nothing has scrolled since, as what loaded in between
   may have moved the element.
   Named residual. Not covered: a kept position before the parse has ended; Chrome stands there as soon as the page is tall
   enough, so a script at the page's end reads it. Next diff builds: the restore asked after each layout of the loading
   document. Absence shows as: a page's last script reading a `scrollY` of 0 after Back. */
void fragment_scroll_try(JSContext *ctx, bool loaded);

/* The target element for the address a traversal within the document has given it; the traversal restores the scroll position
   itself. */
void fragment_scroll_traversed(JSContext *ctx);

#endif
