/* What the person's pointer looks like over a page: css-ui-4 §5.1.1 "Styling the Cursor: the cursor property" of the box
   there, `auto` by what is there. Blink's EventHandler::SelectCursor. See pointer_cursor.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_POINTER_CURSOR_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_POINTER_CURSOR_H

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/image/image_decoding_store.h"
#include "core/layout/layout_job.h"

/* A cursor being chosen, a part of its machine's state. */
typedef struct {
    LayoutJob    *job;       /* owned; NULL outside the choice */
    JSValue       keyword;   /* the predefined cursor chosen, a string (owned), JS_UNDEFINED before */
    JSValue       image;     /* the address of the image chosen instead (owned), JS_UNDEFINED for none */
    int           x, y;      /* its hot spot, in its CSS pixels */
    double        dppx;      /* its image pixels a CSS pixel */
    int           bar;       /* the scroll bar it is on (core/input/scrollbar_press.h) */
    JSValue       bitmap;    /* its image data (owned), JS_UNDEFINED for none */
    ImageDecodingHint *hint; /* where its decode is, a re-derivable cache */
} PointerCursorRun;

void pointer_cursor_init(PointerCursorRun *r);
void pointer_cursor_visit(JSContext *ctx, PointerCursorRun *r, JSStepVisit *v);

/* Tells the zone what the pointer at client point (`x`, `y`), over the element `target` of the active document of `ctx`'s
   realm, looks like, where that is another cursor than the document's last: the notice `cursor {"document","cursor","image"}`, the
   document by its path from the seed, `image`
   null or `{"width","height","x","y","rgba"}`, a cursor image in device pixels as base64 of non-premultiplied RGBA with its hot
   spot. `selecting` is a drag that selects text. A step code to return while it rests, then 0. Only for the world the
   person sees. */
int pointer_cursor_run(JSContext *ctx, JSStepHdr *hdr, PointerCursorRun *r, JSValueConst target, double x, double y,
                       bool selecting);

#endif
