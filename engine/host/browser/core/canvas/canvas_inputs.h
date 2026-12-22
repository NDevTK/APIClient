/* The unknowns a canvas's values were made from: a drawing state's attribute, a path, a gradient, a pattern and a bitmap
 * each keep the list of those given to them, and what the page reads back is an unknown derived from the list, whose
 * example is the answer the engine computed.
 *
 * A list is undefined for none, or an Array no holder changes once it is stored, so holders share one.
 * Named residual. Not covered: which pixels an unknown reached. A bitmap's list is of the whole bitmap until it is cleared.
 * Next diff builds: each list entry's device rectangle beside it. Absence shows as: a pixel read far from an attacker's text
 * forking a comparison. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_INPUTS_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_INPUTS_H

#include "quickjs.h"

/* `list` (taken) with `v`, where `v` is unknown and not in it. Owned. */
JSValue canvas_inputs_add(JSContext *ctx, JSValue list, JSValueConst v);
/* `list` (taken) with every member of `more`, a list. Owned. */
JSValue canvas_inputs_join(JSContext *ctx, JSValue list, JSValueConst more);

/* The list `holder`, an object no page reaches, keeps, owned; and `list` (taken) joined to it. */
JSValue canvas_inputs_of(JSContext *ctx, JSValueConst holder);
void canvas_inputs_note(JSContext *ctx, JSValueConst holder, JSValue list);
void canvas_inputs_forget(JSContext *ctx, JSValueConst holder);

/* `example` (taken) as `op` computed it from `list`'s unknowns: itself where there are none. The `len` bytes at `known` are
   what else the answer was computed from, or a function of it, so that two answers over one list are two values. Owned. */
JSValue canvas_inputs_derive(JSContext *ctx, JSValueConst list, const char *op, const void *known, size_t len,
                             JSValue example);

/* The bytes a converted string argument denotes, freed with JS_FreeCString: an unknown's example, or NULL with no
   exception for one that has none, which a member takes as a value its attribute ignores. */
const char *canvas_example_text(JSContext *ctx, JSValueConst v, size_t *len);

#endif
