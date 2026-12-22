/* Web IDL §3.9 Legacy platform objects, for an interface with an indexed property getter: what `list[0]`,
   `nodes[i]` and `attrs[0]` read. An interface declares how many indices it supports and what is at one
   (IdlIndexedDecl); the index test, the descriptor, the key enumeration and the refusals are written once here.

   Each lookup is the algorithm and never a snapshot of properties, since these objects are views over state
   that changes under them. All of §3.9.1 and §3.9.3-§3.9.6 are here because they only agree together: without
   the define, `list[99] = "x"` creates an own property that hides the getter at 99. §3.9.2 [[Set]] on an
   interface with no indexed property setter is those answers: the descriptor refuses an index in range, and the
   define one past the end. */
#include <stddef.h>
#include <string.h>
#include <stdlib.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include <stdio.h>
#include "core/idl_indexed.h"
#include "core/idl_named.h"   /* §3.9.7's named property visibility algorithm, steps 4-5 */
#include "idl_indexed_getters.h"   /* generated: the interfaces with an indexed property getter */

static JSClassID g_class;
static int       g_ready;

/* Whether `prop` is a String key: a Symbol is no supported property name, and JS_AtomToCString would hand the
   named getter its description. §3.9.7's array index test is JS_AtomIsIndex, which refuses a Symbol, a leading
   zero, a sign and 2**32 - 1. */
static bool atom_is_string(JSContext *ctx, JSAtom prop)
{
    JSValue v = JS_AtomToValue(ctx, prop);
    bool s = JS_IsString(v);

    JS_FreeValue(ctx, v);
    return s;
}

/* §3.9'S ONE QUESTION ABOUT A WRITE TO AN INDEX: does the interface declare an INDEXED PROPERTY SETTER? Three
 * of §3.9's internal methods read it and none of them may answer it differently — §3.9.1
 * [[GetOwnProperty]]'s LegacyPlatformObjectGetOwnProperty step 1.2.7 sets desc.[[Writable]] from it ("If O
 * implements an interface with an indexed property setter, then set desc.[[Writable]] to true, otherwise set
 * it to false."),
 * §3.9.2 [[Set]] step 1.1 decides from it whether to invoke one, and §3.9.3 [[DefineOwnProperty]] step 1.2
 * refuses on it. So it is answered ONCE, here, and read three times.
 *
 * NAMED RESIDUAL — the code below is CORRECT for every interface that reaches it and NARROWER than §3.9.3.
 *  WHAT IS NOT COVERED: an interface that DECLARES an indexed property setter, spelled
 *    `setter undefined (unsigned long index, T value)` in its IDL. A grep of that spelling over the checked-out
 *    @webref IDL finds nine, in three standards: HTML §2.6.4.3 The HTMLOptionsCollection interface and §4.10.7
 *    The select element (the INTERFACE section — §15.5.16 carries the same title for the rendering), SVG's five
 *    list interfaces, and CSS Typed OM's CSSUnparsedValue and CSSTransformValue. Of these this engine builds
 *    only HTMLSelectElement's indexed GETTER (core/html/html_select.c), so this answers `false` for every
 *    decl; `select[0] = option` is therefore refused.
 *  WHAT THE NEXT DIFF BUILDS: a `setter` callback on IdlIndexedDecl, this predicate returning `d->setter !=
 *    NULL`, and §3.9.7's invoke an indexed property setter steps (ToUint32 on P, the `creating` flag, the
 *    conversion of V to the type of the operation's second argument) called from step 1.3 of the define arm
 *    below, where the DCHECK there stands today.
 *  HOW ITS ABSENCE WOULD SHOW: on the day such an interface is added and this still answers false,
 *    `select.options[0] = new Option()` is refused instead of replacing the option, and
 *    `Object.getOwnPropertyDescriptor(select.options, "0").writable` reads false where a browser reads true. */
static bool has_indexed_setter(const IdlIndexedDecl *d)
{
    (void)d;
    return false;
}

