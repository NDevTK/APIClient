/* CSS Cascade §Computed Value + CSSOM §9's resolved value. See css_computed_value.h for the split. */
#include <ctype.h>
#include <float.h>
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "core/html/global_attributes.h"
#include "core/html/html_form.h"   /* html_form_input_state, for a control's box */
#include "core/css/css_cascade_pass.h"
#include "core/css/css_color.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_component_value.h"
#include "core/css/css_computed_style.h"
#include "core/css/css_animation_shorthand.h"
#include "core/css/css_transition_shorthand.h"
#include "core/css/container_selector.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_basic_shape.h"
#include "core/css/css_paint.h"
#include "core/css/css_contain.h"
#include "core/css/css_contain_intrinsic_size.h"
#include "core/css/css_container.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_display.h"
#include "core/css/css_clip.h"
#include "core/css/css_cursor.h"
#include "core/css/css_custom_property.h"
#include "core/css/css_shadow.h"
#include "core/css/css_filter.h"
#include "core/css/css_font_family.h"
#include "core/css/css_font_selector.h"
#include "core/css/css_font_face_descriptors.h"
#include "core/css/css_font_variant.h"
#include "core/css/css_gradient.h"
#include "core/css/css_grid_template.h"
#include "core/css/css_grid_template_areas.h"
#include "core/css/css_grid_track_list.h"
#include "core/css/css_image.h"
#include "core/css/css_length.h"
#include "core/css/css_logical.h"
#include "core/css/css_math.h"
#include "core/css/css_pending_substitution.h"
#include "core/css/css_position_value.h"
#include "core/css/css_property_applies.h"
#include "core/css/css_property_id.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_aspect_ratio.h"
#include "core/css/css_font_settings.h"
#include "core/css/css_text_size_adjust.h"
#include "core/css/css_scrollbar.h"
#include "core/css/css_touch_action.h"
#include "core/css/css_value_parse.h"
#include "core/css/css_serialize.h"
#include "core/css/css_image_set.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_individual_transform.h"
#include "core/css/css_perspective.h"
#include "core/css/css_transform_function.h"
#include "core/css/css_transform_matrix.h"
#include "core/css/css_transform_origin.h"
#include "core/css/css_var.h"
#include "core/css/font_metrics.h"
#include "core/css/font_size_functions.h"
#include "core/dom/element_language.h"
#include "core/fonts/font_matching.h"
#include "core/dom/document.h"
#include "core/json_buf.h"
#include "core/dom/shadow_root.h"
#include "core/dom/flat_tree.h"
#include "core/dom/pseudo_element.h"
#include "core/frame/viewport.h"
#include "core/idl_lang_types.h"
#include "core/layout/flow_position.h"
#include "core/layout/generated_content.h"
#include "core/layout/grid_subgrid.h"
#include "core/layout/grid_track_listing.h"
#include "core/layout/layout_theme.h"
#include "core/layout/block_flow.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/used_value.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

static bool cv_used_color_derive(lxb_dom_element_t *el, const char *name, CssColor *out);
static char *css_cv_strdup(const char *s)
{
    char *out = reclaim_strdup(s);
    CHECK(out != NULL, "cssom: OOM deriving a computed value — a dropped value would read as undeclared");
    return out;
}

/* `size` bytes at `p`, copied for a computed style record to own. */
static void *cv_owned(const void *p, size_t size)
{
    void *out = lexbor_malloc(size);

    CHECK(out != NULL, "css-cascade-5 §4.4: OOM holding a computed value");
    memcpy(out, p, size);
    return out;
}

static bool css_cv_is(const char *v, const char *kw)
{
    return v != NULL && strcmp(v, kw) == 0;
}

/* The same question, ASCII CASE-INSENSITIVELY and over the surrounding whitespace a serialization may leave —
   CSS Syntax makes a keyword ASCII case-insensitive, so `currentColor` and `currentcolor` are one value, and
   the spelling with the capital C is the one every stylesheet on the web actually writes. */
static bool css_cv_kw_is(const char *v, const char *kw)
{
    size_t n, k = strlen(kw), j;

    if (v == NULL) return false;
    while (*v && isspace((unsigned char)*v)) v++;
    for (n = strlen(v); n > 0 && isspace((unsigned char)v[n - 1]); n--) { }
    if (n != k) return false;
    for (j = 0; j < k; j++)
        if ((char)tolower((unsigned char)v[j]) != kw[j]) return false;
    return true;
}

/* "The ROOT ELEMENT" — the element whose parent is the Document itself. CSS Display §2.8 gives it its own
   computed-value rules, and CSSOM VIEW §6 asks the same question of the same node. */
static bool css_is_root_element(const lxb_dom_node_t *n)
{
    n = lxb_dom_interface_node(pseudo_element_restyled_of(lxb_dom_interface_element((lxb_dom_node_t *)n)));
    return n->parent != NULL && n->parent->type == LXB_DOM_NODE_TYPE_DOCUMENT;
}

/* ---- CSS Cascade §7's DEFAULTING, over the two shapes a computed value comes in ---------------------------- */

/* The element tree's parent of `n`: a pseudo-element's is its originating element, css-pseudo-4 §4 "Tree-Abiding
   Pseudo-elements" ("They inherit any inheritable properties from their originating element"), and css-pseudo-4
   §4.1 places ::before and ::after boxes inside it; any other node's is its flat-tree parent. */
static lxb_dom_node_t *cv_tree_parent(const lxb_dom_node_t *n)
{
    const PseudoElement *pe = n->type == LXB_DOM_NODE_TYPE_ELEMENT
                              ? pseudo_element_from(lxb_dom_interface_element((lxb_dom_node_t *)n)) : NULL;

    return pe != NULL ? lxb_dom_interface_node(pe->originating) : flat_tree_parent(n);
}

/* §7.2's PARENT ELEMENT, "on the flattened element tree" — see css_computed_value.h for the contract and for
   why it is exported rather than being re-walked by each caller that needs the chain.
   Named residual. Not covered: css-pseudo-4 §3.5 "Cascading and Per-Element Highlight Styles", under which a
   highlight pseudo-element inherits from the same highlight of its originating element's parent, and §2.1.3
   "Inheritance and the ::first-line Pseudo-element"'s inheritance into the line's contents. Next diff: those subjects' own parent arms here. Its
   absence shows as a ::selection or ::first-line value inherited from the originating element where a browser
   reads the parent's highlight. */
lxb_dom_element_t *css_parent_element(lxb_dom_element_t *el)
{
    lxb_dom_node_t *p = cv_tree_parent(lxb_dom_interface_node(el));

    if (p == NULL || p->type != LXB_DOM_NODE_TYPE_ELEMENT) return NULL;
    return lxb_dom_interface_element(p);
}

/* Whether `e`'s computed value for `id` is a function of its parent's: an inherited property's, an explicit `inherit`'s
   (one a substitution may still produce counts), and the three whose own rule reads the parent's value, `display`
   (css-display-3 §2.7 "Automatic Box Type Transformations"), `justify-items` (css-align-3 §7.1's `legacy`) and `zoom`
   (css-viewport-1 §4's effective zoom). */
static bool cv_reads_parent(lxb_dom_element_t *e, CssPropertyId id)
{
    const char *cascaded;

    if (css_property_id_inherited(id) || id == CSS_PROPERTY_DISPLAY || id == CSS_PROPERTY_JUSTIFY_ITEMS || id == CSS_PROPERTY_ZOOM)
        return true;
    cascaded = cssom_cascaded_borrowed(e, css_property_name(id));
    return cascaded != NULL && (css_defaulting_with(false, cascaded) == CSS_DEFAULTING_INHERITED ||
                                css_pending_is(cascaded) || css_var_references(cascaded));
}

/* `el` and its ancestors in the flattened tree, topmost first: all of them for `stop` CSS_PROPERTY_INVALID, and
   otherwise up to the first whose value is not its parent's to decide and short of the first whose record holds
   `stop`, so these are the elements an ask for `stop` on `el` derives, and the parent of each that reads one is held
   when it is. It is a walk and not a recursion,
   so a value inherited down a deep tree costs no C stack. Owned by the caller (cv_chain_free). The derivations made
   over it are one commit: `el`'s style is settled first, so none of them reads an unanswered layout question. */
typedef struct {
    lxb_dom_element_t **v;
    size_t              n, cap;
    LayoutJobCommit     commit;
} CvChain;

static void cv_chain_restart(void *held)
{
    (void)held;
    CHECK_FAIL("a layout question was missed inside a computed value's derivation, whose element's query containers "
               "cssom_style_settle had asked");
}

static void cv_chain(lxb_dom_element_t *el, CssPropertyId stop, CvChain *c)
{
    lxb_dom_element_t *e, *t;
    size_t i;

    c->v = NULL;
    c->n = c->cap = 0;
    cssom_style_settle(el);
    layout_job_commit_begin(&c->commit, cv_chain_restart, NULL);
    for (e = el; e != NULL; e = css_parent_element(e)) {
        if (stop != CSS_PROPERTY_INVALID && css_computed_style_holds(e, stop)) break;
        if (c->n == c->cap) {
            c->cap = c->cap ? 2 * c->cap : 16;
            c->v = lexbor_realloc(c->v, c->cap * sizeof *c->v);
            CHECK(c->v != NULL, "css: OOM growing an element's ancestor chain");
        }
        c->v[c->n++] = e;
        if (stop != CSS_PROPERTY_INVALID && !cv_reads_parent(e, stop)) break;
    }
    for (i = 0; i < c->n / 2; i++) {
        t = c->v[i];
        c->v[i] = c->v[c->n - 1 - i];
        c->v[c->n - 1 - i] = t;
    }
}

static void cv_chain_free(CvChain *c)
{
    free(c->v);
    layout_job_commit_end(&c->commit);
    c->v = NULL;
    c->n = c->cap = 0;
}

/* CSS Cascade §7's SPECIFIED VALUE of a property whose value this file carries as TEXT — the cascaded value, or
   §7.1's initial value, or §7.2's inherited value, decided by core/css/css_defaulting.h. OWNED, and NULL only
   for a property that no layer declares AND that has no initial value to fall to (a custom property nobody
   set), which is §6.6.1's empty string and not a hole.
   §7.2's INHERITED VALUE IS THE PARENT'S COMPUTED VALUE, and this asks for it through the entry that derives
   one where there is one: a property this file models goes to `css_computed_value`, and a property it does not
   takes its computed value to BE its specified value (css_computed_value.h says why that is the majority of
   CSS's own `Computed value:` lines and what ends the assumption), which is this same entry one node up. */
/* `s` less the white space around its value, which css-syntax-3 §5.4.1 "Parse something according to a CSS grammar" matches
   without: a var() whose fallback is empty leaves it. Takes `s` and returns it. */
static char *cv_trimmed(char *s)
{
    static const char SPACE[] = " \t\n\r\f";
    size_t from = strspn(s, SPACE), n = strlen(s + from);

    while (n > 0 && strchr(SPACE, s[from + n - 1]) != NULL) n--;
    memmove(s, s + from, n);
    s[n] = '\0';
    return s;
}

/* CSS Cascade §6's cascaded value with css-variables-1 §3's SUBSTITUTION already performed — see the
   definition below for why every one of this file's four cascaded-value reads goes through it. */
static char *css_cv_cascaded(lxb_dom_element_t *el, const char *name);
static CssDisplay cv_display_specified(lxb_dom_element_t *el);
static void css_cv_modelled(lxb_dom_element_t *el, const char *name);

/* Whether `name`'s computed value is the text this file derives and holds (css_cv_computed). */
static bool cv_holds_text(const char *name)
{
    CssPropertyId id = css_property_id_of(name);

    return id != CSS_PROPERTY_INVALID && css_property_shape(id) == CSS_COMPUTED_SHAPE_TEXT;
}

/* The walk itself, inside a hold whose record holds `el`'s parent's value for a held-text `name`: an inherited
   unmodelled property is the parent's specified value, so the walk climbs while it inherits, and an inherited
   held-text one is the parent's held computed value. */
static char *cv_specified_walk(lxb_dom_element_t *el, const char *name)
{
    lxb_dom_element_t *e = el, *parent;
    char *cascaded;

    for (;;) {
        cascaded = css_cv_cascaded(e, name);
        switch (css_defaulting_of(name, cascaded)) {
        case CSS_DEFAULTING_DECLARED:
            return cascaded;
        case CSS_DEFAULTING_INHERITED:
            free(cascaded);
            DCHECKF(!css_computed_models_length(name) && !css_computed_models_keyword(name) &&
                    (css_property_id_of(name) == CSS_PROPERTY_INVALID ||
                     css_property_shape(css_property_id_of(name)) != CSS_COMPUTED_SHAPE_COLOR),
                   "`%s`: a length-, keyword- or colour-valued property was inherited through the entry that answers TEXT. §7.2's "
                   "inherited value is the parent's COMPUTED value, which for one of these is an ABSOLUTE LENGTH "
                   "carrying the environment fact it derives from — serializing it here to hand it down the tree "
                   "is exactly the drop css_computed_value.h describes, and `css_computed_length` is the entry "
                   "that carries it whole",
                   name);
            parent = css_parent_element(e);
            if (parent == NULL) return cssom_initial_value(name);
            if (cv_holds_text(name)) {
                const char *t = css_computed_style_held(parent, css_property_id_of(name)).text;

                return t != NULL ? css_cv_strdup(t) : NULL;
            }
            e = parent;
            continue;
        case CSS_DEFAULTING_INITIAL:
            free(cascaded);
            return cssom_initial_value(name);
        }
    }
}

static CssComputedValue cv_value(lxb_dom_element_t *el, CssPropertyId id);

static char *css_cv_specified(lxb_dom_element_t *el, const char *name)
{
    lxb_dom_element_t *parent;
    char *out;

    DCHECK(name[0] != '-' || name[1] != '-', "a custom property's value was asked of the walk that knows no registration; "
                                             "core/css/css_custom_property.h answers it");
    if (!cv_holds_text(name)) return cv_specified_walk(el, name);
    /* A held-text property's inherited value is the parent's computed one, so the parent's chain is derived
       first, in tree order. */
    css_computed_style_require_record();
    parent = css_parent_element(el);
    if (parent != NULL) (void)cv_value(parent, css_property_id_of(name));
    out = cv_specified_walk(el, name);
    return out;
}

/* THE ONE PLACE THIS FILE READS A CASCADED VALUE, so §3's substitution is a step of the pipeline rather than a
 * call four sites have to remember. The four reads are the four SHAPES a computed value comes in (text, an
 * absolute length, css-inline-3's line-height union, CSS 2.1 §17.6.1's border-spacing pair) and every one of
 * them feeds core/css/css_defaulting.h next, so this sits exactly between §6 and §7 — which is where
 * css-variables-1 §3 puts it, since substitution happens at computed-value time and the cascaded value is
 * what it operates on.
 *
 * A FAILED SUBSTITUTION ANSWERS `unset`, WHICH IS THE WHOLE FAILURE ARM AND IS NOT A FALL BACK TO THE PARENT.
 * css-variables-1 §2.2 "Guaranteed-Invalid Values" makes such a property "invalid at computed-value time",
 * and css-values-5 — which defines that term in "Appendix A: Arbitrary Substitution Functions" — states the
 * consequence in its own Note: "the property falls back (essentially) to unset behavior, rather than falling
 * back to an earlier value in the cascade the way declarations invalid at parse time do". So the answer is
 * CSS Cascade 5 §7.3.3's keyword, handed to the arm css_defaulting.c already has for it, and the inherited
 * half of that keyword is reached only because the property inherits — never because substitution failed.
 * Returning the text unchanged instead would hand a property grammar a `var(...)` it cannot parse, which is
 * the same wrong answer wearing a value's clothes. */
/* Named residual: the cascaded value is text the declaration's serializer wrote, and every computed value is
   derived by parsing it again, where Chrome hands the cascade the parsed value. Numbers survive the round trip
   because the cascade's declarations are written in the exact number form (lexbor/css/value.h); a value whose
   serialization loses anything else (a colour's channels, an angle's unit, an unknown's spelling) does not.
   The next diff keeps lexbor's typed declaration beside the text for a registry-typed property and has
   css_computed_length read it, the first reader of many. Its absence shows as a computed or used value that
   differs from the declared one where only re-serializing the declaration changes it. */
static char *cv_substituted(lxb_dom_element_t *el, const char *name, char *cascaded)
{
    char *shorthand = NULL;
    const char *original = NULL;
    char *sub, *out;
    bool physical;

    DCHECK(name != NULL && cascaded != NULL, "css-variables-1 §3's substitution step was asked for no property or no value");

    /* css-values-5 "Appendix A: Arbitrary Substitution Functions" / "Substitution in Shorthand Properties" —
       AN APPENDIX, so the titles are the citation and no § is written beside them. THE SECOND HALF OF THE
       PENDING-SUBSTITUTION VALUE, whose first half core/css/css_style_declaration.c wrote at parse time:
       "This value must then be cascaded as normal, and at computed-value time, after substitution, the
       shorthand must be parsed and the longhands must be given their appropriate values at that point."
       (The spec's own curly marks are kept in the quotations here and in css_pending_substitution.h.)
       THE ORDER IS THE STANDARD'S AND IT IS THE WHOLE OF THIS ARM: substitute into the SHORTHAND'S OWN
       original value first, then split what comes back. Splitting first is what parse time could not do, and
       is why the value exists at all.
       THE `unset` ARM IS THE SAME ONE §Invalid Substitution GIVES EVERY OTHER PROPERTY. Its "To replace
       substitution functions in a property prop" has two failure steps — "If result contains the
       guaranteed-invalid value, prop is invalid at computed-value time; return" and "Parse result according
       to prop’s grammar. If this returns failure, prop is invalid at computed-value time; return" — and this
       arm has one for each: a NULL from `css_var_substitute` is the first, and a NULL from
       `css_shorthand_component` is the second, that call BEING the shorthand's grammar. Both answer CSS
       Cascade 5 §7.3.3's `unset`, exactly as a longhand's failed substitution does below.
       AND A SUBSTITUTED CSS-WIDE KEYWORD NEEDS NO ARM HERE, which is worth saying because it looks like one.
       css-values-5 "Invalid Substitution": "If a property value, after property replacement, contains only a
       single CSS-wide keyword (and possibly whitespace/comments), its value is determined as if that keyword
       were its specified value all along" — and `css_shorthand_component` already answers that for every
       shorthand it expands, csscascade-5 §3 "Shorthand Properties" making it a step of the GRAMMAR rather
       than of this file: "If a shorthand is specified as one of the CSS-wide keywords" it "sets all of its
       sub-properties to that keyword, including any that are reset-only sub-properties". Those two halves
       are quoted APART because the standard's bibliography reference to css-values-3 sits between them, and
       the trailing clause is kept because a truncation at `that keyword` is the reading that loses the
       reset-only sub-properties — both MEASURED against the fetched draft, where the sentence occurs once.
       So `margin: var(--missing, inherit)` reaches core/css/css_defaulting.h with `inherit`, which is where
       it is resolved. THE AUDIT REPORTS THE css-values-5 QUOTATION ABOVE AGAINST csscascade5 §7.3.3 — the
       nearest INDEXED anchor, css-values-5 having no corpus row — and that finding is manufactured rather
       than real: see core/css/css_pending_substitution.h, and do not repair it here. */
    if (css_pending_split(cascaded, &shorthand, &original)) {
        sub = css_custom_property_substitute(el, original);
        out = sub != NULL ? css_shorthand_component(shorthand, sub, name, LXB_CSS_NUMBER_FORM_EXACT) : NULL;
        /* The declaration that won is of the other property of css-logical-1 §4's pair: a `padding-inline` gives
           `padding-left` the component of its own longhand. */
        if (out == NULL && sub != NULL && css_logical_group_of(name, &physical) != CSS_LOGICAL_GROUP_NONE)
            out = css_shorthand_component(shorthand, sub, css_logical_partner_of(el, name), LXB_CSS_NUMBER_FORM_EXACT);
        free(sub);
        free(shorthand);
        free(cascaded);
        return out != NULL ? out : css_cv_strdup("unset");
    }

    if (!css_var_references(cascaded)) return cascaded;
    sub = css_custom_property_substitute(el, cascaded);
    free(cascaded);
    /* css-values-5 "Invalid Substitution"'s "Parse result according to prop’s grammar" step: the parse let the `var()`
       through unjudged. A longhand of core/css/css_shorthand.h's grammars is asked there, and one computed as text is
       parsed as its declaration would be, since its readers take the canonical serialization. A row typed by its own
       computed-value rule (a length, a keyword) answers the step in that parse. */
    if (sub != NULL && css_shorthand_validates_longhand(name)) {
        out = css_shorthand_longhand_value(name, sub);
    } else if (sub != NULL && css_computed_models(name) &&
               css_property_shape(css_property_id_of(name)) == CSS_COMPUTED_SHAPE_TEXT) {
        out = cssom_parse_a_css_value_exact(name, sub);
    } else {
        /* A literal below the property's range is outside its grammar, which only a declaration's own parse refuses. */
        if (sub != NULL && cv_trimmed(sub)[0] == '-' && strtod(sub, NULL) < 0.0 && css_computed_models(name) &&
            css_property_range(css_property_id_of(name)) == CSS_RANGE_NON_NEGATIVE) {
            free(sub);
            sub = NULL;
        }
        return sub != NULL ? sub : css_cv_strdup("unset");
    }
    free(sub);
    return out != NULL ? out : css_cv_strdup("unset");
}

/* The effective zoom lengths of `el` are derived at: its own, or 1 while its values are derived as a page reads them. */
static double cv_length_zoom(lxb_dom_element_t *el)
{
    return css_computed_style_unscaled(el) ? 1.0 : css_effective_zoom(el);
}

/* Can a value of `id` hold a length, which the effective zoom scales? */
static bool cv_scales(CssPropertyId id)
{
    switch (css_property_shape(id)) {
    case CSS_COMPUTED_SHAPE_KEYWORD:
    case CSS_COMPUTED_SHAPE_DISPLAY:
    case CSS_COMPUTED_SHAPE_ALIGN:
    case CSS_COMPUTED_SHAPE_COLOR:
    case CSS_COMPUTED_SHAPE_GRID_LINE:
    case CSS_COMPUTED_SHAPE_GRID_AUTO_FLOW:
    case CSS_COMPUTED_SHAPE_ZOOM:
        return false;
    default:
        return true;
    }
}

/* `cascaded` (consumed, NULL for none), or, where it makes `el` inherit a length from a parent of another zoom, the parent's
   value unscaled, to be made absolute at `el`'s own: css-viewport-1 §4 scales an element's lengths by its effective zoom. */
static char *cv_rescaled_inheritance(lxb_dom_element_t *el, const char *name, char *cascaded)
{
    const CssPropertyId id = css_property_id_of(name);
    lxb_dom_element_t *parent;

    if (id == CSS_PROPERTY_INVALID || !cv_scales(id) || (parent = css_parent_element(el)) == NULL ||
        cv_length_zoom(el) == css_effective_zoom(parent) || css_defaulting_of(name, cascaded) != CSS_DEFAULTING_INHERITED)
        return cascaded;
    free(cascaded);
    return css_computed_serialize(parent, id);
}

/* `name`'s cascaded value with its substitution functions replaced, NULL where the cascade has none. OWNED. A value that
   becomes one roll-back keyword (WordPress writes `display: var(--x,revert-layer)`) rolls its own declaration back, and the
   next to win is substituted in turn; each round takes a declaration out, so there are no more rounds than declarations.
   Named residual. Not covered: cssom_cascaded_base and cssom_author_declares, which answer for the declaration that won
   before the roll-back. Next diff builds: both read from css_cascaded_style_rolled_back's cascade. Absence shows as: a
   relative URL a rolled-back declaration uncovers resolving against the other sheet's address. */
static char *css_cv_cascaded(lxb_dom_element_t *el, const char *name)
{
    char *cascaded = cssom_cascaded_value(el, name), *out = NULL;
    CssRollback *replaced = NULL;
    unsigned n = 0;

    while (cascaded != NULL) {
        const bool substitutes = css_var_references(cascaded) || css_pending_is(cascaded);
        CssRollback rollback;

        out = cv_substituted(el, name, cascaded);
        rollback = substitutes ? css_rollback_keyword(cv_trimmed(out)) : CSS_ROLLBACK_NONE;
        if (rollback == CSS_ROLLBACK_NONE) break;
        free(out);
        out = NULL;
        replaced = lexbor_realloc(replaced, (n + 1) * sizeof *replaced);
        CHECK(replaced != NULL, "css: OOM listing the roll-backs a property's substitutions made");
        replaced[n++] = rollback;
        cascaded = cssom_cascaded_rolled_back(el, name, replaced, n);
    }
    free(replaced);
    return cv_rescaled_inheritance(el, name, out);
}

/* ---- CSS Display §2.7 and §2.8's computed value ----------------------------------------------------------- */

/* The element's BOX PARENT's computed `display`: the nearest ancestor element whose computed value is not
   `contents`, since css-display-3 §2.5 "Box Generation: the none and contents keywords" makes a `contents`
   element generate no box and a flex item's container is the first ancestor past it. Each ancestor's value is
   its computed-style record's, derived once per job, so the walk costs a lookup per ancestor. Computed rather
   than specified is also the stricter answer: §2.8's root `contents` reads `block`, and an Appendix B
   `contents` that computes to `none` stops the walk as the no-box ancestor it is. */
bool css_box_parent_display(const lxb_dom_node_t *n, CssDisplay *out)
{
    const lxb_dom_node_t *p;

    DCHECK(n != NULL && out != NULL, "a box parent's `display` was asked of no node or into nowhere");
    for (p = cv_tree_parent(n); p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT; p = flat_tree_parent(p)) {
        CssDisplay v = css_computed_display(lxb_dom_interface_element((lxb_dom_node_t *)p));

        if (!css_display_is_box(v, CSS_KEYWORD_CONTENTS)) { *out = v; return true; }
    }
    return false;
}

/* The same walk inside a derivation of `display`, whose entry derived every ancestor's first, so each ancestor
   is read held rather than asked. */
static bool cv_box_parent_display_held(const lxb_dom_node_t *n, CssDisplay *out)
{
    const lxb_dom_node_t *p;

    for (p = cv_tree_parent(n); p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT; p = flat_tree_parent(p)) {
        CssDisplay v = css_computed_style_held(lxb_dom_interface_element((lxb_dom_node_t *)p),
                                               CSS_PROPERTY_DISPLAY).display;

        if (!css_display_is_box(v, CSS_KEYWORD_CONTENTS)) { *out = v; return true; }
    }
    return false;
}

/* css-flexbox-1's and css-grid-1's containers: a box whose inner display type is `flex` or `grid`, whatever its
   outer type or spelling. */
static bool display_is_flex_or_grid_container(CssDisplay d)
{
    return (css_display_is_flex(d) || (d.kind == CSS_DISPLAY_PAIR && d.inner == CSS_KEYWORD_GRID));
}

/* ONE ELEMENT'S LOCAL NAME, compared EXACTLY. An HTML element's local name is lower case for every element a
   parser in this engine produces, and `createElementNS` is the one route that can give an HTML-namespace
   element an upper-case one — which does not make it that HTML element, because HTML defines its elements BY
   local name and `IMG` is not `img`. So the compare is a byte compare and not a case fold, which is also the
   idiom core/css/css_presentational_hints.c already tests a tag with. AN ASSERT HERE WOULD BE A PAGE-HELD
   ABORT SWITCH and is deliberately absent: a page chooses the name, so a spelling this predicate does not
   recognise is INPUT and its answer is the not-a-member arm. */
static bool cv_local_name_is(lxb_dom_element_t *el, const char *name)
{
    size_t len = 0, k = strlen(name);
    const lxb_char_t *tag = lxb_dom_element_local_name(pseudo_element_restyled_of(el), &len);

    DCHECK(tag != NULL, "an element in the tree has no local name — every element a parser or a `createElement` "
                        "produces is interned with one, so this is a node built by neither");
    return len == k && memcmp(tag, name, k) == 0;
}

/* css-display-3 §2.5 "Box Generation: the none and contents keywords"' LAST SENTENCE, WHICH IS A COMPUTED-VALUE
   RULE AND NOT A LAYOUT ONE: "This value computes to display: none on replaced elements and other elements whose
   rendering is not entirely controlled by CSS; see Appendix B: Effects of display: contents on Unusual Elements for
   details." It therefore belongs HERE, beside css-display-3 §2.7's blockification and css-display-3 §2.8's root
   rule, and not at any of the walks that meet a `contents` child — those walks read the COMPUTED value, so once
   this runs they see `none` and every one of them already answers `none` correctly without a second arm. WHY THIS
   IS NOT THE SPLICE AND MUST NOT WAIT FOR IT. css-display-3 §2.5's OTHER sentence — "the element must be treated as
   if it had been replaced in the element tree by its contents" — is a BOX-TREE construction step that
   core/layout/block_flow.c, line_box.c, flex_item.c and table_box.c each name as absent. The two are independent in
   one direction only: this rule REMOVES elements from the splice's population and is correct alone, while the
   splice alone is WRONG for every element named below — a `<select style="display:contents">` would render its
   `<option>`s, a `<canvas style="display:contents">` its fallback content, and a `<textarea
   style="display:contents">` its text, where a browser shows nothing. So this lands FIRST. IT IS A NORMATIVE RULE
   OVER A NON-NORMATIVE POPULATION, which is the whole of why the lists are transcribed rather than derived.
   css-display-3 §2.5's sentence is in the specification's body, and Appendix B opens by calling itself currently
   non-normative. So the OBLIGATION is settled and the MEMBERSHIP carries the appendix's own hedge, and a member
   moving is a fact to re-fetch rather than one to re-reason. APPENDIX B'S HTML LIST HAS BEEN IN THIS TREE BEFORE
   AND WAS CORRECTLY DELETED, which is recorded at core/layout/replaced_element.h, core/css/css_property_applies.h
   and core/css/css_property_applies.c: it stood there as `css_element_may_be_replaced`, a stand-in for the
   REPLACED ELEMENT of CSS 2.1 §3.1, and it is the wrong list for that question in both directions — it carries
   `br`, `wbr`,
   `meter`, `progress`, `select` and `textarea`, which HTML §15.4 "Replaced elements" does not name, and it calls
   every `img` replaced, which HTML §15.4.2's third rule contradicts. Those three sites say the list "is not kept
   beside it" because a superset predicate is the fallback a caller reaches for when the real one crashes, and all
   three stay exactly true: they are about the REPLACED-ELEMENT question, and css_property_applies.h says in its own
   words that "Appendix B's list is drawn up for `display: contents`" — which is this question and no other. A
   reader who finds those notes and this list together is looking at one list serving the purpose it was written for
   and at the deletion of the same list serving a purpose it was not. IT MUST NOT BE REACHED FOR AGAIN AS A
   REPLACED-ELEMENT TEST, and `replaced_element_of` is what answers that. NO INSTRUMENT HERE CAN CHECK A QUOTATION
   OF APPENDIX B, AND THE LISTS BELOW ARE PASTED FOR THAT REASON RATHER THAN PARAPHRASED. The committed index for
   this standard (engine/specindex/cssdisplay3.json) holds its SIXTEEN NUMBERED SECTIONS and no appendix, so a run
   quoted from Appendix B reaches the citation audit with the nearest NUMBERED section as its subject and is
   compared against text that cannot contain it — which is why the appendix's own opening sentence is stated as
   prose above instead of in quotation marks. Every list below is therefore verified by FETCHING, against the
   document engine/specindex/cssdisplay3.json names in its own `base` field, and a reader re-deriving one spends a
   `curl` rather than a grep. */
static bool display_contents_computes_to_none(lxb_dom_element_t *el)
{
    /* Appendix B's HTML arm, transcribed from the draft's own `<dt>` run — SIXTEEN names sharing one
       definition, "display: contents computes to display: none." The appendix's THREE OTHER HTML arms are all
       the not-a-member answer and are why this list is not "form controls" or "replaced elements": `legend`
       "reacts to display: contents normally", `button`, `details` and `fieldset` "don't have any special
       behavior; display: contents simply removes their principal box, and their contents render as normal",
       and "any other HTML element" behaves as normal. So a `<button style="display:contents">` RENDERS ITS
       TEXT — it is a form control and it is not here, which is the one case an intuition about form controls
       gets backwards, and css-display-3 §2.5's own Note ("Replaced elements and form controls are treated
       specially") is the sentence that invites the intuition while deferring the population to this
       appendix. */
    static const char *const HTML_NONE[] = {
        "br", "wbr", "meter", "progress", "canvas", "embed", "object", "audio",
        "iframe", "img", "video", "frame", "frameset", "input", "textarea", "select",
    };
    /* Appendix B's SVG arm has the OPPOSITE DEFAULT to its HTML one — "any other SVG elements" computes to
       `none` — so this is the list of elements `contents` behaves NORMALLY on and everything else in the
       namespace is suppressed. It is three of the appendix's rows, and each is a CLOSED list the SVG 2 draft
       states rather than a shape reasoned out here:
         - "All other SVG container elements that are also renderable elements" — SVG 2's `container element` is
           "`a`, `clipPath`, `defs`, `g`, `marker`, `mask`, `pattern`, `svg`, `switch` and `symbol`" and its
           `renderable element` is "`a`, `circle`, `ellipse`, `foreignObject`, `g`, `image`, `line`, `path`,
           `polygon`, `polyline`, `rect`, `svg`, `switch`, `text`, `textPath`, `tspan` and `use`", so the
           intersection is `a`, `g`, `svg` and `switch`. `svg` is answered by the arm below it instead.
         - "SVG text content child elements" — SVG 2: "In SVG the text content child elements are: `textPath`
           and `tspan`."
         - `use`.
       `text` IS NOT ONE OF THEM AND THAT IS THE MEMBERSHIP MOST LIKELY TO BE GOT WRONG, because it is
       renderable and reads as a container: SVG 2's container list does not carry it, so it falls to "any other
       SVG elements" and computes to `none` — which is exactly what the appendix's own prose then says, "for
       that reason, display: contents on text prevents the entire text element from being rendered". The list
       and the prose AGREE, and a reader who reads only the prose will believe they contradict each other.
       `foreignObject` is the mirror of it: renderable, not a container, so `none`.
       A NAMED RESIDUAL, AND IT IS THE ONE ROW THAT IS NOT A TAG TEST. SVG 2 adds `symbol` to the renderable
       elements only "that is the instance root of a use-element shadow tree", so a `symbol` inside such a tree
       is container-and-renderable and hoists while every other `symbol` is a never-rendered container the
       appendix says "cannot be un-boxed". WHAT IS NOT COVERED: this list has no `symbol`, so every `symbol`
       computes to `none`. That is CORRECT for this engine and narrower than SVG 2, because no use-element
       shadow tree is built here at all. WHAT THE NEXT DIFF BUILDS: SVG 2's `use` element shadow tree, and then
       a `symbol` row conditioned on being its instance root rather than on its name. HOW ITS ABSENCE WOULD
       SHOW: a document whose `<use>` references a `<symbol style="display:contents">` renders nothing where a
       user agent renders the symbol's children hoisted into the instance. */
    static const char *const SVG_NORMAL[] = { "a", "g", "switch", "textPath", "tspan", "use" };
    const lxb_dom_node_t *n = lxb_dom_interface_node(pseudo_element_restyled_of(el));
    unsigned i;

    switch (n->ns) {
    case LXB_NS_HTML:
        for (i = 0; i < sizeof HTML_NONE / sizeof HTML_NONE[0]; i++)
            if (cv_local_name_is(el, HTML_NONE[i])) return true;
        return false;
    /* "For all MathML elements, display: contents computes to display: none." No arm and no exception. */
    case LXB_NS_MATH:
        return true;
    case LXB_NS_SVG:
        /* "An svg element that has CSS box layout (this includes all svg whose parent is an HTML element, as
           well as document root elements)" computes to `none`. THE WORD IS "INCLUDES", SO THE PARENTHETICAL IS
           NOT A CLOSED LIST, and what this reads is its complement: an `svg` whose parent is ITSELF an SVG
           element is a nested one, which is container-and-renderable and therefore hoists. Every other parent
           — an HTML element, a MathML element, the Document — leaves the element with CSS box layout. */
        if (cv_local_name_is(el, "svg")) {
            const lxb_dom_node_t *p = flat_tree_parent(n);

            return !(p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT && p->ns == LXB_NS_SVG);
        }
        for (i = 0; i < sizeof SVG_NORMAL / sizeof SVG_NORMAL[0]; i++)
            if (cv_local_name_is(el, SVG_NORMAL[i])) return false;
        return true;
    default:
        /* NEITHER APPENDIX B NOR css-display-3 §2.5 REACHES AN ELEMENT IN ANY OTHER NAMESPACE, and the answer
           is derived from css-display-3 §2.5's normative sentence rather than from the appendix's silence: the
           rule is stated over "replaced elements and other elements whose rendering is not entirely
           controlled by CSS", and an element of an XML vocabulary this engine gives no rendering of its own
           is rendered by CSS alone. So `contents` behaves normally, which is also what the appendix's own
           HTML default is. */
        return false;
    }
}

/* §2.7's and §2.8's computed `display` over a SPECIFIED one, with the two blockifiers the OUT-OF-FLOW
   properties supply taken as an argument rather than read here. It is one function and two callers because
   CSS 2.1 §10.3.7 "Absolutely positioned, non-replaced elements" needs the SAME rule with exactly those two
   turned off: its static position is stated over "a hypothetical box that would have been the first box of
   the element if its specified `position` value had been `static` and its specified `float` had been `none`",
   and its own Note says what that costs — "note that due to the rules in section 9.7, this hypothetical
   calculation might require also assuming a different computed value for `display`". A second copy of §2.7's
   map for the hypothetical box would be one blockification rule with two implementations, free to disagree
   about `inline-table` or about a keyword one of them gained. */
static CssDisplay display_blockified_if(lxb_dom_element_t *el, CssDisplay d, bool out_of_flow)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(el);
    bool root = css_is_root_element(n), blockify;
    CssDisplay pd;

    /* css-display-3 §2.5's LAST SENTENCE, ASKED BEFORE css-display-3 §2.8's ROOT RULE, AND THE ORDER IS A READING
       RATHER THAN A DEDUCTION. The two disagree about exactly one element: a `contents` DOCUMENT ROOT that Appendix
       B suppresses, which css-display-3 §2.8 would make `block`. Appendix B's `svg` row is the text that addresses
       the interaction — its parenthetical names "document root elements" by name, and it only says anything at all
       if it wins — so it is read as the specific rule and css-display-3 §2.8's as the general one. THE OTHER
       READING IS AVAILABLE AND ITS GROUND IS THAT css-display-3 §2.8 IS NORMATIVE WHILE APPENDIX B OPENS
       "(currently) non-normative": on that reading a root `<svg style="display:contents">` or `<math
       style="display:contents">` computes `block` instead of `none`. Neither is reachable from an HTML parse, whose
       root is always `<html>` — an HTML element in none of the appendix's arms, so `<html>` takes
       css-display-3 §2.8's rule either way and the ordering is observable only in a document built some other
       way. */
    if (css_display_is_box(d, CSS_KEYWORD_CONTENTS) && display_contents_computes_to_none(el)) {
        d.keyword = CSS_KEYWORD_NONE;
        return d;
    }
    /* §2.8: "Additionally, a display of contents computes to block on the root element." */
    if (root && css_display_is_box(d, CSS_KEYWORD_CONTENTS)) {
        bool ok = css_display_parse("block", &d);

        DCHECK(ok, "css-display-3 §2.1's `block` does not parse as a display value");
        return d;
    }
    /* §2.8's root rule, and the three computed-value fixups §2.7 lists that the TREE decides: "Absolute
       positioning or floating an element blockifies the box's display type" and "A parent with a grid or flex
       display value blockifies the box's display type". The first two are the caller's `out_of_flow`; the
       third is a fact about the PARENT and survives the hypothetical, because §10.3.7 hypothesises only this
       element's own `position` and `float`. */
    blockify = root || out_of_flow || (cv_box_parent_display_held(n, &pd) && display_is_flex_or_grid_container(pd));
    return blockify ? css_display_blockify(d) : d;
}

