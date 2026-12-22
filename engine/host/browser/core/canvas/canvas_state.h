/* HTML §4.12.5.1.3 "The canvas state": one drawing state of a 2D context, as an immutable record a JS object holds.
 *
 * A setter copies the record, changes the copy and stores the copy's object on the context, so `save` and an operation
 * recorded for the bitmap (core/canvas/canvas_op.h) keep the state they were given by keeping a reference, and a fork
 * shares every state its two flows have in common. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_STATE_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_STATE_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/css/css_color.h"
#include "core/graphics/composite_operator.h"
#include "core/graphics/filter_effect.h"
#include "core/graphics/raster_stroke.h"

/* §4.12.5.1.10 "Fill and stroke styles": a colour, or the CanvasGradient or CanvasPattern object in place of it. */
typedef struct {
    JSValue  object;   /* undefined for a colour; owned */
    CssColor color;
} CanvasStyle;

/* §4.12.5.1.5 "Text styles"' enumerations, in their IDL order. */
typedef enum { CANVAS_ALIGN_START, CANVAS_ALIGN_END, CANVAS_ALIGN_LEFT, CANVAS_ALIGN_RIGHT,
               CANVAS_ALIGN_CENTER } CanvasTextAlign;
typedef enum { CANVAS_BASELINE_TOP, CANVAS_BASELINE_HANGING, CANVAS_BASELINE_MIDDLE, CANVAS_BASELINE_ALPHABETIC,
               CANVAS_BASELINE_IDEOGRAPHIC, CANVAS_BASELINE_BOTTOM } CanvasTextBaseline;
typedef enum { CANVAS_DIRECTION_LTR, CANVAS_DIRECTION_RTL, CANVAS_DIRECTION_INHERIT } CanvasDirection;
typedef enum { CANVAS_KERNING_AUTO, CANVAS_KERNING_NORMAL, CANVAS_KERNING_NONE } CanvasKerning;
typedef enum { CANVAS_SMOOTHING_LOW, CANVAS_SMOOTHING_MEDIUM, CANVAS_SMOOTHING_HIGH } CanvasSmoothingQuality;

typedef struct {
    CanvasStyle fill, stroke;
    JSValue     clip;                  /* the clipping region (canvas_op.h's clip list), or null for the whole
                                          bitmap; owned */
    JSValue     filter_text, font, letter_spacing, word_spacing, lang;   /* the strings the getters answer; owned */
    JSValue     given;                 /* canvas_state_given's lists, or undefined for a state no unknown was given to; owned */
    CssColor    shadow_color;
    double      m[6];                  /* the current transformation matrix, a to f */
    double      global_alpha;
    double      shadow_x, shadow_y, shadow_blur;
    double      line_width, miter_limit, dash_offset;
    double     *dash;                  /* the dash list, `dash_n` of them, of even length; owned */
    uint32_t    dash_n;
    FilterEffect *effects;             /* what `filter_text` applies, `effects_n` of them; owned */
    uint32_t    effects_n;
    uint8_t     op;                    /* CompositeOperator */
    uint8_t     cap, join;             /* RasterLineCap, RasterLineJoin */
    uint8_t     align, baseline, direction;
    uint8_t     kerning, stretch, caps, rendering;   /* CanvasKerning, and the indices of the context's
                                                        other text enumerations */
    uint8_t     smoothing, smoothing_quality;
} CanvasState;

/* The class, once per agent. */
void canvas_state_init(JSContext *ctx);
void canvas_state_free(void);

/* A state with every member at its initial value. Owned. */
JSValue canvas_state_new(JSContext *ctx);
/* The record of a state object, borrowed from it. */
const CanvasState *canvas_state_of(JSValueConst state);
/* A copy of `state` that nobody else holds yet, and in `*out` its record to change before it is stored. Owned. */
JSValue canvas_state_edit(JSContext *ctx, JSValueConst state, CanvasState **out);

/* The unknowns an attribute (a key of the context's choosing) holds, as core/canvas/canvas_inputs.h's list, owned; and the
   list (taken) it holds from here on, on a record canvas_state_edit answered. */
JSValue canvas_state_given(JSContext *ctx, const CanvasState *s, uint32_t key);
void canvas_state_give(JSContext *ctx, CanvasState *s, uint32_t key, JSValue list);

#endif
