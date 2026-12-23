/* css-syntax-3 §5.5.8 "Consume a component value" over a value's text: the one place that says where a component of a
 * list ends. A token ends where §4.3 "Tokenizer Algorithms" ends it, with or without white space after it: a function
 * and a block at their closer, a string at its quote, a `<url-token>` at its parenthesis, a percentage at its `%`, a
 * `<hash-token>` starts its own component (`solid#ccc`), and a comma and a solidus each stand alone. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_COMPONENT_VALUE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_COMPONENT_VALUE_H

#include <stdbool.h>
#include <stddef.h>

/* The first component at or after `p`: past white space and comments, `end` where nothing is left. */
const char *css_component_value_start(const char *p, const char *end);
/* One past the component that starts at `p`, which css_component_value_start answered and is before `end`. A function,
   a block or a string that `end` cuts off ends there, as §5.5.8 closes it at the end of the input. */
const char *css_component_value_end(const char *p, const char *end);

/* The components of the `n` bytes at `v` as spans into it. -1 where there are more than `max`, a grammar's own
   multiplier: the value is outside the grammar and is never cut short. */
int css_component_values(const char *v, size_t n, const char **w, size_t *wl, int max);

/* css-values-4 §2.3 "Component Value Multipliers"' `#`: the next item of the comma-separated list `text` from
   `*pos`, untrimmed, as a span in `*out`. A comma inside a function or a `<string>` does not separate, and a trailing comma
   leaves a last empty item. */
bool css_comma_list_next(const char *text, size_t len, size_t *pos, const char **out, size_t *out_len);

#endif
