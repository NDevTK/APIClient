/* DOM §4.9 "Interface Element": attributes and their change steps, the reflected IDL attributes, the markup
   members of HTML §8.5, and the steps that follow an insertion into a document (DOM §4.2.3 "Mutation
   algorithms").

   core/dom/node.c keeps the one wrapper each node has. A read asks lexbor and runs no page code. A write goes
   through solver/dom_cow.h, so it is captured in the running flow's delta: a lexbor mutator called directly
   would change every flow's document.

   An attribute whose value is unknown keeps that value on its Attr (core/dom/attr.h), and its bytes in the tree
   are the value's shape. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/attribute_change.h"
#include "quickjs.h"
#include "solver/concolic.h"
#include "solver/dom_cow.h"
#include "solver/endpoint.h"
#include "solver/engine.h"
#include "solver/solve.h"
#include "core/animation/animatable.h"
#include "core/animation/css_transitions.h"
#include "core/agent_state.h"
#include "core/dom/element.h"
#include "core/dom/element_reference.h"
#include "core/html/parse_url.h"
#include "core/html/nonce_attribute.h"
#include "core/dom/aria_mixin.h"
#include "core/dom/element_scroll_position.h"
#include "core/layout/scroll_bars.h"
#include "core/dom/name_intern.h"   /* stores an element's three names as given */
#include "core/dom/node_interface.h" /* the C struct of an element's interface */
#include "core/dom/element_view.h"
#include "core/dom/node_iterator.h"
#include "core/dom/tree_walker.h"
#include "core/dom/node_filter.h"
#include "core/dom/range.h"
#include "core/idl_args.h"
#include "core/dom/node_insert.h"   /* insert, which insert adjacent runs */
#include "core/realm.h"
#include "core/events/event_target.h"
#include "core/events/pointer_capture.h"
#include "core/input/mouse_pointer.h"
#include "core/html/autofocus.h"
#include "core/html/html_element.h"
#include "core/html/html_select.h"
#include "core/svg/svg_element.h"   /* SVG 2 §4.4.1 */
#include "core/svg/svg_uri_reference.h"
#include "core/html/custom_elements.h"
#include "core/html/html_iframe.h"
#include "core/html/html_parse.h"    /* the fragment parser */
#include "core/html/trusted_type.h"
#include "core/html/trusted_types.h"
#include "core/html/declarative_shadow.h"
#include "core/html/html_script.h"
#include "core/html/html_base_element.h"
#include "core/html/nonce_attribute.h"   /* §2.5.6's attribute change steps */
#include "core/html/event_handler_attribute.h"   /* HTML §8.1.8.1's attribute change steps */
#include "core/html/html_form.h"    /* the form owner, for the moving steps */
#include "core/html/html_style_element.h"
#include "core/html/media_element.h"
#include "core/html/html_canvas_element.h"
#include "core/html/html_image.h"
#include "core/html/image_input_type.h"
#include "core/html/html_link.h"
#include "core/html/html_meta_default_style.h"
#include "core/loader/http_refresh.h"
#include "core/html/html_option.h"
#include "core/html/html_details.h"
#include "core/html/input_checkedness.h"
#include "core/html/popover.h"
#include "core/html/html_dialog.h"   /* HTML §4.11.4's attribute change, insertion and removing steps */
#include "core/timing/thread_work.h"
#include "core/rendering/visual_update.h"   /* an attribute change is a visible effect */
#include "core/html/input_value.h"   /* HTML §4.10.5's type change steps */
#include "core/html/fragment_parser.h"
#include "core/dom/unknown_markup.h"
#include "core/html/fragment_serializer.h"
#include "core/html/sanitizer.h"
#include "core/dom/dom_token_list.h"
#include "core/dom/collections.h"
#include "core/dom/selector_match.h"
#include "core/dom/attr.h"
#include "core/dom/document_fragment.h"
#include "core/idl_indexed.h"
#include "core/css/style_attribute.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_rule.h"
#include "core/css/css_font_feature_values.h"
#include "core/css/media_list.h"
#include "core/css/css_rule_list.h"
#include "core/css/css_style_sheet.h"
#include "core/css/style_sheet_list.h"
#include "core/html/integer_microsyntax.h"
#include "core/html/number_microsyntax.h"   /* §2.3.4.3, for the double reflection */
#include "core/url/url.h"
#include <lexbor/ns/ns.h>
#include "solver/reclaim.h"

static JSAtom g_attrs_key = JS_ATOM_NULL;   /* the slot of an element's NamedNodeMap, on its wrapper */

static const IdlArgType IDL_1STR[1] = { IDL_DOMSTRING };
static const IdlArgType IDL_2STR[2] = { IDL_DOMSTRING, IDL_DOMSTRING };
/* `setAttribute(DOMString qualifiedName, (TrustedType or DOMString) value)`. */
static const IdlArgType SET_ATTR_ARGS[2] = { IDL_DOMSTRING, IDL_STRING_UNLESS_IFACE };
static const IdlArgType ADJ_HTML[2] = { IDL_DOMSTRING, IDL_STRING_UNLESS_IFACE };
#include "core/dom/attr_list.h"
#include "core/dom/mutation_observer.h"
#include "core/dom/mutation_record.h"
#include "core/dom/names.h"   /* §1.4's name predicates */
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/dom/slot.h"
#include "core/dom/document.h"
#include "core/dom/render_blocking.h"
#include "core/frame/view_state.h"
#include "solver/observed_world.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */
#include <lexbor/core/base.h>   /* lexbor_realloc, the allocator that reports a refusal to the engine */

lxb_dom_element_t *element_of_value(JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return NULL;
    return lxb_dom_interface_element(n);
}

bool element_is(JSValueConst v)
{
    return element_of_value(v) != NULL;
}

static JSValue js_el_get_attribute(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    lxb_dom_element_t *el = element_of_value(this_val);
    const char *name;
    JSValue r = JS_NULL, t;

    DCHECK(el != NULL && argc >= 1,
           "an Element operation ran on a receiver that implements no Element, or short of its declared "
           "arguments — its declaration states idl_this_iface(element_is) and §3.6's arity");
    name = concolic_name_cstr(ctx, argv[0]);
    if (!name) return JS_EXCEPTION;
    /* The attribute's unknown value comes first: its bytes in lexbor are only a shape. */
    t = dom_cow_attr_taint(el, name);
    if (!JS_IsUndefined(t)) {
        r = JS_DupValue(ctx, t);   /* borrowed */
    } else {
        size_t vl = 0;
        const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), &vl);
        if (v) r = JS_NewStringLen(ctx, (const char *)v, vl);
    }
    JS_FreeCString(ctx, name);
    return r;
}

/* What an attribute value stores: its bytes, their length, and the unknown it is, if any. Its contract is in
   element.h. DOM §4.9's set an attribute value, for every member here and in core/dom/attr.c. */
bool element_attr_value_bytes(JSContext *ctx, JSValueConst value, ElAttrValue *out)
{
    /* An unknown value is kept on the attribute, and its shape is written to the tree, so a serialization shows it. */
    if (concolic_is(value)) {
        /* A shape and not a ToString, which throws for an unknown. */
        const char *shape = concolic_shape_c(value);
        out->owned = NULL;
        out->bytes = shape ? shape : "";
        out->len = shape ? strlen(shape) : 0;
        out->taint = value;
        return true;
    }
    /* With the length, so U+0000 survives the write. */
    out->owned = JS_ToCStringLen(ctx, &out->len, value);
    DCHECK(out->owned != NULL, "an attribute value reached the write unconverted — the IDL declaration is what "
                               "converts it, and running the page's toString from here is the "
                               "drive-to-completion the flow machinery exists to avoid");
    if (!out->owned) return false;
    out->bytes = out->owned;
    /* A known value replaces an unknown one. */
    out->taint = JS_UNDEFINED;
    return true;
}

void element_attr_value_free(JSContext *ctx, ElAttrValue *v) { if (v->owned) JS_FreeCString(ctx, v->owned); }

/* DOM §4.9: the element's ID, from its `id` attribute of no namespace. Borrowed, NULL for none; the contract is
   in element.h. */
const lxb_char_t *element_id_bytes(lxb_dom_element_t *el, size_t *plen)
{
    lxb_dom_attr_t *a;
    const lxb_char_t *v;
    size_t vlen = 0;

    DCHECK(plen != NULL, "an element's ID was asked for with nowhere to report its length — §4.9's ID is "
                         "(bytes, length) and the bytes are not NUL-terminated, so a caller that drops the "
                         "length has no way to read the value it was handed");
    *plen = 0;
    if (!el) return NULL;
    a = dom_attr_get_ns(el, NULL, "id");
    if (!a) return NULL;
    v = lxb_dom_attr_value(a, &vlen);
    /* §4.9 unsets the ID for an empty value too. lexbor gives an attribute written with the empty string a
       value of length 0, and one never written NULL. */
    if (!v || vlen == 0) return NULL;
    *plen = vlen;
    return v;
}

static void el_write_attribute(JSContext *ctx, lxb_dom_element_t *el, const char *name, JSValueConst value)
{
    ElAttrValue v;

    if (!element_attr_value_bytes(ctx, value, &v)) return;
    dom_cow_set_attribute(el, name, v.bytes, v.len, v.taint);   /* captured in the flow's delta */
    element_attr_value_free(ctx, &v);
}

/* The same by namespace and local name, for setAttributeNS step 3. setAttribute looks for the first attribute
   with a qualified name instead, and each can find an attribute the other does not. */
static void el_write_attribute_ns(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *prefix,
                                  const char *local, JSValueConst value)
{
    ElAttrValue v;

    if (!element_attr_value_bytes(ctx, value, &v)) return;
    dom_cow_set_attribute_ns(el, ns, prefix, local, v.bytes, v.len, v.taint);
    element_attr_value_free(ctx, &v);
}

void element_ns_and_local(lxb_dom_element_t *el, const char **ns, const char **local,
                          char *nsbuf, size_t nscap, char *lobuf, size_t locap)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    size_t len = 0;
    const lxb_char_t *s;

    *ns = NULL;
    *local = "";
    s = lxb_ns_by_id(n->owner_document->ns, n->ns, &len);
    if (s && len && len < nscap) { memcpy(nsbuf, s, len); nsbuf[len] = 0; *ns = nsbuf; }
    len = 0;
    s = lxb_dom_element_local_name(el, &len);
    if (s && len < locap) { memcpy(lobuf, s, len); lobuf[len] = 0; *local = lobuf; }
}

/* DOM §4.9: an element's namespace prefix, borrowed from the document's prefix hash, or NULL for none. `*len`
   is always written.

   lxb_dom_element_prefix is not used: it does not write its length when it succeeds. */
const char *element_prefix(lxb_dom_element_t *el, size_t *len)
{
    const lxb_ns_prefix_data_t *d;

    DCHECK(el != NULL && len != NULL, "an element's namespace prefix was read off no element");
    *len = 0;
    if (el->node.prefix == LXB_NS__UNDEF) return NULL;   /* null, which is not the empty string */
    d = lxb_ns_prefix_data_by_id(lxb_dom_interface_node(el)->owner_document->prefix, el->node.prefix);
    CHECK(d != NULL, "an element carries a namespace prefix id its document cannot resolve — element_intern_"
                     "prefix is the only writer of that field and it interns the bytes before it stores the id, "
                     "so an unresolvable one is a node built by something that is not this engine");
    *len = d->entry.length;
    return (const char *)lexbor_hash_entry_str(&d->entry);
}

/* From lexbor, which exports it and declares it in no header. */
lxb_status_t
lxb_dom_element_qualified_name_set(lxb_dom_element_t *element, const lxb_char_t *prefix, size_t prefix_len,
                                   const lxb_char_t *lname, size_t lname_len);

/* DOM §4.9, create an element internal's names. `ns` and `prefix` are NULL for null. The three names are
   borrowed and not NUL-terminated.

   They are interned before the interface is created, because the namespace decides the interface.
   lxb_dom_element_create does both and folds the namespace's case, which gives `HTTP://WWW.W3.ORG/1999/XHTML`
   an HTML element. */
lxb_dom_element_t *element_create_ns(lxb_dom_document_t *doc, const char *ns, size_t ns_len,
                                     const char *local, size_t local_len,
                                     const char *prefix, size_t prefix_len)
{
    lxb_tag_id_t tag_id;
    lxb_ns_id_t ns_id;
    lxb_dom_element_t *el;

    DCHECK(!(prefix != NULL && prefix_len != 0) || (ns != NULL && ns_len != 0),
           "an element was created with a namespace prefix and no namespace — DOM §1.4 step 8 throws a "
           "NamespaceError for that pair, so validate-and-extract cannot have produced it");
    tag_id = dom_intern_element_local_name(doc, local, local_len);
    ns_id = dom_intern_namespace(doc, ns, ns_len);
    el = lxb_dom_interface_element(dom_element_interface_create(doc, tag_id, ns_id));
    CHECK(el != NULL, "an element interface could not be created");
    if (prefix != NULL && prefix_len != 0) {
        /* Before local_name is set, as lexbor does: the qualified name is interned with the element's local
           name id, and gets an id of its own only while that is undefined. */
        lxb_status_t st = lxb_dom_element_qualified_name_set(el, (const lxb_char_t *)prefix, prefix_len,
                                                             (const lxb_char_t *)local, local_len);
        el->node.prefix = dom_intern_prefix(doc, prefix, prefix_len);
        CHECK(st == LXB_STATUS_OK, "an element's qualified name could not be stored");
    }
    el->node.local_name = tag_id;
    el->node.ns = ns_id;
    el->custom_state = LXB_DOM_ELEMENT_CUSTOM_STATE_UNCUSTOMIZED;
    return el;
}

/* DOM §4.9 setAttribute, a step machine because step 3 may run the page's default Trusted Types policy. */
#define EL_SET_ATTR_STAGES(X) \
    X(SETATTR_NAME,    "DOM §4.9 setAttribute steps 1-2 (throw InvalidCharacterError unless qualifiedName is a " \
                       "valid attribute local name; ASCII-lowercase it for an element in the HTML namespace in " \
                       "an HTML document)") \
    X(SETATTR_TRUSTED, "DOM §4.9 setAttribute step 3 (get trusted type compliant attribute value with " \
                       "qualifiedName, a null attribute namespace, this and value), which is where Trusted " \
                       "Types §3.5's default-policy callback runs") \
    X(SETATTR_WRITE,   "DOM §4.9 setAttribute steps 4-7 (change the attribute of that qualified name, or " \
                       "create one and append it)")
enum { IDL_STEP_STAGE_BASE(EL_SET_ATTR_STAGES) EL_SET_ATTR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const EL_SET_ATTR_STEPS[] = { EL_SET_ATTR_STAGES(JS_STEP_STAGE_LABEL) NULL };
/* Step 1's question about an unknown name: 0 is a valid name, 1 InvalidCharacterError. */
#define SETATTR_NAME_OP "DOM §4.9 setAttribute step 1 (qualifiedName is a valid attribute local name)"

/* Whether a known string is a valid name, as that question's answer. */
static int el_name_real(JSContext *ctx, JSValueConst v, bool (*valid)(const char *, size_t))
{
    size_t len = 0;
    const char *b = JS_ToCStringLen(ctx, &len, v);
    int real;

    CHECK(b != NULL, "an attribute member could not read the bytes of a string it was handed");
    real = valid(b, len) ? 0 : 1;
    JS_FreeCString(ctx, b);
    return real;
}

typedef struct {
    char   *name;        /* step 2's qualifiedName, kept across step 3 */
    size_t  name_len;
    JSValue verified;    /* step 3's value, owned, which steps 5 to 7 write */
    TrustedTypesCompliantRun tt;   /* step 3's request */
} SetAttrState;

static void set_attr_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    SetAttrState *s = st;
    v->val(ctx, &s->verified);
    trusted_types_compliant_run_visit(ctx, &s->tt, v);
    v->buf(ctx, (void **)&s->name, s->name_len ? s->name_len + 1 : 0);
}

static int js_el_set_attribute(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                               JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    SetAttrState *s = st;
    lxb_dom_element_t *el = element_of_value(hdr->this_val);

    *presult = JS_UNDEFINED;
    if (hdr->stage != SETATTR_TRUSTED) {   /* the one stage that makes a request */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }

    if (hdr->stage == SETATTR_NAME) {
        const char *name;
        size_t i;
        bool known_valid = false;

        DCHECK(el != NULL && argc >= 2, "setAttribute ran on a receiver that is no Element, or short of its "
                                        "declared arguments — its declaration states idl_this_iface(element_is) and §3.6's arity");
        /* Step 1 has two outcomes over an unknown name, so it forks. The valid arm goes on with the name's shape. */
        if (concolic_is(argv[0])) {
            JSValue ex = concolic_example(ctx, argv[0]);
            int real = JS_IsString(ex) ? el_name_real(ctx, ex, dom_valid_attribute_local_name)
                                       : JS_OUTCOME_REAL_UNSTATED;
            int rc, arm = 0;

            JS_FreeValue(ctx, ex);
            rc = step_fork_run(ctx, hdr, argv[0], SETATTR_NAME_OP, 2, real, &arm);
            if (rc)
                return rc;
            DCHECKF(arm == 0 || arm == 1, "setAttribute's step 1 fork answered completion %d", arm);
            if (arm == 1) {
                JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                     "setAttribute was given a name that is not a valid attribute local name");
                return JS_STEP_ABRUPT;
            }
            known_valid = true;
        }
        name = concolic_name_cstr(ctx, argv[0]);
        if (!name) return JS_STEP_ABRUPT;
        if (!known_valid && !dom_valid_attribute_local_name(name, strlen(name))) {          /* step 1 */
            JS_FreeCString(ctx, name);
            JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                 "setAttribute was given a name that is not a valid attribute local name");
            return JS_STEP_ABRUPT;
        }
        s->name_len = strlen(name);
        s->name = js_malloc(ctx, s->name_len + 1);
        CHECK(s->name != NULL, "setAttribute could not copy its own attribute name");
        memcpy(s->name, name, s->name_len + 1);
        JS_FreeCString(ctx, name);
        /* Step 2. Nothing below this lowercases a name. */
        if (lxb_dom_interface_node(el)->ns == LXB_NS_HTML &&
            lxb_dom_interface_node(el)->owner_document->type == LXB_DOM_DOCUMENT_DTYPE_HTML)
            for (i = 0; i < s->name_len; i++)
                if (s->name[i] >= 'A' && s->name[i] <= 'Z') s->name[i] = (char)(s->name[i] - 'A' + 'a');
        hdr->stage = SETATTR_TRUSTED;
    }
    if (hdr->stage == SETATTR_TRUSTED) {
        char nsbuf[128], lobuf[64];
        const char *ns, *local;

        JSValue out;
        int r;

        if (!el) { JS_FreeValue(ctx, cb_result); return JS_STEP_DONE; }
        element_ns_and_local(el, &ns, &local, nsbuf, sizeof(nsbuf), lobuf, sizeof(lobuf));
        /* Step 3, with a null attribute namespace. */
        r = trusted_types_compliant_attribute_value_run(ctx, hdr, &s->tt, ns, local, NULL, s->name,
                                                        argc > 1 ? argv[1] : JS_UNDEFINED, cb_result, &out, out_cb,
                                                        out_argc);
        if (r) return r < 0 ? JS_STEP_ABRUPT : r;
        s->verified = out;
        STEP_GOTO(hdr->stage, SETATTR_WRITE, &s->tt.phase, NULL);
    }
    DCHECK(hdr->stage == SETATTR_WRITE, "setAttribute resumed into a stage it does not have");
    if (el) el_write_attribute(ctx, el, s->name, s->verified);   /* steps 4 to 7 */
    return JS_STEP_DONE;
}

