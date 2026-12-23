/* A DOCUMENT'S PENDING VISUAL UPDATE — the first clause of HTML §8.1.7.3 "Processing model"'s Unnecessary
 * rendering step, which removes a document only when "doc's node navigable would have no visible effect" and
 * its map of animation frame callbacks is empty. A change to what the document renders since its last update is
 * a visible effect the user agent cannot rule out without rendering, which is the belief this records. It is
 * raised for a realm's active document by every write the rendering reads, through the two doors below: DOM §4.2.3's
 * children changed steps (insert, remove and replace data), DOM §4.9's attribute change steps, every cascade input and
 * element state core/css/css_cascade_pass.h names (`:focus`, `:hover`, `:checked` among them), and what an element shows
 * that is no attribute: a control's value and selection, an option's selectedness, a canvas's bitmap, an image request's
 * state, a scroll position, a shadow root, a slot's assigned nodes. Update the rendering's step 22 takes it for each
 * document it updates, and in a dev build asserts that a frame no write raised this for has the ink of the last one.
 *
 * Per-flow state, held as a property of a baseline record exactly as page_reveal.h's `has been revealed` is:
 * one arm of a fork may have mutated its document while its sibling has not. */
#ifndef ENGINE_HOST_BROWSER_CORE_RENDERING_VISUAL_UPDATE_H
#define ENGINE_HOST_BROWSER_CORE_RENDERING_VISUAL_UPDATE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* The agent's declaration — core/platform.c's row: the realm-value slot, the record's key and the children
   changed steps registration. */
void visual_update_init(JSContext *ctx);
/* Each realm's record, built with the realm so it belongs to the pre-boot baseline. */
void visual_update_install_proto(JSContext *ctx);
/* The agent's half, undone — core/platform.c's release column. */
void visual_update_free(JSRuntime *rt);

/* Something `doc` renders was written: raise its pending visual update. Only a realm's active document is
   rendered, so any other document (a DOMParser or createHTMLDocument one) is no-one's, and NULL — the document
   of a style sheet no node owns — is the same answer. */
void visual_update_document_changed(lxb_dom_document_t *doc);

/* The same for what `el` shows that is neither an attribute nor a child of it. An element outside its document shows
   nothing. */
void visual_update_element_changed(lxb_dom_element_t *el);

/* The same for a change of `el`'s box that the kept layout was told of (solver/flow.h's flow_running_effect_written and
   flow_running_box_written). */
void visual_update_element_box_changed(lxb_dom_element_t *el);

/* The same for a write layout reads nothing of: a selection, a bitmap's pixels, a colour. Every other visual
   update is an input of the kept layout too (core/layout/layout_job.h), so the two above drop it. `el`'s reaches what is below it
   in the flat tree; a document's any element, which the next frame then paints. */
void visual_update_document_ink_changed(lxb_dom_document_t *doc);
void visual_update_element_ink_changed(lxb_dom_element_t *el);

/* The same for how the scroll bars of the window over `doc` look, which every frame lays anew: nothing else of it. */
void visual_update_document_bars_changed(lxb_dom_document_t *doc);

/* The scroll position of the window over `doc`, or of a scroll container `el`, was written: what the document renders is what
   its last frame draws, elsewhere. */
void visual_update_document_scrolled(lxb_dom_document_t *doc);
void visual_update_element_scrolled(lxb_dom_element_t *el);

/* What the document's title is made of may have been written: the tab shows it, and no box does. */
void visual_update_document_titled(lxb_dom_document_t *doc);

/* Has this document changed since update the rendering last updated it, its scroll positions included? `docctx` is its own
   realm. */
bool visual_update_pending(JSContext *docctx);
/* Has more than its scroll positions changed, and have those, or more? */
bool visual_update_repaints(JSContext *docctx);
bool visual_update_moves(JSContext *docctx);
/* A frame of this document found nothing to paint: how many have, on the running flow's path. */
uint32_t visual_update_frame_unraised(JSContext *docctx);
/* Update the rendering step 22 has updated this document: the pending update is taken. */
void visual_update_taken(JSContext *docctx);

#endif
