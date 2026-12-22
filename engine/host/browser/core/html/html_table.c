/* HTML §4.9 "Tabular data"' members — see html_table.h. */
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
#include "core/html/html_table.h"
#include "core/idl_args.h"
#include "core/idl_index_arg.h"
#include "core/timing/thread_work.h"
#include "solver/concolic.h"

/* ---- the elements ------------------------------------------------------------------------------------------ */

static bool tb_tag_is(const lxb_dom_node_t *n, const char *name)
{
    size_t len = 0;
    const lxb_char_t *local;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_HTML) return false;
    local = lxb_dom_element_local_name(lxb_dom_interface_element((lxb_dom_node_t *)n), &len);
    return local && len == strlen(name) && memcmp(local, name, len) == 0;
}

/* Which group of the rows collection a table's child is in; TB_BODY is also the table's own `tr` children's. */
typedef enum { TB_NONE, TB_HEAD, TB_BODY, TB_FOOT } TbGroup;

static TbGroup tb_section(const lxb_dom_node_t *n)
{
    return tb_tag_is(n, "tbody") ? TB_BODY : tb_tag_is(n, "thead") ? TB_HEAD : tb_tag_is(n, "tfoot") ? TB_FOOT : TB_NONE;
}

static bool tb_is_table(const lxb_dom_node_t *n) { return tb_tag_is(n, "table"); }
bool html_table_is_row(const lxb_dom_node_t *n)  { return tb_tag_is(n, "tr"); }
bool html_table_is_body(const lxb_dom_node_t *n) { return tb_tag_is(n, "tbody"); }
bool html_table_is_cell(const lxb_dom_node_t *n) { return tb_tag_is(n, "td") || tb_tag_is(n, "th"); }

static bool tb_table_value(JSValueConst v)   { return tb_is_table(node_of(v)); }
static bool tb_section_value(JSValueConst v) { return tb_section(node_of(v)) != TB_NONE; }
static bool tb_row_value(JSValueConst v)     { return html_table_is_row(node_of(v)); }
static bool tb_cell_value(JSValueConst v)    { return html_table_is_cell(node_of(v)); }

/* The first node from `n` on, in one direction, that `is`; charged per node passed. */
static lxb_dom_node_t *tb_sibling(lxb_dom_node_t *n, bool forward, bool (*is)(const lxb_dom_node_t *))
{
    for (; n; n = forward ? n->next : n->prev) {
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        if (is(n)) return n;
    }
    return NULL;
}

static lxb_dom_node_t *tb_edge(lxb_dom_node_t *parent, bool forward)
{
    return forward ? parent->first_child : parent->last_child;
}

lxb_dom_node_t *html_table_adjacent_row(lxb_dom_node_t *table, lxb_dom_node_t *row, bool forward)
{
    TbGroup group = forward ? TB_HEAD : TB_FOOT;
    lxb_dom_node_t *c = tb_edge(table, forward);

    if (row) {
        lxb_dom_node_t *from = row->parent == table ? row : row->parent;

        DCHECK(html_table_is_row(row) && (row->parent == table || row->parent->parent == table),
               "the rows collection was walked from an element that is not in it");
        if (from != row) {
            row = tb_sibling(forward ? row->next : row->prev, forward, html_table_is_row);
            if (row) return row;
        }
        group = from == row ? TB_BODY : tb_section(from);
        c = forward ? from->next : from->prev;
    }
    for (; group >= TB_HEAD && group <= TB_FOOT; group += forward ? 1 : -1, c = tb_edge(table, forward)) {
        for (; c; c = forward ? c->next : c->prev) {
            thread_work_charge(THREAD_WORK_DOM_WALK, 1);
            if (group == TB_BODY && html_table_is_row(c)) return c;
            if (tb_section(c) != group) continue;
            row = tb_sibling(tb_edge(c, forward), forward, html_table_is_row);
            if (row) return row;
        }
    }
    return NULL;
}

static lxb_dom_node_t *tb_child(lxb_dom_node_t *parent, const char *name, bool forward)
{
    lxb_dom_node_t *c;

    for (c = tb_edge(parent, forward); c; c = forward ? c->next : c->prev) {
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        if (tb_tag_is(c, name)) return c;
    }
    return NULL;
}

/* ---- the getters that answer at once ----------------------------------------------------------------------- */