bool css_marker_is_outside(lxb_dom_element_t *list_item)
{
    CssDisplay d = css_computed_display(list_item);

    /* css-lists-3 §3.5: "If the list item is an inline box: this value is equivalent to inside." */
    return d.kind == CSS_DISPLAY_PAIR && d.outer == CSS_KEYWORD_BLOCK &&
           !css_computed_keyword_is(list_item, "list-style-position", CSS_KEYWORD_INSIDE);
}

/* css-display-3 §2's value of `display` on `el` before §2.5's, §2.7's and §2.8's computed-value rules, with CSS
   Cascade §7's defaulting applied. A declaration outside §2's grammar — only a substitution can hand one — is
   invalid at computed-value time (css-values-5 "Resolving in Properties") and defaults as `unset`, which for this
   non-inherited property is the initial value; `inherit` takes the parent's computed value whole. */
static CssDisplay cv_display_specified(lxb_dom_element_t *el)
{
    CssDisplay d = { CSS_DISPLAY_BOX, CSS_KEYWORD_INVALID, CSS_KEYWORD_INVALID, false, false, CSS_KEYWORD_NONE };
    const PseudoElement *pe = pseudo_element_from(el);
    CssDefaulting defaulting;
    char *cascaded;
    bool ok;

    /* `display` does not apply to a ::marker (css-lists-3 §3.1.1), whose box Chrome 159 computes from its position. */
    if (pe != NULL && pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER) {
        ok = css_display_parse(css_marker_is_outside(pe->originating) ? "inline-block" : "inline", &d);
        DCHECK(ok, "a ::marker's `display` does not parse");
        return d;
    }
    cascaded = css_cv_cascaded(el, "display");
    defaulting = css_defaulting_of("display", cascaded);
    if (defaulting == CSS_DEFAULTING_DECLARED) {
        ok = css_display_parse(cascaded, &d);
        free(cascaded);
        if (ok) return d;
        defaulting = css_defaulting_of("display", "unset");
    } else {
        free(cascaded);
    }
    if (defaulting == CSS_DEFAULTING_INHERITED) {
        lxb_dom_element_t *parent = css_parent_element(el);

        if (parent != NULL) return css_computed_style_held(parent, CSS_PROPERTY_DISPLAY).display;
    }
    /* css-display-3 §2's `Initial: inline`. */
    return css_display_pair(CSS_KEYWORD_INLINE, CSS_KEYWORD_FLOW, false);
}

/* Chrome 159.0.8154.112 makes a `-webkit-box` that stacks its children and clamps its lines a block container, so its text
   is no anonymous item and its lines can be counted (css-overflow-4 §5.1 "Limiting Visible Lines: the line-clamp shorthand
   property"'s legacy form). */
static CssDisplay cv_line_clamped(lxb_dom_element_t *el, CssDisplay d)
{
    char *clamp;

    if (d.kind != CSS_DISPLAY_PAIR || d.inner != CSS_KEYWORD_WEBKIT_BOX ||
        !css_computed_keyword_is(el, "-webkit-box-orient", CSS_KEYWORD_VERTICAL))
        return d;
    clamp = css_computed_value(el, "-webkit-line-clamp");
    if (strcmp(clamp, "none") != 0) {
        d = css_display_pair(d.outer, CSS_KEYWORD_FLOW_ROOT, d.list_item);
        d.line_clamp = true;
    }
    free(clamp);
    return d;
}

static CssDisplay cv_display(lxb_dom_element_t *el)
{
    bool out_of_flow;
    char *f;

    css_cv_modelled(el, "display");
    f = css_computed_value(el, "float");
    out_of_flow = f != NULL && strcmp(f, "none") != 0;
    free(f);
    if (!out_of_flow) {
        CssKeyword p = css_computed_keyword(el, "position");

        out_of_flow = p == CSS_KEYWORD_ABSOLUTE || p == CSS_KEYWORD_FIXED;
    }
    return cv_line_clamped(el, display_blockified_if(el, cv_display_specified(el), out_of_flow));
}

/* The value itself, which getComputedStyle serializes. */
static CssDisplay cv_display_of(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "a computed `display` was asked of no element");
    return cv_value(el, CSS_PROPERTY_DISPLAY).display;
}

/* Whether `el` is a control whose box is its own whatever container its `display` names: a checkbox and a radio button are
   no such control, since their content under `appearance: none` is what the author generates in it. */
static bool cv_control_owns_its_box(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(pseudo_element_restyled_of(el));
    HtmlInputState st;

    if (n->ns != LXB_NS_HTML) return false;
    if (n->local_name == LXB_TAG_SELECT || n->local_name == LXB_TAG_TEXTAREA) return true;
    if (n->local_name != LXB_TAG_INPUT) return false;
    st = html_form_input_state(n);
    return st != INPUT_STATE_CHECKBOX && st != INPUT_STATE_RADIO;
}

CssDisplay css_computed_display(lxb_dom_element_t *el)
{
    CssDisplay d = cv_display_of(el);

    if ((css_display_is_flex(d) || (d.kind == CSS_DISPLAY_PAIR && d.inner == CSS_KEYWORD_GRID)) &&
        cv_control_owns_its_box(el))
        return css_display_pair(d.outer, CSS_KEYWORD_FLOW_ROOT, d.list_item);
    return d;
}

bool css_computed_display_is(lxb_dom_element_t *el, CssKeyword k)
{
    return css_display_spells(css_computed_display(el), k);
}

/* ---- css-align-3's six alignment properties ---------------------------------------------------------------- */

/* The property's SPECIFIED value: CSS Cascade §7's defaulting and the grammar. A declaration outside the
   grammar, which only a substitution can hand over, is invalid at computed-value time and defaults as `unset`;
   none of the six is inherited, so that is the initial value. */
static CssAlign cv_align_specified(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *name = css_property_name(id);
    char *cascaded = css_cv_cascaded(el, name);
    CssDefaulting defaulting = css_defaulting_of(name, cascaded);
    CssAlign a;
    bool ok;

    if (defaulting == CSS_DEFAULTING_DECLARED) {
        ok = css_align_parse(id, cascaded, &a);
        free(cascaded);
        if (ok) return a;
        defaulting = css_defaulting_of(name, "unset");
    } else {
        free(cascaded);
    }
    if (defaulting == CSS_DEFAULTING_INHERITED) {
        lxb_dom_element_t *parent = css_parent_element(el);

        if (parent != NULL) return css_computed_style_held(parent, id).align;
    }
    cascaded = cssom_initial_value(name);
    DCHECKF(cascaded != NULL, "`%s`: §7.1 produced no initial value for a css-align-3 property", name);
    ok = cascaded != NULL && css_align_parse(id, cascaded, &a);
    free(cascaded);
    DCHECKF(ok, "`%s`: the initial value fails the property's own css-align-3 grammar", name);
    return a;
}

/* The computed value: the specified one, except css-align-3 §7.1's `legacy` alone: "if the inherited value of
   justify-items includes the legacy keyword, this value computes to the inherited value; otherwise it computes
   to normal". */
static CssAlign cv_align(lxb_dom_element_t *el, CssPropertyId id)
{
    CssAlign a;
    lxb_dom_element_t *parent;

    css_cv_modelled(el, css_property_name(id));
    a = cv_align_specified(el, id);
    if (id != CSS_PROPERTY_JUSTIFY_ITEMS || a.value != CSS_KEYWORD_LEGACY) return a;
    parent = css_parent_element(el);
    if (parent != NULL) {
        CssAlign inherited = css_computed_style_held(parent, CSS_PROPERTY_JUSTIFY_ITEMS).align;

        if (inherited.legacy) return inherited;
    }
    a.value = CSS_KEYWORD_NORMAL;
    return a;
}

CssAlign css_computed_align_by(lxb_dom_element_t *el, CssPropertyId id)
{
    DCHECKF(css_property_shape(id) == CSS_COMPUTED_SHAPE_ALIGN,
            "`%s`: css_computed_align was asked for a property that is none of css-align-3's six", css_property_name(id));
    return cv_value(el, id).align;
}

CssDisplay css_hypothetical_static_display(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent;
    CssDisplay d;

    DCHECK(el != NULL, "CSS 2.1 §10.3.7's hypothetical `display` was asked for with no element");
    /* The hypothesis reads the same held ancestors a derivation of `display` does. */
    css_computed_style_require_record();
    parent = css_parent_element(el);
    if (parent != NULL) (void)cv_value(parent, CSS_PROPERTY_DISPLAY);
    d = display_blockified_if(el, cv_display_specified(el), false);
    return d;
}

/* ---- the BOX-MODEL LENGTHS' computed value ---------------------------------------------------------------- */

/* The realm the element's own document is styled under (core/dom/document.h's document_style_realm_of), or NULL — which is what a relative unit
   absolutizes against, and it is the ELEMENT's and never the running flow's: an iframe's initial containing
   block is 300 CSS pixels wide and the top-level traversable's is 1280, so a `50vw` in one document is a
   different number from a `50vw` in the other and a remembered realm would answer both with whichever asked
   first (CLAUDE.md §per-realm). NULL is a real answer — a DOMParser document is presented by nothing — and it
   is css_length.h's arms that crash on it, because only a relative unit needs it. */
static JSContext *css_cv_realm(lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(el);

    DCHECK(n->owner_document != NULL,
           "a computed value was derived for an element whose node has no owner document — every node this "
           "engine mints belongs to the document that created it");
    if (n->owner_document == NULL) return NULL;
    return document_style_realm_of(lxb_dom_interface_node(n->owner_document));
}

/* A computed value that IS an absolute length, with every other arm's field left in the one state a reader of
   the wrong arm would have to be reading by mistake. */
static CssLength css_cv_px(CssPx px)
{
    CssLength out = { CSS_LENGTH_ABSOLUTE, css_px(0.0), 0.0, CSS_KEYWORD_INVALID };

    out.px = px;
    return out;
}

/* ---- css-values-4 §6.1.1's `em` and `rem`, ANSWERED FROM THE TREE ------------------------------------------ */

/* THE ELEMENT'S OWN COMPUTED `font-size`, which css-fonts-4 §2.5's `Computed value:` line makes an absolute
   length and nothing else. Three arms inside this file multiply by it — §6.1.1's `lh`, css-inline-3 §5.1's
   percentage at computed-value time and §9's number at used-value time — and all three mean THIS element's,
   never its parent's, because the walk that redirects to a parent is decided from the PROPERTY by the two
   predicates below and never from the element.
   IT WAS A STATIC AND IS NOW AN ENTRY, AND THE DERIVATION IS UNCHANGED — the same read, the same assert, the
   same one line. What changed is that a FOURTH consumer arrived from outside this file: css-values-4 §6.1.1
   defines the `em` as this number, and core/paint/display_list.h's glyph mark carries an em because the face
   must be told what one is worth in the destination's pixels. A painter that read `font-size` for itself
   would be a second spelling of the assert below, free to answer for an element whose computed value is not
   an absolute length — which is exactly the shape the three entries beneath this one exist to prevent. */
CssPx css_font_size_px(lxb_dom_element_t *el)
{
    CssLength len = css_computed_length(el, "font-size");

    DCHECK(len.kind == CSS_LENGTH_ABSOLUTE,
           "an element's own computed `font-size` came back as something other than an ABSOLUTE LENGTH, which "
           "css-fonts-4 §2.5's `Computed value:` line admits nothing else than");
    return len.px;
}

/* THE PARENT'S COMPUTED `font-size`, which is FOUR spec sentences and one walk. CSS Cascade §7.2 Inheritance
   makes it the inherited value; css-fonts-4 §2.5's `Percentages:` line makes it what a percentage font size
   refers to; §2.5's `<relative-size>` makes it what `larger` and `smaller` are relative to; and css-values-4
   §6.1.1's font-affecting rule makes it what an `em` inside a font-affecting property resolves against. Asking
   it four ways would be four chances to disagree about the base case, which all four state identically:
   §7.2's "for the root element, which has no parent element, the inherited value is the initial value of the
   property" and §6.1.1's "the computed metrics corresponding to the initial values of the font and line-height
   properties, if the element has no parent" are the same number, and §2.5's `Initial:` line names it. */
static CssPx css_cv_parent_font_size(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = css_parent_element(el);
    CssLength len;

    if (parent == NULL) return css_default_font_size(css_cv_realm(el));
    len = css_computed_length(parent, "font-size");
    DCHECK(len.kind == CSS_LENGTH_ABSOLUTE,
           "a parent element's computed `font-size` came back as something other than an ABSOLUTE LENGTH. "
           "css-fonts-4 §2.5 (Font size: the font-size property) states its `Computed value:` line as `an "
           "absolute length` and admits nothing else past the computed value — a percentage refers to the "
           "parent's size and is resolved there, and every keyword is a table entry or a ratio — so this is "
           "the entry below having left an arm unresolved");
    return len.px;
}

/* The same number at `el`'s own zoom, read inside the derivation of its `font-size`, whose ask derived every ancestor's
   first (css_computed_length), so the parent is read held rather than asked. */
static CssPx cv_held_parent_font_size(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = css_parent_element(el);
    CssLength len;

    if (parent == NULL) return css_px_scale(css_default_font_size(css_cv_realm(el)), cv_length_zoom(el));
    len = css_computed_style_held(parent, CSS_PROPERTY_FONT_SIZE).length;
    DCHECK(len.kind == CSS_LENGTH_ABSOLUTE,
           "a parent element's held `font-size` is not an ABSOLUTE LENGTH, which css-fonts-4 §2.5's `Computed "
           "value:` line admits nothing else than");
    if (cv_length_zoom(el) == css_effective_zoom(parent)) return len.px;
    return css_px_scale(len.px, cv_length_zoom(el) / css_effective_zoom(parent));
}

/* THE ROOT ELEMENT of this element's document — DOM §4.2.1 "Document tree"'s document element, which is what
   CSS calls the root
   element and what §6.1.1's `rem` is measured on. NULL is a real answer and the spec states its arm: "when
   specified in a document with no root element, the root font-relative lengths are resolved assuming the
   initial values of the font and line-height properties." */
static lxb_dom_node_t *css_cv_root_element(lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(el);

    lxb_dom_node_t *root;

    if (n->owner_document == NULL) return NULL;
    root = document_document_element_of(lxb_dom_interface_node(n->owner_document));
    /* The root under other animation declarations is the root of its own lengths. */
    return root == lxb_dom_interface_node(pseudo_element_restyled_of(el)) ? lxb_dom_interface_node(el) : root;
}

/* WHICH OF A GLYPH'S TWO ADVANCES IS ITS ADVANCE MEASURE ON THIS ELEMENT — the one question css-values-4
   §6.1.1 "Font-relative Lengths: the em, rem, ex, rex, cap, rcap, ch, rch, ic, ric, lh, rlh units" makes BOTH
   `ch` and `ic` ask, and it is asked here because this is the layer that holds the element. §6.1.1 defines the
   advance measure of a glyph as "its advance width or height, WHICHEVER IS IN THE INLINE AXIS of the element"
   and notes that it "depends on writing-mode AND TEXT-ORIENTATION as well as font settings, text-transform,
   and any other properties that affect glyph selection or orientation".
   BOTH UNITS ASK IT, AND THAT IS A CHANGE FROM ANSWERING `ic` WITHOUT ASKING. `ic` is "the used advance
   measure of the '水' … glyph" — the same direction-selected quantity — so a resolution that skipped the
   question for one unit and made it for the other was one capability wearing two names. It was not visible as
   a wrong number because §6.1.1's assumed ideographic advance measure is 1em in EITHER direction, and it STILL
   is for the face this engine ships — which has no glyph for U+6C34 and no 'vmtx' at all, so both directions
   take the assumption. That is a property of ONE FACE and not of the question: any face carrying the glyph and
   vertical metrics answers the two directions differently, and this resolution is what makes that difference
   reachable at all. So the crash below is now reached by `ic` too, which is the point.
   THE ANSWER IS NOT THE INLINE AXIS. `horizontal-tb` puts the inline axis on the horizontal, so the advance is
   the glyph's HORIZONTAL one; `sideways-rl` and `sideways-lr` are vertical modes in which text is never
   typeset upright, so the glyph is rotated a quarter turn and the distance it advances DOWN the line is still
   its horizontal advance — §6.1.1's general case, the same answer for a different reason. Only `vertical-rl`
   and `vertical-lr` can be set upright, where the vertical advance is the one, and which of the two they take
   is `text-orientation`, which this resolution does not yet read, so that arm crashes.
   IT TAKES THE CODEPOINT BECAUSE THE ANSWER IS PER CHARACTER AND NOT PER ELEMENT, which is not a
   generalisation made in advance: css-writing-modes-4 §5.1 "Orienting Text: the text-orientation property"
   gives the property an `Initial:` line of `mixed`, and §5.1.2 "Mixed Vertical Orientations" says that under
   it "the UA must determine the orientation of EACH TYPOGRAPHIC CHARACTER UNIT by its Vertical_Orientation
   property: typesetting it upright if its orientation property is U, Tu, or Tr; or typesetting it sideways
   (90° clockwise from horizontal) if its orientation property is R" [UAX50]. So the initial value alone makes
   one element hold both answers at once, and a per-element signature could not carry that.
   THE ELEMENT IS THE ONE THE UNIT IS USED ON and not the one whose METRICS are borrowed. §6.1.1's
   font-affecting clause redirects a unit inside a font-affecting property to "the computed METRICS of the
   parent element", and an orientation is not a metric — it is how the box the advance is measured along is
   laid out, which the section names as the element's own. `el` is NULL for §6.1.1's no-root-element case,
   where the initial values apply and `writing-mode`'s initial value is `horizontal-tb`. */
static FontMetricsAdvanceDirection css_cv_advance_direction_in(CssKeyword wm, uint32_t codepoint)
{
    bool upright_possible;

    DCHECK(codepoint <= 0x10FFFF && !(codepoint >= 0xD800 && codepoint <= 0xDFFF),
           "css-values-4 §6.1.1's advance measure was resolved for something that is not a Unicode scalar "
           "value — a surrogate code point or one past U+10FFFF. css-writing-modes-4 §5.1.2 \"Mixed Vertical "
           "Orientations\" keys the orientation on [UAX50]'s Vertical_Orientation property, which is defined "
           "over scalar values, so a lone surrogate here is a caller that split a string between its halves "
           "rather than a character whose orientation is merely unknown");
    upright_possible = wm == CSS_KEYWORD_VERTICAL_RL || wm == CSS_KEYWORD_VERTICAL_LR;
    if (upright_possible)
        DFAIL("css-values-4 §6.1.1's advance measure — the `ch` or `ic` unit — was resolved on an element "
              "whose computed `writing-mode` is `vertical-rl` or `vertical-lr`, which are the two modes in "
              "which text CAN be typeset upright, and whether it IS decides WHICH of the glyph's two advances "
              "is the advance measure. §6.1.1 names the deciding property outright: the `ch` unit falls back "
              "\"to 1em when it would be typeset upright (i.e. writing-mode is vertical-rl or vertical-lr and "
              "TEXT-ORIENTATION IS UPRIGHT)\", against 0.5em otherwise — the assumed \"0\" glyph being \"0.5em "
              "wide by 1em tall\". css-writing-modes-4 §5.1 \"Orienting Text: the text-orientation property\" "
              "is core/css/css_property_id.h's KEYWORD row `text-orientation`; this resolution and "
              "CssFontAdvanceBasis do not read it yet. `sideways` and `mixed`-when-sideways take the "
              "HORIZONTAL advance and not a rotated vertical one — css-writing-modes-4 §5.1.1 \"Vertical "
              "Typesetting and Font Features\" defines sideways typesetting as character units \"typeset as a "
              "run rotated 90° clockwise from their upright orientation, USING HORIZONTAL METRICS and "
              "composition\" — so two of the three values resolve to a row this file's callee already holds. "
              "`upright` is the third and needs the vertical one. `mixed` is the INITIAL value and is the "
              "reason this function takes a codepoint: §5.1.2 \"Mixed Vertical Orientations\" makes it a "
              "per-character answer off [UAX50]'s Vertical_Orientation property — upright for U, Tu and Tr, "
              "sideways for R — so building this arm is that property's data table as well as reading the row, "
              "and the crash is here rather than at the callee because the callee is handed the RESOLVED "
              "direction and has no element to resolve one from");
    return FONT_METRICS_ADVANCE_HORIZONTAL;
}

/* The same over `el`'s computed `writing-mode`; NULL takes its initial `horizontal-tb`. */
static FontMetricsAdvanceDirection css_cv_advance_direction(lxb_dom_element_t *el, uint32_t codepoint)
{
    return css_cv_advance_direction_in(el == NULL ? CSS_KEYWORD_HORIZONTAL_TB
                                                  : css_computed_keyword(el, "writing-mode"),
                                       codepoint);
}

/* IS THIS UNIT MEASURED ON THE ROOT ELEMENT — one of the two questions §6.1.1 splits its twelve units by, and
   the only one that is a property of the unit's NAME rather than of the element. §6.1.1 defines each
   `r`-prefixed unit as "the value of the <unit> unit on the root element", so the answer selects which font
   size the ratio below is a multiple of and, for `ch` and `ic`, which element's writing mode decides the
   orientation the advance measure is taken in. */
static bool css_cv_metric_is_root(CssFontMetric which)
{
    return which == CSS_FONT_METRIC_REM || which == CSS_FONT_METRIC_REX ||
           which == CSS_FONT_METRIC_RCH || which == CSS_FONT_METRIC_RIC ||
           which == CSS_FONT_METRIC_RCAP || which == CSS_FONT_METRIC_RLH;
}

/* ONE ELEMENT'S COMPUTED `line-height` AS AN ABSOLUTE LENGTH — css-values-4 §6.1.1's `lh` in its own words,
   "the computed value of the line-height property of the element on which it is used, CONVERTING NORMAL to an
   absolute length by using only the metrics of the first available font". The three shapes css-inline-3 §5.1
   admits become one number here and nowhere else, so `1lh` and `getComputedStyle(el).lineHeight` cannot come
   to disagree: a LENGTH is already one, a NUMBER is that factor times this element's own computed font size,
   and `normal` is CSS 2.1 §10.8.1's `AD` at that size, which core/css/font_metrics.h forms.
   WHICH ELEMENT is the caller's question and not this function's — §6.1.1 sends the unit to a PARENT inside
   `line-height` itself, and the arm below decides that before calling. */
CssPx css_used_line_height_px(lxb_dom_element_t *el)
{
    CssLineHeight v = css_computed_line_height(el);
    CssPx size = css_font_size_px(el);

    if (v.kind == CSS_LINE_HEIGHT_LENGTH) return v.px;
    if (v.kind == CSS_LINE_HEIGHT_NUMBER) return css_px_scale(size, v.number);
    DCHECK(v.kind == CSS_LINE_HEIGHT_NORMAL,
           "a computed `line-height` is none of the three shapes css-inline-3 §5.1's `Computed value:` line "
           "admits — the entry that derives it answers exactly those, so this is that enumeration and this "
           "conversion having come apart");
    return font_metrics_normal_line_height_px(css_cv_realm(el), css_first_available_font(el), size);
}

/* CSS 2.2 §10.8.1 "Leading and half-leading"'s `A` AND `D` FOR ONE ELEMENT — "the A and D of the element's
   first available font", at that element's own computed `font-size`.
   THEY ARE ONE CALL EACH AND NOT A PAIR OF FACTS THE CALLER UNIONS, which is the same argument
   core/css/font_metrics.h makes about the ratio one level down. §10.8.1's metric is a joint function of the
   FACE (this user agent's picked ascent and descent) and of the ELEMENT (its computed font size, resolved in
   its own document's realm), and both of those are answered here — `css_font_size_px` walks §7.2's
   inheritance for the size and `css_cv_realm` names the document the picked fact is keyed under. A layout
   component handed those two separately would have to remember to multiply, and could take the size from one
   element and the realm from another with nothing to say so; taking the product here makes that impossible
   and lets css_length.h's arithmetic carry the union.
   WHY THEY LIVE IN THIS FILE rather than beside the face: font_metrics.c must not ask a question about an
   ELEMENT — it is the face's own record, and core/css/css_computed_value.h is what it would have to include
   to resolve one, which is the cycle back into this file's own font-size derivation. */
CssPx css_font_ascent_px(lxb_dom_element_t *el)
{
    return font_metrics_ascent_px(css_cv_realm(el), css_first_available_font(el), css_font_size_px(el));
}

CssPx css_font_descent_px(lxb_dom_element_t *el)
{
    return font_metrics_descent_px(css_cv_realm(el), css_first_available_font(el), css_font_size_px(el));
}

double css_computed_font_weight(lxb_dom_element_t *el)
{
    char *text = css_computed_value(el, "font-weight"), *end = NULL;
    double w;

    DCHECK(text != NULL, "an element has no computed font-weight, which §2.2's Initial: line always gives it");
    w = strtod(text, &end);
    DCHECKF(end != text && *end == '\0', "a computed font-weight `%s` is not the number §2.2's Computed value: "
            "line makes it", text);
    free(text);
    return w;
}

void css_font_fallback_list(lxb_dom_element_t *el, FontFallbackList *out)
{
    char *family, *style, *width;
    const char *lang;
    size_t lang_len;

    DCHECK(el != NULL, "css-fonts-4 §5.2's family walk was asked for no element");
    family = css_computed_value(el, "font-family");
    lang = element_style_locale(el, &lang_len);
    style = css_computed_value(el, "font-style");
    width = css_computed_value(el, "font-stretch");
    font_matching_resolve(family, lang, lang_len,
                          (FontRequest){ css_computed_font_weight(el), css_font_stretch_percent(width), css_font_style_slope(style) }, out);
    free(width);
    free(style);
    free(family);
    css_font_selector_add_loaded_faces(el, out);
}

FontId css_first_available_font(lxb_dom_element_t *el)
{
    FontFallbackList l;
    FontId first;

    css_computed_style_require_record();
    if (css_computed_style_first_font(el, &first)) return first;
    css_font_fallback_list(el, &l);
    first = font_matching_first_available(&l);
    font_fallback_list_free(&l);
    css_computed_style_first_font_answer(el, first);
    return first;
}

void css_initial_font_fallback_list(FontFallbackList *out)
{
    char *family = cssom_initial_value("font-family");

    /* css-fonts-4 §2.2's `Initial: normal`, "Same as 400", §2.3's normal width and §2.4's upright face. */
    font_matching_resolve(family, NULL, 0, FONT_REQUEST_NORMAL, out);
    free(family);
}

/* §6.1.1's face for one font metric: the face of the element whose metrics the unit refers to, or of the
   initial values when that is no element. `el` NULL is the latter. */
static void css_cv_metric_faces(lxb_dom_element_t *el, FontFallbackList *out)
{
    if (el == NULL) css_initial_font_fallback_list(out);
    else css_font_fallback_list(el, out);
}

/* css-values-4 §6.1.1's ADVANCE MEASURE OF ONE GLYPH ON ONE ELEMENT, in CSS pixels — the third product this
   file forms out of a face ratio and an element's computed `font-size`, and it is here for the same two reasons
   the ascent and the descent are: font_metrics.c holds no element and this file already holds the size.
   IT IS THE DRAWN-GLYPH ENTRY AND NOT §6.1.1's `ch`/`ic` ONE, which core/css/font_metrics.h opens by
   separating and which the `ch` arm of `css_cv_font_metric_em` above deliberately calls the other of. This one
   measures the glyph that really gets drawn, .notdef included; that one answers what the `ch` unit is WORTH
   when the face cannot supply the glyph. A caller measuring text with the second would report a tofu box as the
   width of a digit and every uncovered character as exactly one em wide — a wrong number in a direction nothing
   downstream can see, which is why the two entries exist and why this one names which it is.
   THE DIRECTION IS RESOLVED BY THE SAME FUNCTION `ch` AND `ic` GO THROUGH, on the element the characters are
   laid out in, so a vertical writing mode crashes there once for all three units rather than in whichever
   caller reached it first.
   IT CARRIES NO FACE FACT OF ITS OWN, and that is core/css/font_metrics.h's open decision restated rather than
   a choice made here: the product carries whatever environment facts the element's computed `font-size` carries
   (`CSS_ENV_DEFAULT_FONT_SIZE` through the `em` chain), while whether the FACE is itself a picked fact — and
   how many facts one face is — is a change to css_length.h's vocabulary that font_metrics.h states it owns.
   Inventing one here would answer that question from the wrong file. */
CssPx css_font_advance_measure_px(lxb_dom_element_t *el, FontId face, uint32_t codepoint)
{
    DCHECK(el != NULL, "css-values-4 §6.1.1's advance measure was asked for with no element. The section states "
                       "it over \"the element on which it is used\" — both the glyph's orientation and the size "
                       "it is measured at come from one, so there is no elementless form of this question");
    return css_px_scale(css_font_size_px(el),
                        font_metrics_advance_measure_em(face, codepoint, css_cv_advance_direction(el, codepoint)));
}

/* The advance of the character `cp` in the face that renders it for `el`. */
static CssPx cv_character_advance(lxb_dom_element_t *el, uint32_t cp)
{
    FontFallbackList faces;
    FontId face;

    css_font_fallback_list(el, &faces);
    face = font_matching_font_for_character(&faces, cp, NULL);
    font_fallback_list_free(&faces);
    return css_px_scale(css_font_size_px(el),
                        font_metrics_typical_advance_measure_em(face, cp, css_cv_advance_direction(el, cp)));
}

CssPx css_font_ch_px(lxb_dom_element_t *el) { return cv_character_advance(el, 0x0030); }

CssPx css_font_space_px(lxb_dom_element_t *el) { return cv_character_advance(el, 0x0020); }

/* §6.1.1's "THE COMPUTED METRICS CORRESPONDING TO THE INITIAL VALUES of the font and line-height properties",
   which is the answer for `lh` on an element with no parent and for `rlh` in a document with no root element.
   The initial `line-height` is `normal` (css-inline-3 §5.1) and the initial `font-size` is `medium`
   (css-fonts-4 §2.5), so it is §10.8.1's `AD` at the one picked size core/css/font_size_functions.h owns —
   the same base case §7.2's inheritance and §6.1.1's own no-parent clause both name. */
static CssPx css_cv_initial_line_height_px(JSContext *realm)
{
    FontFallbackList l;

    css_initial_font_fallback_list(&l);
    return font_metrics_normal_line_height_px(realm, font_matching_first_available(&l),
                                              css_default_font_size(realm));
}

/* css-values-4 §6.1.1's two FONT SIZES every font-relative unit is a metric over: `em` (`rem` false) and `rem`.
   Its own function so the callback's other units take their base from it rather than calling the callback. */
static CssPx css_cv_font_size_base(CssComputedFont *f, bool rem)
{
    lxb_dom_node_t *root;
    CssLength len;

    /* §6.1.1: `em` is "equal to the computed value of the font-size property of the element on which it is
       used" — EXCEPT that "when used in the value of any font-affecting property on the element they refer to,
       the font-relative lengths resolve against the computed metrics of the parent element—or against the
       computed metrics corresponding to the initial values of the font and line-height properties, if the
       element has no parent". `font-size` IS a font-affecting property and the element it refers to is the one
       it is declared on, so `div { font-size: 1.2em }` is 1.2 times the INHERITED size. That is not a nicety:
       resolving it against the element's own computed `font-size` would make this walk a definition of itself
       and it would not terminate. */
    if (!rem) {
        if (f->affecting) return css_cv_parent_font_size(f->el);
        len = css_computed_length(f->el, "font-size");
        DCHECK(len.kind == CSS_LENGTH_ABSOLUTE,
               "an element's own computed `font-size` came back as something other than an ABSOLUTE LENGTH, "
               "which css-fonts-4 §2.5's `Computed value:` line admits nothing else than");
        return len.px;
    }
    root = css_cv_root_element(f->el);
    /* §6.1.1: `rem` is "equal to the computed value of the em unit on the root element". The element it REFERS
       TO is therefore the root, so the font-affecting clause above bites only when the declaration is on the
       root itself — `html { font-size: 2rem }` is 2 x the INITIAL font size (the root has no parent element),
       while `div { font-size: 2rem }` is 2 x the root's own computed size and `html { margin: 2rem }` is too,
       because a margin is not a font-affecting property. */
    if (root == NULL || (f->affecting && root == lxb_dom_interface_node(f->el)))
        return css_default_font_size(css_cv_realm(f->el));
    len = css_computed_length(lxb_dom_interface_element(root), "font-size");
    DCHECK(len.kind == CSS_LENGTH_ABSOLUTE,
           "the ROOT element's computed `font-size` came back as something other than an ABSOLUTE LENGTH, "
           "which css-fonts-4 §2.5's `Computed value:` line admits nothing else than");
    return len.px;
}

static CssPx cv_font_metric_scaled(void *p, CssFontMetric which)
{
    CssComputedFont *f = p;
    lxb_dom_node_t *root;

    DCHECK(f != NULL && f->el != NULL,
           "css-values-4 §6.1.1's font-metric callback was invoked with no element — the pair is handed to "
           "css_length_parse by the entries below and by nothing else, so an absent element is a metrics "
           "struct assembled field-by-field past them");
    /* §6.1.1's `lh` AND `rlh` ARE THE ONE PAIR WHOSE BASE IS A PROPERTY, so they leave before the metric arm
       below rather than scaling one of the two font sizes: "equal to the computed value of the line-height
       property of the element on which it is used", and `rlh` is "the value of the lh unit on the root
       element". WHICH element answers is §6.1.1's own extra rule, and it has the SAME SHAPE as the
       font-affecting one two arms down — the redirect fires exactly when the declaration sits on the element
       the unit refers to, which for `lh` is always and for `rlh` is only on the root itself. That is why the
       test below is `on == f->el` rather than a second spelling per unit: `html { line-height: 2rlh }` is two
       times the INITIAL line height (the root has no parent) while `div { line-height: 2rlh }` is two times
       the root's own and `div { height: 2rlh }` is too, because `height` is neither `line-height` nor
       font-affecting. */
    if (which == CSS_FONT_METRIC_LH || which == CSS_FONT_METRIC_RLH) {
        JSContext *realm = css_cv_realm(f->el);
        lxb_dom_element_t *on, *from;

        if (which == CSS_FONT_METRIC_RLH) {
            root = css_cv_root_element(f->el);
            if (root == NULL) return css_cv_initial_line_height_px(realm);
            on = lxb_dom_interface_element(root);
        } else {
            on = f->el;
        }
        from = (f->lh_affecting && on == f->el) ? css_parent_element(on) : on;
        /* §6.1.1's own no-parent clause, which is the same base case §7.2's inheritance falls to. */
        if (from == NULL) return css_cv_initial_line_height_px(realm);
        return css_used_line_height_px(from);
    }
    /* §6.1.1's OTHER EIGHT FONT-METRIC UNITS ARE A METRIC OVER ONE OF THE TWO FONT SIZES BELOW, so each is
       answered by recursing into this same callback for its base — which is what makes `ex` and `rex` one
       derivation with one difference (`rem` rather than `em`) rather than two that can drift apart. Six of
       them scale by a ratio §6.1.1 fixes; `cap` and `rcap` take core/css/font_metrics.h's picked ascent
       instead, and the difference in signature is the difference in kind (font_metrics.h). `ch` and `ic` are
       ONE question — the advance measure of a glyph — asked for two codepoints, so both go through the
       orientation resolution above and then through the one entry. */
    if (which != CSS_FONT_METRIC_EM && which != CSS_FONT_METRIC_REM) {
        bool root_relative = css_cv_metric_is_root(which);
        CssPx base = css_cv_font_size_base(f, root_relative);
        lxb_dom_element_t *on, *metrics_el;
        FontFallbackList faces;
        FontId face;
        uint32_t codepoint;

        /* THE FACE IS THE ONE OF THE ELEMENT WHOSE `font-size` THE BASE ABOVE WAS, by the same two rules: the
           root for an `r`-prefixed unit unless the declaration is on the root's own font-affecting property,
           and otherwise the element, or its parent for a font-affecting property — the initial values where
           that is no element. */
        root = css_cv_root_element(f->el);
        if (root_relative)
            metrics_el = (root == NULL || (f->affecting && root == lxb_dom_interface_node(f->el)))
                             ? NULL : lxb_dom_interface_element(root);
        else
            metrics_el = f->affecting ? css_parent_element(f->el) : f->el;
        codepoint = which == CSS_FONT_METRIC_IC || which == CSS_FONT_METRIC_RIC ? 0x6C34 : 0x0030;
        css_cv_metric_faces(metrics_el, &faces);
        face = which == CSS_FONT_METRIC_CAP || which == CSS_FONT_METRIC_RCAP || which == CSS_FONT_METRIC_EX ||
                       which == CSS_FONT_METRIC_REX
                   ? font_matching_first_available(&faces) : font_matching_font_for_character(&faces, codepoint, NULL);
        font_fallback_list_free(&faces);

        /* §6.1.1's `cap` IS THE ONE THAT IS NOT A SPEC RATIO, so it leaves through its own component entry
           rather than through the table below: "in the cases where it is impossible or impractical to
           determine the cap-height, THE FONT'S ASCENT must be used", and that ascent is a metric of the
           modelled face rather than a number §6.1.1 fixes. core/css/font_metrics.h forms the product so the
           reader's font size and this user agent's face are unioned there and not here. */
        if (which == CSS_FONT_METRIC_CAP || which == CSS_FONT_METRIC_RCAP)
            return font_metrics_ascent_px(css_cv_realm(f->el), face, base);
        /* §6.1.1's `ex` IS NOT AN ADVANCE MEASURE and leaves before the pair below: "the used x-height of the
           first available font" is a HEIGHT of the face, so no orientation selects between two numbers for it
           and there is no element to ask. */
        if (which == CSS_FONT_METRIC_EX || which == CSS_FONT_METRIC_REX)
            return css_px_scale(base, font_metrics_x_height_em(face));
        DCHECK(which == CSS_FONT_METRIC_IC || which == CSS_FONT_METRIC_RIC || which == CSS_FONT_METRIC_CH ||
                   which == CSS_FONT_METRIC_RCH,
               "css_length.h's font-metric enumeration named a unit this component answers no arm for — "
               "the two are one list and have come apart");
        /* §6.1.1's `rch` is "the value of the ch unit ON THE ROOT ELEMENT" and its `ric` is the same sentence
           for `ic`, so for both the whole computation moves there — the orientation included. A document with
           no root element takes §6.1.1's own clause for that case and the initial values with it, which
           `css_cv_advance_direction` reads as its NULL. */
        root = root_relative ? css_cv_root_element(f->el) : lxb_dom_interface_node(f->el);
        on = root == NULL ? NULL : lxb_dom_interface_element(root);
        /* §6.1.1's OWN ENTRY FOR THESE TWO UNITS and not the general advance measure beside it. The section
           fixes what `ch` and `ic` are worth when the face cannot supply the glyph's measure, and a face that
           does not cover "水" — most Latin faces, this user agent's included — is that case; measuring
           .notdef there would report the width of a tofu box as the typical advance of a CJK letter. */
        return css_px_scale(base, font_metrics_typical_advance_measure_em(face, codepoint,
                                                                         css_cv_advance_direction(on, codepoint)));
    }
    DCHECK(which == CSS_FONT_METRIC_EM || which == CSS_FONT_METRIC_REM,
           "css_length.h's font-metric enumeration named a metric this component answers no arm for — the two "
           "are one list and have come apart. All twelve of css-values-4 §6.1.1's units have a row here now, "
           "so an unanswered one is a THIRTEENTH that the unit table routed and this switch was never told "
           "about");
    return css_cv_font_size_base(f, which == CSS_FONT_METRIC_REM);
}