static const IdlStepDecl EL_SET_ATTR_STEP = {
    /* set_attr_visit names everything the state owns. */
    js_el_set_attribute, sizeof(SetAttrState), set_attr_visit, NULL,
    "DOM §4.9 Element.setAttribute", EL_SET_ATTR_STEPS
};

/* DOM §4.9 setAttributeNS, a step machine because step 2 may run the page's default Trusted Types policy. */
#define EL_SET_ATTR_NS_STAGES(X) \
    X(SETATTRNS_VALIDATE, "DOM §4.9 setAttributeNS step 1 (validate and extract namespace and qualifiedName " \
                          "with context \"attribute\" — DOM §1.4's twelve steps, throwing InvalidCharacterError " \
                          "or NamespaceError)") \
    X(SETATTRNS_TRUSTED,  "DOM §4.9 setAttributeNS step 2 (get trusted type compliant attribute value with the " \
                          "LOCAL name, the extracted namespace, this and value), which is where Trusted Types " \
                          "§3.5's default-policy callback runs") \
    X(SETATTRNS_WRITE,    "DOM §4.9 setAttributeNS step 3 (set an attribute value for this using localName, " \
                          "the verified value, prefix and namespace)")
enum { IDL_STEP_STAGE_BASE(EL_SET_ATTR_NS_STAGES) EL_SET_ATTR_NS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const EL_SET_ATTR_NS_STEPS[] = { EL_SET_ATTR_NS_STAGES(JS_STEP_STAGE_LABEL) NULL };
/* Step 1's question about an unknown qualified name, answered by names.h's DomQNameOutcome. */
#define SETATTRNS_NAME_OP "DOM §4.9 setAttributeNS step 1 (validate and extract with context attribute)"

/* Step 1's names. `qname` is one buffer whose colon is replaced by a NUL: the prefix, then the local name at
   prefix_len + 1. */
typedef struct {
    char   *qname;       /* owned */
    size_t  qname_len;
    size_t  prefix_len;  /* 0 for no prefix */
    char   *ns;          /* owned; NULL for the null namespace */
    size_t  ns_len;
    JSValue verified;    /* step 2's value, owned, which step 3 writes */
    TrustedTypesCompliantRun tt;   /* step 2's request */
} SetAttrNsState;

static const char *set_attr_ns_local(const SetAttrNsState *s)
{
    return s->qname + (s->prefix_len ? s->prefix_len + 1 : 0);
}

static void set_attr_ns_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    SetAttrNsState *s = st;
    v->val(ctx, &s->verified);
    trusted_types_compliant_run_visit(ctx, &s->tt, v);
    v->buf(ctx, (void **)&s->qname, s->qname_len ? s->qname_len + 1 : 0);
    v->buf(ctx, (void **)&s->ns, s->ns_len ? s->ns_len + 1 : 0);
}

static int js_el_set_attribute_ns(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                  JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    SetAttrNsState *s = st;
    lxb_dom_element_t *el = element_of_value(hdr->this_val);

    *presult = JS_UNDEFINED;
    if (hdr->stage != SETATTRNS_TRUSTED) {   /* the one stage that makes a request */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }

    if (hdr->stage == SETATTRNS_VALIDATE) {
        const char *ns_arg, *qn;
        size_t ns_arg_len = 0, qn_len = 0;
        DomQName ex;
        bool ok;

        DCHECK(el != NULL && argc >= 3, "setAttributeNS ran on a receiver that is no Element, or short of its "
                                        "declared arguments — its declaration states idl_this_iface(element_is) and §3.6's arity");
        /* The conversion made null of undefined, and step 1 makes null of the empty string. */
        ns_arg = JS_IsNull(argv[0]) ? NULL : JS_ToCStringLen(ctx, &ns_arg_len, argv[0]);
        if (concolic_is(argv[1])) {
            /* Step 1 has three outcomes over an unknown name, each possible for every namespace, so it forks.
               The valid arm takes the name's shape as the local name, with no prefix. */
            JSValue exv = concolic_example(ctx, argv[1]);
            int real = JS_OUTCOME_REAL_UNSTATED, rc, arm = 0;
            const char *why = NULL;

            if (JS_IsString(exv)) {
                const char *eb = JS_ToCStringLen(ctx, &qn_len, exv);

                CHECK(eb != NULL, "setAttributeNS could not read the bytes of a string it was handed");
                real = (int)dom_qname_outcome(ns_arg, ns_arg_len, eb, qn_len, DOM_NAME_ATTRIBUTE, &ex, &why);
                JS_FreeCString(ctx, eb);
            }
            JS_FreeValue(ctx, exv);
            rc = step_fork_run(ctx, hdr, argv[1], SETATTRNS_NAME_OP, DOM_QNAME_OUTCOMES, real, &arm);
            if (rc) { if (ns_arg) JS_FreeCString(ctx, ns_arg); return rc; }
            DCHECKF(arm >= 0 && arm < DOM_QNAME_OUTCOMES, "setAttributeNS's fork answered completion %d", arm);
            if (arm != DOM_QNAME_VALID) {
                if (ns_arg) JS_FreeCString(ctx, ns_arg);
                JS_ThrowDOMException(ctx, dom_qname_outcome_exception((DomQNameOutcome)arm),
                                     "the qualified name is not one validate and extract accepts");
                return JS_STEP_ABRUPT;
            }
            qn = concolic_name_cstr(ctx, argv[1]);
            if (!qn) { if (ns_arg) JS_FreeCString(ctx, ns_arg); return JS_STEP_ABRUPT; }
            qn_len = strlen(qn);
            ex.ns = (ns_arg && ns_arg_len) ? ns_arg : NULL;
            ex.ns_len = ex.ns ? ns_arg_len : 0;
            ex.prefix = NULL; ex.prefix_len = 0;
            ex.local = qn; ex.local_len = qn_len;
            ok = true;
        } else {
            qn = concolic_name_cstr(ctx, argv[1]);
            if (!qn) { if (ns_arg) JS_FreeCString(ctx, ns_arg); return JS_STEP_ABRUPT; }
            qn_len = strlen(qn);
            ok = dom_validate_and_extract(ctx, ns_arg, ns_arg_len, qn, qn_len, DOM_NAME_ATTRIBUTE, &ex);   /* step 1 */
        }
        if (ok) {
            s->qname_len = qn_len;
            s->qname = js_malloc(ctx, qn_len + 1);
            CHECK(s->qname != NULL, "setAttributeNS could not copy its own qualified name");
            memcpy(s->qname, qn, qn_len + 1);
            s->prefix_len = ex.prefix ? ex.prefix_len : 0;
            if (s->prefix_len) s->qname[s->prefix_len] = 0;   /* the colon's place */
            if (ex.ns) {
                s->ns_len = ex.ns_len;
                s->ns = js_malloc(ctx, ex.ns_len + 1);
                CHECK(s->ns != NULL, "setAttributeNS could not copy its own namespace");
                memcpy(s->ns, ex.ns, ex.ns_len); s->ns[ex.ns_len] = 0;
            }
        }
        JS_FreeCString(ctx, qn);
        if (ns_arg) JS_FreeCString(ctx, ns_arg);
        if (!ok) return JS_STEP_ABRUPT;   /* step 1 threw */
        hdr->stage = SETATTRNS_TRUSTED;
    }
    if (hdr->stage == SETATTRNS_TRUSTED) {
        char nsbuf[128], lobuf[64];
        const char *el_ns, *el_local;

        JSValue out;
        int r;

        if (!el) { JS_FreeValue(ctx, cb_result); return JS_STEP_DONE; }
        element_ns_and_local(el, &el_ns, &el_local, nsbuf, sizeof(nsbuf), lobuf, sizeof(lobuf));
        /* Step 2, with the attribute's namespace and local name. */
        r = trusted_types_compliant_attribute_value_run(ctx, hdr, &s->tt, el_ns, el_local, s->ns,
                                                        set_attr_ns_local(s), argv[2], cb_result, &out, out_cb,
                                                        out_argc);
        if (r) return r < 0 ? JS_STEP_ABRUPT : r;
        s->verified = out;
        STEP_GOTO(hdr->stage, SETATTRNS_WRITE, &s->tt.phase, NULL);
    }
    DCHECK(hdr->stage == SETATTRNS_WRITE, "setAttributeNS resumed into a stage it does not have");
    if (el)   /* step 3 */
        el_write_attribute_ns(ctx, el, s->ns, s->prefix_len ? s->qname : NULL, set_attr_ns_local(s), s->verified);
    return JS_STEP_DONE;
}

static const IdlStepDecl EL_SET_ATTR_NS_STEP = {
    /* set_attr_ns_visit names everything the state owns. */
    js_el_set_attribute_ns, sizeof(SetAttrNsState), set_attr_ns_visit, NULL,
    "DOM §4.9 Element.setAttributeNS", EL_SET_ATTR_NS_STEPS
};

/* An attribute write of the engine's own, by a member that has done its own validation and Trusted Types step. */
static void el_set_attribute_internal(JSContext *ctx, JSValueConst this_val, const char *name, JSValueConst value)
{
    lxb_dom_element_t *el = element_of_value(this_val);

    if (!el) return;
    DCHECK(dom_valid_attribute_local_name(name, strlen(name)),
           "the engine wrote an attribute whose name the DOM would reject");
    el_write_attribute(ctx, el, name, value);
}

/* DOM §4.9 tagName: the HTML-uppercased qualified name. */
static JSValue js_el_get_tag(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    size_t n = 0;
    const lxb_char_t *t;

    (void)magic;
    DCHECK(el != NULL, "Element.tagName ran on a receiver that implements no Element — reaching the body means "
                       "idl_install_accessor_this did not brand the receiver");
    t = lxb_dom_element_tag_name(el, &n);
    return t ? JS_NewStringLen(ctx, (const char *)t, n) : JS_UNDEFINED;
}

/* The getters of innerHTML and outerHTML are core/html/fragment_serializer.c's. */

/* The setters of innerHTML and outerHTML, setHTML and setHTMLUnsafe, on Element and on ShadowRoot (HTML §8.5).
   The magic is element.h's ELEMENT_SET_* or SHADOW_ROOT_SET_*. The value goes to the solver as a sink, and is
   parsed into the tree; an unknown one is parsed as its example, or as nothing without one
   (fragment_markup_cstr). */
/* The sink name each member gives Trusted Types §3.5 "Get Trusted Type compliant string", by magic. setHTML
   takes no trusted type. */
static const char *const FRAG_SINK[] = {
    "Element innerHTML", "Element outerHTML", "Element setHTMLUnsafe",
    "ShadowRoot innerHTML", "ShadowRoot setHTMLUnsafe",
    NULL, NULL,
};

static int js_el_set_html(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                          JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    FragmentParse *s = st;
    int magic = idl_step_magic(hdr);
    /* §8.6.4 "Sanitization algorithms", set and filter HTML, is run by setHTML (safe) and setHTMLUnsafe only. */
    bool safe = magic == ELEMENT_SET_HTML || magic == SHADOW_ROOT_SET_HTML;
    bool unsafe = magic == ELEMENT_SET_HTML_UNSAFE || magic == SHADOW_ROOT_SET_HTML_UNSAFE;
    bool filtered = safe || unsafe;
    bool on_shadow = magic == SHADOW_ROOT_SET_INNER_HTML || magic == SHADOW_ROOT_SET_HTML_UNSAFE ||
                     magic == SHADOW_ROOT_SET_HTML;

    /* Only step 1's callback and the FRAG_SVG_LOAD stage make a request. */
    if (hdr->stage != FRAG_TRUSTED && hdr->stage != FRAG_SVG_LOAD) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    *presult = JS_UNDEFINED;
    DCHECK(magic >= 0 && magic < (int)(sizeof(FRAG_SINK) / sizeof(FRAG_SINK[0])),
           "the fragment-parse machine was declared with a magic no member of element.h's list names");

    /* Set and filter HTML step 8's walk has its own stages. The member goes on with step 9, which places the
       fragment. */
    if (hdr->stage >= SAN_CHILD && hdr->stage <= SAN_POP) {
        int r = sanitizer_walk_step(ctx, hdr, &s->san);

        if (r) return r;
        fragment_parse_placement(s, hdr);
        return JS_STEP_YIELD;
    }

    if (hdr->stage == FRAG_TRUSTED && safe) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* setHTML's argument is a DOMString and takes no Trusted Types step. */
        s->compliant = JS_DupValue(ctx, argc > 0 ? argv[0] : JS_UNDEFINED);
        hdr->stage = FRAG_START;
    }
    if (hdr->stage == FRAG_TRUSTED) {
        /* §8.5.5 "The innerHTML property", §8.5.6 "The outerHTML property" and §8.5.2 "HTML parsing and
           insertion methods", step 1. It comes before the element is looked at, so its TypeError comes before
           outerHTML's return for a null parent. */
        JSValue out;
        int r = trusted_types_compliant_string_run(ctx, hdr, &s->tt, TRUSTED_TYPE_HTML,
                                                   argc > 0 ? argv[0] : JS_UNDEFINED, FRAG_SINK[magic], cb_result,
                                                   &out, out_cb, out_argc);

        cb_result = JS_UNDEFINED;
        if (r) return r < 0 ? JS_STEP_ABRUPT : r;
        s->compliant = out;
        STEP_GOTO(hdr->stage, FRAG_START, &s->tt.phase, NULL);
    }
    if (hdr->stage == FRAG_START) {
        lxb_dom_node_t *n = node_of(hdr->this_val);
        lxb_dom_element_t *el;
        JSValueConst val = s->compliant;
        const char *html;
        /* Set and filter HTML step 5, which is also the default of the innerHTML and outerHTML setters. */
        FragScriptingMode scripting = FRAG_SCRIPTING_INERT;

        /* The receiver check (Web IDL §3.7.6 "Attributes", §3.7.7 "Operations"). A ShadowRoot is a
           DocumentFragment and no Element. */
        if (on_shadow) {
            if (!shadow_root_is(n)) {
                JS_ThrowTypeError(ctx, "a ShadowRoot markup member was written on something that is not a "
                                       "shadow root");
                return JS_STEP_ABRUPT;
            }
        } else if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) {
            JS_ThrowTypeError(ctx, "an Element markup member was written on something that is not an element");
            return JS_STEP_ABRUPT;
        }
        /* Set and filter HTML steps 3 to 6, before step 7's parse. The declaration has converted the options. */
        if (filtered) {
            JSValueConst options = argc > 1 ? argv[1] : JS_UNDEFINED;

            /* Step 3: nothing is done for a `script`, HTML or SVG. For a ShadowRoot the context is its host. */
            lxb_dom_node_t *context = on_shadow ? lxb_dom_interface_node(shadow_root_host(n)) : n;

            if (safe && (context->ns == LXB_NS_HTML || context->ns == LXB_NS_SVG) &&
                lxb_html_tree_node_is(context, LXB_TAG_SCRIPT))
                return JS_STEP_DONE;
            /* Step 4: a `sanitizer` that is not one throws before the parse. */
            s->san_config = sanitizer_config_from_options(ctx, options, safe);
            if (JS_IsException(s->san_config)) { s->san_config = JS_UNDEFINED; return JS_STEP_ABRUPT; }
            s->sanitize = 1;
            s->safe = safe ? 1 : 0;
            /* Step 6. Only SetHTMLUnsafeOptions has `runScripts`. */
            if (idl_dict_bool(ctx, options, "runScripts")) {
                DCHECK(!safe, "§8.6.4 set and filter HTML step 6.1 asserts `safe` is false when "
                              "options[\"runScripts\"] is true, and a SAFE member reached it — SetHTMLOptions "
                              "has no `runScripts` member, so a true one here means a declaration listed a "
                              "dictionary member its own IDL line does not have");
                scripting = FRAG_SCRIPTING_FRAGMENT;
            }
        }
        el = n->type == LXB_DOM_NODE_TYPE_ELEMENT ? lxb_dom_interface_element(n) : NULL;
        if (magic == ELEMENT_SET_OUTER_HTML) {
            /* §8.5.6 steps 3 and 4: a null parent returns, and a Document throws. */
            if (!n->parent) return JS_STEP_DONE;                            /* step 3 */
            if (n->parent->type == LXB_DOM_NODE_TYPE_DOCUMENT) {            /* step 4 */
                JS_ThrowDOMException(ctx, "NoModificationAllowedError",
                                     "outerHTML on an element whose parent is a Document");
                return JS_STEP_ABRUPT;
            }
            /* Step 5: with a DocumentFragment for a parent the markup is parsed in a new `body`. That element
               is in no tree, and the machine destroys it. */
            if (node_is_document_fragment(n->parent)) {
                /* In the HTML namespace, whatever the document's type. */
                s->own_context = document_create_element_html(n->owner_document, "body", 4);
            } else {
                DCHECK(n->parent->type == LXB_DOM_NODE_TYPE_ELEMENT,
                       "§8.5.6 step 2 gave outerHTML a parent that is neither a Document (step 4's throw), a "
                       "DocumentFragment (step 5's body) nor an Element — DOM §4.2.3 admits no fourth kind of "
                       "parent, so this is a tree this engine built and the standard cannot describe");
            }
        }
        solve_html_sink(ctx, val);
        html = fragment_markup_cstr(ctx, val);
        if (!html) return JS_STEP_ABRUPT;
        {
            /* The children this write replaces: the parent's for outerHTML, a template's contents, and
               otherwise the receiver's. Unknown markup makes them a region (core/dom/unknown_markup.h) and
               known markup ends one. */
            lxb_dom_node_t *region = magic == ELEMENT_SET_OUTER_HTML ? n->parent : n;

            if (magic != ELEMENT_SET_OUTER_HTML && n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
                lxb_html_tree_node_is(n, LXB_TAG_TEMPLATE))
                region = &lxb_html_interface_template(n)->content->node;
            if (concolic_is(val)) unknown_markup_note(ctx, region, val);
            else unknown_markup_forget(ctx, region);
        }
        if (magic == ELEMENT_SET_OUTER_HTML) {
            /* §8.5.6 step 6, in the context of the parent, or of step 5's `body`. Step 7 replaces `this` in its
               real parent. */
            fragment_parse_begin(ctx, s, s->own_context ? s->own_context : lxb_dom_interface_element(n->parent),
                                 n, FRAG_INTO_REPLACE, html, /*allow_declarative*/ false, scripting);
        } else if (magic == SHADOW_ROOT_SET_INNER_HTML || magic == SHADOW_ROOT_SET_HTML_UNSAFE) {
            /* §13.4 "Parsing HTML fragments" step 2: a ShadowRoot's context is its host. */
            fragment_parse_begin(ctx, s, shadow_root_host(n), n, FRAG_INTO_REPLACE_ALL, html, filtered, scripting);
        } else {
            /* A template's contents are replaced and not its children; the context stays the template. */
            lxb_dom_node_t *target = n;
            if (lxb_html_tree_node_is(n, LXB_TAG_TEMPLATE)) {
                lxb_html_template_element_t *t = lxb_html_interface_template(n);
                DCHECK(t->content != NULL, "a <template> element in the tree has no content fragment — lexbor's "
                                           "template interface is what owns it, and §4.12.3 gives every "
                                           "template one");
                target = &t->content->node;
            }
            /* Set and filter HTML step 7 allows declarative shadow roots, and the innerHTML setter does not. */
            fragment_parse_begin(ctx, s, el, target, FRAG_INTO_REPLACE_ALL, html, filtered, scripting);
        }
        /* Chrome 155.0.8059.84: a nested svg in the markup gets no `load` event from setHTML, nor from
           setHTMLUnsafe with a second argument, even undefined. The count of arguments is therefore the page's
           own. */
        s->svg_load = !safe && !(unsafe && hdr->argc > 1);
        JS_FreeCString(ctx, html);
        hdr->stage = FRAG_FEED;
        return JS_STEP_YIELD;
    }
    return fragment_parse_step(ctx, hdr, s, cb_result, out_cb, out_argc);
}

