/* The next link of an ordinary lookup walk. 10.1.8.1 OrdinaryGet step 2.a, 10.1.9.2 OrdinarySetWithOwnDescriptor
   step 1.a and 10.1.7.1 OrdinaryHasProperty step 3 each ask `obj.[[GetPrototypeOf]]()`, which for a class that
   computes its prototype is the class's answer, not the shape link (HTML §7.2.3.1's WindowProxy answers its
   Window's), where the class declares the walk may take it (get_prototype_walkable). Borrowed: the class holds
   what it answers, which the assert states, and a walk runs nothing between taking a link and reading it. The
   hook runs no page code (its declaration's contract), so a throw is not an answer any walk could report. */
static JSObject *js_walk_proto(JSContext *ctx, JSObject *p)
{
    const JSClassExoticMethods *em = js_exotic_getproto(ctx->rt, p);
    JSValue v;
    JSObject *q;

    if (likely(!em) || !em->get_prototype_walkable)
        return p->shape->proto;
    v = em->get_prototype(ctx, js_object_value(p));
    CHECK(!JS_IsException(v),
          "a class's [[GetPrototypeOf]] threw inside an ordinary lookup walk — the hook is declared to run none of "
          "the page's code, so the walk has no completion to hand the throw to");
    if (JS_IsNull(v))
        return NULL;
    DCHECK(JS_IsObject(v), "a class's [[GetPrototypeOf]] answered a link that is neither an Object nor null");
    q = JS_VALUE_GET_OBJ(v);
    DCHECK(JS_REF_COUNT(q) > 1,
           "a class's [[GetPrototypeOf]] answered a prototype it does not hold — the walk keeps a bare pointer to "
           "the link, so the answer's only reference cannot be the one the walk is about to drop");
    JS_FreeValue(ctx, v);
    return q;
}

/* return -1 (exception) or true/false */
static int JS_SetPrototypeInternal(JSContext *ctx, JSValueConst obj,
                                   JSValueConst proto_val, bool throw_flag)
{
    JSObject *proto, *p, *p1;
    const JSClassExoticMethods *em;
    JSShape *sh;

    if (throw_flag) {
        if (JS_VALUE_GET_TAG(obj) == JS_TAG_NULL ||
            JS_VALUE_GET_TAG(obj) == JS_TAG_UNDEFINED)
            goto not_obj;
    } else {
        if (!js_tag_is_object_cell(JS_VALUE_GET_TAG(obj)))
            goto not_obj;
    }
    p = JS_VALUE_GET_OBJ(obj);
    if (!js_tag_is_object_cell(JS_VALUE_GET_TAG(proto_val))) {
        if (JS_VALUE_GET_TAG(proto_val) != JS_TAG_NULL) {
        not_obj:
            JS_ThrowTypeErrorNotAnObject(ctx);
            return -1;
        }
        proto = NULL;
    } else {
        proto = JS_VALUE_GET_OBJ(proto_val);
    }

    if (throw_flag && !js_tag_is_object_cell(JS_VALUE_GET_TAG(obj)))
        return true;

    if (unlikely(p->class_id == JS_CLASS_PROXY))
        return js_proxy_setPrototypeOf(ctx, obj, proto_val, throw_flag);
    /* 10.4.7.2 SetImmutablePrototype ( obj, proto ) — for a class that COMPUTES its prototype
       (JSClassExoticMethods.get_prototype) there is no slot for a set to land in, so the only accepted value is
       the one step 1's `obj.[[GetPrototypeOf]]()` already answers. It is HERE, above the shape read, because
       the shape's link is NOT that answer for such a class: for HTML §7.2.3's WindowProxy it is the reading
       realm's own surface object, so `sh->proto == proto` below would report "already equal" for the wrong
       value and, worse, let every other value be WRITTEN into a link nothing reads any more — a mutation of the
       per-flow binding's stand-in that no flow's delta captures.
       Object.prototype's own arm below is the same clause (20.1.3 makes it an immutable prototype exotic
       object) reached from a different direction, which is why the two read alike. */
    em = js_exotic_getproto(ctx->rt, p);
    if (unlikely(em != NULL) && !em->prototype_slot_settable) {
        JSValue cur = em->get_prototype(ctx, obj);   /* step 1 */
        JSObject *cur_p;
        if (unlikely(JS_IsException(cur)))
            return -1;
        /* STEP 2's SameValue IS NOT DECIDABLE WHEN STEP 1 ANSWERED AN UNKNOWN, and the pointer test below
           would decide it anyway — always FALSE, because a derived prototype is a fresh allocation and never
           the object the page handed in. That is a fabrication of exactly the kind this class's own
           [[GetPrototypeOf]] was built to stop, one internal method further on: `Object.setPrototypeOf(rec,
           Base.prototype)` over a server-injected record reports the write as refused, and the throwing form
           raises a TypeError, at a line real Chrome does not refuse at.
           IT IS THE SAME TWO-COMPLETION QUESTION 7.3.21's step 6.c ASKS — "is this unknown that object?" —
           with nothing else attached, so what belongs here is that ask and not a walk: the outcome seam over
           `cur`, two completions, `real` unstated, the true arm returning true and the false arm falling
           through to step 3. It is a DCHECK and not a residual because the answer beneath it is WRONG rather
           than narrower: there is no case this door handles correctly today. */
        DCHECK(!js_value_is_concolic(cur),
               "10.4.7.2 SetImmutablePrototype ( obj, proto ) step 2 compares `proto` against a [[Prototype]] "
               "this engine does not know, and the comparison below answers it in C — always false, so the "
               "page is told its write was refused by a value nobody observed. Ask the outcome seam over the "
               "value step 1 returned, two completions, exactly as 7.3.21's link walk asks step 6.c");
        cur_p = JS_IsNull(cur) ? NULL : JS_VALUE_GET_OBJ(cur);
        JS_FreeValue(ctx, cur);
        if (cur_p == proto)                          /* step 2: SameValue(proto, current) over Object|null */
            return true;
        if (throw_flag) {
            char cbuf[ATOM_GET_STR_BUF_SIZE];
            JS_ThrowTypeError(ctx, "the prototype of a '%s' is computed and cannot be set",
                              JS_AtomGetStrRT(ctx->rt, cbuf, sizeof(cbuf),
                                              ctx->rt->class_array[p->class_id].class_name));
            return -1;
        }
        return false;                                /* step 3 */
    }
    sh = p->shape;
    if (sh->proto == proto)
        return true;
    if (p == JS_VALUE_GET_OBJ(ctx->class_proto[JS_CLASS_OBJECT])) {
        if (throw_flag) {
            JS_ThrowTypeError(ctx, "'Immutable prototype object \'Object.prototype\' cannot have their prototype set'");
            return -1;
        }
        return false;
    }
    if (!p->extensible) {
        if (throw_flag) {
            JS_ThrowTypeError(ctx, "object is not extensible");
            return -1;
        } else {
            return false;
        }
    }
    if (proto) {
        /* check if there is a cycle */
        p1 = proto;
        do {
            if (p1 == p) {
                if (throw_flag) {
                    JS_ThrowTypeError(ctx, "circular prototype chain");
                    return -1;
                } else {
                    return false;
                }
            }
            /* Note: for Proxy objects, proto is NULL */
            p1 = p1->shape->proto;
        } while (p1 != NULL);
        js_dup(proto_val);
    }

    /* forced-exec: the object's own state, before this flow changes it. Here rather than earlier because every
       refusal above is a write that does not happen; `sh` is re-read below anyway, which it must be — a capture
       can grow the host's delta and a growth can reshape. */
    cow_capture_obj(ctx, p);
    if (js_shape_prepare_update(ctx, p, NULL))
        return -1;
    sh = p->shape;
    if (sh->proto)
        JS_FreeValue(ctx, js_object_value(sh->proto));
    sh->proto = proto;
    if (proto)
        proto->is_prototype = true;
    if (p->is_prototype)
        js_std_array_proto_touch(ctx->rt, p);
    return true;
}

