/* Custom properties on an element: css-variables-1 §2 "Defining Custom Properties: the --* family of properties", whose
 * computed value is the "specified value with variables substituted, or the guaranteed-invalid value", what CSS Properties
 * and Values API 1 §2 "Registered Custom Properties" makes of a registered one, and what §3's var() reads. Blink's
 * StyleCascade::Resolve over its CustomProperty.
 *
 * A value is computed on the element that declares it and inherited computed, and the computed style record of every
 * element asked holds it (core/css/css_computed_style.h), so each is asked inside a layout job's hold. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_CUSTOM_PROPERTY_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_CUSTOM_PROPERTY_H

#include <lexbor/dom/dom.h>

/* The computed value of the custom property `name` on `el`, NULL for the guaranteed-invalid value. OWNED.
   Named residual. Not covered: the environment facts (core/css/css_length.h) a registered length derives from, which its
   text does not carry. Next diff builds: a registered value held as its type. Absence shows as: a registered `2vw` read back
   as a number no fork over the viewport's width reaches. */
char *css_custom_property_computed(lxb_dom_element_t *el, const char *name);

/* `text`, a value of a property of `el` that is not custom, with its substitution functions replaced; NULL where it is invalid
   at computed-value time. OWNED. */
char *css_custom_property_substitute(lxb_dom_element_t *el, const char *text);

#endif
