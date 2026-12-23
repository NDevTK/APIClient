/* INTERSECTION OBSERVER — §2.2's interface and §3.2's processing model. See intersection_observer.h for what
 * this is for, why delivery is a task and why every piece of state here is a JS value. */
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/css/syntax/token.h>
#include <lexbor/css/syntax/tokenizer.h>
#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/display_lock/display_lock.h"
#include "core/layout/layout_job.h"   /* the job the out-of-view question is read on */
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "core/events/report_exception.h"
#include "core/frame/viewport.h"
#include "core/frame/window_proxy.h"
#include "core/geometry/dom_rect.h"
#include "core/idl_args.h"
#include "core/intersection_observer/intersection_observer.h"
#include "core/intersection_observer/intersection_observer_entry.h"
#include "core/layout/layout_unit.h"
#include "core/layout/scroll_container.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/used_value.h"
#include "core/realm.h"
#include "core/timing/hr_time.h"
#include "solver/concolic.h"   /* §8.1.7.3's frameTimestamp is a MOMENT, and a moment can be unknown */
#include "solver/metrics.h"
#include "solver/engine.h"   /* the peer's answer to a local root's viewport intersection read */
#include "solver/world.h"    /* the local root's document name that read carries */
#include "core/idl_lang_types.h"
#include "core/timing/thread_work.h"

/* ---- the shapes ------------------------------------------------------------------------------------------
 *
 * §3.1.3's INTERNAL SLOTS, as one Array in an own slot on the observer. `IO_S_WINDOW` is not one of §3.1.3's
 * and is not state either: it is the observer's own REALM, recorded as the WindowProxy the realm is reachable
 * through, and it is here because §2.3 makes the entry's `time` "relative to the time origin of the global
 * object associated with the IntersectionObserver instance" while §3.2.10 walks a DOCUMENT'S list — and those
 * are two different realms for the ordinary case of an implicit-root observer constructed inside an iframe,
 * whose root is the TOP-LEVEL browsing context's document (§2.2) and whose global is the frame's. Recovered
 * with window_proxy_realm, which is how every other component asks that question.
 *
 * §3.1.2's IntersectionObserverRegistration record is an Array on the TARGET's wrapper, in a list of them. */
enum {
    IO_S_CALLBACK = 0, IO_S_TARGETS, IO_S_ENTRIES, IO_S_ROOT, IO_S_ROOT_MARGIN, IO_S_SCROLL_MARGIN,
    IO_S_THRESHOLDS, IO_S_DELAY, IO_S_TRACK_VISIBILITY, IO_S_WINDOW, IO_S_COUNT
};
enum { IOR_OBSERVER = 0, IOR_PREV_THRESHOLD, IOR_PREV_INTERSECTING, IOR_LAST_UPDATE, IOR_PREV_VISIBLE,
       IOR_COUNT };

/* §2.2's PARSED MARGIN — "a list of 4 pixel lengths or percentages", flat: index 2i says WHICH of the two the
   i-th side is and index 2i+1 carries the number. The sides are the CSS `margin` order the section states,
   "the amount the top, right, bottom and left edges, respectively, are offset by". */
enum { IO_MARGIN_TOP = 0, IO_MARGIN_RIGHT, IO_MARGIN_BOTTOM, IO_MARGIN_LEFT, IO_MARGIN_SIDES };
enum { IO_MARGIN_PX = 0, IO_MARGIN_PCT };
#define IO_MARGIN_LEN (IO_MARGIN_SIDES * 2)

typedef enum {
    IO_ROOT_MARGIN = 0,
    IO_SCROLL_MARGIN,
    IO_THRESHOLDS,
    IO_DELAY,
    IO_TRACK_VISIBILITY,
    IO_ROOT
} IoMember;

/* A RECTANGLE THE ENGINE IS STILL COMPUTING WITH. It stays in css_length.h's vocabulary — a number plus the
   environment facts it derives from — for the whole of §3.2.7 and §3.2.10, because every one of those steps is
   a C comparison that must not fork and must not throw the domain away either. It crosses viewport.h's one
   seam exactly once, where an entry's DOMRect is minted. See core/dom/element_view.h. */
typedef struct { CssPx x, y, w, h; } IoRect;

static JSClassID g_class;
static JSValue   g_state_key = JS_UNDEFINED;    /* the observer's own state slot */
static JSAtom    g_atom_state = JS_ATOM_NULL;
static JSValue   g_reg_key = JS_UNDEFINED;      /* §3.1.2's [[RegisteredIntersectionObservers]] on a target */
static JSAtom    g_atom_reg = JS_ATOM_NULL;
static JSAtom    g_atom_queued = JS_ATOM_NULL;  /* §3.1.1's IntersectionObserverTaskQueued flag */
static JSClassID g_docobs_slot = JS_INVALID_CLASS_ID;            /* this realm's document-observer list */
static JSClassID g_notify_slot = JS_INVALID_CLASS_ID;            /* this realm's §3.2.5 driver */
static int       g_notify_stepid = -1;
static int       g_id_ctor = -1, g_id_observe = -1, g_id_unobserve = -1;
static int       g_id_disconnect = -1, g_id_take = -1;
static int       g_ready;

/* ---- small list helpers (the same three every §4.3-shaped list needs) ------------------------------------- */

static uint32_t io_len(JSContext *ctx, JSValueConst arr)
{
    uint32_t n = 0;
    JSValue v = JS_GetPropertyStr(ctx, (JSValue)arr, "length");

    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static void io_push(JSContext *ctx, JSValueConst arr, JSValue v)
{
    JS_DefinePropertyValueUint32(ctx, (JSValue)arr, io_len(ctx, arr), v, JS_PROP_C_W_E);
}

static void io_set_len(JSContext *ctx, JSValueConst arr, uint32_t n)
{
    JS_SetPropertyStr(ctx, (JSValue)arr, "length", JS_NewUint32(ctx, n));
}

static double io_num_at(JSContext *ctx, JSValueConst arr, uint32_t i)
{
    JSValue v = JS_GetPropertyUint32(ctx, (JSValue)arr, i);
    double d = 0.0;

    DCHECK(JS_IsNumber(v), "an engine-built §3.1 list held something that is not a Number where one belongs");
    JS_ToFloat64(ctx, &d, v);
    JS_FreeValue(ctx, v);
    return d;
}

/* "a CLONE of" — a new list holding the same members, because §3.2.5 step 3.3 then EMPTIES the original. */
static JSValue io_clone(JSContext *ctx, JSValueConst arr)
{
    uint32_t n = io_len(ctx, arr), i;
    JSValue out = JS_NewArray(ctx);

    CHECK(!JS_IsException(out), "an Intersection Observer list clone could not be allocated");
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, out, i, JS_GetPropertyUint32(ctx, (JSValue)arr, i), JS_PROP_C_W_E);
    return out;
}

/* THE OBSERVER'S OWN STATE. OWNED. */
static JSValue io_state(JSContext *ctx, JSValueConst obj)
{
    JSValue s;

    if (JS_GetClassID(obj) != g_class)
        return JS_ThrowTypeError(ctx, "not an IntersectionObserver");
    if (JS_GetOwnSlot(ctx, &s, obj, g_atom_state) <= 0)
        s = JS_UNDEFINED;
    DCHECK(JS_IsObject(s), "an IntersectionObserver carries no state — §3.2.1 writes every slot before the "
                           "object exists, so one without them was made somewhere else");
    return s;
}

/* THE OBSERVER'S OWN REALM — see the shapes comment. Never the walking realm. */
static JSContext *io_realm(JSContext *ctx, JSValueConst state)
{
    JSValue proxy = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_WINDOW);
    JSContext *rctx;

    DCHECK(window_proxy_is(proxy),
           "an IntersectionObserver's recorded global is not a WindowProxy — §3.2.1 records the constructing "
           "realm's and nothing else writes the slot");
    rctx = window_proxy_realm(ctx, proxy);
    JS_FreeValue(ctx, proxy);
    DCHECK(rctx != NULL,
           "an IntersectionObserver's realm is gone while the observer is still in a document's observer list "
           "— §3.3 keeps an observer alive while it is observing, and a realm that has been released has no "
           "targets left to observe");
    return rctx;
}

/* §3.1.2's list, off the TARGET's wrapper. `create` mints an empty one; without it an unobserved element stays
   an element with no extra slot. OWNED, JS_UNDEFINED when there is none. */
static JSValue io_reg_list(JSContext *ctx, JSValueConst wrap, int create)
{
    JSValue l;

    if (JS_GetOwnSlot(ctx, &l, wrap, g_atom_reg) > 0) {
        if (JS_IsObject(l)) return l;
        JS_FreeValue(ctx, l);
    }
    if (!create) return JS_UNDEFINED;
    l = JS_NewArray(ctx);
    CHECK(!JS_IsException(l), "an element's registered intersection observer list could not be allocated");
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_reg, JS_DupValue(ctx, l), 0);
    return l;
}

/* §3.2.10 step 2.2.1's "the registration record whose observer property is equal to observer". OWNED,
   JS_UNDEFINED when the target carries none for this observer. */
static JSValue io_registration(JSContext *ctx, JSValueConst target, JSValueConst observer)
{
    JSValue list = io_reg_list(ctx, target, 0);
    uint32_t n, i;

    if (!JS_IsObject(list)) { JS_FreeValue(ctx, list); return JS_UNDEFINED; }
    n = io_len(ctx, list);
    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, list, i);
        JSValue ob = JS_GetPropertyUint32(ctx, e, IOR_OBSERVER);
        bool hit = JS_VALUE_GET_PTR(ob) == JS_VALUE_GET_PTR(observer);

        JS_FreeValue(ctx, ob);
        if (hit) { JS_FreeValue(ctx, list); return e; }
        JS_FreeValue(ctx, e);
    }
    JS_FreeValue(ctx, list);
    return JS_UNDEFINED;
}

/* ---- §3.1.1: the document's observers and its IntersectionObserverTaskQueued flag ------------------------- */

/* THIS REALM'S OBSERVER LIST. OWNED. It is per REALM and it holds the observers §3.2.10 step 1 and §3.2.5 step
   2 both ask for by the same words — "all IntersectionObservers whose root is in the DOM tree of document" —
   which is a LIVE query, so membership here is the registration and `io_root_in_tree` below is the query. */
static JSValue io_doc_list(JSContext *ctx)
{
    JSValue arr = realm_value_get(ctx, g_docobs_slot);

    DCHECK(JS_IsArray(arr),
           "a realm was asked for its Intersection Observer list before intersection_observer_install_proto "
           "built one — the list is a per-realm intrinsic and every realm goes through that one install");
    return arr;
}

/* WHICH DOCUMENT AN OBSERVER'S ROOT IS IN, as §2.2 defines it: the root's node document for an explicit root,
   and "the top-level browsing context's document node" — the IMPLICIT ROOT — for a null one. Answers the realm
   whose list the observer belongs on. When the top-level traversable's document is a peer instance's, that is
   the local root's: the nearest inclusive ancestor navigable of this agent whose parent is a peer's, whose update
   steps run this subtree's implicit-root observers as Chromium's local frame root does. */
static JSContext *io_root_document_realm(JSContext *ctx, JSValueConst root)
{
    JSValue top;
    JSContext *topctx;

    if (!JS_IsNull(root)) {
        lxb_dom_node_t *n = node_of(root);

        DCHECK(n != NULL, "an IntersectionObserver's root is neither null nor a node — §2.4 declares it "
                          "`(Element or Document)?` and the type is what refuses everything else");
        return document_realm_of(n);
    }
    top = JS_DupValue(ctx, document_window_proxy(ctx));
    while (!window_proxy_parent_is_peer(top)) {
        JSValue up = window_proxy_parent_navigable(ctx, top);

        if (JS_IsUndefined(up)) break;
        JS_FreeValue(ctx, top);
        top = up;
    }
    DCHECK(window_proxy_materialized(top) && !window_proxy_is_remote(top),
           "the local root of a document constructing an implicit-root IntersectionObserver is not a "
           "materialized navigable of this agent — this document is inside it, and the walk stops below a peer");
    topctx = window_proxy_realm(ctx, top);
    JS_FreeValue(ctx, top);
    return topctx;
}

/* §3.2.10 step 1 / §3.2.5 step 2's PREDICATE, asked of `ctx`'s document at the moment of the walk: is this
   observer's root still in its tree? An explicit root that has been removed from the document drops out of the
   list, which is observable — the observer stops being notified — and is why this is a query and not a flag
   set once at construction. */
static bool io_root_in_tree(JSContext *ctx, JSValueConst state)
{
    JSValue root = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_ROOT);
    lxb_dom_node_t *doc = lxb_dom_interface_node(document_associated(ctx)), *n;
    bool in;

    if (JS_IsNull(root)) {
        JS_FreeValue(ctx, root);
        /* THE IMPLICIT ROOT IS THE TOP-LEVEL BROWSING CONTEXT'S DOCUMENT, and registration put the observer on
           exactly that realm's list — so being on this list IS being in that tree, and the assert is what
           keeps that a derivation rather than an assumption. */
        DCHECK(window_proxy_is_top_level(document_window_proxy(ctx)) ||
                   window_proxy_parent_is_peer(document_window_proxy(ctx)),
               "an implicit-root IntersectionObserver is on a list belonging to a document that is neither the "
               "top-level browsing context's nor a local root under a peer's — io_root_document_realm registers "
               "it on one of those two");
        return true;
    }
    n = node_of(root);
    DCHECK(n != NULL, "an IntersectionObserver's root slot holds a non-null value that is not a node");
    in = n == doc || (lxb_dom_interface_node(n->owner_document) == doc && node_is_connected(n));
    JS_FreeValue(ctx, root);
    return in;
}

/* §3.2.4 "QUEUE AN INTERSECTION OBSERVER TASK for a document document":
     1. If document's IntersectionObserverTaskQueued flag is true, return.
     2. Set it to true.
     3. Queue a task ON THE INTERSECTIONOBSERVER TASK SOURCE associated with the document's event loop to
        notify intersection observers.
   THE FLAG IS WHAT MAKES MANY QUEUED ENTRIES IN ONE FRAME DELIVER ONE CALLBACK INVOCATION carrying all of
   them, which is the observable behaviour the whole design is for. It rides the list Array, so it is a property
   write the COW delta captures and two arms hold two flags.
   IT IS A TASK AND NOT A MICROTASK. §3.2.4 says "queue a task", and the event loop will not begin one until
   every outstanding microtask has run — choosing the other entry would reorder what the page observes. */
static void io_queue_task(JSContext *ctx)
{
    JSValue list = io_doc_list(ctx), f, fn;
    int set;

    f = JS_GetProperty(ctx, list, g_atom_queued);
    set = JS_ToBool(ctx, f);
    JS_FreeValue(ctx, f);
    if (set) { JS_FreeValue(ctx, list); return; }
    JS_SetProperty(ctx, list, g_atom_queued, JS_TRUE);
    JS_FreeValue(ctx, list);
    fn = realm_value_get(ctx, g_notify_slot);
    DCHECK(JS_IsFunction(ctx, fn),
           "an intersection observer task was queued in a realm that never built its notification driver");
    JS_EnqueueCallTask(ctx, fn, 0, NULL, TASK_SOURCE_INTERSECTION_OBSERVER);   /* §3.2.4 */
    JS_FreeValue(ctx, fn);
}

/* ---- §2.2 "parse a margin" -------------------------------------------------------------------------------- */

/* §2.2's PARSE A MARGIN, over CSS Syntax's own component values — lexbor's tokenizer, which is what
   core/css/css_at_rule_prelude.c and core/css/css_supports.c already read CSS text with, so a margin with a CSS comment
   between its components, and a `5px,10px`, are told apart by the same tokenizer the rest of this engine uses
   rather than by a split on spaces. The steps, in order:
     1. Parse a list of component values marginString, storing the result as tokens.
     2. Remove all whitespace tokens from tokens.
     3. If the length of tokens is greater than 4, return failure.
     4. If there are zero elements in tokens, set tokens to ["0px"].
     5. Replace each token in tokens: an ABSOLUTE LENGTH dimension token becomes an equivalent pixel length, a
        <percentage> token becomes an equivalent percentage, and anything else RETURNS FAILURE.
     6. Expand 1, 2 or 3 elements to 4 by the CSS `margin` rule.
     7. Return tokens.
   STEP 5 IS WHY THIS DOES NOT GO THROUGH css_length_parse: `2em` is a length dimension token and NOT an
   absolute one, so §2.2 makes it a failure — and that function CRASHES for a font-relative unit rather than
   refusing it, correctly, because its own caller has a validated declaration in hand and this one does not.
   css_length.h's `css_length_absolute_px` is the one table both of them read.
   Writes 8 numbers into `out` (see IO_MARGIN_*) and answers false for §2.2's failure, which the caller turns
   into §3.2.1's SyntaxError. */
