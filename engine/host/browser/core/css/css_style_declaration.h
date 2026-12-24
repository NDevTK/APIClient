/* CSSOM §6.6 — the CSS DECLARATION BLOCK, its two interfaces (§6.6.1's CSSStyleDeclaration and the
   CSSStyleProperties that carries the per-property attributes), and the cascade every block's computed view
   reads through. A block is made by one of three creators and they differ only in §6.6's associated properties:
   §7.1's `element.style`, §7.2's `getComputedStyle` and §6.4.3's `rule.style`. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_STYLE_DECLARATION_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_STYLE_DECLARATION_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>
#include "core/css/css_property_consumer.h"
#include "core/css/css_defaulting.h"
#include "core/css/rule_set.h"
#include "core/dom/element_table.h"
#include "quickjs.h"

void cssom_init(JSContext *ctx);
/* CSS Cascade §6's CASCADED VALUE for `name` on `el`, as text. Every origin this engine has contributes its
   declarations into ONE list — this flow's author style rules, the element's own style attribute, css-cascade-5
   §6.5's author presentational hint origin (core/css/css_presentational_hints.h) and the UA sheet — and
   core/css/css_cascade.h sorts that list by §6.1's criteria, §6.4.3's layer order included. OWNED: the caller
   frees.
   NULL WHEN NO DECLARATION WON, which is the common case and a real answer rather than a missing one: §7.1 and
   §7.2 are both written for it ("unless the cascade results in a value"), and telling it apart from a declared
   initial value is what lets an INHERITED property ask the parent instead. §7's DEFAULTING is the step that
   acts on it (core/css/css_defaulting.h), and the property's `Computed value:` line is applied after that
   (core/css/css_computed_value.h) — three steps, in that order, and this is the first.
   §7.3's THREE CASCADE-DEPENDENT KEYWORDS NEVER COME OUT OF HERE, because they are discharged INSIDE the sort:
   `revert`, `revert-layer` and `revert-rule` are defined by the origin, layer and rule the declaration sat in,
   and none of those survives into a cascaded value. The one exception is the one §7.3.4 states — a `revert` in
   the user-agent origin "is equivalent to unset" — which is answered as that keyword for §7 to resolve. */
char *cssom_cascaded_value(lxb_dom_element_t *el, const char *name);
/* The same, borrowed from the element's cascaded style until its record lets it go. */
const char *cssom_cascaded_borrowed(lxb_dom_element_t *el, const char *name);
/* The same once the values that won with substitution functions in them became these roll-back keywords, in the order they
   won (css_cascaded_style_rolled_back). Owned. */
char *cssom_cascaded_rolled_back(lxb_dom_element_t *el, const char *name, const CssRollback *replaced, unsigned n);
/* The properties of `el` with a cascaded value, one a call, as css_cascaded_style_next enumerates them. */
bool cssom_cascaded_next(lxb_dom_element_t *el, uint32_t *at, const char **name);
/* What a change an author's selectors read can reach: no style, styles whose properties reach ink, a plane or layout
   (core/css/css_property_consumer.h), or any style of the document. In that order. */
typedef enum { CSSOM_CHANGE_NONE = 0, CSSOM_CHANGE_INK, CSSOM_CHANGE_PLANE, CSSOM_CHANGE_LAYOUT, CSSOM_CHANGE_ANY } CssomChangeEffect;
/* The reach of a change that names the elements it reaches: any but the last. */
static inline CssPropertyReach cssom_change_reach(CssomChangeEffect effect)
{
    DCHECK(effect < CSSOM_CHANGE_ANY, "the reach of a change was asked that may move any style");
    return effect == CSSOM_CHANGE_LAYOUT ? CSS_REACH_LAYOUT : effect == CSSOM_CHANGE_PLANE ? CSS_REACH_PLANE : CSS_REACH_INK;
}
/* What `state` changing on each of the `n` elements `el` reaches through the author rules of every root the entered layout
   job's styles were resolved under (core/css/rule_set.h's features), and, short of any, which elements: `reached` takes each
   whose own rules may be others after it. It charges nothing. */
CssomChangeEffect cssom_state_change_effect(RuleFeatureState state, lxb_dom_element_t *const *el, size_t n, ElementTable *reached);
/* The same of a write of an attribute of `el`, asked before it is made: the rules that name it or a class it holds at one of the
   times, and of a `style` its own declarations. */
