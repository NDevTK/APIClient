/* See dom_edit.h. */
#include "check.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/dom/node.h"
#include "core/dom/node_insert.h"
#include "core/dom/node_remove.h"
#include "core/editing/dom_edit.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "solver/dom_cow.h"

/* A record is { op, node } with { at, count, removed, inserted } for a text and { parent, before } for an insertion and a removal,
   which records them as it is made; the one that copies attributes has { from }. */
enum { OP_TEXT = 0, OP_INSERT, OP_REMOVE, OP_ATTRIBUTES };

static void de_set(JSContext *ctx, JSValueConst rec, const char *name, JSValue v)
{
    CHECK(!JS_IsException(v), "DOM edit: OOM building a change");
    JS_SetPropertyStr(ctx, rec, name, v);
}

static void de_set_node(JSContext *ctx, JSValueConst rec, const char *name, lxb_dom_node_t *n)
{
    de_set(ctx, rec, name, n == NULL ? JS_NULL : node_wrap(ctx, n));
}

static lxb_dom_node_t *de_node(JSContext *ctx, JSValueConst rec, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, rec, name);
    lxb_dom_node_t *n = JS_IsObject(v) ? node_of(v) : NULL;

    JS_FreeValue(ctx, v);
    return n;
}

static uint32_t de_u32(JSContext *ctx, JSValueConst rec, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, rec, name);
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

JSValue dom_edit_list(JSContext *ctx)
{
    JSValue list = JS_NewArray(ctx);

    CHECK(!JS_IsException(list), "DOM edit: OOM building a list");
    return list;
}

uint32_t dom_edit_count(JSContext *ctx, JSValueConst list) { return de_u32(ctx, list, "length"); }

static JSValue de_new(JSContext *ctx, JSValueConst list, int op, lxb_dom_node_t *node)
{
    JSValue rec = idl_slots_new(ctx);

    CHECK(!JS_IsException(rec), "DOM edit: OOM building a change");
    de_set(ctx, rec, "op", JS_NewInt32(ctx, op));
    de_set_node(ctx, rec, "node", node);
    JS_DefinePropertyValueUint32(ctx, list, dom_edit_count(ctx, list), JS_DupValue(ctx, rec), JS_PROP_C_W_E);
    return rec;
}

void dom_edit_text(JSContext *ctx, JSValueConst list, lxb_dom_node_t *text, uint32_t at, uint32_t count, JSValueConst with)
{
    JSValue rec = de_new(ctx, list, OP_TEXT, text);

    de_set(ctx, rec, "at", JS_NewUint32(ctx, at));
    de_set(ctx, rec, "count", JS_NewUint32(ctx, count));
    de_set(ctx, rec, "inserted", JS_DupValue(ctx, with));
    JS_FreeValue(ctx, rec);
}

static void de_set_place(JSContext *ctx, JSValueConst rec, lxb_dom_node_t *parent, lxb_dom_node_t *before)
{
    de_set_node(ctx, rec, "parent", parent);
    de_set_node(ctx, rec, "before", before);
}

void dom_edit_insert(JSContext *ctx, JSValueConst list, lxb_dom_node_t *node, lxb_dom_node_t *parent, lxb_dom_node_t *before)
{
    JSValue rec = de_new(ctx, list, OP_INSERT, node);

    de_set_place(ctx, rec, parent, before);
    JS_FreeValue(ctx, rec);
}

void dom_edit_remove(JSContext *ctx, JSValueConst list, lxb_dom_node_t *node)
{
    JS_FreeValue(ctx, de_new(ctx, list, OP_REMOVE, node));
}

void dom_edit_attributes(JSContext *ctx, JSValueConst list, lxb_dom_node_t *node, lxb_dom_node_t *from)
{
    JSValue rec = de_new(ctx, list, OP_ATTRIBUTES, node);

    de_set_node(ctx, rec, "from", from);
    JS_FreeValue(ctx, rec);
}

void dom_edit_append(JSContext *ctx, JSValueConst list, JSValueConst more)
{
    uint32_t n = dom_edit_count(ctx, more), at = dom_edit_count(ctx, list), i;

    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, list, at + i, JS_GetPropertyUint32(ctx, more, i), JS_PROP_C_W_E);
}

/* ---- the machine --------------------------------------------------------------------------------------------- */

#define DE_STAGES(X) \
    X(DE_NEXT, "an editing command's changes (the next one, a text's replacement made in place)") \
    NODE_INSERT_ALGO_STAGES(X, DE_IN, "an editing command's insertion") \
    NODE_REMOVE_ALGO_STAGES(X, DE_RM, "an editing command's removal")
enum { IDL_STEP_STAGE_BASE(DE_STAGES) DE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DE_STEPS[] = { DE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint32_t        done;
    NodeInsertState in;
    NodeRemoveState rm;
} DomEditState;

static int g_stepid = -1;

/* The data of `n` in [`at`, `at` + `count`), as a string. Owned. */
static JSValue de_data(JSContext *ctx, const lxb_dom_node_t *n, uint32_t at, uint32_t count)
{
    const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)n;
    size_t from = node_cd_byte_of(n, at), to = node_cd_byte_of(n, at + count);

    return JS_NewStringLen(ctx, (const char *)cd->data.data + from, to - from);
}