/* css_length.h's font metric for the element the unit is used on, at that element's zoom: the element that answers it may
   have another. */
static CssPx css_cv_font_metric(void *p, CssFontMetric which)
{
    const CssComputedFont *f = p;
    CssPx px = cv_font_metric_scaled(p, which);
    const bool lh = which == CSS_FONT_METRIC_LH || which == CSS_FONT_METRIC_RLH;
    const bool root = which == CSS_FONT_METRIC_RLH || css_cv_metric_is_root(which);
    const bool affecting = lh ? f->lh_affecting : f->affecting;
    lxb_dom_element_t *from = f->el;
    double to = f->zoom;

    if (root) {
        lxb_dom_node_t *n = css_cv_root_element(f->el);

        from = n != NULL ? lxb_dom_interface_element(n) : NULL;
        if (affecting && from == f->el) from = NULL;
    } else if (affecting) {
        from = css_parent_element(f->el);
    }
    if (from != NULL) to /= css_effective_zoom(from);
    return to == 1.0 ? px : css_px_scale(px, to);
}

/* CSS Conditional 5 §7's query container for the element the unit is used on. `cqi` and `cqb` name the
   element's own inline and block axes (WPT css/css-conditional/container-queries/container-units-selection.html,
   "Units respond to the writing-mode of the element"), mapped through css-writing-modes-4 §6.4. */
static bool css_cv_container_extent(void *p, CssContainerAxis which, bool *vertical, CssPx *out)
{
    CssComputedFont *f = p;

    DCHECK(f != NULL && f->el != NULL && vertical != NULL && out != NULL,
           "CSS Conditional 5 §7's container callback was invoked with no element or nowhere to answer");
    switch (which) {
    case CSS_CONTAINER_AXIS_WIDTH:  *vertical = false; break;
    case CSS_CONTAINER_AXIS_HEIGHT: *vertical = true; break;
    case CSS_CONTAINER_AXIS_INLINE: *vertical = css_logical_axis_is_vertical(f->el, CSS_LOGICAL_AXIS_INLINE); break;
    default:
        DCHECKF(which == CSS_CONTAINER_AXIS_BLOCK, "CSS Conditional 5 §7 names no container axis %u", (unsigned)which);
        *vertical = css_logical_axis_is_vertical(f->el, CSS_LOGICAL_AXIS_BLOCK);
        break;
    }
    if (!container_selector_unit_extent(f->el, *vertical, out)) return false;
    if (f->zoom != 1.0) *out = css_px_scale(*out, f->zoom);
    return true;
}

CssFontMetrics css_computed_font_metrics(CssComputedFont *slot, lxb_dom_element_t *el, const char *name)
{
    CssFontMetrics m;
    const bool zoom = strcmp(name, "zoom") == 0;

    slot->el = el;
    /* `zoom` scales the element's own font size and line height, so a length in it reads the parent's as they do. */
    slot->affecting = zoom || css_font_affecting_property(name);
    slot->lh_affecting = zoom || css_lh_affecting_property(name);
    slot->zoom = zoom ? 1.0 : cv_length_zoom(el);
    m.resolve = css_cv_font_metric;
    m.ctx = slot;
    m.container = css_cv_container_extent;
    m.zoom = slot->zoom;
    return m;
}

/* ONE `Computed value:` LINE, WRITTEN THE SAME WAY IN TEN PROPERTY DEFINITIONS. CSS 2.1 §8.3 and §8.4 give the
   margins and the paddings "the percentage as specified or THE ABSOLUTE LENGTH"; §10.2 and §10.5 give `width`
   and `height` "the percentage or 'auto' as specified or the absolute length"; css-sizing says the same for the
   four min/max limits. So the whole rule is: ABSOLUTIZE a length and leave everything else alone — a percentage
   cannot be resolved here because it refers to the containing block, which is a USED value and belongs to
   core/layout/used_value.h, and `auto` is a keyword no cascade step turns into a number.
   THE ABSOLUTIZATION IS WHERE THE FONT AND THE VIEWPORT ENTER, and core/css/css_length.h is the one component
   that knows it: `50vw` becomes a number out of §10.1's initial containing block and carries that rectangle's
   environment fact the whole way to the page, and `2em` becomes one out of the computed `font-size` the
   metrics above walk to, carrying the reader's own default font size the same way. */
/* css-values-4 §9.1 "Numeric Functions"'s clamp of a resolved length to `name`'s range (core/css/
   css_property_id.h). A negative LITERAL never reaches here — css-values-4 §5.1 "Range Restrictions and Range
   Definition Notation" makes it an invalid declaration, dropped at parse — but §9.1 states the opposite for a
   math function: "numeric functions returning out-of-range values never cause a declaration to become
   invalid. Instead, the value of a numeric function is clamped to the range allowed in the context it is used
   at computed value time if possible". So a negative here is a calculation's result and is clamped, once, by
   the row's range. It is `css_px_max` and not an `if`, because the clamped value's environment facts are the
   value's: `calc(1rem - 20px)` lands on either side of the floor depending on the reader's default font size.
   A value still holding a percentage is resolved, and so clamped, at used value time. */
static CssPx cv_clamp_px(const char *name, CssPx px)
{
    CssPropertyId id = css_property_id_of(name);

    DCHECKF(id != CSS_PROPERTY_INVALID, "`%s`: a length was clamped for a property with no row, so no range", name);
    if (id != CSS_PROPERTY_INVALID && css_property_range(id) == CSS_RANGE_NON_NEGATIVE)
        px = css_px_max(px, css_px(0.0));
    return px;
}

bool css_computed_length_on(lxb_dom_element_t *el, double n, const char *unit, CssPx *out)
{
    CssComputedFont slot;
    CssFontMetrics font;
    CssLength len;
    char text[64];

    DCHECK(el != NULL && unit != NULL && out != NULL, "a length was resolved on no element or into nowhere");
    snprintf(text, sizeof text, "%.17g%s", n, unit);
    slot.el = el;
    slot.affecting = false;
    slot.lh_affecting = false;
    slot.zoom = cv_length_zoom(el);
    font.resolve = css_cv_font_metric;
    font.ctx = &slot;
    font.container = css_cv_container_extent;
    font.zoom = slot.zoom;
    if (!css_length_parse(css_cv_realm(el), &font, text, CSS_KEYWORDS_NONE, &len)) return false;
    DCHECK(len.kind == CSS_LENGTH_ABSOLUTE, "a dimension with no percentage parsed to something other than a length");
    *out = len.px;
    return true;
}

/* `spec` parsed against `name`'s grammar and absolutized. CONSUMES `spec`. FALSE when it does not match the
   grammar (css_length.h), with `*out` unwritten. */
static bool computed_length(lxb_dom_element_t *el, const char *name, char *spec, CssLength *out)
{
    CssComputedFont slot;
    CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
    CssLength len;
    bool ok = css_length_parse(css_cv_realm(el), &font, spec, css_property_keywords(css_property_id_of(name)),
                               &len);

    free(spec);
    if (!ok) return false;
    if (len.kind == CSS_LENGTH_ABSOLUTE) len.px = cv_clamp_px(name, len.px);
    *out = len;
    return true;
}

/* ---- CSS Backgrounds §3.2 and §3.3's BORDER LONGHANDS ----------------------------------------------------- */

/* CSS 2.1 §8.5.1's `Computed value:` line, entire: "absolute length; '0' if the border style is 'none' or
   'hidden'". css-backgrounds-3 §3.3 states the same line as "absolute length, snapped as a border width" and
   moves the none/hidden rule to the USED value ("if the border-style corresponding to a given border-width is
   none or hidden, then the used width is 0", plus the note that the used INITIAL width is therefore 0).
 * THE TWO SPECS PUT ONE RULE AT TWO DIFFERENT STAGES AND THE DIFFERENCE IS OBSERVABLE, so the choice is made
 * here rather than left to whichever caller asks first. CSSOM VIEW §6's `clientTop` returns "the unscaled
 * COMPUTED value of the border-top-width property" — so under the level-3 split a `border-style: none` box
 * would report its declared width as `clientTop`, which is the answer no user agent gives. Applying the rule
 * at the COMPUTED value satisfies every normative sentence in both documents instead of choosing between them:
 * 0 IS an absolute length, so §3.3's computed-value line holds; the used value is then 0 as well, so §3.3's
 * used-value sentence and its note hold; and css-backgrounds-3 makes the RESOLVED value the used value, which
 * is that same number, so getComputedStyle answers `0px` either way. The reverse choice satisfies only one.
 * THE STYLE IS THEREFORE READ FIRST, which is why these two longhands cannot be derived independently and why
 * `border-style` had to be modelled before `border-width` could be. */
static bool css_border_width_off(lxb_dom_element_t *el, int side)
{
    CssKeyword style;

    DCHECK(side >= 0 && side < 4, "the `border-*-width` computed-value rule was asked for a side that is not "
                                  "one of the four");
    style = css_computed_keyword(el, css_property_name((CssPropertyId)(CSS_PROPERTY_BORDER_TOP_STYLE + side)));
    return style == CSS_KEYWORD_NONE || style == CSS_KEYWORD_HIDDEN;
}

/* §8.5.1's SECOND CLAUSE applied to a width that is already a number — the half of the rule that is about THIS
   element rather than about the declaration, which is why an INHERITED width takes it too: a child of a
   `border-top-width: 4px` parent that declares `border-top-style: none` computes 0, and the parent's 4 is not
   what it inherits. The snap is not re-applied: the parent's value is already a whole number of device pixels
   at the ratio of the document the two share (a parent and a child are one document by construction), and
   §6's algorithm is the identity on a length that has been through it. */
static CssLength css_border_width_inherited(lxb_dom_element_t *el, int side, CssLength inherited)
{
    if (css_border_width_off(el, side)) return css_cv_px(css_px(0.0));
    DCHECK(inherited.kind == CSS_LENGTH_ABSOLUTE,
           "a `border-*-width` inherited a computed value that is not an ABSOLUTE LENGTH — §3.3's grammar "
           "admits no percentage and no keyword past the computed value, and the arm below produces one of "
           "§3.3's three pinned numbers or an absolutized length and nothing else");
    return inherited;
}

/* css-backgrounds-3 §3.3's `<line-width>` computed: "absolute length, snapped as a border width", which
   css-ui-4 §3.2 states for `outline-width` too. CONSUMES `spec`. */
static bool computed_line_width(lxb_dom_element_t *el, const char *name, char *spec, CssLength *out)
{
    CssLength len;

    if (!computed_length(el, name, spec, &len)) return false;
    /* css-backgrounds-3 §3.3: "The thin, medium, and thick keywords are equivalent to 1px, 3px, and 5px,
       respectively." CSS 2.1 §8.5.1 left the three UA-dependent; the level-3 sentence pins them. */
    if (len.kind == CSS_LENGTH_KEYWORD) {
        double px = 0.0;

        switch (len.keyword) {
        case CSS_KEYWORD_THIN:   px = 1.0; break;
        case CSS_KEYWORD_MEDIUM: px = 3.0; break;
        case CSS_KEYWORD_THICK:  px = 5.0; break;
        default:
            DFAILF("`%s` computed to keyword %u, outside css-backgrounds-3 §3.3's `<line-width>`", name,
                   (unsigned)len.keyword);
            break;
        }
        len = css_cv_px(css_px(px * cv_length_zoom(el)));
    }
    /* `<line-width> = <length [0,∞]> | thin | medium | thick` admits no `<percentage>` and no math function
       carrying one. css_shorthand.c's grammar refuses a percentage at parse; a substitution can still hand one. */
    if (len.kind != CSS_LENGTH_ABSOLUTE) return false;
    DCHECK(len.px.px >= 0.0,
           "a NEGATIVE `border-*-width` reached the computed value past computed_length's range clamp — "
           "css-backgrounds-3 §3.3's `<line-width>` is `<length [0,∞]>`, and the row's range is what clamps a "
           "math function's result, so the row and the grammar have come apart");
    len.px = css_length_snap_line_width(css_cv_realm(el), len.px);
    *out = len;
    return true;
}

static bool computed_border_width(lxb_dom_element_t *el, const char *name, int side, char *spec, CssLength *out)
{
    /* §8.5.1's second clause is a NUMBER and not a snapped one: "0 if the border style is none or hidden" —
       zero is an integer number of device pixels at every ratio, so it is the same 0 on every display and it
       derives from no environment fact. That is the initial state of almost every element, which is why the
       device pixel ratio does not reach most of the tree. */
    if (css_border_width_off(el, side)) {
        free(spec);
        *out = css_cv_px(css_px(0.0));
        return true;
    }
    return computed_line_width(el, name, spec, out);
}

/* css-ui-4 §3.5's outline-offset. Its `Computed value:` line is "absolute length or inset keyword"; Chrome 155
   snaps the length as a border width (2.5px reads 2px, 0.3px 1px, -0.7px -1px), and the engine follows Chrome.
   CONSUMES `spec`. */
static bool computed_outline_offset(lxb_dom_element_t *el, char *spec, CssLength *out)
{
    CssLength len;

    if (!computed_length(el, "outline-offset", spec, &len)) return false;
    DCHECKF(len.kind == CSS_LENGTH_ABSOLUTE, "`outline-offset` computed to length kind %u; lexbor's row admits a "
            "<length> and nothing else", (unsigned)len.kind);
    if (len.kind != CSS_LENGTH_ABSOLUTE) return false;
    len.px = css_length_snap_line_width(css_cv_realm(el), len.px);
    *out = len;
    return true;
}

/* css-text-4 §8.1 "Word Spacing: the word-spacing property" and §8.2 "Tracking: the letter-spacing property":
   `normal` "Computes to zero". The two write that zero apart: §8.2's "for legacy reasons, a computed letter-spacing
   of zero yields a resolved value … of normal", and Chrome 159.0.8154.112 writes `word-spacing: normal` as `0px`. */
static bool computed_text_spacing(lxb_dom_element_t *el, CssPropertyId id, char *spec, CssLength *out)
{
    if (!computed_length(el, css_property_name(id), spec, out)) return false;
    if (id == CSS_PROPERTY_WORD_SPACING) {
        if (css_length_is_keyword(*out, CSS_KEYWORD_NORMAL)) *out = css_cv_px(css_px(0.0));
    } else if (out->kind == CSS_LENGTH_ABSOLUTE && out->px.px == 0.0 && out->px.env == CSS_ENV_NONE) {
        out->kind = CSS_LENGTH_KEYWORD;
        out->keyword = CSS_KEYWORD_NORMAL;
    }
    return true;
}

/* ---- css-fonts-4 §2.5 "Font size: the font-size property" ------------------------------------------------- */

/* Whether `el`'s family list is exactly the one generic family `monospace`, the test real Chrome selects the
   fixed-width default by (Chromium 0842759f third_party/blink/renderer/platform/fonts/font_description.h's
   FontDescription::IsMonospace: "only use fixed default size when there is only one font family, and that
   family is "monospace""). */
static bool cv_font_is_monospace(lxb_dom_element_t *el)
{
    char *family = css_computed_value(el, "font-family");
    CssFontFamilyList l = { NULL, 0, 0 };
    bool ok = css_font_family_list(family, &l), mono;

    free(family);
    DCHECK(ok, "an element's computed `font-family` fails css-fonts-4 §2.1's own grammar");
    mono = l.n == 1 && l.v[0].generic != NULL && strcmp(l.v[0].generic, "monospace") == 0;
    css_font_family_list_free(&l);
    return mono;
}

static bool cv_quirks(lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(el);

    return n->owner_document != NULL && n->owner_document->compat_mode == LXB_DOM_DOCUMENT_CMODE_QUIRKS;
}

/* What real Chrome keeps beside a font size, FontDescription::Size's `keyword` and `is_absolute`, both
   inherited with it: the `<absolute-size>` keyword the size came from (CSS_KEYWORD_INVALID for none), and
   whether it was stated in units that do not follow the font. Chromium 0842759f
   third_party/blink/renderer/core/css/resolver/style_builder_converter.cc's
   StyleBuilderConverterBase::ConvertFontSize: a keyword is not absolute; `larger`, `smaller`, a percentage and
   a font-relative length other than `rem` take the parent's flag; a math function and any other length are
   absolute. The root's parent is the initial style, whose size is the keyword `medium`. */
typedef struct { CssKeyword keyword; bool absolute; } CvFontSizeOrigin;

static bool cv_length_of(lxb_dom_element_t *el, CssPropertyId id, char *spec, CssLength *out);

/* One element's origin given its parent's (`up`, the initial style's `medium` above the root). */
static CvFontSizeOrigin cv_font_size_origin_step(lxb_dom_element_t *el, CvFontSizeOrigin up)
{
    static const char *const FONT_RELATIVE[] = { "em", "ex", "ch", "ic", "lh", "cap",
                                                 "rcap", "rex", "rch", "ric", "rlh" };
    CvFontSizeOrigin out = { CSS_KEYWORD_INVALID, true };
    char *cascaded = css_cv_cascaded(el, "font-size");
    CssDefaulting d = css_defaulting_of("font-size", cascaded);
    const char *p, *u;
    size_t n, i;
    CssKeyword k;

    /* A declaration invalid at computed-value time is `unset`, which for this inherited property is the
       parent's, exactly as cv_length_cascaded answers it. */
    if (d == CSS_DEFAULTING_DECLARED) {
        CssLength probe;
        char *copy = reclaim_strdup(cascaded);

        CHECK(copy != NULL, "css: OOM copying a `font-size` declaration");
        if (!cv_length_of(el, CSS_PROPERTY_FONT_SIZE, copy, &probe)) d = CSS_DEFAULTING_INHERITED;
    }
    if (d != CSS_DEFAULTING_DECLARED) {
        free(cascaded);
        return d == CSS_DEFAULTING_INHERITED ? up : (CvFontSizeOrigin){ CSS_KEYWORD_MEDIUM, false };
    }
    for (p = cascaded; isspace((unsigned char)*p); p++) { }
    for (n = strlen(p); n > 0 && isspace((unsigned char)p[n - 1]); n--) { }
    k = css_keyword_of(p, n);
    if (css_keyword_set_has(CSS_KEYWORDS_ABSOLUTE_SIZE, k)) {
        out.keyword = k;
        out.absolute = false;
    } else if (k == CSS_KEYWORD_LARGER || k == CSS_KEYWORD_SMALLER || k == CSS_KEYWORD_MATH ||
               (n > 0 && p[n - 1] == '%' && memchr(p, '(', n) == NULL)) {
        out.absolute = up.absolute;
    } else if (memchr(p, '(', n) == NULL) {
        for (u = p + n; u > p && isalpha((unsigned char)u[-1]); u--) { }
        for (i = 0; i < sizeof FONT_RELATIVE / sizeof FONT_RELATIVE[0]; i++)
            if ((size_t)(p + n - u) == strlen(FONT_RELATIVE[i]) && strncasecmp(u, FONT_RELATIVE[i], p + n - u) == 0)
                out.absolute = up.absolute;
    }
    free(cascaded);
    return out;
}

/* The origin folded from the root down to `el`. It is read inside the derivation of `el`'s `font-size`, whose
   ask derived every ancestor's first, so each step's probe of a declaration reads a held parent. */
static CvFontSizeOrigin cv_font_size_origin(lxb_dom_element_t *el)
{
    CvFontSizeOrigin up = { CSS_KEYWORD_MEDIUM, false };
    CvChain c;
    size_t i;

    cv_chain(el, CSS_PROPERTY_INVALID, &c);
    for (i = 0; i < c.n; i++) up = cv_font_size_origin_step(c.v[i], up);
    cv_chain_free(&c);
    return up;
}

/* A size whose family changed between monospace and not, from Chromium 0842759f
   third_party/blink/renderer/core/css/resolver/font_builder.cc's FontBuilder::CheckForGenericFamilyChange: an
   absolute size stands; a keyword one is re-read from the table for the element's family; any other is scaled
   by the fixed-width default over the proportional one, or by its inverse when the parent was the monospace
   one. So `<pre>` inheriting `medium` computes 13px. */
static CssLength cv_font_size_generic_change(lxb_dom_element_t *el, CssLength len)
{
    lxb_dom_element_t *parent = css_parent_element(el);
    bool mono = cv_font_is_monospace(el), parent_mono = parent != NULL && cv_font_is_monospace(parent);
    JSContext *realm = css_cv_realm(el);
    CvFontSizeOrigin o;
    CssPx ratio;

    if (mono == parent_mono) return len;
    o = cv_font_size_origin(el);
    if (o.absolute) return len;
    if (o.keyword != CSS_KEYWORD_INVALID)
        return css_cv_px(css_px_scale(css_font_size_for_keyword(realm, o.keyword, mono, cv_quirks(el)), cv_length_zoom(el)));
    DCHECK(len.kind == CSS_LENGTH_ABSOLUTE, "a computed `font-size` is not an absolute length");
    ratio = css_px_div(css_default_fixed_font_size(realm), css_default_font_size(realm));
    return css_cv_px(parent_mono ? css_px_div(len.px, ratio) : css_px_mul(len.px, ratio));
}

/* §2.5's `Computed value:` LINE IS `an absolute length` WITH NO SECOND ARM, which is what makes this property
 * different in kind from every other length above and is the whole reason it needed its own rule. The ten
 * box-model lengths say "the percentage AS SPECIFIED or the absolute length" because their percentage refers to
 * the containing block, which no cascade step knows; §2.5's `Percentages:` line says "refer to PARENT ELEMENT'S
 * FONT SIZE", which the cascade knows exactly, so the percentage resolves HERE and never survives to the
 * computed value. Neither does a keyword: §2.5.1's eight `<absolute-size>` entries are the user agent's own
 * table of font sizes (core/css/font_size_functions.h) and §2.5's two `<relative-size>` keywords are a ratio of
 * the parent's number. So EVERY arm ends in an absolute length, and the assert below is that sentence.
 *
 * IT IS ALSO THE BASE OF css-values-4 §6.1.1's `em` AND `rem`, and the recursion through `computed_length`
 * terminates for a reason worth naming: `font-size` is a FONT-AFFECTING property, so an `em` inside it resolves
 * against the PARENT (the metrics above), and the walk therefore always moves one node up the flattened tree
 * and stops at the root with §7.2's initial value. Answering that predicate false would make it a definition of
 * itself, which is why this asserts it rather than assuming it. */
static bool computed_font_size(lxb_dom_element_t *el, char *spec, CssLength *out)
{
    CssLength len;

    DCHECK(css_font_affecting_property("font-size"),
           "css-values-4 §6.1.1's font-affecting predicate no longer answers TRUE for `font-size`, so an `em` "
           "in a font-size declaration would resolve against the ELEMENT'S OWN computed font-size — the value "
           "being computed. §6.1.1 states the rule the other way ('when used in the value of any "
           "font-affecting property on the element they refer to, the font-relative lengths resolve against "
           "the computed metrics of the parent element'), and the difference here is not a wrong number but an "
           "unbounded walk: restore the row in core/css/font_size_functions.c");
    if (!computed_length(el, "font-size", spec, &len)) return false;
    if (len.kind == CSS_LENGTH_KEYWORD) {
        switch (len.keyword) {
        case CSS_KEYWORD_XX_SMALL:
        case CSS_KEYWORD_X_SMALL:
        case CSS_KEYWORD_SMALL:
        case CSS_KEYWORD_MEDIUM:
        case CSS_KEYWORD_LARGE:
        case CSS_KEYWORD_X_LARGE:
        case CSS_KEYWORD_XX_LARGE:
        case CSS_KEYWORD_XXX_LARGE:
            *out = css_cv_px(css_px_scale(css_font_size_for_keyword(css_cv_realm(el), len.keyword, cv_font_is_monospace(el),
                                                                    cv_quirks(el)), cv_length_zoom(el)));
            return true;
        /* §2.5's `<relative-size>`: "interpreted relative to the computed font-size of the parent element". The
           PARENT's, on an element with no parent element too — §7.2's initial value is what the metrics answer
           there, so `html { font-size: larger }` is a ratio of `medium` rather than of itself. */
        case CSS_KEYWORD_LARGER:
        case CSS_KEYWORD_SMALLER:
            *out = css_cv_px(css_relative_size_px(cv_held_parent_font_size(el), len.keyword == CSS_KEYWORD_LARGER));
            return true;
        case CSS_KEYWORD_MATH:
            DFAIL("css-fonts-4 §2.5 (Font size: the font-size property)'s `math` value reached the computed value: "
                  "\"special mathematical scaling rules must be applied when determining the computed value of the "
                  "font-size property\". Those rules are MathML Core §4.5 (The math-depth property), which states "
                  "the whole procedure — the computed value is the INHERITED font-size times a scale factor "
                  "derived from the inherited and computed `math-depth`, from `math-style`, and from the inherited "
                  "first available font's OpenType MATH table (`scriptPercentScaleDown` and "
                  "`scriptScriptPercentScaleDown`, with a fallback constant of 0.71 per level otherwise). THREE "
                  "things are missing and they are not one absence: `math-depth` is a property with its own "
                  "computed-value rule (`auto-add | add(<integer>) | <integer>`, resolved against the INHERITED "
                  "value and against `math-style`), `math-style` is a `Computed value: specified keyword` line "
                  "that is one KEYWORD row of core/css/css_property_id.h's table and one of "
                  "css_shorthand_complete_for "
                  "— and lexbor's property registry carries NEITHER, so §6's cascade answers nothing for either "
                  "and §7.1 has no initial value to fall to. The MATH table is the FONT RECORD css_length.c's "
                  "font-metric crash names. BUILD the two properties first: with no OpenType MATH table §4.5's "
                  "procedure still answers, out of its own 0.71 constant");
            return false;
        default:
            DFAILF("`font-size` computed to keyword %u, outside css-fonts-4 §2.5's set", (unsigned)len.keyword);
            return false;
        }
    }
    /* §2.5's `Percentages: refer to parent element's font size` — resolved HERE, because that is a value the
       cascade has and not a containing block a layout would have to produce. A percentage of the parent is
       what makes `em` and `%` two spellings of one thing on this property, which §2.5's own example set says
       (`em { font-size: 150% }` beside `em { font-size: 1.5em }`).
       AND `font-size` IS css-values-4 §10.11 "Computed Value"'s OWN WORKED EXAMPLE of the property that
       resolves them here rather than leaving them in the function: "whereas font-size computes percentage
       values at computed value time so that font-relative length units can be computed, background-position has
       layout-dependent behavior for percentage values, and thus does not resolve percentages until used-value
       time … font-size will compute such expressions directly into a length." So `calc(150% - 2px)` on this
       property is ONE absolute length, resolved against the same basis §2.5 gives a bare percentage, and the
       two arms are one because §10.11 makes them one value. */
    if (len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED)
        len = css_cv_px(css_length_resolve_pct(len, cv_held_parent_font_size(el)));
    DCHECK(len.kind == CSS_LENGTH_ABSOLUTE,
           "a `font-size` cascaded to a value that is neither one of css-fonts-4 §2.5's keywords nor a "
           "`<length-percentage>`. §2.5's `Value:` line is `<absolute-size> | <relative-size> | "
           "<length-percentage [0,∞]> | math` and admits nothing else — no `auto`, no `normal`, no bare "
           "`<number>` — so this is a declaration that reached the cascade without its grammar, which lexbor's "
           "own `font-size` state machine and core/css/css_font_shorthand.c's `<'font-size'>` both refuse");
    /* A percentage or a calculation over one resolved just above is a new number, so the range clamp is asked
       of it here as computed_length asked it of an absolute length. */
    len.px = cv_clamp_px("font-size", len.px);
    *out = len;
    return true;
}

/* `text-align`'s and css-text-4 §7.4 `text-align-last`'s computed value: the keyword, except two of Chrome
   155's `text-align` values (measured with getComputedStyle): `-webkit-auto` computes to `start`, and
   `-webkit-match-parent` to the parent's computed `text-align` with `start` and `end` made physical against
   the parent's direction, which is css-text-4 §7.1's `match-parent` rule. */
static char *computed_text_align(lxb_dom_element_t *el, const char *name, char *spec)
{
    lxb_dom_element_t *parent;
    char *inherited;
    bool start, rtl;

    /* A table lets none of the -webkit- values, which place blocks, into it, and a `th` is centred where its parent has
       the initial value (Chrome 159.0.8154.112, fixture/tablehints.h). */
    if (strncmp(spec, "-webkit-", 8) == 0 && lxb_html_tree_node_is(lxb_dom_interface_node(pseudo_element_restyled_of(el)), LXB_TAG_TABLE)) {
        free(spec);
        return css_cv_strdup("start");
    }
    if (css_cv_is(spec, "-internal-center")) {
        const char *held;

        free(spec);
        parent = css_parent_element(el);
        held = parent != NULL ? css_computed_style_held(parent, css_property_id_of(name)).text : "start";
        DCHECK(held != NULL, "a `th` found no computed `text-align` on its parent element");
        return css_cv_strdup(css_cv_is(held, "start") ? "center" : held);
    }
    if (css_cv_is(spec, "-webkit-auto")) {
        free(spec);
        return css_cv_strdup("start");
    }
    if (!css_cv_is(spec, "-webkit-match-parent")) return spec;
    DCHECKF(strcmp(name, "text-align") == 0, "`-webkit-match-parent` computed for `%s`, whose grammar lacks it", name);
    free(spec);
    parent = css_parent_element(el);
    if (parent == NULL) return css_cv_strdup("start");
    /* Inside the derivation of `name`, whose fill derived the parent's first. */
    inherited = css_computed_style_held(parent, css_property_id_of(name)).text;
    inherited = inherited != NULL ? css_cv_strdup(inherited) : NULL;
    DCHECK(inherited != NULL,
           "`-webkit-match-parent` found no computed `text-align` on the parent element; the property has an "
           "initial value, so defaulting always answers one node up");
    if (!css_cv_is(inherited, "start") && !css_cv_is(inherited, "end")) return inherited;
    start = css_cv_is(inherited, "start");
    free(inherited);
    /* css-writing-modes-4 §6.2 "Flow-relative Directions": the inline-start side of an `ltr` inline axis is
       its line-left one and of an `rtl` one its line-right. */
    rtl = css_computed_keyword_is(parent, "direction", CSS_KEYWORD_RTL);
    return css_cv_strdup(start == rtl ? "right" : "left");
}

/* css-fonts-4 §2.2 "Font weight: the font-weight property": `Computed value: a number, see below`. `normal` is
   "Same as 400" and `bold` "Same as 700"; a number stands; `bolder` and `lighter` are §2.2.1 "Relative Weights"'
   chart over the inherited value `w`, the parent's computed weight (400, the initial, at the root). */
static char *computed_font_weight(lxb_dom_element_t *el, char *spec)
{
    lxb_dom_element_t *parent;
    const char *held;
    double w = 400.0, out;
    bool bolder = css_cv_is(spec, "bolder"), lighter = css_cv_is(spec, "lighter");
    char *end = NULL;

    if (css_cv_is(spec, "normal")) { free(spec); return css_length_serialize_number(400.0, ""); }
    if (css_cv_is(spec, "bold")) { free(spec); return css_length_serialize_number(700.0, ""); }
    if (!bolder && !lighter) {
        if (strchr(spec, '(') != NULL) {
            CssComputedFont slot;
            CssFontMetrics font = css_computed_font_metrics(&slot, el, "font-weight");

            /* §2.2's `<number [1,1000]>` as a math function, whose result is clamped to the range. */
            if (!css_length_math_number(css_cv_realm(el), &font, spec, &out)) out = 400.0;
            out = out > 1000.0 ? 1000.0 : out > 1.0 ? out : 1.0;
        } else {
            out = strtod(spec, &end);
            DCHECK(end != spec && *end == '\0', "a cascaded font-weight is neither a keyword nor a number, and the "
                                                "property's grammar admits nothing else");
        }
        free(spec);
        /* css-fonts-4 §2.2 computes "a number"; Chrome 155 holds it in quarters, truncated (549.4 and 549.3
           compute to 549.25, 549.9 to 549.75, 400.125 to 400; css6-chrome/fs-chrome155.txt, paint6-chrome's
           fonts.conf), and a page reads that, so the engine follows it. */
        out = floor(out * 4.0) / 4.0;
        return css_length_serialize_number(out, "");
    }
    free(spec);
    parent = css_parent_element(el);
    if (parent != NULL) {
        /* Inside the derivation of font-weight, whose fill derived the parent's first. */
        held = css_computed_style_held(parent, CSS_PROPERTY_FONT_WEIGHT).text;
        DCHECK(held != NULL, "the parent element holds no computed font-weight, which §2.2's Initial: line "
                             "always gives it");
        w = strtod(held, NULL);
    }
    if (bolder) out = w < 350.0 ? 400.0 : w < 550.0 ? 700.0 : w < 900.0 ? 900.0 : w;
    else out = w < 100.0 ? w : w < 550.0 ? 100.0 : w < 750.0 ? 400.0 : 700.0;
    return css_length_serialize_number(out, "");
}

/* css-fonts-4 §2.3 "Font width: the font-width property" (`font-stretch` is its legacy name alias):
   `Computed value: a percentage`, each keyword mapped by that section's table. css-fonts-4 §5.2 "Matching
   font styles" narrows a family's faces by it. */
static char *computed_font_stretch(lxb_dom_element_t *el, char *spec)
{
    CssFontRange r;

    if (strchr(spec, '(') != NULL) {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, "font-stretch");

        /* §2.3's `<percentage [0,∞]>` as a math function. */
        r.lo = r.hi = css_length_math_number(css_cv_realm(el), &font, spec, &r.lo) && r.lo > 0.0 ? r.lo * 100.0 : 0.0;
    } else if (!css_font_face_width(spec, &r) || r.lo != r.hi) {
        DFAILF("`font-stretch: %s` is one width of css-fonts-4 §2.3's by its grammar and none to its reader", spec);
    }
    free(spec);
    return css_length_serialize_number(r.lo, "%");
}

/* ---- the computed value ----------------------------------------------------------------------------------- */

/* Which properties are length-shaped, and why each is, is core/css/css_property_id.h's table. */
bool css_computed_models_length(const char *name)
{
    CssPropertyId id = css_property_id_of(name);

    return id != CSS_PROPERTY_INVALID && css_property_shape(id) == CSS_COMPUTED_SHAPE_LENGTH;
}

/* Which properties are keyword-shaped is the same table's. */
bool css_computed_models_keyword(const char *name)
{
    CssPropertyId id = css_property_id_of(name);

    return id != CSS_PROPERTY_INVALID && css_property_shape(id) == CSS_COMPUTED_SHAPE_KEYWORD;
}

bool css_computed_models_align(const char *name)
{
    CssPropertyId id = css_property_id_of(name);

    return id != CSS_PROPERTY_INVALID && css_property_shape(id) == CSS_COMPUTED_SHAPE_ALIGN;
}

/* Every row of core/css/css_property_id.h's table is a property this component derives. */
bool css_computed_models(const char *name)
{
    return css_property_id_of(name) != CSS_PROPERTY_INVALID;
}

/* THE THREE CONDITIONS EVERY COMPUTED-VALUE RULE BELOW IS DERIVED UNDER. Both entries go through it, so
   neither can be reached with a property this component does not model or whose shorthands are unexpanded.

   EACH NAMES ITS PROPERTY, because the remedy these two crashes state is PER-PROPERTY and the operand is the
   whole of the address. They said "BUILD the property's own `Computed value:` line" without printing WHICH
   property, and a remedy with no object is a crash nobody can act on: the reader is told exactly what to do
   and not to what. It is the shared-helper shape one step in — there the missing address is a file:line and
   here it is the operand — and it is worse for the same reason, since every caller of this component reports
   the identical two sentences. MEASURED: a real page (MDN) aborted here after seven minutes of CPU having
   served its document and not one subresource, and the crash could not say which property to build, so the
   next diff had to be found by re-running rather than by reading. RETIREMENT: this note goes when no
   should-never-happen in this component states a per-operand remedy without printing that operand. */
static void css_cv_modelled(lxb_dom_element_t *el, const char *name)
{
    DCHECK(el != NULL && name != NULL, "a computed value was asked for with no element or no property name");
    DCHECKF(css_computed_models(name),
            "`%s`: a computed value was asked for a property this component does not derive. It answers a "
            "NAMED set (core/css/css_property_id.h's rows) and crashes outside it rather than handing back a "
            "specified value under the word `computed` — the two differ for every length-valued property, and "
            "the caller asking is a spec algorithm that reads the computed one. BUILD THAT PROPERTY'S own "
            "`Computed value:` line here, and record the shorthands that can set it in css_shorthand.c",
            name);
    DCHECKF(css_shorthand_complete_for(name),
            "`%s`: a computed value was derived for a property whose SHORTHANDS are not all expanded by "
            "css_shorthand.c, so the cascade it reads may never have looked at the declaration that set it — "
            "a `margin: 0` two lines above a `margin-top` read is invisible, and the answer is a real number "
            "with nothing to say it is the initial value. Record THAT PROPERTY in css_shorthand_complete_for",
            name);
}

/* The `border-*-width` row's side, counted top, right, bottom, left as every four-side rule in CSS states
   them, or -1 for any other row. The `border-*-style` rows are in the same order, so a width's side indexes
   its style's row. */
static int cv_border_width_side(CssPropertyId id)
{
    _Static_assert(CSS_PROPERTY_BORDER_RIGHT_WIDTH == CSS_PROPERTY_BORDER_TOP_WIDTH + 1 &&
                       CSS_PROPERTY_BORDER_BOTTOM_WIDTH == CSS_PROPERTY_BORDER_TOP_WIDTH + 2 &&
                       CSS_PROPERTY_BORDER_LEFT_WIDTH == CSS_PROPERTY_BORDER_TOP_WIDTH + 3 &&
                       CSS_PROPERTY_BORDER_RIGHT_STYLE == CSS_PROPERTY_BORDER_TOP_STYLE + 1 &&
                       CSS_PROPERTY_BORDER_BOTTOM_STYLE == CSS_PROPERTY_BORDER_TOP_STYLE + 2 &&
                       CSS_PROPERTY_BORDER_LEFT_STYLE == CSS_PROPERTY_BORDER_TOP_STYLE + 3,
                   "core/css/css_property_id.h lists the border widths and styles top, right, bottom, left");
    if (id < CSS_PROPERTY_BORDER_TOP_WIDTH || id > CSS_PROPERTY_BORDER_LEFT_WIDTH) return -1;
    return (int)(id - CSS_PROPERTY_BORDER_TOP_WIDTH);
}

