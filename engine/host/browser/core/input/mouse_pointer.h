/* The mouse pointer over a document, as Pointer Events 4 §15 "Glossary" and §8 "Pointer capture" read it: the elements
   that a press in progress concerns, and whether a button is down. See mouse_pointer.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_POINTER_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_POINTER_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Chrome's id for the mouse, which is an active pointer of every document. */
#define MOUSE_POINTER_ID 1

typedef enum {
    MOUSE_POINTER_PENDING = 0,   /* §8's pending pointer capture target override */
    MOUSE_POINTER_CAPTURE,       /* §8's pointer capture target override */
    MOUSE_POINTER_DOWN,          /* the element pressed, null once it is removed */
    MOUSE_POINTER_OVER,          /* the element the pointer's events go to */
    MOUSE_POINTER_SLOTS
} MousePointerSlot;

/* Declared once per agent; each realm's record belongs to its document. The release is element_free's. */
void mouse_pointer_init(JSContext *ctx);
void mouse_pointer_free(void);

/* The element in `slot` of the document of realm `ctx`, or JS_NULL. Owned. `el` is borrowed. */
JSValue mouse_pointer_get(JSContext *ctx, MousePointerSlot slot);
void mouse_pointer_set(JSContext *ctx, MousePointerSlot slot, JSValueConst el);

/* A press on `el` begins, with no capture; its button goes up; and its last event is over. */
void mouse_pointer_press(JSContext *ctx, JSValueConst el);
void mouse_pointer_release(JSContext *ctx);
void mouse_pointer_end(JSContext *ctx);
/* §15's active buttons state. */
bool mouse_pointer_pressed(JSContext *ctx);

/* `root` was removed from `parent`, in the document of realm `ctx`. */
void mouse_pointer_removed(JSContext *ctx, lxb_dom_node_t *root, lxb_dom_node_t *parent);

#endif
