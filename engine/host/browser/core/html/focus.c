/* HTML §6.6 "Focus": the focused area of each Document, the focusing, unfocusing and focus update steps,
   sequential focus navigation, and §6.6.6's members. See focus.h.

   A focusable area here is an element or the viewport. The viewport is the initial one, whose DOM anchor is the
   Document, so `document.activeElement` answers the body on a page that has focused nothing. The focused area
   is a field of a record the realm holds and no page reaches, so a write to it is per flow. */

/* Named residual. Not covered: §6.6.2 "Data model"'s other rows, which are the shapes of `area` elements, the
   subwidgets of a control and the scrollable regions of an element. Next diff builds: the scrollable regions as
   a kind of their own, from the layout's scroll containers. Absence shows as: `focus()` on an `overflow: auto`
   div without `tabindex` leaving activeElement where it was; Chrome 159.0.8154.112 moves it to the div. */
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/css/pseudo_state_change.h"
#include "core/display_lock/display_lock.h"
#include "core/rendering/visual_update.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/element_scrolling.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "core/dom/selection.h"
#include "core/dom/selection_change.h"
#include "core/editing/undo_stack.h"
#include "core/dom/shadow_root.h"
#include "core/dom/slot.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/events/focus_event.h"
#include "core/frame/navigation.h"
#include "core/frame/window_proxy.h"
#include "core/html/focus.h"
#include "core/html/global_attributes.h"
#include "core/html/html_details.h"
#include "core/html/html_dialog.h"
#include "core/html/html_element.h"
#include "core/html/html_form.h"
#include "core/html/html_iframe.h"
#include "core/html/html_select.h"
#include "core/html/integer_microsyntax.h"
#include "core/html/text_control_change.h"
#include "core/html/text_control_selection.h"
#include "core/html/user_activation.h"
#include "core/input/keyboard_activation.h"
#include "core/layout/layout_job.h"
#include "solver/rest_unit.h"

/* The kind of a focus target or of an entry of a focus chain. It goes beside the value, since the viewport and
   the Document are one node and two entries. */
enum { FA_NONE = 0, FA_ELEMENT, FA_VIEWPORT, FA_DOCUMENT, FA_NAVIGABLE };

static JSClassID g_focus_slot = JS_INVALID_CLASS_ID;
static int g_id_el_focus = -1, g_id_el_blur = -1, g_id_win_focus = -1, g_id_has_focus = -1;
static int g_id_win_blur = -1;
static int g_id_set_tab_index = -1;
static int g_id_viewport = -1, g_id_autofocus = -1;
static int g_ready;

/* ---- the focused area of the document ---- */

/* The focused area of the realm's Document: FA_ELEMENT with the element, or FA_VIEWPORT with the Document. Owned. */
static JSValue focused_area_of(JSContext *realm, int *pkind)
{
    JSValue rec = realm_value_get(realm, g_focus_slot), el;

    DCHECK(JS_IsObject(rec), "a realm answered for its document's §6.6.2 focused area with no record");
    el = JS_GetPropertyStr(realm, rec, "el");
    JS_FreeValue(realm, rec);
    if (JS_IsObject(el)) {
        *pkind = FA_ELEMENT;
        return el;
    }
    DCHECK(JS_IsNull(el), "a focused-area record held something that is neither an element nor the viewport");
    JS_FreeValue(realm, el);
    *pkind = FA_VIEWPORT;
    return JS_DupValue(realm, document_object(realm));
}

/* What focus(options)' `focusVisible` said of a focus move, or that nothing did. */
typedef enum { FOCUS_VISIBLE_UNSTATED = 0, FOCUS_VISIBLE_FALSE, FOCUS_VISIBLE_TRUE } FocusVisible;

/* A flag of a realm's focus record: `pointer`, whether the person's pointer made the last focus move that no key press
   followed, and `indicated`, whether `:focus-visible` matches the focused element. */
static bool focus_record_bool(JSContext *realm, JSValueConst rec, const char *name)
{
    JSValue v = JS_GetPropertyStr(realm, rec, name);
    bool on;

    DCHECKF(JS_IsBool(v), "a focus record's `%s` is not the boolean focus_install_document_members set", name);
    on = JS_ToBool(realm, v);
    JS_FreeValue(realm, v);
    return on;
}

/* Whether Chrome indicates `n`'s focus even after a click, since the keyboard writes or chooses in it: a text or date
   field, a textarea, a select, an editing host. NULL, the viewport, is none. */
static bool focus_takes_text(const lxb_dom_node_t *n)
{
    if (n == NULL) return false;
    if (html_form_is_textarea(n) || html_select_is(n)) return true;
    switch (html_form_input_state(n)) {
    case INPUT_STATE_TEXT: case INPUT_STATE_SEARCH: case INPUT_STATE_TEL: case INPUT_STATE_URL: case INPUT_STATE_EMAIL:
    case INPUT_STATE_PASSWORD: case INPUT_STATE_DATE: case INPUT_STATE_MONTH: case INPUT_STATE_WEEK: case INPUT_STATE_TIME:
    case INPUT_STATE_DATETIME_LOCAL: case INPUT_STATE_NUMBER:
        return true;
    default:
        return html_element_is_editing_host(lxb_dom_interface_element((lxb_dom_node_t *)n));
    }
}

/* Designate the focused area. `el` is an element, or JS_NULL for the viewport. Selectors 4 §9.4 "The Focus-Indicated
   Pseudo-class: :focus-visible" leaves to the user agent whether a move is indicated, where `visible` states nothing:
   Chrome 159.0.8154.112 indicates one the person's pointer did not begin, and one to a control the keyboard writes in.

   Named residual. Not covered: step 2 of §2.1.4's removing steps, which designates the viewport as soon as the
   focused element leaves the tree. Next diff builds: that step, a call here and one that clears §7.2.6.8's
   flag, from element_removing_steps. Absence shows as: `document.activeElement` null from the removal until the
   next rendering update, whose focus fixup then fires `blur`. Chrome 159.0.8154.112 answers the body at once,
   and its `blur` comes with the removal. */
static void focused_area_designate(JSContext *realm, JSValueConst el, FocusVisible visible)
{
    JSValue rec = realm_value_get(realm, g_focus_slot), was;
    lxb_dom_node_t *from, *to = node_of(el);
    bool was_indicated;

    DCHECK(JS_IsObject(rec), "a realm was asked to designate a focused area it has no record for");
    was = JS_GetPropertyStr(realm, rec, "el");
    from = node_of(was);
    if (from != to) {
        was_indicated = focus_record_bool(realm, rec, "indicated");
        JS_SetPropertyStr(realm, rec, "el", JS_DupValue(realm, el));
        JS_SetPropertyStr(realm, rec, "indicated",
                          JS_NewBool(realm, visible == FOCUS_VISIBLE_UNSTATED
                                                ? !focus_record_bool(realm, rec, "pointer") || focus_takes_text(to)
                                                : visible == FOCUS_VISIBLE_TRUE));
        /* `:focus` and `:focus-visible` match other elements. */
        pseudo_state_focus_changing(realm, from, was_indicated, to, focus_record_bool(realm, rec, "indicated"));
        /* The caret is where the keyboard writes, indicated or not. */
        if (focus_takes_text(from) || focus_takes_text(to))
            visual_update_element_ink_changed(lxb_dom_interface_element(to != NULL ? to : from));
    }
    JS_FreeValue(realm, was);
    JS_FreeValue(realm, rec);
}

bool focus_is_indicated(JSContext *docctx)
{
    JSValue rec = realm_value_get(docctx, g_focus_slot);
    bool indicated = focus_record_bool(docctx, rec, "indicated");

    JS_FreeValue(docctx, rec);
    return indicated;
}

void focus_moves_by_pointer(JSContext *docctx, JSValueConst area)
{
    int kind;
    JSValue was = focused_area_of(docctx, &kind), rec;

    if (node_of(area) != (kind == FA_ELEMENT ? node_of(was) : NULL)) {
        rec = realm_value_get(docctx, g_focus_slot);
        JS_SetPropertyStr(docctx, rec, "pointer", JS_TRUE);
        JS_FreeValue(docctx, rec);
    }
    JS_FreeValue(docctx, was);
}

void focus_key_pressed(JSContext *docctx)
{
    int kind;
    JSValue el = focused_area_of(docctx, &kind), rec = realm_value_get(docctx, g_focus_slot);

    if (focus_record_bool(docctx, rec, "pointer")) JS_SetPropertyStr(docctx, rec, "pointer", JS_FALSE);
    if (kind == FA_ELEMENT && !focus_record_bool(docctx, rec, "indicated")) {
        JS_SetPropertyStr(docctx, rec, "indicated", JS_TRUE);
        pseudo_state_focus_changing(docctx, node_of(el), false, node_of(el), true);
    }
    JS_FreeValue(docctx, rec);
    JS_FreeValue(docctx, el);
}

/* ---- the navigable tree ---- */

/* The realm of the navigable `proxy` names, or NULL when another instance holds its active document. */
static JSContext *navigable_realm_local(JSContext *ctx, JSValueConst proxy)
{
    if (!JS_IsObject(proxy) || window_proxy_is_remote(proxy)) return NULL;
    return window_proxy_realm(ctx, proxy);
}

/* The top-level traversable's realm, or NULL when another instance holds it. */
static JSContext *top_traversable_realm(JSContext *ctx)
{
    JSValue top = window_proxy_top_navigable(ctx, document_window_proxy(ctx));
    JSContext *realm = navigable_realm_local(ctx, top);

    JS_FreeValue(ctx, top);
    return realm;
}

/* §6.6.2's has system focus. Every top-level traversable has it, whichever instance holds the traversable:
   Chromium also keeps a copy of the page's focus in each process that holds a frame of it
   (FrameTree::ReplicatePageFocus, 159.0.8154.112).

   Named residual. Not covered: a change of system focus. Next diff builds: `window.focus()`'s transfer between
   top-level traversables (FOC_ENTER's DCHECK), written into every instance that holds a frame of either page.
   Absence shows as: an opener's frames answering `hasFocus()` true after its popup took the focus. */
static bool traversable_has_system_focus(JSContext *ctx)
{
    DCHECK(window_proxy_is(document_window_proxy(ctx)),
           "HTML §6.6.2's system focus was asked of a realm whose Document has no navigable, so it has no "
           "top-level traversable to have it — §6.6.6's has focus steps answer false before asking");
    return true;
}

/* The realm of the element's content navigable, or NULL when it has none in this flow or another instance holds
   it. Not through `contentWindow`, which is an accessor. */
static JSContext *content_navigable_realm(JSContext *ctx, JSValueConst el)
{
    JSValue nav;
    JSContext *realm;

    if (!JS_IsObject(el) || !iframe_has_navigable(ctx, el)) return NULL;
    nav = iframe_navigable(ctx, el);
    realm = navigable_realm_local(ctx, nav);
    JS_FreeValue(ctx, nav);
    return realm;
}

/* The outermost document of `ctx`'s navigable ancestry that this agent holds: the top-level traversable's
   (`*framed` false), or a framed root, whose parent another instance holds and where the focus chain leaves
   this agent. */
static JSContext *agent_root_realm(JSContext *ctx, bool *framed)
{
    JSContext *realm = ctx;

    for (;;) {
        JSValue parent = window_proxy_parent_navigable(realm, document_window_proxy(realm));
        JSContext *up;

        if (!JS_IsObject(parent)) {
            JS_FreeValue(realm, parent);
            *framed = false;
            return realm;
        }
        up = navigable_realm_local(realm, parent);
        JS_FreeValue(realm, parent);
        if (!up) {
            *framed = true;
            return realm;
        }
        realm = up;
    }
}

/* Whether the top-level traversable's focus chain enters this agent through the framed root `root`, as the last
   focus update steps left it. Per flow, in the focus record. */
static bool focus_entered(JSContext *root)
{
    JSValue rec = realm_value_get(root, g_focus_slot), v;
    bool entered;

    DCHECK(JS_IsObject(rec), "a framed root answered whether focus entered it with no focus record");
    v = JS_GetPropertyStr(root, rec, "entered");
    DCHECK(JS_IsBool(v), "a focus record's `entered` is not the boolean focus_install_document_members set");
    entered = JS_ToBool(root, v);
    JS_FreeValue(root, rec);
    return entered;
}

/* The focus update steps passing the entry of the Document `doc`, in a new chain when `entering` and in an old
   one when not. Only a framed root keeps the fact. */
