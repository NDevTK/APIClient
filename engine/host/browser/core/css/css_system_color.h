/* The UA colour theme: CSS Color 4 §6.2 "System Colors"' nineteen `<system-color>` keywords, per used colour
 * scheme. §6.2 makes the keywords "respond to the element color scheme" and leaves their values to the UA, and
 * this UA's values are Chrome's: each was measured as the computed `color` of the keyword under `color-scheme:
 * light` and `color-scheme: dark` in Chrome for Testing 155.0.8059.84 (css6-chrome/sys-light-pref.txt). Chrome's
 * light ActiveText (4.0:1 on Canvas) and dark GrayText on ButtonFace fall below the WCAG AA contrast §6.2 says
 * the browser "should" ensure; a page observes the values, so they follow Chrome. The table is one fact about the
 * UA, identical in every realm, so it is a module constant. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SYSTEM_COLOR_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SYSTEM_COLOR_H
#include "core/css/css_color.h"

/* §6.2's keywords, in the order the spec lists them. */
typedef enum {
    CSS_SYSTEM_COLOR_ACCENTCOLOR = 0,
    CSS_SYSTEM_COLOR_ACCENTCOLORTEXT,
    CSS_SYSTEM_COLOR_ACTIVETEXT,
    CSS_SYSTEM_COLOR_BUTTONBORDER,
    CSS_SYSTEM_COLOR_BUTTONFACE,
    CSS_SYSTEM_COLOR_BUTTONTEXT,
    CSS_SYSTEM_COLOR_CANVAS,
    CSS_SYSTEM_COLOR_CANVASTEXT,
    CSS_SYSTEM_COLOR_FIELD,
    CSS_SYSTEM_COLOR_FIELDTEXT,
    CSS_SYSTEM_COLOR_GRAYTEXT,
    CSS_SYSTEM_COLOR_HIGHLIGHT,
    CSS_SYSTEM_COLOR_HIGHLIGHTTEXT,
    CSS_SYSTEM_COLOR_LINKTEXT,
    CSS_SYSTEM_COLOR_MARK,
    CSS_SYSTEM_COLOR_MARKTEXT,
    CSS_SYSTEM_COLOR_SELECTEDITEM,
    CSS_SYSTEM_COLOR_SELECTEDITEMTEXT,
    CSS_SYSTEM_COLOR_VISITEDTEXT,
    CSS_SYSTEM_COLOR__COUNT
} CssSystemColorId;

/* CSS Color 4 §15.5's computed value of `id` in the used colour scheme `scheme`: "the corresponding color in
   its color space", an sRGB colour with no missing component. */
CssColor css_system_color(CssSystemColorId id, CssColorScheme scheme);

/* css-color-adjust-1 §2.4: "On the root element, the element color scheme additionally must affect the surface
   color of the canvas": the Canvas system colour of `root`'s element color scheme, the surface a top-level
   document's canvas has beneath CSS 2.1 §14.2's background (Chrome 155 paints rgb(18, 18, 18) under
   `html { color-scheme: dark }`, css5-chrome/roots.txt). Asked inside a cascade record hold. */
CssColor css_canvas_surface_color(lxb_dom_element_t *root);

#endif
