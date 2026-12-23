/* Web Animations §6.6.3's keyframes argument. See keyframes_argument.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/animation/css_keyframe_effect.h"
#include "core/animation/keyframes_argument.h"
#include "core/css/css_easing_function.h"
#include "core/css/css_style_declaration.h"
#include "solver/concolic.h"

/* Where the read of the argument stands. */
enum {
    KA_METHOD = 0,      /* GetMethod(object, @@iterator), which chooses the form */
    KA_ITEM,            /* the next keyframe of the array form */
    KA_OWN_KEYS,        /* EnumerableOwnNames(keyframe input): the keys */
    KA_OWN_KEY,         /* the same: whether one is enumerable, and names an animatable property */
    KA_GET,             /* one member's value */
    KA_VALUE_METHOD,    /* the object form: whether that is a sequence */
    KA_VALUE,           /* its next value */
    KA_CONVERT,         /* the conversion of one value */
    KA_READ             /* everything is read */
};

/* The dictionary members every keyframe-like object has, in Web IDL's read order. */
static const char *const KA_MEMBER[] = { "composite", "easing", "offset" };
enum { KA_COMPOSITE = 0, KA_EASING, KA_OFFSET, KA_MEMBERS };

static JSValue ka_array(JSContext *ctx)
{
    JSValue a = JS_NewArrayInternal(ctx);

    CHECK(!JS_IsException(a), "a keyframes argument could not be read: out of memory");
    return a;
}

static void ka_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)
{
    CHECK(JS_DefinePropertyValueUint32(ctx, list, i, v, JS_PROP_C_W_E) >= 0,
          "a keyframes argument could not be read: out of memory");
}

static void ka_set(JSContext *ctx, JSValue *slot, JSValue v)
{
    JS_FreeValue(ctx, *slot);
    *slot = v;
}

void keyframes_argument_begin(KeyframesArgument *a)
{
    memset(a, 0, sizeof *a);
    iter_cursor_init(&a->items);
    iter_cursor_init(&a->values);
    a->src = a->names = a->frame = a->frames = a->seq = a->raw = a->list = a->keys = JS_UNDEFINED;
}

void keyframes_argument_visit(JSContext *ctx, KeyframesArgument *a, JSStepVisit *v)
{
    iter_cursor_visit(ctx, &a->items, v);
    iter_cursor_visit(ctx, &a->values, v);
    v->val(ctx, &a->src);
    v->val(ctx, &a->names);
    v->val(ctx, &a->frame);
    v->val(ctx, &a->frames);
    v->val(ctx, &a->seq);
    v->val(ctx, &a->raw);
    v->val(ctx, &a->list);
    v->val(ctx, &a->keys);
}

/* §6.5's "IDL attribute name to animation property name": `cssFloat` and `cssOffset`, a custom property as it is, and otherwise
   the attribute's dashed name. NULL for a name of no property an animation can have. OWNED. */
static char *ka_property_of(const char *idl)
{
    size_t n = strlen(idl), k = 0, i;
    char *out = malloc(2 * n + 2);
    CHECK(out != NULL, "a keyframes argument could not be read: out of memory");
    if (strncmp(idl, "--", 2) == 0) return n > 2 ? strcpy(out, idl) : (free(out), (char *)NULL);
    if (strcmp(idl, "cssFloat") == 0) return strcpy(out, "float");
    if (strcmp(idl, "cssOffset") == 0) idl = "offset";
    else if (strcmp(idl, "offset") == 0 || strcmp(idl, "float") == 0 || strchr(idl, '-') != NULL) return free(out), (char *)NULL;
    for (i = 0; idl[i] != '\0'; i++) {
        if (idl[i] >= 'A' && idl[i] <= 'Z') {
            out[k++] = '-';
            out[k++] = (char)(idl[i] - 'A' + 'a');
        } else {
            out[k++] = idl[i];
        }
    }
    out[k] = '\0';
    if (css_keyframe_property_applies(out)) return out;
    free(out);
    return NULL;
}