CssomChangeEffect cssom_attribute_change_effect(lxb_dom_element_t *el, const RuleAttributeChange *change, ElementTable *reached);
/* The same of `node` coming to or going from the children of `parent`, or being a Text child given other data: the rules that ask
   whether `parent` is empty, and those whose `:has()` names something in `node` or how children stand. */
CssomChangeEffect cssom_child_change_effect(lxb_dom_element_t *parent, lxb_dom_node_t *node, ElementTable *reached);

/* The location of the style sheet the declaration that value came from is in, or NULL for an embedded sheet, a style
   attribute and another origin. BORROWED for the current job. */
const char *cssom_cascaded_sheet(lxb_dom_element_t *el, const char *name);
/* What a relative URL in that value resolves against, css-values-4 §4.5.4 "URL Processing Model"'s style resource base URL:
   that location, else `el`'s document's base URL. BORROWED for the current job. */
const char *cssom_cascaded_base(lxb_dom_element_t *el, const char *name);

/* Whether the cascaded value of any of the `n` longhands `names` came from the author origin: Blink's
   HasAuthorBackground and HasAuthorBorder, over the longhands the caller means by them. `el`'s style has been asked. */
bool cssom_author_declares(lxb_dom_element_t *el, const char *const *names, size_t n);

/* Whether the longhand `name`'s whole `Value:` line is `<color>`, over the longhands lexbor's registry types. */
bool css_property_value_is_color(const char *name);

/* Whether `el`'s style can be read now: true when the entered job's cascade record holds its and its ancestors'
   author matches (core/css/css_match_result.h) and every query container a read of it can meet was asked
   (core/css/container_selector.h); false ("not yet") when a build spent the drive's allowance and parked, to
   continue at the next ask, or a container's extent was deferred. The root's sheet set is emitted the same way
   first. With no resting drive innermost and no body running it answers true and the read builds the match in
   place. */
bool cssom_style_ask(lxb_dom_element_t *el);
/* The same of every element whose style the entered job made and a restyle let go: a resting drive begins with it
   (core/layout/layout_job.h). */
bool cssom_restyled_ask(void);
/* Whether an author match result is being built, which no other may be inside. */
bool cssom_match_is_building(void);

/* Inside a layout body's run, asks `el`'s style and ends the run at a "not yet" (core/layout/layout_job.h's miss), so
   what follows derives from it, and from its ancestors, reading nothing unanswered; elsewhere it does nothing. Called
   where the outermost read of an element's style enters the cascade, before anything of it is built. */
void cssom_style_settle(lxb_dom_element_t *el);

/* cssom_style_ask without its query container walk, for that walk itself (core/css/container_selector.h), which
   asks each ancestor from the root down so that an ancestor's own query containers, the ancestors above it, are
   asked before it is. With no resting drive innermost it answers true, as cssom_style_ask does. */
bool cssom_match_ask(lxb_dom_element_t *el);

/* The author origin's sheet set for `root` (core/css/css_author_sheets.h), borrowed from the layout job's
   cascade record, which holds it; built whole at its first ask. */
struct CssAuthorSheets;
struct CssAuthorSheets *cssom_author_sheets(lxb_dom_node_t *root);

/* CSS Cascade §7.1's INITIAL VALUE of `name` — the property's own `Initial:` line, out of lexbor's registry and
   out of this component's table of the eight border longhands the registry does not carry. OWNED; NULL for a
   property with no initial value anywhere (a custom property nobody set), which §6.6.1 answers as the empty
   string. Exported for §7's defaulting step, which is the only thing that reaches for it. */
char *cssom_initial_value(const char *name);

/* CSSOM §2 Terminology's SUPPORTED CSS PROPERTY SET, asked by NAME and answered with the registry's own
 * spelling of that property, or NULL. The match is ASCII case-insensitive and NOTHING ELSE is normalised — no
 * trimming, no escape processing — because the one other caller of this set is CSS Conditional Rules 3 §7.5's
 * `CSS.supports(property, value)`, whose own Note makes `" width"` false for exactly that reason.
 * IT IS EXPORTED SO THERE IS ONE ANSWER AND NOT TWO. §6.6.1's per-property IDL attributes are built by walking
 * lexbor's registry and asking this same set per row; a second entry deciding it for §7.5 could disagree, and
 * a disagreement would read as a page bug — an `el.style.width` that exists beside a
 * `CSS.supports("width","5px")` that is false. A CUSTOM property is NOT in this set (§2 excludes it by name),
 * so NULL is the right answer for `--foo` and the caller's own clause is what answers for one.
 * NOT OWNED: the returned name points into lexbor's static registry. */
