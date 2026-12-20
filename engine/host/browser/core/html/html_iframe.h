/* HTMLIFrameElement's navigable — HTML §4.8.5. See html_iframe.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_IFRAME_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_IFRAME_H

#include <lexbor/dom/dom.h>
#include <stdbool.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/frame/navigable.h"   /* NavigableNavigateWork: §4.8.5 ends in §7.4.2.2 navigate */

void iframe_init(JSContext *ctx);
/* IS THIS NODE AN `<iframe>` — the question §4.8.5's insertion steps, its removing steps, §7.2.2.2's child
   navigables and §7.5.8's container branch each have to ask before they may act on an element. ASCII
   case-insensitive over the qualified name, because a parsed `<iframe>` and a `createElement('IFRAME')` are
   the same element and must not be told apart by how their name happened to be stored.
   IT IS ONE PREDICATE BECAUSE IT IS ONE QUESTION. It was four copies of the same `qn == 6 && !strncasecmp`,
   in two files, and four copies of a comparison are four places for the next element type that gets a content
   navigable — §4.8.6's `<embed>` and §4.8.7's `<object>` — to be added to three of. */
bool iframe_element_is(const lxb_dom_node_t *n);
/* HTML §7.1.6 "iframe element referrer policy" — "determine the iframe element referrer policy given an
   element-or-null embedder". Returns the `referrerpolicy` attribute's STATE's corresponding keyword when the
   embedder is an `iframe`, and the empty string otherwise (a different container element, or no element at
   all). NEVER NULL and NEVER OWNED: the answer is one of Referrer Policy §3's nine keywords, held as a literal
   in core/html/referrer_policy_attribute.c's table.
   THE CALLER MUST NOT READ THE ATTRIBUTE ITSELF, which is the whole reason this is a function. A referrer
   policy attribute is ENUMERATED (§2.5.5), so its state is an ASCII case-insensitive match with an invalid
   value default of the empty string state — a `strcmp` against the raw bytes misses `="No-Referrer"` and
   invents a state for `="bogus"`, and it honours the attribute on an `<object>`, for which §7.1.6 says the
   answer is the empty string. */
const char *iframe_element_referrer_policy(JSValueConst embedder);
/* Install §4.8.5's `contentWindow` on HTMLIFrameElement's prototype. */
/* Declared once per AGENT; iframe_install then names the cached ids for each realm's prototype. */
void iframe_declare(JSContext *ctx);
void iframe_install(JSContext *ctx, JSValueConst proto);
/* Does this iframe have a navigable IN THE RUNNING FLOW? Kept on the wrapper, so the heap COW delta isolates
   it: a sibling that never inserted the frame has none. */
bool iframe_has_navigable(JSContext *ctx, JSValueConst wrapper);
/* THIS FLOW'S CHILD NAVIGABLE for that element — its WindowProxy, or JS_UNDEFINED. Owned.
   IT IS NOT `contentWindow`. §4.8.5's attribute is an IDL ACCESSOR, and an engine walk that read it would be
   running a getter from a C activation — which has no flow base under it, so a body that loops drives to
   completion. HTML §7.2.2.3 "Named access on the Window object"'s walk did exactly that and aborted three
   spec files. The navigable is a
   slot on the wrapper; asking the component that owns the slot runs no page code by construction. */
JSValue iframe_navigable(JSContext *ctx, JSValueConst wrapper);
/* §4.8.5's create-a-child-navigable, run from the POST-CONNECTION half of core/dom/element.c's tree-steps
   walk, which is where §4.8.5 puts it — DOM §4.2.3 forbids the INSERTION steps to "create browsing contexts",
   and this creates one. It does not suspend and cannot: the child's document name is minted locally and the
   host is notified, so there is
   nothing to wait for — which is what makes `frame.contentWindow` answer on the line after the append. Calling
   it for an element that already has one in this flow is a no-op. */
void iframe_create_navigable(JSContext *ctx, JSValueConst wrapper);
/* HTML §4.8.5 "The iframe element" — "PROCESS THE IFRAME ATTRIBUTES for an element element, with an optional
   boolean initialInsertion (default false)". §4.8.5's HTML ELEMENT POST-CONNECTION STEPS are three, and the
   third is this one: parse the sandboxing directive, CREATE A NEW CHILD NAVIGABLE (iframe_create_navigable
   above), then process the iframe attributes with initialInsertion true. The two are one algorithm's adjacent
   steps and every caller of the first calls this second.
   WHAT IT IS FOR is the branch no other algorithm can reach: "If url matches about:blank and initialInsertion
   is true, then run the iframe load event steps given element, and return." §7.5.8 "Finishing the loading
   process" says in its own note why that branch has to exist — for the INITIAL about:blank Document its
   container is null at the moment completely-finish-loading runs, "so we do not fire an asynchronous load
   event on the container element for such cases. Instead, a synchronous load event is fired in a special
   initial-insertion case when processing the iframe attributes." A srcless `<iframe>` therefore has exactly
   one `load`, it comes from here, and without this call it has none at all.
   This is the initialInsertion true call; the attribute change steps' call is IframeAttributeChangeWork. */
