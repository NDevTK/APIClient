/* CSS Easing Functions Level 2 §2 "Easing functions": the `<easing-function>` grammar, its specified and computed
 * serializations (§2.1.1, §2.2.1, §2.3.1) and its output progress (§2.1.2, §2.2.2, §2.3.2). Blink's
 * TimingFunction under its own name; every `<easing-function>` list (the animation and transition timing
 * longhands) is read through it.
 *
 * Specified values follow Chrome 155 where it differs from §2's serializations (css22-chrome/tr2-chrome155.txt):
 * a linear() function is canonicalized when parsed and every control point is written with its input progress
 * value; a math function in linear() or cubic-bezier() is resolved when parsed, an x value of cubic-bezier()
 * outside [0, 1] refusing the declaration; linear() takes at least two arguments; `step-start` and `step-end`
 * keep their keyword until the computed value. A math function in steps() is kept as written until the computed
 * value, which resolves it on the element, rounds it and clamps it to the position's least step count. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_EASING_FUNCTION_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_EASING_FUNCTION_H

#include <stdbool.h>
#include <stddef.h>

#include "core/css/css_math.h"

typedef enum { CSS_EASING_LINEAR = 1, CSS_EASING_CUBIC_BEZIER, CSS_EASING_STEPS } CssEasingKind;

/* §2.3's `<step-position>`. `start` and `end` behave as `jump-start` and `jump-end` and keep their own spelling. */
typedef enum {
    CSS_STEP_JUMP_START = 1, CSS_STEP_JUMP_END, CSS_STEP_JUMP_NONE, CSS_STEP_JUMP_BOTH, CSS_STEP_START, CSS_STEP_END
} CssStepPosition;

/* §2.1's control point after canonicalization. */
typedef struct {
    double output;
    double input;
} CssLinearPoint;

/* A computed easing function: every number resolved. `points` is OWNED (NULL unless kind is linear() with
   `npoints` >= 2; the `linear` keyword is linear(0, 1) and holds none). */
typedef struct {
    CssEasingKind   kind;
    double          x1, y1, x2, y2;   /* cubic-bezier(): the keyword's own values for ease, ease-in, ... */
    long            steps;
    CssStepPosition position;
    CssLinearPoint *points;
    size_t          npoints;
} CssEasingFunction;

/* `w`/`n` (one component value) as a specified `<easing-function>`, serialized; NULL where it is outside §2's
   grammar. OWNED. */
char *css_easing_function_specified(const char *w, size_t n);
/* The computed value of a specified item this component serialized: the step keywords as steps(), and a math
   function in steps() resolved through `res`, the element's resolver. OWNED. */
char *css_easing_function_computed(const CssMathResolver *res, const char *specified);

/* A computed item this component serialized, parsed into `out`. CHECKs the item is one: a computed value is this
   engine's own. */
void css_easing_function_parse_computed(const char *computed, CssEasingFunction *out);
void css_easing_function_release(CssEasingFunction *f);

/* §2.1.2, §2.2.2 and §2.3.2: the output progress value for `input`, with the before flag. */
double css_easing_function_output(const CssEasingFunction *f, double input, bool before);

#endif