static bool io_parse_margin(const char *s, size_t len, double out[IO_MARGIN_LEN])
{
    lxb_css_syntax_tokenizer_t *tkz;
    double kind[IO_MARGIN_SIDES], num[IO_MARGIN_SIDES];
    unsigned n = 0, i;
    bool ok = true;

    tkz = lxb_css_syntax_tokenizer_create();
    CHECK(tkz != NULL, "a CSS tokenizer could not be allocated for an Intersection Observer margin");
    CHECK(lxb_css_syntax_tokenizer_init(tkz) == LXB_STATUS_OK,
          "a CSS tokenizer could not be initialized for an Intersection Observer margin");
    lxb_css_syntax_tokenizer_buffer_set(tkz, (const lxb_char_t *)s, len);
    for (;;) {
        lxb_css_syntax_token_t *t = lxb_css_syntax_token(tkz);

        if (t == NULL) { ok = false; break; }                    /* the tokenizer's own allocation failure */
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {        /* step 2 */
            lxb_css_syntax_token_consume(tkz);
            continue;
        }
        if (n >= IO_MARGIN_SIDES) { ok = false; break; }         /* step 3 */
        if (t->type == LXB_CSS_SYNTAX_TOKEN_DIMENSION) {         /* step 5.1 */
            const lxb_css_syntax_token_string_t *u = lxb_css_syntax_token_dimension_string(t);
            double px;

            if (!css_length_absolute_px((const char *)u->data, u->length,
                                        lxb_css_syntax_token_dimension(t)->num.num, &px)) {
                ok = false;                                      /* step 5.3: a relative unit is a failure */
                break;
            }
            kind[n] = IO_MARGIN_PX;
            num[n] = px;
        } else if (t->type == LXB_CSS_SYNTAX_TOKEN_PERCENTAGE) { /* step 5.2 */
            kind[n] = IO_MARGIN_PCT;
            num[n] = lxb_css_syntax_token_percentage(t)->num;
        } else {
            ok = false;                                          /* step 5.3 */
            break;
        }
        n++;
        lxb_css_syntax_token_consume(tkz);
    }
    lxb_css_syntax_tokenizer_destroy(tkz);
    if (!ok) return false;
    if (n == 0) {                                                /* step 4: tokens becomes ["0px"] */
        kind[0] = IO_MARGIN_PX;
        num[0] = 0.0;
        n = 1;
    }
    /* Step 6 — one element duplicates three times, two duplicate each, three duplicate the second. */
    if (n == 1) { kind[1] = kind[2] = kind[3] = kind[0]; num[1] = num[2] = num[3] = num[0]; }
    else if (n == 2) { kind[2] = kind[0]; num[2] = num[0]; kind[3] = kind[1]; num[3] = num[1]; }
    else if (n == 3) { kind[3] = kind[1]; num[3] = num[1]; }
    for (i = 0; i < IO_MARGIN_SIDES; i++) {
        out[i * 2] = kind[i];
        out[i * 2 + 1] = num[i];
    }
    return true;
}

/* §2.2's `rootMargin` / `scrollMargin` GETTERS — "the result of serializing the elements of [[rootMargin]]
   space-separated, where pixel lengths serialize as the numeric value followed by `px` and percentages as the
   numeric value followed by `%`". CSSOM §6.7.2's number serialization is what css_length.h's two entries give,
   which is why "0px 0px 0px 0px" comes back and not "0.000000px". */
static JSValue io_serialize_margin(JSContext *ctx, JSValueConst margin)
{
    char buf[256];
    size_t at = 0;
    uint32_t i;

    buf[0] = '\0';
    for (i = 0; i < IO_MARGIN_SIDES; i++) {
        double kind = io_num_at(ctx, margin, i * 2), v = io_num_at(ctx, margin, i * 2 + 1);
        char *one = kind == IO_MARGIN_PCT ? css_length_serialize_pct(v) : css_length_serialize_px(v);
        size_t n;

        CHECK(one != NULL, "a margin component could not be serialized");
        n = strlen(one);
        CHECK(at + n + 2 <= sizeof buf,
              "an Intersection Observer margin serialized past the buffer four CSS lengths and three spaces "
              "fit in — every component is a number css_length.h writes in at most 13 bytes "
              "plus at most two characters of unit, so a longer one means a component that is not a length");
        if (at) buf[at++] = ' ';
        memcpy(buf + at, one, n);
        at += n;
        buf[at] = '\0';
        free(one);
    }
    return JS_NewString(ctx, buf);
}

/* ---- §2.2's ROOT INTERSECTION RECTANGLE and §3.2.7's INTERSECTION ----------------------------------------- */

/* The rectangle of `ctx`'s viewport, at the client origin — §2.2's "if the intersection root is a document,
   it's the size of the document's viewport". The two dimensions carry the environment fact they derive from
   (viewport.h), so an entry's `rootBounds.height` is the same forkable question `innerHeight` is. */
static IoRect io_viewport_rect(JSContext *ctx)
{
    IoRect r;

    DCHECK(viewport_exists(ctx),
           "§2.2's root intersection rectangle was asked of a document NO NAVIGABLE IS PRESENTING — §3.2.10 "
           "note says this step can only be reached if the document is fully active, and update-the-rendering "
           "step 2 collects only fully active documents");
    r.x = scroll_bars_window_leading_px(lxb_dom_interface_node(document_associated(ctx)), false);
    r.y = css_px(0.0);
    r.w = scroll_bars_window_extent_px(lxb_dom_interface_node(document_associated(ctx)), false);
    r.h = scroll_bars_window_extent_px(lxb_dom_interface_node(document_associated(ctx)), true);
    return r;
}

/* §6's get-the-bounding-box for `n`, in this engine's own vocabulary. */
static IoRect io_bounding_box(lxb_dom_node_t *n)
{
    CssPx b[4];
    IoRect r;

    element_view_bounding_box_px(lxb_dom_interface_element(n), b);
    r.x = b[0]; r.y = b[1]; r.w = b[2]; r.h = b[3];
    return r;
}

/* The rectangle `el`'s content clip clips to (core/dom/element_view.h). */
static IoRect io_clip_rect(lxb_dom_element_t *el)
{
    CssPx b[4];
    IoRect r;

    element_view_overflow_clip_rect_px(el, b);
    r.x = b[0]; r.y = b[1]; r.w = b[2]; r.h = b[3];
    return r;
}

/* One margin offset: a length, or a percentage of `reference`. Chrome 155 resolves a percentage to whole pixels
   truncated toward zero and a length to LayoutUnit (intersection_geometry.cc's ComputeMargin; the
   `static_cast<int>` is visible in row v of layout11-chrome/io2.html, where 5% of 126px dilates by 6px). */
static CssPx io_margin_offset(double kind, double v, CssPx reference)
{
    CssPx pct;

    if (kind != IO_MARGIN_PCT) return layout_unit_truncate(css_px(v));
    pct = css_px_scale(reference, v / 100.0);
    return css_px_atom_enclosed("Blink IntersectionObserver ComputeMargin: static_cast<int>(x)", pct, -1.0, 1.0,
                                trunc(pct.px));
}

/* §2.2's dilation of a rectangle by `margin` ([[rootMargin]], or [[scrollMargin]] for apply scroll margin to a
   scrollport): the four values offset the top, right, bottom and left edges outward. Both definitions resolve
   a percentage against the undilated rectangle's width; Chrome 155 resolves the top and bottom offsets against
   its height (ResolveMargin; rows r, t and u of layout11-chrome/io2.html), which a page observes in
   `rootBounds`, so this follows Chrome. */
static IoRect io_dilate(JSContext *ctx, IoRect r, JSValueConst margin)
{
    CssPx off[IO_MARGIN_SIDES];
    uint32_t i;

    for (i = 0; i < IO_MARGIN_SIDES; i++)
        off[i] = io_margin_offset(io_num_at(ctx, margin, i * 2), io_num_at(ctx, margin, i * 2 + 1),
                                  i == IO_MARGIN_TOP || i == IO_MARGIN_BOTTOM ? r.h : r.w);
    r.x = css_px_sub(r.x, off[IO_MARGIN_LEFT]);
    r.y = css_px_sub(r.y, off[IO_MARGIN_TOP]);
    r.w = css_px_add(r.w, css_px_add(off[IO_MARGIN_LEFT], off[IO_MARGIN_RIGHT]));
    r.h = css_px_add(r.h, css_px_add(off[IO_MARGIN_TOP], off[IO_MARGIN_BOTTOM]));
    return r;
}

/* An observer's root, as §3.2.10 step 2.1 reads it once per update: `bounds` is §2.2's root intersection
   rectangle, which an entry reports as `rootBounds`, and `clip` is what step 5 intersects with. They differ
   for a scrollable root: §2.2's note says "both the scrollMargin and the rootMargin are applied to a scrollable
   intersection root's rectangle", and Chrome 155 applies the scroll margin to the intersection only, resolved
   against the root-margin-dilated rectangle (ApplyClip; rows m, n and t of layout11-chrome/io2.html). */
/* Where a local root's ask of its peer parent stands (IoUpdateWalk.peer). */
enum { IO_PEER_UNASKED = 0, IO_PEER_ASKED, IO_PEER_SHOWN, IO_PEER_NONE, IO_PEER_UNKNOWN };

typedef struct {
    IoRect bounds, clip;
    /* `peer`: the implicit root at a local root under a peer, whose targets are cross-origin-domain, so rootBounds
       is null and `clip` is the peer's answer; `none` when it answered that nothing of the local root shows;
       `unknown` when the zone declined the ask, so `clip` is this viewport, the bound every answer lies in. */
    bool peer, none, unknown;
} IoRoot;

/* §2.2's root intersection rectangle with its rootMargin dilation, and its clip. The dilation applies to every
   target but a local root's under a peer: an agent is one site-keyed agent cluster, so a target is
   cross-origin-domain with the top-level origin only there. An element root clips on both axes or not at all:
   Chrome 155 takes the border box of a root that clips on one axis only (InitializeRootRect's
   ShouldClipOverflowAlongBothAxis; row a of layout11-chrome/io3.html). */
/* Whether the observer `state` has the implicit root. */
static bool io_root_is_implicit(JSContext *ctx, JSValueConst state)
{
    JSValue root = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_ROOT);
    bool implicit = JS_IsNull(root);

    JS_FreeValue(ctx, root);
    return implicit;
}

static IoRoot io_root_bounds(JSContext *ctx, JSValueConst state, const IoUpdateWalk *w)
{
    JSValue root = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_ROOT);
    JSValue margin = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_ROOT_MARGIN);
    JSValue scroll_margin = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_SCROLL_MARGIN);
    IoRoot out = { 0 };
    IoRect r;
    bool scrollable;

    if (JS_IsNull(root) && !window_proxy_is_top_level(document_window_proxy(ctx))) {
        /* The implicit root at a local root under a peer (io_root_document_realm): the top-level viewport seen
           through every ancestor's clip, as the peer answered it in this viewport's coordinates (io_peer_ask).
           §2.2 ignores rootMargin and scrollMargin for these cross-origin-domain targets. */
        DCHECK(w->peer == IO_PEER_SHOWN || w->peer == IO_PEER_NONE || w->peer == IO_PEER_UNKNOWN,
               "an implicit-root observer at a local root under a peer was walked before the peer answered");
        out.peer = true;
        out.none = w->peer == IO_PEER_NONE;
        out.unknown = w->peer == IO_PEER_UNKNOWN;
        if (out.unknown) {
            /* The peer's rectangle is part of this viewport (intersection_observer_frame_shown). */
            out.clip = io_viewport_rect(ctx);
        } else {
            out.clip.x = css_px(w->peer_rect[0]);
            out.clip.y = css_px(w->peer_rect[1]);
            out.clip.w = css_px(w->peer_rect[2]);
            out.clip.h = css_px(w->peer_rect[3]);
        }
        out.bounds = out.clip;
        JS_FreeValue(ctx, scroll_margin);
        JS_FreeValue(ctx, margin);
        JS_FreeValue(ctx, root);
        return out;
    }
    if (JS_IsNull(root)) {
        r = io_viewport_rect(ctx);                                  /* the implicit root */
        scrollable = true;                                          /* the viewport's scrolling box */
    } else {
        lxb_dom_node_t *n = node_of(root);

        if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) {
            /* §2.2: "if the intersection root is a DOCUMENT, it's the size of the document's viewport." That
               document is this one: `io_root_in_tree` has already refused an observer whose Document root is
               not this realm's. */
            DCHECK(n == lxb_dom_interface_node(document_associated(ctx)),
                   "§2.2's root intersection rectangle was asked for a DOCUMENT root that is not the document "
                   "being walked — §3.2.10 step 1 collects only observers whose root is in this tree");
            r = io_viewport_rect(ctx);
            scrollable = true;
        } else {
            lxb_dom_element_t *el = lxb_dom_interface_element(n);

            r = scroll_container_content_clip_axis_is(el, false) && scroll_container_content_clip_axis_is(el, true)
                    ? io_clip_rect(el) : io_bounding_box(n);
            scrollable = scroll_container_is(el);
        }
    }
    out.bounds = io_dilate(ctx, r, margin);
    out.clip = scrollable ? io_dilate(ctx, out.bounds, scroll_margin) : out.bounds;
    JS_FreeValue(ctx, scroll_margin);
    JS_FreeValue(ctx, margin);
    JS_FreeValue(ctx, root);
    return out;
}

/* Intersect `*r` with `clip` on the axes selected, edge-inclusively: false when the two do not even touch on
   one of them, which is Chrome's gfx::RectF::InclusiveIntersect, so a zero-area touch still intersects. The
   extremes are chosen on the examples and carry both operands' facts. */
static bool io_clip(IoRect *r, IoRect clip, bool x_axis, bool y_axis)
{
    if (x_axis) {
        CssPx l = css_px_max(r->x, clip.x);
        CssPx rr = css_px_min(css_px_add(r->x, r->w), css_px_add(clip.x, clip.w));

        if (l.px > rr.px) return false;
        r->x = l;
        r->w = css_px_sub(rr, l);
    }
    if (y_axis) {
        CssPx t = css_px_max(r->y, clip.y);
        CssPx bb = css_px_min(css_px_add(r->y, r->h), css_px_add(clip.y, clip.h));

        if (t.px > bb.px) return false;
        r->y = t;
        r->h = css_px_sub(bb, t);
    }
    return true;
}

/* §3.2.7 steps 3.3 and 3.4 at `container`: a scroll container's clip rect, dilated by `scroll_margin` unless it
   is undefined, or a content clip. False when `*r` does not even touch it. */
static bool io_clip_container(JSContext *ctx, IoRect *r, lxb_dom_element_t *container, JSValueConst scroll_margin)
{
    if (scroll_container_is(container)) {
        /* A scroll container clips on both axes (css-overflow-3 §3.1: a `visible` beside a scrollable value
           computes to `auto`), and apply scroll margin to a scrollport dilates the clip rect it applies. */
        IoRect clip = io_clip_rect(container);

        return io_clip(r, JS_IsUndefined(scroll_margin) ? clip : io_dilate(ctx, clip, scroll_margin), true, true);
    }
    /* Step 3.4's content clip, per axis: `overflow: clip` beside `visible` clips one axis only. */
    if (scroll_container_content_clip_is(container))
        return io_clip(r, io_clip_rect(container), scroll_container_content_clip_axis_is(container, false),
                       scroll_container_content_clip_axis_is(container, true));
    /* Named residual. Not covered: step 3.4's css clip-path; core/css/css_computed_value.c refuses the
       property's computed value, so whether a container declares one cannot be asked. Next diff builds: the
       `clip-path` computed value and its reference box's bounding rectangle, intersected here and with the
       scroll container's clip rect before the dilation. Absence shows as: a target hidden by an ancestor's
       clip-path reported intersecting. */
    return true;
}

/* §3.2.7 "COMPUTE THE INTERSECTION of a target target and an intersection root root":
     1. Let intersectionRect be the result of getting the bounding box for target.
     2. Let container be the containing block of target.
     3. While container is not root: clip to a nested browsing context's viewport, map to container's space,
        apply scrollMargin to a scroll container's clip rect, apply a content clip or a css clip-path, and step
        to the next containing block.
     4. Map intersectionRect to the coordinate space of root.
     5. Update intersectionRect by intersecting it with the root intersection rectangle.
     6. Map intersectionRect to the coordinate space of the viewport of the document containing target.
   Answers whether the target intersects, writing the rectangle to `*out`. A clip the rectangle does not even
   touch ends the walk with false and a zero rectangle: Chrome 155 reports `isIntersecting` false and a zero
   `intersectionRect` for a target an ancestor clips away, where §3.2.10 step 2.2.11 compares the target with
   rootBounds alone (ClipToRoot; row b of layout11-chrome/io3.html, WPT scroll-margin-dynamic.html). A target
   that generates no box has no containing block and Chrome reports it the same way (row a of io7.html).
   Steps 3.2, 4 and 6 are identities: every rectangle here is in client coordinates (core/dom/element_view.c
   maps through transforms and subtracts the scroll positions there). */
