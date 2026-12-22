/* The zone's view state applied to the presented document, one record at a time: the record's element found by a
 * tree-order walk of the document resting on one node per step, then the record performed by the DOM's own member, called
 * as a request so its IDL machinery runs its steps (the tree steps an insertion records among them): `#text` is
 * DOM §4.4 Interface Node's textContent setter, any other name DOM §4.9 Interface Element's setAttribute. The zone
 * composed both the document and the records, so an ID no element or two elements have is a broken contract. A walk
 * therefore begins where the last one ended and goes round the document, and records in tree order cost one walk of it
 * together (DOM §4.2.4's "the first element, in tree order, within node's descendants, whose ID is elementId"). The
 * document runs no script (the zone's policy admits none), so the members are the prototypes' own. */
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/frame/view_state.h"

#define VS_STAGES(X) \
    X(VS_RECORD, "the zone's view state: its next record (an element's ID, a name and a value)") \
    X(VS_FIND,   "DOM §4.2.4 the element whose ID is the record's, one node per step") \
    X(VS_CALL,   "the record's member called on its element: DOM §4.4 textContent's setter or DOM §4.9 " \
                 "setAttribute")
enum { VS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const VS_STEPS[] = { VS_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;              /* first: the driver writes the def and the operand bounds through it */
    uint32_t  next;             /* the next record's offset in the records argument; the block starts zeroed */
    uint32_t  id, id_len, name, name_len, value, value_len;   /* the current record's fields, as offsets */
    lxb_dom_node_t *root, *cursor, *begun;   /* the walk, and the node this record's began at; the nodes are the running
                                                flow's document's */
    uint8_t   cphase;           /* the member call's request phase */
    int       argc;             /* how many of `args` the call passes */
    JSValue   fn, self, args[2];     /* the member, its element and its arguments (owned while VS_CALL stands) */
    JSValue   cb[4];            /* the call's request buffer: [this, func, args...] */
} ViewStateApply;

static int g_view_state_stepid = -1;

static void vs_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ViewStateApply *s = st;
    int k;