/* THE OBJECT'S OWN STATE, SAVED AND PUT BACK — the three halves of one COW entry (see cow_capture_obj). It is
   engine-internal because two of the three are: `extensible` is a bit on the JSObject, the prototype lives on
   the SHAPE and is an owned reference, and `u.object_data` is a union member only some classes have. The blob
   holds a reference on each owned half, exactly as the record arm's does, because the same blob is restored
   more than once — a re-apply that had given its only reference away would be putting back freed values.
   THE RESTORE IS A SLOT WRITE AND NOT THE OPERATION, which is the same distinction JS_SetOwnSlotDesc draws:
   10.4.7.1's immutable-prototype refusal, 10.1.2's extensible test and the cycle check all belong to
   [[SetPrototypeOf]], and every one of them would REFUSE inside a context switch that has no flow to throw on —
   the flow whose baseline is being put back is very often the flow that froze the object. */
typedef struct JSObjState {
    uint8_t extensible;
    uint8_t has_data;      /* the class keeps an internal slot in u.object_data — never inferred from the value */
    JSObject *proto;       /* owned (NULL is a real prototype: Object.create(null)) */
    JSValue object_data;   /* owned; JS_UNDEFINED and unread when !has_data */
    JSString *re_pattern, *re_bytecode;   /* a RegExp's [[OriginalSource]] and compiled matcher, which `compile` replaces;
                                             owned, NULL for any other class */
} JSObjState;

void *JS_ObjStateSave(JSContext *ctx, JSValueConst obj)
{
    JSObject *p;
    JSObjState *st;

    DCHECK(js_tag_is_object_cell(JS_VALUE_GET_TAG(obj)), "an object-state capture on something that is not an object");
    p = JS_VALUE_GET_OBJ(obj);
    DCHECK(p->class_id != JS_CLASS_PROXY,
           "a COW delta is capturing a Proxy's own state: its prototype and its extensibility are TRAPS, so "
           "reading either here would run the page's code mid-context-switch with no flow base");
    st = js_malloc(ctx, sizeof(*st));
    if (!st)
        return NULL;
    st->extensible = p->extensible;
    st->proto = p->shape->proto;
    if (st->proto)
        js_dup(js_object_value(st->proto));
    st->has_data = js_class_has_object_data(p->class_id);
    st->object_data = st->has_data ? js_dup(p->u.object_data) : JS_UNDEFINED;
    st->re_pattern = p->class_id == JS_CLASS_REGEXP ? p->u.regexp.pattern : NULL;
    st->re_bytecode = st->re_pattern ? p->u.regexp.bytecode : NULL;
    if (st->re_pattern) {
        js_dup(JS_MKPTR(JS_TAG_STRING, st->re_pattern));
        js_dup(JS_MKPTR(JS_TAG_STRING, st->re_bytecode));
    }
    return st;
}

/* The prototype slot of `p` written as `proto` (borrowed; the slot takes its own reference): the shape link a
   class that computes its prototype keeps beside its answer, which [[SetPrototypeOf]] never writes for it.
   -1 where the reshape was refused. */