static const char *const EL_SET_HTML_STEPS[] = {
    FRAG_STAGES(JS_STEP_STAGE_LABEL) FRAG_INSERT_STAGES(JS_STEP_STAGE_LABEL)
    FRAG_REPLACE_STAGES(JS_STEP_STAGE_LABEL) SANITIZE_STAGES(JS_STEP_STAGE_LABEL) NULL
};

static const IdlStepDecl EL_SET_HTML_STEP = { js_el_set_html, sizeof(FragmentParse),
                                              fragment_parse_visit, fragment_parse_release,
                                              "HTML §8.5.5/§8.5.6 innerHTML/outerHTML setter, §8.5.2 "
                                              "setHTMLUnsafe (over §8.6.4 set and filter HTML's set and filter HTML)",
                                              EL_SET_HTML_STEPS, .unforkable = fragment_parse_unforkable,
                                              .dropped = fragment_parse_release,
                                              .script_forbidden = fragment_parse_script_forbidden };

const IdlStepDecl *element_set_html_decl(void)
{
    return &EL_SET_HTML_STEP;
}

/* §8.5.2's `[CEReactions] undefined setHTMLUnsafe((TrustedHTML or DOMString) html, optional
   SetHTMLUnsafeOptions options = {})`, for Element and for ShadowRoot. The union has no
   [LegacyNullToEmptyString], so null is the markup "null". */
int element_declare_set_html_unsafe(JSContext *ctx, int magic)
{
    static const IdlArgType SET_HTML_UNSAFE_ARGS[2] = { IDL_STRING_UNLESS_IFACE, IDL_DICT };
    /* In lexicographical order (Web IDL §3.2.17 "Dictionary types"). `sanitizer` is `any` and is resolved by
       the body (sanitizer_config_from_options). */
    static const IdlDictMember SET_HTML_UNSAFE_OPTIONS[] = {
        { "runScripts", IDL_BOOLEAN, false, NULL, 0 },
        { "sanitizer",  IDL_ANY,     false, NULL, 0 },
    };
    int id;

    DCHECK(magic == ELEMENT_SET_HTML_UNSAFE || magic == SHADOW_ROOT_SET_HTML_UNSAFE,
           "setHTMLUnsafe was declared under a magic that is not one of the two interfaces that have it");
    id = idl_method_id_step(ctx, SET_HTML_UNSAFE_ARGS, 2, SET_HTML_UNSAFE_OPTIONS,
                            (int)(sizeof(SET_HTML_UNSAFE_OPTIONS) / sizeof(SET_HTML_UNSAFE_OPTIONS[0])),
                            &EL_SET_HTML_STEP, magic);
    idl_optional_from(1);
    idl_iface_brand(trusted_type_class(TRUSTED_TYPE_HTML));
    return id;
}

/* §8.5.2's `[CEReactions] undefined setHTML(DOMString html, optional SetHTMLOptions options = {})`, for Element
   and for ShadowRoot. SetHTMLOptions has no `runScripts`. */
int element_declare_set_html(JSContext *ctx, int magic)
{
    static const IdlArgType SET_HTML_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
    static const IdlDictMember SET_HTML_OPTIONS[] = {
        { "sanitizer", IDL_ANY, false, NULL, 0 },
    };
    int id;

    DCHECK(magic == ELEMENT_SET_HTML || magic == SHADOW_ROOT_SET_HTML,
           "setHTML was declared under a magic that is not one of the two interfaces that have it");
    id = idl_method_id_step(ctx, SET_HTML_ARGS, 2, SET_HTML_OPTIONS,
                            (int)(sizeof(SET_HTML_OPTIONS) / sizeof(SET_HTML_OPTIONS[0])),
                            &EL_SET_HTML_STEP, magic);
    idl_optional_from(1);
    return id;
}

/* The position of an adjacent insertion, compared ASCII case-insensitively. False with a SyntaxError pending
   for any other string. What an outside position requires of the parent differs between the members, so it is
   not asked here. */
static bool adjacent_where(JSContext *ctx, JSValueConst posv, int *pwhere, bool *poutside)
{
    const char *pos = JS_ToCString(ctx, posv);

    if (!pos) return false;
    if (!strcasecmp(pos, "beforebegin"))     { *pwhere = FRAG_INTO_BEFORE;      *poutside = true;  }
    else if (!strcasecmp(pos, "afterbegin")) { *pwhere = FRAG_INTO_FIRST_CHILD; *poutside = false; }
    else if (!strcasecmp(pos, "beforeend"))  { *pwhere = FRAG_INTO_CHILDREN;    *poutside = false; }
    else if (!strcasecmp(pos, "afterend"))   { *pwhere = FRAG_INTO_AFTER;       *poutside = true;  }
    else {
        JS_FreeCString(ctx, pos);
        JS_ThrowDOMException(ctx, "SyntaxError", "not one of the four adjacent positions");
        return false;
    }
    JS_FreeCString(ctx, pos);
    return true;
}

/* HTML §8.5.7 "The insertAdjacentHTML() method", a sink like innerHTML. */
static int js_el_insert_adjacent_html(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                      JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    FragmentParse *s = st;

    /* Only step 1's callback and the FRAG_SVG_LOAD stage make a request. */
    if (hdr->stage != FRAG_TRUSTED && hdr->stage != FRAG_SVG_LOAD) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    *presult = JS_UNDEFINED;

    if (hdr->stage == FRAG_TRUSTED) {
        /* Step 1, before the position is read. */
        JSValue out;
        int r = trusted_types_compliant_string_run(ctx, hdr, &s->tt, TRUSTED_TYPE_HTML,
                                                   argc > 1 ? argv[1] : JS_UNDEFINED, "Element insertAdjacentHTML",
                                                   cb_result, &out, out_cb, out_argc);

        cb_result = JS_UNDEFINED;
        if (r) return r < 0 ? JS_STEP_ABRUPT : r;
        s->compliant = out;
        STEP_GOTO(hdr->stage, FRAG_START, &s->tt.phase, NULL);
    }
    if (hdr->stage == FRAG_START) {
        lxb_dom_element_t *el = element_of_value(hdr->this_val);
        lxb_dom_node_t *n, *context;
        const char *html;
        int where;
        bool outside;

        DCHECK(el != NULL && argc >= 2, "insertAdjacentHTML ran on a receiver that is no Element, or short of "
                                        "its declared arguments — its declaration states idl_this_iface(element_is) and §3.6's arity");
        n = lxb_dom_interface_node(el);
        if (!adjacent_where(ctx, argv[0], &where, &outside)) return JS_STEP_ABRUPT;
        /* Step 3. The parent may be a DocumentFragment. */
        if (outside && (!n->parent || n->parent->type == LXB_DOM_NODE_TYPE_DOCUMENT)) {
            JS_ThrowDOMException(ctx, "NoModificationAllowedError",
                                 "insertAdjacentHTML at an outside position whose context is null or a Document");
            return JS_STEP_ABRUPT;
        }
        context = outside ? n->parent : n;                          /* a node, and not always an element */
        /* Step 4: a context that is not an Element, or is the `html` element of an HTML document, becomes a new
           `body`. A fragment parsed in `html` would get a `head` and a `body` of its own. */
        if (context->type != LXB_DOM_NODE_TYPE_ELEMENT ||
            (!document_is_xml_of(context->owner_document) &&
             context->ns == LXB_NS_HTML &&
             lxb_html_tree_node_is(context, LXB_TAG_HTML))) {
            /* In no tree, so the machine destroys it. */
            s->own_context = document_create_element_html(n->owner_document, "body", 4);
            context = lxb_dom_interface_node(s->own_context);
        }
        DCHECK(context->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "HTML §8.5.7 \"The insertAdjacentHTML() method\" step 4 left a context that is not an Element — "
               "its first arm is \"if context is not an Element\", so after step 4 the context is either the "
               "Element step 3 resolved or the `body` step 4 created, and HTML §13.4 \"Parsing HTML fragments\" "
               "step 2 reads the context element's local name and namespace to choose the tokenizer state");
        solve_html_sink(ctx, s->compliant);
        html = fragment_markup_cstr(ctx, s->compliant);
        if (!html) return JS_STEP_ABRUPT;
        if (concolic_is(s->compliant))   /* the context's children now include unknown markup */
            unknown_markup_note(ctx, lxb_dom_interface_node(context), s->compliant);
        /* Steps 5 and 6. The fragment is placed around `this` in its real parent, whatever step 4 made the
           context. Declarative shadow roots stay templates, and scripts are marked already started. */
        fragment_parse_begin(ctx, s, lxb_dom_interface_element(context), n, where, html,
                             /*allow_declarative*/ false, FRAG_SCRIPTING_INERT);
        JS_FreeCString(ctx, html);
        hdr->stage = FRAG_FEED;
        return JS_STEP_YIELD;
    }
    return fragment_parse_step(ctx, hdr, s, cb_result, out_cb, out_argc);
}

static const char *const EL_ADJACENT_HTML_STEPS[] = {
    FRAG_STAGES(JS_STEP_STAGE_LABEL) FRAG_INSERT_STAGES(JS_STEP_STAGE_LABEL) NULL
};

static const IdlStepDecl EL_ADJACENT_HTML_STEP = {
    js_el_insert_adjacent_html, sizeof(FragmentParse), fragment_parse_visit, fragment_parse_release,
    "HTML §8.5.7 Element.insertAdjacentHTML", EL_ADJACENT_HTML_STEPS, .unforkable = fragment_parse_unforkable,
    .dropped = fragment_parse_release,
    .script_forbidden = fragment_parse_script_forbidden
};

/* DOM §4.9 insertAdjacentElement (magic 1) and insertAdjacentText (magic 2): insert adjacent, which is one
   pre-insert.

   Named residual. Not covered: an unknown position in either, and unknown `data` in insertAdjacentText, both
   read as bytes. Next diff builds: a Text node of the unknown's shape, as core/dom/node.c makes one, and a fork
   over the four positions and the SyntaxError. Absence shows as: `el.insertAdjacentText("beforeend",
   <unknown>)` failing js_force_tostring's assert. */
#define EL_ADJACENT_STAGES(X) \
    X(ADJ_START,  "DOM §4.9 insertAdjacentElement / insertAdjacentText (where; the Text node; insert adjacent's " \
                  "parent is null: return null)") \
    NODE_INSERT_ALGO_STAGES(X, ADJ_IN, "DOM §4.9 insert adjacent → DOM §4.2.3 pre-insert step 4") \
    X(ADJ_RETURN, "DOM §4.9 insertAdjacentElement / insertAdjacentText (return)")
enum { IDL_STEP_STAGE_BASE(EL_ADJACENT_STAGES) EL_ADJACENT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const EL_ADJACENT_STEPS[] = { EL_ADJACENT_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void el_adjacent_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    node_insert_visit(ctx, st, v);
}

static const char *el_adjacent_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_insert_script_forbidden(stage, ADJ_IN_TAKE);
}

static int js_el_insert_adjacent(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                 JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeInsertState *s = st;
    int magic = idl_step_magic(hdr);

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(EL_ADJACENT_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(ADJ_START);
    {
        lxb_dom_element_t *el = element_of_value(hdr->this_val);
        lxb_dom_node_t *n, *added, *ref, *into;
        int where;
        bool outside;

        DCHECK(el != NULL, "insertAdjacentElement/Text ran on a receiver that is no Element — its declaration states idl_this_iface(element_is)");
        DCHECK(argc == 2, "insertAdjacentElement/Text reached its body without its two declared arguments");
        n = lxb_dom_interface_node(el);
        if (!adjacent_where(ctx, argv[0], &where, &outside)) return JS_STEP_ABRUPT;
        if (magic == 1) {
            added = node_of(argv[1]);
            DCHECK(added != NULL && added->type == LXB_DOM_NODE_TYPE_ELEMENT,
                   "insertAdjacentElement's `element` reached its body as something that is not an element — "
                   "the declaration brands it, so §3.2.15 owes the TypeError before step 1");
        } else {
            const char *str;
            size_t slen = 0;
            lxb_dom_text_t *t;

            str = JS_ToCStringLen(ctx, &slen, argv[1]);
            if (!str) return JS_STEP_ABRUPT;
            t = lxb_dom_document_create_text_node(n->owner_document, (const lxb_char_t *)str, slen);
            JS_FreeCString(ctx, str);
            CHECK(t != NULL, "insertAdjacentText could not create its Text node");
            added = lxb_dom_interface_node(t);
            dom_cow_note_created(added);   /* the flow's delta owns it */
        }
        switch (where) {                    /* insert adjacent */
        case FRAG_INTO_BEFORE:      into = n->parent; ref = n;               break;
        case FRAG_INTO_AFTER:       into = n->parent; ref = n->next;         break;
        case FRAG_INTO_FIRST_CHILD: into = n;         ref = n->first_child;  break;
        case FRAG_INTO_CHILDREN:    into = n;         ref = NULL;            break;
        default: DFAIL("insertAdjacent ran with a position adjacent_where does not produce");
                 return JS_STEP_ABRUPT;
        }
        /* A null parent: insertAdjacentElement returns null, and insertAdjacentText's return type is undefined. */
        if (!into) { *presult = magic == 1 ? JS_NULL : JS_UNDEFINED; return JS_STEP_DONE; }
        if (!node_pre_insert_start(ctx, hdr, s, added, into, ref, ADJ_IN_TAKE, ADJ_RETURN)) return JS_STEP_ABRUPT;
        return JS_STEP_YIELD;
    }

    NODE_INSERT_ALGO_STAGES(JS_STEP_STAGE_ARM, ADJ_IN, "")
    return node_insert_run(ctx, hdr, s, ADJ_IN_TAKE);

    STEP_ARM(ADJ_RETURN);
    /* insertAdjacentElement returns the element */
    if (magic == 1) *presult = JS_DupValue(ctx, argv[1]);
    return JS_STEP_DONE;
}

static const IdlStepDecl EL_ADJACENT_STEP = {
    js_el_insert_adjacent, sizeof(NodeInsertState), el_adjacent_visit, NULL,
    "DOM §4.9 Element.insertAdjacentElement and insertAdjacentText (over §4.2.3 pre-insert)", EL_ADJACENT_STEPS,
    .script_forbidden = el_adjacent_script_forbidden
};

/* DOM §4.9 removeAttribute (magic 0), hasAttribute (1) and toggleAttribute's steps after the first (2). */
static JSValue js_el_attr_op(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    const char *name;
    bool present;
    JSValue r;

    DCHECK(el != NULL && argc >= 1,
           "an Element operation ran on a receiver that implements no Element, or short of its declared "
           "arguments — its declaration states idl_this_iface(element_is) and §3.6's arity");
    name = concolic_name_cstr(ctx, argv[0]);   /* An unknown name stands as its shape. */
    if (!name) return JS_EXCEPTION;
    /* By qualified name, with the name lowercased for an HTML element. */
    present = lxb_dom_element_has_attribute(el, (const lxb_char_t *)name, strlen(name));
    switch (magic) {
    case 0:
        dom_cow_remove_attribute(el, name);   /* an unknown value goes with the attribute */
        r = JS_UNDEFINED;
        break;
    case 1:
        r = JS_NewBool(ctx, present);
        break;
    default:
        /* Without `force` it flips. */
        DCHECK(magic == 2, "an attribute operation was declared with a magic this file does not name");
        {
            bool want = (argc > 1 && !JS_IsUndefined(argv[1])) ? JS_ToBool(ctx, argv[1]) : !present;
            if (want) dom_cow_set_attribute(el, name, "", 0, JS_UNDEFINED);
            else dom_cow_remove_attribute(el, name);
            r = JS_NewBool(ctx, want);
        }
        break;
    }
    JS_FreeCString(ctx, name);
    return r;
}

/* DOM §4.9 toggleAttribute(qualifiedName, force), a step machine because step 1 has two outcomes over an
   unknown name and forks. The valid arm toggles the attribute named by the unknown's shape. */
#define TOG_ALGORITHM "DOM §4.9 Interface Element toggleAttribute(qualifiedName, force)"
#define TOG_STAGES(X) X(TOG_TOGGLE, TOG_ALGORITHM " (steps 1-5)")
enum { IDL_STEP_STAGE_BASE(TOG_STAGES) TOG_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const TOG_STEPS[] = { TOG_STAGES(JS_STEP_STAGE_LABEL) NULL };
#define TOG_NAME_OP "DOM §4.9 toggleAttribute step 1 (qualifiedName is a valid attribute local name)"

typedef struct { int unused; } TogState;   /* owns nothing: the fork's request is on the header */
static void tog_visit(JSContext *ctx, void *state, JSStepVisit *v) { (void)ctx; (void)state; (void)v; }

static int js_el_toggle_attribute_step(JSContext *ctx, JSStepHdr *hdr, void *state, int argc,
                                       JSValueConst *argv, JSValue cb_result, JSValue *presult,
                                       JSValue **out_cb, int *out_argc)
{
    JSValue r;

    (void)state; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* no request here delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == TOG_TOGGLE, "toggleAttribute resumed into a stage its declaration does not have");
    DCHECK(argc >= 1, "toggleAttribute reached its body without its required qualifiedName");
    if (concolic_is(argv[0])) {
        JSValue ex = concolic_example(ctx, argv[0]);
        int real = JS_IsString(ex) ? el_name_real(ctx, ex, dom_valid_attribute_local_name)
                                   : JS_OUTCOME_REAL_UNSTATED;
        int rc, arm = 0;

        JS_FreeValue(ctx, ex);
        rc = step_fork_run(ctx, hdr, argv[0], TOG_NAME_OP, 2, real, &arm);
        if (rc)
            return rc;
        DCHECKF(arm == 0 || arm == 1, "toggleAttribute's step 1 fork answered completion %d", arm);
        if (arm == 1) {
            JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                 "toggleAttribute was given a name that is not a valid attribute local name");
            return JS_STEP_ABRUPT;
        }
    } else {
        size_t len = 0;
        const char *b = JS_ToCStringLen(ctx, &len, argv[0]);
        bool ok;

        if (!b) return JS_STEP_ABRUPT;
        ok = dom_valid_attribute_local_name(b, len);                   /* step 1 */
        JS_FreeCString(ctx, b);
        if (!ok) {
            JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                 "toggleAttribute was given a name that is not a valid attribute local name");
            return JS_STEP_ABRUPT;
        }
    }
    r = js_el_attr_op(ctx, hdr->this_val, argc, argv, 2);
    if (JS_IsException(r))
        return JS_STEP_ABRUPT;
    *presult = r;
    return JS_STEP_DONE;
}

