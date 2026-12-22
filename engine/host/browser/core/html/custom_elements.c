/* HTML §4.13 "Custom elements": registries, definitions, the reaction queues, the upgrade, and the constructor
   of every HTML element interface (HTML §3.2.3 "HTML element constructors").

   - A reaction is queued where the DOM changes, inside a C body that cannot park, and invoked later: by
     core/idl_args.c after the steps of the `[CEReactions]` member that caused it, or by a microtask over the
     backup element queue (§4.13.6 "Custom element reactions"). An upgrade is itself a reaction, because §4.13.5
     "Upgrades" constructs the page's class.
   - The queues, the definitions and every per-element field are JS values, so a flow's changes to them are
     captured in its delta and park with it.
   - A registry belongs to a node, not to the document: `CustomElementRegistry` is constructible, and a scoped
     registry is associated with a Document, a ShadowRoot or an Element. Every lookup therefore starts at the
     node.

   Steps are numbered as in the edition engine/specindex records. */
#include <string.h>
#include <stdlib.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/dom/node.h"
#include "core/dom/names.h"
#include "core/dom/attr_list.h"   /* the attribute walk's (namespace, local name) accessors */
#include "core/css/css_cascade_pass.h"   /* the layout job's record a `:defined` change may not land inside */
#include "core/dom/element.h"
#include "core/dom/document.h"
#include "core/dom/shadow_root.h"
#include "core/html/html_element.h"
#include "core/html/custom_elements.h"
#include "core/html/element_internals.h"
#include "solver/concolic.h"      /* an is value can be unknown */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */

/* §4.13.4 "The CustomElementRegistry interface". A registry's state is one null-prototyped record in one slot,
   whose key is a private symbol, so the page can neither read it nor see it in its own keys.

   Each realm has its Document's registry, `customElements`, in a realm slot: a frame's definitions are its own. */
static JSClassID g_registry_class;
/* The Document's registry, one per realm. */
static JSClassID g_registry_slot = JS_INVALID_CLASS_ID;
/* The key of the record's slot. */
static JSValue g_reg_key = JS_UNDEFINED;
static JSAtom  g_atom_reg = JS_ATOM_NULL;
/* The record's fields. */
static JSAtom g_atom_defs = JS_ATOM_NULL;      /* the definition set, by name */
static JSAtom g_atom_order = JS_ATOM_NULL;     /* the same set in definition order, to find one by constructor */
static JSAtom g_atom_whendef = JS_ATOM_NULL;   /* the when-defined promise map */
static JSAtom g_atom_scoped = JS_ATOM_NULL;    /* is scoped */
static JSAtom g_atom_docs = JS_ATOM_NULL;      /* the scoped document set */
static JSAtom g_atom_defining = JS_ATOM_NULL;  /* element definition is running */

/* This realm's HTMLElement interface object, which §3.2.3 step 7.1 compares by identity. Written by
   custom_elements_html_constructor. */
static JSClassID g_html_ctor_slot = JS_INVALID_CLASS_ID;

/* A node's custom element registry (DOM §4.4, §4.8, §4.9), in a slot on its wrapper. JS_NULL is a registry of
   null; an absent slot means no algorithm has written one, and ce_registry_of_node derives the answer. */
static JSValue g_node_reg_key = JS_UNDEFINED;
static JSAtom  g_atom_node_reg = JS_ATOM_NULL;

/* The upgrade writes an element's state three times and deletes its definition again when it fails, so these
   slots are writable and configurable. Their keys are private symbols, which the page cannot name. */
#define CE_SLOT_FLAGS (JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE)

/* The registry's record, or JS_UNDEFINED for an object that is no registry. Owned. */
static JSValue ce_reg_record(JSContext *ctx, JSValueConst reg)
{
    JSValue v;

    if (!JS_IsObject(reg)) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &v, reg, g_atom_reg) <= 0) return JS_UNDEFINED;
    return v;
}

/* One field of it. Owned. */
static JSValue ce_reg_field(JSContext *ctx, JSValueConst reg, JSAtom f)
{
    JSValue rec = ce_reg_record(ctx, reg), v;

    DCHECK(JS_IsObject(rec), "a custom element registry field was read off something that is not a registry — "
                             "every member brand-checks its receiver before it reads one");
    v = JS_GetProperty(ctx, rec, f);
    JS_FreeValue(ctx, rec);
    return v;
}

static bool ce_reg_flag(JSContext *ctx, JSValueConst reg, JSAtom f)
{
    JSValue rec = ce_reg_record(ctx, reg), v;
    bool b;

    if (!JS_IsObject(rec)) { JS_FreeValue(ctx, rec); return false; }
    v = JS_GetProperty(ctx, rec, f);
    b = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    return b;
}

static void ce_reg_set_flag(JSContext *ctx, JSValueConst reg, JSAtom f, bool b)
{
    JSValue rec = ce_reg_record(ctx, reg);

    DCHECK(JS_IsObject(rec), "a custom element registry flag was written onto something that is not a registry");
    JS_SetProperty(ctx, rec, f, b ? JS_TRUE : JS_FALSE);
    JS_FreeValue(ctx, rec);
}

/* A new registry with an empty definition set. Owned. */
static JSValue ce_registry_new(JSContext *ctx, bool scoped)
{
    JSValue reg, rec, proto;

    proto = JS_GetClassProto(ctx, g_registry_class);
    DCHECK(!JS_IsNull(proto), "a CustomElementRegistry was minted in a realm that never ran its prototype "
                              "install — §3.7 gives every realm its own, and the members on it answer out of "
                              "the realm that defined them");
    reg = JS_NewObjectProtoClass(ctx, proto, g_registry_class);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(reg), "a CustomElementRegistry could not be allocated");
    rec = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(rec), "a CustomElementRegistry's record could not be allocated");
    {
        /* A JS object cannot be keyed by the page's constructor, and a slot on the constructor would be visible
           to the page, so the set is kept a second time as an array. ce_define_commit writes both. */
        JSValue defs = JS_NewObjectProto(ctx, JS_NULL);
        JSValue order = JS_NewArray(ctx);
        JSValue pending = JS_NewObjectProto(ctx, JS_NULL);
        JSValue docs = JS_NewArray(ctx);

        CHECK(!JS_IsException(defs) && !JS_IsException(order) && !JS_IsException(pending) &&
              !JS_IsException(docs),
              "custom elements: OOM building a registry's definition set — a dropped definition is a class "
              "whose lifecycle code never runs");
        JS_SetProperty(ctx, rec, g_atom_defs, defs);
        JS_SetProperty(ctx, rec, g_atom_order, order);
        JS_SetProperty(ctx, rec, g_atom_whendef, pending);
        JS_SetProperty(ctx, rec, g_atom_docs, docs);
    }
    JS_SetProperty(ctx, rec, g_atom_scoped, scoped ? JS_TRUE : JS_FALSE);
    JS_SetProperty(ctx, rec, g_atom_defining, JS_FALSE);
    JS_DefinePropertyValue(ctx, reg, g_atom_reg, rec, CE_SLOT_FLAGS);
    return reg;
}

/* This realm's Document's registry. Owned. */
static JSValue ce_document_registry(JSContext *ctx)
{
    DCHECK(g_registry_slot != JS_INVALID_CLASS_ID,
           "the Document's custom element registry was reached before custom_elements_init declared its slot");
    return realm_value_get(ctx, g_registry_slot);
}

/* The receiver check of every member (Web IDL §3.7.7 "Operations"). False with a TypeError pending. */
static bool ce_registry_this(JSContext *ctx, JSValueConst this_val)
{
    JSValue rec = ce_reg_record(ctx, this_val);
    bool ok = JS_IsObject(rec);

    JS_FreeValue(ctx, rec);
    /* ce_registry_new writes the class id and the record together. */
    DCHECK(ok == custom_elements_is_registry(this_val),
           "a CustomElementRegistry's class-id brand and its internal-slot record disagree about the same "
           "object — one of the two mints is incomplete");
    if (!ok) JS_ThrowTypeError(ctx, "not a CustomElementRegistry");
    return ok;
}

/* DOM §4.4 "Interface Node": a node's node document, or itself for a Document. */
static lxb_dom_document_t *ce_node_document(lxb_dom_node_t *n)
{
    if (!n) return NULL;
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) return lxb_dom_interface_document(n);
    return n->owner_document;
}

/* A document's registry. It is null for every document but the realm's own, which HTML §4.13.4 creates with one,
   so an element in a DOMParser or createHTMLDocument document is not upgraded until it is adopted. Owned. */
static JSValue ce_registry_of_document(JSContext *ctx, const lxb_dom_document_t *doc)
{
    lxb_dom_node_t *dn = node_of(document_object(ctx));

    if (!doc || !dn || ce_node_document(dn) != doc) return JS_NULL;
    return ce_document_registry(ctx);
}

/* §4.13.4 "look up a custom element registry": the registry of an Element, a ShadowRoot or a Document, and null
   for any other node. Owned.

   An absent slot is derived. The operations that create a node give it its document's registry unless a scoped
   one is named, so the derived answer is the one they would have stored, and only a scoped registry or null has
   to be written. */
static JSValue ce_registry_of_node(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n, *root;
    JSValue v;

    if (!JS_IsObject(wrap)) return JS_NULL;
    if (JS_GetOwnSlot(ctx, &v, wrap, g_atom_node_reg) > 0) return v;   /* the slot, JS_NULL included */
    n = node_of(wrap);
    if (!n) return JS_NULL;
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT && n->type != LXB_DOM_NODE_TYPE_DOCUMENT && !shadow_root_is(n))
        return JS_NULL;                                                /* any other node */
    /* An element in a shadow tree was created with the shadow root's registry. A root without a wrapper was
       never given one, and none is made here: this runs for every element inserted. */
    root = node_root(n);
    if (root && root != n && shadow_root_is(root)) {
        JSValueConst rw = node_wrap_peek(root);
        JSValue rv;

        if (JS_IsObject(rw) && JS_GetOwnSlot(ctx, &rv, rw, g_atom_node_reg) > 0) return rv;
    }
    return ce_registry_of_document(ctx, ce_node_document(n));
}

/* Associates a registry with a node. HTML §4.13.4 fixes the association once made, but DOM §4.5's adopt re-derives
   a null or global registry each time a node changes documents, so what never changes is a scoped one. */
static void ce_node_set_registry(JSContext *ctx, JSValueConst wrap, JSValueConst reg)
{
    JSValue prev;

    DCHECK(JS_IsObject(wrap), "a custom element registry was associated with something that is not a node");
    if (JS_GetOwnSlot(ctx, &prev, wrap, g_atom_node_reg) > 0) {
        bool same = JS_VALUE_GET_PTR(prev) == JS_VALUE_GET_PTR(reg);
        bool was_scoped = JS_IsObject(prev) && ce_reg_flag(ctx, prev, g_atom_scoped);
        JS_FreeValue(ctx, prev);
        DCHECK(same || !was_scoped,
               "a node's SCOPED custom element registry was replaced — HTML states the association cannot be "
               "changed once it is made, and DOM §4.5 adopt's own re-derivation is guarded against exactly "
               "this, so the second writer is one that read the node's registry wrong");
    }
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_node_reg, JS_DupValue(ctx, reg), CE_SLOT_FLAGS);
}

/* The class id is the brand: the state is in a slot and the object has no opaque. */
bool custom_elements_is_registry(JSValueConst v)
{
    return g_registry_class != 0 && JS_GetClassID(v) == g_registry_class;
}

bool custom_elements_registry_is_scoped(JSContext *ctx, JSValueConst reg)
{
    DCHECK(custom_elements_is_registry(reg),
           "§4.13.4's `is scoped` was asked of something that is not a CustomElementRegistry");
    return ce_reg_flag(ctx, reg, g_atom_scoped);
}

void custom_elements_node_associate_registry(JSContext *ctx, JSValueConst wrap, JSValueConst reg)
{
    ce_node_set_registry(ctx, wrap, reg);
}

JSValue custom_elements_document_registry(JSContext *ctx)
{
    return ce_document_registry(ctx);
}

/* A node's registry, for an algorithm that passes it on: DOM §4.4's clone gives a copy's shadow root the
   original's. Owned. */
JSValue custom_elements_node_registry(JSContext *ctx, JSValueConst wrap)
{
    return ce_registry_of_node(ctx, wrap);
}
static int    g_ready;
static JSAtom g_atom_prototype = JS_ATOM_NULL;
static JSAtom g_atom_ctor = JS_ATOM_NULL;
static JSAtom g_atom_proto = JS_ATOM_NULL;
static JSAtom g_atom_observed = JS_ATOM_NULL;      /* the definition's observed attributes */
static JSAtom g_atom_observed_src = JS_ATOM_NULL;  /* the class's `observedAttributes` */
static JSAtom g_atom_callbacks = JS_ATOM_NULL;     /* the definition's lifecycle callbacks */
/* Fields of a definition (§4.13.4 step 15). The name and the local name are equal for an autonomous custom
   element and differ for a customized built-in. The construction stack is an Array, so it parks with the flow
   inside the constructor. */
static JSAtom g_atom_name = JS_ATOM_NULL;
static JSAtom g_atom_local = JS_ATOM_NULL;
static JSAtom g_atom_stack = JS_ATOM_NULL;
/* The definition's form-associated, disable internals and disable shadow, as one integer of CE_DEF_* bits. They
   are read when the class is defined, so a later assignment to the class changes no element. */
static JSAtom g_atom_flags = JS_ATOM_NULL;
static JSAtom g_atom_disabled_src = JS_ATOM_NULL;   /* the class's `disabledFeatures` */
static JSAtom g_atom_form_assoc_src = JS_ATOM_NULL; /* the class's `formAssociated` */

/* An element's custom element definition, in a slot on its wrapper. A reaction takes its callback from here,
   not from a lookup by name. */
static JSValue g_def_key = JS_UNDEFINED;
static JSAtom  g_atom_def = JS_ATOM_NULL;

/* DOM §4.9 "Interface Element": an element's custom element state, on its wrapper. It is not implied by the
   definition, which is non-null in three of the five states. An absent slot is the state the element was
   created with (ce_state_derive): the parser's elements are never written. */
static JSValue g_state_key = JS_UNDEFINED;
static JSAtom  g_atom_state = JS_ATOM_NULL;

/* DOM §4.9: an element's is value, on its wrapper. An absent slot is null. */
static JSValue g_is_key = JS_UNDEFINED;
static JSAtom  g_atom_is = JS_ATOM_NULL;

/* The keys of §4.13.4 step 14.3's lifecycleCallbacks, in the map's order. Step 14.4 reads them in that order
   from a prototype that may be a Proxy, so the order is observable. The form callbacks are a second list
   because step 14.13 reads them later, and only for a form-associated class. Both index one callback map. */
#define CE_LIFECYCLE_CALLBACKS(X) \
    X(CE_CB_CONNECTED,     "connectedCallback") \
    X(CE_CB_DISCONNECTED,  "disconnectedCallback") \
    X(CE_CB_CONNECTED_MOVE, "connectedMoveCallback") \
    X(CE_CB_ADOPTED,       "adoptedCallback") \
    X(CE_CB_ATTR_CHANGED,  "attributeChangedCallback")
/* Step 14.13's list, in its order. */
#define CE_FORM_CALLBACKS(X) \
    X(CE_CB_FORM_ASSOCIATED,    "formAssociatedCallback") \
    X(CE_CB_FORM_RESET,         "formResetCallback") \
    X(CE_CB_FORM_DISABLED,      "formDisabledCallback") \
    X(CE_CB_FORM_STATE_RESTORE, "formStateRestoreCallback")
#define CE_CB_ID(id, name)   id,
#define CE_CB_NAME(id, name) name,
enum { CE_LIFECYCLE_CALLBACKS(CE_CB_ID) CE_FORM_CALLBACKS(CE_CB_ID) CE_CB_COUNT,
       /* the first form callback's index */
       CE_CB_LIFECYCLE_COUNT = CE_CB_FORM_ASSOCIATED };
static const char *const CE_CALLBACK_NAMES[CE_CB_COUNT] = {
    CE_LIFECYCLE_CALLBACKS(CE_CB_NAME) CE_FORM_CALLBACKS(CE_CB_NAME)
};
static JSAtom g_cb_atoms[CE_CB_COUNT];
/* Pool entries of the interface's members. */
static int    g_id_define, g_id_get, g_id_get_name, g_id_when_defined, g_id_upgrade, g_id_initialize;

/* An element's is value: a string, an unknown, or JS_UNDEFINED for null. Owned. */
static JSValue ce_is_value_of(JSContext *ctx, JSValueConst wrap)
{
    JSValue v;

    if (!JS_IsObject(wrap)) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &v, wrap, g_atom_is) <= 0) return JS_UNDEFINED;
    DCHECK(JS_IsString(v) || concolic_is(v),
           "an element's is-value slot holds something that is neither a string nor an unknown — DOM §4.9's is "
           "value is null or a string, the absent slot IS the null, and the only writer is "
           "custom_elements_created_with_is_value");
    return v;
}

/* The definition with this name in a registry, or JS_UNDEFINED. Owned. This is the question get, whenDefined
   and define's step 3 ask. §4.13.3's lookup is another one: it is given an element, and compares its local name
   and is value. */
static JSValue ce_find_by_name(JSContext *ctx, JSValueConst registry, const char *name, size_t len)
{
    JSAtom a;
    JSValue def;

    if (!JS_IsObject(registry)) return JS_UNDEFINED;
    a = JS_NewAtomLen(ctx, name, len);
    CHECK(a != JS_ATOM_NULL, "custom elements: a name could not be interned");
    {
        JSValue defs = ce_reg_field(ctx, registry, g_atom_defs);
        def = JS_GetProperty(ctx, defs, a);
        JS_FreeValue(ctx, defs);
    }
    JS_FreeAtom(ctx, a);
    return def;
}

/* Whether the definition's local name is `local`. */
static bool ce_def_local_is(JSContext *ctx, JSValueConst def, const char *local, size_t len)
{
    JSValue lo = JS_GetProperty(ctx, def, g_atom_local);
    size_t got = 0;
    const char *s = JS_ToCStringLen(ctx, &got, lo);
    bool same;

    DCHECK(s != NULL, "a custom element definition's local name is not a string — every definition this "
                      "component commits carries the DOMString §4.13.4 step 15 gives it");
    same = s != NULL && got == len && memcmp(s, local, len) == 0;
    if (s) JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, lo);
    return same;
}

/* §4.13.3 "Core concepts", look up a custom element definition, for a node: its registry, namespace, local name
   and is value. JS_UNDEFINED when there is none. Owned.

   Step 3 compares both names: `define("my-btn", C, {extends: "button"})` is found by name for a `<my-btn>`,
   which is not a button and must not match. Step 4 finds a customized built-in by the element's is value. */
static JSValue ce_find_for_node(JSContext *ctx, JSValueConst wrap, const char *name, size_t len)
{
    const lxb_dom_node_t *n = node_of(wrap);
    JSValue reg, def;

    if (!n || n->ns != LXB_NS_HTML) return JS_UNDEFINED;         /* step 2 */
    reg = ce_registry_of_node(ctx, wrap);
    def = ce_find_by_name(ctx, reg, name, len);                  /* step 3, by name */

    if (JS_IsObject(def) && !ce_def_local_is(ctx, def, name, len)) {   /* step 3, by local name */
        JS_FreeValue(ctx, def);
        def = JS_UNDEFINED;
    }
    if (!JS_IsObject(def)) {                                     /* step 4 */
        JSValue is = ce_is_value_of(ctx, wrap);
        size_t ilen = 0;
        /* Named residual. Not covered: an is value that is unknown, which step 4 answers with any definition of
           this local name or with none, and this answers with none. Next diff builds: that question asked with
           an arm for each candidate definition, named by its name because an index changes as definitions are
           added; ce_try_upgrade has to become a step that can fork first, since it runs in the insertion steps.
           Absence shows as: `createElement("button", {is: <unknown>})` staying in state "undefined" though a
           matching definition exists. */
        const char *iv = JS_IsString(is) ? JS_ToCStringLen(ctx, &ilen, is) : NULL;

        if (iv) {
            def = ce_find_by_name(ctx, reg, iv, ilen);
            if (JS_IsObject(def) && !ce_def_local_is(ctx, def, name, len)) {
                JS_FreeValue(ctx, def);
                def = JS_UNDEFINED;
            }
            JS_FreeCString(ctx, iv);
        }
        JS_FreeValue(ctx, is);
    }
    JS_FreeValue(ctx, reg);
    return def;                                                  /* step 5 */
}

