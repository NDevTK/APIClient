/* A DOCUMENT'S LAST PAINTED FRAME — what HTML §8.1.7.3 update the rendering step 22 ("update the rendering or user
 * interface of doc and its node navigable to reflect the current state") last left for a document: the frame
 * core/paint/document_paint.h paints, which is what the document looks like until its next rendering
 * opportunity.
 *
 * It is state and not a cache. A frame is step 22's output at one moment; re-deriving it from later state would
 * paint a different frame. So it is held per realm in a record the realm builds with itself (the pre-boot
 * baseline), and publishing writes that record, which the running flow's COW delta captures: each world reads the
 * frame its own timeline painted, a fork shares its parent's frame object (immutable once published) rather than
 * copying it, and a flow the cold tier resumes replays its recipe through the same step 22 and publishes the same
 * frame again. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_PAINTED_FRAME_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_PAINTED_FRAME_H

#include "core/paint/document_paint.h"
#include "quickjs.h"

/* Declared once per agent (core/platform.c's `painted_frame` row): the frame object's class and the record's
   slot. The per-realm record is built by painted_frame_install on core/realm.h's one list. */
void painted_frame_init(JSContext *ctx);
void painted_frame_install(JSContext *ctx);
void painted_frame_free(JSRuntime *rt);

/* Step 22 painted `f` for the document of `docctx`'s realm: the record now holds it, and owns it. */
void painted_frame_publish(JSContext *docctx, DocumentPaintFrame *f);
/* Step 22 found the document as its last frame has it but for its scroll positions: that frame stands at the `n` of `scroll`
   (document_paint_scroll_ask), under a new serial. */
void painted_frame_scroll(JSContext *docctx, const double (*scroll)[2], size_t n);

/* Step 22 read the document's title (HTML §3.1.7's getter steps), `n` bytes of UTF-8, which the tab of its node navigable shows
   with any frame. */
void painted_frame_titled(JSContext *docctx, const char *title, size_t n);
/* It, a scalar value string of `*n` bytes that may hold U+0000, the caller's to free with JS_FreeCString. */
const char *painted_frame_title(JSContext *docctx, size_t *n);

/* What the document looks like: the last frame published, the scroll positions it is shown at (NULL for the ones it was
   painted at), and the serial of the two together, each borrowed until the next. False where no rendering opportunity of
   this world has painted it. */
typedef struct {
    const DocumentPaintFrame *frame;
    const double            (*scroll)[2];
    uint64_t                  serial;
    double                    window_at;   /* where the window is scrolled down to in it, or where the person's act took it since */
    uint32_t                  wheels;      /* how many of the person's wheels that is after (core/input/person_scroll.h) */
} PaintedFrame;
bool painted_frame_shown(JSContext *docctx, PaintedFrame *out);

/* The frame step 22 last published for `docctx`'s document in the running world, borrowed until the next
   publish, or NULL when no rendering opportunity of this world has painted it. */
const DocumentPaintFrame *painted_frame_last(JSContext *docctx);
/* The object holding the last frame published in `docctx`'s realm (a new reference), or null. */
JSValue painted_frame_object(JSContext *docctx);
/* The frame a published frame object holds. */
const DocumentPaintFrame *painted_frame_of(JSValueConst v);

#endif /* ENGINE_HOST_BROWSER_CORE_PAINT_PAINTED_FRAME_H */
