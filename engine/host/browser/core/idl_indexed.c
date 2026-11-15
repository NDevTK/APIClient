/* WEB IDL'S INDEXED PROPERTY GETTER — what `list[0]`, `nodes[i]` and `attrs[0]` all are — AND THE FOUR OTHER
 * INTERNAL METHODS §3.9 OVERRIDES ALONGSIDE IT.
 *
 * THE READ WAS NEVER THE WHOLE OF IT, AND A HALF-IMPLEMENTED LEGACY PLATFORM OBJECT IS NOT A NARROWER ONE — it
 * is a DIFFERENT object, because §3.9's methods only agree with each other when all of them are there. With
 * just [[GetOwnProperty]], `list[0]` correctly answered a non-writable descriptor (so an in-range assignment
 * was already refused) while `list[99] = "x"` created a REAL OWN PROPERTY that shadowed the getter at 99 for
 * the rest of the object's life, `delete list[0]` answered `true` with the property still there, and
 * `Object.freeze(list)` succeeded on an object `Object.isFrozen` then called unfrozen. Four answers about one
 * object, three of them wrong, none of them wrong in a way a read could reveal. So the file owns the write side
 * too: §3.9.3 [[DefineOwnProperty]], §3.9.4 [[Delete]] and §3.9.5 [[PreventExtensions]] beside §3.9.1
 * [[GetOwnProperty]] and §3.9.6 [[OwnPropertyKeys]] — five of the SIX the spec names, and §3.9.2 [[Set]] is the
 * sixth, which needs no hook of its own because its every arm is one of those: §3.9.1's descriptor decides the
 * in-range write and §3.9.3's define decides the out-of-range one (see the note above the define below).
 *
 * WHY IT IS A MECHANISM AND NOT A PROPERTY SNAPSHOT. Four interfaces in the DOM declare one — DOMTokenList,
 * NodeList, HTMLCollection, NamedNodeMap — and every one of them is a VIEW over state that changes underneath
 * it. Writing `0`, `1`, `2` onto the object as real properties would answer today's question and go stale the
 * moment the class attribute or the child list changed, which is worse than the absence: a page reading
 * `list[0]` after `list.add('x')` would get the old answer with nothing to indicate it was wrong.
 *
 * SO THE LOOKUP IS THE ALGORITHM. Web IDL §3.9 says [[GetOwnProperty]] on such an object first consults the
 * OWN properties, then, for an array-index property name, the supported property indices. quickjs's exotic
 * class hook is that seam exactly — it runs only after the ordinary own-property lookup misses, which is the
 * ordering the spec states and not something this file has to arrange.
 *
 * ONE MECHANISM, FOUR BACKINGS. What differs between the interfaces is only how many indices they support and
 * what is at one, so that is what an interface declares; everything else — the index parse, the descriptor,
 * the key enumeration, `in`, and @@iterator — is written once here. Four copies would be four chances to
 * disagree about what `list[-1]` or `list['01']` means, and the answer to both is "not an index".
 *
 * ITERATION IS THE SPEC'S OWN ANSWER: §3.7.9 Iterable declarations' define the iteration methods, step 1.1
 * gives an interface with an indexed getter %Array.prototype.values% as its @@iterator. Not a lookalike — the actual function, which works because the
 * object is array-like by construction. `for (const c of el.classList)` is ordinary code that had nothing. */
#include <stddef.h>
#include <string.h>
#include <stdlib.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include <stdio.h>
#include "core/idl_indexed.h"
#include "core/idl_named.h"   /* Web IDL §3.9.7 named property visibility algorithm steps 4-5 */
#include "idl_indexed_getters.h"   /* GENERATED — Web IDL §3.7.9 Iterable declarations step 1 */

static JSClassID g_class;
static int       g_ready;

