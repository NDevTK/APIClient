/* HTML §2.3.6 "Legacy colors": the rules for parsing a legacy color value, which `bgcolor`, `bordercolor`, `color`, `text`
   and `link` attributes take. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_LEGACY_COLOR_H
#define ENGINE_HOST_BROWSER_CORE_HTML_LEGACY_COLOR_H
#include <stdbool.h>
#include <stddef.h>

/* Room for `#rrggbb` and its terminator. */
#define HTML_LEGACY_COLOR_MAX 8

/* The colour the `n` bytes of UTF-8 at `s` name, written as `#rrggbb`, or false for the rules' failure. */
bool html_parse_legacy_color(const char *s, size_t n, char out[HTML_LEGACY_COLOR_MAX]);

#endif
