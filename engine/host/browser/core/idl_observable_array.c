/* Web IDL §3.10 Observable array exotic objects. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_observable_array.h"

#define OA_TYPES_MAX 4
static const IdlObservableArrayType *g_types[OA_TYPES_MAX];
static int g_ntypes;

/* The traps §3.10.1 to §3.10.8 define, each a machine: the inner object's operation may be the page's code (an accessor on
   %Array.prototype%, a Proxy as the prototype), and so may the length's conversion. */
typedef enum { OA_DEFINE, OA_DELETE, OA_GET, OA_GOPD, OA_HAS, OA_KEYS, OA_PREVENT, OA_SET, OA_TRAPS } OaTrap;
/* What a trap captures beside its handler: the [[Type]] and algorithms by id, the attribute's owner and [[BackingList]]. */
enum { OA_CD_TYPE, OA_CD_OWNER, OA_CD_LIST, OA_CD_N };

#define OA_STAGES(X) \
    X(OA_BEGIN, "Web IDL §3.10 Observable array exotic objects (a trap's steps up to a conversion or O's own operation)") \
    X(OA_UINT32, "Web IDL §3.10.9 Abstract operations, set the length (let uint32Len be ? ToUint32(newLen))") \
    X(OA_NUMBER, "Web IDL §3.10.9 Abstract operations, set the length (let numberLen be ? ToNumber(newLen))") \
    X(OA_INNER, "Web IDL §3.10 Observable array exotic objects (O's own operation on a key that is no index and no length)")
enum { OA_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const OA_STEPS[] = { OA_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;      /* first: the driver writes through it */
    double    first;    /* ToNumber's answer inside step 1's ToUint32 */
    JSValue   value;    /* owned: the length being set, or the value of a write to O */
    JSValue   result;   /* owned */
} OaState;

static void oa_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    OaState *s = st;

    v->val(ctx, &s->value);
    v->val(ctx, &s->result);
}

static JSValue oa_fini(JSContext *ctx, void *st, bool take_result)
{
    OaState *s = st;
    JSValue r = s->result;

    (void)ctx;
    if (!take_result) return JS_UNDEFINED;
    s->result = JS_UNDEFINED;
    return r;
}

static const IdlObservableArrayType *oa_type(int type)
{
    DCHECKF(type >= 0 && type < g_ntypes, "an observable array names type %d of %d", type, g_ntypes);
    return g_types[type];
}