static const IdlStepDecl TOG_DECL = {
    js_el_toggle_attribute_step, sizeof(TogState), tog_visit, NULL, TOG_ALGORITHM, TOG_STEPS, 0, NULL
};

/* DOM §4.9 getAttributeNS (magic 0), hasAttributeNS (1), getAttributeNodeNS (2) and removeAttributeNS (3): the
   attribute with this namespace and local name. No name is lowercased. */
static JSValue js_el_attr_ns_op(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    const char *ns, *local;
    lxb_dom_attr_t *a;
    JSValue r;

    DCHECK(el != NULL && argc >= 2,
           "an Element operation ran on a receiver that implements no Element, or short of its declared "
           "arguments — its declaration states idl_this_iface(element_is) and §3.6's arity");
    /* The empty string is the null namespace. */
    ns = JS_IsNull(argv[0]) ? NULL : JS_ToCString(ctx, argv[0]);
    if (ns && !ns[0]) { JS_FreeCString(ctx, ns); ns = NULL; }
    local = concolic_name_cstr(ctx, argv[1]);   /* an unknown name stands as its shape */
    if (!local) { if (ns) JS_FreeCString(ctx, ns); return JS_EXCEPTION; }
    a = dom_attr_get_ns(el, ns, local);
    switch (magic) {
    case 0: {
        /* The attribute's unknown value comes first. */
        JSValue t = dom_cow_attr_taint_ns(el, ns, local);
        if (!JS_IsUndefined(t)) { r = JS_DupValue(ctx, t); break; }   /* borrowed */
        {
            size_t vl = 0;
            const lxb_char_t *v = a ? lxb_dom_attr_value(a, &vl) : NULL;
            r = a ? JS_NewStringLen(ctx, (const char *)(v ? v : (const lxb_char_t *)""), v ? vl : 0) : JS_NULL;
        }
        break;
    }
    case 1:
        r = JS_NewBool(ctx, a != NULL);
        break;
    case 2:
        r = a ? node_wrap(ctx, lxb_dom_interface_node(a)) : JS_NULL;
        break;
    default:
        DCHECK(magic == 3, "a namespace-keyed attribute operation was declared with a magic this file does not name");
        dom_cow_remove_attribute_ns(el, ns, local);   /* does nothing for no such attribute */
        r = JS_UNDEFINED;
        break;
    }
    JS_FreeCString(ctx, local);
    if (ns) JS_FreeCString(ctx, ns);
    return r;
}

/* DOM §4.9 hasAttributes (magic 0) and getAttributeNames (1). */
static JSValue js_el_attr_list(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    lxb_dom_attr_t *at;
    JSValue arr;
    uint32_t i = 0;

    (void)argc; (void)argv;
    DCHECK(el != NULL,
           "an Element operation ran on a receiver that implements no Element, or short of its declared "
           "arguments — its declaration states idl_this_iface(element_is) and §3.6's arity");
    if (magic == 0)
        return JS_NewBool(ctx, el->first_attr != NULL);
    DCHECK(magic == 1, "an attribute-list read was declared with a magic this file does not name");
    arr = JS_NewArray(ctx);
    for (at = el->first_attr; at; at = at->next) {
        size_t n = 0;
        const lxb_char_t *k = lxb_dom_attr_qualified_name(at, &n);
        if (k) JS_DefinePropertyValueUint32(ctx, arr, i++, JS_NewStringLen(ctx, (const char *)k, n), JS_PROP_C_W_E);
    }
    return arr;
}

/* DOM §4.9 localName (magic 0), prefix (1) and namespaceURI (2). */
static JSValue js_el_name_part(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    size_t n = 0;
    const lxb_char_t *v;

    DCHECK(el != NULL, "an Element name attribute ran on a receiver that implements no Element — reaching the "
                       "body means idl_install_accessor_this did not brand the receiver");
    switch (magic) {
    case 0: v = lxb_dom_element_local_name(el, &n); break;
    case 1: v = (const lxb_char_t *)element_prefix(el, &n); break;
    default:
        DCHECK(magic == 2, "an element name part was declared with a magic this file does not name");
        v = lxb_ns_by_id(lxb_dom_interface_node(el)->owner_document->ns,
                         lxb_dom_interface_node(el)->ns, &n);
        break;
    }
    if (!v || !n) return magic == 0 ? JS_NewStringLen(ctx, "", 0) : JS_NULL;
    return JS_NewStringLen(ctx, (const char *)v, n);
}

/* HTML §2.6.1 "Reflecting content attributes in IDL attributes": every declared reflection of the agent. Each
   interface declares its own with element_declare_reflections and keeps their base index, and a member's magic
   is its index here. A reflection has two names, the property's and the content attribute's. */
static ElReflect g_reflect[512];
static int       g_reflect_set[512];   /* each entry's setter id */
static int       g_reflect_n;

/* §2.6.1's getter for a reflected USVString that is a URL, over a value that is present. Takes ownership of
   `raw`.

   The base is that of the element's node document, which need not be the running realm's document. When the
   parse fails the answer is the attribute's value, converted to a scalar value string.

   An unknown value stays unknown: its example is parsed, and the result is derived from it under `member`,
   which tells one reflection's derivation from another's. */
JSValue element_reflect_url_get(JSContext *ctx, lxb_dom_element_t *el, JSValue raw, const char *member)
{
    JSValue concrete = concolic_is(raw) ? concolic_example(ctx, raw) : JS_DupValue(ctx, raw);
    UrlRecord u;
    const char *s;
    size_t len = 0;
    char *ser = NULL;
    bool parsed;
    JSValue out;

    /* An unknown with no example has nothing to parse. */
    if (!JS_IsString(concrete)) { JS_FreeValue(ctx, concrete); return raw; }
    s = JS_ToCStringLen(ctx, &len, concrete);
    JS_FreeValue(ctx, concrete);
    if (!s) { JS_FreeValue(ctx, raw); return JS_EXCEPTION; }

    parsed = html_encoding_parse_url_of(lxb_dom_interface_node(el)->owner_document, s, len, &u);
    if (parsed) {
        ser = url_serialize(&u, false);
        CHECK(ser != NULL, "§2.6.1: a parsed URL could not be serialized — an allocation failure, and a "
                           "reflection that answered the raw value instead would report a relative URL as "
                           "the absolute one the page is about to fetch");
    }
    url_record_free(&u);   /* a failed parse leaves a partial record */
    JS_FreeCString(ctx, s);

    /* Step 3. An unknown is returned as it is. */
    if (!parsed) return concolic_is(raw) ? raw : JS_ToScalarValueString(ctx, raw);

    out = JS_NewString(ctx, ser);
    free(ser);
    if (concolic_is(raw))
        out = concolic_builtin_hook(ctx, raw, member, out);   /* consumes `out` */
    JS_FreeValue(ctx, raw);
    return out;
}

/* §2.6.1's number for a reflected `unsigned long`, over an attribute's bytes, or NULL for an absent attribute.
   A value that parses and is out of range goes to the nearer end when the member has a [ReflectRange]. One that
   does not parse is the default, or the minimum. Digits too long for an integer type are above the maximum and
   no parse error.

   Exported because the element's bytes also mean this number to layout, as for a canvas's natural width. */
long long element_reflect_ulong_value(const char *s, size_t len, long long dflt, bool has_dflt,
                                      long long rmin, long long rmax, bool has_range)
{
    long long minimum = has_range ? rmin : 0;
    long long maximum = has_range ? rmax : 2147483647LL;
    HtmlInteger n;
    bool ok = s != NULL && html_parse_non_negative_integer(s, len, &n);

    DCHECK(!has_range || rmin <= rmax,
           "a [ReflectRange] was declared with its ends swapped — §2.6.2's list is (clampedMin, clampedMax) in "
           "that order, and a reversed pair clamps every value to the smaller end");
    if (ok && !n.overflow && n.value >= minimum && n.value <= maximum) return n.value;
    if (ok && has_range) return (!n.overflow && n.value < minimum) ? minimum : maximum;
    return has_dflt ? dflt : minimum;
}

/* The three kinds of `unsigned long`. */
static bool reflect_is_ulong(int kind)
{
    return kind == REFLECT_ULONG || kind == REFLECT_ULONG_POSITIVE || kind == REFLECT_ULONG_POSITIVE_FALLBACK;
}

/* The two kinds of `long`. */
static bool reflect_is_long(int kind)
{
    return kind == REFLECT_LONG || kind == REFLECT_LONG_NON_NEGATIVE;
}

static JSValue el_reflect_ulong(JSContext *ctx, const ElReflect *r, JSValue raw)
{
    JSValue concrete = concolic_is(raw) ? concolic_example(ctx, raw) : JS_DupValue(ctx, raw);
    long long answer;
    const char *s = NULL;
    size_t len = 0;

    DCHECK(reflect_is_ulong(r->kind), "el_reflect_ulong was handed a row of another kind");
    if (JS_IsString(concrete)) {
        s = JS_ToCStringLen(ctx, &len, concrete);
        if (!s) { JS_FreeValue(ctx, concrete); JS_FreeValue(ctx, raw); return JS_EXCEPTION; }
    }
    JS_FreeValue(ctx, concrete);

    answer = element_reflect_ulong_value(s, len, r->dflt, r->has_dflt, r->rmin, r->rmax, r->has_range);
    /* "Let minimum be 1 if the reflected IDL attribute is limited to only positive numbers (with fallback or not)":
       a zero is under it and takes the default, or 1. */
    if (r->kind != REFLECT_ULONG && answer == 0) answer = r->has_dflt ? r->dflt : 1;
    if (s) JS_FreeCString(ctx, s);

    {
        JSValue out = JS_NewInt64(ctx, answer);

        if (concolic_is(raw)) out = concolic_builtin_hook(ctx, raw, r->idl, out);
        JS_FreeValue(ctx, raw);
        return out;
    }
}

/* §2.6.1's number for a reflected `long`, over an attribute's bytes, or NULL for an absent attribute. An absent
   value, one that does not parse and one out of the range of a `long` all give the default, or 0. */
static long long el_reflect_long_value(const char *s, size_t len, long long dflt, bool has_dflt)
{
    HtmlInteger n;

    /* `overflow` first: `value` means nothing when it is set. The bounds are Web IDL §3.2.4.5 "long"'s. */
    if (s != NULL && html_parse_integer(s, len, &n) && !n.overflow &&
        n.value >= -2147483648LL && n.value <= 2147483647LL)
        return n.value;
    return has_dflt ? dflt : 0;
}

/* The same for a `long` limited to only non-negative numbers: the rules for parsing non-negative integers, or −1. */
static long long el_reflect_non_negative_value(const char *s, size_t len)
{
    HtmlInteger n;

    if (s != NULL && html_parse_non_negative_integer(s, len, &n) && !n.overflow && n.value <= 2147483647LL)
        return n.value;
    return -1;
}

static JSValue el_reflect_long(JSContext *ctx, const ElReflect *r, JSValue raw)
{
    JSValue concrete = concolic_is(raw) ? concolic_example(ctx, raw) : JS_DupValue(ctx, raw);
    long long answer;
    const char *s = NULL;
    size_t len = 0;

    DCHECK(reflect_is_long(r->kind), "el_reflect_long was handed a row of another kind");
    if (JS_IsString(concrete)) {
        s = JS_ToCStringLen(ctx, &len, concrete);
        if (!s) { JS_FreeValue(ctx, concrete); JS_FreeValue(ctx, raw); return JS_EXCEPTION; }
    }
    JS_FreeValue(ctx, concrete);

    answer = r->kind == REFLECT_LONG ? el_reflect_long_value(s, len, r->dflt, r->has_dflt)
                                     : el_reflect_non_negative_value(s, len);
    if (s) JS_FreeCString(ctx, s);

    {
        /* The default is in range too, which element_declare_reflections asserts. */
        JSValue out = JS_NewInt32(ctx, (int32_t)answer);

        if (concolic_is(raw)) out = concolic_builtin_hook(ctx, raw, r->idl, out);
        JS_FreeValue(ctx, raw);
        return out;
    }
}

/* §2.6.1's getter for a member limited to only known values: the canonical keyword of the attribute's state
   (§2.3.3 "Keywords and enumerated attributes"), or the empty string (null for a `DOMString?`) for a state with
   no keyword.

   Named residual. Not covered: an attribute whose value is unknown. Its bytes are a shape that matches no
   keyword, so the answer is the invalid value default's in every world. Next diff builds: a fork over the
   attribute's states. Absence shows as: `img.crossOrigin = <unknown>; img.crossOrigin === "use-credentials"`
   never being true. */
static JSValue el_reflect_enum(JSContext *ctx, lxb_dom_element_t *el, const ElReflect *r)
{
    int state;

    DCHECK(r->kind == REFLECT_ENUM || r->kind == REFLECT_ENUM_NULLABLE,
           "el_reflect_enum was handed a row of another kind");
    DCHECK(r->en != NULL,
           "§2.6.1's limited-to-only-known-values getter ran for a row with no §2.3.3 attribute definition — "
           "element_declare_reflections asserts that pairing at the declaration, so reaching it here is a "
           "registry entry that was written past rather than a table that was mis-declared");
    state = enumerated_attribute_state(el, r->attr, r->en->keywords,
                                       r->en->missing, r->en->empty, r->en->invalid);
    if (!enumerated_attribute_state_has_keyword(r->en->keywords, state))
        return r->kind == REFLECT_ENUM_NULLABLE ? JS_NULL : JS_NewStringLen(ctx, "", 0);
    return JS_NewString(ctx, enumerated_attribute_canonical_keyword(r->en->keywords, state));
}

static JSValue js_el_reflect_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    JSValue nv, r;

    DCHECK(magic >= 0 && magic < g_reflect_n,
           "a reflected property was declared with a magic the registry does not name");
    if (!el) return g_reflect[magic].kind == REFLECT_BOOL ? JS_FALSE
                  : g_reflect[magic].kind == REFLECT_STRING_NULLABLE ? JS_NULL
                  : g_reflect[magic].kind == REFLECT_ENUM_NULLABLE ? JS_NULL
                  : reflect_is_ulong(g_reflect[magic].kind)
                    ? el_reflect_ulong(ctx, &g_reflect[magic], JS_NULL)
                  : reflect_is_long(g_reflect[magic].kind)
                    ? el_reflect_long(ctx, &g_reflect[magic], JS_NULL)
                  : JS_NewStringLen(ctx, "", 0);
    /* A boolean reflection is the attribute's presence. */
    if (g_reflect[magic].kind == REFLECT_BOOL)
        return JS_NewBool(ctx, lxb_dom_element_has_attribute(el, (const lxb_char_t *)g_reflect[magic].attr,
                                                             strlen(g_reflect[magic].attr)));
    /* An enumerated attribute's state is asked of the element, because "" does not tell an empty attribute from
       an absent one. */
    if (g_reflect[magic].kind == REFLECT_ENUM || g_reflect[magic].kind == REFLECT_ENUM_NULLABLE)
        return el_reflect_enum(ctx, el, &g_reflect[magic]);
    nv = JS_NewString(ctx, g_reflect[magic].attr);
    r = js_el_get_attribute(ctx, this_val, 1, (JSValueConst *)&nv, 0);   /* the name is the engine's own */
    JS_FreeValue(ctx, nv);
    /* The integer kinds take an absent attribute too: their steps have no early return for one. */
    if (reflect_is_ulong(g_reflect[magic].kind))
        return el_reflect_ulong(ctx, &g_reflect[magic], r);
    if (reflect_is_long(g_reflect[magic].kind))
        return el_reflect_long(ctx, &g_reflect[magic], r);
    if (!JS_IsNull(r))
        return g_reflect[magic].kind == REFLECT_URL ? element_reflect_url_get(ctx, el, r, g_reflect[magic].idl) : r;
    /* Absent. */
    return g_reflect[magic].kind == REFLECT_STRING_NULLABLE ? JS_NULL : JS_NewStringLen(ctx, "", 0);
}

/* Whether Trusted Types §3.10 "Get Trusted Type data for attribute" has a row for the attribute on some element: its
   table is of elements and attributes, not of members, and one declaration serves several interfaces. */
static bool reflect_is_sink(const ElReflect *f)
{
    return !strcmp(f->attr, "src") || !strcmp(f->attr, "srcdoc");
}

static JSValue js_el_reflect_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    JSValue verified;

    DCHECK(magic >= 0 && magic < g_reflect_n,
           "a reflected property was declared with a magic the registry does not name");
    if (g_reflect[magic].kind == REFLECT_BOOL) {
        if (!el) return JS_UNDEFINED;
        /* True sets the empty string, and false removes the attribute. */
        if (JS_ToBool(ctx, val)) dom_cow_set_attribute(el, g_reflect[magic].attr, "", 0, JS_UNDEFINED);
        else dom_cow_remove_attribute(el, g_reflect[magic].attr);
        return JS_UNDEFINED;
    }
    if (!el) return JS_UNDEFINED;
    /* §2.6.1's `DOMString?` setter: null deletes the attribute. The conversion made null of undefined. */
    if ((g_reflect[magic].kind == REFLECT_STRING_NULLABLE ||
         g_reflect[magic].kind == REFLECT_ENUM_NULLABLE) && JS_IsNull(val)) {
        dom_cow_remove_attribute(el, g_reflect[magic].attr);
        return JS_UNDEFINED;
    }
    /* §2.6.1's integer setters. An `unsigned long` above 2147483647 becomes the default, or 0; the range is the
       getter's concern. Both write the shortest decimal string of the number.

       An unknown is converted through its example, and the string is derived from the unknown. The attribute is
       written in every world, so nothing forks. With no example the attribute holds the unknown itself. */
    if (reflect_is_ulong(g_reflect[magic].kind) || reflect_is_long(g_reflect[magic].kind)) {
        bool is_ulong = reflect_is_ulong(g_reflect[magic].kind);
        double given;
        long long newValue;

        if (!idl_number_of(ctx, is_ulong ? IDL_UNSIGNED_LONG : IDL_LONG, val, &given)) {
            el_set_attribute_internal(ctx, this_val, g_reflect[magic].attr, val);
            return JS_UNDEFINED;
        }
        newValue = (long long)given;
        if ((g_reflect[magic].kind == REFLECT_LONG_NON_NEGATIVE && newValue < 0) ||
            (g_reflect[magic].kind == REFLECT_ULONG_POSITIVE && newValue == 0))
            return JS_ThrowDOMException(ctx, "IndexSizeError", "Failed to set the '%s' property: %s.",
                                        g_reflect[magic].idl,
                                        is_ulong ? "the value provided is 0, which is an invalid size"
                                                 : "the value provided is negative");
        if (g_reflect[magic].kind == REFLECT_ULONG_POSITIVE_FALLBACK && newValue == 0)
            newValue = g_reflect[magic].has_dflt ? g_reflect[magic].dflt : 1;
        if (is_ulong && !(newValue >= 0 && newValue <= 2147483647LL))
            newValue = g_reflect[magic].has_dflt ? g_reflect[magic].dflt : 0;
        verified = JS_ToString(ctx, JS_NewInt64(ctx, newValue));
        if (JS_IsException(verified)) return JS_EXCEPTION;
        if (concolic_is(val)) verified = concolic_builtin_hook(ctx, val, g_reflect[magic].idl, verified);
        el_set_attribute_internal(ctx, this_val, g_reflect[magic].attr, verified);
        JS_FreeValue(ctx, verified);
        return JS_UNDEFINED;
    }
    DCHECKF(!reflect_is_sink(&g_reflect[magic]), "the reflected `%s` is a Trusted Types sink on some element and was "
                                                 "set by the setter that cannot run its request", g_reflect[magic].idl);
    el_set_attribute_internal(ctx, this_val, g_reflect[magic].attr, val);
    return JS_UNDEFINED;
}