/* §4.13.3 "Core concepts": which requirement of a valid custom element name fails, or CE_NAME_OK. The
   definition is a conjunction, not a grammar: any code point the tokenizer can read back in a name is allowed,
   so `x-a=b` and `emotion-😍` are valid. */
CeNameVerdict custom_elements_name_verdict(const char *name, size_t len)
{
    /* the hyphenated SVG and MathML element names */
    static const char *const RESERVED[] = {
        "annotation-xml", "color-profile", "font-face", "font-face-src", "font-face-uri",
        "font-face-format", "font-face-name", "missing-glyph", NULL
    };
    size_t i;
    bool hyphen = false;

    if (!dom_valid_element_local_name(name, len)) return CE_NAME_NOT_A_LOCAL_NAME;
    /* The first requirement has refused the empty name, so there is a first byte to read. */
    DCHECK(name != NULL && len > 0,
           "DOM §1.4 accepted a name that is empty or absent — bullet 1 of §4.13.3 is what guarantees bullet "
           "2 has a 0th code point to look at, so this predicate's order is not an optimisation to reverse");
    if (name[0] < 'a' || name[0] > 'z') return CE_NAME_NOT_LOWER_ALPHA_FIRST;  /* the 0th code point */
    for (i = 0; i < len; i++) {
        if (name[i] >= 'A' && name[i] <= 'Z') return CE_NAME_HAS_UPPER;  /* it contains no ASCII upper alphas */
        if (name[i] == '-') hyphen = true;                               /* it contains a U+002D (-) */
    }
    if (!hyphen) return CE_NAME_NO_HYPHEN;
    for (i = 0; RESERVED[i]; i++)
        if (strlen(RESERVED[i]) == len && memcmp(RESERVED[i], name, len) == 0) return CE_NAME_RESERVED;
    return CE_NAME_OK;
}

/* The reason a name was refused, for the SyntaxError's message. */
const char *custom_elements_name_why(CeNameVerdict v)
{
    static const char *const WHY[CE_NAME_VERDICT_COUNT] = {
        [CE_NAME_OK]                    = NULL,
        [CE_NAME_NOT_A_LOCAL_NAME]      = "not a valid custom element name: it is not a valid element local "
                                          "name (DOM §1.4) — it is empty, or contains U+0000, ASCII "
                                          "whitespace, U+002F (/) or U+003E (>)",
        [CE_NAME_NOT_LOWER_ALPHA_FIRST] = "not a valid custom element name: its 0th code point is not an "
                                          "ASCII lower alpha",
        [CE_NAME_HAS_UPPER]             = "not a valid custom element name: it contains an ASCII upper alpha",
        [CE_NAME_NO_HYPHEN]             = "not a valid custom element name: it contains no U+002D (-)",
        [CE_NAME_RESERVED]              = "not a valid custom element name: it is one of the eight hyphenated "
                                          "SVG/MathML element names the standard reserves",
    };

    /* CHECKs, because the next line would read past the table or hand a NULL to a `%s` in release too. */
    CHECK(v > CE_NAME_OK && v < CE_NAME_VERDICT_COUNT,
          "a reason sentence was asked for a name §4.13.3 ACCEPTS, or for a verdict outside CeNameVerdict — "
          "the caller is about to throw a SyntaxError for a name this predicate did not refuse");
    CHECK(WHY[v] != NULL,
          "a §4.13.3 verdict carries no sentence — a requirement was added to CeNameVerdict without the "
          "message its SyntaxError is supposed to name, so the page would be told the wrong reason");
    return WHY[v];
}

bool custom_elements_name_is_valid(const char *name, size_t len)
{
    return custom_elements_name_verdict(name, len) == CE_NAME_OK;
}

/* The state an element was created with (DOM §4.9 "Interface Element", create an element step 6.3): "undefined"
   for an HTML element whose local name is a valid custom element name, else "uncustomized".

   Step 6.3's other condition, a non-null is value, is not asked: custom_elements_created_with_is_value writes
   the state with the is value, so such an element has a slot. The `is` attribute does not answer it, since it
   can change later. */
static int ce_state_derive(const lxb_dom_node_t *n)
{
    size_t len = 0;
    const lxb_char_t *tag;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return CE_STATE_UNCUSTOMIZED;
    if (n->ns != LXB_NS_HTML) return CE_STATE_UNCUSTOMIZED;
    tag = lxb_dom_element_local_name(lxb_dom_interface_element((lxb_dom_node_t *)n), &len);
    if (tag && len && custom_elements_name_is_valid((const char *)tag, len)) return CE_STATE_UNDEFINED;
    return CE_STATE_UNCUSTOMIZED;
}

/* An element's custom element state. */
static int ce_state_of(JSContext *ctx, JSValueConst wrap)
{
    JSValue v;
    int32_t s = 0;

    if (!JS_IsObject(wrap)) return CE_STATE_UNCUSTOMIZED;
    if (JS_GetOwnSlot(ctx, &v, wrap, g_atom_state) > 0) {
        int ok = JS_ToInt32(ctx, &s, v) == 0;
        JS_FreeValue(ctx, v);
        DCHECK(ok && s >= CE_STATE_UNCUSTOMIZED && s <= CE_STATE_CUSTOM,
               "an element's custom element state slot holds something that is not one of DOM §4.9's five "
               "values — the slot is written by ce_set_state and by nothing else");
        return (int)s;
    }
    return ce_state_derive(node_of(wrap));
}

/* HTML §4.16.3 "Pseudo-classes", `:defined`: whether the element's state is "uncustomized" or "custom" (DOM §4.9).
   A selector asks this of every candidate, so no wrapper is made: an element without one has no state written. */
bool custom_elements_is_defined(const lxb_dom_node_t *n)
{
    JSValueConst wrap;
    JSContext *ctx;
    int st;

    DCHECK(n != NULL, "the :defined pseudo-class was asked about no node — lxb_selectors only reaches this arm "
                      "for a candidate it is standing on");
    DCHECK(n->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "the :defined pseudo-class was asked about a node that is not an ELEMENT — DOM §4.9's custom "
           "element state is a property of elements, and lxb_selectors_match_node filters non-elements before "
           "any pseudo-class arm runs");
    wrap = node_wrap_peek(n);
    if (!JS_IsObject(wrap)) { st = ce_state_derive(n); }
    else {
        ctx = document_realm_of(n);
        DCHECK(ctx != NULL,
               "an element that ALREADY HAS a wrapper sits in a document with no realm record — a wrapper is "
               "built by node_wrap in some realm, so the document it belongs to has one. Give that document a "
               "record, or establish how this node got a wrapper without one");
        st = ce_state_of(ctx, wrap);
    }
    return st == CE_STATE_UNCUSTOMIZED || st == CE_STATE_CUSTOM;
}

static void ce_set_state(JSContext *ctx, JSValueConst wrap, int state)
{
    DCHECK(JS_IsObject(wrap), "a custom element state was written onto something that is not an element wrapper");
    DCHECK(state >= CE_STATE_UNCUSTOMIZED && state <= CE_STATE_CUSTOM,
           "a custom element state DOM §4.9 does not name was written onto an element");
    /* `:defined` matches on the state, and an upgrade changes it without changing the tree. */
    DCHECK(node_of(wrap) != NULL, "a custom element state was written onto a wrapper with no node");
    css_cascade_element_state_written(node_of(wrap));
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_state, JS_NewInt32(ctx, state), CE_SLOT_FLAGS);
}


/* §4.13.6 "Custom element reactions". A reaction is an Array of its type and operands, an element queue is an
   Array of element wrappers, and an element's reaction queue is an Array in a slot on its wrapper.

   The reactions stack is one pointer. A declared member's own steps run inside one activation of the IDL
   machine (core/idl_args.c), so no second queue can be current at the same time, and a shared stack would put
   two writes in the flow's delta for every DOM call. */
STATIC_ACTIVATION static CustomElementQueue *g_current;   /* the running member's queue, or NULL */
static JSValue g_ce_backup = JS_UNDEFINED;   /* the backup element queue */
static JSValue g_rq_key = JS_UNDEFINED;      /* an element's reaction queue */
static JSAtom  g_atom_rq = JS_ATOM_NULL;
/* The number of reactions already removed, as a property of the queue. A callback may append to the queue being
   drained, and a head index leaves the append in place. */
static JSAtom  g_atom_rq_head = JS_ATOM_NULL;
/* The backup queue's "processing the backup element queue" flag, on the queue itself. */
static JSAtom  g_atom_backup_flag = JS_ATOM_NULL;
static int     g_backup_stepid = -1;

static uint32_t ce_array_len(JSContext *ctx, JSValueConst arr)
{
    JSValue lv = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;
    JS_ToUint32(ctx, &n, lv);
    JS_FreeValue(ctx, lv);
    return n;
}

static void ce_array_push(JSContext *ctx, JSValueConst arr, JSValue v)
{
    JS_DefinePropertyValueUint32(ctx, (JSValue)arr, ce_array_len(ctx, arr), v, JS_PROP_C_W_E);
}

static void ce_array_set_len(JSContext *ctx, JSValueConst arr, uint32_t n)
{
    JS_SetPropertyStr(ctx, (JSValue)arr, "length", JS_NewUint32(ctx, n));
}

/* §4.13.4's active custom element constructor map, one per agent. §3.2.3 step 3 reads it to learn which
   registry the class being constructed was defined in.

   It is kept as a stack of [constructor, registry]. The map is only written by pairs of steps around a
   construct (§4.13.5 "Upgrades", and DOM §4.9's create an element), and the second step of a pair restores what
   the first replaced, so the last entry for a constructor is the map's. */
static JSValue g_active_ctor_map = JS_UNDEFINED;

/* The map's registry for a constructor, or JS_UNDEFINED. It is JS_NULL for an element whose registry is null.
   Owned. */
static JSValue ce_active_registry(JSContext *ctx, JSValueConst ctor)
{
    uint32_t n, i;

    DCHECK(JS_IsObject(g_active_ctor_map),
           "§4.13.4's active custom element constructor map was read before custom_elements_init built it");
    n = ce_array_len(ctx, g_active_ctor_map);
    for (i = n; i > 0; i--) {
        JSValue e = JS_GetPropertyUint32(ctx, g_active_ctor_map, i - 1);
        JSValue c = JS_GetPropertyUint32(ctx, e, 0);
        bool hit = JS_VALUE_GET_PTR(c) == JS_VALUE_GET_PTR(ctor);

        JS_FreeValue(ctx, c);
        if (hit) {
            JSValue r = JS_GetPropertyUint32(ctx, e, 1);
            JS_FreeValue(ctx, e);
            return r;
        }
        JS_FreeValue(ctx, e);
    }
    return JS_UNDEFINED;
}

/* Before the construct: DOM §4.9 create an element steps 5.1.2 and 5.1.3, §4.13.5 steps 8 to 10. */
void custom_elements_active_ctor_enter(JSContext *ctx, JSValueConst ctor, JSValueConst registry)
{
    JSValue e = JS_NewArray(ctx);

    DCHECK(JS_IsObject(g_active_ctor_map),
           "§4.13.4's active custom element constructor map was written before custom_elements_init built it");
    DCHECK(JS_IsConstructor(ctx, ctor),
           "§4.13.4's active custom element constructor map was keyed by something that is not a constructor. "
           "The key is a DEFINITION's constructor and HTML §4.13.4's `define` step 1 is \"If IsConstructor("
           "constructor) is false, then throw a TypeError\", so anything else here came from a definition this "
           "component never committed — and HTML §3.2.3 \"HTML element constructors\" step 3 would then key "
           "its lookup on a value no `super()` can ever present");
    CHECK(!JS_IsException(e), "an active custom element constructor map entry could not be allocated");
    JS_DefinePropertyValueUint32(ctx, e, 0, JS_DupValue(ctx, ctor), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, e, 1, JS_DupValue(ctx, registry), JS_PROP_C_W_E);
    ce_array_push(ctx, g_active_ctor_map, e);
}

/* After it, whether or not it threw. `ctor` is the constructor the matching enter named. */
void custom_elements_active_ctor_leave(JSContext *ctx, JSValueConst ctor)
{
    uint32_t n = ce_array_len(ctx, g_active_ctor_map);

    (void)ctor;   /* only the assert reads it */
    DCHECK(n > 0, "§4.13.4's active custom element constructor map was restored with nothing on it. Two "
                  "algorithms bracket a Construct with this pair, each on its own live path — HTML §4.13.5 "
                  "\"Upgrades\" steps 8-9 and its step 10 regardless-list, and DOM §4.9 \"Interface Element\" "
                  "create an element's set and restore around its Construct — so an empty map means a leave "
                  "ran in a world that never entered");
#if APICLIENT_DEV
    {
        JSValue e = JS_GetPropertyUint32(ctx, g_active_ctor_map, n - 1);
        JSValue c = JS_GetPropertyUint32(ctx, e, 0);
        bool mine = JS_VALUE_GET_PTR(c) == JS_VALUE_GET_PTR(ctor);

        JS_FreeValue(ctx, c);
        JS_FreeValue(ctx, e);
        DCHECK(mine, "§4.13.4's active custom element constructor map was restored for a constructor that is "
                     "not the one on top of it. Every enter/leave pair brackets ONE Construct and nests, so a "
                     "mismatch is a leave that ran out of order — the entry below is another algorithm's "
                     "previousRegistry, and dropping it makes HTML §3.2.3 \"HTML element constructors\" step 3 "
                     "answer that algorithm's constructor out of a registry it never named");
    }
#endif
    ce_array_set_len(ctx, g_active_ctor_map, n - 1);
}

/* Appends a node's document to a registry's scoped document set, once: define's step 17 upgrades each
   document's elements once per entry. The entries are Document wrappers. */
static void ce_scoped_docs_append(JSContext *ctx, JSValueConst registry, lxb_dom_node_t *n)
{
    lxb_dom_document_t *doc = ce_node_document(n);
    JSValue docs, wrap;
    uint32_t len, i;

    if (!doc) return;
    docs = ce_reg_field(ctx, registry, g_atom_docs);
    wrap = node_wrap(ctx, lxb_dom_interface_node(doc));
    if (!JS_IsObject(wrap)) { JS_FreeValue(ctx, wrap); JS_FreeValue(ctx, docs); return; }
    len = ce_array_len(ctx, docs);
    for (i = 0; i < len; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, docs, i);
        bool same = JS_VALUE_GET_PTR(e) == JS_VALUE_GET_PTR(wrap);

        JS_FreeValue(ctx, e);
        if (same) { JS_FreeValue(ctx, wrap); JS_FreeValue(ctx, docs); return; }
    }
    ce_array_push(ctx, docs, wrap);
    JS_FreeValue(ctx, docs);
}

/* An element's reaction queue. Owned; JS_UNDEFINED when it has none and `create` is 0. */
static JSValue ce_reaction_queue(JSContext *ctx, JSValueConst wrap, int create)
{
    JSValue q;

    if (JS_GetOwnSlot(ctx, &q, wrap, g_atom_rq) > 0) {
        if (JS_IsObject(q)) return q;
        JS_FreeValue(ctx, q);
    }
    if (!create) return JS_UNDEFINED;
    q = JS_NewArray(ctx);
    CHECK(!JS_IsException(q), "an element's custom element reaction queue could not be allocated");
    JS_SetProperty(ctx, q, g_atom_rq_head, JS_NewUint32(ctx, 0));
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom_rq, JS_DupValue(ctx, q), 0);
    return q;
}

/* §4.13.6 enqueue an element on the appropriate element queue. */
static void ce_enqueue_element(JSContext *ctx, JSValueConst wrap)
{
    if (g_current) {                                        /* step 3 */
        if (JS_IsUndefined(g_current->queue)) {
            /* Made by the flow that first queues something, so a member that touches no custom element
               allocates nothing. */
            g_current->queue = JS_NewArray(ctx);
            CHECK(!JS_IsException(g_current->queue), "a §4.13.6 element queue could not be allocated");
            g_current->i = 0;
        }
        ce_array_push(ctx, g_current->queue, JS_DupValue(ctx, wrap));
        return;
    }
    /* Step 2, whose microtask is queued once per setting of the flag. */
    ce_array_push(ctx, g_ce_backup, JS_DupValue(ctx, wrap));
    {
        JSValue f = JS_GetProperty(ctx, g_ce_backup, g_atom_backup_flag);
        int set = JS_ToBool(ctx, f);
        JS_FreeValue(ctx, f);
        if (set) return;
        JS_SetProperty(ctx, g_ce_backup, g_atom_backup_flag, JS_TRUE);
    }
    /* Made here for each microtask, because a function carries the realm that made it and the queue is the agent's. */
    DCHECK(g_backup_stepid >= 0,
           "a reaction reached the backup element queue before custom_elements_init registered its driver");
    {
        JSValue fn = JS_NewCFunction2(ctx, NULL, "backupElementQueue", 0, JS_CFUNC_step, g_backup_stepid);
        CHECK(!JS_IsException(fn), "the backup element queue's driver could not be allocated");
        JS_EnqueueCallJob(ctx, fn, 0, NULL);
        JS_FreeValue(ctx, fn);
    }
}

void custom_elements_reactions_push(CustomElementQueue *q)
{
    DCHECK(g_current == NULL, "a declared member began its steps while another member's element queue was "
                              "still current — a member parks by RETURNING, so nothing can run between the "
                              "push and the pop and this nesting cannot exist");
    g_current = q;
}

void custom_elements_reactions_pop(void)
{
    g_current = NULL;
}

void custom_elements_queue_init(CustomElementQueue *q)
{
    int k;
    q->queue = JS_UNDEFINED;
    q->i = 0;
    q->phase = 0;
    custom_elements_upgrade_init(&q->up);
    q->reporting = 0;
    q->exc = JS_UNDEFINED;
    q->cur = q->cur_el = JS_UNDEFINED;
    q->syn = 0;
    report_exception_work_start(&q->rep);
    for (k = 0; k < 2 + CE_MAX_REACTION_ARGS; k++) q->cb[k] = JS_UNDEFINED;
}

void custom_elements_queue_visit(JSContext *ctx, CustomElementQueue *q, JSStepVisit *v)
{
    int k;
    v->val(ctx, &q->queue);
    v->val(ctx, &q->exc);
    v->val(ctx, &q->cur);
    v->val(ctx, &q->cur_el);
    report_exception_work_visit(ctx, &q->rep, v);
    custom_elements_upgrade_visit(ctx, &q->up, v);
    for (k = 0; k < 2 + CE_MAX_REACTION_ARGS; k++) v->val(ctx, &q->cb[k]);
}

/* Which arm of §4.13.6 step 1.3.1 the drain is parked in. A CE_REACTION_MOVE_PAIR parks where a callback
   reaction does, inside a lifecycle callback; `syn` says which of its two calls it is at. */
int custom_elements_queue_arm(const CustomElementQueue *q)
{
    if (q->reporting) return CE_ARM_REPORT;
    return q->up.stage ? CE_ARM_UPGRADE : CE_ARM_CALLBACK;
}

static void ce_enqueue_args(JSContext *ctx, JSValueConst wrap, JSValueConst def, int callback,
                            int argc, JSValueConst *args);
static bool ce_observes(JSContext *ctx, JSValueConst def, const char *local);

/* §4.13.5 "Upgrades", upgrade an element. Step 11 has three lists, each numbered from 1: the steps that may
   throw (11.1 to 11.4 here), those performed whether or not they threw, and those performed if they threw.

   This is not a step machine but a cursor its callers embed, because both catch what it throws: the reaction
   drain, and DOM §4.9's create an element for a customized built-in, which upgrades synchronously. `u->stage`
   is CE_UP_IDLE exactly when no upgrade is in flight.

   Returns JS_STEP_CONSTRUCT parked in the page's constructor, or 0 when the upgrade is over: with `*pexc`
   JS_UNDEFINED on success, or holding the exception for the caller to report. */
