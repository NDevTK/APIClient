/* css-cascade-5 §6.2 "Cascading Origins"' author origin as one root's style sheets present it to the cascade:
 * every sheet of CSSOM §6.2 "CSS Style Sheet Collections" that applies, emitted for the matcher by
 * core/css/css_rule.h's cascade walk, and the css-cascade-5 §6.4.3 "Layer Ordering" order their
 * walk declares, sealed once the last sheet is emitted.
 *
 * The set is a function of the root's sheet objects, their rules and the realm's viewport (a conditional group
 * rule's condition and a sheet's media), and of nothing about the element being resolved. A layout job holds
 * one per root it resolves under (core/css/css_cascade_pass.h states why those inputs do not move while it
 * does), and what it emits is kept for the next ask until one of them changes, as Blink's active style sheets are, for
 * every flow that reads the same ones. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_AUTHOR_SHEETS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_AUTHOR_SHEETS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_layer_order.h"
#include "core/css/css_rule.h"
#include "core/css/css_style_sheet.h"

/* One applying sheet: `si` is its position in the root's sheet list, and `view` its emission (owned by the
   set; `view.text` is never NULL, since a sheet that emits no rule contributes only layer declarations), `len`
   its length and `digest` the name of its bytes, a flow's paid parse being recorded under its short form. */
typedef struct {
    uint32_t            si;
    uint32_t            parse_units;   /* how many work units its text's parse ran in, 0 until one ended */
    uint64_t            parse_price;   /* what those cost, in the opcode unit */
    bool                parse_paid;    /* for the census: a path has paid for them */
    CssRuleCascadeSheet view;
    size_t              len;
    CssSheetContent     digest;
    /* CSS Cascade 6 §3.5.4's root for the sheet's `@scope` rules with no `<scope-start>`, or NULL for none */
    const lxb_dom_node_t *implicit_scope_root;
    /* CSSOM §6.1's location, which a relative URL of the sheet resolves against (css-values-4 §4.5.4 "URL Processing
       Model"), or NULL for an embedded sheet; owned by the set */
    char               *location;
} CssAuthorSheet;

typedef struct CssAuthorSheets CssAuthorSheets;

/* The set for `root` (a document or a shadow root), in its document's realm, opened empty and built by `run`.
   A sheet that is disabled, whose media does not match, or whose stored text cannot be read back contributes
   nothing. `run` continues from where the last one stopped; with `rests` each rule emitted is taken from the
   resting drive's allowance and the run parks where one is refused, its walk held in the set. True when the
   set is sealed, which the readers below require. The caller owns the set, open or sealed.
   A build is no path's work, since every flow shares what it makes: a path pays for it at its first read of the set. `owed`
   answers what the sealed set costs the running path that it has not paid, and holds it as paid: the rules the build
   visited, and, with `parsed`, the parse of each sheet's text, which `parse_cost` states when one has ended. */
CssAuthorSheets *css_author_sheets_open(lxb_dom_node_t *root);
bool css_author_sheets_run(CssAuthorSheets *s, bool rests);
bool css_author_sheets_sealed(const CssAuthorSheets *s);
uint64_t css_author_sheets_owed(CssAuthorSheets *s, bool parsed);
void css_author_sheets_parse_cost(const CssAuthorSheets *s, uint32_t i, uint32_t units, uint64_t price);
void css_author_sheets_free(CssAuthorSheets *s);
/* Lets go of what is kept for later sets; at the agent's end, or under pressure, since an ask makes it again. */
void css_author_sheets_drop_kept(void);

const lxb_dom_node_t *css_author_sheets_root(const CssAuthorSheets *s);
/* The sealed order every layer node of the set's views belongs to; a cascade over it reads indices only. */
CssLayerOrder *css_author_sheets_order(CssAuthorSheets *s);
uint32_t css_author_sheets_count(const CssAuthorSheets *s);
const CssAuthorSheet *css_author_sheets_at(const CssAuthorSheets *s, uint32_t i);
/* Whether any of the set's sheets emitted a rule inside a CSS Conditional 5 §5.4 `@container` rule. */
bool css_author_sheets_container_queries(const CssAuthorSheets *s);
/* CSS Properties and Values API 1 §2.1's `@property` half over the set's sheets: the last registration of
   `name` in document order, copied into `*out` (freed by css_property_registration_free), or false with `*out`
   untouched. */
bool css_author_sheets_registration(const CssAuthorSheets *s, const char *name, CssPropertyRegistration *out);
/* CSS Animations 1 §3's half: the applying `@keyframes` rule of the set's sheets with the `<keyframes-name>` `name`
   (case-sensitively, as CSS Animations Level 2 §3.2 matches it), "the last one encountered in ... document order" of
   the winning cascade layer; borrowed for the set's life, NULL for none. */
const CssRuleKeyframes *css_author_sheets_keyframes(const CssAuthorSheets *s, const char *name);
/* css-fonts-4 §4.1's half: the applying `@font-face` rules of the set's sheets in document order, `*n` of
   them, borrowed for the set's life. */
const CssRuleFontFace *css_author_sheets_font_faces(const CssAuthorSheets *s, uint32_t *n);
/* css-counter-styles-3 §3's half: the applying `@counter-style` rules of the set's sheets in document order,
   `*n` of them, borrowed for the set's life; their layers are nodes of css_author_sheets_order's order. */
const CssRuleCounterStyle *css_author_sheets_counter_styles(const CssAuthorSheets *s, uint32_t *n);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_CSS_AUTHOR_SHEETS_H */