/* The member to read next as a C string, OWNED. */
static char *ka_name(JSContext *ctx, const KeyframesArgument *a)
{
    JSValue v = JS_GetPropertyUint32(ctx, a->names, a->i);
    const char *s = JS_ToCString(ctx, v);
    char *out;

    CHECK(s != NULL, "a keyframes argument could not be read: out of memory");
    out = strdup(s);
    CHECK(out != NULL, "a keyframes argument could not be read: out of memory");
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
    return out;
}

/* Starts §6.6.3's process a keyframe-like object over `src` (owned): its dictionary members first, then its own names. */
static void ka_object(JSContext *ctx, KeyframesArgument *a, JSValue src)
{
    uint32_t i;

    ka_set(ctx, &a->src, src);
    ka_set(ctx, &a->names, ka_array(ctx));
    ka_set(ctx, &a->frame, JS_NewObjectProto(ctx, JS_NULL));
    CHECK(!JS_IsException(a->frame), "a keyframes argument could not be read: out of memory");
    for (i = 0; i < KA_MEMBERS; i++) ka_put(ctx, a->names, i, JS_NewString(ctx, KA_MEMBER[i]));
    a->i = 0;
    a->n = KA_MEMBERS;
    a->phase = KA_GET;
}

/* Sorts the own names at `names` past its dictionary members "in ascending order by the Unicode codepoints", which bytes of
   UTF-8 are in. */
static void ka_sort(JSContext *ctx, JSValueConst names, uint32_t n)
{
    uint32_t i, j;

    for (i = KA_MEMBERS + 1; i < n; i++)
        for (j = i; j > KA_MEMBERS; j--) {
            JSValue x = JS_GetPropertyUint32(ctx, names, j - 1), y = JS_GetPropertyUint32(ctx, names, j);
            const char *sx = JS_ToCString(ctx, x), *sy = JS_ToCString(ctx, y);
            bool swap;

            CHECK(sx != NULL && sy != NULL, "a keyframes argument could not be read: out of memory");
            swap = strcmp(sx, sy) > 0;
            JS_FreeCString(ctx, sx);
            JS_FreeCString(ctx, sy);
            if (!swap) {
                JS_FreeValue(ctx, x);
                JS_FreeValue(ctx, y);
                break;
            }
            ka_put(ctx, names, j - 1, y);
            ka_put(ctx, names, j, x);
        }
}

/* Ends one member: its value, or its values, under its property's name. */
static void ka_member_done(JSContext *ctx, KeyframesArgument *a)
{
    char *idl = ka_name(ctx, a), *name = a->i < KA_MEMBERS ? idl : ka_property_of(idl);
    /* A dictionary member's key cannot be a property's: `offset` and the rest are no supported property here but `offset` the
       shorthand, whose IDL name is cssOffset. */
    char key[128];

    DCHECK(name != NULL && strlen(name) + 2 < sizeof key, "a member no property names was read of a keyframe");
    snprintf(key, sizeof key, "%s%s", a->i < KA_MEMBERS ? "." : "", name);
    JS_SetPropertyStr(ctx, a->frame, key, a->list);
    a->list = JS_UNDEFINED;
    if (name != idl) free(name);
    free(idl);
    a->i++;
    a->phase = KA_GET;
}

/* Takes the converted value `v` (owned) of the member being read. */
static void ka_value(JSContext *ctx, KeyframesArgument *a, JSValue v, bool sequence)
{
    if (!a->lists) {
        ka_set(ctx, &a->list, v);
        ka_member_done(ctx, a);
        return;
    }
    if (!JS_IsObject(a->list)) {
        ka_set(ctx, &a->list, ka_array(ctx));
        a->list_n = 0;
    }
    ka_put(ctx, a->list, a->list_n++, v);
    if (sequence) a->phase = KA_VALUE;
    else ka_member_done(ctx, a);
}