uint32_t idl_observable_array_size(JSContext *ctx, JSValueConst list)
{
    JSValue len = JS_GetPropertyStr(ctx, list, "length");
    uint32_t n = 0;

    DCHECK(JS_IsArray(list), "an observable array's backing list is no Array");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

static void oa_truncate(JSContext *ctx, const IdlObservableArrayType *t, JSValueConst owner, JSValueConst list, uint32_t n)
{
    if (n == idl_observable_array_size(ctx, list)) return;
    t->written(ctx, owner);
    CHECK(JS_SetPropertyStr(ctx, (JSValue)list, "length", JS_NewUint32(ctx, n)) >= 0,
          "OOM shortening an observable array's backing list");
}

void idl_observable_array_clear(JSContext *ctx, int type, JSValueConst owner, JSValueConst list)
{
    oa_truncate(ctx, oa_type(type), owner, list, 0);
}

/* The attribute's set algorithm on `v` for `index`, and the list's write. */
static int oa_put(JSContext *ctx, const IdlObservableArrayType *t, JSValueConst owner, JSValueConst list, uint32_t index,
                  JSValueConst v)
{
    if (t->set(ctx, owner, v, index) < 0) return -1;
    t->written(ctx, owner);
    CHECK(JS_DefinePropertyValueUint32(ctx, list, index, JS_DupValue(ctx, v), JS_PROP_C_W_E) >= 0,
          "OOM writing an observable array's backing list");
    return 0;
}

int idl_observable_array_assign(JSContext *ctx, int type, JSValueConst owner, JSValueConst list, JSValueConst values)
{
    const IdlObservableArrayType *t = oa_type(type);
    uint32_t n = idl_observable_array_size(ctx, values);
    int r = 0;

    oa_truncate(ctx, t, owner, list, 0);
    for (uint32_t i = 0; i < n && r == 0; i++) {
        JSValue v = JS_GetPropertyUint32(ctx, values, i);

        DCHECK(t->is(v), "an observable array was assigned a sequence the declaration did not convert to its type");
        r = oa_put(ctx, t, owner, list, i, v);
        JS_FreeValue(ctx, v);
    }
    return r;
}

/* §3.10.9's set the indexed value: 1, 0 for an index past the end, or -1 with an exception live. */
static int oa_set_index(JSContext *ctx, const JSStepHdr *h, uint32_t index, JSValueConst v)
{
    const IdlObservableArrayType *t = oa_type(JS_VALUE_GET_INT(JS_StepClosureData(h, OA_CD_TYPE)));
    JSValueConst list = JS_StepClosureData(h, OA_CD_LIST);

    if (index > idl_observable_array_size(ctx, list)) return 0;
    /* Unknown input is no platform object, as at every position of an interface type (core/idl_args.c). */
    if (!t->is(v)) {
        JS_ThrowTypeError(ctx, "Failed to convert value to '%s'.", t->element);
        return -1;
    }
    return oa_put(ctx, t, JS_StepClosureData(h, OA_CD_OWNER), list, index, v) < 0 ? -1 : 1;
}

/* The descriptor field `name` of a trap's descriptor object, which the engine made as an ordinary object; false where it has
   none. */
static bool oa_field(JSContext *ctx, JSValueConst desc, const char *name, JSValue *pv)
{
    JSAtom a = JS_NewAtom(ctx, name);
    int have;

    CHECK(a != JS_ATOM_NULL, "OOM naming a property descriptor's field");
    have = JS_GetOwnSlot(ctx, pv, desc, a);
    JS_FreeAtom(ctx, a);
    if (have <= 0) *pv = JS_UNDEFINED;
    return have > 0;
}

/* Whether the field `name` is present and is `value`. */
static bool oa_field_is(JSContext *ctx, JSValueConst desc, const char *name, bool value)
{
    JSValue v;
    bool have = oa_field(ctx, desc, name, &v), is = have && (JS_ToBool(ctx, v) != 0) == value;

    JS_FreeValue(ctx, v);
    return is;
}

/* O.[[DefineOwnProperty]](P, descriptor), whose failure is the trap's false. */
static int oa_define_inner(JSContext *ctx, JSValueConst o, JSAtom p, JSValueConst desc)
{
    static const struct { const char *name; int has, on; } BIT[3] = {
        { "configurable", JS_PROP_HAS_CONFIGURABLE, JS_PROP_CONFIGURABLE },
        { "enumerable", JS_PROP_HAS_ENUMERABLE, JS_PROP_ENUMERABLE },
        { "writable", JS_PROP_HAS_WRITABLE, JS_PROP_WRITABLE },
    };
    JSValue value, get, set, bit;
    int flags = 0, r;

    if (oa_field(ctx, desc, "value", &value)) flags |= JS_PROP_HAS_VALUE;
    if (oa_field(ctx, desc, "get", &get)) flags |= JS_PROP_HAS_GET;
    if (oa_field(ctx, desc, "set", &set)) flags |= JS_PROP_HAS_SET;
    for (size_t i = 0; i < 3; i++) {
        if (!oa_field(ctx, desc, BIT[i].name, &bit)) continue;
        flags |= BIT[i].has | (JS_ToBool(ctx, bit) ? BIT[i].on : 0);
        JS_FreeValue(ctx, bit);
    }
    r = JS_DefineProperty(ctx, o, p, value, get, set, flags);
    JS_FreeValue(ctx, value);
    JS_FreeValue(ctx, get);
    JS_FreeValue(ctx, set);
    return r;
}

/* FromPropertyDescriptor (ECMA-262 §6.2.6.4), taking the record. */
static JSValue oa_from_descriptor(JSContext *ctx, JSPropertyDescriptor *d)
{
    JSValue o = JS_NewObject(ctx);
    int ok;

    CHECK(!JS_IsException(o), "OOM answering an observable array's property descriptor");
    if (d->flags & JS_PROP_GETSET) {
        ok = JS_DefinePropertyValueStr(ctx, o, "get", d->getter, JS_PROP_C_W_E) >= 0 &&
             JS_DefinePropertyValueStr(ctx, o, "set", d->setter, JS_PROP_C_W_E) >= 0;
        JS_FreeValue(ctx, d->value);
    } else {
        ok = JS_DefinePropertyValueStr(ctx, o, "value", d->value, JS_PROP_C_W_E) >= 0 &&
             JS_DefinePropertyValueStr(ctx, o, "writable", JS_NewBool(ctx, (d->flags & JS_PROP_WRITABLE) != 0),
                                       JS_PROP_C_W_E) >= 0;
        JS_FreeValue(ctx, d->getter);
        JS_FreeValue(ctx, d->setter);
    }
    ok = ok && JS_DefinePropertyValueStr(ctx, o, "enumerable", JS_NewBool(ctx, (d->flags & JS_PROP_ENUMERABLE) != 0),
                                         JS_PROP_C_W_E) >= 0 &&
         JS_DefinePropertyValueStr(ctx, o, "configurable", JS_NewBool(ctx, (d->flags & JS_PROP_CONFIGURABLE) != 0),
                                   JS_PROP_C_W_E) >= 0;
    CHECK(ok, "OOM answering an observable array's property descriptor");
    return o;
}

/* §3.10.6 ownKeys: the list's indices, then O's own keys. */
static JSValue oa_own_keys(JSContext *ctx, JSValueConst o, uint32_t length)
{
    JSValue keys = JS_NewArray(ctx);
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0, i;

    CHECK(!JS_IsException(keys), "OOM listing an observable array's keys");
    for (i = 0; i < length; i++) {
        JSAtom a = JS_NewAtomUInt32(ctx, i);

        JS_DefinePropertyValueUint32(ctx, keys, i, JS_AtomToString(ctx, a), JS_PROP_C_W_E);
        JS_FreeAtom(ctx, a);
    }
    CHECK(JS_GetOwnPropertyNames(ctx, &tab, &n, o, JS_GPN_STRING_MASK | JS_GPN_SYMBOL_MASK) >= 0,
          "OOM listing the keys of an observable array's inner object");
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, keys, length + i, JS_AtomToValue(ctx, tab[i].atom), JS_PROP_C_W_E);
    JS_FreePropertyEnum(ctx, tab, n);
    return keys;
}