static int js_proto_slot_write(JSContext *ctx, JSObject *p, JSObject *proto)
{
    JSShape *sh;

    if (p->shape->proto == proto) return 0;
    if (js_shape_prepare_update(ctx, p, NULL)) return -1;
    sh = p->shape;
    if (proto) js_dup(js_object_value(proto));
    if (sh->proto) JS_FreeValue(ctx, js_object_value(sh->proto));
    sh->proto = proto;
    if (proto) proto->is_prototype = true;
    if (p->is_prototype) js_std_array_proto_touch(ctx->rt, p);
    return 0;
}

void JS_ObjStateRestore(JSContext *ctx, JSValueConst obj, void *blob)
{
    JSObject *p = JS_VALUE_GET_OBJ(obj);
    const JSObjState *st = blob;

    DCHECK(st != NULL, "an object's own state was re-applied before any unapply had recorded one — the context "
                       "switch that parked this flow did not run");
    DCHECK(st->has_data == js_class_has_object_data(p->class_id),
           "an object's captured state disagrees with its class about whether it keeps an internal slot — a "
           "JSObject does not change class, so the entry was read off a different object than it names");
    p->extensible = st->extensible;
    if (js_proto_slot_write(ctx, p, st->proto))
        CHECK_FAIL("a COW object-state restore could not reshape an object to put its PROTOTYPE back: a "
                   "dropped baseline prototype leaves one flow's __proto__ write standing for every sibling");
    if (st->has_data)
        set_value(ctx, &p->u.object_data, js_dup(st->object_data));
    if (st->re_pattern) {
        JSString *const pattern = p->u.regexp.pattern, *const bytecode = p->u.regexp.bytecode;

        js_dup(JS_MKPTR(JS_TAG_STRING, st->re_pattern));
        js_dup(JS_MKPTR(JS_TAG_STRING, st->re_bytecode));
        p->u.regexp.pattern = st->re_pattern;
        p->u.regexp.bytecode = st->re_bytecode;
        JS_FreeValue(ctx, JS_MKPTR(JS_TAG_STRING, pattern));
        JS_FreeValue(ctx, JS_MKPTR(JS_TAG_STRING, bytecode));
    }
}

void JS_ObjStateFree(JSRuntime *rt, void *blob)
{
    JSObjState *st = blob;

    if (!st)
        return;
    if (st->proto)
        JS_FreeValueRT(rt, js_object_value(st->proto));
    JS_FreeValueRT(rt, st->object_data);
    if (st->re_pattern) {
        JS_FreeValueRT(rt, JS_MKPTR(JS_TAG_STRING, st->re_pattern));
        JS_FreeValueRT(rt, JS_MKPTR(JS_TAG_STRING, st->re_bytecode));
    }
    js_free_rt(rt, st);
}

/* An object's key order, saved and put back (JSTimeTravelHooks.layout_state). §10.1.11.1 OrdinaryOwnPropertyKeys
   lists array indices ascending, then String and Symbol keys "in ascending chronological order of property
   creation", which is the order of their entries in the shape. So the blob is the shape's keys that are not array
   indices, in shape order; an index's place in the shape is not observable. It is a JSKeyOrder, so the many worlds
   that each add a key to one large object hold one list of its keys between them.
   Named residual. Not covered: a key removed or moved before the end, whose save and restore read every key after
   it and whose list shares only the keys before it. Next diff builds: the list as a balanced tree of runs. Absence
   shows as: the heap's bytes rising by an object's whole key count per world on a page that deletes the first key of
   a large shared object. */
typedef JSKeyOrder JSObjLayout;

/* Is the shape entry `prs` one whose order the layout records: a live key that is not an array index. */
static bool js_layout_orders(JSContext *ctx, const JSShapeProperty *prs)
{
    uint32_t idx;
    return prs->atom != JS_ATOM_NULL && !JS_AtomIsArrayIndex(ctx, &idx, prs->atom);
}

#if APICLIENT_DEV
/* Whether a shape's `order` holds the keys below `order_at` as they stand, asked of a small shape only. */
static bool js_key_order_stands(JSContext *ctx, JSShape *sh)
{
    const JSShapeProperty *prs = get_shape_prop(sh);
    JSKeyOrder live = { NULL, 0 };
    bool same;

    if (sh->order_at > 64) return true;
    for (int i = 0; i < sh->order_at; i++)
        if (js_layout_orders(ctx, &prs[i])) js_key_order_push(ctx->rt, &live, prs[i].atom, 64);
    same = js_key_order_equal(&live, &sh->order);
    js_key_run_free(ctx->rt, live.run);
    return same;
}
#endif

/* Brings a shape's `order` up to its last position. An entry is only ever added past the end; a removal shortens the
   list first (js_key_order_forget) and a compaction moves `order_at` with the entries. */
static const JSKeyOrder *js_key_order_read(JSContext *ctx, JSShape *sh)
{
    const JSShapeProperty *prs = get_shape_prop(sh);
    const uint32_t left = (uint32_t)(sh->prop_count - sh->order_at);

    DCHECK(js_key_order_stands(ctx, sh), "a shape's key order is not its keys below `order_at` — an entry moved or "
                                         "left without js_key_order_forget");
    for (; sh->order_at < sh->prop_count; sh->order_at++)
        if (js_layout_orders(ctx, &prs[sh->order_at]))
            js_key_order_push(ctx->rt, &sh->order, prs[sh->order_at].atom, left);
    return &sh->order;
}