#define CE_UP_IDLE      0
#define CE_UP_CONSTRUCT 1   /* step 11.3 */
/* Step 11.1 threw. It is a stage of its own so that the steps performed after a throw run, and run once. */
#define CE_UP_SHADOW_REFUSED 2

void custom_elements_upgrade_init(CeUpgrade *u)
{
    int k;
    u->stage = CE_UP_IDLE;
    u->phase = 0;
    u->el = u->def = JS_UNDEFINED;
    STEP_CB_FOREACH(u->cb, k) u->cb[k] = JS_UNDEFINED;
}

void custom_elements_upgrade_visit(JSContext *ctx, CeUpgrade *u, JSStepVisit *v)
{
    int k;
    v->val(ctx, &u->el);
    v->val(ctx, &u->def);
    STEP_CB_FOREACH(u->cb, k) v->val(ctx, &u->cb[k]);
}

/* Releases what the upgrade held, when it is over. */
static void ce_upgrade_done(JSContext *ctx, CeUpgrade *u)
{
    JS_FreeValue(ctx, u->el);
    JS_FreeValue(ctx, u->def);
    u->el = u->def = JS_UNDEFINED;
    u->stage = CE_UP_IDLE;
}

int custom_elements_upgrade_run(JSContext *ctx, CeUpgrade *u, JSValueConst el, JSValueConst def,
                                JSValue cb_result, JSValue **out_cb, int *out_argc, JSValue *pexc)
{
    lxb_dom_node_t *node = node_of(el);
    JSValue stack, made = JS_UNDEFINED;
    int r, failed;

    *pexc = JS_UNDEFINED;
    /* The callers derive `el` and `def` again on a resume. */
    DCHECK(u->stage == CE_UP_IDLE ||
           (JS_VALUE_GET_PTR(u->el) == JS_VALUE_GET_PTR(el) &&
            JS_VALUE_GET_PTR(u->def) == JS_VALUE_GET_PTR(def)),
           "HTML §4.13.5 \"Upgrades\" was resumed with an element or a definition other than the pair it "
           "adopted at its first entry — a resume that renames them is running one upgrade's second half over "
           "another upgrade's element");
    if (u->stage == CE_UP_IDLE) {
        lxb_dom_attr_t *a;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Step 1. An element whose upgrade failed is never upgraded again. */
        {
            int st = ce_state_of(ctx, el);
            if (st != CE_STATE_UNDEFINED && st != CE_STATE_UNCUSTOMIZED) return 0;
        }
        DCHECK(node && node->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "an upgrade reaction was enqueued for something that is not an element");
        /* Held from here on, past the early return. */
        u->el = JS_DupValue(ctx, el);
        u->def = JS_DupValue(ctx, def);
        JS_DefinePropertyValue(ctx, (JSValue)el, g_atom_def, JS_DupValue(ctx, def), CE_SLOT_FLAGS);  /* step 2 */
        ce_set_state(ctx, el, CE_STATE_FAILED);                                           /* step 3 */
        /* Step 4. ce_enqueue_args keeps only the attributes the class observes. */
        for (a = lxb_dom_element_first_attribute(lxb_dom_interface_element(node)); a;
             a = lxb_dom_element_next_attribute(a)) {
            size_t nlen = 0, vlen = 0, slen = 0;
            const lxb_char_t *nm = lxb_dom_attr_local_name(a, &nlen);
            const lxb_char_t *val = lxb_dom_attr_value(a, &vlen);
            const lxb_char_t *ns = dom_attr_ns(a, &slen);
            JSValue args[4];
            int k;

            if (!nm || !nlen) continue;
            args[0] = JS_NewStringLen(ctx, (const char *)nm, nlen);
            args[1] = JS_NULL;
            args[2] = val ? JS_NewStringLen(ctx, (const char *)val, vlen) : JS_NULL;
            args[3] = ns ? JS_NewStringLen(ctx, (const char *)ns, slen) : JS_NULL;
            ce_enqueue_args(ctx, el, def, CE_CB_ATTR_CHANGED, 4, (JSValueConst *)args);
            for (k = 0; k < 4; k++) JS_FreeValue(ctx, args[k]);
        }
        if (node_is_connected(node))                                                      /* step 5 */
            ce_enqueue_args(ctx, el, def, CE_CB_CONNECTED, 0, NULL);
        /* Step 6. §3.2.3's constructor returns this entry, so `super()` answers with the element that is
           already in the tree. */
        stack = JS_GetProperty(ctx, def, g_atom_stack);
        DCHECK(JS_IsObject(stack), "a custom element definition carries no §4.13.3 construction stack");
        ce_array_push(ctx, stack, JS_DupValue(ctx, el));
        JS_FreeValue(ctx, stack);
        /* Steps 7 to 10. The leave below restores the map. */
        {
            JSValue ctor = JS_GetProperty(ctx, def, g_atom_ctor);
            JSValue reg = ce_registry_of_node(ctx, el);

            custom_elements_active_ctor_enter(ctx, ctor, reg);
            JS_FreeValue(ctx, reg);
            JS_FreeValue(ctx, ctor);
        }
        /* Step 11.1. An element can already have a shadow root here only if the parser attached it before the
           class was defined: attachShadow refuses a definition that disables shadow roots. */
        {
            JSValue sr = shadow_root_of_element_wrap(ctx, el);
            bool refuse = JS_IsObject(sr)
                          && custom_elements_definition_flag(ctx, def, CE_DEF_DISABLE_SHADOW);

            JS_FreeValue(ctx, sr);
            if (refuse) {
                JS_ThrowDOMException(ctx, "NotSupportedError",
                                     "this custom element's disabledFeatures contains \"shadow\" and the "
                                     "element being upgraded already has a shadow root");
                u->stage = CE_UP_SHADOW_REFUSED;
            } else {
                ce_set_state(ctx, el, CE_STATE_PRECUSTOMIZED);                            /* step 11.2 */
                u->stage = CE_UP_CONSTRUCT;
            }
        }
    }
    if (u->stage == CE_UP_CONSTRUCT) {
        JSValue ctor = JS_GetProperty(ctx, def, g_atom_ctor);
        /* Step 11.3. The machines that drive this declare catches_abrupt, so a throw comes back here as
           JS_EXCEPTION. */
        r = step_construct_run(ctx, &u->phase, STEP_CB(u->cb), ctor, 0, NULL,
                               cb_result, &made, out_cb, out_argc);
        JS_FreeValue(ctx, ctor);
        if (r > 0) return r;
        /* Step 11.4 fails for a constructor that returns another element, or never calls `super()`. */
        failed = (r < 0 || JS_IsException(made));
        if (!failed && JS_VALUE_GET_PTR(made) != JS_VALUE_GET_PTR(el)) {
            JS_ThrowTypeError(ctx, "a custom element constructor returned an element other than the one being "
                                   "upgraded");
            failed = 1;
        }
        if (failed) { JS_FreeValue(ctx, made); made = JS_UNDEFINED; }
    } else {
        DCHECK(u->stage == CE_UP_SHADOW_REFUSED,
               "HTML §4.13.5 resumed into a stage it does not have");
        JS_FreeValue(ctx, cb_result);
        failed = 1;                    /* step 11.1 threw */
    }
    /* Performed whether or not the construct threw: steps 1 and 2 restore the map, and step 3 pops the
       construction stack. */
    {
        JSValue ctor = JS_GetProperty(ctx, def, g_atom_ctor);

        custom_elements_active_ctor_leave(ctx, ctor);
        JS_FreeValue(ctx, ctor);
    }
    stack = JS_GetProperty(ctx, def, g_atom_stack);
    {
        uint32_t n = ce_array_len(ctx, stack);
        DCHECK(n > 0, "HTML §4.13.5 step 10's regardless-list step 3 found an empty construction stack — step "
                      "6 pushed onto it and only this line pops, so an empty one is an entry some other code "
                      "removed");
        ce_array_set_len(ctx, stack, n - 1);
    }
    JS_FreeValue(ctx, stack);
    if (failed) {
        /* Performed if a step threw. The state stays "failed" or "precustomized", so the element is not tried
           again. The caller reports the exception: the drain by §4.13.6 step 1.3.1, and createElement by DOM
           §4.9 step 4.3, which then also sets the state to "failed". */
        JSValue rq;

        JS_DeleteProperty(ctx, (JSValue)el, g_atom_def, 0);            /* step 1 */
        rq = ce_reaction_queue(ctx, el, 0);                            /* step 2 */
        if (JS_IsObject(rq)) {
            ce_array_set_len(ctx, rq, 0);
            JS_SetProperty(ctx, rq, g_atom_rq_head, JS_NewUint32(ctx, 0));
        }
        JS_FreeValue(ctx, rq);
        *pexc = JS_GetException(ctx);                                  /* step 3 */
        ce_upgrade_done(ctx, u);
        return 0;
    }
    JS_FreeValue(ctx, made);
    /* Step 12. Both callbacks are queued, and run in this drain after the constructor. */
    element_internals_upgrade_form_steps(ctx, el);
    ce_set_state(ctx, el, CE_STATE_CUSTOM);   /* step 13 */
    ce_upgrade_done(ctx, u);
    return 0;
}


/* §4.13.6 invoke custom element reactions, on one element queue. Returns JS_STEP_CALL or JS_STEP_CONSTRUCT
   parked in a reaction, or 0 when the queue is empty. */
int custom_elements_reactions_invoke(JSContext *ctx, CustomElementQueue *q, JSValue cb_result,
                                     JSValue **out_cb, int *out_argc)
{
    /* The member's queue leaves the stack before its reactions run (the `[CEReactions]` processing steps,
       §4.13.6), so an element queued by a reaction goes on whatever queue is current then, or on the backup
       queue. A reaction added to the element being drained still runs in this drain, by step 1.3. */
    custom_elements_reactions_pop();
    if (!g_ready || JS_IsUndefined(q->queue)) { JS_FreeValue(ctx, cb_result); return 0; }
    for (;;) {
        JSValue target;
        int nargs, k, r, type;
        JSValue args[CE_MAX_REACTION_ARGS], ignored;

        /* A report parks inside the `error` event's dispatch. */
        if (q->reporting) {
            r = report_exception_run(ctx, &q->rep, q->exc, cb_result, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;
            q->reporting = 0;
            JS_FreeValue(ctx, q->exc);
            q->exc = JS_UNDEFINED;
        }
        /* Step 1.3.1 removes the reaction before running it. It is then held here across the park, so a nested
           drain that dequeues the same element does not find it again. */
        if (!JS_IsObject(q->cur)) {
            uint32_t n = ce_array_len(ctx, q->queue), head = 0, rn;
            JSValue el, rq, head_v;

            if (q->i >= n) {                              /* step 1 */
                /* Emptied and not only walked past: the backup queue lives as long as the agent, and would keep
                   its elements alive. */
                DCHECK(q->up.stage == CE_UP_IDLE,
                       "the drain finished its element queue while an upgrade was still in flight — §4.13.5 "
                       "completes or reports before the reaction that started it is released");
                DCHECK(q->syn == 0,
                       "the drain finished its element queue standing inside §4.13.6 enqueue step 3.4's "
                       "synthesized callback — the cursor is cleared with the reaction it belongs to, so a "
                       "queue that empties while it is set has released a reaction with a call still to make");
                ce_array_set_len(ctx, q->queue, 0);
                JS_FreeValue(ctx, cb_result);
                JS_FreeValue(ctx, q->queue);
                q->queue = JS_UNDEFINED;
                q->i = 0;
                return 0;
            }
            el = JS_GetPropertyUint32(ctx, q->queue, q->i);   /* step 1.1 */
            rq = ce_reaction_queue(ctx, el, 0);               /* step 1.2 */
            head_v = JS_IsObject(rq) ? JS_GetProperty(ctx, rq, g_atom_rq_head) : JS_UNDEFINED;
            JS_ToUint32(ctx, &head, head_v);
            JS_FreeValue(ctx, head_v);
            rn = JS_IsObject(rq) ? ce_array_len(ctx, rq) : 0;
            if (head >= rn) {                             /* step 1.3: none left */
                if (JS_IsObject(rq)) {
                    ce_array_set_len(ctx, rq, 0);
                    JS_SetProperty(ctx, rq, g_atom_rq_head, JS_NewUint32(ctx, 0));
                }
                JS_FreeValue(ctx, rq);
                JS_FreeValue(ctx, el);
                q->i++;
                continue;
            }
            q->cur = JS_GetPropertyUint32(ctx, rq, head);
            q->cur_el = el;                               /* takes over `el` */
            JS_SetProperty(ctx, rq, g_atom_rq_head, JS_NewUint32(ctx, head + 1));   /* step 1.3.1's removal */
            JS_FreeValue(ctx, rq);
            DCHECK(JS_IsObject(q->cur), "an element's reaction queue holds something that is not a reaction");
        }
        {
            JSValue tv = JS_GetPropertyUint32(ctx, q->cur, 0);
            type = -1;
            JS_ToInt32(ctx, &type, tv);
            JS_FreeValue(ctx, tv);
        }
        target = JS_GetPropertyUint32(ctx, q->cur, 1);
        if (type == CE_REACTION_UPGRADE) {
            /* The definition is the one the reaction was made with. */
            JSValue thrown = JS_UNDEFINED;

            r = custom_elements_upgrade_run(ctx, &q->up, q->cur_el, target, cb_result, out_cb, out_argc,
                                            &thrown);
            JS_FreeValue(ctx, target);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;
            DCHECK(r == 0, "HTML §4.13.5 answered the drain with something that is neither a park nor a "
                           "completion — its throw is reported, so it has no abrupt answer to give");
            /* Step 1.3.1 reports what the upgrade threw, and the report fires an `error` event, so it parks too. */
            if (!JS_IsUndefined(thrown)) {
                q->exc = thrown;
                q->reporting = 1;
            }
        } else if (type == CE_REACTION_MOVE_PAIR) {
            /* Enqueue step 3.4's callback, one reaction that makes two calls with no arguments:
               disconnectedCallback, then connectedCallback, each if there is one. `syn` counts them, and
               step_call_run resets `phase` when it returns a result, so one buffer serves both. If the first
               throws the second is not made, and the one exception is reported. */
            JSValue con = JS_GetPropertyUint32(ctx, q->cur, 2);
            int parked = 0;

            /* Enqueue step 3.3 returned if both were null, so at least one call consumes `cb_result`. */
            DCHECK(JS_IsFunction(ctx, target) || JS_IsFunction(ctx, con),
                   "HTML §4.13.6 enqueue step 3.4's synthesized callback reached the drain with neither a "
                   "disconnectedCallback nor a connectedCallback — step 3.3 returns before building one");
            while (q->syn < 2) {
                JSValueConst callee = q->syn == 0 ? (JSValueConst)target : (JSValueConst)con;

                if (!JS_IsFunction(ctx, callee)) { q->syn++; continue; }   /* null */
                r = step_call_run(ctx, &q->phase, q->cb, 2 + CE_MAX_REACTION_ARGS, callee, q->cur_el, 0, NULL,
                                  cb_result, &ignored, out_cb, out_argc);
                cb_result = JS_UNDEFINED;         /* consumed by the request */
                if (r > 0) { parked = 1; break; }      /* parked in the page's callback */
                q->syn++;
                if (JS_IsException(ignored)) {
                    ignored = JS_UNDEFINED;
                    q->exc = JS_GetException(ctx);
                    q->reporting = 1;
                    q->syn = 2;                        /* 3.4.2 does not run */
                }
                JS_FreeValue(ctx, ignored);
            }
            JS_FreeValue(ctx, con);
            JS_FreeValue(ctx, target);
            if (parked) return JS_STEP_CALL;
        } else {
            DCHECK(type == CE_REACTION_CALLBACK,
                   "an element's reaction queue holds a reaction of a type §4.13.6 does not switch on");
            nargs = (int)ce_array_len(ctx, q->cur) - 2;
            DCHECK(nargs >= 0 && nargs <= CE_MAX_REACTION_ARGS,
                   "a lifecycle callback reaction carries more arguments than any of them takes");
            for (k = 0; k < nargs; k++) args[k] = JS_GetPropertyUint32(ctx, q->cur, (uint32_t)(k + 2));
            /* Step 1.3.1: invoke the callback with the element as `this`, and report what it throws. */
            r = step_call_run(ctx, &q->phase, q->cb, 2 + CE_MAX_REACTION_ARGS, target, q->cur_el, nargs,
                              (JSValueConst *)args, cb_result, &ignored, out_cb, out_argc);
            for (k = 0; k < nargs; k++) JS_FreeValue(ctx, args[k]);
            JS_FreeValue(ctx, target);
            if (r > 0) return JS_STEP_CALL;               /* parked in the page's callback */
            /* The drain goes on with the next reaction. */
            if (JS_IsException(ignored)) {
                ignored = JS_UNDEFINED;
                q->exc = JS_GetException(ctx);
                q->reporting = 1;
            }
            JS_FreeValue(ctx, ignored);                   /* the return value is discarded */
            cb_result = JS_UNDEFINED;
        }
        JS_FreeValue(ctx, q->cur);
        JS_FreeValue(ctx, q->cur_el);
        q->cur = q->cur_el = JS_UNDEFINED;
        /* Cleared here for every arm. */
        q->syn = 0;
    }
}

/* §4.13.6 enqueue an element on the appropriate element queue, step 2.4: the microtask that drains the backup
   element queue, for reactions with no `[CEReactions]` member running (those of the parser's insertions, for
   one). */
/* The stages are the arms of custom_elements_queue_arm. */
#define CE_BACKUP_STAGES(X) \
    X(CEBACKUP_CALLBACK, "HTML §4.13.6 invoke custom element reactions step 1.3.1, callback reaction (invoke " \
                         "the reaction's callback function with \"report\"), one reaction per step") \
    X(CEBACKUP_UPGRADE,  "HTML §4.13.6 invoke custom element reactions step 1.3.1, upgrade reaction — HTML " \
                         "§4.13.5 step 10.3 (constructing the definition's constructor with no arguments)") \
    X(CEBACKUP_REPORT,   "HTML §4.13.6 invoke custom element reactions step 1.3.1 (reporting the exception a " \
                         "reaction threw), which is HTML §8.1.4.6 report an exception")
enum { CE_BACKUP_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CE_BACKUP_STEPS[] = { CE_BACKUP_STAGES(JS_STEP_STAGE_LABEL) NULL };
typedef char ce_backup_stages_match_arms[
    (CEBACKUP_CALLBACK == CE_ARM_CALLBACK && CEBACKUP_UPGRADE == CE_ARM_UPGRADE &&
     CEBACKUP_REPORT == CE_ARM_REPORT) ? 1 : -1];

typedef struct JSCeBackup {
    JSStepHdr          hdr;    /* first: the driver writes through it */
    /* Whether `q` is initialized. A new state is zeroed, and a zeroed JSValue is the integer 0 and not
       JS_UNDEFINED, so the queue cannot tell; nor can the stage, whose first value is 0. */
    uint8_t            started;
    CustomElementQueue q;
} JSCeBackup;

static void js_ce_backup_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSCeBackup *s = st;
    custom_elements_queue_visit(ctx, &s->q, v);
}

static JSValue js_ce_backup_fini(JSContext *ctx, void *st, bool take_result)
{
    (void)ctx;
    (void)st;
    (void)take_result;
    return JS_UNDEFINED;
}

static int js_ce_backup_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSCeBackup *s = st;
    int r;

    DCHECK(s->hdr.stage >= CEBACKUP_CALLBACK && s->hdr.stage <= CEBACKUP_REPORT,
           "the backup element queue's drain resumed into a stage §4.13.6 does not have");
    if (!s->started) {
        /* Every owned field is set before anything can fail, because the teardown frees them all. */
        custom_elements_queue_init(&s->q);
        s->started = 1;
    }
    if (JS_IsUndefined(s->q.queue) && s->q.phase == 0 && !s->q.reporting) {
        /* The flag is unset as the drain begins, where step 2.4.2 unsets it at the end. An element queued
           during the drain still joins it, since the length is read again for each element, and the further
           microtask it queues finds nothing.

           The array is walked and then emptied, never replaced: g_ce_backup is a static that no flow's delta
           captures. */
        s->q.queue = JS_DupValue(ctx, g_ce_backup);
        s->q.i = 0;
        JS_SetProperty(ctx, g_ce_backup, g_atom_backup_flag, JS_FALSE);
    }
    r = custom_elements_reactions_invoke(ctx, &s->q, cb_result, out_cb, out_argc);
    /* Set before returning the park: a parked flow is resumed by its stage. */
    s->hdr.stage = (uint8_t)custom_elements_queue_arm(&s->q);
    return r ? r : JS_STEP_DONE;
}

