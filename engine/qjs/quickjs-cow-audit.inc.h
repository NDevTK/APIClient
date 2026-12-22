/* The copy-on-write audit (quickjs.h's JS_CowAuditTake): a fingerprint of every heap thing a flow shares, taken with
   every delta off before its turn and again after it. The two are equal exactly when each write of the turn that
   reached a shared thing was captured, whichever C path made it, so a write path nobody listed is seen by what it
   leaves behind. Written by the flow graph's own bodies (FGWriter's `print`), so a class with a writer there is
   covered whole; a value is its bits, since the question is whether this slot was written and not what it means. */

enum { CA_HEAD, CA_RECORD, CA_PROPS, CA_PARTS };
static const char *const CA_PART_NAMES[CA_PARTS] = { "prototype or extensibility", "class record", "property" };

typedef struct {
    const void *p;
    uint32_t gen;
    uint16_t cls;       /* a JS object's class; 0 for a closure cell and a function body */
    uint8_t type;       /* JS_GC_OBJ_TYPE_* */
    uint8_t seen;       /* a JS object that stood at the fingerprint before this one */
    size_t at[CA_PARTS + 1];   /* each part's start in the bytes, and the end */
} CAThing;
struct JSCowAudit {
    CAThing *t;
    uint32_t n, cap;
    FGBuf b;
    long *bare;         /* per class: the shared objects whose record no writer reads */
    uint32_t n_bare;
};
typedef struct { uint32_t atom, flags; uint32_t tag; uint8_t bits[8]; } CAProp;
#define CA_PROP_BYTES 20

static void ca_value(FGBuf *out, JSValueConst v)
{
    const int tag = JS_VALUE_GET_NORM_TAG(v);
    uint8_t bits[8] = { 0 };

    if (JS_VALUE_HAS_REF_COUNT(v)) { const void *p = JS_VALUE_GET_PTR(v); memcpy(bits, &p, sizeof p); }
    else if (tag == JS_TAG_FLOAT64) { double d = JS_VALUE_GET_FLOAT64(v); memcpy(bits, &d, 8); }
    else if (tag == JS_TAG_SHORT_BIG_INT) { int64_t i = JS_VALUE_GET_SHORT_BIG_INT(v); memcpy(bits, &i, 8); }
    else { int32_t i = JS_VALUE_GET_INT(v); memcpy(bits, &i, 4); }
    fg_u32(out, (uint32_t)tag);
    fg_put(out, bits, sizeof bits);
}
static void ca_ptr(FGBuf *out, const void *p) { fg_put(out, &p, sizeof p); }

/* Whether an await's continuation can still resume `as`: it stands at that await. One that runs, or rests in a call or
   at a back edge, is on its own flow's chain, and the closures of its earlier awaits, which still name it, are spent. */
static bool ca_awaits(const JSAsyncFunctionData *as)
{
    const JSObject *f;
    const JSFunctionBytecode *b;
    const uint8_t *pc = as->func_state.frame.cur_pc;

    if (!as->is_active || !pc) return false;
    f = JS_VALUE_GET_OBJ(as->func_state.frame.cur_func);
    b = f->u.func.function_bytecode;
    return pc > b->byte_code_buf && pc[-1] == OP_await;
}

/* The class record of `p`, by the writer its class has. A class of this file with none is its record's bytes, which
   say whether it was written; a host class with none is only counted. */