/* The key at position `at` is about to leave the shape: its `order` ends before it. */
static void js_key_order_forget(JSContext *ctx, JSShape *sh, int at)
{
    const JSShapeProperty *prs = get_shape_prop(sh);
    uint32_t gone = 0;

    if (at >= sh->order_at) return;
    for (int i = at; i < sh->order_at; i++) gone += js_layout_orders(ctx, &prs[i]);
    js_key_order_cut(ctx->rt, &sh->order, sh->order.n - gone);
    sh->order_at = at;
}

/* A shape whose keys stand in the order `l` states takes `l` for its own. */
static void js_key_order_set(JSRuntime *rt, JSShape *sh, const JSObjLayout *l)
{
    JSKeyRun *was = sh->order.run;

    sh->order = js_key_order_dup(*l);
    sh->order_at = sh->prop_count;
    js_key_run_free(rt, was);
}

/* The keys of `l` in order, borrowed, in an array the caller frees; NULL for none. */
static JSAtom *js_layout_keys(JSContext *ctx, const JSObjLayout *l)
{
    JSAtom *keys = l->n ? js_malloc(ctx, sizeof *keys * l->n) : NULL;
    uint32_t n = l->n;

    CHECK(keys != NULL || !l->n, "OOM reading an object's saved key order");
    for (const JSKeyRun *r = l->run; r; r = r->parent) {
        if (n > r->from) memcpy(keys + r->from, r->keys, sizeof *keys * (n - r->from));
        n = n < r->from ? n : r->from;
    }
    return keys;
}

void *JS_ObjLayoutSave(JSContext *ctx, JSValueConst obj)
{
    JSObjLayout *l;

    DCHECK(js_tag_is_object_cell(JS_VALUE_GET_TAG(obj)), "a key-order capture on something that is not an object");
    l = js_malloc(ctx, sizeof(*l));
    if (!l)
        return NULL;
    *l = js_key_order_dup(*js_key_order_read(ctx, JS_VALUE_GET_OBJ(obj)->shape));
    return l;
}

/* The keys of `l`, or of `p`'s ordered shape entries when `l` is NULL, as text for a diagnostic. */
static void js_layout_render(JSContext *ctx, JSObject *p, const JSObjLayout *l, char *buf, size_t size)
{
    size_t at = 0;
    int i, n = l ? (int)l->n : p->shape->prop_count;
    JSAtom *keys = l ? js_layout_keys(ctx, l) : NULL;

    buf[0] = '\0';
    for (i = 0; i < n && at + 1 < size; i++) {
        const JSShapeProperty *prs = l ? NULL : &get_shape_prop(p->shape)[i];
        char name[ATOM_GET_STR_BUF_SIZE];
        int w;

        if (prs && !js_layout_orders(ctx, prs))
            continue;
        w = snprintf(buf + at, size - at, "%s%s", at ? "," : "",
                     JS_AtomGetStr(ctx, name, sizeof name, l ? keys[i] : prs->atom));
        if (w < 0)
            break;
        at += (size_t)w;
    }
    js_free(ctx, keys);
}

/* The restore permutes the ordered entries among the shape positions they occupy now, so an Array's `length`
   keeps position 0 and an index keeps its place, and rebuilds the hash chains. The shape is made the object's
   own first (js_shape_prepare_update) and stays unhashed: a permuted shape is not the end of any transition
   chain, so the shared shape table must not hand it to an object whose keys were created in another order. */
void JS_ObjLayoutRestore(JSContext *ctx, JSValueConst obj, void *blob)
{
    JSObject *p = JS_VALUE_GET_OBJ(obj);
    const JSObjLayout *l = blob;
    JSShape *sh;
    JSShapeProperty *prs0, *tmp_s;
    JSProperty *tmp_p;
    JSAtom *keys;
    uint32_t *pos, *ord, m = 0, k = 0, i, found;
    uint8_t *used;
    intptr_t h;

    DCHECK(l != NULL, "an object's key order was re-applied before any unapply had recorded one");
    if (js_key_order_equal(js_key_order_read(ctx, p->shape), l)) {
        js_key_order_set(ctx->rt, p->shape, l);   /* the two lists become one */
        return;
    }
    if (js_shape_prepare_update(ctx, p, NULL))
        CHECK_FAIL("a COW key-order restore could not make the object's shape its own");
    sh = p->shape;
    prs0 = get_shape_prop(sh);
    for (i = 0; i < (uint32_t)sh->prop_count; i++)
        m += js_layout_orders(ctx, &prs0[i]);
    keys = js_layout_keys(ctx, l);
    pos = js_malloc(ctx, sizeof(*pos) * (m ? m : 1));
    ord = js_malloc(ctx, sizeof(*ord) * (m ? m : 1));
    used = js_mallocz(ctx, (size_t)sh->prop_count + 1);
    tmp_s = js_malloc(ctx, sizeof(*tmp_s) * (m ? m : 1));
    tmp_p = js_malloc(ctx, sizeof(*tmp_p) * (m ? m : 1));
    CHECK(pos && ord && used && tmp_s && tmp_p, "OOM restoring an object's key order");
    for (i = 0, m = 0; i < (uint32_t)sh->prop_count; i++) {
        if (js_layout_orders(ctx, &prs0[i]))
            pos[m++] = i;
    }
    /* the saved keys first, in the saved order; any ordered key the save does not name keeps its relative
       order after them, which is the release arm of the check below */
    for (i = 0, k = 0; i < l->n; i++) {
        JSProperty *pr;
        JSShapeProperty *prs = find_own_property(&pr, p, keys[i]);
        uint32_t at;

        if (!prs)
            continue;
        at = (uint32_t)(prs - prs0);
        if (used[at])
            continue;
        used[at] = 1;
        ord[k++] = at;
    }
    found = k;
    for (i = 0; i < m; i++) {
        if (!used[pos[i]])
            ord[k++] = pos[i];
    }
#if APICLIENT_DEV
    if (found != l->n || m != l->n) {
        char saved[400], live[400], why[1000];

        js_layout_render(ctx, p, l, saved, sizeof saved);
        js_layout_render(ctx, p, NULL, live, sizeof live);
        snprintf(why, sizeof why,
                 "a COW key-order restore found the object's keys are not the set its layout entry saved: saved "
                 "[%s], live [%s]. Every change to a shared object's key list is captured before it happens "
                 "(add_property, delete_property), and the slot entries put the saved set back before this "
                 "runs, so a key list changed at a site that does not capture",
                 saved, live);
        DFAIL(why);
    }
#endif
    for (i = 0; i < m; i++) {
        tmp_s[i] = prs0[ord[i]];
        tmp_p[i] = p->prop[ord[i]];
    }
    for (i = 0; i < m; i++) {
        prs0[pos[i]].atom = tmp_s[i].atom;
        prs0[pos[i]].flags = tmp_s[i].flags;
        p->prop[pos[i]] = tmp_p[i];
    }
    memset(prop_hash_end(sh) - (sh->prop_hash_mask + 1), 0, sizeof(prop_hash_end(sh)[0]) * (sh->prop_hash_mask + 1));
    for (i = 0; i < (uint32_t)sh->prop_count; i++) {
        if (prs0[i].atom == JS_ATOM_NULL)
            continue;
        h = (uintptr_t)prs0[i].atom & sh->prop_hash_mask;
        prs0[i].hash_next = prop_hash_end(sh)[-h - 1];
        prop_hash_end(sh)[-h - 1] = i + 1;
    }
    if (found == l->n && m == l->n) {
        js_key_order_set(ctx->rt, sh, l);
    } else {
        js_key_order_cut(ctx->rt, &sh->order, 0);
        sh->order_at = 0;
    }
    js_free(ctx, keys);
    js_free(ctx, pos);
    js_free(ctx, ord);
    js_free(ctx, used);
    js_free(ctx, tmp_s);
    js_free(ctx, tmp_p);
}

