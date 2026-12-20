#include "core/css/css_property_syntax.h"

#include "check.h"
#include "core/css/css_syntax_match.h"
#include "core/css/css_at_rule_prelude.h"
#include "test_forced_selftest.h"

/* CSS Properties and Values API 1 §3's `@property` GRAMMARS — its `<custom-property-name>#` prelude, its two
 * descriptors that have a grammar of their own, and §5.4's consume-a-syntax-definition that §3.1's validity is
 * stated by reference to.
 *
 * IT IS PURE C AND IT READS NO CSSOM MEMBER, and that is a rule and not a convenience: §6.1's four attributes
 * are IDL getters, and a getter is page-observable code that must run on the trampolined chain as a flow — a C
 * activation has no flow base under it, so a loop in a getter body would drive to completion instead of
 * parking. `JS_GetPropertyInternal` refuses one outright. So the two halves of this interface are tested from
 * the two places that can see them: the GRAMMARS here, where the parsing risk actually is and where one fixture
 * exercises one contract; and the four ATTRIBUTES from the fixture document's own JavaScript, where every other
 * page read in this engine happens (see `/api/cssprop` in HTML_CSS above and the two probe rows over it). */
static void css_property_grammar_selftest(void)
{
    static const struct { const char *s; bool valid, universal; const char *why; } SYNTAX[] = {
        { "*", true, true, "§5.4.2 step 3: a lone `*` IS the universal syntax definition" },
        { " * ", true, true, "§5.4.2 step 1 strips ASCII whitespace before step 3 measures the length" },
        { "", false, false, "§5.4.2 step 2: a zero-length string is failure" },
        { "   ", false, false, "and so is one that is nothing but the whitespace step 1 strips" },
        { "<length>", true, false, "§5.1 names `<length>`, so §5.4.4 returns it" },
        { " <color># ", true, false,
          "§5.2's `#` follows the name immediately; the whitespace around the whole string is step 1's" },
        { "<length> | <percentage>", true, false, "§5.3's combinator, with §5.4.2 step 6's whitespace" },
        { "<length>|auto", true, false, "and with none — the whitespace is `as much as possible`, not required" },
        { "big | bigger | BIGGER", true, false,
          "§5.1's ident arm is codepoint-wise, so three spellings are three components and not one" },
        { "I\\ dent|none", true, false,
          "§5.4.3's `\\` arm: an escaped space is part of the ident sequence, which is what makes "
          "css/css-properties-values-api/at-property-cssom.html's `--escape-syntax` a valid rule" },
        { "<LENGTH>", false, false,
          "§5.4.4 asks whether what it BUILT is a supported syntax component name and §5.1 spells all fifteen "
          "in lower case — neither section folds case, and §5.1's own note says `<custom-ident>`s are compared "
          "codepoint-wise" },
        { "<bogus>", false, false, "a data type name outside §5.1's fifteen is §5.4.4's `otherwise return failure`" },
        { "<length", false, false, "§5.4.4 runs to EOF without a `>`, which its `anything else` arm refuses" },
        { "inherit", false, false,
          "§5.4.3: `if component's name does not parse as a <custom-ident>, return failure`, and CSS Values "
          "§4.2 excludes the CSS-wide keywords in all ASCII case permutations" },
        { "DEFAULT", false, false, "§4.2 excludes the reserved `default` the same way, case included" },
        { "<transform-list>+", false, false,
          "§5.2: `any syntax component name EXCEPT pre-multiplied data type names may be immediately followed "
          "by a multiplier`, so §5.4.3 returns before the `+` and §5.4.2 step 7 meets it" },
        { "<transform-list>", true, false, "the same name unmultiplied is a component like any other" },
        { "* | <length>", false, false,
          "§5.1's note: `*` may not be combined with anything else — it is not a syntax component, so step 5 "
          "refuses it" },
        { "<length> <percentage>", false, false, "juxtaposition is not §5.3's combinator" },
        { "<length> |", false, false, "a trailing combinator leaves step 5 with nothing to consume" },
    };
    static const struct { const char *s; const char *want; const char *why; } SYN_DESC[] = {
        { "\"<length>\"", "<length>", "§3.1's `Value: <string>` denotes the string's own VALUE, unquoted" },
        { "\" <color># \"", " <color># ",
          "§6.1's `exactly as specified` keeps the spaces INSIDE the string — §5.4.2's strip is for the "
          "validity question alone, which is why css/css-properties-values-api/at-property-cssom.html reads "
          "`--valid-whitespace`'s syntax back with them" },
        { "\"I\\\\ dent|none\"", "I\\ dent|none", "the tokenizer unescapes the string, so `\\\\` is one backslash" },
        { "<length>", NULL, "an unquoted value is not a `<string>` and the descriptor is ignored" },
        { "\"a\" \"b\"", NULL, "`Value: <string>` is ONE value, so a second token matches no grammar" },
        { "", NULL, "and a descriptor with no value at all matches none either" },
    };
    static const struct { const char *s; bool ok, want; const char *why; } INHERITS[] = {
        { "true", true, true, "§3.2's `Value: true | false`" },
        { "FALSE", true, false, "a CSS keyword is ASCII case-insensitive" },
        { "1", false, false, "and nothing else is one of the two" },
        { "true false", false, false, "one value, so a second token matches no grammar" },
    };
    static const struct { const char *s; bool ok; unsigned n; const char *why; } NAMES[] = {
        { "--a", true, 1, "CSS Variables §2: a `<custom-property-name>` is a `<dashed-ident>`" },
        { "--switch-position", true, 1, "the shape a shipping site actually declares" },
        { " --a , --b , --c ", true, 3, "§3's `#` multiplier, whose commas may carry whitespace" },
        { "--", false, 0, "§2 reserves `--` itself, so it is not a custom property name" },
        { "a", false, 0, "an ident with no dashes is not a `<dashed-ident>`" },
        { "-a", false, 0, "and neither is one with a single dash" },
        { "--a,", false, 0, "`#` has no zero-length arm, so a trailing comma matches nothing" },
        { "", false, 0, "and neither does an empty prelude — `<custom-property-name>` is REQUIRED" },
        { "--a --b", false, 0, "the multiplier is comma-separated; juxtaposition is not it" },
    };
    /* THE COMPONENTS THEMSELVES, which are what §3.3 consumes. The table above only asks whether a string is a
       syntax definition; this one asks what definition it is, because a parse that dropped a component or lost
       a multiplier answers both of those questions identically and only diverges at the value match. */
    static const struct { const char *s; size_t n; const char *first; CssSyntaxMultiplier mult;
                          const char *why; } SHAPE[] = {
        { "<length>", 1, "<length>", CSS_SYNTAX_MULT_NONE, "§5.4.2 step 5 runs once for a lone component" },
        { "<length> | <percentage> | auto", 3, "<length>", CSS_SYNTAX_MULT_NONE,
          "§5.3: `syntax strings may use U+007C VERTICAL LINE (|) to provide multiple syntax component names. "
          "Such syntax strings will result in a syntax definition with multiple syntax components`" },
        { "<color>#", 1, "<color>", CSS_SYNTAX_MULT_COMMA, "§5.2's `#` indicates a comma-separated list" },
        { "<length>+", 1, "<length>", CSS_SYNTAX_MULT_SPACE, "§5.2's `+` indicates a space-separated list" },
        { "I\\ dent|none", 2, "I dent", CSS_SYNTAX_MULT_NONE,
          "§5.4.3's ident arm appends the UNESCAPED code point, so the component's name is the six-code-point "
          "`I dent` and that is what §5.1's codepoint-wise comparison is against" },
        { "<transform-list>", 1, "<transform-list>", CSS_SYNTAX_MULT_NONE,
          "§5.4.3 returns a pre-multiplied component BEFORE the multiplier is looked for, so its own `+` lives "
          "in the NAME and never in this field" },
    };
    /* §3.3's cross-descriptor condition, which is a VALUE parse: `if specified, the value of the initial-value
       descriptor must successfully parse according to the rule's syntax descriptor`, and §4.1 makes the
       non-universal arm `according to syntax definition`. Every row is one type grammar or one multiplier. */
    static const struct { const char *s, *v; bool want; const char *why; } MATCH[] = {
        { "<percentage>", "0", false,
          "CSS Values §5.5: a percentage is `a number immediately followed by a percent sign %`, which is the "
          "`<percentage-token>` production — a bare `0` is a `<number-token>`. This is developer.mozilla.org's "
          "own `@property --switch-position{syntax:\"<percentage>\";inherits:false;initial-value:0}`, whose "
          "`initialValue` must therefore be null" },
        { "<percentage>", "0%", true, "and the same rule written with the sign parses" },
        { "<length>", "0", true,
          "CSS Values §6: `for zero lengths the unit identifier is optional (i.e. can be syntactically "
          "represented as the <number> 0)`" },
        { "<length>", "1", false, "which is the ZERO alone — a unitless non-zero is a `<number>`" },
        { "<length>", "0px", true, "at-property-cssom.html's `--valid-reverse` initial value" },
        { "<length>", "2em", true,
          "§6.1.1's font-relative units are `<length>`s whether or not this engine can absolutize one — a "
          "grammar that refused them would report an unbuilt component as an author's mistake" },
        { "<length>", "50%", false, "a `<percentage>` is a sibling production of §6's, never a `<length>`" },
        { "<length>", "10deg", false, "and so is §7.1's `<angle>`" },
        { "<length>", "1px 2px", false, "an unmultiplied component is ONE component value and nothing after it" },
        { "<length-percentage>", "50%", true,
          "§5.1: `any valid <length> or <percentage> value`" },
        { "<length-percentage>", "calc(100% - 20px)", true,
          "§5.1's THIRD clause for this name, which is the reason `<length>` and `<length-percentage>` are two "
          "supported names rather than one with an OR behind it: `any valid <calc()> expression combining "
          "<length> and <percentage> components`. It is the row that fails whenever §10.9's last rule is read "
          "through CSS Typed OM 1 §4.3.2's percent-hint-must-be-null bullet — the bullet for a context that "
          "mixes no percentages — because this value's type is «[\"length\" → 1]» with a hint of \"length\" and "
          "there is no reading of that bullet under which it matches. Every other row in this table types with "
          "a NULL hint, so none of them can see it, and the `<image>` row far below saw it only as a gradient "
          "refusing a colour stop" },
        { "<number>", "1.5", true, "CSS Values §5.3's `<number-token>`" },
        { "<integer>", "-3", true,
          "CSS Values §5.2: `the first digit of an integer may be immediately preceded by - or + to indicate "
          "the integer's sign`" },
        { "<integer>", "1.5", false,
          "§5.2's integer is `a subset of the <number-token> production` — CSS Syntax §4.3.13 sets type to "
          "`number` at its fraction step" },
        { "<integer>", "1e3", false, "and at its exponent step, which is the same sentence of §4.3.13" },
        { "<angle>", "0.25turn", true, "CSS Values §7.1 names `turn`: `there is 1 turn in a full circle`" },
        { "<angle>", "0", false,
          "§7.1's note: the legacy bare-0 spelling `is not true in general, however, and will not occur in "
          "future uses of the <angle> type`" },
        { "<time>", "200ms", true, "CSS Values §7.2's two identifiers" },
        { "<time>", "200MS", true, "a CSS unit identifier is ASCII case-insensitive" },
        { "<resolution>", "2x", true, "CSS Values §7.4 lists `x` beside `dppx` with the same definition" },
        { "<resolution>", "-2dppx", false,
          "§7.4: `the allowed range of <resolution> values always excludes negative values`, and §5.1: `if the "
          "value is outside the allowed range ... the declaration is invalid and must be ignored`" },
        { "<string>", "\"hi\"", true, "CSS Values §4.4's `<string-token>`" },
        { "<string>", "hi", false, "an unquoted ident is not one" },
        { "<custom-ident>", "foo", true, "CSS Values §4.2's production" },
        { "<custom-ident>", "inherit", false,
          "§4.2: `the CSS-wide keywords are not valid <custom-ident>s`" },
        { "<custom-ident>", "DEFAULT", false,
          "§4.2 reserves `default` too, `excluded in all ASCII case permutations`" },
        { "<color>", "red", true, "CSS Color 4's named colours" },
        { "<color>", "rgb(1, 2, 3)", true,
          "a functional notation is ONE component value, commas included — CSS Syntax §5.5.8 consumes a "
          "function whole, so this is not a two-item list that `<color>` unmultiplied would refuse" },
        { "<color>", "notacolour", false, "and an ident that names no colour is not one" },
        { "<color> | none", "none", true,
          "§5.3: `the syntax components are matched in the order specified`, so the second one is asked" },
        { "<color> | none", "nope", false, "and when neither matches, the definition does not" },
        { "red | <color>", "red", true,
          "§5.3's own note: `given the syntax string \"red | <color>\", matching the value red against it will "
          "parse as an identifier`" },
        { "big | bigger", "BIGGER", false,
          "§5.1's note: `specifying an ident like Red means that the precise value Red is accepted; red, RED, "
          "and any other casing variants are not matched by this`" },
        { " <color># ", "red, blue", true,
          "§5.2's `#`, over at-property-cssom.html's `--valid-whitespace`; §5.4.2 step 1 stripped the spaces "
          "around the syntax string before the component was read" },
        { "<color>#", "red", true, "a comma-separated list of one is a list" },
        { "<color>#", "red,", false, "a separator with nothing after it is not a shorter one" },
        { "<color>#", "red blue", false, "and juxtaposition is `+`'s separator, not `#`'s" },
        { "<length>+", "1px 2px 3px", true, "§5.2's `+`" },
        { "<length>+", "1px, 2px", false, "whose separator is whitespace and not the comma" },
        { "I\\ dent|none", "I\\ dent", true,
          "at-property-cssom.html's `--escape-syntax`: both sides are UNESCAPED before they are compared, so "
          "the value's ident token and the component's name are the same six code points" },
        { "I\\ dent|none", "I dent", false,
          "and the same six code points written WITHOUT the escape are two ident tokens with whitespace "
          "between them, which is two component values and matches no unmultiplied component" },
        { "<url>", "url(a.png)", true,
          "CSS Values §4.5: the unquoted spelling `is specially-parsed as a <url-token>`, which is `<url()>`'s "
          "second arm" },
        { "<url>", "url(\"a.png\")", true, "and `url( <string> <url-modifier>* )` is its first" },
        { "<url>", "src(\"a.png\")", true, "§4.5's `<url> = <url()> | <src()>`" },
        { "<url>", "\"a.png\"", false,
          "§4.5's bare-string spelling belongs to `SOME CSS contexts (such as @import)` and is not the `<url>` "
          "production itself" },
        /* §5.1's `<image>`, WHICH IS THE ONE GROUP HERE WHOSE POINT IS REACHABILITY RATHER THAN GRAMMAR.
           Its matcher forwards to core/css/css_image.c, and until these rows existed nothing in this fixture
           reached that component at all — so a smoke could report every stage green while the gradient
           grammar had never been asked one question, which is exactly what a run measured at `_switches` 0
           did report.
           THE OBSERVATION THAT RETIRES THAT DOUBT IS ALREADY IN THE STREAM AND NEEDS NO NEW COUNTER. This
           selftest runs from main BEFORE engine_run, so ANY `@H` line in a log is evidence that every row
           below answered — including a run that never dispatched a flow, which is the `_switches` 0 state
           engine/build.mjs keys its before-any-dispatch arm on. There is nothing to add and nothing to
           remember: the witness is the table that is printed anyway.
           EVERY VALUE IS A LITERAL, which is the whole of why this channel works rather than a page. A
           witness composed from anything this engine computed can itself become unknown, and then the more
           successfully the solver does its job the less the witness speaks. Nothing here is computed. */
        { "<image>", "url(a.png)", true,
          "css-images-3 §2 \"Image Values: the <image> type\"'s `<image> = <url> | <gradient>`, whose first arm "
          "is the same `<url>` the rows above ask for — the level §5.1's own row links, which is why one "
          "component answers this and css-backgrounds-3 both" },
        { "<image>", "linear-gradient(red 0% 50%, blue)", true,
          "css-images-4 §3.5.1 \"Color Stop Lists\"'s `<color-stop-length> = <length-percentage>{1,2}`. The "
          "second position is the DOUBLE-POSITION stop, whose meaning that section states rather than leaving "
          "to a renderer: \"A color stop with two positions is equivalent to specifying two color stops with "
          "the same color, one for each position.\" Level 3's §3.4.1 admits ONE, so a component built to that "
          "level DROPS this declaration — silently, since a dropped `background` reads as an undeclared one" },
        { "<image>", "linear-gradient(red 0% 50% 75%, blue)", false,
          "and `{1,2}` has no third arm. A group that asked only the true case above would pass against a "
          "stop list accepting any number of positions, which is a different grammar agreeing on one input" },
        { "<image>", "linear-gradient(red 10deg, blue)", false,
          "§3.5.1's LINEAR positions are `<length-percentage>`s and css-values-4 §7.1's `<angle>` is a sibling "
          "production of §6's — this is the row that fails if the linear family is handed the ANGULAR position "
          "type, and every other linear row here would still pass" },
        { "<image>", "conic-gradient(red, blue)", true,
          "css-images-4 §3.3.1 \"conic-gradient() Syntax\", whose whole prefix is optional, over the two stops "
          "`<angular-color-stop-list>` requires. A notation this component has no arm for CRASHES rather than "
          "answering false, so a missing family is loud here and a wrong one is caught by the rows below" },
        { "<image>", "conic-gradient(from 45deg at 25% 75%, red, blue)", true,
          "§3.3.1's `[ [ from [ <angle> | <zero> ] ]? [ at <position> ]? ]` with BOTH optional terms present — "
          "they are a SEQUENCE there and not a `||`, which is the one place this prefix differs in shape from "
          "the radial one it otherwise resembles, and a row carrying only one of them cannot see that" },
        { "<image>", "conic-gradient(red 0, blue)", true,
          "§3.3.1's `<zero>` arm, whose sentence reads \"The unit identifier may be omitted if the <angle> is "
          "zero.\" It is a production beside `<angle>` rather than a widening of the unit set, which is "
          "css-values-4 §7.1's own note: \"for legacy reasons, some uses of <angle> allow a bare 0 to mean "
          "0deg. This is not true in general\"" },
        { "<image>", "conic-gradient(red 0deg 90deg, blue)", true,
          "§3.5.1's `<color-stop-angle> = [ <angle-percentage> | <zero> ]{1,2}` — the double position in the "
          "ANGULAR family, which is the same `{1,2}` as the linear row above and is why ONE implementation "
          "answers both: that section's note calls the two lists \"exactly identical in structure, they just "
          "differ on whether they accept\" lengths or angles" },
        { "<image>", "conic-gradient(red 10px, blue)", false,
          "and the mirror of the linear row: a `<length>` is no `<angle-percentage>` and no `<zero>`, so this "
          "is what fails if the conic family is handed the LINEAR position type" },
        { "<image>", "conic-gradient(red calc(25% + 10deg), blue)", true,
          "css-values-4 §5.6's `<angle-percentage> = [ <angle> | <percentage> ]`, whose percentage resolves "
          "against an angle base. `calc(25% + 10deg)` matches the FIRST disjunct and not neither: CSS Typed "
          "OM 1 §4.3.2 makes matching CONTEXT-RELATIVE, so a percent hint of \"angle\" matches `<angle>` in a "
          "position that resolves percentages against one. What the row witnesses is the other half of that "
          "sentence — a component that asks `<angle>` ALONE names a context resolving percentages against "
          "nothing, §10.9's `<percentage>` terminal then types the `25%` as \"percent\", and percent+angle "
          "has no consistent hint, so the CALCULATION's type is §4.3.2's FAILURE. IT HAS FIRED TWICE AND FOR "
          "TWO DIFFERENT REASONS, both kept because each is a reading a maintainer re-derives: first while "
          "that failure was a refusal by the WALK rather than a type, which made `css_math_is_lone_function` "
          "answer that these bytes are not a math function at all; then while §10.9's validity was asked a "
          "SECOND time under the production gate, over the eight productions §10.9's last rule names, matched "
          "through §4.3.2's percent-hint-must-be-null bullet — so the hinted type this row exists to produce "
          "matched none of them and `css_math_matches` answered false for the value it had just typed "
          "correctly. The `<length-percentage>` row far above is the witness for that one at the layer that "
          "names the production; this row is the witness for the ROUTE, and a defect in either reads here as "
          "a gradient refusing a colour stop" },
        { "<image>", "linear-gradient(in oklch, red, blue)", true,
          "css-images-4 §3.2.1 \"Adding <color-interpolation-method>\" hangs CSS Color 4 §13.3 \"Color Space "
          "for Interpolation\"'s production off the LINEAR and RADIAL families and not only the conic one, and "
          "its `||` makes the method a complete prefix on its own" },
        { "<image>", "linear-gradient(to right in oklch, red, blue)", true,
          "and `||` is one-or-more IN ANY ORDER, so the method is tried at BOTH ends of the group — a group "
          "whose method always led would leave the trailing arm unasked" },
        { "<image>", "radial-gradient(in oklab, red, blue)", true,
          "§3.2.1 by its own title is written over the radial family too, and `oklab` is one of §13.3's "
          "`<rectangular-color-space>`s" },
        { "<image>", "linear-gradient(in hsl longer hue, red, blue)", true,
          "§13.3's `<hue-interpolation-method>`, which is TWO components because the literal `hue` sits INSIDE "
          "the production rather than after it" },
        { "<image>", "linear-gradient(in oklab longer hue, red, blue)", false,
          "and it is POLAR-ONLY — `oklab` is rectangular, so the method ends at the space and leaves two "
          "components no arm of §3.1's grammar admits" },
        { "<image>", "linear-gradient(red)", true,
          "§3.5.1's `<color-stop-list> = <linear-color-stop> , [ <linear-color-hint>? , <linear-color-stop> ]#?` "
          "admits one stop: css-values-4 §2.1 \"Component Value Types\" omits a grammar comma when all items following it are "
          "omitted, and Chrome 155 accepts `linear-gradient(red)`" },
        { "<image>", "notanimage(red, blue)", false,
          "THE NEGATIVE CONTROL FOR THE WHOLE GROUP. Every row above asserts something about a gradient "
          "grammar, and all of them would still pass against a matcher that answered true for any functional "
          "notation at all — this is the one that would not" },
        /* css-transforms-1 §7.1 "2D Transform Functions", one argument production per function. */
        { "<transform-function>", "rotate(45deg)", true, "§7.1's `rotate( [ <angle> | <zero> ] )`" },
        { "<transform-function>", "translate(10px, 50%)", true,
          "`translate( <length-percentage> , <length-percentage>? )`, a percentage left unresolved" },
        { "<transform-function>", "translateX(calc(1em + 10%))", true,
          "a math function is asked its css-values-4 §10.9 type and not evaluated, so no realm is needed" },
        { "<transform-function>", "matrix(1, 0, 0, 1, 0, 0)", true, "`matrix( <number>#{6} )`" },
        { "<transform-function>", "skew(0)", true, "§7's `<zero>` legacy arm for an angle" },
        { "<transform-function>", "rotate(2)", false, "a non-zero number is no angle" },
        { "<transform-function>", "translate(red)", false, "`red` is no `<length-percentage>`" },
        { "<transform-function>", "matrix(1, 0, 0, 1, 0)", false, "`#{6}` is exactly six" },
        { "<transform-function>", "rotate(45deg) scale(2)", false,
          "a component matches ONE component value, so two functions are a `<transform-list>` and not this" },
        { "<transform-list>", "rotate(45deg) scale(2)", true, "§5.1's pre-multiplied `<transform-function>+`" },
        { "<transform-function>", "spin(45deg)", false,
          "THE NEGATIVE CONTROL: a function no transforms level names is invalid, not a crash" },
        /* css-transforms-2 §12.2 "3D Transform Functions" and §12.1's percentage scales. */
        { "<transform-function>", "translateZ(10px)", true, "`translateZ( <length> )`" },
        { "<transform-function>", "translate3d(1px, 50%, 2px)", true,
          "`translate3d( <length-percentage> , <length-percentage> , <length> )`" },
        { "<transform-function>", "translate3d(1px, 2px, 50%)", false, "the third argument is a `<length>`" },
        { "<transform-function>", "matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)", true,
          "`matrix3d( <number>#{16} )`" },
        { "<transform-function>", "matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0)", false,
          "`#{16}` is exactly sixteen" },
        { "<transform-function>", "rotate3d(1, 0, 0, 45deg)", true,
          "three numbers and an angle, two productions in one function" },
        { "<transform-function>", "rotate3d(1, 0, 0, 1)", false, "the fourth argument is an angle" },
        { "<transform-function>", "rotateX(0)", true, "§12.2's `<zero>` behaves as 0deg" },
        { "<transform-function>", "scale3d(50%, 1, 2)", true, "`[ <number> | <percentage> ]#{3}`" },
        { "<transform-function>", "scale(150%)", true, "§12.1's scale accepts a percentage" },
        { "<transform-function>", "perspective(none)", true, "`perspective( [ <length [0,∞]> | none ] )`" },
        { "<transform-function>", "perspective(100px)", true, "a non-negative `<length>`" },
        { "<transform-function>", "perspective(-1px)", false, "`[0,∞]` refuses a negative literal" },
        { "<transform-function>", "perspective(50%)", false, "a percentage is no `<length>`" },
    };
    unsigned i;

    for (i = 0; i < sizeof(SYNTAX) / sizeof(SYNTAX[0]); i++) {
        /* Pre-seeded with the WRONG answer and a sentinel count, so a refused parse that still wrote shows. */
        CssSyntaxDefinition def = { NULL, 99, SYNTAX[i].valid ? !SYNTAX[i].universal : true };
        bool got = css_property_syntax_definition(SYNTAX[i].s, strlen(SYNTAX[i].s), &def);

        CHECK(got == SYNTAX[i].valid, SYNTAX[i].why);
        CHECK(!got || def.universal == SYNTAX[i].universal, SYNTAX[i].why);
        /* §5.4.1's two outcomes are DISJOINT: the universal definition "accepts any valid token stream" and
           carries no components, and every other definition is a non-empty list of them. A refused string is
           neither and must leave nothing allocated — the entry's own contract, asserted rather than trusted. */
        CHECK(!got || (def.universal ? def.n == 0 : def.n > 0), SYNTAX[i].why);
        CHECK(got || (def.v == NULL && def.n == 0),
              "a refused syntax string left a partly-built definition allocated");
        css_syntax_definition_free(&def);
    }
    for (i = 0; i < sizeof(SHAPE) / sizeof(SHAPE[0]); i++) {
        CssSyntaxDefinition def = { NULL, 0, true };
        bool got = css_property_syntax_definition(SHAPE[i].s, strlen(SHAPE[i].s), &def);

        CHECK(got && !def.universal && def.n == SHAPE[i].n, SHAPE[i].why);
        CHECK(strcmp(def.v[0].name, SHAPE[i].first) == 0, SHAPE[i].why);
        CHECK(def.v[0].multiplier == SHAPE[i].mult, SHAPE[i].why);
        css_syntax_definition_free(&def);
    }
    for (i = 0; i < sizeof(MATCH) / sizeof(MATCH[0]); i++) {
        CssSyntaxDefinition def = { NULL, 0, true };
        bool got = css_property_syntax_definition(MATCH[i].s, strlen(MATCH[i].s), &def);

        CHECK(got && !def.universal,
              "a match case names a syntax string that is not a non-universal syntax definition");
        CHECK(css_property_syntax_matches(&def, MATCH[i].v, strlen(MATCH[i].v)) == MATCH[i].want, MATCH[i].why);
        css_syntax_definition_free(&def);
    }
    for (i = 0; i < sizeof(SYN_DESC) / sizeof(SYN_DESC[0]); i++) {
        char *got = css_property_descriptor_syntax(SYN_DESC[i].s, strlen(SYN_DESC[i].s));

        CHECK(!SYN_DESC[i].want == !got, SYN_DESC[i].why);
        CHECK(!got || strcmp(got, SYN_DESC[i].want) == 0, SYN_DESC[i].why);
        free(got);
    }
    for (i = 0; i < sizeof(INHERITS) / sizeof(INHERITS[0]); i++) {
        bool flag = !INHERITS[i].want;   /* the WRONG answer, so a refused descriptor that still wrote shows */
        bool ok = css_property_descriptor_inherits(INHERITS[i].s, strlen(INHERITS[i].s), &flag);

        CHECK(ok == INHERITS[i].ok, INHERITS[i].why);
        CHECK(flag == (INHERITS[i].ok ? INHERITS[i].want : !INHERITS[i].want), INHERITS[i].why);
    }
    for (i = 0; i < sizeof(NAMES) / sizeof(NAMES[0]); i++) {
        CssPropertyNames got = { NULL, 0 };
        bool ok = css_prelude_property_names(NAMES[i].s, strlen(NAMES[i].s), &got);

        CHECK(ok == NAMES[i].ok, NAMES[i].why);
        CHECK(!ok || got.n == NAMES[i].n, NAMES[i].why);
        /* A false answer allocates NOTHING, which is the entry's own contract and the one thing a leak here
           would be. Freeing an untouched list is a no-op, so this asserts it rather than relying on it. */
        CHECK(ok || (got.v == NULL && got.n == 0),
              "a refused `<custom-property-name>#` prelude left a list allocated");
        css_property_names_free(&got);
    }
}

TF_SELFTEST(css_property_grammar_selftest);
