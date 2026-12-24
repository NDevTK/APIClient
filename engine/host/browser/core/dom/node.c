/* DOM §4.4 "Interface Node" and §4.10 "Interface CharacterData", with the mutation algorithms of §4.2.3 and the
   wrapper of every node.

   A node has one wrapper for as long as it exists, because a page compares nodes and keys maps by them.
   node_wrap is the only place a wrapper is built.

   A wrapper carries no members of its own. Its prototype is this realm's interface prototype object for the
   node's Lexbor type, or for an element the one its namespace's component names.

   A read is a plain Lexbor read. A write goes through solver/dom_cow.h, because the tree is per-flow state. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>   /* <template>'s content fragment */
#include <lexbor/ns/ns.h>

#include "check.h"
#include "quickjs.h"
#include "solver/dom_cow.h"
#include "solver/cow.h"
#include "solver/concolic.h"
#include "core/agent_state.h"
#include "core/dom/mutation_observer.h"
#include "core/dom/mutation_record.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/dom/slot.h"
#include "core/dom/collections.h"
#include "core/dom/range.h"
#include "core/dom/node_remove.h"   /* §4.2.3 remove */
#include "core/dom/node_insert.h"   /* §4.2.3 insert */
#include "core/dom/node_replace.h"  /* §4.2.3 replace and replace all */
#include "core/timing/thread_work.h"
#include "core/dom/node_iterator.h"
#include "core/xml/xml_name.h"   /* §4.13's processing instruction target is an XML Name */
#include "quickjs-step.h"
#include "core/idl_args.h"
#include "core/idl_index_arg.h"   /* §4.10 and §4.11's `unsigned long` arguments */
#include "core/idl_name_chain.h"   /* §4.4's namespace lookups over an unknown */
#include "core/realm.h"
#include "core/dom/document.h"
#include "solver/static_guard.h"
#include "core/dom/element.h"   /* the element half of §4.4's clone a node */
#include "core/dom/document_type.h"
#include "core/dom/node_ns.h"   /* §4.4's namespace walks */
#include "core/dom/attr_list.h"    /* the attribute half of §4.4's clone a node */
#include "core/dom/attr.h"
#include "core/loader/data_block.h"   /* HTML §4.12.1's data block text */
#include "core/dom/name_intern.h"  /* a node's names belong to its document */
#include "core/html/html_image.h"   /* an img's adopting steps */
#include "core/dom/node_heap.h"    /* and its storage to the agent */
#include "core/dom/node_interface.h"
#include "core/dom/text_content.h"
#include "core/dom/names.h"   /* DOM §1.4's valid attribute local name, for §4.13's setAttribute and toggleAttribute */
#include "core/xml/xml_pseudo_attr.h" /* §4.13's update attributes from data */
#include "core/html/custom_elements.h"
#include "core/html/event_handler_attribute.h"
#include "core/html/html_form_named.h"   /* HTML §4.10.3's form wrapper class */
#include "core/html/html_select.h"       /* HTML §4.10.7's select wrapper class */
#include "core/html/html_form.h"
#include "core/html/html_script.h"
#include "core/html/input_checkedness.h"
#include "core/html/input_value.h"
#include "core/css/style_attribute.h"
#include "core/css/style_sheet_list.h"   /* a shadow root that changes document adopts no sheet of the old one */
#include "core/html/nonce_attribute.h"   /* HTML §3.2.6.6's cloning steps for a nonce */
#include "solver/engine.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/frame/window.h"
#include <lexbor/core/base.h>

static const IdlArgType IDL_1NSTR[1] = { IDL_DOMSTRING_NULLABLE };

static JSClassID g_node_class;

/* The class of each Lexbor node type, whose per-context prototype slot holds the realm's interface prototype
   object. A type no component claims has Node's. Class ids and not prototypes, because Web IDL §3.7 gives each
   realm its own prototypes and this table is the agent's. */
static JSClassID g_type_class[LXB_DOM_NODE_TYPE_LAST_ENTRY];
static JSClassID g_chardata_class, g_text_class, g_comment_class, g_cdata_class, g_pi_class;
static int     g_protos_ready;

/* A node's wrapper, held by the node itself: `lxb_dom_node_t.user` points at this record from the wrap until the
   node dies (node_wrap_forget), so `n === n` holds for as long as the node exists and a lookup is one load.
   `realm` is the wrapper's [[Realm]], the realm whose prototype it was created with, and `at` the node's index in
   that realm's RealmWraps list. `obj` is JS_UNDEFINED until the node is wrapped: a record made for its internal
   slots alone has none. `slots` is the node's internal-slot record (node_internal_slots), or JS_UNDEFINED; the
   record owns both references and its realm reports them as edges.
   The field is not captured by the DOM delta, which is what makes the record the same in every world: a node's
   wrapper is born in the realm of the document the node was created in (node_adopt_step wraps before a move
   changes it) and at that realm's generation, so what a flow writes onto it is captured in that flow's delta.
   The `cowwrap` document fails on a wrapper one arm's move chose. */
typedef struct { JSValue obj; JSContext *realm; int at; JSValue slots; } NodeWrap;
STATIC_REGISTRY static int g_wrap_n;   /* how many nodes hold a NodeWrap */

static NodeWrap *node_wrap_rec(const lxb_dom_node_t *n) { return (NodeWrap *)n->user; }

/* The wrappers a realm created, which own the collector edges to them. A reference held by a C table looks like
   a root to the collector, so a child realm whose document was ever wrapped could never be collected. The
   realm's mark hook reports its entries (node_wrap_realm_mark) and its teardown releases them
   (node_wrap_realm_teardown). The creating realm owns an entry because it is the wrapper's [[Realm]] in every
   world, where a node's document differs from flow to flow.

   Named residual. Not covered: a node adopted out of the realm that created its wrapper, when that realm is
   torn down; its next wrapper is a new object with empty internal slots, where a browser keeps the wrapper of a
   node in a live document. Next diff builds: the edge reported from the node's current tree owner, once a
   per-world owner can be one edge. Absence shows as: an expando set on such a node reads as never written. */
typedef struct { JSContext *realm; lxb_dom_node_t **nodes; int n, cap; } RealmWraps;
/* Indexed by realm, for the collector's mark and the realm's teardown. */
STATIC_REGISTRY static RealmWraps *g_rwraps;      /* g_rwrap_cap slots, a power of two; a NULL `realm` is empty */
STATIC_REGISTRY static int         g_rwrap_n, g_rwrap_cap;

/* The agent's runtime, for the release of a wrapper record when its node is destroyed: Lexbor calls with the
   node alone. */
static JSRuntime *g_agent_rt;

void node_wrap_stats(long *n, long *realms) { if (n) *n = g_wrap_n; if (realms) *realms = g_rwrap_n; }

static unsigned rwrap_slot(const RealmWraps *tab, int cap, const JSContext *r)
{
    unsigned i = (unsigned)(((uintptr_t)r * 2654435769u) >> 16) & (unsigned)(cap - 1);
    while (tab[i].realm && tab[i].realm != r)
        i = (i + 1) & (unsigned)(cap - 1);
    return i;
}

static void rwrap_grow(void)
{
    int cap = g_rwrap_cap ? g_rwrap_cap * 2 : 16, i;
    RealmWraps *tab = calloc((size_t)cap, sizeof *tab);

    CHECK(tab != NULL, "the per-realm wrapper lists could not grow: an entry with no realm list is a reference "
                       "no collector edge reports");
    for (i = 0; i < g_rwrap_cap; i++)
        if (g_rwraps[i].realm)
            tab[rwrap_slot(tab, cap, g_rwraps[i].realm)] = g_rwraps[i];
    free(g_rwraps);
    g_rwraps = tab;
    g_rwrap_cap = cap;
}

/* The list of realm `r`'s entries, created when `create`; NULL for a realm with none and !create. */
static RealmWraps *rwrap_of(JSContext *r, bool create)
{
    unsigned slot;

    if (!g_rwrap_cap) {
        if (!create) return NULL;
        rwrap_grow();
    }
    slot = rwrap_slot(g_rwraps, g_rwrap_cap, r);
    if (g_rwraps[slot].realm) return &g_rwraps[slot];
    if (!create) return NULL;
    if ((g_rwrap_n + 1) * 2 > g_rwrap_cap) {
        rwrap_grow();
        slot = rwrap_slot(g_rwraps, g_rwrap_cap, r);
    }
    g_rwraps[slot].realm = r;
    g_rwrap_n++;
    return &g_rwraps[slot];
}

/* Removes realm `r`'s empty list, keeping the probe chains intact by backward shift: every later entry that
   would hash at or before the hole moves into it, so no lookup misses a realm that is still listed. */
static void rwrap_remove(JSContext *r)
{
    unsigned i, j, k, mask = (unsigned)(g_rwrap_cap - 1);

    i = rwrap_slot(g_rwraps, g_rwrap_cap, r);
    DCHECK(g_rwraps[i].realm == r && g_rwraps[i].n == 0,
           "a realm's wrapper list was removed while absent or still naming entries");
    free(g_rwraps[i].nodes);
    memset(&g_rwraps[i], 0, sizeof g_rwraps[i]);
    g_rwrap_n--;
    for (j = (i + 1) & mask; g_rwraps[j].realm; j = (j + 1) & mask) {
        k = (unsigned)(((uintptr_t)g_rwraps[j].realm * 2654435769u) >> 16) & mask;
        if ((i <= j) ? (i < k && k <= j) : (i < k || k <= j))
            continue;
        g_rwraps[i] = g_rwraps[j];
        memset(&g_rwraps[j], 0, sizeof g_rwraps[j]);
        i = j;
    }
}

JSClassID node_class_id(void) { return g_node_class; }

/* Whether a Document's wrapper is built with the Document's claimed class (node_set_document_class) rather
   than the Node class: a Document is a legacy platform object whose internal methods no other node has. */
static int g_doc_class_wraps;

void node_set_document_class(JSClassID cls)
{
    DCHECK(!g_doc_class_wraps && cls != 0 && cls == g_type_class[LXB_DOM_NODE_TYPE_DOCUMENT],
           "the Document wrapper class was set twice, or to a class the Document type did not claim");
    g_doc_class_wraps = 1;
    idl_iface_implements(cls, g_node_class);
    agent_state_flag("document", &g_doc_class_wraps, "whether node_wrap builds a Document with its claimed class");
}

void node_document_class_free(void)
{
    g_doc_class_wraps = 0;
    idl_iface_implements_reset();
    agent_state_reached("document");
}

lxb_dom_node_t *node_of(JSValueConst v)
{
    JSClassID c = JS_GetClassID(v);

    if (g_doc_class_wraps && c == g_type_class[LXB_DOM_NODE_TYPE_DOCUMENT]) return JS_GetOpaque(v, c);
    if (c != 0 && (c == html_form_named_class() || c == html_select_class())) return JS_GetOpaque(v, c);
    return JS_GetOpaque(v, g_node_class);
}

/* The class `n`'s wrapper is built with: a Document's (HTML §3.1.7 DOM tree accessors' named properties), an
   HTML `form` element's (HTML §4.10.3 The form element's named and indexed properties) and an HTML `select`
   element's (HTML §4.10.7 The select element's indexed properties) carry their legacy platform object internal
   methods; every other node is the Node class. */
static JSClassID node_wrap_class(lxb_dom_node_t *n)
{
    size_t len = 0;
    const lxb_char_t *l;

    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) {
        DCHECK(g_doc_class_wraps, "a Document was wrapped before document_init set its wrapper class");
        return g_type_class[LXB_DOM_NODE_TYPE_DOCUMENT];
    }
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_HTML) return g_node_class;
    l = lxb_dom_element_local_name(lxb_dom_interface_element(n), &len);
    if (l && len == 6 && memcmp(l, "select", 6) == 0) {
        DCHECK(html_select_class() != 0, "a select element was wrapped before html_select_declare minted its class");
        return html_select_class();
    }
    if (!l || len != 4 || memcmp(l, "form", 4) != 0) return g_node_class;
    DCHECK(html_form_named_class() != 0, "a form element was wrapped before html_form_declare minted its class");
    return html_form_named_class();
}

/* A ShadowRoot is a DocumentFragment (DOM §4.8), though Lexbor gives it a node type of its own. A rule about
   shadow roots alone asks shadow_root_is. */
bool node_is_document_fragment(const lxb_dom_node_t *n)
{
    return n != NULL && (n->type == LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT ||
                         n->type == LXB_DOM_NODE_TYPE_SHADOW_ROOT);
}

/* The node type a page sees: a shadow root is a DocumentFragment, 11, and not Lexbor's 14. */
static int node_spec_type(const lxb_dom_node_t *n)
{
    return (n->type == LXB_DOM_NODE_TYPE_SHADOW_ROOT) ? (int)LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT : (int)n->type;
}

/* The DCHECK tail of every plain C getter here: Web IDL §3.7.6 Attributes' receiver test runs before the body
   (idl_install_accessor_this), so a receiver that fails it never reaches one. */
#define BRAND_SKIPPED "reaching the body means idl_install_accessor_this did not brand the receiver"

/* §4.4 `nodeType`. */
static JSValue js_node_get_type(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);

    (void)magic;
    DCHECK(n != NULL, "Node.nodeType ran on a receiver that implements no Node — " BRAND_SKIPPED);
    return JS_NewInt32(ctx, node_spec_type(n));
}

/* §4.4 `nodeName`. Lexbor's name of an element is its qualified name, in uppercase for an HTML element. */
static JSValue js_node_get_name(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    size_t len = 0;
    const lxb_char_t *s;

    (void)magic;
    DCHECK(n != NULL, "Node.nodeName ran on a receiver that implements no Node — " BRAND_SKIPPED);
    if (n->type == LXB_DOM_NODE_TYPE_TEXT)    return JS_NewString(ctx, "#text");
    if (n->type == LXB_DOM_NODE_TYPE_COMMENT) return JS_NewString(ctx, "#comment");
    /* lxb_dom_node_name has no row for a shadow root. */
    if (n->type == LXB_DOM_NODE_TYPE_SHADOW_ROOT) return JS_NewString(ctx, "#document-fragment");
    s = lxb_dom_node_name(n, &len);
    return s ? JS_NewStringLen(ctx, (const char *)s, len) : JS_NewString(ctx, "");
}

/* §4.4's tree accessors. */
static JSValue js_node_tree(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);

    DCHECK(n != NULL, "a Node tree accessor ran on a receiver that implements no Node — " BRAND_SKIPPED);
    switch (magic) {
    case 0: return node_wrap(ctx, n->parent);
    case 1: return node_wrap(ctx, n->first_child);
    case 2: return node_wrap(ctx, n->last_child);
    case 3: return node_wrap(ctx, n->next);
    case 4: return node_wrap(ctx, n->prev);
    default: DFAIL("node tree accessor with an unknown magic"); return JS_NULL;
    }
}

/* §4.4 `childNodes`, a live NodeList. */
static JSValue js_node_child_nodes(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    DCHECK(node_of(this_val) != NULL, "Node.childNodes ran on a receiver that implements no Node — " BRAND_SKIPPED);
    return collections_child_nodes(ctx, this_val);
}

/* Each namespace's resolver of an element's interface (HTML §3.2.2 for its own elements, SVG 2 for its). It
   returns the given realm's prototype, owned by the caller. */
static JSValue (*g_element_resolver[LXB_NS__LAST_ENTRY])(JSContext *ctx, lxb_dom_element_t *el);
void node_set_element_resolver(lxb_ns_id_t ns, JSValue (*fn)(JSContext *ctx, lxb_dom_element_t *el))
{
    /* NULL releases the slot, which node_free asserts was done. */
    DCHECK(ns > LXB_NS__UNDEF && ns < LXB_NS__LAST_ENTRY,
           "an element-interface resolver was claimed for a namespace id Lexbor does not define");
    DCHECK(fn == NULL || g_element_resolver[ns] == NULL,
           "a second component claimed one namespace's element-interface resolver — there is one answer per "
           "element, and the second claim silently decides the prototype of every wrapper the first was building");
    DCHECK(fn != NULL || g_element_resolver[ns] != NULL,
           "a namespace's element-interface resolver was released by a component that never registered one");
    g_element_resolver[ns] = fn;
}

/* The prototype of an element's wrapper: its namespace's resolver's answer, or Element's where none is
   registered (DOM §4.9), as for every namespace Lexbor numbers past its own enum. Owned. */
static JSValue node_element_interface_proto(JSContext *ctx, lxb_dom_element_t *el)
{
    lxb_ns_id_t ns = lxb_dom_interface_node(el)->ns;

    if (ns < LXB_NS__LAST_ENTRY && g_element_resolver[ns])
        return g_element_resolver[ns](ctx, el);
    return element_proto(ctx);
}

/* The wrapper of a shadow root's host. `n` is a shadow root. Owned. */
static JSValue node_shadow_host_wrap(JSContext *ctx, const lxb_dom_node_t *n)
{
    lxb_dom_element_t *host = shadow_root_host(n);

    DCHECK(host != NULL, "§4.9's `attach a shadow root` sets the new root's host before anything can reach the "
                         "root, so every shadow root has one — a null here is a shadow root this engine built "
                         "without going through that algorithm");
    return node_wrap(ctx, lxb_dom_interface_node(host));
}

/* DOM §2.9's get the parent for a node: its assigned slot, or its parent (§4.4). A document's is its Window,
   but null for `load` (§4.5), and a shadow root's is its host. Null for a target that is not a node. Owned. */
static JSValue node_get_parent(JSContext *ctx, JSValueConst target, JSValueConst ev)
{
    lxb_dom_node_t *n = node_of(target);

    if (!n)
        return JS_NULL;
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) {
        JSValue type = event_type(ctx, ev);
        JSValueConst win;
        const char *t = JS_IsString(type) ? JS_ToCString(ctx, type) : NULL;
        bool is_load = t != NULL && !strcmp(t, "load");

        if (t) JS_FreeCString(ctx, t);
        JS_FreeValue(ctx, type);
        if (is_load)
            return JS_NULL;
        /* The document's own Window, whose realm need not be the running one. */
        win = document_window_of(n);   /* borrowed */
        DCHECK(JS_IsNull(win) || JS_IsObject(win),
               "a document answered its get the parent with something that is not a Window and is not null");
        return JS_DupValue(ctx, win);
    }
    /* §4.8: an event that is not composed stops at the root of the tree it was dispatched in. One dispatched at
       the host is not inside that tree and goes on. */
    if (shadow_root_is(n)) {
        if (!event_composed(ctx, ev)) {
            JSValue first = event_path_first_invocation_target(ctx, ev);
            lxb_dom_node_t *fn = node_of(first);
            bool inside = fn != NULL && node_root(fn) == n;

            JS_FreeValue(ctx, first);
            if (inside)
                return JS_NULL;
        }
        return node_shadow_host_wrap(ctx, n);
    }
    {
        lxb_dom_node_t *slot = slot_assigned_slot(ctx, n);
        if (slot)
            return node_wrap(ctx, slot);
    }
    return node_wrap(ctx, n->parent);
}

/* §4.4's root, or JS_NULL for a target that is not a node. Owned. */
static JSValue node_event_root(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    return n ? node_wrap(ctx, node_root(n)) : JS_NULL;
}

static int node_event_shadow_root_mode(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    (void)ctx;
    if (!n || !shadow_root_is(n))
        return EVENT_TREE_NOT_SHADOW_ROOT;
    return shadow_root_is_open(n) ? EVENT_TREE_SHADOW_OPEN : EVENT_TREE_SHADOW_CLOSED;
}

static bool node_event_is_window(JSContext *ctx, JSValueConst target)
{
    (void)ctx;
    return window_is(target);
}

static bool node_event_is_slot(JSContext *ctx, JSValueConst target)
{
    (void)ctx;
    return slot_is(node_of(target));
}

static bool node_event_is_assigned_slottable(JSContext *ctx, JSValueConst target)
{
    return slot_assigned_slot(ctx, node_of(target)) != NULL;
}

static bool node_event_is_shadow_including_inclusive_ancestor(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    (void)ctx;
    return shadow_root_is_shadow_including_inclusive_ancestor(node_of(a), node_of(b));
}

/* The target half of §2.7's default passive value: the Window, the document, its document element or its body. */
static bool node_default_passive_target(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    if (!n) {
        JSValue g = JS_GetGlobalObject(ctx);
        bool same = JS_VALUE_GET_PTR(g) == JS_VALUE_GET_PTR(target);
        JS_FreeValue(ctx, g);
        return same;
    }
    return document_is_passive_default_node(n);
}

/* A shadow root's host (§4.8), for the retargeting algorithm; JS_NULL for anything else. Owned. */
static JSValue node_event_shadow_host(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);

    if (!n || !shadow_root_is(n))
        return JS_NULL;
    return node_shadow_host_wrap(ctx, n);
}

/* DOM §2.9 inner invoke step 2.6's first arm: a node's targetGlobal is its node document's relevant global object,
   the global of the realm whose record that Document is (document_realm_of). Every node a dispatch reaches has a
   node document with a record; a solver scratch parse's nodes are never dispatched at. */
static JSContext *node_event_document_realm(JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);
    JSContext *realm;

    if (!n) return NULL;
    realm = document_realm_of(n);
    DCHECK(realm != NULL, "an event was dispatched at a node whose node document has no realm");
    return realm;
}

static bool node_event_is_form(JSContext *ctx, JSValueConst target)
{
    (void)ctx;
    return html_form_is_form_element(target);
}

static const EventTargetTree NODE_EVENT_TREE = {
    node_get_parent, node_default_passive_target, node_event_root, node_event_shadow_root_mode,
    node_event_is_window, node_event_is_slot, node_event_is_assigned_slottable,
    node_event_is_shadow_including_inclusive_ancestor, node_event_shadow_host,
    node_event_document_realm, document_global_not_fully_active, node_event_is_form
};

/* §4.2.3's children changed steps (node.h), run by insert, by remove, and by §4.10's replace data. */
#define NODE_CHILDREN_CHANGED_HOOKS_MAX 4
static NodeChildrenChangedHook g_cc_hooks[NODE_CHILDREN_CHANGED_HOOKS_MAX];
static int g_cc_hook_n;

void node_children_changed(JSContext *ctx, lxb_dom_node_t *parent)
{
    int i;

    /* Replace data on a node with no parent changes nobody's children. */
    if (!parent) return;
    for (i = 0; i < g_cc_hook_n; i++)
        g_cc_hooks[i](ctx, parent);
}

void node_add_children_changed_hook(NodeChildrenChangedHook fn)
{
    DCHECK(fn != NULL, "a children-changed-steps hook was registered as nothing");
    CHECK(g_cc_hook_n < NODE_CHILDREN_CHANGED_HOOKS_MAX,
          "more §4.2.3 children-changed-steps hooks were registered than the list holds — a dropped one is a "
          "component that never learns its own contents were rewritten");
    g_cc_hooks[g_cc_hook_n++] = fn;
}

/* §4.2.3's moving steps (node.h). Only the move algorithm runs them, and it runs neither the insertion nor the
   removing steps. */
#define NODE_MOVING_HOOKS_MAX 4
static NodeMovingHook g_moving_hooks[NODE_MOVING_HOOKS_MAX];
static int g_moving_hook_n;

void node_add_moving_hook(NodeMovingHook fn)
{
    DCHECK(fn != NULL, "a moving-steps hook was registered as nothing");
    CHECK(g_moving_hook_n < NODE_MOVING_HOOKS_MAX,
          "more §4.2.3 moving-steps hooks were registered than the list holds — a dropped one is a component "
          "whose moving steps silently never run, which is a state-preserving move that preserves the wrong "
          "state");
    g_moving_hooks[g_moving_hook_n++] = fn;
}

/* DOM §4.5's adopt. The walk of step 3 keeps a stack of frames (core/dom/node_adopt.h) and visits one
   descendant for each node_adopt_step, so a machine can rest between descendants. A frame is one invocation of
   adopt: step 3.4 adopts a `<template>`'s contents into another document, which is an invocation of its own,
   and it runs before the outer walk's next descendant. */

/* §4.4's node document. A document is its own. */
static lxb_dom_document_t *node_document_of(lxb_dom_node_t *n)
{
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) return lxb_dom_interface_document(n);
    return n->owner_document;
}

/* Sets a node's node document (§4.5 adopt step 3.1), which nothing else changes. The node's names are ids in
   its old document's hashes, and a dynamic id is the address of the hash entry, so they are interned again in
   the new document before the pointer moves. */
static void node_set_node_document(lxb_dom_node_t *n, lxb_dom_document_t *doc)
{
    DCHECK(n->type != LXB_DOM_NODE_TYPE_DOCUMENT,
           "DOM §4.5 adopt step 3.1 tried to set a DOCUMENT's node document — a document IS its own node "
           "document, and `adoptNode` throws NotSupportedError rather than reaching one");
    if (n->owner_document == doc) {
        DCHECK(dom_names_owned_by(doc, n),
               "a node already in this document holds a name id minted in another one — nothing on the adopt "
               "path will move it now, and it names hash memory that document's destroy will free");
        DCHECK(dom_storage_owned_by(doc, n),
               "a node already in this document is allocated out of arenas this document does not name — "
               "lxb_dom_node_interface_destroy frees through `owner_document->mraw`, so it would hand the "
               "chunk to an allocator that never allocated it");
        return;
    }
    dom_import_node_names(doc, n->owner_document, n);
    /* Captured in the flow's delta, whose swap moves the names along with the pointer. */
    dom_cow_set_node_document(n, doc);
    /* The node's storage stays, since its address is its identity. Every document of the agent allocates from
       one heap (core/dom/node_heap.h). */
    DCHECK(dom_storage_owned_by(doc, n),
           "DOM §4.5 adopt moved a node into a document whose arenas are not the ones the node's bytes are in "
           "— core/dom/node_heap.h is the agent heap that makes that impossible, so a document reaching here "
           "with private arenas was not built by dom_document_create");
}

static void node_adopt_push(JSContext *ctx, NodeAdoptState *s, lxb_dom_node_t *root, lxb_dom_document_t *doc)
{
    NodeAdoptFrame *f;

    /* Step 3's condition: a node already in the document needs no walk. */
    if (node_document_of(root) == doc) return;
    if (s->sp == s->cap) {
        int want = s->cap ? s->cap * 2 : 4;
        NodeAdoptFrame *n = js_realloc(ctx, s->f, sizeof(NodeAdoptFrame) * (size_t)want);
        CHECK(n != NULL, "DOM §4.5 adopt could not grow its level stack");
        s->f = n;
        s->cap = want;
    }
    f = &s->f[s->sp++];
    f->root = root;
    f->cur = root;                       /* the walk includes the node itself */
    f->doc = doc;
    f->old = node_document_of(root);     /* step 1 */
}

/* §4.5 step 3.4, the adopting steps, which HTML §4.12.3 defines for `<template>`: its contents go to the new
   document's appropriate template contents owner document, an inert one. Pushed on the walk's stack and not
   called, because template nesting is as deep as the page makes it. */
static void node_adopting_steps(JSContext *ctx, NodeAdoptState *s, lxb_dom_node_t *n, lxb_dom_document_t *doc)
{
    lxb_html_template_element_t *t;

    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) html_image_adopted(ctx, lxb_dom_interface_element(n));   /* HTML §4.8.4.3.2 */
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || !lxb_html_tree_node_is(n, LXB_TAG_TEMPLATE)) return;
    t = lxb_html_interface_template(n);
    /* HTML §4.12.3 gives a template its contents when it is created. */
    DCHECK(t->content != NULL, "a <template> element has no template contents at DOM §4.5 adopt step 3.4");
    if (!t->content) return;
    node_adopt_push(ctx, s, &t->content->node, document_template_contents_owner(doc));
}

void node_adopt_start(JSContext *ctx, NodeAdoptState *s, lxb_dom_node_t *node, lxb_dom_document_t *document)
{
    DCHECK(node != NULL && document != NULL && node->parent == NULL,
           "DOM §4.5 adopt's steps 1 and 3 were asked of nothing, or of a node step 2 has not removed");
    DCHECK(s->sp == 0, "a second DOM §4.5 adopt was started while one was still walking");
    node_adopt_push(ctx, s, node, document);       /* steps 1 and 3 */
    /* Only step 3 needs a realm: the shadow walk, the registry and the reaction are kept on wrappers. */
    DCHECK(s->sp == 0 || ctx != NULL,
           "DOM §4.5 adopt's step 3 walk ran with no realm — every part of it (the shadow-including walk's "
           "element→shadow-root association, the registry arm, the adoptedCallback reaction) is a per-flow "
           "fact kept on a node's WRAPPER, and there is no realm to build one in");
}

/* A node's wrapper takes the realm of the node's document when it is first wrapped (node_wrap), and the identity
   table hands it to every flow. Before a node moves into a document of another realm it is wrapped, with its
   attributes, so its first wrap is always in the realm of the document it was created in: a fact no flow's moves
   change, which is what lets one table serve every world. Without it, the first flow to wrap a moved baseline
   node would choose the realm, and a sibling arm in which it never moved would be handed that realm's wrapper.
   A document with no realm (one no record was made for) has nodes no flow can wrap, so they have nothing to keep. */
static void node_adopt_wrap_before_realm_change(JSContext *ctx, lxb_dom_node_t *d, lxb_dom_document_t *old,
                                                lxb_dom_document_t *doc)
{
    JSContext *from = document_realm_of(lxb_dom_interface_node(old));
    JSValue w;

    if (from == NULL || from == document_realm_of(lxb_dom_interface_node(doc))) return;
    w = node_wrap(ctx, d);
    CHECK(JS_IsObject(w), "a node moving to another realm's document could not be wrapped in its own realm");
    JS_FreeValue(ctx, w);   /* the identity table's reference keeps it */
    if (d->type != LXB_DOM_NODE_TYPE_ELEMENT) return;
    for (lxb_dom_attr_t *a = lxb_dom_element_first_attribute(lxb_dom_interface_element(d)); a;
         a = lxb_dom_element_next_attribute(a)) {
        w = node_wrap(ctx, &a->node);
        CHECK(JS_IsObject(w), "an attribute moving to another realm's document could not be wrapped in its realm");
        JS_FreeValue(ctx, w);
    }
}

bool node_adopt_step(JSContext *ctx, NodeAdoptState *s)
{
    while (s->sp > 0) {
        NodeAdoptFrame *f = &s->f[s->sp - 1];
        lxb_dom_node_t *d = f->cur;
        lxb_dom_document_t *doc = f->doc, *old = f->old;

        if (!d) { s->sp--; continue; }
        /* Advanced first, because step 3.4's nested adopt comes before the next descendant, and its push may
           move `f`. */
        f->cur = shadow_root_next_in_shadow_including(ctx, d, f->root);

        node_adopt_wrap_before_realm_change(ctx, d, old, doc);
        node_set_node_document(d, doc);                                              /* step 3.1 */
        if (d->type == LXB_DOM_NODE_TYPE_ELEMENT) {                                  /* step 3.3.1 */
            lxb_dom_attr_t *a;
            for (a = lxb_dom_element_first_attribute(lxb_dom_interface_element(d)); a;
                 a = lxb_dom_element_next_attribute(a))
                node_set_node_document(&a->node, doc);
        }
        if (shadow_root_is(d)) style_sheet_list_root_adopted(ctx, d);
        custom_elements_node_adopted(ctx, d, doc, old);       /* steps 3.2, 3.3.2 and 3.3.3 */
        node_adopting_steps(ctx, s, d, doc);                  /* step 3.4 */
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        return true;
    }
    js_free(ctx, s->f);
    s->f = NULL;
    s->cap = 0;
    return false;
}

