/* HTML §4.10.6 "The button element"'s command and commandfor attributes, and the part of a button's activation behavior
   that acts on another element. See button_command.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_BUTTON_COMMAND_H
#define ENGINE_HOST_BROWSER_CORE_HTML_BUTTON_COMMAND_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

void button_command_declare(JSContext *ctx);
void button_command_install(JSContext *ctx, JSValueConst button_proto);
void button_command_free(JSRuntime *rt);

/* §6.12.2's get the target popover of `node`, or NULL. */
lxb_dom_node_t *popover_target_of(JSContext *ctx, lxb_dom_node_t *node);

/* Whether a click on `el` runs a command or acts on a popover target. */
bool button_command_activation_has(JSContext *ctx, JSValueConst el);
/* Runs it for a click whose target was `event_target`, as a call the activation behavior parks on: step_call_run's
   contract over `call_phase` and `cb`, which needs BUTTON_COMMAND_CB_SLOTS. `el` and `event_target` are read on the
   first entry only. */
#define BUTTON_COMMAND_CB_SLOTS 3
int button_command_activation_run(JSContext *ctx, JSValueConst el, JSValueConst event_target, uint8_t *call_phase,
                                  JSValue *cb, int cb_cap, JSValue in, JSValue **out_cb, int *out_argc);

#endif