static void focus_entered_note(JSValueConst doc, bool entering)
{
    JSContext *realm = document_active_realm_of(node_of(doc)), *root;
    JSValue rec;
    bool framed;

    DCHECK(realm != NULL, "§6.6.4's focus update steps passed a Document that is no realm's active document");
    root = agent_root_realm(realm, &framed);
    if (root != realm || !framed) return;
    rec = realm_value_get(root, g_focus_slot);
    JS_SetPropertyStr(root, rec, "entered", JS_NewBool(root, entering));
    JS_FreeValue(root, rec);
}

/* The realm the currently focused area is walked down from: the top's when this agent holds it, else `ctx`'s
   framed root while the focus chain enters through it, else NULL.

   Named residual. Not covered: the entries of the chain that other instances hold (the container's designation
   in its parent, that Window's `blur`, and the blur of the frame the focus left), and a second framed root of
   one page. Next diff builds: the zone's transfer of the focused frame to every instance of the page, as
   FrameTree::SetFocusedFrame tells each renderer. Absence shows as: a parent's activeElement not becoming the
   iframe, and hasFocus() staying true in a cross-origin frame after a click outside it. */
static JSContext *focus_entry_realm(JSContext *ctx)
{
    bool framed;
    JSContext *root = agent_root_realm(ctx, &framed);

    return !framed || focus_entered(root) ? root : NULL;
}

/* The element whose content navigable is `child`'s, owned; JS_UNDEFINED for a top-level navigable and for a
   framed root.

   Named residual. Not covered: rests, since the walk is over the parent's whole tree. Next diff builds:
   window_proxy_container (core/frame/window_proxy.h) here, which answers from the element it recorded. Absence
   shows as: a slice overrun when the focus moves into a frame of a large document. */
static JSValue navigable_container_of(JSContext *child)
{
    JSValue proxy_parent = window_proxy_parent_navigable(child, document_window_proxy(child));
    JSValueConst own = document_window_proxy(child);
    JSContext *parent;
    lxb_dom_node_t *root, *n;

    if (!JS_IsObject(proxy_parent)) { JS_FreeValue(child, proxy_parent); return JS_UNDEFINED; }
    parent = navigable_realm_local(child, proxy_parent);
    JS_FreeValue(child, proxy_parent);
    if (!parent) return JS_UNDEFINED;
    root = document_root_node(parent);
    /* Shadow-including: a frame inside a shadow tree has a navigable too. */
    for (n = root; n; n = shadow_root_next_in_shadow_including(parent, n, root)) {
        JSValueConst wrap;
        JSValue nav;
        bool mine;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        wrap = node_wrap_peek(n);
        if (!JS_IsObject(wrap) || !iframe_has_navigable(parent, wrap)) continue;
        nav = iframe_navigable(parent, wrap);
        mine = JS_VALUE_GET_PTR(nav) == JS_VALUE_GET_PTR(own);
        JS_FreeValue(parent, nav);
        if (mine) return JS_DupValue(parent, wrap);
    }
    /* §7.3.1.6's destroy a child navigable is what clears the element's link. */
    DFAIL("HTML §6.6.2's focus chain found no navigable container for a document whose navigable HAS a parent "
          "— in this tree every child navigable comes from §4.8.5's iframe post-connection steps (html_iframe.c "
          "is navigable_create's only caller for a child), and the walk above crosses shadow boundaries, so a "
          "parent holding no such element means the element was REMOVED and its navigable outlived it. Build "
          "HTML §7.3.1.6 Navigable destruction's destroy a navigable, driven from the removing steps, so the "
          "child stops being reachable when its container goes");
    return JS_UNDEFINED;
}

/* ---- which elements are focusable areas ---- */

static const lxb_char_t *el_attr(const lxb_dom_node_t *n, const char *name, size_t *plen)
{
    *plen = 0;
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return NULL;
    return lxb_dom_element_get_attribute(lxb_dom_interface_element((lxb_dom_node_t *)n),
                                         (const lxb_char_t *)name, strlen(name), plen);
}

static bool el_is(const lxb_dom_node_t *n, const char *local)
{
    size_t qn = 0;
    const lxb_char_t *q;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    q = lxb_dom_element_qualified_name(lxb_dom_interface_element((lxb_dom_node_t *)n), &qn);
    return q && qn == strlen(local) && !memcmp(q, local, qn);
}

/* §6.6.3's tabindex value, false for null. A value out of range parses, so it keeps its sign, which is all that
   both kinds of caller read of it. */
static bool tabindex_value(const lxb_dom_node_t *n, long long *pv)
{
    size_t len = 0;
    const lxb_char_t *v = el_attr(n, "tabindex", &len);
    HtmlInteger parsed;

    if (!v || !html_parse_integer((const char *)v, len, &parsed)) return false;
    *pv = parsed.overflow ? (parsed.negative ? LLONG_MIN : LLONG_MAX) : parsed.value;
    return true;
}

/* §6.3 "Inert subtrees": `inert` on the node or an ancestor of it, or a modal dialog that blocks the document.

   Named residual. Not covered: an ancestor across a shadow boundary, since the walk ends at a shadow root, and
   §6.3.1's modal dialog, which escapes the inertness of its ancestors. Next diff builds: this walk over
   flat_tree_parent (core/dom/flat_tree.h), ending at the dialog that blocks the document. Absence shows as:
   `focus()` reaching a button in the shadow tree of an inert host, and showModal() on a dialog inside `<main
   inert>` focusing nothing. Chrome 159.0.8154.112 refuses the first and focuses in the second. */
static bool node_is_inert(JSContext *ctx, const lxb_dom_node_t *n)
{
    const lxb_dom_node_t *a;
    size_t len = 0;

    for (a = n; a; a = a->parent)
        if (a->type == LXB_DOM_NODE_TYPE_ELEMENT && el_attr(a, "inert", &len)) return true;
    return html_dialog_node_is_blocked_by_modal_dialog(ctx, n);
}

/* The elements §6.6.3 suggests as focusable areas. Not the getter's list (el_tabindex_default_is_zero), which
   has no conditions. An element with `draggable` is not here, since this user agent starts no drag without a
   pointing device.

   Named residual. Not covered: `video` and `audio` with `controls`, which the standard leaves to the user
   agent. Next diff builds: both, once the box tests of a media element are checked against Chromium's. Absence
   shows as: `video.focus()` leaving activeElement where it was; Chrome 159.0.8154.112 moves it to the video. */
static bool el_is_ua_focusable(const lxb_dom_node_t *n)
{
    size_t len = 0;

    if (el_is(n, "a") || el_is(n, "area")) return el_attr(n, "href", &len) != NULL;
    if (el_is(n, "button") || el_is(n, "select") || el_is(n, "textarea")) return true;
    if (el_is(n, "input")) {
        const lxb_char_t *t = el_attr(n, "type", &len);
        return !(t && len == 6 && !strncasecmp((const char *)t, "hidden", 6));
    }
    if (el_is(n, "summary")) return html_summary_is_for_parent_details(n);
    if (html_element_is_editing_host(lxb_dom_interface_element((lxb_dom_node_t *)n))) return true;
    return el_is(n, "iframe");   /* a navigable container */
}

/* §6.6.2's first row, an element that is a focusable area. */
static bool el_is_focusable_area(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    lxb_dom_node_t *sr;
    long long ti;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    if (!tabindex_value(n, &ti) && !el_is_ua_focusable(n)) return false;
    /* A host that delegates its focus is not one itself, which sends the focusing steps to its focus delegate. */
    sr = shadow_root_of_element(ctx, lxb_dom_interface_element(n));
    if (sr && shadow_root_flag(ctx, sr, SHADOW_ROOT_DELEGATES_FOCUS)) return false;
    if (html_form_control_is_disabled(ctx, el)) return false;   /* not actually disabled */
    if (node_is_inert(ctx, n)) return false;
    /* css-contain-2 §4: what `content-visibility: hidden` skips is not "selectable or focusable"; what `auto` skips is. */
    return element_view_has_box(n) && display_lock_over(n, true) == NULL;
}

/* Sequentially focusable: a focusable area whose tabindex value is not negative. */
static bool el_is_sequentially_focusable(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    long long ti;

    if (!el_is_focusable_area(ctx, el)) return false;
    return !(tabindex_value(n, &ti) && ti < 0);
}

/* ---- get the focusable area, and the focus delegate ---- */

/* The standard's recursion goes one level deeper for each nested host that delegates its focus, which is the
   page's depth. So the levels are an explicit stack on the heap. */

/* One level: the subtree, the walk's position in it, which pass runs, and whether this level's own focus target
   is a `dialog`. */
typedef struct {
    lxb_dom_node_t *root, *cur;
    uint8_t         pass;       /* 0 the autofocus pass, 1 the plain one */
    uint8_t         is_dialog;
} DelegateFrame;

/* Get the focusable area, but for its recursion: `*pdescend` is the shadow root to search when the target is a
   host that delegates its focus, and NULL otherwise. `*pk` is FA_NONE for null. */
static void focusable_area_here(JSContext *ctx, int kind, JSValueConst v, int *pk, JSValue *pv,
                                lxb_dom_node_t **pdescend)
{
    lxb_dom_node_t *n;

    *pk = FA_NONE;
    *pv = JS_UNDEFINED;
    *pdescend = NULL;
    if (kind == FA_NAVIGABLE) {
        /* A navigable: its active document. */
        JSContext *realm = navigable_realm_local(ctx, v);

        DCHECK(realm != NULL, "HTML §6.6.4's get the focusable area was given a navigable whose active document "
                              "is in another WASM instance — focusing it is that instance's operation, reached "
                              "by a cross-instance request (SECURITY.md's closed set). Build it in "
                              "core/frame/window_proxy.c");
        if (!realm) return;
        *pk = FA_DOCUMENT;
        *pv = JS_DupValue(realm, document_object(realm));
        return;
    }
    DCHECK(kind == FA_ELEMENT, "HTML §6.6.4's get the focusable area was given something that is neither an "
                               "element nor a navigable — the algorithm is stated over exactly those two");
    n = node_of(v);
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return;
    /* The document element: the viewport. */
    if (n->owner_document && n == document_document_element_of(lxb_dom_interface_node(n->owner_document))) {
        JSContext *realm = document_active_realm_of(lxb_dom_interface_node(n->owner_document));
        if (realm) {
            *pk = FA_VIEWPORT;
            *pv = JS_DupValue(realm, document_object(realm));
        }
        /* A Document that no navigable holds has no viewport. */
        return;
    }
    /* A navigable container. */
    {
        JSContext *inner = content_navigable_realm(ctx, v);
        if (inner) {
            *pk = FA_DOCUMENT;
            *pv = JS_DupValue(inner, document_object(inner));
            return;
        }
    }
    /* A shadow host that delegates its focus. */
    {
        lxb_dom_node_t *sr = shadow_root_of_element(ctx, lxb_dom_interface_element(n));
        JSContext *top;

        if (!sr || !shadow_root_flag(ctx, sr, SHADOW_ROOT_DELEGATES_FOCUS)) return;
        /* It keeps the area that is focused inside it.

           Named residual. Not covered: a host in a child frame, since the top document's own focused area is
           then the frame's element. Next diff builds: currently_focused_area here, which walks down to it.
           Absence shows as: focus() on a component in an iframe moving the focus from the field being typed in
           to the component's first control. */
        top = top_traversable_realm(ctx);
        if (top) {
            int fk;
            JSValue focused = focused_area_of(top, &fk);
            lxb_dom_node_t *anchor = node_of(focused);

            if (fk == FA_ELEMENT && anchor && shadow_root_is_shadow_including_inclusive_ancestor(n, anchor)) {
                *pk = FA_ELEMENT;
                *pv = focused;
                return;
            }
            JS_FreeValue(top, focused);
        }
        *pdescend = sr;
    }
}

/* The focus delegate's and the autofocus delegate's search together. Each level runs the autofocus pass, then
   the plain pass. A host that delegates its focus pushes a level, and a level that runs out goes back to the
   one below it.

   `autofocus_only` is the autofocus delegate, which ends where the outermost level's autofocus pass does.
   The focus trigger is not a parameter: it only drops an autofocus area that is not click focusable, and every
   focusable area is (mouse_event_manager.c). Descendants, not shadow-including ones, so a delegation stops at a
   host that does not delegate. */