void node_adopt_visit(JSContext *ctx, NodeAdoptState *s, JSStepVisit *v)
{
    v->buf(ctx, (void **)&s->f, sizeof(NodeAdoptFrame) * (size_t)s->cap);
}

/* DOM §4.2.3's ensure pre-insert validity. Returns false with an exception pending.

   `exclude` is the one child in childrenToExclude, or NULL: `child` for replace and nothing for pre-insert. The
   host-including relation of step 2 is the shadow-including one here, because only a shadow root has a host.

   Named residual. Not covered: a template's contents, whose host is the template element (HTML §4.12.3). Next
   diff builds: that host in the relation. Absence shows as: `template.content.appendChild(template)` succeeding
   where a browser throws a HierarchyRequestError. */
bool node_ensure_pre_insert_valid(JSContext *ctx, lxb_dom_node_t *node, lxb_dom_node_t *parent,
                                  lxb_dom_node_t *child, lxb_dom_node_t *exclude)
{
    lxb_dom_node_t *c;
    unsigned n_el = 0;
    bool has_text = false;

    DCHECK(node != NULL && parent != NULL,
           "§4.2.3's pre-insert validity was asked about no node or no parent — both are non-nullable in the "
           "algorithm's own signature, and a member reaching here with one is a member that skipped its "
           "declaration's brand check");
    DCHECK(exclude == NULL || exclude == child,
           "§4.2.3's childrenToExclude is « » for pre-insert and « child » for replace, and nothing else — a "
           "third list would be an algorithm the standard does not have");

    /* Step 1. */
    if (parent->type != LXB_DOM_NODE_TYPE_DOCUMENT && parent->type != LXB_DOM_NODE_TYPE_ELEMENT &&
        !node_is_document_fragment(parent))
        return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                    "only a Document, DocumentFragment or Element can be a parent"), false;
    /* Step 2. */
    if (shadow_root_is_shadow_including_inclusive_ancestor(node, parent))
        return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                    "a node cannot be inserted into its own descendant"), false;
    /* Step 3. */
    if (child && child->parent != parent)
        return JS_ThrowDOMException(ctx, "NotFoundError",
                                    "the reference child is not a child of this node"), false;
    /* Step 4. */
    if (!node_is_document_fragment(node) && node->type != LXB_DOM_NODE_TYPE_DOCUMENT_TYPE &&
        node->type != LXB_DOM_NODE_TYPE_ELEMENT && !node_is_chardata(node))
        return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                    "only a DocumentFragment, DocumentType, Element or CharacterData node can "
                                    "be inserted"), false;
    /* Step 5. The rest is about a document parent. */
    if (parent->type != LXB_DOM_NODE_TYPE_DOCUMENT) {
        if (node->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE)                                  /* step 5.1 */
            return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                        "a doctype's parent can only be a document"), false;
        return true;                                                                        /* step 5.2 */
    }
    /* Step 6. A CDATASection is a Text node (§4.12). */
    if (dom_node_is_text(node))
        return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                    "a document cannot have a Text node child"), false;
    /* Step 7. */
    if (node_is_chardata(node)) return true;
    /* Step 8. */
    if (node_is_document_fragment(node)) {
        for (c = node->first_child; c; c = c->next) {
            if (c->type == LXB_DOM_NODE_TYPE_ELEMENT) n_el++;
            else if (dom_node_is_text(c)) has_text = true;
        }
        if (n_el > 1 || has_text)                                                           /* step 8.1 */
            return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                        "a document cannot take a fragment holding more than one element or "
                                        "any text"), false;
        if (n_el == 0) return true;                                                         /* step 8.2 */
    }
    /* Step 9: one element child, after the doctype. */
    if (node_is_document_fragment(node) || node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        for (c = parent->first_child; c; c = c->next)
            if (c->type == LXB_DOM_NODE_TYPE_ELEMENT && c != exclude)
                return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                            "a document already has an element child"), false;
        for (c = child ? child->next : NULL; c; c = c->next)
            if (c->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE)
                return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                            "an element cannot be inserted before the doctype"), false;
        if (child && child->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE && child != exclude)
            return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                        "an element cannot be inserted before the doctype"), false;
        return true;                                                                        /* step 9.2 */
    }
    /* Step 10, an assert in the standard too. */
    DCHECK(node->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE,
           "§4.2.3 step 10 asserts the node is a doctype, and it is not — steps 4-9 above have already returned "
           "or thrown for every other node kind, so reaching here with one means a step read the wrong type");
    /* Step 11: one doctype, before the element. */
    for (c = parent->first_child; c; c = c->next)
        if (c->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE && c != exclude)
            return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                        "a document already has a doctype child"), false;
    for (c = child ? child->prev : NULL; c; c = c->prev)
        if (c->type == LXB_DOM_NODE_TYPE_ELEMENT)
            return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                        "a doctype cannot be inserted after the element"), false;
    if (!child)
        for (c = parent->first_child; c; c = c->next)
            if (c->type == LXB_DOM_NODE_TYPE_ELEMENT && c != exclude)
                return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                            "a doctype cannot be appended after the element"), false;
    return true;
}

/* DOM §4.2.3's move, behind §4.2.6's moveBefore. Returns false with an exception pending.

   It is no removal followed by an insertion: it runs neither the removing nor the insertion steps, so an iframe
   keeps its navigable and the document its focused area. A custom element that declares no
   connectedMoveCallback gets disconnectedCallback and then connectedCallback (HTML §4.13.6 "Custom element
   reactions"), so that pair is expected here. Nothing here runs page code; reactions and records are queued.

   Its validity checks are its own: the nodes must be in one tree, and a doctype or fragment cannot be moved.

   Named residual. Not covered: step 17, add transient registered observers given node and oldParent. Next diff
   builds: mutation_observer_transient_for_removal called after step 16. Absence shows as: a MutationObserver
   watching the old parent's subtree misses a change to the moved node made before its callback runs. */
static bool node_move(JSContext *ctx, lxb_dom_node_t *node, lxb_dom_node_t *new_parent, lxb_dom_node_t *child)
{
    lxb_dom_node_t *old_parent, *old_prev, *old_next, *new_prev, *d;
    bool new_parent_connected;

    DCHECK(node != NULL && new_parent != NULL,
           "§4.2.3's move was asked about no node or no newParent — both are non-nullable in the algorithm's "
           "own signature, and a member reaching here with one skipped its declaration's interface conversion");

    /* Step 1. */
    if (shadow_root_shadow_including_root(new_parent) != shadow_root_shadow_including_root(node))
        return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                    "a node can only be moved within the tree it is already in"), false;
    /* Step 2. */
    if (shadow_root_is_shadow_including_inclusive_ancestor(node, new_parent))
        return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                    "a node cannot be moved into its own descendant"), false;
    /* Step 3. */
    if (child && child->parent != new_parent)
        return JS_ThrowDOMException(ctx, "NotFoundError",
                                    "the reference child is not a child of this node"), false;
    /* Step 4. A fragment or a doctype can be inserted but not moved. */
    if (node->type != LXB_DOM_NODE_TYPE_ELEMENT && !node_is_chardata(node))
        return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                    "only an Element or a CharacterData node can be moved"), false;
    /* Step 5. A CDATASection is a Text node (§4.12). */
    if ((node->type == LXB_DOM_NODE_TYPE_TEXT || node->type == LXB_DOM_NODE_TYPE_CDATA_SECTION) &&
        new_parent->type == LXB_DOM_NODE_TYPE_DOCUMENT)
        return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                    "a document cannot have a Text node child"), false;
    /* Step 6. */
    if (new_parent->type == LXB_DOM_NODE_TYPE_DOCUMENT && node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        lxb_dom_node_t *c;

        for (c = new_parent->first_child; c; c = c->next)
            if (c->type == LXB_DOM_NODE_TYPE_ELEMENT && c != node)
                return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                            "a document already has an element child"), false;
        if (child && child->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE)
            return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                        "an element cannot be moved before the doctype"), false;
        for (c = child ? child->next : NULL; c; c = c->next)
            if (c->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE)
                return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                            "an element cannot be moved before the doctype"), false;
    }
    old_parent = node->parent;                                                             /* step 7 */
    /* Step 8. A node without a parent is the root of its tree, which steps 1 and 2 refuse. */
    DCHECK(old_parent != NULL,
           "§4.2.3 move step 8 asserts oldParent is non-null and it is null — step 1's shadow-including-root "
           "equality is what guarantees a parentless node cannot reach here, so one of the two read a root the "
           "other did not");
    /* Why move needs no adopt: insertion adopts, so one tree has one node document, and step 1 requires one tree. */
    DCHECK(node_document_of(node) == node_document_of(new_parent),
           "§4.2.3's move found `node` and `newParent` in two different node documents — step 1's "
           "shadow-including-root equality is what makes adopt absent from this algorithm, so two documents "
           "here means a tree was built without adopting and `ownerDocument` is already wrong");

    range_pre_remove(ctx, node);                                                           /* step 9 */
    node_iterator_pre_remove(ctx, node);                                                   /* step 10 */
    old_prev = node->prev;                                                                 /* step 11 */
    old_next = node->next;                                                                 /* step 12 */
    dom_cow_move_out(node);                                                                /* step 13 */
    /* Steps 14 to 16, which read the tree while the node is out of it. Step 18's offsets are over the index the
       node lands at, which was `child`'s. */
    slot_removed_steps(ctx, node, old_parent);
    new_prev = child ? child->prev : new_parent->last_child;                               /* step 19 */
    dom_cow_move_in(new_parent, node, child);                                              /* steps 20 and 21 */
    range_did_insert(ctx, node);                                                           /* step 18 */
    /* Steps 22 to 24. */
    slot_insert_steps(ctx, node, new_parent);
    /* Step 25. */
    new_parent_connected = node_is_connected(new_parent);
    for (d = node; d; d = shadow_root_next_in_shadow_including(ctx, d, node)) {
        bool is_subtree_root = d == node;
        int i;

        for (i = 0; i < g_moving_hook_n; i++)                                              /* step 25.2 */
            g_moving_hooks[i](ctx, d, is_subtree_root, old_parent);
        /* Step 25.1, in the realm of the element's document, whose registry defines it. The running realm may
           be another. */
        if (new_parent_connected && d->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            JSContext *realm = document_realm_of(d);

            DCHECK(realm != NULL,
                   "§4.2.3's move reached a connected element in a document no realm was installed for — a "
                   "document that can hold a connected node is a document a flow can run steps in");
            custom_elements_moved(realm, lxb_dom_interface_element(d));
        }
    }
    /* Steps 26 and 27. */
    mutation_observer_move_steps(ctx, node, old_parent, old_prev, old_next, new_parent, new_prev, child);
    return true;
}

/* §4.4's appendChild(node), magic 0, and insertBefore(node, child), magic 1, over §4.2.3's pre-insert. */
#define NODE_PRE_INSERT_STAGES(X) \
    X(PI_CHECK,  "DOM §4.2.3 pre-insert steps 1-3 (ensure pre-insert validity; referenceChild)") \
    NODE_INSERT_ALGO_STAGES(X, PI, "DOM §4.2.3 pre-insert step 4") \
    X(PI_RETURN, "DOM §4.2.3 pre-insert step 5 (return node)")
enum { IDL_STEP_STAGE_BASE(NODE_PRE_INSERT_STAGES) NODE_PRE_INSERT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_PRE_INSERT_STEPS[] = { NODE_PRE_INSERT_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void node_pre_insert_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    node_insert_visit(ctx, st, v);
}

static const char *node_pre_insert_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_insert_script_forbidden(stage, PI_TAKE);
}