static bool io_compute_intersection(JSContext *ctx, lxb_dom_node_t *target, JSValueConst state, IoRoot root,
                                    IoRect *out)
{
    lxb_dom_element_t *container;
    UsedValueCbLink link;
    JSValue rootv = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_ROOT);
    JSValue scroll_margin = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_SCROLL_MARGIN);
    lxb_dom_node_t *rootn = JS_IsNull(rootv) ? NULL : node_of(rootv);
    JSContext *tctx = document_active_realm_of(lxb_dom_interface_node(target->owner_document));
    IoRect r = io_bounding_box(target);                                   /* step 1 */
    bool hit = element_view_has_box(target);

    JS_FreeValue(ctx, rootv);
    link = hit ? used_value_containing_block_link(lxb_dom_interface_element(target)) : (UsedValueCbLink){ 0 };
    while (hit) {                                                         /* step 3 */
        container = link.element;
        if (container == NULL) {
            /* The chain has reached the initial containing block, which is step 3.5's "if container is the
               root element of a browsing context, update container to be the browsing context's document".
               That document ends the walk when it is the intersection root: the implicit root is the top-level
               browsing context's document (§2.2), and an explicit Document root is this one. */
            if (rootn == NULL) {
                /* The implicit root's document, or the local root under a peer, whose clip by the peer's
                   ancestors is in the root rectangle (io_root_bounds). */
                if (window_proxy_is_top_level(document_window_proxy(tctx)) ||
                    window_proxy_parent_is_peer(document_window_proxy(tctx)))
                    break;
            } else if (rootn->type == LXB_DOM_NODE_TYPE_DOCUMENT) {
                if (rootn == lxb_dom_interface_node(target->owner_document)) break;
            } else {
                DFAIL("INTERSECTION OBSERVER §3.2.7's walk reached the initial containing block without meeting "
                      "an ELEMENT intersection root — §3.2.10 step 2.2.6 skips a target that is not a descendant "
                      "of the root in the containing block chain, so this walk cannot have been entered");
            }
            DFAIL("INTERSECTION OBSERVER §3.2.7 step 3.1: the walk has reached the document of a nested "
                  "browsing context, which clips the rectangle to that document's viewport and continues at the "
                  "browsing context container, in the parent's coordinate space. Build that mapping (the "
                  "iframe's padding-box origin, core/dom/element_view.h, in the parent's client space), clip "
                  "to core/frame/viewport.h's rectangle for the inner document and continue the walk; a "
                  "cross-origin parent is a cross-instance read");
            break;
        }
        if (lxb_dom_interface_node(container) == rootn) break;            /* step 3's own condition */
        hit = io_clip_container(ctx, &r, container, scroll_margin);       /* steps 3.3 and 3.4 */
        link = used_value_containing_block_link(container);               /* step 3.5 */
    }
    if (hit) hit = !root.none && io_clip(&r, root.clip, true, true);     /* step 5 */
    JS_FreeValue(ctx, scroll_margin);
    if (!hit) r.x = r.y = r.w = r.h = css_px(0.0);
    *out = r;
    return hit;                                     /* steps 4 and 6: identities, for step 3.2's reason */
}

bool intersection_observer_frame_shown(JSContext *ctx, lxb_dom_element_t *container, double out[4])
{
    static const char *const PAD[4] = { "padding-top", "padding-right", "padding-bottom", "padding-left" };
    LayoutJob *job;
    UsedValueCbLink link;
    IoRect content, r;
    CssPx b[4], in[4];
    bool hit;

    DCHECK(container != NULL && document_active_realm_of(lxb_dom_interface_node(container->node.owner_document)) == ctx,
           "a peer's viewport intersection was computed for a container outside the realm asked");
    job = layout_job_take_for_picture();
    layout_job_enter(job);
    if (!element_view_has_box(lxb_dom_interface_node(container))) {
        layout_job_leave(job);
        layout_job_release(job);
        return false;
    }
    /* The child's viewport is the container's content box (HTML §15.4.1 "Embedded content"). */
    element_view_bounding_box_px(container, b);
    used_value_border_widths_px(container, in);
    for (int k = 0; k < 4; k++) in[k] = css_px_add(in[k], used_value_px(container, PAD[k]));
    content.x = css_px_add(b[0], in[3]);
    content.y = css_px_add(b[1], in[0]);
    content.w = css_px_max(css_px(0.0), css_px_sub(b[2], css_px_add(in[1], in[3])));
    content.h = css_px_max(css_px(0.0), css_px_sub(b[3], css_px_add(in[0], in[2])));
    r = content;
    /* §3.2.7 step 3.1 continued at the browsing context container, in this document's space, with no scroll
       margin: §2.2 ignores it for a cross-origin-domain target. */
    hit = true;
    for (link = used_value_containing_block_link(container); hit && link.element != NULL;
         link = used_value_containing_block_link(link.element))
        hit = io_clip_container(ctx, &r, link.element, JS_UNDEFINED);
    if (hit && !window_proxy_is_top_level(document_window_proxy(ctx)))
        DFAIL("INTERSECTION OBSERVER §3.2.7 step 3.1: a peer's viewport intersection was asked of a document that "
              "is not the top-level traversable's, so its own viewport is clipped again by its parent. Build that "
              "step: a same-instance parent continues the walk at its container, and a peer parent is asked "
              "this verb in turn (upward only), before the answer is mapped into the child's viewport");
    if (hit) hit = io_clip(&r, io_viewport_rect(ctx), true, true);
    layout_job_leave(job);
    layout_job_release(job);
    if (!hit) return false;
    out[0] = r.x.px - content.x.px;
    out[1] = r.y.px - content.y.px;
    out[2] = r.w.px;
    out[3] = r.h.px;
    return true;
}

/* Reads the peer's answer `v` (borrowed), another instance's text and so input: "x y w h" with finite numbers and
   a non-negative size, or anything else, "none" included, which shows nothing. */
static bool io_peer_parse(JSContext *ctx, JSValueConst v, double out[4])
{
    const char *t;
    int end = -1;
    bool ok;

    if (!JS_IsString(v)) return false;
    t = JS_ToCString(ctx, v);
    CHECK(t != NULL, "intersection observer: OOM reading a peer's viewport intersection");
    ok = sscanf(t, "%lf %lf %lf %lf%n", &out[0], &out[1], &out[2], &out[3], &end) == 4 && t[end] == '\0' &&
         isfinite(out[0]) && isfinite(out[1]) && isfinite(out[2]) && isfinite(out[3]) && out[2] >= 0.0 &&
         out[3] >= 0.0;
    JS_FreeCString(ctx, t);
    return ok;
}

/* §2.2's implicit root at a local root under a peer: asks the agent holding the parent's document what of this
   local root's viewport shows in the top-level viewport (intersection_observer_frame_shown), once per observer
   per update, as a suspend point. Returns a step code while parked, or 0 with `w->peer` answered. Chrome
   computes the same rectangle in the embedder and pushes it to the child (ViewportIntersectionState); asking
   at the update makes it current where Chrome's is one frame stale. */
static int io_peer_ask(JSContext *ctx, IoUpdateWalk *w)
{
    JSValueConst me = document_window_proxy(ctx);
    JSValue v;
    int completion;

    if (w->peer == IO_PEER_UNASKED) {
        JSValue parent = window_proxy_parent_navigable(ctx, me);

        DCHECK(window_proxy_is(parent) && window_proxy_is_remote(parent),
               "a local root under a peer asked its parent's agent, and its parent navigable is not a peer's");
        w->req = window_proxy_peer_request(ctx, parent, "windowproxy.viewportintersection",
                                           world_doc_name(window_proxy_doc(me)));
        JS_FreeValue(ctx, parent);
        w->peer = IO_PEER_ASKED;
        return JS_STEP_YIELD;   /* park; siblings run until the peer answers */
    }
    if (w->peer != IO_PEER_ASKED) return 0;
    if (!engine_host_answered(w->req, NULL)) return JS_STEP_YIELD;
    if (engine_host_declined(w->req)) {
        /* No peer computed the rectangle, so the walk asks over it as the world's unknown (io_unknown_shows);
           `req` stays, naming this update's sources. */
        JS_FreeValue(ctx, engine_host_take(ctx, w->req, &completion));
        w->peer = IO_PEER_UNKNOWN;
        return 0;
    }
    completion = ENGINE_COMPLETION_NORMAL;
    v = engine_host_take(ctx, w->req, &completion);
    w->req = 0;
    w->peer = completion == ENGINE_COMPLETION_NORMAL && io_peer_parse(ctx, v, w->peer_rect) ? IO_PEER_SHOWN
                                                                                          : IO_PEER_NONE;
    JS_FreeValue(ctx, v);
    return 0;
}

/* INTERSECTION OBSERVER §3.2.8 "Compute whether a Target is unoccluded, untransformed, unfiltered, and
   opaque." — "To compute the visibility of a target, run these steps". Six steps, one flat list:
     1. "If the observer's trackVisibility attribute is false, return false."
     2. an effective transformation matrix other than a 2D translation or proportional 2D upscaling.
     3. an effective opacity other than 100%, on the target or its containing block chain.
     4. any filters applied, on the target or its containing block chain.
     5. "If the implementation cannot guarantee that the target is completely unoccluded by other page
        content, return false."
     6. "Return true."

   THIS ALGORITHM HAS A COMPUTED ANSWER FOR THIS ENGINE, AND STEP 5 IS THE STEP THAT GIVES IT. Steps 2, 3 and
   4 are facts about the PAGE — a matrix, an opacity, a filter — and this engine can read none of them. Step 5
   is not that kind of step at all: its condition is a fact about THE IMPLEMENTATION, and it is the only step
   here whose subject is the user agent rather than the document. This engine cannot guarantee that any target
   is completely unoccluded by other page content, so step 5's condition holds and step 5 returns false. That
   is the section's own outcome for an implementation of this class, reached by the section's own words, and
   step 6 is unreachable from here whatever steps 2 to 4 would have
   said — which is why they are not computed on the way past: three reads that cannot change the result are
   three chances for a wrong answer, not extra rigor. The Note under step 5 is a "should" over the ink
   overflow rectangle, so a false here is CONFORMANT and not a gap wearing a return value.

   WHAT STOOD HERE BEFORE WAS A DFAIL, AND IT WAS AN ASSERT ON A LEGITIMATE STATE. Its own closing paragraph
   conceded the case — "A RELEASE BUILD CANNOT BUILD THE FOUR MISSING COMPONENTS, so it answers the one
   outcome this model can justify" — so the release build already returned exactly the number below while the
   dev build ABORTED THE DOCUMENT on it, which is a dev/release disagreement about an ANSWER rather than about
   a check. The cost was not the observer: it was every other finding in the document, because one
   `trackVisibility: true` observer took the whole page down and a v2 observer is what viewability and
   impression code uses — precisely the code whose callback fetches.

   NAMED RESIDUAL. WHAT IS NOT COVERED: a target that really IS unoccluded, untransformed, unfiltered and
   opaque reports `isVisible` false here where a full implementation reports true — this engine is narrower
   than the spec on step 6, never wrong on step 5. WHAT THE NEXT DIFF BUILDS, in order: the
   `<transform-list>` computed value (core/css/css_computed_value.c crashes for it by name, citing
   css-transforms-1 §7 "The Transform Functions"' grammar), then §3.2.9 "Calculate a target's Effective
   Transformation Matrix" over it, then the computed `opacity` and `filter` of the chain, and last a paint
   order with ink overflow rectangles, which is what step 5's condition is actually about — of which the ORDER
   half has landed (core/paint/stacking_order.h) and the INK half has not, so this clause names a smaller thing
   than it did: the painted and ink-overflow rectangles of the boxes that order already sequences. Only that
   last one moves the ANSWER; the first three only make steps 2 to 4 real. HOW ITS ABSENCE WOULD SHOW: a page that
   gates on `entry.isVisible` — an impression beacon, a viewability timer — never runs its visible branch, so
   the endpoint behind it is never learned, while a page that only reads `isIntersecting` is unaffected.

   THE CLAUSE ABOVE USED TO ARGUE FROM AN ABSENCE THIS TREE NO LONGER HAS, AND IT IS NARROWED RATHER THAN
   DELETED because the retired reasoning is what a reader re-derives. It read "this engine builds no PAINT
   ORDER, so it cannot guarantee that any target is completely unoccluded" — and core/paint/stacking_order.h
   now builds CSS 2.1 §9.9 "Layered presentation"'s order, which box paints in front of which, so an ORDER
   exists and step 5 may no longer be argued from its absence. THE CONCLUSION IS UNCHANGED AND ONLY ITS REASON
   MOVED, which is the whole point of rewriting rather than deleting: what decides step 5 is not an order but
   an AREA — occlusion is a question about the INK one box lays over another's, so it needs each box's painted
   and ink-overflow rectangles, and §9.9.1's layers put boxes in a SEQUENCE without stating one square of
   anything. A reader who re-derives the old sentence from today's tree would find its premise false and might
   take the answer below with it; the answer stands, on the rectangles instead of on the sequence.

   IT IS CONCRETE AND NOT CONCOLIC, WHICH IS A DECISION AND NOT AN OVERSIGHT. §Headless keeps a modelled value
   forkable because the ALTERNATE WORLD IS A DIFFERENT ENVIRONMENT this engine does not know — another
   viewport for `matchMedia`, another reply for a config fetch. The alternate world here is a DIFFERENT
   IMPLEMENTATION, and this engine knows exactly which one it is: step 5's condition is a fact about itself,
   determined, in the way HTML §6.6.6 Focus management APIs' `Window.blur()` steps are determined. A concolic
   would model an ignorance this component does not have, and it would need a declared SOURCE — which is a
   statement that some agent supplies the value, and none does. The residual above is where the lost branch is
   recorded instead. The record this feeds ALREADY accepts an unknown here
   (intersection_observer_entry.c asserts `JS_IsBool(is_visible) || concolic_is(is_visible)`), so the day step
   5 becomes answerable per target this returns a value rather than a `bool` and nothing downstream changes. */
static bool io_compute_visibility(JSContext *ctx, JSValueConst state)
{
    JSValue tv = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_TRACK_VISIBILITY);
    bool track = JS_ToBool(ctx, tv) > 0;

    JS_FreeValue(ctx, tv);
    if (!track) return false;                                             /* step 1 */
    /* Steps 2 to 4 are unreachable as DECIDING steps: step 5 below holds for this engine and returns before
       step 6, so the four conditions cannot change the outcome. See the derivation above. */
    return false;                                                         /* step 5 */
}

/* ---- §3.2.6 and §3.2.10 ----------------------------------------------------------------------------------- */

/* The four numbers of a rectangle, crossing viewport.h's ONE SEAM to become what the page reads. This is the
   only place in this component where a geometry becomes a JS value. */
static JSValue io_rect_value(JSContext *rctx, IoRect r)
{
    unsigned types = idl_member_types("DOMRectReadOnly", "x");   /* its four members share one type */

    return dom_rect_readonly_new_values(rctx,
                                        viewport_env_derived(r.x, VIEWPORT_LENGTH_NUMBER, types,
                                                             JS_NewFloat64(rctx, r.x.px)),
                                        viewport_env_derived(r.y, VIEWPORT_LENGTH_NUMBER, types,
                                                             JS_NewFloat64(rctx, r.y.px)),
                                        viewport_env_derived(r.w, VIEWPORT_LENGTH_NUMBER, types,
                                                             JS_NewFloat64(rctx, r.w.px)),
                                        viewport_env_derived(r.h, VIEWPORT_LENGTH_NUMBER, types,
                                                             JS_NewFloat64(rctx, r.h.px)));
}

/* One of the unknowns a declined ask of the peer leaves for target `w->t` (io_peer_ask): `iface`'s `member`, named
   `label` in the source, the world's unknown with no example, since this agent has no record of the parent's
   layout. One source per request and target, minted in `rctx`; `ctx` is the walked document's realm. Owned. */
static JSValue io_unknown(JSContext *ctx, JSContext *rctx, const IoUpdateWalk *w, const char *label,
                          const char *iface, const char *member)
{
    char src[192], shape[196];
    int n = snprintf(src, sizeof src, "%s.viewportintersection#%u[%u].%s",
                     world_doc_name(window_proxy_doc(document_window_proxy(ctx))), w->req, w->t, label);

    CHECK(n > 0 && (size_t)n < sizeof src, "a declined viewport intersection read's source name did not fit");
    snprintf(shape, sizeof shape, "{%s}", src);
    return concolic_new(rctx, shape, src, CONCOLIC_WHOSE_WORLD, idl_member_types(iface, member), JS_UNDEFINED);
}

/* §3.2.6 "QUEUE AN IntersectionObserverEntry":
     1. Construct an IntersectionObserverEntry, passing in time, rootBounds, boundingClientRect,
        intersectionRect, isIntersecting and target.
     2. Append it to observer's internal [[QueuedEntries]] slot.
     3. Queue an intersection observer task for document.
   The entry is minted in the OBSERVER'S realm — §2.3 makes its `time` relative to that global's time origin and
   Web IDL makes a [NewObject] there — while step 3's task is queued for the DOCUMENT this walk is for, which is
   `ctx`. Those are two different realms whenever an implicit-root observer was constructed inside an iframe.
   `root` is NULL for a cross-origin-domain target, whose rootBounds §2.2 makes null. `unknown` is the walk on the
   true isIntersecting arm over an unknown peer answer, whose intersectionRect and ratio are unknown. */
