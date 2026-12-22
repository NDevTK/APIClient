/* HTML §6.12.2 "Popover light dismiss". See popover_light_dismiss.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_POPOVER_LIGHT_DISMISS_H
#define ENGINE_HOST_BROWSER_CORE_HTML_POPOVER_LIGHT_DISMISS_H

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/html/popover.h"

/* Light dismiss open popovers for a person's press at the element `target`, in this realm's document. Runs no page
   code. */
void popover_light_dismiss_press(JSContext *ctx, JSValueConst target);
/* The same for the release at `target`, which hides popovers and so runs their `beforetoggle` listeners: the contract of
   popover_hide_popovers_until_run over `*slot`, NULL before the first entry, whose value 0 is the end. */
int popover_light_dismiss_release_run(JSContext *ctx, PopoverHideUntilRun **slot, JSValueConst target, JSValue in,
                                      JSValue **out_cb, int *out_argc);

#endif
