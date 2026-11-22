/* HTML §7.5.11 "Aborting a document load": abort a Document, and abort a document and its descendants. See
 * document_abort.c. Both run in the running flow and act on its timeline only, since an abort is a fact in the
 * timeline whose task performed it. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_DOCUMENT_ABORT_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_DOCUMENT_ABORT_H

#include <stdint.h>

#include "quickjs.h"

/* Abort a Document for document `doc`, whose realm is `realm`, or NULL for a navigable's unmaterialized initial
   about:blank, in which no code has run. Its callers are §7.5.10's destroy a Document step 2 and the descendant
   form below. */
void document_abort(JSContext *realm, uint32_t doc);

/* Abort a document and its descendants given the active document of navigable `proxy`, a WindowProxy this agent
   holds: a global task per descendant navigable on the navigation and traversal task source, then the document
   itself. Its caller is §7.4.2.2 "Beginning navigation" step 24.3's queued task (core/frame/navigable.c). */
void document_abort_and_descendants(JSContext *ctx, JSValueConst proxy);

#endif /* ENGINE_HOST_BROWSER_CORE_FRAME_DOCUMENT_ABORT_H */
