/* THE Attr INTERFACE — DOM §4.9.2, and the NamedNodeMap §4.9.1 that holds them.
 *
 * `el.attributes` was absent, and so was every object behind it. That is a gap with a particular shape: the
 * loops a page writes over an element's attributes — copying them onto a clone, mirroring `data-*` onto a
 * component, deciding which to forward — are `for (const a of el.attributes)`, and with no attributes there is
 * no iteration and no error either. The loop body simply never runs, and the engine reports whatever the page
 * does without it.
 *
 * AN Attr IS A NODE. Lexbor already models it as one (LXB_DOM_NODE_TYPE_ATTRIBUTE), and this engine already
 * has one wrapper table keyed by node — so an Attr gets identity for free, and `el.attributes[0] ===
 * el.attributes[0]` holds for the same reason `el.firstChild === el.firstChild` does. What was missing was a
 * PROTOTYPE for that node type: node_wrap handed an attribute Node.prototype, so it answered nodeType 2 while
 * `name` and `value` were undefined. Registering the interface is the whole fix.
 *
 * A NamedNodeMap IS AN INDEXED INTERFACE with a named getter beside it, which is exactly what idl_indexed
 * already is — so this file declares the two backings and none of the lookup, the descriptor, the key
 * enumeration, `in`, or @@iterator.
 *
 * §4.9.2 SAYS Attr's value SETTER IS "set an existing attribute value", which is the same change steps
 * setAttribute runs — so it goes through the mutation chokepoint and carries taint, exactly as
 * `el.setAttribute` does. An attribute reached through `el.attributes.href` and written there is a per-flow
 * write like any other, or a forked arm reads its sibling's value. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/ns/ns.h>

#include "check.h"
#include "quickjs.h"
#include "solver/concolic.h"
#include "solver/dom_cow.h"
#include "core/agent_state.h"
#include "core/dom/attr.h"
#include "core/dom/attr_list.h"
#include "core/dom/element.h"
#include "core/dom/names.h"
#include "core/dom/node.h"
#include "core/html/trusted_types.h"
#include "core/idl_args.h"
#include "core/idl_index_arg.h"   /* §4.9.1's `item` takes an index unknown external input crosses AS ITSELF */
#include "core/realm.h"
#include "core/idl_indexed.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* PER REALM — §3.7. Held in quickjs's per-context class-proto slots; the node-type table names the CLASS. */
static JSClassID g_attr_class, g_nnm_class;
/* Declared once per AGENT (the IDL pool is sealed after agent init); installed per realm. */
static int g_set_value_id = -1, g_item_id = -1, g_get_named_id = -1, g_remove_named_id = -1,
           g_get_named_ns_id = -1, g_remove_named_ns_id = -1, g_set_named_id = -1,
           g_create_attr_id = -1, g_create_attr_ns_id = -1;
static JSValue g_nnm_key = JS_UNDEFINED;    /* the map's owner element, under a private Symbol */
static int     g_ready;

lxb_dom_attr_t *attr_node_of(JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);
    if (!n || n->type != LXB_DOM_NODE_TYPE_ATTRIBUTE) return NULL;
    return lxb_dom_interface_attr(n);
}

/* THIS ATTRIBUTE'S OWN §4.9 IDENTITY — (namespace, LOCAL name), as the NUL-terminated strings the chokepoint
 * takes. `ns` is NULL for the null namespace.
 *
 * NOT THE QUALIFIED NAME, which is what this file used to reach the chokepoint with, and the difference is a
 * write landing on a DIFFERENT ATTRIBUTE. §9.11 Q3: `el.setAttribute("xlink:href", v)` creates a NULL-namespace
 * attribute whose local name is the whole ten-character string, which legitimately coexists with a
 * parser-produced XLink `href` wearing the same qualified name — and "get an attribute by name" answers with
 * whichever of the two comes FIRST. So `el.getAttributeNode("xlink:href").value = v` reached by qualified name
 * could read one attribute's taint and write the other's value.
 *
 * OWNED COPIES, no fixed buffer: lexbor's intern table stores a string with its length beside it and
 * NUL-terminates only the short ones, and an attribute's name length is the page's data. */
static char *attr_dupn(const lxb_char_t *s, size_t n)
{
    char *p = lexbor_malloc(n + 1);
    CHECK(p != NULL, "an attribute identity could not be copied");
    memcpy(p, s, n); p[n] = 0;
    return p;
}

void attr_key_of(const lxb_dom_attr_t *a, AttrKey *k)
{
    const lxb_char_t *s;
    size_t len = 0;

    k->ns = NULL;
    if ((s = dom_attr_ns(a, &len)) != NULL) k->ns = attr_dupn(s, len);
    len = 0;
    s = lxb_dom_attr_local_name((lxb_dom_attr_t *)a, &len);
    DCHECK(s != NULL, "an attribute in the tree carries no local name — §4.9.1 says a local name is a "
                      "non-empty string, so there is nothing this could legitimately be");
    k->local = attr_dupn(s, len);
}

void attr_key_free(AttrKey *k) { free(k->ns); free(k->local); k->ns = k->local = NULL; }

JSValueConst attr_value_concolic(const lxb_dom_attr_t *a)
{
    JSValue v;

    DCHECK(a != NULL, "an attribute's concolic value was asked of no attribute");
    v = node_internal_slot(lxb_dom_interface_node((lxb_dom_attr_t *)a), "value");
    if (JS_IsUninitialized(v)) return JS_UNDEFINED;
    JS_FreeValueRT(node_agent_runtime(), v);   /* the slot keeps its own reference */
    return v;
}

void attr_value_concolic_set(JSContext *ctx, lxb_dom_attr_t *a, JSValueConst v)
{
    DCHECK(a != NULL, "an attribute's concolic value was written to no attribute");
    DCHECK(JS_IsUndefined(v) || concolic_is(v),
           "an attribute's concolic slot was handed a value that is not concolic — a concrete value is its bytes, "
           "and the writer clears the slot for it");
    if (JS_IsUndefined(v)) node_internal_slot_clear(ctx, lxb_dom_interface_node(a), "value");
    else node_internal_slot_set(ctx, lxb_dom_interface_node(a), "value", v);
}

JSValue attr_value(JSContext *ctx, JSValueConst attr)
{
    lxb_dom_attr_t *a = attr_node_of(attr);
    const lxb_char_t *s;
    size_t len = 0;
    JSValueConst c;

    DCHECK(a != NULL, "an Attr's value was asked of a value that is not an Attr — every caller has branded it");
    c = attr_value_concolic(a);
    if (!JS_IsUndefined(c)) return JS_DupValue(ctx, c);
    s = lxb_dom_attr_value(a, &len);
    return s ? JS_NewStringLen(ctx, (const char *)s, len) : JS_NewStringLen(ctx, "", 0);
}

