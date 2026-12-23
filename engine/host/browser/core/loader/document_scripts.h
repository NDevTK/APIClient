/* HTML §4.12.1.1 "Processing model"'s script type and schedule steps over a `script` element, and the document's
 * bundle id (the cross-session frontier key's document half), fed one script at a time by the scans that read a
 * document's scripts before its parse (core/html/html_preload_scanner.h, core/loader/xml_bundle_scan.h). */
#ifndef ENGINE_HOST_BROWSER_DOCUMENT_SCRIPTS_H
#define ENGINE_HOST_BROWSER_DOCUMENT_SCRIPTS_H
#include <stdbool.h>
#include <stdint.h>
#include <lexbor/html/html.h>
#include <lexbor/dom/dom.h>
#include "core/loader/script_type.h"

/* HTML §4.12.1.1's TYPE-STRING STEPS: which of the four algorithms this <script>'s content is (script_type.h).
   The `type` attribute is stripped of leading and trailing ASCII whitespace and matched ASCII
   case-insensitively; an absent or empty one is "text/javascript", i.e. a classic script. */
ScriptType script_block_type(lxb_dom_element_t *el);
/* The same steps over a `type` attribute's value (`ty` NULL when the attribute is absent), for a caller that holds
   a token rather than an element (core/html/html_preload_scanner.h). */
ScriptType script_type_of(const lxb_char_t *ty, size_t tyl);
/* HTML §4.12.1.1's LAST STEPS: which of the Document's script queues `el` joins — see ScriptSchedule.
   `force_async` is the element's `force async` boolean and `parser_inserted` is its `parser document` being
   non-null; both are element STATE the DOM cannot be asked for, so the caller states them. A parse product is
   parser-inserted with force async false ("It is set to false by the HTML parser … on script elements they
   insert"). */
/* The attribute the script element `el` states its address in, borrowed: `src`, or an SVG one's `href` or `xlink:href` (SVG 2
   §16.1.6); NULL where it has none. */
const char *script_src_attribute(lxb_dom_element_t *el);
ScriptSchedule script_block_schedule(lxb_dom_element_t *el, ScriptType ty, bool parser_inserted,
                                     bool force_async);
/* The bundle id, FNV-1a fed one `<script>` at a time in tree order: whether it has a `src` attribute, the
   attribute's value, and its §4.12.1.1 type. One hasher for the HTML and XML scans, so the two cannot disagree
   about what a script contributes. */
typedef struct { uint32_t h; int at; } BundleId;
void bundle_id_begin(BundleId *b);
void bundle_id_script(BundleId *b, bool has_src, const lxb_char_t *src, size_t sl, ScriptType ty);
unsigned bundle_id_value(const BundleId *b);

#endif
