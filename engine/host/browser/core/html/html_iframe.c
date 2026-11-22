/* HTMLIFrameElement's NAVIGABLE — HTML §4.8.5, and the element half of the cross-document machinery.
 *
 * §4.8.5's POST-CONNECTION steps CREATE A CHILD NAVIGABLE when an `<iframe>` is inserted into a document, and
 * they do it THERE — synchronously, in the same turn as the append, because DOM §4.2.3's insert step 12 runs
 * them over staticNodeList before the write returns. POST-CONNECTION AND NOT INSERTION IS THE STANDARD'S OWN
 * CHOICE AND IT IS FORCED: §4.2.3 defines the insertion steps as steps that "must not modify the node tree that
 * insertedNode participates in, create browsing contexts, fire events, or otherwise execute JavaScript", and
 * creating a child navigable creates a browsing context. `frame.contentWindow` answers on the very next line
 * in every browser, and the spec files say so directly: `const otherW = document.body.appendChild(frame)
 * .contentWindow` then reads `otherW.self`. It is not lazily on the first `contentWindow` either, which is
 * observably different — a page may insert a frame and read `window.length` without ever touching it.
 *
 * IT WAS A QUEUED TASK, AND THAT WAS A WORKAROUND FOR AN IDENTITY PROBLEM, NOT A SCHEDULING ONE. Creating the
 * child meant asking the host to mint its document id, asking suspends, and the insertion-steps drain may not
 * suspend — so the work was pushed into a task that could. The fix is not a better place to suspend: it is not
 * to suspend. A document is NAMED and a child's name is minted locally (world.h), so creation is a mint, a
 * notice and an object allocation, none of which can block. The task is gone and so is the ordering lie its
 * comment recorded.
 *
 * THE NAVIGABLE IS PER-FLOW, and it is kept on the ELEMENT'S WRAPPER rather than in a table beside it. A flow
 * that inserted the frame has one; a sibling that never did must not see it, and a C-side registry would show
 * it to both — silently, because a proxy that exists in the wrong world answers reads perfectly well. A hidden
 * own slot on the wrapper is an ordinary property write on a baseline object, so the heap COW delta isolates it
 * with nothing added here; a forked arm inherits its parent's through the delta and issues no second create,
 * which is also what keeps one child document per WORLD rather than one per flow. */
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/html/html_iframe.h"
#include "core/html/referrer_policy_attribute.h"   /* §7.1.6 returns §2.5.5's attribute STATE, not its bytes */
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"   /* §4.8 "Interface ShadowRoot"'s shadow-including tree order */
#include "core/dom/document.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/frame/document_lifecycle.h"
#include "core/frame/navigable.h"
#include "core/frame/navigation_abort.h"   /* §7.3.1.6's destroy-a-child-navigable step 4 lives in §7.2.6.8 */
#include "core/frame/sandboxing.h"
#include "core/frame/window_proxy.h"
#include "core/url/url.h"   /* §4.8.5's shared attribute processing steps ask whether a url MATCHES about:blank */
#include "solver/concolic.h"   /* `src` is a slot a SOURCE can be stashed in — the destination keeps its triple */
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/world.h"
#include "core/idl_args.h"
#include "solver/reclaim.h"

/* The wrapper slot the navigable lives in. Not a name a page would write, and read through JS_GetOwnSlot so no
   prototype lookup and no page code can intercept it — the same arrangement the custom-element upgrade mark
   uses, and for the same reason. */
static JSAtom g_atom_navigable = JS_ATOM_NULL;

/* See html_iframe.h. The name is read off the node rather than off a wrapper because two of the askers are
   inside tree walks that have a node and would have to mint a wrapper to ask. */
bool iframe_element_is(const lxb_dom_node_t *n)
{
    size_t qn = 0;
    const lxb_char_t *q;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    q = lxb_dom_element_qualified_name(lxb_dom_interface_element((lxb_dom_node_t *)n), &qn);
    return q && qn == 6 && !strncasecmp((const char *)q, "iframe", 6);
}

/* HTML §7.1.6 "iframe element referrer policy" — "TO DETERMINE THE IFRAME ELEMENT REFERRER POLICY given an
 * element-or-null embedder: if embedder is an `iframe` element, then return embedder's `referrerpolicy`
 * attribute's STATE'S CORRESPONDING KEYWORD. Return the empty string." Two steps, and each is a claim the
 * caller must not make for itself.
 *
 * "THE STATE'S CORRESPONDING KEYWORD" IS NOT THE ATTRIBUTE'S VALUE, and reading the value instead was wrong in
 * both directions at once. §2.5.5 makes this an ENUMERATED attribute, so §2.3.3 matches ASCII case-insensitively
 * and hands back a CANONICAL keyword: `referrerpolicy="No-Referrer"` is the no-referrer state, which a byte
 * comparison against the raw text says it is not, and `referrerpolicy="bogus"` is the empty string state, which
 * a byte comparison says is the string "bogus". The first of those silently failed to mask an origin in §3.1.3's
 * internal ancestor origin objects list creation steps — the section's one consumer, and the reason its note
 * says this exists at all: "this is used for allowing masking of some origins in the internal ancestor origin
 * objects list creation steps."
 *
 * "IF EMBEDDER IS AN `IFRAME` ELEMENT" IS THE OTHER HALF, and it is not a formality. `<object>` and `<embed>`
 * are navigable containers too and neither has a referrer policy attribute, so an author who writes one on an
 * `<object>` gets the EMPTY STRING — a caller that read the attribute off whatever container it was handed
 * would honour bytes the standard defines no meaning for. The embedder may also be NULL (an AUXILIARY navigable
 * has no container element at all), which is the same arm: the empty string.
 *
 * IT RETURNS BORROWED, NEVER-NULL BYTES, and both properties are load-bearing. The answer is always one of
 * Referrer Policy §3's nine keywords, which are string literals in core/html/referrer_policy_attribute.c's
 * table, so there is nothing to free — and a caller that had to free it would be a caller whose "" and whose
 * NULL are two spellings of one state, which is precisely the hole a default gets filled into. */
const char *iframe_element_referrer_policy(JSValueConst embedder)
{
    lxb_dom_node_t *n;

    /* §7.1.6 takes "an element-or-null embedder", and an auxiliary navigable's is null. */
    if (!JS_IsObject(embedder)) return "";
    n = node_of(embedder);
    if (!iframe_element_is(n)) return "";                                       /* STEP 2 */
    return referrer_policy_attribute_keyword(lxb_dom_interface_element(n));     /* STEP 1 */
}

/* This element's navigable IN THIS FLOW, or JS_UNDEFINED. */
JSValue iframe_navigable(JSContext *ctx, JSValueConst wrap)
{
    JSValue v;
    if (JS_GetOwnSlot(ctx, &v, wrap, g_atom_navigable) <= 0) return JS_UNDEFINED;
    return v;
}

bool iframe_has_navigable(JSContext *ctx, JSValueConst wrap)
{
    JSValue v = iframe_navigable(ctx, wrap);
    bool had = !JS_IsUndefined(v);
    JS_FreeValue(ctx, v);
    return had;
}

/* HTML §4.8.5 "The `iframe` element"'s `srcdoc`, ASKED AS A PRESENCE TEST AND NEVER FOR ITS BYTES — the
 * question that decides WHICH arm of process-the-iframe-attributes a frame takes, and therefore the question
 * every destination in this file owes BEFORE it reads `src`.
 *
 * WHY IT IS A FUNCTION WITH THREE CALLERS AND NOT AN `if` AT EACH OF THEM. §4.8.5 asks it three times, and the
 * three are three different algorithms: its two triggers — "Whenever an `iframe` element with a non-null
 * content navigable has its `srcdoc` attribute set, changed, or removed, the user agent must process the iframe
 * attributes. Similarly, whenever an `iframe` element with a non-null content navigable but with no `srcdoc`
 * attribute specified has its `src` attribute set, changed, or removed, the user agent must process the iframe
 * attributes." — and process-the-iframe-attributes' own step 1. A second correct spelling of one question is
 * the shape that drifts, and this file had two: iframe_attr_changed carried its own copy while
 * iframe_create_navigable asked nothing at all, so the file stated the precedence rule at one site and broke
 * it at the other.
 *
 * IT IS A PRESENCE TEST OVER THE VALUE, which is iframe_attr_changed's own stated reason and the reason that
 * site is routed here rather than left standing: a frame whose `srcdoc` a flow tainted still HAS a srcdoc, and
 * stringifying it merely to learn that it is there would de-taint it in core/dom/element.c's bytes accessor —
 * one attribute away from the read this file was called about, naming a capability no caller of this predicate
 * needs. element_attr_get_value is the DOM chokepoint, so the answer is the RUNNING FLOW's: an arm that wrote
 * `srcdoc` and an arm that did not take different arms of §4.8.5, which is the same per-flow reason `src`,
 * `name` and `sandbox` are read through it. */
static bool iframe_has_srcdoc(JSContext *ctx, JSValueConst wrap)
{
    JSValue v = element_attr_get_value(ctx, wrap, "srcdoc");
    bool present = !JS_IsNull(v) && !JS_IsException(v);

    JS_FreeValue(ctx, v);
    return present;
}