/* `spec` computed by the row's own rule. CONSUMES `spec`. FALSE when it fails the row's grammar. */
static bool cv_length_of(lxb_dom_element_t *el, CssPropertyId id, char *spec, CssLength *out)
{
    const char *name = css_property_name(id);
    int side = cv_border_width_side(id);

    if (side >= 0) return computed_border_width(el, name, side, spec, out);
    /* css-ui-4 §3.2: outline-width's style does not zero it, unlike §8.5.1's border widths (Chrome 155 computes
       `outline-width: 3px` under `outline-style: none` to 3px). */
    if (id == CSS_PROPERTY_OUTLINE_WIDTH) return computed_line_width(el, name, spec, out);
    if (id == CSS_PROPERTY_OUTLINE_OFFSET) return computed_outline_offset(el, spec, out);
    if (id == CSS_PROPERTY_FONT_SIZE) return computed_font_size(el, spec, out);
    if (id == CSS_PROPERTY_LETTER_SPACING || id == CSS_PROPERTY_WORD_SPACING)
        return computed_text_spacing(el, id, spec, out);
    return computed_length(el, name, spec, out);
}

static CssLength cv_length_cascaded(lxb_dom_element_t *el, CssPropertyId id);

/* The derivation of one length-shaped computed value, made on its first ask in a hold. A `font-size` then
   takes the family change, whichever of the cascade's arms it came from. */
static CssLength cv_length(lxb_dom_element_t *el, CssPropertyId id)
{
    CssLength len = cv_length_cascaded(el, id);

    return id == CSS_PROPERTY_FONT_SIZE ? cv_font_size_generic_change(el, len) : len;
}

static CssLength cv_length_cascaded(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *name = css_property_name(id);
    int side = cv_border_width_side(id);
    CssLength len = css_cv_px(css_px(0.0));
    CssDefaulting defaulting;
    char *cascaded;
    bool ok;

    css_cv_modelled(el, name);
    cascaded = css_cv_cascaded(el, name);
    defaulting = css_defaulting_of(name, cascaded);
    /* css-values-5 "Appendix A: Arbitrary Substitution Functions" / "Resolving in Properties": "If a property,
       after property replacement, does not match its declared grammar, the declaration is invalid at
       computed-value time", which its Note makes `unset`. A declaration lexbor or css_shorthand.c validated
       never fails here, since each of their keyword grammars is a subset of the row's set. */
    if (defaulting == CSS_DEFAULTING_DECLARED) {
        if (cv_length_of(el, id, cascaded, &len)) return len;
        cascaded = NULL;
        defaulting = css_defaulting_of(name, "unset");
    }
    switch (defaulting) {
    case CSS_DEFAULTING_DECLARED:
        DFAILF("`%s`: CSS Cascade 5 §7.3.3's `unset` defaulted to a declared value", name);
        break;
    case CSS_DEFAULTING_INHERITED: {
        /* §7.3.2: "the property's specified and computed values are the inherited value" — and the inherited
           value is a `CssLength` that has ALREADY been absolutized against the environment it derives from, so
           it is taken WHOLE rather than serialized and re-parsed. The box-model lengths' computed-value line is
           "the percentage as specified or the absolute length", which is the identity over a value that is
           already one of those, and css-fonts-4 §2.5's is `an absolute length`, which is the identity over one
           too — an inherited `font-size` is a NUMBER and §2.5's keyword and percentage arms were resolved one
           node up, where their base was. The exception is a border width, whose rule reads THIS element's own
           `border-*-style` and is therefore re-applied. */
        lxb_dom_element_t *parent = css_parent_element(el);

        free(cascaded);
        if (parent != NULL) {
            CssLength inherited = css_computed_style_held(parent, id).length;

            return side >= 0 ? css_border_width_inherited(el, side, inherited) : inherited;
        }
        break;
    }
    case CSS_DEFAULTING_INITIAL:
        free(cascaded);
        break;
    }
    /* §7.1's initial value, which is also §7.2's answer for the root element: "for the root element, which has
       no parent element, the inherited value is the initial value of the property". */
    cascaded = cssom_initial_value(name);
    DCHECK(cascaded != NULL,
           "§7.1 produced no INITIAL value for a length-valued property this component models — every one of "
           "them is in lexbor's registry with an initial value, or in css_style_declaration.c's table of the "
           "eight border longhands the registry does not carry");
    ok = cv_length_of(el, id, cascaded, &len);
    DCHECKF(ok, "`%s`: the initial value fails the property's own grammar", name);
    return len;
}

CssLength css_computed_length_by(lxb_dom_element_t *el, CssPropertyId id)
{
    DCHECKF(css_property_shape(id) == CSS_COMPUTED_SHAPE_LENGTH,
           "`%s`: css_computed_length was asked for a property whose `Computed value:` line is not a LENGTH. "
           "For a KEYWORD one — `display`, `float`, `position`, `box-sizing`, `direction`, `writing-mode`, "
           "`alignment-baseline`, `baseline-source`, `caption-side`, `table-layout`, `border-collapse`, an "
           "overflow axis or a `border-*-style` — there is nothing to absolutize and nothing for a `CssPx` to "
           "carry, so the entry its row's shape names is the one to ask (`css_computed_keyword`, "
           "`css_computed_display`, or `css_computed_value` for a text row) and asking this one would report "
           "a keyword as the number zero. For `line-height` the line is a UNION of three shapes (css-inline-3 "
           "§5.1), which neither of those entries can carry; `css_computed_line_height` is its own. For "
           "`border-spacing` it "
           "is TWO absolute lengths (CSS 2.1 §17.6.1 \"The separated borders model\"), and this entry answers "
           "ONE `CssLength` with nowhere to put the second, so it would report the horizontal spacing as the "
           "whole of the property; `css_computed_border_spacing` answers the pair",
           css_property_name(id));
    return cv_value(el, id).length;
}

/* The keyword arm of the entry above, asked as a question. See css_computed_value.h for why it is one entry
   rather than two lines each caller writes, and for which spec rules ask it. */
bool css_computed_length_is_by(lxb_dom_element_t *el, CssPropertyId id, CssKeyword keyword)
{
    DCHECKF(css_keyword_set_has(css_property_keywords(id), keyword),
            "`%s` was asked whether it computes to keyword %u, which its grammar does not admit, so the answer "
            "would be false for every element",
            css_property_name(id), (unsigned)keyword);
    return css_length_is_keyword(css_computed_length_by(el, id), keyword);
}

/* ---- the KEYWORD shape: `Computed value: specified keyword` ---------------------------------------------- */

/* The keyword `spec` names, if `id`'s set holds it. CONSUMES `spec`. FALSE when it fails the row's grammar. */
static bool cv_keyword_of(CssPropertyId id, char *spec, CssKeyword *out)
{
    const char *p = spec;
    size_t n;
    CssKeyword k;

    while (*p != '\0' && isspace((unsigned char)*p)) p++;
    for (n = strlen(p); n > 0 && isspace((unsigned char)p[n - 1]); n--) { }
    k = css_keyword_of(p, n);
    free(spec);
    if (!css_keyword_set_has(css_property_keywords(id), k)) return false;
    *out = k;
    return true;
}

/* A keyword row's SPECIFIED value: CSS Cascade §7's defaulting and the parse. */
static CssKeyword cv_keyword_specified(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *name = css_property_name(id);
    CssKeyword k = CSS_KEYWORD_INVALID;
    CssDefaulting defaulting;
    char *cascaded;

    css_cv_modelled(el, name);
    cascaded = css_cv_cascaded(el, name);
    defaulting = css_defaulting_of(name, cascaded);
    /* css-values-5 "Resolving in Properties"' invalid-at-computed-value-time rule, as cv_length states it. */
    if (defaulting == CSS_DEFAULTING_DECLARED) {
        if (cv_keyword_of(id, cascaded, &k)) return k;
        defaulting = css_defaulting_of(name, "unset");
    } else {
        free(cascaded);
    }
    DCHECKF(defaulting != CSS_DEFAULTING_DECLARED, "`%s`: CSS Cascade 5 §7.3.3's `unset` defaulted to a declared "
            "value", name);
    if (defaulting == CSS_DEFAULTING_INHERITED) {
        lxb_dom_element_t *parent = css_parent_element(el);

        if (parent != NULL) return css_computed_style_held(parent, id).keyword;
    }
    /* §7.1's initial value, which is also §7.2's answer for the root element. */
    return css_property_initial_keyword(id);
}

/* css-overflow-3 §3.1: "The scroll, auto, and hidden values are known as the scrollable values of overflow." */
static bool overflow_scrollable(CssKeyword k)
{
    return k == CSS_KEYWORD_SCROLL || k == CSS_KEYWORD_AUTO || k == CSS_KEYWORD_HIDDEN;
}

/* The derivation of one keyword-shaped computed value, made on its first ask in a hold: the specified keyword,
   then the row's own value-to-value rule where its `Computed value:` line has one. The overflow axes' is
   css-overflow-3 §3.1's "usually specified value, but see text": "if the other axis specifies a scrollable
   value, a specified value of visible computes to auto, enabling scrolling in its axis". It reads the other
   axis's SPECIFIED value, so there is no recursion between the two. Blink's StyleAdjuster then computes a
   textarea's `visible` to `auto` on both axes ("Textarea considers overflow visible as auto"), which
   getComputedStyle reports (Chrome 155.0.8059.84: `auto` for a textarea with no author overflow, lane
   scratchpad paint11-chrome/selta-chrome155.txt). */
static CssKeyword cv_keyword(lxb_dom_element_t *el, CssPropertyId id)
{
    CssKeyword k = cv_keyword_specified(el, id);
    lxb_dom_node_t *n = lxb_dom_interface_node(pseudo_element_restyled_of(el));
    bool overflow = id == CSS_PROPERTY_OVERFLOW_X || id == CSS_PROPERTY_OVERFLOW_Y;

    if (overflow && k == CSS_KEYWORD_VISIBLE &&
        overflow_scrollable(cv_keyword_specified(el, id == CSS_PROPERTY_OVERFLOW_X ? CSS_PROPERTY_OVERFLOW_Y
                                                                                   : CSS_PROPERTY_OVERFLOW_X)))
        return CSS_KEYWORD_AUTO;
    if (overflow && k == CSS_KEYWORD_VISIBLE && n->ns == LXB_NS_HTML && lxb_html_tree_node_is(n, LXB_TAG_TEXTAREA))
        return CSS_KEYWORD_AUTO;
    /* Chrome 155's `resize: auto` is `both` where its textAreasAreResizable setting is on, its desktop default
       (Resize::ApplyValue). css-ui-4 §4.1 names no `auto`. */
    if (id == CSS_PROPERTY_RESIZE && k == CSS_KEYWORD_AUTO) return CSS_KEYWORD_BOTH;
    /* Chrome 159.0.8154.112 keeps the spaces typed into a `contenteditable=plaintext-only` host whatever its sheet says.
       Named residual. Not covered: a descendant that declares a collapsing value of its own, which Chrome keeps too. Next
       diff builds: `-webkit-user-modify` as an inherited property. Absence shows as: two spaces typed into
       `<div contenteditable=plaintext-only><p style="white-space:normal">` drawn as one. */
    if (id == CSS_PROPERTY_WHITE_SPACE_COLLAPSE && (k == CSS_KEYWORD_COLLAPSE || k == CSS_KEYWORD_PRESERVE_BREAKS) &&
        html_editing_host_is_plain(el))
        return CSS_KEYWORD_PRESERVE;
    if (id == CSS_PROPERTY_WEBKIT_BOX_ORIENT && k == CSS_KEYWORD_INLINE_AXIS) return CSS_KEYWORD_HORIZONTAL;
    if (id == CSS_PROPERTY_WEBKIT_BOX_ORIENT && k == CSS_KEYWORD_BLOCK_AXIS) return CSS_KEYWORD_VERTICAL;
    return k;
}

CssKeyword css_computed_keyword_by(lxb_dom_element_t *el, CssPropertyId id)
{
    DCHECKF(css_property_shape(id) == CSS_COMPUTED_SHAPE_KEYWORD,
            "`%s`: css_computed_keyword was asked for a property whose row is not KEYWORD-shaped "
            "(core/css/css_property_id.h); ask the entry its shape names",
            css_property_name(id));
    return cv_value(el, id).keyword;
}

bool css_computed_keyword_is_by(lxb_dom_element_t *el, CssPropertyId id, CssKeyword keyword)
{
    DCHECKF(css_keyword_set_has(css_property_keywords(id), keyword),
            "`%s` was asked whether it computes to keyword %u, which its grammar does not admit, so the answer "
            "would be false for every element",
            css_property_name(id), (unsigned)keyword);
    return css_computed_keyword_by(el, id) == keyword;
}

/* ---- css-inline-3 §5.1 "Line Spacing: the line-height property" -------------------------------------------- */

/* §5.1's `<number>` ARM, TOLD APART FROM ITS `<length-percentage>` ONE BY THE ABSENCE OF A UNIT. CSS Values §6
   lets a `<length>` omit its unit for ZERO and for nothing else, so a unitless value is a `<number>` — and for
   `line-height` the two shapes MEAN different things even though `0` and `0px` give the same used value: §5.1's
   own example note says a number "will lead to different line heights if descendants have different font
   sizes" while a length "will not be influenced by the font size on descendants", so the distinction is about
   what the CHILDREN inherit and not about this element's number.
   IT IS A LOOKUP OVER THE SERIALIZED CASCADED VALUE and not a second grammar: lexbor validated the declaration
   against §5.1's `Value:` line before it reached the cascade, so what arrives is one of the three forms, and
   this only has to say which. A trailing `%` is the percentage arm's, which `css_length_parse` resolves. */
static bool line_height_is_number(const char *v, double *out)
{
    char *end;
    double n;

    DCHECK(v != NULL, "§5.1's number test was asked about a NULL cascaded value");
    n = strtod(v, &end);
    if (end == v) return false;
    while (*end == ' ' || *end == '\t' || *end == '\n' || *end == '\f' || *end == '\r') end++;
    if (*end != '\0') return false;
    *out = n;
    return true;
}

/* `spec` computed by §5.1's rule. CONSUMES `spec`. FALSE when it is outside §5.1's `Value:` line,
   `normal | <number [0,∞]> | <length-percentage [0,∞]>`, which only a substitution can produce. */
static bool cv_line_height_of(lxb_dom_element_t *el, char *spec, CssLineHeight *out)
{
    CssLength len;

    out->kind = CSS_LINE_HEIGHT_NORMAL;
    if (css_cv_kw_is(spec, "normal")) { free(spec); return true; }
    if (line_height_is_number(spec, &out->number)) {
        free(spec);
        /* §5.1: "Negative values are illegal." */
        if (out->number < 0.0) return false;
        out->kind = CSS_LINE_HEIGHT_NUMBER;
        return true;
    }
    /* §5.1's `<length-percentage>`. The length arm absolutizes through the one unit table, and §6.1.1's own
       parenthesis is why `line-height` is NOT a font-affecting property there — "the other font-relative
       lengths continue to resolve against the element's own metrics when used in line-height" — so
       `line-height: 1.2em` is 1.2 times THIS element's computed font size and not its parent's. */
    /* THE PREDICATE IS THE `<length-percentage>` ONE AND NOT THE `<length>` ONE, which css_length.h warns is
       the way to turn one production into the other silently: §5.1's `Value:` line is
       `<length-percentage [0,∞]>`, and `line-height: 120%` is the commonest declaration this property has. */
    if (!css_length_is_length_percentage(spec)) {
        const bool number = css_math_matches(spec, strlen(spec), LXB_CSS_MATH_PRODUCTION_NUMBER);
        CssComputedFont slot;
        CssFontMetrics font;

        /* §5.1's `<number [0,∞]>` as a math function, whose result css-values-4 §10.12 "Range Checking" clamps. */
        if (number) {
            font = css_computed_font_metrics(&slot, el, "line-height");
            if (css_length_math_number(css_cv_realm(el), &font, spec, &out->number)) {
                out->number = out->number > 0.0 ? out->number : 0.0;
                out->kind = CSS_LINE_HEIGHT_NUMBER;
                free(spec);
                return true;
            }
        }
        free(spec);
        return false;
    }
    if (!computed_length(el, "line-height", spec, &len)) return false;
    out->kind = CSS_LINE_HEIGHT_LENGTH;
    if (len.kind == CSS_LENGTH_ABSOLUTE) {
        out->px = len.px;
        return true;
    }
    /* §5.1's `<percentage>`: "the preferred line height AND COMPUTED VALUE of the property is this percentage
       of the element's COMPUTED font-size" — so unlike every box-model percentage, this one resolves at
       computed-value time and never survives to a used value. §5.1's `Percentages:` line says the same thing
       in the shorter form, "computed relative to 1em". A math function mixing both terms resolves against the
       same basis in one step, which is what `css_length_resolve_pct` does for every other property here. */
    DCHECK(len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED,
           "a `line-height` the `<length-percentage>` test above ADMITTED came back from the parse as a "
           "keyword. The two are one question asked twice — `css_length_is_length_percentage` and "
           "`css_length_parse` walk the same productions — so a value that passes the first and is not a "
           "length, a percentage or a calculation to the second means they have come apart");
    out->px = cv_clamp_px("line-height", css_length_resolve_pct(len, css_font_size_px(el)));
    return true;
}

static CssLineHeight cv_line_height(lxb_dom_element_t *el)
{
    CssLineHeight out = { CSS_LINE_HEIGHT_NORMAL, 0.0, { 0.0, CSS_ENV_NONE, NULL } };
    CssDefaulting defaulting;
    char *cascaded;
    bool ok;

    css_cv_modelled(el, "line-height");
    if (layout_theme_resets_line_height(el)) return out;
    cascaded = css_cv_cascaded(el, "line-height");
    defaulting = css_defaulting_of("line-height", cascaded);
    /* css-values-5 "Resolving in Properties"' invalid-at-computed-value-time rule, as cv_length states it. */
    if (defaulting == CSS_DEFAULTING_DECLARED) {
        if (cv_line_height_of(el, cascaded, &out)) return out;
        defaulting = css_defaulting_of("line-height", "unset");
    } else {
        free(cascaded);
    }
    if (defaulting == CSS_DEFAULTING_INHERITED) {
        /* §7.2: "the property's specified and computed values are the inherited value", and §5.1 makes that
           value one of three shapes — so it is taken WHOLE from the parent's own answer. Serializing it would
           turn a number into text a reader could not tell from a length, which is precisely the difference
           §5.1's example says the children see. */
        lxb_dom_element_t *parent = css_parent_element(el);

        if (parent != NULL) return css_computed_style_held(parent, CSS_PROPERTY_LINE_HEIGHT).line_height;
    }
    /* §7.1's initial value, which is also §7.2's answer at the root: §5.1's `Initial:` line is `normal`. */
    cascaded = cssom_initial_value("line-height");
    DCHECK(cascaded != NULL,
           "§7.1 produced no INITIAL value for `line-height` — css-inline-3 §5.1's `Initial:` line is `normal` "
           "and lexbor's property registry carries it, so the last layer always answers");
    ok = cv_line_height_of(el, cascaded, &out);
    DCHECK(ok, "`line-height`'s initial value fails css-inline-3 §5.1's own grammar");
    return out;
}

/* `spec` by §4.2's rule. CONSUMES `spec`. FALSE outside §4.2's `<number [0,∞]> | <length [0,∞]>`, which
   only a substitution can produce. The number arm is told apart by its missing unit, as `line-height`'s is. */
static bool cv_tab_size_of(lxb_dom_element_t *el, char *spec, CssTabSize *out)
{
    CssLength len;

    out->is_number = false;
    out->number = 0.0;
    out->px = css_px(0.0);
    if (line_height_is_number(spec, &out->number)) {
        free(spec);
        out->is_number = true;
        /* §4.2: "Negative values are not allowed." */
        return out->number >= 0.0;
    }
    if (css_math_is_lone_function(spec, strlen(spec))) {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, "tab-size");

        if (css_length_math_number(css_cv_realm(el), &font, spec, &out->number)) {
            free(spec);
            out->is_number = true;
            out->number = out->number > 0.0 ? out->number : 0.0;
            return true;
        }
    }
    if (!css_length_is_length(spec)) { free(spec); return false; }
    if (!computed_length(el, "tab-size", spec, &len)) return false;
    DCHECK(len.kind == CSS_LENGTH_ABSOLUTE,
           "a `tab-size` length did not absolutize. §4.2's grammar has no percentage and no keyword, so the "
           "length parse answers an absolute length or refuses");
    out->px = len.px;
    return true;
}

static CssTabSize cv_tab_size(lxb_dom_element_t *el)
{
    CssTabSize out;
    CssDefaulting defaulting;
    char *cascaded;
    bool ok;

    css_cv_modelled(el, "tab-size");
    cascaded = css_cv_cascaded(el, "tab-size");
    defaulting = css_defaulting_of("tab-size", cascaded);
    /* css-values-5 "Resolving in Properties"' invalid-at-computed-value-time rule, as cv_length states it. */
    if (defaulting == CSS_DEFAULTING_DECLARED) {
        if (cv_tab_size_of(el, cascaded, &out)) return out;
        defaulting = css_defaulting_of("tab-size", "unset");
    } else {
        free(cascaded);
    }
    if (defaulting == CSS_DEFAULTING_INHERITED) {
        lxb_dom_element_t *parent = css_parent_element(el);

        if (parent != NULL) return css_computed_style_held(parent, CSS_PROPERTY_TAB_SIZE).tab_size;
    }
    /* §4.2's `Initial:` line is `8`. */
    ok = cv_tab_size_of(el, cssom_initial_value("tab-size"), &out);
    DCHECK(ok && out.is_number, "`tab-size`'s initial value is not css-text-3 §4.2's `8`");
    return out;
}

/* Each entry below derives the chain's un-held elements top down (cv_chain), as css_computed_length does, so
   the inherited arm of each derivation reads its parent held. */
CssTabSize css_computed_tab_size(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_TAB_SIZE).tab_size;
}

/* `spec` by css-text-4 §9.1's grammar. CONSUMES `spec`. FALSE outside it, which only a substitution can produce. The
   components stand in any order, and white space inside a function separates none. */
static bool cv_text_indent_of(lxb_dom_element_t *el, char *spec, CssTextIndent *out)
{
    const char *p = spec;
    char *length = NULL;
    bool ok = true;

    out->hanging = out->each_line = false;
    while (ok) {
        const char *start;
        size_t n;
        int depth = 0;

        p += strspn(p, " \t\r\n\f");
        if (*p == '\0') break;
        for (start = p; *p != '\0' && (depth > 0 || strchr(" \t\r\n\f", *p) == NULL); p++)
            depth += (*p == '(') - (*p == ')');
        n = (size_t)(p - start);
        if (n == 7 && strncasecmp(start, "hanging", n) == 0) {
            ok = !out->hanging;
            out->hanging = true;
        } else if (n == 9 && strncasecmp(start, "each-line", n) == 0) {
            ok = !out->each_line;
            out->each_line = true;
        } else {
            ok = length == NULL;
            if (ok) length = strndup(start, n);
            CHECK(!ok || length != NULL, "a text-indent's length could not be held");
        }
    }
    free(spec);
    if (length != NULL && !css_length_is_length_percentage(length)) ok = false;
    if (!ok || length == NULL) {
        free(length);
        return false;
    }
    return computed_length(el, "text-indent", length, &out->length);
}

static CssTextIndent cv_text_indent(lxb_dom_element_t *el)
{
    CssTextIndent out;
    CssDefaulting defaulting;
    char *cascaded;
    bool ok;

    css_cv_modelled(el, "text-indent");
    cascaded = css_cv_cascaded(el, "text-indent");
    defaulting = css_defaulting_of("text-indent", cascaded);
    /* css-values-5 "Resolving in Properties"' invalid-at-computed-value-time rule, as cv_length states it. */
    if (defaulting == CSS_DEFAULTING_DECLARED) {
        if (cv_text_indent_of(el, cascaded, &out)) return out;
        defaulting = css_defaulting_of("text-indent", "unset");
    } else {
        free(cascaded);
    }
    if (defaulting == CSS_DEFAULTING_INHERITED) {
        lxb_dom_element_t *parent = css_parent_element(el);

        if (parent != NULL) return css_computed_style_held(parent, CSS_PROPERTY_TEXT_INDENT).text_indent;
    }
    ok = cv_text_indent_of(el, cssom_initial_value("text-indent"), &out);
    DCHECK(ok, "`text-indent`'s initial value is not css-text-4 §9.1's `0`");
    return out;
}

/* `spec` by css-sizing-4 §5.1's grammar. CONSUMES `spec`. FALSE outside it, which only a substitution can produce. */
static bool cv_contain_intrinsic_of(lxb_dom_element_t *el, const char *name, char *spec, CssContainIntrinsic *out)
{
    char *axis[2];
    CssLength size;

    const bool ok = css_contain_intrinsic_specified(spec, 1, LXB_CSS_NUMBER_FORM_CSSOM, axis);

    free(spec);
    if (!ok) return false;
    out->remembers = strncmp(axis[0], "auto ", 5) == 0;
    spec = css_cv_strdup(axis[0] + (out->remembers ? 5 : 0));
    free(axis[0]);
    out->size = css_px(0.0);
    out->none = strcmp(spec, "none") == 0;
    if (out->none) {
        free(spec);
        return true;
    }
    if (!computed_length(el, name, spec, &size)) return false;
    DCHECKF(size.kind == CSS_LENGTH_ABSOLUTE, "`%s` admits no percentage and computed to one", name);
    out->size = size.px;
    return true;
}

static CssContainIntrinsic cv_contain_intrinsic_declared(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *name = css_property_name(id);
    CssContainIntrinsic out;
    CssDefaulting defaulting;
    char *cascaded;
    bool ok;

    css_cv_modelled(el, name);
    cascaded = css_cv_cascaded(el, name);
    defaulting = css_defaulting_of(name, cascaded);
    if (defaulting == CSS_DEFAULTING_DECLARED) {
        if (cv_contain_intrinsic_of(el, name, cascaded, &out)) return out;
        defaulting = css_defaulting_of(name, "unset");
    } else {
        free(cascaded);
    }
    if (defaulting == CSS_DEFAULTING_INHERITED) {
        lxb_dom_element_t *parent = css_parent_element(el);

        if (parent != NULL) return css_computed_style_held(parent, id).contain_intrinsic;
    }
    ok = cv_contain_intrinsic_of(el, name, cssom_initial_value(name), &out);
    DCHECKF(ok, "`%s`'s initial value is not css-sizing-4 §5.1's `none`", name);
    return out;
}

/* Beside `content-visibility: auto` the computed value holds the `auto` keyword whether it was declared or not: Chrome
   159.0.8154.112 answers `auto 9px` for `contain-intrinsic-size: 9px`. */
static CssContainIntrinsic cv_contain_intrinsic(lxb_dom_element_t *el, CssPropertyId id)
{
    CssContainIntrinsic v = cv_contain_intrinsic_declared(el, id);

    v.remembers = v.remembers || css_computed_keyword_is(el, "content-visibility", CSS_KEYWORD_AUTO);
    return v;
}

CssContainIntrinsic css_computed_contain_intrinsic(lxb_dom_element_t *el, bool vertical)
{
    return cv_value(el, vertical ? CSS_PROPERTY_CONTAIN_INTRINSIC_HEIGHT : CSS_PROPERTY_CONTAIN_INTRINSIC_WIDTH).contain_intrinsic;
}

CssTextIndent css_computed_text_indent(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_TEXT_INDENT).text_indent;
}

const char *css_text_indent_keywords(CssTextIndent t)
{
    return t.hanging ? t.each_line ? " hanging each-line" : " hanging" : t.each_line ? " each-line" : "";
}

CssLineHeight css_computed_line_height(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_LINE_HEIGHT).line_height;
}

/* ---- CSS 2.1 §17.6.1 "The separated borders model"'s `border-spacing` ------------------------------------- */

/* `spec` computed by §17.6.1's rule. CONSUMES `spec`. FALSE when it is outside §17.6.1's `<length>
   <length>?`, which only a substitution can produce: lexbor's registry does not carry the property, and
   core/css/css_shorthand.c's grammar canonicalizes a declared pair to one space. */
static bool cv_border_spacing_of(lxb_dom_element_t *el, char *spec, CssBorderSpacing *out)
{
    char *sp, *first, *second;
    CssLength h, v;
    bool ok;

    sp = strchr(spec, ' ');
    if (sp == NULL) {
        /* §17.6.1: "If one length is specified, it gives both the horizontal and vertical spacing." */
        first = css_cv_strdup(spec);
        second = css_cv_strdup(spec);
    } else {
        /* §17.6.1: "If two are specified, the first gives the horizontal spacing and the second the vertical
           spacing." */
        *sp = '\0';
        first = css_cv_strdup(spec);
        second = css_cv_strdup(sp + 1);
    }
    free(spec);
    if (strchr(second, ' ') != NULL || !css_length_is_length(first) || !css_length_is_length(second)) {
        free(first);
        free(second);
        return false;
    }
    h = v = css_cv_px(css_px(0.0));
    ok = computed_length(el, "border-spacing", first, &h);
    ok = computed_length(el, "border-spacing", second, &v) && ok;
    if (!ok) return false;
    /* §17.6.1's `Percentages:` line is `N/A` and its `Value:` line admits no keyword, so BOTH components
       absolutize — there is no arm of this property's computed value that survives as anything else. A
       percentage or a calculation reaching here is the grammar and this derivation having come apart, and
       reading `.px` past one would report a length the declaration does not state: `css_length.h` keeps a
       calculation's unresolved percentage in `pct` and its dimension residue in `px`, so the number would be
       real, wrong, and indistinguishable from a measured one. */
    DCHECK(ok && h.kind == CSS_LENGTH_ABSOLUTE && v.kind == CSS_LENGTH_ABSOLUTE,
           "a `border-spacing` component computed to something that is not an absolute length, and CSS 2.1 "
           "§17.6.1 \"The separated borders model\" defines no such value: its `Value:` line is `<length> "
           "<length>?` and its `Percentages:` line is `N/A`. core/css/css_shorthand.c's grammar admits a "
           "component only where `css_length_is_length` does, and that predicate answers TRUE for a MATH "
           "FUNCTION on its css-values-4 §10.9 \"Type Checking\" type — which it computes with no property "
           "context, so a `calc()` mixing a percentage into a length type passes it and arrives here as "
           "CSS_LENGTH_CALCULATED. NARROW THE GRAMMAR rather than widening this: §17.6.1 resolves percentages "
           "against nothing, so the declaration is invalid and belongs dropped at the cascade");
    /* §17.6.1: "Lengths may not be negative." A negative literal is a declaration css-values-4 §5.1 drops at
       parse, and a math function's result is clamped by computed_length to the row's range, so neither
       component can be negative here. */
    DCHECK(h.px.px >= 0.0 && v.px.px >= 0.0,
           "a `border-spacing` component computed NEGATIVE past computed_length's range clamp — CSS 2.1 "
           "§17.6.1 \"The separated borders model\" states \"Lengths may not be negative\" and the row's range "
           "is NON_NEGATIVE, so the row and the clamp have come apart");
    out->horizontal = h.px;
    out->vertical = v.px;
    return true;
}

static CssBorderSpacing cv_border_spacing(lxb_dom_element_t *el)
{
    CssBorderSpacing out = { css_px(0.0), css_px(0.0) };
    CssDefaulting defaulting;
    char *cascaded;
    bool ok;

    css_cv_modelled(el, "border-spacing");
    cascaded = css_cv_cascaded(el, "border-spacing");
    defaulting = css_defaulting_of("border-spacing", cascaded);
    /* css-values-5 "Resolving in Properties"' invalid-at-computed-value-time rule, as cv_length states it. */
    if (defaulting == CSS_DEFAULTING_DECLARED) {
        if (cv_border_spacing_of(el, cascaded, &out)) return out;
        defaulting = css_defaulting_of("border-spacing", "unset");
    } else {
        free(cascaded);
    }
    if (defaulting == CSS_DEFAULTING_INHERITED) {
        /* §7.2: "the property's specified and computed values are the inherited value", and §17.6.1 makes that
           value TWO ABSOLUTE LENGTHS — so it is taken WHOLE from the parent's own answer. Serializing it and
           re-parsing it here would resolve a `1em` against THIS element's font size, and the value being
           inherited was absolutized against the PARENT's; §17.6's `Inherited: yes` is what makes that reachable
           on every table in a document whose `body` declares one. */
        lxb_dom_element_t *parent = css_parent_element(el);

        if (parent != NULL) return css_computed_style_held(parent, CSS_PROPERTY_BORDER_SPACING).border_spacing;
    }
    /* §7.1's initial value, which is also §7.2's answer at the root: §17.6.1's `Initial:` line is `0`. */
    cascaded = cssom_initial_value("border-spacing");
    DCHECK(cascaded != NULL,
           "§7.1 produced no INITIAL value for `border-spacing`. CSS 2.1 §17.6.1 \"The separated borders "
           "model\"' `Initial:` line is `0` and lexbor's property registry does not carry the property at all, "
           "so the value comes from core/css/css_style_declaration.c's table of the initial values the registry "
           "does not have — a NULL here is that row missing, and the answer would be no spacing rather than a "
           "spacing of zero, which are different facts about a table nobody declared one on");
    ok = cv_border_spacing_of(el, cascaded, &out);
    DCHECK(ok, "`border-spacing`'s initial value fails CSS 2.1 §17.6.1's own grammar");
    return out;
}

CssBorderSpacing css_computed_border_spacing(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_BORDER_SPACING).border_spacing;
}

/* css-transforms-1 §3 "The transform Property"'s `Computed value:` line, "as specified, but with lengths made
   absolute". A percentage stays as specified (css-values-4 §10.11 "Computed Value"): §5's reference box is a layout. A
   declared value outside §7's grammar is the declaration CSS Syntax §2.2 "Error Handling" drops, which leaves `none`,
   NULL here. The caller owns the answer. */
static CssTransformList *cv_transform_list(lxb_dom_element_t *el)
{
    const CssTransformList *held;
    CssTransformList *out;
    CssComputedFont slot;
    CssFontMetrics font;
    lxb_dom_element_t *parent;
    char *cascaded;
    bool ok;

    css_cv_modelled(el, "transform");
    cascaded = css_cv_cascaded(el, "transform");
    switch (css_defaulting_of("transform", cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        break;
    case CSS_DEFAULTING_INHERITED:
        free(cascaded);
        parent = css_parent_element(el);
        held = parent != NULL ? css_computed_style_held(parent, CSS_PROPERTY_TRANSFORM).transform_list : NULL;
        if (held == NULL) return NULL;
        out = cv_owned(held, sizeof *held);
        out->fn = cv_owned(held->fn, held->n * sizeof *held->fn);
        return out;
    case CSS_DEFAULTING_INITIAL:
        free(cascaded);
        return NULL;
    }
    if (css_cv_is(cascaded, "none")) {
        free(cascaded);
        return NULL;
    }
    out = lexbor_calloc(1, sizeof *out);
    CHECK(out != NULL, "css-transforms-1 §3: OOM holding a computed <transform-list>");
    font = css_computed_font_metrics(&slot, el, "transform");
    ok = css_transform_list_parse(css_cv_realm(el), &font, cascaded, out);
    free(cascaded);
    if (ok) return out;
    free(out);
    return NULL;
}

const CssTransformList *css_computed_transform_list(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_TRANSFORM).transform_list;
}

