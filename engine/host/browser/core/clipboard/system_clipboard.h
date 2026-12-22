/* Clipboard API §4 Model's system clipboard as a page's world reaches it: the text the person's desktop holds, which only the
 * trusted zone reads and writes. See system_clipboard.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_CLIPBOARD_SYSTEM_CLIPBOARD_H
#define ENGINE_HOST_BROWSER_CORE_CLIPBOARD_SYSTEM_CLIPBOARD_H

#include <stdint.h>

#include "quickjs.h"

/* The desktop's clipboard, and X11's PRIMARY, the text last selected (core/editing/primary_selection.h). */
typedef enum { SYSTEM_CLIPBOARD_STANDARD = 0, SYSTEM_CLIPBOARD_PRIMARY } SystemClipboard;

/* Puts `text`, a string, on `which`, where the running world is the person's: a solving world's copy reaches no
   desktop. */
void system_clipboard_write_text(JSContext *ctx, SystemClipboard which, JSValueConst text);
/* Asks for the text of `which` from inside a paste, `*req` the machine's own, 0 at the first call: a step code while the zone has not
   answered, or 0 with `*text` a string (owned), empty where the zone gave none. */
int system_clipboard_read_text_run(JSContext *ctx, SystemClipboard which, uint32_t *req, JSValue *text);

#endif