/* Replaces the text of the change `rec`, or puts back what it replaced. Nothing where a script changed the text since. */
static void de_replace(JSContext *ctx, JSValueConst rec, lxb_dom_node_t *n, bool back)
{
    uint32_t at = de_u32(ctx, rec, "at"), count = de_u32(ctx, rec, "count");
    JSValue with = JS_GetPropertyStr(ctx, rec, back ? "removed" : "inserted"), r;
    size_t len = 0;
    const char *s;

    if (JS_IsString(with) && at + count <= node_length(n)) {
        if (!back) de_set(ctx, rec, "removed", de_data(ctx, n, at, count));
        s = JS_ToCStringLen(ctx, &len, with);
        CHECK(s != NULL, "DOM edit: a text could not be read");
        /* What stands there once this change is made, for the one that takes it back. */
        {
            size_t units = 0;
            const uint16_t *u = JS_ToCStringLenUTF16(ctx, &units, with);

            CHECK(u != NULL, "DOM edit: a text could not be measured");
            JS_FreeCStringUTF16(ctx, u);
            de_set(ctx, rec, "count", JS_NewUint32(ctx, (uint32_t)units));
        }
        r = node_cd_replace_data(ctx, n, at, count, s, len);
        CHECK(!JS_IsException(r), "DOM edit: a replacement inside its text was refused");
        JS_FreeValue(ctx, r);
        JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, with);
}

static void de_attributes(lxb_dom_element_t *el, lxb_dom_element_t *from)
{
    lxb_dom_attr_t *a;

    for (a = from->first_attr; a != NULL; a = a->next) {
        size_t n = 0, len = 0;
        const lxb_char_t *name = lxb_dom_attr_qualified_name(a, &n), *value = lxb_dom_attr_value(a, &len);

        if (!lxb_dom_element_has_attribute(el, name, n))
            dom_cow_set_attribute(el, (const char *)name, value != NULL ? (const char *)value : "", len, JS_UNDEFINED);
    }
}

static int de_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                   JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DomEditState *s = st;
    JSValueConst list = argv[0];
    bool back = JS_ToBool(ctx, argv[1]);
    lxb_dom_node_t *n, *parent, *before;
    uint32_t count;
    int32_t op = 0;
    JSValue rec, v;

    (void)argc; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    if (hdr->stage >= DE_IN_TAKE && hdr->stage < DE_IN_TAKE + NODE_INSERT_PHASE_N)
        return node_insert_run(ctx, hdr, &s->in, DE_IN_TAKE);
    if (hdr->stage >= DE_RM_RANGES && hdr->stage < DE_RM_RANGES + NODE_REMOVE_PHASE_N)
        return node_remove_run(ctx, hdr, &s->rm, DE_RM_RANGES);
    DCHECK(hdr->stage == DE_NEXT, "an editing command's changes resumed at a stage they do not have");
    count = dom_edit_count(ctx, list);
    if (s->done == count) {
        *presult = JS_UNDEFINED;
        return JS_STEP_DONE;
    }
    rec = JS_GetPropertyUint32(ctx, list, back ? count - 1 - s->done : s->done);
    s->done++;
    v = JS_GetPropertyStr(ctx, rec, "op");
    JS_ToInt32(ctx, &op, v);
    JS_FreeValue(ctx, v);
    n = de_node(ctx, rec, "node");
    if (op == OP_ATTRIBUTES) {
        if (!back) de_attributes(lxb_dom_interface_element(n), lxb_dom_interface_element(de_node(ctx, rec, "from")));
    } else if (op == OP_TEXT) {
        de_replace(ctx, rec, n, back);
    } else if ((op == OP_INSERT) != back) {
        parent = de_node(ctx, rec, "parent");
        before = de_node(ctx, rec, "before");
        /* A script may have moved either since. */
        if (before != NULL && before->parent != parent) before = NULL;
        if (parent != NULL && n->parent == NULL && !node_is_inclusive_ancestor(n, parent))
            node_insert_start(hdr, &s->in, n, parent, before, /*suppress_observers*/ false, DE_IN_TAKE, DE_NEXT);
    } else if (n->parent != NULL) {
        if (op == OP_REMOVE) de_set_place(ctx, rec, n->parent, n->next);
        node_remove_start(hdr, &s->rm, n, /*suppress_observers*/ false, DE_RM_RANGES, DE_NEXT);
    }
    JS_FreeValue(ctx, rec);
    return JS_STEP_YIELD;
}

static void de_visit(JSContext *ctx, void *st, JSStepVisit *v) { node_insert_visit(ctx, &((DomEditState *)st)->in, v); }

static const char *de_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_insert_script_forbidden(stage, DE_IN_TAKE);
}

/* A declared step member, whose machine runs the insertion steps, the custom element reactions and the mutation observers a
   change to a tree owes after it. */
static const IdlStepDecl DOM_EDIT = { de_step, sizeof(DomEditState), de_visit, NULL, "an editing command's changes to the tree",
                                      DE_STEPS, .script_forbidden = de_script_forbidden };

void dom_edit_init(JSContext *ctx)
{
    static const IdlArgType TYPES[] = { IDL_ANY, IDL_BOOLEAN };

    DCHECK(g_stepid < 0, "dom_edit_init ran twice in one agent");
    g_stepid = idl_method_id_step(ctx, TYPES, 2, NULL, 0, &DOM_EDIT, 0);
    CHECK(g_stepid >= 0, "no step id for an editing command's changes");
    agent_state_id("event", &g_stepid, "the machine of an editing command's changes (core/editing/dom_edit.c)");
}

void dom_edit_free(void)
{
    DCHECK(g_stepid >= 0, "an editing command's changes were released in an agent that never declared them");
    g_stepid = -1;
}

JSValue dom_edit_function(JSContext *ctx)
{
    JSValue fn = idl_step_function(ctx, "applyEdits", g_stepid);

    CHECK(!JS_IsException(fn), "the function of an editing command's changes could not be allocated");
    return fn;
}
