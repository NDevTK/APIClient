/* DECLARATIVE SHADOW ROOTS — HTML §4.12.3's six `<template>` content attributes, the two reflections that are
 * not plain mirrors, and HTML §13.2.6.4.4 The "in head" insertion mode's template start tag steps from "If
 * template's shadowrootmode attribute is not in the None state".
 *
 * A document parse runs the steps at the start tag (declarative_shadow_start_tag, through lexbor's tree builder):
 * the template is pushed and never inserted, and the shadow root attached to the current node becomes its
 * template contents, so the parser inserts what follows into the shadow tree and a script after the template
 * reads the host's shadow root. A fragment parse runs no page code between its tokens and runs the same steps
 * over the tree it built (declarative_shadow_parsed), moving the contents lexbor collected into the shadow root.
 *
 * "Attach a shadow root" throws `NotSupportedError` for an invalid host name or a custom element that disables
 * shadows, and the standard catches it and inserts the template instead: a parse never throws at the page. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "quickjs.h"
#include "core/dom/document.h"   /* document_realm_of: the host's realm, which the wrapper is minted in */
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/node_insert.h"   /* the steps a parser's insert owes, once the contents are the shadow root's */
#include "core/dom/shadow_root.h"
#include "core/dom/slot.h"
#include "core/html/declarative_shadow.h"
#include "core/html/custom_elements.h"
#include "core/idl_args.h"
#include "solver/dom_cow.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

static int g_ready;
static int g_id_enum_set[2] = { -1, -1 };   /* one per enumerated reflection — see the table below */

/* ---- HTML §4.12.3's content attributes ------------------------------------------------------------------- */

/* §2.3.3 Keywords and enumerated attributes: a keyword is matched ASCII case-insensitively. `strcasecmp`
   is the LOCALE's answer, and the standard's is ASCII's — a Turkish locale folds `I` to `ı` and would
   fail to recognise `shadowrootmode="OPEN"`. One comparison, written once, over a length the caller already has. */
static bool ascii_ieq(const char *a, size_t an, const char *b)
{
    size_t i;

    if (strlen(b) != an) return false;
    for (i = 0; i < an; i++) {
        char x = a[i];
        if (x >= 'A' && x <= 'Z') x = (char)(x - 'A' + 'a');
        if (x != b[i]) return false;
    }
    return true;
}

/* A content attribute's value, or NULL when the element does not have it — the read both the reflections and
   the parser step are built on. Borrowed from lexbor's own storage. */
static const char *attr_of(const lxb_dom_element_t *el, const char *name, size_t *plen)
{
    const lxb_char_t *v;
    size_t vl = 0;

    v = lxb_dom_element_get_attribute((lxb_dom_element_t *)el, (const lxb_char_t *)name, strlen(name), &vl);
    *plen = vl;
    return (const char *)v;
}

/* §2.3.2 a BOOLEAN attribute is its PRESENCE: `shadowrootclonable=""` and `shadowrootclonable="false"` both
   mean true, which is why this cannot be a value test. */
static bool bool_attr(const lxb_dom_element_t *el, const char *name)
{
    size_t vl = 0;

    return attr_of(el, name, &vl) != NULL;
}

/* THE TWO ENUMERATED ATTRIBUTES, as the table their reflections and the parser step both read. `states` lists
   the keywords in canonical form; `missing_invalid` is BOTH the missing value default and the invalid value
   default, which for these two attributes are the same state — index -1 for `shadowrootmode`'s None state,
   which has no keyword, and 0 for `shadowrootslotassignment`'s Named. */
typedef struct { const char *attr; const char *const *states; int missing_invalid; } DsdEnum;
static const char *const DSD_MODE_STATES[] = { "open", "closed", NULL };
static const char *const DSD_SLOT_STATES[] = { "named", "manual", NULL };
enum { DSD_MODE = 0, DSD_SLOT_ASSIGNMENT };
static const DsdEnum DSD_ENUM[] = {
    { "shadowrootmode",           DSD_MODE_STATES, -1 },
    { "shadowrootslotassignment", DSD_SLOT_STATES,  0 },
};

/* WHICH STATE this element's attribute is in, as an index into `states` — or the attribute's missing/invalid
   value default, which is the whole of what "invalid value default" means. */