void JS_ObjLayoutFree(JSRuntime *rt, void *blob)
{
    JSObjLayout *l = blob;

    if (!l)
        return;
    js_key_run_free(rt, l->run);
    js_free_rt(rt, l);
}

/* The blob for a sold member's head: its count, then each key as a value (a String, or the Symbol itself), so it
   reads back by name in a later instance. */
void JS_ObjLayoutWrite(JSContext *ctx, const void *blob, const JSStateBlobIO *io)
{
    const JSObjLayout *l = blob;
    JSAtom *keys = js_layout_keys(ctx, l);
    uint32_t i;

    io->put(&l->n, sizeof l->n, io->arg);
    for (i = 0; i < l->n; i++)
        io->take(JS_AtomToValue(ctx, keys[i]), io->arg);
    js_free(ctx, keys);
}

void *JS_ObjLayoutRead(JSContext *ctx, const JSStateBlobIO *io)
{
    JSObjLayout *l;
    uint32_t n, i;

    io->get(&n, sizeof n, io->arg);
    l = js_mallocz(ctx, sizeof(*l));
    CHECK(l != NULL, "OOM reading a sold member's key order");
    for (i = 0; i < n; i++) {
        JSValue v = io->next(io->arg);
        const JSAtom key = JS_ValueToAtom(ctx, v);

        JS_FreeValue(ctx, v);
        CHECK(key != JS_ATOM_NULL, "a sold member's key order holds a key that did not read back as one");
        js_key_order_push(ctx->rt, l, key, n - i);
        JS_FreeAtom(ctx, key);
    }
    return l;
}

/* AN ITERATION RECORD'S STATE — the cursor that says how far through a walk a shared iterator object is, plus
 * whatever else that walk writes into the class opaque. See JSTimeTravelHooks.iter_state for why a flow-private
 * looking object needs this at all (a snapshot fork dups the operand stack, so a JSValue is a reference and both
 * arms walk ONE record).
 *
 * THE UNION IS PER CLASS AND THE CLASS IS STORED, because the record behind `p->u` is a different struct for
 * every iterator kind and the restore has nothing else to decide by. It is re-derived from the object and
 * compared, exactly as JSObjState's `has_data` is and for the same reason: a JSObject does not change class, so
 * a blob whose class disagrees was read off a different object than it names.
 *
 * WHAT EACH ARM OWNS DIFFERS AND THE BLOB IS THE ENGINE'S EITHER WAY, because the reason that covers all of
 * them is that THE RECORD IS THE ENGINE'S: every one of these structs is private to this file, so there is no
 * caller who could hand cow_capture_host_record an offset list for one. The for-in arm has the sharper form of
 * the same argument, and it is the one that would still hold if the layouts were public — what it owns is an
 * ATOM, a counted reference no offset list of JSValues can name, so a byte copy would take a reference it never
 * counted. The array/string arm owns a JSValue, which such a list COULD have named; for that one the private
 * struct is the whole reason, which is why it is stated first.
 * EVERY OWNED HALF IS HELD FOR THE LIFE OF THE BLOB — the atom here, the source value there — which is what
 * lets the same blob restore any number of times rather than giving its only reference away on the first. */