static void delegate_search(JSContext *ctx, lxb_dom_node_t *root, bool is_dialog, bool autofocus_only, int *pk,
                            JSValue *pv)
{
    DelegateFrame *stack;
    size_t depth = 1, cap = 8;

    *pk = FA_NONE;
    *pv = JS_UNDEFINED;
    stack = js_malloc(ctx, cap * sizeof *stack);
    CHECK(stack != NULL, "focus: OOM building §6.6.4's focus delegate search stack");
    stack[0].root = root;
    stack[0].cur = root;
    stack[0].pass = 0;
    stack[0].is_dialog = is_dialog;
    while (depth) {
        DelegateFrame *f = &stack[depth - 1];
        lxb_dom_node_t *descend = NULL;
        JSValue wrap;
        bool hit;

        f->cur = node_next_in(f->cur, f->root);
        if (!f->cur) {
            if (f->pass == 0 && !(autofocus_only && depth == 1)) { f->pass = 1; f->cur = f->root; continue; }
            depth--;
            continue;
        }
        if (f->cur->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        /* A valueless attribute has a NULL value, so the test is for presence. */
        if (f->pass == 0 && !lxb_dom_element_has_attribute(lxb_dom_interface_element(f->cur),
                                                           (const lxb_char_t *)"autofocus", 9))
            continue;
        wrap = node_wrap(ctx, f->cur);
        /* A dialog's plain pass takes only sequentially focusable areas. */
        hit = (f->pass == 0 || !f->is_dialog) ? el_is_focusable_area(ctx, wrap)
                                              : el_is_sequentially_focusable(ctx, wrap);
        if (hit) {
            *pk = FA_ELEMENT;
            *pv = wrap;
            js_free(ctx, stack);
            return;
        }
        focusable_area_here(ctx, FA_ELEMENT, wrap, pk, pv, &descend);
        if (*pk != FA_NONE) {
            JS_FreeValue(ctx, wrap);
            js_free(ctx, stack);
            return;
        }
        if (!descend) { JS_FreeValue(ctx, wrap); continue; }
        {
            bool dialog_level = el_is(f->cur, "dialog");

            JS_FreeValue(ctx, wrap);
            if (depth == cap) {
                DelegateFrame *grown = js_realloc(ctx, stack, cap * 2 * sizeof *stack);
                CHECK(grown != NULL, "focus: OOM growing §6.6.4's focus delegate search stack — the depth is "
                                     "the page's nesting of delegating shadow hosts");
                stack = grown;
                cap *= 2;
            }
            stack[depth].root = descend;
            stack[depth].cur = descend;
            stack[depth].pass = 0;
            stack[depth].is_dialog = dialog_level;
            depth++;
        }
    }
    js_free(ctx, stack);
}

/* Get the focusable area. `*pk` is FA_NONE for null. */
static void get_focusable_area(JSContext *ctx, int kind, JSValueConst v, int *pk, JSValue *pv)
{
    lxb_dom_node_t *descend = NULL;

    focusable_area_here(ctx, kind, v, pk, pv, &descend);
    if (*pk == FA_NONE && descend)
        delegate_search(ctx, descend, el_is(node_of(v), "dialog"), false, pk, pv);
}

/* A search's answer as the element its callers focus, owned, or JS_NULL for none. Takes `found`. */
static JSValue delegate_element(JSContext *ctx, int kind, JSValue found)
{
    if (kind == FA_NONE) {
        JS_FreeValue(ctx, found);
        return JS_NULL;                                                                        /* step 7 */
    }
    if (kind != FA_ELEMENT)
        DFAIL("HTML §6.6.4 Processing model's FOCUS DELEGATE answered with a focusable area that is not an "
              "element — §6.6.2 Data model's viewport, a Document, or a navigable's active document, each of "
              "which its get-the-focusable-area branches can return. Its caller is HTML §4.11.4 The dialog "
              "element's dialog focusing steps step 4, whose step 6 runs the focusing steps for `control`, and "
              "focus_element_run takes an ELEMENT. BUILD the kind-carrying entry beside focus_element_run — "
              "the one machine already holds a §6.6.2 kind on its own state — and hand this answer to it "
              "whole, rather than narrowing the delegate to elements here");
    return found;
}

/* The focus delegate; see focus.h. */
JSValue focus_delegate(JSContext *ctx, JSValueConst focus_target)
{
    lxb_dom_node_t *n = node_of(focus_target);
    lxb_dom_node_t *sr, *where_to_look;
    JSValue found;
    int kind;

    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "HTML §6.6.4 Processing model's FOCUS DELEGATE was asked of something that is not an element — the "
           "standard states it over a focusTarget, and its one caller in this build is §4.11.4's dialog "
           "focusing steps step 4, whose subject is the brand-checked `dialog` receiver");
    DCHECK(css_cascade_record_is_held(),
           "HTML §6.6.4's FOCUS DELEGATE was asked with no layout job entered — §4.11.4's dialog focusing steps "
           "enter one, so each candidate's box test reads that job's cascade record");
    sr = shadow_root_of_element(ctx, lxb_dom_interface_element(n));
    /* Step 1. An element that is no host at all goes on. */
    if (sr && !shadow_root_flag(ctx, sr, SHADOW_ROOT_DELEGATES_FOCUS)) return JS_NULL;
    /* Steps 2 and 3. */
    where_to_look = sr ? sr : n;
    /* Steps 4 to 6. The condition is over the focus target, not over its shadow root. */
    delegate_search(ctx, where_to_look, el_is(n, "dialog"), false, &kind, &found);
    return delegate_element(ctx, kind, found);
}

JSValue focus_autofocus_delegate(JSContext *ctx, JSValueConst focus_target)
{
    lxb_dom_node_t *n = node_of(focus_target);
    JSValue found;
    int kind;

    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && css_cascade_record_is_held(),
           "HTML §6.6.4's autofocus delegate was asked of no element, or with no layout job entered");
    delegate_search(ctx, n, el_is(n, "dialog"), true, &kind, &found);
    return delegate_element(ctx, kind, found);
}

/* ---- the focus chain ---- */

/* An Array of alternating kinds and values. A JS value, because a flow holds it across a suspension. */

static void chain_push(JSContext *ctx, JSValueConst chain, uint32_t *n, int kind, JSValueConst v)
{
    JS_DefinePropertyValueUint32(ctx, (JSValue)chain, *n * 2, JS_NewInt32(ctx, kind), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, (JSValue)chain, *n * 2 + 1, JS_DupValue(ctx, v), JS_PROP_C_W_E);
    (*n)++;
}

static int chain_kind(JSContext *ctx, JSValueConst chain, uint32_t i)
{
    JSValue k = JS_GetPropertyUint32(ctx, chain, i * 2);
    int32_t v = 0;

    JS_ToInt32(ctx, &v, k);
    JS_FreeValue(ctx, k);
    DCHECK(v > FA_NONE && v <= FA_NAVIGABLE, "a focus chain entry carried a kind §6.6 does not define");
    return (int)v;
}

/* Owned. */
static JSValue chain_value(JSContext *ctx, JSValueConst chain, uint32_t i)
{
    return JS_GetPropertyUint32(ctx, chain, i * 2 + 1);
}

/* The focus chain of `subject`, into `chain`, with `*pn` entries.

   Step 3.3 goes from a child's Document to its navigable's parent, which is a navigable and would end the chain
   there. §6.6.6's note says that a focused child navigable has its container focused in the parent, so the
   chain goes to the container. */
static void focus_chain_build(JSContext *ctx, JSValueConst chain, uint32_t *pn, int kind, JSValueConst subject)
{
    JSValue cur = JS_DupValue(ctx, subject);
    int k = kind;

    *pn = 0;
    for (;;) {
        lxb_dom_node_t *n = node_of(cur);
        JSContext *realm;

        chain_push(ctx, chain, pn, k, cur);                                             /* step 3.1 */
        /* Step 3.2 is for the areas that are only part of an element. */
        if (k == FA_ELEMENT || k == FA_VIEWPORT) {                                      /* step 3.3 */
            lxb_dom_node_t *doc = k == FA_VIEWPORT ? n
                                                   : (n && n->owner_document
                                                          ? lxb_dom_interface_node(n->owner_document) : NULL);
            realm = document_active_realm_of(doc);
            if (!realm) break;
            JS_FreeValue(ctx, cur);
            cur = JS_DupValue(realm, document_object(realm));
            k = FA_DOCUMENT;
            continue;
        }
        DCHECK(k == FA_DOCUMENT, "a focus chain walked into an entry that is neither an area nor a Document");
        realm = document_active_realm_of(n);
        if (!realm) break;
        {
            JSValue container = navigable_container_of(realm);

            if (!JS_IsObject(container)) { JS_FreeValue(ctx, container); break; }
            JS_FreeValue(ctx, cur);
            cur = container;
            k = FA_ELEMENT;
        }
    }
    JS_FreeValue(ctx, cur);
}

/* The part of the currently focused area of a top-level traversable that this agent holds. Owned; `*pk` is
   FA_NONE for null, and when the focus chain does not enter this agent. */
static void currently_focused_area(JSContext *ctx, int *pk, JSValue *pv)
{
    JSContext *realm;

    *pk = FA_NONE;
    *pv = JS_UNDEFINED;
    if (!traversable_has_system_focus(ctx)) return;                                     /* step 1 */
    realm = focus_entry_realm(ctx);                                                     /* step 2 */
    if (!realm) return;
    for (;;) {                                                                          /* step 3 */
        JSContext *inner;
        int k;
        JSValue area = focused_area_of(realm, &k);

        inner = k == FA_ELEMENT ? content_navigable_realm(realm, area) : NULL;
        if (!inner) {
            *pk = k;                                                                    /* steps 4-5 */
            *pv = area;
            return;
        }
        JS_FreeValue(realm, area);
        realm = inner;
    }
}

/* ---- fire a focus event ---- */

/* The event of fire a focus event; the caller fires it. `entry` is the chain's entry, whose node document's
   Window is `view`, and the event is made in that document's realm. */
static JSValue fire_a_focus_event_new(int kind, JSValueConst entry, const char *type,
                                      bool bubbles, JSValueConst related)
{
    lxb_dom_node_t *n = node_of(entry);
    JSContext *realm;
    JSValueConst view;

    DCHECK(kind == FA_ELEMENT || kind == FA_DOCUMENT,
           "§6.6.4's fire a focus event was reached for a chain entry that fires none — a viewport's event "
           "target is null and the caller returns before the mint");
    DCHECK(n != NULL, "§6.6.4's fire a focus event was given a chain entry that is not a node — every entry "
                      "that has an event target is an Element or a Document");
    realm = document_realm_of(n);
    DCHECK(realm != NULL, "§6.6.4's fire a focus event reached a node whose document has no realm — a focus "
                          "chain is built from the currently focused area of a top-level traversable, so every "
                          "document in it is some realm's active document");
    view = document_window_of(n);
    DCHECK(JS_IsObject(view), "§6.6.4's fire a focus event reached a document with no relevant global object — "
                              "a document with no browsing context has no focused area and cannot be in a "
                              "focus chain at all");
    return focus_event_new_to_fire(realm, type, bubbles, related, view);
}

/* ---- activeElement and hasFocus() ---- */

/* The getter over a Document or a ShadowRoot, which is what the candidate is retargeted against. */
static JSValue js_active_element(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val), *doc, *cand_node;
    JSContext *realm;
    JSValue candidate, retargeted;
    int kind;

    (void)magic;
    if (!n || (n->type != LXB_DOM_NODE_TYPE_DOCUMENT && !shadow_root_is(n)))
        return JS_ThrowTypeError(ctx, "this is not a Document or a ShadowRoot");
    /* Step 1. */
    doc = n->type == LXB_DOM_NODE_TYPE_DOCUMENT
              ? n : (n->owner_document ? lxb_dom_interface_node(n->owner_document) : NULL);
    realm = document_active_realm_of(doc);
    if (!realm) return JS_NULL;   /* a Document no navigable holds */
    candidate = focused_area_of(realm, &kind);
    DCHECK(kind == FA_ELEMENT || kind == FA_VIEWPORT,
           "§6.6.6's activeElement read a focused area that is neither an element nor a viewport");
    retargeted = event_target_retarget(ctx, candidate, this_val);                       /* step 2 */
    JS_FreeValue(ctx, candidate);
    cand_node = node_of(retargeted);
    if (!cand_node || node_root(cand_node) != n) {                                      /* step 3 */
        JS_FreeValue(ctx, retargeted);
        return JS_NULL;
    }
    if (cand_node->type != LXB_DOM_NODE_TYPE_DOCUMENT) return retargeted;               /* step 4 */
    JS_FreeValue(ctx, retargeted);
    {
        lxb_dom_node_t *body = document_body_of(cand_node);                             /* step 5 */
        if (body) return node_wrap(ctx, body);
    }
    return node_wrap(ctx, document_document_element_of(cand_node));                      /* steps 6-7 */
}

