/* Whether an element is replaced and what its natural dimensions are: HTML §15.4 "Replaced elements" and
 * css-images-3 §4.1 "Object-Sizing Terminology", the two facts CSS 2.1 §10.3.2 "Inline, replaced elements"
 * needs from outside CSS. CSS 2.1 §3.1 leaves which elements are replaced to the user agent; HTML §15.4 names
 * the elements that can be, and §15.4.1 "Embedded content" and §15.4.2 "Images" decide which one is now, from
 * state that changes as replies land (an `img` request's state and `alt`). It is one component because
 * core/css/css_property_applies.c and core/layout/used_value.c both ask. css-display's Appendix B list is a
 * different, wider question (it holds `select`, `textarea`, and every `img`) and must not stand in for this.
 *
 * Each natural dimension "may or may not exist", and §10.3.2's arms branch on which exist, so each carries a
 * presence flag: a natural width of 0 (§15.4.2's `img` that represents nothing) is a real answer. "A
 * degenerate natural aspect ratio (at least one part being zero or infinity)" is treated as no ratio.
 */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_REPLACED_ELEMENT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_REPLACED_ELEMENT_H

/* The dispatch is total: every element §15.4 lists leaves with a derived answer, in release as in dev. An
   `iframe` has "no natural dimensions at all" (so §10.3.2 gives 300 x 150, which core/frame/viewport.c uses);
   an `img` is read from core/html/html_image.h's request state; an `embed` represents nothing (every arm of
   §4.8.6's type steps needs a plugin); a `video` lacks a natural width and height; a `canvas` uses its
   attributes with defaults 300 and 150; an `object` represents its fallback content; an `audio` exposes no
   user interface. Their narrower-than-spec parts are named residuals at each arm. Two arms are fatal in both
   builds: an `input` in the Image Button state, and an `img` in a document no navigable presents. */

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* HTML §15.4's classification of one element at this moment, with css-images-3 §4.1's three natural
   dimensions. When `replaced` is false the other fields are zeroed and meaningless (§10.3.3 owns that box).
   Values are `CssPx` so they carry css_length.h's environment facts into the used-value arithmetic; a decoded
   image's own dimensions arrive with `CSS_ENV_NONE`, a single-point domain. */
typedef struct {
    bool   replaced;
    bool   has_width;    /* css-images-3 §4.1's natural width is present */
    bool   has_height;   /* its natural height is present */
    bool   has_ratio;    /* its aspect ratio is present and is not degenerate */
    bool   ratio_border_box; /* the ratio is the border box's rather than the content box's (css-sizing-4 §4.1) */
    CssPx  width;
    CssPx  height;
    double ratio;        /* the ratio between the width and height (§4.1), so width = height * ratio */
} ReplacedElement;

/* `el`'s classification and the dimensions its box is sized from: the natural ones as css-contain-2 §3.1 "Size
   Containment" leaves them ("a natural width and height of 0 and no natural aspect ratio" for a size containment
   box), under css-sizing-4 §4.1 "Preferred Aspect Ratios: the aspect-ratio property"'s preferred aspect ratio. A
   `<ratio>` replaces the natural one, unless `auto` beside it leaves that in place; the block size is then the
   ratio-dependent one, so a natural height beside a natural width is absent. */
ReplacedElement replaced_element_of(lxb_dom_element_t *el);

/* css-sizing-4 §4.2 "Effects of Preferred Aspect Ratio on Automatic Sizes"' transfer of content extent `from`
   through `rep`'s ratio to the other axis (`to_block`: from a width to a height), a content extent. The surrounds
   are the box's border and padding on the two axes, read only where `ratio_border_box`. */
CssPx replaced_element_transfer(const ReplacedElement *rep, CssPx from, CssPx from_surround, CssPx to_surround,
                                bool to_block);

/* The same before css-contain-2 §3.1: the natural dimensions of the replaced content itself, which css-images-3
   §4.5's object-fit sizes the object from whatever containment does to the box (Chrome 155 measured). */
ReplacedElement replaced_element_content_of(lxb_dom_element_t *el);

/* HTML §15.4's classification alone. core/layout/containment.c decides whether size containment applies from
   it (a replaced inline box is atomic), so it reads no containment. */
bool replaced_element_is(lxb_dom_element_t *el);

/* HTML §15.4.2's rule 5 content, asked ahead of a read under the caller's resting drive on its entered job: an
   Image Button that represents a button labelled by its alternative text has that label measured into the job's
   record (core/layout/intrinsic_size.h), so `replaced_element_of` reads it. False when the drive's line items
   are spent; true at once for every other element. */
bool replaced_element_label_ask(lxb_dom_element_t *el);

#endif