/* HTML §4.8.5's process-the-iframe-attributes STEP 1's VALUE — "Navigate to the srcdoc resource: Navigate an
 * iframe or frame given element, about:srcdoc, the empty string, and THE VALUE OF ELEMENT'S SRCDOC ATTRIBUTE.
 * The resulting Document must be considered an iframe srcdoc document."
 *
 * WHAT STOOD HERE WAS A CRASH NAMING THIS ROUTE, AND ITS OWN NEXT-DIFF CLAUSE SAID THE CRASH GOES WITH IT. It
 * named five things to build — a document resource on navigable_create, on navigable_load_enqueue's job, into
 * the Document creation's body, the create's `about:` no-load guard admitting a destination that carries one, and
 * §4.8.5's first trigger at iframe_attr_changed — and all five are now here. What it was right about and worth
 * keeping is the DEFECT it replaced, because the wrong answer is the intuitive one: §4.8.5 states the precedence
 * in its own prose — "If the `src` attribute and the `srcdoc` attribute are both specified together, the
 * `srcdoc` attribute takes priority. This allows authors to provide a fallback URL for legacy user agents that
 * do not support the `srcdoc` attribute." — so `<iframe srcdoc="…" src="/a">` loaded `/a`, which is the one
 * address a browser never fetches for that element. That was worse than an empty frame twice over: the Document
 * was the wrong Document, and the REQUEST was one no session makes, so a learned endpoint out of it is
 * CLAUDE.md §A-REQUEST-CARRIES-THE-PROVENANCE's plausible fabrication with a fetch behind it.
 *
 * THE VALUE IS THE DOCUMENT, WHICH IS WHY THIS READS BYTES WHERE iframe_has_srcdoc DELIBERATELY DOES NOT. That
 * predicate answers WHICH ARM §4.8.5 takes and must not stringify a value to do it; this function is the arm
 * itself, and §7.4.5 "Populating a session history entry"'s create-navigation-params-from-a-srcdoc-resource
 * makes a response body out of exactly these bytes ("body the UTF-8 encoding of documentResource, as a body").
 * So the two callers are two questions over one attribute, and the presence test is the cheap one on purpose.
 *
 * READ THROUGH THE DOM CHOKEPOINT like every other attribute in this file, so the answer is the RUNNING FLOW's:
 * an arm that wrote `srcdoc` and an arm that wrote a different one frame two different documents, which is how
 * §4.8.5's markup becomes per-flow with nothing here having to capture anything.
 *
 * Answers OWNED bytes, and NEVER NULL — its caller has already asked iframe_has_srcdoc, and `<iframe srcdoc="">`
 * is a specified attribute whose value is the EMPTY DOCUMENT rather than an absent resource. */
static char *iframe_srcdoc_resource(JSContext *ctx, JSValueConst wrap, const char *algorithm)
{
    JSValue v = element_attr_get_value(ctx, wrap, "srcdoc");
    const char *c;
    char *out;

    DCHECK(algorithm != NULL, "§4.8.5's `srcdoc` was read for a document resource by a caller that did not name "
                              "the algorithm reading it — step 1 is reached from the post-connection steps and "
                              "from both of §4.8.5's attribute-change triggers, and the assert below is the "
                              "only place that difference is visible");
    DCHECK(!JS_IsNull(v) && !JS_IsException(v),
           "§4.8.5's step 1 read the `srcdoc` attribute of an `<iframe>` that does not have one — every caller "
           "reaches this through iframe_has_srcdoc, which is the same presence test the standard's own \"if "
           "element's srcdoc attribute is specified\" is, so an absent value here means an arm was taken on an "
           "answer that has since changed");
#if APICLIENT_DEV
    if (concolic_is(v)) {
        const char *sh = concolic_shape_c(v);

        DCHECK(sh != NULL,
               "an unknown reached §4.8.5's `srcdoc` with no display shape — the shape is the only thing this "
               "site can say about a document it cannot know, and a value that has lost it names neither the "
               "frame whose markup came from outside nor the source it came from");
        DFAILF("%s read an `<iframe>`'s `srcdoc` and it holds UNKNOWN EXTERNAL INPUT `%s`. This value is not an "
               "address, it is the DOCUMENT: §7.4.5 \"Populating a session history entry\"'s create navigation "
               "params from a srcdoc resource makes a response body out of it and §7.5.2 \"Loading HTML "
               "documents\" parses it, so a page that writes `frame.srcdoc = <attacker input>` is naming a whole "
               "child Document whose MARKUP this engine cannot represent. DO NOT COERCE IT: ToString has no "
               "concolic semantics and the bytes it would produce are a document the run did not observe, which "
               "would report a sink inside that frame as concrete and de-taint the one source that reached it. "
               "BUILD: a child Document PARSED FROM A CONCOLIC RESOURCE, so the tree construction that consumes "
               "these bytes forks where the markup is unknown and a sink inside the frame carries the taint out "
               "— which is the mXSS surface §@S's re-serialization half is about, arriving through an element "
               "instead of through `innerHTML`. THE RECEIVING HALF IS THE PARSE and it is core/loader's, not "
               "this file's: navigable_load_enqueue already carries this value to the load job as a JSValue, so "
               "what is missing is a tokenizer that takes one", algorithm, sh);
    }
#endif
    c = JS_ToCString(ctx, v);
    /* FATAL RATHER THAN AN EMPTY DOCUMENT, for the reason iframe_src_destination's own conversion is: two
       things reach here — OOM, and a RELEASE build where the arm above is compiled out and a concolic's
       ToString throws — and the second is precisely the case that must not be swallowed into a frame that
       silently shows nothing with a throw still pending. */
    CHECK(c != NULL,
          "§4.8.5's `srcdoc` would not convert to bytes: either the allocation failed, or this is a release "
          "build and the attribute holds unknown external input, whose ToString has no concolic semantics — a "
          "dev build names the capability to build at the arm above this line");
    out = reclaim_strdup(c);
    CHECK(out != NULL, "§4.8.5: OOM copying an `<iframe>`'s document resource");
    JS_FreeCString(ctx, c);
    JS_FreeValue(ctx, v);
    return out;
}

/* HTML §4.8.5 "The `iframe` element"'s `src`, READ AS THE VALUE IT IS BEFORE IT IS ASKED FOR BYTES — the one
 * gate both of this file's DESTINATIONS pass through.
 *
 * WHY IT IS A FUNCTION WITH TWO CALLERS AND NOT AN `if` AT EACH OF THEM. Two entries here build a destination
 * out of this one attribute. One is the shared attribute processing steps for `iframe` and `frame` elements'
 * step 2 — "let maybeURL be the result of ENCODING-PARSING A URL given that attribute's value, relative to
 * element's node document" — which is what an attribute WRITE navigates an existing content navigable to. The
 * other is iframe_create_navigable, and its `src` read is THIS ENGINE'S rather than the standard's: the iframe
 * HTML element post-connection steps are FOUR steps, of which step 3 is "create a new child navigable for
 * insertedNode" (HTML §7.3.1.3 "Child navigables", which takes no url and navigates nothing) and step 4 is
 * "process the iframe attributes for insertedNode, with initialInsertion set to true", and navigable_create
 * FOLDS that navigate into the create — the fold iframe_process_attributes' own `initial_insertion` test
 * exists to compensate for. THE NUMBERS WERE 2 AND 3 UNDER THE WORD "THREE", which is an off-by-one over a
 * whole algorithm rather than a typo: the steps open with "If insertedNode's node document's browsing context
 * is null, then return" and continue with the `sandbox` parse, so every later number shifts and a reader
 * checking the create against "step 2" is handed the sandboxing directive. So the
 * two reads are two algorithms in the standard and two callers here for the same reason, and each names its
 * own at the call. An entry that skipped the question would not report a missing capability — it would report
 * core/dom/element.c's BYTES accessor failing on a value that accessor should never have been shown, which is
 * CLAUDE.md §A-QUESTION-SOME-ENTRIES-ASK's crash landing in the wrong file.
 *
 * AND THAT ACCESSOR'S REMEDY IS WRONG FOR THIS FILE, which is the whole reason the question is asked here
 * rather than left to it. element_attr_get tells a site to "read it with element_attr_get_value and carry the
 * value", and that is right for a component that can HOLD a JSValue — core/html/hyperlink.c takes the value
 * and makes its own §4.6.5 assertion over it. There is nothing here to carry it TO: navigable_create and
 * navigable_navigate both take a `const char *`, so a value read and not converted is converted one line
 * later or dropped. What is missing is not the read. It is the DESTINATION, and it is the same capability
 * core/frame/navigable.c's §7.2.2.1 window-open residual names from the other side of the same gap.
 *
 * THE TWO ARMS ARE DIFFERENT CAPABILITIES RATHER THAN TWO SPELLINGS OF ONE, exactly as they are at
 * core/frame/history.c's §7.2.5 step 5. WITH AN EXAMPLE the run COMPUTED a real address by running the real
 * operations on real concretes (`"/embed/" + {reply}.id` ⇒ `/embed/8812`) — a page the bundle NAMES, which no
 * link exposes and no session reached, which is §What-the-tool-produces' whole subject. WITH NO EXAMPLE the
 * run does not know where this frame points, and §4.8.5's step 2 has nothing to encoding-parse; falling to its
 * step 1 `about:blank` would CHOOSE that arm silently, so a document reachable only through a computed `src`
 * would contribute nothing and the frame would be indistinguishable from an ordinary srcless one.
 *
 * IT DOES NOT TAKE THE EXAMPLE AND WRITE IT INTO THE BYTES. That collapses a value that is opaque-for-control-
 * flow to bare-concrete, so a later `frame.contentWindow.location.pathname.startsWith("/admin")` would be
 * DECIDED where it must FORK, and the arm would be gone with nothing to say so. It does not take the SHAPE
 * either: this string is fetched, over the person's own session, by the one chokepoint — a shape seeds an
 * address no server has and then the reply's fields are examples that shape the next endpoint.
 *
 * Answers OWNED bytes, or NULL for an attribute that is absent — §4.8.5 asks presence and value separately and
 * so must this, which is why an absent `src` and `src=""` do not arrive here as one answer. */
