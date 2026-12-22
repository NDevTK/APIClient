/* What a person's press of the second button opens over a page: the browser's own menu, which the trusted zone draws. The page
 * states where it is and what its entries can do there (Blink's ContextMenuController). */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_CONTEXT_MENU_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_CONTEXT_MENU_H

#include "quickjs.h"

/* Tells the zone of a `contextmenu` at `target` that was not canceled, in the world the person sees: the notice
   `contextmenu {"x","y","link","editable","canCut","canCopy","canPaste","canUndo","canRedo","canSelectAll"}`, (`x`, `y`) in the
   client's CSS pixels, `link` the address of the hyperlink there or null. */
void context_menu_open(JSContext *ctx, JSValueConst target, double x, double y);

#endif