/* The conversion of `raw` to the type of member `i`: `double?` for an offset, else a DOMString, an enumeration's for a composite.
   Unknown input is its example.
   Named residual. Not covered: the source of an unknown keyframe value, which its example alone reaches the effect without. Next
   diff builds: declarations that carry a source, as CSSOM's setProperty holds one. Absence shows as: a value an attacker sets
   that arrives in `getKeyframes()` as a plain string. */
static int ka_convert(JSContext *ctx, JSStepHdr *hdr, KeyframesArgument *a, JSValue in, JSValue *out, JSValue **out_cb,
                      int *out_argc)
{
    static const char *const COMPOSITE[] = { "replace", "add", "accumulate", "auto" };
    const char *s;
    double d;
    size_t i;
    int r;

    if (a->i == KA_OFFSET) {
        JSValue number = concolic_is(a->raw) ? concolic_example(ctx, a->raw) : JS_DupValue(ctx, a->raw);

        if (JS_IsNull(number) || JS_IsUndefined(number)) {
            JS_FreeValue(ctx, in);
            JS_FreeValue(ctx, number);
            *out = JS_NULL;
            return 0;
        }
        r = step_todouble_run(ctx, hdr, number, in, &d, out_cb, out_argc);
        JS_FreeValue(ctx, number);
        if (r != 0) return r;
        if (!isfinite(d)) {
            JS_ThrowTypeError(ctx, "Failed to read the 'offset' property: The provided double value is non-finite.");
            return -1;
        }
        *out = JS_NewFloat64(ctx, d);
        return 0;
    }
    if (concolic_is(a->raw)) {
        JS_FreeValue(ctx, in);
        *out = concolic_example_string(ctx, a->raw);
        if (!JS_IsString(*out)) *out = JS_NewString(ctx, "");
    } else {
        r = step_tostring_run(ctx, hdr, a->raw, in, out, out_cb, out_argc);
        if (r != 0) return r;
    }
    if (a->i != KA_COMPOSITE) return 0;
    s = JS_ToCString(ctx, *out);
    CHECK(s != NULL, "a keyframes argument could not be read: out of memory");
    for (i = 0; i < sizeof COMPOSITE / sizeof COMPOSITE[0] && strcmp(COMPOSITE[i], s) != 0; i++) {}
    if (i == sizeof COMPOSITE / sizeof COMPOSITE[0]) {
        JS_ThrowTypeError(ctx, "Failed to read the 'composite' property: The provided value '%s' is not a valid enum value of "
                               "type CompositeOperationOrAuto.", s);
        r = -1;
    } else {
        r = 0;
    }
    JS_FreeCString(ctx, s);
    if (r != 0) {
        JS_FreeValue(ctx, *out);
        *out = JS_UNDEFINED;
    }
    return r;
}

/* One own key: kept where it is enumerable and names a property an animation can have. */
static int ka_own_key(JSContext *ctx, JSStepHdr *hdr, KeyframesArgument *a, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue key = JS_GetPropertyUint32(ctx, a->keys, a->i), desc = JS_UNDEFINED, on;
    JSAtom atom = JS_ValueToAtom(ctx, key);
    const char *s;
    char *name = NULL;
    int r = 0;

    CHECK(atom != JS_ATOM_NULL, "a keyframes argument could not be read: out of memory");
    if (JS_IsString(key)) {
        s = JS_ToCString(ctx, key);
        CHECK(s != NULL, "a keyframes argument could not be read: out of memory");
        name = ka_property_of(s);
        JS_FreeCString(ctx, s);
    }
    r = step_getownprop_run(ctx, hdr, a->src, atom, in, &desc, out_cb, out_argc);
    if (r == 0) {
        on = JS_IsObject(desc) ? JS_GetPropertyStr(ctx, desc, "enumerable") : JS_FALSE;
        if (name != NULL && JS_ToBool(ctx, on)) ka_put(ctx, a->names, a->n++, JS_DupValue(ctx, key));
        JS_FreeValue(ctx, on);
        JS_FreeValue(ctx, desc);
        a->i++;
    }
    free(name);
    JS_FreeAtom(ctx, atom);
    JS_FreeValue(ctx, key);
    return r;
}

