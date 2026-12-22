/* HTML §2.6.4.3 "The HTMLOptionsCollection interface" — see html_options_collection.h.
 *
 * Every algorithm is one plan over the list of options taken when the member is called: remove a run of its
 * options, append blank ones, then insert the member's element before a node.
 *
 * The plans are Chromium's, which a page can tell from the standard's (measured in Chrome 159.0.8154.112): blank
 * options are appended one by one, so each has a mutation record of its own where the standard inserts one
 * fragment; replacing an option removes it and inserts the value before the option after it, into the select, where
 * the standard replaces in the option's parent; `add` before an element inserts into the select, and before an
 * index into that option's parent; and an index over 100000 is ignored. */
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/dom/collections.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/node_insert.h"
#include "core/dom/node_remove.h"
#include "core/html/html_element.h"
#include "core/html/html_form.h"
#include "core/html/html_option.h"
#include "core/html/html_options_collection.h"
#include "core/html/html_select.h"
#include "core/idl_args.h"
#include "core/idl_index_arg.h"
#include "core/realm.h"
#include "solver/concolic.h"

/* The length setter's bound, "If the given value is greater than 100,000, then return." */
#define OE_LENGTH_MAX 100000u

/* The members, as their declarations' magic. */
enum { OE_SET_LENGTH, OE_SET_INDEX, OE_ADD, OE_REMOVE, OE_REMOVE_OR_CHILD_NODE };

static JSClassID g_class;           /* holds each realm's HTMLOptionsCollection.prototype */
static int g_set_index = -1;        /* the indexed setter, one function for both interfaces */
static CollectionMembers g_members;
static HtmlOptionsEdits g_edits;
static int g_selected_index_get = -1, g_selected_index_set = -1;

/* ---- the edit machine ------------------------------------------------------------------------------------- */

#define OE_ALGORITHM "HTML §2.6.4.3 The HTMLOptionsCollection interface"
#define OPTIONS_EDIT_STAGES(X) \
    X(OE_ENTRY,  OE_ALGORITHM ": the arguments and the list of options") \
    X(OE_NUMBER, OE_ALGORITHM ": the number an argument converts to, or an unknown's position in the list") \
    X(OE_RUN,    OE_ALGORITHM ": the next option removed or appended, or the element inserted") \
    NODE_REMOVE_ALGO_STAGES(X, OE_RM, OE_ALGORITHM ": remove") \
    NODE_INSERT_ALGO_STAGES(X, OE_IN, OE_ALGORITHM ": pre-insert step 4") \
    X(OE_END,    OE_ALGORITHM " (done)")
enum { IDL_STEP_STAGE_BASE(OPTIONS_EDIT_STAGES) OPTIONS_EDIT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const OPTIONS_EDIT_STEPS[] = { OPTIONS_EDIT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    NodeInsertState ins;
    NodeRemoveState rm;
    IdlIndexChain   chain;            /* an unknown number's position */
    JSValue         opts;             /* the list of options at the call; owned once `begun` */
    JSValue         blank;            /* the blank option being appended; owned once `begun` */
    lxb_dom_node_t *select;
    lxb_dom_node_t *insert;           /* the member's element, or NULL when none is left to insert */
    lxb_dom_node_t *parent, *before;  /* where it goes; the document's nodes */
    uint32_t        length;           /* of `opts` */
    uint32_t        at, remove_end;   /* the options still to remove, opts[at, remove_end) */
    uint32_t        blanks;           /* the blank options still to append */
    uint8_t         begun;
} OptionsEditState;

static void options_edit_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    OptionsEditState *s = st;

    node_insert_visit(ctx, &s->ins, v);
    if (!s->begun) return;
    v->val(ctx, &s->opts);
    v->val(ctx, &s->blank);
}

static const char *options_edit_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_insert_script_forbidden(stage, OE_IN_TAKE);
}

/* The node of the option at `i` in the list. */
static lxb_dom_node_t *options_edit_option(JSContext *ctx, const OptionsEditState *s, uint32_t i)
{
    JSValue v;
    lxb_dom_node_t *n;

    if (i >= s->length) return NULL;
    v = JS_GetPropertyUint32(ctx, s->opts, i);
    n = node_of(v);
    JS_FreeValue(ctx, v);   /* the list holds it */
    DCHECK(n != NULL, "a list of options holds a value that is not a node");
    return n;
}

/* The plan of the length setter for `len`, in Chromium's order. */
static void options_edit_plan_length(OptionsEditState *s, uint32_t len)
{
    if (len > OE_LENGTH_MAX) return;
    if (len > s->length) {
        s->blanks = len - s->length;
        return;
    }
    s->at = len;
    s->remove_end = s->length;
}