/* magic 0 = name, 1 = localName, 2 = value, 3 = namespaceURI, 4 = prefix, 5 = specified */
static JSValue js_attr_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_attr_t *a = attr_node_of(this_val);
    const lxb_char_t *s;
    size_t len = 0;

    DCHECK(a != NULL, "an Attr attribute ran on a receiver that implements no Attr — reaching the body means "
                      "idl_install_accessor_this did not brand the receiver");
    switch (magic) {
    case 0: s = lxb_dom_attr_qualified_name(a, &len); break;
    case 1: s = lxb_dom_attr_local_name(a, &len); break;
    case 2: return attr_value(ctx, this_val);
    case 3:
        /* §4.9.2: an attribute with no namespace answers null, not the empty string — and the namespace it
           does have is the one the attribute carries, read back out of the document's table. This answered a
           hardcoded XHTML URI for every attribute lexbor had marked with its element's namespace, which is
           every scripted `setAttribute` on an HTML element; the writes now record the null namespace §4.9 says
           they are in, so there is a real fact here to report. */
        s = dom_attr_ns(a, &len);
        return s ? JS_NewStringLen(ctx, (const char *)s, len) : JS_NULL;
    case 4:
        s = dom_attr_prefix(a, &len);
        return s ? JS_NewStringLen(ctx, (const char *)s, len) : JS_NULL;
    default:
        /* §4.9.2: `specified` is a historical member that is always true — the spec says so in as many words,
           and a value invented for it would be a different thing wearing the name. */
        return JS_TRUE;
    }
    return s ? JS_NewStringLen(ctx, (const char *)s, len) : JS_NewStringLen(ctx, "", 0);
}

static JSValue js_attr_owner(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_attr_t *a = attr_node_of(this_val);

    (void)magic;
    DCHECK(a != NULL, "Attr.ownerElement ran on a receiver that implements no Attr — reaching the body means "
                      "idl_install_accessor_this did not brand the receiver");
    return a->owner ? element_wrap(ctx, a->owner) : JS_NULL;
}

/* Named residual. Not covered: step 3, get trusted type compliant attribute value, between steps 1 and 4 —
   the write goes straight to step 5's change. Next diff: make this a stage of the callers' step machines,
   as attr_set_attribute_decl's step 1 already is. Absent, an Attr write of a Trusted Types sink attribute
   under an enforcing policy lands where a browser throws or runs the default policy first. */
JSValue attr_set_existing_value(JSContext *ctx, JSValueConst attr, JSValueConst val)
{
    lxb_dom_attr_t *a = attr_node_of(attr);
    AttrKey k;
    ElAttrValue v;

    DCHECK(a != NULL, "an existing attribute value was set on a value that is not an Attr — every caller has "
                      "branded it");
    /* §4.9's one value decision, element.c's: a concolic value has no bytes to store, so its shape goes into
       the tree and the value itself into the attribute's concolic slot, which the read gives back. The length
       is the encoder's, so a value holding U+0000 is stored whole. */
    if (!element_attr_value_bytes(ctx, val, &v)) return JS_EXCEPTION;
    /* §4.9.2 step 5's "change an attribute" is over THIS attribute, so the write is keyed on its own
       (namespace, local name) — the prefix is never consulted, because changing a value does not rename. */
    attr_key_of(a, &k);
    /* §9.4.10 STEPS 1 AND 4, which are the same test either side of the Trusted Types call: an attribute whose
       element is NULL has its value set and nothing else — no change steps, no element to run them on. */
    if (a->owner) dom_cow_set_attribute_ns(a->owner, k.ns, NULL, k.local, v.bytes, v.len, v.taint);
    else dom_cow_set_detached_attr_value(a, v.bytes, v.len, v.taint);
    attr_key_free(&k);
    element_attr_value_free(ctx, &v);
    return JS_UNDEFINED;
}

/* §4.9.2 `attribute DOMString value`: "The value setter steps are to set an existing attribute value with this
   and the given value." */
static JSValue js_attr_set_value(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    if (!attr_node_of(this_val)) return JS_UNDEFINED;
    return attr_set_existing_value(ctx, this_val, val);
}


/* ---- NamedNodeMap §4.9.1 ------------------------------------------------------------------------------- */

/* The element this map is over. Held on the map under a private Symbol, the way a collection holds its owner. */
static lxb_dom_element_t *nnm_owner(JSContext *ctx, JSValueConst self)
{
    JSAtom k;
    JSValue owner;
    lxb_dom_node_t *n;

    if (!JS_IsObject(self)) return NULL;
    k = JS_ValueToAtom(ctx, g_nnm_key);
    if (k == JS_ATOM_NULL) return NULL;
    if (JS_GetOwnSlot(ctx, &owner, self, k) <= 0) owner = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    n = node_of(owner);
    JS_FreeValue(ctx, owner);
    return (n && n->type == LXB_DOM_NODE_TYPE_ELEMENT) ? lxb_dom_interface_element(n) : NULL;
}

static uint32_t nnm_length(JSContext *ctx, JSValueConst self)
{
    lxb_dom_element_t *el = nnm_owner(ctx, self);
    lxb_dom_attr_t *a;
    uint32_t n = 0;

    if (!el) return 0;
    for (a = lxb_dom_element_first_attribute(el); a; a = lxb_dom_element_next_attribute(a)) n++;
    return n;
}

static JSValue nnm_item(JSContext *ctx, JSValueConst self, uint32_t i)
{
    lxb_dom_element_t *el = nnm_owner(ctx, self);
    lxb_dom_attr_t *a;
    uint32_t k = 0;

    if (!el) return JS_UNDEFINED;
    for (a = lxb_dom_element_first_attribute(el); a; a = lxb_dom_element_next_attribute(a), k++)
        if (k == i) return node_wrap(ctx, lxb_dom_interface_node(a));
    return JS_UNDEFINED;
}

/* §4.9.1's NAMED getter — `el.attributes.href` is the Attr, which is how a great deal of older code reads one. */
JSValue attr_by_name(JSContext *ctx, lxb_dom_element_t *el, const char *name)
{
    lxb_dom_attr_t *a;
    size_t nlen = strlen(name), qlen = 0;

    if (!el) return JS_UNDEFINED;
    for (a = lxb_dom_element_first_attribute(el); a; a = lxb_dom_element_next_attribute(a)) {
        const lxb_char_t *q = lxb_dom_attr_qualified_name(a, &qlen);
        if (q && qlen == nlen && memcmp(q, name, nlen) == 0)
            return node_wrap(ctx, lxb_dom_interface_node(a));
    }
    return JS_UNDEFINED;
}