/* The has focus steps. */
static JSValue js_has_focus(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    JSContext *target, *realm;

    (void)argc; (void)argv; (void)magic;
    if (!n || n->type != LXB_DOM_NODE_TYPE_DOCUMENT)
        return JS_ThrowTypeError(ctx, "this is not a Document");
    target = document_active_realm_of(n);
    /* A Document no navigable holds. */
    if (!target) return JS_FALSE;
    if (!traversable_has_system_focus(target)) return JS_FALSE;                         /* step 1 */
    realm = focus_entry_realm(target);                                                  /* step 2 */
    if (!realm) return JS_FALSE;
    for (;;) {                                                                          /* step 3 */
        JSContext *inner;
        int k;
        JSValue area;

        if (realm == target) return JS_TRUE;                                            /* step 3.1 */
        area = focused_area_of(realm, &k);
        inner = k == FA_ELEMENT ? content_navigable_realm(realm, area) : NULL;          /* step 3.2 */
        JS_FreeValue(realm, area);
        if (!inner) return JS_FALSE;                                                    /* step 3.3 */
        realm = inner;
    }
}

/* ---- the focusing, unfocusing and focus update steps ---- */

/* One machine, since the unfocusing steps end in the focusing steps and those in the focus update steps. It
   rests at each event it fires and once per entry of a chain. */
#define FOCUS_STAGES(X) \
    X(FOC_ENTER,    "HTML §6.6.6 focus()/blur() step 1 (the algorithm's focus target, and the Document the " \
                    "allow focus steps are given)") \
    X(FOC_ALLOW,    "HTML §6.6.6 focus() step 1 → the ALLOW FOCUS STEPS' second clause (target's relevant " \
                    "global object has TRANSIENT ACTIVATION — unknown external state, so the flow forks here " \
                    "and the refused arm and the focusing arm are two worlds)") \
    X(FOC_UNFOCUS,  "HTML §6.6.4 unfocusing steps steps 1-7 (the delegating host, inert, the old chain, and " \
                    "the branch on the top document's system focus)") \
    X(FOC_AREA,     "HTML §6.6.4 focusing steps steps 1-5 (get the focusable area over the focus delegate " \
                    "search, the fallback target, the navigable container, inert, and the already-focused " \
                    "early return)") \
    X(FOC_CHAINS,   "HTML §6.6.4 focusing steps steps 6-7 and focus update steps step 1 (the old chain, the " \
                    "new chain, and popping their common tail)") \
    X(FOC_CHANGE,   "HTML §6.6.4 focus update steps step 2.1 (one old-chain entry: fire `change` at an input " \
                    "the user edited without committing)") \
    X(FOC_BLUR,     "HTML §6.6.4 focus update steps steps 2.2-2.4 (the blur event target, the related blur " \
                    "target, and fire a focus event named `blur`)") \
    X(FOC_FOCUSOUT, "UI Events §3.3.2's focus event order (`focusout` follows `blur`, bubbling, at the same " \
                    "target with the same related target)") \
    X(FOC_FOCUS,    "HTML §6.6.4 focus update steps steps 4.1-4.4 (one new-chain entry in reverse order: " \
                    "designate the focused area of the document, then fire a focus event named `focus`)") \
    X(FOC_FOCUSIN,  "UI Events §3.3.2's focus event order (`focusin` follows `focus`, bubbling, at the same " \
                    "target with the same related target)") \
    X(FOC_SCROLL,   "HTML §6.6.6 focus(options) step 4 (this element's box tests under a resting drive, then " \
                    "CSSOM VIEW §6.1 scroll a target into view begun with \"center\", \"center\")") \
    X(FOC_SCROLL_BOX, "HTML §6.6.6 focus(options) step 4: CSSOM VIEW §6.1 \"Element Scrolling Members\" step " \
                      "2, one unit of its ancestor walk")
enum { IDL_STEP_STAGE_BASE(FOCUS_STAGES) FOCUS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const FOCUS_STEPS[] = { FOCUS_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The entry points, as the magic. The last two are no member's: §8.1.7.3 step 17's focus fixup, and the
   focusing steps for an element that an algorithm elsewhere names (focus_element_run). */
enum { FOCUS_EL_FOCUS = 0, FOCUS_EL_BLUR, FOCUS_WIN_FOCUS, FOCUS_VIEWPORT, FOCUS_AUTOFOCUS };

typedef struct {
    uint8_t  fphase;                 /* the fire's own phase */
    uint8_t  ua_phase;               /* the transient activation question's own phase */
    uint8_t  kind;                   /* the focus target's kind */
    JSValue  target;                 /* the focus target (owned) */
    /* The Document the allow focus steps are given, as its WindowProxy (owned), or JS_UNDEFINED. Held here
       because the stage that asks is a rest point. */
    JSValue  allow_win;
    JSValue  old_chain, new_chain;   /* owned */
    uint32_t old_n, new_n;           /* how many entries of each are left after the pop */
    uint32_t i, j;                   /* the entries of the old and of the new chain already done */
    JSValue  ev;                     /* the event being fired (owned) */
    /* The fire's buffer. */
    EventFireCb cb;
    bool     scroll;                 /* whether focus(options) step 4 runs */
    FocusVisible visible;            /* …and what its step 3 reads */
    LayoutJob *job;                  /* step 4's layout job, owned */
    ElementScrollingIntoView walk;   /* step 4's walk; DOM nodes, which a fork shares by address */
} FocusState;

static void focus_state_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    FocusState *s = st;
    int k;

