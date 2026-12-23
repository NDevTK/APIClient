/* Web IDL §3.10 Observable array exotic objects: the value of an attribute of type `ObservableArray<T>`, a Proxy whose
   target is an empty Array and whose traps answer from a backing list. The list is its own Array, which the component that
   owns the attribute reads and the page never reaches. */
#ifndef ENGINE_HOST_BROWSER_CORE_IDL_OBSERVABLE_ARRAY_H
#define ENGINE_HOST_BROWSER_CORE_IDL_OBSERVABLE_ARRAY_H
#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"

/* An attribute of the type: T and the attribute's algorithms, which run no page code. Agent-lifetime. */
typedef struct {
    const char *element;                 /* T's identifier, which the TypeError names */
    bool      (*is)(JSValueConst v);     /* whether `v` implements T */
    /* the set an indexed value algorithm over `owner`, the object the attribute is of: 0, or -1 with an exception live */
    int       (*set)(JSContext *ctx, JSValueConst owner, JSValueConst v, uint32_t index);
    void      (*written)(JSContext *ctx, JSValueConst owner);   /* the list of `owner` is about to be written */
} IdlObservableArrayType;

/* Registers the traps, once for the agent and before the IDL pool is sealed. */
void idl_observable_array_init(JSContext *ctx);
/* Gives the registrations back, at the agent's end. */
void idl_observable_array_free(void);
/* `type`'s id for this agent, which the mint takes. */
int idl_observable_array_declare(const IdlObservableArrayType *type);

/* Creates `owner`'s observable array in `ctx`'s realm over `list`, a new Array the caller also holds. OWNED. */
JSValue idl_observable_array_new(JSContext *ctx, int type, JSValueConst owner, JSValueConst list);
/* The attribute setter's steps (§3.7.6 Attributes) once V is converted: `values`, a sequence<T>, in place of `list`'s. 0, or
   -1 with the set algorithm's exception live and the values before the refused one in the list. */
int idl_observable_array_assign(JSContext *ctx, int type, JSValueConst owner, JSValueConst list, JSValueConst values);
/* A backing list's size, and its truncation to none by the component that owns it. */
uint32_t idl_observable_array_size(JSContext *ctx, JSValueConst list);
void idl_observable_array_clear(JSContext *ctx, int type, JSValueConst owner, JSValueConst list);

#endif