static int enum_state(const lxb_dom_element_t *el, int which)
{
    const DsdEnum *e = &DSD_ENUM[which];
    size_t vl = 0;
    const char *v = attr_of(el, e->attr, &vl);
    int i;

    if (!v) return e->missing_invalid;
    for (i = 0; e->states[i]; i++)
        if (ascii_ieq(v, vl, e->states[i])) return i;
    return e->missing_invalid;
}

/* §2.6.1's getter for a reflected enumerated attribute LIMITED TO ONLY KNOWN VALUES: return the CANONICAL
   keyword of the state the attribute's value corresponds to, or "" when that state has no keyword. So
   `shadowRootMode` answers "closed" for `shadowrootmode="CLOSED"` and "" for `shadowrootmode="nonsense"`,
   while `shadowRootSlotAssignment` answers "named" for both an absent attribute and a nonsense one — the two
   attributes differ only in which state their invalid value default is. */
static JSValue js_tpl_enum_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    int state;

    DCHECK(magic >= 0 && magic < (int)(sizeof(DSD_ENUM) / sizeof(DSD_ENUM[0])),
           "a §4.12.3 enumerated reflection was installed with a magic the table does not name");
    /* WEB IDL §3.7.6 Attributes' BRAND CHECK, and it is a THROW rather than an assert: a page reaches an
       accessor off
       the prototype with `.call` on anything it likes, so "the receiver is a <template>" is the PAGE's input
       and not this engine's invariant. */
    if (!el || !lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_TEMPLATE))
        return JS_ThrowTypeError(ctx, "an HTMLTemplateElement member was read on something that is not a "
                                      "<template> element");
    state = enum_state(el, magic);
    if (state < 0) return JS_NewStringLen(ctx, "", 0);
    return JS_NewString(ctx, DSD_ENUM[magic].states[state]);
}

/* §2.6.1's setter for the same: "set the content attribute to the given value", verbatim. The mapping to a
   state happens on the way OUT, which is why `t.shadowRootMode = "blah"` leaves `shadowrootmode="blah"` on the
   element and reads back as "". */
static JSValue js_tpl_enum_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);

    DCHECK(magic >= 0 && magic < (int)(sizeof(DSD_ENUM) / sizeof(DSD_ENUM[0])),
           "a §4.12.3 enumerated reflection was installed with a magic the table does not name");
    if (!el || !lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_TEMPLATE))
        return JS_ThrowTypeError(ctx, "an HTMLTemplateElement member was written on something that is not a "
                                      "<template> element");
    /* The declaration's IDL_DOMSTRING ran the page's `toString` before this body, and passes unknown external input
       through as itself, which the attribute write carries with its source (element_attr_set_value). */
    DCHECK(JS_IsString(val) || concolic_is(val),
           "a reflected DOMString reached its setter unconverted — the declaration is what converts it, and "
           "running the page's toString from here is the drive-to-completion the flow machinery exists to avoid");
    element_attr_set_value(ctx, this_val, DSD_ENUM[magic].attr, val);
    return JS_UNDEFINED;
}

/* ---- HTML §13.2.6.4.4's template start tag ---------------------------------------------------------------- */

/* The steps from "If template's shadowrootmode attribute is not in the None state" for a host the caller has
   already found eligible: the shadow root attached to `host` with "Set shadow's declarative to true" and the
   keep-custom-element-registry-null flag done, or NULL when the template is to be inserted (the None state, a
   host that is already a shadow host, or a caught refusal). The answer is borrowed: the host's association owns
   it. */
