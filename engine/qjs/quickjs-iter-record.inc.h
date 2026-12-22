/* The iteration records kept whole across a world's switch (JS_IterStateSave): an Iterator Helper's, Iterator.concat's,
   Iterator.zip's and a RegExp String Iterator's, and a proxy's, whose handler Proxy.revocable's function revokes. Each is one flat allocation whose address outlives every switch, since
   a drive in progress names it, so a switch copies the bytes in place and moves only the references they hold. */

typedef void JSIterRecVisit(void *opaque, JSValue *v);

/* The bytes of the record `rec` of class `cls`; `fn`, when there is one, is given each value slot it owns. */
static size_t js_iter_rec_walk(JSClassID cls, void *rec, JSIterRecVisit *fn, void *opaque)
{
#define REC_SLOT(v) do { if (fn) fn(opaque, &(v)); } while (0)
    switch (cls) {
    case JS_CLASS_ITERATOR_HELPER: {
        JSIteratorHelperData *it = rec;

        REC_SLOT(it->obj); REC_SLOT(it->next); REC_SLOT(it->func); REC_SLOT(it->inner); REC_SLOT(it->inner_next);
        REC_SLOT(it->cb_value); REC_SLOT(it->res_obj);
        for (int k = 0; k < 3; k++) REC_SLOT(it->ask[k]);
        return sizeof *it;
    }
    case JS_CLASS_ITERATOR_CONCAT: {
        JSIteratorConcatData *it = rec;

        REC_SLOT(it->iter); REC_SLOT(it->next);
        for (uint32_t i = it->index; i < it->count; i++) REC_SLOT(it->values[i]);
        return sizeof *it + it->count * sizeof it->values[0];
    }
    case JS_CLASS_ITERATOR_ZIP: {
        JSIteratorZipData *it = rec;
        JSValue *slots = (JSValue *)(it + 1);

        for (uint32_t i = 0; i < it->count * 3; i++) REC_SLOT(slots[i]);
        return sizeof *it + (size_t)it->count * 3 * sizeof *slots;   /* its keys are written once, at creation */
    }
    case JS_CLASS_REGEXP_STRING_ITERATOR: {
        JSRegExpStringIteratorData *it = rec;

        REC_SLOT(it->iterating_regexp); REC_SLOT(it->iterated_string);
        return sizeof *it;
    }
    case JS_CLASS_PROXY: {
        JSProxyData *it = rec;

        REC_SLOT(it->target); REC_SLOT(it->handler);
        return sizeof *it;
    }
    default:
        DFAIL("a class with no flat iteration record was asked for one — build its arm in js_iter_rec_walk");
        return 0;
    }
#undef REC_SLOT
}
static void js_iter_rec_dup(void *opaque, JSValue *v) { (void)opaque; js_dup(*v); }
static void js_iter_rec_unref(void *opaque, JSValue *v) { JS_FreeValueRT(opaque, *v); }

static void *js_iter_rec_blob(JSContext *ctx, const JSObject *p)
{
    const size_t n = js_iter_rec_walk(p->class_id, p->u.opaque, NULL, NULL);
    void *st = js_malloc(ctx, n);

    if (!st) return NULL;
    memcpy(st, p->u.opaque, n);
    js_iter_rec_walk(p->class_id, st, js_iter_rec_dup, NULL);
    return st;
}

/* The old bytes are set aside first: giving their references back can free what the new ones reach. */
static void js_iter_rec_put(JSContext *ctx, JSObject *p, const void *st)
{
    void *rec = p->u.opaque;
    const size_t n = js_iter_rec_walk(p->class_id, rec, NULL, NULL);
    void *was = js_malloc_rt(ctx->rt, n);

    CHECK(was != NULL, "OOM switching an iteration record between two worlds");
    DCHECK(n == js_iter_rec_walk(p->class_id, (void *)st, NULL, NULL),
           "an iteration record changed its length between two worlds — its count is written once, at creation");
    memcpy(was, rec, n);
    memcpy(rec, st, n);
    js_iter_rec_walk(p->class_id, rec, js_iter_rec_dup, NULL);
    js_iter_rec_walk(p->class_id, was, js_iter_rec_unref, ctx->rt);
    js_free_rt(ctx->rt, was);
}

static void js_iter_rec_drop(JSRuntime *rt, JSClassID cls, void *st)
{
    js_iter_rec_walk(cls, st, js_iter_rec_unref, rt);
    js_free_rt(rt, st);
}
