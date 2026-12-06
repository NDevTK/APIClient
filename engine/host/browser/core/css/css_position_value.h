/* css-values-4 §8.3 "2D Positioning: the <position> type" and css-backgrounds-3 §2.6's `<bg-position>`, which adds
 * a three-component form. Lexbor's production (lxb_css_property_state_position_value) is the one grammar and its
 * §8.3.2 serializer the one spelling; the host asks them through the two registry rows whose `Value:` lines are
 * the production alone, css-transforms-2 §9's `perspective-origin` (`<position>`) and §2.6's
 * `background-position` (`<bg-position>#`), and computes the typed value. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_POSITION_VALUE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_POSITION_VALUE_H
#include <stdbool.h>
#include <stddef.h>

#include <lexbor/css/value.h>

#include "core/css/css_length.h"

/* Is `text` (`len` bytes) one `<bg-position>` where `bg`, else one `<position>`? */
bool css_position_is(const char *text, size_t len, bool bg);

/* `text` as §8.3.2 serializes it (horizontal first, §8.3.2's implied `center` written), or NULL where it is not
   one position of that grammar. OWNED. */
char *css_position_specified(const char *text, size_t len, bool bg);

/* §8.3's computed position of `text`, horizontal then vertical: each a computed `<length-percentage>` offset from
   the top-left corner, a keyword its percentage and a far-edge offset 100% less it (Chrome 155 computes `right
   10px bottom 20%` to `calc(100% - 10px) 80%`). False where `text` is not one position of that grammar or an
   offset does not resolve. */
bool css_position_compute_text(const char *text, size_t len, bool bg, JSContext *realm, const CssFontMetrics *font,
                               CssLength out[2]);

/* The same over a position lexbor typed. */
bool css_position_compute(const lxb_css_value_position_t *p, JSContext *realm, const CssFontMetrics *font,
                          CssLength out[2]);

#endif