static void ca_record(FGWriter *w, FGBuf *out, JSObject *p, JSCowAudit *a)
{
    JSRuntime *rt = w->ctx->rt;
    const JSRecordLayout *l = rt->class_array[p->class_id].record;

    switch (p->class_id) {
    case JS_CLASS_OBJECT: case JS_CLASS_ARRAY: case JS_CLASS_ARGUMENTS: case JS_CLASS_MAPPED_ARGUMENTS: return;
    case JS_CLASS_ERROR: fg_u8(out, p->is_uncatchable_error); ca_value(out, p->u.object_data); return;
    case JS_CLASS_NUMBER: case JS_CLASS_STRING: case JS_CLASS_BOOLEAN: case JS_CLASS_SYMBOL: case JS_CLASS_DATE:
    case JS_CLASS_BIG_INT: ca_value(out, p->u.object_data); return;
    case JS_CLASS_REGEXP:
        ca_ptr(out, p->u.regexp.pattern);
        ca_ptr(out, p->u.regexp.bytecode);
        return;
    case JS_CLASS_PROMISE: fg_promise(w, out, p); return;
    case JS_CLASS_PROMISE_RESOLVE_FUNCTION: case JS_CLASS_PROMISE_REJECT_FUNCTION:
        ca_value(out, p->u.promise_function_data->promise);
        fg_u8(out, p->u.promise_function_data->presolved->already_resolved);
        return;
    case JS_CLASS_MAP: case JS_CLASS_SET: fg_map(w, out, p); return;
    case JS_CLASS_C_FUNCTION: fg_cfunc(w, out, p); return;
    case JS_CLASS_C_FUNCTION_DATA: fg_cdata(w, out, p); return;
    case JS_CLASS_DISPOSABLE_STACK: case JS_CLASS_ASYNC_DISPOSABLE_STACK: {   /* its list is a new block at each switch */
        const JSDisposableStack *ds = p->u.opaque;

        fg_u8(out, ds ? ds->disposed : 0);
        for (int i = 0; ds && i < ds->resource_count; i++) {
            ca_value(out, ds->resources[i].value);
            ca_value(out, ds->resources[i].method);
            fg_u8(out, ds->resources[i].hint);
        }
        return;
    }
    case JS_CLASS_ARRAY_BUFFER: if (!fg_abuf_host_block(p->u.array_buffer)) { fg_abuf(w, out, p); return; } break;
    case JS_CLASS_ASYNC_FUNCTION_RESOLVE: case JS_CLASS_ASYNC_FUNCTION_REJECT: {
        const JSAsyncFunctionData *as = p->u.async_function_data;

        ca_ptr(out, ca_awaits(as) ? as : NULL);
        ca_ptr(out, ca_awaits(as) ? as->func_state.frame.cur_pc : NULL);
        return;
    }
    case JS_CLASS_GENERATOR: {
        const JSGeneratorData *g = p->u.generator_data;
        const bool rests = g && (g->state == JS_GENERATOR_STATE_SUSPENDED_START ||
                                 g->state == JS_GENERATOR_STATE_SUSPENDED_YIELD ||
                                 g->state == JS_GENERATOR_STATE_SUSPENDED_YIELD_STAR);

        fg_u8(out, g ? 1 + g->state : 0);
        ca_ptr(out, rests ? g->func_state.frame.cur_pc : NULL);
        return;
    }
    case JS_CLASS_WEAKMAP: case JS_CLASS_WEAKSET: {   /* in no order: a record put back at a switch goes to the end */
        const JSMapState *s = p->u.map_state;
        struct list_head *el;
        uint64_t sum = 0;

        list_for_each(el, &s->records) {
            const JSMapRecord *mr = list_entry(el, JSMapRecord, link);
            const uint64_t k = (uintptr_t)JS_VALUE_GET_PTR(mr->key), v = (uintptr_t)JS_VALUE_GET_PTR(mr->value);

            if (!mr->empty) sum += (k * 1099511628211ULL ^ v) * 0x9E3779B97F4A7C15ULL;
        }
        fg_u32(out, s->record_count);
        fg_put(out, &sum, sizeof sum);
        return;
    }
    case JS_CLASS_DATAVIEW: {
        const JSTypedArray *ta = p->u.typed_array;

        ca_ptr(out, ta->buffer);
        fg_u32(out, ta->offset);
        fg_u32(out, ta->length);
        fg_u8(out, ta->track_rab);
        return;
    }
    }
    if (js_class_has_bytecode(p->class_id)) { fg_closure(w, out, p); return; }
    if (l && p->u.opaque) {
        const JSRecordLayout *v = js_record_concrete(l, p->u.opaque);

        w->rec_owner = p;
        fg_record(w, out, p->u.opaque, v);
        w->rec_owner = NULL;
        return;
    }
    if (!p->u.opaque) return;
    if (p->class_id < JS_CLASS_INIT_COUNT && !is_typed_array(p->class_id)) {
        fg_put(out, p->u.opaque, js_malloc_usable_size_rt(rt, p->u.opaque));
        return;
    }
    ca_ptr(out, p->u.opaque);
    if (is_typed_array(p->class_id)) return;   /* its bytes are its buffer's */
    if (p->class_id >= a->n_bare) {
        a->bare = fg_grow(a->bare, sizeof *a->bare * (p->class_id + 1u));
        memset(a->bare + a->n_bare, 0, sizeof *a->bare * (p->class_id + 1u - a->n_bare));
        a->n_bare = p->class_id + 1u;
    }
    a->bare[p->class_id]++;
}

