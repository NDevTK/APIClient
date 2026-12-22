/* CSSOM §6.1 — a CSS STYLE SHEET, its §6.1.1 StyleSheet base and its §6.1.2 CSSStyleSheet interface.
 *
 * WHAT THIS OWNS is the OBJECT and its state items, not where sheets come from: §6.1's state list ("type",
 * "location", "parent CSS style sheet", "owner node", "owner CSS rule", "title", "disabled flag", ...) and the
 * two interfaces that read them. WHO CREATES ONE is a different standard every time — HTML §4.2.6's update a
 * style block for a `<style>`, §4.2.4's for a `<link>`, CSSOM's own `new CSSStyleSheet()` — so each of those
 * calls a creator with the properties its own algorithm specifies rather than this file knowing about any of
 * them. There are TWO creators and the difference between them is not a parameter: §6.2's create-a-CSS-style-
 * sheet MINTS AND THEN ADDS the sheet to a document's collection, and §6.1's create-a-constructed-CSSStyleSheet
 * mints and adds it to NOTHING — a constructed sheet has no owner node, is in no tree, and reaches a document
 * only through `adoptedStyleSheets`. core/css/style_sheet_list.c's add asserts exactly that from its own side.
 *
 * THE STATE ITEMS THIS MODELS ARE THE ONES SOMETHING READS, and that is a rule about READERS rather than about
 * spec sections — a field written by a creator and read by nobody is dead weight that reads as modelled. §6.1
 * lists thirteen. The CONSTRUCTED FLAG is modelled because it has a reader: §6.1.2's `insertRule` step 5 is "If
 * parsed rule is an @import rule, and the constructed flag is set, throw a SyntaxError DOMException", and that
 * member is built. The constructor document and the stylesheet base URL are not, and
 * each is waiting on a DIFFERENT reader: the constructor document on DOM's `adoptedStyleSheets`; and the stylesheet base URL on any
 * resolution of a relative `url()` — of which this build has none at all, so storing it would model nothing a
 * page can observe.
 *
 * THE DISALLOW MODIFICATION FLAG IS THE ONE THAT IS WAITING ON A WRITER RATHER THAN A READER, which is why it
 * is named apart from the three above and why the same sentence no longer covers it. §6.1.2's `replaceSync` is
 * built and its step 1 READS it; the ONE algorithm in CSSOM whose steps say "Set the disallow modification
 * flag" is `replace`, which is absent for a reason of its own (its steps settle a promise from work done in
 * parallel). So a latch here would be one nothing can ever set, and every read of it would answer a constant —
 * the mirror of the read-with-no-writer defect rather than a fix for it. It lands WITH `replace`.
 *
 * `media` IS A STATE ITEM AND NOT A LIVE READ, AND THAT IS THE ONE PLACE THIS COMPONENT PARTS COMPANY WITH THE
 * TITLE. §6.1 says both are "specified when created" and says of both that a value specified to an ATTRIBUTE of
 * the owner node tracks that attribute; the difference is WHAT the two are. A title is a STRING, so re-reading
 * the attribute at every ask computes the same answer the sync would have written. The media is an OBJECT, and
 * §6.1.1 declares it `[SameObject, PutForwards=mediaText]` — a page holds it, compares it, and WRITES THROUGH
 * it — so re-minting one per read would hand back a different object each time AND drop every write, which is
 * two wrong answers where the spec computes one. §6.1 says so in its own words: "Whenever the attribute is set,
 * changed or removed, the media's mediaText attribute must be set to the new value of the attribute" — the
 * OBJECT survives and its text is what changes. So the object is minted once, by the creator, from the string
 * that creator specifies: §6.1's constructor from `CSSStyleSheetInit`'s `(MediaList or DOMString) media`
 * (step 12), and §6.2's create from the owner node's `media` content attribute, which is what HTML §4.2.6 The
 * style element's table cell specifies.
 */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_STYLE_SHEET_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_STYLE_SHEET_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/css/css_style_declaration.h"   /* CssomRulesRun, the run a resting build steps */

void css_style_sheet_init(JSContext *ctx);
/* §6.1's two INTERFACE PROTOTYPE OBJECTS for ONE realm — declared into core/realm.h's list. */
void css_style_sheet_install_proto(JSContext *ctx);
/* `StyleSheet` and `CSSStyleSheet` as globals. */
void css_style_sheet_install(JSContext *ctx, JSValueConst global);
void css_style_sheet_free(JSRuntime *rt);