static void io_queue_entry(JSContext *ctx, JSValueConst observer, JSValueConst state, JSValueConst frame_ts,
                           const IoRect *root, IoRect target_rect, IoRect inter, bool is_intersecting,
                           bool is_visible, CssPx ratio, JSValueConst target, const IoUpdateWalk *unknown)
{
    JSContext *rctx = io_realm(ctx, state);
    JSValue entries = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_ENTRIES);
    JSValue entry, entry_time, inter_v, ratio_v;

    (void)observer;
    /* §2.3's `time` — the relative high resolution time of the frame's moment, in the OBSERVER's environment.
       A value and not a flattened double: the frame's moment can be unknown external input, and §2.3's record
       takes JSValues. */
    entry_time = hr_time_relative(rctx, frame_ts);
    /* Named residual. Not covered: the unknown intersectionRect's members carry neither the interval this
       viewport's part of the target bounds them to nor their relation to the ratio. Next diff builds: a rectangle
       facet on the request's source the members and the ratio are read from. Absence shows as: a page branching
       on `intersectionRect.width` forking an arm wider than the target. Time, boundingClientRect and isVisible
       are this agent's own and stay concrete. */
    if (unknown) {
        DCHECK(unknown->shows && root == NULL,
               "an entry's intersection was made unknown on an arm where the peer shows nothing, or for a root "
               "this agent computed");
        inter_v = dom_rect_readonly_new_values(rctx,
                                               io_unknown(ctx, rctx, unknown, "intersectionRect.x", "DOMRectReadOnly", "x"),
                                               io_unknown(ctx, rctx, unknown, "intersectionRect.y", "DOMRectReadOnly", "y"),
                                               io_unknown(ctx, rctx, unknown, "intersectionRect.width", "DOMRectReadOnly",
                                                          "width"),
                                               io_unknown(ctx, rctx, unknown, "intersectionRect.height", "DOMRectReadOnly",
                                                          "height"));
    } else {
        inter_v = io_rect_value(rctx, inter);
    }
    if (unknown && !JS_IsUndefined(unknown->ratio)) {
        ratio_v = JS_DupValue(rctx, unknown->ratio);
    } else {
        ratio_v = viewport_env_derived(ratio, VIEWPORT_LENGTH_NUMBER,
                                       idl_member_types("IntersectionObserverEntry", "intersectionRatio"),
                                       JS_NewFloat64(rctx, ratio.px));
    }
    entry = intersection_observer_entry_new(rctx, entry_time,
                                            root ? io_rect_value(rctx, *root) : JS_NULL,
                                            io_rect_value(rctx, target_rect), inter_v,
                                            JS_NewBool(rctx, is_intersecting), JS_NewBool(rctx, is_visible),
                                            ratio_v, target);
    io_push(ctx, entries, entry);                                         /* step 2 */
    JS_FreeValue(ctx, entries);
    io_queue_task(ctx);                                                   /* step 3 */
}

/* §3.2.10 step 2.2.6's "target is a DESCENDANT OF THE INTERSECTION ROOT IN THE CONTAINING BLOCK CHAIN". */
static bool io_in_containing_chain(lxb_dom_node_t *target, lxb_dom_node_t *root)
{
    lxb_dom_element_t *c;

    /* A TARGET THAT GENERATES NO BOX IS IN NO CONTAINING BLOCK CHAIN AT ALL — §10.1 is defined over boxes — so
       it is not a descendant of the root in one, and step 2.2.6 skips it to step 2.2.11. */
    if (!element_view_has_box(target)) return false;
    c = used_value_containing_block_link(lxb_dom_interface_element(target)).element;
    while (c != NULL) {
        if (lxb_dom_interface_node(c) == root) return true;
        c = used_value_containing_block_link(c).element;
    }
    return false;
}

/* The questions §3.2.10 step 2.2 asks over unknown input, the fork keys of the branch seam: the frame's moment
   is unknown once a timer set with an unknown `timeout` has fired (core/timing/event_loop.h), and [[delay]] and
   [[thresholds]] are unknown where §3.2.1 placed a Number derived from unknown options. */
static const char *const IO_UPDATE_ASK[] = {
    NULL,
    "INTERSECTION OBSERVER §3.2.10 step 2.2.2: the time since the last update is less than delay",
    "INTERSECTION OBSERVER §3.2.10 step 2.2.13: a threshold is greater than intersectionRatio",
    "INTERSECTION OBSERVER §3.2.10 step 2.2.11: the parent's viewport shows part of the target",
};
enum { IO_ASK_NONE = 0, IO_ASK_THROTTLE, IO_ASK_THRESHOLD, IO_ASK_SHOWS };
/* The ask a target stands at (IoUpdateWalk.phase): step 2.2.2's, step 2.2.11's over an unknown peer answer, then
   step 2.2.13's walk over thresholds. */
enum { IOW_THROTTLE = 0, IOW_SHOWS, IOW_THRESHOLD };

/* The walk's position within one observer. */
static void io_walk_observer_start(IoUpdateWalk *w)
{
    w->t = w->k = 0;
    w->phase = IOW_THROTTLE;
    w->ask = w->answered = IO_ASK_NONE;
    w->holds = 0;
    w->pred = JS_UNDEFINED;
    w->peer = IO_PEER_UNASKED;
    w->req = 0;
    w->shows = 0;
    w->ratio = JS_UNDEFINED;
}

void intersection_observer_walk_start(IoUpdateWalk *w)
{
    w->job = NULL;
    w->o = 0;
    io_walk_observer_start(w);
}

void intersection_observer_walk_visit(JSContext *ctx, IoUpdateWalk *w, JSStepVisit *v)
{
    v->val(ctx, &w->pred);
    v->val(ctx, &w->ratio);
    v->tree(ctx, (void **)&w->job, NULL, 0, &layout_job_step_ops);
}

/* ECMAScript §13.8.2 The Subtraction Operator ( - ) over two moments, run as the interpreter runs it where
   either is unknown (the operator's own derivation, example included). Operands borrowed; owned result. */
static JSValue io_moment_minus(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    JSValue sp[2];

    if (!concolic_is(a) && !concolic_is(b)) {
        double x = 0, y = 0;

        DCHECK(JS_IsNumber(a) && JS_IsNumber(b),
               "§3.2.10 step 2.2.2 subtracted something that is neither a moment nor unknown input — the frame "
               "timestamp and a registration's lastUpdateTime are both moments on the event loop's clock");
        JS_ToFloat64(ctx, &x, a);
        JS_ToFloat64(ctx, &y, b);
        return JS_NewFloat64(ctx, x - y);
    }
    sp[0] = JS_DupValue(ctx, a);
    sp[1] = JS_DupValue(ctx, b);
    concolic_arith_hook(ctx, sp + 2, JS_CARITH_SUB, 2);   /* both freed, the result in sp[0] */
    return sp[0];
}

/* Answers `w->pred` as IO_UPDATE_ASK[ask] into *holds and releases it: a Boolean concolic_less_than decided is read.
   False where it is over an unknown and not yet answered, with the ask left in `w->ask` for the walk to put to the
   branch seam once its job is left (intersection_observer_update). */
static bool io_update_ask(JSContext *ctx, IoUpdateWalk *w, int ask, int *holds)
{
    DCHECK(ask > IO_ASK_NONE && ask < (int)(sizeof IO_UPDATE_ASK / sizeof IO_UPDATE_ASK[0]) && !JS_IsUndefined(w->pred),
           "§3.2.10 step 2.2 asked an ordering question it has no predicate or no name for");
    if (JS_IsBool(w->pred)) {
        *holds = JS_ToBool(ctx, w->pred);
    } else if (w->answered == ask) {
        *holds = w->holds;
        w->answered = IO_ASK_NONE;
    } else {
        DCHECK(w->answered == IO_ASK_NONE && w->ask == IO_ASK_NONE,
               "a target reached another ask than the one the walk had answered for it");
        w->ask = (uint8_t)ask;
        return false;
    }
    JS_FreeValue(ctx, w->pred);
    w->pred = JS_UNDEFINED;
    return true;
}

static const char IO_ASKER[] = "INTERSECTION OBSERVER §3.2.10 step 2.2's io_target_ask";

/* The layout io_root_bounds reads, asked under the walk's resting drive. */
static bool io_root_ask(JSContext *ctx, JSValueConst state, LayoutJobDrive *d)
{
    JSValue root = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_ROOT);
    lxb_dom_node_t *n = JS_IsNull(root) ? NULL : node_of(root);
    CssPx unused;

    JS_FreeValue(ctx, root);
    if (n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT) return element_view_client_rects_ask(lxb_dom_interface_element(n), d);
    return !viewport_exists(ctx) ||
           (scroll_bars_window_extent_ask(lxb_dom_interface_node(document_associated(ctx)), false, &unused) &&
            scroll_bars_window_extent_ask(lxb_dom_interface_node(document_associated(ctx)), true, &unused));
}

/* The layout steps 2.2.6 to 2.2.8 read of target `tn` against the root `rootn` (NULL for the implicit one), asked
   under the walk's resting drive: its rectangle's, and that of each clip on its containing block chain. `*links` is
   the chain's length. */
static bool io_target_ask(lxb_dom_node_t *tn, const lxb_dom_node_t *rootn, LayoutJobDrive *d, size_t *links)
{
    lxb_dom_element_t *c = lxb_dom_interface_element(tn);

    *links = 1;
    if (!element_view_client_rects_ask(c, d)) return false;
    if (!element_view_has_box(tn)) return true;
    while ((c = used_value_containing_block_link(c).element) != NULL && lxb_dom_interface_node(c) != rootn) {
        ++*links;
        if (scroll_container_content_clip_is(c) && !element_view_client_rects_ask(c, d)) return false;
    }
    return true;
}

/* What one activation of the walk over a document's observers takes (intersection_observer_update). `rc` is the
   step code the ask of the peer parked with, 0 where it did not. */
typedef struct {
    IoUpdateWalk *w;
    JSValueConst  frame_ts;
    int           rc;
} IoUpdateRun;

/* §3.2.10 step 2.2, for ONE target of ONE observer.

   HOW THIS SECTION'S STEPS ARE NUMBERED HERE, STATED ONCE SO NO SITE BELOW RE-DERIVES IT. §3.2.10 has exactly
   TWO top-level steps — "Let observer list be…" and "For each observer in observer list" — and the per-target
   work is the SECOND sub-step of the second of those, so every number below is a full outline path `2.2.N`
   over a list of 21. Each parent holds exactly ONE list, so the path is unambiguous. THE SECTION ITSELF
   SPELLS THESE BARE — steps 2.2.5 and 2.2.6 say "skip to step 11", meaning the eleventh member of this same
   list — and that cross-reference is what fixes the numbering: counting to it lands on "Let isIntersecting be
   true if targetRect and rootBounds intersect or are edge-adjacent", which is step 2.2.11 below.
   WHAT THIS REPLACES, BECAUSE THE WRONG FORM IS THE INTUITIVE ONE: these were `3.N` throughout, which is one
   nesting level FLATTENED — reading the two d2 items as top-level peers promotes them to steps 2 and 3 and
   makes the per-target list "3.N". The second component was right at all 21 sites; only the prefix named a
   top-level step §3.2.10 does not have. The rest of this tree already writes them BARE (core/dom/
   element_view.h's "step 9", core/css/css_length.h's "steps 9 and 10", core/css/css_math.c's "step 12"), so
   this file was the one that disagreed with its siblings and with the section. §3.2.7's and §3.2.5's own
   `3.N` sub-numbers elsewhere in this file are CORRECT and untouched: each of those sections really does have
   a step 3 that holds exactly one list.
   False ("not yet") where the target's layout rests or it reached an ask over an unknown (`w->ask`). */
static bool io_update_target(JSContext *ctx, IoUpdateRun *run, LayoutJobDrive *d, JSValueConst observer,
                             JSValueConst state, JSValueConst target, IoRoot root)
{
    IoUpdateWalk *w = run->w;
    JSValueConst frame_ts = run->frame_ts;
    JSValue reg = io_registration(ctx, target, observer);                 /* step 2.2.1 */
    JSValue thresholds;
    lxb_dom_node_t *tn = node_of(target), *rootn;
    IoRect target_rect, inter, root_bounds = root.bounds;
    CssPx target_area, inter_area, ratio;
    double prev_index, delay = 0.0;
    uint32_t nth, threshold_index = 0;
    bool is_intersecting = false, reported, is_visible = false, prev_intersecting, prev_visible, skipped = false;
    LayoutJobServed served;
    size_t links;
    int holds = 0;
    JSValue v;

    DCHECK(JS_IsObject(reg),
           "§3.2.10 step 2.2.1 found no registration record for a target in an observer's "
           "[[ObservationTargets]] — §3.2.2 appends the two together and §3.2.3 removes them together");
    if (w->phase == IOW_THROTTLE) {
        /* Step 2.2.2, "time - lastUpdateTime < delay", run as the page's own operators run it, and asked. */
        if (JS_IsUndefined(w->pred)) {
            JSValue last = JS_GetPropertyUint32(ctx, reg, IOR_LAST_UPDATE);
            JSValue since = io_moment_minus(ctx, frame_ts, last);

            v = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_DELAY);
            /* The event loop's clock does not go back, so no time since the last update is less than a delay of 0. */
            w->pred = JS_IsNumber(v) && JS_ToFloat64(ctx, &delay, v) == 0 && delay <= 0.0
                          ? JS_FALSE : concolic_less_than(ctx, since, v);
            JS_FreeValue(ctx, v);
            JS_FreeValue(ctx, since);
            JS_FreeValue(ctx, last);
        }
        if (!io_update_ask(ctx, w, IO_ASK_THROTTLE, &holds)) { JS_FreeValue(ctx, reg); return false; }
        if (holds) { JS_FreeValue(ctx, reg); return true; }                  /* step 2.2.2 */
        JS_DefinePropertyValueUint32(ctx, reg, IOR_LAST_UPDATE, JS_DupValue(ctx, frame_ts),
                                     JS_PROP_C_W_E);     /* step 2.2.3 */
        w->phase = IOW_SHOWS;
        w->k = 0;
    }

    /* step 2.2.4 */
    target_rect.x = target_rect.y = target_rect.w = target_rect.h = css_px(0.0);
    inter = target_rect;

    v = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_ROOT);
    rootn = JS_IsNull(v) ? NULL : node_of(v);
    JS_FreeValue(ctx, v);
    if (rootn != NULL && lxb_dom_interface_node(tn->owner_document) !=
                         (rootn->type == LXB_DOM_NODE_TYPE_DOCUMENT
                          ? rootn : lxb_dom_interface_node(rootn->owner_document)))
        skipped = true;                                                   /* step 2.2.5 */
    if (!skipped) {
        if (!io_target_ask(tn, rootn, d, &links)) { JS_FreeValue(ctx, reg); return false; }
        thread_work_charge(THREAD_WORK_DOM_WALK, links);
    }
    layout_job_served_begin(&served, IO_ASKER);
    if (!skipped && rootn != NULL && rootn->type == LXB_DOM_NODE_TYPE_ELEMENT && !io_in_containing_chain(tn, rootn))
        skipped = true;                                                   /* step 2.2.6 */
    /* css-contain-2 §4.5, 1: skipped contents "are never intersecting the intersection root". */
    if (!skipped && display_lock_over(tn, false) != NULL) skipped = true;
    if (!skipped) {
        target_rect = io_bounding_box(tn);                                /* step 2.2.7 */
        /* step 2.2.8, and step 2.2.11's isIntersecting: "true if targetRect and rootBounds intersect or are
           edge-adjacent". Chrome 155 answers whether the intersection survived every clip edge-inclusively
           instead, so a target a scroll container clips away is not intersecting (io_compute_intersection). */
        is_intersecting = io_compute_intersection(ctx, tn, state, root, &inter);
    }
    /* Chrome 155 reports a zero rootBounds for a target steps 2.2.5 and 2.2.6 skip or that generates no box
       (rows a, b and c of layout11-chrome/io7.html), where the section reports the root intersection
       rectangle. */
    if (skipped || !element_view_has_box(tn))
        root_bounds.x = root_bounds.y = root_bounds.w = root_bounds.h = css_px(0.0);
    layout_job_served_end(&served);
    /* Step 2.2.11 over a declined peer answer: `inter` is the most of the target the peer could show, and whether
       it shows any is the world's unknown, asked once per target. */
    if (root.unknown && is_intersecting) {
        if (w->phase == IOW_SHOWS) {
            if (JS_IsUndefined(w->pred))
                w->pred = io_unknown(ctx, ctx, w, "isIntersecting", "IntersectionObserverEntry", "isIntersecting");
            if (!io_update_ask(ctx, w, IO_ASK_SHOWS, &holds)) { JS_FreeValue(ctx, reg); return false; }
            w->shows = (uint8_t)(holds != 0);
        }
        is_intersecting = w->shows;
        if (!is_intersecting) inter.x = inter.y = inter.w = inter.h = css_px(0.0);
    }
    w->phase = IOW_THRESHOLD;
    target_area = css_px_mul(target_rect.w, target_rect.h);               /* step 2.2.9 */
    inter_area = css_px_mul(inter.w, inter.h);                            /* step 2.2.10 */
    /* step 2.2.12 */
    ratio = target_area.px != 0.0 ? css_px_div(inter_area, target_area)
                                  : css_px(is_intersecting ? 1.0 : 0.0);
    /* Over a declined peer answer the ratio of a target with an area, on the arm where some of it shows. */
    if (root.unknown && is_intersecting && target_area.px != 0.0 && JS_IsUndefined(w->ratio))
        w->ratio = io_unknown(ctx, ctx, w, "intersectionRatio", "IntersectionObserverEntry", "intersectionRatio");
    /* STEP 2.2.13 — "the index of the FIRST entry in observer.thresholds whose value is GREATER THAN
       intersectionRatio, or the LENGTH of thresholds if intersectionRatio is greater than or equal to the last
       entry". The list is sorted ascending by §3.2.1 step 7, so the first such index is the walk's first hit
       and the fall-through is the length. */
    thresholds = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_THRESHOLDS);
    nth = io_len(ctx, thresholds);
    DCHECK(nth > 0, "an IntersectionObserver's thresholds list is empty — §3.2.1 step 8 appends 0 to an empty "
                    "one, so the list always has at least one entry by the time the constructor returns");
    threshold_index = nth;
    for (; w->k < nth; w->k++) {
        if (JS_IsUndefined(w->pred)) {
            JSValue t = JS_GetPropertyUint32(ctx, thresholds, w->k);
            double tv = 0.0;

            if (JS_IsUndefined(w->ratio)) {
                w->pred = concolic_less_than(ctx, JS_NewFloat64(ctx, ratio.px), t);
            } else if (JS_IsNumber(t) && JS_ToFloat64(ctx, &tv, t) == 0 && tv <= 0.0) {
                /* Step 2.2.12's ratio is a quotient of two areas, so no threshold of 0 is greater than it. */
                w->pred = JS_FALSE;
            } else {
                w->pred = concolic_less_than(ctx, w->ratio, t);
            }
            JS_FreeValue(ctx, t);
        }
        if (!io_update_ask(ctx, w, IO_ASK_THRESHOLD, &holds)) {
            JS_FreeValue(ctx, thresholds);
            JS_FreeValue(ctx, reg);
            return false;
        }
        if (holds) { threshold_index = w->k; break; }
    }
    JS_FreeValue(ctx, thresholds);
    /* Step 2.2.11's isIntersecting as Chrome 155 reports it: also gated on step 2.2.13's index, so a target that
       meets the root with a ratio below the first threshold is not intersecting. Measured in Chrome for Testing
       155.0.8059.84: threshold 0.5 at ratio 0.2 reports false, threshold 1.1754943508222875e-38 over an
       edge-adjacent target reports false, and threshold 0 over the same target reports true (no threshold is
       greater than its ratio of 0, so the index is 1). The geometric answer still decides step 2.2.12's ratio and
       whether the entry carries a declined peer's unknowns. */
    reported = is_intersecting && threshold_index > 0;

    is_visible = io_compute_visibility(ctx, state);                       /* step 2.2.14 */
    prev_index = io_num_at(ctx, reg, IOR_PREV_THRESHOLD);                 /* step 2.2.15 */
    v = JS_GetPropertyUint32(ctx, reg, IOR_PREV_INTERSECTING);            /* step 2.2.16 */
    prev_intersecting = JS_ToBool(ctx, v) > 0;
    JS_FreeValue(ctx, v);
    v = JS_GetPropertyUint32(ctx, reg, IOR_PREV_VISIBLE);                 /* step 2.2.17 */
    prev_visible = JS_ToBool(ctx, v) > 0;
    JS_FreeValue(ctx, v);
    if ((double)threshold_index != prev_index || reported != prev_intersecting ||
        is_visible != prev_visible) {                                     /* step 2.2.18 */
        layout_job_told_page();
        io_queue_entry(ctx, observer, state, frame_ts, root.peer ? NULL : &root_bounds, target_rect, inter,
                       reported, is_visible, ratio, target, root.unknown && is_intersecting ? w : NULL);
    }
    JS_DefinePropertyValueUint32(ctx, reg, IOR_PREV_THRESHOLD, JS_NewFloat64(ctx, (double)threshold_index),
                                 JS_PROP_C_W_E); /* 2.2.19 */
    JS_DefinePropertyValueUint32(ctx, reg, IOR_PREV_INTERSECTING, JS_NewBool(ctx, reported),
                                 JS_PROP_C_W_E);         /* 2.2.20 */
    JS_DefinePropertyValueUint32(ctx, reg, IOR_PREV_VISIBLE, JS_NewBool(ctx, is_visible),
                                 JS_PROP_C_W_E);                   /* 2.2.21 */
    JS_FreeValue(ctx, reg);
    JS_FreeValue(ctx, w->ratio);
    w->ratio = JS_UNDEFINED;
    return true;
}