static char *iframe_src_destination(JSContext *ctx, JSValueConst wrap, const char *algorithm)
{
    JSValue v = element_attr_get_value(ctx, wrap, "src");
    const char *c;
    char *out = NULL;

    DCHECK(algorithm != NULL, "§4.8.5's `src` was read for a destination by a caller that did not name the "
                              "algorithm reading it — the two entries are two different steps of two different "
                              "sections and the assert below is the only place that difference is visible");
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK
    if (concolic_is(v)) {
        const char *sh = concolic_shape_c(v);
        JSValue ex = concolic_example(ctx, v);
        int has_example = !JS_IsUndefined(ex);

        JS_FreeValue(ctx, ex);
        DCHECK(sh != NULL,
               "an unknown reached §4.8.5's `src` with no display shape — the shape is the only thing this "
               "site can say about a destination it cannot know, and a value that has lost it names neither "
               "the frame that was pointed somewhere nor the source it was pointed there from");
        DFAILF("%s read an `<iframe>`'s `src` and it holds UNKNOWN EXTERNAL INPUT `%s`, and %s. This is the "
               "one gate both of this file's destinations pass through, and the value becomes an address this "
               "engine FETCHES. DO NOT COERCE IT AND DO NOT TAKE ITS SHAPE. %s",
               algorithm, sh,
               has_example ? "IT CARRIES A CONCRETE EXAMPLE, so the run computed a real address"
                           : "IT CARRIES NO EXAMPLE, so the run does not know where this frame points",
               has_example
                 ? "BUILD: a child navigable whose ADDRESS carries an EXAMPLE AND A DOMAIN, so the create's "
                   "load and §4.8.5's navigate take the computed address while a later read of that frame's "
                   "`location.pathname` still forks. Writing the bare example into the bytes below instead "
                   "collapses an opaque-for-control-flow value to bare-concrete and silently deletes that arm. "
                   "It is the same capability core/frame/navigable.c's §7.2.2.1 residual names for "
                   "`window.open`, reached from the element side. THE DOCUMENT HALF ALREADY EXISTS AND MUST "
                   "NOT BE REBUILT: core/dom/document.h's document_set_url takes a VALUE, document_url_value "
                   "answers with one, and document_address_example is the one place a value is spent for its "
                   "bytes — §7.2.5's `pushState` arrives through it today. WHAT IS MISSING HERE IS THE ROUTE "
                   "TO IT: this function answers OWNED BYTES and navigable_create takes a `const char *src`, "
                   "so the value is destroyed at this line and again at that signature. Carry it through both "
                   "— destination as a value, the loader spending it for its fetch and handing the same value "
                   "to the child Document's install — and this crash goes with them."
                 : "BUILD: the child navigable whose DESTINATION IS UNKNOWN. §4.8.5's shared attribute "
                   "processing steps step 2 encoding-parses \"that attribute's value\" and there is no value "
                   "to parse; taking step 1's about:blank instead would choose that arm silently, and the "
                   "frame would then be indistinguishable from a srcless one.");
    }
#endif
    if (!JS_IsNull(v) && !JS_IsException(v)) {
        c = JS_ToCString(ctx, v);
        /* FATAL RATHER THAN "THE ATTRIBUTE IS ABSENT", which is what core/dom/element.c's bytes accessor
           answers here and is the concealment CLAUDE.md §A-FIELD-A-CONSUMER-DEFAULTS names: a frame silently
           left at about:blank with a throw still pending, and a destination gone with nothing saying so. Two
           things reach it — OOM, and a RELEASE build where the arm above is compiled out and a concolic's
           ToString throws — and the second is precisely the case that must not be swallowed. */
        CHECK(c != NULL,
              "§4.8.5's `src` would not convert to bytes: either the allocation failed, or this is a release "
              "build and the attribute holds unknown external input, whose ToString has no concolic semantics "
              "— a dev build names the capability to build at the arm above this line");
        out = reclaim_strdup(c);
        CHECK(out != NULL, "§4.8.5: OOM copying an `<iframe>`'s destination");
        JS_FreeCString(ctx, c);
    }
    JS_FreeValue(ctx, v);
    return out;
}

void iframe_create_navigable(JSContext *ctx, JSValueConst wrap)
{
    char *src, *name, *sandbox;
    /* §4.8.5 step 1's DOCUMENT RESOURCE — the frame's own markup, which rides beside the address rather than
       inside it (navigable.h states why). NULL on the `Otherwise` arm. */
    char *resource = NULL;
    SandboxFlags iframe_flags;
    JSValue proxy;
    /* §4.8.5's process-the-iframe-attributes STEP 1, ASKED BEFORE STEP 1's `Otherwise` READS `src` — which is
       the whole of what makes the two arms exclusive rather than one preferring the other. */
    bool srcdoc_wins;

    DCHECK(g_atom_navigable != JS_ATOM_NULL, "an iframe's navigable was created before iframe_init ran");
    DCHECK(JS_IsObject(wrap), "something that is not an element wrapper was given a child navigable");
    if (iframe_has_navigable(ctx, wrap)) return;   /* this flow already has one */

    /* §4.8.5's "process the iframe attributes": `src` is the child's initial address, and an absent or empty
       one is the initial about:blank Document. `name` becomes the BROWSING CONTEXT's name — which is why
       renaming the window later leaves the attribute alone, and why removing the frame empties the name while
       the attribute keeps its value. Both are read through the DOM chokepoint so the read stays in the running
       flow's delta — a flow that set `src` and a sibling that did not create different children, which is the
       whole reason the navigable is per-flow. */
    /* STEP 1 FIRST, AND IT DECIDES WHETHER `src` IS READ AT ALL. Reading `src` unconditionally was not merely
       a wasted read: iframe_src_destination is the gate that names an UNKNOWN destination, so a frame carrying
       both attributes reported a capability owed for an address §4.8.5 says this element never loads — and in
       release it loaded that address. Skipping the read on this arm is the standard's `Otherwise` and not an
       optimisation. */
    srcdoc_wins = iframe_has_srcdoc(ctx, wrap);
    if (srcdoc_wins) {
        /* §4.8.5 STEP 1's OWN DESTINATION, WHICH IS FOUR LITERAL WORDS AND NOT A PARSE OF ANYTHING. "Navigate an
           iframe or frame given element, ABOUT:SRCDOC, the empty string, and the value of element's srcdoc
           attribute" — the address names the CONSTRUCTOR §7.4.5 builds the response with and the resource is the
           document, which is why neither is derivable from the other. Nothing here encoding-parses a URL: step
           2's parse belongs to the `Otherwise` arm and there is no `src` on this one. */
        resource = iframe_srcdoc_resource(ctx, wrap,
                                          "HTML §4.8.5 \"The `iframe` element\"'s iframe HTML element "
                                          "post-connection steps step 4, \"process the iframe attributes for "
                                          "insertedNode, with initialInsertion set to true\", into which this "
                                          "engine folds step 3's create");
        src = reclaim_strdup("about:srcdoc");
        CHECK(src != NULL, "§4.8.5: OOM naming step 1's destination");
    } else {
        src = iframe_src_destination(ctx, wrap,
                                     "HTML §4.8.5 \"The `iframe` element\"'s iframe HTML element "
                                     "post-connection steps step 3, \"create a new child navigable for "
                                     "insertedNode\" (HTML §7.3.1.3 \"Child navigables\"), into which this "
                                     "engine folds step 4's navigate");
    }
    name = element_attr_get(ctx, wrap, "name");
    /* §7.1.5's IFRAME SANDBOXING FLAG SET: "every iframe element has an iframe sandboxing flag set … which
       flags in it are set at any particular time is determined by the iframe element's sandbox attribute."
       AN ABSENT ATTRIBUTE IS AN EMPTY SET AND `sandbox=""` IS NEARLY THE WHOLE SET, which is why the presence
       of the attribute and its value are two different questions and only the read can tell them apart —
       element_attr_get answers NULL for the first and "" for the second, and collapsing them would make
       `<iframe sandbox>` (the most restrictive form there is) mean nothing at all.
       READ THROUGH THE DOM CHOKEPOINT like `src` and `name` beside it, so the value is the RUNNING FLOW's:
       an arm that wrote `sandbox` and an arm that did not create two children with two flag sets, which is
       the whole of how §7.1.5's set becomes per-flow without anything having to capture the set itself. */
    sandbox = element_attr_get(ctx, wrap, "sandbox");
    iframe_flags = sandbox ? sandbox_parse_directive(sandbox, strlen(sandbox)) : 0;
    /* §7.3.1.3 "Child navigables": "To create a new child navigable, given an element element" — THIS element,
       handed over rather than looked up, because the container link the create makes is a link back to it and
       §7.2.2.4's `frameElement` is the read that follows it. The slot written below is the same link's other
       half; they are one step of one algorithm and both are written here. */
    /* §4.8.5's navigate an iframe or frame takes the element's `referrerpolicy` state, which §7.1.6's iframe
       element referrer policy answers for an `iframe`. */
    proxy = navigable_create(ctx, src, name, true, NULL, iframe_flags, wrap, resource, /*post*/ NULL,
                             iframe_element_referrer_policy(wrap));
    /* §4.8.5 has no "did not parse" branch the way §7.4 does: an `<iframe src="::">` still has a navigable,
       holding the initial about:blank it was created with.
       NO RESOURCE ON THE RETRY, and that is a statement rather than a loss: this arm is reached only when the
       destination did not parse, and step 1's destination is the four literal words `about:srcdoc`. A resource
       here would ride an `about:blank` address, which the enqueue asserts against by name. */
    if (JS_IsUndefined(proxy))
        proxy = navigable_create(ctx, NULL, name, true, NULL, iframe_flags, wrap, /*documentResource*/ NULL,
                                 /*post*/ NULL,
                                 iframe_element_referrer_policy(wrap));
    free(resource);
    free(src);
    free(name);
    free(sandbox);
    DCHECK(!JS_IsUndefined(proxy), "an about:blank child navigable could not be created, which has no failing "
                                   "branch — its address needs no parse and its origin is this document's");
    /* WRITABLE, NOT CONFIGURABLE. The removing steps below CLEAR this slot, and a slot defined with no flags
       at all can be neither rewritten nor deleted — the destroy silently did nothing and a removed frame kept
       answering `contentWindow`. Non-configurable is deliberate: a page that guessed the name still cannot
       delete the navigable out from under the element. */
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_navigable, proxy, JS_PROP_WRITABLE);
}

