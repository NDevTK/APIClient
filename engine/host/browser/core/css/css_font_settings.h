/* css-fonts-4 §6.12 "Low-level font feature settings control: the font-feature-settings property" and §8.2 "Low-level font
 * variation settings control: the font-variation-settings property": their grammars, specified values and computed values, a
 * list of tags with a value each. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_FONT_SETTINGS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_FONT_SETTINGS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/css/css_length.h"

/* `normal | <feature-tag-value>#`, a string with an integer, `on`, `off` or nothing, or with `variation`
   `normal | [ <string> <number> ]#`. A string is four characters "in the range of U+20 to U+7E". */
bool css_font_settings_property(const char *name, bool *variation);

/* The specified value of `value`, or NULL outside the grammar. OWNED. */
char *css_font_settings_specified(const char *value, bool variation);

/* The computed value of a specified one: of duplicates the last, by ascending tag, its numbers computed. OWNED. */
char *css_font_settings_computed(JSContext *realm, const CssFontMetrics *font, const char *specified, bool variation);

/* The next setting of a computed value from `*at`, which starts at 0; false at the end and for `normal`. */
bool css_font_settings_next(const char *computed, size_t *at, uint32_t *tag, double *value);

#endif