    v->val(ctx, &s->fn);
    v->val(ctx, &s->self);
    v->val(ctx, &s->args[0]);
    v->val(ctx, &s->args[1]);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

/* The length of `p`'s span before its first `stop` byte, or `n` when it holds none. */
static size_t vs_field(const char *p, size_t n, char stop)
{
    const char *e = memchr(p, stop, n);

    return e ? (size_t)(e - p) : n;
}

bool view_state_records_valid(const char *records, size_t len)
{
    size_t at = 0;

    while (at < len) {
        size_t id = vs_field(records + at, len - at, '\t'), name, value;
        const char *nm;

        if (id == 0 || at + id == len || memchr(records + at, '\n', id)) return false;
        at += id + 1;
        name = vs_field(records + at, len - at, '\t');
        nm = records + at;
        if (name == 0 || at + name == len || memchr(nm, '\n', name)) return false;
        if (!(name == 5 && !memcmp(nm, "#text", 5)))
            for (size_t i = 0; i < name; i++)
                if (!((nm[i] >= 'a' && nm[i] <= 'z') || nm[i] == '-')) return false;
        at += name + 1;
        value = vs_field(records + at, len - at, '\n');
        if (at + value == len || memchr(records + at, '\t', value)) return false;
        at += value + 1;
    }
    return true;
}

/* The current record's ID, name and value as offsets into `r`, from s->next; false past the last record. */
static bool vs_take(ViewStateApply *s, const char *r, size_t len)
{
    size_t at = s->next;

    if (at == len) return false;
    s->id = (uint32_t)at;
    s->id_len = (uint32_t)vs_field(r + at, len - at, '\t');
    at += s->id_len + 1;
    s->name = (uint32_t)at;
    s->name_len = (uint32_t)vs_field(r + at, len - at, '\t');
    at += s->name_len + 1;
    s->value = (uint32_t)at;
    s->value_len = (uint32_t)vs_field(r + at, len - at, '\n');
    s->next = (uint32_t)(at + s->value_len + 1);
    return true;
}

/* VS_FIND's one node: true when `n` is an element whose ID is the record's. */
static bool vs_is_the_element(const ViewStateApply *s, const char *r, lxb_dom_node_t *n)
{
    const lxb_char_t *id;
    size_t len = 0;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    id = lxb_dom_element_id(lxb_dom_interface_element(n), &len);
    return id != NULL && len == s->id_len && !memcmp(id, r + s->id, len);
}

/* VS_RECORD: the next record taken and its walk begun where the last one ended, the first at the document element, or the
   machine done. */
static int vs_record(JSContext *ctx, ViewStateApply *s, const char *r, size_t len)
{
    if (!vs_take(s, r, len)) return JS_STEP_DONE;
    if (s->root == NULL) s->root = s->cursor = document_root_node(ctx);
    DCHECK(s->root != NULL, "the zone handed view state to a presented document with no document element — the "
                            "zone seats its document before it hands a record");
    s->begun = s->cursor;
    STEP_GOTO(s->hdr.stage, VS_FIND, NULL);
    return JS_STEP_YIELD;
}

/* The member `name` of the interface prototype `proto` (OWNED, released here): an accessor's setter when `setter`,
   else its data value. The prototypes are the realm's own and run no page code to read. */
static JSValue vs_member(JSContext *ctx, JSValue proto, const char *name, bool setter)
{
    JSPropertyDescriptor d;
    JSAtom a = JS_NewAtom(ctx, name);
    JSValue fn;
    int r;

    CHECK(a != JS_ATOM_NULL, "view state: OOM naming a DOM member");
    r = JS_GetOwnPropertyNoUserCode(ctx, &d, proto, a);
    JS_FreeAtom(ctx, a);
    JS_FreeValue(ctx, proto);
    DCHECKF(r == 1, "the realm's prototype has no own `%s` — the DOM declares it there", name);
    fn = setter ? d.setter : d.value;
    JS_FreeValue(ctx, setter ? d.value : d.setter);
    JS_FreeValue(ctx, d.getter);
    DCHECKF(JS_IsFunction(ctx, fn), "the DOM's `%s` is no function on its prototype", name);
    return fn;
}

/* VS_FIND: one node of the walk; at the record's element, its member call set up for VS_CALL. */
static int vs_find(JSContext *ctx, ViewStateApply *s, const char *r)
{
    if (!vs_is_the_element(s, r, s->cursor)) {
        s->cursor = node_next_in(s->cursor, s->root);
        if (s->cursor == NULL) s->cursor = s->root;
        CHECKF(s->cursor != s->begun, "the zone's view state names the ID `%.*s`, which no element of its document has — "
               "the zone composes the document and the records from one list of IDs", (int)s->id_len, r + s->id);
        return JS_STEP_YIELD;
    }
    s->self = node_wrap(ctx, s->cursor);
    CHECK(!JS_IsException(s->self), "view state: OOM wrapping a record's element");
    if (s->name_len == 5 && !memcmp(r + s->name, "#text", 5)) {
        s->fn = vs_member(ctx, node_proto(ctx), "textContent", true);
        s->args[0] = JS_NewStringLen(ctx, r + s->value, s->value_len);
        s->argc = 1;
    } else {
        s->fn = vs_member(ctx, element_proto(ctx), "setAttribute", false);
        s->args[0] = JS_NewStringLen(ctx, r + s->name, s->name_len);
        s->args[1] = JS_NewStringLen(ctx, r + s->value, s->value_len);
        s->argc = 2;
    }
    CHECK(!JS_IsException(s->args[0]) && !JS_IsException(s->args[1]), "view state: OOM making a record's values");
    STEP_GOTO(s->hdr.stage, VS_CALL, NULL);
    return JS_STEP_YIELD;
}

/* VS_CALL: the member called as a request; once it returns, the call's values released and the next record. */
static int vs_call(JSContext *ctx, ViewStateApply *s, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue result = JS_UNDEFINED;
    int rc = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), s->fn, s->self, s->argc, (JSValueConst *)s->args, in,
                           &result, out_cb, out_argc);

    if (rc > 0) return rc;
    DCHECK(rc == 0, "the zone's view state member threw — the zone writes only IDs, names and values it may");
    JS_FreeValue(ctx, result);
    JS_FreeValue(ctx, s->fn);
    JS_FreeValue(ctx, s->self);
    JS_FreeValue(ctx, s->args[0]);
    JS_FreeValue(ctx, s->args[1]);
    s->fn = s->self = s->args[0] = s->args[1] = JS_UNDEFINED;
    STEP_GOTO(s->hdr.stage, VS_RECORD, &s->cphase, NULL);
    return JS_STEP_YIELD;
}