static int js_node_pre_insert(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                              JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeInsertState *s = st;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    STEP_DISPATCH(NODE_PRE_INSERT_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(PI_CHECK);
    {
        lxb_dom_node_t *parent = node_of(hdr->this_val), *node, *child = NULL;

        DCHECK(parent != NULL, "appendChild/insertBefore ran on a receiver that is no Node — its declaration states idl_this_iface(node_is_value)");
        DCHECK(argc == idl_step_magic(hdr) + 1,
               "appendChild/insertBefore reached its body without its declared arguments — neither position is "
               "optional, so §3.6 Overload resolution algorithm's step 5 throws for a shorter call");
        node = node_of(argv[0]);
        DCHECK(node != NULL, "pre-insert's `Node node` reached the body as something that is not a node");
        if (argc == 2) {
            child = node_of(argv[1]);
            DCHECK(child != NULL || JS_IsNull(argv[1]),
                   "insertBefore's `Node? child` reached the body as neither a node nor the IDL null");
        }
        if (!node_pre_insert_start(ctx, hdr, s, node, parent, child, PI_TAKE, PI_RETURN)) return JS_STEP_ABRUPT;
        return JS_STEP_YIELD;
    }

    NODE_INSERT_ALGO_STAGES(JS_STEP_STAGE_ARM, PI, "")
    return node_insert_run(ctx, hdr, s, PI_TAKE);

    STEP_ARM(PI_RETURN);
    *presult = JS_DupValue(ctx, argv[0]);                                                       /* step 5 */
    return JS_STEP_DONE;
}

static const IdlStepDecl NODE_PRE_INSERT_STEP = {
    js_node_pre_insert, sizeof(NodeInsertState), node_pre_insert_visit, NULL,
    "DOM §4.4 Node.appendChild and insertBefore (over §4.2.3 pre-insert)", NODE_PRE_INSERT_STEPS,
    .script_forbidden = node_pre_insert_script_forbidden
};

/* §4.4's removeChild(child), over §4.2.3's pre-remove. */
#define NODE_REMOVE_CHILD_STAGES(X) \
    X(RC_CHECK,  "DOM §4.2.3 pre-remove step 1 (child's parent is not parent: NotFoundError)") \
    NODE_REMOVE_ALGO_STAGES(X, RC, "DOM §4.2.3 pre-remove step 2") \
    X(RC_RETURN, "DOM §4.2.3 pre-remove step 3 (return child)")
enum { IDL_STEP_STAGE_BASE(NODE_REMOVE_CHILD_STAGES) NODE_REMOVE_CHILD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_REMOVE_CHILD_STEPS[] = { NODE_REMOVE_CHILD_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void node_remove_child_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    (void)ctx; (void)st; (void)v;   /* The nodes belong to the document, and the header holds this and child. */
}

static int js_node_remove_child(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeRemoveState *s = st;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    STEP_DISPATCH(NODE_REMOVE_CHILD_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(RC_CHECK);
    {
        lxb_dom_node_t *parent = node_of(hdr->this_val), *child;

        DCHECK(parent != NULL, "removeChild ran on a receiver that is no Node — its declaration states idl_this_iface(node_is_value)");
        DCHECK(argc == 1, "removeChild reached its body without its declared argument");
        child = node_of(argv[0]);
        DCHECK(child != NULL, "removeChild's `Node` argument reached the body as something that is not a node");
        if (child->parent != parent) {
            JS_ThrowDOMException(ctx, "NotFoundError", "the node to remove is not a child of this node");
            return JS_STEP_ABRUPT;
        }
        node_remove_start(hdr, s, child, false, RC_RANGES, RC_RETURN);
        return JS_STEP_YIELD;
    }

    STEP_ARM(RC_RANGES);
    STEP_ARM(RC_ITERATORS);
    STEP_ARM(RC_DETACH);
    STEP_ARM(RC_ASSIGNED);
    STEP_ARM(RC_SLOT_FIND);
    STEP_ARM(RC_SLOT_PARENT_TREE);
    STEP_ARM(RC_SLOT_NODE_TREE);
    STEP_ARM(RC_ROOT);
    STEP_ARM(RC_DESCENDANTS);
    STEP_ARM(RC_RECORD);
    STEP_ARM(RC_CHANGED);
    return node_remove_run(ctx, hdr, s, RC_RANGES);

    STEP_ARM(RC_RETURN);
    *presult = JS_DupValue(ctx, argv[0]);
    return JS_STEP_DONE;
}

static const IdlStepDecl NODE_REMOVE_CHILD_STEP = {
    js_node_remove_child, sizeof(NodeRemoveState), node_remove_child_visit, NULL,
    "DOM §4.4 Node.removeChild (over §4.2.3 pre-remove)", NODE_REMOVE_CHILD_STEPS
};

/* One argument of the ChildNode and ParentNode mixins as a node: itself, or a new Text node for a string
   (§4.2.6's convert nodes into a node, step 1). NULL with an exception pending on failure. */
static lxb_dom_node_t *node_from_arg(JSContext *ctx, lxb_dom_node_t *owner, JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);
    const char *s;
    size_t slen = 0;
    lxb_dom_text_t *text;

    if (n) return n;
    /* The declaration has converted every argument that is not a node to a string. An unknown crosses it, and
       its shape becomes the text. */
    DCHECK(JS_IsString(v) || concolic_is(v),
           "a ChildNode/ParentNode argument reached the body unconverted — the declaration is what turns a non-Node "
           "into a DOMString, and doing it here runs the page's code from C");
    if (concolic_is(v)) {
        s = concolic_shape_c(v);
        DCHECK(s != NULL, "a concolic value answered no display shape to DOM §4.2.6's conversion");
        text = lxb_dom_document_create_text_node(owner->owner_document, (const lxb_char_t *)(s ? s : ""),
                                                 s ? strlen(s) : 0);
    } else {
        s = JS_ToCStringLen(ctx, &slen, v);
        if (!s) return NULL;
        text = lxb_dom_document_create_text_node(owner->owner_document, (const lxb_char_t *)s, slen);
        JS_FreeCString(ctx, s);
    }
    if (!text) return NULL;
    /* Recorded as this flow's, so the delta destroys the node when it is discarded. The insertion that follows
       does not record that, because it may also move an existing node. */
    dom_cow_note_created(lxb_dom_interface_node(text));
    return lxb_dom_interface_node(text);
}

/* Whether `cand` is one of the call's arguments, for the viable sibling of §4.2.8. */
static bool mixin_names_node(int argc, JSValueConst *argv, const lxb_dom_node_t *cand)
{
    int i;

    for (i = 0; i < argc; i++)
        if (node_of(argv[i]) == cand) return true;
    return false;
}

/* DOM §4.2.8's remove(): nothing for a node without a parent, so it may be called twice, else §4.2.3's remove.
   HTML §4.10.7's select.remove() without arguments runs it too (node.h). */
void node_child_node_remove_start(JSStepHdr *hdr, NodeRemoveState *s, lxb_dom_node_t *n, int base, int after)
{
    DCHECK(n != NULL, "ChildNode's remove() was started on no node");
    if (!n->parent) { hdr->stage = after; return; }                            /* step 1 */
    node_remove_start(hdr, s, n, /*suppress_observers*/ false, base, after);   /* step 2 */
}

/* §4.2.8's remove() as a step member. */
#define NODE_CHILD_REMOVE_STAGES(X) \
    X(CR_CHECK, "DOM §4.2.8 remove() step 1 (this's parent is null: return)") \
    NODE_REMOVE_ALGO_STAGES(X, CR, "DOM §4.2.8 remove() step 2") \
    X(CR_DONE,  "DOM §4.2.8 remove() (this is removed)")
enum { IDL_STEP_STAGE_BASE(NODE_CHILD_REMOVE_STAGES) NODE_CHILD_REMOVE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_CHILD_REMOVE_STEPS[] = { NODE_CHILD_REMOVE_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_node_child_remove(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeRemoveState *s = st;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(NODE_CHILD_REMOVE_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(CR_CHECK);
    {
        lxb_dom_node_t *n = node_of(hdr->this_val);

        DCHECK(n != NULL, "ChildNode.remove ran on a receiver that is no Node — its declaration states the including interface's idl_this_iface (NODE_HOST)");
        node_child_node_remove_start(hdr, s, n, CR_RANGES, CR_DONE);
        return JS_STEP_YIELD;
    }

    STEP_ARM(CR_RANGES); STEP_ARM(CR_ITERATORS); STEP_ARM(CR_DETACH); STEP_ARM(CR_ASSIGNED);
    STEP_ARM(CR_SLOT_FIND); STEP_ARM(CR_SLOT_PARENT_TREE); STEP_ARM(CR_SLOT_NODE_TREE); STEP_ARM(CR_ROOT);
    STEP_ARM(CR_DESCENDANTS); STEP_ARM(CR_RECORD); STEP_ARM(CR_CHANGED);
    return node_remove_run(ctx, hdr, s, CR_RANGES);

    STEP_ARM(CR_DONE);
    return JS_STEP_DONE;
}

static const IdlStepDecl NODE_CHILD_REMOVE_STEP = {
    js_node_child_remove, sizeof(NodeRemoveState), node_remove_child_visit, NULL,
    "DOM §4.2.8 ChildNode.remove (over §4.2.3 remove)", NODE_CHILD_REMOVE_STEPS
};

/* DOM §4.2.6 Mixin ParentNode's append, prepend and replaceChildren and §4.2.8 Mixin ChildNode's before, after
   and replaceWith, as one declared step member: the viable sibling (one sibling per step), §4.2.6 "convert nodes
   into a node" (each "append node to fragment" through the insert machine), then the member's pre-insert,
   replace or replace all. magic 1 = before, 2 = after, 3 = replaceWith, 4 = append, 5 = prepend,
   6 = replaceChildren. */
#define NODE_MIXIN_STAGES(X) \
    X(MX_START,   "DOM §4.2.6 and §4.2.8 (parent; this's parent is null: return)") \
    X(MX_VIABLE,  "DOM §4.2.8 before step 3, after and replaceWith step 3 (the viable sibling, one per step)") \
    X(MX_CONVERT, "DOM §4.2.6 convert nodes into a node (strings to Text nodes; each node appended to the " \
                  "fragment)") \
    X(MX_INSERT,  "DOM §4.2.6 and §4.2.8 (the reference child; pre-insert, replace or replace all)") \
    NODE_INSERT_ALGO_STAGES(X, MX_IN, "DOM §4.2.6 and §4.2.8 → DOM §4.2.3 pre-insert step 4") \
    NODE_REPLACE_ALGO_STAGES(X, MX_RP, "DOM §4.2.8 replaceWith step 5") \
    NODE_REPLACE_ALL_ALGO_STAGES(X, MX_RA, "DOM §4.2.6 replaceChildren step 3") \
    X(MX_DONE,    "DOM §4.2.6 and §4.2.8 (done)")
enum { IDL_STEP_STAGE_BASE(NODE_MIXIN_STAGES) NODE_MIXIN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_MIXIN_STEPS[] = { NODE_MIXIN_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    lxb_dom_node_t *parent, *viable;
    lxb_dom_node_t *node;              /* the result of convert nodes into a node */
    int i;                             /* the next argument to convert */
    NodeInsertState in;
    NodeReplaceState rp;
    NodeReplaceAllState ra;
} NodeMixinState;

static void node_mixin_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    NodeMixinState *s = st;

    node_insert_visit(ctx, &s->in, v);
    node_replace_visit(ctx, &s->rp, v);
    node_replace_all_visit(ctx, &s->ra, v);
}

static const char *node_mixin_script_forbidden(int stage, const void *st)
{
    const char *why;

    (void)st;
    if ((why = node_insert_script_forbidden(stage, MX_IN_TAKE))) return why;
    if ((why = node_replace_script_forbidden(stage, MX_RP_RM_RANGES))) return why;
    return node_replace_all_script_forbidden(stage, MX_RA_RM_RANGES);
}

static int js_node_mixin(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                         JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeMixinState *s = st;
    lxb_dom_node_t *n = node_of(hdr->this_val);
    int magic = idl_step_magic(hdr);

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(NODE_MIXIN_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(MX_START);
    DCHECK(n != NULL, "a ChildNode/ParentNode member ran on a receiver that is no Node — its declaration states the including interface's idl_this_iface (NODE_HOST)");
    DCHECK(magic >= 1 && magic <= 6, "a ChildNode/ParentNode member ran with an unknown magic");
    if (magic <= 3) {
        s->parent = n->parent;                                                  /* step 1 */
        if (!s->parent) return JS_STEP_DONE;                                    /* step 2 */
        s->viable = magic == 1 ? n->prev : n->next;
        hdr->stage = MX_VIABLE;
        return JS_STEP_YIELD;
    }
    hdr->stage = MX_CONVERT;
    return JS_STEP_YIELD;

    STEP_ARM(MX_VIABLE);
    /* Step 3: the first sibling before this (before) or after it that is not an argument. */
    if (s->viable && mixin_names_node(argc, argv, s->viable)) {
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        s->viable = magic == 1 ? s->viable->prev : s->viable->next;
        return JS_STEP_YIELD;
    }
    hdr->stage = MX_CONVERT;
    return JS_STEP_YIELD;

    STEP_ARM(MX_CONVERT);
    if (argc == 1) {                                                            /* steps 1 and 2 */
        s->node = node_from_arg(ctx, n, argv[0]);
        if (!s->node) return JS_STEP_ABRUPT;
        hdr->stage = MX_INSERT;
        return JS_STEP_YIELD;
    }
    if (!s->node) {                                                             /* step 3 */
        lxb_dom_document_fragment_t *frag = lxb_dom_document_fragment_interface_create(n->owner_document);

        CHECK(frag != NULL, "§4.2.6's convert nodes into a node could not create its fragment");
        s->node = lxb_dom_interface_node(frag);
        dom_cow_note_created(s->node);                       /* this flow made it */
    }
    if (s->i < argc) {                                                          /* step 4 */
        lxb_dom_node_t *x = node_from_arg(ctx, n, argv[s->i++]);

        if (!x) return JS_STEP_ABRUPT;
        return node_pre_insert_start(ctx, hdr, &s->in, x, s->node, NULL, MX_IN_TAKE, MX_CONVERT) ? JS_STEP_YIELD
                                                                                                 : JS_STEP_ABRUPT;
    }
    hdr->stage = MX_INSERT;                                                     /* step 5 */
    return JS_STEP_YIELD;

    STEP_ARM(MX_INSERT);
    {
        lxb_dom_node_t *into = s->parent, *ref = s->viable;

        if (magic == 3 && n->parent == s->parent) {                             /* replaceWith step 5 */
            if (!node_ensure_pre_insert_valid(ctx, s->node, s->parent, n, n)) return JS_STEP_ABRUPT;
            node_replace_start(hdr, &s->rp, s->node, n, s->parent, MX_RP_RM_RANGES, MX_DONE);
            return JS_STEP_YIELD;
        }
        if (magic == 6) {                                                       /* replaceChildren steps 2 and 3 */
            if (!node_ensure_pre_insert_valid(ctx, s->node, n, NULL, NULL)) return JS_STEP_ABRUPT;
            node_replace_all_start(hdr, &s->ra, s->node, n, MX_RA_RM_RANGES, MX_DONE);
            return JS_STEP_YIELD;
        }
        /* Before steps 5 and 6, after step 5, replaceWith step 6, append and prepend step 2. */
        if (magic == 1) ref = s->viable ? s->viable->next : s->parent->first_child;
        if (magic >= 4) { into = n; ref = magic == 5 ? n->first_child : NULL; }
        if (!node_pre_insert_start(ctx, hdr, &s->in, s->node, into, ref, MX_IN_TAKE, MX_DONE)) return JS_STEP_ABRUPT;
        return JS_STEP_YIELD;
    }

    NODE_INSERT_ALGO_STAGES(JS_STEP_STAGE_ARM, MX_IN, "")
    return node_insert_run(ctx, hdr, &s->in, MX_IN_TAKE);

    NODE_REPLACE_ALGO_STAGES(JS_STEP_STAGE_ARM, MX_RP, "")
    return node_replace_run(ctx, hdr, &s->rp, MX_RP_RM_RANGES);

    NODE_REPLACE_ALL_ALGO_STAGES(JS_STEP_STAGE_ARM, MX_RA, "")
    return node_replace_all_run(ctx, hdr, &s->ra, MX_RA_RM_RANGES);

    STEP_ARM(MX_DONE);
    return JS_STEP_DONE;
}

static const IdlStepDecl NODE_MIXIN_STEP = {
    js_node_mixin, sizeof(NodeMixinState), node_mixin_visit, NULL,
    "DOM §4.2.6 ParentNode and §4.2.8 ChildNode (over §4.2.3 pre-insert, replace and replace all)",
    NODE_MIXIN_STEPS, .script_forbidden = node_mixin_script_forbidden
};

/* §4.2.6's moveBefore(node, child). It is on the three interfaces that include ParentNode and not on
   Node.prototype, so `"moveBefore" in document.doctype` is false. */
static JSValue js_node_move_before(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *parent = node_of(this_val), *node, *ref;

    (void)magic;
    DCHECK(argc == 2, "moveBefore reached its body without the two arguments its declaration requires — both "
                      "positions are non-optional, so §3.6 step 5's arity TypeError is what stands in front of "
                      "this body");
    DCHECK(parent != NULL, "moveBefore ran on a receiver that is no Node — its declaration states the including interface's idl_this_iface (NODE_HOST)");
    node = node_of(argv[0]);
    DCHECK(node != NULL, "moveBefore's `Node node` reached the body as something that is not a node — the "
                         "declaration's IDL_INTERFACE position is what makes that a TypeError before step 1");
    ref = node_of(argv[1]);                                             /* step 1 */
    /* Read before the move takes the node out of its place, so `a.moveBefore(b, b)` changes nothing. */
    if (ref == node) ref = node->next;                                  /* step 2 */
    if (!node_move(ctx, node, parent, ref)) return JS_EXCEPTION;        /* step 3 */
    return JS_UNDEFINED;
}

bool node_is_chardata(const lxb_dom_node_t *n)
{
    return n->type == LXB_DOM_NODE_TYPE_TEXT || n->type == LXB_DOM_NODE_TYPE_COMMENT ||
           n->type == LXB_DOM_NODE_TYPE_CDATA_SECTION ||
           n->type == LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION;
}

/* The getter of §4.10's `data` (magic 0) and of §4.4's `nodeValue` (magic 1), which Node declares: an Attr
   answers its value and a node with no character data null. */
static JSValue js_cd_get_data(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    lxb_dom_character_data_t *cd;

    DCHECK(n != NULL, "Node.nodeValue or CharacterData.data ran on a receiver that implements no Node — "
                      BRAND_SKIPPED);
    if (!node_is_chardata(n)) {
        DCHECK(magic == 1, "CharacterData.data ran on a node that holds no character data — " BRAND_SKIPPED);
        if (n->type == LXB_DOM_NODE_TYPE_ATTRIBUTE)
            return attr_value(ctx, this_val);
        return JS_NULL;
    }
    cd = lxb_dom_interface_character_data(n);
    /* The text of a data block (HTML §4.12.1) is marked as the server's, as the element's textContent marks it.
       Only a node that is the element's whole content is: naming a part after the block would give two values
       one identity. */
    if (n->parent && n->parent->first_child == n && n->next == NULL)
        return data_block_wrap_text(ctx, lxb_dom_interface_element(n->parent),
                                    JS_NewStringLen(ctx, (const char *)cd->data.data, cd->data.length));
    return JS_NewStringLen(ctx, (const char *)cd->data.data, cd->data.length);
}

static uint32_t cd_units(const lxb_char_t *s, size_t len);

/* The setter of `data` and `nodeValue`: §4.10's replace data over the whole node, which also moves the live
   ranges. The value has been converted, or is JS_NULL for `nodeValue`, or is an unknown. */
static JSValue js_cd_set_data(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    lxb_dom_character_data_t *cd;
    const char *s;
    size_t len;
    JSValue r;

    if (!n) return JS_UNDEFINED;
    if (!node_is_chardata(n)) {
        /* §4.4's nodeValue setter on an Attr sets its value; on any other node without character data it does
           nothing. */
        if (magic == 1 && n->type == LXB_DOM_NODE_TYPE_ATTRIBUTE) {
            JSValue empty, r;

            if (!JS_IsNull(val)) return attr_set_existing_value(ctx, this_val, val);
            empty = JS_NewStringLen(ctx, "", 0);
            CHECK(!JS_IsException(empty), "nodeValue: OOM spelling the empty string a null value acts as");
            r = attr_set_existing_value(ctx, this_val, empty);
            JS_FreeValue(ctx, empty);
            return r;
        }
        if (magic == 1)
            return JS_UNDEFINED;
        return JS_ThrowTypeError(ctx, "CharacterData.data set on a node that holds no character data");
    }
    cd = lxb_dom_interface_character_data(n);
    if (JS_IsNull(val))
        return node_cd_replace_data(ctx, n, 0, cd_units(cd->data.data, cd->data.length), "", 0);
    /* An unknown's shape becomes the text. */
    if (concolic_is(val)) {
        s = concolic_shape_c(val);
        return node_cd_replace_data(ctx, n, 0, cd_units(cd->data.data, cd->data.length), s ? s : "",
                               s ? strlen(s) : 0);
    }
    DCHECK(JS_IsString(val), "a CharacterData write reached the body unconverted — the IDL declaration is what "
                             "converts it, and running the page's toString from here is the drive-to-completion "
                             "the flow machinery exists to avoid");
    s = JS_ToCStringLen(ctx, &len, val);
    if (!s) return JS_EXCEPTION;
    r = node_cd_replace_data(ctx, n, 0, cd_units(cd->data.data, cd->data.length), s, len);
    JS_FreeCString(ctx, s);
    return r;
}

/* The length of the UTF-8 sequence that `c` starts. */
static size_t cd_seq_len(unsigned char c)
{
    return c < 0x80 ? 1 : (c < 0xE0 ? 2 : (c < 0xF0 ? 3 : 4));
}

/* §4.10's length and offsets are UTF-16 code units and Lexbor stores UTF-8. Every member converts through this
   and cd_byte_of. */
static uint32_t cd_units(const lxb_char_t *s, size_t len)
{
    uint32_t u = 0;
    size_t i = 0;

    while (i < len) {
        size_t adv = cd_seq_len(s[i]);
        if (i + adv > len) adv = len - i;   /* a truncated sequence counts as the bytes that are there */
        u += (adv == 4) ? 2 : 1;            /* a surrogate pair */
        i += adv;
    }
    return u;
}

/* The byte offset at which code unit `want` begins, at most `len`. An offset between the halves of a surrogate
   pair answers the end of the pair, since UTF-8 cannot hold half of one. */
static size_t cd_byte_of(const lxb_char_t *s, size_t len, uint32_t want)
{
    uint32_t u = 0;
    size_t i = 0;

    while (i < len && u < want) {
        size_t adv = cd_seq_len(s[i]);
        if (i + adv > len) adv = len - i;
        u += (adv == 4) ? 2 : 1;
        i += adv;
    }
    return i;
}

static JSValue js_cd_get_length(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    lxb_dom_character_data_t *cd;

    (void)magic;
    DCHECK(n != NULL && node_is_chardata(n),
           "CharacterData.length ran on a receiver that implements no CharacterData — " BRAND_SKIPPED);
    cd = lxb_dom_interface_character_data(n);
    return JS_NewInt32(ctx, (int)cd_units(cd->data.data, cd->data.length));
}

/* §4.13's update attributes from data, defined below. */
static void pi_update_attributes_from_data(JSContext *ctx, lxb_dom_node_t *n);

/* §4.10's replace data. `offset` and `count` are code units. dom_cow_set_text queues step 4's characterData
   record (mutation_observer_character_data). `pi_attrs_already_updated` is true only for §4.13's update data
   from attributes, which has just built the data from the attribute map; the exported entry passes false. */
static JSValue cd_replace_data(JSContext *ctx, lxb_dom_node_t *n, uint32_t offset, uint32_t count,
                               const char *data, size_t data_len, bool pi_attrs_already_updated);

JSValue node_cd_replace_data(JSContext *ctx, lxb_dom_node_t *n, uint32_t offset, uint32_t count,
                             const char *data, size_t data_len)
{
    return cd_replace_data(ctx, n, offset, count, data, data_len, /*piAttributesAlreadyUpdated*/false);
}

static JSValue cd_replace_data(JSContext *ctx, lxb_dom_node_t *n, uint32_t offset, uint32_t count,
                               const char *data, size_t data_len, bool pi_attrs_already_updated)
{
    lxb_dom_character_data_t *cd = lxb_dom_interface_character_data(n);
    const lxb_char_t *s = cd->data.data;
    size_t len = cd->data.length, a, b, out_len;
    uint32_t length = cd_units(s, len);
    char *out;

    if (offset > length)                                            /* step 2 */
        return JS_ThrowDOMException(ctx, "IndexSizeError",
                                    "the offset is past the end of the character data");
    if ((uint64_t)offset + count > length)                          /* step 3 */
        count = length - offset;
    a = cd_byte_of(s, len, offset);                                 /* steps 5 to 7 */
    b = cd_byte_of(s, len, offset + count);
    out_len = a + data_len + (len - b);
    out = lexbor_malloc(out_len + 1);
    CHECK(out != NULL, "CharacterData: OOM splicing a node's data — a dropped write is a document that "
                       "disagrees with the program that wrote it");
    memcpy(out, s, a);
    memcpy(out + a, data, data_len);
    memcpy(out + a + data_len, s + b, len - b);
    out[out_len] = 0;
    dom_cow_set_text(n, out, out_len);
    free(out);
    /* Steps 8 to 11. */
    range_replace_data_steps(ctx, n, offset, count, cd_units((const lxb_char_t *)data, data_len));
    /* Step 12. */
    if (!pi_attrs_already_updated && n->type == LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION)
        pi_update_attributes_from_data(ctx, n);
    /* Step 13. Setting a style element's text this way reaches no insertion or removal. */
    node_children_changed(ctx, n->parent);
    return JS_UNDEFINED;
}

/* The `unsigned long` arguments of §4.10 and §4.11. Web IDL's conversion passes an unknown through, and no body
   may coerce one itself, since ToNumber of an unknown aborts. An unknown is instead settled by
   core/idl_index_arg.h's elimination chain, which forks over each position it could be and leaves a number in
   every arm.

   `offset` ranges over length + 1 positions, because the end is a legal one; exhausting them is step 2's
   IndexSizeError. `count` ranges over length - offset + 1, because every larger count is clamped to one answer;
   exhausting them is step 3's clamp. The component leaves the meaning of exhaustion to its caller. */
#define CD_SUBSTRING_ALGORITHM "DOM §4.10 Interface CharacterData substringData(offset, count)"
#define CD_APPEND_ALGORITHM    "DOM §4.10 Interface CharacterData appendData(data)"
#define CD_INSERT_ALGORITHM    "DOM §4.10 Interface CharacterData insertData(offset, data)"
#define CD_DELETE_ALGORITHM    "DOM §4.10 Interface CharacterData deleteData(offset, count)"
#define CD_REPLACE_ALGORITHM   "DOM §4.10 Interface CharacterData replaceData(offset, count, data)"
#define CD_SPLIT_ALGORITHM     "DOM §4.11 Interface Text splitText(offset)"

/* One stage for each argument that can be unknown. The header holds one outstanding fork, so `count` needs its own:
   a re-entry that asked `offset` again would consume the arm chosen for `count`. appendData and insertData have no
   `count` and declare one stage. Each member has its own list, because a parked flow reports itself by it. */
#define CD_OP_STAGES(X) \
    X(CD_OP_OFFSET, "DOM §4.10 / §4.11: settling the `offset` operand") \
    X(CD_OP_COUNT,  "DOM §4.10: settling the `count` operand over the offset this call settled on")
enum { IDL_STEP_STAGE_BASE(CD_OP_STAGES) CD_OP_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CD_SUBSTRING_STEPS[] = {
    CD_SUBSTRING_ALGORITHM " substring data steps 1-2 (settling `offset`)",
    CD_SUBSTRING_ALGORITHM " substring data steps 3-4 (settling `count`, then the result)", NULL };
static const char *const CD_APPEND_STEPS[]    = { CD_APPEND_ALGORITHM " (replace data with length, 0, data)", NULL };
static const char *const CD_INSERT_STEPS[]    = { CD_INSERT_ALGORITHM " (replace data with offset, 0, data)", NULL };
static const char *const CD_DELETE_STEPS[]    = {
    CD_DELETE_ALGORITHM " replace data steps 1-2 (settling `offset`)",
    CD_DELETE_ALGORITHM " replace data steps 3-13 (settling `count`, then the splice)", NULL };
static const char *const CD_REPLACE_STEPS[]   = {
    CD_REPLACE_ALGORITHM " replace data steps 1-2 (settling `offset`)",
    CD_REPLACE_ALGORITHM " replace data steps 3-13 (settling `count`, then the splice)", NULL };

/* `off` comes first, as core/idl_index_arg.h requires of a state's first chain. `offset` is the settled value,
   which the `count` stage cannot compute again without asking its chain again. */
typedef struct {
    IdlIndexChain off;
    IdlIndexChain cnt;
    uint32_t      offset;
} CdIndexState;

static void cd_index_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    /* Nothing is owned: an IdlIndexChain holds no JSValue. */
    (void)ctx; (void)st; (void)v;
}

/* §4.10's substringData (magic 0), appendData (1), insertData (2), deleteData (3) and replaceData (4). */
static int js_cd_op(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                    JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    CdIndexState *st = state;
    const int magic = idl_step_magic(hdr);
    const char *algorithm = magic == 0 ? CD_SUBSTRING_ALGORITHM : magic == 1 ? CD_APPEND_ALGORITHM
                          : magic == 2 ? CD_INSERT_ALGORITHM    : magic == 3 ? CD_DELETE_ALGORITHM
                                                                : CD_REPLACE_ALGORITHM;
    lxb_dom_node_t *n = node_of(hdr->this_val);
    lxb_dom_character_data_t *cd;
    const bool has_count = (magic == 0 || magic == 3 || magic == 4);
    uint32_t length, offset, count = 0;
    const char *data = NULL;
    size_t data_len = 0;
    bool past_end = false;
    int rc;
    JSValue r;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == CD_OP_OFFSET || (hdr->stage == CD_OP_COUNT && has_count),
           "a §4.10 CharacterData method resumed into a stage its algorithm does not have — a member declares "
           "one stage per operand its IDL gives it that can be unknown external input, so the count stage "
           "belongs to the three that take a `count` and to no other");
    DCHECK(magic >= 0 && magic <= 4, "a CharacterData method was declared with a magic §4.10 does not name");
    if (!n || !node_is_chardata(n)) {
        JS_ThrowTypeError(ctx, "a CharacterData method ran on a node that holds no character data");
        return JS_STEP_ABRUPT;
    }
    cd = lxb_dom_interface_character_data(n);
    DCHECK(argc >= (magic == 1 ? 1 : magic == 4 ? 3 : 2),
           "a §4.10 CharacterData method reached its body with fewer arguments than its IDL declares, and "
           "every one of them is required — the declaration's own argument-count check is what should have "
           "refused the call");
    length = cd_units(cd->data.data, cd->data.length);                  /* step 1 */
    if (hdr->stage == CD_OP_OFFSET) {
        /* appendData replaces at the node's length. */
        if (magic == 1) {
            offset = length;
        } else if (concolic_is(argv[0])) {
            rc = idl_index_chain_run(ctx, hdr, &st->off, argv[0], length + 1, algorithm, &offset, &past_end);
            if (rc)
                return rc;
        } else {
            offset = idl_index_arg_known(ctx, argv[0], algorithm);
            past_end = offset > length;
        }
        if (past_end) {                                                 /* step 2 */
            JS_ThrowDOMException(ctx, "IndexSizeError", "the offset is past the end of the character data");
            return JS_STEP_ABRUPT;
        }
        st->offset = offset;
        /* A member without a `count` declares no second stage to rest at. */
        if (has_count)
            hdr->stage = CD_OP_COUNT;
    }
    offset = st->offset;
    /* The node's data cannot have changed since the offset was settled, because the flow ran nothing in between. */
    DCHECK(offset <= length,
           "a §4.10 CharacterData method resumed with a settled offset past the end of the node it settled it "
           "against — the offset was fixed by step 2 over this flow's own view of the data, so a longer offset "
           "than length means the node changed under a flow that ran nothing of its own between the two reads");
    if (has_count) {
        DCHECK(hdr->stage == CD_OP_COUNT,
               "a §4.10 CharacterData method reached its `count` question at the stage that settles `offset` — "
               "the two are separate stages precisely so a fork outstanding in one cannot be answered at the "
               "other's call site");
        past_end = false;
        if (concolic_is(argv[1])) {
            rc = idl_index_chain_run(ctx, hdr, &st->cnt, argv[1], length - offset + 1, algorithm,
                                     &count, &past_end);
            if (rc)
                return rc;
        } else {
            count = idl_index_arg_known(ctx, argv[1], algorithm);
            past_end = (uint64_t)offset + count > length;
        }
        if (past_end)                                                   /* step 3 */
            count = length - offset;
    }
    if (magic == 0) {                                                   /* substring data step 4 */
        size_t a = cd_byte_of(cd->data.data, cd->data.length, offset);
        size_t b = cd_byte_of(cd->data.data, cd->data.length, offset + count);

        *presult = JS_NewStringLen(ctx, (const char *)cd->data.data + a, b - a);
        return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    if (magic != 3) {                                               /* the three with a string argument */
        JSValueConst v = (magic == 1) ? argv[0] : (magic == 2 ? argv[1] : argv[2]);
        DCHECK(JS_IsString(v) || concolic_is(v),
               "a CharacterData splice reached the body with an unconverted operand — the IDL declaration is "
               "what converts it, and running the page's toString from here is the drive-to-completion the "
               "flow machinery exists to avoid");
        /* An unknown's shape becomes the text. */
        data = concolic_is(v) ? concolic_shape_c(v) : JS_ToCStringLen(ctx, &data_len, v);
        if (!data) return JS_STEP_ABRUPT;
        if (concolic_is(v)) data_len = strlen(data);
    } else {
        data = "";
        data_len = 0;
    }
    r = node_cd_replace_data(ctx, n, offset, count, data, data_len);
    if (magic != 3 && !concolic_is((magic == 1) ? argv[0] : (magic == 2 ? argv[1] : argv[2])))
        JS_FreeCString(ctx, data);
    if (JS_IsException(r)) {
        JS_FreeValue(ctx, r);
        return JS_STEP_ABRUPT;
    }
    *presult = r;
    return JS_STEP_DONE;
}

static const IdlStepDecl CD_SUBSTRING_STEP = {
    js_cd_op, sizeof(CdIndexState), cd_index_visit, NULL, CD_SUBSTRING_ALGORITHM, CD_SUBSTRING_STEPS, 0, NULL
};
static const IdlStepDecl CD_APPEND_STEP = {
    js_cd_op, sizeof(CdIndexState), cd_index_visit, NULL, CD_APPEND_ALGORITHM, CD_APPEND_STEPS, 0, NULL
};
static const IdlStepDecl CD_INSERT_STEP = {
    js_cd_op, sizeof(CdIndexState), cd_index_visit, NULL, CD_INSERT_ALGORITHM, CD_INSERT_STEPS, 0, NULL
};
static const IdlStepDecl CD_DELETE_STEP = {
    js_cd_op, sizeof(CdIndexState), cd_index_visit, NULL, CD_DELETE_ALGORITHM, CD_DELETE_STEPS, 0, NULL
};
static const IdlStepDecl CD_REPLACE_STEP = {
    js_cd_op, sizeof(CdIndexState), cd_index_visit, NULL, CD_REPLACE_ALGORITHM, CD_REPLACE_STEPS, 0, NULL
};

/* DOM §4.11's split a Text node, for splitText and for §5.6's insertNode. It is more than a substring and an
   insertion: the new node belongs to `node`'s document, and boundary points after the split move to it. Returns
   false with an exception pending, or true with the machine started. */
bool node_split_start(JSContext *ctx, JSStepHdr *hdr, NodeSplitState *s, lxb_dom_node_t *node, uint32_t offset,
                      int base, int after)
{
    lxb_dom_character_data_t *cd;
    lxb_dom_text_t *t;
    uint32_t length;
    size_t a, b;

    DCHECK(node != NULL && node->type == LXB_DOM_NODE_TYPE_TEXT,
           "§4.11's split was asked for something that is not a Text node — every caller checks the type, so "
           "reaching here means one of them stopped");
    DCHECK(s->node == NULL, "a second DOM §4.11 split was started on one state");
    cd = lxb_dom_interface_character_data(node);
    length = cd_units(cd->data.data, cd->data.length);                  /* step 1 */
    if (offset > length) {                                              /* step 2 */
        JS_ThrowDOMException(ctx, "IndexSizeError", "the split offset is past the end of the Text node");
        return false;
    }
    memset(s, 0, sizeof *s);
    s->in.nodes_js = JS_UNDEFINED;
    s->node = node;
    s->offset = offset;
    s->after = after;
    s->count = length - offset;                                         /* step 3 */
    a = cd_byte_of(cd->data.data, cd->data.length, offset);             /* step 4 */
    b = cd_byte_of(cd->data.data, cd->data.length, length);
    /* Step 5, in the node's document and not the running realm's. */
    t = lxb_dom_document_create_text_node(node->owner_document, cd->data.data + a, b - a);
    CHECK(t != NULL, "split a Text node: the Lexbor text allocation failed — half a split is a document that "
                     "disagrees with the program that wrote it");
    s->new_node = lxb_dom_interface_node(t);
    dom_cow_note_created(s->new_node);
    s->parent = node->parent;                                           /* step 6 */
    if (s->parent) {                                                    /* step 7.1 */
        node_insert_start(hdr, &s->in, s->new_node, s->parent, node->next, false, base + NODE_SPLIT_PHASE_IN_TAKE,
                          base + NODE_SPLIT_PHASE_TAIL);
        return true;
    }
    hdr->stage = base + NODE_SPLIT_PHASE_TAIL;
    return true;
}

int node_split_run(JSContext *ctx, JSStepHdr *hdr, NodeSplitState *s, int base)
{
    int phase = hdr->stage - base;
    JSValue r;

    DCHECK(s->node != NULL, "DOM §4.11's split was resumed before it was started");
    if (phase >= NODE_SPLIT_PHASE_IN_TAKE && phase < NODE_SPLIT_PHASE_IN_TAKE + NODE_INSERT_PHASE_N)
        return node_insert_run(ctx, hdr, &s->in, base + NODE_SPLIT_PHASE_IN_TAKE);
    DCHECK(phase == NODE_SPLIT_PHASE_TAIL, "DOM §4.11's split resumed outside the block its caller declared");
    if (s->parent) range_split_text_steps(ctx, s->node, s->new_node, s->offset);   /* steps 7.2 to 7.5 */
    /* Step 8. Steps 7.2 and 7.3 have already moved the boundary points it would clamp. */
    r = node_cd_replace_data(ctx, s->node, s->offset, s->count, "", 0);
    if (JS_IsException(r)) return JS_STEP_ABRUPT;
    JS_FreeValue(ctx, r);
    hdr->stage = s->after;                                              /* step 9 is the caller's */
    return JS_STEP_YIELD;
}

void node_split_visit(JSContext *ctx, NodeSplitState *s, JSStepVisit *v)
{
    node_insert_visit(ctx, &s->in, v);
}

const char *node_split_script_forbidden(int stage, int base)
{
    return node_insert_script_forbidden(stage, base + NODE_SPLIT_PHASE_IN_TAKE);
}

/* §4.11's splitText(offset). A step machine because an unknown offset forks and the insertion rests. */
#define CD_SPLIT_STAGES(X) \
    X(CD_SPLIT_OFFSET, CD_SPLIT_ALGORITHM " steps 1-6 (settling `offset`; the new node)") \
    NODE_SPLIT_ALGO_STAGES(X, CD_SPLIT, CD_SPLIT_ALGORITHM) \
    X(CD_SPLIT_RETURN, CD_SPLIT_ALGORITHM " step 9 (return new node)")
enum { IDL_STEP_STAGE_BASE(CD_SPLIT_STAGES) CD_SPLIT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CD_SPLIT_STEPS[] = { CD_SPLIT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    CdIndexState cd;
    NodeSplitState sp;
} CdSplitState;

static void cd_split_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    node_split_visit(ctx, &((CdSplitState *)st)->sp, v);
}

static const char *cd_split_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_split_script_forbidden(stage, CD_SPLIT_IN_TAKE);
}

static int js_text_split(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                         JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    CdSplitState *st = state;
    lxb_dom_node_t *n = node_of(hdr->this_val);
    uint32_t offset = 0, length;
    bool past_end = false;
    int rc;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    if (hdr->stage == CD_SPLIT_RETURN) {                                                 /* step 9 */
        *presult = node_wrap(ctx, st->sp.new_node);
        return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    if (hdr->stage != CD_SPLIT_OFFSET) return node_split_run(ctx, hdr, &st->sp, CD_SPLIT_IN_TAKE);
    if (!n || n->type != LXB_DOM_NODE_TYPE_TEXT) {
        JS_ThrowTypeError(ctx, "splitText ran on a node that is not a Text node");
        return JS_STEP_ABRUPT;
    }
    DCHECK(argc >= 1, "§4.11's `splitText` reached its body with no argument — its IDL argument is required, "
                      "so the declaration's own argument-count check is what should have refused the call");
    length = cd_units(lxb_dom_interface_character_data(n)->data.data,                     /* step 1 */
                      lxb_dom_interface_character_data(n)->data.length);
    if (concolic_is(argv[0])) {
        /* length + 1 positions, as for §4.10's `offset`. */
        rc = idl_index_chain_run(ctx, hdr, &st->cd.off, argv[0], length + 1, CD_SPLIT_ALGORITHM,
                                 &offset, &past_end);
        if (rc)
            return rc;
        if (past_end) {                                                                  /* step 2 */
            JS_ThrowDOMException(ctx, "IndexSizeError", "the split offset is past the end of the Text node");
            return JS_STEP_ABRUPT;
        }
    } else {
        offset = idl_index_arg_known(ctx, argv[0], CD_SPLIT_ALGORITHM);
    }
    if (!node_split_start(ctx, hdr, &st->sp, n, offset, CD_SPLIT_IN_TAKE, CD_SPLIT_RETURN)) return JS_STEP_ABRUPT;
    return JS_STEP_YIELD;
}

static const IdlStepDecl CD_SPLIT_STEP = {
    js_text_split, sizeof(CdSplitState), cd_split_visit, NULL, CD_SPLIT_ALGORITHM, CD_SPLIT_STEPS, 0, NULL,
    .script_forbidden = cd_split_script_forbidden
};

/* §4.11's `wholeText`: the data of this node and of the Text siblings contiguous with it. */
static JSValue js_text_whole(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val), *first, *p;
    char *buf = NULL;
    size_t len = 0, cap = 0;
    JSValue r;

    (void)magic;
    if (!n || n->type != LXB_DOM_NODE_TYPE_TEXT)
        return JS_ThrowTypeError(ctx, "wholeText read on a node that is not a Text node");
    for (first = n; first->prev && first->prev->type == LXB_DOM_NODE_TYPE_TEXT; first = first->prev)
        ;
    for (p = first; p && p->type == LXB_DOM_NODE_TYPE_TEXT; p = p->next) {
        lxb_dom_character_data_t *cd = lxb_dom_interface_character_data(p);
        if (len + cd->data.length > cap) {
            size_t want = cap ? cap * 2 : 64;
            char *nb;
            while (want < len + cd->data.length) want *= 2;
            nb = lexbor_realloc(buf, want);
            CHECK(nb != NULL, "wholeText's buffer could not grow");
            buf = nb;
            cap = want;
        }
        memcpy(buf + len, cd->data.data, cd->data.length);
        len += cd->data.length;
    }
    r = JS_NewStringLen(ctx, buf ? buf : "", len);
    free(buf);
    return r;
}

/* §4.13's `target`. */
static JSValue js_pi_target(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    lxb_dom_processing_instruction_t *pi;

    (void)magic;
    if (!n || n->type != LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION)
        return JS_ThrowTypeError(ctx, "target read on a node that is not a ProcessingInstruction");
    pi = lxb_dom_interface_processing_instruction(n);
    return JS_NewStringLen(ctx, (const char *)pi->target.data, pi->target.length);
}

/* DOM §4.13 "Interface ProcessingInstruction"'s attribute map, the state of its seven attribute members. It is
   no view of the node's data: `setAttribute("0", "x")` is legal and does not parse back out of the data it
   writes.

   It is stored on the wrapper under a private symbol, so a flow's delta captures it, as an array of name,
   value, name, value, which keeps insertion order where an object would sort a key like `0` first. A value is
   the page's own JSValue, so an unknown keeps its provenance; a name is a string.

   An absent slot means the map parsed from the node's current data, which is what every node starts with
   (initialize a ProcessingInstruction step 5) and returns to when its data is replaced (§4.10 step 12). So
   nothing has to be stored for a node the parser made. */

#define PI_ATTRS_SLOT_FLAGS (JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE)

/* One symbol per agent, from node_init to node_free. */
static JSValue g_pi_attrs_key = JS_UNDEFINED;
static JSAtom  g_atom_pi_attrs = JS_ATOM_NULL;

/* The receiver, or NULL with a TypeError pending. */
static lxb_dom_node_t *pi_receiver(JSContext *ctx, JSValueConst this_val)
{
    lxb_dom_node_t *n = node_of(this_val);

    if (!n || n->type != LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION) {
        JS_ThrowTypeError(ctx, "a ProcessingInstruction member was called on a node that is not one");
        return NULL;
    }
    return n;
}

/* The stored map, owned, or JS_UNDEFINED where the slot is absent. It wraps no node: one without a wrapper has
   no slot. */
static JSValue pi_attrs_stored(JSContext *ctx, const lxb_dom_node_t *n)
{
    JSValueConst wrap = node_wrap_peek(n);
    JSValue v;

    DCHECK(g_atom_pi_attrs != JS_ATOM_NULL,
           "a processing instruction's attribute map was asked for before node_init minted its slot key");
    if (!JS_IsObject(wrap)) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &v, wrap, g_atom_pi_attrs) <= 0) return JS_UNDEFINED;
    DCHECK(JS_IsArray(v), "a processing instruction's attribute-map slot holds something that is not the "
                          "name/value array — the slot is written by this component and by nothing else");
    return v;
}

/* §4.13's update attributes from data, steps 1 to 4, returning the map. Data that does not parse gives an empty
   one. */
static JSValue pi_attrs_derive(JSContext *ctx, const lxb_dom_node_t *n)
{
    const lxb_dom_character_data_t *cd = lxb_dom_interface_character_data((lxb_dom_node_t *)n);
    const char *s = (const char *)cd->data.data;
    XmlPseudoAttrs a;
    JSValue arr = JS_NewArray(ctx);
    uint32_t k = 0;
    size_t i;

    CHECK(!JS_IsException(arr), "a processing instruction's attribute map could not be allocated");
    memset(&a, 0, sizeof a);
    /* xml_pseudo_attr_parse needs a valid pointer even for no bytes. */
    if (xml_pseudo_attr_parse(s ? s : "", cd->data.length, &a) == XML_PSEUDO_OK) {
        for (i = 0; i < a.n; i++) {
            JS_DefinePropertyValueUint32(ctx, arr, k++, JS_NewStringLen(ctx, a.items[i].name, a.items[i].name_len),
                                         JS_PROP_C_W_E);
            JS_DefinePropertyValueUint32(ctx, arr, k++, JS_NewStringLen(ctx, a.items[i].value, a.items[i].value_len),
                                         JS_PROP_C_W_E);
        }
    }
    xml_pseudo_attrs_free(&a);
    return arr;
}

/* The node's map, stored or derived. Owned. */
static JSValue pi_attrs_read(JSContext *ctx, const lxb_dom_node_t *n)
{
    JSValue v = pi_attrs_stored(ctx, n);

    if (!JS_IsUndefined(v)) return v;
    return pi_attrs_derive(ctx, n);
}

/* Stores the map. Takes `arr`. */
static void pi_attrs_store(JSContext *ctx, lxb_dom_node_t *n, JSValue arr)
{
    JSValue wrap = node_wrap(ctx, n);

    DCHECK(g_atom_pi_attrs != JS_ATOM_NULL,
           "a processing instruction's attribute map was written before node_init minted its slot key");
    CHECK(JS_IsObject(wrap), "a processing instruction could not be wrapped to carry its §4.13 attribute map — "
                             "a dropped map is a node whose getAttribute disagrees with the setAttribute that "
                             "just ran on it");
    JS_DefinePropertyValue(ctx, wrap, g_atom_pi_attrs, arr, PI_ATTRS_SLOT_FLAGS);
    JS_FreeValue(ctx, wrap);
}

/* §4.13's update attributes from data for a node whose data has been replaced: the slot goes, and the map is
   again the one parsed from the data. */
static void pi_update_attributes_from_data(JSContext *ctx, lxb_dom_node_t *n)
{
    JSValueConst wrap = node_wrap_peek(n);

    DCHECK(n->type == LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION,
           "§4.13's update attributes from data was run on a node that is not a ProcessingInstruction");
    if (!JS_IsObject(wrap)) return;
    JS_DeleteProperty(ctx, wrap, g_atom_pi_attrs, 0);
}

/* Stores an empty map on a clone.

   Named residual. Not covered: §4.4's clone a single node step 5, which updates a processing instruction's
   attributes from the data it copied. Next diff builds: the deletion of this function, since an absent slot already
   means that map. Absence shows as: `pi.cloneNode().getAttributeNames()` is empty where the original's is not. */
static void pi_attrs_note_cloned(JSContext *ctx, lxb_dom_node_t *copy)
{
    JSValue arr;

    if (copy == NULL || copy->type != LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION) return;
    arr = JS_NewArray(ctx);
    CHECK(!JS_IsException(arr), "a cloned processing instruction's empty §4.13 attribute map could not be "
                                "allocated");
    pi_attrs_store(ctx, copy, arr);
}

/* The index of `name` in the array, or -1. */
static int pi_attrs_find(JSContext *ctx, JSValueConst arr, const char *name, size_t name_len)
{
    int64_t len = 0, i;

    if (JS_GetLength(ctx, arr, &len) < 0) return -1;
    for (i = 0; i + 1 < len; i += 2) {
        JSValue k = JS_GetPropertyUint32(ctx, arr, (uint32_t)i);
        size_t kl = 0;
        const char *ks = JS_ToCStringLen(ctx, &kl, k);
        bool hit;

        JS_FreeValue(ctx, k);
        if (!ks) return -1;
        hit = (kl == name_len && memcmp(ks, name, name_len) == 0);
        JS_FreeCString(ctx, ks);
        if (hit) return (int)i;
    }
    return -1;
}

/* Removes the pair at `at`, keeping the order of the others. */
static void pi_attrs_splice_out(JSContext *ctx, JSValueConst arr, int at)
{
    int64_t len = 0, i;

    if (JS_GetLength(ctx, arr, &len) < 0) return;
    DCHECK(at >= 0 && (int64_t)at + 2 <= len,
           "§4.13's attribute map was asked to remove a pair that is not in it");
    for (i = at; i + 2 < len; i++)
        JS_DefinePropertyValueUint32(ctx, arr, (uint32_t)i, JS_GetPropertyUint32(ctx, arr, (uint32_t)(i + 2)),
                                     JS_PROP_C_W_E);
    JS_SetPropertyStr(ctx, arr, "length", JS_NewInt32(ctx, (int)(len - 2)));
}

/* An attribute value's bytes for the node's data, or an unknown's shape. NULL with an exception pending on
   failure; free with JS_FreeCString. */
static const char *pi_attr_value_bytes(JSContext *ctx, JSValueConst v, size_t *len)
{
    if (concolic_is(v)) {
        const char *s = concolic_name_cstr(ctx, v);
        *len = s ? strlen(s) : 0;
        return s;
    }
    return JS_ToCStringLen(ctx, len, v);
}

/* §4.13's update data from attributes. `&` is escaped first, so that the ampersands of the other escapes are
   not escaped again. Step 3 passes true to replace data, which would otherwise derive the map from this data. */
static void pi_update_data_from_attributes(JSContext *ctx, lxb_dom_node_t *n, JSValueConst arr)
{
    int64_t len = 0, i;
    char *out = NULL;
    size_t out_len = 0, out_cap = 0;
    lxb_dom_character_data_t *cd = lxb_dom_interface_character_data(n);

    if (JS_GetLength(ctx, arr, &len) < 0) return;
    for (i = 0; i + 1 < len; i += 2) {
        JSValue kv = JS_GetPropertyUint32(ctx, arr, (uint32_t)i);
        JSValue vv = JS_GetPropertyUint32(ctx, arr, (uint32_t)(i + 1));
        size_t kl = 0, vl = 0, j, want;
        const char *ks = JS_ToCStringLen(ctx, &kl, kv);
        const char *vs = ks ? pi_attr_value_bytes(ctx, vv, &vl) : NULL;

        JS_FreeValue(ctx, kv);
        JS_FreeValue(ctx, vv);
        if (!ks || !vs) { if (ks) JS_FreeCString(ctx, ks); free(out); return; }
        /* Room for the longest escape of every byte. */
        want = out_len + kl + vl * 6 + 4;
        if (want > out_cap) {
            char *nb = (char *)lexbor_realloc(out, want + 1);
            CHECK(nb != NULL, "OOM building a processing instruction's data from its §4.13 attribute map — a "
                              "dropped write is a node whose data disagrees with the map that produced it");
            out = nb;
            out_cap = want;
        }
        if (out_len) out[out_len++] = ' ';
        memcpy(out + out_len, ks, kl); out_len += kl;
        out[out_len++] = '=';
        out[out_len++] = '"';
        for (j = 0; j < vl; j++) {
            switch (vs[j]) {
            case '&':  memcpy(out + out_len, "&amp;",  5); out_len += 5; break;
            case '<':  memcpy(out + out_len, "&lt;",   4); out_len += 4; break;
            case '>':  memcpy(out + out_len, "&gt;",   4); out_len += 4; break;
            case '"':  memcpy(out + out_len, "&quot;", 6); out_len += 6; break;
            default:   out[out_len++] = vs[j]; break;
            }
        }
        out[out_len++] = '"';
        JS_FreeCString(ctx, ks);
        JS_FreeCString(ctx, vs);
    }
    {
        JSValue r = cd_replace_data(ctx, n, 0, cd_units(cd->data.data, cd->data.length),
                                    out ? out : "", out_len, /*piAttributesAlreadyUpdated*/true);
        JS_FreeValue(ctx, r);
    }
    free(out);
}

/* §4.13's hasAttributes (magic 0), getAttributeNames (1), getAttribute (2) and hasAttribute (3). */
static JSValue js_pi_attr_read(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *n = pi_receiver(ctx, this_val);
    JSValue arr, r;
    const char *name = NULL;
    int64_t len = 0;
    int at;

    if (!n) return JS_EXCEPTION;
    arr = pi_attrs_read(ctx, n);
    if (magic == 0) {
        JS_GetLength(ctx, arr, &len);
        JS_FreeValue(ctx, arr);
        return JS_NewBool(ctx, len != 0);
    }
    if (magic == 1) {
        int64_t i;
        uint32_t k = 0;
        r = JS_NewArray(ctx);
        JS_GetLength(ctx, arr, &len);
        for (i = 0; i + 1 < len; i += 2)
            JS_DefinePropertyValueUint32(ctx, r, k++, JS_GetPropertyUint32(ctx, arr, (uint32_t)i), JS_PROP_C_W_E);
        JS_FreeValue(ctx, arr);
        return r;
    }
    /* An unknown name is looked up by its shape. */
    DCHECK(argc >= 1, "§4.13's getAttribute/hasAttribute reached its body with no name — both declare a "
                      "REQUIRED DOMString, so Web IDL §3.6 Overload resolution algorithm's arity check has "
                      "already thrown for a call that passed none");
    name = concolic_name_cstr(ctx, argv[0]);
    if (!name) { JS_FreeValue(ctx, arr); return JS_EXCEPTION; }
    at = pi_attrs_find(ctx, arr, name, strlen(name));
    JS_FreeCString(ctx, name);
    if (magic == 3) {
        JS_FreeValue(ctx, arr);
        return JS_NewBool(ctx, at >= 0);
    }
    DCHECK(magic == 2, "a §4.13 attribute-map read was declared with a magic this file does not name");
    r = (at >= 0) ? JS_GetPropertyUint32(ctx, arr, (uint32_t)(at + 1)) : JS_NULL;
    JS_FreeValue(ctx, arr);
    return r;
}

/* §4.13's setAttribute (magic 0), removeAttribute (1) and toggleAttribute (2). Each ends in update data from
   attributes. */
static JSValue js_pi_attr_write(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *n = pi_receiver(ctx, this_val);
    const char *name;
    size_t name_len;
    JSValue arr;
    int at;
    JSValue r = JS_UNDEFINED;

    if (!n) return JS_EXCEPTION;
    DCHECK(argc >= 1, "a §4.13 attribute-map write reached its body with no name — every one of the three "
                      "declares a REQUIRED DOMString first, so the arity check has already thrown");
    DCHECK(magic != 0 || argc >= 2, "§4.13's setAttribute reached its body with no value — its IDL is "
                                    "`setAttribute(DOMString name, DOMString value)` and both are required");
    name = concolic_name_cstr(ctx, argv[0]);
    if (!name) return JS_EXCEPTION;
    name_len = strlen(name);
    /* Step 1 of setAttribute and toggleAttribute; removeAttribute has no such check. An attribute's local name
       is stricter than an element's (§1.4). */
    if (magic != 1 && !dom_valid_attribute_local_name(name, name_len)) {
        JS_FreeCString(ctx, name);
        return JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                    "a processing instruction attribute name must be a valid attribute local "
                                    "name");
    }
    arr = pi_attrs_read(ctx, n);
    at = pi_attrs_find(ctx, arr, name, name_len);
    switch (magic) {
    case 0: {
        /* An existing name keeps its position. */
        JSValue v = JS_DupValue(ctx, argv[1]);
        if (at >= 0) {
            JS_DefinePropertyValueUint32(ctx, arr, (uint32_t)(at + 1), v, JS_PROP_C_W_E);
        } else {
            int64_t len = 0;
            JS_GetLength(ctx, arr, &len);
            JS_DefinePropertyValueUint32(ctx, arr, (uint32_t)len, JS_NewStringLen(ctx, name, name_len), JS_PROP_C_W_E);
            JS_DefinePropertyValueUint32(ctx, arr, (uint32_t)(len + 1), v, JS_PROP_C_W_E);
        }
        break;
    }
    case 1:
        /* The data is written even when the name was not there. */
        if (at >= 0) pi_attrs_splice_out(ctx, arr, at);
        break;
    default:
        DCHECK(magic == 2, "a §4.13 attribute-map write was declared with a magic this file does not name");
        {
            /* Steps 3 to 5. */
            bool given = (argc > 1 && !JS_IsUndefined(argv[1]));
            bool force = given && JS_ToBool(ctx, argv[1]);

            if (at < 0) {
                if (!given || force) {
                    int64_t len = 0;
                    JS_GetLength(ctx, arr, &len);
                    JS_DefinePropertyValueUint32(ctx, arr, (uint32_t)len, JS_NewStringLen(ctx, name, name_len),
                                                 JS_PROP_C_W_E);
                    JS_DefinePropertyValueUint32(ctx, arr, (uint32_t)(len + 1), JS_NewStringLen(ctx, "", 0),
                                                 JS_PROP_C_W_E);
                    r = JS_TRUE;
                    break;
                }
                /* step 3.2 */
                JS_FreeCString(ctx, name);
                JS_FreeValue(ctx, arr);
                return JS_FALSE;
            }
            if (!given || !force) {
                pi_attrs_splice_out(ctx, arr, at);
                r = JS_FALSE;
                break;
            }
            /* step 5 */
            JS_FreeCString(ctx, name);
            JS_FreeValue(ctx, arr);
            return JS_TRUE;
        }
    }
    JS_FreeCString(ctx, name);
    pi_attrs_store(ctx, n, JS_DupValue(ctx, arr));
    pi_update_data_from_attributes(ctx, n, arr);
    JS_FreeValue(ctx, arr);
    return r;
}

/* DOM §4.13's create a processing instruction node, for the constructor and for §4.5's
   createProcessingInstruction (node.h). */
JSValue node_pi_create(JSContext *ctx, lxb_dom_document_t *document,
                       const char *target, size_t tlen, const char *data, size_t dlen)
{
    return node_pi_create_decided(ctx, document, target, tlen, data, dlen, false, false);
}

JSValue node_pi_create_decided(JSContext *ctx, lxb_dom_document_t *document, const char *target, size_t tlen,
                               const char *data, size_t dlen, bool target_decided, bool data_decided)
{
    lxb_dom_processing_instruction_t *pi;
    lxb_dom_node_t *made;

    DCHECK(document != NULL, "§4.13's create-a-processing-instruction-node was given no document — its own "
                             "step 1 creates the node IN one, and both callers hold a document before they "
                             "reach here");
    DCHECK(target != NULL && data != NULL,
           "§4.13's create-a-processing-instruction-node was given a null string — both are required "
           "DOMStrings the CALLER has already read, so a null is this engine's own missing read and not a "
           "value the page supplied");
    /* Initialize step 1. The target is an XML 1.0 §2.3 Name, which is stricter than §1.4's local names and
       allows a colon. */
    if (!target_decided && !xml_name_is_name(target, tlen))
        return JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                    "a processing instruction target must match the XML Name production");
    /* Step 2, over the length, since the data may hold U+0000. */
    if (!data_decided && dlen >= 2 && memmem(data, dlen, "?>", 2) != NULL)
        return JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                    "a processing instruction cannot contain \"?>\"");
    /* Steps 3 and 4. */
    pi = lxb_dom_document_create_processing_instruction(document, (const lxb_char_t *)target, tlen,
                                                        (const lxb_char_t *)data, dlen);
    CHECK(pi != NULL, "§4.13's create-a-processing-instruction-node: the Lexbor node allocation failed — "
                      "handing back a null the page cannot tell from a node it never asked for is not an "
                      "option");
    made = lxb_dom_interface_node(pi);
    /* Step 5 is the absent slot. */
    dom_cow_note_created(made);   /* this flow made it */
    return node_wrap(ctx, made);
}

