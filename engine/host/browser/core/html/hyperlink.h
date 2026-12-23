/* The URL members of `<a>` and `<area>` (HTML §4.6.3, §4.6.4), what a click on one does (§4.6.2, §4.6.5), and
   the `rel` questions a form asks too. See hyperlink.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HYPERLINK_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HYPERLINK_H

#include <stdbool.h>
#include <stddef.h>

#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"

/* Declared once per agent; the members are installed on the prototypes of HTMLAnchorElement and HTMLAreaElement
   in each realm. */
void hyperlink_declare(JSContext *ctx);
void hyperlink_install(JSContext *ctx, JSValueConst proto);
/* HTMLAnchorElement's own `text` (HTML §4.5.1 The a element), which HTMLAreaElement has not. */
void hyperlink_install_text(JSContext *ctx, JSValueConst anchor_proto);
/* Agent teardown, from html_element.c. */
void hyperlink_free(void);
/* Whether `el` has §4.6.2's activation behavior (an `a` or `area` with an `href`), and the behavior, under the
   contract of event_target.h's EventActivationRun without `pre_state`, since a link has no legacy-pre-activation
   behavior. activation_behavior.c calls both. */
bool hyperlink_has_activation(JSContext *ctx, JSValueConst el);
/* The attribute a link `n` states its address in: `href`, or an SVG `a`'s `xlink:href` (SVG 2 §16.1.6). Borrowed. */
const char *hyperlink_href_name(const lxb_dom_node_t *n);
int hyperlink_run_activation(JSContext *ctx, JSStepHdr *h, JSValueConst el, JSValueConst ev, uint8_t *phase,
                             uint8_t *ua_phase, uint8_t *call_phase, JSValue *cb, int cb_cap, JSValue in,
                             uint32_t *proposed, JSValue **out_cb, int *out_argc);

/* Whether `token`, in ASCII lowercase, is a supported token of `rel` on `a`, `area` and `form` (HTML §4.6.2,
   §4.10.3): the three keywords that get an element's noopener reads. */
bool hyperlink_rel_supported(const char *token, size_t len);

/* Whether `keyword` (ASCII lowercase) is among the element's link types, HTML §4.6.8 "Link types". An element
   with no `rel` has none. */
bool hyperlink_link_types_include(JSContext *ctx, JSValueConst element, const char *keyword);

/* §4.6.5's get an element's noopener, for an `a`, `area` or `form`. `target` is get an element's target's answer:
   borrowed, and not NUL-terminated. The standard's `url` argument is missing; the residual is at the definition. */
bool hyperlink_element_noopener(JSContext *ctx, JSValueConst element, const char *target, size_t target_len);

#endif