static CAThing *ca_push(JSCowAudit *a, const void *p, uint32_t gen, uint16_t cls, uint8_t type)
{
    if (a->n == a->cap) {
        a->cap = a->cap ? a->cap * 2 : 4096;
        a->t = fg_grow(a->t, sizeof *a->t * a->cap);
    }
    a->t[a->n] = (CAThing){ .p = p, .gen = gen, .cls = cls, .type = type };
    for (int i = 0; i <= CA_PARTS; i++) a->t[a->n].at[i] = a->b.len;
    return &a->t[a->n++];
}

static int ca_index_cmp(const void *x, const void *y)
{
    uint32_t a, b;

    memcpy(&a, x, sizeof a);
    memcpy(&b, y, sizeof b);
    return a < b ? -1 : a > b;
}
/* One property of a shape, CA_PROP_BYTES of it. */
static void ca_prop(FGBuf *b, const JSShapeProperty *prs, const JSProperty *pr)
{
    const int kind = prs->flags & JS_PROP_TMASK;

    fg_u32(b, prs->atom);
    fg_u32(b, prs->flags);
    if (kind == JS_PROP_GETSET) {
        const uintptr_t g = (uintptr_t)pr->u.getset.getter, s = (uintptr_t)pr->u.getset.setter;
        const uint64_t both = (uint64_t)g * 1099511628211ULL ^ s;

        fg_u32(b, 0);
        fg_put(b, &both, 8);
    } else if (kind == JS_PROP_VARREF) {
        uint8_t bits[8] = { 0 };
        const void *vr = pr->u.var_ref;

        memcpy(bits, &vr, sizeof vr);
        fg_u32(b, 0);
        fg_put(b, bits, 8);
    } else if (kind == JS_PROP_AUTOINIT) {
        const uint64_t none = 0;

        fg_u32(b, 0);
        fg_put(b, &none, 8);
    } else {
        ca_value(b, pr->u.value);
    }
}

static void ca_object(FGWriter *w, JSCowAudit *a, JSObject *p)
{
    CAThing *t = ca_push(a, p, p->flow_gen, p->class_id, JS_GC_OBJ_TYPE_JS_OBJECT);
    JSShape *sh = p->shape;
    JSShapeProperty *prs = get_shape_prop(sh);
    FGBuf *b = &a->b;

    t->seen = p->audit_seen;
    p->audit_seen = 1;
    ca_ptr(b, sh->proto);
    fg_u8(b, p->extensible);
    t->at[CA_RECORD] = b->len;
    ca_record(w, b, p, a);
    t->at[CA_PROPS] = b->len;
    /* An index is one key whether the array holds it dense or in its shape, since one world's write can move every
       world's elements from the one to the other: the indices first, in rising order, and the other keys as they
       stand. */
    if (p->fast_array && !is_typed_array(p->class_id)) {
        for (uint32_t k = 0; k < p->u.array.count; k++) {
            fg_u32(b, __JS_AtomFromUInt32(k));
            fg_u32(b, JS_PROP_C_W_E);
            ca_value(b, p->u.array.u.values[k]);
        }
    }
    for (int i = 0; i < sh->prop_count; i++)
        if (__JS_AtomIsTaggedInt(prs[i].atom)) ca_prop(b, &prs[i], &p->prop[i]);
    qsort(b->b + t->at[CA_PROPS], (b->len - t->at[CA_PROPS]) / CA_PROP_BYTES, CA_PROP_BYTES, ca_index_cmp);
    for (int i = 0; i < sh->prop_count; i++)
        if (prs[i].atom != JS_ATOM_NULL && !__JS_AtomIsTaggedInt(prs[i].atom)) ca_prop(b, &prs[i], &p->prop[i]);
    t->at[CA_PARTS] = b->len;
}