/* WEB IDL §3.9.7 Abstract operations' "array index" TEST IS THE ENGINE'S OWN, and asking it of the ATOM rather
   than of the atom's TEXT is what makes that possible. JS_AtomIsIndex is quickjs's JS_AtomIsArrayIndex: a
   canonical decimal in [0, 2^32−2] — `is_num_string` refuses a leading zero, a sign, a fraction and anything
   that is not the string ToString would produce, and the `val != -1` beside it is §3.9.7's own step 7, "If
   index ≥ 2**32 − 1, then return false."
   A HAND-ROLLED DECIMAL PARSE STOOD HERE AND AGREED ON EVERY ONE OF THOSE, which is the argument for deleting
   it rather than for keeping it: THREE of §3.9's internal methods ask this question now, and a second spelling
   is a second chance for them to disagree about `"01"`. quickjs.h says so at JS_AtomIsIndex's own declaration.
   IT ALSO ANSWERS THE SYMBOL, WHICH THE TEXT PARSE COULD NOT. JS_AtomIsIndex tests the atom's TYPE, so a
   Symbol key is not an index. JS_AtomToCString on a symbol atom returns its DESCRIPTION (__JS_AtomToValue with
   force_string), so the parse it fed was handed `"0"` for `Symbol("0")` and answered TRUE — `list[Symbol("0")]`
   returned element 0 and had a property descriptor, where §3.9.7's own algorithm opens "If P is not a String,
   then return false." The same description reached the NAMED getter below for every other symbol.

   THE OTHER HALF OF THAT SENTENCE, asked where the named getter is. §3.9.3 [[DefineOwnProperty]] step 2 states
   the condition outright — "P is a String" — and §3.9.1's named arm inherits it, because §3.9.7's named
   property visibility algorithm step 1 asks whether P is a SUPPORTED PROPERTY NAME and an interface's supported
   property names are strings; a Symbol therefore fails step 1 before anything else is consulted. quickjs has no
   exported "is this atom a symbol", and JS_AtomToValue answers it by handing back the Symbol itself for a symbol
   atom and a String for a string one — which is what core/storage/storage.c asks the same question with, for
   the same section. */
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

/* THE DECL A CLASS RESOLVED IS A STATIC PER-INTERFACE CONSTANT, and every one of §3.9's algorithms below
   dereferences it. NULL is the one legitimate answer and it means "not an indexed interface"; a decl that is
   present and incomplete is a class that built one wrong, and the ADDRESS the reader needs is the INTERFACE
   rather than the C line — three of these functions are reached from two classes' hooks and from quickjs's own
   internal-method dispatch, so a `__FILE__`/`__LINE__` threaded from the caller would name one of five
   forwarding functions and tell nobody which interface to open. `interface_name` is that address, which is
   what idl_indexed.h means by "for the assertions, and only for them".
   IT IS A MACRO AND NOT A CALL, so the file:line it stamps is the internal method that was performing the
   operation rather than one shared checker — §AN-ASSERT-THAT-NAMES-A-REMEDY's rule, at the scale this file has
   it. Every use is guarded by an earlier `if (!d)`, which is the NULL contract itself and not a second test. */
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
        /* §3.9.7's LegacyPlatformObjectGetOwnProperty step 1.2: a SUPPORTED property index, or nothing —
           JS_UNDEFINED past the end is "not a supported property index" and falls through to `return 0`. */
        v = (i < d->length(ctx, obj)) ? d->item(ctx, obj, i) : JS_UNDEFINED;
    } else if (d->named && atom_is_string(ctx, prop) && !idl_named_hidden_by_prototype(ctx, obj, prop)) {
        /* Step 2. THE STRING TEST IS THE SPEC'S OWN CONDITION, quoted from §3.9.3 [[DefineOwnProperty]] step 2
           where it is written out ("If O supports named properties, O does not implement an interface with the
           [Global] extended attribute, P is a String, and P is not an unforgeable property name of O, then:"):
           a Symbol is never a supported property NAME, and without the test the atom's own DESCRIPTION was
           what the named getter was handed.
           §3.9.7's visibility steps 4-5 are asked before step 1's lookup: no decl's interface has
           [LegacyOverrideBuiltIns] (DOM's HTMLCollection and NamedNodeMap carry none), and the walk answers
           from slots alone, so the order is unobservable and a member's own name costs no lookup. */
        const char *s = JS_AtomToCString(ctx, prop);
        if (!s) return -1;
        v = d->named(ctx, obj, s);
        JS_FreeCString(ctx, s);
    } else {
        return 0;
    }
    if (JS_IsUndefined(v)) return 0;   /* not a supported index or name: the ordinary lookup continues */
    if (!desc) { JS_FreeValue(ctx, v); return 1; }
    /* A VALUE, never an accessor. The engine's C read path asserts against an exotic accessor because a getter
       there would be page code reached from inside a property read; an indexed getter has none by definition.
       [[Writable]] IS §3.9.1'S OWN SENTENCE and it is asked rather than assumed — see has_indexed_setter, which
       is the same answer §3.9.3's define arm below refuses on, so the descriptor a page reads and the define it
       then attempts cannot disagree. */
    desc->flags = (has_indexed_setter(d) ? JS_PROP_WRITABLE : 0) | JS_PROP_ENUMERABLE | JS_PROP_CONFIGURABLE;
    desc->value = v;
    desc->getter = JS_UNDEFINED;
    desc->setter = JS_UNDEFINED;
    return 1;
}