typedef struct JSIterState {
    JSClassID class_id;
    union {
        struct {                   /* JS_CLASS_FOR_IN_ITERATOR */
            /* RESTORED — the mutable half, and the whole of it: js_for_in_candidate advances `idx` and the
               opcode's deletion check parks its candidate in `pending`. */
            uint32_t idx;
            JSAtom   pending;      /* OWNED */
            /* ASSERTED, never restored — the immutable half, written once by the construction in js_for_in_step
               and never again. Putting these back would be restoring a fact rather than a write; holding them
               is what makes a future write to any of them fail loudly at the restore instead of being dropped
               silently by every context switch. `obj_id` is an IDENTITY and not a reference: it is
               JS_VALUE_GET_PTR of a value the iterator owns and the delta entry keeps alive, it is compared and
               never dereferenced, and there is nothing in it to dup or free. */
            void    *obj_id;
            uint32_t array_length;
            uint8_t  is_array;
            const void *keys_id;   /* the key list's identity, compared like `obj_id` */
            uint32_t key_count;
        } for_in;
        struct {                   /* JS_CLASS_ARRAY_ITERATOR and JS_CLASS_STRING_ITERATOR — ONE record behind
                                      two classes (JSArrayIteratorData), so one arm serves both */
            /* RESTORED — the mutable half, and BOTH of its fields are written by the same .next(): the cursor
               advances, and the walk that runs out RELEASES THE SOURCE (`JS_FreeValue(ctx, it->obj); it->obj =
               JS_UNDEFINED`, in js_array_iter_next_step and js_string_iterator_next alike).
               THAT RELEASE IS WHY `obj` IS A COUNTED REFERENCE HERE AND for_in's IS AN IDENTITY. There the
               receiver is written once and the record holds it for the iterator's whole life, so the entry
               keeping the iterator alive keeps the receiver alive and a bare pointer is enough to compare. Here
               the record DROPS its reference the moment one arm exhausts the walk — a sibling's blob holding a
               bare pointer would then be naming freed storage, and restoring it would install a dangling value
               into a live record. So the blob holds its own, for the same reason for_in's atom is dup'd: one
               entry is restored on every switch for the life of the flow. */
            JSValue obj;           /* OWNED */
            int64_t idx;
            /* ASSERTED, never restored — the immutable half. `kind` is written by the two constructions
               (js_create_array_iterator and js_string_iterator_create_step) and by nothing else, so putting it
               back would be restoring a fact rather than a write; holding it is what makes a future write to it
               fail loudly at the restore instead of being dropped by every context switch. */
            JSIteratorKindEnum kind;
        } array_iter;
        struct JSMapIteratorData *map_iter;   /* JS_CLASS_MAP_ITERATOR and JS_CLASS_SET_ITERATOR: the record whole, with
                                                 references of its own (js_map_iter_save) */
        void *rec;   /* the flat records of quickjs-iter-record.inc.h, whole, with references of their own, or a
                        disposable stack's (js_disposable_stack_blob) */
    } u;
} JSIterState;
struct JSMapIteratorData;
static struct JSMapIteratorData *js_map_iter_blob(JSContext *ctx, const JSObject *p);
static void js_map_iter_put(JSContext *ctx, JSObject *p, const struct JSMapIteratorData *st);
static void js_map_iter_drop(JSRuntime *rt, struct JSMapIteratorData *st);
static void *js_iter_rec_blob(JSContext *ctx, const JSObject *p);
static void js_iter_rec_put(JSContext *ctx, JSObject *p, const void *st);
static void js_iter_rec_drop(JSRuntime *rt, JSClassID cls, void *st);
static void *js_disposable_stack_blob(JSContext *ctx, const JSObject *p);
static void js_disposable_stack_put(JSContext *ctx, JSObject *p, const void *blob);
static void js_disposable_stack_drop(JSRuntime *rt, void *blob);

void *JS_IterStateSave(JSContext *ctx, JSValueConst obj)
{
    JSObject *p;
    JSIterState *st;

    DCHECK(js_tag_is_object_cell(JS_VALUE_GET_TAG(obj)), "an iteration-state capture on something that is not an object");
    p = JS_VALUE_GET_OBJ(obj);
    /* zeroed, so the release arm of the DFAIL below hands back a COHERENT blob rather than an uninitialised
       union: JS_ATOM_NULL is 0, which is a valid unowned atom, and Restore's own default then does nothing —
       leaving exactly the behaviour this hook did not yet have rather than a restore of garbage. */
    st = js_mallocz(ctx, sizeof(*st));
    if (!st)
        return NULL;
    st->class_id = p->class_id;
    switch (p->class_id) {
    case JS_CLASS_FOR_IN_ITERATOR: {
        const JSForInIterator *it = p->u.for_in_iterator;
        st->u.for_in.idx = it->idx;
        st->u.for_in.pending = JS_DupAtom(ctx, it->pending);
        st->u.for_in.obj_id = JS_VALUE_GET_PTR(it->obj);
        st->u.for_in.array_length = it->array_length;
        st->u.for_in.is_array = it->is_array;
        st->u.for_in.keys_id = it->keys;
        st->u.for_in.key_count = it->key_count;
        break;
    }
    case JS_CLASS_ARRAY_ITERATOR:
    case JS_CLASS_STRING_ITERATOR: {
        const JSArrayIteratorData *it = p->u.array_iterator_data;
        st->u.array_iter.obj = js_dup(it->obj);
        st->u.array_iter.idx = it->idx;
        st->u.array_iter.kind = it->kind;
        break;
    }
    case JS_CLASS_MAP_ITERATOR:
    case JS_CLASS_SET_ITERATOR:
        st->u.map_iter = js_map_iter_blob(ctx, p);
        if (!st->u.map_iter) { js_free(ctx, st); return NULL; }
        break;
    case JS_CLASS_ITERATOR_HELPER: case JS_CLASS_ITERATOR_CONCAT: case JS_CLASS_ITERATOR_ZIP:
    case JS_CLASS_REGEXP_STRING_ITERATOR: case JS_CLASS_PROXY:
        st->u.rec = js_iter_rec_blob(ctx, p);
        if (!st->u.rec) { js_free(ctx, st); return NULL; }
        break;
    case JS_CLASS_DISPOSABLE_STACK: case JS_CLASS_ASYNC_DISPOSABLE_STACK:
        st->u.rec = js_disposable_stack_blob(ctx, p);
        if (!st->u.rec) { js_free(ctx, st); return NULL; }
        break;
    default:
        DFAIL("an iteration record reached the time-travel capture with no arm here — this class's opaque holds "
              "a cursor now, so build its arm in JS_IterStateSave, JS_IterStateRestore and JS_IterStateFree "
              "together, holding a counted reference on anything its walk owns");
        break;
    }
    return st;
}