/* The per-object state: the interface's decl, borrowed, and the index cache the decl asks for (`cache_size`
   bytes, zeroed, or NULL for none), which is derived state: valid only while dom_cow_version and its owner
   stand still, so a flow graph writes none of its bytes and a rebuilt object starts with an empty one. The
   record's layout (RECORD_LAYOUT) is how the runtime frees it and a flow graph writes it. */
typedef struct { const IdlIndexedDecl *decl; void *cache; size_t cache_size; } IdlIndexedObj;

/* Every decl an object can be built with, declared at its component's init: a flow graph names a decl by its
   interface's name, which is the same in every process of this build, and resolves the name here. A fact about
   the binary, so it outlives any runtime. */
enum { IDL_INDEXED_DECLS = 32 };
static const IdlIndexedDecl *g_decls[IDL_INDEXED_DECLS];
static uint32_t g_decl_names[IDL_INDEXED_DECLS];
static int g_n_decls;

static uint32_t decl_name_of(const IdlIndexedDecl *d)
{
    uint32_t h = 2166136261u;   /* FNV-1a over the interface's name */

    for (const unsigned char *c = (const unsigned char *)d->interface_name; *c; c++) h = (h ^ *c) * 16777619u;
    return h ? h : 1;
}
static bool decl_is_declared(const IdlIndexedDecl *d)
{
    for (int i = 0; i < g_n_decls; i++)
        if (g_decls[i] == d) return true;
    return false;
}
void idl_indexed_declare(const IdlIndexedDecl *decl)
{
    uint32_t name;

    DCHECK(decl != NULL && decl->interface_name != NULL, "an indexed decl was declared with no interface name");
    if (decl_is_declared(decl)) return;
    name = decl_name_of(decl);
    for (int i = 0; i < g_n_decls; i++)
        DCHECKF(g_decl_names[i] != name, "indexed decls for %s and %s share a flow graph name — two decls of one "
                "interface, or a hash collision, which the name has to tell apart", g_decls[i]->interface_name,
                decl->interface_name);
    CHECK(g_n_decls < IDL_INDEXED_DECLS, "more indexed decls were declared than the table holds");
    g_decls[g_n_decls] = decl;
    g_decl_names[g_n_decls++] = name;
}

static uint32_t record_decl_name(const void *rec, const void *field)
{
    const IdlIndexedDecl *d = *(const IdlIndexedDecl *const *)field;

    (void)rec;
    DCHECKF(decl_is_declared(d), "an indexed object holds %s's decl, which its component never declared",
            d->interface_name);
    return decl_name_of(d);
}
static void *record_decl_resolve(const void *rec, const void *field, uint32_t name)
{
    (void)rec; (void)field;
    for (int i = 0; i < g_n_decls; i++)
        if (g_decl_names[i] == name) return (void *)g_decls[i];
    return NULL;
}
static void record_cache_release(JSRuntime *rt, void *cache)
{
    (void)rt;
    free(cache);
}
static void *record_cache_rebuild(const void *rec)
{
    const IdlIndexedObj *o = rec;

    return o->cache_size ? calloc(1, o->cache_size) : NULL;
}
static bool record_valid(const void *rec)
{
    const IdlIndexedObj *o = rec;

    return o->cache_size == o->decl->cache_size && (o->cache != NULL) == (o->cache_size != 0);
}
static const JSRecordBorrow RECORD_DECL = { "Web IDL indexed-property decl", record_decl_name, record_decl_resolve };
static const JSRecordCache RECORD_CACHE = { record_cache_release, record_cache_rebuild };
static const JSRecordField RECORD_FIELDS[] = {
    { offsetof(IdlIndexedObj, decl), JS_REC_BORROWED, 0, NULL, NULL, &RECORD_DECL },
    { offsetof(IdlIndexedObj, cache), JS_REC_CACHE, 0, NULL, NULL, NULL, &RECORD_CACHE },
};
static const JSRecordLayout RECORD_LAYOUT = { sizeof(IdlIndexedObj), NULL, 0, RECORD_FIELDS, 2, NULL, false, NULL,
                                              record_valid };

static const IdlIndexedDecl *decl_of(JSValueConst obj)
{
    IdlIndexedObj *o = JS_GetOpaque(obj, g_class);
    return o ? o->decl : NULL;
}