/* HTML §4.8.5 "The iframe element" — the SHARED ATTRIBUTE PROCESSING STEPS FOR IFRAME AND FRAME ELEMENTS.
 * Answers the url as a serialized string (owned, never NULL) and, separately, whether it MATCHES about:blank —
 * the two facts the caller's two branches split on, so neither has to re-parse what this already parsed.
 *
 *   1. Let url be the URL record about:blank.
 *   2. If element has a src attribute specified, and its value is not the empty string: let maybeURL be the
 *      result of encoding-parsing a URL given that attribute's value, relative to element's node document. If
 *      maybeURL is not failure, then set url to maybeURL.
 *
 * BOTH SPELLINGS OF "NO ADDRESS" ANSWER about:blank AND THEY ARE DIFFERENT FACTS THE READ TELLS APART: an
 * ABSENT attribute and `src=""` are step 2's two disqualifiers, and element_attr_get answers NULL for the first
 * and "" for the second. A PARSE FAILURE also answers about:blank, and that is step 2's own wording rather than
 * a fallback — "if maybeURL is not failure, then set url" leaves url at step 1's about:blank, which is why
 * `<iframe src="::">` has a navigable holding the initial about:blank and gets this load event.
 * THE QUERY IS NOT PART OF THE RELATION. URL's "matches about:blank" tests the scheme, the opaque path, the
 * username, the password and a null host and says nothing about the query — which is precisely why the shared
 * steps carry step 4, "if url matches about:blank and initialInsertion is true, then perform the URL and
 * history update steps given element's content navigable's active document and url", for `about:blank?foo`.
 * STEP 4 IS NOT BUILT. Its effect is one member's value — §7.4.4's URL and history update steps write the child
 * Document's ADDRESS, so a frame at `src="about:blank?foo"` reports `about:blank` where a browser reports the
 * query. It is not a wrong BRANCH: the relation ignores the query, so every caller below takes the same arm it
 * would take with step 4 present, which is why building it is a change to the child's session history entry and
 * to nothing here.
 *
 * THE BASE IS "element's NODE DOCUMENT"'s, which is the realm the caller is standing in: core/dom/element.c's
 * tree-steps drain re-points `ctx` at document_realm_of(n) before running §4.2.3's steps, exactly so that a
 * `frame.contentDocument.body.appendChild(subframe)` resolves the subframe's `src` against the document it was
 * inserted into and not the one that performed the write.
 *
 * STEP 3 IS THE SELF-NESTING GUARD — "if the INCLUSIVE ANCESTOR NAVIGABLES of element's node navigable contains
 * a navigable whose active document's URL equals url with exclude fragments set to true, then return null" —
 * and it is the whole of why an `<iframe src>` pointing at its own page does not recurse until the heap is
 * gone. It is asked over the ANCESTOR chain and over ACTIVE DOCUMENT URLs, both of which this component can
 * reach, so it is built here rather than deferred: window_proxy_parent_navigable walks the chain and the
 * navigable's own realm answers its address. `exclude fragments` is url_serialize's second argument, which is
 * why the comparison is over serializations rather than over records.
 *
 * A NULL RESULT IS "DO NOTHING", NOT AN ERROR, and it is the ONE case the caller must not confuse with
 * about:blank: returning null means the whole of process-the-iframe-attributes returns, so neither the load
 * event steps nor the navigate runs. */
static bool iframe_shared_attribute_steps(JSContext *ctx, JSValueConst wrap, char **out_url, bool *out_blank)
{
    char *src = iframe_src_destination(ctx, wrap,
                                       "HTML §4.8.5 \"The `iframe` element\"'s shared attribute processing "
                                       "steps for `iframe` and `frame` elements, step 2's encoding-parse");
    UrlRecord base, rec;
    const char *base_url;
    bool have_base, parsed = false;
    JSValue nav, up;

    url_record_init(&rec);
    if (src && *src) {                                                                        /* STEP 2 */
        base_url = document_base_url(ctx);
        url_record_init(&base);
        have_base = base_url && *base_url && url_parse(&base, base_url, strlen(base_url), NULL);
        parsed = url_parse(&rec, src, strlen(src), have_base ? &base : NULL);
        url_record_free(&base);
    }
    free(src);
    if (!parsed) {                                                                            /* STEP 1 */
        url_record_free(&rec);
        *out_url = strdup("about:blank");
        CHECK(*out_url != NULL, "§4.8.5's shared attribute processing steps: OOM naming about:blank");
        *out_blank = true;
        return true;
    }
    *out_blank = url_matches_about(&rec, "blank", /*query_must_be_null*/ false);
    *out_url = url_serialize(&rec, /*exclude_fragment*/ false);
    url_record_free(&rec);
    CHECK(*out_url != NULL, "§4.8.5's shared attribute processing steps: a parsed url would not serialize");
    /* STEP 3 — the self-nesting guard, over the INCLUSIVE ancestor navigables. `wrap`'s node navigable is the
       one the element is IN, which is this realm's, and the walk is inclusive of it: a frame whose `src` is its
       own document's address is the commonest spelling of the recursion this step exists to stop. */
    if (*out_blank) return true;   /* about:blank is no document's address, so the walk can only answer no */
    /* The comparison operand, computed ONCE: `url` with its fragment excluded. Re-deriving it per ancestor
       would parse the same string N times and give the walk two places to disagree with itself. */
    {
        UrlRecord u;
        char *want;
        bool nested = false;

        url_record_init(&u);
        if (!url_parse(&u, *out_url, strlen(*out_url), NULL)) { url_record_free(&u); return true; }
        want = url_serialize(&u, /*exclude_fragment*/ true);
        url_record_free(&u);
        CHECK(want != NULL, "§4.8.5 step 3: a url that parsed would not serialize without its fragment");
        nav = JS_DupValue(ctx, document_window_proxy(ctx));
        while (!nested && window_proxy_is(nav)) {
            /* A navigable with no LOCAL active document answers nothing here, and cannot: an unmaterialized one
               holds the initial about:blank (never an address a non-blank `src` can equal, which the early
               return above already settled) and a PEER's document is not in this heap to be asked. Neither is a
               miss — window_proxy_realm would MATERIALIZE the first and crash on the second, so asking is what
               would be wrong. */
            if (window_proxy_materialized(nav) && !window_proxy_is_remote(nav) &&
                !window_proxy_destroyed(nav)) {
                const char *addr = document_url(window_proxy_realm(ctx, nav));
                UrlRecord a;

                url_record_init(&a);
                if (addr && *addr && url_parse(&a, addr, strlen(addr), NULL)) {
                    char *have = url_serialize(&a, /*exclude_fragment*/ true);
                    nested = have && !strcmp(have, want);
                    free(have);
                }
                url_record_free(&a);
            }
            up = window_proxy_parent_navigable(ctx, nav);
            JS_FreeValue(ctx, nav);
            nav = up;
        }
        JS_FreeValue(ctx, nav);
        free(want);
        if (nested) { free(*out_url); *out_url = NULL; return false; }
    }
    return true;
}

/* HTML §4.8.5's PROCESS THE IFRAME ATTRIBUTES — see html_iframe.h for why this exists and what depends on it.
 *
 * THE OTHERWISE BRANCH'S NAVIGATE IS RUN HERE FOR AN ATTRIBUTE CHANGE AND WAS ALREADY RUN FOR AN INSERTION,
 * and the second half of that is a fact about this engine's structure rather than a step skipped here. The
 * standard splits §4.8.5's post-connection steps in two — step 2 CREATES the navigable holding the initial
 * about:blank and step 3 NAVIGATES it — while navigable_create does both at once (its own
 * `if (strncmp(addr, "about:", 6) != 0)` is where §4.8.5's navigate is enqueued from). So on the INSERTION
 * path the navigate has happened by the time this runs and calling it again would be the DOUBLE LOAD
 * navigable_create carries a paragraph about; on the ATTRIBUTE-CHANGE path nothing has navigated and this is
 * the only caller there is. Undoing the fold is what would remove the `initial_insertion` test below — it is
 * the one line in this function that describes this engine rather than the standard.
 *
 * §7.4's `historyHandling` IS NOT CARRIED, and it is the one input of *navigate an iframe or frame* this call
 * cannot supply: step 2 is "if element's content navigable's active document is not COMPLETELY LOADED, then set
 * historyHandling to 'replace'", and navigable_navigate has no parameter for it because nothing below it does
 * either — the value would have to reach the session-history push through window_proxy_navigate. Its absence is
 * a session history entry too many for a frame navigated before its first document finished, which is the one
 * fact `assign_before_load.html` and `assign_after_load.html` exist as a PAIR to separate: one asserts
 * `history.length` unchanged and the other asserts it incremented, from the same navigation written twice. */