const char *cssom_supported_css_property_named(const char *name);

/* CSSOM §6.7.1 Parsing CSS Values over ONE declaration `name: value`, answered by THE PARSER — the same call
 * §6.6.1's `setProperty` makes, so what this engine accepts is one fact rather than one per asker. Returns the
 * canonical serialization of the value, OWNED; NULL when the text is not exactly one declaration of that
 * property, which §6.7.1's own Note extends to a value carrying `!important`.
 * `name` IS COMPARED CASE-SENSITIVELY against what came back, so a caller holding a page's spelling resolves
 * it through cssom_supported_css_property_named first. Exported for CSS Conditional Rules 3 §7.5's
 * `CSS.supports(property, value)`, whose closing clause — "and value successfully parses according to that
 * property's grammar" — is this question and whose second Note is §6.7.1's Note said again. */
char *cssom_parse_a_css_value(const char *name, const char *value);
/* The same with its numbers whole, as the cascade holds them (LXB_CSS_NUMBER_FORM_EXACT). */
char *cssom_parse_a_css_value_exact(const char *name, const char *value);

/* A declaration block's declarations, collapsed and in order, with their numbers exact: parallel arrays of `n`,
   a value NULL for a declaration with none. The strings are owned. */
typedef struct {
    char   **name;
    char   **value;
    bool    *important;
    uint32_t n;
} CssomExactDeclarations;

/* The declarations of `style` (a CSSOM §6.6 block, as a rule's `style` holds it) as its value store holds them,
   into `*out`, while its backing still holds the bytes `text` that store was filed beside; false otherwise, and the
   caller parses `text`. */
bool cssom_block_exact_declarations(JSContext *ctx, JSValueConst style, const char *text, size_t len,
                                    CssomExactDeclarations *out);
void cssom_exact_declarations_free(CssomExactDeclarations *d);

/* §6.6.1's two prototypes, CSS Fonts 5 §9.1's third and CSSOM §6.4.7's fourth, for ONE realm — declared into
   core/realm.h's list, run once per realm. */
void cssom_install_proto(JSContext *ctx);
void cssom_free(JSRuntime *rt);
/* `CSSStyleDeclaration`, `CSSStyleProperties`, `CSSFontFaceDescriptors` and `CSSPageDescriptors` as globals,
   and `getComputedStyle` on the one the Window IDL puts it on. */
void cssom_install(JSContext *ctx, JSValueConst global);
/* §7.1's ElementCSSInlineStyle `[SameObject, PutForwards=cssText] readonly attribute CSSStyleProperties style`
   — installed by the html layer, because the attribute is HTMLElement's and the object is this component's. */
void cssom_install_style_attribute(JSContext *ctx, JSValueConst proto);
/* Whether `el` implements ElementCSSInlineStyle: an HTMLElement, an SVGElement or a MathMLElement. */
bool cssom_has_inline_style(const lxb_dom_element_t *el);
/* Declares `name`, a longhand's registry spelling, as `value` in the style attribute of element `el`, as setProperty() does:
   what a user agent's own act writes there (a person's resizing). */
void cssom_set_inline_property(JSContext *ctx, JSValueConst el, const char *name, const char *value);

