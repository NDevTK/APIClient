/* css-color-adjust-1 §2 "Preferred Color Schemes": the used colour scheme of an element, which CSS Color 4
 * §6.2's system colours and css-color-5 §7's light-dark() resolve by. Blink's used color scheme under this
 * engine's name. See css_color_scheme.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_SCHEME_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_SCHEME_H

#include <lexbor/dom/dom.h>

/* A colour scheme this UA supports; light is its default colour scheme. */
typedef enum {
    CSS_COLOR_SCHEME_LIGHT = 0,
    CSS_COLOR_SCHEME_DARK
} CssColorScheme;

/* §2.2's element color scheme of `el`: §2.3's used color scheme of its computed `color-scheme`, or §2.1's page
   color scheme where that is `normal`. The preference is the prefers-color-scheme media feature as the running
   flow answers it (core/css/media_query.h), so the scheme forks with that one environment fact. Asked inside a
   cascade record hold. */
CssColorScheme css_element_color_scheme(lxb_dom_element_t *el);

#endif