bool css_computed_grid_track_list(lxb_dom_element_t *el, const char *name, CssGridTrackList *out)
{
    char *cascaded;
    CssComputedFont slot;
    CssFontMetrics font;
    bool parsed = false;

    DCHECK(el != NULL && out != NULL, "a computed track list was asked for with no element or nowhere to put it");
    DCHECKF(strcmp(name, "grid-template-columns") == 0 || strcmp(name, "grid-template-rows") == 0,
            "`%s` is not one of css-grid-1 §7.2's two track-list properties", name);
    out->tracks = NULL;
    out->n = 0;
    out->names = NULL;
    out->nnames = 0;
    out->subgrid = false;
    cascaded = css_cv_cascaded(el, name);
    switch (css_defaulting_of(name, cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        font = css_computed_font_metrics(&slot, el, name);
        parsed = css_grid_track_list_parse(css_cv_realm(el), &font, cascaded, out);
        break;
    case CSS_DEFAULTING_INHERITED:
        DFAILF("`%s: inherit`, whose value is the parent's computed track list (CSS Cascade 5 §7.2 \"Inheritance\"). "
               "BUILD that read", name);
        break;
    case CSS_DEFAULTING_INITIAL:
        break;
    }
    free(cascaded);
    return parsed;
}

bool css_computed_grid_is_subgrid(lxb_dom_element_t *el, bool rows)
{
    const char *name = rows ? "grid-template-rows" : "grid-template-columns";
    char *cascaded = css_cv_cascaded(el, name);
    bool may = cascaded != NULL && css_defaulting_of(name, cascaded) == CSS_DEFAULTING_DECLARED && strcasestr(cascaded, "subgrid");
    CssGridTrackList list;

    free(cascaded);
    if (!may || !css_computed_grid_track_list(el, name, &list)) return false;
    may = list.subgrid;
    css_grid_track_list_free(&list);
    return may;
}

void css_computed_grid_auto_tracks(lxb_dom_element_t *el, const char *name, CssGridTrackList *out)
{
    char *cascaded;
    CssComputedFont slot;
    CssFontMetrics font;
    lxb_dom_element_t *parent;
    bool parsed = false;

    DCHECK(el != NULL && out != NULL, "a computed implicit track size was asked for with no element or no out");
    DCHECKF(strcmp(name, "grid-auto-columns") == 0 || strcmp(name, "grid-auto-rows") == 0,
            "`%s` is not one of css-grid-1 §7.6's two implicit track sizing properties", name);
    cascaded = css_cv_cascaded(el, name);
    font = css_computed_font_metrics(&slot, el, name);
    switch (css_defaulting_of(name, cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        parsed = css_grid_track_sizes_parse(css_cv_realm(el), &font, cascaded, out);
        break;
    case CSS_DEFAULTING_INHERITED:
        /* CSS Cascade 5 §7.2 "Inheritance": the parent's computed value, which the root has none of. */
        parent = css_parent_element(el);
        if (parent != NULL) {
            free(cascaded);
            css_computed_grid_auto_tracks(parent, name, out);
            return;
        }
        break;
    case CSS_DEFAULTING_INITIAL:
        break;
    }
    free(cascaded);
    if (!parsed) parsed = css_grid_track_sizes_parse(css_cv_realm(el), &font, "auto", out);
    DCHECKF(parsed && out->n >= 1, "`%s`'s initial value `auto` did not parse as css-grid-1 §7.6's <track-size>+",
            name);
}

/* css-grid-1 §7.7's computed `grid-auto-flow`, over core/css/css_grid_template.h's grammar asked again after
   css-values-5's substitution: a value it refuses is invalid at computed-value time and computes as `unset`, here the
   initial `row`. */
static CssGridAutoFlow cv_grid_auto_flow(lxb_dom_element_t *el)
{
    CssGridAutoFlow flow = { false, false };
    lxb_dom_element_t *parent;
    char *cascaded = css_cv_cascaded(el, "grid-auto-flow"), *canonical = NULL;

    switch (css_defaulting_of("grid-auto-flow", cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        canonical = css_grid_template_longhand_value("grid-auto-flow", cascaded);
        break;
    case CSS_DEFAULTING_INHERITED:
        parent = css_parent_element(el);
        if (parent != NULL) flow = css_computed_style_held(parent, CSS_PROPERTY_GRID_AUTO_FLOW).grid_auto_flow;
        break;
    case CSS_DEFAULTING_INITIAL:
        break;
    }
    free(cascaded);
    if (canonical == NULL) return flow;
    flow.column = strncmp(canonical, "column", 6) == 0;
    flow.dense = strstr(canonical, "dense") != NULL;
    DCHECKF(strcmp(canonical, flow.column ? (flow.dense ? "column dense" : "column")
                                          : (flow.dense ? "dense" : "row")) == 0,
            "css_grid_template.c's canonical grid-auto-flow `%s` is none of the four forms it serializes",
            canonical);
    free(canonical);
    return flow;
}

CssGridAutoFlow css_computed_grid_auto_flow(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_GRID_AUTO_FLOW).grid_auto_flow;
}

/* A computed grid line's integer, as Chrome 155.0.8059.84 computes it (css19-chrome/gp1-gp4 in the lane
   scratchpad): clamped to [-10000000, 10000000], a span's to at least 1, and a line's zero, which only a math
   function can reach, to 1. */
static long cv_grid_line_clamp(const CssGridLine *l, double n)
{
    if (n > 10000000.0) n = 10000000.0;
    if (n < -10000000.0) n = -10000000.0;
    if (l->kind == CSS_GRID_LINE_SPAN ? n < 1.0 : n == 0.0) n = 1.0;
    return (long)n;
}

/* css-grid-1 §8.3's computed line, over core/css/css_grid_placement.h's grammar asked again after css-values-5's
   substitution: a value it refuses is invalid at computed-value time and computes as `unset`, here the initial
   `auto`. The caller owns the name. */
static CssGridLine cv_grid_line(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *name = css_property_name(id);
    CssGridLine out = { CSS_GRID_LINE_AUTO, false, 0, NULL, NULL };
    lxb_dom_element_t *parent;
    char *cascaded = css_cv_cascaded(el, name);

    switch (css_defaulting_of(name, cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        (void)css_grid_line_parse(cascaded, strlen(cascaded), &out);
        break;
    case CSS_DEFAULTING_INHERITED:
        parent = css_parent_element(el);
        if (parent != NULL) out = css_computed_style_held(parent, id).grid_line;
        if (out.name != NULL) out.name = css_cv_strdup(out.name);
        break;
    case CSS_DEFAULTING_INITIAL:
        break;
    }
    free(cascaded);
    if (out.math != NULL) {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
        CssLengthMathLeaves leaves = { css_cv_realm(el), &font };
        CssMathResolver res = { css_length_math_leaf, &leaves, leaves.realm };
        CssMathValue v;
        double n = 0.0;

        if (css_math_eval(out.math, strlen(out.math), &res, LXB_CSS_MATH_PRODUCTION_INTEGER, &v)) n = v.num.px;
        else DFAILF("`%s: %s`: an <integer> math function the grid-line grammar admitted does not evaluate as one",
                    name, out.math);
        out.integer = cv_grid_line_clamp(&out, n);
        free(out.math);
        out.math = NULL;
    } else if (out.has_integer) {
        out.integer = cv_grid_line_clamp(&out, (double)out.integer);
    }
    return out;
}

CssGridLine css_computed_grid_line(lxb_dom_element_t *el, CssPropertyId id)
{
    DCHECKF(css_property_shape(id) == CSS_COMPUTED_SHAPE_GRID_LINE,
            "`%s` is not one of css-grid-1 §8.3's four line-based placement properties", css_property_name(id));
    return cv_value(el, id).grid_line;
}

bool css_computed_grid_template_areas(lxb_dom_element_t *el, CssGridTemplateAreas *out)
{
    char *cascaded;
    bool parsed = false;

    DCHECK(el != NULL && out != NULL, "a computed grid template was asked for with no element or nowhere to put it");
    out->areas = NULL;
    out->n = out->rows = out->columns = 0;
    cascaded = css_cv_cascaded(el, "grid-template-areas");
    switch (css_defaulting_of("grid-template-areas", cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        parsed = css_grid_template_areas_parse(cascaded, out);
        break;
    case CSS_DEFAULTING_INHERITED:
        DFAIL("`grid-template-areas: inherit`, whose value is the parent's computed template (CSS Cascade 5 §7.2 "
              "\"Inheritance\"). BUILD that read");
        break;
    case CSS_DEFAULTING_INITIAL:
        break;
    }
    free(cascaded);
    return parsed;
}

/* The `i`th top-level component of `text`, newly allocated, or NULL when it has fewer; `*count` is how many it
   has. Parentheses group, so a math function with spaces is one component. */
static char *css_cv_component(const char *text, int i, int *count)
{
    const char *s = text, *from = NULL;
    char *out = NULL;
    int depth = 0, k = 0;

    for (;; s++) {
        bool space = *s == '\0' || (depth == 0 && isspace((unsigned char)*s));

        if (*s == '(') depth++;
        if (*s == ')' && depth > 0) depth--;
        if (!space && from == NULL) from = s;
        if (space && from != NULL) {
            if (k == i) {
                out = lexbor_malloc((size_t)(s - from) + 1);
                CHECK(out != NULL, "out of memory copying one component of a declared value");
                memcpy(out, from, (size_t)(s - from));
                out[s - from] = '\0';
            }
            k++;
            from = NULL;
        }
        if (*s == '\0') break;
    }
    *count = k;
    return out;
}

/* One spacing's used length, a percentage "relative to used font-size", as a Blink TextRunLayoutUnit holds it:
   1/65536 px, cut toward zero. */
static CssPx cv_text_spacing_px(lxb_dom_element_t *el, const char *name)
{
    CssLength len = css_computed_length(el, name);
    CssPx px;
    double cut;

    if (css_length_is_keyword(len, CSS_KEYWORD_NORMAL)) return css_px(0.0);
    px = len.kind == CSS_LENGTH_ABSOLUTE ? len.px : css_length_resolve_pct(len, css_font_size_px(el));
    if (px.px == 0.0) return px;
    /* A cut below one unit, after Blink's `float` has rounded the length by at most one part in 2^24. */
    cut = 1.0 / 65536.0 + fabs(px.px) / 16777216.0;
    return css_px_atom_enclosed("Blink TextRunLayoutUnit: trunc(px * 65536) / 65536", px, -cut, cut,
                                trunc((double)(float)px.px * 65536.0) / 65536.0);
}

CssPx css_letter_spacing_px(lxb_dom_element_t *el) { return cv_text_spacing_px(el, "letter-spacing"); }
CssPx css_word_spacing_px(lxb_dom_element_t *el) { return cv_text_spacing_px(el, "word-spacing"); }

bool css_computed_gap(lxb_dom_element_t *el, bool rows, CssLength *out)
{
    CssLength gap;

    DCHECK(el != NULL && out != NULL, "a computed gap was asked for with no element or nowhere to put it");
    gap = css_computed_length(el, rows ? "row-gap" : "column-gap");
    if (css_length_is_keyword(gap, CSS_KEYWORD_NORMAL)) return false;
    *out = gap;
    return true;
}

void css_computed_border_radius(lxb_dom_element_t *el, int corner, CssLength out[2])
{
    static const char *const NAMES[4] = {
        "border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius",
        "border-bottom-left-radius",
    };
    char *text, *part;
    int i, count = 0;

    DCHECK(el != NULL && out != NULL && corner >= 0 && corner < 4,
           "a computed border radius was asked with no element, nowhere to put it, or a corner outside the four");
    out[0] = out[1] = (CssLength){ .kind = CSS_LENGTH_ABSOLUTE, .px = css_px(0.0) };
    text = css_cv_cascaded(el, NAMES[corner]);
    if (text == NULL) return;
    switch (css_defaulting_of(NAMES[corner], text)) {
    case CSS_DEFAULTING_INITIAL:
        break;
    case CSS_DEFAULTING_INHERITED: {
        lxb_dom_element_t *parent = css_parent_element(el);

        if (parent != NULL) {
            const double k = cv_length_zoom(el) / css_effective_zoom(parent);

            css_computed_border_radius(parent, corner, out);
            for (i = 0; k != 1.0 && i < 2; i++) out[i].px = css_px_scale(out[i].px, k);
        }
        break;
    }
    case CSS_DEFAULTING_DECLARED: {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, NAMES[corner]);

        /* Lexbor's grammar for the longhand admitted the declaration, so each of its one or two components is a
           non-negative `<length-percentage>`; "If the second value is omitted it is copied from the first." */
        for (i = 0; i < 2; i++) {
            part = css_cv_component(text, i, &count);
            DCHECKF(count == 1 || count == 2, "`%s: %s` has %d components where lexbor's grammar admits one or two",
                    NAMES[corner], text, count);
            if (part == NULL) { out[1] = out[0]; break; }
            if (!css_length_parse(css_cv_realm(el), &font, part, CSS_KEYWORDS_NONE, &out[i])) {
                out[i] = (CssLength){ .kind = CSS_LENGTH_ABSOLUTE, .px = css_px(0.0) };
                DFAILF("`%s: %s`'s component `%s` is not a `<length-percentage>` css_length.c parses, though "
                       "lexbor's grammar admitted it. BUILD the unit css_length.c lacks", NAMES[corner], text, part);
            }
            free(part);
        }
        break;
    }
    }
    free(text);
}

/* css-lists-3 §3.3 "Image Markers: the list-style-image property"' `Computed value:` line, which is a
   KEYWORD AND TWO ARMS rather than one rule: "the keyword noneor the computed <image>" — whose absent
   space is the draft's own, §3.3's table closing an `<a>` against the next word (see the by-name dispatch's
   own note on this, which is where the reason is written out).
   THE KEYWORD IS ANSWERED FIRST AND NOT THROUGH THE `<image>` PRODUCTION, because it is not in it.
   §3.3's `Value:` line is `<image> | none`, so `none` is the PROPERTY's own term, and
   core/css/css_image.h refuses it by name for exactly that reason — asking that entry about it would be
   asking css-images-3 §2 "Image Values: the <image> type"'s grammar a question about a keyword belonging to
   the property. It is also what every element no declaration reached answers, by §3.3's `Initial:` line of
   `none` and core/css/css_style_declaration.c's row for it.
   THE `<url>` ARM IS AS-SPECIFIED HERE, AND THAT IS A SENTENCE OF THE STANDARD RATHER THAN A SHORTCUT.
   css-values-4 §4.5.1 "Relative URLs" states the resolution — "When a <url> appears in the computed value of
   a property, it is resolved to an absolute URL" — and then states the answer for when it cannot be done:
   "The computed value of a URL that the UA cannot resolve to an absolute URL is the specified value." This
   engine cannot resolve one in the cascade, and that is a DECISION rather than an omission:
   core/css/css_font_src.h holds a url as the page spelled it and assigns resolution to the fetching
   component. §4.5.1 also names the base a style sheet's urls resolve against — "For CSS style sheets, the
   base URL is that of the style sheet itself, not that of the styled source document" — and that base is a
   NAMED RESIDUAL at core/css/css_style_sheet.c's CSSOM §6.1 step 3, so resolving against the DOCUMENT's base
   url would be a WRONG absolute url rather than a narrower answer than one.
   THE `<gradient>` ARM IS NOT, by css-images-3 §2's own last sentence: "A computed <image> value is the
   specified value with any <url>s, <color>s, and <length>s computed". A `linear-gradient(red, blue)` has a
   `<color>` to compute, so handing back the author's bytes would be a specified value under the word
   computed — the one thing `css_cv_modelled` above exists to refuse. IT IS A CRASH AND NOT A RESIDUAL
   BECAUSE THE ANSWER IS WRONG NOW rather than narrower, and the composition it names is this file's to make:
   core/css/css_color.h computes the `<color>`s and core/css/css_length.h the `<length>`s, over a notation
   core/css/css_image.c has only validated.
   THE SPLIT IS ROUTED TO AND NOT DECIDED HERE. `css_image_kind` answers which arm of §2's production one
   component value took, over the SAME walk `css_image_is_image` is a predicate over — so this rule and
   core/css/css_shorthand.c's §3.3 grammar, which admits a value through that predicate, cannot come to
   disagree about whether `radial-gradient(circle at left, red, blue)` is an image.
   THE SWITCH IS EXHAUSTIVE AND CARRIES NO `default:` ON PURPOSE: core/css/css_image.h's banner records
   css-images-4 §2 "2D Image Values: the <image> type"'s FOUR extra arms as NOT BUILT, so the day a fifth
   `CssImageKind` lands `-Wswitch` names this site — which `-Wall` is not needed for and which the quiet list
   in engine/build.mjs does not suppress, both measured.
   OWNED: `spec` is this function's to return or to free. */
/* css-fonts-4 §2.1 "Font family: the font-family property": `Computed value: list, each item a string and/or
   <generic-font-family> keywords`, which is the specified list, serialized again as a substitution may have written it. A text
   outside §2.1's grammar can reach here only through a substitution, and css-values-5 makes that invalid at
   computed-value time: the property behaves as `unset`, which for an inherited property is the parent's
   computed value, or the initial value at the root. Its reader is core/fonts/font_matching.h.
   OWNED: `spec` is this function's to return or to free. */
static char *computed_font_family(lxb_dom_element_t *el, char *spec)
{
    lxb_dom_element_t *parent;
    char *family = css_wide_keyword(spec) ? NULL : css_font_family_value(spec);

    free(spec);
    if (family != NULL) return family;
    parent = css_parent_element(el);
    if (parent == NULL) return cssom_initial_value("font-family");
    /* Inside the derivation of `font-family`, whose fill derived the parent's first. */
    spec = css_computed_style_held(parent, CSS_PROPERTY_FONT_FAMILY).text;
    return spec != NULL ? css_cv_strdup(spec) : NULL;
}

/* css-contain-2 §2 "Strong Containment: the contain property"'s `Computed value:` line, "the keyword none or
   one or more of size, layout, style, paint", over core/css/css_contain.h's grammar. The declaration was
   admitted by that grammar (core/css/css_shorthand.h's longhand hook), so a value outside it here came through
   an arbitrary substitution function and is invalid at computed-value time: `unset`, which for this
   non-inherited property is `none`. */
static char *computed_contain(char *spec)
{
    unsigned bits = 0;
    bool ok = css_contain_parse(spec, &bits);

    free(spec);
    return css_contain_serialize(ok ? bits : 0);
}

/* CSS Conditional 5 §5.1's `Computed value: specified keyword` and §5.2's "the keyword none, or an ordered list
   of identifiers", over core/css/css_container.h's grammars. As for `contain`, a value outside them here came
   through a substitution function and is invalid at computed-value time: the initial value, since neither
   property is inherited. */
static char *computed_container_type(char *spec)
{
    unsigned bits = 0;
    bool ok = css_container_type_parse(spec, &bits);

    free(spec);
    return css_container_type_serialize(ok ? bits : 0);
}

static char *computed_container_name(char *spec)
{
    char *out = css_container_name_specified(spec);

    free(spec);
    return out != NULL ? out : css_cv_strdup("none");
}

/* css-transforms-1 §4's computed `transform-origin` over core/css/css_transform_origin.h's grammar, and
   css-transforms-2 §9's `perspective-origin` and css-images-3 §4.6's `object-position` over core/css/css_perspective.h's
   one position, `Initial: 50% 50%` for a value outside it. The caller owns the answer. */
static CssTransformOrigin *cv_origin(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *name = css_property_name(id);
    CssTransformOrigin o = css_transform_origin_initial();
    CssComputedFont slot;
    CssFontMetrics font;
    lxb_dom_element_t *parent;
    char *cascaded;

    css_cv_modelled(el, name);
    cascaded = css_cv_cascaded(el, name);
    switch (css_defaulting_of(name, cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        font = css_computed_font_metrics(&slot, el, name);
        if (id == CSS_PROPERTY_TRANSFORM_ORIGIN) (void)css_transform_origin_parse(css_cv_realm(el), &font, cascaded, &o);
        else (void)css_perspective_origin_parse(css_cv_realm(el), &font, cascaded, &o);
        break;
    case CSS_DEFAULTING_INHERITED:
        parent = css_parent_element(el);
        if (parent != NULL) o = *css_computed_style_held(parent, id).origin;
        break;
    case CSS_DEFAULTING_INITIAL:
        break;
    }
    free(cascaded);
    return cv_owned(&o, sizeof o);
}

/* css-viewport-1 §4's computed `zoom`: "A 0 value is treated as if it was 1", and `normal` is 1. */
static CssZoom cv_zoom(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = css_parent_element(el);
    char *cascaded = css_cv_cascaded(el, "zoom");
    CssZoom out = { 1.0, 1.0, 1.0 };

    switch (css_defaulting_of("zoom", cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        if (strchr(cascaded, '(') != NULL) {
            CssComputedFont slot;
            CssFontMetrics font = css_computed_font_metrics(&slot, el, "zoom");

            if (!css_length_math_number(css_cv_realm(el), &font, cascaded, &out.own)) out.own = 1.0;
        } else if (!css_cv_is(cascaded, "normal")) {
            out.own = strtod(cascaded, NULL) / (cascaded[strlen(cascaded) - 1] == '%' ? 100.0 : 1.0);
        }
        if (!(out.own > 0.0) || !isfinite(out.own)) out.own = 1.0;
        break;
    case CSS_DEFAULTING_INHERITED:
        if (parent != NULL) out.own = css_computed_style_held(parent, CSS_PROPERTY_ZOOM).zoom.own;
        break;
    case CSS_DEFAULTING_INITIAL:
        break;
    }
    free(cascaded);
    out.current = out.effective = out.own;
    if (parent != NULL) {
        const CssZoom over = css_computed_style_held(parent, CSS_PROPERTY_ZOOM).zoom;

        out.current *= over.current;
        /* An outermost svg scales what it holds as a whole (core/paint/svg_paint.c), so no length inside it is scaled again. */
        if (lxb_dom_interface_node(el)->ns == LXB_NS_SVG && lxb_dom_interface_node(parent)->ns == LXB_NS_SVG) out.effective = 1.0;
        else out.effective *= over.effective;
    }
    return out;
}

/* css-transforms-2 §8's computed `perspective`, `none` for a value outside its grammar. */
static CssPerspective cv_perspective(lxb_dom_element_t *el)
{
    CssPerspective out = { true, css_px(0.0) };
    CssComputedFont slot;
    CssFontMetrics font;
    lxb_dom_element_t *parent;
    char *cascaded;

    css_cv_modelled(el, "perspective");
    cascaded = css_cv_cascaded(el, "perspective");
    switch (css_defaulting_of("perspective", cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        font = css_computed_font_metrics(&slot, el, "perspective");
        out.none = !css_perspective_parse(css_cv_realm(el), &font, cascaded, &out.depth);
        break;
    case CSS_DEFAULTING_INHERITED:
        parent = css_parent_element(el);
        if (parent != NULL) out = css_computed_style_held(parent, CSS_PROPERTY_PERSPECTIVE).perspective;
        break;
    case CSS_DEFAULTING_INITIAL:
        break;
    }
    free(cascaded);
    return out;
}

bool css_computed_transform_style_is_preserve_3d(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_TRANSFORM_STYLE).keyword == CSS_KEYWORD_PRESERVE_3D;
}

/* A property whose value is one `<number>` or `<integer>` beside keywords, and whose `Computed value:` line is the
   specified value: a math function is resolved, an `<integer>`'s to the nearest one (css-values-4 §10.9 "Type
   Checking"), and clamped to the property's range, which starts at `lo`. CONSUMES `spec`. */
static char *css_cv_number(lxb_dom_element_t *el, const char *name, char *spec, bool integer, double lo)
{
    CssComputedFont slot;
    CssFontMetrics font;
    double v;

    if (strchr(spec, '(') == NULL) return spec;
    font = css_computed_font_metrics(&slot, el, name);
    if (!css_length_math_number(css_cv_realm(el), &font, spec, &v)) {
        DFAILF("`%s: %s` was parsed as a number's math function and resolves to no number", name, spec);
        return spec;
    }
    free(spec);
    if (integer) v = fmin(fmax(floor(v + 0.5), (double)INT_MIN), (double)INT_MAX);
    return css_length_serialize_number(fmax(v, lo), "");
}

/* css-color-4 §3.3 "Transparency: the opacity property": `<opacity-value> = <number> | <percentage>`, with
   "Percentages: map to the range [0,1]" and `Computed value: specified number, clamped to the range [0,1]`.
   A value that fails the grammar here is a substituted `var()` (lexbor validated every other declaration), which
   css-values-5 makes invalid at computed-value time and so `unset`: the initial 1, as opacity is not inherited.
   CONSUMES `spec`. */
static char *css_cv_opacity(lxb_dom_element_t *el, char *spec)
{
    size_t n = strlen(spec);
    double v = 1.0;
    char *end = NULL;

    if (strchr(spec, '(') != NULL) {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, "opacity");

        if (!css_length_math_number(css_cv_realm(el), &font, spec, &v)) v = 1.0;
    }
    else if (n > 0) {
        v = strtod(spec, &end);
        if (end == spec + n - 1 && *end == '%') v /= 100.0;
        else if (end != spec + n) v = 1.0;
    }
    free(spec);
    return css_length_serialize_number(v < 0.0 ? 0.0 : v > 1.0 ? 1.0 : v, "");
}

/* An inherited SVG 2 §13 property's value where its specified value is invalid at computed-value time (css-values-5
   "Resolving in Properties": the property computes as `unset`): the parent's computed value, or the initial
   value at the root. CONSUMES `spec`. */
static bool css_cv_mentions_currentcolor(const char *spec);

/* SVG 2 §13.2's `<paint>`: `Computed value: as specified, but with <color> values computed and <url> values made
   absolute`. The colour, or a URL's fallback colour, is resolved in the element's used colour scheme as CSS
   Color 4 §15 computes a colour, so a descendant inherits the colour and not a light-dark() or system colour to
   re-resolve; `currentcolor` computes to itself and svg_paint resolves it against the element using it. Chrome
   155 reads `stroke: url(#g) red` back as `url("#g") rgb(255, 0, 0)` (paint5-chrome/paint-chrome155.txt).
   CONSUMES `spec`.
   Named residual: the URL is not made absolute against the style sheet's base. The next diff resolves it when
   the cascade carries each declaration's base URL. Its absence shows as `stroke: url(pat.svg#p)` reading back
   relative where Chrome reads an absolute URL. */
static char *css_cv_svg_paint(lxb_dom_element_t *el, CssPropertyId id, char *spec)
{
    const lxb_css_property_fill_t *paint;
    const lxb_css_rule_declaration_t *d;
    CssColor current, *cur = NULL, c;
    char text[CSS_COLOR_FUNCTION_MAX], *url = NULL, *out;
    size_t keep = 0, n;
    CssValueParse vp;
    bool ok;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, id == CSS_PROPERTY_FILL ? LXB_CSS_PROPERTY_FILL : LXB_CSS_PROPERTY_STROKE, spec,
                        strlen(spec));
    DCHECKF(d != NULL, "`%s: %s`: a <paint> the cascade carries does not parse back through lexbor's own row",
            css_property_name(id), spec);
    paint = d != NULL ? d->u.fill : NULL;
    if (paint == NULL || !(paint->type == LXB_CSS_VALUE__COLOR ||
                           (paint->type == LXB_CSS_VALUE__URL && paint->fallback == LXB_CSS_VALUE__COLOR)) ||
        paint->color.type == LXB_CSS_VALUE_CURRENTCOLOR) {
        css_value_parse_end(&vp);
        return spec;
    }
    /* A URL with a fallback keeps the URL, serialized by CSSOM §2.1, before the computed colour. */
    if (paint->type == LXB_CSS_VALUE__URL) {
        url = css_serialize_url((const char *)paint->url.data, paint->url.length);
        keep = strlen(url) + 1;
    }
    if (css_cv_mentions_currentcolor(spec) && css_used_color(el, "color", &current)) cur = &current;
    ok = css_color_resolve_parsed(&paint->color, cur, css_element_color_scheme(el), &c);
    css_value_parse_end(&vp);
    DCHECKF(ok, "`%s`: a <paint>'s colour lexbor typed does not resolve to a colour", spec);
    if (!ok) {
        free(url);
        return spec;
    }
    css_color_serialize_computed(&c, text);
    n = strlen(text);
    out = lexbor_malloc(keep + n + 1);
    CHECK(out != NULL, "cssom: OOM deriving a computed <paint>");
    if (url != NULL) {
        memcpy(out, url, keep - 1);
        out[keep - 1] = ' ';
    }
    memcpy(out + keep, text, n + 1);
    free(url);
    free(spec);
    return out;
}

static char *css_cv_svg_unset(lxb_dom_element_t *el, const char *name, char *spec)
{
    lxb_dom_element_t *parent = css_parent_element(el);

    free(spec);
    return parent != NULL ? css_computed_value(parent, name) : cssom_initial_value(name);
}

/* SVG 2 §13.4.3 "Fill paint opacity: the ‘fill-opacity’ property" and §13.5.2's stroke-opacity: `Computed value:
   the specified value converted to a number, clamped to the range [0,1]`. CONSUMES `spec`. */
static char *css_cv_svg_opacity(lxb_dom_element_t *el, const char *name, char *spec)
{
    size_t n = strlen(spec);
    double v;
    char *end = NULL;

    if (strchr(spec, '(') != NULL) {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);

        if (!css_length_math_number(css_cv_realm(el), &font, spec, &v)) return css_cv_svg_unset(el, name, spec);
    } else {
        v = strtod(spec, &end);
        if (end == spec + n - 1 && *end == '%') v /= 100.0;
        else if (n == 0 || end != spec + n) return css_cv_svg_unset(el, name, spec);
    }
    free(spec);
    return css_length_serialize_number(v < 0.0 ? 0.0 : v > 1.0 ? 1.0 : v, "");
}

/* SVG 2 §13.5.3's stroke-width and §13.5.6's stroke-dashoffset: `Computed value: an absolute length or percentage,
   numbers converted to absolute lengths first`; a `<number>` is that many user units, which are px. CONSUMES
   `spec`. */
static char *css_cv_svg_length(lxb_dom_element_t *el, const char *name, char *spec)
{
    size_t n = strlen(spec);
    char *end = NULL;
    double v = n ? strtod(spec, &end) : 0.0;
    CssComputedFont slot;
    CssFontMetrics font;
    CssLength len;

    if (n && end == spec + n) {
        free(spec);
        return css_length_serialize_px(v);
    }
    font = css_computed_font_metrics(&slot, el, name);
    if (!css_length_parse(css_cv_realm(el), &font, spec, CSS_KEYWORDS_NONE, &len))
        return css_cv_svg_unset(el, name, spec);
    free(spec);
    switch (len.kind) {
    case CSS_LENGTH_ABSOLUTE:
        return css_length_serialize_px(len.px.px);
    case CSS_LENGTH_PERCENTAGE:
        return css_length_serialize_pct(len.pct);
    case CSS_LENGTH_CALCULATED:
        DCHECKF(len.tree == NULL, "`%s`'s computed calculation kept an operator tree, which css-values-4 §10.13 "
                                  "serializes and this derivation does not: build the tree's serialization", name);
        return css_length_serialize_calc(len.pct, len.px.px);
    case CSS_LENGTH_KEYWORD:
        break;
    }
    DFAILF("`%s` parsed with no keyword set to a keyword", name);
    return css_cv_svg_unset(el, name, css_length_serialize_px(0));
}

/* One stroke-dasharray item's computed value, as Chrome 155 writes it (css17-chrome/da1 in the lane scratchpad): a
   math function of css-values-4 §10.9 type <number> stays a calc() of that many px, clamped to a float's range
   (`calc(infinity)` is `calc(3.40282e+38px)`); one of type <percentage> is a percentage; any other item is
   css_cv_svg_length's. CONSUMES `item`. */
static char *css_cv_svg_dash(lxb_dom_element_t *el, char *item)
{
    size_t n = strlen(item);
    CssComputedFont slot;
    CssFontMetrics font;
    CssLengthMathLeaves leaves;
    CssMathResolver res;
    CssMathValue v;
    char *num, *out;

    if (!css_math_is_lone_function(item, n)) return css_cv_svg_length(el, "stroke-dasharray", item);
    font = css_computed_font_metrics(&slot, el, "stroke-dasharray");
    leaves.realm = css_cv_realm(el);
    leaves.font = &font;
    res.length_px = css_length_math_leaf;
    res.ctx = &leaves;
    res.realm = leaves.realm;
    if (css_math_matches(item, n, LXB_CSS_MATH_PRODUCTION_NUMBER)) {
        double px;
        bool ok = css_math_eval(item, n, &res, LXB_CSS_MATH_PRODUCTION_NUMBER, &v);

        DCHECKF(ok, "the dash item `%s` matched <number> and did not evaluate as one", item);
        px = ok ? v.num.px : 0.0;
        px = px > FLT_MAX ? FLT_MAX : px < -FLT_MAX ? -FLT_MAX : px;
        num = css_length_serialize_px(px);
        n = strlen(num) + sizeof "calc()";
        out = lexbor_malloc(n);
        CHECK(out != NULL, "css: OOM serializing a computed dash item");
        snprintf(out, n, "calc(%s)", num);
        free(num);
        free(item);
        return out;
    }
    if (css_math_matches(item, n, LXB_CSS_MATH_PRODUCTION_PERCENTAGE)) {
        bool ok = css_math_eval(item, n, &res, LXB_CSS_MATH_PRODUCTION_PERCENTAGE, &v);

        DCHECKF(ok && v.tree == NULL, "the dash item `%s` matched <percentage> and did not evaluate to one", item);
        free(item);
        return css_length_serialize_pct(ok ? (v.pct_term ? v.pct : v.num.px) : 0.0);
    }
    return css_cv_svg_length(el, "stroke-dasharray", item);
}

/* lexbor's serializer callback over a JsonBuf, the bytes written raw. */
static lxb_status_t css_cv_buf_cb(const lxb_char_t *data, size_t len, void *ctx)
{
    json_buf_raw_n(ctx, (const char *)data, len);
    return LXB_STATUS_OK;
}

/* SVG 2 §13.5.6's stroke-dasharray: `Computed value: as specified, with lengths made absolute and numbers converted
   to absolute lengths first`, each item as css_cv_svg_dash computes it, joined by a comma and a space as Chrome
   155 serializes the list. The items are read through lexbor's row, which holds a math function whole. CONSUMES
   `spec`. */
static char *css_cv_svg_dasharray(lxb_dom_element_t *el, char *spec)
{
    const lxb_css_rule_declaration_t *d;
    const lxb_css_property_stroke_dasharray_t *da;
    CssValueParse vp;
    JsonBuf b = { 0 };
    size_t i;

    if (strcmp(spec, "none") == 0) return spec;
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_STROKE_DASHARRAY, spec, strlen(spec));
    da = d != NULL ? d->u.stroke_dasharray : NULL;
    DCHECKF(da != NULL && da->type == LXB_CSS_VALUE__LIST && da->length > 0,
            "`stroke-dasharray: %s` is a specified value its own registry row does not parse back as a list", spec);
    if (da == NULL || da->type != LXB_CSS_VALUE__LIST) {
        css_value_parse_end(&vp);
        return spec;
    }
    for (i = 0; i < da->length; i++) {
        JsonBuf item = { 0 };
        char *v;

        char *text;

        lxb_css_value_number_length_percentage_type_sr(&da->items[i], css_cv_buf_cb, &item);
        text = json_buf_take(&item);
        CHECK(text != NULL, "css: OOM serializing a dash item");
        v = css_cv_svg_dash(el, text);
        if (i > 0) json_buf_raw(&b, ", ");
        json_buf_raw(&b, v);
        free(v);
    }
    css_value_parse_end(&vp);
    free(spec);
    spec = json_buf_take(&b);
    CHECK(spec != NULL, "css: OOM serializing a computed dash list");
    return spec;
}

double css_computed_opacity(lxb_dom_element_t *el)
{
    char *v = css_computed_value(el, "opacity");
    double out;

    DCHECK(v != NULL, "css-color-4 §3.3's computed `opacity` came back as no value; its row derives one");
    out = strtod(v, NULL);
    free(v);
    return out;
}

/* `id`'s computed text on `el`, borrowed from the record; its row always derives one. */
static const char *cv_text(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *v = cv_value(el, id).text;

    DCHECKF(css_property_shape(id) == CSS_COMPUTED_SHAPE_TEXT && v != NULL,
            "the computed `%s` came back as no text; its row derives one", css_property_name(id));
    return v;
}

bool css_computed_filter_is_none(lxb_dom_element_t *el, const char *name)
{
    bool backdrop = strcmp(name, "backdrop-filter") == 0;

    DCHECKF(backdrop || strcmp(name, "filter") == 0,
            "`%s` is not one of the two properties whose value is filter-effects-1 §5's grammar", name);
    return css_filter_is_none(cv_text(el, backdrop ? CSS_PROPERTY_BACKDROP_FILTER : CSS_PROPERTY_FILTER));
}

FilterEffect *css_computed_filter_effects(lxb_dom_element_t *el, const char *name, uint32_t *n)
{
    char *v = css_computed_value(el, name);
    CssComputedFont slot;
    CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
    FilterEffect *out;
    CssColor current;
    bool ok = css_used_color(el, "color", &current);

    DCHECKF(v != NULL && ok, "the computed `%s` or the used `color` of an element came back as none", name);
    if (strstr(v, "url(") != NULL)
        DFAILF("filter-effects-1 §5's reference to a `filter` element in `%s` applies nothing: BUILD the element's primitives as "
               "effects", name);
    out = css_filter_effects(css_cv_realm(el), &font, v, ok ? &current : NULL, n);
    free(v);
    return out;
}

bool css_computed_clip_path_is_none(lxb_dom_element_t *el)
{
    char *v = css_computed_value(el, "clip-path");
    bool none;

    DCHECK(v != NULL, "css-masking-1 §5.1's computed `clip-path` came back as no value; its row derives one");
    none = strcasecmp(v, "none") == 0;
    free(v);
    return none;
}

static bool cv_list_next(const char *s, size_t *pos, const char **item, size_t *len);

bool css_computed_has_mask(lxb_dom_element_t *el)
{
    const char *v = cv_text(el, CSS_PROPERTY_MASK_IMAGE);
    size_t pos = 0, len;
    const char *item;
    bool any = false;

    while (!any && cv_list_next(v, &pos, &item, &len)) any = !(len == 4 && strncasecmp(item, "none", 4) == 0);
    return any;
}

bool css_computed_clip_region(lxb_dom_element_t *el, const CssPx box[4], CssPx out[4])
{
    CssComputedFont slot;
    CssFontMetrics font;
    char *spec;
    bool clipped;

    if (!css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) &&
        !css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED))
        return false;
    css_cv_modelled(el, "clip");
    spec = css_cv_specified(el, "clip");
    DCHECK(spec != NULL, "CSS Cascade §7.1 produced no specified `clip`; core/css/css_style_declaration.c carries "
                         "its `Initial: auto` row");
    font = css_computed_font_metrics(&slot, el, "clip");
    clipped = css_clip_region(css_cv_realm(el), &font, spec, box, out);
    free(spec);
    return clipped;
}

double css_effective_zoom(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_ZOOM).zoom.effective;
}

double css_current_zoom(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_ZOOM).zoom.current;
}

CssPx css_unscaled_px(lxb_dom_element_t *el, CssPx px)
{
    const double zoom = css_effective_zoom(el);

    return zoom == 1.0 ? px : css_px_scale(px, 1.0 / zoom);
}

CssPerspective css_computed_perspective(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_PERSPECTIVE).perspective;
}

const CssTransformOrigin *css_computed_perspective_origin(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_PERSPECTIVE_ORIGIN).origin;
}

const CssTransformOrigin *css_computed_object_position(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_OBJECT_POSITION).origin;
}

/* css-transforms-2 §5's computed `translate`, `rotate` or `scale` over core/css/css_individual_transform.h's grammar,
   NULL for `none`, which a value outside the grammar also computes to. The caller owns the answer. */
static CssTransformFunction *cv_individual_transform(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *name = css_property_name(id);
    CssTransformFunction fn;
    const CssTransformFunction *held = NULL;
    CssComputedFont slot;
    CssFontMetrics font;
    lxb_dom_element_t *parent;
    char *cascaded;

    css_cv_modelled(el, name);
    cascaded = css_cv_cascaded(el, name);
    switch (css_defaulting_of(name, cascaded)) {
    case CSS_DEFAULTING_DECLARED:
        font = css_computed_font_metrics(&slot, el, name);
        if (css_individual_transform_parse(css_cv_realm(el), &font, name, cascaded, &fn)) held = &fn;
        break;
    case CSS_DEFAULTING_INHERITED:
        parent = css_parent_element(el);
        if (parent != NULL) held = css_computed_style_held(parent, id).transform_function;
        break;
    case CSS_DEFAULTING_INITIAL:
        break;
    }
    free(cascaded);
    return held != NULL ? cv_owned(held, sizeof *held) : NULL;
}

const CssTransformFunction *css_computed_individual_transform(lxb_dom_element_t *el, CssPropertyId id)
{
    DCHECKF(css_property_shape(id) == CSS_COMPUTED_SHAPE_TRANSFORM_FUNCTION,
            "`%s` is none of css-transforms-2 §5's individual transform properties", css_property_name(id));
    return cv_value(el, id).transform_function;
}

const CssTransformOrigin *css_computed_transform_origin(lxb_dom_element_t *el)
{
    return cv_value(el, CSS_PROPERTY_TRANSFORM_ORIGIN).origin;
}

bool css_computed_transform_box_is_content(lxb_dom_element_t *el)
{
    CssKeyword k = cv_value(el, CSS_PROPERTY_TRANSFORM_BOX).keyword;

    /* "For elements with associated CSS layout box, the used value for fill-box is content-box and for
       stroke-box and view-box is border-box." */
    return k == CSS_KEYWORD_CONTENT_BOX || k == CSS_KEYWORD_FILL_BOX;
}

bool css_computed_will_change_is_auto(lxb_dom_element_t *el)
{
    return strcasecmp(cv_text(el, CSS_PROPERTY_WILL_CHANGE), "auto") == 0;
}

bool css_computed_will_change_names(lxb_dom_element_t *el, const char *property)
{
    const char *p;
    size_t n = strlen(property);
    bool found = false;

    /* `auto | <animateable-feature>#`: comma-separated, each feature one identifier, compared "ASCII
       case-insensitive" as §2's <custom-ident> arm states. */
    for (p = cv_text(el, CSS_PROPERTY_WILL_CHANGE); *p != '\0' && !found;) {
        const char *s, *e;

        while (*p == ' ' || *p == '\t' || *p == '\n' || *p == ',') p++;
        s = p;
        while (*p != '\0' && *p != ',') p++;
        e = p;
        while (e > s && (e[-1] == ' ' || e[-1] == '\t' || e[-1] == '\n')) e--;
        found = (size_t)(e - s) == n && strncasecmp(s, property, n) == 0;
    }
    return found;
}

unsigned css_computed_contain(lxb_dom_element_t *el)
{
    const char *v = cv_text(el, CSS_PROPERTY_CONTAIN);
    bool ok;
    unsigned bits = 0;

    ok = css_contain_parse(v, &bits);
    DCHECKF(ok, "css-contain-2 §2's computed `contain` `%s` is not in the grammar its own derivation writes", v);
    return bits;
}

unsigned css_computed_container_type(lxb_dom_element_t *el)
{
    const char *v = cv_text(el, CSS_PROPERTY_CONTAINER_TYPE);
    bool ok;
    unsigned bits = 0;

    ok = css_container_type_parse(v, &bits);
    DCHECKF(ok, "CSS Conditional 5 §5.1's computed `container-type` `%s` is not in the grammar its own derivation "
                "writes", v);
    return bits;
}

static bool css_used_color_in_space(lxb_dom_element_t *el, const char *name, CssColor *out);

/* One `<image>` item of `property`'s computed value, appended to `b`: css-images-3 §2 "Image Values: the <image>
   type" — "A computed <image> value is the specified value with any <url>s, <color>s, and <length>s computed". A
   `<url>` computes to itself (css-values-4 §4.5.1 "Relative URLs": it is resolved where the value was
   specified); a gradient's colours and lengths are core/css/css_gradient.h's to compute, against this element's
   font and its used `color` for currentcolor (css-color-4 §6.4), kept in its own colour space. */
