/* CSS Values and Units 4 §10 "Mathematical Expressions" — the math functions, their §10.8 "Syntax" grammar,
 * the §10.9 "Type Checking" algebra that decides what one IS, and §10.10.1 "Simplification"'s reduction of one
 * to a value.
 *
 * WHY IT IS A COMPONENT AND NOT A HELPER INSIDE WHOEVER NEEDED IT FIRST. §10's opening sentence is the whole
 * reason: "A math function represents a numeric value, one of: <length>, <frequency>, <angle>, <time>, <flex>,
 * <resolution>, <percentage>, <number>, <integer> ...or the <length-percentage>/etc mixed types, and can be
 * used wherever such a value would be valid." So `calc()` is not a feature of any one property — it is a value
 * of EVERY numeric type, and three unrelated places in this engine were each crashing on the same absence: the
 * computed-value chain absolutizing a length-valued property (core/css/css_length.c), CSS Properties and
 * Values API 1 §5.1's numeric syntax components (core/css/css_syntax_match.c), and HTML §4.8.4.2.2 "Sizes
 * attributes"'s `<source-size-value>` (core/html/image_source_set.c). One grammar answered from three places
 * is the defect CLAUDE.md §per-realm names; one answered from one place is this file.
 *
 * What lexbor provides and what is ported here. Lexbor supplies CSS Syntax 3's tokenizer and, in
 * lexbor/css/math/type.h, CSS Typed OM 1 §4.3.2 "Numeric Value Typing": the type map, its percent hint and the
 * add, multiply and invert §10.9 links to by name. §10.8's grammar and §10.10.1's simplification are ported
 * here. The unit tables are core/css/css_length.h's (§6's `<length>`) and core/css/css_dimension.h's (§7's
 * other families), so this file is not another answer to "is `dvmin` a length".
 *
 * The type algebra is not arithmetic on numbers. `100vw - 20px` is valid because adding «["length" → 1]» to
 * itself succeeds; `100vw * 20px` resolves to «["length" → 2]», which §10.9's last rule refuses because it
 * matches no production a math function can resolve to.
 *
 * THE PERCENT HINT IS WHERE THE CALCULATION CONTEXT ENTERS. §10.9.1 "Calculation Contexts": "Math functions
 * always inherit the calculation context from wherever they're used" — so `width: calc(25% + 50px)` types its
 * `25%` as a LENGTH carrying a hint, because §10.9's `<percentage>` terminal rule says a percentage resolved
 * against another type takes that type, while `sizes="calc(50%)"` types the same token as «["percent" → 1]»
 * because HTML §4.8.4.2.2 states "percentages are not allowed in a <source-size-value>". ONE parameter — the
 * production the caller wants — supplies both halves, because in the spec they are the same fact.
 *
 * THE VALUE IS A `CssPx` BECAUSE THAT IS THIS ENGINE'S NUMBER-WITH-ENVIRONMENT-PROVENANCE CARRIER, and the
 * number in it is in §5.4.1 "Compatible Units"'s CANONICAL UNIT for the resolved type — CSS pixels for a
 * `<length>` (§6.2: "All of the absolute length units are compatible, and px is their canonical unit"), which
 * is where that carrier gets its name and is the only family in this engine that can currently acquire an
 * environment fact at all. Degrees for an `<angle>` (§7.1), seconds for a `<time>` (§7.2), hertz for a
 * `<frequency>` (§7.3), dots-per-px for a `<resolution>` (§7.4). Carrying a second numeric struct beside
 * `CssPx` would be a second copy of core/css/css_length.h's union-the-facts arithmetic, which is the one thing
 * that must not be written twice: `calc(100vw - 20px)` is a function of the initial containing block exactly
 * as `50vw` is, and a math component that dropped the set at its own subtraction would delete the mobile arm
 * that `css_px_sub` exists to keep.
 *
 * What a math function simplifies to here, and where that stops. §10.10.1 simplifies eagerly and bottom-up,
 * so this file simplifies as it parses: each production returns a Sum of at most two terms — a number in the
 * canonical unit and a `<percentage>` that §10.11 "Computed Value" leaves unresolved ("calc(100% - 100% + 1px)
 * resolves to calc(0% + 1px), not to 1px") — or, where §10.10.1 cannot combine operands yet, an operator node
 * of §10.10's calculation tree over such Sums: a Product of two percentage-carrying operands, or a Min whose
 * arguments cannot be compared because a percentage "might resolve against a negative basis". A function
 * whose root is such a node answers that tree in `CssMathValue.tree`, and css_math_tree_resolve finishes the
 * simplification once used-value time supplies the basis.
 *
 * §10.9.2's DEGENERATE VALUES ARE IEEE-754 AND ARE MOSTLY FREE, WHICH IS WHY THE EXCEPTIONS ARE WRITTEN OUT.
 * "Math functions follow IEEE-754 semantics", and a C `double` IS IEEE-754, so signed zero and the infinity
 * rules fall out of the arithmetic. The places C's own library DIVERGES from §10 are the places that need
 * code, and each is a real difference rather than a defensive rewrite: §10.5.1's note says NaN "is infectious
 * in every function" while `fmin`/`fmax`/`hypot` return the non-NaN operand and `pow(NaN, 0)` is 1; §10.9.2
 * makes 0⁻ less than 0⁺ for comparison while C leaves `fmin(-0.0, 0.0)` unspecified; §10.5.1 makes `log(A, 1)`
 * NaN while a quotient of logarithms is an infinity. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_MATH_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_MATH_H
#include <stdbool.h>
#include <stddef.h>

#include <lexbor/css/math/type.h>

#include "core/css/css_length.h"

/* §10.10's calculation tree, as css_math.c keeps it where §10.10.1 stops (see CssMathValue). */
typedef struct CssMathTree CssMathTree;

