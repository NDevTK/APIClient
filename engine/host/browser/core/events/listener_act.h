/* Which user act runs a function as an event listener — the act a PoC verified under an engine drive of that
   listener must state for a browser to reproduce it. Every entry is the tool's reading of the registrations and
   retires no work on the running flow's clock. See listener_act.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_LISTENER_ACT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_LISTENER_ACT_H

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* The act that runs `fn` as an event listener in this realm's document, as one step of a PoC envelope's
   `acts` list — `{"kind":"click","target":"#id","type":"click"}` — or NULL when no node of the document and not
   its Window holds `fn` as a listener of a type a page user can cause. `kind` and `type` are `click` for a click,
   which is also what runs an `input` or `change` listener of a checkbox or radio button, and `kind` is `dispatch`
   for another user-interface event, `input` for a person typing into the text control whose
   `input`, `keyup` or `change` listener `fn` is, `drop` for a person dropping a file on the target, `message`
   for a postMessage to the Window; `target` is a locator a page script can resolve (`#id` for a unique
   identifier, otherwise a tag path from the document element, or `document` / `window`) in the document `frames`
   leads to (listener_act_frames, absent for a document nothing frames); `handler` is the
   listener's own `name` where it is a non-empty identifier, or the text of an inline handler, for a reader. Asked in the running flow's world, so
   it reads the registrations that world holds. malloc'd. */
char *listener_act_of(JSContext *ctx, JSValueConst fn);

/* The first act of this realm's document, in the order listener_act_of searches (the document's nodes in
   shadow-including tree order, then its Window), whose listener `skip` does not refuse: the act, malloc'd, with
   its listener in `*fn` (a new reference) and its key in `*key`; NULL, JS_UNDEFINED and NULL where every one is
   refused or there is none. Each listener is offered under the act listener_act_of states for it and its key: for
   a click, which is one event dispatched along its path, `{"kind":"click","target":T,"type":"click"}` with T the
   locator of the node it is dispatched at (the document for a Window listener), shared by every click listener
   of that target; NULL for an act that calls its one listener. The key is malloc'd. Asked in the running flow's
   world. */
char *listener_act_next(JSContext *ctx, bool (*skip)(void *arg, JSValueConst fn, const char *act, const char *key),
                        void *arg, JSValue *fn, char **key);

/* listener_act_next's search as a walk that rests: opened over this realm's document (NULL when the realm has
   none), stepped `nodes` nodes at a time, each stint in an analysis span of its own, since none may stay open
   across a rest, offering the host its turn by the nodes and listener entries it read. A step answers -1 when nodes are left to read, otherwise 1 with the act, its listener and key
   handed over as listener_act_next hands them, or 0 with none; the walk is then done and steps no more. The
   walk holds a reference to each listener it met and a pointer to the next node, so its caller steps it again
   before the flow runs anything else (solver/engine.c's flow_step), and every stint reads one tree.
   A walk that `compiles` also stops at an inline handler nothing has compiled, of a type an act causes, and answers
   LISTENER_ACT_COMPILE with the handler's target in `*fn` (a new reference), its type in `*act` (malloc'd) and no key:
   the caller compiles it (event_target_handler_compile_flow), and a later walk finds the function. Such a walk also
   answers LISTENER_ACT_ACTIVATE at an element whose activation navigates to an address the attacker begins
   (core/html/activation_address.h), with the element in `*fn` (a new reference) and its click in `*act` and `*key`;
   `skip` is asked of it with `fn` undefined. */
typedef struct ListenerActWalk ListenerActWalk;
#define LISTENER_ACT_COMPILE 2
#define LISTENER_ACT_ACTIVATE 3
ListenerActWalk *listener_act_walk_new(JSContext *ctx, bool compiles);
int listener_act_walk_step(ListenerActWalk *w, uint64_t nodes,
                           bool (*skip)(void *arg, JSValueConst fn, const char *act, const char *key), void *arg,
                           JSValue *fn, char **key, char **act);
/* The envelope of a person's click at `n`, a node of this realm's document, NULL where no locator names it. malloc'd. */
char *listener_act_click(JSContext *ctx, lxb_dom_node_t *n);
JSContext *listener_act_walk_realm(const ListenerActWalk *w);
bool listener_act_walk_done(const ListenerActWalk *w);
void listener_act_walk_free(ListenerActWalk *w);

/* The text control a person types into to run `fn` (the target of its `input` act), borrowed from the node's
   wrapper, or JS_UNDEFINED where `fn`'s act is not typing. */
JSValueConst listener_act_typed_control(JSContext *ctx, JSValueConst fn);

/* The element a person's pointer act on `fn`'s registration is dispatched at (DOM §2.9 Dispatching events), whose
   event path reaches the registration: the element whose listener list holds `fn`, the document element for a
   listener on the Document or the Window, and a shadow root's first element for one on the shadow root. A new
   reference, JS_UNDEFINED where no list of this realm's document holds `fn` or no element's path reaches the
   holder; `*view` is HTML §8.1.8.3 Event firing's step 7 value for it, the document's Window or JS_NULL (a new
   reference). */
JSValue listener_act_target(JSContext *ctx, JSValueConst fn, JSValue *view);

/* The object whose listener list holds `fn`, which a call of `fn` has as its `this` (DOM §2.9's inner
   invoke): a node of this realm's document, or its Window's proxy. A new reference, JS_UNDEFINED where neither
   holds it. */
JSValue listener_act_current_target(JSContext *ctx, JSValueConst fn);

/* The path to this realm's document from the outermost document of this agent that frames it, as the elements of a
   JSON array of locators: each step its container's `target` locator in its parent's document, outermost first, and
   empty for a document nothing here frames. An act of a framed document states it as `frames`. malloc'd.

   Named residual. Not covered: a document with ancestors in a peer instance, whose path starts at this agent's
   outermost document. Next diff builds: the rest of the path from the zone's frame-tree record. Absence shows
   as: an act naming a frame path that does not start at the top-level document. */
char *listener_act_frames(JSContext *ctx);
/* The same path as the numbers a page holding the outermost window reaches this one by (`w[0][2]`, HTML §7.2.2.2
   Indexed access on the Window object), which a message act states as `windows`. malloc'd. */
char *listener_act_windows(JSContext *ctx);

/* An act's `target` locator for element `n` of this realm's document — `#id` for a unique identifier, otherwise
   a tag path from the document element — or NULL where neither names it. malloc'd. */
char *listener_act_target_locator(JSContext *ctx, lxb_dom_node_t *n);

#endif