void iframe_process_attributes(JSContext *ctx, JSValueConst wrap, bool initial_insertion)
{
    char *url = NULL;
    bool blank = false;

    /* §4.8.5's own step 1 for the load event steps below is "Assert: element's content navigable is not null".
       Both callers reach this through a relation that names the navigable — the post-connection steps created
       it one step earlier, and the attribute change steps test for it before calling — so an element without
       one here means one of those two has come apart. */
    DCHECK(iframe_has_navigable(ctx, wrap),
           "§4.8.5's process the iframe attributes ran for an `<iframe>` with no content navigable in this "
           "flow — the post-connection steps create it in the step directly before this one and the attribute "
           "change steps ask for it by name, so one of those two is calling this without its own precondition");
    /* §4.8.5's STEP 1, WHICH IS THE WHOLE OF THIS ALGORITHM FOR A FRAME THAT HAS A `srcdoc`: "If element's
       srcdoc attribute is specified: … Navigate to the srcdoc resource: Navigate an iframe or frame given
       element, about:srcdoc, the empty string, and the value of element's srcdoc attribute." It is asked FIRST
       and the `Otherwise` below is the standard's own else — a frame carrying both attributes never reads its
       `src` at all, which is the precedence sentence §4.8.5 spells in prose beside the algorithm.
       LAZY LOADING IS NOT HERE. Step 1's first three sub-steps are the `loading=lazy` machinery ("if the will
       lazy load element steps given element return true: … set element's lazy load resumption steps to the rest
       of this algorithm starting with the step labeled navigate to the srcdoc resource"), and this engine has
       no intersection observer driving them, so it takes the eager path — which is what a browser does for
       `loading=eager` and for every frame in the viewport. Its absence is a frame that loads sooner than a
       browser's would, never one that does not load.
       THE FOLD, WHICH IS THE ONE LINE HERE THAT IS ABOUT THIS ENGINE rather than the standard, and it is the
       same fold the `Otherwise` arm carries below: navigable_create takes step 1's destination AND its resource,
       so on the INSERTION path this navigate has already been enqueued and running it again would load the
       document twice. */
    if (iframe_has_srcdoc(ctx, wrap)) {
        char *resource;
        JSValue nav;

        if (initial_insertion) return;
        resource = iframe_srcdoc_resource(ctx, wrap,
                                         "HTML §4.8.5 \"The `iframe` element\"'s process the iframe attributes "
                                         "step 1, \"navigate to the srcdoc resource\"");
        nav = iframe_navigable(ctx, wrap);
        JS_FreeValue(ctx, navigable_navigate(ctx, nav, "about:srcdoc", resource, /*post*/ NULL,
                                             iframe_element_referrer_policy(wrap)));
        JS_FreeValue(ctx, nav);
        free(resource);
        return;
    }
    if (!iframe_shared_attribute_steps(ctx, wrap, &url, &blank))
        return;                     /* step 3's null: the frame is nested in itself — do nothing at all */
    /* "If url matches about:blank and initialInsertion is true: Run the iframe load event steps given
       element. Return." */
    if (blank) {
        if (initial_insertion) iframe_run_load_event_steps(ctx, wrap);
        free(url);
        return;
    }
    /* THE FOLD, and the only line here that is about this engine: §7.3.1.3's create already enqueued this
       navigate when the element was inserted, so running it again would load the address twice. */
    if (initial_insertion) { free(url); return; }
    /* §4.8.5's NAVIGATE AN IFRAME OR FRAME, whose last step is §7.4's navigate proper — "navigate element's
       content navigable to url USING ELEMENT'S NODE DOCUMENT". `ctx` IS that document's realm (both callers
       arrive in it), which is what makes navigable_navigate resolve the address and take the policy container
       from the INITIATOR rather than from the frame being replaced. */
    {
        JSValue nav = iframe_navigable(ctx, wrap);
        /* NO DOCUMENT RESOURCE ON THIS ARM: §4.8.5's step 1 above owns the one navigation that has one, and
           this is its `Otherwise` — the frame has no `srcdoc` specified at all, which the branch above just
           established. */
        JS_FreeValue(ctx, navigable_navigate(ctx, nav, url, /*documentResource*/ NULL, /*post*/ NULL,
                                             iframe_element_referrer_policy(wrap)));
        JS_FreeValue(ctx, nav);
    }
    free(url);
}

/* HTML §4.8.5: "Similarly, whenever an `iframe` element with a non-null content navigable but with NO `srcdoc`
 * attribute specified has its `src` attribute set, changed, or removed, the user agent must process the iframe
 * attributes." One of §4.9's attribute change steps, registered on core/dom/element.c's element_attr_changed
 * beside the other four, and there rather than in a `src` setter for the reason they are: `frame.src = u`,
 * `frame.setAttribute("src", u)`, a `removeAttribute` and an `innerHTML` reparse are one write through one
 * chokepoint, and a per-caller notification would miss whichever spelling was added last.
 *
 * `initialInsertion` IS FALSE HERE — it defaults to false and this is not an insertion — which is exactly what
 * makes this reach the navigate instead of the load event steps. An `<iframe>` with a `src` in its MARKUP is
 * not this path at all: the parser's attributes are already on the element when the post-connection steps run.
 *
 * AND THE SENTENCE QUOTED ABOVE IS THE SECOND OF TWO, WHICH IS THE OTHER TRIGGER THIS FUNCTION OWES. §4.8.5
 * writes them as a pair and the first one is about the OTHER attribute: "Whenever an `iframe` element with a
 * non-null content navigable has its `srcdoc` attribute set, changed, or removed, the user agent must process
 * the iframe attributes. SIMILARLY, whenever an `iframe` element with a non-null content navigable but with no
 * `srcdoc` attribute specified has its `src` attribute set, changed, or removed, the user agent must process
 * the iframe attributes." A header that quotes from the word "Similarly" has quoted the half the code performs
 * and said nothing about the half it does not, which is the under-claim nobody finds by acting on it — a reader
 * who wants the srcdoc trigger reads this banner, sees the rule it names honoured, and never learns that
 * `frame.srcdoc = "…"` reaches nothing at all. BOTH NAMES ARRIVE HERE AND BOTH RUN THE SAME ALGORITHM, which
 * is what §4.8.5 says twice: the two triggers differ in their CONDITION and not in what they do, so the only
 * thing this function decides is whether the second trigger's extra clause is satisfied. Routing the srcdoc
 * name here used to be impossible for a reason that has retired with the arm it was about — process the iframe
 * attributes had no step 1, so it would have run the `Otherwise` arm and navigated to the `src` this attribute
 * takes priority over.
 *
 * THE THREE CONDITIONS ARE ASKED IN THE STANDARD'S OWN ORDER and each is a different fact. A non-null CONTENT
 * NAVIGABLE is what makes this a navigation rather than a write on a disconnected element — an `<iframe>` that
 * was never inserted has none, and setting its `src` navigates nothing in any browser. NO `srcdoc` SPECIFIED is
 * the standard's precedence rule and not an optimisation: a frame carrying both attributes is showing its
 * srcdoc, and a `src` write must not steal it — AND THAT SENTENCE WAS TRUE OF THE STANDARD AND FALSE OF THIS
 * ENGINE, which is why the create above now crashes rather than falling through: nothing here ever loaded a
 * srcdoc, so this return was preserving an EMPTY about:blank on the belief that a srcdoc was being shown. And
 * the attribute is the HTML namespace's — a `foo:src` is a different attribute entirely. */
void iframe_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSValue wrap;
    bool is_srcdoc;

    if (ns && *ns) return;
    DCHECK(local != NULL, "§4.8.5 was asked about an attribute change with no attribute name");
    if (!iframe_element_is(n)) return;
    is_srcdoc = strcmp(local, "srcdoc") == 0;
    if (!is_srcdoc && strcmp(local, "src")) return;
    wrap = node_wrap(ctx, n);
    /* BOTH TRIGGERS OPEN ON THE SAME CONDITION — "an `iframe` element with a NON-NULL CONTENT NAVIGABLE" — so
       it is asked once, ahead of the split, rather than twice inside it. */
    if (!iframe_has_navigable(ctx, wrap)) { JS_FreeValue(ctx, wrap); return; }
    /* "NO `srcdoc` ATTRIBUTE SPECIFIED" — the SECOND trigger's own condition and the only clause that separates
       the two, asked through the one predicate §4.8.5 asks it with everywhere in this file (iframe_has_srcdoc
       states why it is a presence test over the VALUE, and why a second spelling of it here is what let the
       create above disagree with this site). The FIRST trigger carries no such clause: a `srcdoc` write is
       processed whatever else the element has, which is the precedence rule from the other side.
       A REMOVAL IS A CHANGE AND TAKES THE `Otherwise` ARM, which is the standard's own answer and not a special
       case here: `removeAttribute("srcdoc")` fires the first trigger, and by the time the algorithm asks its
       step 1 the attribute is gone — so the frame navigates to its `src`, or to `about:blank` when it has
       none. */
    if (!is_srcdoc && iframe_has_srcdoc(ctx, wrap)) { JS_FreeValue(ctx, wrap); return; }
    iframe_process_attributes(ctx, wrap, /*initialInsertion*/ false);
    JS_FreeValue(ctx, wrap);
}

/* §4.8.5's REMOVING STEPS: an <iframe> that leaves a document runs §7.3.1.6 "Navigable destruction"'s DESTROY
   A CHILD NAVIGABLE over the navigable it contained. The container's half is SYNCHRONOUS and the document's
   half is a JOB, which is the spec's own split and is why this used to be wrong: the element loses its
   navigable on this line (step 3, so `contentWindow` is null from here on), while step 5's destruction of the
   active document and everything under it is queued — it disentangles that document's ports, drops its
   queued tasks and only then nulls its browsing context, none of which can happen inside a tree mutation.
   WHAT WAS HERE INSTEAD WAS ONE BYTE. Setting `closed` on the proxy announced a destruction that had not
   happened and never would: the child's Document, its Window, its realm, its queued tasks and its whole
   subtree were left exactly as they were, and the announcement is what made that invisible. The proxy a page
   is still holding does stay the same object and does end up reporting `closed` — a WindowProxy outlives the
   navigable it named — but it reports it because the destruction ran, not instead of it.
   AND THE STEPS RUN IN THE STANDARD'S ORDER NOW, WHICH IS THE OTHER HALF OF THAT SPLIT. This ran step 5's
   enqueue before step 3's slot clear and called the pair "steps 4-5" while performing neither 3 nor 4 in place
   — a claim about the algorithm that no reader could check against the code, since the numbers named steps the
   body did not contain. Step 4 is now here, between them, where §7.3.1.6 puts it. */