/* WHICH RULE'S DECLARATION BLOCK THIS IS — the one thing that decides which declarations it may HOLD, and
 * therefore an argument of the serialization below rather than a question any reader asks for itself.
 *
 * THREE SPECIFICATIONS RESTRICT A BLOCK BY THE RULE IT BELONGS TO, and each states it as a closed sentence.
 * CSS Paged Media §4.3: "The @page rule can only contain page properties and margin at-rules. The margin
 * at-rules can only contain page-margin properties" (core/css/css_page.h owns the two lists). CSS Animations
 * §3: "The <declaration-list> inside of <keyframe-block> accepts any CSS property except those defined in this
 * specification, but does accept the animation-timing-function property", plus "properties qualified with
 * !important are invalid and ignored" (core/css/css_keyframes.h owns both halves). UNRESTRICTED is every other
 * block this engine has — an inline style, a computed style and a style rule's — and it is ZERO so that a
 * caller with no rule to name states it by naming nothing.
 *
 * `@font-face` IS A FOURTH, AND IT IS HERE BECAUSE ITS BODY DECLARES DESCRIPTORS RATHER THAN PROPERTIES — SO
 * WHAT IT ADDS IS A GRAMMAR AND NOT (YET) A MEMBERSHIP. A descriptor and a property can share a NAME and not
 * share a VALUE DEFINITION: css-fonts-4 §2.1 "Font family: the font-family property" is
 * `[ <font-family-name> | <generic-font-family> ]#` and css-fonts-4 §4.2 "Font family: the font-family
 * descriptor" is `<font-family-name>`, one name with no list and no generic arm. Both reach this file's
 * declaration walk under the name `font-family`, so without a context saying which body this is, an
 * `@font-face` rule's descriptor is answered under the PROPERTY's wider grammar and a value a browser drops
 * serializes back out of that rule's `cssText`.
 *
 * ONE BIT, TWO QUESTIONS, AND THEY ARE ASKED THROUGH TWO PREDICATES. `which declarations may this block HOLD`
 * and `which grammar does a name take here` are not the same question, and a single predicate answering both
 * is the shape CLAUDE.md names as decided by the stricter one with the looser one's cost landing silently.
 * (The two runs above are BACKTICKED and not quoted, and the reason is a measurement rather than a style: the
 * citation auditor anchors a quotation on the NEAREST PRECEDING citation, so two rhetorical questions in
 * double quotes after a css-fonts-4 §4.2 citation were judged — correctly — as a quotation of that section
 * and reported as diverging at word one. A run that is a SPELLING BEING SHOWN goes outside the quotation
 * channel by construction, which is what a backtick does here.)
 * The membership half of `@font-face` is a NAMED RESIDUAL at `cssd_block_admits` and today admits everything
 * UNRESTRICTED admits; the grammar half is live.
 *
 * NAMING IT IS ALSO WHAT MAKES THE WRITE SIDE FOLLOW, which is the property that makes a context worth having
 * at all: `css_rule_set_block_text` re-serializes through whatever `rule_block_context` answers, so a
 * `setProperty`, a `style.cssText =` and a descriptor attribute all reach the same grammar the PARSE used
 * without any of them asking for it.
 *
 * IT IS A RULE TYPE AND NOT A PROPERTY FILTER, which is Blink's `StyleRule::RuleType` reaching
 * `CSSParserImpl::ConsumeDeclaration` and is the shape that keeps the three restrictions from becoming three
 * entry points that a fourth rule type could be added to only two of. */
typedef enum {
    CSSOM_BLOCK_UNRESTRICTED = 0,
    CSSOM_BLOCK_PAGE,        /* CSS Paged Media §4.3's page context — inside `@page` itself */
    CSSOM_BLOCK_MARGIN,      /* one of §5's margin at-rules */
    CSSOM_BLOCK_KEYFRAME,    /* CSS Animations §3's `<keyframe-block>` */
    CSSOM_BLOCK_FONT_FACE,   /* css-fonts-4 §4.1's `@font-face` body — a DESCRIPTOR list */
    /* css-fonts-4 §6.9.1 "Basic syntax"'s FEATURE VALUE BLOCK — the body of one of that section's seven
       `<font-feature-value-type>` at-rules, and the ONE context here whose declarations are neither properties
       nor descriptors. §6.9.1: "Each feature value block accepts a list of declarations, the font feature value
       declarations, where the declaration's name can be any css identifier, and the value must be a list of one
       or more non-negative <integer>s", and "The feature value blocks accept any declaration name; these names
       must be <font-feature-value-name>, per standard CSS syntax rules, and are case-sensitive (so foo: 1; and
       FOO: 2 define two different features)."
       SO IT SUPPRESSES EVERY PROPERTY MECHANISM AND NOT MERELY A GRAMMAR, which is what makes it a fourth kind
       of answer rather than a fifth row of the two questions above. Three of them would each corrupt a feature
       value block outright: the SHORTHAND EXPANSION would replace a feature named `margin` with four longhands
       named after properties and lose the value the page wrote (and `all: 1` would expand over every property
       in the registry); the registry's CASE-INSENSITIVE NAME LOOKUP would answer `COLOR: 1` as the name `color`,
       which §6.9.1's own sentence above forbids; and a name the registry TYPES would have its value re-spelled
       under that property's value definition, so `order: 3` is a `<font-feature-index>` list and not an
       `order`. What this context therefore says is that the name and the value are the PAGE'S OWN SPELLINGS —
       the source spans — and that nothing between the tokenizer and the block judges either.
       NOTHING ELSE IN THIS FILE READS THE VALUES. §6.9.1's own grammar over them (the count limits, and
       css-fonts-4 §6.9.2 "Multi-valued feature value definitions"' two-value maximum for
       `@character-variant`) belongs to the component that OWNS the rule — see
       core/css/css_font_feature_values.h — because the answer is a `CSSFontFeatureValuesMap` and not a
       declaration block. */
    CSSOM_BLOCK_FEATURE_VALUES,
    /* CSS View Transitions 2 §8.3.1's `@view-transition` body: its two descriptors and nothing else, each
       value through its own grammar (core/css/css_view_transition_descriptors.h), so an invalid declaration
       is dropped and an earlier valid one of the same name stands. */
    CSSOM_BLOCK_VIEW_TRANSITION,
    /* css-counter-styles-3 §3's `@counter-style` body: its ten descriptors and nothing else, each value through
       its own grammar (core/css/css_counter_style_descriptors.h), as CSSOM_BLOCK_VIEW_TRANSITION's are. */
    CSSOM_BLOCK_COUNTER_STYLE,
    /* CSS Anchor Positioning 1 §6.4's `@position-try` body: the accepted @position-try properties, each through
       its own property grammar, and never one carrying `!important`. */
    CSSOM_BLOCK_POSITION_TRY,
} CssomBlockContext;