void JS_IterStateRestore(JSContext *ctx, JSValueConst obj, void *blob)
{
    JSObject *p = JS_VALUE_GET_OBJ(obj);
    const JSIterState *st = blob;

    DCHECK(st != NULL, "an iterator's state was re-applied before any unapply had recorded one — the context "
                       "switch that parked this flow did not run");
    DCHECK(st->class_id == p->class_id,
           "an iteration record's captured state disagrees with its object about its CLASS — a JSObject does "
           "not change class, so the entry was read off a different object than it names");
    switch (p->class_id) {
    case JS_CLASS_FOR_IN_ITERATOR: {
        JSForInIterator *it = p->u.for_in_iterator;
        DCHECK(JS_VALUE_GET_PTR(it->obj) == st->u.for_in.obj_id
               && it->array_length == st->u.for_in.array_length
               && it->is_array == (bool)st->u.for_in.is_array
               && (const void *)it->keys == st->u.for_in.keys_id && it->key_count == st->u.for_in.key_count,
               "a for-in iterator's IMMUTABLE half moved under a COW swap — its receiver, its array length, "
               "its array-ness or its key list is written after construction now, so this blob saves a field the "
               "swap then drops on every context switch; restore it here as well as assert it");
        it->idx = st->u.for_in.idx;
        /* the record's own reference goes, the blob's is DUP'd in: the blob keeps its own, which is what lets
           one entry restore on every switch for the life of the flow. */
        JS_FreeAtom(ctx, it->pending);
        it->pending = JS_DupAtom(ctx, st->u.for_in.pending);
        break;
    }
    case JS_CLASS_ARRAY_ITERATOR:
    case JS_CLASS_STRING_ITERATOR: {
        JSArrayIteratorData *it = p->u.array_iterator_data;
        DCHECK(it->kind == st->u.array_iter.kind,
               "an array or string iterator's IMMUTABLE half moved under a COW swap — its `kind` is written "
               "after construction now, so this blob saves a field the swap then drops on every context "
               "switch; restore it here as well as assert it");
        it->idx = st->u.array_iter.idx;
        /* the record's own reference goes and the blob's is DUP'd in — the blob keeps its own, which is what
           lets one entry restore on every switch. An EXHAUSTED walk's saved `obj` is JS_UNDEFINED, and both
           halves of that are free. */
        set_value(ctx, &it->obj, js_dup(st->u.array_iter.obj));
        break;
    }
    case JS_CLASS_MAP_ITERATOR:
    case JS_CLASS_SET_ITERATOR:
        js_map_iter_put(ctx, p, st->u.map_iter);
        break;
    case JS_CLASS_ITERATOR_HELPER: case JS_CLASS_ITERATOR_CONCAT: case JS_CLASS_ITERATOR_ZIP:
    case JS_CLASS_REGEXP_STRING_ITERATOR: case JS_CLASS_PROXY:
        js_iter_rec_put(ctx, p, st->u.rec);
        break;
    case JS_CLASS_DISPOSABLE_STACK: case JS_CLASS_ASYNC_DISPOSABLE_STACK:
        js_disposable_stack_put(ctx, p, st->u.rec);
        break;
    default:
        DFAIL("an iteration record's state is being restored for a class JS_IterStateSave has no arm for — the "
              "save accepted this class, so the two switches have drifted apart");
        break;
    }
}

void JS_IterStateFree(JSRuntime *rt, void *blob)
{
    JSIterState *st = blob;

    if (!st)
        return;
    switch (st->class_id) {
    case JS_CLASS_FOR_IN_ITERATOR:
        JS_FreeAtomRT(rt, st->u.for_in.pending);
        break;
    case JS_CLASS_ARRAY_ITERATOR:
    case JS_CLASS_STRING_ITERATOR:
        JS_FreeValueRT(rt, st->u.array_iter.obj);
        break;
    case JS_CLASS_MAP_ITERATOR:
    case JS_CLASS_SET_ITERATOR:
        js_map_iter_drop(rt, st->u.map_iter);
        break;
    case JS_CLASS_ITERATOR_HELPER: case JS_CLASS_ITERATOR_CONCAT: case JS_CLASS_ITERATOR_ZIP:
    case JS_CLASS_REGEXP_STRING_ITERATOR: case JS_CLASS_PROXY:
        js_iter_rec_drop(rt, st->class_id, st->u.rec);
        break;
    case JS_CLASS_DISPOSABLE_STACK: case JS_CLASS_ASYNC_DISPOSABLE_STACK:
        js_disposable_stack_drop(rt, st->u.rec);
        break;
    default:
        DFAIL("an iteration record's state is being freed for a class JS_IterStateSave has no arm for — the "
              "save accepted this class, so anything its arm dup'd is leaking here");
        break;
    }
    js_free_rt(rt, st);
}