/* The reflected setter of an attribute that is a Trusted Types sink on some element, a step machine because the
   sink's default policy is the page's code. */
#define REFLECT_SINK_STAGES(X) \
    X(RSINK_TRUSTED, "HTML §2.6.1 the reflected setter, over the value Trusted Types §3.9 get Trusted Type compliant " \
                     "attribute value answers")
enum { IDL_STEP_STAGE_BASE(REFLECT_SINK_STAGES) REFLECT_SINK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const REFLECT_SINK_STEPS[] = { REFLECT_SINK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { TrustedTypesCompliantRun tt; } ReflectSinkState;

static void reflect_sink_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    trusted_types_compliant_run_visit(ctx, &((ReflectSinkState *)st)->tt, v);
}

static int js_el_reflect_sink_set(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                  JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    const ElReflect *f = &g_reflect[idl_step_magic(hdr)];
    lxb_dom_element_t *el = element_of_value(hdr->this_val);
    char nsbuf[128], lobuf[64];
    const char *ns, *local;
    JSValue out, given;
    int r;

    DCHECK(argc == 1, "a reflected setter reached its body without its converted value");
    DCHECK(hdr->stage == RSINK_TRUSTED, "a reflected sink's setter resumed into a stage it does not have");
    *presult = JS_UNDEFINED;
    if (!el) { JS_FreeValue(ctx, cb_result); return JS_STEP_DONE; }
    element_ns_and_local(el, &ns, &local, nsbuf, sizeof(nsbuf), lobuf, sizeof(lobuf));
    /* The union's string member is `src`'s USVString. */
    given = f->kind == REFLECT_URL && JS_IsString(argv[0]) ? JS_ToScalarValueString(ctx, JS_DupValue(ctx, argv[0]))
                                                           : JS_DupValue(ctx, argv[0]);
    CHECK(!JS_IsException(given), "a reflected setter could not convert its string");
    r = trusted_types_compliant_attribute_value_run(ctx, hdr, &((ReflectSinkState *)st)->tt, ns, local, NULL, f->attr,
                                                    given, cb_result, &out, out_cb, out_argc);
    JS_FreeValue(ctx, given);
    if (r) return r < 0 ? JS_STEP_ABRUPT : r;
    el_set_attribute_internal(ctx, hdr->this_val, f->attr, out);
    JS_FreeValue(ctx, out);
    return JS_STEP_DONE;
}

static const IdlStepDecl REFLECT_SINK_STEP = {
    js_el_reflect_sink_set, sizeof(ReflectSinkState), reflect_sink_visit, NULL,
    "HTML §2.6.1 a reflected attribute's setter, for a Trusted Types sink", REFLECT_SINK_STEPS
};

/* An element's content attribute, for a component that is not a plain reflection. An attribute can hold an
   unknown, so the value pair is the primitive, and element_attr_get below asserts that it does not lose one. A
   write is captured in the flow's delta. */
JSValue element_attr_get_value(JSContext *ctx, JSValueConst el, const char *name)
{
    JSValue nv = JS_NewString(ctx, name);
    JSValue r = js_el_get_attribute(ctx, el, 1, (JSValueConst *)&nv, 0);

    JS_FreeValue(ctx, nv);
    return r;
}

void element_attr_set_value(JSContext *ctx, JSValueConst el, const char *name, JSValueConst value)
{
    el_set_attribute_internal(ctx, el, name, value);
}

char *element_attr_get(JSContext *ctx, JSValueConst el, const char *name)
{
    JSValue r = element_attr_get_value(ctx, el, name);
    char *out = NULL;

    /* Bytes cannot carry an unknown, and a release build's ToString of one throws. A caller that can meet one
       reads element_attr_get_value. */
    DCHECK(!concolic_is(r),
           "an attribute holding unknown external input was read through the BYTES accessor — the source "
           "identity and the constraint domain are taken off the triple here and only the example survives, "
           "so the sink this feeds reads as clean. Read it with element_attr_get_value and carry the value");
    if (!JS_IsNull(r) && !JS_IsException(r)) {
        const char *c = JS_ToCString(ctx, r);
        if (c) { out = reclaim_strdup(c); JS_FreeCString(ctx, c); }
    }
    JS_FreeValue(ctx, r);
    return out;
}

bool element_attr_present(JSContext *ctx, JSValueConst el, const char *name)
{
    JSValue r = element_attr_get_value(ctx, el, name);
    bool present = !JS_IsNull(r);

    CHECK(!JS_IsException(r), "DOM §4.9: an attribute's presence could not be read — getAttribute over a "
                              "name this engine spelled throws only on an allocation failure");
    JS_FreeValue(ctx, r);
    return present;
}

void element_attr_set(JSContext *ctx, JSValueConst el, const char *name, const char *value)
{
    JSValue v = JS_NewString(ctx, value ? value : "");

    element_attr_set_value(ctx, el, name, v);
    JS_FreeValue(ctx, v);
}

/* §2.6.1's getter for a reflected `double`. An unknown is parsed through its example and the number derived
   from it. A value that parses to zero or less is no parse error: it is the answer unless the member is limited
   to positive numbers. */
JSValue element_reflect_double_get(JSContext *ctx, JSValueConst el, const char *attr, const char *member,
                                   bool positive_only, bool has_dflt, double dflt)
{
    JSValue raw = element_attr_get_value(ctx, el, attr);
    JSValue concrete = concolic_is(raw) ? concolic_example(ctx, raw) : JS_DupValue(ctx, raw);
    double parsed = 0, answer;
    bool ok = false;

    DCHECK(member != NULL,
           "§2.6.1's double getter was asked without naming the MEMBER it answers — the name is what tells two "
           "derivations from one attribute apart, and it is the operation concolic_builtin_hook composes");
    if (JS_IsString(concrete)) {
        size_t len = 0;
        const char *s = JS_ToCStringLen(ctx, &len, concrete);

        if (!s) { JS_FreeValue(ctx, concrete); JS_FreeValue(ctx, raw); return JS_EXCEPTION; }
        ok = html_parse_floating_point(s, len, &parsed, NULL);
        JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, concrete);

    /* In §2.6.1's order. */
    if (ok && parsed > 0) answer = parsed;
    else if (ok && !positive_only) answer = parsed;
    else if (has_dflt) answer = dflt;
    else answer = 0;

    {
        JSValue out = JS_NewFloat64(ctx, answer);

        if (concolic_is(raw)) out = concolic_builtin_hook(ctx, raw, member, out);
        JS_FreeValue(ctx, raw);
        return out;
    }
}

/* §2.6.1's setter for a reflected `double`. */
void element_reflect_double_set(JSContext *ctx, JSValueConst el, const char *attr, const char *member,
                                JSValueConst val, bool positive_only)
{
    double n = 0;
    JSValue str;

    DCHECK(member != NULL, "§2.6.1's double setter was asked without naming the MEMBER it writes");
    if (concolic_is(val)) {
        JSValue ex = concolic_example(ctx, val);

        /* The conversion of an unknown runs on its example, but a positive-only member's first step is a branch
           on the value. */
        DCHECK(!positive_only,
               "§2.6.1's `limited to only positive numbers` setter step was reached with unknown external "
               "input — its \"if the given value is not greater than 0, then return\" is a branch over a value "
               "nothing is known about, so both worlds are feasible and one of them writes the attribute. "
               "§4.10.13's `max` is the one member of this shape; fork it at this seam rather than picking");
        if (JS_IsUndefined(ex) || JS_ToFloat64(ctx, &n, ex) < 0 || !isfinite(n)) {
            /* With no example there is no number to write, so the attribute holds the unknown itself. */
            JS_FreeValue(ctx, ex);
            element_attr_set_value(ctx, el, attr, val);
            return;
        }
        JS_FreeValue(ctx, ex);
        str = html_best_representation_of_number(ctx, n);
        if (JS_IsException(str)) return;
        str = concolic_builtin_hook(ctx, val, member, str);
        element_attr_set_value(ctx, el, attr, str);
        JS_FreeValue(ctx, str);
        return;
    }
    /* A NaN or an infinity threw in the conversion (Web IDL §3.2.7 "double"). */
    if (JS_ToFloat64(ctx, &n, val) < 0) return;
    DCHECK(isfinite(n),
           "§3.2.7 `double`'s restriction let a NaN or an infinity reach §2.6.1's setter — the type is what "
           "throws for those, so a member that arrives here with one was declared IDL_UNRESTRICTED_DOUBLE");
    if (positive_only && !(n > 0)) return;   /* step 1 */
    str = html_best_representation_of_number(ctx, n);
    if (JS_IsException(str)) return;
    element_attr_set_value(ctx, el, attr, str);
    JS_FreeValue(ctx, str);
}

/* Declares an interface's reflections once per agent, and returns the index of the first, which
   element_install_reflections takes for each realm. */
int element_declare_reflections(JSContext *ctx, const char *iface, const ElReflect *r, int n)
{
    int base = g_reflect_n, i;

    DCHECK(iface != NULL,
           "a table of reflections was declared without naming its interface — the name is what every "
           "should-never-happen below reports, since this one function declares every interface's table");

    for (i = 0; i < n; i++) {
        IdlArgType t;

        CHECK(g_reflect_n < (int)(sizeof(g_reflect) / sizeof(g_reflect[0])),
              "the reflection registry is full — raise it rather than dropping an interface's attributes");
        g_reflect[g_reflect_n] = r[i];
        /* The kind is the IDL type, so a kind without an arm here fails where it is declared. */
        switch (r[i].kind) {
        case REFLECT_BOOL:            t = IDL_BOOLEAN; break;
        case REFLECT_STRING:          t = IDL_DOMSTRING; break;
        case REFLECT_STRING_NULLABLE: t = IDL_DOMSTRING_NULLABLE; break;
        case REFLECT_URL:             t = IDL_USVSTRING; break;
        case REFLECT_ULONG:           t = IDL_UNSIGNED_LONG; break;
        case REFLECT_LONG:            t = IDL_LONG; break;
        case REFLECT_STRING_NULL_EMPTY: t = IDL_DOMSTRING; break;
        case REFLECT_LONG_NON_NEGATIVE: t = IDL_LONG; break;
        case REFLECT_ULONG_POSITIVE:
        case REFLECT_ULONG_POSITIVE_FALLBACK: t = IDL_UNSIGNED_LONG; break;
        /* A DOMString whose getter has two more steps. */
        case REFLECT_ENUM:            t = IDL_DOMSTRING; break;
        case REFLECT_ENUM_NULLABLE:   t = IDL_DOMSTRING_NULLABLE; break;
        default:
            t = IDL_ANY;
            DFAIL("a reflection was declared with a kind §2.6.1 has no processing model for — give the kind "
                  "its IDL type here and its getter steps in js_el_reflect_get");
        }
        /* A row has a definition exactly when its getter reads one. */
        DCHECKF(((r[i].kind == REFLECT_ENUM || r[i].kind == REFLECT_ENUM_NULLABLE) == (r[i].en != NULL)),
                "%s.%s declares §2.6.1's limited-to-only-known-values kind and §2.3.3's attribute definition "
                "%s — a REFLECT_ENUM row answers out of its definition's keyword table and has nothing else to "
                "answer with, and a row that carries a definition on another kind reflects the attribute's raw "
                "bytes while the table that would have been consulted sits beside it",
                iface, r[i].idl,
                (r[i].kind == REFLECT_ENUM || r[i].kind == REFLECT_ENUM_NULLABLE)
                    ? "without one" : "on a kind whose getter never reads it");
        /* §2.6.2 "Using reflect via IDL extended attributes" allows [ReflectRange] on an `unsigned long`, and
           [ReflectDefault] on a `double`, `long` or `unsigned long`. */
        DCHECK(r[i].kind == REFLECT_ULONG || !r[i].has_range,
               "a reflection declared [ReflectRange] on a kind whose getter has no clamp — §2.6.2 allows it "
               "only on `unsigned long`, and §2.6.1's other branches have no minimum or maximum to pull a "
               "value to");
        DCHECK(reflect_is_ulong(r[i].kind) || r[i].kind == REFLECT_LONG || !r[i].has_dflt,
               "a reflection declared [ReflectDefault] on a kind whose steps do not read it — §2.6.2 allows "
               "it only on double, long or unsigned long, and a default the getter never consults is "
               "indistinguishable from a member with no default at all");
        /* The getter returns the default without a range test. */
        DCHECK(r[i].kind != REFLECT_LONG || !r[i].has_dflt ||
               (r[i].dflt >= -2147483648LL && r[i].dflt <= 2147483647LL),
               "a reflected `long` declared a [ReflectDefault] outside §3.2.4.5's long range");
        if (reflect_is_sink(&g_reflect[g_reflect_n])) {
            /* `(TrustedScriptURL or USVString) src` of a script and `(TrustedHTML or DOMString) srcdoc` of an iframe. The
               same attribute of another interface declares a string alone. */
            const int trusted = !strcmp(iface, "HTMLScriptElement") && !strcmp(r[i].attr, "src") ? TRUSTED_TYPE_SCRIPT_URL
                              : !strcmp(iface, "HTMLIFrameElement") && !strcmp(r[i].attr, "srcdoc") ? TRUSTED_TYPE_HTML
                                                                                                  : -1;

            g_reflect_set[g_reflect_n] = idl_setter_id_step(ctx, trusted < 0 ? t : IDL_STRING_UNLESS_IFACE, false,
                                                            &REFLECT_SINK_STEP, g_reflect_n);
            if (trusted >= 0) idl_iface_brand(trusted_type_class((TrustedTypeKind)trusted));
        } else {
            g_reflect_set[g_reflect_n] =
                idl_setter_id(ctx, t, r[i].kind == REFLECT_STRING_NULL_EMPTY, js_el_reflect_set, g_reflect_n);
        }
        g_reflect_n++;
    }
    return base;
}

void element_install_reflections(JSContext *ctx, JSValueConst proto, int base, int n)
{
    int i;

    DCHECK(base >= 0 && base + n <= g_reflect_n,
           "an interface installed reflections it never declared — the base index comes from "
           "element_declare_reflections and names the entries that declaration made");
    for (i = 0; i < n; i++)
        idl_install_accessor(ctx, proto, g_reflect[base + i].idl, js_el_reflect_get, base + i,
                             g_reflect_set[base + i]);
}


/* DOM §4.2.3 "Mutation algorithms": what an insertion does once its nodes are in the tree.
   core/dom/node_insert.c runs the insertion steps node by node. What may fork or run page code is recorded
   there and walked here: the step of HTML §6.6.7 "The autofocus attribute", then insert's post-connection
   steps.

   The walk belongs to the member that made the change. idl_args.c steps it before the member returns, so page
   code sees the steps done when the call is over, and it yields after each node. */
typedef struct {
    lxb_dom_node_t *root;     /* the subtree the steps run over */
    lxb_dom_node_t *cursor;   /* the walk's next node */
    /* A TS_ENTRY_CHILDREN_CHANGED entry is one `script` whose text changed (HTML §4.12.1.1 "Processing model",
       children changed steps): it has no insertion steps, and joins staticNodeList. A TS_ENTRY_ATTRIBUTE_CHANGE
       entry is one `iframe` that is owed process the iframe attributes (HTML §4.8.5 "The iframe element"); a
       batch with one holds nothing else. */
    uint8_t         kind;     /* TS_ENTRY_* */
} TreeStepEntry;

enum {
    TS_ENTRY_INSERT = 0,          /* the subtree of an insert */
    TS_ENTRY_CHILDREN_CHANGED,    /* one `script` */
    TS_ENTRY_ATTRIBUTE_CHANGE     /* one `iframe`, or an element whose nonce was written unknown */
};

/* Where the walk is within its node. A fork enters the walk again at the same node, so what the node has had
   done to it must be behind the phase. */
enum {
    /* nothing asked yet */
    TS_NODE_EFFECTS = 0,
    TS_NODE_AUTOFOCUS         /* §6.6.7's step 5, which can fork */
};

/* Insert goes over its nodes twice. Step 7.7 runs every node's insertion steps, which may not run script. Step
   11 collects the nodes in staticNodeList, and step 12 runs the post-connection steps of those still connected,
   which may: a script that an earlier one removes does not run. The list is collected once because those steps
   can change the tree. */
enum {
    TS_PHASE_INSERTION = 0,       /* insert step 7.7's autofocus step, and step 11 */
    TS_PHASE_POST_CONNECTION,     /* insert step 12 */
    TS_PHASE_ATTRIBUTE_CHANGE     /* a batch of TS_ENTRY_ATTRIBUTE_CHANGE */
};

/* Where the second phase is within its entry, whose program can park. */
enum {
    TS_PC_STEPS = 0,   /* the navigable and the script's preparation */
    TS_PC_EXECUTE      /* parked in the script, or in the report of its exception */
};

/* A member's batch. It is the machine's and not global, because other flows run while the walk rests.

   The list is a second allocation because its length is not known when the batch is taken, so the block is
   visited as an array of one element whose visit reaches the list (element_tree_steps_visit). */
typedef struct {
    int      n, i;       /* the entry the first phase is at */
    int      k;          /* the staticNodeList entry the second phase is at */
    uint8_t  phase;      /* TS_PHASE_* */
    uint8_t  nphase;     /* TS_NODE_*, for the node at e[i].cursor */
    /* Which of HTML §6.4.1 "Data model"'s two activation questions an answer is owed to: each can fork. */
    uint8_t  ua_phase;
    uint8_t  pcphase;    /* TS_PC_*, for the entry at list[k] */
    unsigned iframe_proposed;   /* the entry's iframe_destination_propose count */
    /* staticNodeList. It keeps no connectedness, since step 12 asks each node at its turn. */
    lxb_dom_node_t **list;
    int              list_n, list_cap;
    /* "Execute the script element", in progress. It holds JSValues. */
    ScriptExec       exec;
    /* Process the iframe attributes, in progress for entry `i`. */
    IframeAttributeChangeWork attr;
    NonceAskWork     nonce;   /* …and of an unknown nonce's question for it */
    TreeStepEntry    e[];
} TreeStepBuf;

/* What has been recorded and not yet taken. A member takes it in the activation that recorded it, so it is
   empty whenever a flow rests. */
STATIC_ACTIVATION static TreeStepEntry *g_ts;
STATIC_ACTIVATION static int g_ts_cap;
STATIC_ACTIVATION static int g_ts_n;

static void tree_steps_scratch_release(void)
{
    free(g_ts);
    g_ts = NULL;
    g_ts_n = g_ts_cap = 0;
}

/* HTML §2.1.4 "DOM trees", the moving steps, for DOM §4.2.3's move (core/dom/node.h). Step 2 resets the owner of a
   control whose form is no longer in its tree. A move stays within one shadow-including root, so that takes a
   `form` attribute or a reset that is still owed.

   Named residual. Not covered: step 1, the moving steps of `img` and `source` (a relevant mutation when the old
   parent is a `picture`, and a media element's resource selection) and of `option` (its select's selectedcontent).
   Next diff builds: that dispatch, to core/html/html_image.c, media_element.c and html_option.c. Absence shows as:
   an `img` moved out of a `picture` with moveBefore keeping the source it had selected there. */
static void element_moving_steps(JSContext *ctx, lxb_dom_node_t *n, bool is_subtree_root,
                                 lxb_dom_node_t *old_ancestor)
{
    JSValue wrap, owner;
    lxb_dom_node_t *ow;

    (void)is_subtree_root; (void)old_ancestor;
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT || !html_form_maybe_associated(n)) return;
    /* The realm of the element's document, which may not be the caller's. */
    ctx = document_realm_of(n);
    DCHECK(ctx != NULL,
           "§4.2.3's moving steps reached an element in a document no realm was installed for — a document "
           "that can hold a moved node is a document a flow can run steps in, so build its realm rather than "
           "borrowing whichever one performed the move");
    wrap = node_wrap(ctx, n);
    if (JS_IsNull(wrap)) { JS_FreeValue(ctx, wrap); return; }
    owner = html_form_owner_of(ctx, wrap);
    ow = node_of(owner);
    /* The same root, and not the same document. */
    if (ow && node_root(n) != node_root(ow))
        JS_FreeValue(ctx, html_form_reset_owner(ctx, wrap, NULL));
    JS_FreeValue(ctx, owner);
    JS_FreeValue(ctx, wrap);
    /* A moved radio button may be in another group (HTML §4.10.5.1.16). */
    input_checkedness_group_changed(ctx, lxb_dom_interface_element(n));
}