/* css-values-4 §10.8 "Syntax": "UAs must support calculations of ... at least 32 levels of nesting (parentheses
   and/or functions)", and one nested deeper "must be treated as if it were invalid". The levels this user agent
   supports, counting the outermost function as one. */
#define CSS_MATH_NESTING_SUPPORTED 256

/* THE PRODUCTION A CALLER WANTS, which is BOTH §10.9.1's calculation context and §10.9's last rule's question.
   They are one parameter because in the spec they are one fact: a math function "always inherits the
   calculation context from wherever it is used", so the place that decides whether `25%` may be written is the
   same place that decides whether the answer is a `<length>`.
   §10.9's own note is why `<integer>` is here beside `<number>` rather than being a separate grammar:
   "math functions that resolve to <number> can be used in any place that only accepts <integer>; the value is
   rounded to the nearest integer as it resolves." */
typedef enum {
    CSS_MATH_PROD_NUMBER = 0,
    CSS_MATH_PROD_INTEGER,
    CSS_MATH_PROD_PERCENTAGE,
    CSS_MATH_PROD_LENGTH,
    CSS_MATH_PROD_ANGLE,
    CSS_MATH_PROD_TIME,
    CSS_MATH_PROD_FREQUENCY,
    CSS_MATH_PROD_RESOLUTION,
    CSS_MATH_PROD_FLEX,
    CSS_MATH_PROD_LENGTH_PERCENTAGE,
    /* §5.6 "Mixing Percentages and Dimensions" gives `<angle-percentage>` the same shape it gives
       `<length-percentage>` — "Equivalent to [ <angle> | <percentage> ]" — so it is a production here for the
       same reason that one is, and NOT a caller asking `<angle>` and `<percentage>` in turn.
       THE REASON IS THE CONTEXT AND NOT A THIRD ALTERNATIVE, and getting that backwards is the one way to
       misread this member. `calc(25% + 10deg)` DOES match the first disjunct: CSS Typed OM 1 §4.3.2 says a
       type matches `<angle>` "if its only non-zero entry is «[ "angle" -> 1 ]»", and then "If the context in
       which the value is used allows <percentage> values, and those percentages are resolved against another
       type, then for the type to be considered matching it must either have a null percent hint, OR THE
       PERCENT HINT MUST MATCH THE OTHER TYPE" — which in an `<angle-percentage>` position it does. What
       DOES NOT WORK is asking `CSS_MATH_PROD_ANGLE`, because §10.9's `<percentage>` terminal reads
       §10.9.1's calculation context to type the `25%` at all: a context that resolves percentages against
       nothing types it "percent", and percent+angle has no consistent hint, so the CALCULATION's type is
       failure. The banner above is the whole of it — the production a caller names IS the context. */
    CSS_MATH_PROD_ANGLE_PERCENTAGE
} CssMathProduction;