JSCowAudit *JS_CowAuditTake(JSContext *ctx, uint32_t fork_gen)
{
    JSRuntime *rt = ctx->rt;
    JSCowAudit *a = calloc(1, sizeof *a);
    JSFlowGraph *g = calloc(1, sizeof *g);
    FGWriter *w = calloc(1, sizeof *w);
    struct list_head *el;

    CHECK(a != NULL && g != NULL && w != NULL, "cow audit: OOM opening a fingerprint of the shared heap");
    w->ctx = ctx; w->g = g; w->survey = true; w->print = true;
    list_for_each(el, &rt->gc_obj_list) {
        JSGCObjectHeader *gp = list_entry(el, JSGCObjectHeader, link);

        if (JS_GC_TYPE(gp) == JS_GC_OBJ_TYPE_JS_OBJECT) {
            JSObject *p = (JSObject *)gp;

            if (p->flow_gen <= fork_gen) ca_object(w, a, p);
        } else if (JS_GC_TYPE(gp) == JS_GC_OBJ_TYPE_VAR_REF) {
            const JSVarRef *vr = (const JSVarRef *)gp;

            if (vr->flow_gen > fork_gen || !vr->is_detached) continue;
            CAThing *t = ca_push(a, vr, vr->flow_gen, 0, JS_GC_OBJ_TYPE_VAR_REF);
            ca_value(&a->b, vr->value);
            for (int i = CA_RECORD + 1; i <= CA_PARTS; i++) t->at[i] = a->b.len;
        } else if (JS_GC_TYPE(gp) == JS_GC_OBJ_TYPE_FUNCTION_BYTECODE) {
            const JSFunctionBytecode *fb = (const JSFunctionBytecode *)gp;

            if (fb->flow_gen > fork_gen) continue;
            CAThing *t = ca_push(a, fb, fb->flow_gen, 0, JS_GC_OBJ_TYPE_FUNCTION_BYTECODE);
            fg_u8(&a->b, fb->mark.entered);
            fg_put(&a->b, &fb->mark.epoch, sizeof fb->mark.epoch);
            for (int i = CA_RECORD + 1; i <= CA_PARTS; i++) t->at[i] = a->b.len;
        }
    }
    fg_writer_free(w);
    JS_FlowGraphFree(ctx, g);
    return a;
}

void JS_CowAuditFree(JSCowAudit *a)
{
    if (!a) return;
    (free)(a->t);
    (free)(a->b.b);
    (free)(a->bare);
    (free)(a);
}

uint32_t JS_CowAuditThings(const JSCowAudit *a) { return a->n; }

/* The first property in which `x` and `y` differ, or 0 when they differ in none that a world could have written: a
   lazy slot one world realized is realized for every world (JS_AutoInitProperty), so what it became is no write. */
