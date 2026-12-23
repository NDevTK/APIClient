/* A scroll the person's input makes: Blink's ScrollManager, whose BubblingScroll and gesture scroll walk the scroll
   chain outwards from a node. See scroll_manager.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_SCROLL_MANAGER_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_SCROLL_MANAGER_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/dom/element_scrolling.h"
#include "core/layout/layout_job.h"

/* The unit of a scroll's distance (Blink's ScrollGranularity): CSS pixels, lines of 40, pages of the box, or the
   box's whole scrolling area. */
typedef enum { SCROLL_BY_PIXEL, SCROLL_BY_LINE, SCROLL_BY_PAGE, SCROLL_BY_DOCUMENT } ScrollGranularity;

/* A scroll in progress, held in its machine's state. Zeroed is one not begun; its nodes are the running flow's, shared
   by address. */
typedef struct {
    LayoutJob              *job;   /* owned, declared by scroll_manager_visit; NULL outside a scroll */
    lxb_dom_node_t         *doc;   /* the document whose boxes are walked */
    lxb_dom_element_t      *at;    /* the innermost element not yet walked; NULL at the viewport */
    double                  dx, dy;
    uint8_t                 granularity;
    bool                    open;  /* `m` is a box being measured */
    bool                    alone; /* the first box is the only one */
    ElementScrollingMeasure m;
} ScrollManagerRun;

/* The state's row of its machine's visitor. */
void scroll_manager_visit(JSContext *ctx, ScrollManagerRun *r, JSStepVisit *v);
/* Begins a scroll of (`dx`, `dy`) `granularity` units, positive rightwards and downwards, from element `from`. */
void scroll_manager_begin(ScrollManagerRun *r, lxb_dom_element_t *from, ScrollGranularity granularity, double dx,
                          double dy);
/* The same of box `box` alone, or with NULL of the viewport of `doc`: a scroll bar's. */
void scroll_manager_begin_box(ScrollManagerRun *r, lxb_dom_element_t *box, lxb_dom_node_t *doc, ScrollGranularity granularity,
                              double dx, double dy);
/* Walks the chain and scrolls its first box that moves: a step code to return while it rests or forks, 0 once done. */
int scroll_manager_run(JSContext *ctx, JSStepHdr *hdr, ScrollManagerRun *r);

#endif
