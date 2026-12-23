/* Which user act runs a function as an event listener.
 *
 * The solver drives a function nothing called (solver/engine.c's orphan drive), and a fire verified inside that
 * drive reproduces in a browser only if a person can cause the call. A listener registered on a node for a
 * user-interface event type is such a function: the act is that event on that node. This component answers the
 * act from DOM §2.7's event listener lists as the running flow's world holds them, and answers nothing for a
 * function no list holds or a type no page user causes, so the PoC composition can refuse the fire. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event_target.h"
#include "core/events/listener_act.h"
#include "core/frame/window_proxy.h"
#include "core/html/activation_address.h"
#include "core/html/html_form.h"
#include "core/html/html_iframe.h"
#include "core/html/input_checkedness.h"
#include "core/html/input_value.h"
#include "core/json_buf.h"
#include "core/timing/thread_work.h"
#include "solver/attacker_window.h"
#include "solver/compose.h"
#include "solver/reclaim.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* The user-interface event types a page user causes by acting on a node. A click is stated as itself, because it
   is a person's click at its target, the trusted input events a browser fires (core/input/mouse_event_manager.h),
   which a live verifier performs as the browser's own input; a drop is the person dropping a file (HTML §6.11.5); every other
   listed type is dispatched. */
static const char *const ACT_TYPES[] = {
    "click", "dblclick", "auxclick", "contextmenu", "mousedown", "mouseup", "mouseover", "mouseout",
    "mouseenter", "mouseleave", "pointerdown", "pointerup", "pointerover", "pointerout", "focus", "blur",
    "focusin", "focusout", "input", "change", "keydown", "keyup", "keypress", "submit", "drop", NULL
};

static bool act_type_ok(const char *type)
{
    for (int i = 0; ACT_TYPES[i]; i++) if (!strcmp(ACT_TYPES[i], type)) return true;
    return false;
}

static bool id_is_simple(const char *s, size_t n)
{
    if (n == 0 || !((s[0] >= 'A' && s[0] <= 'Z') || (s[0] >= 'a' && s[0] <= 'z') || s[0] == '_')) return false;
    for (size_t i = 1; i < n; i++)
        if (!((s[i] >= 'A' && s[i] <= 'Z') || (s[i] >= 'a' && s[i] <= 'z') || (s[i] >= '0' && s[i] <= '9') ||
              s[i] == '_' || s[i] == '-'))
            return false;
    return true;
}

static const char *node_id(lxb_dom_node_t *n, size_t *len)
{
    *len = 0;
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) return NULL;
    return (const char *)lxb_dom_element_get_attribute(lxb_dom_interface_element(n), (const lxb_char_t *)"id", 2,
                                                       len);
}

/* `#id` where the element's identifier is a plain name no other element of the document carries. */
static char *locator_by_id(JSContext *ctx, lxb_dom_node_t *el, lxb_dom_node_t *doc)
{
    size_t n = 0, m = 0;
    const char *id = node_id(el, &n);
    int same = 0;
    uint64_t read = 0;
    char *out;

    if (!id || !id_is_simple(id, n)) return NULL;
    for (lxb_dom_node_t *u = doc; u; u = shadow_root_next_in_shadow_including(ctx, u, doc)) {
        const char *o = node_id(u, &m);
        if (o && m == n && !memcmp(o, id, n)) same++;
        read++;
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, read);
    if (same != 1) return NULL;
    out = lexbor_malloc(n + 2);
    CHECK(out, "listener act: OOM spelling an element locator");
    out[0] = '#';
    memcpy(out + 1, id, n);
    out[n + 1] = 0;
    return out;
}

/* `html > body > button:nth-of-type(2)`: each element's local name and its position among same-named siblings,
   from the document element down. NULL for a node outside the document element's tree. */