/* Whether a node's document has a realm to run its steps in. A tree that is parsed before its realm exists has
   none, and what it recorded would be drained by some later member of the page. Those steps are run after the
   parse instead (document_parsed_unstepped in core/dom/document.h; the named residual there says what that loses).

   It is asked of the node because a load rests between constructs, and flows of other documents run meanwhile. */
static bool tree_steps_can_run(const lxb_dom_node_t *n)
{
    return document_realm_of(n) != NULL;
}

void element_insertion_steps(lxb_dom_node_t *n)
{
    JSContext *ctx = document_realm_of(n);
    int recorded = g_ts_n;

    DCHECK(ctx != NULL, "insert's insertion steps reached a node in a document with no realm — "
                        "tree_steps_can_run is asked of the inserted node first");
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        lxb_dom_element_t *el = lxb_dom_interface_element(n);
        JSValue w;

        /* HTML §4.2.5.3 "Pragma directives", Content security policy. First, because the fetches below are
           judged by the CSP list it adds to. */
        document_meta_csp_process(el);
        style_attribute_inserted(ctx, el);
        /* HTML §4.2.5.1 "Standard metadata names", `referrer`. */
        document_meta_referrer_changed(el);
        html_meta_default_style_changed(el);   /* HTML §4.2.5.3 "Pragma directives" */
        http_refresh_meta_changed(el);
        /* HTML §4.8.2 "The source element": a media element with no src starts resource selection. */
        media_element_source_inserted(ctx, el);
        /* HTML §4.8.3 "The img element": a relevant mutation (§4.8.4.3.2 "Reacting to DOM mutations"). */
        html_image_inserted(ctx, el);
        /* SVG 2 §16.1.7: a `use` element's `href` when it is connected. */
        svg_uri_reference_inserted(ctx, el);
        /* HTML §4.6.8.20: the fetch of a link that becomes browsing-context connected. It reads the base URL
           now, before a later node of this insert, which may be a `base`, is in the tree. */
        html_link_inserted(ctx, el, /*by_parser*/ false);
        /* HTML §4.2.6 "The style element", update a style block: the rules apply before a script of the same
           insert runs. */
        html_style_element_update(el);
        /* HTML §4.10.5.1.16's radio button group, which the element joins when it "becomes connected". */
        input_checkedness_group_changed(ctx, el);
        /* HTML §4.11.1's details insertion steps: an open element closes when its group has an open member. */
        html_details_insertion_steps(ctx, el);
        /* HTML §4.11.4 "The dialog element", for a dialog that arrives open. */
        w = node_wrap(ctx, n);
        html_dialog_insertion_steps(ctx, w);
        JS_FreeValue(ctx, w);
    }
    DCHECK(g_ts_n == recorded,
           "an insertion step mutated the node tree — §4.2.3 says they \"must not modify the node tree that "
           "insertedNode participates in\"");
}

void element_removing_steps(lxb_dom_node_t *n)
{
    JSContext *ctx = document_realm_of(n);
    lxb_dom_element_t *el;
    JSValue w;

    DCHECK(ctx != NULL, "remove's removing steps reached a node in a document with no realm — the caller asks "
                        "this of the parent the node was removed from");
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) return;
    el = lxb_dom_interface_element(n);
    w = node_wrap(ctx, n);
    /* HTML §4.8.5: destroy the child navigable, without unload events. */
    if (frame_owner_element_is(n)) iframe_destroy_navigable(ctx, w);
    /* HTML §4.2.6, update a style block: the sheet is removed. */
    html_style_element_update(el);
    /* HTML §3.1.6 "Render-blocking mechanism": an element that is disconnected no longer blocks. */
    render_blocking_unblock(el);
    /* HTML §4.2.4 "The link element": a style sheet's load ends, and its sheet leaves the document. */
    html_link_removing_steps(ctx, el);
    /* HTML §4.11.4: an open dialog's close watcher is destroyed before a dialog this member inserts next makes
       its own. */
    html_dialog_removing_steps(ctx, w);
    popover_hide_quietly(ctx, w);
    css_transitions_removing_steps(ctx, w);
    JS_FreeValue(ctx, w);
}

static void tree_steps_push(lxb_dom_node_t *root);

void element_tree_steps_record_insert(lxb_dom_node_t *root)
{
    DCHECK(root != NULL && root->parent != NULL, "an insert recorded no node, or a node it did not place");
    if (node_is_connected(root) && tree_steps_can_run(root)) tree_steps_push(root);
}

static void tree_steps_push(lxb_dom_node_t *root)
{
    if (g_ts_n == g_ts_cap) {
        int want = g_ts_cap ? g_ts_cap * 2 : 8;
        TreeStepEntry *a = lexbor_realloc(g_ts, sizeof(*a) * (size_t)want);
        CHECK(a != NULL, "the pending tree-steps list could not grow — dropping one means an inserted <script> "
                         "never runs and a custom element never upgrades, silently");
        g_ts = a; g_ts_cap = want;
    }
    g_ts[g_ts_n].root = g_ts[g_ts_n].cursor = root;
    g_ts[g_ts_n].kind = TS_ENTRY_INSERT;
    g_ts_n++;
}

/* Records a connected `script` whose text changed. HTML §4.12.1.1's children changed steps end by running it,
   and the caller is a mutation of the tree, which cannot run page code. One list for both kinds of entry keeps
   their order. */
void element_post_connection_record(lxb_dom_node_t *n)
{
    DCHECK(n != NULL, "the children changed steps recorded nothing");
    DCHECK(node_is_connected(n),
           "HTML §4.12.1.1's children changed steps recorded a node that is not connected — their step 1 is \"if "
           "the script element is not connected, then return\", so the test belongs to the caller and a "
           "disconnected node here means it was not made");
    /* HTML §14.2 "Parsing XML documents" prepares a script the XML parser is filling in at its end tag
       (core/loader/xml_document.c). */
    if (!tree_steps_can_run(n)) return;
    if (g_ts_n == g_ts_cap) {
        int want = g_ts_cap ? g_ts_cap * 2 : 8;
        TreeStepEntry *a = lexbor_realloc(g_ts, sizeof(*a) * (size_t)want);
        CHECK(a != NULL, "the pending tree-steps list could not grow — dropping one means a script whose text "
                         "was just written never runs, silently");
        g_ts = a; g_ts_cap = want;
    }
    g_ts[g_ts_n].root = g_ts[g_ts_n].cursor = n;
    g_ts[g_ts_n].kind = TS_ENTRY_CHILDREN_CHANGED;
    g_ts_n++;
}

void element_attribute_change_record(lxb_dom_node_t *n)
{
    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT, "attribute change steps recorded no element");
    DCHECK(tree_steps_can_run(n), "attribute change steps that can suspend recorded an element in a document with no "
                                  "realm, whose member's drain could not run them");
    if (g_ts_n == g_ts_cap) {
        int want = g_ts_cap ? g_ts_cap * 2 : 8;
        TreeStepEntry *a = lexbor_realloc(g_ts, sizeof(*a) * (size_t)want);
        CHECK(a != NULL, "the pending tree-steps list could not grow — dropping one means a frame whose `src` was "
                         "just written never navigates, silently");
        g_ts = a; g_ts_cap = want;
    }
    g_ts[g_ts_n].root = g_ts[g_ts_n].cursor = n;
    g_ts[g_ts_n].kind = TS_ENTRY_ATTRIBUTE_CHANGE;
    g_ts_n++;
}

/* Whether these entries are all attribute changes, or all not. */
static bool tree_steps_one_family(const TreeStepEntry *e, int n, bool attribute_change)
{
    for (int k = 0; k < n; k++)
        if ((e[k].kind == TS_ENTRY_ATTRIBUTE_CHANGE) != attribute_change) return false;
    return true;
}

#define TS_MIXED_FAMILIES                                                                                        \
    "one member step both changed an `<iframe>`'s `src`/`srcdoc` and inserted nodes or rewrote a script — §4.9 " \
    "runs the attribute change steps at the write and §4.2.3 runs the post-connection steps at the end of "     \
    "insert, so one batch cannot keep their order. Record a batch boundary per write"


/* Takes what was recorded into a block of the member's own, js-allocated because a fork clones it. NULL when
   nothing was.

   One block stands for one insert, with one staticNodeList, however many nodes it inserts. A member that
   performs two inserts is a step machine that rests between them in a stage where script may run, so idl_args.c
   drains the first block before the second is recorded. */
static void *element_tree_steps_take(JSContext *ctx)
{
    TreeStepBuf *b;

    if (!g_ts_n) return NULL;
    b = js_malloc(ctx, sizeof(TreeStepBuf) + sizeof(TreeStepEntry) * (size_t)g_ts_n);
    CHECK(b != NULL, "the tree-steps buffer could not be allocated — dropping it means an inserted <script> "
                     "never runs and a custom element never upgrades, silently");
    b->n = g_ts_n;
    b->i = b->k = 0;
    b->phase = TS_PHASE_INSERTION;
    b->nphase = TS_NODE_EFFECTS;
    b->ua_phase = 0;
    b->pcphase = TS_PC_STEPS;
    html_script_exec_init(&b->exec);
    iframe_attribute_change_start(&b->attr);
    nonce_ask_start(&b->nonce);
    if (g_ts[0].kind == TS_ENTRY_ATTRIBUTE_CHANGE) b->phase = TS_PHASE_ATTRIBUTE_CHANGE;
    DCHECK(tree_steps_one_family(g_ts, g_ts_n, b->phase == TS_PHASE_ATTRIBUTE_CHANGE), TS_MIXED_FAMILIES);
    /* Filled by step 11. */
    b->list = NULL;
    b->list_n = b->list_cap = 0;
    memcpy(b->e, g_ts, sizeof *b->e * (size_t)g_ts_n);
    tree_steps_scratch_release();
    return b;
}

/* Adds what was recorded to a batch held open, whose entries so far have all been walked and whose step 12 has
   not begun. */
static void *element_tree_steps_take_more(JSContext *ctx, void *vb)
{
    TreeStepBuf *b = vb;

    DCHECK(b != NULL, "records were appended to no tree-steps batch");
    DCHECK(b->i == b->n && b->k == 0 && b->phase == TS_PHASE_INSERTION && b->nphase == TS_NODE_EFFECTS &&
               b->ua_phase == 0 && b->pcphase == TS_PC_STEPS,
           "records were appended to a tree-steps batch that has insertion steps left or has begun insert step "
           "12 — the member runs each node's insertion steps before it inserts the next one");
    if (!g_ts_n) return b;
    DCHECK(tree_steps_one_family(g_ts, g_ts_n, false), TS_MIXED_FAMILIES);
    b = js_realloc(ctx, b, sizeof(TreeStepBuf) + sizeof(TreeStepEntry) * (size_t)(b->n + g_ts_n));
    CHECK(b != NULL, "the tree-steps buffer could not grow — dropping it means an inserted <script> never runs "
                     "and a custom element never upgrades, silently");
    memcpy(b->e + b->n, g_ts, sizeof *b->e * (size_t)g_ts_n);
    b->n += g_ts_n;
    tree_steps_scratch_release();
    return b;
}

static bool element_tree_steps_recorded(void) { return g_ts_n != 0; }

/* Insert step 11 is performed by step 7.7's walk: the two visit the same nodes in the same order, and the
   insertion steps may not change the tree between them, which tree_steps_list_append asserts. */
static void tree_steps_list_push(JSContext *ctx, TreeStepBuf *b, lxb_dom_node_t *n)
{
    if (b->list_n == b->list_cap) {
        int want = b->list_cap ? b->list_cap * 2 : 8;
        lxb_dom_node_t **a = js_realloc(ctx, b->list, sizeof *a * (size_t)want);
        CHECK(a != NULL, "§4.2.3 insert step 10's staticNodeList could not grow — dropping an entry means an "
                         "inserted <script> is never prepared and an <iframe> never gets its child navigable, "
                         "silently");
        b->list = a; b->list_cap = want;
    }
    b->list[b->list_n++] = n;
}

static void tree_steps_list_append(JSContext *ctx, TreeStepBuf *b, lxb_dom_node_t *n)
{
    DCHECK(!element_tree_steps_recorded(),
           "§4.2.3's insertion steps mutated the node tree — the standard's own definition is that they "
           "\"must not modify the node tree that insertedNode participates in, create browsing contexts, fire "
           "events, or otherwise execute JavaScript\", and insert step 11 collects staticNodeList from this "
           "same walk, so a mutation here leaves the list disagreeing with the tree it was taken from. Work "
           "that modifies the tree is a POST-CONNECTION step (insert step 12) and belongs in the second phase");
    DCHECK(node_is_connected(n),
           "§4.2.3 insert step 11 reached a node that is not connected — the insert records only "
           "connected roots and step 7.7's walk stays inside one, so a disconnected node here means the tree "
           "moved under the walk");
    tree_steps_list_push(ctx, b, n);
}

/* Insert step 12 for one entry: the post-connection steps of a node that is still connected. Every step runs in
   the realm of the node's document. `in` is the answer to the last request, and JS_UNDEFINED when none was
   made; `ctx` only frees values and builds requests. */
static int tree_steps_post_connection(JSContext *ctx, TreeStepBuf *b, JSStepHdr *h, JSValue in,
                                      JSValue **out_cb, int *out_argc)
{
    lxb_dom_node_t *n;
    ScriptImmediate imm;
    int r;

    DCHECK(b->k < b->list_n, "§4.2.3 insert step 12 was stepped past staticNodeList's end");
    DCHECK(b->list != NULL,
           "§4.2.3 insert step 12 has entries to run and no staticNodeList to read them from — the only way "
           "here is a fork whose clone could not allocate the list, which JSStepVisit's dup leaves as a NULL "
           "slot; this arm would run no post-connection steps at all rather than say so");
    /* Every node's insertion steps come before any node's post-connection steps. */
    DCHECK(b->i == b->n,
           "§4.2.3 insert step 12 ran a post-connection step while step 7.7's walk still had entries — insert "
           "runs every node's insertion steps before any node's post-connection steps, which is why step 10 "
           "collects staticNodeList up front");
    DCHECK(b->nphase == TS_NODE_EFFECTS && b->ua_phase == 0,
           "§4.2.3 insert step 12 was entered carrying a per-node phase from step 7.7 — the per-node phase "
           "belongs to the FIRST phase's walk, whose steps §4.2.3 forbids to run the page's code; the second "
           "phase's own rest point is TS_PC_*, so a step-7.7 phase surviving here means that walk returned "
           "mid-node");
    /* `k` advances when the entry is done: the program parks within it. */
    n = b->list[b->k];
    /* A resume in the program repeats none of the entry's other steps. */
    if (b->pcphase == TS_PC_EXECUTE) {
        JSContext *dctx = document_realm_of(n);

        DCHECK(dctx != NULL,
               "§4.12.1.1's nested program resumed in a document that has lost its realm — the realm is the "
               "one the program was compiled in and closed over, so answering with another is running the "
               "page's code against the wrong Window");
        r = html_script_exec_run(dctx, &b->exec, h, in, out_cb, out_argc);
        if (r) return r;
        b->pcphase = TS_PC_STEPS;
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        b->k++;
        return b->k < b->list_n ? JS_STEP_YIELD : 0;
    }
    DCHECK(JS_IsUndefined(in),
           "§4.2.3 insert step 12 was entered carrying a completion it never asked for — the only request this "
           "phase makes is §4.12.1.1's nested program, and it is standing in TS_PC_STEPS, so this value is "
           "some other algorithm's answer routed into the walk");
    JS_FreeValue(ctx, in);
    DCHECK(!html_script_exec_owed(&b->exec),
           "§4.2.3 insert step 12 began a new entry while a nested program was still owed — the run is the "
           "entry's last step and TS_PC_EXECUTE is where the walk waits for it, so an owed run here is one "
           "whose completion nothing will collect and whose §3.1.7 bracket nothing will close");
    /* Asked now and not when it was recorded: an earlier entry's steps may have removed this node. */
    if (node_is_connected(n) && n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        lxb_dom_element_t *el = lxb_dom_interface_element(n);
        /* The document's realm and not the caller's: `frame.contentDocument.body.appendChild(x)` changes
           another document's tree. */
        JSContext *dctx = document_realm_of(n);

        DCHECK(dctx != NULL,
               "a tree write reached §4.2.3's post-connection steps in a document no realm was installed for "
               "— tree_steps_can_run asks this same question at the RECORD, so the entry that produced this "
               "node was written for a document that had a realm and does not now: either the document was "
               "released while a flow held an undrained entry into it, or a second recorder was added that "
               "does not ask. It is NOT the load's parse, which that predicate already refuses");
        /* HTML §4.8.5: creates the child navigable, which the insertion steps may not. An unknown `src` has its
           holes' proposals composed first. */
        if (iframe_destination_propose(dctx, n, &b->iframe_proposed)) return JS_STEP_YIELD;
        b->iframe_proposed = 0;
        iframe_post_connection_steps(dctx, n);
        /* HTML §4.12.1.1 "Processing model": prepare the script element. A parser's own script is prepared at
           its end tag instead (html_script_parser_inserted). Step 36 runs an inserted script at once, before
           the statement after the one that inserted it; the preparation reports that, and the program is run
           here as a request, so it can park. */
        html_script_prepare(dctx, el, /*parser_inserted*/false, &imm);
        if (html_script_immediate_owed(&imm)) {
            html_script_exec_begin(&b->exec, &imm);
            b->pcphase = TS_PC_EXECUTE;
            r = html_script_exec_run(dctx, &b->exec, h, JS_UNDEFINED, out_cb, out_argc);
            if (r) return r;
            /* The program finished without parking, as when it does not compile. */
            b->pcphase = TS_PC_STEPS;
        }
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, 1);
    b->k++;
    return b->k < b->list_n ? JS_STEP_YIELD : 0;
}

/* The attribute change steps of one entry that can suspend, in the realm of the element's document: an iframe's (HTML
   §4.8.5), or the question an unknown nonce asks (core/html/nonce_attribute.h). */
