/* Web IDL §3.2 JavaScript type mapping, IDL value to JavaScript value (see idl_to_js.h). */
#include "core/idl_to_js.h"

#include "check.h"

JSValue idl_dict_to_js(JSContext *ctx, const IdlDictDecl *d, JSValue *vals)
{
    const JSAtom *atoms;
    JSValue o;
    int i;

    DCHECK(d != NULL && vals != NULL, "a dictionary was converted to JavaScript with no declaration or no values");
    /* Interns the names once per declaration and seals §3.2.17's order over the member list. */
    atoms = idl_dict_declare(ctx, d);
    /* Step 1: OrdinaryObjectCreate(%Object.prototype%). */
    o = JS_NewObject(ctx);
    CHECK(!JS_IsException(o), "OOM creating the object a dictionary converts to");
    for (i = 0; i < d->n; i++) {
        CHECK(!JS_IsException(vals[i]), "OOM converting a dictionary member's value to JavaScript");
        if (JS_IsUninitialized(vals[i])) {
            DCHECK(d->members[i].dflt == IDL_DEFAULT_NONE,
                   "a dictionary member with a default value was absent from the IDL value converted to "
                   "JavaScript; Web IDL §3.2.17 says such a member always exists, so the producer must place it");
            continue;
        }
        /* Step 3.1.2.3, a define: [[DefineOwnProperty]] on an ordinary extensible object that has no such
           property can fail only to allocate. */
        CHECK(JS_DefinePropertyValue(ctx, o, atoms[i], vals[i], JS_PROP_C_W_E) >= 0,
              "OOM creating a dictionary member's property");
    }
    return o;
}