bool css_computed_gradient(lxb_dom_element_t *el, const char *property, const char *item, size_t len,
                           CssGradient *out)
{
    CssGradientSyntax syntax;
    CssGradientContext ctx;
    CssComputedFont slot;
    CssFontMetrics font = css_computed_font_metrics(&slot, el, property);
    CssColor current;
    bool ok;

    if (!css_gradient_parse(item, len, &syntax)) return false;
    ok = css_used_color_in_space(el, "color", &current);
    ctx.realm = css_cv_realm(el);
    ctx.font = &font;
    ctx.current = &current;
    ctx.scheme = css_element_color_scheme(el);
    ok = ok && css_gradient_compute(&syntax, &ctx, out);
    css_gradient_syntax_free(&syntax);
    return ok;
}

bool css_computed_length_text_on(lxb_dom_element_t *el, const char *text, CssLength *out)
{
    CssComputedFont slot;
    CssFontMetrics font = css_computed_font_metrics(&slot, el, "background-position");

    return css_length_parse(css_cv_realm(el), &font, text, CSS_KEYWORDS_NONE, out);
}

bool css_computed_position_text_on(lxb_dom_element_t *el, const char *text, size_t len, CssLength out[2])
{
    CssComputedFont slot;
    CssFontMetrics font = css_computed_font_metrics(&slot, el, "background-position");

    return css_position_compute_text(text, len, false, css_cv_realm(el), &font, out);
}

/* css-values-4 §4.5.1 "Relative URLs": the computed value of a relative URL is "the resolved absolute URL", a fragment-only
   one stays as written (§4.5.2 "Fragment URLs"), and one "that the UA cannot resolve to an absolute URL is the specified
   value". An inherited value is the parent's computed one, absolute already. */
static void cv_image_url(lxb_dom_element_t *el, const char *property, const char *item, size_t len, JsonBuf *b)
{
    char *url = css_image_url(item, len), *abs = NULL, *text;
    const char *base = cssom_cascaded_base(el, property);
    UrlRecord br, r;

    if (url == NULL) {
        json_buf_raw_n(b, item, len);
        return;
    }
    if (url[0] != '\0' && url[0] != '#') {
        url_record_init(&br);
        url_record_init(&r);
        if (base != NULL && url_parse(&br, base, strlen(base), NULL) && url_parse(&r, url, strlen(url), &br))
            abs = url_serialize(&r, /*exclude_fragment*/ false);
        url_record_free(&r);
        url_record_free(&br);
    }
    text = css_serialize_url(abs != NULL ? abs : url, strlen(abs != NULL ? abs : url));
    json_buf_raw(b, text);
    free(text);
    free(abs);
    free(url);
}

char *css_computed_image_url(lxb_dom_element_t *el, const char *property, const char *item, size_t len)
{
    JsonBuf b = { 0 };

    cv_image_url(el, property, item, len, &b);
    return json_buf_take(&b);
}

static void computed_image_item(lxb_dom_element_t *el, const char *property, const char *item, size_t len, JsonBuf *b)
{
    CssGradient g;
    char *text;

    switch (css_image_kind(item, len)) {
    case CSS_IMAGE_URL:
        cv_image_url(el, property, item, len, b);
        return;
    case CSS_IMAGE_GRADIENT:
        if (css_computed_gradient(el, property, item, len, &g)) {
            text = css_gradient_serialize(&g);
            json_buf_raw(b, text);
            free(text);
            css_gradient_free(&g);
            return;
        }
        /* A colour or length the grammar admitted that does not resolve is a var()-substituted value, which is
           invalid at computed-value time (css-variables-1 §3.1); the property is then unset. */
        DFAILF("`%s: %.*s`: a gradient whose colours or lengths do not resolve is invalid at computed-value time "
               "(css-variables-1 §3.1); BUILD the unset fallback for an image list", property, (int)len, item);
        break;
    /* css-images-4 §2.4: each option's image computed, its resolution in dppx (§7.4's canonical unit) and its type. */
    case CSS_IMAGE_SET: {
        CssImageSet set;
        bool ok = css_image_set_parse(item, len, &set);

        DCHECK(ok, "an image-set() css_image_kind read does not read again");
        json_buf_raw(b, "image-set(");
        for (size_t i = 0; ok && i < set.n; i++) {
            if (i > 0) json_buf_raw(b, ", ");
            computed_image_item(el, property, set.v[i].image, strlen(set.v[i].image), b);
            text = css_length_serialize_number_in(set.v[i].dppx, "dppx", LXB_CSS_NUMBER_FORM_CSSOM);
            json_buf_raw(b, " ");
            json_buf_raw(b, text);
            free(text);
            if (set.v[i].type == NULL) continue;
            text = css_serialize_string(set.v[i].type, strlen(set.v[i].type));
            json_buf_raw(b, " type(");
            json_buf_raw(b, text);
            json_buf_raw(b, ")");
            free(text);
        }
        json_buf_raw(b, ")");
        if (ok) css_image_set_free(&set);
        return;
    }
    case CSS_IMAGE_NOT_AN_IMAGE:
        /* A guard: core/css/css_shorthand.c admits a non-`none` value of these properties only through
           `css_image_is_image`, so a cascaded value outside the grammar came from a write that bypassed it. */
        DFAILF("`%s: %.*s`: a cascaded value is neither `none` nor a css-images-3 §2 <image>, which the "
               "property's grammar admits; find the write that bypassed core/css/css_shorthand.c's validation",
               property, (int)len, item);
        break;
    }
    json_buf_raw_n(b, item, len);
}

/* `n` items of `in` into `out`, each run of adjacent strings as one string; `owned[k]` is set where `out[k]`'s
   string is this function's allocation. Answers the count written. */
static size_t cv_content_merge(const lxb_css_property_content_item_t *in, size_t n,
                               lxb_css_property_content_item_t *out, bool *owned)
{
    size_t i, k = 0;

    for (i = 0; i < n; i++) {
        lexbor_str_t *s;
        lxb_char_t *joined;

        if (in[i].type != LXB_CSS_VALUE__STRING || k == 0 || out[k - 1].type != LXB_CSS_VALUE__STRING) {
            owned[k] = false;
            out[k++] = in[i];
            continue;
        }
        s = &out[k - 1].str;
        joined = lexbor_malloc(s->length + in[i].str.length + 1);
        CHECK(joined != NULL, "css: OOM joining the strings of a computed `content`");
        memcpy(joined, s->data, s->length);
        memcpy(joined + s->length, in[i].str.data, in[i].str.length);
        joined[s->length + in[i].str.length] = '\0';
        if (owned[k - 1]) free(s->data);
        s->data = joined;
        s->length += in[i].str.length;
        owned[k - 1] = true;
    }
    return k;
}

/* CSS Generated Content 3 §1 "Inserting and Replacing Content: the content property", whose `Computed value:`
   line is "See prose below": `normal` "For ::before and ::after ... computes to none", and to itself on
   ::marker, ::placeholder and ::file-selector-button. Chrome 155.0.8059.84 departs where a page reads it,
   measured (css14-chrome/content1.html in the lane scratchpad): `normal` and `none` read `normal` on an element,
   `normal` reads `normal` on every pseudo-element but ::before and ::after, and adjacent strings read as one
   (`"a" "b"` is `"ab"`) in the content list, where the alt text keeps them apart (`/ "alt" "z"`).
   Named residual. Not covered: a <url> item computes as specified, as core/css/css_image.h decides for
   <image>, where Chrome reads it resolved against the document's base URL. Next diff: the resolution, for
   both. Its absence shows as getComputedStyle(el, '::before').content holding a relative url().
   CONSUMES `spec`. */
static char *computed_content(lxb_dom_element_t *el, char *spec)
{
    const PseudoElement *pe = pseudo_element_from(el);
    bool before_after = pe != NULL && (pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE ||
                                       pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER);
    const lxb_css_property_content_t *c;
    const lxb_css_rule_declaration_t *d;
    lxb_css_property_content_t merged = { LXB_CSS_VALUE__LIST, NULL, 0, NULL, 0 };
    bool *owned;
    CssValueParse vp;
    char *out;
    size_t i;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_CONTENT, spec, strlen(spec));
    DCHECKF(d != NULL, "`content: %s` is a specified value its own registry row does not parse back", spec);
    c = d != NULL ? d->u.content : NULL;
    if (c == NULL || c->type != LXB_CSS_VALUE__LIST) {
        bool none = c != NULL && c->type == LXB_CSS_VALUE_NONE;

        css_value_parse_end(&vp);
        free(spec);
        return css_cv_strdup(before_after || (pe != NULL && none) ? "none" : "normal");
    }
    merged.items = lexbor_calloc(c->length + 1, sizeof *merged.items);
    owned = lexbor_calloc(c->length + 1, sizeof *owned);
    CHECK(merged.items != NULL && owned != NULL, "css: OOM computing `content`");
    merged.length = cv_content_merge(c->items, c->length, merged.items, owned);
    merged.alt = c->alt;
    merged.alt_length = c->alt_length;
    out = css_value_parse_serialize(&vp, &merged, LXB_CSS_PROPERTY_CONTENT, LXB_CSS_NUMBER_FORM_CSSOM);
    for (i = 0; i < merged.length; i++)
        if (owned[i]) free(merged.items[i].str.data);
    free(merged.items);
    free(owned);
    css_value_parse_end(&vp);
    free(spec);
    return out;
}

/* css-lists-3 §4.1 and §4.2's counter-reset, counter-increment and counter-set: `Computed value: the keyword none
   or a list, each item an identifier ... paired with an integer`. A math function in the <integer> context
   resolves here (css-values-4 §10.9: "the value is rounded to the nearest integer as it resolves") and is
   clamped as Chrome 155.0.8059.84 clamps a literal, to a 32-bit signed integer, an infinity to its end
   (css16-chrome/ctr2-chrome155.txt in the lane scratchpad: `c calc(1/0)` computes to `c 2147483647`).
   CONSUMES `spec`. */
static char *computed_counter_list(lxb_dom_element_t *el, CssPropertyId id, char *spec)
{
    const lxb_css_rule_declaration_t *d;
    lxb_css_property_counter_list_t out;
    const lxb_css_property_counter_list_t *c;
    CssValueParse vp;
    char *text;
    size_t i;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, css_property_lexbor_id(id), spec, strlen(spec));
    DCHECKF(d != NULL, "`%s: %s` is a specified value its own registry row does not parse back",
            css_property_name(id), spec);
    c = d != NULL ? (const lxb_css_property_counter_list_t *)d->u.user : NULL;
    if (c == NULL || c->type != LXB_CSS_VALUE__LIST) {
        css_value_parse_end(&vp);
        return spec;
    }
    out = *c;
    out.items = lexbor_calloc(c->length, sizeof *out.items);
    CHECK(out.items != NULL, "css: OOM computing a counter property");
    for (i = 0; i < c->length; i++) {
        out.items[i] = c->items[i];
        if (c->items[i].value.type == LXB_CSS_VALUE__MATH) {
            CssComputedFont slot;
            CssFontMetrics font = css_computed_font_metrics(&slot, el, css_property_name(id));
            CssLengthMathLeaves leaves = { css_cv_realm(el), &font };
            CssMathResolver res = { css_length_math_leaf, &leaves, leaves.realm };
            CssMathValue v;
            double n = 0.0;

            if (css_math_eval_tree(c->items[i].value.math, &res, LXB_CSS_MATH_PRODUCTION_INTEGER, &v)) n = v.num.px;
            else DFAILF("`%s: %s`: an <integer> math function lexbor typed does not evaluate as one",
                        css_property_name(id), spec);
            out.items[i].value.type = LXB_CSS_VALUE__INTEGER;
            out.items[i].value.integer.num = n >= 2147483647.0 ? 2147483647L
                                             : n <= -2147483648.0 ? -2147483648L : (long)n;
        }
    }
    text = css_value_parse_serialize(&vp, &out, css_property_lexbor_id(id), LXB_CSS_NUMBER_FORM_CSSOM);
    free(out.items);
    css_value_parse_end(&vp);
    free(spec);
    return text;
}

/* css-lists-3 §3.3 "Image Markers: the list-style-image property": `Computed value: the keyword none or the
   computed <image>`. CSSOM §9 puts the property under "Any other property", so this is also its resolved value.
   CONSUMES `spec`. */
static char *computed_list_style_image(lxb_dom_element_t *el, char *spec)
{
    JsonBuf b = { 0 };

    if (css_cv_is(spec, "none")) return spec;
    computed_image_item(el, "list-style-image", spec, strlen(spec), &b);
    free(spec);
    return json_buf_take(&b);
}

/* css-backgrounds-3 §2.3 "Image Sources: the background-image property": `Computed value: list, each item either
   an <image> or the keyword none`. Items are split at top-level commas, outside quotes and parentheses, and
   joined by ", " (CSSOM §6.7.2's comma-separated list). CONSUMES `spec`. */
static char *computed_image_list(lxb_dom_element_t *el, const char *name, char *spec)
{
    JsonBuf b = { 0 };
    size_t i = 0, start = 0, depth = 0;
    char quote = 0;

    for (;; i++) {
        char c = spec[i];

        if (quote) {
            if (c == '\\' && spec[i + 1] != '\0') i++;
            else if (c == quote) quote = 0;
            else DCHECK(c != '\0', "a background-image value ends inside a string the cascade serialized");
            continue;
        }
        if (c == '"' || c == '\'') quote = c;
        else if (c == '(') depth++;
        else if (c == ')' && depth > 0) depth--;
        else if (c == '\0' || (c == ',' && depth == 0)) {
            size_t s = start, e = i;

            while (s < e && spec[s] == ' ') s++;
            while (e > s && spec[e - 1] == ' ') e--;
            DCHECKF(e > s, "`%s: %s` holds an empty list item, which <bg-image># does not admit", name, spec);
            if (start > 0) json_buf_raw(&b, ", ");
            if (e - s == 4 && strncasecmp(spec + s, "none", 4) == 0) json_buf_raw(&b, "none");
            else computed_image_item(el, name, spec + s, e - s, &b);
            if (c == '\0') break;
            start = i + 1;
        }
    }
    free(spec);
    return json_buf_take(&b);
}

/* A computed `cursor` with its images' addresses absolute (css-values-4 §4.5.1 "Relative URLs"). CONSUMES `v`. */
static char *computed_cursor_images(lxb_dom_element_t *el, char *v)
{
    const char *at = v, *start = v;
    CssCursorImage image;
    JsonBuf b = { 0 };

    while (css_cursor_next_image(&at, &image)) {
        computed_image_item(el, "cursor", image.item, strlen(image.item), &b);
        start += strlen(image.item);
        json_buf_raw_n(&b, start, (size_t)(at - start));
        start = at;
        free(image.item);
    }
    json_buf_raw(&b, at);
    free(v);
    return json_buf_take(&b);
}

/* The next top-level comma-separated item of a computed list at `*pos`, trimmed. `*pos` starts at 0. */
static bool cv_list_next(const char *s, size_t *pos, const char **item, size_t *len)
{
    if (!css_comma_list_next(s, strlen(s), pos, item, len)) return false;
    while (*len > 0 && **item == ' ') { ++*item; --*len; }
    while (*len > 0 && (*item)[*len - 1] == ' ') --*len;
    return true;
}

/* css-masking-1 §7.5 and §7.6: `Computed value: list`, whose legacy `border`, `padding` and `content` are the boxes they name.
   CONSUMES `spec`. */
static char *computed_mask_box(char *spec)
{
    JsonBuf b = { 0 };
    const char *item;
    size_t len, pos = 0;
    bool first = true;

    while (cv_list_next(spec, &pos, &item, &len)) {
        if (!first) json_buf_raw(&b, ", ");
        first = false;
        json_buf_raw_n(&b, item, len);
        if ((len == 6 && memcmp(item, "border", 6) == 0) || (len == 7 && memcmp(item, "padding", 7) == 0) ||
            (len == 7 && memcmp(item, "content", 7) == 0))
            json_buf_raw(&b, "-box");
    }
    free(spec);
    return json_buf_take(&b);
}

/* css-backgrounds-3 §2.6 "Positioning Images: the background-position property": `Computed value: a list,
   each item a pair of offsets (horizontal and vertical) from the top left origin, each offset given as a
   computed <length-percentage> value`. CONSUMES `spec`. */
static char *computed_layer_position(lxb_dom_element_t *el, const char *name, char *spec)
{
    CssComputedFont slot;
    CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
    const lxb_css_property_background_position_t *bp;
    const lxb_css_rule_declaration_t *d;
    CssValueParse vp;
    JsonBuf b = { 0 };
    size_t i;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_BACKGROUND_POSITION, spec, strlen(spec));
    /* css-values-5 "Invalid Substitution": a value a `var()` made invalid computes as `unset`, which for this
       non-inherited property is its registry row's initial value. */
    bp = d != NULL ? d->u.background_position
                   : lxb_css_property_by_id(LXB_CSS_PROPERTY_BACKGROUND_POSITION)->initial;
    DCHECKF(bp->type == LXB_CSS_VALUE__LIST && bp->length > 0,
            "`background-position: %s` reached its computed value as no list of §2.6's <bg-position>", spec);
    for (i = 0; bp->type == LXB_CSS_VALUE__LIST && i < bp->length; i++) {
        CssLength off[2];
        char *x, *y;

        if (!css_position_compute(&bp->items[i], css_cv_realm(el), &font, off)) {
            DFAIL("a background-position offset the grammar admitted does not absolutize; BUILD the "
                  "invalid-at-computed-value-time fallback for a list");
            break;
        }
        x = css_length_serialize(&off[0]);
        y = css_length_serialize(&off[1]);
        if (i > 0) json_buf_raw(&b, ", ");
        json_buf_raw(&b, x);
        json_buf_raw(&b, " ");
        json_buf_raw(&b, y);
        free(x);
        free(y);
    }
    css_value_parse_end(&vp);
    free(spec);
    return json_buf_take(&b);
}

/* §2.9 "Sizing Images: the background-size property": `Computed value: as specified, but with lengths made
   absolute`. CONSUMES `spec`. */
static char *computed_layer_size(lxb_dom_element_t *el, const char *name, char *spec)
{
    CssComputedFont slot;
    CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
    JsonBuf b = { 0 };
    const char *item;
    size_t len, pos = 0;
    bool first = true;

    while (cv_list_next(spec, &pos, &item, &len)) {
        const char *w[2];
        size_t wl[2];
        int n = css_component_values(item, len, w, wl, 2), i;

        DCHECKF(n == 1 || n == 2, "`background-size: %s` holds an item outside §2.9's <bg-size>", spec);
        if (!first) json_buf_raw(&b, ", ");
        first = false;
        for (i = 0; i < n; i++) {
            char *t = strndup(w[i], wl[i]), *out;
            CssLength l;

            CHECK(t != NULL, "cssom: OOM copying a background-size component");
            if (i > 0) json_buf_raw(&b, " ");
            if (!strcmp(t, "auto") || !strcmp(t, "cover") || !strcmp(t, "contain")) {
                json_buf_raw(&b, t);
            } else if (css_length_parse(css_cv_realm(el), &font, t, CSS_KEYWORDS_NONE, &l)) {
                if (l.kind == CSS_LENGTH_ABSOLUTE) l.px = css_px_max(l.px, css_px(0.0));
                out = css_length_serialize(&l);
                json_buf_raw(&b, out);
                free(out);
            } else {
                DFAILF("`background-size: %s`: a component the grammar admitted does not absolutize", spec);
                json_buf_raw(&b, t);
            }
            free(t);
        }
    }
    free(spec);
    return json_buf_take(&b);
}

/* A mask longhand's computed list `v` with one item a layer of the element's mask-image, cut or repeated to it, as Chrome
   159.0.8154.112 computes the eight (its `background` longhands keep the declared count). CONSUMES `v`. */
static char *cv_mask_layers(lxb_dom_element_t *el, char *v)
{
    char *images = css_computed_value(el, "mask-image");
    size_t pos = 0, vpos = 0, len, vlen;
    const char *item, *vitem;
    JsonBuf b = { 0 };

    while (cv_list_next(images, &pos, &item, &len)) {
        if (!cv_list_next(v, &vpos, &vitem, &vlen)) {
            vpos = 0;
            (void)cv_list_next(v, &vpos, &vitem, &vlen);
        }
        if (item != images) json_buf_raw(&b, ", ");
        json_buf_raw_n(&b, vitem, vlen);
    }
    free(images);
    free(v);
    return json_buf_take(&b);
}

static char *css_cv_computed(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *name = css_property_name(id);
    char *spec;

    css_cv_modelled(el, name);
    spec = cv_specified_walk(el, name);
    DCHECK(spec != NULL,
           "§7's defaulting produced no SPECIFIED value for a property this component models — every one of "
           "them has an `Initial:` value to fall to, either from lexbor's own property registry or from "
           "css_style_declaration.c's unregistered-initial table, whose own invariant asserts that every row "
           "it carries has a non-empty one and that no row's name is in that registry");
    switch (id) {
    case CSS_PROPERTY_TEXT_ALIGN:
    case CSS_PROPERTY_TEXT_ALIGN_LAST:
        return computed_text_align(el, name, spec);
    case CSS_PROPERTY_FONT_WEIGHT:
        return computed_font_weight(el, spec);
    case CSS_PROPERTY_FONT_STRETCH:
        return computed_font_stretch(el, spec);
    /* css-lists-3 §3.3's row leaves here by NAME rather than through the as-specified assert below, which
       would fire with a true message about the wrong thing: §3.3's `Computed value:` line is "the keyword
       noneor the computed <image>" (the draft's own bytes), and only two of its three arms are the specified
       value. See the
       derivation above for which two, and for the sentence of css-values-4 §4.5.1 "Relative URLs" that makes
       the `<url>` one of them. CSSOM §9 puts the property under "Any other property", so this is also its
       resolved value. */
    case CSS_PROPERTY_LIST_STYLE_IMAGE:
        return computed_list_style_image(el, spec);
    case CSS_PROPERTY_BACKGROUND_IMAGE:
    case CSS_PROPERTY_MASK_IMAGE:   /* css-masking-1 §7.1 states the same line */
        return computed_image_list(el, name, spec);
    /* css-backgrounds-3 §2.7 "Painting Area: the background-clip property": `Computed value: list, each item a
       keyword as specified`; core/css/css_background_shorthand.c serializes the declared keywords. */
    case CSS_PROPERTY_BACKGROUND_CLIP:
    /* §2.4, §2.5 and §2.8: `Computed value: list, each item` keywords as specified. */
    case CSS_PROPERTY_BACKGROUND_REPEAT:
    case CSS_PROPERTY_BACKGROUND_ATTACHMENT:
    case CSS_PROPERTY_BACKGROUND_ORIGIN:
        return spec;
    case CSS_PROPERTY_MASK_REPEAT:
    case CSS_PROPERTY_MASK_COMPOSITE:
    case CSS_PROPERTY_MASK_MODE:
        return cv_mask_layers(el, spec);
    case CSS_PROPERTY_MASK_ORIGIN:
    case CSS_PROPERTY_MASK_CLIP:
        return cv_mask_layers(el, computed_mask_box(spec));
    case CSS_PROPERTY_BACKGROUND_POSITION:
        return computed_layer_position(el, name, spec);
    case CSS_PROPERTY_MASK_POSITION:
        return cv_mask_layers(el, computed_layer_position(el, name, spec));
    case CSS_PROPERTY_BACKGROUND_SIZE:
        return computed_layer_size(el, name, spec);
    case CSS_PROPERTY_MASK_SIZE:
        return cv_mask_layers(el, computed_layer_size(el, name, spec));
    case CSS_PROPERTY_CONTAIN:
        return computed_contain(spec);
    case CSS_PROPERTY_CONTAINER_TYPE:
        return computed_container_type(spec);
    case CSS_PROPERTY_CONTAINER_NAME:
        return computed_container_name(spec);
    /* css-will-change-1 §2 "Hinting at Future Behavior: the will-change property": `Computed value: specified
       value`. */
    case CSS_PROPERTY_WILL_CHANGE:
        return spec;
    case CSS_PROPERTY_OPACITY:
        return css_cv_opacity(el, spec);
    /* css-writing-modes-4 §2.2 "Embeddings and Overrides: the unicode-bidi property": `Computed value: specified
       value`, over a keyword grammar lexbor's registry row parses and serializes. */
    case CSS_PROPERTY_UNICODE_BIDI:
        return spec;
    /* css-text-decor-3 §2.1 and §2.2: `Computed value: as specified` and `specified keyword`, over grammars
       lexbor's registry rows parse and serialize canonically. */
    case CSS_PROPERTY_TEXT_DECORATION_LINE:
    case CSS_PROPERTY_TEXT_DECORATION_STYLE:
        return spec;
    case CSS_PROPERTY_FILL:
    case CSS_PROPERTY_STROKE:
        return css_cv_svg_paint(el, id, spec);
    /* SVG 2 §13.4.2, §13.5.4 and §13.5.5: `Computed value: as specified` for the three keyword rows and for
       stroke-miterlimit's `<number>`. */
    case CSS_PROPERTY_FILL_RULE:
    case CSS_PROPERTY_STROKE_LINECAP:
    case CSS_PROPERTY_STROKE_LINEJOIN:
    case CSS_PROPERTY_STROKE_MITERLIMIT:
        return spec;
    case CSS_PROPERTY_FILL_OPACITY:
    case CSS_PROPERTY_STROKE_OPACITY:
    case CSS_PROPERTY_STOP_OPACITY:
        return css_cv_svg_opacity(el, name, spec);
    case CSS_PROPERTY_STROKE_WIDTH:
    case CSS_PROPERTY_STROKE_DASHOFFSET:
        return css_cv_svg_length(el, name, spec);
    case CSS_PROPERTY_STROKE_DASHARRAY:
        return css_cv_svg_dasharray(el, spec);
    /* css-color-adjust-1 §2.2: `Computed value: the keyword normal, or a color scheme support`, which is the
       specified value lexbor's row serializes (Chrome 155 reads `only light` back as `light only`). */
    case CSS_PROPERTY_COLOR_SCHEME:
        return spec;
    /* filter-effects-1 §5 and filter-effects-2 §2, `Computed value: as specified`, which §6.2 "Computed Values
       of Filter Functions" refines for the functions. */
    case CSS_PROPERTY_FILTER:
    case CSS_PROPERTY_BACKDROP_FILTER: {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
        char *out = css_filter_computed(css_cv_realm(el), &font, spec);

        free(spec);
        return out;
    }
    /* css-masking-1 §5.1: `Computed value: as specified, but with <url> values made absolute`, and css-shapes-1 §3.2's of a shape. */
    case CSS_PROPERTY_CLIP_PATH: {
        char *out = css_clip_path_computed(el, spec);

        free(spec);
        return out;
    }
    /* css-ui-4 §6.1: `Computed value: specified keyword`, over a value core/css/css_user_select.h admitted.
       core/editing/page_place.c reads `none` for a person's selection.
       Named residual. Not covered: `all`, which selects the element whole, and an editable element's `auto`, which is
       `contain`. Next diff builds: both as bounds of the place a drag ends at. Absence shows as: a drag through a
       `user-select: all` element selecting a part of it. */
    case CSS_PROPERTY_USER_SELECT:
        return spec;
    /* css-sizing-4 §4.1: `Computed value: specified keyword or a pair of numbers`, over a value
       core/css/css_aspect_ratio.h admitted. A math function's leaves need the element's font and realm. */
    case CSS_PROPERTY_ASPECT_RATIO: {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
        char *out = css_aspect_ratio_computed(spec, css_cv_realm(el), &font);

        free(spec);
        return out;
    }
    /* css-size-adjust-1 §3: `Computed value: specified keyword or percentage`, over a value
       core/css/css_text_size_adjust.h admitted. Its effect is conditioned "when displaying on a small device",
       and a desktop viewport is not one: Chrome 155 applies the multiplier to `font-size` only under
       Settings::TextSizeAdjustEnabled, which desktop leaves off, and a page there measures no change. */
    case CSS_PROPERTY_FONT_OPTICAL_SIZING:
        return spec;
    case CSS_PROPERTY_FONT_FEATURE_SETTINGS:
    case CSS_PROPERTY_FONT_VARIATION_SETTINGS: {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
        char *out = css_font_settings_computed(css_cv_realm(el), &font, spec, id == CSS_PROPERTY_FONT_VARIATION_SETTINGS);

        free(spec);
        return out;
    }
    case CSS_PROPERTY_TEXT_SIZE_ADJUST: {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
        char *out = css_text_size_adjust_computed(css_cv_realm(el), &font, spec);

        free(spec);
        return out;
    }
    /* css-scrollbars-1 §2: `Computed value: specified keyword or two computed colors`. */
    case CSS_PROPERTY_SCROLLBAR_COLOR: {
        CssColor current;
        const bool named = css_scrollbar_color_names_current(spec) && cv_used_color_derive(el, "color", &current);
        char *out = css_scrollbar_color_computed(css_element_color_scheme(el), named ? &current : NULL, spec);

        free(spec);
        return out;
    }
    /* Pointer Events 4 §7.1: `Computed value: same as specified value`, over a value core/css/css_touch_action.h
       admitted, with Chrome 155's `manipulation` for all three terms.
       Named residual. Not covered: §7.2's direct manipulation behaviour (the pan and zoom a touch may start, and
       the pointercancel that suppresses its stream); this engine has no touch or pen act. Next diff builds: a
       touch act in core/input, its pan bounded by the intersection of this value over the ancestors. Its absence
       shows, once that act exists, as a pan starting inside a `touch-action: none` element. */
    case CSS_PROPERTY_TOUCH_ACTION: {
        char *out = css_touch_action_computed(spec);

        free(spec);
        return out;
    }
    /* css-masking-1 Appendix A: `Computed value: as specified`, which Chrome 155 reads with each length
       absolute (`2em` as `32px` under a 16px font), over a value core/css/css_clip.h admitted. It is reported
       whatever the element's `position`, as Chrome reports it. */
    case CSS_PROPERTY_CLIP: {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
        char *out = css_clip_computed(css_cv_realm(el), &font, spec);

        free(spec);
        return out;
    }
    /* css-ui-4 §5.1.1: `Computed value: as specified, except with any relative URLs converted to absolute`, over
       a value core/css/css_cursor.h admitted; Chrome 155 computes a prefixed keyword as its unprefixed one.
       Named residual: a relative url stays as specified, for the reason the list-style-image derivation above
       gives (the style sheet's base URL is core/css/css_style_sheet.c's residual); the next diff resolves it
       there, and its absence shows as a relative url read back where Chrome answers an absolute one.
       Named residual: nothing reads the computed cursor. Not covered: Chrome 155 fetches a rendered element's
       cursor url when its style resolves (an image request; none for a `display: none` element or an unmatched
       rule), and the host window's pointer shape over the hovered element. The next diff fetches the url as
       Blink's ElementStyleResources does a pending cursor image; its absence shows as a page's cursor image
       never requested. */
    /* css-backgrounds-3 §6.1 and css-text-decor-4 §4: `Computed value: either the keyword none or a list, each
       item consisting of four absolute lengths plus a computed color and optionally also a inset keyword`; a
       text shadow holds three lengths (core/css/css_shadow.h).
       Named residual: nothing paints a shadow. Not covered: css-backgrounds-3 §6.1.1 "Shadow Shape, Spread, and
       Knockout" and §6.1.2 "Blurring Shadow Edges", and text shadows. The next diff adds a blurred-shadow mark
       to core/paint/display_list.h that core/paint/box_paint.c emits under the box's background. Its absence
       shows as a painted frame with no shadow ink where the computed value is not `none`. */
    case CSS_PROPERTY_BOX_SHADOW:
    case CSS_PROPERTY_TEXT_SHADOW: {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
        char *out = css_shadow_computed(css_cv_realm(el), &font, css_element_color_scheme(el), spec,
                                        id == CSS_PROPERTY_BOX_SHADOW ? CSS_SHADOW_BOX : CSS_SHADOW_TEXT);

        free(spec);
        return out;
    }
    case CSS_PROPERTY_CURSOR: {
        char *out = css_cursor_computed(spec, css_element_color_scheme(el));

        free(spec);
        return computed_cursor_images(el, out);
    }
    /* CSS Animations 1 §4.1-§4.8: each a list, `animation-duration` and `animation-delay` "each item a duration",
       the easing functions computed and the other five their specified items; core/css/css_animation_shorthand.h
       derives all eight, a math function resolving against the element's own font for its em leaves. */
    case CSS_PROPERTY_ANIMATION_NAME:
    case CSS_PROPERTY_ANIMATION_DURATION:
    case CSS_PROPERTY_ANIMATION_TIMING_FUNCTION:
    case CSS_PROPERTY_ANIMATION_ITERATION_COUNT:
    case CSS_PROPERTY_ANIMATION_DIRECTION:
    case CSS_PROPERTY_ANIMATION_PLAY_STATE:
    case CSS_PROPERTY_ANIMATION_DELAY:
    case CSS_PROPERTY_ANIMATION_FILL_MODE:
    case CSS_PROPERTY_ANIMATION_COMPOSITION:
    {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
        CssLengthMathLeaves leaves = { css_cv_realm(el), &font };
        CssMathResolver res = { css_length_math_leaf, &leaves, leaves.realm };

        return css_animation_shorthand_computed(&res, name, spec);
    }
    /* CSS Transitions §2.1-§2.4 and Level 2 §2.5: lists, the durations and delays "each item a duration", the
       easing functions computed; core/css/css_transition_shorthand.h derives all five. A math function resolves
       against the element's own font for its em leaves. */
    case CSS_PROPERTY_TRANSITION_PROPERTY:
    case CSS_PROPERTY_TRANSITION_DURATION:
    case CSS_PROPERTY_TRANSITION_TIMING_FUNCTION:
    case CSS_PROPERTY_TRANSITION_DELAY:
    case CSS_PROPERTY_TRANSITION_BEHAVIOR: {
        CssComputedFont slot;
        CssFontMetrics font = css_computed_font_metrics(&slot, el, name);
        CssLengthMathLeaves leaves = { css_cv_realm(el), &font };
        CssMathResolver res = { css_length_math_leaf, &leaves, leaves.realm };

        return css_transition_shorthand_computed(&res, name, spec);
    }
    case CSS_PROPERTY_FONT_FAMILY:
        return computed_font_family(el, spec);
    case CSS_PROPERTY_CONTENT:
        return computed_content(el, spec);
    case CSS_PROPERTY_COUNTER_RESET:
    case CSS_PROPERTY_COUNTER_INCREMENT:
    case CSS_PROPERTY_COUNTER_SET:
        return computed_counter_list(el, id, spec);
    /* `float` (CSS2 §9.5.1) states "Computed value: as specified", and a keyword has no absolutization to do —
       so the specified value IS the answer here rather than a stand-in for one.
       css-flexbox-1 §7.2.1 "The flex-grow property" and §7.2.2 "The flex-shrink property" say `Computed value:
       specified number` and `Computed value: specified value` over a `Value:` line of `<number [0,∞]>`, which is the
       as-specified rule under two spellings — a `<number>` has no unit, no percentage and no environment fact,
       so nothing about it is resolved between the specified value and the computed one. THEY ARE HERE BECAUSE
       §9.9.3 "Flex Item Intrinsic Size Contributions" READS BOTH BY NAME and could read neither: its
       contribution "is capped by the item's flex base size if the item is not growable, floored by the item's
       flex base size if the item is not shrinkable", and those two adjectives are these two properties at
       zero. Their declarations reach the cascade through §7.1's `flex` on almost every page that uses flexbox
       at all, which is core/css/css_shorthand.c's row and the reason this one means anything.
       CSS 2.1 §9.9.1 "Specifying the stack level: the 'z-index' property" says `Computed value: as specified`
       over `auto | <integer> | inherit`, which is this arm whole. IT IS HERE FOR §9.9.1's STACKING-CONTEXT
       TEST, which that section states over the COMPUTED value in its own words — "Other stacking contexts are
       generated by any positioned element (including relatively positioned elements) having a computed value
       of 'z-index' other than 'auto'" — and for the STACK LEVEL the same section defines, both of which
       core/paint/stacking_order.h reads. Its two arms are not two values of one kind: `auto` decides whether
       the box FORMS a context and an `<integer>` decides both that and WHERE it sits, so a caller that could
       not tell them apart could place neither. */
    case CSS_PROPERTY_FLOAT:
        return spec;
    case CSS_PROPERTY_Z_INDEX:
        return css_cv_number(el, name, spec, true, -INFINITY);
    /* A `<number>` is carried as text with nothing lost, so the consumer compares the number, never the text:
       `0.0` and `0e0` are zero. */
    case CSS_PROPERTY_FLEX_GROW:
    case CSS_PROPERTY_FLEX_SHRINK:
        return css_cv_number(el, name, spec, false, 0.0);
    case CSS_PROPERTY_WEBKIT_BOX_FLEX:
        return css_cv_number(el, name, spec, false, -INFINITY);
    /* css-display-3 §3 "Display Order: the order property", `Computed value: specified integer`, an
       `<integer>` carried as text; core/layout/flex_line.c parses it for order-modified document order. */
    case CSS_PROPERTY_ORDER:
        return css_cv_number(el, name, spec, true, -INFINITY);
    /* css-lists-3 §3.4 "Text-based Markers: the list-style-type property" (`Computed value: specified value`,
       which lexbor's row serializes). core/layout/list_marker.h
       reads it off the originating element, after `list-style-image`, which §3.2 "Generating Marker
       Contents" orders first. */
    case CSS_PROPERTY_LIST_STYLE_TYPE:
    /* css-fonts-4 §2.4 "Font style: the font-style property": `Computed value: the keyword specified, plus
       angle in degrees if specified`. css-fonts-4 §5.2 narrows a family's faces by it. */
    case CSS_PROPERTY_FONT_STYLE:
    /* css-ui-4 §6.1 "Switching appearance: the appearance property": `Computed value: specified keyword`.
       core/layout/layout_theme.h derives the effective appearance from it, as Blink's style adjuster does. */
    case CSS_PROPERTY_APPEARANCE:
    /* css-content-3 §4.1's `quotes`: `Computed value: the keyword none, the keyword auto, a content language, or a
       list, each item a pair of string values`; Chrome 155's grammar has no content-language value, so the
       computed value is the specified one (lexbor's row serializes each string quoted). */
    case CSS_PROPERTY_QUOTES:
    /* css-overflow-3 §6.1's `text-overflow`: `Computed value: as specified`, of which Chrome 159.0.8154.112's grammar is
       `clip | ellipsis | <string>`. */
    case CSS_PROPERTY_TEXT_OVERFLOW:
        return spec;
    case CSS_PROPERTY_COLUMN_COUNT:
    case CSS_PROPERTY_WEBKIT_LINE_CLAMP:
    case CSS_PROPERTY_WEBKIT_BOX_ORDINAL_GROUP:
        return css_cv_number(el, name, spec, true, 1.0);
    case CSS_PROPERTY_FONT_VARIANT_LIGATURES:
    case CSS_PROPERTY_FONT_VARIANT_NUMERIC:
    case CSS_PROPERTY_FONT_VARIANT_EAST_ASIAN:
    case CSS_PROPERTY_FONT_VARIANT_ALTERNATES:
        return css_font_variant_computed(id, spec);
    default:
        DFAILF("`%s` reached the text derivation and is not a text-shaped row — css_computed_value refuses "
               "every other shape before it derives, so its shape test and this switch have come apart", name);
        return spec;
    }
}