enum { TG_CAPTION, TG_HEAD, TG_FOOT, TG_ROWS, TG_BODIES, TG_SECTION_ROWS, TG_CELLS };

static JSValue js_table_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    static const struct { const char *member; bool (*is)(JSValueConst); const char *child; CollectionsTable coll; } G[] = {
        [TG_CAPTION]      = { "HTMLTableElement.caption", tb_table_value, "caption" },
        [TG_HEAD]         = { "HTMLTableElement.tHead", tb_table_value, "thead" },
        [TG_FOOT]         = { "HTMLTableElement.tFoot", tb_table_value, "tfoot" },
        [TG_ROWS]         = { "HTMLTableElement.rows", tb_table_value, NULL, COLLECTIONS_TABLE_ROWS },
        [TG_BODIES]       = { "HTMLTableElement.tBodies", tb_table_value, NULL, COLLECTIONS_TABLE_BODIES },
        [TG_SECTION_ROWS] = { "HTMLTableSectionElement.rows", tb_section_value, NULL, COLLECTIONS_TABLE_SECTION_ROWS },
        [TG_CELLS]        = { "HTMLTableRowElement.cells", tb_row_value, NULL, COLLECTIONS_TABLE_CELLS },
    };

    if (!G[magic].is(this_val))
        return JS_ThrowTypeError(ctx, "%s was reached on an element of another interface", G[magic].member);
    if (G[magic].child) return node_wrap(ctx, tb_child(node_of(this_val), G[magic].child, true));
    return collections_table(ctx, this_val, G[magic].coll);
}

/* ---- rowIndex, sectionRowIndex and cellIndex ---------------------------------------------------------------- */

enum { TI_ROW, TI_SECTION_ROW, TI_CELL };

#define TABLE_INDEX_ALGORITHM "HTML §4.9 Tabular data: rowIndex, sectionRowIndex and cellIndex"
#define TABLE_INDEX_STAGES(X) X(TI_WALK, TABLE_INDEX_ALGORITHM " (the members before this one, one per step)")
enum { IDL_STEP_STAGE_BASE(TABLE_INDEX_STAGES) TABLE_INDEX_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const TABLE_INDEX_STEPS[] = { TABLE_INDEX_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* Nodes of the element's own tree. */
typedef struct { lxb_dom_node_t *at; int32_t index; uint8_t begun; } TableIndexState;

static void table_index_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    (void)ctx; (void)st; (void)v;
}

static int js_table_index(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                          JSValue *presult, JSValue **out_cb, int *out_argc)
{
    TableIndexState *s = st;
    int op = idl_step_magic(hdr);
    lxb_dom_node_t *n = node_of(hdr->this_val), *p = n->parent, *table = NULL;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == TI_WALK, "a table index getter resumed into a stage it does not have");
    /* The table whose rows collection the element is counted in, or none for a count of its siblings. */
    if (op != TI_CELL && tb_is_table(p)) table = p;
    else if (op == TI_ROW && tb_section(p) != TB_NONE && tb_is_table(p->parent)) table = p->parent;
    else if (op == TI_ROW || (op == TI_SECTION_ROW && tb_section(p) == TB_NONE) ||
             (op == TI_CELL && !html_table_is_row(p))) {
        *presult = JS_NewInt32(ctx, -1);
        return JS_STEP_DONE;
    }
    if (!s->begun) { s->at = n; s->begun = 1; }
    s->at = table ? html_table_adjacent_row(table, s->at, false)
                  : tb_sibling(s->at->prev, false, op == TI_CELL ? html_table_is_cell : html_table_is_row);
    if (s->at) {
        s->index++;
        return JS_STEP_YIELD;
    }
    *presult = JS_NewInt32(ctx, s->index);
    return JS_STEP_DONE;
}

static const IdlStepDecl TABLE_INDEX_STEP = {
    js_table_index, sizeof(TableIndexState), table_index_visit, NULL, TABLE_INDEX_ALGORITHM, TABLE_INDEX_STEPS
};

/* ---- the edits --------------------------------------------------------------------------------------------- */

/* The members that change the table, as their declarations' magic. */
enum {
    TE_SET_CAPTION, TE_SET_HEAD, TE_SET_FOOT,
    TE_CREATE_CAPTION, TE_CREATE_HEAD, TE_CREATE_FOOT, TE_CREATE_BODY,
    TE_DELETE_CAPTION, TE_DELETE_HEAD, TE_DELETE_FOOT,
    TE_INSERT_ROW, TE_INSERT_SECTION_ROW, TE_INSERT_CELL,
    TE_DELETE_ROW, TE_DELETE_SECTION_ROW, TE_DELETE_CELL
};

