/* ONE MACHINE, THREE CONSTRUCTORS. 20.5.1.1 Error, 20.5.6.1.1 NativeError and 20.5.7.1.1 AggregateError are
   the same five steps, of which AggregateError adds two more — its step 5 turns `errors` into a List, which is
   7.4.2's GetIterator and then 7.4.15's IteratorToList, and every one of those is the page's code. The stages
   are ONE list expanded once per algorithm, so a step cannot move in one and not the others. The first four are
   shared by all three; the iterator walk is AggregateError's, and the shared arms name the step of ITS
   numbering they are reached at, because they are literally the same steps. */
#define ERRCTOR_STAGES(X, WHERE) \
    X(ERRC_PH_CREATE,   WHERE " step 2 (OrdinaryCreateFromConstructor: Get(newTarget, \"prototype\"))") \
    X(ERRC_PH_MSG,      WHERE " step 3.a (msg is ToString(message))") \
    X(ERRC_PH_HASCAUSE, "20.5.8.1 InstallErrorCause step 1 (HasProperty(options, \"cause\")), reached from " \
                        WHERE " step 4") \
    X(ERRC_PH_GETCAUSE, "20.5.8.1 InstallErrorCause step 1.a (Get(options, \"cause\"))") \
    X(ERRC_PH_ITERM,    "7.4.2 GetIterator step 1 (GetMethod(errors, %Symbol.iterator%)), reached from " \
                        "20.5.7.1.1 step 5") \
    X(ERRC_PH_ITEROBJ,  "7.4.1 GetIteratorFromMethod step 1 (Call(method, errors))") \
    X(ERRC_PH_NEXTM,    "7.4.1 GetIteratorFromMethod step 2 (Get(iterator, \"next\"))") \
    X(ERRC_PH_CALLNEXT, "7.4.4 IteratorStepValue step 2 (Call(nextMethod, iterator)), from 7.4.15 " \
                        "IteratorToList step 3.a") \
    X(ERRC_PH_DONE,     "7.4.4 IteratorStepValue step 5 (IteratorComplete: Get(result, \"done\"))") \
    X(ERRC_PH_VALUE,    "7.4.4 IteratorStepValue step 8 (IteratorValue: Get(result, \"value\"))") \
    X(ERRC_PH_FINISH,   "20.5.7.1.1 step 6 (define \"errors\" from the collected List), which for " WHERE \
                        " is step 5 (return O)")
enum { ERRCTOR_STAGES(JS_STEP_STAGE_ENUM, "") };
static const char *const js_error_ctor_steps[] = {
    ERRCTOR_STAGES(JS_STEP_STAGE_LABEL, "20.5.1.1 Error / 20.5.6.1.1 NativeError / 20.5.7.1.1 AggregateError")
    NULL };

/* which argument carries `message`, and where `options` starts, per kind — the whole of the spec's per-kind
   branching before the tail. */
static int js_error_ctor_opts(int kind)
{
    if (kind == JS_AGGREGATE_ERROR) return 2;
    if (kind == JS_SUPPRESSED_ERROR) return 3;
    return 1;
}