static char *locator_by_path(lxb_dom_node_t *el)
{
    char *out = NULL;
    size_t len = 0;
    uint64_t read = 0;
    lxb_dom_node_t *u;

    for (u = el; u && u->type == LXB_DOM_NODE_TYPE_ELEMENT; u = u->parent) {
        size_t ln = 0;
        const char *name = (const char *)lxb_dom_element_local_name(lxb_dom_interface_element(u), &ln);
        int k = 1;
        char seg[160];
        int sn;
        char *grown;

        for (lxb_dom_node_t *s = u->prev; s; s = s->prev) {
            size_t sl = 0;
            const char *sname;
            read++;
            if (s->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
            sname = (const char *)lxb_dom_element_local_name(lxb_dom_interface_element(s), &sl);
            if (sl == ln && !memcmp(sname, name, ln)) k++;
        }
        sn = snprintf(seg, sizeof seg, "%.*s:nth-of-type(%d)%s", (int)ln, name, k, len ? " > " : "");
        CHECK(sn > 0 && (size_t)sn < sizeof seg, "listener act: an element's local name is too long to locate");
        grown = lexbor_malloc(len + (size_t)sn + 1);
        CHECK(grown, "listener act: OOM spelling an element locator");
        memcpy(grown, seg, (size_t)sn);
        if (len) memcpy(grown + sn, out, len);
        grown[sn + len] = 0;
        free(out);
        out = grown;
        len += (size_t)sn;
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, read);
    if (u == NULL || u->type != LXB_DOM_NODE_TYPE_DOCUMENT) { free(out); return NULL; }
    return out;
}

static char *target_locator_read(JSContext *ctx, lxb_dom_node_t *n)
{
    lxb_dom_document_t *d = document_associated(ctx);
    char *loc;

    if (d == NULL || n == NULL || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return NULL;
    loc = locator_by_id(ctx, n, lxb_dom_interface_node(d));
    return loc ? loc : locator_by_path(n);
}

/* The function's own `name` data property where it is a non-empty identifier, read without running an
   accessor; NULL otherwise. malloc'd. */
static char *handler_name(JSContext *ctx, JSValueConst fn)
{
    JSPropertyDescriptor d;
    JSAtom a = JS_NewAtom(ctx, "name");
    char *out = NULL;
    int r;

    CHECK(a != JS_ATOM_NULL, "listener act: OOM naming a handler");
    r = JS_GetOwnSlotDesc(ctx, &d, fn, a);
    JS_FreeAtom(ctx, a);
    if (r <= 0) return NULL;
    if (!(d.flags & JS_PROP_GETSET) && JS_IsString(d.value)) {
        size_t n = 0;
        const char *s = JS_ToCStringLen(ctx, &n, d.value);

        CHECK(s != NULL, "listener act: OOM reading a handler's name");
        if (id_is_simple(s, n)) { out = reclaim_strdup(s); CHECK(out, "listener act: OOM copying a handler's name"); }
        JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, d.value);
    JS_FreeValue(ctx, d.getter);
    JS_FreeValue(ctx, d.setter);
    return out;
}

/* The event types that follow a person typing into a text control, in UI Events' order after the value
   changes: `input`, the `keyup` of the last key, and `change` at the commit (HTML §4.10.5.5 Common event
   behaviors). A `keydown` or `keypress` listener runs before the value changes and reads it untyped. */
static bool typing_type(const char *type)
{
    return !strcmp(type, "input") || !strcmp(type, "keyup") || !strcmp(type, "change");
}

char *listener_act_frames(JSContext *ctx)
{
    JSValue cur = JS_DupValue(ctx, document_window_proxy(ctx)), parent;
    char *frames = reclaim_strdup("");

    CHECK(frames != NULL, "listener act: OOM spelling a frame path");
    while (window_proxy_is(parent = window_proxy_parent_navigable(ctx, cur)) && !window_proxy_is_remote(parent)) {
        JSValue container = window_proxy_container(ctx, cur);
        lxb_dom_node_t *held = node_of(container);
        char *loc = held ? listener_act_target_locator(window_proxy_realm(ctx, parent), held) : NULL;
        char *next = composef("\"%s\"%s%s", loc ? loc : "", *frames ? "," : "", frames);

        CHECK(next != NULL, "listener act: OOM spelling a frame path");
        free(loc);
        free(frames);
        frames = next;
        JS_FreeValue(ctx, container);
        JS_FreeValue(ctx, cur);
        cur = parent;
    }
    JS_FreeValue(ctx, parent);
    JS_FreeValue(ctx, cur);
    return frames;
}

/* The place of the navigable `ud` holds among its parent document's children. */
typedef struct { JSValueConst nav; int at; } ChildPlace;
static bool child_place_visit(JSContext *ctx, JSValueConst nav, void *ud)
{
    ChildPlace *p = ud;

    (void)ctx;
    if (JS_VALUE_GET_PTR(nav) == JS_VALUE_GET_PTR(p->nav)) return true;
    p->at++;
    return false;
}

char *listener_act_windows(JSContext *ctx)
{
    JSValue cur = JS_DupValue(ctx, document_window_proxy(ctx)), parent;
    char *out = reclaim_strdup("");

    CHECK(out != NULL, "listener act: OOM spelling a window path");
    while (window_proxy_is(parent = window_proxy_parent_navigable(ctx, cur)) && !window_proxy_is_remote(parent)) {
        ChildPlace p = { cur, 0 };
        char *next;

        iframe_each_child_navigable(window_proxy_realm(ctx, parent), child_place_visit, &p);
        next = composef("%d%s%s", p.at, *out ? "," : "", out);
        CHECK(next != NULL, "listener act: OOM spelling a window path");
        free(out);
        out = next;
        JS_FreeValue(ctx, cur);
        cur = parent;
    }
    JS_FreeValue(ctx, parent);
    JS_FreeValue(ctx, cur);
    return out;
}

/* The `,"frames":[…]` member of an act in this realm's document: nothing for one no local document frames. */
static void act_frames(JsonBuf *b, JSContext *ctx)
{
    char *frames = listener_act_frames(ctx);

    if (*frames) json_buf_printf(b, ",\"frames\":[%s]", frames);
    free(frames);
}

/* An act's envelope, whose `handler` is the listener's name, or an inline handler's text. */
static char *act_json(JSContext *ctx, JSValueConst fn, const char *kind, const char *type, const char *target)
{
    char *name = handler_name(ctx, fn), *out;
    JsonBuf b = { 0 };

    if (!name) name = event_target_handler_text(ctx, fn);
    json_buf_printf(&b, "{\"kind\":\"%s\",\"target\":\"%s\",\"type\":\"%s\"", kind, target, type);
    act_frames(&b, ctx);
    if (name) {
        json_buf_raw(&b, ",\"handler\":");
        json_buf_str(&b, name);
    }
    json_buf_raw(&b, "}");
    free(name);
    out = json_buf_take(&b);
    CHECK(out != NULL, "listener act: OOM spelling an act");
    return out;
}

/* The node of the document whose listener list holds `fn`, in tree order, with the listener's type (malloc'd);
   NULL when no node's list holds it. Charged by the nodes it reads. */
static lxb_dom_node_t *listener_holder(JSContext *ctx, JSValueConst fn, char **type)
{
    lxb_dom_document_t *d = document_associated(ctx);
    lxb_dom_node_t *doc, *u;
    uint64_t read = 0;

    *type = NULL;
    if (!JS_IsFunction(ctx, fn) || d == NULL) return NULL;
    doc = lxb_dom_interface_node(d);
    for (u = doc; u; u = shadow_root_next_in_shadow_including(ctx, u, doc)) {
        JSValueConst w = node_wrap_peek(u);

        read++;
        if (JS_IsObject(w) && (*type = event_target_listener_type_of(ctx, w, fn))) break;
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, read);
    return u;
}

static JSValueConst typed_control_read(JSContext *ctx, JSValueConst fn)
{
    char *type;
    lxb_dom_node_t *u = listener_holder(ctx, fn, &type);
    bool typed = u && typing_type(type) && input_value_user_types(ctx, node_wrap_peek(u));

    free(type);
    return typed ? node_wrap_peek(u) : JS_UNDEFINED;
}

/* The act's `target` locator for node `u`, the document or one of its elements, or NULL where none names it.
   malloc'd. */
static char *node_locator(JSContext *ctx, lxb_dom_node_t *u, lxb_dom_node_t *doc)
{
    char *loc;

    if (u == doc) {
        loc = reclaim_strdup("document");
        CHECK(loc, "listener act: OOM spelling the document's locator");
        return loc;
    }
    return (loc = locator_by_id(ctx, u, doc)) ? loc : locator_by_path(u);
}

/* Whether a person causes a `type` event on node `u` by clicking `u`: a `click`, and the `input` and `change` that
   HTML §4.10.5's input activation behavior fires at a checkbox, or at a radio button that is not checked.

   Named residual. Not covered: an `input` or `change` listener on an ancestor of such a control, and a `toggle`
   listener on a `details`, whose event a click on the control or the summary fires. Next diff builds: the pointer
   element of such a listener, the first control or summary in its holder that a click changes. Absence shows as: a
   delegated `change` listener driven with an unknown event where a click would hand it the control. */
static bool click_causes(JSContext *ctx, lxb_dom_node_t *u, const char *type)
{
    HtmlInputState st;

    if (!strcmp(type, "click")) return true;
    if (strcmp(type, "input") && strcmp(type, "change")) return false;
    st = html_form_input_state(u);
    return (st == INPUT_STATE_CHECKBOX ||
            (st == INPUT_STATE_RADIO && !input_checkedness(lxb_dom_interface_element(u)))) &&
           !html_form_control_is_disabled(ctx, node_wrap_peek(u));
}

/* The act a person causing a `type` event on node `u`, located by `loc`, states for its listener `fn`, or NULL
   where `type` is no act's. malloc'd. */
static char *node_act_at(JSContext *ctx, JSValueConst fn, lxb_dom_node_t *u, const char *loc, const char *type)
{
    const char *kind;

    if (!act_type_ok(type)) return NULL;
    if (click_causes(ctx, u, type)) return act_json(ctx, fn, "click", "click", loc);
    kind = !strcmp(type, "drop") ? "drop"
         : typing_type(type) && input_value_user_types(ctx, node_wrap_peek(u)) ? "input" : "dispatch";
    return act_json(ctx, fn, kind, type, loc);
}

/* node_act_at for `u`, or NULL where no locator names it. malloc'd. */
static char *node_act(JSContext *ctx, JSValueConst fn, lxb_dom_node_t *u, lxb_dom_node_t *doc, const char *type)
{
    char *loc, *act;

    if (!act_type_ok(type) || !(loc = node_locator(ctx, u, doc))) return NULL;
    act = node_act_at(ctx, fn, u, loc, type);
    free(loc);
    return act;
}

/* The key a click's ask is recorded under: the click on the listener holder located by `loc` (the document for
   a Window listener), dispatched at the element listener_act_target answers for that holder, so every click
   listener on that holder shares it. malloc'd. */
static char *click_key(const char *loc)
{
    size_t n = strlen(loc) + 48;
    char *key = lexbor_malloc(n);

    CHECK(key, "listener act: OOM spelling a click's key");
    snprintf(key, n, "{\"kind\":\"click\",\"target\":\"%s\",\"type\":\"click\"}", loc);
    return key;
}

/* The act that runs `fn`, a `type` listener on the Window, or NULL where no page user or attacker causes one.
   malloc'd. */
static char *window_act(JSContext *ctx, JSValueConst fn, const char *type)
{
    char *act = act_type_ok(type) ? act_json(ctx, fn, !strcmp(type, "click") ? "click"
                                                      : !strcmp(type, "drop") ? "drop" : "dispatch", type,
                                            "window") : NULL;

    /* §9.3.3's `message` on the Window is caused by another document's postMessage, so it is an act when
       an attacker document holds this window: as its opener, unless the document's Cross-Origin-Opener-
       Policy severs a cross-origin opener (every value but `unsafe-none`, HTML §7.1.3), or as its parent,
       where the response lets a cross-origin document embed it (attacker_window_routes). Its data and origin
       are the event argument's, which the PoC composition does not solve yet, so solve.c refuses a fire
       verified under one (`firedUnderUnsolvedAct`) and states the act on the parked search. */
    if (!act && !strcmp(type, "message")) {
        char *name = handler_name(ctx, fn);
        bool frame, opener;
        const char *route;

        attacker_window_routes(ctx, &frame, &opener);
        route = opener ? "\"route\":\"opener\""
                : frame ? "\"route\":\"frame\""
                : "\"route\":\"none\",\"routeRefused\":\"Cross-Origin-Opener-Policy and the response's "
                  "framing policy\"";
        JsonBuf b = { 0 };

        json_buf_printf(&b, "{\"kind\":\"message\",\"target\":\"window\",\"type\":\"message\",%s", route);
        act_frames(&b, ctx);
        {
            char *windows = listener_act_windows(ctx);

            if (*windows) json_buf_printf(&b, ",\"windows\":[%s]", windows);
            free(windows);
        }
        if (name) json_buf_printf(&b, ",\"handler\":\"%s\"", name);
        json_buf_raw(&b, "}");
        act = json_buf_take(&b);
        CHECK(act, "listener act: OOM spelling an act");
        free(name);
    }
    return act;
}

static char *act_of_read(JSContext *ctx, JSValueConst fn)
{
    lxb_dom_document_t *d = document_associated(ctx);
    lxb_dom_node_t *doc, *u;
    JSValueConst win;
    char *type, *act;

    if (!JS_IsFunction(ctx, fn) || d == NULL) return NULL;
    doc = lxb_dom_interface_node(d);
    if ((u = listener_holder(ctx, fn, &type))) {
        act = node_act(ctx, fn, u, doc, type);
        free(type);
        return act;
    }
    win = document_window_of(doc);
    if (JS_IsObject(win) && (type = event_target_listener_type_of(ctx, win, fn))) {
        act = window_act(ctx, fn, type);
        free(type);
        return act;
    }
    return NULL;
}

/* The element a person's pointer lands on whose event path (DOM §2.9 Dispatching events) reaches the listener
   holder `u`: `u` itself for an element, the document element for the Document (and so for the Window, whose
   path the Document's ends at), as a hit test of the viewport's blank area answers, and for a shadow root its
   first element in tree order. NULL for a holder no pointer reaches through an element: a Document with no
   document element, a shadow root with none, a node of another type. */
static lxb_dom_node_t *act_pointer_element(lxb_dom_node_t *u)
{
    lxb_dom_node_t *n;

    if (u->type == LXB_DOM_NODE_TYPE_ELEMENT) return u;
    if (u->type == LXB_DOM_NODE_TYPE_DOCUMENT)
        return lxb_dom_interface_node(lxb_dom_document_element(lxb_dom_interface_document(u)));
    if (!shadow_root_is(u)) return NULL;
    for (n = u->first_child; n && n->type != LXB_DOM_NODE_TYPE_ELEMENT; ) {
        if (n->first_child) n = n->first_child;
        else {
            while (n != u && !n->next) n = n->parent;
            n = n == u ? NULL : n->next;
        }
    }
    return n;
}

static JSValue target_read(JSContext *ctx, JSValueConst fn, JSValue *view)
{
    lxb_dom_document_t *d = document_associated(ctx);
    lxb_dom_node_t *u, *el;
    JSValueConst win;
    char *type;

    *view = JS_NULL;
    if (d == NULL || !(u = listener_holder(ctx, fn, &type))) {
        win = d ? document_window_of(lxb_dom_interface_node(d)) : JS_NULL;
        if (!JS_IsObject(win) || !(type = event_target_listener_type_of(ctx, win, fn))) return JS_UNDEFINED;
        u = lxb_dom_interface_node(d);
    }
    free(type);
    if (!(el = act_pointer_element(u))) return JS_UNDEFINED;
    *view = JS_DupValue(ctx, document_window_of(lxb_dom_interface_node(d)));
    return node_wrap(ctx, el);
}

/* A walk of a document's listener registrations in listener_act_of's order (listener_act.h): the realm and its
   document, the node to read next and whether the nodes are done, the functions already met (new references, so
   a walk resting between stints holds what it compares), what it found, and the nodes and listener entries the
   open stint has read, its charged input. */
struct ListenerActWalk {
    JSContext *ctx;
    lxb_dom_node_t *u, *doc;   /* the node being read, NULL for the Window */
    lxb_dom_node_t *next;      /* the node the next stint reads first, NULL once the nodes are read */
    bool nodes_done, done;
    JSValue *seen;
    size_t seen_n, seen_cap;
    uint64_t read;
    bool (*skip)(void *arg, JSValueConst fn, const char *act, const char *key);
    void *arg;
    JSValue fn;
    char *act, *key;
    bool compiles;             /* the walk stops at a handler to compile, rather than passing it */
    char *compile_type;        /* its type, where it stopped at one */
    bool activates;            /* it stopped at an element to click for its activation behaviour */
};

static bool act_walk_visit(void *arg, const char *type, JSValueConst cb)
{
    ListenerActWalk *w = arg;
    char *act, *key;

    w->read++;
    if (w->compiles && event_target_handler_uncompiled(w->ctx, cb)) {
        if (!act_type_ok(type) && (w->u || strcmp(type, "message"))) return false;
        w->compile_type = reclaim_strdup(type);
        CHECK(w->compile_type, "listener act: OOM reading a handler's type");
        return true;
    }
    if (!JS_FunctionHasBody(cb)) return false;
    for (size_t i = 0; i < w->seen_n; i++) if (JS_VALUE_GET_PTR(w->seen[i]) == JS_VALUE_GET_PTR(cb)) return false;
    /* Met first here, so this is the holder and the type listener_act_of answers for it. */
    if (w->seen_n == w->seen_cap) {
        size_t cap = w->seen_cap ? w->seen_cap * 2 : 16;
        JSValue *g = realloc(w->seen, cap * sizeof *g);

        CHECK(g != NULL, "listener act: OOM recording the listeners a walk met");
        w->seen = g;
        w->seen_cap = cap;
    }
    w->seen[w->seen_n++] = JS_DupValue(w->ctx, cb);
    if (w->u) {
        char *loc = act_type_ok(type) ? node_locator(w->ctx, w->u, w->doc) : NULL;

        if (!loc) return false;
        act = node_act_at(w->ctx, cb, w->u, loc, type);
        key = click_causes(w->ctx, w->u, type) ? click_key(loc) : NULL;
        free(loc);
    } else {
        act = window_act(w->ctx, cb, type);
        key = act && !strcmp(type, "click") ? click_key("document") : NULL;
    }
    if (!act) return false;
    if (w->skip(w->arg, cb, act, key)) { free(act); free(key); return false; }
    w->fn = JS_DupValue(w->ctx, cb);
    w->act = act;
    w->key = key;
    return true;
}

ListenerActWalk *listener_act_walk_new(JSContext *ctx, bool compiles)
{
    lxb_dom_document_t *d = document_associated(ctx);
    ListenerActWalk *w;

    if (d == NULL) return NULL;
    w = calloc(1, sizeof *w);
    CHECK(w != NULL, "listener act: OOM opening a walk");
    w->ctx = ctx;
    w->doc = w->next = lxb_dom_interface_node(d);
    w->fn = JS_UNDEFINED;
    w->compiles = compiles;
    return w;
}

JSContext *listener_act_walk_realm(const ListenerActWalk *w) { return w->ctx; }

bool listener_act_walk_done(const ListenerActWalk *w) { return w->done; }

/* A person's click on `u` for its activation behaviour alone, where the attacker writes the address it navigates to. */
static bool act_walk_activation(ListenerActWalk *w, lxb_dom_node_t *u)
{
    char *loc, *act, *key;

    if (!w->compiles || u->type != LXB_DOM_NODE_TYPE_ELEMENT ||
        !activation_address_is_attackers(w->ctx, lxb_dom_interface_element(u)) || !(loc = node_locator(w->ctx, u, w->doc)))
        return false;
    act = click_key(loc);
    key = click_key(loc);
    free(loc);
    if (w->skip(w->arg, JS_UNDEFINED, act, key)) { free(act); free(key); return false; }
    w->fn = node_wrap(w->ctx, u);
    CHECK(!JS_IsException(w->fn), "listener act: OOM wrapping an element to click");
    w->act = act;
    w->key = key;
    w->activates = true;
    return true;
}

static int walk_step_read(ListenerActWalk *w, uint64_t nodes,
                          bool (*skip)(void *arg, JSValueConst fn, const char *act, const char *key), void *arg,
                          JSValue *fn, char **key, char **act)
{
    bool found = false;
    JSValueConst win, target = JS_UNDEFINED;

    DCHECK(w != NULL && !w->done && nodes >= 1 && skip != NULL && fn != NULL && key != NULL && act != NULL,
           "a listener act walk was stepped after its end, for no node, with no skip predicate or nowhere to put "
           "what it finds");
    *fn = JS_UNDEFINED;
    *key = NULL;
    *act = NULL;
    w->skip = skip;
    w->arg = arg;
    w->read = 0;
    for (uint64_t k = 0; k < nodes && w->next && !found; k++) {
        lxb_dom_node_t *u = w->next;
        JSValueConst wrap = node_wrap_peek(u);

        w->next = shadow_root_next_in_shadow_including(w->ctx, u, w->doc);
        w->u = u;
        w->read++;
        if (JS_IsObject(wrap)) found = event_target_listeners_each(w->ctx, target = wrap, act_walk_visit, w);
        if (!found) found = act_walk_activation(w, u);
    }
    if (!found && w->next) {
        thread_work_charge(THREAD_WORK_DOM_WALK, w->read);
        return -1;
    }
    if (!found && !w->nodes_done) {
        w->nodes_done = true;
        win = document_window_of(w->doc);
        w->u = NULL;
        if (JS_IsObject(win)) found = event_target_listeners_each(w->ctx, target = win, act_walk_visit, w);
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, w->read);
    DCHECK(found == (w->act != NULL || w->compile_type != NULL),
           "a listener act walk stopped with no act and no handler to compile, or found one and went on");
    w->done = true;
    if (w->compile_type) {
        *fn = JS_DupValue(w->ctx, target);
        *act = w->compile_type;
        w->compile_type = NULL;
        return LISTENER_ACT_COMPILE;
    }
    *fn = w->fn;
    *key = w->key;
    *act = w->act;
    w->fn = JS_UNDEFINED;
    w->key = w->act = NULL;
    return w->activates ? LISTENER_ACT_ACTIVATE : found;
}

void listener_act_walk_free(ListenerActWalk *w)
{
    if (w == NULL) return;
    for (size_t i = 0; i < w->seen_n; i++) JS_FreeValue(w->ctx, w->seen[i]);
    free(w->seen);
    JS_FreeValue(w->ctx, w->fn);
    free(w->act);
    free(w->key);
    free(w->compile_type);
    free(w);
}

static char *act_next_read(JSContext *ctx, bool (*skip)(void *arg, JSValueConst fn, const char *act, const char *key),
                           void *arg, JSValue *fn, char **key)
{
    ListenerActWalk *w = listener_act_walk_new(ctx, /*compiles*/ false);
    char *act = NULL;

    DCHECK(skip != NULL && fn != NULL && key != NULL,
           "a listener act walk was asked with no skip predicate or nowhere to put what it finds");
    *fn = JS_UNDEFINED;
    *key = NULL;
    if (w == NULL) return NULL;
    while (listener_act_walk_step(w, UINT64_MAX, skip, arg, fn, key, &act) < 0) {}
    listener_act_walk_free(w);
    return act;
}

/* The entries. Each is the tool reading the registrations to state an act, which a browser handed the person's
   act never does, so it runs in an analysis span (core/timing/thread_work.h) and retires nothing on the running
   flow's clock: the scheduler asks it on a member's behalf, and a member the cold tier rebuilt asks it at other
   boundaries than its parked path did. Its walks' charges still offer the host its turn. */
char *listener_act_of(JSContext *ctx, JSValueConst fn)
{
    ThreadWorkAnalysis span;
    char *act;

    thread_work_analysis_begin(&span);
    act = act_of_read(ctx, fn);
    thread_work_analysis_end(&span);
    return act;
}

char *listener_act_next(JSContext *ctx, bool (*skip)(void *arg, JSValueConst fn, const char *act, const char *key),
                        void *arg, JSValue *fn, char **key)
{
    ThreadWorkAnalysis span;
    char *act;

    thread_work_analysis_begin(&span);
    act = act_next_read(ctx, skip, arg, fn, key);
    thread_work_analysis_end(&span);
    return act;
}

JSValueConst listener_act_typed_control(JSContext *ctx, JSValueConst fn)
{
    ThreadWorkAnalysis span;
    JSValueConst control;

    thread_work_analysis_begin(&span);
    control = typed_control_read(ctx, fn);
    thread_work_analysis_end(&span);
    return control;
}

JSValue listener_act_current_target(JSContext *ctx, JSValueConst fn)
{
    ThreadWorkAnalysis span;
    lxb_dom_document_t *d = document_associated(ctx);
    JSValue target = JS_UNDEFINED;
    lxb_dom_node_t *u;
    JSValueConst win;
    char *type;

    thread_work_analysis_begin(&span);
    if ((u = listener_holder(ctx, fn, &type)) != NULL) {
        target = JS_DupValue(ctx, node_wrap_peek(u));
    } else {
        win = d ? document_window_of(lxb_dom_interface_node(d)) : JS_NULL;
        type = JS_IsObject(win) ? event_target_listener_type_of(ctx, win, fn) : NULL;
        if (type) target = JS_DupValue(ctx, window_proxy_script_value(ctx, win));
    }
    thread_work_analysis_end(&span);
    free(type);
    return target;
}

JSValue listener_act_target(JSContext *ctx, JSValueConst fn, JSValue *view)
{
    ThreadWorkAnalysis span;
    JSValue target;

    thread_work_analysis_begin(&span);
    target = target_read(ctx, fn, view);
    thread_work_analysis_end(&span);
    return target;
}

/* One stint, in its own span: a span is never open across the rest between two stints. */
int listener_act_walk_step(ListenerActWalk *w, uint64_t nodes,
                           bool (*skip)(void *arg, JSValueConst fn, const char *act, const char *key), void *arg,
                           JSValue *fn, char **key, char **act)
{
    ThreadWorkAnalysis span;
    int r;

    thread_work_analysis_begin(&span);
    r = walk_step_read(w, nodes, skip, arg, fn, key, act);
    thread_work_analysis_end(&span);
    return r;
}

char *listener_act_target_locator(JSContext *ctx, lxb_dom_node_t *n)
{
    ThreadWorkAnalysis span;
    char *loc;

    thread_work_analysis_begin(&span);
    loc = target_locator_read(ctx, n);
    thread_work_analysis_end(&span);
    return loc;
}

char *listener_act_click(JSContext *ctx, lxb_dom_node_t *n)
{
    char *loc = listener_act_target_locator(ctx, n), *act = loc ? click_key(loc) : NULL;

    free(loc);
    return act;
}