/* §4.4's algorithms over a tree. None recurses: the page chooses the depth, so each is a cursor walk. */

/* DOM §1.1 "Trees"' root, which for a node in a shadow tree is the shadow root. */
lxb_dom_node_t *node_root(lxb_dom_node_t *n)
{
    while (n->parent) n = n->parent;
    return n;
}

/* DOM §4.2.2 "Shadow tree": whether the node's shadow-including root is a document. */
bool node_is_connected(const lxb_dom_node_t *n)
{
    return n && shadow_root_shadow_including_root((lxb_dom_node_t *)n)->type == LXB_DOM_NODE_TYPE_DOCUMENT;
}

/* DOM §1.1's inclusive ancestor. */
bool node_is_inclusive_ancestor(const lxb_dom_node_t *a, const lxb_dom_node_t *b)
{
    for (; b; b = b->parent)
        if (b == a) return true;
    return false;
}

/* The next node in tree order within the subtree of `root`, or NULL. The test for `root` comes before the one
   for a sibling: a root with a next sibling would otherwise let the walk out of its subtree and on to the end
   of the document. */
lxb_dom_node_t *node_next_in(lxb_dom_node_t *n, lxb_dom_node_t *root)
{
    if (n->first_child) return n->first_child;
    while (n != root) {
        if (n->next) return n->next;
        n = n->parent;
        if (!n) return NULL;
    }
    return NULL;
}

/* The previous node in tree order within the subtree of `root`, or NULL. */
lxb_dom_node_t *node_prev_in(lxb_dom_node_t *n, lxb_dom_node_t *root)
{
    if (n == root) return NULL;
    if (n->prev) {
        n = n->prev;
        while (n->last_child) n = n->last_child;
        return n;
    }
    return n->parent;
}

/* §4.4's length, in UTF-16 code units for character data, so that it agrees with every offset of §5. */
uint32_t node_length(const lxb_dom_node_t *n)
{
    const lxb_dom_node_t *c;
    uint32_t k = 0;

    DCHECK(n != NULL, "§4.4's length was asked of no node");
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE) return 0;
    if (n->type == LXB_DOM_NODE_TYPE_TEXT || n->type == LXB_DOM_NODE_TYPE_COMMENT ||
        n->type == LXB_DOM_NODE_TYPE_CDATA_SECTION ||
        n->type == LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION) {
        const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)n;
        return cd_units(cd->data.data, cd->data.length);
    }
    for (c = n->first_child; c; c = c->next) k++;
    return k;
}

/* The byte at which code unit `units` of a character data node begins, for §5's algorithms. */
size_t node_cd_byte_of(const lxb_dom_node_t *n, uint32_t units)
{
    const lxb_dom_character_data_t *cd;

    DCHECK(n != NULL && (n->type == LXB_DOM_NODE_TYPE_TEXT || n->type == LXB_DOM_NODE_TYPE_COMMENT ||
                         n->type == LXB_DOM_NODE_TYPE_CDATA_SECTION ||
                         n->type == LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION),
           "§4.10's byte offset was asked of a node that holds no character data");
    cd = (const lxb_dom_character_data_t *)n;
    return cd_byte_of(cd->data.data, cd->data.length, units);
}

/* DOM §1.1 Trees' index — how many siblings precede this node. */
uint32_t node_index(const lxb_dom_node_t *n)
{
    const lxb_dom_node_t *c;
    uint32_t k = 0;

    DCHECK(n != NULL, "DOM §1.1 Trees' index was asked of no node");
    for (c = n->prev; c; c = c->prev) k++;
    return k;
}

/* §4.4's `isConnected` (magic 0), `ownerDocument` (1), `parentElement` (2) and `baseURI` (3). */
static JSValue js_node_facts(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);

    DCHECK(n != NULL, "a Node attribute ran on a receiver that implements no Node — " BRAND_SKIPPED);
    switch (magic) {
    case 0:
        return JS_NewBool(ctx, node_is_connected(n));
    case 1:
        if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) return JS_NULL;
        return node_wrap(ctx, lxb_dom_interface_node(n->owner_document));
    case 2:
        return (n->parent && n->parent->type == LXB_DOM_NODE_TYPE_ELEMENT) ? node_wrap(ctx, n->parent) : JS_NULL;
    default:
        /* The base URL of the node's own document (HTML §2.4.3 "Document base URLs"), which is neither the
           running realm's nor the document's address. */
        DCHECK(magic == 3, "a Node fact was declared with a magic this table does not name");
        return JS_NewString(ctx, document_base_url_of(n->owner_document));
    }
}

/* §4.4's hasChildNodes (magic 0), isSameNode (1) and contains (2). */
static JSValue js_node_predicates(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    lxb_dom_node_t *other;

    DCHECK(n != NULL, "a Node predicate ran on a receiver that implements no Node — its declaration states "
                      "idl_this_iface(node_is_value), so §3.7 step 3 refuses that receiver first");
    if (magic == 0) return JS_NewBool(ctx, n->first_child != NULL);
    DCHECK(argc == 1, "a §4.4 `Node?` predicate reached its body without its declared argument — the position "
                      "is not optional, so §3.6 Overload resolution algorithm's step 5 arity TypeError stands "
                      "in front of this body");
    DCHECK(JS_IsNull(argv[0]) || node_of(argv[0]) != NULL,
           "a `Node?` predicate's argument reached the body as neither the IDL null nor a node — Web IDL "
           "§3.2.20 Nullable types is what makes null and undefined the IDL null and §3.2.15 Interface types "
           "step 2 is what refuses everything else, both at the declaration");
    other = node_of(argv[0]);
    if (magic == 1) return JS_NewBool(ctx, other == n);
    DCHECK(magic == 2, "a Node predicate was declared with a magic this table does not name");
    return JS_NewBool(ctx, other && node_is_inclusive_ancestor(n, other));
}

/* §4.4's equals, for one pair of nodes without their children.

   Named residual. Not covered: a doctype's name and identifiers, a processing instruction's target, and an
   Attr's name and value, which are not compared. Next diff builds: those rows of the comparison. Absence shows
   as: two different doctypes answering true to isEqualNode. */
static bool node_shallow_equal(lxb_dom_node_t *a, lxb_dom_node_t *b)
{
    size_t la = 0, lb = 0;
    const lxb_char_t *na, *nb;

    if (a->type != b->type) return false;
    if (a->ns != b->ns) return false;
    if (node_is_chardata(a)) {
        lxb_dom_character_data_t *ca = lxb_dom_interface_character_data(a);
        lxb_dom_character_data_t *cb = lxb_dom_interface_character_data(b);
        return ca->data.length == cb->data.length &&
               memcmp(ca->data.data, cb->data.data, ca->data.length) == 0;
    }
    if (a->type != LXB_DOM_NODE_TYPE_ELEMENT)
        return true;

    na = lxb_dom_element_qualified_name(lxb_dom_interface_element(a), &la);
    nb = lxb_dom_element_qualified_name(lxb_dom_interface_element(b), &lb);
    if (la != lb || (la && memcmp(na, nb, la) != 0)) return false;

    /* Every attribute of `a` is on `b` with the same value, in any order. */
    {
        lxb_dom_attr_t *at;
        size_t ca = 0, cb = 0;
        for (at = lxb_dom_interface_element(a)->first_attr; at; at = at->next) ca++;
        for (at = lxb_dom_interface_element(b)->first_attr; at; at = at->next) cb++;
        if (ca != cb) return false;
        for (at = lxb_dom_interface_element(a)->first_attr; at; at = at->next) {
            size_t kn = 0, vn = 0, ovn = 0;
            const lxb_char_t *k = lxb_dom_attr_qualified_name(at, &kn);
            const lxb_char_t *v = lxb_dom_attr_value(at, &vn);
            const lxb_char_t *ov = lxb_dom_element_get_attribute(lxb_dom_interface_element(b), k, kn, &ovn);
            if (!ov) return false;
            if (vn != ovn || (vn && memcmp(v, ov, vn) != 0)) return false;
        }
    }
    return true;
}

/* §4.4's isEqualNode, a step machine that compares one pair of nodes per step, because the trees are as large
   as the page makes them. */
#define NODE_EQUAL_STAGES(X) \
    X(NODE_EQ_NONNULL, "DOM §4.4 isEqualNode (otherNode is non-null)") \
    X(NODE_EQ_PAIR,    "DOM §4.4 equals conditions 1-4 at one node pair, then condition 5's pair at the " \
                       "identical index")
enum { IDL_STEP_STAGE_BASE(NODE_EQUAL_STAGES) NODE_EQUAL_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_EQUAL_STEPS[] = { NODE_EQUAL_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    lxb_dom_node_t *a, *b, *ra, *rb;   /* the two cursors, and the roots that bound them */
    bool result;
} NodeEqualState;

static void node_equal_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    /* Nothing is owned: the cursors are nodes of the document. */
    (void)ctx; (void)st; (void)v;
}

static int js_node_is_equal(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeEqualState *s = st;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    if (hdr->stage == NODE_EQ_NONNULL) {
        hdr->stage = NODE_EQ_PAIR;
        s->a = node_of(hdr->this_val);
        DCHECK(argc == 1, "isEqualNode reached its body without its declared argument — `Node? otherNode` is "
                          "not optional, so §3.6 Overload resolution algorithm's step 5 arity TypeError is "
                          "what a zero-argument call gets");
        DCHECK(JS_IsNull(argv[0]) || node_of(argv[0]) != NULL,
               "isEqualNode's `Node? otherNode` reached the body as neither the IDL null nor a node — this "
               "body cannot tell that apart from `not equal`, which is why the refusal is the declaration's: "
               "Web IDL §3.2.15 Interface types step 2 under §3.2.20 Nullable types");
        s->b = node_of(argv[0]);
        s->ra = s->a; s->rb = s->b;
        if (!s->a || !s->b) { *presult = JS_FALSE; return JS_STEP_DONE; }
    }
    DCHECK(hdr->stage == NODE_EQ_PAIR, "isEqualNode resumed into a stage §4.4 does not have");
    if (!node_shallow_equal(s->a, s->b)) { *presult = JS_FALSE; return JS_STEP_DONE; }
    /* Compared here so that neither cursor runs past the end of the other's children. */
    {
        lxb_dom_node_t *ca = s->a->first_child, *cb = s->b->first_child;
        while (ca && cb) { ca = ca->next; cb = cb->next; }
        if (ca || cb) { *presult = JS_FALSE; return JS_STEP_DONE; }
    }
    s->a = node_next_in(s->a, s->ra);
    s->b = node_next_in(s->b, s->rb);
    if (!s->a || !s->b) {
        *presult = JS_NewBool(ctx, s->a == NULL && s->b == NULL);
        return JS_STEP_DONE;
    }
    return JS_STEP_YIELD;
}

static const IdlStepDecl NODE_EQUAL_STEP = {
    js_node_is_equal, sizeof(NodeEqualState), node_equal_visit, NULL,
    "DOM §4.4 Node.isEqualNode (over the `equals` concept)", NODE_EQUAL_STEPS
};

/* §4.4's compareDocumentPosition. */
enum {
    NODE_POS_DISCONNECTED = 0x01, NODE_POS_PRECEDING = 0x02, NODE_POS_FOLLOWING = 0x04,
    NODE_POS_CONTAINS = 0x08, NODE_POS_CONTAINED_BY = 0x10, NODE_POS_IMPLEMENTATION_SPECIFIC = 0x20,
};

/* A step machine of up to five walks, each a step per node, over one cursor. */
typedef struct {
    lxb_dom_node_t *a, *b;      /* §4.4's node2, which is `this`, and node1, which is `other` */
    lxb_dom_node_t *ra, *rb;    /* their roots */
    lxb_dom_node_t *p;          /* the running stage's cursor */
} NodePosState;

static void node_pos_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    /* Nothing is owned: every field is a node of the document. */
    (void)ctx; (void)st; (void)v;
}

/* Named residual. Not covered: §4.4's steps 4 and 5, for an Attr, which is compared as a node without a parent.
   Next diff builds: attr1 and attr2, and the element each stands for. Absence shows as:
   `attr.compareDocumentPosition(el)` answering disconnected for the attribute's own element. */
#define NODE_POS_STAGES(X) \
    X(NODEPOS_SAME,       "DOM §4.4 steps 1-3 (this is other → zero; node1 is other and node2 is this)") \
    X(NODEPOS_ROOT2,      "DOM §4.4 step 6 (node2's root: one ancestor per step)") \
    X(NODEPOS_ROOT1,      "DOM §4.4 step 6 (node1's root, then the DISCONNECTED answer when the two roots " \
                          "differ)") \
    X(NODEPOS_ANCESTOR,   "DOM §4.4 step 7 (node1 is an ancestor of node2: one ancestor per step)") \
    X(NODEPOS_DESCENDANT, "DOM §4.4 step 8 (node1 is a descendant of node2: one ancestor per step)") \
    X(NODEPOS_ORDER,      "DOM §4.4 steps 9-10 (which of the two the shared root's tree order reaches first)")
enum { IDL_STEP_STAGE_BASE(NODE_POS_STAGES) NODE_POS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_POS_STEPS[] = { NODE_POS_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_node_compare_position(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                    JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodePosState *s = st;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);

    switch (hdr->stage) {
    case NODEPOS_SAME:
        s->a = node_of(hdr->this_val);
        DCHECK(argc == 1, "compareDocumentPosition reached its body without its declared argument — `Node "
                          "other` is not optional, so §3.6 Overload resolution algorithm's step 5 arity "
                          "TypeError is what a zero-argument call gets");
        s->b = node_of(argv[0]);
        DCHECK(s->b != NULL, "compareDocumentPosition's `Node other` reached the body as something that is not "
                             "a node — the declaration's IDL_INTERFACE position and its "
                             "idl_iface_brand(node_class_id()) are what make that a TypeError before step 1");
        if (!s->a) {
            JS_ThrowTypeError(ctx, "compareDocumentPosition called on something that is not a Node");
            return JS_STEP_ABRUPT;
        }
        if (s->a == s->b) { *presult = JS_NewInt32(ctx, 0); return JS_STEP_DONE; }   /* step 1 */
        s->p = s->a;                 /* step 2 */
        hdr->stage = NODEPOS_ROOT2;
        return JS_STEP_YIELD;

    case NODEPOS_ROOT2:
        if (s->p->parent) { s->p = s->p->parent; return JS_STEP_YIELD; }
        s->ra = s->p;
        s->p = s->b;
        hdr->stage = NODEPOS_ROOT1;
        return JS_STEP_YIELD;

    case NODEPOS_ROOT1:
        if (s->p->parent) { s->p = s->p->parent; return JS_STEP_YIELD; }
        s->rb = s->p;
        if (s->ra != s->rb)
            /* Step 6. The order of disconnected nodes is arbitrary but must be the same every time, or a page's
               sort never ends.

               Named residual. Not covered: an order that is the same on every host and after a resume, since
               this one is by address. Next diff builds: a creation ordinal of the flow's path on each node.
               Absence shows as: a page that sorts detached nodes takes another branch after a cold resume. */
            return *presult = JS_NewInt32(ctx, NODE_POS_DISCONNECTED | NODE_POS_IMPLEMENTATION_SPECIFIC |
                                               (s->a < s->b ? NODE_POS_FOLLOWING : NODE_POS_PRECEDING)),
                   JS_STEP_DONE;
        s->p = s->a;                 /* step 7 */
        hdr->stage = NODEPOS_ANCESTOR;
        return JS_STEP_YIELD;

    case NODEPOS_ANCESTOR:
        if (s->p == s->b)
            return *presult = JS_NewInt32(ctx, NODE_POS_CONTAINS | NODE_POS_PRECEDING), JS_STEP_DONE;
        if (s->p) { s->p = s->p->parent; return JS_STEP_YIELD; }
        s->p = s->b;                 /* step 8 */
        hdr->stage = NODEPOS_DESCENDANT;
        return JS_STEP_YIELD;

    case NODEPOS_DESCENDANT:
        if (s->p == s->a)
            return *presult = JS_NewInt32(ctx, NODE_POS_CONTAINED_BY | NODE_POS_FOLLOWING), JS_STEP_DONE;
        if (s->p) { s->p = s->p->parent; return JS_STEP_YIELD; }
        s->p = s->ra;
        hdr->stage = NODEPOS_ORDER;
        return JS_STEP_YIELD;

    case NODEPOS_ORDER:
        /* Steps 9 and 10. */
        if (s->p == s->a) return *presult = JS_NewInt32(ctx, NODE_POS_FOLLOWING), JS_STEP_DONE;
        if (s->p == s->b) return *presult = JS_NewInt32(ctx, NODE_POS_PRECEDING), JS_STEP_DONE;
        s->p = node_next_in(s->p, NULL);
        DCHECK(s->p != NULL, "compareDocumentPosition walked a shared root without reaching either node — the "
                             "tree is not a tree");
        return JS_STEP_YIELD;
    }
    DFAIL("compareDocumentPosition resumed into a stage §4.4 does not have");
    return JS_STEP_ABRUPT;
}

static const IdlStepDecl NODE_POS_STEP = {
    js_node_compare_position, sizeof(NodePosState), node_pos_visit, NULL,
    "DOM §4.4 Node.compareDocumentPosition", NODE_POS_STEPS
};

/* §4.4's getRootNode(options). The declaration has read `composed`. */
static JSValue js_node_root(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    (void)magic;
    DCHECK(n != NULL, "Node.getRootNode ran on a receiver that implements no Node — its declaration states "
                      "idl_this_iface(node_is_value)");
    if (argc > 0 && idl_dict_bool(ctx, argv[0], "composed"))
        return node_wrap(ctx, shadow_root_shadow_including_root(n));
    return node_wrap(ctx, node_root(n));
}

/* §4.4's normalize, which removes empty Text nodes and merges adjacent ones. A step machine that rests at each
   node and at each absorbed sibling, since text built in pieces has as many siblings as it had pieces. */
#define NODE_NORM_STAGES(X) \
    X(NODE_NORM_EACH,   "DOM §4.4 normalize() (the iteration: this's first descendant exclusive Text node)") \
    X(NODE_NORM_AT,     "DOM §4.4 normalize() steps 1-2 (length; remove the node when it is zero)") \
    X(NODE_NORM_ABSORB, "DOM §4.4 normalize() steps 3-4 and 7 (absorb one contiguous exclusive Text sibling " \
                        "and remove it)") \
    NODE_REMOVE_ALGO_STAGES(X, NODE_NORM_RM, "DOM §4.4 normalize() step 2 or step 7")
enum { IDL_STEP_STAGE_BASE(NODE_NORM_STAGES) NODE_NORM_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_NORM_STEPS[] = { NODE_NORM_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    lxb_dom_node_t *root, *n, *next;
    NodeRemoveState rm;   /* the removal in flight, of step 2 or step 7 */
} NodeNormState;

static void node_norm_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    /* Nothing is owned: the state names nodes of the document. */
    (void)ctx; (void)st; (void)v;
}

static int js_node_normalize(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeNormState *s = st;
    lxb_dom_character_data_t *cd;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);

