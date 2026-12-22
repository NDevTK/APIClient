/* HTML §4.10.7 "The select element" — see html_select.h. */
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/dom/attr_list.h"
#include "core/dom/collections.h"
#include "core/dom/node.h"
#include "core/html/html_form.h"
#include "core/html/html_option.h"
#include "core/html/html_options_collection.h"
#include "core/html/html_select.h"
#include "core/idl_args.h"
#include "core/idl_index_arg.h"
#include "core/idl_indexed.h"
#include "core/timing/thread_work.h"
#include "solver/concolic.h"
#include "solver/dom_cow.h"

/* The internal slot of html_select_shows_none, a Boolean once the page made or ended the state. */
#define SELECT_SHOWS_NONE "selectShowsNone"

static JSClassID g_select_class;
static CollectionMembers g_members;
static HtmlOptionsEdits g_edits;
static int g_selected_index_get = -1, g_selected_index_set = -1, g_value_get = -1, g_value_set = -1;

JSClassID html_select_class(void)
{
    return g_select_class;
}

bool html_select_is(const lxb_dom_node_t *n)
{
    size_t len = 0;
    const lxb_char_t *name;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_HTML) return false;
    name = lxb_dom_element_local_name(lxb_dom_interface_element((lxb_dom_node_t *)n), &len);
    return name && len == 6 && memcmp(name, "select", 6) == 0;
}

static bool select_value_is(JSValueConst v)
{
    return html_select_is(node_of(v));
}

uint32_t html_select_option_list_length(JSContext *ctx, JSValueConst list)
{
    JSValue lv = JS_GetPropertyStr(ctx, list, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, lv);
    JS_FreeValue(ctx, lv);
    return n;
}

/* ---- selectedness, the select's half ---------------------------------------------------------------------- */

bool html_select_shows_none(const lxb_dom_node_t *select)
{
    JSValue v = node_internal_slot((lxb_dom_node_t *)select, SELECT_SHOWS_NONE);

    return JS_IsBool(v) && JS_VALUE_GET_BOOL(v);
}

static void select_set_shows_none(JSContext *ctx, lxb_dom_node_t *select, bool on)
{
    if (html_select_shows_none(select) != on)
        node_internal_slot_set(ctx, select, SELECT_SHOWS_NONE, on ? JS_TRUE : JS_FALSE);
}

static bool select_is_multiple(lxb_dom_node_t *select)
{
    return dom_attr_get_ns(lxb_dom_interface_element(select), NULL, "multiple") != NULL;
}

/* The algorithm's first step alone: the walk ends at the first selected option, which in a select filled front to back
   is its first, so an insertion does not cost the options before it. Two selected options never stand together after
   an insertion or an assignment (html_select_option_selected). */
void html_select_reset_selectedness(JSContext *ctx, lxb_dom_node_t *select)
{
    lxb_dom_element_t *first_enabled = NULL;
    lxb_dom_node_t *n;

    DCHECK(html_select_is(select), "a select's selectedness was reset on something that is not a select");
    select_set_shows_none(ctx, select, false);
    if (select_is_multiple(select)) return;
    for (n = html_form_option_list_walk_next(select, NULL); n; n = html_form_option_list_walk_next(select, n)) {
        lxb_dom_element_t *option = lxb_dom_interface_element(n);

        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        if (!html_option_is(n)) continue;
        if (html_option_selectedness(option)) return;
        if (!first_enabled && !html_option_is_disabled(n)) first_enabled = option;
    }
    if (first_enabled && html_form_select_display_size(lxb_dom_interface_element(select)) == 1)
        html_option_set_selectedness(ctx, first_enabled, true);
}

void html_select_option_selected(JSContext *ctx, lxb_dom_node_t *select, lxb_dom_node_t *option)
{
    lxb_dom_node_t *n;

    DCHECK(html_select_is(select) && html_option_is(option),
           "an option became selected in something that is not a select, or is not an option");
    select_set_shows_none(ctx, select, false);
    if (select_is_multiple(select)) return;
    for (n = html_form_option_list_walk_next(select, NULL); n; n = html_form_option_list_walk_next(select, n)) {
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        if (n != option && html_option_is(n)) html_option_set_selectedness(ctx, lxb_dom_interface_element(n), false);
    }
}

