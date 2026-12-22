/* The computed values a 2D context reads of its canvas element: the font its `font` attribute's relative lengths are
 * against (HTML §4.12.5.1.5 "Text styles") and the direction `inherit` is (§4.12.5.1.12 "Drawing text to the bitmap"). */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_COMPUTED_STYLE_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_COMPUTED_STYLE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/animation/style_change_event.h"
#include "core/css/css_length.h"
#include "core/layout/layout_job.h"

typedef struct {
    CssPx font_size;
    bool  font_size_absolute;   /* Blink's FontDescription::IsAbsoluteSize: the size is from an absolute length */
    bool  rtl;
} CanvasComputedStyle;

/* A member's own step state for the read, all zero before the first activation. */
typedef struct {
    StyleChangeWalk *walk;   /* a cache */
    LayoutJob       *job;    /* owned, declared through layout_job_step_ops */
} CanvasStyleAsk;

/* §4.12.5.1.5's values for a canvas with no computed ones: 10px, left to right.
   Named residual. Not covered: which declaration a connected canvas's font size is from, so a size that is not the
   `medium` keyword's counts as absolute. Next diff builds: the flag beside the computed 'font-size'. Absence shows as:
   `ctx.font = '2em monospace'` on a canvas under `font-size: larger` a sixteenth part too large. */
CanvasComputedStyle canvas_initial_style(void);

void canvas_style_ask_visit(JSContext *ctx, CanvasStyleAsk *ask, JSStepVisit *v);
/* One activation of the read for `canvas`, an element whose style is computed only while it is connected: 0 with `*out`
   answered, or the code the member's step returns at once, to be entered again. The cascade rests and forks inside it. */
int canvas_style_ask_step(JSContext *ctx, JSStepHdr *hdr, CanvasStyleAsk *ask, lxb_dom_element_t *canvas,
                          CanvasComputedStyle *out);

#endif
