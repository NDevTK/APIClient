/* Web IDL §3.9 Legacy platform objects for an interface with an indexed property getter. See idl_indexed.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_IDL_INDEXED_H
#define ENGINE_HOST_BROWSER_CORE_IDL_INDEXED_H
#include <stdbool.h>
#include <stdint.h>
#include "quickjs.h"

/* What an interface with an indexed property getter answers: how many indices it supports, and what is at one.
   `named` is its named property getter, or NULL where the IDL declares none. They read the component's own
   state and run none of the page's code, so they are C. An interface whose answer is a walk of the page's size
   declares `own_step` too, and its C functions then answer only what needs no walk. */
typedef struct {
    const char *interface_name;                                  /* for the assertions and the flow graph's name
                                                                    of the decl */
    uint32_t (*length)(JSContext *ctx, JSValueConst self);
    JSValue  (*item)(JSContext *ctx, JSValueConst self, uint32_t i);   /* owned; JS_UNDEFINED past the end */
    JSValue  (*named)(JSContext *ctx, JSValueConst self, const char *name);   /* owned; JS_UNDEFINED for none */
    /* The supported property names of an interface whose `named` answers in place, an Array of its own, owned; NULL
       for one whose names are a walk, and for one with no `named`. */
    JSValue  (*names)(JSContext *ctx, JSValueConst self);
    /* Bytes of index cache kept with each object, zeroed and freed with it, so that a loop over a live
       collection does not walk its members again for each index. It holds no JSValue and no atom, since nothing
       traces it. 0 is no cache. */
    size_t   cache_size;
    /* The keyed read of `prop` as a step machine, for an interface whose answer is a walk charged as work: the
       function JSClassExoticMethods.get_own_property_step hands the keyed entry, f(obj, key, receiver, op), or
       JS_UNDEFINED where `length`, `item` and `named` answer `prop` in place. Owned. NULL when every answer is
       in place. Its descriptor is Web IDL §3.9.7's indexed one with no indexed property setter. */
    JSValue (*own_step)(JSContext *ctx, JSValueConst self, JSAtom prop);
    /* Web IDL §3.9.6 [[OwnPropertyKeys]]'s supported property indices as a step machine, for the same interface:
       the function JSClassExoticMethods.get_own_property_names_step hands the keyed entry, f(obj, undefined,
       undefined, 4) answering an Array of the index strings in ascending order, or JS_UNDEFINED where `length`
       answers in place. Owned. NULL exactly when `own_step` is. */
    JSValue (*own_names_step)(JSContext *ctx, JSValueConst self);
    /* The interface's indexed property setter (Web IDL §3.9.7's invoke an indexed property setter) as the function
       JSClassExoticMethods.set_property_step hands the keyed entry, f(undefined, key, value, receiver). Owned.
       NULL when the IDL declares none. */
    JSValue (*set_step)(JSContext *ctx);
    /* The interface the getter is inherited from, for one whose own definition declares none; else NULL. */
    const char *getter_interface;
    /* A named property is enumerable: the interface is declared without [LegacyUnenumerableNamedProperties]. False
       for HTMLCollection and NamedNodeMap, and true for HTMLOptionsCollection, as in Chrome 159. */
    bool named_enumerable;
} IdlIndexedDecl;

/* This object's cache, or NULL where the interface declares none. All zero means that nothing is cached: the
   tree version a cache is keyed on starts at 1. */
void *idl_indexed_cache(JSValueConst obj);

void idl_indexed_init(JSContext *ctx);
void idl_indexed_free(JSRuntime *rt);

/* Declares `decl` as one an object can be built with, which names it to a flow graph: each component calls it
   for each of its decls at its init, before it builds an object with one (asserted there). Idempotent. */
void idl_indexed_declare(const IdlIndexedDecl *decl);

/* A new object with `proto` that answers index lookups through `decl`. The decl is BORROWED and must outlive
   the runtime, which is what makes it a static per-interface constant rather than per-instance state. */
JSValue idl_indexed_new(JSContext *ctx, JSValueConst proto, const IdlIndexedDecl *decl);

/* Whether `v` is an object idl_indexed_new built with `decl`: the implementation test of an interface whose every
   object is one (Web IDL §3.7 Interfaces' implementation-check), stated with no context so idl_this_iface can
   name it. Side-effect-free. */
bool idl_indexed_is(JSValueConst v, const IdlIndexedDecl *decl);

/* Web IDL §3.9.1's [[GetOwnProperty]] and §3.9.6's [[OwnPropertyKeys]] for the exotic hooks of a class of its
   own, whose object is more than its indexed getter: a CSSKeyframesRule is also a CSSRule, with that class's
   record.

   `decl` is what the calling class resolved for this object. NULL says that the object is not an indexed
   interface, and the answer is then no property and no keys. The return values are quickjs's exotic contract:
   1, 0 or -1 from the first, 0 or -1 from the second. */
int idl_indexed_own_property(JSContext *ctx, JSPropertyDescriptor *desc, JSValueConst obj, JSAtom prop,
                             const IdlIndexedDecl *decl);
int idl_indexed_own_property_names(JSContext *ctx, JSPropertyEnum **ptab, uint32_t *plen, JSValueConst obj,
                                   const IdlIndexedDecl *decl);

/* Web IDL §3.9.3 [[DefineOwnProperty]] and §3.9.4 [[Delete]] for the same classes, with the same `decl`. A
   class that installs the pair above installs these: without the define, a write past the end creates an own
   property that hides the getter at that index. The arguments and the results are quickjs's define_own_property
   and delete_property contracts; a refusal is false, or a TypeError where the flags ask for one. */
int idl_indexed_define_own_property(JSContext *ctx, JSValueConst obj, JSAtom prop, JSValueConst val,
                                    JSValueConst getter, JSValueConst setter, int flags,
                                    const IdlIndexedDecl *decl);
int idl_indexed_delete_property(JSContext *ctx, JSValueConst obj, JSAtom prop, const IdlIndexedDecl *decl);

/* Web IDL §3.7.9 Iterable declarations step 1.1 for the interface `iface`: %Array.prototype.values%, the
   realm's intrinsic, as @@iterator of its prototype. Does nothing where browser/idl_indexed_getters.h,
   generated from the IDL, names no indexed property getter for it. idl_interface_tag alone calls it, for every
   interface prototype object. */
void idl_indexed_define_iterator(JSContext *ctx, JSValueConst proto, const char *iface);

/* Web IDL §3.7.9 Iterable declarations step 1.2, nested in step 1: an interface that also declares `iterable<V>` (a
   value iterator) gets `entries`, `keys`, `values` and `forEach`. NodeList and DOMTokenList declare one;
   HTMLCollection and NamedNodeMap do not. It is the interface's own call, after its operations, because these
   string-keyed members' creation order is observable; it asserts that step 1.1 already ran on `proto`. */
void idl_indexed_install_value_iterator(JSContext *ctx, JSValueConst proto);

#endif