/* "To remove an option from collection given index": opts[index], or nothing for an index the list lacks. */
static void options_edit_plan_remove(OptionsEditState *s, double index)
{
    if (!(index >= 0) || !(index < (double)s->length)) return;
    s->at = (uint32_t)index;
    s->remove_end = s->at + 1;
}

/* "To set the value of a new indexed property or set the value of an existing indexed property for collection",
   given index and value. */
static int options_edit_plan_index(JSContext *ctx, OptionsEditState *s, uint32_t index, JSValueConst value)
{
    if (JS_IsNull(value) || JS_IsUndefined(value)) {
        options_edit_plan_remove(s, index);
        return 0;
    }
    if (concolic_is(value))
        DFAIL("an unknown was assigned to an index of an options collection: build the fork over whether it is null "
              "or an option");
    if (!html_option_is(node_of(value))) {
        JS_ThrowTypeError(ctx, "Failed to set an indexed property [%u]: parameter 2 is not of type "
                               "'HTMLOptionElement'.", index);
        return -1;
    }
    if (index >= OE_LENGTH_MAX) return 0;
    if (index > s->length) s->blanks = index - s->length;
    options_edit_plan_remove(s, index);
    s->insert = node_of(value);
    s->parent = s->select;
    s->before = index < s->length ? options_edit_option(ctx, s, index + 1) : NULL;
    return 0;
}

/* `add`'s reference when its second argument is a number: opts[index] in its own parent, else the select's end. */
static void options_edit_plan_add_at(JSContext *ctx, OptionsEditState *s, double index)
{
    s->before = index >= 0 && index < (double)s->length ? options_edit_option(ctx, s, (uint32_t)index) : NULL;
    s->parent = s->before && s->before->parent ? s->before->parent : s->select;
}

/* What the member's number argument is for, once known. */
static void options_edit_plan_number(JSContext *ctx, OptionsEditState *s, int op, double index)
{
    if (op == OE_SET_LENGTH)  options_edit_plan_length(s, (uint32_t)index);
    else if (op == OE_ADD)    options_edit_plan_add_at(ctx, s, index);
    else                      options_edit_plan_remove(s, index);
}