/* §3.2.10 step 2 for observer `w->o`, whose state is `state`, answering as io_update_target does. */
static bool io_update_observer(JSContext *ctx, IoUpdateRun *run, LayoutJobDrive *d, JSValueConst observer,
                               JSValueConst state)
{
    IoUpdateWalk *w = run->w;
    JSValue targets;
    IoRoot root;
    uint32_t n;
    bool done = true;

    if (!io_root_in_tree(ctx, state)) return true;                        /* step 1's own predicate */
    if (!window_proxy_is_top_level(document_window_proxy(ctx)) && io_root_is_implicit(ctx, state)) {
        run->rc = io_peer_ask(ctx, w);
        if (run->rc) return false;
    }
    if (!io_root_ask(ctx, state, d)) return false;
    root = io_root_bounds(ctx, state, w);                                 /* step 2.1 */
    targets = JS_GetPropertyUint32(ctx, (JSValue)state, IO_S_TARGETS);
    n = io_len(ctx, targets);
    /* STEP 2.2 — "for each target … PROCESSED IN THE SAME ORDER THAT observe() WAS CALLED on each target",
       which is the order §3.2.2 step 4 appended them in and therefore index order. */
    while (done && w->t < n) {
        JSValue target = JS_GetPropertyUint32(ctx, targets, w->t);

        done = io_update_target(ctx, run, d, observer, state, target, root);
        JS_FreeValue(ctx, target);
        if (!done) break;
        DCHECK(JS_IsUndefined(w->pred), "a target's step 2.2 finished holding an unasked predicate");
        w->phase = IOW_THROTTLE;
        w->k = 0;
        w->t++;
        done = !layout_job_drive_spent(d);
    }
    JS_FreeValue(ctx, targets);
    return done;
}

/* The walk's one activation, a LayoutJobRun: step 2 over the observers from `w->o`. */
static bool io_update_run(JSContext *ctx, void *arg, LayoutJobDrive *d)
{
    IoUpdateRun *run = arg;
    JSValue list = io_doc_list(ctx);
    uint32_t n = io_len(ctx, list);
    bool done = true;

    /* An observer constructed while the walk rests has no target of this frame's, so one appended changes nothing. */
    for (; done && run->w->o < n; run->w->o++) {
        JSValue observer = JS_GetPropertyUint32(ctx, list, run->w->o), state = io_state(ctx, observer);

        DCHECK(!JS_IsException(state), "a document's Intersection Observer list holds something that is not an "
                                       "IntersectionObserver");
        done = io_update_observer(ctx, run, d, observer, state);
        JS_FreeValue(ctx, state);
        JS_FreeValue(ctx, observer);
        if (!done) break;
        io_walk_observer_start(run->w);
    }
    JS_FreeValue(ctx, list);
    return done || run->rc != 0 || run->w->ask != IO_ASK_NONE;
}

int intersection_observer_update(JSContext *ctx, JSStepHdr *hdr, IoUpdateWalk *w, JSValueConst frame_ts)
{
    IoUpdateRun run = { .w = w, .frame_ts = frame_ts };
    int rc, holds = 0;

    for (;;) {
        /* An ask forks. The job is dropped before it and asked for nothing until it is answered, so both arms and a
           replay of either go on from the same state and charge the same work. */
        if (w->job == NULL) {
            if (w->ask != IO_ASK_NONE) {
                rc = step_tobool_run(ctx, hdr, w->pred, IO_UPDATE_ASK[w->ask], &holds);
                if (rc) return rc;
                w->holds = holds != 0;
                w->answered = w->ask;   /* read where the target is reached, which its root's layout may rest before */
                w->ask = IO_ASK_NONE;
            }
            w->job = layout_job_take_for_picture();
        }
        rc = layout_job_activate(ctx, hdr, w->job, io_update_run, &run);
        if (rc == JS_STEP_YIELD) METRIC_ADD(intersect_rests, 1);
        if (rc) return rc;
        if (run.rc) return run.rc;
        layout_job_release(w->job);
        w->job = NULL;
        if (w->ask == IO_ASK_NONE) break;
    }
    intersection_observer_walk_start(w);
    return 0;
}

bool intersection_observer_pending(JSContext *ctx)
{
    JSValue list = io_doc_list(ctx);
    uint32_t n = io_len(ctx, list), i, k, nt;
    bool pending = false;

    for (i = 0; i < n && !pending; i++) {
        JSValue observer = JS_GetPropertyUint32(ctx, list, i);
        JSValue state = io_state(ctx, observer), targets;

        DCHECK(!JS_IsException(state), "a document's Intersection Observer list holds something that is not "
                                       "an IntersectionObserver");
        if (!io_root_in_tree(ctx, state)) {
            JS_FreeValue(ctx, state);
            JS_FreeValue(ctx, observer);
            continue;
        }
        targets = JS_GetPropertyUint32(ctx, state, IO_S_TARGETS);
        nt = io_len(ctx, targets);
        for (k = 0; k < nt && !pending; k++) {
            JSValue target = JS_GetPropertyUint32(ctx, targets, k);
            JSValue reg = io_registration(ctx, target, observer);

            /* §3.4.2's second condition, derived: an entry has never been queued for this target exactly while
               its previousThresholdIndex is still the −1 §3.2.2 set. */
            if (JS_IsObject(reg) && io_num_at(ctx, reg, IOR_PREV_THRESHOLD) < 0.0) pending = true;
            JS_FreeValue(ctx, reg);
            JS_FreeValue(ctx, target);
        }
        JS_FreeValue(ctx, targets);
        JS_FreeValue(ctx, state);
        JS_FreeValue(ctx, observer);
    }
    JS_FreeValue(ctx, list);
    return pending;
}

static lxb_dom_element_t *io_target_out_of_view(JSContext *ctx, bool (*skip)(void *arg, lxb_dom_element_t *t),
                                                void *arg)
{
    JSValue list = io_doc_list(ctx);
    uint32_t n = io_len(ctx, list), i, k, nt;
    lxb_dom_element_t *found = NULL;

    for (i = 0; i < n && !found; i++) {
        JSValue observer = JS_GetPropertyUint32(ctx, list, i);
        JSValue state = io_state(ctx, observer), targets;

        DCHECK(!JS_IsException(state), "a document's Intersection Observer list holds something that is not "
                                       "an IntersectionObserver");
        if (io_root_in_tree(ctx, state)) {
            targets = JS_GetPropertyUint32(ctx, state, IO_S_TARGETS);
            nt = io_len(ctx, targets);
            for (k = 0; k < nt && !found; k++) {
                JSValue target = JS_GetPropertyUint32(ctx, targets, k);
                JSValue reg = io_registration(ctx, target, observer);
                lxb_dom_node_t *t = node_of(target);

                if (JS_IsObject(reg) && io_num_at(ctx, reg, IOR_PREV_THRESHOLD) >= 0.0) {
                    JSValue v = JS_GetPropertyUint32(ctx, reg, IOR_PREV_INTERSECTING);
                    bool intersecting = JS_ToBool(ctx, v) > 0;

                    JS_FreeValue(ctx, v);
                    if (!intersecting && t && element_view_has_box(t) &&
                        !(skip && skip(arg, lxb_dom_interface_element(t))))
                        found = lxb_dom_interface_element(t);
                }
                JS_FreeValue(ctx, reg);
                JS_FreeValue(ctx, target);
            }
            JS_FreeValue(ctx, targets);
        }
        JS_FreeValue(ctx, state);
        JS_FreeValue(ctx, observer);
    }
    JS_FreeValue(ctx, list);
    return found;
}

/* The scheduler asks this between two of a flow's steps, with no step machine holding a layout job, so the
   targets' geometry is read on a job entered for the question. NAMED RESIDUAL. Not covered: the read runs whole,
   with no resting drive. Next: the question asked from a step machine owning the job, resting between targets.
   How its absence shows: a slice overrun at the scheduler's quiescence rung with `_layoutJobRests` flat. */
lxb_dom_element_t *intersection_observer_target_out_of_view(JSContext *ctx,
                                                            bool (*skip)(void *arg, lxb_dom_element_t *t),
                                                            void *arg)
{
    LayoutJob *job = layout_job_take_for_picture();
    lxb_dom_element_t *found;

    layout_job_enter(job);
    found = io_target_out_of_view(ctx, skip, arg);
    layout_job_leave(job);
    layout_job_release(job);
    return found;
}

/* ---- §3.2.5 NOTIFY INTERSECTION OBSERVERS ----------------------------------------------------------------- */

#define IO_NOTIFY_STAGES(X) \
    X(IO_NOTIFY_CALLBACK, "INTERSECTION OBSERVER §3.2.5 step 3.5 (invoking observer's callback with " \
                          "« queue, observer » and observer as the callback this value), one observer per rest") \
    X(IO_NOTIFY_REPORT,   "INTERSECTION OBSERVER §3.2.5 step 3.5's \"if this throws an exception, REPORT THE " \
                          "EXCEPTION\", which is HTML §8.1.4.6 (it fires an `error` event at the global)")
enum { IO_NOTIFY_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const IO_NOTIFY_STEPS[] = { IO_NOTIFY_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct JSIoNotify {
    JSStepHdr hdr;        /* FIRST — the driver writes the def and the operand bounds through it */
    JSValue   notify;     /* step 2's list of observers, UNDEFINED before step 1 has run */
    uint32_t  i;
    JSValue   cur;        /* the observer whose callback is in flight (owned) */
    JSValue   records;    /* step 3.2's clone, held across the park because it IS the argument */
    uint8_t   phase;      /* step_call_run's own */
    /* HAVE THE OWNED FIELDS BEEN PLACED YET. Its own byte and not a JS_IsUndefined test, because a step state
       arrives js_mallocz'd and a ZEROED JSValue is the INTEGER 0 — so every value on a fresh state reads as
       already set, and "have I begun" would always answer yes. */
    uint8_t   started;
    uint8_t   checkpointing;   /* a callback returned: its clean up's checkpoint is owed before the report */
    uint8_t   reporting;
    JSValue   exc;
    ReportExceptionWork rep;
    JSValue   cb[4];      /* [this, callback, queue, observer] */
} JSIoNotify;

static void js_io_notify_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSIoNotify *s = st;
    int k;

    v->val(ctx, &s->notify);
    v->val(ctx, &s->cur);
    v->val(ctx, &s->records);
    v->val(ctx, &s->exc);
    report_exception_work_visit(ctx, &s->rep, v);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static JSValue js_io_notify_fini(JSContext *ctx, void *st, bool take_result)
{
    (void)ctx;
    (void)st;
    (void)take_result;
    return JS_UNDEFINED;
}

static int js_io_notify_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSIoNotify *s = st;
    int r, k;

    DCHECK(s->hdr.stage == IO_NOTIFY_CALLBACK || s->hdr.stage == IO_NOTIFY_REPORT,
           "notify intersection observers resumed into a stage §3.2.5 does not have");
    if (!s->started) {
        JSValue list;

        /* EVERY OWNED FIELD IS PLACED BEFORE THE FIRST THING THAT CAN FAIL — the failure path tears the state
           down through `fini`, which frees exactly what the state holds. */
        s->notify = s->cur = s->records = s->exc = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        report_exception_work_start(&s->rep);
        s->reporting = s->checkpointing = 0;
        s->started = 1;
        s->i = 0;
        /* STEP 1: "set document's IntersectionObserverTaskQueued flag to false", BEFORE the walk — so an
           observation queued by one of these callbacks schedules a NEW task rather than joining the batch
           being delivered. */
        list = io_doc_list(ctx);
        JS_SetProperty(ctx, list, g_atom_queued, JS_FALSE);
        s->notify = io_clone(ctx, list);                               /* step 2 */
        JS_FreeValue(ctx, list);
    }
    for (;;) {
        JSValue ignored = JS_UNDEFINED, cbfn, ostate;

        /* Web IDL §3.12 "Invoking callback functions"' return step cleans up after running script, whose HTML
           §8.1.4.4 step 3 performs a microtask checkpoint, before a "report" exception is reported. */
        if (s->checkpointing) {
            r = step_checkpoint_run(ctx, &s->hdr);
            if (r) return r;
            s->checkpointing = 0;
        }
        if (s->reporting) {
            r = report_exception_run(ctx, &s->rep, s->exc, cb_result, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;
            s->reporting = 0;
            STEP_GOTO(s->hdr.stage, IO_NOTIFY_CALLBACK, &s->phase, NULL);
            JS_FreeValue(ctx, s->exc);
            s->exc = JS_UNDEFINED;
        }
        if (JS_IsUndefined(s->cur)) {
            /* STEP 3: the next observer with something to deliver. Step 3.1 skips an observer whose
               [[QueuedEntries]] is empty, and steps 3.2 and 3.3 take and clear the queue. */
            for (;;) {
                JSValue observer, entries;
                JSContext *rctx;

                if (s->i >= io_len(ctx, s->notify)) {
                    JS_FreeValue(ctx, s->notify);
                    s->notify = JS_UNDEFINED;
                    JS_FreeValue(ctx, cb_result);
                    return JS_STEP_DONE;
                }
                observer = JS_GetPropertyUint32(ctx, s->notify, s->i++);
                ostate = io_state(ctx, observer);
                DCHECK(!JS_IsException(ostate),
                       "a document's Intersection Observer list holds something that is not an "
                       "IntersectionObserver");
                if (!io_root_in_tree(ctx, ostate)) {                   /* step 2's own predicate */
                    JS_FreeValue(ctx, ostate);
                    JS_FreeValue(ctx, observer);
                    continue;
                }
                entries = JS_GetPropertyUint32(ctx, ostate, IO_S_ENTRIES);
                if (io_len(ctx, entries) == 0) {                       /* step 3.1 */
                    JS_FreeValue(ctx, entries);
                    JS_FreeValue(ctx, ostate);
                    JS_FreeValue(ctx, observer);
                    continue;
                }
                /* THE ARGUMENT IS BUILT IN THE OBSERVER'S REALM, because Web IDL converts the callback's
                   `sequence<IntersectionObserverEntry>` in the callback's own realm and the entries are that
                   realm's objects already. */
                rctx = io_realm(ctx, ostate);
                s->records = io_clone(rctx, entries);                  /* step 3.2 */
                JS_FreeValue(ctx, entries);
                JS_DefinePropertyValueUint32(ctx, ostate, IO_S_ENTRIES, JS_NewArray(ctx),
                                             JS_PROP_C_W_E);   /* step 3.3 */
                JS_FreeValue(ctx, ostate);
                s->cur = observer;
                break;
            }
        }
        /* STEP 3.5 — the page's callback, with `this` = observer and « queue, observer ». */
        {
            JSValueConst args[2];

            ostate = io_state(ctx, s->cur);
            DCHECK(!JS_IsException(ostate), "the notify walk lost its observer's state mid-callback");
            cbfn = JS_GetPropertyUint32(ctx, ostate, IO_S_CALLBACK);   /* step 3.4 */
            JS_FreeValue(ctx, ostate);
            args[0] = s->records;
            args[1] = s->cur;
            r = step_call_run(ctx, &s->phase, s->cb, 4, cbfn, s->cur, 2, args, cb_result, &ignored,
                              out_cb, out_argc);
            JS_FreeValue(ctx, cbfn);
            cb_result = JS_UNDEFINED;
            if (r > 0) return JS_STEP_CALL;
        }
        /* "If this throws an exception, REPORT THE EXCEPTION": the walk goes on to the next observer. Without
           it one throwing callback would tear the task down and every observer behind it would silently never
           be notified. */
        if (JS_IsException(ignored)) {
            ignored = JS_UNDEFINED;
            s->exc = JS_GetException(ctx);
            s->reporting = 1;
            STEP_GOTO(s->hdr.stage, IO_NOTIFY_REPORT, &s->phase, NULL);
        }
        JS_FreeValue(ctx, ignored);   /* IntersectionObserverCallback returns undefined; anything else goes */
        JS_FreeValue(ctx, s->cur);
        JS_FreeValue(ctx, s->records);
        s->cur = s->records = JS_UNDEFINED;
        s->checkpointing = 1;
    }
}

static const JSTrampStepDef js_io_notify_def = {
    sizeof(JSIoNotify), js_io_notify_step, js_io_notify_fini, 0,
    /* Step 3.5 reports rather than propagates, so the callback's abrupt completion is this machine's own VALUE
       and must be delivered back to step() instead of tearing the task down. */
    .catches_abrupt = 1, .visit = js_io_notify_visit,
    .algorithm = "INTERSECTION OBSERVER §3.2.5 notify intersection observers",
    .steps = IO_NOTIFY_STEPS,
    .host_steps = 1   /* the realm slot's driver is only ever a queued task's callee */
};

/* ---- §2.2's ATTRIBUTES ------------------------------------------------------------------------------------ */

static JSValue js_io_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue state = io_state(ctx, this_val), v;