static int tree_steps_attribute_change(TreeStepBuf *b, JSStepHdr *h, JSValue in, JSValue **out_cb, int *out_argc)
{
    TreeStepEntry *e;
    JSContext *dctx;
    int r;

    DCHECK(b->i < b->n, "§4.8.5's attribute change steps were stepped past the batch's end");
    e = &b->e[b->i];
    DCHECK(e->kind == TS_ENTRY_ATTRIBUTE_CHANGE, TS_MIXED_FAMILIES);
    dctx = document_realm_of(e->root);
    DCHECK(dctx != NULL, "§4.8.5's attribute change steps reached an `<iframe>` whose document lost its realm "
                         "between the write and the drain of the member that made it");
    if (frame_owner_element_is(e->root)) {
        r = iframe_attribute_change_run(dctx, &b->attr, e->root, h, in, out_cb, out_argc);
    } else {
        DCHECK(JS_IsUndefined(in), "a nonce's question makes no request, and was handed an answer to one");
        r = nonce_ask_run(dctx, &b->nonce, e->root, h);
    }
    if (r) return r;
    thread_work_charge(THREAD_WORK_DOM_WALK, 1);
    return ++b->i < b->n ? JS_STEP_YIELD : 0;
}

/* One step of the walk: insert step 7.7's autofocus step and step 11 for one node, or one entry of a later
   phase. Returns JS_STEP_YIELD while there is more, JS_STEP_FORK or a request to be answered at the same place,
   and 0 at the end. `h` is the header of the machine that drives the walk, where a fork is snapshotted.

   With `open` the member is still inserting, so 0 is the end of the entries recorded so far, and step 12 has
   not begun. */
static int tree_steps_walk(JSContext *ctx, TreeStepBuf *b, JSStepHdr *h, JSValue in, JSValue **out_cb,
                           int *out_argc, bool open)
{
    TreeStepEntry *e;
    lxb_dom_node_t *n;

    DCHECK(b != NULL, "the tree-steps drain was stepped with no buffer");
    /* The insertion steps may not run script, so the first phase makes no request and must be handed no answer.
       The second may. */
    if (b->phase == TS_PHASE_POST_CONNECTION) return tree_steps_post_connection(ctx, b, h, in, out_cb, out_argc);
    if (b->phase == TS_PHASE_ATTRIBUTE_CHANGE) return tree_steps_attribute_change(b, h, in, out_cb, out_argc);
    DCHECK(JS_IsUndefined(in),
           "§4.2.3's tree-steps walk was re-entered carrying a completion its FIRST phase never asked for — "
           "§4.2.3 forbids the insertion steps to execute JavaScript, so this phase makes no request and the "
           "only value it can be handed is JS_UNDEFINED; anything else means the driving machine's own request "
           "was routed into the drain instead of into the member's stage");
    JS_FreeValue(ctx, in);
    (void)out_cb; (void)out_argc;
    DCHECK(b->phase == TS_PHASE_INSERTION, "the tree-steps drain is standing in a phase §4.2.3 does not have");
    /* An open batch has walked its entries, so closing it begins step 12. */
    if (b->i == b->n && !open) {
        b->phase = TS_PHASE_POST_CONNECTION;
        return b->list_n ? JS_STEP_YIELD : 0;
    }
    DCHECK(b->i < b->n, "the tree-steps drain was stepped past its end");
    e = &b->e[b->i];
    n = e->cursor;
    /* The document's realm and not the caller's. */
    ctx = document_realm_of(n);
    DCHECK(ctx != NULL,
           "a tree write reached §4.2.3's steps in a document no realm was installed for — tree_steps_can_run "
           "asks this same question at the RECORD, so the entry holding this node was written for a document "
           "that had a realm and does not now: either the document was released while a flow held an undrained "
           "entry into it, or a second recorder was added that does not ask. It is NOT the load's parse, which "
           "that predicate already refuses");
    /* A script whose text changed has no insertion steps. Its connectedness was tested when it was recorded. */
    DCHECK(e->kind != TS_ENTRY_ATTRIBUTE_CHANGE, TS_MIXED_FAMILIES);
    if (e->kind == TS_ENTRY_CHILDREN_CHANGED) {
        DCHECK(n == e->root && b->nphase == TS_NODE_EFFECTS && b->ua_phase == 0,
               "a children-changed entry was resumed mid-node — it has no per-node steps to park inside, so "
               "its cursor is its root and its phase is the walk's initial one for the whole of its life");
        tree_steps_list_push(ctx, b, n);
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        e->cursor = NULL;
        if (++b->i < b->n) return JS_STEP_YIELD;
        if (open) return 0;
        b->phase = TS_PHASE_POST_CONNECTION;
        return b->list_n ? JS_STEP_YIELD : 0;
    }
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        lxb_dom_element_t *el = lxb_dom_interface_element(n);
        {
            /* node_insert.c has run the node's other insertion steps. */
            if (b->nphase == TS_NODE_EFFECTS) b->nphase = TS_NODE_AUTOFOCUS;
            DCHECK(b->nphase == TS_NODE_AUTOFOCUS,
                   "§4.2.3's insertion steps resumed in a phase this walk never parks in — the only rest point "
                   "inside a node is §6.6.7's step 5, and a resume anywhere else means a phase was set by "
                   "something that does not park there");
            /* HTML §6.6.7: an element with `autofocus` becomes a candidate of the top-level traversable's
               document, to be focused at the next rendering opportunity. Step 5 asks for transient activation,
               which is unknown, so this can fork. */
            {
                int r = autofocus_element_inserted(el, h, &b->ua_phase);

                if (r) {
                    DCHECK(r == JS_STEP_FORK,
                           "§6.6.7's insertion steps answered with a step code that is not a fork — the only "
                           "question they ask is §6.4.1's activation state, and nothing in them calls the "
                           "page's code, which §4.2.3 forbids between two nodes' insertion steps");
                    return r;
                }
                DCHECK(b->ua_phase == 0,
                       "§6.4.1's chained questions answered §6.6.7's step 5 with the phase byte left "
                       "mid-chain — the next node would then ask the second conjunct of a question nobody "
                       "asked the first half of");
            }
        }
    } else {
        DCHECK(b->nphase == TS_NODE_EFFECTS && b->ua_phase == 0,
               "§4.2.3's steps resumed mid-node on a node that is not an element — every step that can rest "
               "inside a node is an element's, so this walk has no way to have parked here");
    }
    /* The phase belongs to the node at the cursor, so it is reset before the cursor moves. */
    b->nphase = TS_NODE_EFFECTS;
    b->ua_phase = 0;
    /* Step 11, after the one step that can fork, so a node is collected once. */
    tree_steps_list_append(ctx, b, n);
    thread_work_charge(THREAD_WORK_DOM_WALK, 1);
    /* In shadow-including tree order: a component's shadow tree is inserted with its host. */
    n = shadow_root_next_in_shadow_including(ctx, n, e->root);
    /* The next node is still in the recorded subtree, so it is connected too (DOM §4.8 "Interface ShadowRoot"). */
    DCHECK(n == NULL || shadow_root_is_shadow_including_inclusive_ancestor(e->root, n),
           "§4.2.3's tree-steps walk stepped to a node that is not a shadow-including inclusive descendant of "
           "the subtree the insert recorded — the successor is bounded by that root by construction, "
           "so the tree moved under the walk, which §4.2.3 forbids the insertion steps to do");
    e->cursor = n;
    if (n) return JS_STEP_YIELD;
    if (++b->i < b->n) return JS_STEP_YIELD;
    if (open) return 0;
    /* Step 12 begins when every node's insertion steps are done. */
    b->phase = TS_PHASE_POST_CONNECTION;
    return b->list_n ? JS_STEP_YIELD : 0;
}

static int element_tree_steps_step(JSContext *ctx, void *vb, JSStepHdr *h, JSValue in,
                                   JSValue **out_cb, int *out_argc)
{
    return tree_steps_walk(ctx, vb, h, in, out_cb, out_argc, false);
}

static int element_tree_steps_step_open(JSContext *ctx, void *vb, JSStepHdr *h, JSValue in,
                                        JSValue **out_cb, int *out_argc)
{
    TreeStepBuf *b = vb;

    DCHECK(b != NULL && b->phase == TS_PHASE_INSERTION,
           "a held tree-steps batch was stepped past its insertion steps — step 12 begins only when it closes");
    if (b->i == b->n) { JS_FreeValue(ctx, in); return 0; }
    return tree_steps_walk(ctx, b, h, in, out_cb, out_argc, true);
}

static void element_tree_steps_free(JSContext *ctx, void *vb)
{
    TreeStepBuf *b = vb;

    if (!b) return;
    /* The walk is over, so no program is in progress and its values have been given up; the visit frees those
       of a walk that is abandoned. */
    DCHECK(!html_script_exec_owed(&b->exec),
           "§4.2.3's tree-steps walk finished with §4.12.1.1's \"execute the script element\" still owed — the "
           "walk ends only when every staticNodeList entry's steps are over, so an outstanding nested program "
           "here is one whose §3.1.7 currentScript bracket was never closed");
    html_script_exec_release(ctx, &b->exec);
    DCHECK(!iframe_attribute_change_owed(&b->attr),
           "§4.2.3's tree-steps walk finished with §4.8.5's navigate still owed — an attribute-change entry is "
           "consumed only when its navigate is over");
    js_free(ctx, b->list);   /* staticNodeList */
    js_free(ctx, b);
}

/* An entry of staticNodeList is a lexbor pointer that the flow's DOM delta keeps valid, and owns nothing. */
static void tree_steps_list_elem(JSContext *ctx, void *elem, JSStepVisit *v)
{
    (void)ctx; (void)elem; (void)v;
}

/* The block's own visit. */
static void tree_steps_block_elem(JSContext *ctx, void *elem, JSStepVisit *v)
{
    TreeStepBuf *b = elem;

    v->array(ctx, (void **)&b->list, sizeof *b->list, b->list_n, b->list_cap, tree_steps_list_elem);
    /* The program's and the navigate's values, of which each arm of a fork has its own. */
    html_script_exec_visit(ctx, &b->exec, v);
    iframe_attribute_change_visit(ctx, &b->attr, v);
    nonce_ask_visit(ctx, &b->nonce, v);
}

/* The batch across a fork. `array` copies a block before what it points to and frees it after, which a pair of
   allocations needs and two `buf` calls would not give, so the block is visited as an array of one. */
static void element_tree_steps_visit(JSContext *ctx, void **slot, JSStepVisit *v)
{
    TreeStepBuf *b = *slot;

    if (!b) return;
    v->array(ctx, slot, sizeof *b + sizeof *b->e * (size_t)b->n, 1, 1, tree_steps_block_elem);
}

static const IdlTreeSteps ELEMENT_TREE_STEPS = {
    element_tree_steps_take, element_tree_steps_take_more, element_tree_steps_step, element_tree_steps_step_open,
    element_tree_steps_free, element_tree_steps_recorded, element_tree_steps_visit
};

/* DOM §4.9 attributes, which is [SameObject]: the map is kept in a slot on the element's wrapper. */
static JSValue js_el_attributes(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue cached;

    (void)magic;
    if (!element_of_value(this_val)) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &cached, this_val, g_attrs_key) > 0 && JS_IsObject(cached))
        return cached;
    JS_FreeValue(ctx, cached);
    cached = attr_named_node_map_new(ctx, this_val);
    JS_DefinePropertyValue(ctx, (JSValue)this_val, g_attrs_key, JS_DupValue(ctx, cached), 0);
    return cached;
}

/* DOM §4.9 getAttributeNode(qualifiedName). */
static JSValue js_el_get_attribute_node(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                        int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    const char *name;
    JSValue r;

    (void)magic;
    DCHECK(el != NULL && argc >= 1,
           "an Element operation ran on a receiver that implements no Element, or short of its declared "
           "arguments — its declaration states idl_this_iface(element_is) and §3.6's arity");
    name = JS_ToCString(ctx, argv[0]);
    if (!name) return JS_EXCEPTION;
    r = attr_by_name(ctx, el, name);
    JS_FreeCString(ctx, name);
    return JS_IsUndefined(r) ? JS_NULL : r;
}

/* DOM §4.9 removeAttributeNode(attr): of this very Attr, not of one with its name. */
static JSValue js_el_remove_attribute_node(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                           int magic)
{
    lxb_dom_element_t *el = element_of_value(this_val);
    lxb_dom_attr_t *a = argc > 0 ? attr_node_of(argv[0]) : NULL;

    (void)magic;
    DCHECK(el != NULL,
           "an Element operation ran on a receiver that implements no Element, or short of its declared "
           "arguments — its declaration states idl_this_iface(element_is) and §3.6's arity");
    if (!a || a->owner != el)                                       /* step 1 */
        return JS_ThrowDOMException(ctx, "NotFoundError", "the attribute is not on this element");
    dom_cow_remove_attribute_node(a);                               /* step 2 */
    return JS_DupValue(ctx, argv[0]);                               /* step 3 */
}

/* DOM §4.9 handle attribute changes, called after every write of an attribute, whichever member made it. The
   old value is passed because the element no longer has it. Each component below runs the attribute change
   steps its standard defines. */
static void element_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                                 const char *old_val, size_t old_len, const char *val, size_t val_len)
{
    /* In the realm of the element's document, whose registry has its definition. */
    JSContext *rctx = document_realm_of(lxb_dom_interface_node(el));

    (void)ctx;
    DCHECK(rctx != NULL,
           "an attribute was set on an element in a document no realm was installed for — §4.13.3's reaction "
           "resolves its definition in that document's registry, so build its realm");
    /* Step 1, the mutation record, comes before step 2's reaction. */
    observed_world_mutation(MR_TYPE_ATTRIBUTES, lxb_dom_interface_node(el), local, NULL, 0, NULL, 0);
    mutation_observer_queue_record(rctx, MR_TYPE_ATTRIBUTES, lxb_dom_interface_node(el), local, ns,
                                   old_val, old_len, JS_UNDEFINED, JS_UNDEFINED, NULL, NULL);
    custom_elements_attribute_changed(rctx, el, ns, local, old_val, old_len, val, val_len);
    /* The attribute may change what the document renders, which the write of a weighed one stated. */
    if (!attribute_change_is_weighed(ns, local)) visual_update_document_changed(lxb_dom_interface_node(el)->owner_document);
    /* DOM §4.2.2 "Shadow tree": a slottable's `slot` and a slot's `name`. */
    slot_attribute_changed(rctx, el, ns, local);
    /* Step 3. HTML §8.1.8.1 "Event handlers" is first because it adds a listener, and the others can start work
       whose events the element must then hear. */
    event_handler_attribute_changed(rctx, el, ns, local, val, val_len);
    media_element_attr_changed(rctx, el, ns, local, val);
    /* HTML §4.8.4.3.2 "Reacting to DOM mutations". */
    html_image_attr_changed(rctx, el, ns, local);
    /* HTML §4.12.5: "whenever the width and height content attributes are set, removed, changed, or redundantly set". */
    html_canvas_attr_changed(rctx, el, ns, local);
    /* SVG 2 §16.1.7: a `use` element's `href`. */
    svg_uri_reference_attr_changed(rctx, el, ns, local);
    /* HTML §4.10.5.1.19: an Image Button's image. */
    image_input_attr_changed(rctx, el, ns, local);
    /* HTML §4.2.5.1 "Standard metadata names", `referrer`. */
    if (!(ns && *ns) && local && (!strcmp(local, "name") || !strcmp(local, "content")))
        document_meta_referrer_changed(el);
    if (!(ns && *ns) && local && (!strcmp(local, "http-equiv") || !strcmp(local, "content"))) {
        document_meta_csp_process(el);
        html_meta_default_style_changed(el);
        http_refresh_meta_changed(el);
    }
    html_style_element_attr_changed(el, ns, local);
    style_attribute_changed(rctx, el, ns, local, old_val, old_len, val, val_len);
    /* HTML §4.6.8's appropriate times to fetch a link. */
    html_link_attr_changed(rctx, el, ns, local, old_val, old_len, val, val_len);
    /* HTML §4.12.1.1: adding `async` sets force async to false. */
    html_script_attr_changed(rctx, el, ns, local, val);
    /* HTML §4.8.5: a change of `src` navigates the content navigable. */
    iframe_attr_changed(rctx, el, ns, local);
    /* HTML §2.6.1: writing an attribute such as `aria-labelledby` drops the elements that its
       element-reflecting member recorded. */
    aria_mixin_attribute_changed(rctx, el, ns, local);
    element_reference_attr_changed(rctx, el, ns, local);
    /* HTML §4.2.3 "The base element". */
    html_base_element_attr_changed(rctx, el, ns, local);
    /* HTML §4.10.10 "The option element": `selected`, whose steps depend on whether it was added or removed. */
    html_option_attr_changed(rctx, el, ns, local, old_val, val);
    /* HTML §4.10.7 "The select element": `size` and `multiple`. */
    html_select_attr_changed(rctx, el, ns, local, old_val, val);
    /* HTML §4.11.4 "The dialog element": `open`, likewise. This makes and destroys a dialog's close watcher. */
    html_dialog_attr_changed(rctx, el, ns, local, old_val, val);
    /* HTML §4.11.1 "The details element": `open` and `name`. */
    html_details_attr_changed(rctx, el, ns, local, old_val, val);
    popover_attr_changed(rctx, el, ns, local, old_val);   /* HTML §2.1.4's `popover` */
    /* HTML §4.10.5 "The input element": a change of `type`, whose steps depend on the state before it. */
    input_value_attr_changed(rctx, el, ns, local, old_val, old_len);
    /* HTML §4.10.5's checkedness as `checked` is added or removed, and §4.10.5.1.16's radio button group as `name`,
       `form` or `type` changes it, which is also step 5 of the type change steps above. */
    input_checkedness_attr_changed(rctx, el, ns, local, old_val, val);
    /* HTML §2.5.6 "Nonce attributes": the `nonce` attribute sets the slot the member answers from. Last,
       because it reads the attribute back, and the steps above may write it. */
    nonce_attribute_attr_changed(rctx, el, ns, local);
}

JSValue element_wrap(JSContext *ctx, lxb_dom_element_t *el)
{
    return node_wrap(ctx, el ? lxb_dom_interface_node(el) : NULL);
}

/* Holds each realm's Element.prototype in its class-proto slot (Web IDL §3.7 "Interfaces"). */
static JSClassID g_element_class;
/* The runtime this group was declared in, which element_free checks: JS_FreeValueRT gives a reference back to
   any runtime it is handed. */
static JSRuntime *g_element_rt;
/* Declared once per agent. */
static int g_refl_base = -1, g_refl_n;
static int g_id_get_attr = -1, g_id_set_attr = -1, g_id_matches = -1, g_id_closest = -1,
           g_id_inner_get = -1, g_id_inner_set = -1, g_id_outer_get = -1, g_id_outer_set = -1,
           g_id_set_html_unsafe = -1, g_id_set_html = -1,
           g_id_adj_html = -1, g_id_adj_el = -1, g_id_adj_text = -1, g_id_attr_names = -1,
           g_id_remove_attr = -1, g_id_has_attr = -1, g_id_toggle_attr = -1, g_id_get_attr_node = -1,
           g_id_has_attrs = -1,
           /* by namespace and local name */
           g_id_get_attr_ns = -1, g_id_has_attr_ns = -1, g_id_get_attr_node_ns = -1, g_id_remove_attr_ns = -1,
           g_id_set_attr_ns = -1,
           /* by Attr */
           g_id_set_attr_node = -1, g_id_remove_attr_node = -1;

