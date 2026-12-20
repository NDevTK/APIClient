#include "core/css/css_numeric_value.h"

#include "check.h"
#include "test_forced_selftest.h"

static bool css_math_close(double got, double want)
{
    double d = got - want;

    return (d < 0.0 ? -d : d) < 1e-9;
}

/* CSS TYPED OM 1 §4.3.2 Numeric Value Typing's "create a type from a string unit", and css-values-4 §5.4.1
 * Compatible Units' conversion ratio — the two PURE FUNCTIONS core/css/css_numeric_value.h's `type()` and
 * `to()` are built out of, and the only two parts of that component a fixture can hold to a known answer with
 * no realm, no `this` and no page under it. The member BODIES need all three, so what is checked here is what
 * a JS-level probe could not separate from the plumbing: the nine branches' own answers.
 *
 * IT RUNS AFTER css_math_selftest FOR THE REASON THAT ONE RUNS AFTER THE SYNTAX FIXTURE. Seven of §4.3.2's
 * nine branches ARE css-values-4 §10.9 Type Checking's terminal rule for a dimension over the same tables, and
 * the type MAP each branch returns is core/css/css_math.c's — so a failure in the algebra must be read as that
 * component's, not as this one's, and it is already reported one call earlier. */
static void css_numeric_type_selftest(void)
{
    /* Every row states the type §4.3.2 gives the unit: `exp` is the exponent of `base`, and `base` is
       LXB_CSS_MATH_BASE__LAST_ENTRY for the "number" branch, which is the empty map and the only one with no
       entry. */
    static const struct { const char *unit; bool ok; lxb_css_math_base_t base; const char *why; } TYPE[] = {
        { "number", true, LXB_CSS_MATH_BASE__LAST_ENTRY,
          "\"unit is \"number\" → Return «[ ]» (empty map)\" — a TYPE, so the constructor admits `new "
          "CSSUnitValue(1, \"number\")`, and an EMPTY one, so `CSS.number(1).type()` is `{}` and not `{number:1}`" },
        { "percent", true, LXB_CSS_MATH_BASE_PERCENT,
          "\"unit is \"percent\" → Return «[ \"percent\" → 1 ]»\" — and it must not come from the dimension "
          "table, because CSS Syntax 3 §4 tokenizes a percentage as its own token type and no dimension token "
          "carries the unit `percent`" },
        { "NUMBER", false, LXB_CSS_MATH_BASE__LAST_ENTRY,
          "§4.3.2's two literal branches are spelled as literals and are NOT unit identifiers, so the "
          "ASCII case-insensitive matching that admits `PX` below does not reach them" },
        { "px", true, LXB_CSS_MATH_BASE_LENGTH, "\"unit is a <length> unit → Return «[ \"length\" → 1 ]»\"" },
        { "PX", true, LXB_CSS_MATH_BASE_LENGTH,
          "the same branch, ASCII case-insensitively — CSS matches unit IDENTIFIERS that way, which is the "
          "half the two literal branches above deliberately do not share" },
        { "em", true, LXB_CSS_MATH_BASE_LENGTH,
          "a font-relative length has a TYPE even though this engine cannot absolutize one without an element "
          "— §4.3.2 asks what the unit IS and never what it is worth" },
        { "dvmin", true, LXB_CSS_MATH_BASE_LENGTH, "css-values-4 §6.1.2.1's dynamic viewport family, same branch" },
        { "cqw", true, LXB_CSS_MATH_BASE_LENGTH,
          "CSS Conditional 5 §7 Container Relative Lengths: the cqw, cqh, cqi, cqb, cqmin, cqmax units — the "
          "six that were NOT in this engine's `<length>` vocabulary, so `new CSSUnitValue(5, \"cqw\")` threw "
          "where `CSS.cqw(5)` answered. A false here is that set having been lost again, and it shows as those "
          "two spellings of one value disagreeing" },
        { "cqmax", true, LXB_CSS_MATH_BASE_LENGTH,
          "and this one is the row a `cq` + viewport-name prefix test would MISS: CSS Conditional 5 §7 "
          "defines `cqmax` as \"The "
          "larger value of cqi or cqb\", so it is not `vmax` with two letters in front" },
        { "deg", true, LXB_CSS_MATH_BASE_ANGLE, "\"unit is an <angle> unit → Return «[ \"angle\" → 1 ]»\"" },
        { "ms", true, LXB_CSS_MATH_BASE_TIME, "\"unit is a <time> unit\"" },
        { "kHz", true, LXB_CSS_MATH_BASE_FREQUENCY, "\"unit is a <frequency> unit\", matched case-insensitively" },
        { "dppx", true, LXB_CSS_MATH_BASE_RESOLUTION, "\"unit is a <resolution> unit\"" },
        { "fr", true, LXB_CSS_MATH_BASE_FLEX, "\"unit is a <flex> unit\" — css-grid-2 §7.2.4's one identifier" },
        { "", false, LXB_CSS_MATH_BASE__LAST_ENTRY, "\"anything else → Return failure\", and the empty unit is one" },
        { "foo", false, LXB_CSS_MATH_BASE__LAST_ENTRY,
          "the same last branch, which is what §4.3.3's constructor turns into a TypeError" },
    };
    /* css-values-4 §5.4.1's sets, asked as §4.3.3's convert-a-CSSUnitValue does. `ratio` is how many of `to`
       one `from` is worth, which is the factor §4.3.3 multiplies the value slot by. */
    static const struct { const char *from, *to; bool ok; double ratio; const char *why; } CONV[] = {
        { "px", "in", true, 1.0 / 96.0,
          "css-values-4 §6.2's anchor: \"1in = 96px\", so `CSS.px(96).to(\"in\")` is 1in" },
        { "in", "px", true, 96.0, "and the same ratio the other way round, which is the one a single-direction "
                                  "table gets wrong" },
        { "px", "px", true, 1.0, "a unit is related to itself by the factor 1, and §4.3.3 still mints a NEW "
                                 "CSSUnitValue for it" },
        { "pc", "pt", true, 12.0, "css-values-4 §6.2: \"1pc = 16px\" and \"1pt = 96/72px\", so a pica is "
                                  "twelve points — a pair whose canonical unit is neither of them" },
        { "kHz", "Hz", true, 1000.0, "css-values-4 §7.3: \"A kiloHertz is 1000 Hertz\", and the canonical "
                                     "spelling `hz` is an INTERMEDIATE that never reaches the result's unit "
                                     "slot" },
        { "s", "ms", true, 1000.0, "css-values-4 §7.2: \"There are 1000 milliseconds in a second\"" },
        { "turn", "deg", true, 360.0, "css-values-4 §7.1: \"There are 360 degrees in a full circle\" and \"There "
                                      "is 1 turn in a full circle\"" },
        { "em", "em", true, 1.0, "a font-relative length is a compatible set of ONE, so it converts to itself "
                                 "and to nothing else" },
        { "em", "px", false, 0.0,
          "css-values-4 §5.4.1's own parenthetical names \"the computed font-size factor between em and px\" "
          "as a compatible pair, and that half is stated \"when serializing computed values\" — where an "
          "element is in hand. §4.3.1's `to()` has none, so this must REFUSE rather than invent a 16" },
        { "px", "deg", false, 0.0, "two units in different sets — §4.3.1 step 6's TypeError" },
        { "number", "px", false, 0.0, "\"number\" is in no set at all, so it converts to itself alone" },
        { "number", "number", true, 1.0, "…and to itself it does convert, which is what `CSS.number(5)."
                                         "to(\"number\")` needs" },
        { "percent", "percent", true, 1.0, "the same, for the other literal branch" },
        { "cqw", "cqw", true, 1.0,
          "a container-relative length is a set of one for the same reason `em` is: CSS Conditional 5 §7 "
          "resolves it against a QUERY CONTAINER, which is not a static factor" },
    };
    unsigned i;

    for (i = 0; i < sizeof TYPE / sizeof TYPE[0]; i++) {
        lxb_css_math_type_t t;
        bool got = css_numeric_type_from_unit(TYPE[i].unit, strlen(TYPE[i].unit), &t);
        unsigned b;

        CHECK(got == TYPE[i].ok, TYPE[i].why);
        if (!got) continue;
        CHECK(t.hint == LXB_CSS_MATH_HINT_NULL,
              "§4.3.2's last sentence is \"In all cases, the associated percent hint is null\", and a type "
              "created from a unit that carries one would match `<percentage>` in a context that resolves "
              "percentages against another type");
        for (b = 0; b < LXB_CSS_MATH_BASE__LAST_ENTRY; b++)
            CHECK(t.exp[b] == (b == (unsigned)TYPE[i].base ? 1 : 0), TYPE[i].why);
    }
    for (i = 0; i < sizeof CONV / sizeof CONV[0]; i++) {
        double r = 0.0;
        bool got = css_numeric_convert_ratio(CONV[i].from, CONV[i].to, &r);

        CHECK(got == CONV[i].ok, CONV[i].why);
        /* The ratios are quotients of the specifications' own exact constants, so they are compared to within
           a relative epsilon rather than by equality: 1/96 and 96/72 ÷ 16 are not the same arithmetic even
           where they name the same number. */
        if (got) CHECK(css_math_close(r / CONV[i].ratio, 1.0), CONV[i].why);
    }

    /* §4.3.2's FAILURE AS A VALUE, and the property that separates a correct one from the PLAUSIBLE WRONG one.
     * A failure's exponents are zeroed, so an operation that read them instead of testing for failure would
     * answer «[ ]» — and «[ ]» is a real type, `<number>`. Every wrong answer below is therefore a WELL-FORMED
     * type rather than a crash, which is why the case has to be checked rather than assumed: `mul(failure,
     * «["length" → 1]»)` reading the zeros gives «["length" → 1]», a CSSMathProduct that a page would then be
     * told is a `<length>`. `CSS.px(1).toSum("px","s")` is the value that reaches all of this. */
    {
        lxb_css_math_type_t len = lxb_css_math_type_of(LXB_CSS_MATH_BASE_LENGTH);
        lxb_css_math_type_t tim = lxb_css_math_type_of(LXB_CSS_MATH_BASE_TIME);
        lxb_css_math_type_t num = lxb_css_math_type_number(), fail, r;
        unsigned b;

        CHECK(!lxb_css_math_type_add(&len, &tim, &r),
              "§4.3.2's add must FAIL for «[\"length\" → 1]» + «[\"time\" → 1]» — its entries do not agree and "
              "neither carries a percent exponent for its second arm to hint. This is the addition CSS Typed "
              "OM 1 §4.3.1's `CSS.px(1).toSum(\"px\", \"s\")` performs, and it is what makes that member's "
              "result a CSSMathSum whose type is failure");
        fail = lxb_css_math_type_failure();
        CHECK(lxb_css_math_type_is_failure(&fail),
              "§4.3.2's failure must be representable: it is a value of lxb_css_math_type_t because "
              "§4.3.1's toSum ends at §4.3.4's spec-internal mint, which states no type step and so cannot "
              "refuse");
        CHECK(!lxb_css_math_type_is_failure(&num) && !lxb_css_math_type_is_failure(&len),
              "a type built by §4.3.2's create-a-type constructors must NOT read as failure — «[ ]» and a "
              "failure are the two answers this fixture exists to keep apart");
        for (b = 0; b < LXB_CSS_MATH_BASE__LAST_ENTRY; b++)
            CHECK(fail.exp[b] == 0, "a failure's exponents mean nothing and are zeroed, which is exactly why "
                                    "an operation that reads them instead of testing for failure answers «[ ]»");
        /* THE THREE OPERATIONS ARE TOTAL OVER IT. Each wrong answer here is a valid type: `<length>` for the
           two multiplies, «[ ]» for the add and for the invert. */
        CHECK(!lxb_css_math_type_mul(&fail, &len, &r) && !lxb_css_math_type_mul(&len, &fail, &r),
              "§4.3.2's multiply must answer FAILURE for a failure operand on either side. Reading the zeroed "
              "exponents instead would answer «[\"length\" → 1]» — a CSSMathProduct built over an untyped "
              "operand that a page is then told is a <length>");
        CHECK(!lxb_css_math_type_add(&fail, &num, &r) && !lxb_css_math_type_add(&num, &fail, &r),
              "§4.3.2's add must answer FAILURE for a failure operand on either side. This is the step 3 of "
              "§4.3.4's four list constructors and of §4.3.1's add/mul/min/max, so a plausible answer here is "
              "the difference between `new CSSMathSum(CSS.px(1).toSum(\"px\",\"s\"), CSS.px(1))` throwing the "
              "TypeError §4.3.4 states and quietly building a CSSMathSum of type <length>");
        /* Invert carries a failure through with no arm of its own — §4.3.2 states it as "a percent hint
           matching that of type", and core/css/css_math.h writes failure IN the hint. So unlike the two above,
           this CHECK is not discriminating against a missing branch (there is none to miss); it holds the
           ENCODING to the property the header claims for it, and it fails the day failure stops living in the
           hint without invert gaining the arm that would then be needed.
           THIS FIXTURE IS DELIBERATELY C-LEVEL AND NAMES NO MEMBER, which is what keeps it decisive. The
           obvious JS discriminators all route through §4.3.1's `toSum` — the ONLY public producer of a
           failure-typed object — and whether that member throws is exactly the question WPT's
           `toSum.tentative.html` and this engine answer differently (the argument is at `nv_to_sum_result` in
           core/css/css_numeric_value.c). A fixture built on it would conflate "the failure type is modelled
           wrongly" with "we follow the draft and the corpus file records an implementation", which are two
           results that must never share one red. What IS uncontested at the JS level, and worth having beside
           this: `new CSSMathSum(CSS.px(1), CSS.s(1))` must throw a TypeError while
           `new CSSMathProduct(CSS.px(1), CSS.s(1))` must NOT — §4.3.4's product "multiplies the types instead
           of adding", and multiplying two null-hinted types cannot fail. One wrong belief about the type step
           cannot satisfy both of those either, and neither of them mentions toSum. */
        r = lxb_css_math_type_invert(&fail);
        CHECK(lxb_css_math_type_is_failure(&r),
              "§4.3.2's invert must answer FAILURE for a failure, or `new CSSMathInvert(CSS.px(1).toSum("
              "\"px\",\"s\"))` — which §4.3.4 gives no type step and therefore cannot refuse — is an object "
              "this engine reports as a <number>");
    }
}

TF_SELFTEST(css_numeric_type_selftest);