/* cssom_block_exact_declarations of a block kept as text in `context`: its longhands, custom properties included, and
   nothing its context refuses. */
void cssom_text_exact_declarations(const char *text, size_t len, CssomBlockContext context, CssomExactDeclarations *out);

/* CSSOM §6.6's SERIALIZE A CSS DECLARATION BLOCK over the text a backing keeps — the declarations that parsing
 * `text` produces, with §6.6's shorthand consolidation loop applied, joined by a single SPACE and each closed
 * by a semicolon, RESTRICTED to what `context`'s rule may hold. OWNED. NULL for a block that declares nothing,
 * which is both the spec's "the serialization of an empty CSS declaration block is the empty string" and
 * §6.4's "null if there are no such declarations" — the two answers a caller has to tell apart, which is why
 * this reports it as NULL rather than as "". EXPORTED FOR §6.4's SERIALIZE A CSS RULE, because a rule's
 * `cssText` is its prelude and this.
 *
 * THE RESTRICTION IS A SERIALIZATION AND NOT A PREDICATE because that is where it has to bite. A rule's
 * declarations are kept as TEXT (core/css/css_rule.h says why), so the two moments a restricted block's text
 * is DECIDED are the two moments it is written — the parse that builds the rule, and §6.6.1's writes through
 * the block — and filtering at both is what makes `length`, `cssText`, `getPropertyValue` and `setProperty`
 * agree without any of them asking the question for itself. */
char *cssom_serialize_declarations(const char *text, size_t len, CssomBlockContext context);

/* css-conditional-3 §6.1 "Definition of support" for one declaration's text: a style rule keeps it, and its property's effect is
   built (core/css/css_property_consumer.h). */
bool cssom_supports_declaration(const char *text, size_t len);

/* The same over a block this engine stored for a rule after a CSSOM write: `context`'s membership applies and its
   refusal of `!important`, which is about parsing a declaration list, does not. OWNED; NULL as above. */
char *cssom_serialize_stored_declarations(const char *text, size_t len, CssomBlockContext context);

/* WHAT A BLOCK'S TEXT DECLARES FOR ONE NAME, as the declaration wrote it — the ONE declaration §6.6.1's "exactly
 * one CSS declaration whose property name is a case-sensitive match of property must exist in declarations"
 * guarantees is there, out of the ONE builder every other reader of a block goes through. OWNED; NULL when the
 * block declares that name nowhere, which is a real answer and not a failure.
 *
 * IT EXISTS FOR AT-RULE BODIES THAT DECLARE DESCRIPTORS RATHER THAN PROPERTIES. A descriptor is not a CSS
 * property — nothing outside its at-rule accepts `syntax` or `inherits` — so it maps to no longhand, has no
 * shorthand, and is answered here exactly as it was declared; what the DESCRIPTOR'S OWN GRAMMAR then makes of
 * that text belongs to the at-rule (core/css/css_at_rule_prelude.h), because this component knows only that a
 * declaration block declared something. §6.6.1's `getPropertyValue` is NOT this entry and must not become it:
 * that one runs the shorthand-assembly steps on top, which for a descriptor would be a question with no
 * meaning. */
