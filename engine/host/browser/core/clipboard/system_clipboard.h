/* Clipboard API §4 Model's system clipboard as a page's world reaches it: the text the person's desktop holds, which only the
 * trusted zone reads and writes. See system_clipboard.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_CLIPBOARD_SYSTEM_CLIPBOARD_H
#define ENGINE_HOST_BROWSER_CORE_CLIPBOARD_SYSTEM_CLIPBOARD_H

#include <stdint.h>

#include "quickjs.h"

/* Puts `text`, a string, on the clipboard, where the running world is the person's: a solving world's copy reaches no
   desktop. */
void system_clipboard_write_text(JSContext *ctx, JSValueConst text);
/* Asks for its text from inside a paste, `*req` the machine's own, 0 at the first call: a step code while the zone has not
   answered, or 0 with `*text` a string (owned), empty where the zone gave none. */
int system_clipboard_read_text_run(JSContext *ctx, uint32_t *req, JSValue *text);

#endif