/* return -1 (exception) or true/false */
int JS_SetPrototype(JSContext *ctx, JSValueConst obj, JSValueConst proto_val)
{
    return JS_SetPrototypeInternal(ctx, obj, proto_val, true);
}

/* Only works for primitive types, otherwise return JS_NULL. */
static JSValueConst JS_GetPrototypePrimitive(JSContext *ctx, JSValueConst val)
{
    JSValue ret;
    switch(JS_VALUE_GET_NORM_TAG(val)) {
    case JS_TAG_SHORT_BIG_INT:
    case JS_TAG_BIG_INT:
        ret = ctx->class_proto[JS_CLASS_BIG_INT];
        break;
    case JS_TAG_INT:
    case JS_TAG_FLOAT64:
        ret = ctx->class_proto[JS_CLASS_NUMBER];
        break;
    case JS_TAG_BOOL:
        ret = ctx->class_proto[JS_CLASS_BOOLEAN];
        break;
    case JS_TAG_STRING:
    case JS_TAG_STRING_ROPE:
        ret = ctx->class_proto[JS_CLASS_STRING];
        break;
    case JS_TAG_SYMBOL:
        ret = ctx->class_proto[JS_CLASS_SYMBOL];
        break;
    case JS_TAG_CONCOLIC:
    case JS_TAG_OBJECT:
    case JS_TAG_NULL:
    case JS_TAG_UNDEFINED:
    default:
        ret = JS_NULL;
        break;
    }
    return ret;
}

/* Return an Object, JS_NULL or JS_EXCEPTION in case of Proxy object.
   THIS IS [[GetPrototypeOf]] AND NOT "the object's prototype link", and the difference is the whole reason the
   exotic hook is consulted here: a class may COMPUTE its answer (JSClassExoticMethods.get_prototype), in which
   case the shape's link is not what the internal method returns and for HTML §7.2.3's WindowProxy is not even
   an object of the right document.
   The ordinary property walks ask the same hook through js_walk_proto for a class that declares
   get_prototype_walkable, so such a class is answered one way by every route. */
JSValue JS_GetPrototypeSlot(JSContext *ctx, JSValueConst obj)
{
    JSObject *proto;

    DCHECK(js_tag_is_object_cell(JS_VALUE_GET_TAG(obj)), "a prototype slot was asked of a value that is not an object");
    proto = JS_VALUE_GET_OBJ(obj)->shape->proto;
    return proto ? js_dup(js_object_value(proto)) : JS_NULL;
}

/* Web IDL §3.9.7 named property visibility algorithm step 4's walk: whether an object of `obj`'s prototype chain,
   which is not `obj`, has an own property `atom`. 1 or 0 when every link answers [[GetOwnProperty]] and
   [[GetPrototypeOf]] from its own slots, so asking before step 1 is unobservable; -1 at the first link that does
   not (a Proxy, a class with its own [[GetOwnProperty]], a computed prototype a walk may not take). Runs no page
   code. */
int JS_PrototypeChainHasOwnProperty(JSContext *ctx, JSValueConst obj, JSAtom atom)
{
    JSObject *p;

    DCHECK(js_tag_is_object_cell(JS_VALUE_GET_TAG(obj)),
           "a named property's visibility was asked of a value that is not an object");
    for (p = JS_VALUE_GET_OBJ(obj);;) {
        const JSClassExoticMethods *gp = js_exotic_getproto(ctx->rt, p);

        if (gp && !gp->get_prototype_walkable) return -1;
        p = js_walk_proto(ctx, p);
        if (!p) return 0;
        if (p->class_id == JS_CLASS_PROXY) return -1;   /* before is_exotic: a proxy IS exotic */
        if (p->is_exotic) {
            const JSClassExoticMethods *em = ctx->rt->class_array[p->class_id].exotic;

            if (em && (em->get_own_property || em->get_own_property_step)) return -1;
        }
        if (find_own_property1(p, atom)) return 1;
    }
}

JSValue JS_GetPrototype(JSContext *ctx, JSValueConst obj)
{
    JSValue val;
    if (js_tag_is_object_cell(JS_VALUE_GET_TAG(obj))) {
        JSObject *p;
        const JSClassExoticMethods *em;
        p = JS_VALUE_GET_OBJ(obj);
        if (unlikely(p->class_id == JS_CLASS_PROXY)) {
            val = js_proxy_getPrototypeOf(ctx, obj);
        } else if (unlikely((em = js_exotic_getproto(ctx->rt, p)) != NULL)) {
            val = em->get_prototype(ctx, obj);
            DCHECK(JS_IsException(val) || JS_IsNull(val) || JS_IsObject(val),
                   "a class's [[GetPrototypeOf]] answered something that is neither an Object nor null — "
                   "10.1.1's [[Prototype]] is one or the other, and every consumer here either walks the "
                   "value as a chain link or hands it to a page as one");
        } else {
            p = p->shape->proto;
            if (!p)
                val = JS_NULL;
            else
                val = js_dup(js_object_value(p));
        }
    } else {
        val = js_dup(JS_GetPrototypePrimitive(ctx, obj));
    }
    return val;
}

static JSValue JS_GetPrototypeFree(JSContext *ctx, JSValue obj)
{
    JSValue obj1;
    obj1 = JS_GetPrototype(ctx, obj);
    JS_FreeValue(ctx, obj);
    return obj1;
}