void html_select_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                              const char *old_val, const char *val)
{
    lxb_dom_node_t *select = lxb_dom_interface_node(el), *n;
    bool found = false;

    if ((ns && *ns) || !local || !html_select_is(select)) return;
    if (!strcmp(local, "size")) html_select_reset_selectedness(ctx, select);
    if (strcmp(local, "multiple") || !old_val == !val) return;
    /* "If value is null, then set the selectedness of all but the first option element with its selectedness set to
       true in element's list of options to false." */
    for (n = val ? NULL : html_form_option_list_walk_next(select, NULL); n;
         n = html_form_option_list_walk_next(select, n)) {
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        if (!html_option_is(n) || !html_option_selectedness(lxb_dom_interface_element(n))) continue;
        if (found) html_option_set_selectedness(ctx, lxb_dom_interface_element(n), false);
        found = true;
    }
    html_select_reset_selectedness(ctx, select);
}

/* ---- the indexed property getter -------------------------------------------------------------------------- */

/* "The supported property indices at any instant are the indices supported by the object returned by the options
   attribute at that instant." */
static uint32_t si_length(JSContext *ctx, JSValueConst self)
{
    lxb_dom_node_t *n = node_of(self);
    JSValue list;
    uint32_t len;

    DCHECK(html_select_is(n), "the select indexed getter ran on a wrapper that is not a select's");
    list = html_form_select_option_list(ctx, n);
    len = html_select_option_list_length(ctx, list);
    JS_FreeValue(ctx, list);
    return len;
}

/* `getter HTMLOptionElement? item(unsigned long index)`: the indexth option in the list. */
static JSValue si_item(JSContext *ctx, JSValueConst self, uint32_t i)
{
    JSValue list = html_form_select_option_list(ctx, node_of(self)), v = JS_GetPropertyUint32(ctx, list, i);

    JS_FreeValue(ctx, list);
    return v;
}

static const IdlIndexedDecl SELECT_INDEXED = { "HTMLSelectElement", si_length, si_item,
                                               .set_step = html_options_indexed_setter };

static int si_get_own(JSContext *ctx, JSPropertyDescriptor *desc, JSValueConst obj, JSAtom prop)
{
    return idl_indexed_own_property(ctx, desc, obj, prop, &SELECT_INDEXED);
}

static int si_own_names(JSContext *ctx, JSPropertyEnum **ptab, uint32_t *plen, JSValueConst obj)
{
    return idl_indexed_own_property_names(ctx, ptab, plen, obj, &SELECT_INDEXED);
}

static int si_define_own(JSContext *ctx, JSValueConst obj, JSAtom prop, JSValueConst val, JSValueConst getter,
                         JSValueConst setter, int flags)
{
    return idl_indexed_define_own_property(ctx, obj, prop, val, getter, setter, flags, &SELECT_INDEXED);
}

static int si_delete(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    return idl_indexed_delete_property(ctx, obj, prop, &SELECT_INDEXED);
}

/* Web IDL §3.9.2 [[Set]] step 1.1: the indexed property setter, for an array index. */
static JSValue si_set_step(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    uint32_t i;

    (void)obj;
    return JS_AtomIsIndex(ctx, &i, prop) ? html_options_indexed_setter(ctx) : JS_UNDEFINED;
}

/* Web IDL §3.9.5 [[PreventExtensions]]: "Return false." */
static int si_prevent_extensions(JSContext *ctx, JSValueConst obj)
{
    (void)ctx; (void)obj;
    return 0;
}

static const JSClassExoticMethods SELECT_EXOTIC = {
    .get_own_property = si_get_own,
    .get_own_property_names = si_own_names,
    .define_own_property = si_define_own,
    .delete_property = si_delete,
    .set_property_step = si_set_step,
    .prevent_extensions = si_prevent_extensions,
    .get_own_property_no_user_code = true,   /* a walk of the select's descendants: no page code */
};

