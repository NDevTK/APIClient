/* Where a justified line may be expanded (css-text-4 §7.5 "Justification Method: the text-justify property"), one character
 * after another: Blink's JustificationContext (third_party/blink/renderer/platform/text/justification_opportunity.cc), which
 * says what Chrome 159.0.8154.112 expands under `auto`: every space and both sides of a CJK character. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_JUSTIFICATION_OPPORTUNITY_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_JUSTIFICATION_OPPORTUNITY_H

#include <stdbool.h>
#include <stdint.h>

#include "core/css/css_keyword.h"

typedef enum { JUSTIFICATION_NORMAL = 0, JUSTIFICATION_ATOMIC_INLINE, JUSTIFICATION_CURSIVE } JustificationType;

/* What the characters before the next one leave: `after` is whether the last one took an opportunity on its far side, so the
   next takes none on its near one. A line starts with it set, since its edge is not expanded. */
typedef struct {
    JustificationType previous;
    bool after;
} JustificationContext;
#define JUSTIFICATION_LINE_START ((JustificationContext){ JUSTIFICATION_NORMAL, true })

typedef struct { bool before, after; } JustificationOpportunity;

/* The code point an atomic inline stands for. */
#define JUSTIFICATION_ATOMIC 0xFFFCu

/* The opportunities beside `cp` in text whose computed `text-justify` is `method`. */
JustificationOpportunity justification_opportunity(JustificationContext *c, CssKeyword method, uint32_t cp);

#endif