/* §3.10.4 getOwnPropertyDescriptor. */
static JSValue oa_get_own(JSContext *ctx, JSValueConst o, JSValueConst list, uint32_t length, JSAtom p, bool is_length,
                          bool is_index, uint32_t index)
{
    JSPropertyDescriptor d = { 0, JS_UNDEFINED, JS_UNDEFINED, JS_UNDEFINED };

    if (is_length) {
        d.flags = JS_PROP_WRITABLE;
        d.value = JS_NewUint32(ctx, length);
    } else if (is_index) {
        if (index >= length) return JS_UNDEFINED;
        d.flags = JS_PROP_C_W_E;
        d.value = JS_GetPropertyUint32(ctx, list, index);
    } else {
        int have = JS_GetOwnPropertyNoUserCode(ctx, &d, o, p);

        CHECK(have >= 0, "an observable array's inner object threw for its own property");
        if (have == 0) return JS_UNDEFINED;
    }
    return oa_from_descriptor(ctx, &d);
}

/* The steps up to a conversion or O's own operation: 1 with s->result the trap's answer, 0 with hdr.stage and s->value what
   goes on, or -1 with an exception live. */
static int oa_begin(JSContext *ctx, OaState *s, OaTrap trap, JSValueConst o, JSAtom p)
{
    JSValueConst list = JS_StepClosureData(&s->hdr, OA_CD_LIST), desc = step_arg(&s->hdr, 2);
    uint32_t length = idl_observable_array_size(ctx, list), index = 0;
    JSAtom len_atom = JS_NewAtom(ctx, "length");
    const bool is_length = p == len_atom, is_index = p != JS_ATOM_NULL && JS_AtomIsIndex(ctx, &index, p);
    int answer = 1;

    JS_FreeAtom(ctx, len_atom);
    s->hdr.stage = OA_INNER;
    switch (trap) {
    case OA_DEFINE:
        if (!is_length && !is_index) {
            answer = oa_define_inner(ctx, o, p, desc);
            break;
        }
        /* A length is the one property of the two that is not configurable and not enumerable. */
        {
            JSValue v;
            bool accessor = oa_field(ctx, desc, "get", &v);

            JS_FreeValue(ctx, v);
            accessor = oa_field(ctx, desc, "set", &v) || accessor;
            JS_FreeValue(ctx, v);
            if (accessor || oa_field_is(ctx, desc, "configurable", is_length) ||
                oa_field_is(ctx, desc, "enumerable", is_length) || oa_field_is(ctx, desc, "writable", false)) {
                answer = 0;
                break;
            }
        }
        /* An absent [[Value]] is set as undefined and not passed over: Chrome 159.0.8154.112 throws the length's RangeError
           and the element's TypeError, where §3.10.1 returns true. */
        oa_field(ctx, desc, "value", &s->value);
        if (is_length) {
            s->hdr.stage = OA_UINT32;
            return 0;
        }
        answer = oa_set_index(ctx, &s->hdr, index, s->value);
        break;
    case OA_SET:
        if (is_index) {
            answer = oa_set_index(ctx, &s->hdr, index, step_arg(&s->hdr, 2));
            break;
        }
        s->value = JS_DupValue(ctx, step_arg(&s->hdr, 2));
        if (is_length) s->hdr.stage = OA_UINT32;
        return 0;
    case OA_DELETE:
        if (is_length) {
            answer = 0;
        } else if (is_index) {
            answer = length > 0 && index == length - 1;
            if (answer)
                oa_truncate(ctx, oa_type(JS_VALUE_GET_INT(JS_StepClosureData(&s->hdr, OA_CD_TYPE))),
                            JS_StepClosureData(&s->hdr, OA_CD_OWNER), list, index);
        } else {
            answer = JS_DeleteProperty(ctx, o, p, 0);
        }
        break;
    case OA_GET:
        if (!is_length && !is_index) return 0;
        s->result = is_length ? JS_NewUint32(ctx, length) : index < length ? JS_GetPropertyUint32(ctx, list, index)
                                                                           : JS_UNDEFINED;
        return 1;
    case OA_HAS:
        if (!is_length && !is_index) return 0;
        answer = is_length || index < length;
        break;
    case OA_GOPD:
        s->result = oa_get_own(ctx, o, list, length, p, is_length, is_index, index);
        return 1;
    case OA_KEYS:
        s->result = oa_own_keys(ctx, o, length);
        return 1;
    case OA_PREVENT:
        answer = 0;
        break;
    default:
        DFAIL("an observable array's trap is none §3.10 defines");
        answer = 0;
    }
    if (answer < 0) return -1;
    s->result = JS_NewBool(ctx, answer != 0);
    return 1;
}