void iframe_destroy_navigable(JSContext *ctx, JSValueConst wrap)
{
    JSValue proxy = iframe_navigable(ctx, wrap);   /* step 1: navigable is container's content navigable */

    if (JS_IsUndefined(proxy)) return;   /* this flow never had one — destroy-a-child-navigable step 2 */
    /* STEP 3: "set container's content navigable to null", BEFORE steps 4 and 5 read the navigable — which they
       do through the reference taken above, not through the container, so the order the standard writes is the
       order that runs.
       CLEARED, not deleted: the slot is non-configurable so it cannot be deleted, and it does not need to be —
       an empty slot is what "this element has no navigable" means everywhere it is read. It is an ordinary
       property write on the wrapper, so the heap COW delta isolates it: a sibling arm that never removed the
       element still sees the frame it knew. */
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_navigable, JS_UNDEFINED, JS_PROP_WRITABLE);
    /* STEP 4: "INFORM THE NAVIGATION API ABOUT CHILD NAVIGABLE DESTRUCTION given navigable" — §7.2.6.8's
       algorithm, run in the CHILD's realm because every one of its steps is written over the navigable being
       destroyed and not over the container (core/frame/navigation_abort.h).
       WHICH NAVIGABLES HAVE A REALM TO ASK IS TWO FACTS BEHIND ONE PREDICATE, and both are answers rather than
       skips. An UNMATERIALIZED navigable holds the initial about:blank Document §7.4 created it with and no
       script has ever run in it, so it has no ongoing navigate event and no traversal tracker — and asking for
       its realm would BUILD one in order to abort nothing. A navigable whose active document is a PEER
       INSTANCE's has no realm here either, and its step 4 is the peer's to run for the same reason its unload
       listeners are: that case is not silently skipped, it CRASHES BY NAME one line below, where
       document_lifecycle.c's descend_enqueue states the cross-instance route this whole destruction needs. */
    if (window_proxy_materialized(proxy))
        navigation_abort_child_destroyed(window_proxy_realm(ctx, proxy));
    /* STEP 5: destroy a document and its descendants given navigable's active document — the JOB half.
       STEPS 6-8 ALL REST ON THE PARENT DOCUMENT STATE'S NESTED HISTORIES: 6 and 7 remove the one whose id is
       this navigable's, and 8's update-for-navigable-creation/destruction applies the traversable's current
       history step, whose walk is over those same lists. Nothing in this build ever appends one — the append
       belongs to §7.3.1.3 "Child navigables"' create-a-new-child-navigable — and core/frame/session_history.c
       crashes by name at the read that wants it, which is where that whole structure arrives. Removing an entry
       from a list nobody builds is not a step this can perform early. STEP 9 is WebDriver BiDi. */
    document_lifecycle_destroy_child(ctx, proxy);
    JS_FreeValue(ctx, proxy);
}

/* HTML §4.8.5's IFRAME LOAD EVENT STEPS. Seven steps in the standard; five of them are one pair of flags and a
 * resource-timing entry, and what is here is the two that this engine can state:
 *
 *   1. Assert: element's content navigable is not null.
 *   2. Let childDocument be element's content navigable's active document.
 *   3. If childDocument has its MUTE IFRAME LOAD flag set, then return.
 *   4. [resource timing]
 *   5. Set childDocument's IFRAME LOAD IN PROGRESS flag.
 *   6. Fire an event named `load` at element.
 *   7. Unset childDocument's iframe load in progress flag.
 *
 * THE TWO FLAGS ARE ONE PAIR WITH §8.4.1's DOCUMENT OPEN STEPS AND LAND WITH THEM, not before. They form a
 * closed loop with exactly one participant outside this algorithm: §8.4.1's "opening the input stream" is the
 * only reader of `iframe load in progress` and the only writer of `mute iframe load`, and this algorithm is the
 * only writer of the first and the only reader of the second. So building either one here alone produces
 * precisely the two defects CLAUDE.md names as a matched pair — a field written by this engine and read by
 * nothing, and a field read by this engine and written by nothing, the second of which a page cannot tell from
 * a flag that is simply always clear. `document.open()` is what closes the loop, and it closes both halves in
 * the same diff or neither. Until then step 3 cannot be reached with a set flag by any program, so its absence
 * changes no answer; what would change an answer is a `false` invented for it here.
 *
 * IT IS A QUEUED FIRE, WHICH IS §7.5.8's OWN WORD AND IS NOT §4.8.5's. §7.5.8 queues an ELEMENT TASK on the
 * DOM manipulation task source, so for a Document a navigation produced the dispatch belongs to the event loop
 * and not to the line that finished the load — event_target_fire is that enqueue, and the listener body is
 * then an ordinary call-root flow, preemptible and parkable like every other program, which a C activation
 * could not host. §4.8.5's initial-insertion caller reaches the same enqueue, and WHETHER THAT IS RIGHT IS A
 * QUESTION THE STANDARD AND THE CORPUS ANSWER DIFFERENTLY, so it is recorded rather than decided here: §7.5.8's
 * note calls this fire "a SYNCHRONOUS load event", while html/browsers/the-window-object/
 * window-reuse-in-nested-browsing-contexts.tentative.html asserts in its own comment that "the task to perform
 * the iframe load event steps should still be QUEUED" and FAILS a browser that has already fired by the next
 * line — and that file says of itself that it is outdated. The two differ in exactly one program, a listener
 * registered on the line AFTER the append, and the way to settle it is to run that file rather than to pick a
 * sentence. If it turns out to be the note, the cost is the flow base: a synchronous dispatch from inside the
 * tree-steps drain would run a page's listener under a C activation, which is the one thing this seam may not
 * do, so the drain itself would have to deliver it at the node before it yields.
 *
 * `load` AT AN ELEMENT DOES NOT BUBBLE. DOM's "fire an event named e at target" with no initialisation is
 * bubbles false and cancelable false, and this is the one `load` in the engine that is not the Window's — the
 * Window's is §13.2.7 step 9.5 and carries a legacy target override this one has no business with. */
void iframe_run_load_event_steps(JSContext *ctx, JSValueConst wrap)
{
    /* STEP 1, and it is an assert in the standard's own word. Either caller reached this element through a
       relation that names the navigable: §7.5.8 asked a NAVIGABLE for its container, and §4.8.5's process the
       iframe attributes ran one step after the create. So an element that answers as a container while holding
       no content navigable means the two halves of §7.3.1.3's relation disagree, which is the one state
       window_proxy_container's read-the-forward-slot-back construction exists to make impossible. */
    DCHECK(iframe_has_navigable(ctx, wrap),
           "§4.8.5's iframe load event steps step 1 asserts the element's content navigable is not null, and "
           "this one has none in the running flow — §7.5.8 named this element as its document's navigable's "
           "container, so the container link and the content-navigable slot are naming each other in only one "
           "direction");
    /* NO TASK SOURCE: step 6 is a BARE "Fire an event named load at element" — §4.8.5's iframe load event
       steps queue nothing, so this engine's queued reach is a divergence core/events/event_target.h already
       names, and the positive no-source answer is what makes that divergence greppable. */
    event_target_fire(ctx, wrap, event_new(ctx, "load", /*bubbles*/ false, /*cancelable*/ false),
                      JS_UNDEFINED, TASK_SOURCE_NOT_A_TASK);                                      /* STEP 6 */
}

/* §4.8.5 FOR THE ELEMENTS THE PARSER INSERTED. A browser runs the insertion steps during tree construction, so
 * an `<iframe>` in the page's own markup has a navigable before the first script runs — `window.length` is 1 on
 * a document that never scripted anything. No document load in this engine reaches those steps — HTML §7.5.2
 * "Loading HTML documents"' Lexbor parse never reaches the DOM chokepoint, and §7.5.3 "Loading XML documents"'
 * parse reaches it and is refused at the record by core/dom/element.c's tree_steps_can_run, because the steps
 * run in the node's document's realm and this engine installs that realm after the parse — so the parsed
 * tree's iframes get their step here, once, when the document is installed. Everything a script appends
 * afterwards goes through the chokepoint and needs nothing from this.
 *
 * THE WALK IS SHADOW-INCLUDING, and the standard says so in a sentence of its own: §4.8.5's own note beside
 * these steps reads "Although iframes are processed while in a shadow tree, per the above, several other
 * aspects of their behavior are not well-defined with regards to shadow trees." Processed — so an `<iframe>`
 * inside a shadow tree gets its navigable, which is the same fact core/dom/element.c's chokepoint already acts
 * on for the script-inserted half (DOM §4.4's `isConnected` is stated over the SHADOW-INCLUDING root, so such
 * an element IS browsing-context connected and §4.2.3 insert step 7.7 reaches it). This entry ran the LIGHT
 * tree and therefore answered differently from the chokepoint for one shape — the one this walk exists for:
 * `<template shadowrootmode=open><iframe src=x></template>` in the page's own markup. document_install runs
 * declarative_shadow_parsed BEFORE this line, deliberately, so by now that `<iframe>` is in a shadow tree and
 * a `first_child`/`next`/`parent` walk cannot see it — it got no navigable, never loaded, never fired `load`,
 * had no `contentWindow`, and was absent from §7.3.1.5 "Related navigable collections"' descendant navigables,
 * while the identical markup written by a script got all of it. Its sibling walks in that same install
 * sequence — core/html/media_element.c's §4.8.11.2 sweep, html_image.c's, html_link.c's,
 * html_style_element.c's, event_handler_attribute.c's — are all shadow-including for this one reason, and this
 * was the entry that was not.
 *
 * IT IS NOT THE SAME QUESTION `child_navigables` BELOW ASKS, and the two walkers disagreeing is the correct
 * state rather than a leftover: that one is §7.3.1.5's DOCUMENT-TREE CHILD NAVIGABLES, which the same section
 * states over "all descendants of document that are navigable containers, in tree order" — light, deliberately,
 * one paragraph after stating descendant navigables over "all shadow-including descendants … in
 * shadow-including tree order". So a shadow-tree frame LOADS and is not counted by `window.length`, which is
 * exactly the under-specification §4.8.5's note is pointing at. */
