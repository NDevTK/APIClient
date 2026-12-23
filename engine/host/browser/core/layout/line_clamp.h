/* `-webkit-line-clamp`: how many lines of a block container show before an ellipsis, and how tall that makes it
 * (css-overflow-4 §5.1 "Limiting Visible Lines: the line-clamp shorthand property"'s legacy form). The container is a
 * `-webkit-box` that stacks its children (core/css/css_display.h's `line_clamp`).
 *
 * The lines counted are those of the container and of every in-flow block in its block formatting context, in order; a box
 * with a context of its own is passed over and has no line to count. The last line that shows is a cut only where a line or
 * a block-level box follows it, and what follows stays laid out and painted below. This is Chrome 159.0.8154.112's
 * behaviour, not §5.1's own: the blocks the cut stands in end at it, with their padding and border and no margin, and a
 * float never makes the container taller. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LINE_CLAMP_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LINE_CLAMP_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/block_flow.h"

/* Whether `el`'s own block formatting context counts lines. */
bool line_clamp_is_container(lxb_dom_element_t *el);
/* How many lines such an `el` shows. */
size_t line_clamp_lines(lxb_dom_element_t *el);

/* Whether the last line that shows is a cut in the inline formatting context of `run` in `el`: then `*line` is that line
   box of its fill and `*bottom` the line's bottom edge from the run's first line's top. False ("not yet") when a line was
   deferred. Every block before the run in the same block formatting context has been placed. */
bool line_clamp_run_ask(lxb_dom_element_t *el, BlockFlowRun run, bool *cut, size_t *line, CssPx *bottom);

/* Whether that cut stands inside `child`, a block-level box on `el`'s box list. False ("not yet") as above. */
bool line_clamp_child_ask(lxb_dom_element_t *el, lxb_dom_element_t *child, bool *cut);

#endif