static lxb_dom_node_t *dsd_attach(JSContext *ctx, lxb_dom_node_t *host, lxb_dom_element_t *t)
{
    JSValue host_wrap, current, registry, sr;
    lxb_dom_node_t *shadow;
    int mode = enum_state(t, DSD_MODE);
    bool keep_null = bool_attr(t, "shadowrootcustomelementregistry");

    if (mode < 0) return NULL;
    host_wrap = node_wrap(ctx, host);
    CHECK(JS_IsObject(host_wrap), "a declarative shadow host could not be wrapped");
    /* "If declarativeShadowHostElement is a shadow host, then insert an element at the adjusted insertion
       location with template": attach a shadow root's step 4 would otherwise empty the first root. */
    current = shadow_root_of_element_wrap(ctx, host_wrap);
    if (JS_IsObject(current)) {
        JS_FreeValue(ctx, current);
        JS_FreeValue(ctx, host_wrap);
        return NULL;
    }
    JS_FreeValue(ctx, current);
    /* "Let registry be null if template has a shadowrootcustomelementregistry attribute; otherwise
       declarativeShadowHostElement's node document's custom element registry." */
    registry = keep_null ? JS_NULL : custom_elements_document_registry(ctx);
    sr = shadow_root_attach(ctx, host_wrap, mode == 0 ? "open" : "closed",
                            bool_attr(t, "shadowrootdelegatesfocus"),
                            enum_state(t, DSD_SLOT_ASSIGNMENT) == 1 ? "manual" : "named",
                            bool_attr(t, "shadowrootclonable"), bool_attr(t, "shadowrootserializable"), registry);
    JS_FreeValue(ctx, registry);
    JS_FreeValue(ctx, host_wrap);
    if (JS_IsException(sr)) {
        /* "If an exception is thrown, then catch it and: insert an element at the adjusted insertion location
           with template ... Return." */
        JS_FreeValue(ctx, JS_GetException(ctx));
        return NULL;
    }
    shadow = node_of(sr);
    DCHECK(shadow_root_is(shadow), "attach a shadow root answered something that is not a shadow root");
    /* "Set shadow's available to element internals to true. Set shadow's declarative to true." Then, past "Set
       template's template contents to shadow", which is the caller's: "If template has a
       shadowrootcustomelementregistry attribute, then set shadow's keep custom element registry null to true." */
    shadow_root_mark_declarative(ctx, sr);
    if (keep_null) shadow_root_set_keep_registry_null(ctx, sr);
    JS_FreeValue(ctx, sr);
    return shadow;
}

lxb_dom_node_t *declarative_shadow_start_tag(lxb_dom_node_t *host, lxb_dom_element_t *t)
{
    JSContext *ctx;

    DCHECK(g_ready, "the parser's declarative shadow roots ran before declarative_shadow_init");
    DCHECK(host != NULL && host->type == LXB_DOM_NODE_TYPE_ELEMENT && t != NULL &&
           lxb_html_tree_node_is(lxb_dom_interface_node(t), LXB_TAG_TEMPLATE) &&
           lxb_dom_interface_node(t)->parent == NULL,
           "HTML §13.2.6.4.4's start tag steps ran for a current node that is not an element, or for a template "
           "that is missing or already inserted");
    ctx = document_realm_of(host);
    DCHECK(ctx != NULL, "a parser whose allow declarative shadow roots is true parsed into a Document with no "
                        "realm: HTML §7.5.2 creates that parser for a Document §7.5.1 installed first");
    return dsd_attach(ctx, host, t);
}

/* The trees still to walk: a `<template>`'s contents and a shadow root each hang off a node rather than being a
   child of it, and both can hold another `<template shadowrootmode>`. Explicit storage, because the nesting is
   the page's. */
typedef struct { lxb_dom_node_t **v; int n, cap; } DsdTrees;

static void dsd_push(DsdTrees *t, lxb_dom_node_t *tree)
{
    if (!tree) return;
    if (t->n == t->cap) {
        int want = t->cap ? t->cap * 2 : 8;
        lxb_dom_node_t **v = lexbor_realloc(t->v, sizeof(*v) * (size_t)want);
        CHECK(v != NULL, "the declarative shadow root walk could not grow its list of trees — dropping one "
                         "leaves a shadow tree the parser wrote with its own <template> unconverted");
        t->v = v;
        t->cap = want;
    }
    t->v[t->n++] = tree;
}

/* A `<template>`'s template contents. Every template element has one — §4.12.3 establishes it when the element
   is created, and lexbor's template interface constructor is where that happens here. */
static lxb_dom_node_t *template_contents(lxb_dom_node_t *n)
{
    lxb_html_template_element_t *t = lxb_html_interface_template(n);

    DCHECK(t->content != NULL && t->declarative_shadow == NULL,
           "a <template> in a fragment parse's tree has no content fragment, or has a declarative shadow root — "
           "a fragment parser never runs the start tag steps, and §4.12.3 establishes the contents at creation");
    return &t->content->node;
}