static int js_error_ctor_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSErrorCtor *s = st;
    int kind = s->hdr.arg, opts = js_error_ctor_opts(kind);
    int r;

    if (s->hdr.stage == ERRC_PH_CREATE) {
        JSValue proto;
        JSValueConst nt;
        if (s->hdr.get_phase == GET_PH_START) {
            /* the ONE-TIME init, guarded by the sub-sequence's own cursor rather than by the stage: the
               `prototype` read below suspends WITHOUT advancing the stage, so a stage-only guard would skip the
               resume entirely — and re-running the init would clobber everything the state holds.
               FIRST, before anything that can throw: the teardown frees exactly what the state holds. */
            s->obj = JS_UNDEFINED; s->held = JS_UNDEFINED; s->iter = JS_UNDEFINED;
            s->next = JS_UNDEFINED; s->arr = JS_UNDEFINED;
            s->cb[0] = JS_UNDEFINED; s->cb[1] = JS_UNDEFINED;
            s->k = 0; s->present = 0;
        }
        /* step 1: called as a FUNCTION, the new target is the active function — which for a step machine is the
           callee it captured, not whatever frame happens to be running. */
        nt = JS_IsUndefined(s->hdr.this_val) ? s->hdr.func_obj : s->hdr.this_val;
        r = step_getprop_run(ctx, &s->hdr, nt, JS_ATOM_prototype, cb_result, &proto, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r) return r < 0 ? -1 : r;
        if (!JS_IsObject(proto)) {
            /* OrdinaryCreateFromConstructor's fallback: the intrinsic prototype of the NEW TARGET's realm. */
            JSContext *realm;
            JS_FreeValue(ctx, proto);
            realm = JS_GetFunctionRealm(ctx, nt);
            if (!realm) return -1;
            proto = js_dup(kind == JS_PLAIN_ERROR ? realm->class_proto[JS_CLASS_ERROR]
                                                  : realm->native_error_proto[kind]);
        }
        s->obj = JS_NewObjectProtoClass(ctx, proto, JS_CLASS_ERROR);
        JS_FreeValue(ctx, proto);
        if (JS_IsException(s->obj)) { s->obj = JS_UNDEFINED; return -1; }
        s->hdr.stage = ERRC_PH_MSG;
    }
    if (s->hdr.stage == ERRC_PH_MSG) {
        JSValueConst message = step_arg(&s->hdr, opts - 1);
        if (!JS_IsUndefined(message)) {
            /* 20.5.1.1 step 3 OVER UNKNOWN INPUT: `message` is coerced, and an Error built out of unknown
               input has an unknown message rather than none. Errors made of attacker input are a real path —
               a bundle wraps a failed parse of a URL parameter and logs or displays `e.message`, which is a
               sink. Defining the derived unknown keeps the source attached to it. */
            {
                JSValue c = js_concolic_derive(ctx, message, "Error.message", js_concolic_operand_str(ctx, message));
                if (!JS_IsUninitialized(c)) {
                    JS_FreeValue(ctx, cb_result); cb_result = JS_UNDEFINED;
                    JS_DefinePropertyValue(ctx, s->obj, JS_ATOM_message, c,
                                           JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
                    s->hdr.stage = ERRC_PH_HASCAUSE;
                    goto errc_after_msg;
                }
            }
            r = step_tostring_run(ctx, &s->hdr, message, cb_result, &s->held, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r) return r < 0 ? -1 : r;
            JS_DefinePropertyValue(ctx, s->obj, JS_ATOM_message, s->held,
                                   JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
            s->held = JS_UNDEFINED;   /* the define consumed it */
        }
        s->hdr.stage = ERRC_PH_HASCAUSE;
    }
errc_after_msg:
    if (s->hdr.stage == ERRC_PH_HASCAUSE) {
        /* InstallErrorCause: only when `options` is an Object, and then a HasProperty before the Get. */
        if (s->hdr.argc > opts && js_tag_is_object_cell(JS_VALUE_GET_TAG(s->hdr.argv[opts]))) {
            r = step_hasprop_run(ctx, &s->hdr, s->hdr.argv[opts], JS_ATOM_cause, cb_result,
                                 &s->present, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r) return r < 0 ? -1 : r;
        } else {
            s->present = 0;
        }
        s->hdr.stage = ERRC_PH_GETCAUSE;
    }
    if (s->hdr.stage == ERRC_PH_GETCAUSE) {
        if (s->present) {
            r = step_getprop_run(ctx, &s->hdr, s->hdr.argv[opts], JS_ATOM_cause, cb_result,
                                 &s->held, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r) return r < 0 ? -1 : r;
            JS_DefinePropertyValue(ctx, s->obj, JS_ATOM_cause, s->held,
                                   JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
            s->held = JS_UNDEFINED;
        }
        s->hdr.stage = (kind == JS_AGGREGATE_ERROR) ? ERRC_PH_ITERM : ERRC_PH_FINISH;
    }
    /* ---- AggregateError's IteratorToList(GetIterator(errors, sync)) ---- */
    if (s->hdr.stage == ERRC_PH_ITERM) {
        JSValue m = JS_UNDEFINED;
        r = step_getprop_run(ctx, &s->hdr, step_arg(&s->hdr, 0), JS_ATOM_Symbol_iterator, cb_result,
                             &m, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r) return r < 0 ? -1 : r;
        if (JS_IsUndefined(m) || JS_IsNull(m) || !JS_IsFunction(ctx, m)) {
            JS_FreeValue(ctx, m);
            JS_ThrowTypeError(ctx, "value is not iterable");
            return -1;
        }
        s->arr = JS_NewArray(ctx);
        if (JS_IsException(s->arr)) { s->arr = JS_UNDEFINED; JS_FreeValue(ctx, m); return -1; }
        s->cb[0] = js_dup(step_arg(&s->hdr, 0));
        s->cb[1] = m;
        s->hdr.stage = ERRC_PH_ITEROBJ;
        *out_cb = s->cb; *out_argc = 0;
        return 3;
    }
    if (s->hdr.stage == ERRC_PH_ITEROBJ) {
        JS_FreeValue(ctx, s->cb[0]); s->cb[0] = JS_UNDEFINED;
        JS_FreeValue(ctx, s->cb[1]); s->cb[1] = JS_UNDEFINED;
        if (!JS_IsObject(cb_result)) {   /* GetIterator step 5 */
            JS_FreeValue(ctx, cb_result);
            JS_ThrowTypeErrorNotAnObject(ctx);
            return -1;
        }
        s->iter = cb_result; cb_result = JS_UNDEFINED;
        s->hdr.stage = ERRC_PH_NEXTM;
    }
    if (s->hdr.stage == ERRC_PH_NEXTM) {
        r = step_getprop_run(ctx, &s->hdr, s->iter, JS_ATOM_next, cb_result, &s->next, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r) return r < 0 ? -1 : r;
        s->hdr.stage = ERRC_PH_CALLNEXT;
    }
    /* the collect loop — entered only by AggregateError; every other kind reached FINISH above */
    while (s->hdr.stage != ERRC_PH_FINISH) {
        if (s->hdr.stage == ERRC_PH_CALLNEXT) {
            s->cb[0] = js_dup(s->iter);
            s->cb[1] = js_dup(s->next);
            s->hdr.stage = ERRC_PH_DONE;
            *out_cb = s->cb; *out_argc = 0;
            return 3;
        }
        if (s->hdr.stage == ERRC_PH_DONE) {
            if (JS_IsUndefined(s->held)) {   /* the .next() call just returned */
                JS_FreeValue(ctx, s->cb[0]); s->cb[0] = JS_UNDEFINED;
                JS_FreeValue(ctx, s->cb[1]); s->cb[1] = JS_UNDEFINED;
                if (!JS_IsObject(cb_result)) {   /* IteratorNext step 3 */
                    JS_FreeValue(ctx, cb_result);
                    JS_ThrowTypeError(ctx, "iterator result not an object");
                    return -1;
                }
                s->held = cb_result; cb_result = JS_UNDEFINED;
            }
            {
                JSValue dv = JS_UNDEFINED;
                r = step_getprop_run(ctx, &s->hdr, s->held, JS_ATOM_done, cb_result, &dv, out_cb, out_argc);
                cb_result = JS_UNDEFINED;
                if (r) return r < 0 ? -1 : r;
                if (JS_ToBoolFree(ctx, dv)) {
                    JS_FreeValue(ctx, s->held); s->held = JS_UNDEFINED;
                    s->hdr.stage = ERRC_PH_FINISH;
                    break;
                }
            }
            s->hdr.stage = ERRC_PH_VALUE;
        }
        DCHECK(s->hdr.stage == ERRC_PH_VALUE, "the Error constructor's errors walk is in an unknown stage");
        {
            JSValue vv = JS_UNDEFINED;
            r = step_getprop_run(ctx, &s->hdr, s->held, JS_ATOM_value, cb_result, &vv, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r) return r < 0 ? -1 : r;
            JS_FreeValue(ctx, s->held); s->held = JS_UNDEFINED;
            if (JS_DefinePropertyValueInt64(ctx, s->arr, s->k, vv, JS_PROP_C_W_E | JS_PROP_THROW) < 0)
                return -1;
            s->k++;
            s->hdr.stage = ERRC_PH_CALLNEXT;
        }
    }
    DCHECK(s->hdr.stage == ERRC_PH_FINISH, "the Error constructor finished in an unknown stage");
    if (kind == JS_AGGREGATE_ERROR) {
        JS_DefinePropertyValue(ctx, s->obj, JS_ATOM_errors, s->arr,
                               JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
        s->arr = JS_UNDEFINED;
    }
    if (kind == JS_SUPPRESSED_ERROR) {
        JS_DefinePropertyValue(ctx, s->obj, JS_ATOM_error, js_dup(step_arg(&s->hdr, 0)),
                               JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
        JS_DefinePropertyValue(ctx, s->obj, JS_ATOM_suppressed, js_dup(step_arg(&s->hdr, 1)),
                               JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
    }
    /* SKIP the Error constructor's own activation: naming Error() as the place the error came from is the one
       thing a stack trace must not do. The skip had to be dropped when a step machine pushed no frame at all —
       it was eating the PAGE's frame instead — and comes back now that the machine has one of its own. */
    build_backtrace(ctx, s->obj, JS_UNDEFINED, NULL, 0, 0, JS_BACKTRACE_FLAG_SKIP_FIRST_LEVEL, NULL);
    return 0;
}

/* WHAT THIS MACHINE OWNS (JSTrampStepDef.visit). The error it is building — which is also its result — the one
   value held across whichever suspension is in flight, AggregateError's iterator record and collected list, and
   the request buffer this machine dup'd into. */
static void js_error_ctor_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSErrorCtor *s = st;
    int i;
    v->val(ctx, &s->obj);
    v->val(ctx, &s->held);
    v->val(ctx, &s->iter);
    v->val(ctx, &s->next);
    v->val(ctx, &s->arr);
    for (i = 0; i < 2; i++) v->val(ctx, &s->cb[i]);
}

static JSValue js_error_ctor_fini(JSContext *ctx, void *st, bool take_result)
{
    JSErrorCtor *s = st;
    JSValue r = take_result ? s->obj : JS_UNDEFINED;
    if (take_result) s->obj = JS_UNDEFINED;
    return r;
}

/* 20.5.3.4, one operation at a time. The two READS and the two ToStrings are the page's code; the stage says
   which of the four an answer belongs to, and `raw` holds a property between its read and its coercion because
   that coercion suspends. */
#define ETS_STAGES(X) \
    X(ETS_NAME_GET, "20.5.3.4 steps 2-3 (O must be an Object; name is Get(O, \"name\"))") \
    X(ETS_NAME_STR, "20.5.3.4 step 4 (an undefined name is \"Error\"; otherwise ToString(name))") \
    X(ETS_MSG_GET,  "20.5.3.4 step 5 (msg is Get(O, \"message\"))") \
    X(ETS_MSG_STR,  "20.5.3.4 steps 6-9 (an undefined msg is \"\"; otherwise ToString(msg), then the two " \
                    "empty-string tests and the concatenation)")
enum { ETS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_error_tostring_steps[] = { ETS_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_error_tostring_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSErrToString *s = st;
    JSValue msg;
    int r;

    if (s->hdr.stage == ETS_NAME_GET) {
        if (s->hdr.get_phase == GET_PH_START) {
            s->result = JS_UNDEFINED; s->name = JS_UNDEFINED; s->raw = JS_UNDEFINED;
            if (!JS_IsObject(s->hdr.this_val)) {
                JS_FreeValue(ctx, cb_result);
                JS_ThrowTypeErrorNotAnObject(ctx);
                return -1;
            }
        }
        r = step_getprop_run(ctx, &s->hdr, s->hdr.this_val, JS_ATOM_name, cb_result, &s->raw, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r) return r < 0 ? -1 : r;
        s->hdr.stage = ETS_NAME_STR;
    }
    if (s->hdr.stage == ETS_NAME_STR) {
        /* step 4: an ABSENT name is "Error" and coerces nothing */
        if (JS_IsUndefined(s->raw)) {
            s->name = JS_AtomToString(ctx, JS_ATOM_Error);
            if (JS_IsException(s->name)) { s->name = JS_UNDEFINED; return -1; }
        } else {
            r = step_tostring_run(ctx, &s->hdr, s->raw, cb_result, &s->name, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r) return r < 0 ? -1 : r;
            JS_FreeValue(ctx, s->raw); s->raw = JS_UNDEFINED;
        }
        s->hdr.stage = ETS_MSG_GET;
    }
    if (s->hdr.stage == ETS_MSG_GET) {
        r = step_getprop_run(ctx, &s->hdr, s->hdr.this_val, JS_ATOM_message, cb_result, &s->raw, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r) return r < 0 ? -1 : r;
        s->hdr.stage = ETS_MSG_STR;
    }
    DCHECK(s->hdr.stage == ETS_MSG_STR, "the Error toString resumed in no stage");
    if (JS_IsUndefined(s->raw)) {
        msg = js_empty_string(ctx->rt);
        if (JS_IsException(msg)) return -1;
    } else {
        r = step_tostring_run(ctx, &s->hdr, s->raw, cb_result, &msg, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r) return r < 0 ? -1 : r;
        JS_FreeValue(ctx, s->raw); s->raw = JS_UNDEFINED;
    }
    /* steps 7-9: two tests and a concatenation, none of it the page's */
    if (!JS_IsEmptyString(s->name) && !JS_IsEmptyString(msg))
        s->name = JS_ConcatString3(ctx, "", s->name, ": ");
    s->result = JS_ConcatString(ctx, s->name, msg);
    s->name = JS_UNDEFINED;   /* both consumed by the concatenations */
    return JS_IsException(s->result) ? (s->result = JS_UNDEFINED, -1) : 0;
}

/* WHAT THIS MACHINE OWNS (JSTrampStepDef.visit). */
static void js_error_tostring_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSErrToString *s = st;
    v->val(ctx, &s->result);
    v->val(ctx, &s->name);
    v->val(ctx, &s->raw);
}

static JSValue js_error_tostring_fini(JSContext *ctx, void *st, bool take_result)
{
    JSErrToString *s = st;
    JSValue r = take_result ? s->result : JS_UNDEFINED;
    if (take_result) s->result = JS_UNDEFINED;
    return r;
}

/* `get Error.prototype.stack`. u.object_data for an Error is EXACTLY one of: UNDEFINED (no trace was built),
   the FORMATTED stack (a string, or null when the format failed), or the PENDING PAIR — the two-element array
   [prepareStackTrace, callsites] that build_backtrace parks there instead of calling the page's hook from a
   throw. Formatting it is this machine's only job, and the result is memoized so the hook runs once. */
static bool js_error_stack_is_pending(JSValueConst v)
{
    if (!js_tag_is_object_cell(JS_VALUE_GET_TAG(v)))
        return false;
    return JS_VALUE_GET_OBJ(v)->class_id == JS_CLASS_ARRAY;
}

static int js_error_get_stack_step(JSContext *ctx, void *st, JSValue cb_result,
                                   JSValue **out_cb, int *out_argc);

/* IS THIS OBJECT ALREADY BEING JOINED further out on this flow's stack? `a[0] = a; String(a)` asks join for
   the string of an element that IS the array, so join coerces it, which calls join, forever. Every engine
   answers "" for the self-referential element, and that answer is not optional: the operation has no other
   result, and without it the flow never finishes. It is not a bound — nothing distinct is truncated, because
   the recursion has no output to lose; it is what the operation MEANS on a cyclic input.

   Asked of the FRAMES, like the prepareStackTrace guard above and for the same reason: two flows have two
   stacks, and one parked inside a join must not decide what another flow's join does. A nested join reaches
   its outer one through the frame that outer pushed to coerce the element — cont_kind CONT_STEP, cont_state
   the outer machine — which is what this walk reads. */

/* `Error.prototype.stack` IS NOT ECMASCRIPT — it is V8's stack-trace API, and its steps are that API's, so
   they are cited by their documented names rather than by a clause number that does not exist. The read either
   answers a string the capture already formatted, or reads `Error.prepareStackTrace` with an ordinary [[Get]]
   and CALLS it as `prepareStackTrace(error, callsites)`, memoizing what it returns. V8 reads the hook when the
   stack is first read, not when the error is built: Chrome 155 runs a hook installed after construction, the
   one installed last, and calls a getter there once, at the first read.
   With no hook the text is V8's FormatStackTrace: AppendErrorString's header line, then a line per frame. The
   header is ErrorUtils::ToString preferring the construction message (js_error_note_message): Get(name) at the
   first read, an undefined name being "Error", then "name: message", or the one that is not empty. A throw from
   those reads renders "<error: " + the same header of the thrown value + ">", and "<error>" when that throws
   too or the thrown value is not an object. */
#define ESTACK_STAGES(X) \
    X(ESTACK_READ,     "V8 stack-trace API: read the Error's captured stack — a formatted string is the answer, " \
                       "and a parked CallSite array is formatted below") \
    X(ESTACK_GET,      "V8 stack-trace API: Get(%Error%, \"prepareStackTrace\"), the hook the formatting runs") \
    X(ESTACK_PREPARE,  "V8 stack-trace API: Error.prepareStackTrace(error, structuredStackTrace), whose result " \
                       "is memoized onto the Error") \
    X(ESTACK_NAME_GET, "V8 FormatStackTrace's header, ErrorUtils::ToString: name is Get(O, \"name\")") \
    X(ESTACK_NAME_STR, "V8 ErrorUtils::ToString: an undefined name is \"Error\", otherwise ToString(name)") \
    X(ESTACK_MSG_GET,  "V8 ErrorUtils::ToString: the construction message for an Error, otherwise " \
                       "Get(O, \"message\")") \
    X(ESTACK_MSG_STR,  "V8 ErrorUtils::ToString: an undefined message is \"\", otherwise ToString(message), then " \
                       "the empty tests and the concatenation; the frames follow")
enum { ESTACK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_error_get_stack_steps[] = { ESTACK_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* IS A prepareStackTrace CALL ALREADY RUNNING ON THIS FLOW? V8 keeps this on the isolate
   (Isolate::formatting_stack_trace) and returns the DEFAULT formatting while it is set — which is not a
   fallback but the documented contract: mjsunit's own formatter ends with `catch (e) {}; return error.stack;`,
   deliberately re-entering to get the default. Without the answer that re-entry calls the hook again, and with
   no stack bound in this engine (the calls trampoline onto the heap) it does not overflow — it runs until the
   machine is killed, which is how a V8 regression file that finishes in milliseconds there became an OOM here.
   The scope of the question is a CALL STACK, so it is asked of the running flow's frames rather than of a
   process-wide flag: two flows have two stacks, and one parked inside a hook must not answer for the other.
   0 when no read of a stack is running, 2 when one is in its header's name or message reads, 1 otherwise. */
static int js_error_stack_formatting(void)
{
    const TrampFrame *f;

    for (f = g_step_chain; f != NULL; f = f->up)
        if (f->cont_kind == CONT_STEP &&
            ((const JSStepHdr *)f->cont_state)->def->step == js_error_get_stack_step)
            return ((const JSStepHdr *)f->cont_state)->stage >= ESTACK_NAME_GET ? 2 : 1;
    return 0;
}

/* `p`'s parked frames as the default text, with `header` (consumed) as its first line, or with no header line
   when `header` is JS_UNDEFINED. Into s->result, memoized when s->memoize. */
static int js_error_get_stack_finish(JSContext *ctx, JSErrGetStack *s, JSValue header)
{
    JSObject *p = JS_VALUE_GET_OBJ(s->hdr.this_val);
    JSValue frames = js_callsite_array_render(ctx, p->u.object_data);

    if (JS_IsException(frames)) { JS_FreeValue(ctx, header); return -1; }
    if (JS_IsUndefined(header)) {
        s->result = frames;
    } else if (JS_IsNull(frames) || JS_IsEmptyString(frames)) {
        JS_FreeValue(ctx, frames);
        s->result = header;
    } else {
        /* each frame line ends in a newline (js_callsite_data_line), and V8's text ends at the last frame */
        JSString *fs = JS_VALUE_GET_STRING(frames);
        JSValue body = js_sub_string(ctx, fs, 0, fs->len - 1);

        JS_FreeValue(ctx, frames);
        if (JS_IsException(body)) { JS_FreeValue(ctx, header); return -1; }
        header = JS_ConcatString3(ctx, "", header, "\n");
        s->result = JS_IsException(header) ? (JS_FreeValue(ctx, body), JS_EXCEPTION) : JS_ConcatString(ctx, header, body);
    }
    if (JS_IsException(s->result)) { s->result = JS_UNDEFINED; return -1; }
    if (s->memoize) {
        cow_capture_obj(ctx, p);   /* forced-exec: a memoisation is a shared-state write */
        JS_FreeValue(ctx, p->u.object_data);
        p->u.object_data = js_dup(s->result);
    }
    return 0;
}

/* A read of the header threw (the exception is live): the header of what it threw, once. */
static int js_error_get_stack_abrupt(JSContext *ctx, JSErrGetStack *s)
{
    JSValue e = JS_GetException(ctx);

    JS_FreeValue(ctx, s->raw); s->raw = JS_UNDEFINED;
    JS_FreeValue(ctx, s->name); s->name = JS_UNDEFINED;
    JS_FreeValue(ctx, s->subject); s->subject = JS_UNDEFINED;
    s->hdr.get_phase = GET_PH_START;
    if (s->recovering || !JS_IsObject(e)) {
        JS_FreeValue(ctx, e);
        return js_error_get_stack_finish(ctx, s, JS_NewString(ctx, "<error>"));
    }
    s->recovering = 1;
    s->subject = e;
    s->hdr.stage = ESTACK_NAME_GET;
    return 1;   /* run the header stages again over `e` */
}

static int js_error_get_stack_step(JSContext *ctx, void *st, JSValue cb_result,
                                   JSValue **out_cb, int *out_argc)
{
    JSErrGetStack *s = st;
    JSObject *p;
    int r;

    if (s->hdr.stage == ESTACK_READ) {
        JSValue d;
        int formatting;
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->result = JS_UNDEFINED;
        s->cb[0] = JS_UNDEFINED; s->cb[1] = JS_UNDEFINED;
        s->cb[2] = JS_UNDEFINED; s->cb[3] = JS_UNDEFINED;
        s->subject = JS_UNDEFINED; s->raw = JS_UNDEFINED; s->name = JS_UNDEFINED;
        s->recovering = 0; s->memoize = 0;
        if (!js_tag_is_object_cell(JS_VALUE_GET_TAG(s->hdr.this_val))) {
            JS_ThrowTypeErrorNotAnObject(ctx);
            return -1;
        }
        p = JS_VALUE_GET_OBJ(s->hdr.this_val);
        if (p->class_id != JS_CLASS_ERROR)
            return 0;
        d = p->u.object_data;
        if (!js_error_stack_is_pending(d)) {
            DCHECK(JS_IsUndefined(d) || JS_IsString(d) || JS_IsNull(d),
                   "an Error's u.object_data is neither a formatted stack nor the parked CallSite array — "
                   "something other than build_backtrace wrote it");
            s->result = js_dup(d);
            return 0;
        }
        /* A hook already running on this flow reads the default: V8 answers it while
           Isolate::formatting_stack_trace is set, the documented contract mjsunit's own formatter is built on
           (it ends with `catch (e) {}; return error.stack;`). A read from inside a header's own name or message
           read answers the frames alone: there V8 recurses until its stack overflows, and this engine has no
           stack limit to stop it. */
        formatting = js_error_stack_formatting();
        if (formatting == 2)
            return js_error_get_stack_finish(ctx, s, JS_UNDEFINED);
        if (formatting == 1) {
            s->subject = js_dup(s->hdr.this_val);
            s->hdr.stage = ESTACK_NAME_GET;
        } else {
            s->hdr.stage = ESTACK_GET;
        }
    }
    if (s->hdr.stage == ESTACK_GET) {
        JSValue prepare;
        r = step_getprop_run(ctx, &s->hdr, ctx->error_ctor, JS_ATOM_prepareStackTrace, cb_result, &prepare,
                             out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r) return r < 0 ? -1 : r;
        p = JS_VALUE_GET_OBJ(s->hdr.this_val);
        /* A getter is the page's code, and a read of this error's stack inside it formats nothing, since this
           machine is on the chain (js_error_stack_formatting); the trace is still parked. */
        DCHECK(js_error_stack_is_pending(p->u.object_data),
               "an Error's parked trace was formatted while its own accessor was reading Error.prepareStackTrace");
        if (!JS_IsFunction(ctx, prepare)) {
            JS_FreeValue(ctx, prepare);
            s->memoize = 1;
            s->subject = js_dup(s->hdr.this_val);
            s->hdr.stage = ESTACK_NAME_GET;
        } else {
            s->cb[0] = js_dup(ctx->error_ctor);          /* `this` */
            s->cb[1] = prepare;                          /* the callee */
            s->cb[2] = js_dup(s->hdr.this_val);
            s->cb[3] = js_error_stack_sites_copy(ctx, p->u.object_data);
            if (JS_IsException(s->cb[3])) {
                s->cb[3] = JS_UNDEFINED;
                return -1;
            }
            s->hdr.stage = ESTACK_PREPARE;
            *out_cb = s->cb; *out_argc = 2;
            return 3;
        }
    }
    if (s->hdr.stage == ESTACK_PREPARE) {
        /* the hook's THROW propagates out of the accessor, exactly as any getter's does, and leaves the trace
           parked. */
        if (JS_IsException(cb_result))
            return -1;
        p = JS_VALUE_GET_OBJ(s->hdr.this_val);
        DCHECK(p->class_id == JS_CLASS_ERROR && js_error_stack_is_pending(p->u.object_data),
               "the Error whose stack was being formatted stopped being one mid-call, or a read inside its hook "
               "memoized — a read there answers the default and leaves the trace parked");
        cow_capture_obj(ctx, p);                      /* forced-exec: the memoisation is a shared-state write */
        JS_FreeValue(ctx, p->u.object_data);
        p->u.object_data = cb_result;                 /* memoized: the hook runs once per error */
        s->result = js_dup(p->u.object_data);
        return 0;
    }
    for (;;) {
        if (s->hdr.stage == ESTACK_NAME_GET) {
            r = step_getprop_run(ctx, &s->hdr, s->subject, JS_ATOM_name, cb_result, &s->raw, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r < 0) { if ((r = js_error_get_stack_abrupt(ctx, s)) == 1) continue; return r; }
            if (r) return r;
            s->hdr.stage = ESTACK_NAME_STR;
        }
        if (s->hdr.stage == ESTACK_NAME_STR) {
            if (JS_IsUndefined(s->raw)) {
                s->name = JS_AtomToString(ctx, JS_ATOM_Error);
                if (JS_IsException(s->name)) { s->name = JS_UNDEFINED; return -1; }
            } else {
                r = step_tostring_run(ctx, &s->hdr, s->raw, cb_result, &s->name, out_cb, out_argc);
                cb_result = JS_UNDEFINED;
                if (r < 0) { if ((r = js_error_get_stack_abrupt(ctx, s)) == 1) continue; return r; }
                if (r) return r;
                JS_FreeValue(ctx, s->raw); s->raw = JS_UNDEFINED;
            }
            s->hdr.stage = ESTACK_MSG_GET;
        }
        if (s->hdr.stage == ESTACK_MSG_GET) {
            JSObject *sp = JS_VALUE_GET_OBJ(s->subject);
            JSProperty *pr;
            JSShapeProperty *prs = sp->class_id == JS_CLASS_ERROR
                                   ? find_own_property(&pr, sp, JS_ATOM_Private_error_message) : NULL;

            if (prs) {
                s->raw = js_dup(pr->u.value);
            } else {
                r = step_getprop_run(ctx, &s->hdr, s->subject, JS_ATOM_message, cb_result, &s->raw, out_cb,
                                     out_argc);
                cb_result = JS_UNDEFINED;
                if (r < 0) { if ((r = js_error_get_stack_abrupt(ctx, s)) == 1) continue; return r; }
                if (r) return r;
            }
            s->hdr.stage = ESTACK_MSG_STR;
        }
        DCHECK(s->hdr.stage == ESTACK_MSG_STR, "the Error stack accessor resumed in an unknown stage");
        {
            JSValue msg, header;

            if (JS_IsUndefined(s->raw)) {
                msg = js_empty_string(ctx->rt);
            } else {
                r = step_tostring_run(ctx, &s->hdr, s->raw, cb_result, &msg, out_cb, out_argc);
                cb_result = JS_UNDEFINED;
                if (r < 0) { if ((r = js_error_get_stack_abrupt(ctx, s)) == 1) continue; return r; }
                if (r) return r;
                JS_FreeValue(ctx, s->raw); s->raw = JS_UNDEFINED;
            }
            if (JS_IsEmptyString(s->name)) {
                JS_FreeValue(ctx, s->name);
                header = msg;
            } else if (JS_IsEmptyString(msg)) {
                JS_FreeValue(ctx, msg);
                header = s->name;
            } else {
                header = JS_ConcatString3(ctx, "", s->name, ": ");
                header = JS_IsException(header) ? (JS_FreeValue(ctx, msg), JS_EXCEPTION)
                                                : JS_ConcatString(ctx, header, msg);
            }
            s->name = JS_UNDEFINED;
            if (JS_IsException(header)) return -1;
            if (s->recovering) {
                header = JS_ConcatString3(ctx, "<error: ", header, ">");
                if (JS_IsException(header)) return -1;
            }
            return js_error_get_stack_finish(ctx, s, header);
        }
    }
}

/* WHAT THIS MACHINE OWNS (JSTrampStepDef.visit). Error.prepareStackTrace is the page's function and the
   CallSite array is handed to it, so both ride the request; the header's subject and the reads it holds too. */
static void js_error_get_stack_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSErrGetStack *s = st;
    int i;
    v->val(ctx, &s->result);
    for (i = 0; i < 4; i++) v->val(ctx, &s->cb[i]);
    v->val(ctx, &s->subject);
    v->val(ctx, &s->raw);
    v->val(ctx, &s->name);
}

static JSValue js_error_get_stack_fini(JSContext *ctx, void *st, bool take_result)
{
    JSErrGetStack *s = st;
    JSValue r = take_result ? s->result : JS_UNDEFINED;
    if (take_result) s->result = JS_UNDEFINED;
    return r;
}

/* DELETED: js_error_set_stack's C body. The error-stack accessor's setter IS
   SetterThatIgnoresPrototypeProperties(E, %Error.prototype%, "stack", v), which %Iterator.prototype%'s two
   accessors already have a machine for — and the C body ran all THREE of its page-visible operations from C:
   `E.[[GetOwnProperty]]("stack")` (JS_GetOwnPropertyFlagsInternal, which is a `getOwnPropertyDescriptor` trap on a
   Proxy receiver — what test262's setter tests reached), CreateDataPropertyOrThrow and Set(E,"stack",v,true).
   Only its step 3 is not in the AO, so only step 3 is declared, as the definition's precheck. */
static int js_error_stack_precheck(JSContext *ctx, const struct JSStepHdr *h)
{
    if (!JS_IsString(step_arg(h, 0))) {   /* step 3: v must ALREADY be a String; nothing is coerced */
        JS_ThrowTypeError(ctx, "Error.prototype.stack setter expects a string");
        return -1;
    }
    return 0;
}

static const JSCFunctionListEntry js_error_proto_funcs[] = {
    JS_CFUNC_STEP_DEF("toString", 0, STEPDEF_ERROR_TOSTRING ),
    JS_PROP_STRING_DEF("name", "Error", JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE ),
    JS_PROP_STRING_DEF("message", "", JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE ),
    JS_CGETSET_STEP_BOTH_DEF("stack", STEPDEF_ERROR_GET_STACK, STEPDEF_ERROR_SET_STACK ),
};

static JSValue js_error_isError(JSContext *ctx, JSValueConst this_val,
                                int argc, JSValueConst *argv)
{
    JSValue u = js_concolic_predicate(ctx, js_error_isError, "Error.isError", JS_LANG_TYPE_OBJECT, 1, argv);

    return JS_IsUninitialized(u) ? js_bool(JS_IsError(argv[0])) : u;
}

/* proposal-error-capturestacktrace §20.5.2.1 Error.captureStackTrace ( O [ , limit ] ), under its data-property
   strategy. Steps 1-3 build the string and run none of the page's code; the define is DefinePropertyOrThrow on
   the page's O, which on a Proxy is the `defineProperty` trap, so it is a DEFINE request.
   Named residual. Not covered: Chrome 155's shape, an own `stack` accessor formatted at the first read, so its
   text has no header line and Error.prepareStackTrace never runs for it. Next diff builds: V8's own `stack`
   accessor on every Error and capture target, reading through the Error stack machine. Absence shows as: a
   captured object's stack starting at its first `at` line, and a hook that is never called for it. */
typedef struct JSErrCapture {
    JSStepHdr hdr;
    JSValue result;       /* DONE (owned) */
    JSValue cb[2];        /* [O, string] for the DEFINE request (owned) */
} JSErrCapture;
#define ERRCAP_STAGES(X) \
    X(ERRCAP_BUILD,  "proposal-error-capturestacktrace §20.5.2.1 steps 1-5 (O is an Object; the stack string; " \
                     "the realm's strategy, which is data-property here)") \
    X(ERRCAP_DEFINE, "proposal-error-capturestacktrace §20.5.2.1 step 6 (DefinePropertyOrThrow(O, \"stack\", " \
                     "{ [[Value]]: string, [[Writable]]: true, [[Enumerable]]: false, [[Configurable]]: true }))")
enum { ERRCAP_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_error_capture_steps[] = { ERRCAP_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_error_capture_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSErrCapture *s = st;

    if (s->hdr.stage == ERRCAP_BUILD) {
        JSValueConst v = step_arg(&s->hdr, 0);
        JSValue stack;

        JS_FreeValue(ctx, cb_result);
        s->result = JS_UNDEFINED;
        s->cb[0] = JS_UNDEFINED; s->cb[1] = JS_UNDEFINED;
        if (!js_tag_is_object_cell(JS_VALUE_GET_TAG(v))) {
            JS_ThrowTypeErrorNotAnObject(ctx);
            return -1;
        }
        build_backtrace(ctx, v, step_arg(&s->hdr, 1), NULL, 0, 0,
                        JS_BACKTRACE_FLAG_SKIP_FIRST_LEVEL | JS_BACKTRACE_FLAG_FILTER_FUNC, &stack);
        if (JS_IsUndefined(stack))
            return 0;                      /* a capture was already in progress; there is nothing to install */
        s->cb[0] = js_dup(v);
        s->cb[1] = stack;
        s->hdr.desc_flags = JS_PROP_THROW | JS_PROP_DEFINE_PROPERTY
                          | JS_PROP_HAS_VALUE | JS_PROP_HAS_WRITABLE | JS_PROP_WRITABLE
                          | JS_PROP_HAS_ENUMERABLE | JS_PROP_HAS_CONFIGURABLE | JS_PROP_CONFIGURABLE;
        s->hdr.stage = ERRCAP_DEFINE;
        *out_cb = s->cb; *out_argc = (int)JS_ATOM_stack;
        return 10;   /* DEFINE */
    }
    DCHECK(s->hdr.stage == ERRCAP_DEFINE, "Error.captureStackTrace resumed in no stage");
    if (JS_IsException(cb_result)) return -1;
    JS_FreeValue(ctx, cb_result);
    return 0;
}

static void js_error_capture_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSErrCapture *s = st;
    v->val(ctx, &s->result);
    v->val(ctx, &s->cb[0]);
    v->val(ctx, &s->cb[1]);
}

static JSValue js_error_capture_fini(JSContext *ctx, void *st, bool take_result)
{
    JSErrCapture *s = st;
    JSValue r = take_result ? s->result : JS_UNDEFINED;
    if (take_result) s->result = JS_UNDEFINED;
    return r;
}

static const JSCFunctionListEntry js_error_funcs[] = {
    JS_CFUNC_DEF("isError", 1, js_error_isError ),
    JS_CFUNC_STEP_DEF("captureStackTrace", 2, STEPDEF_ERROR_CAPTURE ),
    /* V8's data property, writable, enumerable and configurable as Chrome 155 reports it. prepareStackTrace is
       absent until a page assigns it. Both are ordinary properties, so a flow's write is captured like any other. */
    JS_PROP_INT32_DEF("stackTraceLimit", 10, JS_PROP_C_W_E ),
};

