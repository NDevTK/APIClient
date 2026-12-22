/* The clicks a person's keys make: Enter and Space on a focused button, link, summary, checkbox or radio button, and Enter
   in a form's field. HTML §6.5.1 Click events leaves the keys to the platform; these are Blink's. See
   keyboard_activation.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_KEYBOARD_ACTIVATION_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_KEYBOARD_ACTIVATION_H

#include <stdbool.h>

#include "quickjs.h"

typedef enum { KEYBOARD_ACTIVATION_DOWN, KEYBOARD_ACTIVATION_PRESS, KEYBOARD_ACTIVATION_UP } KeyboardActivationEvent;

/* Whether the default action of the key event `at` of `key`, a UI Events key value, at the focused element `el` is a click
   at `el`. A Space held down makes `el` match `:active`, and its release makes the click only while it does. */
bool keyboard_activation_clicks(JSContext *ctx, JSValueConst el, KeyboardActivationEvent at, const char *key);
/* Whether Space at `el` is its own, so that it scrolls nothing. */
bool keyboard_activation_takes_space(JSContext *ctx, JSValueConst el);
/* Space went down at `el`, which takes it. */
void keyboard_activation_hold(JSContext *ctx, JSValueConst el);
/* The held Space's click is over, or `el` lost the focus: it is no longer active. */
void keyboard_activation_release(JSContext *ctx, JSValueConst el);

/* Whether Enter in `el` submits its form implicitly: an `input` that is neither a button nor one Enter clicks. */
bool keyboard_activation_submits(JSContext *ctx, JSValueConst el);
/* HTML §4.10.22.2 Implicit submission from `control`: its form's default button, owned, for the caller to click; or
   `*submits` set and the form, owned, to submit from itself; or JS_NULL. */
JSValue keyboard_activation_implicit_submission(JSContext *ctx, JSValueConst control, bool *submits);

#endif