static JSAtom ca_prop_differs(const JSCowAudit *a, const CAThing *x, const JSCowAudit *b, const CAThing *y)
{
    size_t i = x->at[CA_PROPS], j = y->at[CA_PROPS];

    for (; i < x->at[CA_PARTS] || j < y->at[CA_PARTS]; i += CA_PROP_BYTES, j += CA_PROP_BYTES) {
        CAProp p = { 0 }, q = { 0 };

        if (i < x->at[CA_PARTS]) memcpy(&p, a->b.b + i, CA_PROP_BYTES);
        if (j < y->at[CA_PARTS]) memcpy(&q, b->b.b + j, CA_PROP_BYTES);
        if (p.atom == q.atom && (p.flags & JS_PROP_TMASK) == JS_PROP_AUTOINIT) continue;
        if (memcmp(&p, &q, CA_PROP_BYTES)) return p.atom ? p.atom : q.atom;
    }
    return JS_ATOM_NULL;
}

void JS_CowAuditCompare(JSContext *ctx, const JSCowAudit *before, const JSCowAudit *after, JSCowAuditDiff *diff,
                        void *opaque)
{
    FGMap at = { 0 };

    for (uint32_t i = 0; i < after->n; i++) fg_map_put(&at, after->t[i].p, i);
    for (uint32_t i = 0; i < before->n; i++) {
        const CAThing *x = &before->t[i], *y;
        uint32_t k;
        char prop[64], ident[JS_CREATION_NAME_MAX] = "";

        /* Freed in the turn, or its storage taken by a thing born in it. */
        if (!fg_map_get(&at, x->p, &k)) continue;
        y = &after->t[k];
        if (y->gen != x->gen || y->type != x->type || y->cls != x->cls) continue;
        if (y->type == JS_GC_OBJ_TYPE_JS_OBJECT && !y->seen) continue;
        /* A wrapper whose record is gone: the thing it stood for went with the world that made it (a sold flow's nodes),
           and no other world can name it. */
        if (x->cls >= JS_CLASS_INIT_COUNT && x->at[CA_RECORD + 1] > x->at[CA_RECORD] &&
            y->at[CA_RECORD + 1] == y->at[CA_RECORD]) continue;
        /* A generator that was running is on the chain of the flow that ran it, which alone moves this record on: a
           fork inside its body gives the sibling a record of its own (clone_deep_flow). */
        if (x->cls == JS_CLASS_GENERATOR && before->b.b[x->at[CA_RECORD]] == 1 + JS_GENERATOR_STATE_EXECUTING) continue;
        /* So is an async activation that was not at an await (ca_awaits), which this spent closure of it still names. */
        if (x->cls == JS_CLASS_ASYNC_FUNCTION_RESOLVE || x->cls == JS_CLASS_ASYNC_FUNCTION_REJECT) {
            const void *stood;

            memcpy(&stood, before->b.b + x->at[CA_RECORD], sizeof stood);
            if (stood == NULL) continue;
        }
        for (int part = 0; part < CA_PARTS; part++) {
            const size_t n = x->at[part + 1] - x->at[part], m = y->at[part + 1] - y->at[part];
            JSAtom key = JS_ATOM_NULL;

            if (n == m && !memcmp(before->b.b + x->at[part], after->b.b + y->at[part], n)) continue;
            if (part == CA_PROPS && (key = ca_prop_differs(before, x, after, y)) == JS_ATOM_NULL) continue;
            if (x->type == JS_GC_OBJ_TYPE_JS_OBJECT)
                JS_CreationName(ctx, js_object_value((JSObject *)x->p), ident, sizeof ident);
            diff(opaque, x->p, x->cls, x->type == JS_GC_OBJ_TYPE_VAR_REF ? "closure cell"
                                 : x->type == JS_GC_OBJ_TYPE_FUNCTION_BYTECODE ? "function body's mark" : CA_PART_NAMES[part],
                 key ? JS_AtomGetStr(ctx, prop, sizeof prop, key) : "", ident);
        }
    }
    (free)(at.s);
}

long JS_CowAuditBare(const JSCowAudit *a, uint32_t class_id) { return class_id < a->n_bare ? a->bare[class_id] : 0; }
uint32_t JS_CowAuditBareClasses(const JSCowAudit *a) { return a->n_bare; }