static JSValue nnm_named(JSContext *ctx, JSValueConst self, const char *name)
{
    return attr_by_name(ctx, nnm_owner(ctx, self), name);
}

/* §4.9.1's supported property names: the qualified names in order, each once, and for an HTML element of an HTML
   document those with no ASCII upper alpha. */
static JSValue nnm_names(JSContext *ctx, JSValueConst self)
{
    lxb_dom_element_t *el = nnm_owner(ctx, self);
    lxb_dom_attr_t *a, *b;
    JSValue out = JS_NewArray(ctx);
    uint32_t n = 0;
    bool html;

    CHECK(!JS_IsException(out), "NamedNodeMap: OOM listing the supported property names");
    if (!el) return out;
    html = el->node.ns == LXB_NS_HTML && el->node.owner_document->type == LXB_DOM_DOCUMENT_DTYPE_HTML;
    for (a = lxb_dom_element_first_attribute(el); a; a = lxb_dom_element_next_attribute(a)) {
        size_t len = 0, blen = 0, i;
        const lxb_char_t *q = lxb_dom_attr_qualified_name(a, &len);
        bool listed = q != NULL;

        for (i = 0; html && listed && i < len; i++) listed = !(q[i] >= 'A' && q[i] <= 'Z');
        for (b = lxb_dom_element_first_attribute(el); listed && b != a; b = lxb_dom_element_next_attribute(b)) {
            const lxb_char_t *p = lxb_dom_attr_qualified_name(b, &blen);

            listed = !(p && blen == len && memcmp(p, q, len) == 0);
        }
        if (listed)
            JS_DefinePropertyValueUint32(ctx, out, n++, JS_NewStringLen(ctx, (const char *)q, len), JS_PROP_C_W_E);
    }
    return out;
}

static const IdlIndexedDecl NNM_INDEXED = { "NamedNodeMap", nnm_length, nnm_item, nnm_named, .names = nnm_names };

/* Web IDL §3.7 Interfaces' implementation-check over NamedNodeMap: every map is an indexed object built with
   NNM_INDEXED, and every such object carries its element (attr_named_node_map_new). */
static bool named_node_map_is(JSValueConst v)
{
    return idl_indexed_is(v, &NNM_INDEXED);
}

static JSValue js_nnm_length(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    return JS_NewUint32(ctx, nnm_length(ctx, this_val));
}

/* "THERE IS NO SUCH ATTRIBUTE", TURNED FROM THE BACKINGS' SPELLING INTO §4.9.1'S. nnm_item and nnm_named are
   the INDEXED and NAMED property getters' backings, and idl_indexed.c's contract makes JS_UNDEFINED there mean
   the property is NOT THERE — which is why `2 in el.attributes` is false on a one-attribute element. Both
   OPERATIONS answer null for that same absence, in two different sentences of §4.9.1 that agree: `item`'s step
   1 returns null at or past the attribute list's size, and `getNamedItem` returns the result of getting an
   attribute, which is null when the element has none by that name.
   IT IS A FUNCTION BECAUSE THE TWO MEMBERS STOPPED BEING ONE BODY. They shared a magic until `item` became a
   step machine, and a split is exactly where two spellings of one rule can start to disagree — so the one line
   they actually shared is shared still, at a name, rather than surviving as two copies that nothing compares. */
static JSValue nnm_absent_is_null(JSValue r)
{
    return JS_IsUndefined(r) ? JS_NULL : r;
}

/* §4.9.1's `item(index)`, quoted whole: "The item(index) method steps are: If index is equal to or greater
 * than this's attribute list's size, then return null. Otherwise, return this's attribute list[index]." That
 * is the whole of the bounds logic — the index is `unsigned long`, so "less than zero" is not a state it has.
 *
 * THE DECLARATION USED TO SAY `long`, AND THIS BODY CARRIED THE DIFFERENCE. Web IDL §3.2.4.5 long is
 * ConvertToInt(V, 32, "signed"), whose last step subtracts 2^32 from anything at or above 2^31, so
 * `attributes.item(2**31)` denoted −2147483648 where §3.2.4.6 unsigned long denotes 2147483648 — and
 * `i < 0 ? JS_UNDEFINED : …` is what folded that back onto step 1's answer. That compensation is precisely why
 * the wrong type was invisible: an element cannot carry 2^31 attributes, so both signs land past the end and
 * the member answered null either way. The sign belongs to the TYPE, so it is declared, and the branch that
 * re-derived it is gone.
 *
 * IT IS A STEP MACHINE BECAUSE ITS ONE ARGUMENT CAN BE UNKNOWN, and the DCHECK that used to stand where the
 * chain now runs is gone with it. That check refused an unknown index into a NON-EMPTY map by name, which was
 * honest and was still a member of this family answering nothing: `el.attributes.item(location.hash.length)`
 * on any element carrying an attribute took the document down. core/idl_index_arg.h's elimination chain is the
 * answer, and asking it is what a plain C activation has nowhere to park for.
 *
 * IT USED TO SHARE A BODY WITH `getNamedItem` UNDER A MAGIC, AND THAT IS WHY THE SPLIT IS NOT A RISK. The two
 * are different algorithms in §4.9.1's own text — one indexes the attribute list, the other runs "get an
 * attribute by name" — and what the one body actually shared was an argument-count check and the absence fold
 * above. Neither is an algorithm, the fold is now a function both call, and there is no third thing left for
 * the two spellings to disagree about. */
#define NNM_ITEM_ALGORITHM "DOM §4.9.1 Interface NamedNodeMap item(index)"
#define NNM_ITEM_STAGES(X)                                                                                    \
    X(NNM_ITEM_READ, NNM_ITEM_ALGORITHM " (null when index is at or past the attribute list's size, "         \
                                        "otherwise the attribute list's indexth Attr)")