    v->val(ctx, &s->target);
    v->val(ctx, &s->allow_win);
    v->val(ctx, &s->old_chain);
    v->val(ctx, &s->new_chain);
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
}

/* Before anything can fail, since the teardown frees what the visit names. */
static bool focus_state_init(JSContext *ctx, FocusState *s)
{
    int k;

    s->target = s->ev = s->allow_win = JS_UNDEFINED;
    s->old_chain = s->new_chain = JS_UNDEFINED;
    s->kind = FA_NONE;
    s->old_n = s->new_n = s->i = s->j = 0;
    s->fphase = 0;
    s->ua_phase = 0;
    s->scroll = false;
    s->job = NULL;
    STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
    s->old_chain = JS_NewArray(ctx);
    s->new_chain = JS_NewArray(ctx);
    return !JS_IsException(s->old_chain) && !JS_IsException(s->new_chain);
}

/* The allow focus steps' first clause: the Document may use the feature. */
static bool focus_allow_without_user_activation(JSContext *target)
{
    return document_allowed_to_use(target, PP_FEATURE_FOCUS_WITHOUT_USER_ACTIVATION);
}

int focus_allow_focus_steps_run(JSContext *target, JSStepHdr *h, uint8_t *phase, bool *out)
{
    if (focus_allow_without_user_activation(target)) {
        *out = true;
        return 0;
    }
    /* Named residual. Not covered: a caller with no machine to fork at, which is §6.6.7's walk over the parsed
       tree: it runs while the Document is installed, before any flow exists. Next diff builds: that walk as a
       machine the first flow drives, whose header comes here. Only the document of a cross-origin frame gets
       past the clause above. Absence shows as: a dev run of a cross-origin framed document with `autofocus`
       stopping at this assert. */
    DCHECK(h != NULL,
           "§6.6.6's ALLOW FOCUS STEPS reached their second clause — §6.4.1's TRANSIENT ACTIVATION, which is "
           "unknown external state and therefore a FORK — with no driving step machine to fork at. That is "
           "§6.6.7's walk over the tree the parser built, which runs inside document install at the pre-boot "
           "COW baseline: make those parsed-tree walks a step machine the first flow drives, and pass its "
           "header here");
    return user_activation_transient_run(target, h, phase, out);
}

/* The event target of a chain's entry, borrowed. A viewport has none. */
static JSValueConst chain_event_target(int kind, JSValueConst v)
{
    if (kind == FA_ELEMENT) return v;
    if (kind == FA_DOCUMENT) return document_window_of(node_of(v));
    return JS_NULL;   /* a viewport fires nothing */
}

/* The related target: the last entry of the other chain when both last entries are elements, else JS_NULL. Owned. */
static JSValue chain_related(JSContext *ctx, JSValueConst chain, uint32_t n, bool at_last)
{
    if (!at_last || n == 0 || chain_kind(ctx, chain, n - 1) != FA_ELEMENT) return JS_NULL;
    return chain_value(ctx, chain, n - 1);
}

/* The focusable area test on a layout job of its own. The focusing steps then write the focused area, which
   `:focus` makes a cascade input, so the record is not kept past the test.

   Named residual. Not covered: rests. This test, and the delegate search on its own job, run whole over a page's
   tree. Next diff builds: element_view_box_tests_ask under a resting drive ahead of each test, as FOC_SCROLL
   asks its own. Absence shows as: a slice overrun inside focus() or blur() with `_layoutJobRests` flat. */
static bool focus_area_test(JSContext *ctx, JSValueConst el)
{
    LayoutJob *job = layout_job_take();
    bool r;

    layout_job_enter(job);
    r = el_is_focusable_area(ctx, el);
    layout_job_leave(job);
    layout_job_release(job);
    return r;
}

static int focus_step(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                      JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    FocusState *s = state;
    int magic = idl_step_magic(hdr);
    int r;

    *presult = JS_UNDEFINED;
    /* Only a fire is answered with a value, and `fphase` tells whether one is outstanding. */
    if (s->fphase == 0) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    for (;;) {
        switch (hdr->stage) {
        case FOC_ENTER: {
            lxb_dom_node_t *n;
            JSContext *doc;

            if (!focus_state_init(ctx, s)) return -1;
            if (magic == FOCUS_WIN_FOCUS) {
                /* Window.focus() step 1. The receiver's navigable, not this realm's: a cross-origin read of the
                   member is answered with a function of the reading realm. */
                JSValueConst nav;

                nav = window_proxy_this_navigable(ctx, hdr->this_val);
                if (JS_IsUninitialized(nav)) return -1;   /* the TypeError, already thrown */
                /* Step 2. */
                if (window_proxy_navigable_null(ctx, nav)) return 0;
                DCHECK(!window_proxy_is_remote(nav),
                       "HTML §6.6.6 Focus management APIs' `Window.focus()` was called on a navigable whose "
                       "active document is in ANOTHER WASM instance — its step 3 runs the allow focus steps "
                       "over THAT document and its step 4 the focusing steps in THAT agent, so neither can be "
                       "answered out of this heap. Build it as a cross-instance request beside §7.2.1.3.1's "
                       "other members in core/frame/window_proxy.c: the flow SUSPENDS here, the peer runs "
                       "§6.6.6's steps in its own scheduled turn under this flow's world, and the flow resumes "
                       "with the completion. It is the same transfer traversable_has_system_focus names for "
                       "§6.6.2's system focus, and the two land together");
                s->kind = FA_NAVIGABLE;
                s->target = JS_DupValue(ctx, nav);
                s->allow_win = JS_DupValue(ctx, nav);
                STEP_GOTO(hdr->stage, FOC_ALLOW, &s->fphase, &s->ua_phase, NULL);
                continue;
            }
            if (magic == FOCUS_VIEWPORT) {
                /* The focus fixup, which has no allow focus steps. This machine's realm is the Document's own. */
                DCHECK(node_of(document_object(ctx)) != NULL,
                       "§8.1.7.3 step 17's focus fixup ran in a realm with no Document, so there is no viewport "
                       "for §6.6.4's focusing steps to be given");
                s->kind = FA_VIEWPORT;
                s->target = JS_DupValue(ctx, document_object(ctx));
                STEP_GOTO(hdr->stage, FOC_AREA, &s->fphase, &s->ua_phase, NULL);
                continue;
            }
            if (magic == FOCUS_AUTOFOCUS) {
                /* Focusing an element that another algorithm names. Its own allow focus steps have run, where
                   it has any. */
                DCHECK(argc == 1,
                       "§6.6.7 step 5.11.3's door was entered with something other than its one focus target");
                n = node_of(argv[0]);
                DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT,
                       "§6.6.7 step 5.11.3 was given a focus target that is not an element — an autofocus "
                       "candidate is an element carrying the `autofocus` content attribute, and nothing else "
                       "reaches this door");
                DCHECK(n != NULL && n->owner_document != NULL &&
                           document_active_realm_of(lxb_dom_interface_node(n->owner_document)) == ctx,
                       "§6.6.7 step 5.11.3's door was minted in a realm that is not the candidate's own node "
                       "document — the focus chain, the events' globals and the viewport are all read off this "
                       "machine's ctx, so a candidate in a CHILD document must be focused through the CHILD's "
                       "door (§6.6.7 step 5.4 lets a candidate belong to any document under topDocument's "
                       "top-level traversable, so this is the ordinary case and not the exotic one)");
                s->kind = FA_ELEMENT;
                s->target = JS_DupValue(ctx, argv[0]);
                STEP_GOTO(hdr->stage, FOC_AREA, &s->fphase, &s->ua_phase, NULL);
                continue;
            }
            /* The receiver is the page's, since a method can be called on anything. */
            n = node_of(hdr->this_val);
            if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) {
                JS_ThrowTypeError(ctx, "this is not an element");
                return -1;
            }
            s->kind = FA_ELEMENT;
            s->target = JS_DupValue(ctx, hdr->this_val);
            if (magic == FOCUS_EL_BLUR) {
                STEP_GOTO(hdr->stage, FOC_UNFOCUS, &s->fphase, &s->ua_phase, NULL);
                continue;
            }
            DCHECK(magic == FOCUS_EL_FOCUS,
                   "the focus machine was declared with a magic that is none of its entry points — every "
                   "algorithm that enters §6.6.4 declares one here, and a new one arrives with the branch that "
                   "sets up its focus target");
            /* Step 3, applied where the focused area is designated. */
            {
                JSValue v = argc > 0 && JS_IsObject(argv[0]) ? JS_GetPropertyStr(ctx, argv[0], "focusVisible") : JS_UNDEFINED;

                DCHECK(JS_IsUndefined(v) || JS_IsBool(v), "FocusOptions' `focusVisible` reached focus() unconverted");
                s->visible = JS_IsUndefined(v) ? FOCUS_VISIBLE_UNSTATED : JS_ToBool(ctx, v) ? FOCUS_VISIBLE_TRUE : FOCUS_VISIBLE_FALSE;
                JS_FreeValue(ctx, v);
            }
            /* Step 4 runs in FOC_SCROLL, however the focusing steps end. */
            s->scroll = !idl_dict_bool(ctx, argc > 0 ? argv[0] : JS_UNDEFINED, "preventScroll");
            /* Step 1 is given the element's node document. One that no navigable holds is refused. */
            doc = n->owner_document ? document_active_realm_of(lxb_dom_interface_node(n->owner_document)) : NULL;
            if (!doc) return 0;
            s->allow_win = JS_DupValue(ctx, document_window_proxy(doc));
            STEP_GOTO(hdr->stage, FOC_ALLOW, &s->fphase, &s->ua_phase, NULL);
            continue;
        }

        case FOC_ALLOW: {
            /* A stage of its own, since a machine has one request outstanding at a time. */
            bool allowed = false;
            JSContext *doc;
            int r;

            DCHECK(window_proxy_is(s->allow_win),
                   "§6.6.6 step 1 reached the allow focus steps with no Document to run them over — every "
                   "entry point that sets this stage sets the WindowProxy beside it");
            doc = window_proxy_realm(ctx, s->allow_win);
            r = focus_allow_focus_steps_run(doc, hdr, &s->ua_phase, &allowed);
            if (r) return r;
            if (!allowed) return 0;
            STEP_GOTO(hdr->stage, FOC_AREA, &s->fphase, &s->ua_phase, NULL);
            continue;
        }

        case FOC_UNFOCUS: {
            /* The unfocusing steps. */
            int fk;
            JSValue focused;
            JSContext *top = focus_entry_realm(ctx);
            lxb_dom_node_t *n;
            uint32_t e;
            bool in_chain = false;

            if (!top) return 0;
            currently_focused_area(ctx, &fk, &focused);
            /* Step 1. */
            n = node_of(s->target);
            if (fk == FA_ELEMENT && n && n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
                lxb_dom_node_t *sr = shadow_root_of_element(ctx, lxb_dom_interface_element(n));
                lxb_dom_node_t *anchor = node_of(focused);
                if (sr && shadow_root_flag(ctx, sr, SHADOW_ROOT_DELEGATES_FOCUS) && anchor &&
                    shadow_root_is_shadow_including_inclusive_ancestor(sr, anchor)) {
                    JS_FreeValue(ctx, s->target);
                    s->target = JS_DupValue(ctx, focused);
                    s->kind = FA_ELEMENT;
                    n = anchor;
                }
            }
            if (n && node_is_inert(ctx, n)) { JS_FreeValue(ctx, focused); return 0; }         /* step 2 */
            /* Step 4. The chain of the area that is focused now. Built from the target, it would make step 5
               always true. */
            if (fk == FA_NONE) { JS_FreeValue(ctx, focused); return 0; }
            focus_chain_build(ctx, s->old_chain, &s->old_n, fk, focused);               /* step 4 */
            JS_FreeValue(ctx, focused);
            for (e = 0; e < s->old_n; e++) {                                            /* step 5 */
                JSValue v = chain_value(ctx, s->old_chain, e);
                bool same = chain_kind(ctx, s->old_chain, e) == s->kind &&
                            JS_VALUE_GET_PTR(v) == JS_VALUE_GET_PTR(s->target);
                JS_FreeValue(ctx, v);
                if (same) { in_chain = true; break; }
            }
            if (!in_chain) return 0;
            if (!focus_area_test(ctx, s->target)) return 0;                          /* step 6 */
            /* Steps 7 and 8. Every traversable has system focus, so the focusing steps run for the top
               document's viewport. */
            {
                JSContext *doc_realm;
                JSValue last = chain_value(ctx, s->old_chain, s->old_n - 1);

                DCHECK(chain_kind(ctx, s->old_chain, s->old_n - 1) == FA_DOCUMENT,
                       "§6.6.4's unfocusing steps step 7 reached an old chain whose last entry is not a "
                       "Document — the chain is built up to the top-level traversable's Document by "
                       "construction");
                doc_realm = document_active_realm_of(node_of(last));
                DCHECK(doc_realm != NULL, "§6.6.4's topDocument is not the active document of any realm");
                DCHECK(traversable_has_system_focus(ctx),
                       "§6.6.4's unfocusing steps step 7 reached its SECOND branch: topDocument's navigable "
                       "does not have system focus, so the platform-specific conventions for REMOVING system "
                       "focus run and the focus update steps are given an EMPTY new chain. Nothing in this "
                       "build can clear system focus, so reaching it means one was added without this branch");
                JS_FreeValue(ctx, s->target);
                s->target = last;
                s->kind = FA_VIEWPORT;
                s->old_n = 0;   /* the focusing steps build their own */
                STEP_GOTO(hdr->stage, FOC_AREA, &s->fphase, &s->ua_phase, NULL);
                continue;
            }
        }

        case FOC_AREA: {
            /* The focusing steps, steps 1 to 5. */
            int fk;
            JSValue focused;

            if (s->kind == FA_NAVIGABLE ||
                (s->kind == FA_ELEMENT && !focus_area_test(ctx, s->target))) {       /* step 1 */
                int k;
                JSValue v;

                /* On a job of their own, as focus_area_test. */
                LayoutJob *job = layout_job_take();

                layout_job_enter(job);
                get_focusable_area(ctx, s->kind, s->target, &k, &v);
                layout_job_leave(job);
                layout_job_release(job);
                JS_FreeValue(ctx, s->target);
                s->target = v;
                s->kind = (uint8_t)k;
                /* Step 2. No caller passes a fallback target. */
                if (k == FA_NONE) { if (!s->scroll) return 0; STEP_GOTO(hdr->stage, FOC_SCROLL, &s->fphase,
                                                                      &s->ua_phase, NULL); continue; }
            }
            /* Step 3. */
            if (s->kind == FA_ELEMENT) {
                JSContext *inner = content_navigable_realm(ctx, s->target);
                if (inner) {
                    JS_FreeValue(ctx, s->target);
                    s->target = JS_DupValue(inner, document_object(inner));
                    s->kind = FA_DOCUMENT;
                }
            }
            if ((s->kind == FA_ELEMENT || s->kind == FA_VIEWPORT) && node_is_inert(ctx, node_of(s->target))) {
                if (!s->scroll) return 0;                                               /* step 4 */
                STEP_GOTO(hdr->stage, FOC_SCROLL, &s->fphase, &s->ua_phase, NULL);
                continue;
            }
            currently_focused_area(ctx, &fk, &focused);                                 /* step 5 */
            {
                bool already = fk == (int)s->kind && JS_IsObject(focused) &&
                               JS_VALUE_GET_PTR(focused) == JS_VALUE_GET_PTR(s->target);
                JS_FreeValue(ctx, focused);
                if (already && !s->scroll) return 0;
                if (already) { STEP_GOTO(hdr->stage, FOC_SCROLL, &s->fphase, &s->ua_phase, NULL); continue; }
            }
            STEP_GOTO(hdr->stage, FOC_CHAINS, &s->fphase, &s->ua_phase, NULL);
            continue;
        }

        case FOC_CHAINS: {
            /* Steps 6 and 7, then the focus update steps' step 1. */
            int fk;
            JSValue focused;

            currently_focused_area(ctx, &fk, &focused);                                 /* step 6 */
            s->old_n = 0;
            if (fk != FA_NONE) focus_chain_build(ctx, s->old_chain, &s->old_n, fk, focused);
            JS_FreeValue(ctx, focused);
            focus_chain_build(ctx, s->new_chain, &s->new_n, s->kind, s->target);        /* step 7 */
            while (s->old_n && s->new_n) {
                JSValue a = chain_value(ctx, s->old_chain, s->old_n - 1);
                JSValue b = chain_value(ctx, s->new_chain, s->new_n - 1);
                bool same = chain_kind(ctx, s->old_chain, s->old_n - 1) ==
                                chain_kind(ctx, s->new_chain, s->new_n - 1) &&
                            JS_VALUE_GET_PTR(a) == JS_VALUE_GET_PTR(b);

                JS_FreeValue(ctx, a);
                JS_FreeValue(ctx, b);
                if (!same) break;
                s->old_n--;
                s->new_n--;
            }
            s->i = 0;
            s->j = 0;
            STEP_GOTO(hdr->stage, FOC_CHANGE, &s->fphase, &s->ua_phase, NULL);
            continue;
        }

        case FOC_CHANGE: {
            /* Step 2.1, for a textarea too, as Chrome 159.0.8154.112 fires it. */
            JSValue entry;

            if (s->i >= s->old_n) { STEP_GOTO(hdr->stage, FOC_FOCUS, &s->fphase, &s->ua_phase, NULL); continue; }
            entry = chain_value(ctx, s->old_chain, s->i);
            if (JS_IsUndefined(s->ev) && chain_kind(ctx, s->old_chain, s->i) == FA_ELEMENT) {
                JSContext *realm = document_realm_of(node_of(entry));

                keyboard_activation_release(realm, entry);
                undo_stack_close_typing(realm, node_of(entry));
                text_control_selection_set_inner_scroll(realm, lxb_dom_interface_element(node_of(entry)), 0);
                if (text_control_change_commit(realm, entry)) {
                    JSValue type = JS_NewString(realm, "change");

                    s->ev = event_new_derived(realm, event_proto(realm), type, /*bubbles*/ true, /*cancelable*/ false,
                                              /*composed*/ false, /*trusted*/ true);
                    JS_FreeValue(realm, type);
                    CHECK(!JS_IsException(s->ev), "focus: OOM building a change event");
                }
            }
            if (!JS_IsUndefined(s->ev)) {
                r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), entry, s->ev, JS_UNDEFINED, cb_result,
                                          NULL, out_cb, out_argc);
                cb_result = JS_UNDEFINED;
                if (r != 0) { JS_FreeValue(ctx, entry); return r > 0 ? r : -1; }
                JS_FreeValue(ctx, s->ev);
                s->ev = JS_UNDEFINED;
            }
            JS_FreeValue(ctx, entry);
            STEP_GOTO(hdr->stage, FOC_BLUR, &s->fphase, &s->ua_phase, NULL);
            continue;
        }

        case FOC_BLUR:
        case FOC_FOCUSOUT: {
            /* Steps 2.2 to 2.4, then `focusout`. One entry a pass. */
            bool blur = hdr->stage == FOC_BLUR;
            JSValueConst tgt;
            JSValue entry = chain_value(ctx, s->old_chain, s->i);
            int kind = chain_kind(ctx, s->old_chain, s->i);

            /* Once per entry, before its event. */
            if (blur && kind == FA_DOCUMENT && s->fphase == 0 && JS_IsUndefined(s->ev))
                focus_entered_note(entry, false);
            tgt = chain_event_target(kind, entry);
            if (!JS_IsObject(tgt)) {
                JS_FreeValue(ctx, entry);
                if (blur) { STEP_GOTO(hdr->stage, FOC_FOCUSOUT, &s->fphase, &s->ua_phase, NULL); continue; }
                s->i++;
                STEP_GOTO(hdr->stage, FOC_CHANGE, &s->fphase, &s->ua_phase, NULL);
                return JS_STEP_YIELD;   /* one entry a step */
            }
            if (JS_IsUndefined(s->ev)) {
                JSValue related = chain_related(ctx, s->new_chain, s->new_n,
                                                kind == FA_ELEMENT && s->i + 1 == s->old_n);
                s->ev = fire_a_focus_event_new(kind, entry, blur ? "blur" : "focusout", !blur, related);
                JS_FreeValue(ctx, related);
                if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; JS_FreeValue(ctx, entry); return -1; }
            }
            r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), tgt, s->ev, JS_UNDEFINED, cb_result,
                                      NULL, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            JS_FreeValue(ctx, entry);
            if (r > 0) return r;
            if (r < 0) return -1;
            JS_FreeValue(ctx, s->ev);
            s->ev = JS_UNDEFINED;
            s->fphase = 0;
            if (blur) { STEP_GOTO(hdr->stage, FOC_FOCUSOUT, &s->fphase, &s->ua_phase, NULL); continue; }
            s->i++;
            STEP_GOTO(hdr->stage, FOC_CHANGE, &s->fphase, &s->ua_phase, NULL);
            continue;
        }

        case FOC_FOCUS:
        case FOC_FOCUSIN: {
            /* Steps 4.1 to 4.4, from the last entry to the first, then `focusin`. */
            bool focus = hdr->stage == FOC_FOCUS;
            uint32_t at;
            JSValueConst tgt;
            JSValue entry;
            int kind;

            if (s->j >= s->new_n) {   /* the focus update steps are done */
                if (!s->scroll) return 0;
                STEP_GOTO(hdr->stage, FOC_SCROLL, &s->fphase, &s->ua_phase, NULL);
                continue;
            }
            at = s->new_n - 1 - s->j;
            entry = chain_value(ctx, s->new_chain, at);
            kind = chain_kind(ctx, s->new_chain, at);
            /* Once per entry, before its event. A resume from a `focus` listener comes back here, and a second
               designation would undo what the listener focused. */
            if (focus && s->fphase == 0 && JS_IsUndefined(s->ev) &&
                (kind == FA_ELEMENT || kind == FA_VIEWPORT)) {                          /* step 4.1 */
                lxb_dom_node_t *n = node_of(entry);
                lxb_dom_node_t *doc = kind == FA_VIEWPORT
                                          ? n : (n && n->owner_document
                                                     ? lxb_dom_interface_node(n->owner_document) : NULL);
                JSContext *realm = document_active_realm_of(doc);

                DCHECK(realm != NULL, "§6.6.4 step 4.1.2 designates the focused area of a document that is no "
                                      "realm's active document");
                if (realm) {
                    /* Step 4.1.1.

                       Named residual. Not covered: step 4.1's second condition, that the entry is not the
                       focused area already. Next diff builds: that test over focused_area_of. Absence shows as:
                       an intercepted navigation that leaves the focus alone after a script focused what a
                       frame's document already had focused. */
                    navigation_set_focus_changed(realm, true);
                    focused_area_designate(realm, kind == FA_VIEWPORT ? JS_NULL : entry, s->visible);
                    if (kind == FA_ELEMENT) display_lock_reveal(n);
                    if (kind == FA_ELEMENT && (html_form_is_textarea(n) || text_control_selection_has_cursor(n)))
                        selection_change_enter_control(realm, n);
                    else if (kind == FA_ELEMENT && html_element_is_editing_host(lxb_dom_interface_element(n)))
                        selection_enter_editing_host(realm, n);
                }
            }
            /* Where the chain left this agent, this entry stands for the container's designation in the parent,
               which another instance holds. */
            if (focus && kind == FA_DOCUMENT && s->fphase == 0 && JS_IsUndefined(s->ev))
                focus_entered_note(entry, true);
            tgt = chain_event_target(kind, entry);
            if (!JS_IsObject(tgt)) {
                JS_FreeValue(ctx, entry);
                if (focus) { STEP_GOTO(hdr->stage, FOC_FOCUSIN, &s->fphase, &s->ua_phase, NULL); continue; }
                s->j++;
                STEP_GOTO(hdr->stage, FOC_FOCUS, &s->fphase, &s->ua_phase, NULL);
                return JS_STEP_YIELD;   /* one entry a step */
            }
            if (JS_IsUndefined(s->ev)) {
                JSValue related = chain_related(ctx, s->old_chain, s->old_n,
                                                kind == FA_ELEMENT && at + 1 == s->new_n);
                s->ev = fire_a_focus_event_new(kind, entry, focus ? "focus" : "focusin", !focus, related);
                JS_FreeValue(ctx, related);
                if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; JS_FreeValue(ctx, entry); return -1; }
            }
            r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), tgt, s->ev, JS_UNDEFINED, cb_result,
                                      NULL, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            JS_FreeValue(ctx, entry);
            if (r > 0) return r;
            if (r < 0) return -1;
            JS_FreeValue(ctx, s->ev);
            s->ev = JS_UNDEFINED;
            s->fphase = 0;
            if (focus) { STEP_GOTO(hdr->stage, FOC_FOCUSIN, &s->fphase, &s->ua_phase, NULL); continue; }
            s->j++;
            STEP_GOTO(hdr->stage, FOC_FOCUS, &s->fphase, &s->ua_phase, NULL);
            continue;
        }

        case FOC_SCROLL: {
            /* The target is the element focus() was called on, not the area the focusing steps settled on. One
               with no box is not scrolled to. */
            lxb_dom_node_t *n = node_of(hdr->this_val);
            LayoutJobDrive d;
            bool matched, has_box = false;

            DCHECK(magic == FOCUS_EL_FOCUS && s->fphase == 0 && JS_IsUndefined(s->ev),
                   "focus(options) step 4 was reached from an entry point that is not focus(), or with a focus "
                   "event still in flight");
            if (s->job == NULL) s->job = layout_job_take();
            /* The arm a fork delivered is recorded before the drive runs again. */
            r = layout_job_fork(ctx, hdr, s->job);
            if (r) return r;
            rest_unit_begin(REST_UNIT_LAYOUT_WORK);
            layout_job_enter(s->job);
            matched = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(n);
            layout_job_drive_end(&d);
            rest_unit_end();
            if (matched) has_box = element_view_has_box(n);
            if (has_box)
                element_scrolling_into_view_begin(&s->walk, lxb_dom_interface_element(n), SCROLL_LOGICAL_CENTER,
                                                  SCROLL_LOGICAL_CENTER, NULL);
            layout_job_leave(s->job);
            if (layout_job_declined(s->job)) {
                r = layout_job_fork(ctx, hdr, s->job);
                return r ? r : JS_STEP_YIELD;
            }
            if (!matched) {
                layout_job_rested(s->job);
                return JS_STEP_YIELD;
            }
            if (!has_box) return 0;
            STEP_GOTO(hdr->stage, FOC_SCROLL_BOX, &s->fphase, &s->ua_phase, NULL);
            continue;
        }

        case FOC_SCROLL_BOX: {
            bool more;

            r = layout_job_fork(ctx, hdr, s->job);
            if (r) return r;
            layout_job_enter(s->job);
            more = element_scrolling_into_view_next(&s->walk, "auto");
            layout_job_leave(s->job);
            if (layout_job_declined(s->job)) {
                r = layout_job_fork(ctx, hdr, s->job);
                return r ? r : JS_STEP_YIELD;
            }
            if (more) {
                layout_job_rested(s->job);
                return JS_STEP_YIELD;
            }
            return 0;
        }

        default:
            DFAIL("the focus machine resumed into a stage HTML §6.6.4 does not have");
            return 0;
        }
    }
}