    if (hdr->stage >= NODE_NORM_RM_RANGES && hdr->stage < NODE_NORM_RM_RANGES + NODE_REMOVE_PHASE_N)
        return node_remove_run(ctx, hdr, &s->rm, NODE_NORM_RM_RANGES);
    if (hdr->stage == NODE_NORM_EACH) {
        s->root = node_of(hdr->this_val);
        DCHECK(s->root != NULL, "normalize ran on a receiver that is no Node — its declaration states idl_this_iface(node_is_value)");
        s->n = node_next_in(s->root, s->root);
        hdr->stage = NODE_NORM_AT;
        return JS_STEP_YIELD;
    }

    if (hdr->stage == NODE_NORM_AT) {
        if (!s->n) { *presult = JS_UNDEFINED; return JS_STEP_DONE; }
        s->next = node_next_in(s->n, s->root);
        if (s->n->type != LXB_DOM_NODE_TYPE_TEXT) { s->n = s->next; return JS_STEP_YIELD; }
        cd = lxb_dom_interface_character_data(s->n);
        if (cd->data.length == 0) {                                          /* step 2 */
            lxb_dom_node_t *empty = s->n;

            s->n = s->next;
            node_remove_start(hdr, &s->rm, empty, /*suppress_observers*/ false, NODE_NORM_RM_RANGES, NODE_NORM_AT);
            return JS_STEP_YIELD;
        }
        hdr->stage = NODE_NORM_ABSORB;
        return JS_STEP_YIELD;
    }

    DCHECK(hdr->stage == NODE_NORM_ABSORB, "normalize resumed into a stage §4.4 does not have");
    /* One sibling per step. */
    if (s->n->next && s->n->next->type == LXB_DOM_NODE_TYPE_TEXT) {
        lxb_dom_node_t *sib = s->n->next;
        lxb_dom_character_data_t *sd = lxb_dom_interface_character_data(sib);
        size_t len;
        char *buf;
        cd = lxb_dom_interface_character_data(s->n);
        len = cd->data.length + sd->data.length;
        buf = lexbor_malloc(len ? len : 1);
        CHECK(buf != NULL, "normalize: OOM merging two Text nodes — dropping the merge would leave the page a "
                           "tree it did not build");
        memcpy(buf, cd->data.data, cd->data.length);
        memcpy(buf + cd->data.length, sd->data.data, sd->data.length);
        /* The successor was computed before this sibling was absorbed. */
        if (s->next == sib) s->next = node_next_in(sib, s->root);
        /* Steps 4 and 6. Step 4 is a replace data that only appends, so its live-range steps move nothing and the
           text is written directly. Step 6 needs the length before the append, and the sibling still in the tree. */
        {
            uint32_t before = node_length(s->n);
            dom_cow_set_text(s->n, buf, len);
            range_normalize_absorb_steps(ctx, s->n, sib, before);
            /* The end of step 4's replace data (§4.10 step 13). */
            node_children_changed(ctx, s->n->parent);
        }
        free(buf);
        node_remove_start(hdr, &s->rm, sib, /*suppress_observers*/ false, NODE_NORM_RM_RANGES, NODE_NORM_ABSORB);
        return JS_STEP_YIELD;
    }
    s->n = s->next;
    hdr->stage = NODE_NORM_AT;
    return JS_STEP_YIELD;
}

static const IdlStepDecl NODE_NORM_STEP = {
    js_node_normalize, sizeof(NodeNormState), node_norm_visit, NULL,
    "DOM §4.4 Node.normalize()", NODE_NORM_STEPS
};

/* §4.4's clone a node, one node per step. cloneNode and §5.6's extract and clone the contents run it (node.h).

   The copy is this flow's own, so its insertions are not captured and the creation record of its root covers
   all of it. A custom element constructor can fork between two steps. An insertion into a copy born before such
   a fork is captured, since both arms hold the copy, and the inserted node gets a creation record of its own. */
/* The stages of a caller's block as offsets into it, from the list the caller's labels come from. */
enum { NODE_CLONE_ALGO_STAGES(JS_STEP_STAGE_ENUM, NODE_CLONE_PHASE, "") NODE_CLONE_PHASE_N };

void node_clone_visit_state(JSContext *ctx, NodeCloneState *s, JSStepVisit *v)
{
    /* The cursors are nodes and own nothing. A forked arm needs its own copy of the stack. */
    v->buf(ctx, (void **)&s->stack, sizeof(NodeCloneFrame) * (size_t)s->scap);
    v->val(ctx, &s->fallback);
}

static void node_clone_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    NodeCloneState *s = st;
    node_clone_visit_state(ctx, s, v);
}

/* Saves this level and the stage it resumes at. The stack uses the runtime's allocator, since a fork copies it
   with js_malloc. */
static void clone_push(JSContext *ctx, NodeCloneState *s, int resume_stage)
{
    if (s->sp == s->scap) {
        int want = s->scap ? s->scap * 2 : 4;
        NodeCloneFrame *n = js_realloc(ctx, s->stack, sizeof(NodeCloneFrame) * (size_t)want);
        CHECK(n != NULL, "cloneNode could not grow its level stack");
        s->stack = n;
        s->scap = want;
    }
    s->stack[s->sp].src = s->src;
    s->stack[s->sp].dst = s->dst;
    s->stack[s->sp].root = s->root;
    s->stack[s->sp].croot = s->croot;
    s->stack[s->sp].cnode = s->cnode;
    s->stack[s->sp].deep = s->deep;
    s->stack[s->sp].stage = resume_stage;
    s->sp++;
}

/* A `<template>`'s template contents (HTML §4.12.3 "The template element"), or NULL for any other node. They
   are a fragment of their own that no child link reaches, so every walk of a tree must ask for them. */
lxb_dom_node_t *node_template_content(const lxb_dom_node_t *n)
{
    lxb_html_template_element_t *t;
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || !lxb_html_tree_node_is(n, LXB_TAG_TEMPLATE)) return NULL;
    t = lxb_html_interface_template((lxb_dom_node_t *)(uintptr_t)n);
    return t->content ? &t->content->node : NULL;
}

/* The `<template>` whose contents `n` is, or NULL. It asks the template and not the node's type, because a
   shadow root is a fragment with a host too. */
lxb_dom_node_t *node_template_content_host(const lxb_dom_node_t *n)
{
    lxb_dom_element_t *host;

    if (n->type != LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT) return NULL;
    host = lxb_dom_interface_document_fragment((lxb_dom_node_t *)(uintptr_t)n)->host;
    if (host == NULL) return NULL;
    return node_template_content(lxb_dom_interface_node(host)) == n ? lxb_dom_interface_node(host) : NULL;
}

/* §4.4's clone a node, as a cursor walk over the original and the copy together. `src` is the node being
   cloned, `cnode` its copy, and `dst` the copy that the next child goes under.

   A template's contents and a shadow tree are second trees, each walked as a level of its own on the stack. A
   level resumes at the stage after the one it left, because a template also has ordinary children.

   The LEAVE stage is step 7. The walk reaches it once for each node, when the node's subtree is done, so step 6
   has a place between the children and the return. Going back up rests at each ancestor. */
#define NODE_CLONE_STAGES(X) \
    X(CN_CHECK,  "DOM §4.4 cloneNode step 1 (a ShadowRoot receiver throws NotSupportedError)") \
    NODE_CLONE_ALGO_STAGES(X, CN, "DOM §4.4 cloneNode step 2") \
    X(CN_RETURN, "DOM §4.4 cloneNode step 2 (return the `clone a node` result)")
enum { IDL_STEP_STAGE_BASE(NODE_CLONE_STAGES) NODE_CLONE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_CLONE_STEPS[] = { NODE_CLONE_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* §4.4's clone a single node for a document: a new document of the same interface in the source's realm, with
   the source's URL, mode, content type, type, and allow declarative shadow roots flag. The interface, the type
   and the content type are three facts (core/dom/document.h) and none follows from another. The origin is the
   realm's, and every document here is UTF-8.

   Named residual. Not covered: the base URL override and a scoped custom element registry. Next diff builds:
   both as fields of the document's record, copied here. Absence shows as: `document.cloneNode().baseURI`
   ignores the page's `<base href>`. */
static lxb_dom_node_t *clone_a_document(lxb_dom_document_t *src)
{
    JSContext *realm = document_realm_of(lxb_dom_interface_node(src));
    lxb_html_document_t *copy;
    lxb_dom_document_t *cd;
    JSValue w;

    DCHECK(realm != NULL, "§4.4 creates a document copy in the SOURCE document's relevant realm, and this "
                          "document has no realm — it came from neither document_install nor document_new, so "
                          "there is no realm for its copy's prototypes either");
    copy = dom_document_create();
    CHECK(copy != NULL, "clone a single node: OOM creating the Document copy");
    cd = lxb_dom_interface_document(copy);
    cd->compat_mode = src->compat_mode;      /* the mode */
    /* Both are made by dom_document_create, so Lexbor's own type cannot differ. */
    DCHECK(cd->type == src->type, "a Document copy's lexbor dtype is not the source's — one of the two was "
                                  "built by something other than lxb_html_document_create, so the record and "
                                  "the tree beneath it do not have the shape this copy is about to write");
    w = document_new(realm, copy, document_url_of(src), document_interface_of(src),
                     document_kind(document_is_xml_of(src), document_content_type_of(src)));
    CHECK(JS_IsObject(w), "clone a single node: the Document copy's wrapper allocation failed");
    document_set_allow_declarative_shadow_roots(cd, document_allow_declarative_shadow_roots_of(src));
    /* The document's record holds the wrapper. */
    JS_FreeValue(realm, w);
    return lxb_dom_interface_node(copy);
}

/* §4.4's clone a single node for an element. The copy is created from the source's names, as the standard says,
   and not with lxb_dom_document_import_node, which lowercases a namespace and a prefix when the documents
   differ. The names are imported first, because the namespace id chooses the element's C struct. */
static lxb_dom_node_t *clone_element_into(lxb_dom_document_t *doc, lxb_dom_element_t *src)
{
    lxb_dom_document_t *from = lxb_dom_interface_node(src)->owner_document;
    lxb_tag_id_t tag = dom_import_tag(doc, from, src->node.local_name);
    lxb_ns_id_t ns = dom_import_namespace(doc, from, src->node.ns);
    lxb_dom_element_t *el;
    lxb_dom_attr_t *a;

    /* The `is` value is on the wrapper, and clone_custom_element_steps copies it. */
    DCHECK(src->is_value == NULL,
           "an element carries a lexbor `is_value`, which nothing in this engine writes — the is value is "
           "custom_elements.c's wrapper slot, and a second store of it would be a second answer");
    el = lxb_dom_interface_element(dom_element_interface_create(doc, tag, ns));
    CHECK(el != NULL, "clone a single node: the element copy's interface could not be created");
    /* Imported together through name_intern.h's list of an element's names. Importing the two ids above again
       gives the same ids. */
    el->node.local_name = src->node.local_name;
    el->node.ns = src->node.ns;
    el->node.prefix = src->node.prefix;
    el->qualified_name = src->qualified_name;
    dom_import_node_names(doc, from, &el->node);
    DCHECK(el->node.local_name == tag && el->node.ns == ns,
           "§4.4's element copy was created from one (local name, namespace) pair and imported into another — "
           "dom_element_interface_create picked the C struct from the first, so the copy's struct no longer "
           "matches its names and node_interface.c will destroy it as something it is not");
    /* Created with the synchronous custom elements flag unset, so the upgrade reaction defines it. */
    el->custom_state = LXB_DOM_ELEMENT_CUSTOM_STATE_UNCUSTOMIZED;
    for (a = lxb_dom_element_first_attribute(src); a; a = lxb_dom_element_next_attribute(a))
        dom_attr_attach(el, dom_attr_clone(doc, a), NULL);
    return lxb_dom_interface_node(el);
}

/* §4.4's clone a single node. An element's and an Attr's names are the page's, and Lexbor's copy lowercases
   such a name in another document, so those kinds are copied here. Every other kind has only static names, as
   asserted, and is Lexbor's. */
static lxb_dom_node_t *clone_a_single_node(lxb_dom_document_t *doc, lxb_dom_node_t *n)
{
    lxb_dom_node_t *copy;

    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT)
        return clone_element_into(doc, lxb_dom_interface_element(n));
    /* Detached from any element. */
    if (n->type == LXB_DOM_NODE_TYPE_ATTRIBUTE)
        return lxb_dom_interface_node(dom_attr_clone(doc, lxb_dom_interface_attr(n)));
    DCHECK(n->ns < LXB_NS__LAST_ENTRY && n->prefix < LXB_NS__LAST_ENTRY,
           "a node that is not an element carries a non-static namespace or prefix — lexbor's clone re-appends "
           "exactly those through its case-folding entry, so this kind needs an arm of its own above");
    copy = lxb_dom_document_import_node(doc, n, false);
    CHECK(copy != NULL, "clone a node: the Lexbor node copy failed — returning nothing would hand the page a "
                        "null it has no way to distinguish from a node it never asked for");
    return copy;
}

/* §4.4 clone a single node with step 2.4's custom element half for an element: the is value, the registry and
   create an element's upgrade reaction, which need the realm clone_a_single_node does not take. `copy` is
   dom_cow's before the wrapper is minted, so the caller notes or places it first.
   `fallback` is step 2.2's fallbackRegistry. */
static void clone_custom_element_steps(JSContext *ctx, lxb_dom_document_t *doc, lxb_dom_node_t *n,
                                       lxb_dom_node_t *copy, JSValueConst fallback)
{
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT)
        custom_elements_cloned(ctx, lxb_dom_interface_element(n), lxb_dom_interface_element(copy), doc, fallback);
}

void node_clone_start(JSStepHdr *hdr, NodeCloneState *s, lxb_dom_node_t *node,
                      lxb_dom_document_t *document, bool subtree, JSValue fallback, int base, int after)
{
    DCHECK(node != NULL, "`clone a node` was started on no node");
    DCHECK(s->src == NULL, "a second `clone a node` was started while one was still walking — the state holds "
                           "ONE walk, and the caller resumes at its `after` stage with the copy in hand");
    s->src = node;
    /* §4.4's `document` argument, whose default is the node's own document. */
    s->doc = document ? document : node->owner_document;
    s->deep = subtree;
    s->fallback = fallback;
    s->after = after;
    hdr->stage = base + NODE_CLONE_PHASE_ROOT;
}

int node_clone_run(JSContext *ctx, JSStepHdr *hdr, NodeCloneState *s, int base)
{
    int phase = hdr->stage - base;

    DCHECK(phase >= 0 && phase < NODE_CLONE_PHASE_N,
           "`clone a node` was resumed at a stage outside the block its caller declared for it");

    if (phase == NODE_CLONE_PHASE_ROOT) {
        lxb_dom_node_t *n = s->src;

        /* Step 1. */
        DCHECK(n->type != LXB_DOM_NODE_TYPE_DOCUMENT || lxb_dom_interface_document(n) == s->doc,
               "§4.4 step 1: a document is cloned only as its OWN `document` argument");
        if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) {
            /* Step 2 for a document. The rest of the walk creates its copies in the copy. */
            s->copy = clone_a_document(lxb_dom_interface_document(n));
            s->doc = lxb_dom_interface_document(s->copy);
        } else {
            s->copy = clone_a_single_node(s->doc, n);
            dom_cow_note_created(s->copy);   /* covers the descendants too, which are reached through the root */
            clone_custom_element_steps(ctx, s->doc, n, s->copy, s->fallback);
            pi_attrs_note_cloned(ctx, s->copy);
        }
        /* A shallow clone goes on too: step 6 clones a clonable shadow root whatever `subtree` is. */
        s->root = n;
        s->cnode = s->dst = s->croot = s->copy;   /* the walk starts at the root's children */
        hdr->stage = base + NODE_CLONE_PHASE_TEMPLATE;
        return JS_STEP_YIELD;
    }

    if (phase == NODE_CLONE_PHASE_COPY) {
        /* One node per step, in the document of the copy it goes under, which for a template's contents is
           their inert owner. */
        lxb_dom_document_t *doc = s->dst->owner_document;

        s->cnode = clone_a_single_node(doc, s->src);
        pi_attrs_note_cloned(ctx, s->cnode);
        if (!dom_cow_link_is_flows(s->dst, s->cnode)) dom_cow_note_created(s->cnode);
        lxb_dom_node_insert_child(s->dst, s->cnode);
        /* Neither step 6.7 nor a template's cloning steps pass the fallback on, and each of those is a level of its own. */
        clone_custom_element_steps(ctx, doc, s->src, s->cnode, s->sp == 0 ? s->fallback : JS_NULL);
        hdr->stage = base + NODE_CLONE_PHASE_TEMPLATE;
        return JS_STEP_YIELD;
    }

    if (phase == NODE_CLONE_PHASE_TEMPLATE) {
        /* HTML §4.12.3's cloning steps, step 1. */
        lxb_dom_node_t *content = s->deep ? node_template_content(s->src) : NULL;
        /* HTML §4.12.1.1's cloning steps for a script, whatever `subtree` is: a script that a fragment parse
           made inert must have an inert clone. */
        html_script_cloned(ctx, s->src, s->cnode);
        /* HTML §2.5.6's cloning steps, whatever `subtree` is. The nonce is copied from the slot, which the
           attribute no longer matches once the document is connected. */
        nonce_attribute_cloned(ctx, s->src, s->cnode);
        if (s->cnode->type == LXB_DOM_NODE_TYPE_ELEMENT)
            style_attribute_cloned(ctx, lxb_dom_interface_element(s->cnode));
        event_handler_attribute_cloned(ctx, s->cnode);
        /* HTML §4.10.5's cloning steps for `input` and §4.10.11's for `textarea`. */
        input_value_cloned(ctx, s->src, s->cnode);
        input_checkedness_cloned(ctx, s->src, s->cnode);
        html_form_textarea_cloned(ctx, s->src, s->cnode);
        hdr->stage = base + NODE_CLONE_PHASE_CHILDREN;
        if (content && content->first_child) {
            /* Walk the template's contents next. The template's own children come after them. */
            clone_push(ctx, s, base + NODE_CLONE_PHASE_CHILDREN);
            s->root = content;
            s->src = content->first_child;
            s->dst = s->croot = node_template_content(s->cnode);
            s->deep = true;         /* HTML §4.12.3 clones each content child with its subtree. */
            DCHECK(s->dst != NULL, "a cloned <template> has no content fragment to copy into — lexbor's "
                                   "clone_interface built something other than a template interface");
            hdr->stage = base + NODE_CLONE_PHASE_COPY;
        }
        return JS_STEP_YIELD;
    }

    if (phase == NODE_CLONE_PHASE_CHILDREN) {
        /* Step 5. */
        if (s->deep && s->src->first_child) {
            s->src = s->src->first_child;
            s->dst = s->cnode;
            hdr->stage = base + NODE_CLONE_PHASE_COPY;
        } else {
            hdr->stage = base + NODE_CLONE_PHASE_SHADOW;
        }
        return JS_STEP_YIELD;
    }

    if (phase == NODE_CLONE_PHASE_SHADOW) {
        /* Step 6. shadow_root.c does 6.1 to 6.6, and 6.7 is this walk over the shadow root's children. */
        JSValue sr = shadow_root_clone_onto(ctx, s->src, s->cnode);
        lxb_dom_node_t *shadow, *from;

        if (JS_IsException(sr)) return JS_STEP_ABRUPT;
        hdr->stage = base + NODE_CLONE_PHASE_LEAVE;
        shadow = node_of(sr);
        if (shadow) {
            from = shadow_root_of_element(ctx, lxb_dom_interface_element(s->src));
            DCHECK(shadow_root_is(from), "§4.4 step 6.7 has no shadow tree to clone FROM, and step 6.4 just "
                                         "attached one onto the copy — the two are read from one association");
            if (from->first_child) {
                /* Step 6.7 clones the subtree whatever the caller asked for. The host resumes at step 7. */
                clone_push(ctx, s, base + NODE_CLONE_PHASE_LEAVE);
                s->root = from;
                s->src = from->first_child;
                s->dst = s->croot = shadow;
                s->deep = true;
                hdr->stage = base + NODE_CLONE_PHASE_COPY;
            }
        }
        JS_FreeValue(ctx, sr);
        return JS_STEP_YIELD;
    }

    DCHECK(phase == NODE_CLONE_PHASE_LEAVE, "`clone a node` resumed into a phase §4.4 does not have");
    /* Step 7. */
    if (s->src == s->root) {
        /* The level is done. An inner level's root is a template's contents or a shadow root, which the copy
           already had. */
        if (s->sp == 0) {
            s->src = NULL;              /* the state may be started again */
            JS_FreeValue(ctx, s->fallback);
            s->fallback = JS_NULL;
            hdr->stage = s->after;
            return JS_STEP_YIELD;
        }
        /* §4.2.2.4's assign slottables for a tree. The insertions that built this shadow tree were private and
           ran no insertion steps, so its slots have not been assigned yet. */
        if (shadow_root_is(s->croot)) slot_assign_for_a_tree(ctx, s->croot);
        s->sp--;
        s->src = s->stack[s->sp].src;
        s->dst = s->stack[s->sp].dst;
        s->root = s->stack[s->sp].root;
        s->croot = s->stack[s->sp].croot;
        s->cnode = s->stack[s->sp].cnode;
        s->deep = s->stack[s->sp].deep;
        hdr->stage = s->stack[s->sp].stage;
        return JS_STEP_YIELD;
    }
    if (s->src->next) {
        s->src = s->src->next;
        hdr->stage = base + NODE_CLONE_PHASE_COPY;
        return JS_STEP_YIELD;
    }
    /* The last child: the parent is done too, and rests in its turn. `dst` is the parent's copy. */
    DCHECK(s->src->parent != NULL && s->dst != NULL,
           "the clone walk ran out of ancestors before reaching its level root — the two trees are walked in "
           "lockstep and the copy is shorter than the original it was built from");
    s->src = s->src->parent;
    s->cnode = s->dst;
    s->dst = s->dst->parent;
    /* An inner level's root is not being cloned, so it has no step 6. */
    hdr->stage = s->src == s->root && s->sp > 0 ? base + NODE_CLONE_PHASE_LEAVE : base + NODE_CLONE_PHASE_SHADOW;
    return JS_STEP_YIELD;
}

static int js_node_clone(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                         JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeCloneState *s = st;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);

    STEP_DISPATCH(NODE_CLONE_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(CN_CHECK);
    {
        lxb_dom_node_t *n = node_of(hdr->this_val);
        bool deep = argc > 0 && JS_ToBool(ctx, argv[0]);

        DCHECK(n != NULL, "cloneNode ran on a receiver that is no Node — its declaration states idl_this_iface(node_is_value)");
        /* Step 1. */
        if (shadow_root_is(n)) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "cloneNode on a ShadowRoot");
            return JS_STEP_ABRUPT;
        }
        /* Step 2, in the node's own document. */
        node_clone_start(hdr, s, n, NULL, deep, JS_NULL, CN_ROOT, CN_RETURN);
        return JS_STEP_YIELD;
    }

    /* Named one by one, so that a stage added to NODE_CLONE_ALGO_STAGES needs an arm here. */
    STEP_ARM(CN_ROOT);
    STEP_ARM(CN_COPY);
    STEP_ARM(CN_TEMPLATE);
    STEP_ARM(CN_CHILDREN);
    STEP_ARM(CN_SHADOW);
    STEP_ARM(CN_LEAVE);
    return node_clone_run(ctx, hdr, s, CN_ROOT);

    STEP_ARM(CN_RETURN);
    DCHECK(s->copy != NULL, "`clone a node` finished without a copy — its step 7 is what sets the answer, and "
                            "the caller is only ever resumed from there");
    *presult = node_wrap(ctx, s->copy);
    return JS_STEP_DONE;
}

static const IdlStepDecl NODE_CLONE_STEP = {
    js_node_clone, sizeof(NodeCloneState), node_clone_visit, NULL,
    "DOM §4.4 Node.cloneNode (over the `clone a node` concept)", NODE_CLONE_STEPS
};

/* §4.4's replaceChild(node, child), over §4.2.3's replace. */
#define NODE_REPLACE_CHILD_STAGES(X) \
    X(RPC_CHECK,  "DOM §4.2.3 replace step 1 (ensure pre-insert validity, childrenToExclude « child »)") \
    NODE_REPLACE_ALGO_STAGES(X, RPC, "DOM §4.4 replaceChild") \
    X(RPC_RETURN, "DOM §4.2.3 replace step 11 (return child)")
enum { IDL_STEP_STAGE_BASE(NODE_REPLACE_CHILD_STAGES) NODE_REPLACE_CHILD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_REPLACE_CHILD_STEPS[] = { NODE_REPLACE_CHILD_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void node_replace_child_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    node_replace_visit(ctx, st, v);
}

static const char *node_replace_child_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_replace_script_forbidden(stage, RPC_RM_RANGES);
}

