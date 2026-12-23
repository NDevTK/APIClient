/* css-masking-1 §7.9 "Mask Shorthand: the mask property" and its eight longhands: `<mask-layer># = <mask-reference> ||
 * <position> [ / <bg-size> ]? || <repeat-style> || <geometry-box> || [ <geometry-box> | no-clip ] || <compositing-operator> ||
 * <masking-mode>`. The terms it shares with `background` are core/css/css_fill_layer.h's. Values read as Chrome
 * 159.0.8154.112 writes them.
 *
 * Named residual. Not covered: `mask-border` and its longhands, which `mask` resets, and that Chrome takes the legacy values of
 * -webkit-mask-composite, -webkit-mask-clip and -webkit-mask-origin under those names alone, where each is taken here under both.
 * Next diff builds: the mask-border image, and a grammar by the name declared. Absence shows as: an element masked by its border
 * image alone painted whole; `mask-composite: xor` kept in a rule Chrome drops it from. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_MASK_SHORTHAND_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_MASK_SHORTHAND_H

#include <stdbool.h>

/* The longhands, in the order `mask` writes them. */
#define CSS_MASK_SHORTHAND_N 8
extern const char *const CSS_MASK_SHORTHAND_LONGHANDS[CSS_MASK_SHORTHAND_N];

/* `longhand`'s value in the declaration `mask: value`, OWNED; NULL where the value is not `mask`'s. */
char *css_mask_shorthand_component(const char *value, const char *longhand);

/* The `mask` value that sets the eight longhands to `values`, OWNED; NULL where none does. */
char *css_mask_shorthand_value(const char *const *values);

/* Whether `longhand` is one of the eight, whose grammar css_mask_shorthand_longhand_value owns. */
bool css_mask_shorthand_validates_longhand(const char *longhand);

/* The specified value of `longhand: value`, OWNED; NULL where the grammar refuses it. */
char *css_mask_shorthand_longhand_value(const char *longhand, const char *value);

/* The initial value of `longhand`, borrowed; NULL for a name that is none of the eight. */
const char *css_mask_shorthand_initial(const char *longhand);

#endif