static uint32_t ka_length(JSContext *ctx, JSValueConst arr)
{
    JSValue len = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

int keyframes_argument_run(JSContext *ctx, JSStepHdr *hdr, KeyframesArgument *a, JSValueConst object, JSValue in,
                           JSValue **out_cb, int *out_argc)
{
    JSValue v = JS_UNDEFINED;
    JSAtom atom;
    char *name;
    int r;

    DCHECK(JS_IsObject(object), "a keyframes argument was read that is no object");
    for (;;) {
        switch (a->phase) {
        case KA_METHOD:
            r = step_getprop_run(ctx, hdr, object, JS_WellKnownSymbolAtom(JS_WKS_ITERATOR), in, &v, out_cb, out_argc);
            if (r != 0) return r;
            r = idl_get_method(ctx, v, "a keyframes argument's @@iterator");
            if (r > 0) iter_cursor_init_from_method(ctx, &a->items, v);
            else JS_FreeValue(ctx, v);
            if (r < 0) return -1;
            a->lists = r == 0;
            a->frames = ka_array(ctx);
            if (a->lists) ka_object(ctx, a, JS_DupValue(ctx, object));
            else a->phase = KA_ITEM;
            in = JS_UNDEFINED;
            continue;
        case KA_ITEM:
            r = iter_cursor_run(ctx, hdr, &a->items, object, in, out_cb, out_argc);
            if (r != 0) return r;
            in = JS_UNDEFINED;
            if (a->items.done) {
                a->phase = KA_READ;
                continue;
            }
            if (JS_IsObject(a->items.value)) {
                ka_object(ctx, a, JS_DupValue(ctx, a->items.value));
            } else if (JS_IsNull(a->items.value) || JS_IsUndefined(a->items.value)) {
                ka_put(ctx, a->frames, a->frames_n++, JS_NewObjectProto(ctx, JS_NULL));
            } else {
                JS_ThrowTypeError(ctx, "Keyframes must be objects, or null or undefined");
                return -1;
            }
            continue;
        case KA_GET:
            if (a->i == a->n) {
                JS_FreeValue(ctx, in);
                in = JS_UNDEFINED;
                if (a->n == KA_MEMBERS && !JS_IsObject(a->keys)) {
                    a->phase = KA_OWN_KEYS;
                    continue;
                }
                ka_set(ctx, &a->keys, JS_UNDEFINED);
                ka_put(ctx, a->frames, a->frames_n++, a->frame);
                a->frame = JS_UNDEFINED;
                a->phase = a->lists ? KA_READ : KA_ITEM;
                continue;
            }
            name = ka_name(ctx, a);
            atom = JS_NewAtom(ctx, name);
            free(name);
            CHECK(atom != JS_ATOM_NULL, "a keyframes argument could not be read: out of memory");
            r = step_getprop_run(ctx, hdr, a->src, atom, in, &v, out_cb, out_argc);
            JS_FreeAtom(ctx, atom);
            if (r != 0) return r;
            in = JS_UNDEFINED;
            /* Web IDL §3.2.17 step 4.1.4: a member that is undefined is absent. */
            if (a->i < KA_MEMBERS && JS_IsUndefined(v)) {
                a->i++;
                continue;
            }
            ka_set(ctx, &a->raw, v);
            a->phase = a->lists && JS_IsObject(v) && !concolic_is(v) ? KA_VALUE_METHOD : KA_CONVERT;
            continue;
        case KA_VALUE_METHOD:
            r = step_getprop_run(ctx, hdr, a->raw, JS_WellKnownSymbolAtom(JS_WKS_ITERATOR), in, &v, out_cb, out_argc);
            if (r != 0) return r;
            in = JS_UNDEFINED;
            r = idl_get_method(ctx, v, "a keyframe member's @@iterator");
            if (r < 0) {
                JS_FreeValue(ctx, v);
                return -1;
            }
            if (r == 0) {
                JS_FreeValue(ctx, v);
                a->phase = KA_CONVERT;
                continue;
            }
            iter_cursor_init(&a->values);
            iter_cursor_init_from_method(ctx, &a->values, v);
            ka_set(ctx, &a->seq, a->raw);
            a->raw = JS_UNDEFINED;
            ka_set(ctx, &a->list, ka_array(ctx));
            a->list_n = 0;
            a->phase = KA_VALUE;
            continue;
        case KA_VALUE:
            r = iter_cursor_run(ctx, hdr, &a->values, a->seq, in, out_cb, out_argc);
            if (r != 0) return r;
            in = JS_UNDEFINED;
            if (a->values.done) {
                ka_set(ctx, &a->seq, JS_UNDEFINED);
                ka_member_done(ctx, a);
                continue;
            }
            ka_set(ctx, &a->raw, JS_DupValue(ctx, a->values.value));
            a->phase = KA_CONVERT;
            continue;
        case KA_CONVERT: {
            const bool sequence = JS_IsObject(a->seq);

            r = ka_convert(ctx, hdr, a, in, &v, out_cb, out_argc);
            if (r != 0) return r;
            in = JS_UNDEFINED;
            ka_value(ctx, a, v, sequence);
            continue;
        }
        case KA_OWN_KEYS:
            r = step_ownkeys_run(ctx, hdr, a->src, in, &v, out_cb, out_argc);
            if (r != 0) return r;
            in = JS_UNDEFINED;
            ka_set(ctx, &a->keys, v);
            a->i = 0;
            a->phase = KA_OWN_KEY;
            continue;
        case KA_OWN_KEY:
            if (a->i < ka_length(ctx, a->keys)) {
                r = ka_own_key(ctx, hdr, a, in, out_cb, out_argc);
                if (r != 0) return r;
                in = JS_UNDEFINED;
                continue;
            }
            ka_sort(ctx, a->names, a->n);
            a->i = KA_MEMBERS;
            a->phase = KA_GET;
            continue;
        case KA_READ:
            JS_FreeValue(ctx, in);
            return 0;
        }
        CHECK_FAIL("a keyframes argument was resumed at a phase it does not have");
    }
}

/* ---- the keyframes ------------------------------------------------------------------------------------------- */

void keyframes_compute_offsets(KeyframeList *l)
{
    size_t i, j, from;

    if (l->n == 0) return;
    if (l->v[l->n - 1].automatic) l->v[l->n - 1].offset = 1;
    if (l->n > 1 && l->v[0].automatic) l->v[0].offset = 0;
    /* "For each pair of keyframes A and B where … both … have a computed keyframe offset that is not null, and all keyframes
       between … have a null computed keyframe offset, calculate the computed keyframe offset of each keyframe between A and B". */
    for (from = 0, i = 1; i < l->n; i++) {
        if (l->v[i].automatic && i + 1 < l->n) continue;
        for (j = from + 1; j < i; j++)
            l->v[j].offset = l->v[from].offset + (l->v[i].offset - l->v[from].offset) * (double)(j - from) / (double)(i - from);
        from = i;
    }
}

/* A member of the object `o` this file made, NULL for one it lacks. OWNED. */
static char *ka_text(JSContext *ctx, JSValueConst o, const char *key, uint32_t at, bool list)
{
    JSValue v = JS_GetPropertyStr(ctx, o, key), e;
    const char *s;
    char *out = NULL;

    if (list && JS_IsObject(v)) {
        e = JS_GetPropertyUint32(ctx, v, at);
        JS_FreeValue(ctx, v);
        v = e;
    }
    if (JS_IsString(v)) {
        s = JS_ToCString(ctx, v);
        CHECK(s != NULL, "a keyframes argument could not be read: out of memory");
        out = strdup(s);
        CHECK(out != NULL, "a keyframes argument could not be read: out of memory");
        JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, v);
    return out;
}

/* The offset at `at` of `o`'s offsets, or false where it is null or past them. */
static bool ka_offset(JSContext *ctx, JSValueConst o, uint32_t at, bool list, double *out)
{
    JSValue v = JS_GetPropertyStr(ctx, o, ".offset"), e;
    bool has;

    if (list && JS_IsObject(v)) {
        e = JS_GetPropertyUint32(ctx, v, at);
        JS_FreeValue(ctx, v);
        v = e;
    }
    has = JS_IsNumber(v);
    if (has) JS_ToFloat64(ctx, out, v);
    JS_FreeValue(ctx, v);
    return has;
}

static uint32_t ka_count(JSContext *ctx, JSValueConst o, const char *key)
{
    JSValue v = JS_GetPropertyStr(ctx, o, key);
    uint32_t n = JS_IsObject(v) ? ka_length(ctx, v) : 0;

    JS_FreeValue(ctx, v);
    return n;
}

/* An easing of the argument, by "the syntax … defined for the easing member of the EffectTiming dictionary"; NULL with a
   TypeError live. OWNED. */
static char *ka_easing(JSContext *ctx, char *text)
{
    char *easing = keyframe_easing_of(ctx, text != NULL ? text : "linear");

    if (easing == NULL) JS_ThrowTypeError(ctx, "'%s' is not a valid value for easing", text);
    free(text);
    return easing;
}

/* The property names of `o`, in the order they were read. */
static JSPropertyEnum *ka_properties(JSContext *ctx, JSValueConst o, uint32_t *n)
{
    JSPropertyEnum *tab = NULL;

    CHECK(JS_GetOwnPropertyNames(ctx, &tab, n, o, JS_GPN_STRING_MASK) == 0, "a keyframes argument could not be read: out of memory");
    return tab;
}

/* Declares `name: value` in `k` where the value is one of the property's. */
static void ka_declare(Keyframe *k, const char *name, const char *value)
{
    char *v;

    if (value == NULL) return;
    v = cssom_parse_a_css_value(name, value);
    if (v != NULL && v[0] != '\0') keyframe_declare(k, name, v);
    free(v);
}

/* The array form: one keyframe an item. */
static bool ka_take_items(JSContext *ctx, KeyframesArgument *a, KeyframeList *out)
{
    uint32_t i, j, n;

    for (i = 0; i < a->frames_n; i++) {
        JSValue o = JS_GetPropertyUint32(ctx, a->frames, i);
        char *composite = ka_text(ctx, o, ".composite", 0, false), *easing = ka_easing(ctx, ka_text(ctx, o, ".easing", 0, false));
        double offset = 0;
        const bool given = ka_offset(ctx, o, 0, false, &offset);
        JSPropertyEnum *tab;
        Keyframe *k;

        if (easing == NULL) {
            free(composite);
            JS_FreeValue(ctx, o);
            return false;
        }
        k = keyframe_list_add(out, offset, easing, composite != NULL ? keyframe_composite_of(composite) : KEYFRAME_COMPOSITE_AUTO);
        k->automatic = !given;
        free(easing);
        free(composite);
        tab = ka_properties(ctx, o, &n);
        for (j = 0; j < n; j++) {
            const char *name = JS_AtomToCString(ctx, tab[j].atom);

            CHECK(name != NULL, "a keyframes argument could not be read: out of memory");
            if (name[0] != '.') {
                char *value = ka_text(ctx, o, name, 0, false);

                ka_declare(k, name, value);
                free(value);
            }
            JS_FreeCString(ctx, name);
        }
        JS_FreePropertyEnum(ctx, tab, n);
        JS_FreeValue(ctx, o);
    }
    return true;
}

/* The object form: each property's values spread over [0, 1], and those of one offset one keyframe. */
static bool ka_take_lists(JSContext *ctx, KeyframesArgument *a, KeyframeList *out)
{
    JSValue o = JS_GetPropertyUint32(ctx, a->frames, 0);
    uint32_t n, i, j, count;
    JSPropertyEnum *tab = ka_properties(ctx, o, &n);
    bool ok = true;
    size_t m;

    for (i = 0; i < n; i++) {
        const char *name = JS_AtomToCString(ctx, tab[i].atom);

        CHECK(name != NULL, "a keyframes argument could not be read: out of memory");
        count = name[0] != '.' ? ka_count(ctx, o, name) : 0;
        for (j = 0; j < count; j++) {
            const double at = count == 1 ? 1 : (double)j / (double)(count - 1);
            char *value = ka_text(ctx, o, name, j, true);
            Keyframe *k = NULL;

            for (m = 0; m < out->n && k == NULL; m++)
                if (out->v[m].offset == at) k = &out->v[m];
            if (k == NULL) {
                k = keyframe_list_add(out, at, "linear", KEYFRAME_COMPOSITE_AUTO);
                k->automatic = true;
            }
            ka_declare(k, name, value);
            free(value);
        }
        JS_FreeCString(ctx, name);
    }
    JS_FreePropertyEnum(ctx, tab, n);
    keyframe_list_sort(out);
    for (m = 0; m < out->n; m++) {
        double offset;

        if (!ka_offset(ctx, o, (uint32_t)m, true, &offset)) continue;
        out->v[m].offset = offset;
        out->v[m].automatic = false;
    }
    /* "If easings has fewer items than processed keyframes, repeat"; one past them is parsed all the same. */
    count = ka_count(ctx, o, ".easing");
    for (m = 0; ok && count > 0 && (m < out->n || m < count); m++) {
        char *easing = ka_easing(ctx, ka_text(ctx, o, ".easing", (uint32_t)m % count, true));

        ok = easing != NULL;
        if (ok && m < out->n) {
            free(out->v[m].easing);
            out->v[m].easing = easing;
        } else {
            free(easing);
        }
    }
    count = ka_count(ctx, o, ".composite");
    for (m = 0; count > 0 && m < out->n; m++) {
        char *composite = ka_text(ctx, o, ".composite", (uint32_t)m % count, true);

        out->v[m].composite = keyframe_composite_of(composite);
        free(composite);
    }
    JS_FreeValue(ctx, o);
    return ok;
}

bool keyframes_argument_take(JSContext *ctx, KeyframesArgument *a, KeyframeList *out)
{
    double last = -INFINITY;
    size_t i;

    DCHECK(a->phase == KA_READ, "a keyframes argument's keyframes were taken before it was read");
    memset(out, 0, sizeof *out);
    if (!(a->lists ? ka_take_lists(ctx, a, out) : ka_take_items(ctx, a, out))) goto refused;
    for (i = 0; i < out->n; i++) {
        if (out->v[i].automatic) continue;
        if (out->v[i].offset < last) {
            JS_ThrowTypeError(ctx, "Offsets must be monotonically non-decreasing.");
            goto refused;
        }
        last = out->v[i].offset;
    }
    for (i = 0; i < out->n; i++)
        if (!out->v[i].automatic && (out->v[i].offset < 0 || out->v[i].offset > 1)) {
            JS_ThrowTypeError(ctx, "Offsets must be null or in the range [0,1].");
            goto refused;
        }
    keyframes_compute_offsets(out);
    return true;
refused:
    keyframe_list_free(out);
    return false;
}
