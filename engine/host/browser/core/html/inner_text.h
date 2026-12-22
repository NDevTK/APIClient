/* HTML §3.2.7 "The innerText and outerText properties", on HTMLElement.prototype.
 *
 * The getters return text as rendered, which is a fact of the box tree and the computed styles and of no used
 * length: which nodes generate boxes, each box's level, and css-text-3 §4.1's white space processing over each
 * inline formatting context. They run the style change event first, as any CSSOM View read does. The setters build
 * the rendered text fragment and place it through DOM §4.2.3's replace and replace all.
 *
 * Where Chrome 159.0.8154.112 and the section differ, the getters follow Chrome (Blink's
 * element_inner_text.cc): an element with `display: contents` is walked as a rendered one, a `select` or an
 * `option` contributes each option's `text` between line breaks whatever the options' display, and an `optgroup`'s
 * and an `option`'s boxes are block-level. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_INNER_TEXT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_INNER_TEXT_H

#include "quickjs.h"

/* The members' declarations, once per agent, and their release. */
void inner_text_declare(JSContext *ctx);
void inner_text_free(void);
/* innerText and outerText on this realm's HTMLElement.prototype. */
void inner_text_install(JSContext *ctx, JSValueConst proto);
/* Trusted Types' partial interface HTMLScriptElement: `innerText` whose setter takes a TrustedScript, on this
   realm's HTMLScriptElement.prototype. */
void inner_text_install_script(JSContext *ctx, JSValueConst proto);

#endif
