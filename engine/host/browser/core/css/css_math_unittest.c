#include "core/css/css_math.h"

#include "check.h"
#include "test_forced_selftest.h"

/* THE FIXTURE'S §6 UNIT TABLE, which is the ONE question core/css/css_math.h asks its caller. `px` is 1, `em`
   is a declared 16, and `vw` is a hundredth of a 1280-pixel initial containing block CARRYING that rectangle's
   environment fact.
   THE REALM IS A SENTINEL ADDRESS. `css_px_env` requires one because the mint at the JS boundary needs to know
   WHICH viewport, and `css_px_combine` only ever compares two of them for identity — nothing on the path under
   test dereferences one — so a token address exercises the union exactly as a real realm would, and the day
   something does dereference it this fixture is where it says so. */
static int css_math_fixture_realm_token;

static CssPx css_math_fixture_length(void *ctx, double n, const char *unit, size_t unit_len)
{
    JSContext *realm = (JSContext *)(void *)&css_math_fixture_realm_token;

    (void)ctx;
    if (unit_len == 2 && memcmp(unit, "px", 2) == 0) return css_px(n);
    if (unit_len == 2 && memcmp(unit, "em", 2) == 0) return css_px(n * 16.0);
    if (unit_len == 2 && memcmp(unit, "vw", 2) == 0)
        return css_px_env(CSS_ENV_ICB_WIDTH, realm, n * 1280.0 / 100.0);
    CHECK_FAIL("this fixture's `<length>` resolver was asked for a unit it does not model — the rows below name "
               "only `px`, `em` and `vw`, so a fourth one is a row that was added without its answer");
    return css_px(0.0);
}

static bool css_math_close(double got, double want)
{
    double d = got - want;

    return (d < 0.0 ? -d : d) < 1e-9;
}

