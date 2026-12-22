/* Pointer Events 4 §4 Extensions to the Element interface, whose third member is here:

     partial interface Element {
       undefined setPointerCapture(long pointerId);
       undefined releasePointerCapture(long pointerId);
       boolean hasPointerCapture(long pointerId);
     };

   The other two are a residual in pointer_capture.c. Pointer Events is not in engine/specindex, so every
   section number names the standard. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_POINTER_CAPTURE_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_POINTER_CAPTURE_H

#include "quickjs.h"

/* Declares hasPointerCapture once per agent. core/dom/element.c's element_init calls it. */
void pointer_capture_init(JSContext *ctx);

/* Installs it on `proto`, a realm's Element.prototype. */
void pointer_capture_install(JSContext *ctx, JSValueConst proto);

/* The release element_free calls. The slot itself is reset with the `element` row; this claims the file for it. */
void pointer_capture_free(void);

#endif