static const JSTrampStepDef view_state_def;

static int vs_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ViewStateApply *s = st;
    const char *r;
    size_t len;

    STEP_DISPATCH(VS_STAGES, s->hdr.stage, view_state_def.algorithm, JS_STEP_ABRUPT);

    STEP_ARM(VS_RECORD);
    STEP_ARM(VS_FIND);
    JS_FreeValue(ctx, cb_result);
    r = (const char *)JS_GetArrayBuffer(ctx, &len, step_arg(&s->hdr, 0));
    DCHECK(r != NULL, "the zone's records are no buffer view_state_apply_flow made");
    return s->hdr.stage == VS_RECORD ? vs_record(ctx, s, r, len) : vs_find(ctx, s, r);

    STEP_ARM(VS_CALL);
    return vs_call(ctx, s, cb_result, out_cb, out_argc);
}

static const JSTrampStepDef view_state_def = {
    sizeof(ViewStateApply), vs_step, NULL, 0, .visit = vs_visit,   /* its completion is undefined */
    .algorithm = "the zone's view state applied to the presented document (DOM §4.4 textContent's setter, "
                 "DOM §4.9 setAttribute)",
    .steps = VS_STEPS,
    .host_steps = 1   /* minted only by view_state_apply_flow, never reachable from page code */
};

void view_state_init(JSContext *ctx)
{
    DCHECK(g_view_state_stepid < 0, "view_state_init ran twice in one agent");
    g_view_state_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &view_state_def);
    CHECK(g_view_state_stepid >= 0, "no step id for the zone's view state");
    agent_state_id("element", &g_view_state_stepid, "the zone's view state machine (core/frame/view_state.c)");
}

void view_state_free(void)
{
    DCHECK(g_view_state_stepid >= 0, "the zone's view state was released in an agent that never declared it");
    g_view_state_stepid = -1;
    agent_state_reached("element");   /* element.c's release puts this file's slot back */
}

JSValue *view_state_apply_flow(JSContext *ctx, const char *records, size_t len)
{
    JSValue fn, arg;
    JSValue *base;

    DCHECK(g_view_state_stepid >= 0, "the zone handed view state before view_state_init declared the machine");
    DCHECK(view_state_records_valid(records, len), "the zone's view state is not a list of records");
    fn = JS_NewCFunction2(ctx, NULL, "applyViewState", 1, JS_CFUNC_step, g_view_state_stepid);
    CHECK(!JS_IsException(fn), "the zone's view state function could not be allocated");
    /* A buffer, which each step reads in place where a string's bytes would be copied out of it. */
    arg = JS_NewArrayBufferCopy(ctx, (const uint8_t *)records, len);
    CHECK(!JS_IsException(arg), "the zone's view state could not be allocated");
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, 1, (JSValueConst *)&arg, false);
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, arg);
    CHECK(base != NULL, "the zone's view state frame could not be allocated");
    return base;
}