/* §10.8's TWENTY-ONE FUNCTIONAL NOTATIONS, as one question. `rgb()` is a function and is not one of them, so a
   caller holding a FUNCTION token asks this before it asks anything else: a math function is a value of the
   numeric type its operands give it, and every other function is simply not that type. The name is the
   FUNCTION token's own text, neither NUL-terminated nor lowercased — CSS Syntax 3 §4 makes a function name an
   ident sequence and CSS compares those ASCII case-insensitively. */
bool css_math_is_function(const char *name, size_t len);

/* §10.9 Type Checking's TERMINAL RULE FOR A DIMENSION — which base type a unit IDENTIFIER names — over the
   unit tables the components that define them own (core/css/css_length.h for §6's `<length>`, core/css/
   css_dimension.h for §7's angles, times, frequencies and resolutions). FALSE is §10.9's "anything else",
   which for a calculation is "The calculation's type is failure". The unit is a span, neither NUL-terminated
   nor lowercased, because a dimension token names its unit inside the buffer it was tokenized from and CSS
   compares unit identifiers ASCII case-insensitively.
   IT IS PUBLIC BECAUSE A SECOND STANDARD ASKS THE SAME QUESTION OF THE SAME TABLES, AND THE TWO QUESTIONS ARE
   NOT THE SAME QUESTION. CSS Typed OM 1 §4.3.2 Numeric Value Typing's "create a type from a string unit" has
   nine branches, and seven of them ARE this: "unit is a <length> unit → «[ "length" → 1 ]»", and the same
   sentence for <angle>, <time>, <frequency>, <resolution> and <flex>, with "anything else → Return failure".
   Its other two — "unit is "number" → Return «[ ]»" and "unit is "percent" → Return «[ "percent" → 1 ]»" —
   are NOT dimension units and must not be answered here: CSS Syntax 3 §4 tokenizes a percentage as its own
   token type, and `calc(5number)` IS a dimension token whose unit is the ident `number`, which §10.9 refuses.
   So the TABLE is one fact and each specification asks its own question of it; §4.3.2's two extra branches
   stand at ITS site (core/css/css_numeric_value.h) and this entry keeps §10.9's answer exactly. A second copy
   of the table here would be the copy that disagrees about `dvmin` the day one of them is edited. */
bool css_math_unit_base(const char *unit, size_t len, lxb_css_math_base_t *base);

/* §10.9's LAST RULE, answered over the text of one math function: "A math function resolves to <number>,
   <length>, <angle>, <time>, <frequency>, <resolution>, <flex>, or <percentage> according to which of those
   productions its type matches. (These categories are mutually exclusive.) If it can't match any of these, the
   math function is invalid."
   TYPE ONLY — NO LEAF IS RESOLVED, so this needs no realm, no font metrics and no viewport. That is not an
   optimisation, it is what §10.9 is: `calc(5px + 1em)` is a `<length>` whether or not anything in this process
   knows what an `em` is on this element, and CSS Properties and Values API 1 §5.1's syntax components are
   asked at `@property` registration time where there IS no element. FALSE for a math function whose type is
   failure, for one whose type matches a different production, and for text that is not a math function. */
bool css_math_matches(const char *text, size_t len, CssMathProduction want);

