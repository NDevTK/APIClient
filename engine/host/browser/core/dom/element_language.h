/* HTML §3.2.6.2 "The lang and xml:lang attributes": the language of a node, for the element whose text a font is
 * chosen for (core/fonts/font_matching.h).
 *
 * Named residual. Not covered: the last step's pragma-set default language (a `<meta http-equiv=
 * "content-language">`) and the HTTP `Content-Language` fallback after it. Next diff builds: the document's
 * pragma-set default language, set by HTML §4.2.5.3's `content-language` state and read here. Absence shows as:
 * text in a document that states its language only that way choosing the face Chrome 155 chooses for no
 * language. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_LANGUAGE_H
#define ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_LANGUAGE_H

#include <stddef.h>

#include <lexbor/dom/interfaces/element.h>

/* The language of `el`: the value of the first `xml:lang` (XML namespace) or, on an HTML or SVG element, `lang`
   (no namespace) attribute on `el` or its ancestors, crossing a shadow root to its host. Borrowed from that
   attribute, with its length at `*len`; NULL with `*len` 0 when no step sets one (the language is unknown).
   An empty value is the empty tag, which is also unknown. */
const char *element_language(lxb_dom_element_t *el, size_t *len);

/* The locale Chrome 155.0.8059.84 gives `el`'s style (Blink's FontDescription::Locale), which font matching and
   css-content-3 §4.1's `quotes: auto` read: `el`'s language, except on the ::before or ::after of an HTML `q` or
   `blockquote`, which take the language of that element's parent or shadow host, or INTL_DEFAULT_LOCALE where it
   has neither (Blink's HTMLQuoteElement::AdjustPseudoStyleLocale, after csswg-drafts issue 5478's "content
   language of the parent"). Borrowed, as element_language's answer is. */
const char *element_style_locale(lxb_dom_element_t *el, size_t *len);

#endif /* ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_LANGUAGE_H */
