/* CSS TRANSFORMS 1 — the two ELEMENT-LEVEL facts the module defines.
 *
 * WHICH EDITION'S NUMBERS THESE ARE. css-transforms-1's CR carries "§2 Terminology" and its current Editor's
 * Draft renders that heading with no number, so every section below it differs by one: `The transform
 * Property` is §4 in the CR and §3 in the ED. Every number in this component is the ED's, which is what the rest
 * of this tree cites, except "Terminology", cited as §2, the CR's number, because the ED offers none.
 *
 * WHY NEITHER FACT ALONE IS THE ANSWER. §2 Terminology defines a TRANSFORMED ELEMENT as "an element with a
 * computed value other than none for the transform property" and a TRANSFORMABLE ELEMENT by two categories;
 * §3's `Applies to:` line is "transformable elements". So `<span style="transform:rotate(45deg)">` has a
 * computed value and moves nothing, and a consumer asks both. Three of §2's rules — the stacking context, the
 * containing block and the fixed-background rule — are stated "For elements whose layout is governed by the
 * CSS box model" and read the first category alone, which is why it has its own predicate. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_TRANSFORM_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_TRANSFORM_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_transform_function.h"

/* §2 Terminology's two categories of transformable element, and the answer for an element in neither. */
typedef enum {
    CSS_TRANSFORMABLE_NONE = 0,
    /* "all elements whose layout is governed by the CSS box model except for non-replaced inline boxes,
       table-column boxes, and table-column-group boxes [CSS2]" */
    CSS_TRANSFORMABLE_CSS_BOX,
    /* "all SVG paint server elements, the clipPath element and SVG renderable elements with the exception of
       any descendant element of text content elements [SVG2]" */
    CSS_TRANSFORMABLE_SVG
} CssTransformableCategory;

/* Which of §2's categories `el` is in. An SVG element whose parent is an SVG element is SVG 2's to classify;
   every other element, the outermost `svg` included (a replaced element the CSS box model lays out), is the
   CSS box model's. */
CssTransformableCategory css_transform_category(lxb_dom_element_t *el);

/* §2 Terminology's TRANSFORMABLE ELEMENT, either category: §3's `Applies to:` line. */
bool css_transform_is_transformable(lxb_dom_element_t *el);

/* The first category alone: a transformable element "whose layout is governed by the CSS box model". */
bool css_transform_is_css_box_transformable(lxb_dom_element_t *el);

/* css-transforms-2 §6 "Current Transformation Matrix"'s steps 3 to 7 in its order: the functions of translate, rotate
   and scale that are not `none`, then those of `transform`, NULL for `none`. Step 6's offset is not a property this
   engine has. Borrowed from the element's computed style. */
typedef struct {
    const CssTransformFunction *own[3];
    size_t                      own_n;
    const CssTransformList     *list;
} CssTransformOperations;

/* `el`'s, false when all four are `none`. */
bool css_transform_operations(lxb_dom_element_t *el, CssTransformOperations *out);

/* §2 Terminology's TRANSFORMED ELEMENT — "an element with a computed value other than none for the transform
   property" — over the functions above: css-transforms-2 §5 gives every value but `none` of translate, rotate and
   scale the same effects "per usual for transforms". */
bool css_transform_is_transformed(lxb_dom_element_t *el);

/* css-transforms-1 §2 "The Transform Rendering Model": "For elements whose layout is governed by the CSS box
   model", a transform creates a stacking context and "a containing block for all descendants"; css-transforms-2
   §8 "The perspective Property" gives a `perspective` other than `none` both, "just like the transform property
   does", and §7 "The transform-style Property" gives a computed `preserve-3d` both. css-will-change-1 §2 gives
   both to a will-change naming any of these properties. */
bool css_transform_creates_context(lxb_dom_element_t *el);

/* css-transforms-2 §7's used value of `transform-style` on `el` is `preserve-3d`: its computed value, on a
   transformable element, with none of §7.1 "Grouping property values"' properties, which "force the element to
   have a used style of flat". Such an element establishes or extends §4.1.2's 3D rendering context, and its
   children participate in it. */
bool css_transform_style_used_preserve_3d(lxb_dom_element_t *el);

/* css-transforms-2 §4.1.2 "3D Rendering Contexts": `el`, a box a transform applies to, "participates in a 3D rendering context",
   its parent's used `transform-style` being `preserve-3d`. */
bool css_transform_in_3d_context(lxb_dom_element_t *el);

/* Whether §10 "The backface-visibility Property" hides `el`'s back face: a computed `hidden` on a transformable box. */
bool css_transform_hides_backface(lxb_dom_element_t *el);

#endif
