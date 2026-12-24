/* What a document's last whole paint leaves for the frames after it: CSS 2.1 §E.2's offers in their order, and which marks of the
 * frame each laid. A change that reaches ink alone (core/css/css_property_consumer.h) leaves the boxes and their order, so the
 * next frame lays the marks of the offers it reached and takes every other's from that frame, as Blink's PaintController takes a
 * valid display item client's. So does one that moves a box by its transform and leaves it the root of a stacking
 * context: nothing outside that box stands elsewhere, unless a scroll bar came or went for how far it reaches.
 *
 * It is part of the running flow's kept layout (core/layout/layout_job.h), and is of the elements that layout is of: a write that
 * drops the layout drops it, so no element it names was removed. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_KEPT_PAINT_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_KEPT_PAINT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/dom/element_table.h"
#include "core/paint/paint_order.h"

/* One offer, and the marks it laid: those from `from` up to `to` of the frame's list. */
typedef struct {
    lxb_dom_element_t *el;
    PaintStep          step;
    uint32_t           from, to;
    bool               forms;     /* it is of the box of `el` as the root of a stacking context (kept_paint_add writes it) */
} KeptOffer;

typedef struct {
    uint64_t           serial;    /* the frame's own (document_paint_serial); 0 where no paint is held */
    KeptOffer         *v;
    size_t             n, cap;
    ElementTable       written;   /* the elements whose ink, or that of something below them, was written since */
    uint64_t           writes;    /* the flow's count of ink writes (flow_running_ink_writes) `written` holds up to */
    uint64_t           bars;      /* the flow's count of the scroll bars that came or went (flow_running_bar_moves) at the paint's end */
    bool               all;       /* the ink of any element may have been */
    /* From kept_paint_index: the elements of `written` and all above them, and the last parent asked of. */
    ElementTable       above;
    lxb_dom_element_t *parent;
    bool               parent_stands;
} KeptPaint;

void kept_paint_release(KeptPaint *k);
void kept_paint_add(KeptPaint *k, const KeptOffer *offer);
/* The ink of `el` and of what is below it in the flat tree was written, or of anything where it is NULL: the flow's write number
   `writes`. */
void kept_paint_written(KeptPaint *k, lxb_dom_element_t *el, uint64_t writes);
/* Whether the next frame may take marks of it after the flow's `writes` ink writes: it saw each, none was of everything, and they
   leave the order as it is, none of the elements having become the root of a stacking context or a group of its own, or
   stopped being one. Reads their styles. */
bool kept_paint_order_stands(const KeptPaint *k, uint64_t writes);
/* Whether an offer of `el` lays what it laid: neither it, nor anything above or below it in the flat tree, was written. A box's
   lines hold the text of the inline boxes on them, and a table's borders its cells'. Asked after kept_paint_index, which is made
   again after a write. */
bool kept_paint_stands(KeptPaint *k, lxb_dom_element_t *el);
void kept_paint_index(KeptPaint *k);
/* Whether an element written is in a box on a plane of its own: that box is laid again, with marks in it that stand. */
bool kept_paint_written_on_plane(const KeptPaint *k);
/* Whether one of them is an SVG element, which a `use` elsewhere may draw. */
bool kept_paint_written_in_svg(const KeptPaint *k);

#endif