static const JSTrampStepDef js_ce_backup_def = {
    sizeof(JSCeBackup), js_ce_backup_step, js_ce_backup_fini, 0,
    /* Step 1.3.1 reports what a reaction throws and goes on, so a throw is delivered to the step and does not
       end the drain. */
    .catches_abrupt = 1, .visit = js_ce_backup_visit,
    .algorithm = "HTML §4.13.6 invoke custom element reactions in the backup element queue",
    .steps = CE_BACKUP_STEPS
};

/* An element's custom element definition, or JS_UNDEFINED for null. Owned. */
static JSValue ce_definition_of(JSContext *ctx, JSValueConst wrap)
{
    JSValue v;

    if (!JS_IsObject(wrap)) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &v, wrap, g_atom_def) <= 0) return JS_UNDEFINED;
    return v;
}

JSValue custom_elements_definition_lookup_for_element(JSContext *ctx, JSValueConst el_wrap)
{
    lxb_dom_node_t *n = node_of(el_wrap);
    size_t len = 0;
    const lxb_char_t *tag;

    DCHECK(g_ready, "a custom element definition was looked up before custom_elements_init ran");
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return JS_UNDEFINED;
    /* step 2 */
    if (n->ns != LXB_NS_HTML) return JS_UNDEFINED;
    tag = lxb_dom_element_local_name(lxb_dom_interface_element(n), &len);
    if (!tag || !len) return JS_UNDEFINED;
    return ce_find_for_node(ctx, el_wrap, (const char *)tag, len);
}

bool custom_elements_definition_flag(JSContext *ctx, JSValueConst def, CustomElementDefinitionFlag which)
{
    JSValue v;
    int32_t bits = 0;

    if (!JS_IsObject(def)) return false;
    v = JS_GetProperty(ctx, def, g_atom_flags);
    DCHECK(JS_IsNumber(v), "a custom element definition carries no §4.13.4 step 15 flags word — every "
                           "definition this component commits writes one, so a missing word is a definition "
                           "it did not make");
    JS_ToInt32(ctx, &bits, v);
    JS_FreeValue(ctx, v);
    return (bits & (1 << (int)which)) != 0;
}

JSValue custom_elements_definition_of_element(JSContext *ctx, JSValueConst wrap)
{
    DCHECK(g_ready, "an element's custom element definition was asked for before custom_elements_init ran");
    return ce_definition_of(ctx, wrap);
}

int custom_elements_state_of_element(JSContext *ctx, JSValueConst wrap)
{
    DCHECK(g_ready, "an element's custom element state was asked for before custom_elements_init ran");
    return ce_state_of(ctx, wrap);
}

bool custom_elements_is_form_associated(JSContext *ctx, JSValueConst wrap)
{
    JSValue def = custom_elements_definition_of_element(ctx, wrap);
    bool r = custom_elements_definition_flag(ctx, def, CE_DEF_FORM_ASSOCIATED);

    JS_FreeValue(ctx, def);
    return r;
}

JSValue custom_elements_definition_constructor(JSContext *ctx, JSValueConst def)
{
    DCHECK(JS_IsObject(def), "a custom element definition's constructor was asked for on something that is not "
                             "a definition");
    return JS_GetProperty(ctx, def, g_atom_ctor);
}

/* DOM §4.9 create an element step 4's condition: the definition's name differs from its local name. */
bool custom_elements_definition_is_customized_builtin(JSContext *ctx, JSValueConst def)
{
    JSValue nm;
    size_t len = 0;
    const char *s;
    bool builtin;

    DCHECK(JS_IsObject(def), "DOM §4.9 step 4's customized-built-in question was asked of something that is "
                             "not a custom element definition");
    nm = JS_GetProperty(ctx, def, g_atom_name);
    s = JS_ToCStringLen(ctx, &len, nm);
    DCHECK(s != NULL, "a custom element definition's name is not a string — every definition this component "
                      "commits carries the DOMString §4.13.4 step 15 gives it");
    builtin = s != NULL && !ce_def_local_is(ctx, def, s, len);
    if (s) JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, nm);
    return builtin;
}

/* Whether the element's is value is non-null, which an unknown is on every arm. */
bool custom_elements_element_has_is_value(JSContext *ctx, JSValueConst wrap)
{
    JSValue is = ce_is_value_of(ctx, wrap);
    bool has = !JS_IsUndefined(is);

    DCHECK(g_ready, "an element's is value was asked for before custom_elements_init declared the slot");
    JS_FreeValue(ctx, is);
    return has;
}

/* DOM §4.9 create an element steps 5.1.4.2 to 5.1.4.11: checks the element the page's constructor returned.
   Step 5.1.4.2 is an assert because the page cannot break it: a constructor that returns
   `document.createElement("p")` meets its third case and is refused by step 5.1.4.8. */
int custom_elements_created_check(JSContext *ctx, JSValueConst result,
                                  lxb_dom_document_t *doc, const char *local, size_t len)
{
    lxb_dom_node_t *n = node_of(result);
    lxb_dom_element_t *el;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) {
        JS_ThrowTypeError(ctx, "a custom element constructor returned something that is not an element");
        return -1;
    }
    {                                              /* step 5.1.4.2 */
        JSValue has = ce_definition_of(ctx, result);
        int st = ce_state_of(ctx, result);
        bool ok = (st == CE_STATE_CUSTOM && JS_IsObject(has)) ||
                  st == CE_STATE_PRECUSTOMIZED ||
                  (st != CE_STATE_CUSTOM && st != CE_STATE_PRECUSTOMIZED && !JS_IsObject(has));
        JS_FreeValue(ctx, has);
        DCHECK(ok, "DOM §4.9 step 5.1.4.2's assert failed — an element's custom element state and its custom "
                   "element definition disagree, which only §3.2.3 and §4.13.5 write, so one of them left a "
                   "state it does not have a definition for");
    }
    el = lxb_dom_interface_element(n);
    if (lxb_dom_element_first_attribute(el)) {     /* step 5.1.4.4 */
        JS_ThrowDOMException(ctx, "NotSupportedError",
                             "a custom element constructor added an attribute to the element it was building");
        return -1;
    }
    if (n->first_child) {                          /* step 5.1.4.5 */
        JS_ThrowDOMException(ctx, "NotSupportedError",
                             "a custom element constructor gave the element it was building a child");
        return -1;
    }
    if (n->parent) {                               /* step 5.1.4.6 */
        JS_ThrowDOMException(ctx, "NotSupportedError",
                             "a custom element constructor inserted the element it was building into a tree");
        return -1;
    }
    if (doc && n->owner_document != doc) {         /* step 5.1.4.7 */
        JS_ThrowDOMException(ctx, "NotSupportedError",
                             "a custom element constructor returned an element of another document");
        return -1;
    }
    {                                              /* step 5.1.4.8 */
        size_t got = 0;
        const lxb_char_t *tag = lxb_dom_element_local_name(el, &got);
        if (!tag || got != len || memcmp(tag, local, len) != 0) {
            JS_ThrowDOMException(ctx, "NotSupportedError",
                                 "a custom element constructor returned an element of another local name");
            return -1;
        }
    }
    /* Steps 5.1.4.9 and 5.1.4.10 set what the element already has. Step 5.1.4.11's registry is the one the
       constructor map holds, and with no entry the derived registry is already the document's. */
    {
        JSValue def = ce_definition_of(ctx, result);

        if (JS_IsObject(def)) {
            JSValue ctor = JS_GetProperty(ctx, def, g_atom_ctor);
            JSValue reg = ce_active_registry(ctx, ctor);

            if (JS_IsObject(reg)) ce_node_set_registry(ctx, result, reg);
            JS_FreeValue(ctx, reg);
            JS_FreeValue(ctx, ctor);
        }
        JS_FreeValue(ctx, def);
    }
    return 0;
}

/* HTML §3.2.3 "HTML element constructors": the constructor steps of every interface with [HTMLConstructor]. It is
   a step machine because step 10 reads `prototype` from the page's class, as does the creation of a platform
   object in step 9.1 (Web IDL §3.8 "Platform objects implementing interfaces"); one stage serves both.

   With an empty construction stack (`new Router()`, or createElement) it makes the element. With an element on the
   stack, put there by an upgrade, it returns that one and leaves the already constructed marker in its place. */
#define HC_STAGES(X) \
    X(HC_LOOKUP,    "HTML §3.2.3 steps 1-8 (the registry; NewTarget is not the active function object; the " \
                    "definition whose constructor is NewTarget; autonomous vs customized built-in)") \
    X(HC_PROTOTYPE, "HTML §3.2.3 step 10, and Web IDL §3.8's same read inside step 9.1 " \
                    "(Get(NewTarget, \"prototype\"))") \
    X(HC_FINISH,    "HTML §3.2.3 steps 9.2-9.10 (a fresh element, for an empty construction stack) or steps " \
                    "11-16 (the stack's last entry, its prototype, and the already-constructed marker)")
enum { IDL_STEP_STAGE_BASE(HC_STAGES) HC_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const HC_STEPS[] = { HC_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSValue registry; /* steps 2 to 4 */
    JSValue def;      /* step 5 */
    JSValue proto;    /* step 10 */
    /* Step 6's isValue: the definition's name for a customized built-in, else JS_UNDEFINED for null. */
    JSValue is_value;
} CeHtmlCtorState;

static void ce_html_ctor_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    CeHtmlCtorState *s = st;
    v->val(ctx, &s->registry);
    v->val(ctx, &s->def);
    v->val(ctx, &s->proto);
    v->val(ctx, &s->is_value);
}

/* The interface prototype object of an interface object, whose `prototype` property is neither writable nor
   configurable (Web IDL §3.7.1 "Interface object"). Owned. */
static JSValue ce_interface_proto_of(JSContext *ctx, JSValueConst iface_obj)
{
    JSValue p = JS_GetProperty(ctx, iface_obj, g_atom_prototype);

    DCHECK(JS_IsObject(p), "an HTML element interface object carries no `prototype` — every one of them is "
                           "built through node_install_interface_ctor, whose JS_SetConstructor installs it");
    return p;
}

/* Step 5: the definition in a registry with this constructor, or JS_UNDEFINED. Owned. */
static JSValue ce_definition_by_ctor(JSContext *ctx, JSValueConst registry, JSValueConst ctor)
{
    JSValue list, found = JS_UNDEFINED;
    uint32_t n, i;

    if (!JS_IsObject(registry)) return JS_UNDEFINED;
    list = ce_reg_field(ctx, registry, g_atom_order);

    n = ce_array_len(ctx, list);
    for (i = 0; i < n && !JS_IsObject(found); i++) {
        JSValue def = JS_GetPropertyUint32(ctx, list, i);
        JSValue c = JS_GetProperty(ctx, def, g_atom_ctor);
        if (JS_VALUE_GET_PTR(c) == JS_VALUE_GET_PTR(ctor) && JS_IsObject(c)) found = def;
        else JS_FreeValue(ctx, def);
        JS_FreeValue(ctx, c);
    }
    JS_FreeValue(ctx, list);
    return found;
}

/* The already constructed marker (§4.13.3), which step 15 writes: `true`, since every other entry is an object. */
static bool ce_is_already_constructed(JSValueConst v) { return JS_IsBool(v); }

static int js_ce_html_ctor(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                           JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    CeHtmlCtorState *s = st;
    JSValueConst ntgt = hdr->this_val;   /* NewTarget */
    int r;

    (void)argc; (void)argv;
    if (hdr->stage == HC_LOOKUP) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->registry = s->def = s->proto = s->is_value = JS_UNDEFINED;
        /* Web IDL §3.7.1: a call without `new` is a TypeError. The driver passes an undefined NewTarget for one. */
        if (JS_IsUndefined(ntgt)) {
            JS_ThrowTypeError(ctx, "an HTML element constructor requires 'new'");
            return -1;
        }
        /* Step 1. The active function object is the interface object that was called, which is not always
           HTMLElement. */
        if (JS_VALUE_GET_PTR(ntgt) == JS_VALUE_GET_PTR(hdr->func_obj)) {
            JS_ThrowTypeError(ctx, "Illegal constructor");
            return -1;
        }
        /* Steps 2 to 5. The constructor map comes first, so a class defined only in a scoped registry finds its
           definition. */
        {
            JSValue reg = ce_active_registry(ctx, ntgt);                          /* step 3 */

            if (!JS_IsObject(reg)) {
                JS_FreeValue(ctx, reg);
                reg = ce_document_registry(ctx);                                  /* step 4 */
            }
            s->registry = reg;
        }
        s->def = ce_definition_by_ctor(ctx, s->registry, ntgt);                   /* step 5 */
        if (!JS_IsObject(s->def)) {
            JS_ThrowTypeError(ctx, "this constructor is not a defined custom element constructor");
            return -1;
        }
        /* Steps 6 to 8. Step 7.1 compares with the HTMLElement recorded for this realm, because the page can
           assign to `window.HTMLElement`.

           Step 8.1's list of local names is not built. The active function object's interface is on it exactly
           when it is the element interface of the definition's local name, and an interface has one prototype
           object per realm, so the two are compared by that. */
        {
            JSValue nm = JS_GetProperty(ctx, s->def, g_atom_name);
            size_t nlen = 0;
            const char *nm_s = JS_ToCStringLen(ctx, &nlen, nm);
            bool autonomous;

            if (!nm_s) { JS_FreeValue(ctx, nm); return -1; }
            autonomous = ce_def_local_is(ctx, s->def, nm_s, nlen);   /* step 7 */
            JS_FreeCString(ctx, nm_s);
            if (autonomous) {
                JSValue html_ctor = realm_value_get(ctx, g_html_ctor_slot);
                bool is_html;

                DCHECK(JS_IsObject(html_ctor),
                       "HTML §3.2.3 ran in a realm whose HTMLElement interface object was never recorded — "
                       "step 7.1's \"the active function object is HTMLElement\" is an identity question and "
                       "there is nothing to compare against");
                is_html = JS_VALUE_GET_PTR(hdr->func_obj) == JS_VALUE_GET_PTR(html_ctor);
                JS_FreeValue(ctx, html_ctor);
                JS_FreeValue(ctx, nm);
                if (!is_html) {                                      /* step 7.1 */
                    JS_ThrowTypeError(ctx, "an autonomous custom element's class must extend HTMLElement");
                    return -1;
                }
            } else {
                JSValue lo = JS_GetProperty(ctx, s->def, g_atom_local);
                size_t llen = 0;
                const char *local = JS_ToCStringLen(ctx, &llen, lo);
                JSValue want, mine;
                bool serves;

                JS_FreeValue(ctx, lo);
                if (!local) { JS_FreeValue(ctx, nm); return -1; }
                want = html_element_interface_proto(ctx, local, llen);   /* step 8.1 */
                mine = ce_interface_proto_of(ctx, hdr->func_obj);
                serves = JS_IsObject(want) && JS_VALUE_GET_PTR(want) == JS_VALUE_GET_PTR(mine);
                JS_FreeValue(ctx, want);
                JS_FreeValue(ctx, mine);
                JS_FreeCString(ctx, local);
                if (!serves) {                                       /* step 8.2 */
                    JS_FreeValue(ctx, nm);
                    JS_ThrowTypeError(ctx, "a customized built-in element's class extends an interface that is "
                                           "not the element interface of the local name it customizes");
                    return -1;
                }
                s->is_value = nm;                                    /* step 8.3; takes over `nm` */
            }
        }
        hdr->stage = HC_PROTOTYPE;
    }
    if (hdr->stage == HC_PROTOTYPE) {
        /* step 10 */
        r = step_getprop_run(ctx, hdr, ntgt, g_atom_prototype, cb_result, &s->proto, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return -1;
        hdr->stage = HC_FINISH;
    }
    DCHECK(hdr->stage == HC_FINISH, "HTML §3.2.3 resumed into a stage it does not have");
    JS_FreeValue(ctx, cb_result);
    /* Step 11. The realm is NewTarget's (ECMAScript §7.3.24 "GetFunctionRealm ( func )"), where `ctx` is that
       of the active function object. The interface is looked up there by the definition's local name: steps 7.1
       and 8.2 have established that this name's element interface is the active function object's. */
    if (!JS_IsObject(s->proto)) {
        JSContext *realm = JS_GetFunctionRealm(ctx, ntgt);              /* step 11.1 */
        const char *local;
        JSValue lo, ip;
        size_t llen = 0;

        if (!realm) return -1;          /* a revoked Proxy */
        lo = JS_GetProperty(ctx, s->def, g_atom_local);
        local = JS_ToCStringLen(ctx, &llen, lo);
        JS_FreeValue(ctx, lo);
        if (!local) return -1;
        ip = html_element_interface_proto(realm, local, llen);          /* step 11.2 */
        JS_FreeCString(ctx, local);
        DCHECK(JS_IsObject(ip),
               "HTML 3.2.3 step 11.2 asked NewTarget's realm for the element interface prototype object of the "
               "definition's local name and that realm has none — it was built without the element interfaces, "
               "which no constructor this step can be entered through belongs to");
        JS_FreeValue(ctx, s->proto);
        s->proto = ip;
    }
    {
        JSValue stack = JS_GetProperty(ctx, s->def, g_atom_stack);
        uint32_t n = ce_array_len(ctx, stack);
        JSValue el;

        DCHECK(JS_IsObject(stack), "a custom element definition carries no §4.13.3 construction stack");
        if (n == 0) {
            /* Step 9. The node document is that of the current global object. */
            JSValue lo = JS_GetProperty(ctx, s->def, g_atom_local);
            size_t len = 0;
            const char *local = JS_ToCStringLen(ctx, &len, lo);

            JS_FreeValue(ctx, lo);
            JS_FreeValue(ctx, stack);
            if (!local) return -1;
            el = document_create_element_internal(ctx, local, len);
            JS_FreeCString(ctx, local);
            if (JS_IsException(el)) return -1;
            JS_SetPrototype(ctx, el, s->proto);
            /* step 9.6 */
            ce_node_set_registry(ctx, el, s->registry);
            /* steps 9.7 and 9.8 */
            ce_set_state(ctx, el, CE_STATE_CUSTOM);
            JS_DefinePropertyValue(ctx, el, g_atom_def, JS_DupValue(ctx, s->def), CE_SLOT_FLAGS);
            /* step 9.9 */
            if (JS_IsString(s->is_value))
                JS_DefinePropertyValue(ctx, el, g_atom_is, JS_DupValue(ctx, s->is_value), CE_SLOT_FLAGS);
            *presult = el;
            return 0;
        }
        /* Steps 12 to 16. */
        el = JS_GetPropertyUint32(ctx, stack, n - 1);
        if (ce_is_already_constructed(el)) {          /* step 13 */
            JS_FreeValue(ctx, el);
            JS_FreeValue(ctx, stack);
            JS_ThrowTypeError(ctx, "this custom element constructor already ran for the element being upgraded");
            return -1;
        }
        JS_SetPrototype(ctx, el, s->proto);                            /* step 14 */
        JS_DefinePropertyValueUint32(ctx, stack, n - 1, JS_TRUE, JS_PROP_C_W_E);              /* step 15 */
        JS_FreeValue(ctx, stack);
        *presult = el;
        return 0;
    }
}