void iframe_document_parsed(JSContext *ctx)
{
    lxb_dom_node_t *root = document_root_node(ctx), *n;

    for (n = root; n; n = shadow_root_next_in_shadow_including(ctx, n, root)) {
        if (iframe_element_is(n)) {
            JSValue w = node_wrap(ctx, n);
            iframe_create_navigable(ctx, w);
            /* §4.8.5's POST-CONNECTION STEP 3, which belongs to every entry that runs step 2 and not only to
               the chokepoint's. A `<iframe>` the PARSER inserted is one a browser ran the whole of these steps
               for during tree construction, so a page whose markup carries a srcless frame has already had its
               `load` by the time its first script runs — asking this question at one of the two entries and
               not the other is one capability wearing two names, and the entry that skipped it would report a
               frame that never loads while the other reports one that does. */
            iframe_process_attributes(ctx, w, /*initialInsertion*/ true);
            JS_FreeValue(ctx, w);
        }
    }
}

/* §7.2.2.2's DOCUMENT-TREE CHILD NAVIGABLES, in TREE ORDER — the set `window.length` counts and `window[i]`
 * indexes. It is a WALK, never a counter kept beside the tree: the set changes on every insertion, every
 * removal and every reparent, and a page reads `length` after doing all three. A count that a mutation forgot
 * to adjust is wrong in exactly the case the spec files test.
 *
 * IT IS PER-FLOW TWICE OVER, and both halves come for free. The TREE is per-flow (the DOM COW delta), so a
 * flow that appended a frame walks a document containing it and its sibling does not; and the NAVIGABLE is
 * per-flow (the wrapper slot), so an element that is in both flows' trees still only counts for the flow that
 * gave it one. That is why this asks iframe_has_navigable rather than counting <iframe> ELEMENTS: an element
 * whose navigable was destroyed is still in the tree until it is removed, and it is not a child navigable.
 *
 * THE WALK IS THE LIGHT TREE, AND THAT IS THE STANDARD'S OWN CHOICE RATHER THAN THIS FILE'S. §7.3.1.5 "Related
 * navigable collections" states two collections one after the other and spells them differently on purpose:
 * DESCENDANT NAVIGABLES take "a list of all shadow-including descendants of document that are navigable
 * containers, in shadow-including tree order", and DOCUMENT-TREE CHILD NAVIGABLES — the one §7.2.2.2 "Indexed
 * access on the Window object" states `length` and `window[i]` over — take "a list of all descendants of
 * document that are navigable containers, in tree order". The name says it too: document-TREE. So a frame the
 * page put in a shadow tree HAS a navigable (§4.8.5's post-connection steps run for it, which is what the
 * parsed-tree walk above and core/dom/element.c's chokepoint both do) and is NOT counted here, and the two
 * facts are consistent because they are answers to two questions. §4.8.5's own note names this as known
 * under-specification: "Although iframes are processed while in a shadow tree, per the above, several other
 * aspects of their behavior are not well-defined with regards to shadow trees."
 * RECORDED BECAUSE IT HAS ALREADY BEEN PREDICTED AS A BUG. a6724092 routed §6.6.2's focus-chain container walk
 * from the light-tree successor to the shadow-including one and handed over the prediction that this site
 * under-counts "by exactly the same mechanism"; it does not, and routing it would make `window.length` count a
 * frame no browser counts. Same walker, different question — which is the whole reason the classification is
 * made per site and not per spelling.
 *
 * `want` < 0 counts them all and returns JS_UNDEFINED; otherwise the nth is returned, or JS_UNDEFINED. */
static JSValue child_navigables(JSContext *ctx, int want, int *out_n)
{
    lxb_dom_node_t *root = document_root_node(ctx);
    lxb_dom_node_t *n;
    int seen = 0;

    if (out_n) *out_n = 0;
    for (n = root; n; n = node_next_in(n, root)) {
        if (iframe_element_is(n)) {
            JSValue w = node_wrap(ctx, n);
            JSValue nav = iframe_navigable(ctx, w);
            JS_FreeValue(ctx, w);
            if (!JS_IsUndefined(nav)) {
                if (want == seen) { if (out_n) *out_n = seen + 1; return nav; }
                seen++;
            }
            JS_FreeValue(ctx, nav);
        }
    }
    if (out_n) *out_n = seen;
    return JS_UNDEFINED;
}

int iframe_child_navigable_count(JSContext *ctx)
{
    int n = 0;
    JSValue v = child_navigables(ctx, -1, &n);
    JS_FreeValue(ctx, v);
    return n;
}

JSValue iframe_child_navigable(JSContext *ctx, int index)
{
    return index < 0 ? JS_UNDEFINED : child_navigables(ctx, index, NULL);
}

/* §4.8.5 `contentDocument`, and the read that made the cross-agent reference necessary. It is the child
 * navigable's ACTIVE DOCUMENT, filtered by §7.2.1's same-origin check — which is the whole of the spec's
 * text, because a browser has the two documents in one agent cluster and the answer is a pointer.
 *
 * HERE IT IS IN ANOTHER INSTANCE, so the flow SUSPENDS: the peer exports its `document` and answers with the
 * NAME of it, and this side resolves that name to the one reference for it. `contentDocument` is therefore a
 * step machine where `contentWindow` is a plain accessor — a WindowProxy names a NAVIGABLE, which this agent
 * created and knows, and a Document is the peer's object. */
/* WHERE THIS MACHINE RESTS, AS THE STANDARD NUMBERS IT. §4.8.5's getter is one sentence over §7.3.1.3 "Child
   navigables"' `content document`, whose four steps are: no content navigable → null; its active document;
   §7.2.1's same origin-domain filter; return it. Steps 1-3 are one stage — they are decided here, and no page
   code runs between them. Step 4 is its OWN stage whenever the document lives in another instance, because
   that answer arrives from a peer's scheduled turn and this flow is parked until it does; the resume point
   was a request handle being non-zero, which is a stage nothing could name.
   Same-origin in THIS agent the two documents are one heap, so step 4 is answered in the same turn and the
   machine never rests at the second stage — a suspend there would be observable, which makes it a fidelity bug
   rather than extra rigor. */
#define CONTENT_DOC_STAGES(X) \
    X(CONTENTDOC_RESOLVE, "HTML §4.8.5 contentDocument → §7.3.1.3 content document steps 1-3 (the content " \
                          "navigable's active document, filtered by §7.2.1's same origin-domain check)") \
    X(CONTENTDOC_ANSWER,  "HTML §7.3.1.3 content document step 4 (the answer, from the instance that holds " \
                          "the document)")
enum { IDL_STEP_STAGE_BASE(CONTENT_DOC_STAGES) CONTENT_DOC_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CONTENT_DOC_STEPS[] = { CONTENT_DOC_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { uint32_t req; } ContentDocState;

static void iframe_cd_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int iframe_content_document_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                        JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    ContentDocState *s = st;
    JSValueConst answer;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);

