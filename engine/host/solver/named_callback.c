/* The function a script's address names for its reply (see named_callback.h). */
#include "solver/named_callback.h"
#include "core/url/url.h"
#include "check.h"
#include <stdlib.h>
#include <string.h>

/* The value of the own data property `name` of `obj`, owned; undefined where it has none. */
static JSValue own_value(JSContext *ctx, JSValueConst obj, const char *name, size_t n)
{
    JSPropertyDescriptor pd;
    JSAtom atom;
    int has;

    if (!JS_IsObject(obj) || JS_IsProxy(obj)) return JS_UNDEFINED;
    atom = JS_NewAtomLen(ctx, name, n);
    CHECK(atom != JS_ATOM_NULL, "named callback: OOM naming a property");
    has = JS_GetOwnSlotDesc(ctx, &pd, obj, atom);
    JS_FreeAtom(ctx, atom);
    CHECK(has >= 0, "named callback: OOM reading a property's slot");
    if (!has) return JS_UNDEFINED;
    if (pd.flags & JS_PROP_GETSET) {
        JS_FreeValue(ctx, pd.getter);
        JS_FreeValue(ctx, pd.setter);
        return JS_UNDEFINED;
    }
    return pd.value;
}

/* Whether the path of names `path` reaches `fn` from the global object. */
static bool path_names(JSContext *ctx, const char *path, size_t n, JSValueConst fn)
{
    JSValue at = JS_GetGlobalObject(ctx);
    const char *end = path + n;
    bool same;

    for (const char *p = path; p <= end; ) {
        const char *dot = memchr(p, '.', (size_t)(end - p));
        size_t len = (size_t)((dot ? dot : end) - p);
        JSValue next = len ? own_value(ctx, at, p, len) : JS_UNDEFINED;

        JS_FreeValue(ctx, at);
        at = next;
        p += len + 1;
    }
    same = JS_IsObject(at) && JS_VALUE_GET_PTR(at) == JS_VALUE_GET_PTR(fn);
    JS_FreeValue(ctx, at);
    return same;
}

bool named_callback_is(JSContext *ctx, const char *url, JSValueConst fn)
{
    const char *q = strchr(url, '?'), *end = url + strcspn(url, "#");
    bool found = false;

    DCHECK(JS_IsObject(fn), "a script's callee is no object");
    for (q = q && q < end ? q + 1 : end; !found && q < end; ) {
        const char *amp = memchr(q, '&', (size_t)(end - q)), *stop = amp ? amp : end;
        const char *eq = memchr(q, '=', (size_t)(stop - q));

        if (eq && eq + 1 < stop) {
            size_t n;
            char *name = url_percent_decode(eq + 1, (size_t)(stop - eq - 1), &n);

            CHECK(name, "named callback: OOM decoding a query's value");
            found = path_names(ctx, name, n, fn);
            free(name);
        }
        q = stop + 1;
    }
    return found;
}