static int oa_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    OaState *s = st;
    const OaTrap trap = (OaTrap)s->hdr.def->arg;
    JSValueConst o = step_arg(&s->hdr, 0);
    JSAtom p = JS_ATOM_NULL;
    double number;
    int r = 0, answer = 0;

    if (trap != OA_KEYS && trap != OA_PREVENT) {
        p = JS_ValueToAtom(ctx, step_arg(&s->hdr, 1));
        CHECK(p != JS_ATOM_NULL, "OOM naming the property an observable array was asked for");
    }
    if (s->hdr.stage == OA_BEGIN) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->value = s->result = JS_UNDEFINED;
        r = oa_begin(ctx, s, trap, o, p);
        if (r != 0) {
            JS_FreeAtom(ctx, p);
            return r < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
        }
    }
    if (s->hdr.stage == OA_INNER) {
        if (trap == OA_GET) {
            r = step_getprop_run(ctx, &s->hdr, o, p, cb_result, &s->result, out_cb, out_argc);
        } else if (trap == OA_HAS) {
            r = step_hasproperty_run(ctx, &s->hdr, o, p, cb_result, &answer, out_cb, out_argc);
            if (r == 0) s->result = JS_NewBool(ctx, answer != 0);
        } else {
            /* O is the receiver and its answer is not looked at, as in Chrome 159.0.8154.112: a setter's `this` is the inner
               object, and a write to a read-only property of it succeeds with no effect. */
            DCHECK(trap == OA_SET, "an observable array's trap waits for an operation it does not make");
            r = step_setprop_bare_run(ctx, &s->hdr, o, p, s->value, cb_result, out_cb, out_argc);
            if (r == 0) s->result = JS_TRUE;
        }
        JS_FreeAtom(ctx, p);
        return r < 0 ? JS_STEP_ABRUPT : r > 0 ? r : JS_STEP_DONE;
    }
    JS_FreeAtom(ctx, p);
    /* §3.10.9's set the length, which converts the value twice. */
    if (s->hdr.stage == OA_UINT32) {
        r = step_todouble_run(ctx, &s->hdr, s->value, cb_result, &s->first, out_cb, out_argc);
        if (r != 0) return r < 0 ? JS_STEP_ABRUPT : r;
        cb_result = JS_UNDEFINED;
        s->hdr.stage = OA_NUMBER;
    }
    DCHECK(s->hdr.stage == OA_NUMBER, "an observable array's trap resumed at a stage it does not have");
    r = step_todouble_run(ctx, &s->hdr, s->value, cb_result, &number, out_cb, out_argc);
    if (r != 0) return r < 0 ? JS_STEP_ABRUPT : r;
    {
        JSValueConst list = JS_StepClosureData(&s->hdr, OA_CD_LIST);
        double whole = isfinite(s->first) ? fmod(trunc(s->first), 4294967296.0) : 0;

        if (whole < 0) whole += 4294967296.0;
        if (!(whole == number)) {
            JS_ThrowRangeError(ctx, "The provided length is invalid.");
            return JS_STEP_ABRUPT;
        }
        answer = whole <= idl_observable_array_size(ctx, list);
        if (answer)
            oa_truncate(ctx, oa_type(JS_VALUE_GET_INT(JS_StepClosureData(&s->hdr, OA_CD_TYPE))),
                        JS_StepClosureData(&s->hdr, OA_CD_OWNER), list, (uint32_t)whole);
    }
    s->result = JS_NewBool(ctx, answer != 0);
    return JS_STEP_DONE;
}