    if (hdr->stage == CONTENTDOC_RESOLVE) {
        JSValue nav = iframe_navigable(ctx, hdr->this_val);
        Flow *f = flow_running();
        char op[1024];
        int n;

        /* §4.8.5: no navigable, no document. */
        if (JS_IsUndefined(nav)) { *presult = JS_NULL; return JS_STEP_DONE; }
        /* §7.3.1.3 "Child navigables" STEP 2 CAN BIND NULL, and that is a DIFFERENT null from step 1's. Step 1
           is "container's content navigable is null" — §7.3.1.6's destroy-a-child-navigable clearing the slot,
           which is the line above. Step 2 is "let document be container's content navigable's ACTIVE DOCUMENT",
           and §7.5.10 step 7 nulls that for every document in a destroyed SUBTREE while leaving each inner
           container's slot exactly as it was: destroy-a-document-and-its-descendants destroys documents, and
           only the container the page removed ever has its content navigable cleared. So a page holding an
           `<iframe>` from inside a removed subtree reaches here with a navigable that has no active document,
           and step 4 returns that null. Without this the read would build one — a Document for a browsing
           context that is null — which is what window_proxy.c's proxy_realm now refuses outright. */
        if (window_proxy_destroyed(nav)) {
            JS_FreeValue(ctx, nav);
            *presult = JS_NULL;
            return JS_STEP_DONE;
        }
        /* §7.3.1.3's content document step 3 filters BEFORE asking: a cross-origin child's document is
           null, and asking the peer for it would both leak and suspend a flow on a question whose answer is
           already known. THE FILTER IS SAME ORIGIN-DOMAIN, which is §7.1.1's other algorithm and the one this
           step names. It is NOT the same answer as same origin: a child that has run §7.1.1.2's
           `document.domain` setter while this container has not is same origin with it and NOT same
           origin-domain, which is the
           standard's own fourth table row, and this line is what turns that into a null. */
        if (!window_proxy_same_origin_domain_of(ctx, nav)) {
            JS_FreeValue(ctx, nav);
            *presult = JS_NULL;
            return JS_STEP_DONE;
        }
        /* SAME-ORIGIN AND IN THIS AGENT: one heap, so the answer is the child realm's own `document` object and
           it is handed back in THIS turn. §4.8.5 is synchronous here — `frame.contentDocument.body` reads on
           the line after the append — so a suspend would be observable, which makes it a fidelity bug rather
           than extra rigor. It is also what the corpus does with the result: window_length.html appends a node
           THIS document created into that body, and afterwards `subframe.parentNode` is a node of the other
           document while the wrapper stays the same object. There is no message that carries that. */
        if (!window_proxy_is_remote(nav)) {
            JSContext *cctx = window_proxy_realm(ctx, nav);
            *presult = JS_DupValue(ctx, document_object(cctx));
            JS_FreeValue(ctx, nav);
            return JS_STEP_DONE;
        }
        /* AND A CROSS-INSTANCE CONTENT DOCUMENT HAS NO VERB — WHICH IS A DEFECT AT THIS LINE AND NOT AT THE
           PEER'S. §7.3.1.3's step 4 returns a DOCUMENT, and the record built below asks for it as though it
           were a §7.2.1 window member: `windowproxy.get … document`. §7.2.1.3.1 CrossOriginProperties ( O )
           does not list `document`, so the receiving instance CHECK-aborts inside remote_op_parse the moment
           this record arrives. THAT ABORT IS CORRECT AND IT IS UNREADABLE: remote_op_parse is ONE line shared
           by every cross-agent operation, in ANOTHER PROCESS, and its message can name neither
           `contentDocument`, nor this frame, nor the origin pair that reached it — CLAUDE.md's assert that
           names a remedy but not a site, with a process boundary standing between the two. So the crash is
           raised HERE, where all three are in hand.
           IT IS REACHED, BY §7.1.1 "Origins"' OWN TABLE RATHER THAN BY A CONTRIVANCE. Two documents on one
           host at DIFFERENT PORTS are not same origin — origin_same compares the port, so child_in_this_agent
           sent this child to an instance of its own — and they ARE same origin-domain once both have run
           §7.1.1.2's `document.domain` setter, because §7.1.1's step 2.1 compares SCHEME and DOMAIN and never
           looks at the port. That is the FIRST of the two disagreeing rows origin.c spells out above
           origin_same_origin_domain. Step 3's filter therefore passes and this arm runs.
           WHAT THE NEXT DIFF BUILDS IS THE VERB, AND NOT AN OBJECT HANDLE — the distinction matters because
           the CHECK this record currently dies on says the second, and the second already exists.
           core/frame/remote_object.c names an object TODAY (`o`/`f`/`c` as `<document>:<generation>:<id>`,
           minted by remote_object_export, which holds a reference so the export outlives every other), and
           remote_completion_encode layers a completion over it. So the ANSWER has a grammar and only the
           QUESTION does not. §7.3.1.3's content document must not borrow §7.2.1's verb either: it filters on
           same origin-DOMAIN rather than on §7.2.1.3.1's fixed list, and it yields the peer's Document rather
           than a window member, so it takes a ROW OF ITS OWN in remote_op.c's OPS table whose program runs
           §7.3.1.3 steps 2-4 in the instance that HOLDS the document.
           HOW ITS ABSENCE SHOWS: in dev, this DFAIL. In release it is compiled out, the record below goes on
           the wire unchanged, and the receiving instance takes remote_op_parse's CHECK — a whole agent lost,
           one process away, for an `iframe.contentDocument` read. */
        DFAIL("HTML §4.8.5 \"The iframe element\"' `contentDocument` reached §7.3.1.3 \"Child navigables\"' "
              "step 4 for a child navigable in ANOTHER INSTANCE. Step 3's filter is same origin-DOMAIN, which "
              "§7.1.1 \"Origins\" makes TRUE for two documents differing only in PORT once both have set "
              "`document.domain` (step 2.1 compares scheme and domain and never the port), while origin_same "
              "makes those same two documents different agents — so this arm is reachable and this is it. "
              "Step 4 returns a DOCUMENT and this seam carries no verb that asks for one: the record below "
              "spells the ask as `windowproxy.get … document`, §7.2.1.3.1 CrossOriginProperties ( O ) does "
              "not list `document`, and the PEER therefore CHECK-aborts in remote_op_parse — in another "
              "process, on a line every cross-agent operation shares, unable to name this read. BUILD THE "
              "VERB: a row of its own in remote_op.c's OPS table whose program runs §7.3.1.3 steps 2-4 in the "
              "instance holding the document and answers through remote_completion_encode over "
              "core/frame/remote_object.c's object name — that name already exists (remote_object_export), so "
              "what is missing is the QUESTION and not the ANSWER");
        DCHECK(f != NULL, "a cross-document read was issued outside a flow — there would be nothing to suspend");
        /* THE WORLD VECTOR IS world_serialize'S AND NOBODY ELSE'S (solver/world.h), and this site was the
           second spelling of it — the head written by hand, then a hand-rolled loop over world_ancestry. Two
           spellings are two peers materializing different segments for one flow, which is the reason that
           function exists; and this one ALSO had the exact failure its CHECK is there to prevent, twice over.
           `snprintf` returns the length it WOULD have written, so once the record filled `op` the accumulated
           `n` ran PAST `sizeof op` and `sizeof op - (size_t)n` UNDERFLOWED to a huge size_t — a write past the
           end of a stack buffer, reached by nothing louder than a deep enough frame tree or a long enough fork
           chain. The quiet half is the loop guard `n < (int)sizeof op`, which permitted a truncated ancestry
           to be SENT: a prefix makes the peer fork a more distant ancestor than the sender named and silently
           lose every write in between, which is world.h's stated reason for crashing rather than sending one. */
        {
            char *head = engine_record_head("windowproxy.get", world_doc_name(window_proxy_doc(nav)), f);

            n = snprintf(op, sizeof op, "%s", head);
            free(head);
        }
        CHECK(n > 0 && (size_t)n < sizeof op,
              "a cross-document read's head did not fit its record — a truncated record reaches no instance, and "
              "the asking flow parks on a question nothing will ever be asked");
        /* AND THE ADDRESSEE, WHICH THIS SITE OWES EVEN THOUGH ITS RECORD IS DEAD ON ARRIVAL. The DFAIL above
           is the dev answer and this line is the RELEASE one: compiled out, the record below goes on the wire
           and the peer parses it, so a record short of the transport's third field would take remote_op.c's
           own field-count CHECK — which is fatal in release — and lose a whole agent for an
           `iframe.contentDocument` read. Two grammars on one wire is the state a verb-less emitter creates if
           it is left behind by a grammar change, and it is worse than the gap it already has: the gap is one
           refusal this site names, and two grammars is every operation that instance is ever asked.
           IT IS ALWAYS UNADDRESSED, AND THAT IS A STATEMENT RATHER THAN A PLACEHOLDER. §7.3.1.3 "Child
           navigables"' step 4 yields a DOCUMENT and the verb it needs does not exist yet (the DFAIL above
           names it), so there is no answer this read can have taken from that peer and therefore no timeline
           of it this flow is in. When the verb is built it composes its own record through
           engine_flow_addressee like the two seams that already do. */
        n += snprintf(op + n, sizeof op - (size_t)n, "\t%s\tdocument", ENGINE_ADDRESSEE_NONE);
        CHECK((size_t)n < sizeof op,
              "a cross-document read's addressee and member did not fit its record — the peer would run a "
              "program for a TRUNCATED member, answering a different question as if it were this one");
        JS_FreeValue(ctx, nav);
        s->req = engine_host_request(ctx, op);
        hdr->stage = CONTENTDOC_ANSWER;
        return JS_STEP_YIELD;
    }
    DCHECK(hdr->stage == CONTENTDOC_ANSWER, "contentDocument resumed into a stage §7.3.1.3's content "
                                            "document does not have");
    DCHECK(s->req != 0, "contentDocument is parked on step 4 with no request outstanding — the stage says a "
                        "peer was asked and nothing was");
    if (!engine_host_answered(s->req, &answer))
        return JS_STEP_YIELD;
    /* A declined read (engine_host_declined): nobody asked the peer, and the member's type is `Document?`.
       Named residual. Not covered: an unknown Document, so the declined arm answers null, the type's one value
       buildable without the peer. Next diff builds: a lent-object unknown (remote_object.h) standing for the
       peer's Document. Absence shows as: a declined `contentDocument` read exploring only a page's null branch. */
    if (engine_host_declined(s->req)) {
        int completion;

        JS_FreeValue(ctx, engine_host_take(ctx, s->req, &completion));
        s->req = 0;
        *presult = JS_NULL;
        return JS_STEP_DONE;
    }
    /* The peer answered with a COMPLETION: §7.3.1.3's read runs the peer's own program, and a throw from it is
       raised here, at the `iframe.contentDocument` that parked. */
    {
        int r = engine_host_take_completion(ctx, s->req, presult);
        s->req = 0;
        return r;
    }
}

static const IdlStepDecl CONTENT_DOC_DECL = { iframe_content_document_step, sizeof(ContentDocState),
                                              iframe_cd_visit, NULL,
                                              "HTML §4.8.5 HTMLIFrameElement.contentDocument "
                                              "(over §7.3.1.3's content document)", CONTENT_DOC_STEPS };

/* §4.8.5 `contentWindow`: this flow's child navigable, or null when there is none. Reading THROUGH it is what
   suspends; this read does not, because the proxy is a local object naming a remote document. */
static JSValue js_iframe_content_window(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue v = iframe_navigable(ctx, this_val);
    (void)magic;
    if (JS_IsUndefined(v)) return JS_NULL;
    return v;
}

void iframe_init(JSContext *ctx)
{
    DCHECK(g_atom_navigable == JS_ATOM_NULL, "iframe_init ran twice — one instance is one document");
    g_atom_navigable = JS_NewAtom(ctx, "apiclientNavigable");
    CHECK(g_atom_navigable != JS_ATOM_NULL, "the iframe navigable slot could not be interned");
    agent_state_atom("html_iframe", &g_atom_navigable,
                     "§4.8.5's navigable slot name on an iframe's wrapper, and the declaration latch");
}

/* Declared once per AGENT, installed per realm — see hyperlink.c for why the split exists at all. */
static int g_content_doc_id = -1;

void iframe_declare(JSContext *ctx)
{
    g_content_doc_id = idl_getter_id_step(ctx, &CONTENT_DOC_DECL, 0);
}

void iframe_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_content_doc_id >= 0, "§4.8.5's members were installed before they were declared");
    idl_install_accessor(ctx, proto, "contentWindow", js_iframe_content_window, 0, -1);
    idl_install_accessor_step(ctx, proto, "contentDocument", g_content_doc_id, -1);
}

void iframe_free(JSRuntime *rt)
{
    JS_FreeAtomRT(rt, g_atom_navigable);
    g_atom_navigable = JS_ATOM_NULL;
}