/* ---- the members that answer at once ---------------------------------------------------------------------- */

enum { SM_TYPE, SM_OPTIONS, SM_SELECTED_OPTIONS };

static JSValue js_select_member(JSContext *ctx, JSValueConst this_val, int magic)
{
    static const char *const NAMES[] = { "type", "options", "selectedOptions" };
    lxb_dom_node_t *n = node_of(this_val);

    if (!html_select_is(n))
        return JS_ThrowTypeError(ctx, "HTMLSelectElement.%s was reached on something that is not a select", NAMES[magic]);
    switch (magic) {
    case SM_TYPE:             return JS_NewString(ctx, select_is_multiple(n) ? "select-multiple" : "select-one");
    case SM_OPTIONS:          return collections_options(ctx, this_val);
    case SM_SELECTED_OPTIONS: return collections_selected_options(ctx, this_val);
    }
    DFAILF("HTMLSelectElement's member %d is none this getter was installed for", magic);
    return JS_UNDEFINED;
}

/* ---- `selectedIndex` and `value` --------------------------------------------------------------------------- */

enum { SV_INDEX, SV_VALUE };

/* The select a member of HTMLSelectElement or HTMLOptionsCollection acts on. */
static lxb_dom_node_t *select_of_this(JSContext *ctx, JSValueConst this_val)
{
    lxb_dom_node_t *n = node_of(this_val);

    n = html_select_is(n) ? n : collections_options_select(ctx, this_val);
    DCHECK(n != NULL, "a member over a select's selected option was reached on neither interface that declares it");
    return n;
}

#define SELECTED_GET_ALGORITHM "HTML §4.10.7 The select element: the selectedIndex and value getter steps"
#define SELECTED_GET_STAGES(X) \
    X(SG_SETTLE, SELECTED_GET_ALGORITHM " (the selectedness setting algorithm)") \
    X(SG_WALK,   SELECTED_GET_ALGORITHM " (the first option whose selectedness is true, one node per step)")