#define TE_ALGORITHM "HTML §4.9 Tabular data"
#define TABLE_EDIT_STAGES(X) \
    X(TE_ENTRY, TE_ALGORITHM ": the arguments, and the child a member replaces, returns or removes") \
    X(TE_FIND,  TE_ALGORITHM ": the indexth element of the collection, one per step") \
    X(TE_RUN,   TE_ALGORITHM ": the next removal or insertion") \
    NODE_REMOVE_ALGO_STAGES(X, TE_RM, TE_ALGORITHM ": remove") \
    NODE_INSERT_ALGO_STAGES(X, TE_IN, TE_ALGORITHM ": insert")
enum { IDL_STEP_STAGE_BASE(TABLE_EDIT_STAGES) TABLE_EDIT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const TABLE_EDIT_STEPS[] = { TABLE_EDIT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    NodeInsertState ins;
    NodeRemoveState rm;
    IdlIndexChain   chain;            /* an unknown index */
    JSValue         made, body;       /* the member's result, and the tbody insertRow creates around it; owned once
                                         `begun` */
    lxb_dom_node_t *remove;           /* the element to remove first, or NULL */
    lxb_dom_node_t *insert;           /* the element to insert, or NULL when none is left */
    lxb_dom_node_t *parent, *before;  /* where it goes; for a member whose place depends on the removal, set at TE_RUN */
    lxb_dom_node_t *at;               /* the walk of TE_FIND */
    uint32_t        count;            /* the elements it passed */
    uint8_t         begun, counted;
} TableEditState;

static void table_edit_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    TableEditState *s = st;

    node_insert_visit(ctx, &s->ins, v);
    if (!s->begun) return;
    v->val(ctx, &s->made);
    v->val(ctx, &s->body);
}

static const char *table_edit_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_insert_script_forbidden(stage, TE_IN_TAKE);
}

/* "To create a table element given tableElement and localName". */
static JSValue table_edit_create(JSContext *ctx, const lxb_dom_node_t *subject, const char *name)
{
    JSContext *realm = document_realm_of(subject);

    /* A document of no browsing context has no realm of its own; the insert adopts the element. */
    return document_create_element_internal(realm ? realm : ctx, name, strlen(name));
}

/* The next element of the collection the member's index is into. */
static lxb_dom_node_t *table_edit_member(int op, lxb_dom_node_t *subject, lxb_dom_node_t *at, bool forward)
{
    bool cells = op == TE_INSERT_CELL || op == TE_DELETE_CELL;

    if (op == TE_INSERT_ROW || op == TE_DELETE_ROW) return html_table_adjacent_row(subject, at, forward);
    at = !at ? tb_edge(subject, forward) : forward ? at->next : at->prev;
    return tb_sibling(at, forward, cells ? html_table_is_cell : html_table_is_row);
}

static bool table_edit_inserts(int op)
{
    return op == TE_INSERT_ROW || op == TE_INSERT_SECTION_ROW || op == TE_INSERT_CELL;
}

/* The plan of an insertion at the end of the collection, whose last element is `last` or NULL. */
static int table_edit_plan_append(JSContext *ctx, TableEditState *s, int op, lxb_dom_node_t *subject,
                                  lxb_dom_node_t *last)
{
    s->parent = subject;
    if (op != TE_INSERT_ROW) return 0;
    if (last) { s->parent = last->parent; return 0; }
    s->parent = tb_child(subject, "tbody", false);
    if (s->parent) return 0;
    /* "Append tr to tbody. Append tbody to this." */
    s->body = table_edit_create(ctx, subject, "tbody");
    if (JS_IsException(s->body)) { s->body = JS_UNDEFINED; return -1; }
    s->parent = node_of(s->body);
    return 0;
}

