/* HTML §4.12.5.1.12 "Drawing text to the bitmap"'s TextMetrics: what measureText() answers. Its members are the ones
 * Chrome 159.0.8154.112 exposes; the em height and the text cluster members are behind a flag there. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_TEXT_METRICS_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_TEXT_METRICS_H

#include "quickjs.h"
#include "core/canvas/canvas_text.h"

/* Once per agent, and once per realm for the interface's prototype and object. */
void text_metrics_init(JSContext *ctx);
void text_metrics_install_realm(JSContext *ctx);
void text_metrics_free(void);

/* A new TextMetrics, measured from the unknowns of `inputs` (core/canvas/canvas_inputs.h's list, taken). Owned. */
JSValue text_metrics_new(JSContext *ctx, const CanvasTextMetrics *m, JSValue inputs);

#endif