static void css_math_selftest(void)
{
    /* §10.9's LAST RULE, asked with no resolver at all: does this math function resolve to this production? */
    static const struct { const char *v; lxb_css_math_production_t want; bool match; const char *why; } TYPE[] = {
        { "calc(100vw - 20px)", LXB_CSS_MATH_PRODUCTION_LENGTH, true,
          "CSS Typed OM 1 §4.3.2's add-two-types over «[\"length\" → 1]» and itself, which is the whole of why "
          "mixing viewport and absolute units in one sum is legal" },
        { "calc(100vw * 20px)", LXB_CSS_MATH_PRODUCTION_LENGTH, false,
          "§10.9's note: multiplication is NOT limited any more, so this is a valid sub-expression of type "
          "«[\"length\" → 2]» — and §10.9's last rule refuses it because that matches no production a math "
          "function can resolve to. A units-must-match check would call it invalid for the wrong reason and a "
          "units-are-all-lengths check would accept it" },
        { "calc(1px + 1s)", LXB_CSS_MATH_PRODUCTION_LENGTH, false,
          "§10.9's own worked note: `calc(5px - 5px + 10s)` is invalid `due to the attempt to add a length and "
          "a time`" },
        { "calc(0 + 5px)", LXB_CSS_MATH_PRODUCTION_LENGTH, false,
          "§10.9's note: `Because <number-token>s are always interpreted as <number>s or <integer>s, \"unitless "
          "zero\" <length>s aren't supported in math functions. That is, width: calc(0 + 5px); is invalid`" },
        { "calc(1px / 1px)", LXB_CSS_MATH_PRODUCTION_NUMBER, true,
          "§10.9's `/` rule inverts the right type, so the product is «[\"length\" → 0]», which is the empty "
          "map §4.3.2 says matches `<number>`" },
        { "calc(2 + 3 * 4)", LXB_CSS_MATH_PRODUCTION_NUMBER, true, "§10.1: `calc(2 + 3 * 4) is equal to 14, not 20`" },
        { "calc((2 + 3) * 4)", LXB_CSS_MATH_PRODUCTION_NUMBER, true,
          "§10.1: `Parentheses can be used to manipulate precedence`" },
        { "rgb(1, 2, 3)", LXB_CSS_MATH_PRODUCTION_LENGTH, false,
          "a function that is not one of §10.8's twenty-one is not a math function and simply does not match — "
          "which is what keeps a colour from being read as a length" },
        { "calc(50%)", LXB_CSS_MATH_PRODUCTION_LENGTH, false,
          "§4.3.2: `If the context does not allow <percentage> values to be mixed with <length>/etc values ... "
          "the percent hint must be null`" },
        { "calc(50%)", LXB_CSS_MATH_PRODUCTION_PERCENTAGE, true,
          "§4.3.2: `A type matches <percentage> if its only non-zero entry is «[\"percent\" → 1]», and its "
          "percent hint is either null or \"percent\"`" },
        { "calc(50%)", LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE, true,
          "§10.9's `<percentage>` terminal rule in a context that resolves percentages against a `<length>`: "
          "`the type is determined as the other type, but with a percent hint set to that other type`" },
        { "calc(1px + 50%)", LXB_CSS_MATH_PRODUCTION_LENGTH, false, "the same hint rule, reached through an addition" },
        { "calc(1px + 50%)", LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE, true,
          "§5.1's third clause for `<length-percentage>`: `any valid <calc()> expression combining <length> and "
          "<percentage> components` — which is a third CLAUSE and not a third VALUE. This one MATCHES the "
          "first disjunct: CSS Typed OM 1 §4.3.2 makes matching context-relative, so «[\"length\" → 1]» with "
          "a hint of \"length\" matches `<length>` in a position that resolves percentages against one. What "
          "cannot be ORed is the two QUESTIONS, because asking `<length>` alone names a context in which "
          "§10.9's `<percentage>` terminal types the `50%` as \"percent\" and the addition is §4.3.2's FAILURE — "
          "the row directly above is that world. THIS SITE CARRIED `a value that matches NEITHER <length> nor "
          "<percentage> alone` after the three that were repaired together, which is why a retired argument is "
          "grepped for by its WORDS and not only at the sites the diff that retired it happened to open" },
        /* §5.6's OTHER MIXED PRODUCTION, asked here rather than left to the one caller that needs it. The
           syntax-string fixture reaches `<angle-percentage>` through a conic colour stop, so without these
           rows a defect in this component's typing aborts at a GRADIENT row and reads as a gradient defect.
           THAT WAS WRITTEN AS A PREDICTION AND THEN HAPPENED, which is why the sentence is kept: these rows
           landed while that fixture still ran FIRST, so they could not fire, and a §10.9 defect was read as
           an `<angle-percentage>` grammar question across three revisions. The order is now the one every
           other note in `main` states — the PRIMITIVE reports its own failure — so this table is what speaks
           next time and the prediction has no way left to come true. */
        { "calc(25% + 10deg)", LXB_CSS_MATH_PRODUCTION_ANGLE, false,
          "the hint rule NOT taken: with no context resolving percentages against an angle, `25%` types as "
          "percent and §4.3.2's add-two-types over percent and angle is failure" },
        { "calc(25% + 10deg)", LXB_CSS_MATH_PRODUCTION_ANGLE_PERCENTAGE, true,
          "and taken. css-values-4 §5.6 writes `<angle-percentage> = [ <angle> | <percentage> ]`, so §10.9's "
          "`the type is determined as the other type, but with a percent hint set to that other type` reads "
          "with ANGLE in place of the length above. WHAT THE PAIR BUYS IS THE CONTEXT AND NOT A THIRD "
          "ALTERNATIVE: this value MATCHES the first disjunct, because CSS Typed OM 1 §4.3.2 makes matching "
          "context-relative — `the percent hint must match the other type` — and the row above is the same "
          "bytes in a context where the terminal rule never produces that hint at all" },
        { "calc(10deg + 0.25turn)", LXB_CSS_MATH_PRODUCTION_ANGLE_PERCENTAGE, true,
          "a pure `<angle>` satisfies the hinted production too: §4.3.2 matches when the percent hint is "
          "`either null or` the other type, so a hint PERMITS a percentage rather than requiring one" },
        { "calc(1px + 50%)", LXB_CSS_MATH_PRODUCTION_ANGLE_PERCENTAGE, false,
          "and a hint is not a licence — a LENGTH sum is no `<angle-percentage>`. This is the row that fails "
          "if the new production's arm were reached for any percentage-carrying type at all, which the two "
          "`<length-percentage>` rows directly above cannot see" },
        { "min(50vw, 400px)", LXB_CSS_MATH_PRODUCTION_LENGTH, true,
          "§10.9: min()'s type is `the result of adding the types of its comma-separated calculations`" },
        { "clamp(12px, 4vw, 24px)", LXB_CSS_MATH_PRODUCTION_LENGTH, true, "§10.2's three calculations, one type" },
        { "clamp(12px, 4vw, none)", LXB_CSS_MATH_PRODUCTION_LENGTH, true,
          "§10.8's `clamp( [ <calc-sum> | none ], <calc-sum>, [ <calc-sum> | none ] )` — `none` is a keyword "
          "and not a calculation, so it contributes no type" },
        { "sin(45deg)", LXB_CSS_MATH_PRODUCTION_NUMBER, true,
          "§10.4: sin() `must resolve to either a <number> or an <angle>` and represents a `<number>`" },
        { "sin(45px)", LXB_CSS_MATH_PRODUCTION_NUMBER, false, "and a `<length>` is neither of those two" },
        { "atan(1)", LXB_CSS_MATH_PRODUCTION_ANGLE, true,
          "§10.9 gives asin/acos/atan/atan2 the type «[\"angle\" → 1]»" },
        { "calc(45deg + 0.25turn)", LXB_CSS_MATH_PRODUCTION_ANGLE, true,
          "§7.1's four units are one `<angle>` family" },
        { "calc(1s + 500ms)", LXB_CSS_MATH_PRODUCTION_TIME, true, "§7.2's two units are one `<time>` family" },
        { "calc(1kHz + 200Hz)", LXB_CSS_MATH_PRODUCTION_FREQUENCY, true,
          "§7.3's two units are one `<frequency>` family, and §4.3.2 makes \"frequency\" one of the seven base "
          "types — which is why core/css/css_dimension.h had to grow that set for §10 to be able to type it" },
        { "calc(1dppx + 96dpi)", LXB_CSS_MATH_PRODUCTION_RESOLUTION, true, "§7.4's four identifiers, one family" },
        { "calc(1fr + 1fr)", LXB_CSS_MATH_PRODUCTION_FLEX, true,
          "css-grid-2 §7.2.4 `Flexible Lengths: the fr unit` is §4.3.2's \"flex\" base type — TYPING one needs "
          "no track sizer, which is why this answers while evaluating it crashes" },
        { "calc(1px+1px)", LXB_CSS_MATH_PRODUCTION_LENGTH, false,
          "§10.8: `whitespace is required on both sides of the + and - operators`" },
        { "calc(1px - 1px)", LXB_CSS_MATH_PRODUCTION_LENGTH, true, "and with it on both sides the same sum is valid" },
        { "calc(1px * 2 - 3px)", LXB_CSS_MATH_PRODUCTION_LENGTH, true,
          "§10.8's whitespace rule is a fact about the INPUT, and `<calc-product>` has to skip whitespace to "
          "look for its own `*` — so by the time `<calc-sum>` sees the `-` the whitespace before it is already "
          "consumed. A sum that re-read that fact off the tokenizer instead of carrying it refuses this and "
          "every other spaced sum, `calc(100vw - 20px)` included" },
        { "calc(pi)", LXB_CSS_MATH_PRODUCTION_NUMBER, true, "§10.7.1: `Both of these keywords are <number>s`" },
        { "calc(InFiNiTy)", LXB_CSS_MATH_PRODUCTION_NUMBER, true,
          "§10.7.2: `As usual for CSS keywords, these are ASCII case-insensitive. Thus, calc(InFiNiTy) is "
          "perfectly valid`" },
        { "calc(1.5)", LXB_CSS_MATH_PRODUCTION_INTEGER, true,
          "§10.9: `math functions that resolve to <number> can be used in any place that only accepts "
          "<integer>; the value is rounded to the nearest integer as it resolves` — so a non-integral operand "
          "does not make this fail, while the bare token `1.5` is not an `<integer>` at all" },
        { "calc(1px) 2px", LXB_CSS_MATH_PRODUCTION_LENGTH, false,
          "a math function is ONE component value, so a second one after it is not this production" },
        { "hypot(30px, 40px)", LXB_CSS_MATH_PRODUCTION_LENGTH, true,
          "§10.5: hypot()'s arguments `can resolve to any <number>, <dimension>, or <percentage>`" },
        { "pow(30px, 2)", LXB_CSS_MATH_PRODUCTION_LENGTH, false,
          "§10.5: pow()'s two calculations `both of which must resolve to <number>s`, which §10.5's own note "
          "explains at length — `you aren't allowed to write sqrt(pow(30px, 2) + pow(40px, 2))`" },
        { "sqrt(pow(30, 2) + pow(40, 2))", LXB_CSS_MATH_PRODUCTION_NUMBER, true, "and the same shape over numbers is" },
        { "round(up, 1.2px, 1px)", LXB_CSS_MATH_PRODUCTION_LENGTH, true,
          "§10.8's `round( <rounding-strategy>?, ... )`" },
        { "round(1.2px)", LXB_CSS_MATH_PRODUCTION_LENGTH, false,
          "§10.3: `If the type of A matches <number>, then B may be omitted ... In all other cases, omitting B "
          "is invalid`" },
        { "round(1.2)", LXB_CSS_MATH_PRODUCTION_NUMBER, true, "and for a `<number>` A it defaults to 1" },
        { "mod(18px, 5px)", LXB_CSS_MATH_PRODUCTION_LENGTH, true, "§10.3's two calculations of one type" },
        { "abs(-5px)", LXB_CSS_MATH_PRODUCTION_LENGTH, true, "§10.6: abs() returns `the same type as the input`" },
        { "sign(-5px)", LXB_CSS_MATH_PRODUCTION_NUMBER, true, "§10.6: sign()'s `return type is a <number>`" },
        { "calc(2em)", LXB_CSS_MATH_PRODUCTION_LENGTH, true,
          "§6.1.1's `em` is a `<length>` unit whether or not this call has any way to absolutize one, which is "
          "the whole reason the type question takes no resolver" },
    };
    /* §10.10.1's simplification and §10.9.2's censoring, over the fixture unit table above. */
    static const struct { const char *v; lxb_css_math_production_t want; double px; CssEnvSet env; const char *why; }
    EVAL[] = {
        { "calc(100vw - 20px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 1260.0, CSS_ENV_BIT(CSS_ENV_ICB_WIDTH),
          "the headline case: 1280 minus 20, DERIVED from the initial containing block — a result that dropped "
          "the fact would report a viewport-relative length as a number the author's own declaration fixed" },
        { "calc(2 + 3 * 4)", LXB_CSS_MATH_PRODUCTION_NUMBER, 14.0, CSS_ENV_NONE, "§10.1's own worked example" },
        { "calc((2 + 3) * 4)", LXB_CSS_MATH_PRODUCTION_NUMBER, 20.0, CSS_ENV_NONE, "§10.1's own parenthesised twin" },
        { "calc(calc(2 + 3) * 4)", LXB_CSS_MATH_PRODUCTION_NUMBER, 20.0, CSS_ENV_NONE,
          "§10.1: `Parentheses and nesting additional calc() functions are equivalent`" },
        { "min(50vw, 400px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 400.0, CSS_ENV_BIT(CSS_ENV_ICB_WIDTH),
          "the LOSER's fact survives the comparison: 400px wins at 1280 and 50vw wins at 320, so a result "
          "carrying only the winner would report this as environment-independent in exactly the world where it "
          "is not" },
        { "max(50vw, 400px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 640.0, CSS_ENV_BIT(CSS_ENV_ICB_WIDTH),
          "and the same both ways" },
        { "clamp(12px, 4vw, 24px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 24.0, CSS_ENV_BIT(CSS_ENV_ICB_WIDTH),
          "§10.2: `clamp(MIN, VAL, MAX) ... represents exactly the same value as max(MIN, min(VAL, MAX))`, and "
          "4vw is 51.2 here" },
        { "clamp(100px, 1px, 50px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 100.0, CSS_ENV_NONE,
          "§10.2: `clamp(100px, ..., 50px) will resolve to 100px, exceeding its stated \"max\" value`" },
        { "clamp(12px, 4vw, none)", LXB_CSS_MATH_PRODUCTION_LENGTH, 51.2, CSS_ENV_BIT(CSS_ENV_ICB_WIDTH),
          "§10.2: `clamp(MIN, VAL, none) is equivalent to max(MIN, VAL)`" },
        { "hypot(30px, 40px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 50.0, CSS_ENV_NONE, "§10.5's own worked example" },
        { "hypot(-2em)", LXB_CSS_MATH_PRODUCTION_LENGTH, 32.0, CSS_ENV_NONE,
          "§10.5: `With a single argument, hypot() gives the absolute value of its input; hypot(2em) and "
          "hypot(-2em) both resolve to 2em`" },
        { "mod(18px, 5px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 3.0, CSS_ENV_NONE, "§10.3's own worked example" },
        { "mod(-18px, 5px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 2.0, CSS_ENV_NONE,
          "§10.3: `mod(-18px, 5px) resolves to the value 2px` — the result shares the sign of B, not A" },
        { "rem(-18px, 5px)", LXB_CSS_MATH_PRODUCTION_LENGTH, -3.0, CSS_ENV_NONE,
          "§10.3: `rem(-18px, 5px) resolves to the value -3px`, which is where the two functions diverge" },
        { "mod(140deg, -90deg)", LXB_CSS_MATH_PRODUCTION_ANGLE, -40.0, CSS_ENV_NONE, "§10.3's own angle example" },
        { "rem(140deg, -90deg)", LXB_CSS_MATH_PRODUCTION_ANGLE, 50.0, CSS_ENV_NONE, "and its rem() twin" },
        { "round(1.2px, 1px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 1.0, CSS_ENV_NONE, "§10.3's default `nearest`" },
        { "round(up, 1.2px, 1px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 2.0, CSS_ENV_NONE,
          "§10.3's `up`: `Choose upper B`" },
        { "round(down, 1.8px, 1px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 1.0, CSS_ENV_NONE,
          "§10.3's `down`: `Choose lower B`" },
        { "round(to-zero, -1.8px, 1px)", LXB_CSS_MATH_PRODUCTION_LENGTH, -1.0, CSS_ENV_NONE,
          "§10.3's `to-zero`: `Choose whichever of lower B and upper B that has the smallest absolute "
          "difference from 0`" },
        { "round(1.5px, 1px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 2.0, CSS_ENV_NONE,
          "§10.3's tie rule: `If both have an equal difference (A is exactly between the two values), choose "
          "upper B`" },
        { "atan2(1, -1)", LXB_CSS_MATH_PRODUCTION_ANGLE, 135.0, CSS_ENV_NONE,
          "§10.4's own note: `atan2(1, -1), corresponding to the point (-1, 1), returns 135deg`, and §7.1 makes "
          "`deg` the canonical unit an `<angle>` answers in" },
        { "calc(45deg + 0.25turn)", LXB_CSS_MATH_PRODUCTION_ANGLE, 135.0, CSS_ENV_NONE,
          "§7.1: `There is 1 turn in a full circle`, converted to §7.1's canonical `deg`" },
        { "calc(1s + 500ms)", LXB_CSS_MATH_PRODUCTION_TIME, 1.5, CSS_ENV_NONE,
          "§7.2: `There are 1000 milliseconds in a second`, in §7.2's canonical `s`" },
        { "calc(1kHz + 200Hz)", LXB_CSS_MATH_PRODUCTION_FREQUENCY, 1200.0, CSS_ENV_NONE,
          "§7.3: `A kiloHertz is 1000 Hertz`, in §7.3's canonical `hz`" },
        { "calc(96dpi)", LXB_CSS_MATH_PRODUCTION_RESOLUTION, 1.0, CSS_ENV_NONE,
          "§7.4: `1dppx is equivalent to 96dpi`, in §7.4's canonical `dppx`" },
        { "abs(-5px)", LXB_CSS_MATH_PRODUCTION_LENGTH, 5.0, CSS_ENV_NONE, "§10.6's absolute value" },
        { "sign(-5px)", LXB_CSS_MATH_PRODUCTION_NUMBER, -1.0, CSS_ENV_NONE,
          "§10.6: `-1 if A's numeric value is negative`" },
        { "calc(2em)", LXB_CSS_MATH_PRODUCTION_LENGTH, 32.0, CSS_ENV_NONE,
          "the resolver's own answer, reached through §10.10.1's canonical-unit step rather than through a "
          "second unit table inside the math component" },
        { "calc(-5 * 0)", LXB_CSS_MATH_PRODUCTION_NUMBER, 0.0, CSS_ENV_NONE,
          "§10.9.2: `calc(-5 * 0) produces an unsigned zero — the calculation resolves to 0⁻, but as it's a "
          "TOP-LEVEL calculation, it's then censored to an unsigned zero`. The sign bit is asserted below, "
          "because -0.0 and 0.0 compare EQUAL and a comparison alone could not see this" },
        { "calc(NaN)", LXB_CSS_MATH_PRODUCTION_NUMBER, 0.0, CSS_ENV_NONE,
          "§10.9.2: `NaN does not escape a top-level calculation; it's censored into a zero value`" },
        { "calc(1px * 2 - 3px)", LXB_CSS_MATH_PRODUCTION_LENGTH, -1.0, CSS_ENV_NONE,
          "§10.1's precedence with §10.8's whitespace rule in one value — the product runs first and the sum "
          "still sees the space before its `-`" },
        { "min(1px, calc(NaN * 1px))", LXB_CSS_MATH_PRODUCTION_LENGTH, 0.0, CSS_ENV_NONE,
          "§10.5.1's note makes NaN INFECTIOUS in every function, and §10.9.2 then censors it to zero at the "
          "top level. It is a row because the ORDERING must not be asked at all once a NaN is present: "
          "§10.9.2's zero-aware comparison asserts it never sees one (answering false would be JS's `Math.min` "
          "behavior, the divergence that note says CSS does not have), so a min() that folded first and "
          "checked afterwards would abort on a page's own value" },
    };
    /* VALUES §10.9's LAST RULE REFUSES, asked through the EVALUATING entry because that is the one with a
       resolver under it and therefore the one where an unresolvable leaf could abort. Every row is a page's own
       invalid declaration, and the whole point is that none of them reaches a crash: an author's mistake
       reported as an unbuilt capability is the stale-`DFAIL` failure with the blame reversed. */
    static const struct { const char *v; lxb_css_math_production_t want; const char *why; } REFUSED[] = {
        { "calc(1fr)", LXB_CSS_MATH_PRODUCTION_LENGTH,
          "css-grid-2 §7.2.4's `fr` types as «[\"flex\" → 1]», which §10.9's last rule refuses where a "
          "`<length>` is wanted — so the leaf's absent VALUE must be carried to the top and discarded there, "
          "not crashed on at the leaf, or `width: calc(1fr)` aborts a page instead of being dropped" },
        { "calc(50% * 50%)", LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE,
          "«[\"percent\" → 2]» matches no production a math function can resolve to, so §10.10.1's "
          "unrepresentable Product residue is refused as invalid CSS rather than reported as a missing "
          "calculation tree" },
        { "rgb(1, 2, 3)", LXB_CSS_MATH_PRODUCTION_LENGTH, "a function that is not one of §10.8's twenty-one" },
        { "calc(1px + 1s)", LXB_CSS_MATH_PRODUCTION_LENGTH,
          "§10.9: a calculation whose type is failure makes the math function invalid" },
    };
    /* §10'S THREE RUNGS OVER ONE TEXT, which is the only place the difference between them is observable.
       §10.8 "Syntax" asks whether the bytes are ONE math function; §10.9 then asks whether it is VALID
       ("if the type is failure, the math function is invalid" / "If it can't match any of these, the math
       function is invalid"); and only then does its last rule ask which production it RESOLVES TO, which is
       the TYPE table above. Each rung admits strictly fewer texts, and a row's two columns are read as that
       nesting — a `true`/`false` pair is a text §10.8 admits and §10.9 refuses, and `false`/`true` is
       unreachable and would mean the rungs had come apart.
       THE PAIR EXISTS BECAUSE THE COMPONENT ONCE HAD ONLY ONE ANSWER FOR BOTH. While §4.3.2's algebra
       refused the WALK instead of producing a failure TYPE, a text whose type is failure was reported as not
       a math function at all, so core/css/css_math.h's own worked example for the syntax rung was false of
       the code beneath it and a page's typo reached a DFAIL in core/css/css_style_declaration.c. */
    static const struct { const char *v; bool syntax; bool valid; const char *why; } RUNG[] = {
        { "calc(1px + 1s)", true, false,
          "css_math.h's own stated worked example, and the row this whole split exists for: §10.8's grammar "
          "is `calc( <calc-sum> )` and says nothing about types, so these bytes ARE one math function — "
          "§10.9 is what makes it invalid. A component that answered false to the first question could not "
          "tell an author's mistake from a value it had no grammar for" },
        { "calc(25% + 10deg)", true, false,
          "the same shape reached through §10.9.1's CALCULATION CONTEXT rather than through two clashing "
          "units, and the reason the syntax rung may not be asked in a context it invented: with no "
          "production named, percentages resolve against nothing and this types to failure — while the "
          "TYPE table above matches the identical bytes against `<angle-percentage>`. One text, both answers, "
          "and the syntax rung has to be TRUE under either" },
        { "calc(50% * 50%)", true, false,
          "§10.9's OTHER invalidity, which is not a failure type at all: «[\"percent\" → 2]» is a "
          "perfectly good type that matches none of the eight productions that sentence lists, so the two "
          "arms of the valid rung are separately reachable" },
        { "calc(50%)", true, true,
          "and the control for that one: with no production named the context is §10.9's \"Otherwise\" arm, "
          "so a bare percentage types to «[\"percent\" → 1]» with a hint of \"percent\" and matches "
          "`<percentage>`. Without it every valid-rung row here reads false and the column would pass against "
          "an entry that always refused" },
        { "calc(2em)", true, true,
          "a font-relative leaf, which has no NUMBER in this process at all — §10.9 is a question about "
          "types and the valid rung must answer it with no resolver, no realm and no font metrics" },
        { "calc()", false, false,
          "THE SYNTAX NEGATIVE CONTROL. Every row above is admitted by §10.8 and separated by §10.9, so all "
          "of them would still pass against a syntax rung that answered true for any text beginning with a "
          "math function name — this is the one that would not. §10.8 writes `<calc()> = calc( <calc-sum> )` "
          "and a `<calc-sum>` has no empty arm, so the refusal is the GRAMMAR's and there is no type here for "
          "any rule to have judged" },
        { "calc(2em) hanging", false, false,
          "css_math.h's other stated example: ONE math function AND NOTHING ELSE is the question, so a longer "
          "value carrying one is not it. This is the answer css-text-3 §8.1's `text-indent` grammar needs, "
          "and the case core/css/css_style_declaration.c's multi-component DFAIL is written about" },
        { "rgb(1, 2, 3)", false, false,
          "a FUNCTION token that is not one of §10.8's twenty-one, so it fails the syntax rung for a reason "
          "that has nothing to do with any type at all" },
        { "sin(1px)", true, false,
          "§10.4: sin()'s calculation \"must resolve to either a <number> or an <angle>\". That is a type rule, "
          "so §10.8's grammar admits the bytes and the function's type is failure" },
        { "calc(1foo)", true, false,
          "§10.9: a dimension whose unit names no base type is \"anything else\", whose type is failure; "
          "`<calc-value>` admits any `<dimension>`" },
    };
    unsigned i;

    for (i = 0; i < sizeof(TYPE) / sizeof(TYPE[0]); i++)
        CHECK(css_math_matches(TYPE[i].v, strlen(TYPE[i].v), TYPE[i].want) == TYPE[i].match, TYPE[i].why);
    for (i = 0; i < sizeof(RUNG) / sizeof(RUNG[0]); i++) {
        size_t n = strlen(RUNG[i].v);

        CHECK(css_math_is_lone_function(RUNG[i].v, n) == RUNG[i].syntax, RUNG[i].why);
        CHECK(css_math_is_valid_function(RUNG[i].v, n) == RUNG[i].valid, RUNG[i].why);
        /* The NESTING itself, which no row states and every row depends on: §10.9's validity is asked of a
           type §10.8 has already produced, so a text the syntax rung refuses can never be valid. */
        CHECK(RUNG[i].syntax || !RUNG[i].valid,
              "a fixture row claims a text that is not one math function is nonetheless a VALID one, which is "
              "css-values-4 §10's own rungs inverted");
    }
    for (i = 0; i < sizeof(EVAL) / sizeof(EVAL[0]); i++) {
        CssMathResolver res;
        CssMathValue v;

        res.length_px = css_math_fixture_length;
        res.ctx = NULL;
        res.realm = (JSContext *)(void *)&css_math_fixture_realm_token;
        /* Pre-seeded with the WRONG answer, so a refused evaluation that still wrote shows as a failure rather
           than as a row that happened to want zero. */
        v.num = css_px(-99999.0);
        v.pct = -99999.0;
        v.pct_term = true;
        CHECK(css_math_eval(EVAL[i].v, strlen(EVAL[i].v), &res, EVAL[i].want, &v), EVAL[i].why);
        CHECK(css_math_close(v.num.px, EVAL[i].px), EVAL[i].why);
        CHECK(v.num.env == EVAL[i].env, EVAL[i].why);
        /* Every row above is a math function that simplifies to a single numeric value, so a surviving
           `<percentage>` term would mean §10.10.1 stopped somewhere these rows do not describe. */
        CHECK(!v.pct_term, EVAL[i].why);
        CHECK(EVAL[i].env == CSS_ENV_NONE ? v.num.realm == NULL : v.num.realm != NULL,
              "css_length.h's pairing — a length carries facts and a realm together or neither — did not "
              "survive the math component's arithmetic");
    }
    for (i = 0; i < sizeof(REFUSED) / sizeof(REFUSED[0]); i++) {
        CssMathResolver res;
        CssMathValue v;

        res.length_px = css_math_fixture_length;
        res.ctx = NULL;
        res.realm = (JSContext *)(void *)&css_math_fixture_realm_token;
        v.num = css_px(-99999.0);
        CHECK(!css_math_eval(REFUSED[i].v, strlen(REFUSED[i].v), &res, REFUSED[i].want, &v), REFUSED[i].why);
        /* §10.9's refusal writes NOTHING — a caller that read the result anyway would find its own sentinel
           rather than a plausible number, which is the difference between a refusal and a hole. */
        CHECK(v.num.px == -99999.0, "a refused math function still wrote a value");
    }
    /* §10.9.2's two halves that a value comparison cannot see, because -0.0 == 0.0 and because a nested
       calculation is NOT censored: `calc(1 / calc(-5 * 0)) produces −∞, same as calc(1 / (-5 * 0)) — the inner
       calc resolves to 0⁻, and as it's not a top-level calculation, it passes it up unchanged to the outer
       calc to produce −∞. If it was censored into an unsigned zero, it would instead produce +∞.` */
    {
        CssMathResolver res;
        CssMathValue v;

        res.length_px = css_math_fixture_length;
        res.ctx = NULL;
        res.realm = (JSContext *)(void *)&css_math_fixture_realm_token;
        CHECK(css_math_eval("calc(-5 * 0)", 12, &res, LXB_CSS_MATH_PRODUCTION_NUMBER, &v) && v.num.px == 0.0 &&
              !signbit(v.num.px),
              "§10.9.2: a signed zero escaped a TOP-LEVEL calculation, which that section forbids in so many "
              "words — and it is observable, because the next division's sign is decided by it");
        CHECK(css_math_eval("calc(1 / calc(-5 * 0))", 22, &res, LXB_CSS_MATH_PRODUCTION_NUMBER, &v) &&
              v.num.px < 0.0 && isinf(v.num.px),
              "§10.9.2's own worked example: the INNER calc is not a top-level calculation, so its 0⁻ passes up "
              "uncensored and the division is −∞. A +∞ here means the censoring ran at every nesting level "
              "instead of only at the top, which is the same bug with the opposite sign");
        CHECK(css_math_eval("calc(1 / (-5 * 0))", 18, &res, LXB_CSS_MATH_PRODUCTION_NUMBER, &v) &&
              v.num.px < 0.0 && isinf(v.num.px),
              "and §10.1's `Parentheses and nesting additional calc() functions are equivalent` makes the "
              "parenthesised spelling the same value, which is the half a separate paren production would get "
              "wrong");
    }
    /* §10.8: nesting up to the supported depth (at least 32) is valid, and one level more "must be treated as
       if it were invalid". The levels alternate functions and parentheses, which §10.1 counts alike. */
    {
        CssMathResolver res;
        CssMathValue v;
        char text[8 * LXB_CSS_MATH_NESTING_SUPPORTED + 32];
        int depth, k;
        size_t n;

        CHECK(LXB_CSS_MATH_NESTING_SUPPORTED >= 32, "§10.8 requires at least 32 levels of nesting");
        res.length_px = css_math_fixture_length;
        res.ctx = NULL;
        res.realm = (JSContext *)(void *)&css_math_fixture_realm_token;
        for (depth = LXB_CSS_MATH_NESTING_SUPPORTED; depth <= LXB_CSS_MATH_NESTING_SUPPORTED + 1; depth++) {
            n = 0;
            for (k = 0; k < depth; k++) {
                const char *open = k % 2 ? "(" : "calc(";

                memcpy(text + n, open, strlen(open));
                n += strlen(open);
            }
            text[n++] = '1';
            for (k = 0; k < depth; k++) text[n++] = ')';
            CHECK(css_math_eval(text, n, &res, LXB_CSS_MATH_PRODUCTION_NUMBER, &v) ==
                  (depth <= LXB_CSS_MATH_NESTING_SUPPORTED),
                  "§10.8: a calculation nested to the supported depth must be valid, and one level deeper invalid");
        }
    }
}

TF_SELFTEST(css_math_selftest);