char *cssom_declared_value(const char *text, size_t len, const char *name);

/* The same question of a descriptor body (`context` is one, asserted): the block is read under its own
   context, so a descriptor's value is what its grammar serialized. Read as an unrestricted block, a
   descriptor that is no property is re-spelled from its tokens, and `U+0-7F` comes back `U0-7F`. Owned. */
char *cssom_declared_descriptor_value(const char *text, size_t len, const char *name, CssomBlockContext context);
/* The same for `n` names out of one parse of the block, each answer in `out` owned by the caller. */
void cssom_declared_descriptor_values(const char *text, size_t len, CssomBlockContext context,
                                      const char *const *names, size_t n, char **out);

/* §6.4.3's `style`: a CSSStyleProperties whose DECLARATIONS are `rule`'s — computed flag unset, readonly flag
   unset, parent CSS rule the rule, owner node null. Every read and every write goes back through the rule's own
   record, so two flows disagree about `rule.style.color` exactly as they disagree about an inline style.
   OWNED: the caller frees. */
JSValue cssom_style_properties_for_rule(JSContext *ctx, JSValueConst rule);

/* CSS Fonts 5 §9.1's `[SameObject, PutForwards=cssText] readonly attribute CSSFontFaceDescriptors style` on a
 * CSSFontFaceRule — the SAME §6.6 declaration block over the same rule-backed text, behind a DIFFERENT
 * interface, which is the whole of what makes it a different object.
 *
 * IT IS A SEPARATE INTERFACE AND NOT A CSSStyleProperties, because an `@font-face` block declares DESCRIPTORS
 * and not properties: `src` and `unicode-range` are not CSS properties at all (nothing outside a font-face
 * rule accepts them), `color` is not a descriptor, and the IDL says so by listing fifteen names rather than
 * inheriting §6.6.1's per-property partial interface. `cssom-fontfacerule-constructors.html` reads the
 * difference directly — `style.toString()` must be `[object CSSFontFaceDescriptors]` — and
 * `cssstyledeclaration-cssfontrule.tentative.html` reads it the other way, asserting `"unicode-range" in style`
 * on a block where CSSStyleProperties has no such attribute. OWNED: the caller frees. */
JSValue cssom_font_face_descriptors_for_rule(JSContext *ctx, JSValueConst rule);

/* CSSOM §6.4.7's `[SameObject, PutForwards=cssText] readonly attribute CSSPageDescriptors style` on a
 * CSSPageRule — the SAME §6.6 declaration block over the same rule-backed text, behind a THIRD interface.
 *
 * IT IS A SEPARATE INTERFACE FOR THE REASON CSS Fonts' IS, and the IDL says so twice over: §6.4.7 declares
 * `interface CSSPageDescriptors : CSSStyleDeclaration` — NOT `: CSSStyleProperties` — and then lists fourteen
 * attributes rather than inheriting §6.6.1's per-property partial interface. So `pageRule.style.cssFloat` is
 * `undefined` and `pageRule.style.size` is a member, which is exactly what css/cssom/page-descriptors.html
 * reads from both sides. The declarations the block ADMITS are restricted to match, by the entry above.
 * OWNED: the caller frees. */
JSValue cssom_page_descriptors_for_rule(JSContext *ctx, JSValueConst rule);

/* CSS Anchor Positioning 1 §8.1's `[SameObject, PutForwards=cssText] readonly attribute CSSPositionTryDescriptors
   style` on a CSSPositionTryRule: the rule's declarations behind a fifth interface, whose attributes are the
   accepted @position-try properties. OWNED: the caller frees. */
JSValue cssom_position_try_descriptors_for_rule(JSContext *ctx, JSValueConst rule);

/* THE SETTER ID FOR THIS COMPONENT'S `[PutForwards=cssText]` PAIR — Web IDL §3.3.10 [PutForwards], whose five
   steps are §3.7.6 Attributes' and belong to the binding layer (idl_setter_id_put_forwards), not here. What
   this component owns is the PAIR — (`style`, `cssText`) — declared once at its init and handed to every
   attribute that carries the extended attribute: CSSOM §7.1 ElementCSSInlineStyle's `element.style`, §6.4.3
   CSSStyleRule's `rule.style`, and the CSS Fonts §9.1 and CSSOM §6.4.7 descriptor blocks. The forwarding reads
   the attribute back BY NAME off the receiver, which is why one declaration serves all of them. */