static int js_node_replace_child(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                 JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeReplaceState *s = st;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    STEP_DISPATCH(NODE_REPLACE_CHILD_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(RPC_CHECK);
    {
        lxb_dom_node_t *parent = node_of(hdr->this_val), *node, *child;

        DCHECK(parent != NULL, "replaceChild ran on a receiver that is no Node — its declaration states idl_this_iface(node_is_value)");
        DCHECK(argc == 2, "replaceChild reached its body without its two declared arguments");
        node = node_of(argv[0]);
        child = node_of(argv[1]);
        DCHECK(node != NULL && child != NULL,
               "replaceChild's `Node node` or `Node child` reached the body as something that is not a node");
        if (!node_ensure_pre_insert_valid(ctx, node, parent, child, child)) return JS_STEP_ABRUPT;   /* step 1 */
        node_replace_start(hdr, s, node, child, parent, RPC_RM_RANGES, RPC_RETURN);
        return JS_STEP_YIELD;
    }

    NODE_REPLACE_ALGO_STAGES(JS_STEP_STAGE_ARM, RPC, "")
    return node_replace_run(ctx, hdr, s, RPC_RM_RANGES);

    STEP_ARM(RPC_RETURN);
    *presult = JS_DupValue(ctx, argv[1]);                                      /* step 11 */
    return JS_STEP_DONE;
}

static const IdlStepDecl NODE_REPLACE_CHILD_STEP = {
    js_node_replace_child, sizeof(NodeReplaceState), node_replace_child_visit, NULL,
    "DOM §4.4 Node.replaceChild (over §4.2.3 replace)", NODE_REPLACE_CHILD_STEPS,
    .script_forbidden = node_replace_child_script_forbidden
};

/* §4.4's lookupPrefix (magic 0), lookupNamespaceURI (1) and isDefaultNamespace (2), over the two walks of
   core/dom/node_ns.h. A step machine because a comparison with an unknown forks. */
#define NODE_NS_STAGES(X) \
    X(NODE_NS_ASK, "DOM §4.4 Interface Node isDefaultNamespace step 3 (the comparison with the located " \
                   "default namespace, and the outcome fork when the argument is unknown external input " \
                   "carrying no example)")
enum { IDL_STEP_STAGE_BASE(NODE_NS_STAGES) NODE_NS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_NS_STEPS[] = { NODE_NS_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The elimination chain over an unknown argument. The candidates are the strings of the tree that the walk
   would compare the argument with. They are copied once, at the first link, because the page can change the
   tree and an index into it would then name another string. The parent and the arm forked at a link ask about
   the same candidate, and each question is keyed by the candidate's name.

   `cands` holds `ncands` atom references. `taken` says the copy was made, which a NULL `cands` does not deny: a
   fork whose copy failed to allocate leaves it NULL. */
typedef struct {
    JSPropertyEnum         *cands;
    uint32_t                ncands;
    uint32_t                next;
    uint8_t                 taken;
    IdlNameChainSuppliedKey key;
} NodeNsState;

static void node_ns_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    NodeNsState *s = st;

    DCHECK(s != NULL && v != NULL,
           "DOM §4.4's namespace machine was visited with no state or no visitor — the visit is how a fork "
           "copies the candidate snapshot and the composed key, so a machine that skips it hands its sibling "
           "pointers into storage the parent's discharge frees");
    DCHECK(s->cands != NULL || s->ncands == 0,
           "DOM §4.4's namespace machine holds a candidate count with no candidate array — the snapshot writes "
           "the two together and always writes at least the empty string, so NULL and 0 is the state of a "
           "chain that has not started and a positive count with no array is a snapshot half taken");
    v->props(ctx, &s->cands, s->ncands);
    idl_name_chain_supplied_visit(ctx, &s->key, v);
}

/* The predicate of every link: the argument is this string. It names neither member, so that a flow asked by
   both lookupPrefix and lookupNamespaceURI about one unknown finds its first answer. A name has no length
   limit, since the page wrote it. */
#define NODE_NS_PREDICATE "DOM §4.4 Interface Node's namespace lookups (this DOMString is"

/* Copies the candidates, in one go because core/dom/node_ns.h's iterator requires an unchanged tree. The first
   is the empty string, which each member's own step 1 handles before its walk. */
static void node_ns_snapshot(JSContext *ctx, NodeNsState *st, lxb_dom_node_t *n, bool prefixes)
{
    NodeNsCandidates it;
    const char *c;
    size_t len = 0;
    uint32_t count = 1, i = 0;

    node_ns_candidates_begin(&it, n, prefixes);
    while ((c = node_ns_candidates_next(&it, &len)) != NULL) count++;

    st->cands = js_malloc(ctx, sizeof(*st->cands) * count);
    CHECK(st->cands != NULL,
          "DOM §4.4's namespace lookups could not allocate the candidate snapshot their elimination chain is "
          "asked over — a dropped flow corrupts the frontier, and there is no arm here that could carry on "
          "with a set it cannot fix");
    st->cands[i].is_enumerable = 0;
    st->cands[i].atom = JS_NewAtomLen(ctx, "", 0);
    CHECK(st->cands[i].atom != JS_ATOM_NULL,
          "DOM §4.4's namespace lookups could not intern the EMPTY STRING their members' own step 1 is about");
    i++;
    node_ns_candidates_begin(&it, n, prefixes);
    while ((c = node_ns_candidates_next(&it, &len)) != NULL) {
        /* Fatal in a release build too: a longer second pass would write past the allocation. */
        CHECKF(i < count,
               "DOM §4.4's namespace lookups counted %u candidates and then listed more — the count and the "
               "fill are the same enumeration over the same tree with nothing between them", count);
        st->cands[i].is_enumerable = 0;
        st->cands[i].atom = JS_NewAtomLen(ctx, c, len);
        CHECK(st->cands[i].atom != JS_ATOM_NULL,
              "DOM §4.4's namespace lookups could not intern a candidate their own walk compares against — it "
              "is a borrowed slice of a tree this flow is standing in, so the only failing arm is allocation");
        i++;
    }
    DCHECKF(i == count,
            "DOM §4.4's namespace lookups counted %u candidates and then listed only %u — the count and the "
            "fill are the same enumeration over the same tree with nothing between them",
            count, i);
    st->ncands = count;
    st->taken  = 1;
}

/* Which string the unknown is, one candidate per link. Returns 0 with an atom in `*ppin`, owned by the caller,
   or JS_ATOM_NULL if it is none of them; or a step code to return, the flow being parked at a fork. The unknown
   has no example, so neither arm is the real one. */
static int node_ns_pin(JSContext *ctx, JSStepHdr *hdr, NodeNsState *st, JSValueConst arg,
                       const char *algorithm, JSAtom *ppin)
{
    for (;;) {
        const char *name;
        size_t name_len;
        JSAtom cand;
        int rc;
        bool yes = false;

        CHECKF(st->cands != NULL || st->ncands == 0,
               "%s holds a candidate count with no candidate array — the snapshot writes the two together, so "
               "this is a fork whose props copy could not allocate and left the slot NULL while the count "
               "rode across intact; there is no arm here that could carry on over a set it cannot read",
               algorithm);
        if (st->next >= st->ncands) {
            /* None matched, so either walk ends in its own "return null". */
            *ppin = JS_ATOM_NULL;
            return 0;
        }
        cand = st->cands[st->next].atom;
        /* Borrowed for the question, which copies it into the key. */
        name = JS_AtomToCStringLen(ctx, &name_len, cand);
        CHECKF(name != NULL, "%s could not read the name of a candidate its own snapshot holds", algorithm);
        rc = idl_name_chain_ask_supplied(ctx, hdr, &st->key, arg, NODE_NS_PREDICATE, name, name_len,
                                         JS_OUTCOME_REAL_UNSTATED, algorithm, &yes);
        JS_FreeCString(ctx, name);
        if (rc)
            return rc;
        if (yes) {
            *ppin = JS_DupAtom(ctx, cand);
            return 0;
        }
        /* Advanced after the answer, so the sibling's copy of the state asks about the same candidate. */
        st->next++;
    }
}

static int js_node_lookup_ns(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    int magic = idl_step_magic(hdr);
    NodeNsState *nsst = st;
    lxb_dom_node_t *n = node_of(hdr->this_val);
    /* `owned` is the string to free. A member's step 1 may set `arg` to null. */
    const char *owned = NULL, *arg = NULL;
    size_t arg_len = 0, out_len = 0;
    JSValue example = JS_UNDEFINED;
    JSValue r;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == NODE_NS_ASK,
           "§4.4's namespace lookups were entered at a stage this machine does not declare — it has exactly "
           "one, so there is no step for any other number to be a label in");
    if (!n) { *presult = magic == 2 ? JS_FALSE : JS_NULL; return JS_STEP_DONE; }
    /* An unknown crosses the `DOMString?` conversion, so the test is for the null and not for a string: taking
       an unknown for null would answer for the default namespace. The length is kept, since a namespace may
       hold U+0000. */
    if (argc > 0 && !JS_IsNull(argv[0])) {
        DCHECK(JS_IsString(argv[0]) || concolic_is(argv[0]),
               "a `DOMString?` argument reached §4.4's namespace lookups as something that is neither a String "
               "nor unknown external input — the declaration runs Web IDL §3.2.10 DOMString's conversion "
               "before this body and §3.2.20's null rule was answered one line up, so a third kind is a "
               "declaration that has come apart from its body");
        if (concolic_is(argv[0])) {
            example = concolic_example(ctx, argv[0]);
            /* Without an example the comparisons have no answer, and each has more than one feasible outcome. */
            if (JS_IsUndefined(example)) {
                /* isDefaultNamespace compares with one string, so it forks over a fixed pair. The other two
                   compare with a set the page can change, which takes the chain. */
                if (magic == 2) {
                    int arm = 0, rc;

                    JS_FreeValue(ctx, example);
                    /* Outcome 0 is the ordinary one, not the default namespace. */
                    rc = step_fork_run(ctx, hdr, argv[0],
                                       "DOM §4.4 isDefaultNamespace step 3: is this unknown the located "
                                       "default namespace", 2, JS_OUTCOME_REAL_UNSTATED, &arm);
                    if (rc) return rc;
                    *presult = JS_NewBool(ctx, arm == 1);
                    return JS_STEP_DONE;
                }
                {
                    /* the member's name for the chain's asserts, whose lines are shared */
                    const char *algorithm = (magic == 1) ? "DOM §4.4 Interface Node's lookupNamespaceURI(prefix)"
                                                         : "DOM §4.4 Interface Node's lookupPrefix(namespace)";
                    JSAtom pin = JS_ATOM_NULL;
                    int rc;

                    if (!nsst->taken) node_ns_snapshot(ctx, nsst, n, magic == 1);
                    rc = node_ns_pin(ctx, hdr, nsst, argv[0], algorithm, &pin);
                    if (rc) return rc;
                    if (pin == JS_ATOM_NULL) {
                        *presult = JS_NULL;
                        return JS_STEP_DONE;
                    }
                    /* The flow has settled the value, so it is the example from here on. */
                    example = JS_AtomToString(ctx, pin);
                    JS_FreeAtom(ctx, pin);
                    if (JS_IsException(example)) return JS_STEP_ABRUPT;
                }
            }
            DCHECK(!JS_IsObject(example),
                   "a namespace argument's unknown carries an OBJECT as its concrete example — an example is "
                   "the value this engine COMPUTED, so it is a primitive, and ECMAScript §7.1.19 ToString "
                   "over an object one runs the PAGE's toString from a C activation with no flow base under "
                   "it");
        }
        /* Named residual. Not covered: the worlds in which an unknown that has an example is another string.
           Next diff builds: the chain above for such an argument too, with the example's candidate as the real
           arm. Absence shows as: a computed prefix that happens to be undeclared never explores the world in
           which it is bound. */
        owned = arg = JS_ToCStringLen(ctx, &arg_len, JS_IsUndefined(example) ? argv[0] : (JSValueConst)example);
        JS_FreeValue(ctx, example);
        if (!owned) return JS_STEP_ABRUPT;
    }

    switch (magic) {
    /* §4.4's lookupNamespaceURI(prefix) steps 1 and 2. */
    case 1: {
        const char *ns;

        if (arg != NULL && arg_len == 0) arg = NULL;
        ns = node_locate_namespace(n, arg, arg_len, &out_len);
        r = ns ? JS_NewStringLen(ctx, ns, out_len) : JS_NULL;
        break;
    }

    /* §4.4's lookupPrefix(namespace) steps 1 and 2. */
    case 0: {
        lxb_dom_element_t *el;
        const char *px;

        if (arg == NULL || arg_len == 0) { r = JS_NULL; break; }
        el = node_ns_start_element(n);
        px = el ? node_locate_namespace_prefix(el, arg, arg_len, &out_len) : NULL;
        r = px ? JS_NewStringLen(ctx, px, out_len) : JS_NULL;
        break;
    }

    /* §4.4's isDefaultNamespace(namespace) steps 1 to 3. Null equals null: the element is in no default namespace. */
    default: {
        const char *ns;

        DCHECK(magic == 2, "a namespace lookup was declared with a magic this table does not name");
        if (arg != NULL && arg_len == 0) arg = NULL;
        ns = node_locate_namespace(n, NULL, 0, &out_len);
        r = JS_NewBool(ctx, (ns == NULL && arg == NULL) ||
                            (ns != NULL && arg != NULL && out_len == arg_len &&
                             memcmp(ns, arg, out_len) == 0));
        break;
    }
    }
    if (owned) JS_FreeCString(ctx, owned);
    *presult = r;
    return JS_STEP_DONE;
}

static const IdlStepDecl NODE_NS_STEP = {
    js_node_lookup_ns, sizeof(NodeNsState), node_ns_visit, NULL,
    "DOM §4.4 Node.lookupPrefix / lookupNamespaceURI / isDefaultNamespace", NODE_NS_STEPS, 0, NULL
};

/* `(Node or DOMString)... nodes`, converted by the declaration. */
static const IdlArgType MIXIN_NODES[1] = { IDL_STRING_UNLESS_IFACE };
/* DOM §4.2.8 "Mixin ChildNode", for Element, CharacterData and DocumentType. `takes_nodes` is false for
   remove(), which declares no argument, so none is converted and no page code runs. */
typedef struct { const char *name; int magic; bool takes_nodes; } NodeMixinMember;
static const NodeMixinMember CHILD_NODE_MIXIN[] = {
    { "remove", 0, false }, { "before", 1, true }, { "after", 2, true }, { "replaceWith", 3, true },
};

/* DOM §4.2.6 "Mixin ParentNode"'s insertion members, for Document, DocumentFragment and Element. */
static const NodeMixinMember PARENT_NODE_MIXIN[] = {
    { "append", 4, true }, { "prepend", 5, true }, { "replaceChildren", 6, true },
};

/* The interfaces that include the mixins, each with its brand. A mixin member is declared once per including
   interface, because Web IDL §3.7.7 "Operations" checks the receiver against the interface whose prototype
   holds it. */
static bool character_data_is(JSValueConst v);
enum { NODE_HOST_ELEMENT, NODE_HOST_DOCUMENT, NODE_HOST_FRAGMENT, NODE_HOST_CHARDATA, NODE_HOST_DOCTYPE,
       NODE_HOSTS };
static const struct { IdlThisIs is; const char *iface; } NODE_HOST[NODE_HOSTS] = {
    { element_is, "Element" },
    { document_is, "Document" },
    { document_fragment_is, "DocumentFragment" },
    { character_data_is, "CharacterData" },
    { document_type_is, "DocumentType" },
};

/* The row of the interface `iface`. */
static int node_host_of(IdlThisIs this_is, const char *iface)
{
    int h;

    for (h = 0; h < NODE_HOSTS; h++) {
        if (strcmp(NODE_HOST[h].iface, iface) != 0) continue;
        DCHECKF(NODE_HOST[h].is == this_is,
                "a node mixin was installed on %s with an implementation test other than the one its "
                "declarations carry", iface);
        return h;
    }
    DCHECKF(false, "a node mixin was installed on %s, which no NODE_HOST row includes it on", iface);
    return -1;
}

/* A declaration for each interface and member, made at agent init and installed in each realm. `mixin` is
   indexed by the member's magic. A slot of a member the interface does not have is -1. */
typedef struct {
    int mixin[7];
    int by_id, qs, qsa, move_before, by_tag, by_class, by_tag_ns;
} NodeHostIds;
static NodeHostIds g_host_ids[NODE_HOSTS];

static void node_host_ids_reset(void)
{
    int h, k;

    for (h = 0; h < NODE_HOSTS; h++) {
        NodeHostIds *d = &g_host_ids[h];

        for (k = 0; k < (int)(sizeof(d->mixin) / sizeof(d->mixin[0])); k++)
            d->mixin[k] = -1;
        d->by_id = d->qs = d->qsa = d->move_before = d->by_tag = d->by_class = d->by_tag_ns = -1;
    }
}

static void node_host_install(JSContext *ctx, JSValueConst proto, const char *name, int id, const char *iface)
{
    DCHECKF(id >= 0, "%s.%s was installed with no declaration for that interface", iface, name);
    idl_install_method(ctx, proto, name, id);
}

/* Whether §4.2.6's ParentNode is on this node: an element, a document or a fragment. */
static bool node_is_parent_node(const lxb_dom_node_t *n)
{
    return n && (n->type == LXB_DOM_NODE_TYPE_ELEMENT ||
                 n->type == LXB_DOM_NODE_TYPE_DOCUMENT ||
                 node_is_document_fragment(n));
}

/* §4.2.6's `children` (magic 0), a live HTMLCollection, `firstElementChild` (1), `lastElementChild` (2) and
   `childElementCount` (3). */
static JSValue js_node_element_children(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val), *c, *first = NULL, *last = NULL;
    uint32_t count = 0;

    DCHECK(n != NULL && node_is_parent_node(n),
           "a ParentNode attribute ran on a receiver that is no Document, DocumentFragment or Element — "
           BRAND_SKIPPED);
    if (magic == 0) return collections_children(ctx, this_val);
    for (c = n->first_child; c; c = c->next) {
        if (c->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        if (!first) first = c;
        last = c;
        count++;
    }
    switch (magic) {
    case 1: return node_wrap(ctx, first);
    case 2: return node_wrap(ctx, last);
    default: return JS_NewInt32(ctx, (int)count);
    }
}

/* §4.5's and §4.9's getElementsByTagName (magic 0) and getElementsByClassName (1), live collections under the
   receiver. */
static JSValue js_node_by_name(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    const char *name;
    JSValue r;

    DCHECK(node_is_parent_node(n) && argc >= 1,
           "a by-name lookup ran on a receiver that is no Document or Element, or short of its declared argument "
           "— its declaration states the including interface's idl_this_iface (NODE_HOST) and §3.6's arity");
    name = concolic_name_cstr(ctx, argv[0]);   /* an unknown name is matched by its shape */
    if (!name) return JS_EXCEPTION;
    r = collections_by_name(ctx, this_val, name, magic != 0);
    JS_FreeCString(ctx, name);
    return r;
}

/* §4.5's and §4.9's getElementsByTagNameNS, which matches the local name case-sensitively, and takes `*` for
   any namespace or any name. */
static JSValue js_node_by_tag_ns(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    const char *ns = NULL, *local;
    JSValue r;

    (void)magic;
    DCHECK(node_is_parent_node(n) && argc >= 2,
           "getElementsByTagNameNS ran on a receiver that is no Document or Element, or short of its declared "
           "arguments — its declaration states the including interface's idl_this_iface (NODE_HOST) and §3.6's arity");
    /* The empty string is the null namespace. */
    if (!JS_IsNull(argv[0])) {
        ns = JS_ToCString(ctx, argv[0]);
        if (!ns) return JS_EXCEPTION;
        if (!*ns) { JS_FreeCString(ctx, ns); ns = NULL; }
    }
    local = concolic_name_cstr(ctx, argv[1]);
    if (!local) { if (ns) JS_FreeCString(ctx, ns); return JS_EXCEPTION; }
    r = collections_by_tag_ns(ctx, this_val, ns, local);
    JS_FreeCString(ctx, local);
    if (ns) JS_FreeCString(ctx, ns);
    return r;
}


/* DOM §4.2.7 "Mixin NonDocumentTypeChildNode"'s previousElementSibling (magic 0) and nextElementSibling (1). */
static JSValue js_node_element_sibling(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val), *c;

    DCHECK(n != NULL && (n->type == LXB_DOM_NODE_TYPE_ELEMENT || node_is_chardata(n)),
           "§4.2.7's element-sibling getter ran on a receiver that is neither an Element nor a CharacterData — "
           BRAND_SKIPPED);
    for (c = magic ? n->next : n->prev; c; c = magic ? c->next : c->prev)
        if (c->type == LXB_DOM_NODE_TYPE_ELEMENT)
            return node_wrap(ctx, c);
    return JS_NULL;
}

void node_install_non_doctype_child_mixin(JSContext *ctx, JSValueConst proto, IdlThisIs this_is,
                                          const char *iface)
{
    idl_install_accessor_this(ctx, proto, "previousElementSibling", js_node_element_sibling, 0, -1, this_is, iface);
    idl_install_accessor_this(ctx, proto, "nextElementSibling", js_node_element_sibling, 1, -1, this_is, iface);
}

/* DOM §4.2.4 "Mixin NonElementParentNode"'s getElementById, a step machine that rests at each node and ends at
   the first match. */
#define NODE_BYID_STAGES(X) \
    X(BYID_START, "DOM §4.2.4 getElementById (the id to search for; this's descendants, in tree order)") \
    X(BYID_WALK,  "DOM §4.2.4 getElementById (the first element whose ID is elementId), one node per step")
enum { IDL_STEP_STAGE_BASE(NODE_BYID_STAGES) NODE_BYID_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_BYID_STEPS[] = { NODE_BYID_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The outcomes of comparing an unknown `id` with elementId. Outcome 0, not the ID, is the ordinary one: the
   walk goes on. */
enum { BYID_NOT_THE_ID = 0, BYID_IS_THE_ID, BYID_ID_OUTCOMES };

/* The operation of that question, which is half of its constraint key; the other half is the unknown. It holds
   elementId whole, because two ids must never share a key. */
#define BYID_ASK_PRE  "DOM §4.2.4 getElementById[id=\""
#define BYID_ASK_POST "\"]"
#define BYID_ASK_BYTES(idl) (sizeof BYID_ASK_PRE - 1 + (idl) + sizeof BYID_ASK_POST)   /* with the NUL */

typedef struct {
    lxb_dom_node_t *root, *cursor;
    char   *id;
    size_t  idlen;
    /* The operation above, spelled at the first fork. It is on the state because the driver reads it after the
       machine returns. */
    char   *ask;
} NodeByIdState;

static void node_byid_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    NodeByIdState *s = st;
    /* The nodes belong to the document. A forked arm needs its own copy of both strings. */
    v->buf(ctx, (void **)&s->id, s->id ? s->idlen + 1 : 0);
    v->buf(ctx, (void **)&s->ask, s->ask ? BYID_ASK_BYTES(s->idlen) : 0);
}

/* Whether an element's ID is elementId (§4.2.4). An `id` attribute can hold an unknown: the tree then has only
   its display shape, so the comparison goes to the flow. A value the flow has pinned is compared as bytes, and
   any other forks.

   Returns 0 with `*out_is` set, or JS_STEP_FORK, which the caller returns with the cursor unmoved, so that the
   sibling asks about the same element.

   Named residual. Not covered: the outcome that the unknown's example would give, which is reported as
   unstated. Next diff builds: a read of a string example's bytes that cannot throw. Absence shows as: a request
   sent down one arm whose provenance says that no arm was forced.

   Named residual. Not covered: the pin that a match implies. Next diff builds: elementId pinned to the
   unknown's source on the matching arm. Absence shows as: a flow with two constraints that say one source is
   two different strings. */
static int byid_id_is(JSContext *ctx, JSStepHdr *hdr, NodeByIdState *s, lxb_dom_element_t *el, bool *out_is)
{
    size_t vlen = 0;
    const lxb_char_t *v;
    lxb_dom_attr_t *a;
    JSValue taint;
    const char *pinned;
    int arm, rc;

    v = element_id_bytes(el, &vlen);
    a = dom_attr_get_ns(el, NULL, "id");
    /* The tree's answer, which is final unless the attribute holds an unknown. element_id_bytes reads §4.9's
       ID, which an empty `id` attribute does not set. */
    *out_is = (v != NULL && vlen == s->idlen && memcmp(v, s->id, s->idlen) == 0);

    /* Borrowed, and read again at each node, since a switch of flows can change it. */
    if (!a) return 0;
    taint = attr_value_concolic(a);
    if (!concolic_is(taint)) return 0;

    pinned = concolic_pin_bytes(taint);
    if (pinned != NULL) {
        size_t plen = strlen(pinned);

        *out_is = (plen == s->idlen && memcmp(pinned, s->id, s->idlen) == 0);
        return 0;
    }

    if (s->ask == NULL) {
        size_t n = BYID_ASK_BYTES(s->idlen);

        s->ask = js_malloc(ctx, n);
        CHECK(s->ask != NULL, "getElementById could not spell the constraint key for its id comparison — the "
                              "key is what a parked flow's recorded arms are filed under, so a fork without "
                              "one would record an arm no resume could find");
        memcpy(s->ask, BYID_ASK_PRE, sizeof BYID_ASK_PRE - 1);
        memcpy(s->ask + sizeof BYID_ASK_PRE - 1, s->id, s->idlen);
        memcpy(s->ask + sizeof BYID_ASK_PRE - 1 + s->idlen, BYID_ASK_POST, sizeof BYID_ASK_POST);
        DCHECK(strlen(s->ask) == n - 1, "getElementById's constraint key was composed to a different length "
                                        "than BYID_ASK_BYTES measured for it — the compose and the visit's "
                                        "byte count read that one macro, so a disagreement here means the two "
                                        "memcpys and the size have stopped agreeing");
    }
    /* `taint` need not outlive this call: the driver takes the fork before any page code runs. */
    rc = step_fork_run(ctx, hdr, taint, s->ask, BYID_ID_OUTCOMES, JS_OUTCOME_REAL_UNSTATED, &arm);
    if (rc) return rc;
    DCHECKF(arm == BYID_NOT_THE_ID || arm == BYID_IS_THE_ID,
            "§4.2.4's id comparison was answered with a completion it never declared (%d) — it has two and the "
            "numbering is `is not the ID` first", arm);
    *out_is = (arm == BYID_IS_THE_ID);
    return 0;
}

static int js_node_get_element_by_id(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                     JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeByIdState *s = st;
    lxb_dom_node_t *n;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);

    if (hdr->stage == BYID_START) {
        lxb_dom_node_t *self = node_of(hdr->this_val);
        const char *id;

        *presult = JS_NULL;
        DCHECK(self != NULL && argc >= 1,
               "getElementById ran on a receiver that is no Document or DocumentFragment, or short of its "
               "declared argument — its declaration states the including interface's idl_this_iface (NODE_HOST) and §3.6's arity");
        id = concolic_name_cstr(ctx, argv[0]);   /* an unknown id is searched for by its shape */
        if (!id) return JS_STEP_ABRUPT;
        s->idlen = strlen(id);
        /* No element has the empty string as its ID (§4.9), so no question is asked about one. */
        if (s->idlen == 0) { JS_FreeCString(ctx, id); return JS_STEP_DONE; }
        s->id = js_malloc(ctx, s->idlen + 1);
        CHECK(s->id != NULL, "getElementById could not copy the id it was asked for");
        memcpy(s->id, id, s->idlen + 1);
        JS_FreeCString(ctx, id);
        s->root = self;
        s->cursor = self->first_child;
        hdr->stage = BYID_WALK;
        return JS_STEP_YIELD;
    }

    DCHECK(hdr->stage == BYID_WALK, "getElementById resumed into a stage §4.2.4 does not have");
    DCHECK(s->idlen > 0, "getElementById's walk reached an element with an EMPTY elementId — §4.9's ID-unset "
                         "step makes the empty string no element's ID, so §4.2.4 answers null at BYID_START "
                         "without walking. The comparison below can no longer be MATCHED by one: element_id_"
                         "bytes answers ABSENT for an `id=\"\"` attribute, which is where that half of §4.9 now "
                         "lives — so what this guards is §4.2.4's own early answer and not the comparison");
    n = s->cursor;
    if (!n) { *presult = JS_NULL; return JS_STEP_DONE; }
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        bool is;
        int rc = byid_id_is(ctx, hdr, s, lxb_dom_interface_element(n), &is);

        /* The cursor has not moved, so the sibling asks again about this element and its decision vector answers. */
        if (rc) return rc;
        if (is) {
            *presult = node_wrap(ctx, n);   /* the first in tree order */
            return JS_STEP_DONE;
        }
    }
    s->cursor = node_next_in(n, s->root);
    return JS_STEP_YIELD;
}

static const IdlStepDecl NODE_BYID_STEP = {
    js_node_get_element_by_id, sizeof(NodeByIdState), node_byid_visit, NULL,
    "DOM §4.2.4 NonElementParentNode.getElementById", NODE_BYID_STEPS
};

/* Installs §4.2.4's getElementById, which Document and DocumentFragment include and Element does not. */
void node_install_nonelement_parent_mixin(JSContext *ctx, JSValueConst proto, IdlThisIs this_is, const char *iface)
{
    int h = node_host_of(this_is, iface);

    node_host_install(ctx, proto, "getElementById", g_host_ids[h].by_id, iface);
}

/* §4.4's operations, declared once per agent and installed in each realm, since the args pool is sealed after
   agent init. */
static int g_w_equal = -1, g_w_pos = -1, g_w_append = -1, g_w_remove = -1, g_w_insert = -1, g_w_replace = -1,
           g_w_normalize = -1, g_w_clone = -1, g_w_same = -1, g_w_contains = -1, g_w_has_children = -1;

/* Declares §4.4's operations. A node's wrapper has one class whatever its kind, so that class is the brand of
   `Node`. insertBefore's reference child is nullable and replaceChild's is not. */
static void node_declare_walkers(JSContext *ctx)
{
    static const IdlArgType ONE_NODE[1] = { IDL_INTERFACE };
    static const IdlArgType ONE_NODE_OR_NULL[1] = { IDL_INTERFACE_NULLABLE };
    static const IdlArgType NODE_THEN_NULLABLE[2] = { IDL_INTERFACE, IDL_INTERFACE_NULLABLE };
    static const IdlArgType NODE_THEN_NODE[2] = { IDL_INTERFACE, IDL_INTERFACE };
    static const IdlArgType ONE_BOOL[1] = { IDL_BOOLEAN };

    g_w_equal = idl_method_id_step(ctx, ONE_NODE_OR_NULL, 1, NULL, 0, &NODE_EQUAL_STEP, 0);
    idl_this_iface(node_is_value, "Node");
    idl_iface_brand(node_class_id());
    g_w_pos = idl_method_id_step(ctx, ONE_NODE, 1, NULL, 0, &NODE_POS_STEP, 0);
    idl_this_iface(node_is_value, "Node");
    idl_iface_brand(node_class_id());
    g_w_same = idl_method_id(ctx, ONE_NODE_OR_NULL, 1, js_node_predicates, 1);
    idl_iface_brand(node_class_id());
    idl_this_iface(node_is_value, "Node");
    g_w_contains = idl_method_id(ctx, ONE_NODE_OR_NULL, 1, js_node_predicates, 2);
    idl_iface_brand(node_class_id());
    idl_this_iface(node_is_value, "Node");
    g_w_has_children = idl_method_id(ctx, NULL, 0, js_node_predicates, 0);
    idl_this_iface(node_is_value, "Node");
    g_w_append = idl_method_id_step(ctx, ONE_NODE, 1, NULL, 0, &NODE_PRE_INSERT_STEP, 0);
    idl_this_iface(node_is_value, "Node");
    idl_iface_brand(node_class_id());
    g_w_remove = idl_method_id_step(ctx, ONE_NODE, 1, NULL, 0, &NODE_REMOVE_CHILD_STEP, 0);
    idl_this_iface(node_is_value, "Node");
    idl_iface_brand(node_class_id());
    g_w_insert = idl_method_id_step(ctx, NODE_THEN_NULLABLE, 2, NULL, 0, &NODE_PRE_INSERT_STEP, 1);
    idl_this_iface(node_is_value, "Node");
    idl_iface_brand(node_class_id());
    g_w_replace = idl_method_id_step(ctx, NODE_THEN_NODE, 2, NULL, 0, &NODE_REPLACE_CHILD_STEP, 0);
    idl_this_iface(node_is_value, "Node");
    idl_iface_brand(node_class_id());
    g_w_normalize = idl_method_id_step(ctx, NULL, 0, NULL, 0, &NODE_NORM_STEP, 0);
    idl_this_iface(node_is_value, "Node");
    /* `subtree` is an IDL_BOOLEAN, so an unknown forks at the conversion and both copies are explored. */
    g_w_clone = idl_method_id_step(ctx, ONE_BOOL, 1, NULL, 0, &NODE_CLONE_STEP, 0);
    idl_this_iface(node_is_value, "Node");
    idl_optional_from(0);
}

static void node_install_walkers(JSContext *ctx, JSValueConst proto)
{
    idl_install_method(ctx, proto, "isEqualNode", g_w_equal);
    idl_install_method(ctx, proto, "isSameNode", g_w_same);
    idl_install_method(ctx, proto, "contains", g_w_contains);
    idl_install_method(ctx, proto, "hasChildNodes", g_w_has_children);
    idl_install_method(ctx, proto, "compareDocumentPosition", g_w_pos);
    idl_install_method(ctx, proto, "appendChild", g_w_append);
    idl_install_method(ctx, proto, "removeChild", g_w_remove);
    idl_install_method(ctx, proto, "insertBefore", g_w_insert);
    idl_install_method(ctx, proto, "replaceChild", g_w_replace);
    idl_install_method(ctx, proto, "normalize", g_w_normalize);
    idl_install_method(ctx, proto, "cloneNode", g_w_clone);
}

static int g_mixin_declared;

static void node_declare_mixins(JSContext *ctx);
static void node_declare_move_before(JSContext *ctx, int h);
static void node_declare_by_name(JSContext *ctx, int h);

/* Declares a mixin's members for one including interface. */
static void mixin_declare(JSContext *ctx, const NodeMixinMember *tab, unsigned n, int h)
{
    unsigned k;

    for (k = 0; k < n; k++) {
        int *slot = &g_host_ids[h].mixin[tab[k].magic];

        DCHECK(tab[k].magic >= 0 && tab[k].magic < (int)(sizeof(g_host_ids[h].mixin) / sizeof(int)),
               "a node mixin member's magic is outside the declaration table");
        DCHECK(*slot < 0, "a node mixin member was declared twice for one including interface");
        if (tab[k].takes_nodes) {
            *slot = idl_method_id_step(ctx, MIXIN_NODES, 1, NULL, 0, &NODE_MIXIN_STEP, tab[k].magic);
            idl_this_iface(NODE_HOST[h].is, NODE_HOST[h].iface);
            idl_variadic();
            idl_iface_brand(node_class_id());
        } else {
            *slot = idl_method_id_step(ctx, NULL, 0, NULL, 0, &NODE_CHILD_REMOVE_STEP, tab[k].magic);
            idl_this_iface(NODE_HOST[h].is, NODE_HOST[h].iface);
        }
        agent_state_id("element", slot, tab[k].name);
    }
}

/* Installs a mixin's members. The pool derives each `length`, which is 0 for a member with only a variadic
   argument (Web IDL §3.7.7 "Operations"). */