enum { IDL_STEP_STAGE_BASE(NNM_ITEM_STAGES) NNM_ITEM_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const NNM_ITEM_STEPS[] = { NNM_ITEM_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_nnm_item(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                       JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    IdlIndexChain *s = state;
    uint32_t i = 0;
    bool past_end = false;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == NNM_ITEM_READ,
           "§4.9.1's item(index) resumed into a stage the algorithm does not have — it is two sentences with "
           "no boundary between them, and the chain of questions it may ask is a cursor on this machine's own "
           "state rather than a stage apiece");
    DCHECK(argc == 1,
           "§4.9.1's item(index) reached its body with an argument count its declaration does not produce — "
           "`index` is REQUIRED, so §3.6's argument-count check refuses a bare item() before this body runs");
    if (concolic_is(argv[0])) {
        /* The size this chain is drawn against is the attribute list's, which is step 1's own bound. */
        int rc = idl_index_chain_run(ctx, hdr, s, argv[0], nnm_length(ctx, hdr->this_val),
                                     NNM_ITEM_ALGORITHM, &i, &past_end);
        if (rc)
            return rc;   /* parked at the fork */
        if (past_end) {
            *presult = JS_NULL;   /* step 1's own answer */
            return JS_STEP_DONE;
        }
    } else {
        /* The declaration ran §3.2.4.6 unsigned long's ConvertToInt(V, 32, "unsigned"), which is §3.2.4.9
           Abstract operations' modulo and not a clamp — `attributes.item(2**32)` is attribute 0. */
        i = idl_index_arg_known(ctx, argv[0], NNM_ITEM_ALGORITHM);
    }
    *presult = nnm_absent_is_null(nnm_item(ctx, hdr->this_val, i));   /* step 2 */
    return JS_STEP_DONE;
}

static const IdlStepDecl NNM_ITEM_DECL = {
    js_nnm_item, sizeof(IdlIndexChain), idl_index_chain_visit, NULL,
    NNM_ITEM_ALGORITHM, NNM_ITEM_STEPS, 0, NULL
};

/* §4.9.1: "The getNamedItem(qualifiedName) method steps are to return the result of getting an attribute given
   qualifiedName and element." No index, no bound, and nothing this family's chain has to say about it — which
   is the whole reason it is a plain C function beside a machine rather than half of one. */
static JSValue js_nnm_get_named(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const char *name;
    JSValue r;

    (void)magic;
    DCHECK(argc == 1, "§4.9.1's `getNamedItem` reached its body with an argument count its declaration does "
                      "not produce — `qualifiedName` is required, so §3.6's argument-count check refuses a "
                      "bare getNamedItem() before this body runs");
    name = concolic_name_cstr(ctx, argv[0]);   /* an unknown name denotes its shape, as getAttribute's does */
    if (!name) return JS_EXCEPTION;
    r = nnm_named(ctx, this_val, name);
    JS_FreeCString(ctx, name);
    return nnm_absent_is_null(r);
}

/* §4.9.1's (NAMESPACE, LOCAL NAME) KEY SPACE — `getNamedItemNS` and `removeNamedItemNS`, which are §4.9's two
   namespace-keyed primitives reached through the map instead of through the element. One body because what is
   easy to get wrong is the KEY (step 1's "the empty string is the null namespace", and THE attribute rather
   than the first), not the answer. magic 0 = getNamedItemNS, 1 = removeNamedItemNS. */
static JSValue js_nnm_ns(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_element_t *el = nnm_owner(ctx, this_val);
    const char *ns, *local;
    lxb_dom_attr_t *a;
    JSValue r;

    DCHECK(el != NULL && argc >= 2,
           "a NamedNodeMap namespace member ran on a receiver that is no NamedNodeMap, or short of its declared "
           "arguments — its declaration states idl_this_iface(named_node_map_is) and §3.6's arity");
    ns = JS_IsNull(argv[0]) ? NULL : JS_ToCString(ctx, argv[0]);
    if (ns && !ns[0]) { JS_FreeCString(ctx, ns); ns = NULL; }      /* step 1: "" IS the null namespace */
    local = JS_ToCString(ctx, argv[1]);
    if (!local) { if (ns) JS_FreeCString(ctx, ns); return JS_EXCEPTION; }
    a = dom_attr_get_ns(el, ns, local);
    if (!a) {
        /* §4.9.1: `removeNamedItemNS` throws NotFoundError where `removeAttributeNS` is silent — the one
           behavioural difference between this surface and Element's over the same two primitives. */
        r = magic == 0 ? JS_NULL
                       : JS_ThrowDOMException(ctx, "NotFoundError", "no attribute at that namespace and local name");
    } else {
        r = node_wrap(ctx, lxb_dom_interface_node(a));   /* the Attr, which §9.4.7 leaves alive and detached */
        if (magic == 1) dom_cow_remove_attribute_node(a);
    }
    JS_FreeCString(ctx, local);
    if (ns) JS_FreeCString(ctx, ns);
    return r;
}

/* §4.9.1 removeNamedItem — a name that is not there is a NotFoundError, not a quiet no-op. */
static JSValue js_nnm_remove(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_element_t *el = nnm_owner(ctx, this_val);
    const char *name;
    JSValue found;

    (void)magic;
    DCHECK(el != NULL && argc >= 1,
           "NamedNodeMap.removeNamedItem ran on a receiver that is no NamedNodeMap, or with no name — its "
           "declaration states idl_this_iface(named_node_map_is) and §3.6's arity");
    name = JS_ToCString(ctx, argv[0]);
    if (!name) return JS_EXCEPTION;
    found = nnm_named(ctx, this_val, name);
    if (JS_IsUndefined(found)) {
        JS_FreeCString(ctx, name);
        return JS_ThrowDOMException(ctx, "NotFoundError", "no attribute of that name");
    }
    /* THE NODE, not the name: §9.4.3 finds the attribute by qualified name and then removes THAT ATTRIBUTE, and
       the object this returns has to be the one that was removed. */
    dom_cow_remove_attribute_node(attr_node_of(found));
    JS_FreeCString(ctx, name);
    return found;
}


bool attr_is(JSValueConst v) { return attr_node_of(v) != NULL; }
lxb_dom_element_t *attr_named_node_map_owner(JSContext *ctx, JSValueConst map) { return nnm_owner(ctx, map); }

/* §4.9 "SET AN ATTRIBUTE" (§9.4.1), AS A MACHINE, and ONE machine for FOUR members: `setAttributeNode`,
 * `setAttributeNodeNS`, `setNamedItem` and `setNamedItemNS` are that algorithm in one sentence each, and the
 * `NS` suffix carries NO behavioural difference at all — both pairs key on (namespace, local name) through the
 * algorithm's own step 3. The magic says only where the element comes from: 0 = `this` IS the element, 1 =
 * `this` is the NamedNodeMap over it.
 *
 * IT IS A MACHINE BECAUSE STEP 1 IS THE TRUSTED TYPES CALL AND IT RUNS BEFORE STEP 2. A page's default policy
 * therefore runs even for a call that is about to throw InUseAttributeError, and the policy callback can move
 * `attr` onto another element — so step 2 must read `attr`'s element AFTER the resume, never a value captured
 * before step 1. That is §9.13 item 2, and it is the whole reason the boundary sits where it does. */
#define ATTR_SET_STAGES(X) \
    X(SETATTRNODE_TRUSTED, "DOM §4.9 \"set an attribute\" step 1 (get trusted type compliant attribute value " \
                           "with attr's local name, attr's namespace, element and attr's value), which runs " \
                           "BEFORE step 2's InUseAttributeError check") \
    X(SETATTRNODE_WRITE,   "DOM §4.9 \"set an attribute\" steps 2-8 (re-read attr's element for the " \
                           "InUseAttributeError, find the old attribute at (namespace, local name), set the " \
                           "verified value, replace or append, and return the old attribute)")
enum { IDL_STEP_STAGE_BASE(ATTR_SET_STAGES) ATTR_SET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const ATTR_SET_STEPS[] = { ATTR_SET_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSValue verified;              /* step 1's input until its request answers, and then its value (owned) */
    TrustedTypesCompliantRun tt;   /* step 1's request */
    uint8_t read;                  /* `verified` holds the attribute's value */
} AttrSetState;

static void attr_set_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    AttrSetState *s = st;
    v->val(ctx, &s->verified);
    trusted_types_compliant_run_visit(ctx, &s->tt, v);
}

static int js_attr_set_attribute(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                 JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    AttrSetState *s = st;
    int magic = idl_step_magic(hdr);
    lxb_dom_element_t *el = magic == 0 ? element_of_value(hdr->this_val)
                                       : nnm_owner(ctx, hdr->this_val);
    lxb_dom_attr_t *a = argc > 0 ? attr_node_of(argv[0]) : NULL;
    AttrKey k;

    *presult = JS_NULL;
    if (hdr->stage != SETATTRNODE_TRUSTED) {   /* the one stage that makes a request */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    DCHECK(el != NULL && a != NULL,
           "set an attribute ran on a receiver that is no Element or NamedNodeMap, or with an argument that is no "
           "Attr — both declarations state idl_this_iface and an interface-typed `Attr attr` position");

    if (hdr->stage == SETATTRNODE_TRUSTED) {
        char nsbuf[128], lobuf[64];
        const char *el_ns, *el_local;
        JSValue out;
        int r;

        if (!s->read) {
            size_t vl = 0;
            const lxb_char_t *v = lxb_dom_attr_value(a, &vl);

            s->read = 1;
            s->verified = JS_NewStringLen(ctx, v ? (const char *)v : "", v ? vl : 0);
            CHECK(!JS_IsException(s->verified), "set an attribute could not read the attribute's value");
        }
        element_ns_and_local(el, &el_ns, &el_local, nsbuf, sizeof(nsbuf), lobuf, sizeof(lobuf));
        attr_key_of(a, &k);
        r = trusted_types_compliant_attribute_value_run(ctx, hdr, &s->tt, el_ns, el_local, k.ns, k.local, s->verified,
                                                        cb_result, &out, out_cb, out_argc);
        attr_key_free(&k);
        if (r) return r < 0 ? JS_STEP_ABRUPT : r;
        JS_FreeValue(ctx, s->verified);
        s->verified = out;
        STEP_GOTO(hdr->stage, SETATTRNODE_WRITE, &s->tt.phase, NULL);
    }
    DCHECK(hdr->stage == SETATTRNODE_WRITE, "set-an-attribute resumed into a stage it does not have");
    /* STEP 2, RE-READ. The policy callback at step 1 may have moved `attr` onto another element. */
    if (a->owner && a->owner != el) {
        JS_ThrowDOMException(ctx, "InUseAttributeError",
                             "the attribute is already an attribute of another element");
        return JS_STEP_ABRUPT;
    }
    attr_key_of(a, &k);
    {
        lxb_dom_attr_t *old = dom_attr_get_ns(el, k.ns, k.local);   /* step 3 */

        if (old == a) {                                            /* step 4 — a no-op that still ran the policy */
            attr_key_free(&k);
            *presult = node_wrap(ctx, lxb_dom_interface_node(a));
            return JS_STEP_DONE;
        }
        *presult = old ? node_wrap(ctx, lxb_dom_interface_node(old)) : JS_NULL;   /* step 8, taken before step 6 */
        /* STEP 5 writes the attribute's own value back through Trusted Types. The converter's concrete arm
           answers JS_UNDEFINED, which would clear the attribute's concolic value at the step that puts it into
           the DOM (`a.value = location.hash; el.setAttributeNode(a)`), so a concrete verified value keeps the
           one the attribute holds; a concolic one is the value. */
        {
            ElAttrValue v;
            JSValue keep = concolic_is(s->verified) ? JS_UNDEFINED : JS_DupValue(ctx, attr_value_concolic(a));

            /* STEP 5. The length is the encoder's: step 1 read this attribute's value with its length, so a
               value holding U+0000 is stored whole. */
            if (element_attr_value_bytes(ctx, s->verified, &v)) {
                dom_cow_set_detached_attr_value(a, v.bytes, v.len,
                                                concolic_is(s->verified) ? v.taint : (JSValueConst)keep);
                element_attr_value_free(ctx, &v);
            }
            JS_FreeValue(ctx, keep);
        }
        dom_cow_put_attribute_node(el, a);                         /* steps 6 and 7 */
    }
    attr_key_free(&k);
    return JS_STEP_DONE;
}

static const IdlStepDecl ATTR_SET_STEP = {
    js_attr_set_attribute, sizeof(AttrSetState), attr_set_visit, NULL,
    "DOM §4.9 \"set an attribute\"", ATTR_SET_STEPS
};

const IdlStepDecl *attr_set_attribute_decl(void) { return &ATTR_SET_STEP; }


/* §4.5's `createAttribute(localName)` and `createAttributeNS(namespace, qualifiedName)` — §4.9.2's "create an
 * attribute" with §1.4's name check in front of it. They live BESIDE the interface they build rather than in
 * document.c, so there is one "create an attribute" and not a second copy of it three files away.
 *
 * THE LOWERCASING CONDITION HAS ONE TERM HERE AND ONLY HERE. §4.5's `createAttribute` step 2 is "If THIS IS AN
 * HTML DOCUMENT, then set localName to localName in ASCII lowercase" — no HTML-namespace conjunct, because
 * there is no element yet. Every other lowercasing site in the attribute surface (get an attribute by name, setAttribute,
 * hasAttribute, toggleAttribute, NamedNodeMap's supported property names) tests TWO terms, and
 * `createAttributeNS` tests none at all. magic 0 = createAttribute, 1 = createAttributeNS. */
static JSValue doc_create_attribute(JSContext *ctx, JSValueConst this_val, JSValueConst *argv, int magic,
                                    bool decided_valid)
{
    lxb_dom_node_t *n = node_of(this_val);
    lxb_dom_document_t *doc;
    lxb_dom_attr_t *a;

    /* WEB IDL §3.7.7 Operations: an operation reached with a receiver that does not implement the interface
       is a TypeError, thrown at the call — "If jsValue does not implement the interface target, throw a
       TypeError". NOT a DCHECK — the corpus asks for that throw deliberately. */
    if (!n || n->type != LXB_DOM_NODE_TYPE_DOCUMENT) return JS_ThrowTypeError(ctx, "this is not a Document");
    doc = lxb_dom_interface_document(n);
    if (magic == 0) {
        const char *local = JS_ToCString(ctx, argv[0]);
        char *lowered;
        size_t len, i;

        if (!local) return JS_EXCEPTION;
        len = strlen(local);
        if (!decided_valid && !dom_valid_attribute_local_name(local, len)) {          /* step 1 */
            JS_FreeCString(ctx, local);
            return JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                        "createAttribute was given a name that is not a valid attribute local name");
        }
        lowered = lexbor_malloc(len + 1);
        CHECK(lowered != NULL, "createAttribute could not copy its own local name");
        memcpy(lowered, local, len + 1);
        JS_FreeCString(ctx, local);
        if (doc->type == LXB_DOM_DOCUMENT_DTYPE_HTML)               /* step 2 — ONE term */
            for (i = 0; i < len; i++)
                if (lowered[i] >= 'A' && lowered[i] <= 'Z') lowered[i] = (char)(lowered[i] - 'A' + 'a');
        a = dom_cow_create_attribute(doc, NULL, NULL, lowered);     /* step 3 */
        free(lowered);
    } else {
        const char *ns_arg, *qn;
        size_t ns_len = 0;
        DomQName ex;
        bool ok;

        DCHECK(magic == 1, "a document attribute factory was declared with a magic this file does not name");
        ns_arg = JS_IsNull(argv[0]) ? NULL : JS_ToCStringLen(ctx, &ns_len, argv[0]);
        qn = JS_ToCString(ctx, argv[1]);
        if (!qn) { if (ns_arg) JS_FreeCString(ctx, ns_arg); return JS_EXCEPTION; }
        if (decided_valid) {
            /* Step 1 was decided valid over an unknown name, whose shape stands as the whole local name: its
               prefix is not a fact this run holds. */
            ex.ns = (ns_arg && ns_len) ? ns_arg : NULL;
            ex.ns_len = ex.ns ? ns_len : 0;
            ex.prefix = NULL; ex.prefix_len = 0;
            ex.local = qn; ex.local_len = strlen(qn);
            ok = true;
        } else {
            ok = dom_validate_and_extract(ctx, ns_arg, ns_len, qn, strlen(qn), DOM_NAME_ATTRIBUTE, &ex);   /* step 1 */
        }
        if (ok) {
            /* The three slices are borrowed halves of `qn` and `ns_arg`, so they are NUL-terminated here and
               nowhere else — "create an attribute" takes strings, and the colon is the separator. */
            char *nsz = NULL, *pfx = NULL, *loc;

            if (ex.ns) {
                nsz = lexbor_malloc(ex.ns_len + 1); CHECK(nsz, "createAttributeNS could not copy its namespace");
                memcpy(nsz, ex.ns, ex.ns_len); nsz[ex.ns_len] = 0;
            }
            if (ex.prefix) {
                pfx = lexbor_malloc(ex.prefix_len + 1); CHECK(pfx, "createAttributeNS could not copy its prefix");
                memcpy(pfx, ex.prefix, ex.prefix_len); pfx[ex.prefix_len] = 0;
            }
            loc = lexbor_malloc(ex.local_len + 1); CHECK(loc, "createAttributeNS could not copy its local name");
            memcpy(loc, ex.local, ex.local_len); loc[ex.local_len] = 0;
            a = dom_cow_create_attribute(doc, nsz, pfx, loc);        /* step 2 */
            free(nsz); free(pfx); free(loc);
        } else {
            a = NULL;
        }
        JS_FreeCString(ctx, qn);
        if (ns_arg) JS_FreeCString(ctx, ns_arg);
        if (!ok) return JS_EXCEPTION;   /* §1.4 already threw the exception its step names */
    }
    return node_wrap(ctx, lxb_dom_interface_node(a));
}

/* The two factories as the page calls them: step machines, because the name may be unknown external input, and
 * step 1 then has every completion its name check can reach — createAttribute's valid attribute local name or
 * InvalidCharacterError, createAttributeNS's §1.4 three (names.h's DomQNameOutcome, each feasible for every
 * namespace as document.c's createElementNS says). The valid arm creates the attribute under the unknown's shape,
 * as setAttribute stores one; a known name runs the factory directly. */
#define CAT_ALGORITHM "DOM §4.5 Interface Document createAttribute / createAttributeNS"
#define CAT_STAGES(X) X(CAT_CREATE, CAT_ALGORITHM " (step 1's name check, then create an attribute)")
enum { IDL_STEP_STAGE_BASE(CAT_STAGES) CAT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CAT_STEPS[] = { CAT_STAGES(JS_STEP_STAGE_LABEL) NULL };
static const char *const CAT_OP[2] = {
    "DOM §4.5 createAttribute step 1 (localName is a valid attribute local name)",
    "DOM §4.5 createAttributeNS step 1 (validate and extract with context attribute)",
};

typedef struct { int unused; } CatState;   /* the fork's request lives on the header; nothing is owned here */
static void cat_visit(JSContext *ctx, void *state, JSStepVisit *v) { (void)ctx; (void)state; (void)v; }

/* Which completion the example name reaches, for step_fork_run's `real`. */
static int cat_real(JSContext *ctx, int magic, JSValueConst ns_v, JSValueConst name)
{
    JSValue ex = concolic_example(ctx, name);
    int real = JS_OUTCOME_REAL_UNSTATED;

    if (JS_IsString(ex)) {
        size_t q_len = 0, ns_len = 0;
        const char *q = JS_ToCStringLen(ctx, &q_len, ex), *ns = NULL, *why = NULL;
        DomQName qn;

        CHECK(q != NULL, "createAttribute could not read the bytes of a string it was handed");
        if (magic == 0) {
            real = dom_valid_attribute_local_name(q, q_len) ? 0 : 1;
        } else {
            if (!JS_IsNull(ns_v)) ns = JS_ToCStringLen(ctx, &ns_len, ns_v);
            CHECK(ns != NULL || JS_IsNull(ns_v), "createAttributeNS could not read its namespace's bytes");
            real = (int)dom_qname_outcome(ns, ns_len, q, q_len, DOM_NAME_ATTRIBUTE, &qn, &why);
            if (ns) JS_FreeCString(ctx, ns);
        }
        JS_FreeCString(ctx, q);
    }
    JS_FreeValue(ctx, ex);
    return real;
}

static int js_doc_create_attribute_step(JSContext *ctx, JSStepHdr *hdr, void *state, int argc,
                                        JSValueConst *argv, JSValue cb_result, JSValue *presult,
                                        JSValue **out_cb, int *out_argc)
{
    int magic = idl_step_magic(hdr), at = magic == 0 ? 0 : 1, rc, arm = 0;
    bool decided = false;
    JSValue r;

    (void)state; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(magic == 0 || magic == 1, "a document attribute factory was declared with a magic this file does not name");
    DCHECK(hdr->stage == CAT_CREATE, "createAttribute resumed into a stage its declaration does not have");
    DCHECK(argc == at + 1, "createAttribute reached its body with an argument count its declaration does not produce");
    if (concolic_is(argv[at])) {
        int n = magic == 0 ? 2 : DOM_QNAME_OUTCOMES;

        DCHECK(magic == 0 || !concolic_is(argv[0]),
               "createAttributeNS was handed an unknown namespace beside an unknown qualified name — the "
               "completion then depends on both, so build the fork over the pair (concolic_new_rel) here");
        rc = step_fork_run(ctx, hdr, argv[at], CAT_OP[magic], n, cat_real(ctx, magic, argv[0], argv[at]), &arm);
        if (rc)
            return rc;
        DCHECKF(arm >= 0 && arm < n, "createAttribute's fork answered completion %d", arm);
        if (arm != 0) {
            JS_ThrowDOMException(ctx, magic == 0 ? "InvalidCharacterError"
                                                 : dom_qname_outcome_exception((DomQNameOutcome)arm),
                                 "the name is not one step 1 accepts");
            return JS_STEP_ABRUPT;
        }
        decided = true;
    }
    if (decided) {
        /* The unknown's shape, a real string, is the name the valid arm creates under. */
        JSValueConst a2[2];
        JSValue shape;
        const char *sh = concolic_shape_c(argv[at]);

        DCHECK(sh != NULL, "an unknown name answered no display shape");
        shape = JS_NewString(ctx, sh);
        CHECK(!JS_IsException(shape), "createAttribute could not make a string of an unknown name's shape");
        a2[0] = magic == 0 ? shape : argv[0];
        a2[1] = shape;
        r = doc_create_attribute(ctx, hdr->this_val, a2, magic, true);
        JS_FreeValue(ctx, shape);
    } else {
        r = doc_create_attribute(ctx, hdr->this_val, argv, magic, false);
    }
    if (JS_IsException(r))
        return JS_STEP_ABRUPT;
    *presult = r;
    return JS_STEP_DONE;
}

static const IdlStepDecl CAT_DECL = {
    js_doc_create_attribute_step, sizeof(CatState), cat_visit, NULL, CAT_ALGORITHM, CAT_STEPS, 0, NULL
};

void attr_install_document_members(JSContext *ctx, JSValueConst doc_proto)
{
    DCHECK(g_create_attr_id >= 0 && g_create_attr_ns_id >= 0,
           "Document's attribute factories were installed before they were declared");
    idl_install_method(ctx, (JSValue)doc_proto, "createAttribute", g_create_attr_id);
    idl_install_method(ctx, (JSValue)doc_proto, "createAttributeNS", g_create_attr_ns_id);
}

JSValue attr_named_node_map_new(JSContext *ctx, JSValueConst owner)
{
    JSValue nnm_p = named_node_map_proto(ctx);
    JSValue obj = idl_indexed_new(ctx, nnm_p, &NNM_INDEXED);
    JS_FreeValue(ctx, nnm_p);
    JSAtom k;

    DCHECK(g_ready, "a NamedNodeMap was built before attr_init ran");
    if (JS_IsException(obj)) return obj;
    k = JS_ValueToAtom(ctx, g_nnm_key);
    CHECK(k != JS_ATOM_NULL, "the NamedNodeMap owner key could not be reached");
    JS_DefinePropertyValue(ctx, obj, k, JS_DupValue(ctx, owner), 0);
    JS_FreeAtom(ctx, k);
    return obj;
}

void attr_init(JSContext *ctx)
{
    /* §4.9.1 writes `getter Attr? item(unsigned long index)` and carries NO [EnforceRange], so §3.2.4.9's
       modulo IS the specified behaviour and there is nothing here to throw — the type states the SIGN, which is
       the whole of what it decides. */
    static const IdlArgType ONE_ULONG[1] = { IDL_UNSIGNED_LONG };
    static const IdlArgType ONE_STR[1] = { IDL_DOMSTRING };
    /* `(DOMString? namespace, DOMString localName)` — §4.9's namespace-keyed argument list. The namespace is
       declared NULLABLE rather than tested in the body: Web IDL turns null AND undefined into the IDL null
       before ToString is reached, so `getNamedItemNS(undefined, "x")` must not look for the namespace whose
       URL is the four characters `null`. */
    static const IdlArgType NS_LOCAL[2] = { IDL_DOMSTRING_NULLABLE, IDL_DOMSTRING };
    static const IdlArgType ONE_ATTR[1] = { IDL_INTERFACE };
    JSClassDef ad = { "Attr" }, nd = { "NamedNodeMap" };

    DCHECK(!g_ready, "attr_init ran twice — the interfaces are declared once per AGENT");
    idl_indexed_declare(&NNM_INDEXED);
    g_nnm_key = JS_NewPrivateSymbol(ctx, "namedNodeMapOwner");
    CHECK(!JS_IsException(g_nnm_key), "the NamedNodeMap owner key could not be allocated");
    JS_NewClassID(JS_GetRuntime(ctx), &g_attr_class);
    JS_NewClass(JS_GetRuntime(ctx), g_attr_class, &ad);
    agent_state_class("element", &g_attr_class, "DOM §4.9.2 \"Interface Attr\"'s class");
    JS_NewClassID(JS_GetRuntime(ctx), &g_nnm_class);
    JS_NewClass(JS_GetRuntime(ctx), g_nnm_class, &nd);
    agent_state_class("element", &g_nnm_class, "DOM §4.9.1 \"Interface NamedNodeMap\"'s class");
    /* §4.9.2 `interface Attr : Node` — so it inherits Node's members rather than repeating them, and node_wrap
       hands an attribute THIS from now on instead of the bare Node it was giving. */
    node_claim_type(LXB_DOM_NODE_TYPE_ATTRIBUTE, g_attr_class);
    g_set_value_id = idl_setter_id(ctx, IDL_DOMSTRING, false, js_attr_set_value, 0);
    /* §4.9.1's `item` IS A MACHINE — a declaration and not a dispatch, since there is no second body for
       anything to select against. `index` is REQUIRED, and it can be unknown external input. */
    g_item_id = idl_method_id_step(ctx, ONE_ULONG, 1, NULL, 0, &NNM_ITEM_DECL, 0);
    idl_this_iface(named_node_map_is, "NamedNodeMap");
    g_get_named_id = idl_method_id(ctx, ONE_STR, 1, js_nnm_get_named, 0);
    idl_this_iface(named_node_map_is, "NamedNodeMap");
    g_remove_named_id = idl_method_id(ctx, ONE_STR, 1, js_nnm_remove, 0);
    idl_this_iface(named_node_map_is, "NamedNodeMap");
    g_get_named_ns_id = idl_method_id(ctx, NS_LOCAL, 2, js_nnm_ns, 0);
    idl_this_iface(named_node_map_is, "NamedNodeMap");
    g_remove_named_ns_id = idl_method_id(ctx, NS_LOCAL, 2, js_nnm_ns, 1);
    idl_this_iface(named_node_map_is, "NamedNodeMap");
    /* `[CEReactions] Attr? setNamedItem(Attr attr)` — the `Attr attr` position is an INTERFACE type, so
       anything that is not one is a TypeError thrown before step 1 rather than a check in the body. */
    g_set_named_id = idl_method_id_step(ctx, ONE_ATTR, 1, NULL, 0, &ATTR_SET_STEP, 1);
    idl_this_iface(named_node_map_is, "NamedNodeMap");
    idl_iface_brand(node_class_id());
    idl_iface_narrow(attr_is);
    g_create_attr_id = idl_method_id_step(ctx, ONE_STR, 1, NULL, 0, &CAT_DECL, 0);
    g_create_attr_ns_id = idl_method_id_step(ctx, NS_LOCAL, 2, NULL, 0, &CAT_DECL, 1);
    g_ready = 1;
    realm_declare_intrinsic(attr_install_protos);
}

/* §4.9's TWO INTERFACE PROTOTYPE OBJECTS, FOR ONE REALM. */
void attr_install_protos(JSContext *ctx)
{
    JSValue attr_p, nnm_p, base, prev;

    DCHECK(g_ready, "a realm asked for Attr.prototype before the interfaces were declared");
    prev = JS_GetClassProto(ctx, g_attr_class);
    DCHECK(JS_IsNull(prev), "attr_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = node_proto(ctx);
    attr_p = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(attr_p), "Attr.prototype could not be allocated");
    idl_interface_tag(ctx, attr_p, "Attr");
    /* §4.9.2 Interface Attr's attributes, in its IDL's order. */
    idl_install_accessor_this(ctx, attr_p, "namespaceURI", js_attr_get, 3, -1, attr_is, "Attr");
    idl_install_accessor_this(ctx, attr_p, "prefix", js_attr_get, 4, -1, attr_is, "Attr");
    idl_install_accessor_this(ctx, attr_p, "localName", js_attr_get, 1, -1, attr_is, "Attr");
    idl_install_accessor_this(ctx, attr_p, "name", js_attr_get, 0, -1, attr_is, "Attr");
    idl_install_accessor_this(ctx, attr_p, "value", js_attr_get, 2, g_set_value_id, attr_is, "Attr");
    idl_install_accessor_this(ctx, attr_p, "ownerElement", js_attr_owner, 0, -1, attr_is, "Attr");
    idl_install_accessor_this(ctx, attr_p, "specified", js_attr_get, 5, -1, attr_is, "Attr");
    JS_SetClassProto(ctx, g_attr_class, attr_p);

    nnm_p = JS_NewObject(ctx);
    CHECK(!JS_IsException(nnm_p), "NamedNodeMap.prototype could not be allocated");
    idl_interface_tag(ctx, nnm_p, "NamedNodeMap");
    idl_install_accessor_no_user_code(ctx, nnm_p, "length", js_nnm_length, 0, -1);
    idl_install_method(ctx, nnm_p, "item", g_item_id);
    idl_install_method(ctx, nnm_p, "getNamedItem", g_get_named_id);
    idl_install_method(ctx, nnm_p, "removeNamedItem", g_remove_named_id);
    idl_install_method(ctx, nnm_p, "getNamedItemNS", g_get_named_ns_id);
    idl_install_method(ctx, nnm_p, "removeNamedItemNS", g_remove_named_ns_id);
    /* §4.9.1: `setNamedItem` and `setNamedItemNS` are the SAME algorithm in one sentence each — one machine,
       installed twice, because the IDL declares two members and a page may call either. */
    idl_install_method(ctx, nnm_p, "setNamedItem", g_set_named_id);
    idl_install_method(ctx, nnm_p, "setNamedItemNS", g_set_named_id);
    JS_SetClassProto(ctx, g_nnm_class, nnm_p);
}

JSValue named_node_map_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_nnm_class);
    DCHECK(!JS_IsNull(proto), "NamedNodeMap.prototype was asked for in a realm that never ran its install");
    return proto;   /* OWNED */
}