static const IdlStepDecl CE_HTML_CTOR_STEP = {
    js_ce_html_ctor, sizeof(CeHtmlCtorState), ce_html_ctor_visit, NULL,
    "HTML §3.2.3 the HTMLElement constructor", HC_STEPS
};
static int g_id_html_ctor = -1;

JSValue custom_elements_html_constructor(JSContext *ctx)
{
    JSValue ctor;

    DCHECK(g_ready, "HTMLElement's interface object was minted before custom_elements_init declared §3.2.3");
    ctor = idl_step_constructor_overridden(ctx, "HTMLElement", g_id_html_ctor);
    CHECK(!JS_IsException(ctor), "the HTMLElement interface object could not be allocated");
    /* For step 7.1, which names HTMLElement and no other interface. */
    realm_value_set(ctx, g_html_ctor_slot, JS_DupValue(ctx, ctor));
    return ctor;
}

JSValue custom_elements_element_constructor(JSContext *ctx, const char *iface)
{
    JSValue ctor;

    DCHECK(g_ready, "an HTML element interface object was minted before custom_elements_init declared §3.2.3");
    DCHECK(strcmp(iface, "HTMLElement") != 0,
           "HTMLElement was minted through the shared entry point — it must go through "
           "custom_elements_html_constructor, which is what records §3.2.3 step 7.1's identity for this realm");
    /* HTML §3.2.2 "Elements in the DOM" gives HTMLUnknownElement no [HTMLConstructor], so its interface object
       throws when it is constructed. */
    DCHECK(strcmp(iface, "HTMLUnknownElement") != 0,
           "HTMLUnknownElement was minted as a CONSTRUCTING interface object — the HTML Standard declares it "
           "with intentionally no [HTMLConstructor], so its interface object must be the one node.c installs "
           "with the shared Illegal-constructor throw and never one of §3.2.3's");
    ctor = idl_step_constructor_overridden(ctx, iface, g_id_html_ctor);
    CHECK(!JS_IsException(ctor), "an HTML element interface object could not be allocated");
    return ctor;
}

/* §4.13.6 enqueue a custom element callback reaction, step 5.2: whether the definition observes this local name. */
static bool ce_observes(JSContext *ctx, JSValueConst def, const char *local)
{
    JSValue observed = JS_GetProperty(ctx, def, g_atom_observed);
    uint32_t n = 0, i;
    bool watched = false;

    if (JS_IsObject(observed)) {
        JSValue lv = JS_GetPropertyStr(ctx, observed, "length");
        JS_ToUint32(ctx, &n, lv);
        JS_FreeValue(ctx, lv);
        for (i = 0; i < n && !watched; i++) {
            JSValue e = JS_GetPropertyUint32(ctx, observed, i);
            const char *s = JS_ToCString(ctx, e);
            if (s && strcmp(s, local) == 0) watched = true;
            if (s) JS_FreeCString(ctx, s);
            JS_FreeValue(ctx, e);
        }
    }
    JS_FreeValue(ctx, observed);
    return watched;
}

static void ce_enqueue_args(JSContext *ctx, JSValueConst wrap, JSValueConst def, int callback,
                            int argc, JSValueConst *args)
{
    JSValue fn, cbs, reaction, rq;

    DCHECK(argc <= CE_MAX_REACTION_ARGS,
           "a lifecycle callback was enqueued with more arguments than any of them takes");
    DCHECK(callback >= 0 && callback < CE_CB_COUNT,
           "a reaction was enqueued for a callback §4.13.4 step 14's map does not name");
    if (!JS_IsObject(def)) return;   /* an element with no definition has no callbacks */
    if (!JS_IsObject(wrap)) return;
    cbs = JS_GetProperty(ctx, def, g_atom_callbacks);
    DCHECK(JS_IsObject(cbs), "a custom element definition carries no step 14.4 callback map — every definition "
                             "this component commits builds one, so a missing map is a definition it did not "
                             "make");
    fn = JS_GetPropertyUint32(ctx, cbs, (uint32_t)callback);                             /* step 2 */
    /* Step 3: without a connectedMoveCallback, a move calls disconnectedCallback and then connectedCallback. */
    if (callback == CE_CB_CONNECTED_MOVE && !JS_IsFunction(ctx, fn)) {
        JSValue dis = JS_GetPropertyUint32(ctx, cbs, (uint32_t)CE_CB_DISCONNECTED);      /* step 3.1 */
        JSValue con = JS_GetPropertyUint32(ctx, cbs, (uint32_t)CE_CB_CONNECTED);         /* step 3.2 */

        JS_FreeValue(ctx, fn);
        JS_FreeValue(ctx, cbs);
        if (!JS_IsFunction(ctx, dis) && !JS_IsFunction(ctx, con)) {                      /* step 3.3 */
            JS_FreeValue(ctx, dis);
            JS_FreeValue(ctx, con);
            return;
        }
        /* Step 3.4's two calls are one reaction, which holds both functions (CE_REACTION_MOVE_PAIR in
           custom_elements.h). */
        DCHECK(argc == 0, "a connectedMoveCallback reaction was enqueued with arguments — §4.13.6's one "
                          "caller enqueues it with « », and step 3.4's synthesized body calls each of its "
                          "two callbacks with no arguments");
        reaction = JS_NewArray(ctx);
        CHECK(!JS_IsException(reaction), "a custom element callback reaction could not be allocated");
        JS_DefinePropertyValueUint32(ctx, reaction, 0, JS_NewInt32(ctx, CE_REACTION_MOVE_PAIR), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, reaction, 1, dis,
                                     JS_PROP_C_W_E);                                     /* step 3.4.1 */
        JS_DefinePropertyValueUint32(ctx, reaction, 2, con,
                                     JS_PROP_C_W_E);                                     /* step 3.4.2 */
        rq = ce_reaction_queue(ctx, wrap, 1);                                            /* step 6 */
        ce_array_push(ctx, rq, reaction);
        JS_FreeValue(ctx, rq);
        ce_enqueue_element(ctx, wrap);                                                   /* step 7 */
        return;
    }
    JS_FreeValue(ctx, cbs);
    if (!JS_IsFunction(ctx, fn)) { JS_FreeValue(ctx, fn); return; }   /* step 4 */
    if (callback == CE_CB_ATTR_CHANGED) {                             /* step 5 */
        const char *nm;
        bool watched;

        DCHECK(argc == 4, "an attributeChangedCallback reaction was enqueued without §4.13.3's four arguments");
        nm = JS_ToCString(ctx, args[0]);
        watched = nm != NULL && ce_observes(ctx, def, nm);
        if (nm) JS_FreeCString(ctx, nm);
        if (!watched) { JS_FreeValue(ctx, fn); return; }
    }
    custom_elements_enqueue_steps(ctx, wrap, fn, argc, args);   /* steps 6 and 7 */
    JS_FreeValue(ctx, fn);
}

void custom_elements_enqueue_steps(JSContext *ctx, JSValueConst wrap, JSValueConst fn, int argc, JSValueConst *args)
{
    JSValue reaction = JS_NewArray(ctx), rq;
    int i;

    DCHECK(argc >= 0 && argc <= CE_MAX_REACTION_ARGS && JS_IsFunction(ctx, fn),
           "a reaction was queued with more arguments than a call takes, or no function");
    CHECK(!JS_IsException(reaction), "a custom element callback reaction could not be allocated");
    JS_DefinePropertyValueUint32(ctx, reaction, 0, JS_NewInt32(ctx, CE_REACTION_CALLBACK), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, reaction, 1, JS_DupValue(ctx, fn), JS_PROP_C_W_E);
    for (i = 0; i < argc; i++)
        JS_DefinePropertyValueUint32(ctx, reaction, (uint32_t)(i + 2), JS_DupValue(ctx, args[i]), JS_PROP_C_W_E);
    rq = ce_reaction_queue(ctx, wrap, 1);
    ce_array_push(ctx, rq, reaction);
    JS_FreeValue(ctx, rq);
    ce_enqueue_element(ctx, wrap);
}

static void ce_enqueue(JSContext *ctx, JSValueConst wrap, JSValueConst def, int callback)
{
    ce_enqueue_args(ctx, wrap, def, callback, 0, NULL);
}

void custom_elements_enqueue_form_callback(JSContext *ctx, JSValueConst wrap, int which,
                                           int argc, JSValueConst *args)
{
    JSValue def;

    DCHECK(g_ready, "a form lifecycle reaction was enqueued before custom_elements_init ran");
    DCHECK(which >= 0 && which <= CE_FORM_CB_STATE_RESTORE,
           "a form lifecycle reaction was enqueued for a callback §4.13.4 step 14.13 does not name");
    /* `which` counts from the first form callback, in the order of §4.13.4 step 14.13. */
    def = ce_definition_of(ctx, wrap);
    ce_enqueue_args(ctx, wrap, def, CE_CB_LIFECYCLE_COUNT + which, argc, args);
    JS_FreeValue(ctx, def);
}

/* §4.13.6 enqueue a custom element upgrade reaction. The element does not change until the upgrade runs. */
static void ce_enqueue_upgrade(JSContext *ctx, JSValueConst wrap, JSValueConst def)
{
    JSValue reaction, rq;

    DCHECK(JS_IsObject(def), "an upgrade reaction was enqueued with no definition to upgrade with");
    if (!JS_IsObject(wrap)) return;
    reaction = JS_NewArray(ctx);
    CHECK(!JS_IsException(reaction), "a custom element upgrade reaction could not be allocated");
    JS_DefinePropertyValueUint32(ctx, reaction, 0, JS_NewInt32(ctx, CE_REACTION_UPGRADE), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, reaction, 1, JS_DupValue(ctx, def), JS_PROP_C_W_E);
    rq = ce_reaction_queue(ctx, wrap, 1);
    ce_array_push(ctx, rq, reaction);
    JS_FreeValue(ctx, rq);
    ce_enqueue_element(ctx, wrap);
}

/* §4.13.5 try to upgrade an element. Its state is not asked here but by the upgrade, because a constructor that
   runs before then can change it. */
static void ce_try_upgrade(JSContext *ctx, lxb_dom_element_t *el, JSValueConst wrap)
{
    size_t len = 0;
    const lxb_char_t *tag = lxb_dom_element_local_name(el, &len);
    JSValue def;

    if (!tag || !len) return;
    def = ce_find_for_node(ctx, wrap, (const char *)tag, len);
    if (JS_IsObject(def)) ce_enqueue_upgrade(ctx, wrap, def);
    JS_FreeValue(ctx, def);
}

/* DOM §4.5 "Interface Document": a global custom element registry is one that is non-null and not scoped, and a
   registry's effective global registry is itself if it is global, else null. Both take JS_NULL. */
static bool ce_registry_is_global(JSContext *ctx, JSValueConst reg)
{
    return JS_IsObject(reg) && !ce_reg_flag(ctx, reg, g_atom_scoped);
}

/* Consumes `reg`. Owned. */
static JSValue ce_registry_effective_global(JSContext *ctx, JSValue reg)
{
    if (ce_registry_is_global(ctx, reg)) return reg;
    JS_FreeValue(ctx, reg);
    return JS_NULL;
}

bool custom_elements_registry_is_global(JSContext *ctx, JSValueConst reg)
{
    DCHECK(JS_IsNull(reg) || custom_elements_is_registry(reg),
           "DOM §4.5's `is a global custom element registry` was asked of a value that is neither null nor a "
           "CustomElementRegistry — the definition is stated over exactly those two, so the caller is holding "
           "something no registry field of a node, a document or a shadow root can contain");
    return ce_registry_is_global(ctx, reg);
}

void custom_elements_node_adopted(JSContext *ctx, lxb_dom_node_t *n, lxb_dom_document_t *document,
                                  lxb_dom_document_t *old_document)
{
    JSValue wrap, reg;

    DCHECK(g_ready, "DOM §4.5 adopt reached the custom element registry arm before custom_elements_init ran");
    DCHECK(n != NULL && document != NULL && old_document != NULL && document != old_document,
           "DOM §4.5 adopt's step 3 arm ran for a node whose document did not change — step 3's own condition "
           "is `document is not oldDocument`, and running the arm anyway rewrites a registry the algorithm "
           "never reaches");
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT && !shadow_root_is(n)) return;

    wrap = node_wrap(ctx, n);
    if (!JS_IsObject(wrap)) { JS_FreeValue(ctx, wrap); return; }
    reg = ce_registry_of_node(ctx, wrap);

    if (shadow_root_is(n)) {
        /* Step 3.2. A scoped registry is kept. */
        if ((JS_IsNull(reg) && !shadow_root_keep_registry_null(ctx, wrap))
            || (!JS_IsNull(reg) && ce_registry_is_global(ctx, reg))) {
            JSValue want = ce_registry_effective_global(ctx, ce_registry_of_document(ctx, document));

            ce_node_set_registry(ctx, wrap, want);
            JS_FreeValue(ctx, want);
        }
    } else {
        /* Step 3.3.2. A scoped registry is kept. An element inside a scoped tree whose own registry is null
           takes the effective global registry of its parent's, which is null. The walk is in tree order, so the
           parent has been done. */
        if (JS_IsNull(reg) || !ce_reg_flag(ctx, reg, g_atom_scoped)) {
            JSValue registry, want;

            if (JS_IsObject(reg) || n->parent == NULL ||
                (node_is_document_fragment(n->parent) && !shadow_root_is(n->parent))) {
                registry = ce_registry_of_document(ctx, document);
            } else {
                JSValue pw = node_wrap(ctx, n->parent);
                registry = ce_registry_of_node(ctx, pw);
                JS_FreeValue(ctx, pw);
            }
            want = ce_registry_effective_global(ctx, registry);
            ce_node_set_registry(ctx, wrap, want);
            JS_FreeValue(ctx, want);
        }
        /* Step 3.3.3. */
        if (ce_state_of(ctx, wrap) == CE_STATE_CUSTOM) {
            JSValue def = ce_definition_of(ctx, wrap);
            JSValue args[2];

            args[0] = node_wrap(ctx, lxb_dom_interface_node(old_document));
            args[1] = node_wrap(ctx, lxb_dom_interface_node(document));
            ce_enqueue_args(ctx, wrap, def, CE_CB_ADOPTED, 2, (JSValueConst *)args);
            JS_FreeValue(ctx, args[1]);
            JS_FreeValue(ctx, args[0]);
            JS_FreeValue(ctx, def);
        }
    }
    JS_FreeValue(ctx, reg);
    JS_FreeValue(ctx, wrap);
}

/* Whether a lookup could find a definition for this element: its local name is a valid custom element name, or
   it has an is value. Every insertion and removal asks, so no wrapper is made. An is value is stored on the
   wrapper, so an element without one has none. */
static bool ce_upgradable_name(JSContext *ctx, lxb_dom_element_t *el)
{
    size_t len = 0;
    const lxb_char_t *tag = lxb_dom_element_local_name(el, &len);
    JSValueConst wrap;
    JSValue is;
    bool customized;

    if (tag == NULL || len == 0) return false;
    if (custom_elements_name_is_valid((const char *)tag, len)) return true;
    wrap = node_wrap_peek(lxb_dom_interface_node(el));
    if (!JS_IsObject(wrap)) return false;
    is = ce_is_value_of(ctx, wrap);
    /* An unknown is value counts: it is non-null on every arm. */
    customized = !JS_IsUndefined(is);
    JS_FreeValue(ctx, is);
    return customized;
}

void custom_elements_disconnected(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue wrap, def;

    if (!g_ready || !ce_upgradable_name(ctx, el)) return;
    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    /* Only an element whose upgrade succeeded is custom. */
    if (ce_state_of(ctx, wrap) == CE_STATE_CUSTOM) {
        def = ce_definition_of(ctx, wrap);
        ce_enqueue(ctx, wrap, def, CE_CB_DISCONNECTED);
        JS_FreeValue(ctx, def);
        /* §4.10.18.3 "Association of controls and forms": the removing steps reset the form owner. */
        element_internals_reset_form_owner(ctx, wrap, ELEMENT_INTERNALS_ATTR_UNCHANGED, 0);
    }
    JS_FreeValue(ctx, wrap);
}

void custom_elements_moved(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue wrap, def;

    if (!g_ready || !ce_upgradable_name(ctx, el)) return;
    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    /* DOM §4.2.3 "Mutation algorithms", move step 25.1. The caller has checked that the new parent is connected. */
    if (ce_state_of(ctx, wrap) != CE_STATE_CUSTOM) { JS_FreeValue(ctx, wrap); return; }
    def = ce_definition_of(ctx, wrap);
    ce_enqueue(ctx, wrap, def, CE_CB_CONNECTED_MOVE);
    JS_FreeValue(ctx, def);
    JS_FreeValue(ctx, wrap);
}

void custom_elements_element_connected(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue wrap;

    if (!g_ready || !ce_upgradable_name(ctx, el)) return;
    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    if (!JS_IsObject(wrap)) { JS_FreeValue(ctx, wrap); return; }
    /* DOM §4.2.3 insert step 7.7.3: a scoped registry records each document its elements are connected in, and
       define upgrades those documents' elements.

       Named residual. Not covered: that step's condition that the registry is non-null. Next diff builds: a
       return here for a null one. Absence shows as: a custom element moved into a createHTMLDocument document
       getting a connectedCallback. */
    {
        JSValue reg = ce_registry_of_node(ctx, wrap);

        if (JS_IsObject(reg) && ce_reg_flag(ctx, reg, g_atom_scoped))
            ce_scoped_docs_append(ctx, reg, lxb_dom_interface_node(el));
        JS_FreeValue(ctx, reg);
    }
    /* An element that is custom gets its connectedCallback. Any other is tried for an upgrade, which queues the
       callback itself (§4.13.5 step 5). */
    if (ce_state_of(ctx, wrap) == CE_STATE_CUSTOM) {
        JSValue def = ce_definition_of(ctx, wrap);
        ce_enqueue(ctx, wrap, def, CE_CB_CONNECTED);
        JS_FreeValue(ctx, def);
        /* §4.10.18.3: the insertion steps reset the form owner. For an element being upgraded, §4.13.5 step 12
           does it. */
        element_internals_reset_form_owner(ctx, wrap, ELEMENT_INTERNALS_ATTR_UNCHANGED, 0);
    } else {
        ce_try_upgrade(ctx, el, wrap);
    }
    JS_FreeValue(ctx, wrap);
}

/* §4.13.4 upgrade particular elements within a document: queues an upgrade for each element of the document,
   shadow trees included, that has this local name and this registry. `is_name` is the definition's name when it
   differs from the local name, and then only elements with that is value are included. It is NULL for an
   autonomous custom element.

   Named residual. Not covered: the algorithm's condition that the element's namespace is the HTML namespace.
   Next diff builds: that test beside the local name's. Absence shows as: an SVG element whose local name is the
   one defined being upgraded by define. */
static void ce_upgrade_particular(JSContext *ctx, JSValueConst registry, lxb_dom_node_t *root,
                                  const char *name, size_t nlen, const char *is_name, size_t ilen,
                                  JSValueConst def)
{
    lxb_dom_node_t *n;
    size_t len = 0;

    if (!root) return;
    for (n = root; n; n = shadow_root_next_in_shadow_including(ctx, n, root)) {
        const lxb_char_t *tag;
        JSValue wrap, reg;
        bool mine;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        tag = lxb_dom_element_local_name(lxb_dom_interface_element(n), &len);
        if (!tag || len != nlen || memcmp(tag, name, len) != 0) continue;
        wrap = node_wrap(ctx, n);
        reg = ce_registry_of_node(ctx, wrap);
        mine = JS_VALUE_GET_PTR(reg) == JS_VALUE_GET_PTR(registry) && JS_IsObject(reg);
        JS_FreeValue(ctx, reg);
        if (mine && is_name) {                       /* a customized built-in's is value */
            JSValue is = ce_is_value_of(ctx, wrap);
            size_t got = 0;
            /* Named residual. Not covered: an is value that is unknown, which may equal the name or not, and
               this takes it as not equal. Next diff builds: that question asked in a stage of js_ce_define,
               under the constraint key that §4.13.3 step 4's question (ce_find_for_node) uses, because both ask
               whether one element's is value is one definition's name. Absence shows as:
               `createElement("button", {is: <unknown>})` staying in state "undefined" after a matching define. */
            const char *iv = JS_IsString(is) ? JS_ToCStringLen(ctx, &got, is) : NULL;

            mine = iv != NULL && got == ilen && memcmp(iv, is_name, ilen) == 0;
            if (iv) JS_FreeCString(ctx, iv);
            JS_FreeValue(ctx, is);
        }
        if (mine) ce_enqueue_upgrade(ctx, wrap, def);
        JS_FreeValue(ctx, wrap);
    }
}

