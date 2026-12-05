/* CSSOM VIEW §4.3's Screen interface — Blink core/frame. See screen.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_SCREEN_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_SCREEN_H
#include <stdbool.h>

#include "quickjs.h"

/* Declared ONCE PER AGENT: the brand class, the two per-realm slots, and the per-realm install this REGISTERS,
   so no host has an install line to remember. §3.7 gives every realm its own Screen.prototype, its own `Screen`
   interface object and its own Screen — a host that does not want the interface declines it by not calling
   this, which is how every other per-realm component is declined. */
void screen_init(JSContext *ctx);
void screen_free(void);

/* The members' values are the display's (core/frame/display.h), the one owner of the device's geometry and
   depth, which Media Queries' device features and CSS 2.1's default replaced size read too. */

#endif
