/* roundRect's `optional (unrestricted double or DOMPointInit or sequence<(unrestricted double or DOMPointInit)>) radii = 0`
 * (HTML §4.12.5.1.6 "Building paths") as a cursor a member's step machine drives before its algorithm's first step: the
 * iterator, a dictionary member's getter and a ToNumber are each the page's code, so each parks (Web IDL §3.2.25). */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_RADII_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_RADII_H

#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/canvas/canvas_path.h"
#include "core/idl_iter.h"

typedef struct {
    CanvasRadii radii;       /* the converted value */
    IterCursor  cur;
    JSValue     item, part;  /* the element being converted, and the member value read off it */
    uint8_t     phase, member, listed;
} CanvasRadiiWork;

void canvas_radii_visit(JSContext *ctx, CanvasRadiiWork *w, JSStepVisit *v);

/* Converts `radii` into w->radii; `*in` is the request's answer, consumed. Returns >0 (the caller returns it), 0 once
   converted, or -1 with a throw live.
   Named residual. Not covered: `radii`, an element or a DOMPointInit member that is unknown input takes the number arm on its
   example, and NaN without one. Next diff builds: the union as a declared type of core/idl_args.h, whose arms an unknown
   forks. Absence shows as: `roundRect(0, 0, 9, 9, JSON.parse(hash))` with no path that throws the RangeError. */
int canvas_radii_run(JSContext *ctx, JSStepHdr *hdr, CanvasRadiiWork *w, JSValueConst radii, JSValue *in,
                     JSValue **out_cb, int *out_argc);

#endif