/* WEB IDL §3.9.6 [[OwnPropertyKeys]] — its step 2, which appends §2.5.6.1 Indexed properties' SUPPORTED
   PROPERTY INDICES "in ascending numerical order". That is what Object.keys, spread and for-in see, and the
   ascending order is what makes `Object.keys(list)` read like an array's; quickjs merges these with the
   object's ordinary keys, which is steps 4 and 5.
   STEP 3, THE SUPPORTED PROPERTY NAMES, IS NOT APPENDED: it lists each supported name §3.9.7's visibility
   algorithm shows, and for a live collection enumerating them is a walk that rests. The next diff appends them
   after the indices on the keyed entry's GP_OWNKEYS, filtered by idl_named_hidden_by_prototype. Until then
   `Object.getOwnPropertyNames(el.children)` omits a named property a browser lists, for the two decls that
   carry a named getter and for no other. */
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

/* WEB IDL §3.9.3 [[DefineOwnProperty]] — STEP 1, WHICH IS THE WHOLE OF WHAT A WRITE TO AN INDEX IS HERE.
 *
 * IT REFUSES EVERY ARRAY INDEX, IN RANGE OR NOT, and that is the spec rather than a simplification: Web IDL
 * §3.9.3's step 1 opens "If O supports indexed properties and P is an array index, then:", and asks nothing
 * further about P — never whether it is a SUPPORTED index. (The clause used to stand here as a question in
 * quotation marks, which is not how §3.9.3 words it; the same auditor that found the §3.9.4 gloss below found
 * this one, in the same run, once both citations named their standard.) That
 * is exactly where it differs from §3.9.1, which asks the second question — and the difference is the defect
 * this method exists to close. An in-range write was already refused without any hook, because §3.9.1's
 * descriptor is non-writable and ECMAScript 10.1.9.2 OrdinarySetWithOwnDescriptor step 2.a returns false on a
 * non-writable data descriptor. An out-of-range write reached none of that: no own descriptor, nothing on the
 * prototype chain, so step 2.d.ii's CreateDataProperty ran [[DefineOwnProperty]] on the receiver, which without
 * this hook is the ordinary define. `list[99] = "x"` therefore CREATED a real own property at "99" — and it
 * outlived the reason: a later `list.add(...)` growing the collection past 99 would keep answering `list[99]`
 * with the string somebody had assigned, for ever, because an own property shadows the indexed getter.
 * `Object.defineProperty(list, "0", …)` arrived at the same door and got the same wrong answer.
 *
 * A NON-INDEX KEY IS ORDINARY, and this hook REPLACES the ordinary path rather than preceding it, so the
 * ordinary path is re-entered explicitly with the exotic step suppressed. Forgetting that would not break
 * `list[0]`; it would break every property this engine and every page define on one of these objects. That
 * fall-through is also where §3.9.3's step 2 would go for the two decls that carry a NAMED getter, and it does
 * not go there yet — see the note above idl_indexed_delete_property, which the same absence covers. */