static void mixin_install(JSContext *ctx, JSValueConst proto, const NodeMixinMember *tab, unsigned n, int h)
{
    unsigned k;
    DCHECK(g_mixin_declared, "a node mixin was installed before its members were declared");
    for (k = 0; k < n; k++)
        node_host_install(ctx, proto, tab[k].name, g_host_ids[h].mixin[tab[k].magic], NODE_HOST[h].iface);
}

void node_install_child_mixin(JSContext *ctx, JSValueConst proto, IdlThisIs this_is, const char *iface)
{
    mixin_install(ctx, proto, CHILD_NODE_MIXIN,
                  (unsigned)(sizeof(CHILD_NODE_MIXIN) / sizeof(CHILD_NODE_MIXIN[0])),
                  node_host_of(this_is, iface));
}

/* Installs all of §4.2.6's ParentNode mixin. moveBefore is declared apart from the table, whose members all
   take a variadic `(Node or DOMString)... nodes`. */
void node_install_parent_mixin(JSContext *ctx, JSValueConst proto, IdlThisIs this_is, const char *iface)
{
    int h = node_host_of(this_is, iface);

    mixin_install(ctx, proto, PARENT_NODE_MIXIN,
                  (unsigned)(sizeof(PARENT_NODE_MIXIN) / sizeof(PARENT_NODE_MIXIN[0])), h);
    idl_install_accessor_this(ctx, proto, "children", js_node_element_children, 0, -1, this_is, iface);
    idl_install_accessor_this(ctx, proto, "firstElementChild", js_node_element_children, 1, -1, this_is, iface);
    idl_install_accessor_this(ctx, proto, "lastElementChild", js_node_element_children, 2, -1, this_is, iface);
    idl_install_accessor_this(ctx, proto, "childElementCount", js_node_element_children, 3, -1, this_is, iface);
    node_host_install(ctx, proto, "querySelector", g_host_ids[h].qs, iface);
    node_host_install(ctx, proto, "querySelectorAll", g_host_ids[h].qsa, iface);
    node_host_install(ctx, proto, "moveBefore", g_host_ids[h].move_before, iface);
}

/* §4.5's and §4.9's by-name lookups, which Document and Element alone declare. */
void node_install_by_name_lookups(JSContext *ctx, JSValueConst proto, IdlThisIs this_is, const char *iface)
{
    int h = node_host_of(this_is, iface);

    node_host_install(ctx, proto, "getElementsByTagName", g_host_ids[h].by_tag, iface);
    node_host_install(ctx, proto, "getElementsByClassName", g_host_ids[h].by_class, iface);
    node_host_install(ctx, proto, "getElementsByTagNameNS", g_host_ids[h].by_tag_ns, iface);
}

/* Declares every mixin's members, once per agent. */
static void node_declare_mixins(JSContext *ctx)
{
    static const IdlArgType ONE_STR[1] = { IDL_DOMSTRING };
    /* The interfaces that include each mixin (§4.2.4, §4.2.6 and §4.2.8), and those that declare the by-name
       lookups. */
    static const int CHILD_HOSTS[] = { NODE_HOST_ELEMENT, NODE_HOST_CHARDATA, NODE_HOST_DOCTYPE };
    static const int PARENT_HOSTS[] = { NODE_HOST_ELEMENT, NODE_HOST_DOCUMENT, NODE_HOST_FRAGMENT };
    static const int BY_NAME_HOSTS[] = { NODE_HOST_ELEMENT, NODE_HOST_DOCUMENT };
    unsigned k;

    node_host_ids_reset();
    for (k = 0; k < sizeof(CHILD_HOSTS) / sizeof(CHILD_HOSTS[0]); k++)
        mixin_declare(ctx, CHILD_NODE_MIXIN, (unsigned)(sizeof(CHILD_NODE_MIXIN) / sizeof(CHILD_NODE_MIXIN[0])),
                      CHILD_HOSTS[k]);
    for (k = 0; k < sizeof(PARENT_HOSTS) / sizeof(PARENT_HOSTS[0]); k++) {
        int h = PARENT_HOSTS[k];
        NodeHostIds *d = &g_host_ids[h];

        mixin_declare(ctx, PARENT_NODE_MIXIN,
                      (unsigned)(sizeof(PARENT_NODE_MIXIN) / sizeof(PARENT_NODE_MIXIN[0])), h);
        d->qs = idl_method_id_step(ctx, ONE_STR, 1, NULL, 0, document_qs_decl(), 0);
        idl_this_iface(NODE_HOST[h].is, NODE_HOST[h].iface);
        agent_state_id("element", &d->qs, "DOM §4.2.6's `querySelector` pool entry");
        d->qsa = idl_method_id_step(ctx, ONE_STR, 1, NULL, 0, document_qs_decl(), 1);
        idl_this_iface(NODE_HOST[h].is, NODE_HOST[h].iface);
        agent_state_id("element", &d->qsa, "DOM §4.2.6's `querySelectorAll` pool entry");
        node_declare_move_before(ctx, h);
        if (h == NODE_HOST_ELEMENT) continue;   /* §4.2.4 is not included by Element */
        d->by_id = idl_method_id_step(ctx, ONE_STR, 1, NULL, 0, &NODE_BYID_STEP, 0);
        idl_this_iface(NODE_HOST[h].is, NODE_HOST[h].iface);
        agent_state_id("element", &d->by_id, "DOM §4.2.4's `getElementById` pool entry");
    }
    for (k = 0; k < sizeof(BY_NAME_HOSTS) / sizeof(BY_NAME_HOSTS[0]); k++)
        node_declare_by_name(ctx, BY_NAME_HOSTS[k]);
    g_mixin_declared = 1;
}

/* §4.2.6's moveBefore, for one including interface. */
static void node_declare_move_before(JSContext *ctx, int h)
{
    {
        static const IdlArgType NODE_AND_NULLABLE_NODE[2] = { IDL_INTERFACE, IDL_INTERFACE_NULLABLE };

        NodeHostIds *d = &g_host_ids[h];

        d->move_before = idl_method_id(ctx, NODE_AND_NULLABLE_NODE, 2, js_node_move_before, 0);
        idl_this_iface(NODE_HOST[h].is, NODE_HOST[h].iface);
        idl_iface_brand(node_class_id());
        agent_state_id("element", &d->move_before, "DOM §4.2.6's `moveBefore` pool entry");
    }
}

/* §4.5's and §4.9's by-name lookups, for one of the two interfaces. */
static void node_declare_by_name(JSContext *ctx, int h)
{
    static const IdlArgType ONE_STR[1] = { IDL_DOMSTRING };
    static const IdlArgType NS_STR[2] = { IDL_DOMSTRING_NULLABLE, IDL_DOMSTRING };
    NodeHostIds *d = &g_host_ids[h];

    d->by_tag = idl_method_id(ctx, ONE_STR, 1, js_node_by_name, 0);
    idl_this_iface(NODE_HOST[h].is, NODE_HOST[h].iface);
    agent_state_id("element", &d->by_tag, "DOM §4.5's `getElementsByTagName` pool entry");
    d->by_class = idl_method_id(ctx, ONE_STR, 1, js_node_by_name, 1);
    idl_this_iface(NODE_HOST[h].is, NODE_HOST[h].iface);
    agent_state_id("element", &d->by_class, "DOM §4.5's `getElementsByClassName` pool entry");
    d->by_tag_ns = idl_method_id(ctx, NS_STR, 2, js_node_by_tag_ns, 0);
    idl_this_iface(NODE_HOST[h].is, NODE_HOST[h].iface);
    agent_state_id("element", &d->by_tag_ns, "DOM §4.5's `getElementsByTagNameNS` pool entry");
}

/* Web IDL §3.7's implementation checks. Every node wrapper has one class, so each asks the node. */
bool node_is_value(JSValueConst v) { return node_of(v) != NULL; }

static bool character_data_is(JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);
    return n != NULL && node_is_chardata(n);
}

bool document_fragment_is(JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);
    return n != NULL && node_is_document_fragment(n);
}

/* §4.4's readonly attributes. */
static void node_install_reads(JSContext *ctx, JSValueConst node_p)
{
    idl_install_accessor_this(ctx, node_p, "nodeType", js_node_get_type, 0, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "nodeName", js_node_get_name, 0, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "baseURI", js_node_facts, 3, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "isConnected", js_node_facts, 0, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "ownerDocument", js_node_facts, 1, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "parentNode", js_node_tree, 0, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "parentElement", js_node_facts, 2, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "childNodes", js_node_child_nodes, 0, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "firstChild", js_node_tree, 1, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "lastChild", js_node_tree, 2, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "previousSibling", js_node_tree, 4, -1, node_is_value, "Node");
    idl_install_accessor_this(ctx, node_p, "nextSibling", js_node_tree, 3, -1, node_is_value, "Node");
}