/* §4.13.4 define steps 17 and 18. A scoped registry cannot define a customized built-in (step 7.1), so its arm
   has no is value to compare. */
static void ce_upgrade_candidates(JSContext *ctx, JSValueConst registry, const char *name, size_t nlen,
                                  const char *local, size_t llen, JSValueConst def)
{
    bool customized = llen != nlen || memcmp(local, name, nlen) != 0;

    if (ce_reg_flag(ctx, registry, g_atom_scoped)) {
        JSValue docs = ce_reg_field(ctx, registry, g_atom_docs);
        uint32_t n = ce_array_len(ctx, docs), i;

        DCHECK(!customized, "a SCOPED CustomElementRegistry committed a definition whose local name differs "
                            "from its name — HTML §4.13.4 step 7.1 throws a NotSupportedError for `extends` on "
                            "a scoped registry, so ce_define_checks let one through");
        for (i = 0; i < n; i++) {
            JSValue d = JS_GetPropertyUint32(ctx, docs, i);
            ce_upgrade_particular(ctx, registry, node_of(d), local, llen, NULL, 0, def);
            JS_FreeValue(ctx, d);
        }
        JS_FreeValue(ctx, docs);
        return;
    }
    ce_upgrade_particular(ctx, registry, document_root_node(ctx), local, llen,
                          customized ? name : NULL, customized ? nlen : 0, def);
}

/* DOM §4.9, handle attribute changes: the attributeChangedCallback reaction. §4.13.6's enqueue keeps only an
   observed local name. `old` and `val` are NULL for an attribute that was absent or is being removed.

   Named residual. Not covered: DOM's condition that the element's state is "custom"; the test here is that it
   has a definition, which it already has while an upgrade runs its constructor. Next diff builds: that test,
   with ce_state_of. Absence shows as: `setAttribute` on an observed attribute in the constructor of an element
   being upgraded calling attributeChangedCallback once more than a browser does. */
void custom_elements_attribute_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                                       const char *old, size_t old_len, const char *val, size_t val_len)
{
    JSValue wrap, def, args[4];
    uint32_t i;

    if (!g_ready) return;
    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    def = ce_definition_of(ctx, wrap);
    if (!JS_IsObject(def)) { JS_FreeValue(ctx, def); JS_FreeValue(ctx, wrap); return; }
    /* « localName, oldValue, value, namespace ». */
    args[0] = JS_NewString(ctx, local);
    args[1] = old ? JS_NewStringLen(ctx, old, old_len) : JS_NULL;
    args[2] = val ? JS_NewStringLen(ctx, val, val_len) : JS_NULL;
    args[3] = ns ? JS_NewString(ctx, ns) : JS_NULL;
    ce_enqueue_args(ctx, wrap, def, CE_CB_ATTR_CHANGED, 4, (JSValueConst *)args);
    for (i = 0; i < 4; i++) JS_FreeValue(ctx, args[i]);
    /* §4.10.18.3 "Association of controls and forms": a change of a listed element's `form` attribute resets
       its form owner. The new value is passed because it is the operation's input. */
    if (!ns && strcmp(local, "form") == 0)
        element_internals_reset_form_owner(ctx, wrap, val, val_len);
    JS_FreeValue(ctx, def);
    JS_FreeValue(ctx, wrap);
}

/* §4.13.4 whenDefined(name). It runs no page code: settling a promise queues a job. */
static JSValue js_ce_when_defined(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const char *nm;
    size_t nlen;
    JSValue map, entry, promise, resolving[2], def;
    JSValueConst reg = this_val;
    CeNameVerdict verdict;
    JSAtom a;

    (void)magic; (void)argc;
    if (!ce_registry_this(ctx, this_val)) return JS_EXCEPTION;
    nm = JS_ToCStringLen(ctx, &nlen, argv[0]);
    if (!nm) return JS_EXCEPTION;
    if ((verdict = custom_elements_name_verdict(nm, nlen)) != CE_NAME_OK) {  /* step 1: a rejected promise */
        JSValue exc;

        JS_FreeCString(ctx, nm);
        promise = JS_NewPromiseCapability(ctx, resolving);
        if (JS_IsException(promise)) return promise;
        JS_ThrowDOMException(ctx, "SyntaxError", "%s", custom_elements_name_why(verdict));
        exc = JS_GetException(ctx);
        if (JS_CallAsFlow(ctx, resolving[1], exc) < 0) JS_FreeValue(ctx, JS_GetException(ctx));
        JS_FreeValue(ctx, exc);
        JS_FreeValue(ctx, resolving[0]);
        JS_FreeValue(ctx, resolving[1]);
        return promise;
    }
    def = ce_find_by_name(ctx, reg, nm, nlen);        /* step 2 */
    if (JS_IsObject(def)) {
        JSValue ctor = JS_GetProperty(ctx, def, g_atom_ctor);

        JS_FreeValue(ctx, def);
        JS_FreeCString(ctx, nm);
        promise = JS_NewPromiseCapability(ctx, resolving);
        if (JS_IsException(promise)) { JS_FreeValue(ctx, ctor); return promise; }
        if (JS_CallAsFlow(ctx, resolving[0], ctor) < 0) JS_FreeValue(ctx, JS_GetException(ctx));
        JS_FreeValue(ctx, ctor);
        JS_FreeValue(ctx, resolving[0]);
        JS_FreeValue(ctx, resolving[1]);
        return promise;
    }
    JS_FreeValue(ctx, def);
    a = JS_NewAtomLen(ctx, nm, nlen);
    CHECK(a != JS_ATOM_NULL, "custom elements: a whenDefined name could not be interned");
    JS_FreeCString(ctx, nm);
    map = ce_reg_field(ctx, reg, g_atom_whendef);
    entry = JS_GetProperty(ctx, map, a);
    if (!JS_IsObject(entry)) {                   /* step 3 */
        JS_FreeValue(ctx, entry);
        promise = JS_NewPromiseCapability(ctx, resolving);
        if (JS_IsException(promise)) { JS_FreeValue(ctx, map); JS_FreeAtom(ctx, a); return promise; }
        entry = JS_NewArray(ctx);
        CHECK(!JS_IsException(entry), "custom elements: a when-defined map entry could not be allocated");
        JS_DefinePropertyValueUint32(ctx, entry, 0, promise,
                                     JS_PROP_C_W_E);          /* the promise and its resolving functions */
        JS_DefinePropertyValueUint32(ctx, entry, 1, resolving[0], JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, entry, 2, resolving[1], JS_PROP_C_W_E);
        JS_SetProperty(ctx, map, a, JS_DupValue(ctx, entry));
    }
    JS_FreeValue(ctx, map);
    JS_FreeAtom(ctx, a);
    promise = JS_GetPropertyUint32(ctx, entry, 0);             /* step 4 */
    JS_FreeValue(ctx, entry);
    return promise;
}

/* §4.13.4 define step 19. It follows the upgrade reactions of steps 17 and 18, so a page that awaits
   whenDefined finds the constructors already run. */
static void ce_when_defined_resolve(JSContext *ctx, JSValueConst registry, const char *name, size_t nlen,
                                    JSValueConst ctor)
{
    JSAtom a = JS_NewAtomLen(ctx, name, nlen);
    JSValue map, entry;

    CHECK(a != JS_ATOM_NULL, "custom elements: a name could not be interned");
    map = ce_reg_field(ctx, registry, g_atom_whendef);
    entry = JS_GetProperty(ctx, map, a);
    if (JS_IsObject(entry)) {
        JSValue resolve = JS_GetPropertyUint32(ctx, entry, 1);

        JS_DeleteProperty(ctx, map, a, 0);
        if (JS_CallAsFlow(ctx, resolve, ctor) < 0) JS_FreeValue(ctx, JS_GetException(ctx));
        JS_FreeValue(ctx, resolve);
    }
    JS_FreeValue(ctx, entry);
    JS_FreeValue(ctx, map);
    JS_FreeAtom(ctx, a);
}

/* define(name, constructor, options). The declaration converts the arguments, left to right: `constructor` is a
   callback function type, so a value that is not callable throws before the getters of `options` run. */
static const IdlArgType CE_DEFINE_ARGS[3] = { IDL_DOMSTRING, IDL_CALLBACK, IDL_DICT };
static const IdlDictMember CE_DEFINE_OPTS[] = { { "extends", IDL_DOMSTRING } };   /* ElementDefinitionOptions */

/* The stages of define. Each read of the page's class is a stage, since a getter or a Proxy makes it page code,
   and steps 1 to 9 come before all of them, so a call they refuse runs no getter. */
#define CE_DEFINE_STAGES(X) \
    X(CE_CHECKS,    "HTML §4.13.4 steps 1-9 (IsConstructor; a valid custom element name; the name and the " \
                    "constructor are not already defined; `extends`; raising `element definition is running`)") \
    X(CE_PROTOTYPE, "HTML §4.13.4 steps 14.1-14.2 (Get(constructor, \"prototype\"); it must be an Object)") \
    X(CE_CALLBACKS, "HTML §4.13.4 step 14.4 (Get(prototype, callbackName) for each key of lifecycleCallbacks, " \
                    "in the map's order, converting each to the Function callback type), one key per step") \
    X(CE_OBSERVED,  "HTML §4.13.4 step 14.5.1 (Get(constructor, \"observedAttributes\"), reached only when " \
                    "step 14.4 collected an attributeChangedCallback)") \
    X(CE_SEQUENCE,  "HTML §4.13.4 step 14.5.2 (converting it to a sequence<DOMString>), one entry per step") \
    X(CE_DISABLED,  "HTML §4.13.4 step 14.7 (Get(constructor, \"disabledFeatures\"))") \
    X(CE_DISABLED_SEQ, "HTML §4.13.4 step 14.8 (converting it to a sequence<DOMString>), one entry per step") \
    X(CE_FORM_FLAG, "HTML §4.13.4 step 14.11 (Get(constructor, \"formAssociated\"); step 14.12's ToBoolean " \
                    "runs no code, and steps 14.9-14.10 read the sequence step 14.8 built)") \
    X(CE_FORM_CB,   "HTML §4.13.4 step 14.13 (Get(prototype, callbackName) for each of « " \
                    "formAssociatedCallback, formResetCallback, formDisabledCallback, formStateRestoreCallback " \
                    "», reached only when step 14.12 answered true), one key per step") \
    X(CE_COMMIT,    "HTML §4.13.4 steps 15-19 (the definition, the definition set, the upgrade reaction for " \
                    "each candidate, and the when-defined promise)")
enum { IDL_STEP_STAGE_BASE(CE_DEFINE_STAGES) CE_DEFINE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CE_DEFINE_STEPS[] = { CE_DEFINE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint32_t i, n;      /* the callback key, then the sequence entry, that the step is at */
    JSValue  proto;     /* step 14.1's prototype (owned) */
    JSValue  callbacks; /* steps 14.4 and 14.13's map, by CE_CB_* (owned) */
    JSValue  raw;       /* what the observedAttributes or disabledFeatures read answered (owned) */
    JSValue  names;     /* step 14.5.2's observedAttributes (owned) */
    JSValue  features;  /* step 14.8's disabledFeatures (owned) */
    /* The receiver (owned): steps 3 to 19 act on this registry. */
    JSValue  registry;
    /* Step 5's localName, or step 7.4's (owned). */
    JSValue  local;
    uint32_t flags;     /* step 15's booleans, as CE_DEF_* bits */
    /* Whether this call has set its registry's `element definition is running` and step 14 has not unset it. */
    uint8_t  running;
} CeDefineState;

static void ce_define_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    CeDefineState *s = st;
    v->val(ctx, &s->proto);
    v->val(ctx, &s->callbacks);
    v->val(ctx, &s->raw);
    v->val(ctx, &s->names);
    v->val(ctx, &s->features);
    v->val(ctx, &s->registry);
    v->val(ctx, &s->local);
}

/* §4.13.4 step 14, performed whether or not it threw: unset `element definition is running`. A flow torn down
   inside step 14 takes the flag with its delta. */
static void ce_define_lower(JSContext *ctx, CeDefineState *s)
{
    DCHECK(s->running && ce_reg_flag(ctx, s->registry, g_atom_defining),
           "§4.13.4 step 14 lowered `element definition is running` for a define that did not raise it, or in a "
           "world where it is not raised");
    ce_reg_set_flag(ctx, s->registry, g_atom_defining, false);
    s->running = 0;
}

/* Converts `s->raw` to a sequence<DOMString> in `dest`, for steps 14.5.2 and 14.8, one entry per step. Returns >0
   parked in an entry's ToString, 0 when done, or -1 with an exception pending.

   Named residual. Not covered: Web IDL §3.2.21 "Sequences — sequence< T >"'s iteration, by %Symbol.iterator%. The
   value is read as an array, by a `length` and by indices read from C. Next diff builds: the iterator protocol, a
   step for each next(). Absence shows as: `static observedAttributes = new Set(["a"])` observing nothing, a
   string there throwing no TypeError, and a Proxy there running its traps where the flow cannot park. */
static int ce_sequence_run(JSContext *ctx, JSStepHdr *hdr, CeDefineState *s, JSValueConst dest,
                           JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    while (s->i < s->n) {
        JSValue entry = JS_GetPropertyUint32(ctx, s->raw, s->i);
        JSValue item = JS_UNDEFINED;
        int r = step_tostring_run(ctx, hdr, entry, cb_result, &item, out_cb, out_argc);

        JS_FreeValue(ctx, entry);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;          /* parked in this entry */
        if (r < 0) return -1;
        JS_DefinePropertyValueUint32(ctx, (JSValue)dest, s->i, item, JS_PROP_C_W_E);
        s->i++;
    }
    JS_FreeValue(ctx, cb_result);
    return 0;
}

/* The length of an array, or 0 for a value that is not an object. */
static uint32_t ce_sequence_length(JSContext *ctx, JSValueConst raw)
{
    uint32_t n = 0;

    if (JS_IsObject(raw)) {
        JSValue lv = JS_GetPropertyStr(ctx, raw, "length");
        JS_ToUint32(ctx, &n, lv);
        JS_FreeValue(ctx, lv);
    }
    return n;
}

/* Whether a converted sequence contains `want` (steps 14.9 and 14.10). */
static bool ce_sequence_contains(JSContext *ctx, JSValueConst seq, const char *want)
{
    uint32_t n = ce_sequence_length(ctx, seq), i;

    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, seq, i);
        const char *s = JS_ToCString(ctx, e);
        bool hit = s != NULL && strcmp(s, want) == 0;

        if (s) JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, e);
        if (hit) return true;
    }
    return false;
}

/* §4.13.4 define steps 1 to 9. `*local` receives step 5's or 7.4's local name, owned by the caller also when
   this throws. Returns -1 with an exception pending. */
static int ce_define_checks(JSContext *ctx, JSValueConst registry, int argc, JSValueConst *argv, JSValue *local)
{
    JSValue ext;
    const char *nm;
    size_t nlen;
    bool taken;
    CeNameVerdict verdict;
    JSValue prev;

    /* Step 1. An arrow function is callable, so it has passed the argument's conversion, but it is no constructor. */
    if (!JS_IsConstructor(ctx, argv[1])) {
        JS_ThrowTypeError(ctx, "customElements.define requires a constructor");
        return -1;
    }
    nm = JS_ToCStringLen(ctx, &nlen, argv[0]);
    if (!nm) return -1;
    /* step 2 */
    if ((verdict = custom_elements_name_verdict(nm, nlen)) != CE_NAME_OK) {
        JS_FreeCString(ctx, nm);
        JS_ThrowDOMException(ctx, "SyntaxError", "%s", custom_elements_name_why(verdict));
        return -1;
    }
    prev = ce_find_by_name(ctx, registry, nm, nlen);  /* step 3 */
    taken = JS_IsObject(prev);
    JS_FreeValue(ctx, prev);
    JS_FreeCString(ctx, nm);
    if (taken) {
        JS_ThrowDOMException(ctx, "NotSupportedError", "this name is already defined");
        return -1;
    }
    /* Step 4, within this registry: a class may also be defined in another. */
    {
        JSValue list = ce_reg_field(ctx, registry, g_atom_order);
        uint32_t n = ce_array_len(ctx, list), i;
        bool dup = false;

        for (i = 0; i < n && !dup; i++) {
            JSValue d = JS_GetPropertyUint32(ctx, list, i);
            JSValue c = JS_GetProperty(ctx, d, g_atom_ctor);

            dup = JS_VALUE_GET_PTR(c) == JS_VALUE_GET_PTR(argv[1]);
            JS_FreeValue(ctx, c);
            JS_FreeValue(ctx, d);
        }
        JS_FreeValue(ctx, list);
        if (dup) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "this constructor is already defined");
            return -1;
        }
    }
    /* step 5 */
    *local = JS_DupValue(ctx, argv[0]);
    /* Steps 6 and 7: a customized built-in, whose name is the is value that selects it. */
    ext = idl_dict_get(ctx, argc > 2 ? argv[2] : JS_UNDEFINED, "extends");
    if (JS_IsString(ext)) {
        size_t elen = 0;
        const char *e;

        /* step 7.1 */
        if (ce_reg_flag(ctx, registry, g_atom_scoped)) {
            JS_FreeValue(ctx, ext);
            JS_ThrowDOMException(ctx, "NotSupportedError",
                                 "a scoped CustomElementRegistry cannot define a customized built-in");
            return -1;
        }
        e = JS_ToCStringLen(ctx, &elen, ext);
        if (!e) { JS_FreeValue(ctx, ext); return -1; }
        /* step 7.2 */
        if (custom_elements_name_is_valid(e, elen)) {
            JS_FreeCString(ctx, e);
            JS_FreeValue(ctx, ext);
            JS_ThrowDOMException(ctx, "NotSupportedError",
                                 "`extends` must name a built-in element, not a custom element name");
            return -1;
        }
        /* Step 7.3. An interface has one prototype object per realm, so comparing those compares the interfaces. */
        {
            JSValue got = html_element_interface_proto(ctx, e, elen);
            JSValue unknown = html_unknown_element_proto(ctx);
            bool no_such = JS_VALUE_GET_PTR(got) == JS_VALUE_GET_PTR(unknown);

            JS_FreeValue(ctx, got);
            JS_FreeValue(ctx, unknown);
            if (no_such) {
                JS_FreeCString(ctx, e);
                JS_FreeValue(ctx, ext);
                JS_ThrowDOMException(ctx, "NotSupportedError",
                                     "`extends` names no element this specification defines an interface for");
                return -1;
            }
        }
        JS_FreeCString(ctx, e);
        /* step 7.4 */
        JS_FreeValue(ctx, *local);
        *local = ext;                              /* takes over `ext` */
        ext = JS_UNDEFINED;
    }
    JS_FreeValue(ctx, ext);
    /* Steps 8 and 9: the reads of step 14 may run a getter that calls define again. */
    if (ce_reg_flag(ctx, registry, g_atom_defining)) {
        JS_ThrowDOMException(ctx, "NotSupportedError",
                             "customElements.define was re-entered while this registry was already defining");
        return -1;
    }
    ce_reg_set_flag(ctx, registry, g_atom_defining, true);
    return 0;
}

/* §4.13.4 define steps 15 to 19: the definition, its registration, the upgrade reactions and the when-defined
   promise. It runs no page code. */