/* The element's computed style record answers a value it already derived (core/css/css_computed_style.h).
   The answer is an owned copy. A name with no row, or a row of another shape, crashes; in release each is
   answered with the specified value and held nowhere. */
char *css_computed_value_by(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *text;

    DCHECKF(css_property_shape(id) == CSS_COMPUTED_SHAPE_TEXT,
            "`%s`: a typed computed value was asked for as text, which drops the facts a length carries and is parsed "
            "again by its reader. Ask the entry its shape names in core/css/css_property_id.h, or "
            "css_computed_serialize for the text a page or a crash message reads",
            css_property_name(id));
    if (css_property_shape(id) != CSS_COMPUTED_SHAPE_TEXT) return css_computed_serialize(el, id);
    text = cv_value(el, id).text;
    return text != NULL ? css_cv_strdup(text) : NULL;
}

/* Two lengths' examples as one text, the first alone where `joined` says they are one value. */
static char *cv_pair_text(CssPx a, CssPx b, bool joined)
{
    char *h = css_length_serialize_px(a.px), *v = css_length_serialize_px(b.px), *out;
    size_t n = strlen(h) + strlen(v) + 2;

    out = lexbor_malloc(n);
    CHECK(out != NULL, "cssom: OOM serializing a pair of lengths");
    snprintf(out, n, joined && strcmp(h, v) == 0 ? "%s" : "%s %s", h, v);
    free(h);
    free(v);
    return out;
}

static char *cv_serialize(CssPropertyId id, CssComputedValue v)
{
    switch (css_property_shape(id)) {
    case CSS_COMPUTED_SHAPE_TEXT:
        return css_cv_strdup(v.text != NULL ? v.text : "");
    case CSS_COMPUTED_SHAPE_LENGTH:
        return v.length.kind == CSS_LENGTH_KEYWORD ? css_cv_strdup(css_keyword_name(v.length.keyword))
                                                   : css_length_serialize(&v.length);
    case CSS_COMPUTED_SHAPE_LINE_HEIGHT:
        if (v.line_height.kind == CSS_LINE_HEIGHT_NORMAL) return css_cv_strdup("normal");
        return v.line_height.kind == CSS_LINE_HEIGHT_NUMBER ? css_length_serialize_number(v.line_height.number, "")
                                                            : css_length_serialize_px(v.line_height.px.px);
    case CSS_COMPUTED_SHAPE_BORDER_SPACING:
        return cv_pair_text(v.border_spacing.horizontal, v.border_spacing.vertical, false);
    case CSS_COMPUTED_SHAPE_KEYWORD:
        return css_cv_strdup(css_keyword_name(v.keyword));
    case CSS_COMPUTED_SHAPE_DISPLAY:
        return css_display_serialize(v.display);
    case CSS_COMPUTED_SHAPE_ALIGN:
        return css_align_serialize(id, v.align);
    case CSS_COMPUTED_SHAPE_TAB_SIZE:
        return v.tab_size.is_number ? css_length_serialize_number(v.tab_size.number, "")
                                    : css_length_serialize_px(v.tab_size.px.px);
    case CSS_COMPUTED_SHAPE_TEXT_INDENT: {
        const char *keywords = css_text_indent_keywords(v.text_indent);
        char *length = css_length_serialize(&v.text_indent.length), *out;
        size_t n = strlen(length) + strlen(keywords) + 1;

        out = lexbor_malloc(n);
        CHECK(out != NULL, "cssom: out of memory serializing a text-indent");
        snprintf(out, n, "%s%s", length, keywords);
        free(length);
        return out;
    }
    case CSS_COMPUTED_SHAPE_COLOR: {
        /* CSS Color 4 §16: §16.2's legacy form in sRGB, each other space's own form, and `currentcolor` as itself. */
        char text[CSS_COLOR_FUNCTION_MAX];

        if (v.color.currentcolor) return css_cv_strdup("currentcolor");
        css_color_serialize_computed(&v.color.color, text);
        return css_cv_strdup(text);
    }
    case CSS_COMPUTED_SHAPE_GRID_LINE:
        return css_grid_line_serialize(&v.grid_line, true);
    case CSS_COMPUTED_SHAPE_GRID_AUTO_FLOW:
        return css_cv_strdup(v.grid_auto_flow.column ? (v.grid_auto_flow.dense ? "column dense" : "column")
                                                     : (v.grid_auto_flow.dense ? "dense" : "row"));
    case CSS_COMPUTED_SHAPE_TRANSFORM_LIST:
        return v.transform_list != NULL ? css_transform_list_serialize(v.transform_list) : css_cv_strdup("none");
    case CSS_COMPUTED_SHAPE_TRANSFORM_FUNCTION:
        return v.transform_function != NULL
                   ? css_individual_transform_serialize(css_property_name(id), v.transform_function)
                   : css_cv_strdup("none");
    case CSS_COMPUTED_SHAPE_ORIGIN:
        return css_transform_origin_serialize(v.origin);
    case CSS_COMPUTED_SHAPE_ZOOM:
        return css_length_serialize_number(v.zoom.own, "");
    case CSS_COMPUTED_SHAPE_CONTAIN_INTRINSIC: {
        char *size = v.contain_intrinsic.none ? css_cv_strdup("none") : css_length_serialize_px(v.contain_intrinsic.size.px), *out;
        const size_t n = strlen(size) + sizeof "auto ";

        out = lexbor_malloc(n);
        CHECK(out != NULL, "cssom: out of memory serializing a contain-intrinsic size");
        snprintf(out, n, "%s%s", v.contain_intrinsic.remembers ? "auto " : "", size);
        free(size);
        return out;
    }
    case CSS_COMPUTED_SHAPE_PERSPECTIVE:
        return v.perspective.none ? css_cv_strdup("none") : css_length_serialize_px(v.perspective.depth.px);
    }
    CHECK_FAIL("a property's row states none of core/css/css_property_id.h's shapes");
}

static CssComputedValue cv_derive(lxb_dom_element_t *el, CssPropertyId id);

/* The value of `id` as a page reads it: `el`'s own, or, under an effective zoom, its lengths derived again unscaled. The
   record's answer is derived first, so everything the second derivation reads is held. The caller frees what it owns with
   css_computed_value_free where `*owned`. */
static CssComputedValue cv_unscaled_value(lxb_dom_element_t *el, CssPropertyId id, bool *owned)
{
    CssComputedValue v = cv_value(el, id);

    *owned = cv_scales(id) && css_effective_zoom(el) != 1.0;
    if (!*owned) return v;
    css_computed_style_set_unscaled(el, true);
    v = cv_derive(el, id);
    css_computed_style_set_unscaled(el, false);
    return v;
}

char *css_computed_serialize(lxb_dom_element_t *el, CssPropertyId id)
{
    bool owned;
    CssComputedValue v = cv_unscaled_value(el, id, &owned);
    char *out = cv_serialize(id, v);

    if (owned) css_computed_value_free(id, &v);
    return out;
}


CssResolvedKind css_resolved_kind(const char *name)
{
    /* §9's own table, in its own order. Each list is the spec's, including the logical-property spellings —
       a page reads `marginInlineStart` exactly as it reads `marginLeft`, and a list that carries one and not
       the other answers the same question two ways. */
    static const char *const USED[] = {
        "background-color", "border-block-end-color", "border-block-start-color", "border-bottom-color",
        "border-inline-end-color", "border-inline-start-color", "border-left-color", "border-right-color",
        "border-top-color", "box-shadow", "caret-color", "color", "outline-color",
    };
    static const char *const USED_IF_RENDERED[] = {
        "block-size", "height", "inline-size", "margin-block-end", "margin-block-start", "margin-bottom",
        "margin-inline-end", "margin-inline-start", "margin-left", "margin-right", "margin-top",
        "padding-block-end", "padding-block-start", "padding-bottom", "padding-inline-end",
        "padding-inline-start", "padding-left", "padding-right", "padding-top", "width",
        /* css-transforms §4: "The transform-origin property is a resolved value special case property like
           height." */
        "transform-origin",
        /* css-transforms-2 §9: "The perspective-origin property is a resolved value special case property like
           height." */
        "perspective-origin",
    };
    static const char *const USED_IF_POSITIONED[] = {
        "bottom", "left", "inset-block-end", "inset-block-start", "inset-inline-end", "inset-inline-start",
        "right", "top",
    };
    unsigned i;

    DCHECK(name != NULL, "CSSOM §9's classification was asked about a NULL property name");
    for (i = 0; i < sizeof(USED) / sizeof(USED[0]); i++)
        if (strcmp(USED[i], name) == 0) return CSS_RESOLVED_USED;
    for (i = 0; i < sizeof(USED_IF_RENDERED) / sizeof(USED_IF_RENDERED[0]); i++)
        if (strcmp(USED_IF_RENDERED[i], name) == 0) return CSS_RESOLVED_USED_IF_RENDERED;
    for (i = 0; i < sizeof(USED_IF_POSITIONED) / sizeof(USED_IF_POSITIONED[0]); i++)
        if (strcmp(USED_IF_POSITIONED[i], name) == 0) return CSS_RESOLVED_USED_IF_POSITIONED;
    if (strcmp(name, "line-height") == 0) return CSS_RESOLVED_LINE_HEIGHT;
    if (strcmp(name, "transform") == 0) return CSS_RESOLVED_TRANSFORM;
    if (strcmp(name, "grid-template-columns") == 0 || strcmp(name, "grid-template-rows") == 0)
        return CSS_RESOLVED_TRACK_LISTING;
    if (strcmp(name, "grid-auto-columns") == 0 || strcmp(name, "grid-auto-rows") == 0) return CSS_RESOLVED_TRACK_LISTING;
    /* §9 puts `border-spacing` under "Any other property", so its resolved value IS its computed value — and
       the kind exists anyway because that computed value is a PAIR, which `css_resolved_computed` below has no
       shape for: it asks `css_computed_models_length` and then `css_computed_value`, and this property answers
       neither. The row is the same accommodation `line-height` gets one line up, for the same reason. */
    if (strcmp(name, "border-spacing") == 0) return CSS_RESOLVED_BORDER_SPACING;
    /* §9 puts them under "Any other property", and css-color-4 §15 "Resolving <color> Values" adds "The resolved
       value of a <color> is its used value" for the colour inside a <paint>. */
    if (strcmp(name, "fill") == 0 || strcmp(name, "stroke") == 0) return CSS_RESOLVED_PAINT;
    /* The same sentence for a property whose whole value is a <color> outside §9's list (SVG 2 §14.2.4.2's
       stop-color): "The resolved value of a <color> is its used value". */
    if (strcmp(name, "stop-color") == 0 || strcmp(name, "-webkit-text-fill-color") == 0) return CSS_RESOLVED_USED;
    if (strcmp(name, "filter") == 0 || strcmp(name, "backdrop-filter") == 0) return CSS_RESOLVED_USED;
    /* And for the <color> inside a <shadow> (css-text-decor-4 §4's `text-shadow`, which §9 does not list beside
       `box-shadow`). Chrome 155 resolves it the same way: `currentcolor 3px 4px` under `color: red` reads
       `rgb(255, 0, 0) 3px 4px 0px`, and a child inherits the keyword and reads its own `color`. */
    if (strcmp(name, "text-shadow") == 0) return CSS_RESOLVED_USED;
    /* And for the two of css-scrollbars-1 §2's scrollbar-color. */
    if (strcmp(name, "scrollbar-color") == 0) return CSS_RESOLVED_USED;
    return CSS_RESOLVED_COMPUTED;
}

/* The lengths the longhands of one shorthand's resolved value derive from, and their crossings' names. */
typedef struct { CssPx *len; size_t n; JsonBuf op; } CvShorthandLengths;

/* `v`, a text whose form is `op` over the `n` lengths at `lens`, as the page reads it; or, where `over` collects a shorthand's,
   the example itself, the shorthand's whole text crossing once over all of them. */
static JSValue cv_crossing(JSContext *ctx, CvShorthandLengths *over, const CssPx *lens, size_t n, const char *op, JSValue v)
{
    if (over == NULL) {
        const unsigned types = idl_member_types("CSSStyleDeclaration", "getPropertyValue");

        return n == 1 ? viewport_env_derived(lens[0], op, types, v) : viewport_env_derived_joint(lens, n, op, types, v);
    }
    if (n != 0) {
        over->len = lexbor_realloc(over->len, (over->n + n) * sizeof *over->len);
        CHECK(over->len != NULL, "cssom: OOM collecting a shorthand's lengths");
        memcpy(over->len + over->n, lens, n * sizeof *lens);
        over->n += n;
    }
    json_buf_printf(&over->op, " (%s)", op);
    return v;
}

/* CSSOM §6.7.2's serialization of a length, and the ONE place a length crosses into a page. The string is the
   EXAMPLE; `viewport_env_derived` decides whether it crosses as itself or as the example of a concolic whose
   domain is the environment's, from the fact the length carries (css_length.h). BOTH of §9's answers come
   through here — a USED width off §10.3.3's equation and a COMPUTED `border-*-width` off §6's snap are derived
   from different facts and are the same kind of answer, and a second serializer for one of them is a second
   place for the fact to be dropped. */
static JSValue css_resolved_px(JSContext *ctx, CvShorthandLengths *over, CssPx len)
{
    char *text = css_length_serialize_px(len.px);
    JSValue v = JS_NewString(ctx, text);

    free(text);
    return cv_crossing(ctx, over, &len, 1, "serialize a length as <number>px", v);
}

/* A computed length of any kind, with the keywords `after` following it. What the string derives from is its length
   term's facts, so a `calc(100% - 2rem)` is as much a function of the default font size as a bare `2rem`. */
static JSValue css_resolved_length(JSContext *ctx, CvShorthandLengths *over, CssLength len, const char *after)
{
    char *text, op[96];
    size_t n, room;
    JSValue out;

    DCHECKF(len.kind != CSS_LENGTH_KEYWORD || *after == '\0', "a keyword was serialized with `%s` after it", after);
    if (len.kind == CSS_LENGTH_KEYWORD) return JS_NewString(ctx, css_keyword_name(len.keyword));
    if (len.kind == CSS_LENGTH_ABSOLUTE && *after == '\0') return css_resolved_px(ctx, over, len.px);
    /* A tree keeps its percentages, so its text derives from its leaves' environment facts only. */
    DCHECK(len.tree == NULL || css_math_tree_env(len.tree) == CSS_ENV_NONE,
           "a computed calculation tree whose leaves carry an environment fact was serialized, and its text "
           "reaches the page with no source. Build the joint fact carrier over a tree's leaves for "
           "viewport_env_derived, as a Sum passes its length term");
    if (len.kind == CSS_LENGTH_CALCULATED && len.tree == NULL && len.px.px == 0.0 && len.px.env == CSS_ENV_NONE)
        DFAIL("a calculation of a percentage and a zero length was serialized, and `calc(50%)` (css-values-4 §10.10.1 "
              "returns a Sum's single child, so `50%`) and `calc(50% + 0px)` (which keeps both terms) arrive alike. "
              "Build a flag beside core/css/css_math.c's `pct_term` that says the length term existed, and have "
              "css_length_parse answer CSS_LENGTH_PERCENTAGE without it");
    text = css_length_serialize(&len);
    n = strlen(text);
    room = strlen(after) + 1;
    text = realloc(text, n + room);
    CHECK(text != NULL, "a computed length's text could not be held");
    memcpy(text + n, after, room);
    out = JS_NewString(ctx, text);
    free(text);
    if (len.kind == CSS_LENGTH_PERCENTAGE || len.tree != NULL) return out;
    /* The string reads the percentage and the keywords too, so each is an operand of the crossing, by value. */
    if (len.kind == CSS_LENGTH_ABSOLUTE) snprintf(op, sizeof op, "serialize a length as <number>px%s", after);
    else snprintf(op, sizeof op, "serialize calc(%.17g%% + <number>px)%s", len.pct, after);
    return cv_crossing(ctx, over, &len.px, 1, op, out);
}

/* The corner whose radius is `name`, as css_computed_border_radius numbers them, or -1. */
static int cv_radius_corner(const char *name)
{
    static const char *const CORNER[] = { "border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius",
                                          "border-bottom-left-radius" };
    int i;

    for (i = 0; i < 4; i++)
        if (strcmp(CORNER[i], name) == 0) return i;
    return -1;
}

/* css-backgrounds-3 §4.1's computed value, two <length-percentage>s, the second left out where it is the
   first. */
static char *cv_radius_text(lxb_dom_element_t *el, int corner)
{
    CssLength r[2];
    char *h, *v, *out;
    size_t n;

    css_computed_border_radius(el, corner, r);
    if (css_effective_zoom(el) != 1.0) {
        css_computed_style_set_unscaled(el, true);
        css_computed_border_radius(el, corner, r);
        css_computed_style_set_unscaled(el, false);
    }
    h = css_length_serialize(&r[0]);
    v = css_length_serialize(&r[1]);
    n = strlen(h) + strlen(v) + 2;
    out = lexbor_malloc(n);
    CHECK(out != NULL, "css: OOM serializing a border radius");
    snprintf(out, n, "%s%s%s", h, strcmp(h, v) == 0 ? "" : " ", strcmp(h, v) == 0 ? "" : v);
    free(h);
    free(v);
    return out;
}

char *css_computed_text(lxb_dom_element_t *el, const char *name)
{
    const int corner = cv_radius_corner(name);

    if (corner >= 0) return cv_radius_text(el, corner);
    if (name[0] == '-' && name[1] == '-') return css_custom_property_computed(el, name);
    return css_computed_models(name) ? css_computed_serialize(el, css_property_id_of(name)) : css_cv_specified(el, name);
}

/* The computed value, for a property whose resolved value CSSOM §9 "Resolved Values" says is the computed value.
   A length is serialized from the CssLength its own entry answers rather than from text, which carries its
   environment facts across: `borderTopWidth` is a function of the device pixel ratio. */
static JSValue css_resolved_computed(JSContext *ctx, CvShorthandLengths *over, lxb_dom_element_t *el, const char *name)
{
    char *v;
    JSValue out;
    bool owned;   /* a length value owns nothing */

    if (css_computed_models_length(name))
        return css_resolved_length(ctx, over, cv_unscaled_value(el, css_property_id_of(name), &owned).length, "");
    if (strcmp(name, "text-indent") == 0) {
        CssTextIndent t = cv_unscaled_value(el, CSS_PROPERTY_TEXT_INDENT, &owned).text_indent;

        return css_resolved_length(ctx, over, t.length, css_text_indent_keywords(t));
    }
    /* css-text-3 §4.2's `tab-size` length is minted, since it is a function of whatever facts its units read. */
    if (strcmp(name, "tab-size") == 0) {
        CssTabSize t = cv_unscaled_value(el, CSS_PROPERTY_TAB_SIZE, &owned).tab_size;

        if (!t.is_number) return css_resolved_px(ctx, over, t.px);
    }
    v = css_computed_text(el, name);
    /* A property no cascade layer answers at all — a custom property nobody set — is the EMPTY STRING, which
       is §6.6.1's own answer for one that is not set rather than a default standing in for a value.
       A SUPPORTED PROPERTY MAY NOT REACH THAT ARM, asserted here rather than left true by agreement between
       the four places an initial value comes from. The defect it forbids does not arrive as a CRASH, which is
       why prose recording it was not enough: a registered longhand whose own `Initial:` line states a value
       answers `""`, and `""` is a value a PAGE READS — so no forcing function fires, and the page diverges
       from the browser with nothing anywhere to say so. THE GUARD IS THE SUPPORTED-PROPERTY SET because that
       is the set CSSOM §6.6.1 "The CSSStyleDeclaration Interface" installs a per-property IDL attribute for:
       a name inside it is one a page can READ and must therefore have a value, while a name outside it — a
       custom property, or any string a page hands getPropertyValue — is one the empty string is the right
       answer for.
       RETIREMENT: this guard goes when `cssom_initial_value` cannot answer NULL for a supported property BY
       CONSTRUCTION, which is a change to that entry's shape rather than to this line. */
    DCHECK(v != NULL || cssom_supported_css_property_named(name) == NULL,
           "a property in CSSOM §2 \"Terminology\"'s supported CSS property set answered NO value at any "
           "cascade layer AND no initial value, so §6.6.1's answer for a property that is NOT SET is about to "
           "be given for one that IS. `cssom_initial_value` reads an `Initial:` line from FOUR sources — "
           "lexbor's registry, the table for properties that registry does not carry, the table that overrides "
           "an answer it gives, and the background longhands' own component — so a NULL here names a "
           "supported property none of the four answers for. STATE THE INITIAL VALUE AT THE SOURCE THAT OWNS "
           "THE PROPERTY and never as a fifth list beside them: the value is the property's own `Initial:` "
           "line, and a fact with two sources is one whose unread copy drifts");
    out = v ? JS_NewString(ctx, v) : JS_NewStringLen(ctx, "", 0);
    free(v);
    return out;
}

/* Does `spec` hold the ident `currentcolor` anywhere, ASCII case-insensitively — inside a light-dark() or a CSS
   Color 5 color-mix(), where a whole-value test cannot see it. A false positive costs one used `color` lookup
   and changes no answer. */
static bool css_cv_mentions_currentcolor(const char *spec)
{
    static const char KW[] = "currentcolor";
    size_t i, k, n = strlen(spec);

    for (i = 0; i + sizeof KW - 1 <= n; i++) {
        for (k = 0; k < sizeof KW - 1 && tolower((unsigned char)spec[i + k]) == KW[k]; k++) {}
        if (k == sizeof KW - 1) return true;
    }
    return false;
}

/* `color`'s inherited colour at `el`: its parent's computed `color`, held because `color` inherits and the chain
   is derived top down, or at the root §7.1's initial CanvasText in the root's scheme. */
static CssColor cv_color_inherited(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = css_parent_element(el);
    CssStyleColor held;
    CssColor c;
    char *init;
    bool ok;

    if (parent != NULL) {
        held = css_computed_style_held(parent, CSS_PROPERTY_COLOR).color;
        DCHECK(!held.currentcolor, "`color` computed to `currentcolor`, which on `color` is its inherited value");
        return held.color;
    }
    init = cssom_initial_value("color");
    ok = init != NULL && css_color_parse_in(init, strlen(init), NULL, css_element_color_scheme(el), &c);
    DCHECK(ok, "`color`'s initial value is not a <color>; CSS Color 4 gives it `canvastext`");
    free(init);
    return ok ? c : CSS_COLOR_OPAQUE_BLACK;
}

/* §15's computed colour of `id` from the specified value `spec` on `el`. False for a value that is not a
   `<color>`, which only a substitution can produce (invalid at computed-value time).
   §15.5: `currentcolor` computes to itself, and on `color` its value is the inherited one. A `currentcolor`
   nested in a light-dark() or color-mix() is resolved here against this element's `color`.
   Named residual: css-color-5 keeps such a nested `currentcolor` unresolved in the computed value, so a
   descendant that inherits the value resolves it against its own `color`. The next diff carries the unresolved
   colour tree in CssStyleColor. Its absence shows as `border-color: inherit` under a parent whose border colour
   mixes currentcolor taking the parent's `color` where Chrome takes the child's. */
static bool cv_color_of(lxb_dom_element_t *el, CssPropertyId id, const char *spec, CssStyleColor *out)
{
    CssColor current, *cur = NULL;

    out->currentcolor = false;
    /* Chrome 155's focus ring colour, which its outline-color grammar alone admits: rgb(16, 16, 16) under a
       light used color scheme and rgb(238, 238, 238) under a dark one (measured). */
    if (css_cv_kw_is(spec, "-webkit-focus-ring-color")) {
        double v = (css_element_color_scheme(el) == CSS_COLOR_SCHEME_DARK ? 238.0 : 16.0) / 255.0;

        DCHECKF(id == CSS_PROPERTY_OUTLINE_COLOR, "`%s` holds -webkit-focus-ring-color, which only outline-color's "
                "grammar admits", css_property_name(id));
        out->color = css_color_make(CSS_COLOR_SPACE_SRGB, v, v, v, 1.0, 0u, true);
        return true;
    }
    if (css_cv_kw_is(spec, "currentcolor")) {
        if (id == CSS_PROPERTY_COLOR) {
            out->color = cv_color_inherited(el);
            return true;
        }
        out->currentcolor = true;
        out->color = CSS_COLOR_OPAQUE_BLACK;
        return true;
    }
    if (css_cv_mentions_currentcolor(spec)) {
        if (id == CSS_PROPERTY_COLOR) {
            current = cv_color_inherited(el);
        } else if (!css_used_color(el, "color", &current)) {
            return false;
        }
        cur = &current;
    }
    return css_color_parse_in(spec, strlen(spec), cur, css_element_color_scheme(el), &out->color);
}

/* One COLOR-shaped computed value: CSS Cascade §7's defaulting over the cascaded value, then §15. */
static CssStyleColor cv_color(lxb_dom_element_t *el, CssPropertyId id)
{
    const char *name = css_property_name(id);
    CssDefaulting defaulting;
    CssStyleColor out;
    lxb_dom_element_t *parent;
    char *spec;
    bool ok;

    css_cv_modelled(el, name);
    spec = css_cv_cascaded(el, name);
    defaulting = css_defaulting_of(name, spec);
    /* css-values-5 "Invalid Substitution": a value that is not a `<color>` after substitution is invalid at
       computed-value time and defaults as `unset`. */
    if (defaulting == CSS_DEFAULTING_DECLARED) {
        ok = cv_color_of(el, id, spec, &out);
        free(spec);
        if (ok) return out;
        defaulting = css_defaulting_of(name, "unset");
    } else {
        free(spec);
    }
    DCHECKF(defaulting != CSS_DEFAULTING_DECLARED, "`%s`: CSS Cascade 5 §7.3.3's `unset` defaulted to a declared "
            "value", name);
    if (defaulting == CSS_DEFAULTING_INHERITED) {
        parent = css_parent_element(el);
        if (parent != NULL) return css_computed_style_held(parent, id).color;
    }
    /* §7.1's initial value, which is also §7.2's answer for the root element. */
    spec = cssom_initial_value(name);
    DCHECKF(spec != NULL, "`%s`: §7.1 produced no initial value for a colour property", name);
    ok = spec != NULL && cv_color_of(el, id, spec, &out);
    DCHECKF(ok, "`%s`: the initial value is not a <color>", name);
    free(spec);
    if (!ok) {
        out.currentcolor = false;
        out.color = CSS_COLOR_OPAQUE_BLACK;
    }
    return out;
}

CssStyleColor css_computed_color_by(lxb_dom_element_t *el, CssPropertyId id)
{
    DCHECKF(css_property_shape(id) == CSS_COMPUTED_SHAPE_COLOR,
            "`%s`: css_computed_color was asked for a property whose row is not COLOR-shaped "
            "(core/css/css_property_id.h); ask the entry its shape names", css_property_name(id));
    return cv_value(el, id).color;
}

/* ---- the one derivation ------------------------------------------------------------------------------------- */

/* `id`'s computed value on `el` by its row's shape, from the cascaded value. Every inherited value it reads is the
   parent's held one, which cv_value derived first. */
static CssComputedValue cv_derive(lxb_dom_element_t *el, CssPropertyId id)
{
    CssComputedValue v;

    switch (css_property_shape(id)) {
    case CSS_COMPUTED_SHAPE_TEXT:           v.text = css_cv_computed(el, id); return v;
    case CSS_COMPUTED_SHAPE_LENGTH:         v.length = cv_length(el, id); return v;
    case CSS_COMPUTED_SHAPE_LINE_HEIGHT:    v.line_height = cv_line_height(el); return v;
    case CSS_COMPUTED_SHAPE_BORDER_SPACING: v.border_spacing = cv_border_spacing(el); return v;
    case CSS_COMPUTED_SHAPE_KEYWORD:        v.keyword = cv_keyword(el, id); return v;
    case CSS_COMPUTED_SHAPE_DISPLAY:        v.display = cv_display(el); return v;
    case CSS_COMPUTED_SHAPE_ALIGN:          v.align = cv_align(el, id); return v;
    case CSS_COMPUTED_SHAPE_TAB_SIZE:       v.tab_size = cv_tab_size(el); return v;
    case CSS_COMPUTED_SHAPE_TEXT_INDENT:    v.text_indent = cv_text_indent(el); return v;
    case CSS_COMPUTED_SHAPE_COLOR:          v.color = cv_color(el, id); return v;
    case CSS_COMPUTED_SHAPE_GRID_LINE:      v.grid_line = cv_grid_line(el, id); return v;
    case CSS_COMPUTED_SHAPE_GRID_AUTO_FLOW: v.grid_auto_flow = cv_grid_auto_flow(el); return v;
    case CSS_COMPUTED_SHAPE_TRANSFORM_LIST: v.transform_list = cv_transform_list(el); return v;
    case CSS_COMPUTED_SHAPE_TRANSFORM_FUNCTION: v.transform_function = cv_individual_transform(el, id); return v;
    case CSS_COMPUTED_SHAPE_ORIGIN:         v.origin = cv_origin(el, id); return v;
    case CSS_COMPUTED_SHAPE_PERSPECTIVE:    v.perspective = cv_perspective(el); return v;
    case CSS_COMPUTED_SHAPE_ZOOM:           v.zoom = cv_zoom(el); return v;
    case CSS_COMPUTED_SHAPE_CONTAIN_INTRINSIC: v.contain_intrinsic = cv_contain_intrinsic(el, id); return v;
    }
    CHECK_FAIL("a property's row states none of core/css/css_property_id.h's shapes");
}

/* `el`'s computed value for `id`: its record's, derived on the first ask with those of the ancestors it is a
   function of, topmost first. A part the value owns is borrowed until the record lets the element go. */
static CssComputedValue cv_value(lxb_dom_element_t *el, CssPropertyId id)
{
    CssComputedValue v;
    CvChain c;
    size_t i;

    DCHECK(el != NULL, "a computed value was asked of no element");
    css_computed_style_require_record();
    if (css_computed_style_find(el, id, &v)) return v;
    cv_chain(el, id, &c);
    /* What a value is derived with (a glyph measured for `ch`) is no answer's cost, as a cascaded style's collection is. */
    layout_cost_open_none();
    for (i = 0; i < c.n; i++)
        if (!css_computed_style_ask(c.v[i], id, &v)) {
            v = cv_derive(c.v[i], id);
            css_computed_style_answer(c.v[i], id, &v);
        }
    layout_cost_close_none();
    cv_chain_free(&c);
    return css_computed_style_held(el, id);
}

/* CSSOM §9's used colour of `name` on `el` (CSS Color 4 §15.5: `currentcolor` is the used `color` of the same
   element), in the space its value resolves to. The engine has a computed colour only for the COLOR-shaped
   rows; false for any other colour property, after the crash naming which absence it is. */
static bool cv_used_color_derive(lxb_dom_element_t *el, const char *name, CssColor *out)
{
    CssPropertyId id = css_property_id_of(name);
    CssStyleColor c;

    DCHECK(el != NULL && name != NULL && out != NULL, "CSSOM §9's used colour was asked with no element, no "
                                                      "property name or nowhere to put it");
    if (id == CSS_PROPERTY_INVALID || css_property_shape(id) != CSS_COMPUTED_SHAPE_COLOR) {
        DFAILF("`%s`: CSSOM §9 asks a used colour this engine has no computed colour for. The logical border "
               "colours (`border-block-start-color` and the rest) map to a physical side through css-logical "
               "§2's writing-mode mapping, which is to be built; `caret-color` needs css-ui-4 §5.2.4's `caret` "
               "shorthand and a registry row. Give the property a COLOR row once its value is cascaded", name);
        return false;
    }
    c = css_computed_color(el, name);
    if (!c.currentcolor) {
        *out = c.color;
        return true;
    }
    c = css_computed_color(el, "color");
    DCHECK(!c.currentcolor, "`color` computed to `currentcolor`, which on `color` is its inherited value");
    *out = c.color;
    return true;
}

/* CSSOM §9 "Resolved Values"' used colour, for a property §9's unconditional used-value list names. */
static bool css_used_color_in_space(lxb_dom_element_t *el, const char *name, CssColor *out)
{
    DCHECK(name != NULL, "CSSOM §9's used colour was asked for with no property name");
    DCHECK(css_resolved_kind(name) == CSS_RESOLVED_USED,
           "CSSOM §9's used colour was asked for a property §9 does not put in its unconditional used-value "
           "list. That list is this file's own table, read from §9's text, so a name outside it is a caller "
           "asking a question §9 answers somewhere else — `width` resolves to a used value only IF RENDERED, "
           "`top` only IF POSITIONED, and anything else resolves to its COMPUTED value");
    DCHECK(strcmp(name, "box-shadow") != 0 && strcmp(name, "text-shadow") != 0 && strcmp(name, "filter") != 0 &&
               strcmp(name, "backdrop-filter") != 0 && strcmp(name, "scrollbar-color") != 0,
           "CSSOM §9's used colour was asked for a shadow, whose value is a list of `<shadow>`s and not one "
           "`<color>`: css_shadow_resolved answers it in `css_resolved_value`'s own arm");
    return cv_used_color_derive(el, name, out);
}

bool css_used_color(lxb_dom_element_t *el, const char *name, CssColor *out)
{
    DCHECKF(name != NULL && css_property_value_is_color(name),
            "`%s`: a painter asked the used colour of a property whose value is not a `<color>`; a `<paint>` "
            "(SVG 2 §13.2's fill and stroke) or a `<shadow>` has its own used value", name ? name : "(null)");
    if (!cv_used_color_derive(el, name, out)) return false;
    /* §11's conversion to sRGB, the space core/paint/display_list.h's ink is stated in. */
    css_color_convert(out, CSS_COLOR_SPACE_SRGB);
    return true;
}

/* §9's two escapes read "the resolved value of the display property", which is the computed one — `display` is
   in "any other property". A pseudo-element answers through the box it generates: a ::before or ::after has one
   exactly when core/layout/generated_content.h generates it (css-pseudo-4 §4.1), as Chrome 155.0.8059.84 lays
   it out (getComputedStyle(el, '::before').width is a used px value under a `content` that is not `none`, and
   the declared `7px` under `content: none`), and an element under a `display: none` one has none, whose lengths Chrome
   159.0.8154.112 reads as computed (`5%`). Other pseudo-elements answer their computed values: css-lists-3 §3.1 applies no box-model
   property to ::marker. */
static bool resolved_display_generates_a_box(lxb_dom_element_t *el)
{
    const PseudoElement *pe = pseudo_element_from(el);
    lxb_dom_element_t *up;

    for (up = pe != NULL ? pe->originating : css_parent_element(el); up != NULL; up = css_parent_element(up))
        if (css_computed_display_is(up, CSS_KEYWORD_NONE)) return false;
    if (pe != NULL)
        return (pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE || pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER) &&
               generated_content_box(pe->originating, pe->id) == el &&
               css_computed_display(el).kind != CSS_DISPLAY_BOX;
    return css_computed_display(el).kind != CSS_DISPLAY_BOX;
}

/* css-grid-1 §7.2.6's condition on a resolved track listing: `el` "generates a grid container box". */
static bool resolved_is_grid_container_box(lxb_dom_element_t *el)
{
    CssDisplay d = css_computed_display(el);

    return d.kind == CSS_DISPLAY_PAIR && d.inner == CSS_KEYWORD_GRID && resolved_display_generates_a_box(el);
}

/* The asks `resolved_display_generates_a_box` reads under a resting drive. */
static bool resolved_display_generates_a_box_ask(lxb_dom_element_t *el)
{
    const PseudoElement *pe = pseudo_element_from(el);

    if (pe == NULL ||
        !(pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE || pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER))
        return true;
    return generated_content_box_ask(pe->originating, pe->id);
}

/* §6.6.1's getPropertyValue SHORTHAND STEP, over RESOLVED values — "for each longhand property longhand that
   property maps to, IN CANONICAL ORDER ... if declaration is null, then return the empty string ... return the
   serialization of list". A COMPUTED block reaches it here rather than through the block's own declarations
   because §7.2's declarations are not stored: they are "the resolved value of every longhand property", derived
   per read, so the list this step builds is built by asking for each longhand's resolved value.
   THE CASCADE IS OVER LONGHANDS, so a shorthand that fell past this would reach cssom_cascaded_value, which
   asserts against exactly that: no layer declares a shorthand, and the answer would be the property's initial
   value with nothing to say the longhands that DID set it were never looked at. */
static JSValue css_resolved_longhand_held(JSContext *ctx, CvShorthandLengths *over, lxb_dom_element_t *el, const char *name);

/* css-ui-4 §3.1's `outline` as Chrome 155 resolves it: the used colour, the style and the width, space-separated,
   initial or not (`rgb(1, 2, 3) none 3px`). The width is snapped to device pixels, so the string is minted over
   its length and carries that fact. */
static JSValue css_resolved_outline(JSContext *ctx, lxb_dom_element_t *el)
{
    CssColor color;
    char ctext[CSS_COLOR_FUNCTION_MAX], op[CSS_COLOR_FUNCTION_MAX + 64], *wtext, *text;
    CssLength w = { .kind = CSS_LENGTH_ABSOLUTE, .px = css_unscaled_px(el, css_computed_length(el, "outline-width").px) };
    const char *style = css_keyword_name(css_computed_keyword(el, "outline-style"));
    size_t len;
    JSValue v;

    DCHECKF(w.kind == CSS_LENGTH_ABSOLUTE, "`outline-width` computed to length kind %u", (unsigned)w.kind);
    if (!css_used_color_in_space(el, "outline-color", &color) || w.kind != CSS_LENGTH_ABSOLUTE)
        return JS_NewStringLen(ctx, "", 0);
    css_color_serialize_computed(&color, ctext);
    wtext = css_length_serialize_px(w.px.px);
    len = strlen(ctext) + strlen(style) + strlen(wtext) + 3;
    text = malloc(len);
    CHECK(text != NULL, "cssom: OOM serializing the resolved `outline`");
    snprintf(text, len, "%s %s %s", ctext, style, wtext);
    free(wtext);
    v = JS_NewString(ctx, text);
    free(text);
    /* The string reads the colour and the style too, so both are operands of the crossing, by value. */
    snprintf(op, sizeof op, "serialize %s %s <number>px", ctext, style);
    return viewport_env_derived(w.px, op, idl_member_types("CSSStyleDeclaration", "getPropertyValue"), v);
}

/* `font` as Blink's ComputedStyleUtils::ValueForFont resolves it: css-fonts-4 §2.7's grammar over the computed values, with
   what is initial left out, and the empty string where a value is none the shorthand can state. `font-synthesis` and
   `font-palette`, which it resets too, are not asked. */