void attr_install(JSContext *ctx, JSValueConst global)
{
    DCHECK(g_ready, "the Attr interfaces were installed before their prototypes were built");
    {
        JSValue attr_p = node_type_proto(ctx, LXB_DOM_NODE_TYPE_ATTRIBUTE), nnm_p = named_node_map_proto(ctx);
        JSValue nnm = idl_interface_object(ctx, "NamedNodeMap", nnm_p);
        node_install_interface(ctx, global, "Attr", attr_p);
        idl_define_global_property_reference(ctx, global, "NamedNodeMap", nnm);
        JS_FreeValue(ctx, attr_p);
        JS_FreeValue(ctx, nnm_p);
    }
}

void attr_free(JSRuntime *rt)
{
    if (!g_ready) return;
    JS_FreeValueRT(rt, g_nnm_key);   /* the prototypes are the REALMS' — released with their contexts */
    g_nnm_key = JS_UNDEFINED;
    g_ready = 0;
    /* THE TWO CLASS IDS ARE NOT PUT BACK HERE. They are declared under `element`, whose release ends in
       agent_state_undo — one reset, computed from the registry that already holds both addresses and their
       kind, rather than a second list kept in step with the declarations above by whoever remembered.
       AND THE CASCADE REACHED THIS FILE, which is the claim that entitles element_free's last line to put
       them back: element_free calls attr_free and this says so. See core/agent_state.h. */
    agent_state_reached("element");
}
