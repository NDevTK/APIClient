/* Where the places of a display list (core/paint/display_list.h's DisplayPlace) stand once their boxes are scrolled, and
 * what each group of the list holds then: Blink's GeometryMapper over its scroll translations. A list is painted once and
 * drawn at any scroll position from this alone, by the rasterizer and by whoever places layers. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_DISPLAY_LIST_PLACES_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_DISPLAY_LIST_PLACES_H

#include <stdbool.h>

#include "core/paint/display_list.h"

/* Where one place stands on the plane it is in, the window's coordinates where it is in none: its ink is drawn `shift` device
   pixels up and left of its coordinates, `moved` in CSS ones, and lies `page` down and right of them in the layer that scrolls,
   which a dither is aligned to as Chrome's tiles are. */
typedef struct {
    double   moved[2];
    int      shift[2], page[2];
    uint32_t plane;    /* the plane, a place's number, or 0 */
    double   scale;    /* the pixels its ink is drawn at for a CSS one; 0 on a plane whose scale the rasterizer chooses, on which
                          nothing has moved */
} DisplayStand;

/* What a rasterization draws: stretches of the marks of one or more lists, in order. A frame made from the one before it takes
   the marks that stand from that one's lists. */
typedef struct { const DisplayList *dl; uint32_t scroller_from; } DisplayListRef;   /* its scroll container 1 is the window's
                                                                                       scroll positions' `scroller_from` + 1 */
typedef struct { uint32_t list, from, to; } DisplayPiece;
typedef struct {
    const DisplayListRef *list;
    size_t                list_n;
    const DisplayPiece   *piece;
    size_t                piece_n;
} DisplaySequence;
/* All of one list. */
#define DISPLAY_SEQUENCE_ONE(dl) \
    ((DisplaySequence){ &(DisplayListRef){ (dl), 0 }, 1, &(DisplayPiece){ 0, 0, (uint32_t)(dl)->n }, 1 })
size_t display_sequence_marks(const DisplaySequence *seq);
/* The marks in order: zeroed but for `seq`, `next` answers each and NULL after the last, with `list` and `dl` the one it is of and
   `i` its number in the whole. */
typedef struct {
    const DisplaySequence *seq;
    const DisplayList     *dl;
    uint32_t               list, at;
    size_t                 piece, i, taken;
} DisplaySequenceWalk;
const DisplayMark *display_sequence_next(DisplaySequenceWalk *w);

/* The scroll positions of list `ref` of those of the whole, the caller's to free; NULL for NULL. */
double (*display_list_ref_scroll(const DisplayListRef *ref, const double (*scroll)[2]))[2];

/* The map of the plane group mark `m` lays its marks on, NULL for a group of none; and its flat part. */
const PlaneMap *display_list_plane_map(const DisplayList *dl, const DisplayMark *m);
const double *display_list_group_map(const DisplayList *dl, const DisplayMark *m);
/* Whether group mark `m` of `dl` is in one 3D rendering context with `around`, the group of the same list it is in or NULL: its
   image is not drawn onto that one's, and both are drawn onto what is around the context, by depth.
   Named residual. Not covered: a plane under a clip of the plane around it, which `overflow: clip` lays and a 3D rendering context
   keeps; the plane is drawn flat onto that one. Next diff builds: the clip carried through the map. Absence shows as: the faces
   of a cube in a box of `overflow: clip` painted in tree order. */
bool display_list_shares_3d(const DisplayList *dl, const DisplayMark *m, const DisplayMark *around);
/* Whether `m` takes whole pixels to whole pixels at one scale, the answer: a scale by one factor, a mirroring or a quarter turn;
   0 for any other map. */
double display_matrix_even_scale(const double m[9]);

/* Whether the list draws `scroll`, a scroll position in CSS pixels for the window and then for each of its scroll containers
   by number: none of its ink is bound to the positions it was painted at, and each place moves by whole pixels of what its ink is
   drawn onto, at `s` device pixels a CSS one. */
bool display_list_draws_scroll(const DisplayList *dl, double s, const double (*scroll)[2]);
/* Where each place stands at `scroll`, by number, 0 the window; NULL is where the list was painted. At a scale other than the
   one display_list_draws_scroll answered for, each is at the nearest pixel. The caller's to free. */
DisplayStand *display_list_stands(const DisplayList *dl, double s, const double (*scroll)[2]);

/* Whether a list painted at `scroll` lays its marks in the coordinates these stand in there. The coordinates of a plane are where
   its box was as it was painted, so a list with one has to be at the scroll positions it was painted at. */
bool display_list_lays_beside(const DisplayList *dl, const double (*scroll)[2]);

/* How a place moves with the window's vertical scroll alone, by which whoever shows the picture scrolls it before it is painted
   again, as Chromium's compositor does its layers. A box stuck with `rule` is off by sticky_axis_shift's answers for the scroll
   position it was drawn at and the one it is shown at, on top of what the page moves; the thumb of the window's bar by
   scrollbar_thumb_offset's, over what is fixed. */
typedef enum {
    DISPLAY_MOVER_STILL = 0,   /* fixed to the window */
    DISPLAY_MOVER_SCROLLS,     /* with the page */
    DISPLAY_MOVER_STICKS,      /* with the page, but for its rule */
    DISPLAY_MOVER_THUMB,       /* along the window's scroll bar */
    DISPLAY_MOVER_REPAINTS     /* its ink is another at another scroll position */
} DisplayMoverKind;
typedef struct {
    DisplayMoverKind kind;
    uint32_t         by;         /* of STICKS and THUMB, the place that is so moved */
    uint32_t         scroller;   /* the innermost scroll container of the list it is in or shows the scroll of, 0 for none */
    bool             flat;       /* on no plane */
    StickyAxis       rule;       /* of STICKS */
    ScrollbarThumb   thumb;      /* of THUMB */
} DisplayMover;
/* Of each place, by number, 0 the window. The caller's to free. */
DisplayMover *display_list_movers(const DisplayList *dl);
bool display_mover_moves_with(const DisplayMover *a, const DisplayMover *b);

/* What a group's image has to hold: the union of its marks' visual rects (display_mark_visual_rect) where they stand,
   x0, y0, x1, y1 in CSS pixels of the coordinates of its plane, or of its own place where it has none, and the reach of its
   effects; `any` is false where nothing inks, and `unbounded` is set by the canvas, whose area is infinite, and by a plane that
   crosses the viewer's. The outermost group of a 3D rendering context, `context`, has what the context's planes show in `shown`,
   in the coordinates around it, and says the same of that. */
typedef struct {
    double rect[4], shown[4];
    bool   any, unbounded, context, shown_any, shown_unbounded;
} DisplayGroupBounds;
/* The bounds of each group, in the order of the GROUP_BEGIN marks; NULL for a sequence of none. The caller's to free. `stand` is
   display_list_stands's answer for each list. */
DisplayGroupBounds *display_sequence_group_bounds(const DisplaySequence *seq, DisplayStand *const *stand);

#endif