bool idl_indexed_is(JSValueConst v, const IdlIndexedDecl *decl)
{
    DCHECK(decl != NULL, "an indexed implementation test was asked about no declaration");
    return decl_of(v) == decl;
}

void *idl_indexed_cache(JSValueConst obj)
{
    IdlIndexedObj *o = JS_GetOpaque(obj, g_class);

    if (!o || !o->decl->cache_size) return NULL;
    DCHECK(o->cache != NULL && o->cache_size == o->decl->cache_size,
           "an indexed object's cache is absent, or sized for another decl than the one it holds");
    return o->cache;
}

static int indexed_getters_cmp(const void *key, const void *row)
{
    return strcmp((const char *)key, *(const char *const *)row);
}

/* Whether `iface`'s own IDL definition has an indexed property getter (browser/idl_indexed_getters.h). */
static bool idl_indexed_declared(const char *iface)
{
    return bsearch(iface, IDL_INDEXED_GETTERS, sizeof IDL_INDEXED_GETTERS / sizeof IDL_INDEXED_GETTERS[0],
                   sizeof IDL_INDEXED_GETTERS[0], indexed_getters_cmp) != NULL;
}

/* Asserts that `d`, already known not to be NULL, is complete and names an interface whose IDL has an indexed
   property getter. The message names the interface, since the hooks of several classes come through here. A
   macro, so the line it stamps is the internal method's. */
#define DCHECK_DECL(d)                                                                                        \
    do {                                                                                                      \
        DCHECKF((d)->interface_name && (d)->length && (d)->item,                                              \
                "an indexed interface's decl reached one of Web IDL §3.9's internal methods without an "      \
                "interface name, a length or an item — the decl is a static per-interface constant, so the "  \
                "class that resolved this one built it incomplete (interface_name=%s)",                       \
                (d)->interface_name ? (d)->interface_name : "(unnamed)");                                     \
        DCHECKF(!(d)->interface_name || idl_indexed_declared((d)->interface_name),                            \
                "%s's decl answers indexed properties and browser/idl_indexed_getters.h says its IDL has no " \
                "indexed property getter — fix the decl's interface, or regenerate the table with "           \
                "`node engine/idlgen.mjs --regen`", (d)->interface_name);                                     \
    } while (0)

int idl_indexed_own_property(JSContext *ctx, JSPropertyDescriptor *desc, JSValueConst obj, JSAtom prop,
                             const IdlIndexedDecl *d)
{
    uint32_t i;
    JSValue v;

    if (!d) return 0;
    DCHECK_DECL(d);
    if (JS_AtomIsIndex(ctx, &i, prop)) {
        /* LegacyPlatformObjectGetOwnProperty step 1.2. Past the end it answers no property and the named getter
           is not asked (step 1.3). */
        v = (i < d->length(ctx, obj)) ? d->item(ctx, obj, i) : JS_UNDEFINED;
    } else if (d->named && atom_is_string(ctx, prop) && !idl_named_hidden_by_prototype(ctx, obj, prop)) {
        /* Step 2. The visibility algorithm's prototype walk (its steps 4-5) is asked before the lookup of its
           step 1: no interface here has [LegacyOverrideBuiltIns], and the walk reads slots alone, so the order
           cannot be seen and a member's own name costs no lookup. */
        const char *s = JS_AtomToCString(ctx, prop);
        if (!s) return -1;
        v = d->named(ctx, obj, s);
        JS_FreeCString(ctx, s);
    } else {
        return 0;
    }
    if (JS_IsUndefined(v)) return 0;   /* not a supported index or name */
    if (!desc) { JS_FreeValue(ctx, v); return 1; }
    /* A value, never an accessor, which the engine's C read path relies on. [[Writable]] is the answer §3.9.3's
       define refuses on.

       Named residual. Not covered: a named property's [[Enumerable]], which [LegacyUnenumerableNamedProperties]
       makes false on HTMLCollection and NamedNodeMap. Next diff builds: a flag on IdlIndexedDecl and the named
       arm's own descriptor, for the step on HTMLCollection too. Absence shows as:
       `Object.getOwnPropertyDescriptor(el.attributes, "title").enumerable` true where Chrome 159 reads false. */
    desc->flags = (has_indexed_setter(d) ? JS_PROP_WRITABLE : 0) | JS_PROP_ENUMERABLE | JS_PROP_CONFIGURABLE;
    desc->value = v;
    desc->getter = JS_UNDEFINED;
    desc->setter = JS_UNDEFINED;
    return 1;
}