void element_init(JSContext *ctx)
{
    /* `Element? insertAdjacentElement(DOMString where, Element element)`. Every node wrapper is of one class,
       so idl_iface_narrow says which kind. */
    static const IdlArgType ADJ_ELEMENT[2] = { IDL_DOMSTRING, IDL_INTERFACE };
    /* `boolean toggleAttribute(DOMString qualifiedName, optional boolean force)`. An unknown `force` forks in
       the conversion. */
    static const IdlArgType TOGGLE[2] = { IDL_DOMSTRING, IDL_BOOLEAN };
    /* `(DOMString? namespace, DOMString localName)` */
    static const IdlArgType NS_LOCAL[2] = { IDL_DOMSTRING_NULLABLE, IDL_DOMSTRING };
    static const IdlArgType NS_QNAME_VALUE[3] = { IDL_DOMSTRING_NULLABLE, IDL_DOMSTRING, IDL_STRING_UNLESS_IFACE };
    static const IdlArgType ONE_ATTR[1] = { IDL_INTERFACE };
    JSClassDef d = { "Element" };

    DCHECK(g_element_rt == NULL,
           "element_init ran twice — this group is declared once per AGENT, and a second declaration re-mints "
           "the class ids every element wrapper already alive is branded with");
    g_element_rt = JS_GetRuntime(ctx);
    node_init(ctx);
    JS_NewClassID(JS_GetRuntime(ctx), &g_element_class);
    JS_NewClass(JS_GetRuntime(ctx), g_element_class, &d);
    /* Declared here, where it is assigned (core/agent_state.h). */
    agent_state_class("element", &g_element_class, "DOM §4.9 \"Interface Element\"'s class");
    node_claim_type(LXB_DOM_NODE_TYPE_ELEMENT, g_element_class);
    /* Before the four members that name it. */
    fragment_serializer_init(ctx);
    /* §8.6 "HTML sanitization", before the members that take a `sanitizer`. */
    sanitizer_init(ctx);

    g_id_get_attr = idl_method_id(ctx, IDL_1STR, 1, js_el_get_attribute, 0);
    idl_this_iface(element_is, "Element");
    /* `setAttribute(DOMString qualifiedName, (TrustedType or DOMString) value)`, with `value` declared as its
       DOMString arm. */
    g_id_set_attr = idl_method_id_step(ctx, SET_ATTR_ARGS, 2, NULL, 0, &EL_SET_ATTR_STEP, 0);
    idl_arg_iface(1, trusted_type_is_any, "TrustedType");
    idl_this_iface(element_is, "Element");
    /* webkitMatchesSelector is `matches` under another name, and has its declaration. */
    g_id_matches = idl_method_id_step(ctx, IDL_1STR, 1, NULL, 0, document_qs_decl(), 2);
    idl_this_iface(element_is, "Element");
    g_id_closest = idl_method_id_step(ctx, IDL_1STR, 1, NULL, 0, document_qs_decl(), 3);
    idl_this_iface(element_is, "Element");
    /* `(TrustedHTML or [LegacyNullToEmptyString] DOMString) innerHTML`: null empties the element. outerHTML is
       declared the same. */
    g_id_inner_get = idl_getter_id_step(ctx, fragment_serializer_decl(), FRAGMENT_SERIALIZE_CHILDREN);
    g_id_inner_set = idl_setter_id_step(ctx, IDL_STRING_UNLESS_IFACE, true, &EL_SET_HTML_STEP,
                                        ELEMENT_SET_INNER_HTML);
    idl_iface_brand(trusted_type_class(TRUSTED_TYPE_HTML));
    g_id_outer_get = idl_getter_id_step(ctx, fragment_serializer_decl(), FRAGMENT_SERIALIZE_SELF);
    g_id_outer_set = idl_setter_id_step(ctx, IDL_STRING_UNLESS_IFACE, true, &EL_SET_HTML_STEP,
                                        ELEMENT_SET_OUTER_HTML);
    idl_iface_brand(trusted_type_class(TRUSTED_TYPE_HTML));
    g_id_set_html_unsafe = element_declare_set_html_unsafe(ctx, ELEMENT_SET_HTML_UNSAFE);
    g_id_set_html = element_declare_set_html(ctx, ELEMENT_SET_HTML);
    g_id_adj_html = idl_method_id_step(ctx, ADJ_HTML, 2, NULL, 0, &EL_ADJACENT_HTML_STEP, 0);
    idl_this_iface(element_is, "Element");
    idl_iface_brand(trusted_type_class(TRUSTED_TYPE_HTML));
    g_id_adj_el = idl_method_id_step(ctx, ADJ_ELEMENT, 2, NULL, 0, &EL_ADJACENT_STEP, 1);
    idl_this_iface(element_is, "Element");
    idl_iface_brand(node_class_id());
    idl_iface_narrow(element_is);
    g_id_adj_text = idl_method_id_step(ctx, IDL_2STR, 2, NULL, 0, &EL_ADJACENT_STEP, 2);
    idl_this_iface(element_is, "Element");
    g_id_has_attrs = idl_method_id(ctx, NULL, 0, js_el_attr_list, 0);
    idl_this_iface(element_is, "Element");
    g_id_attr_names = idl_method_id(ctx, NULL, 0, js_el_attr_list, 1);
    idl_this_iface(element_is, "Element");
    /* `DOMString? namespace` makes null of undefined, so it is not the namespace "undefined". */
    g_id_get_attr_ns = idl_method_id(ctx, NS_LOCAL, 2, js_el_attr_ns_op, 0);
    idl_this_iface(element_is, "Element");
    g_id_has_attr_ns = idl_method_id(ctx, NS_LOCAL, 2, js_el_attr_ns_op, 1);
    idl_this_iface(element_is, "Element");
    g_id_get_attr_node_ns = idl_method_id(ctx, NS_LOCAL, 2, js_el_attr_ns_op, 2);
    idl_this_iface(element_is, "Element");
    g_id_remove_attr_ns = idl_method_id(ctx, NS_LOCAL, 2, js_el_attr_ns_op, 3);
    idl_this_iface(element_is, "Element");
    /* `setAttributeNS(DOMString? namespace, DOMString qualifiedName, (TrustedType or DOMString) value)` */
    g_id_set_attr_ns = idl_method_id_step(ctx, NS_QNAME_VALUE, 3, NULL, 0, &EL_SET_ATTR_NS_STEP, 0);
    idl_arg_iface(2, trusted_type_is_any, "TrustedType");
    idl_this_iface(element_is, "Element");
    g_id_get_attr_node = idl_method_id(ctx, IDL_1STR, 1, js_el_get_attribute_node, 0);
    idl_this_iface(element_is, "Element");
    g_id_remove_attr = idl_method_id(ctx, IDL_1STR, 1, js_el_attr_op, 0);
    idl_this_iface(element_is, "Element");
    g_id_has_attr = idl_method_id(ctx, IDL_1STR, 1, js_el_attr_op, 1);
    idl_this_iface(element_is, "Element");
    g_id_toggle_attr = idl_method_id_step(ctx, TOGGLE, 2, NULL, 0, &TOG_DECL, 0);
    idl_this_iface(element_is, "Element");
    idl_optional_from(1);   /* `force` is optional */
    {
        /* `id`, `className` and `slot` are DOM's. `elementTiming` is all that Element Timing adds to Element,
           and its observer's PerformanceElementTiming is absent. */
        static const ElReflect R[] = {
            { "id", "id", REFLECT_STRING }, { "className", "class", REFLECT_STRING },
            { "slot", "slot", REFLECT_STRING },
            { "elementTiming", "elementtiming", REFLECT_STRING },
        };
        g_refl_n = (int)(sizeof(R) / sizeof(R[0]));
        g_refl_base = element_declare_reflections(ctx, "Element", R, g_refl_n);
    }
    /* WAI-ARIA's ARIAMixin. */
    aria_mixin_init(ctx);
    element_scroll_position_init(ctx);   /* CSSOM View §6's scroll position */
    scroll_bars_init(ctx);

    idl_indexed_init(ctx);      /* the class indexed interfaces are built on */
    attr_init(ctx);             /* §4.9.2 Attr, for node type 2 */
    /* After attr_init, because both name the Attr class. setAttributeNode is §4.9's set an attribute, whose
       machine attr.c shares with NamedNodeMap's setNamedItem (magic 0: `this` is the element). */
    g_id_set_attr_node = idl_method_id_step(ctx, ONE_ATTR, 1, NULL, 0, attr_set_attribute_decl(), 0);
    idl_this_iface(element_is, "Element");
    idl_iface_brand(node_class_id());
    idl_iface_narrow(attr_is);
    g_id_remove_attr_node = idl_method_id(ctx, ONE_ATTR, 1, js_el_remove_attribute_node, 0);
    idl_this_iface(element_is, "Element");
    idl_iface_brand(node_class_id());
    idl_iface_narrow(attr_is);

    g_attrs_key = JS_NewPrivateAtom(ctx, "attributesSlot");
    CHECK(g_attrs_key != JS_ATOM_NULL, "the attributes slot key could not be interned");
    /* Selectors 4 §17.3's matching arena, before anything that can run a query. */
    selector_match_init();
    collections_init(ctx);      /* NodeList and HTMLCollection */
    dom_token_list_init(ctx);   /* before classList names its class */
    /* DOM §6 "Traversal", whose iterators a removal updates. */
    node_iterator_init(ctx);
    tree_walker_init(ctx);
    range_init(ctx);
    /* A move runs these and neither the insertion nor the removing steps. */
    node_add_moving_hook(element_moving_steps);
    mutation_observer_init(ctx);
    dom_cow_set_cdata_hook(mutation_observer_character_data);
    idl_set_tree_steps(&ELEMENT_TREE_STEPS);
    dom_cow_set_attr_hook(element_attr_changed);
    realm_declare_intrinsic(element_install_proto);
    element_view_init(ctx);   /* CSSOM View §6 */
    /* Pointer Events 4 §4 "Extensions to the Element interface" */
    mouse_pointer_init(ctx);
    pointer_capture_init(ctx);
    custom_elements_init(ctx);
    html_script_init(ctx);    /* the already started slot, which the fragment parser writes */
    html_base_element_init(ctx);   /* §4.2.3's `href` */
    cssom_init(ctx);          /* CSSStyleDeclaration, which HTMLElement's `style` names */
    css_style_sheet_init(ctx);   /* CSSOM §6.1's StyleSheet and CSSStyleSheet */
    /* CSSOM §4.4 "The MediaList Interface", before css_rule_init, which reads the id of its `media` setter. */
    media_list_init(ctx);
    /* CSS Fonts 4 §12.2 "The CSSFontFeatureValuesRule interface"'s maps, before the rules, which make them. */
    css_font_feature_values_init(ctx);
    /* CSSOM §6.4 "CSS Rules", and CSS Conditional 3's conditional group rules. */
    css_rule_init(ctx);
    css_rule_list_init(ctx);     /* CSSOM §6.4.1's CSSRuleList */
    style_sheet_list_init(ctx);  /* CSSOM §6.2's collections */
    /* HTML §4.2.6, after the sheet interface it creates. */
    html_style_element_init(ctx);
    html_element_init(ctx);   /* HTMLElement and the interfaces of each tag */
    svg_element_init(ctx);    /* SVGElement, after the HTML half whose mixin installer it calls */
    view_state_init(ctx);     /* the zone's view state, which writes attributes and text */
    agent_state_ptr("element", &g_element_rt,
                    "the runtime this whole DOM group declared into, and the declaration latch");
    agent_state_atom("element", &g_attrs_key, "the [SameObject] NamedNodeMap cache slot on an element's wrapper");
    agent_state_ptr("element", &g_ts, "the tree-steps recorder's scratch list");
}

/* This realm's Element.prototype, before those of the interfaces that chain to it. */
void element_install_proto(JSContext *ctx)
{
    JSValue proto, base, prev;

    prev = JS_GetClassProto(ctx, g_element_class);
    DCHECK(JS_IsNull(prev), "element_install_proto ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = node_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "Element.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "Element");
    /* DOM §4.9's readonly names. */
    idl_install_accessor_this(ctx, proto, "namespaceURI", js_el_name_part, 2, -1, element_is, "Element");
    idl_install_accessor_this(ctx, proto, "prefix", js_el_name_part, 1, -1, element_is, "Element");
    idl_install_accessor_this(ctx, proto, "localName", js_el_name_part, 0, -1, element_is, "Element");
    idl_install_accessor_this(ctx, proto, "tagName", js_el_get_tag, 0, -1, element_is, "Element");
    idl_install_method(ctx, proto, "getAttribute", g_id_get_attr);
    idl_install_method(ctx, proto, "setAttribute", g_id_set_attr);
    idl_install_method(ctx, proto, "matches", g_id_matches);
    idl_install_method(ctx, proto, "webkitMatchesSelector", g_id_matches);
    idl_install_method(ctx, proto, "closest", g_id_closest);
    dom_token_list_install_element(ctx, proto);   /* classList */
    node_install_child_mixin(ctx, proto, element_is, "Element");    /* remove, before, after, replaceWith */
    node_install_parent_mixin(ctx, proto, element_is, "Element");   /* append, prepend, replaceChildren */
    node_install_by_name_lookups(ctx, proto, element_is, "Element");
    /* DOM §4.2.7 "Mixin NonDocumentTypeChildNode". */
    node_install_non_doctype_child_mixin(ctx, proto, element_is, "Element");
    idl_install_accessor_step(ctx, proto, "innerHTML", g_id_inner_get, g_id_inner_set);
    idl_install_accessor_step(ctx, proto, "outerHTML", g_id_outer_get, g_id_outer_set);
    /* HTML §8.5's methods. */
    idl_install_method(ctx, proto, "setHTML", g_id_set_html);
    idl_install_method(ctx, proto, "setHTMLUnsafe", g_id_set_html_unsafe);
    fragment_serializer_install_get_html(ctx, proto);
    idl_install_method(ctx, proto, "insertAdjacentHTML", g_id_adj_html);
    idl_install_method(ctx, proto, "insertAdjacentElement", g_id_adj_el);
    idl_install_method(ctx, proto, "insertAdjacentText", g_id_adj_text);
    idl_install_accessor(ctx, proto, "attributes", js_el_attributes, 0, -1);
    idl_install_method(ctx, proto, "getAttributeNames", g_id_attr_names);
    idl_install_method(ctx, proto, "getAttributeNode", g_id_get_attr_node);
    idl_install_method(ctx, proto, "removeAttribute", g_id_remove_attr);
    idl_install_method(ctx, proto, "hasAttribute", g_id_has_attr);
    idl_install_method(ctx, proto, "toggleAttribute", g_id_toggle_attr);
    idl_install_method(ctx, proto, "hasAttributes", g_id_has_attrs);
    /* By namespace and local name. */
    idl_install_method(ctx, proto, "getAttributeNS", g_id_get_attr_ns);
    idl_install_method(ctx, proto, "setAttributeNS", g_id_set_attr_ns);
    idl_install_method(ctx, proto, "removeAttributeNS", g_id_remove_attr_ns);
    idl_install_method(ctx, proto, "hasAttributeNS", g_id_has_attr_ns);
    idl_install_method(ctx, proto, "getAttributeNodeNS", g_id_get_attr_node_ns);
    /* setAttributeNode and setAttributeNodeNS have the same steps. */
    idl_install_method(ctx, proto, "setAttributeNode", g_id_set_attr_node);
    idl_install_method(ctx, proto, "setAttributeNodeNS", g_id_set_attr_node);
    idl_install_method(ctx, proto, "removeAttributeNode", g_id_remove_attr_node);
    element_install_reflections(ctx, proto, g_refl_base, g_refl_n);
    /* WAI-ARIA's ARIAMixin. The element-reflecting half names its target, because ElementInternals has the same
       members. */
    aria_mixin_install_strings(ctx, proto);
    aria_mixin_install_elements(ctx, proto, ARIA_TARGET_ELEMENT);
    /* attachShadow and shadowRoot. */
    shadow_root_install_element_members(ctx, proto);
    custom_elements_install_element_member(ctx, proto);
    /* DOM §4.2.9 "Mixin Slottable". */
    slot_install_slottable_mixin(ctx, proto);
    /* CSSOM View §6: the scroll and client geometry. */
    element_view_install(ctx, proto);
    /* Web Animations §6.11's Animatable. */
    animatable_install_element_members(ctx, proto);
    /* Pointer Events 4 §4. */
    pointer_capture_install(ctx, proto);
    JS_SetClassProto(ctx, g_element_class, proto);
}

JSValue element_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_element_class);
    DCHECK(!JS_IsNull(proto), "Element.prototype was asked for in a realm that never ran element_install_proto");
    return proto;   /* owned */
}

void element_free(JSRuntime *rt)
{
    DCHECK(rt == g_element_rt,
           "the DOM group was released against a runtime that is not the one it declared in — every JSValue and "
           "every atom the cascade below gives back would have its reference subtracted from a runtime that "
           "never took it, and JS_FreeValueRT reports nothing at all when it is the wrong one");
    /* First, because a release below can run a finalizer that changes the tree, and these call into the
       components being freed. */
    dom_cow_set_cdata_hook(NULL);
    dom_cow_set_attr_hook(NULL);
    /* Anything still recorded is a change whose steps no member ran. */
    DCHECK(g_ts_n == 0, "the agent is being torn down with tree steps still recorded — an inserted <script> "
                        "never ran and a custom element never upgraded, and the mutation that recorded them "
                        "was not inside a declared member");
    tree_steps_scratch_release();
    view_state_free();   /* in the reverse of element_init */
    pointer_capture_free();
    mouse_pointer_free();
    element_view_free();
    svg_element_free(rt);    /* before the HTML half */
    html_element_free(rt);
    html_style_element_free(rt);   /* before the sheets it holds */
    style_sheet_list_free(rt);
    css_rule_list_free(rt);
    css_rule_free(rt);
    css_font_feature_values_free(rt);   /* after the rules, which hold its maps */
    media_list_free(rt);         /* after the rules, which hold its lists */
    css_style_sheet_free(rt);
    cssom_free(rt);
    selector_match_free();   /* after everything that can match a selector */
    custom_elements_free(rt);
    html_base_element_free();
    html_script_free(rt);
    mutation_observer_free(rt);
    range_free(rt);
    tree_walker_free(rt);
    node_iterator_free(rt);
    node_filter_free(rt);
    dom_token_list_free(rt);
    collections_free(rt);
    attr_free(rt);
    if (g_attrs_key != JS_ATOM_NULL) { JS_FreeAtomRT(rt, g_attrs_key); g_attrs_key = JS_ATOM_NULL; }
    /* DocumentFragment, ShadowRoot and the slots are document_agent_free's, because document_init declares them. */
    fragment_serializer_free();
    sanitizer_free();
    idl_indexed_free(rt);
    aria_mixin_free(rt);   /* its reflections go with the registry below */
    element_scroll_position_free(rt);
    scroll_bars_free(rt);
    /* the prototypes are released with their realms */
    g_reflect_n = 0;
    /* Last of the components: it empties the table of wrappers, which those above still ask. */
    node_free(rt);
    /* Resets every handle declared under this row, in this file and the others that name it
       (core/agent_state.h). It is last because the releases above read those handles. */
    agent_state_undo("element");
}