/* §10.8 "Syntax" WITHOUT §10.9's last rule: is `text` ONE math function and nothing else, whatever type it
   resolves to? TRUE for `calc(1px + 1s)`, whose type is FAILURE and which `css_math_matches` therefore refuses
   for every production — and that pair is the whole reason this exists. A caller that must tell "this value is
   a math function this property does not admit" (an authoring mistake, and a dropped declaration) from "this
   value is not a lone math function at all" (which may be a longer value with a math function INSIDE it, and
   so a grammar this component cannot judge) cannot get that from `css_math_matches`, which answers false to
   both and to `calc(2em) hanging` besides.
   IT IS THE SAME WALK, which is the point: §10.8's nesting, comma arities and `<calc-value>` productions are
   answered once and the type gate is simply not applied, so there is no second parser to drift. */
bool css_math_is_lone_function(const char *text, size_t len);

/* THE RUNG BETWEEN THE TWO ABOVE, and §10.9's own word for it: is `text` one math function that is VALID —
   "A math function resolves to <number>, <length>, <angle>, <time>, <frequency>, <resolution>, <flex>, or
   <percentage> according to which of those productions its type matches ... If it can't match any of these,
   the math function is INVALID", with that rule's own predecessor in front of it ("if the type is failure,
   the math function is invalid"). FALSE for `calc(1px + 1s)` and for `calc(50% * 50%)`, whose type is
   «["percent" → 2]» and names no production at all; TRUE for every math function §10.9 resolves, whatever
   it resolves TO.
   IT IS THE QUESTION A CALLER HAS WHEN IT IS DECIDING WHOSE MISTAKE A VALUE IS. `css_math_matches` answers
   false for an authoring mistake AND for a math function the property does not admit, and
   `css_math_is_lone_function` answers true for both; only this one tells an author who wrote something §10.9
   refuses from an engine that was handed a valid math function and asked the wrong production of it. That is
   what a DCHECK about a PRODUCER has to be gated on — CLAUDE.md's rule that an assert may stand only on a
   value this codebase computed, over a value whose bytes a page wrote.
   NO PRODUCTION IS NAMED, so §10.9.1's calculation context is the one whose percentages resolve against
   nothing — §10.9's own "Otherwise" arm, and the only honest choice for a caller holding no grammar. A
   caller that knows the position asks `css_math_matches` for it. */
bool css_math_is_valid_function(const char *text, size_t len);

/* §10.10.1's "if root is a dimension that is not expressed in its canonical unit, and there is enough
   information available to convert it to the canonical unit, do so" — asked of the CALLER, because WHICH
   number a dimension is worth is a fact about the caller's context and not about §10's arithmetic. The pattern
   is core/css/css_length.h's `CssFontMetrics`, and the reason is the same one that header gives.
   IT IS ASKED FOR ONE FAMILY ONLY. §7's angles, times, frequencies and resolutions are exact ratios to their
   canonical units and are converted in this file through core/css/css_dimension.h, whose own header states the
   split and why: "§6's `<length>` is the one family whose absolutization needs a REALM". So what is left to
   ask is §6's `<length>`, and it is asked because an `em` is the computed `font-size` of the element the unit
   is used on inside a cascade and the INITIAL `font-size` inside a media query (css-values-4 §6.1.1's own last
   clause), and neither answer belongs to §10.
   IT NEVER RETURNS A STAND-IN. A resolver handed a unit it cannot absolutize CRASHES with ITS OWN message,
   naming the component that is missing FROM ITS OWN SIDE — a `sizes` attribute's `dvh` is core/css/
   media_query.c's table and a computed `border-width`'s `dvh` is core/frame/viewport.c's viewport families,
   and this file can name neither. It is called only for a unit this file has already decided is one of §6's,
   so there is no "not a length" answer for it to give.
   `realm` is required only by §10.3's `line-width` <rounding-strategy>, which snaps against a device pixel;
   every other production leaves it untouched, and the crash for an absent one stands where it is needed. */
typedef struct {
    CssPx     (*length_px)(void *ctx, double n, const char *unit, size_t unit_len);
    void       *ctx;
    JSContext  *realm;
} CssMathResolver;