static const IdlStepDecl EL_FOCUS_STEP = {
    focus_step, sizeof(FocusState), focus_state_visit, NULL,
    "HTML §6.6.6 HTMLOrSVGOrMathMLElement.focus(options), over §6.6.4's focusing and focus update steps",
    FOCUS_STEPS
};
static const IdlStepDecl EL_BLUR_STEP = {
    focus_step, sizeof(FocusState), focus_state_visit, NULL,
    "HTML §6.6.6 HTMLOrSVGOrMathMLElement.blur(), over §6.6.4's unfocusing steps",
    FOCUS_STEPS
};
static const IdlStepDecl WIN_FOCUS_STEP = {
    focus_step, sizeof(FocusState), focus_state_visit, NULL,
    "HTML §6.6.6 Window.focus(), over §6.6.4's focusing and focus update steps",
    FOCUS_STEPS
};
static const IdlStepDecl VIEWPORT_STEP = {
    focus_step, sizeof(FocusState), focus_state_visit, NULL,
    "HTML §8.1.7.3 update the rendering step 17, over §6.6.4's focusing and focus update steps",
    FOCUS_STEPS
};
static const IdlStepDecl AUTOFOCUS_STEP = {
    focus_step, sizeof(FocusState), focus_state_visit, NULL,
    "HTML §6.6.7 flush autofocus candidates step 5.11.3, over §6.6.4's focusing and focus update steps",
    FOCUS_STEPS
};

/* ---- the entries for other algorithms ---- */

/* A function minted in the Document's own realm, since the machine reads the viewport, the chains and the
   events' globals from its own ctx. Owned. */
static JSValue focus_door_new(JSContext *ctx, const char *name, int stepid)
{
    JSValue fn;

    DCHECK(stepid >= 0,
           "a C caller reached §6.6.4's focusing steps before focus_init declared them — an internal door is "
           "the only way one reaches them, and there is one focus machine");
    fn = idl_step_function(ctx, name, stepid);
    CHECK(!JS_IsException(fn), "focus: an internal door into §6.6.4's focusing steps could not be allocated");
    return fn;
}

/* ---- §8.1.7.3 step 17's focus fixup ---- */

/* The step's condition; see focus.h. */
bool focus_focused_area_is_focusable(JSContext *ctx)
{
    JSValue area;
    int kind;
    bool ok;

    DCHECK(g_ready, "§8.1.7.3 step 17 asked its condition before focus_init declared §6.6's members");
    DCHECK(css_cascade_record_is_held(),
           "§8.1.7.3 step 17 asked its condition with no layout job entered — update the rendering's machine "
           "enters one, so the focused element's box test reads that job's cascade record");
    area = focused_area_of(ctx, &kind);
    DCHECK(kind == FA_ELEMENT || kind == FA_VIEWPORT,
           "§8.1.7.3 step 17 read a focused area that is neither an element nor a viewport — those are the two "
           "§6.6.2 designations this engine models, and the record holds nothing else");
    /* The viewport is always a focusable area. */
    ok = kind != FA_ELEMENT || el_is_focusable_area(ctx, area);
    JS_FreeValue(ctx, area);
    return ok;
}

/* The step's action; see focus.h. */
int focus_viewport_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValue in,
                       JSValue **out_cb, int *out_argc)
{
    JSValue out = JS_UNDEFINED;
    int r;

    /* Asked on both legs, since each uses the buffer. */
    DCHECK(cb_cap >= FOCUS_VIEWPORT_CB_SLOTS,
           "§8.1.7.3 step 17's focusing-steps request was handed a buffer narrower than step_call_run's "
           "[this, func] shape");
    if (*phase == 0) {
        JSValue fn = focus_door_new(ctx, "focusingStepsForViewport", g_id_viewport);

        /* step_call_run keeps its own reference to the callee. */
        r = step_call_run(ctx, phase, cb, cb_cap, fn, JS_UNDEFINED, 0, NULL, in, &out, out_cb, out_argc);
        JS_FreeValue(ctx, fn);
        DCHECK(r == JS_STEP_CALL, "§8.1.7.3 step 17's focusing-steps request answered without parking");
        return r;
    }
    r = step_call_run(ctx, phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 0, NULL, in, &out, out_cb, out_argc);
    DCHECK(r == 0, "§6.6.4's focusing steps resumed into something other than their answer");
    DCHECK(JS_IsUndefined(out),
           "§6.6.4's focusing steps answered with a value — the algorithm has no result, so a value here is a "
           "member's return leaking through the door");
    JS_FreeValue(ctx, out);
    return 0;
}

/* ---- what §6.6.7 "The autofocus attribute" and the dialog and popover algorithms ask ---- */

bool focus_focused_area_is_viewport(JSContext *ctx)
{
    JSValue area;
    int kind;

    DCHECK(g_ready, "§6.6.7 asked for a focused area before focus_init declared §6.6's members");
    area = focused_area_of(ctx, &kind);
    JS_FreeValue(ctx, area);
    DCHECK(kind == FA_ELEMENT || kind == FA_VIEWPORT,
           "§6.6.7 read a focused area that is neither an element nor a viewport — those are the two §6.6.2 "
           "designations this engine models, and the record holds nothing else");
    return kind == FA_VIEWPORT;
}

