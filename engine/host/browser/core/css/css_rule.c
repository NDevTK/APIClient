/* CSSOM §6.4's CSS rules, the conditional group rule CSS Conditional 3 §2 "Processing of conditional group rules"
 * defines and its CSS Conditional 3 §7.2 "The CSSConditionRule interface" and CSS Conditional 3 §7.3 "The CSSMediaRule
 * interface" interfaces, and CSS Paged Media's page and margin rules. See css_rule.h for why a rule is made of text,
 * why a grouping rule's child list is a JS Array, and why one class carries every interface.
 *
 * THE RECORD TIME-TRAVELS BECAUSE ALMOST EVERYTHING ON IT IS SETTABLE. CSSOM §6.4.3's `selectorText` is a setter,
 * CSSOM §6.4.3's `style` writes the declaration block back through this record, CSSOM §6.4.5's
 * `insertRule`/`deleteRule` mutate the child list and CSS Conditional 3 §7.3's `media` is `[PutForwards=mediaText]`.
 * Every one of those lands in a C record behind a class opaque where no property hook can see it, so one arm of a fork
 * retargeting a rule would have retargeted it for its sibling and for every flow the frontier resumes afterwards. A
 * read goes through `rule_of`, which answers a const record and captures nothing; every write goes through `rule_set`,
 * which captures through `rule_for_write` before it publishes. RULE_VALS is the class's record layout too, so the
 * runtime frees and marks the record by it and a cross-session graph writes a rule by it: a field added to the record
 * and not to the list is the bug the one layout prevents. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator solver/reclaim.c gives the refusal edge */

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/css/css_cascade_pass.h"   /* the layout job's record a cascade-input write may not land inside */
#include "core/layout/layout_job.h"   /* the resting drive a sheet's walk takes its rules from */
#include "core/css/css_at_rule_prelude.h"
#include "core/css/container_query.h"
#include "core/css/css_counter_style_descriptors.h"
#include "core/css/css_font_family.h"   /* CSS Fonts 4 §6.9.1's `<font-family-name>#` prelude */
#include "core/css/css_font_feature_values.h"   /* CSS Fonts 4 §12.2's CSSFontFeatureValuesMap */
#include "core/css/css_nesting.h"
#include "core/css/css_page.h"
#include "core/css/css_scope.h"
#include "core/css/css_property_syntax.h"
#include "core/css/css_syntax_match.h"
#include "core/css/css_rule.h"
#include "core/css/css_rule_list.h"
#include "core/css/css_serialize.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_style_sheet.h"
#include "core/css/css_supports.h"
#include "core/css/css_view_transition_descriptors.h"
#include "core/css/media_list.h"
#include "core/css/media_query.h"
#include "core/idl_args.h"
#include "core/idl_to_js.h"
#include "core/idl_indexed.h"
#include "core/realm.h"
#include "core/timing/thread_work.h"   /* a sheet's rule objects are charged as the rules built */
#include "core/rendering/visual_update.h"   /* a rule write is a visible effect HTML §8.1.7.3 asks about */
#include "solver/c_alloc.h"
#include "solver/cow.h"
#include "solver/reclaim.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */

/* Element `i` of a list this file owns (a style sheet's or a rule's CSS rules, a rule's own collections, the
   builder's chain), written by [[DefineOwnProperty]] (ECMA-262 §7.3.6 CreateDataPropertyOrThrow): each is an
   Array of the page's realm, and a [[Set]] at or past its end consults %Array.prototype%, where a page may put a
   setter. Takes `v` on every path; answers -1 with the throw pending when the list cannot grow. */
static int rule_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)
{
    return JS_DefinePropertyValueUint32(ctx, list, i, v, JS_PROP_C_W_E);
}

/* CSSOM §6.4's TYPE state item, which IS which interface this rule is. For every interface CSSOM §6.4.2's `type` table
   NAMES, the discriminator and that table's number are ONE number rather than a stored type beside an interface tag
   that could disagree with it — CSS Animations §6.1.1's `partial interface CSSRule` adds the two in the middle,
   exactly as CSS Conditional 3 §7.1 adds SUPPORTS_RULE to a list CSSOM calls frozen. AND THE TABLE RAN OUT, WHICH IS
   THE SPEC'S OWN DECISION RATHER THAN A GAP TO INVENT A NUMBER FOR. CSSOM §6.4.2's `type` ends "Otherwise: return 0"
   and attaches the reason: "This enumeration is thus frozen in its current state, and no new new values will be added
   to reflect additional at-rules; all at-rules beyond the ones listed above will return 0." The doubled "new new" is
   CSSOM's own and is quoted as it stands: a quotation is what the document says, not what it should have said. So
   CSS Cascade 5 §8.1's and CSS Cascade 5 §8.2's `@layer` interfaces have no number at all, and neither will the next
   interface that lands. The discriminator therefore CONTINUES PAST the table and `rule_legacy_type` maps it back — one
   fact split into two the moment they stopped agreeing, exactly as `rule_type_has_child_rules` and
   `rule_type_is_grouping` are. */
enum { RULE_TYPE_STYLE = 1, RULE_TYPE_IMPORT = 3, RULE_TYPE_MEDIA = 4, RULE_TYPE_FONT_FACE = 5,
       RULE_TYPE_PAGE = 6, RULE_TYPE_KEYFRAMES = 7, RULE_TYPE_KEYFRAME = 8, RULE_TYPE_MARGIN = 9,
       RULE_TYPE_NAMESPACE = 10,
       /* css-counter-styles-3 §9.1 "Extensions to the CSSRule interface": `const unsigned short
          COUNTER_STYLE_RULE = 11`. */
       RULE_TYPE_COUNTER_STYLE = 11,
       /* CSS Conditional 3 §7.1 "Extensions to the CSSRule interface" — `const unsigned short SUPPORTS_RULE =
          12`, the number that standard adds to the list CSSOM calls frozen. */
       RULE_TYPE_SUPPORTS = 12,
       /* CSS Fonts 4 §12.2 "The CSSFontFeatureValuesRule interface" — `const unsigned short
          FONT_FEATURE_VALUES_RULE = 14`, its own `partial interface CSSRule`. 13 IS SKIPPED BY THE PLATFORM AND
          NOT BY THIS ENUM: it was CSS Device Adaptation's VIEWPORT_RULE, whose specification was abandoned, so
          no standard declares that number and inventing it would be a member no browser has. */
       RULE_TYPE_FONT_FEATURE_VALUES = 14,
       /* At and above this, CSSOM §6.4.2's `type` answers 0 — the interfaces its frozen table does not name. */
       RULE_TYPE_UNNUMBERED = 0x100,
       RULE_TYPE_LAYER_BLOCK = RULE_TYPE_UNNUMBERED, RULE_TYPE_LAYER_STATEMENT,
       /* CSS Properties and Values API 1 §6.1's CSSPropertyRule — also numberless, and for the same reason the
          two above it are: CSSOM §6.4.2's table is frozen and that standard adds no `partial interface CSSRule` to
          it, so `propertyRule.type` is 0. */
       RULE_TYPE_PROPERTY,
       /* CSS Conditional 5 §9.1's CSSContainerRule — numberless too, and it is the clearest case of the sentence above
          being the SPEC'S decision rather than a gap. It is TWO LEVELS of one module and that is what makes it clear:
          CSS Conditional 3 §7.1 "Extensions to the CSSRule interface" adds a `partial interface CSSRule` carrying
          `SUPPORTS_RULE = 12`, and CSS Conditional 5 declares CSSContainerRule at CSS Conditional 5 §9.1 with no such
          addition anywhere in it — it has no counterpart to CSS Conditional 3 §7.1 at all. So CSSOM §6.4.2's freeze
          took effect BETWEEN the two levels, and the same working group stopped issuing numbers rather than this
          engine failing to find one. */
       RULE_TYPE_CONTAINER,
       /* CSS Transitions 2 §3.3.1 "The CSSStartingStyleRule interface"'s CSSStartingStyleRule — numberless as
          RULE_TYPE_LAYER_BLOCK, RULE_TYPE_LAYER_STATEMENT, RULE_TYPE_PROPERTY and RULE_TYPE_CONTAINER are, and
          here that is READ rather than inferred from the freeze: CSS Transitions 2 declares no
          `partial interface CSSRule` anywhere in it and no `const unsigned short` at all, so it adds nothing to
          CSSOM §6.4.2's table and a `@starting-style` rule's `type` is that table's own "Otherwise: return 0". */
       RULE_TYPE_STARTING_STYLE,
       /* CSS View Transitions 2 §8.3.3's CSSViewTransitionRule, numberless: that standard adds no
          `partial interface CSSRule`, so its `type` is 0. */
       RULE_TYPE_VIEW_TRANSITION,
       /* CSS Cascade 6 §4.1's CSSScopeRule, numberless: that standard adds no `partial interface CSSRule`. */
       RULE_TYPE_SCOPE,
       /* CSS Nesting 1 §6.1's CSSNestedDeclarations, numberless: that standard adds no `partial interface CSSRule`. */
       RULE_TYPE_NESTED_DECLARATIONS,
       /* CSS Anchor Positioning 1 §8.1's CSSPositionTryRule, numberless: that standard adds no
          `partial interface CSSRule`. */
       RULE_TYPE_POSITION_TRY };

/* WHERE A RULE MAY SIT IN A STYLE SHEET. A sheet's rules are a PROLOGUE followed by a body, and three standards
   write that prologue between them:
     CSS Cascade 5 §2 — "any @import rules must precede all other valid at-rules and style rules in a style sheet
       (ignoring @charset, @supports-condition, and @layer statement rules) and must not have any other valid
       at-rules or style rules between it and previous @import rules, or else the @import rule is invalid";
     CSS Namespaces §2 — "any @namespace rules must follow all @charset and @import rules and precede all other
       non-ignored at-rules and style rules";
     CSS Cascade 5 §6.4.4.2 — "such empty @layer rules are allowed BEFORE @import and @namespace rules (after the
       @charset rule, if any) AS WELL AS everywhere @layer block at-rules are allowed", whose note spells out
       what that costs: "no @layer rules are allowed between @import and @namespace rules. Any @layer rule that
       comes after an @import or @namespace rule will cause any subsequent @import or @namespace rules to be
       ignored."
   Together those are exactly `[@layer statement]* [@import]* [@namespace]* [anything]*`, and CSSOM §6.4 step 6's
   "cannot be inserted into list at the zero-indexed position index due to constraints specified by CSS" is,
   here, that the insertion would not match it.
   IT IS A SET OF ZONES PER RULE TYPE AND NOT A RANK, AND THE `@layer` STATEMENT IS WHY — it is the one type
   with TWO admissible positions, which a single rank per type cannot state. The comment this replaces
   PREDICTED that such a rule would simply take `@import`'s rank, and that was wrong in BOTH directions: a rank
   shared with `@import` would have REFUSED `@layer a;` after a style rule, which CSS Cascade 5 §6.4.4.2 allows
   outright, and ADMITTED one between an `@import` and an `@namespace`, which its note forbids. Stating the whole
   prologue is what keeps both directions falling out of one walk — a style rule BEFORE an `@import` is refused
   (css/cssom/insertRule-import-no-index.html) by the same walk that refuses an `@import` after one. */
enum { ZONE_LEAD = 0, ZONE_IMPORT, ZONE_NAMESPACE, ZONE_BODY, ZONE_N };
#define ZONE_BIT(z) (1u << (unsigned)(z))

/* CSSOM §6.4.2's `type` for a rule whose interface is `type` — the frozen table's number, or its own "otherwise,
   return 0" for an interface the table does not name. */
static uint32_t rule_legacy_type(uint16_t type)
{
    if (type >= RULE_TYPE_UNNUMBERED) return 0;
    /* THE BOUND IS THE ENUM'S LAST NUMBERED ROW AND MOVES WITH IT. It read `<= RULE_TYPE_SUPPORTS` while 12
       was that row, so the first rule to take a HIGHER number off CSSOM §6.4.2's table — 14, one line up —
       fired this assert on every `rule.type` read of it. A bound spelled as a literal would have done the same
       thing silently; spelled as the row, it is the enum's own last entry and cannot disagree with it. */
    DCHECK(type >= RULE_TYPE_STYLE && type <= RULE_TYPE_FONT_FEATURE_VALUES,
           "a CSS rule's interface discriminator is neither one of CSSOM §6.4.2's table numbers nor above the end of "
           "the table — the enum above is the one place both halves are declared, so a value between them "
           "means a row was added without deciding which half it is in");
    return type;
}

typedef struct CssRuleData {
    JSValue parent_style_sheet;  /* CSSOM §6.4.2 "parent CSS style sheet" (OWNED) */
    JSValue parent_rule;         /* CSSOM §6.4.2 "parent CSS rule" (OWNED) */
    /* THE RULE'S PRELUDE, in the canonical form its own getter must answer — CSSOM §6.4.3's selector list, §6.4.7's
       page selector list and CSS Animations §6.2.2's keyText are three grammars and one field, because each
       is that rule's prelude serialized and each is what its setter replaces. JS_NULL on a rule that has
       none. (OWNED) */
    JSValue selector_text;
    JSValue block_text;          /* the rule's declarations, serialized — JS_NULL on a rule that has none */
    /* CSSOM §6.4.3's `[SameObject] style` — the CSSStyleProperties over `block_text`, minted once because a page
       holds `rule.style` and compares it. JS_UNDEFINED until something asks. (OWNED) */
    JSValue style;
    /* CSSOM §6.4's "CHILD CSS RULES" — an Array on a CSSOM §6.4.5 GROUPING rule (`CSSStyleRule : CSSGroupingRule` and
       `CSSMediaRule : CSSConditionRule : CSSGroupingRule`), and JS_NULL on one that contains no rules at all.
       See css_rule.h for why it is an Array and not a lexbor rule list. (OWNED) */
    JSValue child_rules;
    /* CSSOM §6.4.5's `[SameObject] readonly attribute CSSRuleList cssRules` over it, remembered for the same reason
       `style` is, and SHARING that very Array, which is what its liveness IS. (OWNED) */
    JSValue rule_list;
    /* CSS Conditional 3 §7.3's `[SameObject] media` — a CSSOM §4.4 MediaList. CSSOM §6.4.4's `media` is the same
       field: "the value of the media attribute of the associated CSS style sheet", which for an `@import` is the media
       query list the at-rule itself declared and is what CSS Cascade 5 §2 says that sheet's media IS. JS_NULL on a
       rule that has neither. (OWNED) */
    JSValue media;
    /* CSSOM §6.4.4's three remaining texts, each JS_NULL on a rule that is not an `@import` — and `layer_name` and
       `supports_text` are JS_NULL on one that declares no layer and no supports condition, which is the attribute's
       own null and not an absence this record has to distinguish from it. (OWNED) `supports_text` IS ALSO
       CSS Conditional 3 §7.4's CONDITION, and that is one fact under two attribute names rather than two facts sharing
       a slot — the test `at_name` and `keyframes_name` failed one field up and this one passes. CSSOM §6.4.4's
       `supportsText` is "the <supports-condition> declared in the at-rule" and CSS Conditional 3 §7.4's
       `conditionText` is the `<supports-condition>` an `@supports` rule's prelude IS: the same grammar
       (core/css/css_supports.h parses ONE production for both), the same evaluation, the same normalization rule
       (CSS Conditional 3 §7.4's "token stream simplifications are allowed ... but logical simplifications ... are not
       allowed" is what an `@import`'s raw span already is), and both readonly. The two rule types are disjoint, so no
       rule ever needs to answer both. */
    JSValue href;
    JSValue layer_name;
    JSValue supports_text;
    /* CSSOM §6.4.9 "The CSSNamespaceRule Interface"'s two, JS_NULL on a rule that is not an `@namespace`.
       `prefix` is the EMPTY STRING for the default namespace — "the prefix ... or the empty string if there is
       no prefix" — so a JS_NULL here is only ever `this is not a namespace rule`. (OWNED) */
    JSValue namespace_uri;
    JSValue prefix;
    /* THE AT-KEYWORD THE RULE WAS WRITTEN WITH — the `@` not included — on every rule type whose `type` does not
       determine it, and JS_NULL on every rule whose type does. Two types do not, and they are the same question asked
       of two closed sets rather than two facts sharing a slot: - CSSOM §6.4.8's `name`, "the name of the margin
       at-rule. The @ character is not included in the name." Its `type` says MARGIN and nothing else on the record
       could say WHICH of CSS Paged Media §4.3's sixteen margin boxes, and `cssText` needs the same string the
       attribute returns. - A CSS Animations §6.3 keyframes rule's `@keyframes` or `@-webkit-keyframes`.
       CSS Compatibility Standard §3.1 "CSS At-rules" makes those two spellings of ONE rule — one interface, one
       prototype, one `type` of 7, one `<keyframes-name>` grammar — so `type` cannot say which the page wrote, and
       CSSOM §6.4's serialization is where the difference shows. No IDL member returns it, which is the ONLY way the
       two rows differ and is not a difference in the fact. So it is one string with one meaning, read with the rule's
       type in hand at both sites — which is the test `keyframes_name` beside it FAILS (an author's case-sensitive
       settable `<custom-ident>` is not an at-keyword out of a closed set), and which the two `@layer` interfaces
       sharing `layer_names` pass. A margin rule's is never absent and a keyframes rule's is never absent, so this
       field has no third state for either of them to have to distinguish. */
    JSValue at_name;
    /* CSS Animations §6.3.2's `name` — "the name of the keyframes, used by the animation-name property". JS_NULL on
       every rule that is not a `@keyframes`. It is a SECOND name field beside `at_name` and not a widening of it, and
       a keyframes rule carrying BOTH is where that is easiest to see: `at_name` is the AT-KEYWORD, out of a closed set
       the standards fix, ASCII-lowercased by the parse and reachable by no IDL member, while this one is an author's
       `<custom-ident>` or `<string>`, FULLY case-sensitive ("two names are equal only if they are
       codepoint-by-codepoint equal"), settable through CSS Animations 1 §6.3.2, and serialized by a rule of its own.
       One slot would have had to be read with the rule's type in hand at every site anyway, which is two facts wearing
       one name. */
    JSValue keyframes_name;
    /* CSS Cascade 5 §8.1's `name` and CSS Cascade 5 §8.2's `nameList` — the `<layer-name>`s the `@layer` at-rule
       ITSELF declares, as the FROZEN Array CSS Cascade 5 §8.2's `FrozenArray<CSSOMString>` value IS (Web IDL §2.13.35
       "Frozen array types — FrozenArray<T>": a frozen array type is "a parameterized type whose values are references
       to objects that hold a fixed-length array of unmodifiable values", so the freeze belongs to the stored value and
       not to the getter). JS_NULL on every rule that is not an `@layer`. ONE FIELD FOR TWO INTERFACES, unlike
       `at_name` and `keyframes_name` beside it, and the test is the one those two failed: those are two DIFFERENT
       facts under one word (a closed at-keyword out of CSS Paged Media's sixteen, against an author `<custom-ident>`
       that is case-sensitive and settable). These are the SAME fact under two multipliers —
       core/css/css_at_rule_prelude.h parses `<layer-name>?` and `<layer-name>#` with one grammar and normalizes both
       the same way, which is what CSS Cascade 5 §8.2 requires outright ("normalized following the same rule as the
       CSSLayerBlockRule's name attribute"). A block rule's list holds at most one entry and CSS Cascade 5 §8.1's
       `name` is that entry, or the empty string for CSS Cascade 5 §6.4.2.1's anonymous layer; a statement rule's holds
       one or more. Two fields could disagree about which. (OWNED) */
    JSValue layer_names;
    /* CSS Properties and Values API 1 §3 "The @property Rule"'s `<custom-property-name>#` prelude — the names the
       `@property` at-rule declares, as an Array. JS_NULL on every rule that is not an `@property`. IT IS A LIST WHERE
       CSS Properties and Values API 1 §6.1 "The CSSPropertyRule Interface" HAS ONE `name`, and that is the spec's own
       unfinished edge rather than a shape chosen here: CSS Properties and Values API 1 §3's prelude carries a `#`
       multiplier and CSS Properties and Values API 1 §3 says "a valid @property rule represents a custom property
       registration for EACH <custom-property-name> in the rule's prelude", while CSS Properties and Values API 1 §6.1
       declares one `readonly attribute CSSOMString name` and attaches the note "the CSSOM for multi-name @property
       rules has not been resolved on by the CSSWG [w3c/csswg-drafts Issue #14227]". So the RULE is what
       CSS Properties and Values API 1 §3 says and the ATTRIBUTE is what CSS Properties and Values API 1 §6.1 says, and
       the getter is where the two meet — see its own crash. It is a field of its own and not `layer_names` beside it,
       because those are two different facts under one word: a `<layer-name>` is a dotted cascade-layer path that is
       serialized and case-preserved, and a `<custom-property-name>` is a `<dashed-ident>` that identifies a property.
       (OWNED) */
    JSValue property_names;
    /* CSS Properties and Values API 1 §3.1 "The syntax Descriptor"'s `syntax`, as the `<string>`'s own value —
       CSS Properties and Values API 1 §3.1's INITIAL `"*"` when the rule declares none, and also when it declares one
       that is not a valid syntax string, which is that section's own sentence ("the descriptor is invalid and must be
       ignored") and not a fallback. JS_NULL on every rule that is not an `@property`. (OWNED) */
    JSValue property_syntax;
    /* CSS Properties and Values API 1 §3.2 "The inherits Descriptor"'s `inherits` — JS_TRUE or JS_FALSE,
       CSS Properties and Values API 1 §3.2's INITIAL being `true`. JS_NULL on every rule that is not an `@property`,
       which is why it is a JSValue and not a C bool: a bool has no third state, and `this rule declares no inherit
       flag because it is not an @property` is a different fact from either flag. (OWNED) */
    JSValue property_inherits;
    /* CSS Properties and Values API 1 §3.3 "The initial-value Descriptor"'s `initial-value`, as the
       `<declaration-value>` text it was declared with. JS_NULL is CSS Properties and Values API 1 §3.3's INITIAL — the
       guaranteed-invalid value — which CSS Properties and Values API 1 §6.1 answers as the null of its nullable
       `initialValue`, so on an `@property` this field's null IS the attribute's null; on any other rule it is "not an
       `@property`", and the getter's brand check is what decides which question was asked. That is the same doubling
       CSSOM §6.4.4's `layerName` and `supportsText` carry, for the same reason. (OWNED) */
    JSValue property_initial_value;
    /* CSS Conditional 5 §9.1's `conditions` — the `FrozenArray<CSSContainerCondition>` an `@container` rule's prelude
       IS, as the Array that TYPE's values are references to (Web IDL §2.13.35, the same reading `layer_names` above is
       held to). Each entry is a frozen `{ name, query }`. JS_NULL on every rule that is not an `@container`. IT IS THE
       ONLY STORED FORM OF THE CONDITION, and that is what keeps CSS Conditional 5 §9.1's four members one fact:
       CSS Conditional 5 §9.1 defines `containerName`, `containerQuery` AND CSS Conditional 3 §7.2's `conditionText`
       over this very list ("let conditions be the result of getting the conditions attribute"), so a second field
       holding a name or a joined text would be a second answer able to disagree with the list a page reads. It is not
       `layer_names` beside it for the reason `at_name` is not `keyframes_name`: a layer name list is a list of ONE
       kind of string, and this is a list of PAIRS whose halves obey different rules — the name is serialized and
       canonical, the query is the author's raw span that CSS Conditional 5 §9.1 forbids re-serializing. (OWNED) */
    JSValue container_conditions;
    /* CSS Fonts 4 §12.2 "The CSSFontFeatureValuesRule interface"'s `attribute CSSOMString fontFamily` — the
       `<font-family-name>#` prelude CSS Fonts 4 §6.9.1 "Basic syntax" gives the rule, in the canonical form its
       own getter must answer and its setter replaces. JS_NULL on every rule that is not a
       `@font-feature-values`. It is a SECOND prelude field beside `selector_text` and not a use of it, and the
       test is the one `at_name` and `keyframes_name` apply: those two are different FACTS under one word, and
       these two are as well — `selector_text` is the field three SETTABLE prelude grammars share (CSSOM §6.4.3's
       selector list, CSSOM §6.4.7's page selector list, CSS Animations §6.2.2's keyText) and every one of them is
       serialized by `rule_serialize` as the text BEFORE the block, while §12.2's `fontFamily` is serialized
       after the at-keyword of a rule whose block this file does not store at all. One slot would have had to be
       read with the rule's type in hand at every site, which is two facts wearing one name. (OWNED) */
    JSValue font_family;
    /* CSS Fonts 4 §12.2's SIX `[SameObject] readonly attribute CSSFontFeatureValuesMap` attributes, as ONE
       Array holding the six maps in the IDL's own declaration order. JS_NULL on every rule that is not a
       `@font-feature-values`.
       ONE FIELD AND NOT SIX, which is `container_conditions`' arrangement and is what makes `[SameObject]`
       and the liveness `css/css-fonts/font-feature-values-map-live.html` asserts fall out for free: the maps are
       MINTED WITH THE RULE, so `rule.annotation === rule.annotation` answers true because there is one object
       and not because a getter remembered one, and a `set` through either handle is a write to that object. It
       is not six slots because they are the SAME fact under six names — each is a
       `CSSFontFeatureValuesMap` over one of CSS Fonts 4 §6.9.1's six blocks, filled by one walk and
       serialized by one rule — which is the test `at_name` and `keyframes_name` FAIL and `layer_names` passes.
       AND IT IS MINTED EAGERLY RATHER THAN ON FIRST READ, which §12.2's `size` is why: `rule.stylistic.size`
       must be 0 for a rule whose block declares no `@stylistic` (the WPT asserts exactly that), so a map that
       does not exist until somebody asks is a map whose absence and whose emptiness are the same answer — and
       a lazy mint inside a getter would additionally create the baseline object inside whichever flow happened
       to touch it first. (OWNED) */
    JSValue feature_maps;
    /* CSS View Transitions 2 §8.3.3's sources, each JS_NULL on a rule that is not an `@view-transition`.
       `view_transition_navigation` is CSS View Transitions 2 §8.3.2's declared keyword, JS_NULL for none.
       `view_transition_types` is the `[SameObject]` frozen Array `types` answers, minted with the rule and
       empty for `none` and for no declaration; `view_transition_types_text` is the declared value as
       serialized, JS_NULL for no declaration, which is what tells those two apart in `cssText`. (OWNED) */
    JSValue view_transition_navigation;
    JSValue view_transition_types;
    JSValue view_transition_types_text;
    /* CSS Cascade 6 §4.1's `start` and `end`: the `<scope-start>` and `<scope-end>` as serialized, each JS_NULL
       where the `@scope` rule has none, and on every rule that is not an `@scope`. (OWNED) */
    JSValue scope_start;
    JSValue scope_end;
    /* css-counter-styles-3 §9.2's `name`: the rule's <counter-style-name>, case-preserved and settable, JS_NULL
       on every rule that is not an `@counter-style`. Its descriptors are `block_text`, serialized in the order
       Blink's cssText writes them. (OWNED) */
    JSValue counter_style_name;
    /* CSS Anchor Positioning 1 §6.4's name: the prelude's <dashed-ident> as its unescaped value, JS_NULL on
       every rule that is not an `@position-try`. (OWNED) */
    JSValue position_try_name;
    uint16_t type;
} CssRuleData;

static JSClassID g_rule_class;
/* THE INTERFACE PROTOTYPES, each the REALM's — Web IDL §3.7, and core/realm.h's slot store IS quickjs's own
   per-context slot array, freed with the context. Three of them are abstract (nothing is an instance of CSSRule,
   CSSGroupingRule or CSSConditionRule) and the rest are concrete; all are held the same way because a rule is built
   with an EXPLICIT prototype chosen from its type, so the class's own proto slot decides nothing. */
enum { PROTO_RULE = 0, PROTO_GROUPING, PROTO_STYLE, PROTO_CONDITION, PROTO_MEDIA, PROTO_SUPPORTS,
       PROTO_CONTAINER, PROTO_IMPORT, PROTO_NAMESPACE, PROTO_FONT_FACE, PROTO_PAGE, PROTO_MARGIN,
       PROTO_KEYFRAMES, PROTO_KEYFRAME, PROTO_LAYER_BLOCK, PROTO_LAYER_STATEMENT, PROTO_PROPERTY,
       PROTO_STARTING_STYLE, PROTO_FONT_FEATURE_VALUES, PROTO_VIEW_TRANSITION, PROTO_SCOPE,
       PROTO_NESTED_DECLARATIONS, PROTO_COUNTER_STYLE, PROTO_POSITION_TRY, PROTO_N };
static JSClassID g_proto_slot[PROTO_N];
static int g_id_set_font_family = -1, g_id_set_counter_style_name = -1;
static int g_id_set_counter_style[CSS_CS_DESCRIPTOR_N];
static int g_id_set_selector = -1, g_id_set_page_selector = -1, g_id_set_key_text = -1,
           g_id_set_keyframes_name = -1, g_id_set_css_text = -1, g_id_insert_rule = -1, g_id_delete_rule = -1,
           g_id_append_rule = -1, g_id_kf_delete_rule = -1, g_id_find_rule = -1;

static const uint16_t RULE_VALS[] = {
    (uint16_t)offsetof(CssRuleData, parent_style_sheet),
    (uint16_t)offsetof(CssRuleData, parent_rule),
    (uint16_t)offsetof(CssRuleData, selector_text),
    (uint16_t)offsetof(CssRuleData, block_text),
    (uint16_t)offsetof(CssRuleData, style),
    (uint16_t)offsetof(CssRuleData, child_rules),
    (uint16_t)offsetof(CssRuleData, rule_list),
    (uint16_t)offsetof(CssRuleData, media),
    (uint16_t)offsetof(CssRuleData, href),
    (uint16_t)offsetof(CssRuleData, layer_name),
    (uint16_t)offsetof(CssRuleData, supports_text),
    (uint16_t)offsetof(CssRuleData, namespace_uri),
    (uint16_t)offsetof(CssRuleData, prefix),
    (uint16_t)offsetof(CssRuleData, at_name),
    (uint16_t)offsetof(CssRuleData, keyframes_name),
    (uint16_t)offsetof(CssRuleData, layer_names),
    (uint16_t)offsetof(CssRuleData, property_names),
    (uint16_t)offsetof(CssRuleData, property_syntax),
    (uint16_t)offsetof(CssRuleData, property_inherits),
    (uint16_t)offsetof(CssRuleData, property_initial_value),
    (uint16_t)offsetof(CssRuleData, container_conditions),
    (uint16_t)offsetof(CssRuleData, font_family),
    (uint16_t)offsetof(CssRuleData, feature_maps),
    (uint16_t)offsetof(CssRuleData, view_transition_navigation),
    (uint16_t)offsetof(CssRuleData, view_transition_types),
    (uint16_t)offsetof(CssRuleData, view_transition_types_text),
    (uint16_t)offsetof(CssRuleData, scope_start),
    (uint16_t)offsetof(CssRuleData, scope_end),
    (uint16_t)offsetof(CssRuleData, counter_style_name),
    (uint16_t)offsetof(CssRuleData, position_try_name),
};
/* The type is the record's only plain field, so a rebuilt record is valid when it is one of the enum's rows. */
static bool rule_record_valid(const void *rec)
{
    uint16_t t = ((const CssRuleData *)rec)->type;

    return (t >= RULE_TYPE_STYLE && t <= RULE_TYPE_FONT_FEATURE_VALUES && t != 2 && t != 13) ||
           (t >= RULE_TYPE_UNNUMBERED && t <= RULE_TYPE_POSITION_TRY);
}
/* The record crosses a session as its owned values and its type, since it holds no pointer; it is its owner's one
   record (cow.h's CowRecordCross). */
static uint32_t rule_place(JSValueConst owner, const void *p)
{
    return p == JS_GetOpaque(owner, g_rule_class) ? 1 : 0;
}
static void *rule_at(JSValueConst owner, uint32_t place)
{
    return place == 1 ? JS_GetOpaque(owner, g_rule_class) : NULL;
}
static const CowRecordCross RULE_CROSS = { "css rule", rule_place, .at = rule_at };
static const CowRecord RULE_REC = { .size = sizeof(CssRuleData), .val_off = RULE_VALS,
                                    .n_val = (int)(sizeof(RULE_VALS) / sizeof(RULE_VALS[0])),
                                    .valid = rule_record_valid, .allocator = &c_record_allocator,
                                    .host = &RULE_CROSS };

/* The read accessor: the flow's view of the record, captured by nothing. */
static const CssRuleData *rule_of(JSValueConst v)
{
    return JS_GetOpaque(v, g_rule_class);
}

/* The write accessor: captures the record into the running flow's head before answering it mutable. */
static CssRuleData *rule_for_write(JSValueConst v)
{
    CssRuleData *r = JS_GetOpaque(v, g_rule_class);

    if (r) cow_capture_host_record(v, r, &RULE_REC);
    return r;
}

/* WRITE ONE OF THE RECORD'S OWNED VALUES, and never `JS_FreeValue(ctx, r->f); r->f = <build one>;` — see cow.h for the
   order and the defect. The DISCRIMINATOR is worth stating, because most of this file's refills are strings and
   look identical to the ones that bite: js_trigger_gc has exactly one caller, JS_NewObjectFromShape, so an
   OBJECT allocation is a collection and a string allocation is not. The refills that build an object —
   media_list_new, the three *_array builders, and the `style` factory — therefore run the collector with this
   record's slot naming freed storage, and the layout's mark walks that slot and decrefs a JSObject already back on
   the allocator's free list. A run of adjacent frees is the same hazard arriving the other way: the second
   release may run a finalizer that allocates, and the first slot has not been rewritten yet.
   Routing ALL of them rather than the object-valued ones is the point — which slot is a string today is not a
   property the next reader should have to re-derive to know whether a write is safe.
   The MINT does not come here: rule_new fills every slot before JS_SetOpaque, where the record is unreachable
   by the collector and has no value to release.

   AND THE VALUE PUBLISHED IS NEVER A FAILURE VALUE, WHICH IS AN INVARIANT ABOUT THE RECORD AND NOT ABOUT ANY
   ONE MINT. `JS_NewString` reaches JS_EXCEPTION by two arms — `js_alloc_string` failing, which throws
   OutOfMemory, and a length past JS_STRING_LEN_MAX, which throws RangeError — and `cow_record_set` stores
   whatever it is handed: its three asserts are all about the SLOT (inside the record, named by the layout) and
   none is about the value. So `rule_set(ctx, owner, f, JS_NewString(ctx, …))` written bare PUBLISHES the
   failure into the record, and that is a different failure from an allocation that gets propagated. The record
   OUTLIVES THE FRAME: the COW delta captures it, the runtime marks and frees it by its layout, and every
   later serialization reads it. `rule_text_copy` then answers NULL for the field — the same NULL it answers for
   a record whose field was never a string — so the fault surfaces at a READER, in another function, as a
   record defect, which is what it is not.
   THE DISCRIMINATOR IS THE ONE THIS FILE ALREADY RECORDS AT `rule_text_copy`: not fatal-versus-recoverable, but
   WHO OWNS THE EXCEPTION CHANNEL. A rule record owns none, and the paths that fill one own none either — the
   sheet parse is `css_rule_build_sheet` → `build_run` or `css_rule_build_sheet_step` → `build_next`, none with
   an exception channel, and its one driver `rule_built` folds `JS_IsException(rule) || JS_IsUndefined(rule)` into a single
   arm, which is CSS Syntax 3 §8 "CSS stylesheets"'s DROP. Propagating out of a creator therefore does not
   propagate: it is laundered into "this rule was invalid CSS" and the OOM is gone. That is check.h's
   "memory-allocation success", and it is the answer this file already gives at every neighbouring mint with no
   channel — rule_new's calloc and its JS_NewArray, container_conditions_array's, layer_names_array's,
   property_names_array's, css_rule_list_new's idl_indexed_new.
   IT IS A MACRO SO THE ABORT NAMES THE CREATOR. A check written inside the function would stamp THIS line for
   all of the call sites and hand its reader a remedy with no object; expanded at the site it stamps the mint
   that failed, and `#v_` puts that mint's own source text in the reason. Every operand is used exactly once and
   the value is bound to a temp before it is tested, so the mint is evaluated once — a bare `CHECK` over `v_`
   followed by a store of `v_` would mint it twice.
   A CALLER THAT HAS A CHANNEL DOES NOT REACH THIS: it tests the mint BEFORE publishing and returns the
   exception, which is what the three attribute setters and `js_rule_style` do. This is for the publish that has
   nowhere to report. */
/* The document whose rendering the rule takes part in, through its parent CSS style sheet; NULL for a rule
   in no sheet. BORROWED. */
static lxb_dom_document_t *rule_rec_document(const CssRuleData *r)
{
    return JS_IsObject(r->parent_style_sheet) ? css_style_sheet_node_document(r->parent_style_sheet) : NULL;
}

lxb_dom_document_t *css_rule_node_document(JSValueConst rule)
{
    const CssRuleData *r = rule_of(rule);

    DCHECK(r != NULL, "a node document was asked of something that is not a CSS rule");
    return rule_rec_document(r);
}

void css_rule_sheet_written(JSValueConst sheet)
{
    css_cascade_sheets_written();
    if (JS_IsObject(sheet)) css_style_sheet_content_set(sheet, CSS_SHEET_CONTENT_NONE);
}

void css_rule_written(JSValueConst rule)
{
    const CssRuleData *r = rule_of(rule);

    DCHECK(r != NULL, "a write to a CSS rule was announced for something that is not one");
    css_rule_sheet_written(r->parent_style_sheet);
}

#define rule_set(ctx_, owner_, field_, v_)                                                                     \
    do {                                                                                                       \
        JSValue rule_set_v_ = (v_);                                                                            \
        CssRuleData *rule_set_r_ = rule_for_write(owner_);                                                     \
                                                                                                               \
        /* A RULE RECORD IS A CASCADE INPUT, and core/css/css_cascade_pass.h's record is sound only over a  */ \
        /* span in which those do not move. It expands at the SITE rather than sitting inside a function    */ \
        /* for the same reason the CHECK below does: the abort then stamps the write, which is where the    */ \
        /* fix is, instead of stamping this line for every writer in the file.                              */ \
        DCHECK(!css_cascade_record_is_held(),                                                                    \
               "a CSS rule record's owned slot was written while css-cascade-5 §4.2 \"Cascaded Values\"' " \
               "record was held by a layout job. A rule's declarations and its selector are the AUTHOR ORIGIN " \
               "css-cascade-5 §6.2 \"Cascading Origins\" names, " \
               "so a cascaded value this render already served is the winner of a cascade over " \
               "the rule this write is replacing, and nothing else in this engine can see it happen. "         \
               "Layout reads the cascade and writes none of its inputs: find the write reached from inside "   \
               "a layout job's activation (core/layout/layout_job.h) and take it out of the walk");            \
        css_rule_sheet_written(rule_set_r_->parent_style_sheet);                                                \
                                                                                                               \
        CHECKF(!JS_IsException(rule_set_v_),                                                                    \
               "a CSS rule record's owned slot was published with the FAILURE VALUE of `%s`, so the mint that "  \
               "was supposed to fill it failed. A rule record has NO exception channel and neither has any "     \
               "path that fills one, so this value is not propagated anywhere — it is STORED, and every later "  \
               "read of the field then meets something that is neither the string nor the object the slot is "   \
               "declared to hold, in another function, with nothing pending to say why. If this call site DOES " \
               "have a channel (an attribute getter or setter, whose return reaches the page), the fix is at "   \
               "the site and not here: test the mint and RETURN the exception before publishing. If it does "    \
               "not, this is the allocation wall itself",                                                       \
               #v_);                                                                                            \
        /* A visible effect (core/rendering/visual_update.h), resolved before the write moves the parent.   */ \
        DCHECK(rule_set_r_ != NULL, "a CSS rule record was written through something that is not a CSS rule"); \
        visual_update_document_changed(rule_rec_document(rule_set_r_));                                        \
        cow_record_set((ctx_), (owner_), rule_set_r_, &RULE_REC, &rule_set_r_->field_, rule_set_v_);           \
    } while (0)

/* THE SAME INVARIANT FOR THE OTHER VESSEL — an ELEMENT of one of the record's collections, which is where the
   check above cannot reach. `rule_set` tests the ARRAY and says nothing about what is inside it, and by the
   time an array arrives there the mint has already failed in silence: `rule_list_put` takes ownership
   of whatever it is handed and STORES it, so a failed `JS_NewString` becomes an ELEMENT, the builder then
   freezes the array with the failure value in place, and `rule_set` is handed a perfectly good Array. From
   there the record OUTLIVES THE FRAME exactly as it does above — the COW delta captures it, the runtime marks
   and frees it by its layout — and every later read of the collection meets an exception tag where the string
   the list is declared to hold belongs, in another function, with nothing pending to say why. `container_part`
   and its DCHECK are that reader, and they would report a record whose creator filled it wrong.
   THE STORE'S OWN STATUS IS THE SECOND HALF AND IS THE SAME FAILURE ARRIVING ONE STEP LATER. The publish
   answers -1 when the array cannot be grown, and DISCARDING that answer leaves the collection SHORTER than the
   parse that filled it — a `nameList` missing a `<layer-name>`, or a condition list whose pairs no longer
   pair, which `container_count`'s own even-length assert is the delayed report of. A missing element is a
   WRONG value rather than an absent one, because nothing downstream can tell it from a prelude that declared
   fewer.
   BOTH ARE CHECKs AND THE DISCRIMINATOR IS `rule_set`'s: who owns the exception channel. Every caller of this
   macro stands in an array builder whose own `JS_NewArray` and freeze are already CHECKed for the same reason
   — its result is published by a creator, and the one driver over the creators folds `JS_IsException(rule) ||
   JS_IsUndefined(rule)` into CSS Syntax 3 §8 "CSS stylesheets"'s DROP, so a propagated OOM would be laundered
   into "this rule was invalid CSS". That is check.h's "memory-allocation success", now asked of the elements
   and not only of the array they go into.
   A CALLER THAT HAS A CHANNEL DOES NOT REACH THIS, exactly as above: it tests the mint BEFORE publishing and
   RETURNS the exception. `js_rule_get`'s `conditions` arm is that caller — it mints its list per get straight
   to the page, so it propagates rather than aborting.
   IT IS A MACRO FOR `rule_set`'s REASON: expanded at the site it stamps the mint that failed and `#v_` puts
   that mint's own source text in the reason, where a check inside a function would name one line for every
   caller and hand its reader a remedy with no object. Every operand is used exactly once and both the index
   and the value are bound before they are read, so the mint is evaluated once and the subscript once. */
#define rule_array_set(ctx_, a_, idx_, v_)                                                                     \
    do {                                                                                                       \
        uint32_t rule_array_set_i_ = (idx_);                                                                   \
        JSValue rule_array_set_v_ = (v_);                                                                      \
        int rule_array_set_st_;                                                                                \
                                                                                                               \
        CHECKF(!JS_IsException(rule_array_set_v_),                                                             \
               "element %u of a CSS rule's collection was published with the FAILURE VALUE of `%s`, so the "   \
               "mint that was supposed to fill it failed. NOTHING DOWNSTREAM TESTS AN ELEMENT: the array is "  \
               "frozen with this value inside it and handed to `rule_set`, whose own check is about the "      \
               "ARRAY, so the failure rides the record through every park, resume and serialization and "      \
               "surfaces at a READER as a collection holding something that is not a string. If this call "    \
               "site DOES have a channel (a getter minting a list for the page), the fix is at the site and "  \
               "not here: test the mint and RETURN the exception before publishing. If it does not, this is "  \
               "the allocation wall itself",                                                                   \
               (unsigned)rule_array_set_i_, #v_);                                                              \
        rule_array_set_st_ = rule_list_put((ctx_), (a_), rule_array_set_i_, rule_array_set_v_);         \
        CHECKF(rule_array_set_st_ >= 0,                                                                        \
               "element %u of a CSS rule's collection could not be STORED, so `%s` was minted and then "       \
               "dropped. The array is one element SHORT of the parse that filled it and nothing downstream "   \
               "can tell that from a prelude that declared fewer, which is a wrong collection rather than an " \
               "incomplete one",                                                                               \
               (unsigned)rule_array_set_i_, #v_);                                                              \
    } while (0)

static const CssRuleData *rule_here(JSContext *ctx, JSValueConst v)
{
    const CssRuleData *r = rule_of(v);

    if (!r) {
        JS_ThrowTypeError(ctx, "not a CSSRule");
        return NULL;
    }
    return r;
}

/* Web IDL §3.7.6 "Attributes"' and Web IDL §3.7.7 "Operations"' brand for a member declared on a DERIVED interface's
   prototype — BOTH, because this entry serves the accessors and CSSKeyframesRule's `appendRule`, `deleteRule`
   and `findRule` alike, and the two sections state the same receiver step for the two member kinds. A page
   can read `CSSMediaRule.prototype.media` and apply it to a style rule, and the answer is a TypeError rather
   than a read of a JS_NULL slot. The interface a rule IS is its stored type — see css_rule.h. */
static const CssRuleData *rule_here_typed(JSContext *ctx, JSValueConst v, uint16_t type, const char *iface)
{
    const CssRuleData *r = rule_of(v);

    if (!r || r->type != type) {
        JS_ThrowTypeError(ctx, "a %s member was reached on something that is not a %s", iface, iface);
        return NULL;
    }
    return r;
}

bool css_rule_is(JSValueConst v)
{
    DCHECK(g_rule_class != 0, "a value was asked whether it is a CSSRule before the interface existed");
    return JS_GetOpaque(v, g_rule_class) != NULL;
}

/* IS THIS RULE AN `@import` RULE — the question CSSOM §6.1.2's synchronously replace the rules of a
   CSSStyleSheet step 3 asks of every rule a parse produced. THE PREDICATE IS EXPORTED AND THE NUMBERING IS NOT:
   CSSOM §6.4.2 "The CSSRule Interface"'s type constants are this file's own enum, and a caller comparing
   against a `3` of its own would be a second copy of a table CSSOM §6.4.4 "The CSSImportRule Interface" owns.
   THE BRAND IS ASSERTED, NOT ANSWERED FALSE: the one caller walks a list this file's own build filled, and
   `rule_type_at` asserts the same premise from the other side. */
bool css_rule_is_import(JSValueConst v)
{
    const CssRuleData *r = rule_of(v);

    DCHECK(r != NULL, "CSSOM §6.1.2's step 3 asked whether something that is not a CSS rule is an @import rule "
                      "— the list it walks is one css_rule_build_sheet filled, and nothing else goes into one");
    return r->type == RULE_TYPE_IMPORT;
}

/* ---- CSSOM §6.4's CSS RULE LIST, as INFRA's list operations over an Array ----------------------------------------
*/
/* AN ARRAY'S `length`, which is INFRA's SIZE over one. It is not named for rule lists any more: a `@layer`
   at-rule's `<layer-name>` list is an Array on the record too, and one length reader is what stops the two
   collections growing two implementations that could disagree. */
static uint32_t array_len(JSContext *ctx, JSValueConst list)
{
    JSValue len = JS_GetPropertyStr(ctx, list, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

static void rules_insert_at(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)   /* CONSUMES v */
{
    uint32_t n = array_len(ctx, list), k;

    DCHECK(i <= n, "CSSOM §6.4 inserted a CSS rule at an index past the end of the list");
    for (k = n; k > i; k--)
        rule_list_put(ctx, list, k, JS_GetPropertyUint32(ctx, list, k - 1));
    rule_list_put(ctx, list, i, v);
}

static void rules_remove_at(JSContext *ctx, JSValueConst list, uint32_t i)
{
    uint32_t n = array_len(ctx, list), k;

    DCHECK(i < n, "CSSOM §6.4 removed a CSS rule at an index the list does not have");
    for (k = i + 1; k < n; k++)
        rule_list_put(ctx, list, k - 1, JS_GetPropertyUint32(ctx, list, k));
    JS_SetPropertyStr(ctx, list, "length", JS_NewUint32(ctx, n - 1));
}

/* DOES THIS RULE TYPE HOLD CHILD RULES AT ALL — which decides whether the create allocates a list, whether the
   parse may put a rule inside one, and whether the serialization has children to walk.
   CSSOM §6.4.7 declares `interface CSSPageRule : CSSGroupingRule`, and that is not a formality: an `@page` CONTAINS
   CSS Paged Media §4.3's margin at-rules, so `pageRule.cssRules[0]` is a CSSMarginRule. CSSOM §6.4.8's CSSMarginRule
   is NOT one — its body is a `<declaration-list>` and holds no rules at all, and neither does a
   `<keyframe-block>`'s. */
static bool rule_type_has_child_rules(uint16_t type)
{
    return type == RULE_TYPE_STYLE || type == RULE_TYPE_MEDIA || type == RULE_TYPE_SUPPORTS ||
           type == RULE_TYPE_CONTAINER || type == RULE_TYPE_PAGE || type == RULE_TYPE_KEYFRAMES ||
           type == RULE_TYPE_LAYER_BLOCK || type == RULE_TYPE_STARTING_STYLE || type == RULE_TYPE_SCOPE;
}

/* IS THIS RULE TYPE A CSSOM §6.4.5 GROUPING RULE — "an at-rule that CONTAINS OTHER RULES nested inside itself", plus
   the style rule CSS Nesting made one. It is Web IDL §3.7.6 Attributes' brand check for `cssRules` and
   Web IDL §3.7.7 Operations' for `insertRule` and `deleteRule`, AS CSSGroupingRule DECLARES THEM: a page can reach
   `CSSGroupingRule.prototype.insertRule` and apply it to an `@import` rule, and the answer is a TypeError and
   not an insertion into a list that rule does not have.
   IT IS A NARROWER QUESTION THAN THE ONE ABOVE, and CSS Animations is why. Its CSSKeyframesRule holds child
   rules and is `interface CSSKeyframesRule : CSSRule` — it does not inherit CSSGroupingRule and declares its
   OWN `cssRules`, `appendRule(CSSOMString)` and `deleteRule(CSSOMString)`, whose argument is a keyframe
   SELECTOR where CSSOM §6.4.5's is an index. Answering both questions from one predicate would have put CSSOM §6.4.5's
   index-taking `deleteRule` on a `@keyframes` beside the selector-taking one it really has.
   CSS Cascade 5 §8.1's CSSLayerBlockRule answers YES to BOTH, and that is stated twice over rather than assumed:
   its IDL is `interface CSSLayerBlockRule : CSSGroupingRule`, and CSS Cascade 5 §6.4.4.1 gives the reason behind the
   IDL — "such @layer block rules have the same restrictions and processing as a conditional group rule
   [CSS-CONDITIONAL-3] with a true condition". A CSSConditionRule it is NOT: a layer has no condition, so
   CSS Conditional 3 §7.2's `conditionText` is not on it and this predicate is not that one.
   CSS Transitions 2 §3.3.1's CSSStartingStyleRule answers YES to both for the plainest reason any row here has:
   its IDL is `interface CSSStartingStyleRule : CSSGroupingRule` and CSS Transitions 2 §3.3 says the rule IS one
   in its own words — "The @starting-style rule is a grouping rule." It is not a CSSConditionRule either, and for
   the reason CSS Cascade 5 §8.1's is not: it states no condition, so there is nothing for
   CSS Conditional 3 §7.2's `conditionText` to answer. */
static bool rule_type_is_grouping(uint16_t type)
{
    bool grouping = type == RULE_TYPE_STYLE || type == RULE_TYPE_MEDIA || type == RULE_TYPE_SUPPORTS ||
                    type == RULE_TYPE_CONTAINER || type == RULE_TYPE_PAGE || type == RULE_TYPE_LAYER_BLOCK ||
                    type == RULE_TYPE_STARTING_STYLE || type == RULE_TYPE_SCOPE;

    DCHECK(!grouping || rule_type_has_child_rules(type),
           "a rule type is a CSSOM §6.4.5 grouping rule and yet holds no child rules — CSSGroupingRule is DEFINED as "
           "a rule that contains other rules, so the two tables above have drifted apart");
    return grouping;
}

/* CSSOM §6.4.5's CHILD CSS RULES — the very Array a grouping rule's `cssRules` shares. OWNED. */
static JSValue rule_child_rules(JSContext *ctx, JSValueConst rule)
{
    const CssRuleData *r = rule_of(rule);

    DCHECK(r != NULL, "a rule's child CSS rules were read off something that is not a CSS rule");
    DCHECK(rule_type_has_child_rules(r->type),
           "a rule that holds no child rules was asked for its child CSS rules. An `@import`, an `@namespace`, "
           "an `@font-face`, a CSS Paged Media §4.3 margin at-rule and a `<keyframe-block>` contain no rules at all, "
           "so the "
           "answer is not an empty list — it is that the question does not apply, and every member that could "
           "ask it is brand-checked");
    DCHECK(JS_IsArray(r->child_rules),
           "a CSS rule's child list is not an Array — the create allocates one for every grouping rule before "
           "it is handed to anybody, and nothing replaces it");
    return JS_DupValue(ctx, r->child_rules);
}

/* The receiver of a CSSOM §6.4.5 member, brand-checked against the interface that DECLARES it. */
static const CssRuleData *rule_here_grouping(JSContext *ctx, JSValueConst v)
{
    const CssRuleData *r = rule_of(v);

    if (!r || !rule_type_is_grouping(r->type)) {
        JS_ThrowTypeError(ctx, "a CSSGroupingRule member was reached on something that is not a grouping rule");
        return NULL;
    }
    return r;
}

/* ---- creating a rule --------------------------------------------------------------------------------------- */

/* CSS Fonts 4 §12.2's maps as the reference browser declares them, in the IDL'S OWN DECLARATION ORDER —
   `annotation`, `ornaments`, `stylistic`, `swash`, `characterVariant`, `styleset`. The editors' draft adds a
   seventh, `historicalForms`; Blink's css_font_feature_values_rule.idl at Chrome 155.0.8059.84 does not, and
   recognizes no `@historical-forms` (css_at_rule_id.cc), so neither exists here. The order is the INDEX the
   getters use, so it is stated once; it is the IDL's rather than CSS Fonts 4 §6.9.1's production's, and the
   two differ. Each entry's `kind` is the at-keyword the block is written with (`characterVariant` in the IDL's
   camel case is `character-variant` in CSS's hyphenated one: two spellings of one block).
   OWNED. Every map is minted here and none is minted anywhere else, which is what §12.2's `[SameObject]` IS. */
static const struct { const char *attr; const char *kind; } FEATURE_MAPS[] = {
    { "annotation",       "annotation" },
    { "ornaments",        "ornaments" },
    { "stylistic",        "stylistic" },
    { "swash",            "swash" },
    { "characterVariant", "character-variant" },
    { "styleset",         "styleset" },
};
#define FEATURE_MAPS_N ((unsigned)(sizeof FEATURE_MAPS / sizeof FEATURE_MAPS[0]))

static JSValue feature_maps_array(JSContext *ctx)
{
    JSValue a = JS_NewArray(ctx);
    unsigned i;

    CHECK(!JS_IsException(a), "a `@font-feature-values` rule's map list could not be allocated");
    for (i = 0; i < FEATURE_MAPS_N; i++)
        rule_list_put(ctx, a, i, css_font_feature_values_map_new(ctx, FEATURE_MAPS[i].kind));
    return a;
}

/* The fields EVERY rule has. The record is COMPLETE at JS_SetOpaque — every owned value is placed, including
   the ones this rule type does not use — so a half-built rule cannot exist for a finalizer to meet.
   `proto_slot` picks the interface prototype out of this realm's set. */
static JSValue rule_new(JSContext *ctx, int proto_slot, uint16_t type, JSValueConst parent_style_sheet,
                        JSValueConst parent_rule)
{
    JSValue proto, obj;
    CssRuleData *r;

    DCHECK(g_rule_class != 0, "a CSS rule was built before css_rule_init declared the interfaces");
    proto = realm_value_get(ctx, g_proto_slot[proto_slot]);
    DCHECK(JS_IsObject(proto), "a CSS rule was built in a realm that never ran its prototype install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_rule_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) return obj;
    r = c_alloc_record(sizeof *r);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
    r->type = type;
    r->parent_style_sheet = JS_DupValue(ctx, parent_style_sheet);
    r->parent_rule = JS_DupValue(ctx, parent_rule);
    /* A calloc'd JSValue is not JS_NULL — its tag is whatever zero means — so every field is placed here. */
    r->selector_text = JS_NULL;
    r->block_text = JS_NULL;
    r->style = JS_UNDEFINED;
    /* Only a rule that HAS child CSS rules gets one — an empty Array on an `@import` would read as a list that
       happens to be empty, which is a different fact. */
    r->child_rules = rule_type_has_child_rules(type) ? JS_NewArray(ctx) : JS_NULL;
    CHECK(!JS_IsException(r->child_rules), "a CSS rule's child list could not be allocated");
    r->rule_list = JS_UNDEFINED;
    r->media = JS_NULL;
    r->href = JS_NULL;
    r->layer_name = JS_NULL;
    r->supports_text = JS_NULL;
    r->namespace_uri = JS_NULL;
    r->prefix = JS_NULL;
    r->at_name = JS_NULL;
    r->keyframes_name = JS_NULL;
    r->layer_names = JS_NULL;
    r->property_names = JS_NULL;
    r->property_syntax = JS_NULL;
    r->property_inherits = JS_NULL;
    r->property_initial_value = JS_NULL;
    r->container_conditions = JS_NULL;
    r->font_family = JS_NULL;
    /* Only a `@font-feature-values` gets the six maps — see the record. JS_NULL on every other rule for the
       same reason `child_rules` is JS_NULL on a rule that holds none: an empty Array would read as a rule that
       HAS the attributes and happens to have nothing in them, which is a different fact and is what the
       brand-checked getters exist to tell apart. */
    r->feature_maps = type == RULE_TYPE_FONT_FEATURE_VALUES ? feature_maps_array(ctx) : JS_NULL;
    r->view_transition_navigation = JS_NULL;
    r->view_transition_types = JS_NULL;
    r->view_transition_types_text = JS_NULL;
    r->scope_start = JS_NULL;
    r->scope_end = JS_NULL;
    r->counter_style_name = JS_NULL;
    r->position_try_name = JS_NULL;
    JS_SetOpaque(obj, r);
    return obj;
}

/* A CSSOM §6.4.3 CSSStyleRule over the two texts a parse produced for it. */
static JSValue style_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                              const char *selector_text, const char *block_text)
{
    JSValue obj;
    const CssRuleData *r;

    DCHECK(selector_text != NULL && block_text != NULL,
           "a CSSStyleRule was built without both of the texts it IS — a rule with no selector matches nothing "
           "and a rule with no body is the lossy shape css_rule.h exists to refuse");
    obj = rule_new(ctx, PROTO_STYLE, RULE_TYPE_STYLE, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) return obj;
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, selector_text, JS_NewString(ctx, selector_text));
    rule_set(ctx, obj, block_text, JS_NewString(ctx, block_text));
    return obj;
}

/* A CSS Conditional 3 §7.3 CSSMediaRule over the `@media` rule's own prelude. CSSOM §4.4's "create a MediaList object
   with a string text" is what turns that prelude into the collection, so the rule never holds the page's spelling — it
   holds what the media-query parser accepted, which is what `media.mediaText` and `conditionText` then answer and is
   why `@media aLL {}` reads back as `all`. */
static JSValue media_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                              const char *prelude)
{
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL, "a CSSMediaRule was built with no prelude — `@media {}` has an EMPTY media query "
                            "list, which is the empty string and not the absence of one");
    obj = rule_new(ctx, PROTO_MEDIA, RULE_TYPE_MEDIA, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) return obj;
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, media, media_list_new(ctx, prelude, obj));
    return obj;
}

/* IS THIS RULE'S FEATURE QUERY TRUE — CSS Conditional 3 §6, over the condition the rule stores. Read by
   CSS Conditional 3 §7.4's `matches` and by the author cascade, which are the same question asked for two purposes. IT
   IS RECOMPUTED RATHER THAN CACHED, and that is the `@media` arm's own arrangement one function down: a media rule
   builds its `MediaQuerySet` from stored text at every evaluation too. A cached boolean would be a 17th field on a
   record whose every field is an obligation at the clone, the finalizer, the gc_mark and the COW layout — for a value
   that is a pure function of a string this record already holds and that therefore cannot disagree with itself however
   often it is derived. */
static bool rule_supports_matches(JSContext *ctx, const CssRuleData *r)
{
    const char *text;
    bool matched = false, valid;

    DCHECK(r->type == RULE_TYPE_SUPPORTS,
           "a rule that is not an `@supports` was asked whether its feature query holds");
    DCHECK(JS_IsString(r->supports_text),
           "an `@supports` rule holds no condition text — its prelude IS a `<supports-condition>`, and a rule "
           "whose prelude did not parse as one is never built (CSS Conditional 3 §6: processors must ignore "
           "such a rule, including all of its contents)");
    text = JS_ToCString(ctx, r->supports_text);
    if (!text) return false;
    valid = css_supports_condition(text, strlen(text), &matched);
    JS_FreeCString(ctx, text);
    DCHECK(valid,
           "an `@supports` rule's STORED condition no longer parses as a `<supports-condition>` — the builder "
           "refuses a prelude that does not, and nothing may write this field afterwards (CSS Conditional 3 §7.2's "
           "`conditionText` is readonly), so the two readings of one text have disagreed");
    return valid && matched;
}

/* A CSS Conditional 3 §7.4 CSSSupportsRule over the `@supports` rule's own prelude, which IS the
   `<supports-condition>` CSS Conditional 3 §6 defines. JS_UNDEFINED — the builder's drop — when that prelude matches
   no production of the grammar, which is CSS Conditional 3 §6's own disposal: "Any @supports rule that does not parse
   according to the grammar above ... is invalid. Style sheets must not use such a rule and processors must ignore such
   a rule (including all of its contents)." THE PRELUDE IS STORED AS WRITTEN, unlike `@media`'s, and
   CSS Conditional 3 §7.4 is why: `conditionText` "must return the condition that was specified, WITHOUT ANY LOGICAL
   SIMPLIFICATIONS, so that the returned condition will evaluate to the same result as the specified condition in any
   conformant implementation ... including implementations that implement future extensions allowed by the
   <general-enclosed> extensibility mechanism". A round trip through this engine's parse would drop precisely what
   `<general-enclosed>` exists to carry — the constructs THIS build does not understand and a future one will — so
   there is nothing to canonicalise it through. CSS Conditional 3 §7.3's is the opposite instruction ("must return the
   value of media.mediaText"), which is why the two conditional rules store their conditions differently. */
static JSValue supports_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                 const char *prelude)
{
    JSValue obj;
    const CssRuleData *r;
    bool matched = false;

    DCHECK(prelude != NULL, "a CSSSupportsRule was built with no prelude — `@supports {}` has an EMPTY "
                            "condition, which matches no production of CSS Conditional 3 §6's grammar and is a DROP, "
                            "and the "
                            "absence of one is a parse that never reported the prelude at all");
    if (!css_supports_condition(prelude, strlen(prelude), &matched)) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_SUPPORTS, RULE_TYPE_SUPPORTS, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) return obj;
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, supports_text, JS_NewString(ctx, prelude));
    return obj;
}

/* THE CONDITIONS AN `@container` AT-RULE DECLARES, as the record's own FLAT Array — `[name0, query0, name1, query1,
   …]`, frozen. IT IS FLAT AND NOT AN ARRAY OF `{name, query}` OBJECTS, WHICH LOOKS LIKE THE IDL VALUE AND IS NOT ONE.
   CSS Conditional 5 §9.1's `conditions` is a `FrozenArray<CSSContainerCondition>` and is NOT `[SameObject]`, and its
   algorithm says what that means in full: "Let result be an empty list … Append dict to result. Return result" — a NEW
   list of NEW dictionary objects on every get. Storing the IDL value and handing the same one back would make
   `rule.conditions === rule.conditions` answer true where the platform answers false, and — worse — would let a page
   write `rule.conditions[0].name` into the rule's own record, because Web IDL §3.2.27's freeze is
   `SetIntegrityLevel(array, "frozen")` on the ARRAY and says nothing about the dictionaries inside it. So the record
   holds the FACTS and the one member that returns dictionaries mints them, which is also why the three readers that do
   NOT return dictionaries (`containerName`, `containerQuery`, CSS Conditional 3 §7.2's `conditionText`) read the pairs
   directly rather than through a list they would only take apart again. The freeze is still applied here, for the
   reason `layer_names_array` gives one level up: it is the record's value and nothing in this build may write it. */
static JSValue container_conditions_array(JSContext *ctx, const CssContainerConditions *c)
{
    JSValue a = JS_NewArray(ctx);
    unsigned i;

    CHECK(!JS_IsException(a), "cssom: an `@container` rule's condition list could not be allocated");
    for (i = 0; i < c->n; i++) {
        DCHECK(c->v[i].name != NULL && c->v[i].query != NULL,
               "an `@container` rule's parsed conditions hold a NULL where CSS Conditional 5 §9.1's `name` or `query` "
               "belongs — "
               "the one parser writes the EMPTY STRING for a term the condition omits, which is "
               "CSS Conditional 5 §9.1's own "
               "answer and a different fact from an absent one");
        rule_array_set(ctx, a, 2 * i, JS_NewString(ctx, c->v[i].name));
        rule_array_set(ctx, a, 2 * i + 1, JS_NewString(ctx, c->v[i].query));
    }
    CHECK(idl_freeze_array(ctx, a) == 0, "cssom: an `@container` rule's condition list could not be frozen");
    return a;
}

/* A CSS Conditional 5 §9.1 CSSContainerRule over the `@container` at-rule's own prelude, which IS
   CSS Conditional 5 §5.4's `<container-condition>#`. JS_UNDEFINED — the builder's drop — when that prelude matches no
   production, which is CSS Syntax 3 §8 "CSS stylesheets"'s disposal for an at-rule "invalid according to its grammar":
   discard the rule, contents included, exactly as `@supports display:flex {}` is discarded one function up. */
static JSValue container_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                  const char *prelude)
{
    CssContainerConditions conds = { NULL, 0 };
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL,
           "a CSSContainerRule was built with no prelude — `@container {}` has an EMPTY one, which "
           "CSS Conditional 5 §5.4's `!` "
           "refuses and which is therefore a DROP, and the ABSENCE of one is a parse that never reported the "
           "prelude at all");
    if (!css_prelude_container_conditions(prelude, strlen(prelude), &conds)) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_CONTAINER, RULE_TYPE_CONTAINER, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { css_container_conditions_free(&conds); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, container_conditions, container_conditions_array(ctx, &conds));
    css_container_conditions_free(&conds);
    return obj;
}

/* A CSSOM §6.4.4 CSSImportRule over the `@import` at-rule's own prelude. CSS Cascade 5 §2's grammar decides every one
   of its four texts, and a prelude that does not MATCH that grammar is not an `@import` at all — CSS Syntax drops an
   at-rule whose grammar failed, which is JS_UNDEFINED here and the same answer lexbor gives for a `@media` it could
   not parse. The `media` is a CSSOM §4.4 MediaList over the query-list tail for the reason CSS Conditional 3 §7.3's
   is: CSSOM §6.4.4 says `media` returns the associated sheet's media list, and CSS Cascade 5 §2 says that sheet's
   media list IS the one the at-rule declared. */
static JSValue import_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                               const char *prelude)
{
    CssImportPrelude p;
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL, "a CSSImportRule was built with no prelude");
    if (!css_prelude_import(prelude, strlen(prelude), &p)) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_IMPORT, RULE_TYPE_IMPORT, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { css_import_prelude_free(&p); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, href, JS_NewString(ctx, p.href));
    if (p.layer_name) rule_set(ctx, obj, layer_name, JS_NewString(ctx, p.layer_name));
    if (p.supports_text) {
        rule_set(ctx, obj, supports_text, JS_NewString(ctx, p.supports_text));
    }
    rule_set(ctx, obj, media, media_list_new(ctx, p.media_text, obj));
    css_import_prelude_free(&p);
    return obj;
}

/* A CSSOM §6.4.9 CSSNamespaceRule. Same shape and the same reason for dropping: CSS Namespaces §2's production is
   `<namespace-prefix>? [ <string> | <url> ]` and nothing else is an `@namespace` rule. Lexbor accepts ANY
   prelude for this at-rule (it consumes tokens to the `;` and keeps only the offsets), so this grammar is the
   only thing between `@namespace a b c;` and a rule in `cssRules` that no browser has. */
static JSValue namespace_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                  const char *prelude)
{
    char *prefix = NULL, *uri = NULL;
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL, "a CSSNamespaceRule was built with no prelude");
    if (!css_prelude_namespace(prelude, strlen(prelude), &prefix, &uri)) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_NAMESPACE, RULE_TYPE_NAMESPACE, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { free(prefix); free(uri); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, prefix, JS_NewString(ctx, prefix));
    rule_set(ctx, obj, namespace_uri, JS_NewString(ctx, uri));
    free(prefix);
    free(uri);
    return obj;
}

/* A CSS Fonts 5 §9.1 CSSFontFaceRule over the DESCRIPTORS its block declares. They are kept in `block_text`,
   which is where a style rule's declarations are kept and is read through the same two entries — so
   `rule.style` is a CSSOM §6.6 declaration block over the rule's own storage, and CSS Fonts' CSSFontFaceDescriptors
   is a different PROTOTYPE over that identical record rather than a second place the descriptors live. */
static JSValue font_face_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                  const char *block_text)
{
    JSValue obj;
    const CssRuleData *r;
    char *decls;

    DCHECK(block_text != NULL,
           "a CSSFontFaceRule was built with no descriptor text — `@font-face {}` declares NOTHING, which is "
           "the empty string, and the absence of one is a parse that did not report the block at all");
    obj = rule_new(ctx, PROTO_FONT_FACE, RULE_TYPE_FONT_FACE, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) return obj;
    r = JS_GetOpaque(obj, g_rule_class);
    /* THE FIRST OF THE TWO MOMENTS A RESTRICTED BLOCK'S TEXT IS DECIDED, and the same call `@page`, a margin
       at-rule and a keyframe block make about themselves. What it buys here is css-fonts-4 §4.2's descriptor
       grammar: `@font-face { font-family: a, b }` declares nothing, because §4.2's `Value:` line is one
       `<font-family-name>` with no `#`. Storing the raw text instead would leave the parse answering the
       PROPERTY's grammar while `css_rule_set_block_text` answered the descriptor's, which is a block whose
       `cssText` disagrees with itself depending on whether a page has written to it. */
    decls = cssom_serialize_declarations(block_text, strlen(block_text), CSSOM_BLOCK_FONT_FACE);
    rule_set(ctx, obj, block_text, JS_NewString(ctx, decls ? decls : ""));
    free(decls);
    return obj;
}

/* CSS Fonts 4 §12.2's CSSFontFeatureValuesRule over CSS Fonts 4 §6.9.1's prelude. JS_UNDEFINED — a DROPPED
   rule — for a prelude outside `<font-family-name>#`, which is §6.9.1's own sentence and not this builder's
   caution: "If syntax errors occur within the <font-family-name> list, the entire rule @font-feature-values
   rule is invalid and must be ignored."
   THE SIX MAPS ARRIVE EMPTY AND ARE FILLED BY `rule_built`'s CONSUME ARM, one child at a time, because
   §6.9.1's feature value blocks are reported to this builder as CHILD AT-RULES and a child arrives AFTER its
   parent. That is why the block's declarations are not read here: at this moment the rule's own block has been
   serialized (it holds the `font-display` descriptor and nothing else) and none of its children has been seen. */
static JSValue font_feature_values_rule_new(JSContext *ctx, JSValueConst parent_style_sheet,
                                            JSValueConst parent_rule, const char *prelude)
{
    char *family;
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL, "a `@font-feature-values` rule was built with no prelude — cssom_parse_rules reports "
                            "the empty string for an at-rule that declares none, which is a prelude outside "
                            "CSS Fonts 4 §6.9.1's `#` and not the absence of one");
    family = css_font_family_name_list_value(prelude ? prelude : "");
    if (!family) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_FONT_FEATURE_VALUES, RULE_TYPE_FONT_FEATURE_VALUES, parent_style_sheet,
                   parent_rule);
    if (JS_IsException(obj)) { free(family); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, font_family, JS_NewString(ctx, family));
    free(family);
    return obj;
}

/* CSS Fonts 4 §6.9.1's feature value declarations of ONE child block, into the rule's own map for it. Answers
   false for a child that is not one of the six, which is §6.9.1's own arm — "an unknown at-rule within a
   @font-feature-values block (not using one of the predefined list of allowed at-keywords) makes that at-rule
   invalid and ignored, but does not invalidate the @font-feature-values rule" — and is the whole of why this
   returns a bool rather than being void: a `false` is a DROPPED child and a `true` is a consumed one, and
   `rule_built` has to tell them apart to know it has no rule object to push. */
static bool rule_consume_feature_block(JSContext *ctx, JSValueConst rule, const char *at_name,
                                       const char *block)
{
    const CssRuleData *r = rule_of(rule);
    unsigned i;

    DCHECK(r != NULL && r->type == RULE_TYPE_FONT_FEATURE_VALUES,
           "a feature value block was consumed into something that is not a `@font-feature-values` rule");
    if (!r || !at_name) return false;
    for (i = 0; i < FEATURE_MAPS_N; i++) {
        JSValue map;

        if (strcmp(FEATURE_MAPS[i].kind, at_name) != 0) continue;
        DCHECK(JS_IsArray(r->feature_maps),
               "a `@font-feature-values` rule holds no map list — rule_new mints one for every rule of this "
               "type before it is handed to anybody, and nothing replaces it");
        map = JS_GetPropertyUint32(ctx, r->feature_maps, i);
        css_font_feature_values_map_fill(ctx, map, block);
        JS_FreeValue(ctx, map);
        return true;
    }
    /* THE TWO PREDICATES AGREE OR ONE OF THEM IS WRONG. `css_font_feature_value_at_rule` is the membership
       question this file already asks one arm below, and the table above is the same six names in the IDL's
       order; a name that passes that predicate and matches no row here would be a block with no map to fill,
       which is the one way this walk can silently lose every value of a whole block. */
    DCHECK(!css_font_feature_value_at_rule(at_name),
           "CSS Fonts 4 §6.9.1's membership predicate recognised a feature value block that this file's map "
           "table has no row for. The two are the same six names read from the same section — the predicate "
           "in the production's order and the table in CSS Fonts 4 §12.2's attribute order — so a name in one "
           "and not the other means a row was added to one of them alone");
    return false;
}

/* WHICH RULE'S BLOCK THIS RULE'S DECLARATIONS ARE — the one statement of it, read by the three creators whose
   bodies are restricted and by CSSOM §6.6.1's write path, so a rule type cannot be filtered at the parse and left
   unfiltered at a `setProperty` (or the reverse), which is a `length` that disagrees with its own `cssText`.
   A rule with NO declaration block at all never reaches this: `css_rule_set_block_text` asserts which five
   types have one, and each creator calls it about itself. */
static CssomBlockContext rule_block_context(uint16_t type)
{
    if (type == RULE_TYPE_PAGE) return CSSOM_BLOCK_PAGE;
    if (type == RULE_TYPE_MARGIN) return CSSOM_BLOCK_MARGIN;
    if (type == RULE_TYPE_KEYFRAME) return CSSOM_BLOCK_KEYFRAME;
    /* css-fonts-4 §4.1 "The @font-face rule"'s body declares DESCRIPTORS, which is a fact about the GRAMMAR a
       name takes there rather than (yet) about which names it may hold — core/css/css_style_declaration.h
       states the split and carries the membership half as a named residual. Naming it here is what makes the
       PARSE and the WRITE agree: `css_rule_set_block_text` below re-serializes through this same answer. */
    if (type == RULE_TYPE_FONT_FACE) return CSSOM_BLOCK_FONT_FACE;
    if (type == RULE_TYPE_POSITION_TRY) return CSSOM_BLOCK_POSITION_TRY;
    DCHECK(type == RULE_TYPE_STYLE,
           "a rule type that has no declaration block was asked which restriction its block carries — CSSOM §6.4.3's "
           "CSSStyleRule is the one whose block is unrestricted, and every other rule with a block is named above");
    return CSSOM_BLOCK_UNRESTRICTED;
}

/* A CSSOM §6.4.7 CSSPageRule over the `@page` at-rule's prelude and its page descriptors. Both halves are grammars
   this file does not own: CSS Paged Media §4.3's `<page-selector-list>` is parsed and canonicalised by
   core/css/css_at_rule_prelude.h (a prelude whose grammar FAILS is not an `@page` rule at all — CSS Syntax drops it,
   which is JS_UNDEFINED here and the same answer `@namespace a b c;` gets), and CSS Paged Media §4.3's restriction on
   WHICH declarations a page context holds is applied by core/css/css_style_declaration.h before the text is stored, so
   every reader of the block sees the declarations the rule really has. The child list an `@page` gets from `rule_new`
   is where its margin at-rules go. */
static JSValue page_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                             const char *prelude, const char *block_text)
{
    char *selectors, *decls;
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL && block_text != NULL,
           "a CSSPageRule was built without both of the texts it IS — `@page {}` has an EMPTY page selector "
           "list and declares NOTHING, which are two empty strings and not two absences");
    selectors = css_prelude_page_selectors(prelude, strlen(prelude));
    if (!selectors) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_PAGE, RULE_TYPE_PAGE, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { free(selectors); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, selector_text, JS_NewString(ctx, selectors));
    free(selectors);
    decls = cssom_serialize_declarations(block_text, strlen(block_text), CSSOM_BLOCK_PAGE);
    rule_set(ctx, obj, block_text, JS_NewString(ctx, decls ? decls : ""));
    free(decls);
    return obj;
}

/* A CSSOM §6.4.8 CSSMarginRule. `name` is the at-keyword with no `@`, which the parse has already ASCII-lowercased
   (an at-keyword is case-insensitive, so `@TOP-LEFT` is `@top-left`), and the body is a `<declaration-list>`
   of page-margin properties — the margin context's own list, which is not the page context's. */
static JSValue margin_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                               const char *name, const char *block_text)
{
    char *decls;
    JSValue obj;
    const CssRuleData *r;

    DCHECK(name != NULL && css_page_margin_at_rule(name),
           "a CSSMarginRule was built for an at-rule that is not one of CSS Paged Media §4.3's sixteen margin "
           "at-rules — the builder decides that from the name before it gets here, because outside an `@page` "
           "the very same name is an unknown at-rule that CSS Syntax drops");
    DCHECK(block_text != NULL,
           "a CSSMarginRule was built with no declaration text — `@top-left {}` declares NOTHING, which is the "
           "empty string, and the absence of one is a parse that did not report the block at all");
    obj = rule_new(ctx, PROTO_MARGIN, RULE_TYPE_MARGIN, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) return obj;
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, at_name, JS_NewString(ctx, name));
    decls = cssom_serialize_declarations(block_text, strlen(block_text), CSSOM_BLOCK_MARGIN);
    rule_set(ctx, obj, block_text, JS_NewString(ctx, decls ? decls : ""));
    free(decls);
    return obj;
}

/* A CSS Anchor Positioning 1 §8.1 CSSPositionTryRule over §6.4's prelude and body. A prelude that is not one
   <dashed-ident> fails the grammar and the rule is dropped. The body is restricted to the accepted
   @position-try properties here, the first of the two moments a restricted block's text is decided. */
static JSValue position_try_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                     const char *prelude, const char *block_text)
{
    char *name, *decls;
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL && block_text != NULL,
           "a CSSPositionTryRule was built without its prelude or its body; `@position-try --a {}` has an empty "
           "body, which is the empty string");
    name = css_prelude_position_try_name(prelude, strlen(prelude));
    if (!name) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_POSITION_TRY, RULE_TYPE_POSITION_TRY, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { free(name); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, position_try_name, JS_NewString(ctx, name));
    free(name);
    decls = cssom_serialize_declarations(block_text, strlen(block_text), CSSOM_BLOCK_POSITION_TRY);
    rule_set(ctx, obj, block_text, JS_NewString(ctx, decls ? decls : ""));
    free(decls);
    return obj;
}

/* THE PREFIXED SPELLINGS OF AT-RULES THIS BUILD ALREADY HAS — CSS Compatibility Standard §3.1 "CSS At-rules", ENTIRE:
 * "The following -webkit- vendor prefixed at-rules must be supported as aliases of the corresponding unprefixed
 * at-rules", over a table whose every row is transcribed below. It has ONE row today, and that is the table's own
 * state and not a subset chosen here: a row is added when that section adds one.
 *
 * AN ALIAS IS A SECOND SPELLING OF ONE RULE, NOT A SECOND RULE. CSS Compatibility Standard §3.1 aliases the
 * AT-KEYWORD, so everything downstream of the name is the unprefixed rule's: the same `<keyframes-name>` grammar (so
 * `@-webkit-keyframes none {}` is dropped exactly as `@keyframes none {}` is), the same CSS Animations §6.3
 * CSSKeyframesRule interface and prototype, the same CSSOM §6.4.2 `type` of 7, the same body. That is why this is a
 * NAME RESOLUTION in front of the builder's dispatch rather than an arm inside it — an arm would be a second creator
 * able to disagree with the first about any of those, and the disagreement would be invisible.
 *
 * WHAT THE ALIAS DOES CHANGE IS THE SERIALIZATION, AND THE SPEC IS SILENT THERE. CSSOM §6.4 "CSS Rules"'s
 * serialize-a-CSS-rule CSSKeyframesRule arm opens with "The literal string "@keyframes ", followed by a single SPACE"
 * — an arm written before CSS Compatibility Standard §3.1 existed and which does not mention the second spelling. Both
 * readings are defensible from the text alone, so the question is settled by MEASUREMENT: real Chrome 148.0.7778.167
 * answers `@-webkit-keyframes spin { \n 0% { … }\n}` for a rule written with the prefix and `@keyframes …` for one
 * written without, off one CSSKeyframesRule interface with `type` 7 in both cases. So the rule carries the AT-KEYWORD
 * IT WAS WRITTEN WITH and the arm emits that, which is also the only reading under which `cssText` re-parses to the
 * rule it came from.
 *
 * THE TABLE IS ASSERTED AGAINST ITS OWN SECTION on every lookup, because a row is a claim about
 * CSS Compatibility Standard §3.1 and a wrong one reads exactly like a right one: CSS Compatibility Standard §3.1's
 * table is "-webkit- prefixed at-rule alias" against "the CORRESPONDING unprefixed at-rule", so the two names in a row
 * are one at-keyword with and without the prefix, and a row that is not is a row nobody read that section for. */
static const struct { const char *prefixed; const char *unprefixed; } AT_RULE_ALIASES[] = {
    { "-webkit-keyframes", "keyframes" },
};

/* The unprefixed at-keyword CSS Compatibility Standard §3.1 aliases `name` onto, or NULL when it aliases none. `name`
   is the at-keyword with no `@`, ASCII-lowercased by the parse — which is what makes `@-WEBKIT-KEYFRAMES` this row
   too. */
static const char *at_rule_alias(const char *name)
{
    static const char PREFIX[] = "-webkit-";
    const size_t plen = sizeof PREFIX - 1;
    unsigned i;

    DCHECK(name != NULL, "an at-keyword was looked up in CSS Compatibility §3.1's alias table with no name");
    for (i = 0; i < sizeof AT_RULE_ALIASES / sizeof AT_RULE_ALIASES[0]; i++) {
        DCHECK(strncmp(AT_RULE_ALIASES[i].prefixed, PREFIX, plen) == 0 &&
               strcmp(AT_RULE_ALIASES[i].prefixed + plen, AT_RULE_ALIASES[i].unprefixed) == 0,
               "a row of CSS Compatibility Standard §3.1 \"CSS At-rules\"'s alias table pairs two at-keywords "
               "that are not one name with and without the `-webkit-` prefix. CSS Compatibility Standard §3.1 aliases "
               "a PREFIXED at-rule "
               "onto THE CORRESPONDING UNPREFIXED one, so a row spelling anything else is a row that was "
               "written from memory rather than read from that section, and it would silently reroute a "
               "page's rule to an interface the standard never named");
        if (strcmp(AT_RULE_ALIASES[i].prefixed, name) == 0) return AT_RULE_ALIASES[i].unprefixed;
    }
    return NULL;
}

/* A CSS Animations §6.3 CSSKeyframesRule over the `@keyframes` at-rule's prelude. That prelude is
   CSS Animations 1 §3's `<keyframes-name>`, a grammar this file does not own (core/css/css_at_rule_prelude.h) and one
   whose failure is not a rule at all: `@keyframes none {}` and `@keyframes {}` are at-rules whose grammar failed,
   which CSS Syntax drops and which is JS_UNDEFINED here, the same answer `@namespace a b c;` gets. THE NAME IS STORED
   RAW, not serialized. CSS Animations 1 §6.3.2's `name` returns what the author wrote (`@keyframes "foo"` is the name
   `foo`, and CSS Animations 1 §6.3.2's setter stores whatever it is given), while CSSOM §6.4's CSSKeyframesRule arm
   decides per read whether that name serializes as an identifier or as a string — two answers off one storage, which
   is why the storage is the one the attribute returns. `at_keyword` IS THE SPELLING THE PAGE WROTE — `keyframes`, or
   one CSS Compatibility Standard §3.1 "CSS At-rules" aliases onto it — and it is stored because it is the ONE thing
   the two spellings do not share: the interface, the prototype, the CSSOM §6.4.2 `type`, the `<keyframes-name>`
   grammar and the body are the same rule, and only the at-keyword the serialization emits differs. See the alias table
   above for the measurement that says so. The child list `rule_new` gives it is where its `<keyframe-block>`s go. */
static JSValue keyframes_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                  const char *at_keyword, const char *prelude)
{
    char *name;
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL, "a CSSKeyframesRule was built with no prelude — `<keyframes-name>` is REQUIRED by "
                            "CSS Animations 1 §3's grammar, so an empty prelude is a rule that does not match it "
                            "rather than a "
                            "rule with an empty name");
    DCHECK(at_keyword != NULL &&
               (strcmp(at_keyword, "keyframes") == 0 ||
                (at_rule_alias(at_keyword) != NULL &&
                 strcmp(at_rule_alias(at_keyword), "keyframes") == 0)),
           "a CSS Animations §6.3 CSSKeyframesRule was built for an at-keyword that is neither `@keyframes` "
           "nor one CSS Compatibility Standard §3.1 \"CSS At-rules\" aliases onto it. CSS Compatibility Standard §3.1 "
           "aliases a prefixed "
           "spelling onto an EXISTING at-rule, so a row whose target is some other rule builds an object of "
           "the WRONG KIND wearing this interface's prototype — and the tell would be `cssText`, which would "
           "then emit an at-keyword that does not re-parse to the rule it came from");
    name = css_prelude_keyframes_name(prelude, strlen(prelude));
    if (!name) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_KEYFRAMES, RULE_TYPE_KEYFRAMES, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { free(name); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, keyframes_name, JS_NewString(ctx, name));
    rule_set(ctx, obj, at_name, JS_NewString(ctx, at_keyword));
    free(name);
    return obj;
}

/* A CSS Animations §6.2 CSSKeyframeRule — one `<keyframe-block>`. Its prelude is CSS Animations 1 §3's
   `<keyframe-selector>#`, canonicalised to CSS Animations 1 §6.2.2's comma-separated percentages by
   core/css/css_at_rule_prelude.h, and its body is a `<declaration-list>` restricted by CSS Animations 1 §3's own
   sentence (core/css/css_keyframes.h), applied here so that every reader of the block sees the declarations the rule
   really has. The prelude is kept in `selector_text` because that is what it IS: CSS Animations 1 §6.2.2 calls it "the
   keyframe selector", and the field already carries CSSOM §6.4.3's selector list and §6.4.7's page selector list for
   the same reason — it is the rule's prelude in the canonical form the getter must answer. */
static JSValue keyframe_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                 const char *prelude, const char *block_text)
{
    char *keys, *decls;
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL && block_text != NULL,
           "a CSSKeyframeRule was built without both of the texts it IS — `0% {}` declares NOTHING, which is "
           "the empty string, and a block with NO prelude matches no `<keyframe-selector>#`");
    keys = css_prelude_keyframe_selectors(prelude, strlen(prelude));
    if (!keys) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_KEYFRAME, RULE_TYPE_KEYFRAME, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { free(keys); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, selector_text, JS_NewString(ctx, keys));
    free(keys);
    decls = cssom_serialize_declarations(block_text, strlen(block_text), CSSOM_BLOCK_KEYFRAME);
    rule_set(ctx, obj, block_text, JS_NewString(ctx, decls ? decls : ""));
    free(decls);
    return obj;
}

/* THE `<layer-name>`s AN `@layer` AT-RULE DECLARES, as the frozen Array both interfaces answer from. The freeze is
   Web IDL §3.2.27's create-a-frozen-array ("perform SetIntegrityLevel(array, "frozen")") and it is applied HERE, once,
   because CSS Cascade 5 §8.2 types `nameList` a `FrozenArray<CSSOMString>` and Web IDL §2.13.35 makes that type's
   values REFERENCES to a frozen object — so the frozen array is the value the record holds, which is also what makes
   `rule.nameList === rule.nameList` answer the way a reference does. */
static JSValue layer_names_array(JSContext *ctx, const CssLayerNames *names)
{
    JSValue a = JS_NewArray(ctx);
    unsigned i;

    CHECK(!JS_IsException(a), "cssom: an `@layer` rule's layer name list could not be allocated");
    for (i = 0; i < names->n; i++) {
        DCHECK(names->v[i] != NULL,
               "an `@layer` rule's parsed name list holds nothing where a `<layer-name>` belongs — the one "
               "parser appends a serialized name per entry and asserts that it is non-empty");
        rule_array_set(ctx, a, i, JS_NewString(ctx, names->v[i]));
    }
    CHECK(idl_freeze_array(ctx, a) == 0, "cssom: an `@layer` rule's layer name list could not be frozen");
    return a;
}

/* A CSS Cascade 5 §8.1 CSSLayerBlockRule over the `@layer` BLOCK at-rule's prelude. CSS Cascade 5 §6.4.4.1's grammar
   is `@layer <layer-name>? { <rule-list> }` — AT MOST ONE name — so a prelude carrying a list is an at-rule whose
   grammar failed, which CSS Syntax drops and which is JS_UNDEFINED here, the same answer `@keyframes none {}` gets.
   The EMPTY list is the other outcome and it IS a rule: CSS Cascade 5 §6.4.2.1's anonymous layer, whose `name`
   CSS Cascade 5 §8.1 states as the empty string and whose every occurrence is a layer of its own ("multiple unnamed
   layer rules place their styles into separate layers, as each occurrence is referencing a distinct anonymous layer
   name"). The child list `rule_new` gives it is where the layer's rules go. */
static JSValue layer_block_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                    const char *prelude)
{
    CssLayerNames names = { NULL, 0 };
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL,
           "a CSSLayerBlockRule was built with no prelude — `@layer { }` declares the ANONYMOUS layer, which is "
           "an EMPTY `<layer-name>?` and not the absence of a prelude");
    if (!css_prelude_layer_names(prelude, strlen(prelude), &names)) return JS_UNDEFINED;
    if (names.n > 1) { css_layer_names_free(&names); return JS_UNDEFINED; }
    obj = rule_new(ctx, PROTO_LAYER_BLOCK, RULE_TYPE_LAYER_BLOCK, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { css_layer_names_free(&names); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, layer_names, layer_names_array(ctx, &names));
    css_layer_names_free(&names);
    return obj;
}

/* A CSS Cascade 5 §8.2 CSSLayerStatementRule over the `@layer` STATEMENT at-rule's prelude. CSS Cascade 5 §6.4.4.2's
   grammar is `@layer <layer-name>#;` — ONE OR MORE names, "unlike the block syntax, multiple comma-separated layer
   names can be provided in this syntax, declaring each of the layers in the order specified" — so the `#` multiplier
   has no zero-length arm and `@layer ;` is an at-rule whose grammar failed. That is the ONE thing this creator and the
   block's disagree about, which is why they share the grammar and not the multiplicity. It gets NO child list: a
   statement at-rule has no block at all, so it contains no rules and its `cssRules` is not merely empty but absent —
   CSS Cascade 5 §8.2 declares `interface CSSLayerStatementRule : CSSRule`. */
static JSValue layer_statement_rule_new(JSContext *ctx, JSValueConst parent_style_sheet,
                                        JSValueConst parent_rule, const char *prelude)
{
    CssLayerNames names = { NULL, 0 };
    JSValue obj;
    const CssRuleData *r;

    DCHECK(prelude != NULL, "a CSSLayerStatementRule was built with no prelude");
    if (!css_prelude_layer_names(prelude, strlen(prelude), &names)) return JS_UNDEFINED;
    if (names.n == 0) { css_layer_names_free(&names); return JS_UNDEFINED; }
    obj = rule_new(ctx, PROTO_LAYER_STATEMENT, RULE_TYPE_LAYER_STATEMENT, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { css_layer_names_free(&names); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, layer_names, layer_names_array(ctx, &names));
    css_layer_names_free(&names);
    return obj;
}

/* A CSS Transitions 2 §3.3.1 "The CSSStartingStyleRule interface" CSSStartingStyleRule over the `@starting-style`
   at-rule. THAT SECTION IS THE WHOLE INTERFACE AND IT DECLARES NOT ONE MEMBER — it is one sentence ("The
   CSSStartingStyleRule interface represents a @starting-style rule.") above `[Exposed=Window] interface
   CSSStartingStyleRule : CSSGroupingRule { };` — so this creator stores NOTHING and takes no text: there is no
   prelude, no condition and no name for a member to answer from. Everything a page can read off one of these rules
   is CSSOM §6.4.5's (`cssRules`, `insertRule`, `deleteRule`) or CSSOM §6.4.2's (`cssText`, `parentRule`,
   `parentStyleSheet`, `type`), reached through the prototype chain rather than through a field here.
   SO THE RULE IS COMPLETE AND NOT A SHAPE AWAITING A SECOND DIFF, which is the one question §NO STUBS asks of an
   interface object that exists: the algorithms that write this interface's observables are the grouping rule's and
   CSSOM §6.4's serialize a CSS rule, and both are built — there is no member deferred and none to defer. The child
   list `rule_new` gives it is where the style rules inside it go. */
static JSValue starting_style_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule)
{
    return rule_new(ctx, PROTO_STARTING_STYLE, RULE_TYPE_STARTING_STYLE, parent_style_sheet, parent_rule);
}

/* CSS View Transitions 2 §8.3.3's `types` value: the declared types as a frozen Array, the value a Web IDL
   `FrozenArray<CSSOMString>` is. */
static JSValue view_transition_types_array(JSContext *ctx, const CssViewTransitionTypes *types)
{
    JSValue a = JS_NewArray(ctx);
    unsigned i;

    CHECK(!JS_IsException(a), "cssom: an `@view-transition` rule's types list could not be allocated");
    for (i = 0; i < types->n; i++) rule_array_set(ctx, a, i, JS_NewString(ctx, types->v[i]));
    CHECK(idl_freeze_array(ctx, a) == 0, "cssom: an `@view-transition` rule's types list could not be frozen");
    return a;
}

/* A CSS View Transitions 2 §8.3.3 CSSViewTransitionRule over the `@view-transition` body, which the parse
   serialized under CSSOM_BLOCK_VIEW_TRANSITION, so `block_text` holds only valid declarations of
   CSS View Transitions 2 §8.3.1's two descriptors. The interface has no `style`, so, as for CSSPropertyRule,
   each descriptor is read once into the field its attribute answers from, and nothing in the body can make
   the rule invalid. */
static JSValue view_transition_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                        const char *block_text)
{
    CssViewTransitionTypes types = { NULL, 0 };
    size_t bl = strlen(block_text);
    char *navigation = cssom_declared_descriptor_value(block_text, bl, "navigation", CSSOM_BLOCK_VIEW_TRANSITION);
    char *types_text = cssom_declared_descriptor_value(block_text, bl, "types", CSSOM_BLOCK_VIEW_TRANSITION);
    JSValue obj;
    bool parsed = true;

    if (types_text) parsed = css_view_transition_types(types_text, strlen(types_text), &types);
    DCHECK(parsed, "an `@view-transition` rule's stored `types` value is not its own grammar's serialization — the "
                   "block collected it through that grammar, so the re-parse of what it wrote must match");
    obj = rule_new(ctx, PROTO_VIEW_TRANSITION, RULE_TYPE_VIEW_TRANSITION, parent_style_sheet, parent_rule);
    if (!JS_IsException(obj)) {
        rule_set(ctx, obj, view_transition_navigation, navigation ? JS_NewString(ctx, navigation) : JS_NULL);
        rule_set(ctx, obj, view_transition_types_text, types_text ? JS_NewString(ctx, types_text) : JS_NULL);
        rule_set(ctx, obj, view_transition_types, view_transition_types_array(ctx, &types));
    }
    css_view_transition_types_free(&types);
    free(navigation);
    free(types_text);
    return obj;
}

static JSValue counter_style_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                      const char *prelude, const char *block_text);

/* THE `<custom-property-name>`s AN `@property` AT-RULE DECLARES, as the Array the record holds. It is an Array
   for the reason every other collection on this record is one — it has to park to the IDB cold tier and fork per
   flow, which a malloc'd list of pointers cannot (css_rule.h). It is NOT frozen the way CSS Cascade 5 §8.2's
   `nameList` is: the freeze there is Web IDL §2.13.35's, which belongs to a `FrozenArray<T>` VALUE a page
   holds, and CSS Properties and Values API 1 §6.1 hands no list to a page at all. */
static JSValue property_names_array(JSContext *ctx, const CssPropertyNames *names)
{
    JSValue a = JS_NewArray(ctx);
    unsigned i;

    CHECK(!JS_IsException(a), "cssom: an `@property` rule's custom property name list could not be allocated");
    DCHECK(names->n >= 1,
           "an `@property` rule's parsed prelude carries NO name — CSS Properties and Values API 1 §3's "
           "`<custom-property-name>#` has no "
           "zero-length arm, so its parse answers false rather than handing back an empty list");
    for (i = 0; i < names->n; i++) {
        DCHECK(names->v[i] != NULL && names->v[i][0] == '-' && names->v[i][1] == '-',
               "an `@property` rule's parsed prelude holds something that is not a `<custom-property-name>` — "
               "CSS Variables §2 makes one a `<dashed-ident>`, and the one parser refuses anything else");
        rule_array_set(ctx, a, i, JS_NewString(ctx, names->v[i]));
    }
    return a;
}

/* A CSS Properties and Values API 1 §6.1 CSSPropertyRule over the `@property` at-rule's prelude and its descriptor
 * body.
 *
 * IT IS NOT A DECLARATION-BLOCK RULE, and CSS Properties and Values API 1 §6.1's IDL is what says so: `interface
 * CSSPropertyRule : CSSRule` with four readonly attributes and NO `style`. So the body's declarations are not STORED
 * as this rule's block the way an `@font-face`'s are — there would be no member to read them back through, and
 * `rule_block_context` would have had to answer a question CSS Properties and Values API 1 §6.1 never asks. They are
 * read ONCE, here, into the three fields the three descriptor attributes answer from, which is also what makes
 * CSS Properties and Values API 1 §6.1's serialization a walk over those fields rather than over a declaration block
 * whose order the author chose (the spec's arm emits `syntax`, `inherits` and then `initial-value` whatever order they
 * were written in, which `@property --valid-reverse` is exactly the case for).
 *
 * EVERY DESCRIPTOR IS OPTIONAL AND EVERY ONE HAS AN INITIAL, which is CSS Properties and Values API 1 §3's own
 * sentence — "while the <custom-property-name> is required, all of the descriptors are optional; when omitted, it
 * matches the behavior of an unregistered custom property" — with CSS Properties and Values API 1 §3.1's `Initial:
 * "*"`, CSS Properties and Values API 1 §3.2's `Initial: true` and CSS Properties and Values API 1 §3.3's `Initial:
 * the guaranteed-invalid value`. A descriptor whose VALUE does not match its own grammar is IGNORED and takes that
 * initial, and an unknown descriptor is ignored too: CSS Properties and Values API 1 §3 says both, and adds the half
 * that matters most here — "unknown descriptors are invalid and ignored, BUT DO NOT INVALIDATE the @property rule". So
 * nothing in this body can drop the rule, and the only thing that can is the prelude. */
static JSValue property_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                 const char *prelude, const char *block_text)
{
    CssPropertyNames names = { NULL, 0 };
    CssSyntaxDefinition def = { NULL, 0, false };
    JSValue obj;
    const CssRuleData *r;
    size_t bl;
    char *declared, *syntax = NULL;
    bool inherits = true, star;

    DCHECK(prelude != NULL && block_text != NULL,
           "a CSSPropertyRule was built without both of the texts it IS — `@property --x {}` declares NOTHING, "
           "which is the empty string, and a prelude that is absent rather than empty is a parse that never "
           "reported one");
    if (!css_prelude_property_names(prelude, strlen(prelude), &names)) return JS_UNDEFINED;
    obj = rule_new(ctx, PROTO_PROPERTY, RULE_TYPE_PROPERTY, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) { css_property_names_free(&names); return obj; }
    r = JS_GetOpaque(obj, g_rule_class);
    rule_set(ctx, obj, property_names, property_names_array(ctx, &names));
    css_property_names_free(&names);
    bl = strlen(block_text);

    /* CSS Properties and Values API 1 §3.1 "The syntax Descriptor". Two things can leave the initial `"*"` standing
       and they are two different sentences of the same section: a body that declares no `syntax` at all, and a
       `syntax` whose value is not a single `<string>` or whose string is not a syntax string ("if it returns failure
       when consume a syntax definition is called on it, the descriptor is invalid and must be ignored"). The stored
       value is the string EXACTLY AS SPECIFIED — CSS Properties and Values API 1 §6.1's own word — so ` <color># `
       keeps its spaces, and CSS Properties and Values API 1 §5.4.2 "Consume a Syntax Definition" step 1 is what strips
       them for the validity question alone. */
    declared = cssom_declared_value(block_text, bl, "syntax");
    if (declared) {
        syntax = css_property_descriptor_syntax(declared, strlen(declared));
        free(declared);
    }
    if (syntax && !css_property_syntax_definition(syntax, strlen(syntax), &def)) {
        free(syntax);
        syntax = NULL;
    }
    if (!syntax) {
        /* The descriptor is absent or ignored, so CSS Properties and Values API 1 §3.1's `Initial: "*"` stands — and
           it stands as a syntax STRING, which is what makes it a definition: it goes through
           CSS Properties and Values API 1 §5.4.2 like any other rather than being hand-built here, so `"*"` is
           CSS Properties and Values API 1 §5.4.1's universal syntax definition for the same reason it is one when a
           rule writes it out. */
        star = css_property_syntax_definition("*", 1, &def);
        DCHECK(star && def.universal,
               "CSS Properties and Values API 1 §3.1's own initial value for the syntax descriptor was "
               "refused by CSS Properties and Values API 1 §5.4.2 \"Consume a Syntax Definition\" — `\"*\"` is that "
               "algorithm's step 3 "
               "lone asterisk and IS the universal syntax definition CSS Properties and Values API 1 §5.4.1 "
               "\"Definitions\" defines, so "
               "this is that step no longer being reachable rather than a rule that declared something "
               "wrong");
        (void)star;
    }
    DCHECK(def.universal || syntax != NULL,
           "an `@property` rule holds a NON-universal syntax definition with no syntax string behind it — the "
           "only definition this rule can have without one is "
           "CSS Properties and Values API 1 §3.1 \"The syntax Descriptor\"'s initial `\"*\"`, which IS the universal "
           "syntax definition "
           "CSS Properties and Values API 1 §5.4.1 \"Definitions\" defines");
    rule_set(ctx, obj, property_syntax, JS_NewString(ctx, syntax ? syntax : "*"));
    free(syntax);

    /* CSS Properties and Values API 1 §3.2 "The inherits Descriptor" — `Value: true | false`, `Initial: true`. A value
       that is neither leaves the initial standing, by CSS Properties and Values API 1 §3's ignore rule. */
    declared = cssom_declared_value(block_text, bl, "inherits");
    if (declared) {
        css_property_descriptor_inherits(declared, strlen(declared), &inherits);
        free(declared);
    }
    rule_set(ctx, obj, property_inherits, JS_NewBool(ctx, inherits));

    /* CSS Properties and Values API 1 §3.3 "The initial-value Descriptor" — `Value: <declaration-value>?`, `Initial:
       the guaranteed-invalid value`, which CSS Properties and Values API 1 §6.1 answers as its nullable
       `initialValue`'s NULL. ITS CROSS-DESCRIPTOR CONDITION IS A VALUE PARSE AGAINST THE OTHER DESCRIPTOR: "If
       specified, the value of the initial-value descriptor must successfully parse according to the rule's syntax
       descriptor, or else the descriptor is invalid and ignored." CSS Properties and Values API 1 §4.1 "The
       registerProperty() Function" spells out what "according to" means, and it is TWO different parses — "parse
       initialValue according to <declaration-value>? if syntax definition is the universal syntax definition, and
       according to syntax definition otherwise". THE UNIVERSAL ARM IS DECIDED BY CONSTRUCTION AND IS NOT A SHORTCUT:
       lexbor parsed this body as declarations, so a value that reached this line already IS a `<declaration-value>` —
       the production it would be re-parsed against is the one it came out of. CSS Properties and Values API 1 §3.1's
       initial `"*"` IS the universal definition, so every rule that declares no syntax at all takes this arm too,
       which is why `initial-value` alone on a rule keeps its value. THE OTHER ARM IS core/css/css_syntax_match.h, over
       the components CSS Properties and Values API 1 §5.4.3 produced. A value that does not match leaves
       CSS Properties and Values API 1 §3.3's initial standing — the guaranteed-invalid value, which that standard's
       CSS Properties and Values API 1 §6.1 reports as null — and does NOT invalidate the rule, because its
       CSS Properties and Values API 1 §3 says an invalid descriptor is "invalid and ignored" and only the prelude can
       drop an `@property`. */
    declared = cssom_declared_value(block_text, bl, "initial-value");
    rule_set(ctx, obj, property_initial_value, JS_NULL);
    if (declared) {
        if (def.universal || css_property_syntax_matches(&def, declared, strlen(declared)))
            rule_set(ctx, obj, property_initial_value, JS_NewString(ctx, declared));
        free(declared);
    }
    css_syntax_definition_free(&def);
    return obj;
}

static void rule_orphan(JSContext *ctx, JSValueConst rule)
{
    /* THE BRAND IS ASSERTED, NOT THROWN: this is an algorithm CSSOM §6.4 invokes on a rule it already holds, never a
       member a page can apply to a stranger, and a TypeError here would leave a pending exception in a C
       caller with no member to return it from. */
    const CssRuleData *r = rule_of(rule);

    DCHECK(r != NULL, "CSSOM §6.4's remove a CSS rule was invoked on something that is not a CSS rule");
    rule_set(ctx, rule, parent_style_sheet, JS_NULL);
    rule_set(ctx, rule, parent_rule, JS_NULL);
}

/* ---- building the objects a PARSE produced ---------------------------------------------------------------- */

/* One parse's rules, as the objects they become. A rule at depth d (0 at the top) is handed back as the handle
   d + 1, so NULL keeps meaning "top level", and its object is `chain[d]`: the walk is in document order, so
   chain[0..d-1] are its enclosing rules when it is reported. A DROPPED rule stores JS_UNDEFINED, so its own
   children are dropped with it rather than being re-parented to the top of the sheet. The chain is a JS Array,
   so a build that rests between rules keeps it in its step state. */
typedef struct {
    JSContext   *ctx;
    JSValueConst sheet;        /* CSSOM §6.4.2's parent CSS style sheet, which every rule in this parse names */
    JSValueConst top_parent;   /* the enclosing rule of the TOP-LEVEL rules — JS_NULL at a sheet's level */
    JSValueConst top_list;     /* where the top-level rules go */
    JSValueConst chain;        /* the enclosing rules' objects, by depth (borrowed) */
    unsigned     n_top;        /* how many top-level rules became objects */
    size_t       input;        /* the CSSOM build input the parse handed this build (core/timing/thread_work.h) */
    char         unbuilt[64];  /* the FIRST at-rule name CSSOM §6.4 has no interface for, or "" */
} RuleBuild;

/* THE CRASH FOR A ROW OF THAT TABLE THAT POINTS AT NOTHING. */
static void rule_alias_unbuilt_fail(const char *written, const char *target)
{
    DFAILF("CSS Compatibility Standard §3.1 \"CSS At-rules\" aliases `@%s` onto `@%s`, and this builder has no "
           "arm for `@%s`. CSS Compatibility Standard §3.1's table maps a prefixed spelling onto an at-rule the "
           "platform ALREADY HAS, so "
           "the thing to build is the UNPREFIXED rule's CSSOM §6.4 interface, in rule_from_parse, exactly as if the "
           "page had written it unprefixed — and then this row starts working with no further change. Do NOT "
           "answer this by deleting the row: CSS Compatibility Standard §3.1 says the prefixed spelling MUST be "
           "supported, so a missing "
           "row is a page's rule silently vanishing out of `cssRules` rather than a crash anyone will see",
           written, target, target);
}

/* The at-keywords this user agent recognizes, which is the set CSS Syntax 3 §8 "CSS stylesheets" asks about:
 * "If any style rule is invalid, or any at-rule is not recognized or is invalid according to its grammar or
 * context, it's a parse error. Discard that rule." Recognition belongs to the user agent, so the set is the
 * reference browser's: Blink's CssAtRuleID (core/css/parser/css_at_rule_id.cc) at Chrome 155.0.8059.84, its
 * unconditional table plus the runtime-flagged rows whose feature status is "stable". A rule a specification
 * defines that this browser does not ship (`@custom-media`, `@when`, `@apply`) is discarded there and here, so
 * a page's `cssRules` indices and its media queries read as they do in Chrome. The second column names the
 * specification defining the rule. A name here with no arm in rule_from_parse is a capability this build is
 * missing and crashes by name in rule_unbuilt_fail.
 * `@-webkit-keyframes` is in Blink's table and not here: CSS Compatibility §3.1 aliases it onto `keyframes` in
 * front of the dispatch, which `at_rule_dropped` asserts. */
static bool at_rule_defined(const char *name)
{
    /* Sorted by name (ASCII), which the lookup below depends on and the DCHECK re-establishes on every call. */
    static const struct { const char *name; const char *spec; } AT_RULES[] = {
        { "annotation",          "css-fonts-4" },
        { "bottom-center",       "css-page-3" },
        { "bottom-left",         "css-page-3" },
        { "bottom-left-corner",  "css-page-3" },
        { "bottom-right",        "css-page-3" },
        { "bottom-right-corner", "css-page-3" },
        { "character-variant",   "css-fonts-4" },
        { "charset",             "css-syntax-3" },
        { "container",           "css-conditional-5" },
        { "counter-style",       "css-counter-styles-3" },
        { "font-face",           "css-fonts-5" },
        { "font-feature-values", "css-fonts-4" },
        { "font-palette-values", "css-fonts-4" },
        { "function",            "css-mixins-1" },
        { "import",              "css-cascade-6" },
        { "keyframes",           "css-animations-1" },
        { "layer",               "css-cascade-5" },
        { "left-bottom",         "css-page-3" },
        { "left-middle",         "css-page-3" },
        { "left-top",            "css-page-3" },
        { "media",               "css-conditional-3" },
        { "namespace",           "css-namespaces-3" },
        { "ornaments",           "css-fonts-4" },
        { "page",                "css-page-3" },
        { "position-try",        "css-anchor-position-1" },
        { "property",            "css-properties-values-api-1" },
        { "right-bottom",        "css-page-3" },
        { "right-middle",        "css-page-3" },
        { "right-top",           "css-page-3" },
        { "scope",               "css-cascade-6" },
        { "starting-style",      "css-transitions-2" },
        { "styleset",            "css-fonts-4" },
        { "stylistic",           "css-fonts-4" },
        { "supports",            "css-conditional-3" },
        { "swash",               "css-fonts-4" },
        { "top-center",          "css-page-3" },
        { "top-left",            "css-page-3" },
        { "top-left-corner",     "css-page-3" },
        { "top-right",           "css-page-3" },
        { "top-right-corner",    "css-page-3" },
        { "view-transition",     "css-view-transitions-2" },
    };
    const unsigned n = (unsigned)(sizeof AT_RULES / sizeof AT_RULES[0]);
    unsigned i;
    bool found = false;

    DCHECK(name != NULL, "CSS Syntax 3 §8's recognized-at-rule registry was asked about no at-keyword");
    for (i = 0; i < n; i++) {
        DCHECK(i == 0 || strcmp(AT_RULES[i - 1].name, AT_RULES[i].name) < 0,
               "the CSS at-rule registry is not sorted by name, or holds one at-keyword twice. It is "
               "transcribed from Blink's CssAtRuleID, and a row out of order is a row inserted without reading "
               "its neighbours, which is how a duplicate or a misspelling gets in; a misspelled row discards "
               "every rule the reference browser keeps under the name it should have carried");
        DCHECK(AT_RULES[i].name[0] != '-' && AT_RULES[i].name[0] != '_',
               "the CSS at-rule registry holds a VENDOR-PREFIXED at-keyword. The only prefixed spelling any "
               "standard defines is CSS Compatibility §3.1's `-webkit-keyframes`, and that is resolved to its "
               "unprefixed name in front of the dispatch — so a prefixed row here is a second answer to a "
               "question CSS Compatibility Standard §3.1's alias table already answers, able to disagree with it "
               "about the interface, the "
               "prototype and the `type`");
        if (strcmp(AT_RULES[i].name, name) == 0) found = true;
    }
    return found;
}

/* The at-rules dropped rather than crashed on. `name` is the at-keyword as the builder resolved it: the aliases
 * of CSS Compatibility Standard §3.1 "CSS At-rules" have already been taken out of it.
 *
 * `@charset`: CSSOM keeps the historical constant `CHARSET_RULE = 2` and declares no CSSCharsetRule interface,
 * so there is no object an `@charset` could become and every user agent leaves it out of `cssRules`. It is asked
 * first because `charset` is a row of the registry, and after it would read as a rule this build is missing.
 *
 * An at-keyword this user agent does not recognize (`at_rule_defined`): CSS Syntax 3 §8 "CSS stylesheets" says
 * "Discard that rule", and CSS 2.1 §4.2 "Rules for handling parsing errors" says the same under "At-rules with
 * unknown at-keywords", with `@three-dee` as its example. A vendor prefix is no category of its own, and an
 * unknown unprefixed name such as a CSS-in-JS runtime's unresolved `@medium` is dropped for the same reason. */
static bool at_rule_dropped(const char *name)
{
    if (strcmp(name, "charset") == 0) return true;
    DCHECK(at_rule_alias(name) == NULL,
           "a `-webkit-` at-keyword CSS Compatibility §3.1 aliases onto a real at-rule reached the DROP "
           "predicate. The builder resolves CSS Compatibility Standard §3.1's table before it dispatches, so an "
           "aliased name must have "
           "become the unprefixed one long before this line — reaching it means the resolution was moved "
           "after the dispatch, which silently deletes every rule the standard requires to be supported");
    return !at_rule_defined(name);
}

/* The TYPE of the rule this one is written inside, or 0 at a sheet's top level. What a rule may BE depends on
   it — CSS Syntax's rules are context-sensitive and CSS Paged Media §4.3 states two of them outright. */
static uint16_t enclosing_rule_type(JSValueConst parent_rule)
{
    const CssRuleData *r;

    if (JS_IsNull(parent_rule)) return 0;
    r = rule_of(parent_rule);
    DCHECK(r != NULL, "a rule's enclosing rule is something that is not a CSS rule");
    return r ? r->type : (uint16_t)0;
}

/* THE NEAREST ANCESTOR STYLE RULE of a rule written inside `parent_rule`, or JS_NULL when there is none — which is
   CSS Nesting §4 "Nesting Selector: the & selector"'s "the parent rule" and therefore the one thing that decides
   whether a qualified rule here is a NESTED style rule at all. BORROWED: the record owns it. IT IS A WALK AND NOT A
   LOOK AT THE IMMEDIATE PARENT, and CSS Nesting 1 §3.3 "Nesting Other At-Rules" is why: a nested group rule's block is
   parsed as `<block-contents>`, in which "Style rules are nested style rules, with their nesting selector taking its
   definition from the NEAREST ANCESTOR STYLE RULE". So in `.a { @media print { .b { } } }` the rule `.b` is nested and
   its `&` is `.a`, two levels up, with an `@media` in between that is not a style rule and has no selector of its own
   to be relative to. THERE IS NO DEPTH BOUND AND THERE MAY NOT BE ONE: CSS Nesting 1 §3.3 nests group rules inside
   style rules inside group rules without limit, and the walk is over the chain the parse already built. */
static JSValueConst rule_nesting_parent(JSValueConst parent_rule)
{
    JSValueConst cur = parent_rule;

    while (!JS_IsNull(cur)) {
        const CssRuleData *r = rule_of(cur);

        DCHECK(r != NULL, "a rule's enclosing chain holds something that is not a CSS rule");
        if (!r) return JS_NULL;
        if (r->type == RULE_TYPE_STYLE) return cur;
        cur = r->parent_rule;
    }
    return JS_NULL;
}

/* What a nested qualified rule's relative selectors are relative to: the nearest ancestor style rule (CSS
   Nesting 1 §3.1 "Syntax") or `@scope` rule (CSS Cascade 6 §3.5.3 "Scoped Style Rules"), or JS_NULL. Borrowed. */
static JSValueConst rule_relative_anchor(JSValueConst parent_rule)
{
    JSValueConst cur = parent_rule;

    while (!JS_IsNull(cur)) {
        const CssRuleData *r = rule_of(cur);

        DCHECK(r != NULL, "a rule's enclosing chain holds something that is not a CSS rule");
        if (r->type == RULE_TYPE_STYLE || r->type == RULE_TYPE_SCOPE) return cur;
        cur = r->parent_rule;
    }
    return JS_NULL;
}

static char *selector_list_reserialize(const char *sel, size_t len);

/* What an `@scope` rule's `start` or `end` stores for the raw parenthesized contents `raw`, or NULL when they are
   no selector list; `anchor` is the rule's nearest enclosing style or `@scope` rule, or JS_NULL. OWNED.
   CSS Cascade 6 §3.5.2 "Syntax of @scope" makes both a `<selector-list>`, while §3.5.5 "Scope Nesting" makes a
   nested `<scope-start>` "relative to the nesting context" and `<scope-end>` relative to the scoping root. WPT
   css/css-cascade/at-scope-parsing.html asserts `@scope (.a) to (> .b)` valid and serialized as written, and
   Chrome 155.0.8059.84 (measured) parses a `<scope-end>` and a nested `<scope-start>` as a
   `<relative-selector-list>`, drops a top-level `@scope (> .a)`, and serializes a start inside a style rule
   absolutized as CSS Nesting 1 §6 "CSSOM" does (`& .a`, `& > .a`) and one directly in an `@scope` relative
   (`> .y`). The engine follows that observable answer. */
static char *scope_selector_text(const char *raw, bool end, JSValueConst anchor)
{
    size_t n = strlen(raw);
    char *canonical, *absolutized;

    /* §3.5.2: "Pseudo-elements cannot be scoping roots or scoping limits; they are invalid both within
       <scope-start> and <scope-end>." */
    if (css_nesting_relative_list_names_pseudo_element(raw, n)) return NULL;
    if (!end && JS_IsNull(anchor)) return selector_list_reserialize(raw, n);
    canonical = css_nesting_relative_list_serialize(raw, n);
    if (!canonical || end || rule_of(anchor)->type != RULE_TYPE_STYLE) return canonical;
    absolutized = css_nesting_absolutize(canonical, strlen(canonical));
    free(canonical);
    return absolutized;
}

/* A CSS Cascade 6 §4.1 "The CSSScopeRule interface" CSSScopeRule over the `@scope` at-rule's prelude, or
   JS_UNDEFINED, CSS Syntax 3 §8's drop, when the prelude fails §3.5.2's grammar. */
static JSValue scope_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                              const char *prelude)
{
    char *start_raw = NULL, *end_raw = NULL, *start = NULL, *end = NULL;
    JSValueConst anchor = rule_relative_anchor(parent_rule);
    bool ok;
    JSValue obj = JS_UNDEFINED;

    DCHECK(prelude != NULL, "an `@scope` rule was built with no prelude; the parse reports an empty one");
    if (!css_prelude_scope(prelude, strlen(prelude), &start_raw, &end_raw)) return JS_UNDEFINED;
    ok = (!start_raw || (start = scope_selector_text(start_raw, false, anchor)) != NULL) &&
         (!end_raw || (end = scope_selector_text(end_raw, true, anchor)) != NULL);
    if (ok) {
        obj = rule_new(ctx, PROTO_SCOPE, RULE_TYPE_SCOPE, parent_style_sheet, parent_rule);
        if (!JS_IsException(obj)) {
            rule_set(ctx, obj, scope_start, start ? JS_NewString(ctx, start) : JS_NULL);
            rule_set(ctx, obj, scope_end, end ? JS_NewString(ctx, end) : JS_NULL);
        }
    }
    free(start_raw);
    free(end_raw);
    free(start);
    free(end);
    return obj;
}

/* A CSS Nesting 1 §6.1 "The CSSNestedDeclarations Interface" CSSNestedDeclarations over a serialized declaration
   block. */
static JSValue nested_declarations_rule_new(JSContext *ctx, JSValueConst parent_style_sheet,
                                            JSValueConst parent_rule, const char *block_text)
{
    JSValue obj;

    DCHECK(block_text != NULL, "a CSSNestedDeclarations was built with no declaration block");
    obj = rule_new(ctx, PROTO_NESTED_DECLARATIONS, RULE_TYPE_NESTED_DECLARATIONS, parent_style_sheet, parent_rule);
    if (JS_IsException(obj)) return obj;
    rule_set(ctx, obj, block_text, JS_NewString(ctx, block_text));
    return obj;
}

/* Is a nested declarations rule valid in `parent_rule` (CSS Nesting 1 §5): a style rule, or a grouping at-rule
   with a style rule or an `@scope` around or at it. Elsewhere CSS Syntax drops the declarations: Chrome
   155.0.8059.84 keeps none in a top-level `@media` and refuses `insertRule('z-index: 3')` there with a
   SyntaxError, where CSSOM §6.4.5's insertRule sets the nested flag on every grouping rule (measured). */
static bool rule_admits_nested_declarations(JSValueConst parent_rule)
{
    uint16_t t = enclosing_rule_type(parent_rule);

    return t != 0 && t != RULE_TYPE_PAGE && rule_type_is_grouping(t) &&
           !JS_IsNull(rule_relative_anchor(parent_rule));
}

static JSValue rule_from_parse(RuleBuild *b, const CssomRule *pr, JSValueConst parent_rule)
{
    uint16_t enclosing = enclosing_rule_type(parent_rule);
    const char *at;

    if (pr->nested_declarations) {
        DCHECK(!pr->at_name && pr->block != NULL, "a nested declarations report carries an at-keyword or no block");
        return rule_admits_nested_declarations(parent_rule)
                   ? nested_declarations_rule_new(b->ctx, b->sheet, parent_rule, pr->block)
                   : JS_UNDEFINED;
    }

    /* CSS Paged Media §4.3: "The @page rule can only contain page properties and margin at-rules." So inside an
       `@page` the ONLY rules are CSS Paged Media §4.3's sixteen margin at-rules, and everything else written there — a
       style rule, a nested `@page`, an `@media` — is invalid IN THIS CONTEXT and CSS Syntax drops it. That is not a
       gap this build has an interface for: `@page :first { h1 { color: #444 } }` is in
       css/cssom/cssom-ruleTypeAndOrder.html precisely because a page rule has no style rule in it anywhere. */
    if (enclosing == RULE_TYPE_PAGE) {
        if (!pr->at_name || !css_page_margin_at_rule(pr->at_name) || !pr->has_block) return JS_UNDEFINED;
        return margin_rule_new(b->ctx, b->sheet, parent_rule, pr->at_name, pr->block ? pr->block : "");
    }
    /* CSS Animations §3: "The <rule-list> inside of @keyframes can only contain <keyframe-block> rules." So inside a
       `@keyframes` the ONLY rule is a qualified rule whose prelude is a `<keyframe-selector>#`, and everything else
       written there — an at-rule of any kind, a qualified rule whose prelude is neither a keyframe selector list nor
       anything else — is invalid IN THIS CONTEXT and CSS Syntax drops it. BOTH SHAPES OF QUALIFIED RULE ARRIVE HERE,
       and that is not an accident of the parser: `from { }` and `to { }` are valid SELECTOR lists (they are type
       selectors), so lexbor parses them as style rules and `pr->prelude` is the serialized selector; `0%, 100% { }` is
       not a selector list at all, so it arrives with the raw prelude and `prelude_is_selectors` unset. Either way the
       text is what CSS Animations 1 §3's grammar reads, and it decides which of them is a keyframe block. */
    if (enclosing == RULE_TYPE_KEYFRAMES) {
        if (pr->at_name) return JS_UNDEFINED;
        return keyframe_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude, pr->block ? pr->block : "");
    }
    /* AND THE MIRROR: a margin at-rule is only a rule INSIDE an `@page`. Anywhere else `@top-left { }` is an
       at-rule invalid in its context, which CSS Syntax drops — so it is dropped here rather than reaching
       the crash below, which would name a capability that is already built. */
    if (pr->at_name && css_page_margin_at_rule(pr->at_name)) return JS_UNDEFINED;
    /* AND THE SAME MIRROR FOR CSS Fonts 4 §6.9.1 "Basic syntax"'s SIX FEATURE VALUE BLOCKS, which are
       subsidiary at-rules of `@font-feature-values` in that section's own words — an `@font-feature-values`
       prelude is followed by "a block containing multiple feature value blocks, a special type of subsidiary
       at-rule", and the enclosing block's contents are "at-rules named by one of the <font-feature-value-type>
       at-keyword tokens" or CSS Fonts 4 §4.9.1 "Controlling Font Display Per Font-Family via
       @font-feature-values"' `font-display` descriptor. So `@swash { pretty: 1 }` at a style sheet's top level,
       or inside an `@media`, is an at-rule that is invalid IN THAT CONTEXT, which CSS Syntax 3 §8 "CSS
       stylesheets" DISCARDS — the same sentence and the same JS_UNDEFINED the margin at-rules get one line up,
       and dropped here for the same reason they are: reaching the crash below would name a CSSOM interface to
       build for a rule no user agent represents in that position.
       IT IS THE CONTEXT HALF OF CSS Syntax 3 §8'S SENTENCE AND NOT THE RECOGNITION HALF, and the two are
       separate questions this file deliberately answers from separate places. All six are in
       `at_rule_defined`'s registry, so that predicate answers yes for them; what decides them here is where
       they were written.
       CSS Fonts 4 §6.9.1 ALSO SAYS WHAT HAPPENS TO A NAME THAT IS NOT ONE OF THE SIX — "an unknown at-rule
       within a @font-feature-values block (not using one of the predefined list of allowed at-keywords) makes
       that at-rule invalid and ignored, but does not invalidate the @font-feature-values rule" — and that is a
       sentence about the ENCLOSING rule's own body, so it belongs with the arm that builds it and not here. */
    /* AND THE OTHER SIDE OF THAT SENTENCE, WHICH MUST COME FIRST: inside a `@font-feature-values` block the
       very same six names ARE the rule's own content, so they reach here as rules only to be told they are
       not. CSS Fonts 4 §12.2 makes each one a `CSSFontFeatureValuesMap` ATTRIBUTE of the enclosing rule rather
       than a child rule of it, and the fill has already happened in `rule_built` — which is where it has to
       happen, because that is the only place holding both the child's block and the parent's object. So this
       arm is the DROP of a rule object for a child that was consumed, and it is arranged exactly as the
       `@page`/margin pair above it is: the enclosing-rule test comes before the unconditional mirror.
       ANYTHING ELSE WRITTEN IN A `@font-feature-values` BLOCK IS ALSO DROPPED, and §6.9.1 says so for both
       shapes it can take: an at-rule "not using one of the predefined list of allowed at-keywords" is "invalid
       and ignored", and the block's contents are `<declaration-rule-list>` — at-rules and declarations —
       so a QUALIFIED rule (§6.9.1's own example writes `annotation { boxed: 4; }` and annotates it "should be
       @annotation!") is invalid in this context and CSS Syntax 3 §8 "CSS stylesheets" discards it. */
    if (enclosing == RULE_TYPE_FONT_FEATURE_VALUES) return JS_UNDEFINED;
    if (pr->at_name && css_font_feature_value_at_rule(pr->at_name)) return JS_UNDEFINED;
    /* A qualified rule inside a style rule is CSS Nesting 1 §3's nested style rule, and inside an `@scope` CSS
       Cascade 6 §3.5.3 "Scoped Style Rules"' scoped style rule. CSS Nesting 1 §3.1 "Syntax": "A nested style rule
       accepts a <relative-selector-list> as its prelude (rather than just a <selector-list>)", and "An invalid
       nested style rule is ignored, along with its contents", so the prelude is parsed as that list, whichever
       way lexbor's sheet parse took it, and a failure drops the rule. A nested style rule stores CSS Nesting 1 §6
       "CSSOM"'s absolutized form ("the selector > .foo will serialize as & > .foo"); a scoped style rule keeps its
       relative form, as Chrome 155.0.8059.84 serializes `> .foo` directly in an `@scope` (WPT
       css/css-cascade/at-scope-relative-syntax.html), and the cascade absolutizes it. */
    if (!pr->at_name && !JS_IsNull(rule_relative_anchor(parent_rule))) {
        char *canonical = css_nesting_relative_list_serialize(pr->prelude, strlen(pr->prelude));
        JSValue out;

        if (!canonical) return JS_UNDEFINED;
        if (rule_of(rule_relative_anchor(parent_rule))->type == RULE_TYPE_STYLE) {
            char *absolutized = css_nesting_absolutize(canonical, strlen(canonical));

            free(canonical);
            canonical = absolutized;
        }
        out = style_rule_new(b->ctx, b->sheet, parent_rule, canonical, pr->block ? pr->block : "");
        free(canonical);
        return out;
    }
    /* AND ITS MIRROR: outside a `@keyframes` a qualified rule whose prelude is not a selector list is an
       invalid STYLE rule, which CSS Syntax drops. `0%, 100% { }` at a sheet's top level is that, and so is
       `!!! { }` — the context is what makes the first one a rule elsewhere and nothing makes the second one
       one anywhere. */
    if (!pr->at_name && !pr->prelude_is_selectors) return JS_UNDEFINED;
    if (!pr->at_name)
        return style_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude, pr->block ? pr->block : "");
    /* CSS COMPATIBILITY STANDARD CSS Compatibility Standard §3.1 "CSS At-rules", RESOLVED ONCE, IN FRONT OF THE
       DISPATCH. `at` is the at-keyword the arms below decide from and `pr->at_name` stays the spelling the page WROTE;
       a creator that has to emit the written one takes it as an argument. Resolving here rather than in an arm is what
       makes an alias a SPELLING: every question after this line — the grammar of the prelude, which interface, which
       prototype, which `type`, what the body may contain — is answered by the one arm the unprefixed name reaches, so
       the two spellings cannot drift apart in any of them. Adding CSS Compatibility Standard §3.1's next row is then a
       table entry and nothing else. */
    at = at_rule_alias(pr->at_name);
    if (!at) at = pr->at_name;
    if (strcmp(at, "media") == 0) {
        DCHECK(pr->has_block,
               "an `@media` rule reached the builder with no block. CSS Syntax makes a block at-rule without "
               "one INVALID, and cssom_parse_rules drops an invalid at-rule before it is ever reported, so a "
               "block-less `@media` here means the parse kept a rule it should have discarded");
        return media_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude);
    }
    /* CSS Conditional 3 §6 makes `@supports` a BLOCK at-rule (`@supports <supports-condition> { <rule-list> }`), so
       `@supports (display:flex);` is an at-rule whose grammar failed and CSS Syntax drops it — the same shape
       `@font-face;` and `@page;` have, and dropped here for the same reason: lexbor parses an at-rule it does not know
       as `_CUSTOM`, which accepts both, so this is malformed author CSS and not an engine invariant. The CONDITION can
       drop it too, and that is the second half of the same sentence — see supports_rule_new, which is where
       CSS Conditional 3 §6's "processors must ignore such a rule" lives. Its block's
       declarations are not its own: nested in a style rule or an `@scope` they are child nested declarations
       rules (CSS Nesting 1 §5), and elsewhere CSS Syntax drops them. */
    if (strcmp(at, "supports") == 0)
        return pr->has_block ? supports_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude) : JS_UNDEFINED;
    /* CSS Conditional 5 §5.4 makes `@container` a BLOCK at-rule (`@container <container-condition># { <rule-list> }`)
       exactly as CSS Conditional 3 §6 does `@supports`, so `@container card (width > 0px);` is an at-rule whose
       grammar failed and CSS Syntax 3 §8 drops it — the same sentence and the same JS_UNDEFINED as the arm above. Its block's
       declarations are child nested declarations rules or dropped, as `@supports`'s are. */
    if (strcmp(at, "container") == 0)
        return pr->has_block ? container_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude) : JS_UNDEFINED;
    /* CSS Cascade 6 §3.5.2 "Syntax of @scope": a block at-rule over `<scope-boundaries>?`, so `@scope (.a);` fails
       its grammar and CSS Syntax 3 §8 drops it. §3.5.6 "Scoped Declarations": its block's declarations are child
       nested declarations rules, which match `:where(:scope)`. */
    if (strcmp(at, "scope") == 0)
        return pr->has_block ? scope_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude) : JS_UNDEFINED;
    /* CSS Transitions 2 §3.3 "Defining before-change style: the @starting-style rule" makes `@starting-style` a
       BLOCK at-rule and gives it NO PRELUDE AT ALL — every example in that section is `@starting-style {`, and the
       at-rule's own definition states no production for one — so both `@starting-style;` and
       `@starting-style foo { }` are at-rules whose grammar failed and CSS Syntax 3 §8 drops them. That is the same
       sentence and the same JS_UNDEFINED the `@supports` and `@container` arms give, and it is a DROP rather than
       an assert for their reason too: lexbor parses an at-rule it does not know as `_CUSTOM`, which accepts a
       prelude and accepts a missing block, so both shapes are malformed author CSS and neither is an engine
       invariant. Its block's declarations are child nested declarations rules or dropped, as `@supports`'s
       are; CSS Transitions 2 §3.3's own example `h1 { transition: …; @starting-style { background-color:
       transparent } }` is the nested form. */
    if (strcmp(at, "starting-style") == 0) {
        DCHECK(pr->prelude != NULL,
               "an `@starting-style` rule reached the builder with a NULL prelude. cssom_parse_rules reports the "
               "EMPTY string for an at-rule that wrote none — `@media {}`'s empty media query list is that same "
               "fact — so a null here is the parse having stopped reporting the field this arm reads to decide "
               "CSS Transitions 2 §3.3's grammar, and the test below would read it as a prelude-less rule");
        return pr->has_block && !pr->prelude[0] ? starting_style_rule_new(b->ctx, b->sheet, parent_rule)
                                                : JS_UNDEFINED;
    }
    /* CSS View Transitions 2 §8.3.1's syntax is `@view-transition { <declaration-list> }`: a block and no
       prelude, so `@view-transition foo { }` and `@view-transition;` fail its grammar and CSS Syntax 3 §8
       drops them. Its note admits it inside a conditional group rule; inside a style rule it is no nested
       group rule (CSS Nesting 1 §3.3 admits only at-rules whose bodies hold style rules) and is dropped. */
    if (strcmp(at, "view-transition") == 0) {
        DCHECK(pr->prelude != NULL && (!pr->has_block || pr->block != NULL),
               "an `@view-transition` rule reached the builder without the prelude or the descriptor block the "
               "parse reports for every at-rule with a body");
        if (!pr->has_block || pr->prelude[0] || !JS_IsNull(rule_nesting_parent(parent_rule))) return JS_UNDEFINED;
        return view_transition_rule_new(b->ctx, b->sheet, parent_rule, pr->block);
    }
    /* css-counter-styles-3 §3: `@counter-style <counter-style-name> { <declaration-list> }`, so a rule with no
       block fails its grammar and CSS Syntax 3 §8 drops it. Inside a style rule it is no nested group rule
       (CSS Nesting 1 §3.3) and is dropped, as Chrome 155 drops it (css17-chrome/cs3, `nest`). */
    if (strcmp(at, "counter-style") == 0) {
        DCHECK(pr->prelude != NULL && (!pr->has_block || pr->block != NULL),
               "an `@counter-style` rule reached the builder without the prelude or the descriptor block the "
               "parse reports for every at-rule with a body");
        if (!pr->has_block || !JS_IsNull(rule_nesting_parent(parent_rule))) return JS_UNDEFINED;
        return counter_style_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude, pr->block);
    }
    /* CSS Anchor Positioning 1 §6.4: `@position-try <dashed-ident> { <declaration-list> }`, so a rule with no
       block fails its grammar and CSS Syntax 3 §8 drops it. Inside a style rule it is no nested group rule
       (CSS Nesting 1 §3.3) and is dropped; inside a conditional group rule or a `@layer` it is kept, as Chrome
       155.0.8059.84 keeps it (css20-chrome/pt1.html, pt4.html). */
    if (strcmp(at, "position-try") == 0) {
        DCHECK(pr->prelude != NULL && (!pr->has_block || pr->block != NULL),
               "an `@position-try` rule reached the builder without the prelude or the declaration block the "
               "parse reports for every at-rule with a body");
        if (!pr->has_block || !JS_IsNull(rule_nesting_parent(parent_rule))) return JS_UNDEFINED;
        return position_try_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude, pr->block);
    }
    /* CSS Cascade 5 §2 makes `@import` a STATEMENT at-rule terminated by a semicolon, so `@import url(x) {}` is
       an at-rule whose grammar failed and CSS Syntax DROPS it. It is dropped HERE and not asserted against,
       because the shape reaches this file from the PAGE: lexbor parses an at-rule it does not know as
       `_CUSTOM`, which accepts a block, so this is malformed author CSS and not an engine invariant. */
    if (strcmp(at, "import") == 0)
        return pr->has_block ? JS_UNDEFINED : import_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude);
    if (strcmp(at, "namespace") == 0) {
        DCHECK(!pr->has_block,
               "an `@namespace` rule reached the builder WITH a block. Lexbor's own namespace state marks the "
               "parse failed the moment it meets one and converts the rule to `_UNDEF`, which the walk drops, "
               "so a block here means that conversion did not happen");
        return namespace_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude);
    }
    /* And the mirror of it: CSS Fonts 4 §4.1 "The @font-face rule" makes `@font-face` a BLOCK at-rule — "its
       syntax is: @font-face { <declaration-list> }" — so `@font-face;` is invalid and dropped. Lexbor keeps
       this one rather than converting it (its `font_face_end` stores the returned block whether or not there
       is one, where `media_end` checks), so the drop is this file's. */
    if (strcmp(at, "font-face") == 0) {
        DCHECK(!pr->has_block || pr->block != NULL,
               "an `@font-face` rule reached the builder with a block whose DESCRIPTORS were not reported. "
               "cssom_parse_rules serializes an `@font-face` body as declarations precisely because it is one, "
               "so a null block beside a live one means that arm did not run");
        return pr->has_block ? font_face_rule_new(b->ctx, b->sheet, parent_rule, pr->block ? pr->block : "")
                             : JS_UNDEFINED;
    }
    /* CSS Paged Media §4.3 makes `@page` a BLOCK at-rule (`@page <page-selector-list>? { … }`), so `@page;` is
       an at-rule whose grammar failed and CSS Syntax drops it — the same shape `@font-face;` has, and dropped
       here for the same reason it is: lexbor parses an at-rule it does not know as `_CUSTOM`, which accepts
       both, so this is malformed author CSS and not an engine invariant. */
    if (strcmp(at, "page") == 0)
        return pr->has_block ? page_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude,
                                             pr->block ? pr->block : "")
                             : JS_UNDEFINED;
    /* CSS Animations §3 makes `@keyframes` a BLOCK at-rule (`@keyframes <keyframes-name> { <qualified-rule-list> }`),
       so `@keyframes foo;` is an at-rule whose grammar failed and CSS Syntax drops it — the same shape `@font-face;`
       and `@page;` have, and dropped here for the same reason. Its BODY is a rule list and nothing else, so the
       declarations the parse reports for it are not read: a declaration written directly inside a `@keyframes` is not
       in a `<keyframe-block>` and CSS Animations 1 §3 admits nothing else. */
    if (strcmp(at, "keyframes") == 0)
        return pr->has_block ? keyframes_rule_new(b->ctx, b->sheet, parent_rule, pr->at_name, pr->prelude)
                             : JS_UNDEFINED;
    /* CSS Cascade 5 §6.4.4 gives `@layer` TWO grammars and the BLOCK is what tells them apart:
       CSS Cascade 5 §6.4.4.1's block at-rule is `@layer <layer-name>? { <rule-list> }` and CSS Cascade 5 §6.4.4.2's
       statement at-rule is `@layer <layer-name>#;`. So `has_block` forks here as it does for `@import` and
       `@font-face` — and this is the one place in this builder where it chooses between two INTERFACES rather than
       between a rule and a drop, because both shapes are real rules. ITS BODY IS A RULE LIST AND NOTHING ELSE
       (CSS Cascade 5 §6.4.4.1's `<rule-list>`), so the declarations the parse reports for it are not read — the same
       sentence `@keyframes` gets and for the same reason. A declaration written where CSS Cascade 5 §6.4.4.1 admits
       only rules is invalid in that context and CSS Syntax drops it; inside a nested `@layer` it is a child
       nested declarations rule (CSS Nesting 1 §5). */ /* CSS Properties and Values API 1 §3 makes `@property` a BLOCK at-rule (`@property
       <custom-property-name># { <declaration-list> }`), so `@property --x;` is an at-rule whose grammar failed and CSS
       Syntax drops it — the same shape `@font-face;` and `@page;` have, and dropped here for the same reason. ITS BODY
       IS DECLARATIONS AND NOTHING ELSE, so `pr->block` is read and no child rule of it can be one: a rule written
       inside a `<declaration-list>` is invalid in that context, which is the sentence `@font-face` and a
       `<keyframe-block>` already get and which `rule_built` applies from the other side through
       `rule_type_has_child_rules`. */
    if (strcmp(at, "property") == 0)
        return pr->has_block ? property_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude,
                                                 pr->block ? pr->block : "")
                             : JS_UNDEFINED;
    /* CSS Fonts 4 §6.9.1 makes `@font-feature-values` a BLOCK at-rule — its production is
       `@font-feature-values <font-family-name># { <declaration-rule-list> }` — so `@font-feature-values foo;`
       is an at-rule whose grammar failed and CSS Syntax drops it, the same shape `@font-face;` and `@page;`
       have and dropped here for the same reason.
       ITS BODY IS NOT READ HERE AND ITS `pr->block` IS DELIBERATELY UNSTORED. The block holds CSS Fonts 4 §4.9.1
       "Controlling Font Display Per Font-Family via @font-feature-values"' `font-display` descriptor and the
       six feature value blocks; the descriptor has no member in §12.2 at all, and the six arrive as CHILD
       at-rules that `rule_built` consumes into the maps. So there is no declaration block on this rule for a
       page to reach — §12.2's IDL declares no `style` — and storing one would be a second copy of the feature
       values able to disagree with the maps the moment a `set` ran. */
    if (strcmp(at, "font-feature-values") == 0)
        return pr->has_block ? font_feature_values_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude)
                             : JS_UNDEFINED;
    if (strcmp(at, "layer") == 0)
        return pr->has_block ? layer_block_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude)
                             : layer_statement_rule_new(b->ctx, b->sheet, parent_rule, pr->prelude);
    if (at_rule_dropped(at)) return JS_UNDEFINED;
    /* AN ALIAS WHOSE TARGET NO ARM ABOVE ANSWERS IS THE TABLE DISAGREEING WITH THIS BUILDER, and it is a
       different crash from the one below on purpose: the message below names the at-keyword THE PAGE SHIPPED
       and tells its reader to build that interface, which is the wrong instruction here — the page shipped a
       spelling the standard says is already supported, and what is missing is the rule it was aliased ONTO.
       It cannot be reached by a page: only a row of the table above can put a name here. */
    if (at != pr->at_name) rule_alias_unbuilt_fail(pr->at_name, at);
    if (!b->unbuilt[0]) snprintf(b->unbuilt, sizeof b->unbuilt, "%s", pr->at_name);
    return JS_UNDEFINED;
}

/* The object for `pr`, whose enclosing rule is `parent_rule` (`top`: the build's top level), placed in its
   list; JS_UNDEFINED for a rule dropped. Owned. */
static JSValue rule_build_one(RuleBuild *b, bool top, JSValueConst parent_rule, const CssomRule *pr)
{
    JSValue list, rule;

    b->input += THREAD_WORK_CSSOM_BYTES_PER_RULE + strlen(pr->prelude) +
                (pr->block && !pr->block_worked ? strlen(pr->block) : 0);

    if (top) {
        list = JS_DupValue(b->ctx, b->top_list);
    } else {
        /* The enclosing rule was dropped, so this one has no list to go in and no parent to name. */
        if (JS_IsUndefined(parent_rule)) return JS_UNDEFINED;
        /* CSS Fonts 4 §6.9.1 "Basic syntax"'s FEATURE VALUE BLOCKS ARE CONSUMED INTO THE ENCLOSING RULE'S
           MAPS, AND THAT HAS TO HAPPEN HERE — AHEAD OF THE DROP BELOW. This is the only point in the parse
           that holds BOTH the child's serialized block and the parent's rule object, which is what a fill
           needs; `rule_from_parse` is handed the child and the parent's VALUE but is the wrong place for a
           reason that is not arrangement — it answers a rule OBJECT, and §12.2 makes these six not rules.
           `rule_type_has_child_rules(RULE_TYPE_FONT_FEATURE_VALUES)` IS FALSE AND MUST STAY FALSE, which is
           why the arm is a special case rather than a row of that predicate. CSSOM gives a
           `@font-feature-values` no `cssRules` at all — §12.2's IDL is `interface CSSFontFeatureValuesRule :
           CSSRule`, not `: CSSGroupingRule` — and `rule_new` refuses to allocate an empty child list precisely
           because an empty Array on a rule that holds no rules "would read as a list that happens to be
           empty, which is a different fact". So the drop below is the CORRECT answer for this rule's children
           and the fill is what has to come before it.
           GETTING THE ORDER WRONG LOSES EVERY FEATURE VALUE SILENTLY: the drop answers JS_UNDEFINED for each
           child, the rule keeps its six empty maps, `cssRules.length` is 1 and every `size` is 0 — a page
           reading a `@font-feature-values` that declares nothing where the sheet declared four blocks, with no
           crash anywhere and no count out of place. */
        if (enclosing_rule_type(parent_rule) == RULE_TYPE_FONT_FEATURE_VALUES) {
            if (pr->at_name)
                (void)rule_consume_feature_block(b->ctx, parent_rule, pr->at_name,
                                                 pr->has_block ? (pr->block ? pr->block : "") : NULL);
            /* CONSUMED OR DROPPED, THE ANSWER IS THE SAME HANDLE: a child that is one of the six became map
               entries and a child that is not is §6.9.1's "invalid and ignored", and neither is a rule. A
               handle is still pushed for it, which is cssom_parse_rules' own contract — "a builder keeping
               objects must return a handle for every rule it is told about, the ones it decided to drop
               included" — so that a block written inside a feature value block arrives as this one's child
               rather than as a top-level rule. */
            return JS_UNDEFINED;
        }
        /* THE ENCLOSING RULE CONTAINS NO RULES AT ALL, so this one is not in it either. An `@font-face`'s, a
           margin at-rule's and a `<keyframe-block>`'s body is CSS Syntax's `<declaration-list>`, which admits
           declarations and nothing else, so a rule written inside one is invalid and dropped — and it must be
           dropped HERE, because `rule_child_rules` asserts its receiver has a child list and none of those
           does. */
        if (!rule_type_has_child_rules(enclosing_rule_type(parent_rule)))
            return JS_UNDEFINED;
        list = rule_child_rules(b->ctx, parent_rule);
    }
    rule = rule_from_parse(b, pr, parent_rule);
    if (JS_IsException(rule) || JS_IsUndefined(rule)) {
        JS_FreeValue(b->ctx, list);
        JS_FreeValue(b->ctx, rule);
        return JS_UNDEFINED;
    }
    rule_list_put(b->ctx, list, array_len(b->ctx, list), JS_DupValue(b->ctx, rule));
    JS_FreeValue(b->ctx, list);
    if (top) b->n_top++;
    return rule;
}

static void *rule_built(void *ud, void *parent, const CssomRule *pr)
{
    RuleBuild *b = ud;
    uint32_t depth = (uint32_t)(uintptr_t)parent;
    JSValue parent_rule = JS_UNDEFINED, rule;

    if (depth) {
        DCHECK(depth <= array_len(b->ctx, b->chain),
               "the rule walk handed back a handle deeper than any rule this build has placed");
        parent_rule = JS_GetPropertyUint32(b->ctx, b->chain, depth - 1);
    }
    rule = rule_build_one(b, depth == 0, depth ? parent_rule : b->top_parent, pr);
    JS_FreeValue(b->ctx, parent_rule);
    rule_list_put(b->ctx, b->chain, depth, rule);
    return (void *)(uintptr_t)(depth + 1);
}

/* What CSSOM §6.4 declares for an at-rule this build recognizes and has no arm for: one row per at-keyword
 * that reaches rule_unbuilt_fail, so the crash is a lookup. Rule_unbuilt_fail asserts both directions: every row
 * names a registry at-keyword, and every at-keyword reaching the crash has a row. A name comes off this table in
 * the same diff that builds its interface. Reaching the crash is narrower than the registry minus what
 * rule_from_parse mints: a margin at-rule outside `@page` and a feature value block outside
 * `@font-feature-values` are invalid in context and dropped by the arms above, so they have no row.
 * Every section number carries its title, read off the specification. */
static const struct {
    const char *at;          /* the at-keyword, spelled as `at_rule_defined`'s registry spells it */
    const char *interface;   /* the CSSOM interface its specification declares */
    const char *where;       /* that declaration's spec, section NUMBER and section TITLE */
} RULE_UNBUILT[] = {
    /* SORTED BY at-keyword (ASCII), which the DCHECK below re-establishes on every crash. */
    { "font-palette-values","CSSFontPaletteValuesRule",
      "CSS Fonts 4 §12.3 \"The CSSFontPaletteValuesRule interface\"" },
    { "function",           "CSSFunctionRule",
      "CSS Mixins 1 §7.1 \"The CSSFunctionRule Interface\" — and its body's declarations are CSS Mixins 1 §7.2 \"The "
      "CSSFunctionDeclarations Interface\", which is a second object this one has to mint" },
};

/* The crash that names what to build: the at-rule the page shipped, its interface and the clause declaring it.
   The DFAILF format is asserted not to truncate (snprintf returns the length it wanted), because these rows
   are prose and a fixed bound had already cut the one sentence the crash exists to deliver. */
static void rule_unbuilt_fail(const char *name)
{
/* The substitutions after the name are the interface, its `where` citation and the action. */
#define RULE_UNBUILT_FMT                                                                                       \
    "CSSOM §6.4 has no interface built for the at-rule `@%s`, so a stylesheet containing one cannot be "        \
    "represented. CSSOM §6.4.4's CSSImportRule, §6.4.5's CSSGroupingRule, §6.4.7's CSSPageRule, " \
    "CSSOM §6.4.8's "            \
    "CSSMarginRule and CSSOM §6.4.9's CSSNamespaceRule, CSS Conditional 3 §7.2's CSSConditionRule, " \
    "CSS Conditional 3 §7.3's "           \
    "CSSMediaRule and CSS Conditional 3 §7.4's CSSSupportsRule, CSS Conditional 5 §9.1's CSSContainerRule, " \
    "CSS Fonts 5 §9.1's "   \
    "CSSFontFaceRule, CSS Animations 1 §6.2's CSSKeyframeRule and CSS Animations 1 §6.3's CSSKeyframesRule, "      \
    "CSS Cascade 5 §8.1's CSSLayerBlockRule and CSS Cascade 5 §8.2's CSSLayerStatementRule, " \
    "CSS Properties and Values API 1 §6.1's "    \
    "CSSPropertyRule, CSS Fonts 4 §12.2's CSSFontFeatureValuesRule, CSS Transitions 2 §3.3.1's "                  \
    "CSSStartingStyleRule, CSS View Transitions 2 §8.3.3's CSSViewTransitionRule, CSS Cascade 6 §4.1's "         \
    "CSSScopeRule, CSS Counter Styles 3 §9.2's CSSCounterStyleRule and CSS Anchor Positioning 1 §8.1's "        \
    "CSSPositionTryRule are built. The interface to "                                                         \
    "build is %s — %s. %s"

    static const char ACT_BUILD[] =
        "Mint it in rule_from_parse and strike its row off RULE_UNBUILT in the SAME diff — the second of this "
        "function's two asserts is what makes forgetting that half impossible. Do NOT skip the rule, because "
        "every index after it would then name a different rule than the page's";
    const unsigned n = (unsigned)(sizeof RULE_UNBUILT / sizeof RULE_UNBUILT[0]);
    unsigned i, hit = n;

    for (i = 0; i < n; i++) {
        DCHECK(i == 0 || strcmp(RULE_UNBUILT[i - 1].at, RULE_UNBUILT[i].at) < 0,
               "the CSSOM §6.4 unbuilt-interface table is not sorted by at-keyword, or holds one twice. A duplicate "
               "row is two answers to one question — able to name two different interfaces for the rule in "
               "front of the reader — and a row inserted out of order is a row inserted without reading its "
               "neighbours, which is how the duplicate gets in");
        DCHECK(at_rule_defined(RULE_UNBUILT[i].at),
               "the CSSOM §6.4 unbuilt-interface table names an at-keyword `at_rule_defined`'s registry does NOT "
               "recognise. The registry decides what CSS Syntax 3 §8 discards, so a row here for a name it does "
               "not hold describes an interface for a rule that never reaches this crash — the row is a "
               "recollection rather than a reading, which is exactly what this table replaced");
        if (strcmp(RULE_UNBUILT[i].at, name) == 0) hit = i;
    }
    if (hit == n) {
        DFAILF("`@%s` is in CSS Syntax 3 §8's recognized-at-rule registry, has no arm in rule_from_parse, and "
               "has NO ROW in the CSSOM §6.4 unbuilt-interface table — so this crash cannot say what to build. Add "
               "the row (interface, spec, section NUMBER and section TITLE, read off the specification and "
               "never recalled) in the same diff that finds "
               "this. THIS assert is the half that stops the list under-reporting, which it has done twice: "
               "it fires at the exact page that exposed the gap, which is the only moment anybody is looking",
               name);
        return;
    }
    DFAILF(RULE_UNBUILT_FMT, name, RULE_UNBUILT[hit].interface, RULE_UNBUILT[hit].where, ACT_BUILD);
#undef RULE_UNBUILT_FMT
}

static void build_begin(RuleBuild *b, JSValueConst chain)
{
    b->chain = chain;
    b->n_top = 0;
    b->input = 0;
    b->unbuilt[0] = '\0';
}

/* The object for `run`'s next rule at any depth, or part of a style rule's block spending up to `budget` bytes,
   charged as the rule text it was built from (core/timing/thread_work.h's CSSOM build). */
static CssomEmit build_next(RuleBuild *b, CssomRulesRun *run, size_t budget)
{
    ThreadWorkSpan tw;
    size_t before = b->input, worked = 0;
    CssomEmit e;

    thread_work_begin(&tw);
    e = cssom_rules_run_emit_next(run, rule_built, b, budget, &worked);
    b->input += worked;
    thread_work_charge(THREAD_WORK_CSSOM_BUILD, b->input - before);
    thread_work_end(&tw, THREAD_WORK_CSSOM_BUILD, b->input - before);
    return e;
}

/* Run one parse into `b`, and answer how many TOP-LEVEL rules it produced OBJECTS for.
   Named residual. Not covered: the parse and the build run to their end inside one call for the callers that
   cannot rest: a `<style>`'s sheet outside a load's parse (core/html/html_style_element.h's residual),
   replaceSync, insertRule and appendRule. Next diff: replaceSync holding the build in its step machine's state
   (core/css/css_sheet_build.h), as a load's `<style>` and core/html/html_link.c's process steps do. Its absence
   shows as a step overrunning the slice on a page whose script sets more than a quantum of sheet text. */
static unsigned build_run(RuleBuild *b, const char *text, size_t len)
{
    CssomRulesRun *run = cssom_rules_run_begin(text, len);
    JSValue chain = JS_NewArray(b->ctx);

    CHECK(!JS_IsException(chain), "cssom: OOM allocating a rule build's enclosing-rule chain");
    build_begin(b, chain);
    while (cssom_rules_run_parse_step(run)) {}
    while (build_next(b, run, SIZE_MAX) != CSSOM_EMIT_NONE) {}
    cssom_rules_run_end(run);
    JS_FreeValue(b->ctx, chain);
    return b->n_top;
}

void css_rule_build_sheet(JSContext *ctx, JSValueConst list, JSValueConst parent_sheet,
                          const char *text, size_t len)
{
    RuleBuild b;

    b.ctx = ctx;
    b.sheet = parent_sheet;
    b.top_parent = JS_NULL;
    b.top_list = list;
    build_run(&b, text, len);
    if (b.unbuilt[0]) rule_unbuilt_fail(b.unbuilt);
}

CssomEmit css_rule_build_sheet_step(JSContext *ctx, JSValueConst list, JSValueConst parent_sheet, JSValueConst chain,
                                    CssomRulesRun *run, size_t budget, size_t *pinput)
{
    RuleBuild b;
    CssomEmit more;

    DCHECK(JS_IsArray(chain), "a resting sheet build was stepped with no enclosing-rule chain");
    b.ctx = ctx;
    b.sheet = parent_sheet;
    b.top_parent = JS_NULL;
    b.top_list = list;
    build_begin(&b, chain);
    more = build_next(&b, run, budget);
    if (b.unbuilt[0]) rule_unbuilt_fail(b.unbuilt);
    *pinput = b.input;
    return more;
}

/* ---- CSSOM §6.4's INSERT A CSS RULE and REMOVE A CSS RULE ---------------------------------------------------------
*/
/* THE TYPE OF THE RULE AT `list[i]`, which is the only thing steps 5 and 6 ask about it. */
static uint16_t rule_type_at(JSContext *ctx, JSValueConst list, uint32_t i)
{
    JSValue rule = JS_GetPropertyUint32(ctx, list, i);
    const CssRuleData *r = rule_of(rule);
    uint16_t type;

    DCHECK(r != NULL, "a CSS rule list holds something that is not a CSS rule — CSSOM §6.4's insert is the one thing "
                      "that ever puts one in, and it asserts the same premise from the other side");
    type = r ? r->type : (uint16_t)RULE_TYPE_STYLE;
    JS_FreeValue(ctx, rule);
    return type;
}

/* THE ZONES A RULE OF THIS TYPE MAY OCCUPY — see the ZONE_ enum for the three sentences the table transcribes. */
static unsigned rule_zones(uint16_t type)
{
    if (type == RULE_TYPE_IMPORT) return ZONE_BIT(ZONE_IMPORT);
    if (type == RULE_TYPE_NAMESPACE) return ZONE_BIT(ZONE_NAMESPACE);
    /* THE ONE TYPE WITH TWO, and the GAP between them is as load-bearing as the bits: CSS Cascade 5 §6.4.4.2 allows a
       `@layer` statement before the prologue AND wherever a block at-rule is (which is wherever any rule is), and its
       note forbids exactly what lies between — "no @layer rules are allowed between @import and @namespace
       rules". */
    if (type == RULE_TYPE_LAYER_STATEMENT) return ZONE_BIT(ZONE_LEAD) | ZONE_BIT(ZONE_BODY);
    return ZONE_BIT(ZONE_BODY);
}

/* The EARLIEST zone `zones` admits that is not before `*pfloor`, TAKEN. False when there is none, which is the
   sequence the prologue does not match. Taking the earliest is never wrong and so this needs no search: a
   smaller floor admits every assignment a larger one does, so a greedy walk that fails has no assignment it
   could have missed. */
static bool zone_take(unsigned zones, int *pfloor)
{
    int z;

    DCHECK(zones != 0, "a CSS rule type may occupy NO zone of a style sheet — every rule this build makes is a "
                       "rule some sheet can hold, so an empty set is the zone table having lost a row");
    for (z = *pfloor; z < ZONE_N; z++)
        if (zones & ZONE_BIT(z)) { *pfloor = z; return true; }
    return false;
}

/* CSSOM §6.4 STEP 6 — "If new rule cannot be inserted into list at the zero-indexed position index due to
   constraints specified by CSS, then throw a HierarchyRequestError exception", whose own note is "For example,
   a CSS style sheet cannot contain an @import at-rule after a style rule."
     - `nested` set (CSSOM §6.4.5's insertRule, into a grouping rule): an `@import` and an `@namespace` cannot go
       inside one AT ALL — CSS Cascade 5 §2 and CSS Namespaces §2 both state their position relative to a STYLE
       SHEET, and neither is a rule a conditional group may contain.
     - `nested` unset: the sheet's rules must match the PROLOGUE the ZONE_ enum transcribes, so the constraint
       is that the insertion must not break it. Asking it of the RESULTING list is what makes both directions
       one walk: a style rule inserted at index 0 of a sheet holding an `@import` is refused by the same line
       that refuses an `@import` inserted after one, because each leaves the same list.
   CSS Paged Media §4.3's "the @page rule can only contain page properties and margin at-rules" is NOT asked
   here, and that is not an omission: step 3's parse runs with the enclosing rule already in hand (see
   `rule_from_parse`, which is reached from this algorithm and from the sheet parse alike), so a style rule
   written into an `@page` is dropped by CSS Syntax before step 5 counts the rules and the answer is step 5's
   SyntaxError. Asking again here would be an arm no input can reach. */
static bool insert_position_ok(JSContext *ctx, JSValueConst list, uint32_t index, uint16_t type, bool nested)
{
    uint32_t n, k;
    int zone_floor = ZONE_LEAD;

    /* A `@layer` is not among the two, and both halves of CSS Cascade 5 §6.4.4 say so: CSS Cascade 5 §6.4.4.2 admits
       the statement "everywhere @layer block at-rules are allowed", and CSS Cascade 5 §6.4.4.1 makes the block a
       conditional group rule with a true condition — which is a rule a conditional group rule may contain. */
    if (nested) return type != RULE_TYPE_IMPORT && type != RULE_TYPE_NAMESPACE;
    n = array_len(ctx, list);
    DCHECK(index <= n,
           "CSSOM §6.4 step 6 was asked about an index past the end of the rule list — step 2 refuses one before the "
           "parse even runs, and this step runs after it");
    /* THE RESULTING LIST, walked once: position k holds the new rule at `index` and the old list either side. */
    for (k = 0; k <= n; k++) {
        uint16_t t = k == index ? type : rule_type_at(ctx, list, k < index ? k : k - 1);

        if (!zone_take(rule_zones(t), &zone_floor)) return false;
    }
    return true;
}

/* CSSOM §6.4's "list contains anything other than @import at-rules, and @namespace at-rules" — the condition BOTH
   step 7 of insert and step 4 of remove are stated over, so it is one function reached from two places rather
   than two spellings of one sentence.
   IT IS ASKED OF THE ZONE TABLE AND NOT OF A SECOND ENUMERATION, and that is what makes it right for a rule
   CSSOM's sentence could not name. The two at-rules CSSOM lists ARE the sheet prologue as CSSOM knew it, and
   CSS Cascade 5 §6.4.4.2 later put a third rule in that same prologue — "such empty @layer rules are allowed
   before @import and @namespace rules (after the @charset rule, if any)". Reading CSSOM's two names literally
   would refuse `insertRule('@namespace ...')` into a sheet whose own text `@layer a; @import url(x);` PARSES
   as valid, which is the parse and the CSSOM algorithm disagreeing about one fact; the standard that knows
   `@layer` exists is the one that decides it. So the question asked is `can everything already in the list
   sit at or before the @namespace zone`, which answers CSSOM's own two names identically. */
static bool list_is_prologue_only(JSContext *ctx, JSValueConst list)
{
    const unsigned before = ZONE_BIT(ZONE_LEAD) | ZONE_BIT(ZONE_IMPORT) | ZONE_BIT(ZONE_NAMESPACE);
    uint32_t n = array_len(ctx, list), i;

    for (i = 0; i < n; i++)
        if (!(rule_zones(rule_type_at(ctx, list, i)) & before)) return false;
    return true;
}

JSValue css_rule_list_insert(JSContext *ctx, JSValueConst list, JSValueConst parent_sheet,
                             JSValueConst parent_rule, uint32_t index, const char *text, bool nested)
{
    RuleBuild b;
    JSValue scratch, built;
    unsigned n;

    DCHECK(JS_IsArray(list), "CSSOM §6.4's insert a CSS rule was given something that is not a CSS rule list");
    DCHECK(text != NULL, "CSSOM §6.4's insert a CSS rule was given no rule text");
    /* A cascade input moving while a layout job holds its record (core/css/css_cascade_pass.h) crashes at the write. */
    DCHECK(!css_cascade_record_is_held(),
           "CSSOM §6.4's INSERT A CSS RULE ran while css-cascade-5 §4.2 \"Cascaded Values\"' record "
           "was held by a layout job. A rule entering a sheet is a declaration entering the AUTHOR ORIGIN "
           "css-cascade-5 §6.2 \"Cascading Origins\" names, and every cascaded value this render has "
           "already served was the winner of a cascade over the sheet graph this write is replacing — "
           "nothing else in this engine can see that happen, because the tree version does not move "
           "for it. "
           "Layout reads the cascade and writes none of its inputs: find the write reached from inside "
           "a layout job's activation (core/layout/layout_job.h) and take it out of the walk");
    css_rule_sheet_written(parent_sheet);
    /* STEP 2, FIRST and before the parse, which is the order the algorithm states: a bad index throws even for
       text that would not have parsed. `index > length` and NOT `>=` — appending at the very end is LEGAL, and
       that asymmetry against remove's `>=` is the whole reason both are spelled out here. */
    if (index > array_len(ctx, list))
        return JS_ThrowDOMException(ctx, "IndexSizeError", "the index is past the end of the rule list");
    /* STEP 3 — "parse a CSS rule". CSS Syntax's parse-a-RULE is ONE rule and a syntax error for anything else,
       which is what a parse reporting a count other than one MEANS. It is built into a SCRATCH list so that a
       rule steps 5 and 6 refuse was never in the page's list at all. */
    scratch = JS_NewArray(ctx);
    CHECK(!JS_IsException(scratch), "cssom: the insertRule scratch list could not be allocated");
    b.ctx = ctx;
    b.sheet = parent_sheet;
    b.top_parent = parent_rule;
    b.top_list = scratch;
    n = build_run(&b, text, strlen(text));
    /* An at-rule with NO INTERFACE crashes here and does not become a refusal. Until CSSOM §6.4.4 and §6.4.9 landed
       the two names steps 5 and 6 single out were themselves unbuilt, so this site had to answer for them from
       the at-rule's NAME; both are rules now, the constraint steps below run on the OBJECT the parse made, and
       what is left at this line is only ever a capability to build. */
    if (b.unbuilt[0]) {
        JS_FreeValue(ctx, scratch);
        rule_unbuilt_fail(b.unbuilt);
        return JS_ThrowDOMException(ctx, "SyntaxError", "the rule could not be parsed as a single CSS rule");
    }
    /* STEP 4 — a syntax error with the nested flag set is parsed as a declaration block and, when it declares
       something, becomes a nested declarations rule; the flag is read as the parent's admitting one (see
       rule_admits_nested_declarations). */
    if (n != 1 && nested && rule_admits_nested_declarations(parent_rule)) {
        char *decls = cssom_serialize_declarations(text, strlen(text), CSSOM_BLOCK_UNRESTRICTED);

        if (decls && decls[0]) {
            JS_FreeValue(ctx, scratch);
            scratch = JS_NewArray(ctx);
            CHECK(!JS_IsException(scratch), "cssom: the insertRule scratch list could not be allocated");
            rule_list_put(ctx, scratch, 0, nested_declarations_rule_new(ctx, parent_sheet, parent_rule, decls));
            n = 1;
        }
        free(decls);
    }
    /* STEP 5 — "if new rule is a syntax error, throw a SyntaxError". Nothing parsed, more than one rule did, or
       the one that did was the type the spec itself drops (`@charset`), which is not a rule a page inserts. */
    if (n != 1) {
        JS_FreeValue(ctx, scratch);
        return JS_ThrowDOMException(ctx, "SyntaxError", "the rule could not be parsed as a single CSS rule");
    }
    built = JS_GetPropertyUint32(ctx, scratch, 0);
    JS_FreeValue(ctx, scratch);
    DCHECK(css_rule_is(built),
           "CSSOM §6.4's insert a CSS rule reached its constraint steps with something that is not a CSS rule");
    {
        const CssRuleData *nr = rule_of(built);

        DCHECK(nr != NULL, "CSSOM §6.4's insert a CSS rule lost the rule it just parsed");
        /* CSSOM §6.1.2 "The CSSStyleSheet Interface"'s `insertRule(rule, index)` STEP 5 — "If parsed rule is an @import
           rule, and the constructed flag is set, throw a SyntaxError DOMException." IT IS CSSOM §6.1.2's STEP AND IT
           IS ASKED HERE, because this is the only place the PARSED RULE exists. CSSOM §6.1.2 parses the text itself at
           its step 3 to ask this, and then hands the TEXT to CSSOM §6.4's insert at its step 6, which parses again;
           one parse gives the identical answer, and the member has nothing to ask the question with. THE SHEET IS
           ALREADY A PARAMETER, so the fact travels as a read of the receiver rather than as a flag threaded down —
           CSSOM §6.1.2's condition is about `this`, and `parent_sheet` IS `this` for the call this branch is reachable
           from. `!nested` IS WHAT KEEPS IT CSSOM §6.1.2's AND NOT CSSOM §6.4.5's. A grouping rule's insertRule is the
           nested call and CSSGroupingRule states no such step: an @import inside an `@media` is refused by step 6's
           prologue rank instead (CSS Cascade 5 §2 makes an @import valid only in a style sheet's prologue), and its
           `parent_sheet` is the CONTAINING sheet rather than the receiver, so reading the flag off it would be
           answering a question about a different object. */
        if (!nested && nr->type == RULE_TYPE_IMPORT && css_style_sheet_constructed(parent_sheet)) {
            JS_FreeValue(ctx, built);
            return JS_ThrowDOMException(ctx, "SyntaxError",
                                        "an @import rule cannot be inserted into a constructed CSSStyleSheet");
        }
        if (!insert_position_ok(ctx, list, index, nr->type, nested)) {          /* STEP 6 */
            JS_FreeValue(ctx, built);
            return JS_ThrowDOMException(ctx, "HierarchyRequestError",
                                        "a rule of this type cannot be inserted at this position");
        }
        /* STEP 7 — "if new rule is an @namespace at-rule, and list contains anything other than @import
           at-rules, and @namespace at-rules, throw an InvalidStateError". It is NOT step 6 restated: the
           position may be perfectly legal (an `@namespace` at index 0 of a sheet whose only other rule is a
           style rule passes the rank test) and the insertion is still refused, which is exactly what
           css/cssom/at-namespace.html asserts. */
        if (nr->type == RULE_TYPE_NAMESPACE && !list_is_prologue_only(ctx, list)) {
            JS_FreeValue(ctx, built);
            return JS_ThrowDOMException(ctx, "InvalidStateError",
                                        "an @namespace rule cannot be inserted into a style sheet that holds "
                                        "anything other than @import and @namespace rules");
        }
    }
    visual_update_document_changed(css_rule_node_document(built));   /* a visible effect */
    rules_insert_at(ctx, list, index, built);            /* STEP 8 */
    return JS_NewUint32(ctx, index);                     /* STEP 9 */
}

JSValue css_rule_list_delete(JSContext *ctx, JSValueConst list, JSValueConst parent_sheet, uint32_t index)
{
    JSValue old;

    DCHECK(JS_IsArray(list), "CSSOM §6.4's remove a CSS rule was given something that is not a CSS rule list");
    /* A cascade input moving while a layout job holds its record (core/css/css_cascade_pass.h) crashes at the write. */
    DCHECK(!css_cascade_record_is_held(),
           "CSSOM §6.4's REMOVE A CSS RULE ran while css-cascade-5 §4.2 \"Cascaded Values\"' record was held "
           "by a layout job. A rule leaving a sheet takes its declarations out of the AUTHOR ORIGIN "
           "css-cascade-5 §6.2 \"Cascading Origins\" names, and every cascaded value this render has "
           "already served was the winner of a cascade over the sheet graph this write is replacing — "
           "nothing else in this engine can see that happen, because the tree version does not move "
           "for it. "
           "Layout reads the cascade and writes none of its inputs: find the write reached from inside "
           "a layout job's activation (core/layout/layout_job.h) and take it out of the walk");
    css_rule_sheet_written(parent_sheet);
    /* STEP 2 — `index >= length`, the asymmetry against insert's `>`. */
    if (index >= array_len(ctx, list))
        return JS_ThrowDOMException(ctx, "IndexSizeError", "the index is at or past the end of the rule list");
    old = JS_GetPropertyUint32(ctx, list, index);        /* STEP 3 */
    DCHECK(css_rule_is(old), "CSSOM §6.4's remove a CSS rule found something that is not a CSS rule at its index");
    /* STEP 4 — "if old rule is an @namespace at-rule, and list contains anything other than @import at-rules,
       and @namespace at-rules, throw an InvalidStateError". The list is the one the rule is still IN, so the
       test includes the rule being removed, which is why a sheet of nothing but namespaces can lose one. */
    if (css_rule_is(old) && rule_of(old)->type == RULE_TYPE_NAMESPACE &&
        !list_is_prologue_only(ctx, list)) {
        JS_FreeValue(ctx, old);
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "an @namespace rule cannot be removed from a style sheet that holds "
                                    "anything other than @import and @namespace rules");
    }
    rules_remove_at(ctx, list, index);                   /* STEP 5 */
    rule_orphan(ctx, old);                           /* STEP 6 */
    JS_FreeValue(ctx, old);
    return JS_UNDEFINED;
}

/* CSSOM §6.4's REMOVE A CSS RULE, STEPS 2 AND 3, OVER AN UNKNOWN `index` — see css_rule.h for why the two steps are
   ONE question and why each link's key names a NUMBER rather than a rank.
   THE CHAIN ITSELF IS core/idl_index_arg.h's AND NOT THIS FILE'S. It was written out here first, and then the
   `item(index)` family turned out to ask the identical question of the identical Web IDL type — so the loop,
   the operation string, the example reading and the arm numbering moved to the one component every member of
   that family now shares, and this file keeps exactly what is CSSOM §6.4's: how many positions the algorithm admits
   (`>=` length, which is `array_len` positions — insert-a-CSS-rule's `>` length would be one more), and what
   the past-the-end world IS. That last part is why this wrapper exists rather than the two `deleteRule`s
   calling the chain themselves: step 2's answer is an EXCEPTION where every `item(index)` returns a value, and
   the algorithm that says so is written once.
   THE OPERATION STRING IS UNCHANGED, deliberately: a flow parked in the cold tier holds decisions keyed on it,
   and a chain that renamed its own questions would answer a resumed flow's recorded key with nothing. */
int css_rule_delete_index_run(JSContext *ctx, JSStepHdr *hdr, IdlIndexChain *c,
                              JSValueConst index_v, JSValueConst list, uint32_t *pindex)
{
    bool past_end = false;
    int rc;

    DCHECK(JS_IsArray(list), "CSSOM §6.4's remove a CSS rule was given something that is not a CSS rule list");
    rc = idl_index_chain_run(ctx, hdr, c, index_v, array_len(ctx, list),
                             CSS_RULE_REMOVE_INDEX_ALGORITHM, pindex, &past_end);
    if (rc)
        return rc;   /* parked at the fork */
    if (past_end) {
        /* EVERY POSITION ELIMINATED IS STEP 2'S OWN TRUE ARM: "If index is greater than or equal to length, then throw
           an "IndexSizeError" exception". Web IDL §3.2.4.6 unsigned long admits no value below 0, so "none of 0 ...
           length-1" and CSSOM §6.4's "greater than or equal to length" are the same statement about this value. */
        JS_ThrowDOMException(ctx, "IndexSizeError", "the index is at or past the end of the rule list");
        return JS_STEP_ABRUPT;
    }
    return 0;   /* *pindex is the position step 3's "the indexth item in list" names in this world */
}

/* ---- CSSOM §6.4's SERIALIZE A CSS RULE ----------------------------------------------------------------------------
*/
/* The serialization's growing text. It grows through lexbor_realloc, the C allocator plus the RAM floor's refusal
   edge (solver/reclaim.h), so a refusal inside a flow step sells the frontier's tail before the CHECK below is the
   answer; the bytes are freed with free(). The capacity is published only after the allocation returns. */
typedef struct { char *s; size_t len, cap; } RBuf;

static void rbuf_add_n(RBuf *b, const char *s, size_t n)
{
    if (b->len + n + 1 > b->cap) {
        size_t cap = b->cap ? b->cap * 2 : 64;
        char *grown;

        while (cap < b->len + n + 1) cap *= 2;
        grown = lexbor_realloc(b->s, cap);
        CHECK(grown != NULL, "cssom: OOM serializing a CSS rule");
        b->s = grown;
        b->cap = cap;
    }
    memcpy(b->s + b->len, s, n);
    b->len += n;
    b->s[b->len] = '\0';
}

static void rbuf_add(RBuf *b, const char *s) { rbuf_add_n(b, s, strlen(s)); }

/* "Indenting each item with two spaces" — every LINE of it, because an item may itself be a group rule whose
   serialization is several lines, and a browser indents the whole block rather than only its first line. */
static void rbuf_add_indented(RBuf *b, const char *s)
{
    const char *p = s;

    rbuf_add(b, "  ");
    for (; *p; p++) {
        rbuf_add_n(b, p, 1);
        if (*p == '\n') rbuf_add(b, "  ");
    }
}

/* One of the record's texts, copied out. NULL when the field is JS_NULL — a rule type that has no such text —
   or when the string conversion itself threw, which is the caller's pending exception.
   THE TWO ALLOCATION FAILURES BELOW GET DIFFERENT ANSWERS AND THAT IS THE DESIGN, so read this before making
   either line agree with the other: they are not two answers to one question, they are answers to two.
   `JS_ToCStringLen`'s failure arrives with a JS exception ALREADY MINTED. Given the `JS_IsString(v)` above,
   quickjs reaches exactly one residual failure — `js_alloc_string`, either through the rope's linearization or
   through the UTF-8 encode — and that function's own failure arm is `JS_ThrowOutOfMemory(ctx)`. So the NULL is
   a channel that already carries the fault, and the `bool` chain above it exists to carry it the rest of the
   way: `cssText`'s `return JS_EXCEPTION` is only well formed BECAUSE an exception is pending. Re-reporting that
   as a fatal CHECK would make this the one DOM member in the engine that aborts on an exception every other
   member propagates — the host overriding a decision that is quickjs's to make.
   The `malloc` has no such channel. It is an allocation THIS component performs and observes directly, with
   nothing minted for anyone to propagate, so a NULL for it would hand `cssText` a `JS_EXCEPTION` with no
   exception pending. That is check.h's "memory-allocation success", and it is the answer this file already
   gives at every other raw allocation it makes — the record's own calloc, the RBuf's realloc, the parse's
   collection array, the nested-rule array and the layer-name array. The split is not fatal-versus-recoverable;
   it is WHO OWNS THE EXCEPTION CHANNEL. */
static char *rule_text_copy(JSContext *ctx, JSValueConst v, size_t *plen)
{
    size_t len = 0;
    const char *c;
    char *out;

    *plen = 0;
    if (!JS_IsString(v)) return NULL;
    c = JS_ToCStringLen(ctx, &len, v);
    if (!c) return NULL;
    out = lexbor_malloc(len + 1);
    CHECK(out != NULL, "cssom: OOM copying a rule's text");
    memcpy(out, c, len);
    out[len] = '\0';
    JS_FreeCString(ctx, c);
    *plen = len;
    return out;
}

/* THE ASSERT'S HALF OF THE ONE BIT ABOVE, AND THE REASON IT IS A PREDICATE RATHER THAN A CLAUSE REPEATED AT
   EVERY SITE. `rule_text_copy` answers TWO questions with ONE NULL — "this record's field is not a string" and
   "the conversion threw" — and each of its asserting callers asks BOTH of it: the GUARD asks the first (there
   is no text, abandon the serialization and leave the pending exception to the caller) and the DCHECK asks the
   second (this record's field is a string, which is the engine's own logic). Written over the pointer alone,
   the DCHECK is decided by the stricter question and the whole cost lands on the other one — an OOM inside the
   conversion aborts the DEV build at a line whose guard beneath it already knows exactly what to do with it,
   and does so in the build where nothing is going wrong that release would not survive.
   So the two questions are split into two PREDICATES over the ONE bit rather than into two bits that could
   disagree. This is the DCHECK's, and it is not a weakening: it still fires for the whole of what every one of
   those messages says — a record whose field is not a string, with nothing pending — and it says nothing about
   allocation, which was never that invariant's business. Reading the exception is out of the question in a
   DCHECK condition (`JS_GetException` CLEARS it, and a condition compiled out in release must be
   side-effect-free), so the question asked is the one `JS_HasException` answers: was anything thrown.
   IT IS A MACRO AND NOT A `static inline`, for the reason every assert-only helper has to be one: release
   compiles a DCHECK to `(void)sizeof(cond)`, which type-checks the expression and never calls it, so a
   function here is DECLARED, referenced, and emitted nowhere — clang says so by name
   (`-Wunneeded-internal-declaration`) and a warning in a shared tree is every lane's. A macro expands at the
   site and leaves nothing behind. Both operands are evaluated once and a DCHECK condition is side-effect-free
   by contract, so there is no double-evaluation to guard against beyond the parentheses. */
#define RULE_TEXT_FIELD_WAS_STRING(ctx, p) ((p) != NULL || JS_HasException(ctx))

static bool rule_serialize(JSContext *ctx, JSValueConst rule, RBuf *out);

/* Every child of `rule`, serialized, in order, with the spec's own "filtering out empty strings" already done.
   `*pn` is how many survived; the caller frees the array and its entries. */
static char **rule_children_serialized(JSContext *ctx, JSValueConst rule, unsigned *pn)
{
    JSValue kids = rule_child_rules(ctx, rule);
    uint32_t n = array_len(ctx, kids), i;
    char **out = NULL;
    unsigned kept = 0;

    *pn = 0;
    if (n) {
        out = lexbor_calloc(n, sizeof(*out));
        CHECK(out != NULL, "cssom: OOM serializing a rule's nested rules");
    }
    for (i = 0; i < n; i++) {
        JSValue kid = JS_GetPropertyUint32(ctx, kids, i);
        RBuf kb = { NULL, 0, 0 };
        bool ok;

        DCHECK(css_rule_is(kid), "a CSS rule's child list holds something that is not a CSS rule");
        ok = rule_serialize(ctx, kid, &kb);
        JS_FreeValue(ctx, kid);
        if (ok && kb.s && kb.s[0]) out[kept++] = kb.s;
        else free(kb.s);
    }
    JS_FreeValue(ctx, kids);
    *pn = kept;
    return out;
}

static void serialized_free(char **v, unsigned n)
{
    unsigned i;

    for (i = 0; i < n; i++) free(v[i]);
    free(v);
}

/* CSSOM §6.4's CSSStyleRule arm, stated as five steps over three pieces — the PRELUDE, the declaration block and the
   nested rules. Step 2 is CSSOM §6.6's serialize-a-CSS-declaration-block, which is where the shorthand consolidation
   loop runs; step 3 is this rule's own `cssRules`, which CSS Nesting fills.
   IT IS ALSO §6.4.7's ARM, and that is a derivation rather than a reading: CSSOM §6.4's CSSPageRule entry is the
   single sentence "need to define how CSSPageRule is serialized", and this is the only arm the spec states for
   a rule whose body holds BOTH declarations and rules — which a page rule's is (page descriptors beside CSS
   Paged Media §4.3's margin at-rules) and which nothing else in CSSOM §6.4 is. Running it produces `@page { }` for
   `@page {}` and `@page :left { }` for `@page :left {}`, which is what css/cssom/cssom-pagerule.html asserts
   byte for byte and what every engine emits. So the two arms differ only in step 1's `s`, which is the caller's
   to build: a selector list for CSSOM §6.4.3 and `@page` plus its page selector list for CSSOM §6.4.7. */
static bool decls_and_rules_serialize(JSContext *ctx, const CssRuleData *r, JSValueConst rule,
                                      const char *prefix, size_t prefix_len, RBuf *out)
{
    size_t bl = 0;
    char *block, *decls;
    char **kids;
    unsigned nk, i;

    block = rule_text_copy(ctx, r->block_text, &bl);
    decls = block ? cssom_serialize_declarations(block, bl, CSSOM_BLOCK_UNRESTRICTED) : NULL;
    free(block);
    kids = rule_children_serialized(ctx, rule, &nk);
    rbuf_add_n(out, prefix, prefix_len);      /* STEP 1 */
    rbuf_add(out, " {");
    if (!decls && nk == 0) {                  /* STEP 4 */
        rbuf_add(out, " }");
    } else if (nk == 0) {                     /* STEP 5 */
        rbuf_add(out, " ");
        rbuf_add(out, decls);
        rbuf_add(out, " }");
    } else {
        /* "Otherwise: if decls is not null, prepend it to rules; for each rule in rules, append a newline
           followed by two spaces, then the rule; then append a newline followed by `}`." */
        if (decls) { rbuf_add(out, "\n"); rbuf_add_indented(out, decls); }
        for (i = 0; i < nk; i++) { rbuf_add(out, "\n"); rbuf_add_indented(out, kids[i]); }
        rbuf_add(out, "\n}");
    }
    free(decls);
    serialized_free(kids, nk);
    return true;
}

/* CSSOM §6.4's serialize a CSS rule, in its CSSStyleRule arm, opens with "the result of performing serialize
   a group of selectors on the rule's associated selectors" — the steps are CSSOM §6.4's and not §6.4.3's, which
   declares the interface and no serialization of its own. That is the text the parse kept and `selectorText =`
   replaces. */
static bool style_rule_serialize(JSContext *ctx, const CssRuleData *r, JSValueConst rule, RBuf *out)
{
    size_t sl = 0;
    char *sel = rule_text_copy(ctx, r->selector_text, &sl);
    bool ok;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, sel),
           "a CSSOM §6.4.3 style rule's serialized selector list is not a string, and nothing is pending — so this is "
           "the RECORD and not a conversion that threw. Both things that write one, the parse and "
           "`selectorText =`, store only what lexbor accepted");
    if (!sel) return false;
    ok = decls_and_rules_serialize(ctx, r, rule, sel, sl, out);
    free(sel);
    return ok;
}

/* CSSOM §6.4.7's step 1: `@page`, then — when the rule declares one — a SPACE and the PAGE SELECTOR LIST, which the
   record keeps in the canonical form core/css/css_at_rule_prelude.h produced. The space is inside the
   conditional, which is the whole of why `@page {}` reads back as `@page { }` and not as `@page  { }`. */
static bool page_rule_serialize(JSContext *ctx, const CssRuleData *r, JSValueConst rule, RBuf *out)
{
    size_t sl = 0;
    char *sel = rule_text_copy(ctx, r->selector_text, &sl);
    RBuf prefix = { NULL, 0, 0 };
    bool ok;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, sel),
           "a CSSOM §6.4.7 page rule's page selector list is not a string, and nothing is pending. `@page {}` "
           "declares "
           "the EMPTY one, which is the empty string — both writers store a string and neither stores nothing");
    if (!sel) return false;
    rbuf_add(&prefix, "@page");
    if (sl) { rbuf_add(&prefix, " "); rbuf_add_n(&prefix, sel, sl); }
    free(sel);
    ok = decls_and_rules_serialize(ctx, r, rule, prefix.s, prefix.len, out);
    free(prefix.s);
    return ok;
}

/* CSSOM §6.4's CSSKeyframesRule arm, WHICH THE SPEC STATES — unlike CSSOM §6.4.7's and CSSOM §6.4.8's, which had to be
 * derived. Its five pieces, and EVERY QUOTATION BELOW IS CSSOM §6.4's rather than the two sub-numbers just named:
 * "@keyframes" and a SPACE; "the serialization of the name attribute. If the attribute is a CSS wide keyword, or the
 * value default, or the value none, then it is serialized as a string. Otherwise, it is serialized as an identifier.";
 * the string " { "; "the result of performing serialize a CSS rule on each rule in the rule's cssRules list, separated
 * by a newline and indented by two spaces"; "a newline, followed by the string "}"". THE ONE PLACE THIS DIVERGES FROM
 * A LITERAL READING IS THE NEWLINE AFTER `{`, and the section says why. Read literally, the fourth piece is a
 * SEPARATOR, so the first child would sit on the brace line (`@keyframes foo { 0% { … }`) and every engine instead
 * emits a newline there; CSSOM §6.4 attaches its own note to this very arm — "The 'indented by two spaces' bit matches
 * browsers, but needs work, see #5494" — which is the spec deferring to what browsers emit for exactly this piece of
 * exactly this arm. So each child is a newline, two spaces and the child, which is also the shape the CSSMediaRule arm
 * below produces and the shape `@keyframes bar { }` collapses to in css/cssom/CSSKeyframesRule.html's
 * whitespace-insensitive assertion. A KEYFRAMES RULE'S CHILDREN ARE NOT FILTERED FOR EMPTINESS the way CSSOM §6.4.5's
 * are: this arm names no "filtering out empty strings" step, and it does not need one — every child is a
 * CSSKeyframeRule and every CSSKeyframeRule serializes to at least its keyText and a brace pair. THE SECOND DIVERGENCE
 * IS THE FIRST PIECE, AND IT IS A SECTION THE ARM PREDATES. This arm says "The literal string "@keyframes "" because
 * when it was written that was the only spelling; CSS Compatibility Standard §3.1 "CSS At-rules" then made
 * `@-webkit-keyframes` a second one that "must be supported", and said nothing about how the resulting rule
 * serializes. A literal reading would emit `@keyframes` for a rule the page wrote with the prefix, which is a
 * `cssText` that does not round-trip through the parse it came from; real Chrome 148.0.7778.167 emits the written
 * spelling for exactly that reason. So the piece is the rule's OWN at-keyword, which is the same string the literal
 * names for every rule that was written unprefixed. */
static bool keyframes_rule_serialize(JSContext *ctx, const CssRuleData *r, JSValueConst rule, RBuf *out)
{
    size_t nl = 0, kwl = 0;
    char *name = rule_text_copy(ctx, r->keyframes_name, &nl);
    char *keyword = rule_text_copy(ctx, r->at_name, &kwl);
    char **kids;
    char *piece;
    unsigned nk, i;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, name),
           "a CSS Animations §6.3 keyframes rule's name is not a string, and nothing is pending. "
           "CSS Animations 1 §3's grammar "
           "has no arm without a `<keyframes-name>` so the creator refuses a prelude that lacks one, and "
           "CSS Animations 1 §6.3.2's setter stores a string");
    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, keyword),
           "a CSS Animations §6.3 keyframes rule's at-keyword is not a string, and nothing is pending — so the "
           "rule was minted somewhere other than `keyframes_rule_new`, which is its one creator and stores "
           "either `keyframes` or the CSS Compatibility §3.1 spelling the page wrote. The serialization would "
           "otherwise have to guess which of the two spellings the page's own stylesheet used");
    if (!name || !keyword) { free(name); free(keyword); return false; }
    /* THE THREE EXCLUSIONS ARE THE `<keyframes-name>` GRAMMAR'S OWN, so they are asked of the one entry that holds
       them (core/css/css_at_rule_prelude.h) rather than restated here — the parse REFUSES exactly this set and the
       serialization QUOTES exactly this set, and that is what makes `cssText` re-parse as the rule it came from. A
       name the parse would have refused reaches this branch because CSS Animations 1 §6.3.2's setter runs no grammar,
       which is what makes `rule.name = 'initial'` read back as `@keyframes "initial"`. */
    piece = css_prelude_keyframes_name_excluded(name) ? css_serialize_string(name, nl)
                                                      : css_serialize_identifier(name, nl);
    free(name);
    kids = rule_children_serialized(ctx, rule, &nk);
    rbuf_add(out, "@");
    rbuf_add(out, keyword);
    rbuf_add(out, " ");
    free(keyword);
    rbuf_add(out, piece);
    free(piece);
    rbuf_add(out, " { \n");
    for (i = 0; i < nk; i++) { rbuf_add_indented(out, kids[i]); rbuf_add(out, "\n"); }
    rbuf_add(out, "}");
    serialized_free(kids, nk);
    return true;
}

/* CSSOM §6.4's CSSKeyframeRule arm, also stated: "The keyText. The string " { ". The result of performing serialize
   a CSS declaration block on the rule's associated declarations. If the rule is associated with one or more
   declarations, the string " ". The string "}"." So `0% { top: 0px; }`, which css/cssom/CSSKeyframesRule.html
   asserts byte for byte on every rule it touches, and `0% { }` for the block that declares nothing, which is
   what css/cssom/CSSRuleList-appendRule-keyframe-001-crash.html appends.
   THE CONDITIONAL SPACE IS THE WHOLE OF WHY THIS IS NOT THE `@font-face` ARM: there the space belongs to the
   declarations and here it belongs to the closing brace, so an empty block is `0% { }` and not `0% {  }`. */
static bool keyframe_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    size_t kl = 0, bl = 0;
    char *keys = rule_text_copy(ctx, r->selector_text, &kl);
    char *block, *decls;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, keys),
           "a CSS Animations §6.2 keyframe rule's keyText is not a string, and nothing is pending. "
           "CSS Animations 1 §3's "
           "`<keyframe-selector>#` has no empty arm, so both writers — the parse and `keyText =` — store a "
           "non-empty canonical list or refuse");
    if (!keys) return false;
    block = rule_text_copy(ctx, r->block_text, &bl);
    /* UNRESTRICTED, like every other arm, and that is the point of filtering on the WRITE side: the stored text is
       already what CSS Animations 1 §3 admits, so a serialization that asked again would be a second reader deciding
       for itself — which is the shape css_style_declaration.h's restriction exists to avoid. */
    decls = block ? cssom_serialize_declarations(block, bl, CSSOM_BLOCK_UNRESTRICTED) : NULL;
    free(block);
    rbuf_add_n(out, keys, kl);
    free(keys);
    rbuf_add(out, " { ");
    if (decls) { rbuf_add(out, decls); rbuf_add(out, " "); }
    rbuf_add(out, "}");
    free(decls);
    return true;
}

/* CSSOM §6.4's CSSMediaRule arm, from its second piece on: a SPACE and "{", a newline, then each nested rule
   (filtering out empty strings, indented by two spaces, joined with newline), a newline and "}".
   THE FINAL NEWLINE BELONGS TO THE ITEMS AND NOT TO THE CLOSING BRACE, which is what makes `@media print {}`
   serialize as "@media print {\n}" rather than "@media print {\n\n}" — the shape every engine produces and the
   one css/cssom/serialize-media-rule.html asserts byte for byte, `@media {}`'s two spaces included.
   IT IS ALSO CSS Cascade 5 §8.1's ARM, AND THAT IS A DERIVATION WITH A NORMATIVE SENTENCE UNDER IT rather than a
   resemblance: CSSOM §6.4 states no arm for CSSLayerBlockRule at all, and CSS Cascade 5 §6.4.4.1 says "such @layer
   block rules have the same restrictions and PROCESSING as a conditional group rule [CSS-CONDITIONAL-3] with a true
   condition" — of which CSSOM §6.4 states exactly one. It is NOT `decls_and_rules_serialize`'s shape, and the
   difference is the BODY: that arm is for a rule holding declarations BESIDE rules (CSSOM §6.4.3's and §6.4.7's),
   and a `@layer` block's body is CSS Cascade 5 §6.4.4.1's `<rule-list>` with no declarations in it at all. So the two
   rules differ only in step 1's PREFIX, which is the caller's to build. */
static bool group_rules_serialize(JSContext *ctx, JSValueConst rule, const char *prefix, size_t prefix_len,
                                  RBuf *out)
{
    char **kids;
    unsigned nk, i;

    DCHECK(prefix != NULL, "a group rule was serialized with no prefix — every caller writes its at-keyword "
                           "first, so a null is a buffer that was never appended to");
    kids = rule_children_serialized(ctx, rule, &nk);
    rbuf_add_n(out, prefix, prefix_len);
    rbuf_add(out, " {\n");
    for (i = 0; i < nk; i++) { rbuf_add_indented(out, kids[i]); rbuf_add(out, "\n"); }
    rbuf_add(out, "}");
    serialized_free(kids, nk);
    return true;
}

/* HOW MANY `<container-condition>`s the rule declares — the flat Array's length halved, asserted even. */
static uint32_t container_count(JSContext *ctx, const CssRuleData *r)
{
    uint32_t n = array_len(ctx, r->container_conditions);

    DCHECK(JS_IsArray(r->container_conditions),
           "an `@container` rule's condition list is not an Array — its one creator builds one before the rule "
           "is handed to anybody, and the freeze means nothing replaces it");
    DCHECK((n % 2) == 0 && n > 0,
           "an `@container` rule's condition list holds an ODD or EMPTY number of strings. It is a flat list "
           "of `name, query` PAIRS, so an odd length is a writer that appended one half of a condition, and "
           "an empty one is a rule the `#` multiplier cannot have produced");
    return n / 2;
}

/* One half of condition `i` — `half` 0 for CSS Conditional 5 §9.1's `name` and 1 for its `query`. OWNED. */
static char *container_part(JSContext *ctx, const CssRuleData *r, uint32_t i, unsigned half)
{
    JSValue v = JS_GetPropertyUint32(ctx, r->container_conditions, 2 * i + half);
    size_t l = 0;
    char *out = rule_text_copy(ctx, v, &l);

    JS_FreeValue(ctx, v);
    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, out),
           "an `@container` rule's condition list holds something that is not a string, and nothing is pending. "
           "Its one creator fills the list from core/css/css_at_rule_prelude.h and then FREEZES it");
    return out;
}

/* CSS Conditional 5 §9.1 "The CSSContainerRule interface"'s `dictionary CSSContainerCondition { required
   CSSOMString name; required CSSOMString query; }`. Both members are required, so each is present on every entry.
   `conditions` is not [SameObject], so each get mints new dictionaries. */
static const IdlDictMember CONTAINER_CONDITION_MEMBERS[] = {
    { "name",  IDL_DOMSTRING, true, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    { "query", IDL_DOMSTRING, true, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
};
static const IdlDictDecl CONTAINER_CONDITION = {
    "CSSContainerCondition", CONTAINER_CONDITION_MEMBERS,
    (int)(sizeof CONTAINER_CONDITION_MEMBERS / sizeof *CONTAINER_CONDITION_MEMBERS)
};

static JSValue container_condition_dict(JSContext *ctx, const char *name, const char *query)
{
    JSValue vals[] = { JS_NewString(ctx, name), JS_NewString(ctx, query) };

    return idl_dict_to_js(ctx, &CONTAINER_CONDITION, vals);
}

/* CSS Conditional 5 §9.1's `conditionText`, WHICH IS A CSSContainerRule-SPECIFIC REDEFINITION of
   CSS Conditional 3 §7.2's, given there as an algorithm rather than as a stored string: join the conditions with ", ",
   and within each, emit the name if it is not empty, then a single space if the query is also not empty, then the
   query. THAT IS NOT THE SAME AS THE PRELUDE THE PAGE WROTE, and the difference is the point of running the algorithm
   rather than storing the span: the name comes back through CSSOM §2.1's serialize-an-identifier and the separators
   are normalised, so `@container CARD ( width > 0px ),foo` reads back with one space after the name and ", " between
   the conditions while the query inside each keeps every byte the author typed. OWNED. */
static char *container_condition_text(JSContext *ctx, const CssRuleData *r)
{
    uint32_t n = container_count(ctx, r), i;
    RBuf out = { NULL, 0, 0 };

    for (i = 0; i < n; i++) {
        char *name = container_part(ctx, r, i, 0);
        char *query = container_part(ctx, r, i, 1);

        if (!name || !query) { free(name); free(query); free(out.s); return NULL; }
        if (i) rbuf_add(&out, ", ");
        if (name[0]) {
            rbuf_add(&out, name);
            if (query[0]) rbuf_add(&out, " ");
        }
        rbuf_add(&out, query);
        free(name);
        free(query);
    }
    /* An `RBuf` nothing was appended to holds a NULL, and the empty string is not a `conditionText` this rule can have
       — the `!` in CSS Conditional 5 §5.4's `<container-condition>` refuses a condition with neither term — so the
       loop above has written at least one byte per condition and there is at least one condition. */
    DCHECK(out.s != NULL,
           "an `@container` rule serialized its condition text to NOTHING. CSS Conditional 5 §5.4's `[ "
           "<container-name>? "
           "<container-query>? ]!` admits no condition in which both terms are empty, so an empty result "
           "means a rule was built from a prelude the grammar refuses");
    return out.s;
}

/* CSSOM §6.4's CSSMediaRule arm's step 1: "@media", a SPACE, and the media query list. The space is UNCONDITIONAL here
   where CSSOM §6.4.7's and CSS Cascade 5 §8.1's are not, and the grammars are why: `@media`'s `<media-query-list>`
   always exists (an absent one is the EMPTY list, which is what `@media {}`'s two spaces are), while a page selector
   list and a `<layer-name>` are `?` — optional productions with no separator to write when they are not there. */
static bool media_rule_serialize(JSContext *ctx, const CssRuleData *r, JSValueConst rule, RBuf *out)
{
    char *text = media_list_text(ctx, r->media);
    RBuf prefix = { NULL, 0, 0 };
    bool ok;

    if (!text) return false;
    rbuf_add(&prefix, "@media ");
    rbuf_add(&prefix, text);
    free(text);
    ok = group_rules_serialize(ctx, rule, prefix.s, prefix.len, out);
    free(prefix.s);
    return ok;
}

/* THE `<layer-name>`s A RULE DECLARES, read back out of the frozen Array. `*pn` is how many, and ZERO IS AN
   ANSWER — CSS Cascade 5 §6.4.2.1's anonymous layer, which only `@layer { }` has — which is why the FAILURE
   is the return value and not an empty list: a caller that read "no names" out of a string conversion that threw would
   print `@layer {` for a rule that declares one, and that is a plausible datum rather than a crash. False leaves the
   caller's pending exception. OWNED on true: the caller frees the array and its entries. */
static bool rule_layer_names(JSContext *ctx, const CssRuleData *r, char ***pv, unsigned *pn)
{
    uint32_t n = array_len(ctx, r->layer_names), i;
    char **out;

    DCHECK(JS_IsArray(r->layer_names),
           "an `@layer` rule's layer name list is not an Array — both creators build one before the rule is "
           "handed to anybody, and nothing replaces it");
    *pv = NULL;
    *pn = 0;
    if (!n) return true;
    out = lexbor_calloc(n, sizeof(*out));
    CHECK(out != NULL, "cssom: OOM reading an `@layer` rule's layer names");
    for (i = 0; i < n; i++) {
        JSValue v = JS_GetPropertyUint32(ctx, r->layer_names, i);
        size_t l = 0;

        out[i] = rule_text_copy(ctx, v, &l);
        JS_FreeValue(ctx, v);
        DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, out[i]),
               "an `@layer` rule's layer name list holds something that is not a string, and nothing is "
               "pending. The one creator fills it from core/css/css_at_rule_prelude.h's serialized names and "
               "then FREEZES it");
        if (!out[i]) { serialized_free(out, i); return false; }
    }
    *pv = out;
    *pn = n;
    return true;
}

/* CSS Cascade 5 §8.1's arm, DERIVED. CSSOM §6.4 states none, so the pieces come from CSS Cascade 5 §6.4.4.1's own
   grammar (`@layer <layer-name>? { <rule-list> }`) laid over the one arm CSSOM §6.4 does state for a conditional group
   rule: the at-keyword, the name when the rule declares one, and the group body above. THE SPACE IS INSIDE THE
   CONDITIONAL, which is the whole of why `@layer {}` reads back as "@layer {\n}" and not as "@layer {\n}" — the `?` in
   the grammar means there is no separator to write for a rule that declares no name, which is the identical reason
   CSSOM §6.4.7's `@page {}` has one space and not two. */ /* CSS Conditional 5 §5.4's `@container`, THROUGH THE SAME
   ARM AND ON THE SAME DERIVATION AS `@layer`'s. CSSOM §6.4 states no arm for CSSContainerRule either — it predates the
   interface — and CSS Conditional 5 §5.4's first sentence supplies the one it would have: "The @container rule is a
   CONDITIONAL GROUP RULE whose condition contains a container query", and CSSOM §6.4 states exactly one arm for a
   conditional group rule. So this differs from the `@media` arm above it only in step 1's PREFIX. THE PREFIX IS THE
   `conditionText` ALGORITHM AND NOT THE STORED PRELUDE, which is what makes `cssText` re-parse as the rule it came
   from: CSS Conditional 5 §9.1 defines that algorithm to reproduce a `<container-condition>#`, name through
   CSSOM §2.1's serialize-an-identifier and conditions joined by CSSOM §2.1's ", ", so running it is how the
   serialization and the attribute cannot disagree about one rule. */
static bool container_rule_serialize(JSContext *ctx, const CssRuleData *r, JSValueConst rule, RBuf *out)
{
    RBuf prefix = { NULL, 0, 0 };
    char *text = container_condition_text(ctx, r);
    bool ok;

    if (!text) return false;
    rbuf_add(&prefix, "@container ");
    rbuf_add(&prefix, text);
    free(text);
    ok = group_rules_serialize(ctx, rule, prefix.s, prefix.len, out);
    free(prefix.s);
    return ok;
}

/* CSS Conditional 3 §7.4's arm, DERIVED the same way CSS Cascade 5 §8.1's below it is and from the same place:
   CSSOM §6.4's serialize-a-CSS-rule states no arm for CSSSupportsRule at all — its list runs CSSStyleRule,
   CSSImportRule, CSSMediaRule, CSSFontFaceRule, CSSPageRule, CSSNamespaceRule, CSSKeyframesRule, CSSKeyframeRule and
   stops — so the shape comes from the one arm it DOES state for a conditional group rule, CSS Conditional 3 §7.3's,
   with step 1's prefix replaced. The prefix is the at-keyword, a SPACE and the condition: `@supports`'s
   `<supports-condition>` is not an optional production (`@supports {}` matches no arm of CSS Conditional 3 §6's
   grammar and is dropped before it can be serialized), so the space is unconditional exactly as `@media`'s is. */
static bool supports_rule_serialize(JSContext *ctx, const CssRuleData *r, JSValueConst rule, RBuf *out)
{
    RBuf prefix = { NULL, 0, 0 };
    const char *text = JS_ToCString(ctx, r->supports_text);
    bool ok;

    if (!text) return false;
    rbuf_add(&prefix, "@supports ");
    rbuf_add(&prefix, text);
    JS_FreeCString(ctx, text);
    ok = group_rules_serialize(ctx, rule, prefix.s, prefix.len, out);
    free(prefix.s);
    return ok;
}

static bool layer_block_rule_serialize(JSContext *ctx, const CssRuleData *r, JSValueConst rule, RBuf *out)
{
    RBuf prefix = { NULL, 0, 0 };
    char **names;
    unsigned n;
    bool ok;

    if (!rule_layer_names(ctx, r, &names, &n)) return false;
    DCHECK(n <= 1, "a CSS Cascade 5 §8.1 layer block rule declares more than one `<layer-name>` — "
                   "CSS Cascade 5 §6.4.4.1's grammar "
                   "is `<layer-name>?`, and its creator refuses a prelude carrying a list");
    rbuf_add(&prefix, "@layer");
    if (n) { rbuf_add(&prefix, " "); rbuf_add(&prefix, names[0]); }
    serialized_free(names, n);
    ok = group_rules_serialize(ctx, rule, prefix.s, prefix.len, out);
    free(prefix.s);
    return ok;
}

/* CSS Cascade 5 §8.2's arm, DERIVED the same way and from the same place: CSSOM §6.4 states none, so the pieces are
   CSS Cascade 5 §6.4.4.2's own grammar `@layer <layer-name>#;` — the at-keyword, a SPACE, the names through
   CSSOM §2.1's serialize-a-comma-separated-list (", "), and the SEMICOLON that makes it a statement at-rule. The space
   is unconditional here and conditional in the arm above because the multipliers differ: `#` has no zero-length arm,
   so a statement rule always declares at least one name and its creator refuses a prelude that does not. */
static bool layer_statement_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    char **names;
    unsigned n, i;

    if (!rule_layer_names(ctx, r, &names, &n)) return false;
    DCHECK(n >= 1, "a CSS Cascade 5 §8.2 layer statement rule declares NO `<layer-name>` — CSS Cascade 5 §6.4.4.2's "
                   "`#` multiplier "
                   "has no zero-length arm, and its creator refuses a prelude with no name in it");
    rbuf_add(out, "@layer ");
    for (i = 0; i < n; i++) {
        if (i) rbuf_add(out, ", ");
        rbuf_add(out, names[i]);
    }
    serialized_free(names, n);
    rbuf_add(out, ";");
    return true;
}

/* CSS Transitions 2 §3.3.1's arm, DERIVED the way `supports_rule_serialize` and `layer_block_rule_serialize` are and
   from the same place: CSSOM §6.4's serialize a CSS rule states no arm for CSSStartingStyleRule at all — its list
   runs CSSStyleRule, CSSImportRule, CSSMediaRule, CSSFontFaceRule, CSSPageRule, CSSNamespaceRule, CSSKeyframesRule,
   CSSKeyframeRule and stops — so the shape comes from the one arm it DOES state for a grouping rule, with step 1's
   prefix replaced. THE PREFIX IS THE AT-KEYWORD ALONE AND NOTHING FOLLOWS IT, which is neither of the two shapes
   beside it: `@media`'s space is unconditional because a media query list always exists, and `@layer`'s is
   conditional because `<layer-name>?` is an optional production whose absence must be tested for.
   CSS Transitions 2 §3.3 gives this rule no prelude in its grammar at all, so there is no production here to be
   present or absent and no separator that could ever be written. `CssRuleData` is not taken:
   CSS Transitions 2 §3.3.1 declares no member, so this rule stores nothing a serialization could read. */
static bool starting_style_rule_serialize(JSContext *ctx, JSValueConst rule, RBuf *out)
{
    return group_rules_serialize(ctx, rule, "@starting-style", sizeof "@starting-style" - 1, out);
}

/* CSS Fonts 4 §12.2's arm, DERIVED for the reason `starting_style_rule_serialize` above and
 * `layer_block_rule_serialize` are: CSSOM §6.4's serialize a CSS rule states no arm for
 * CSSFontFeatureValuesRule at all — its list runs CSSStyleRule, CSSImportRule, CSSMediaRule, CSSFontFaceRule,
 * CSSPageRule, CSSNamespaceRule, CSSKeyframesRule, CSSKeyframeRule and stops — so the shape is the one arm it
 * DOES state for a rule with a prelude and a body, with step 1's prefix replaced.
 *
 * IT IS BUILT OUT OF THE SIX MAPS AND NOT OUT OF A STORED BLOCK TEXT, AND THAT IS WHAT MAKES IT LIVE. Every
 * other rule in this file serializes a block it stored at the parse; §12.2's maps are MUTABLE — `set`, `delete`
 * and `clear` — so a stored text would be a second copy of the feature values, correct until the first write
 * and then silently disagreeing with what `get` answers. There is no such text on the record for that reason
 * (see `rule_from_parse`'s arm).
 *
 * A MAP THAT HOLDS NOTHING CONTRIBUTES NO BLOCK, which is the same decision CSSOM §6.6 makes about an empty
 * declaration block ("the serialization of an empty CSS declaration block is the empty string") and is what a
 * browser prints: a rule whose `@annotation` is empty does not serialize `@annotation { }`. A rule ALL of whose
 * maps are empty therefore serializes as the at-keyword, the prelude and an empty body, which is the same shape
 * `@media print { }` takes. */
static bool font_feature_values_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    unsigned i;

    DCHECK(JS_IsString(r->font_family),
           "a `@font-feature-values` rule holds no `fontFamily` — its creator refuses a prelude outside "
           "CSS Fonts 4 §6.9.1's `<font-family-name>#` and stores the canonical serialization of every one it "
           "accepts, so a rule that exists has one");
    DCHECK(JS_IsArray(r->feature_maps),
           "a `@font-feature-values` rule holds no map list — rule_new mints one for every rule of this type "
           "before it is handed to anybody, and nothing replaces it");
    rbuf_add(out, "@font-feature-values ");
    {
        const char *family = JS_ToCString(ctx, r->font_family);

        if (!family) return false;
        rbuf_add(out, family);
        JS_FreeCString(ctx, family);
    }
    rbuf_add(out, " {");
    for (i = 0; i < FEATURE_MAPS_N; i++) {
        JSValue map = JS_GetPropertyUint32(ctx, r->feature_maps, i);
        char *block = css_font_feature_values_map_serialize(ctx, map);

        JS_FreeValue(ctx, map);
        if (!block) continue;   /* an empty map declares nothing — see the banner */
        rbuf_add(out, " ");
        rbuf_add(out, block);
        free(block);
    }
    rbuf_add(out, " }");
    return true;
}

/* ---- css-counter-styles-3 §9.2's CSSCounterStyleRule ---------------------------------------------------- */

/* Descriptor `d`'s serialized value in `block` (the rule's `block_text`, or a block a setter is building), or
   NULL where it declares none. Owned. */
static char *counter_style_block_value(const char *block, CssCounterStyleDescriptor d)
{
    return cssom_declared_descriptor_value(block, strlen(block), css_counter_style_descriptor_name(d),
                                           CSSOM_BLOCK_COUNTER_STYLE);
}

static char *counter_style_descriptor_text(JSContext *ctx, const CssRuleData *r, CssCounterStyleDescriptor d)
{
    size_t bl = 0;
    char *block = rule_text_copy(ctx, r->block_text, &bl), *v;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, block),
           "an `@counter-style` rule's descriptor block is not a string; its constructor always writes one");
    if (!block) return NULL;
    v = counter_style_block_value(block, d);
    free(block);
    return v;
}

/* The block holding `v[d]` for each descriptor that has one, each `name: value;` in the descriptors' enum
   order (Blink's cssText order), joined by single spaces. Owned; "" for none. */
static char *counter_style_block_text(char *const v[CSS_CS_DESCRIPTOR_N])
{
    RBuf b = { NULL, 0, 0 };
    int d;

    rbuf_add(&b, "");
    for (d = 0; d < CSS_CS_DESCRIPTOR_N; d++) {
        if (!v[d]) continue;
        if (b.len) rbuf_add(&b, " ");
        rbuf_add(&b, css_counter_style_descriptor_name((CssCounterStyleDescriptor)d));
        rbuf_add(&b, ": ");
        rbuf_add(&b, v[d]);
        rbuf_add(&b, ";");
    }
    return b.s;
}

static void counter_style_values_free(char *v[CSS_CS_DESCRIPTOR_N])
{
    int d;

    for (d = 0; d < CSS_CS_DESCRIPTOR_N; d++) free(v[d]);
}

/* css-counter-styles-3 §9.2's CSSCounterStyleRule over the prelude and the descriptor body the parse
   serialized under CSSOM_BLOCK_COUNTER_STYLE. A prelude outside §3's <counter-style-name> (or naming §3's
   non-overridable styles) makes the rule invalid and it is dropped; an invalid descriptor was already dropped
   from the body, which §3 says leaves the rule valid. */
static JSValue counter_style_rule_new(JSContext *ctx, JSValueConst parent_style_sheet, JSValueConst parent_rule,
                                      const char *prelude, const char *block_text)
{
    char *v[CSS_CS_DESCRIPTOR_N];
    char *name = css_counter_style_prelude_name(prelude, strlen(prelude), true), *block;
    JSValue obj;
    int d;

    if (!name) return JS_UNDEFINED;
    for (d = 0; d < CSS_CS_DESCRIPTOR_N; d++) v[d] = counter_style_block_value(block_text, (CssCounterStyleDescriptor)d);
    block = counter_style_block_text(v);
    counter_style_values_free(v);
    obj = rule_new(ctx, PROTO_COUNTER_STYLE, RULE_TYPE_COUNTER_STYLE, parent_style_sheet, parent_rule);
    if (!JS_IsException(obj)) {
        rule_set(ctx, obj, counter_style_name, JS_NewString(ctx, name));
        rule_set(ctx, obj, block_text, JS_NewString(ctx, block));
    }
    free(name);
    free(block);
    return obj;
}

/* Blink's CSSCounterStyleRule::cssText (css-counter-styles-3 leaves it unspecified): `@counter-style `, the
   name as an identifier, ` {`, ` name: value;` per declared descriptor in Blink's order, ` }`. */
static bool counter_style_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    size_t nl = 0, bl = 0;
    char *name = rule_text_copy(ctx, r->counter_style_name, &nl);
    char *block, *piece;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, name), "an `@counter-style` rule's name is not a string");
    if (!name) return false;
    block = rule_text_copy(ctx, r->block_text, &bl);
    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, block), "an `@counter-style` rule's descriptor block is not a string");
    if (!block) { free(name); return false; }
    rbuf_add(out, "@counter-style ");
    piece = css_serialize_identifier(name, nl);
    rbuf_add(out, piece);
    free(piece);
    rbuf_add(out, " {");
    if (bl) {
        rbuf_add(out, " ");
        rbuf_add(out, block);
    }
    rbuf_add(out, " }");
    free(name);
    free(block);
    return true;
}

/* CSS Properties and Values API 1 §6.1's `name` — "the custom property name associated with the @property rule" — read
 * out of the LIST CSS Properties and Values API 1 §3 "The @property Rule"'s prelude declares. It is ONE reader because
 * CSS Properties and Values API 1 §6.1's `name` attribute and CSS Properties and Values API 1 §6.1's serialization arm
 * ask the identical question, and because that question has an unresolved answer for one shape of rule, which must
 * therefore be stated once. OWNED (a string). */
static JSValue property_rule_name(JSContext *ctx, const CssRuleData *r)
{
    DCHECK(JS_IsArray(r->property_names),
           "an `@property` rule's custom property name list is not an Array — the one creator builds one before "
           "the rule is handed to anybody, and nothing replaces it");
    DCHECK(array_len(ctx, r->property_names) == 1,
           "an `@property` rule declares SEVERAL custom property names and CSS Properties and Values API 1 §6.1 "
           "gives the interface ONE `name`. That is not a gap in this build: CSS Properties and Values API 1 §3 "
           "admits the list ('a valid @property rule represents a custom property registration for EACH "
           "<custom-property-name> in the rule's prelude') and CSS Properties and Values API 1 §6.1 carries the "
           "CSSWG's own note that 'the CSSOM for multi-name @property rules has not been resolved on' "
           "(w3c/csswg-drafts issue #14227). So the rule is VALID and the ATTRIBUTE has no defined answer — "
           "there is nothing to invent, and picking the first name would be a value indistinguishable from a "
           "computed one. Build whatever that resolution says, HERE, which is the one place both `name` and "
           "CSS Properties and Values API 1 §6.1's serialization read");
    return JS_GetPropertyUint32(ctx, r->property_names, 0);
}

/* CSS Properties and Values API 1 §6.1's OWN SERIALIZATION ARM, which that section states in full — unlike
 * CSSOM §6.4.7's and CSSOM §6.4.8's, which had to be derived. Its pieces, in order: `"@property"` and a SPACE;
 * serialize an identifier on the rule's name and a SPACE; the string `"{ "`; `"syntax:"` and a SPACE; serialize a
 * string on the rule's syntax, a SEMICOLON and a SPACE; `"inherits:"` and a SPACE; `"true"` or `"false"` by the
 * attribute's value, a SEMICOLON and a SPACE; then, IF the initial-value is present, `"initial-value:"`, serialize a
 * CSS value on it, a SEMICOLON and a SPACE; then a RIGHT CURLY BRACKET.
 *
 * THE ONE PLACE THIS DIVERGES FROM THE STEP AS WRITTEN IS THE SPACE AFTER `initial-value:`. That step names the string
 * `"initial-value:"` and stops, where its two siblings four and six each name the descriptor name AND "a single SPACE
 * (U+0020)" — and the platform emits the space: css/css-properties-values-api/ at-property-cssom.html pins `@property
 * --valid { syntax: "<color> | none"; inherits: false; initial-value: red; }` byte for byte, so the omission is an
 * editorial slip in one step of one arm rather than a difference anybody implements. The three descriptors are emitted
 * in the SECTION'S order and never the author's, which is what that same test's `--valid-reverse` reads back from a
 * rule written initial-value first.
 *
 * `serialize a CSS value` OVER A TOKEN STREAM IS THE STREAM. CSS Properties and Values API 1 §3.3 types the descriptor
 * `<declaration-value>?`, which has no parsed form to re-serialize from — the value is whatever tokens the author
 * wrote — so what is emitted is what was declared, which is also what makes `initial-value: red, blue` come back with
 * its comma. */
static bool property_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    JSValue name_val = property_rule_name(ctx, r);
    size_t nl = 0, sl = 0, il = 0;
    char *name = rule_text_copy(ctx, name_val, &nl);
    char *syntax, *initial, *piece;

    JS_FreeValue(ctx, name_val);
    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, name),
           "an `@property` rule's name is not a string, and nothing is pending. CSS Properties and Values API 1 §3's "
           "`<custom-property-name>#` "
           "has no arm without one and the one creator refuses a prelude that lacks one");
    if (!name) return false;
    syntax = rule_text_copy(ctx, r->property_syntax, &sl);
    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, syntax),
           "an `@property` rule's syntax is not a string, and nothing is pending. "
           "CSS Properties and Values API 1 §3.1 \"The syntax Descriptor\" is OPTIONAL and its INITIAL is "
           "`\"*\"`, which the creator stores for a rule that declares none — so the field is a string on "
           "every `@property` rule there is");
    if (!syntax) { free(name); return false; }
    DCHECK(JS_IsBool(r->property_inherits),
           "an `@property` rule's inherit flag is not a boolean — CSS Properties and Values API 1 §3.2's descriptor "
           "is OPTIONAL with the INITIAL "
           "`true`, so the creator stores one of the two on every rule and there is no third state to reach");
    rbuf_add(out, "@property ");
    piece = css_serialize_identifier(name, nl);
    rbuf_add(out, piece);
    free(piece);
    free(name);
    rbuf_add(out, " { syntax: ");
    piece = css_serialize_string(syntax, sl);
    rbuf_add(out, piece);
    free(piece);
    free(syntax);
    rbuf_add(out, "; inherits: ");
    rbuf_add(out, JS_ToBool(ctx, r->property_inherits) ? "true" : "false");
    rbuf_add(out, "; ");
    /* "If the rule's initial-value is present" — CSS Properties and Values API 1 §3.3's initial is the
       guaranteed-invalid value, which is this field's JS_NULL and is exactly the absence this step tests. */
    initial = rule_text_copy(ctx, r->property_initial_value, &il);
    if (initial) {
        rbuf_add(out, "initial-value: ");
        rbuf_add(out, initial);
        rbuf_add(out, "; ");
        free(initial);
    }
    rbuf_add(out, "}");
    return true;
}

/* One of the record's texts as a C string, or NULL when the field is JS_NULL — which for CSSOM §6.4.4's `layerName`
   and `supportsText` is the attribute's own null and therefore a piece the serialization omits. */
static char *rule_opt_text(JSContext *ctx, JSValueConst v)
{
    size_t len = 0;

    return rule_text_copy(ctx, v, &len);
}

/* CSSOM §6.4's CSSImportRule arm — `@import`, a SPACE, serialize-a-URL of the location, then the media query list
   preceded by a SPACE when it is not empty, then `;`.
   THE LAYER AND THE SUPPORTS CONDITION ARE IN IT, AND CSSOM §6.4's PROSE DOES NOT MENTION THEM, because that prose
   predates both: CSS Cascade 5 §2 added `[ layer | layer(<layer-name>) ]?` and `supports(...)` to the at-rule's
   own grammar, and a serialization that dropped them would not re-parse as the rule it came from — which is
   the one property every serialize-a-CSS-rule arm has to have, and which the author cascade's round-trip
   assertion checks from the other side. They go where the GRAMMAR puts them, between the URL and the media
   query list, which is also what css/cssom/cssimportrule.html pins byte for byte. */
static bool import_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    size_t hl = 0;
    char *href = rule_text_copy(ctx, r->href, &hl);
    char *layer, *supports, *media, *url;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, href),
           "a CSSOM §6.4.4 import rule's href is not a string, and nothing is pending. There is no partial answer: "
           "CSS Cascade 5 §2's grammar has no arm without the `<url>`, so import_rule_new refuses a prelude that "
           "lacks one");
    if (!href) return false;
    url = css_serialize_url(href, hl);
    free(href);
    rbuf_add(out, "@import ");
    rbuf_add(out, url);
    free(url);
    layer = rule_opt_text(ctx, r->layer_name);
    if (layer) {
        /* The EMPTY layer name is the anonymous `layer` keyword — a real value, and the reason `layerName`
           distinguishes "" from null. */
        rbuf_add(out, *layer ? " layer(" : " layer");
        if (*layer) { rbuf_add(out, layer); rbuf_add(out, ")"); }
        free(layer);
    }
    supports = rule_opt_text(ctx, r->supports_text);
    if (supports) {
        rbuf_add(out, " supports(");
        rbuf_add(out, supports);
        rbuf_add(out, ")");
        free(supports);
    }
    media = media_list_text(ctx, r->media);
    if (!media) return false;
    if (*media) { rbuf_add(out, " "); rbuf_add(out, media); }
    free(media);
    rbuf_add(out, ";");
    return true;
}

/* CSSOM §6.4's CSSNamespaceRule arm, stated in one sentence: `@namespace`, a SPACE, the serialization AS AN
   IDENTIFIER of the prefix if there is one, a SPACE if there is one, the serialization AS URL of the
   namespaceURI, and `;`. */
static bool namespace_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    size_t pl = 0, ul = 0;
    char *prefix = rule_text_copy(ctx, r->prefix, &pl);
    char *uri = rule_text_copy(ctx, r->namespace_uri, &ul);
    char *piece;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, prefix) && RULE_TEXT_FIELD_WAS_STRING(ctx, uri),
           "a CSSOM §6.4.9 namespace rule's prefix or its namespace is not a string, and nothing is pending. Both are "
           "written by the one creator, which stores the EMPTY STRING for the default namespace rather than "
           "nothing at all");
    if (!prefix || !uri) { free(prefix); free(uri); return false; }
    rbuf_add(out, "@namespace ");
    if (pl) {
        piece = css_serialize_identifier(prefix, pl);
        rbuf_add(out, piece);
        rbuf_add(out, " ");
        free(piece);
    }
    piece = css_serialize_url(uri, ul);
    rbuf_add(out, piece);
    free(piece);
    free(prefix);
    free(uri);
    rbuf_add(out, ";");
    return true;
}

/* CSSOM §6.4's CSSFontFaceRule arm, and CSSOM §6.4.8's, which is the same arm. The spec's own font-face steps name
   each descriptor in a fixed order and then admit, in CSSOM §6.4's own words, "need to define how the CSSFontFaceRule
   descriptors' values are serialized"; every step has the SAME shape — a SPACE, `name:`, a SPACE, the value, `;` —
   which is exactly what CSSOM §6.6's serialize-a-CSS-declaration-block produces for the block once the leading space
   and the closing " }" are added. So the descriptors go through the ONE declaration-block serializer rather than
   through a second hand-listed loop that could disagree with it about `rule.style.cssText`, and the order is the
   rule's own (which is what Blink and WebKit report, and what css/cssom/CSSFontFaceRule.html declines to pin because
   engines differ). CSSOM §6.4 STATES NO ARM AT ALL FOR CSSOM §6.4.8's CSSMarginRule, and this is it because a margin
   at-rule's body is CSS Paged Media §4.3's `<declaration-list>` — declarations and nothing else, which is the shape
   this arm IS. The at-keyword is the only difference, so it is a parameter: `@font-face` and `@top-left` are one
   algorithm over two names, and a second copy could only disagree about the spacing. */
static bool decl_body_rule_serialize(JSContext *ctx, const CssRuleData *r, const char *at_name, RBuf *out)
{
    size_t bl = 0;
    char *block = rule_text_copy(ctx, r->block_text, &bl);
    char *decls;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, block),
           "a rule whose body is a declaration list has a declaration text that is not a string, and nothing is "
           "pending. `@font-face {}` and `@top-left {}` declare nothing, which is the EMPTY STRING");
    if (!block) return false;
    /* THE RULE'S OWN CONTEXT AND NOT A NAMED ONE. The stored text has already been filtered at both moments
       it was written, so a hardcoded UNRESTRICTED answered the same bytes today — and it answered them by an
       ARGUMENT rather than by construction, which is the state that goes wrong the first time the two
       disagree. Asking `rule_block_context` makes this arm's answer the rule's own for `@font-face` and for a
       margin at-rule alike, which are the two rules that reach it. */
    decls = cssom_serialize_declarations(block, bl, rule_block_context(r->type));
    free(block);
    rbuf_add(out, "@");
    rbuf_add(out, at_name);
    rbuf_add(out, " {");
    if (decls) { rbuf_add(out, " "); rbuf_add(out, decls); }
    rbuf_add(out, " }");
    free(decls);
    return true;
}

/* CSSOM §6.4.8's `name` as the at-keyword it serializes back to. It is the record's own string, so a margin rule
   whose name is missing is this file disagreeing with its own creator rather than a shape a page can make. */
static bool margin_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    size_t nl = 0;
    char *name = rule_text_copy(ctx, r->at_name, &nl);
    bool ok;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, name),
           "a CSSOM §6.4.8 margin rule's at-rule name is not a string, and nothing is pending. `margin_rule_new` is "
           "the one creator and it stores one of CSS Paged Media §4.3's sixteen");
    if (!name) return false;
    ok = decl_body_rule_serialize(ctx, r, name, out);
    free(name);
    return ok;
}

/* CSS Cascade 6 §4.1's arm, derived as `layer_block_rule_serialize`'s is: CSSOM §6.4 states none, so the prefix is
   §3.5.2's grammar over the rule's `start` and `end` (each parenthesized, the second after `to`), then the grouping
   rule's body. Chrome 155.0.8059.84 writes `@scope (.a) to (.b) {\n  div { display: block; }\n}` (WPT
   css/css-cascade/scope-cssom.html). */
static bool scope_rule_serialize(JSContext *ctx, const CssRuleData *r, JSValueConst rule, RBuf *out)
{
    RBuf prefix = { NULL, 0, 0 };
    const char *start = JS_IsNull(r->scope_start) ? NULL : JS_ToCString(ctx, r->scope_start);
    const char *end = JS_IsNull(r->scope_end) ? NULL : JS_ToCString(ctx, r->scope_end);
    bool ok = (JS_IsNull(r->scope_start) || start) && (JS_IsNull(r->scope_end) || end);

    rbuf_add(&prefix, "@scope");
    if (start) { rbuf_add(&prefix, " ("); rbuf_add(&prefix, start); rbuf_add(&prefix, ")"); }
    if (end) { rbuf_add(&prefix, " to ("); rbuf_add(&prefix, end); rbuf_add(&prefix, ")"); }
    if (start) JS_FreeCString(ctx, start);
    if (end) JS_FreeCString(ctx, end);
    if (ok) ok = group_rules_serialize(ctx, rule, prefix.s, prefix.len, out);
    free(prefix.s);
    return ok;
}

/* CSS View Transitions 2 §8.3.3 states no serialization and CSSOM §6.4's list has no arm for this rule, so it
   is derived from the shape CSS Properties and Values API 1 §6.1 states for its descriptor rule: the
   at-keyword, `{ `, each declared descriptor as `name: value; ` in the order the specification defines
   them (CSS View Transitions 2 §8.3.2's `navigation`, then CSS View Transitions 2 §9.4's `types`), and `}`.
   css/css-view-transitions/navigation/at-rule-cssom.html pins `@view-transition { }` and
   `@view-transition { navigation: auto; }` byte for byte. */
static bool view_transition_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    char *navigation = rule_opt_text(ctx, r->view_transition_navigation);
    char *types = rule_opt_text(ctx, r->view_transition_types_text);

    DCHECK(JS_IsArray(r->view_transition_types),
           "an `@view-transition` rule carries no `types` list — its one creator mints one on every such rule");
    rbuf_add(out, "@view-transition { ");
    if (navigation) {
        rbuf_add(out, "navigation: ");
        rbuf_add(out, navigation);
        rbuf_add(out, "; ");
    }
    if (types) {
        rbuf_add(out, "types: ");
        rbuf_add(out, types);
        rbuf_add(out, "; ");
    }
    rbuf_add(out, "}");
    free(navigation);
    free(types);
    return true;
}

/* CSS Anchor Positioning 1 states no serialization and CSSOM §6.4's list has no arm for this rule; this is
   Chrome 155.0.8059.84's (css20-chrome/pt1.html): `@position-try `, the name serialized as an identifier,
   ` {`, the block's serialization after a space when it declares anything, and ` }`. */
static bool position_try_rule_serialize(JSContext *ctx, const CssRuleData *r, RBuf *out)
{
    size_t nl = 0, bl = 0;
    char *name = rule_text_copy(ctx, r->position_try_name, &nl);
    char *block, *decls, *piece;

    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, name), "an `@position-try` rule's name is not a string");
    if (!name) return false;
    block = rule_text_copy(ctx, r->block_text, &bl);
    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, block), "an `@position-try` rule's declaration block is not a string");
    if (!block) { free(name); return false; }
    decls = cssom_serialize_stored_declarations(block, bl, CSSOM_BLOCK_POSITION_TRY);
    rbuf_add(out, "@position-try ");
    piece = css_serialize_identifier(name, nl);
    rbuf_add(out, piece);
    free(piece);
    rbuf_add(out, " {");
    if (decls) { rbuf_add(out, " "); rbuf_add(out, decls); }
    rbuf_add(out, " }");
    free(decls);
    free(block);
    free(name);
    return true;
}

static bool rule_serialize(JSContext *ctx, JSValueConst rule, RBuf *out)
{
    const CssRuleData *r = rule_of(rule);

    DCHECK(r != NULL, "CSSOM §6.4's serialize a CSS rule was invoked on something that is not a CSS rule");
    if (!r) return false;
    switch (r->type) {
    case RULE_TYPE_MEDIA:     return media_rule_serialize(ctx, r, rule, out);
    case RULE_TYPE_SUPPORTS:  return supports_rule_serialize(ctx, r, rule, out);
    case RULE_TYPE_CONTAINER: return container_rule_serialize(ctx, r, rule, out);
    case RULE_TYPE_IMPORT:    return import_rule_serialize(ctx, r, out);
    case RULE_TYPE_NAMESPACE: return namespace_rule_serialize(ctx, r, out);
    case RULE_TYPE_FONT_FACE: return decl_body_rule_serialize(ctx, r, "font-face", out);
    case RULE_TYPE_PAGE:      return page_rule_serialize(ctx, r, rule, out);
    case RULE_TYPE_MARGIN:    return margin_rule_serialize(ctx, r, out);
    case RULE_TYPE_KEYFRAMES: return keyframes_rule_serialize(ctx, r, rule, out);
    case RULE_TYPE_KEYFRAME:  return keyframe_rule_serialize(ctx, r, out);
    case RULE_TYPE_LAYER_BLOCK:     return layer_block_rule_serialize(ctx, r, rule, out);
    case RULE_TYPE_LAYER_STATEMENT: return layer_statement_rule_serialize(ctx, r, out);
    case RULE_TYPE_PROPERTY:        return property_rule_serialize(ctx, r, out);
    case RULE_TYPE_STARTING_STYLE:  return starting_style_rule_serialize(ctx, rule, out);
    case RULE_TYPE_FONT_FEATURE_VALUES: return font_feature_values_rule_serialize(ctx, r, out);
    case RULE_TYPE_VIEW_TRANSITION: return view_transition_rule_serialize(ctx, r, out);
    case RULE_TYPE_COUNTER_STYLE:   return counter_style_rule_serialize(ctx, r, out);
    case RULE_TYPE_SCOPE:           return scope_rule_serialize(ctx, r, rule, out);
    case RULE_TYPE_POSITION_TRY:    return position_try_rule_serialize(ctx, r, out);
    /* CSS Nesting 1 §6.1: it "serializes as if its declaration block had been serialized directly". */
    case RULE_TYPE_NESTED_DECLARATIONS: {
        size_t bl = 0;
        char *block = rule_text_copy(ctx, r->block_text, &bl);
        char *decls = block ? cssom_serialize_declarations(block, bl, CSSOM_BLOCK_UNRESTRICTED) : NULL;

        free(block);
        if (decls) rbuf_add(out, decls);
        free(decls);
        return true;
    }
    default:
        DCHECK(r->type == RULE_TYPE_STYLE, "CSSOM §6.4's serialize a CSS rule met a rule type it has no arm for");
        return style_rule_serialize(ctx, r, rule, out);
    }
}

/* ---- the members ------------------------------------------------------------------------------------------ */

enum { CR_PARENT_RULE = 0, CR_PARENT_STYLE_SHEET, CR_TYPE, CR_CSS_TEXT, CR_SELECTOR_TEXT, CR_CONDITION_TEXT,
       CR_MEDIA, CR_MATCHES, CR_SUPPORTS_MATCHES, CR_CSS_RULES, CR_HREF, CR_IMPORT_MEDIA, CR_LAYER_NAME,
       CR_SUPPORTS_TEXT,
       CR_NAMESPACE_URI, CR_PREFIX, CR_PAGE_SELECTOR_TEXT, CR_MARGIN_NAME, CR_KEY_TEXT, CR_KEYFRAMES_NAME,
       CR_KEYFRAMES_CSS_RULES, CR_KEYFRAMES_LENGTH, CR_LAYER_BLOCK_NAME, CR_LAYER_NAME_LIST,
       CR_PROPERTY_NAME, CR_PROPERTY_SYNTAX, CR_PROPERTY_INHERITS, CR_PROPERTY_INITIAL_VALUE,
       CR_CONTAINER_NAME, CR_CONTAINER_QUERY, CR_CONTAINER_CONDITIONS,
       /* CSS Fonts 4 §12.2's `fontFamily` plus its SIX map attributes as ONE magic — the map getters differ
          only in WHICH index of the rule's map list they read, and that index is the attribute's own position
          in `FEATURE_MAPS`, so a magic apiece would be six identical bodies whose one difference a table
          already states. The index is carried as `magic - CR_FEATURE_MAP_0`. */
       CR_VIEW_TRANSITION_NAVIGATION, CR_VIEW_TRANSITION_TYPES, CR_SCOPE_START, CR_SCOPE_END,
       /* css-counter-styles-3 §9.2's `name`, and its ten descriptor attributes as `CR_COUNTER_STYLE_0 + d`. */
       CR_COUNTER_STYLE_NAME, CR_POSITION_TRY_NAME, CR_COUNTER_STYLE_0,
       CR_FONT_FAMILY = CR_COUNTER_STYLE_0 + CSS_CS_DESCRIPTOR_N, CR_FEATURE_MAP_0 };

/* CSSOM §6.4.5's `[SameObject] cssRules` and CSS Animations §6.3.2's, which are one read of one Array. The
   collection is remembered on the record because both are [SameObject], and it SHARES the very Array the
   children live in, which is what its liveness IS. Two attributes of two interfaces, one body: what differs is
   the BRAND their getters check, which is the caller's. */
static JSValue rule_css_rules(JSContext *ctx, JSValueConst owner, const CssRuleData *r)
{
    if (!JS_IsObject(r->rule_list))
        rule_set(ctx, owner, rule_list, css_rule_list_new(ctx, JS_DupValue(ctx, r->child_rules)));
    return JS_DupValue(ctx, r->rule_list);
}

static JSValue js_rule_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    const CssRuleData *r;

    switch (magic) {
    /* "The parentRule attribute must return the parent CSS rule" — null for a top-level rule, and a real rule
       for one a grouping rule encloses. */
    case CR_PARENT_RULE:
        r = rule_here(ctx, this_val);
        return r ? JS_DupValue(ctx, r->parent_rule) : JS_EXCEPTION;
    /* "The parentStyleSheet attribute must return the parent CSS style sheet." The spec's own note is the whole
       of when it is null: "the only circumstance where null is returned when a rule has been removed." */
    case CR_PARENT_STYLE_SHEET:
        r = rule_here(ctx, this_val);
        return r ? JS_DupValue(ctx, r->parent_style_sheet) : JS_EXCEPTION;
    /* CSSOM §6.4.2's deprecated `type`: the rule's own TYPE state item, which CSSOM §6.4 says is "initialized when a
       rule is created and cannot change" — mapped through the frozen table, because past its end the answer
       CSSOM §6.4.2 states is 0 and not a number this file could invent. `layerRule.type === 0`, and the spec's own
       note says what a page should read instead: "to tell what type of rule a given object is, it is recommended to
       check rule.constructor.name". */
    case CR_TYPE:
        r = rule_here(ctx, this_val);
        return r ? JS_NewUint32(ctx, rule_legacy_type(r->type)) : JS_EXCEPTION;
    case CR_CSS_TEXT: {
        RBuf b = { NULL, 0, 0 };
        JSValue out;

        if (!rule_here(ctx, this_val)) return JS_EXCEPTION;
        if (!rule_serialize(ctx, this_val, &b)) { free(b.s); return JS_EXCEPTION; }
        out = JS_NewStringLen(ctx, b.s ? b.s : "", b.len);
        free(b.s);
        return out;
    }
    /* CSSOM §6.4.3: "on getting, must return the result of serializing the rule's associated selector list" — which
       is what the parse handed over and what the setter below replaces. */
    case CR_SELECTOR_TEXT:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_STYLE, "CSSStyleRule");
        return r ? JS_DupValue(ctx, r->selector_text) : JS_EXCEPTION;
    /* CSS Conditional 3 §7.2's `conditionText`, WHICH EACH DERIVED INTERFACE REDEFINES — CSS Conditional 3 §7.2 says
       so outright ("Since what this condition does varies between the derived interfaces of CSSConditionRule, those
       derived interfaces may specify different behavior for this attribute") and then both of them do, so this is one
       member with THREE definitions and not one definition with three receivers. CSS Conditional 3 §7.3's, for a
       `@media`: "must return the value of media.mediaText on the rule" — not a second copy of the condition but ONE
       read of the MediaList, which is where a media rule's condition lives. CSS Conditional 3 §7.4's, for a
       `@supports`: "must return the condition that was specified, without any logical simplifications" — the stored
       prelude, for the reason supports_rule_new gives. CSS Conditional 5 §9.1's, for an `@container`: an ALGORITHM
       over the rule's `conditions` rather than any stored string, which is the third shape again — see
       `container_condition_text`. The BRAND is CSSConditionRule's, so a `@supports` reaching
       `CSSMediaRule.prototype.conditionText` is the same TypeError a style rule gets: both conditional types answer
       here and nothing else does. */
    case CR_CONDITION_TEXT: {
        char *text;
        JSValue out;

        r = rule_of(this_val);
        if (!r || (r->type != RULE_TYPE_MEDIA && r->type != RULE_TYPE_SUPPORTS &&
                   r->type != RULE_TYPE_CONTAINER)) {
            JS_ThrowTypeError(ctx, "a CSSConditionRule member was reached on something that is not a "
                                   "CSSConditionRule");
            return JS_EXCEPTION;
        }
        if (r->type == RULE_TYPE_SUPPORTS) return JS_DupValue(ctx, r->supports_text);
        text = r->type == RULE_TYPE_CONTAINER ? container_condition_text(ctx, r)
                                              : media_list_text(ctx, r->media);
        if (!text) return JS_EXCEPTION;
        out = JS_NewString(ctx, text);
        free(text);
        return out;
    }
    /* CSS Conditional 3 §7.3: "The media attribute must return a MediaList object for the list of media queries
       specified with the @media at-rule." [SameObject], which is why the object is the record's and not minted per
       read. */
    case CR_MEDIA:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_MEDIA, "CSSMediaRule");
        return r ? JS_DupValue(ctx, r->media) : JS_EXCEPTION;
    /* CSS Conditional 3 §7.3: "The matches attribute returns true if the rule is in an stylesheet attached to
       a document whose Window matches this rule's media media query, and returns false otherwise." Both
       oddities in that sentence are the standard's and are quoted as they stand — the article before
       "stylesheet", and "this rule's media media query", which reads doubled and is not. A removed rule has a
       null parent CSS style sheet (CSSOM §6.4's remove-a-CSS-rule), which is the whole of the first conjunct
       this engine can answer — a sheet it still holds is one HTML §4.2.6 attached. The second conjunct is the
       ENVIRONMENT question, and it is CONCOLIC: media_query.h keys it on the document, so a page that branches on this
       explores both viewports and the cascade below resolves under whichever arm the flow took. */
    case CR_MATCHES: {
        MediaQuerySet *set;
        JSValue out;

        r = rule_here_typed(ctx, this_val, RULE_TYPE_MEDIA, "CSSMediaRule");
        if (!r) return JS_EXCEPTION;
        if (JS_IsNull(r->parent_style_sheet)) return JS_NewBool(ctx, false);
        set = media_list_query_set(ctx, r->media);
        out = media_query_matches_value(ctx, set);
        media_query_free(set);
        return out;
    }
    /* CSS Conditional 3 §7.4's `matches`: "The matches attribute returns the evaluation of the CSS feature query
       represented in conditionText." That is the WHOLE definition, and the difference from CSS Conditional 3 §7.3's
       one member up is the whole reason this is a second magic rather than a second receiver on that one:
       CSS Conditional 3 §7.3 conjoins "the rule is in an stylesheet attached to a document" (its article, not ours)
       and CSS Conditional 3 §7.4 states no such conjunct, so a `@supports` rule removed from its sheet still answers
       its condition. AND IT IS CONCRETE WHERE CSS Conditional 3 §7.3's IS CONCOLIC. A media query asks about an
       environment this headless engine does not have, so its answer forks the alternate-viewport world; a feature
       query asks whether THIS user agent accepts a declaration, which is a fact about the program doing the asking.
       Answering it symbolically would fork a world that cannot exist — see core/css/css_supports.h. */
    case CR_SUPPORTS_MATCHES:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_SUPPORTS, "CSSSupportsRule");
        return r ? JS_NewBool(ctx, rule_supports_matches(ctx, r)) : JS_EXCEPTION;
    /* CSSOM §6.4.4: "The href attribute must return the URL specified by the @import at-rule" — the SPECIFIED one,
       which the spec's own note distinguishes from the resolved one ("to get the resolved URL use the href
       attribute of the associated CSS style sheet"). */
    case CR_HREF:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_IMPORT, "CSSImportRule");
        return r ? JS_DupValue(ctx, r->href) : JS_EXCEPTION;
    /* CSSOM §6.4.4: "The media attribute must return the value of the media attribute of the associated CSS style
       sheet." CSS Cascade 5 §2.1 "Conditional @import Rules" makes that sheet's media list the one the at-rule
       declared — "if the import conditions do not match, the rules in the imported stylesheet do not apply,
       exactly as if the imported stylesheet were wrapped in @media and/or @supports blocks with the given
       conditions" — so it is THIS rule's MediaList and not a read through a sheet, which is also what makes
       the attribute answerable while the import has not been fetched. The `@supports` half of that sentence is
       the other conjunct and is why `supports_text` is a field beside this one rather than folded into it.
       [SameObject], so the object is the record's. */
    case CR_IMPORT_MEDIA:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_IMPORT, "CSSImportRule");
        return r ? JS_DupValue(ctx, r->media) : JS_EXCEPTION;
    /* CSSOM §6.4.4: "The layerName attribute must return the layer name declared in the at-rule itself, or an empty
       string if the layer is anonymous, or NULL if the at-rule does not declare a layer" — three answers, and
       the record stores all three because "" and null are different facts about the same rule. */
    case CR_LAYER_NAME:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_IMPORT, "CSSImportRule");
        return r ? JS_DupValue(ctx, r->layer_name) : JS_EXCEPTION;
    /* CSSOM §6.4.4: "The supportsText attribute must return the <supports-condition> declared in the at-rule itself,
       or null if the at-rule does not declare a supports condition." */
    case CR_SUPPORTS_TEXT:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_IMPORT, "CSSImportRule");
        return r ? JS_DupValue(ctx, r->supports_text) : JS_EXCEPTION;
    /* CSSOM §6.4.9: "The namespaceURI attribute must return the namespace of the @namespace at-rule." */
    case CR_NAMESPACE_URI:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_NAMESPACE, "CSSNamespaceRule");
        return r ? JS_DupValue(ctx, r->namespace_uri) : JS_EXCEPTION;
    /* CSSOM §6.4.9: "The prefix attribute must return the prefix of the @namespace at-rule or the EMPTY STRING if
       there is no prefix" — so the default namespace answers "" and never null. */
    case CR_PREFIX:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_NAMESPACE, "CSSNamespaceRule");
        return r ? JS_DupValue(ctx, r->prefix) : JS_EXCEPTION;
    /* CSSOM §6.4.7: "The selectorText attribute, on getting, must return the result of serializing the associated
       selector list" — a PAGE selector list, whose grammar and serialization are CSS Paged Media §4.3's and
       not Selectors', which is why this is a second attribute rather than CSSOM §6.4.3's reached from two
       prototypes. The record holds the serialization the parse (or the setter) already produced. */
    case CR_PAGE_SELECTOR_TEXT:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_PAGE, "CSSPageRule");
        return r ? JS_DupValue(ctx, r->selector_text) : JS_EXCEPTION;
    /* CSSOM §6.4.8: "The name attribute must return the name of the margin at-rule. The @ character is not included
       in the name." */
    case CR_MARGIN_NAME:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_MARGIN, "CSSMarginRule");
        return r ? JS_DupValue(ctx, r->at_name) : JS_EXCEPTION;
    /* CSS Animations §6.2.2: "This attribute represents the keyframe selector as a comma-separated list of
       percentage values. The from and to keywords map to 0% and 100%, respectively." The record holds that
       canonical list — core/css/css_at_rule_prelude.h produced it, at the parse and at the setter alike —
       which is why `from` reads back as `0%`. */
    case CR_KEY_TEXT:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_KEYFRAME, "CSSKeyframeRule");
        return r ? JS_DupValue(ctx, r->selector_text) : JS_EXCEPTION;
    /* CSS Animations §6.3.2: "This attribute is the name of the keyframes, used by the animation-name
       property." The name AS WRITTEN, which is not how CSSOM §6.4 serializes it — see the serialization arm. */
    case CR_KEYFRAMES_NAME:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_KEYFRAMES, "CSSKeyframesRule");
        return r ? JS_DupValue(ctx, r->keyframes_name) : JS_EXCEPTION;
    /* CSS Animations §6.3.2: "This attribute gives access to the keyframes in the list." It is CSSKeyframesRule's
       OWN attribute and not CSSOM §6.4.5's — a `@keyframes` is not a CSSGroupingRule — so it brand-checks against
       this interface and shares the one body with it. */
    case CR_KEYFRAMES_CSS_RULES:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_KEYFRAMES, "CSSKeyframesRule");
        return r ? rule_css_rules(ctx, this_val, r) : JS_EXCEPTION;
    /* CSS Animations §6.3.2: "This attribute is the number of keyframes in the list." It is the length of the
       child list itself and never a second count, which is also what makes it the `length` Web IDL §3.7.9's
       step 1.1 pairs with the indexed getter below. */
    case CR_KEYFRAMES_LENGTH:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_KEYFRAMES, "CSSKeyframesRule");
        return r ? JS_NewUint32(ctx, array_len(ctx, r->child_rules)) : JS_EXCEPTION;
    /* CSS Cascade 5 §8.1: "Its name attribute represents the layer name declared by the at-rule ITSELF, and is an
       empty string if the layer is anonymous." The emphasis is CSS Cascade 5 §8.1's own, and its worked example is
       what it buys: inside `@layer outer { @layer foo.bar { } }` "the name of the inner @layer rule is 'foo.bar' (and
       not 'outer.foo.bar')" — so this is the rule's own prelude and never a concatenation with the enclosing layers',
       which is also why nothing here walks `parent_rule`. It is index 0 of the ONE list both interfaces answer from:
       CSS Cascade 5 §6.4.4.1's `<layer-name>?` is a list of at most one, and an EMPTY one is CSS Cascade 5 §6.4.2.1's
       anonymous layer — which is where the empty string comes from, so the two are one storage and not a string beside
       a list that could disagree. */
    case CR_LAYER_BLOCK_NAME: {
        JSValue first;

        r = rule_here_typed(ctx, this_val, RULE_TYPE_LAYER_BLOCK, "CSSLayerBlockRule");
        if (!r) return JS_EXCEPTION;
        first = JS_GetPropertyUint32(ctx, r->layer_names, 0);
        if (!JS_IsUndefined(first)) return first;
        JS_FreeValue(ctx, first);
        return JS_NewString(ctx, "");
    }
    /* CSS Cascade 5 §8.2: "Its nameList attribute represents the list of layer names declared by the at-rule,
       NORMALIZED FOLLOWING THE SAME RULE as the CSSLayerBlockRule's name attribute." One normalization is
       therefore one storage, and core/css/css_at_rule_prelude.h is where it happens — for both at-rules, out
       of one grammar. The Array is the record's own and is already FROZEN, which is what a `FrozenArray<T>`
       VALUE is (Web IDL §2.13.35), so this is a read of a reference and not a per-read conversion. */
    case CR_LAYER_NAME_LIST:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_LAYER_STATEMENT, "CSSLayerStatementRule");
        return r ? JS_DupValue(ctx, r->layer_names) : JS_EXCEPTION;
    /* CSS Properties and Values API 1 §6.1: "name, of type CSSOMString, readonly — The custom property name associated
       with the @property rule." UNSERIALIZED, which is the difference from `cssText`:
       CSS Properties and Values API 1 §6.1's own serialization arm performs serialize-an-identifier on this value, so
       what the attribute returns is the name itself (`--tab\ttab` for a rule written `--tab\9 tab`) and the escaping
       belongs to the other reader. It is the same split CSS Animations §6.3.2's `name` has and for the same reason. */
    case CR_PROPERTY_NAME:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_PROPERTY, "CSSPropertyRule");
        return r ? property_rule_name(ctx, r) : JS_EXCEPTION;
    /* CSS Properties and Values API 1 §6.1: "syntax, of type CSSOMString, readonly — The syntax associated with the
       @property, EXACTLY AS SPECIFIED." So it is the `<string>`'s own value with nothing trimmed — `" <color># "`
       reads back with its spaces — and it is CSS Properties and Values API 1 §3.1's initial `"*"` for a rule that
       declares no syntax, or declares one CSS Properties and Values API 1 §5.4.2 "Consume a Syntax Definition" returns
       failure for. The sentence that ACTS on that failure is CSS Properties and Values API 1 §3.1's own and not
       CSS Properties and Values API 1 §5.4.2's — "if it returns failure when consume a syntax definition is called on
       it, the descriptor is invalid and must be ignored" — so CSS Properties and Values API 1 §5.4.2 is the algorithm
       and CSS Properties and Values API 1 §3.1 is the consequence. Not a stand-in. */
    case CR_PROPERTY_SYNTAX:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_PROPERTY, "CSSPropertyRule");
        return r ? JS_DupValue(ctx, r->property_syntax) : JS_EXCEPTION;
    /* CSS Properties and Values API 1 §6.1: "inherits, of type boolean, readonly — The inherits descriptor associated
       with the @property rule." CSS Properties and Values API 1 §3.2's initial is `true`, which the creator stores for
       a rule that declares none. */
    case CR_PROPERTY_INHERITS:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_PROPERTY, "CSSPropertyRule");
        if (!r) return JS_EXCEPTION;
        DCHECK(JS_IsBool(r->property_inherits),
               "CSS Properties and Values API 1 §6.1 types `inherits` a boolean and the record holds "
               "something else — CSS Properties and Values API 1 §3.2's descriptor is optional with an INITIAL, so "
               "every "
               "`@property` rule carries one of the two flags");
        return JS_DupValue(ctx, r->property_inherits);
    /* CSS Properties and Values API 1 §6.1: "initialValue, of type CSSOMString, readonly, nullable — The initial value
       associated with the @property rule, WHICH MAY NOT BE PRESENT." The null is
       CSS Properties and Values API 1 §3.3's own initial (the guaranteed-invalid value) and is therefore a real answer
       rather than an absence this getter has to invent. */
    case CR_PROPERTY_INITIAL_VALUE:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_PROPERTY, "CSSPropertyRule");
        return r ? JS_DupValue(ctx, r->property_initial_value) : JS_EXCEPTION;
    /* CSS Conditional 5 §9.1 "The CSSContainerRule interface"'s `containerName` and `containerQuery`, WHICH ANSWER ""
       FOR A RULE THAT DECLARES MORE THAN ONE CONDITION and that is the definition rather than a shortfall.
       CSS Conditional 5 §9.1 states them as two algorithms of the same shape, one per attribute, and they are quoted
       apart here because that is how the section writes them: "If the length of conditions is 1, return the only
       conditions item's name" for `containerName`, and "If the length of conditions is 1, return the only conditions
       item's query" for `containerQuery`, each returning the empty string otherwise. CSS Conditional 5 §9.1's own note
       says why they are shaped that way — "we should try to remove containerName and containerQuery, since they don't
       deal with multiple conditions correctly" — so `conditions` is the member that carries the whole truth and these
       two are the legacy pair, kept because pages read them. THE EMPTY STRING IS THEREFORE THREE DIFFERENT FACTS AT
       ONE MEMBER (no name declared, more than one condition, or — for the query — a bare `<container-name>` with no
       query) and CSS Conditional 5 §9.1 collapses all three deliberately. Nothing here may un-collapse them:
       `conditions` is where a caller that needs them apart looks, which is the whole reason it exists. */
    /* CSS Cascade 6 §4.1: the serialized `<scope-start>` or `<scope-end>`, or null where the rule has none. */
    case CR_SCOPE_START:
    case CR_SCOPE_END:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_SCOPE, "CSSScopeRule");
        if (!r) return JS_EXCEPTION;
        return JS_DupValue(ctx, magic == CR_SCOPE_START ? r->scope_start : r->scope_end);
    case CR_CONTAINER_NAME:
    case CR_CONTAINER_QUERY: {
        char *part;
        JSValue out;

        r = rule_here_typed(ctx, this_val, RULE_TYPE_CONTAINER, "CSSContainerRule");
        if (!r) return JS_EXCEPTION;
        if (container_count(ctx, r) != 1) return JS_NewString(ctx, "");
        part = container_part(ctx, r, 0, magic == CR_CONTAINER_NAME ? 0u : 1u);
        if (!part) return JS_EXCEPTION;
        out = JS_NewString(ctx, part);
        free(part);
        return out;
    }
    /* CSS Conditional 5 §9.1's `conditions` — "let result be an empty list … append dict to result … return result",
       MINTED PER GET. It is not `[SameObject]`, and the algorithm builds a new list of new `CSSContainerCondition`
       dictionaries every time it runs, so handing back a stored value would answer `===` the way the platform does not
       AND would let a page write into the rule's own record (Web IDL §3.2.27 freezes the ARRAY, never the dictionaries
       in it). The array itself IS frozen, which is that same section: "perform SetIntegrityLevel(array, "frozen")". */
    case CR_CONTAINER_CONDITIONS: {
        uint32_t n, i;
        JSValue a;

        r = rule_here_typed(ctx, this_val, RULE_TYPE_CONTAINER, "CSSContainerRule");
        if (!r) return JS_EXCEPTION;
        n = container_count(ctx, r);
        a = JS_NewArray(ctx);
        if (JS_IsException(a)) return a;
        for (i = 0; i < n; i++) {
            char *name = container_part(ctx, r, i, 0);
            char *query = container_part(ctx, r, i, 1);
            JSValue dict;

            if (!name || !query) {
                free(name); free(query); JS_FreeValue(ctx, a);
                return JS_EXCEPTION;
            }
            /* A failed store is returned rather than published: a `conditions` one entry shorter than the
               rule's prelude could not be told from a rule that declared fewer. `rule_list_put` consumes
               `dict` on every path, its own failure included. */
            dict = container_condition_dict(ctx, name, query);
            free(name);
            free(query);
            if (rule_list_put(ctx, a, i, dict) < 0) {
                JS_FreeValue(ctx, a);
                return JS_EXCEPTION;
            }
        }
        if (idl_freeze_array(ctx, a) != 0) { JS_FreeValue(ctx, a); return JS_EXCEPTION; }
        return a;
    }
    /* CSS Fonts 4 §12.2: "fontFamily, of type CSSOMString — The list of one or more font families for which a
       given set of feature values is defined." It is READ-WRITE in that IDL (`attribute CSSOMString
       fontFamily`, with no `readonly`), and `css/cssom/CSSFontFeatureValuesRule.html` round-trips it, so the
       setter below is a real one and not a specified no-effect. What is stored is the CANONICAL serialization
       CSS Fonts 4 §6.9.1's `<font-family-name>#` produced, which is what makes a read after a write re-parse. */
    /* CSS View Transitions 2 §8.3.3: "The navigation getter step is to return the value of the corresponding
       navigation descriptor if one exists, otherwise the empty string." */
    case CR_VIEW_TRANSITION_NAVIGATION:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_VIEW_TRANSITION, "CSSViewTransitionRule");
        if (!r) return JS_EXCEPTION;
        return JS_IsNull(r->view_transition_navigation) ? JS_NewString(ctx, "")
                                                        : JS_DupValue(ctx, r->view_transition_navigation);
    /* CSS View Transitions 2 §8.3.3's `[SameObject] readonly attribute FrozenArray<CSSOMString> types`: "the
       value of the corresponding types descriptor if one exists, otherwise an empty list" — the record's frozen
       Array, which is empty for `none` too, since CSS View Transitions 2 §9.4's `none` sets no types. */
    case CR_VIEW_TRANSITION_TYPES:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_VIEW_TRANSITION, "CSSViewTransitionRule");
        return r ? JS_DupValue(ctx, r->view_transition_types) : JS_EXCEPTION;
    case CR_FONT_FAMILY:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_FONT_FEATURE_VALUES, "CSSFontFeatureValuesRule");
        return r ? JS_DupValue(ctx, r->font_family) : JS_EXCEPTION;
    /* CSS Fonts 4 §12.2's SIX `[SameObject] readonly attribute CSSFontFeatureValuesMap` attributes —
       "Maps of feature values associated with feature value names for a given font-variant-alternates value
       type", each reflecting "the values defined via a corresponding feature value block". [SameObject] is why
       this hands back the stored object rather than minting one: there is exactly one map per attribute per
       rule and it was minted with the rule, which is what `css/css-fonts/font-feature-values-sameobject.
       tentative.html` asserts and what makes `css/css-fonts/font-feature-values-map-live.html`'s two handles
       reflect one `set`. */
    /* css-counter-styles-3 §9.2: `name` "must return ... the serialization of the <counter-style-name>", and
       each other attribute "the serialization of the associated descriptor ... If the descriptor was not
       specified in the associated rule, the attribute must return an empty string." */
    case CR_COUNTER_STYLE_NAME:
        r = rule_here_typed(ctx, this_val, RULE_TYPE_COUNTER_STYLE, "CSSCounterStyleRule");
        return r ? JS_DupValue(ctx, r->counter_style_name) : JS_EXCEPTION;
    /* CSS Anchor Positioning 1 §8.1: "Its name attribute represents the name declared in the rule's prelude",
       which Chrome 155.0.8059.84 answers as that name serialized as an identifier, `--\{` for the name `--{`
       (css20-chrome/pt1.html; WPT css/css-anchor-position/at-position-try-cssom.html asserts the same). */
    case CR_POSITION_TRY_NAME: {
        size_t nl = 0;
        char *name, *ident;
        JSValue out;

        r = rule_here_typed(ctx, this_val, RULE_TYPE_POSITION_TRY, "CSSPositionTryRule");
        if (!r) return JS_EXCEPTION;
        name = rule_text_copy(ctx, r->position_try_name, &nl);
        DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, name), "an `@position-try` rule's name is not a string");
        if (!name) return JS_EXCEPTION;
        ident = css_serialize_identifier(name, nl);
        free(name);
        out = JS_NewString(ctx, ident);
        free(ident);
        return out;
    }
    default:
        if (magic >= CR_COUNTER_STYLE_0 && magic < CR_COUNTER_STYLE_0 + CSS_CS_DESCRIPTOR_N) {
            char *v;
            JSValue out;

            r = rule_here_typed(ctx, this_val, RULE_TYPE_COUNTER_STYLE, "CSSCounterStyleRule");
            if (!r) return JS_EXCEPTION;
            v = counter_style_descriptor_text(ctx, r, (CssCounterStyleDescriptor)(magic - CR_COUNTER_STYLE_0));
            out = JS_NewString(ctx, v ? v : "");
            free(v);
            return out;
        }
        if (magic >= CR_FEATURE_MAP_0) {
            unsigned at = (unsigned)(magic - CR_FEATURE_MAP_0);

            DCHECK(at < FEATURE_MAPS_N,
                   "a `@font-feature-values` map attribute ran with an index past CSS Fonts 4 §12.2's six — "
                   "the magic IS the position in FEATURE_MAPS and the install walks that table, so a higher one "
                   "means a magic was written by hand");
            r = rule_here_typed(ctx, this_val, RULE_TYPE_FONT_FEATURE_VALUES, "CSSFontFeatureValuesRule");
            if (!r) return JS_EXCEPTION;
            DCHECK(JS_IsArray(r->feature_maps),
                   "a `@font-feature-values` rule holds no map list — rule_new mints one for every rule of this "
                   "type before it is handed to anybody, and nothing replaces it");
            return JS_GetPropertyUint32(ctx, r->feature_maps, at);
        }
    /* CSSOM §6.4.5: "The cssRules attribute must return a CSSRuleList object for the child CSS rules." [SameObject],
       so the collection is remembered on the record — and it shares the very Array the children live in, which
       is what its liveness IS. */
        DCHECK(magic == CR_CSS_RULES, "a CSS rule attribute ran with a magic CSSOM §6.4 does not declare");
        r = rule_here_grouping(ctx, this_val);
        return r ? rule_css_rules(ctx, this_val, r) : JS_EXCEPTION;
    }
}

/* CSSOM §6.4.2 states the other half of `cssText` in one sentence — "on setting the cssText attribute must do
   nothing" — so the attribute is READ-WRITE in the IDL and its setter is a real, specified no-effect rather
   than an unbuilt one. Installing it without a setter would be a different behaviour a page can see:
   `rule.cssText = 'x'` throws a TypeError in strict mode against a getter-only accessor, where the spec says
   the assignment is simply ignored. It still CONVERTS its argument, because Web IDL's setter runs the
   CSSOMString conversion before the attribute's own steps and a `{toString(){throw}}` must throw. */
static JSValue js_rule_set_css_text(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)ctx; (void)this_val; (void)val; (void)magic;
    return JS_UNDEFINED;
}

/* The one thing a selector probe keeps: the SERIALIZED selector list lexbor accepted, which is the canonical
   form CSSOM §6.4.3's getter must answer afterwards. A parse that produced no top-level style rule leaves `*out`
   NULL, which is the setter's "if the algorithm returns a null value, do nothing" — and a qualified rule
   whose prelude
   was NOT accepted as a selector list is exactly that case, which is why the probe asks. Without that test
   `rule.selectorText = '0%'` would store the raw `0%` the parse now reports for a keyframe block's prelude. */
static void *css_rule_selector_probe(void *ud, void *parent, const CssomRule *pr)
{
    char **out = ud;

    if (parent || pr->at_name || !pr->prelude_is_selectors || *out || !pr->prelude || !*pr->prelude)
        return NULL;
    *out = strdup(pr->prelude);
    CHECK(*out != NULL, "cssom: OOM keeping a parsed selector list");
    return NULL;
}

/* CSS Syntax's PARSE A GROUP OF SELECTORS over a span of text: the CANONICAL SERIALIZATION lexbor produced for
   it, or NULL when the text is not a selector list at all. OWNED: the caller frees.
   THE GROUP OF SELECTORS IS PARSED BY PARSING A RULE WITH AN EMPTY BODY, because that is the one entry the
   agent's parser exposes and because it answers exactly the question CSSOM §6.4.3 asks: a value lexbor accepts as a
   selector list comes back as one style rule whose serialization is the canonical form the getter must then
   return, and a value it rejects produces no style rule at all.
   IT IS ONE FUNCTION BECAUSE TWO CALLERS ASK THE SAME QUESTION FOR OPPOSITE REASONS. CSSOM §6.4.3's setter must not
   STORE a value the parser rejected; the author cascade must not EMIT one — the flattened sheet is re-parsed
   and core/css/css_style_declaration.c asserts the emission against that parse AT EVERY INDEX, so a rule whose
   text comes back as a different kind of rule shifts every rule after it into a neighbour's cascade layer. */
static char *selector_list_reserialize(const char *sel, size_t len)
{
    char *reserialized = NULL, *probe;
    unsigned n;

    DCHECK(sel != NULL, "a group of selectors was parsed from no text at all");
    probe = lexbor_malloc(len + 4);
    CHECK(probe != NULL, "cssom: OOM parsing a selector list");
    memcpy(probe, sel, len);
    memcpy(probe + len, "{}", 3);
    n = cssom_parse_rules(probe, len + 2, css_rule_selector_probe, &reserialized);
    free(probe);
    if (n == 1 && reserialized) return reserialized;
    free(reserialized);
    return NULL;
}

/* CSSOM §6.4.3's setter: "Run the parse a group of selectors algorithm on the given value. If the algorithm returns a
   non-null value replace the associated selector list with the returned value. Otherwise, if the algorithm
   returns a null value, DO NOTHING." An invalid selector is silently ignored — not a throw, and not a stored
   invalid string, which is why the value goes back through the parser rather than into the slot. */
static JSValue js_rule_set_selector(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_STYLE, "CSSStyleRule");
    const char *v;
    char *reserialized;
    JSValueConst anchor;
    JSValue text;

    (void)magic;
    if (!r) return JS_EXCEPTION;
    v = JS_ToCString(ctx, val);
    if (!v) return JS_EXCEPTION;
    /* CSSOM §6.4.3 parses "a group of selectors"; a nested or scoped rule's value is a
       `<relative-selector-list>` in Chrome 155.0.8059.84 (measured: a nested `selectorText = '> .a'` stores
       `& > .a`, a scoped `'+ .q'` stores `+ .q`, a top-level `'> .top'` changes nothing), as its prelude is in
       CSS Nesting 1 §3.1 "Syntax". A nested rule stays in CSS Nesting 1 §6 "CSSOM"'s absolutized form, the
       premise css_nesting_resolve asserts. */
    anchor = rule_relative_anchor(r->parent_rule);
    reserialized = JS_IsNull(anchor) ? selector_list_reserialize(v, strlen(v))
                                     : css_nesting_relative_list_serialize(v, strlen(v));
    JS_FreeCString(ctx, v);
    if (reserialized) {
        if (!JS_IsNull(anchor) && rule_of(anchor)->type == RULE_TYPE_STYLE) {
            char *absolutized = css_nesting_absolutize(reserialized, strlen(reserialized));

            DCHECK(absolutized != NULL, "css_nesting_absolutize answered NULL; its contract is never NULL");
            free(reserialized);
            reserialized = absolutized;
        }
        /* THE CHANNEL IS FREE HERE, so the mint is tested BEFORE the record sees it. An attribute setter's
           return goes to idl_args_dispatch, which takes a JS_EXCEPTION straight into `s->ce_exc =
           JS_GetException(ctx)` and carries it out through idl_ce_finish — so unlike a creator's, this
           exception reaches the page. Publishing it instead would be worse than the creator's case rather than
           equal to it: `cow_record_set` releases the OLD value first, so a failed mint would DESTROY the
           selector the rule already had and then report success by returning JS_UNDEFINED. Leaving the rule
           unchanged and throwing is also what CSSOM §6.4.3 leaves behind for its own null branch. */
        text = JS_NewString(ctx, reserialized);
        free(reserialized);
        if (JS_IsException(text)) return text;
        rule_set(ctx, this_val, selector_text, text);
        return JS_UNDEFINED;
    }
    return JS_UNDEFINED;
}

/* CSSOM §6.4.7's setter, whose three steps are CSSOM §6.4.3's three with ONE algorithm swapped — and the quotation is
   CSSOM §6.4.7's own words, not CSSOM §6.4.3's: "run the parse a list of CSS page selectors algorithm on the given
   value. If the algorithm returns a non-null value replace the associated selector list with the returned value.
   Otherwise, if the algorithm returns a null value, do nothing." So an invalid page selector is silently ignored —
   `rule.selectorText = ':notapagepseudo'` leaves the rule exactly as it was, which css/cssom/cssom-pagerule.html
   asserts four times over — and the EMPTY STRING is not that case: it parses to the empty list, which is a non-null
   value, so `selectorText = ''` really does clear the list. IT IS A SECOND SETTER AND NOT A BRANCH IN THE ONE ABOVE,
   because the two attributes are two members of two interfaces over two grammars: a page selector list is
   CSS Paged Media §4.3's and is not a group of selectors at all — `named:first` is one and no Selectors production
   admits it. */
static JSValue js_rule_set_page_selector(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_PAGE, "CSSPageRule");
    const char *v;
    char *parsed;
    JSValue text;

    (void)magic;
    if (!r) return JS_EXCEPTION;
    v = JS_ToCString(ctx, val);
    if (!v) return JS_EXCEPTION;
    parsed = css_prelude_page_selectors(v, strlen(v));
    JS_FreeCString(ctx, v);
    if (parsed) {
        /* Tested before the record sees it, for the reason CSSOM §6.4.3's setter above gives: this return reaches the
           page, and publishing a failed mint would release the selector list the rule already had. */
        text = JS_NewString(ctx, parsed);
        free(parsed);
        if (JS_IsException(text)) return text;
        rule_set(ctx, this_val, selector_text, text);
    }
    return JS_UNDEFINED;
}

/* CSS Animations §6.2.2's setter, and it is neither of the two above. "If keyText is updated with an INVALID
   keyframe selector, a SyntaxError exception must be THROWN and the value of keyText must remain unchanged" —
   where CSSOM §6.4.3's and §6.4.7's both do nothing at all. Three attributes, three sentences, three bodies; folding
   them would have to carry the difference in a flag, and the flag is the sentence. */
static JSValue js_rule_set_key_text(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_KEYFRAME, "CSSKeyframeRule");
    const char *v;
    char *parsed;
    JSValue text;

    (void)magic;
    if (!r) return JS_EXCEPTION;
    v = JS_ToCString(ctx, val);
    if (!v) return JS_EXCEPTION;
    parsed = css_prelude_keyframe_selectors(v, strlen(v));
    JS_FreeCString(ctx, v);
    if (!parsed)
        return JS_ThrowDOMException(ctx, "SyntaxError", "the value is not a keyframe selector list");
    /* Tested before the record sees it, for the reason CSSOM §6.4.3's setter above gives — and the sentence quoted at
       this function's banner makes it sharper still: leaving the attribute unchanged is what CSS Animations §6.2.2
       owes on a failure, and publishing a failed mint would leave it changed to a value that is not a string at all.
       */
    text = JS_NewString(ctx, parsed);
    free(parsed);
    if (JS_IsException(text)) return text;
    rule_set(ctx, this_val, selector_text, text);
    return JS_UNDEFINED;
}

/* CSS Animations §6.3.2's `attribute CSSOMString name`, whose setter the specification states by NOT stating one:
   CSS Animations 1 §6.3.2 gives the attribute a definition ("the name of the keyframes, used by the animation-name
   property") and no setter steps, so Web IDL's own default applies and the value is simply set. It is NOT the
   `<keyframes-name>` grammar asked again — `rule.name = 'initial'` is a name every engine accepts and
   css/cssom/CSSKeyframesRule.html reads back, where `@keyframes initial {}` is a rule CSS Animations 1 §3 refuses to
   make. The two are different questions, and CSSOM §6.4's serialization is what makes the accepted one round-trip: it
   writes the excluded keywords AS A STRING. */
static JSValue js_rule_set_keyframes_name(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_KEYFRAMES, "CSSKeyframesRule");

    (void)magic;
    if (!r) return JS_EXCEPTION;
    DCHECK(JS_IsString(val),
           "CSS Animations 1 §6.3.2's `name` setter reached its body with a value that is not a string. The "
           "declaration runs "
           "the CSSOMString conversion (and parks on the page's `toString` if there is one) before the body "
           "is entered, so what arrives here is always the converted value");
    rule_set(ctx, this_val, keyframes_name, JS_DupValue(ctx, val));
    return JS_UNDEFINED;
}

/* css-counter-styles-3 §9.2's `name` setter: "If the value is an ASCII case-insensitive match for "none" or
   one of the non-overridable counter styles, do nothing and return. If the value is an ASCII case-insensitive
   match for any of the predefined counter styles, lowercase it. Replace the associated rule's name with an
   identifier equal to the value." The value is read as Blink reads it, one <counter-style-name> token with
   nothing around it, so `a b` and ` x ` do nothing (css17-chrome/cs2). */
static JSValue js_rule_set_counter_style_name(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_COUNTER_STYLE, "CSSCounterStyleRule");
    const char *v;
    char *name;
    JSValue text;

    (void)magic;
    if (!r) return JS_EXCEPTION;
    v = JS_ToCString(ctx, val);
    if (!v) return JS_EXCEPTION;
    name = css_counter_style_prelude_name(v, strlen(v), false);
    JS_FreeCString(ctx, v);
    if (!name) return JS_UNDEFINED;
    text = JS_NewString(ctx, name);
    free(name);
    if (JS_IsException(text)) return text;
    rule_set(ctx, this_val, counter_style_name, text);
    return JS_UNDEFINED;
}

/* Blink's CounterStyleSystem for a `system` value: an absent one is §3.1's initial `symbolic`, and every
   `extends` is one system before its extended style is resolved. */
static CssCounterStyleSystemKind counter_style_system_of(const char *system)
{
    CssCounterStyleValue v;
    CssCounterStyleSystemKind kind;
    bool parsed;

    if (!system) return CSS_CS_SYSTEM_SYMBOLIC;
    parsed = css_counter_style_value_parse(CSS_CS_SYSTEM, system, strlen(system), &v);
    DCHECKF(parsed, "an `@counter-style` rule's stored `system: %s` is outside its own grammar", system);
    if (!parsed) return CSS_CS_SYSTEM_SYMBOLIC;
    kind = v.system;
    css_counter_style_value_free(&v);
    return kind;
}

/* The count of symbols in a stored `symbols` or `additive-symbols` value, -1 where none is declared. */
static long counter_style_count_of(CssCounterStyleDescriptor d, const char *text)
{
    CssCounterStyleValue v;
    long n;
    bool parsed;

    if (!text) return -1;
    parsed = css_counter_style_value_parse(d, text, strlen(text), &v);
    DCHECKF(parsed, "an `@counter-style` rule's stored `%s: %s` is outside its own grammar",
            css_counter_style_descriptor_name(d), text);
    if (!parsed) return -1;
    n = (long)v.n_symbols;
    css_counter_style_value_free(&v);
    return n;
}

/* css-counter-styles-3 §9.2's descriptor setters: "parse the given value as the descriptor associated with
   the attribute. If the result is invalid according to the given descriptor's grammar, or would cause the
   @counter-style rule to not define a counter style, do nothing and abort these steps. ... If the attribute
   being set is system, and the new value would change the algorithm used, do nothing and abort these steps.
   ... Set the descriptor to the value." The two checks are Blink's NewValueInvalidOrEqual, which asks the
   symbol counts of only the `symbols` and `additive-symbols` setters. `magic` is the descriptor. */
static JSValue js_rule_set_counter_style(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_COUNTER_STYLE, "CSSCounterStyleRule");
    CssCounterStyleDescriptor d = (CssCounterStyleDescriptor)magic;
    char *v[CSS_CS_DESCRIPTOR_N], *block = NULL, *block_now;
    CssCounterStyleValue nv;
    const char *s;
    size_t bl = 0;
    bool ok = true;
    int i;

    DCHECKF(magic >= 0 && magic < CSS_CS_DESCRIPTOR_N, "a CSSCounterStyleRule setter ran with descriptor %d",
            magic);
    if (!r) return JS_EXCEPTION;
    s = JS_ToCString(ctx, val);
    if (!s) return JS_EXCEPTION;
    ok = css_counter_style_value_parse(d, s, strlen(s), &nv);
    JS_FreeCString(ctx, s);
    if (!ok) return JS_UNDEFINED;
    block_now = rule_text_copy(ctx, r->block_text, &bl);
    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, block_now), "an `@counter-style` rule's descriptor block is not a string");
    if (!block_now) { css_counter_style_value_free(&nv); return JS_EXCEPTION; }
    for (i = 0; i < CSS_CS_DESCRIPTOR_N; i++) v[i] = counter_style_block_value(block_now, (CssCounterStyleDescriptor)i);
    free(block_now);
    if (d == CSS_CS_SYSTEM)
        ok = counter_style_system_of(v[CSS_CS_SYSTEM]) == nv.system;
    else if (d == CSS_CS_SYMBOLS)
        ok = css_counter_style_symbols_define(counter_style_system_of(v[CSS_CS_SYSTEM]), (long)nv.n_symbols,
                                         counter_style_count_of(CSS_CS_ADDITIVE_SYMBOLS, v[CSS_CS_ADDITIVE_SYMBOLS]));
    else if (d == CSS_CS_ADDITIVE_SYMBOLS)
        ok = css_counter_style_symbols_define(counter_style_system_of(v[CSS_CS_SYSTEM]),
                                         counter_style_count_of(CSS_CS_SYMBOLS, v[CSS_CS_SYMBOLS]), (long)nv.n_symbols);
    if (ok && !(v[d] && strcmp(v[d], nv.text) == 0)) {
        free(v[d]);
        v[d] = nv.text;
        nv.text = NULL;
        block = counter_style_block_text(v);
    }
    css_counter_style_value_free(&nv);
    counter_style_values_free(v);
    if (block) {
        JSValue text = JS_NewString(ctx, block);

        free(block);
        if (JS_IsException(text)) return text;
        rule_set(ctx, this_val, block_text, text);
    }
    return JS_UNDEFINED;
}

/* CSS Fonts 4 §12.2's `fontFamily` SETTER. That IDL declares the attribute read-write and states no setter
   steps of its own, so what a setter can only be is the PRELUDE re-parsed: CSS Fonts 4 §6.9.1 "Basic syntax"
   gives the rule `<font-family-name>#` and nothing else, and the canonical serialization of that list is what
   the getter answers and what `cssText` prints.
   A VALUE OUTSIDE THE GRAMMAR DOES NOTHING, which is the answer every settable prelude in this file gives (the
   three `selector_text` setters each end in CSSOM §6.4.3's "if the algorithm returns a null value, do
   nothing"). §12.2 states no step for it at all, and the alternatives are both worse: throwing invents an
   exception the IDL does not declare, and storing the page's bytes unparsed would make `fontFamily` read back
   a string §6.9.1 says makes the rule invalid — which is a rule this engine would then serialize and the
   cascade would then have to refuse. */
static JSValue js_rule_set_font_family(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_FONT_FEATURE_VALUES, "CSSFontFeatureValuesRule");
    const char *v;
    char *family;

    (void)magic;
    if (!r) return JS_EXCEPTION;
    DCHECK(JS_IsString(val),
           "CSS Fonts 4 §12.2's `fontFamily` setter reached its body with a value that is not a string. The "
           "declaration runs the CSSOMString conversion — and parks on the page's `toString` if there is one — "
           "before the body is entered, so what arrives here is always the converted value");
    v = JS_ToCString(ctx, val);
    if (!v) return JS_EXCEPTION;
    family = css_font_family_name_list_value(v);
    JS_FreeCString(ctx, v);
    if (!family) return JS_UNDEFINED;
    rule_set(ctx, this_val, font_family, JS_NewString(ctx, family));
    free(family);
    return JS_UNDEFINED;
}

/* ---- CSS Animations 1 §6.3.3 through CSS Animations 1 §6.3.6 — the keyframes rule's list members ---- */

/* CSS Animations 1 §6.3.5 and CSS Animations 1 §6.3.6's MATCH, which the two sections state in identical words: "The
   number and order of the values in the specified keyframe selector must match those of the targeted keyframe rule(s).
   The match is not sensitive to white space around the values in the list." Both are therefore a comparison of
   CANONICAL forms — the stored keyText against the same grammar run over `select` — which is also what makes
   CSS Animations 1 §6.3.6's worked example come out right in both directions: `findRule('to')` finds the `100%` rule
   because both canonicalise to `100%`, and `findRule('75%')` finds nothing when the rule's own selector is `25%, 75%`,
   because a keyframe selector list is a LIST and not a set of keys. Answers the index of the LAST match — "the last
   declared CSSKeyframeRule matching" — or -1, which covers both "no rule matches" and "`select` is not a keyframe
   selector list at all". */
static int keyframes_match_last(JSContext *ctx, const CssRuleData *r, const char *select)
{
    char *want = css_prelude_keyframe_selectors(select, strlen(select));
    uint32_t n, i;
    int found = -1;

    if (!want) return -1;
    n = array_len(ctx, r->child_rules);
    for (i = 0; i < n; i++) {
        JSValue kid = JS_GetPropertyUint32(ctx, r->child_rules, i);
        const CssRuleData *kr = rule_of(kid);
        size_t kl = 0;
        char *have;

        DCHECK(kr != NULL && kr->type == RULE_TYPE_KEYFRAME,
               "a `@keyframes` rule's child list holds something that is not a CSSKeyframeRule — CSS Animations 1 §3 "
               "says the "
               "rule list inside one can only contain `<keyframe-block>` rules, and the two things that put a "
               "rule in this list (the parse and `appendRule`) both build one through keyframe_rule_new");
        have = kr ? rule_text_copy(ctx, kr->selector_text, &kl) : NULL;
        if (have && strcmp(have, want) == 0) found = (int)i;
        free(have);
        JS_FreeValue(ctx, kid);
    }
    free(want);
    return found;
}

/* CSS Animations 1 §6.3.4: "The appendRule method appends the passed CSSKeyframeRule at the end of the keyframes rule.
   rule: The rule to be appended, expressed in the same syntax as one entry in the @keyframes rule. A VALID rule is
   always appended e.g. even if its key(s) already exists." — so a duplicate key is appended and never replaces, which
   is what makes CSS Animations 1 §6.3.5's "the LAST declared" a question with two answers. "No Exceptions", so text
   that is not one entry is simply not appended: no SyntaxError, no IndexSizeError, nothing. IT PARSES THROUGH THE ONE
   BUILDER, with THIS rule as the enclosing rule, which is what makes the parsed text mean what it means inside a
   `@keyframes` — `0% { }` is a keyframe block here and an invalid style rule at a sheet's top level, and the enclosing
   rule is the only thing that says which. */
static JSValue js_rule_append_rule(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_KEYFRAMES, "CSSKeyframesRule");
    RuleBuild b;
    JSValue scratch, built;
    const char *text;
    unsigned n;

    (void)magic;
    if (!r) return JS_EXCEPTION;
    DCHECK(argc >= 1, "CSS Animations 1 §6.3.4's appendRule reached its body with no rule — its IDL argument is "
                      "required");
    text = JS_ToCString(ctx, argv[0]);
    if (!text) return JS_EXCEPTION;
    /* A SCRATCH LIST, so that text which is not exactly one keyframe block was never in the page's list. */
    scratch = JS_NewArray(ctx);
    CHECK(!JS_IsException(scratch), "cssom: the appendRule scratch list could not be allocated");
    b.ctx = ctx;
    b.sheet = r->parent_style_sheet;
    b.top_parent = this_val;
    b.top_list = scratch;
    n = build_run(&b, text, strlen(text));
    JS_FreeCString(ctx, text);
    DCHECK(!b.unbuilt[0],
           "a `@keyframes` body parse met an at-rule with no CSSOM §6.4 interface. Inside one, §3 admits only "
           "`<keyframe-block>` rules and rule_from_parse drops every at-rule before it can reach the crash, "
           "so this is that arm having stopped being taken");
    if (n != 1) { JS_FreeValue(ctx, scratch); return JS_UNDEFINED; }
    built = JS_GetPropertyUint32(ctx, scratch, 0);
    JS_FreeValue(ctx, scratch);
    DCHECK(css_rule_is(built), "CSS Animations 1 §6.3.4's appendRule built something that is not a CSS rule");
    rule_list_put(ctx, r->child_rules, array_len(ctx, r->child_rules), built);
    return JS_UNDEFINED;
}

/* CSS Animations 1 §6.3.5: "The deleteRule method deletes the last declared CSSKeyframeRule matching the specified
   keyframe selector. If no matching rule exists, the method does nothing." No exceptions, and no CSSOM §6.4
   remove-a-CSS-rule either: that algorithm's own steps are about `@namespace` ordering in a SHEET, and this list is a
   `@keyframes` body. What it does share is the ORPHANING — a removed rule's parent CSS rule and parent CSS style sheet
   become null, which CSSOM §6.4's own note calls "the only circumstance where null is returned". */
static JSValue js_rule_kf_delete_rule(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                      int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_KEYFRAMES, "CSSKeyframesRule");
    const char *select;
    JSValue old;
    int at;

    (void)magic;
    if (!r) return JS_EXCEPTION;
    DCHECK(argc >= 1, "CSS Animations 1 §6.3.5's deleteRule reached its body with no selector — its IDL argument is "
                      "required");
    select = JS_ToCString(ctx, argv[0]);
    if (!select) return JS_EXCEPTION;
    at = keyframes_match_last(ctx, r, select);
    JS_FreeCString(ctx, select);
    if (at < 0) return JS_UNDEFINED;
    old = JS_GetPropertyUint32(ctx, r->child_rules, (uint32_t)at);
    rules_remove_at(ctx, r->child_rules, (uint32_t)at);
    rule_orphan(ctx, old);
    JS_FreeValue(ctx, old);
    return JS_UNDEFINED;
}

/* CSS Animations 1 §6.3.6: "The findRule returns the last declared CSSKeyframeRule matching the specified keyframe
   selector." Its IDL return type is `CSSKeyframeRule?`, so no match is NULL — CSS Animations 1 §6.3.6's own example
   says so outright ("will set red to null"). */
static JSValue js_rule_find_rule(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                 int magic)
{
    const CssRuleData *r = rule_here_typed(ctx, this_val, RULE_TYPE_KEYFRAMES, "CSSKeyframesRule");
    const char *select;
    int at;

    (void)magic;
    if (!r) return JS_EXCEPTION;
    DCHECK(argc >= 1, "CSS Animations 1 §6.3.6's findRule reached its body with no selector — its IDL argument is "
                      "required");
    select = JS_ToCString(ctx, argv[0]);
    if (!select) return JS_EXCEPTION;
    at = keyframes_match_last(ctx, r, select);
    JS_FreeCString(ctx, select);
    return at < 0 ? JS_NULL : JS_GetPropertyUint32(ctx, r->child_rules, (uint32_t)at);
}

/* CSS Animations 1 §6.3.3's INDEXED PROPERTY GETTER — "returns the CSSKeyframeRule from the list of keyframes at the
 * indicated position ... The found rule or UNDEFINED if there is no rule at the specific index", which is
 * Web IDL §3.9's supported property indices exactly and is why this is core/idl_indexed.h's mechanism rather than a
 * second index parse. The `length` beside it is the attribute above, so Web IDL §3.7.9's step 1.1 also gives the
 * prototype %Array.prototype.values% as its @@iterator.
 *
 * IT LIVES ON THE RULE CLASS AND NOT ON A COLLECTION OBJECT, which is the whole reason the mechanism had to be
 * separable from that file's own class: a CSSKeyframesRule is a CSS RULE — it carries this component's record behind
 * this component's class opaque — and it ALSO answers `rule[0]`. One object cannot be two classes, so the exotic hooks
 * are this class's and the algorithm behind them is the shared one. EVERY OTHER RULE ANSWERS NOTHING HERE, and says so
 * by having no decl: the hooks below hand back a NULL decl for any type but this one, which core/idl_indexed.h reads
 * as "not an indexed interface" and which leaves an ordinary property lookup exactly as it was. */
static uint32_t keyframes_indexed_length(JSContext *ctx, JSValueConst self)
{
    const CssRuleData *r = rule_of(self);

    DCHECK(r != NULL && r->type == RULE_TYPE_KEYFRAMES,
           "CSS Animations 1 §6.3.3's indexed getter was asked for its length by something that is not a "
           "CSSKeyframesRule — the "
           "decl is handed out only for one type, so reaching this from another is that test having changed");
    return r ? array_len(ctx, r->child_rules) : 0;
}

static JSValue keyframes_indexed_item(JSContext *ctx, JSValueConst self, uint32_t i)
{
    const CssRuleData *r = rule_of(self);
    JSValue kid;

    DCHECK(r != NULL && r->type == RULE_TYPE_KEYFRAMES,
           "CSS Animations 1 §6.3.3's indexed getter was asked for an item by something that is not a "
           "CSSKeyframesRule");
    if (!r) return JS_UNDEFINED;
    kid = JS_GetPropertyUint32(ctx, r->child_rules, i);
    DCHECK(JS_IsUndefined(kid) || css_rule_is(kid),
           "a `@keyframes` rule's child list holds something that is not a CSS rule — its indexed getter "
           "declares `CSSKeyframeRule`, and the parse and `appendRule` are the only things that put one in");
    return kid;
}

static const IdlIndexedDecl KEYFRAMES_INDEXED = { "CSSKeyframesRule", keyframes_indexed_length,
                                                  keyframes_indexed_item, NULL };

/* The decl for THIS object, or NULL — the one place the "is this the interface with the indexed getter"
   question is asked, so the two hooks below cannot answer it differently.
   It runs on every own-property miss on every rule object and reads only the type. */
static const IdlIndexedDecl *rule_indexed_decl(JSValueConst obj)
{
    const CssRuleData *r = JS_GetOpaque(obj, g_rule_class);

    return (r && r->type == RULE_TYPE_KEYFRAMES) ? &KEYFRAMES_INDEXED : NULL;
}

static int rule_get_own_property(JSContext *ctx, JSPropertyDescriptor *desc, JSValueConst obj, JSAtom prop)
{
    return idl_indexed_own_property(ctx, desc, obj, prop, rule_indexed_decl(obj));
}

static int rule_own_property_names(JSContext *ctx, JSPropertyEnum **ptab, uint32_t *plen, JSValueConst obj)
{
    return idl_indexed_own_property_names(ctx, ptab, plen, obj, rule_indexed_decl(obj));
}

/* THE WRITE HALF OF THE SAME Web IDL §3.9, through the same one decl resolver — Web IDL §3.9.3 [[DefineOwnProperty]]
   and Web IDL §3.9.4 [[Delete]]. A `@keyframes` rule is a legacy platform object and `kf[0] = x` must not create an
   own property that shadows its indexed getter for ever; every other CSSRule resolves NULL and both algorithms then do
   exactly what the class did before they existed. */
static int rule_define_own_property(JSContext *ctx, JSValueConst obj, JSAtom prop, JSValueConst val,
                                    JSValueConst getter, JSValueConst setter, int flags)
{
    return idl_indexed_define_own_property(ctx, obj, prop, val, getter, setter, flags, rule_indexed_decl(obj));
}

static int rule_delete_property(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    return idl_indexed_delete_property(ctx, obj, prop, rule_indexed_decl(obj));
}

/* Web IDL §3.9.5 [[PreventExtensions]] — and this class is exactly why that answer is asked PER OBJECT. A CSSRule is a
   legacy platform object only when it is the `@keyframes` rule that carries CSS Animations 1 §6.3.3's indexed getter,
   so `Object.freeze(keyframesRule)` must throw and `Object.freeze(styleRule)` must succeed. One flag on the class
   could not have said that; the decl resolver already does. */
static int rule_prevent_extensions(JSContext *ctx, JSValueConst obj)
{
    (void)ctx;
    return rule_indexed_decl(obj) ? 0 : 1;
}

static JSClassExoticMethods g_rule_exotic = {
    .get_own_property = rule_get_own_property,
    .get_own_property_names = rule_own_property_names,
    .define_own_property = rule_define_own_property,
    .delete_property = rule_delete_property,
    .prevent_extensions = rule_prevent_extensions,
    /* An index parse and a read of this component's own Array. A Web IDL indexed property getter has no
       accessor by construction, which is what lets the engine's own read path run it from C. */
    .get_own_property_no_user_code = true,
};

/* ---- CSSOM §6.4.5's insertRule and deleteRule ------------------------------------------------------------------- */

/* CSSOM §6.4.5: "The insertRule(rule, index) method must return the result of invoking insert a CSS rule rule into
   the child CSS rules at index, WITH THE NESTED FLAG SET." That flag is the whole difference from CSSOM §6.1.2's, so
   it is passed to the one algorithm rather than re-derived inside it. */
static JSValue js_rule_insert_rule(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic)
{
    const CssRuleData *r = rule_here_grouping(ctx, this_val);
    const char *text;
    uint32_t index = 0;
    JSValue list, out;

    (void)magic;
    if (!r) return JS_EXCEPTION;
    DCHECK(argc >= 1, "CSSOM §6.4.5's insertRule reached its body with no rule — its first IDL argument is required");
    /* Both arguments arrive CONVERTED — `CSSOMString rule` and `optional unsigned long index = 0` are the
       declaration's work — OR AS UNKNOWN EXTERNAL INPUT, which crosses a Web IDL §3.2 conversion AS ITSELF so that
       opacity survives it. This comment used to stop at the first clause and conclude "so nothing here runs the page's
       code", under which a raw `JS_ToUint32` of the index stood; CSS Properties and Values API 1 §3.2's conversion is
       a BOUNDARY and never a guarantee that what arrives is a Number. CSS_RULE_INSERT_INDEX reads the known value
       through the one copy of the arithmetic and names the fork it cannot yet perform. */
    if (argc >= 2) CSS_RULE_INSERT_INDEX(ctx, index, argv[1], "CSSOM §6.4.5's `insertRule`");
    text = JS_ToCString(ctx, argv[0]);
    if (!text) return JS_EXCEPTION;
    list = rule_child_rules(ctx, this_val);
    out = css_rule_list_insert(ctx, list, r->parent_style_sheet, this_val, index, text, /*nested*/ true);
    JS_FreeValue(ctx, list);
    JS_FreeCString(ctx, text);
    return out;
}

/* CSSOM §6.4.5: "The deleteRule(index) method must remove a CSS rule from the child CSS rules at index."
 *
 * IT IS A STEP MACHINE BECAUSE ITS ONE ARGUMENT CAN BE UNKNOWN, AND A PLAIN BODY CANNOT ASK. `JS_ToUint32` on
 * `argv[0]` stood here under a comment saying the declaration had already converted it — the shape
 * core/idl_args.h bans by name ("A BODY MAY NOT CALL JS_ToFloat64 ON ITS OWN ARGUMENT") — and Web IDL §3.2's
 * conversion is a BOUNDARY unknown external input crosses AS ITSELF, so `rule.deleteRule(location.hash.length)`
 * reached this line still holding the unknown and the coercion owed C a number it cannot have. That coercion
 * does not return a wrong number: ToNumber hands a concolic straight back and the engine aborts INSIDE it, one
 * frame below this file, which is why CHECKING THE RETURN IS NO DEFENCE — there is no return to check.
 * THE KNOWN VALUE IS ANSWERED BY THE ONE COPY OF THE ARITHMETIC (core/idl_index_arg.h's
 * `idl_index_arg_known`), which for an already-converted argument is exactly the assert pair this site would
 * otherwise write itself: the operand is a Number, and reading it back cannot throw. So the discarded return
 * is not asserted dead, it is REMOVED.
 * THE UNKNOWN IS CSSOM §6.4's OWN FORK and asking it is what a plain body has nowhere to park for: step_fork_run
 * snapshots the MACHINE, and a C activation has no state to clone. css_rule_delete_index_run holds the
 * question — CSSOM §6.4's positions and CSSOM §6.4's IndexSizeError over core/idl_index_arg.h's elimination chain —
 and * this body holds the receiver, the list and the completion. */
#define RD_STAGES(X)                                                                                          \
    X(RD_REMOVE,                                                                                              \
      "CSSOM §6.4.5 The CSSGroupingRule Interface deleteRule(index) (the deleteRule(index) method must "       \
      "remove a CSS rule from the child CSS rules at index)")
enum { IDL_STEP_STAGE_BASE(RD_STAGES) RD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const RD_STEPS[] = { RD_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* NOTHING IS OWNED, so the visit names nothing — the state is the chain's cursor and the buffer its key is
   spelled into, neither of them a JSValue. It is DECLARED rather than omitted because a machine with no
   `visit` cannot be forked and is refused at registration, and forking is the whole of what this one is for. */
static void rd_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int js_rule_delete_rule(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                               JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    IdlIndexChain *s = state;
    uint32_t index = 0;
    JSValue list, out;
    int rc;

    (void)out_cb; (void)out_argc;
    /* This machine makes no request that delivers a value, so nothing below reads the answer to one. Freed on
       every entry, above everything else, because it belongs to no link of the chain. */
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == RD_REMOVE,
           "CSSOM §6.4.5's deleteRule resumed into a stage the algorithm does not have — it is ONE sentence, and the "
           "chain of questions it may ask is a cursor on this machine's own state rather than a stage apiece, "
           "so a second stage means a resume landed in another algorithm's numbering");
    /* CSSOM §6.4.5 declares no `optional`, so a short call is the DECLARATION's to refuse. An equality and not a
       `>=`, so the day this member's IDL grows a position the assert names the line below that assumes one. */
    DCHECK(argc == 1,
           "CSSOM §6.4.5's deleteRule reached its body with an argument count its declaration does not produce — its "
           "one `unsigned long index` is required, so Web IDL §3.6's argument-count check refuses a shorter call "
           "before "
           "this body is entered");
    /* Re-derived on every entry rather than held across the fork, for the reason core/timing/timer.c gives for
       its own global: no line between the entry and the ask runs the page's code — step_fork_run only clones
       and re-enters — so re-deriving cannot answer differently, and holding a rule record on a state that
       PARKS would keep a raw C pointer across a park. */
    if (!rule_here_grouping(ctx, hdr->this_val))
        return JS_STEP_ABRUPT;   /* Web IDL §3.7.7 Operations' TypeError on a receiver that is not a grouping rule */
    list = rule_child_rules(ctx, hdr->this_val);
    if (concolic_is(argv[0])) {
        rc = css_rule_delete_index_run(ctx, hdr, s, argv[0], list, &index);
        if (rc) {
            JS_FreeValue(ctx, list);
            return rc;   /* parked at the fork, or step 2's IndexSizeError already thrown */
        }
    } else {
        /* THE KNOWN VALUE, THROUGH THE ONE COPY OF THE ARITHMETIC AND ITS ASSERTS. This arm used to spell out
           `idl_number_of` and Web IDL §3.2.4.6's two postconditions itself, in the same words as the other
           `deleteRule` and as every `item(index)` — one fact written eleven times. It is
           core/idl_index_arg.h's now, beside the chain that answers the unknown half. */
        index = idl_index_arg_known(ctx, argv[0], CSS_RULE_REMOVE_INDEX_ALGORITHM);
    }
    out = css_rule_list_delete(ctx, list, rule_of(hdr->this_val)->parent_style_sheet, index);
    JS_FreeValue(ctx, list);
    if (JS_IsException(out))
        return JS_STEP_ABRUPT;
    *presult = out;
    return JS_STEP_DONE;
}

/* The last two are STATED rather than left to the initializer, because both are declarations and not padding:
   `catches_abrupt` 0 says this algorithm does NOT handle an abrupt request result itself — it makes no request
   that can deliver one, so the epilogue's handling is the right one — and `unforkable` NULL says this machine
   may ALWAYS be forked, which is the whole of what it exists for. */
static const IdlStepDecl RD_DECL = {
    js_rule_delete_rule, sizeof(IdlIndexChain), rd_visit, NULL,
    "CSSOM §6.4.5 The CSSGroupingRule Interface deleteRule(index)", RD_STEPS, 0, NULL
};

/* ---- CSSOM §6.4.3's `style`, and the DECLARATIONS behind it ----------------------------------------------------- */

/* THE FOUR `style` ATTRIBUTES, WHICH ARE ONE MEMBER OVER ONE FIELD. CSSOM §6.4.3 states it: "The style
   attribute must return a CSSStyleProperties object for the style rule, with the following properties:
   computed flag unset, readonly flag unset, declarations the declared declarations in the rule, in specified
   order, parent CSS rule this, owner node null" — and CSS Fonts 5 §9.1's, CSSOM §6.4.7's and §6.4.8's say the
   same five things (CSSOM §6.4.7 over `the declared descriptors in the rule`). [SameObject], so the
   block is remembered on the record: a page holds `rule.style` and compares it, and a fresh object per read
   makes every such comparison false. A rule has exactly ONE block object, which is why they share `r->style`.
   WHAT DIFFERS IS THE INTERFACE, and the table says so once: CSSOM §6.4.3's and §6.4.8's hand back a
   CSSStyleProperties, CSS Fonts 5 §9.1's a CSSFontFaceDescriptors, CSSOM §6.4.7's a CSSPageDescriptors. CSSOM §6.4.8's
   choice is the corpus's own — css/cssom/idlharness.html lists `sheet.cssRules[2].cssRules[0].style` under
   CSSStyleProperties, where it lists `sheet.cssRules[2].style` under CSSPageDescriptors. The IDL in
   @webref/idl types it `CSSStyleDeclaration`, which a CSSStyleProperties IS; the editor's draft types it
   `CSSMarginDescriptors`, an interface CSSOM references twice and never declares anywhere, so there is no
   member list to build one from and the corpus contradicts it outright.
   CSS Animations §6.2.2's is the fifth and it says the same five things about a `<keyframe-block>` ("readonly
   flag unset, declarations the declared declarations in the rule in specified order, parent CSS rule the
   context object, owner node null"), and its IDL types it `CSSStyleProperties` — the editor's draft and the
   @webref/idl corpus agree on that word, so there is no third interface here and no disagreement to settle.
   The memo is per-flow because `rule_set` captures the record before it stores the block: the block belongs to the
   flow that first asked for it, and a sibling that asks gets its own over the same declarations. */
enum { STYLE_OF_STYLE_RULE = 0, STYLE_OF_FONT_FACE, STYLE_OF_PAGE, STYLE_OF_MARGIN, STYLE_OF_KEYFRAME,
       STYLE_OF_NESTED_DECLARATIONS, STYLE_OF_POSITION_TRY };

static JSValue js_rule_style(JSContext *ctx, JSValueConst this_val, int magic)
{
    static const struct {
        uint16_t    type;
        const char *iface;
        JSValue   (*create)(JSContext *, JSValueConst);
    } OF[] = {
        { RULE_TYPE_STYLE,     "CSSStyleRule",    cssom_style_properties_for_rule },
        { RULE_TYPE_FONT_FACE, "CSSFontFaceRule", cssom_font_face_descriptors_for_rule },
        { RULE_TYPE_PAGE,      "CSSPageRule",     cssom_page_descriptors_for_rule },
        { RULE_TYPE_MARGIN,    "CSSMarginRule",   cssom_style_properties_for_rule },
        { RULE_TYPE_KEYFRAME,  "CSSKeyframeRule", cssom_style_properties_for_rule },
        /* CSS Nesting 1 §6.1: a CSSStyleProperties with CSSOM §6.4.3's properties over the rule's declarations */
        { RULE_TYPE_NESTED_DECLARATIONS, "CSSNestedDeclarations", cssom_style_properties_for_rule },
        /* CSS Anchor Positioning 1 §8.1: a CSSPositionTryDescriptors over the rule's declarations */
        { RULE_TYPE_POSITION_TRY, "CSSPositionTryRule", cssom_position_try_descriptors_for_rule },
    };
    const CssRuleData *r;

    DCHECK(magic >= 0 && magic < (int)(sizeof(OF) / sizeof(OF[0])),
           "a `style` attribute ran with a magic no interface in this table declares — the magic is written by "
           "the prototype install below and by nothing else");
    r = rule_here_typed(ctx, this_val, OF[magic].type, OF[magic].iface);
    if (!r) return JS_EXCEPTION;
    if (!JS_IsObject(r->style)) {
        /* `cssd_new` propagates its own idl_indexed_new failure, and this getter's return reaches the page, so
           the failure is RETURNED rather than memoized. Publishing it would put a value that is not an object
           in the slot this same `!JS_IsObject` test reads, so the next get would mint again — a memo that
           remembers a failure is not a memo, and the record would be carrying an exception across every park
           and resume in between. */
        JSValue block = OF[magic].create(ctx, this_val);

        if (JS_IsException(block)) return block;
        rule_set(ctx, this_val, style, block);
    }
    return JS_DupValue(ctx, r->style);
}

/* THE RULE'S DECLARATIONS, as the text they are. CSSOM §6.6's block reads them through here and writes them back
   through the setter below, so the two components share ONE storage rather than each keeping a copy that could
   disagree — which is the same reason an element's block is the `style` attribute and not a parsed cache.
   OWNED: the caller frees. NULL for a rule whose body is empty and for one that has no body at all. */
char *css_rule_block_text(JSContext *ctx, JSValueConst rule, size_t *plen)
{
    const CssRuleData *r = rule_of(rule);
    char *out;

    DCHECK(r != NULL, "a rule's declaration block was read off something that is not a CSS rule");
    DCHECK(plen != NULL, "a rule's declaration block was read with nowhere to report its length");
    out = rule_text_copy(ctx, r->block_text, plen);
    if (out && *plen == 0) { free(out); return NULL; }
    return out;
}

/* The write half. Its `rule_set` captures the record before it publishes, so one arm's `rule.style.color = 'red'`
   is invisible to its sibling and to every flow the frontier resumes afterwards. */
void css_rule_set_block_text(JSContext *ctx, JSValueConst rule, const char *text, size_t len)
{
    const CssRuleData *r = rule_of(rule);

    DCHECK(r != NULL, "a rule's declaration block was written on something that is not a CSS rule");
    DCHECK(text != NULL, "a rule's declaration block was written with no text — an emptied block is the empty "
                         "string, which is what serializing no declarations produces");
    DCHECK(r->type == RULE_TYPE_STYLE || r->type == RULE_TYPE_FONT_FACE || r->type == RULE_TYPE_PAGE ||
           r->type == RULE_TYPE_MARGIN || r->type == RULE_TYPE_KEYFRAME || r->type == RULE_TYPE_NESTED_DECLARATIONS ||
           r->type == RULE_TYPE_POSITION_TRY,
           "CSSOM §6.6's declaration block wrote its text back onto a rule that HAS no declaration block. A rule's "
           "`style` attribute is the only thing that reaches this, and it is declared by CSSOM §6.4.3's "
           "CSSStyleRule, CSS Fonts 5 §9.1's CSSFontFaceRule, §6.4.7's CSSPageRule, §6.4.8's CSSMarginRule and "
           "CSS Animations §6.2's CSSKeyframeRule and by nothing else in this build");
    /* THE RULE'S OWN RESTRICTION, ON THE WRITE SIDE. `setProperty`, `style.cssText =` and every descriptor
       attribute reach the record through this one function, so filtering here is what makes
       `pageRule.style.setProperty('transform', 'scale(1)')` and
       `keyframeRule.style.setProperty('animation-name', 'none')` take no effect and leaves `length` at what
       the context really declares — css/cssom/rule-restrictions.html reads both, on both rules, through both
       `setProperty` and `cssText`. The text is stored declarations, so a context's refusal of `!important`
       does not apply: that is §6.6.1's cssText setter's parse, and setProperty's `important` priority stands,
       as Chrome 155.0.8059.84 keeps it on a keyframe and an `@position-try` (css20-chrome/pt2.html). */
    if (rule_block_context(r->type) != CSSOM_BLOCK_UNRESTRICTED) {
        char *kept = cssom_serialize_stored_declarations(text, len, rule_block_context(r->type));

        rule_set(ctx, rule, block_text, JS_NewString(ctx, kept ? kept : ""));
        free(kept);
        return;
    }
    rule_set(ctx, rule, block_text, JS_NewStringLen(ctx, text, len));
}

CssomBlockContext css_rule_declarations_context(JSValueConst rule)
{
    const CssRuleData *r = rule_of(rule);

    DCHECK(r != NULL, "a declaration block's context was asked of something that is not a CSS rule");
    return rule_block_context(r->type);
}

/* ---- the AUTHOR CASCADE's view ----------------------------------------------------------------------------- */

/* The walk's own state: the text it is building, the per-emitted-rule layer it is building beside it, and the
   CSS Cascade 5 §6.4.3 order it declares every layer it meets into. See css_rule.h for why the second and
   third exist. */
typedef struct {
    RBuf                 out;
    const CssLayerNode **layer;
    /* beside `layer`, the innermost `@container` query each emitted rule sits in, NULL outside every one */
    const ContainerQuery **cq;
    /* beside `layer`, the innermost `@scope` each emitted rule is a scoped style rule of, NULL outside every one */
    const CssScope     **scope;
    /* beside `layer`, each emitted rule's stored declarations (CssRuleCascadeSheet's `decls`), owned */
    CssomExactDeclarations **decls;
    uint32_t             n, cap;
    CssLayerOrder       *order;
    /* the `@container` queries the walk met, owned */
    ContainerQuery     **cq_owned;
    uint32_t             ncq_owned, cq_owned_cap;
    /* the `@scope` rules the walk met, owned */
    CssScope           **scope_owned;
    uint32_t             nscope_owned, scope_owned_cap;
    /* CSS Properties and Values API 1 §3's registrations the walk met, in document order, owned; a scratch
       emitter records none, since what it writes is discarded */
    CssPropertyRegistrationEntry *regs;
    uint32_t             nregs, regs_cap;
    /* CSS Animations 1 §3's applying `@keyframes` rules the walk met, in document order, owned; none for a
       scratch emitter, for the same reason */
    CssRuleKeyframes    *keyframes;
    uint32_t             nkeyframes, keyframes_cap;
    /* css-fonts-4 §4.1's applying `@font-face` rules the walk met, in document order, owned; none for a
       scratch emitter, since a font face is per document and a scratch condition holds per element */
    CssRuleFontFace     *font_faces;
    uint32_t             nfont_faces, font_faces_cap;
    /* css-counter-styles-3 §3's applying `@counter-style` rules the walk met, in document order, owned; none
       for a scratch emitter, since a counter style is per tree scope */
    CssRuleCounterStyle *counter_styles;
    uint32_t             ncounter_styles, counter_styles_cap;
    bool                 scratch;
} CascadeEmit;

static void cascade_emit_registration(JSContext *ctx, CascadeEmit *e, const CssRuleData *r);
static void cascade_emit_registrations_free(CascadeEmit *e);
static void cascade_emit_keyframes(JSContext *ctx, CascadeEmit *e, const CssRuleData *r, const CssLayerNode *layer);
static void cascade_emit_font_face(JSContext *ctx, CascadeEmit *e, const CssRuleData *r);
static void cascade_emit_counter_style(JSContext *ctx, CascadeEmit *e, const CssRuleData *r,
                                       const CssLayerNode *layer);

/* The memo of `@media` answers the walk's current run reads (core/css/media_query.h): set for the run's length
   and cleared at every return, so it is never kept across a rest. */
STATIC_ACTIVATION static MediaQueryMemo *g_emit_memo;

/* Record which cascade layer the rule just written into `e->out` belongs to, and which `@container` query `cq`
   it is nested in. NULL layer is CSSOM §6.4's non-style rules — see the header for why the caller reads that as
   a statement rather than as a hole. */
static void cascade_emit_mark(CascadeEmit *e, const CssLayerNode *layer, const ContainerQuery *cq,
                              const CssScope *scope, CssomExactDeclarations *decls)
{
    if (e->n == e->cap) {
        uint32_t cap = e->cap ? e->cap * 2 : 16;
        const CssLayerNode **grown = lexbor_realloc(e->layer, (size_t)cap * sizeof(*grown));
        const ContainerQuery **grown_cq = lexbor_realloc(e->cq, (size_t)cap * sizeof(*grown_cq));
        const CssScope **grown_scope = lexbor_realloc(e->scope, (size_t)cap * sizeof(*grown_scope));
        CssomExactDeclarations **grown_decls = lexbor_realloc(e->decls, (size_t)cap * sizeof(*grown_decls));

        CHECK(grown != NULL && grown_cq != NULL && grown_scope != NULL && grown_decls != NULL,
              "cssom: OOM recording a rule's cascade layer for the author cascade");
        e->layer = grown;
        e->cq = grown_cq;
        e->scope = grown_scope;
        e->decls = grown_decls;
        e->cap = cap;
    }
    e->cq[e->n] = cq;
    e->scope[e->n] = scope;
    e->decls[e->n] = decls;
    e->layer[e->n++] = layer;
}

/* The declarations `r`'s CSSOM §6.6 block stores while `block` (the rule's block text, `bl` bytes) is that store's
   projection, or NULL where the emitted text is what the match parses: a rule no page took `style` of, a block
   text written by anything but the block, and a scratch emitter, whose text is discarded. OWNED. */
static CssomExactDeclarations *cascade_stored_decls(JSContext *ctx, const CascadeEmit *e, const CssRuleData *r,
                                                    const char *block, size_t bl)
{
    CssomExactDeclarations *d;

    if (e->scratch || !JS_IsObject(r->style)) return NULL;
    d = calloc(1, sizeof *d);
    CHECK(d != NULL, "cssom: OOM recording a rule's stored declarations for the author cascade");
    if (cssom_block_exact_declarations(ctx, r->style, block, bl, d)) return d;
    free(d);
    return NULL;
}

/* The per-rule stored declarations `e` owns, `n` of them. */
static void cascade_emit_decls_free(CssomExactDeclarations **decls, uint32_t n)
{
    uint32_t i;

    for (i = 0; decls != NULL && i < n; i++)
        if (decls[i] != NULL) {
            cssom_exact_declarations_free(decls[i]);
            free(decls[i]);
        }
    free(decls);
}

/* CSS Conditional 5 §5.4's condition of the `@container` rule `r`, nested in `up`, owned by `e`. */
static const ContainerQuery *cascade_container_query(JSContext *ctx, CascadeEmit *e, const CssRuleData *r,
                                                     const ContainerQuery *up)
{
    CssContainerConditions conds;
    uint32_t i;

    conds.n = container_count(ctx, r);
    conds.v = lexbor_calloc(conds.n, sizeof *conds.v);
    CHECK(conds.v != NULL, "cssom: OOM reading an `@container` rule's conditions for the author cascade");
    for (i = 0; i < conds.n; i++) {
        conds.v[i].name = container_part(ctx, r, i, 0);
        conds.v[i].query = container_part(ctx, r, i, 1);
        CHECK(conds.v[i].name != NULL && conds.v[i].query != NULL,
              "cssom: OOM reading an `@container` rule's conditions for the author cascade");
    }
    if (e->ncq_owned == e->cq_owned_cap) {
        uint32_t cap = e->cq_owned_cap ? e->cq_owned_cap * 2 : 4;
        ContainerQuery **grown = lexbor_realloc(e->cq_owned, (size_t)cap * sizeof(*grown));

        CHECK(grown != NULL, "cssom: OOM holding an `@container` rule's condition for the author cascade");
        e->cq_owned = grown;
        e->cq_owned_cap = cap;
    }
    e->cq_owned[e->ncq_owned] = container_query_new(&conds, up);
    css_container_conditions_free(&conds);
    return e->cq_owned[e->ncq_owned++];
}

static void cascade_emit_queries_free(CascadeEmit *e)
{
    uint32_t i;

    for (i = 0; i < e->ncq_owned; i++) container_query_free(e->cq_owned[i]);
    free(e->cq_owned);
    free((void *)e->cq);
    e->cq_owned = NULL;
    e->cq = NULL;
    e->ncq_owned = e->cq_owned_cap = 0;
    for (i = 0; i < e->nscope_owned; i++) css_scope_free(e->scope_owned[i]);
    free(e->scope_owned);
    free((void *)e->scope);
    e->scope_owned = NULL;
    e->scope = NULL;
    e->nscope_owned = e->scope_owned_cap = 0;
}

/* WHAT `&` NAMES WHERE THE WALK CURRENTLY IS — CSS Nesting §4's "the elements matched by the parent rule", as
   the nearest ancestor style rule's selector list IN THE FORM THE WALK EMITTED IT. `sel` is NULL at a sheet's
   top level, which is the positive statement that no rule here is nested and none of them resolves anything.
   IT CARRIES THE EMITTED FORM AND NOT THE STORED ONE, which is what makes arbitrary depth fall out of one
   level's rule: an inner rule of `.a { .b { .c { } } }` resolves against `:is(.a) .b`, so it comes out as
   `:is(:is(.a) .b) .c` — whose specificity, by Selectors 4 §15 "Calculating a selector's specificity", is the
   (0,3,0) the flattened `.a .b .c` has. Resolving against the STORED `& .b` would leave an unresolved nesting
   selector in the sheet the matcher parses. */
/* `scoped` is a context whose selectors are relative to `:scope` rather than to a style rule's, so one may hold no
   `&`: an `@scope` body (`sel` is `:where(:scope)`) or a `<scope-start>` at a sheet's top level (`:scope`). */
typedef struct { const char *sel; size_t len; bool scoped; } CascadeNest;

/* One rule list the walk is in: the list (owned) and the next index; the emitter its rules write into, which is
   `scratch` when the frame owns one; the layer they sit in; and what their `&` resolves to, which is `own` (its
   selector owned) when the frame's rule is a style rule and an ancestor frame's otherwise. Frames are allocated
   one by one, so `e` and `nest` stay valid while the frames below them live. */
typedef struct CascadeFrame CascadeFrame;
struct CascadeFrame {
    CascadeFrame      *up;
    JSValue            kids;
    uint32_t           n, i;
    CascadeEmit       *e;
    CascadeEmit        scratch;
    bool               owns_scratch;
    CssLayerNode      *cur;
    const CascadeNest *nest;
    CascadeNest        own;
    const ContainerQuery *cq;   /* the innermost `@container` query the list is in, owned by an emitter above */
    const CssScope       *scope;   /* the innermost `@scope` the list is in, owned by an emitter above */
};

/* A frame over `kids` (taken), writing into `e` or, for `scratch`, into a scratch emitter that shares only `e`'s
   layer order. `own_sel` (taken, `own_len` bytes) is the style rule whose nested rules these are; NULL keeps
   `nest`. */
static CascadeFrame *cascade_frame_new(JSContext *ctx, JSValue kids, CascadeEmit *e, bool scratch,
                                       CssLayerNode *cur, const CascadeNest *nest, char *own_sel, size_t own_len,
                                       const ContainerQuery *cq, const CssScope *scope)
{
    CascadeFrame *f = lexbor_calloc(1, sizeof *f);

    CHECK(f != NULL, "cssom: OOM walking a sheet's rules for the author cascade");
    f->kids = kids;
    f->n = array_len(ctx, kids);
    f->owns_scratch = scratch;
    if (scratch) {
        f->scratch.order = e->order;
        f->scratch.scratch = true;
        f->e = &f->scratch;
    } else {
        f->e = e;
    }
    f->cur = cur;
    f->cq = cq;
    f->scope = scope;
    f->own.sel = own_sel;
    f->own.len = own_len;
    f->nest = own_sel ? &f->own : nest;
    DCHECK(!f->nest || (f->nest->sel != NULL && f->nest->len > 0),
           "the author cascade descended into a nested rule list with an EMPTY parent selector to resolve `&` "
           "against. CSS Nesting 1 §4's nesting selector is \"the elements matched by the parent rule\", and the "
           "style arm below emits nothing at all for a rule whose selector list it could not read");
    return f;
}

static void cascade_frame_free(JSContext *ctx, CascadeFrame *f)
{
    JS_FreeValue(ctx, f->kids);
    if (f->owns_scratch) {
        free(f->scratch.out.s);
        free(f->scratch.layer);
        cascade_emit_decls_free(f->scratch.decls, f->scratch.n);
        cascade_emit_queries_free(&f->scratch);
        cascade_emit_registrations_free(&f->scratch);
    }
    free((char *)f->own.sel);
    free(f);
}

/* `sel` with every `&` replaced by `:is(<nest>)` (CSS Nesting 1 §4); a scoped selector anchored by `:scope`
   alone has none to replace. OWNED. */
static char *cascade_resolve(const char *sel, const CascadeNest *nest)
{
    size_t n = strlen(sel);
    char *out;

    if (css_nesting_contains(sel, n)) return css_nesting_resolve(sel, n, nest->sel, nest->len);
    DCHECK(nest->scoped, "a nested style rule's stored selector holds no nesting selector; it is absolutized");
    out = reclaim_strdup(sel);
    CHECK(out != NULL, "cssom: OOM resolving a scoped style rule's selector");
    return out;
}

/* CSS Cascade 6 §3.5.4's scope of the `@scope` rule `r`, its selectors resolved in the walk's context, held by
   `e`; nested in `up`. `<scope-start>` is relative to the nesting context: a style rule's `&`, an enclosing
   `@scope`'s `:scope`, or at a sheet's top level `&` as `:scope` (§3.5.5 "Scope Nesting"). `<scope-end>` is
   relative to the rule's own root, as its scoped style rules are. NULL when a resolved list is no selector list:
   the rule then has no root. */
static const CssScope *cascade_scope(JSContext *ctx, CascadeEmit *e, const CssRuleData *r, const CascadeNest *nest,
                                     const CssScope *up)
{
    static const CascadeNest TOP = { ":scope", 6, true }, SCOPED = { ":where(:scope)", 14, true };
    char *start = rule_opt_text(ctx, r->scope_start), *end = rule_opt_text(ctx, r->scope_end);
    char *start_text = NULL, *end_text = NULL;
    CssScope *s;

    if (start) {
        char *abs = !nest        ? NULL
                  : nest->scoped ? css_nesting_absolutize_scoped(start, strlen(start))
                                 : css_nesting_absolutize(start, strlen(start));

        start_text = cascade_resolve(abs ? abs : start, nest ? nest : &TOP);
        free(abs);
    }
    if (end) {
        char *abs = css_nesting_absolutize_scoped(end, strlen(end));

        end_text = cascade_resolve(abs, &SCOPED);
        free(abs);
    }
    s = css_scope_new(start_text, end_text, up);
    free(start);
    free(end);
    free(start_text);
    free(end_text);
    if (!s) return NULL;
    if (e->nscope_owned == e->scope_owned_cap) {
        uint32_t cap = e->scope_owned_cap ? e->scope_owned_cap * 2 : 4;
        CssScope **grown = lexbor_realloc(e->scope_owned, (size_t)cap * sizeof(*grown));

        CHECK(grown != NULL, "cssom: OOM holding an `@scope` rule for the author cascade");
        e->scope_owned = grown;
        e->scope_owned_cap = cap;
    }
    e->scope_owned[e->nscope_owned] = s;
    return e->scope_owned[e->nscope_owned++];
}

/* One rule's contribution to the text the selector matcher re-parses, and to CSS Cascade 5 §6.4.3's layer
   order. A STYLE rule contributes itself, in the layer it is nested in, FOLLOWED BY ITS OWN NESTED RULES;
   a CONDITIONAL GROUP rule contributes its children when its condition holds and nothing when it does not, which
   is what `@media` MEANS and is the whole reason the cascade cannot simply read a sheet's top level. `cur` is the
   cascade layer this rule sits in — CSS Cascade 5 §6.4.3's implicit outer layer at a sheet's top level, and the layer
   a `@layer` block declares inside it. `nest` is what a nested rule's `&` resolves to; see above. A rule whose
   children are walked next hands back their frame in `*descend`. */
static bool cascade_emit_one(JSContext *ctx, JSValueConst rule, CascadeEmit *e, CssLayerNode *cur,
                             const CascadeNest *nest, const ContainerQuery *cq, const CssScope *scope,
                             CascadeFrame **descend)
{
    const CssRuleData *r = rule_of(rule);
    size_t sl = 0, bl = 0;
    char *sel, *block;
    CssomExactDeclarations *stored;

    DCHECK(r != NULL,
           "a CSS style sheet's rule list holds something that is not a CSS rule — CSSOM §6.4's insert is the only "
           "thing that ever puts one in, and it asserts the same premise from the other side");
    if (!r) return false;
    if (r->type == RULE_TYPE_MEDIA) {
        MediaQuerySet *set = media_list_query_set(ctx, r->media);
        bool applies;

        DCHECK(g_emit_memo != NULL, "a sheet's `@media` rule was emitted outside a walk's run");
        applies = media_query_matches_memo(g_emit_memo, set);

        media_query_free(set);
        /* CSS Cascade 5 §6.4.3 "Layer Ordering": "Layers that are defined inside of a conditional group rule
           do not contribute to the layer order unless the condition is true or unless the conditional group
           rule can evaluate differently for different elements in the document." A `@media` is global to the document,
           so a false condition is the first arm and the children — layers included — are simply not walked. The second
           arm is the element-sensitive conditional, which `@container` below is and which is why that rule cannot
           reach this shape however much its IDL resembles this one's. */
        if (!applies) return true;
        *descend = cascade_frame_new(ctx, rule_child_rules(ctx, rule), e, false, cur, nest, NULL, 0, cq, scope);
        return true;
    }
    /* CSS Conditional 3 §6's `@supports`, the OTHER conditional group rule, and CSS Conditional 3 §2's sentence covers
       both identically: "when the condition is true, CSS processors must apply the rules inside the group rule as
       though they were at the group rule's location; when the condition is false, CSS processors must not apply any of
       rules inside the group rule." CSS Cascade 5 §6.4.3's layer sentence lands on the first arm here too — a feature
       query is global to the document, so a false condition means the children, layers included, are simply not
       walked. It is not the element-sensitive conditional that sentence's second arm is about. */
    if (r->type == RULE_TYPE_SUPPORTS) {
        if (!rule_supports_matches(ctx, r)) return true;
        *descend = cascade_frame_new(ctx, rule_child_rules(ctx, rule), e, false, cur, nest, NULL, 0, cq, scope);
        return true;
    }
    /* CSS Conditional 5 §5.4 "Container Queries: the @container rule" is the element-sensitive conditional: "for
       each element, the query container to be queried is selected from among the element's ancestor query
       containers", so two elements one selector matches can get opposite answers, and the condition cannot be
       answered here. Its style rules are emitted, each marked with the rule's condition beside its layer, and the
       match result asks that condition of the element the selector matched (core/css/container_query.h).
       Layers declared inside it contribute whatever it answers: CSS Cascade 5 §6.4.3 "Layer Ordering", "unless
       the conditional group rule can evaluate differently for different elements in the document". */
    if (r->type == RULE_TYPE_CONTAINER) {
        const ContainerQuery *q = cascade_container_query(ctx, e, r, cq);

        *descend = cascade_frame_new(ctx, rule_child_rules(ctx, rule), e, false, cur, nest, NULL, 0, q, scope);
        return true;
    }
    /* AN `@namespace` IS EMITTED, and it is the one non-style rule that must be: it declares a prefix the
       SELECTORS below are written against, so a sheet whose `@namespace svg url(...)` were dropped would hand
       lexbor `svg|a { … }` with no `svg` bound — an invalid selector, which the parse then drops, which
       silently un-styles every element the page selected that way. It goes in verbatim (the serialization is
       the canonical form, terminated by its own `;`) and it TAKES A SLOT in the layer list, because that list
       is indexed by the re-parse's rule position and this rule occupies one — its entry is NULL, which is what
       tells the caller the rule at that index matches no element rather than that its layer went missing. */
    if (r->type == RULE_TYPE_NAMESPACE) {
        RBuf one = { NULL, 0, 0 };

        if (!namespace_rule_serialize(ctx, r, &one)) { free(one.s); return false; }
        rbuf_add(&e->out, one.s);
        free(one.s);
        cascade_emit_mark(e, NULL, NULL, NULL, NULL);
        return true;
    }
    /* AN `@import` CONTRIBUTES NO STYLE RULE TO THIS SHEET AND STILL CONTRIBUTES TO THE LAYER ORDER. Its declarations
       belong to the IMPORTED sheet — CSS Cascade 5 §2 treats its contents "as if they were written in place of the
       @import rule" — and this build fetches no imported sheet, which css_rule.h records as the gap that `styleSheet`
       is absent for. But CSS Cascade 5 §6.4.1 "Declaring Cascade Layers" lists it first among the three ways a cascade
       layer is DECLARED ("using an @import rule with the layer keyword or layer() function, assigning the contents of
       the imported file into that layer"), and CSS Cascade 5 §6.4.3 orders layers by where they are first declared —
       so `@import url(a) layer(theme); @layer other { } @layer theme { }` puts `theme` FIRST, and an import whose
       layer went unrecorded would order those two backwards for every rule in them. The sheet being unfetched does not
       change where its layer sits. */
    if (r->type == RULE_TYPE_IMPORT) {
        char *ln = rule_opt_text(ctx, r->layer_name);
        CssLayerNames names = { NULL, 0 };
        bool named;

        /* CSSOM §6.4.4's `layerName` — NULL for an import that declares no layer, the EMPTY STRING for the anonymous
           `layer` keyword (CSS Cascade 5 §6.4.2.1: "an @import rule uses the layer keyword (which does not provide a
           <layer-name>) ... its layer name gains a unique anonymous segment"), and the name otherwise. */
        if (!ln) return true;
        named = css_prelude_layer_names(ln, strlen(ln), &names);
        DCHECK(named,
               "an `@import` rule's stored `layerName` is not a `<layer-name>`. CSS Cascade 5 §2's grammar is "
               "`[ layer | layer(<layer-name>) ]?` and a name outside that production makes the whole at-rule "
               "invalid, so the refusal belongs in the import prelude's own parse — core/css/"
               "css_at_rule_prelude.c takes the `layer()` function's RAW CONTENTS without putting them through "
               "the `<layer-name>` grammar the two `@layer` at-rules share");
        DCHECK(!named || names.n <= 1,
               "an `@import` rule declares more than one cascade layer — CSS Cascade 5 §2's grammar admits "
               "`layer(...)` once "
               "and its contents are a single `<layer-name>`, with no `#` multiplier on it");
        if (named) css_layer_order_declare(e->order, cur, names.n ? names.v[0] : NULL);
        css_layer_names_free(&names);
        free(ln);
        return true;
    }
    /* An `@font-face` declares a font face and no style: it has no selector and declares no layer. The faces
       reach an element through css-fonts-4 §5.2 "Matching font styles", below the cascade, which reads the
       ones this walk collects under the same gates as the rules it emits. */
    if (r->type == RULE_TYPE_FONT_FACE) {
        if (!e->scratch) cascade_emit_font_face(ctx, e, r);
        return true;
    }
    /* AND NEITHER DOES AN `@page`, for a third reason of its own: its declarations style the PAGE BOX, which
       CSS Paged Media §3 makes a box outside the document tree. Its page selector list selects pages and not
       elements — `named:first` matches no element, and there is no element it could — so nothing in it can
       reach the selector matcher. CSS Paged Media §4.3's margin at-rules are inside it and go with it. */
    if (r->type == RULE_TYPE_PAGE) return true;
    /* NOR DOES A `@keyframes`, and for a FOURTH reason: CSS Animations §3 says its rule list "can only contain
       <keyframe-block> rules", and a keyframe block's prelude is a `<keyframe-selector>#` — a position along a
       duration, which selects no element and cannot. Its declarations reach an element only through the ANIMATION that
       names it (CSS Animations 1 §4.1's `animation-name`), which is a step after the cascade rather than a rule in it
       — CSS Cascade 5 §6.1 "Cascade Sorting Order" puts animations in an origin of their own, above every NORMAL
       author declaration and below every IMPORTANT one. */
    if (r->type == RULE_TYPE_KEYFRAMES) {
        if (!e->scratch) cascade_emit_keyframes(ctx, e, r, cur);
        return true;
    }
    /* NOR DOES AN `@property`, and for a FIFTH: CSS Properties and Values API 1 §3 makes it "a custom property
       REGISTRATION directly in a stylesheet", whose body declares CSS Properties and Values API 1 §3.1's,
       CSS Properties and Values API 1 §3.2's and CSS Properties and Values API 1 §3.3's descriptors and no property of
       any element. It has no selector, so it matches nothing and cannot; what it changes is how a custom property's
       value is PARSED at computed-value time (CSS Properties and Values API 1 §2.2 through
       CSS Properties and Values API 1 §2.4), which is a step below the cascade. That step reads the registrations
       this walk collects for the sheet set: under the same gates as the rules it emits, and none under a scratch
       emitter (`@container`, `@starting-style`), whose conditions hold per element and a registration is per
       document. */
    if (r->type == RULE_TYPE_PROPERTY) {
        if (!e->scratch) cascade_emit_registration(ctx, e, r);
        return true;
    }
    /* Nor does an `@font-feature-values`: CSS Fonts 4 §6.9 "Defining font specific alternates: the
       @font-feature-values rule" names feature values for font families, and has no selector. Those values reach
       an element only through §6.8 "Alternates and swashes: the font-variant-alternates property", at font
       feature resolution, below the cascade. */
    if (r->type == RULE_TYPE_FONT_FEATURE_VALUES) return true;
    /* An `@view-transition` has no selector and styles no element: CSS View Transitions 2 §8.3.1 makes it the
       document's opt-in to cross-document view transitions.
       Named residual: not covered is CSS View Transitions 2 §12.3 "Resolving the @view-transition rule" (the
       last such rule in the document) and CSS View Transitions 2 §12.5.1.3 "Update the opt-in flag to reflect
       the current state". The next diff
       builds them with the ViewTransition interface whose cross-document setup reads them. Their absence shows
       as a same-origin navigation from a document whose last rule says `navigation: auto` revealing the new
       document with a null `PageRevealEvent.viewTransition`. */
    if (r->type == RULE_TYPE_VIEW_TRANSITION) return true;
    /* An `@position-try` has no selector: CSS Anchor Positioning 1 §6.4 makes it a position option that
       `position-try-fallbacks` names, whose declarations apply in the Position Fallback Origin.
       Named residual: not covered is §6.5 "Applying Position Fallback" and the Position Fallback Origin, so no
       rule collected here reaches an element. The next diff builds `position-try-fallbacks` with §6.5's
       algorithm over the rules this walk collects. Its absence shows as an absolutely positioned box naming an
       `@position-try` option that keeps its first placement when it overflows its containing block. */
    if (r->type == RULE_TYPE_POSITION_TRY) return true;
    /* An `@counter-style` has no selector: css-counter-styles-3 §3 makes it a counter style available to the
       document, which reaches an element through counter() below the cascade (core/css/counter_style.c),
       reading the rules collected here under the same gates as the rules emitted, with their layers. */
    if (r->type == RULE_TYPE_COUNTER_STYLE) {
        if (!e->scratch) cascade_emit_counter_style(ctx, e, r, cur);
        return true;
    }
    /* A CSS Cascade 5 §6.4.4.2 `@layer` STATEMENT CONTRIBUTES ONLY TO THE ORDER, which is the whole of what the
       at-rule is for: CSS Cascade 5 §6.4.1 "Declaring Cascade Layers" lists it as "declaring a named layer
       without assigning any rules", so there is nothing inside it for a selector to match and nothing to emit.
       What it decides is where those layers sit — CSS Cascade 5 §6.4.4.2's own note says so ("since layer
       ordering is defined by first occurrence of the layer name (see §6.4.3 Layer Ordering), this rule allows
       a page to declare the order of its layers up front, so that their order is apparent without having to
       read the entire style sheet") — and its names are declared LEFT TO RIGHT because CSS Cascade 5 §6.4.4.2
       says they are: "multiple comma-separated layer names can be provided in this syntax, declaring each of
       the layers in the order specified". The emphasis in this comment is this file's; neither quotation
       carries any, and the parenthetical cross-reference inside the note is the standard's own. */
    if (r->type == RULE_TYPE_LAYER_STATEMENT) {
        char **names;
        unsigned n, i;

        if (!rule_layer_names(ctx, r, &names, &n)) return false;
        DCHECK(n >= 1, "a CSS Cascade 5 §8.2 layer statement rule declares NO `<layer-name>` — "
                       "CSS Cascade 5 §6.4.4.2's `#` "
                       "multiplier has no zero-length arm, and its creator refuses a prelude with no name in it");
        for (i = 0; i < n; i++) css_layer_order_declare(e->order, cur, names[i]);
        serialized_free(names, n);
        return true;
    }
    /* A CSS Cascade 5 §6.4.4.1 `@layer` BLOCK DECLARES A LAYER AND THEN CONTRIBUTES ITS CHILDREN INTO IT.
       CSS Cascade 5 §6.4.4.1 makes the second half exactly the `@media` arm above — "such @layer block rules
       have the same restrictions and processing as a conditional group rule [CSS-CONDITIONAL-3] with a true
       condition" — so the only thing this arm adds to that one is the layer the children are walked under.
       A rule that declares NO name is CSS Cascade 5 §6.4.2.1's anonymous layer and gets a node of its own
       every time, which is why the name is handed on as
       NULL rather than as an empty string: "each occurrence of an anonymous layer declaration represents a
       unique cascade layer". */
    if (r->type == RULE_TYPE_LAYER_BLOCK) {
        CssLayerNode *node;
        char **names;
        unsigned n;

        if (!rule_layer_names(ctx, r, &names, &n)) return false;
        DCHECK(n <= 1, "a CSS Cascade 5 §8.1 layer block rule declares more than one `<layer-name>` — "
                       "CSS Cascade 5 §6.4.4.1's "
                       "grammar is `<layer-name>?`, and its creator refuses a prelude carrying a list");
        node = css_layer_order_declare(e->order, cur, n ? names[0] : NULL);
        serialized_free(names, n);
        *descend = cascade_frame_new(ctx, rule_child_rules(ctx, rule), e, false, node, nest, NULL, 0, cq, scope);
        return true;
    }
    /* A CSS Transitions 2 §3.3 `@starting-style` CONTRIBUTES NO STYLE RULE TO THE STYLE THIS WALK BUILDS, which
       is the AFTER-CHANGE STYLE. CSS Transitions 2 §3.3 says so outright — "Style rules in @starting-style do not
       apply to after-change style" — and states the reason a sentence earlier: "The style rules inside it are used
       to establish styles to transition from, if the previous style change event did not establish a
       before-change style for the element whose styles are being computed". Emitting them into the text the
       selector matcher re-parses would make every declaration inside a `@starting-style` win over the very rule it
       exists to transition FROM, which is the opposite of what the at-rule is for.
       AND YET THE CHILDREN ARE WALKED, because this walk has a SECOND effect and CSS Transitions 2 §3.3 requires
       that one to happen inside the rule exactly as it happens outside: "Global, name-defining at-rules such as
       @keyframes, @font-face, and @layer are allowed inside @starting-style, and when present behave as if they
       were outside of @starting-style". Of those three, `@keyframes` and `@font-face` reach this walk's arms and
       contribute nothing wherever they are written, so "as if they were outside" is, HERE, exactly that a `@layer`
       inside one still declares its CSS Cascade 5 §6.4.3 layer — and a `return true` would have silently dropped
       that declaration, which is the whole reason this arm is a walk and not one.
       THE WALK RUNS INTO A SCRATCH EMITTER THAT SHARES ONLY `order`. Its text and its per-rule layer marks are
       thrown away, so the layers land and the style rules do not, and no other arm of this walk has to know it is
       running inside a `@starting-style`. Discarding both halves rather than suppressing the style arm is what
       keeps them in step: `cascade_emit_mark` writes one entry per rule written into `out`, and a suppression that
       stopped one without the other would shift every later rule into a neighbour's layer — which is the same
       per-index correspondence `cascade_emit_one`'s own nesting comment turns on.
       Named residual. Not covered: CSS Transitions 2 §3.3's starting style ("the after-change style with
       @starting-style rules applied in addition"), so no transition starts from one. Next diff: a cascade record
       mode beside core/css/css_cascade_pass.h's after-change one that emits these rules, asked by Level 1 §3 for an
       element with no before-change style. Its absence shows as an element inserted under a `@starting-style` rule
       starting no CSSTransition where Chrome starts one. */
    if (r->type == RULE_TYPE_STARTING_STYLE) {
        *descend = cascade_frame_new(ctx, rule_child_rules(ctx, rule), e, true, cur, nest, NULL, 0, cq, scope);
        return true;
    }
    /* CSS Cascade 6 §3.5 "Scoping Styles: the @scope rule": its style rules are emitted as scoped style rules,
       each marked with the scope its selector is matched under, and its children's `&` is `:where(:scope)`
       (§3.5.1 "Effects of @scope"). Name-defining rules inside it are walked as anywhere else (§3.5.5). */
    /* CSS Nesting 1 §5: a nested declarations rule "matches the exact same elements and pseudo-elements as its
       parent style rule, with the same specificity behavior", so it is emitted under the selector `&` names
       here, which in an `@scope` body is `:where(:scope)` (CSS Cascade 6 §3.5.6). */
    if (r->type == RULE_TYPE_NESTED_DECLARATIONS) {
        size_t bl = 0;
        char *block = rule_text_copy(ctx, r->block_text, &bl);

        DCHECK(nest != NULL, "a nested declarations rule was emitted outside every style rule and `@scope`");
        if (!nest) { free(block); return true; }
        rbuf_add_n(&e->out, nest->sel, nest->len);
        rbuf_add(&e->out, "{");
        if (block) rbuf_add_n(&e->out, block, bl);
        rbuf_add(&e->out, "}");
        stored = cascade_stored_decls(ctx, e, r, block, bl);
        free(block);
        cascade_emit_mark(e, cur, cq, scope, stored);
        return true;
    }
    if (r->type == RULE_TYPE_SCOPE) {
        const CssScope *inner = cascade_scope(ctx, e, r, nest, scope);
        char *own = reclaim_strdup(":where(:scope)");

        CHECK(own != NULL, "cssom: OOM walking an `@scope` rule for the author cascade");
        if (!inner) { free(own); return true; }
        *descend = cascade_frame_new(ctx, rule_child_rules(ctx, rule), e, false, cur, nest, own, strlen(own), cq,
                                     inner);
        (*descend)->own.scoped = true;
        return true;
    }
    DCHECK(r->type == RULE_TYPE_STYLE, "the author cascade met a rule type it has no arm for");
    sel = rule_text_copy(ctx, r->selector_text, &sl);
    /* A rule with NO selector text cannot be serialized into a sheet at all, and there is no partial answer
       worth giving: an empty prelude would make lexbor drop the rule and every index after it would name a
       neighbour's declarations, and a `*` stand-in would make the rule match EVERY element. CSSOM §6.4.3's selector
       list is non-empty for every rule this build can make — both creators keep only what lexbor accepted — so
       this is the pending-exception path, and the whole sheet is abandoned. */
    DCHECK(RULE_TEXT_FIELD_WAS_STRING(ctx, sel),
           "a CSSOM §6.4.3 style rule's serialized selector list is not a string, and nothing is pending — so this is "
           "the RECORD and not a conversion that threw. Both things that write one — the parse and "
           "`selectorText =`, in css_rule.c — go through cssom_parse_rules and store only what lexbor "
           "accepted");
    if (!sel) return false;
    /* CSS NESTING IS RESOLVED, NEVER FLATTENED. A nested rule's stored selector is CSS Nesting §6 "CSSOM"'s
       absolutized `<relative-selector-list>`, so it always names its parent with a nesting selector; CSS Nesting 1 §4
       "Nesting Selector: the & selector" desugars that "by replacing it with the parent style rule's selector, wrapped
       in an :is() selector". Concatenating the parent's text instead would match the same elements and CASCADE
       DIFFERENTLY — CSS Nesting 1 §4's own worked example is exactly that — because Selectors 4 §15 "Calculating a
       selector's specificity" gives `:is()` the specificity of its most specific argument rather than of the one that
       matched. THE RESOLVED TEXT IS PARSED BEFORE IT IS EMITTED, and what goes into the sheet is what that parse
       serialized. Two things ride on it. CSS Nesting 1 §3.1 "Syntax": "An invalid nested style rule is ignored, along
       with its contents, but does not invalidate its parent rule" — a rule whose resolved selector is not a selector
       list contributes nothing and takes its children with it, which is the `return true` below. And the emission's
       per-index round trip: core/css/css_style_declaration.c reads each emitted rule's cascade layer BY POSITION in
       the re-parse, so a rule that came back as a different kind of rule would shift every rule after it into a
       neighbour's layer. Emitting the parse's own serialization makes that impossible rather than merely unlikely. */
    if (nest) {
        /* A scoped style rule stores CSS Cascade 6 §3.5.3's relative form, absolutized here against `:scope`. */
        char *abs = nest->scoped ? css_nesting_absolutize_scoped(sel, sl) : NULL;
        char *desugared = cascade_resolve(abs ? abs : sel, nest);
        char *canonical = selector_list_reserialize(desugared, strlen(desugared));

        free(abs);
        free(desugared);
        free(sel);
        if (!canonical) return true;
        sel = canonical;
        sl = strlen(canonical);
    }
    block = rule_text_copy(ctx, r->block_text, &bl);
    rbuf_add_n(&e->out, sel, sl);
    rbuf_add(&e->out, "{");
    if (block) rbuf_add_n(&e->out, block, bl);
    rbuf_add(&e->out, "}");
    stored = cascade_stored_decls(ctx, e, r, block, bl);
    free(block);
    cascade_emit_mark(e, cur, cq, scope, stored);
    /* AND THEN ITS OWN NESTED RULES, AFTER IT, which CSS Nesting 1 §3.4 "Mixing Nesting Rules and Declarations"
       requires rather than merely permits: "For the purpose of determining the Order Of Appearance, nested style rules
       and nested group rules are considered to come after their parent rule." So the parent's declarations go in first
       and the children follow in document order, and CSS Cascade 5 §6.1's Order of Appearance — which the emission's
       own position IS — comes out right for `article { color: blue; & { color: red } }`. They resolve against THIS
       rule's emitted selector, at the rule tree's own depth: CSS Nesting places no limit on it and neither does
       this walk, whose frames are on the heap. */
    if (array_len(ctx, r->child_rules) == 0) { free(sel); return true; }
    *descend = cascade_frame_new(ctx, rule_child_rules(ctx, rule), e, false, cur, nest, sel, sl, cq, scope);
    return true;
}

/* The walk over `list` and every rule list under them, in document order: its emitter and its frame stack, both
   on the heap, so a walk that rests keeps its place in them. `ok` false is a rule that failed, which abandons
   the whole sheet, as the style arm's missing-selector case says. */
struct CssRuleCascadeWalk {
    CascadeEmit   e;
    CascadeFrame *top;
    bool          ok;
};

CssRuleCascadeWalk *css_rule_cascade_walk_open(JSContext *ctx, JSValueConst list, CssLayerOrder *order)
{
    CssRuleCascadeWalk *w = lexbor_calloc(1, sizeof *w);

    CHECK(w != NULL, "cssom: OOM opening a sheet's walk for the author cascade");
    DCHECK(order != NULL,
           "a sheet was flattened for the author cascade with no CSS Cascade 5 §6.4.3 LAYER ORDER to declare "
           "its layers into. Every `@layer` rule the walk meets declares one, and the order is what "
           "CSS Cascade 5 §6.1's Layers criterion sorts by — a walk with nowhere to put them would answer every "
           "layer's rules as if they were unlayered, which inverts the cascade for the whole sheet");
    w->e.order = order;
    w->ok = true;
    w->top = cascade_frame_new(ctx, JS_DupValue(ctx, list), &w->e, false, css_layer_order_root(order), NULL,
                               NULL, 0, NULL, NULL);
    return w;
}

CssRuleCascadeStep css_rule_cascade_walk_run(JSContext *ctx, CssRuleCascadeWalk *w, bool rests,
                                             MediaQueryMemo *memo, uint32_t *emits, CssRuleCascadeSheet *out)
{
    CascadeFrame *f;

    DCHECK(w != NULL && out != NULL && memo != NULL,
           "the author cascade's walk was run through nothing, with no memo or with nowhere to report");
    DCHECK(g_emit_memo == NULL, "a sheet's walk was run inside another walk's run");
    g_emit_memo = memo;
    while (w->top != NULL) {
        if (w->ok && w->top->i < w->top->n) {
            JSValue rule;
            CascadeFrame *descend = NULL;

            if (rests && !layout_job_emit_take()) {
                g_emit_memo = NULL;
                return CSS_RULE_CASCADE_PARKED;
            }
            ++*emits;
            rule = JS_GetPropertyUint32(ctx, w->top->kids, w->top->i++);
            w->ok = cascade_emit_one(ctx, rule, w->top->e, w->top->cur, w->top->nest, w->top->cq, w->top->scope,
                                     &descend);
            JS_FreeValue(ctx, rule);
            DCHECK(w->ok || descend == NULL, "a rule both failed and asked the author cascade to walk its children");
            if (descend != NULL) {
                descend->up = w->top;
                w->top = descend;
            }
            continue;
        }
        f = w->top;
        w->top = f->up;
        cascade_frame_free(ctx, f);
    }
    g_emit_memo = NULL;
    if (!w->ok) return CSS_RULE_CASCADE_FAILED;
    out->text = w->e.out.s;
    out->layer = w->e.layer;
    out->cq = w->e.cq;
    out->cq_owned = w->e.cq_owned;
    out->ncq_owned = w->e.ncq_owned;
    out->scope = w->e.scope;
    out->decls = w->e.decls;
    out->scope_owned = w->e.scope_owned;
    out->nscope_owned = w->e.nscope_owned;
    out->n = w->e.n;
    out->regs = w->e.regs;
    out->nregs = w->e.nregs;
    out->keyframes = w->e.keyframes;
    out->nkeyframes = w->e.nkeyframes;
    out->font_faces = w->e.font_faces;
    out->nfont_faces = w->e.nfont_faces;
    w->e.font_faces = NULL;
    w->e.nfont_faces = w->e.font_faces_cap = 0;
    out->counter_styles = w->e.counter_styles;
    out->ncounter_styles = w->e.ncounter_styles;
    w->e.counter_styles = NULL;
    w->e.ncounter_styles = w->e.counter_styles_cap = 0;
    w->e.out.s = NULL;
    w->e.layer = NULL;
    w->e.cq = NULL;
    w->e.cq_owned = NULL;
    w->e.ncq_owned = w->e.cq_owned_cap = 0;
    w->e.scope = NULL;
    w->e.decls = NULL;
    w->e.scope_owned = NULL;
    w->e.nscope_owned = w->e.scope_owned_cap = 0;
    w->e.n = 0;
    w->e.regs = NULL;
    w->e.nregs = w->e.regs_cap = 0;
    w->e.keyframes = NULL;
    w->e.nkeyframes = w->e.keyframes_cap = 0;
    DCHECK(out->n == 0 || out->text != NULL,
           "the author cascade emitted rules and no text to hold them — the two are written by one call per "
           "rule and cannot disagree about whether a rule went in");
    return CSS_RULE_CASCADE_CLOSED;
}

void css_rule_cascade_walk_free(JSContext *ctx, CssRuleCascadeWalk *w)
{
    CascadeFrame *f;

    DCHECK(w != NULL, "the author cascade's walk was freed through nothing");
    while (w->top != NULL) {
        f = w->top;
        w->top = f->up;
        cascade_frame_free(ctx, f);
    }
    free(w->e.out.s);
    free(w->e.layer);
    cascade_emit_decls_free(w->e.decls, w->e.n);
    cascade_emit_queries_free(&w->e);
    cascade_emit_registrations_free(&w->e);
    free(w);
}

void css_rule_cascade_sheet_free(CssRuleCascadeSheet *s)
{
    uint32_t i;

    DCHECK(s != NULL, "the author cascade's view of a sheet was freed through nothing");
    free(s->text);
    free((void *)s->layer);
    cascade_emit_decls_free(s->decls, s->n);
    s->decls = NULL;
    free((void *)s->cq);
    for (i = 0; i < s->ncq_owned; i++) container_query_free(s->cq_owned[i]);
    free(s->cq_owned);
    s->cq = NULL;
    s->cq_owned = NULL;
    s->ncq_owned = 0;
    free((void *)s->scope);
    for (i = 0; i < s->nscope_owned; i++) css_scope_free(s->scope_owned[i]);
    free(s->scope_owned);
    s->scope = NULL;
    s->scope_owned = NULL;
    s->nscope_owned = 0;
    for (i = 0; i < s->nregs; i++) css_property_registration_entry_free(&s->regs[i]);
    free(s->regs);
    for (i = 0; i < s->nkeyframes; i++) css_rule_keyframes_free(&s->keyframes[i]);
    free(s->keyframes);
    s->keyframes = NULL;
    s->nkeyframes = 0;
    for (i = 0; i < s->nfont_faces; i++) css_rule_font_face_free(&s->font_faces[i]);
    free(s->font_faces);
    s->font_faces = NULL;
    s->nfont_faces = 0;
    for (i = 0; i < s->ncounter_styles; i++) css_rule_counter_style_free(&s->counter_styles[i]);
    free(s->counter_styles);
    s->counter_styles = NULL;
    s->ncounter_styles = 0;
    s->text = NULL;
    s->layer = NULL;
    s->n = 0;
    s->regs = NULL;
    s->nregs = 0;
}

/* ---- CSS Properties and Values API 1 §2.1's `@property` half ------------------------------------------------ */

/* An owned C copy of a string field of a rule record. */
static char *rule_field_cstr(JSContext *ctx, JSValueConst v)
{
    const char *c = JS_ToCString(ctx, v);
    char *out;

    CHECK(c != NULL, "cssom: OOM reading an `@property` rule's descriptor");
    out = reclaim_strdup(c);
    JS_FreeCString(ctx, c);
    CHECK(out != NULL, "cssom: OOM copying an `@property` rule's descriptor");
    return out;
}

/* `r`'s registrations, one per name in its prelude (§3), appended to `e`'s in document order. */
static void cascade_emit_registration(JSContext *ctx, CascadeEmit *e, const CssRuleData *r)
{
    uint32_t i, n = array_len(ctx, r->property_names);

    DCHECK(JS_IsString(r->property_syntax) && JS_IsBool(r->property_inherits),
           "an `@property` record lacks the syntax or inherits field its constructor always writes");
    for (i = 0; i < n; i++) {
        JSValue v = JS_GetPropertyUint32(ctx, r->property_names, i);
        CssPropertyRegistrationEntry *x;

        if (e->nregs == e->regs_cap) {
            uint32_t cap = e->regs_cap ? e->regs_cap * 2 : 8;
            CssPropertyRegistrationEntry *grown = lexbor_realloc(e->regs, (size_t)cap * sizeof *grown);

            CHECK(grown != NULL, "cssom: OOM recording a sheet's `@property` registrations");
            e->regs = grown;
            e->regs_cap = cap;
        }
        x = &e->regs[e->nregs++];
        x->name = rule_field_cstr(ctx, v);
        x->reg.syntax = rule_field_cstr(ctx, r->property_syntax);
        x->reg.inherits = JS_ToBool(ctx, r->property_inherits);
        x->reg.initial_value = JS_IsNull(r->property_initial_value)
                                   ? NULL : rule_field_cstr(ctx, r->property_initial_value);
        JS_FreeValue(ctx, v);
    }
}

static void cascade_emit_registrations_free(CascadeEmit *e)
{
    uint32_t i;

    for (i = 0; i < e->nregs; i++) css_property_registration_entry_free(&e->regs[i]);
    free(e->regs);
    e->regs = NULL;
    e->nregs = e->regs_cap = 0;
    for (i = 0; i < e->nkeyframes; i++) css_rule_keyframes_free(&e->keyframes[i]);
    free(e->keyframes);
    e->keyframes = NULL;
    e->nkeyframes = e->keyframes_cap = 0;
    for (i = 0; i < e->nfont_faces; i++) css_rule_font_face_free(&e->font_faces[i]);
    free(e->font_faces);
    e->font_faces = NULL;
    e->nfont_faces = e->font_faces_cap = 0;
    for (i = 0; i < e->ncounter_styles; i++) css_rule_counter_style_free(&e->counter_styles[i]);
    free(e->counter_styles);
    e->counter_styles = NULL;
    e->ncounter_styles = e->counter_styles_cap = 0;
}

void css_rule_counter_style_free(CssRuleCounterStyle *c)
{
    free(c->name);
    free(c->block);
    c->name = c->block = NULL;
    c->layer = NULL;
}

/* `r`'s name and descriptors with the layer `layer` it sits in, appended to `e`'s in document order. Whether it
   defines a counter style (§3.1's symbol minimums) is the reader's question, since an earlier rule of the name
   stays in force when a later one defines none. */
static void cascade_emit_counter_style(JSContext *ctx, CascadeEmit *e, const CssRuleData *r,
                                       const CssLayerNode *layer)
{
    CssRuleCounterStyle *c;

    DCHECK(JS_IsString(r->counter_style_name) && JS_IsString(r->block_text),
           "an `@counter-style` record lacks the name or block its constructor always writes");
    if (e->ncounter_styles == e->counter_styles_cap) {
        uint32_t cap = e->counter_styles_cap ? e->counter_styles_cap * 2 : 8;
        CssRuleCounterStyle *grown = lexbor_realloc(e->counter_styles, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "cssom: OOM recording a sheet's `@counter-style` rules");
        e->counter_styles = grown;
        e->counter_styles_cap = cap;
    }
    c = &e->counter_styles[e->ncounter_styles++];
    c->name = rule_field_cstr(ctx, r->counter_style_name);
    c->block = rule_field_cstr(ctx, r->block_text);
    c->layer = layer;
}

void css_rule_font_face_free(CssRuleFontFace *f)
{
    free(f->family);
    if (f->src != NULL) css_font_src_unref(f->src);
    free(f->unicode_range);
    free(f->weight);
    free(f->style);
    free(f->width);
    free(f->location);
    f->src = NULL;
    f->family = f->unicode_range = f->weight = f->style = f->width = f->location = NULL;
}

/* `r`'s face, appended to `e`'s in document order, or nothing for a rule css-fonts-4 §4.1 excludes from font
   matching: "@font-face rules require a font-family and src descriptor". */
static void cascade_emit_font_face(JSContext *ctx, CascadeEmit *e, const CssRuleData *r)
{
    enum { FAMILY, SRC, UNICODE_RANGE, WEIGHT, STYLE, WIDTH, STRETCH, DESCRIPTORS };
    static const char *const DESCRIPTOR[DESCRIPTORS] = {
        [FAMILY] = "font-family", [SRC] = "src", [UNICODE_RANGE] = "unicode-range", [WEIGHT] = "font-weight",
        [STYLE] = "font-style", [WIDTH] = "font-width", [STRETCH] = "font-stretch",
    };
    CssFontFamilyList names = { 0 };
    CssRuleFontFace f = { NULL, NULL, NULL, NULL, NULL, NULL, NULL };
    char *block, *v[DESCRIPTORS];
    bool parsed;
    int i;

    DCHECK(JS_IsString(r->block_text), "an `@font-face` record lacks the block text its constructor always writes");
    /* One parse for the whole block: a `src` may carry its font as a `data:` URL. */
    block = rule_field_cstr(ctx, r->block_text);
    cssom_declared_descriptor_values(block, strlen(block), CSSOM_BLOCK_FONT_FACE, DESCRIPTOR, DESCRIPTORS, v);
    free(block);
    /* The stored descriptor is css-fonts-4 §4.2's one `<font-family-name>`, read through the property's list
       grammar as a list of one. That grammar reads an unquoted generic keyword as a generic family, which no
       `<font-family-name>` of an element's list matches, so such a rule defines no family a walk can reach. */
    parsed = v[FAMILY] != NULL && v[SRC] != NULL && css_font_family_list(v[FAMILY], &names);
    DCHECKF(v[FAMILY] == NULL || v[SRC] == NULL || (parsed && names.n == 1),
            "an `@font-face` rule's stored `font-family` descriptor `%s` is not one item of the property's "
            "list grammar, though the descriptor's grammar admitted it when the block was stored", v[FAMILY]);
    if (!parsed || names.n != 1 || names.v[0].name == NULL) {
        css_font_family_list_free(&names);
        for (i = 0; i < DESCRIPTORS; i++) free(v[i]);
        return;
    }
    free(v[FAMILY]);
    f.src = css_font_src_new(v[SRC]);
    f.family = names.v[0].name;
    names.v[0].name = NULL;
    css_font_family_list_free(&names);
    f.unicode_range = v[UNICODE_RANGE];
    f.weight = v[WEIGHT];
    f.style = v[STYLE];
    /* css-fonts-4 §4.4.1: `font-stretch` is the legacy name alias of the `font-width` descriptor. */
    f.width = v[WIDTH] != NULL ? v[WIDTH] : v[STRETCH];
    if (v[WIDTH] != NULL) free(v[STRETCH]);
    if (JS_IsObject(r->parent_style_sheet)) {
        JSValue loc = css_style_sheet_location(ctx, r->parent_style_sheet);

        if (JS_IsString(loc)) f.location = rule_field_cstr(ctx, loc);
        JS_FreeValue(ctx, loc);
    }
    if (e->nfont_faces == e->font_faces_cap) {
        uint32_t cap = e->font_faces_cap ? e->font_faces_cap * 2 : 8;
        CssRuleFontFace *grown = lexbor_realloc(e->font_faces, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "cssom: OOM recording a sheet's `@font-face` rules");
        e->font_faces = grown;
        e->font_faces_cap = cap;
    }
    e->font_faces[e->nfont_faces++] = f;
}

void css_rule_keyframes_free(CssRuleKeyframes *k)
{
    for (uint32_t i = 0; i < k->n; i++) {
        free(k->v[i].selectors);
        free(k->v[i].block);
    }
    lexbor_free(k->v);
    free(k->name);
    *k = (CssRuleKeyframes){ 0 };
}

/* `r`'s name (CSS Animations 1 §6.3.2's `name`) and keyframes with the layer `layer` it sits in, appended to `e`'s in
   document order. */
static void cascade_emit_keyframes(JSContext *ctx, CascadeEmit *e, const CssRuleData *r, const CssLayerNode *layer)
{
    CssRuleKeyframes *k;

    DCHECK(JS_IsString(r->keyframes_name), "a `@keyframes` record lacks the name its constructor always writes");
    if (e->nkeyframes == e->keyframes_cap) {
        uint32_t cap = e->keyframes_cap ? e->keyframes_cap * 2 : 8;
        CssRuleKeyframes *grown = lexbor_realloc(e->keyframes, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "cssom: OOM recording a sheet's `@keyframes` rules");
        e->keyframes = grown;
        e->keyframes_cap = cap;
    }
    k = &e->keyframes[e->nkeyframes++];
    *k = (CssRuleKeyframes){ .name = rule_field_cstr(ctx, r->keyframes_name), .n = array_len(ctx, r->child_rules),
                             .layer = layer };
    k->v = lexbor_calloc((size_t)k->n + 1, sizeof *k->v);
    CHECK(k->v != NULL, "cssom: OOM recording a `@keyframes` rule's blocks");
    for (uint32_t i = 0; i < k->n; i++) {
        JSValue kid = JS_GetPropertyUint32(ctx, r->child_rules, i);
        const CssRuleData *kr = rule_of(kid);

        DCHECK(kr != NULL && kr->type == RULE_TYPE_KEYFRAME && JS_IsString(kr->selector_text) &&
                   JS_IsString(kr->block_text),
               "a `@keyframes` rule's child list holds something that is not a CSSKeyframeRule with both of its texts");
        k->v[i].selectors = rule_field_cstr(ctx, kr->selector_text);
        k->v[i].block = rule_field_cstr(ctx, kr->block_text);
        JS_FreeValue(ctx, kid);
    }
}

/* ---- the interfaces -------------------------------------------------------------------------------------- */

/* CSSOM §6.4.2's historical constants, which the IDL declares on the interface AND its prototype. */
static const struct { const char *name; uint32_t v; } CR_CONSTS[] = {
    { "STYLE_RULE", 1 }, { "CHARSET_RULE", 2 }, { "IMPORT_RULE", 3 }, { "MEDIA_RULE", 4 },
    { "FONT_FACE_RULE", 5 }, { "PAGE_RULE", 6 },
    /* CSS Animations §6.1.1's `partial interface CSSRule` — two more additions to a list CSSOM calls frozen,
       and CSSOM §6.4.2's own `type` table lists both numbers, so the two standards agree about them outright. */
    { "KEYFRAMES_RULE", 7 }, { "KEYFRAME_RULE", 8 },
    { "MARGIN_RULE", 9 }, { "NAMESPACE_RULE", 10 },
    /* CSS Counter Styles 3 §9.1 "Extensions to the CSSRule interface" — its `partial interface CSSRule`. */
    { "COUNTER_STYLE_RULE", 11 },
    /* CSS Conditional 3 §7.1's `partial interface CSSRule` — another addition to that same list, and it is here
       because that standard puts it there rather than because a number was needed. */
    { "SUPPORTS_RULE", 12 },
    /* CSS Fonts 4 §12.2 "The CSSFontFeatureValuesRule interface" — its `partial interface CSSRule`. 13 is
       skipped by the platform and not by this table: it was CSS Device Adaptation's VIEWPORT_RULE, whose
       specification was abandoned, so no standard declares that number and inventing it would be a member no
       browser has. */
    { "FONT_FEATURE_VALUES_RULE", 14 },
};

static void rule_install_constants(JSContext *ctx, JSValueConst target)
{
    unsigned i;

    for (i = 0; i < sizeof(CR_CONSTS) / sizeof(CR_CONSTS[0]); i++)
        JS_DefinePropertyValueStr(ctx, target, CR_CONSTS[i].name,
                                  JS_NewUint32(ctx, CR_CONSTS[i].v), JS_PROP_ENUMERABLE);
}

/* ONE SPELLING FOR BOTH HALVES OF EACH §6.4 PROTOTYPE SLOT. core/realm.h names a slot for a heap dump and
   core/agent_state.h names it for the assert a forgotten release fires, and eighteen sentences typed twice
   on adjacent lines is a list kept in step by whoever remembers — which is the clerical error that registry
   exists to stop being asked of a person. It is a MACRO and not a helper so that the __FILE__ and
   __LINE__ agent_state_realm_slot stamps are each DECLARATION's rather than one forwarding line's for
   all eighteen, which is core/agent_state.h's own reason for its `_at` entries. */
#define RULE_PROTO_SLOT(ctx_, k_, what_)                                       \
    do {                                                                       \
        g_proto_slot[(k_)] = realm_value_declare((ctx_), (what_));             \
        agent_state_realm_slot("element", &g_proto_slot[(k_)], (what_));       \
    } while (0)

void css_rule_init(JSContext *ctx)
{
    /* THE EXOTIC IS CSS Animations §6.3.3's INDEXED PROPERTY GETTER, and it is on the class every rule shares
       because a CSSKeyframesRule is a rule. It answers nothing for every other type — see rule_indexed_decl —
       so what a CSSStyleRule gains is one NULL-decl call per own-property miss and no behaviour at all. */
    JSClassDef d = { "CSSRule", .exotic = &g_rule_exotic, .record = &RULE_REC };

    if (g_rule_class) return;   /* one AGENT, one class and one set of pool entries */
    idl_dict_declare(ctx, &CONTAINER_CONDITION);   /* the dictionary CSSContainerRule.conditions returns, converted by idl_dict_to_js */
    JS_NewClassID(JS_GetRuntime(ctx), &g_rule_class);
    JS_NewClass(JS_GetRuntime(ctx), g_rule_class, &d);
    cow_record_cross_declare(&RULE_REC);
    agent_state_class("element", &g_rule_class,
                      "CSSOM §6.4.2 \"The CSSRule Interface\"'s class, and this component's latch");
    RULE_PROTO_SLOT(ctx, PROTO_RULE, "CSSOM §6.4.2 CSSRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_GROUPING, "CSSOM §6.4.5 CSSGroupingRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_STYLE, "CSSOM §6.4.3 CSSStyleRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_CONDITION, "CSS Conditional 3 §7.2 CSSConditionRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_MEDIA, "CSS Conditional 3 §7.3 CSSMediaRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_SUPPORTS, "CSS Conditional 3 §7.4 CSSSupportsRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_CONTAINER, "CSS Conditional 5 §9.1 CSSContainerRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_IMPORT, "CSSOM §6.4.4 CSSImportRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_NAMESPACE, "CSSOM §6.4.9 CSSNamespaceRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_FONT_FACE, "CSS Fonts 5 §9.1 CSSFontFaceRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_PAGE, "CSSOM §6.4.7 CSSPageRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_MARGIN, "CSSOM §6.4.8 CSSMarginRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_KEYFRAMES, "CSS Animations §6.3 CSSKeyframesRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_KEYFRAME, "CSS Animations §6.2 CSSKeyframeRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_LAYER_BLOCK, "CSS Cascade 5 §8.1 CSSLayerBlockRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_LAYER_STATEMENT, "CSS Cascade 5 §8.2 CSSLayerStatementRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_PROPERTY, "CSS Properties and Values API 1 §6.1 CSSPropertyRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_STARTING_STYLE, "CSS Transitions 2 §3.3.1 CSSStartingStyleRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_FONT_FEATURE_VALUES,
                    "CSS Fonts 4 §12.2 CSSFontFeatureValuesRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_VIEW_TRANSITION, "CSS View Transitions 2 §8.3.3 CSSViewTransitionRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_SCOPE, "CSS Cascade 6 §4.1 CSSScopeRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_NESTED_DECLARATIONS, "CSS Nesting 1 §6.1 CSSNestedDeclarations.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_COUNTER_STYLE, "CSS Counter Styles 3 §9.2 CSSCounterStyleRule.prototype");
    RULE_PROTO_SLOT(ctx, PROTO_POSITION_TRY, "CSS Anchor Positioning 1 §8.1 CSSPositionTryRule.prototype");
    g_id_set_selector = idl_setter_id(ctx, IDL_DOMSTRING, false, js_rule_set_selector, 0);
    g_id_set_page_selector = idl_setter_id(ctx, IDL_DOMSTRING, false, js_rule_set_page_selector, 0);
    g_id_set_key_text = idl_setter_id(ctx, IDL_DOMSTRING, false, js_rule_set_key_text, 0);
    g_id_set_keyframes_name = idl_setter_id(ctx, IDL_DOMSTRING, false, js_rule_set_keyframes_name, 0);
    g_id_set_css_text = idl_setter_id(ctx, IDL_DOMSTRING, false, js_rule_set_css_text, 0);
    g_id_set_font_family = idl_setter_id(ctx, IDL_DOMSTRING, false, js_rule_set_font_family, 0);
    g_id_set_counter_style_name = idl_setter_id(ctx, IDL_DOMSTRING, false, js_rule_set_counter_style_name, 0);
    {
        int d;

        for (d = 0; d < CSS_CS_DESCRIPTOR_N; d++)
            g_id_set_counter_style[d] = idl_setter_id(ctx, IDL_DOMSTRING, false, js_rule_set_counter_style, d);
    }
    {
        /* CSSOM §6.4.5: `unsigned long insertRule(CSSOMString rule, optional unsigned long index = 0)` and
           `undefined deleteRule(unsigned long index)` — the same two shapes CSSOM §6.1.2 declares, because they are
           the same two algorithms. */
        static const IdlArgType INSERT[2] = { IDL_DOMSTRING, IDL_UNSIGNED_LONG };
        static const IdlArgType ONE_ULONG[1] = { IDL_UNSIGNED_LONG };
        /* CSS Animations §6.3.1's three, every one of them `(CSSOMString)`. CSS Animations 1 §6.3.5's `deleteRule`
           takes a keyframe SELECTOR where CSSOM §6.4.5's takes an index, which is the whole reason a `@keyframes` must
           not be a CSSOM §6.4.5 grouping rule — two members of one name whose arguments are different types. */
        static const IdlArgType ONE_STRING[1] = { IDL_DOMSTRING };

        g_id_insert_rule = idl_method_id(ctx, INSERT, 2, js_rule_insert_rule, 0);
        idl_optional_from(1);
        /* CSSOM §6.4.5's `deleteRule` IS A MACHINE, and it is a DECLARATION rather than a dispatch: nothing asks at
           a call site which implementation to run, because there is no second body for anything to select
           against. Its one `unsigned long index` can be unknown external input, and asking CSSOM §6.4's step 2 over
           one needs a state to snapshot. */
        g_id_delete_rule = idl_method_id_step(ctx, ONE_ULONG, 1, NULL, 0, &RD_DECL, 0);
        g_id_append_rule = idl_method_id(ctx, ONE_STRING, 1, js_rule_append_rule, 0);
        g_id_kf_delete_rule = idl_method_id(ctx, ONE_STRING, 1, js_rule_kf_delete_rule, 0);
        g_id_find_rule = idl_method_id(ctx, ONE_STRING, 1, js_rule_find_rule, 0);
    }
    realm_declare_intrinsic(css_rule_install_proto);
}

#undef RULE_PROTO_SLOT

void css_rule_install_proto(JSContext *ctx)
{
    JSValue base, grouping, style, condition, media, supports, container, import_rule, ns, font_face, page,
            margin;
    JSValue keyframes, keyframe, layer_block, layer_statement, property_rule, starting_style;
    JSValue font_feature_values, view_transition, scope, nested_declarations, counter_style, position_try;

    DCHECK(g_rule_class != 0, "a realm asked for the rule prototypes before the interfaces existed");

    /* CSSOM §6.4.2 "The CSSRule Interface"'s CSSRule.prototype. Nothing is an instance of it — CSSOM §6.4.2
       is "an abstract, base CSS rule" — and nothing is an instance of the two abstract prototypes chained above it
       either; each is nonetheless the REALM's own, because a C member runs in the realm that DEFINED it. */
    base = JS_NewObject(ctx);
    CHECK(!JS_IsException(base), "CSSRule.prototype could not be allocated");
    idl_interface_tag(ctx, base, "CSSRule");
    idl_install_accessor(ctx, base, "cssText", js_rule_get, CR_CSS_TEXT, g_id_set_css_text);
    idl_install_accessor(ctx, base, "parentRule", js_rule_get, CR_PARENT_RULE, -1);
    idl_install_accessor(ctx, base, "parentStyleSheet", js_rule_get, CR_PARENT_STYLE_SHEET, -1);
    idl_install_accessor(ctx, base, "type", js_rule_get, CR_TYPE, -1);
    rule_install_constants(ctx, base);

    /* CSSOM §6.4.5's CSSGroupingRule.prototype — "an at-rule that contains other rules nested inside itself", and
       also what a STYLE rule is since CSS Nesting, which is why the IDL says `CSSStyleRule : CSSGroupingRule`
       and why both concrete prototypes below chain through this one. */
    grouping = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(grouping), "CSSGroupingRule.prototype could not be allocated");
    idl_interface_tag(ctx, grouping, "CSSGroupingRule");
    idl_install_accessor(ctx, grouping, "cssRules", js_rule_get, CR_CSS_RULES, -1);
    idl_install_method(ctx, grouping, "insertRule", g_id_insert_rule);
    idl_install_method(ctx, grouping, "deleteRule", g_id_delete_rule);

    style = JS_NewObjectProto(ctx, grouping);
    CHECK(!JS_IsException(style), "CSSStyleRule.prototype could not be allocated");
    idl_interface_tag(ctx, style, "CSSStyleRule");
    idl_install_accessor(ctx, style, "selectorText", js_rule_get, CR_SELECTOR_TEXT, g_id_set_selector);
    idl_install_accessor(ctx, style, "style", js_rule_style, STYLE_OF_STYLE_RULE,
                         cssom_put_forwards_setter());

    /* CSS Transitions 2 §3.3.1's CSSStartingStyleRule.prototype — `interface CSSStartingStyleRule :
       CSSGroupingRule`, so it chains off `grouping` DIRECTLY, beside CSSStyleRule and CSSConditionRule rather than
       under either of them. IT INSTALLS NO MEMBER, AND THAT IS THE SECTION RATHER THAN A GAP HERE:
       CSS Transitions 2 §3.3.1 is one sentence above an EMPTY interface body, so every member a page can reach on
       one of these rules is CSSOM §6.4.5's or CSSOM §6.4.2's and arrives down this chain. An accessor written here
       would be a member the platform does not have, which is the mirror of the missing member §NO STUBS is about
       and is caught from the other side by the IDL gap audit. */
    starting_style = JS_NewObjectProto(ctx, grouping);
    CHECK(!JS_IsException(starting_style), "CSSStartingStyleRule.prototype could not be allocated");
    idl_interface_tag(ctx, starting_style, "CSSStartingStyleRule");

    /* CSS Cascade 6 §4.1: `interface CSSScopeRule : CSSGroupingRule` with two readonly nullable attributes. */
    scope = JS_NewObjectProto(ctx, grouping);
    CHECK(!JS_IsException(scope), "CSSScopeRule.prototype could not be allocated");
    idl_interface_tag(ctx, scope, "CSSScopeRule");
    idl_install_accessor(ctx, scope, "start", js_rule_get, CR_SCOPE_START, -1);
    idl_install_accessor(ctx, scope, "end", js_rule_get, CR_SCOPE_END, -1);

    /* CSS Nesting 1 §6.1: `interface CSSNestedDeclarations : CSSRule` with `[SameObject, PutForwards=cssText]
       readonly attribute CSSStyleProperties style`. */
    nested_declarations = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(nested_declarations), "CSSNestedDeclarations.prototype could not be allocated");
    idl_interface_tag(ctx, nested_declarations, "CSSNestedDeclarations");
    idl_install_accessor(ctx, nested_declarations, "style", js_rule_style, STYLE_OF_NESTED_DECLARATIONS,
                         cssom_put_forwards_setter());

    /* CSS Conditional 3 §7.2's CSSConditionRule.prototype — "all the conditional at-rules, which consist of a
       condition and a statement block". `conditionText` is READONLY: the setter older drafts gave it is gone
       from the IDL, and installing one would be a member the platform does not have. */
    condition = JS_NewObjectProto(ctx, grouping);
    CHECK(!JS_IsException(condition), "CSSConditionRule.prototype could not be allocated");
    idl_interface_tag(ctx, condition, "CSSConditionRule");
    idl_install_accessor(ctx, condition, "conditionText", js_rule_get, CR_CONDITION_TEXT, -1);

    media = JS_NewObjectProto(ctx, condition);
    CHECK(!JS_IsException(media), "CSSMediaRule.prototype could not be allocated");
    idl_interface_tag(ctx, media, "CSSMediaRule");
    idl_install_accessor(ctx, media, "media", js_rule_get, CR_MEDIA, media_list_put_forwards_setter());
    idl_install_accessor(ctx, media, "matches", js_rule_get, CR_MATCHES, -1);

    /* CSS Conditional 3 §7.4's CSSSupportsRule.prototype — `interface CSSSupportsRule : CSSConditionRule`, so it
       chains off `condition` beside CSSMediaRule and NOT off it. `matches` is the ONE member CSS Conditional 3 §7.4
       declares; `conditionText` is CSS Conditional 3 §7.2's, inherited from the prototype above and redefined for this
       interface by the spec's own text rather than by a second accessor here (installing one would put two definitions
       of one attribute on one chain, which is exactly what CSS Conditional 3 §7.2's "derived interfaces may specify
       different behavior" does NOT mean). */
    supports = JS_NewObjectProto(ctx, condition);
    CHECK(!JS_IsException(supports), "CSSSupportsRule.prototype could not be allocated");
    idl_interface_tag(ctx, supports, "CSSSupportsRule");
    idl_install_accessor(ctx, supports, "matches", js_rule_get, CR_SUPPORTS_MATCHES, -1);

    /* CSS Conditional 5 §9.1's CSSContainerRule.prototype — `interface CSSContainerRule : CSSConditionRule`, so it
       chains off `condition` beside CSSMediaRule and CSSSupportsRule and NOT off either of them: the three conditional
       at-rules are siblings. `conditionText` is CSS Conditional 3 §7.2's, inherited from the prototype above and
       redefined for this interface by CSS Conditional 5 §9.1's own algorithm rather than by a second accessor here —
       the same arrangement CSSSupportsRule has, and for the same reason (two definitions of one attribute on one chain
       is not what CSS Conditional 3 §7.2's "derived interfaces may specify different behavior" means). THERE IS NO
       `matches` HERE, and its absence is CSS Conditional 5 §9.1's rather than a gap: CSSMediaRule and CSSSupportsRule
       each declare one because their condition is a fact about the DOCUMENT, and a container query is a fact about an
       ELEMENT's query container — there is no receiver on the rule for it to be asked of. CSS Conditional 5 §9.1
       declares three members and this installs three. */
    container = JS_NewObjectProto(ctx, condition);
    CHECK(!JS_IsException(container), "CSSContainerRule.prototype could not be allocated");
    idl_interface_tag(ctx, container, "CSSContainerRule");
    idl_install_accessor(ctx, container, "containerName", js_rule_get, CR_CONTAINER_NAME, -1);
    idl_install_accessor(ctx, container, "containerQuery", js_rule_get, CR_CONTAINER_QUERY, -1);
    idl_install_accessor(ctx, container, "conditions", js_rule_get, CR_CONTAINER_CONDITIONS, -1);

    /* CSSOM §6.4.4's CSSImportRule.prototype. It derives from CSSRule and NOT from CSSGroupingRule — an `@import`
       contains no rules — which is why `cssRules`, `insertRule` and `deleteRule` are unreachable on one and
       why the three grouping members brand-check their receiver.
       `styleSheet` IS ABSENT, AND THAT IS THE HONEST ANSWER RATHER THAN A NULL. CSSOM §6.4.4 declares
       `[SameObject] readonly attribute CSSStyleSheet? styleSheet` and defines it as "the associated CSS style
       sheet, if any, or null otherwise", with a note giving the one case that produces null: an import whose
       supports() condition does not match. This engine FETCHES NO IMPORTED SHEET — so a getter here could
       only ever answer null, and that null is byte-for-byte the spec's own real answer for a different rule. A page
       (and this engine's own reader) could not tell "there is no sheet" from "this build never fetched it",
       which is the one shape §NO STUBS forbids: a wrong answer that reads exactly like a right one. Absent, it
       is a TypeError the page names and a MISSING member the IDL gap audit reports. The capability to build is
       the IMPORT's sheet fetch, and it is named in css_rule.h.
       A CLAUSE STOOD HERE saying there is no CSS resource load at all, not for `@import` and not for a
       `<link rel=stylesheet>`, and it is NARROWED RATHER THAN DELETED: HTML §4.6.8.23 Link type "stylesheet"
       is built, so this engine does load a CSS resource — just not through this rule. The half that is this
       member's subject is unchanged, which is why the conclusion is. */
    import_rule = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(import_rule), "CSSImportRule.prototype could not be allocated");
    idl_interface_tag(ctx, import_rule, "CSSImportRule");
    idl_install_accessor(ctx, import_rule, "href", js_rule_get, CR_HREF, -1);
    idl_install_accessor(ctx, import_rule, "media", js_rule_get, CR_IMPORT_MEDIA,
                         media_list_put_forwards_setter());
    idl_install_accessor(ctx, import_rule, "layerName", js_rule_get, CR_LAYER_NAME, -1);
    idl_install_accessor(ctx, import_rule, "supportsText", js_rule_get, CR_SUPPORTS_TEXT, -1);

    /* CSSOM §6.4.9's CSSNamespaceRule.prototype — two readonly strings and nothing else. */
    ns = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(ns), "CSSNamespaceRule.prototype could not be allocated");
    idl_interface_tag(ctx, ns, "CSSNamespaceRule");
    idl_install_accessor(ctx, ns, "namespaceURI", js_rule_get, CR_NAMESPACE_URI, -1);
    idl_install_accessor(ctx, ns, "prefix", js_rule_get, CR_PREFIX, -1);

    /* CSS Fonts 5 §9.1's CSSFontFaceRule.prototype. Its `style` is a CSSFontFaceDescriptors and not a
       CSSStyleProperties, which is a real difference a page reads (`[object CSSFontFaceDescriptors]`, and a
       `unicode-range` attribute the other interface does not have) — see core/css/css_style_declaration.h.
       The [PutForwards=cssText] setter is the shared one, because Web IDL §3.3.10 [PutForwards]'s forwarding is
       a [[Get]] of `style` by NAME followed by a [[Set]] of `cssText`, which does not care which interface
       answered. */
    font_face = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(font_face), "CSSFontFaceRule.prototype could not be allocated");
    idl_interface_tag(ctx, font_face, "CSSFontFaceRule");
    idl_install_accessor(ctx, font_face, "style", js_rule_style, STYLE_OF_FONT_FACE,
                         cssom_put_forwards_setter());

    /* CSSOM §6.4.7's CSSPageRule.prototype. It derives from CSSGroupingRule and not from CSSRule, because an
       `@page` CONTAINS rules — CSS Paged Media §4.3's sixteen margin at-rules — so `cssRules`, `insertRule`
       and `deleteRule` are reachable on one and are exactly the right members for it.
       ITS `selectorText` IS NOT CSSOM §6.4.3's. The two are two attributes of two interfaces over two grammars: CSS
       Paged Media §4.3's `<page-selector-list>` is not a group of selectors and Selectors admits none of it,
       so the getter reads a different magic and the setter runs a different parse. */
    page = JS_NewObjectProto(ctx, grouping);
    CHECK(!JS_IsException(page), "CSSPageRule.prototype could not be allocated");
    idl_interface_tag(ctx, page, "CSSPageRule");
    idl_install_accessor(ctx, page, "selectorText", js_rule_get, CR_PAGE_SELECTOR_TEXT, g_id_set_page_selector);
    idl_install_accessor(ctx, page, "style", js_rule_style, STYLE_OF_PAGE, cssom_put_forwards_setter());

    /* CSSOM §6.4.8's CSSMarginRule.prototype — from CSSRule directly, because a margin at-rule's body is
       CSS Paged Media §4.3's `<declaration-list>` and holds no rules at all. */
    margin = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(margin), "CSSMarginRule.prototype could not be allocated");
    idl_interface_tag(ctx, margin, "CSSMarginRule");
    idl_install_accessor(ctx, margin, "name", js_rule_get, CR_MARGIN_NAME, -1);
    idl_install_accessor(ctx, margin, "style", js_rule_style, STYLE_OF_MARGIN, cssom_put_forwards_setter());

    /* CSS Animations §6.3's CSSKeyframesRule.prototype. It derives from CSSRule and NOT from CSSGroupingRule even
       though a `@keyframes` contains rules — the IDL says `interface CSSKeyframesRule : CSSRule` — and that is a real
       difference a page reads: CSSOM §6.4.5's `insertRule(rule, index)` and index-taking `deleteRule` are absent here,
       and the `deleteRule` that IS here takes a keyframe SELECTOR. ITS INDEXED GETTER IS ON THE CLASS, not on this
       prototype: CSS Animations 1 §6.3.3 declares `getter CSSKeyframeRule (unsigned long index)`, which Web IDL §3.9
       makes an object's own-property behaviour rather than a member. Web IDL §3.7.9 Iterable declarations step
       1.1's @@iterator is a prototype member, which idl_interface_tag defines because the IDL declares that getter. */
    keyframes = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(keyframes), "CSSKeyframesRule.prototype could not be allocated");
    idl_interface_tag(ctx, keyframes, "CSSKeyframesRule");
    idl_install_accessor(ctx, keyframes, "name", js_rule_get, CR_KEYFRAMES_NAME, g_id_set_keyframes_name);
    idl_install_accessor(ctx, keyframes, "cssRules", js_rule_get, CR_KEYFRAMES_CSS_RULES, -1);
    idl_install_accessor(ctx, keyframes, "length", js_rule_get, CR_KEYFRAMES_LENGTH, -1);
    idl_install_method(ctx, keyframes, "appendRule", g_id_append_rule);
    idl_install_method(ctx, keyframes, "deleteRule", g_id_kf_delete_rule);
    idl_install_method(ctx, keyframes, "findRule", g_id_find_rule);

    /* CSS Animations §6.2's CSSKeyframeRule.prototype — from CSSRule directly, because a `<keyframe-block>`'s
       body is a `<declaration-list>` and holds no rules at all. */
    keyframe = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(keyframe), "CSSKeyframeRule.prototype could not be allocated");
    idl_interface_tag(ctx, keyframe, "CSSKeyframeRule");
    idl_install_accessor(ctx, keyframe, "keyText", js_rule_get, CR_KEY_TEXT, g_id_set_key_text);
    idl_install_accessor(ctx, keyframe, "style", js_rule_style, STYLE_OF_KEYFRAME,
                         cssom_put_forwards_setter());

    /* CSS Cascade 5 §8.1's CSSLayerBlockRule.prototype. It derives from CSSGroupingRule — `interface
       CSSLayerBlockRule : CSSGroupingRule` — and CSS Cascade 5 §6.4.4.1 gives the reason the IDL encodes: "such @layer
       block rules have the same restrictions and processing as a conditional group rule [CSS-CONDITIONAL-3]
       with a true condition". So `cssRules`, `insertRule` and `deleteRule` are reachable on one and are exactly the
       right members for it. It is NOT a CSSConditionRule, and that is the half of the sentence that matters
       here: a layer has no condition to read back, so CSS Conditional 3 §7.2's `conditionText` is absent and the
       prototype chains to CSSGroupingRule directly, exactly as CSSOM §6.4.7's CSSPageRule does. */
    layer_block = JS_NewObjectProto(ctx, grouping);
    CHECK(!JS_IsException(layer_block), "CSSLayerBlockRule.prototype could not be allocated");
    idl_interface_tag(ctx, layer_block, "CSSLayerBlockRule");
    idl_install_accessor(ctx, layer_block, "name", js_rule_get, CR_LAYER_BLOCK_NAME, -1);

    /* CSS Cascade 5 §8.2's CSSLayerStatementRule.prototype — from CSSRule directly, because CSS Cascade 5 §6.4.4.2's
       at-rule has no block at all and therefore contains no rules: `interface CSSLayerStatementRule : CSSRule`. Its
       one member is a `FrozenArray<CSSOMString>`, whose freeze is on the stored VALUE (see the record). */
    layer_statement = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(layer_statement), "CSSLayerStatementRule.prototype could not be allocated");
    idl_interface_tag(ctx, layer_statement, "CSSLayerStatementRule");
    idl_install_accessor(ctx, layer_statement, "nameList", js_rule_get, CR_LAYER_NAME_LIST, -1);

    /* CSS Properties and Values API 1 §6.1's CSSPropertyRule.prototype — from CSSRule directly, because
       CSS Properties and Values API 1 §6.1 declares `interface CSSPropertyRule : CSSRule` and an `@property` body is
       CSS Properties and Values API 1 §3's `<declaration-list>` with no rule in it. ITS FOUR MEMBERS ARE THE WHOLE
       INTERFACE, and the one that is NOT there is the point: CSS Properties and Values API 1 §6.1's IDL has no
       `style`, so an `@property` rule's descriptors are not reachable as a CSSOM §6.6 declaration block and the three
       that exist are read through attributes of their own. `initialValue` is the only nullable one, which is
       CSS Properties and Values API 1 §3.3's initial showing through. */
    property_rule = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(property_rule), "CSSPropertyRule.prototype could not be allocated");
    idl_interface_tag(ctx, property_rule, "CSSPropertyRule");
    idl_install_accessor(ctx, property_rule, "name", js_rule_get, CR_PROPERTY_NAME, -1);
    idl_install_accessor(ctx, property_rule, "syntax", js_rule_get, CR_PROPERTY_SYNTAX, -1);
    idl_install_accessor(ctx, property_rule, "inherits", js_rule_get, CR_PROPERTY_INHERITS, -1);
    idl_install_accessor(ctx, property_rule, "initialValue", js_rule_get, CR_PROPERTY_INITIAL_VALUE, -1);

    /* CSS Fonts 4 §12.2's CSSFontFeatureValuesRule.prototype — from CSSRule directly, because that section
       declares `interface CSSFontFeatureValuesRule : CSSRule` and a `@font-feature-values` has no `cssRules`:
       CSS Fonts 4 §6.9.1's six feature value blocks are this interface's MAP ATTRIBUTES rather than its
       children, which is why it is not a CSSOM §6.4.5 grouping rule even though its block holds at-rules.
       THE SIX MAP ACCESSORS ARE INSTALLED FROM THE TABLE THE RECORD IS BUILT FROM, so the attribute name and
       the index the getter reads are one statement: a magic written by hand here could name a map the mint
       never made, and an eighth attribute would need a row in the table before it could have a magic at all. */
    font_feature_values = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(font_feature_values), "CSSFontFeatureValuesRule.prototype could not be allocated");
    idl_interface_tag(ctx, font_feature_values, "CSSFontFeatureValuesRule");
    idl_install_accessor(ctx, font_feature_values, "fontFamily", js_rule_get, CR_FONT_FAMILY,
                         g_id_set_font_family);
    {
        unsigned i;

        for (i = 0; i < FEATURE_MAPS_N; i++)
            idl_install_accessor(ctx, font_feature_values, FEATURE_MAPS[i].attr, js_rule_get,
                                 CR_FEATURE_MAP_0 + (int)i, -1);
    }

    /* CSS View Transitions 2 §8.3.3's CSSViewTransitionRule.prototype — `interface CSSViewTransitionRule :
       CSSRule` with two readonly attributes and no `style`. */
    view_transition = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(view_transition), "CSSViewTransitionRule.prototype could not be allocated");
    idl_interface_tag(ctx, view_transition, "CSSViewTransitionRule");
    idl_install_accessor(ctx, view_transition, "navigation", js_rule_get, CR_VIEW_TRANSITION_NAVIGATION, -1);
    idl_install_accessor(ctx, view_transition, "types", js_rule_get, CR_VIEW_TRANSITION_TYPES, -1);

    /* css-counter-styles-3 §9.2's CSSCounterStyleRule.prototype — `interface CSSCounterStyleRule : CSSRule`
       with eleven read-write attributes, installed in the IDL's order. */
    counter_style = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(counter_style), "CSSCounterStyleRule.prototype could not be allocated");
    idl_interface_tag(ctx, counter_style, "CSSCounterStyleRule");
    idl_install_accessor(ctx, counter_style, "name", js_rule_get, CR_COUNTER_STYLE_NAME, g_id_set_counter_style_name);
    {
        static const struct { const char *attr; CssCounterStyleDescriptor d; } ATTRS[] = {
            { "system", CSS_CS_SYSTEM }, { "symbols", CSS_CS_SYMBOLS },
            { "additiveSymbols", CSS_CS_ADDITIVE_SYMBOLS }, { "negative", CSS_CS_NEGATIVE },
            { "prefix", CSS_CS_PREFIX }, { "suffix", CSS_CS_SUFFIX }, { "range", CSS_CS_RANGE },
            { "pad", CSS_CS_PAD }, { "speakAs", CSS_CS_SPEAK_AS }, { "fallback", CSS_CS_FALLBACK },
        };
        unsigned i;

        for (i = 0; i < sizeof ATTRS / sizeof ATTRS[0]; i++)
            idl_install_accessor(ctx, counter_style, ATTRS[i].attr, js_rule_get, CR_COUNTER_STYLE_0 + (int)ATTRS[i].d,
                                 g_id_set_counter_style[ATTRS[i].d]);
    }

    /* CSS Anchor Positioning 1 §8.1's CSSPositionTryRule.prototype — `interface CSSPositionTryRule : CSSRule`
       with a readonly `name` and `[SameObject, PutForwards=cssText]` `style`. */
    position_try = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(position_try), "CSSPositionTryRule.prototype could not be allocated");
    idl_interface_tag(ctx, position_try, "CSSPositionTryRule");
    idl_install_accessor(ctx, position_try, "name", js_rule_get, CR_POSITION_TRY_NAME, -1);
    idl_install_accessor(ctx, position_try, "style", js_rule_style, STYLE_OF_POSITION_TRY, cssom_put_forwards_setter());

    /* Each into the realm's own slot, which asserts on its own that this install ran once in this realm. */
    realm_value_set(ctx, g_proto_slot[PROTO_POSITION_TRY], position_try);
    realm_value_set(ctx, g_proto_slot[PROTO_COUNTER_STYLE], counter_style);
    realm_value_set(ctx, g_proto_slot[PROTO_VIEW_TRANSITION], view_transition);
    realm_value_set(ctx, g_proto_slot[PROTO_SCOPE], scope);
    realm_value_set(ctx, g_proto_slot[PROTO_NESTED_DECLARATIONS], nested_declarations);
    realm_value_set(ctx, g_proto_slot[PROTO_FONT_FEATURE_VALUES], font_feature_values);
    realm_value_set(ctx, g_proto_slot[PROTO_PROPERTY], property_rule);
    realm_value_set(ctx, g_proto_slot[PROTO_STARTING_STYLE], starting_style);
    realm_value_set(ctx, g_proto_slot[PROTO_KEYFRAMES], keyframes);
    realm_value_set(ctx, g_proto_slot[PROTO_KEYFRAME], keyframe);
    realm_value_set(ctx, g_proto_slot[PROTO_LAYER_BLOCK], layer_block);
    realm_value_set(ctx, g_proto_slot[PROTO_LAYER_STATEMENT], layer_statement);
    realm_value_set(ctx, g_proto_slot[PROTO_IMPORT], import_rule);
    realm_value_set(ctx, g_proto_slot[PROTO_NAMESPACE], ns);
    realm_value_set(ctx, g_proto_slot[PROTO_FONT_FACE], font_face);
    realm_value_set(ctx, g_proto_slot[PROTO_PAGE], page);
    realm_value_set(ctx, g_proto_slot[PROTO_MARGIN], margin);
    realm_value_set(ctx, g_proto_slot[PROTO_RULE], base);
    realm_value_set(ctx, g_proto_slot[PROTO_GROUPING], grouping);
    realm_value_set(ctx, g_proto_slot[PROTO_STYLE], style);
    realm_value_set(ctx, g_proto_slot[PROTO_CONDITION], condition);
    realm_value_set(ctx, g_proto_slot[PROTO_MEDIA], media);
    realm_value_set(ctx, g_proto_slot[PROTO_SUPPORTS], supports);
    realm_value_set(ctx, g_proto_slot[PROTO_CONTAINER], container);
}

void css_rule_install(JSContext *ctx, JSValueConst global)
{
    /* IN INHERITANCE ORDER, because each interface object's [[Prototype]] is the one before it: Web IDL §3.7.1
       "Interface object" builds one with "let constructorProto be realm.[[Intrinsics]]. [[%Function.prototype%]]",
       then "If I inherits from some other interface P, then set constructorProto to the interface object of P in
       realm", and that is not decoration — it is how `CSSMediaRule.STYLE_RULE` reads CSSOM §6.4.2's constant and how
       `CSSStyleRule.__proto__ === CSSGroupingRule` answers true. `inherits` is the index of the interface this one
       derives from, or -1 for the root, so the chain is stated once as data rather than as five assignments. */
    static const struct { const char *name; int slot; int inherits; } IFACES[] = {
        { "CSSRule",           PROTO_RULE,      -1 },
        { "CSSGroupingRule",   PROTO_GROUPING,   0 },
        { "CSSStyleRule",      PROTO_STYLE,      1 },
        { "CSSConditionRule",  PROTO_CONDITION,  1 },
        { "CSSMediaRule",      PROTO_MEDIA,      3 },
        /* CSS Conditional 3 §7.4: `interface CSSSupportsRule : CSSConditionRule` — index 3, the SAME parent
           CSSMediaRule has, because the two conditional at-rules are siblings and not a chain. */
        { "CSSSupportsRule",   PROTO_SUPPORTS,   3 },
        /* CSS Conditional 5 §9.1: `interface CSSContainerRule : CSSConditionRule` — index 3 again, the THIRD
           sibling under it. */
        { "CSSContainerRule",  PROTO_CONTAINER,  3 },
        /* Each of the three derives from CSSRule directly — none of them contains rules. */
        { "CSSImportRule",     PROTO_IMPORT,     0 },
        { "CSSNamespaceRule",  PROTO_NAMESPACE,  0 },
        { "CSSFontFaceRule",   PROTO_FONT_FACE,  0 },
        /* CSSOM §6.4.7's derives from CSSGroupingRule (index 1) — an `@page` contains CSS Paged Media §4.3's margin
           at-rules — while CSSOM §6.4.8's derives from CSSRule, because a margin at-rule contains none. */
        { "CSSPageRule",       PROTO_PAGE,       1 },
        { "CSSMarginRule",     PROTO_MARGIN,     0 },
        /* CSS Animations §6.2.1 and §6.3.1 declare both as `: CSSRule`. A `@keyframes` holds rules and is
           still not a CSSGroupingRule, which is the IDL's own statement and not a simplification. */
        { "CSSKeyframeRule",   PROTO_KEYFRAME,   0 },
        { "CSSKeyframesRule",  PROTO_KEYFRAMES,  0 },
        /* CSS Cascade 5 §8.1 derives from CSSGroupingRule (index 1) — CSS Cascade 5 §6.4.4.1 makes a `@layer` block a
           conditional group rule with a true condition — while CSS Cascade 5 §8.2's derives from CSSRule, because a
           statement at-rule has no block and so contains nothing. */
        { "CSSLayerBlockRule",     PROTO_LAYER_BLOCK,     1 },
        { "CSSLayerStatementRule", PROTO_LAYER_STATEMENT, 0 },
        /* CSS Properties and Values API 1 §6.1 declares `interface CSSPropertyRule : CSSRule` — index 0 —
           because an `@property` contains no rules and has no declaration block a page can reach. */
        { "CSSPropertyRule",       PROTO_PROPERTY,        0 },
        /* CSS Transitions 2 §3.3.1 declares `interface CSSStartingStyleRule : CSSGroupingRule` — index 1, the
           same parent CSSStyleRule and CSSPageRule take, because a `@starting-style` contains other rules and
           states no condition of its own for CSSConditionRule to sit between them. */
        { "CSSStartingStyleRule",  PROTO_STARTING_STYLE,  1 },
        /* CSS Fonts 4 §12.2 declares `interface CSSFontFeatureValuesRule : CSSRule` — index 0. A
           `@font-feature-values` block holds at-rules and is STILL not a CSSOM §6.4.5 grouping rule, which is
           the IDL's own statement: CSS Fonts 4 §12.2 makes CSS Fonts 4 §6.9.1's six feature value blocks
           MAP ATTRIBUTES of this rule rather than children of it, so there is no `cssRules` for CSSGroupingRule
           to put there. It is the same shape CSS Animations §6.3's CSSKeyframesRule has for the opposite
           reason — that one holds real child rules and declares its own accessors for them — and the pair is
           why `rule_type_has_child_rules` and `rule_type_is_grouping` are two predicates. */
        { "CSSFontFeatureValuesRule", PROTO_FONT_FEATURE_VALUES, 0 },
        /* CSS View Transitions 2 §8.3.3 declares `interface CSSViewTransitionRule : CSSRule` — index 0. */
        { "CSSViewTransitionRule",    PROTO_VIEW_TRANSITION,     0 },
        /* CSS Cascade 6 §4.1 declares `interface CSSScopeRule : CSSGroupingRule` — index 1. */
        { "CSSScopeRule",             PROTO_SCOPE,               1 },
        /* CSS Nesting 1 §6.1 declares `interface CSSNestedDeclarations : CSSRule` — index 0. */
        { "CSSNestedDeclarations",    PROTO_NESTED_DECLARATIONS, 0 },
        /* css-counter-styles-3 §9.2 declares `interface CSSCounterStyleRule : CSSRule` — index 0. */
        { "CSSCounterStyleRule",      PROTO_COUNTER_STYLE,       0 },
        /* CSS Anchor Positioning 1 §8.1 declares `interface CSSPositionTryRule : CSSRule` — index 0. */
        { "CSSPositionTryRule",       PROTO_POSITION_TRY,        0 },
    };
    JSValue iface[sizeof(IFACES) / sizeof(IFACES[0])];
    unsigned i, n = sizeof(IFACES) / sizeof(IFACES[0]);

    DCHECK(g_rule_class != 0, "the rule interfaces were installed before css_rule_init declared them");
    for (i = 0; i < n; i++) {
        JSValue proto = realm_value_get(ctx, g_proto_slot[IFACES[i].slot]);

        DCHECK(JS_IsObject(proto),
               "the rule interfaces were installed in a realm that never ran their prototype install");
        iface[i] = idl_interface_object(ctx, IFACES[i].name, proto);
        JS_FreeValue(ctx, proto);
        DCHECK(IFACES[i].inherits < (int)i,
               "an interface object was chained to one that has not been built yet — the table above is in "
               "inheritance order so that a base always precedes what derives from it");
        if (IFACES[i].inherits >= 0)
            JS_SetPrototype(ctx, iface[i], iface[IFACES[i].inherits]);
    }
    /* CSSOM §6.4.2's constants are on the INTERFACE OBJECT as well as the prototype, which is what Web IDL says of a
       `const` and what `CSSRule.STYLE_RULE` reads. Only the base declares them, because the chain above is
       what carries them to every interface that inherits. */
    rule_install_constants(ctx, iface[0]);
    for (i = 0; i < n; i++)
        idl_define_global_property_reference(ctx, global, IFACES[i].name, iface[i]);
}

void css_rule_free(JSRuntime *rt)
{
    (void)rt;   /* every prototype is the REALM's — released with its context */
    /* THE CLASS ID AND THE EIGHTEEN §6.4 PROTOTYPE SLOTS ARE NOT RESET HERE. All nineteen are declared
       under `element`, whose release ends in agent_state_undo — one reset, computed from the registry that
       already holds every address and every kind, rather than a nineteen-line enumeration four hundred
       lines from the declarations.
       THIS FUNCTION USED TO RESET NOTHING AT ALL. Nineteen slots were carried straight into the next agent,
       so a second agent in one process met css_rule_init's own latch on a stale class id, returned at once,
       and left every pool entry below naming the dead runtime's pool and every prototype slot naming a
       realm array that no longer exists.
       AND THE CASCADE REACHED THIS FILE, which is the claim that entitles element_free's last line to put
       them back: element_free calls css_rule_free, and this says so. See core/agent_state.h. */
    agent_state_reached("element");
}