static JSValue ce_define_commit(JSContext *ctx, JSValueConst registry, JSValueConst *argv, JSValueConst names,
                                JSValueConst proto, JSValueConst callbacks, JSValueConst local, uint32_t flags)
{
    const char *nm, *lo;
    size_t nlen, llen;

    nm = JS_ToCStringLen(ctx, &nlen, argv[0]);
    if (!nm) return JS_EXCEPTION;
    lo = JS_ToCStringLen(ctx, &llen, local);
    if (!lo) { JS_FreeCString(ctx, nm); return JS_EXCEPTION; }
    {
        JSValue def = JS_NewObjectProto(ctx, JS_NULL);
        JSAtom a;

        CHECK(!JS_IsException(def), "custom elements: OOM allocating a definition — a dropped definition is a "
                                    "class whose lifecycle code never runs");
        JS_SetProperty(ctx, def, g_atom_ctor, JS_DupValue(ctx, argv[1]));
        /* Step 15's name and local name. */
        JS_SetProperty(ctx, def, g_atom_name, JS_DupValue(ctx, argv[0]));
        JS_SetProperty(ctx, def, g_atom_local, JS_DupValue(ctx, local));
        /* The construction stack (§4.13.3). */
        {
            JSValue stack = JS_NewArray(ctx);
            CHECK(!JS_IsException(stack), "a §4.13.3 construction stack could not be allocated");
            JS_SetProperty(ctx, def, g_atom_stack, stack);
        }
        /* Step 14.1's prototype, read once. */
        JS_SetProperty(ctx, def, g_atom_proto, JS_DupValue(ctx, proto));
        JS_SetProperty(ctx, def, g_atom_observed, JS_DupValue(ctx, names));
        /* The callbacks step 14 collected. A later assignment to the class's prototype changes no element. */
        JS_SetProperty(ctx, def, g_atom_callbacks, JS_DupValue(ctx, callbacks));
        /* form-associated, disable internals and disable shadow */
        JS_SetProperty(ctx, def, g_atom_flags, JS_NewUint32(ctx, flags));
        a = JS_NewAtomLen(ctx, nm, nlen);
        CHECK(a != JS_ATOM_NULL, "custom elements: a name could not be interned");
        {
            JSValue defs = ce_reg_field(ctx, registry, g_atom_defs);
            JSValue list = ce_reg_field(ctx, registry, g_atom_order);
            /* Step 16, into both forms of the set: by name, and in the order of definition. */
            JS_SetProperty(ctx, defs, a, JS_DupValue(ctx, def));
            ce_array_push(ctx, list, JS_DupValue(ctx, def));
            JS_FreeValue(ctx, list);
            JS_FreeValue(ctx, defs);
        }
        JS_FreeAtom(ctx, a);
        ce_upgrade_candidates(ctx, registry, nm, nlen, lo, llen, def);   /* steps 17 and 18 */
        ce_when_defined_resolve(ctx, registry, nm, nlen, argv[1]);       /* step 19 */
        JS_FreeValue(ctx, def);
    }
    JS_FreeCString(ctx, lo);
    JS_FreeCString(ctx, nm);
    return JS_UNDEFINED;
}

