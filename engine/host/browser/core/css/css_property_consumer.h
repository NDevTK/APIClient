/* Who applies each supported CSS property: the component whose reading of the computed value gives a declaration its effect.
 * A property this engine accepts and nothing applies changes no pixel and crosses no unbuilt code, so a page that declares one
 * would be wrong with nothing to say so; here it is a gap a run reports, as a property not accepted at all is
 * (core/css/css_shipped_property.h).
 *
 * Every supported longhand has a row; a shorthand is its longhands, and a flow-relative longhand is applied as the property it is
 * paired with (core/css/css_logical.h). engine/propconsumergate.mjs fails where a row names a consumer whose code does not read
 * the property. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_PROPERTY_CONSUMER_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_PROPERTY_CONSUMER_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "check.h"

typedef enum {
    CSS_CONSUMER_LAYOUT = 1,
    CSS_CONSUMER_PAINT,
    CSS_CONSUMER_HIT_TEST,
    CSS_CONSUMER_INPUT,      /* input, editing and scrolling */
    CSS_CONSUMER_FONT,       /* font selection and shaping */
    CSS_CONSUMER_ANIMATION,
    CSS_CONSUMER_STYLE,      /* the cascade itself, as a container query's container */
    CSS_CONSUMER_PLATFORM,   /* nothing, as in the followed Chrome on this platform (no touch input, no text autosizing) */
    CSS_CONSUMER_NONE_YET    /* the effect is not built */
} CssPropertyConsumer;

/* What a change of a property's computed value reaches, each holding what the one before it does (Blink's StyleDifference). */
typedef enum {
    CSS_REACH_NOTHING = 0,   /* nothing a frame shows */
    CSS_REACH_INK,           /* how boxes are drawn: no layout question (core/layout/layout_question.h) and nothing a layout job
                                records reads it */
    CSS_REACH_PLANE,         /* where the plane of a transformed box lies: layout asks how far the box reaches, and no box moves but by
                                a scroll bar that comes or goes. A box that is given a transform or loses it is painted in another
                                order (core/paint/kept_paint.h) */
    CSS_REACH_LAYOUT         /* where boxes stand, or anything that is not known */
} CssPropertyReach;
/* The reach of the longhand `name`. A name with no row reaches layout: a custom property, whose readers are any. */
CssPropertyReach css_property_reach(const char *name);
/* The same of a value of `el`: a field with any `box-shadow` has no theme, which its size reads (core/layout/layout_theme.h), and
   an element in an SVG one may be drawn in other places than its own. */
CssPropertyReach css_property_effect_reach(const char *name, const lxb_dom_element_t *el);

/* The consumer of the supported longhand `name`; 0 for a name with no row. */
CssPropertyConsumer css_property_consumer(const char *name);

/* Asserts that each of the supported properties `names` has its row, asked once an agent. */
void css_property_consumer_assert(const char *const *names, unsigned count);

/* A declaration `name: value` a page made entered a block. Crosses the gap of a property whose effect is not built, unless the
   value is its initial or a CSS-wide keyword, which ask for no effect. */
void css_property_consumer_declared(const char *name, const char *value);

#if APICLIENT_DEV
/* A test of `name`'s own grammar or cascade, which declares it with no effect built (`on`), and that test's end. */
void css_property_consumer_excuse(const char *name, bool on);
#endif

/* What a feature query answers for the longhand declaration `name: value`, which the grammar admits (css-conditional-3 §6.1
   "Definition of support"). False where it asks for an effect that is not built and a page's fallback for a browser without it
   is nearer to Chrome's page than the declaration with no effect; a page that is told true drops the fallback. */
bool css_property_consumer_supports(const char *name, const char *value);

#endif