/* Web IDL §3.9.6 [[OwnPropertyKeys]] step 2: the supported property indices in ascending order. quickjs appends
   the object's ordinary keys (steps 4-5).

   Named residual. Not covered: step 3, the visible supported property names. Next diff builds: them after the
   indices, as a step for a live collection, whose enumeration is a walk that rests. Absence shows as:
   `Object.getOwnPropertyNames(el.children)` without the ids Chrome 159 lists after the indices. */
int idl_indexed_own_property_names(JSContext *ctx, JSPropertyEnum **ptab, uint32_t *plen, JSValueConst obj,
                                   const IdlIndexedDecl *d)
{
    JSPropertyEnum *tab;
    uint32_t n, i;

    if (!d) { *ptab = NULL; *plen = 0; return 0; }
    n = d->length(ctx, obj);
    tab = n ? js_malloc(ctx, sizeof(*tab) * n) : NULL;
    if (n && !tab) return -1;
    for (i = 0; i < n; i++) {
        char buf[16];
        snprintf(buf, sizeof buf, "%u", i);
        tab[i].is_enumerable = 1;
        tab[i].atom = JS_NewAtom(ctx, buf);
        if (tab[i].atom == JS_ATOM_NULL) {
            while (i--) JS_FreeAtom(ctx, tab[i].atom);
            js_free(ctx, tab);
            return -1;
        }
    }
    *ptab = tab;
    *plen = n;
    return 0;
}

/* Web IDL §3.9.3 [[DefineOwnProperty]] step 1, which refuses every array index, supported or not: past the end,
   OrdinarySet reaches it through CreateDataProperty, and an own property there would hide the getter once the
   collection grows. Any other key is an ordinary property, defined with the exotic step suppressed, since this
   hook stands in place of that path.

   Named residual. Not covered: step 2, which refuses a supported property name. Next diff builds: it for
   HTMLCollection and NamedNodeMap, over the step their named lookup needs. Absence shows as:
   `Object.defineProperty(el.attributes, "title", {value: 1})` creating a property that hides the attribute
   where Chrome 159 throws a TypeError. */
int idl_indexed_define_own_property(JSContext *ctx, JSValueConst obj, JSAtom prop, JSValueConst val,
                                    JSValueConst getter, JSValueConst setter, int flags,
                                    const IdlIndexedDecl *d)
{
    uint32_t i;

    if (d) {
        DCHECK_DECL(d);
        if (JS_AtomIsIndex(ctx, &i, prop)) {
            /* Step 1.1. A data descriptor has [[Value]] or [[Writable]] (ECMA-262 §6.2.6); an accessor and a
               generic one fail here. */
            if (!(flags & (JS_PROP_HAS_VALUE | JS_PROP_HAS_WRITABLE)))
                return JS_RefuseOrThrowTypeError(ctx, flags,
                                                 "an indexed property of a legacy platform object cannot be "
                                                 "defined from a descriptor that is not a data descriptor");
            /* Step 1.2. The DCHECK is has_indexed_setter's residual made into a crash: the moment that
               predicate can answer true, step 1.3 — §3.9.7's invoke an indexed property setter — must exist,
               and this refusal must stop being the answer. */
            DCHECKF(!has_indexed_setter(d),
                    "%s declares an INDEXED PROPERTY SETTER and Web IDL §3.9.3 step 1.3 is not built — the "
                    "define must invoke it through §3.9.7's invoke an indexed property setter (ToUint32 on P, "
                    "the `creating` flag, the conversion of V to the setter's second argument type) instead of "
                    "refusing here", d->interface_name);
            return JS_RefuseOrThrowTypeError(ctx, flags,
                                             "this interface declares no indexed property setter, so an "
                                             "indexed property of it cannot be defined or assigned");
        }
    }
    return JS_DefineProperty(ctx, obj, prop, val, getter, setter, flags | JS_PROP_NO_EXOTIC);
}

