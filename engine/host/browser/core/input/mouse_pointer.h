/* The mouse pointer over a document, as Pointer Events 4 §15 "Glossary" and §8 "Pointer capture" and HTML §4.16.3
   "Pseudo-classes" read it: the elements a press in progress concerns, the elements it is over, and its buttons.
   See mouse_pointer.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_POINTER_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_POINTER_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Chrome's id for the mouse, which is an active pointer of every document. */
#define MOUSE_POINTER_ID 1

typedef enum {
    MOUSE_POINTER_PENDING = 0,   /* §8's pending pointer capture target override */
    MOUSE_POINTER_CAPTURE,       /* §8's pointer capture target override */
    MOUSE_POINTER_DOWN,          /* the element of the newest press, null once it is removed or its click is over */
    MOUSE_POINTER_OVER,          /* the element the pointer's events go to: the last `pointerover`'s */
    MOUSE_POINTER_MOUSE_OVER,    /* the last `mouseover`'s, which follows a step after */
    MOUSE_POINTER_HOVER,         /* the element designated: `:hover` */
    MOUSE_POINTER_ACTIVE,        /* the element being activated: `:active` */
    MOUSE_POINTER_SELECTING,     /* the text control a held press selects in (core/editing/selection_controller.h) */
    MOUSE_POINTER_RESIZING,      /* the box whose corner a held press drags (core/input/element_resize.h) */
    MOUSE_POINTER_SCROLLBAR,     /* the element whose scroll bar is held (core/input/scrollbar_press.h) */
    MOUSE_POINTER_SCROLLBAR_OVER,   /* the element whose scroll bar the pointer is over */
    MOUSE_POINTER_SLOTS
} MousePointerSlot;

typedef enum {
    MOUSE_POINTER_BUTTONS = 0,   /* UI Events §5.3's `buttons`, the buttons held */
    MOUSE_POINTER_PREVENTED,     /* Pointer Events §11's PREVENT MOUSE EVENT flag */
    MOUSE_POINTER_CLICKS,        /* the newest press's click count, 0 once its click is over */
    MOUSE_POINTER_SELECT_UNIT,   /* what that press selects by, selection_controller.c's UNIT_*; 0 for no such press */
    MOUSE_POINTER_SELECT_FROM,   /* the unit it began at, in the control's code units */
    MOUSE_POINTER_SELECT_TO,
    MOUSE_POINTER_RESIZE_X,      /* what that drag adds to the pointer's place for the box's size, in 1/64 px */
    MOUSE_POINTER_RESIZE_Y,
    MOUSE_POINTER_SCROLLBAR_HELD,   /* which bar that is, scrollbar_press.c's SP_*; 0 for none */
    MOUSE_POINTER_SCROLLBAR_FROM,
    MOUSE_POINTER_SCROLLBAR_AT,
    MOUSE_POINTER_SCROLLBAR_OVER_PART,   /* which bar it is over and where, as HELD; 0 for none */
    MOUSE_POINTER_FACTS
} MousePointerFact;

/* Declared once per agent; each realm's record belongs to its document. The release is element_free's. */
void mouse_pointer_init(JSContext *ctx);
void mouse_pointer_free(void);

/* The element in `slot` of the document of realm `ctx`, or JS_NULL. Owned. `el` is borrowed. A write of
   MOUSE_POINTER_HOVER or MOUSE_POINTER_ACTIVE tells the cascade of every element whose pseudo-class it changes. */
JSValue mouse_pointer_get(JSContext *ctx, MousePointerSlot slot);
void mouse_pointer_set(JSContext *ctx, MousePointerSlot slot, JSValueConst el);
/* Whether the element `slot` held, one of the two OVER slots, was removed and an ancestor stands in for it, which was
   told of no `over` event. A write of the slot clears it. */
bool mouse_pointer_stands_in(JSContext *ctx, MousePointerSlot slot);

int32_t mouse_pointer_fact(JSContext *ctx, MousePointerFact fact);
void mouse_pointer_set_fact(JSContext *ctx, MousePointerFact fact, int32_t v);
/* §15's active buttons state. */
bool mouse_pointer_pressed(JSContext *ctx);

/* Whether `node` matches `:hover` (MOUSE_POINTER_HOVER) or `:active` (MOUSE_POINTER_ACTIVE). */
bool mouse_pointer_designates(MousePointerSlot slot, const lxb_dom_node_t *node);

/* `root` was removed from `parent`, in the document of realm `ctx`. */
void mouse_pointer_removed(JSContext *ctx, lxb_dom_node_t *root, lxb_dom_node_t *parent);

#endif