int idl_indexed_define_own_property(JSContext *ctx, JSValueConst obj, JSAtom prop, JSValueConst val,
                                    JSValueConst getter, JSValueConst setter, int flags,
                                    const IdlIndexedDecl *d)
{
    uint32_t i;

    if (d) {
        DCHECK_DECL(d);
        if (JS_AtomIsIndex(ctx, &i, prop)) {
            /* Step 1.1, "If the result of calling IsDataDescriptor(Desc) is false, then return false." A
               §6.2.6 descriptor is a data descriptor when it has [[Value]] or [[Writable]]; an accessor and a
               generic one both fail here. It is written even though step 1.2 refuses everything today, because
               the day has_indexed_setter answers true this is the step that still stands. */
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

/* WEB IDL §3.9.4 [[Delete]] — STEP 1, the array-index arm, whose three sub-steps read "Let index be the result
 * of calling ! ToUint32(P).", "If index is not a supported property index, then return true." and "Return
 * false."
 *
 * SO A SUPPORTED INDEX IS UNDELETABLE AND SAYS SO, which is the half that was missing: with no hook quickjs's
 * delete_property missed the object's own shape, found no exotic deleter, and fell through to its "not found"
 * tail — `true`. `delete list[0]` therefore reported success while the property was still there on the very
 * next read, and `'use strict'; delete list[0]` completed instead of throwing.
 * PAST THE END the answer is `true`, and it was true before by accident. That is not a licence to leave it to
 * the fall-through: it is the same question asked of the same `length`, and a second route to it is what
 * §3.9.1 and §3.9.3 would then be one edit away from disagreeing with.
 *
 * STEP 2, THE NAMED-PROPERTY ARM, IS NOT HERE. Its prototype walk is core/idl_named.c's, which makes
 * `delete coll.item` (the method is on the prototype, so the named property is invisible) a different question
 * from `delete coll.someElementId`; what it lacks is step 1's supported-name lookup, which for a live collection
 * is a walk that rests. The next diff routes [[Delete]] of a String key through the keyed entry as a step. Until
 * then a visible named property on the two decls that have one (an HTMLCollection's and a NamedNodeMap's)
 * answers `delete` with `true` where a browser answers `false`. */
int idl_indexed_delete_property(JSContext *ctx, JSValueConst obj, JSAtom prop, const IdlIndexedDecl *d)
{
    uint32_t i;

    if (!d) return true;
    DCHECK_DECL(d);
    if (JS_AtomIsIndex(ctx, &i, prop))
        return i >= d->length(ctx, obj);
    /* Reached only after quickjs's ordinary own-property scan on this object missed, so "not an index" means
       this object has no own property with that name — which is Web IDL §3.9.4 [[Delete]]'s step 4, `Return
       true.`, its two conditional arms and its own-property arm having all been passed.
       WHAT STOOD HERE WAS A PARAGRAPH IN QUOTATION MARKS THAT §3.9.4 DOES NOT CONTAIN — a plain-English gloss
       of step 4 rendered as if it were the spec's own sentence, beside a correct section number and a correct
       step number. The number and the step being right is exactly what made it unfalsifiable: a wrong number
       sends a reader to the wrong place, where they find out, and a fabricated quotation tells them not to go
       at all. It is also why the citation now NAMES THE STANDARD. citegen resolves a quotation only where the
       citation says which standard it belongs to; a bare `§3.9.4` is routed to the file vote and the quote is
       skipped in silence, which is how this one sat under an auditor that runs over every file in the tree.
       The gloss is not reproduced above, because a retracted quotation next to a live citation is a finding
       the tool cannot tell from a real one, and a checker with a false entry in it is a checker nobody reads.
       §3.9.4's own four steps are listed in the sentence above; read them there. */
    return true;
}

/* WEB IDL §3.9.5 [[PreventExtensions]] — "return false", and its note says why in one sentence: "this keeps
 * legacy platform objects extensible by making [[PreventExtensions]] fail for them."
 *
 * IT IS THE THIRD ANSWER TO ONE QUESTION and that is what makes it belong beside the two above rather than in
 * a later diff. §3.9.3 refuses to define an index and §3.9.4 refuses to delete one, both because the object's
 * property set is the collection's and not the page's; a successful freeze would have said the opposite about
 * the same object — that its property set is now fixed — while the collection went on changing underneath it.
 * `Object.freeze(el.classList)` used to succeed and `Object.isFrozen` then answered false anyway, because
 * §3.9.1's descriptors are configurable and 7.3.16 TestIntegrityLevel reads them: two engine answers about one
 * object that could not both be true. A browser throws at the freeze, which is 7.3.15 SetIntegrityLevel step 2
 * seeing this false and 20.1.2.6 Object.freeze ( obj ) turning it into a TypeError. */
static int idl_indexed_prevent_extensions(JSContext *ctx, JSValueConst obj)
{
    const IdlIndexedDecl *d = decl_of(obj);

    (void)ctx;
    DCHECK(d != NULL, "an object of the indexed-property class has no decl at a prevent-extensions");
    return 0;
}

/* THIS FILE'S OWN CLASS asks the algorithms above about the decl IT stores. A class that keeps its objects'
   state elsewhere — core/css/css_rule.c, whose CSSKeyframesRule is a rule first — resolves the decl its own way
   and calls the same functions, so there is one algorithm and two ways of finding the decl.
   THE DECL IS NEVER ABSENT ON AN OBJECT OF *THIS* CLASS, which is a different statement from the NULL contract
   the shared algorithms carry for their other caller: idl_indexed_new is the only thing that builds one and it
   CHECKs the allocation that holds the decl in the same call, so a NULL here is an object of this class that
   some other route created. Asserted in each hook rather than inside decl_of, because decl_of is also
   idl_indexed_cache's reader and that one legitimately answers for a decl with no cache. */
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

/* THERE IS NO EXOTIC [[HasProperty]], AND THAT IS THE SPEC, NOT AN OMISSION. Web IDL §3.9 overrides exactly
   six internal methods on a legacy platform object — §3.9.1 [[GetOwnProperty]], §3.9.2 [[Set]], §3.9.3
   [[DefineOwnProperty]], §3.9.4 [[Delete]], §3.9.5 [[PreventExtensions]] and §3.9.6 [[OwnPropertyKeys]], which
   §3.9's own opening paragraphs name in exactly that set — and [[HasProperty]] is not among them, so `x in list` is
   OrdinaryHasProperty: this object's own lookup (which IS the indexed getter above, reached through
   [[GetOwnProperty]]) and then THE PROTOTYPE CHAIN.
   A hook here truncates that chain, because quickjs's contract for `has_property` is that the exotic answers
   definitively — it returns the exotic's answer and never walks the prototype. So one existed and
   `'length' in el.children` was FALSE while `el.children.length` answered 1, and `'item' in list`, `'add' in
   classList` and `'getNamedItem' in el.attributes` were false the same way. testharness's assert_array_equals
   opens with `"length" in actual`, so every collection assertion in the corpus failed its precondition and
   reported the collection as "not an array" — a hundred subtests whose real message was that `in` was wrong. */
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
    /* The lookup above is an index parse and a read of the component's own state. There is no accessor in a
       Web IDL indexed property getter by construction, which is what lets the engine's accessor walk run it
       from C instead of routing it onto the trampoline. */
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
        /* The decl is BORROWED, and that is why it is a static per-interface constant: it must outlive every
           object. The CACHE is per object and zeroed, which is what "nothing cached yet" is spelled as. */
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

/* Web IDL §3.7.9 Iterable declarations step 1.2: an interface that has a value iterator (an `iterable<V>`
   declaration) gets `entries`, `keys`, `values` and `forEach`. NodeList and DOMTokenList declare one; HTMLCollection
   and NamedNodeMap do not, and WPT asserts `forEach` absent on an HTMLCollection — so the interface that declares the
   iterable calls this. It runs after the interface's operations, where §3.7.3 runs it, because the order of these
   string-keyed properties is observable. */
void idl_indexed_install_value_iterator(JSContext *ctx, JSValueConst proto)
{
    /* THE SPEC'S ORDER, AND IT IS OBSERVABLE: step 1.2's four substeps run entries, keys, values, forEach, and
       ordinary-object creation order is what `Reflect.ownKeys`, `Object.keys` and `for...in` report. This array
       read `values, keys, entries, forEach`, so the prototype answered a key order no browser answers. */
    static const char *const NAMES[] = { "entries", "keys", "values", "forEach" };
    JSValue global = JS_GetGlobalObject(ctx);
    JSValue arr = JS_GetPropertyStr(ctx, global, "Array");
    JSValue ap = JS_GetPropertyStr(ctx, arr, "prototype");
    unsigned k;

#if APICLIENT_DEV
    {
        /* Step 1.2 is nested in step 1, whose step 1.1 idl_interface_tag has already performed on this
           prototype; an interface reaching here without it has no indexed getter in its IDL. */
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
        /* `CreateDataPropertyOrThrow`, WHICH IS A [[DefineOwnProperty]] AND NOT A [[Set]] — each of the four
           substeps spells it, and the difference is not stylistic. A [[Set]] walks the prototype chain, so a
           parent interface prototype carrying an accessor of one of these names would have its SETTER invoked and
           this prototype would gain nothing, while an inherited non-writable data property would refuse in
           silence. `Object.prototype` names none of the four, which is exactly why a [[Set]] was correct so far
           and why the day it stopped being correct nothing here would have said so. It is also the ATTRIBUTES:
           `CreateDataPropertyOrThrow` is enumerable:TRUE, which `JS_PROP_C_W_E` states and which a [[Set]]
           creating a fresh own property merely happened to agree with. */
        r = JS_DefinePropertyValueStr(ctx, (JSValue)proto, NAMES[k], f, JS_PROP_C_W_E);
        /* The standard writes `Perform ! CreateDataPropertyOrThrow(...)`, and the `!` IS this assertion. Split as
           step 1.1's is split, for step 1.1's reason: a prototype missing `forEach` is a page calling a member
           the standard says it has, on a run whose errors name nothing. */
        CHECK(r >= 0, "§3.7.9 step 1.2's value-iterator members could not be defined on an interface prototype");
        DCHECKF(r == 1, "§3.7.9 step 1.2's `%s` define was REFUSED rather than failing to allocate — the "
                        "interface prototype was already non-extensible or already carried that name "
                        "non-configurably", NAMES[k]);
    }
    JS_FreeValue(ctx, ap);
    JS_FreeValue(ctx, arr);
    JS_FreeValue(ctx, global);
}