void declarative_shadow_parsed(JSContext *ctx, lxb_dom_node_t *frag, bool allow)
{
    DsdTrees todo = { NULL, 0, 0 };

    DCHECK(g_ready, "the parser's declarative shadow roots ran before declarative_shadow_init");
    /* The step's second condition: a parser whose allow declarative shadow roots is false inserts every
       template. */
    if (!allow || !frag) return;
    dsd_push(&todo, frag);
    while (todo.n) {
        lxb_dom_node_t *root = todo.v[--todo.n], *n, *next;

        for (n = node_next_in(root, root); n; n = next) {
            lxb_dom_node_t *contents, *host, *shadow, *child, *cnext;

            next = node_next_in(n, root);
            if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || !lxb_html_tree_node_is(n, LXB_TAG_TEMPLATE))
                continue;
            contents = template_contents(n);
            host = n->parent;
            /* hostIsRoot: a top-level template's current node was the fragment parsing algorithm's root
               element, which the finished tree no longer has, so its parent is the fragment. A template whose
               parent is not an element sits in another template's contents, whose current node was that outer
               template, whose name attach a shadow root refuses. Either way the template stays one, and its
               contents are walked for a nested declarative shadow root. */
            shadow = host && host->type == LXB_DOM_NODE_TYPE_ELEMENT
                         ? dsd_attach(ctx, host, lxb_dom_interface_element(n)) : NULL;
            if (!shadow) {
                dsd_push(&todo, contents);
                continue;
            }
            /* "Set template's template contents to shadow": the contents lexbor collected are the shadow root's,
               in order. Both ends are this fragment parse's own trees, so the move is the private one; the host
               is not connected, so the insert that places the fragment runs their insertion steps. */
            for (child = contents->first_child; child; child = cnext) {
                cnext = child->next;
                dom_cow_move_private(contents, shadow, shadow, child);
                node_parser_insertion_steps(child);
            }
            /* The standard's template was only pushed onto the stack of open elements; this one is in the tree,
               and nothing can reach it again. */
            dom_cow_discard_private(root, n);
            /* §4.2.2.4 "assign slottables for a tree": the parsed shadow tree's slots never passed §4.2.3's
               insertion steps, and the host's children they hold are already in place. */
            slot_assign_for_a_tree(ctx, shadow);
            dsd_push(&todo, shadow);
        }
    }
    free(todo.v);
}

/* ---- declaration and installation --------------------------------------------------------------------------- */

/* The IDL name of each row, beside the content attribute it reflects, so the pair cannot drift. */
static const char *const DSD_ENUM_IDL[] = { "shadowRootMode", "shadowRootSlotAssignment" };

void declarative_shadow_init(JSContext *ctx)
{
    int i;

    DCHECK(!g_ready, "declarative_shadow_init ran twice — §4.12.3's members are declared once per AGENT");
    /* ONE SETTER BODY over the table, and one DECLARATION per row: the magic IS the row, and a setter carries
       its magic, so two rows sharing one id would write one attribute under two names. Declared here, at agent
       init, because a fresh id minted from a per-realm install is a member being minted per realm — which is
       what idl_declared_before_seal exists to catch. */
    for (i = 0; i < (int)(sizeof(DSD_ENUM) / sizeof(DSD_ENUM[0])); i++)
        g_id_enum_set[i] = idl_setter_id(ctx, IDL_DOMSTRING, false, js_tpl_enum_set, i);
    g_ready = 1;
}

void declarative_shadow_install_template_members(JSContext *ctx, JSValueConst template_proto)
{
    int i;

    DCHECK(g_ready, "§4.12.3's members were installed before declarative_shadow_init ran");
    for (i = 0; i < (int)(sizeof(DSD_ENUM) / sizeof(DSD_ENUM[0])); i++)
        idl_install_accessor(ctx, template_proto, DSD_ENUM_IDL[i], js_tpl_enum_get, i, g_id_enum_set[i]);
}

void declarative_shadow_free(void)
{
    int i;

    for (i = 0; i < (int)(sizeof(DSD_ENUM) / sizeof(DSD_ENUM[0])); i++)
        g_id_enum_set[i] = -1;
    g_ready = 0;
}