/* §4.4's constants, which go on the interface object and on the prototype. */
static const JSCFunctionListEntry js_node_consts[] = {
    JS_PROP_INT32_DEF("ELEMENT_NODE", 1, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("ATTRIBUTE_NODE", 2, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("TEXT_NODE", 3, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("CDATA_SECTION_NODE", 4, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("ENTITY_REFERENCE_NODE", 5, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("ENTITY_NODE", 6, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("PROCESSING_INSTRUCTION_NODE", 7, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("COMMENT_NODE", 8, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOCUMENT_NODE", 9, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOCUMENT_TYPE_NODE", 10, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOCUMENT_FRAGMENT_NODE", 11, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("NOTATION_NODE", 12, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOCUMENT_POSITION_DISCONNECTED", NODE_POS_DISCONNECTED, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOCUMENT_POSITION_PRECEDING", NODE_POS_PRECEDING, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOCUMENT_POSITION_FOLLOWING", NODE_POS_FOLLOWING, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOCUMENT_POSITION_CONTAINS", NODE_POS_CONTAINS, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOCUMENT_POSITION_CONTAINED_BY", NODE_POS_CONTAINED_BY, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC", NODE_POS_IMPLEMENTATION_SPECIFIC, IDL_CONSTANT_PROP_FLAGS),
};


/* Whether §4.4's textContent of the node is that of its descendants: an element or a fragment. */
static bool node_has_children_as_text(const lxb_dom_node_t *n)
{
    return n->type == LXB_DOM_NODE_TYPE_ELEMENT || node_is_document_fragment(n);
}

/* §4.4's textContent getter, a step machine that rests at each node. It follows child links, so a template's
   contents are not part of its text. A CDATASection counts as Text (dom_node_is_text). */
/* With the magic NODE_TEXT_CHILDREN it is HTML §4.12.1's `text` of a script instead, over §4.11's child text
   content. */
#define NODE_TEXT_STAGES(X) \
    X(NODE_TEXT_SWITCH,      "DOM §4.4 get text content (switch on the interface this implements)") \
    X(NODE_TEXT_DESCENDANTS, "DOM §4.4 descendant text content, or DOM §4.11 child text content (concatenate " \
                             "each Text descendant's or child's data, in tree order), one node per step")
enum { IDL_STEP_STAGE_BASE(NODE_TEXT_STAGES) NODE_TEXT_STAGES(JS_STEP_STAGE_ENUM) };
enum { NODE_TEXT_DESCENDANTS_OF = 0, NODE_TEXT_CHILDREN = 1 };
static const char *const NODE_TEXT_STEPS[] = { NODE_TEXT_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* Grown with the runtime's allocator, since a fork copies the buffer with js_malloc. */
static void node_text_append(JSContext *ctx, NodeTextState *s, const char *data, size_t len)
{
    if (s->out_len + len + 1 > s->out_cap) {
        size_t want = s->out_cap ? s->out_cap * 2 : 128;
        char *n;
        while (want < s->out_len + len + 1) want *= 2;
        n = js_realloc(ctx, s->out, want);
        CHECK(n != NULL, "textContent could not grow its accumulator");
        s->out = n;
        s->out_cap = want;
    }
    memcpy(s->out + s->out_len, data, len);
    s->out_len += len;
}

void node_text_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    NodeTextState *s = st;
    /* The nodes belong to the document. A forked arm appends to its own copy of the buffer. */
    v->buf(ctx, (void **)&s->out, s->out_cap);
}

JSValue node_text_begin(NodeTextState *s, lxb_dom_node_t *n, bool children_only)
{
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        JSValue parked = node_internal_slot(n, "textContent");

        /* An unknown assigned as text comes back as itself, and not as the shape in the tree. */
        if (!JS_IsUninitialized(parked)) return parked;
    }
    s->root = n;
    s->children_only = children_only;
    s->cursor = children_only ? n->first_child : node_next_in(n, n);
    return JS_UNINITIALIZED;
}

int node_text_run(JSContext *ctx, NodeTextState *s, JSValue *ptext)
{
    if (!s->cursor) {
        *ptext = JS_NewStringLen(ctx, s->out ? s->out : "", s->out_len);
        return 0;
    }
    if (dom_node_is_text(s->cursor)) {
        lxb_dom_character_data_t *cd = lxb_dom_interface_character_data(s->cursor);
        node_text_append(ctx, s, (const char *)cd->data.data, cd->data.length);
    }
    s->cursor = s->children_only ? s->cursor->next : node_next_in(s->cursor, s->root);
    return JS_STEP_YIELD;
}

static int js_node_get_text_content(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                    JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeTextState *s = st;
    lxb_dom_node_t *n;
    JSValue text;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);

    if (hdr->stage == NODE_TEXT_SWITCH) {
        n = node_of(hdr->this_val);
        *presult = JS_NULL;
        if (!n) return JS_STEP_DONE;
        if (node_is_chardata(n) || n->type == LXB_DOM_NODE_TYPE_ATTRIBUTE) {   /* CharacterData and Attr */
            *presult = js_cd_get_data(ctx, hdr->this_val, 1);
            return JS_STEP_DONE;
        }
        if (!node_has_children_as_text(n)) return JS_STEP_DONE;
        text = node_text_begin(s, n, idl_step_magic(hdr) == NODE_TEXT_CHILDREN);
        if (!JS_IsUninitialized(text)) {
            *presult = text;
            return JS_STEP_DONE;
        }
        hdr->stage = NODE_TEXT_DESCENDANTS;
        return JS_STEP_YIELD;
    }

    DCHECK(hdr->stage == NODE_TEXT_DESCENDANTS, "textContent resumed into a stage §4.4 does not have");
    if (node_text_run(ctx, s, &text)) return JS_STEP_YIELD;
    /* The text of a data block (HTML §4.12.1) is marked as the server's (core/loader/data_block.h). */
    *presult = data_block_wrap_text(ctx, lxb_dom_interface_element(s->root), text);
    return JS_STEP_DONE;
}

static const IdlStepDecl NODE_TEXT_STEP = {
    js_node_get_text_content, sizeof(NodeTextState), node_text_visit, NULL,
    "DOM §4.4 Node.textContent getter (over `get text content`)", NODE_TEXT_STEPS
};

/* §4.4's textContent setter: replace data for character data, string replace all for an element or a fragment,
   and nothing for any other node. Script is forbidden during the replacement, so a script element's children
   changed steps run it after the record is queued. */
#define NODE_TEXT_SET_STAGES(X) \
    X(TCS_START,  "DOM §4.4 textContent setter (the switch on this; DOM §4.4 string replace all steps 1-2)") \
    NODE_REPLACE_ALL_ALGO_STAGES(X, TCS_RA, "DOM §4.4 string replace all step 3") \
    X(TCS_DONE,   "DOM §4.4 textContent setter (replace all is done)")
enum { IDL_STEP_STAGE_BASE(NODE_TEXT_SET_STAGES) NODE_TEXT_SET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NODE_TEXT_SET_STEPS[] = { NODE_TEXT_SET_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void node_text_set_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    node_replace_all_visit(ctx, st, v);
}

static const char *node_text_set_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_replace_all_script_forbidden(stage, TCS_RA_RM_RANGES);
}

static int js_node_set_text_content(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                    JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeReplaceAllState *s = st;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(NODE_TEXT_SET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(TCS_START);
    {
        lxb_dom_node_t *n = node_of(hdr->this_val);
        JSValueConst val;

        if (!n) return JS_STEP_DONE;
        DCHECK(argc == 1, "textContent= reached its body without the value its declaration converts");
        val = argv[0];
        /* §4.4's CharacterData and Attr rows, as nodeValue sets them. */
        if (node_is_chardata(n) || n->type == LXB_DOM_NODE_TYPE_ATTRIBUTE) {
            JSValue r = js_cd_set_data(ctx, hdr->this_val, val, 1);

            if (JS_IsException(r)) return JS_STEP_ABRUPT;
            JS_FreeValue(ctx, r);
            return JS_STEP_DONE;
        }
        if (!node_has_children_as_text(n)) return JS_STEP_DONE;
        if (JS_IsNull(val)) val = JS_UNDEFINED;   /* null is the empty string */
        if (node_string_replace_all_start(ctx, hdr, s, val, n, TCS_RA_RM_RANGES, TCS_DONE) < 0)
            return JS_STEP_ABRUPT;
        return JS_STEP_YIELD;
    }

    NODE_REPLACE_ALL_ALGO_STAGES(JS_STEP_STAGE_ARM, TCS_RA, "")
    return node_replace_all_run(ctx, hdr, s, TCS_RA_RM_RANGES);

    STEP_ARM(TCS_DONE);
    return JS_STEP_DONE;
}

int node_string_replace_all_start(JSContext *ctx, JSStepHdr *hdr, NodeReplaceAllState *s, JSValueConst val,
                                  lxb_dom_node_t *n, int base, int after)
{
    const char *str;
    size_t len = 0;
    bool owned_cstr = false;
    lxb_dom_node_t *text = NULL;

    DCHECK(n != NULL && node_has_children_as_text(n), "string replace all was asked within no parent");
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && concolic_is(val))
        node_internal_slot_set(ctx, n, "textContent", val);
    else if (n->type == LXB_DOM_NODE_TYPE_ELEMENT)
        node_internal_slot_clear(ctx, n, "textContent");
    if (JS_IsUndefined(val)) {
        str = "";
    } else if (concolic_is(val)) {
        /* The Text node gets the unknown's shape, and the internal slot above the unknown. */
        str = concolic_shape_c(val);
        if (!str) str = "";
        len = strlen(str);
    } else {
        DCHECK(JS_IsString(val), "string replace all was handed an unconverted value — the setter's IDL "
                                 "declaration is what converts it, and running the page's toString from here "
                                 "is the drive-to-completion the flow machinery exists to avoid");
        str = JS_ToCStringLen(ctx, &len, val);
        if (!str) return -1;
        owned_cstr = true;
    }
    if (len) {                                       /* string replace all steps 1 and 2 */
        lxb_dom_text_t *t = lxb_dom_document_create_text_node(n->owner_document, (const lxb_char_t *)str,
                                                              len);

        CHECK(t != NULL, "string replace all could not create its Text node");
        text = lxb_dom_interface_node(t);
        dom_cow_note_created(text);                  /* this flow made it */
    }
    if (owned_cstr) JS_FreeCString(ctx, str);
    node_replace_all_start(hdr, s, text, n, base, after);   /* step 3 */
    return 0;
}

static const IdlStepDecl NODE_TEXT_SET_STEP = {
    js_node_set_text_content, sizeof(NodeReplaceAllState), node_text_set_visit, NULL,
    "DOM §4.4 Node.textContent setter (over §4.4 string replace all)", NODE_TEXT_SET_STEPS,
    .script_forbidden = node_text_set_script_forbidden
};


int node_text_replace_setter_id(JSContext *ctx)
{
    return idl_setter_id_step(ctx, IDL_DOMSTRING, false, &NODE_TEXT_SET_STEP, 0);
}

int node_child_text_getter_id(JSContext *ctx)
{
    return idl_getter_id_step(ctx, &NODE_TEXT_STEP, NODE_TEXT_CHILDREN);
}

int node_text_content_getter_id(JSContext *ctx)
{
    return idl_getter_id_step(ctx, &NODE_TEXT_STEP, NODE_TEXT_DESCENDANTS_OF);
}

/* The prototype of a node type's interface in this realm. Owned. */
JSValue node_type_proto(JSContext *ctx, int node_type)
{
    JSValue proto;

    DCHECK(g_protos_ready, "a node type's interface was asked for before node_init declared the table");
    DCHECK(node_type > 0 && node_type < LXB_DOM_NODE_TYPE_LAST_ENTRY,
           "a node type the DOM does not have was asked for its interface");
    proto = JS_GetClassProto(ctx, g_type_class[node_type]);
    DCHECK(!JS_IsNull(proto),
           "a node type's interface was asked for in a realm that never built it — the component that claimed "
           "the type declares a per-realm install (core/realm.h), and a realm that skipped it has no prototype "
           "for nodes of that kind to wear");
    return proto;
}

JSValue node_proto(JSContext *ctx)
{
    JSValue proto;

    DCHECK(g_protos_ready, "Node.prototype was asked for before node_init declared the interface");
    proto = JS_GetClassProto(ctx, g_node_class);
    DCHECK(!JS_IsNull(proto), "Node.prototype was asked for in a realm that never ran node_install_protos");
    return proto;
}

void node_claim_type(int node_type, JSClassID cls)
{
    DCHECK(g_protos_ready, "a derived interface claimed a node type before node_init declared Node");
    DCHECK(node_type > 0 && node_type < LXB_DOM_NODE_TYPE_LAST_ENTRY,
           "a node type the DOM does not have was claimed");
    DCHECK(cls != 0, "a node type was claimed by no class — the claim is what names the per-realm prototype");
    DCHECK(g_type_class[node_type] == g_node_class,
           "two components claimed the same node type's interface — one of them would silently lose");
    g_type_class[node_type] = cls;
}

static NodeWrap *node_wrap_record(lxb_dom_node_t *n, JSContext *rctx)
{
    RealmWraps *rw;
    NodeWrap *w;

    if (n->user) return node_wrap_rec(n);
    DCHECK(rctx != NULL, "a node's record was made with no realm to report its references");
    DCHECK(n->type != LXB_DOM_NODE_TYPE_DOCUMENT || lxb_dom_interface_node(n->owner_document) == n,
           "the document of a fragment parse was given a record, and the parser frees it without one. Nothing asks a style or a "
           "wrapper of a tree that is still being parsed: css_cascade_tree_is_shown says which one is shown");
    rw = rwrap_of(rctx, true);
    if (rw->n == rw->cap) {
        int cap = rw->cap ? rw->cap * 2 : 16;
        lxb_dom_node_t **nodes = realloc(rw->nodes, (size_t)cap * sizeof *nodes);

        CHECK(nodes != NULL, "a realm's wrapper list could not grow: an entry with no list is a reference no "
                             "collector edge reports");
        rw->nodes = nodes;
        rw->cap = cap;
    }
    w = malloc(sizeof *w);
    CHECK(w != NULL, "a node's wrapper record could not be allocated: a dropped wrapper breaks node identity");
    w->obj = JS_UNDEFINED;
    w->realm = rctx;
    w->at = rw->n;
    w->slots = JS_UNDEFINED;
    n->user = w;
    rw->nodes[rw->n++] = n;
    g_wrap_n++;
    return w;
}

JSValue node_wrap(JSContext *ctx, lxb_dom_node_t *n)
{
    JSValue obj;

    if (!n)
        return JS_NULL;
    if (n->user && JS_IsObject(node_wrap_rec(n)->obj))
        return JS_DupValue(ctx, node_wrap_rec(n)->obj);

    DCHECK(g_protos_ready, "a node was wrapped before the DOM interfaces existed");
    DCHECK((int)n->type > 0 && (int)n->type < LXB_DOM_NODE_TYPE_LAST_ENTRY,
           "a Lexbor node carries a type the DOM does not define");
    DCHECK(n->type != LXB_DOM_NODE_TYPE_ELEMENT || g_element_resolver[LXB_NS_HTML] != NULL,
           "an Element node was wrapped before the HTML layer registered its interface resolver");
    /* The prototype is the one of the node's document's realm, and not of the flow that asks first: the node
       has one wrapper for every same-origin document, and a member runs in the realm its prototype came from. */
    JSContext *rctx = document_realm_of(n);
    uint32_t born;   /* the wrapper's generation is its realm's */
    {
        JSValue proto;
        uint32_t gen;

        DCHECK(rctx != NULL,
               "a node was wrapped in a document no realm was installed for — its prototype is that document's "
               "and there is none, so build the realm rather than lending it the wrapping flow's");
        /* An element's interface depends on its name (HTML §3.2.2), and a document's on the algorithm that
           created it (DOM §4.5). */
        proto = (n->type == LXB_DOM_NODE_TYPE_ELEMENT)
                    ? node_element_interface_proto(rctx, lxb_dom_interface_element(n))
              : (n->type == LXB_DOM_NODE_TYPE_DOCUMENT)
                    ? document_interface_proto(rctx, lxb_dom_interface_document(n))
                    : node_type_proto(rctx, (int)n->type);
        /* The wrapper gets its realm's generation. cow.c skips the capture of an object younger than a delta's
           fork, which is right for a wrapper only if it is no younger than the first fork that can reach the
           node. A realm built before every fork makes its wrappers baseline, so an expando is captured in every
           arm. A realm that a flow made after its fork is reachable from that flow alone, and baseline wrappers
           there would capture the flow's writes to its own document and keep the realm alive. The bracket spans
           the allocation only, because a fork inside it would restore the counter below its live value. */
        {
            JSValue global = JS_GetGlobalObject(rctx);

            born = JS_ObjFlowGen(global);
            JS_FreeValue(ctx, global);
        }
        /* Its birth is charged to no flow, or a path's work would depend on which flow read the node first. */
        gen = JS_FlowRealizeBegin(born);
        obj = JS_NewObjectProtoClass(ctx, proto, node_wrap_class(n));
        JS_FlowRealizeEnd(born, gen);
        JS_FreeValue(ctx, proto);
    }
    if (JS_IsException(obj))
        return obj;
    JS_SetOpaque(obj, n);

    {
        NodeWrap *w = node_wrap_record(n, rctx);

        DCHECK(JS_IsUndefined(w->obj), "a node was wrapped twice — the lookup above missed a wrapper the record "
                                       "then held, which is two JS objects for one node");
        /* A record made for internal slots alone has the node document's realm, and a move to another realm
           wraps first. */
        DCHECK(w->realm == rctx, "a node's record was made in a realm other than the one its wrapper is born in");
        DCHECKF(JS_ObjFlowGen(obj) == born,
                "a node's wrapper entered the identity table at generation %u, not its realm's %u — the table is a "
                "C map no property hook covers, so a wrapper younger than its realm is skipped as flow-private by "
                "a delta whose sibling the table hands it to", JS_ObjFlowGen(obj), born);
        w->obj = JS_DupValue(ctx, obj);   /* the realm's edge, released by node_wrap_release */
    }
    /* Web IDL §3.8's unforgeable members are part of the instance's birth. Captured as one flow's write, a
       sibling's switch-in would delete them from the wrapper they share. */
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) {
        cow_engine_write_begin();
        document_define_unforgeables(rctx, obj);
        cow_engine_write_end();
    }
    return obj;
}

/* The wrapper the node already has, or JS_UNDEFINED. Borrowed. For a question whose answer is kept on a
   wrapper: the parser asks some for every node, and must not wrap them all. */
JSValueConst node_wrap_peek(const lxb_dom_node_t *n)
{
    return n && n->user ? node_wrap_rec(n)->obj : JS_UNDEFINED;
}

JSValueConst node_internal_slots_peek(const lxb_dom_node_t *n)
{
    return n && n->user ? node_wrap_rec(n)->slots : JS_UNDEFINED;
}

JSValueConst node_internal_slots(lxb_dom_node_t *n)
{
    NodeWrap *w;
    uint32_t gen;

    DCHECK(n != NULL, "internal slots were asked for no node");
    DCHECK(n->user != NULL || document_realm_of(n) != NULL,
           "a node's internal slots were asked for in a document no realm was installed for — the record is "
           "reported by its node document's realm, so build that document's realm");
    w = node_wrap_record(n, document_realm_of(n));
    if (JS_IsUndefined(w->slots)) {
        /* Baseline and charged to no flow, for the wrapper's reasons in node_wrap. */
        gen = JS_FlowRealizeBegin(0);
        w->slots = JS_NewObjectProto(w->realm, JS_NULL);
        JS_FlowRealizeEnd(0, gen);
        CHECK(!JS_IsException(w->slots), "a node's internal-slot record could not be allocated");
    }
    return w->slots;
}

JSValue node_internal_slot(const lxb_dom_node_t *n, const char *name)
{
    JSValueConst slots = node_internal_slots_peek(n);
    JSContext *realm;
    JSValue v;
    JSAtom at;
    int r;

    DCHECK(name != NULL && *name, "an internal slot was read with no name");
    if (!JS_IsObject(slots)) return JS_UNINITIALIZED;
    realm = node_wrap_rec(n)->realm;
    at = JS_NewAtom(realm, name);
    CHECK(at != JS_ATOM_NULL, "an internal slot's name could not be interned");
    r = JS_GetOwnSlot(realm, &v, slots, at);
    JS_FreeAtom(realm, at);
    DCHECKF(r >= 0, "reading internal slot %s threw — the record has no prototype, accessor or Proxy", name);
    return r == 1 ? v : JS_UNINITIALIZED;
}

void node_internal_slot_set(JSContext *ctx, lxb_dom_node_t *n, const char *name, JSValueConst v)
{
    JSValueConst slots = node_internal_slots(n);
    JSAtom at;

    DCHECK(name != NULL && *name, "an internal slot was written with no name");
    DCHECK(!JS_IsUndefined(v) && !JS_IsUninitialized(v),
           "an internal slot was written with undefined — clearing is node_internal_slot_clear, a separate state");
    at = JS_NewAtom(ctx, name);
    CHECK(at != JS_ATOM_NULL, "an internal slot's name could not be interned");
    CHECK(JS_DefinePropertyValue(ctx, slots, at, JS_DupValue(ctx, v), JS_PROP_C_W_E) >= 0,
          "an internal slot could not be written to its record, which nothing but this engine can reach, freeze "
          "or give a prototype");
    JS_FreeAtom(ctx, at);
}

void node_internal_slot_clear(JSContext *ctx, lxb_dom_node_t *n, const char *name)
{
    JSValueConst slots = node_internal_slots_peek(n);
    JSAtom at;

    DCHECK(name != NULL && *name, "an internal slot was cleared with no name");
    if (!JS_IsObject(slots)) return;
    at = JS_NewAtom(ctx, name);
    CHECK(at != JS_ATOM_NULL, "an internal slot's name could not be interned");
    CHECK(JS_DeleteProperty(ctx, slots, at, 0) >= 0, "an internal slot could not be removed from its record");
    JS_FreeAtom(ctx, at);
}

/* Releases the node's wrapper record and takes the node out of its realm's list, whose last node fills the gap. */
static void node_wrap_release(JSRuntime *rt, lxb_dom_node_t *n)
{
    NodeWrap *w = node_wrap_rec(n);
    RealmWraps *rw = rwrap_of(w->realm, false);
    lxb_dom_node_t *last;

    DCHECK(rw != NULL && w->at >= 0 && w->at < rw->n && rw->nodes[w->at] == n,
           "a wrapped node's record names a slot of its realm's list that holds another node — the list and the "
           "records have come apart, so the realm's mark hook reports some other node's reference");
    last = rw->nodes[--rw->n];
    if (last != n) {
        rw->nodes[w->at] = last;
        node_wrap_rec(last)->at = w->at;
    }
    /* The wrapper is emptied first, because the page may still hold it: a NULL node fails its accessors'
       asserts, and a freed one would not. */
    if (JS_IsObject(w->obj)) JS_SetOpaque(w->obj, NULL);
    JS_FreeValueRT(rt, w->obj);
    JS_FreeValueRT(rt, w->slots);
    free(w);
    n->user = NULL;
    g_wrap_n--;
}

/* Nothing to release: the node's record owns the wrapper, and not the other way round. A wrapper that lived
   only while the page held it would be made again at almost every access of the tree. */
static void node_finalizer(JSRuntime *rt, JSValue val) { (void)rt; (void)val; }

/* Releases the record of a node being destroyed. Every free of a node calls it, through
   core/dom/node_interface.c's destroy or, for an Attr, attr_list.c's dom_attr_destroy, because the next node at
   the same address must not inherit the wrapper. */
void node_wrap_forget(lxb_dom_node_t *n)
{
    if (!n || !n->user)
        return;                       /* never wrapped */
    DCHECK(g_agent_rt != NULL,
           "a wrapped node was destroyed with no agent runtime to release its wrapper to — the map is holding "
           "a strong reference this cannot free, so either the wrap happened before node_init named the "
           "runtime or a document is being torn down after JS_FreeRuntime with the map still live");
    node_wrap_release(g_agent_rt, n);
}

void node_wrap_realm_mark(JSRuntime *rt, JSContext *realm, JS_MarkFunc *mark_func)
{
    RealmWraps *rw = rwrap_of(realm, false);

    if (!rw) return;
    for (int i = 0; i < rw->n; i++) {
        const NodeWrap *w = node_wrap_rec(rw->nodes[i]);

        DCHECK(w != NULL && w->realm == realm && w->at == i,
               "a realm's wrapper list names a node whose record is absent or belongs to another realm or slot");
        if (!JS_MarkReaches(mark_func, rw->nodes[i]->timeline)) continue;
        JS_MarkValue(rt, w->obj, mark_func);
        JS_MarkValue(rt, w->slots, mark_func);
    }
}

void node_wrap_realm_teardown(JSContext *realm)
{
    RealmWraps *rw = rwrap_of(realm, false);

    if (!rw) return;
    while (rw->n > 0) {
        lxb_dom_node_t *n = rw->nodes[rw->n - 1];

        /* A node that was adopted into a document that survives this realm: the residual at RealmWraps. */
        node_wrap_release(g_agent_rt, n);
        rw = rwrap_of(realm, false);
    }
    rwrap_remove(realm);
}

/* NULL before node_init and after node_free, when no node has a record. main.c destroys the page's document
   after JS_FreeRuntime. */
JSRuntime *node_agent_runtime(void)
{
    return g_agent_rt;
}

/* The args pool entries of this file's members. Their prototypes are built per realm, in node_install_protos. */
static int g_id_cd[5] = { -1, -1, -1, -1, -1 };   /* §4.10's five operations, by magic */
static int g_id_nodevalue = -1, g_id_textcontent = -1, g_id_textcontent_get = -1, g_id_data = -1,
           g_id_lookup_prefix = -1, g_id_lookup_ns = -1, g_id_default_ns = -1, g_id_root = -1,
           g_id_split_text = -1, g_id_text_ctor = -1, g_id_comment_ctor = -1, g_id_pi_ctor = -1;
/* §4.13's attribute members, by magic. */
static int g_id_pi_read[4] = { -1, -1, -1, -1 };    /* hasAttributes, getAttributeNames, getAttribute, hasAttribute */
static int g_id_pi_write[3] = { -1, -1, -1 };       /* setAttribute, removeAttribute, toggleAttribute */

/* The constructors of §4.11's Text (magic 0) and §4.14's Comment (1), whose `data` defaults to the empty
   string. The node is in the document associated with the realm's global. */
static JSValue js_cd_ctor(JSContext *ctx, JSValueConst new_target, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_document_t *doc = document_associated(ctx);
    lxb_dom_node_t *made;
    const char *s = "";
    size_t len = 0;
    JSValue r;

    (void)new_target;
    DCHECK(magic == 0 || magic == 1, "§4.11's and §4.14's shared constructor body was reached with a magic "
                                     "naming neither Text nor Comment");
    /* The Document and not its root element, which the page may have removed. A CHECK, because a release build
       would read through it. */
    CHECK(doc != NULL, "a CharacterData constructor ran in a realm with no associated Document — its own step "
                       "is \"set this's node document to current global object's associated Document\", and "
                       "there is no document for that step to name");
    /* An unknown crosses the conversion, and its shape becomes the node's data. A string keeps its length,
       since it may hold U+0000. */
    if (argc >= 1) {
        if (concolic_is(argv[0])) {
            s = concolic_name_cstr(ctx, argv[0]);
            if (!s) return JS_EXCEPTION;
            len = strlen(s);
        } else {
            s = JS_ToCStringLen(ctx, &len, argv[0]);
            if (!s) return JS_EXCEPTION;
        }
    }
    if (magic == 0) {
        lxb_dom_text_t *t = lxb_dom_document_create_text_node(doc, (const lxb_char_t *)s, len);
        CHECK(t != NULL, "new Text(): the Lexbor node allocation failed — handing back a null the page cannot "
                         "tell from a node it never asked for is not an option");
        made = lxb_dom_interface_node(t);
    } else {
        lxb_dom_comment_t *c = lxb_dom_document_create_comment(doc, (const lxb_char_t *)s, len);
        CHECK(c != NULL, "new Comment(): the Lexbor node allocation failed — handing back a null the page "
                         "cannot tell from a node it never asked for is not an option");
        made = lxb_dom_interface_node(c);
    }
    dom_cow_note_created(made);   /* this flow made it */
    if (argc >= 1) JS_FreeCString(ctx, s);
    r = node_wrap(ctx, made);
    return r;
}

/* §4.13's constructor(target, data), in the document associated with the realm's global. An unknown argument is
   read by its shape.

   Named residual. Not covered: an unknown target, whose shape is never an XML Name, so step 1 throws in every
   world. Next diff builds: the fork over step 1's predicate that document.c's createProcessingInstruction makes.
   Absence shows as: such a construction throws an InvalidCharacterError where a browser may make a node. */
static JSValue js_pi_ctor(JSContext *ctx, JSValueConst new_target, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_document_t *doc = document_associated(ctx);
    const char *target = NULL, *data = "";
    size_t tlen = 0, dlen = 0;
    JSValue r;

    (void)new_target; (void)magic;
    CHECK(doc != NULL, "§4.13's constructor ran in a realm with no associated Document — its own step 1 is "
                       "\"set this's node document to current global object's associated Document\", and there "
                       "is no document for that step to name");
    DCHECK(argc >= 1, "§4.13's constructor reached its body with no target — it declares a REQUIRED DOMString "
                      "at position 0, so Web IDL §3.6 Overload resolution algorithm's arity check has already "
                      "thrown for a call that passed none");
    if (concolic_is(argv[0])) {
        target = concolic_name_cstr(ctx, argv[0]);
        if (!target) return JS_EXCEPTION;
        tlen = strlen(target);
    } else {
        target = JS_ToCStringLen(ctx, &tlen, argv[0]);
        if (!target) return JS_EXCEPTION;
    }
    /* The default is the empty string. */
    if (argc >= 2) {
        if (concolic_is(argv[1])) {
            data = concolic_name_cstr(ctx, argv[1]);
            if (!data) { JS_FreeCString(ctx, target); return JS_EXCEPTION; }
            dlen = strlen(data);
        } else {
            data = JS_ToCStringLen(ctx, &dlen, argv[1]);
            if (!data) { JS_FreeCString(ctx, target); return JS_EXCEPTION; }
        }
    }
    r = node_pi_create(ctx, doc, target, tlen, data, dlen);
    if (argc >= 2) JS_FreeCString(ctx, data);
    JS_FreeCString(ctx, target);
    return r;
}

void node_init(JSContext *ctx)
{
    JSClassDef def = { "Node", .finalizer = node_finalizer };
    JSClassDef cd_def = { "CharacterData" }, tx_def = { "Text" }, cm_def = { "Comment" },
               cs_def = { "CDATASection" }, pi_def = { "ProcessingInstruction" };
    static const IdlArgType ROOT_ARGS[1] = { IDL_DICT };
    static const IdlDictMember ROOT_OPTS[] = { { "composed", IDL_BOOLEAN } };
    int i;

    if (g_protos_ready) {
        /* One agent is one runtime: the wrapper records are freed through it. */
        DCHECK(g_agent_rt == JS_GetRuntime(ctx),
               "the DOM was declared a second time from a DIFFERENT runtime — the wrapper identity map is one "
               "table keyed on a raw node address, so two runtimes would be holding references into each "
               "other's heaps through it");
        return;    /* element.c asks for the base before it declares Element */
    }
    g_agent_rt = JS_GetRuntime(ctx);
    DCHECK(g_atom_pi_attrs == JS_ATOM_NULL,
           "node_init ran twice in one runtime — §4.13's attribute-map slot key is a Symbol, so a second one "
           "would leave every map written under the first invisible under the second");
    g_pi_attrs_key = JS_NewPrivateSymbol(ctx, "processingInstructionAttributeMap");
    CHECK(!JS_IsException(g_pi_attrs_key),
          "§4.13's attribute-map slot key allocation failed");
    g_atom_pi_attrs = JS_ValueToAtom(ctx, g_pi_attrs_key);
    CHECK(g_atom_pi_attrs != JS_ATOM_NULL, "§4.13's attribute-map slot key could not be interned");
    event_target_set_tree(&NODE_EVENT_TREE);
    engine_set_wrap_stats(node_wrap_stats);

    JS_NewClassID(JS_GetRuntime(ctx), &g_node_class);
    JS_NewClass(JS_GetRuntime(ctx), g_node_class, &def);
    agent_state_class("element", &g_node_class, "DOM §4.4 \"Interface Node\"'s class");
    JS_NewClassID(JS_GetRuntime(ctx), &g_chardata_class);
    JS_NewClass(JS_GetRuntime(ctx), g_chardata_class, &cd_def);
    agent_state_class("element", &g_chardata_class, "DOM §4.10 \"Interface CharacterData\"'s class");
    JS_NewClassID(JS_GetRuntime(ctx), &g_text_class);
    JS_NewClass(JS_GetRuntime(ctx), g_text_class, &tx_def);
    agent_state_class("element", &g_text_class, "DOM §4.11 \"Interface Text\"'s class");
    JS_NewClassID(JS_GetRuntime(ctx), &g_comment_class);
    JS_NewClass(JS_GetRuntime(ctx), g_comment_class, &cm_def);
    agent_state_class("element", &g_comment_class, "DOM §4.14 \"Interface Comment\"'s class");
    JS_NewClassID(JS_GetRuntime(ctx), &g_cdata_class);
    JS_NewClass(JS_GetRuntime(ctx), g_cdata_class, &cs_def);
    agent_state_class("element", &g_cdata_class, "DOM §4.12 \"Interface CDATASection\"'s class");
    JS_NewClassID(JS_GetRuntime(ctx), &g_pi_class);
    JS_NewClass(JS_GetRuntime(ctx), g_pi_class, &pi_def);
    agent_state_class("element", &g_pi_class,
                      "DOM §4.13 \"Interface ProcessingInstruction\"'s class");

    /* Every node kind is a Node until a component claims it. The table holds copies of class ids declared as
       agent state above, so it is not declared itself: core/platform.c would count the copies as classes that
       nothing made. Its readers are gated on g_protos_ready, and it is filled again for every agent. */
    for (i = 0; i < LXB_DOM_NODE_TYPE_LAST_ENTRY; i++)
        g_type_class[i] = g_node_class;
    g_protos_ready = 1;
    node_claim_type(LXB_DOM_NODE_TYPE_TEXT, g_text_class);
    node_claim_type(LXB_DOM_NODE_TYPE_COMMENT, g_comment_class);
    node_claim_type(LXB_DOM_NODE_TYPE_CDATA_SECTION, g_cdata_class);
    node_claim_type(LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION, g_pi_class);

    g_id_nodevalue = idl_setter_id(ctx, IDL_DOMSTRING_NULLABLE, false, js_cd_set_data, 1);
    g_id_textcontent = idl_setter_id_step(ctx, IDL_DOMSTRING_NULLABLE, false, &NODE_TEXT_SET_STEP, 0);
    g_id_textcontent_get = idl_getter_id_step(ctx, &NODE_TEXT_STEP, NODE_TEXT_DESCENDANTS_OF);
    /* `data` is [LegacyNullToEmptyString]. */
    g_id_data = idl_setter_id(ctx, IDL_DOMSTRING, true, js_cd_set_data, 0);
    {
        static const IdlArgType CD_UL_UL[2]     = { IDL_UNSIGNED_LONG, IDL_UNSIGNED_LONG };
        static const IdlArgType CD_STR[1]       = { IDL_DOMSTRING };
        static const IdlArgType CD_UL_STR[2]    = { IDL_UNSIGNED_LONG, IDL_DOMSTRING };
        static const IdlArgType CD_UL_UL_STR[3] = { IDL_UNSIGNED_LONG, IDL_UNSIGNED_LONG, IDL_DOMSTRING };
        /* Each member has its own step list over the one body, so that a parked flow can name its member. */
        g_id_cd[0] = idl_method_id_step(ctx, CD_UL_UL,     2, NULL, 0, &CD_SUBSTRING_STEP, 0);
        g_id_cd[1] = idl_method_id_step(ctx, CD_STR,       1, NULL, 0, &CD_APPEND_STEP,    1);
        g_id_cd[2] = idl_method_id_step(ctx, CD_UL_STR,    2, NULL, 0, &CD_INSERT_STEP,    2);
        g_id_cd[3] = idl_method_id_step(ctx, CD_UL_UL,     2, NULL, 0, &CD_DELETE_STEP,    3);
        g_id_cd[4] = idl_method_id_step(ctx, CD_UL_UL_STR, 3, NULL, 0, &CD_REPLACE_STEP,   4);
        g_id_split_text = idl_method_id_step(ctx, CD_UL_UL, 1, NULL, 0, &CD_SPLIT_STEP, 0);
        g_id_text_ctor = idl_method_id(ctx, CD_STR, 1, js_cd_ctor, 0);
        idl_optional_from(0);
        g_id_comment_ctor = idl_method_id(ctx, CD_STR, 1, js_cd_ctor, 1);
        idl_optional_from(0);
    }
    {
        /* `force` is an IDL_BOOLEAN, so an unknown forks at the conversion. */
        static const IdlArgType PI_NAME[1]   = { IDL_DOMSTRING };
        static const IdlArgType PI_NAME_VAL[2] = { IDL_DOMSTRING, IDL_DOMSTRING };
        static const IdlArgType PI_TOGGLE[2] = { IDL_DOMSTRING, IDL_BOOLEAN };
        static const IdlArgType PI_CTOR[2]   = { IDL_DOMSTRING, IDL_DOMSTRING };

        g_id_pi_read[0]  = idl_method_id(ctx, NULL, 0, js_pi_attr_read, 0);
        g_id_pi_read[1]  = idl_method_id(ctx, NULL, 0, js_pi_attr_read, 1);
        g_id_pi_read[2]  = idl_method_id(ctx, PI_NAME, 1, js_pi_attr_read, 2);
        g_id_pi_read[3]  = idl_method_id(ctx, PI_NAME, 1, js_pi_attr_read, 3);
        g_id_pi_write[0] = idl_method_id(ctx, PI_NAME_VAL, 2, js_pi_attr_write, 0);
        g_id_pi_write[1] = idl_method_id(ctx, PI_NAME, 1, js_pi_attr_write, 1);
        g_id_pi_write[2] = idl_method_id(ctx, PI_TOGGLE, 2, js_pi_attr_write, 2);
        idl_optional_from(1);
        g_id_pi_ctor = idl_method_id(ctx, PI_CTOR, 2, js_pi_ctor, 0);
        idl_optional_from(1);
    }
    g_id_lookup_prefix = idl_method_id_step(ctx, IDL_1NSTR, 1, NULL, 0, &NODE_NS_STEP, 0);
    idl_this_iface(node_is_value, "Node");
    g_id_lookup_ns = idl_method_id_step(ctx, IDL_1NSTR, 1, NULL, 0, &NODE_NS_STEP, 1);
    idl_this_iface(node_is_value, "Node");
    g_id_default_ns = idl_method_id_step(ctx, IDL_1NSTR, 1, NULL, 0, &NODE_NS_STEP, 2);
    idl_this_iface(node_is_value, "Node");
    g_id_root = idl_method_id_dict(ctx, ROOT_ARGS, 1, ROOT_OPTS,
                                   (int)(sizeof(ROOT_OPTS) / sizeof(ROOT_OPTS[0])), js_node_root, 0);
    idl_this_iface(node_is_value, "Node");
    idl_optional_from(0);
    node_declare_walkers(ctx);
    node_declare_mixins(ctx);
    realm_declare_intrinsic(node_install_protos);
    /* This file's agent state (core/agent_state.h), under the `element` row, because element_free calls
       node_free and then undoes that row. Declared here and not where each is set, because the registrars of
       the hook lists run once per registrant. */
    agent_state_flag("element", &g_protos_ready, "the DOM interface table, and this component's declaration latch");
    agent_state_ptr("element", &g_agent_rt, "the one runtime §4.4's classes and the wrapper map were declared in");
    agent_state_atom("element", &g_atom_pi_attrs, "DOM §4.13's attribute-map slot key, interned");
    agent_state_value("element", &g_pi_attrs_key, "DOM §4.13's attribute-map slot key, the Symbol itself");
    agent_state_flag("element", &g_wrap_n, "how many nodes of this agent hold a wrapper");
    agent_state_ptr("element", &g_rwraps, "the per-realm lists of the wrapper identity table's entries");
    agent_state_flag("element", &g_rwrap_n, "how many realms own wrapper entries");
    agent_state_flag("element", &g_rwrap_cap, "the per-realm wrapper list table's extent");
    agent_state_flag("element", &g_cc_hook_n, "DOM §4.2.3's children-changed-steps list, its length");
    agent_state_flag("element", &g_moving_hook_n, "DOM §4.2.3's moving-steps list, its length");
    /* The lists too, and not only their lengths, since a stale entry is a pointer into another component. */
    agent_state_zeroed("element", g_cc_hooks,
                       "DOM §4.2.3's children-changed-steps list — the hooks themselves");
    agent_state_zeroed("element", g_moving_hooks,
                       "DOM §4.2.3's moving-steps list — the hooks themselves");

    /* Declared as ids, whose released value is -1: idl_install_method_at refuses that, where a zero would
       install the pool's first entry under this member's name. */
    {
        static const char *const CD_WHAT[5] = {
            "DOM §4.10's `substringData` pool entry", "DOM §4.10's `appendData` pool entry",
            "DOM §4.10's `insertData` pool entry",    "DOM §4.10's `deleteData` pool entry",
            "DOM §4.10's `replaceData` pool entry",
        };
        static const char *const PI_READ_WHAT[4] = {
            "DOM §4.13's `hasAttributes` pool entry", "DOM §4.13's `getAttributeNames` pool entry",
            "DOM §4.13's `getAttribute` pool entry",  "DOM §4.13's `hasAttribute` pool entry",
        };
        static const char *const PI_WRITE_WHAT[3] = {
            "DOM §4.13's `setAttribute` pool entry", "DOM §4.13's `removeAttribute` pool entry",
            "DOM §4.13's `toggleAttribute` pool entry",
        };

        for (i = 0; i < (int)(sizeof(g_id_cd) / sizeof(g_id_cd[0])); i++)
            agent_state_id("element", &g_id_cd[i], CD_WHAT[i]);
        for (i = 0; i < (int)(sizeof(g_id_pi_read) / sizeof(g_id_pi_read[0])); i++)
            agent_state_id("element", &g_id_pi_read[i], PI_READ_WHAT[i]);
        for (i = 0; i < (int)(sizeof(g_id_pi_write) / sizeof(g_id_pi_write[0])); i++)
            agent_state_id("element", &g_id_pi_write[i], PI_WRITE_WHAT[i]);
    }
    agent_state_flag("element", &g_mixin_declared, "the node-mixin declaration latch mixin_install reads");
}

/* Builds this realm's Node, CharacterData, Text, Comment, CDATASection and ProcessingInstruction prototypes. */
void node_install_protos(JSContext *ctx)
{
    JSValue node_p, cd, prev;

    DCHECK(g_protos_ready, "a realm asked for Node.prototype before node_init declared the interface");
    prev = JS_GetClassProto(ctx, g_node_class);
    DCHECK(JS_IsNull(prev), "node_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);

    /* §4.4's Node inherits EventTarget. */
    node_p = event_target_derived_proto(ctx);
    idl_interface_tag(ctx, node_p, "Node");
    node_install_walkers(ctx, node_p);
    node_install_reads(ctx, node_p);
    idl_install_members(ctx, node_p, js_node_consts);
    idl_install_accessor_this(ctx, node_p, "nodeValue", js_cd_get_data, 1, g_id_nodevalue, node_is_value, "Node");
    idl_install_accessor_step(ctx, node_p, "textContent", g_id_textcontent_get, g_id_textcontent);
    idl_install_method(ctx, node_p, "lookupPrefix", g_id_lookup_prefix);
    idl_install_method(ctx, node_p, "lookupNamespaceURI", g_id_lookup_ns);
    idl_install_method(ctx, node_p, "isDefaultNamespace", g_id_default_ns);
    idl_install_method(ctx, node_p, "getRootNode", g_id_root);
    JS_SetClassProto(ctx, g_node_class, JS_DupValue(ctx, node_p));

    cd = JS_NewObjectProto(ctx, node_p);
    CHECK(!JS_IsException(cd), "CharacterData.prototype could not be allocated");
    idl_interface_tag(ctx, cd, "CharacterData");
    idl_install_accessor_this(ctx, cd, "length", js_cd_get_length, 0, -1, character_data_is, "CharacterData");
    idl_install_accessor_this(ctx, cd, "data", js_cd_get_data, 0, g_id_data, character_data_is, "CharacterData");
    {
        static const char *const CD_NAMES[5] = { "substringData", "appendData", "insertData",
                                                 "deleteData", "replaceData" };
        int k;
        for (k = 0; k < 5; k++)
            idl_install_method(ctx, cd, CD_NAMES[k], g_id_cd[k]);
    }
    node_install_child_mixin(ctx, cd, character_data_is, "CharacterData");
    node_install_non_doctype_child_mixin(ctx, cd, character_data_is, "CharacterData");
    {
        JSValue text_proto = JS_NewObjectProto(ctx, cd);
        JSValue comment_proto = JS_NewObjectProto(ctx, cd);
        CHECK(!JS_IsException(text_proto) && !JS_IsException(comment_proto),
              "a CharacterData-derived prototype could not be allocated");
        idl_interface_tag(ctx, text_proto, "Text");
        idl_install_method(ctx, text_proto, "splitText", g_id_split_text);
        idl_install_accessor(ctx, text_proto, "wholeText", js_text_whole, 0, -1);
        /* §4.2.9 "Mixin Slottable", which Text includes. */
        slot_install_slottable_mixin(ctx, text_proto);
        idl_interface_tag(ctx, comment_proto, "Comment");
        {
            /* §4.12's CDATASection has no members of its own. §4.13's `sheet` is CSSOM's LinkStyle, which the
               stylesheet component owns. */
            JSValue cdata_proto = JS_NewObjectProto(ctx, text_proto);
            JSValue pi_proto = JS_NewObjectProto(ctx, cd);
            CHECK(!JS_IsException(cdata_proto) && !JS_IsException(pi_proto),
                  "a CharacterData-derived prototype could not be allocated");
            idl_interface_tag(ctx, cdata_proto, "CDATASection");
            idl_interface_tag(ctx, pi_proto, "ProcessingInstruction");
            idl_install_accessor(ctx, pi_proto, "target", js_pi_target, 0, -1);
            DCHECK(g_id_pi_read[0] >= 0 && g_id_pi_write[0] >= 0,
                   "a realm asked for ProcessingInstruction.prototype before node_init declared §4.13's "
                   "attribute-map members");
            idl_install_method(ctx, pi_proto, "hasAttributes", g_id_pi_read[0]);
            idl_install_method(ctx, pi_proto, "getAttributeNames", g_id_pi_read[1]);
            idl_install_method(ctx, pi_proto, "getAttribute", g_id_pi_read[2]);
            idl_install_method(ctx, pi_proto, "hasAttribute", g_id_pi_read[3]);
            idl_install_method(ctx, pi_proto, "setAttribute", g_id_pi_write[0]);
            idl_install_method(ctx, pi_proto, "removeAttribute", g_id_pi_write[1]);
            idl_install_method(ctx, pi_proto, "toggleAttribute", g_id_pi_write[2]);
            JS_SetClassProto(ctx, g_cdata_class, cdata_proto);
            JS_SetClassProto(ctx, g_pi_class, pi_proto);
        }
        JS_SetClassProto(ctx, g_text_class, text_proto);
        JS_SetClassProto(ctx, g_comment_class, comment_proto);
    }
    JS_SetClassProto(ctx, g_chardata_class, cd);
    JS_FreeValue(ctx, node_p);
}

JSValue node_chardata_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_chardata_class);
    DCHECK(!JS_IsNull(proto), "CharacterData.prototype was asked for in a realm that never ran its install");
    return proto;
}

/* The interface object of an interface that declares no constructor. */
static JSValue js_node_iface_ctor(JSContext *ctx, JSValueConst nt, int argc, JSValueConst *argv)
{
    (void)nt; (void)argc; (void)argv;
    return JS_ThrowTypeError(ctx, "Illegal constructor");
}

void node_install_interface(JSContext *ctx, JSValueConst global, const char *name, JSValueConst proto)
{
    node_install_interface_ctor(ctx, global, name, proto,
                                JS_NewCFunction2(ctx, js_node_iface_ctor, name, 0, JS_CFUNC_constructor, 0));
}

void node_install_interface_ctor(JSContext *ctx, JSValueConst global, const char *name, JSValueConst proto,
                                 JSValue ctor)
{
    DCHECK(JS_IsObject(proto), "a DOM interface object was installed with no prototype behind it");
    CHECK(!JS_IsException(ctor), "a DOM interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    /* Web IDL §3.7.1 "Interface object": its [[Prototype]] is the inherited interface's object, which is how
       `Text.ELEMENT_NODE` finds Node's constant. */
    idl_interface_object_inherit(ctx, ctor, proto);
    idl_define_global_property_reference(ctx, global, name, ctor);
}

void node_install_interfaces(JSContext *ctx, JSValueConst global)
{
    DCHECK(g_protos_ready, "the DOM interface objects were installed before node_init built their prototypes");
    {
        JSValue np = node_proto(ctx), cdp = node_chardata_proto(ctx);
        JSValue tp = node_type_proto(ctx, LXB_DOM_NODE_TYPE_TEXT);
        JSValue cmp = node_type_proto(ctx, LXB_DOM_NODE_TYPE_COMMENT);
        /* Web IDL §3.7.5 "Constants" puts them on the interface object too. */
        JSValue node_ctor = idl_interface_object(ctx, "Node", np);
        idl_install_members(ctx, node_ctor, js_node_consts);
        node_install_interface_ctor(ctx, global, "Node", np, node_ctor);
        node_install_interface(ctx, global, "CharacterData", cdp);
        DCHECK(g_id_text_ctor >= 0 && g_id_comment_ctor >= 0,
               "Text and Comment were installed before node_init declared §4.11's and §4.14's constructors");
        node_install_interface_ctor(ctx, global, "Text", tp,
                                    idl_step_constructor(ctx, "Text", g_id_text_ctor));
        JSValue csp = node_type_proto(ctx, LXB_DOM_NODE_TYPE_CDATA_SECTION);
        JSValue pip = node_type_proto(ctx, LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION);
        node_install_interface_ctor(ctx, global, "Comment", cmp,
                                    idl_step_constructor(ctx, "Comment", g_id_comment_ctor));
        node_install_interface(ctx, global, "CDATASection", csp);
        DCHECK(g_id_pi_ctor >= 0,
               "ProcessingInstruction was installed before node_init declared §4.13's constructor");
        node_install_interface_ctor(ctx, global, "ProcessingInstruction", pip,
                                    idl_step_constructor(ctx, "ProcessingInstruction", g_id_pi_ctor));
        JS_FreeValue(ctx, np); JS_FreeValue(ctx, cdp);
        JS_FreeValue(ctx, tp); JS_FreeValue(ctx, cmp);
        JS_FreeValue(ctx, csp); JS_FreeValue(ctx, pip);
    }
}


void node_free(JSRuntime *rt)
{
    int i;
    /* Both are pointers into this file. The claimant releases them, and the receivers assert it. */
    event_target_set_tree(NULL);
    engine_set_wrap_stats(NULL);
    for (int ns = 0; ns < LXB_NS__LAST_ENTRY; ns++)
        DCHECK(g_element_resolver[ns] == NULL,
               "a namespace's element-interface resolver was still registered when the node layer was released — "
               "core/html/html_element.c and core/svg/svg_element.c claim theirs and give them back at their "
               "frees, which the DOM group's own cascade runs first");
    /* Before the walk below, which frees every record through `rt`. */
    DCHECK(g_agent_rt == NULL || g_agent_rt == rt,
           "the node layer is being released by a runtime that is not the one that declared it — the identity "
           "map holds a reference per node belonging to that other runtime, and this release would free them "
           "through this one");
    g_agent_rt = NULL;
    /* A map stored under this key is on a wrapper that the walk below releases. */
    JS_FreeAtomRT(rt, g_atom_pi_attrs);
    g_atom_pi_attrs = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_pi_attrs_key);
    g_pi_attrs_key = JS_UNDEFINED;
    for (i = 0; i < g_rwrap_cap; i++) {
        while (g_rwraps[i].realm && g_rwraps[i].n > 0)
            node_wrap_release(rt, g_rwraps[i].nodes[g_rwraps[i].n - 1]);
        free(g_rwraps[i].nodes);
    }
    DCHECK(g_wrap_n == 0, "a wrapper record survived the walk over every realm's list — a record no list names");
    free(g_rwraps);
    g_rwraps = NULL; g_rwrap_n = g_rwrap_cap = 0;
    g_protos_ready = 0;
    /* Lets element_free undo this file's agent state (core/agent_state.h's agent_state_reached). */
    agent_state_reached("element");
}