    if (JS_IsException(state)) return JS_EXCEPTION;
    switch ((IoMember)magic) {
    case IO_ROOT:             v = JS_GetPropertyUint32(ctx, state, IO_S_ROOT); break;
    case IO_THRESHOLDS:       v = JS_GetPropertyUint32(ctx, state, IO_S_THRESHOLDS); break;
    case IO_DELAY:            v = JS_GetPropertyUint32(ctx, state, IO_S_DELAY); break;
    case IO_TRACK_VISIBILITY: v = JS_GetPropertyUint32(ctx, state, IO_S_TRACK_VISIBILITY); break;
    case IO_ROOT_MARGIN:
    case IO_SCROLL_MARGIN: {
        JSValue m = JS_GetPropertyUint32(ctx, state,
                                         magic == IO_ROOT_MARGIN ? IO_S_ROOT_MARGIN : IO_S_SCROLL_MARGIN);

        v = io_serialize_margin(ctx, m);
        JS_FreeValue(ctx, m);
        break;
    }
    default:
        JS_FreeValue(ctx, state);
        DFAIL("an IntersectionObserver attribute was read with a magic no member of §2.2 declares — the magic "
              "IS the member, so an unknown one means a name was installed without a case to answer it");
        return JS_UNDEFINED;
    }
    JS_FreeValue(ctx, state);
    return v;
}

/* ---- §3.2.2, §3.2.3, disconnect and takeRecords ----------------------------------------------------------- */

/* §3.2.2 "OBSERVE A TARGET Element":
     1. If target is in observer's [[ObservationTargets]] slot, return.
     2. Let intersectionObserverRegistration be a record with observer set to observer,
        previousThresholdIndex set to -1, previousIsIntersecting false and previousIsVisible false.
     3. Append it to target's [[RegisteredIntersectionObservers]] slot.
     4. Add target to observer's [[ObservationTargets]] slot. */
static void io_observe(JSContext *ctx, JSValueConst this_val, JSValueConst state, JSValueConst target)
{
    JSValue targets, list, rec;
    uint32_t n, i;

    targets = JS_GetPropertyUint32(ctx, state, IO_S_TARGETS);
    n = io_len(ctx, targets);
    for (i = 0; i < n; i++) {                                             /* step 1 */
        JSValue t = JS_GetPropertyUint32(ctx, targets, i);
        bool same = JS_VALUE_GET_PTR(t) == JS_VALUE_GET_PTR(target);

        JS_FreeValue(ctx, t);
        if (same) {
            JS_FreeValue(ctx, targets);
            return;
        }
    }
    rec = JS_NewArray(ctx);                                               /* step 2 */
    CHECK(!JS_IsException(rec), "an IntersectionObserverRegistration could not be allocated");
    JS_DefinePropertyValueUint32(ctx, rec, IOR_OBSERVER, JS_DupValue(ctx, this_val), JS_PROP_C_W_E);
    /* §3.1.2's previousThresholdIndex is "a number between -1 and the length of thresholds (inclusive)", and
       −1 is what §3.4.2's "no entry has yet been queued" is read off — see intersection_observer.h. */
    JS_DefinePropertyValueUint32(ctx, rec, IOR_PREV_THRESHOLD, JS_NewFloat64(ctx, -1.0), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, IOR_PREV_INTERSECTING, JS_FALSE, JS_PROP_C_W_E);
    /* §3.1.2's lastUpdateTime, which §3.2.2 does not name and §3.2.10 step 2.2.2 reads. Zero is the time origin,
       so the first frame's `time - 0 < delay` is false for the `delay: 0` every observer that did not opt in
       has — which is what makes an un-delayed observer report on the very first frame. */
    JS_DefinePropertyValueUint32(ctx, rec, IOR_LAST_UPDATE, JS_NewFloat64(ctx, 0.0), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, IOR_PREV_VISIBLE, JS_FALSE, JS_PROP_C_W_E);
    list = io_reg_list(ctx, target, 1);
    io_push(ctx, list, rec);                                              /* step 3 */
    JS_FreeValue(ctx, list);
    io_push(ctx, targets, JS_DupValue(ctx, target));                      /* step 4 */
    JS_FreeValue(ctx, targets);
}

static JSValue js_io_observe(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue state = io_state(ctx, this_val);

    (void)argc; (void)magic;
    if (JS_IsException(state)) return JS_EXCEPTION;
    DCHECK(argc >= 1 && element_is(argv[0]),
           "observe reached its body without the Element its declaration requires — `observe(Element target)` "
           "is a REQUIRED interface-typed argument, so the declared type is what makes everything else a "
           "TypeError before step 1");
    io_observe(ctx, this_val, state, argv[0]);
    JS_FreeValue(ctx, state);
    return JS_UNDEFINED;
}

/* §3.2.3 "UNOBSERVE A TARGET Element" — remove the registration record whose observer is this from target's
   list, if present, and remove target from this's [[ObservationTargets]], if present. */
static void io_unobserve(JSContext *ctx, JSValueConst this_val, JSValueConst state, JSValueConst target)
{
    JSValue targets, list;
    uint32_t n, i, out = 0;

    list = io_reg_list(ctx, target, 0);
    if (JS_IsObject(list)) {
        n = io_len(ctx, list);
        for (i = 0; i < n; i++) {
            JSValue e = JS_GetPropertyUint32(ctx, list, i);
            JSValue ob = JS_GetPropertyUint32(ctx, e, IOR_OBSERVER);
            bool drop = JS_VALUE_GET_PTR(ob) == JS_VALUE_GET_PTR(this_val);

            JS_FreeValue(ctx, ob);
            if (drop) { JS_FreeValue(ctx, e); continue; }
            JS_DefinePropertyValueUint32(ctx, list, out++, e, JS_PROP_C_W_E);
        }
        if (out != n) io_set_len(ctx, list, out);
    }
    JS_FreeValue(ctx, list);
    targets = JS_GetPropertyUint32(ctx, state, IO_S_TARGETS);
    n = io_len(ctx, targets);
    for (i = 0, out = 0; i < n; i++) {
        JSValue t = JS_GetPropertyUint32(ctx, targets, i);

        if (JS_VALUE_GET_PTR(t) == JS_VALUE_GET_PTR(target)) { JS_FreeValue(ctx, t); continue; }
        JS_DefinePropertyValueUint32(ctx, targets, out++, t, JS_PROP_C_W_E);
    }
    if (out != n) io_set_len(ctx, targets, out);
    JS_FreeValue(ctx, targets);
}

static JSValue js_io_unobserve(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue state = io_state(ctx, this_val);

    (void)argc; (void)magic;
    if (JS_IsException(state)) return JS_EXCEPTION;
    DCHECK(argc >= 1 && element_is(argv[0]),
           "unobserve reached its body without the Element its declaration requires — `unobserve(Element "
           "target)` is a REQUIRED interface-typed argument");
    io_unobserve(ctx, this_val, state, argv[0]);
    JS_FreeValue(ctx, state);
    return JS_UNDEFINED;
}

void intersection_observer_observe(JSContext *ctx, JSValueConst observer, JSValueConst target)
{
    JSValue state = io_state(ctx, observer);

    DCHECK(!JS_IsException(state) && element_is(target),
           "the user agent's observe was handed something that is not an IntersectionObserver, or a target "
           "that is not an Element");
    io_observe(ctx, observer, state, target);
    JS_FreeValue(ctx, state);
}

void intersection_observer_unobserve(JSContext *ctx, JSValueConst observer, JSValueConst target)
{
    JSValue state = io_state(ctx, observer);

    DCHECK(!JS_IsException(state) && element_is(target),
           "the user agent's unobserve was handed something that is not an IntersectionObserver, or a target "
           "that is not an Element");
    io_unobserve(ctx, observer, state, target);
    JS_FreeValue(ctx, state);
}

/* §2.2's `disconnect()` — for each target in [[ObservationTargets]]: remove the registration record whose
   observer is this from that target's list, and remove the target from [[ObservationTargets]].
   IT DOES NOT CLEAR [[QueuedEntries]], which `takeRecords()` does and this does not: §2.2 states two different
   algorithms and a disconnected observer whose entries were already queued is still notified for them. */
static JSValue js_io_disconnect(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue state = io_state(ctx, this_val), targets;
    uint32_t n, k;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(state)) return JS_EXCEPTION;
    targets = JS_GetPropertyUint32(ctx, state, IO_S_TARGETS);
    n = io_len(ctx, targets);
    for (k = 0; k < n; k++) {
        JSValue t = JS_GetPropertyUint32(ctx, targets, k);
        JSValue l = io_reg_list(ctx, t, 0);
        uint32_t ln, i, out = 0;

        if (JS_IsObject(l)) {
            ln = io_len(ctx, l);
            for (i = 0; i < ln; i++) {
                JSValue e = JS_GetPropertyUint32(ctx, l, i);
                JSValue ob = JS_GetPropertyUint32(ctx, e, IOR_OBSERVER);
                bool drop = JS_VALUE_GET_PTR(ob) == JS_VALUE_GET_PTR(this_val);

                JS_FreeValue(ctx, ob);
                if (drop) { JS_FreeValue(ctx, e); continue; }
                JS_DefinePropertyValueUint32(ctx, l, out++, e, JS_PROP_C_W_E);
            }
            if (out != ln) io_set_len(ctx, l, out);
        }
        JS_FreeValue(ctx, l);
        JS_FreeValue(ctx, t);
    }
    io_set_len(ctx, targets, 0);
    JS_FreeValue(ctx, targets);
    JS_FreeValue(ctx, state);
    return JS_UNDEFINED;
}

/* §2.2's `takeRecords()` — let queue be a copy of [[QueuedEntries]], clear the slot, return queue. */
static JSValue js_io_take_records(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue state = io_state(ctx, this_val), entries, out;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(state)) return JS_EXCEPTION;
    entries = JS_GetPropertyUint32(ctx, state, IO_S_ENTRIES);
    out = io_clone(ctx, entries);
    JS_FreeValue(ctx, entries);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_ENTRIES, JS_NewArray(ctx), JS_PROP_C_W_E);
    JS_FreeValue(ctx, state);
    return out;
}

/* ---- §3.2.1 "INITIALIZE A NEW IntersectionObserver" -------------------------------------------------------- */

/* The constructor's state across its forks. Each list member and `delay` is a Number or a Number derived from
   unknown external input (§2.4's `double` and `long` conversions), so steps 6, 7 and 11 compare through
   concolic_less_than, and a comparison over an unknown is a question asked at the branch seam. */
typedef struct {
    JSValue margin, scroll_margin;   /* steps 3 and 4's lists */
    JSValue thresholds;              /* step 5's list, range-checked and then sorted in place */
    JSValue held;                    /* step 7: the member being inserted, out of the list */
    JSValue pred;                    /* the predicate the outstanding question asks; undefined when none is */
    JSValue delay;                   /* step 10's delay, clamped by step 11 */
    uint32_t nth;                    /* the list's length */
    uint32_t i, j;                   /* step 6: the member checked; step 7: the member inserted and its gap */
    uint8_t q;                       /* step 6: 0 asks "less than 0.0" of member i, 1 asks "greater than 1.0" */
} JSIoCtorState;

static void js_io_ctor_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSIoCtorState *s = st;

    v->val(ctx, &s->margin);
    v->val(ctx, &s->scroll_margin);
    v->val(ctx, &s->thresholds);
    v->val(ctx, &s->held);
    v->val(ctx, &s->pred);
    v->val(ctx, &s->delay);
}

#define IO_CTOR_STAGES(X) \
    X(IO_CTOR_BUILD = IDL_STEP_FIRST, \
      "INTERSECTION OBSERVER §3.2.1 initialize a new IntersectionObserver steps 3-5 (parse both margins, let " \
      "thresholds be options.threshold)") \
    X(IO_CTOR_RANGE, \
      "INTERSECTION OBSERVER §3.2.1 initialize a new IntersectionObserver step 6 (a threshold below 0.0 or " \
      "above 1.0 is a RangeError)") \
    X(IO_CTOR_SORT, \
      "INTERSECTION OBSERVER §3.2.1 initialize a new IntersectionObserver step 7 (sort thresholds ascending)") \
    X(IO_CTOR_DELAY, \
      "INTERSECTION OBSERVER §3.2.1 initialize a new IntersectionObserver step 11 (a trackVisibility " \
      "observer's delay is at least 100)")
enum { IO_CTOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const IO_CTOR_STEPS[] = { IO_CTOR_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* One margin option, parsed into a fresh 8-number Array or a SyntaxError.

