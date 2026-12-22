/* SELECTION — Selection API §3 Selection interface, §4.1 Extensions to Document interface and §4.2 Extensions
   to Window interface. See selection.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_SELECTION_H
#define ENGINE_HOST_BROWSER_CORE_DOM_SELECTION_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>
#include "quickjs.h"

void selection_init(JSContext *ctx);
/* §3's INTERFACE PROTOTYPE OBJECT for one realm — declared into core/realm.h's list. */
void selection_install_proto(JSContext *ctx);
/* §3's interface object on the global. */
void selection_install(JSContext *ctx, JSValueConst global);
/* §4.1's `Selection? getSelection()` on Document.prototype, and §4.2's on the Window. Each is installed by the
   component that OWNS the member rather than by the interface's own file, exactly as core/html/focus.c's
   §6.6 members are — the algorithm and the state are here, so the install is here. */
void selection_install_document_members(JSContext *ctx, JSValueConst proto);
void selection_install_window_members(JSContext *ctx, JSValueConst global);

/* §2's UNIQUE SELECTION FOR ONE DOCUMENT — "Every document with a browsing context has a unique selection
   associated with it", built WITH that document so it belongs to the pre-boot BASELINE rather than to whichever
   flow happened to call `getSelection()` first. `doc` is the Document's own wrapper and is BORROWED. Initially
   EMPTY, which is §2's own initial value. OWNED by the caller — the Document record holds it, and it is that
   record's release that gives it back. */
JSValue selection_new(JSContext *ctx, JSValueConst doc);

void selection_free(void);

/* A document's selection as its two boundary points in tree order, whichever of them the person moves. */
typedef struct {
    lxb_dom_node_t *start_node, *end_node;
    uint32_t        start, end;
    bool            backward;
} SelectionPoints;

/* §6 User Interactions: the person made the selection of `doc` be `p`, by a range of its own, or NULL for none. */
void selection_person_set(JSContext *ctx, lxb_dom_node_t *doc, const SelectionPoints *p);
/* The selection of `control`'s document is in the control now, which the document states as a caret before it and fires nothing
   for. */
void selection_enter_control(JSContext *ctx, lxb_dom_node_t *control);
/* `host`, an editing host, gets the focus: the caret goes to the start of its content, as in Blink's
   Element::UpdateSelectionOnFocus, unless the selection is in it.
   Named residual. Not covered: a script that puts the selection in an editing host without the focus, which gives the host the
   focus in Chrome 159.0.8154.112, and content at its start that is not rendered. Next diff builds: the focusing steps after a
   Selection member's. Absence shows as: a page that calls only `getSelection().collapse(node)` leaving the keys at `body`. */
void selection_enter_editing_host(JSContext *ctx, lxb_dom_node_t *host);
/* The selection of `doc`; false where it is empty or outside the document tree. */
bool selection_points(JSContext *ctx, lxb_dom_node_t *doc, SelectionPoints *out);
/* A script moved a boundary point of `range`, a live range, which may be the selection's. */
void selection_range_moved(JSContext *ctx, JSValueConst range);

#endif