void iframe_process_attributes(JSContext *ctx, JSValueConst wrapper);
/* HTML §4.8.5's iframe HTML element attribute change steps: for a `srcdoc` change, or a `src` change on an element
   with no `srcdoc` attribute, of an `<iframe>` with a non-null content navigable, process the iframe attributes.
   Registered on core/dom/element.c's element_attr_changed; a no-op for every element and attribute those steps do
   not name. The processing is recorded (element_attribute_change_record) for the declared member that made the
   write to drive, since its navigate fires the page's `navigate` listeners inside the write. */
void iframe_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local);
/* Process the iframe attributes with initialInsertion false, as a machine: navigate an iframe or frame (§4.8.5),
   whose §7.4.2.2 navigate fires the navigate event at a same origin-domain frame synchronously (Chrome 155 fires
   it before `setAttribute`, `removeAttribute` and the `srcdoc` setter return). Started with
   iframe_attribute_change_start; its JSValues are named by the visit. */
typedef struct {
    uint8_t begun;                 /* 1 = the navigate is begun and `nav` holds its event */
    NavigableNavigateWork nav;
} IframeAttributeChangeWork;
void iframe_attribute_change_start(IframeAttributeChangeWork *w);
void iframe_attribute_change_visit(JSContext *ctx, IframeAttributeChangeWork *w, JSStepVisit *v);
bool iframe_attribute_change_owed(const IframeAttributeChangeWork *w);
/* Drives the steps for the `<iframe>` `n`, in `ctx`, its node document's realm; `h` is the driving machine's header.
   JS_STEP_YIELD/JS_STEP_CALL/JS_STEP_FORK = return it and re-enter with the completion in `in` (owned), 0 = done
   and `w` back at its start. */
int iframe_attribute_change_run(JSContext *ctx, IframeAttributeChangeWork *w, lxb_dom_node_t *n, JSStepHdr *h,
                                JSValue in, JSValue **out_cb, int *out_argc);
/* §4.8.5's removing steps: DESTROY the child navigable. The element loses it (contentWindow goes null) and the
   proxy a page is still holding reports `closed`. A no-op for an element this flow never gave one. */
void iframe_destroy_navigable(JSContext *ctx, JSValueConst wrapper);
/* HTML §4.8.5's "RUN THE IFRAME LOAD EVENT STEPS, given an iframe element element" — the algorithm that makes
   `frame.onload` a thing that happens. TWO callers, and they are the standard's two, split by which Document
   the frame is showing: §7.5.8's completely-finish-loading — §13.2.7 "The end" step 11.12 of the CHILD's own
   document (core/dom/document.c) — for a Document a navigation produced, and iframe_process_attributes above
   for the INITIAL about:blank, whose container is null when §7.5.8 runs for it. A frame reaches exactly one of
   them; §7.5.8's arm asks the navigable's §7.4.4 "is initial about:blank" so that it is never both.
   `ctx` IS THE CONTAINER'S REALM AND NOT THE CHILD'S. §7.5.8 queues an ELEMENT task, whose global is the
   element's node document's relevant global — the parent's — and the child's document is the one whose loading
   just finished. Handing the child's realm here would enqueue the parent's listeners onto the child's queue. */
void iframe_run_load_event_steps(JSContext *ctx, JSValueConst wrapper);
/* HTML §4.8.5 "The iframe element"'s iframe HTML element post-connection steps for `n` in its node document's realm
   `ctx`: create a new child navigable (iframe_create_navigable, which parses the sandboxing directive), then
   process the iframe attributes with initialInsertion true. A no-op for a node that is not an iframe. The two
   doors into DOM §4.2.3 insert step 12 call it: core/dom/element.c's walk and node_parser_insertion_steps.
   Named residual. Not covered: step 1, "if insertedNode's node document's browsing context is null, then return".
   Next diff builds: that test over the node document's browsing context. How its absence shows: an iframe
   inserted into a document with no browsing context (a DOMParser result) has a non-null contentWindow. */
void iframe_post_connection_steps(JSContext *ctx, lxb_dom_node_t *n);
/* The same steps for the light tree of this realm's Document when its parse ran no insertion steps (a host parsed
   it before the realm, or privately): core/dom/document.h's document_parsed_unstepped. An iframe in a declarative
   shadow tree gets them when the conversion connects it (core/html/declarative_shadow.c). */
void iframe_document_parsed(JSContext *ctx);

/* §7.2.2.2's DOCUMENT-TREE CHILD NAVIGABLES, in tree order: what `window.length` counts and `window[i]` indexes.
   Walked from the document tree on every ask, because the set changes with every insertion, removal and
   reparent — and both the tree and the navigables are per-flow, so the answer is this flow's. The nth is
   JS_UNDEFINED when there is no nth. */
int     iframe_child_navigable_count(JSContext *ctx);
JSValue iframe_child_navigable(JSContext *ctx, int index);
/* The same set in one walk, each navigable's WindowProxy (borrowed for the call) handed to `visit`. */
typedef void (*IframeChildVisit)(JSContext *ctx, JSValueConst nav, void *ud);
void iframe_each_child_navigable(JSContext *ctx, IframeChildVisit visit, void *ud);

void iframe_free(JSRuntime *rt);

#endif