/* The element an index names is found: `n` is it, or NULL at the collection's end after `last`. */
static int table_edit_found(JSContext *ctx, TableEditState *s, int op, lxb_dom_node_t *subject, lxb_dom_node_t *n,
                            lxb_dom_node_t *last)
{
    if (!table_edit_inserts(op)) {
        s->remove = n;
        return 0;
    }
    s->made = table_edit_create(ctx, subject, op == TE_INSERT_CELL ? "td" : "tr");
    if (JS_IsException(s->made)) { s->made = JS_UNDEFINED; return -1; }
    s->insert = node_of(s->made);
    if (!n) return table_edit_plan_append(ctx, s, op, subject, last);
    s->parent = n->parent;
    s->before = n;
    return 0;
}

/* Where a caption or section goes, once the one it replaces is gone. */
static void table_edit_place(int op, lxb_dom_node_t *table, TableEditState *s)
{
    lxb_dom_node_t *c;

    s->parent = table;
    s->before = NULL;
    if (op == TE_SET_CAPTION || op == TE_CREATE_CAPTION) {
        s->before = table->first_child;
    } else if (op == TE_SET_HEAD || op == TE_CREATE_HEAD) {
        for (c = table->first_child; c; c = c->next)
            if (c->type == LXB_DOM_NODE_TYPE_ELEMENT && !tb_tag_is(c, "caption") && !tb_tag_is(c, "colgroup")) break;
        s->before = c;
    } else if (op == TE_CREATE_BODY) {
        c = tb_child(table, "tbody", false);
        s->before = c ? c->next : NULL;
    }
}