   An unknown margin is parsed from its own example's bytes. §2.4 declares both margins `DOMString`, which crosses
   unknown input as itself (core/idl_args.h's IDL_CONCOLIC_CROSSES), so what arrives is the solver's value
   carrying the bytes this flow computed (`-${header.clientHeight}px 0px 0px 0px`) or, on §3.2.17 step 4.1.4's
   present arm over an absent member, the bytes its string domain proposed (solver/concolic.h's
   concolic_propose_present). Running the parse on them is what every operator does with an example; a ToString
   here would ask for a placeholder. The citations below carry no quotation because this standard has no
   committed text corpus (engine/specindex has no intersection-observer row).

   NAMED RESIDUAL — WHAT IS NOT COVERED. The eight numbers are placed as plain Numbers, so the member's own
   DOMAIN does not survive the parse: `io_root_bounds` reads them back through `io_num_at` and builds each
   offset with `css_px(v)`, whose CssEnvSet is CSS_ENV_NONE — which core/css/css_length.h defines as the
   POSITIVE statement that the length is one THIS CASCADE AND THIS LAYOUT DETERMINED OUT OF THE AUTHOR'S OWN
   DECLARATIONS and therefore has no arm to explore. For a margin derived from an unknown that statement is
   false, and false in the direction that reports a single point where there is a domain.
   WHAT THE NEXT DIFF BUILDS: the list's members carrying that domain rather than dropping it. `CssPx` already
   holds the `env`/`realm` pair to receive one, so this is a JOIN from the JS unknown onto a CssEnvSet and not
   a new type; what stands in the way is `io_num_at`'s `JS_IsNumber` assert, which is correct today about an
   engine-built §3.1 list and is what a domain-carrying member would have to be declared past, and
   `io_serialize_margin`'s two `css_length_serialize_*` calls, which take a bare double.
   HOW ITS ABSENCE WOULD SHOW: a flow that reads `observer.rootMargin` back, or that reaches §3.2.7's compute
   the intersection through a root this margin dilated, takes ONE arm of a length whose own unknown admits
   more than one — and no record anywhere states that a length was reported as a single point, because
   CSS_ENV_NONE is indistinguishable from an author-determined one by construction. */
static JSValue io_ctor_margin(JSContext *ctx, JSValueConst options, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, (JSValue)options, name), arr, bytes = JS_UNDEFINED;
    double parsed[IO_MARGIN_LEN];
    const char *s;
    size_t len;
    uint32_t i;
    bool ok;

    if (concolic_is(v)) {
        bytes = concolic_example(ctx, v);
        if (JS_IsUndefined(bytes)) {
            const char *shape = concolic_shape_c(v);

            JS_FreeValue(ctx, bytes);
            JS_FreeValue(ctx, v);
            DFAILF("INTERSECTION OBSERVER §3.2.1 initialize a new IntersectionObserver step 3 or 4 was asked to "
                   "parse the `%s` member, and it is unknown external input with no example (`%s`): no bytes to "
                   "parse and no completion to decide. A present member's read is proposed bytes by its string "
                   "domain (concolic_propose_present) unless the world delivers the source, the type facet "
                   "excludes String, or the domain cannot read a program filed on it; build the proposal for the "
                   "case this is, never a coercion here",
                   name, shape ? shape : "{}");
            /* The release arm takes the step's own SyntaxError, a defined completion of the parse, rather than
               a margin it never built. */
            return JS_ThrowSyntaxError(ctx, "IntersectionObserver: %s is unknown external input with no "
                                            "computed bytes to parse", name);
        }
        /* THE EXAMPLE IS A PRIMITIVE, so §7.1.19 ToString over it below runs none of the page's code — which
           it would for an Object, from a C activation with no flow base under it. This is the same guard
           core/css/css_style_declaration.c states at its own example read, and for the same one reason. */
        DCHECK(!JS_IsObject(bytes),
               "an IntersectionObserver margin's unknown carries an OBJECT as its concrete example — an "
               "example is a value this engine COMPUTED, so it is a primitive");
    } else {
        IDL_DCHECK_MEMBER(JS_IsString(v), v, name,
                          "`DOMString` with a `= \"0px\"` default by Intersection Observer §2.4 The "
                          "IntersectionObserverInit dictionary");
    }
    /* The crossing is handled above, so what this reads is either the member itself or the bytes it computed. */
    s = JS_ToCStringLen(ctx, &len, JS_IsUndefined(bytes) ? v : bytes);
    CHECK(s != NULL, "a margin option's string could not be read");
    ok = io_parse_margin(s, len, parsed);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, bytes);
    JS_FreeValue(ctx, v);
    if (!ok)
        return JS_ThrowSyntaxError(ctx, "IntersectionObserver: %s is not a valid margin", name);
    arr = JS_NewArray(ctx);
    CHECK(!JS_IsException(arr), "a parsed margin could not be allocated");
    for (i = 0; i < IO_MARGIN_LEN; i++)
        JS_DefinePropertyValueUint32(ctx, arr, i, JS_NewFloat64(ctx, parsed[i]), JS_PROP_C_W_E);
    return arr;
}

/* The ordering questions this constructor asks, the fork keys of the branch seam. */
static const char *const IO_CTOR_ASK[] = {
    "INTERSECTION OBSERVER §3.2.1 step 6: a threshold is less than 0.0",
    "INTERSECTION OBSERVER §3.2.1 step 6: a threshold is greater than 1.0",
    "INTERSECTION OBSERVER §3.2.1 step 7: a threshold sorts before the one ahead of it",
    "INTERSECTION OBSERVER §3.2.1 step 11: delay is less than 100",
};

/* Answers `s->pred` as IO_CTOR_ASK[ask] into *holds: a Boolean concolic_less_than decided is read, and a
   predicate over an unknown is asked at the branch seam, held across the park. Returns the fork's code for the
   caller to return, or 0 with the predicate released. */
static int io_ctor_ask(JSContext *ctx, JSStepHdr *hdr, JSIoCtorState *s, int ask, int *holds)
{
    int r;

    DCHECK(ask >= 0 && ask < (int)(sizeof IO_CTOR_ASK / sizeof IO_CTOR_ASK[0]) && !JS_IsUndefined(s->pred),
           "the IntersectionObserver constructor asked an ordering question it has no predicate or no name for");
    if (JS_IsBool(s->pred)) {
        *holds = JS_ToBool(ctx, s->pred);
    } else {
        r = step_tobool_run(ctx, hdr, s->pred, IO_CTOR_ASK[ask], holds);
        if (r) return r;
    }
    JS_FreeValue(ctx, s->pred);
    s->pred = JS_UNDEFINED;
    return 0;
}

static int js_io_ctor_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                           JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSIoCtorState *s = st;
    JSValue obj, state, proto, root, v;
    JSValueConst options;
    JSContext *rootctx;
    uint32_t i;
    int holds = 0, r;
    bool track;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    if (argc < 1)
        return JS_ThrowTypeError(ctx, "IntersectionObserver requires a callback"), -1;
    DCHECK(JS_IsFunction(ctx, argv[0]),
           "IntersectionObserver's callback reached the body unconverted — §2.2 declares it an "
           "IntersectionObserverCallback, and Web IDL §3.2.19's brand test is what makes a non-callable a "
           "TypeError before step 1");
    /* `optional IntersectionObserverInit options = {}`: the dictionary conversion builds the object even when
       the page stopped short of it, with §2.4's six defaults placed, so the body reads them and invents none. */
    DCHECK(argc >= 2 && JS_IsObject(argv[1]),
           "IntersectionObserver's options reached the body without the object the dictionary conversion "
           "builds — §2.4 gives every one of its six members a default, and the body reads them rather than "
           "inventing them");
    options = argv[1];

    if (hdr->stage == IO_CTOR_BUILD) {
        s->margin = s->scroll_margin = s->thresholds = s->held = s->pred = s->delay = JS_UNDEFINED;
        /* STEPS 3 AND 4 — both margins, each a SyntaxError of its own. */
        s->margin = io_ctor_margin(ctx, options, "rootMargin");
        if (JS_IsException(s->margin)) {
            s->margin = JS_UNDEFINED;
            return -1;
        }
        s->scroll_margin = io_ctor_margin(ctx, options, "scrollMargin");
        if (JS_IsException(s->scroll_margin)) {
            s->scroll_margin = JS_UNDEFINED;
            return -1;
        }
        /* STEP 5: "let thresholds be a list equal to options.threshold". §2.4's `(double or sequence<double>)`
           resolved its arm at the conversion, forking it over an unknown, so what arrives is an Array or one
           value, and each value is a Number or the Number §3.2.7 derived from unknown input. */
        v = JS_GetPropertyStr(ctx, (JSValue)options, "threshold");
        s->thresholds = JS_NewArray(ctx);
        CHECK(!JS_IsException(s->thresholds), "an IntersectionObserver's thresholds list could not be allocated");
        if (JS_IsArray(v)) {
            s->nth = io_len(ctx, v);
            for (i = 0; i < s->nth; i++)
                JS_DefinePropertyValueUint32(ctx, s->thresholds, i, JS_GetPropertyUint32(ctx, v, i), JS_PROP_C_W_E);
        } else {
            JS_DefinePropertyValueUint32(ctx, s->thresholds, 0, JS_DupValue(ctx, v), JS_PROP_C_W_E);
            s->nth = 1;
        }
        JS_FreeValue(ctx, v);
        for (i = 0; i < s->nth; i++) {
            JSValue t = JS_GetPropertyUint32(ctx, s->thresholds, i);

            DCHECK(JS_IsNumber(t) || concolic_is(t),
                   "a member of options.threshold is neither a Number nor unknown input — §2.4's "
                   "`(double or sequence<double>)` conversion places one of the two");
            JS_FreeValue(ctx, t);
        }
        s->i = 0;
        s->q = 0;
        STEP_GOTO(hdr->stage, IO_CTOR_RANGE, NULL);
    }

    if (hdr->stage == IO_CTOR_RANGE) {
        /* STEP 6: "if any value in thresholds is less than 0.0 or greater than 1.0, throw a RangeError". Before
           the sort, so the error does not depend on the order the page wrote them in. A Number is tested
           directly, so a NaN is refused by the same test; an unknown is finite, since §3.2.7 refused the rest,
           and its two comparisons are asked in the step's order. The list is the page's size, so the walk
           rests after each member. */
        while (s->i < s->nth) {
            JSValue t = JS_GetPropertyUint32(ctx, s->thresholds, s->i);

            if (!concolic_is(t)) {
                double d = 0.0;

                JS_ToFloat64(ctx, &d, t);
                JS_FreeValue(ctx, t);
                holds = !(d >= 0.0 && d <= 1.0);
                s->q = 1;
            } else {
                if (JS_IsUndefined(s->pred)) {
                    JSValue bound = JS_NewFloat64(ctx, s->q == 0 ? 0.0 : 1.0);

                    s->pred = s->q == 0 ? concolic_less_than(ctx, t, bound) : concolic_less_than(ctx, bound, t);
                    JS_FreeValue(ctx, bound);
                }
                JS_FreeValue(ctx, t);
                r = io_ctor_ask(ctx, hdr, s, s->q, &holds);
                if (r) return r;
            }
            if (holds)
                return JS_ThrowRangeError(ctx, "IntersectionObserver: threshold values must be between 0.0 "
                                               "and 1.0"), -1;
            if (s->q == 0) {
                s->q = 1;
                continue;
            }
            s->q = 0;
            s->i++;
            return JS_STEP_YIELD;
        }
        s->i = 1;
        STEP_GOTO(hdr->stage, IO_CTOR_SORT, NULL);
    }

    if (hdr->stage == IO_CTOR_SORT) {
        /* STEP 7: sort ascending, an insertion sort over the list itself. Each comparison is §7.2.12 IsLessThan
           through concolic_less_than, which decides two Numbers and two unknowns of one affine form, and is a
           question over any other unknown; the member being inserted is held out of the list while its gap
           moves, so a resume finds the list, the gap and the member as the question left them, and the walk
           rests after each move. */
        while (s->i < s->nth) {
            if (JS_IsUndefined(s->held)) {
                s->held = JS_GetPropertyUint32(ctx, s->thresholds, s->i);
                s->j = s->i;
            }
            while (s->j > 0) {
                if (JS_IsUndefined(s->pred)) {
                    JSValue prev = JS_GetPropertyUint32(ctx, s->thresholds, s->j - 1);

                    s->pred = concolic_less_than(ctx, s->held, prev);
                    JS_FreeValue(ctx, prev);
                }
                r = io_ctor_ask(ctx, hdr, s, 2, &holds);
                if (r) return r;
                if (!holds) break;
                JS_DefinePropertyValueUint32(ctx, s->thresholds, s->j,
                                             JS_GetPropertyUint32(ctx, s->thresholds, s->j - 1), JS_PROP_C_W_E);
                s->j--;
                return JS_STEP_YIELD;
            }
            JS_DefinePropertyValueUint32(ctx, s->thresholds, s->j, s->held, JS_PROP_C_W_E);
            s->held = JS_UNDEFINED;
            s->i++;
            return JS_STEP_YIELD;
        }
        if (s->nth == 0) {                                                /* step 8 */
            JS_DefinePropertyValueUint32(ctx, s->thresholds, 0, JS_NewFloat64(ctx, 0.0), JS_PROP_C_W_E);
            s->nth = 1;
        }
        /* §2.2 declares `thresholds` a `FrozenArray<double>`, and Web IDL §3.2.27 Frozen arrays makes that a
           frozen Array, frozen here once rather than copied on every read. */
        CHECK(idl_freeze_array(ctx, s->thresholds) == 0,
              "an IntersectionObserver's thresholds FrozenArray could not be frozen");
        STEP_GOTO(hdr->stage, IO_CTOR_DELAY, NULL);
    }

    DCHECK(hdr->stage == IO_CTOR_DELAY, "the IntersectionObserver constructor resumed at a stage §3.2.1 does not "
                                        "have");
    /* STEPS 10 TO 12. Step 12 as printed reads "set this's internal [[delay]] slot to options.delay to delay", a
       sentence with two objects; it is the clamped value, since step 11 exists to raise it. `trackVisibility`
       is §3.2.3 boolean, which the conversion forked over an unknown, so idl_dict_bool reads a Boolean. */
    if (JS_IsUndefined(s->delay)) {
        s->delay = JS_GetPropertyStr(ctx, (JSValue)options, "delay");
        DCHECK(JS_IsNumber(s->delay) || concolic_is(s->delay),
               "options.delay is neither a Number nor unknown input — §2.4's `long` conversion places one of the "
               "two");
    }
    track = idl_dict_bool(ctx, options, "trackVisibility");
    if (track) {
        if (concolic_is(s->delay)) {
            if (JS_IsUndefined(s->pred)) {
                JSValue hundred = JS_NewFloat64(ctx, 100.0);

                s->pred = concolic_less_than(ctx, s->delay, hundred);
                JS_FreeValue(ctx, hundred);
            }
            r = io_ctor_ask(ctx, hdr, s, 3, &holds);
            if (r) return r;
        } else {
            double d = 0.0;

            JS_ToFloat64(ctx, &d, s->delay);
            holds = d < 100.0;
        }
        if (holds) {                                                      /* step 11 */
            JS_FreeValue(ctx, s->delay);
            s->delay = JS_NewInt32(ctx, 100);
        }
    }

    root = JS_GetPropertyStr(ctx, (JSValue)options, "root");
    IDL_DCHECK_MEMBER(JS_IsNull(root) || node_of(root) != NULL, root, "root",
                      "`(Element or Document)? root = null` by Intersection Observer §2.4 The "
                      "IntersectionObserverInit dictionary");

    proto = JS_GetClassProto(ctx, g_class);
    DCHECK(!JS_IsNull(proto), "an IntersectionObserver was constructed in a realm that never ran its install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_class);                    /* step 1 */
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) {
        JS_FreeValue(ctx, root);
        return -1;
    }
    state = JS_NewArray(ctx);
    CHECK(!JS_IsException(state), "an IntersectionObserver's state could not be allocated");
    JS_DefinePropertyValueUint32(ctx, state, IO_S_CALLBACK, JS_DupValue(ctx, argv[0]), JS_PROP_C_W_E);   /* step 2 */
    JS_DefinePropertyValueUint32(ctx, state, IO_S_TARGETS, JS_NewArray(ctx), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_ENTRIES, JS_NewArray(ctx), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_ROOT, root, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_ROOT_MARGIN, s->margin, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_SCROLL_MARGIN, s->scroll_margin, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_THRESHOLDS, s->thresholds, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_DELAY, s->delay, JS_PROP_C_W_E);                         /* step 12 */
    s->margin = s->scroll_margin = s->thresholds = s->delay = JS_UNDEFINED;
    JS_DefinePropertyValueUint32(ctx, state, IO_S_TRACK_VISIBILITY, JS_NewBool(ctx, track),
                                 JS_PROP_C_W_E);  /* step 13 */
    JS_DefinePropertyValueUint32(ctx, state, IO_S_WINDOW, JS_DupValue(ctx, document_window_proxy(ctx)), JS_PROP_C_W_E);
    JS_DefinePropertyValue(ctx, obj, g_atom_state, state, 0);

    /* §3.2.10 step 1 and §3.2.5 step 2 both walk "all IntersectionObservers whose root is in the DOM tree of
       document", so the observer joins THAT document's list — which for a null root is the TOP-LEVEL browsing
       context's (§2.2's implicit root) and NOT the constructing realm's. `io_root_in_tree` is what keeps
       membership a live query afterwards. */
    {
        JSValue rv = JS_GetPropertyUint32(ctx, state, IO_S_ROOT), list;

        rootctx = io_root_document_realm(ctx, rv);
        JS_FreeValue(ctx, rv);
        list = io_doc_list(rootctx);
        io_push(rootctx, list, JS_DupValue(ctx, obj));
        JS_FreeValue(rootctx, list);
    }
    *presult = obj;
    return 0;
}

static const IdlStepDecl js_io_ctor_decl = {
    js_io_ctor_step, sizeof(JSIoCtorState), js_io_ctor_visit, NULL,
    "INTERSECTION OBSERVER §3.2.1 initialize a new IntersectionObserver", IO_CTOR_STEPS
};

/* One margin the user agent states, parsed into the 8-number Array §3.2.1 steps 3 and 4 build. */
static JSValue io_margin_of(JSContext *ctx, const char *text)
{
    double parsed[IO_MARGIN_LEN];
    JSValue arr;
    uint32_t i;

    CHECK(io_parse_margin(text, strlen(text), parsed), "a margin the user agent states does not parse");
    arr = JS_NewArray(ctx);
    CHECK(!JS_IsException(arr), "a parsed margin could not be allocated");
    for (i = 0; i < IO_MARGIN_LEN; i++)
        JS_DefinePropertyValueUint32(ctx, arr, i, JS_NewFloat64(ctx, parsed[i]), JS_PROP_C_W_E);
    return arr;
}