#define OA_DEF(trap, section) \
    [trap] = { sizeof(OaState), oa_step, oa_fini, trap, .visit = oa_visit, .algorithm = section, .steps = OA_STEPS }
static const JSTrampStepDef OA_DEFS[OA_TRAPS] = {
    OA_DEF(OA_DEFINE, "Web IDL §3.10.1 defineProperty"),
    OA_DEF(OA_DELETE, "Web IDL §3.10.2 deleteProperty"),
    OA_DEF(OA_GET, "Web IDL §3.10.3 get"),
    OA_DEF(OA_GOPD, "Web IDL §3.10.4 getOwnPropertyDescriptor"),
    OA_DEF(OA_HAS, "Web IDL §3.10.5 has"),
    OA_DEF(OA_KEYS, "Web IDL §3.10.6 ownKeys"),
    OA_DEF(OA_PREVENT, "Web IDL §3.10.7 preventExtensions"),
    OA_DEF(OA_SET, "Web IDL §3.10.8 set"),
};
static const struct { const char *name; int length; } OA_TRAP[OA_TRAPS] = {
    [OA_DEFINE] = { "defineProperty", 3 }, [OA_DELETE] = { "deleteProperty", 2 }, [OA_GET] = { "get", 3 },
    [OA_GOPD] = { "getOwnPropertyDescriptor", 2 }, [OA_HAS] = { "has", 2 }, [OA_KEYS] = { "ownKeys", 1 },
    [OA_PREVENT] = { "preventExtensions", 0 }, [OA_SET] = { "set", 4 },
};
static int g_stepid[OA_TRAPS] = { -1, -1, -1, -1, -1, -1, -1, -1 };

void idl_observable_array_init(JSContext *ctx)
{
    if (g_stepid[0] >= 0) return;
    for (int i = 0; i < OA_TRAPS; i++) {
        g_stepid[i] = JS_RegisterStepDef(JS_GetRuntime(ctx), &OA_DEFS[i]);
        agent_state_id("element", &g_stepid[i], "a proxy trap of Web IDL §3.10 Observable array exotic objects");
    }
}

void idl_observable_array_free(void)
{
    g_ntypes = 0;
    agent_state_reached("element");   /* whose release puts the step ids back */
}

int idl_observable_array_declare(const IdlObservableArrayType *type)
{
    DCHECK(g_stepid[0] >= 0, "an observable array type was declared before the traps were registered");
    CHECK(g_ntypes < OA_TYPES_MAX, "more observable array attributes are declared than OA_TYPES_MAX: raise it");
    g_types[g_ntypes] = type;
    return g_ntypes++;
}

JSValue idl_observable_array_new(JSContext *ctx, int type, JSValueConst owner, JSValueConst list)
{
    JSValueConst data[OA_CD_N];
    JSValue inner = JS_NewArray(ctx), handler = JS_NewObjectProto(ctx, JS_NULL), oa;

    CHECK(!JS_IsException(inner) && !JS_IsException(handler), "OOM creating an observable array");
    (void)oa_type(type);
    data[OA_CD_TYPE] = JS_NewInt32(ctx, type);
    data[OA_CD_OWNER] = owner;
    data[OA_CD_LIST] = list;
    for (int i = 0; i < OA_TRAPS; i++) {
        JSValue trap = JS_NewStepClosure(ctx, g_stepid[i], OA_TRAP[i].length, OA_CD_N, data);

        CHECK(!JS_IsException(trap) && JS_DefinePropertyValueStr(ctx, handler, OA_TRAP[i].name, trap, JS_PROP_C_W_E) >= 0,
              "OOM creating an observable array's trap");
    }
    oa = JS_NewProxy(ctx, inner, handler);
    CHECK(!JS_IsException(oa), "OOM creating an observable array");
    JS_FreeValue(ctx, inner);
    JS_FreeValue(ctx, handler);
    return oa;
}