/* CSSOM §6.2 "CSS Style Sheet Collections"'s create a CSS style sheet: a new sheet with §6.1's state items as
   given, then the add a CSS style sheet steps. `location` is a string, or JS_NULL for an embedded sheet; the owner
   node, parent sheet and owner rule are the object or JS_NULL. `media` is the string §4.4's create a MediaList
   object takes, NULL for an absent attribute. `origin_clean` false makes the rules unreadable to script. The
   disabled flag starts unset. §6.1's constructor, which adds nothing, does not come through here. Owned. */
JSValue css_style_sheet_create(JSContext *ctx, JSValueConst owner_node, JSValueConst parent_style_sheet,
                               JSValueConst owner_rule, JSValueConst location, const char *media,
                               bool origin_clean);

/* §6.2's "REMOVE A CSS STYLE SHEET". Step 2 — "set the CSS style sheet's parent CSS style sheet, owner node and
   owner CSS rule to null" — is the whole of what this engine can do today; step 1 removes it from the list of
   document CSS style sheets, and there is no such list, which this asserts against rather than states. */
void css_style_sheet_remove(JSContext *ctx, JSValueConst sheet);

/* Is `v` a CSSStyleSheet? The class brand, for a caller holding something it took off a slot. */
bool css_style_sheet_is(JSValueConst v);

/* §6.1's OWNER NODE, as a node — for §6.2's "at the appropriate location", which is tree order over the owner
   nodes, and for CSS Cascade 6 §3.5.4's implicit scoping root, its parent element. BORROWED; NULL for a sheet that has none (one that has been removed, or one no
   node created). */
lxb_dom_node_t *css_style_sheet_owner_node(JSValueConst sheet);

/* The document whose rendering the sheet takes part in: the node document of its outermost parent CSS style
   sheet's owner node. BORROWED; NULL for a sheet no node owns (constructed, or removed by §6.2). */
lxb_dom_document_t *css_style_sheet_node_document(JSValueConst sheet);

/* CSS Syntax's parse a stylesheet's contents into this sheet's CSS rules, a rule at a time at any depth, over a
   run whose parse has ended (css_style_declaration.h's CssomRulesRun), for a step machine that rests between
   them (core/css/css_sheet_build.h), answering as css_rule_build_sheet_step does, whose `chain`, `budget` and
   `*pinput` these are. HTML §4.2.6's table leaves the CSS rules "uninitialized" and its note says
   "Presumably we should be using the element's child text content?" (whatwg/html issue #2997); every engine
   does, and HTML §4.2.7 requires "the style rules must be immediately made available to script". */
CssomEmit css_style_sheet_build_rules_step(JSContext *ctx, JSValueConst sheet, JSValueConst chain,
                                           CssomRulesRun *run, size_t budget, size_t *pinput);

/* §6.1's TITLE, the CONCEPT — not §6.1.1's `title` attribute, which turns the empty string into null. §6.2's
   add-a-CSS-style-sheet steps branch on whether it is the empty string, which is why the concept is what is
   exposed. OWNED (a JS string). */
JSValue css_style_sheet_title(JSContext *ctx, JSValueConst sheet);

/* §6.1's location: the absolute-URL string of the sheet's first request, or null for an embedded sheet.
   css-values-4 §4.5.4 "URL Processing Model"'s style resource base URL reads it. Owned (a JS string or null). */
JSValue css_style_sheet_location(JSContext *ctx, JSValueConst sheet);

/* §6.1's DISABLED FLAG, reached by name because HTML §4.2.6's `HTMLStyleElement.disabled` is defined as a
   forwarding to it and not as a content-attribute reflection. Both go through this component's capture
   accessor, so the flag time-travels whichever member wrote it. */
bool css_style_sheet_disabled(JSValueConst sheet);
void css_style_sheet_set_disabled(JSValueConst sheet, bool disabled);