JSValue intersection_observer_new(JSContext *ctx, JSValueConst callback, const char *root_margin,
                                  const char *scroll_margin, double threshold)
{
    JSValue proto, obj, state, thresholds, list;
    JSContext *rootctx;

    DCHECK(JS_IsFunction(ctx, callback) && threshold >= 0.0 && threshold <= 1.0,
           "the user agent constructed an IntersectionObserver with no callable callback or with a threshold "
           "§3.2.1 step 6 refuses");
    proto = JS_GetClassProto(ctx, g_class);
    DCHECK(!JS_IsNull(proto), "an IntersectionObserver was constructed in a realm that never ran its install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_class);                    /* step 1 */
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(obj), "an IntersectionObserver could not be allocated");
    thresholds = JS_NewArray(ctx);                                        /* steps 5 to 8 */
    CHECK(!JS_IsException(thresholds), "an IntersectionObserver's thresholds list could not be allocated");
    JS_DefinePropertyValueUint32(ctx, thresholds, 0, JS_NewFloat64(ctx, threshold), JS_PROP_C_W_E);
    CHECK(idl_freeze_array(ctx, thresholds) == 0, "an IntersectionObserver's thresholds FrozenArray could not be "
                                                  "frozen");
    state = JS_NewArray(ctx);
    CHECK(!JS_IsException(state), "an IntersectionObserver's state could not be allocated");
    JS_DefinePropertyValueUint32(ctx, state, IO_S_CALLBACK, JS_DupValue(ctx, callback), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_TARGETS, JS_NewArray(ctx), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_ENTRIES, JS_NewArray(ctx), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_ROOT, JS_NULL, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_ROOT_MARGIN, io_margin_of(ctx, root_margin), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_SCROLL_MARGIN, io_margin_of(ctx, scroll_margin), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_THRESHOLDS, thresholds, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_DELAY, JS_NewInt32(ctx, 0), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_TRACK_VISIBILITY, JS_FALSE, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, state, IO_S_WINDOW, JS_DupValue(ctx, document_window_proxy(ctx)), JS_PROP_C_W_E);
    JS_DefinePropertyValue(ctx, obj, g_atom_state, state, 0);
    /* The implicit root's document's list, as js_io_ctor_step registers a null-root observer. */
    rootctx = io_root_document_realm(ctx, JS_NULL);
    list = io_doc_list(rootctx);
    io_push(rootctx, list, JS_DupValue(ctx, obj));
    JS_FreeValue(rootctx, list);
    return obj;
}

/* `r` with `x` more at each end across and `y` down. */
static IoRect io_outset(IoRect r, CssPx x, CssPx y)
{
    return (IoRect){ css_px_sub(r.x, x), css_px_sub(r.y, y), css_px_add(r.w, css_px_add(x, x)), css_px_add(r.h, css_px_add(y, y)) };
}

bool intersection_observer_near_ask(JSContext *docctx, lxb_dom_element_t *el, double share, LayoutJobDrive *d, bool *near)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el), *doc = lxb_dom_interface_node(n->owner_document);
    lxb_dom_element_t *c;
    LayoutJobServed served;
    IoRect view, box, r;
    CssPx x, y, unused;
    size_t links;
    bool hit = true;

    *near = false;
    if (!viewport_exists(docctx)) return true;
    if (!scroll_bars_window_extent_ask(doc, false, &unused) || !scroll_bars_window_extent_ask(doc, true, &unused) ||
        !io_target_ask(n, doc, d, &links))
        return false;
    thread_work_charge(THREAD_WORK_DOM_WALK, links);
    if (!element_view_has_box(n)) return true;
    layout_job_served_begin(&served, IO_ASKER);
    view = io_viewport_rect(docctx);
    x = css_px_scale(view.w, share);
    y = css_px_scale(view.h, share);
    box = r = io_bounding_box(n);
    for (c = used_value_containing_block_link(el).element; hit && c != NULL; c = used_value_containing_block_link(c).element)
        if (scroll_container_content_clip_is(c))
            hit = io_clip(&r, io_outset(io_clip_rect(c), x, y), scroll_container_content_clip_axis_is(c, false),
                          scroll_container_content_clip_axis_is(c, true));
    hit = hit && io_clip(&r, io_outset(view, x, y), true, true);
    *near = hit && (css_px_mul(box.w, box.h).px == 0 || css_px_mul(r.w, r.h).px > 0);
    layout_job_served_end(&served);
    return true;
}

/* §2.4's `(Element or Document)?` — the union's NARROWING, beside the class the brand is stated with. Both arms
   are Nodes to this engine's class system, so the class refuses everything that is not a node and this refuses
   every node that is neither of the two arms. */
static bool io_root_is(JSValueConst v)
{
    lxb_dom_node_t *n;

    if (element_is(v)) return true;
    n = node_of(v);
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_DOCUMENT;
}

/* ---- declaration and installation -------------------------------------------------------------------------- */

void intersection_observer_init(JSContext *ctx)
{
    /* §2.4's IntersectionObserverInit, MEMBER FOR MEMBER AND DEFAULT FOR DEFAULT, in Web IDL §3.2.17
       Dictionary types' LEXICOGRAPHIC read order. Every one of the six carries a default, so a body reads the IDL's value on
       every path and never invents one. */
    static const IdlDictMember INIT_MEMBERS[] = {
        { "delay",           IDL_LONG,               false, NULL, 0, NULL, IDL_DEFAULT_ZERO },
        { "root",            IDL_INTERFACE_NULLABLE, false, NULL, 0, NULL, IDL_DEFAULT_NULL },
        { "rootMargin",      IDL_DOMSTRING,          false, NULL, 0, NULL, IDL_DEFAULT_STRING, "0px" },
        { "scrollMargin",    IDL_DOMSTRING,          false, NULL, 0, NULL, IDL_DEFAULT_STRING, "0px" },
        { "threshold",       IDL_DOUBLE_OR_SEQUENCE, false, NULL, 0, NULL, IDL_DEFAULT_ZERO },
        { "trackVisibility", IDL_BOOLEAN,            false, NULL, 0, NULL, IDL_DEFAULT_FALSE },
    };
    static const IdlArgType CTOR_ARGS[2] = { IDL_CALLBACK, IDL_DICT };
    static const IdlArgType OBSERVE_ARGS[1] = { IDL_INTERFACE };
    JSClassDef d = { "IntersectionObserver" };

    if (g_ready) return;   /* one AGENT, one class */
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    JS_NewClass(JS_GetRuntime(ctx), g_class, &d);
    intersection_observer_entry_init(ctx);

    g_state_key = JS_NewPrivateSymbol(ctx, "intersectionObserverState");
    CHECK(!JS_IsException(g_state_key), "the IntersectionObserver state slot key allocation failed");
    g_atom_state = JS_ValueToAtom(ctx, g_state_key);
    g_reg_key = JS_NewPrivateSymbol(ctx, "registeredIntersectionObservers");
    CHECK(!JS_IsException(g_reg_key), "the registered intersection observer list slot key allocation failed");
    g_atom_reg = JS_ValueToAtom(ctx, g_reg_key);
    g_atom_queued = JS_NewAtom(ctx, "queued");
    CHECK(g_atom_state != JS_ATOM_NULL && g_atom_reg != JS_ATOM_NULL && g_atom_queued != JS_ATOM_NULL,
          "an Intersection Observer slot key could not be interned");

    g_notify_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_io_notify_def);
    CHECK(g_notify_stepid >= 0, "no step id for §3.2.5's notification driver");
    g_notify_slot = realm_value_declare(ctx, "§3.2.5 notifyIntersectionObservers");
    g_docobs_slot = realm_value_declare(ctx, "§3.1.1 the document's IntersectionObservers");

    g_id_ctor = idl_method_id_step(ctx, CTOR_ARGS, 2, INIT_MEMBERS,
                                   (int)(sizeof(INIT_MEMBERS) / sizeof(INIT_MEMBERS[0])),
                                   &js_io_ctor_decl, 0);
    idl_iface_brand(node_class_id());
    idl_iface_narrow(io_root_is);        /* §2.4's `(Element or Document)?` */
    idl_optional_from(1);                /* `optional IntersectionObserverInit options = {}` */
    g_id_observe = idl_method_id(ctx, OBSERVE_ARGS, 1, js_io_observe, 0);
    idl_iface_brand(node_class_id());
    idl_iface_narrow(element_is);        /* `observe(Element target)` */
    g_id_unobserve = idl_method_id(ctx, OBSERVE_ARGS, 1, js_io_unobserve, 0);
    idl_iface_brand(node_class_id());
    idl_iface_narrow(element_is);        /* `unobserve(Element target)` */
    g_id_disconnect = idl_method_id(ctx, NULL, 0, js_io_disconnect, 0);
    g_id_take = idl_method_id(ctx, NULL, 0, js_io_take_records, 0);

    realm_declare_intrinsic(intersection_observer_install_proto);
    g_ready = 1;

    /* WHAT THIS COMPONENT HOLDS FOR THE AGENT, DECLARED — core/agent_state.h, whose whole subject is that a
       release which frees a value and KEEPS the handle is invisible to every detector this tree has: the only
       reader of a stale id is this component's own next `_init`, and by then the agent that wrote it is gone.
       This row is on core/platform.h's release column, so the two-sided check in platform.c requires the
       declaration to exist and asserts every slot below is back at its pre-init value the moment the column
       ends. `g_ready` is the latch this init consults first and is therefore the one that must not survive.
       THE ENTRY INTERFACE'S OWN SLOTS ARE DECLARED UNDER THIS SAME COMPONENT NAME, from its `_init`: §2.3 is a
       second interface but not a second platform row — one declare, one install and one release cover both,
       which is what core/platform.c's witness table already says by mapping `IntersectionObserverEntry` to
       this component. */
    agent_state_flag("intersection_observer", &g_ready, "the declaration latch");
    agent_state_class("intersection_observer", &g_class, "§2.2's IntersectionObserver class");
    agent_state_value("intersection_observer", &g_state_key, "the observer's state-slot key");
    agent_state_atom("intersection_observer", &g_atom_state, "the observer's state-slot key, interned");
    agent_state_value("intersection_observer", &g_reg_key,
                      "§3.1.2's [[RegisteredIntersectionObservers]] slot key");
    agent_state_atom("intersection_observer", &g_atom_reg,
                     "§3.1.2's [[RegisteredIntersectionObservers]] slot key, interned");
    agent_state_atom("intersection_observer", &g_atom_queued,
                     "§3.1.1's IntersectionObserverTaskQueued flag name");
    agent_state_id("intersection_observer", &g_notify_stepid, "§3.2.5's notification machine");
    agent_state_realm_slot("intersection_observer", &g_notify_slot,
                           "the per-realm slot §3.2.5's driver is held in");
    agent_state_realm_slot("intersection_observer", &g_docobs_slot,
                           "the per-realm slot §3.1.1's document observer list is held in");
    agent_state_id("intersection_observer", &g_id_ctor, "§3.2.1's constructor declaration");
    agent_state_id("intersection_observer", &g_id_observe, "§3.2.2's observe declaration");
    agent_state_id("intersection_observer", &g_id_unobserve, "§3.2.3's unobserve declaration");
    agent_state_id("intersection_observer", &g_id_disconnect, "§2.2's disconnect declaration");
    agent_state_id("intersection_observer", &g_id_take, "§2.2's takeRecords declaration");
}

void intersection_observer_install_proto(JSContext *ctx)
{
    JSValue proto, prev, list;

    DCHECK(g_class != 0, "a realm asked for IntersectionObserver.prototype before the interface was declared");
    prev = JS_GetClassProto(ctx, g_class);
    DCHECK(JS_IsNull(prev), "intersection_observer_install_proto ran twice in one realm");
    JS_FreeValue(ctx, prev);
    /* §3.1.1's per-DOCUMENT state, built EAGERLY with the realm: the observer list and, riding it, the
       IntersectionObserverTaskQueued flag. Built lazily on first use it would be created inside whichever flow
       happened to observe first, which puts a baseline object in one flow's delta. */
    list = JS_NewArray(ctx);
    CHECK(!JS_IsException(list), "a realm's Intersection Observer list could not be allocated");
    JS_SetProperty(ctx, list, g_atom_queued, JS_FALSE);
    realm_value_set(ctx, g_docobs_slot, list);
    {
        /* THE NOTIFICATION DRIVER IS THIS REALM'S. A function object carries the realm it was minted in, and
           this one runs §3.2.5 for THIS document — a driver held in one static would notify every document's
           observers out of whichever realm built it first. It is a step function object nobody installs, so a
           page can neither see it nor replace it. */
        JSValue fn = JS_NewCFunction2(ctx, NULL, "notifyIntersectionObservers", 0, JS_CFUNC_step,
                                      g_notify_stepid);

        CHECK(!JS_IsException(fn), "§3.2.5's notification driver could not be allocated");
        realm_value_set(ctx, g_notify_slot, fn);
    }
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "IntersectionObserver.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "IntersectionObserver");
    idl_install_accessor(ctx, proto, "root", js_io_get, IO_ROOT, -1);
    idl_install_accessor(ctx, proto, "rootMargin", js_io_get, IO_ROOT_MARGIN, -1);
    idl_install_accessor(ctx, proto, "scrollMargin", js_io_get, IO_SCROLL_MARGIN, -1);
    idl_install_accessor(ctx, proto, "thresholds", js_io_get, IO_THRESHOLDS, -1);
    idl_install_accessor(ctx, proto, "delay", js_io_get, IO_DELAY, -1);
    idl_install_accessor(ctx, proto, "trackVisibility", js_io_get, IO_TRACK_VISIBILITY, -1);
    idl_install_method(ctx, proto, "observe", g_id_observe);
    idl_install_method(ctx, proto, "unobserve", g_id_unobserve);
    idl_install_method(ctx, proto, "disconnect", g_id_disconnect);
    idl_install_method(ctx, proto, "takeRecords", g_id_take);
    JS_SetClassProto(ctx, g_class, proto);
}

void intersection_observer_install(JSContext *ctx, JSValueConst global)
{
    JSValue ctor, proto;

    intersection_observer_entry_install(ctx, global);
    DCHECK(g_id_ctor >= 0, "IntersectionObserver was installed before its constructor was declared");
    ctor = idl_step_constructor(ctx, "IntersectionObserver", g_id_ctor);
    CHECK(!JS_IsException(ctor), "the IntersectionObserver interface object could not be allocated");
    proto = JS_GetClassProto(ctx, g_class);
    DCHECK(!JS_IsNull(proto),
           "IntersectionObserver was installed in a realm that never ran its prototype install");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    idl_define_global_property_reference(ctx, global, "IntersectionObserver", ctor);
}

/* NEITHER OF THIS COMPONENT'S CLASSES HAS A FINALIZER OR A gc_mark, WHICH IS WHY RESETTING THE CLASS IDS BELOW
 * IS SAFE — core/agent_state.h's cost, answered rather than assumed.
 *
 * That header's obligation is exact: a finalizer and a gc_mark run in the collection AFTER this column, so
 * neither may read a static this release resets, and four components were reached that way. Both `JSClassDef`s
 * here are `{ "IntersectionObserver" }` and `{ "IntersectionObserverEntry" }` — every other field is a zero, so
 * `rt->class_array[id].finalizer` and `.gc_mark` are NULL and the collector has nothing of this component's to
 * dispatch to. There is no lookup to get wrong.
 *
 * AND NOTHING IS HELD WHERE THE COLLECTOR CANNOT SEE IT. This component keeps no C record and calls
 * JS_SetOpaque nowhere: an observer's ten slots, an entry's eight, and an element's registration list are OWN
 * PROPERTIES (JS_DefinePropertyValue), and the property walk in mark_children and free_object is
 * UNCONDITIONAL — it runs before the class hook is consulted and does not depend on one existing. So the
 * WindowProxy an observer records for its own realm, its callback, its targets and its queued entries are all
 * marked through ordinary property edges and their references are subtracted by the ordinary free. The two
 * per-realm values (the document's observer list and §3.2.5's driver) are the REALM's and go with its context;
 * what is agent state about them is the SLOT NUMBER, which is declared and reset here. */
void intersection_observer_free(JSRuntime *rt)
{
    /* NOT `if (!g_ready) return;`. This is a row on core/platform.h's release column and the declare pass that
       pairs with it is unconditional, so the release is too — and a release reached in an agent that never
       declared is the thing to CRASH on rather than the thing to skip. */
    DCHECK(g_ready, "Intersection Observer was released in an agent that never declared it");
    intersection_observer_entry_free(rt);
    JS_FreeValueRT(rt, g_state_key);
    JS_FreeValueRT(rt, g_reg_key);
    g_state_key = g_reg_key = JS_UNDEFINED;
    JS_FreeAtomRT(rt, g_atom_state);
    JS_FreeAtomRT(rt, g_atom_reg);
    JS_FreeAtomRT(rt, g_atom_queued);
    g_atom_state = g_atom_reg = g_atom_queued = JS_ATOM_NULL;
    /* The per-realm values are the REALMS' and go with their contexts; the ids and the step registration name
       a runtime that is going away with this one, and the CLASS ID names a registration in it — kept, it would
       hand a second agent in one process a class registered in a runtime that no longer exists, which is
       core/agent_state.h's dom_rect defect exactly. */
    /* THREE STATEMENTS AND NOT ONE: the two slots are CLASS IDS whose pre-declaration value is
       JS_INVALID_CLASS_ID, and the step id's is `-1`. A chain hands every target the same value, so a `-1`
       would reach a JSClassID as 0xFFFFFFFF. */
    g_docobs_slot = g_notify_slot = JS_INVALID_CLASS_ID;
    g_notify_stepid = -1;
    g_id_ctor = g_id_observe = g_id_unobserve = g_id_disconnect = g_id_take = -1;
    g_class = 0;
    g_ready = 0;
}