int cssom_put_forwards_setter(void);

/* CSS SYNTAX'S "PARSE A STYLESHEET'S CONTENTS", through THE AGENT'S ONE CSS PARSER.
 *
 * IT IS AN ENTRY AND NOT A HANDLE ON THE PARSER, and that is the whole point. This component owns the parser
 * because it owns the SELECTOR-STATE RECORD lexbor would otherwise leave on a dead stack frame — see the long
 * note in css_style_declaration.c, and the segfault it describes — and that ownership is only worth anything
 * while the arena swap, the parse and the "the record came back unchanged" assertion stay together in ONE
 * place. Handing a second component the `lxb_css_parser_t *` would be handing it three steps to remember.
 *
 * Every rule is handed to `cb` as TEXT, never as a lexbor pointer: the arena is destroyed before this returns,
 * and CSSOM §6.4's objects have to outlive it — they park to the IDB cold tier and fork per flow, and a rule
 * named by a pointer into a freed arena can do neither. Every string below is BORROWED for the duration of the
 * call.
 *
 * Returns how many TOP-LEVEL rules the text produced — which is what CSS Syntax's "parse a RULE" needs in order
 * to be that instead of this: exactly one, or a syntax error. */
typedef struct {
    /* WHICH KIND OF RULE, by NAME. NULL for a QUALIFIED (style) rule; otherwise the at-rule's identifier with
       no `@`, lowercased — "media", "import", "keyframes" — so the CALLER decides which §6.4 interface it has
       and which it has none for, rather than this file deciding for it from a lexbor enumeration that knows
       only three at-rules by name. */
    const char *at_name;
    /* A style rule's SERIALIZED SELECTOR LIST, or an at-rule's own PRELUDE text (for `@media`, its media query
       list), with leading and trailing whitespace removed. Never NULL — `@media {}` has an EMPTY prelude, which
       is a media query list of no queries and not the absence of one. */
    const char *prelude;
    /* IS `prelude` A SERIALIZED SELECTOR LIST? True for a qualified rule whose prelude parsed as one; FALSE
       for a qualified rule whose prelude did NOT, where it is the RAW SOURCE SPAN instead, and false for every
       at-rule, whose prelude is its own grammar's raw source and which `at_name` already marks.
       IT IS THE CONTEXT'S QUESTION AND THEREFORE THE CALLER'S. CSS Syntax consumes a qualified rule without
       deciding what its prelude MEANS — "if the rule is valid in the current context, return it" — and at a
       stylesheet's top level the context is a style rule, so `0%, 100% { }` there is an invalid selector list
       and the rule is dropped. Inside a `@keyframes` the very same text is CSS Animations §3's
       `<keyframe-selector>#` and the rule is a `<keyframe-block>`. Lexbor reports the second shape as a
       BAD_STYLE rule carrying the raw prelude, which is exactly the material the caller needs to tell the two
       apart, so it is reported rather than dropped in the parser layer — the same reason a body's declarations
       AND its child rules are both reported for every rule that has a body. */
    bool        prelude_is_selectors;
    /* A SERIALIZED DECLARATION BLOCK — the declarations this rule's body declares. NULL for a statement
       at-rule with no body at all (`@import url(x);`); the empty string for a body that declares nothing,
       which is every `@media` and every `@page` that holds only rules.
       A RULE REPORTED WITH A BLOCK IS ALSO WALKED FOR CHILDREN, because CSS Syntax's `<declaration-rule-list>`
       is a body holding BOTH and two rules in this build are one: a style rule since CSS Nesting, and
       CSSOM §6.4.7's `@page`, whose body is page descriptors beside CSS Paged Media §4.3's margin at-rules.
       Which of the two a given at-rule may HAVE is the caller's to decide — an `@font-face` contains no rules
       and a `@media` declares nothing, and CSS Syntax drops what the rule may not hold. */
    const char *block;
    /* Does this rule have a `{}` BLOCK at all? `@import url(x);` is a STATEMENT at-rule and has none, which is
       a different fact from having an empty one and is what tells the two kinds apart. */
    bool        has_block;
    /* The block's building was reported as work through emit_next's `worked`, so a builder charging the rule
       charges its prelude alone. True for a style rule's block and false for an at-rule's. */
    bool        block_worked;
    /* CSS Nesting 1 §5 "The Nested Declarations Rule": the rule is a run of declarations written among an
       enclosing rule's child rules, `block` its declarations, with no prelude and no at-keyword. Reported for a
       run inside any rule; whether the enclosing rule is a nesting context is the builder's question. */
    bool        nested_declarations;
} CssomRule;

