/* HTML §6.10.3 The CloseWatcher interface, one of the three establishers of core/html/close_watcher.c's
   watchers, beside popovers and dialogs:

     [Exposed=Window]
     interface CloseWatcher : EventTarget {
       constructor(optional CloseWatcherOptions options = {});
       undefined requestClose();
       undefined close();
       undefined destroy();
       attribute EventHandler oncancel;
       attribute EventHandler onclose;
     };
     dictionary CloseWatcherOptions { AbortSignal signal; };

   requestClose() and close() run the page's handlers, so they are step machines. The constructor and destroy()
   run none of the page's code and are plain bodies. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_CLOSE_WATCHER_INTERFACE_H
#define ENGINE_HOST_BROWSER_CORE_HTML_CLOSE_WATCHER_INTERFACE_H

#include "quickjs.h"

/* Declared once per agent, by close_watcher_init: the class, the slot's key and the members. The declaration
   puts the per-realm install into core/realm.h's list. */
void close_watcher_interface_declare(JSContext *ctx);
void close_watcher_interface_free(JSRuntime *rt);

#endif