enum { IDL_STEP_STAGE_BASE(SELECTED_GET_STAGES) SELECTED_GET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SELECTED_GET_STEPS[] = { SELECTED_GET_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The select's own nodes, which its wrapper keeps; `index` counts the options passed. */
typedef struct { lxb_dom_node_t *select, *node; uint32_t index; } SelectedGetState;

static void selected_get_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    (void)ctx; (void)st; (void)v;
}

static int js_selected_get(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                           JSValue *presult, JSValue **out_cb, int *out_argc)
{
    SelectedGetState *s = st;
    int op = idl_step_magic(hdr);

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(SELECTED_GET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(SG_SETTLE);
    s->select = select_of_this(ctx, hdr->this_val);
    html_form_selectedness_setting_algorithm(ctx, s->select);
    hdr->stage = SG_WALK;
    return JS_STEP_YIELD;

    STEP_ARM(SG_WALK);
    s->node = html_form_option_list_walk_next(s->select, s->node);
    if (!s->node) {
        *presult = op == SV_INDEX ? JS_NewInt32(ctx, -1) : JS_NewString(ctx, "");
        return JS_STEP_DONE;
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, 1);
    if (!html_option_is(s->node)) return JS_STEP_YIELD;
    if (!html_option_selectedness(lxb_dom_interface_element(s->node))) {
        s->index++;
        return JS_STEP_YIELD;
    }
    if (op == SV_INDEX) {
        *presult = JS_NewUint32(ctx, s->index);
    } else {
        JSValue opt = node_wrap(ctx, s->node);

        *presult = html_form_control_value(ctx, opt);   /* the option's value, unknown where its source is */
        JS_FreeValue(ctx, opt);
    }
    return JS_STEP_DONE;
}

static const IdlStepDecl SELECTED_GET_STEP = {
    js_selected_get, sizeof(SelectedGetState), selected_get_visit, NULL, SELECTED_GET_ALGORITHM, SELECTED_GET_STEPS
};

#define SELECTED_SET_ALGORITHM "HTML §4.10.7 The select element: the selectedIndex and value setter steps"
#define SELECTED_SET_STAGES(X) \
    X(SS_LIST,  SELECTED_SET_ALGORITHM " (the list of options)") \
    X(SS_MATCH, SELECTED_SET_ALGORITHM " (firstMatchingOption, one option per step)") \
    X(SS_WRITE, SELECTED_SET_ALGORITHM " (each option's selectedness, one option per step)")
enum { IDL_STEP_STAGE_BASE(SELECTED_SET_STAGES) SELECTED_SET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SELECTED_SET_STEPS[] = { SELECTED_SET_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* An unknown value is compared with each option's in list order, each equality a fork, so there is one world per option
   it can match and one where it matches none; an unknown index is the chain core/idl_index_arg.h holds. */
typedef struct {
    IdlIndexChain chain;
    JSValue       opts;     /* the list of options; owned once `begun` */
    JSValue       pred;     /* the equality asked of the option at `at`; owned once `begun` */
    uint32_t      length, at;
    uint32_t      match;    /* firstMatchingOption's index, `length` for null */
    uint8_t       begun;
} SelectedSetState;

static void selected_set_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    SelectedSetState *s = st;

    if (!s->begun) return;
    v->val(ctx, &s->opts);
    v->val(ctx, &s->pred);
}

/* "If firstMatchingOption is null and option's value is equal to the given value": 0 with `*eq`, or a step code. */
static int selected_set_value_equals(JSContext *ctx, JSStepHdr *hdr, SelectedSetState *s, JSValueConst value, int *eq)
{
    int r;

    if (JS_IsUndefined(s->pred)) {
        JSValue opt = JS_GetPropertyUint32(ctx, s->opts, s->at), v = html_form_control_value(ctx, opt);

        s->pred = concolic_strict_equal(ctx, v, value);
        JS_FreeValue(ctx, v);
        JS_FreeValue(ctx, opt);
    }
    r = step_tobool_run(ctx, hdr, s->pred, "HTML §4.10.7 The select element: option's value is equal to the given value",
                        eq);
    if (r) return r;
    JS_FreeValue(ctx, s->pred);
    s->pred = JS_UNDEFINED;
    return 0;
}

static int js_selected_set(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                           JSValue *presult, JSValue **out_cb, int *out_argc)
{
    SelectedSetState *s = st;
    int op = idl_step_magic(hdr), eq = 0, r;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    DCHECK(argc == 1, "a select's selected option was set with no value");
    STEP_DISPATCH(SELECTED_SET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(SS_LIST);
    s->opts = html_form_select_option_list(ctx, select_of_this(ctx, hdr->this_val));
    s->pred = JS_UNDEFINED;
    s->begun = 1;
    s->length = s->match = html_select_option_list_length(ctx, s->opts);
    hdr->stage = SS_MATCH;
    return JS_STEP_YIELD;

    STEP_ARM(SS_MATCH);
    if (op == SV_INDEX && concolic_is(argv[0])) {
        bool past_end = false;

        r = idl_index_chain_run(ctx, hdr, &s->chain, argv[0], s->length, SELECTED_SET_ALGORITHM, &s->match, &past_end);
        if (r) return r;
        if (past_end) s->match = s->length;
    } else if (op == SV_INDEX) {
        double d = -1;

        r = idl_number_of(ctx, IDL_LONG, argv[0], &d);
        DCHECK(r == 1, "a converted `long` is neither unknown nor a number");
        if (d >= 0 && d < (double)s->length) s->match = (uint32_t)d;
    } else if (s->at < s->length) {
        r = selected_set_value_equals(ctx, hdr, s, argv[0], &eq);
        if (r) return r;
        if (!eq) {
            s->at++;
            return JS_STEP_YIELD;
        }
        s->match = s->at;
    }
    s->at = 0;
    hdr->stage = SS_WRITE;
    return JS_STEP_YIELD;

    STEP_ARM(SS_WRITE);
    if (s->at < s->length) {
        JSValue opt = JS_GetPropertyUint32(ctx, s->opts, s->at);
        lxb_dom_element_t *el = lxb_dom_interface_element(node_of(opt));

        html_option_set_selectedness(ctx, el, s->at == s->match);
        if (s->at == s->match) html_option_set_dirtiness(ctx, el);
        JS_FreeValue(ctx, opt);
        s->at++;
        return JS_STEP_YIELD;
    }
    select_set_shows_none(ctx, select_of_this(ctx, hdr->this_val), s->match == s->length);
    return JS_STEP_DONE;
}

static const IdlStepDecl SELECTED_SET_STEP = {
    js_selected_set, sizeof(SelectedSetState), selected_set_visit, NULL, SELECTED_SET_ALGORITHM, SELECTED_SET_STEPS
};

/* ---- declare and install ---------------------------------------------------------------------------------- */

void html_select_declare_selected_index(JSContext *ctx, bool (*is)(JSValueConst), const char *iface, int *getter,
                                        int *setter)
{
    *getter = idl_getter_id_step(ctx, &SELECTED_GET_STEP, SV_INDEX);
    idl_this_iface(is, iface);
    *setter = idl_setter_id_step(ctx, IDL_LONG, false, &SELECTED_SET_STEP, SV_INDEX);
    idl_this_iface(is, iface);
}

void html_select_declare(JSContext *ctx)
{
    static const char IFACE[] = "HTMLSelectElement";
    JSClassDef d = { IFACE, .exotic = &SELECT_EXOTIC };

    DCHECK(g_value_get < 0, "html_select_declare ran twice in one agent");
    collections_declare_members(ctx, select_value_is, IFACE, &g_members);
    html_options_declare_edits(ctx, select_value_is, IFACE, true, &g_edits);
    html_select_declare_selected_index(ctx, select_value_is, IFACE, &g_selected_index_get, &g_selected_index_set);
    g_value_get = idl_getter_id_step(ctx, &SELECTED_GET_STEP, SV_VALUE);
    idl_this_iface(select_value_is, IFACE);
    agent_state_id("element", &g_value_get, "HTML §4.10.7's `value` getter");
    g_value_set = idl_setter_id_step(ctx, IDL_DOMSTRING, false, &SELECTED_SET_STEP, SV_VALUE);
    idl_this_iface(select_value_is, IFACE);
    JS_NewClassID(JS_GetRuntime(ctx), &g_select_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_select_class, &d) == 0, "the select wrapper class could not be registered");
    agent_state_class("element", &g_select_class, "HTML §4.10.7 The select element's wrapper class");
    idl_iface_implements(g_select_class, node_class_id());   /* a select wrapper is a Node wrapper */
    html_options_collection_declare(ctx);
}

void html_select_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_value_get >= 0, "HTMLSelectElement's members were installed before html_select_declare declared them");
    idl_install_accessor(ctx, proto, "type", js_select_member, SM_TYPE, -1);
    idl_install_accessor(ctx, proto, "options", js_select_member, SM_OPTIONS, -1);
    idl_install_accessor_step(ctx, proto, "length", g_members.length, g_edits.set_length);
    idl_install_accessor(ctx, proto, "selectedOptions", js_select_member, SM_SELECTED_OPTIONS, -1);
    idl_install_accessor_step(ctx, proto, "selectedIndex", g_selected_index_get, g_selected_index_set);
    idl_install_accessor_step(ctx, proto, "value", g_value_get, g_value_set);
    idl_install_method(ctx, proto, "add", g_edits.add);
    idl_install_method(ctx, proto, "item", g_members.item);
    idl_install_method(ctx, proto, "namedItem", g_members.named_item);
    idl_install_method(ctx, proto, "remove", g_edits.remove);
}

void html_select_free(void)
{
    html_options_collection_free();
    agent_state_reached("element");
}