/* Called once per rule the parse KEPT, in document order. `parent` is what this callback returned for the rule
 * that ENCLOSES this one, or NULL at the top level; a nested rule always arrives after its parent, so a builder
 * needs no depth arithmetic and never sees a lexbor list. What the callback returns is opaque here — the parse
 * only ever hands it back — with the ONE meaning NULL carries: a callback that answers NULL for a rule makes
 * that rule's children arrive as though they were TOP-LEVEL, so a builder keeping objects must return a handle
 * for every rule it is told about, the ones it decided to drop included.
 *
 * A rule CSS SYNTAX SAYS IS INVALID IN EVERY CONTEXT is dropped by the parse and never reported: an at-rule
 * whose own grammar failed, and a declaration where a rule belongs. That is what every user agent does with
 * one — an invalid rule is not in `cssRules` — and it is also what makes the count above mean what CSS
 * Syntax's parse-a-RULE means, so `insertRule('@namespace { }')` is a SyntaxError rather than a rule with no
 * object.
 * A QUALIFIED RULE WHOSE PRELUDE IS NOT A SELECTOR LIST IS NOT THAT, AND USED TO BE TREATED AS IT. Whether one
 * is invalid depends on the CONTEXT and nothing here knows the context, so it is reported with
 * `prelude_is_selectors` unset and the builder decides — which is what makes `0%, 100% { }` a
 * `<keyframe-block>` inside a `@keyframes` and a dropped rule anywhere else. A builder that drops it must
 * still return a handle for it, by the rule above, and must still count it out of its own total. */
typedef void *(*CssomRuleFn)(void *ud, void *parent, const CssomRule *rule);
/* The parse and the report, run to their end: the number of top-level rules reported. */
unsigned cssom_parse_rules(const char *text, size_t len, CssomRuleFn cb, void *ud);

/* The same parse and report, a rest unit at a time, for a step machine that rests between steps. `text` is
   BORROWED until cssom_rules_run_end. parse_step runs one CSS parse rest unit (solver/rest_unit.h's
   REST_UNIT_CSS_PARSE_BYTES) and answers true while the parse has more; `parsed` says it has answered false
   and may not be stepped again. Once it has, emit_next reports the next rule in document order, at any depth,
   through `cb`, and answers false when no rule remains. With `cb` NULL it passes over the rule unreported and
   hands its children the handle (void *)(depth + 1), depth 0 at the top, which is what css_rule.c's builder
   returns, so a walk re-derived after a rest passes over what was built. A failed parse reports none. end
   frees the run and answers how many top-level rules were reported. */
typedef struct CssomRulesRun CssomRulesRun;
CssomRulesRun *cssom_rules_run_begin(const char *text, size_t len);
bool cssom_rules_run_parse_step(CssomRulesRun *run);
/* The CSS parse units the CSSOM's rule builds have charged (every parse_step's share of thread_work's
   THREAD_WORK_CSS_PARSE units), lifetime: the stretch census's split of a sheet build's parse from the
   cascade's parse of the same emission (solver/stretch_census.c). */
uint64_t cssom_rules_parse_units_life(void);
bool cssom_rules_run_parsed(const CssomRulesRun *run);
/* emit_next's answer: no rule remained, a rule was reported, or a style rule's declaration block was built in
   part and the next call continues it. With `cb`, a style rule's block is collected and serialized a
   declaration at a time until `*worked`, the bytes the call took or wrote, reaches `budget`, and the rule
   reported says so (CssomRule.block_worked); with `cb` NULL nothing is built and no answer is partial. */
typedef enum { CSSOM_EMIT_NONE, CSSOM_EMIT_RULE, CSSOM_EMIT_PARTIAL } CssomEmit;
CssomEmit cssom_rules_run_emit_next(CssomRulesRun *run, CssomRuleFn cb, void *ud, size_t budget, size_t *worked);
/* Whether a style rule's block is being built: a run re-derived after a rest holds none. */
bool cssom_rules_run_block_pending(const CssomRulesRun *run);
unsigned cssom_rules_run_end(CssomRulesRun *run);

#endif
