/* The author origin's declarations that apply to one element: every longhand declaration of every style rule in
 * its root's sheet set (core/css/css_author_sheets.h) whose selector matches it, each with what css-cascade-5
 * §6.1 "Cascade Sorting Order" sorts by. It is Blink's MatchResult under its own name.
 *
 * Matching is a function of the element, its tree and the sheet set, and not of the property being resolved,
 * so a layout job's record holds one per element (core/css/css_cascade_pass.h states why those inputs do not
 * move while it does), and the element's cascaded style (core/css/css_cascaded_style.h) is collected from it
 * once. The builder is in core/css/css_style_declaration.c, which owns the parse the selectors and declaration
 * blocks come from. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_MATCH_RESULT_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_MATCH_RESULT_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/css/selectors/pseudo_const.h>
#include <lexbor/dom/dom.h>

#include "core/css/css_author_sheets.h"
#include "core/css/css_layer_order.h"
#include "core/dom/selector_match.h"

/* One declaration, as css_cascade_add takes it. `seq` is the rule's position in the set's emission counted
   across sheets (css-cascade-5 §6.1's Order of Appearance, and the rule identity §7.3.6 `revert-rule` reads);
   `decl_order` is the declaration's index in its rule's collapsed block. */
typedef struct {
    const char         *name;         /* a longhand; borrowed from the sheet set or a held block, as `value` is */
    const char         *value;        /* never NULL */
    bool                important;
    const CssLayerNode *layer;        /* borrowed from the sheet set's order, which outlives the result */
    uint32_t            specificity;
    uint32_t            proximity;    /* CSS Cascade 6 §3.1's Scope Proximity, as css_cascade_add takes it */
    uint32_t            seq;
    uint32_t            decl_order;
    const char         *base;         /* borrowed from the sheet set: css_cascade_add's */
    uint32_t            tree;         /* the index of the scope it was matched in: css_cascade_add's */
} CssMatchedDeclaration;

/* A declaration block that a sheet's parse and the results that borrow its strings share: the last one to let go frees it.
   The first member of its owner's own type. */
typedef struct CssMatchedBlock {
    uint32_t refs;
    void   (*destroy)(struct CssMatchedBlock *b);
} CssMatchedBlock;
void css_matched_block_unref(CssMatchedBlock *b);

/* One tree whose sheets an element's match asks: its sheet set, borrowed, and the element as it stands in that tree. */
typedef struct {
    const CssAuthorSheets *sheets;
    lxb_dom_node_t        *node;
    SelectorTree           in;
} CssMatchScope;

typedef struct CssMatchResult CssMatchResult;

/* An open result for `el` over `n` scopes, copied with their part names: the first of its own tree, the rest from the outermost
   tree in, and then those of the trees outside its own that ::part() reaches it from, the nearest first (css-cascade-5 §6.1's
   Context). The sheet sets outlive the result. */
CssMatchResult *css_match_result_create(lxb_dom_element_t *el, const CssMatchScope *scopes, uint32_t n);
void css_match_result_free(CssMatchResult *m);

/* Take a name of `b`, which the result lets go of as it is freed. Only before `finish`. */
void css_match_result_hold(CssMatchResult *m, CssMatchedBlock *b);
/* Append one declaration. `name`, `value` and `base` (css_cascade_add's) are borrowed: from the sheet set, or from a block the
   result holds. Only before `finish`; `seq` never decreases. */
void css_match_result_add(CssMatchResult *m, const char *name, const char *value, bool important,
                          const CssLayerNode *layer, uint32_t specificity, uint32_t proximity, uint32_t seq,
                          uint32_t decl_order, const char *base, uint32_t tree);

/* Close the result. `span` is how many rules the set emitted: every `seq` is below it, and the cascade's Order
   of Appearance continues from it after the author origin. The readers below need a closed result. */
void css_match_result_finish(CssMatchResult *m, uint32_t span);
bool css_match_result_closed(const CssMatchResult *m);

/* An open result's build position, which a build that rests leaves here and continues from: the scope, the sheet and the
   rule index in it the next test reads, the Order of Appearance the sheets before it emitted, and whether the
   build has begun (it charges the element's own cost once). Owned by the result; asserted open. */
typedef struct {
    uint32_t scope, sheet, rule, seq;
    bool     begun;
} CssMatchPosition;
CssMatchPosition *css_match_result_position(CssMatchResult *m);

/* The pseudo-elements of an element's match whose rules may apply: bit `id` (a pseudo-element id below 32) is set
   when a rule whose subject names that pseudo-element matched the element as its originating element, or its
   match is undetermined. Blink's MatchResult records the same as the style's HasPseudoElementStyle bits, so a
   pseudo-element nobody styled is never cascaded. Set only before `finish`. */
void css_match_result_pseudo_styled_add(CssMatchResult *m, lxb_css_selector_pseudo_element_id_t id);
uint32_t css_match_result_pseudo_styled(const CssMatchResult *m);

lxb_dom_element_t *css_match_result_element(const CssMatchResult *m);
/* The set of the element's own tree, every scope, and whether `sheets` is one's. */
const CssAuthorSheets *css_match_result_sheets(const CssMatchResult *m);
const CssMatchScope *css_match_result_scopes(const CssMatchResult *m, uint32_t *n);
bool css_match_result_borrows(const CssMatchResult *m, const CssAuthorSheets *sheets);
uint32_t css_match_result_span(const CssMatchResult *m);
uint32_t css_match_result_count(const CssMatchResult *m);
const CssMatchedDeclaration *css_match_result_at(const CssMatchResult *m, uint32_t i);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_CSS_MATCH_RESULT_H */
