/* Where a caret stands in the text of a page, as Blink's PositionForPoint and visible_units.h answer it over the boxes: the
 * place nearest to a point, and the character, word and paragraph around a place. A place is a DOM boundary point (DOM §5.2
 * Boundary points). Asked under the caller's resting drive on its entered layout job; false is "not yet".
 * Named residual. Not covered: a place inside a shadow tree that an editing host or a page's selection reaches from outside
 * it, a vertical writing mode, and an atomic inline as a character of its own. Next diff builds: an atomic inline's two
 * places. Absence shows as: a drag that ends on an image selecting to the text beside it. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_PAGE_PLACE_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_PAGE_PLACE_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/dom/selection.h"
#include "core/layout/layout_job.h"
#include "core/layout/line_box.h"

/* `node` NULL is no place. The node is the running flow's, shared by address. */
typedef struct {
    lxb_dom_node_t *node;
    uint32_t        offset;
} PagePlace;

typedef enum { PAGE_UNIT_CHARACTER = 0, PAGE_UNIT_WORD, PAGE_UNIT_PARAGRAPH } PageUnit;
typedef enum {
    PAGE_MOVE_LEFT = 0, PAGE_MOVE_RIGHT, PAGE_MOVE_WORD_LEFT, PAGE_MOVE_WORD_RIGHT, PAGE_MOVE_LINE_START, PAGE_MOVE_LINE_END,
    PAGE_MOVE_UP, PAGE_MOVE_DOWN, PAGE_MOVE_START, PAGE_MOVE_END,
    PAGE_MOVE_SENTENCE_LEFT, PAGE_MOVE_SENTENCE_RIGHT, PAGE_MOVE_SENTENCE_START, PAGE_MOVE_SENTENCE_END,
    PAGE_MOVE_PARAGRAPH_UP, PAGE_MOVE_PARAGRAPH_DOWN, PAGE_MOVE_PARAGRAPH_START, PAGE_MOVE_PARAGRAPH_END,
    PAGE_MOVE_BACKSPACE   /* where the text a Backspace deletes begins */
} PageMove;

/* -1, 0 or 1 as `a` is before, at or after `b` in the tree they share (DOM §5.2's position). */
int page_place_compare(PagePlace a, PagePlace b);
/* The place nearest to client point (`x`, `y`) in the text of the block `hit`, the element there, is in; none where that
   holds no text. `*over` is the Text node with a character at the point, or NULL. */
bool page_place_from_point_ask(lxb_dom_element_t *hit, double x, double y, PagePlace *out, const lxb_dom_node_t **over);
/* The unit around `at` in the paragraph it is in, `*start` and `*end` both `at` for a character. A word or a paragraph at a
   paragraph's end takes the break after it, up to the next paragraph's start. */
bool page_place_unit_ask(PagePlace at, PageUnit unit, PagePlace *start, PagePlace *end);
/* The form Blink gives the place `at` as an end of a selection: its start just before the character after it, its end just after
   the one before it, within its paragraph. */
bool page_place_edge_ask(PagePlace at, bool end, PagePlace *out);
/* Where `move` takes a caret at `at` among the places under `root`, over the paragraphs' ends; `at` itself where there is no
   further one. The four to a start or an end of a line, a sentence or a paragraph stay in it. A move by a line goes to the caret nearest to `*goal`, an x in the space the text is laid out in, which it sets
   where it is NAN. */
bool page_place_move_ask(PagePlace at, PageMove move, lxb_dom_node_t *root, double *goal, PagePlace *out);
/* The first and the last place in the text under `root`. */
bool page_place_ends_ask(lxb_dom_node_t *root, PagePlace *start, PagePlace *end);

/* Whether a person's selection takes the text of `n`, by its `user-select`. Its styles are answered. */
bool page_place_selectable(const lxb_dom_node_t *n);
/* Which of the `n` characters of `v`, an inline formatting context's, the selection `p` holds, into `out`: how many. */
size_t page_place_selected(const SelectionPoints *p, const LineBoxCharacter *v, size_t n, bool *out);
/* Which of them a caret at `at` stands before, `n` after the last; more than `n` where it is beside none. */
size_t page_place_index(const LineBoxCharacter *v, size_t n, PagePlace at);
/* Whether the selection goes on after `c`. */
bool page_place_goes_on(const SelectionPoints *p, const LineBoxCharacter *c);

#endif