static JSValue css_resolved_font(JSContext *ctx, lxb_dom_element_t *el)
{
    static const char *const RESET[] = { "font-size-adjust", "font-kerning", "font-feature-settings", "font-language-override",
                                         "font-optical-sizing", "font-variation-settings", "font-variant-position",
                                         "font-variant-ligatures", "font-variant-numeric", "font-variant-alternates",
                                         "font-variant-east-asian", "font-variant-emoji" };
    CssKeyword caps = css_computed_keyword(el, "font-variant-caps");
    CssLineHeight lh = css_computed_line_height(el);
    CssPx size = css_unscaled_px(el, css_font_size_px(el)), all = size;
    char *style, *width, *family, *text, *before;
    const char *width_kw;
    double weight = css_computed_font_weight(el);
    JsonBuf b = { 0 };
    CssFontRange range = { 0.0, 0.0 };
    JSValue v;
    size_t i;
    bool states = caps == CSS_KEYWORD_NORMAL || caps == CSS_KEYWORD_SMALL_CAPS;

    for (i = 0; states && i < sizeof RESET / sizeof RESET[0]; i++) {
        char *has = css_computed_models(RESET[i]) ? css_computed_serialize(el, css_property_id_of(RESET[i]))
                                                  : css_cv_specified(el, RESET[i]);
        char *init = cssom_initial_value(RESET[i]);

        states = has == NULL || init == NULL || strcmp(has, init) == 0;
        free(has);
        free(init);
    }
    width = css_computed_value(el, "font-stretch");
    states = states && css_font_face_width(width, &range);
    free(width);
    width_kw = css_font_face_width_keyword(range.lo);
    if (!states || width_kw == NULL) return JS_NewStringLen(ctx, "", 0);

    style = css_computed_value(el, "font-style");
    if (strcmp(style, "normal") != 0) json_buf_printf(&b, "%s ", style);
    free(style);
    if (caps == CSS_KEYWORD_SMALL_CAPS) json_buf_raw(&b, "small-caps ");
    if (weight != 400.0) {
        text = css_length_serialize_number(weight, " ");
        json_buf_raw(&b, text);
        free(text);
    }
    if (strcmp(width_kw, "normal") != 0) json_buf_printf(&b, "%s ", width_kw);
    before = json_buf_take(&b);
    family = css_computed_value(el, "font-family");
    text = css_length_serialize_px(size.px);
    json_buf_printf(&b, "%s%s", before, text);
    free(text);
    if (lh.kind != CSS_LINE_HEIGHT_NORMAL) {
        CssPx line = css_unscaled_px(el, css_used_line_height_px(el));

        text = css_length_serialize_px(line.px);
        json_buf_printf(&b, " / %s", text);
        free(text);
        all = css_px_add(size, line);
    }
    json_buf_printf(&b, " %s", family);
    text = json_buf_take(&b);
    v = JS_NewString(ctx, text);
    free(text);
    /* The string's lengths carry the facts they derive from, joined, and its other parts are the crossing's by value. */
    json_buf_printf(&b, "serialize %s<number>px%s %s", before, lh.kind != CSS_LINE_HEIGHT_NORMAL ? " / <number>px" : "", family);
    text = json_buf_take(&b);
    v = viewport_env_derived(all, text, idl_member_types("CSSStyleDeclaration", "getPropertyValue"), v);
    free(text);
    free(before);
    free(family);
    return v;
}

/* A border shorthand's value over the `n` resolved values `v` of its longhands `lh`, which it can state: the width, the style and
   the colour of one side, initial or not, as Chrome 159.0.8154.112 resolves it (`0px none rgb(0, 0, 0)`). NULL for a shorthand
   that does not set all three. */
static char *cv_border_resolved(const char *name, const char *const *lh, const char *const *v, unsigned n)
{
    static const char *const PART[3] = { "-width", "-style", "-color" };
    const char *found[3] = { NULL, NULL, NULL };
    size_t len;
    char *out;

    if (strncmp(name, "border", 6) != 0) return NULL;
    for (unsigned i = 0; i < n; i++)
        for (int k = 0; k < 3; k++) {
            const size_t at = strlen(lh[i]);

            if (found[k] == NULL && at > 6 && strcmp(lh[i] + at - 6, PART[k]) == 0) found[k] = v[i];
        }
    if (found[0] == NULL || found[1] == NULL || found[2] == NULL) return NULL;
    len = strlen(found[0]) + strlen(found[1]) + strlen(found[2]) + 3;
    out = malloc(len);
    CHECK(out != NULL, "cssom: OOM serializing a resolved border");
    snprintf(out, len, "%s %s %s", found[0], found[1], found[2]);
    return out;
}

/* Whether `name` is `grid-template-rows` or `-columns` with a track list, or a `subgrid` that is one. */
static bool cv_grid_has_track_list(lxb_dom_element_t *el, const char *name)
{
    const bool rows = strcmp(name, "grid-template-rows") == 0;
    CssGridTrackList list;
    bool any;

    if (!rows && strcmp(name, "grid-template-columns") != 0) return false;
    if (css_computed_grid_is_subgrid(el, rows)) return grid_subgrid_parent(el, rows) != NULL;
    any = css_computed_grid_track_list(el, name, &list);
    css_grid_track_list_free(&list);
    return any;
}

static JSValue css_resolved_shorthand(JSContext *ctx, lxb_dom_element_t *el, const char *name,
                                      const char *const *lh, unsigned n)
{
    JSValue parts[CSS_SHORTHAND_MAX_LONGHANDS];
    const char *values[CSS_SHORTHAND_MAX_LONGHANDS];
    unsigned i, held = 0, converted = 0;
    bool all = true;
    CvShorthandLengths all_over = { NULL, 0, { 0 } }, *over = &all_over;
    char *value = NULL, *op;
    JSValue out;

    CHECK(n <= CSS_SHORTHAND_MAX_LONGHANDS,
          "cssom: a shorthand's longhand list outgrew the array §9's resolved value sized from it");
    if (strcmp(name, "outline") == 0) return css_resolved_outline(ctx, el);
    if (strcmp(name, "font") == 0) return css_resolved_font(ctx, el);
    json_buf_printf(&over->op, "serialize %s over", name);
    for (i = 0; i < n && all; i++) {
        size_t before = over->n;
        const char *fixed;

        DCHECK(!css_shorthand_is_shorthand(lh[i]),
               "a shorthand's longhand list names another shorthand; §6.6.1's step maps a shorthand to longhands");
        fixed = css_shorthand_unsupported_value(lh[i]);
        /* `grid-template` has a track list as it is computed, and the tracks laid out for `none` alone (Chrome 159.0.8154.112). */
        if (fixed != NULL) parts[i] = JS_NewString(ctx, fixed);
        else if (strcmp(name, "grid-template") == 0 && cv_grid_has_track_list(el, lh[i])) parts[i] = css_resolved_computed(ctx, over, el, lh[i]);
        else parts[i] = css_resolved_longhand_held(ctx, over, el, lh[i]);
        if (JS_IsException(parts[i])) { all = false; break; }
        held = i + 1;
        DCHECKF(JS_IsString(parts[i]), "`%s`, a longhand of `%s`, resolved past cv_crossing to a value that is no text", lh[i],
                name);
        values[i] = JS_ToCString(ctx, parts[i]);
        if (!values[i]) { all = false; break; }
        converted = i + 1;
        /* A part that reads no length is the crossing's by value. */
        if (over->n == before) json_buf_printf(&over->op, " %s", values[i]);
        /* "If declaration is null, then return the empty string" — which is the answer for a longhand this
           build resolves no value for, and therefore for every shorthand one of whose longhands it does not. */
        if (*values[i] == '\0') all = false;
    }
    /* CSS Transitions' `transition` writes its computed items by Chrome 155's own rule, not the specified one
       (core/css/css_transition_shorthand.h). */
    if (all && strcmp(name, "transition") == 0) value = css_transition_shorthand_resolved((const char *const *)values);
    else if (all) value = css_shorthand_serialize_value(name, (const char *const *)values);
    if (value != NULL) {
        char *border = cv_border_resolved(name, lh, (const char *const *)values, n);

        if (border != NULL) {
            free(value);
            value = border;
        }
    }
    for (i = 0; i < converted; i++) JS_FreeCString(ctx, values[i]);
    for (i = 0; i < held; i++) JS_FreeValue(ctx, parts[i]);
    out = value ? JS_NewString(ctx, value) : JS_NewStringLen(ctx, "", 0);
    free(value);
    /* Which parts are written depends on which are equal, so even an empty answer is one over all of them. */
    op = json_buf_take(&over->op);
    out = cv_crossing(ctx, NULL, over->len, over->n, op, out);
    free(op);
    lexbor_free(over->len);
    return out;
}

/* CSSOM §9 "Resolved Values"' INSET ENTRY, past the two conjuncts its caller has already asked. §9's third is
   "and the property is not over-constrained", and it needs no branch of its own — which is a DERIVATION and
   not an omission. The conjunct exists to keep a SOLVE's rewriting of an inset off the page: css-position-3
   §3.3 "Relative Positioning" ignores the end side's computed value when neither member is `auto`, and
   §3.5.2 "Resolving Overconstrained Insets" reduces "the weaker inset in the affected axis" when an
   inset-modified containing block goes below zero. Both rewrite a member that was DECLARED, and neither can
   touch one that is `auto` — §3.3's case is "If neither is auto" and §3.5.2's weaker inset is the `auto` one
   when exactly one is. So answering a declared inset from its OWN length, and asking a solve only for an
   `auto` one, discharges the conjunct for every configuration at once rather than testing it per member.
   THE SPLIT IS ON §3.1's `Value:` LINE, `auto | <length-percentage>`, and it is written as a positive list of
   the three length shapes rather than as `!= auto`. `position` and the insets both take the cascade's
   as-specified arm, which validates no keyword grammar, so a page's `top: bogus` and `position: bogus` reach
   here as a keyword and a scheme this section does not name — and those bytes are the PAGE's, so no assert may
   stand on either. Both take §9's own "otherwise" arm, which is the answer a static element gets and which
   fabricates nothing.
   AN INSET IS NOT A `used_value_px` ROW, AND THAT IS THE ONE RE-DERIVABLE WRONG REMEDY THE CRASH THIS REPLACED
   LEFT BEHIND. It observed correctly that the four insets are not among the ten physical box-model lengths
   that entry carries, and then read that as work to do — `adding them is adding a group, not a case`. That run
   is THIS TREE'S OWN RETIRED PROSE and it is in backticks for that reason: a spelling being SHOWN goes outside
   the quotation channel by construction, and in quotation marks it is judged against the nearest citation
   above it, which is CSSOM §9 and does not contain it. It is
   not: `used_value_px` answers ONE property from ONE element, and neither inset section can be asked that way.
   css-position-3 §3.3 states its rules over BOTH members of an axis at once ("opposing used values in a given
   axis must be negations of each other"), so neither is readable without the other; CSS 2.1 §10.3.7 solves
   five terms from one constraint equation, so an inset comes out of it beside the size and the two margins.
   core/layout/used_value.h's two offset entries are that pair and that solve, and they argue the case at their
   own declarations. Routing this arm through `used_value_px` would also be WRONG rather than merely awkward:
   the solve rewrites an over-constrained inset, which is exactly what §9's third conjunct exists to keep off
   the page. */
static JSValue css_resolved_inset(JSContext *ctx, CvShorthandLengths *over, lxb_dom_element_t *el, const char *name)
{
    /* The four physical members, each with the two facts a derivation needs from it. `vertical` is
       css-position-3 §3.1's percentage AXIS and `trailing` is §3.3's END SIDE; they are independent, which is
       why this is a table and not a pair of parities over one index. */
    static const struct { const char *name; bool vertical; bool trailing; } PHYS[] = {
        { "top",    true,  false },
        { "right",  false, true  },
        { "bottom", true,  true  },
        { "left",   false, false },
    };
    const char *phys = name;
    bool physical = true;
    int side = -1;
    unsigned i;
    CssLength len;
    CssKeyword pos;

    /* A flow-relative inset arrives as its partner (css_resolved_physical). */
    DCHECKF(css_logical_group_of(name, &physical) == CSS_LOGICAL_GROUP_INSET && physical,
            "CSSOM §9's inset arm was reached for `%s`, which is not a physical member of css-logical-1 §4's "
            "`inset` group", name);
    for (i = 0; i < sizeof(PHYS) / sizeof(PHYS[0]); i++)
        if (strcmp(PHYS[i].name, phys) == 0) side = (int)i;
    /* THE RELEASE ARM IS §9's OWN "OTHERWISE", STATED RATHER THAN FALLEN INTO: the assert above is dev-only,
       so a build with it compiled out has to leave this somewhere defined, and the computed value is the one
       answer that is right for every property whose scheme §9.3.1 does not name. */
    if (side < 0) return css_resolved_computed(ctx, over, el, name);

    len = css_computed_length(el, phys);
    /* A DECLARED INSET — §3.1's `<length-percentage>`, in any of the three shapes a `CssLength` carries one
       as. Its used value is its own length resolved against the axis basis in every configuration the two
       rewriting rules above do not reach, and where they DO reach it §9's third conjunct is what sends the
       page here instead of to the solve. A sticky box's percentage is resolved against §3.1's scrollport
       basis rather than the containing block (core/layout/used_value.h). */
    if (len.kind == CSS_LENGTH_ABSOLUTE || len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED) {
        pos = css_computed_keyword(el, "position");
        /* NAMED RESIDUAL — WHAT IS NOT COVERED: css-position-3 §3.5.2 "Resolving Overconstrained Insets" is
           stated over the one configuration in which a declared inset's answer is NOT its own length. "If the
           inset-modified containing block size in any axis is less than zero, then the weaker inset in the
           affected axis is reduced (possibly becoming negative) to bring that size up to zero", and then, in
           the section's own use of this file's word, "If its self-alignment property in an axis is normal, then
           the resolved value of its weaker inset in that axis is the value necessary to match that edge of its
           inset-modified containing block to the corresponding edge of its margin box after layout." This line
           answers the weaker member's own absolutized length instead, which is right for every axis whose
           inset-modified containing block is NOT negative and is the whole population where it is.
           WHAT THE NEXT DIFF BUILDS: the inset-modified containing block's extent — §10.1's rectangle less the
           two resolved insets — as an entry beside `used_value_containing_block_width`, plus §3.5.2's weaker-
           inset selection, which that section defines and which is not this file's to guess ("In the case that
           only one inset is auto, that is the weaker inset … otherwise the weaker inset is the inset of the end
           edge (where end is interpreted relative to the writing mode of the containing block)"). Then this
           arm asks the weaker member for that post-layout edge match rather than for its own length.
           HOW ITS ABSENCE WOULD SHOW: a page reading BOTH opposing insets of an axis on a positioned box gets
           a pair that does not place the box — the two values and the element's own client rectangle on that
           axis do not reconcile against the containing block, where a browser's pair does. It is observed at
           the pair and never at one member, because a single inset is a plausible length either way.
           AND ONE POPULATION FOLLOWS THE ORACLE OVER §9's LETTER, WHICH IS A DECISION AND NOT AN OVERSIGHT.
           §9's third conjunct sends an over-constrained inset to the COMPUTED value, and css-position-3 §3.1's
           `Computed value:` line is "the keyword auto or a computed <length-percentage> value" — a PERCENTAGE
           SURVIVES it, which the static and display:none arms of this same entry rely on. So for a RELATIVELY
           positioned box with both members of an axis declared — §3.3's own over-constrained case, "If neither
           is auto" — §9 read literally answers `75%` for the end side where this line answers 75% OF THE
           CONTAINING BLOCK. The WPT oracle pins the resolved form: cssom/support/getComputedStyle-insets.js's
           "Percentages are absolutized into pixels" expects px for all four members of a relative box, and
           getComputedStyle-insets-static.html expects the percentage preserved for a STATIC one — the same
           helper, the two arms apart. A reader repairing this toward §9's letter would turn 72 passing subtests
           of getComputedStyle-insets-relative.html red, which is why the choice is recorded here rather than
           left to be re-derived. §3.5.2 above does NOT cover this case: its over-constraint is a NEGATIVE
           inset-modified containing block, and §3.3's is simply both members being non-auto. */
        /* A RELATIVELY POSITIONED BOX'S PERCENTAGE OVER AN INDEFINITE HEIGHT IS READ TWO WAYS ON PURPOSE. Layout
           treats it as `auto` (WPT css/css-position/position-relative-015.html, `used_value_inset_behaves_as_auto`),
           while the value a page reads here is the percentage of the containing block's laid-out height, which
           is what Chrome 155 and Firefox 158 both report (`top: 50%` under a 110px auto-height parent reads
           `55px`, `bottom` reads `-55px`, and the box stays where flow put it). WPT's cssom
           getComputedStyle-insets-relative.html uses a definite container and states neither. */
        if (pos == CSS_KEYWORD_RELATIVE)
            return css_resolved_px(ctx, over, css_unscaled_px(el, used_value_inset_resolved_px(el, len, PHYS[side].vertical)));
        return css_resolved_px(ctx, over, css_unscaled_px(el, used_value_inset_length_px(el, len, PHYS[side].vertical)));
    }
    /* §3.1's `auto` — "Represents an unconstrained inset; the exact meaning depends on the positioning
       scheme", which is the dispatch below and is why it is a dispatch rather than a value. */
    if (!css_length_is_keyword(len, CSS_KEYWORD_AUTO))
        return css_resolved_computed(ctx, over, el, name);

    pos = css_computed_keyword(el, "position");
    /* css-position-3 §3.3 "Relative Positioning"' three rules, which core/layout/used_value.h answers as a
       PAIR because §3.3 states them over both members at once ("opposing used values in a given axis must be
       negations of each other"). The entry answers the LEADING member and §3.3's own sentence makes the
       trailing one its negation — "If only one is auto, its used value becomes the negation of the other" —
       so the negation here is that sentence and not this file's convention.
       THE ENTRY'S OVER-CONSTRAINED ARM IS UNREACHABLE FROM HERE, which is what makes asking it safe: it reads
       CSS 2.2 §9.4.3's `direction` rather than §3.3's writing-mode-relative end side, and those differ in a
       vertical writing mode — but that arm is "If neither is auto" and this call is made only when THIS
       member is. */
    if (pos == CSS_KEYWORD_RELATIVE) {
        CssPx lead = used_value_rel_offset_resolved_px(el, PHYS[side].vertical);

        return css_resolved_px(ctx, over, css_unscaled_px(el, PHYS[side].trailing ? css_px_sub(css_px(0.0), lead) : lead));
    }
    /* CSS 2.1 §10.3.7's and §10.6.4's constraint equation, which css-position-3 §5 "Old Absolute Positioning
       Layout Model" is this engine's model of and which solves for whichever of the five terms is `auto`. */
    if (pos == CSS_KEYWORD_ABSOLUTE || pos == CSS_KEYWORD_FIXED) {
        return css_resolved_px(ctx, over, css_unscaled_px(el, PHYS[side].trailing
                                        ? used_value_abs_offset_trailing_px(el, PHYS[side].vertical)
                                        : used_value_abs_offset_px(el, PHYS[side].vertical)));
    }
    /* A STICKY box's `auto` inset, and any `position` §9.3.1 does not name. §3.1 calls `auto` "an
       unconstrained inset", and for a sticky box that is what it stays: the side is simply not one the box is
       stuck to, so there is no number to report and the resolved value is the keyword §9's "otherwise" arm
       hands back. That is a POSITIVE statement about the box rather than a missing value, which is why it is
       not a crash. */
    return css_resolved_computed(ctx, over, el, name);
}

/* `text` (consumed) as the page reads it, a function of the `n` lengths at `lens`: `op` is the text's form. */
static JSValue css_resolved_text_over(JSContext *ctx, CvShorthandLengths *over, const CssPx *lens, size_t n, const char *op, char *text)
{
    JSValue v = JS_NewString(ctx, text);

    free(text);
    return cv_crossing(ctx, over, lens, n, op, v);
}

/* css-transforms-1 §4's used transform-origin, or css-transforms-2 §9's used perspective-origin (`name`), as
   CSSOM §6.7.2 writes it: the two offsets in pixels, then the Z offset unless it is a zero no environment fact
   reaches. */
static JSValue css_resolved_origin(JSContext *ctx, CvShorthandLengths *over, lxb_dom_element_t *el, const char *name)
{
    CssPx o[3];
    char *t[3], *text;
    size_t n = sizeof "  ";
    bool z;
    int i;

    if (strcmp(name, "transform-origin") == 0) css_transform_origin_used(el, o);
    else css_perspective_origin_used(el, o);
    z = o[2].env != CSS_ENV_NONE || o[2].px != 0.0;
    for (i = 0; i < 3; i++) {
        o[i] = css_unscaled_px(el, o[i]);
        t[i] = css_length_serialize_px(o[i].px);
        n += strlen(t[i]);
    }
    text = lexbor_malloc(n);
    CHECK(text != NULL, "cssom: OOM serializing a used origin");
    snprintf(text, n, "%s %s%s%s", t[0], t[1], z ? " " : "", z ? t[2] : "");
    for (i = 0; i < 3; i++) free(t[i]);
    return css_resolved_text_over(ctx, over, o, z ? 3 : 2, z ? "serialize <number>px <number>px <number>px"
                                                       : "serialize <number>px <number>px", text);
}

/* A track listing: `used` for css-grid-1 §7.2.6's (core/layout/grid_track_listing.h), else the computed value. */
static JSValue css_resolved_track_listing(JSContext *ctx, CvShorthandLengths *over, lxb_dom_element_t *el, const char *name, bool used)
{
    CssGridTrackListing l;
    CssComputedFont slot;
    CssFontMetrics font;
    char *text;
    JSValue out;

    if (used) {
        grid_track_listing(el, strcmp(name, "grid-template-rows") == 0, &l);
    } else {
        char *specified = css_cv_specified(el, name);

        DCHECKF(specified != NULL, "`%s` has no specified value; its initial value is `none` or `auto`", name);
        css_computed_style_set_unscaled(el, true);
        font = css_computed_font_metrics(&slot, el, name);
        css_computed_style_set_unscaled(el, false);
        css_grid_track_list_computed(css_cv_realm(el), &font, specified, &l);
        free(specified);
    }
    text = l.text;
    l.text = NULL;
    out = css_resolved_text_over(ctx, over, l.sizes, l.n, l.form, text);
    css_grid_track_listing_free(&l);
    return out;
}

static JSValue css_resolved_value_held(JSContext *ctx, lxb_dom_element_t *el, const char *name)
{
    const char *const *lh;
    unsigned nlh;

    DCHECK(ctx != NULL, "a resolved value was asked for with no realm to answer it in — the string is created "
                        "there, and a used value derived from the viewport mints its domain in the element's "
                        "document's realm, which is a different one and is read from the element itself");
    DCHECK(el != NULL && name != NULL, "a resolved value was asked for with no element or no property name");
    lh = css_shorthand_longhands(name, &nlh);
    if (lh) return css_resolved_shorthand(ctx, el, name, lh, nlh);
    return css_resolved_longhand_held(ctx, NULL, el, name);
}

/* css-sizing-3 §3.2 "Sizing Values"' `auto` on a minimum size: "For backwards-compatibility, the resolved value
   of this keyword is zero for boxes of all [CSS2] display types ... It also resolves to zero when no box is
   generated." Chrome 155.0.8059.84 keeps `auto` exactly on a flex or grid item and reads zero everywhere else,
   an `aspect-ratio` box included (ComputedStyleUtils::MinWidthOrMinHeightAuto; lane scratchpad
   css31-chrome/minauto-chrome155.txt), so the item test is the box parent's display. */
static bool resolved_min_size_keeps_auto(lxb_dom_element_t *el)
{
    CssDisplay pd;

    if (!resolved_display_generates_a_box(el)) return false;
    return cv_box_parent_display_held(lxb_dom_interface_node(el), &pd) && display_is_flex_or_grid_container(pd);
}

/* css-logical-1 §4 "Flow-Relative Box Model Properties": "[CSSOM] APIs that return computed values (such as
   getComputedStyle()) must return the same value for each individual property in such a pair", so a
   flow-relative longhand resolves as its physical partner, paired by `el`'s own computed writing mode. A
   static name. */
static const char *css_resolved_physical(lxb_dom_element_t *el, const char *name)
{
    const char *partner;
    bool physical;

    if (css_logical_group_of(name, &physical) == CSS_LOGICAL_GROUP_NONE || physical) return name;
    partner = css_logical_partner_of(el, name);
    DCHECKF(partner != NULL, "`%s` is in a css-logical-1 §4 group and the pairing answered no partner", name);
    return partner != NULL ? partner : name;
}

/* A margin that is not `auto` resolves to itself, its percentage of the containing block's width: Chrome 159.0.8154.112 answers
   the declared `margin-right: 0px` of a 40px box in a 300px one, where CSS 2.1 §10.3.3 "Block-level, non-replaced elements in
   normal flow" makes the used value of an over-constrained box's end margin 260px. False for `auto`. */
static bool css_resolved_margin(lxb_dom_element_t *el, const char *name, CssPx *out)
{
    const CssLength m = css_computed_length(el, name);

    if (m.kind == CSS_LENGTH_KEYWORD) return false;
    *out = m.kind == CSS_LENGTH_ABSOLUTE ? m.px : css_length_resolve_pct(m, used_value_containing_block_width(el));
    return true;
}

/* §9's resolved value of a longhand, inside the caller's hold. */
/* `el`'s used `width` or `height` as the resolved value has it: css-sizing-3 §3.3's border box, or the content box, which holds
   no scroll bar. */
static CssPx css_resolved_less_bars(lxb_dom_element_t *el, CssPx used, bool vertical)
{
    CssPx bars = scroll_bars_px(el, vertical);

    if (bars.px == 0.0 || css_computed_keyword_is(el, "box-sizing", CSS_KEYWORD_BORDER_BOX)) return used;
    return css_px_max(css_px_sub(used, bars), css_px(0.0));
}

static JSValue css_resolved_longhand_held(JSContext *ctx, CvShorthandLengths *over, lxb_dom_element_t *el, const char *name)
{
    JSValue out;
    CssPx margin;

    name = css_resolved_physical(el, name);
    switch (css_resolved_kind(name)) {
    case CSS_RESOLVED_COMPUTED:
        if ((strcmp(name, "min-width") == 0 || strcmp(name, "min-height") == 0) &&
            css_computed_length_is(el, name, CSS_KEYWORD_AUTO) && !resolved_min_size_keeps_auto(el))
            return css_resolved_px(ctx, over, css_px(0.0));
        break;
    case CSS_RESOLVED_USED_IF_RENDERED:
        /* "If the property applies to the element and the resolved value of the display property is not none
           or contents, then the resolved value is the used value. Otherwise the resolved value is the computed
           value." BOTH conjuncts are real branches and both are taken. The first is the property's own
           `Applies to:` line (core/css/css_property_applies.h) and it is what answers `width` on a
           non-replaced inline element — `auto`, in every user agent, and not a used value that does not exist.
           The second is `display: none`. Past them, the used value is CSS 2.1 §10's, and
           core/layout/used_value.h computes it — §10.1's containing block and §10.3.3's equation included —
           crashing by section for the arms that need an intrinsic size. */
        if (!css_property_applies(el, name) || !resolved_display_generates_a_box(el)) break;
        if (strcmp(name, "transform-origin") == 0 || strcmp(name, "perspective-origin") == 0)
            return css_resolved_origin(ctx, over, el, name);
        if (strcmp(name, "height") == 0)
            return css_resolved_px(ctx, over,
                                   css_unscaled_px(el, css_px_add(css_resolved_less_bars(el, used_value_px(el, name), true),
                                                                  block_flow_table_captions_height(el))));
        if (strncmp(name, "margin-", 7) == 0 && css_resolved_margin(el, name, &margin))
            return css_resolved_px(ctx, over, css_unscaled_px(el, margin));
        if (strcmp(name, "width") == 0)
            return css_resolved_px(ctx, over, css_unscaled_px(el, css_resolved_less_bars(el, used_value_px(el, name), false)));
        return css_resolved_px(ctx, over, css_unscaled_px(el, used_value_px(el, name)));
    case CSS_RESOLVED_TRACK_LISTING:
        return css_resolved_track_listing(ctx, over, el, name,
                                          strncmp(name, "grid-auto-", 10) != 0 && resolved_is_grid_container_box(el));
    case CSS_RESOLVED_USED_IF_POSITIONED:
        /* "If the property applies to a positioned element and the resolved value of the display property is
           not none or contents, and the property is not over-constrained, then the resolved value is the used
           value. Otherwise the resolved value is the computed value." The first conjunct IS "positioned" —
           css-position-3 §3.1's `Applies to:` line for the insets is "positioned elements" — so it is asked
           through the same entry as every other applies-to line rather than re-derived here from `position`,
           which is what this branch used to do. A STATICALLY positioned element is the common case and is
           answered. The THIRD conjunct is discharged inside the entry below rather than tested here; see its
           banner for why that is a derivation and not a shortcut. */
        if (!css_property_applies(el, name) || !resolved_display_generates_a_box(el)) break;
        return css_resolved_inset(ctx, over, el, name);
    case CSS_RESOLVED_USED: {
        /* "The resolved value is the used value" — unconditionally, with no `Applies to:` conjunct and no
           `display` escape, which is why this arm asks neither. The DERIVATION is `css_used_color` above and
           what is left here is §16.2's LEGACY comma form, which is what `rgb(255, 0, 0)` is and what a page
           comparing against getComputedStyle reads. The two are separate entries and not two copies: an
           engine-internal caller needs the components and a page needs the string, and there is one road from
           the cascade to the colour that both of them take. */
        CssColor color;
        char text[CSS_COLOR_FUNCTION_MAX];

        const bool filter = strcmp(name, "filter") == 0 || strcmp(name, "backdrop-filter") == 0;
        const bool scrollbar = strcmp(name, "scrollbar-color") == 0;

        if (filter || scrollbar || strcmp(name, "box-shadow") == 0 || strcmp(name, "text-shadow") == 0) {
            /* The computed lengths are absolute already, so what the used value adds is each `currentcolor`
               resolved against the used `color`. */
            char *v = css_computed_serialize(el, css_property_id_of(name)), *text;

            DCHECKF(v != NULL, "the computed `%s` came back as no value; its initial-value row is `none`", name);
            if (v == NULL || !cv_used_color_derive(el, "color", &color)) {
                free(v);
                break;
            }
            text = filter ? css_filter_resolved(v, &color) : scrollbar ? css_scrollbar_color_resolved(v, &color)
                                                                       : css_shadow_resolved(v, &color);
            free(v);
            {
                JSValue r = JS_NewString(ctx, text);

                free(text);
                return r;
            }
        }
        /* A FALSE ANSWER LEAVES THE SWITCH, which is what each of the arms that moved into `css_used_color`
           already did: its two DFAILs name the absence in dev, and in release the `break` below is the same
           `break` this case had. */
        /* CSS Color 4 §16: §16.2's legacy form for a legacy sRGB value, each other value's own form. */
        if (!css_used_color_in_space(el, name, &color)) break;
        css_color_serialize_computed(&color, text);
        return JS_NewString(ctx, text);
    }
    case CSS_RESOLVED_LINE_HEIGHT: {
        /* "The resolved value is normal if the computed value is normal, or the used value otherwise." The
           computed value is asked for through §7's defaulting because `line-height` is an INHERITED property:
           a child of a `line-height: 2` parent that declares none has a computed value of 2, not `normal`. */
        CssLineHeight v = css_computed_line_height(el);

        if (v.kind == CSS_LINE_HEIGHT_NORMAL) return JS_NewString(ctx, "normal");
        /* §5.1 resolves a percentage AT COMPUTED-VALUE TIME, so a length arriving here is already the used
           value and nothing remains to be done to it. It is minted rather than serialized plainly because a
           `line-height: 2em` is a function of the reader's own default font size exactly as a `margin: 2em`
           is, and a page reads both through this one member. */
        if (v.kind == CSS_LINE_HEIGHT_LENGTH) return css_resolved_px(ctx, over, css_unscaled_px(el, v.px));
        /* §5.1's `<number>`: "the preferred line height is this number multiplied by the element's used
           font-size". WHICH font size that is takes a second module to settle, and it settles it outright:
           css-fonts-4 §2.6 "Relative sizing: the font-size-adjust property" is the only rule under which a
           used font size differs from its computed one, and it excludes this case by name — "since numeric
           values of line-height refer to the COMPUTED size of font-size, font-size-adjust does not affect the
           used value of line-height". So the multiplicand is the computed value, normatively, and this engine
           assumes nothing about a property it does not model. */
        DCHECK(v.kind == CSS_LINE_HEIGHT_NUMBER,
               "a computed `line-height` is none of the three shapes css-inline-3 §5.1's `Computed value:` "
               "line admits — the entry that derives it answers exactly those, so this is that enumeration "
               "and this switch having come apart");
        return css_resolved_px(ctx, over, css_unscaled_px(el, css_px_scale(css_font_size_px(el), v.number)));
    }
    case CSS_RESOLVED_TRANSFORM: {
        /* css-transforms-1 §3.2 "Resolved value of transform": "When the computed value is a <transform-list>,
           the resolved value is one <matrix()> function computed by the following algorithm: … Serialize
           transform to a <matrix()> function. For other computed values, the resolved value is the computed
           value." core/css/css_transform_matrix.h computes the product and css-transforms-2 §2.1's matrix() or
           matrix3d() serialization. */
        CssTransformMatrix3d m;
        char *text;

        if (!css_transform_matrix_resolved(el, &m)) break;
        for (int k = 0; k < 3; k++) {
            m.m[k][3] = css_unscaled_px(el, m.m[k][3]);
            m.m[3][k] = css_px_scale(m.m[3][k], css_effective_zoom(el));
        }
        text = css_transform_matrix3d_serialize(&m);
        return css_resolved_text_over(ctx, over, &m.m[0][0], 16, strncmp(text, "matrix3d(", 9) == 0 ? "serialize a <matrix3d()>"
                                                                                              : "serialize a <matrix()>", text);
    }
    case CSS_RESOLVED_PAINT: {
        /* The computed <paint> (SVG 2 §13.2) with its colour, or a URL's fallback colour, at its used value:
           currentcolor is the used `color` (css-color-4 §6.4), serialized by §16. Chrome 155 answers
           `rgb(255, 0, 0)` for `fill: red` and `url("#g") rgb(18, 52, 86)` for `url(#g) currentcolor` under
           `color: #123456` (paint5-chrome/paint.html in the lane scratchpad). */
        char *v = css_computed_value(el, name), *text;
        char col[CSS_COLOR_FUNCTION_MAX];
        CssPaint paint;
        CssColor current, used;
        JsonBuf b = { 0 };
        bool ok;

        DCHECKF(v != NULL, "the computed `%s` came back as no value; its registry row has an initial value", name);
        ok = css_paint_split(v, &paint);
        DCHECKF(ok, "the computed `%s: %s` is outside SVG 2 §13.2's <paint> as lexbor's row serializes it", name, v);
        if (!ok || paint.color_len == 0) {
            out = JS_NewString(ctx, v);
            free(v);
            return out;
        }
        ok = css_used_color_in_space(el, "color", &current) &&
             css_color_parse_in(paint.color, paint.color_len, &current, css_element_color_scheme(el), &used);
        DCHECKF(ok, "the computed `%s: %s` holds a colour that does not resolve against the used `color`", name, v);
        if (!ok) {
            free(v);
            break;
        }
        css_color_serialize_computed(&used, col);
        json_buf_raw_n(&b, v, (size_t)(paint.color - v));
        json_buf_raw(&b, col);
        free(v);
        text = json_buf_take(&b);
        out = JS_NewString(ctx, text);
        free(text);
        return out;
    }
    case CSS_RESOLVED_BORDER_SPACING: {
        /* §9 makes this property's resolved value its computed value, CSS 2.1 §17.6.1 "The separated borders model"'s
           "two absolute lengths", the horizontal first, and one where the two are the same (Chrome 159.0.8154.112).
           The computed value is asked for as one rather than re-derived from the cascade here, for
           the same reason the transform arm above does: §17.6.1's derivation absolutizes, and a resolved value
           built from the SPECIFIED value would report a `1em` spacing as `1em`. */
        CssBorderSpacing bs = css_computed_border_spacing(el);
        const CssPx both[2] = { css_unscaled_px(el, bs.horizontal), css_unscaled_px(el, bs.vertical) };

        return css_resolved_text_over(ctx, over, both, 2, "serialize a pair of <number>px, once where the two are equal",
                                      cv_pair_text(both[0], both[1], true));
    }
    }
    /* §9's "any other property", and the value every escape above breaks to: the COMPUTED value. */
    return css_resolved_computed(ctx, over, el, name);
}

/* The layout §9's used-value arms read for `name` on `el`, asked under the caller's resting drive: a box-model
   length's operands for the used-if-rendered properties, and for the insets both axes' operands and, for an
   absolutely positioned box, its placement (which its static position is part of). It walks the same
   applies-to and box conjuncts the arms test, so a property answered by its computed value asks nothing. */
static bool css_resolved_longhand_ask(lxb_dom_element_t *el, const char *name)
{
    CssPx px;
    FlowPoint o;
    CssPx bars;

    name = css_resolved_physical(el, name);
    switch (css_resolved_kind(name)) {
    case CSS_RESOLVED_USED_IF_RENDERED:
        if (!resolved_display_generates_a_box_ask(el)) return false;
        if (!css_property_applies(el, name) || !resolved_display_generates_a_box(el)) return true;
        if (strcmp(name, "transform-origin") == 0) return css_transform_origin_used_ask(el);
        if (strcmp(name, "perspective-origin") == 0) return css_perspective_origin_used_ask(el);
        if ((strcmp(name, "width") == 0 || strcmp(name, "height") == 0) && !scroll_bars_room_ask(el, strcmp(name, "height") == 0, &bars))
            return false;
        return used_value_px_ask(el, name, &px) &&
               (strcmp(name, "height") != 0 || block_flow_table_captions_height_ask(el, &px));
    case CSS_RESOLVED_USED_IF_POSITIONED:
        if (!resolved_display_generates_a_box_ask(el)) return false;
        if (!css_property_applies(el, name) || !resolved_display_generates_a_box(el)) return true;
        if (!used_value_insets_ask(el, false, true) || !used_value_insets_ask(el, true, true)) return false;
        /* css-position-3 §3.3's offset reads the containing block alone; the other two solve over the box's own lengths. */
        if (css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
            css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED))
            return used_value_offset_operands_ask(el, false) && used_value_offset_operands_ask(el, true) &&
                   flow_border_box_origin_ask(el, &o);
        return true;
    case CSS_RESOLVED_TRANSFORM:
        return css_transform_matrix_resolved_ask(el);
    case CSS_RESOLVED_TRACK_LISTING:
        if (!resolved_display_generates_a_box_ask(el)) return false;
        return strncmp(name, "grid-auto-", 10) == 0 || !resolved_is_grid_container_box(el) ||
               grid_track_listing_ask(el, strcmp(name, "grid-template-rows") == 0);
    case CSS_RESOLVED_COMPUTED:
    case CSS_RESOLVED_USED:
    case CSS_RESOLVED_LINE_HEIGHT:
    case CSS_RESOLVED_BORDER_SPACING:
    case CSS_RESOLVED_PAINT:
        return true;
    }
    DFAIL("§9's resolved value was asked over a kind css_resolved_kind does not answer");
    return true;
}

bool css_resolved_ask(lxb_dom_element_t *el, const char *name)
{
    const char *const *lh;
    unsigned nlh, i;

    DCHECK(el != NULL && name != NULL, "a resolved value's layout was asked for with no element or no name");
    DCHECK(css_cascade_record_is_held(), "a resolved value's layout was asked outside a held cascade record");
    /* Any computed length of `el` can be CSS Conditional 5 §7's, which reads its query containers' layout. */
    if (!container_selector_extents_ask(el)) return false;
    lh = css_shorthand_longhands(name, &nlh);
    if (lh == NULL) return css_resolved_longhand_ask(el, name);
    for (i = 0; i < nlh; i++)
        if (!css_resolved_longhand_ask(el, lh[i])) return false;
    return true;
}

/* One resolved value is one hold: its computed, cascaded and used values share the entered job's record, so a
   getComputedStyle read resolves its element's cascade once. */
JSValue css_resolved_value(JSContext *ctx, lxb_dom_element_t *el, const char *name)
{
    JSValue out;

    css_computed_style_require_record();
    out = css_resolved_value_held(ctx, el, name);
    return out;
}