/* The SHA-256 of a sequence of bytes, whole, so that a page cannot write two with one name; all zero is no name. */
typedef struct { uint8_t sha256[32]; } CssSheetContent;
#define CSS_SHEET_CONTENT_NONE ((CssSheetContent){ { 0 } })
static inline bool css_sheet_content_same(const CssSheetContent *a, const CssSheetContent *b)
{
    return memcmp(a->sha256, b->sha256, sizeof a->sha256) == 0;
}
static inline bool css_sheet_content_named(const CssSheetContent *c)
{
    return !css_sheet_content_same(c, &CSS_SHEET_CONTENT_NONE);
}
/* Its first 64 bits, for what is not decided by it alone: a hash bucket, a payment's key. */
static inline uint64_t css_sheet_content_short(const CssSheetContent *c)
{
    uint64_t v;

    memcpy(&v, c->sha256, sizeof v);
    return v;
}

/* What the sheet's CSS rules are, by how they came to be: equal for two sheets, of any two flows, that were built from one
   text and had the same rules inserted and deleted since, so what is derived from the rules can be shared; none where that is not
   known, after any other write to a rule. `digest` names the content `op` on `text` at `index` makes of the content `before`,
   which is CSS_SHEET_CONTENT_NONE for a build. */
CssSheetContent css_style_sheet_content(JSValueConst sheet);
void            css_style_sheet_content_set(JSValueConst sheet, CssSheetContent content);
CssSheetContent css_style_sheet_content_digest(CssSheetContent before, const char *op, uint32_t index, const char *text,
                                               size_t len);

/* DOES §6.1's MEDIA MATCH THE ENVIRONMENT — the question HTML §4.2.4.1 "Processing the media attribute" makes
   a MUST of, asked of the SHEET because the sheet is what the answer decides the fate of: "if the link is an
   external resource link, then the media attribute is prescriptive. The user agent must apply the external
   resource when the media attribute's value matches the environment and the other relevant conditions apply,
   and must not apply it otherwise."
   IT IS ASKED AT THE CASCADE AND NOT AT THE FETCH, and that is §4.2.4.1's own verb rather than a convenience:
   the sentence says APPLY, and its note says the resource "might have further restrictions defined within
   that limit its applicability. For example, a CSS style sheet might have some @media blocks" — so a sheet
   whose `media` does not match is one a browser FETCHES, hands to `link.sheet`, counts in
   `document.styleSheets`, and DOES NOT CASCADE. A gate at the fetch would answer three of those four wrongly.
   HTML §4.6.8.20 Link type "preload" gates its FETCH on the same section and that is not a disagreement: for
   a preload there is nothing to apply but the obtaining itself, so declining to apply IS declining to fetch.
   THE EMPTY COLLECTION MATCHES EVERYTHING, which is where an absent `media` content attribute lands (§6.2's
   create specifies the attribute and core/css/css_style_sheet.c turns NULL into "").
   The list is the caller's to ask of the environment (core/css/media_query.h) and to free. */
struct MediaQuerySet *css_style_sheet_media(JSContext *ctx, JSValueConst sheet);

/* §6.1 "media": "Whenever the attribute is set, changed or removed, the media's mediaText attribute must be set to
   the new value of the attribute", for the `media` content attribute of `owner`, the sheet's owner element. */
void css_style_sheet_media_attribute_changed(JSContext *ctx, JSValueConst sheet, lxb_dom_element_t *owner);

/* §6.1's CONSTRUCTED FLAG — set by §6.1's create a constructed CSSStyleSheet and by nothing else. It is reached
   by name for ONE reader, core/css/css_rule.c's insert, because §6.1.2's `insertRule` step 5 is the only step
   in this build that branches on it: "If parsed rule is an @import rule, and the constructed flag is set, throw
   a SyntaxError DOMException". The PARSED RULE is what that step is about and it exists only inside §6.4's
   insert-a-CSS-rule, which is why the question travels there rather than the rule travelling back here.
   The receiver is a CSSStyleSheet or this asserts — every caller has already brand-checked it. */
bool css_style_sheet_constructed(JSValueConst sheet);

/* §6.1's CSS RULES, as the very Array §6.1.2's [SameObject] `cssRules` shares — for the CASCADE, which resolves
   the author layer from the RULE OBJECTS. That sharing is the whole point: it is what makes `insertRule`,
   `deleteRule`, `selectorText =` and `rule.style.color =` change what `getComputedStyle` answers, and what
   keeps every one of those per-flow, because the Array's mutations are property writes the delta captures.
   OWNED. */
JSValue css_style_sheet_rules(JSContext *ctx, JSValueConst sheet);

#endif