/* Web IDL §3.9.4 [[Delete]] step 1: a supported index cannot be deleted, and any other index deletes as absent.

   Named residual. Not covered: step 2, which answers false for a visible named property. Next diff builds:
   [[Delete]] of a String key through the keyed entry as a step, since a live collection's lookup is a walk that
   rests; idl_named_hidden_by_prototype is its visibility test. Absence shows as: `delete el.children.someId`
   answering true where Chrome 159 answers false, and not throwing in strict code. */
int idl_indexed_delete_property(JSContext *ctx, JSValueConst obj, JSAtom prop, const IdlIndexedDecl *d)
{
    uint32_t i;

    if (!d) return true;
    DCHECK_DECL(d);
    if (JS_AtomIsIndex(ctx, &i, prop))
        return i >= d->length(ctx, obj);
    /* quickjs asks this only after its scan of the object's own properties missed, so step 4 is what is left. */
    return true;
}

/* Web IDL §3.9.5 [[PreventExtensions]]: false, so Object.freeze and Object.preventExtensions throw a TypeError. */
static int idl_indexed_prevent_extensions(JSContext *ctx, JSValueConst obj)
{
    const IdlIndexedDecl *d = decl_of(obj);

    (void)ctx;
    DCHECK(d != NULL, "an object of the indexed-property class has no decl at a prevent-extensions");
    return 0;
}

/* The hooks of this file's own class, over the decl its objects store. idl_indexed_new alone builds one and
   stores the decl in the same call, so each hook asserts it. A class that keeps its objects' state elsewhere,
   such as core/css/css_rule.c's, resolves its decl its own way and calls the functions above. */
static int idl_indexed_get_own(JSContext *ctx, JSPropertyDescriptor *desc, JSValueConst obj, JSAtom prop)
{
    const IdlIndexedDecl *d = decl_of(obj);

    DCHECK(d != NULL, "an object of the indexed-property class has no decl — idl_indexed_new is the only thing "
                      "that builds one and it CHECKs the allocation carrying it, so this object reached the "
                      "class by another route");
    return idl_indexed_own_property(ctx, desc, obj, prop, d);
}

static int idl_indexed_own_names(JSContext *ctx, JSPropertyEnum **ptab, uint32_t *plen, JSValueConst obj)
{
    const IdlIndexedDecl *d = decl_of(obj);

    DCHECK(d != NULL, "an object of the indexed-property class has no decl at its key enumeration");
    return idl_indexed_own_property_names(ctx, ptab, plen, obj, d);
}

static int idl_indexed_define_own(JSContext *ctx, JSValueConst obj, JSAtom prop, JSValueConst val,
                                  JSValueConst getter, JSValueConst setter, int flags)
{
    const IdlIndexedDecl *d = decl_of(obj);

    DCHECK(d != NULL, "an object of the indexed-property class has no decl at a define — §3.9.3's array-index "
                      "arm would then fall through to the ordinary define and create the shadowing own "
                      "property it exists to refuse");
    return idl_indexed_define_own_property(ctx, obj, prop, val, getter, setter, flags, d);
}

static int idl_indexed_delete(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    const IdlIndexedDecl *d = decl_of(obj);

    DCHECK(d != NULL, "an object of the indexed-property class has no decl at a delete — §3.9.4's array-index "
                      "arm would then answer true for a supported index");
    return idl_indexed_delete_property(ctx, obj, prop, d);
}

/* There is no exotic [[HasProperty]]: §3.9 does not override it, so `in` is OrdinaryHasProperty, this object's
   [[GetOwnProperty]] and then its prototype chain. A quickjs `has_property` hook answers for the chain too, so
   one here would make `"length" in list` false. */
