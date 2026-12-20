/* CSS 2.2 §9.5.1 "Positioning the float: the float property"' placement of one float among the floats of its
 * block formatting context. Every rule that names another box names one "earlier in the source document", so the
 * floats of a context are placed in document order, each against the margin boxes of those before it, and each
 * placement is kept in core/layout/flow_placement.h's record.
 * Coordinates are the context root's content-box frame: x from its left content edge, y from its top content
 * edge, the frame core/layout/block_flow.c's walks record each block container's top content edge in. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_FLOAT_PLACEMENT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_FLOAT_PLACEMENT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/layout/flow_placement.h"
#include "core/layout/layout_question.h"

/* The margin box of float `f` in its context root's content-box frame: the record's, or LAYOUT_Q_FLOAT_PLACE's
   answer. False ("not yet") when that question was deferred; `*out` is then unwritten. Asked only with a placement
   record held (checked): the record holds the walks' frames it reads. */
bool float_placement_ask(lxb_dom_element_t *f, FlowFloatBox *out);
/* LAYOUT_Q_FLOAT_PLACE's body, entry `at` of the job's stack: asks the placement of the float before `q`'s, then
   places it and records it, or, for a float on a line, asks its containing block's walk, whose line box fill
   places it. */
void float_placement_question_run(LayoutQuestion q, size_t at);

/* The placement of float `f`, which sits on a line (`block_flow_float_on_line`), from `top` in the context root's
   frame: the line box fill's choice of the line it starts at (CSS 2.2 §9.5: "if there is a line box, the outer
   top of the floated box is aligned with the top of the current line box"). Recorded like `float_placement_ask`'s,
   which defers to the fill for such a float. */
bool float_placement_place_at(lxb_dom_element_t *f, CssPx top, FlowFloatBox *out);

/* The margin boxes of `v[0..n)`, the first `n` floats of `el`'s block formatting context, into `out`, placed as
   `float_placement_ask` places them but with `frame_top` as `el`'s top content edge and nothing recorded: the
   placement a caller deciding that edge tests before recording it. A float already placed keeps its record. False
   ("not yet") when a measurement was deferred. No float not yet placed may sit on a line (asserted). */
bool float_placement_trial(lxb_dom_element_t *el, CssPx frame_top, lxb_dom_element_t *const *v, size_t n,
                           FlowFloatBox *out);

/* The width of float `f`'s margin box. False ("not yet") when its shrink-to-fit measurement, or one on §10.1's
   chain of its containing blocks' widths, was deferred; once true, that chain's widths read without a drive. */
bool float_placement_margin_width_ask(lxb_dom_element_t *f, CssPx *out);

/* The left content edge of block container `cb` in the content-box frame of its context root `root`. */
CssPx float_placement_content_left(lxb_dom_element_t *cb, lxb_dom_element_t *root);
/* The used lengths the entry above reads, asked: each block container's on the chain from `cb` up to `root`,
   its margins and border edge (`used_value_offset_operands_ask`) and its paddings. False ("not yet") when one was
   deferred. */
bool float_placement_content_left_ask(lxb_dom_element_t *cb, lxb_dom_element_t *root);

/* The band the placed margin boxes `placed[0..n)` leave for a box spanning `[y, y + h)` (the line `y` alone when
   `h` is zero): `*left` and `*right`, given as the edges with no float, are narrowed by each float beside the
   band, and `*next` becomes the nearest bottom among those floats. Whether any float is beside it. */
bool float_placement_band(const FlowFloatBox *placed, size_t n, CssPx y, CssPx h, CssPx *left, CssPx *right,
                          CssPx *next);

#endif