/* WHAT A MATH FUNCTION SIMPLIFIES TO — §10.10.1's residue, which for every function CSS admits is a Sum of at
   most two terms (see the header). `num` is the non-percentage term in §5.4.1's canonical unit for `type`,
   carrying the environment facts it derives from; `pct` is the surviving `<percentage>` term as a number of
   percent, which §10.11 leaves unresolved because the basis is a used value.
   `pct_term` IS A POSITIVE STATEMENT AND NOT A ZERO TEST, for §10.10.1's own stated reason: "Zero-valued terms
   cannot be simply removed from a Sum; they can only be combined with other values that have identical units.
   (This is because the mere presence of a unit, even with a zero value, can sometimes imply a change in
   behavior.)" So `calc(100% - 100% + 1px)` answers pct 0 WITH a percentage term, which is exactly the
   `calc(0% + 1px)` §10.11 says it computes to, and a caller that read `pct != 0` instead would call it `1px`. */
typedef struct {
    lxb_css_math_type_t        type;
    CssPx              num;
    double             pct;
    bool               pct_term;
    /* Non-NULL where §10.10.1 stops at an operator node it cannot reduce yet, because an operand still carries
       a percentage the used-value basis resolves (`min(320px, 100% - 568px)`): the value IS that calculation
       tree, and `num`, `pct` and `pct_term` are unused. Interned in the resolver's realm, which owns it for the
       realm's lifetime, so copies share it. */
    const CssMathTree *tree;
} CssMathValue;

/* §10.10 "Internal Representation" + §10.10.1 "Simplification" + §10.9.2's top-level censoring, over the text
   of one math function. A function whose simplification stops above the pair answers its calculation tree in
   `tree`, owned by `res->realm`. TRUE with `*out` written when the function is valid AND its type matches
   `want`.
   FALSE — writing nothing — for text that is not a math function, for one whose type is failure, and for one
   that resolves to a different production; all three are "this value does not match this grammar", which is
   the answer a page's own invalid declaration deserves and is never a crash.
   It crashes for a valid math function whose leaves need a capability nothing in this engine has (css-grid-2
   §7.2.4's `fr`), because that is an unbuilt mechanism rather than an authoring mistake.
   §10.12 "Range Checking" IS THE CALLER'S: "The clamping/rounding behavior of numeric functions is, for math
   functions, only performed on the results of a top-level calculation" — and the range is the PROPERTY's
   (`width` is [0,∞], `opacity` is [0,1]), which this component does not know. §10.9.2's context-free half is
   done here: NaN "is censored into a zero value" and a signed zero "does not escape a top-level calculation".
   An infinity is returned AS an infinity, for the caller's §10.12 step to clamp. */
bool css_math_eval(const char *text, size_t len, const CssMathResolver *res,
                   CssMathProduction want, CssMathValue *out);

/* §10.11 "Computed Value": "The calculation tree is again simplified at used value time; with used value time
   information, a math function always simplifies down to a single numeric value." Every percentage leaf of
   `tree` is resolved against `basis` (§10.10.1's first step: "If root is a percentage that will be resolved
   against another value, and there is enough information available to resolve it, do so"), every operator
   node then runs, and §10.9.2's top-level censoring applies. §10.12's range clamp is the caller's. */
CssPx css_math_tree_resolve(const CssMathTree *tree, CssPx basis);

/* §10.13 "Serialization"'s serialize a math function over `tree`, as a computed value: the root's function
   name, or `calc(` for a calc-operator root, around its children serialized by "serialize a calculation tree".
   OWNED. */
char *css_math_tree_serialize(const CssMathTree *tree);

/* §10.13 "Serialization"'s serialize a math function over the specified value of `text`, one math function
   valid as `want`: §10.10.1 simplified with what is known before computed-value time, so §6.2's absolute
   units are in px and every other `<length>` unit keeps its own term (`calc(1em + 2px + 3em)` is
   `calc(4em + 2px)`). OWNED; NULL where `text` is not such a function. */
char *css_math_specified_serialize(const char *text, size_t len, CssMathProduction want);

/* The union of the environment facts `tree`'s leaves carry. */
CssEnvSet css_math_tree_env(const CssMathTree *tree);

/* The per-realm table that owns every interned calculation tree, declared once per agent. */
void css_math_init(JSContext *ctx);
void css_math_free(void);

#endif