static int js_options_edit(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                           JSValue *presult, JSValue **out_cb, int *out_argc)
{
    OptionsEditState *s = st;
    int op = idl_step_magic(hdr);
    JSValueConst num = JS_UNDEFINED;

    *presult = JS_UNDEFINED;
    if (hdr->stage != OE_NUMBER) { JS_FreeValue(ctx, cb_result); cb_result = JS_UNDEFINED; }
    if (op == OE_ADD) num = argv[1];
    else if (op != OE_SET_INDEX && argc > 0) num = argv[0];
    STEP_DISPATCH(OPTIONS_EDIT_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(OE_ENTRY);
    {
        /* The indexed setter takes (undefined, key, value, receiver), JSClassExoticMethods.set_property_step's
           arguments; every other member is called on its object. */
        JSValueConst self = op == OE_SET_INDEX ? argv[3] : hdr->this_val;
        lxb_dom_node_t *n = node_of(self);

        s->select = html_select_is(n) ? n : collections_options_select(ctx, self);
        DCHECK(s->select != NULL, "an edit of a list of options was reached on neither interface that declares one");
        if (op == OE_REMOVE_OR_CHILD_NODE && argc == 0) {
            node_child_node_remove_start(hdr, &s->rm, s->select, OE_RM_RANGES, OE_END);
            return JS_STEP_YIELD;
        }
        s->opts = html_form_select_option_list(ctx, s->select);
        s->blank = JS_UNDEFINED;
        s->begun = 1;
        s->length = html_select_option_list_length(ctx, s->opts);
        hdr->stage = OE_RUN;
        if (op == OE_SET_INDEX) {
            JSAtom key = JS_ValueToAtom(ctx, argv[1]);
            uint32_t index = 0;
            bool is_index;

            if (key == JS_ATOM_NULL) return JS_STEP_ABRUPT;
            is_index = JS_AtomIsIndex(ctx, &index, key);
            JS_FreeAtom(ctx, key);
            DCHECK(is_index, "an options collection's indexed setter was called with a key that is no array index");
            return options_edit_plan_index(ctx, s, index, argv[2]) < 0 ? JS_STEP_ABRUPT : JS_STEP_YIELD;
        }
        if (op == OE_ADD) {
            s->insert = node_of(argv[0]);
            s->parent = s->select;
            if (JS_IsNull(num) || JS_IsUndefined(num)) return JS_STEP_YIELD;
            if (html_element_is(num)) {
                s->before = node_of(num);
                return JS_STEP_YIELD;
            }
        }
        hdr->stage = OE_NUMBER;
        return JS_STEP_YIELD;
    }

    STEP_ARM(OE_NUMBER);
    {
        double d = 0;
        int32_t i = 0;
        int r;

        if (concolic_is(num)) {
            uint32_t at = 0;
            bool past_end = false;

            JS_FreeValue(ctx, cb_result);
            r = idl_index_chain_run(ctx, hdr, &s->chain, num, s->length, OE_ALGORITHM, &at, &past_end);
            if (r) return r;
            /* Named residual. Not covered: the length setter's arm past the list, an unknown larger length. Next
               diff builds: that arm's example, appending as many blank options as it needs. Absence shows as:
               `select.length = n`, n unknown and larger, leaving the list as it was. */
            if (!past_end) options_edit_plan_number(ctx, s, op, at);
            else if (op != OE_SET_LENGTH) options_edit_plan_number(ctx, s, op, s->length);
        } else if (op == OE_ADD) {
            /* `(HTMLElement or long)?`'s long: ToNumber, which can run the page's code, then its modulus. */
            r = step_todouble_run(ctx, hdr, num, cb_result, &d, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
            JS_ToInt32(ctx, &i, JS_NewFloat64(ctx, d));
            options_edit_plan_number(ctx, s, op, i);
        } else {
            JS_FreeValue(ctx, cb_result);
            r = idl_number_of(ctx, op == OE_SET_LENGTH ? IDL_UNSIGNED_LONG : IDL_LONG, num, &d);
            DCHECK(r == 1, "a converted number argument is neither unknown nor a number");
            options_edit_plan_number(ctx, s, op, d);
        }
        hdr->stage = OE_RUN;
        return JS_STEP_YIELD;
    }

    STEP_ARM(OE_RUN);
    if (s->at < s->remove_end) {
        lxb_dom_node_t *n = options_edit_option(ctx, s, s->at++);

        /* A script run by an earlier removal can have taken it out already. */
        if (n->parent) node_remove_start(hdr, &s->rm, n, /*suppress_observers*/ false, OE_RM_RANGES, OE_RUN);
        return JS_STEP_YIELD;
    }
    if (s->blanks) {
        JSContext *realm = document_realm_of(s->select);

        if (!realm) realm = ctx;   /* a document of no browsing context has none of its own */
        JS_FreeValue(ctx, s->blank);
        s->blank = document_create_element_internal(realm, "option", 6);
        if (JS_IsException(s->blank)) { s->blank = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        s->blanks--;
        if (!node_pre_insert_start(ctx, hdr, &s->ins, node_of(s->blank), s->select, NULL, OE_IN_TAKE, OE_RUN))
            return JS_STEP_ABRUPT;
        return JS_STEP_YIELD;
    }
    if (s->insert) {
        lxb_dom_node_t *n = s->insert;

        s->insert = NULL;
        if (!node_pre_insert_start(ctx, hdr, &s->ins, n, s->parent, s->before, OE_IN_TAKE, OE_RUN))
            return JS_STEP_ABRUPT;
        return JS_STEP_YIELD;
    }
    return JS_STEP_DONE;

    NODE_REMOVE_ALGO_STAGES(JS_STEP_STAGE_ARM, OE_RM, "")
    return node_remove_run(ctx, hdr, &s->rm, OE_RM_RANGES);

    NODE_INSERT_ALGO_STAGES(JS_STEP_STAGE_ARM, OE_IN, "")
    return node_insert_run(ctx, hdr, &s->ins, OE_IN_TAKE);

    STEP_ARM(OE_END);
    return JS_STEP_DONE;
}

static const IdlStepDecl OPTIONS_EDIT_STEP = {
    js_options_edit, sizeof(OptionsEditState), options_edit_visit, NULL, OE_ALGORITHM, OPTIONS_EDIT_STEPS,
    .script_forbidden = options_edit_script_forbidden
};

/* ---- the declarations and the interface ------------------------------------------------------------------- */

static bool option_or_optgroup_is(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return html_option_is(node_of(v)) || html_optgroup_is(node_of(v));
}

void html_options_declare_edits(JSContext *ctx, bool (*is)(JSValueConst), const char *iface, bool child_node_remove,
                                HtmlOptionsEdits *out)
{
    static const IdlArgType ADD_ARGS[2] = { IDL_INTERFACE, IDL_ANY }, REMOVE_ARGS[1] = { IDL_LONG };

    out->set_length = idl_setter_id_step(ctx, IDL_UNSIGNED_LONG, false, &OPTIONS_EDIT_STEP, OE_SET_LENGTH);
    idl_this_iface(is, iface);
    out->add = idl_method_id_step(ctx, ADD_ARGS, 2, NULL, 0, &OPTIONS_EDIT_STEP, OE_ADD);
    idl_arg_iface(0, option_or_optgroup_is, "(HTMLOptGroupElement or HTMLOptionElement)");
    idl_optional_from(1);
    idl_arg_default(1, IDL_DEFAULT_NULL, NULL);
    idl_this_iface(is, iface);
    out->remove = idl_method_id_step(ctx, REMOVE_ARGS, 1, NULL, 0, &OPTIONS_EDIT_STEP,
                                     child_node_remove ? OE_REMOVE_OR_CHILD_NODE : OE_REMOVE);
    if (child_node_remove) {
        /* Web IDL §3.6 "Overload resolution algorithm": `remove()` ends before position 0, and `remove(long
           index)` requires it, so `select.remove(undefined)` is the longer entry with index 0. */
        idl_optional_from(0);
        idl_overload_length_split_at(-1);
        idl_overload_split_optional_from(1);
    }
    idl_this_iface(is, iface);
}

JSValue html_options_indexed_setter(JSContext *ctx)
{
    DCHECK(g_set_index >= 0, "an options collection's indexed setter was asked for before it was declared");
    return idl_step_function(ctx, "indexed property setter", g_set_index);
}

static void html_options_collection_install_proto(JSContext *ctx);

void html_options_collection_declare(JSContext *ctx)
{
    static const IdlArgType KEYED_ARGS[4] = { IDL_ANY, IDL_ANY, IDL_ANY, IDL_ANY };
    static const char IFACE[] = "HTMLOptionsCollection";
    JSClassDef d = { IFACE };

    DCHECK(g_set_index < 0, "html_options_collection_declare ran twice in one agent");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_class, &d) == 0, "HTMLOptionsCollection's class could not be registered");
    agent_state_class("element", &g_class, "HTML §2.6.4.3 The HTMLOptionsCollection interface's class");
    g_set_index = idl_method_id_step(ctx, KEYED_ARGS, 4, NULL, 0, &OPTIONS_EDIT_STEP, OE_SET_INDEX);
    agent_state_id("element", &g_set_index, "HTML §2.6.4.3's indexed property setter");
    collections_declare_members(ctx, collections_is_options, IFACE, &g_members);
    html_options_declare_edits(ctx, collections_is_options, IFACE, false, &g_edits);
    html_select_declare_selected_index(ctx, collections_is_options, IFACE, &g_selected_index_get,
                                       &g_selected_index_set);
    realm_declare_intrinsic(html_options_collection_install_proto);
}

/* The interface prototype object of one realm; HTMLCollection's was built before it. */
static void html_options_collection_install_proto(JSContext *ctx)
{
    JSValue parent = htmlcollection_proto(ctx), p = JS_NewObjectProto(ctx, parent);

    CHECK(!JS_IsException(p), "HTMLOptionsCollection.prototype could not be allocated");
    JS_FreeValue(ctx, parent);
    idl_interface_tag(ctx, p, "HTMLOptionsCollection");
    idl_install_accessor_step(ctx, p, "length", g_members.length, g_edits.set_length);
    idl_install_method(ctx, p, "add", g_edits.add);
    idl_install_method(ctx, p, "remove", g_edits.remove);
    idl_install_accessor_step(ctx, p, "selectedIndex", g_selected_index_get, g_selected_index_set);
    JS_SetClassProto(ctx, g_class, p);
}

JSValue html_options_collection_proto(JSContext *ctx)
{
    JSValue p = JS_GetClassProto(ctx, g_class);

    DCHECK(!JS_IsNull(p), "HTMLOptionsCollection.prototype was asked for in a realm that never built it");
    return p;
}

void html_options_collection_install(JSContext *ctx, JSValueConst global)
{
    JSValue p = html_options_collection_proto(ctx);

    idl_define_global_property_reference(ctx, global, "HTMLOptionsCollection",
                                         idl_interface_object(ctx, "HTMLOptionsCollection", p));
    JS_FreeValue(ctx, p);
}

void html_options_collection_free(void)
{
    agent_state_reached("element");
}