/* JSClassExoticMethods.get_own_property_step: the decl's own step for `prop`, or JS_UNDEFINED. Owned. */
static JSValue idl_indexed_get_own_step(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    const IdlIndexedDecl *d = decl_of(obj);
    uint32_t i;

    DCHECK(d != NULL, "an object of the indexed-property class has no decl at a keyed read");
    if (!d->own_step) return JS_UNDEFINED;
    if (d->named && !JS_AtomIsIndex(ctx, &i, prop) && atom_is_string(ctx, prop) &&
        idl_named_hidden_by_prototype(ctx, obj, prop))
        return JS_UNDEFINED;   /* the prototype answers: no walk for a member's own name */
    DCHECK(!has_indexed_setter(d),
           "an indexed interface with a step [[GetOwnProperty]] has an indexed property setter, whose descriptor "
           "is writable where the class's get_own_property_step_flags state it is not");
    return d->own_step(ctx, obj, prop);
}

/* JSClassExoticMethods.get_own_property_names_step: the decl's own step, or JS_UNDEFINED. Owned. */
static JSValue idl_indexed_own_names_step(JSContext *ctx, JSValueConst obj)
{
    const IdlIndexedDecl *d = decl_of(obj);

    DCHECK(d != NULL, "an object of the indexed-property class has no decl at a key enumeration");
    DCHECK(!d->own_step == !d->own_names_step,
           "an indexed decl answers its keyed reads and its key enumeration by different means — a walk the one "
           "rests over the other runs from C");
    return d->own_names_step ? d->own_names_step(ctx, obj) : JS_UNDEFINED;
}

static JSClassExoticMethods g_exotic = {
    .get_own_property = idl_indexed_get_own,
    .get_own_property_step = idl_indexed_get_own_step,
    .get_own_property_names_step = idl_indexed_own_names_step,
    /* Web IDL §3.9.7 Abstract operations, LegacyPlatformObjectGetOwnProperty steps 1.2.7-8, for a decl with no
       indexed property setter: not writable, enumerable, configurable. A named property's descriptor differs,
       so a step answers op 2 for an index only. */
    .get_own_property_step_flags = JS_PROP_ENUMERABLE | JS_PROP_CONFIGURABLE,
    .get_own_property_names = idl_indexed_own_names,
    .define_own_property = idl_indexed_define_own,
    .delete_property = idl_indexed_delete,
    .prevent_extensions = idl_indexed_prevent_extensions,
    /* The hook parses an index and reads the component's own state, so the engine's accessor walk may run it
       from C. */
    .get_own_property_no_user_code = true,
};

static JSClassDef g_class_def = {
    "IndexedProperties", NULL, NULL, NULL, &g_exotic, &RECORD_LAYOUT
};

void idl_indexed_init(JSContext *ctx)
{
    DCHECK(!g_ready, "idl_indexed_init ran twice — one instance is one document");
    g_class = 0;
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_class, &g_class_def) == 0,
          "the indexed-property class could not be registered");
    g_ready = 1;
}

void idl_indexed_free(JSRuntime *rt)
{
    (void)rt;
    g_ready = 0;
}

JSValue idl_indexed_new(JSContext *ctx, JSValueConst proto, const IdlIndexedDecl *decl)
{
    JSValue obj;

    DCHECK(g_ready, "an indexed-property object was built before its class was registered");
    DCHECK(decl != NULL, "an indexed-property object was built with no decl");
    DCHECK_DECL(decl);
    DCHECKF(decl_is_declared(decl), "an indexed-property object was built with %s's decl, which its component's "
            "init never declared (idl_indexed_declare), so no flow graph can name it", decl->interface_name);
    obj = JS_NewObjectProtoClass(ctx, proto, g_class);
    if (JS_IsException(obj)) return obj;
    {
        /* The decl is borrowed and outlives every object; the zeroed cache says that nothing is cached. */
        IdlIndexedObj *o = calloc(1, sizeof *o);

        CHECK(o != NULL, "an indexed-property object could not allocate its per-object state");
        o->decl = decl;
        o->cache_size = decl->cache_size;
        o->cache = decl->cache_size ? calloc(1, decl->cache_size) : NULL;
        CHECK(!decl->cache_size || o->cache != NULL, "an indexed-property object could not allocate its cache");
        JS_SetOpaque(obj, o);
    }
    return obj;
}

