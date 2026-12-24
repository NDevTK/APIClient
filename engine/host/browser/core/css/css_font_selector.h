/* css-fonts-4 §5.2 "Matching font styles" over a document's `@font-face` rules: the half of the family walk
 * that looks a name up "among fonts defined via @font-face rules", and the load its procedure starts for a
 * matched face ("If the font resource has not been loaded and the range of characters defined by the
 * unicode-range descriptor value includes the character in question, load the font"). Blink's CSSFontSelector.
 *
 * The load is css-fonts-4 §4.8.2 "Font fetching requirements": css-values-4 §4.5.4 "URL Processing Model"'s
 * fetch a style resource with destination "font" and CORS mode "cors", parked on the running flow like every
 * other subresource (engine_pending_resource_url). Layout never waits for it: css-fonts-4 §3.2 "The Font
 * Display Timeline"'s render with a fallback font face is what the installed walk already lays out.
 *
 * A document's fetch state is one record per realm keyed by the absolute URL, so two rules naming one
 * resource, and a flow's later layouts, ask once. Chrome 153 requests a face's URL once however many
 * elements use it. */
/* A loaded resource's file is decoded (core/fonts/font_container.h) by its reply's delivery, and its face joins the
 * element's fallback list at its family's place. The end of a load restyles the document's text, as Chrome's
 * FontFaceSetDocument and CSSFontSelector::FontFaceInvalidated do. */
/* NAMED RESIDUAL. Not covered: css-fonts-4 §3.2's block period, in which Chrome lays text out in the fallback and draws
 * none of it for up to 3 s, and `font-display`. Next diff builds: the display timeline on the
 * flow's clock. Absence shows as: fallback text drawn while a font loads where Chrome draws a gap. */
/* NAMED RESIDUAL, where a face is needed. Not covered: the first available font (a line box's strut, an `ex`
 * length) and a collapsible space start no load, and a shadow root's `@font-face` rules and CSS Font Loading
 * §3's manually added faces are not in the walk. Next diff builds: the first-available-font ask at the
 * metrics reads that need a face, and CSS Font Loading §4.2's font source. Absence shows as no font request
 * for a block whose only use of the family is its line height. */
/* NAMED RESIDUAL. Not covered: CSS Font Loading's script interfaces, `FontFace` and `document.fonts`, which are absent
 * together: loaders take `window.FontFace` as the sign that `document.fonts.load()` answers, and have a way without it
 * (Web Font Loader's FontWatcher). Next diff builds: §2's FontFace with `load()`, `loaded` and `status`, and §3's
 * FontFaceSet, over this walk's loads. Absence shows as: a ReferenceError at a page's unguarded `new FontFace()`. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_FONT_SELECTOR_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_FONT_SELECTOR_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/fonts/font_matching.h"

/* Declared once per agent; the per-realm record is installed through realm.h's one list. */
void css_font_selector_init(JSContext *ctx);
void css_font_selector_install(JSContext *ctx);
void css_font_selector_free(JSRuntime *rt);

/* §5.2's family walk for one element's computed `font-family`, over its document's applying `@font-face`
   rules and the installed families between them. NULL when the list names no `@font-face` family, which is
   the walk that can start no load. Requires an entered layout job whose cascade holds `style`'s document's
   sheet set. Owned by the caller. */
typedef struct CssFontSelectorWalk CssFontSelectorWalk;
CssFontSelectorWalk *css_font_selector_walk_open(lxb_dom_element_t *style);
void css_font_selector_walk_free(CssFontSelectorWalk *w);

/* Adds to `out`, the installed faces of `style`'s computed `font-family`, the loaded faces of its `@font-face` families, each
   at its family's place, and says whether `style`'s font-synthesis longhands let one be emboldened and slanted. Starts no
   load. As css_font_selector_walk_open otherwise. */
void css_font_selector_add_loaded_faces(lxb_dom_element_t *style, FontFallbackList *out);

/* The computed `font-style` `value` as the angle font_matching_resolve takes. */
double css_font_style_slope(const char *value);
/* A computed `font-stretch` in percent. */
double css_font_stretch_percent(const char *value);

/* Both for a canvas's text, whose font is no element's (HTML §4.12.5.1.8 "Text styles"' font style source object): starts
   the loads the code points `cps[0, n)` need in the document of realm `ctx`, and adds to `out`, the installed faces of the
   computed `font-family` `family` at its weight, the loaded faces of its `@font-face` families. The other properties are
   computed values as well. */
void css_font_selector_context_faces(JSContext *ctx, const char *family, const char *weight, const char *style,
                                     const char *width, double size, const uint32_t *cps, size_t n, FontFallbackList *out);

/* §5.2 for one character the element's text is being laid out with: walks the families in order and starts
   the load of the first `@font-face` face whose unicode-range includes `cp`, unless an earlier installed
   family covers it. `cp` is a Unicode scalar value (asserted). Requires a running flow when it loads. */
void css_font_selector_walk_character(CssFontSelectorWalk *w, uint32_t cp);

/* Does the document `root` declare an `@font-face` rule, asked where its author sheets are. */
bool css_font_selector_declared(lxb_dom_node_t *root);

/* Where a walk over an element's own text stands: the Text child read next and the byte it reads there; NULL before the
   first. Zeroed for a new element. */
typedef struct {
    lxb_dom_node_t *text;
    size_t at;
} CssFontTextPlace;

/* Starts the loads the text `el` holds itself needs, its Text children's, its control's and its ::before and ::after's, as a
   frame's layout does in Chrome, so that a document no one paints asks for its fonts too (core/animation/
   style_change_event.h's walk for such a frame is the caller). Nothing for an element that is not
   rendered. Asked under a resting drive on a job where `el`'s style and its ancestors' are answered: false where it must be
   asked again, from `place`.
   Named residual. Not covered: a character `text-transform` makes, and a list marker's text. Next diff builds: the walk over
   the box tree's text sequences. Absence shows as: a face whose unicode-range holds only the capitals of a text written in
   small letters asked for when the text is first laid out and not at the frame. */
bool css_font_selector_load_text(lxb_dom_element_t *el, CssFontTextPlace *place);

/* Whether a font of the format, or needing the technology, of this name can be used: `format()` and `tech()` in a `src`, and
   css-conditional-5 §2's `font-format()` and `font-tech()`. */
bool css_font_selector_format_supported(const char *format);
bool css_font_selector_tech_supported(const char *tech);

#endif