JSValue focus_focused_area_dom_anchor(JSContext *ctx)
{
    JSValue area;
    int kind;

    DCHECK(g_ready, "a §6.6.2 focused area was asked for before focus_init declared §6.6's members");
    area = focused_area_of(ctx, &kind);
    DCHECK(kind == FA_ELEMENT || kind == FA_VIEWPORT,
           "a §6.6.2 focused area was read as something that is neither an element nor a viewport — those are "
           "the two designations this engine models, and the record holds nothing else");
    return area;
}

JSValue focus_focused_element(JSContext *ctx)
{
    JSValue area;
    int kind;

    DCHECK(g_ready, "§6.6.2's FOCUSED element was asked for before focus_init declared §6.6's members");
    currently_focused_area(ctx, &kind, &area);
    if (kind != FA_ELEMENT) {
        JS_FreeValue(ctx, area);
        return JS_NULL;
    }
    return area;
}

JSValue focus_key_event_target(JSContext *ctx)
{
    JSValue area;
    lxb_dom_node_t *doc, *el;
    int kind;

    DCHECK(g_ready, "a key event's target was asked for before focus_init declared §6.6");
    currently_focused_area(ctx, &kind, &area);
    if (kind == FA_ELEMENT) return area;
    if (kind == FA_NONE) return JS_NULL;
    doc = node_of(area);
    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "a focused viewport answered with a DOM anchor that is not its Document");
    el = document_body_of(doc);
    if (!el) el = document_document_element_of(doc);
    JS_FreeValue(ctx, area);
    return el ? node_wrap(document_active_realm_of(doc), el) : JS_NULL;
}

/* ---- §6.6.5 "Sequential focus navigation" ---- */

/* The order is the Document's flattened tabindex-ordered focus navigation scope (§6.6.2), derived from the tree
   at each request.

   Named residual. Not covered: a popover's trigger as a focus navigation scope owner, which popover.c records;
   the sequential focus navigation starting point, which neither a click nor a fragment navigation sets; a frame
   another instance holds, which is searched as if it held no candidate; and the move to the user agent's own
   controls when there is no candidate. Next diff builds: the starting point, set by the person's click and by
   navigating to a fragment. Absence shows as: Tab after a click on plain text starting from the focused element
   rather than from the click. */

typedef struct { lxb_dom_node_t **v; size_t n, cap; } SfnList;

static void sfn_push(SfnList *l, lxb_dom_node_t *n)
{
    if (l->n == l->cap) {
        size_t cap = l->cap ? 2 * l->cap : 16;
        lxb_dom_node_t **grown = realloc(l->v, cap * sizeof *grown);

        CHECK(grown != NULL, "focus: OOM building HTML §6.6.5's sequential focus navigation order");
        l->v = grown;
        l->cap = cap;
    }
    l->v[l->n++] = n;
}

/* Whether the node is a focus navigation scope owner. */
static bool sfn_is_scope_owner(JSContext *ctx, lxb_dom_node_t *n)
{
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) return true;
    return n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
           (slot_is(n) || shadow_root_of_element(ctx, lxb_dom_interface_element(n)) != NULL);
}

/* The next element in tree order that is not below a shadow host in the light tree: those belong to the slots
   they are assigned to. */
static lxb_dom_node_t *sfn_next(JSContext *ctx, lxb_dom_node_t *n, lxb_dom_node_t *root)
{
    if (n->first_child && (n->type != LXB_DOM_NODE_TYPE_ELEMENT ||
                           shadow_root_of_element(ctx, lxb_dom_interface_element(n)) == NULL))
        return n->first_child;
    for (; n != root; n = n->parent) {
        if (n->next) return n->next;
    }
    return NULL;
}

/* The focus navigation scope of `owner` in tree order: below the document element, in the host's shadow tree,
   or the nodes assigned to the slot with what is below them. */
static void sfn_scope(JSContext *ctx, lxb_dom_node_t *owner, SfnList *out)
{
    lxb_dom_node_t *roots[1], *root, *n;
    size_t i, nroots;

    if (owner->type == LXB_DOM_NODE_TYPE_DOCUMENT) {
        roots[0] = document_document_element_of(owner);
        nroots = roots[0] ? 1 : 0;
    } else if (slot_is(owner)) {
        nroots = slot_assigned_count(ctx, owner);
        for (i = 0; i < nroots; i++) {
            root = slot_assigned_at(ctx, owner, i);
            if (root->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
            for (n = root; n; n = sfn_next(ctx, n, root))
                if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) sfn_push(out, n);
        }
        return;
    } else {
        roots[0] = shadow_root_of_element(ctx, lxb_dom_interface_element(owner));
        nroots = 1;
    }
    for (i = 0; i < nroots; i++) {
        root = roots[i];
        for (n = sfn_next(ctx, root, root); n; n = sfn_next(ctx, n, root))
            if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) sfn_push(out, n);
    }
}

/* The tabindex-ordered focus navigation scope of `owner`: positive tabindex values first, by value, then the
   rest, each in tree order. */
static void sfn_tabindex_ordered(JSContext *ctx, lxb_dom_node_t *owner, SfnList *out)
{
    SfnList scope = { 0 };
    size_t i, j, first_rest;

    sfn_scope(ctx, owner, &scope);
    for (i = 0; i < scope.n; i++) {
        lxb_dom_node_t *n = scope.v[i];
        JSValue wrap;
        long long ti;
        bool has = tabindex_value(n, &ti), keep;

        if (has && ti < 0) continue;
        keep = sfn_is_scope_owner(ctx, n);
        if (!keep) {
            wrap = node_wrap(ctx, n);
            keep = el_is_focusable_area(ctx, wrap);
            JS_FreeValue(ctx, wrap);
        }
        if (keep) sfn_push(out, n);
    }
    free(scope.v);
    /* A stable insertion sort, which keeps tree order among equal values. */
    first_rest = 0;
    for (i = 0; i < out->n; i++) {
        long long ti;
        lxb_dom_node_t *n = out->v[i];

        if (!tabindex_value(n, &ti) || ti <= 0) continue;
        for (j = i; j > first_rest; j--) {
            long long tj;

            if (tabindex_value(out->v[j - 1], &tj) && tj > 0 && tj <= ti) break;
            out->v[j] = out->v[j - 1];
        }
        out->v[j] = n;
        first_rest++;
    }
}

/* The flattened scope of the Document `doc`. Each owner is followed by its own flattened scope, and is itself
   in the list when it is a focusable area. The recursion is a stack of levels, since its depth is the page's. */
typedef struct { SfnList items; size_t at; } SfnLevel;

static SfnLevel *sfn_enter(JSContext *ctx, SfnLevel *stack, size_t *depth, size_t *cap, lxb_dom_node_t *owner)
{
    if (*depth == *cap) {
        *cap = *cap ? 2 * *cap : 4;
        stack = realloc(stack, *cap * sizeof *stack);
        CHECK(stack != NULL, "focus: OOM flattening HTML §6.6.2's focus navigation scopes");
    }
    stack[*depth] = (SfnLevel){ { 0 }, 0 };
    sfn_tabindex_ordered(ctx, owner, &stack[*depth].items);
    (*depth)++;
    return stack;
}

static void sfn_flattened(JSContext *ctx, lxb_dom_node_t *doc, SfnList *out)
{
    size_t depth = 0, cap = 0;
    SfnLevel *stack = sfn_enter(ctx, NULL, &depth, &cap, doc);

    while (depth) {
        SfnLevel *l = &stack[depth - 1];
        lxb_dom_node_t *item;
        JSValue wrap;

        if (l->at == l->items.n) {
            free(l->items.v);
            depth--;
            continue;
        }
        item = l->items.v[l->at++];
        if (!sfn_is_scope_owner(ctx, item)) {
            sfn_push(out, item);
            continue;
        }
        wrap = node_wrap(ctx, item);
        if (el_is_focusable_area(ctx, wrap)) sfn_push(out, item);
        JS_FreeValue(ctx, wrap);
        stack = sfn_enter(ctx, stack, &depth, &cap, item);
    }
    free(stack);
}

/* Suitable: not inert, and sequentially focusable. */
static bool sfn_suitable(JSContext *ctx, lxb_dom_node_t *n)
{
    JSValue wrap;
    bool ok;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    wrap = node_wrap(ctx, n);
    ok = el_is_sequentially_focusable(ctx, wrap);
    JS_FreeValue(ctx, wrap);
    return ok;
}

/* The sequential navigation search algorithm in `realm`'s active document. `start` is the starting point's DOM
   anchor, or NULL when it is the navigable. Its step 2, a candidate that is a navigable container, is the
   caller's. */
static lxb_dom_node_t *sfn_search(JSContext *realm, lxb_dom_node_t *start, bool forward)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(document_associated(realm)), *found = NULL, *n;
    SfnList order = { 0 };
    size_t i, at = SIZE_MAX;

    sfn_flattened(realm, doc, &order);
    for (i = 0; start && i < order.n; i++)
        if (order.v[i] == start) at = i;
    if (!start || at != SIZE_MAX) {
        /* The navigable's row, and the sequential selection mechanism. */
        size_t from = !start ? 0 : at + 1;

        if (forward) {
            for (i = from; i < order.n && !found; i++)
                if (sfn_suitable(realm, order.v[i])) found = order.v[i];
        } else {
            for (i = !start ? order.n : at; i > 0 && !found; i--)
                if (sfn_suitable(realm, order.v[i - 1])) found = order.v[i - 1];
        }
        free(order.v);
        return found;
    }
    free(order.v);
    /* The DOM selection mechanism. */
    if (forward) {
        for (n = shadow_root_next_in_shadow_including(realm, start, doc); n;
             n = shadow_root_next_in_shadow_including(realm, n, doc))
            if (sfn_suitable(realm, n)) return n;
        return NULL;
    }
    for (n = doc; n && n != start; n = shadow_root_next_in_shadow_including(realm, n, doc))
        if (sfn_suitable(realm, n)) found = n;
    return found;
}

/* The containers the search is inside: those the focused area is nested through, then those a candidate led
   into. A search that finds nothing goes on past the innermost one in its parent's document. */
typedef struct { JSContext *realm; lxb_dom_node_t *container; } SfnUp;

static SfnUp *sfn_up(SfnUp *up, size_t *n, JSContext *realm, lxb_dom_node_t *container)
{
    up = realloc(up, (*n + 1) * sizeof *up);
    CHECK(up != NULL, "focus: OOM recording a navigable container of HTML §6.6.5's search");
    up[*n] = (SfnUp){ realm, container };
    (*n)++;
    return up;
}

JSValue focus_sequential_navigation(JSContext *ctx, bool forward, JSContext **prealm)
{
    SfnUp *up = NULL;
    size_t depth = 0;
    JSContext *realm = top_traversable_realm(ctx), *inner;
    lxb_dom_node_t *start, *candidate;
    int kind;
    JSValue area;

    DCHECK(g_ready, "HTML §6.6.5's sequential focus navigation ran before focus_init declared §6.6");
    DCHECK(realm != NULL, "the person's sequential focus navigation reached a document whose top-level "
                          "traversable another instance holds — the person's keys go to the top-level document");
    /* Step 1. */
    for (;;) {
        area = focused_area_of(realm, &kind);
        inner = kind == FA_ELEMENT ? content_navigable_realm(realm, area) : NULL;
        if (!inner) break;
        up = sfn_up(up, &depth, realm, node_of(area));
        JS_FreeValue(realm, area);
        realm = inner;
    }
    /* The viewport is in no order, so the search starts from the top of the tree. */
    start = kind == FA_ELEMENT ? node_of(area) : lxb_dom_interface_node(document_associated(realm));
    JS_FreeValue(realm, area);
    for (;;) {
        JSValue wrap;

        candidate = sfn_search(realm, start, forward);
        if (candidate) {
            wrap = node_wrap(realm, candidate);
            inner = content_navigable_realm(realm, wrap);
            if (!inner) {
                free(up);
                *prealm = realm;
                return wrap;
            }
            JS_FreeValue(realm, wrap);
            up = sfn_up(up, &depth, realm, candidate);
            realm = inner;
            start = NULL;
            continue;
        }
        if (depth == 0) break;
        depth--;
        realm = up[depth].realm;
        start = up[depth].container;
    }
    free(up);
    *prealm = NULL;
    return JS_NULL;
}