void idl_indexed_define_iterator(JSContext *ctx, JSValueConst proto, const char *iface)
{
    JSAtom a = JS_WellKnownSymbolAtom(JS_WKS_ITERATOR);
    JSValue values;
    int r;

    if (!idl_indexed_declared(iface)) return;
    values = JS_GetArrayProtoValues(ctx);
    DCHECKF(JS_IsFunction(ctx, values), "%s.prototype was built before its realm's %%Array.prototype.values%% "
                                        "intrinsic existed", iface);
#if APICLIENT_DEV
    {
        JSPropertyDescriptor had;
        int own = JS_GetOwnSlotDesc(ctx, &had, proto, a);

        DCHECKF(own == 0, "%s.prototype already has its own %%Symbol.iterator%% when Web IDL §3.7.9 Iterable "
                          "declarations step 1.1 runs — the step belongs to idl_interface_tag alone", iface);
        if (own == 1) { JS_FreeValue(ctx, had.value); JS_FreeValue(ctx, had.getter); JS_FreeValue(ctx, had.setter); }
    }
#endif
    /* DefineMethodProperty(..., false): writable, configurable, not enumerable. */
    r = JS_DefinePropertyValue(ctx, (JSValue)proto, a, values, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
    CHECKF(r >= 0, "Web IDL §3.7.9 Iterable declarations step 1.1's %%Symbol.iterator%% could not be defined "
                   "on %s.prototype", iface);
    DCHECKF(r == 1, "Web IDL §3.7.9 Iterable declarations step 1.1's %%Symbol.iterator%% define was refused "
                    "on %s.prototype, which this realm has just created", iface);
}

/* §3.7.9 step 1.2, called by the interface that declares `iterable<V>`. */
void idl_indexed_install_value_iterator(JSContext *ctx, JSValueConst proto)
{
    /* in the order of step 1.2's substeps, which `Reflect.ownKeys` reads back */
    static const char *const NAMES[] = { "entries", "keys", "values", "forEach" };
    JSValue global = JS_GetGlobalObject(ctx);
    JSValue arr = JS_GetPropertyStr(ctx, global, "Array");
    JSValue ap = JS_GetPropertyStr(ctx, arr, "prototype");
    unsigned k;

#if APICLIENT_DEV
    {
        /* idl_interface_tag has performed step 1.1 on this prototype already. */
        JSPropertyDescriptor d;
        JSValue values = JS_GetArrayProtoValues(ctx);
        int own = JS_GetOwnSlotDesc(ctx, &d, proto, JS_WellKnownSymbolAtom(JS_WKS_ITERATOR));

        DCHECK(own == 1 && JS_VALUE_GET_PTR(d.value) == JS_VALUE_GET_PTR(values),
               "§3.7.9 step 1.2's value-iterator members were asked for on a prototype step 1.1 did not give "
               "%Array.prototype.values% as its %Symbol.iterator% — step 1.2 is nested in step 1, so the "
               "interface has no indexed property getter in browser/idl_indexed_getters.h");
        if (own == 1) { JS_FreeValue(ctx, d.value); JS_FreeValue(ctx, d.getter); JS_FreeValue(ctx, d.setter); }
        JS_FreeValue(ctx, values);
    }
#endif
    for (k = 0; k < sizeof(NAMES) / sizeof(NAMES[0]); k++) {
        JSValue f = JS_GetPropertyStr(ctx, ap, NAMES[k]);
        int r;
        DCHECK(JS_IsFunction(ctx, f), "an Array.prototype iterator member named by §3.7.9 step 1.2 is missing");
        /* CreateDataPropertyOrThrow: a define, enumerable, and never a [[Set]] through the prototype chain. */
        r = JS_DefinePropertyValueStr(ctx, (JSValue)proto, NAMES[k], f, JS_PROP_C_W_E);
        /* The step's `!`: it cannot fail but for memory. */
        CHECK(r >= 0, "§3.7.9 step 1.2's value-iterator members could not be defined on an interface prototype");
        DCHECKF(r == 1, "§3.7.9 step 1.2's `%s` define was REFUSED rather than failing to allocate — the "
                        "interface prototype was already non-extensible or already carried that name "
                        "non-configurably", NAMES[k]);
    }
    JS_FreeValue(ctx, ap);
    JS_FreeValue(ctx, arr);
    JS_FreeValue(ctx, global);
}