static int js_table_edit(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                         JSValue *presult, JSValue **out_cb, int *out_argc)
{
    static const char *const CHILD[] = {
        [TE_SET_CAPTION] = "caption", [TE_CREATE_CAPTION] = "caption", [TE_DELETE_CAPTION] = "caption",
        [TE_SET_HEAD] = "thead", [TE_CREATE_HEAD] = "thead", [TE_DELETE_HEAD] = "thead",
        [TE_SET_FOOT] = "tfoot", [TE_CREATE_FOOT] = "tfoot", [TE_DELETE_FOOT] = "tfoot", [TE_CREATE_BODY] = "tbody",
    };
    TableEditState *s = st;
    int op = idl_step_magic(hdr);
    lxb_dom_node_t *subject = node_of(hdr->this_val);

    (void)argc; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(TABLE_EDIT_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(TE_ENTRY);
    s->made = s->body = JS_UNDEFINED;
    s->begun = 1;
    hdr->stage = TE_RUN;
    if (op <= TE_SET_FOOT) {
        if (!JS_IsNull(argv[0])) {
            s->insert = node_of(argv[0]);
            if (!tb_tag_is(s->insert, CHILD[op])) {
                JS_ThrowDOMException(ctx, "HierarchyRequestError", "Not a %s element.", CHILD[op]);
                return JS_STEP_ABRUPT;
            }
        }
        s->remove = tb_child(subject, CHILD[op], true);
    } else if (op <= TE_CREATE_BODY) {
        lxb_dom_node_t *present = op == TE_CREATE_BODY ? NULL : tb_child(subject, CHILD[op], true);

        if (present) {
            *presult = node_wrap(ctx, present);
            return JS_STEP_DONE;
        }
        s->made = table_edit_create(ctx, subject, CHILD[op]);
        if (JS_IsException(s->made)) { s->made = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        s->insert = node_of(s->made);
    } else if (op <= TE_DELETE_FOOT) {
        s->remove = tb_child(subject, CHILD[op], true);
    } else {
        hdr->stage = TE_FIND;
    }
    return JS_STEP_YIELD;

    STEP_ARM(TE_FIND);
    {
        uint32_t want = 0;
        lxb_dom_node_t *n;

        if (concolic_is(argv[0])) {
            bool past_end = false;
            int r;

            /* The chain's positions are the indices the algorithm admits: the collection's, and its end to insert at. */
            if (!s->counted) {
                s->at = table_edit_member(op, subject, s->at, true);
                if (s->at) { s->count++; return JS_STEP_YIELD; }
                s->counted = 1;
                s->count += table_edit_inserts(op);
            }
            /* Named residual. Not covered: an unknown index of −1, whose arm is the one that throws. Next diff
               builds: the chain over a `long`'s positions, −1 among them. Absence shows as: `table.insertRow(n)`, n
               unknown, with no world that appends by −1. */
            r = idl_index_chain_run(ctx, hdr, &s->chain, argv[0], s->count, TE_ALGORITHM, &want, &past_end);
            if (r) return r;
            if (past_end) want = UINT32_MAX;
            for (s->at = NULL, s->count = 0; !past_end && s->count < want; s->count++)
                s->at = table_edit_member(op, subject, s->at, true);
        } else {
            double d = 0;
            int r = idl_number_of(ctx, IDL_LONG, argv[0], &d);

            DCHECK(r == 1, "a converted `long` is neither unknown nor a number");
            if (d == -1) {
                n = table_edit_member(op, subject, NULL, false);
                hdr->stage = TE_RUN;
                return table_edit_found(ctx, s, op, subject, table_edit_inserts(op) ? NULL : n, n) < 0
                       ? JS_STEP_ABRUPT : JS_STEP_YIELD;
            }
            want = d < 0 ? UINT32_MAX : (uint32_t)d;
        }
        n = want == UINT32_MAX ? NULL : table_edit_member(op, subject, s->at, true);
        if (n && s->count < want) {
            s->at = n;
            s->count++;
            return JS_STEP_YIELD;
        }
        if (!n && (s->count < want || !table_edit_inserts(op))) {
            JS_ThrowDOMException(ctx, "IndexSizeError", "The index provided is outside the collection's bounds.");
            return JS_STEP_ABRUPT;
        }
        hdr->stage = TE_RUN;
        return table_edit_found(ctx, s, op, subject, n, s->at) < 0 ? JS_STEP_ABRUPT : JS_STEP_YIELD;
    }

    STEP_ARM(TE_RUN);
    if (s->remove) {
        lxb_dom_node_t *n = s->remove;

        s->remove = NULL;
        node_remove_start(hdr, &s->rm, n, /*suppress_observers*/ false, TE_RM_RANGES, TE_RUN);
        return JS_STEP_YIELD;
    }
    if (s->insert) {
        lxb_dom_node_t *n = s->insert;

        if (op <= TE_CREATE_BODY) table_edit_place(op, subject, s);
        s->insert = NULL;
        if (!node_pre_insert_start(ctx, hdr, &s->ins, n, s->parent, s->before, TE_IN_TAKE, TE_RUN))
            return JS_STEP_ABRUPT;
        if (!JS_IsUndefined(s->body) && s->parent == node_of(s->body)) {
            s->insert = s->parent;
            s->parent = subject;
        }
        return JS_STEP_YIELD;
    }
    *presult = s->made;
    s->made = JS_UNDEFINED;
    return JS_STEP_DONE;

    NODE_REMOVE_ALGO_STAGES(JS_STEP_STAGE_ARM, TE_RM, "")
    return node_remove_run(ctx, hdr, &s->rm, TE_RM_RANGES);

    NODE_INSERT_ALGO_STAGES(JS_STEP_STAGE_ARM, TE_IN, "")
    return node_insert_run(ctx, hdr, &s->ins, TE_IN_TAKE);
}

static const IdlStepDecl TABLE_EDIT_STEP = {
    js_table_edit, sizeof(TableEditState), table_edit_visit, NULL, TE_ALGORITHM, TABLE_EDIT_STEPS,
    .script_forbidden = table_edit_script_forbidden
};

/* ---- declare and install ----------------------------------------------------------------------------------- */

static int g_edit[TE_DELETE_CELL + 1], g_index[TI_CELL + 1];
static int g_declared = -1;   /* the first id, whose row in the agent's registry stands for them all */

static bool tb_caption_arg(JSContext *ctx, JSValueConst v) { (void)ctx; return tb_tag_is(node_of(v), "caption"); }
static bool tb_section_arg(JSContext *ctx, JSValueConst v) { (void)ctx; return tb_section_value(v); }

static void tb_edit_iface(int op)
{
    if (op == TE_INSERT_CELL || op == TE_DELETE_CELL) idl_this_iface(tb_row_value, "HTMLTableRowElement");
    else if (op == TE_INSERT_SECTION_ROW || op == TE_DELETE_SECTION_ROW)
        idl_this_iface(tb_section_value, "HTMLTableSectionElement");
    else idl_this_iface(tb_table_value, "HTMLTableElement");
}

void html_table_declare(JSContext *ctx)
{
    static const IdlArgType INDEX_ARG[1] = { IDL_LONG };
    int op;

    DCHECK(g_declared < 0, "html_table_declare ran twice in one agent");
    for (op = TE_SET_CAPTION; op <= TE_SET_FOOT; op++) {
        g_edit[op] = idl_setter_id_step(ctx, IDL_INTERFACE_NULLABLE, false, &TABLE_EDIT_STEP, op);
        if (op == TE_SET_CAPTION) idl_arg_iface(0, tb_caption_arg, "HTMLTableCaptionElement");
        else idl_arg_iface(0, tb_section_arg, "HTMLTableSectionElement");
        tb_edit_iface(op);
    }
    for (; op <= TE_DELETE_CELL; op++) {
        g_edit[op] = idl_method_id_step(ctx, INDEX_ARG, op >= TE_INSERT_ROW, NULL, 0, &TABLE_EDIT_STEP, op);
        if (table_edit_inserts(op)) {
            idl_optional_from(0);
            idl_arg_default(0, IDL_DEFAULT_MINUS_ONE, NULL);
        }
        tb_edit_iface(op);
    }
    for (op = TI_ROW; op <= TI_CELL; op++) {
        g_index[op] = idl_getter_id_step(ctx, &TABLE_INDEX_STEP, op);
        if (op == TI_CELL) idl_this_iface(tb_cell_value, "HTMLTableCellElement");
        else idl_this_iface(tb_row_value, "HTMLTableRowElement");
    }
    g_declared = g_edit[TE_SET_CAPTION];
    agent_state_id("element", &g_declared, "HTML §4.9 Tabular data's members");
}

void html_table_install(JSContext *ctx, JSValueConst proto, const char *iface)
{
    DCHECK(g_declared >= 0, "a table interface's members were installed before html_table_declare");
    if (!strcmp(iface, "HTMLTableElement")) {
        idl_install_accessor(ctx, proto, "caption", js_table_get, TG_CAPTION, g_edit[TE_SET_CAPTION]);
        idl_install_accessor(ctx, proto, "tHead", js_table_get, TG_HEAD, g_edit[TE_SET_HEAD]);
        idl_install_accessor(ctx, proto, "tFoot", js_table_get, TG_FOOT, g_edit[TE_SET_FOOT]);
        idl_install_accessor(ctx, proto, "tBodies", js_table_get, TG_BODIES, -1);
        idl_install_accessor(ctx, proto, "rows", js_table_get, TG_ROWS, -1);
        idl_install_method(ctx, proto, "createCaption", g_edit[TE_CREATE_CAPTION]);
        idl_install_method(ctx, proto, "createTBody", g_edit[TE_CREATE_BODY]);
        idl_install_method(ctx, proto, "createTFoot", g_edit[TE_CREATE_FOOT]);
        idl_install_method(ctx, proto, "createTHead", g_edit[TE_CREATE_HEAD]);
        idl_install_method(ctx, proto, "deleteCaption", g_edit[TE_DELETE_CAPTION]);
        idl_install_method(ctx, proto, "deleteRow", g_edit[TE_DELETE_ROW]);
        idl_install_method(ctx, proto, "deleteTFoot", g_edit[TE_DELETE_FOOT]);
        idl_install_method(ctx, proto, "deleteTHead", g_edit[TE_DELETE_HEAD]);
        idl_install_method(ctx, proto, "insertRow", g_edit[TE_INSERT_ROW]);
    }
    if (!strcmp(iface, "HTMLTableSectionElement")) {
        idl_install_accessor(ctx, proto, "rows", js_table_get, TG_SECTION_ROWS, -1);
        idl_install_method(ctx, proto, "deleteRow", g_edit[TE_DELETE_SECTION_ROW]);
        idl_install_method(ctx, proto, "insertRow", g_edit[TE_INSERT_SECTION_ROW]);
    }
    if (!strcmp(iface, "HTMLTableRowElement")) {
        idl_install_accessor_step(ctx, proto, "rowIndex", g_index[TI_ROW], -1);
        idl_install_accessor_step(ctx, proto, "sectionRowIndex", g_index[TI_SECTION_ROW], -1);
        idl_install_accessor(ctx, proto, "cells", js_table_get, TG_CELLS, -1);
        idl_install_method(ctx, proto, "deleteCell", g_edit[TE_DELETE_CELL]);
        idl_install_method(ctx, proto, "insertCell", g_edit[TE_INSERT_CELL]);
    }
    if (!strcmp(iface, "HTMLTableCellElement"))
        idl_install_accessor_step(ctx, proto, "cellIndex", g_index[TI_CELL], -1);
}

void html_table_free(void)
{
    agent_state_reached("element");
}
