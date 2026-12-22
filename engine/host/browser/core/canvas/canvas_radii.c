/* roundRect's radii — see canvas_radii.h. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "core/canvas/canvas_radii.h"
#include "core/idl_args.h"
#include "solver/concolic.h"

enum { CR_START, CR_METHOD, CR_PULL, CR_NUMBER, CR_READ, CR_MEMBER, CR_DONE };

/* DOMPointInit's members in the order Web IDL §3.2.17 reads them, all `unrestricted double`. */
static const char *const CR_POINT[4] = { "w", "x", "y", "z" };

void canvas_radii_visit(JSContext *ctx, CanvasRadiiWork *w, JSStepVisit *v)
{
    iter_cursor_visit(ctx, &w->cur, v);
    v->val(ctx, &w->item);
    v->val(ctx, &w->part);
}

/* One more radius converted; the fifth and later ones are counted only, since the member refuses the list. */
static void cr_store(CanvasRadiiWork *w, double x, double y)
{
    if (w->radii.n < 4) {
        w->radii.r[w->radii.n][0] = x;
        w->radii.r[w->radii.n][1] = y;
    }
    w->radii.n++;
    w->phase = w->listed ? CR_PULL : CR_DONE;
}

static double cr_unknown(JSContext *ctx, JSValueConst v)
{
    double d;

    return idl_number_of(ctx, IDL_UNRESTRICTED_DOUBLE, v, &d) ? d : NAN;
}

/* §3.2.25's arm for w->item once it is known to be no sequence: null, undefined and an Object are the dictionary. */
static void cr_item(JSContext *ctx, CanvasRadiiWork *w)
{
    double d;

    if (concolic_is(w->item)) {
        d = cr_unknown(ctx, w->item);
        cr_store(w, d, d);
    } else if (JS_IsNull(w->item) || JS_IsUndefined(w->item)) {
        cr_store(w, 0, 0);
    } else if (JS_IsObject(w->item)) {
        w->member = 0;
        if (w->radii.n < 4) w->radii.r[w->radii.n][0] = w->radii.r[w->radii.n][1] = 0;
        w->phase = CR_READ;
    } else {
        w->phase = CR_NUMBER;
    }
}

/* DOMPointInit's member w->member is `d`: x and y are the radius, and w and z are converted and unused. */
static void cr_member(CanvasRadiiWork *w, double d)
{
    if (w->radii.n < 4 && (w->member == 1 || w->member == 2)) w->radii.r[w->radii.n][w->member - 1] = d;
    w->phase = CR_READ;
    if (++w->member == 4) {
        double *r = w->radii.r[w->radii.n < 4 ? w->radii.n : 0];

        cr_store(w, r[0], r[1]);
    }
}

int canvas_radii_run(JSContext *ctx, JSStepHdr *hdr, CanvasRadiiWork *w, JSValueConst radii, JSValue *in,
                     JSValue **out_cb, int *out_argc)
{
    JSValue v = JS_UNDEFINED, pin;
    JSAtom atom;
    double d = 0;
    int r;

    while (w->phase != CR_DONE) {
        pin = *in;
        *in = JS_UNDEFINED;
        switch (w->phase) {
        case CR_START:
            JS_FreeValue(ctx, pin);
            w->item = w->part = JS_UNDEFINED;
            if (JS_IsUndefined(radii)) {
                cr_store(w, 0, 0);
            } else if (!concolic_is(radii) && JS_IsObject(radii)) {
                w->phase = CR_METHOD;
            } else {
                w->item = JS_DupValue(ctx, radii);
                cr_item(ctx, w);
            }
            break;
        case CR_METHOD:
            r = step_getprop_run(ctx, hdr, radii, JS_WellKnownSymbolAtom(JS_WKS_ITERATOR), pin, &v, out_cb, out_argc);
            if (r) return r;
            r = idl_get_method(ctx, v, "the radii's @@iterator");
            if (r <= 0) JS_FreeValue(ctx, v);
            if (r < 0) return -1;
            if (r > 0) {
                iter_cursor_init_from_method(ctx, &w->cur, v);
                w->listed = 1;
                w->phase = CR_PULL;
            } else {
                w->item = JS_DupValue(ctx, radii);
                cr_item(ctx, w);
            }
            break;
        case CR_PULL:
            r = iter_cursor_run(ctx, hdr, &w->cur, radii, pin, out_cb, out_argc);
            if (r) return r;
            if (w->cur.done) {
                w->phase = CR_DONE;
                break;
            }
            JS_FreeValue(ctx, w->item);
            w->item = JS_DupValue(ctx, w->cur.value);
            cr_item(ctx, w);
            break;
        case CR_NUMBER:
            r = step_todouble_run(ctx, hdr, w->item, pin, &d, out_cb, out_argc);
            if (r) return r;
            cr_store(w, d, d);
            break;
        case CR_READ:
            atom = JS_NewAtom(ctx, CR_POINT[w->member]);
            CHECK(atom != JS_ATOM_NULL, "a DOMPointInit member's name could not be interned");
            r = step_getprop_run(ctx, hdr, w->item, atom, pin, &v, out_cb, out_argc);
            JS_FreeAtom(ctx, atom);
            if (r) return r;
            JS_FreeValue(ctx, w->part);
            w->part = v;
            if (JS_IsUndefined(v)) cr_member(w, 0);
            else if (concolic_is(v)) cr_member(w, cr_unknown(ctx, v));
            else w->phase = CR_MEMBER;
            break;
        case CR_MEMBER:
            r = step_todouble_run(ctx, hdr, w->part, pin, &d, out_cb, out_argc);
            if (r) return r;
            cr_member(w, d);
            break;
        default: DFAIL("roundRect's radii resumed at a phase that does not exist"); return 0;
        }
    }
    return 0;
}