static int js_ce_define_steps(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                              JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    CeDefineState *s = st;
    int r;

    if (hdr->stage == CE_CHECKS) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Every owned field is set before anything can throw, because the teardown frees them all. */
        s->proto = s->raw = s->registry = s->local = JS_UNDEFINED;
        s->flags = 0;
        s->running = 0;
        s->callbacks = JS_NewArray(ctx);
        s->names = JS_NewArray(ctx);
        s->features = JS_NewArray(ctx);
        CHECK(!JS_IsException(s->callbacks) && !JS_IsException(s->names) && !JS_IsException(s->features),
              "custom elements: OOM building §4.13.4 step 14's callback map — a definition with no callbacks "
              "is a class whose lifecycle code never runs");
        /* Web IDL's argument count check has already refused a call with fewer than two. */
        DCHECK(argc >= 2, "customElements.define reached its algorithm with fewer than the two arguments its "
                          "declaration requires — the count check belongs to Web IDL and it did not run");
        if (!ce_registry_this(ctx, hdr->this_val)) return -1;
        s->registry = JS_DupValue(ctx, hdr->this_val);
        if (ce_define_checks(ctx, s->registry, argc, argv, &s->local) < 0) return -1;
        s->running = 1;                                /* step 9 */
        hdr->stage = CE_PROTOTYPE;
    }
    if (hdr->stage == CE_PROTOTYPE) {
        r = step_getprop_run(ctx, hdr, argv[1], g_atom_prototype, cb_result, &s->proto, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return -1;
        if (!JS_IsObject(s->proto)) {   /* step 14.2 */
            JS_ThrowTypeError(ctx, "a custom element constructor's prototype must be an object");
            return -1;
        }
        hdr->stage = CE_CALLBACKS;
        s->i = 0;
    }
    if (hdr->stage == CE_CALLBACKS) {
        /* Step 14.4, one key per step. */
        while (s->i < CE_CB_LIFECYCLE_COUNT) {
            JSValue v = JS_UNDEFINED;
            r = step_getprop_run(ctx, hdr, s->proto, g_cb_atoms[s->i], cb_result, &v, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;          /* parked in this key's read */
            if (r < 0) return -1;
            /* Step 14.4.2: converting to a callback function type throws for a value that is not callable, null
               included, and no later key is read. */
            if (!JS_IsUndefined(v)) {
                if (!JS_IsFunction(ctx, v)) {
                    JS_FreeValue(ctx, v);
                    JS_ThrowTypeError(ctx, "a custom element's %s is not callable", CE_CALLBACK_NAMES[s->i]);
                    return -1;
                }
                JS_DefinePropertyValueUint32(ctx, s->callbacks, s->i, v, JS_PROP_C_W_E);
            } else {
                JS_FreeValue(ctx, v);
            }
            s->i++;
        }
        hdr->stage = CE_OBSERVED;
    }
    if (hdr->stage == CE_OBSERVED) {
        /* Step 14.5: observedAttributes is read only for a class with an attributeChangedCallback. */
        JSValue seen = JS_GetPropertyUint32(ctx, s->callbacks, CE_CB_ATTR_CHANGED);
        bool observes = JS_IsFunction(ctx, seen);
        JS_FreeValue(ctx, seen);
        s->i = 0;
        s->n = 0;
        if (!observes) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            hdr->stage = CE_DISABLED;
        } else {
            r = step_getprop_run(ctx, hdr, argv[1], g_atom_observed_src, cb_result, &s->raw, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;
            if (r < 0) return -1;
            hdr->stage = CE_SEQUENCE;
            s->n = ce_sequence_length(ctx, s->raw);
        }
    }
    if (hdr->stage == CE_SEQUENCE) {
        r = ce_sequence_run(ctx, hdr, s, s->names, cb_result, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return -1;
        hdr->stage = CE_DISABLED;
    }
    if (hdr->stage == CE_DISABLED) {
        /* Step 14.7, performed for every class. */
        JS_FreeValue(ctx, s->raw);
        s->raw = JS_UNDEFINED;
        r = step_getprop_run(ctx, hdr, argv[1], g_atom_disabled_src, cb_result, &s->raw, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return -1;
        s->i = 0;
        /* step 14.8 */
        s->n = JS_IsUndefined(s->raw) ? 0 : ce_sequence_length(ctx, s->raw);
        hdr->stage = CE_DISABLED_SEQ;
    }
    if (hdr->stage == CE_DISABLED_SEQ) {
        r = ce_sequence_run(ctx, hdr, s, s->features, cb_result, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return -1;
        /* steps 14.9 and 14.10 */
        if (ce_sequence_contains(ctx, s->features, "internals")) s->flags |= 1u << CE_DEF_DISABLE_INTERNALS;
        if (ce_sequence_contains(ctx, s->features, "shadow")) s->flags |= 1u << CE_DEF_DISABLE_SHADOW;
        hdr->stage = CE_FORM_FLAG;
    }
    if (hdr->stage == CE_FORM_FLAG) {
        JSValue raw = JS_UNDEFINED;

        r = step_getprop_run(ctx, hdr, argv[1], g_atom_form_assoc_src, cb_result, &raw, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return -1;
        /* Step 14.12. ToBoolean runs no code. */
        if (JS_ToBool(ctx, raw)) s->flags |= 1u << CE_DEF_FORM_ASSOCIATED;
        JS_FreeValue(ctx, raw);
        s->i = CE_CB_LIFECYCLE_COUNT;
        hdr->stage = (s->flags & (1u << CE_DEF_FORM_ASSOCIATED)) ? CE_FORM_CB : CE_COMMIT;
    }
    if (hdr->stage == CE_FORM_CB) {
        /* Step 14.13, one key per step. */
        while (s->i < CE_CB_COUNT) {
            JSValue v = JS_UNDEFINED;
            r = step_getprop_run(ctx, hdr, s->proto, g_cb_atoms[s->i], cb_result, &v, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;          /* parked in this key's read */
            if (r < 0) return -1;
            if (!JS_IsUndefined(v)) {
                if (!JS_IsFunction(ctx, v)) {
                    JS_FreeValue(ctx, v);
                    JS_ThrowTypeError(ctx, "a custom element's %s is not callable", CE_CALLBACK_NAMES[s->i]);
                    return -1;
                }
                JS_DefinePropertyValueUint32(ctx, s->callbacks, s->i, v, JS_PROP_C_W_E);
            } else {
                JS_FreeValue(ctx, v);
            }
            s->i++;
        }
        hdr->stage = CE_COMMIT;
    }
    DCHECK(hdr->stage == CE_COMMIT, "customElements.define resumed into a stage §4.13.4 does not have");
    JS_FreeValue(ctx, cb_result);
    ce_define_lower(ctx, s);                           /* step 14's end */
    *presult = ce_define_commit(ctx, s->registry, argv, s->names, s->proto, s->callbacks, s->local, s->flags);
    if (JS_IsException(*presult)) { *presult = JS_UNDEFINED; return -1; }
    return 0;
}

/* The steps, with step 14's unsetting when they throw after step 9. */
static int js_ce_define(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                        JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    CeDefineState *s = st;
    int r = js_ce_define_steps(ctx, hdr, st, argc, argv, cb_result, presult, out_cb, out_argc);

    if (r < 0 && s->running) ce_define_lower(ctx, s);
    return r;
}

static const IdlStepDecl CE_DEFINE_STEP = {
    js_ce_define, sizeof(CeDefineState), ce_define_visit, NULL,
    "HTML §4.13.4 CustomElementRegistry.define", CE_DEFINE_STEPS
};

/* §4.13.4 get(name). */
static JSValue js_ce_get(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const char *nm;
    size_t nlen;
    JSValue def, r;
    JSValueConst reg = this_val;

    (void)magic;
    if (!ce_registry_this(ctx, this_val)) return JS_EXCEPTION;
    if (argc < 1) return JS_UNDEFINED;
    nm = JS_ToCStringLen(ctx, &nlen, argv[0]);
    if (!nm) return JS_EXCEPTION;
    def = ce_find_by_name(ctx, reg, nm, nlen);
    r = JS_IsObject(def) ? JS_GetProperty(ctx, def, g_atom_ctor) : JS_UNDEFINED;
    JS_FreeValue(ctx, def);
    JS_FreeCString(ctx, nm);
    return r;
}

/* §4.13.4 getName(constructor). */
static JSValue js_ce_get_name(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue def, r;

    (void)magic; (void)argc;
    if (!ce_registry_this(ctx, this_val)) return JS_EXCEPTION;
    def = ce_definition_by_ctor(ctx, this_val, argv[0]);
    r = JS_IsObject(def) ? JS_GetProperty(ctx, def, g_atom_name) : JS_NULL;
    JS_FreeValue(ctx, def);
    return r;
}

/* §4.13.4 upgrade(root). It queues upgrade reactions, which run when this `[CEReactions]` member returns.
   Shadow trees are included. */
static JSValue js_ce_upgrade(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *root, *n;
    JSValueConst reg = this_val;

    (void)magic; (void)argc;
    if (!ce_registry_this(ctx, this_val)) return JS_EXCEPTION;
    root = node_of(argv[0]);
    if (!root) return JS_ThrowTypeError(ctx, "customElements.upgrade requires a Node");
    for (n = root; n; n = shadow_root_next_in_shadow_including(ctx, n, root)) {
        lxb_dom_element_t *el;
        JSValue wrap, nreg;
        bool mine;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT)
            continue;
        el = lxb_dom_interface_element(n);
        /* Asked before a wrapper is made, since `upgrade(document)` walks every node. */
        if (!ce_upgradable_name(ctx, el))
            continue;
        wrap = node_wrap(ctx, n);
        /* An element of another registry is not a candidate. */
        nreg = ce_registry_of_node(ctx, wrap);
        mine = JS_VALUE_GET_PTR(nreg) == JS_VALUE_GET_PTR(reg) && JS_IsObject(nreg);
        JS_FreeValue(ctx, nreg);
        if (mine) ce_try_upgrade(ctx, el, wrap);
        JS_FreeValue(ctx, wrap);
    }
    return JS_UNDEFINED;
}

/* §4.13.4 initialize(root): gives this registry to the root and to each descendant whose registry is null, and
   queues an upgrade for each element that has this registry. */
static JSValue js_ce_initialize(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst reg = this_val;
    lxb_dom_node_t *root, *n;
    bool scoped;

    (void)magic; (void)argc;
    if (!ce_registry_this(ctx, this_val)) return JS_EXCEPTION;
    root = node_of(argv[0]);
    if (!root) return JS_ThrowTypeError(ctx, "CustomElementRegistry.initialize requires a Node");
    scoped = ce_reg_flag(ctx, reg, g_atom_scoped);
    /* Step 1. */
    if (!scoped) {
        JSValue doc_reg = ce_registry_of_document(ctx, ce_node_document(root));
        bool ours = JS_VALUE_GET_PTR(doc_reg) == JS_VALUE_GET_PTR(reg) && JS_IsObject(doc_reg);

        JS_FreeValue(ctx, doc_reg);
        if (root->type == LXB_DOM_NODE_TYPE_DOCUMENT || !ours)
            return JS_ThrowDOMException(ctx, "NotSupportedError",
                                        "a non-scoped CustomElementRegistry can only initialize a node of its "
                                        "own document");
    }
    /* Steps 2 and 3. */
    if (root->type == LXB_DOM_NODE_TYPE_DOCUMENT || shadow_root_is(root)) {
        JSValue wrap = node_wrap(ctx, root);
        JSValue cur = ce_registry_of_node(ctx, wrap);

        if (JS_IsNull(cur)) ce_node_set_registry(ctx, wrap, reg);
        JS_FreeValue(ctx, cur);
        JS_FreeValue(ctx, wrap);
    }
    /* Step 4 walks inclusive descendants and not shadow trees, which take a registry from attachShadow. */
    for (n = root; n; n = node_next_in(n, root)) {
        JSValue wrap, cur;
        bool mine;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        wrap = node_wrap(ctx, n);
        cur = ce_registry_of_node(ctx, wrap);
        if (JS_IsNull(cur)) {
            ce_node_set_registry(ctx, wrap, reg);
            if (scoped) ce_scoped_docs_append(ctx, reg, n);
            mine = true;
        } else {
            mine = JS_VALUE_GET_PTR(cur) == JS_VALUE_GET_PTR(reg) && JS_IsObject(cur);
        }
        JS_FreeValue(ctx, cur);
        if (mine && ce_upgradable_name(ctx, lxb_dom_interface_element(n)))
            ce_try_upgrade(ctx, lxb_dom_interface_element(n), wrap);
        JS_FreeValue(ctx, wrap);
    }
    return JS_UNDEFINED;
}

/* §4.13.4 new CustomElementRegistry(): a scoped registry. */
static JSValue js_ce_registry_ctor(JSContext *ctx, JSValueConst new_target, int argc, JSValueConst *argv)
{
    (void)argc; (void)argv;
    return ce_registry_new(ctx, true);
}

void custom_elements_init(JSContext *ctx)
{
    int k;

    DCHECK(!g_ready, "custom_elements_init ran twice — one instance is one document");
    g_atom_prototype = JS_NewAtom(ctx, "prototype");
    g_atom_ctor = JS_NewAtom(ctx, "ctor");
    g_atom_proto = JS_NewAtom(ctx, "proto");
    g_atom_observed = JS_NewAtom(ctx, "observed");
    g_atom_observed_src = JS_NewAtom(ctx, "observedAttributes");
    g_atom_callbacks = JS_NewAtom(ctx, "callbacks");
    g_atom_name = JS_NewAtom(ctx, "name");
    g_atom_local = JS_NewAtom(ctx, "local");
    g_atom_stack = JS_NewAtom(ctx, "stack");
    g_atom_flags = JS_NewAtom(ctx, "flags");
    g_atom_disabled_src = JS_NewAtom(ctx, "disabledFeatures");
    g_atom_form_assoc_src = JS_NewAtom(ctx, "formAssociated");
    CHECK(g_atom_flags != JS_ATOM_NULL && g_atom_disabled_src != JS_ATOM_NULL &&
          g_atom_form_assoc_src != JS_ATOM_NULL,
          "a §4.13.4 step 15 definition-flag atom could not be interned");
    CHECK(g_atom_prototype != JS_ATOM_NULL &&
          g_atom_ctor != JS_ATOM_NULL && g_atom_proto != JS_ATOM_NULL &&
          g_atom_observed != JS_ATOM_NULL && g_atom_observed_src != JS_ATOM_NULL &&
          g_atom_callbacks != JS_ATOM_NULL && g_atom_name != JS_ATOM_NULL &&
          g_atom_local != JS_ATOM_NULL && g_atom_stack != JS_ATOM_NULL,
          "a custom-element atom could not be interned");
    /* Private symbols, so the page sees none of an element's slots. */
    g_def_key = JS_NewPrivateSymbol(ctx, "customElementDefinition");
    CHECK(!JS_IsException(g_def_key), "the custom-element definition slot key allocation failed");
    g_atom_def = JS_ValueToAtom(ctx, g_def_key);
    CHECK(g_atom_def != JS_ATOM_NULL, "the custom-element definition slot key could not be interned");
    g_state_key = JS_NewPrivateSymbol(ctx, "customElementState");
    CHECK(!JS_IsException(g_state_key), "the custom element state slot key allocation failed");
    g_atom_state = JS_ValueToAtom(ctx, g_state_key);
    CHECK(g_atom_state != JS_ATOM_NULL, "the custom element state slot key could not be interned");
    g_is_key = JS_NewPrivateSymbol(ctx, "customElementIsValue");
    CHECK(!JS_IsException(g_is_key), "the custom element is-value slot key allocation failed");
    g_atom_is = JS_ValueToAtom(ctx, g_is_key);
    CHECK(g_atom_is != JS_ATOM_NULL, "the custom element is-value slot key could not be interned");
    for (k = 0; k < CE_CB_COUNT; k++) {
        g_cb_atoms[k] = JS_NewAtom(ctx, CE_CALLBACK_NAMES[k]);
        CHECK(g_cb_atoms[k] != JS_ATOM_NULL, "a §4.13.4 step 14 lifecycle callback name could not be interned");
    }
    /* A class, so each realm has its own prototype in the context's slot for it. */
    {
        JSClassDef d = { "CustomElementRegistry" };
        JS_NewClassID(JS_GetRuntime(ctx), &g_registry_class);
        CHECK(JS_NewClass(JS_GetRuntime(ctx), g_registry_class, &d) == 0,
              "the CustomElementRegistry class could not be declared");
    }
    agent_state_class("element", &g_registry_class, "§4.13.4's CustomElementRegistry class");
    g_reg_key = JS_NewPrivateSymbol(ctx, "customElementRegistryRecord");
    CHECK(!JS_IsException(g_reg_key), "the CustomElementRegistry record slot key allocation failed");
    g_atom_reg = JS_ValueToAtom(ctx, g_reg_key);
    g_node_reg_key = JS_NewPrivateSymbol(ctx, "nodeCustomElementRegistry");
    CHECK(!JS_IsException(g_node_reg_key), "the node custom element registry slot key allocation failed");
    g_atom_node_reg = JS_ValueToAtom(ctx, g_node_reg_key);
    g_atom_defs = JS_NewAtom(ctx, "defs");
    g_atom_order = JS_NewAtom(ctx, "order");
    g_atom_whendef = JS_NewAtom(ctx, "whenDefined");
    g_atom_scoped = JS_NewAtom(ctx, "scoped");
    g_atom_docs = JS_NewAtom(ctx, "docs");
    g_atom_defining = JS_NewAtom(ctx, "defining");
    CHECK(g_atom_reg != JS_ATOM_NULL && g_atom_node_reg != JS_ATOM_NULL && g_atom_defs != JS_ATOM_NULL &&
          g_atom_order != JS_ATOM_NULL && g_atom_whendef != JS_ATOM_NULL && g_atom_scoped != JS_ATOM_NULL &&
          g_atom_docs != JS_ATOM_NULL && g_atom_defining != JS_ATOM_NULL,
          "a §4.13.4 CustomElementRegistry field name could not be interned");
    g_registry_slot = realm_value_declare(ctx, "§4.13.4 the Document's CustomElementRegistry");
    g_html_ctor_slot = realm_value_declare(ctx, "§3.2.3's active function object (HTMLElement)");
    /* Declared after they are assigned: core/platform.c counts these ids against the ones that were minted. */
    agent_state_realm_slot("element", &g_registry_slot,
                           "§4.13.4's per-realm Document CustomElementRegistry slot");
    agent_state_realm_slot("element", &g_html_ctor_slot,
                           "§3.2.3's per-realm active function object (HTMLElement) slot");
    /* §4.13.4 gives the map to the agent: a class defined in one realm may be constructed from another. */
    g_active_ctor_map = JS_NewArray(ctx);
    CHECK(!JS_IsException(g_active_ctor_map),
          "§4.13.4's active custom element constructor map could not be allocated");
    /* The row is `element`'s because element_free releases this component (core/agent_state.h). */
    agent_state_value("element", &g_active_ctor_map, "§4.13.4's active custom element constructor map");
    /* Made before any flow runs, so a flow's write to it is captured in the flow's delta. */
    g_rq_key = JS_NewPrivateSymbol(ctx, "customElementReactionQueue");
    CHECK(!JS_IsException(g_rq_key), "the custom element reaction queue slot key allocation failed");
    g_atom_rq = JS_ValueToAtom(ctx, g_rq_key);
    g_atom_rq_head = JS_NewAtom(ctx, "head");
    g_atom_backup_flag = JS_NewAtom(ctx, "processing");
    CHECK(g_atom_rq != JS_ATOM_NULL && g_atom_rq_head != JS_ATOM_NULL && g_atom_backup_flag != JS_ATOM_NULL,
          "a §4.13.6 element queue key could not be interned");
    g_ce_backup = JS_NewArray(ctx);
    CHECK(!JS_IsException(g_ce_backup), "the backup element queue could not be allocated");
    JS_SetProperty(ctx, g_ce_backup, g_atom_backup_flag, JS_FALSE);
    g_backup_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_ce_backup_def);
    /* Declared once per agent and installed on each realm's prototype. */
    g_id_define = idl_method_id_step(ctx, CE_DEFINE_ARGS, 3, CE_DEFINE_OPTS,
                                     (int)(sizeof(CE_DEFINE_OPTS) / sizeof(CE_DEFINE_OPTS[0])),
                                     &CE_DEFINE_STEP, 0);
    idl_optional_from(2);   /* `define(name, constructor, optional ElementDefinitionOptions options)` */
    {
        static const IdlArgType ONE_STR[1] = { IDL_DOMSTRING };
        g_id_get = idl_method_id(ctx, ONE_STR, 1, js_ce_get, 0);
        g_id_when_defined = idl_method_id(ctx, ONE_STR, 1, js_ce_when_defined, 0);
        /* `Promise<CustomElementConstructor> whenDefined(DOMString name)`: a failed receiver check or a
           throwing conversion is a rejected promise too (Web IDL §3.7.7 "Operations"). */
        idl_returns_promise();
    }
    {
        /* `getName(CustomElementConstructor constructor)` */
        static const IdlArgType ONE_CB[1] = { IDL_CALLBACK };
        g_id_get_name = idl_method_id(ctx, ONE_CB, 1, js_ce_get_name, 0);
    }
    {
        /* `upgrade(Node root)` and `initialize(Node root)` */
        static const IdlArgType ONE_NODE[1] = { IDL_INTERFACE };
        g_id_upgrade = idl_method_id(ctx, ONE_NODE, 1, js_ce_upgrade, 0);
        idl_iface_brand(node_class_id());
        g_id_initialize = idl_method_id(ctx, ONE_NODE, 1, js_ce_initialize, 0);
        idl_iface_brand(node_class_id());
    }
    realm_declare_intrinsic(custom_elements_install_proto);
    /* Declared once per agent; each realm's interface objects are made from it. */
    g_id_html_ctor = idl_method_id_step(ctx, NULL, 0, NULL, 0, &CE_HTML_CTOR_STEP, 0);
    g_ready = 1;
}

void custom_elements_mark_failed(JSContext *ctx, JSValueConst wrap)
{
    DCHECK(g_ready, "an element was marked failed before custom_elements_init declared the state slot");
    ce_set_state(ctx, wrap, CE_STATE_FAILED);
}

/* DOM §4.9 create an element: the is value of create an element internal step 2, and the state of step 6.3,
   which a non-null is value makes "undefined" for an HTML element. The other arms that take an is value give
   the same state.

   An element of a document with no realm has no wrapper to write on. Nothing looks up or upgrades such an
   element (solver/solve_html.c's witness documents). */
void custom_elements_created_with_is_value(lxb_dom_element_t *el, const char *is, size_t len,
                                           JSValueConst unknown)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *ctx;
    JSValue wrap;

    DCHECK(el != NULL, "an is value was written onto no element");
    DCHECK(!(is != NULL && !JS_IsUndefined(unknown)),
           "an is value arrived spelled BOTH ways at once — a caller states the bytes it has or the unknown it "
           "cannot spell, and supplying both is two answers to what this element's is value is");
    DCHECK(JS_IsUndefined(unknown) || concolic_is(unknown),
           "an is value's unknown spelling was given a value that is not unknown — a caller holding a real "
           "string passes its BYTES, so that the one slot cannot end up holding a plain object");
    /* Both absent is an is value of null, which is the absent slot. The pointer decides it and not the length:
       `<button is="">` has the empty string as its is value. */
    if (is == NULL && JS_IsUndefined(unknown)) return;
    if (!g_ready) return;
    ctx = document_realm_of(n);
    if (ctx == NULL) return;
    wrap = node_wrap(ctx, n);
    DCHECK(JS_IsObject(wrap),
           "an element in a document with a realm could not be wrapped — node_wrap answers JS_NULL only for a "
           "node it cannot build an interface object for, and this one is an ELEMENT");
    /* Written once, when the element is created. */
    {
        JSValue prev;
        int had = JS_GetOwnSlot(ctx, &prev, wrap, g_atom_is);

        if (had > 0) JS_FreeValue(ctx, prev);
        DCHECK(had <= 0,
               "an element was given a second is value — DOM §4.9 writes it in create an element internal "
               "step 2 and never again, so the element being created here already belonged to another "
               "creation");
    }
    /* An unknown is stored as it is, so that a later read of the slot names the same source. */
    JS_DefinePropertyValue(ctx, wrap, g_atom_is,
                           is != NULL ? JS_NewStringLen(ctx, is, len) : JS_DupValue(ctx, unknown),
                           CE_SLOT_FLAGS);
    if (n->ns == LXB_NS_HTML)                                    /* step 6.3 */
        ce_set_state(ctx, wrap, CE_STATE_UNDEFINED);
    JS_FreeValue(ctx, wrap);
}

void custom_elements_cloned(JSContext *ctx, lxb_dom_element_t *src, lxb_dom_element_t *copy,
                            lxb_dom_document_t *document, JSValueConst fallback)
{
    JSValue src_wrap, copy_wrap, registry, is, def;

    DCHECK(g_ready, "an element was cloned before custom_elements_init declared the custom element slots");
    DCHECK(src != NULL && copy != NULL && document != NULL, "a clone's custom element steps were asked of no element");
    DCHECK(lxb_dom_interface_node(copy)->owner_document == document,
           "§4.4 creates the copy in `document`, and this copy belongs to another");
    /* A source without a wrapper has no is value, and unless its local name is a valid custom element name no
       definition can match it, so its copy is left as it is and neither is given a wrapper: a deep clone of a
       large template makes none.

       Named residual. Not covered: such a source in a scoped shadow tree, whose registry is the shadow root's;
       its copy derives the document's instead of step 2.1's. Next diff builds: ce_registry_of_node's shadow
       root arm asked of the node, and the slot written when that registry is scoped. Absence shows as:
       `el.cloneNode().customElementRegistry` being the document's registry for an element of a scoped shadow
       tree that no script has touched. */
    if (!JS_IsObject(node_wrap_peek(lxb_dom_interface_node(src))) &&
        ce_state_derive(lxb_dom_interface_node(copy)) != CE_STATE_UNDEFINED)
        return;
    src_wrap = node_wrap(ctx, lxb_dom_interface_node(src));
    copy_wrap = node_wrap(ctx, lxb_dom_interface_node(copy));
    DCHECK(JS_IsObject(src_wrap) && JS_IsObject(copy_wrap), "an element being cloned could not be wrapped");
    registry = ce_registry_of_node(ctx, src_wrap);                            /* step 2.1 */
    if (JS_IsNull(registry)) registry = JS_DupValue(ctx, fallback);          /* step 2.2 */
    if (ce_registry_is_global(ctx, registry)) {                              /* step 2.3 */
        JS_FreeValue(ctx, registry);
        registry = ce_registry_effective_global(ctx, ce_registry_of_document(ctx, document));
    }
    /* Step 2.4 passes the registry and the is value to create an element, whose step 3 looks the definition up
       with them. */
    ce_node_set_registry(ctx, copy_wrap, registry);
    JS_FreeValue(ctx, registry);
    is = ce_is_value_of(ctx, src_wrap);
    if (concolic_is(is)) {
        custom_elements_created_with_is_value(copy, NULL, 0, is);
    } else if (JS_IsString(is)) {
        size_t ilen = 0;
        const char *iv = JS_ToCStringLen(ctx, &ilen, is);

        CHECK(iv != NULL, "an element's is value could not be read back as bytes to clone it");
        custom_elements_created_with_is_value(copy, iv, ilen, JS_UNDEFINED);
        JS_FreeCString(ctx, iv);
    }
    JS_FreeValue(ctx, is);
    /* DOM §4.9 create an element steps 4.4 and 5.2: with synchronousCustomElements false, the element is
       created in state "undefined" and an upgrade is queued. */
    def = custom_elements_definition_lookup_for_element(ctx, copy_wrap);
    if (JS_IsObject(def)) {
        ce_set_state(ctx, copy_wrap, CE_STATE_UNDEFINED);
        ce_enqueue_upgrade(ctx, copy_wrap, def);
    }
    JS_FreeValue(ctx, def);
    JS_FreeValue(ctx, copy_wrap);
    JS_FreeValue(ctx, src_wrap);
}

void custom_elements_install(JSContext *ctx, JSValueConst global)
{
    JSValue reg;

    DCHECK(g_ready, "customElements was installed before custom_elements_init ran");
    /* A Window's Document is created with a registry that is not scoped. It is made before any flow runs, so a
       flow's definitions are captured in the flow's delta. */
    reg = ce_registry_new(ctx, false);
    realm_value_set(ctx, g_registry_slot, JS_DupValue(ctx, reg));
    /* A realm has one document, so the getter's answer never changes. It is still an accessor (Web IDL §3.7.6
       "Attributes"). */
    idl_install_value_attribute(ctx, (JSValue)global, "customElements", reg, IDL_ATTR_REGULAR);
    {
        JSValue ctor = JS_NewCFunction2(ctx, (JSCFunction *)js_ce_registry_ctor, "CustomElementRegistry", 0,
                                        JS_CFUNC_constructor, 0);
        JSValue proto = JS_GetClassProto(ctx, g_registry_class);

        CHECK(!JS_IsException(ctor), "the CustomElementRegistry interface object could not be allocated");
        DCHECK(!JS_IsNull(proto), "CustomElementRegistry was installed into a realm that never ran its proto "
                                  "build");
        JS_SetConstructor(ctx, ctor, proto);
        JS_FreeValue(ctx, proto);
        idl_define_global_property_reference(ctx, global, "CustomElementRegistry", ctor);
    }
}

/* DOM §4.9 "Interface Element" and §4.2.5 "Mixin DocumentOrShadowRoot" each declare `readonly attribute
   CustomElementRegistry? customElementRegistry`, and both return the node's registry. The magic is the interface
   the getter was installed for, so each refuses the other's receivers (Web IDL §3.7.6 "Attributes"). */
enum { CE_REG_ON_ELEMENT = 0, CE_REG_ON_DOCUMENT_OR_SHADOW_ROOT = 1 };

static JSValue js_ce_node_registry(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    JSValue reg;
    bool ok;

    if (magic == CE_REG_ON_ELEMENT) {
        ok = n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT;
        if (!ok)
            return JS_ThrowTypeError(ctx, "the customElementRegistry getter of DOM §4.9's Element ran on "
                                          "something that is not an element");
    } else {
        DCHECK(magic == CE_REG_ON_DOCUMENT_OR_SHADOW_ROOT,
               "the customElementRegistry getter was installed with a surface DOM declares it on neither of — "
               "§4.9's Element and §4.2.5's DocumentOrShadowRoot are the whole of the member's IDL");
        /* §4.2.5 steps 1 and 2. */
        ok = n != NULL && (n->type == LXB_DOM_NODE_TYPE_DOCUMENT || shadow_root_is(n));
        if (!ok)
            return JS_ThrowTypeError(ctx, "the customElementRegistry getter of DOM §4.2.5's "
                                          "DocumentOrShadowRoot ran on something that is neither a Document "
                                          "nor a ShadowRoot");
    }
    reg = ce_registry_of_node(ctx, this_val);
    DCHECK(JS_IsNull(reg) || custom_elements_is_registry(reg),
           "DOM's `CustomElementRegistry? customElementRegistry` answered a value that is neither null nor a "
           "CustomElementRegistry — every writer of a node's registry slot goes through ce_node_set_registry, "
           "so a third kind of value here is a writer that bypassed it or a derivation that invented one");
    return reg;
}

/* Element's member. core/dom/element.c calls it with Element's prototype. */
void custom_elements_install_element_member(JSContext *ctx, JSValueConst element_proto)
{
    DCHECK(g_ready, "§4.9's customElementRegistry was installed before custom_elements_init ran");
    idl_install_accessor(ctx, element_proto, "customElementRegistry", js_ce_node_registry,
                         CE_REG_ON_ELEMENT, -1);
}

/* The mixin's member, once for Document and once for ShadowRoot. */
void custom_elements_install_document_or_shadow_root_member(JSContext *ctx, JSValueConst target)
{
    DCHECK(g_ready, "§4.2.5's customElementRegistry was installed before custom_elements_init ran");
    idl_install_accessor(ctx, target, "customElementRegistry", js_ce_node_registry,
                         CE_REG_ON_DOCUMENT_OR_SHADOW_ROOT, -1);
}

/* This realm's CustomElementRegistry.prototype. The members are on it and not on each registry (Web IDL §3.7.3
   "Interface prototype object"). */
void custom_elements_install_proto(JSContext *ctx)
{
    JSValue proto, prev;

    DCHECK(g_registry_class != 0, "a realm asked for CustomElementRegistry.prototype before the class existed");
    prev = JS_GetClassProto(ctx, g_registry_class);
    DCHECK(JS_IsNull(prev), "custom_elements_install_proto ran twice in one realm");
    JS_FreeValue(ctx, prev);
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "CustomElementRegistry.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CustomElementRegistry");
    idl_install_method(ctx, proto, "define", g_id_define);
    idl_install_method(ctx, proto, "get", g_id_get);
    idl_install_method(ctx, proto, "getName", g_id_get_name);
    idl_install_method(ctx, proto, "whenDefined", g_id_when_defined);
    idl_install_method(ctx, proto, "upgrade", g_id_upgrade);
    idl_install_method(ctx, proto, "initialize", g_id_initialize);
    JS_SetClassProto(ctx, g_registry_class, proto);
}

void custom_elements_free(JSRuntime *rt)
{
    int k;

    if (!g_ready) return;
    /* The registries are released with their realms. */
    JS_FreeValueRT(rt, g_ce_backup);
    JS_FreeValueRT(rt, g_rq_key);
    JS_FreeValueRT(rt, g_active_ctor_map);
    JS_FreeValueRT(rt, g_reg_key);
    JS_FreeValueRT(rt, g_node_reg_key);
    g_ce_backup = g_rq_key = JS_UNDEFINED;
    g_active_ctor_map = g_reg_key = g_node_reg_key = JS_UNDEFINED;
    JS_FreeAtomRT(rt, g_atom_reg);
    JS_FreeAtomRT(rt, g_atom_node_reg);
    JS_FreeAtomRT(rt, g_atom_defs);
    JS_FreeAtomRT(rt, g_atom_order);
    JS_FreeAtomRT(rt, g_atom_whendef);
    JS_FreeAtomRT(rt, g_atom_scoped);
    JS_FreeAtomRT(rt, g_atom_docs);
    JS_FreeAtomRT(rt, g_atom_defining);
    g_atom_reg = g_atom_node_reg = g_atom_defs = g_atom_order = g_atom_whendef = JS_ATOM_NULL;
    g_atom_scoped = g_atom_docs = g_atom_defining = JS_ATOM_NULL;
    g_current = NULL;
    JS_FreeAtomRT(rt, g_atom_rq);
    JS_FreeAtomRT(rt, g_atom_rq_head);
    JS_FreeAtomRT(rt, g_atom_backup_flag);
    g_atom_rq = g_atom_rq_head = g_atom_backup_flag = JS_ATOM_NULL;
    g_backup_stepid = -1;
    JS_FreeAtomRT(rt, g_atom_prototype);
    JS_FreeAtomRT(rt, g_atom_ctor);
    JS_FreeAtomRT(rt, g_atom_proto);
    JS_FreeAtomRT(rt, g_atom_observed);
    JS_FreeAtomRT(rt, g_atom_observed_src);
    JS_FreeAtomRT(rt, g_atom_callbacks);
    JS_FreeAtomRT(rt, g_atom_name);
    JS_FreeAtomRT(rt, g_atom_local);
    JS_FreeAtomRT(rt, g_atom_stack);
    JS_FreeAtomRT(rt, g_atom_flags);
    JS_FreeAtomRT(rt, g_atom_disabled_src);
    JS_FreeAtomRT(rt, g_atom_form_assoc_src);
    g_atom_flags = g_atom_disabled_src = g_atom_form_assoc_src = JS_ATOM_NULL;
    g_atom_name = g_atom_local = g_atom_stack = JS_ATOM_NULL;
    JS_FreeAtomRT(rt, g_atom_def);
    JS_FreeValueRT(rt, g_def_key);
    g_def_key = JS_UNDEFINED;
    JS_FreeAtomRT(rt, g_atom_state);
    g_atom_state = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_state_key);
    g_state_key = JS_UNDEFINED;
    JS_FreeAtomRT(rt, g_atom_is);
    g_atom_is = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_is_key);
    g_is_key = JS_UNDEFINED;
    for (k = 0; k < CE_CB_COUNT; k++) {
        JS_FreeAtomRT(rt, g_cb_atoms[k]);
        g_cb_atoms[k] = JS_ATOM_NULL;
    }
    g_atom_prototype = g_atom_def = JS_ATOM_NULL;
    g_atom_ctor = g_atom_proto = g_atom_observed = g_atom_observed_src = JS_ATOM_NULL;
    g_atom_callbacks = JS_ATOM_NULL;
    g_ready = 0;
    agent_state_reached("element");
}
