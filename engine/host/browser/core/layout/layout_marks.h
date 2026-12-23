/* Which boxes the writes a layout job was kept over reached: Blink's NeedsLayout and ChildNeedsLayout, held as the number of the
 * last write each reached and not as bits a layout clears, because a job answers questions one by one and no pass over the tree
 * says when a box is clean again. An answer computed or checked at write `n` stands where nothing it was computed from was marked
 * past `n` (core/layout/layout_cost.h).
 *
 * A write marks the element it reaches, with all that is below it, and each element above it. Whether an element is below a marked
 * one is found when it is asked about, up its ancestors to the first one found since the last write, so a write costs its depth
 * and a question costs one step.
 *
 * Names are elements of the flat tree (core/dom/flat_tree.h); a pseudo-element's or an anonymous box's is the element it belongs to
 * (core/dom/pseudo_element.h). */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_MARKS_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_MARKS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

/* An element's name in one job, 0 for none. */
typedef uint32_t LayoutMarkOf;

/* A layout job's marks, owned by it. A zeroed one is empty. */
struct LmMark;
typedef struct {
    struct LmMark *mark;
    uint32_t       n, cap;
    uint32_t      *tab;        /* `mark` by element, a power of two long */
    uint32_t       tab_cap;
    LayoutMarkOf  *walk;       /* the ancestors still to be told */
    uint32_t       walk_cap;
    uint32_t       writes;     /* the number of the last write, 0 before the first */
    bool           asked;      /* a mark was asked for since */
} LayoutMarks;
void layout_marks_release(LayoutMarks *m);

bool layout_marks_name(const LayoutMarks *m, const lxb_dom_element_t *el);

/* `el` and what is below it are laid out otherwise than they were: its style was written, or it is new in the tree. */
void layout_marks_write(LayoutMarks *m, lxb_dom_element_t *el);

/* The held job's (core/layout/layout_job.h). */
LayoutMarkOf layout_mark_of(const lxb_dom_element_t *el);
/* The last write that reached `x`, something below it or something above it. */
uint32_t layout_mark_written(LayoutMarkOf x);
/* Whether `y` is `x` or below it, in steps logarithmic in how deep it is. */
bool layout_mark_holds(LayoutMarkOf x, LayoutMarkOf y);
/* The number of the last write. */
uint32_t layout_marks_now(void);

#endif