/* The elements that have the focus are the focused element and, out of each shadow tree it is in, that tree's host. */
bool focus_element_has_the_focus(JSContext *ctx, const lxb_dom_node_t *el)
{
    JSValue f;
    lxb_dom_node_t *n, *root;
    bool has = false;

    DCHECK(g_ready, "§4.16.3's :focus was asked before focus_init declared §6.6's members");
    DCHECK(el != NULL && el->type == LXB_DOM_NODE_TYPE_ELEMENT, "§4.16.3's :focus was asked of a non-element");
    if (el->ns == LXB_NS_HTML && (el->local_name == LXB_TAG_IFRAME || el->local_name == LXB_TAG_FRAME ||
                                  el->local_name == LXB_TAG_OBJECT || el->local_name == LXB_TAG_EMBED))
        return false;   /* §7.3.1.3's navigable containers */
    f = focus_focused_element(ctx);
    for (n = node_of(f); n != NULL && !has; ) {
        has = n == el;
        root = node_root(n);
        n = shadow_root_is(root) ? lxb_dom_interface_node(shadow_root_host(root)) : NULL;
    }
    JS_FreeValue(ctx, f);
    return has;
}

/* Steps 5.9 and 5.10 of §6.6.7's flush autofocus candidates; see focus.h. */
bool focus_focusable_area_exists(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    JSValue v;
    int k;

    DCHECK(g_ready, "§6.6.7 asked for a focusable area before focus_init declared §6.6's members");
    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "§6.6.7 step 5.9 was given a candidate that is not an element — the autofocus candidates list holds "
           "elements the insertion steps appended and nothing else");
    DCHECK(css_cascade_record_is_held(),
           "§6.6.7 steps 5.9-5.10 were asked with no layout job entered — the autofocus flush's machine enters "
           "one, so each candidate's box test reads that job's cascade record");
    if (el_is_focusable_area(ctx, el)) return true;
    get_focusable_area(ctx, FA_ELEMENT, el, &k, &v);
    JS_FreeValue(ctx, v);
    return k != FA_NONE;
}

/* See focus.h. The argument count is passed on both legs, since the resume releases that many slots. */
int focus_element_run(JSContext *ctx, JSValueConst el, uint8_t *phase, JSValue *cb, int cb_cap, JSValue in,
                      JSValue **out_cb, int *out_argc)
{
    JSValue out = JS_UNDEFINED;
    int r;

    /* Asked on both legs, since each uses the buffer. */
    DCHECK(cb_cap >= FOCUS_ELEMENT_CB_SLOTS,
           "§6.6.7 step 5.11.3's focusing-steps request was handed a buffer narrower than step_call_run's "
           "[this, func, target] shape");
    if (*phase == 0) {
        JSValue fn = focus_door_new(ctx, "focusingStepsForTarget", g_id_autofocus);
        JSValueConst argv[1];

        DCHECK(node_of(el) != NULL, "§6.6.7 step 5.11.3 was handed a focus target that is not a node");
        argv[0] = el;
        /* step_call_run keeps its own references to the callee and the argument. */
        r = step_call_run(ctx, phase, cb, cb_cap, fn, JS_UNDEFINED, 1, argv, in, &out, out_cb, out_argc);
        JS_FreeValue(ctx, fn);
        DCHECK(r == JS_STEP_CALL, "§6.6.7 step 5.11.3's focusing-steps request answered without parking");
        return r;
    }
    r = step_call_run(ctx, phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 1, NULL, in, &out, out_cb, out_argc);
    DCHECK(r == 0, "§6.6.4's focusing steps resumed into something other than their answer");
    DCHECK(JS_IsUndefined(out),
           "§6.6.4's focusing steps answered with a value — the algorithm has no result, so a value here is a "
           "member's return leaking through the door");
    JS_FreeValue(ctx, out);
    return 0;
}

/* ---- §6.6.3 "The tabindex attribute": the tabIndex member ---- */

/* `[ReflectSetter]`: only the setter reflects. MathMLElement is not built (platform_names.h), so the default
   has no MathML `a`. */

/* The getter's last step. Its list has no conditions: an `a` needs no `href`, and an `input` may be hidden. */
static bool el_tabindex_default_is_zero(const lxb_dom_node_t *n)
{
    static const char *const ZERO[] = { "a", "area", "button", "frame", "iframe", "input", "object",
                                        "select", "textarea" };
    size_t i;

    DCHECK(html_or_svg_or_mathml_element_node_is(n),
           "§6.6.3's tabIndex default was asked of an element no prototype carrying the member belongs to");
    if (n->ns == LXB_NS_SVG) return el_is(n, "a");
    for (i = 0; i < sizeof ZERO / sizeof ZERO[0]; i++)
        if (el_is(n, ZERO[i])) return true;
    return html_summary_is_for_parent_details(n);
}

/* The getter. A value out of the long range goes to the default, so this parses rather than asking tabindex_value. */
static JSValue js_tab_index_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    const lxb_char_t *v;
    size_t len = 0;
    HtmlInteger parsed;

    (void)magic;
    /* The receiver is the page's, since an accessor can be called on anything. */
    if (!html_or_svg_or_mathml_element_is(this_val))
        return JS_ThrowTypeError(ctx, "tabIndex was reached on something that is not an HTML or SVG element");
    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "html_or_svg_or_mathml_element_is admitted a value with no element node behind it");
    v = el_attr(n, "tabindex", &len);                                                    /* steps 1-2 */
    if (v && html_parse_integer((const char *)v, len, &parsed) && !parsed.overflow &&
        parsed.value >= INT32_MIN && parsed.value <= INT32_MAX)
        return JS_NewInt32(ctx, (int32_t)parsed.value);                                  /* step 2.2 */
    return JS_NewInt32(ctx, el_tabindex_default_is_zero(n) ? 0 : -1);                     /* step 3 */
}

/* The shortest valid integer string of the value. Negative values are accepted. */
static JSValue js_tab_index_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    char buf[16];
    int32_t v = 0;
    int wrote;

    (void)magic;
    if (!html_or_svg_or_mathml_element_is(this_val))
        return JS_ThrowTypeError(ctx, "tabIndex was set on something that is not an HTML or SVG element");
    DCHECK(JS_IsNumber(val),
           "§6.6.3's tabIndex setter was handed something that is not a number — it is declared IDL_LONG, so "
           "Web IDL's `long` conversion produced one before this body was entered");
    JS_ToInt32(ctx, &v, val);
    wrote = snprintf(buf, sizeof buf, "%d", (int)v);
    DCHECK(wrote > 0 && (size_t)wrote < sizeof buf,
           "§6.6.3's tabIndex setter could not serialise its `long` — the value is not one the Web IDL `long` "
           "conversion can produce");
    element_attr_set(ctx, this_val, "tabindex", buf);
    return JS_UNDEFINED;
}

/* Window.blur(), whose steps are to do nothing. */
static JSValue js_win_blur(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)ctx; (void)this_val; (void)argv; (void)magic;
    DCHECK(argc == 0,
           "HTML §6.6.6 Focus management APIs declares `undefined blur()` with no arguments and this body was "
           "reached with one — the declaration in focus_init and the IDL have come apart");
    (void)argc;
    return JS_UNDEFINED;
}

/* ---- declaration and install ---- */

void focus_init(JSContext *ctx)
{
    /* In lexicographic order, which is the order the conversion reads them in. `focusVisible` has no default,
       since step 3 asks whether it exists. */
    static const IdlDictMember FOCUS_OPTIONS[] = {
        { "focusVisible",  IDL_BOOLEAN_NO_DEFAULT, false, NULL, 0 },
        { "preventScroll", IDL_BOOLEAN,            false, NULL, 0 },
    };
    static const IdlArgType ONE_DICT[1] = { IDL_DICT };
    /* The element, which passes between two parts of the engine and is converted by nothing. */
    static const IdlArgType ONE_ANY[1] = { IDL_ANY };

    DCHECK(!g_ready, "focus_init ran twice — the members are declared once per agent");
    g_focus_slot = realm_value_declare(ctx, "HTML §6.6.2 focused area of the document");
    g_id_el_focus = idl_method_id_step(ctx, ONE_DICT, 1, FOCUS_OPTIONS,
                                       (int)(sizeof FOCUS_OPTIONS / sizeof FOCUS_OPTIONS[0]),
                                       &EL_FOCUS_STEP, FOCUS_EL_FOCUS);
    idl_optional_from(0);
    g_id_el_blur = idl_method_id_step(ctx, NULL, 0, NULL, 0, &EL_BLUR_STEP, FOCUS_EL_BLUR);
    g_id_win_focus = idl_method_id_step(ctx, NULL, 0, NULL, 0, &WIN_FOCUS_STEP, FOCUS_WIN_FOCUS);
    g_id_win_blur = idl_method_id(ctx, NULL, 0, js_win_blur, 0);
    /* Installed on nothing; focus_door_new mints from them. */
    g_id_viewport = idl_method_id_step(ctx, NULL, 0, NULL, 0, &VIEWPORT_STEP, FOCUS_VIEWPORT);
    g_id_autofocus = idl_method_id_step(ctx, ONE_ANY, 1, NULL, 0, &AUTOFOCUS_STEP, FOCUS_AUTOFOCUS);
    g_id_has_focus = idl_method_id(ctx, NULL, 0, js_has_focus, 0);
    g_id_set_tab_index = idl_setter_id(ctx, IDL_LONG, false, js_tab_index_set, 0);
    /* Under `document`, whose release calls focus_free. */
    agent_state_realm_slot("document", &g_focus_slot,
                           "the per-realm slot HTML §6.6.2 Data model's FOCUSED AREA OF THE DOCUMENT record lives in");
    agent_state_id("document", &g_id_el_focus,
                   "HTML §6.6.6 Focus management APIs' HTMLOrSVGOrMathMLElement `focus(options)` declaration");
    agent_state_id("document", &g_id_el_blur,
                   "HTML §6.6.6 Focus management APIs' HTMLOrSVGOrMathMLElement `blur()` declaration");
    agent_state_id("document", &g_id_win_focus,
                   "HTML §6.6.6 Focus management APIs' `Window.focus()` declaration");
    agent_state_id("document", &g_id_win_blur,
                   "HTML §6.6.6 Focus management APIs' `Window.blur()` declaration");
    agent_state_id("document", &g_id_has_focus,
                   "HTML §6.6.6 Focus management APIs' `Document.hasFocus()` declaration");
    agent_state_id("document", &g_id_set_tab_index,
                   "HTML §6.6.3 The tabindex attribute's `tabIndex` setter declaration");
    agent_state_id("document", &g_id_viewport,
                   "HTML §8.1.7.3 update the rendering step 17's entry into §6.6.4's focusing steps");
    agent_state_id("document", &g_id_autofocus,
                   "HTML §6.6.7 The autofocus attribute step 5.11.3's entry into §6.6.4's focusing steps");
    g_ready = 1;
}

void focus_install_document_members(JSContext *ctx, JSValueConst proto)
{
    JSValue rec;

    DCHECK(g_ready, "§6.6's Document members were installed before focus_init ran");
    /* Built with the realm, so that it is in the baseline every flow forks from. JS_NULL is the viewport. */
    rec = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(rec), "focus: this realm's §6.6.2 focused-area record could not be allocated");
    JS_SetPropertyStr(ctx, rec, "el", JS_NULL);
    JS_SetPropertyStr(ctx, rec, "entered", JS_FALSE);
    JS_SetPropertyStr(ctx, rec, "pointer", JS_FALSE);
    JS_SetPropertyStr(ctx, rec, "indicated", JS_FALSE);
    realm_value_set(ctx, g_focus_slot, rec);

    idl_install_accessor(ctx, proto, "activeElement", js_active_element, 0, -1);
    idl_install_method(ctx, proto, "hasFocus", g_id_has_focus);
}

void focus_install_shadow_root_members(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_ready, "§6.6's ShadowRoot member was installed before focus_init ran");
    idl_install_accessor(ctx, proto, "activeElement", js_active_element, 0, -1);
}

void focus_install_html_members(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_ready, "§6.6's HTMLElement members were installed before focus_init ran");
    idl_install_method(ctx, proto, "focus", g_id_el_focus);
    idl_install_method(ctx, proto, "blur", g_id_el_blur);
    idl_install_accessor(ctx, proto, "tabIndex", js_tab_index_get, 0, g_id_set_tab_index);
}

/* The two Window members, on the global or on the WindowProxy's cross-origin surface, which §7.2.1.3.1 names
   both for. */
void focus_install_window_members(JSContext *ctx, JSValueConst target)
{
    DCHECK(g_ready, "§6.6's Window members were installed before focus_init ran");
    idl_install_method(ctx, target, "focus", g_id_win_focus);
    idl_install_method(ctx, target, "blur", g_id_win_blur);
}

/* What this file declared under `document` is reset by document_agent_free. `g_ready` is this file's own. */
void focus_free(void)
{
    DCHECK(g_ready, "§6.6's focus machinery was released in an agent that never declared it");
    g_ready = 0;
    agent_state_reached("document");
}
