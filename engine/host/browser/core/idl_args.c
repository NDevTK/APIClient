/* THE WEB IDL ARGUMENT COERCION, AS ONE MACHINE.
 *
 * Nearly every DOM member this engine implements has the same shape: some of its arguments are DOMStrings, and
 * everything after the conversion touches only the component's own Lexbor tree, which the page cannot reach.
 * The conversion is the part that CAN run the page's code — `el.getAttribute({toString(){ for(;;){} }})` is a
 * page loop — and it was a JS_ToCString from C in element.c, document.c, timer.c and node.c alike.
 *
 * ONE MACHINE RATHER THAN ONE PER MEMBER, because that is what the members actually have in common, and because
 * a per-member machine is a per-member chance to get the resumption wrong. It is the same declaration the
 * engine already makes for its own coerce-then-compute builtins: the member DECLARES which arguments the spec
 * coerces, this performs those coercions on the trampoline, and the body is called with the strings in place —
 * where it has no user code left to reach, which is exactly what the declaration asserts.
 *
 * The cursor is the ARGUMENT INDEX, so a resume comes back to the argument it was on and not to the start:
 * `setAttribute({toString(){…}}, {toString(){…}})` coerces two, and a suspension in the first must not re-run
 * it. That is the whole reason this is a machine and not a loop.
 *
 * A member's def is registered once and lives in a static pool, because JS_RegisterStepDef BORROWS the
 * definition and it must outlive the runtime. `arg` carries the pool index, which is how one step function
 * serves every member — the same thing the engine's own contiguous STEPDEF blocks do. */
#include <string.h>

#include <stdbool.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/concolic.h"
#include "solver/endpoint.h"
#include "core/idl_args.h"
/* GENERATED from @webref/idl — Web IDL §3.3.7 [Exposed] step 1's two sets. UNCONDITIONAL, unlike
   idl_inheritance.h below: that table is an ASSERTION and compiles out with the DCHECK that reads it, while
   this one decides which interface objects exist on a realm's global, which is the platform surface itself
   and is the same in every build. */
#include "idl_exposure.h"
/* GENERATED from @webref/idl — Web IDL §3.3.14 [Unscopable], as §3.7.3 Interface prototype object performs it.
   UNCONDITIONAL for idl_exposure.h's reason and not idl_inheritance.h's: this table decides which names an
   interface prototype object's %Symbol.unscopables% object carries, which is a property a page READS and a
   `with` statement RESOLVES against, so it is the platform surface itself and is the same in every build. */
#include "idl_unscopables.h"
#include "core/realm.h"          /* §3.3.7 [Exposed] step 1: the global names THIS realm's global implements */
#include "core/frame/secure_context.h"   /* §3.3.7 [Exposed]'s conditions: HTML §8.1.3.5 Secure contexts' answer
                                            for this realm */
#include "core/frame/window_proxy.h"     /* §3.7.6's `jsValue`: the receiver resolution and its Window brand */
#include "core/streams/readable_stream.h"
#include "core/idl_iter.h"
#include "core/idl_indexed.h"     /* Web IDL §3.7.9 Iterable declarations step 1.1, run at idl_interface_tag */
#include "core/file/blob.h"
#include "core/html/custom_elements.h"
#include "core/html/form_data.h"
#include "core/url/url_search_params.h"
#include <time.h>
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include <stdlib.h>
#include <stdio.h>
#include <math.h>
#include "solver/reclaim.h"

/* §3.2'S INTEGER CONVERSION, ONCE, over the number ToNumber produced.
 *
 * The types differ only in WIDTH, in SIGN, and in whether a [Clamp] replaces the modulo — so this is one
 * function and the declared type is its arguments. Writing it per type is how a surface ends up with `long`
 * saturating and `unsigned short` wrapping, which is what it did.
 *
 * WITHOUT [Clamp]: a non-finite value (NaN, ±∞) and a zero are +0; otherwise sign(x)·floor(|x|) taken modulo
 * 2^width, then folded into range if the type is signed. `fmod` is exact for doubles, and above 2^53 a double is
 * already a multiple of a power of two, so the modulo is exact at 64 bits too.
 * WITH [Clamp] (§3.2.4.9): NaN is +0, the value is clamped to the type's range, and then rounded to the NEAREST
 * integer choosing the EVEN one at a half — which is `nearbyint` under the default rounding mode, and is why
 * this is not a truncation. */
static int64_t idl_int_convert(double x, int width, bool is_signed, bool clamp)
{
    double span = ldexp(1.0, width), half = ldexp(1.0, width - 1);

    if (clamp) {
        DCHECK((width == 64 && is_signed) || (width == 16 && !is_signed),
               "[Clamp] was declared on an integer type this conversion has no range for — state the type's "
               "bounds here, they are the spec's");
        if (isnan(x)) return 0;
        /* `unsigned short`: clamp to [0, 2^16 - 1], then round; both bounds are exact doubles. */
        if (width == 16) {
            if (x <= 0) return 0;
            if (x >= span - 1) return (int64_t)(span - 1);
            return (int64_t)nearbyint(x);
        }
        if (x <= -half) return INT64_MIN;
        if (x >= half)  return INT64_MAX;
        return (int64_t)nearbyint(x);
    }
    if (!isfinite(x) || x == 0) return 0;
    x = (x < 0 ? -1.0 : 1.0) * floor(fabs(x));
    x = fmod(x, span);
    if (x < 0) x += span;
    if (is_signed && x >= half) x -= span;
    /* A 64-BIT UNSIGNED RESULT AT OR ABOVE 2**63 IS NOT AN int64_t, and converting a double past that range to
       a signed integer is undefined behaviour rather than a wrap — it has to go through the unsigned type,
       whose conversion IS the modulo this function just performed. */
    if (!is_signed && width == 64 && x >= half) return (int64_t)(uint64_t)x;
    return (int64_t)x;
}

/* WHAT AN INTEGER TYPE IS, read off the declaration rather than remembered per call site. */
/* Web IDL 3.2.16's BRAND TEST — "does this value IMPLEMENT the declared interface", which is a question about
   its CLASS and nothing else. Every site below asked `JS_GetOpaque(v, iface)` instead, which is the class test
   AND a second, unstated condition: that the object carries a NON-NULL OPAQUE PAYLOAD. Those two coincide only
   for a component that keeps its state in one, and a component is free not to — core/html/custom_elements.c
   keeps a registry's 4.13.4 fields in an own slot under a private symbol DELIBERATELY, so that a write to them
   is an ordinary property write the per-flow COW delta captures and a definition committed in one arm of a fork
   is invisible to its sibling. It calls JS_SetOpaque nowhere, so every CustomElementRegistry in existence
   failed a brand test it is by definition the subject of.
   JS_NewObjectProtoClass stamps the class id at the mint, nothing in the language can forge one, and
   JS_GetClassID answers JS_INVALID_CLASS_ID for a non-object — which is the whole of what a brand needs. The
   supplementary narrowing a class cannot express stays where it was, in idl_iface_narrow. */
/* Classes whose objects implement a brand class's interface besides that class's own (idl_iface_implements). */
static struct { JSClassID cls, brand; } g_implements[4];
static int g_implements_n;

void idl_iface_implements(JSClassID cls, JSClassID brand)
{
    DCHECK(cls != 0 && brand != 0 && cls != brand, "a class was said to implement a brand with no class, or itself");
    CHECK(g_implements_n < (int)(sizeof g_implements / sizeof g_implements[0]),
          "more classes implement another class's brand than the table holds");
    g_implements[g_implements_n].cls = cls;
    g_implements[g_implements_n].brand = brand;
    g_implements_n++;
}

void idl_iface_implements_reset(void)
{
    g_implements_n = 0;
}

static bool idl_is_iface(JSValueConst v, JSClassID iface)
{
    JSClassID c = JS_GetClassID(v);

    DCHECK(iface != 0, "an interface brand test was made with no class to brand against");
    if (c == iface) return true;
    for (int i = 0; i < g_implements_n; i++)
        if (g_implements[i].cls == c && g_implements[i].brand == iface) return true;
    return false;
}

static bool idl_is_integer(IdlArgType t)
{
    return t == IDL_LONG || t == IDL_UNSIGNED_LONG || t == IDL_UNSIGNED_SHORT ||
           t == IDL_UNSIGNED_SHORT_CLAMP ||
           t == IDL_LONG_LONG || t == IDL_UNSIGNED_LONG_LONG || t == IDL_LONG_LONG_CLAMP ||
           t == IDL_UNSIGNED_LONG_ENFORCE || t == IDL_UNSIGNED_LONG_LONG_ENFORCE ||
           t == IDL_LONG_ENFORCE;
}


int64_t idl_integer_of(IdlArgType t, double x)
{
    switch (t) {
    case IDL_LONG:            return idl_int_convert(x, 32, true,  false);
    case IDL_UNSIGNED_LONG:   return idl_int_convert(x, 32, false, false);
    case IDL_UNSIGNED_SHORT:  return idl_int_convert(x, 16, false, false);
    case IDL_UNSIGNED_SHORT_CLAMP: return idl_int_convert(x, 16, false, true);
    case IDL_LONG_LONG:       return idl_int_convert(x, 64, true,  false);
    case IDL_UNSIGNED_LONG_LONG: return idl_int_convert(x, 64, false, false);
    default:
        DCHECK(t == IDL_LONG_LONG_CLAMP, "a non-integer type reached the integer conversion");
        return idl_int_convert(x, 64, true, true);
    }
}

/* Whether `t` is §3.2.10 DOMString, §3.2.11 ByteString or §3.2.12 USVString, or §3.2.20 over one: the
   conversions a body reads an unknown's bytes through. */
static bool idl_type_is_string(IdlArgType t)
{
    switch (t) {
    case IDL_DOMSTRING:
    case IDL_BYTESTRING:
    case IDL_USVSTRING:
    case IDL_DOMSTRING_NULLABLE:
    case IDL_USVSTRING_NULLABLE:
        return true;
    default:
        return false;
    }
}

/* Every type whose conversion IS ToNumber, integer or not. They share one request and differ only in what is
   done with the double it answers, which is what makes them one branch rather than two. */
static bool idl_is_numeric(IdlArgType t)
{
    return idl_is_integer(t) || t == IDL_UNRESTRICTED_DOUBLE || t == IDL_DOUBLE || t == IDL_FLOAT;
}

/* §3.2.20 Nullable types — T? OVER A NUMERIC INNER TYPE: the INNER type, or IDL_ANY for a row that is not one.
   It is a MAPPING rather than a predicate because every caller needs the inner type after a true answer, and
   asking twice — once whether the row is nullable and once which type it wraps — is two answers to one question
   that are free to disagree. A row added to idl_args.h without an arm here answers IDL_ANY and therefore crosses
   unconverted, which the member loop's own assert is what turns loud. */
static IdlArgType idl_numeric_nullable_inner(IdlArgType t)
{
    if (t == IDL_DOUBLE_NULLABLE) return IDL_DOUBLE;
    if (t == IDL_LONG_LONG_NULLABLE) return IDL_LONG_LONG;
    return IDL_ANY;
}

/* WEB IDL §3.2.5 "float"'s ROUNDING, AND ITS REFUSAL, over the double ToNumber produced. Steps 3 and 4 are the
   round-to-nearest-even the C cast performs on every target this engine builds for — IEEE 754 says the default
   rounding is roundTiesToEven and `-frounding-math` is not in the flags — so the cast IS the step rather than
   an approximation of it, and what has to be written out is step 5: a finite `x` whose nearest single is an
   infinity is a TypeError and not an infinity. `isfinite(x)` above has already refused NaN and the infinities,
   so the only way `(float)x` is non-finite here is that step. */
static bool idl_float_round(double x, double *out)
{
    float y = (float)x;

    if (!isfinite((double)y))
        return false;
    *out = (double)y;
    return true;
}

/* §3.2.4.8's `unsigned long long` AS THE MAGNITUDE IT IS. Public because a conversion that happens OUTSIDE this
   machine needs the same answer: File System §2.5's write algorithm reads `position` and `size` off a page
   dictionary with its own request and then converts what it got, and a second copy of this arithmetic is a
   second chance to hand an algorithm a negative size the spec has no step for. */
double idl_unsigned_long_long_of(double x)
{
    int64_t wrapped = idl_integer_of(IDL_UNSIGNED_LONG_LONG, x);

    return wrapped < 0 ? (double)(uint64_t)wrapped : (double)wrapped;
}

/* The value a numeric type places, given the double ToNumber produced. */
static JSValue idl_num_of(JSContext *ctx, IdlArgType t, double x)
{
    if (t == IDL_UNRESTRICTED_DOUBLE) return JS_NewFloat64(ctx, x);
    /* §3.2.7: "if V is NaN, +Infinity or -Infinity, then throw a TypeError". The two call sites below place
       what this returns and check it for the exception, so a restricted double is refused by the TYPE. */
    if (t == IDL_DOUBLE) {
        if (!isfinite(x))
            return JS_ThrowTypeError(ctx, "the provided double value is non-finite");
        return JS_NewFloat64(ctx, x);
    }
    /* Web IDL §3.2.5 "float" — the restricted refusal above and then the rounding into single precision. The
       two throws are ONE sentence to a page (each says `the value is not a float`) and two different steps, so
       the message says which: a non-finite input is step 2 and a finite one whose nearest single is not finite
       is step 5, and only the second is a value a `double` member would have accepted. */
    if (t == IDL_FLOAT) {
        double y;

        if (!isfinite(x))
            return JS_ThrowTypeError(ctx, "the provided float value is non-finite");
        if (!idl_float_round(x, &y))
            return JS_ThrowTypeError(ctx, "the provided float value is outside the range of a float");
        return JS_NewFloat64(ctx, y);
    }
    /* §3.3.6 [EnforceRange]'s ARM of §3.2.4.9 Abstract operations' ConvertToInt, which is four of that
       algorithm's own steps and not a bound this file chose: "If x is NaN, +∞, or −∞, then throw a TypeError";
       "Set x to IntegerPart(x)" (itself "floor(abs(n))", negated when n < 0); "If x < lowerBound or
       x > upperBound, then throw a TypeError"; "Return x". Each type carrying the attribute STATES ITS OWN
       BOUNDS here rather than sharing a width parameter, because the whole point of the attribute is that the
       range is part of the TYPE. */
    /* THE SAME FOUR STEPS AT §3.2.4.5's BOUNDS, which the type states rather than sharing a width. */
    if (t == IDL_LONG_ENFORCE) {
        if (!isfinite(x))
            return JS_ThrowTypeError(ctx, "the provided value is non-finite and its argument enforces a range");
        x = (x < 0 ? -1.0 : 1.0) * floor(fabs(x));
        if (x < -2147483648.0 || x > 2147483647.0)
            return JS_ThrowTypeError(ctx, "the provided value is outside the range of a long");
        return JS_NewInt64(ctx, (int64_t)x);
    }
    if (t == IDL_UNSIGNED_LONG_ENFORCE) {
        if (!isfinite(x))
            return JS_ThrowTypeError(ctx, "the provided value is non-finite and its argument enforces a range");
        x = (x < 0 ? -1.0 : 1.0) * floor(fabs(x));
        if (x < 0 || x > 4294967295.0)
            return JS_ThrowTypeError(ctx, "the provided value is outside the range of an unsigned long");
        return JS_NewInt64(ctx, (int64_t)x);
    }
    /* THE SAME FOUR STEPS AT bitLength 64, WHOSE UPPER BOUND IS 2**53-1 AND NOT 2**64-1 — that is
       §3.2.4.9 Abstract operations' own FIRST step ("If bitLength is 64, then:" — the bound it sets there is
       written as a superscript), stated so a [EnforceRange] or [Clamp] `long long` is "representable in
       JavaScript's Number type as unambiguous integers". A 2**64-1 bound would accept values a browser refuses
       at the type, and IntegerPart runs BEFORE the bounds test, so a fractional value is truncated and never
       refused. The result is at most 2**53-1, so unlike the plain `unsigned long long` above it fits an
       int64_t exactly and needs no magnitude-through-a-double. */
    if (t == IDL_UNSIGNED_LONG_LONG_ENFORCE) {
        if (!isfinite(x))
            return JS_ThrowTypeError(ctx, "the provided value is non-finite and its argument enforces a range");
        x = (x < 0 ? -1.0 : 1.0) * floor(fabs(x));
        if (x < 0 || x > 9007199254740991.0)
            return JS_ThrowTypeError(ctx,
                                     "the provided value is outside the range of an unsigned long long whose "
                                     "argument enforces a range");
        return JS_NewInt64(ctx, (int64_t)x);
    }
    /* AN `unsigned long long` DOES NOT FIT IN AN int64_t, and the half of its range that does not is exactly
       the half a page reaches by writing a negative: §3.2.4.8's conversion of -1 is 2**64-1, which as an int64_t
       is the bit pattern -1 again, so handing it back through JS_NewInt64 would undo the whole conversion. The
       value the member receives is a JS NUMBER either way, and a double holds the magnitude (to the same 53
       bits of precision `Number(2n**64n-1n)` has), so the unsigned type places one. */
    if (t == IDL_UNSIGNED_LONG_LONG) return JS_NewFloat64(ctx, idl_unsigned_long_long_of(x));
    return JS_NewInt64(ctx, idl_integer_of(t, x));
}

/* THE NUMBER A CONVERTED NUMERIC ARGUMENT DENOTES — see the contract in idl_args.h. */
int idl_number_of(JSContext *ctx, IdlArgType t, JSValueConst v, double *out)
{
    JSValue ex, conv;
    double x = 0;
    int r;

    DCHECK(idl_is_numeric(t),
           "idl_number_of was asked what a NON-NUMERIC IDL type denotes — the only conversion it runs is "
           "§3.2's ToNumber-and-width, so a type without one has no number for it to answer with");
    if (!concolic_is(v)) {
        DCHECK(JS_IsNumber(v),
               "a numeric IDL argument reached its body neither a Number nor unknown external input. An "
               "`undefined` here is §3.6 steps 15.4.1 and 16.1 NOT DECLARED: an optional argument whose IDL "
               "writes `= …` "
               "holds that value, and a position that never called idl_arg_default arrives ABSENT instead — "
               "declare the default beside idl_optional_from rather than reading the absence in the body");
        r = JS_ToFloat64(ctx, out, v);
        DCHECK(r >= 0, "ToNumber of an already-converted numeric argument threw — the declaration's conversion "
                       "produced this value, so nothing here can still run the page's code");
        return 1;
    }
    ex = concolic_example(ctx, v);
    if (!concolic_example_present(v)) {
        JS_FreeValue(ctx, ex);
        return 0;
    }
    DCHECK(!JS_IsObject(ex) && !JS_IsSymbol(ex),
           "an unknown numeric argument carries an OBJECT or a Symbol as its example, and §3.2's conversion "
           "begins with ToNumber — which on an object runs the page's own valueOf and therefore has to PARK, "
           "and on a Symbol throws. Building that means routing this conversion through the request machine "
           "in this file instead of answering it from C here");
    r = JS_ToFloat64(ctx, &x, ex);
    DCHECK(r >= 0, "ToNumber of an unknown's own example threw, and an example is a concrete primitive the "
                   "solver learned — so this is the example being a value ToNumber refuses, not the page's");
    JS_FreeValue(ctx, ex);
    conv = idl_num_of(ctx, t, x);
    DCHECK(!JS_IsException(conv),
           "§3.2's conversion of an unknown's EXAMPLE threw: `double` refuses a non-finite value (§3.2.7) and "
           "[EnforceRange] refuses one outside its range. That is one example landing on the throw arm while "
           "the unknown's DOMAIN still permits the success arm, so deciding the completion from it would "
           "decide it for every value the source can take. BOTH arms must run — ask solver_outcome over the "
           "value with two completions here, exactly as JSON.parse forks its SyntaxError arm");
    r = JS_ToFloat64(ctx, out, conv);
    DCHECK(r >= 0, "the converted example is not a number — idl_num_of places a Number for every numeric type");
    JS_FreeValue(ctx, conv);
    return 1;
}

/* The CONCOLIC_TYF_* type of the concrete example `ex`, so a conversion over an unknown reads an example only
   where the running flow's type facet admits it: a present arm taken against an example of `undefined` holds
   no bytes for the member, and computing from that example would invent them. */
static unsigned idl_example_type(JSContext *ctx, JSValueConst ex)
{
    if (JS_IsUndefined(ex)) return CONCOLIC_TYF_UNDEFINED;
    if (JS_IsNull(ex)) return CONCOLIC_TYF_NULL;
    if (JS_IsBool(ex)) return CONCOLIC_TYF_BOOLEAN;
    if (JS_IsString(ex)) return CONCOLIC_TYF_STRING;
    if (JS_IsSymbol(ex)) return CONCOLIC_TYF_SYMBOL;
    if (JS_IsNumber(ex)) return CONCOLIC_TYF_NUMBER;
    if (JS_IsBigInt(ex)) return CONCOLIC_TYF_BIGINT;
    return JS_IsFunction(ctx, ex) ? CONCOLIC_TYF_FUNCTION : CONCOLIC_TYF_OBJECT;
}

/* The numeric conversion `t` as its derivation is named: the section stating the type, and the extended
   attribute that changes its arithmetic. */
static const char *idl_numeric_op(IdlArgType t)
{
    switch (t) {
    case IDL_UNSIGNED_SHORT:             return "Web IDL §3.2.4.4 unsigned short";
    case IDL_UNSIGNED_SHORT_CLAMP:       return "Web IDL §3.2.4.4 unsigned short, §3.3.3 [Clamp]";
    case IDL_LONG:                       return "Web IDL §3.2.4.5 long";
    case IDL_LONG_ENFORCE:               return "Web IDL §3.2.4.5 long, §3.3.6 [EnforceRange]";
    case IDL_UNSIGNED_LONG:              return "Web IDL §3.2.4.6 unsigned long";
    case IDL_UNSIGNED_LONG_ENFORCE:      return "Web IDL §3.2.4.6 unsigned long, §3.3.6 [EnforceRange]";
    case IDL_LONG_LONG:                  return "Web IDL §3.2.4.7 long long";
    case IDL_LONG_LONG_CLAMP:            return "Web IDL §3.2.4.7 long long, §3.3.3 [Clamp]";
    case IDL_UNSIGNED_LONG_LONG:         return "Web IDL §3.2.4.8 unsigned long long";
    case IDL_UNSIGNED_LONG_LONG_ENFORCE: return "Web IDL §3.2.4.8 unsigned long long, §3.3.6 [EnforceRange]";
    case IDL_FLOAT:                      return "Web IDL §3.2.5 float";
    case IDL_DOUBLE:                     return "Web IDL §3.2.7 double";
    case IDL_UNRESTRICTED_DOUBLE:        return "Web IDL §3.2.8 unrestricted double";
    default:
        DFAIL("a numeric conversion was named for a type idl_is_numeric does not accept — the two are one list");
        return "Web IDL numeric conversion";
    }
}

/* Whether the numeric type `t` refuses some Number with a TypeError: §3.2.5's and §3.2.7's non-finite values
   and float's overflow, and §3.3.6 [EnforceRange]'s values outside the type's range. */
static bool idl_numeric_refuses(IdlArgType t)
{
    return t == IDL_FLOAT || t == IDL_DOUBLE || t == IDL_LONG_ENFORCE || t == IDL_UNSIGNED_LONG_ENFORCE ||
           t == IDL_UNSIGNED_LONG_LONG_ENFORCE;
}

/* The completions of a numeric conversion over unknown input, in outcome order: outcome 0 is the ordinary one. */
enum { IDL_NUM_PLACE, IDL_NUM_NULL, IDL_NUM_THROW };

/* See IDL_CONCOLIC_DERIVES. Web IDL §3.2.20 step 1 for a nullable row, then §3.2.4.9 ConvertToInt's step
   "Let x be ? ToNumber(V)" (or §3.2.5, §3.2.7 and §3.2.8's) and the type's arithmetic, over the unknown `v`
   (borrowed): one outcome fork asked as `ask` (the caller's storage, read by the driver after the return) over
   the completions the type facet and `t` admit. ToNumber throws for a BigInt or a Symbol; ToPrimitive over an
   unknown hands it back, as the ECMAScript operators take it. The placed Number is the unknown the conversion
   derives, its example the real conversion run on `v`'s where this flow's outcome is the example's own.
   Returns >0 (the caller returns it), 0 with *pout (owned; JS_NULL for the IDL null), or -1 with the TypeError
   live. */
static int idl_numeric_unknown(JSContext *ctx, JSStepHdr *hdr, IdlArgType t, JSValueConst v, const char *ask,
                               JSValue *pout)
{
    const unsigned nullish = CONCOLIC_TYF_NULL | CONCOLIC_TYF_UNDEFINED;
    const unsigned unnumbered = CONCOLIC_TYF_BIGINT | CONCOLIC_TYF_SYMBOL;
    IdlArgType inner = idl_numeric_nullable_inner(t), nt = inner != IDL_ANY ? inner : t;
    unsigned ty = concolic_operand_types(v), nulls = inner != IDL_ANY ? nullish : 0;
    int outs[3], n = 0, real = JS_OUTCOME_REAL_UNSTATED, ex_out = -1, arm = 0, r;
    JSValue conv = JS_UNDEFINED;

    DCHECK(concolic_is(v), "a numeric conversion's unknown arm was asked of a value this flow determined");
    DCHECK(idl_is_numeric(nt), "idl_numeric_unknown was asked of a type that is neither numeric nor a nullable "
                               "numeric — idl_concolic_rule's DERIVES rows are those");
    DCHECK(ty != 0, "an unknown reached a numeric conversion with a type facet that admits no type — the flow "
                    "that excluded every type is infeasible and should have been pruned there");
    if (ty & ~unnumbered & ~nulls) outs[n++] = IDL_NUM_PLACE;
    if (ty & nulls) outs[n++] = IDL_NUM_NULL;
    if ((ty & unnumbered) || (idl_numeric_refuses(nt) && (ty & ~unnumbered & ~nulls))) outs[n++] = IDL_NUM_THROW;
    if (concolic_example_present(v)) {
        JSValue ex = concolic_example(ctx, v);
        double x;

        if (!(idl_example_type(ctx, ex) & ty)) {
            JS_FreeValue(ctx, ex);
            ex = JS_UNINITIALIZED;   /* the facet excludes it: no outcome is computed from it */
        }

        /* An Object example is a structured record, whose ToNumber would run the page's valueOf: no outcome is
           computed from it. */
        if (JS_IsUninitialized(ex)) {
            /* no example this flow may read */
        } else if (nulls && (JS_IsNull(ex) || JS_IsUndefined(ex))) {
            ex_out = IDL_NUM_NULL;
        } else if (!JS_IsObject(ex)) {
            if (JS_ToFloat64(ctx, &x, ex) < 0 || JS_IsException(conv = idl_num_of(ctx, nt, x))) {
                JS_FreeValue(ctx, JS_GetException(ctx));
                conv = JS_UNDEFINED;
                ex_out = IDL_NUM_THROW;
            } else {
                ex_out = IDL_NUM_PLACE;
            }
        }
        JS_FreeValue(ctx, ex);
    }
    for (int i = 0; i < n; i++)
        if (outs[i] == ex_out) real = i;
    DCHECK(ex_out < 0 || real >= 0, "an unknown's held example takes a numeric conversion's completion its own "
                                    "type facet excludes — the example and the facet are two readings of one "
                                    "value in one flow");
    DCHECK(n > 0, "a numeric conversion over unknown input admitted no completion");
    if (n > 1) {
        r = step_fork_run(ctx, hdr, v, ask, n, real, &arm);
        if (r) { JS_FreeValue(ctx, conv); return r; }
    }
    switch (outs[arm]) {
    case IDL_NUM_NULL:
        JS_FreeValue(ctx, conv);
        if (n > 1) concolic_type_facet_file(v, nullish);
        *pout = JS_NULL;
        return 0;
    case IDL_NUM_THROW:
        JS_FreeValue(ctx, conv);
        if (n > 1 && !idl_numeric_refuses(nt)) concolic_type_facet_file(v, unnumbered);
        JS_ThrowTypeError(ctx, "the value is not convertible to %s", idl_numeric_op(nt));
        return -1;
    default:
        break;
    }
    if (n > 1) concolic_type_facet_file(v, CONCOLIC_TYF_ALL & ~unnumbered & ~nulls);
    if (ex_out != IDL_NUM_PLACE) {
        JS_FreeValue(ctx, conv);
        conv = JS_UNDEFINED;
    }
    *pout = concolic_builtin_hook(ctx, v, idl_numeric_op(nt), conv);
    concolic_type_fix(*pout, CONCOLIC_TYF_NUMBER);
    return 0;
}

/* Web IDL §3.2.15 Interface types over the unknown `v` (borrowed), under §3.2.20 Nullable types where
   `nullable`. A concolic is no platform object and implements no interface, so its completions are the IDL null
   (outcome 0: null or undefined, where the row is nullable and the type facet admits them) and §3.2.15's
   TypeError (every other type), one outcome fork asked as `ask` (the caller's storage) where both are feasible.
   `subj` names the position in the TypeError. Returns >0 (the caller returns it), 0 with *pout JS_NULL, or -1
   with the TypeError live. */
static int idl_interface_unknown(JSContext *ctx, JSStepHdr *hdr, bool nullable, JSValueConst v, const char *ask,
                                 const char *subj, JSValue *pout)
{
    const unsigned nullish = CONCOLIC_TYF_NULL | CONCOLIC_TYF_UNDEFINED;
    unsigned ty = concolic_operand_types(v), nulls = nullable ? ty & nullish : 0;
    int real = JS_OUTCOME_REAL_UNSTATED, arm = 1, r;

    DCHECK(concolic_is(v), "an interface conversion's unknown arm was asked of a value this flow determined");
    DCHECK(ty != 0, "an unknown reached an interface conversion with a type facet that admits no type — the flow "
                    "that excluded every type is infeasible and should have been pruned there");
    if (nulls && (ty & ~nullish)) {
        if (concolic_example_present(v)) {
            JSValue ex = concolic_example(ctx, v);

            if (idl_example_type(ctx, ex) & ty) real = (JS_IsNull(ex) || JS_IsUndefined(ex)) ? 0 : 1;
            JS_FreeValue(ctx, ex);
        }
        r = step_fork_run(ctx, hdr, v, ask, 2, real, &arm);
        if (r) return r;
        concolic_type_facet_file(v, arm == 0 ? nullish : CONCOLIC_TYF_ALL & ~nullish);
    } else if (nulls) {
        arm = 0;
    }
    if (arm == 0) {
        *pout = JS_NULL;
        return 0;
    }
    JS_ThrowTypeError(ctx, "%s does not implement its interface: unknown input is no platform object", subj);
    return -1;
}

/* Whether the string ToString produced is one of the enumeration's values. 1 yes, 0 no, -1 with an exception
   live (the string could not be read). */
static int idl_enum_has(JSContext *ctx, JSValueConst v, const char *const *values)
{
    const char *s = JS_ToCString(ctx, v);
    int i, has = 0;

    DCHECK(values != NULL, "an IDL_ENUM member was declared with no value list — the list IS the type");
    if (!s) return -1;
    for (i = 0; values[i] && !has; i++) has = !strcmp(s, values[i]);
    JS_FreeCString(ctx, s);
    return has;
}

/* §3.2.18's ENUMERATION check, over the string ToString produced. Returns -1 with a TypeError live. */
static int idl_enum_check(JSContext *ctx, JSValueConst v, const char *const *values, const char *member)
{
    const char *s;
    int has = idl_enum_has(ctx, v, values);

    if (has != 0) return has > 0 ? 0 : -1;
    s = JS_ToCString(ctx, v);
    if (!s) return -1;
    JS_ThrowTypeError(ctx, "'%s' is not a valid value for the enumeration member %s", s, member);
    JS_FreeCString(ctx, s);
    return -1;
}

/* Web IDL §3.2.18 Enumeration types over an unknown: a fork rather than a coercion, because the type's domain is
 * finite and declared. The conversion completes in one of the N strings `values` lists, or in the one world
 * where S is not one of them; the strings reaching that world differ in nothing behind this boundary observes,
 * so one arm stands for all of them, and dropping it would delete a world nothing contradicted.
 * See idl_args.h's idl_concolic_rule for why crossing is not the cure.
 *
 * What the not-a-value world does belongs to the caller: §3.2.18 step 2 throws a TypeError (idl_enum_refuse),
 * while §3.7.6 Attributes' setter returns undefined without running the setter (idl_setter_enum_ignored).
 * `real` is stated only from a String example; ToString on any other example would run the page's code, which
 * a fork declaration cannot issue. `op` names the site, so two enumeration asks in one machine get distinct
 * fork_ask_keys. `over` is borrowed for the length of the request.
 * Returns JS_STEP_FORK (the caller returns it), or 0 with either *pout the chosen value (owned by the caller)
 * and *not_a_value false, or *pout undefined and *not_a_value true; -1 on OOM. */
static int idl_enum_fork(JSContext *ctx, JSStepHdr *hdr, JSValueConst over, const char *op,
                         const char *const *values, JSValue *pout, bool *not_a_value)
{
    int n = 0, real = JS_OUTCOME_REAL_UNSTATED, arm = 0, r;
    JSValue ex;

    DCHECK(values != NULL, "an IDL_ENUM member or position was declared with no value list — the list IS the "
                           "type, and over unknown external input it is also the set of worlds to fork over");
    DCHECK(concolic_is(over), "§3.2.18's fork was asked over a value this flow determined — that value takes "
                              "step 1's ToString and step 2's membership check, which run here as they always "
                              "did; only an unknown has worlds to enumerate");
    while (values[n]) n++;
    DCHECK(n > 0, "an enumeration declared an EMPTY value list — §3.2.18 step 2 would then refuse every string "
                  "there is, so the type names no world the conversion can complete in");

    /* The arm a real session takes, by §3.2.18's own membership test on the String example the value carries;
       real == n is the not-a-value arm. */
    ex = concolic_example(ctx, over);
    if (JS_IsString(ex)) {
        const char *c = JS_ToCString(ctx, ex);
        CHECK(c != NULL, "OOM reading the string example of a value §3.2.18 is about to fork over");
        for (real = 0; real < n && strcmp(c, values[real]) != 0; real++)
            ;
        JS_FreeCString(ctx, c);
    }
    JS_FreeValue(ctx, ex);

    r = step_fork_run(ctx, hdr, over, op, n + 1, real, &arm);
    if (r) return r;
    DCHECK(arm >= 0 && arm <= n,
           "§3.2.18's fork came back standing at an arm the enumeration does not have — the completions are "
           "the declared values and the one world where S is not among them");
    *not_a_value = arm == n;
    if (*not_a_value) { *pout = JS_UNDEFINED; return 0; }
    *pout = JS_NewString(ctx, values[arm]);
    if (JS_IsException(*pout)) { *pout = JS_UNDEFINED; return -1; }
    return 0;
}

/* Web IDL §3.2.18 Enumeration types step 2, "If S is not one of E's enumeration values, then throw a
   TypeError", on the fork's not-a-value arm. The string is not spellable there, so the message names the
   member or argument `subject` describes. Returns -1 with the TypeError live. */
static int idl_enum_refuse(JSContext *ctx, const char *subject)
{
    JS_ThrowTypeError(ctx, "the value of %s is not one of the enumeration's values", subject);
    return -1;
}

/* THE POOL IS CHUNKED, AND HAS NO CEILING. It was one fixed array sized "for the whole platform surface", which
   is a number nobody can know: every reflected content attribute is a declaration and HTML's per-tag interfaces
   contribute about 190 between them, so the surface grows with every component built — and the ceiling was
   reached by the six members of Headers, a component whose entire job is one header list. A ceiling on how much
   of the platform this engine may implement is a cap on the work, and it fails at INSTALL time, which is the
   worst place to find out.
   It could not simply be realloc'd: JS_RegisterStepDef BORROWS the definition, so a definition that MOVES leaves
   every registered id pointing at freed memory. So the pool is a list of BLOCKS that are allocated on demand and
   never moved — an address handed out stays valid for the life of the runtime, which is the property the borrow
   needs, and there is nothing left to run out of. */
#define IDL_POOL_CHUNK 128

/* §3.6 steps 15.4.1 and 16.1's DEFAULT VALUE AT ONE POSITION — see idl_args.h's idl_arg_default for why
   the rule is two clauses and not one. Stated in the same two fields IdlDictMember already uses for
   a dictionary member's: the KIND, and the string the IDL wrote for the one kind that carries one. It is a
   struct rather than two parallel arrays so that a member's positions cannot be described half in one and half
   in the other. */
typedef struct {
    IdlDictDefault kind;
    const char    *str;
} IdlArgDefault;

/* §3.2.26 Buffer source types STEP 1's `T` AT ONE POSITION, and the two §3.3 extended attributes steps 3 and 4
   turn on — see idl_typed_array. A struct rather than three parallel arrays for the reason IdlArgDefault is
   one: a position cannot be described half in one array and half in another. `kind` is a JSTypedArrayEnum, or
   -1 for a position that declared none — which is every position of every member that declares no
   IDL_TYPED_ARRAY, and is what idl_args_seal reads to catch a position that declared the type and not the T. */
typedef struct {
    int16_t kind;
    bool    allow_shared;
    bool    allow_resizable;
} IdlTypedArrayDecl;

/* §3.2.15 Interface types' `I` AT ONE POSITION — see idl_arg_iface. A struct rather than two parallel arrays
   for the reason IdlArgDefault is one: a position cannot be described half in one array and half in another,
   and here the halves are the TEST and the name the TypeError it throws is about. `is == NULL` is a position
   that stated none, which is every position of every member that never calls idl_arg_iface. */
typedef struct {
    bool      (*is)(JSContext *ctx, JSValueConst v);
    const char *iface;
} IdlArgIface;

typedef struct {
    IdlSetter  setter;      /* set instead of `body` for a plain attribute setter */
    /* Web IDL §3.7.6 Attributes: this member is an attribute's setter, plain or step. Its enumeration
       conversion ignores a non-value (idl_setter_enum_ignored) where every other position throws. */
    bool       attribute_setter;
    bool       null_to_empty;
    IdlBody    body;
    /* THE DECLARED TYPES, ALLOCATED, one per position the IDL lists. It was `IdlArgType[IDL_MAX_DECLARED]`
       with a CHECK — the ceiling-as-detector this pool has now replaced three times (the member array, the
       dictionary atoms, and this) — and the members it kept out were real: `initMouseEvent` declares fifteen
       arguments and `initKeyboardEvent` ten, so both were ABSENT from the platform and both named this array
       as the reason. The list is COPIED at declaration (a caller may pass a stack array), never moved, and
       freed with the pool. */
    IdlArgType *types;
    int        nargs;      /* how many the IDL lists; a variadic tail repeats the last */
    /* THE FIRST OPTIONAL ARGUMENT's index. §3.6 resolves an `undefined` passed for an optional argument with
       no default as the argument being ABSENT — `new URL("aaa:b", undefined)` is a one-argument call, not a
       call with the base "undefined". Declared per member rather than assumed, because the same undefined at a
       REQUIRED position is the string "undefined" and collapsing the two is wrong in one direction or the
       other. Its "there are none" value is `nargs` — one past the member's own last position, so a member that
       does not declare it converts every position it lists. It was IDL_MAX_DECLARED + 1, a sentinel that could
       only exist while there was a ceiling to derive it from, and that named a position no member had. */
    int        first_optional;
    /* §3.6's LENGTH-DIFFERING OVERLOAD SPLIT, as the two numbers steps 3-4 and step 15.3 need and the
       declaration's single `first_optional` cannot carry. `split_at` is the LAST POSITION THE SHORTER ENTRY
       DECLARES, or -1 for the members that declare none — which is nearly all of them. It arrives one of two
       ways and means the same thing either way: READ OFF THE TYPE LIST where the two entries also differ in
       TYPE there (idl_type_is_length_split), or STATED by idl_overload_length_split_at where they share it and
       the type list therefore cannot say. Only the first of those makes step 15.2's type a second question —
       see the conversion loop's `step4_only_longer`.
       `split_longer_optional` is the LONGER entry's OWN first optional position, declared through
       idl_overload_split_optional_from and asserted present at the seal, because the entry that survives
       steps 3-4 is the one whose optionality step 15.3 reads and the shorter entry's is the wrong list.
       `has_split` IS WHETHER THERE IS ONE AND `split_at` IS WHERE, WHICH USED TO BE ONE `int` ANSWERING BOTH
       — the §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS shape, with -1 doing duty as "no split" and as "the
       shorter entry declares NO POSITIONS". They agreed for every member that existed because every declared
       split's shorter entry had at least one argument, and the stricter question (is there a split) owned the
       sentinel while the looser one lost with nothing to say it had been asked. HTML §4.10.7 "The select
       element"'s `remove()` is the member where they differ: its two entries are `remove()` and
       `remove(long index)`, so the shorter one ends BEFORE position 0 and its `split_at` is -1 — a real
       position-before-the-list, exactly as `first_optional`'s "there are none" is one PAST it. */
    int        split_at;
    bool       has_split;
    int        split_longer_optional;
    /* §3.6's DISTINGUISHING ARGUMENT INDEX — step 8's `d`, and a SECOND number from `split_at` however alike
       they read. `split_at` is where the SHORTER entry ENDS, which steps 3-4 remove an entry by; this is where
       the entries' TYPES first differ, which step 12 reads a value at. They coincided for every member declared
       before one differed at index 0 and ended at index 2, and while they did, every assert over `split_at`
       was silently an assert about `d` as well. -1 is a member with no value-resolved split, which is nearly
       all of them: read off the type list at declaration wherever a value-split row names the position, and
       stated by idl_overload_distinguishing_at where it cannot. */
    int        distinguishing;
    /* §3.6 STEPS 15.4.1 AND 16.1's DEFAULT VALUES, one entry per position the IDL lists — see
       idl_arg_default. NULL for a
       member declaring none, which is nearly all of them; allocated by the first declaration that names one,
       and freed with the pool exactly as `types` is. A position whose entry is IDL_DEFAULT_NONE has no default,
       which is what §3.6's absent rule is for. */
    IdlArgDefault *arg_dflts;
    /* §3.2.26's `T` AND ITS §3.3 ATTRIBUTES, one entry per position the IDL lists — see idl_typed_array. NULL
       for a member that declares no IDL_TYPED_ARRAY position, which is nearly all of them; allocated by the
       first declaration that names one and freed with the pool exactly as `arg_dflts` is. */
    IdlTypedArrayDecl *arg_views;
    /* §3.2.15's `I` AT EACH POSITION THAT OVERRODE THE MEMBER-WIDE BRAND — see idl_arg_iface. One entry per
       position the IDL lists; NULL for a member that stated none, which is nearly all of them, allocated by
       the first idl_arg_iface and freed with the pool exactly as `arg_views` is. A position whose entry has no
       predicate falls back to `iface`/`iface_narrow` below, which is the shape and the reason
       IdlDictMember::iface's zero has. */
    IdlArgIface *arg_ifaces;
    int        magic;
    /* An IDL_DICT argument's members, and their names INTERNED at registration. The atom must be live at both
       the request and the answer — step_getprop_run is handed it twice, with a suspension in between — so it
       cannot be created per read. The names are static strings known when the member declares itself, so one
       intern per member serves every call. */
    /* THE ATOM ARRAY IS ALLOCATED, not inline. It was `JSAtom[IDL_MAX_DICT]` with a CHECK, which is the
       ceiling-as-detector this pool already replaced once: RequestInit declares eleven members and the
       platform's largest declares more, so a fixed six was a number that a real interface walks past. The
       array is malloc'd per member and freed with the pool. */
    const IdlDictMember *dict;
    JSAtom    *dict_atoms;
    int        dict_n;
    /* HOW MANY NESTED-CONVERSION FRAMES this member's declared types need — the depth of its type TREE, worked
       out once at declaration (idl_members_depth) and the reason the state's size is per-member. It is not a
       bound on the page's data: a `sequence<(DOMString or D)>` ends where D's own members stop naming another
       one, so a page nesting its arrays deeper converts no deeper. Zero for every member that declares none. */
    uint8_t    conv_depth;
    /* A member whose algorithm is itself page code runs as a STEP once the conversions are done — see
       idl_method_id_step. Its state lives immediately after this machine's, which is why the def's size is
       per-member and not a constant. */
    const IdlStepDecl *step;
    /* THE STAGE LABELS THIS MEMBER'S DEFINITION POINTS AT, owned here because they are two lists joined: the
       three stages this machine owns, and the ones the member's own algorithm declares. Built once per member at
       declaration and freed with the pool — the definition BORROWS it, exactly as JS_RegisterStepDef borrows
       the definition. NULL for a member that declares no steps, which is what "not converted" is. */
    const char **steps;
    /* HOW MANY OF THEM ARE THE MEMBER'S OWN — which is where the `[CEReactions]` epilogue's stage sits, since
       it is appended after the member's last. Kept beside the list rather than re-counted at each use: a
       NULL-terminated array counted in two places is two statements of one number. */
    int        nsteps;
    bool       variadic;    /* the last declared type applies to every argument from there on */
    /* WEB IDL §3.7.7's PROMISE RETURN TYPE — see idl_returns_promise. It is a fact about the member's
       DECLARATION and not about its body, which is why it lives here and not on IdlStepDecl. */
    bool       returns_promise;
    JSClassID  iface;       /* the brand an IDL_STRING_UNLESS_IFACE position tests against */
    /* THE NARROWING half of that brand — see idl_iface_narrow. NULL for a member whose interface a class id
       already names exactly, which is most of them. */
    bool     (*iface_narrow)(JSValueConst v);
    /* §3.2.18's VALUE LIST AT EACH POSITION WHOSE TYPE ADMITS AN ENUMERATION — see idl_arg_enum. One entry per
       position the IDL lists; NULL for a member that declares no such position, which is nearly all of them,
       allocated by the first idl_arg_enum and freed with the pool exactly as `arg_ifaces` is. It was ONE list
       per member, which could not say what Web Cryptography §14.3.9 The importKey method's IDL says — a
       KeyFormat at position 0 and a sequence<KeyUsage> at position 4 — so the second was checked in the
       member's body, which is the per-body copy of a rule this machine exists to have one of. */
    const char *const **arg_enums;
    const char *name;       /* what to call this member in a diagnostic; set when it is installed */
    /* WEB IDL §3.5 Security's THIRD INPUT for this member — "method", "getter" or "setter" — plus the one
       value §3.5 has no name for, because the member is not one of the three: a CONSTRUCTOR. It is stated at
       the MINT and not at the call, which is the whole point of it: `idl_step_function` mints an operation,
       `idl_mint_accessor` mints an attribute's getter or its setter, and `idl_step_constructor` mints
       something §3.7.7 Operations' create an operation function never runs at all. Asking the question at the
       call site instead would be a per-member `if` over a receiver, which is exactly what HTML §7.2.1's own
       failure mode is — see window_proxy.c's §7.2.1.1 Integration with IDL. */
    uint8_t    sec_kind;
    /* WEB IDL §3.7 Interfaces' implementation-check an object, its `interface` INPUT — "If object does not
       implement interface, then throw a TypeError". Stated at the DECLARATION beside the argument types,
       because it is the same kind of fact they are: what this member accepts. The predicate is the component's
       own (`idb_object_store_is`, `element_of_value`), never a class comparison — see idl_this_iface for why a
       class cannot answer "implements" for an interface anything inherits from.
       NULL is the member that has not stated one; see idl_implementation_check for what that means and what
       remains to be converted. */
    bool     (*this_is)(JSValueConst v);
    /* The interface's IDL identifier, for the TypeError §3.7 step 3 throws. Set with the predicate and never
       without it — a name with no test to go with it is a message about a check nobody makes. */
    const char *this_iface;
    /* Minted by idl_step_constructor: Web IDL §3.7.1's default construct steps, so the machine performs §3.8's
       prototype read at IDL_STEP_CREATE. False for every other mint, idl_step_constructor_overridden's
       included. */
    bool       constructs;
    bool       ctor_minted;   /* a constructor mint has stated `constructs` */
} IdlMember;

/* The four values of that field. IDL_SEC_NONE is FIRST so a zeroed pool entry is "not one of §3.5's three",
   which is the only value that is safe to have by accident: it asks no security check at all, and a member
   that reached its step without going through a mint is already a DCHECK at the top of the step. */
enum { IDL_SEC_NONE = 0, IDL_SEC_METHOD, IDL_SEC_GETTER, IDL_SEC_SETTER };

/* The three stages every declared member passes through before its own algorithm starts, and they are stages
   rather than bookkeeping because a flow RESTS at each: the second is where a page's `toString` or a Proxy's
   get trap runs, and the third is a constructor's read of NewTarget's `prototype`, which is the page's class
   or a Proxy — so a member parked there is parked inside the page's code with its own algorithm not yet begun.
   A member that is not a constructor passes the third in no step. Naming them here rather than in each member
   is the same rule as everything else in this file — one declaration, no per-member line to forget — and it
   is why IDL_STEP_FIRST is 3. */
static const char *const IDL_PROLOGUE_STEPS[] = {
    "Web IDL §3.6 (the operation's argument count: fewer than the required ones is a TypeError)",
    "Web IDL §3.6 (converting each passed argument to its declared IDL type)",
    "Web IDL §3.7.1 Interface object's construct steps (internally create a new object implementing the "
    "interface: Web IDL §3.8's Get(newTarget, \"prototype\"))",
};
#define IDL_STEP_CREATE (IDL_STEP_FIRST - 1)
/* The two are one number seen from two sides — how many stages this machine owns, and where a member's own
   stages begin — so they agree at COMPILE time rather than by a comment asking them to. A member's steps would
   otherwise be joined on at the wrong base and every label would name the step next door. */
typedef char idl_prologue_matches_step_first[
    (sizeof IDL_PROLOGUE_STEPS / sizeof *IDL_PROLOGUE_STEPS) == IDL_STEP_FIRST ? 1 : -1];

/* AND THE STAGES EVERY DECLARED MEMBER PASSES THROUGH AFTER ITS OWN ALGORITHM ENDS. HTML §4.13.6 replaces
   the steps of every `[CEReactions]` operation and setter with: push an element queue, run the member's own
   steps, pop the queue, INVOKE the reactions in it, then return. Step 4 is the page's code — a custom element
   constructor or a lifecycle callback — so it is a rest point, and it is appended to every member's stage list
   for the same reason the prologue's two are prepended: this machine is the one point every declared member
   converges on, and a per-member line would be a per-member line to forget. A member whose IDL carries no
   [CEReactions] never enqueues anything during its own steps, so its queue is empty and this stage is reached
   and left in one step. */
/* THREE OF THEM, because §4.13.6 step 1.3.1 SWITCHES on the reaction's type and the three arms rest at three
   different spec steps: a callback reaction parks inside a lifecycle callback, an UPGRADE reaction parks inside
   §4.13.5 step 8.3's Construct of the page's class, and a reaction that threw parks inside HTML §8.1.4.6's
   `error` event. One label for all three would name a resume point that means three things — which is exactly
   what a stage may not do, since a cold-tier resume reports it. The order IS custom_elements.h's CE_ARM_*, and
   custom_elements.c static-asserts the same pairing for the backup queue's copy. */
static const char *const IDL_EPILOGUE_STEPS[] = {
    "HTML §4.13.6 custom element reactions steps 3-4, invoke step 1.3.1 callback reaction (invoke the "
    "reaction's callback function with \"report\"), one reaction per step",
    "HTML §4.13.6 custom element reactions steps 3-4, invoke step 1.3.1 upgrade reaction — HTML §4.13.5 step "
    "10's catching list step 3 (constructing the definition's constructor with no arguments)",
    "HTML §4.13.6 custom element reactions steps 3-4, invoke step 1.3.1 (reporting the exception a reaction "
    "threw), which is HTML §8.1.4.6 report an exception",
};
#define IDL_EPILOGUE_NSTEPS ((int)(sizeof IDL_EPILOGUE_STEPS / sizeof *IDL_EPILOGUE_STEPS))

/* THE STAGES A MEMBER HAS WHEN IT DECLARES NO ALGORITHM OF ITS OWN — which is not "no stages". Every declared
 * member passes through the prologue and the epilogue whether or not anything runs between them, and a flow
 * RESTS in both (an argument's `toString`, a lifecycle callback), so those rest points need naming for exactly
 * the reason every other rest point does: a parked flow reports where it is, and a cold-tier resume resolves
 * that label back to a stage.
 *
 * This exists because the runtime now REFUSES a definition that declares neither (js_step_def_check, at
 * JS_RegisterStepDef), and the refusal caught something worth having caught. Both halves of the declaration
 * were being written AFTER the registration: a plain member never got one at all, and a step member got its
 * algorithm and its joined step list assigned to the pool entry once idl_method_id_step had returned from
 * idl_method_id_dict — so at the moment the runtime was handed the definition, EVERY member's was empty. The
 * fix belongs here rather than in the check, because a member whose only stages are the shared ones still has
 * stages, and answering the runtime with "none" was never true of any member.
 *
 * Built once, joined from the same two lists by the same loops rather than restated as a third literal — the
 * drift this file avoids everywhere else. This is the answer for a member that HAS no algorithm of its own, and
 * for no other member: a step member is built with its own joined list from the start and never wears this one
 * even briefly. It used to — the two were assigned here and replaced after the registration — which meant the
 * runtime checked this list and never saw the one the member would actually rest against. */
static const char *const *idl_plain_steps(void)
{
    static const char *joined[IDL_STEP_FIRST + IDL_EPILOGUE_NSTEPS + 1];
    int k;

    if (joined[0] != NULL) return joined;
    for (k = 0; k < IDL_STEP_FIRST; k++) joined[k] = IDL_PROLOGUE_STEPS[k];
    for (k = 0; k < IDL_EPILOGUE_NSTEPS; k++) joined[IDL_STEP_FIRST + k] = IDL_EPILOGUE_STEPS[k];
    joined[IDL_STEP_FIRST + IDL_EPILOGUE_NSTEPS] = NULL;
    return joined;
}
/* What that machine IS, for a member contributing no steps between the two shared ends. Named as the two
   standards that own those ends, because that is the whole of what runs: a plain member's own body executes
   inside one stage without resting, which is what makes it plain rather than a step machine. */
#define IDL_PLAIN_ALGORITHM \
    "Web IDL §3.6 (an operation's argument handling), inside HTML §4.13.6's custom element reactions steps"

/* The DOM layer's tree-steps edge — see idl_args.h. NULL until the DOM registers it, which is what the
   platform-less test builds and the pre-DOM boot look like. */
static const IdlTreeSteps *g_tree;

void idl_set_tree_steps(const IdlTreeSteps *ops)
{
    DCHECK(g_tree == NULL || g_tree == ops, "two components registered the tree-steps edge");
    g_tree = ops;
}

/* One block of the pool. The member and its definition live together because they are allocated together and
   indexed identically — two parallel block lists would be two chances to grow one and not the other. */
typedef struct { IdlMember m[IDL_POOL_CHUNK]; JSTrampStepDef d[IDL_POOL_CHUNK]; } IdlChunk;
static IdlChunk **g_chunks;
static int        g_nchunks;   /* BLOCKS ALLOCATED — a ceiling on what the pool could hold, never on what it HAS */
/* MEMBERS DECLARED. It is moved up here, beside the blocks, because the two are the pool's two sizes and the
   accessors below have to use the right one: a block is allocated whole, so `g_nchunks` covers indices no
   declaration ever made, and `g_n` is the only number that answers "did anybody declare this". */
static int        g_n;

/* Ensure the pool holds index `i`, allocating whole blocks. Called only from the declare path; every reader
   below asks for an index that path has already made. */
static void idl_pool_reserve(int i)
{
    while (i / IDL_POOL_CHUNK >= g_nchunks) {
        IdlChunk **c = lexbor_realloc(g_chunks, (size_t)(g_nchunks + 1) * sizeof *c);
        CHECK(c, "idl: OOM growing the member pool — a member that cannot be declared is an API the page cannot "
                 "call");
        g_chunks = c;
        g_chunks[g_nchunks] = lexbor_calloc(1, sizeof **g_chunks);
        CHECK(g_chunks[g_nchunks], "idl: OOM allocating a member-pool block");
        g_nchunks++;
    }
}
/* THE GUARD BELOW USED TO TEST `i / IDL_POOL_CHUNK < g_nchunks`, WHICH IS A DIFFERENT NUMBER FROM THE ONE ITS
   OWN MESSAGE NAMES, AND THE GAP BETWEEN THEM IS EXACTLY THE POPULATION THE CHECK EXISTS FOR. A block is
   allocated WHOLE, so `g_nchunks * IDL_POOL_CHUNK` is the pool's CAPACITY and `g_n` is what anybody declared;
   every index in between is a slot the pool owns and no declaration ever filled. `idx = g_n++` makes every id
   this file ever hands out strictly less than `g_n`, so the tighter test cannot refuse a caller that asked
   correctly — it is free, and it is the whole of the difference.
   WHO STANDS IN THE GAP: a FILE-SCOPE STATIC holding an id ACROSS AN AGENT. `idl_args_pool_free` puts `g_n`
   back to 0 and frees the blocks, so the next agent re-declares from index 0 and its pool is SHORTER for as
   long as it is still declaring — and a static that survived carries an index from the first agent's platform
   into the second's. Under the old predicate the blocks were often already big enough, so the read was ADMITTED
   and answered a member of whatever the new agent had grown into that slot; under this one it aborts, naming
   the file to register.
   core/fetch/body.c had written that failure down at its own site before this was fixed — "g_body_text_stepid
   keeps an index into a member pool ... and body_install's own DCHECK on it PASSES, installing whatever member
   the next agent's pool has grown into that slot under `textStream`" — so the defect was OBSERVED by one
   component and left as a property of the guard rather than repaired in it.
   THIS IS THE MISSING INVARIANT AND NOT N REWRITTEN CALLERS. 14 files hold an `idl_*_id` result in a
   file-scope static and register nothing with core/agent_state.h; one added total covers every one of them and
   every future spelling of the same mistake, where a per-file repair covers only the ones somebody found. */
static IdlMember *idl_member(int i)
{
    DCHECK(i >= 0 && i < g_n, "an IDL member was read at an index the pool never made — see the guard above: a "
                              "carried id from a previous agent lands here, and the file it came from owes "
                              "core/agent_state.h a line");
    return &g_chunks[i / IDL_POOL_CHUNK]->m[i % IDL_POOL_CHUNK];
}
static JSTrampStepDef *idl_def(int i)
{
    DCHECK(i >= 0 && i < g_n, "an IDL definition was read at an index the pool never made — see the guard above: "
                              "a carried id from a previous agent lands here, and the file it came from owes "
                              "core/agent_state.h a line");
    return &g_chunks[i / IDL_POOL_CHUNK]->d[i % IDL_POOL_CHUNK];
}
/* STEP ID -> POOL INDEX. A member's DECLARE returns what JS_RegisterStepDef gave it, which is the RUNTIME's id
   for the definition and not this pool's index for the member — the pool index travels separately, inside the
   def as `arg`, which is why the step reads s->hdr.arg rather than its own id. Indexing g_members by the step
   id therefore lands on some other member, or off the end. It did: naming members by step id reported the
   wrong ones and then tripped the range DCHECK, which is the only reason the confusion surfaced at all.
   The two meet at exactly one place — the single JS_RegisterStepDef call below — so that is where the mapping
   is recorded, and nothing else has to know the two numbers are different. */
static int  *g_step2mem;
static int   g_step2mem_cap;
static void idl_map_step(int stepid, int idx) {
    CHECK(stepid >= 0, "JS_RegisterStepDef returned no id for an IDL member");
    if (stepid >= g_step2mem_cap) {
        int c = g_step2mem_cap ? g_step2mem_cap * 2 : 64, i;
        while (stepid >= c) c *= 2;
        g_step2mem = lexbor_realloc(g_step2mem, (size_t)c * sizeof *g_step2mem);
        CHECK(g_step2mem != NULL, "idl: OOM mapping a step id to its member");
        for (i = g_step2mem_cap; i < c; i++) g_step2mem[i] = -1;
        g_step2mem_cap = c;
    }
    g_step2mem[stepid] = idx;
}
static int idl_member_of_step(int stepid) {
    return (stepid >= 0 && stepid < g_step2mem_cap) ? g_step2mem[stepid] : -1;
}
static JSRuntime     *g_rt;
/* `prototype`, which §3.8's NewTarget read holds across its request. Interned by idl_step_constructor. */
static JSAtom         g_atom_prototype = JS_ATOM_NULL;
static bool           g_sealed;   /* the first document's install is done — see idl_declared_before_seal */
static int            g_sealed_at; /* how many members existed then: a member minted after this is a new one */

/* Defined beside the split helpers below, and called from the seal because the seal is the ONE moment the whole
   platform's declarations exist and none of them can change again — see idl_overload_split_optional_from. */
static void idl_seal_check_splits(void);
/* The same one-moment check for idl_typed_array's other half — defined beside the conversion's own helpers. */
static void idl_seal_check_typed_arrays(void);
/* And for idl_iface_brand's / idl_arg_iface's — every §3.2.15 position of every member has an interface named,
   asked once where the whole platform is in hand rather than on whichever call first reaches the position. */
static void idl_seal_check_ifaces(void);
/* And for idl_arg_enum's — every §3.2.18 position of every member has a value list to be a member of. */
static void idl_seal_check_enums(void);
/* And for idl_this_iface's — §3.7's implementation-check takes ONE `interface`, so one interface identifier is
   answered by ONE predicate however many members name it. Asked here for the same reason as the two above: a
   declaration cannot see the other declarations of its own interface. */
static void idl_seal_check_receivers(void);
static void idl_seal_check_dictionaries(void);

void idl_args_seal(void)
{
    idl_seal_check_splits();
    idl_seal_check_typed_arrays();
    idl_seal_check_ifaces();
    idl_seal_check_enums();
    idl_seal_check_receivers();
    idl_seal_check_dictionaries();
    g_sealed = true;
    g_sealed_at = g_n;
}

/* WAS THIS MEMBER DECLARED BEFORE THE PLATFORM WAS SEALED? Asked at INSTALL, because the install is where the
   member's NAME is — and a name is the whole difference between an assert you can act on and one that only
   tells you that something, somewhere, minted twice. The rule it enforces is unchanged: a component DECLARES
   in its init and INSTALLS from the cached id, so a per-wrapper mint and a per-REALM mint are the same bug and
   both land here. */
bool idl_declared_before_seal(int stepid)
{
    /* A STEP ID AND A MEMBER INDEX ARE TWO NAMESPACES — the step id names the minted function, the member
       index names the pool entry, and idl_member_of_step is the map between them. Comparing the wrong one
       reports a member declared long before the seal as if it were fresh. */
    int idx = idl_member_of_step(stepid);
    return !g_sealed || (idx >= 0 && idx < g_sealed_at);
}

/* §3.2.17 READS A DICTIONARY'S MEMBERS IN LEXICOGRAPHIC ORDER, not in the order the IDL writes them — a page
   can see which of two getters ran first, and BlobPropertyBag declares `type` before `endings` while the spec
   reads `endings` first. The machine reads in DECLARED order, so the declaration must BE that order, and this
   is what makes that a crash rather than something each component remembers. A dictionary that INHERITS another
   reads the inherited members first and each level sorted, which a single sorted list cannot express — so the
   member states its LEVEL and the check is over both.
   ONE STATEMENT of the rule, because there are now two kinds of declaration to check it on: a member's own
   dictionary argument and a NESTED dictionary a sequence's element type names. */
/* …AND THE OTHER THING A MEMBER'S DECLARATION CAN SAY TWICE, checked beside it and never inside it: the two
   are different questions over the same table and a function answering both would be one abort message for two
   diagnoses. Web IDL §2.7 Dictionaries' grammar gives `required` its own production —
   `DictionaryMemberRest :: required TypeWithExtendedAttributes identifier ;` — which carries no `Default`,
   where the other one (`Type identifier Default ;`) is the only place a default can be written. So no IDL can
   declare both, and a table in this tree that does states two answers to what an ABSENT member means:
   §3.2.17's step 4.1.5 would place the default and step 4.1.6's TypeError would never run.
   It is checked at the declaration and not where it is read, because the reader (step 4.1.4's presence fork)
   is reached only for a member whose value is unknown external input — so a contradictory declaration on a
   dictionary no flow ever hands an unknown would sit there unreported, and the fact is about the table rather
   than about any conversion of it. Both roads a member list arrives by call
   this, exactly as they both call the order check. */
static void idl_dict_default_check(const IdlDictMember *m)
{
    DCHECK(!(m->required && m->dflt != IDL_DEFAULT_NONE),
           "a dictionary member was declared BOTH required and with a default value, which Web IDL §2.7 "
           "Dictionaries' own grammar cannot express — `required` takes the production with no `Default` on "
           "it. The declaration states two answers to what an absence means, and §3.2.17 step 4.1.5 would "
           "place the default so step 4.1.6's TypeError never ran: drop whichever of the two the member's own "
           "IDL does not write");
    (void)m;
}

static void idl_dict_order_check(const IdlDictMember *members, int n, int k)
{
    DCHECK(k >= 0 && k < n, "a dictionary's order check was asked about a member outside the table — `n` is "
                            "the caller's own loop bound and `k` its own index, so the two disagreeing means "
                            "one of them is not this table's");
    (void)n;
    if (k == 0) return;
    if (members[k].level > members[k - 1].level) return;
    if (members[k].level == members[k - 1].level && strcmp(members[k - 1].name, members[k].name) < 0) return;
#if APICLIENT_DEV
    {
        /* NAME THE PAIR. This used to abort with the RULE and nothing else, and the pool holds every dictionary
           in the engine — so a reader standing at the abort had a search rather than a diagnosis, and the two
           members that have to swap are the entire content of the answer. Building it costs a stack buffer on
           a path that is about to abort.
           AND NAME THE TABLE, WHICH THE PAIR ALONE DOES ONLY WHILE THOSE TWO NAMES ARE UNIQUE IN THE TREE.
           `multiEntry`/`unique` were, so IDBIndexParameters was one grep; `mode`, `type` and `signal` are not,
           and for a table made of those the pair is a search again. There is no NAME to print: a member's own
           dictionary argument is an ANONYMOUS array, and giving every one of them a name would be a change at
           every declaration in the engine. Its MEMBER LIST identifies it exactly and costs only this buffer.
           THE PAIR STAYS FIRST so that a message this truncates loses the list and never the diagnosis.
           AND EACH NAME CARRIES ITS LEVEL, because the level column is what the message tells the reader to
           check and a list of bare names cannot be checked against it. A table whose members belong to two
           dictionaries and states ONE level for all of them is the defect this whole check exists to make
           visible, and it is visible AT A GLANCE in `a(0), b(0), c(0)` beside an IDL that inherits — where a
           list of names alone shows nothing at all. */
        char list[320];
        size_t used = 0;
        int i;

        list[0] = '\0';
        for (i = 0; i < n; i++) {
            int w = snprintf(list + used, sizeof list - used, "%s%s(%d)", i ? ", " : "", members[i].name,
                             members[i].level);

            if (w < 0 || (size_t)w >= sizeof list - used) break;
            used += (size_t)w;
        }
        /* AND IT SAYS WHERE IT STOPPED. The loop leaves on the member that would not fit, and a list that
           simply ends is read as a COMPLETE table — a shorter table than the one declared, which is a
           different defect from the one being reported. */
        if (i < n) {
            const char more[] = ", …";
            size_t at = used + sizeof more <= sizeof list ? used : sizeof list - sizeof more;

            memcpy(list + at, more, sizeof more);
        }
        /* THE MESSAGE PRESCRIBES, SO ITS PRESCRIPTION IS PART OF WHAT MUST BE RIGHT. This used to state the
           rule as "inherited levels come first, and each level sorts lexicographically" and then print the
           pair — every word of which is true, and which INVITES the one repair that passes this check and
           breaks the conversion: swap the two rows. `TogglePopoverOptions : ShowPopoverOptions` fired it with
           `source(0), force(0)`, and `[force, source]` satisfies the check while reading the DERIVED member
           before the INHERITED one, which HTML §6.12's own dictionaries make observable from a getter. The
           table order was right and the LEVEL was wrong. So the message names the field the answer is usually
           in, and says what to look at before touching the row order at all. */
        DFAILF("a dictionary's members were declared out of Web IDL §3.2.17 Dictionary types' read order: "
               "`%s` (level %d) is declared after `%s` (level %d). THE ORDER IS A FUNCTION OF BOTH COLUMNS, "
               "AND THE LEVEL IS THE OUTER ONE: §3.2.17 step 3 is \"Let dictionaries be a list consisting of "
               "D and all of D's inherited dictionaries, in order from least to most derived\" — that is "
               "`level` ascending — and only step 4's inner loop is \"For each dictionary member member "
               "declared on dictionary, in lexicographical order\", which orders the members of ONE level "
               "among themselves and no further. SO READ THE IDL BEFORE MOVING A ROW: ask which dictionary of "
               "the chain each of these two members is declared on. If they are declared on DIFFERENT "
               "dictionaries the ROW ORDER IS ALREADY RIGHT and the LEVEL is what is wrong — swapping the rows "
               "would satisfy this check and encode the inheritance BACKWARDS, reading a derived member before "
               "an inherited one, which a page pins by throwing from one member's getter and counting which "
               "others ran. Only two members declared on the SAME dictionary are repaired by swapping them. "
               "The table declares [%s] as name(level)",
               members[k].name, members[k].level, members[k - 1].name, members[k - 1].level, list);
    }
#endif
}

/* THE INTERNED MEMBER NAMES OF A NESTED DICTIONARY. The atom must be live at both halves of a keyed read —
   step_getprop_run is handed it twice, with a suspension in between — so it cannot be made per read; and a
   nested dictionary is SHARED by every member that names it (four of SanitizerConfig's nine name the same two),
   so it is interned once per DECLARATION rather than once per member. The declaration is the key, because that
   is the thing the conversion has in hand at the point it needs the atom. */
typedef struct { const IdlDictDecl *d; JSAtom *atoms; } IdlDictIntern;
static IdlDictIntern *g_dicts;
static int            g_ndicts;

static const JSAtom *idl_dict_atoms(const IdlDictDecl *d)
{
    int i;

    for (i = 0; i < g_ndicts; i++)
        if (g_dicts[i].d == d) return g_dicts[i].atoms;
    DFAIL("a nested dictionary's member names were asked for before any declaration interned them — the intern "
          "walks the whole declared type tree, so this is a dictionary the conversion reached by a route the "
          "declaration never saw");
    return NULL;
}

/* Intern one declaration's names and every dictionary reachable from it. The entry is recorded BEFORE the walk,
   so a declaration that names itself terminates instead of recursing — and the walk is over STATIC declarations
   at init, never over the page's data.
   IT IS PUBLIC AS idl_dict_declare BECAUSE AN ALGORITHM'S DICTIONARY HAS NO ARGUMENT POSITION TO BE DECLARED
   AT. §3.2.17 reached from inside an algorithm needs exactly what a nested one needs — atoms live across the
   suspension between a read's two halves, and §3.2.17's read-order check over the member list — so it goes
   through this rather than reaching for JS_NewAtom, which would be a second answer to both. */
static void idl_dict_intern(JSContext *ctx, const IdlDictDecl *d)
{
    IdlDictIntern *g;
    JSAtom *atoms;
    int i, k;

    for (i = 0; i < g_ndicts; i++)
        if (g_dicts[i].d == d) return;
    DCHECK(d->name != NULL && d->members != NULL && d->n > 0,
           "a nested dictionary was declared with no identifier or no members — the identifier is what a "
           "conversion diagnostic names, and a dictionary with no members converts nothing");
    atoms = lexbor_malloc(sizeof(JSAtom) * (size_t)d->n);
    CHECK(atoms != NULL, "idl: OOM interning a nested dictionary's member names");
    g = lexbor_realloc(g_dicts, (size_t)(g_ndicts + 1) * sizeof *g);
    CHECK(g != NULL, "idl: OOM recording a nested dictionary's declaration");
    g_dicts = g;
    g_dicts[g_ndicts].d = d;
    g_dicts[g_ndicts].atoms = atoms;
    g_ndicts++;
    for (k = 0; k < d->n; k++) {
        idl_dict_order_check(d->members, d->n, k);
        idl_dict_default_check(&d->members[k]);
        atoms[k] = JS_NewAtom(ctx, d->members[k].name);
        if (d->members[k].dict) idl_dict_intern(ctx, d->members[k].dict);
    }
}

const JSAtom *idl_dict_declare(JSContext *ctx, const IdlDictDecl *d)
{
    idl_dict_intern(ctx, d);
    return idl_dict_atoms(d);
}

const JSAtom *idl_dict_declared(const IdlDictDecl *d)
{
    return idl_dict_atoms(d);
}

/* HOW DEEP THE DECLARED TYPE TREE GOES — how many levels of §3.2.17 can be in flight at once for this member
   list. Each member whose type PUSHES a level (idl_type_pushes_level, which is also what the member loop asks
   before pushing) is one frame plus whatever the dictionary it names needs, and the answer is the deepest of
   them: a nested dictionary and a `sequence<(DOMString or D)>` both cost exactly one frame at their own level,
   because a sequence element's own dictionary is converted IN the frame the sequence already pushed. */
static int idl_members_depth(const IdlDictMember *ms, int n)
{
    int max = 0, k;

    for (k = 0; k < n; k++) {
        int d;

        /* A RECORD COSTS ONE FRAME AND HAS NOTHING UNDER IT — no declared member list, so nothing to recurse
           into. It is counted through the SECOND predicate because the seal pairs the first one with `dict`
           in both directions and a record names none; counting it through the first would have failed that
           seal at every declaration, and leaving it out of the count would have failed idl_conv_push's
           capacity CHECK at the first page that passed one. */
        if (idl_type_pushes_record(ms[k].type)) {
            if (max < 1) max = 1;
            continue;
        }
        if (!idl_type_pushes_level(ms[k].type)) continue;
        DCHECK(ms[k].dict != NULL,
               "a member whose declared type pushes a §3.2.17 level named no dictionary for it — the dictionary "
               "is half of what that type states, and with none there is no member list for the pushed level to "
               "read and nothing to size its depth from");
        d = 1 + idl_members_depth(ms[k].dict->members, ms[k].dict->n);
        if (d > max) max = d;
    }
    return max;
}

/* A DEFAULT VALUE, AS AN IDL VALUE. It is already converted — a default is written in the IDL, not computed
   from the page — so it is placed and never coerced.
   ONE FUNCTION, WHEREVER IT WAS DECLARED: §3.2.17 step 4.1.5 (a dictionary member) and §3.6 steps 15.4.1
   and 16.1 (an optional positional argument) place the SAME kinds of value, so a second copy would be
   a second list of which forms the platform writes. */
static JSValue idl_default_of(JSContext *ctx, IdlDictDefault kind, const char *str)
{
    if (kind == IDL_DEFAULT_NULL) return JS_NULL;
    if (kind == IDL_DEFAULT_ZERO) return JS_NewInt32(ctx, 0);
    if (kind == IDL_DEFAULT_ONE) return JS_NewInt32(ctx, 1);
    if (kind == IDL_DEFAULT_FALSE) return JS_NewBool(ctx, 0);
    if (kind == IDL_DEFAULT_TRUE) return JS_NewBool(ctx, 1);
    DCHECK(kind == IDL_DEFAULT_STRING && str != NULL,
           "a declaration named a default this machine has no value for — the forms are the ones the "
           "platform's IDL writes, and a new one is an arm here rather than a string that means something else");
    return JS_NewString(ctx, str);
}

static JSValue idl_default_value(JSContext *ctx, const IdlDictMember *dm)
{
    return idl_default_of(ctx, dm->dflt, dm->dflt_str);
}

/* ---- §3.2.21 OVER A UNION ELEMENT TYPE: THE NESTED CONVERSION, AS A STACK OF CURSORS -----------------------
 *
 * IdlConvFrame is idl_args.h's, beside the walk that drives it: an embedded conversion supplies its own frames,
 * so the frame's shape is part of what an embedder has to be able to size. The frames live in whichever state
 * block hosts the walk, because a deep fork BYTE-COPIES the state and re-takes only what `visit` names: a
 * malloc'd list would be one allocation two flows both free. */
/* IDL_CONV_ARM IS A PARK POINT AND NOT A STEP OF THE ALGORITHM: §3.2.25's arm over an UNKNOWN element is
   asked of the fork seam, and a fork's resume lands back ON THE ASK. The pull cannot be that resume point —
   a cursor answers ONE value per successful run and re-running it pulls the NEXT element — so the element
   already in hand needs a phase of its own to come back to. */
enum { IDL_CONV_PULL = 0, IDL_CONV_STRING, IDL_CONV_MEMBERS, IDL_CONV_ARM };

typedef struct {
    JSStepHdr hdr;      /* FIRST — the driver writes the def and the operand bounds through it */
    int       i;        /* THE RESUME POINT: the argument being coerced */
    int       n;        /* how many of them there are */
    /* §3.6's `values` IS A LIST OF IDL VALUES *OR* "MISSING", AND THIS IS THE SECOND HALF OF THAT SENTENCE.
       The algorithm's own words are "Initialize values to be an empty list, where each entry will be either an
       IDL value or the special value 'missing'" — two kinds of entry, and the converted-argument vector in
       this state's tail can hold only the first. `undefined` is what stands in for the second there, so the
       vector alone cannot say whether a position holds an IDL undefined or holds nothing at all, and the count
       cannot either: `n` is what the page PASSED (extended over the defaulted and dictionary positions behind
       it), not what §3.6 appended. One bit per declared position, set at the single site that takes step
       15.4.2's arm, is the missing half — and it is a plain scalar precisely so the deep fork's byte-copy
       carries it with no ownership contract of its own.
       IT IS RECORDED WHERE IT IS DECIDED AND NOWHERE ELSE. Every fact this member states per position is
       derived once and indexed by the position, because a second derivation is a second answer — and this one
       has a live second answer available (re-testing `step_arg` at the body boundary) that would agree today
       and would drift the first time a conversion places a value the raw argument did not. */
    uint32_t  missing;
    JSValue   result;   /* the body's answer (owned) */
    /* THE OTHER RESUME POINT: §3.2.17's conversion, which is idl_args.h's own walk and NOT a cursor of this
       machine's. The argument path is ONE OF ITS TWO ENTRIES and holds no dictionary logic of its own — an
       algorithm converting a dictionary it is holding drives the identical loop through the identical struct,
       so there is no argument-only copy for the two to disagree across. Its sequence cursor and union-arm byte
       are also what an ARGUMENT-position sequence uses, which is sound for the reason it was always sound and
       is now structural: Web IDL converts arguments strictly left to right, so an argument's sequence and a
       dictionary member's are never in flight at once. */
    IdlDictWalk dw;
    /* A VARIADIC member's converted arguments, which cannot live in the per-position vector the declaration
       sizes: `ul.append(...items)` has as many as the page has items, and no declaration knows that number. It
       is an ARRAY rather than a heap block because that is what `visit` can carry — a deep fork byte-copies the
       state and re-takes what visit names, so a block pointer would be SHARED by two flows that both free it,
       and a pointer into the state itself would survive the copy still aimed at the original. One owned value,
       one v->val, no new ownership contract. Non-variadic members never touch it: their arguments are exactly
       the positions their declaration lists, which is exactly what the vector holds. */
    JSValue   conv;
    JSValue   vstage;   /* the variadic argument being converted, before it joins `conv` */
    /* §3.6 STEP 12'S ARM FOR AN OVERLOAD SPLIT THAT ASKS THE SAME QUESTION — a separate byte from the one
       above, and the reason is exactly the sentence above it is NOT. `uni_phase` is shared between an argument
       position and a dictionary member's because arguments convert strictly left to right and the two are
       never in flight at once. AN OVERLOAD ARM THAT RESOLVED TO A DICTIONARY BREAKS THAT: the argument's arm
       is still in flight while that dictionary's members are being read, and the member loop RESETS
       `uni_phase` to IDL_UNI_ASK as each member finishes — so a park inside member two would resume, re-enter
       the conversion loop, find the arm "unasked" and perform `GetMethod(V, %Symbol.iterator%)` on the page's
       value a SECOND time. A Proxy `get` trap counts that read and an accessor may answer it differently, and
       the second answer could choose the other overload for a call already half-converted. */
    uint8_t    ovl_phase;
    /* §3.6's SURVIVING OVERLOAD ENTRY, AS ONE FACT ABOUT THIS CALL — what steps 3-4 and step 12 between them
       settle and what step 15.2 and step 15.3 then read at EVERY position. It is a plain scalar for the reason
       `missing` beside it is: a deep fork BYTE-COPIES this state and re-takes only what `visit` names, so a
       scalar is carried across a park and across a fork with no ownership contract of its own.
       IT IS SEEDED FROM THE ARITY AND REFINED BY THE VALUE, IN THAT ORDER, AND THE ORDER IS THE ALGORITHM'S.
       Steps 3-4 remove every entry whose type list is not `argcount` long, and only then does step 8 set `d`
       "If there is MORE THAN ONE entry in S" — so at an arity where the removal left one entry there is no
       distinguishing index, step 12 never runs, and the entry is known before position 0 is converted. A record
       written only where step 12 chooses is UNWRITTEN at exactly that arity, which is the shape this field
       replaced: the arity half used to be a per-position type rewrite tied to `split_at`, and a member whose
       arity-decided position is 0 while `split_at` is 2 has no rewrite at `split_at` that could say it. */
    int8_t     ovl_entry;
    /* §4.2.3's tree steps this member's body caused, taken from the DOM layer so the drain is per-machine: the
       drain YIELDS, and a shared list would be appended to by whichever flow ran during the suspension. */
    void     *tree;
    uint8_t   tree_after_body;   /* 1 = the body is finished; the member ends when the drain does */
    /* §4.13.6's `[CEReactions]` wrapper — the element queue this member pushed at step 1, and the drain of it
       at step 4. It is the MACHINE's state because the drain runs the page's code and therefore parks inside
       this machine; the algorithm is custom_elements.c's. Its queue is created by the FIRST enqueue and is
       therefore flow-private, which is why a member that enqueues nothing costs nothing and why the queue's
       own appends never reach the COW delta. */
    CustomElementQueue ce;
    uint8_t   ce_after_body;     /* 1 = the member's own steps are over; only the invoke remains */
    /* §4.13.6 STEP 2's CAUGHT EXCEPTION, held as a VALUE until step 5 rethrows it. The wrapper runs the
       member's own steps "catching exceptions", invokes the reactions, and only THEN rethrows — so a member
       that enqueues a reaction and throws still runs the reaction, which is what the spec says and what a page
       that catches the throw and then reads the callback's effect observes. Held as an owned value rather than
       left pending in the context, because the invoke PARKS: an exception live in the context across a
       suspension would be seen by whatever flow ran next. */
    uint8_t   ce_threw;
    JSValue   ce_exc;
    /* Web IDL §3.8 internally create a new object implementing the interface's `prototype`, read at
       IDL_STEP_CREATE and given to the object the constructor's body returns (owned). JS_UNDEFINED for a
       member that is not a constructor, and for the arm where NewTarget's `prototype` is not an Object and
       the prototype is this realm's interface prototype object, which the body already built over. */
    JSValue   ctor_proto;
    /* 1 = that arm, with GetFunctionRealm(NewTarget) another realm: the prototype is the interface's there. */
    uint8_t   ctor_other_realm;
} JSIdlArgsState;

/* THE STATE BLOCK'S TAIL, WHOSE SIZE IS THE MEMBER'S AND NOT THIS MACHINE'S. Three things live after the fixed
   state, each sized by the DECLARATION rather than by a maximum: the CONVERTED ARGUMENTS (one slot per position
   the IDL lists), the nested conversion's FRAMES (one per declared sequence level), and the member's own STEP
   STATE. They live in the block rather than in a side allocation because a deep fork BYTE-COPIES the state and
   re-takes only what `visit` names: a malloc'd argument vector would be one allocation two flows both free, and
   a pointer into the state itself would survive the copy still aimed at the original.
   ONE STATEMENT OF THE LAYOUT — each offset is expressed in terms of the one before it, so a fourth section is
   added in one place and the size the definition declares cannot drift from where the accessors read.
   EACH SECTION STARTS AT ITS OWN ALIGNMENT, computed rather than assumed, and the rounding is worded in
   ALIGNMENTS and never in SIZES: sizeof(JSValue) is 16 on a 64-bit host while _Alignof(JSValue) is 8, so an
   offset worded in terms of a size states something that is not the invariant (and an assert worded that way
   can refuse to compile on a host where the two differ). A JSValue's alignment covers every other thing in this
   tail — its union holds a double and a pointer — so it is the one number here; the member's own step state is
   a struct this file has never seen, and it can need no more than that, because the whole block comes from ONE
   js_mallocz and nothing in it can be aligned better than the block itself. */
#define IDL_ALIGN_UP(n, a) (((size_t)(n) + (size_t)(a) - 1) & ~((size_t)(a) - 1))

static size_t idl_off_args(void)
{
    return IDL_ALIGN_UP(sizeof(JSIdlArgsState), _Alignof(JSValue));
}
static size_t idl_off_frames(int nargs)
{
    return IDL_ALIGN_UP(idl_off_args() + (size_t)nargs * sizeof(JSValue), _Alignof(IdlConvFrame));
}
static size_t idl_off_body(int nargs, int conv_depth)
{
    return IDL_ALIGN_UP(idl_off_frames(nargs) + (size_t)conv_depth * sizeof(IdlConvFrame),
                        _Alignof(JSValue));
}
/* IDL_ALIGN_UP's mask needs each alignment to be a POWER OF TWO, which every alignment on every C
   implementation is — asserted rather than assumed because the mask does not fail loudly if it is not, it
   quietly rounds to the wrong address. */
typedef char idl_tail_alignments_are_powers_of_two[
    ((_Alignof(JSValue)      & (_Alignof(JSValue) - 1))      == 0 &&
     (_Alignof(IdlConvFrame) & (_Alignof(IdlConvFrame) - 1)) == 0 &&
     _Alignof(IdlConvFrame) <= _Alignof(JSValue)) ? 1 : -1];

/* THE CONVERTED ARGUMENTS. The vector holds exactly the positions the member declares, so the body's argv IS
   this pointer for every member that is not variadic. */
static JSValue *idl_args_vec(void *st)
{
    return (JSValue *)((char *)st + idl_off_args());
}

/* ONE ARGUMENT'S SLOT, with the declaration's own bound asserted at every reach — an index past `nargs` is a
   member converting a position its IDL never listed, which is the state the vector's size makes impossible and
   this is what says so at the origin. */
static JSValue *idl_arg_slot(const IdlMember *m, void *st, int i)
{
    DCHECK(i >= 0 && i < m->nargs,
           "an IDL member reached a converted-argument slot past the positions its declaration lists — the "
           "vector is sized from `nargs`, so this index has nothing behind it");
    return &idl_args_vec(st)[i];
}

static IdlConvFrame *idl_frames(const IdlMember *m, void *st)
{
    return (IdlConvFrame *)((char *)st + idl_off_frames(m->nargs));
}

static void *idl_body_state(const IdlMember *m, void *st)
{
    return (char *)st + idl_off_body(m->nargs, m->conv_depth);
}

/* THE SAME OFFSET FOR A READ-ONLY CALLER — the fork asks a member whether it may be cloned and hands it a state
   it must not write. Written beside its twin, and derived from the same idl_off_body, so the two cannot name
   different places; a caller that needs to WRITE the body uses the one above. */
static const void *idl_body_state_const(const IdlMember *m, const void *st)
{
    return (const char *)st + idl_off_body(m->nargs, m->conv_depth);
}

/* HOW MANY POSITIONS THE IDL LISTS AS ORDINARY ARGUMENTS. A VARIADIC member's last declared type is the type of
   "every argument from here on" and not a position of its own, which is why the count differs — and why §3.6's
   absent-optional rule stops there: each value a page passes to a `T...` tail is CONVERTED, so
   `el.append('a', undefined)` appends the text "undefined" rather than skipping an argument. */
/* IS THIS DECLARED TYPE A DICTIONARY — the plain one and the three unions whose OMITTED arm is one.
 *
 * IT IS ASKED BECAUSE AN OMITTED DICTIONARY ARGUMENT IS NOT AN ABSENT ONE. §3.6's rule that an optional
 * argument given `undefined` is absent is about a value type, where the body has to tell "no base" from the
 * base `undefined` — but Web IDL writes `optional D options = {}`, and §3.2.17 converting `undefined` to D
 * yields a dictionary carrying every member's DEFAULT. So the body of such a member sees a dictionary whether
 * or not the page passed one, and there is no state in which it sees `undefined`.
 *
 * THIS FILE ALREADY PERFORMED THAT CONVERSION AND THE LOOP NEVER REACHED IT. `s->n` was min(argc, nargs), so a
 * call that omitted the trailing dictionary never visited its position at all, and every such body had to
 * hand-roll `argc > N ? argv[N] : JS_UNDEFINED` — which is the consumer-side default §Offensive-programming
 * names, one call site at a time. It read as correct wherever the IDL default happened to equal what the
 * hand-rolled `undefined` produced (`idl_dict_bool` answers false, and `= false` is the common default), and
 * it was WRONG wherever it did not: HTML §7.2.2's `WindowPostMessageOptions` gives `targetOrigin` the default
 * "/", so `window.postMessage(msg)` read an undefined target origin where the spec reads "/". */
static bool idl_type_is_dictionary(IdlArgType t)
{
    return t == IDL_DICT || t == IDL_DICT_OR_BOOL_FIRST || t == IDL_BOOL_OR_DICT ||
           t == IDL_STRING_OR_DICT ||
           t == IDL_USVSTRING_OR_DICT || t == IDL_UNRESTRICTED_DOUBLE_OR_DICT ||
           /* THE LENGTH-DIFFERING SPLIT WHOSE DICTIONARY IS ON THE LONGER ENTRY. This predicate asks what a
              position CAN produce, so which entry declares the dictionary changes nothing here — what it
              changes is idl_split_longer_type, which is where the direction is stated. */
           t == IDL_CALLBACK_OR_DICT ||
           /* `(BufferSource or D)` CAN PRODUCE A DICTIONARY, which is the whole of what this predicate asks.
              It changes nothing for the one position that declares it today — Web Cryptography API §14.3.9's
              `keyData` is REQUIRED, so §3.6 never hands it the `undefined` an omitted dictionary position
              gets — and it is stated anyway because the predicate is about the TYPE: the day an OPTIONAL
              position declares this union, leaving it out would give that position the IDL's `undefined`
              where §3.2.25 step 4 gives it the all-defaults dictionary.
              `IDL_SEQUENCE_DICT` IS DELIBERATELY NOT HERE. A sequence produces a LIST whose elements are
              dictionaries; the position's own type is not one, so an omitted `sequence<D>` argument is an
              ABSENT argument exactly as any other sequence is. */
           t == IDL_BUFFERSOURCE_OR_DICT ||
           /* A POSITION BEHIND §3.6's DISTINGUISHING INDEX CAN RESOLVE TO EITHER ENTRY'S TYPE, and one of
              ImageData's two is `optional ImageDataSettings settings = {}`. The CONVERSION never sees this row
              — it collapses to the surviving entry's own type above every test — so the caller this answers for
              is the DECLARATION, where there is no call and therefore no entry, and where the question is how
              many dictionaries a member could reach. A row left out here is a dictionary position the ndict
              bound cannot count, which is the one direction that bound must not be wrong in. */
           t == IDL_ULONG_OR_DICT_BY_ENTRY ||
           /* §3.3's position 0 CAN PRODUCE A DICTIONARY, which is the whole of what this predicate asks — and
              it is load-bearing for the same reason IDL_ULONG_OR_DICT_BY_ENTRY's row is: the omitted-optional
              guard runs BEFORE any split resolves, so a position that can be a dictionary must be here or an
              `undefined` passed at the shorter arity places §3.6 step 15.4.2's "missing" where §3.2.17 gives
              the all-defaults dictionary. */
           t == IDL_USVSTRING_OR_DICT_BY_ARITY ||
           t == IDL_SEQUENCE_OBJECT_OR_DICT;
}

/* §3.6's LENGTH-DIFFERING SPLIT — a declared type whose two overload entries END at different positions, so
   steps 3-4 can remove one of them from the ARGUMENT COUNT alone, before any value is looked at.
   IDL_SEQUENCE_OBJECT_OR_DICT is deliberately NOT one: its two entries are the same length, nothing is removed
   early, and its arm is step 12's test of the value. The distinction is what decides both halves below — which
   position gets its type rewritten, and whose optionality list step 15.3 then reads. */
static bool idl_type_is_length_split(IdlArgType t)
{
    return t == IDL_USVSTRING_OR_DICT || t == IDL_UNRESTRICTED_DOUBLE_OR_DICT ||
           t == IDL_CALLBACK_OR_DICT || t == IDL_USVSTRING_OR_DICT_BY_ARITY ||
           t == IDL_INTERFACE_OR_DOMSTRING_BY_ARITY || t == IDL_INTERFACE_OR_USVSTRING;
}

/* §3.6's SAME-LENGTH SPLIT — the other half of what `a member declaring two overload entries` can mean,
   and the half whose surviving entry is a fact about the page's VALUE rather than about the call's arity.
   Both type lists are the same length, so steps 3-4 remove neither at any arity the member can be called at
   and the whole decision is step 12's clause chain at the distinguishing argument index.
   THE TWO PREDICATES DO NOT PARTITION WHAT A SPLIT CAN BE. Web IDL §2.5.8 "Overloading" expands each ENTRY
   into one tuple per arity, so two entries of DIFFERENT length still meet as equal-length tuples at every arity
   both reach, and step 8 sets a distinguishing argument index there exactly as it does for two entries that end
   together. HTML §8.11.1 "The ImageData interface" is such a member — steps 3-4 remove its shorter constructor
   only at the one arity the longer one alone reaches — so it is BOTH kinds at once and declares BOTH numbers.
   THE RESIDUAL THAT STOOD HERE IS RETIRED BY THE DIFF THAT REMOVED THIS SENTENCE, and what it asked for is
   what `JSIdlArgsState::ovl_entry` and IDL_ULONG_OR_DICT_BY_ENTRY are. Its clause said to write the record "at
   the distinguishing index", and building only that would have left it UNWRITTEN at the arity where steps 3-4
   leave one entry and step 8 therefore never sets `d` — so the record is seeded from `argc` first and refined
   at `d` second, which is §3.6's own order. Its second miss is the one this file had no name for: it assumed
   the distinguishing index IS `split_at`, which was true of every member that existed and is false of the first
   member the capability was built for.
 *
 * NAMED RESIDUAL — A THIRD ENTRY. WHAT IS NOT COVERED: `ovl_entry` holds ONE bit of choice, so a member whose
 * effective overload set has THREE entries standing at one arity would have the third folded into whichever of
 * two this record can name, and §3.6 step 12 removes "all other entries" from a set of any size. The platform
 * declares no such member, and the seal refuses one by refusing a second split rather than by counting entries.
 * WHAT THE NEXT DIFF BUILDS: `ovl_entry` widened to an entry INDEX over a declared entry list, with the split
 * rows above naming which index each of their outcomes selects instead of a shorter/longer pair. HOW ITS
 * ABSENCE WOULD SHOW: a reader would find a member whose IDL declares three constructors or three same-named
 * operations reaching one arity, and would have nowhere to state the third entry's type list — observable as a
 * declaration that cannot be written rather than as a call that answers wrongly, which is why the code is
 * narrower here and not incorrect.
 * RETIREMENT: this record goes when `ovl_entry` names an entry by index rather than by which of two it is. */
static bool idl_type_is_value_split(IdlArgType t)
{
    return t == IDL_SEQUENCE_OBJECT_OR_DICT || t == IDL_ULONG_OR_IMAGE_DATA_ARRAY;
}

/* A POSITION WHOSE TYPE IS THE SURVIVING ENTRY'S — §3.6 step 15.2's "the type at index i in the type list of
   the REMAINING entry" where the two entries' lists disagree there. It is the other half of a value-resolved
   split and never a split itself: it asks no question and decides nothing, it READS what the distinguishing
   index already settled, which is why the seal requires one to stand BEHIND a distinguishing index rather than
   at one. */
static bool idl_type_is_entry_typed(IdlArgType t)
{
    return t == IDL_ULONG_OR_DICT_BY_ENTRY;
}

/* §3.6's TWO ENTRIES, AS THE RECORD NAMES THEM. IDL_OVL_UNSEEDED is a state and not a third entry: the
   conversion seeds the record BEFORE §3.6 step 5 — which is the standard's own order, steps 3-4 removing the
   entries whose requirements step 5 then counts — and asserts it is gone by the time anything reads one, so a
   read that finds it is a call whose steps 3-4 never ran rather than a call with no answer. */
enum { IDL_OVL_UNSEEDED = -1, IDL_OVL_SHORTER = 0, IDL_OVL_LONGER = 1 };

/* THE RECORD, READ THROUGH ONE DOOR. Every consumer of the surviving entry comes through here, and the reason
   is that IDL_OVL_UNSEEDED is -1 while the question every consumer asks is `== IDL_OVL_LONGER` — so a RAW read
   of an unseeded record does not fail, it quietly answers SHORTER, which is a real entry and a wrong one. The
   write that marks the record unanswered is worth nothing while any reader can take that answer without being
   asked to prove it was seeded: an assert covering one of three readers is not a guard on the record, it is a
   guard on one call. This is the door, so there is no second spelling of the question to drift. */
static int idl_ovl_entry(const JSIdlArgsState *s)
{
    DCHECK(s->ovl_entry != IDL_OVL_UNSEEDED,
           "§3.6's surviving overload entry was read before steps 3-4 chose one — the removal is a fact about "
           "the argument count and is settled once for the whole call, so a read standing above it is a step "
           "asking which entry survived before anything had been removed");
    return s->ovl_entry;
}

/* THE TYPE THE LONGER ENTRY DECLARES AT THAT POSITION — what step 4 leaves standing once the shorter entry is
   gone. It is a total function over the rows above and crashes for anything else, so a split row added without
   a longer-entry type names itself here rather than falling through to the shorter entry's dictionary. */
static IdlArgType idl_split_longer_type(IdlArgType t)
{
    switch (t) {
    case IDL_USVSTRING_OR_DICT:           return IDL_USVSTRING;
    case IDL_UNRESTRICTED_DOUBLE_OR_DICT: return IDL_UNRESTRICTED_DOUBLE;
    /* THE SAME ANSWER AS IDL_USVSTRING_OR_DICT's, reached by a different algorithm — its two entries are
       chosen between by the ARITY alone (see the row in idl_args.h), and what step 4 leaves standing at the
       longer one is Cookie Store API §3.3's `USVString name`. */
    case IDL_USVSTRING_OR_DICT_BY_ARITY:  return IDL_USVSTRING;
    /* THE ONE ROW WHOSE LONGER ENTRY DECLARES THE DICTIONARY. Its two neighbours answer the non-dictionary arm
       because that is what THEIR longer entries declare; this function's contract is the LONGER ENTRY'S TYPE
       and not "the arm that is not the dictionary", which the two of them made it possible to read it as. */
    case IDL_CALLBACK_OR_DICT:            return IDL_DICT;
    case IDL_INTERFACE_OR_DOMSTRING_BY_ARITY: return IDL_DOMSTRING;
    case IDL_INTERFACE_OR_USVSTRING:      return IDL_INTERFACE;
    default: break;
    }
    DFAIL("§3.6 steps 3-4 removed the shorter overload entry at a position whose declared type names no LONGER "
          "entry type — a length-differing split states BOTH of its arms, so a row idl_type_is_length_split "
          "accepts and this does not is half a declaration");
    return t;
}

/* §3.6 STEPS 3-4's OUTCOME for a member declaring a length-differing split: did the LONGER entry survive.
   argcount is min(maxarg, args) and the shorter entry's type list ENDS at the split position, so a call
   passing anything BEYOND that position has removed it outright. Asked of `argc` rather than of the position
   being converted, because it is a fact about the CALL and every position of the call reads the same answer —
   which is exactly what the version of this that lived inline at one position could not express.
   IT ASKS `has_split` AND NOT `split_at >= 0`, and the difference is the whole of what lets a shorter entry
   declare NO positions: -1 is that entry's real end, so the arithmetic below reads `argc > 0` for it — which
   is exactly §3.6 steps 3-4 over `remove()` against `remove(long index)`. */
static bool idl_split_longer_survived(const IdlMember *m, int argc)
{
    return m->has_split && argc > m->split_at + 1;
}

/* §3.6 STEP 15.3's OPTIONALITY, READ OFF THE ENTRY THAT SURVIVED — "let optionality be the value at index i in
   the list of optionality values of the REMAINING entry". For every member with no length-differing split
   there is one entry and the declaration's own number IS that list; for a member that declares one, the
   surviving entry decides — however that split was stated, since the removal at steps 3-4 is by argument count
   in both forms. idl_args_seal asserts that such a member declared the longer entry's number, so there is
   nothing to fall back to here.
   THIS IS THE FACT AND THE TWO FUNCTIONS BELOW ARE THE QUESTIONS ASKED OF IT, which is the
   §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS split and not a matter of taste — an ENTRY ORDINAL and an ARGUMENT
   COUNT are both plain `int`, so a caller holding one and passing the other COMPILES SILENTLY. That is measured
   rather than feared: this function's second parameter was an argument count, the diff that gave the record an
   entry ordinal changed it to one, and THREE callers went on passing a count with no diagnostic anywhere. The
   three outcomes were all different and only one of them was loud — at 0 the answer was right by coincidence,
   at 1 it returned the LONGER entry's optionality list for a call steps 3-4 leave standing on the SHORTER one
   and nothing said so, and past that it aborted here. So no caller outside this file names an entry at all:
   the conversion-time question takes the STATE, which is where the record lives, and the declaration-time one
   takes nothing. A `const JSIdlArgsState *` is the one parameter an argument count cannot be passed to. */
static int idl_first_optional_of(const IdlMember *m, int entry)
{
    DCHECK(entry == IDL_OVL_SHORTER || entry == IDL_OVL_LONGER,
           "§3.6 step 15.3's optionality was asked before the surviving entry was seeded — steps 3-4 settle it "
           "from the argument count BEFORE step 5 asks whether anything survived them, so an unseeded read is "
           "a conversion that performed step 5 before the removal that produced the set step 5 is about");
    if (entry != IDL_OVL_LONGER) return m->first_optional;
    DCHECK(m->split_longer_optional >= 0,
           "a §3.6 length-differing overload split reached a conversion without its LONGER entry's optional "
           "index — idl_args_seal asserts every such member declares one, so this member was declared after "
           "the platform was sealed");
    return m->split_longer_optional;
}

/* THE SURVIVING ENTRY'S OPTIONALITY, FOR A CALL IN PROGRESS. It takes the STATE rather than the ordinal
   because the record IS the state's and there is no second place the answer could come from — a caller that
   could pass the ordinal is a caller that could pass the wrong one. */
static int idl_first_optional(const IdlMember *m, const JSIdlArgsState *s)
{
    return idl_first_optional_of(m, idl_ovl_entry(s));
}

/* §3.7.7's "the length of the SHORTEST argument list in the entries in S", which is a DIFFERENT question and
   is why it is a different function: it is asked at declaration time, where there is no call and therefore no
   surviving entry to read. Which of the two entries answers it is the derivation at idl_member_length_of, its
   only caller, and it is stated there rather than here so that the two cannot drift apart. */
static int idl_shortest_first_optional(const IdlMember *m)
{
    return idl_first_optional_of(m, IDL_OVL_SHORTER);
}

/* THE TWO-SIDED HALF OF THAT DECLARATION, run once when the platform is sealed. A member that declares a
   length-differing split — by its type list, or by idl_overload_length_split_at where the two entries share
   the type there — and that never said where the LONGER entry's optional arguments begin is a member
   §3.6 step 15.3 cannot be run for — so it is caught HERE, with every declaration in hand and before any page
   can call one, rather than at whichever arity happens to reach the missing number first. The reverse is
   asserted too: a number declared by a member with no split is a declaration describing an entry that does not
   exist, which is how such a call lands on the wrong member (see IDL_LAST_DECL_ONLY). */
static void idl_seal_check_splits(void)
{
    int i, k;

    for (i = 0; i < g_n; i++) {
        const IdlMember *m = idl_member(i);

        DCHECK(!m->has_split || m->split_longer_optional >= 0,
               "a member declared a §3.6 overload split whose two entries differ in LENGTH and never said where "
               "the LONGER entry's own optional arguments begin — step 15.3 reads optionality off the entry "
               "that survived steps 3-4, so without it every position past the split is measured against the "
               "SHORTER entry's declaration. State it with idl_overload_split_optional_from");
        DCHECK(m->has_split || m->split_longer_optional < 0,
               "a member with no length-differing §3.6 overload split declared where its LONGER entry's "
               "optional arguments begin — there is no such entry, so the declaration describes a member that "
               "is not this one");
        /* THE TWO FACTS §3.7.7 Operations' LENGTH DERIVATION RESTS ON — see idl_member_length_of. That number
           is min(first_optional, declared positions) read at argument count 0, and for a split member it must
           be the minimum over BOTH entries' tuples in Web IDL §2.5.8 Overloading's effective overload set, not
           just the shorter one's. It is, because of exactly these two:
             - `first_optional` belongs to the SHORTER entry, whose type list ends at `split_at`, so its "there
               are none" value is split_at + 1 and it can never name a position past its own end. Declared
               larger — which is what a split member that simply forgot idl_optional_from would leave, since
               the default is `nargs` — the derivation would read the LONGER entry's arity and hand a page a
               length its own shorter overload contradicts.
             - a split member is NOT variadic, so `declared positions` is `nargs`, which is at least split_at+1.
               With split_longer_optional > split_at asserted above, the longer entry's own shortest tuple is
               then at least the shorter entry's, and the minimum over S is the one this derivation reads. */
        DCHECK(!m->has_split || m->first_optional <= m->split_at + 1,
               "a §3.6 length-differing overload split's SHORTER entry declared its first optional argument "
               "past its own type list, which ends at the split — so §3.7.7 Operations' length would be "
               "measured against the LONGER entry's arity. State the shorter entry's own optional index with "
               "idl_optional_from");
        DCHECK(!m->has_split || !m->variadic,
               "a member declared BOTH a §3.6 length-differing overload split and a variadic tail — §2.5.8 "
               "Overloading expands a variadic entry and steps 3-4 remove a shorter one, and this pool models "
               "only one of the two at a time, so its §3.7.7 length and its arity check would both be read off "
               "an entry set that was never computed");
        for (k = 0; k < m->nargs; k++) {
            DCHECK(!idl_type_is_length_split(m->types[k]) || m->split_at == k,
                   "a member's length-differing §3.6 split was not recorded at the position its type list "
                   "declares it — the position is READ from the types at declaration, so the two disagreeing "
                   "means a second split was declared and one of them decides every arity");
            /* A VALUE-RESOLVED SPLIT SITS AT §3.6's DISTINGUISHING ARGUMENT INDEX, WHICH IS THE POSITION
               THE DECLARATION READ IT AT. The two are one statement made once — the row names the position and
               both entries' types together — so this asserts they did not come apart rather than checking a
               second number somebody wrote down. It replaced `k == m->nargs - 1`, which said the same thing
               only for a member whose split is at its own last position: that was every member that existed,
               and it is false of the first member with a position BEHIND its distinguishing index. */
            DCHECK(!idl_type_is_value_split(m->types[k]) || m->distinguishing == k,
                   "a member's value-resolved §3.6 overload split was not recorded at the position its type "
                   "list declares it — the position is READ from the types at declaration, so the two "
                   "disagreeing means a second split was declared and one of them chooses the entry for "
                   "every call");
            /* A POSITION WHOSE TYPE IS THE SURVIVING ENTRY'S MUST STAND BEHIND THE INDEX THAT CHOSE IT. §3.6
               converts strictly left to right (step 11's loop, then step 12 at `d`, then step 15's), so a
               position at or before `d` is converted before any entry has been chosen — and Web IDL §2.5.8
               Overloading forbids one before `d` from disagreeing at all: "for each index j, where j is less
               than the distinguishing argument index …, the types at index j in all of the items' type lists
               must be the same". A row declared there would be asking the record for an answer the algorithm
               has not reached, and the answer it got would be the seed rather than the choice. */
            DCHECK(!idl_type_is_entry_typed(m->types[k]) || m->distinguishing >= 0,
                   "a member declared a position whose type is §3.6 step 15.2's REMAINING entry's and declared "
                   "no distinguishing argument index — there is no choice for that position to read, so every "
                   "call would convert it at whichever entry the arity seed happened to name");
            DCHECK(!idl_type_is_entry_typed(m->types[k]) || k > m->distinguishing,
                   "a member declared a position whose type is §3.6 step 15.2's REMAINING entry's at or BEFORE "
                   "its distinguishing argument index — §3.6 converts left to right, so no entry has been "
                   "chosen there yet, and §2.5.8 Overloading requires every position before that index to "
                   "carry the SAME type in both entries, which is a type the list can simply state");
        }
        /* §2.5.8's OWN BOUND ON WHERE THE TWO NUMBERS MAY SIT RELATIVE TO ONE ANOTHER, and the one assert that
           keeps them from being read as one again. The entries must agree at every index BELOW `d`, and the
           shorter entry runs to `split_at` — so `d` is inside the shorter entry's own list and cannot be past
           its end. It may be well before it, which is the whole of what was not expressible here: a member may
           differ at index 0 and end at index 2. */
        DCHECK(m->distinguishing < 0 || !m->has_split || m->distinguishing <= m->split_at,
               "a member's §3.6 distinguishing argument index lies PAST the position its shorter overload "
               "entry ends at — that entry has no type there for step 12 to read, so the index names a "
               "position only one entry declares and there is nothing to distinguish");
        DCHECK(m->distinguishing < 0 || m->distinguishing < m->nargs,
               "a member declared a §3.6 distinguishing argument index outside its own declared positions");
    }
}

/* THE TWELVE NAMES §3.2.26's typed-array algorithm ranges over — "Int8Array, Int16Array, Int32Array, Uint8Array,
   Uint16Array, Uint32Array, Uint8ClampedArray, BigInt64Array, BigUint64Array, Float16Array, Float32Array, or
   Float64Array" — in JSTypedArrayEnum's OWN order, which is not the order the standard lists them in. The
   enumerator is what a declaration passes, so the table is indexed by it and the two cannot drift; a name here
   is T's NAME in step 2's sense, so it is also the word a refusal has to say. */
static const char *const IDL_TYPED_ARRAY_NAMES[] = {
    "Uint8ClampedArray", "Int8Array", "Uint8Array", "Int16Array", "Uint16Array", "Int32Array",
    "Uint32Array", "BigInt64Array", "BigUint64Array", "Float16Array", "Float32Array", "Float64Array",
};
/* The enum's own last member sizes it, so a typed array added upstream fails to COMPILE here rather than
   reading past the table at whichever conversion first names it. */
typedef char idl_typed_array_names_cover_the_enum[
    (sizeof IDL_TYPED_ARRAY_NAMES / sizeof *IDL_TYPED_ARRAY_NAMES) == JS_TYPED_ARRAY_FLOAT64 + 1 ? 1 : -1];

static const char *idl_typed_array_name(int kind)
{
    DCHECK(kind >= 0 && kind <= JS_TYPED_ARRAY_FLOAT64,
           "a typed array kind outside JSTypedArrayEnum reached §3.2.26 Buffer source types' conversion — the "
           "declaration is what carries it and it asserts the same range");
    return IDL_TYPED_ARRAY_NAMES[kind];
}

/* THE TWO-SIDED HALF OF idl_typed_array's DECLARATION, run once when the platform is sealed — the same shape
   as the split check above and for the same reason. §3.2.26 step 1 is "let T be the IDL type V is being
   converted to", so a position declared IDL_TYPED_ARRAY that never said WHICH is a conversion with no brand
   test at all, and it is caught HERE — with every declaration in hand and before any page can call one —
   rather than at whichever call happens to reach that position first. The reverse is asserted too: a T
   declared at a position whose type is something else describes a member that is not this one, which is
   exactly how a setter stated from an INSTALL lands on whichever component declared last (IDL_LAST_DECL_ONLY). */
/* WHAT ONE DECLARED MEMBER LIST OWES ITS OWN TYPES, run once when the platform is sealed — two pairs, each two
 * directions asked of one predicate, in the shape idl_seal_check_enums uses at an argument position:
 *   - §3.2.18 Enumeration types' `E`, which idl_type_admits_enumeration names the types that read;
 *   - the DICTIONARY a member's type nests, which idl_type_pushes_level names the types that read.
 *
 * THE ADDRESS IS IN THE MESSAGE AND NOT IN THIS LINE, which is the whole reason this is allowed to be a shared
 * helper: a DCHECK stamps the file and line it is WRITTEN at, so an invariant checked here would report this
 * function for every declaration in the engine. What a reader has to be sent to is a DECLARATION, and a
 * declaration is named by its dictionary and its member — so the caller states WHOSE list this is (`whose_kind`
 * and `whose_name`, in two pieces so nothing has to be composed into a buffer on a path a release build
 * compiles out) and the assert names the member inside it. There are two callers and both are the seal's; the
 * pair they print is what identifies the row to edit, and this function's own line identifies nothing.
 *
 * A MEMBER LIST IS REACHED BY TWO ROADS and the sweep has to walk both, because they are recorded in two
 * places: a member's own dictionary argument is an ANONYMOUS list the pool holds (`IdlMember::dict`), and every
 * NAMED dictionary — an algorithm's own (idl_dict_declare) and every one a member's type nests — is in the
 * intern table, which idl_dict_intern fills recursively. A sweep over only the first would be silent about
 * exactly the dictionaries whose declaration is furthest from any argument position. */
static void idl_seal_check_dict_members(const IdlDictMember *ms, int n,
                                        const char *whose_kind, const char *whose_name)
{
    int k;

    for (k = 0; k < n; k++) {
        bool stated = ms[k].values != NULL;

        DCHECKF(!idl_type_admits_enumeration(ms[k].type) || stated,
                "member `%s` of %s`%s` is declared a Web IDL §3.2.18 enumeration and names no values for it — "
                "§3.2.18 step 2 is \"If S is not one of E's enumeration values, then throw a TypeError\", and "
                "with no E there is nothing to be one of, so every string the page wrote would cross into the "
                "algorithm. State them in the member's `values` field",
                ms[k].name, whose_kind, whose_name);
        DCHECKF(idl_type_admits_enumeration(ms[k].type) || !stated,
                "member `%s` of %s`%s` states §3.2.18's values and its declared type asks for no enumeration — "
                "no conversion reads them, so the declaration describes a member that never tests against them",
                ms[k].name, whose_kind, whose_name);
        /* AND THE OTHER PAIR ON THE SAME MEMBER: a type that PUSHES a §3.2.17 level and the dictionary that
           level reads. It is the same sentence one axis over — idl_members_depth already refuses the forward
           half at the declaration, because it cannot compute a depth without the list — and this is the
           converse, which nothing else asks: a dictionary named at a member whose type reads none is a
           declaration describing a member that is not this one, and the day that member's type changes the
           silently-unread name would become a silently-read one. */
        DCHECKF(idl_type_pushes_level(ms[k].type) || ms[k].dict == NULL,
                "member `%s` of %s`%s` names a dictionary and its declared type pushes no §3.2.17 level for it "
                "— no conversion reads that list, so the declaration describes a member that is not this one",
                ms[k].name, whose_kind, whose_name);
        DCHECKF(!idl_type_pushes_level(ms[k].type) || ms[k].dict != NULL,
                "member `%s` of %s`%s` declares a type that pushes a §3.2.17 level and names no dictionary for "
                "it — the pushed level has no member list to read and nothing to size its depth from",
                ms[k].name, whose_kind, whose_name);
        /* AND THE THIRD PAIR: Web IDL §3.2.15 Interface types' `I`, which a member may spell as a CLASS (plus
           the narrowing that class cannot express) or as its own realm-taking PREDICATE (plus the identifier
           the TypeError names). THE TWO SPELLINGS ARE TWO STATEMENTS OF ONE FACT, so a member makes exactly
           one of them: stating both is two answers to §3.2.15's one `I`, and idl_member_implements would
           silently let the predicate win for ever. It is asked HERE, over every declared member list at once
           and before any page can reach one, for idl_seal_check_ifaces' reason — a member whose declaration
           contradicts itself is broken from the moment it is written, and the conversion only finds out on
           whichever call first reaches that member.
           THE FORWARD HALF IS NOT HERE and cannot be: `I` may also be stated ONCE FOR THE DECLARATION
           (idl_iface_brand), which is a fact about the MEMBER LIST'S OWNER and not about the list, so a named
           dictionary swept here has no way to see it. idl_member_implements' own DCHECKF is what asks it, at
           the one moment both are in hand. */
        DCHECKF(ms[k].iface_is == NULL || ms[k].iface == 0,
                "member `%s` of %s`%s` states Web IDL §3.2.15's `I` twice — once as a class "
                "(IdlDictMember::iface) and once as a predicate (IdlDictMember::iface_is). They are two "
                "spellings of ONE interface, so a member that writes both has said two things about it and "
                "only the predicate would ever decide a conversion; drop whichever is not this member's",
                ms[k].name, whose_kind, whose_name);
        DCHECKF(ms[k].iface_is == NULL || ms[k].iface_name != NULL,
                "member `%s` of %s`%s` states §3.2.15's `I` as a predicate and names no interface for it — the "
                "identifier is the SUBJECT of the TypeError §3.2.15 throws, so a page told only that `the "
                "declared interface` was not implemented learns nothing it did not already know",
                ms[k].name, whose_kind, whose_name);
        DCHECKF(ms[k].iface_name == NULL || ms[k].iface_is != NULL,
                "member `%s` of %s`%s` names an interface for §3.2.15's TypeError and states no predicate to "
                "test it with — the identifier is half of what that spelling states, and nothing reads it "
                "without the other half",
                ms[k].name, whose_kind, whose_name);
        DCHECKF(ms[k].iface_narrow == NULL || ms[k].iface != 0,
                "member `%s` of %s`%s` states a §3.2.15 narrowing with no class of its own to narrow — "
                "idl_member_iface takes the class and its narrowing from the MEMBER together or from the "
                "DECLARATION together, so a narrowing written beside no class is read by nothing and the "
                "member brands against the declaration's interface unnarrowed",
                ms[k].name, whose_kind, whose_name);
        DCHECKF(idl_type_brands_interface(ms[k].type) ||
                (ms[k].iface == 0 && ms[k].iface_is == NULL && ms[k].iface_narrow == NULL),
                "member `%s` of %s`%s` states Web IDL §3.2.15's `I` and its declared type asks for no brand — "
                "no conversion reads it, so the declaration describes a member that is not this one, and the "
                "day this member's type changes the silently-unread statement becomes a silently-read one",
                ms[k].name, whose_kind, whose_name);
    }
}

/* A DICTIONARY POSITION AND ITS MEMBER LIST ARE ONE DECLARATION, asserted over the whole platform rather than
   at the position that happens to be converted first. §3.2.17's conversion is a walk of the member list, so a
   position declared IDL_DICT with no list is a conversion with nothing to read: before the walk existed it
   quietly produced an EMPTY object, which is the silent shape — a body would then read every member as absent
   and the IDL's own defaults would never be placed. The walk refuses it at its start instead, and this is what
   makes that refusal unreachable rather than a crash waiting for a page to call the member.
   THE CONVERSE IS THE OTHER HALF: a member list declared at a member with no dictionary position is a
   declaration describing a member that is not this one, exactly as the typed-array pair above states.
   AND THE MEMBERS THEMSELVES ARE SWEPT HERE, through the helper above: this is the one moment every member
   list the platform declared exists and none of them can change again, which is the same reason the position
   sweeps are the seal's rather than each conversion's. */
static void idl_seal_check_dictionaries(void)
{
    int i, k;

    for (i = 0; i < g_ndicts; i++)
        idl_seal_check_dict_members(g_dicts[i].d->members, g_dicts[i].d->n, "dictionary ", g_dicts[i].d->name);
    for (i = 0; i < g_n; i++) {
        const IdlMember *m = idl_member(i);
        bool has_position = false;

        /* AN ANONYMOUS LIST HAS NO IDENTIFIER, so the MEMBER it was declared at is its address — the same
           answer idl_dict_order_check reaches for when it has to name one of these, and for the same reason:
           a member's own dictionary argument is an array with no name to print. */
        if (m->dict_n > 0)
            idl_seal_check_dict_members(m->dict, m->dict_n, "the dictionary argument of member ",
                                      m->name ? m->name : "(not installed)");
        for (k = 0; k < m->nargs; k++)
            if (idl_type_is_dictionary(m->types[k])) has_position = true;
        DCHECK(!has_position || m->dict_n > 0,
               "a member declared a dictionary argument position and no dictionary members — §3.2.17's "
               "conversion IS the walk of that list, so this position has nothing to convert and would hand "
               "the body an object on which every member the IDL declares is absent");
        DCHECK(has_position || m->dict_n == 0,
               "a member declared dictionary members at no dictionary position — nothing reads the list, so "
               "the declaration describes a member that is not this one");
    }
}

static void idl_seal_check_typed_arrays(void)
{
    int i, k;

    for (i = 0; i < g_n; i++) {
        const IdlMember *m = idl_member(i);

        for (k = 0; k < m->nargs; k++) {
            bool stated = m->arg_views != NULL && m->arg_views[k].kind >= 0;

            DCHECK(m->types[k] != IDL_TYPED_ARRAY || stated,
                   "a member declared an IDL_TYPED_ARRAY position and never said WHICH typed array it is — "
                   "§3.2.26 Buffer source types step 2 tests [[TypedArrayName]] against T's own name, so "
                   "without T the conversion has no brand test to run. State it with idl_typed_array");
            DCHECK(m->types[k] == IDL_TYPED_ARRAY || !stated,
                   "a member stated §3.2.26 step 1's T at a position whose declared type is not "
                   "IDL_TYPED_ARRAY — no other conversion reads it, so the declaration describes a position "
                   "that never asks for it");
        }
    }
}

/* ---- Web IDL §3.2.15 Interface types' `I`, RESOLVED AT ONE DECLARED POSITION ------------------------------
 *
 * Three readers below, all in this file and all inside one loop of one function, so the DCHECKs these carry
 * name a line a reader can act on by reading three call sites — which is the test
 * §AN-ASSERT-THAT-NAMES-A-REMEDY sets, and a FOURTH caller is the point at which the position has to travel
 * with the check rather than being derived here. `ti` is the DECLARED position the argument takes its
 * statements from, derived once by the conversion (a variadic tail repeats the last declared position), never
 * the argument's own index.
 */

/* HAS THIS POSITION AN INTERFACE TO TEST AGAINST — the question every arm below asserts before it tests, and
   the one the seal asks of the whole platform at once. Either form is an answer; neither is a defect. */
static bool idl_arg_iface_stated(const IdlMember *m, int ti)
{
    DCHECK(ti >= 0 && ti < m->nargs,
           "§3.2.15's brand was asked about a position outside the member's own declared type list");
    return (m->arg_ifaces != NULL && m->arg_ifaces[ti].is != NULL) || m->iface != 0;
}

/* §3.2.15's "If V implements I". The POSITION's own predicate is the whole test where one was stated, and the
   declaration-wide class-plus-narrowing pair otherwise — the same override IdlDictMember::iface states for a
   dictionary's members, asked here for an argument list's positions. */
static bool idl_arg_implements(JSContext *ctx, const IdlMember *m, int ti, JSValueConst v)
{
    DCHECK(idl_arg_iface_stated(m, ti), "§3.2.15's brand test ran at a position that declared no interface");
    if (m->arg_ifaces != NULL && m->arg_ifaces[ti].is != NULL)
        return m->arg_ifaces[ti].is(ctx, v);
    return idl_is_iface(v, m->iface) && (m->iface_narrow == NULL || m->iface_narrow(v));
}

/* WHAT THE TypeError IS ABOUT. A per-position declaration names its interface in the IDL's own identifier;
   idl_iface_brand names a CLASS and has no identifier to give, and that absence is the positive statement
   "this declaration says which class, not which interface" rather than a field nobody wrote — so the phrase
   the message falls back to is the one that was there before any position could name itself. */
static const char *idl_arg_iface_subject(const IdlMember *m, int ti)
{
    DCHECK(idl_arg_iface_stated(m, ti), "the subject of §3.2.15's TypeError was asked for at a position that "
                                        "declared no interface");
    return (m->arg_ifaces != NULL && m->arg_ifaces[ti].is != NULL) ? m->arg_ifaces[ti].iface
                                                                   : "the declared interface";
}

/* EVERY BRANDING POSITION HAS A BRAND, over the whole platform at once — idl_seal_check_typed_arrays' sweep
   asked of the other half of a declared type. It is the SEAL rather than the conversion because a member whose
   brand was never stated is broken from the moment it is declared, and the conversion only finds out on the
   first call that reaches that position: a member nothing on this page happens to call would carry the defect
   to whichever page does. The set of types that ask is idl_type_brands_interface's and no copy of it. */
static void idl_seal_check_ifaces(void)
{
    int i, k;

    for (i = 0; i < g_n; i++) {
        const IdlMember *m = idl_member(i);

        for (k = 0; k < m->nargs; k++) {
            bool stated = m->arg_ifaces != NULL && m->arg_ifaces[k].is != NULL;

            DCHECKF(!idl_type_brands_interface(m->types[k]) ||
                    stated || m->iface != 0,
                    "member `%s` declares a Web IDL §3.2.15 interface type at position %d and names no "
                    "interface for it — §3.2.15 is \"If V implements I, then return … Throw a TypeError\", and "
                    "with no I there is nothing to test, so every value would reach the body. State it with "
                    "idl_iface_brand (the class, for an interface one class names exactly) or with "
                    "idl_arg_iface (the predicate and the identifier, for a position whose interface a class "
                    "cannot express or whose member declares more than one)",
                    m->name ? m->name : "(not installed)", k);
            DCHECKF(idl_type_brands_interface(m->types[k]) || !stated,
                    "member `%s` stated §3.2.15's interface at position %d, whose declared type asks for no "
                    "brand — no conversion reads it, so the declaration describes a position that never tests "
                    "against it",
                    m->name ? m->name : "(not installed)", k);
        }
    }
}

/* ---- Web IDL §3.2.18 Enumeration types' `E`, RESOLVED AT ONE DECLARED POSITION ----------------------------
 *
 * The same shape as §3.2.15's `I` directly above, one axis over, and `ti` means the same thing: the DECLARED
 * position the argument takes its statements from, derived once by the conversion (a variadic tail repeats the
 * last declared position), never the argument's own index.
 */
static const char *const *idl_arg_enum_values(const IdlMember *m, int ti)
{
    DCHECK(ti >= 0 && ti < m->nargs,
           "§3.2.18's value list was asked about a position outside the member's own declared type list");
    DCHECK(m->arg_enums != NULL && m->arg_enums[ti] != NULL,
           "§3.2.18 step 2 is a membership test and this position declared nothing to be a member OF — "
           "idl_args_seal asserts every position whose type admits an enumeration states its values, so this "
           "member was declared after the platform was sealed");
    return m->arg_enums[ti];
}

/* EVERY POSITION WHOSE TYPE ADMITS AN ENUMERATION HAS ONE, over the whole platform at once —
   idl_seal_check_ifaces' sweep asked of the other half of a declared type, and it is the SEAL rather than the
   conversion for that function's own reason: a member whose value list was never stated is broken from the
   moment it is declared, and the conversion only finds out on the first call that reaches the position, so a
   member nothing on this page happens to call would carry the defect to whichever page does. The set of types
   that ask is idl_type_admits_enumeration's and no copy of it. */
static void idl_seal_check_enums(void)
{
    int i, k;

    for (i = 0; i < g_n; i++) {
        const IdlMember *m = idl_member(i);

        for (k = 0; k < m->nargs; k++) {
            bool stated = m->arg_enums != NULL && m->arg_enums[k] != NULL;

            DCHECKF(!idl_type_admits_enumeration(m->types[k]) || stated,
                    "member `%s` declares a Web IDL §3.2.18 enumeration at position %d and names no values for "
                    "it — §3.2.18 step 2 is \"If S is not one of E's enumeration values, then throw a "
                    "TypeError\", and with no E there is nothing to be one of, so every string would reach the "
                    "body. State them with idl_arg_enum",
                    m->name ? m->name : "(not installed)", k);
            DCHECKF(idl_type_admits_enumeration(m->types[k]) || !stated,
                    "member `%s` stated §3.2.18's values at position %d, whose declared type asks for no "
                    "enumeration — no conversion reads them, so the declaration describes a position that "
                    "never tests against them",
                    m->name ? m->name : "(not installed)", k);
            DCHECKF(m->types[k] != IDL_ENUM_UNLESS_IFACE,
                    "member `%s` declares `(E or I)` at position %d, a type only the dictionary member walk "
                    "resolves. BUILD its argument arm (the interface test, then §3.2.18's conversion or fork) "
                    "beside IDL_STRING_UNLESS_IFACE's",
                    m->name ? m->name : "(not installed)", k);
        }
    }
}

/* ---- Web IDL §3.7 Interfaces' implementation-check an object, its `interface` INPUT, ACROSS EVERY MEMBER ---
 *
 * ONE INTERFACE HAS ONE IMPLEMENTATION TEST. §3.7's implementation-check takes a single `interface`, and
 * idl_this_iface pairs a PREDICATE with an IDENTIFIER by hand at every member that states one — so two members
 * of one interface can name two different tests, and the disagreement then decides which receivers each of
 * them accepts with nothing to say so. A member branded against a NEIGHBOURING component's predicate is the
 * same defect and reads as a copy-paste that compiled: it is the only kind of receiver bug that makes a member
 * refuse a receiver a browser accepts, which is a page-visible TypeError on a correct call rather than a
 * missing refusal. It is asked at the SEAL for idl_seal_check_ifaces' own reason — a declaration cannot see
 * the other declarations of its own interface, and the conversion would only find out on the first call that
 * reaches a member, so an interface nothing on this page happens to call would carry the disagreement to
 * whichever page does.
 *
 * THE OTHER DIRECTION IS NOT ASSERTED AND MUST NOT BE. One predicate legitimately answers for two identifiers
 * wherever this engine has a single class for an interface and for something that inherits it — a member of
 * `StyleSheet` reached on the only stylesheet objects that exist is answered by the very test a member of
 * `CSSStyleSheet` uses — so requiring the pairing to be injective would refuse a correct declaration.
 *
 * IT IS DEV-ONLY BODY AND NOT ONLY DEV-ONLY ASSERTS, WHICH IS A DELIBERATE DIFFERENCE FROM THE TWO CHECKS
 * ABOVE. The comparison below DEREFERENCES `this_iface`, and what guarantees it is non-NULL beside a non-NULL
 * `this_is` is a DCHECK in idl_this_iface — which is compiled out in exactly the build a live `strcmp` would
 * still run in. Leaving the loop live would trade a dev abort for a release segfault, so the read lives where
 * the statement that makes it safe lives.
 *
 * ── HALF OF THAT RESIDUAL IS DISCHARGED AND ITS NEXT-DIFF CLAUSE WAS WRONG TWICE ────────────────────────────
 * What stood here said the pool holds no member→interface link, and named as the next diff "the receiver
 * predicate recorded against the INTERFACE PROTOTYPE OBJECT … read at idl_install_method, the one point every
 * installed operation converges on, so an unbranded member installed on a converted prototype aborts naming
 * itself". The LINK is built — idl_assert_receiver_is_target resolves an install target to the interface whose
 * §3.7.3 object it is, and asks the half of the question that needs no convention: a member that DOES state a
 * receiver must state the interface §3.7.6 Attributes and §3.7.7 Operations call `target`, which is the
 * definition whose members are being defined on that object. Both of the clause's other halves are RECORDED
 * HERE RATHER THAN DELETED, because a reader who re-derives them will write them again.
 *   IT IS NOT ONE POINT. `idl_install_method` expands to idl_install_method_at, and idl_install_method_exposed_at
 *   forwards to it — but idl_install_method_unforgeable_at is a SECOND operation entry that calls neither, and
 *   §3.7.6's two accessor forms are two more. The address is therefore threaded from the caller and the
 *   question asked at each, exactly as idl_global_member_refused's is.
 *   AND `ABORTS NAMING ITSELF` IS THE WRONG SEVERITY, WHICH IS THE HALF THAT WOULD HAVE BEEN EXECUTED. A
 *   component converts PER MEMBER and not per component: a member that states no receiver still carries the
 *   receiver test its own body always had, while a converted neighbour's body carries a DCHECK where that test
 *   was — so an abort over an interface's unbranded members fires on members this engine answers CORRECTLY,
 *   which §Offensive-programming calls guarding an EXPECTATION rather than an error. Derive it rather than
 *   taking a count: `git grep -l idl_this_iface engine/host/browser` names the converted components, and in any
 *   one of them a declared member's body and an undeclared member's body differ by exactly that.
 *
 * NAMED RESIDUAL — COVERAGE IS STILL THE HALF THIS CANNOT ASK, AND IT IS THE HALF THAT MATTERS MOST WHILE THE
 * PLATFORM IS BEING CONVERTED. WHAT IS NOT COVERED: whether a member installed on an interface's §3.7.3 object
 * states a receiver AT ALL. Nothing in this engine can tell a member that has not been converted yet — correct,
 * and refusing its own receivers one step later than §3.7 does — from one whose component finished converting
 * and which simply forgot, because the difference is a test in a C BODY and no engine-side derivation reaches
 * it. WHAT THE NEXT DIFF BUILDS: the component's own STATEMENT that an interface's conversion is finished,
 * `idl_receivers_complete(ctx, proto, iface)` called where the component has just installed that interface's
 * members, asserting against a per-prototype record written where idl_assert_receiver_is_target returns for a
 * member with no receiver — a record and not a walk of the finished object, because a step function carries its
 * pool entry in a magic no public entry reads back (there is no JS_StepIdOf and quickjs-step.h declares none),
 * so the members on a prototype cannot be recovered from the prototype. Each conversion diff then ends in that
 * one line, and from that line on the interface cannot gain an unbranded member. HOW ITS ABSENCE WOULD SHOW:
 * the observation is over an INTERFACE and not over a member — call each of an interface's own operations on a
 * plain object; a converted interface answers uniformly with §3.7's TypeError, and a member that states nothing
 * is the one that reaches its body instead, with nothing in the engine disagreeing.
 * AND THAT DIFF OWES A MEASUREMENT RATHER THAN AN ASSUMPTION — how many installs reach a §3.7.3 object at all,
 * against how many land on the targets §3.7.6 Attributes' and §3.7.7 Operations' unforgeable-and-[Global] arm
 * sends elsewhere, and how many of the first state nothing. It is a RUNTIME measurement, and the cheap substitute
 * answers the opposite: install order is a property of the CALL GRAPH and a line-number pass over the source
 * reads LEXICAL order, so a component whose installs sit in a helper DEFINED ABOVE THE FUNCTION THAT TAGS AND
 * THEN CALLS IT reads as tagging late when the tag precedes the call by one line. Ask it where the tag and the
 * install both actually run.
 * THE ORDERING IS NO LONGER A PRECONDITION, which retires the other half of that clause: this once said that a
 * prototype tagged AFTER its first install was an ordering to be fixed at those components rather than a case
 * this check could skip. A target whose §3.7.3 census row does not exist yet takes the same arm as a [Global]
 * object — it is not an interface prototype object AS FAR AS THIS REALM HAS BEEN TOLD — so the check answers
 * the same either way and no component owes an ordering for it. What that costs is coverage and not
 * correctness, and it is part of the measurement above rather than a separate question.
 */
static void idl_seal_check_receivers(void)
{
#if APICLIENT_DEV
    int i, k;

    for (i = 0; i < g_n; i++) {
        const IdlMember *m = idl_member(i);

        if (m->this_is == NULL) continue;
        DCHECK(m->this_iface != NULL,
               "a member carries §3.7's implementation test with no interface identifier beside it — "
               "idl_this_iface sets the two together, so a member holding one of them was written to by "
               "something that is not that declaration");
        for (k = 0; k < i; k++) {
            const IdlMember *o = idl_member(k);

            if (o->this_is == NULL || strcmp(o->this_iface, m->this_iface) != 0) continue;
            DCHECKF(o->this_is == m->this_is,
                    "members `%s` and `%s` both declare interface %s as their receiver and name two different "
                    "implementation tests for it — Web IDL §3.7 Interfaces' implementation-check an object "
                    "takes ONE `interface`, so one of these two members refuses receivers the other accepts "
                    "and a page calling both on the same object is told the object implements the interface "
                    "and does not. State the interface's own predicate at both",
                    o->name ? o->name : "(not installed)", m->name ? m->name : "(not installed)",
                    m->this_iface);
        }
    }
#endif
}

static int idl_declared_positions(const IdlMember *m)
{
    DCHECK(!m->variadic || m->nargs >= 1,
           "a variadic member declared no types at all — the tail's type is what `T...` means, so there is "
           "always at least one");
    return m->variadic ? m->nargs - 1 : m->nargs;
}

/* WEB IDL §3.7.7 Operations' `length`, DERIVED FROM THE DECLARATION AND NEVER PASSED IN.
 *
 * §3.7.7's create-an-operation-function ends verbatim: "Compute the effective overload set for regular
 * operations … with identifier id on target and with argument count 0, and let S be the result. Let length be
 * the length of the shortest argument list in the entries in S. Let F be CreateBuiltinFunction(steps, length,
 * id, « », realm)." §3.7.1 Interface object and §3.7.2 Legacy factory functions say the SAME sentence for a
 * constructor and for a legacy factory function, over their own effective overload sets, so one derivation
 * serves all three shapes this pool mints.
 *
 * IT IS THE NUMBER §3.6 STEP 5's ARITY CHECK ALREADY COMPUTES, and that is not a coincidence — both are "how
 * many arguments does the entry that survived require", asked at argument count 0. Web IDL §2.5.8 Overloading's
 * compute-the-effective-overload-set is what makes them the same: with N = 0, step 5.4's `max` is the member's
 * own maxarg, so step 5.7's variadic expansion (i runs n to max − 1) appends NOTHING and only step 5.9's
 * trailing loop can shorten a tuple. That loop breaks when "arguments[i] is not optional (i.e., it is not
 * marked as optional and is not a final, variadic argument)", so it walks back over exactly the positions this
 * declaration calls optional PLUS a variadic tail — which is `idl_first_optional` and `idl_declared_positions`
 * respectively, and the shortest tuple in S is therefore the smaller of the two.
 *
 * THE SPLIT MEMBERS ARE THE CASE WORTH CHECKING, AND THEY COME OUT RIGHT BY THE ALGORITHM RATHER THAN BY LUCK.
 * `idl_shortest_first_optional` names the SHORTER entry OUTRIGHT, and §3.7.7's "shortest argument list in
 * the entries in S" is exactly that: S holds both entries' tuples, the shorter entry's type list ends at
 * `split_at`, and idl_seal_check_splits asserts `first_optional <= split_at + 1` and that a split member is
 * not variadic — so
 * the shorter entry's own shortest tuple is at most `split_at + 1`, the longer entry's is at least that (its
 * own first optional is declared PAST the split), and the minimum over S is the shorter entry's. `postMessage`
 * is 1 and `scroll` is 0, which is what a browser answers.
 *
 * IT USED TO REACH THAT SAME ANSWER THROUGH `idl_split_longer_survived(m, 0)` RATHER THAN BY NAMING THE
 * ENTRY, and the retired reasoning is rewritten rather than deleted because a reader who re-derives it
 * writes `0` again — and `0` is now an ENTRY ORDINAL, whose agreement with the old ARGUMENT COUNT is the
 * coincidence idl_first_optional_of's own comment exists to deny. The paragraph above is what makes the two
 * agree; nothing about the number does.
 *
 * A PER-CALL-SITE `length` PARAMETER IS WHAT THIS REPLACES. Seven mixin installs reaching ONE declaration
 * disagreed with each other about it — five said 1 and two said 0 for the identical arity — and `new Event()`'s
 * interface object carried the DECLARED ARITY 2 where §3.7.1 computes 1. Neither could be caught from the
 * outside: a `length` is a number a page reads and a feature detection branches on, and nothing compared it
 * with the declaration standing one file away. */
static int idl_member_length_of(const IdlMember *m)
{
    int declared  = idl_declared_positions(m);
    int first_opt = idl_shortest_first_optional(m);

    DCHECK(first_opt >= 0 && declared >= 0,
           "a member's declaration reached §3.7.7 Operations' length with a negative position count — both "
           "halves are indices into its own type list, and idl_method_id_ext sets them at declaration");
    return first_opt < declared ? first_opt : declared;
}

/* WHAT ONE NESTED-CONVERSION FRAME OWNS, declared ONCE. The state's own visit walks every declared frame
   through this, and the reset below discharges the same declaration with the freeing consumer — so a value
   added to a frame is added in one place and both consumers see it. */
/* THE ARM PHASES of a position whose §3.2.25 union is decided by `? GetMethod(V, %Symbol.iterator%)` — see
   idl_union_seq_arm below, which is where they are explained. They are declared HERE because a level starts
   holding one and the level machinery stands before that function. */
enum { IDL_UNI_ASK = 0, IDL_UNI_STRING, IDL_UNI_SEQUENCE, IDL_UNI_UNKNOWN_SEQUENCE, IDL_UNI_NULL };

/* ---- ONE LEVEL OF §3.2.17: STARTED, VISITED, CLEARED ------------------------------------------------------
 *
 * See idl_args.h for what a level IS and why the conversion is a stack of them rather than C recursion. */

static void idl_level_visit(JSContext *ctx, IdlDictLevel *l, JSStepVisit *v)
{
    v->val(ctx, &l->src);
    v->val(ctx, &l->out);
    v->val(ctx, &l->mv);
    v->val(ctx, &l->seq_list);
    iter_cursor_visit(ctx, &l->seq, v);
}

/* Release everything one level holds and leave it empty. Safe on a level that was never used: a zeroed state's
   JSValue is the non-refcounted integer 0, so freeing it does nothing. */
static void idl_level_clear(JSContext *ctx, IdlDictLevel *l)
{
    idl_level_visit(ctx, l, JS_StepFreeVisitor());
    memset(l, 0, sizeof *l);
    l->src = l->out = l->mv = l->seq_list = JS_UNDEFINED;
}

/* BEGIN one level over `src`, which the CALLER has already brought past §3.2.17 step 1 — see
   idl_dict_walk_start for why that step belongs there.
   THE STATE IS COMPLETE BEFORE THE FIRST OPERATION THAT CAN THROW: `out` is the only allocation, and everything
   the level owns is placed before it, so a failure to mint it tears down through the same visit that would have
   named the rest and leaves nothing half-adopted.
   Returns 0, or -1 with a throw live (the object could not be minted). */
static int idl_level_start(JSContext *ctx, IdlDictLevel *l, JSValueConst src,
                           const IdlDictMember *members, int n, const JSAtom *atoms, const char *name,
                           JSClassID iface, bool (*narrow)(JSValueConst v))
{
    DCHECK(members != NULL && atoms != NULL && n > 0,
           "a §3.2.17 dictionary conversion was started with no member list or no interned names — the atoms "
           "must outlive the suspension between a member read's two halves, which is why they are interned at "
           "declaration (idl_dict_declare) and never made per read");
    l->members   = members;
    l->atoms     = atoms;
    l->name      = name;
    l->n         = n;
    l->iface     = iface;
    l->narrow    = narrow;
    l->mi        = 0;
    l->mphase    = 0;
    l->mv        = JS_UNDEFINED;
    l->seq_list  = JS_UNDEFINED;
    l->seq_n     = 0;
    l->seq_len   = 0;
    l->seq_phase = 0;
    l->uni_phase = IDL_UNI_ASK;
    iter_cursor_init(&l->seq);
    l->src = JS_DupValue(ctx, src);
    /* Step 2's idlDict is an IDL value, not an object the page can reach, so it has no prototype: a member the
       dictionary lacks is absent to every reader rather than read through the page's Object.prototype. */
    l->out = JS_NewObjectProto(ctx, JS_NULL);
    if (JS_IsException(l->out)) {
        l->out = JS_UNDEFINED;
        JS_FreeValue(ctx, l->src);
        l->src = JS_UNDEFINED;
        return -1;
    }
    return 0;
}

/* THE SAME, FOR A DICTIONARY A MEMBER NAMED. Its member list, its interned atoms and its IDL identifier all
   come from the ONE declaration the member points at.
   ITS §3.2.15 CLASS IS THE MEMBER'S OWN AND NEVER THE OUTER LEVEL'S. A declaration-wide class (idl_iface_brand)
   belongs to the DECLARATION that stated it, and a nested dictionary is reached through a member instead — so
   inheriting the outer one would brand this dictionary's interface-typed members against the outer dictionary's
   interface. Zero is therefore stated, and each interface-typed member of a nested dictionary names its own
   class (IdlDictMember::iface); the conversion's own `want != 0` assert is what refuses one that did not.
   AND ITS NARROWING TOO, for the same reason and out of the same member — IdlDictMember::iface_narrow, which a
   residual here used to name as the next diff. A pushed level carries no declaration-wide narrowing either, so
   a nested member whose IDL writes a union of two interface types sharing one class id (Intersection Observer
   §2.4's `(Element or Document)? root` is the shape) states its narrowing on the member exactly as it states
   its class, and the two arms below read the pair through idl_member_iface. NULL there is the member saying
   its class names its interface exactly, never a narrowing nobody wrote. */
static int idl_level_start_decl(JSContext *ctx, IdlDictLevel *l, JSValueConst src, const IdlDictDecl *d)
{
    DCHECK(d != NULL, "a §3.2.17 level was pushed with no dictionary declaration behind it — the dictionary is "
                      "half of what a level-pushing member type states");
    return idl_level_start(ctx, l, src, d->members, d->n, idl_dict_atoms(d), d->name, 0, NULL);
}

/* ---- A PUSHED LEVEL, AS A FRAME ---------------------------------------------------------------------------- */

static void idl_conv_frame_visit(JSContext *ctx, IdlConvFrame *f, JSStepVisit *v)
{
    iter_cursor_visit(ctx, &f->cur, v);
    /* THE RECORD CURSOR'S THREE OWNED VALUES, named here for the same reason every other line of this
       function is: a frame is BYTE-COPIED by a deep fork and re-taken only through this walk, so a value the
       visit does not name is one the sibling shares and the first teardown frees under the other. */
    record_cursor_visit(ctx, &f->rec, v);
    v->val(ctx, &f->src);
    v->val(ctx, &f->list);
    idl_level_visit(ctx, &f->lvl, v);
}

/* Release everything one frame holds and leave it empty. Safe on a frame that was never used: a zeroed state's
   JSValue is the non-refcounted integer 0, so freeing it does nothing. */
static void idl_conv_frame_clear(JSContext *ctx, IdlConvFrame *f)
{
    idl_conv_frame_visit(ctx, f, JS_StepFreeVisitor());
    memset(f, 0, sizeof *f);
    f->src = f->list = JS_UNDEFINED;
    f->lvl.src = f->lvl.out = f->lvl.mv = f->lvl.seq_list = JS_UNDEFINED;
    /* AND THE RECORD CURSOR'S, WHICH ARE NOT JS_UNDEFINED AFTER A MEMSET. A zeroed JSValue is the
       non-refcounted INTEGER 0, so freeing one is harmless — but READING one is not: `name` would be the
       number 0 rather than a key. record_cursor_init states that invariant once, so this asks it rather than
       re-spelling which three slots the cursor holds. */
    record_cursor_init(&f->rec);
}

/* PUSH one level and hand the caller its frame to fill — the CAPACITY check and the clear, which are the same
   for both kinds, stated once. Everything that differs between a dictionary level and a sequence level is what
   the caller writes into the frame it gets back.
   THE FRAMES ARRIVE AS A PARAMETER and are never stored on the walk — see idl_args.h: a byte-copying deep fork
   would carry a stored pointer into the ORIGINAL state block, so the host re-derives them from its own layout on
   every entry and there is nothing here to go stale. */
static IdlConvFrame *idl_conv_push(JSContext *ctx, IdlDictWalk *w, IdlConvFrame *frames, int frames_cap,
                                   uint8_t kind)
{
    IdlConvFrame *f;

    CHECK(w->conv_sp < frames_cap,
          "a nested IDL conversion went deeper than the DECLARED type tree — the depth is computed from the "
          "declaration (idl_members_depth, over exactly the types idl_type_pushes_level names) and the host "
          "sized its frames for it, so this means the two have drifted apart");
    f = &frames[w->conv_sp++];
    idl_conv_frame_clear(ctx, f);
    f->kind = kind;
    return f;
}

static void idl_conv_pop(JSContext *ctx, IdlDictWalk *w, IdlConvFrame *frames)
{
    DCHECK(w->conv_sp > 0, "a nested IDL conversion popped a frame it never pushed");
    idl_conv_frame_clear(ctx, &frames[--w->conv_sp]);
}

/* THE LEVEL IN FLIGHT AT A STACK POSITION — level zero is the walk's own and every pushed one is its frame's.
   ONE accessor, because "which level" is asked at the member loop, at every push and at every pop, and three
   readings of one piece of arithmetic are three chances to be off by one. */
static IdlDictLevel *idl_level_at(IdlDictWalk *w, IdlConvFrame *frames, int sp)
{
    DCHECK(sp >= 0 && sp <= (int)w->conv_sp,
           "a §3.2.17 level was asked for at a stack position that is not live");
    DCHECK(sp == 0 || frames != NULL,
           "a pushed §3.2.17 level was asked for through a null frame block — the frames and their count are "
           "one statement of the host's layout");
    return sp == 0 ? &w->lvl : &frames[sp - 1].lvl;
}

/* Element `i` of a list a conversion builds (an IDL sequence's or record's values, a record's [key, value] pair,
   a variadic member's converted tail), written by [[DefineOwnProperty]] (ECMA-262 §7.3.6
   CreateDataPropertyOrThrow): each is an Array of the page's realm, and a [[Set]] at or past its end consults
   %Array.prototype%, where a page may put a setter. Takes `v`; answers -1 with the throw pending. */
static int idl_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)
{
    return JS_DefinePropertyValueUint32(ctx, list, i, v, JS_PROP_C_W_E);
}

/* DRIVE THE TOP FRAME'S SEQUENCE one re-entry's worth — §3.2.21.1 Creating a sequence from an iterable's repeat
   loop, whose step 3.1 "Let next be ? IteratorStepValue(iteratorRecord)" is the page's code and whose step 3.3
   element conversion is too. It handles the two phases that are NOT a member loop; once an element has taken
   §3.2.25's dictionary arm the frame holds a §3.2.17 LEVEL and the one member loop runs it, exactly as it runs
   every other level.
   THE WEAK SECOND COPY OF §3.2.17 THAT USED TO LIVE HERE IS GONE. It converted DOMString, DOMString? and
   another such sequence and aborted on everything else, so a `DOMRectInit` reached through a sequence refused
   the four `unrestricted double` members the one loop already converts. Two copies of one section is the dual
   system this engine forbids, and the seam between them is where its bugs were.
   Returns >0 (the caller returns it — parked inside the page's iterator or a `toString`), 0 having advanced the
   frame, or -1 with a throw live. `in` is CONSUMED. */
static int idl_conv_seq_run(JSContext *ctx, JSStepHdr *hdr, IdlDictWalk *w, IdlConvFrame *frames,
                            JSValue in, JSValue **out_cb, int *out_argc)
{
    IdlConvFrame *f;
    int r;

    DCHECK(w->conv_sp > 0, "the sequence driver was run with no frame under it");
    f = &frames[w->conv_sp - 1];
    DCHECK(f->kind == IDL_FRAME_SEQUENCE,
           "the sequence driver was handed a frame that is converting a plain dictionary — a dictionary level "
           "has no iterator and no list, and its whole drive is the member loop");
    /* AND IT STATED WHAT ITS ELEMENTS ARE. idl_conv_push CLEARS the frame, so an unstated `elem` is zero —
       which is IDL_DOMSTRING, a real type this driver would silently read as "not the bare-dictionary
       element" and send down §3.2.25's clause chain. That is the defaulted-field shape: a hole that is
       indistinguishable from an answer. The two types below are the whole population a sequence frame is ever
       pushed for, so naming both is what makes a third one a crash rather than a wrong arm. */
    DCHECK(f->elem == IDL_SEQUENCE_STRING_OR_DICT || f->elem == IDL_SEQUENCE_DICT,
           "a §3.2.21 sequence frame was pushed without stating its ELEMENT type — the frame is cleared at the "
           "push, so an unstated one reads as IDL_DOMSTRING and takes §3.2.25's arm chain for a sequence whose "
           "elements have no arm at all");
    if (f->phase == IDL_CONV_PULL) {
        r = iter_cursor_run(ctx, hdr, &f->cur, f->src, in, out_cb, out_argc);
        if (r > 0) return r;          /* parked ON THIS ELEMENT, at THIS depth */
        if (r < 0) return -1;
        if (f->cur.done) {
            JSValue done = f->list;

            f->list = JS_UNDEFINED;
            idl_conv_pop(ctx, w, frames);
            {   /* the level below is the MEMBER that named this sequence, waiting for its value */
                IdlDictLevel *p = idl_level_at(w, frames, w->conv_sp);

                DCHECK(p->mphase == 1,
                       "a nested sequence finished under a level that was not converting a member — a level is "
                       "pushed from exactly one place, and this is not where it returns to");
                JS_FreeValue(ctx, p->mv);
                p->mv = done;
                p->mphase = 2;
            }
            return 0;
        }
        /* §3.2.25 over `(DOMString or D)`, in the union algorithm's own ORDER: null and undefined take the
           dictionary arm (step 4 "If V is null or undefined"), any Object takes it (step 11 "If V is an
           Object", whose 11.4 names the dictionary — step 10's callback clause names no entry, since this
           union declares no callback type), and everything else falls through to step 15 "If types includes
           a string type, then return the result of converting V to that type".
           THE NUMBERS HERE WERE 4, 10 AND 12, AND THE LAST TWO WERE WRONG — step 10 is "If IsCallable(V) is
           true" and step 12 is "If V is a Boolean", so each clause was cited as a neighbour that does
           something else. That exact pair was found and repaired at the ARGUMENT resolution site and in the
           declaration, and this THIRD copy of the same sentence was left standing: a spec sentence written at
           several sites is diffed against its siblings before any of them is diffed against the spec, because
           a repair made in one copy is invisible from the others. §3.2.25's steps 4 through 14 each hold a
           nested list, so a flat item count of that algorithm drifts from step 4 onward.
           AND FOR AN UNKNOWN ELEMENT THE ARM IS FORKED RATHER THAN CROSSED, which is the same answer the same
           union gets at an argument position and was NOT the answer here. Crossing placed the unknown in the
           list and every consumer of that list asks `JS_IsString`, which a concolic fails BY CONSTRUCTION —
           so `{elements: [location.hash]}` was read as a SanitizerElementNamespaceWithAttributes and had its
           `name` fetched off the unknown, the arm decided by a fact about this engine's value class rather
           than by the page's value. Step 11.4 runs §3.2.17's member WALK and step 15 runs none, so the two
           arms differ in what the conversion PERFORMS and no single placed value is on both.
           Outcome 0 is the dictionary arm, per step_fork_run's rule that outcome 0 is the ordinary
           completion: it is the arm §3.2.25 gives the Object an unknown is represented BY, and the arm every
           consumer of the crossed value already reached. */
        if (f->elem == IDL_SEQUENCE_DICT) {
            /* `sequence<D>` — §3.2.17 IS the whole element conversion, so there is no clause chain to walk and
               nothing about the element to test. THAT IS WHY A CONCOLIC ELEMENT IS NOT FORKED HERE and the arm
               ask below is skipped rather than answered: a fork needs two worlds the conversion tells apart,
               and this element type has one. An unknown element reaches §3.2.17 exactly as a known Object
               does, and every member read off it yields another unknown — which is what IDL_DICT already does
               at an argument position and why idl_concolic_rule leaves both alone.
               §3.2.17 STEP 1 IS THE REFUSAL: "If jsDict is not an Object and jsDict is neither undefined nor
               null, then throw a TypeError" — so null and undefined are admitted and become the element's
               all-defaults dictionary, and every other non-object throws. */
            if (!JS_IsObject(f->cur.value) && !JS_IsNull(f->cur.value) && !JS_IsUndefined(f->cur.value)) {
                JS_ThrowTypeError(ctx, "a sequence<dictionary> element is neither an object, null nor "
                                       "undefined");
                return -1;
            }
            if (idl_level_start_decl(ctx, &f->lvl, f->cur.value, f->d) < 0) return -1;
            f->phase = IDL_CONV_MEMBERS;
            return 0;
        }
        if (concolic_is(f->cur.value)) {
            f->phase = IDL_CONV_ARM;   /* the ASK is the resume point — the pull cannot be, it advances */
        } else if (JS_IsObject(f->cur.value) || JS_IsNull(f->cur.value) || JS_IsUndefined(f->cur.value)) {
            if (idl_level_start_decl(ctx, &f->lvl, f->cur.value, f->d) < 0) return -1;
            f->phase = IDL_CONV_MEMBERS;
            return 0;
        } else {
            f->phase = IDL_CONV_STRING;
            return 0;
        }
    }
    if (f->phase == IDL_CONV_ARM) {
        JSValue ex;
        int arm = 0, real;

        DCHECK(concolic_is(f->cur.value),
               "a sequence element reached §3.2.25's fork holding a value the page determined — the arm is "
               "forked only where it cannot be tested, and a known value is decided by the clause chain "
               "above");
        DCHECK(idl_concolic_rule(IDL_STRING_OR_DICT) == IDL_CONCOLIC_FORKS,
               "this conversion forked §3.2.25's arm for an element type idl_args.h does not declare as one "
               "it forks — the SITE and the rule are the two halves of one statement, and the element type "
               "here is the same `(DOMString or D)` an argument position declares");
        ex = concolic_example(ctx, f->cur.value);
        DCHECK(!JS_IsObject(ex),
               "a `(DOMString or D)` element's unknown carries an OBJECT as its concrete example — an example "
               "is the value this engine COMPUTED, so it is a primitive, and §3.2.25 over an object one would "
               "name the dictionary arm from a value no run ever produced");
        /* Step 4 and step 11 are one arm here: the example is what the page's value WAS on this flow's own
           reading, so null takes the dictionary exactly as a real null does. */
        real = JS_IsUndefined(ex) ? JS_OUTCOME_REAL_UNSTATED : (JS_IsNull(ex) ? 0 : 1);
        JS_FreeValue(ctx, ex);
        r = step_fork_run(ctx, hdr, f->cur.value, "§3.2.25 (DOMString or dictionary) element arm", 2, real,
                          &arm);
        if (r > 0) return r;   /* the sibling's snapshot is taken HERE, at this element and this depth */
        if (r < 0) return -1;
        if (arm != 0) {
            /* STEP 15'S ARM FOR AN UNKNOWN: §3.2.10 DOMString's conversion is one this boundary does not
               perform on unknown external input (idl_concolic_rule answers CROSSES for it), so the element is
               PLACED as itself and the body reads its bytes through the shape and the example. Taking the
               IDL_CONV_STRING phase instead would hand step_tostring_run a concolic, which the C boundary
               asserts against. */
            idl_list_put(ctx, f->list, f->n++, JS_DupValue(ctx, f->cur.value));
            f->phase = IDL_CONV_PULL;
            return 0;
        }
        if (idl_level_start_decl(ctx, &f->lvl, f->cur.value, f->d) < 0) return -1;
        f->phase = IDL_CONV_MEMBERS;
        return 0;
    }
    DCHECK(f->phase == IDL_CONV_STRING, "a sequence frame resumed at a phase it never parks in");
    {
        JSValue str = JS_UNDEFINED;

        r = step_tostring_run(ctx, hdr, f->cur.value, in, &str, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return -1;
        idl_list_put(ctx, f->list, f->n++, str);
        f->phase = IDL_CONV_PULL;
    }
    return 0;
}

/* ---- `? GetMethod(V, %Symbol.iterator%)`: THE ARM, AS A REQUEST -------------------------------------------
 *
 * TWO ALGORITHMS ASK THIS ONE QUESTION, and they are stated here once because a second copy is a second notion
 * of GetMethod that can answer differently:
 *   - §3.2.25 Union types over `(DOMString or sequence<DOMString>)` and `(double or sequence<double>)`. The
 *     member types are a flat type and a sequence and NOTHING else, so steps 4 through 10 name no arm the
 *     union has and the whole decision is step 11.2 against the flat clause below it.
 *   - §3.6 Overload resolution algorithm step 12's SEQUENCE clause — "Otherwise: if V is an Object and there
 *     is an entry in S that has … a sequence type … and after performing the following steps, Let method be
 *     ? GetMethod(V, %Symbol.iterator%). method is not undefined, then remove from S all other entries."
 * Either way it is a [[Get]] of the PAGE'S value, so this is a rest point, and which arm it answered has to
 * survive the rest.
 *
 * WHY THE METHOD IS HANDED TO THE CURSOR RATHER THAN RE-READ. §3.2.21.1's "creating a sequence from an
 * iterable" takes the iterable AND the method the caller already obtained — which is why §3.6 step 14 says
 * "creating a sequence of type T from V and method" rather than converting V afresh. A cursor that read
 * @@iterator itself would perform the property access twice for one conversion, which a Proxy `get` trap
 * counts and an accessor can answer differently the second time. iter_cursor_init_from_method is that second
 * entry, and it is why the method is never held on this state across a park: it is consumed on the entry that
 * completes the read. Its phases (IDL_UNI_ASK and the two arms) are declared with the LEVEL above, because a
 * level starts holding one and the level machinery stands before this. */

/* Resolve the arm at `v`: `flat_arm` (there is no @@iterator) or `seq_arm` (there is, with this machine's
   cursor already planted on the method the page gave). §3.2.25 step 2's null arm is the CALLER's — it runs
   none of the page's code and the callers place the IDL null in different slots — and so is §3.6 step 12's
   undefined/null/non-object clause chain, for the same reason.
   `phase` IS THE CALLER'S BYTE and not a fixed field, because which conversions can be in flight at once
   differs: a union arm and a dictionary member's union arm never overlap, while an OVERLOAD arm that resolved
   to a dictionary is still live while that dictionary's members convert. See JSIdlArgsState::ovl_phase.
   `*pin` is the request answer on the way in and is CLEARED when it was consumed, because a resume that lands
   here on its way back INTO the sequence still has to hand that answer to the cursor. Returns >0 (the caller
   returns it), 0 with *pout set, or -1 with a throw live. */
static int idl_union_seq_arm(JSContext *ctx, JSStepHdr *hdr, IdlDictLevel *w, uint8_t *phase, JSValueConst v,
                             JSValue *pin, IdlArgType *pout, IdlArgType seq_arm, IdlArgType flat_arm,
                             JSValue **out_cb, int *out_argc)
{
    /* §3.2.25 step 11 asks its whole question of an OBJECT; every other value reaches the flat clause without
       a read. (§3.6's caller has already refused a non-object, so this line is the union's alone.) */
    if (*phase == IDL_UNI_ASK && !JS_IsObject(v))
        *phase = IDL_UNI_STRING;
    if (*phase == IDL_UNI_ASK) {
        JSValue method = JS_UNDEFINED;
        int r = step_getprop_run(ctx, hdr, v, JS_WellKnownSymbolAtom(JS_WKS_ITERATOR), *pin, &method,
                                 out_cb, out_argc);

        *pin = JS_UNDEFINED;
        if (r > 0) return r;      /* parked INSIDE the page's @@iterator getter or its Proxy trap */
        if (r < 0) return -1;
        /* ECMAScript's GetMethod, which is the operation §3.2.25 step 11.2 and §3.6 step 12's sequence clause
           both name and not a plain [[Get]]. Its three steps after the read are stated ONCE, in idl_iter.c:
           undefined and null are "there is no method" and fall through to the flat arm, and anything else that
           is not callable is a TypeError rather than a quiet second arm. The copy that stood here was the same
           three lines, and the two other unions in the tree each spelled the question a third way. */
        r = idl_get_method(ctx, method, "the value's @@iterator");
        if (r <= 0) {
            JS_FreeValue(ctx, method);
            if (r < 0) return -1;
            *phase = IDL_UNI_STRING;
        } else {
            /* THE STATE IS COMPLETE BEFORE THE METHOD IS HANDED OVER: the list is placed on the machine
               first, so a failure here tears down through the same `visit` that would have named it, and the
               method is released by the one branch that still owns it. */
            DCHECK(w->seq_phase == 0,
                   "the union's sequence arm was chosen while a sequence was already in flight on this "
                   "machine — one argument is converted at a time, so the cursor has exactly one user");
            w->seq_list = JS_NewArray(ctx);
            if (JS_IsException(w->seq_list)) {
                w->seq_list = JS_UNDEFINED;
                JS_FreeValue(ctx, method);
                return -1;
            }
            iter_cursor_init_from_method(ctx, &w->seq, method);   /* CONSUMES `method` */
            w->seq_phase = 1;
            *phase = IDL_UNI_SEQUENCE;
        }
    }
    DCHECK(*phase == IDL_UNI_STRING || *phase == IDL_UNI_SEQUENCE,
           "a position whose arm is decided by @@iterator resumed at an arm neither §3.2.25 step 11.2 nor "
           "§3.6 step 12's sequence clause parks in");
    /* WHICH TWO TYPES THE TWO OUTCOMES ARE is the only thing each caller states for itself; the
       `? GetMethod(V, %Symbol.iterator%)` read above is the ALGORITHM's and is stated once. `IDL_UNI_STRING`
       names the FLAT arm rather than a string one — the phase is "there was no @@iterator", which is the same
       fact for every caller of this shape, and §3.6's flat arm is a DICTIONARY rather than a string at all. */
    *pout = (*phase == IDL_UNI_SEQUENCE) ? seq_arm : flat_arm;
    return 0;
}

/* The arms of `declared` a type facet `ty` admits, in §3.2.25's order: an Object takes step 11.2's sequence arm
   (an @@iterator) or, with none, step 11.5's record arm, and falls to the flat arm (step 15's string type, or
   step 17's numeric type) only when no record arm is declared; null and undefined take step 2's null arm when
   the union is nullable. */
static unsigned idl_union_arms_admitted(unsigned ty, unsigned declared)
{
    const unsigned objs = CONCOLIC_TYF_OBJECT | CONCOLIC_TYF_FUNCTION;
    const unsigned nullish = (declared & IDL_UNION_ARM_NULL) ? CONCOLIC_TYF_NULL | CONCOLIC_TYF_UNDEFINED : 0;
    unsigned admitted = 0;

    if ((ty & ~objs & ~nullish) || ((ty & objs) && !(declared & IDL_UNION_ARM_RECORD)))
        admitted |= IDL_UNION_ARM_FLAT;
    if ((ty & objs) && (declared & IDL_UNION_ARM_SEQUENCE)) admitted |= IDL_UNION_ARM_SEQUENCE;
    if ((ty & objs) && (declared & IDL_UNION_ARM_RECORD)) admitted |= IDL_UNION_ARM_RECORD;
    if (ty & nullish) admitted |= IDL_UNION_ARM_NULL;
    return admitted;
}

/* §3.2.25 step 11's arm for an Object example, run on the example where that runs no page code: step 11.2's
   GetMethod(V, %Symbol.iterator%) over the own data slots of a chain of ordinary objects, its absence taking
   step 11.5's record arm, or the flat arm where no record arm is declared. -1 (unstated) where a link
   is not an ordinary object or the slot is an accessor, whose answer is the page's code, and where the method
   is present and not callable, which is GetMethod's TypeError rather than an arm. */
static int idl_union_object_example_arm(JSContext *ctx, JSValueConst ex, unsigned declared)
{
    JSAtom iter = JS_WellKnownSymbolAtom(JS_WKS_ITERATOR);
    JSValue o = JS_DupValue(ctx, ex);
    int arm = -1;

    while (JS_IsObject(o) && JS_GetClassID(o) == JS_CLASS_OBJECT) {
        JSPropertyDescriptor d;
        int has = JS_GetOwnSlotDesc(ctx, &d, o, iter);
        JSValue next;

        CHECK(has >= 0, "an ordinary object's own @@iterator slot could not be read back");
        if (has) {
            if ((d.flags & JS_PROP_TMASK) == JS_PROP_GETSET) arm = -1;
            else if (JS_IsUndefined(d.value) || JS_IsNull(d.value))
                arm = (declared & IDL_UNION_ARM_RECORD) ? IDL_UNION_ARM_RECORD : IDL_UNION_ARM_FLAT;
            else arm = JS_IsFunction(ctx, d.value) ? IDL_UNION_ARM_SEQUENCE : -1;
            JS_FreeValue(ctx, d.value);
            JS_FreeValue(ctx, d.getter);
            JS_FreeValue(ctx, d.setter);
            break;
        }
        next = JS_GetPrototype(ctx, o);
        JS_FreeValue(ctx, o);
        o = next;
        if (JS_IsNull(o))
            arm = (declared & IDL_UNION_ARM_RECORD) ? IDL_UNION_ARM_RECORD : IDL_UNION_ARM_FLAT;
    }
    JS_FreeValue(ctx, o);
    return arm;
}

/* See idl_args.h. */
int idl_union_unknown_arm(JSContext *ctx, JSStepHdr *hdr, JSValueConst v, unsigned declared,
                          const char *const ops[16], JSValue *pin, unsigned *parm)
{
    const unsigned objs = CONCOLIC_TYF_OBJECT | CONCOLIC_TYF_FUNCTION;
    const unsigned nullish = (declared & IDL_UNION_ARM_NULL) ? CONCOLIC_TYF_NULL | CONCOLIC_TYF_UNDEFINED : 0;
    unsigned ty = concolic_operand_types(v), admitted = idl_union_arms_admitted(ty, declared), arms[4];
    int n = 0, ex_arm = -1, real = JS_OUTCOME_REAL_UNSTATED, arm = 0, r;

    DCHECK(concolic_is(v), "§3.2.25's arm was asked over unknown input of a value this flow determined");
    DCHECK(declared & IDL_UNION_ARM_FLAT, "a union over unknown input was declared without its flat arm");
    /* The declaration's fork table is checked over every facet, not only this value's: the admitted set depends
       only on which of Object, null-or-undefined and any other type the facet holds, so these seven classes
       reach every set a later unknown can. */
    for (unsigned c = 1; c < 8; c++) {
        unsigned set = idl_union_arms_admitted(((c & 1) ? CONCOLIC_TYF_OBJECT : 0) |
                                               ((c & 2) ? CONCOLIC_TYF_NULL : 0) |
                                               ((c & 4) ? CONCOLIC_TYF_STRING : 0), declared);

        DCHECKF(__builtin_popcount(set) < 2 || ops[set] != NULL,
                "the union declared as arms 0x%x names no fork for arm set 0x%x, which a type facet reaches — "
                "add that set's fork name to the caller's table", declared, set);
    }
    DCHECK(admitted != 0, "an unknown reached a union with a type facet that admits no type — the flow that "
                          "excluded every type is infeasible and should have been pruned there");
    for (unsigned b = IDL_UNION_ARM_FLAT; b <= IDL_UNION_ARM_NULL; b <<= 1)
        if (admitted & b) arms[n++] = b;
    if (concolic_example_present(v)) {
        JSValue ex = concolic_example(ctx, v);

        ex_arm = (nullish && (JS_IsNull(ex) || JS_IsUndefined(ex))) ? IDL_UNION_ARM_NULL
               : JS_IsArray(ex) ? IDL_UNION_ARM_SEQUENCE
               : JS_IsObject(ex) ? idl_union_object_example_arm(ctx, ex, declared) : IDL_UNION_ARM_FLAT;
        JS_FreeValue(ctx, ex);
    }
    for (int i = 0; i < n; i++)
        if ((int)arms[i] == ex_arm) real = i;
    DCHECK(ex_arm < 0 || real >= 0, "an unknown's held example takes a §3.2.25 arm its own type facet excludes — "
                                    "the example and the facet are two readings of one value in one flow");
    if (n == 1) {
        *parm = arms[0];
        return 0;
    }
    /* The outstanding answer is released here: the sibling's snapshot is taken at the fork's return. */
    JS_FreeValue(ctx, *pin);
    *pin = JS_UNDEFINED;
    r = step_fork_run(ctx, hdr, v, ops[admitted], n, real, &arm);
    if (r) return r;
    *parm = arms[arm];
    /* The arm is a fact about the value's type: a sequence or a record is an Object, null is null or
       undefined, and the flat arm is neither beside a null arm, nor an Object beside a record arm (step
       11.5 takes every Object step 11.2 does not). */
    if (*parm == IDL_UNION_ARM_SEQUENCE || *parm == IDL_UNION_ARM_RECORD) concolic_type_facet_file(v, objs);
    else if (*parm == IDL_UNION_ARM_NULL) concolic_type_facet_file(v, nullish);
    else if (nullish || (declared & IDL_UNION_ARM_RECORD))
        concolic_type_facet_file(v, CONCOLIC_TYF_ALL & ~nullish &
                                    ~((declared & IDL_UNION_ARM_RECORD) ? objs : 0u));
    return 0;
}

/* Web IDL §3.2.21's element conversion for `sequence<E>`, E an enumeration (§3.2.18), over the element `e`
   (borrowed) at index `idx`: unknown external input forks over E's values and the one refusal (idl_enum_fork),
   asking `ask` (the caller's scratch buffer, `cap` bytes), and a primitive takes step 1's ToString and step 2's
   membership test; `subj` names the position for the TypeError. A member read of unknown input answers an
   unknown or a primitive, so no page code runs. Returns >0 (the caller returns it, `e` held where the resume
   finds it), 0 with *pout the element's string (owned), or -1 with the TypeError live. */
static int idl_seq_enum_element(JSContext *ctx, JSStepHdr *hdr, JSValueConst e, const char *const *values,
                                char *ask, size_t cap, uint32_t idx, const char *subj, JSValue *pout)
{
    *pout = JS_UNDEFINED;
    if (concolic_is(e)) {
        bool not_a_value = false;
        int r;

        snprintf(ask, cap, "Web IDL §3.2.18 enumeration element %u of %s", (unsigned)idx, subj);
        r = idl_enum_fork(ctx, hdr, e, ask, values, pout, &not_a_value);
        if (r) return r;
        return not_a_value ? idl_enum_refuse(ctx, subj) : 0;
    }
    DCHECK(!JS_IsObject(e), "a sequence<E> element read off unknown input answered an Object that is not unknown "
                            "input — its ToString would be the page's code, which this arm cannot run");
    *pout = JS_ToString(ctx, e);
    if (JS_IsException(*pout)) { *pout = JS_UNDEFINED; return -1; }
    if (idl_enum_check(ctx, *pout, values, subj) < 0) {
        JS_FreeValue(ctx, *pout);
        *pout = JS_UNDEFINED;
        return -1;
    }
    return 0;
}

/* Web IDL §3.2.21 step 1 and §3.2.13 step 1, "If V is not an Object, throw a TypeError", over the unknown `v`:
   the worlds its type facet admits, asked as `op` (borrowed, in storage the machine's state carries, since the
   driver reads it after the return), outcome 0 an Object. The world taken is filed on the facet. Returns >0
   (the caller returns it), or 0 with *is_object the answer. */
static int idl_object_test_unknown(JSContext *ctx, JSStepHdr *hdr, JSValueConst v, const char *op, bool *is_object)
{
    const unsigned objs = CONCOLIC_TYF_OBJECT | CONCOLIC_TYF_FUNCTION;
    unsigned ty = concolic_operand_types(v);
    int real = JS_OUTCOME_REAL_UNSTATED, arm = 0, r;

    DCHECK(concolic_is(v), "Web IDL's Object test over unknown input was asked of a value this flow determined");
    DCHECK(ty != 0, "an unknown reached Web IDL's Object test with a type facet that admits no type — the flow "
                    "that excluded every type is infeasible and should have been pruned there");
    if (!(ty & ~objs) || !(ty & objs)) {
        *is_object = (ty & objs) != 0;
        return 0;
    }
    if (concolic_example_present(v)) {
        JSValue ex = concolic_example(ctx, v);

        real = JS_IsObject(ex) ? 0 : 1;
        JS_FreeValue(ctx, ex);
    }
    r = step_fork_run(ctx, hdr, v, op, 2, real, &arm);
    if (r) return r;
    *is_object = arm == 0;
    concolic_type_facet_file(v, *is_object ? objs : CONCOLIC_TYF_ALL & ~objs);
    return 0;
}

/* Web IDL §3.2.21's element conversion for `sequence<object>` (§3.2.13) over the element `e` (borrowed) at
   index `idx`: an Object crosses as itself and anything else is a TypeError, an unknown asking which it is
   (idl_object_test_unknown) as `ask` (the caller's scratch buffer, `cap` bytes); `subj` names the position for
   the TypeError. Returns >0 (the caller returns it), 0 with *pout the element (owned), or -1 with the TypeError
   live. */
static int idl_seq_object_element(JSContext *ctx, JSStepHdr *hdr, JSValueConst e, char *ask, size_t cap,
                                  uint32_t idx, const char *subj, JSValue *pout)
{
    bool is_object = JS_IsObject(e);

    *pout = JS_UNDEFINED;
    if (concolic_is(e)) {
        int r;

        snprintf(ask, cap, "Web IDL §3.2.13 object step 1, element %u of %s", (unsigned)idx, subj);
        r = idl_object_test_unknown(ctx, hdr, e, ask, &is_object);
        if (r) return r;
    }
    if (!is_object) {
        JS_ThrowTypeError(ctx, "element %u of %s is not an object", (unsigned)idx, subj);
        return -1;
    }
    *pout = JS_DupValue(ctx, e);
    return 0;
}

/* The element type of the `sequence<E>` row `t`, E a string or numeric type, that idl_seq_unknown converts
   through idl_seq_flat_element; IDL_ANY for every other row. */
static IdlArgType idl_seq_flat_elem(IdlArgType t)
{
    switch (t) {
    case IDL_SEQUENCE_DOMSTRING:            return IDL_DOMSTRING;
    case IDL_SEQUENCE_USVSTRING:            return IDL_USVSTRING;
    case IDL_SEQUENCE_DOUBLE:               return IDL_DOUBLE;
    case IDL_SEQUENCE_UNSIGNED_LONG:        return IDL_UNSIGNED_LONG;
    case IDL_SEQUENCE_UNRESTRICTED_DOUBLE:  return IDL_UNRESTRICTED_DOUBLE;
    default:                                return IDL_ANY;
    }
}

/* Web IDL §3.2.21's element conversion for `sequence<E>`, E a string type (§3.2.10, §3.2.12) or a numeric one,
   over the element `e` (borrowed) at index `idx` read off unknown input: an unknown crosses a string type as
   itself and takes a numeric type's idl_numeric_unknown, asked as `ask` (the caller's scratch buffer, `cap`
   bytes); a primitive runs the conversion, which calls no page code. `subj` names the position. Returns >0 (the
   caller returns it, `e` held where the resume finds it), 0 with *pout the element (owned), or -1 with a throw
   live. */
static int idl_seq_flat_element(JSContext *ctx, JSStepHdr *hdr, JSValueConst e, IdlArgType elem, char *ask,
                                size_t cap, uint32_t idx, const char *subj, JSValue *pout)
{
    double x;

    *pout = JS_UNDEFINED;
    if (concolic_is(e)) {
        if (!idl_is_numeric(elem)) {
            *pout = JS_DupValue(ctx, e);
            return 0;
        }
        snprintf(ask, cap, "%s, element %u of %s", idl_numeric_op(elem), (unsigned)idx, subj);
        return idl_numeric_unknown(ctx, hdr, elem, e, ask, pout);
    }
    DCHECK(!JS_IsObject(e), "a sequence element read off unknown input answered an Object that is not unknown "
                            "input — its conversion would be the page's code, which this arm cannot run");
    if (!idl_is_numeric(elem)) {
        JSValue str = JS_ToString(ctx, e);

        if (!JS_IsException(str) && elem == IDL_USVSTRING) str = JS_ToScalarValueString(ctx, str);
        if (JS_IsException(str)) return -1;
        *pout = str;
        return 0;
    }
    if (JS_ToFloat64(ctx, &x, e) < 0) return -1;
    *pout = idl_num_of(ctx, elem, x);
    if (JS_IsException(*pout)) {
        *pout = JS_UNDEFINED;
        return -1;
    }
    return 0;
}

/* Web IDL §3.2.21 `sequence<T>` over unknown external input, `t` the sequence row: T an enumeration
   (IDL_SEQUENCE_ENUM, `values` its list), `object` (IDL_SEQUENCE_OBJECT), or a string or numeric type
   (idl_seq_flat_elem), `values` NULL for those. Step 1's Object test over the type facet
   (idl_object_test_unknown), then §3.2.21.1 Creating a sequence from an iterable over §23.1.5.2.1
   %ArrayIteratorPrototype%.next steps 9-14 (§7.3.18 LengthOfArrayLike's per-position chain, then Get(V,
   index)), so each element keeps its path, each through idl_seq_enum_element, idl_seq_object_element or
   idl_seq_flat_element. The element read is held in `w->seq.value` across its conversion's fork.
   Named residual. Not covered: an unknown standing for app state whose iterator is the page's own (a Set, a
   generator) is iterated as an Array. Next diff builds: the @@iterator member's worlds at its read. Absence
   shows as: a sequence over app state whose elements carry index paths no read of the page names.
   `w->seq_phase`: 0 not started, 1 the length, 2 read the next element, 3 convert the one read. *pin is the
   request answer, consumed. Returns >0 (the caller returns it), 0 with *pv the built Array (owned), or -1 with
   a throw live. */
static int idl_seq_unknown(JSContext *ctx, JSStepHdr *hdr, IdlDictLevel *w, JSValueConst v, IdlArgType t,
                           const char *const *values, char *ask, size_t cap, const char *subj, JSValue *pin,
                           JSValue *pv, JSValue **out_cb, int *out_argc)
{
    int r;

    DCHECK(concolic_is(v), "the unknown arm of a sequence<T> conversion was asked of a value that is not unknown "
                           "input — a concrete value walks its own iterator");
    DCHECK((t == IDL_SEQUENCE_ENUM) == (values != NULL) &&
           (t == IDL_SEQUENCE_ENUM || t == IDL_SEQUENCE_OBJECT || idl_seq_flat_elem(t) != IDL_ANY),
           "a sequence<T> over unknown input was asked for a T other than an enumeration with its value list, "
           "object, or a string or numeric type with none");
    if (w->seq_phase == 0) {
        bool is_object;

        /* Step 1, asked before anything is allocated: a sibling re-enters here and re-asks. */
        snprintf(ask, cap, "Web IDL §3.2.21 step 1 (V is an Object), %s", subj);
        JS_FreeValue(ctx, *pin);
        *pin = JS_UNDEFINED;
        r = idl_object_test_unknown(ctx, hdr, v, ask, &is_object);
        if (r) return r;
        if (!is_object) {
            JS_ThrowTypeError(ctx, "%s is not a sequence", subj);
            return -1;
        }
        w->seq_list = JS_NewArray(ctx);
        if (JS_IsException(w->seq_list)) {
            w->seq_list = JS_UNDEFINED;
            return -1;
        }
        w->seq_n = 0;
        w->seq_len = 0;
        iter_cursor_init(&w->seq);
        w->seq_phase = 1;
    }
    if (w->seq_phase == 1) {
        int64_t len = 0;

        r = step_length_run(ctx, hdr, v, *pin, &len, out_cb, out_argc);
        *pin = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return -1;
        w->seq_len = len;
        w->seq_phase = 2;
    }
    for (;;) {
        JSValue str;

        if (w->seq_phase == 2) {
            JSAtom key;
            JSValue e = JS_UNDEFINED;

            if ((int64_t)w->seq_n >= w->seq_len) break;
            key = JS_NewAtomUInt32(ctx, w->seq_n);
            CHECK(key != JS_ATOM_NULL, "OOM interning a sequence index");
            r = step_getprop_run(ctx, hdr, v, key, *pin, &e, out_cb, out_argc);
            JS_FreeAtom(ctx, key);
            *pin = JS_UNDEFINED;
            if (r > 0) return r;
            if (r < 0) return -1;
            JS_FreeValue(ctx, w->seq.value);
            w->seq.value = e;
            w->seq_phase = 3;
        }
        DCHECK(w->seq_phase == 3, "a sequence<E> conversion over unknown input resumed at a phase it never parks in");
        JS_FreeValue(ctx, *pin);
        *pin = JS_UNDEFINED;
        r = t == IDL_SEQUENCE_ENUM
                ? idl_seq_enum_element(ctx, hdr, w->seq.value, values, ask, cap, w->seq_n, subj, &str)
            : t == IDL_SEQUENCE_OBJECT
                ? idl_seq_object_element(ctx, hdr, w->seq.value, ask, cap, w->seq_n, subj, &str)
                : idl_seq_flat_element(ctx, hdr, w->seq.value, idl_seq_flat_elem(t), ask, cap, w->seq_n, subj,
                                       &str);
        if (r) return r;
        CHECK(w->seq_n < UINT32_MAX, "an IDL sequence outgrew the Array that represents it");
        idl_list_put(ctx, w->seq_list, w->seq_n++, str);
        JS_FreeValue(ctx, w->seq.value);
        w->seq.value = JS_UNDEFINED;
        w->seq_phase = 2;
    }
    *pv = w->seq_list;
    w->seq_list = JS_UNDEFINED;
    w->seq_n = 0;
    w->seq_len = 0;
    w->seq_phase = 0;
    return 0;
}

/* A `(F or sequence<E>)` union, F a string or numeric type: F, the sequence row, whether the union is nullable,
   and the name of the arm fork for each arm set a type facet reaches (idl_union_unknown_arm's table). */
typedef struct {
    IdlArgType flat, seq;
    bool       nullable;
    const char *ops[16];
} IdlUnionSeqDecl;

static const IdlUnionSeqDecl IDL_UNION_DOMSTRING_SEQ = {
    IDL_DOMSTRING, IDL_SEQUENCE_DOMSTRING, false,
    { [IDL_UNION_ARM_FLAT | IDL_UNION_ARM_SEQUENCE] =
          "§3.2.25 (DOMString or sequence<DOMString>) arm: string, sequence" } };
static const IdlUnionSeqDecl IDL_UNION_DOMSTRING_SEQ_NULLABLE = {
    IDL_DOMSTRING, IDL_SEQUENCE_DOMSTRING, true,
    { [IDL_UNION_ARM_FLAT | IDL_UNION_ARM_SEQUENCE] =
          "§3.2.25 (DOMString or sequence<DOMString>)? arm: string, sequence",
      [IDL_UNION_ARM_FLAT | IDL_UNION_ARM_NULL] =
          "§3.2.25 (DOMString or sequence<DOMString>)? arm: string, null",
      [IDL_UNION_ARM_FLAT | IDL_UNION_ARM_SEQUENCE | IDL_UNION_ARM_NULL] =
          "§3.2.25 (DOMString or sequence<DOMString>)? arm: string, sequence, null" } };
/* §3.2.23's record value type `(USVString or sequence<USVString>)`, which no position declares alone. */
static const IdlUnionSeqDecl IDL_UNION_USVSTRING_SEQ = {
    IDL_USVSTRING, IDL_SEQUENCE_USVSTRING, false,
    { [IDL_UNION_ARM_FLAT | IDL_UNION_ARM_SEQUENCE] =
          "§3.2.25 (USVString or sequence<USVString>) arm: string, sequence" } };
static const IdlUnionSeqDecl IDL_UNION_DOUBLE_SEQ = {
    IDL_DOUBLE, IDL_SEQUENCE_DOUBLE, false,
    { [IDL_UNION_ARM_FLAT | IDL_UNION_ARM_SEQUENCE] =
          "§3.2.25 (double or sequence<double>) arm: double, sequence" } };
static const IdlUnionSeqDecl IDL_UNION_ULONG_SEQ = {
    IDL_UNSIGNED_LONG, IDL_SEQUENCE_UNSIGNED_LONG, false,
    { [IDL_UNION_ARM_FLAT | IDL_UNION_ARM_SEQUENCE] =
          "§3.2.25 (unsigned long or sequence<unsigned long>) arm: unsigned long, sequence" } };
static const IdlUnionSeqDecl IDL_UNION_DOMSTRING_UDOUBLE_SEQ = {
    IDL_DOMSTRING, IDL_SEQUENCE_UNRESTRICTED_DOUBLE, false,
    { [IDL_UNION_ARM_FLAT | IDL_UNION_ARM_SEQUENCE] =
          "§3.2.25 (DOMString or sequence<unrestricted double>) arm: string, sequence" } };

/* The `(F or sequence<E>)` union a declared position's type `t` is, or NULL. */
static const IdlUnionSeqDecl *idl_union_seq_decl(IdlArgType t)
{
    switch (t) {
    case IDL_DOMSTRING_OR_SEQUENCE:                     return &IDL_UNION_DOMSTRING_SEQ;
    case IDL_DOMSTRING_OR_SEQUENCE_NULLABLE:            return &IDL_UNION_DOMSTRING_SEQ_NULLABLE;
    case IDL_DOUBLE_OR_SEQUENCE:                        return &IDL_UNION_DOUBLE_SEQ;
    case IDL_UNSIGNED_LONG_OR_SEQUENCE:                 return &IDL_UNION_ULONG_SEQ;
    case IDL_DOMSTRING_OR_SEQUENCE_UNRESTRICTED_DOUBLE: return &IDL_UNION_DOMSTRING_UDOUBLE_SEQ;
    default:                                            return NULL;
    }
}

/* §3.2.25 Union types over the `(F or sequence<E>)` union `d` for unknown external input, whose arm is a type
   test the input does not answer. Step 2's IDL null (a nullable union), step 11.2's sequence (an Object whose
   GetMethod(V, %Symbol.iterator%) is not undefined) and the flat clause (step 15's string type, or steps 13 and
   17's numeric type) are each a world where the type facet admits it, so the arms it leaves are forked
   (idl_union_unknown_arm), outcome 0 the flat arm. The flat arm places F's conversion over the unknown: the
   unknown itself for a string type, which crosses, and the Number idl_numeric_unknown derives for a numeric
   one, a second fork asked once `*phase` holds the arm, so a resume does not re-ask the first. The sequence arm
   is idl_seq_unknown over `d->seq`.
   `ask` (`cap` bytes, in the machine's state, since the driver reads a fork's name after the return) and `subj`
   (the position) serve the asks after the arm's. *pin is the request answer, consumed. *pv receives the IDL
   value (owned). Returns >0 (the caller returns it), 0, or -1 with a throw live. */
static int idl_union_seq_unknown(JSContext *ctx, JSStepHdr *hdr, IdlDictLevel *w, uint8_t *phase, JSValueConst v,
                                 const IdlUnionSeqDecl *d, char *ask, size_t cap, const char *subj, JSValue *pin,
                                 JSValue *pv, JSValue **out_cb, int *out_argc)
{
    DCHECK(concolic_is(v), "the unknown arm of a sequence union was asked of a value that is not unknown input — "
                           "a concrete value answers §3.2.25's type tests through idl_union_seq_arm");
    if (*phase == IDL_UNI_ASK) {
        unsigned arm = 0;
        int r = idl_union_unknown_arm(ctx, hdr, v,
                                      IDL_UNION_ARM_FLAT | IDL_UNION_ARM_SEQUENCE |
                                      (d->nullable ? IDL_UNION_ARM_NULL : 0u), d->ops, pin, &arm);

        if (r) return r;
        *phase = arm == IDL_UNION_ARM_SEQUENCE ? IDL_UNI_UNKNOWN_SEQUENCE
               : arm == IDL_UNION_ARM_NULL     ? IDL_UNI_NULL : IDL_UNI_STRING;
    }
    if (*phase == IDL_UNI_UNKNOWN_SEQUENCE)
        return idl_seq_unknown(ctx, hdr, w, v, d->seq, NULL, ask, cap, subj, pin, pv, out_cb, out_argc);
    DCHECK(*phase == IDL_UNI_STRING || *phase == IDL_UNI_NULL,
           "an unknown's sequence union resumed at an arm idl_union_seq_unknown does not choose");
    JS_FreeValue(ctx, *pin);
    *pin = JS_UNDEFINED;
    if (*phase == IDL_UNI_NULL) {
        *pv = JS_NULL;
        return 0;
    }
    if (!idl_is_numeric(d->flat)) {
        *pv = JS_DupValue(ctx, v);
        return 0;
    }
    snprintf(ask, cap, "%s, %s", idl_numeric_op(d->flat), subj);
    return idl_numeric_unknown(ctx, hdr, d->flat, v, ask, pv);
}

/* ---- §3.2.23's record<K, V>, AS A PUSHED FRAME ------------------------------------------------------------
 *
 * WEB IDL §3.2.23 "Records — record<K, V>"'s *convert a JavaScript value to record*, reached as a DICTIONARY
 * MEMBER. The section holds TWO sibling algorithms and the spec NAMES them, so every citation here names the
 * one it means rather than a bare step number: a plain "§3.2.23 step 2" is ambiguous between
 * *convert a JavaScript value to record* and *convert a record to a JavaScript value*.
 *
 * THE ALGORITHM IS NOT WRITTEN HERE AND MUST NOT BE. core/idl_iter.c's RecordCursor IS §3.2.23's
 * JavaScript-to-record list — step 3's `? O.[[OwnPropertyKeys]]()`, step 4.1's `? O.[[GetOwnProperty]](key)`,
 * step 4.2's present-and-enumerable test and step 4.2.2's `? Get(O, key)` — and it has two live consumers
 * already (Fetch's `record<ByteString, ByteString>` and URL's `record<USVString, USVString>`), each driving it
 * from its own step machine at an ARGUMENT position. What had no route was a record reached as a dictionary
 * MEMBER, so this frame supplies the route and nothing else. A second walk over [[OwnPropertyKeys]] would be
 * the dual system this engine forbids, and it would be the copy that drifts: the cursor performs FIVE
 * operations for `{a: "b", "\uFFFF": "d"}` and not six, because step 4.2.1 converts the key before step
 * 4.2.2's read is issued, and that ordering is observable to a Proxy.
 *
 * WHAT THIS FRAME ADDS IS THE VALUE'S CONVERSION, which the cursor deliberately does not do — it hands back a
 * raw pair and the caller converts it by the record's declared V. Here V is §3.2.25 over
 * `(USVString or sequence<USVString>)`, whose arm is the same `? GetMethod(V, %Symbol.iterator%)` every other
 * sequence union in this file resolves through idl_union_seq_arm. The frame's own `lvl` carries both halves —
 * `lvl.uni_phase` for the arm and `lvl.seq*` for the sequence — which is exactly what a per-level cursor is
 * for, and is why a record's value pushes NO further frame however the page shapes it.
 *
 * THE RESULT IS AN ARRAY OF [key, value] PAIRS AND NOT AN OBJECT WITH PROPERTIES. §3.2.23's result is an
 * Infra ORDERED MAP, and the algorithm that reads it (File System Access §3.2.1 Accepted file types) iterates
 * it in order. A JavaScript object would answer order by ECMAScript's own property-order rules — integer-like
 * keys first, in numeric order — so a record whose keys were "2" and "1" would be read back reversed. Pairs
 * keep insertion order by construction.
 * AND THE MAP SEMANTICS ARE THE MAP'S: *convert a JavaScript value to record* step 4.2.4 is "Set
 * result[typedKey] to typedValue", so two ES keys that converge under Web IDL §3.2.12 USVString's
 * scalar-value replacement are ONE entry that keeps the FIRST's position and takes the LAST's value. Web IDL
 * §3.2.23 says so in its own Note: "It's possible that typedKey is already in result, if K is USVString and
 * key contains unpaired surrogates". Appending blindly would make it two.
 * THE STANDARD IS NAMED IN FRONT OF THAT QUOTATION RATHER THAN LEFT TO THE NEAREST NUMBER ABOVE IT, because
 * the nearest one is §3.2.12 and the sentence is §3.2.23's — a resolver takes the closest preceding citation,
 * so a quotation placed after a list of numbers is judged against whichever came last.
 *
 * Returns >0 (the caller returns it — parked in the page's ownKeys trap, a getter, or an iterator), 0 having
 * advanced the frame, or -1 with a throw live. `in` is CONSUMED. */

/* §3.2.23 step 4.2.1's KEY conversion for a record whose K is USVString — "Let typedKey be key converted to an
   IDL value of type K". A key off [[OwnPropertyKeys]] is a String or a Symbol and nothing else, and §3.2.12
   USVString has no conversion for a Symbol: ECMAScript's ToString throws a TypeError for one. It runs none of
   the page's code, which is why the cursor takes it as a predicate rather than as a request. */
static int idl_rec_key_usvstring(JSContext *ctx, JSStepHdr *h, JSValueConst key, void *user)
{
    (void)h; (void)user;
    if (JS_IsSymbol(key)) {
        JS_ThrowTypeError(ctx, "a Symbol is not a valid record key");
        return -1;
    }
    return 0;
}

/* §3.2.23 step 4.2.4's "Set result[typedKey] to typedValue" over the pair array — the ORDERED MAP's set, which
   replaces an existing key's value IN PLACE and appends only a key the map does not hold. `key` and `value`
   are CONSUMED. Returns 0, or -1 with a throw live. */
static int idl_rec_map_set(JSContext *ctx, JSValue list, uint32_t *pn, JSValue key, JSValue value)
{
    uint32_t i;

    for (i = 0; i < *pn; i++) {
        JSValue pair = JS_GetPropertyUint32(ctx, list, i);
        JSValue k;
        int same;

        if (JS_IsException(pair)) { JS_FreeValue(ctx, key); JS_FreeValue(ctx, value); return -1; }
        k = JS_GetPropertyUint32(ctx, pair, 0);
        /* Each is a String §3.2.12 has already run on, or an unknown that crossed, so this is a byte comparison
           or an identity and never the page's `valueOf`. Distinct unknowns are distinct own members. */
        same = JS_IsSameValue(ctx, k, key);
        JS_FreeValue(ctx, k);
        if (same) {
            int rc = idl_list_put(ctx, pair, 1, value);
            JS_FreeValue(ctx, pair);
            JS_FreeValue(ctx, key);
            return rc < 0 ? -1 : 0;
        }
        JS_FreeValue(ctx, pair);
    }
    {
        JSValue pair = JS_NewArray(ctx);

        if (JS_IsException(pair)) { JS_FreeValue(ctx, key); JS_FreeValue(ctx, value); return -1; }
        idl_list_put(ctx, pair, 0, key);
        idl_list_put(ctx, pair, 1, value);
        idl_list_put(ctx, list, (*pn)++, pair);
    }
    return 0;
}

enum { IDL_REC_PAIR = 0, IDL_REC_VALUE };

static int idl_conv_rec_run(JSContext *ctx, JSStepHdr *hdr, IdlDictWalk *w, IdlConvFrame *frames,
                            JSValue in, JSValue **out_cb, int *out_argc)
{
    IdlConvFrame *f;
    int r;

    DCHECK(w->conv_sp > 0, "the record driver was run with no frame under it");
    f = &frames[w->conv_sp - 1];
    DCHECK(f->kind == IDL_FRAME_RECORD,
           "the record driver was handed a frame that is converting something else — a record frame holds "
           "§3.2.23's key cursor and a pair list, and neither of the other two kinds has one");
    for (;;) {
        if (f->phase == IDL_REC_PAIR) {
            r = record_cursor_run(ctx, hdr, &f->rec, f->src, in, idl_rec_key_usvstring, NULL,
                                  out_cb, out_argc);
            in = JS_UNDEFINED;
            if (r > 0) return r;   /* parked in the page's ownKeys trap, its descriptor trap or a getter */
            if (r < 0) return -1;
            if (f->rec.done) {
                /* step 5's "Return result" — the record joins the MEMBER that named it, one level down,
                   exactly as a nested dictionary's and a sequence's results do. */
                JSValue done = f->list;
                IdlDictLevel *p;

                f->list = JS_UNDEFINED;
                idl_conv_pop(ctx, w, frames);
                p = idl_level_at(w, frames, w->conv_sp);
                DCHECK(p->mphase == 1,
                       "a record finished under a level that was not converting a member — a level is pushed "
                       "from exactly one place, and this is not where it returns to");
                JS_FreeValue(ctx, p->mv);
                p->mv = done;
                p->mphase = 2;
                return 0;
            }
            /* A FRESH VALUE, SO A FRESH ARM. `uni_phase` is re-armed per PAIR and not per frame: the union is
               asked once for each value the record holds, and a phase left standing from the previous pair
               would answer this one's arm from the last one's @@iterator read. */
            f->lvl.uni_phase = IDL_UNI_ASK;
            f->phase = IDL_REC_VALUE;
        }
        DCHECK(f->phase == IDL_REC_VALUE, "a record frame resumed at a phase it never parks in");
        {
            /* §3.2.23 step 4.2.3 — "Let typedValue be value converted to an IDL value of type V" — where V is
               §3.2.25 over `(USVString or sequence<USVString>)`. Steps 4 through 10 name no arm this union
               has (no dictionary, no interface, no object, no buffer source, no callback), so the whole
               decision is step 11.2's `? GetMethod(V, %Symbol.iterator%)` against step 15's string clause: an
               Object with a callable @@iterator is the sequence and EVERYTHING else is ToString'd — an Object
               with no @@iterator included, and null, and a number. */
            IdlArgType vt = IDL_USVSTRING;
            JSValue str = JS_UNDEFINED;

            /* Unknown external input is not asked for @@iterator: its arms are forked, as at the argument and
               member boundaries. A record of unknown keys reaches here with unknown values. */
            if (concolic_is(f->rec.value)) {
                r = idl_union_seq_unknown(ctx, hdr, &f->lvl, &f->lvl.uni_phase, f->rec.value,
                                          &IDL_UNION_USVSTRING_SEQ, w->ask, sizeof w->ask, "a record<K, V> value",
                                          &in, &str, out_cb, out_argc);
                in = JS_UNDEFINED;
                if (r > 0) return r;   /* parked on the value's arm fork, length chain or element read */
                if (r < 0) return -1;
                goto pair;
            }
            r = idl_union_seq_arm(ctx, hdr, &f->lvl, &f->lvl.uni_phase, f->rec.value, &in, &vt,
                                  IDL_SEQUENCE_USVSTRING, IDL_USVSTRING, out_cb, out_argc);
            if (r > 0) return r;   /* parked INSIDE the page's @@iterator getter or its Proxy trap */
            if (r < 0) return -1;
            if (vt == IDL_SEQUENCE_USVSTRING) {
                /* §3.2.21.1 Creating a sequence from an iterable's repeat loop, on the frame's OWN cursor.
                   Its step 3.1 `IteratorStepValue` is the page's code and so is each element's ToString, so
                   both are rest points and the loop resumes at the element it stands on. */
                for (;;) {
                    if (f->lvl.seq_phase == 1) {
                        r = iter_cursor_run(ctx, hdr, &f->lvl.seq, f->rec.value, in, out_cb, out_argc);
                        in = JS_UNDEFINED;
                        if (r > 0) return r;
                        if (r < 0) return -1;
                        if (f->lvl.seq.done) break;
                        f->lvl.seq_phase = 2;
                    }
                    DCHECK(f->lvl.seq_phase == 2,
                           "a record value's sequence resumed at a phase it never parks in");
                    r = step_tostring_run(ctx, hdr, f->lvl.seq.value, in, &str, out_cb, out_argc);
                    in = JS_UNDEFINED;
                    if (r > 0) return r;
                    if (r < 0) return -1;
                    /* §3.2.12's scalar value string — the whole of what separates this element type from a
                       DOMString, and the reason IDL_SEQUENCE_USVSTRING is its own row. */
                    str = JS_ToScalarValueString(ctx, str);
                    if (JS_IsException(str)) return -1;
                    idl_list_put(ctx, f->lvl.seq_list, f->lvl.seq_n++, str);
                    f->lvl.seq_phase = 1;
                }
                str = f->lvl.seq_list;
                f->lvl.seq_list = JS_UNDEFINED;
                f->lvl.seq_phase = 0;
                f->lvl.seq_n = 0;
                iter_cursor_init(&f->lvl.seq);
            } else {
                r = step_tostring_run(ctx, hdr, f->rec.value, in, &str, out_cb, out_argc);
                in = JS_UNDEFINED;
                if (r > 0) return r;
                if (r < 0) return -1;
                str = JS_ToScalarValueString(ctx, str);
                if (JS_IsException(str)) return -1;
            }
        pair:
            {
                /* THE KEY IS CONVERTED HERE AND NOT AT `key_ok`, WHICH ONLY REFUSED A SYMBOL. §3.2.12's
                   replacement is what makes two ES keys converge, and the map set below is what step 4.2.4
                   then does with that — so the two must be one step apart and in this order. */
                JSValue key = JS_DupValue(ctx, f->rec.key);

                /* An unknown key crosses as itself, as idl_concolic_rule answers for USVString elsewhere, so the
                   body asks its own questions of it. Named residual. Not covered: two unknown keys whose values
                   differ only in a lone surrogate converge to one entry in a real browser, and stay two here.
                   Next diff: the map set below asks that equality of the two unknowns as a fork. How its absence
                   shows: a record over two unknown members never reaches a one-entry body world. */
                if (!concolic_is(key)) key = JS_ToScalarValueString(ctx, key);
                if (JS_IsException(key)) { JS_FreeValue(ctx, str); return -1; }
                if (idl_rec_map_set(ctx, f->list, &f->n, key, str) < 0) return -1;
            }
            f->phase = IDL_REC_PAIR;
        }
    }
}

/* §3.2.11 ByteString's RANGE, defined below beside the public idl_is_bytestring it is the throwing form of.
   Forward-declared rather than moved, because it is a CONVERSION detail of a type and belongs with its type's
   other half, and the walk below is the only caller that stands before it. */
static int idl_bytestring_check(JSContext *ctx, JSValueConst str);

/* ---- WEB IDL §3.2.17 Dictionary types, AS THE ONE WALK BOTH ENTRIES DRIVE ---------------------------------
 *
 * See idl_args.h for what the two entries are and why there is one machine. What is below is the whole of the
 * conversion: the argument path calls it for an IDL_DICT position, and an algorithm calls it for a dictionary
 * it is holding. There is no argument-only copy left, which is the point — the seam between two copies is where
 * the bugs in this shape come from, and there is no seam. */

/* THE NAME A DIAGNOSTIC USES. An algorithm's dictionary has an IDL identifier; an argument's is an anonymous
   member list (the declaration passes the bare array), so it answers with what the page can see instead. It is
   never a hole a `%s` would print as "(null)". */
static int idl_bodyinit_arm(JSContext *ctx, JSValueConst v, IdlArgType *out);

static const char *idl_dict_where(const IdlDictLevel *w)
{
    return w->name ? w->name : "the dictionary argument";
}

int idl_dict_walk_start(JSContext *ctx, IdlDictWalk *w, JSValueConst src,
                        const IdlDictMember *members, int n, const JSAtom *atoms, const char *name,
                        JSClassID iface, bool (*narrow)(JSValueConst v),
                        IdlConvFrame *frames, int frames_cap)
{
    DCHECK(!w->started, "a §3.2.17 dictionary conversion was started while one was already in flight on this "
                        "walk — a host converts one dictionary at a time and TAKES it before starting the "
                        "next, so this is a walk whose previous conversion was never collected");
    /* §3.2.17 (ES-to-IDL list) STEP 1 IS THE CALLER'S, and it is asserted rather than performed because the two
       entries throw it in two different places: the argument path at the position it is converting, an
       algorithm wherever its own branch decided this value is a dictionary at all. Undefined and null are LEGAL
       here — step 4.1.2 gives every member `undefined` and the loop defaults them. */
    DCHECK(JS_IsObject(src) || JS_IsUndefined(src) || JS_IsNull(src),
           "a §3.2.17 dictionary conversion was started over a value that is neither an Object, undefined nor "
           "null — that is step 1's TypeError and it belongs at the caller, which is the only place that knows "
           "what to say about where the value came from");
    /* THE FRAMES ARE THE HOST'S AND THIS IS WHERE THE TWO NUMBERS MEET. `idl_members_depth` is what the
       argument machine sizes its tail from; an algorithm has to size its own, and a dictionary that declares a
       `sequence<(DOMString or D)>` member and was given no frames would otherwise fail at the DEPTH rather
       than at the start, naming a drift instead of a host that never provided them. */
    DCHECK(frames_cap >= idl_members_depth(members, n),
           "a §3.2.17 dictionary conversion was started with fewer nested-conversion frames than its declared "
           "type tree needs — the depth is idl_members_depth over the member list, and the host block that "
           "embeds this walk is what has to be sized for it");
    DCHECK(frames != NULL || frames_cap == 0, "a nested-conversion depth was declared with no frames behind it");
    (void)frames; (void)frames_cap;   /* the frames are the RUN's, and both are read only by the asserts above */
    /* LEVEL ZERO IS STARTED BY THE SAME FUNCTION EVERY PUSHED LEVEL IS. What a host states that a pushed level
       cannot — the dictionary's identifier, and the declaration-wide §3.2.15 class and narrowing — is passed
       here; everything else is one statement, so the bottom of the stack and the rest of it cannot drift. */
    w->conv_sp = 0;
    if (idl_level_start(ctx, &w->lvl, src, members, n, atoms, name, iface, narrow) < 0)
        return -1;
    w->started = 1;
    return 0;
}

/* WHICH §3.2.15 Interface types INTERFACE A DICTIONARY MEMBER BRANDS AGAINST — the CLASS and the NARROWING
 * that says which kind of that class, answered TOGETHER because they are two halves of ONE statement of what
 * the member's declared interface is. `idl_iface_brand(node_class_id())` says "a Node" and can say no more,
 * so `idl_iface_narrow(element_is)` is what makes Intersection Observer §2.3's `required Element target`
 * refuse a Text node; a member that takes only the class takes half a type.
 * A MEMBER THAT STATES ITS OWN CLASS (IdlDictMember::iface) IS NAMING A DIFFERENT INTERFACE, so the
 * declaration's narrowing is not about it and applying one written for the declaration's class would refuse
 * that member's own correct values — HTML §7.2.6.10.1 The NavigateEvent interface's `dictionary
 * NavigateEventInit : EventInit` is the shape that makes this real: `destination`, `signal`, `formData` and
 * `sourceElement` are four members naming four interfaces. So the two travel together or neither is read.
 * AND SUCH A MEMBER STATES ITS OWN NARROWING TOO (IdlDictMember::iface_narrow), which is the half that was
 * missing and the reason "the two travel together" used to end in a NULL. Refusing the declaration's narrowing
 * is right and it is not an answer: `Element? sourceElement` needs a narrowing, and with nowhere on the member
 * to put one the type could only be declared as the class — "a Node" — which crosses a Text node and a
 * Document as an Element, or not declared at all, which is what that member did. Both statements are now the
 * member's, so taking the class from the member takes the narrowing from the member and the pair cannot be
 * half-read. NULL there is the member saying its class names its interface exactly, which is what `FormData?`
 * on that same dictionary says.
 * BOTH INTERFACE ARMS BELOW ASK THIS. The class alone was written out at each of them and they had already
 * drifted: the nullable arm read the declaration's narrowing and the un-nullable one did not, so a class that
 * covers a whole node tree branded and nothing said which kind. */
static void idl_member_iface(const IdlDictMember *dm, const IdlDictLevel *w,
                             JSClassID *want, bool (**narrow)(JSValueConst v))
{
    *want   = dm->iface ? dm->iface : w->iface;
    *narrow = dm->iface ? dm->iface_narrow : w->narrow;
}

/* §3.2.15's "If V implements I", ON A DICTIONARY MEMBER — the ONE resolution, which is what makes the two
 * spellings of `I` (a class plus its narrowing, or the member's own realm-taking predicate) two spellings and
 * not two facts. It is idl_arg_implements one boundary over, in the same shape and for the same reason: the
 * spelling the member chose is asked first and the class pair answers otherwise, so no arm below decides for
 * itself which half of the declaration to read.
 *
 * THE PREDICATE IS THE WHOLE TEST WHERE ONE IS STATED, never a class comparison narrowed by it — the three
 * shapes idl_args.h names have no one class to compare against, and a member reaching for both would be asking
 * a question whose first half is already known to be the wrong one.
 *
 * THE ADDRESS IS IN THE MESSAGE, which is what lets this be a shared helper: a DCHECK stamps the line it is
 * WRITTEN at, so the assert below would name THIS function for every branding member in the engine. What a
 * reader has to be sent to is the DECLARATION, and a declaration is named by its dictionary and its member —
 * so both are printed, exactly as idl_seal_check_dict_members prints them, and the three arms that used to
 * carry their own copy of this check carry none. */
static bool idl_member_implements(JSContext *ctx, const IdlDictMember *dm, const IdlDictLevel *w,
                                  JSValueConst v)
{
    JSClassID want;
    bool (*narrow)(JSValueConst v);

    if (dm->iface_is)
        return dm->iface_is(ctx, v);
    idl_member_iface(dm, w, &want, &narrow);
    DCHECKF(want != 0,
            "member `%s` of %s declares a Web IDL §3.2.15 interface type and names no interface for it — "
            "§3.2.15 step 1 is \"If V implements I\", and with no I there is nothing to test, so every value "
            "would cross into the algorithm. State it on the member (IdlDictMember::iface plus its narrowing, "
            "for an interface a class id names; IdlDictMember::iface_is plus iface_name, for one it does not) "
            "or once for the whole declaration with idl_iface_brand",
            dm->name, idl_dict_where(w));
    return idl_is_iface(v, want) && (narrow == NULL || narrow(v));
}

/* WHAT THE TypeError §3.2.15 THROWS IS ABOUT — idl_arg_iface_subject's answer for a dictionary member, and the
   same statement from the other side: a member that spelled `I` as a predicate named the IDL identifier with
   it, and one that spelled it as a class has no identifier to give. That absence is the positive statement
   "this member says which class, not which interface" rather than a field nobody wrote, so the phrase falls
   back to the one the message carried before any member could name itself. */
static const char *idl_member_iface_subject(const IdlDictMember *dm)
{
    return dm->iface_name ? dm->iface_name : "the declared interface";
}

/* DRIVE THE LEVEL ON TOP one re-entry's worth — WEB IDL §3.2.17 Dictionary types (ES-to-IDL list) step 4.1's
   member loop, "For each dictionary member member declared on dictionary, in lexicographical order", and THE
   ONLY COPY OF IT. Level zero and every pushed level run this same loop, which is what makes a nested
   dictionary the same section again rather than a weaker restatement of it.
   Returns >0 (the caller returns it — parked inside a member's [[Get]] or inside one member's own coercion),
   0 when the level either PUSHED another (`*pushed`) or reached its own step 5, or -1 with a throw live.
   `in` is the request answer and is CONSUMED. */
static int idl_level_run(JSContext *ctx, JSStepHdr *hdr, IdlDictWalk *walk, IdlConvFrame *frames,
                         int frames_cap, JSValue in, bool *pushed, JSValue **out_cb, int *out_argc)
{
    IdlDictLevel *w = idl_level_at(walk, frames, walk->conv_sp);
    int r;

    *pushed = false;
    while (w->mi < w->n) {
        const IdlDictMember *dm = &w->members[w->mi];
        IdlArgType mt = dm->type;

        if (w->mphase == 0) {
            /* §3.2.17 (ES-to-IDL list) step 4.1.2: "If jsDict is either undefined or null, let
               jsMemberValue be undefined" — so a non-object source READS NOTHING and every member
               reaches step 4.1.5's default or step 4.1.6's refusal through this same loop. That is why
               there is no second "default them all" pass: there was one, in the argument path, and a
               conversion with both is two answers to one section. */
            if (JS_IsObject(w->src)) {                                  /* step 4.1.3.1's `? Get` */
                r = step_getprop_run(ctx, hdr, w->src, w->atoms[w->mi], in, &w->mv,
                                     out_cb, out_argc);
                in = JS_UNDEFINED;
                if (r > 0) return r;  /* parked ON THIS MEMBER's read; the resume comes back to it */
                if (r < 0) return -1;
            }
            w->mphase = 3;
        }
        /* §3.2.17 (ES-to-IDL list) STEP 4.1.4's OWN QUESTION, ASKED — "If jsMemberValue is not undefined,
           then:", which is the branch every later step of this loop hangs off (4.1.5's default and 4.1.6's
           TypeError are its two "otherwise" arms). Over unknown external input whose type facet admits
           `undefined` it has no answer: a member read off an unknown source, and a page's own read of a member
           its object lacks (`{rootMargin: cfg.rootMargin}`, solver/absent.c's mint, holding the example
           `undefined`), are both values that may be undefined. So both arms run for every declared member,
           a defaulted one included: the absent arm places the default, which is a value the unknown is not.
           IT IS THE OUTCOME SEAM AND NOT THE BRANCH SEAM, WHICH IS THE ONE DESIGN DECISION HERE. The branch
           seam is for a predicate a page WRITES, and the page's spelling of this one is `opts.k === undefined`
           — an equality whose taken arm PINS through concolic_pin, and a pin is stored and read back as a
           STRING (solver/concolic.c's member read answers a pinned source with JS_NewString). There is no
           spelling of `undefined` in that vocabulary, so routing this there would answer the absent arm by
           making every later read of the member the four characters `undefined`, which is the fabrication
           §@H forbids arriving through the seam that was supposed to be shared. The question this loop is
           asking is which of §3.2.17's OWN completions it reaches, keyed by (operand, operation, completion),
           which is what step_fork_run is; the cost is that a page writing the test itself forks a second time
           over the same fact, which is sound and merely unshared.
           OUTCOME 0 IS PRESENT, per step_fork_run's one rule on the numbering: it is the ordinary completion,
           and it is what this loop did before the fork existed — so the ABSENT world is the one this ask ADDS.
           `real` IS STATED WHERE IT IS COMPUTABLE, which no other outcome ask in this tree does yet. A minted
           member's example is `example_member` of the SOURCE's example read through the key, so where the
           source HAS an object example the member's undefined example means the key is absent in it — §3.2.17
           step 4.1.4 treats a slot holding `undefined` as absent too, so the two shapes that answer alike here
           are the two the spec already calls one thing. Where the source has no object example the two facts
           "the example says absent" and "there is no example" are one value and must not be averaged, so the
           ask says UNSTATED, which is a positive statement: both arms still run and neither is marked forced.
           `in` IS RELEASED BEFORE THE ASK for the reason the §3.2.25 arm and the boolean arm both state — the
           request takes no `in` to hand it to and the sibling's snapshot is taken at this return, so nothing
           of the caller's may be live across it. It is already JS_UNDEFINED on every path that reaches the
           ask (a concolic source is an Object, so the read above consumed it), and the release is the
           invariant rather than the current arithmetic.
           IT IS ITS OWN PHASE BECAUSE THE ASK MUST HAPPEN ONCE PER MEMBER. `mphase` 3 is `the read is behind
           us and step 4.1.4 has not been asked`: a member whose conversion later PARKS (a ToString, a
           sequence's pull, a pushed level) re-enters this loop carrying the answer to THAT request in `in`,
           and an ask standing in front of it would free the answer the parked conversion is waiting for — the
           same hazard the §3.2.25 arm guards with `started`, one level in. */
        if (w->mphase == 3) {
            if (concolic_is(w->mv) && concolic_operand_types(w->mv) == CONCOLIC_TYF_UNDEFINED) {
                /* Step 4.1.4 answered by the value's own type facet: it is `undefined` in every world this
                   flow stands in (an earlier answer about the same value filed it), so the member is absent,
                   written as the state the absent arm below writes. */
                JS_FreeValue(ctx, w->mv);
                w->mv = JS_UNDEFINED;
            } else if (concolic_is(w->mv) && (concolic_operand_types(w->mv) & CONCOLIC_TYF_UNDEFINED) &&
                       (concolic_operand_types(w->mv) & ~CONCOLIC_TYF_UNDEFINED)) {
                int arm = 0, real = JS_OUTCOME_REAL_UNSTATED;

                if (concolic_example_present(w->mv)) {
                    JSValue mex = concolic_example(ctx, w->mv);

                    real = JS_IsUndefined(mex) ? 1 : 0;
                    JS_FreeValue(ctx, mex);
                }
                JS_FreeValue(ctx, in);
                in = JS_UNDEFINED;
                /* THE ASK NAMES THE MEMBER AND NAMES ITSELF APART FROM THE BOOLEAN ONE, because
                   JSStepHdr::fork_ask_key is a content hash of this string and this machine now makes TWO
                   asks per member: a §3.2.3 boolean's answer consumed at this call site, or this one's
                   consumed at that one, is a real arm recorded under the other operation's key and nothing
                   else would catch it. The name is the DECLARATION's — the spec step, the member's
                   identifier, its inheritance LEVEL and the dictionary — and never a cursor or a position in
                   anything the page moves. ONLY THE TOP LEVEL CAN BE STANDING HERE (every level below it is
                   parked at `mphase` 1 on the member that pushed it), so those name it uniquely. */
                snprintf(walk->ask, sizeof walk->ask,
                         "Web IDL §3.2.17 step 4.1.4 presence of member `%s` (level %u) of %s",
                         dm->name, (unsigned)dm->level, idl_dict_where(w));
                r = step_fork_run(ctx, hdr, w->mv, walk->ask, 2, real, &arm);
                if (r) return r;   /* parked ON THIS MEMBER's presence question, or forked at it */
                DCHECK(arm == 0 || arm == 1,
                       "§3.2.17 step 4.1.4's presence question came back on a third arm — a member is present "
                       "or it is not, and the two 'otherwise' steps below (4.1.5's default, 4.1.6's "
                       "TypeError) are what the second one MEANS rather than a third world it could be in");
                /* The arm is a fact about the value's type, filed where the value owns its source. */
                concolic_type_facet_file(w->mv, arm == 1 ? CONCOLIC_TYF_UNDEFINED
                                                         : CONCOLIC_TYF_ALL & ~CONCOLIC_TYF_UNDEFINED);
                if (arm == 1) {
                    /* THE ABSENT ARM IS THE STATE THIS LOOP ALREADY PRODUCES FOR A MEMBER THAT REALLY IS
                       ABSENT, and it is written as that state rather than as a second spelling of it: every
                       step below — 4.1.6's throw for a required member, the absent-member rewrite, and the
                       place that follows — already reads `undefined` as "no entry", and idl_dict_get answers
                       a property holding undefined and a property that is not there identically. A skip that
                       left the member off `w->out` would be a SECOND representation of absence, and two
                       spellings of one state is what the readers below would then have to agree about. */
                    JS_FreeValue(ctx, w->mv);
                    w->mv = JS_UNDEFINED;
                } else if (idl_type_is_string(mt) && !concolic_example_present(w->mv) &&
                           concolic_propose_present(w->mv)) {
                    /* The present arm against an example of `undefined` holds no bytes, so a string member's
                       read has its string domain propose them (concolic_propose_present). The proposal is the
                       flow's next work: the walk rests here, and a resume converts the member reading it.
                       Named residual. Not covered: a member of any other type taken present so, which converts
                       holding no example. Next diff builds: a numeric proposal from the read's bounds. Absence
                       shows as: a body's idl_number_of answering no number on a present arm. */
                    w->mphase = 1;
                    return JS_STEP_YIELD;
                }
            }
            w->mphase = 1;
            /* §3.2.17 step 4.1.6, WHICH IS WHY IT MOVED HERE FROM THE READ ABOVE. It is one of the two arms
               the question above decides between, so asking it before that question was answered made a
               required member's absent world unreachable the moment the source was unknown: `mv` was the
               minted concolic, JS_IsUndefined was false, and the TypeError a `catch` is behind never ran.
               `in` is released for the reason step 4.1.5's arm below states: a non-object source consumed
               nothing on the way here, and this is the other edge that can be reached holding it. */
            if (dm->required && JS_IsUndefined(w->mv)) {
                JS_FreeValue(ctx, in);
                JS_ThrowTypeError(ctx, "required member %s of %s is undefined",
                                  dm->name, idl_dict_where(w));
                return -1;
            }
        }
        if (w->mphase == 2) goto place;
        /* AN OVERLOAD SPLIT IS NOT A TYPE A MEMBER CAN HAVE. §3.6 resolves between two ENTRIES of an
           effective overload set at an ARGUMENT INDEX; a dictionary member has no entries and no
           index, so a member declared this way names a decision there is nothing to decide. Asserted
           here because the member loop below would otherwise fall past every arm and place the page's
           value unconverted, which is the silent shape rather than the loud one. */
        DCHECK(mt != IDL_SEQUENCE_OBJECT_OR_DICT,
               "a dictionary member was declared as a §3.6 overload split — that type resolves between "
               "two overload ENTRIES at an argument position, and a member is inside one entry already; "
               "the member's own IDL names either the sequence or the dictionary, never both");
        /* §3.2.17 (ES-to-IDL list) step 4.1.5's DEFAULT comes first, because it is the difference between a
           member that does not exist and one that exists holding what the IDL wrote. It is already an IDL
           value, so nothing converts it.
           `in` IS RELEASED ON THE FAILURE EDGE because this is the ONE arm a live request answer can reach: a
           non-object source reads nothing (step 4.1.2), so nothing consumed `in` on the way here, and every
           other arm below is unreachable in that state — an absent member is rewritten to IDL_ANY before any of
           them is asked. Every arm that CAN be reached with `in` live either consumes it or frees it here. */
        if (JS_IsUndefined(w->mv) && dm->dflt != IDL_DEFAULT_NONE) {
            w->mv = idl_default_value(ctx, dm);
            if (JS_IsException(w->mv)) {
                w->mv = JS_UNDEFINED;
                JS_FreeValue(ctx, in);
                return -1;
            }
            mt = IDL_ANY;
        }
        /* An ABSENT member is not converted: `undefined` on a dictionary means the member is not
           there, and running ToString over it would write the four characters `undefined` where the
           spec puts nothing. IDL_BOOLEAN is the exception because ToBoolean(undefined) is false, which
           IS the `= false` default a member declared that way carries — and IDL_BOOLEAN_NO_DEFAULT is
           the member that declares no default, which is exactly why it is NOT exempt here: it stays
           undefined so the body can tell absence from false (see idl_args.h). */
        if (JS_IsUndefined(w->mv) && mt != IDL_BOOLEAN)
            mt = IDL_ANY;
        /* §3.2.25 over `(E or I)`: the interface clause reads nothing and calls nothing, so the arm is decided
           here and every rule below sees the arm's own type — IDL_ANY places the platform object as itself,
           and IDL_ENUM is the string-type step, which forks over an unknown. */
        if (mt == IDL_ENUM_UNLESS_IFACE)
            mt = idl_member_implements(ctx, dm, w, w->mv) ? IDL_ANY : IDL_ENUM;
        /* The boundary rule the arguments follow, read from idl_concolic_rule: unknown input crosses as itself
           unless the type's conversion is a fork over it (§3.2.3 boolean, §3.2.18, the string-or-sequence
           union), whose arm below asks it, so `if (cfg.on)` and a member taking `cfg.on` are one gate. A record
           is not crossed either: its body reads the converted pair list, and §3.2.23's own reads over an
           unknown ask its key set themselves (step_ownkeys_run's fork), exactly as at an argument position. A
           crossed DOMString member carries its bytes to the body, and a crossed dictionary member is read with
           ordinary gets. A member reaching here is present: step 4.1.4's question was asked above. */
        if (mt != IDL_ANY && concolic_is(w->mv) && idl_concolic_rule(mt) != IDL_CONCOLIC_FORKS &&
            idl_concolic_rule(mt) != IDL_CONCOLIC_DERIVES && !idl_type_pushes_record(mt))
            mt = IDL_ANY;
        /* The argument boundary's numeric arm over unknown input, asked before §3.2.20's rewrite below because
           the conversion asks the null world itself. `w->mv` is the level's own slot, so the borrowed operand
           outlives the ask; the ask names the member, as the enumeration arm's does. */
        if (concolic_is(w->mv) && idl_concolic_rule(mt) == IDL_CONCOLIC_DERIVES) {
            JSValue num = JS_UNDEFINED;

            JS_FreeValue(ctx, in);
            in = JS_UNDEFINED;
            snprintf(walk->ask, sizeof walk->ask, "%s, member `%s` (level %u) of %s",
                     idl_numeric_op(idl_numeric_nullable_inner(mt) != IDL_ANY ? idl_numeric_nullable_inner(mt) : mt),
                     dm->name, (unsigned)dm->level, idl_dict_where(w));
            r = idl_numeric_unknown(ctx, hdr, mt, w->mv, walk->ask, &num);
            if (r > 0) return r;
            if (r < 0) return -1;
            JS_FreeValue(ctx, w->mv);
            w->mv = num;
            mt = IDL_ANY;
        }
        /* §3.2.15 over unknown input on a member (idl_interface_unknown), asked as the numeric arm's is. */
        if (concolic_is(w->mv) && (mt == IDL_INTERFACE || mt == IDL_INTERFACE_NULLABLE)) {
            JSValue placed = JS_UNDEFINED;
            char subj[128];

            JS_FreeValue(ctx, in);
            in = JS_UNDEFINED;
            snprintf(walk->ask, sizeof walk->ask,
                     "Web IDL §3.2.15 Interface types over member `%s` (level %u) of %s", dm->name,
                     (unsigned)dm->level, idl_dict_where(w));
            snprintf(subj, sizeof subj, "member `%s` of %s", dm->name, idl_dict_where(w));
            r = idl_interface_unknown(ctx, hdr, mt == IDL_INTERFACE_NULLABLE, w->mv, walk->ask, subj, &placed);
            if (r > 0) return r;
            if (r < 0) return -1;
            JS_FreeValue(ctx, w->mv);
            w->mv = placed;
            mt = IDL_ANY;
        }
        /* Past the two arms above, the forks this loop performs are §3.2.3's, §3.2.18's (alone and as a
           sequence's elements), §3.2.21's Object tests over a sequence<object> and the string-or-sequence
           union's, asserted where the uncrossing happens. Every other type that answers FORKS resolves at an argument position:
           the other §3.2.25 unions and the §3.6 overload splits, whose entries are chosen at an argument index
           a member does not have. A member declared one would fall past every arm below and be placed
           unconverted. The assert asks idl_concolic_rule, so a row added there is covered the day it lands. */
        DCHECK(!concolic_is(w->mv) || idl_concolic_rule(mt) != IDL_CONCOLIC_FORKS ||
               mt == IDL_BOOLEAN || mt == IDL_BOOLEAN_NO_DEFAULT || mt == IDL_ENUM || idl_union_seq_decl(mt) ||
               mt == IDL_SEQUENCE_ENUM || mt == IDL_SEQUENCE_OBJECT,
               "a dictionary member declared a type whose conversion FORKS over unknown external input, and "
               "this member loop has an arm for five of those — Web IDL §3.2.3 boolean, §3.2.18's "
               "enumeration, §3.2.21's sequence of one or of §3.2.13 object, and §3.2.25's `(F or "
               "sequence<E>)` unions. Every other type that answers FORKS is "
               "resolved at an ARGUMENT position by the conversion above, not here, so a member declared one "
               "reaches no arm and is placed unconverted. Give the type its arm in this loop, beside those");
        /* §3.2.20 Nullable types — T? OVER A NUMERIC INNER TYPE, rewritten BEFORE the arms rather than tested
           inside the numeric one, which is how the ARGUMENT boundary spells `DOMString?` and `USVString?` one
           block over. Two rewrites, and each is a step of §3.2.20 rather than a convenience:
             - A NULL BECOMES THE IDL NULL AND NOTHING IS COERCED — step 2, "if V is null or undefined, then
               return the IDL nullable type T? value null". IDL_ANY is how this loop spells "crosses as itself",
               and the value being crossed IS null, so the member is placed holding it. ToNumber(null) is 0 and
               that is a real number of every one of these types, which is the whole reason the row exists:
               Cookie Store API §7.2 step 13 branches on `expires` being non-null and its §7.3 step 4 passes a
               `maxAge` of 0 as a NON-null value, so folding null into 0 answers one world with the other's value.
             - ANYTHING ELSE TAKES THE INNER TYPE'S OWN CONVERSION — step 3 — so the numeric arm below runs
               §3.2 exactly as it does for the un-nullable row, and `{expires: NaN}` is still §3.2.7's TypeError.
           STEP 2's `undefined` IS NOT ASKED HERE AND THAT IS NOT A NARROWING: on a dictionary member an absent
           member is rewritten to IDL_ANY above — by the default arm for a member that declares one, and by the
           absent arm for one that does not — so the only null this can see is the PAGE'S OWN, which is the same
           sentence IDL_INTERFACE_NULLABLE's arm states for itself.
           A concolic never reaches either rewrite: the numeric arm above converted it, asking the null world
           itself, and rewrote the member to IDL_ANY. */
        if (idl_numeric_nullable_inner(mt) != IDL_ANY)
            mt = JS_IsNull(w->mv) ? IDL_ANY : idl_numeric_nullable_inner(mt);
        /* §3.2.25 over a `(F or sequence<E>)` union for unknown external input: its arms forked over the type
           facet as at an argument position (idl_union_seq_unknown). */
        if (concolic_is(w->mv) && idl_union_seq_decl(mt)) {
            JSValue v = JS_UNDEFINED;
            char subj[160];

            snprintf(subj, sizeof subj, "member `%s` (level %u) of %s", dm->name, (unsigned)dm->level,
                     idl_dict_where(w));
            r = idl_union_seq_unknown(ctx, hdr, w, &w->uni_phase, w->mv, idl_union_seq_decl(mt), walk->ask,
                                      sizeof walk->ask, subj, &in, &v, out_cb, out_argc);
            in = JS_UNDEFINED;
            if (r > 0) return r;   /* parked on this member's arm fork, length chain, element read or numeric ask */
            if (r < 0) return -1;
            JS_FreeValue(ctx, w->mv);
            w->mv = v;
            mt = IDL_ANY;
        }
        /* §3.2.25 over `(DOMString or sequence<DOMString>)` ON A DICTIONARY MEMBER — the same union the
           argument path resolves, resolved here so the arm's @@iterator read parks on the MEMBER it is
           on. It rewrites `mt` and the arms below convert what it chose; step 2's null is placed
           directly, because the IDL null runs none of the page's code and is not a string arm. */
        if (mt == IDL_DOMSTRING_OR_SEQUENCE || mt == IDL_DOMSTRING_OR_SEQUENCE_NULLABLE) {
            if (mt == IDL_DOMSTRING_OR_SEQUENCE_NULLABLE &&
                (JS_IsNull(w->mv) || JS_IsUndefined(w->mv))) {
                JS_FreeValue(ctx, w->mv);
                w->mv = JS_NULL;
                mt = IDL_ANY;
            } else {
                r = idl_union_seq_arm(ctx, hdr, w, &w->uni_phase, w->mv, &in, &mt,
                                      IDL_SEQUENCE_DOMSTRING, IDL_DOMSTRING, out_cb, out_argc);
                if (r > 0) return r;   /* parked ON THIS MEMBER's arm; the resume finds it chosen */
                if (r < 0) return -1;
            }
        }
        /* §3.2.25 over `(double or sequence<double>)` ON A DICTIONARY MEMBER — Intersection Observer
           §2.4's `threshold`. The same step 11.2 read, resolved here so the @@iterator access parks on
           the MEMBER it is on rather than after every later member of the same dictionary was read. */
        if (mt == IDL_DOUBLE_OR_SEQUENCE) {
            r = idl_union_seq_arm(ctx, hdr, w, &w->uni_phase, w->mv, &in, &mt,
                                  IDL_SEQUENCE_DOUBLE, IDL_DOUBLE, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return -1;
        }
        /* §3.2.25 over `(T or DOMString)` where T is an INTERFACE, ON A DICTIONARY MEMBER — CSSOM §6.1.2 The
           CSSStyleSheet Interface's `(MediaList or DOMString) media` is the first, and the argument path
           resolves the identical union one boundary over.
           IT IS NOT A REST POINT AND THEREFORE NOT A `r > 0` ARM. §3.2.25's interface clause is "If V is a
           platform object, then: If types includes an interface type that V implements, then return the IDL
           value that is a reference to the object V", which reads no property and calls nothing; the sequence
           unions above park because THEIR arm is step 11.2's `? GetMethod(V, %Symbol.iterator%)`, and this one
           has no such step. So the arm is decided here and the arms below convert what it chose.
           THE ARM IS §3.2.15's OWN TEST, through the ONE resolution — the same sentence the argument path
           states at IDL_STRING_UNLESS_IFACE: a bare class comparison would take the object arm for every value
           of a class the member NARROWED past, and the narrowing would be a statement two boundaries of one
           file disagreed about.
           EVERYTHING THE UNION DOES NOT NAME IS WHAT MAKES THE REST OF §3.2.25 SKIPPABLE. It names no nullable
           type, no dictionary, no sequence, no record and no callback, so every value that is not a platform
           object implementing T falls past every Object clause to the string arm — `{media: null}` is the four
           characters "null" and not the IDL null, which is what a browser answers and what reading the union
           as "an object is the interface" would get wrong in the other direction.
           IDL_ANY IS THE OBJECT ARM because that is what "a reference to the object V" is here: no conversion
           at all, the value placed as itself. Unknown external input never reaches this line — idl_concolic_rule
           answers CROSSES for this type, so the pass-through above already rewrote the member to IDL_ANY. */
        if (mt == IDL_STRING_UNLESS_IFACE)
            mt = idl_member_implements(ctx, dm, w, w->mv) ? IDL_ANY : IDL_DOMSTRING;
        /* `BodyInit?` ON A DICTIONARY MEMBER — RequestInit's `body` — through the union rule the argument
           path asks, so `{body: {toString() {...}}}` takes the USVString arm here and not at extract a body.
           The page's null is the IDL null; an absent member was rewritten to IDL_ANY above. */
        if (mt == IDL_BODYINIT_NULLABLE) {
            if (JS_IsNull(w->mv)) {
                mt = IDL_ANY;
            } else if (idl_bodyinit_arm(ctx, w->mv, &mt) < 0) {
                JS_FreeValue(ctx, in);
                return -1;
            }
        }
        if (idl_type_pushes_level(mt)) {
            /* §3.2.17 step 4.1.4.1 CONVERTS A MEMBER BY ITS OWN DECLARED TYPE — "Let idlMemberValue be the
               result of converting jsMemberValue to an IDL value whose type is the type member is declared to
               be of" — and three declared types name a conversion that IS this section again over a different
               member list. Each PUSHES a level and returns to the driver, which runs the new top; that level's
               own step 5 comes back here at `mphase` 2 with the converted value already in `mv`, so neither the
               read nor the conversion re-runs.
               THE PREDICATE IS THE ONE idl_members_depth COUNTED WITH, which is the whole of why the frame this
               pushes is guaranteed to be there: a type pushed against a budget that did not count it is
               idl_conv_push's CHECK, and the two lists that would have to agree do not exist.
               `in` CANNOT BE LIVE HERE and is released rather than reasoned about: the only arm a live request
               answer reaches is the one below step 4.1.2's no-object read, and that member's value is undefined,
               which the absent-member rewrite above has already turned into IDL_ANY. */
            IdlConvFrame *f;

            DCHECK(dm->dict != NULL,
                   "a member whose declared type pushes a §3.2.17 level named no dictionary for it — the "
                   "declaration is what the pushed level reads its members from");
            if (mt == IDL_DICT_NULLABLE && JS_IsNull(w->mv)) {
                /* §3.2.20 Nullable types — T? step 3: "Otherwise, if V is null or undefined, then return the
                   IDL nullable type T? value null". The IDL null runs none of the page's code and is placed as
                   itself — never a dictionary carrying every default, which is what §3.2.17's own step 1
                   ("If jsDict is not an Object and jsDict is neither undefined nor null, then throw a
                   TypeError") makes of a null the UN-nullable type is handed. Those are two different values
                   and a page distinguishes them. (undefined never reaches here: for a dictionary member it IS
                   absent, so step 4.1.5's default or step 4.1.6's TypeError answered it above.) */
                JS_FreeValue(ctx, in);
                in = JS_UNDEFINED;
            } else if (mt == IDL_SEQUENCE_STRING_OR_DICT || mt == IDL_SEQUENCE_DICT) {
                /* §3.2.21 Sequences — sequence<T> WHOSE ELEMENT TYPE NAMES A DICTIONARY, in the two shapes the
                   platform writes: §3.2.25's `(DOMString or D)` and a bare `D`. ONE push, because the SEQUENCE
                   half is identical — the same iterator, the same list, the same park at whatever element the
                   cursor stands on — and the ELEMENT half is what differs, which is why the frame carries the
                   element's declared type rather than a second frame kind.
                   A value that is not an Object is a TypeError before anything is read, exactly as it is for
                   every other sequence: the check is on the TYPE and not on iterability, so a string — which
                   IS iterable — is refused here too. */
                if (!JS_IsObject(w->mv)) {
                    JS_FreeValue(ctx, in);
                    JS_ThrowTypeError(ctx, "member `%s` of %s is not a sequence", dm->name,
                                      idl_dict_where(w));
                    return -1;
                }
                JS_FreeValue(ctx, in);
                f = idl_conv_push(ctx, walk, frames, frames_cap, IDL_FRAME_SEQUENCE);
                iter_cursor_init(&f->cur);
                f->elem = mt;
                f->d = dm->dict;
                f->src = JS_DupValue(ctx, w->mv);
                f->list = JS_NewArray(ctx);
                if (JS_IsException(f->list)) { f->list = JS_UNDEFINED; return -1; }
                *pushed = true;
                return 0;
            } else {
                /* §3.2.17 STEP 1, AT A MEMBER: "If jsDict is not an Object and jsDict is neither undefined nor
                   null, then throw a TypeError". undefined never reaches here, and a `D?` member's null was
                   answered above — so what is left is an Object, which reads its members; a null under the
                   UN-nullable type, which reads NOTHING and reaches every default and every `required` refusal
                   through step 4.1.2 in the same loop; and everything else, which is that step's TypeError. */
                if (!JS_IsObject(w->mv) && !JS_IsNull(w->mv)) {
                    JS_FreeValue(ctx, in);
                    JS_ThrowTypeError(ctx, "member `%s` of %s is neither an object nor null", dm->name,
                                      idl_dict_where(w));
                    return -1;
                }
                JS_FreeValue(ctx, in);
                f = idl_conv_push(ctx, walk, frames, frames_cap, IDL_FRAME_DICT);
                if (idl_level_start_decl(ctx, &f->lvl, w->mv, dm->dict) < 0) return -1;
                *pushed = true;
                return 0;
            }
        }
        else if (idl_type_pushes_record(mt)) {
            /* §3.2.23's *convert a JavaScript value to record* STEP 1 — "If O is not an Object, throw a
               TypeError". It is the WHOLE of that algorithm's refusal: unlike §3.2.17 step 1 a record admits
               neither null nor undefined, so `{accept: null}` throws where `{accept: {}}` is the empty map.
               (undefined never reaches here — for a dictionary member it IS absent, and step 4.1.5's default
               or step 4.1.6's TypeError answered it above.)
               STEP 2's "Let result be a new empty instance of record<K, V>" is the pair list, built before the
               cursor is planted so that a failure tears the frame down through the same `visit` that would
               have named it. */
            IdlConvFrame *f;

            if (!JS_IsObject(w->mv)) {
                JS_FreeValue(ctx, in);
                JS_ThrowTypeError(ctx, "member `%s` of %s is not a record", dm->name, idl_dict_where(w));
                return -1;
            }
            JS_FreeValue(ctx, in);
            f = idl_conv_push(ctx, walk, frames, frames_cap, IDL_FRAME_RECORD);
            f->src = JS_DupValue(ctx, w->mv);
            f->list = JS_NewArray(ctx);
            if (JS_IsException(f->list)) { f->list = JS_UNDEFINED; return -1; }
            record_cursor_init(&f->rec);
            f->phase = IDL_REC_PAIR;
            *pushed = true;
            return 0;
        }
        /* §3.2.21 `sequence<E>` or `sequence<object>` over a member holding unknown external input, as at an
           argument position. */
        else if ((mt == IDL_SEQUENCE_ENUM || mt == IDL_SEQUENCE_OBJECT) && concolic_is(w->mv)) {
            char subj[128];
            JSValue list = JS_UNDEFINED;

            snprintf(subj, sizeof subj, "member `%s` of %s", dm->name, idl_dict_where(w));
            r = idl_seq_unknown(ctx, hdr, w, w->mv, mt, mt == IDL_SEQUENCE_ENUM ? dm->values : NULL, walk->ask,
                                sizeof walk->ask, subj, &in, &list, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return -1;
            JS_FreeValue(ctx, w->mv);
            w->mv = list;
        }
        else if (mt == IDL_SEQUENCE_DOMSTRING || mt == IDL_SEQUENCE_INTERFACE ||
                 mt == IDL_SEQUENCE_OBJECT || mt == IDL_SEQUENCE_DOUBLE ||
                 mt == IDL_SEQUENCE_ENUM) {
            /* §3.2.21 over a dictionary member. A value that is not an Object is a TypeError before
               anything is read, exactly as it is in argument position — the check is on the TYPE and
               not on iterability, so `{attributeFilter: "id"}` throws even though a string iterates.
               The cursor is the machine's own (`seq`), which the argument-position conversion also
               uses: the two cannot be in flight at once because arguments are converted strictly left
               to right and one argument is being converted here. */
            DCHECK(w->seq_phase == 0 || JS_IsObject(w->seq_list),
                   "a dictionary member's sequence resumed with no list under it");
            if (!JS_IsObject(w->mv)) {
                JS_FreeValue(ctx, in);
                JS_ThrowTypeError(ctx, "member `%s` of %s is not a sequence", dm->name,
                                  idl_dict_where(w));
                return -1;
            }
            if (w->seq_phase == 0) {
                w->seq_list = JS_NewArray(ctx);
                if (JS_IsException(w->seq_list)) { JS_FreeValue(ctx, in); return -1; }
                iter_cursor_init(&w->seq);
                w->seq_phase = 1;
            }
            for (;;) {
                JSValue str = JS_UNDEFINED;

                if (w->seq_phase == 1) {
                    r = iter_cursor_run(ctx, hdr, &w->seq, w->mv, in, out_cb, out_argc);
                    in = JS_UNDEFINED;
                    if (r > 0) return r;   /* parked ON THIS ELEMENT; the resume comes back to it */
                    if (r < 0) return -1;
                    if (w->seq.done) break;
                    /* §3.2.13's `object` over a dictionary member — HTML §9.4.4's `transfer`. An
                       Object crosses as itself and anything else is a TypeError, which runs none of
                       the page's code, so it is decided here rather than being a rest point. */
                    if (mt == IDL_SEQUENCE_OBJECT) {
                        if (!JS_IsObject(w->seq.value)) {
                            JS_ThrowTypeError(ctx, "an element of member `%s` of %s is "
                                              "not an object", dm->name, idl_dict_where(w));
                            return -1;
                        }
                        idl_list_put(ctx, w->seq_list, w->seq_n++,
                                             JS_DupValue(ctx, w->seq.value));
                        continue;
                    }
                    /* §3.2.15's ELEMENT CONVERSION: a platform object implementing the interface
                       crosses as itself and anything else is a TypeError. It runs none of the page's
                       code, so it is decided here rather than being a rest point of its own. */
                    if (mt == IDL_SEQUENCE_INTERFACE) {
                        /* THROUGH idl_member_implements, WHICH IS THE ONE RESOLUTION OF §3.2.15's `I`, and
                           this arm used to be a SECOND one: it read `w->iface`/`w->narrow` — the
                           DECLARATION's class — by hand, so a member stating `I` as its own class or as its
                           own PREDICATE (IdlDictMember::iface_is) had that statement silently ignored here
                           while the scalar interface arm one type over honoured it. That is one question
                           with two answers, and the answers differ: a predicate is the ONLY spelling
                           available to an interface no class id names, which idl_args.h's own field comment
                           enumerates three shapes of, and every Event subclass in this engine is a FOURTH —
                           nothing WEARS their class (each exists for its per-realm prototype slot and every
                           event is minted through JS_NewObjectProto), so `sequence<PointerEvent>` cannot be
                           branded by a class at all and this arm could not express it.
                           THE REFUSAL FOR A DECLARATION THAT NAMES NEITHER IS NOT LOST, it MOVES: the
                           DCHECKF inside idl_member_implements states it, and states it for both spellings
                           at once rather than for the class alone. */
                        if (!idl_member_implements(ctx, dm, w, w->seq.value)) {
                            JS_ThrowTypeError(ctx, "an element of member `%s` of %s does "
                                              "not implement %s", dm->name,
                                              idl_dict_where(w), idl_member_iface_subject(dm));
                            return -1;
                        }
                        idl_list_put(ctx, w->seq_list, w->seq_n++,
                                             JS_DupValue(ctx, w->seq.value));
                        continue;
                    }
                    w->seq_phase = 2;
                }
                DCHECK(w->seq_phase == 2, "a dictionary member's sequence resumed at a phase it never "
                                          "parks in");
                /* §3.2.7 `double`'s element conversion — ToNumber is the page's `valueOf`, so it is a
                   request and its own rest point, and the RESTRICTED type refuses a non-finite result
                   here rather than leaving it for the algorithm that reads the list. */
                if (mt == IDL_SEQUENCE_DOUBLE) {
                    double d = 0.0;

                    r = step_todouble_run(ctx, hdr, w->seq.value, in, &d, out_cb, out_argc);
                    in = JS_UNDEFINED;
                    if (r > 0) return r;
                    if (r < 0) return -1;
                    if (!isfinite(d)) {
                        JS_ThrowTypeError(ctx, "an element of member `%s` of %s is not "
                                          "a finite double", dm->name, idl_dict_where(w));
                        return -1;
                    }
                    idl_list_put(ctx, w->seq_list, w->seq_n++, JS_NewFloat64(ctx, d));
                    w->seq_phase = 1;
                    continue;
                }
                /* §3.2.18's element conversion over an element that is unknown external input: the fork. */
                if (mt == IDL_SEQUENCE_ENUM && concolic_is(w->seq.value)) {
                    char subj[128];

                    JS_FreeValue(ctx, in);
                    in = JS_UNDEFINED;
                    snprintf(subj, sizeof subj, "member `%s` of %s", dm->name, idl_dict_where(w));
                    r = idl_seq_enum_element(ctx, hdr, w->seq.value, dm->values, walk->ask, sizeof walk->ask,
                                             w->seq_n, subj, &str);
                    if (r > 0) return r;
                    if (r < 0) return -1;
                    idl_list_put(ctx, w->seq_list, w->seq_n++, str);
                    w->seq_phase = 1;
                    continue;
                }
                r = step_tostring_run(ctx, hdr, w->seq.value, in, &str, out_cb, out_argc);
                in = JS_UNDEFINED;
                if (r > 0) return r;
                if (r < 0) return -1;
                /* §3.2.18 Enumeration types' step 2 — "If S is not one of E's enumeration values, then throw a
                   TypeError" — over the string step 1's ToString just produced, and it is the SAME
                   idl_enum_check the argument-position element arm calls: what differs between the two is
                   only WHERE this position's `E` was declared (a member's own `values` here, idl_arg_enum's
                   per-position list there), never the test. It runs none of the page's code, so it is decided
                   here rather than being a rest point; and it is decided BEFORE the cursor's next pull, which
                   is §3.2.21.1 Creating a sequence from an iterable's own order — the element conversion is
                   step 3.3 of the repeat loop, after step 3.1's IteratorStepValue and before the next
                   iteration's — and is observable to a page whose iterator has side effects.
                   IT IS ASKED POSITIVELY, for the reason the argument path's twin states: this ToString is the
                   fall-through every sequence element type that is not OBJECT, INTERFACE or DOUBLE lands on,
                   so a negative test would silently hand each row added later a check its element type never
                   asked for. */
                if (mt == IDL_SEQUENCE_ENUM &&
                    idl_enum_check(ctx, str, dm->values, dm->name) < 0) {
                    /* The string is this block's and has not been handed to the list — the -1 edge discharges
                       what the WALK owns (its `visit` names `seq_list`) and knows nothing about a local. */
                    JS_FreeValue(ctx, str);
                    return -1;
                }
                idl_list_put(ctx, w->seq_list, w->seq_n++, str);
                w->seq_phase = 1;
            }
            JS_FreeValue(ctx, w->mv);
            w->mv = w->seq_list;
            w->seq_list = JS_UNDEFINED;
            w->seq_n = 0;
            w->seq_phase = 0;
        }
        else if (mt == IDL_BOOLEAN || mt == IDL_BOOLEAN_NO_DEFAULT) {
            int res = 0;

            /* §3.2.17 (ES-to-IDL list) step 4.1.4.1 CONVERTS A MEMBER BY ITS DECLARED TYPE, and for a
               `boolean` that type's whole algorithm is Web IDL §3.2.3 boolean — "Let x be the result of
               computing ToBoolean(V)" — which is ECMAScript §7.1.2 ToBoolean ( arg ). It runs none of the
               page's code, so for a value the page determined this is the coercion it always was, taken
               inside the call below with no request and no fork.
               OVER UNKNOWN EXTERNAL INPUT IT IS A FORK, AND THIS IS THE DICTIONARY HALF OF THE ANSWER THE
               ARGUMENT BOUNDARY ALREADY GIVES. §7.1.2's last step is "Return true" and a concolic wears an
               ordinary Object (solver/concolic.c installs one so a method on an unknown yields another
               unknown), so the coercion did not answer the question coarsely — it DECIDED it, pinning every
               unknown flag to `true` and deleting the world in which it is false. That deletion did not stop
               at this line: the walk's crossing sent the unknown past this arm to the BODY, where
               idl_dict_bool's plain `JS_ToBool` answered `true` for it, which is why that reader had to
               refuse. Both worlds are feasible and the algorithms behind this boundary observe different ones
               — `getRootNode({composed})` answers the shadow-including root or the root, `observe({subtree})`
               watches a subtree or a node, `attachShadow({clonable})` copies a shadow root or does not — so
               neither may be picked.
               IT IS THE BRANCH SEAM AND NOT THE OUTCOME SEAM, exactly as the argument-position conversion's
               §3.2.3 arm is. quickjs-step.h states the rule at both: a ToBoolean is the SAME PREDICATE
               `if (p)` asks about, keyed by the value's own branch identity, so `if (cfg.deep)` and
               `node.cloneNode(cfg.deep)` and `{deep: cfg.deep}` are ONE gate with one pin and one domain.
               Asked at the outcome seam this would file a second, independent entry over one predicate — a
               flow that had already pinned `cfg.deep` would fork again and stand on two arms contradicting
               each other — and it would record none of what a branch records, so an @H parameter the page had
               gated would print with no domain at all.
               NOTHING IS NUMBERED, and that is a consequence of the seam rather than an omission: a truth
               value has exactly two completions and the arm a real session takes is computed by the branch
               seam out of the value's own example, so this site declares neither an ordering nor a `real`.
               THE ASK NAMES THE MEMBER, BECAUSE ONE MACHINE MAKES MANY OF THEM. JSStepHdr::fork_ask_key is a
               content hash of this string and it is what stops one ask's answer being consumed at another's
               call site — MutationObserverInit declares SIX booleans, so a single constant here would give
               all six one key and a resume from the fourth would be read as the answer to the first. The name
               is the DECLARATION's and not a cursor: the member's identifier, its inheritance LEVEL (which
               is what tells an inherited `bubbles` from a re-declared one, and is fixed at the declaration
               rather than being a position in anything the page moves), and the dictionary it is declared on.
               ONLY THE TOP LEVEL CAN BE STANDING HERE, so those three name the ask uniquely across the whole
               walk: every level BELOW the top is parked at `mphase` 1 on the member that PUSHED it, and a
               member whose type pushes a level is a dictionary or a sequence and never a boolean.
               `in` IS RELEASED BEFORE THE ASK for the reason the argument path's §3.2.25 arm states: the
               request takes no `in` to hand it to, and the sibling's snapshot is taken at this return, so
               nothing of the caller's may be live across it. `w->mv` is not the caller's — it is the level's
               own slot, which idl_level_visit names, which is where step_tobool_run requires a borrowed
               operand to live. */
            DCHECK(idl_concolic_rule(mt) == IDL_CONCOLIC_FORKS,
                   "§3.2.17's boolean member asks §7.1.2 ToBoolean at the branch seam for unknown input while "
                   "idl_args.h no longer declares this boolean type as one that forks — the crossing above "
                   "would then rewrite the member to IDL_ANY, this arm would never be reached for an unknown, "
                   "and every reader of the placed member would answer `true` again with nothing to say so");
            JS_FreeValue(ctx, in);
            in = JS_UNDEFINED;
            snprintf(walk->ask, sizeof walk->ask,
                     "Web IDL §3.2.3 boolean member `%s` (level %u) of %s",
                     dm->name, (unsigned)dm->level, idl_dict_where(w));
            r = step_tobool_run(ctx, hdr, w->mv, walk->ask, &res);
            if (r) return r;   /* parked ON THIS MEMBER's own coercion, or forked at it */
            DCHECK(res == 0 || res == 1,
                   "§3.2.3's conversion came back with something that is neither of the two truth values a "
                   "boolean has — the two worlds a flag names are all there are, and a third is a world "
                   "nothing can be in");
            JS_FreeValue(ctx, w->mv);
            w->mv = JS_NewBool(ctx, res);
        }
        else if (mt == IDL_CALLBACK) {
            if (!JS_IsFunction(ctx, w->mv)) {
                JS_ThrowTypeError(ctx, "member `%s` of %s is not callable", dm->name,
                                  idl_dict_where(w));
                return -1;
            }
        }
        else if (mt == IDL_INTERFACE) {
            /* §3.2.15 on a dictionary member, which is where StaticRangeInit's four live: the brand
               test is the TYPE's, so the member does not cross as itself and the body performs no
               check of its own.
               WHICH CLASS IS THE MEMBER'S OWN WHEN IT STATES ONE. A declaration states one class
               (idl_iface_brand) and that is all a dictionary needs while every interface-typed member
               of it is the same interface; NavigateEventInit's four are four DIFFERENT interfaces, so
               the member carries its own and the declaration's is not consulted. Neither stated is the
               assert below and not a read past a missing class.
               AND THE DECLARATION'S NARROWING COMES WITH THE CLASS, which this arm did not read and the
               nullable arm below did — see idl_member_iface. A class says "a Node"; Intersection Observer
               §2.3's `required Element target` says Element, and without the narrowing a Text node crossed
               as an entry's target with nothing to say so.
               AND THE CLASS IS ONLY ONE OF THE TWO SPELLINGS `I` HAS — see idl_member_implements, which is
               where both are read and where the "no interface stated" abort now lives, so this arm names no
               half of the declaration at all. */
            if (!idl_member_implements(ctx, dm, w, w->mv)) {
                JS_ThrowTypeError(ctx, "member `%s` of %s does not implement %s", dm->name,
                                  idl_dict_where(w), idl_member_iface_subject(dm));
                return -1;
            }
        }
        else if (mt == IDL_INTERFACE_NULLABLE) {
            /* §3.2.15 Interface types UNDER §3.2.20 Nullable types' RULE, on a dictionary member. null and undefined are the
               IDL null and nothing is branded; what survives takes the brand AND the declaration's
               narrowing, which is what lets a member state a union of two interface types the way
               Intersection Observer §2.4's `(Element or Document)? root` does: both arms are Nodes to
               this engine's class system, so the class is the brand and the narrowing is the union.
               (An undefined member never reaches here — the absent-member rewrite above turns it into
               IDL_ANY before any conversion runs — so the null this branch sees is the page's own.)
               IT HAD NO BRANCH AT ALL and therefore crossed unconverted, which is the silent kind of
               gap: `{root: 5}` would have reached a body that then asked node_of for a node. */
            if (JS_IsNull(w->mv)) {
                /* the IDL null; nothing to brand */
            } else if (!idl_member_implements(ctx, dm, w, w->mv)) {
                JS_ThrowTypeError(ctx, "member `%s` of %s does not implement %s", dm->name,
                                  idl_dict_where(w), idl_member_iface_subject(dm));
                return -1;
            }
        }
        else if (idl_is_numeric(mt)) {
            /* WHAT ToNumber PRODUCED, before the type's arithmetic — the NUMBER, because that is what
               §3.2 works from and a saturating int64 has already lost the modulo and the half-to-even
               rounding. It is a LOCAL and not state: step_todouble_run writes it only on the entry that
               COMPLETES the coercion, so a park leaves nothing behind to carry across. It used to be an
               array indexed by the argument cursor, which a variadic member with a numeric tail would
               have run off the end of. */
            double num;

            r = step_todouble_run(ctx, hdr, w->mv, in, &num, out_cb, out_argc);
            in = JS_UNDEFINED;
            if (r > 0) return r;   /* parked ON THIS MEMBER's conversion; the read does not re-run */
            if (r < 0) return -1;
            JS_FreeValue(ctx, w->mv);
            w->mv = idl_num_of(ctx, mt, num);
            if (JS_IsException(w->mv)) {   /* §3.2.7's restricted double refused the value */
                w->mv = JS_UNDEFINED;
                return -1;
            }
        }
        else if (mt == IDL_ENUM && concolic_is(w->mv)) {
            /* WEB IDL §3.2.18 ENUMERATION TYPES ON A DICTIONARY MEMBER WHOSE VALUE IS UNKNOWN EXTERNAL INPUT —
               the dictionary half of the answer the argument boundary gives, exactly as §3.2.3's two arms are
               one answer at two boundaries. The arm below is the SAME section for a value this flow determined:
               step 1's ToString is a request there and step 2's membership is decided after it, and neither is
               performable over an unknown — step_tostring_run has no String to produce for one, which is why
               this is a separate arm and not a predicate inside that one.
               IT IS ROUTING AND NOT A FALLBACK SELECTOR. Delete idl_enum_fork and the arm below still has to
               run §3.2.18 for every determined value; delete that arm and this one still has to enumerate the
               worlds an unknown stands for. Two questions, two implementations, and the value class is what
               tells them apart rather than a narrowing anybody chose.
               `in` IS RELEASED BEFORE THE ASK, for the reason the boolean arm above states: the request takes
               no `in` to hand it to, and the sibling's snapshot is taken at this return, so nothing of the
               caller's may be live across it. `w->mv` is the LEVEL's own slot, which idl_level_visit names,
               which is where a borrowed fork operand has to live.
               THE ASK NAMES THE MEMBER because one machine makes many of them — the member's identifier, its
               inheritance LEVEL and the dictionary it is declared on, which is what tells an inherited member
               from a re-declared one and is fixed at the declaration rather than being a position in anything
               the page moves. RequestInit declares EIGHT enumeration members, so a single constant here would
               give all eight one fork_ask_key and a resume from the fourth would be read as the answer to the
               first. Only the TOP level can be standing here: every level below it is parked at `mphase` 1 on
               the member that pushed it, and a member whose type pushes a level is a dictionary or a sequence
               and never an enumeration. */
            DCHECK(idl_concolic_rule(mt) == IDL_CONCOLIC_FORKS,
                   "§3.2.17's enumeration member asks §3.2.18's completions at the outcome seam for unknown "
                   "input while idl_args.h no longer declares IDL_ENUM as a type that forks — the crossing "
                   "above would then rewrite the member to IDL_ANY, this arm would never be reached for an "
                   "unknown, and the member would be placed unconverted for a body that was promised one of "
                   "the enumeration's strings");
            JS_FreeValue(ctx, in);
            in = JS_UNDEFINED;
            snprintf(walk->ask, sizeof walk->ask,
                     "Web IDL §3.2.18 enumeration member `%s` (level %u) of %s",
                     dm->name, (unsigned)dm->level, idl_dict_where(w));
            {
                JSValue chosen = JS_UNDEFINED;
                bool not_a_value = false;
                char subj[128];

                r = idl_enum_fork(ctx, hdr, w->mv, walk->ask, dm->values, &chosen, &not_a_value);
                if (r > 0) return r;   /* parked ON THIS MEMBER's own conversion, or forked at it */
                if (r < 0) return -1;
                if (not_a_value) {
                    snprintf(subj, sizeof subj, "member `%s` of %s", dm->name, idl_dict_where(w));
                    return idl_enum_refuse(ctx, subj);
                }
                JS_FreeValue(ctx, w->mv);
                w->mv = chosen;
            }
        }
        else if (mt == IDL_DOMSTRING || mt == IDL_DOMSTRING_NULLABLE || mt == IDL_BYTESTRING ||
                 mt == IDL_USVSTRING || mt == IDL_USVSTRING_NULLABLE || mt == IDL_ENUM ||
                 mt == IDL_ENUM_NULLABLE) {
            if ((mt == IDL_DOMSTRING_NULLABLE || mt == IDL_USVSTRING_NULLABLE ||
                 mt == IDL_ENUM_NULLABLE) && JS_IsNull(w->mv)) {
                /* `DOMString?` / `NavigationType?`: null is the IDL null, never the string "null". */
            } else {
                JSValue str = JS_UNDEFINED;
                r = step_tostring_run(ctx, hdr, w->mv, in, &str, out_cb, out_argc);
                in = JS_UNDEFINED;
                if (r > 0) return r;
                if (r < 0) return -1;
                JS_FreeValue(ctx, w->mv);
                w->mv = str;
                if (mt == IDL_BYTESTRING && idl_bytestring_check(ctx, w->mv) < 0)
                    return -1;
                if (mt == IDL_USVSTRING || mt == IDL_USVSTRING_NULLABLE) {
                    w->mv = JS_ToScalarValueString(ctx, w->mv);
                    if (JS_IsException(w->mv)) return -1;
                }
                if ((mt == IDL_ENUM || mt == IDL_ENUM_NULLABLE) &&
                    idl_enum_check(ctx, w->mv, dm->values, dm->name) < 0)
                    return -1;
            }
        }
        /* THE VALUE IS CONVERTED AND THE MEMBER IS OWED ONLY ITS PLACE — step 4.1.4.2's "Set idlDict[key] to
           idlMemberValue". It is a phase of its own because a PUSHED level returns to exactly here: its step 5
           writes `mv` and this byte, and neither the read nor the conversion may run again. */
        w->mphase = 2;
    place:
        /* An own define, as Web IDL places a member on an IDL value: no [[Set]] reaches a setter. */
        CHECK(JS_DefinePropertyValueStr(ctx, w->out, dm->name, w->mv, JS_PROP_C_W_E) >= 0,
              "idl: a converted dictionary refused a member");
        w->mv = JS_UNDEFINED;
        w->mphase = 0;
        /* THE UNION'S ARM IS PER MEMBER, and this is the one place a member finishes — the next
           member's own §3.2.25 must ask its own value rather than inherit the answer this one got. */
        w->uni_phase = IDL_UNI_ASK;
        w->mi++;
    }
    JS_FreeValue(ctx, in);
    /* STEP 5: this level's whole dictionary is read. The level keeps `out` until its pop hands it to the member
       that pushed it — or, for level zero, until the host TAKES it, so a host that parks between the last member
       and its own next stage still owns exactly one reference to it. */
    return 0;
}

/* WEB IDL §3.2.17 OVER A STACK OF LEVELS — the driver, and the whole of what it decides is WHICH level runs
   next and what happens when one reaches its step 5.
 *
 * There are exactly two things on this stack: a LEVEL, which the one member loop runs, and a SEQUENCE FRAME
 * BETWEEN ELEMENTS, which is §3.2.21.1's repeat loop pulling the next element and resolving §3.2.25's arm for
 * it. A sequence frame that has entered an element's dictionary is a level like any other, which is why the
 * member loop needs no notion of what pushed it. */
int idl_dict_walk_run(JSContext *ctx, JSStepHdr *hdr, IdlDictWalk *w, IdlConvFrame *frames, int frames_cap,
                      JSValue in, JSValue **out_cb, int *out_argc)
{
    int r;

    DCHECK(w->started, "a §3.2.17 dictionary conversion was driven with nothing in flight — the walk is started "
                       "once and driven until it answers 0, and a resume that lost the start would read member "
                       "zero of a dictionary with no source and no object to place it on");
    DCHECK(frames != NULL || w->conv_sp == 0,
           "a §3.2.17 conversion resumed with a level pushed and no frame block to find it in — the frames are "
           "the HOST's and are re-derived from its layout on every entry, so this is a host that answered "
           "differently across a park");
    for (;;) {
        IdlConvFrame *f = w->conv_sp ? &frames[w->conv_sp - 1] : NULL;
        bool pushed;

        if (f && f->kind == IDL_FRAME_SEQUENCE && f->phase != IDL_CONV_MEMBERS) {
            r = idl_conv_seq_run(ctx, hdr, w, frames, in, out_cb, out_argc);
            in = JS_UNDEFINED;
            if (r > 0) return r;   /* parked INSIDE the page's iterator, at whatever depth */
            if (r < 0) return -1;
            continue;
        }
        /* A RECORD FRAME IS NEVER THE MEMBER LOOP'S. §3.2.23 reads its keys off the PAGE'S object rather than
           off a declared list, so there is no level in it to run and no `IDL_CONV_MEMBERS` state to leave —
           which is why this arm needs no phase test where the sequence's does. */
        if (f && f->kind == IDL_FRAME_RECORD) {
            r = idl_conv_rec_run(ctx, hdr, w, frames, in, out_cb, out_argc);
            in = JS_UNDEFINED;
            if (r > 0) return r;
            if (r < 0) return -1;
            continue;
        }
        r = idl_level_run(ctx, hdr, w, frames, frames_cap, in, &pushed, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;       /* parked ON A MEMBER's read or its own coercion, at whatever depth */
        if (r < 0) return -1;
        if (pushed) continue;      /* the new top runs next; this level resumes at its member's `mphase` 2 */
        /* THE LEVEL ON TOP REACHED ITS OWN STEP 5, and where its dictionary goes is the ONE thing the two kinds
           of frame differ in. */
        if (w->conv_sp == 0) return 0;
        f = &frames[w->conv_sp - 1];
        if (f->kind == IDL_FRAME_SEQUENCE) {
            /* §3.2.21.1 step 3.3's element conversion is done: the element joins the list and the cursor pulls
               the next one. The level is CLEARED rather than left standing, because the next element STARTS one
               on the same slot and planting a cursor over a loaded one drops what it holds. */
            idl_list_put(ctx, f->list, f->n++, f->lvl.out);
            f->lvl.out = JS_UNDEFINED;
            idl_level_clear(ctx, &f->lvl);
            f->phase = IDL_CONV_PULL;
            continue;
        }
        {   /* A DICTIONARY-VALUED MEMBER'S OWN §3.2.17 IS DONE — step 4.1.4.1's idlMemberValue, which the level
               below places under step 4.1.4.2 without re-reading or re-converting anything. */
            JSValue done = f->lvl.out;
            IdlDictLevel *p;

            f->lvl.out = JS_UNDEFINED;
            idl_conv_pop(ctx, w, frames);
            p = idl_level_at(w, frames, w->conv_sp);
            DCHECK(p->mphase == 1,
                   "a nested dictionary finished under a level that was not converting a member — a level is "
                   "pushed from exactly one place, and this is not where it returns to");
            JS_FreeValue(ctx, p->mv);
            p->mv = done;
            p->mphase = 2;
        }
    }
}

JSValue idl_dict_walk_take(JSContext *ctx, IdlDictWalk *w)
{
    JSValue out;

    DCHECK(w->started, "a §3.2.17 dictionary was taken from a walk that never started one");
    DCHECK(w->lvl.mi == w->lvl.n && w->lvl.mphase == 0,
           "a §3.2.17 dictionary was taken HALF-READ. Its unread members are absent on the object, which is "
           "indistinguishable from members the page did not write — so the algorithm that receives it would "
           "read the walk's progress as the page's data. Take it only on idl_dict_walk_run's 0 edge");
    DCHECK(w->conv_sp == 0, "a §3.2.17 dictionary was taken with a nested conversion still in flight");
    out = w->lvl.out;
    w->lvl.out = JS_UNDEFINED;
    JS_FreeValue(ctx, w->lvl.src);
    w->lvl.src = JS_UNDEFINED;
    w->started = 0;
    w->lvl.mi = 0;
    return out;
}

void idl_dict_walk_visit(JSContext *ctx, IdlDictWalk *w, IdlConvFrame *frames, int frames_cap, JSStepVisit *v)
{
    int i;

    idl_level_visit(ctx, &w->lvl, v);
    DCHECK(frames != NULL || frames_cap == 0,
           "a walk's frames were visited through a null block with a non-zero capacity — the two are one "
           "statement of the host's layout and a `visit` that took only the count would drop what a live frame "
           "still holds");
    for (i = 0; i < frames_cap; i++)
        idl_conv_frame_visit(ctx, &frames[i], v);
}

/* EVERYTHING THE WALK SAYS ABOUT WHAT IS IN FLIGHT, and nothing it OWNS — so it is safe both beside a free
   (idl_dict_walk_clear, which frees first) and beside a discharge that has not happened yet (the argument
   machine's own result, whose owned values the driver releases through `visit` after it returns). Stated once
   because a state with `started` cleared and a cursor left standing is a walk that would resume into the middle
   of a dictionary nobody is converting. */
static void idl_dict_walk_reset_cursors(IdlDictWalk *w)
{
    /* NOT THE SEQUENCE CURSOR. That record holds REFERENCES (its iterator, `next`, the last result and the last
       element), so re-planting it is a memset of live values, and whether that is sound depends on whether they
       were already discharged — which differs between the two callers. idl_dict_walk_clear frees first and plants
       after; the argument machine's result runs BEFORE tramp_step_state_free_1 discharges the declaration, so a
       plant there zeroed a cursor abandoned mid-walk before the visit could free it. MEASURED on a real
       application (gitpod): iter_cursor_init's own empty-slot assert fired at this line from idl_args_result on
       the teardown path and killed the renderer. */
    w->lvl.seq_n = 0;
    w->lvl.seq_phase = 0;
    w->lvl.uni_phase = IDL_UNI_ASK;
    w->conv_sp = 0;
    w->lvl.mi = 0;
    w->lvl.mphase = 0;
    w->started = 0;
}

void idl_dict_walk_clear(JSContext *ctx, IdlDictWalk *w, IdlConvFrame *frames, int frames_cap)
{
    idl_dict_walk_visit(ctx, w, frames, frames_cap, JS_StepFreeVisitor());
    w->lvl.src = w->lvl.out = w->lvl.mv = w->lvl.seq_list = JS_UNDEFINED;
    iter_cursor_init(&w->lvl.seq);   /* the visit above released it, so this plant is over a clear slot */
    idl_dict_walk_reset_cursors(w);
}

/* WHAT THIS MACHINE OWNS: the coerced arguments so far. A concolic branch inside one page `toString` forks the
   flow at that depth, and the two arms must not share one argument vector. */
static void js_idl_args_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSIdlArgsState *s = st;
    const IdlMember *m;
    int i;

    DCHECK(s->hdr.arg >= 0 && s->hdr.arg < g_n, "an IDL member's visit ran with no pool entry behind it");
    m = idl_member(s->hdr.arg);
    v->val(ctx, &s->result);
    v->val(ctx, &s->conv);
    v->val(ctx, &s->vstage);
    v->val(ctx, &s->ce_exc);
    v->val(ctx, &s->ctor_proto);
    /* §3.2.17's WALK — its source, the dictionary it is building, the member in flight, the sequence cursor and
       EVERY declared frame, named in ONE place that both entries share. The frames are handed in rather than
       stored on the walk, so this is where the argument machine's tail layout meets it. */
    idl_dict_walk_visit(ctx, &s->dw, idl_frames(m, st), m->conv_depth, v);
    /* EVERY declared position — the vector's size is the member's `nargs`, so this loop and the tail the
       declaration allocated are the same number read from the same place. */
    for (i = 0; i < m->nargs; i++)
        v->val(ctx, &idl_args_vec(st)[i]);
    /* A FORK CAN HAPPEN MID-DRAIN, and this is the buffer's clone contract. It used to assert the opposite —
       "a fork is a concolic branch, which is bytecode; the drain runs none" — and that was true only while
       every per-node effect was an enqueue. HTML §6.6.7's insertion steps are not: their step 5 asks §6.6.6's
       allow focus steps, whose second clause is §6.4.1's transient activation, which is unknown external state
       and therefore a FORK inside the walk. So the walk's buffer is visited like any other owned storage —
       each arm gets its own cursor and its own per-node phase, and neither frees the other's. */
    if (s->tree) {
        DCHECK(g_tree != NULL, "an IDL member holds a tree-steps buffer with no DOM layer registered — the "
                               "buffer can only have come from that layer's own take");
        g_tree->visit(ctx, &s->tree, v);
    }
    custom_elements_queue_visit(ctx, &s->ce, v);
    /* UNCONDITIONAL, because a step member's declaration is now REQUIRED (idl_method_id_step asserts it). The
       guard used to be `m->step->visit != NULL`, and a false arm that visits nothing is how a body's owned
       values would be invisible to the fork AND to the teardown at once — which is the same state the pool
       refuses at the declaration rather than tolerating here. */
    if (m->step) m->step->visit(ctx, idl_body_state(m, st), v);
}

/* MAY THIS MEMBER'S MACHINE BE FORKED RIGHT NOW — asked by the fork, forwarded to the member's own answer.
   It is installed on EVERY member's definition rather than only on the two that declare one, for the reason
   every other edge here is: a per-member install is a line to forget on the member that first needs it, and
   the forwarding already answers NULL for a member that declares nothing.
   The machine this pool builds owns nothing a fork cannot copy — its argument vector, its cursors and its
   queues are all declared — so the only possible answer is the member body's. */
static const char *js_idl_args_unforkable(const void *st)
{
    const JSIdlArgsState *s = st;
    const IdlMember *m;

    DCHECK(s->hdr.arg >= 0 && s->hdr.arg < g_n,
           "an IDL member was asked whether it may fork with no pool entry behind it");
    m = idl_member(s->hdr.arg);
    if (!m->step || !m->step->unforkable) return NULL;
    return m->step->unforkable(idl_body_state_const(m, st));
}

/* MAY THE PAGE'S CODE RUN WHILE THIS MEMBER STANDS WHERE IT IS — forwarded the same way. The epilogue's stages
   are numbered after the body's own, so a member whose list is shorter than the body machine's (insertAdjacentHTML
   declares no FRAG_CLEAR) would otherwise be asked about an epilogue stage under a body stage's number, and the
   epilogue is where §4.13.6's reactions run the page's code. */
static const char *js_idl_args_script_forbidden(const void *st)
{
    const JSIdlArgsState *s = st;
    const IdlMember *m;

    DCHECK(s->hdr.arg >= 0 && s->hdr.arg < g_n,
           "an IDL member was asked whether script may run with no pool entry behind it");
    m = idl_member(s->hdr.arg);
    if (!m->step || !m->step->script_forbidden) return NULL;
    if (s->hdr.stage < IDL_STEP_FIRST || s->hdr.stage >= IDL_STEP_FIRST + m->nsteps) return NULL;
    return m->step->script_forbidden((int)s->hdr.stage, idl_body_state_const(m, st));
}

static void idl_free_vec(JSContext *ctx, JSValue *vec, int n)
{
    int k;
    if (!vec) return;
    for (k = 0; k < n; k++) JS_FreeValue(ctx, vec[k]);
    js_free(ctx, vec);
}

/* A MEMBER THAT MUTATED THE TREE AND THEN THREW. Every mutating member in this engine validates BEFORE it
   touches the tree — insertBefore's hierarchy check, replaceChild's NotFoundError, insertAdjacentHTML's
   position — so this cannot happen today, and it is asserted rather than assumed because the two ways out of it
   are both wrong. Dropping the records diverges from the spec, which ran the steps for whatever was already
   inserted. Draining them here would have to hold the pending exception live across every yield of the walk.
   The right answer is the third one: a member that needs to mutate and then throw splits into stages so the
   drain happens between them, and this names that requirement at the moment it is first needed. */
#define IDL_TREE_THREW \
    "a member threw after mutating the tree — its insertion steps have nowhere to run: the spec ran them for " \
    "whatever was already inserted, and draining them here would hold the exception live across the walk. " \
    "Split the member so the mutation and the throw are different stages"

/* Take whatever the mutation chokepoints recorded while the body ran. Called at EVERY boundary a body returns
   through, so a record cannot outlive the member that caused it; a batch the member still holds unwalked
   grows instead (idl_tree_held). */
static void idl_tree_take(JSContext *ctx, JSIdlArgsState *s)
{
    if (!g_tree) return;
    s->tree = s->tree ? g_tree->take_more(ctx, s->tree) : g_tree->take(ctx);
}

/* WHETHER THE MEMBER HOLDS ITS BATCH OPEN: while its body stands where the page's code must not run
   (JSTrampStepDef.script_forbidden). A body that inserts one node per step is inside DOM §4.2.3 insert's per-node
   loop until it leaves those stages, so after each step it runs the insertion steps of what that step inserted
   (idl_tree_drain_open) and holds the post-connection steps, which insert runs over staticNodeList after the
   loop, until the batch closes. */
static bool idl_tree_held(const JSIdlArgsState *s)
{
    return js_idl_args_script_forbidden(s) != NULL;
}

/* A held batch's insertion steps, one node per entry; 0 once every node recorded so far has run them. They make
   no request (§4.2.3 forbids them script), and may fork (§6.6.7's autofocus). */
static int idl_tree_drain_open(JSContext *ctx, JSIdlArgsState *s, JSValue in, JSValue **out_cb, int *out_argc)
{
    int r = g_tree->step_open(ctx, s->tree, &s->hdr, in, out_cb, out_argc);

    DCHECK(r == 0 || r == JS_STEP_YIELD || r == JS_STEP_FORK,
           "a held batch's insertion steps answered with a request — §4.2.3 forbids them script, so only a "
           "rest or a fork can come back from them");
    return r;
}

/* THE DRAIN, one node per entry. It FORWARDS whatever the walk answers with — JS_STEP_YIELD when it has more
   work, and JS_STEP_FORK the same way, because a per-node effect can ask a question whose answer is unknown
   external state (HTML §6.6.7's insertion steps run §6.6.6's allow focus steps, whose second clause is §6.4.1's
   transient activation). Both codes mean the same thing to this machine: return it, and the re-entry above
   comes straight back here. 0 is the walk finished, and the buffer is released on that edge and nowhere else.
   AND A REQUEST THAT PARKS ON THE PAGE'S CODE IS FORWARDED TOO, which is a correction and not a widening: the
   reason that stood here for refusing one — "that code would run between two nodes' insertion steps, which is
   not the order §4.2.3 states" — is TRUE of DOM §4.2.3 "Mutation algorithms"'s insertion steps and FALSE of
   its POST-CONNECTION steps, whose whole purpose is the JavaScript the insertion steps may not run (insert
   step 10's own note: "the post-connection steps can modify the tree's structure, making live traversal
   unsafe"). Stated as one blanket refusal it was the standing instruction that HTML §4.12.1.1 "Processing
   model" step 36's "immediately execute the script element el" could not be performed on this walk at all,
   which is why it never was. WHICH PHASE MAY MAKE A REQUEST IS THE DOM LAYER'S INVARIANT and is asserted at
   the walk that knows the phase; this file must not know what a Node is, so it forwards and asserts only that
   the code is one the step contract defines. */
static int idl_tree_drain(JSContext *ctx, JSIdlArgsState *s, JSValue in, JSValue **out_cb, int *out_argc)
{
    int r;

    if (!s->tree) { JS_FreeValue(ctx, in); return 0; }
    r = g_tree->step(ctx, s->tree, &s->hdr, in, out_cb, out_argc);
    if (r) {
        /* THREE CODES AND NOT THE WHOLE CONTRACT, because a set is a claim about what the walk is licensed to
           do and admitting a code nothing produces is a licence granted in advance. JS_STEP_CALL is the one
           addition and it is exactly what §4.2.3 insert step 12 requires; a throw is NOT among them, because
           HTML §8.1.4.4 "Calling scripts"'s run a classic script REPORTS its exception rather than propagating
           it, so a post-connection step that runs the page's code owns that completion and never hands it
           back through here to abort the member that caused the mutation. */
        DCHECK(r == JS_STEP_YIELD || r == JS_STEP_FORK || r == JS_STEP_CALL,
               "§4.2.3's tree-steps walk answered with a step code this drain cannot forward — it may rest "
               "(JS_STEP_YIELD), fork (JS_STEP_FORK) or park on the page's own code (JS_STEP_CALL, which "
               "§4.2.3's POST-CONNECTION steps license and its insertion steps do not), and any other code is "
               "one this walk has no licence for rather than one this file declines to carry");
        return r;
    }
    g_tree->release(ctx, s->tree);
    s->tree = NULL;
    return 0;
}

/* HTML §4.13.6 STEPS 3-4 — the `[CEReactions]` EPILOGUE, and EVERY member ends through it. The queue this
   member pushed at step 1 is popped and its reactions run before the member's value is returned, which is the
   whole of the ordering the spec's wrapper exists to give: `document.body.appendChild(el)` runs el's
   connectedCallback before the next statement, not at the next microtask.
   The stage moves to the epilogue's own label, appended to this member's list at declaration — so a flow
   parked on a lifecycle callback reports §4.13.6 step 4 and not whichever of the member's own steps it
   happened to finish at. */
/* THE SAME POP WITH NO INVOKE, for the throw path and for a flow dropped mid-member. §4.13.6 steps 4-5 run the
   reactions and THEN rethrow, which would mean holding the pending exception live across every park of the
   invoke — the same requirement IDL_TREE_THREW names and refuses for the tree steps, and the same answer: a
   member that must both enqueue and throw splits its stages so the invoke happens between them. Every member
   in this engine validates before it mutates, so the popped queue is empty, and custom_elements asserts it. */
static int idl_ce_finish(JSContext *ctx, JSIdlArgsState *s, JSValue in, JSValue **out_cb, int *out_argc)
{
    const IdlMember *m = idl_member(s->hdr.arg);
    int r;

    if (!s->ce_after_body) s->ce_after_body = 1;
    r = custom_elements_reactions_invoke(ctx, &s->ce, in, out_cb, out_argc);
    /* THE STAGE IS THE ARM THE DRAIN IS IN, set on every pass — a park inside a lifecycle callback, inside
       §4.13.5's Construct and inside the `error` event are three different resume points and the stage says
       which. Set unconditionally rather than once on entry, because the arm changes between reactions. */
    if (m->steps) s->hdr.stage = IDL_STEP_FIRST + m->nsteps + custom_elements_queue_arm(&s->ce);
    if (r) return r;
    if (s->ce_threw) {          /* §4.13.6 step 5: rethrow, now that step 4's reactions have run */
        s->ce_threw = 0;
        JS_Throw(ctx, s->ce_exc);
        s->ce_exc = JS_UNDEFINED;
        return JS_STEP_ABRUPT;
    }
    return JS_STEP_DONE;
}

/* Web IDL §3.7.6 Attributes, the attribute setter's step 4.6 for an enumeration type: "If S is not one of the
   enumeration's values, then return undefined." The setter's algorithm does not run and nothing is thrown;
   the machine finishes through the same [CEReactions] exit every member takes. */
static int idl_setter_enum_ignored(JSContext *ctx, JSIdlArgsState *s, JSValue **out_cb, int *out_argc)
{
    DCHECK(idl_member(s->hdr.arg)->attribute_setter,
           "§3.7.6's enumeration no-op was taken by a member that is not an attribute setter; every other "
           "position throws §3.2.18 step 2's TypeError");
    s->result = JS_UNDEFINED;
    return idl_ce_finish(ctx, s, JS_UNDEFINED, out_cb, out_argc);
}

/* THE SLOWEST SINGLE STEP of any IDL member this scheduler-step ran, because a step machine's whole contract
   is that ONE step is short. The engine's seam assertion can say a flow went five seconds without offering a
   suspend point; it cannot say what the flow was inside, and a call point is now offered before every call, so
   a gap that survives is by elimination INSIDE one native call that never returned. Every declared Web API
   member passes through this one function, so this is where such a call names itself — and if the answer comes
   back small, the culprit is not an IDL member and that is information too.
   Dev-only: two clock reads per member step is not a cost a release build should carry to answer a question
   only a development assertion asks. */
#if APICLIENT_DEV
STATIC_INSTRUMENT static int64_t     g_slow_ms;
STATIC_INSTRUMENT static const char *g_slow_name;
/* The MAX alone cannot tell one five-second call apart from a hundred thousand short ones, and those are
   different bugs with different fixes. The count and the total say which. */
STATIC_INSTRUMENT static int64_t     g_step_total;
STATIC_INSTRUMENT static long        g_step_count;
static int64_t idl_now_ms(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int64_t)t.tv_sec * 1000 + t.tv_nsec / 1000000;
}
void idl_slowest_reset(void) { g_slow_ms = 0; g_slow_name = NULL; g_step_total = 0; g_step_count = 0; }
int64_t idl_slowest_step(const char **name) {
    if (name) *name = g_slow_name ? g_slow_name : "(none)";
    return g_slow_ms;
}
int64_t idl_step_total(long *count) { if (count) *count = g_step_count; return g_step_total; }
#else
void idl_slowest_reset(void) { }
int64_t idl_slowest_step(const char **name) { if (name) *name = "(release)"; return 0; }
int64_t idl_step_total(long *count) { if (count) *count = 0; return 0; }
#endif

static int js_idl_args_step_inner(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc);

static int js_idl_args_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSIdlArgsState *s = st;
    int rr;
#if APICLIENT_DEV
    int64_t t0 = idl_now_ms();
#endif
    /* HTML §4.13.6 STEP 1, AND STEP 3 ON THE WAY OUT. The element queue this member enqueues its reactions onto
       is CURRENT for exactly as long as the member's own steps are running, and this C call IS that: a member
       parks by RETURNING, so nothing else in the program can run between these two lines. That is why there is
       no stack array — §4.13.6's reactions stack models the nesting of `[CEReactions]` invocations, and with
       the trampoline that nesting is one frame deep by construction. A DOM mutation reached from page code the
       member called is inside ANOTHER declared member, which pushes its own queue here and invokes it at its
       own boundary, which is what the spec's stack says too. A mutation reached from no member at all (the
       parser) finds no current queue and takes the backup arm — also what the spec says. */
    custom_elements_reactions_push(&s->ce);
    rr = js_idl_args_step_inner(ctx, st, cb_result, out_cb, out_argc);
    custom_elements_reactions_pop();
    /* WEB IDL §3.7.7's CREATE AN OPERATION FUNCTION, ITS LAST TWO STEPS — and they cover EVERYTHING above,
     * which is the whole reason they are asked here and not inside any member.
     *
     *   "Let steps be the following series of steps … : Try running the following steps: … If jsValue does not
     *    implement the interface target, throw a TypeError … Let <operation, values> be the result of passing S
     *    and args to the overload resolution algorithm … set R to the result of running the method steps …
     *    And then, if an exception E was thrown: If op has a return type that is a promise type, then return
     *    ! Call(%Promise.reject%, %Promise%, «E»). Otherwise, end these steps and allow the exception to
     *    propagate."
     *
     * THE `Try` OPENS BEFORE THE BRAND CHECK AND CLOSES AFTER THE METHOD STEPS, so a promise-returning
     * operation NEVER throws synchronously: not for a wrong receiver, not for too few arguments, not for an
     * argument whose conversion failed, and not for its own algorithm. `crypto.subtle.digest('SHA-256', {})`
     * rejects; it does not throw, and a bundle that wrote `.catch` around it and nothing else is relying on
     * exactly that.
     *
     * IT REPLACES A PER-MEMBER WORKAROUND AND THAT IS WHY IT IS WORTH A MECHANISM. Without it the only way to
     * reject rather than throw was for the member to declare types that CANNOT fail — `IDL_ANY` plus
     * `idl_optional_from(0)` — and then re-derive the argument's type in its own body, which is the
     * hand-written brand test this file's type list exists to have exactly one of. Every promise-returning
     * member added since would have had to remember the trick, and the ones that did not would throw where the
     * platform rejects.
     *
     * THE PROMISE IS A NEW ONE, NOT THE MEMBER'S OWN CAPABILITY. §3.7.7 says %Promise.reject%, so a member
     * whose algorithm already created a capability and then threw hands back a DIFFERENT, rejected promise and
     * abandons its own — which is what the spec describes and is unobservable, since a promise the member
     * never returned has no reactions on it. */
    if (rr == JS_STEP_ABRUPT && s->hdr.arg >= 0 && s->hdr.arg < g_n && idl_member(s->hdr.arg)->returns_promise) {
        JSValue exc = JS_GetException(ctx);
        JSValue funcs[2];
        JSValue promise;

        DCHECK(!JS_IsUninitialized(exc),
               "a member with a promise return type completed abruptly with no live exception — §3.7.7's `And "
               "then, if an exception E was thrown` has no E to reject with, so the abrupt came from somewhere "
               "that did not throw");
        promise = JS_NewPromiseCapability(ctx, funcs);
        CHECK(!JS_IsException(promise),
              "§3.7.7's Promise.reject could not be allocated — a promise-returning operation that answers "
              "with neither a promise nor a throw is a call a page can only hang on");
        if (JS_CallAsFlow(ctx, funcs[1], exc) < 0)
            JS_FreeValue(ctx, JS_GetException(ctx));
        JS_FreeValue(ctx, funcs[0]);
        JS_FreeValue(ctx, funcs[1]);
        JS_FreeValue(ctx, exc);
        JS_FreeValue(ctx, s->result);
        s->result = promise;
        rr = JS_STEP_DONE;
    }
    /* The normal completion of a member whose return type is a promise type is that promise: §3.7.7 converts
       R, the method steps' promise, and nothing here wraps a bare value. */
    DCHECKF(rr != JS_STEP_DONE || s->hdr.arg < 0 || s->hdr.arg >= g_n || !idl_member(s->hdr.arg)->returns_promise ||
            JS_PromiseState(ctx, s->result) != JS_PROMISE_NOT_A_PROMISE,
            "%s declares a promise return type and its method steps completed with a value that is no promise — "
            "the steps must create the promise they settle, as Cookie Store's cs_settled does",
            idl_member(s->hdr.arg)->name ? idl_member(s->hdr.arg)->name : "(unnamed member)");
#if APICLIENT_DEV
    {
        int64_t d = idl_now_ms() - t0;
        g_step_total += d;
        g_step_count++;
        if (d > g_slow_ms) {
            g_slow_ms = d;
            g_slow_name = (s->hdr.arg >= 0 && s->hdr.arg < g_n && idl_member(s->hdr.arg)->name)
                        ? idl_member(s->hdr.arg)->name : "(a member installed by neither install path)";
        }
    }
#endif
    return rr;
}

/* WEB IDL §3.2.11's `ByteString` RANGE, over the UTF-8 the engine hands out. A ByteString's code points are
   0x00..0xFF and a value outside that is a TypeError — which is the whole of what makes the type different
   from a DOMString, and what makes `new Response("", {statusText: "\u0100"})` throw. It is here rather than
   in whichever component noticed it first because it is a TYPE's rule: Headers' fill needs the same answer for
   a record key it converts outside this machine. */
bool idl_is_bytestring(const char *utf8, size_t len)
{
    const unsigned char *p = (const unsigned char *)utf8, *end = p + len;
    while (p < end) {
        unsigned c = *p++;
        if (c < 0x80) continue;                       /* 0x00..0x7f: one byte, in range */
        if ((c & 0xe0) == 0xc0) {                     /* two bytes: U+0080..U+07FF */
            unsigned cp;
            if (p >= end) return false;
            cp = ((c & 0x1f) << 6) | (*p & 0x3f);
            p++;
            if (cp > 0xff) return false;              /* U+0100 and up is not a byte */
            continue;
        }
        return false;                                 /* three or more bytes: far past 0xff */
    }
    return true;
}

/* The conversion itself: the string is already made, so this is the range test plus the throw. */
static int idl_bytestring_check(JSContext *ctx, JSValueConst str)
{
    size_t len = 0;
    const char *u = JS_ToCStringLen(ctx, &len, str);
    int ok;
    if (!u) return -1;
    ok = idl_is_bytestring(u, len);
    JS_FreeCString(ctx, u);
    if (!ok) {
        JS_ThrowTypeError(ctx, "a ByteString argument has a code point above U+00FF");
        return -1;
    }
    return 0;
}

/* WEB IDL §3.2.26 Buffer source types' TWO REFUSALS, WHICH EVERY ONE OF ITS FOUR CONVERSIONS STATES AND WHICH
 * THIS ENGINE'S TWO BUFFER-SOURCE POSITIONS BOTH OWE. Each of §3.2.26's algorithms — for ArrayBuffer, for
 * SharedArrayBuffer, for DataView and for the twelve typed arrays — is a brand test followed by these two and
 * then a return, and they are asked of the buffer UNDER the value: of V for a buffer, of
 * V.[[ViewedArrayBuffer]] for a view. The submodule's pair answers both arms, which is why this reads as one
 * question rather than as a walk repeated per arm.
 *   - SHARED: "If the conversion is not to an IDL type associated with the [AllowShared] extended attribute,
 *     and IsSharedArrayBuffer(V.[[ViewedArrayBuffer]]) is true, then throw a TypeError."
 *   - RESIZABLE: "If the conversion is not to an IDL type associated with the [AllowResizable] extended
 *     attribute, and IsFixedLengthArrayBuffer(V.[[ViewedArrayBuffer]]) is false, then throw a TypeError."
 * EACH CONDITION IS THE POSITION'S TO STATE, WHICH IS WHAT §3.2.26 WRITES — "if the conversion is not to an
 * IDL type associated with the […] extended attribute" — so the two flags come from the DECLARATION and never
 * from this function's opinion. §4.1 ArrayBufferView carries no extended attribute and §4.2 BufferSource
 * says in its own note that [AllowShared] "cannot be used with BufferSource as ArrayBuffer does not support
 * it" (§4.3 AllowSharedBufferSource is the typedef for that), so both of those rows pass false and false and
 * both refusals are unconditional at them. A SPECIFIC typed array position states its own pair: Encoding
 * §7.4 Interface TextEncoder declares `[AllowShared] Uint8Array destination`, which switches the SHARED
 * refusal off at that one position and leaves the resizable one standing. Hard-coding either answer here was
 * right only while no member in the platform wrote an attribute, and a rule that is true by the accident of
 * what has been built is the one that goes wrong silently the day something is.
 * THE REFUSAL IS NOT PEDANTRY, IT IS THE MEMORY-SAFETY BOUNDARY THIS CONVERSION EXISTS TO DRAW. A
 * length-tracking view over a resizable buffer reports a byte length that is recomputed at every read, so a
 * component that took its window and then let page code run — a `toString`, a getter, a promise resolution —
 * holds a window that no longer describes the allocation. §3.2.26 answers that by keeping such a view out of
 * every position that has not asked for one, which is why the check belongs HERE and not at each fill site:
 * a fill site can only assert that the window it was handed is still inside the buffer, and an assert that
 * fires is a defect that already reached the algorithm.
 * Returns -1 with a TypeError live, or 0. The value has already passed its position's brand test, which is the
 * order §3.2.26 states and is what lets the predicates below require a buffer source. */
static int idl_buffer_source_refuse(JSContext *ctx, JSValueConst v, const char *type_name,
                                    bool allow_shared, bool allow_resizable)
{
    if (!allow_shared && JS_IsSharedBufferSource(v)) {
        JS_ThrowTypeError(ctx,
                          "§3.2.26 Buffer source types refuses a SharedArrayBuffer to a `%s`: the position "
                          "carries no [AllowShared] extended attribute, and §4.2 BufferSource cannot carry "
                          "one at all — a member that wants a shared buffer declares AllowSharedBufferSource",
                          type_name);
        return -1;
    }
    if (!allow_resizable && !JS_IsFixedLengthBufferSource(v)) {
        JS_ThrowTypeError(ctx,
                          "§3.2.26 Buffer source types refuses a resizable buffer to a `%s`: the position "
                          "carries no §3.3.1 [AllowResizable] extended attribute, so IsFixedLengthArrayBuffer "
                          "of the buffer under it must be true",
                          type_name);
        return -1;
    }
    return 0;
}

/* `BodyInit?`'s §3.2.25 arm for a value that is not the IDL null: a buffer source or a value of one of the four
   interface arms, each tested by the component that owns it, crosses as itself; anything else is the USVString
   arm. The buffer arm is asked first because §3.2.25's buffer clauses CONVERT V, so §3.2.26's refusals run on
   it; the interface arms are references and cross untouched. The argument boundary and the dictionary-member
   boundary both ask it. Returns -1 with a TypeError live when §3.2.26 refuses the buffer. */
static int idl_bodyinit_arm(JSContext *ctx, JSValueConst v, IdlArgType *out)
{
    if (JS_IsArrayBuffer(v) || JS_GetTypedArrayType(v) >= 0 || JS_IsDataView(v)) {
        if (idl_buffer_source_refuse(ctx, v, "BodyInit", false, false)) return -1;
        *out = IDL_ANY;
        return 0;
    }
    *out = (blob_is(v) || form_data_is(v) || usp_list_of(v) || readable_stream_is(v)) ? IDL_ANY : IDL_DOMSTRING;
    return 0;
}

/* WEB IDL §3.7 Interfaces' `implementation-check an object`, WHICH IS THE STANDARD'S OWN NAME FOR THIS AND THE
 * WHOLE REASON THE TWO HALVES BELOW ARE ONE FUNCTION. §3.7 defines it as four steps —
 *
 *   "To implementation-check an object jsValue against the interface interface, with the identifier name and
 *    the type type: 1. Let object to ? ToObject(jsValue). 2. If object is a platform object, then perform a
 *    security check, passing: the platform object object, the identifier name, the type type. 3. If object does
 *    not implement interface, then throw a TypeError. 4. Return object."
 *
 * — and adds, in its own note, "This algo is not yet consistently used everywhere." That note is about the
 * SPEC's own sections: §3.7.7 Operations' create an operation function and §3.7.6 Attributes' creating an
 * attribute getter / creating an attribute setter each still spell the same three steps out inline. They are
 * the same three steps, in the same order, so this engine asks them once.
 * (THE GETTER'S NAME IS "creating an attribute getter" AND THIS LINE SAID "create an attribute getter", which
 * is a phrase that occurs NOWHERE in Web IDL — §3.7.6's define the regular attributes says "Let getter be the
 * result of creating an attribute getter given attr, definition, and realm", and the algorithm itself opens
 * "The attribute getter is created as follows". The SETTER has both spellings — the same call site says
 * "creating an attribute setter" and the note beside it says "the algorithm to create an attribute setter" —
 * so only the getter's was wrong. Corrected here, at the site the claim was made, after fetching the spec:
 * a wrong algorithm NAME is the §Browser-half quotation hazard rather than the citation one, because citegen
 * resolves the SECTION and can say nothing about the words beside it.)
 *
 * THE ORDER IS THE POINT AND IT IS OBSERVABLE. In §3.7.7's try-list the security check is step 2.1.2.2 and the
 * brand TypeError is 2.1.2.3, and only afterwards does 2.1.4 compute the effective overload set that 2.1.5 hands
 * to §3.6 Overload resolution algorithm — so BOTH refusals precede §3.6's arity TypeError and every argument
 * conversion. A receiver brand written in a member's BODY runs after all of that, which is what
 * `Iface.prototype.member.call({}, {toString(){ … }})` reads: the page's `toString` runs, and only then does the
 * TypeError arrive. A browser runs none of it. §3.7.6's two algorithms put the same pair at the same place —
 * the getter's try-list at 1.1.2.2 / 1.1.2.3 and the setter at step 4.5.2 / 4.5.4, whose 4.5.3 computes
 * `validThis` — and the setter's `V` is only READ at step 4.2, never converted, until step 4.6.
 *
 * (THE GETTER'S PAIR READ 2.1.2.2 / 2.1.2.3 HERE, WHICH IS §3.7.7's NUMBERING WRITTEN ONTO §3.7.6's
 * GETTER — corrected at the site the claim was made, after fetching and counting rather than recalling.
 * THE TWO ALGORITHMS DIFFER AT THE TOP LEVEL AND NOWHERE ELSE, which is the whole of why this is easy to
 * write and hard to see: §3.7.7's create an operation function opens "Let id be op's identifier", so its
 * `Let steps be` is step 2 and its try-list is 2.1; §3.7.6's getter opens AT `Let steps be`, so its
 * try-list is 1.1. Every sub-number BELOW the first is then identical between them, so a copied pair
 * looks right at every digit a reader checks except the one they do not.
 * THE FILE ALREADY DISAGREED WITH ITSELF AND THAT WAS THE FINDING: the paragraph immediately below says
 * "§3.7.6's attribute-getter step 1", and the second named residual in idl_implementation_check says
 * "§3.7.6's 1.1.2.1". A citation that contradicts its own siblings is either the only correct one or the
 * only wrong one, and here the majority was right. The same substitution runs the OTHER WAY at
 * idl_set_global_ancestor_terms, where the SETTER's step was given as the getter's 1.1.2.3 — so the
 * defect to look for is a SIBLING ALGORITHM'S numbering, in either direction, and not a typo.)
 *
 * (§3.7.7 step 2 and §3.7.6's attribute-getter step 1 each hold TWO sibling lists — the try-list, and the
 * "And then, if an exception E was thrown" list, and both restart at .1, so a bare 2.1 names two steps.
 * THE CONVENTION FOR THIS WHOLE FILE, STATED HERE ONCE: every §3.7.7 step 2 sub-number written anywhere in it
 * is the TRY-LIST's, and every §3.7.6 attribute-getter step 1 sub-number is that getter's try-list's. It is
 * stated by NAME rather than as "the sub-numbers above", which is a POSITION and therefore covered none of
 * the three sub-numbers standing BELOW this parenthetical — 2.1.2.1 in the paragraph directly under it, and
 * 2.1.2.1 and 2.1.2.4 in the SECOND named residual. The setter's step 4 holds one list, so 4.5.2 is
 * unambiguous. The two-list structure is not recalled: it was counted off the fetched document with list
 * depth tracked, and step 2's second list holds only 2.1 and 2.2 with no children of their own.)
 *
 * STEP 1's ToObject IS PERFORMED BY NOT ALLOCATING, and that is a claim about what it can be observed to do
 * rather than a shortcut. ToObject runs no user code — it has no [Symbol.toPrimitive] arm and no getter — so
 * for a non-object receiver its only effect here is to hand steps 2 and 3 a fresh wrapper, which is not a
 * platform object (step 2 returns) and implements no interface (step 3 throws). Testing the primitive directly
 * reaches the identical TypeError with no wrapper minted. It cannot throw either, because §3.7.7 step 2.1.2.1
 * and §3.7.6's 1.1.2.1 / 4.5.1 have already replaced a null or undefined `this` before ToObject could see one —
 * see the second named residual below for what this engine does and does not do about that replacement.
 *
 * Returns 0 when the member may proceed, or -1 with §3.5's "SecurityError" or §3.7's TypeError live. */
static int idl_implementation_check(JSContext *ctx, const IdlMember *m, JSValueConst js_value)
{
    /* §3.7 STEP 2, whose `type` is §3.5 Security's third input — "method", "getter" or "setter" — stated at the
     * member's MINT and not asked at the call: `idl_step_function` mints an operation, `idl_mint_accessor` an
     * attribute's getter or setter, and `idl_step_constructor` something §3.7.7's create an operation function
     * never runs at all, which is why §3.5 has no fourth value.
     *
     * IT IS ASKED HERE BECAUSE HERE IS WHERE EVERY DECLARED MEMBER CONVERGES, and that is the whole mechanism.
     * HTML §7.2.1's own failure mode is SILENCE: a check written per member is a check the next member added
     * does not have, and nothing says so. There is exactly one opening block every declared member passes
     * through, so the member that forgets cannot exist, and the only thing a member states is WHAT IT IS. */
    if (m->sec_kind != IDL_SEC_NONE) {
        static const WindowProxySecurityType SEC[] = {
            WP_SEC_METHOD,   /* IDL_SEC_METHOD */
            WP_SEC_GETTER,   /* IDL_SEC_GETTER */
            WP_SEC_SETTER,   /* IDL_SEC_SETTER */
        };
        DCHECK(m->sec_kind - 1 < (int)(sizeof SEC / sizeof SEC[0]),
               "a pool entry carries a Web IDL §3.5 Security type this machine has no row for — the four "
               "values are declared beside IdlMember and every one of them is set at a mint");
        if (window_proxy_security_check(ctx, js_value, m->name, SEC[m->sec_kind - 1]) < 0) return -1;
    }
    /* §3.7 STEP 3 — "If object does not implement interface, then throw a TypeError."
     *
     * THE MEMBER STATES THE INTERFACE, NEVER THE REMEDY, exactly as it states its argument types: what it
     * accepts as `this` is a fact about the DECLARATION, and the predicate that answers it belongs to whichever
     * component owns the interface (see idl_this_iface).
     *
     * Named residual — the members that have not stated one yet. What is not covered: a member whose
     * declaration makes no idl_this_iface call is not brand-checked here; its body tests the receiver after
     * §3.6's conversions, and a body that finds no receiver of its interface may answer `undefined` instead of
     * throwing, which is wrong where it does and is what each conversion retires. What the next diff builds:
     * the next component's declarations call idl_this_iface and its bodies' own receiver tests are DELETED in
     * that same diff, exactly as core/indexeddb/idb_object_store.c's declarations gained the call and the
     * `os_brand` call sites its pool members reached were deleted.
     * How its absence shows: for an unconverted member,
     * `Iface.prototype.member.call({}, {toString(){ window.ran = true; return "x"; }})` leaves `window.ran`
     * true and throws afterwards, where a browser throws with `window.ran` still undefined; and its arity
     * refusal answers "N arguments required" where §3.7.7's try-list reaches 2.1.2.3 before 2.1.4 and a browser
     * says the receiver is wrong. */
    if (m->this_is) {
        /* SECOND NAMED RESIDUAL — §3.7.7's step 2.1.2.1 (and §3.7.6's 1.1.2.1 and 4.5.1), "Let jsValue be the
           this value, if it is not null or undefined, or realm's global object otherwise". WHAT IS NOT COVERED:
           this engine does not substitute, so a null or undefined receiver is tested as itself. That is the
           SAME ANSWER for every interface that is not the realm's global — `Iface.prototype.m.call(undefined)`
           throws §3.7 step 3's TypeError either way, and step 2 returns either way because neither `undefined`
           nor this realm's own Window is refused — which is why the code is narrower rather than wrong. WHAT
           THE NEXT DIFF BUILDS: the substitution written onto the state's receiver, before this is called, so
           the substituted object is also §3.7.7 step 2.1.2.4's `idlObject` — the receiver the member's own BODY
           is handed — rather than a value only this predicate sees. HOW ITS ABSENCE SHOWS: the first [Global]
           interface member declared with idl_this_iface makes `const f = window.<member>; f()` throw
           "does not implement interface Window" where every browser runs it. */
        if (!m->this_is(js_value)) {
            JS_ThrowTypeError(ctx,
                              "'%s' called on an object that does not implement interface %s",
                              m->name ? m->name : "(unnamed member)", m->this_iface);
            return -1;
        }
    }
    return 0;
}

/* Web IDL §3.8 Platform objects implementing interfaces, "internally create a new object implementing the
   interface" with NewTarget, steps 3.2-3.3 — performed at §3.7.1 Interface object's construct steps' own
   place, after overload resolution has converted the arguments and before the constructor steps run.
   NewTarget is the receiver slot of a JS_CFUNC_step_ctor call. Step 3.2's Get is a request, since NewTarget
   is the page's class or a Proxy. Owns `in`. 0 once s->ctor_proto is decided, a positive request code, or
   -1 with the completion live. */
static int idl_create_prototype(JSContext *ctx, JSIdlArgsState *s, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue proto = JS_UNDEFINED;
    JSContext *target;
    int r;

    DCHECK(g_atom_prototype != JS_ATOM_NULL, "a constructor ran before idl_step_constructor interned `prototype`");
    DCHECK(JS_IsUndefined(s->ctor_proto), "§3.8's prototype was read twice for one construction");
    r = step_getprop_run(ctx, &s->hdr, s->hdr.this_val, g_atom_prototype, in, &proto, out_cb, out_argc);
    if (r) return r;
    if (JS_IsObject(proto)) {
        s->ctor_proto = proto;
        return 0;
    }
    JS_FreeValue(ctx, proto);
    /* Step 3.3: "If prototype is not an Object", targetRealm is ? GetFunctionRealm(newTarget) and the
       prototype is the interface's in targetRealm. In this realm that is the object the body builds over;
       another realm's is found once the object exists (idl_create_place). */
    target = JS_GetFunctionRealm(ctx, s->hdr.this_val);
    if (!target) return -1;
    s->ctor_other_realm = target != ctx;
    return 0;
}

/* Step 3.3's interface prototype object in GetFunctionRealm(NewTarget), for the object `obj` the body built in
   this realm. Per-realm class protos are built through one list every realm uses, so where the object's class
   proto here IS its prototype, the same class's proto there is the same interface's. Owned; JS_UNDEFINED where
   the class is shared by several interfaces and so does not name one. */
static JSValue idl_create_other_realm_proto(JSContext *ctx, JSValueConst new_target, JSValueConst obj)
{
    JSContext *target = JS_GetFunctionRealm(ctx, new_target);
    JSClassID cid = JS_GetClassID(obj);
    JSValue here = JS_GetClassProto(ctx, cid), cur = JS_GetPrototype(ctx, obj), r = JS_UNDEFINED;

    if (!target) {
        /* A Proxy NewTarget the constructor steps revoked: its realm was decided at the read and is
           re-derived here. */
        JS_FreeValue(ctx, JS_GetException(ctx));
        DFAIL("Web IDL §3.8 step 3.3.1's GetFunctionRealm(NewTarget) succeeded at the prototype read and threw "
              "after the constructor steps, which revoked a Proxy NewTarget. Carry the realm decided at the "
              "read across the body instead of re-deriving it");
    }
    if (target && JS_IsObject(here) && JS_IsSameValue(ctx, here, cur)) r = JS_GetClassProto(target, cid);
    JS_FreeValue(ctx, here);
    JS_FreeValue(ctx, cur);
    return r;
}

/* §3.8 step 9: instance.[[Prototype]] is the prototype decided above. The body built the
   object over its interface prototype object in this realm, which is the answer for a NewTarget that is the
   interface object itself and for step 3.3's same-realm arm; a subclass's or another interface object's
   `prototype` replaces it. */
static void idl_create_place(JSContext *ctx, JSIdlArgsState *s, const IdlMember *m)
{
    if (!m->constructs) return;
    DCHECK(JS_IsObject(s->result),
           "a Web IDL constructor's steps completed with no object — §3.7.1's construct steps return the object "
           "§3.8 created, and the body is what creates it here");
    if (s->ctor_other_realm) {
        s->ctor_other_realm = 0;
        s->ctor_proto = idl_create_other_realm_proto(ctx, s->hdr.this_val, s->result);
        if (!JS_IsObject(s->ctor_proto))
            DFAIL("Web IDL §3.8 step 3.3.2 names this interface's prototype in another realm, and the object the "
                  "constructor built wears a class several interfaces share, so the class does not name it. "
                  "Build a per-realm lookup of an interface prototype object by identifier and place it here");
    }
    if (!JS_IsObject(s->ctor_proto)) return;
    CHECK(JS_SetPrototype(ctx, s->result, s->ctor_proto) == 1,
          "a platform object the constructor just created refused §3.8 step 9's [[Prototype]] — it is a fresh "
          "ordinary object, so [[SetPrototypeOf]] cannot fail");
    JS_FreeValue(ctx, s->ctor_proto);
    s->ctor_proto = JS_UNDEFINED;
}

static int js_idl_args_step_inner(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSIdlArgsState *s = st;
    const IdlMember *m;
    JSValue *argv_vec = NULL;
    int r;

    DCHECK(s->hdr.arg >= 0 && s->hdr.arg < g_n, "an IDL member's step ran with no pool entry behind it");
    m = idl_member(s->hdr.arg);
    /* EVERY MEMBER IS NAMED, and this is what makes that true rather than hoped. A name is set by the one mint
       (idl_step_function / idl_step_constructor), so an unnamed member is one that was minted by a hand-written
       JS_NewCFunction2 instead — which is invisible until some diagnostic needs to say what the engine was
       inside and can only answer "(none)". Crashing here names the mint site to convert; a diagnostic that
       shrugs does not. */
    DCHECK(m->name != NULL, "an IDL member reached its step with no name — it was minted by a hand-written "
                            "JS_NewCFunction2 instead of idl_step_function/idl_step_constructor");

    /* A RESUME INSIDE THE EPILOGUE goes straight back to it: the member's own steps are finished and its
       arguments are converted, so neither the conversion loop nor the body may run again. */
    if (s->ce_after_body) return idl_ce_finish(ctx, s, cb_result, out_cb, out_argc);

    /* AN ABRUPT DELIVERY BELONGS TO WHICHEVER ALGORITHM DECLARED THAT IT CATCHES. The definition always
       declares catches_abrupt, because §4.13.6's epilogue below catches for every member — so a request that
       threw during an ARGUMENT CONVERSION, or inside a body that did NOT declare it, arrives here as
       JS_EXCEPTION with the throw still live, and this hands it straight back. This is routing and not a
       fallback: it picks which one implementation answers, and the shape it does not route (a conversion, which
       Web IDL propagates) has no other answer to give. Re-entering the conversion loop with it would run the
       page's getter a second time, which is the failure that turns a throwing `toString` into an infinite
       re-ask. */
    /* …AND THE §4.2.3 WALK IS ONE OF THE ALGORITHMS THAT DECLARED IT, WHICH IS WHY `s->tree` IS ASKED FIRST.
       HTML §8.1.4.4 "Calling scripts"'s run a classic script step 8's third bullet REPORTS an abrupt completion
       rather than rethrowing it — §4.12.1.1 "Processing model"'s "execute the script element" invokes it with
       `rethrow errors` false — and that same algorithm's step 6 then restores this document's currentScript. So
       an injected script's throw is the WALK's own value: re-raised here it would tear down the member that
       performed the insertion, `body.appendChild(s)` would throw whatever the injected program threw (a
       completion no browser produces), and §3.1.7's slot would keep the element for the rest of the session
       because the bracket's other half never ran. The drain below owns `in` on both arms, which is the same
       sentence this file already makes about the normal completion. */
    if (JS_IsException(cb_result) && (!s->tree || idl_tree_held(s)) && !(m->step && m->step->catches_abrupt))
        return JS_STEP_ABRUPT;

    /* THE DRAIN COMES FIRST ON EVERY RE-ENTRY, before the conversion loop or the body, because the steps the
       previous step recorded must finish before anything else this member does.
       AND THE COMPLETION GOES TO IT RATHER THAN INTO THE BIN. It was freed here, which was correct only while
       the walk could ask nothing: a re-entry then carried an answer to a question this member had asked and
       the walk had not, so there was nothing to deliver. Now that a post-connection step may park on the
       page's own code (§4.2.3 insert step 12), the value arriving on a re-entry the WALK caused is that
       program's completion, and freeing it would deliver JS_UNDEFINED to a machine standing on a request. The
       drain owns `in` from here, on both arms. */
    if (s->tree && idl_tree_held(s)) {
        r = idl_tree_drain_open(ctx, s, cb_result, out_cb, out_argc);
        if (r) return r;
        cb_result = JS_UNDEFINED;
    } else if (s->tree) {
        r = idl_tree_drain(ctx, s, cb_result, out_cb, out_argc);
        if (r) return r;
        if (s->tree_after_body) return idl_ce_finish(ctx, s, JS_UNDEFINED, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
    }

    if (s->hdr.stage == 0) {
        /* THIS MEMBER WAS CALLED, RECORDED BEFORE ANY STEP OF §3.6 RUNS. It is the ASK half of the split
           §AN-INVARIANT-OVER-A-GATED-OPERATION names, and it is raised HERE — above the two abrupt throws
           below and above the conversions — because the two stages this machine owns are BOTH rest points, so
           a call the page made can throw or PARK without the member's own algorithm beginning. A census taken
           at the member body therefore reports such a call identically to a call the page never wrote, and the
           two take opposite work.
           IT IS UNCONDITIONAL AND KEYS ON NOTHING, which is the whole of why it may live in this file. This
           machine hosts every declared member and cannot know which of them are doors worth counting; it hands
           over the member's own STAGE TABLE and solver/endpoint.c decides, against the pointer its two host
           edges declared themselves with. A test here for which member this is would be the second list
           §AN-AUDITOR-DERIVES-THE-RULE forbids, in the file least able to keep it current.
           NO ONE-TIME FLAG, AND THAT IS A PROPERTY OF THIS BLOCK RATHER THAN AN ASSUMPTION: its only exits are
           the two abrupt returns below, a park inside the conversion loop leaves the stage at 1 so a re-entry
           does not test true here, and a deep-fork copy re-enters at the stage it was copied holding. The
           seeding immediately below already relies on exactly that, and its own comment is the argument. */
        endpoint_edge_member_asked(m->step ? m->step->steps : NULL);
        /* THE RECORD SAYS "NOT YET ANSWERED" UNTIL STEPS 3-4 ANSWER IT, and this line is what makes that
           sentence true rather than merely intended. IDL_OVL_UNSEEDED was declared, described in its own
           comment as the state an assert would catch, and WRITTEN NOWHERE — so the whole block arrives from
           one js_mallocz and an unseeded `ovl_entry` read as 0, which IS IDL_OVL_SHORTER. The DCHECK in
           idl_first_optional_of could not fail on it: it compared the seeded-shorter answer with the
           never-seeded one and they are the same byte, which is §AN-ASSERT-WHOSE-TWO-SIDES-CANNOT-DISAGREE
           with a zeroed allocation supplying the agreement.
           IT IS NOT A HYPOTHETICAL GAP: the diff that added the field read step 15.3's optionality at step 5,
           ABOVE the seeding, and what made that visible was a caller still passing an argument count — a
           coincidence of vocabulary, not this assert. Had the vocabulary matched, step 5 would have counted
           the SHORTER entry's requirements for every call, silently, including the ones steps 3-4 leave
           standing on the longer one. So the window between here and the seeding is now a window the assert
           can SEE, and a read added into it fires instead of answering. */
        s->ovl_entry = IDL_OVL_UNSEEDED;
        /* A RECORD NOBODY OWNS. Every tree mutation happens inside a declared member's body and is drained
           before that member returns, so anything still waiting here was written by something that is not a
           declared member — a raw JS_CFUNC_DEF that mutates the tree. Its insertion steps would never run: an
           inserted <script> would not execute and a custom element would not upgrade, with nothing to show
           for it.
           THIS COMMENT SAID THAT WAS "the one shape this machine cannot reach", AND THERE WAS A SECOND ONE.
           An HTML §7.5.3 "Loading XML documents" load builds its tree through core/dom/node.h's `insert`, so
           every construct it placed was recorded — and a document LOAD is not a member, so the remedy this
           message states named no site at all for it: there was nothing to declare. It fired on every `.xhtml`
           document, script or no script, where the byte-identical `.html` one passed. The entries then sat in
           the chokepoint's scratch until the page called its first declared member, whose `take` below would
           have run a whole document's insertion and post-connection steps inside an unrelated call — which is
           what a release build, with this DCHECK compiled out, actually did.
           THE LOAD IS RULED OUT AT THE RECORD AND NOT HERE, by core/dom/element.c's tree_steps_can_run: the
           walk runs a node's steps in the NODE'S document's realm, and this engine installs that realm AFTER
           the parse, so a load's node has none and is not recorded. That is a fact about the node, which is
           what lets it survive a load resting between constructs while sibling flows run.
           AND THE CLAUSE THAT ENDED THIS PARAGRAPH — "a member is once again the only answer" — WAS WRONG
           TOO, WHICH IS THE THIRD TIME AND IS RECORDED RATHER THAN QUIETLY REPLACED. It is a next-diff clause
           naming a MECHANISM, which CLAUDE.md rates as the least reliable half of a crash: the SPEC reasoning
           above it was correct both times and the remedy was not, and a reader who reaches this comment has
           already decided to do the work, so a wrong one is not caught, it is EXECUTED. THE THIRD SHAPE IS A
           WRITE MADE ON HOST TIME: engine/host/test_forced.c's paint selftests borrowed the PRESENTED
           document's tree from plain C — appending a `<p>` for one paint and removing it again — and every
           test at the record is satisfied, because the node is connected and its document's realm was
           installed before any paint could be asked for at all. core/dom/element.c's tree_steps_can_run
           cannot refuse it: there is no fact about the NODE to refuse it by. What is missing is a MEMBER, and
           unlike the raw JS_CFUNC_DEF below there is no member to declare, because the mutation happened
           before any flow existed.
           SO THIS ONE MESSAGE STATED ONE REMEDY FOR TWO STATES THAT TAKE OPPOSITE WORK, which is the shape
           §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS names, and the remedy it stated was the one that fits the
           state it did NOT fire on. They are separated below, and the separator is solver/quantum.h's
           `quantum_slice_open` — this engine's one spelling of host time. It is named here as the thing that
           TELLS THE TWO APART and is deliberately NOT asked at the record: a gate on it would be choosing
           between a scheduled path and an unscheduled one, which is the fallback §C-stack bans, and this
           file's own measurement is that a predicate about whether the engine is executing is the one a
           reader spells wrongly. */
        DCHECK(!g_tree || !g_tree->recorded(),
               "a DOM mutation recorded tree steps outside any declared member. TWO STATES REACH THIS AND "
               "THEY TAKE OPPOSITE WORK, told apart by solver/quantum.h's quantum_slice_open. INSIDE A FLOW'S "
               "SLICE: a raw JS_CFUNC_DEF mutated the tree — DECLARE THAT MEMBER, so it converges on this "
               "machine, which is the only thing that drains them. ON HOST TIME, with no flow anywhere: there "
               "is no member to declare, and the write belongs in solver/dom_cow.h's dom_cow_append_baseline "
               "/ dom_cow_discard_baseline, which run none of DOM §4.2.3's steps for the same reason HTML "
               "§13.2.6 \"Tree construction\"'s own writes run none — a baseline write is part of the tree "
               "every flow starts from rather than a flow's mutation of it");
        /* WEB IDL §3.7 Interfaces' IMPLEMENTATION-CHECK, WHICH IS THE ONE ALGORITHM §3.7.7 Operations' and
         * §3.7.6 Attributes' opening steps both spell out — the security check and the receiver's brand, in
         * that order. It is asked HERE because here is where every declared member converges: see
         * idl_implementation_check for the algorithm, the order, and the two residuals.
         *
         * AND IT IS BEFORE §3.6 Overload resolution algorithm's ARITY TypeError AND BEFORE EVERY CONVERSION,
         * WHICH IS OBSERVABLE TWICE OVER. §3.7.7's try-list performs both refusals at its step 2.1.2 and only
         * reaches "compute the effective overload set" at 2.1.4 — so `setTimeout.call(crossOriginFrame)` with
         * NO arguments is a "SecurityError" and not "1 argument required, but only 0 present", and
         * `store.put.call({}, v, {valueOf(){…}})` throws before the page's `valueOf` runs rather than after. A
         * page reads both differences.
         *
         * A PROMISE-RETURNING MEMBER REJECTS RATHER THAN THROWS, and that needs no line here: the `Try` this
         * abrupt returns into is closed by js_idl_args_step above, whose last two steps turn any abrupt from a
         * promise-typed operation into %Promise.reject%. That is what a browser does with
         * `fetch.call(crossOriginFrame, "/")`, and it is why this check must be INSIDE the try rather than at
         * whatever minted the function.
         *
         * THE RESIDUAL IS THE PLAIN-C GETTER ON AN INTERFACE PROTOTYPE, AND IT IS NAMED HERE BECAUSE THIS IS
         * THE SITE IT WOULD REACH. idl_install_accessor takes an `IdlGetter` — a raw JS_CFUNC_getter_magic with
         * NO pool entry — so an attribute whose read runs none of the page's code never arrives at this
         * machine, and neither of §3.7's two steps is performed for it: not §3.5's "getter" security check and
         * not step 3's brand.
         * WHAT IS NOT COVERED IS NOW THE PROTOTYPE HALF ONLY. A plain getter installed as an own property of
         * the realm's [Global] object HAS both steps: idl_mint_plain_getter routes it through §3.7.6's own
         * opening steps, because there the TARGET settles that the member belongs to the realm's own [Global]
         * interface, with nothing for the member to state. WHICH interface that is is the REALM's answer and
         * not the target's — this parenthetical used to read `Window is this engine's only [Global] interface`
         * and that is retired, `DedicatedWorkerGlobalScope` being the second — so idl_attribute_this asserts it
         * at the read. On a PROTOTYPE the interface is the member's to declare and this machine is where it
         * would be asked, which is what leaves the shape standing.
         * WHAT IS NOT COVERED IS NOW THE PROTOTYPE ATTRIBUTE THAT STATES NO INTERFACE. This sentence stood here
         * saying that EVERY INTERFACE CONVERTED TO idl_this_iface LEAVES EXACTLY ITS ATTRIBUTE GETTERS BEHIND,
         * so each conversion ADDS members to this residual rather than retiring it — and it is rewritten rather
         * than deleted because the reasoning that produced it is what a reader re-derives: converting a
         * component's OPERATIONS really does leave its attributes where they were, since idl_this_iface is read
         * at a POOL ENTRY and an attribute has none. What that missed is that the step does not need the pool.
         * idl_install_accessor_this states the same predicate at the same DECLARATION and performs the same
         * step at idl_mint_plain_getter's own wrapper, so a getter converts too and the population here
         * SHRINKS. `git grep -l idl_install_accessor_this engine/host/browser` names the components whose
         * attributes have been converted; every plain getter still installed through idl_install_accessor is
         * what is left, and the derivation rather than a count is what stays true as they land.
         * AND THE CLAUSE THIS ONE REPLACES NAMED A MECHANISM THAT WAS THE WRONG ONE, WHICH IS RECORDED HERE
         * BECAUSE THE CLAUSE WAS A HYPOTHESIS AND THE READER WHO OBEYS ONE EXECUTES IT. It used to read that
         * what the next diff builds is a pool entry for a plain getter, since idl_mint_accessor takes a STEP id
         * and asks the pool for it, so there is no entry to route an IdlGetter through and one has to be minted
         * for it at idl_mint_plain_getter, the one place a plain getter is created. Its LOCATION was exactly
         * right and its MECHANISM was not: a pool entry is what §3.6 Overload resolution algorithm's argument
         * CONVERSION rides, and an attribute getter takes no arguments — so minting one for every plain getter
         * would turn a body that runs none of the page's code into a step machine to buy a test that needs only
         * a predicate and an identifier, which is the answer idl_args.h's own no-user-code block already
         * separates from the step-machine question in as many words. What it cost to obey is why the correction
         * is kept: the clause named a change to ~468 install sites where the step needed one declaration table,
         * and the clause's LOCATION is what made its MECHANISM look checked.
         * THE `length` NUMBER BELOW IS A CORRECTION FROM THAT SAME CLAUSE AND SURVIVES IT, because it is about
         * a SECTION and not about this tree.
         * THE `length` NUMBER IS A CORRECTION RECORDED AT THE SITE THAT MADE THE CLAIM. This sentence read
         * "HTML §7.2.2.4's `parent` and `length`", pairing two members under one section, and §7.2.2.4 holds
         * `top`, `opener`, `parent` and `frameElement` — `length`'s getter steps are stated in §7.2.2.2, whose
         * own summary box introduces it beside `window[index]`. It is written down HERE rather than only fixed
         * because the pairing had already been COPIED once, into core/indexeddb/idb_index_handle.c's twin of
         * this residual, by a reader repairing that twin's mechanism clause against this one: a wrong number
         * in a paragraph a second site is told to agree with propagates by exactly the route the agreement
         * was meant to close. Both sites now carry the section TITLE beside the number, which is what makes
         * the next mispairing visible to engine/citegen.mjs instead of only to whoever opens the standard.
         * HOW ITS ABSENCE SHOWS: `Object.getOwnPropertyDescriptor(IDBObjectStore.prototype, "name").get
         * .call({})` throws from the body's own test rather than from this one, and an unconverted prototype
         * attribute answers `desc.get.call(crossOriginWindowProxy)` out of the reading realm instead of
         * throwing "SecurityError". */
        /* Web IDL §3.7.1 Interface object's construct steps, step 2: "If NewTarget is undefined, then throw a
           TypeError." It precedes the overload resolution of steps 6-7, so no argument is converted first; the
           receiver slot of a JS_CFUNC_step_ctor call is NewTarget. Overridden constructor steps
           (idl_step_constructor_overridden) are not these steps and state their own. */
        if (m->constructs && JS_IsUndefined(s->hdr.this_val)) {
            JS_ThrowTypeError(ctx, "constructor %s requires 'new'", m->name ? m->name : "(unnamed member)");
            JS_FreeValue(ctx, cb_result);
            return JS_STEP_ABRUPT;
        }
        if (idl_implementation_check(ctx, m, s->hdr.this_val) < 0) {
            JS_FreeValue(ctx, cb_result);
            return JS_STEP_ABRUPT;
        }
        /* A NON-VARIADIC member's arguments ARE its declared ones: a position the IDL does not list is not
           part of the member, so there is nothing past `nargs` to convert, to store, or to hand the body. A
           VARIADIC one takes every argument the page passed, however many that is. */
        s->n = m->variadic ? s->hdr.argc
             : (s->hdr.argc < m->nargs ? s->hdr.argc : m->nargs);
        DCHECK(m->variadic || s->n <= m->nargs,
               "a non-variadic member is converting more positions than its declaration lists — the argument "
               "vector in this state's tail is sized from that same `nargs`, so there is nothing behind them");
        /* §3.6 STEPS 3-4, RUN ONCE FOR THE WHOLE CALL, BEFORE ANY VALUE IS LOOKED AT. "Initialize argcount to
           be min(maxarg, n)" and then "Remove from S all entries whose type list is not of length argcount" —
           a removal by ARGUMENT COUNT, which is a fact about the call and not about a position, so it is
           settled here and every position below reads the answer. Where it leaves ONE entry, step 8 never sets
           a distinguishing index and step 12 never runs: the seed IS the answer. Where it leaves both, the
           split row at `distinguishing` refines it from the page's value and this is the arm the parent
           keeps.
           A MEMBER WITH NO SPLIT HAS ONE ENTRY AND READS IDL_OVL_SHORTER, which is its own declaration —
           `idl_split_longer_survived` is false for a `split_at` of -1, so the seed says "the entry this member
           declares" rather than naming a second one that does not exist.
           IT IS HERE, AND NOT WHERE THE STAGE TURNS, BECAUSE STEP 5 IS BELOW IT AND READS IT. Step 5 is "If S
           is empty, then throw a TypeError", and S is exactly what step 4 has just filtered — so the subject
           of step 5 is the POST-REMOVAL set, and a step 5 performed first is asking about a set the removal
           had not yet produced. This engine did perform it in that order, and the read below aborted rather
           than answering, which is the §ORDER-and-NARROW-behavior-ARE-the-spec failure caught by an assert
           instead of by a wrong number.
           THE EMPTINESS TEST AND THE COUNT BELOW IT ARE THE SAME QUESTION, which is the bridge this file
           rested on and never stated. The effective overload set holds a tuple per ADMISSIBLE ARITY (§2.5.8),
           so the shortest tuple's length is the count the member requires — no entry being of length argcount,
           and argcount being below what the surviving entry requires, are ONE fact rather than two, and the
           check below decides step 5 by the second of them rather than by materialising S and looking. That
           is why it needs the entry at all, and therefore why it needs the removal to have run.
           Everything else stage 0 does between the two is argument BOOKKEEPING that neither step reads. */
        s->ovl_entry = idl_split_longer_survived(m, s->hdr.argc) ? IDL_OVL_LONGER : IDL_OVL_SHORTER;
        {
            /* §3.6 STEP 5: a call with fewer arguments than the member has REQUIRED ones is a TypeError, and
               it is thrown before any conversion runs. `new File()` built a File out of nothing; `new File([])`
               built one with the name "undefined". The count is the same `first_optional` the declaration
               already states, capped at what the IDL lists — a member that never declares an optional position
               requires every argument it declared, which is what the IDL means by writing them. */
            /* A VARIADIC ARGUMENT IS OPTIONAL — that is part of what the tail MEANS, so `el.remove()` and
               `el.append()` require nothing even though the member declares the tail's type. Stated here
               rather than per member: a variadic member that had to remember to say so is a member whose
               forgetting turns into a TypeError the spec does not have. */
            /* AND IT IS THE SURVIVING ENTRY'S COUNT, not the declaration's. §3.6 removes entries at steps 3-4
               and only then, at step 5, counts what the remaining one requires — so a call that reached past a
               length-differing split is measured against the LONGER entry, whose required positions run past
               the split even where the declaration made position 0 optional for the shorter one. */
            int declared = idl_declared_positions(m);
            int first_opt = idl_first_optional(m, s);
            int required = first_opt < declared ? first_opt : declared;
            if (s->hdr.argc < required) {
                JS_FreeValue(ctx, cb_result);
                JS_ThrowTypeError(ctx, "%d argument%s required, but only %d present",
                                  required, required == 1 ? "" : "s", s->hdr.argc);
                return JS_STEP_ABRUPT;
            }
        }
        /* A DECLARED DICTIONARY POSITION IS CONVERTED EVEN WHEN THE PAGE STOPPED SHORT OF IT, because its
           value is the IDL's `= {}` and not the page's — see idl_type_is_dictionary. Every position between
           is optional (a required one was already a TypeError above) and takes §3.6's absent path, so it
           reaches the body as the `undefined` it would have anyway; what changes is only that the dictionary
           behind them exists. A VARIADIC member may not declare one at all, which the conversion asserts. */
        /* …AND SO IS A POSITION WITH A DECLARED DEFAULT, for exactly the same reason and by §3.6's own step
           16, whose loop runs "While i is less than the number of arguments callable is declared to take"
           and whose 16.1 is "If callable's argument at index i is declared with a default value, then append
           to values that default value". That loop STARTS where the passed arguments ran out, so it is the
           clause about exactly this case — a member the page stopped short of still receives the IDL's value
           at every defaulted position behind it.
           THE SENTENCE QUOTED HERE BEFORE — "if the argument is optional and it has a default value, set the
           value to that default" — APPEARS NOWHERE IN WEB IDL, and it was attributed to a step 14.2 that is
           really "Let T be the type at index i in the type list of the remaining entry in S". A fabricated
           quotation is the one citation error that tells the reader NOT to open the spec, which is why it
           outlived every number beside it.
           IT WAS THE DICTIONARY CLAUSE ALONE, AND THE ONE EXISTING USER WAS SAVED BY ACCIDENT. IndexedDB
           §4.4's `transaction(storeNames, optional IDBTransactionMode mode = "readonly", optional
           IDBTransactionOptions options = {})` declares a default at position 1, and `db.transaction(["s"])`
           reached the body with argv[1] undefined — except that position 2 is a dictionary, so the clause
           above extended the count past 1 and the default was placed anyway. The body's own DCHECK
           (idl_number_of's, which says an `undefined` at a numeric position means no default was DECLARED)
           states the rule this now keeps: a
           member whose defaulted position has no dictionary behind it — Console §1.4.1's
           `time(optional DOMString label = "default")` — would have reached its body with nothing there. */
        if (!m->variadic) {
            for (r = s->n; r < m->nargs; r++)
                if (idl_type_is_dictionary(m->types[r]))
                    s->n = r + 1;
        }
        /* THE DEFAULT CLAUSE APPLIES TO A VARIADIC MEMBER TOO, and that is not symmetry for its own sake — a
           variadic member's DECLARED positions are the ones BEFORE the tail, and §3.6 step 16.1 reads a
           default for each of them exactly as it does for a member with no tail — it is 16.2, the "missing"
           arm, that asks "if callable's argument at index i is not variadic" and so stops at the tail.
           Console §1.4.2's
           `timeLog(optional DOMString label = "default", any... data)` is one: `console.timeLog()` passes
           nothing, so the count above is 0, and without this the body would be handed an EMPTY argument vector
           for a member whose IDL guarantees a label at position 0. The dictionary clause stays where it is
           because a variadic member may not declare one at all — the conversion asserts that a few lines on. */
        for (r = s->n; r < idl_declared_positions(m); r++)
            if (m->arg_dflts && m->arg_dflts[r].kind != IDL_DEFAULT_NONE)
                s->n = r + 1;
        s->result = JS_UNDEFINED;
        s->conv = m->variadic ? JS_NewArray(ctx) : JS_UNDEFINED;
        s->vstage = JS_UNDEFINED;
        for (r = 0; r < m->nargs; r++)
            idl_args_vec(s)[r] = JS_UNDEFINED;
        /* ONE BIT PER DECLARED POSITION, so a declaration wider than the word would silently drop the
           positions past it — and dropping one reports a MISSING argument as a given `undefined`, which is
           the exact confusion this field exists to end. Asserted rather than widened because the widening is
           a one-character edit the day a member needs it, and a silent wrong answer is not. */
        DCHECK(m->nargs <= (int)(sizeof(s->missing) * 8),
               "a member declares more argument positions than the §3.6 `missing` set has bits — every "
               "position past the last bit would read as GIVEN, so a call that omitted one would set the "
               "attribute or run the step that position guards; widen the field to a uint64_t");
        s->missing = 0;
        s->i = 0;
        s->tree = NULL;
        s->tree_after_body = 0;
        /* §4.13.6 STEP 1, and it is here rather than after the conversions because the conversions are the
           page's code: a `toString` that appends an element must have its reaction run at THIS member's
           boundary, not at whatever outer one happens to be on the stack. */
        custom_elements_queue_init(&s->ce);
        s->ce_after_body = 0;
        s->ce_threw = 0;
        s->ce_exc = JS_UNDEFINED;
        s->ctor_proto = JS_UNDEFINED;
        s->ctor_other_realm = 0;
        s->hdr.stage = 1;
    }

    while (s->i < s->n) {
        JSValueConst a = step_arg(&s->hdr, s->i);
        /* ONE STORE PER ARGUMENT, at the bottom of the loop. Every branch below writes the converted value
           into `slot` and falls through to `placed`, so the variadic append happens in exactly one place and
           cannot be forgotten by whichever branch is added next. */
        JSValue *slot = m->variadic ? &s->vstage : idl_arg_slot(m, s, s->i);
        /* A POSITION THE IDL DOES NOT LIST IS NOT CONVERTED. Repeating the last declared type instead was a
           catch-all with a real victim: addEventListener declares one DOMString, so the repeat converted its
           CALLBACK to a string and every listener registered was the string "function () {…}". A variadic
           member's tail is `any...` in every case here, which is exactly what not-listed already means. */
        /* THE DECLARED POSITION THIS ARGUMENT TAKES ITS TYPE FROM, and then the type — derived ONCE, because
           everything the declaration states PER POSITION is indexed by it and a second derivation is a second
           answer. A variadic tail REPEATS the member's last declared type, so what the declaration says about
           that position (its type, and for an IDL_TYPED_ARRAY the §3.2.26 step 1 `T` stated beside it) it says
           for every argument past the tail as well. -1 is a position past a NON-variadic member's declared
           arity: not part of the member at all, so nothing is converted and nothing is stated about it. */
        int ti = (s->i < m->nargs) ? s->i : (m->variadic ? m->nargs - 1 : -1);
        IdlArgType t = ti >= 0 ? m->types[ti] : IDL_ANY;
        /* §3.6 STEPS 3-4, WHICH RUN BEFORE ANY VALUE IS LOOKED AT: argcount is min(maxarg, args) and every
           entry of the effective overload set whose type list is not that long is REMOVED. The shape of that
           this platform declares is a position where one of two overloads ENDS (idl_type_is_length_split) — so
           a call reaching past that position has already deleted the shorter entry, and what is left is the
           longer one's own type at that index and the longer one's own OPTIONALITY at every index.
           BOTH HALVES ARE THE SAME FACT ABOUT THE CALL, which is why they are computed together and from
           `argc` rather than from `s->i`: the removal happens once, before the loop starts, and every position
           the loop then converts belongs to the entry that survived it. Written as a per-position test of one
           type it could only ever rewrite the split position itself, and the positions AFTER the split went on
           reading the shorter entry's optional index — see idl_overload_split_optional_from. */
        bool longer_survived = idl_ovl_entry(s) == IDL_OVL_LONGER;
        /* THE TYPE HALF IS ASKED ONLY WHERE THE TWO ENTRIES' TYPE LISTS DIFFER AT THE SPLIT, which is what the
           union type at that position IS. The two facts were one test while the only splits in the platform
           carried both — see idl_overload_length_split_at — and reading them as one would send a split
           declared by ARITY into idl_split_longer_type with a plain type it has no other arm for. The
           OPTIONALITY half below is unconditional, because step 15.3 reads it off the surviving entry however
           that entry was chosen. */
        bool step4_only_longer = longer_survived && m->split_at >= 0 && s->i == m->split_at &&
                                 idl_type_is_length_split(m->types[m->split_at]);
        int  first_opt = idl_first_optional(m, s);

        if (step4_only_longer) t = idl_split_longer_type(t);
        /* §3.6 STEP 15.2's "the type at index i in the type list of the REMAINING entry", AT A POSITION WHERE
           THE TWO ENTRIES DISAGREE. The entry was settled before this position was reached — seeded from the
           arity at stage 1, refined at `distinguishing` by the row that reads the value — so this collapses and
           asks nothing. It happens HERE, above every test below, because a type that is still a pair is a type
           no later guard can read correctly: the optional-undefined branch asks whether the position is a
           dictionary, the pass-through asks the concolic rule, and both of those are questions about the
           entry's own type rather than about the pair. */
        if (idl_type_is_entry_typed(t)) {
            DCHECK(s->i > m->distinguishing,
                   "a position whose type is §3.6's surviving entry's was converted at or before the "
                   "distinguishing argument index — idl_args_seal refuses such a declaration, so this call "
                   "reached the conversion loop with a member declared after the platform was sealed");
            switch (t) {
            case IDL_ULONG_OR_DICT_BY_ENTRY:
                t = longer_survived ? IDL_UNSIGNED_LONG : IDL_DICT;
                break;
            default:
                DFAIL("a declared type idl_type_is_entry_typed accepts named no per-entry pair here — the "
                      "predicate and this switch are the two halves of one statement, so a row added to one "
                      "and not the other has a position whose type the conversion cannot resolve");
                break;
            }
        }

        /* §3.6: an optional argument given `undefined` is ABSENT, so nothing is converted and the body sees
           undefined — which is what lets it tell "no base" from the base "undefined". A VARIADIC TAIL is not
           one of those positions (see idl_declared_positions): every value passed to a `T...` is converted.
           OPTIONALITY IS THE SURVIVING ENTRY'S, NOT THE DECLARATION'S. §3.6 step 15.3 reads it "at index i in
           the list of optionality values of the REMAINING entry", and the entry that made this position optional is
           exactly the one step 4 just removed — so `postMessage(m, undefined, [p])` converts the string
           "undefined" rather than treating the target origin as absent. */
        /* …AND IT IS NOT ABOUT A DICTIONARY WHOSE DECLARED DEFAULT *IS* THE DICTIONARY.
           `store.createObjectStore('s', undefined)` and `store.createObjectStore('s')` are the same call, and
           both are `options = {}` with every member at its declared default — so such a position falls through
           to the conversion below, which is what §3.2.17 says converting `undefined` to a dictionary produces.
           A UNION WHOSE DECLARED DEFAULT IS THE *OTHER* ARM IS THE CASE THAT GATE GOT WRONG, and it got it
           wrong for as long as no member in the platform wrote one. `optional (boolean or D) x = false` has a
           default that is NOT a dictionary, so §3.6 step 16.1 places the boolean `false` and §3.2.25 is never
           reached at all — where falling through to the conversion sends the position's `undefined` to
           §3.2.25 step 4's dictionary arm and builds an all-defaults D instead. Those are not two spellings of
           one answer: DOM §4.5's `importNode(node, optional (boolean or ImportNodeOptions) options = false)`
           reads `subtree` from the boolean and from `the negation of options["selfOnly"]`, whose own default is
           false — so the two arms answer FALSE and TRUE, and `document.importNode(n)` would have deep-copied
           the whole subtree where a browser copies one node.
           THE POPULATION IS ONE ARGUMENT POSITION AND THAT IS DERIVED RATHER THAN ASSERTED. A dictionary-arm
           union whose declared default is not the dictionary answers exactly once over the harvested corpus,
           and the shortest command that says so is
           `grep -rnoE 'Options\) [a-z]+ = f' --include=*.idl node_modules/@webref` — one hit, DOM's own, this
           member. Widened to every `optional (boolean or …)` position it answers TWO, the other being CSSOM
           VIEW §6's `scrollIntoView`, whose default IS `{}` and which therefore wants the old gate.
           AND THE MEMBER-LEVEL TWIN IS REAL AND IS NOT THIS CODE PATH, which is why the claim says ARGUMENT:
           Media Capture and Streams' `MediaStreamConstraints` declares `(boolean or MediaTrackConstraints)
           audio = false` as a DICTIONARY MEMBER, whose defaults are placed by §3.2.17's own member walk and not
           by §3.6 at all. The same shape, one level down, through code this condition never reaches.
           TWO SPELLING RULES DECIDE HOW THE COMMAND ABOVE IS WRITTEN AND EACH COST A RUN TO FIND. The corpus is
           scoped with `--include` rather than with a glob, because a wildcard written after a slash is the two
           characters -Wcomment refuses inside a block comment. And the pattern is the SHORT one because the
           citation auditor reads any quoted run of six or more words as a spec quotation and reports it against
           whichever standard the file vote places — a regex is punctuation the normaliser turns into words, so
           the natural spelling of this search is a fabricated quotation of whatever section stands above it.
           So the old
           gate was exact for every member it had and wrong for exactly the one that arrived — which is why
           this is keyed on whether a default was DECLARED and not on the type: the dictionary fall-through is
           §3.6's absent arm expressed as a conversion, and a position that states its own default is not in
           that arm. */
        /* THE BOUNDS TEST COMES FIRST AND THAT ORDER IS LOAD-BEARING, not style: `arg_dflts` is allocated with
           one entry per DECLARED position, so a variadic tail's `s->i` is past its end and the default test
           below would read off the allocation. `&&` is what keeps the read inside it. */
        if (!step4_only_longer && s->i < idl_declared_positions(m) && s->i >= first_opt && JS_IsUndefined(a) &&
            (!idl_type_is_dictionary(t) ||
             (m->arg_dflts != NULL && m->arg_dflts[s->i].kind != IDL_DEFAULT_NONE))) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            /* §3.6 STEP 15.4, BOTH ARMS — the guard reached here is that one, "If optionality is 'optional'
               and V is undefined". Its 15.4.1 gives an argument whose IDL writes `= …` THAT value, which is
               already an IDL value and is therefore placed rather than coerced; its 15.4.2 appends "the
               special value 'missing'" for a position with no declared default. Step 16.1 is the same
               placement for a position the page never reached — see idl_args.h's idl_arg_default.
               THIS IS THE ONE SITE THAT DECIDES "MISSING", so it is the one site that records it. The bit and
               the placed `undefined` are written together because they are the same statement made twice: the
               vector says what the body READS and the bit says which of §3.6's two kinds of entry that
               reading IS. A body asks the bit through idl_arg_given, never the argument count — see
               idl_args.h, and see the assertion at the body boundary that keeps the two agreeing. */
            {
                /* WHICH OF THE TWO ARMS THIS IS, asked ONCE. The placement and the bit are both answers to it,
                   and deriving the bit a second way — from the placed value being `undefined` — would agree
                   today only because no IdlDictDefault produces one, which is a property of that enum and not
                   of this rule. */
                bool has_default = m->arg_dflts != NULL && m->arg_dflts[s->i].kind != IDL_DEFAULT_NONE;

                *slot = has_default ? idl_default_of(ctx, m->arg_dflts[s->i].kind, m->arg_dflts[s->i].str)
                                    : JS_UNDEFINED;                        /* 15.4.1 / 15.4.2 */
                if (JS_IsException(*slot)) { *slot = JS_UNDEFINED; return JS_STEP_ABRUPT; }
                if (!has_default) s->missing |= (uint32_t)1 << s->i;        /* 15.4.2's "missing" */
                DCHECK(has_default || JS_IsUndefined(*slot),
                       "§3.6 step 15.4.2 appended the special value \"missing\" and this machine placed "
                       "something other than the `undefined` that stands in for it — idl_arg_given reads the "
                       "recorded bit and every body reads the vector, so the two would disagree about whether "
                       "the page gave this argument");
            }
            goto placed;
        }

        /* §3.2.15 over unknown input, at the position (idl_interface_unknown), the ask naming it. */
        if ((t == IDL_INTERFACE || t == IDL_INTERFACE_NULLABLE) && concolic_is(a)) {
            JSValue placed = JS_UNDEFINED;
            char subj[32];

            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            snprintf(s->dw.ask, sizeof s->dw.ask, "Web IDL §3.2.15 Interface types over argument %d of %s",
                     s->i + 1, m->name);
            snprintf(subj, sizeof subj, "argument %d", s->i + 1);
            r = idl_interface_unknown(ctx, &s->hdr, t == IDL_INTERFACE_NULLABLE, a, s->dw.ask, subj, &placed);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
            *slot = placed;
            goto placed;
        }
        /* §3.2.20's NULLABLE RULE over the two interface-valued types: null AND undefined are the IDL null, and
           what survives takes the un-nullable type's own conversion — which is why this collapses the TYPE
           here rather than adding a null arm to each of those conversions below. It is resolved BEFORE the
           unknown-external-input pass-through, so a concolic still reaches §3.2.15's brand test and is refused
           there: a value that is not a platform object is a TypeError however it was declared. */
        if (t == IDL_INTERFACE_NULLABLE || t == IDL_SEQUENCE_INTERFACE_NULLABLE) {
            if (JS_IsNull(a) || JS_IsUndefined(a)) {
                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                *slot = JS_NULL;
                goto placed;
            }
            t = (t == IDL_INTERFACE_NULLABLE) ? IDL_INTERFACE : IDL_SEQUENCE_INTERFACE;
        }

        /* UNKNOWN EXTERNAL INPUT CROSSES AS ITSELF, whatever the declared type says.
           An IDL conversion is a BOUNDARY, not an ECMAScript operator: nothing observes its result except the
           component behind it, and every one of those bodies owes an arm for the unknown that asks it for what it
           needs (concolic_shape_c for the bytes a Text node carries, the attribute's concolic value for a value parked
           in the DOM, a derivation over the operand for a result the page observes). A body without that arm
           reaches js_force_tostring's assertion, which names the body's own file:line. Converting here would do the one thing that must never happen — hand ToString a
           concolic, which the C boundary asserts against because opacity has to SURVIVE a coercion or the value
           stops forking control flow and stops being solvable at a sink. This is the same answer JSON.stringify
           gives an opaque field: yield the opaque itself, never a de-tainting placeholder.
           WHICH TYPES THOSE ARE IS NOT SPELLED OUT HERE ANY MORE, and that is the whole of this hunk: the list
           was written twice, as this condition's `t != …` chain and as the assert below, and the two disagreed
           about three types for as long as both existed. idl_args.h states it ONCE and both read it — a
           dictionary and an interface brand ask the value nothing this pass-through has to answer for (see
           IDL_CONCOLIC_UNASKED), and a union whose ARM is a test of the value is neither crossed nor picked
           but FORKED at its own resolution site (IDL_CONCOLIC_FORKS). */
        if (idl_concolic_rule(t) == IDL_CONCOLIC_CROSSES && concolic_is(a)) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            *slot = JS_DupValue(ctx, a);
            goto placed;
        }
        /* A numeric conversion places what it derives from unknown input (IDL_CONCOLIC_DERIVES). The answer
           is released before the ask, since the sibling's snapshot is taken at the fork's return; the ask
           names the position and the member, as the enumeration arm's does. */
        if (idl_concolic_rule(t) == IDL_CONCOLIC_DERIVES && concolic_is(a)) {
            JSValue num = JS_UNDEFINED;

            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            snprintf(s->dw.ask, sizeof s->dw.ask, "%s, argument %d of %s", idl_numeric_op(
                     idl_numeric_nullable_inner(t) != IDL_ANY ? idl_numeric_nullable_inner(t) : t), s->i + 1,
                     m->name);
            r = idl_numeric_unknown(ctx, &s->hdr, t, a, s->dw.ask, &num);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
            *slot = num;
            goto placed;
        }

        /* §3.2.25 Union types OVER THE THREE UNIONS WHOSE ARM IS A RUNTIME TYPE TEST ON THE VALUE ITSELF, and
           they are HERE — below the pass-through — for the reason every other union in this function is, which
           they were the only three not to obey. The rule this whole block states is that unknown external input
           reaches no coercion and answers no question about what it IS; §3.2.25 decides a union arm by asking
           exactly such questions ("If V is an Object …", "If IsCallable(V) is true, then: If types includes a
           callback function type, then return the result of converting V to that callback function type"), and
           asking one of a concolic is a CONTROL-FLOW decision over unknown input, which §@S forbids.
           IT ANSWERED, AND IT ANSWERED THE WRONG WAY. A concolic is an object carrying a [[Call]] —
           solver/concolic.c installs one so `document.cookie.indexOf("role=admin")` yields another unknown
           instead of throwing "not a function" and taking the rest of the program with it — so IsCallable over
           EVERY unknown external input is true, and `(DOMString or Function)` took the callback arm for all of
           them. HTML §8.7 Timers makes the OTHER arm a code-execution sink (its task substeps: "If handler is a
           Function, then invoke handler … Otherwise: … Assert: handler is a string … Let script be the result
           of creating a classic script given handler … Run the classic script script"), so
           `setTimeout(location.hash, 1)` was routed to the callback arm and announced to nobody: measured on
           this artifact, an eval sink over the same source fired a verified PoC and the string timer over it
           produced no @S entry at all. Nothing crashed, because taking a real arm of a real union is not a
           broken invariant — it is the collapse this pass-through exists to prevent, arriving three types
           early.
           WHAT A CONCOLIC DOES NOW is cross as itself, exactly as it does at every other declared type, and the
           BODY decides — which is the only place that can, because which arm of a union unknown input belongs
           to is a fact about the member's algorithm and not about the value.
           §3.2.26 is Buffer source types; the citation on the `(object or DOMString)` clause below said so and
           was wrong. The clause it is about is this one. */
        /* BEFORE THE ARMS AND NOT AFTER THEM, because each `if` below OVERWRITES `t` with the arm it chose:
           asked afterwards this would read IDL_ANY or IDL_DOMSTRING and pass for exactly the value it exists to
           catch. It is not a tautology about the current order — it is that order's invariant, stated where a
           later move of these blocks back above the pass-through, or a `goto` that reaches them around it,
           makes it fire instead of silently answering a union arm for an unknown.
           IT ASKS THE RULE AND NOT `!concolic_is(a)`, AND THE DIFFERENCE IS EVERY MEMBER THAT TAKES AN `any`.
           Written as "no concolic reaches this line at all" it was a claim the pass-through above never made:
           that condition deliberately leaves three types uncrossed, so the assert fired on the FIRST unknown
           handed to an `any` position (Indexed Database §4.5 The IDBObjectStore interface declares
           `IDBRequest put(any value, optional any key)`, so one `store.put(location.hash, 1)` reaches it) —
           and it named a union arm that
           value had not reached and could not reach, since every arm below is a type whose rule is CROSSES.
           A false @WHY is the stale-DFAIL failure mode with an abort behind it: authoritative, reproducible,
           and about a program that was working. IDL_CONCOLIC_FORKS is likewise not caught here, because its
           arm is asked further down at the site that acts on it, where the value it forks over still exists. */
        DCHECK(!concolic_is(a) || idl_concolic_rule(t) != IDL_CONCOLIC_CROSSES,
               "unknown external input reached a §3.2.25 union arm that is decided by a runtime type test — the "
               "pass-through above is what stops that, so a concolic here means the arm is about to be chosen "
               "from what the SOLVER's value class is rather than from what the page's value is, which is how "
               "`(DOMString or Function)` sent every unknown down the callback arm and left HTML §8.7's string "
               "handler with no @S detection at all");
        if (t == IDL_STRING_UNLESS_CALLABLE)
            t = JS_IsFunction(ctx, a) ? IDL_ANY : IDL_DOMSTRING;   /* the union's own rule */
        if (t == IDL_STRING_UNLESS_IFACE) {
            DCHECK(idl_arg_iface_stated(m, ti),
                   "a member declared an interface-or-string union with no interface to brand against — the "
                   "interface is half of what that type states, and it is stated by idl_iface_brand for one a "
                   "class names exactly or by idl_arg_iface for one it does not");
            /* THE ARM IS §3.2.15's OWN TEST, so it is the SAME resolution the throwing arms below make and not
               a bare class comparison: a declaration that narrowed its interface past a class (`(HTMLElement
               or DOMString)`) would otherwise take the object arm for every Node and the narrowing would be a
               statement two arms of one file disagreed about. */
            t = idl_arg_implements(ctx, m, ti, a) ? IDL_ANY : IDL_DOMSTRING;
        }
        /* §3.6 step 12 at the arity where both entries of an `(I or USVString)` split stand: step 12.4 keeps the
           longer entry for a platform object implementing I, and step 12.15 the USVString entry for every other
           value (a callable too, since neither entry declares a callback or object type). The entry settled here
           is the one whose optionality the positions behind this one read. */
        if (t == IDL_INTERFACE_OR_USVSTRING) {
            DCHECK(!step4_only_longer,
                   "§3.6 steps 3-4 chose the LONGER entry and the position still carries the split type — the "
                   "rewrite at the top of this loop is what performs that choice, so the two have come apart");
            DCHECK(idl_arg_iface_stated(m, ti),
                   "a member declared an interface-or-USVString overload split with no interface to brand "
                   "against — the interface is the longer entry's type, stated by idl_iface_brand");
            s->ovl_entry = idl_arg_implements(ctx, m, ti, a) ? IDL_OVL_LONGER : IDL_OVL_SHORTER;
            t = s->ovl_entry == IDL_OVL_LONGER ? IDL_INTERFACE : IDL_USVSTRING;
        }
        /* §3.2.25 over `(double or T)` — the row above's interface clause with the OTHER arm, so it is the
           same §3.2.15 resolution and for the same reason. Everything the union does NOT name is what makes
           the rest of §3.2.25 skippable here: no dictionary, no sequence, no record, no callback and no string
           type, so a value that is not a platform object implementing T falls past every Object clause to
           "If types includes a numeric type, then return the result of converting V to that numeric type" —
           which is the restricted `double` the numeric arm below converts, ToNumber included, so `equals({})`
           is §3.2.7's TypeError for a NaN rather than an argument silently read as an object. */
        if (t == IDL_DOUBLE_UNLESS_IFACE) {
            DCHECK(idl_arg_iface_stated(m, ti),
                   "a member declared an interface-or-double union with no interface to brand against — the "
                   "interface is half of what that type states, and it is stated by idl_iface_brand for one a "
                   "class names exactly or by idl_arg_iface for one it does not");
            t = idl_arg_implements(ctx, m, ti, a) ? IDL_ANY : IDL_DOUBLE;
        }
        /* §3.2.25 over `(object or DOMString)`, read in the union algorithm's own ORDER — which is the whole
           of the difference between this and IDL_STRING_OR_DICT. The union names no nullable and no dictionary
           type, so `null` never reaches an object arm: it falls past every Object clause to the string one and
           becomes the four characters "null". Reading it as `an object is the object, everything else is a
           string` agrees on every ordinary case and is the same sentence; it is written as one clause because
           that is what §3.2.25 leaves once the arms are named. */
        if (t == IDL_STRING_UNLESS_OBJECT)
            t = JS_IsObject(a) ? IDL_ANY : IDL_DOMSTRING;

        /* §3.2.25 over `(DOMString or D)`, in the union algorithm's own ORDER: null and undefined take the
           dictionary arm (step 4 "If V is null or undefined"), any Object takes it (step 11 "If V is an
           Object", whose 11.4 names the dictionary — step 10's callback clause names no entry, since these
           unions declare no callback type), and everything else falls through to step 15 "If types includes a
           string type, then return the result of converting V to that type".
           THE TWO NUMBERS HERE WERE 10 AND 12 AND BOTH WERE WRONG. Step 10 is "If IsCallable(V) is true" and
           step 12 is "If V is a Boolean" — each clause was cited as a neighbour that does something else, in
           the file that exists so this conversion is stated once, and the same pair stood in the declaration
           this site resolves. §3.2.25's steps 4 through 14 each hold a nested list, so a flat item count of
           that algorithm drifts from step 4 onward; the fix is counting it once with list depth tracked.
           AND FOR UNKNOWN EXTERNAL INPUT THE ARM IS FORKED RATHER THAN TESTED, which is why this block is no
           longer below the pass-through by accident of ordering but by a rule idl_args.h states. A concolic
           wears an ordinary Object — solver/concolic.c gives it one so a method on an unknown yields another
           unknown instead of throwing "not a function" — so `JS_IsObject` is TRUE over EVERY unknown, for a
           reason that is a fact about this engine's value class and not about the page's value. Crossing did
           not avoid that decision, it MOVED it: the placed concolic then failed the `JS_IsString` every body
           of this type asks, and the dictionary arm was taken anyway with nothing anywhere saying an arm had
           been chosen. It is the collapse `(dictionary or boolean)` had one type over, in the last union of
           this platform that still tested rather than asked.
           WHY IT MAY NOT SIMPLY CROSS, unlike `(DOMString or Function)` and the other two unions above: those
           place the value ITSELF on either arm, so one placement serves both and the body's own algorithm
           still decides. Step 11.4 runs §3.2.17's member WALK and step 15 runs none, so here the two arms
           differ in what the conversion PERFORMS and no single placed value is on both.
           Outcome 0 is the dictionary arm, per step_fork_run's rule that outcome 0 is the ordinary
           completion — which is the arm §3.2.25 gave the Object an unknown is represented BY, so the string
           world is the one the fork ADDS.
           `real` IS THE MACHINE'S SECOND DECLARATION and this machine can compute it: it is which arm this
           operation reaches when run on the operand's own EXAMPLE, and an example is a value this engine
           COMPUTED by running the real operators on real operands, so §3.2.25 over it is decided here rather
           than guessed. An unknown carrying no example states JS_OUTCOME_REAL_UNSTATED, which is a positive
           statement and not a fallback — both arms still run and neither is marked forced.
           IT IS ASKED ONLY WHILE NO WALK IS IN FLIGHT, for the reason the (dictionary or boolean) site below
           gives at length: the ask RELEASES this machine's outstanding request answer, so re-asking it on a
           RESUME would destroy the answer a parked member read is waiting for. On the dictionary arm the walk
           is what parks, so `started` says the arm is already behind us and the test below re-derives it —
           `JS_IsObject` of a concolic is the dictionary arm, which is outcome 0, so the two agree. On the
           string arm nothing parks: the value is PLACED and this position is done. */
        if (t == IDL_STRING_OR_DICT) {
            DCHECK(m->dict_n > 0, "a `(DOMString or D)` argument was declared with no dictionary members — the "
                                  "dictionary is half of what that type states");
            if (concolic_is(a) && !s->dw.started) {
                JSValue ex = concolic_example(ctx, a);
                int arm = 0, real;

                DCHECK(idl_concolic_rule(t) == IDL_CONCOLIC_FORKS,
                       "this conversion forked §3.2.25's arm for a type idl_args.h does not declare as one it "
                       "forks — the SITE and the rule are the two halves of one statement, and a type that "
                       "loses its FORKS rule while this ask stands would fork an arm the pass-through above "
                       "had already crossed the value at");
                DCHECK(!JS_IsObject(ex),
                       "a `(DOMString or D)` argument's unknown carries an OBJECT as its concrete example — an "
                       "example is the value this engine COMPUTED, so it is a primitive, and §3.2.25 over an "
                       "object one would name the dictionary arm from a value no run ever produced");
                /* Step 4 and step 11 are one arm here: the example is what the page's value WAS on this
                   flow's own reading, so null takes the dictionary exactly as a real null does. */
                real = JS_IsUndefined(ex) ? JS_OUTCOME_REAL_UNSTATED : (JS_IsNull(ex) ? 0 : 1);
                JS_FreeValue(ctx, ex);
                /* `cb_result` is this machine's outstanding answer and step_fork_run takes no `in` to hand it
                   to, so it is released HERE — the sibling's snapshot is taken at this return and nothing of
                   the caller's may be live across it. */
                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                r = step_fork_run(ctx, &s->hdr, a, "§3.2.25 (DOMString or dictionary) arm", 2, real, &arm);
                if (r) return r;
                if (arm != 0) {
                    /* STEP 15'S ARM FOR AN UNKNOWN: §3.2.10 DOMString's conversion is one this boundary does
                       not perform on unknown external input (idl_concolic_rule answers CROSSES for it), so
                       the value is PLACED as itself and the body reads its bytes through the shape and the
                       example, exactly as it does at a plain DOMString position. Rewriting `t` to
                       IDL_DOMSTRING instead would hand ToString a concolic below, which the C boundary
                       asserts against. */
                    JS_FreeValue(ctx, *slot);
                    *slot = JS_DupValue(ctx, a);
                    goto placed;
                }
                t = IDL_DICT;
            } else {
                t = (JS_IsObject(a) || JS_IsNull(a) || JS_IsUndefined(a)) ? IDL_DICT : IDL_DOMSTRING;
            }
        }
        /* §3.6 STEP 12 over the two entries step 4 left, and it reaches here only at the arity where BOTH
           survive — the longer one was already taken above. The clause order is the same one the union arm
           above follows and for the same reason: null and undefined name the entry declaring a dictionary at
           this index, so does ANY Object, and every remaining value reaches the string clause. It is likewise
           resolved AFTER the concolic pass-through, since unknown external input IS an object and asking the
           overload first would read `targetOrigin` off an attacker's value. */
        if (t == IDL_USVSTRING_OR_DICT) {
            DCHECK(m->dict_n > 0, "a member declared an overload splitting at a dictionary argument with no "
                                  "dictionary members — the dictionary is half of what that type states");
            /* AND FOR UNKNOWN EXTERNAL INPUT THE ENTRY IS FORKED RATHER THAN TESTED, for the reason the union
               one block up is: step 12.11 names the dictionary entry for ANY Object, a concolic wears an
               ordinary Object, and the entry was therefore chosen from what the SOLVER's value class is rather
               than from what the page's value is. Crossing did not avoid that choice, it MOVED it — the placed
               concolic then failed the `JS_IsString` the body asks and the dictionary arm was taken anyway,
               with nothing anywhere saying an entry had been chosen.
               THIS BLOCK IS REACHED ONLY AT THE ARITY WHERE STEP 4 REMOVED NEITHER ENTRY: where the longer one
               survived, `step4_only_longer` above already rewrote this position to its USVString, whose rule is
               CROSSES, so the unknown passed straight through and this fork is not asked about a question the
               argument count has already answered.
               Outcome 0 is the dictionary entry, per step_fork_run's rule that outcome 0 is the ordinary
               completion — which is the entry step 12.11 gives the Object an unknown is represented BY, so the
               USVString world is the one the fork ADDS. `real` is §3.6 step 12 run on the operand's own EXAMPLE, which this machine can compute
               because an example is a value this engine COMPUTED by running the real operators on real
               operands: an example that is null takes step 12.3's dictionary clause exactly as a real null
               does, and every other example is a primitive no clause between 12.4 and 12.14 names, so it
               reaches step 12.15's string entry. An unknown carrying NO example states
               JS_OUTCOME_REAL_UNSTATED — the same convention the union above uses, and a positive statement
               rather than a fallback, since both worlds still run and neither is marked forced.
               IT IS ASKED ONLY WHILE NO WALK IS IN FLIGHT, for the reason the union above gives at length: the
               ask RELEASES this machine's outstanding request answer, so re-asking it on a RESUME would
               destroy the answer a parked member read is waiting for. On the dictionary entry the walk is what
               parks, so `started` says the entry is already behind us and the test below re-derives it —
               `JS_IsObject` of a concolic is the dictionary, which is outcome 0, so the two agree. On the
               USVString entry nothing parks: the value is PLACED and this position is done. */
            if (concolic_is(a) && !s->dw.started) {
                JSValue ex = concolic_example(ctx, a);
                int arm = 0, real;

                DCHECK(idl_concolic_rule(t) == IDL_CONCOLIC_FORKS,
                       "this conversion forked §3.6's surviving overload entry for a type idl_args.h does not "
                       "declare as one it forks — the SITE and the rule are the two halves of one statement, "
                       "and a type that loses its FORKS rule while this ask stands would fork an entry the "
                       "pass-through above had already crossed the value at");
                DCHECK(!JS_IsObject(ex),
                       "a `(USVString, dictionary)` overload split's unknown carries an OBJECT as its concrete "
                       "example — an example is the value this engine COMPUTED, so it is a primitive, and "
                       "§3.6 step 12 over an object one would name the dictionary entry from a value no run "
                       "ever produced");
                real = JS_IsUndefined(ex) ? JS_OUTCOME_REAL_UNSTATED : (JS_IsNull(ex) ? 0 : 1);
                JS_FreeValue(ctx, ex);
                /* `cb_result` is this machine's outstanding answer and step_fork_run takes no `in` to hand it
                   to, so it is released HERE — the sibling's snapshot is taken at this return and nothing of
                   the caller's may be live across it. */
                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                r = step_fork_run(ctx, &s->hdr, a, "§3.6 (USVString, dictionary) overload entry", 2, real,
                                  &arm);
                if (r) return r;
                if (arm != 0) {
                    /* STEP 12.15'S ENTRY FOR AN UNKNOWN: §3.2.12 USVString's scalar value conversion is one
                       this boundary does not perform on unknown external input (idl_concolic_rule answers
                       CROSSES for it), so the value is PLACED as itself and the body reads its bytes through
                       the shape and the example, exactly as it does at a plain USVString position. Rewriting
                       `t` to IDL_USVSTRING instead would hand ToString a concolic below, which the C boundary
                       asserts against. A CONCOLIC IN THE SLOT THEREFORE MEANS THIS ENTRY AND NOTHING ELSE:
                       the dictionary entry builds an engine object, so a body reads the entry back off the
                       converted value with `JS_IsString(v) || concolic_is(v)` rather than with `JS_IsString`
                       alone, which a concolic fails by construction. */
                    JS_FreeValue(ctx, *slot);
                    *slot = JS_DupValue(ctx, a);
                    goto placed;
                }
                t = IDL_DICT;
            } else {
                t = (JS_IsObject(a) || JS_IsNull(a) || JS_IsUndefined(a)) ? IDL_DICT : IDL_USVSTRING;
            }
        }
        /* §3.6 AT THE ARITY WHERE ONLY THE DICTIONARY ENTRY IS LEFT, and there is no step 12 to run: the row
           above needs one because BOTH its entries are still standing at arity 2, while this one's three
           entries have lengths 0, 1 and 2 and steps 3-4 therefore leave exactly one at every arity (see
           IDL_UNRESTRICTED_DOUBLE_OR_DICT). Reaching here means the longer entry was removed, so the surviving
           entry declares a dictionary at this position and §3.2.17 converts whatever the page passed —
           including `el.scrollTo(0)`, whose 0 is not undefined, null or an Object and is therefore a
           TypeError from the type rather than an x coordinate. */
        if (t == IDL_UNRESTRICTED_DOUBLE_OR_DICT) {
            DCHECK(m->dict_n > 0, "a member declared a number-or-dictionary overload split with no dictionary "
                                  "members — the dictionary is half of what that type states");
            DCHECK(!step4_only_longer,
                   "§3.6 steps 3-4 chose the LONGER entry and the position still carries the split type — the "
                   "rewrite at the top of this loop is what performs that choice, so the two have come apart");
            t = IDL_DICT;
        }
        /* THE SAME ARITY-ONLY RESOLUTION FOR THE ROW WHOSE LONGER ENTRY DECLARES A USVString — Cookie Store
           API §3.3's `set`, whose two entries have lengths 1 and 2 with every argument REQUIRED, so steps 3-4
           leave exactly one at every arity and there is no step 12 to run. Reaching here means the longer entry
           was removed, so the surviving entry declares a dictionary at this position and §3.2.17 converts
           whatever the page passed — including `cookieStore.set("x")`, whose String is not Undefined, Null or
           an Object and is therefore step 1's TypeError rather than a cookie name. */
        if (t == IDL_USVSTRING_OR_DICT_BY_ARITY) {
            DCHECK(m->dict_n > 0, "a member declared a string-or-dictionary overload split resolved by ARITY "
                                  "with no dictionary members — the dictionary is half of what that type "
                                  "states");
            DCHECK(!step4_only_longer,
                   "§3.6 steps 3-4 chose the LONGER entry and the position still carries the split type — the "
                   "rewrite at the top of this loop is what performs that choice, so the two have come apart");
            t = IDL_DICT;
        }
        /* THE SAME ARITY-ONLY RESOLUTION FOR THE ROW WHOSE DICTIONARY IS ON THE **LONGER** ENTRY, so what is
           left when the longer one is gone is the shorter entry's CALLBACK rather than a dictionary — see
           IDL_CALLBACK_OR_DICT. Reaching here means step 4 removed the longer entry, and §3.2.19's conversion is
           then a brand check: a callable crosses as itself and anything else is the TypeError Web Locks API
           §3.2.1's caller sees as a rejected promise. */
        if (t == IDL_CALLBACK_OR_DICT) {
            DCHECK(m->dict_n > 0, "a member declared a callback-or-dictionary overload split with no dictionary "
                                  "members — the dictionary is the LONGER entry's half of what that type states");
            DCHECK(!step4_only_longer,
                   "§3.6 steps 3-4 chose the LONGER entry and the position still carries the split type — the "
                   "rewrite at the top of this loop is what performs that choice, so the two have come apart");
            t = IDL_CALLBACK;
        }
        /* The same arity-only resolution for an interface on the shorter entry: step 4 removed the longer
           entry, so this position is the File the shorter entry declares and §3.2.15's brand test below. */
        if (t == IDL_INTERFACE_OR_DOMSTRING_BY_ARITY) {
            DCHECK(!step4_only_longer,
                   "§3.6 steps 3-4 chose the LONGER entry and the position still carries the split type — the "
                   "rewrite at the top of this loop is what performs that choice, so the two have come apart");
            t = IDL_INTERFACE;
        }

        /* §3.2.25 over a `(F or sequence<E>)` union for unknown external input, which is not asked for
           @@iterator (that would read a property off an attacker's value and answer from the solver's carrier):
           idl_union_seq_unknown forks its arms over the type facet. */
        if (concolic_is(a) && idl_union_seq_decl(t)) {
            JSValue v = JS_UNDEFINED;
            char subj[160];

            DCHECK(idl_concolic_rule(t) == IDL_CONCOLIC_FORKS,
                   "this conversion forked §3.2.25's arm for a type idl_args.h does not declare as one it "
                   "forks — the site and the rule are the two halves of one statement");
            snprintf(subj, sizeof subj, "argument %d of %s", s->i + 1, m->name);
            r = idl_union_seq_unknown(ctx, &s->hdr, &s->dw.lvl, &s->dw.lvl.uni_phase, a, idl_union_seq_decl(t),
                                      s->dw.ask, sizeof s->dw.ask, subj, &cb_result, &v, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            JS_FreeValue(ctx, *slot);
            *slot = v;
            goto placed;
        }

        /* §3.2.25 over `(DOMString or sequence<DOMString>)`, whose arm is decided by a READ of the page's value
           and is therefore the only union here that can park. Step 2 first — the nullable spelling makes null
           and undefined the IDL null before anything is looked at — and then the arm, which for everything but
           an Object with a callable @@iterator is step 15's string. THE NUMBER HERE WAS 16, WHICH IS "If types
           includes a numeric type and bigint, then return the result of converting V to either that numeric
           type or bigint" — a clause this union names no entry for. Its sibling copy in
           this file (idl_union_seq_arm's own banner) had step 11.2 against "the flat clause below it" and was
           right; two statements of one sentence are diffed against each other before either is diffed against
           the spec. */
        if (t == IDL_DOMSTRING_OR_SEQUENCE || t == IDL_DOMSTRING_OR_SEQUENCE_NULLABLE) {
            if (t == IDL_DOMSTRING_OR_SEQUENCE_NULLABLE && (JS_IsNull(a) || JS_IsUndefined(a))) {
                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                *slot = JS_NULL;
                goto placed;
            }
            r = idl_union_seq_arm(ctx, &s->hdr, &s->dw.lvl, &s->dw.lvl.uni_phase, a, &cb_result, &t,
                                  IDL_SEQUENCE_DOMSTRING, IDL_DOMSTRING, out_cb, out_argc);
            if (r > 0) return r;   /* parked ON THE ARM's read; the resume finds the arm already chosen */
            if (r < 0) return JS_STEP_ABRUPT;
        }

        /* §3.2.25 over `(double or sequence<double>)` — the same step 11.2 read, the same park, two other arms. */
        if (t == IDL_DOUBLE_OR_SEQUENCE) {
            r = idl_union_seq_arm(ctx, &s->hdr, &s->dw.lvl, &s->dw.lvl.uni_phase, a, &cb_result, &t,
                                  IDL_SEQUENCE_DOUBLE, IDL_DOUBLE, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
        }

        /* §3.2.25 over `(unsigned long or sequence<unsigned long>)` — the same step 11.2 read as the two unions
           above, two other arms. The numeric arm is §3.2.6 "unsigned long" and NOT §3.2.7 `double`, which is the
           whole reason this row exists rather than being spelled as the one above: §3.2.6 has no refusal in it,
           so `set("di", Infinity)` is 0 where a restricted `double` throws. */
        if (t == IDL_UNSIGNED_LONG_OR_SEQUENCE) {
            r = idl_union_seq_arm(ctx, &s->hdr, &s->dw.lvl, &s->dw.lvl.uni_phase, a, &cb_result, &t,
                                  IDL_SEQUENCE_UNSIGNED_LONG, IDL_UNSIGNED_LONG, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
        }

        /* §3.2.25 over `(DOMString or sequence<unrestricted double>)`: the same step 11.2 read, the sequence
           arm's elements §3.2.8 unrestricted double and the flat arm step 15's DOMString. */
        if (t == IDL_DOMSTRING_OR_SEQUENCE_UNRESTRICTED_DOUBLE) {
            r = idl_union_seq_arm(ctx, &s->hdr, &s->dw.lvl, &s->dw.lvl.uni_phase, a, &cb_result, &t,
                                  IDL_SEQUENCE_UNRESTRICTED_DOUBLE, IDL_DOMSTRING, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
        }

        /* §3.6 STEP 12 OVER TWO ENTRIES STEP 4 REMOVED NEITHER OF — a `sequence<object>` against an
           `optional StructuredSerializeOptions options = {}` at the same index, which is what
           HTML §9.4.4 Message ports' `MessagePort.postMessage` declares. The row above can decide its split
           on the ARGUMENT COUNT because one of its entries is longer; here both type lists are the same
           length, so nothing is removed before the value is looked at and every outcome is one of step 12's
           clauses. Resolved AFTER the concolic pass-through above for the reason every arm here is: unknown
           external input IS an object, and asking it for @@iterator would read a property off an attacker's
           value. */
        if (t == IDL_SEQUENCE_OBJECT_OR_DICT) {
            DCHECK(m->dict_n > 0, "a member declared a `sequence<object>`-or-dictionary overload split with no "
                                  "dictionary members — the dictionary is half of what that type states");
            /* AND OVER UNKNOWN EXTERNAL INPUT THE FEASIBLE SET IS THREE, NOT TWO — which is what separates this
               row's fork from the two above it, where the value that is not the dictionary is a string the
               union names and the chain therefore always has a clause left. Neither entry here declares a
               string, numeric, boolean, bigint or `any` type at this position, so no clause between step
               12.11's and the end of the chain names an entry and step 12.20's "Otherwise: throw a TypeError"
               is a REAL WORLD the standard reaches: `port.postMessage(m, "x")` throws where the same call on a
               Window names a target origin. IT IS THE WORLD A TWO-ARMED FORK WOULD SILENTLY DROP, because
               unknown external input wears an ordinary Object in this engine and every test below is written
               over that Object — so nothing here could ever reach the throw for a concolic, and the drop would
               look exactly like a conversion that succeeded.
               THE OUTCOMES ARE (0) THE DICTIONARY ENTRY, (1) THE `sequence<object>` ENTRY, (2) STEP 12.20'S
               TypeError. Outcome 0 is the dictionary per step_fork_run's rule that outcome 0 is the ordinary
               completion: `JS_IsArray` of a crossed concolic is false, so every body of this shape already read
               one as an options bag.
               `real` is §3.6 step 12 run on the operand's own example, stated at the ask.
               IT IS ASKED ONLY WHILE NO WALK IS IN FLIGHT, for the reason the two forks above give: the ask
               RELEASES this machine's outstanding request answer, so re-asking it on a RESUME would destroy
               the answer a parked member read is waiting for. */
            if (concolic_is(a) && s->dw.started) {
                /* A walk in flight is outcome 0, and it and outcome 1's list are what park here, so the arm is
                   re-derived rather than re-asked. The two forks above leave this to the tests that
                   follow them, which answer IDL_DICT for a concolic; the tests below do NOT — a concolic falls
                   past both of them into the arm resolver, which would read `%Symbol.iterator%` off the page's
                   own unknown on every resume. */
                t = IDL_DICT;
            } else if (concolic_is(a) && s->dw.lvl.seq_phase != 0) {
                /* Outcome 1's list is being built by idl_seq_unknown, parked inside it. */
                t = IDL_SEQUENCE_OBJECT;
            } else if (concolic_is(a)) {
                /* The outcomes the value's type facet admits: the dictionary for null, undefined or an Object,
                   the sequence for an Object, the TypeError for any other type. Each admitted set is its own
                   question, so a completion index means one outcome under one key. */
                static const char *const OVL_OPS[8] = {
                    [1 | 2 | 4] = "§3.6 (sequence, dictionary) overload entry",
                    [1 | 2] = "§3.6 (sequence, dictionary) overload entry over an Object or nullish",
                    [1 | 4] = "§3.6 (sequence, dictionary) overload entry over a nullish or primitive",
                };
                const unsigned objs = CONCOLIC_TYF_OBJECT | CONCOLIC_TYF_FUNCTION,
                               nullish = CONCOLIC_TYF_NULL | CONCOLIC_TYF_UNDEFINED;
                const unsigned files[3] = { objs | nullish, objs, CONCOLIC_TYF_ALL & ~objs & ~nullish };
                unsigned ty = concolic_operand_types(a), admitted = 0;
                int outs[3], n_out = 0, k, choice = 0;
                JSValue ex = concolic_example(ctx, a);
                int arm = 0, real, ex_arm;

                DCHECK(idl_concolic_rule(t) == IDL_CONCOLIC_FORKS,
                       "this conversion forked §3.6's surviving overload entry for a type idl_args.h does not "
                       "declare as one it forks — the SITE and the rule are the two halves of one statement, "
                       "and a type that loses its FORKS rule while this ask stands would fork an entry the "
                       "pass-through above had already crossed the value at");
                /* `real` is §3.6 step 12 run on the operand's own example: null and undefined take step 12.3's
                   dictionary clause, an Object step 12.10's sequence clause where its @@iterator is callable
                   and the dictionary's where it is absent (idl_union_object_example_arm, unstated where that
                   would run the page's code), and any other primitive step 12.20's TypeError. */
                ex_arm = JS_IsObject(ex) ? idl_union_object_example_arm(ctx, ex, IDL_UNION_ARM_FLAT |
                                                                                  IDL_UNION_ARM_SEQUENCE |
                                                                                  IDL_UNION_ARM_RECORD)
                                         : -2;
                real = JS_IsUndefined(ex) && !concolic_example_present(a) ? JS_OUTCOME_REAL_UNSTATED
                     : JS_IsNull(ex) || JS_IsUndefined(ex)             ? 0
                     : ex_arm == -2                                     ? 2
                     : ex_arm == IDL_UNION_ARM_SEQUENCE                 ? 1
                     : ex_arm >= 0                                      ? 0
                                                                        : JS_OUTCOME_REAL_UNSTATED;
                JS_FreeValue(ctx, ex);
                for (k = 0; k < 3; k++)
                    if (ty & files[k]) { admitted |= 1u << k; outs[n_out++] = k; }
                DCHECK(n_out > 0, "an unknown reached §3.6's (sequence, dictionary) split with a type facet that "
                                  "admits no type — the flow that excluded every type is infeasible");
                if (n_out == 1) {
                    arm = outs[0];
                } else {
                    DCHECK(OVL_OPS[admitted] != NULL, "a type facet reached an admitted outcome set of §3.6's "
                                                      "(sequence, dictionary) split that names no fork");
                    for (k = 0; k < n_out; k++)
                        if (outs[k] == real) break;
                    real = k < n_out ? k : JS_OUTCOME_REAL_UNSTATED;
                    /* `cb_result` is this machine's outstanding answer and step_fork_run takes no `in` to hand
                       it to, so it is released HERE — the sibling's snapshot is taken at this return and nothing
                       of the caller's may be live across it. */
                    JS_FreeValue(ctx, cb_result);
                    cb_result = JS_UNDEFINED;
                    r = step_fork_run(ctx, &s->hdr, a, OVL_OPS[admitted], n_out, real, &choice);
                    if (r) return r;
                    arm = outs[choice];
                    concolic_type_facet_file(a, files[arm]);
                }
                if (arm == 2) {
                    /* STEP 12.20 ITSELF, and it is the page's own TypeError rather than an assert: the
                       standard reaches this for a real string too, so nothing about this engine's logic is
                       wrong when a flow stands here. */
                    JS_ThrowTypeError(ctx, "argument %d is neither a sequence nor a dictionary", s->i + 1);
                    return JS_STEP_ABRUPT;
                }
                /* Outcome 1 is an Object with a callable @@iterator, so it is §3.2.21's conversion over the
                   unknown, step 1's Object test then answered by the facet filed above. */
                t = arm == 1 ? IDL_SEQUENCE_OBJECT : IDL_DICT;
            } else if (JS_IsNull(a) || JS_IsUndefined(a)) {
                /* Step 12's FIRST clause ("V is undefined, and there is an entry whose list of optionality
                   values has 'optional' at index i") and its SECOND ("V is null or undefined, and there is an
                   entry that has … a dictionary type") both name the dictionary entry here, so the two land
                   together. §3.2.17 then converts undefined/null to that dictionary's own defaults, which is
                   why this is a type collapse and not a placed IDL null. */
                t = IDL_DICT;
            } else if (!JS_IsObject(a)) {
                /* Step 12's FINAL "Otherwise: throw a TypeError". Neither entry has a string, numeric,
                   boolean, bigint or `any` type at this position, so no clause between the dictionary one and
                   the end of the chain names an entry and there is nothing left to select. This is the one
                   place this type is observably NOT the row above, whose string arm swallows the same values:
                   `port.postMessage(m, "x")` throws, and an implementation that reused the string union here
                   would build a transfer list out of a value the standard refuses. */
                JS_FreeValue(ctx, cb_result);
                JS_ThrowTypeError(ctx, "argument %d is neither a sequence nor a dictionary", s->i + 1);
                return JS_STEP_ABRUPT;
            } else {
                /* Step 12's SEQUENCE clause against its callback-interface/dictionary/record/object clause,
                   and the test between them is `? GetMethod(V, %Symbol.iterator%)` — the page's code, so this
                   position PARKS here exactly as a `(T or sequence<T>)` union does. The phase byte is this
                   member's own (ovl_phase) rather than the union's, because the dictionary arm's member reads
                   run while this answer is still live and they reset the union's. */
                r = idl_union_seq_arm(ctx, &s->hdr, &s->dw.lvl, &s->ovl_phase, a, &cb_result, &t,
                                      IDL_SEQUENCE_OBJECT, IDL_DICT, out_cb, out_argc);
                if (r > 0) return r;   /* parked ON THE OVERLOAD's read; the resume finds it already chosen */
                if (r < 0) return JS_STEP_ABRUPT;
            }
        }

        /* §3.6 STEP 12 AT A DISTINGUISHING INDEX WHOSE TWO TYPES ARE A NUMBER AND A TYPED ARRAY — HTML §8.11.1
           "The ImageData interface"'s index 0, and the first position in this platform where the entry chosen
           here is read again at a LATER position. What this writes is `ovl_entry`; what reads it is every
           position behind, through idl_type_is_entry_typed's collapse and through step 15.3's optionality.
           IT RUNS ONLY WHERE STEPS 3-4 LEFT BOTH ENTRIES STANDING. Step 8 sets a distinguishing index "If there
           is more than one entry in S", so at the arity only the longer entry reaches, the seed at stage 1 is
           already the answer and this position is simply that entry's type — asking the value there would be
           step 12 running where the algorithm does not have it, and it would fork a world §3.6 never reaches.
           THE CHAIN HAS TWO CLAUSES THAT CAN NAME AN ENTRY HERE AND NO THIRD, and both are written the same
           way: a condition ending "there is an entry in S that has one of the following types at position i of
           its type list", then a LIST of types. The TYPED-ARRAY clause's condition tests that V has a
           [[TypedArrayName]] internal slot and its list opens with a typed array type whose name equals that
           slot's value, closing with a union type that has one of them in its flattened member types — so it
           names the longer entry for a Uint8ClampedArray or a Float16Array, `ImageDataArray`'s two flattened
           members. Everything else — a Number, a string, a plain Object, null, undefined — reaches the chain's
           own numeric fallback, whose list names a numeric type and which the shorter entry's `unsigned long`
           always satisfies. So step 12.20's TypeError is unreachable at this position, and this fork is
           two-armed where the `…_OR_DICT` rows above are three. */
        if (t == IDL_ULONG_OR_IMAGE_DATA_ARRAY) {
            DCHECK(s->i == m->distinguishing,
                   "§3.6's distinguishing argument index was reached at a position the member does not record "
                   "as one — the row states the position and idl_args_seal asserts the two agree, so this call "
                   "is running a member declared after the platform was sealed");
            if (!idl_split_longer_survived(m, s->hdr.argc)) {
                /* BOTH ENTRIES STAND, so the value decides. A concolic is asked as a FORK and everything else
                   is the chain above, run on the value itself. */
                if (concolic_is(a)) {
                    JSValue ex = concolic_example(ctx, a);
                    int arm = 0, real;

                    DCHECK(idl_concolic_rule(t) == IDL_CONCOLIC_FORKS,
                           "this conversion forked §3.6's surviving overload entry for a type idl_args.h does "
                           "not declare as one it forks — the SITE and the rule are the two halves of one "
                           "statement, and a type that loses its FORKS rule while this ask stands would fork "
                           "an entry the pass-through above had already crossed the value at");
                    /* `real` is step 12 run on the operand's own EXAMPLE, which this engine can compute because
                       an example is a value it COMPUTED by running the real operators on real operands. An
                       example is a primitive and never a typed array, so the numeric fallback is what an
                       example names and the ImageDataArray world is never the one a run already took — a fact
                       about examples, and not a reason to drop the arm: both siblings run and neither is
                       marked forced. */
                    DCHECK(!JS_IsObject(ex),
                           "a §3.6 (unsigned long, ImageDataArray) split's unknown carries an OBJECT as its "
                           "concrete example — an example is the value this engine COMPUTED, so it is a "
                           "primitive, and step 12 over an object one would name an entry from a value no run "
                           "ever produced");
                    real = JS_IsUndefined(ex) ? JS_OUTCOME_REAL_UNSTATED : IDL_OVL_SHORTER;
                    JS_FreeValue(ctx, ex);
                    /* `cb_result` is this machine's outstanding answer and step_fork_run takes no `in` to hand
                       it to, so it is released HERE — the sibling's snapshot is taken at this return and
                       nothing of the caller's may be live across it. */
                    JS_FreeValue(ctx, cb_result);
                    cb_result = JS_UNDEFINED;
                    r = step_fork_run(ctx, &s->hdr, a, "§3.6 (unsigned long, ImageDataArray) overload entry",
                                      2, real, &arm);
                    if (r) return r;
                    /* THE ARM IS RECORDED HERE AND CONVERTED BELOW, which is the one place this row states
                       Web IDL §3.2.26 Buffer source types. The ImageDataArray world's cost — that §3.2.26 has
                       no answer over an unknown — is owed identically by the ARITY path, where steps 3-4 leave
                       the longer entry standing and step 12 never runs at all, so a copy of it here would be
                       the second right answer to one question and would leave that path with none. */
                    s->ovl_entry = (arm == IDL_OVL_LONGER) ? IDL_OVL_LONGER : IDL_OVL_SHORTER;
                } else {
                    int kind = JS_GetTypedArrayType(a);

                    s->ovl_entry = (kind == JS_TYPED_ARRAY_UINT8C || kind == JS_TYPED_ARRAY_FLOAT16)
                                 ? IDL_OVL_LONGER : IDL_OVL_SHORTER;
                }
                longer_survived = idl_ovl_entry(s) == IDL_OVL_LONGER;
                /* §3.6 step 15.3's optionality is the SURVIVING entry's, and the entry has just changed — so
                   the number read before this position is stale for every position behind it. It is re-read
                   rather than recomputed at each use, because one derivation per position is what keeps the
                   two from answering differently. */
                first_opt = idl_first_optional(m, s);
            }
            /* THE LONGER ENTRY'S TYPE IS `ImageDataArray`, AND CONVERTING TO IT IS THIS BLOCK — not a
               crossing. The retired reasoning is rewritten rather than deleted because it is what a reader
               re-derives from step 12 alone: `the value standing here has already passed its brand test, so
               the conversion is §3.2.26's crosses-as-itself, which is what IDL_ANY is`. Both of its halves are
               wrong, in the two directions this position can be reached from.
               STEP 12 IS NOT ALWAYS THE THING THAT CHOSE THIS ENTRY. §3.6 step 8 sets a distinguishing index
               only "If there is more than one entry in S", so at the member's top arity steps 3-4 leave the
               longer entry alone and NOTHING has looked at the value — there is no brand test to have passed.
               `new ImageData({}, 1, 2, {})` reached this line with a plain Object and crossed it, and the
               constructor's own position-0 assert, whose whole subject is that the conversion placed the
               surviving entry's type, aborted the engine on a page's argument.
               AND WEB IDL §3.2.26 "Buffer source types" IS NOT A BRAND TEST FOLLOWED BY A RETURN. Its
               typed-array algorithm is FIVE steps: let T be the IDL type, the [[TypedArrayName]] test, the
               §3.3.2 "[AllowShared]" refusal, the §3.3.1 "[AllowResizable]" refusal, and only then the
               reference. Step 12 performs the second of those and no other — its clause reads the slot to pick
               an ENTRY — and §3.2.25 "Union types"' own typed-array clause says what happens next in as many
               words: "then return the result of converting V to that type", which is §3.2.26 with all five.
               WHAT THE TWO MISSING REFUSALS COST IS A PAGE-HELD ABORT SWITCH AND NOT PEDANTRY, which is the
               argument idl_buffer_source_refuse makes at length and which this position was outside. A
               length-tracking Uint8ClampedArray over a RESIZABLE buffer crossed here, and HTML §8.11.1 "The
               ImageData interface"'s own step 2 read its byte length ONCE, at construction, to derive a width
               and a height the record then keeps — so `ab.resize()` afterwards left an ImageData naming more
               bytes than its array has. §4.12.5.1.16 "Pixel manipulation"'s *put pixels from an ImageData onto
               a bitmap* has no step for that state: its only refusal is IsDetachedBuffer, and the accessor
               that met it had no way to say which refusal it was making.
               IT IS NOT IDL_TYPED_ARRAY, AND THAT HALF OF THE RETIRED PARAGRAPH WAS RIGHT: that row states ONE
               `T` beside the position and `ImageDataArray` is a union of two, so declaring it would refuse
               whichever member the declaration did not name. What the union has instead is its own two-member
               test, written once, and the two refusals — which need no `T` at all, because BOTH members are
               declared with neither extended attribute and the pair is therefore false and false for either. */
            if (longer_survived) {
                int ida_kind;

                if (concolic_is(a)) {
                    DFAIL("§3.6 selected the `ImageDataArray` overload entry for UNKNOWN EXTERNAL "
                          "INPUT and Web IDL §3.2.26 Buffer source types has no answer over one: an "
                          "unknown has no bytes, so HTML §8.11.1 The ImageData interface's own \"Let "
                          "length be the buffer source byte length of data\" has nothing to read. Build "
                          "§3.2.26 over unknown input AT THIS CONVERSION — what is missing is what a "
                          "buffer source's LENGTH is when the buffer is unknown. Until it exists this "
                          "world is the page's TypeError, which is what a release build answers");
                    JS_ThrowTypeError(ctx, "argument %d: a buffer source cannot yet be built from unknown "
                                           "external input", s->i + 1);
                    return JS_STEP_ABRUPT;
                }
                /* §3.2.25 "Union types"' typed-array clause over `ImageDataArray`'s two flattened members,
                   and §3.2.26 step 2's [[TypedArrayName]] test for whichever it names — ONE test, because
                   the union's clause and the member conversion's brand step ask the same question of the same
                   slot. Anything else falls off the end of §3.2.25's chain, whose last step is a TypeError.
                   THE STEP-12 PATH CANNOT FAIL THIS and the ARITY PATH CAN, which is why it is asked of both
                   rather than of the one that needs it: a test written only where it fires is a test whose
                   absence elsewhere is invisible. */
                ida_kind = JS_GetTypedArrayType(a);
                if (ida_kind != JS_TYPED_ARRAY_UINT8C && ida_kind != JS_TYPED_ARRAY_FLOAT16) {
                    JS_ThrowTypeError(ctx, "argument %d: Web IDL §3.2.25 \"Union types\" has no arm for this "
                                           "value at an `ImageDataArray`, whose flattened member types are "
                                           "Uint8ClampedArray and Float16Array", s->i + 1);
                    return JS_STEP_ABRUPT;
                }
                /* §3.2.26 "Buffer source types"' steps 3 and 4, which are the POSITION's to state and which
                   `ImageDataArray` declares neither of — idl_buffer_source_refuse quotes both in full. */
                if (idl_buffer_source_refuse(ctx, a, "ImageDataArray", false, false))
                    return JS_STEP_ABRUPT;
            }
            t = longer_survived ? IDL_ANY : IDL_UNSIGNED_LONG;
        }

        if (t == IDL_DICT || t == IDL_DICT_OR_BOOL_FIRST || t == IDL_BOOL_OR_DICT ||
            t == IDL_BUFFERSOURCE_OR_DICT) {
            /* WHICH ARM OF `(dictionary or boolean)` THIS FLOW IS ON — §3.2.25 step 11 against steps 12/18.
               For a dictionary type there is no union and no arm: undefined, null and an Object all reach
               §3.2.17, and anything else is that section's step 1 TypeError below. */
            bool bool_arm = false, buf_arm = false;
            /* A DICTIONARY ARGUMENT IS BUILT BY THE WALK and placed in the vector slot when the walk is TAKEN,
               rather than through `slot` and `placed:` — its members are written onto the object across many
               re-entries, so there is nothing to append at the end. That is why a VARIADIC member may not
               declare one at all: its body reads the converted arguments out of `conv`, which this store never
               reaches, and the member would receive an undefined where its dictionary belongs. The old form of
               this assert allowed one at a declared position and only refused it in the tail, which is the half
               of the rule that leaves a hole. */
            DCHECK(!m->variadic,
                   "a VARIADIC member declared a dictionary argument — a dictionary is built by the §3.2.17 "
                   "walk into the argument vector and a variadic member's body reads `conv`, so the two never "
                   "meet");
            /* §3.2.25's ARM FOR `(AddEventListenerOptions or boolean)`, ASKED HERE — at the site that acts on
               it — because this union's two arms ARE the dictionary and the boolean, and there is no third type
               to collapse `t` to in the arm block above.
               For a value the page determined it is the union's own clause order: step 11 "If V is an Object"
               takes the dictionary arm, and everything else falls to step 12 "If V is a Boolean" / step 18
               "If types includes boolean" — which is what DOM §2.7 "Interface EventTarget"'s flatten options
               states as "If options is a boolean, then return options".
               AND UNDEFINED AND NULL TAKE THE DICTIONARY ARM, WHICH IS STEP 4 AND SITS ABOVE ALL THREE OF
               THOSE. Web IDL §3.2.25 Union types opens "If V is null or undefined, then:" at step 4, whose one
               sub-step reads "If types includes a dictionary type, then return the result of converting V to
               that dictionary type." — so the object test below is the answer to steps 11/12/18 and never to
               step 4, and asking it alone put `undefined` and `null` on the BOOLEAN arm for both unions of
               this shape. (§3.2.25 step 2 would take them to the IDL null instead, but only where the union
               INCLUDES a nullable type, and a `(boolean or D)` union has no arm that admits one — a union that
               did would be a third enumerator with a third rule, not this one under a wider test.)
               WHAT IT COST IS TWO MEMBERS AND THE OMITTED-ARGUMENT CALL OF EACH, because §3.6 hands a declared
               dictionary position `undefined` when the page stops short of it (see idl_type_is_dictionary) and
               that undefined arrived HERE. `el.togglePopover()` and `el.togglePopover(null)` reached HTML
               §6.12 The popover attribute's togglePopover step 2 as `force` = false — a forced HIDE — so a
               hidden popover never opened, where the spec's step 1 leaves `force` null and step 6 shows it.
               `el.scrollIntoView()` reached CSSOM VIEW §6 Extensions to the Element Interface's step 6 as the
               boolean false and set `block` to "end", where its step 5's dictionary arm leaves the "start" of
               step 2 — the opposite alignment, and that body's own step-6 comment already said `()` and
               `(true)` are the same call, which was true of the spec and not of this engine.
               THE DICTIONARY ARM IS WHAT THE WALK ALREADY ACCEPTS: §3.2.17 Dictionary types step 1 admits
               undefined and null (idl_dict_walk_begin asserts exactly that set), and its step 4.1.2 gives
               every member `undefined`, so both reach §3.2.17 as the empty dictionary `optional … = {}`
               names and every member's declared default is placed by step 4.1.5.
               OVER UNKNOWN EXTERNAL INPUT IT IS A FORK AND NOT A TEST, and it was a test. A concolic is an
               object carrying a [[Call]] — solver/concolic.c installs one so a method on an unknown yields
               another unknown instead of throwing "not a function" and taking the rest of the program with it
               — so JS_IsObject is TRUE over EVERY unknown external input, for a reason that is a fact about
               this engine's value class and not about the page's value. Asked here it sent every unknown down
               the dictionary arm and DELETED the other world, which is the collapse `(DOMString or Function)`
               had one type over, arriving in the one union the arm block above never saw.
               THE ARMS DIFFER IN WHAT THE ALGORITHM OBSERVES, which is why neither may be picked: DOM §2.7's
               flatten more options leaves `once` false and `passive` and `signal` NULL on the boolean arm and
               READS all three off the value on the dictionary arm, and a null `passive` is the whole of what
               makes a wheel listener on a Window passive by default. So BOTH arms run.
               OUTCOME 0 IS THE DICTIONARY ARM, per step_fork_run's one rule on the numbering — outcome 0 is
               the ordinary completion. It is also the arm §3.2.25 gives the object an unknown is represented
               BY, so the boolean world is the one the fork ADDS.
               IT IS ASKED ONLY ON THE ENTRY THAT STARTS THE WALK, and the reason is NOT that a second ask
               would fork twice — step_fork_run is idempotent, and its own contract says a park and a
               cross-session resume both `land back on the ask, which re-derives the same arm from the flow's
               decision vector`. It is that the ask RELEASES this machine's outstanding request answer first
               (it takes no `in` to hand it to, and the sibling's snapshot is taken at its return, so nothing of
               the caller's may be live across it). Asked on a RESUME, that release destroys the very answer the
               parked member read is waiting for, and the member would come back holding `undefined` where the
               page's value belongs. `started` is what says the arm is already behind us. */
            if (t != IDL_DICT && !s->dw.started) {
                /* Step 4 first, then steps 11/12/18 — an Object is the dictionary and everything that is
                   neither an Object nor step 4's two values is the boolean. */
                bool_arm = !JS_IsObject(a) && !JS_IsUndefined(a) && !JS_IsNull(a);
                if (concolic_is(a)) {
                    int arm = 0, rc;

                    DCHECK(idl_concolic_rule(t) == IDL_CONCOLIC_FORKS,
                           "this conversion forked §3.2.25's arm for a type idl_args.h does not declare as one "
                           "it forks — the SITE and the rule are the two halves of one statement, and a type "
                           "that loses its FORKS rule while this ask stands would fork an arm the pass-through "
                           "above had already crossed the value at");
                    /* `cb_result` is this machine's outstanding answer and step_fork_run takes no `in` to hand
                       it to, so it is released HERE, exactly as the boolean arm below releases it — the
                       sibling's snapshot is taken at this return and nothing of the caller's may be live
                       across it. */
                    JS_FreeValue(ctx, cb_result);
                    cb_result = JS_UNDEFINED;
                    rc = step_fork_run(ctx, &s->hdr, a, "§3.2.25 (dictionary or boolean) arm", 2,
                                       JS_OUTCOME_REAL_UNSTATED, &arm);
                    if (rc) return rc;
                    bool_arm = (arm != 0);
                }
            }
            if (t == IDL_BUFFERSOURCE_OR_DICT) {
                /* §3.2.25's BUFFER-SOURCE CLAUSES, WHICH ARE THREE AND NOT ONE — step 6 "If V is an Object, V
                   has an [[ArrayBufferData]] internal slot, and IsSharedArrayBuffer(V) is false", step 8's
                   [[DataView]] clause and step 9's [[TypedArrayName]] clause. §4.2's typedef flattens to
                   ArrayBuffer, DataView and the twelve typed arrays, so those three clauses are the whole of
                   the arm and this is the same brand test the bare IDL_BUFFERSOURCE row makes.
                   A SHARED ArrayBuffer FALLS THROUGH TO THE DICTIONARY AND THAT IS §3.2.25's ANSWER, not a
                   gap: step 7 is the shared clause and its two sub-steps name `SharedArrayBuffer` and
                   `object`, NEITHER of which this union includes, so the clause places nothing and execution
                   reaches step 11. It needs no test here because a SharedArrayBuffer is its own class in this
                   engine, so JS_IsArrayBuffer is already false for one — the fall-through is by construction
                   rather than by an `if` that could be deleted. A typed-array VIEW over a shared buffer is a
                   different value and takes step 9's arm, where §3.2.26's own refusal answers it below. */
                buf_arm = JS_IsArrayBuffer(a) || JS_IsDataView(a) || JS_GetTypedArrayType(a) >= 0;
                if (concolic_is(a)) {
                    int arm = 0, rc;

                    DCHECK(idl_concolic_rule(t) == IDL_CONCOLIC_FORKS,
                           "this conversion forked §3.2.25's arm for a type idl_args.h does not declare as one "
                           "it forks — the SITE and the rule are the two halves of one statement");
                    /* THREE WORLDS, and the third is the one a two-armed fork drops. This union names no
                       string, numeric, boolean or bigint type, so §3.2.25's clause chain RUNS OUT for a real
                       primitive that is not null or undefined and step 20 "Throw a TypeError" is a world the
                       standard reaches — which unknown external input, wearing an ordinary Object, hides.
                       `cb_result` is this machine's outstanding answer and step_fork_run takes no `in` to hand
                       it to, so it is released here: the sibling's snapshot is taken at this return. */
                    JS_FreeValue(ctx, cb_result);
                    cb_result = JS_UNDEFINED;
                    rc = step_fork_run(ctx, &s->hdr, a, "§3.2.25 (BufferSource or dictionary) arm", 3,
                                       JS_OUTCOME_REAL_UNSTATED, &arm);
                    if (rc) return rc;
                    if (arm == 2) {
                        /* STEP 20 ITSELF, and it is the page's own TypeError rather than an assert: the
                           standard reaches it for a real string too, so nothing about this engine's logic is
                           wrong when a flow stands here. */
                        JS_ThrowTypeError(ctx, "argument %d is neither a BufferSource nor a dictionary",
                                          s->i + 1);
                        return JS_STEP_ABRUPT;
                    }
                    if (arm == 1) {
                        /* THE BUFFER-SOURCE WORLD, AND WHAT IT COSTS. §3.2.26 Buffer source types converts by
                           reading the value's own bytes — "get a copy of the bytes held by the buffer source"
                           reads [[ByteOffset]] and [[ByteLength]] off a real buffer — and an unknown has no
                           bytes and no window, so there is nothing for the conversion to copy and no arm set
                           the spec writes down. Placing the concolic instead would hand the body a value its
                           every JS_GetBufferBytes fails by construction, which is the collapse this fork
                           exists to prevent arriving one line later.
                           THE OTHER TWO WORLDS DO NOT DEPEND ON IT, which is why the arm is asked rather than
                           dropped: outcome 0 and outcome 2 are complete, and this crash names the one
                           capability that is not. */
                        DFAIL("§3.2.25 selected the BUFFER-SOURCE arm for UNKNOWN EXTERNAL INPUT and Web IDL "
                              "§3.2.26 Buffer source types has no answer over one: its conversion copies the "
                              "bytes a real buffer holds, and an unknown has none. Build §3.2.26 over unknown "
                              "input AT THIS CONVERSION — a symbolic byte sequence with a symbolic length, "
                              "which is what the dictionary arm's member reads already are one level up. "
                              "Until it exists this world is the page's TypeError, which is what a release "
                              "build answers");
                        JS_ThrowTypeError(ctx, "a BufferSource cannot yet be built from unknown external "
                                               "input");
                        return JS_STEP_ABRUPT;
                    }
                    buf_arm = false;   /* outcome 0: §3.2.25 step 11's dictionary, which the walk below runs */
                }
            }
            if (buf_arm) {
                /* §3.2.26's TWO REFUSALS, on the arm that took them — a shared VIEW and a resizable buffer,
                   neither of which §4.2's typedef admits. It is the same call the bare IDL_BUFFERSOURCE row
                   makes and for the same reason: the conversion keeps one out of every position that did not
                   ask for one, rather than each body asserting after the fact that its window still fits. */
                if (idl_buffer_source_refuse(ctx, a, "BufferSource", false, false)) {
                    JS_FreeValue(ctx, cb_result);
                    return JS_STEP_ABRUPT;
                }
                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                JS_FreeValue(ctx, *idl_arg_slot(m, s, s->i));
                *idl_arg_slot(m, s, s->i) = JS_DupValue(ctx, a);
                /* THE OVERLOAD ARM IS PER POSITION, stated here for the reason the dictionary tail below
                   states it: this branch does not pass through `placed:`. */
                s->ovl_phase = IDL_UNI_ASK;
                s->i++;
                continue;
            }
            if (bool_arm) {
                /* §2.7 "flatten": a value that is neither an Object nor step 4's undefined-or-null IS the
                   first member's boolean. NO §3.2.17 CONVERSION RUNS ON
                   THIS ARM AT ALL — §3.2.25 converts V to exactly one of the two types, and on this arm it is
                   the boolean — so the walk is never started and there is no half-built dictionary to discard.
                   The old form minted the object before the arm was known and then abandoned it here, AND ran
                   §3.2.17 step 4.1.5's defaults over a dictionary this arm does not produce. That was a
                   §3.2.17 step reached from outside §3.2.17, and it is gone rather than moved into the walk:
                   what the algorithm reads on this arm is DOM §2.7 Interface EventTarget's flatten more
                   options — "Let once be false. Let passive and signal be null." ahead of its own
                   dictionary-only clause — whose values are the ALGORITHM'S and not the
                   IDL's, and which an absent member already answers (idl_dict_bool reads absent as false).
                   THE «[ … ]» MAP SPELLING QUOTED HERE BEFORE IS NOT IN DOM. That standard states these
                   values as three `Let` steps guarding a `If options is a dictionary:` clause, never as a
                   returned ordered map, so the sentence was a paraphrase wearing quotation marks — the one
                   citation shape a reader trusts most and verifies least. The CLAIM it was offered for is
                   unchanged and is why it is rewritten rather than dropped: `once` false and `passive` and
                   `signal` null on this arm are DOM's own defaults and not Web IDL's, so no §3.2.17 default
                   is owed here.
                   No member in the platform observed the difference: the one IDL_DICT_OR_BOOL_FIRST member
                   declares no default on any of its four, and the IDL_BOOL_OR_DICT arm skipped the loop
                   outright. It would have observed it the day one did.
                   AND THE VALUE THE UNION SAYS *IS* THAT MEMBER CROSSES AS ITSELF WHEN IT IS UNKNOWN. DOM §2.7
                   "Interface EventTarget"'s flatten options is "If options is a boolean, then return options"
                   — the member IS V, so ToBoolean here would be this boundary coercing unknown external input
                   after the fork above decided only that V is on the boolean arm, which is not the same fact
                   as V being TRUE. A concolic object is truthy, so the coercion pinned `capture` for every
                   unknown while destroying the taint that says it is one. It is placed instead, which is what
                   every other type does with unknown input, and the taint reaches the member's readers. */
                JSValue *slot_b = idl_arg_slot(m, s, s->i);
                JSValue flat = concolic_is(a) ? JS_DupValue(ctx, a) : JS_NewBool(ctx, JS_ToBool(ctx, a));

                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                JS_FreeValue(ctx, *slot_b);
                if (t == IDL_BOOL_OR_DICT) {
                    /* §3.2.25's OTHER DESTINATION FOR THE SAME ARM — the boolean ITSELF, where the member's own
                       algorithm reads it (CSSOM VIEW §6's `scrollIntoView` step 6) rather than a dictionary
                       member the IDL never declared. */
                    *slot_b = flat;
                } else {
                    DCHECK(m->dict_n > 0 && m->dict[0].type == IDL_BOOLEAN,
                           "a (dictionary or boolean) union declared a non-boolean first member — the union's "
                           "rule is that the bare value IS that member");
                    *slot_b = JS_NewObjectProto(ctx, JS_NULL);   /* an idlDict, as idl_level_start's */
                    if (JS_IsException(*slot_b)) { *slot_b = JS_UNDEFINED; JS_FreeValue(ctx, flat);
                                                   return JS_STEP_ABRUPT; }
                    CHECK(JS_DefinePropertyValueStr(ctx, *slot_b, m->dict[0].name, flat, JS_PROP_C_W_E) >= 0,
                          "idl: a converted dictionary refused its boolean member");
                }
                s->ovl_phase = IDL_UNI_ASK;
                s->i++;
                continue;
            }
            /* §3.2.17 (ES-to-IDL list) STEP 1: a value that is NOT undefined, null or an Object is a TypeError
               before any member is read — `new Blob([], 123)` throws, and reading `123.type` instead answered
               undefined and built a Blob. It is performed HERE, at the position, because this is where what to
               say about the value is known; the walk asserts it rather than repeating it. A UNION FORM REACHES
               THIS LINE ONLY WITH §3.2.25 STEP 4's undefined or null, which this test lets through to the
               walk exactly as a plain IDL_DICT position's does — every OTHER non-object took the boolean arm
               above. (The sentence here said a union form never reaches this line at all, which was true only
               while step 4 was unimplemented and the boolean arm swallowed those two values.) */
            if (!s->dw.started && !JS_IsObject(a) && !JS_IsUndefined(a) && !JS_IsNull(a)) {
                JS_FreeValue(ctx, cb_result);
                JS_ThrowTypeError(ctx, "the dictionary argument is neither an object, null nor undefined");
                return JS_STEP_ABRUPT;
            }
            /* AND THEN IT IS THE ONE WALK, DRIVEN EXACTLY AS AN ALGORITHM DRIVES IT. `optional D options = {}`
               with undefined or null passed is not a special case here: §3.2.17 step 4.1.2 makes every member's
               value undefined and the walk's own loop defaults them, which is why the second "default them all"
               pass that used to stand here is gone rather than duplicated into the walk. */
            if (!s->dw.started &&
                idl_dict_walk_start(ctx, &s->dw, a, m->dict, m->dict_n, m->dict_atoms, /*name*/ NULL,
                                    m->iface, m->iface_narrow, idl_frames(m, s), m->conv_depth) < 0) {
                JS_FreeValue(ctx, cb_result);
                return JS_STEP_ABRUPT;
            }
            r = idl_dict_walk_run(ctx, &s->hdr, &s->dw, idl_frames(m, s), m->conv_depth, cb_result,
                                  out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;    /* parked ON A MEMBER's read or its own coercion; the resume comes back */
            if (r < 0) return JS_STEP_ABRUPT;
            JS_FreeValue(ctx, *idl_arg_slot(m, s, s->i));
            *idl_arg_slot(m, s, s->i) = idl_dict_walk_take(ctx, &s->dw);
            /* THE OVERLOAD ARM IS PER POSITION and this branch does not pass through `placed:`, so the reset
               is stated here too — a dictionary reached AS the flat arm of §3.6 step 12 leaves the arm chosen,
               and the next declared position must ask its own value rather than inherit this answer. */
            s->ovl_phase = IDL_UNI_ASK;
            s->i++;
            continue;
        }

        /* §3.2.21's `sequence<T>`: the ES ITERATOR PROTOCOL, and a value that is not an Object is a TypeError
           BEFORE anything is read — `new Blob("fail")` throws even though a string is iterable, because the
           check is on the TYPE and not on iterability, and `new Blob(null)` throws for the same reason.
           IT IS CONVERTED HERE AND NOT IN THE BODY, which is the whole point of it being a declared type: Web
           IDL converts arguments LEFT TO RIGHT, so a sequence that throws mid-iteration must run before the
           dictionary after it is read at all. Driven from the body it ran after every other argument, and
           `new Blob(throwingIterable, {get type(){…}})` called the type getter the spec never reaches. */
        /* IDL_SEQUENCE_DOMSTRING IS ONE OF THEM AT AN ARGUMENT POSITION, and it reaches this loop by two
           roads: declared outright, and as the arm §3.2.25 resolved a `(DOMString or sequence<DOMString>)` to
           — in which case the cursor was already planted on the method the union read and `seq_phase` is
           already 1, so the setup below is skipped and nothing reads @@iterator twice. IDL_SEQUENCE_OBJECT has
           a THIRD road for the same reason and with the same cursor already planted: §3.6 step 12's sequence
           clause, whose step 14 says to create the sequence "from V and method" — the method that clause
           already obtained, never a second read. */
        if (t == IDL_SEQUENCE_BLOBPART || t == IDL_SEQUENCE_INTERFACE || t == IDL_SEQUENCE_OBJECT ||
            t == IDL_SEQUENCE_DOMSTRING || t == IDL_SEQUENCE_DOUBLE || t == IDL_SEQUENCE_ENUM ||
            t == IDL_SEQUENCE_UNSIGNED_LONG || t == IDL_SEQUENCE_UNRESTRICTED_DOUBLE) {
            /* `sequence<E>` and `sequence<object>` over unknown external input: idl_concolic_rule answers FORKS
               for them, since step 1 and each element's conversion are forks over the value, and the body reads
               the built list. */
            if ((t == IDL_SEQUENCE_ENUM || t == IDL_SEQUENCE_OBJECT) && concolic_is(a)) {
                char subj[96];
                JSValue list = JS_UNDEFINED;

                snprintf(subj, sizeof subj, "argument %d of %s", s->i + 1, m->name);
                r = idl_seq_unknown(ctx, &s->hdr, &s->dw.lvl, a, t,
                                    t == IDL_SEQUENCE_ENUM ? idl_arg_enum_values(m, ti) : NULL, s->dw.ask,
                                    sizeof s->dw.ask, subj, &cb_result, &list, out_cb, out_argc);
                if (r > 0) return r;
                if (r < 0) return JS_STEP_ABRUPT;
                *slot = list;
                goto placed;
            }
            if (!JS_IsObject(a)) {
                JS_FreeValue(ctx, cb_result);
                JS_ThrowTypeError(ctx, "the sequence argument is not an object");
                return JS_STEP_ABRUPT;
            }
            if (s->dw.lvl.seq_phase == 0) {
                s->dw.lvl.seq_list = JS_NewArray(ctx);
                if (JS_IsException(s->dw.lvl.seq_list)) return JS_STEP_ABRUPT;
                iter_cursor_init(&s->dw.lvl.seq);
                s->dw.lvl.seq_phase = 1;
            }
            for (;;) {
                if (s->dw.lvl.seq_phase == 1) {
                    r = iter_cursor_run(ctx, &s->hdr, &s->dw.lvl.seq, a, cb_result, out_cb, out_argc);
                    cb_result = JS_UNDEFINED;
                    if (r > 0) return r;   /* parked ON THIS ELEMENT; the resume comes back to it */
                    if (r < 0) return JS_STEP_ABRUPT;
                    if (s->dw.lvl.seq.done) break;
                    /* §3.2.13's `object`: an Object crosses as ITSELF and anything else is a TypeError. Like
                       the brand test below it runs none of the page's code, so the cursor's next pull follows
                       it in the same step. */
                    if (t == IDL_SEQUENCE_OBJECT) {
                        if (!JS_IsObject(s->dw.lvl.seq.value)) {
                            JS_ThrowTypeError(ctx, "an element of argument %d is not an object", s->i + 1);
                            return JS_STEP_ABRUPT;
                        }
                        idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++, JS_DupValue(ctx, s->dw.lvl.seq.value));
                        continue;
                    }
                    /* §3.2.15's ELEMENT CONVERSION — the brand test, which runs none of the page's code, so
                       the cursor's next pull follows it in the same step. */
                    if (t == IDL_SEQUENCE_INTERFACE) {
                        DCHECK(idl_arg_iface_stated(m, ti),
                               "an interface-sequence argument was declared with no interface to brand against "
                               "— idl_iface_brand (a class) or idl_arg_iface (a predicate and the identifier) "
                               "is the other half of that type");
                        if (!idl_arg_implements(ctx, m, ti, s->dw.lvl.seq.value)) {
                            JS_ThrowTypeError(ctx, "an element of argument %d does not implement %s",
                                              s->i + 1, idl_arg_iface_subject(m, ti));
                            return JS_STEP_ABRUPT;
                        }
                        idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++, JS_DupValue(ctx, s->dw.lvl.seq.value));
                        continue;
                    }
                    /* `BlobPart` is `(BufferSource or Blob or USVString)`, and its rule is a BRAND test: a
                       BufferSource and a Blob cross as themselves, everything else takes the USVString arm,
                       whose ToString is the page's code. Stated once, here, like BodyInit's.
                       IT IS THE BLOBPART TYPE'S AND NOT THE LOOP'S: a `sequence<DOMString>` holding a Blob has
                       one element type and it is a string, so that element ToStrings to "[object Blob]" rather
                       than crossing as an interface the declaration never named. */
                    if (t == IDL_SEQUENCE_BLOBPART && blob_is(s->dw.lvl.seq.value)) {
                        idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++, JS_DupValue(ctx, s->dw.lvl.seq.value));
                        continue;
                    }
                    /* THE BUFFERSOURCE ARM IS SPLIT OUT FROM THE BLOB ARM BECAUSE §3.2.25 DOES NOT HAND BACK
                       THE OBJECT HERE — its buffer clauses say "return the result of CONVERTING V to
                       ArrayBuffer" and "…to that type", so §3.2.26 Buffer source types' own conversion runs
                       on this element, refusals included. A Blob is not a buffer source and must not be asked
                       either question. */
                    if (t == IDL_SEQUENCE_BLOBPART &&
                        (JS_IsArrayBuffer(s->dw.lvl.seq.value) || JS_GetTypedArrayType(s->dw.lvl.seq.value) >= 0 ||
                         JS_IsDataView(s->dw.lvl.seq.value))) {
                        if (idl_buffer_source_refuse(ctx, s->dw.lvl.seq.value, "BlobPart",
                                                     /* §4.2 BufferSource carries neither §3.3 attribute */
                                                     false, false))
                            return JS_STEP_ABRUPT;
                        idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++, JS_DupValue(ctx, s->dw.lvl.seq.value));
                        continue;
                    }
                    s->dw.lvl.seq_phase = 2;
                }
                /* §3.2.7 `double` AS AN ELEMENT CONVERSION — ToNumber, which is the page's `valueOf`, so it
                   is a request and its own rest point exactly as the ToString arm below is. The RESTRICTED
                   type's refusal of a non-finite value belongs here and not to whichever algorithm reads the
                   list: `sequence<double>` is what the IDL declares, and `[Infinity]` is a TypeError before
                   any step of the caller runs. */
                if (t == IDL_SEQUENCE_DOUBLE) {
                    double d = 0.0;

                    DCHECK(s->dw.lvl.seq_phase == 2, "the sequence conversion resumed at a phase it never parks in");
                    r = step_todouble_run(ctx, &s->hdr, s->dw.lvl.seq.value, cb_result, &d, out_cb, out_argc);
                    cb_result = JS_UNDEFINED;
                    if (r > 0) return r;
                    if (r < 0) return JS_STEP_ABRUPT;
                    if (!isfinite(d)) {
                        JS_ThrowTypeError(ctx, "an element of argument %d is not a finite double", s->i + 1);
                        return JS_STEP_ABRUPT;
                    }
                    idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++, JS_NewFloat64(ctx, d));
                    s->dw.lvl.seq_phase = 1;
                    continue;
                }
                /* §3.2.6 `unsigned long` AS AN ELEMENT CONVERSION — the same ToNumber request the arm
                   above makes, and then the OPPOSITE answer to a value outside the type: §3.2.6's steps are
                   "If x is NaN, +0, −0, +∞, or −∞, then return +0" and "Set x to x modulo 2^32", so there is
                   no refusal at all and `[Infinity, -1]` is « 0, 4294967295 ». Writing `isfinite` here — the
                   line directly above, which is the natural thing to copy — would be a TypeError the standard
                   does not have, on the one element shape a page is most likely to reach it with. */
                /* §3.2.8 `unrestricted double` AS AN ELEMENT CONVERSION: the same ToNumber request with no
                   refusal, and an unknown element crossing as itself, as it does at an argument position. */
                if (t == IDL_SEQUENCE_UNRESTRICTED_DOUBLE) {
                    double d = 0.0;

                    DCHECK(s->dw.lvl.seq_phase == 2, "the sequence conversion resumed at a phase it never parks in");
                    if (concolic_is(s->dw.lvl.seq.value)) {
                        JS_FreeValue(ctx, cb_result);
                        cb_result = JS_UNDEFINED;
                        idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++,
                                             JS_DupValue(ctx, s->dw.lvl.seq.value));
                        s->dw.lvl.seq_phase = 1;
                        continue;
                    }
                    r = step_todouble_run(ctx, &s->hdr, s->dw.lvl.seq.value, cb_result, &d, out_cb, out_argc);
                    cb_result = JS_UNDEFINED;
                    if (r > 0) return r;
                    if (r < 0) return JS_STEP_ABRUPT;
                    idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++, JS_NewFloat64(ctx, d));
                    s->dw.lvl.seq_phase = 1;
                    continue;
                }
                if (t == IDL_SEQUENCE_UNSIGNED_LONG) {
                    double d = 0.0;

                    DCHECK(s->dw.lvl.seq_phase == 2, "the sequence conversion resumed at a phase it never parks in");
                    r = step_todouble_run(ctx, &s->hdr, s->dw.lvl.seq.value, cb_result, &d, out_cb, out_argc);
                    cb_result = JS_UNDEFINED;
                    if (r > 0) return r;
                    if (r < 0) return JS_STEP_ABRUPT;
                    idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++,
                                         JS_NewUint32(ctx, (uint32_t)idl_integer_of(IDL_UNSIGNED_LONG, d)));
                    s->dw.lvl.seq_phase = 1;
                    continue;
                }
                if (t == IDL_SEQUENCE_ENUM && concolic_is(s->dw.lvl.seq.value)) {
                    JSValue str = JS_UNDEFINED;
                    char subj[96];

                    DCHECK(s->dw.lvl.seq_phase == 2, "the sequence conversion resumed at a phase it never parks in");
                    JS_FreeValue(ctx, cb_result);
                    cb_result = JS_UNDEFINED;
                    snprintf(subj, sizeof subj, "argument %d of %s", s->i + 1, m->name);
                    r = idl_seq_enum_element(ctx, &s->hdr, s->dw.lvl.seq.value, idl_arg_enum_values(m, ti),
                                             s->dw.ask, sizeof s->dw.ask, s->dw.lvl.seq_n, subj, &str);
                    if (r > 0) return r;
                    if (r < 0) return JS_STEP_ABRUPT;
                    idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++, str);
                    s->dw.lvl.seq_phase = 1;
                    continue;
                }
                {
                    JSValue str = JS_UNDEFINED;
                    DCHECK(s->dw.lvl.seq_phase == 2, "the sequence conversion resumed at a phase it never parks in");
                    r = step_tostring_run(ctx, &s->hdr, s->dw.lvl.seq.value, cb_result, &str, out_cb, out_argc);
                    cb_result = JS_UNDEFINED;
                    if (r > 0) return r;
                    if (r < 0) return JS_STEP_ABRUPT;
                    /* THE SCALAR VALUE CONVERSION BELONGS TO THE ELEMENT TYPE. `BlobPart`'s string arm is a
                       USVString, so §3.2.12 replaces its lone surrogates; a `sequence<DOMString>`'s element is
                       a DOMString and an enumeration's is §3.2.18's own ToString, and both keep them.
                       IT IS ASKED POSITIVELY AND IT USED TO BE ASKED AS `t != IDL_SEQUENCE_DOMSTRING`, which
                       is a NEGATIVE test over a set that grows: every sequence row added afterwards silently
                       inherited a §3.2.12 conversion its element type never asked for, and the row that would
                       have inherited it is the one directly below. A test naming the type that DOES want it
                       cannot go wrong that way. */
                    if (t == IDL_SEQUENCE_BLOBPART) {
                        str = JS_ToScalarValueString(ctx, str);   /* §3.2.12: lone surrogates become U+FFFD */
                        if (JS_IsException(str)) return JS_STEP_ABRUPT;
                    }
                    /* §3.2.18's ELEMENT CONVERSION, STEP 2 — "If S is not one of E's enumeration values, then
                       throw a TypeError", over the string step 1's ToString just produced. It runs none of the
                       page's code, so it is decided here rather than being a rest point of its own; and it is
                       decided BEFORE the cursor's next pull, which is §3.2.21.1's own order (the element
                       conversion is step 3.3 of the repeat loop, after step 3.1's IteratorStepValue and before
                       the next iteration's) and is observable to a page whose iterator has side effects. */
                    if (t == IDL_SEQUENCE_ENUM &&
                        idl_enum_check(ctx, str, idl_arg_enum_values(m, ti), "argument") < 0) {
                        /* The string is this block's, not yet handed to the list — the abrupt return below
                           discharges everything the STATE owns and knows nothing about a local. */
                        JS_FreeValue(ctx, str);
                        return JS_STEP_ABRUPT;
                    }
                    idl_list_put(ctx, s->dw.lvl.seq_list, s->dw.lvl.seq_n++, str);
                    s->dw.lvl.seq_phase = 1;
                }
            }
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            *slot = s->dw.lvl.seq_list;
            s->dw.lvl.seq_list = JS_UNDEFINED;
            s->dw.lvl.seq_n = 0;
            s->dw.lvl.seq_phase = 0;
            goto placed;
        }

        /* §3.2.15's INTERFACE type: the brand test, once, so no body performs it — and a value that is not one
           is a TypeError BEFORE the algorithm's step 1, which is what `walker.currentNode = null` asserts. */
        if (t == IDL_INTERFACE) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            DCHECK(idl_arg_iface_stated(m, ti),
                   "an interface-typed argument was declared with no interface to brand against — "
                   "idl_iface_brand (a class) or idl_arg_iface (a predicate and the identifier) is the other "
                   "half of that type");
            if (!idl_arg_implements(ctx, m, ti, a)) {
                JS_ThrowTypeError(ctx, "argument %d does not implement %s", s->i + 1,
                                  idl_arg_iface_subject(m, ti));
                return JS_STEP_ABRUPT;
            }
            *slot = JS_DupValue(ctx, a);
            goto placed;
        }

        /* §3.2.16's NULLABLE CALLBACK INTERFACE: null and undefined are the IDL null, ANY object crosses as
           itself (its operation is read off it by name, so it need not be callable), and a primitive is a
           TypeError. */
        if (t == IDL_CALLBACK_INTERFACE_NULLABLE) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            if (JS_IsNull(a) || JS_IsUndefined(a)) {
                *slot = JS_NULL;
                goto placed;
            }
            if (!JS_IsObject(a)) {
                JS_ThrowTypeError(ctx, "argument %d is not an object and cannot be a callback interface",
                                  s->i + 1);
                return JS_STEP_ABRUPT;
            }
            *slot = JS_DupValue(ctx, a);
            goto placed;
        }

        /* §3.2.26 Buffer source types, over §4.2's `BufferSource`: the brand test, once, so no body performs
           it. (The number was §3.2.25 here, which is `Union types` — see the row's own comment in the header.) */
        if (t == IDL_BUFFERSOURCE) {
            if (!JS_IsArrayBuffer(a) && JS_GetTypedArrayType(a) < 0 && !JS_IsDataView(a)) {
                JS_FreeValue(ctx, cb_result);
                JS_ThrowTypeError(ctx, "the argument is not a BufferSource");
                return JS_STEP_ABRUPT;
            }
            if (idl_buffer_source_refuse(ctx, a, "BufferSource", false, false)) {
                JS_FreeValue(ctx, cb_result);
                return JS_STEP_ABRUPT;
            }
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            *slot = JS_DupValue(ctx, a);
            goto placed;
        }

        /* §3.2.26 Buffer source types, over §4.1's `ArrayBufferView`: the SAME brand test WITHOUT the
           ArrayBuffer arm, which is the whole of the difference between the two typedefs. §4.1 lists the
           thirteen view types — the nine integer typed arrays, the three float ones and DataView — and every
           one of them crosses here as itself; a member that accepts only some of them takes that refusal in
           its own algorithm, where the standard puts it (Web Cryptography §10.1.1 step 1's TypeMismatchError),
           and NOT here, because the two throws are different exceptions a page tells apart. */
        if (t == IDL_ARRAYBUFFERVIEW) {
            if (JS_GetTypedArrayType(a) < 0 && !JS_IsDataView(a)) {
                JS_FreeValue(ctx, cb_result);
                JS_ThrowTypeError(ctx, "the argument is not an ArrayBufferView");
                return JS_STEP_ABRUPT;
            }
            if (idl_buffer_source_refuse(ctx, a, "ArrayBufferView", false, false)) {
                JS_FreeValue(ctx, cb_result);
                return JS_STEP_ABRUPT;
            }
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            *slot = JS_DupValue(ctx, a);
            goto placed;
        }

        /* §3.2.26 Buffer source types over ONE of its twelve typed arrays — the arm the two above cannot
           express, because its step 2 tests [[TypedArrayName]] "with a value equal to T's name" and T is what
           the POSITION declares. Every step is here in the standard's own order: step 2's brand, then steps 3
           and 4 through the same refusal the two rows above use, each conditioned on the §3.3 attribute this
           position states rather than on this file's opinion of what the platform contains. */
        if (t == IDL_TYPED_ARRAY) {
            const IdlTypedArrayDecl *d;

            DCHECK(m->arg_views != NULL && ti >= 0 && m->arg_views[ti].kind >= 0,
                   "an IDL_TYPED_ARRAY position reached its conversion with no typed array declared — §3.2.26 "
                   "step 1 is \"let T be the IDL type V is being converted to\", and idl_args_seal asserts "
                   "every such position states its T with idl_typed_array, so this member was declared after "
                   "the platform was sealed");
            d = &m->arg_views[ti];
            /* STEP 2, AND IT IS THE WHOLE BRAND TEST. A DataView has no [[TypedArrayName]] at all and every
               other typed array's is a different name, so one comparison answers for all thirteen view types
               §4.1 lists and for the two buffers §4.2 adds — `enc.encodeInto("x", new Float64Array(1))` is a
               TypeError from the TYPE, where "is it a typed array" admitted it and let the algorithm write
               bytes into a view whose elements are eight of them. */
            if (JS_GetTypedArrayType(a) != d->kind) {
                JS_FreeValue(ctx, cb_result);
                JS_ThrowTypeError(ctx, "the argument is not a %s", idl_typed_array_name(d->kind));
                return JS_STEP_ABRUPT;
            }
            if (idl_buffer_source_refuse(ctx, a, idl_typed_array_name(d->kind),
                                         d->allow_shared, d->allow_resizable)) {
                JS_FreeValue(ctx, cb_result);
                return JS_STEP_ABRUPT;
            }
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            *slot = JS_DupValue(ctx, a);
            goto placed;
        }

        /* `BodyInit?`: null and undefined are the IDL null; a BufferSource crosses as itself; anything else
           is the union's USVString arm. The brand test is the union's own rule, stated once. */
        if (t == IDL_BODYINIT_NULLABLE) {
            if (JS_IsNull(a) || JS_IsUndefined(a)) {
                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                *slot = JS_NULL;
                goto placed;
            }
            if (idl_bodyinit_arm(ctx, a, &t) < 0) {
                JS_FreeValue(ctx, cb_result);
                return JS_STEP_ABRUPT;
            }
        }

        /* `(BufferSource or Blob or USVString)`: a buffer source or a Blob crosses as itself (Web IDL §3.2.25
           steps 4, 6, 8 and 9); every other value is step 15's USVString. */
        if (t == IDL_BUFFERSOURCE_OR_BLOB_OR_USVSTRING) {
            if (JS_IsArrayBuffer(a) || JS_GetTypedArrayType(a) >= 0 || JS_IsDataView(a)) {
                if (idl_buffer_source_refuse(ctx, a, "BufferSource", false, false)) {
                    JS_FreeValue(ctx, cb_result);
                    return JS_STEP_ABRUPT;
                }
                t = IDL_ANY;
            } else {
                t = blob_is(a) ? IDL_ANY : IDL_USVSTRING;
            }
        }

        /* `(CSSOMString or BufferSource)`: a buffer source converts as one; EVERYTHING else — null and
           undefined included, since this union names no nullable type and no Object arm a plain object can
           take — falls to §3.2.25 step 15's string arm. The brand test and the §3.2.26 refusal behind it are
           the union's own rule stated once; see the row's comment in the header for why an unknown takes the
           string arm rather than forking. */
        if (t == IDL_STRING_OR_BUFFERSOURCE) {
            if (JS_IsArrayBuffer(a) || JS_GetTypedArrayType(a) >= 0 || JS_IsDataView(a)) {
                if (idl_buffer_source_refuse(ctx, a, "BufferSource", false, false)) {
                    JS_FreeValue(ctx, cb_result);
                    return JS_STEP_ABRUPT;
                }
                t = IDL_ANY;
            } else {
                t = IDL_DOMSTRING;
            }
        }

        /* `(File or USVString or FormData)?`: the same shape as BodyInit's, over the arms HTML §4.13.7.3
           names. A plain Blob is not one of them, so it takes the USVString arm and stringifies. */
        if (t == IDL_FORMVALUE_NULLABLE) {
            if (JS_IsNull(a) || JS_IsUndefined(a)) {
                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                *slot = JS_NULL;
                goto placed;
            }
            t = (blob_file_name_of(a) != NULL || form_data_is(a)) ? IDL_ANY : IDL_USVSTRING;
        }

        /* `DOMString?` and `USVString?`: null AND undefined become the IDL null before any ToString is
           reached; what survives takes the un-nullable type's own conversion. */
        if (t == IDL_DOMSTRING_NULLABLE || t == IDL_USVSTRING_NULLABLE) {
            if (JS_IsNull(a) || JS_IsUndefined(a)) {
                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                *slot = JS_NULL;
                goto placed;
            }
            t = (t == IDL_DOMSTRING_NULLABLE) ? IDL_DOMSTRING : IDL_USVSTRING;
        }

        /* `double?` and `long long?`: Web IDL §3.2.20 Nullable types step 3, "if V is null or undefined, then
           return the IDL nullable type T? value null"; what survives takes the inner type's own conversion. */
        if (idl_numeric_nullable_inner(t) != IDL_ANY) {
            if (JS_IsNull(a) || JS_IsUndefined(a)) {
                JS_FreeValue(ctx, cb_result);
                cb_result = JS_UNDEFINED;
                *slot = JS_NULL;
                goto placed;
            }
            t = idl_numeric_nullable_inner(t);
        }

        /* [LegacyNullToEmptyString]: null becomes "" rather than "null", and it is part of the TYPE — the
           declaration says so, so no body has to remember it. */
        if (t == IDL_DOMSTRING && m->null_to_empty && JS_IsNull(a)) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            *slot = JS_NewStringLen(ctx, "", 0);
            goto placed;
        }
        if (t == IDL_ANY) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            *slot = JS_DupValue(ctx, a);   /* no conversion: it crosses as itself */
            goto placed;
        }
        if (t == IDL_BOOLEAN) {
            int res = 0;

            /* Web IDL §3.2.3 boolean: "Let x be the result of computing ToBoolean(V)" then "Return the IDL
               boolean value that is the one that represents the same truth value as the JavaScript Boolean
               value x". ToBoolean runs none of the page's code, but the ARGUMENT still crosses CONVERTED:
               `toggle(t, 1)` forces on, and a body that got the 1 would have to remember to coerce it.
               AND OVER UNKNOWN EXTERNAL INPUT §3.2.3 IS A FORK, NOT A COERCION — this position is the ONE
               place that fact can be acted on, which is why it is here and not in the forty-odd bodies that
               read a boolean argument. ECMAScript §7.1.2 ToBoolean ( arg ) ends "Return true", and a concolic
               wears an ordinary Object (solver/concolic.c installs one so a method on an unknown yields
               another unknown instead of throwing), so the coercion answered `true` for every unknown there
               has ever been — `el.hidden = flags.beta`, `node.cloneNode(cfg.deep)`, `xhr.open(m, u, cfg.sync)`
               each ran one world and deleted the other with nothing to say so. That is the SAME defect
               §3.2.25's arm had three hundred lines up, one type below it: a conversion answering from the
               REPRESENTATION rather than from the page's value, which is not a coarse answer but a DECIDED
               one.
               CROSSING IS NOT THE CURE HERE, AND THAT IS WHAT SEPARATES THIS TYPE FROM EVERY STRING AND
               NUMBER ABOVE. A crossed DOMString reaches a body that asks it for its bytes and carries the
               taint to a sink; a boolean's only consumer is CONTROL FLOW, so a crossed one has nowhere to go
               but a `JS_ToBool` in some body — the collapse moved, not removed. See idl_args.h's
               IDL_CONCOLIC_FORKS.
               IT IS THE BRANCH SEAM AND NOT THE OUTCOME SEAM, WHICH IS WHY THIS IS step_tobool_run AND NOT THE
               step_fork_run THE UNION ARM ABOVE USES. quickjs-step.h states the rule at both: a ToBoolean is
               the SAME PREDICATE `if (p)` asks about, keyed by the value's own branch identity, so
               `if (cfg.on)` and `el.classList.toggle(t, cfg.on)` are ONE gate and one constraint entry. Asked
               at the outcome seam this would file a second, independent entry over one predicate — a flow that
               had already pinned `cfg.on` would fork again and stand on two arms contradicting each other —
               and it would record NONE of what a branch records, so an @H parameter the page had gated would
               print with no domain at all. The union arm above is genuinely the other question: which of the
               conversion's OWN completions this position reaches, which no `if` in the page ever asks.
               NOTHING IS NUMBERED HERE, and that is a consequence of the seam rather than an omission. A truth
               value has exactly two completions and the arm a real session takes is computed by the branch
               seam out of the value's own example, so this site declares neither an ordering nor a `real`;
               step_tobool_run hands back 0 or 1 and they mean false and true.
               A VALUE THE PAGE DETERMINED TAKES §7.1.2 ITSELF, inside that same call, with no request and no
               fork — so there is no `concolic_is` predicate at this call site, because there is no second path
               for one to select. */
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            /* THE SITE AND THE RULE ARE TWO HALVES OF ONE STATEMENT, and this is the half that can still be
               checked — asked only on the unknown path it could never fire, because a boolean whose rule said
               CROSSES would be swallowed by the pass-through hundreds of lines up and this branch would simply
               go unvisited. Asked here it fires on the FIRST boolean conversion of any kind, which is what
               makes a header edit that puts IDL_BOOLEAN back under `default:` a crash rather than a silent
               return to pinning every unknown flag to `true`. */
            DCHECK(idl_concolic_rule(IDL_BOOLEAN) == IDL_CONCOLIC_FORKS,
                   "§3.2.3's conversion asks §7.1.2 ToBoolean at the branch seam for unknown input while "
                   "idl_args.h no longer declares IDL_BOOLEAN as a type that forks — the pass-through above "
                   "would then cross an unknown boolean as itself, this ask would never be reached, and every "
                   "`JS_ToBool` in every body that reads a boolean argument would answer `true` again with "
                   "nothing to say so");
            /* §3.6 step 15.4.2's "missing" is placed rather than coerced, and it is placed BEFORE the coercion
               because it is not a value: a required position handed `undefined` is what §3.2.3 converts (to
               false, which is what every body's own `JS_ToBool` of the placed undefined already answers), and
               an ABSENT one is what a body tells apart with idl_arg_given.
               THE `argc` TEST THAT STOOD HERE WAS THE WRONG INSTRUMENT AND IS RETIRED. `argc` is how many
               values the page passed, extended over the defaulted and dictionary positions behind them; §3.6
               step 15.4.2 appends "missing" for a position the page reached and passed `undefined` at, so the
               count answers "given" for exactly the call the standard says is not. */
            if (JS_IsUndefined(a)) { *slot = JS_UNDEFINED; goto placed; }
            r = step_tobool_run(ctx, &s->hdr, a, "Web IDL §3.2.3 boolean", &res);
            if (r) return r;
            DCHECK(res == 0 || res == 1,
                   "§3.2.3's conversion came back with something that is neither of the two truth values a "
                   "boolean has — the two worlds a flag names are all there are, and a third is a world "
                   "nothing can be in");
            *slot = JS_NewBool(ctx, res);
            goto placed;
        }
        if (t == IDL_OBJECT_NULLABLE) {
            /* §3.2.16 `object`: "If Type(V) is not Object, then throw a TypeError." §3.2.20's nullable wrapper
               puts null and undefined ahead of that as the IDL value null. Nothing is READ, so no page code
               runs — which is why the refusal is the TYPE's and not a body's. */
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            if (JS_IsUndefined(a) || JS_IsNull(a)) { *slot = JS_NULL; goto placed; }
            if (!JS_IsObject(a)) {
                JS_ThrowTypeError(ctx, "argument %d is not an object", s->i + 1);
                return JS_STEP_ABRUPT;
            }
            *slot = JS_DupValue(ctx, a);
            goto placed;
        }
        if (idl_is_numeric(t)) {
            double num;   /* see the dictionary member's arm: a local, because a park writes nothing */

            r = step_todouble_run(ctx, &s->hdr, a, cb_result, &num, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
            *slot = idl_num_of(ctx, t, num);
            if (JS_IsException(*slot)) {   /* §3.2.7's restricted double refused the value */
                *slot = JS_UNDEFINED;
                return JS_STEP_ABRUPT;
            }
            goto placed;
        }
        if (t == IDL_CALLBACK) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            if (!JS_IsUndefined(a) && !JS_IsFunction(ctx, a)) {
                JS_ThrowTypeError(ctx, "argument %d is not callable", s->i + 1);
                return JS_STEP_ABRUPT;
            }
            *slot = JS_DupValue(ctx, a);
            goto placed;
        }
        if (t == IDL_ENUM && concolic_is(a)) {
            /* WEB IDL §3.2.18 ENUMERATION TYPES AT AN ARGUMENT POSITION HANDED UNKNOWN EXTERNAL INPUT — the
               position half of the answer the dictionary member loop gives, and it is HERE, below the
               pass-through, because the pass-through no longer crosses this type: idl_concolic_rule answers
               FORKS for it, so a concolic reaches the tail and the ToString below has no String to produce for
               one. Without this arm it would return JS_STEP_UNKNOWN and the position would be PLACED
               UNCONVERTED, which is the silent shape rather than the loud one — the same thing that happens
               today, one line lower and with nothing to say so.
               ITS WORLDS ARE THE DECLARATION'S, WHICH IS WHY THIS IS THE ONE PLACE THE FACT CAN BE ACTED ON:
               `E` is stated per POSITION by idl_arg_enum, so the forty-odd bodies that read an enumeration
               argument hold the string and not the list. `history.scrollRestoration = cfg.mode` is the
               ordinary spelling — "auto" and "manual" are two documents' worth of behaviour, and picking one
               for a value nothing is known about deletes the other.
               THE ASK NAMES THE POSITION AND THE MEMBER, for the reason the dictionary arm's does: one machine
               makes many of these, so a member declaring two enumeration arguments would otherwise give both
               one fork_ask_key and a resume would consume one ask's answer at the other's call site. It is
               composed into the conversion's own scratch buffer, which is where an outstanding fork's `op` has
               to live — see IdlDictWalk::ask, and see it for why one buffer serves all three asks. */
            JSValue chosen = JS_UNDEFINED;
            bool not_a_value = false;
            char subj[96];

            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            DCHECK(idl_arg_enum_values(m, ti) != NULL,
                   "an argument declared Web IDL §3.2.18's enumeration with no value list — the list IS the "
                   "type, and over unknown external input it is also the set of worlds to fork over; "
                   "idl_arg_enum is where a position states it");
            snprintf(s->dw.ask, sizeof s->dw.ask,
                     "Web IDL §3.2.18 enumeration argument %d of %s", s->i + 1, m->name);
            r = idl_enum_fork(ctx, &s->hdr, a, s->dw.ask, idl_arg_enum_values(m, ti), &chosen, &not_a_value);
            if (r > 0) return r;   /* parked ON THIS ARGUMENT, or forked at it */
            if (r < 0) return JS_STEP_ABRUPT;
            if (not_a_value && m->attribute_setter) return idl_setter_enum_ignored(ctx, s, out_cb, out_argc);
            if (not_a_value) {
                snprintf(subj, sizeof subj, "argument %d", s->i + 1);
                idl_enum_refuse(ctx, subj);
                return JS_STEP_ABRUPT;
            }
            *slot = chosen;
            goto placed;
        }
        DCHECK(t == IDL_DOMSTRING || t == IDL_BYTESTRING || t == IDL_USVSTRING || t == IDL_ENUM,
               "an IDL argument was declared with a type this machine does not convert");
        r = step_tostring_run(ctx, &s->hdr, a, cb_result, slot, out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;          /* parked ON THIS ARGUMENT; the resume comes back to it */
        if (r < 0) return JS_STEP_ABRUPT;
        if (t == IDL_BYTESTRING && idl_bytestring_check(ctx, *slot) < 0) return JS_STEP_ABRUPT;
        /* §3.2.18's enumeration at a position, over the string ToString produced, against the declaration's
           list. It is part of the type, so it is here and not in a body. An attribute setter is the one place
           the rule differs: `history.scrollRestoration = "bogus"` is ignored, not a TypeError. */
        if (t == IDL_ENUM && m->attribute_setter) {
            int has = idl_enum_has(ctx, *slot, idl_arg_enum_values(m, ti));
            if (has < 0) return JS_STEP_ABRUPT;
            if (!has) return idl_setter_enum_ignored(ctx, s, out_cb, out_argc);
        }
        if (t == IDL_ENUM && idl_enum_check(ctx, *slot, idl_arg_enum_values(m, ti), "argument") < 0)
            return JS_STEP_ABRUPT;
        if (t == IDL_USVSTRING) {
            *slot = JS_ToScalarValueString(ctx, *slot);
            if (JS_IsException(*slot)) return JS_STEP_ABRUPT;
        }
    placed:
        if (m->variadic) {
            idl_list_put(ctx, s->conv, (uint32_t)s->i, s->vstage);
            s->vstage = JS_UNDEFINED;
        }
        /* THE UNION'S ARM IS PER POSITION — the same reason the store above is per position. Two
           `(DOMString or sequence<DOMString>)` arguments in one member each ask their own value. §3.6 step
           12's overload arm is per position for the identical reason, and keeps its own byte because a
           dictionary it resolved to would otherwise clear the union's out from under it. */
        s->dw.lvl.uni_phase = IDL_UNI_ASK;
        s->ovl_phase = IDL_UNI_ASK;
        s->i++;
    }

    /* THE PROLOGUE IS OVER, so the stage stops being this machine's and becomes the MEMBER'S. It is advanced
       here — at the one place the conversion loop is known to have finished — rather than by the body, because
       a body that had to remember to leave stage 1 behind is a body whose forgetting makes its first algorithm
       step indistinguishable from a suspension inside the page's `toString`. Every member passes through this
       line, including the ones whose bodies are plain C: the stage names where the machine is, and after this
       line the machine is inside the member. */
    if (s->hdr.stage == 1) s->hdr.stage = IDL_STEP_CREATE;
    if (s->hdr.stage == IDL_STEP_CREATE) {
        if (m->constructs) {
            DCHECK(!JS_IsUndefined(s->hdr.this_val), "a Web IDL constructor reached §3.8's create with no "
                                                     "NewTarget — §3.7.1 step 2 refuses that at stage 0");
            r = idl_create_prototype(ctx, s, cb_result, out_cb, out_argc);
            cb_result = JS_UNDEFINED;
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
        }
        s->hdr.stage = IDL_STEP_FIRST;
    }

    /* THE BODY RUNS HERE, NOT IN fini. Every declared argument is a real string now, so it has no user code
       left to reach — the claim the declaration makes. It cannot run in fini because the shared teardown
       releases hdr.this_val BEFORE calling it, so a body that reads the receiver there reads a freed value:
       the listener registration silently found no receiver and registered nothing, with no throw to show for
       it. A machine's fini may yield what it already computed; it may not compute. */
    /* THE BODY TAKES A CONTIGUOUS VECTOR, so a variadic member's converted arguments are copied out of the
       array into one. It lives only across the body call — the body cannot park, which is the whole reason
       this vector needs no ownership contract of its own; the array keeps owning the values. */
    if (m->variadic) {
        int k;
        /* Every converted argument reached the array, which is the one thing the single `placed:` store exists
           to guarantee — an arm that returns without going through it leaves a hole the body reads as
           undefined, and that is exactly what a missed one did. */
        {
            JSValue lv = JS_GetPropertyStr(ctx, s->conv, "length");
            uint32_t have = 0;
            JS_ToUint32(ctx, &have, lv);
            JS_FreeValue(ctx, lv);
            DCHECK((int)have == s->n,
                   "a variadic member converted fewer arguments than it was given — an arm of the conversion "
                   "returned without storing through `placed:`");
        }
        argv_vec = s->n ? js_malloc(ctx, sizeof(JSValue) * (size_t)s->n) : NULL;
        if (s->n && !argv_vec) { JS_FreeValue(ctx, cb_result); return JS_STEP_ABRUPT; }
        for (k = 0; k < s->n; k++) argv_vec[k] = JS_GetPropertyUint32(ctx, s->conv, (uint32_t)k);
    }
    /* WHAT MAKES idl_arg_given SOUND, ASSERTED WHERE THE BODY IS ABOUT TO READ IT. That accessor answers
       §3.6's "if X is given" off the VECTOR, because a plain body is handed nothing else — so it is right
       exactly while `undefined` at an OPTIONAL position means the special value "missing" and nothing else.
       The other direction is already assured at the placement site; this is the one that a new conversion can
       break, by producing an IDL value that IS `undefined` for an argument the page actually gave. It is
       scoped to the optional positions because those are the only ones §3.6 can append "missing" for: a
       REQUIRED position is always given, and an `any` at one legitimately holds the `undefined` the page
       passed, which is why idl_arg_given is a question about optional positions and says so.
       IF THIS FIRES, THE FIX IS NOT TO WIDEN THE SCOPE — it is that the type at that position now needs a
       representation for "missing" that is not `undefined`, and every body reading it needs to learn it. */
    {
        const JSValueConst *vec = (JSValueConst *)(argv_vec ? argv_vec : idl_args_vec(s));
        int fo = idl_first_optional(m, s), k;

        for (k = fo; k < s->n && k < idl_declared_positions(m); k++)
            DCHECK(((s->missing >> k) & 1u) || !JS_IsUndefined(vec[k]),
                   "an optional argument the page GAVE reached the body as `undefined` without §3.6 step "
                   "15.4.2 having appended \"missing\" for it — the vector is the only thing a plain body "
                   "reads, so idl_arg_given would report an argument that was passed as one that was not, and "
                   "the member would skip the step that position guards");
    }
    if (!m->step) JS_FreeValue(ctx, cb_result);
    if (m->step) {
        /* The member's own algorithm, as a machine. It is re-entered on every resume with `i == n`, so the
           conversion loop above is skipped and the resume lands back inside the body — which is what makes the
           body's stage the SECOND resume point of this machine, beside the argument cursor. */
        r = m->step->body(ctx, &s->hdr, idl_body_state(m, s), s->n,
                          (JSValueConst *)(argv_vec ? argv_vec : idl_args_vec(s)),
                          cb_result, &s->result, out_cb, out_argc);
        idl_free_vec(ctx, argv_vec, s->n);
        if (r < 0) {
            s->result = JS_UNDEFINED;
            DCHECK((!g_tree || !g_tree->recorded()) && !s->tree, IDL_TREE_THREW);
            s->ce_threw = 1;                              /* §4.13.6 step 2's catch */
            s->ce_exc = JS_GetException(ctx);
            return idl_ce_finish(ctx, s, JS_UNDEFINED, out_cb, out_argc);
        }
        /* A REQUEST carries operands in out_cb that only the driver's immediate read can honour, so the drain
           cannot come first there. No step body both mutates the tree and asks the page for something — and if
           one ever does, its steps would run AFTER that page code, which is the ordering §4.2.3 forbids. */
        if (r > 0 && r != JS_STEP_YIELD) {
            DCHECK((!g_tree || !g_tree->recorded()) && (r == JS_STEP_FORK || !s->tree),
                   "a step body mutated the tree and then parked on the page's code — the insertion steps would "
                   "run after that code, which is not the order §4.2.3 states; split the mutation and the "
                   "request into two stages");
            return r;
        }
        if (r == 0) idl_create_place(ctx, s, m);
        idl_tree_take(ctx, s);
        s->tree_after_body = (r == 0);
        DCHECK(r != 0 || !idl_tree_held(s),
               "a member's body finished while standing where it forbids script — the batch it holds would be "
               "drained by no later step");
        /* JS_UNDEFINED IS THE WHOLE OF WHAT A FIRST ENTRY HAS TO SAY: the walk has just been handed its buffer
           and has made no request, so there is no completion owed to it. The re-entry above is the only site
           that ever carries one. */
        if (s->tree) {
            int d = idl_tree_held(s) ? idl_tree_drain_open(ctx, s, JS_UNDEFINED, out_cb, out_argc)
                                     : idl_tree_drain(ctx, s, JS_UNDEFINED, out_cb, out_argc);
            if (d) return d;
        }
        if (r) return r;
        return idl_ce_finish(ctx, s, JS_UNDEFINED, out_cb, out_argc);
    }
    s->result = m->setter
        ? m->setter(ctx, s->hdr.this_val, s->n > 0 ? *idl_arg_slot(m, s, 0) : JS_UNDEFINED, m->magic)
        : m->body(ctx, s->hdr.this_val, s->n,
                  (JSValueConst *)(argv_vec ? argv_vec : idl_args_vec(s)), m->magic);
    idl_free_vec(ctx, argv_vec, s->n);
    if (JS_IsException(s->result)) {
        s->result = JS_UNDEFINED;
        DCHECK(!g_tree || !g_tree->recorded(), IDL_TREE_THREW);
        s->ce_threw = 1;                                  /* §4.13.6 step 2's catch */
        s->ce_exc = JS_GetException(ctx);
        return idl_ce_finish(ctx, s, JS_UNDEFINED, out_cb, out_argc);
    }
    idl_create_place(ctx, s, m);
    idl_tree_take(ctx, s);
    s->tree_after_body = 1;
    /* JS_UNDEFINED for the reason the step-body entry above states: a walk that has just been handed its
       buffer is owed no completion. */
    if (s->tree) { int d = idl_tree_drain(ctx, s, JS_UNDEFINED, out_cb, out_argc); if (d) return d; }
    return idl_ce_finish(ctx, s, JS_UNDEFINED, out_cb, out_argc);
}

/* THE COMPLETION, AND THE TWO THINGS NO DECLARATION CAN CARRY — it neither restates the list nor discharges it.
 *
 * Every JSValue this machine owns — its result, its converted argument vector, its dictionary and sequence
 * cursors, its element-reaction queue, its nested conversion frames, and the member body's own state — is named
 * by js_idl_args_visit, because a deep fork has to take a second reference to each. So this function used to be
 * that same list written out a second time, in another order, forty lines long: exactly the pair this engine
 * forbids, where adding a field to a state creates an obligation in TWO places and nothing catches the one that
 * is missed. It had already been missed — querySelectorAll's collected-matches array was named by qs_visit and
 * freed by nothing, so every abandoned selector walk leaked its element wrappers, and the repair was to hand-add
 * the free to the second list, which left the next omission exactly as invisible.
 *
 * There is one list now. What remains here is only what a declaration cannot express: the POD cursors the
 * zeroed state reads as "nothing in flight", and the member's own `release`, whose contract is asserted below
 * rather than described. */
static JSValue idl_args_result(JSContext *ctx, void *st, bool take_result)
{
    JSIdlArgsState *s = st;
    JSValue r = take_result ? s->result : JS_UNDEFINED;
    const IdlMember *m;

    DCHECK(s->hdr.arg >= 0 && s->hdr.arg < g_n, "an IDL member's teardown ran with no pool entry behind it");
    m = idl_member(s->hdr.arg);
    /* HANDED OVER, so the declaration must not release it. Cleared BEFORE the discharge rather than after,
       because the discharge is the only thing that reads the slot. */
    if (take_result) s->result = JS_UNDEFINED;

    /* THE MEMBER'S OWN RELEASE GOES FIRST, AND IT TOUCHES NO SLOT THE DECLARATION NAMES. It runs first because
       the work it does is real algorithm work that READS what this machine owns — §4.13.4 step 14's "regardless
       of whether the above steps threw" lowers a flag off `s->registry` — and it may free only what the
       declaration does NOT name: a lexbor handle, a foreign C allocation, a flag its algorithm took. That
       split is measured, not trusted: freeing a declared value is silent both ways it can be written
       (free-and-null leaves the discharge a no-op; free-without-null makes the discharge the second free), so
       the declaration is folded into a number on each side of the call and the two must agree.
       WHAT THE FOLD MEASURES IS SLOT IDENTITY — the tag of every declared slot, and its payload where that is a
       pointer — AND IT IS DELIBERATELY NOT A REFERENCE COUNT. This bracket USED to fold the heap's count of
       every declared value and it could not mean what it said: a count records HOW MANY holders an object has
       and never WHICH, so a `release` that gives back SOMEBODY ELSE'S reference to an object a declared slot
       also names (§4.13.4's active custom element constructor map is keyed BY a constructor, and `C` is a
       declared value) moved it by exactly what a `release` discharging the declaration moved it by. Every
       completed `document.createElement` of a defined name aborted on that, and no measurement separates the
       two. So the rule this bracket states is the one it can actually decide: a `release` leaves every slot the
       declaration names naming the same thing. Free-and-null, replace and hand-over move the number;
       free-WITHOUT-null does not, and reaches the discharge as the second free where the allocator answers —
       the same trade quickjs.c's fold has always taken for a declared `buf`.
       IT THEREFORE DOES NOT FORBID a `release` from moving reference counts elsewhere in the agent's object
       graph.
       AND IT NAMES THE MEMBER, because this is the ONE point every declared member's teardown converges on: an
       assert stamped with this line and a remedy phrased as "release only what the declaration does not name"
       is an instruction with no object, and finding which of the platform's members it meant is a search of
       every declaration in the tree. The member's own algorithm string is the address. */
    if (m->step && m->step->release) {
#if APICLIENT_DEV
        uint64_t owned_before = JS_StepVisitOwnedFingerprint(ctx, m->step->visit, idl_body_state(m, st));
        uint64_t owned_after;
#endif
        m->step->release(ctx, idl_body_state(m, st));
#if APICLIENT_DEV
        owned_after = JS_StepVisitOwnedFingerprint(ctx, m->step->visit, idl_body_state(m, st));
        DCHECKF(owned_after == owned_before,
                "the `release` of %s (%s) left a slot its own `visit` names naming something else. The visit IS "
                "the one list of what the state owns and the teardown discharges it; a second list beside it "
                "leaks whatever the next field misses, and double-frees whatever this one did not null. Release "
                "only what the declaration does not name: a lexbor handle, a foreign C allocation, a flag to "
                "lower. This fold reads slot IDENTITY and never a reference count, so it is NOT reporting that "
                "the agent's object graph moved — one of the declaration's own slots was freed, nulled, "
                "replaced or handed over, and that slot is the thing to stop touching",
                m->name ? m->name : "an unnamed member",
                m->step->algorithm ? m->step->algorithm : "no algorithm declared");
#endif
    }

    /* AND THE ONE LIST IS DISCHARGED BY THE DRIVER, after this returns — tramp_step_state_free_1 reads
       js_idl_args_visit exactly as it reads every other machine's, so this function neither restates it nor
       calls it. It covers the whole state: the converted argument vector, every declared conversion frame, the
       sequence cursor and its collected elements, the drain buffer of an abandoned §4.2.3 walk, the
       element-reaction queue of a flow dropped mid-member, and — through its last line — the member body's own
       owned values. An abandoned queue's reactions die with the flow, which is what an abandoned flow means.
       The cursors below are what no declaration can carry: a zeroed state means "nothing in flight", and these
       are what say so. `ce_threw` is the epilogue's caught-completion flag, and the WALK's are its whole
       in-flight statement — `started` above all, because a §3.2.17 conversion abandoned mid-member (a throw
       from a `toString`, a flow dropped) leaves it set, and the walk's own start refuses to begin over one that
       is. It is cleared here and not freed here: the values it names are the driver's to discharge, through the
       one `visit` that named them — which is why the SEQUENCE CURSOR is left exactly as it stands: it is one of
       those values, and the driver's free visitor writes JS_UNDEFINED into each slot it releases. */
    idl_dict_walk_reset_cursors(&s->dw);
    s->ce_threw = 0;
    return r;
}

JSValue idl_dict_get(JSContext *ctx, JSValueConst dict, const char *name)
{
    if (!JS_IsObject(dict)) return JS_UNDEFINED;
    return JS_GetPropertyStr(ctx, dict, name);
}

/* …AND A BOOLEAN ONE IS A COERCION, WHICH IS WHY IT ASSERTS WHAT THE READ ABOVE DOES NOT.
   Web IDL §3.2.17 Dictionary types step 4.1.4.1 converts a `boolean` member by its declared type, which is
   Web IDL §3.2.3 boolean, which is ECMAScript §7.1.2 ToBoolean ( arg ). That conversion belongs to the
   MEMBER LOOP and it is performed there, over unknown external input as well as over a value the page
   determined: the loop asks step_tobool_run at the BRANCH seam, both worlds run, and what it places on the
   dictionary is a real `true` or a real `false`. So by the time a body reads a member, the fork has already
   happened and this reader has nothing left to decide.
   WHICH NARROWS WHAT THE REFUSAL BELOW MEANS TO TWO THINGS, NEITHER OF WHICH IS A MISSING FORK. It named a
   remedy once — declare the member a step machine and fork at its own stage — that is now both already built
   and at the wrong seam, so a reader who took it at its word would build a fork that exists.
   (1) THE OBJECT NEVER WENT THROUGH §3.2.17, so no conversion ran on anything it holds.
   (2) THE MEMBER IS NOT DECLARED A BOOLEAN in the IdlDictMember list this operation registered, so the loop
       had no §3.2.3 arm to take for it.
   A THIRD CASE STOOD HERE AND IS GONE BECAUSE THE THING IT ASKED FOR WAS BUILT: a no-default boolean read off
   an unknown SOURCE used to cross, since "the member is absent" was a world §3.2.3's two arms cannot express.
   The member loop asks §3.2.17 step 4.1.4's presence question itself now, so that member reaches its readers
   as a real truth value on the present arm and as an absence on the other, and there is no route left by
   which an unknown arrives here holding an unanswered presence question. Both remaining cases are declaration
   or builder defects. It stays a DCHECK rather than being deleted because nothing else tells them apart from
   a confident `true`.
   IT KEEPS THE CALLER'S ADDRESS for the reason idl_args.h states at the macro: one name (`composed`,
   `capture`) is declared by many dictionaries, and only the pair of the name and the site says which read it
   was. */
bool idl_dict_bool_at(JSContext *ctx, JSValueConst dict, const char *name, const char *file, int line)
{
    JSValue v = idl_dict_get(ctx, dict, name);
    bool b;

    DCHECKF(!concolic_is(v),
            "the boolean dictionary member `%s` read at %s:%d is UNKNOWN EXTERNAL INPUT, and ToBoolean below "
            "would pin it to `true` and delete the false world. Web IDL §3.2.17's member loop decides step "
            "4.1.4's PRESENCE at the outcome seam and then forks §3.2.3 at the branch seam, so a member that "
            "came through it is a real truth value or an absence and never this. Exactly two things put an "
            "unknown here, and both are declaration or builder defects rather than work owed at this read. "
            "(1) This object never went through §3.2.17 — fix whoever built it. (2) The IdlDictMember list "
            "this operation registered does not declare `%s` IDL_BOOLEAN / IDL_BOOLEAN_NO_DEFAULT — fix the "
            "declaration",
            name, file, line, name);
    b = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return b;
}

int idl_method_id(JSContext *ctx, const IdlArgType *types, int nargs, IdlBody body, int magic)
{
    return idl_method_id_dict(ctx, types, nargs, NULL, 0, body, magic);
}

int idl_method_id_ext(JSContext *ctx, const IdlArgType *types, int nargs, bool variadic, JSClassID iface,
                      IdlBody body, int magic)
{
    int id = idl_method_id_dict(ctx, types, nargs, NULL, 0, body, magic);

    /* ONE STATEMENT OF THE TAIL. It was written here as a field store and again nowhere else, which was fine
       while this was the only declaration form that could carry one; a step machine could not be variadic at
       all until idl_variadic existed, and two ways to say the same thing is how the two come to disagree. */
    if (variadic) idl_variadic();
    idl_member(g_n - 1)->iface = iface;
    return id;
}

/* THE ONE BUILDER EVERY DECLARED MEMBER GOES THROUGH, plain and step alike — because a definition must be
   COMPLETE at the single moment it is handed to the runtime, and the two entries below differ only in whether
   there is a step declaration to finish it with. `body` and `decl` are the two halves of "what runs once the
   conversions are done", and exactly one of them is given. */
static int idl_method_id_all(JSContext *ctx, const IdlArgType *types, int nargs,
                             const IdlDictMember *members, int nmembers, IdlBody body,
                             const IdlStepDecl *decl, int magic, bool one_dictionary_type)
{
    JSRuntime *rt = JS_GetRuntime(ctx);
    int idx, k;

    DCHECK(g_rt == NULL || g_rt == rt,
           "an IDL member was installed into a second runtime — its step ids belong to the first, and one WASM "
           "instance is one document");
    /* THE CEILING WAS ALSO A DETECTOR, and this is what it was really detecting. A member declared more than
       once — a per-wrapper install minting a definition per object — showed up as the pool filling, which is a
       number standing in for the actual invariant: a component DECLARES at init and installs from the cached
       id, so once the document's install is done no declaration can be correct. That is asserted directly now,
       which catches the same bug at the first repeat instead of the 384th and cannot be reached by a platform
       that simply has more members in it. */
    g_rt = rt;
    idx = g_n++;
    idl_pool_reserve(idx);   /* the pool grows to fit the platform; there is nothing here to run out of */
    DCHECK(nargs >= 0, "a member declared a negative number of argument positions");   /* 0 = a getter */
    DCHECK(nargs == 0 || types != NULL,
           "a member declared argument positions and named no types for them — the type list IS the declaration");
    idl_member(idx)->body          = body;
    idl_member(idx)->setter        = NULL;
    idl_member(idx)->null_to_empty = false;
    idl_member(idx)->nargs = nargs;
    /* NO OPTIONAL ARGUMENTS, stated in the member's OWN terms: one past its last position. There is nothing
       here to overflow and nothing to keep in step with a ceiling — see idl_optional_from. */
    idl_member(idx)->first_optional = nargs;
    /* §3.6's LENGTH-DIFFERING SPLIT, READ OFF THE TYPE LIST WHEREVER THE TYPE LIST CAN SAY — a union type at
       the split position states the position AND the second entry's type, so asking for the position again
       would be one fact stated twice and free to disagree. Where the two entries share their type there, the
       list cannot say and idl_overload_length_split_at does; the loop below leaves `split_at` at -1 for such a
       member and that declaration sets it, asserting first that this loop found nothing. `has_split` false is
       "this member declares none", which is nearly all of them, and the LONGER entry's optional index stays
       unset until idl_overload_split_optional_from states it — asserted at the seal, where every declaration
       exists and none can change again.
       THE POSITION IS SEEDED TO -1 AND THE BIT TO FALSE, WHICH ARE TWO SEEDS BECAUSE THEY ARE TWO FACTS: -1
       is a position a shorter entry that declares NOTHING really ends at, so it cannot also be the answer to
       "is there a split". */
    idl_member(idx)->split_at = -1;
    idl_member(idx)->has_split = false;
    idl_member(idx)->split_longer_optional = -1;
    /* §3.6's DISTINGUISHING ARGUMENT INDEX, READ OFF THE TYPE LIST ON THE SAME TERMS `split_at` IS — a
       value-resolved split row states the position and both entries' types at once, so the position is not a
       second number anybody writes down. A LENGTH-differing split names one too: at the arities both its
       entries reach they are equal-length tuples that differ at that position, which is exactly what step 8
       sets `d` to. The two coincide for such a member and do not for one whose types differ earlier, which is
       why the number is kept even where a `split_at` is also found. */
    idl_member(idx)->distinguishing = -1;
    for (k = 0; k < nargs; k++)
        if (idl_type_is_value_split(types[k]) || idl_type_is_length_split(types[k])) {
            DCHECK(idl_member(idx)->distinguishing < 0,
                   "a member declared TWO §3.6 distinguishing argument indices — step 8 sets ONE per arity, so "
                   "a second is a second answer to which entry survived and every position behind them would "
                   "be converted at whichever was found first");
            idl_member(idx)->distinguishing = k;
        }
    for (k = 0; k < nargs; k++)
        if (idl_type_is_length_split(types[k])) {
            DCHECK(!idl_member(idx)->has_split,
                   "a member declared TWO §3.6 length-differing overload splits — steps 3-4 remove entries by "
                   "one argument count, so a second split is a second answer to the same question and the "
                   "conversion would resolve every position against whichever was found first");
            idl_member(idx)->split_at = k;
            idl_member(idx)->has_split = true;
        }
    /* NO DECLARED DEFAULTS, which is what §3.6's absent rule is the answer for. The array is allocated by the
       first idl_arg_default this member makes, so a member with none costs nothing. */
    idl_member(idx)->arg_dflts = NULL;
    /* NO DECLARED TYPED ARRAYS, on the same terms: the array is allocated by the first idl_typed_array this
       member states, so a member with no IDL_TYPED_ARRAY position costs nothing and idl_args_seal reads the
       NULL as "none stated" — which is a defect only where the member's own types name one. */
    idl_member(idx)->arg_views = NULL;
    /* NO PER-POSITION INTERFACE STATED, on the same terms: the array is allocated by the first idl_arg_iface
       this member makes, and a NULL means every branding position of this member takes idl_iface_brand's one
       class. That is a STATEMENT and not a hole — the same one IdlDictMember::iface's zero makes — and
       idl_args_seal is what turns "neither was stated" into a crash. */
    idl_member(idx)->arg_ifaces = NULL;
    /* HOW MANY THE CALLER MUST PASS. §3.6 throws a TypeError before ANY conversion when a call has fewer
       arguments than the member has required ones — `new File()` throws rather than building a File with no
       bits. It is the same number `first_optional` already states, capped at what the IDL declares, so a member
       that never calls idl_optional_from requires every argument it listed. */
    idl_member(idx)->magic = magic;
    /* THE DECLARED TYPES, COPIED — the caller's array is usually a `static const` and sometimes a local (a
       setter declares one type on the stack), so the pool owns its own copy for the life of the runtime. The
       allocation failing is a member that cannot be declared, which is an API the page cannot call: a CHECK,
       fatal in release too, never a truncation to whatever would fit. */
    idl_member(idx)->types = NULL;
    if (nargs > 0) {
        idl_member(idx)->types = lexbor_malloc(sizeof(IdlArgType) * (size_t)nargs);
        CHECK(idl_member(idx)->types != NULL,
              "idl: OOM copying a member's declared argument types — a member that cannot be declared is an API "
              "the page cannot call");
        memcpy(idl_member(idx)->types, types, sizeof(IdlArgType) * (size_t)nargs);
    }
    idl_member(idx)->dict = members;
    idl_member(idx)->dict_n = 0;
    idl_member(idx)->dict_atoms = NULL;
    idl_member(idx)->conv_depth = 0;
    if (members) {
        int ndict = 0;
        for (k = 0; k < nargs; k++)
            if (idl_type_is_dictionary(types[k])) ndict++;
        /* THE SUBJECT IS HOW MANY CAN BE LIVE IN **ONE CALL**, NOT HOW MANY THE LIST NAMES. The cursor this
           protects is per-member and converts one dictionary at a time, and Web IDL converts arguments strictly
           left to right — so what must not happen is two dictionaries in one conversion, which for a member
           with ONE entry is two declared positions and is what this counted.
           A SPLIT MEMBER DECLARES ONE PER ENTRY AND REACHES ONE PER CALL. HTML §8.11.1 "The ImageData
           interface" names `optional ImageDataSettings settings = {}` at index 2 of its shorter constructor and
           at index 3 of its longer one; §3.6 steps 3-4 and step 12 leave exactly one entry standing before any
           position is converted, so index 2 is a dictionary only where index 3 is not reached and index 3 only
           where index 2 resolved to the other entry's `unsigned long`. Counting declared positions would have
           refused that member for a collision no call can have — and counting them WITHOUT this paragraph
           would have let a genuine second dictionary through on a member with no split, which is why the bound
           is stated per entry rather than simply raised. */
        DCHECK(ndict >= 1 && (one_dictionary_type || ndict <= (idl_member(idx)->distinguishing >= 0 ? 2 : 1)),
               "a member declared dictionary members but not exactly one dictionary argument per overload "
               "entry — the conversion cursor is per-member and Web IDL converts arguments left to right, so a "
               "second dictionary REACHABLE IN THE SAME CALL would read the first's names. A member with no "
               "§3.6 split has one entry and may name one; a member with a distinguishing argument index has "
               "two and may name one apiece");
        idl_member(idx)->dict_atoms = lexbor_malloc(sizeof(JSAtom) * (size_t)nmembers);
        CHECK(idl_member(idx)->dict_atoms, "idl: OOM interning a dictionary's member names");
        for (k = 0; k < nmembers; k++) {
            idl_dict_order_check(members, nmembers, k);
            idl_dict_default_check(&members[k]);
            idl_member(idx)->dict_atoms[k] = JS_NewAtom(ctx, members[k].name);
            /* A NESTED DICTIONARY is interned HERE, at the declaration, and so is every dictionary reachable
               from it: the conversion needs its member atoms live across a suspension, and the declaration is
               the last point at which the whole type tree is in hand. */
            if (members[k].dict) idl_dict_intern(ctx, members[k].dict);
        }
        idl_member(idx)->dict_n = nmembers;
        idl_member(idx)->conv_depth = (uint8_t)idl_members_depth(members, nmembers);
    }
    idl_member(idx)->step = decl;
    idl_member(idx)->steps = NULL;
    idl_member(idx)->nsteps = 0;
    idl_member(idx)->variadic = false;
    idl_member(idx)->iface = 0;
    /* NO RECEIVER INTERFACE STATED — see idl_implementation_check. Cleared here and never anywhere else, so a
       pool slot reused across a runtime cannot inherit the previous member's brand. */
    idl_member(idx)->this_is = NULL;
    idl_member(idx)->this_iface = NULL;
    /* NO PER-POSITION VALUE LIST STATED, on the same terms as the two arrays above: allocated by the first
       idl_arg_enum this member makes, so a member with no enumeration position costs nothing, and
       idl_args_seal is what turns "the type asks for one and none was stated" into a crash. */
    idl_member(idx)->arg_enums = NULL;
    /* THE STATE CARRIES THE MEMBER'S OWN ARGUMENT VECTOR AND NESTED-CONVERSION FRAMES, which is why its size is
       per-member and not a constant: a getter pays for neither, a fifteen-argument legacy initializer gets
       fifteen slots, and a member declaring a sequence-of-union type gets exactly the depth its declared type
       tree has. One statement of the layout (idl_off_body) computes both the size here and every offset the
       accessors read, so the definition and the reads cannot drift. */
    idl_def(idx)->size  = idl_off_body(nargs, idl_member(idx)->conv_depth);
    idl_def(idx)->step  = js_idl_args_step;
    idl_def(idx)->fini  = idl_args_result;
    idl_def(idx)->arg   = idx;
    idl_def(idx)->visit = js_idl_args_visit;
    idl_def(idx)->unforkable = js_idl_args_unforkable;
    idl_def(idx)->script_forbidden = js_idl_args_script_forbidden;
    /* EVERY DECLARED MEMBER CATCHES, AND IT CATCHES IN EXACTLY ONE PLACE. §4.13.6 step 1.3.1 says an upgrade
       reaction's throw is CAUGHT AND REPORTED and a callback reaction is invoked "with \"report\"" — so the
       epilogue every member ends through has an abrupt completion that is its own VALUE, and without this
       declaration one throwing custom element constructor tore the member down and dropped every reaction
       queued behind it. It is declared here for all members rather than per member because the epilogue is
       here for all members: a per-member opt-in would be a line to forget on the member that first needs it.
       Nowhere ELSE does this machine catch — an argument coercion's throw and the member body's own request
       propagate exactly as before, which js_idl_args_step_inner re-raises at its top. */
    idl_def(idx)->catches_abrupt = 1;
    /* The pool's own state is plain past what js_idl_args_visit names: positions, phases, the overload entry,
       the dictionary walk's borrowed statics (its declaration, interned names, narrowing) and its scratch
       `ask`, which only the header's fork_op borrows while a fork is in flight, never at rest. The member's
       body state is the member's own audit. */
    idl_def(idx)->plain_rest = !decl || decl->plain_rest;
    /* THE WHOLE DECLARATION, FINISHED BEFORE THE REGISTRATION — and "finished" has to mean the list the machine
       will actually rest against, not a placeholder that reads like one.
       This said "DECLARED BEFORE THE REGISTRATION, WHICH IS THE WHOLE POINT" while admitting in its own next
       sentence that "a step member's real list overwrites these below" — which is to say the runtime was handed
       IDL_PLAIN_ALGORITHM and the plain step list, checked THOSE, and then idl_method_id_step replaced both
       after the check had passed. Every step member's joined list therefore entered the runtime unexamined:
       js_step_def_check saw a list that no flow would ever rest against, and the one it would rest against was
       seen by nothing. That is worse than an unchecked join, because the check that ran reads as if it had
       covered it.
       So the declaration is completed HERE, in the one function every member is built by, and the state where a
       registered definition's declaration is later rewritten no longer exists to get wrong. */
    if (decl) {
        /* THE OWNERSHIP DECLARATION IS MANDATORY, asserted where the member enters the pool. It is the ONE
           list: the fork clones through it, the teardown releases through it, and the teardown's assert folds
           it to check that `release` left it alone. A member without one has a state whose values are invisible
           to all three at once, which is not "it owns nothing" — a member that owns nothing writes a visit that
           visits nothing, and that is one line. */
        DCHECK(decl->visit != NULL,
               "an IDL member declared a step body with no `visit` — the visit is the one list of what its "
               "state owns, so without it a deep fork hands two flows one state and the teardown frees none "
               "of it");
        DCHECK(decl->algorithm != NULL && decl->steps != NULL,
               "an IDL member declared a step body with no algorithm or no steps — a stage the driver asserts "
               "against needs both halves, and half a declaration names a resume point nothing can report");
        idl_def(idx)->size += decl->state_size;   /* after this machine's state AND its conversion frames */
        /* THE MEMBER'S STAGES, JOINED TO THIS MACHINE'S TWO ENDS — the one place a member's declaration and its
           definition are both in hand, so no member restates the prologue and none can index its own steps from
           the wrong base. A label colliding across the join is caught by js_step_labels_check on the line
           below, which is the first point the whole list exists. */
        {
            int n = 0, j;
            const char **all;

            while (decl->steps[n]) n++;
            all = lexbor_malloc(sizeof(*all) * (size_t)(IDL_STEP_FIRST + n + IDL_EPILOGUE_NSTEPS + 1));
            CHECK(all != NULL, "idl: OOM joining a member's declared steps to the prologue's — a member whose "
                               "stages cannot be named is a resume point nothing can check");
            for (j = 0; j < IDL_STEP_FIRST; j++) all[j] = IDL_PROLOGUE_STEPS[j];
            for (j = 0; j < n; j++) all[IDL_STEP_FIRST + j] = decl->steps[j];
            /* §4.13.6 steps 3-4, which every member ends through — one stage per arm of its invoke's switch. */
            for (j = 0; j < IDL_EPILOGUE_NSTEPS; j++) all[IDL_STEP_FIRST + n + j] = IDL_EPILOGUE_STEPS[j];
            all[IDL_STEP_FIRST + n + IDL_EPILOGUE_NSTEPS] = NULL;
            idl_member(idx)->steps  = all;
            idl_member(idx)->nsteps = n;
            idl_def(idx)->algorithm = decl->algorithm;
            idl_def(idx)->steps     = all;
        }
    } else {
        idl_def(idx)->algorithm = IDL_PLAIN_ALGORITHM;
        idl_def(idx)->steps     = idl_plain_steps();
    }
    {
        int sid = JS_RegisterStepDef(rt, idl_def(idx));
        idl_map_step(sid, idx);   /* the one place the runtime's id and this pool's index are both in hand */
        return sid;
    }
}

int idl_method_id_dict(JSContext *ctx, const IdlArgType *types, int nargs,
                       const IdlDictMember *members, int nmembers, IdlBody body, int magic)
{
    return idl_method_id_all(ctx, types, nargs, members, nmembers, body, NULL, magic, false);
}

int idl_method_id_dicts(JSContext *ctx, const IdlArgType *types, int nargs,
                        const IdlDictMember *members, int nmembers, IdlBody body, int magic)
{
    return idl_method_id_all(ctx, types, nargs, members, nmembers, body, NULL, magic, true);
}

int idl_method_id_step(JSContext *ctx, const IdlArgType *types, int nargs,
                       const IdlDictMember *members, int nmembers,
                       const IdlStepDecl *decl, int magic)
{
    /* A STEP MEMBER DIFFERS FROM A PLAIN ONE ONLY IN WHAT RUNS once the conversions are done, and in needing
       room after this machine's state for that thing to run in — so it is the same builder, handed the
       declaration instead of a body. Nothing is written to the pool entry AFTER it is built: the joined step
       list and the algorithm it belongs to are part of the definition the runtime is handed, which is the only
       way js_step_def_check can be asked about the list a flow will actually rest against. */
    DCHECK(decl != NULL,
           "an IDL member was declared as a step machine with no declaration — the state size, the ownership "
           "list and the stages all come off it, so there is nothing to build a machine out of");
    return idl_method_id_all(ctx, types, nargs, members, nmembers, NULL, decl, magic, false);
}

/* A SETTER THAT NAMES THE LAST DECLARATION MAY ONLY BE CALLED FROM A DECLARATION. All three of these
   (idl_optional_from, idl_iface_brand, idl_iface_narrow) describe "the member the LAST declaration made",
   because the id a declaration returns is the RUNTIME's step id and not this pool's index — so reaching the
   entry through the id was reading past the pool. That works only where the declaration is the thing that just
   happened. Called from an INSTALL it names whichever component declared last, and writes one member's rule
   onto a stranger: `postMessage`'s per-realm install did exactly that, once per realm, and nothing said so.
   The seal is where that becomes checkable — after it, no declaration can be correct, so neither can anything
   that describes one. Before it, the surrounding order is the caller's to keep, which is why each of these
   also asserts what it can about the member it lands on. */
#define IDL_LAST_DECL_ONLY                                                                            \
    "a member's declaration was described from outside a declaration — these setters name the LAST "  \
    "member declared, so after the platform is sealed they name whichever component declared last, "  \
    "not the member being installed. State it where the member is declared"

/* See idl_args.h. It names the member the LAST declaration made. */
/* §3.6's "if X is given", as ONE question a body asks instead of counting. See idl_args.h for the contract and
   for why the argument count cannot answer it. Both halves are the standard's: a position the page never
   reached is step 16.2's "missing", and a position it reached and passed `undefined` at is step 15.4.2's —
   the two arms of one rule, which is why one test covers both and a count covers neither. */
bool idl_arg_given(int argc, JSValueConst *argv, int index)
{
    DCHECK(index >= 0, "a member asked whether a NEGATIVE argument position was given");
    /* `argv` is only ever indexed inside the count the machine handed the body, which is what makes this safe
       for a variadic member's vector too — that one is exactly `argc` long, while a non-variadic member's is
       the declaration's full width. */
    return index < argc && !JS_IsUndefined(argv[index]);
}

void idl_optional_from(int first_optional)
{
    DCHECK(g_n > 0, "an optional-argument index was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    /* IT IS AN INDEX INTO THIS MEMBER'S OWN LIST, so `nargs` — one past the last position — is the largest it
       can be, and that value is what "no optional arguments" already means. A member naming a position it never
       declared is a declaration that disagrees with its own IDL, and it used to be expressible because the
       "none" value was derived from a CEILING rather than from the member. */
    DCHECK(first_optional >= 0 && first_optional <= idl_member(g_n - 1)->nargs,
           "a member's first OPTIONAL argument is not one of the positions it declares");
    idl_member(g_n - 1)->first_optional = first_optional;
}

/* See idl_args.h. Same "names the last declaration" rule as idl_optional_from — and it is an index into the
   SAME type list, because a length-differing split is two entries over ONE declaration: the shorter one ends
   at the split and the longer one runs to `nargs`. */
void idl_overload_length_split_at(int shorter_last_position)
{
    IdlMember *m;

    DCHECK(g_n > 0, "an overload split position was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    m = idl_member(g_n - 1);
    DCHECK(!m->has_split,
           "a member declared TWO §3.6 length-differing overload splits — its own type list already names one, "
           "and steps 3-4 remove entries by ONE argument count, so a second is a second answer to the same "
           "question and every arity would be resolved by whichever was found first");
    /* THE SHORTER ENTRY ENDS BEFORE THE LONGER ONE DOES, which is what makes the two entries differ in LENGTH
       at all: a split at the member's last position would leave the longer entry with nothing of its own.
       -1 IS ADMISSIBLE AND IS A SHORTER ENTRY THAT DECLARES NO POSITIONS. The bound read `>= 0` under a
       sentence claiming the shorter entry "DECLARES AT LEAST ONE POSITION", and that sentence was an
       assumption rather than an argument — nothing in §2.5.8 or §3.6 requires an entry to have arguments, and
       the effective overload set's own worked example contains `(f3, « », « »)`. HTML §4.10.7 "The select
       element" declares the member that refutes it: `undefined remove()` and `undefined remove(long index)`
       are two entries of one identifier whose shorter one is EMPTY, so its final index is the position before
       the list. Nothing downstream needed widening — `idl_split_longer_survived` reads `argc > split_at + 1`,
       which is `argc > 0` here and is exactly steps 3-4's removal for this member — and the one place that
       INDEXES the type list at the split guards the position first, because -1 is not a subscript. */
    DCHECK(shorter_last_position >= -1 && shorter_last_position < m->nargs - 1,
           "a §3.6 length-differing overload split was declared at a position that is not the SHORTER entry's "
           "last one — it names the final index that entry declares (-1 where it declares none), so it must "
           "not be past the member's list and must leave at least one position for the longer entry");
    m->split_at = shorter_last_position;
    m->has_split = true;
}

/* See idl_args.h. Same "names the last declaration" rule as idl_optional_from — and it is an index into the
   SAME type list, because a length-differing split is two entries over ONE declaration: the shorter one ends
   at the split and the longer one runs to `nargs`. */
void idl_overload_split_optional_from(int longer_first_optional)
{
    IdlMember *m;

    DCHECK(g_n > 0, "a longer-overload-entry optional index was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    m = idl_member(g_n - 1);
    DCHECK(m->has_split,
           "a member that declares no §3.6 length-differing overload split said where its LONGER entry's "
           "optional arguments begin — a split is either named by the member's own type list or stated with "
           "idl_overload_length_split_at, and a member with neither has no second entry for this to describe");
    /* THE BOUND IS §2.5.8's SHARED PREFIX, WHICH ENDS AT `d` AND NOT AT `split_at`. This read
       `longer_first_optional > m->split_at`, whose stated reason was that a longer entry whose optional
       arguments began inside the shared prefix would be the shorter entry with extra positions — and the
       prefix Web IDL §2.5.8 Overloading actually fixes is the one BELOW THE DISTINGUISHING ARGUMENT INDEX:
       "for each index j, where j is less than the distinguishing argument index …, the types at index j in all
       of the items' type lists must be the same, and the optionality values at index j in all of the items'
       optionality lists must be the same". Past `d` the entries are free to differ in both, so a longer entry
       MAY begin its optional arguments at the same index the shorter one does — HTML §8.11.1 "The ImageData
       interface" does, both entries first turning optional at index 2 while the shorter one ends there. The old
       bound was right for every member whose `d` and `split_at` coincide, which was every member that existed.
       BELOW `first_optional` IS WHAT REMAINS FORBIDDEN, and it is §2.5.8's sentence read on the optionality
       half: the two lists agree below `d`, and the shorter entry's own first optional is at or after `d`, so a
       longer entry turning optional EARLIER than the shorter one would be disagreeing inside the prefix. */
    DCHECK(longer_first_optional >= m->first_optional && longer_first_optional <= m->nargs,
           "a longer overload entry's first OPTIONAL argument is earlier than the shorter entry's, or past the "
           "positions the member declares — Web IDL §2.5.8 Overloading makes the two optionality lists agree "
           "at every index below the distinguishing argument index, so an earlier one disagrees inside the "
           "prefix the standard fixes");
    m->split_longer_optional = longer_first_optional;
}

/* §3.6's DISTINGUISHING ARGUMENT INDEX, STATED — see idl_args.h for why it is a second number from `split_at`.
   It asserts the declaration loop ALREADY found one rather than setting a number beside it, because every
   split this platform declares names its position in its own type list and a second statement of one fact is
   free to disagree with the first. The day a member's value split is at a position its types cannot name, this
   is where that number arrives and the assert below is what has to change with it. */
void idl_overload_distinguishing_at(int d)
{
    IdlMember *m;

    DCHECK(g_n > 0, "a §3.6 distinguishing argument index was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    m = idl_member(g_n - 1);
    DCHECK(d >= 0 && d < m->nargs,
           "a §3.6 distinguishing argument index was declared outside the positions the member lists");
    DCHECK(m->distinguishing == d,
           "a member stated a §3.6 distinguishing argument index its own type list does not name — every split "
           "row states the position and both entries' types together, so a number stated beside it is a second "
           "answer to which position chooses the entry");
}

/* See idl_args.h. Same "names the last declaration" rule as idl_optional_from, and it must be stated AFTER
   that one: §3.6 step 15.4 reads a default only for an OPTIONAL argument — its guard is "If optionality is
   'optional' and V is undefined" — so a default on a position the member
   still calls required is a declaration disagreeing with itself. */
void idl_arg_default(int index, IdlDictDefault dflt, const char *dflt_str)
{
    IdlMember *m;

    DCHECK(g_n > 0, "an argument default was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    m = idl_member(g_n - 1);
    DCHECK(index >= 0 && index < m->nargs,
           "an argument default named a position the member's IDL does not list — the index is into that "
           "member's own type list, which is what its declaration passed");
    DCHECK(index >= m->first_optional,
           "a REQUIRED argument was given a default value — §3.6 step 15.4 reads one only for an optional "
           "argument, so idl_optional_from is stated before the defaults the optional positions carry");
    DCHECK(dflt != IDL_DEFAULT_NONE,
           "an argument default declared IDL_DEFAULT_NONE, which is the ABSENCE of a default — that is what a "
           "position with no declaration already is, and saying it here means the IDL was misread");
    if (m->arg_dflts == NULL) {
        m->arg_dflts = lexbor_calloc((size_t)m->nargs, sizeof *m->arg_dflts);
        CHECK(m->arg_dflts != NULL,
              "idl: OOM recording a member's declared argument defaults — a member that cannot be declared is "
              "an API the page cannot call");
    }
    m->arg_dflts[index].kind = dflt;
    m->arg_dflts[index].str  = dflt_str;
}

/* §3.2.26 Buffer source types STEP 1's `T` AT ONE POSITION, plus the two §3.3 extended attributes its steps 3
   and 4 turn on — see idl_args.h. Same "names the last declaration" rule as idl_optional_from, and it is
   PER POSITION rather than per member because a member's IDL may write several: Web Audio API §1.13.3
   Methods declares `getFrequencyResponse(Float32Array frequencyHz, Float32Array magResponse, Float32Array
   phaseResponse)` on the BiquadFilterNode interface, which is three on one line. */
void idl_typed_array(int index, JSTypedArrayEnum kind, bool allow_shared, bool allow_resizable)
{
    IdlMember *m;

    DCHECK(g_n > 0, "a typed array was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    m = idl_member(g_n - 1);
    DCHECK(index >= 0 && index < m->nargs,
           "a typed array named a position the member's IDL does not list — the index is into that member's "
           "own type list, which is what its declaration passed");
    /* THE POSITION'S TYPE IS WHAT ASKS FOR A T, so stating one anywhere else is a declaration about a
       different position — and, if the member was declared elsewhere, about a different member entirely. The
       seal asserts the same pair from the other side, over every declaration at once. */
    DCHECK(m->types[index] == IDL_TYPED_ARRAY,
           "§3.2.26 step 1's T was stated at a position whose declared type is not IDL_TYPED_ARRAY — no other "
           "conversion reads it, so this describes a position that never asks for one");
    DCHECK(kind >= 0 && kind <= JS_TYPED_ARRAY_FLOAT64,
           "a typed array kind outside JSTypedArrayEnum was declared — §3.2.26's algorithm ranges over exactly "
           "the twelve the enumeration names");
    if (m->arg_views == NULL) {
        int k;
        m->arg_views = lexbor_calloc((size_t)m->nargs, sizeof *m->arg_views);
        CHECK(m->arg_views != NULL,
              "idl: OOM recording a member's declared typed arrays — a member that cannot be declared is an "
              "API the page cannot call");
        /* Zero is a VALID enumerator (JS_TYPED_ARRAY_UINT8C), so "none stated" has to be a value outside the
           enumeration and the calloc cannot be the statement. Both readers — the conversion and the seal —
           test `kind >= 0`, so the two ask the same question. */
        for (k = 0; k < m->nargs; k++) m->arg_views[k].kind = -1;
    }
    /* Twice is two answers to one question, and only one of them decides every call. §3.3.2's own example
       writes BOTH attributes on one position, so `allow_shared && allow_resizable` is not the thing to
       refuse — restating the position is. */
    DCHECK(m->arg_views[index].kind < 0, "a position stated §3.2.26 step 1's T twice");
    m->arg_views[index].kind = (int16_t)kind;
    m->arg_views[index].allow_shared = allow_shared;
    m->arg_views[index].allow_resizable = allow_resizable;
}

/* See idl_args.h. Same "names the last declaration" rule as idl_optional_from, and it composes with every
   other post-declaration modifier IN ANY ORDER — this sets one bool and reads nothing another modifier writes,
   and that bool has exactly one reader, the §3.7.7 completion conversion in js_idl_args_step, at RUNTIME.
   THIS COMMENT USED TO IMPOSE AN ORDERING AND ITS REASON WAS FALSE IN BOTH HALVES, which is worth writing down
   rather than deleting, because a reader who re-derives the retired reason will re-introduce the rule. It said
   this must stand BEFORE idl_optional_from and idl_arg_default "because both of those measure positions
   against idl_declared_positions, which a variadic tail shortens by one". Neither half survives reading the
   two functions: they bound their index against `m->nargs` and not against idl_declared_positions, which no
   modifier shortens and which is called only from the RUNTIME conversion paths; and this function never
   touches `variadic` or `nargs`, so it could not move either bound if they did. That reason belongs to
   idl_variadic, which is the modifier that does shorten the declared list.
   THE ORDERING THAT IS REAL IS idl_optional_from BEFORE idl_arg_default, and it is asserted where it applies —
   idl_arg_default's own DCHECK reads `m->first_optional` and says so in its message. The cost of the wrong one
   was not theoretical: two call sites in dom/element_view.c placed their declaration to satisfy it and wrote
   "for idl_returns_promise's own reason" beside it, so a rule that does not exist had been obeyed and recorded
   twice by the people who reasoned it out. */
void idl_returns_promise(void)
{
    IdlMember *m;

    DCHECK(g_n > 0, "a promise return type was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    m = idl_member(g_n - 1);
    DCHECK(!m->returns_promise, "a member declared its promise return type twice");
    m->returns_promise = true;
}

void idl_variadic(void)
{
    IdlMember *m;

    DCHECK(g_n > 0, "a variadic tail was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    m = idl_member(g_n - 1);
    DCHECK(m->nargs >= 1,
           "a variadic member declared no argument types — the LAST one is the tail's type, which is what `T...` "
           "states, so there is always at least one");
    DCHECK(!m->variadic, "a member declared its variadic tail twice");
    m->variadic = true;
}

/* See idl_args.h. Same "names the last declaration" rule as idl_optional_from. */
void idl_iface_brand(JSClassID iface)
{
    DCHECK(g_n > 0, "an interface brand was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    DCHECK(iface != 0, "an interface brand named no class — the class is half of what the type states");
    idl_member(g_n - 1)->iface = iface;
    idl_member(g_n - 1)->iface_narrow = NULL;   /* a fresh brand narrows to nothing until the member says so */
}

/* §3.2.18's `E` AT ONE POSITION — see idl_args.h for why there is no declaration-wide form left beside it.
   Same "names the last declaration" rule as idl_optional_from, and it is PER POSITION for the reason
   idl_arg_iface is: a member's IDL may write several, and Web Cryptography §14.3.9 The importKey method's two
   are two DIFFERENT enumerations. */
void idl_arg_enum(int index, const char *const *values)
{
    IdlMember *m;

    DCHECK(g_n > 0, "an enumeration's value list was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    m = idl_member(g_n - 1);
    DCHECK(index >= 0 && index < m->nargs,
           "an enumeration's value list named a position the member's IDL does not list — the index is into "
           "that member's own type list, which is what its declaration passed");
    /* THE POSITION'S TYPE IS WHAT ASKS FOR AN ENUMERATION, so stating one anywhere else is a declaration about
       a different position — and, if the member was declared elsewhere, about a different member entirely. The
       seal asserts the same pair from the other side, over every declaration at once. */
    DCHECK(idl_type_admits_enumeration(m->types[index]),
           "§3.2.18's values were stated at a position whose declared type is not an enumeration — no "
           "conversion reads them, so the declaration describes a position that never tests against them");
    DCHECK(values != NULL && values[0] != NULL,
           "an enumeration declared an empty value list — every §3.2.18 enumeration has at least one value, and "
           "a member whose type admits nothing is a member no assignment can satisfy");
    if (m->arg_enums == NULL) {
        m->arg_enums = lexbor_calloc((size_t)m->nargs, sizeof *m->arg_enums);
        CHECK(m->arg_enums != NULL,
              "idl: OOM recording a member's per-position enumeration values — a member that cannot be "
              "declared is an API the page cannot call");
    }
    /* Twice is two answers to one question, and only one of them decides every call — the same refusal
       idl_arg_iface and idl_typed_array make, and for the same reason: it is restating the POSITION that is
       wrong, not what was said about it. */
    DCHECK(m->arg_enums[index] == NULL, "a position stated §3.2.18's value list twice");
    m->arg_enums[index] = values;
}

void idl_iface_narrow(bool (*is)(JSValueConst v))
{
    DCHECK(g_n > 0, "an interface narrowing was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    DCHECK(idl_member(g_n - 1)->iface != 0,
           "an interface narrowing was declared for a member with no class brand — it narrows a brand, so the "
           "brand has to be there to narrow");
    DCHECK(is != NULL, "an interface narrowing named no predicate");
    idl_member(g_n - 1)->iface_narrow = is;
}

/* §3.2.15's `I` AT ONE POSITION — see idl_args.h for the two shapes of member that need it and for why its
   predicate takes a realm where idl_iface_narrow's does not. Same "names the last declaration" rule as
   idl_optional_from, and it is PER POSITION rather than per member for the reason idl_typed_array is: a
   member's IDL may write several, and initMouseEvent's two are two DIFFERENT interfaces. */
void idl_arg_iface(int index, bool (*is)(JSContext *ctx, JSValueConst v), const char *iface)
{
    IdlMember *m;

    DCHECK(g_n > 0, "a position's interface was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    m = idl_member(g_n - 1);
    DCHECK(index >= 0 && index < m->nargs,
           "a position's interface named a position the member's IDL does not list — the index is into that "
           "member's own type list, which is what its declaration passed");
    /* THE POSITION'S TYPE IS WHAT ASKS FOR AN INTERFACE, so stating one anywhere else is a declaration about a
       different position — and, if the member was declared elsewhere, about a different member entirely. The
       seal asserts the same pair from the other side, over every declaration at once. */
    DCHECK(idl_type_brands_interface(m->types[index]),
           "§3.2.15's interface was stated at a position whose declared type asks for no brand — no conversion "
           "reads it, so the declaration describes a position that never tests against it");
    DCHECK(is != NULL,
           "a position's interface named no predicate — §3.2.15 step 1 is \"If V implements I\", and the "
           "component that owns the interface is the only thing that can answer it");
    DCHECK(iface != NULL && *iface,
           "a position's interface named a predicate and no identifier — the identifier is the SUBJECT of the "
           "TypeError §3.2.15 throws, so a page told only that `the declared interface` was not implemented "
           "learns nothing it did not already know");
    if (m->arg_ifaces == NULL) {
        m->arg_ifaces = lexbor_calloc((size_t)m->nargs, sizeof *m->arg_ifaces);
        CHECK(m->arg_ifaces != NULL,
              "idl: OOM recording a member's per-position interfaces — a member that cannot be declared is an "
              "API the page cannot call");
    }
    /* Twice is two answers to one question, and only one of them decides every call — the same refusal
       idl_typed_array makes, and for the same reason: it is restating the POSITION that is wrong, not the
       combination of what was said. */
    DCHECK(m->arg_ifaces[index].is == NULL, "a position stated §3.2.15's interface twice");
    m->arg_ifaces[index].is = is;
    m->arg_ifaces[index].iface = iface;
}

/* WEB IDL §3.7 Interfaces' implementation-check an object, its `interface` INPUT — see idl_args.h for why this
   is a different question from idl_iface_brand's and why it is a predicate rather than a class. */
void idl_this_iface(bool (*is)(JSValueConst v), const char *iface)
{
    DCHECK(g_n > 0, "a receiver interface was declared before any member was");
    DCHECK(!g_sealed, IDL_LAST_DECL_ONLY);
    DCHECK(is != NULL,
           "a receiver interface named no predicate — Web IDL §3.7 Interfaces' implementation-check step 3 is "
           "\"if object does not implement interface\", and the component that owns the interface is the only "
           "thing that can answer it");
    DCHECK(iface != NULL && *iface,
           "a receiver interface named no identifier — the TypeError §3.7 Interfaces' implementation-check "
           "step 3 throws says which interface the receiver failed to implement, and a member that cannot say "
           "sends its reader to grep for the predicate instead");
    /* ONE STATEMENT PER MEMBER. A member is DECLARED once (idl_method_id_all) however many realms mint it, so a
       second declaration here is two answers to §3.7's one `interface` input — the shape idl_mint_step already
       refuses for §3.5's `type`, asked at the other end of the same algorithm. */
    DCHECK(idl_member(g_n - 1)->this_is == NULL,
           "one member declared its receiver interface twice — Web IDL §3.7 Interfaces' implementation-check "
           "takes ONE `interface`, so a second is a second answer and the first one silently wins");
    idl_member(g_n - 1)->this_is = is;
    idl_member(g_n - 1)->this_iface = iface;
}

/* WEB IDL §3.3.10 [PutForwards]'s FORWARDING HALF, WHICH IS A BINDING RULE AND NOT A COMPONENT'S ALGORITHM.
 *
 * §3.3.10 [PutForwards] says what the extended attribute MEANS — "the assignment is 'forwarded' to the
 * attribute (specified by the extended attribute argument) on the object that is currently referenced by the
 * attribute being assigned to" — and §3.7.6 Attributes says what a binding DOES about it, as five steps of
 * "create an attribute setter":
 *     4.5.8.1  Let Q be ? Get(jsValue, id).
 *     4.5.8.2  If Q is not an Object, then throw a TypeError.
 *     4.5.8.3  Let forwardId be the identifier argument of the [PutForwards] extended attribute.
 *     4.5.8.4  Perform ? Set(Q, forwardId, V, false).
 *     4.5.8.5  Return undefined.
 * Not one word of that is about Location, or about a declaration block, or about a MediaList. The two operands
 * — `id` and `forwardId` — are the ONLY thing that differs between the attributes that carry it, which is why
 * this is ONE machine parameterised by a pair and not one body per carrier. It had been the other shape: two
 * components had hand-written the same five steps over their own two names, both of them citing a section
 * number that is [LegacyNamespace] in the edition they were written against, both of them writing 4.5.8.4's
 * flag as `true` where the spec writes `false`, and a third and fourth carrier had no forwarding at all.
 *
 * AND IT IS A STEP MACHINE BECAUSE 4.5.8.4 RUNS THE PAGE'S CODE — twice over, and one of the two is this
 * engine's own. The Get at 4.5.8.1 reaches an accessor or a Proxy trap; the Set at 4.5.8.4 reaches the
 * forwarded-to attribute's SETTER, and HTML §7.2.4 The Location interface's `href` setter is a machine that
 * NAVIGATES — it suspends inside its own assignment while a `navigate` event listener runs. A plain C body
 * performing either with JS_GetPropertyStr/JS_SetPropertyStr is a C activation hosting the page's loops, which
 * is the drive-to-completion this engine aborts on, and against a step-machine setter it is the abort itself.
 *
 * WHAT IT DOES NOT PERFORM IS §3.7.6 steps 4.5.2-4.5.4 — the security check, and the `validThis` TypeError for
 * a receiver that does not implement the attribute's interface. `idl_attribute_this` above is that pair, and it
 * is Window-only by construction (window_proxy.c owns the brand, and the two accessors this file mints itself
 * are all installed on the realm's global); a [PutForwards] carrier is declared on Window, on Document, on
 * Element and on four CSSRule interfaces, so the check needs the RECEIVER'S BRAND to be a fact the pool holds.
 * THE NEXT DIFF IS THAT: a receiver-brand on the declaration, the way idl_iface_brand already carries an
 * ARGUMENT's, consumed here and by idl_attribute_this alike. ITS ABSENCE SHOWS as the WRONG TypeError for a
 * receiver that implements neither interface (4.5.8.2's "not an Object" instead of 4.5.4's, since the Get of a
 * member the receiver does not have answers undefined), and as NO error at all for the one receiver shape that
 * has the property without implementing the target —
 * `Object.getOwnPropertyDescriptor(Document.prototype, "location").set.call(window, u)`, which the spec
 * refuses at 4.5.4 and this forwards.
 *
 * THE STAGES ARE §3.7.6's OWN, one spec step each, and the two requests are why: a machine that could not park
 * at 4.5.8.1 and again at 4.5.8.4 would be driving both to completion. */
#define IDL_PF_STAGES(X)                                                                                      \
    X(IDL_PF_ENTER, "Web IDL §3.7.6 Attributes, create an attribute setter steps 4.1-4.2, 4.5.1 and 4.5.8 (V " \
                    "is the first argument passed; jsValue is the this value, or the realm's global object "   \
                    "when that is null or undefined; the attribute's [PutForwards] branch is taken)")         \
    X(IDL_PF_GET,   "Web IDL §3.7.6 Attributes, create an attribute setter step 4.5.8.1 (let Q be "            \
                    "? Get(jsValue, id)), whose step 4.5.8.2 refusal of a non-Object Q is on its answer")      \
    X(IDL_PF_SET,   "Web IDL §3.7.6 Attributes, create an attribute setter step 4.5.8.4 (perform "             \
                    "? Set(Q, forwardId, V, false))")
enum { IDL_STEP_STAGE_BASE(IDL_PF_STAGES) IDL_PF_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const IDL_PF_STEPS[] = { IDL_PF_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* §3.7.6's `id` and §3.3.10's identifier argument, INTERNED AT THE DECLARATION. A keyed request is handed its
   atom twice — once to park on it and once at the call site that collects the answer — with a suspension in
   between, so it cannot be created per assignment; and the two names are static strings known when the
   carrier declares itself. The pair is what a magic names, exactly as a member table's index is elsewhere in
   this engine, so ONE machine serves every carrier without a table of "who is special". */
typedef struct {
    JSAtom attr;      /* §3.7.6's `id`: the attribute the assignment was made to */
    JSAtom forward;   /* §3.3.10's identifier argument: the attribute on Q that receives it */
} IdlPutForwards;
static IdlPutForwards *g_pf;
static int             g_pf_n;

static const IdlPutForwards *idl_put_forwards_of(int magic)
{
    DCHECK(magic >= 0 && magic < g_pf_n,
           "a [PutForwards] setter ran with a magic that names no declared pair — the magic IS the index into "
           "the pair list this file declares, so an out-of-range one means the setter id outlived the pool the "
           "pair was declared into (an agent teardown) or was minted by something other than "
           "idl_setter_id_put_forwards");
    return &g_pf[magic];
}

/* WHAT THE MACHINE HOLDS ACROSS ITS SUSPENSIONS: §3.7.6's `jsValue` and its `Q`. The PAIR is the declaration's
   and V is the invocation's `argv[0]`, so neither of those is this state's to own. `jsValue` is here rather
   than re-derived at the Get because window_proxy_this_object ANSWERS OWNED and step 4.5.1 is computed once —
   re-running it per entry would take a second reference to this realm's global on every resume. */
typedef struct {
    JSValue js_value;   /* §3.7.6 step 4.5.1's `jsValue` */
    JSValue q;          /* §3.7.6 step 4.5.8.1's `Q` */
} IdlPutForwardsState;

static void idl_put_forwards_visit(JSContext *ctx, void *state, JSStepVisit *v)
{
    IdlPutForwardsState *s = state;

    v->val(ctx, &s->js_value);
    v->val(ctx, &s->q);
}

static int idl_put_forwards_body(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                                 JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    IdlPutForwardsState *s = state;
    const IdlPutForwards *pf = idl_put_forwards_of(idl_step_magic(hdr));
    int r;

    STEP_DISPATCH(IDL_PF_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(IDL_PF_ENTER);
    /* Nothing has been asked for yet, so this entry's request answer belongs to nobody. */
    JS_FreeValue(ctx, cb_result);
    /* EVERY OWNED FIELD IN PLACE BEFORE THE FIRST THING THAT CAN THROW — the failure path tears this state
       down through the declaration, which frees exactly what `visit` names and nothing else. */
    s->js_value = JS_UNDEFINED;
    s->q = JS_UNDEFINED;
    /* §3.7.6 steps 4.1-4.2: "Let V be undefined. If any arguments were passed, then set V to the value of the
       first argument passed." A zero-argument call is spec-legal (`desc.set.call(obj)`) and needs no branch
       here: `argc` is the DECLARATION's position count and not the caller's, so the pool has already placed
       the undefined at argv[0] for one. */
    DCHECK(argc >= 1 && argv != NULL,
           "a [PutForwards] setter's body ran with no value — a step setter is delivered as a ONE-ARGUMENT "
           "call whose single declared position the pool always places, so the assigned value is argv[0]");
    /* STEP 4.5.1: "Let jsValue be the this value, if it is not null or undefined, or realm's global object
       otherwise." It is the SAME sentence idl_attribute_this resolves for the two accessors this file mints,
       and it is universal — every regular attribute's setter carries it, not only a [Global] interface's — so
       `Object.getOwnPropertyDescriptor(window, "location").set.call(null, u)` forwards through this realm's
       global rather than throwing on a read of undefined. What this does NOT then do is 4.5.2-4.5.4; see the
       machine's own paragraph for the brand the pool would have to hold and what its absence looks like. */
    s->js_value = window_proxy_this_object(ctx, hdr->this_val);
    STEP_GOTO(hdr->stage, IDL_PF_GET, &hdr->get_phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(IDL_PF_GET);
    /* STEP 4.5.8.1. A REAL PROPERTY GET BY NAME, which is what makes one machine serve every carrier and what
       makes the cross-origin case work: `otherWindow.location = u` reads §7.2.1 Security infrastructure for
       Window, WindowProxy, and Location objects' cross-origin `location` off the WindowProxy, and whatever
       answers it is what the write below lands on. */
    r = step_getprop_run(ctx, hdr, s->js_value, pf->attr, cb_result, &s->q, out_cb, out_argc);
    if (r) return r < 0 ? JS_STEP_ABRUPT : r;
    /* STEP 4.5.8.2, on the answer: "If Q is not an Object, then throw a TypeError." It is NOT unreachable and
       must not be a DCHECK — an attribute this forwards through is [LegacyUnforgeable] on Window and on
       Document and is NOT on Element or on a CSSRule, so a page that redefines `style` to answer a primitive
       reaches this line. */
    if (!JS_IsObject(s->q)) {
        JS_ThrowTypeError(ctx, "the attribute this assignment forwards to did not answer with an object");
        return JS_STEP_ABRUPT;
    }
    STEP_GOTO(hdr->stage, IDL_PF_SET, &hdr->get_phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(IDL_PF_SET);
    /* STEPS 4.5.8.3-4.5.8.4: `forwardId` is the pair's second half, and the write is 7.3.4 Set with Throw
       FALSE — a target that REFUSES the write is not an error this forwarding invents. This is where HTML
       §7.2.4 The Location interface's `href` setter runs, so this member suspends here for the whole of a
       navigation: its `navigate` event, its listeners, and §7.4.6.2's `popstate`. */
    r = step_setprop_bare_run(ctx, hdr, s->q, pf->forward, argv[0], cb_result, out_cb, out_argc);
    if (r) return r < 0 ? JS_STEP_ABRUPT : r;
    /* STEP 4.5.8.5. Set on the entry that FINISHES, never once in the head: `presult` is an out-parameter of
       EACH entry, so a member that wrote it before it parked would leave the resumed entry's answer as
       whatever the driver's slot held. */
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

/* THERE IS NO `release`. Everything this state holds is the two JSValues the visit above names, so the teardown
   frees them through that list — and a second list here is what idl_args.h's ownership contract refuses. */
static const IdlStepDecl IDL_PUT_FORWARDS_DECL = {
    idl_put_forwards_body, sizeof(IdlPutForwardsState), idl_put_forwards_visit, NULL,
    "Web IDL §3.7.6 Attributes, create an attribute setter step 4.5.8 (the §3.3.10 [PutForwards] forwarding)",
    IDL_PF_STEPS
};

int idl_setter_id_put_forwards(JSContext *ctx, const char *attr_id, const char *forward_id)
{
    IdlPutForwards *grown;

    DCHECK(attr_id != NULL && *attr_id && forward_id != NULL && *forward_id,
           "a [PutForwards] setter was declared with an empty identifier — §3.3.10 takes an identifier and "
           "§3.7.6 step 4.5.8.1 reads the attribute back BY THAT NAME, so a missing one is a get of the empty "
           "string on the receiver rather than of the member");
    DCHECK(strcmp(attr_id, forward_id) != 0,
           "a [PutForwards] setter forwards an attribute to ITSELF — §3.3.10 forbids a cycle in a chain of "
           "forwarded assignments outright, and the one-link cycle is the only one a single declaration can "
           "state; this one would re-enter its own setter until the heap ran out");
    grown = lexbor_realloc(g_pf, sizeof(*g_pf) * (size_t)(g_pf_n + 1));
    CHECK(grown != NULL, "OOM growing the [PutForwards] pair list");
    g_pf = grown;
    g_pf[g_pf_n].attr    = JS_NewAtom(ctx, attr_id);
    g_pf[g_pf_n].forward = JS_NewAtom(ctx, forward_id);
    CHECK(g_pf[g_pf_n].attr != JS_ATOM_NULL && g_pf[g_pf_n].forward != JS_ATOM_NULL,
          "a [PutForwards] attribute's own name would not intern");
    g_pf_n++;
    /* IDL_ANY, and that is §3.7.6's ORDER rather than a convenience: step 4.5.8 returns BEFORE step 4.6's
       "converting V to an IDL value of attribute's type" ever runs, so a forwarded assignment hands the
       forwarded-to setter the page's own value and THAT member's declared type is what converts it. Converting
       here would coerce twice, and for `location` the first coercion would be to the type of an attribute
       (`Location`) that no assignment is ever converted to at all. */
    return idl_setter_id_step(ctx, IDL_ANY, /*null_to_empty*/ false, &IDL_PUT_FORWARDS_DECL, g_pf_n - 1);
}

int idl_setter_id_step(JSContext *ctx, IdlArgType type, bool null_to_empty, const IdlStepDecl *decl, int magic)
{
    int id = idl_method_id_step(ctx, &type, 1, NULL, 0, decl, magic);
    /* the pool entry idl_method_id_step just filled. A step setter is delivered as a ONE-ARGUMENT call, so its
       body reads argv[0]; what it needs from the setter form is the type's null rule. */
    idl_member(g_n - 1)->attribute_setter = true;
    idl_member(g_n - 1)->null_to_empty = null_to_empty;
    return id;
}

int idl_step_magic(const JSStepHdr *hdr)
{
    DCHECK(hdr->arg >= 0 && hdr->arg < g_n, "a step body asked for its magic with no pool entry behind it");
    return idl_member(hdr->arg)->magic;
}


int idl_setter_id(JSContext *ctx, IdlArgType type, bool null_to_empty, IdlSetter body, int magic)
{
    int id = idl_method_id(ctx, &type, 1, NULL, magic);
    /* the pool entry idl_method_id just filled — a setter differs only in which body it runs and in the
       null-to-empty rule its type carries. */
    idl_member(g_n - 1)->setter           = body;
    idl_member(g_n - 1)->attribute_setter = true;
    idl_member(g_n - 1)->null_to_empty    = null_to_empty;
    return id;
}

int idl_getter_id_step(JSContext *ctx, const IdlStepDecl *decl, int magic)
{
    return idl_method_id_step(ctx, NULL, 0, NULL, 0, decl, magic);
}

#if APICLIENT_DEV
#include "idl_inheritance.h"   /* GENERATED from @webref/idl — §3.7.3's proto step, per interface */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */

static int idl_inherits_cmp(const void *iface, const void *row)
{
    return strcmp((const char *)iface, ((const IdlInherits *)row)->iface);
}

/* §3.7.3 Interface prototype object's PROTO STEP, ASSERTED — the one fact about this engine that the Web IDL
 * gap audit STANDS ON and that nothing, until this, established.
 *
 * §3.7.3 says it in one sentence: "Otherwise, if interface is declared to inherit from another interface, then
 * set proto to the interface prototype object IN REALM of that inherited interface", and then
 * "Set interfaceProtoObj to OrdinaryObjectCreate(proto)". Three other arms cover the rest — a [Global]
 * interface that supports named properties takes §3.7.4 Named properties object's object, DOMException takes
 * %Error.prototype%, everything else %Object.prototype%.
 *
 * WHY IT IS ASSERTED HERE RATHER THAN CHECKED BY THE AUDIT. engine/idlgen.mjs credits a BASE's installed
 * members to every interface that inherits it — `addEventListener` counts for HTMLSpanElement because the IDL
 * says HTMLSpanElement inherits EventTarget — so a prototype built over the WRONG parent reads COMPLETE for
 * every member of the parent the IDL names while a page reaches none of them. That is ~64 members on one row
 * and ~2900 across the HTML family: the largest false COMPLETE the auditor could mint, and it would mint it
 * silently, because the IDL side and the installed side are each read correctly and only the LINK between them
 * was believed. The link is a RUNTIME fact, PER REALM (a member answers out of the realm that defined it, so a
 * chain that is right in the agent's first realm and wrong in a child navigable's is two different answers),
 * so a static approximation of it would be a second plausible answer beside the first rather than a check.
 *
 * IT COSTS NOTHING TO REACH, because §3.7.3's own last line already put the answer on the object: "The class
 * string of an interface prototype object is the interface's qualified name". So the parent IDENTIFIES ITSELF,
 * with the tag this very function writes, and the check is the tag read back one link up. The two arms that
 * name an INTRINSIC carry no class string at all, so those compare object identity against the realm's own
 * %Object.prototype% / %Error.prototype% instead — which is stricter than "carries no tag" and is what stops a
 * prototype parented to some untagged record from passing.
 *
 * ORDER IS PART OF THE INVARIANT AND IS WHY THIS FIRES RATHER THAN WARNS. core/realm.h already states that the
 * per-realm intrinsics run in DECLARATION order because that is the dependency order — "Event declares before
 * MessageEvent, so a realm's Event.prototype exists before the prototype that chains to it". A component that
 * declares itself too early builds its prototype over a parent that does not exist yet, and until now the
 * result was a silently orphaned chain; now it is an abort naming both interfaces.
 *
 * IT READS THE LINK AS §3.7.3 ESTABLISHES IT — AT CONSTRUCTION — AND THAT IS NOT A DETAIL OF WHERE THE CHECK
 * SITS. §3.7.3 resolves proto and then OrdinaryObjectCreate(proto)s the object, so an interface prototype
 * object is never observable outside its chain. Fourteen components instead built the object bare, tagged it,
 * and re-parented it with a JS_SetPrototype a few lines later; every one of those chains was CORRECT by the
 * time the realm finished, and every one of them would have aborted here, because the question was being asked
 * in the window the spec does not leave open. The answer was to close the window rather than to move the
 * question — a check that waits until the realm is finished cannot name the component that built the object,
 * and a component that re-parents can be read by anything that runs in between. The name of that fix is
 * event_target_derived_proto: the parent is resolved FIRST and the object is created over it.
 *
 * EVERY MESSAGE NAMES THE INTERFACE, because this function is reachable from every interface prototype object
 * in the engine and a DCHECK stamps the file and line it is WRITTEN at — so without the identifier the abort
 * would report this one line for all of them and its remedy would name an action with no object. */
static void idl_assert_inherits(JSContext *ctx, JSValueConst proto, const char *iface)
{
    const IdlInherits *row;
    JSValue parent, tag = JS_UNDEFINED, want;
    int got;

    row = bsearch(iface, IDL_INHERITS, sizeof IDL_INHERITS / sizeof IDL_INHERITS[0],
                  sizeof IDL_INHERITS[0], idl_inherits_cmp);
    DCHECKF(row != NULL,
            "the interface prototype object tagged \"%s\" carries a class string @webref/idl declares no "
            "interface for — §3.7.3's proto step has no arm for it, so nothing can say what this object's "
            "[[Prototype]] must be and every member the audit credits it by inheritance is credited on unread "
            "ground. Either the identifier is misspelt, or idl_inheritance.h is stale: regenerate it with "
            "`node engine/idlgen.mjs --regen` and commit", iface);

    parent = JS_GetPrototype(ctx, proto);
    DCHECKF(JS_IsObject(parent),
            "the interface prototype object of \"%s\" was built with a NULL [[Prototype]] — §3.7.3's proto step "
            "asserts \"proto is an Object\" on every one of its four arms, and an object at the end of no chain "
            "reaches neither its base's members nor Object.prototype's", iface);

    if (row->arm == IDL_PROTO_INHERITS) {
        const char *have;

        got = JS_GetOwnSlot(ctx, &tag, parent, JS_WellKnownSymbolAtom(JS_WKS_TO_STRING_TAG));
        CHECK(got >= 0, "reading a §3.7.3 class string off an interface prototype object's [[Prototype]] threw "
                        "— the tag is a plain data property this same function defines, so there is no getter "
                        "to run and nothing to throw with");
        DCHECKF(got == 1,
                "the [[Prototype]] of \"%s\"'s interface prototype object carries NO §3.7.3 class string, so it "
                "is not the interface prototype object of \"%s\", which is the only object §3.7.3's proto step "
                "names. Either this component built it over the wrong thing, or it built it BARE and re-parents "
                "it further down — §3.7.3 resolves proto first and OrdinaryObjectCreate()s over it, so the "
                "object must never exist unchained", iface, row->proto);
        have = JS_ToCString(ctx, tag);
        CHECK(have != NULL, "a §3.7.3 class string could not be read as a C string");
        DCHECKF(strcmp(have, row->proto) == 0,
                "the [[Prototype]] of \"%s\"'s interface prototype object is \"%s\"'s, and the IDL says it must "
                "be \"%s\"'s — §3.7.3's proto step is \"the interface prototype object in realm of that "
                "inherited interface\". engine/idlgen.mjs credits \"%s\" with every member installed on \"%s\", "
                "so all of them now read COMPLETE and no page can reach one of them",
                iface, have, row->proto, iface, row->proto);
        JS_FreeCString(ctx, have);
        JS_FreeValue(ctx, tag);
        JS_FreeValue(ctx, parent);
        return;
    }

    /* §3.7.3's two INTRINSIC arms. Identity, not absence-of-tag: an untagged record would pass the weaker
       test, and a prototype parented to one reaches Object.prototype's members through nothing. */
    want = JS_GetClassProto(ctx, row->arm == IDL_PROTO_ERROR ? JS_CLASS_ERROR : JS_CLASS_OBJECT);
    DCHECKF(JS_IsSameValue(ctx, parent, want),
            "\"%s\" inherits from no interface, so §3.7.3's proto step is this realm's %%Object.prototype%% "
            "(%%Error.prototype%% for DOMException) and its interface prototype object's [[Prototype]] is some "
            "other object — either the component built it over the wrong thing, or it was built in a realm "
            "other than the one installing it, which is the shared-prototype defect core/realm.h exists to "
            "prevent", iface);
    JS_FreeValue(ctx, want);
    JS_FreeValue(ctx, parent);
}
#endif

/* WEB IDL §3.3.14 [Unscopable], AS §3.7.3 Interface prototype object PERFORMS IT — the %Symbol.unscopables%
 * object on the prototype being tagged, built from browser/idl_unscopables.h.
 *
 * §3.3.14 states the OUTCOME and defers the steps: "it indicates that an object that implements an interface
 * with the given interface member will not include its property name in any object environment record with it
 * as its base object … This is achieved by including the property name on the interface prototype object's
 * %Symbol.unscopables% property's value", and then "See § 3.7.3 Interface prototype object for the specific
 * requirements that the use of [Unscopable] entails." §3.7.3 is the algorithm, and it runs its [Unscopable]
 * block immediately after OrdinaryObjectCreate(proto) and BEFORE "Define the regular attributes of interface
 * on interfaceProtoObj" — which is why this is here rather than beside a member install: at this point in the
 * engine's own sequence NOT ONE MEMBER IS ON THE OBJECT YET, exactly as in the standard.
 *
 * IT IS THE SAME CALL AS THE CLASS STRING BECAUSE IT IS THE SAME ALGORITHM. §3.7.3 mints ONE unscopables
 * object per interface prototype object and defines ONE symbol-keyed property on it; the members contribute
 * only their identifiers. An annotation on an install entry would make every member of an interface re-decide
 * a fact about the INTERFACE, and it could not answer §3.7.3's outer condition at all — nothing standing at a
 * member's install knows whether it is the last one. idl_interface_tag is where a prototype object states
 * which interface it is, so it is the only place this question has an answer.
 *
 * THE MEMBER LIST IS DERIVED AND NEVER RESTATED. browser/idl_unscopables.h is generated from the real .idl by
 * engine/idlgen.mjs — the same reader that emits §3.7.3's proto step and §3.3.7's exposure sets — so the day
 * webref moves a [Unscopable] the table moves with it. A hand-kept list here would be the second copy of a
 * fact whose first copy is the artifact this engine's whole IDL toolchain exists to read.
 *
 * WHAT A PAGE SEES, which is the only reason any of this is worth building: ECMAScript §9.1.1.2.1
 * "HasBinding ( name )" step 5 reads %Symbol.unscopables% off the `with` binding object and step 6.b returns
 * false for a blocked name, so `with (el) { append }` reaches the ENCLOSING scope's `append` in a browser and
 * reached Element.prototype.append here. That is not a curiosity: seven of the nine members the corpus
 * declares [Unscopable] come from DOM's ParentNode and ChildNode MIXINS, which post-date the interfaces they
 * are included by, and the annotation is on them precisely because real pages already had bare identifiers of
 * those names inside `with`.
 *
 * ── THAT RESIDUAL IS DISCHARGED, AND ITS CLAUSE WAS HALF WRONG ──────────────────────────────────────────────
 *   What stood here said the ids are not checked against the members the engine installs, and named
 *   core/realm.c's §3.7.3 census as the carrier the next diff would extend. The check is below
 *   (idl_assert_unscopables_name_members) and the census IS the carrier — it records the prototype now, which
 *   is one extra argument and not a second walk: the fact that census already records is that this realm built
 *   an object for that interface, and only the object was being thrown away.
 *   THE CLAUSE WAS WRONG ABOUT THE SITE, WHICH IS THE HALF THAT WOULD HAVE BEEN EXECUTED. It pointed at
 *   realm_assert_interface_objects_asked, on the ground that it is the entry a caller uses to state that the
 *   realm is finished — and that entry states a §3.8 condition, no further property reference will be placed,
 *   while this check needs a
 *   §3.7.6/§3.7.7 one, every member is installed. They are two questions and their populations differ:
 *   core/realm.h says in its own words that "a realm that reaches no document install is not audited by it at
 *   all", and core/platform.c is its only non-fixture caller. Built to the clause, the check would have been
 *   silent for every realm a host brings up without a document — which is the shape a fixture uses. The site
 *   is the END OF THE PER-REALM INTRINSIC LIST instead, which runs for every realm and is the first point at
 *   which all five of this corpus's interfaces have their members: each declares its install with
 *   realm_declare_intrinsic and installs its members in the same function that tags its prototype.
 *   RECORDED RATHER THAN DELETED because the error is the ordinary one this project keeps measuring — a
 *   next-diff clause is a claim about THIS TREE written by someone who knew what was missing and was guessing
 *   at what fills it, and the guess here reached for the one entry that already said the words "the realm is
 *   finished" without asking finished FOR WHAT.
 */
static int idl_unscopables_row_cmp(const void *key, const void *row)
{
    return strcmp((const char *)key, ((const IdlUnscopablesRow *)row)->iface);
}

static void idl_install_unscopables(JSContext *ctx, JSValueConst proto, const char *iface)
{
    const IdlUnscopablesRow *r;
    JSValue unscopable_object;
    unsigned k, here;
    int ret;

    r = bsearch(iface, IDL_UNSCOPABLES, sizeof IDL_UNSCOPABLES / sizeof IDL_UNSCOPABLES[0],
                sizeof IDL_UNSCOPABLES[0], idl_unscopables_row_cmp);
    /* §3.7.3's OUTER CONDITION — "If interface has any member declared with the [Unscopable] extended
       attribute". A row exists exactly when the corpus declares one, so no row is no property at all, and that
       is observably different from the empty object the loop below can still produce: a page reads
       `Symbol.unscopables in Foo.prototype`. */
    if (r == NULL) return;

    /* "Let unscopableObject be OrdinaryObjectCreate(null)." */
    unscopable_object = JS_NewObjectProto(ctx, JS_NULL);
    CHECKF(!JS_IsException(unscopable_object),
           "\"%s\"'s Web IDL §3.7.3 %%Symbol.unscopables%% object could not be allocated", iface);
#if APICLIENT_DEV
    {
    JSValue had_proto;
    /* THE NULL [[Prototype]] IS LOAD-BEARING AND NOT TIDINESS. ECMAScript §9.1.1.2.1 "HasBinding ( name )"
       step 6.a is `Get(unscopables, name)`, which WALKS THE PROTOTYPE CHAIN — so an unscopables object built
       over %Object.prototype% answers truthy for `toString`, `valueOf`, `constructor`, `hasOwnProperty`,
       `isPrototypeOf`, `propertyIsEnumerable`, `toLocaleString` and `__proto__`, and `with (el) { toString }`
       would then skip a binding a browser resolves. Every one of those is a name real code puts in a `with`. */
    had_proto = JS_GetPrototype(ctx, unscopable_object);
    DCHECKF(JS_IsNull(had_proto),
            "\"%s\"'s Web IDL §3.7.3 %%Symbol.unscopables%% object was built with a [[Prototype]] — §3.7.3 says "
            "OrdinaryObjectCreate(null), and ECMAScript §9.1.1.2.1 \"HasBinding ( name )\" step 6.a's "
            "Get(unscopables, name) walks the chain, so every %%Object.prototype%% member would read as a "
            "blocked name and `with` would stop resolving it", iface);
    JS_FreeValue(ctx, had_proto);
    }
#endif

    /* "For each EXPOSED member member of interface that is declared with the [Unscopable] extended attribute:
       Let id be member's identifier. Perform ! CreateDataPropertyOrThrow(unscopableObject, id, true)."
       CreateDataProperty gives { [[Writable]]: true, [[Enumerable]]: true, [[Configurable]]: true }, which is
       JS_PROP_C_W_E — deliberately NOT the descriptor the symbol-keyed property below gets. The two are
       different steps of one algorithm and the standard spells them differently.
       THE EXPOSURE TEST IS PER MEMBER AND IT IS §3.3.7 step 1's, asked with the realm's own §3.3.8 global
       names — the same intersection idl_member_exposed_in_realm makes, spelled here rather than routed through
       it because that entry is keyed by IDENTIFIER over a table holding only [Global] interfaces' members, and
       `remove` and `slot` are not those interfaces' members. Its own banner says so: a prototype member's name
       looked up there would be answered out of an unrelated construct's exposure set. */
    here = realm_global_names(ctx);   /* one realm, one answer — read once rather than per member */
    for (k = 0; k < r->n; k++) {
        if (r->members[k].set != IDL_EXPOSED_STAR && !(r->members[k].set & here))
            continue;
        ret = JS_DefinePropertyValueStr(ctx, unscopable_object, r->members[k].id, JS_TRUE, JS_PROP_C_W_E);
        CHECKF(ret >= 0, "\"%s\"'s Web IDL §3.7.3 %%Symbol.unscopables%% object could not take `%s` — the "
                         "algorithm's own step is `! CreateDataPropertyOrThrow`, so nothing but an allocation "
                         "can refuse it on an object this function has just built", iface, r->members[k].id);
    }

    /* "Let desc be the PropertyDescriptor{[[Value]]: unscopableObject, [[Writable]]: false,
       [[Enumerable]]: false, [[Configurable]]: true}. Perform ! DefinePropertyOrThrow(interfaceProtoObj,
       %Symbol.unscopables%, desc)." That descriptor is JS_PROP_CONFIGURABLE and nothing else — the same one
       §3.7.3 gives the class string, which idl_interface_tag writes. */
    ret = JS_DefinePropertyValue(ctx, (JSValue)proto,
                                 JS_DupAtom(ctx, JS_WellKnownSymbolAtom(JS_WKS_UNSCOPABLES)),
                                 unscopable_object, JS_PROP_CONFIGURABLE);
    CHECKF(ret >= 0, "\"%s\"'s Web IDL §3.7.3 %%Symbol.unscopables%% property could not be defined on its "
                     "interface prototype object", iface);
    /* DefineProperty ANSWERING 0 IS NOT AN ALLOCATION FAILURE, it is a refusal — the object is not extensible,
       or already carries a non-configurable %Symbol.unscopables%. §3.7.3 writes `!` on this step, so neither
       can happen to an interface prototype object this engine has just created and has not yet frozen. */
    DCHECKF(ret == 1,
            "\"%s\"'s interface prototype object REFUSED Web IDL §3.7.3's %%Symbol.unscopables%% property "
            "without throwing — §3.7.3 performs that define with `!`, so the object is either not extensible "
            "or already carries a non-configurable one, and either means this object was tagged as an "
            "interface prototype object after something else had finished with it", iface);
}

#if APICLIENT_DEV
/* WEB IDL §3.7.3's [Unscopable] BLOCK, CHECKED AGAINST THE MEMBERS THE ENGINE ACTUALLY INSTALLED — the other
 * end of idl_install_unscopables, and the reason it is a separate entry called from somewhere else.
 *
 * WHAT IT ASKS. §3.7.3's loop writes "member's identifier", so every name in a prototype's %Symbol.unscopables%
 * object is a name that interface HAS. This asks that of the finished object: for each id the artifact
 * carries, the prototype must own a property of that name. A member the corpus declares [Unscopable] and this
 * engine has not built is the divergence — an unscopables entry for a name a page cannot reach, which is a
 * `with` statement declining to resolve a binding for a member that is not there either way, and a lie in
 * `Object.keys(Element.prototype[Symbol.unscopables])`.
 *
 * IT READS THE ARTIFACT AND NOT THE TABLE, which is the whole reason it is worth having. Re-deriving the id
 * list from IDL_UNSCOPABLES and checking THAT against the prototype would compare the table with the engine
 * and never see the install; walking the object the install actually produced compares what SHIPPED with the
 * engine, and catches an id the install wrote that no table row names as well as a member that is absent. It
 * is the same preference for asking a question of the RESULT that this file's other generated-table checks
 * make.
 *
 * IT CANNOT BE ASKED WHERE THE OBJECT IS BUILT, and that is a fact about the standard rather than about this
 * engine: §3.7.3 defines %Symbol.unscopables% BEFORE "Define the regular attributes of interface on
 * interfaceProtoObj", so at idl_install_unscopables not one member is on the object yet and every id would
 * read as absent. The check therefore needs a LATER site and a way back to the object, which is why
 * core/realm.c's §3.7.3 census now carries the prototype as its value.
 *
 * WHY THE END OF THE PER-REALM INTRINSIC LIST AND NOT THE END OF THE REALM. Every interface that carries a row
 * today — CharacterData, Document, DocumentFragment, DocumentType, Element — declares its install with
 * realm_declare_intrinsic and defines its members inside the same function that tags its prototype, so the end
 * of that loop is the first point at which all of them are finished. The other end a realm has,
 * realm_assert_interface_objects_asked, is LATER and would also work for a Window — and it is the wrong site,
 * because core/realm.h says in its own words that "a realm that reaches no document install is not audited by
 * it at all". That entry states a §3.8 condition (no further property reference will be placed) and this one
 * needs a §3.7.6/§3.7.7 condition (every member is installed); the two are different questions and only one of
 * them is true of every realm. Hanging this on the §3.8 entry would have made it silent for exactly the realms
 * a fixture builds directly.
 *
 * A REALM THAT NEVER BUILT THE INTERFACE IS OUTSIDE THE POPULATION AND NOT A FAILURE. The census records the
 * ASK — a prototype was tagged — so a worker realm, which has no Element, has no row and is skipped. A census
 * of what LANDED would fire on every Window-only interface in a worker realm, which is §3.3.7 [Exposed]
 * working. */
void idl_assert_unscopables_name_members(JSContext *ctx)
{
    unsigned i, k;

    for (i = 0; i < sizeof IDL_UNSCOPABLES / sizeof IDL_UNSCOPABLES[0]; i++) {
        const char *iface = IDL_UNSCOPABLES[i].iface;
        JSValue proto = realm_interface_prototype_object(ctx, iface);
        JSValue unscopables;
        JSPropertyEnum *tab = NULL;
        uint32_t n = 0;
        JSPropertyDescriptor d;
        int got;

        if (!JS_IsObject(proto)) { JS_FreeValue(ctx, proto); continue; }

        /* THE INSTALL RAN. A row exists, so §3.7.3's outer condition is met for this interface, and the
           prototype is in this realm's census — which means idl_interface_tag ran on it and this property is
           owed. Reading it as an OWN property rather than through the chain is deliberate: Element inherits
           Node, and a `Symbol.unscopables` found one prototype up would be a different interface's answer. */
        got = JS_GetOwnSlotDesc(ctx, &d, proto, JS_WellKnownSymbolAtom(JS_WKS_UNSCOPABLES));
        DCHECKF(got == 1,
                "\"%s\"'s interface prototype object carries no OWN %%Symbol.unscopables%% property, and "
                "browser/idl_unscopables.h has a row for it — Web IDL §3.7.3 Interface prototype object "
                "defines one for every interface that declares an [Unscopable] member, idl_install_unscopables "
                "is the one place that happens, and this realm's census says its prototype was tagged. Either "
                "something replaced the property after the tag call, or the tag ran on a different object than "
                "the one the members went onto", iface);
        unscopables = d.value;
        d.value = JS_UNDEFINED;
        JS_FreeValue(ctx, d.getter);
        JS_FreeValue(ctx, d.setter);

        /* AND IT IS STILL THE OBJECT §3.7.3 MINTED. The property is [[Configurable]], so a later install CAN
           replace it; a replacement with a chained object would make every %Object.prototype% member read as a
           blocked name, which is the same divergence idl_install_unscopables asserts against at the mint. */
        {
            JSValue had = JS_GetPrototype(ctx, unscopables);
            DCHECKF(JS_IsObject(unscopables) && JS_IsNull(had),
                    "\"%s\"'s %%Symbol.unscopables%% is no longer the null-prototype object Web IDL §3.7.3 "
                    "mints — ECMAScript §9.1.1.2.1 \"HasBinding ( name )\" step 6.a's Get(unscopables, name) "
                    "walks the chain, so a replacement carrying %%Object.prototype%% blocks `toString`, "
                    "`valueOf` and `constructor` in every `with` over this interface", iface);
            JS_FreeValue(ctx, had);
        }

        /* THE QUESTION ITSELF: every id the object carries names a member this prototype OWNS. */
        /* EVERY string key, not only the enumerable ones. §3.7.3 makes each id enumerable, so the two sets
           agree today — and a check that asked only for the enumerable ones would be blind to exactly the
           defect that made them disagree, which is the population this walk exists to see. */
        got = JS_GetOwnPropertyNames(ctx, &tab, &n, unscopables, JS_GPN_STRING_MASK);
        DCHECKF(got == 0, "\"%s\"'s Web IDL §3.7.3 %%Symbol.unscopables%% object could not be enumerated — the "
                          "same spelling core/realm.c's §3.7.3 census walk uses for the same failure on the "
                          "same kind of object, and the only way it fails is allocation", iface);
        for (k = 0; k < n; k++) {
            int has = JS_GetOwnSlotDesc(ctx, &d, proto, tab[k].atom);
            const char *id;

            if (has == 1) { JS_FreeValue(ctx, d.value); JS_FreeValue(ctx, d.getter); JS_FreeValue(ctx, d.setter); }
            id = JS_AtomToCString(ctx, tab[k].atom);
            DCHECKF(has == 1,
                    "\"%s\"'s Web IDL §3.7.3 %%Symbol.unscopables%% object names `%s` and \"%s\".prototype has "
                    "no own property of that name — §3.7.3's loop writes \"member's identifier\", so every id "
                    "in that object is a member the interface HAS, and this engine has not installed it. "
                    "`node engine/idlgen.mjs` reports the same member ABSENT on this interface's row, which is "
                    "the cross-check that says the gap is in the engine and not in browser/idl_unscopables.h. "
                    "Build the member in its own component; do not drop the row, which is the corpus's answer "
                    "and not this engine's to edit", iface, id ? id : "?", iface);
            if (id) JS_FreeCString(ctx, id);
        }
        JS_FreePropertyEnum(ctx, tab, n);
        JS_FreeValue(ctx, unscopables);
        JS_FreeValue(ctx, proto);
    }
}
#endif

/* §3.7.3: EVERY INTERFACE PROTOTYPE OBJECT CARRIES @@toStringTag, whose value is the interface's IDENTIFIER and
   whose attributes are { writable: false, enumerable: false, configurable: true }. It is what makes
   `Object.prototype.toString.call(new Blob())` answer "[object Blob]" — the brand check a page performs without
   `instanceof`, and the one wpt's own assert_class_string makes about every interface it touches.
   NOT ONE INTERFACE IN THIS ENGINE HAD IT. Every one of them answered "[object Object]", which is Web IDL's rule
   missed twenty-two times over — the shape a per-component rule always ends up in, and why this is one call the
   interface makes rather than a line each of them remembers.
   IT IS ALSO WHERE §3.7.3's PROTO STEP IS ASSERTED, and the two belong at one call for the same reason: the tag
   is what makes the [[Prototype]] link CHECKABLE, so the object that writes the tag is the object that can read
   the one above it. The assertion runs BEFORE the write, so a chain built wrong aborts naming the interface it
   was about to become rather than after it already is one. */
void idl_interface_tag(JSContext *ctx, JSValueConst proto, const char *iface)
{
    DCHECK(JS_IsObject(proto), "an interface's @@toStringTag was installed on something that is not an object");
    DCHECK(iface != NULL && *iface, "an interface prototype object was tagged with no identifier — §3.7.3 makes "
                                    "the class string the interface's qualified name, so there is nothing to "
                                    "write and nothing below can name what this object's [[Prototype]] must be");
#if APICLIENT_DEV
    idl_assert_inherits(ctx, proto, iface);
    /* AND THE OBJECT IS COUNTED, because this call is the only observation of §3.7.3's mint that SURVIVES the
       failure core/realm.h's owed-half assertion is about: a component that stops asking §3.8 for the property
       goes on building the prototype, and the prototype is what is in hand here. */
    realm_note_interface_prototype_object(ctx, proto, iface);
#endif
    /* §3.7.3's class string: { writable: false, enumerable: false, configurable: true }. */
    JS_DefinePropertyValue(ctx, (JSValue)proto, JS_DupAtom(ctx, JS_WellKnownSymbolAtom(JS_WKS_TO_STRING_TAG)),
                           JS_NewString(ctx, iface), JS_PROP_CONFIGURABLE);
    /* §3.7.3's [Unscopable] BLOCK, on the same object and in the same call. §3.7.3 runs it between
       OrdinaryObjectCreate(proto) and "Define the regular attributes of interface on interfaceProtoObj", and
       this call site is at exactly that point in the engine's own sequence — every component tags its
       prototype immediately after allocating it and installs its members afterwards.
       THE TWO SYMBOL-KEYED PROPERTIES' RELATIVE ORDER IS NOT THE STANDARD'S TO FIX, so nothing here depends on
       it: the [Unscopable] block is a step of §3.7.3's numbered algorithm and the class string is a
       declarative sentence about the finished object ("The class string of an interface prototype object is
       the interface's qualified name"), stated outside the steps. The write goes second only so that the
       assertion above still aborts naming the interface this object was ABOUT to become. */
    idl_install_unscopables(ctx, proto, iface);
    /* §3.7.3's "Define the iteration methods of interface on interfaceProtoObj", the part of it that is Web IDL
       §3.7.9 Iterable declarations step 1.1: the symbol-keyed @@iterator. It follows the [Unscopable] block as
       §3.7.3 orders them; the string-keyed members §3.7.3 defines before it are ordered apart from symbols by
       OrdinaryOwnPropertyKeys, so running it here is unobservable. */
    idl_indexed_define_iterator(ctx, proto, iface);
}

#if APICLIENT_DEV
void idl_assert_class_proto_mirrors(JSContext *ctx, JSClassID cls, JSValueConst owner, const char *iface,
                                    const char *at_file, int at_line)
{
    JSValue obj = JS_GetClassProto(ctx, cls), up, tag;
    JSPropertyEnum *tab = NULL;
    JSPropertyDescriptor td;
    uint32_t len = 0, i;
    const char *tag_s;

    DCHECKF(JS_IsObject(obj) && JS_IsObject(owner), "%s:%d asked whether a class prototype mirrors an object's "
            "members, and one of the two is not an object", at_file, at_line);
    up = JS_GetPrototype(ctx, owner);
    CHECK(!JS_IsException(up), "OOM reading the owner's [[Prototype]]");
    tag = JS_UNDEFINED;
    if (JS_IsObject(up) && JS_GetOwnSlotDesc(ctx, &td, up, JS_WellKnownSymbolAtom(JS_WKS_TO_STRING_TAG)) == 1) {
        tag = td.value;
        JS_FreeValue(ctx, td.getter);
        JS_FreeValue(ctx, td.setter);
    }
    tag_s = JS_IsString(tag) ? JS_ToCString(ctx, tag) : NULL;
    DCHECKF(tag_s != NULL && strcmp(tag_s, iface) == 0, "%s:%d: the owner's [[Prototype]] carries class string "
            "`%s`, not `%s` — the object whose members the prototype mirrors is not of the interface the "
            "caller names", at_file, at_line, tag_s ? tag_s : "(none)", iface);
    if (tag_s) JS_FreeCString(ctx, tag_s);
    JS_FreeValue(ctx, tag);
    JS_FreeValue(ctx, up);
    CHECK(JS_GetOwnPropertyNames(ctx, &tab, &len, obj, JS_GPN_STRING_MASK | JS_GPN_SYMBOL_MASK) == 0,
          "OOM listing a class prototype's own keys");
    for (i = 0; i < len; i++) {
        JSValue key = JS_AtomToValue(ctx, tab[i].atom);
        const char *name = JS_AtomToCString(ctx, tab[i].atom);
        JSPropertyDescriptor d;
        int sym = JS_IsSymbol(key), owned = JS_GetOwnSlotDesc(ctx, &d, owner, tab[i].atom);

        JS_FreeValue(ctx, key);
        JS_FreeValue(ctx, d.value);
        JS_FreeValue(ctx, d.getter);
        JS_FreeValue(ctx, d.setter);
        DCHECKF(!sym && owned == 1, "%s:%d: the prototype holds `%s`, which is %s — it is to carry the owner's "
                "members and nothing else, so every key on it is a string the owner also owns", at_file, at_line,
                name ? name : "?", sym ? "a symbol, not a member name" : "not an own property of the owner");
        JS_FreeCString(ctx, name);
    }
    JS_FreePropertyEnum(ctx, tab, len);
    JS_FreeValue(ctx, obj);
}
#endif

/* See idl_args.h. §3.13.1's class string on a NAMESPACE object — the same §3.2 descriptor as an interface
   prototype's tag, said through its own function because the object it is said about is a different kind and
   the auditor that reads these statements must be able to tell them apart. */
void idl_namespace_tag(JSContext *ctx, JSValueConst ns, const char *identifier)
{
    DCHECK(JS_IsObject(ns), "a §3.13.1 class string was installed on something that is not an object");
    DCHECK(identifier != NULL && *identifier,
           "a namespace object was tagged with no identifier — §3.13.1 makes the class string the NAMESPACE's "
           "identifier, so there is nothing to write");
    JS_DefinePropertyValue(ctx, (JSValue)ns, JS_DupAtom(ctx, JS_WellKnownSymbolAtom(JS_WKS_TO_STRING_TAG)),
                           JS_NewString(ctx, identifier), JS_PROP_CONFIGURABLE);
}

/* §3.7.10.2's ASYNCHRONOUS ITERATOR PROTOTYPE OBJECT is NOT an interface prototype object, and what it carries
   is nobody's IDL member: §3.7.10.2 defines `next`, and `return` when the interface has an asynchronous
   iterator return algorithm, and Web IDL defines nothing else on one. Its class string is "the result of
   concatenating the identifier of the interface and the string ' AsyncIterator'", and the composition lives
   here — one place, so it cannot be spelled two ways, and so that an object whose properties are nobody's
   members is DISTINGUISHABLE from an object the Web IDL gap audit merely failed to attribute. */
void idl_async_iterator_tag(JSContext *ctx, JSValueConst aproto, const char *iface)
{
    char name[128];

    DCHECK(JS_IsObject(aproto),
           "a §3.7.10.2 class string was installed on something that is not an object");
    DCHECK(iface != NULL && *iface,
           "a §3.7.10.2 asynchronous iterator prototype object was named for no interface — the class string "
           "IS the interface's identifier plus a suffix, so there is nothing to concatenate");
    snprintf(name, sizeof name, "%s AsyncIterator", iface);
    JS_DefinePropertyValue(ctx, (JSValue)aproto, JS_WellKnownSymbolAtom(JS_WKS_TO_STRING_TAG),
                           JS_NewString(ctx, name), JS_PROP_CONFIGURABLE);
}

/* §3.2.27's CREATE FROZEN ARRAY — see idl_args.h for why the preventExtensions half alone is not it. */
int idl_freeze_array(JSContext *ctx, JSValueConst arr)
{
    JSValue len_v;
    uint32_t n = 0, i;
    JSAtom k;
    int r;

    DCHECK(JS_IsArray(arr), "idl_freeze_array was handed something that is not an Array — a FrozenArray IS an "
                            "Array at §3.2.27's integrity level, and freezing anything else here would answer "
                            "a different type with the right name on it");
    len_v = JS_GetPropertyStr(ctx, arr, "length");
    if (JS_IsException(len_v)) return -1;
    r = JS_ToUint32(ctx, &n, len_v);
    JS_FreeValue(ctx, len_v);
    if (r < 0) return -1;
    /* Every own INDEX loses writable and configurable... */
    for (i = 0; i < n; i++) {
        char buf[16];
        snprintf(buf, sizeof buf, "%u", i);
        k = JS_NewAtom(ctx, buf);
        if (k == JS_ATOM_NULL) return -1;
        r = JS_DefineProperty(ctx, arr, k, JS_UNDEFINED, JS_UNDEFINED, JS_UNDEFINED,
                              JS_PROP_HAS_WRITABLE | JS_PROP_HAS_CONFIGURABLE);
        JS_FreeAtom(ctx, k);
        if (r < 0) return -1;
    }
    /* ...and so does `length`, which is the own property an array always has and the one a freeze that only
       prevented extensions left writable — `arr.length = 0` still emptied a "frozen" array. */
    k = JS_NewAtom(ctx, "length");
    if (k == JS_ATOM_NULL) return -1;
    r = JS_DefineProperty(ctx, arr, k, JS_UNDEFINED, JS_UNDEFINED, JS_UNDEFINED, JS_PROP_HAS_WRITABLE);
    JS_FreeAtom(ctx, k);
    if (r < 0) return -1;
    return JS_PreventExtensions(ctx, arr) < 0 ? -1 : 0;
}

/* The ONE mint and its §3.7.6 Attributes form, defined beside idl_step_function below because that is where
   every other minting form lives; declared here because the accessor installs reach them first. */
static JSValue idl_mint_accessor(JSContext *ctx, const char *name, int stepid, int expect);
/* §3.7.6's and §3.7.7's continue-step — defined beside the two tables it reads, forward-declared here because
   the first member-placing entry in this file stands above them. */
static bool idl_global_member_refused(JSContext *ctx, JSValueConst target, const char *name,
                                      const char *at_file, int at_line);
/* A member that passed the continue-step is installed: the dev-only census realm_awaits reads. */
#if APICLIENT_DEV
#define IDL_NOTE_MEMBER(ctx, target, name) realm_note_member_installed((ctx), (target), (name))
#else
#define IDL_NOTE_MEMBER(ctx, target, name) ((void)0)
#endif
/* And the ONE mint for an attribute whose getter is a plain C function — defined beside §3.7.6's receiver
   machinery below, because routing a global attribute's read through it is the whole of what it decides. */
static JSValue idl_mint_plain_getter(JSContext *ctx, JSValueConst target, const char *name,
                                     IdlGetter getter, int getter_magic);
/* Web IDL §3.4.2 [LegacyLenientSetter]'s setter and its declaration table — defined beside the other §3.7.6
   receiver machinery below for the same reason, and forward-declared here because the install form that mints
   one stands above them. */
static JSValue idl_lenient_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic);
static int idl_lenient_setter_declare(IdlThisIs is, const char *iface, const char *member);
/* Web IDL §3.7 Interfaces' implementation-check for a PLAIN-C attribute getter, and its declaration table —
   defined beside the same §3.7.6 receiver machinery below, and forward-declared here for the same reason: the
   install form that mints one stands above them. */
static JSValue idl_this_attribute_get(JSContext *ctx, JSValueConst this_val, int magic);
static int idl_this_getter_declare(IdlGetter getter, int magic, IdlThisIs is,
                                   const char *iface, const char *member);

/* IS THIS INSTALL PUTTING AN OWN PROPERTY ON THE REALM'S [Global] OBJECT? Web IDL §3.7.6's opening prose —
   "Regular attributes are exposed on the interface prototype object, unless the attribute is unforgeable or if
   the interface was declared with the [Global] extended attribute, in which case they are exposed on every
   object that implements the interface" — is what makes this the PLACEMENT question: an own property of the
   realm's global object is a member of that realm's [Global] interface, and a property on a prototype is not.
   IT ANSWERS WHERE AND NOT WHICH, WHICH IS THE HALF THAT USED TO BE FREE. This once read `Window is the only
   [Global] interface this engine has, so an own property of the global is a Window member`, and the second
   clause no longer follows from the first: `DedicatedWorkerGlobalScope` is `[Global=(Worker,DedicatedWorker)]`
   and core/realm.c builds a realm on it, so a TRUE answer here identifies the realm's global and says nothing
   about which interface that global implements. Which one it is is the REALM's to state — idl_global_names_are_window
   over realm_global_names is where that is asked, and idl_attribute_this asserts it at the read.
   IT COMPARES THE REALM'S GLOBAL AND NEVER READS A `globalThis` PROPERTY. The binding is a writable data
   property a page may reassign, so a receiver or a target taken from it is not necessarily the Window;
   JS_GetGlobalObject answers the realm's own object, which is the value §3.7.6 means by "realm's global
   object". Side-effect-free: the reference it takes is given straight back. */
static bool idl_target_is_realm_global(JSContext *ctx, JSValueConst target)
{
    JSValue g = JS_GetGlobalObject(ctx);
    bool same = JS_VALUE_GET_PTR(g) == JS_VALUE_GET_PTR(target);

    JS_FreeValue(ctx, g);
    return same;
}

/* ---- WEB IDL §3.7.6 Attributes' AND §3.7.7 Operations' `target`, ASKED AT THE INSTALL ----------------------
 *
 * A MEMBER'S RECEIVER INTERFACE IS NOT THE MEMBER'S TO CHOOSE — IT IS THE OBJECT IT IS BEING PUT ON. §3.7.7's
 * create an operation function reads "If jsValue does not implement the interface target, throw a TypeError",
 * and §3.7.6's create an attribute getter reads "If jsValue does not implement target, then:" before its own
 * throw; `target` in both is the "interface or namespace definition" whose members are being defined on this
 * object, never a fact the member states. idl_this_iface lets a member state it BY HAND, so the two can
 * disagree, and an install is the one moment both halves are in scope at once.
 *
 * IT IS THE DEFECT idl_seal_check_receivers CANNOT SEE, and that function's own comment is what names it: a
 * member "branded against a NEIGHBOURING component's predicate … is the only kind of receiver bug that makes a
 * member refuse a receiver a browser accepts". The seal compares members that name ONE identifier; a
 * copy-paste that took the predicate AND the identifier together is self-consistent, so the seal's pairing
 * agrees with itself and every receiver of that member is refused with nothing in this engine to say so.
 *
 * THE TARGET NAMES ITSELF AND THE ROUND TRIP IS WHAT MAKES THAT SOUND. §3.7.3 Interface prototype object says
 * "The class string of an interface prototype object is the interface's qualified name", so the tag
 * idl_interface_tag wrote IS the identifier — but two other entries in this file write that same property on
 * objects that are NOT interface prototype objects (idl_namespace_tag, idl_async_iterator_tag), so reading it
 * alone answers a different question from the one asked. Asking the realm's
 * §3.7.3 census for the object it recorded under that name and requiring it to BE this object rejects both
 * by IDENTITY rather than by naming them, which is what keeps this from being a third list to maintain.
 *
 * A TARGET THAT IS NOT ONE IS OUTSIDE THE POPULATION AND NOT A FAILURE, and that is Web IDL §3.7.7 Operations'
 * own opening sentence: "Regular operations are exposed on the interface prototype object, unless the operation
 * is unforgeable or the interface was declared with the [Global] extended attribute, in which case they are
 * exposed on every object that implements the interface". §3.7.6 Attributes states the same of an attribute, in
 * its own words. So a [Global] object, the instance a [LegacyUnforgeable] operation is defined on and the
 * interface object a static goes on all carry members and none of them is a §3.7.3 object. A prototype whose
 * census row does not exist YET is skipped by the same arm, which is what makes this answer the same whether a
 * component tags before or after its first install — the ordering is not a precondition of this check and no
 * component owes it one.
 *
 * THE ADDRESS TRAVELS WITH THE INSTALL, as it does at idl_global_member_refused and for its reason: a DCHECK
 * stamps the line it is WRITTEN at, every install that carries a pool member reaches this one line, and a
 * remedy with no site to apply it at is a crash nobody can act on. */
#if APICLIENT_DEV
static void idl_assert_receiver_is_target(JSContext *ctx, JSValueConst target, const char *name, int stepid,
                                          const char *at_file, int at_line)
{
    int idx = idl_member_of_step(stepid);
    const char *on;

    /* A member with no pool entry declares nothing (idl_install_step_method's population), and a member that
       states no receiver is the residual at idl_seal_check_receivers and not this question. */
    if (idx < 0 || idl_member(idx)->this_is == NULL) return;
    /* The interface this realm built `target` as, by address: never by reading the class string, a read that
       would materialize a lazily defined one in a dev build only. */
    on = realm_interface_prototype_name(ctx, target);
    if (on != NULL) {
        DCHECKF(strcmp(on, idl_member(idx)->this_iface) == 0,
                "%s:%d installs `%s` on \"%s\"'s Web IDL §3.7.3 Interface prototype object, and that member's "
                "declaration names \"%s\" as the interface §3.7 Interfaces' implementation-check is against — "
                "§3.7.7 Operations' create an operation function is \"If jsValue does not implement the "
                "interface target, throw a TypeError\" and §3.7.6 Attributes states the same of `target`, "
                "which is the definition whose members are being defined on THIS object, so the two cannot "
                "differ. Every receiver a page reaches this member on implements \"%s\" and is refused for not "
                "implementing \"%s\": the member is DEAD on every call, and the TypeError names an interface "
                "the page never touched. Either the idl_this_iface call copied a neighbouring component's "
                "predicate and identifier together, or this install was handed the wrong prototype",
                at_file, at_line, name ? name : "(unnamed member)", on, idl_member(idx)->this_iface,
                on, idl_member(idx)->this_iface);
    }
}
#define IDL_RECEIVER_IS_TARGET(c, t, n, s, f, l) idl_assert_receiver_is_target((c), (t), (n), (s), (f), (l))
#else
#define IDL_RECEIVER_IS_TARGET(c, t, n, s, f, l) ((void)0)
#endif

/* WEB IDL §3.7.6 Attributes' NAME FOR AN ACCESSOR'S FUNCTION OBJECT — the step every mint in this file used to
 * skip, and the reason it went unseen for as long as it did.
 *
 * §3.7.6 states it twice, once per algorithm, and the two sentences are the whole rule. The attribute getter
 * is created with "Let name be the string \"get \" prepended to attribute's identifier." followed by "Let F be
 * CreateBuiltinFunction(steps, 0, name, « », realm)"; the attribute setter ends "Let name be the string
 * \"set \" prepended to id." and "Let F be CreateBuiltinFunction(steps, 1, name, « », realm)". So an
 * attribute's PROPERTY is keyed by the identifier and the FUNCTIONS behind it are not: a browser answers
 * `Object.getOwnPropertyDescriptor(HTMLElement.prototype, "style").get.name` with "get style", never "style".
 *
 * WHY EVERY MINT GOT IT WRONG THE SAME WAY. The identifier is already in the installer's hand and it is
 * already the right string for four other things — the property key, the pool entry, §3.7.6's TypeError, and
 * [Replaceable]'s CreateDataPropertyOrThrow — so passing it on to the mint reads as obviously correct at every
 * site. Nothing in this engine could disagree: the length beside it was derived and asserted, and the name was
 * the one field of the descriptor no local instrument asks about. It took WPT's idlharness.js, which reads
 * `.name` off every member and diffs it against the published IDL, and the assertion it makes is this section
 * quoted back: `assert_equals(desc.get.name, "get " + member.name)`.
 *
 * THE PREFIX GOES ON THE FUNCTION OBJECT AND NOWHERE ELSE, WHICH IS WHAT MAKES THIS ONE COMPOSER RATHER THAN A
 * REWRITE OF THE ARGUMENT. The pool entry keeps the bare identifier because HTML §7.2.1.1 Integration with IDL
 * matches THAT against CrossOriginProperties's [[NeedsGetter]] and [[NeedsSetter]] rows — prefix it and every
 * cross-origin member silently stops matching, which is a security answer changed by a naming fix. The
 * [Replaceable] setter's own data keeps it for the same kind of reason: its steps end in
 * CreateDataPropertyOrThrow(jsValue, id, V), so `window.self = 1` must define `self` and not `set self`.
 * Composing HERE, into a buffer that reaches only the mint, is what keeps those four readers on the identifier
 * while the one reader §3.7.6 is about gets the composed string.
 *
 * `buf` is the CALLER'S, because JS_NewCFunction2 and JS_NewCFunctionData2 both intern the name into an atom
 * (js_new_c_function_data / JS_NewCFunction3 do `JS_NewAtom(ctx, name)`) and retain no pointer — so a stack
 * buffer that outlives the call is all this needs, and the composed string must NEVER be what a caller stores.
 *
 * IT IS NOT `static`, AND THAT IS NOT AN INVITATION. Everything above is performed FOR the installs in this
 * file; what reaches it from outside are the few members defined at a raw JS_DefinePropertyGetSet because no
 * installer form takes a plain C setter yet — see idl_args.h, which states that residual and what retires it.
 * Exporting a composer cannot be misused the way exporting a PREDICATE can: there is no call site at which
 * using this is the wrong thing to do, because using it IS the rule. */
const char *idl_accessor_name(char *buf, size_t cap, const char *id, IdlAccessorKind kind)
{
    int n;

    DCHECK(id != NULL && *id, "a Web IDL §3.7.6 Attributes accessor was named from an empty IDL identifier — "
                              "the composed name is the identifier with a prefix, so there is nothing to "
                              "prepend to");
    /* THE IDENTIFIER ARRIVES BARE, AND THAT IS AN INVARIANT WITH TWO EDGES. Compose twice and the member
       reports "get get style"; hand a prefixed identifier to the pool and HTML §7.2.1.1's cross-origin match
       is asked about a name no CrossOriginProperties row carries. The engine already contains four accessors
       spelled with the prefix BY HAND at raw JS_DefinePropertyGetSet sites, so the day one of those is routed
       through an installer this is the difference between a named abort and a wrong name nobody reads.
       The offender is NAMED because this composer is reached from every accessor install in the engine, and a
       crash reporting only this line would send its reader to read all of them. */
    DCHECKF(strncmp(id, "get ", 4) != 0 && strncmp(id, "set ", 4) != 0,
            "the IDL identifier '%s' already carries a Web IDL §3.7.6 Attributes accessor prefix — §3.7.6's "
            "prepend is performed HERE and only here, so an install hands this the bare identifier and the "
            "pool, the property key and the TypeError all keep it bare", id);
    n = snprintf(buf, cap, "%s%s", kind == IDL_ACCESSOR_SET ? "set " : "get ", id);
    /* A TRUNCATED NAME IS THIS DEFECT ARRIVING FROM THE OTHER SIDE — a member reporting a name no reading of
       the IDL produces — so the ceiling CRASHES rather than clamping. It is this engine's longest declared
       member plus a prefix, not a limit Web IDL §2 Lexical analysis imposes, so a longer identifier is a
       number to raise here and never a name to shorten. */
    DCHECKF(n > 0 && (size_t)n < cap,
            "the Web IDL §3.7.6 Attributes name for '%s' needs %d bytes and IDL_ACCESSOR_NAME_MAX is %d — "
            "raise it; a truncated accessor name is exactly the wrong name this composer exists to end",
            id, n + 1, (int)cap);
    return buf;
}

static void idl_define_accessor_step(JSContext *ctx, JSValueConst target, const char *name,
                                     int getter_stepid, int setter_stepid, int flags, const char *at_file,
                                     int at_line)
{
    JSAtom a;
    JSValue g = JS_UNDEFINED, st = JS_UNDEFINED;

    /* §3.7.6's CONTINUE-STEP — see idl_global_member_refused. Nothing is minted: the two step functions are
       built below, and a member this realm has no property for must cost neither. */
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) return;
    IDL_NOTE_MEMBER(ctx, target, name);
    a = JS_NewAtom(ctx, name);

    DCHECK(a != JS_ATOM_NULL, "an IDL accessor name could not be interned");
    DCHECK(getter_stepid >= 0, "idl_install_accessor_step with no getter — a write-only attribute installs "
                               "through idl_install_accessor, which is the form that takes no getter at all");
    /* §3.7.6's `target`, asked of BOTH pool members: an accessor's getter and its setter each state their own
       receiver, so each is its own answer to the same question about the same object. */
    IDL_RECEIVER_IS_TARGET(ctx, target, name, getter_stepid, at_file, at_line);
    /* Through the ONE mint, like every other member — an accessor's getter and setter are pool members too, and
       minting them by hand here is what left an attribute reporting itself as "(none)" in a diagnostic. */
    g = idl_mint_accessor(ctx, name, getter_stepid, 0);
    if (setter_stepid >= 0) {
        IDL_RECEIVER_IS_TARGET(ctx, target, name, setter_stepid, at_file, at_line);
        st = idl_mint_accessor(ctx, name, setter_stepid, 1);
    }
    JS_DefinePropertyGetSet(ctx, (JSValue)target, a, g, st, flags);
    JS_FreeAtom(ctx, a);
}

void idl_install_accessor_step_at(JSContext *ctx, JSValueConst target, const char *name,
                                  int getter_stepid, int setter_stepid, const char *at_file, int at_line)
{
    idl_define_accessor_step(ctx, target, name, getter_stepid, setter_stepid,
                             JS_PROP_CONFIGURABLE | JS_PROP_ENUMERABLE, at_file, at_line);
}

/* Web IDL §3.4.10 [LegacyUnforgeable] for a step getter: idl_install_accessor_unforgeable's descriptor. */
void idl_install_accessor_unforgeable_step_at(JSContext *ctx, JSValueConst target, const char *name,
                                              int getter_stepid, int setter_stepid, const char *at_file,
                                              int at_line)
{
    idl_define_accessor_step(ctx, target, name, getter_stepid, setter_stepid, JS_PROP_ENUMERABLE, at_file,
                             at_line);
}

/* WEB IDL §3.3.7 [Exposed]'s "is exposed in realm", for the conditions this engine models — see idl_args.h for
   why the question is asked HERE and the answer is stated by the component as data.
   THE NUMBER USED TO READ §3.9, WHICH IS "LEGACY PLATFORM OBJECTS" — a section that exists, is about
   [[GetOwnProperty]] on a legacy caller and has no exposure step in it at all. That is the wrong-citation
   failure this project calls worse than none: it reads as authoritative and sends the reader to a section that
   does not say what the code claims. It also could not be caught, and the reason is exactly the blind spot
   engine/citegen.mjs is required to state beside itself — the section RESOLVED, because §3.9 is a real
   section, and the citation carried no TITLE for the checker to disagree with. So it carries one now, which is
   what makes the next such mistake visible instead of silent.
   The algorithm is defined under that heading and its steps are numbered there: step 1 is the exposure set,
   step 2 is "If realm's settings object is not a secure context, and construct is conditionally exposed on
   [SecureContext], then return false", step 3 is [CrossOriginIsolated], step 4 returns true.
   NO INSTALL SITE MAY CALL IT, AND IT IS NO LONGER `static` — those two are not in tension, and the reason the
   second changed is worth more than the first. This used to be `static` on the argument that "a public
   predicate is an invitation to write `if (idl_exposed(ctx, ...))` at a call site, which is the per-member
   conditional the parameter exists to remove". That argument is unchanged and still binding FOR INSTALLS: the
   only way an install reaches this is to hand an installer the attribute the IDL states, and when a
   [SecureContext] member of a shape that has no exposed-form installer yet arrives (an operation — HTML's
   registerProtocolHandler is the one waiting), that installer gets the same parameter and the same one line.
   What the argument did not cover is a caller that INSTALLS NOTHING. core/platform.c's witness list is an
   ORACLE over the finished realm: it states, independently of any install, which names this realm's global
   must and must not carry, and then disagrees with reality. To do that it must decide the same §3.3.7 step 2
   the installs decided — and a witness that spelled the step itself (`exposure == IDL_EXPOSED ||
   secure_context_is(ctx)`) would be a SECOND STATEMENT of the algorithm, which is the restated rule an auditor
   must never contain. So the audit is a legitimate caller and an install is not, and the line between them is
   not visibility: it is whether the caller PUTS SOMETHING ON A REALM. A site that does may only declare its
   exposure; a site that merely asks what the realm should look like has nowhere else to ask.
   THE ORACLE'S OWN DATUM IS DELIBERATELY NOT DERIVED FROM THE INSTALL. The witness states each name's exposure
   itself rather than reading back what the gate did, because an oracle that takes its expectation from the
   thing it is checking asserts nothing: derived, a gate silently REMOVED would leave the record and the realm
   agreeing, and the direction that catches it — a [SecureContext] name PRESENT on a non-secure global — could
   not fire at all. */
/* WEB IDL §3.3.7 [Exposed] STEP 1's TWO SETS, READ — see idl_args.h for why both are generated and why this
   takes an identifier where `idl_exposed` takes an annotation.
   BOTH TABLES ARE SORTED BY THE GENERATOR, so both are reached with bsearch; the generator sorts with a plain
   code-unit comparison and Web IDL identifiers are ASCII, so that order and strcmp's are the same order and
   there is nothing to keep in step (idl_inheritance.h's own comment says the same of its rows). */
static int idl_exposure_row_cmp(const void *key, const void *row)
{
    return strcmp((const char *)key, ((const IdlExposureRow *)row)->name);
}

static int idl_global_row_cmp(const void *key, const void *row)
{
    return strcmp((const char *)key, ((const IdlGlobalRow *)row)->iface);
}

unsigned idl_global_names_of(const char *global_interface)
{
    const IdlGlobalRow *r;

    DCHECK(global_interface != NULL && *global_interface,
           "a realm was built stating no [Global] interface — Web IDL §3.3.7 step 1 asks which interface this "
           "realm's global object implements, and a realm that does not say has no answer to give");
    r = bsearch(global_interface, IDL_GLOBALS, sizeof IDL_GLOBALS / sizeof IDL_GLOBALS[0],
                sizeof IDL_GLOBALS[0], idl_global_row_cmp);
    /* CHECK AND NOT DCHECK, WHICH IS THE SAME CALL THE DEFINE BELOW ALREADY MAKES AND FOR THE SAME REASON. An
       unknown name gives this realm an EMPTY set of global names, and step 1 then fails for every construct
       whose exposure set is not `*` — so a release build would come up with its WHOLE PLATFORM SURFACE
       missing, silently, from one misspelt string. That is not "this engine's own logic is wrong", which is
       what a DCHECK asserts; it is a state production must not proceed from. The value is one this codebase
       computes (a host's literal), never bytes a stranger stated, so asserting on it hands nobody an abort
       switch. */
    CHECKF(r != NULL,
           "a realm was built stating it implements `%s`, which the platform's IDL does not declare with Web "
           "IDL §3.3.8 [Global] — browser/idl_exposure.h's IDL_GLOBALS is that corpus's own list, so either "
           "the name is misspelt or the interface this realm's global object implements is one webref does "
           "not ship", global_interface);
    return r->names;
}

/* HTML §8.1.3.5 "Secure contexts" step 1.2's and step 1.3's CONDITIONS — "If global is a WorkerGlobalScope"
   and "If global is a WorkletGlobalScope" — asked of the §3.3.8 [Global] global names a realm already holds.

   WHY THE MASK ANSWERS AN INHERITANCE QUESTION, which is the one thing a reader should check before trusting
   these. §8.1.3.5's condition is an INTERFACE test, and what a realm stores is the resolved global-name set —
   so these two are only correct if the `Worker` name and "inherits WorkerGlobalScope" pick out the same rows.
   They do, and it is DERIVED rather than asserted: over IDL_GLOBALS' nine rows, browser/idl_inheritance.h
   makes DedicatedWorker, RTCIdentityProvider, ServiceWorker and SharedWorker the four whose ancestry contains
   `WorkerGlobalScope`, and those are exactly the four IDL_GLOBAL_WORKER rows; the same holds of WORKLET and
   `WorkletGlobalScope` over the other four, and `Window` carries neither. Both facts come out of the corpus's
   own tables, so the day webref adds a [Global] interface that breaks the coincidence, the DCHECK below is
   what says so rather than a member answering out of the wrong arm.

   THEY LIVE HERE AND NOT IN core/realm.c, WHICH IS WHERE THE CALLER IS, for a mechanical reason worth stating
   because it looks like the wrong home: the global-name bits are browser/idl_exposure.h's enum, this file is
   the one translation unit that includes that header unconditionally, and realm.c includes it only under
   APICLIENT_DEV — so moving the include out of that guard to reach two constants would leave IDL_EXPOSURE and
   IDL_GLOBALS unused in a release build, which is a -Wunused-const-variable in a shared tree. The §3.3.8
   vocabulary is this component's anyway: idl_global_names_of above resolves a name INTO the mask, and these
   two read a meaning OUT of it, which is the same question one step apart.

   TWO PREDICATES AND NOT ONE ENUM, because they are two of §8.1.3.5's conditions and a caller asks whichever
   step it is standing at. One bit is a FACT; each of these is a QUESTION asked of it. */
bool idl_global_names_are_worker(unsigned global_names)
{
    DCHECK(!(global_names & IDL_GLOBAL_WORKER) || !(global_names & IDL_GLOBAL_WORKLET),
           "a realm's Web IDL §3.3.8 [Global] global names carry BOTH `Worker` and `Worklet` — HTML §8.1.3.5 "
           "Secure contexts asks step 1.2's WorkerGlobalScope question before step 1.3's WorkletGlobalScope "
           "one, so a global that is both would take the worker arm and the two arms answer differently. No "
           "row of browser/idl_exposure.h's IDL_GLOBALS carries both; a corpus that grows one has made "
           "§8.1.3.5's branch order observable and it must then be read off the interface's ancestry rather "
           "than off this mask");
    return (global_names & IDL_GLOBAL_WORKER) != 0u;
}

bool idl_global_names_can_block(unsigned global_names)
{
    return (global_names & (IDL_GLOBAL_DEDICATEDWORKER | IDL_GLOBAL_SHAREDWORKER)) != 0u;
}

bool idl_global_names_are_worklet(unsigned global_names)
{
    return (global_names & IDL_GLOBAL_WORKLET) != 0u;
}

/* WEB IDL §3.8 Platform objects implementing interfaces' STEP 3.1.4's SECOND CONJUNCT — "and target implements
   the Window interface". Same mask, third question, and the derivation runs the same way as the two above:
   browser/idl_exposure.h's IDL_GLOBALS gives IDL_GLOBAL_WINDOW to exactly one of its nine rows, `Window`, so
   the bit and the interface pick out the same realms. Unlike §8.1.3.5's pair this one has a one-row witness
   rather than an ancestry one, which is why the DCHECK below is about a COLLISION rather than about ancestry:
   what would break the equivalence is a SECOND [Global] interface whose global names include `Window`, and the
   observable form of that is a realm carrying `Window` together with a name from another global family. */
bool idl_global_names_are_window(unsigned global_names)
{
    DCHECK(!(global_names & IDL_GLOBAL_WINDOW) ||
           global_names == IDL_GLOBAL_WINDOW,
           "a realm's Web IDL §3.3.8 [Global] global names carry `Window` together with another global name — "
           "browser/idl_exposure.h's IDL_GLOBALS gives IDL_GLOBAL_WINDOW to the `Window` row and to no other, "
           "which is the whole reason this bit answers §3.8 step 3.1.4's INTERFACE question. A corpus that "
           "grows a second [Global] interface naming `Window` has made that false, and step 3.1.4 must then be "
           "asked of the realm's [Global] interface rather than of this mask");
    return (global_names & IDL_GLOBAL_WINDOW) != 0u;
}

bool idl_exposed_in_realm(JSContext *ctx, const char *identifier)
{
    const IdlExposureRow *r;

    DCHECK(identifier != NULL && *identifier,
           "Web IDL §3.3.7 step 1 was asked about no identifier — the exposure set is a property of a NAMED "
           "construct, and there is nothing else to key it by");
    r = bsearch(identifier, IDL_EXPOSURE, sizeof IDL_EXPOSURE / sizeof IDL_EXPOSURE[0],
                sizeof IDL_EXPOSURE[0], idl_exposure_row_cmp);
    /* A NAME WITH NO ROW IS EXPOSED — idl_args.h states why the silent direction is the sound one. */
    if (r == NULL || r->set == IDL_EXPOSED_STAR) return true;
    return (r->set & realm_global_names(ctx)) != 0u;
}

static int idl_member_exposure_row_cmp(const void *key, const void *row)
{
    return strcmp((const char *)key, ((const IdlMemberExposureRow *)row)->name);
}

/* NOT UNDER `#if APICLIENT_DEV`, AND THE RELEASE BUILD IS WHAT SAYS SO. check.h's release `DCHECKF` keeps
   `(void)sizeof(cond)` and runs its arguments through APICLIENT_FMT_UNUSED, so every identifier a dev-only
   assertion names must still be DECLARED in a release translation unit — the condition is unevaluated, not
   absent. Guarding these two produced two hard errors at -DAPICLIENT_DEV=0 and nothing at all at =1, which is
   the asymmetry that makes checking both builds the rule rather than the belt-and-braces. */
static int idl_global_member_name_cmp(const void *key, const void *row)
{
    return strcmp((const char *)key, *(const char *const *)row);
}

/* WHICH §3.3.8 [Global] INTERFACE THIS REALM'S GLOBAL OBJECT IMPLEMENTS, spelled for a crash message. The
   realm stores the MASK (core/realm.c resolves it once, through idl_global_names_of, from the identifier the
   host stated), and the identifier is what a reader needs in front of them — so it is read BACK out of the
   same IDL_GLOBALS row the mask came from rather than remembered anywhere. Dev-only, because its only caller
   is a DCHECK's message. */
static const IdlGlobalRow *idl_realm_global_row(JSContext *ctx)
{
    unsigned names = realm_global_names(ctx);
    size_t i;

    for (i = 0; i < COUNTOF(IDL_GLOBALS); i++)
        if (IDL_GLOBALS[i].names == names) return &IDL_GLOBALS[i];
    return NULL;
}

static const char *idl_realm_global_interface(JSContext *ctx)
{
    const IdlGlobalRow *r = idl_realm_global_row(ctx);

    /* Unreachable while every mask comes from idl_global_names_of, which returns a row's own `names` — and a
       message is the wrong place to abort, so this says what it could not name instead of asserting it. The
       band reader below does assert it, because there the row is not decoration but the operand. */
    return r ? r->iface : "a [Global] interface no IDL_GLOBALS row's global names match";
}

/* WEB IDL §3.8's OWN-PROPERTY BAND FOR *THIS* REALM — does the [Global] interface this realm's global object
   implements DECLARE `name`, or would putting it here be a member only a PROTOTYPE may carry?
   IT IS NOT A NARROWING OF THE CHAIN-WIDE UNION THAT USED TO BE ASKED HERE, IT IS A DIFFERENT QUESTION. That
   union — every member of every [Global] interface and of everything one of them inherits — answers what
   §3.3.7 step 1 needs, which realms a member must be REMOVED from, where removing a name reachable up the
   prototype chain is the one direction it must never fail in. This asks the opposite: which names §3.8 WRITES
   ONTO the object. A name reachable up the chain is exactly a name that must NOT be written, so the union was
   the wrong operand here by the width of every ancestor — and that width is not academic: `setTimeout`,
   `fetch`, `structuredClone` and `queueMicrotask` are all in it, all declared by `Window` alone, and all
   reachable in a worker realm only through `WorkerGlobalScope.prototype`. Asked of the union, an install of
   one of them onto a WORKER global PASSED, which is the §3.8 violation whose only symptom is a descriptor
   read. browser/idl_exposure.h states at its foot why the union is no longer emitted at all.
   THE ROW IS THE OPERAND AND THE MASK IS THE KEY, because that is what a realm HAS: core/realm.c resolves the
   host's identifier once at install and keeps the resolved global names, so the identifier is not there to
   look up. engine/idlgen.mjs refuses to emit two rows with the same mask, which is what makes that inverse a
   function rather than a guess — see the paragraph it states the refusal in.
   BOTH OPERANDS ARE THINGS THIS CODEBASE COMPUTED: the generated band, and the [Global] identifier this
   realm's own host stated. Nothing a page or a server states reaches either, which is what makes an abort
   above this sound rather than a switch somebody else holds. */
static bool idl_realm_global_declares(JSContext *ctx, const char *name)
{
    const IdlGlobalRow *r = idl_realm_global_row(ctx);

    DCHECK(r != NULL,
           "a realm's Web IDL §3.3.8 [Global] global names match no row of browser/idl_exposure.h's "
           "IDL_GLOBALS — every mask reaches a realm through idl_global_names_of, which returns a row's own "
           "`names` and CHECKs the identifier it was given, so a mask that names no row is a value this engine "
           "computed and then lost. §3.8's own-property band is per-interface and there is no interface here "
           "to read it from");
    return bsearch(name, r->own, r->n_own, sizeof r->own[0], idl_global_member_name_cmp) != NULL;
}

/* WEB IDL §3.3.7 [Exposed] STEP 1 OVER §3.7.6's AND §3.7.7's VOCABULARY — see idl_args.h for why this is a
   second table rather than a second lookup into IDL_EXPOSURE, and for the residual the union carries.
   THE TABLE IS SORTED BY THE GENERATOR AND ITS IDENTIFIERS ARE ASCII, which idlgen.mjs refuses to emit
   otherwise, so this bsearch and that sort are the same order — the identical argument IDL_EXPOSURE's reader
   above makes, and it has to be made again because the two arrays are sorted by two calls. */
bool idl_member_exposed_in_realm(JSContext *ctx, const char *member)
{
    const IdlMemberExposureRow *r;

    DCHECK(member != NULL && *member,
           "Web IDL §3.3.7 step 1 was asked about no member — §3.7.6 Attributes asks it of an attribute and "
           "§3.7.7 Operations of an operation, and each of those is a NAMED member with nothing else to key "
           "the question by");
    r = bsearch(member, IDL_MEMBER_EXPOSURE, sizeof IDL_MEMBER_EXPOSURE / sizeof IDL_MEMBER_EXPOSURE[0],
                sizeof IDL_MEMBER_EXPOSURE[0], idl_member_exposure_row_cmp);
    /* A NAME WITH NO ROW IS EXPOSED — §3.3.7's `*`, and idl_args.h states why the silent direction is the
       sound one. THE OTHER READING OF THIS SILENCE — a name that is no [Global] interface's member at all —
       IS ASKED AT idl_global_member_refused BELOW AND NOT HERE, and the move is the point rather than a
       tidy-up: this predicate is reached only through that door today, so the assert stood on a precondition
       it INHERITED from a `&&`'s evaluation order instead of one it could state. The door tests the target
       first and carries the caller's install site; both are things this function does not have. */
    if (r == NULL) return true;
    return (r->set & realm_global_names(ctx)) != 0u;
}

/* ---- WEB IDL §3.7.3's NOT-[Global] ARM, AS THE OBJECT AN INSTALL ASKS FOR ---------------------------------
 *
 * WHICH OBJECT A MEMBER GOES ON IS §3.7.3's OWN CONDITIONAL AND NEVER A REALM TEST — "If interface is not
 * declared with the [Global] extended attribute, then: Define the regular attributes of interface on
 * interfaceProtoObj, given realm", against §3.8 Platform objects implementing interfaces' other arm, "If
 * interface is declared with the [Global] extended attribute, then: Define the regular operations of
 * interface on instance, given realm". A component that owns a MIXIN member has to ask it in every realm,
 * because §2.3 Interface mixins makes that member the INCLUDING interface's own and the including interface
 * differs by realm: HTML §8.2 The WindowOrWorkerGlobalScope mixin is included by `Window`, which IS [Global],
 * and by `WorkerGlobalScope`, which is NOT.
 *
 * IT ASKS THE GENERATED BAND AND NEVER A REALM KIND, WHICH IS THE WHOLE OF WHY IT EXISTS RATHER THAN THE FIVE
 * LINES EACH COMPONENT WAS WRITING. `if (a worker prototype exists) … else … the global` is a HAND-PICKED LIST
 * OF REALM KINDS wearing a routing costume: it answers correctly for the two realms this engine builds today
 * and installs onto the GLOBAL in a ServiceWorker, SharedWorker or Worklet realm, each of which
 * browser/idl_exposure.h already carries an IDL_GLOBALS row for and none of whose bands contains `crypto`,
 * `performance` or `indexedDB`. The band is derived from the harvested IDL by engine/idlgen.mjs, so the
 * question cannot drift from the corpus and no component has to know which realm kinds exist.
 *
 * IT DOES NOT DECIDE §3.3.7 STEP 1, which is asked at idl_global_member_refused below and asserted there
 * against both tables. A member this realm does not expose keeps the GLOBAL as its target and is refused at
 * that door; answering it here would put one algorithm in two places and give the refusal two spellings.
 *
 * THE ANSWER IS REGISTERED DATA BECAUSE OF THE LAYERING, not because a call would be awkward. A worker
 * realm's object is `WorkerGlobalScope.prototype`, which core/workers/worker_global_scope.c builds, and
 * core/ may not include core/workers/ — that inverts the dependency and makes every host that installs an
 * attribute link the worker layer. So the owning component hands over a REALM-AWARE FUNCTION, exactly as
 * core/events/event_target.h's event_target_set_worker_global_scope_terms already hands that component's
 * brand to a layer that must not name it, and for the same reason the registration is AGENT-SCOPED: the
 * function answers JS_UNDEFINED in a realm that has no such object, so one registration serves every realm.
 *
 * ONE REGISTRATION IS THE WHOLE ANSWER ONLY WHILE ONE NON-[Global] ANCESTOR CAN REACH THIS CALL, WHICH IS A
 * FACT ABOUT THE CORPUS AND NOT A CHOICE HERE. Derived from the harvested IDL through webidl2, the deepest
 * [Global] chain is `DedicatedWorkerGlobalScope : WorkerGlobalScope : EventTarget` — TWO non-[Global]
 * ancestors, so the outer one is real. EventTarget's three members never arrive here: core/events/
 * event_target.c defines them only on `EventTarget.prototype`, and browser/idl_exposure.h's
 * IDL_PROTOTYPE_ONLY names them as never-own-anywhere for every realm. A SECOND registration is therefore the
 * day that stops being true, and it aborts naming both claimants rather than replacing the first.
 *
 * NAMED RESIDUAL. NOT COVERED: the registry is keyed on the REALM and not on the interface that DECLARES the
 * member, so a realm with two reachable non-[Global] ancestors cannot be served — the second would have to
 * pick between two prototypes and this call has nothing to pick with. NEXT DIFF: the DATUM, not the
 * transport, because the transport already exists twice over and naming it as the work would send a reader to
 * build what is there. core/realm.h's realm_note_interface_prototype_object already records every §3.7.3
 * prototype a realm builds BY IDENTIFIER, and realm_interface_prototype_object hands back one a class slot holds —
 * so the object for ANY declaring interface is one call away and no registration is needed at all. What is missing is which
 * interface to ask for: engine/idlgen.mjs emits the per-[Global] own bands and nothing that maps a MEMBER to
 * the interface that DECLARES it, so the next diff is that table, after which this call reads it and asks the
 * realm rather than reading a registered function. Both halves are gated on one more thing, which
 * core/workers/worker_global_scope.h already names: that census is `#if APICLIENT_DEV`, so a release build
 * cannot reach a realm's prototype by name and the registration below is what a release build has.
 * HOW ITS ABSENCE WOULD SHOW: the duplicate-registration DCHECKF below fires at agent declaration, naming the
 * two interfaces, before any realm is built. */
static JSValue (*g_ancestor_proto_of_realm)(JSContext *ctx);
static IdlThisIs   g_ancestor_this_is;
static const char *g_ancestor_iface;

void idl_set_global_ancestor_terms(JSValue (*proto_of_realm)(JSContext *ctx), IdlThisIs this_is,
                                   const char *iface)
{
    DCHECK((proto_of_realm == NULL) == (this_is == NULL),
           "Web IDL §3.7.3's not-[Global] terms were registered with an object and no brand or the other way "
           "round — §3.7.6 \"Attributes\"' create an attribute setter step 4.5.3 asks whether the receiver "
           "implements `target`, and on this arm `target` is the DECLARING interface, so the object and the "
           "predicate that answers for it are one fact and are stated together or not at all");
    DCHECK((proto_of_realm == NULL) == (iface == NULL),
           "Web IDL §3.7.3's not-[Global] terms were registered with a function and no interface identifier "
           "or the other way round — the identifier is what the duplicate-registration abort names, so a pair "
           "with one half missing is a claimant that cannot be reported");
    if (proto_of_realm != NULL)
        DCHECKF(g_ancestor_proto_of_realm == NULL,
                "`%s` has already registered Web IDL §3.7.3's interface prototype object for this agent and "
                "`%s` is registering a second — the registry is keyed on the REALM rather than on the "
                "interface that DECLARES a member, so it can serve exactly one reachable non-[Global] "
                "ancestor. That was a fact about the corpus and it has stopped being one. DO NOT ADD A SECOND "
                "SLOT: core/realm.h's realm_interface_prototype_object already hands back this realm's §3.7.3 "
                "prototype for any identifier a class slot holds, so what is missing is the map from a MEMBER to the interface "
                "that DECLARES it — engine/idlgen.mjs emits the per-[Global] own bands and not that one. "
                "Build it, read it here, and ask the realm; the named residual above this function states the "
                "one thing that still gates it, which is that the census is dev-only",
                g_ancestor_iface, iface);
    else
        DCHECK(g_ancestor_proto_of_realm != NULL,
               "Web IDL §3.7.3's not-[Global] terms were cleared twice — the registration is agent-scoped and "
               "its owner clears it at release, so a second clear is a second owner");
    g_ancestor_proto_of_realm = proto_of_realm;
    g_ancestor_this_is = this_is;
    g_ancestor_iface = iface;
}

JSValue idl_global_member_target_at(JSContext *ctx, JSValueConst global, const char *name,
                                    const char *at_file, int at_line)
{
    JSValue proto;

    DCHECK(at_file != NULL,
           "a member asked Web IDL §3.7.3 for its object with no install site — idl_args.h's IDL_SITE macro "
           "is what supplies it at the call, and the abort below names that site because this function has "
           "one caller per member and a line here would name none of them");
    DCHECK(name != NULL && *name,
           "Web IDL §3.7.3's conditional was asked about no member — both of its arms are keyed on the "
           "generated band, which is a table of member NAMES and has nothing else to look a member up by");
    DCHECK(idl_target_is_realm_global(ctx, global),
           "Web IDL §3.7.3's conditional was asked with something that is not this realm's global object — "
           "the question it answers is which of TWO objects a member goes on, and the [Global] arm's object "
           "is the realm's global by definition, so a caller holding anything else has already decided");

    /* §3.3.7 step 1 is NOT asked here. A member this realm does not expose keeps the global and meets
       idl_global_member_refused, which is where that step lives and where both generated tables are asserted
       to agree about the refusal. */
    if (!idl_member_exposed_in_realm(ctx, name)) return JS_DupValue(ctx, global);

    /* §3.8's arm — this realm's own [Global] interface declares the member, so §3.8 WRITES it onto the
       instance and the global is the target. idl_global_member_refused asserts the same band positively at
       the door, so the two are one question asked twice rather than two answers that can disagree. */
    if (idl_realm_global_declares(ctx, name)) return JS_DupValue(ctx, global);

    /* §3.7.3's arm. */
    proto = (g_ancestor_proto_of_realm != NULL) ? g_ancestor_proto_of_realm(ctx) : JS_UNDEFINED;
    if (JS_IsObject(proto)) {
#if APICLIENT_DEV
        /* AND THE OBJECT IS THE ONE THIS REALM BUILT FOR THE INTERFACE THE REGISTRATION NAMES, which is the
           half the PLAIN-accessor arm had nobody to ask. idl_check_proto_target makes this check and is
           reached only from idl_install_replaceable_on_at, the form that CARRIES an identifier — so a member
           installed through idl_install_accessor onto a §3.7.3 prototype was asserted by nothing at all:
           §3.7.6's `target` is "the definition whose members are being defined on this object", and with no
           identifier at the call there was no second side for the object to be asked against. Here there is
           one, because the registration states both, and core/realm.h's census answers by identifier.
           THE POPULATION IT COVERS IS THE ONE THAT REACHES THIS ARM AT ALL, which is every member a component
           places through this resolver — so the two arms of §3.7.3's conditional are now each two-sided: the
           [Global] one at idl_global_member_refused's positive band assert, this one here. */
        DCHECKF(realm_is_interface_prototype_object(ctx, g_ancestor_iface, proto),
                "%s:%d asked Web IDL §3.7.3 which object `%s` goes on, and the function registered for `%s` "
                "answered an object this realm did not build as that interface's §3.7.3 Interface prototype "
                "object — core/realm.h's census records every one a realm builds BY IDENTIFIER, so the "
                "identifier the registration states and the object its function returns are one fact asked "
                "two ways. Either the registered function reads the wrong slot, or the component that builds "
                "`%s`'s prototype has not run in this realm yet, which is core/platform.c's DECLARATION order "
                "and is what core/workers/worker_global_scope.c's banner over `g_dwgs_class` calls (a): the "
                "registering row must stand AHEAD of every row that owns one of this interface's members",
                at_file, at_line, name, g_ancestor_iface, g_ancestor_iface);
#endif
        return proto;
    }
    JS_FreeValue(ctx, proto);

    /* THE RELEASE ARM RETURNS THE GLOBAL, which is byte-identical to what every caller did before this
       function existed — so a release build's program is unchanged for exactly the population this abort
       names, and §THE-ARM-BENEATH-A-DFAIL's question (what state does this leave a sibling component in) has
       the answer `the one it already had`. */
    DFAILF("%s:%d asks Web IDL §3.7.3 which object `%s` goes on in a realm whose §3.3.8 [Global] interface is "
           "`%s`, and the answer is neither of the two this engine can name. `%s` is exposed in this realm — "
           "§3.3.7 [Exposed] step 1 answered true above — and browser/idl_exposure.h's IDL_GLOBALS band for "
           "`%s` does NOT declare it, so §3.8's \"Define the regular operations of interface on instance\" "
           "arm cannot place it and §3.7.3's \"If interface is not declared with the [Global] extended "
           "attribute\" arm must: it belongs on the interface prototype object of a NON-[Global] ANCESTOR, "
           "and this agent has %s. REGISTER ONE. The owning component calls idl_set_global_ancestor_terms "
           "with a realm-aware function returning that object, the way core/workers/worker_global_scope.c "
           "does for `WorkerGlobalScope` — and if the ancestor this member needs is a SECOND one, that "
           "registration aborts instead, which is the per-ancestor band named in the residual over this "
           "function. THE SHAPE THAT PRODUCES THIS IS A REALM KIND THIS ENGINE HAS AN IDL_GLOBALS ROW FOR AND "
           "NO COMPONENT BUILDING ITS ANCESTOR'S PROTOTYPE — ServiceWorkerGlobalScope, SharedWorkerGlobalScope "
           "and the four WorkletGlobalScope rows are all in that state, and every one of them inherits a "
           "non-[Global] ancestor whose members this band correctly refuses",
           at_file, at_line, name, idl_realm_global_interface(ctx), name, idl_realm_global_interface(ctx),
           (g_ancestor_proto_of_realm == NULL)
               ? "registered none at all"
               : "registered one whose function answered no object in this realm");
    return JS_DupValue(ctx, global);
}

/* WEB IDL §3.7.6 Attributes' "If attr is not exposed in realm, then continue." AND §3.7.7 Operations' "If op
   is not exposed in realm, then continue.", as the one question every member-placing entry in this file asks
   before it builds anything.
   IT IS ASKED ONLY OF A MEMBER ON THE REALM'S GLOBAL, and that is a limit of the TABLE and not a reading of
   the spec. §3.7.6 asks its step of every attribute, prototype members included; IDL_MEMBER_EXPOSURE holds
   only the members of [Global] interfaces and their ancestors, so a prototype member's name looked up there
   would be answered out of an unrelated construct's exposure set — `width` is a Screen member and `name` is a
   Window one, and a table that cannot tell those apart must not be asked about the first. The target test is
   what keeps the question inside the population the table is drawn from.
   IT RUNS IN RELEASE, because §3.7.6's continue-step is the standard's own behaviour and not a check: a
   member removed here is a member a page's feature detection must not find, in every build. */
static bool idl_global_member_refused(JSContext *ctx, JSValueConst target, const char *name,
                                      const char *at_file, int at_line)
{
    /* THE TARGET TEST IS A STATEMENT AND NOT A SHORT-CIRCUIT NOW. It used to be the left half of an `&&`, and
       everything below depended on that operand order without being able to say so; written out, the
       precondition every line after it needs — this install's target IS the realm's global object — is a fact
       the function has established rather than one it inherited. */
    if (!idl_target_is_realm_global(ctx, target)) return false;

    /* THE SITE, WHICH IS THE ONLY THING THIS FUNCTION CANNOT DERIVE. A DCHECK stamps the file and line it is
       WRITTEN at, and ~990 installs reach this one line — so the address travels with the operation, captured
       at the caller by idl_args.h's IDL_SITE macro. A caller that reaches an `_at` entry without a site does
       not compile; a NULL is the one way a site could still be absent, and it is refused here rather than
       printed as "(null)". */
    DCHECK(at_file != NULL,
           "a member install reached Web IDL §3.7.6's continue-step with no install site — every entry in this "
           "file takes the pair, idl_args.h's IDL_SITE macro is what supplies it at the call, and an "
           "idl_args.c-internal path with no caller to name passes IDL_SITE_INTERNAL rather than a null");

    /* WEB IDL §3.3.7 [Exposed] STEP 1 FIRST, AND §3.8's BAND OF WHAT SURVIVES IT — ONE QUESTION PARTITIONED,
       not two asked in a row. The continue-step decides whether this realm places the member AT ALL; the band
       decides WHERE a member it does place goes. Asking the band of a member step 1 has already removed is
       asking which own property a member that is not here would be, and the band answers no for every one of
       them, so the abort landed on exactly the population §3.7.6's continue-step exists for.
       THE ORDER USED TO BE THE OTHER WAY AND THE ARGUMENT IS REWRITTEN RATHER THAN DELETED, because a reader
       re-derives it. It said: this is the ASK and not the OUTCOME, it runs before the exposure arithmetic and
       before any caller's own gate, so a member §3.3.7 step 1 or step 2 correctly refuses never reaches it,
       and a census of what LANDED would fire on every Window-only member in a worker realm. THE CENSUS HALF IS
       RIGHT AND IS WHY THE BAND IS STILL ASKED OF EVERY CALL that reaches this door, in whichever arm the
       partition puts it — a refusal asserts the band must NOT declare the name and a placement asserts it
       must, so no call escapes the question. The rest was wrong about this tree in three ways, each one
       command from being checked. (i) STEP 1's REFUSAL WAS UNREACHABLE IN DEV: a refused member met the band
       assert first, so the arm below it ran only in a release build — two builds running different algorithms
       over one install, which is the divergence no gate here can exercise. (ii) A CALLER'S OWN GATE IS §3.3.7
       STEP 2 AND IT RUNS BEFORE THIS CALL, not after: `git grep -n "idl_exposed(ctx, exposure)" ` lands on
       idl_install_accessor_exposed_at, idl_install_method_exposed_at and the [Replaceable] form, and all three
       return before calling in. (iii) NOTHING IS LOST BY THE MOVE, and the two tables are what make that so:
       a name in a realm's band is a member that realm's own [Global] interface DECLARES, so step 1 cannot
       refuse it — which is asserted in the refuse arm rather than believed.
       WHAT DOES NOT MOVE. A name with no exposure row is EXPOSED, so a misspelt identifier and a member the
       corpus has dropped both still reach the band assert; a wrong TARGET is refused by the statement at the
       head of this function; and the RELEASE program is byte-identical, `if (!e) return true; return false;`
       being the `return !e;` this replaced.
       IT STANDS ONLY ON WHAT THIS CODEBASE COMPUTED: the string one of this engine's own installers passed,
       and the [Global] identifier this realm's host stated. A page's own `globalThis.x = 1` is an ordinary
       [[Set]] that reaches no entry in this file, so nothing a page or a server states can enter either arm.
       WHAT NEITHER ARM CAN SEE: a member-shaped own property placed on the global with a raw JS_SetPropertyStr
       never reaches this call. core/frame/remote_op.c's `__apiclient*` operand bindings and the fixtures' own
       host surfaces are that, deliberately — outside this population rather than exempted from it.
       AND THE STEP-1 HALF IS NOW ASKED OVER THE OUTCOME TOO: core/realm.c's own-property walk over a FINISHED
       global asks idl_member_exposed_in_realm of every name that lands in its no-row branch, which is where
       every §3.7.6 attribute and §3.7.7 operation lands. That is what an outcome census can prove and this
       door cannot — a member that reached a global without calling any entry in this file — and it is the
       reason the raw-JS_SetPropertyStr population named just above is now audited rather than merely named.
       RETIREMENT: this record goes when that walk also asks §3.8's own-property band of a member, which needs an operand
       neither file has today — the chain-wide union of every [Global] interface's members, as the population
       filter that keeps a positive band assert off ECMAScript intrinsics and host surfaces. Until then the
       ORDERING here is still the only thing standing between a refused member and a global, because step 1
       answers TRUE for a member declared by some OTHER [Global] interface and the walk has nothing to catch
       it with; browser/idl_exposure.h's foot names that union and says why it is not emitted yet. */
    if (!idl_member_exposed_in_realm(ctx, name)) {
        /* AND THE TWO GENERATED TABLES AGREE ABOUT THE REFUSAL, which is what makes the silence sound rather
           than merely quiet. It is the shape idl_define_legacy_window_alias already uses for §3.8 step 3.1.4
           one screen down: refuse, and assert that the other table would not have placed it. */
        DCHECKF(!idl_realm_global_declares(ctx, name),
                "Web IDL §3.3.7 [Exposed] step 1 refuses `%s` in a realm whose §3.3.8 [Global] interface is "
                "`%s`, and browser/idl_exposure.h's IDL_GLOBALS band for `%s` DECLARES it — the two generated "
                "tables disagree about one name. A member in a [Global] interface's own band is a member that "
                "interface declares, so its exposure set contains a global name of every realm whose global "
                "object implements it, and step 1 — \"If construct's exposure set is not `*`, and "
                "realm.[[GlobalObject]] does not implement an interface that is in construct's exposure set, "
                "then return false\" — cannot answer false for it. So this member is being dropped from a "
                "realm §3.8 Platform objects implementing interfaces would WRITE it onto, and this line is the "
                "only thing that says so. Either the exposure row is too narrow or the band names a member the "
                "interface does not declare: `node engine/idlgen.mjs --regen`",
                name, idl_realm_global_interface(ctx), idl_realm_global_interface(ctx));
        return true;
    }

    /* WEB IDL §3.7.6 Attributes AND §3.7.7 Operations PUT A [Global] INTERFACE'S MEMBERS HERE — "Regular
       attributes are exposed on the interface prototype object, unless the attribute is unforgeable or if the
       interface was declared with the [Global] extended attribute, in which case they are exposed on every
       object that implements the interface", and the same sentence for operations. So a name standing on this
       object is a member of THIS REALM'S [Global] interface or it is a property no browser has anywhere.
       THE POSITIVE ASSERTION IS ENTITLED TO ITS OPERAND HERE AND WOULD NOT BE OVER A FINISHED GLOBAL, which
       is the distinction a reader meeting this abort reaches for first and gets backwards. The statement at
       the head of this function has already established that the target IS the realm's global, so the
       population is exactly the member names one of this engine's own installers passed — not every own
       property a global happens to carry. Asked over the latter, `idl_realm_global_declares` answers FALSE
       for `Object`, for `Math` and for every host surface, none of which is in any generated band; that is
       why core/realm.c's walk asks §3.3.7 step 1 of a member and does NOT ask this band. The door has a
       filter the walk does not, and the filter is what makes the positive form sound.
       THE REMEDY LIST BELOW WAS EXTENDED RATHER THAN REWRITTEN, because the cause it was missing is the one
       that actually fires: it offered a wrong target, a misspelling and a stale corpus, and a reader with the
       tree in front of them spent the day on the last two.
       AND THE STATED RETIREMENT HAS BEEN REACHED WITHOUT SPENDING THE PARAGRAPH, WHICH IS WORTH RECORDING
       BECAUSE IT IS THE CONDITION THAT WAS WRITTEN WRONG RATHER THAN THE PARAGRAPH. It read: this goes when a
       member whose declaring interface is not this realm's [Global] one CAN BE installed on that interface's
       §3.7.3 prototype from another component, at which point this is a wrong target again and nothing else.
       It can be — idl_install_replaceable_on and idl_install_accessor both place one, and two components do
       — and this is NOT a wrong target again, because the members that have not been moved yet still arrive
       here and the crash is still the only thing that says so. A CAPABILITY EXISTING IS NOT THE SAME EVENT AS
       EVERY CALLER USING IT, and a retirement condition keyed on the first retires a crash the second still
       needs. RETIREMENT: this goes when every member of a non-[Global] ancestor reaches its own interface's
       §3.7.3 prototype, which is core/workers/worker_global_scope.c's residual (7) and is what the crash
       below now names as the work rather than as an unbuilt mechanism. */
    DCHECKF(idl_realm_global_declares(ctx, name),
            "%s:%d installs `%s` as a member on the global object of a realm whose Web IDL §3.3.8 [Global] "
            "interface is `%s`, and `%s` is not a member `%s` DECLARES. §3.8 Platform objects implementing "
            "interfaces takes ONE arm for a global — \"If interface is declared with the [Global] extended "
            "attribute, then: Define the regular operations of interface on instance, given realm\" — and "
            "§3.7.7 Operations spells what that iterates: \"let operations be the list of regular operations "
            "that are members of definition\". MEMBERS OF DEFINITION, `definition` being this global's own "
            "[[PrimaryInterface]] and not its chain; the inherited interfaces enter that algorithm only in the "
            "loop above the arm, which copies [LegacyUnforgeable] members and nothing else. So an INHERITED "
            "member cannot reach a global by this route at all: §3.7.3 Interface prototype object puts it on "
            "its own interface's prototype (\"If interface is not declared with the [Global] extended "
            "attribute, then: Define the regular attributes of interface on interfaceProtoObj, given realm\") "
            "and the global reaches it UP THE PROTOTYPE CHAIN, where a page observes the difference as "
            "`globalThis.hasOwnProperty(\"%s\")`. browser/idl_exposure.h's IDL_GLOBALS row for `%s` carries "
            "that band, which is what §3.8 WRITES rather than what a global can REACH. "
            "THE COMMONEST SHAPE IS AN INHERITED MEMBER WITH SOMEWHERE ELSE TO GO, AND THE MECHANISM FOR IT "
            "EXISTS: `%s` may be declared by a NON-[Global] ANCESTOR of `%s`, whose §3.7.3 Interface "
            "prototype object is a DIFFERENT object — and §3.7.3's own arm, \"If interface is not declared "
            "with the [Global] extended attribute, then: Define the regular attributes of interface on "
            "interfaceProtoObj, given realm\", is what places it there. DO NOT ASK WHICH REALM THIS IS. Ask "
            "§3.7.3's conditional, which is idl_global_member_target above: it reads browser/idl_exposure.h's "
            "generated band and answers with the object, so install onto whatever it returns — a plain "
            "readonly attribute through idl_install_accessor, a [Replaceable] one through "
            "idl_install_replaceable_member, which resolves the object AND §3.7.6's `target` together "
            "because on this arm the brand belongs to the DECLARING interface rather than to the install. "
            "THE REMEDY HERE USED TO READ `ask the component that BUILDS that prototype for the object` AND "
            "IS REWRITTEN RATHER THAN DELETED, because a reader who re-derives it from the two arms will "
            "write it again: asking a named component for a prototype and branching on whether one came back "
            "is a hand-picked list of the realm kinds this engine happens to build, and it installs onto the "
            "GLOBAL in the ServiceWorker, SharedWorker and four Worklet realms that already have IDL_GLOBALS "
            "rows. What is still owed is per MEMBER and not per mechanism — core/workers/"
            "worker_global_scope.c's residual (7) is the list. "
            "AND A FIFTH CAUSE READS AS THAT FOURTH ONE AND IS NOT IT: THE "
            "NAME IS AN ANCESTOR'S, AND IS ALSO A DIFFERENT MEMBER OF A DIFFERENT TYPE THAT THIS COMPONENT "
            "DOES NOT HOLD. HTML §10.2.1.1 \"The WorkerGlobalScope common interface\" gives WorkerGlobalScope "
            "its own `readonly attribute WorkerNavigator navigator` and `readonly attribute WorkerLocation "
            "location`, while core/frame/navigator.c and core/frame/location.c hold a Navigator and a "
            "Location — each `[Exposed=Window]` — so placing THIS component's value on the ancestor's "
            "§3.7.3 prototype would put an interface this realm does not expose into it. The fourth cause is "
            "then right about the PLACEMENT and wrong about the VALUE, and the discriminator is not this "
            "member at all: ask whether the INTERFACE the installing component builds is exposed in this "
            "realm. Where it is not, that component already ran past Web IDL §3.8 \"Platform objects "
            "implementing interfaces\", whose internally create a new object implementing the interface step "
            "1 reads \"Assert: interface is exposed in realm\", and the diff is that component's own "
            "refusal at its head as core/workers/worker_global_scope.c makes it — after which the member is "
            "honestly ABSENT until the worker-side interface exists. RETIREMENT: this clause goes when a "
            "component cannot build a §3.7.3 interface prototype object for an interface this realm does "
            "not expose. "
            "TWO READINGS THIS CRASH DOES NOT HAVE, each refuted by "
            "measurement rather than by reasoning: the generated band is NOT dropping mixin members (a "
            "member of a plain `interface mixin` and one of a `partial interface mixin` sit in it "
            "identically, and a member declared through no mixin at all is excluded identically — the "
            "discriminator is INHERITANCE, not mixin flattening), and the band is NOT empty for this "
            "interface (the members it declares ITSELF are in it). Only once those are excluded: the "
            "identifier is misspelt, or the corpus has moved and the table is stale "
            "(`node engine/idlgen.mjs --regen`)",
            at_file, at_line, name, idl_realm_global_interface(ctx), name,
            idl_realm_global_interface(ctx), name, idl_realm_global_interface(ctx),
            name, idl_realm_global_interface(ctx));
    /* AND §3.7.6's CONTINUE-STEP DOES NOT FIRE: the member is exposed in this realm and this realm's own
       [Global] interface declares it, so §3.8 writes it onto the global and the caller builds it. */
    return false;
}

bool idl_exposed(JSContext *ctx, IdlExposure exposure)
{
    switch (exposure) {
    case IDL_EXPOSED:        return true;
    case IDL_SECURE_CONTEXT: return secure_context_is(ctx);   /* §3.3.7 [Exposed] step 2 */
    }
    DFAIL("a member was installed with an exposure condition Web IDL §3.3.7 [Exposed] has no step for — every "
          "value of IdlExposure is one of that algorithm's numbered conditions, so a new one is a new step to "
          "write here");
    return true;
}

void idl_install_accessor_exposed_at(JSContext *ctx, JSValueConst target, const char *name,
                                     IdlGetter getter, int getter_magic, int setter_stepid,
                                     IdlExposure exposure, const char *at_file, int at_line)
{
    /* §3.3.13: the member is simply NOT THERE. Nothing is minted, nothing is defined, and `name in target` is
       false — which is what a page's feature detection reads and what makes the non-secure arm of that branch
       a different program rather than the same one with a different value in it. */
    if (!idl_exposed(ctx, exposure)) return;
    /* THE CALLER'S PAIR AND NOT THIS LINE'S — `idl_install_accessor` here would expand IDL_SITE and stamp
       idl_args.c for every [Exposed] accessor in the engine, which is the shared-helper address this whole
       mechanism exists to remove, one hop further in. */
    idl_install_accessor_at(ctx, target, name, getter, getter_magic, setter_stepid, at_file, at_line);
}

/* §3.7.6's "define the attributes" step 1.5, which is the WHOLE of what an ordinary attribute and an
   unforgeable one differ by: "Let configurable be false if attr is unforgeable and true otherwise." The
   descriptor is otherwise identical — the same getter, the same setter, [[Enumerable]] true — so this is one
   define with one flag decided by the member's IDL, not two installs. */
static void idl_define_accessor(JSContext *ctx, JSValueConst target, const char *name,
                                IdlGetter getter, int getter_magic, int setter_stepid, int flags,
                                bool no_user_code, const char *at_file, int at_line)
{
    DCHECK(setter_stepid < 0 || idl_declared_before_seal(setter_stepid), name);
    JSAtom a;
    JSValue g = JS_UNDEFINED, st = JS_UNDEFINED;

    /* §3.7.6's CONTINUE-STEP — see idl_global_member_refused. This is the entry the plain, [SecureContext],
       no-user-code and [LegacyUnforgeable] attribute forms all reach, so the four ask it once between them. */
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) return;
    IDL_NOTE_MEMBER(ctx, target, name);
    a = JS_NewAtom(ctx, name);

    DCHECK(a != JS_ATOM_NULL, "an IDL accessor name could not be interned");
    DCHECK(getter != NULL || !no_user_code,
           "a no-user-code declaration was made for an attribute that has no getter — the claim is about what a "
           "GETTER'S BODY reaches, and a write-only member has no body to make it about");
    if (getter) {
        g = idl_mint_plain_getter(ctx, target, name, getter, getter_magic);
        /* THE DECLARATION RIDES THE MINTED OBJECT, which is what makes it PER MEMBER. A shared C body reached
           through several magics (js_rule_get is one) is several function objects, so one arm of it saying this
           says nothing about the others — the granularity a per-function-pointer exemption would not have. */
        if (no_user_code) {
            /* AND A GLOBAL ATTRIBUTE'S GETTER IS NOT THAT OBJECT ANY MORE. On the realm's global the mint
               above returns §3.7.6's opening steps wrapped around the member's body, so the claim would be
               about window_proxy_security_check and window_proxy_this_object as well — which nothing has
               established. No member combines the two today; the day one does, establish it for those two
               halves and declare it on the wrapper, rather than on a body the read no longer reaches first. */
            DCHECK(!idl_target_is_realm_global(ctx, target),
                   "a no-user-code declaration was made for an attribute installed on the realm's GLOBAL — its "
                   "read now runs Web IDL §3.7.6's opening steps first, so the claim is about those and not "
                   "only about the member's body");
            JS_DeclareCFunctionNoUserCode(g);
        }
    }
    /* The GETTER here is a plain C function with no pool entry (this is the form for an attribute whose read
       runs none of the page's code), but the SETTER is a step member exactly like any other, so it is minted
       the same way and named the same way. It was the fourth hand-written mint. */
    if (setter_stepid >= 0) {
        IDL_RECEIVER_IS_TARGET(ctx, target, name, setter_stepid, at_file, at_line);
        st = idl_mint_accessor(ctx, name, setter_stepid, 1);
    }
    JS_DefinePropertyGetSet(ctx, (JSValue)target, a, g, st, flags);
    JS_FreeAtom(ctx, a);
}

void idl_install_accessor_at(JSContext *ctx, JSValueConst target, const char *name,
                             IdlGetter getter, int getter_magic, int setter_stepid,
                             const char *at_file, int at_line)
{
    idl_define_accessor(ctx, target, name, getter, getter_magic, setter_stepid,
                        JS_PROP_CONFIGURABLE | JS_PROP_ENUMERABLE, /*no_user_code*/false, at_file, at_line);
}

/* THE SAME INSTALL, WITH THE MEMBER STATING THE INTERFACE ITS RECEIVER MUST IMPLEMENT — see idl_args.h for what
   Web IDL §3.7.6 "Attributes" owes a foreign receiver and why a plain getter had nowhere to be asked it.

   THE MEMBER'S OWN BODY AND MAGIC RIDE THE DECLARATION AND THE WRAPPER TAKES THEIR PLACE, so this arrives at
   idl_define_accessor as an ordinary plain getter and inherits the whole of it: Web IDL §3.3.7 "[Exposed]"'s
   continue-step, the ONE mint (and with it the [Global] arm's own opening steps, which then hand this test the
   RESOLVED idlObject — the order §3.7.6 states), the setter's pool entry and §3.7.6's descriptor. Nothing about
   where an attribute is placed differs because it stated its interface. */
void idl_install_accessor_this_at(JSContext *ctx, JSValueConst target, const char *name,
                                  IdlGetter getter, int getter_magic, int setter_stepid,
                                  IdlThisIs this_is, const char *iface,
                                  const char *at_file, int at_line)
{
    idl_define_accessor(ctx, target, name, idl_this_attribute_get,
                        idl_this_getter_declare(getter, getter_magic, this_is, iface, name),
                        setter_stepid, JS_PROP_CONFIGURABLE | JS_PROP_ENUMERABLE,
                        /*no_user_code*/false, at_file, at_line);
}

/* THE SAME INSTALL, WITH THE GETTER'S BODY DECLARING WHAT IT REACHES — see idl_args.h for what the claim buys
   and what it costs. It is a separate entry point rather than a parameter on the one above for a reason that is
   not convenience: a parameter would have to be answered at every one of the hundreds of existing installs, and
   the answer that gets typed under those conditions is the one that makes the build go quiet. A member that
   says nothing is undeclared, which is the safe reading and the crashing one. */
void idl_install_accessor_no_user_code_at(JSContext *ctx, JSValueConst target, const char *name,
                                          IdlGetter getter, int getter_magic, int setter_stepid,
                                          const char *at_file, int at_line)
{
    idl_define_accessor(ctx, target, name, getter, getter_magic, setter_stepid,
                        JS_PROP_CONFIGURABLE | JS_PROP_ENUMERABLE, /*no_user_code*/true, at_file, at_line);
}

/* §3.4.10's [LegacyUnforgeable] — see idl_args.h. The property is defined at the SAME moment and with the same
   getter as any other attribute; what differs is the two things §3.7.6 and §3.4.10 state, and both are here:
   it is defined on the object the caller passes (its INSTANCE, not its prototype) and it is NOT configurable. */
/* WEB IDL §3.4.2 [LegacyLenientSetter] — see idl_args.h for the extended attribute and the observable, and the
   block above idl_lenient_set for why the no-op is the standard's own arm rather than a stub.
   IT DEFINES THE PAIR ITSELF RATHER THAN GOING THROUGH idl_define_accessor, because that entry's setter is a
   STEP member (§3.7.6's ordinary setter, with a pool entry, a derived length and a declared receiver) and this
   one is §3.4.2's arm, which has no steps, no argument to convert and no pool entry to derive anything from.
   Routing it through a `setter_stepid` would have meant minting a step whose body is `return undefined` and
   declaring an argument the section states is never read — a member in the pool that no IDL declares. */
void idl_install_accessor_lenient_setter_at(JSContext *ctx, JSValueConst target, const char *name,
                                            IdlGetter getter, int getter_magic,
                                            IdlThisIs this_is, const char *iface,
                                            const char *at_file, int at_line)
{
    char nb[IDL_ACCESSOR_NAME_MAX];
    JSAtom a;
    JSValue g, st;

    /* §3.7.6's CONTINUE-STEP, asked here for the reason every other member-placing entry asks it: this form
       places a member exactly as they do, and a form that skipped the question would be a door §3.3.7 step 1
       cannot see. */
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) return;
    IDL_NOTE_MEMBER(ctx, target, name);
    g = idl_mint_plain_getter(ctx, target, name, getter, getter_magic);
    st = JS_NewCFunction2(ctx, (JSCFunction *)idl_lenient_set,
                          idl_accessor_name(nb, sizeof nb, name, IDL_ACCESSOR_SET), 1,
                          JS_CFUNC_setter_magic, idl_lenient_setter_declare(this_is, iface, name));
    CHECK(!JS_IsException(st), "a Web IDL §3.4.2 [LegacyLenientSetter] setter could not be allocated");
    a = JS_NewAtom(ctx, name);
    DCHECK(a != JS_ATOM_NULL, "an IDL accessor name could not be interned");
    /* §3.7.6's descriptor, unchanged by §3.4.2: an accessor, enumerable, configurable. What §3.4.2 changes is
       that the setter FIELD is a function rather than undefined, which is the whole of the difference a page
       can see and is exactly what WPT's idlharness.js asserts (`typeof desc.set === "function"`). */
    JS_DefinePropertyGetSet(ctx, (JSValue)target, a, g, st, JS_PROP_CONFIGURABLE | JS_PROP_ENUMERABLE);
    JS_FreeAtom(ctx, a);
}

void idl_install_accessor_unforgeable_at(JSContext *ctx, JSValueConst target, const char *name,
                                         IdlGetter getter, int getter_magic, int setter_stepid,
                                         const char *at_file, int at_line)
{
    DCHECK(getter != NULL,
           "an unforgeable attribute was installed with no getter — [LegacyUnforgeable] exists so that a read "
           "of this member cannot be redirected, and a member with nothing to read is not that member");
    idl_define_accessor(ctx, target, name, getter, getter_magic, setter_stepid, JS_PROP_ENUMERABLE,
                        /*no_user_code*/false, at_file, at_line);
}

/* §3.7.6's [Replaceable] SETTER, and its one implementation. The spec's steps are "Perform
   ? CreateDataPropertyOrThrow(esValue, id, V)" — a DEFINE on the RECEIVER, not a store into whatever the getter
   reads, so the accessor is gone from that object afterwards and every other realm's is untouched. THROWING is
   part of it: a page that has already made the property non-configurable gets a TypeError from the define
   rather than a silent no-op, which window-opener-unconfigurable.window.js reads as its last assertion.
   The NAME rides on the function as its data. A magic index into a table would have been a second list to keep
   in step with the first; the name is the only thing this needs and it is already a string at the call site. */
int idl_replace_with_value(JSContext *ctx, JSValueConst obj, const char *name, JSValueConst v)
{
    JSAtom a = JS_NewAtom(ctx, name);
    int r;

    DCHECK(a != JS_ATOM_NULL, "a replaceable attribute's own name would not intern");
    r = JS_DefinePropertyValue(ctx, (JSValue)obj, a, JS_DupValue(ctx, v), JS_PROP_C_W_E | JS_PROP_THROW);
    JS_FreeAtom(ctx, a);
    return r;
}

/* WEB IDL §3.7.6 Attributes' `jsValue`, FOR EVERY ACCESSOR THIS FILE INSTALLS ON A [Global] OBJECT — resolved,
 * security-checked and brand-checked, in the standard's own order.
 *
 * §3.7.6 gives create an attribute getter and create an attribute setter the SAME three opening steps ahead of
 * the member's own getter/setter steps. Getter, step 1's try-list (step 1 holds TWO lists — the try-list and
 * the "if an exception E was thrown" list — so the list is named rather than left to a bare sub-number):
 *   1.1.2.1 "Let jsValue be the this value, if it is not null or undefined, or realm's global object
 *            otherwise."
 *   1.1.2.2 "If jsValue is a platform object, then perform a security check, passing jsValue, attribute's
 *            identifier, and \"getter\"."
 *   1.1.2.3 "If jsValue does not implement target, then:" … 1.1.2.3.2 "Otherwise, throw a TypeError."
 * The setter's are 4.5.1, 4.5.2 (with "setter") and 4.5.3/4.5.4 ("Let validThis be true if jsValue implements
 * target, or false otherwise" / "If validThis is false and attribute was not specified with the
 * [LegacyLenientThis] extended attribute, then throw a TypeError"). §3.5's third input is the ONE thing that
 * differs between the two, so it is what the caller states — the same fact the pool states at a step member's
 * mint as `sec_kind`, asked here at the one call because a plain-C accessor has no pool entry to carry it.
 *
 * THEY ARE THE ACCESSOR MACHINERY'S WORK, NOT THE MEMBER'S — which is why they belong here, and why every
 * member minted here had them missing TOGETHER: the [Replaceable] setter handed its raw `this` straight to the
 * define, and the held-value getter opened with `(void)this_val`. A MISSING receiver and a FOREIGN one reached
 * the same answer, which is the two facts a default confuses, written out in the loudest possible form.
 * The setter's own §7.2.2.4 spelling of this — `opener`'s, in window.c — already resolved its receiver by
 * hand through these same two window_proxy.c halves; the shared mechanism underneath it did not.
 *
 * AND 1.1.2.2 IS NOT A REFINEMENT OF 1.1.2.3 — IT IS THE STEP THAT RUNS FIRST AND REFUSES A DIFFERENT SET.
 * A cross-origin WindowProxy IMPLEMENTS Window, so the brand alone lets every one of this engine's global
 * attributes answer a foreign document's read: `Object.getOwnPropertyDescriptor(window, "crypto").get
 * .call(otherWindow)` reached the reading realm's Crypto with nothing between. §7.2.1.3.1 CrossOriginProperties
 * is what says `crypto` is not on that list at all, and window_proxy_security_check is where the list
 * lives. A page tells the two refusals apart by name — "SecurityError" against TypeError — which is exactly
 * what cross-origin-objects.html asserts.
 *
 * EXACTLY ONE OF THE THREE LINES BELOW IS Window'S, AND THIS PARAGRAPH USED TO SAY ALL THREE WERE — that
 * 1.1.2.1's resolution unwraps a WindowProxy, that 1.1.2.2's check is §7.2.1's Window/Location list, and
 * that 1.1.2.3's `target` is Window. It is REWRITTEN rather than deleted because a reader who re-derives it
 * FROM THE FILENAMES will re-introduce it: all three entries live in core/frame/window_proxy.c, and that is
 * a fact about where they were WRITTEN and not about what they DO. Each body is one `sed` away, and two of
 * the three refute it.
 *   1.1.2.1 window_proxy_this_object is `if (wp_this_absent(this_val)) return JS_GetGlobalObject(ctx);` and
 *           then `return JS_DupValue(ctx, this_val);` — the step's own sentence and nothing else. It unwraps
 *           NO WindowProxy: 1.1.2.3's brand ACCEPTS one (window_proxy_is), so nothing here ever had to.
 *           core/workers/worker_global_scope.c's js_wgs_self writes those same two lines by hand for a
 *           WorkerGlobalScope receiver — ONE algorithm spelled twice, rather than two algorithms.
 *   1.1.2.2 window_proxy_security_check's own step 1 returns for a receiver that is neither a Window nor a
 *           Location — the sentence is quoted four lines below the DCHECKF, and the body falls through to
 *           `return 0` for every other receiver — so it is ALREADY right for any interface. That comment
 *           and this paragraph stood four lines apart, disagreeing, and the comment was the correct one.
 *   1.1.2.3 window_proxy_implements_window is `window_is(v) || window_proxy_is(v)`. THIS one is Window's,
 *           and it is the whole of what another [Global] interface's realm cannot use.
 * THE COST WAS A REPAIR PRICED AT THREE MECHANISMS RATHER THAN ONE, and the over-claim had already been
 * inherited twice: the crash below told its reader that `the receiver resolution and the brand` must BOTH
 * come from the interface, and core/workers/worker_global_scope.c's (5)(a) residual carries the same pair.
 * What a realm must state is ONE predicate, so the hand-off that keeps this out of one diff with that file
 * is one datum and not three — which is the only thing about the SIZE of that work this correction moves.
 * WHY IT IS ASKED AT ALL IS UNCHANGED: `DedicatedWorkerGlobalScope` is `[Global=(Worker,DedicatedWorker)]`,
 * core/realm.c builds a realm on it, and Web IDL §3.3.7 [Exposed] step 1 then exposes into that realm every
 * construct whose exposure set meets its §3.3.8 [Global] names.
 * RETIREMENT: this record goes when 1.1.2.3's brand is a datum the realm states and no line in this
 * function names window_proxy_implements_window, because the enumeration it corrects is then unwritable.
 * SO THE FACT THAT MAKES THE BRAND RIGHT IS ASSERTED AT THE HEAD, AGAINST THE REALM THAT IS ASKING. It is not
 * asserted at the install: IDL_CHECK_GLOBAL_TARGET below answers whether `target` is the realm's global, which
 * was the whole question while there was one kind of global and is half of it now — a worker realm's global
 * PASSES that check and is not a Window, so the install-side guard cannot carry this and the read must.
 * THIS IS REACHABLE AND IT IS NOT HYPOTHETICAL: core/timing/performance.c installs `performance` on the
 * realm's global with no §3.3.7 gate, and HR-TIME exposes `Performance` to `Worker`, so a worker realm's
 * global already carries a `performance` accessor whose read arrives here.
 * IN RELEASE THE DFAIL IS COMPILED OUT AND THE TypeError BELOW IS WHAT A NON-Window REALM GETS — a DEFINED
 * wrong answer naming the wrong interface, which is the state this crash exists to stop a reader diagnosing
 * from. It is a crash and not a named residual because the code is WRONG here rather than narrower: a browser
 * answers `self.performance` inside a worker.
 *
 * AND §3.7.6's `target` IS AN ARGUMENT, WHICH IS WHAT SPLITS THE TWO ARMS THE PARAGRAPHS ABOVE ALREADY
 * DISTINGUISH. §3.7.6 creates a getter "given an attribute attribute, a namespace or interface target, and a
 * realm realm", and which definition that is depends on WHICH ARM PLACED THE MEMBER. §3.8 "Platform objects
 * implementing interfaces"' [Global] arm defines a member on the instance, and there `target` is that
 * instance's own [[PrimaryInterface]] — the REALM's to state, which no install holds, so this file asks the
 * realm and the DCHECKF below is that question. §3.7.3 "Interface prototype object"'s not-[Global] arm defines
 * it on the interface prototype object of the interface that DECLARES it, and there `target` is the INSTALL's
 * to state, because one realm holds several such prototypes and the object being installed onto is the only
 * thing that says which. `is` NULL is the first arm and the whole of what this function used to be.
 * IT IS ONE SPELLING OF THE THREE OPENING STEPS AND NOT TWO, which is why the arms are a parameter rather than
 * a sibling entry: the steps are identical and only 1.1.2.3's operand differs, which the enumeration above
 * establishes by reading the other two bodies.
 *
 * Returns the resolved jsValue OWNED, or JS_EXCEPTION with §3.7.6's TypeError or §3.5's SecurityError pending. */
static JSValue idl_attribute_this(JSContext *ctx, JSValueConst this_val, const char *name,
                                  WindowProxySecurityType type, IdlThisIs is, const char *iface)
{
    JSValue js;

    /* §3.7.3's ARM STATES ITS OWN `target` AND IS NOT ASKING THE REALM ANYTHING, so the question below is
       neither asked nor owed for it: a member on WorkerGlobalScope.prototype is a WorkerGlobalScope member in
       every realm that has one, which is exactly what makes it the install's fact. */
    if (is != NULL) {
        DCHECK(iface != NULL && *iface,
               "Web IDL §3.7.6 \"Attributes\" was given a receiver predicate and no interface identifier to "
               "name in its TypeError — §3.7.6's throw names `target`, and a brand with nothing to be called is "
               "a refusal a page cannot read");
        js = window_proxy_this_object(ctx, this_val);   /* 1.1.2.1 / 4.5.1, written once */
        if (window_proxy_security_check(ctx, js, name, type) < 0) {   /* 1.1.2.2 / 4.5.2 */
            JS_FreeValue(ctx, js);
            return JS_EXCEPTION;
        }
        if (is(js)) return js;                          /* 1.1.2.3 / 4.5.3 */
        JS_FreeValue(ctx, js);
        return JS_ThrowTypeError(ctx, "'%s' called on an object that does not implement interface %s",
                                 name, iface);
    }
    DCHECKF(idl_global_names_are_window(realm_global_names(ctx)),
            "Web IDL §3.7.6 \"Attributes\" was asked for its opening steps for `%s` in a realm "
            "whose §3.3.8 [Global] interface is `%s` — and of the three steps below EXACTLY ONE is "
            "Window's. 1.1.2.1 and 1.1.2.2 are already right for ANY interface: the enumeration above this "
            "function reads their bodies and says why. 1.1.2.3's brand, window_proxy_implements_window, is "
            "not, so this realm's own global object fails a brand it was never meant to be asked. SO BUILD "
            "ONE DATUM AND NOT THREE: §3.7.6 step 1.1.2.3's `target`, as the receiver predicate THIS "
            "realm's [Global] interface states. AND `target` IS A PER-REALM FACT HERE RATHER THAN A "
            "PER-INSTALL ONE, which is the half a reader gets backwards. §3.7.6 creates a getter "
            "\"given an attribute attribute, a namespace or interface target, and a realm realm\", and its "
            "caller hands it `definition`: "
            "\"Let getter be the result of creating an attribute getter given attr, definition, and realm\". "
            "For a member on a GLOBAL that `definition` is the `interface` of §3.8 \"Platform objects "
            "implementing interfaces\"' [Global] arm, "
            "\"Define the regular attributes of interface on instance, given realm\" — this global's own "
            "[[PrimaryInterface]], which the realm states and no install does. So the predicate is "
            "registered where the realm's global class is given, the way core/events/event_target.h's "
            "event_target_set_click_terms hands a component's predicate to a layer that must not name it — "
            "core/idl_args.c may not include core/workers/. THE PER-INSTALL READING IS "
            "idl_check_global_target's, one screen down, and it is right about ITS OWN arm: "
            "§3.7.3 \"Interface prototype object\", where the declaring interface is the INSTALL's to "
            "state",
            name, idl_realm_global_interface(ctx));
    js = window_proxy_this_object(ctx, this_val);   /* 1.1.2.1 / 4.5.1, written once */

    /* 1.1.2.2 / 4.5.2. window_proxy_security_check's own step 1 is "If platformObject is not a Window or
       Location object, then return", so handing it a plain object is the standard's own no-op and not a
       widening of what gets checked. */
    if (window_proxy_security_check(ctx, js, name, type) < 0) {
        JS_FreeValue(ctx, js);
        return JS_EXCEPTION;
    }
    if (window_proxy_implements_window(js)) return js;   /* 1.1.2.3 / 4.5.3 */
    JS_FreeValue(ctx, js);
    return JS_ThrowTypeError(ctx, "'%s' called on an object that does not implement interface Window", name);
}

/* ---- WEB IDL §3.7.6's OPENING STEPS FOR A PLAIN-C ATTRIBUTE GETTER ---------------------------------------
 *
 * A plain-C getter is an `IdlGetter` — a raw JS_CFUNC_getter_magic with no pool entry — so it reaches neither
 * js_idl_args_step's implementation-check nor idl_attribute_this above, and NEITHER of §3.7.6's opening steps
 * was performed for any of them. On a PROTOTYPE that is the residual js_idl_args_step names by shape; on the
 * [Global] object the PLACEMENT is decidable HERE, because the target settles that an own property of the
 * realm's global is a member of that realm's [Global] interface — so the routing below is made at the install.
 * WHICH INTERFACE IT IS IS NOT DECIDABLE HERE, AND THIS SENTENCE USED TO SAY IT WAS. It read `Window is the
 * only [Global] interface this engine has … so an accessor installed as an own property of the realm's global
 * is a Window attribute and target is Window`, and that argument is retired: `DedicatedWorkerGlobalScope` is
 * `[Global=(Worker,DedicatedWorker)]` and core/realm.c builds a realm on it. The mint below is one C function
 * shared by every realm, so it cannot carry an answer that differs per realm anyway — §3.7.6 step 1.1.2.3's
 * `target` is a per-REALM fact and is asserted where the realm is in hand, at idl_attribute_this's head.
 *
 * THE MEMBER TRAVELS WITH THE OPERATION. One shared body serves every global attribute, so a DCHECK or a
 * TypeError written in it would name this file and none of the ~20 components that install one — the shape
 * §AN-ASSERT-THAT-NAMES-A-REMEDY is about. The member's own getter, its magic and its IDENTIFIER are captured
 * at the install and reached through the wrapper's magic, so every message below names the member a page
 * actually touched.
 *
 * IT IS A DECLARATION TABLE AND NOT PER-REALM STATE. The three fields are compile-time facts about the member
 * — a C function pointer, its magic, and the identifier its declaration owns — none of which can differ
 * between realms, so there is nothing here for a realm to answer differently. What IS per realm is the
 * FUNCTION OBJECT: idl_mint_plain_getter runs inside each realm's own intrinsic install, so js_call_c_function
 * sets `ctx` to the realm that minted it and §3.7.6's "realm's global object" is that realm's. A module static
 * holding a JSValue would be the defect this table is arranged to avoid.
 *
 * The pointer is NOT stored in a JSCFunctionType and NOT boxed into a JSValue: both are the strict-aliasing
 * shape §C-stack names, which passes at -O0 and segfaults a directory at -O1. It rides an INDEX, the way every
 * other magic in this file does. */
typedef struct {
    IdlGetter   getter;   /* §3.7.6 step 1.1.3's "getter steps of attribute", run with jsValue as this */
    int         magic;    /* the member's own magic, which the wrapper's has displaced */
    const char *name;     /* the identifier 1.1.2.2 passes to the security check and 1.1.2.3.2's TypeError names */
} IdlGlobalAttr;
static IdlGlobalAttr *g_gattr;
static int            g_gattr_n, g_gattr_cap;

/* THE SAME MEMBER IS INSTALLED ONCE PER REALM, so the entry is found rather than appended after the first —
   which is what keeps the table the size of the platform's global attribute list rather than of the session's
   realm count.
   THE IDENTIFIER IS PART OF THE KEY AND NOT A FIELD CHECKED AGAINST IT, because TWO MEMBERS LEGITIMATELY SHARE
   ONE BODY AND ONE MAGIC. HTML §7.2.2 The Window object's IDL declares `readonly attribute Navigator
   navigator;` and, on the next line, `[Replaceable] readonly attribute Navigator clientInformation; // legacy
   alias of .navigator` — two members answering out of one C body at magic 0, and they differ in their
   extended attribute as well as their name, which is why core/frame/navigator.c installs them through two
   different forms on consecutive lines. Keying on (getter, magic) alone
   would have made them one entry, and then §3.7.6 step 1.1.2.2's security check would be passed the wrong
   identifier and 1.1.2.3.2's TypeError would name the wrong member. They are DISTINCT members of the
   interface, so they are distinct entries. */
static int idl_global_attr_declare(IdlGetter getter, int magic, const char *name)
{
    int i;

    DCHECK(getter != NULL, "a §3.7.6 global attribute was declared with no getter steps to run");
    DCHECK(name != NULL && *name,
           "a §3.7.6 global attribute was declared with no identifier — its step 1.1.2.2 passes the identifier "
           "to §7.2.1.1 Integration with IDL, which matches it against CrossOriginProperties by name, so a "
           "member reaching there unnamed would be refused every cross-origin read the list permits");
    for (i = 0; i < g_gattr_n; i++)
        if (g_gattr[i].getter == getter && g_gattr[i].magic == magic && strcmp(g_gattr[i].name, name) == 0)
            return i;
    if (g_gattr_n == g_gattr_cap) {
        int cap = g_gattr_cap ? g_gattr_cap * 2 : 32;
        IdlGlobalAttr *t = lexbor_realloc(g_gattr, (size_t)cap * sizeof *t);
        CHECK(t != NULL, "idl: OOM recording a §3.7.6 global attribute — a member that cannot be installed is "
                         "an API the page cannot read");
        g_gattr = t;
        g_gattr_cap = cap;
    }
    /* THE MAGIC IS 16 BITS AND THIS INDEX BECOMES ONE. JS_NewCFunction2 stores it in `u.cfunc.magic`, so an
       index past that is a member silently answering as some other member. It is asserted at the DECLARATION,
       where the count is, rather than at the read, where the damage would already be a wrong answer. */
    DCHECKF(g_gattr_n < 32767,
            "the §3.7.6 global attribute table passed what a C function's magic can carry at '%s' — the index "
            "is stored in u.cfunc.magic, which is 16 bits, so the next entry would answer as an earlier member",
            name);
    g_gattr[g_gattr_n] = (IdlGlobalAttr){ getter, magic, name };
    return g_gattr_n++;
}

/* THE WRAPPER — §3.7.6 step 1.1.2's three steps, then step 1.1.3's "running the getter steps of attribute with
   idlObject as this". idlObject is the IDL value 1.1.2.5 sets from jsValue, which for this engine is jsValue
   itself, so the member's body receives the RESOLVED receiver and never the raw one. That is the whole of the
   behaviour change a member sees: a body that used to be handed `undefined` for a bare `window.crypto` read is
   now handed this realm's global, and a body that used to be handed a foreign document's proxy is not reached
   at all.

   NAMED RESIDUAL — A MEMBER WHOSE GETTER STEPS IGNORE idlObject. WHAT IS NOT COVERED: this machine performs
   §3.7.6's opening steps and hands the member the receiver they resolved; what the member's own step 1.1.3
   does with it is the MEMBER'S declaration, and several global attributes answer out of the realm the getter
   was installed in rather than out of idlObject's navigable (the shape is `(void)this_val;` followed by
   `realm_value_get(ctx, slot)`). For every receiver that IS this realm's Window or its WindowProxy those are
   the same answer, which is every read a page makes by writing the member's name; they part company only for a
   receiver applied by hand across navigables, and then the reading realm's object is returned for a question
   about a window that is not it. THIS MACHINE CANNOT SEE THE DIFFERENCE: the members that read the navigable
   (§7.2.2's `closed`, `name`, `opener`, `frameElement`) answer a foreign receiver CORRECTLY and must not be
   refused, so a receiver-is-own-realm test here would abort on the members that already work. WHAT THE NEXT
   DIFF BUILDS: those getter steps read idlObject's navigable — the way §7.2.2.4's `closed` already does
   through window_proxy_this_navigable — so that the answer is a fact about the receiver and the realm the
   accessor was minted in stops being consulted at all; the DCHECK idl_held_value_get carries is the same
   statement for the form whose value is fixed at install time. HOW ITS ABSENCE SHOWS:
   `Object.getOwnPropertyDescriptor(window, "location").get.call(frames[0])` returns THIS document's Location
   where HTML §7.2.1.3.1 CrossOriginProperties lists `location` with [[NeedsGetter]] and a browser returns the
   child's; the same call for "history" and "crypto" returns this realm's object instead of the child's. */
static JSValue idl_global_attribute_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    const IdlGlobalAttr *a;
    JSValue js, r;

    DCHECK(magic >= 0 && magic < g_gattr_n,
           "a §3.7.6 global attribute getter ran at an index this table never made — the index rides the "
           "function object's magic and is written only by idl_global_attr_declare");
    a = &g_gattr[magic];
    js = idl_attribute_this(ctx, this_val, a->name, WP_SEC_GETTER, NULL, NULL);
    if (JS_IsException(js)) return JS_EXCEPTION;
    r = a->getter(ctx, js, a->magic);   /* step 1.1.3, with idlObject as this */
    JS_FreeValue(ctx, js);
    return r;
}

/* THE ONE PLACE A PLAIN-C ATTRIBUTE GETTER IS MINTED. It was two — idl_define_accessor and
   idl_install_replaceable each built their own JS_NewCFunction2 — and a residual in js_idl_args_step named the
   first of them as "the one place every plain getter is created", which was true of one of the two mints and
   therefore false of this tree: [Replaceable]'s readonly form (`parent`, `length`, `navigation`,
   `visualViewport`, `clientInformation`, and CSSOM VIEW §4's thirteen Window members) is a plain getter on the
   global that the other mint would have left unrouted. One mint is what makes the routing below unforgettable
   rather than remembered twice.
   §3.7.6's composed name and its length of 0 are the SECTION's constants and are unchanged here. */
static JSValue idl_mint_plain_getter(JSContext *ctx, JSValueConst target, const char *name,
                                     IdlGetter getter, int getter_magic)
{
    char nb[IDL_ACCESSOR_NAME_MAX];
    bool on_global = idl_target_is_realm_global(ctx, target);
    JSValue f;

    DCHECK(getter != NULL, "a plain-C attribute getter was minted with no getter steps");
    /* §3.7.6's create an attribute getter: the property is keyed by the identifier and the FUNCTION carries
       the composed name. The two differ, and only this mint knows it. */
    if (on_global)
        f = JS_NewCFunction2(ctx, (JSCFunction *)idl_global_attribute_get,
                             idl_accessor_name(nb, sizeof nb, name, IDL_ACCESSOR_GET), 0,
                             JS_CFUNC_getter_magic, idl_global_attr_declare(getter, getter_magic, name));
    else
        f = JS_NewCFunction2(ctx, (JSCFunction *)getter,
                             idl_accessor_name(nb, sizeof nb, name, IDL_ACCESSOR_GET), 0,
                             JS_CFUNC_getter_magic, getter_magic);
    CHECK(!JS_IsException(f), "an IDL attribute's getter could not be allocated");
    return f;
}

/* ---- WEB IDL §3.7 "Interfaces"' IMPLEMENTATION-CHECK, FOR A PLAIN-C ATTRIBUTE GETTER --------------------
 *
 * §3.7.6 "Attributes"' create an attribute getter reaches the member's own steps only past step 1.1.2.3 —
 * Web IDL §3.7.6 "Attributes": "If jsValue does not implement target, then:", whose second arm is Web IDL
 * §3.7.6 "Attributes": "Otherwise, throw a TypeError." An attribute installed through idl_install_accessor is
 * a raw JS_CFUNC_getter_magic with no pool entry, so idl_implementation_check — the one place a DECLARED
 * member has that step performed for it — is never reached and the receiver arrives at the body exactly as
 * the page wrote it. Every component in that position hand-wrote the test into its own bodies, which is where
 * the two defects this removes come from: a body ANSWERING a foreign receiver where the standard throws, and a
 * body ASSERTING on one, which is a page-held abort switch in dev and a page-held dereference in release.
 *
 * THE MEMBER STATES THE INTERFACE AT ITS DECLARATION AND THIS PERFORMS THE STEP — the same division
 * idl_this_iface already makes for a member WITH a pool entry, reaching the same `…_is` predicate, so a
 * component that owns both kinds names ONE function for both and its operations' brand and its attributes'
 * cannot come apart. It is per INSTALL and not per member for the reason idl_install_accessor_lenient_setter_at
 * states: a mixin member lands on every interface that includes the mixin and brands differently on each.
 *
 * IT IS NOT A SELECTOR AND SELECTS AGAINST NOTHING. Delete every hand-written body test and this is still the
 * only thing that asks §3.7's step 3 for such a member; the plain form above stays what a member whose
 * interface its TARGET settles uses — an own property of the realm's [Global] object, where idl_attribute_this
 * answers the same question off the realm and the member has nothing to state — exactly as
 * idl_install_accessor stays what a member with no [Exposed] condition uses beside idl_install_accessor_exposed.
 *
 * THE TABLE IS THE SHAPE g_gattr, g_lenient AND g_rtarget ALREADY USE, for the identical reason: a C function's
 * `magic` is 16 bits, what this step needs is a predicate and two identifiers, and the same member installed
 * once per realm must find its entry rather than append one per realm for the life of the agent. The predicate
 * is NOT stored in a JSCFunctionType and NOT boxed into a JSValue, which is the strict-aliasing shape
 * §C-stack names; it rides an INDEX, the way every other magic in this file does. */
typedef struct IdlThisGetter {
    IdlGetter   getter;   /* §3.7.6 step 1.1.3's "getter steps of attribute", run once the brand has passed */
    int         magic;    /* the member's own magic, which this wrapper's has displaced */
    IdlThisIs   is;       /* §3.7 implementation-check step 3's "object does not implement interface" */
    const char *iface;    /* the identifier that TypeError names; a static, per the caller */
    const char *member;   /* the identifier §3.7.6 keys the property by, for the same message */
} IdlThisGetter;
static IdlThisGetter *g_tgetter;
static int            g_tgetter_n, g_tgetter_cap;

static int idl_this_getter_declare(IdlGetter getter, int magic, IdlThisIs is,
                                   const char *iface, const char *member)
{
    int i;

    DCHECK(getter != NULL,
           "a §3.7.6 attribute stated a receiver interface and no getter steps — the brand test exists to "
           "decide whether the member's own steps run, and a member with none has nothing to decide");
    DCHECK(is != NULL,
           "a §3.7.6 attribute was installed through the receiver-stating form with no predicate — the whole "
           "of what this form adds is §3.7 Interfaces' implementation check, and a check that cannot ask has no "
           "arm to take");
    DCHECK(iface != NULL && *iface,
           "a §3.7.6 attribute stated a receiver predicate and no interface identifier — step 1.1.2.3.2's "
           "TypeError names the interface, and a message naming none sends its reader nowhere");
    DCHECK(member != NULL && *member,
           "a §3.7.6 attribute stated a receiver interface and no identifier of its own");
    for (i = 0; i < g_tgetter_n; i++)
        if (g_tgetter[i].getter == getter && g_tgetter[i].magic == magic && g_tgetter[i].is == is &&
            strcmp(g_tgetter[i].iface, iface) == 0 && strcmp(g_tgetter[i].member, member) == 0)
            return i;
    if (g_tgetter_n == g_tgetter_cap) {
        int cap = g_tgetter_cap ? g_tgetter_cap * 2 : 16;
        IdlThisGetter *t = lexbor_realloc(g_tgetter, (size_t)cap * sizeof *t);

        CHECK(t != NULL, "the Web IDL §3.7.6 receiver-stating attribute table could not grow — a member that "
                         "cannot be installed is an API the page cannot read");
        g_tgetter = t;
        g_tgetter_cap = cap;
    }
    /* THE MAGIC IS 16 BITS AND THIS INDEX BECOMES ONE — asserted at the DECLARATION, where the count is, rather
       than at the read, where the damage would already be one member's brand answering for another's. */
    DCHECKF(g_tgetter_n < 32767,
            "the §3.7.6 receiver-stating attribute table passed what a C function's magic can carry at '%s' — "
            "the index is stored in u.cfunc.magic, which is 16 bits, so the next entry would brand-check as an "
            "earlier member",
            member);
    g_tgetter[g_tgetter_n] = (IdlThisGetter){ getter, magic, is, iface, member };
    return g_tgetter_n++;
}

void idl_this_getters_free(void)
{
    free(g_tgetter);
    g_tgetter = NULL;
    g_tgetter_n = g_tgetter_cap = 0;
}

/* §3.7.6 step 1.1.2.3's refusal and then step 1.1.3's "running the getter steps of attribute with idlObject as
   this". A THROW AND NEVER A DCHECK: the receiver is PAGE-SUPPLIED INPUT, and
   `Object.getOwnPropertyDescriptor(I.prototype, "m").get.call({})` is a question the standard answers with a
   TypeError — an assert there is a page-held abort switch in dev and, where the body then dereferences what
   the receiver was supposed to carry, a page-held segfault in release.
   THE MESSAGE NAMES THE MEMBER AND THE INTERFACE THE DECLARATION STATED, because one shared body serves every
   such attribute and a message written from here would name this file rather than the component that owns them
   — the §AN-ASSERT-THAT-NAMES-A-REMEDY address problem, which the captured identifiers are what close.
   §3.5's SECURITY CHECK IS NOT ASKED HERE, AND THAT IS THE STATE EVERY PLAIN-C GETTER ON A PROTOTYPE IS
   ALREADY IN — see the residual idl_implementation_check's own block names, which this narrows rather than
   retires. */
static JSValue idl_this_attribute_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    const IdlThisGetter *a;

    DCHECK(magic >= 0 && magic < g_tgetter_n,
           "a §3.7.6 receiver-stating attribute getter ran at an index this table never made — the index rides "
           "the function object's magic and is written only by idl_this_getter_declare");
    a = &g_tgetter[magic];
    if (!a->is(this_val))
        return JS_ThrowTypeError(ctx, "Illegal invocation: reading '%s' on an object that does not implement "
                                      "%s", a->member, a->iface);
    return a->getter(ctx, this_val, a->magic);   /* step 1.1.3, with idlObject as this */
}

/* ---- WEB IDL §3.4.2 [LegacyLenientSetter] ----------------------------------------------------------------
 *
 * §3.4.2: "If the [LegacyLenientSetter] extended attribute appears on a read only regular attribute, it
 * indicates that a no-op setter will be generated for the attribute's accessor property. This results in
 * erroneous assignments to the property in strict mode to be ignored rather than causing an exception to be
 * thrown."
 *
 * IT IS NOT A `js_noop` MEMBER AND MUST NOT BE DELETED AS ONE. §NO STUBS bans a shape-only member whose body
 * does nothing WHERE THE SPEC COMPUTES A VALUE, and names the one exception: a dedicated documented no-effect
 * where the SPEC ITSELF STATES THE STEPS ARE TO DO NOTHING. This is that exception, stated by the standard in
 * two places — §3.4.2 above says the setter is a no-op, and §3.7.6 Attributes' create an attribute setter
 * reaches it as an arm of its own algorithm: "If attribute is declared with a [LegacyLenientSetter] extended
 * attribute, then return undefined." A reader who deletes this as a stub reinstates a TypeError the standard
 * spent a whole paragraph explaining why browsers cannot ship.
 *
 * AND IT IS NOT A FUNCTION THAT DOES NOTHING EITHER, WHICH IS THE HALF THAT MAKES IT WORTH SHARING. §3.7.6's
 * setter runs its whole preamble before the arm above: the receiver is resolved, a platform object gets a
 * security check, and "If validThis is false and attribute was not specified with the [LegacyLenientThis]
 * extended attribute, then throw a TypeError" — so `Object.getOwnPropertyDescriptor(Document.prototype,
 * "fullscreen").set.call({}, 1)` THROWS in a browser and only an assignment through a real receiver is
 * ignored. A setter installed as an unconditional `return undefined` would fix the strict-mode divergence and
 * open a brand one, which is why the interface's own receiver predicate is an ARGUMENT here rather than
 * something this file could do without.
 *
 * THE BRAND IS THE COMPONENT'S OWN PREDICATE, NAMED AND NOT RESTATED — the same `…_is` function idl_this_iface
 * takes, for the same sentence of §3.7 and with the same reason it cannot be a class comparison: a member
 * declared on Document is reached on an XMLDocument, and a mixin member (§3.4.2's own population includes
 * DocumentOrShadowRoot's `fullscreenElement`) is reached on every interface that includes the mixin, each with
 * its own brand. So the predicate is per INSTALL and not per member, which is also why nothing here restates
 * which members carry the extended attribute: engine/idlgen.mjs reads that from the real .idl and checks both
 * directions against what the components install.
 *
 * THE SECURITY CHECK IS NOT ASKED HERE, AND THAT IS A NAMED RESIDUAL RATHER THAN AN OMISSION.
 *   WHAT IS NOT COVERED: §3.7.6's "If jsValue is a platform object, then perform a security check, passing
 *     jsValue, id, and \"setter\"" — the step HTML §7.2.1.1 Integration with IDL answers off
 *     CrossOriginProperties. This engine asks it for an attribute on the realm's GLOBAL (idl_attribute_this)
 *     and for no other, which is the same state every plain-C attribute getter in this file is in.
 *   WHAT THE NEXT DIFF BUILDS: the security check as a step of the ordinary attribute preamble rather than of
 *     the global one, at which point this mint calls it before the brand test below.
 *   HOW ITS ABSENCE WOULD SHOW: a [LegacyLenientSetter] member on an interface §7.2.1.1's list governs — there
 *     is none in the corpus today, all three being Document's and ShadowRoot's, so the step is unreachable
 *     rather than skipped, and the day one is declared on Window or Location this residual is what says so.
 *
 * THE DECLARATION TABLE IS THE SHAPE idl_global_attr_declare ALREADY USES one screen up, for the identical
 * reason: a C function's `magic` is an int, the two things §3.7.6's setter needs are a function pointer and an
 * identifier, and the same member installed once per realm must find its entry rather than append a second. */
typedef struct IdlLenientSetter {
    IdlThisIs   is;                    /* §3.7 implementation-check step 3's "object does not implement" */
    const char *iface;                 /* the identifier that TypeError names; a static, per the caller */
    const char *member;                /* the identifier §3.7.6 keys the property by, for the same message */
} IdlLenientSetter;
static IdlLenientSetter *g_lenient;
static int               g_lenient_n, g_lenient_cap;

static int idl_lenient_setter_declare(IdlThisIs is, const char *iface, const char *member)
{
    int i;

    DCHECK(is != NULL,
           "a Web IDL §3.4.2 [LegacyLenientSetter] was installed with no receiver predicate — §3.7.6 "
           "Attributes' setter throws a TypeError when validThis is false, and a setter that cannot ask has "
           "no arm to take");
    DCHECK(iface != NULL && *iface, "a §3.4.2 [LegacyLenientSetter] was installed naming no interface");
    DCHECK(member != NULL && *member, "a §3.4.2 [LegacyLenientSetter] was installed naming no member");
    for (i = 0; i < g_lenient_n; i++)
        if (g_lenient[i].is == is && strcmp(g_lenient[i].iface, iface) == 0 &&
            strcmp(g_lenient[i].member, member) == 0)
            return i;
    if (g_lenient_n == g_lenient_cap) {
        int cap = g_lenient_cap ? g_lenient_cap * 2 : 8;
        IdlLenientSetter *t = lexbor_realloc(g_lenient, (size_t)cap * sizeof *t);

        CHECK(t != NULL, "the Web IDL §3.4.2 [LegacyLenientSetter] declaration table could not grow");
        g_lenient = t;
        g_lenient_cap = cap;
    }
    g_lenient[g_lenient_n].is = is;
    g_lenient[g_lenient_n].iface = iface;
    g_lenient[g_lenient_n].member = member;
    return g_lenient_n++;
}

void idl_lenient_setters_free(void)
{
    free(g_lenient);
    g_lenient = NULL;
    g_lenient_n = g_lenient_cap = 0;
}

/* §3.7.6 Attributes' create an attribute setter, for an attribute declared [LegacyLenientSetter]: the
   receiver test, and then the arm that returns undefined. `V` is not read at all, which is §3.4.2's whole
   content and is why this takes no conversion — there is no IDL type to convert to. */
static JSValue idl_lenient_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)val;
    DCHECK(magic >= 0 && magic < g_lenient_n,
           "a Web IDL §3.4.2 [LegacyLenientSetter] ran with a magic no declaration in this agent's table "
           "matches — the index is minted by idl_lenient_setter_declare and is the whole of what the mint "
           "carries");
    /* §3.7.6: "If validThis is false and attribute was not specified with the [LegacyLenientThis] extended
       attribute, then throw a TypeError." No member of the corpus's [LegacyLenientSetter] population carries
       [LegacyLenientThis], so the arm that would suppress this throw is unreachable and is not written as a
       branch nobody can take. A THROW and never a DCHECK: the receiver is PAGE-SUPPLIED INPUT, and a page
       writing `d.set.call(null, 1)` is asking a question the standard answers with a TypeError. */
    if (!g_lenient[magic].is(this_val))
        return JS_ThrowTypeError(ctx, "Illegal invocation: setting '%s' on an object that does not implement "
                                      "%s", g_lenient[magic].member, g_lenient[magic].iface);
    return JS_UNDEFINED;   /* §3.7.6: "…then return undefined." */
}

/* WEB IDL §3.7.6's `target` FOR A [Replaceable] ATTRIBUTE PLACED BY §3.7.3's NOT-[Global] ARM.
 *
 * §3.7.3 "Interface prototype object": "If interface is not declared with the [Global] extended attribute,
 * then: Define the regular attributes of interface on interfaceProtoObj, given realm" — so a member of a
 * NON-[Global] interface lands on that interface's prototype object, and §3.7.6's `target` is that interface.
 * One realm holds several such prototypes, so the answer differs per INSTALL and not per realm, which is the
 * opposite of the §3.8 arm one screen down; idl_attribute_this's own head states both and why.
 *
 * THE TABLE IS THE SHAPE g_lenient AND g_gattr ALREADY USE, for the identical reason: a C function's `magic`
 * is an int, what §3.7.6 step 1.1.2.3 needs is a function pointer and an identifier, and the same member
 * installed once per realm must find its entry rather than append a second one per realm for the life of the
 * agent. The MEMBER's own identifier is NOT a field here — the [Replaceable] setter already carries it as
 * data[0] because its steps end in CreateDataPropertyOrThrow(jsValue, id, V), and a second copy would be a
 * second thing to keep in step with the first.
 *
 * `iface` IS THE CALLER'S STATIC, never a string this file owns: it is the identifier a component spells in
 * its own install, exactly as idl_install_accessor_lenient_setter_at's is, so there is nothing to copy and
 * nothing to free but the array. */
typedef struct IdlReplaceableTarget {
    IdlThisIs   is;      /* §3.7.6 step 1.1.2.3's "jsValue does not implement target" */
    const char *iface;   /* the identifier that TypeError names; a static, per the caller */
} IdlReplaceableTarget;
/* A registry of interned members, the same in every world: a pair is immutable once appended and a member's
   `magic` names it by its index, which every realm's install of that member finds again. */
STATIC_REGISTRY static IdlReplaceableTarget *g_rtarget;
STATIC_REGISTRY static int                   g_rtarget_n, g_rtarget_cap;

static int idl_replaceable_target_declare(IdlThisIs is, const char *iface)
{
    int i;

    DCHECK(is != NULL,
           "a Web IDL §3.7.3 [Replaceable] install stated no receiver predicate — §3.7.6 Attributes' setter "
           "throws a TypeError when validThis is false, and a setter that cannot ask has no arm to take");
    DCHECK(iface != NULL && *iface,
           "a Web IDL §3.7.3 [Replaceable] install stated a receiver predicate and no interface identifier");
    for (i = 0; i < g_rtarget_n; i++)
        if (g_rtarget[i].is == is && strcmp(g_rtarget[i].iface, iface) == 0) return i;
    if (g_rtarget_n == g_rtarget_cap) {
        int cap = g_rtarget_cap ? g_rtarget_cap * 2 : 4;
        IdlReplaceableTarget *t = lexbor_realloc(g_rtarget, (size_t)cap * sizeof *t);

        CHECK(t != NULL, "the Web IDL §3.7.3 [Replaceable] target table could not grow");
        g_rtarget = t;
        g_rtarget_cap = cap;
    }
    g_rtarget[g_rtarget_n].is = is;
    g_rtarget[g_rtarget_n].iface = iface;
    return g_rtarget_n++;
}

void idl_replaceable_targets_free(void)
{
    free(g_rtarget);
    g_rtarget = NULL;
    g_rtarget_n = g_rtarget_cap = 0;
}

/* THE SETTER'S `magic` IS §3.7.6's `target`: 0 is the §3.8 [Global] arm and n is table entry n - 1. The
   encoding is non-negative because a C-function-data closure stores its magic as uint16_t. 0 is a sentinel
   this file mints, never a default a caller reaches by forgetting: idl_define_replaceable states one arm or
   the other at every call, and a value outside both aborts below rather than silently meaning Window. */
#define IDL_REPLACEABLE_TARGET_IS_REALM_GLOBAL 0

static JSValue idl_replaceable_set(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic, JSValue *data)
{
    const char *name;
    JSValue js;
    int r;

    (void)argc;
    DCHECK(magic >= IDL_REPLACEABLE_TARGET_IS_REALM_GLOBAL && magic <= g_rtarget_n,
           "a Web IDL §3.7.6 [Replaceable] setter ran with a `target` no declaration in this agent's table "
           "matches — entry n is minted as n + 1 by idl_define_replaceable and 0 is the §3.8 arm, so a "
           "value outside both is one this engine computed and then lost");
    /* §3.7.6 steps 1-2: "Let V be undefined. If any arguments were passed, then set V to the value of the
       first argument passed." A ZERO-ARGUMENT CALL IS SPEC-LEGAL — `desc.set.call(null)` writes it — and
       reading argv[0] is still right, because js_call_c_function_data pads arg_buf to the mint's `length` of
       1 with JS_UNDEFINED while passing the caller's own argc through. An assert stood here demanding argc>=1
       on the strength of "the interpreter passes undefined for a bare `x.y = `", which is true of that one
       spelling and of no other: it aborted the engine on a call the spec defines. */
    name = JS_ToCString(ctx, data[0]);   /* the function's own data: a string this file put there */
    if (!name) return JS_EXCEPTION;
    js = idl_attribute_this(ctx, this_val, name, WP_SEC_SETTER,   /* §3.7.6 steps 4.5.1-4.5.4 */
                            magic == IDL_REPLACEABLE_TARGET_IS_REALM_GLOBAL ? NULL : g_rtarget[magic - 1].is,
                            magic == IDL_REPLACEABLE_TARGET_IS_REALM_GLOBAL ? NULL : g_rtarget[magic - 1].iface);
    if (JS_IsException(js)) { JS_FreeCString(ctx, name); return JS_EXCEPTION; }
    r = idl_replace_with_value(ctx, js, name, argv[0]);
    JS_FreeValue(ctx, js);
    JS_FreeCString(ctx, name);
    return r < 0 ? JS_EXCEPTION : JS_UNDEFINED;
}

/* THE GETTER FOR AN ATTRIBUTE WHOSE VALUE THE ENGINE ALREADY HOLDS — the realm's own Document, its global,
   its one custom element registry. It reads no state and runs none of the page's code; the value rides on the
   function as its data, which is what makes it per-REALM rather than a module static answering every realm out
   of whichever built it first. Shared by §3.7.6's [Replaceable] form and the readonly one below, because it is
   the same getter and there is no second thing for it to be.
   THE RECEIVER IS RESOLVED HERE EVEN THOUGH THE ANSWER DOES NOT DEPEND ON IT, and that is not a computed value
   with no reader: §3.7.6's brand check IS its reader. A held value answers a question about `jsValue`, so a
   receiver that does not implement Window must throw rather than be handed this realm's Document — the two are
   different facts and `(void)this_val` made them one.
   data[0] is the VALUE and data[1] is the member's NAME, which the throw needs to name the member. */
static JSValue idl_held_value_get(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                  int magic, JSValue *data)
{
    const char *name;
    JSValue js;

    (void)argc; (void)argv; (void)magic;
    name = JS_ToCString(ctx, data[1]);
    if (!name) return JS_EXCEPTION;
    js = idl_attribute_this(ctx, this_val, name, WP_SEC_GETTER, NULL, NULL);   /* §3.7.6 1.1.2.1-1.1.2.3 */
    JS_FreeCString(ctx, name);
    if (JS_IsException(js)) return JS_EXCEPTION;
    DCHECK(window_proxy_receiver_is_own_realm(ctx, js),
           "a held-value Window attribute was read with a receiver belonging to ANOTHER navigable — the value "
           "on this getter is THIS realm's, so answering it is this realm's answer to a question about a "
           "window that is not it. §3.7.6 runs the getter steps with idlObject as this; give this member "
           "getter STEPS that read the receiver's realm rather than a value fixed at install time");
    JS_FreeValue(ctx, js);
    return JS_DupValue(ctx, data[0]);
}

/* THE STATEMENT THAT AN ATTRIBUTE MINTED HERE IS A MEMBER OF THE REALM'S [Global] INTERFACE, asserted where
 * the placement is DECIDED rather than where the receiver arrives. §3.7.6's TypeError is about `target`, and
 * this file mints the accessor without being told which interface that is — so what it relies on is that every
 * member reaching it is installed on the realm's global object, which is what this asks.
 * IT ANSWERS WHERE AND NOT WHICH, AND THE SENTENCE THAT STOOD HERE CLAIMED OTHERWISE. It said that this build's
 * realms are Window ones `so target is still the one global there is — the day that stops being true, this
 * assert is what says so`, and that day has come without this assert saying anything: core/realm.c builds a
 * `DedicatedWorkerGlobalScope` realm, and such a realm's global object PASSES the test below, because it IS
 * its realm's global. A guard whose predicate cannot fail on the case its own message is about certifies that
 * case instead of catching it, so the second half of the question is asked where the realm is in hand —
 * idl_attribute_this's head, at the READ — and this one keeps only the half it can actually decide.
 * WHAT IT STILL CATCHES IS THE PROTOTYPE CASE, and that remedy is unchanged: the day a component declares a
 * [Replaceable] or a held-value attribute on an ordinary interface this fires and names the brand that must
 * then become data the component states — the way IdlExposure and IdlAttrForge already are.
 *
 * IT IS NOT window_proxy_implements_window(target), and the reason is an ORDERING that would have made the
 * stricter-looking assert simply wrong: realm_install_intrinsics runs BEFORE the per-document install column,
 * so viewport's thirteen members are installed while the global is still a plain object and only i_window's
 * JS_SetGlobalClass gives it the Window class afterwards. The global's IDENTITY is settled at both moments;
 * its class is not.
 *
 * IT NAMES THE MEMBER, because the caller's file:line is the one coordinate a shared install helper destroys.
 * Every component that installs one of these attributes arrives at this same line, so an assert reporting only
 * "a replaceable attribute" would name the helper and none of the components that could have been wrong. */
#if APICLIENT_DEV
static void idl_check_global_target(JSContext *ctx, JSValueConst target, const char *name, const char *form)
{
    if (idl_target_is_realm_global(ctx, target)) {
        /* AND THE MEMBER IS NOT A §3.8 IDENTIFIER, which is the fact core/realm.c's walk over the finished
           global rests its whole classification on and which nothing asserted. That walk reads every own
           property of the realm's global and uses `a row in browser/idl_exposure.h` to decide which question
           the name owes; its banner argues STRUCTURALLY that a MEMBER has no row, because the table is keyed
           by the identifier Web IDL §3.8 Platform objects implementing interfaces defines on a global while
           the names arriving HERE are Web IDL §3.7.6 Attributes' members of the [Global] interface. Those are
           two vocabularies and the claim is that they do not intersect — a claim about a GENERATED table and
           this tree's member names, neither of which this file controls, and therefore one that can stop
           being true when webref ships a new construct rather than when someone edits code.
           IT IS ASSERTED AT THE INSTALL BECAUSE THAT IS WHERE THE MEMBER NAME IS IN HAND. The walk itself
           cannot make this check: by the time it runs, a colliding name is indistinguishable from a §3.8
           property reference — which is exactly the damage, since it would then demand the property be
           NON-enumerable while §3.7.6 requires an attribute to be enumerable, and would answer §3.3.7 step 1
           for the member out of an unrelated construct's exposure set. Both operands are committed artifacts
           of this project and the two can disagree, so this is a guard against corpus drift and not a
           restatement: today no member installed on a realm's global has a row. */
        DCHECKF(bsearch(name, IDL_EXPOSURE, sizeof IDL_EXPOSURE / sizeof IDL_EXPOSURE[0],
                        sizeof IDL_EXPOSURE[0], idl_exposure_row_cmp) == NULL,
                "the %s attribute `%s` is a Web IDL §3.7.6 Attributes member of this realm's [Global] "
                "interface, and browser/idl_exposure.h ALSO carries `%s` as an identifier Web IDL §3.8 "
                "Platform objects implementing interfaces defines on a global. core/realm.c's walk over the "
                "finished global classifies a property by whether it has a row there, so from its side this "
                "member is now a §3.8 property reference: it will require `%s` to be non-enumerable, which "
                "§3.7.6 forbids for an attribute, and it will answer §3.3.7 [Exposed] step 1 for the member "
                "out of the exposure set of whatever construct the corpus named. Give that walk a way to tell "
                "the two vocabularies apart that does not rest on the identifiers being disjoint",
                form, name, name, name);
        return;
    }
    DFAILF("the %s attribute `%s` was installed on something that is not the realm's global object — Web IDL "
           "§3.7.6 Attributes places a regular attribute on the interface prototype object unless its "
           "interface is [Global], so an accessor minted here for an ordinary interface is placed by the "
           "wrong arm, and its read resolves a receiver through the realm's [Global] interface rather than "
           "through the one that declared it. Give the install the declaring interface's own brand as data, "
           "the way IdlExposure and IdlAttrForge are stated — for a [Replaceable] attribute that entry is "
           "idl_install_replaceable_on, which takes the predicate and the identifier and is checked by "
           "idl_check_proto_target directly above. THIS REMEDY IS THIS ARM'S AND IS NOT "
           "idl_attribute_this'S: it is per-INSTALL because §3.7.3's arm places a member on the interface "
           "that DECLARES it, and a member on a global takes §3.8's [Global] arm instead, where `target` is "
           "the realm's own [[PrimaryInterface]] and is therefore per-REALM. Quoting this sentence at that "
           "crash prices its repair at the wrong mechanism, which has happened", form, name);
}
/* THE OTHER ARM'S STATEMENT, ASKED WHERE THE OTHER ONE IS AND ASSERTING ITS NEGATION. The entry above answers
 * §3.8's question — is this install putting a member on the realm's [Global] object — and DFAILs when it is
 * not, because until now every [Replaceable] attribute in this engine was. §3.7.3's not-[Global] arm is the
 * other half of that same conditional, and an install that takes it states its `target` rather than asking the
 * realm; this is where that statement is checked.
 *
 * THE THREE QUESTIONS ARE ONE PARTITION AND NOT THREE PRECAUTIONS. (i) The target must NOT be the realm's
 * global, because a member on the global takes §3.8's arm and its `target` is the realm's own
 * [[PrimaryInterface]], which no install holds — so a brand stated there would be a second answer to a
 * question the realm already answers. (ii) This realm's §3.3.8 [Global] interface must NOT declare the
 * member, which is the exact negation of the positive DCHECKF idl_global_member_refused makes for the other
 * arm: between them the two doors say that every member reaching either is placed by exactly one of §3.7.3's
 * and §3.8's arms, and neither can quietly become the fallback for the other. (iii) The identifier the install
 * states must be the one THIS REALM recorded for THIS OBJECT, asked of the §3.7.3 census by IDENTITY rather
 * than by reading the object's class string — which is what keeps a copy-paste that took a neighbouring
 * component's predicate AND its identifier together from being self-consistent, the defect
 * idl_assert_receiver_is_target names for the pool door.
 *
 * IT DOES NOT CHECK THE PREDICATE AGAINST THE IDENTIFIER, and that is a NAMED RESIDUAL rather than an
 * omission. WHAT IS NOT COVERED: that `is` really answers "implements `iface`" — an install may state a
 * predicate that brands a sibling interface while naming this one, and (iii) only establishes that the OBJECT
 * is the right prototype. WHAT THE NEXT DIFF BUILDS: the two-sided seal idl_seal_check_receivers already makes
 * over the pool's declarations, widened to this table, once a second interface declares a [Replaceable]
 * member through this arm and the pairing has something to disagree with. HOW ITS ABSENCE WOULD SHOW: a
 * [Replaceable] member on a §3.7.3 prototype refusing every receiver a page reaches it on, with a TypeError
 * naming an interface the page never touched.
 * It is inside the block idl_check_global_target opened above, which is where every dev-only install-side
 * assert in this file lives — a second `#if APICLIENT_DEV` here would be a second nesting of one condition. */
static void idl_check_proto_target(JSContext *ctx, JSValueConst target, const char *name, const char *iface)
{
    DCHECKF(!idl_target_is_realm_global(ctx, target),
            "the [Replaceable] attribute `%s` was installed on the realm's GLOBAL object while stating `%s` "
            "as Web IDL §3.7.6 Attributes' `target` — a member on a global is placed by §3.8 \"Platform "
            "objects implementing interfaces\"' [Global] arm, \"Define the regular attributes of interface on "
            "instance, given realm\", whose `interface` is that instance's own [[PrimaryInterface]] and is "
            "therefore the REALM's to state and not this install's. Drop the brand and use the §3.8 form",
            name, iface);
    DCHECKF(!idl_realm_global_declares(ctx, name),
            "the [Replaceable] attribute `%s` was installed on `%s`'s Web IDL §3.7.3 Interface prototype "
            "object, and browser/idl_exposure.h's IDL_GLOBALS band says this realm's §3.3.8 [Global] "
            "interface `%s` DECLARES `%s` — so §3.8 WRITES that name onto the global object of this realm and "
            "a page reads `globalThis.hasOwnProperty(\"%s\")` as true. The two arms of one conditional cannot "
            "both place one member: either this install has the wrong target, or the band and the interface "
            "the install names disagree (`node engine/idlgen.mjs --regen`)",
            name, iface, idl_realm_global_interface(ctx), name, name);
    DCHECKF(realm_is_interface_prototype_object(ctx, iface, target),
            "`%s` was installed on an object this realm did not build as `%s`'s Web IDL §3.7.3 Interface "
            "prototype object — §3.7.6 Attributes' `target` is \"the definition whose members are being "
            "defined on this object\", so the identifier the install states and the object it was handed are "
            "one fact asked two ways. Either the install was given the wrong prototype, or the component that "
            "builds `%s`'s prototype has not run in this realm yet, which is core/platform.c's DECLARATION "
            "order and is what core/workers/worker_global_scope.c's banner over `g_dwgs_class` calls (a)",
            name, iface, iface);
}
#define IDL_CHECK_GLOBAL_TARGET(c, t, n, f) idl_check_global_target((c), (t), (n), (f))
#define IDL_CHECK_PROTO_TARGET(c, t, n, i)  idl_check_proto_target((c), (t), (n), (i))
#else
#define IDL_CHECK_GLOBAL_TARGET(c, t, n, f) ((void)0)
#define IDL_CHECK_PROTO_TARGET(c, t, n, i)  ((void)0)
#endif

/* Both forms end here: an accessor with §3.7.6's shared setter, at an IDL attribute's flags.
   `this_is`/`iface` state §3.7.6's `target` for §3.7.3's not-[Global] arm and are NULL for §3.8's, which is
   the one thing the two arms differ by — the descriptor, the mint and the define below are identical, so the
   arm is an ARGUMENT and not a second entry with a second copy of them. */
static void idl_define_replaceable(JSContext *ctx, JSValueConst target, const char *name, JSValue getter,
                                   IdlThisIs this_is, const char *iface)
{
    JSAtom a = JS_NewAtom(ctx, name);
    JSValue nm, setter;
    char nb[IDL_ACCESSOR_NAME_MAX];
    int tgt = IDL_REPLACEABLE_TARGET_IS_REALM_GLOBAL;

    if (this_is == NULL) {
        IDL_CHECK_GLOBAL_TARGET(ctx, target, name, "[Replaceable]");
    } else {
        IDL_CHECK_PROTO_TARGET(ctx, target, name, iface);
        tgt = idl_replaceable_target_declare(this_is, iface) + 1;
    }
    DCHECK(a != JS_ATOM_NULL, "a replaceable attribute name could not be interned");
    /* THE DATA IS THE IDENTIFIER AND THE NAME IS §3.7.6'S — the one place in this file where the distinction
       is load-bearing for something other than a reported name. `nm` reaches idl_replaceable_set, whose steps
       end in CreateDataPropertyOrThrow(jsValue, id, V), so composing it would make `window.self = 1` define a
       property called "set self" and leave the accessor in place. */
    nm = JS_NewString(ctx, name);
    CHECK(!JS_IsException(nm), "a replaceable attribute's name could not be allocated");
    setter = JS_NewCFunctionData2(ctx, idl_replaceable_set,
                                  idl_accessor_name(nb, sizeof nb, name, IDL_ACCESSOR_SET), 1, tgt, 1,
                                  (JSValueConst *)&nm);
    CHECK(!JS_IsException(setter), "a replaceable attribute's setter could not be allocated");
    JS_FreeValue(ctx, nm);
    JS_DefinePropertyGetSet(ctx, (JSValue)target, a, getter, setter,
                            JS_PROP_CONFIGURABLE | JS_PROP_ENUMERABLE);
    JS_FreeAtom(ctx, a);
}

/* THE READONLY [Replaceable] FORM'S GETTER IS A PLAIN-C GETTER LIKE ANY OTHER, so it is minted by the one mint.
   It used to have a JS_NewCFunction2 of its own, which is how CSSOM VIEW §4's thirteen Window members and
   HTML §7.2.2.4's `parent` and `length` came to be global attributes reading an unresolved receiver while the
   SETTER installed one line later resolved one. */
void idl_install_replaceable_at(JSContext *ctx, JSValueConst target, const char *name,
                                IdlGetter getter, int getter_magic, const char *at_file, int at_line)
{
    DCHECK(getter != NULL, "a replaceable attribute with no getter — it is READONLY, so the read is all it has");
    /* §3.7.6's CONTINUE-STEP — see idl_global_member_refused. It is asked HERE and not inside
       idl_define_replaceable because that entry CONSUMES a getter this line has not built yet, and the
       cheapest correct refusal is the one that never mints. */
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) return;
    IDL_NOTE_MEMBER(ctx, target, name);
    idl_define_replaceable(ctx, target, name, idl_mint_plain_getter(ctx, target, name, getter, getter_magic),
                           NULL, NULL);
}

/* WEB IDL §3.7.3's NOT-[Global] ARM FOR THE SAME ATTRIBUTE — the same [Replaceable] member, on the interface
   prototype object of the interface that DECLARES it, with that interface's own receiver predicate as
   §3.7.6's `target`. See idl_args.h for when a component takes this arm rather than the one above.
   §3.7.6's CONTINUE-STEP IS STILL ASKED, and it answers by declining to answer: idl_global_member_refused
   tests the TARGET first and returns for anything that is not the realm's global, because
   IDL_MEMBER_EXPOSURE holds only the members of [Global] interfaces and their ancestors and a prototype
   member's name looked up there would be answered out of an unrelated construct's exposure set. The call is
   kept so that every member-placing entry in this file reaches the one door, and so that widening the table
   widens this arm with the rest rather than leaving it the one form nobody remembered. */
void idl_install_replaceable_on_at(JSContext *ctx, JSValueConst target, const char *name,
                                   IdlGetter getter, int getter_magic, IdlThisIs this_is, const char *iface,
                                   const char *at_file, int at_line)
{
    DCHECK(getter != NULL, "a replaceable attribute with no getter — it is READONLY, so the read is all it has");
    DCHECK(this_is != NULL,
           "Web IDL §3.7.3's not-[Global] arm was taken with no receiver predicate — this entry exists to state "
           "§3.7.6 Attributes' `target`, and an install with nothing to state takes the §3.8 form instead");
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) return;
    IDL_NOTE_MEMBER(ctx, target, name);
    idl_define_replaceable(ctx, target, name, idl_mint_plain_getter(ctx, target, name, getter, getter_magic),
                           this_is, iface);
}

/* WEB IDL §3.7.3's CONDITIONAL AND §3.7.6's `target`, AS ONE CALL — the entry a component owning a MIXIN
   member takes, so that it names its own member and nothing else.
   IT IS ROUTING AND NOT A FALLBACK, by §C-stack's test: delete either arm and §3.7.3 still has to be asked of
   every realm, because §2.3 Interface mixins makes the member's declaring interface the INCLUDING one and
   HTML §8.2 states two includes whose hosts differ in [Global]. Neither arm is a narrowing of the other and
   neither is reached by a predicate failing — the two objects exist in DIFFERENT REALMS.
   THE QUESTION IS ASKED ONCE AND ANSWERED FROM ONE PLACE. The object comes from the generated band and the
   brand from the same registration that supplied the object, so the two cannot disagree about which
   interface this arm is for — which is the defect a component resolving the object itself would still have,
   since it would then have to state a `target` belonging to an interface in another directory. */
void idl_install_replaceable_member_at(JSContext *ctx, JSValueConst global, const char *name,
                                       IdlGetter getter, int getter_magic,
                                       const char *at_file, int at_line)
{
    JSValue target = idl_global_member_target_at(ctx, global, name, at_file, at_line);

    /* THE ARM IS DECIDED BY WHICH OBJECT CAME BACK, never by asking the realm a second time. idl_target_is_realm_global
       is this file's canonical spelling of that question and the resolver dups the global itself on §3.8's
       arm, so the two agree by construction rather than by two readings of one band. */
    if (idl_target_is_realm_global(ctx, target))
        idl_install_replaceable_at(ctx, target, name, getter, getter_magic, at_file, at_line);
    else
        idl_install_replaceable_on_at(ctx, target, name, getter, getter_magic,
                                      g_ancestor_this_is, g_ancestor_iface, at_file, at_line);
    JS_FreeValue(ctx, target);
}

/* THE HELD-VALUE GETTER'S DATA IS TWO VALUES, and the second is the member's own NAME. §3.7.6's TypeError
   names the member a page mis-invoked, and a getter that carries only its value has nothing to name it with —
   the same argument the [Replaceable] setter above already makes for carrying its name as data. */
static JSValue idl_held_value_getter(JSContext *ctx, const char *name, JSValue value)
{
    JSValue d[2], g;
    char nb[IDL_ACCESSOR_NAME_MAX];

    d[0] = value;
    /* d[1] IS THE IDENTIFIER, not §3.7.6's composed name: it is what the getter's TypeError names the member
       with, and "get document does not implement interface Window" names a member no IDL declares. */
    d[1] = JS_NewString(ctx, name);
    CHECK(!JS_IsException(d[1]), "a held-value attribute's name could not be allocated");
    g = JS_NewCFunctionData2(ctx, idl_held_value_get,
                             idl_accessor_name(nb, sizeof nb, name, IDL_ACCESSOR_GET), 0, 0, 2,
                             (JSValueConst *)d);
    CHECK(!JS_IsException(g), "a held-value attribute's getter could not be allocated");
    JS_FreeValue(ctx, d[0]);   /* the getter holds its own reference to both */
    JS_FreeValue(ctx, d[1]);
    return g;
}

void idl_install_replaceable_value_at(JSContext *ctx, JSValueConst target, const char *name, JSValue value,
                                      const char *at_file, int at_line)
{
    /* §3.7.6's CONTINUE-STEP — see idl_global_member_refused. `value` is CONSUMED on every path, so
       a refusal frees it — a caller that got it back would have two shapes to write instead of one, which is
       the same argument §3.8's own door makes about the interface object it declines to define. */
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) { JS_FreeValue(ctx, value); return; }
    IDL_NOTE_MEMBER(ctx, target, name);
    idl_define_replaceable(ctx, target, name, idl_held_value_getter(ctx, name, value), NULL, NULL);
}

/* §3.7.6's READONLY ATTRIBUTE OVER A VALUE THE REALM ALREADY HOLDS — the primitive four members needed and
   none of them had, which is why four of them were plain data properties instead.
   §3.7.6 defines EVERY attribute as `PropertyDescriptor{[[Getter]], [[Setter]], [[Enumerable]]: true,
   [[Configurable]]: configurable}` and computes that last field as "false if attr is unforgeable and true
   otherwise". Nothing in it is conditional on whether the VALUE can change — and "the value is fixed, so an
   accessor would compute the same answer forever" is precisely the argument three independent authors reached
   here, each writing a data property that answers getOwnPropertyDescriptor wrongly and, where it came from
   JS_SetPropertyStr, is writable enough for a page to replace the member outright.
   THE [Replaceable] FORM ABOVE IS THE WRONG NEIGHBOUR TO REACH FOR: it installs §3.7.6's replaceable setter,
   and `window`, `document` and `customElements` are not [Replaceable] — HTML §7.2.2's IDL marks the first two
   [LegacyUnforgeable] and the third plain readonly — so a page assigning to one must not replace it. This form
   has NO setter, which is what readonly means. */
void idl_install_value_attribute_at(JSContext *ctx, JSValueConst target, const char *name, JSValue value,
                                    IdlAttrForge forge, const char *at_file, int at_line)
{
    JSValue g;
    JSAtom a;

    /* §3.7.6's CONTINUE-STEP — see idl_global_member_refused. `value` is CONSUMED, as above. */
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) { JS_FreeValue(ctx, value); return; }
    IDL_NOTE_MEMBER(ctx, target, name);
    g = idl_held_value_getter(ctx, name, value);
    IDL_CHECK_GLOBAL_TARGET(ctx, target, name, "held-value readonly");
    a = JS_NewAtom(ctx, name);
    DCHECK(a != JS_ATOM_NULL, "an IDL attribute name could not be interned");
    JS_DefinePropertyGetSet(ctx, (JSValue)target, a, g, JS_UNDEFINED,
                            JS_PROP_ENUMERABLE | (forge == IDL_ATTR_UNFORGEABLE ? 0 : JS_PROP_CONFIGURABLE));
    JS_FreeAtom(ctx, a);
}

/* THE ONE PLACE A STEP MEMBER IS MINTED. A member is DECLARED (which builds its pool entry) before it is
   given a name, and stepid ties the two together — so whoever mints the function is the only one who can tell
   the pool what to call itself. There were THREE ways to mint one: this file's install helper, and a bare
   JS_NewCFunction2(..., JS_CFUNC_step, stepid) written out at six other sites. Only the first named anything,
   which is how a five-second member step reported itself as "(none)" and stayed anonymous through two rebuilds.
   Six hand-written copies of one call is the same shape as one builtin answering differently depending on which
   spelling reached it: the fix is not to name them one by one, it is for there to be one mint. */
/* WEB IDL §3.7.1: AN INTERFACE WITH NO CONSTRUCTOR IS STILL A FUNCTION OBJECT, and calling or constructing it
   throws a TypeError — `new MessagePort()` is a TypeError, not a way to make a port. Six interfaces built their
   interface object with a NULL body, which is not "no constructor": it is a null function pointer, and
   `new MessagePort()` called through it and SEGFAULTED the process. The spec's TypeError was arriving as a
   crash. One call builds an interface object now, so a seventh interface cannot invent a seventh way to have no
   constructor. */
static JSValue idl_illegal_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    (void)this_val; (void)argc; (void)argv;
    return JS_ThrowTypeError(ctx, "Illegal constructor");
}

void idl_interface_object_inherit(JSContext *ctx, JSValueConst ctor, JSValueConst proto)
{
    JSValue parent = JS_GetPrototype(ctx, proto), pp;
    JSPropertyDescriptor d;
    JSAtom k = JS_NewAtom(ctx, "constructor");
    int r;

    CHECK(k != JS_ATOM_NULL, "the `constructor` atom could not be interned");
    DCHECK(JS_IsObject(parent), "an interface prototype object has no [[Prototype]] — §3.7.3 builds every one "
                                "over its inherited interface's");
    r = JS_GetOwnPropertyNoUserCode(ctx, &d, parent, k);
    JS_FreeAtom(ctx, k);
    DCHECK(r == 1 && !(d.flags & JS_PROP_GETSET) && JS_IsObject(d.value),
           "an interface object was installed before the interface it inherits — its prototype's [[Prototype]] "
           "carries no `constructor`, so §3.7.1's constructorProto has nothing to name");
    if (r == 1) {
        JS_FreeValue(ctx, d.getter);
        JS_FreeValue(ctx, d.setter);
        pp = JS_GetPropertyStr(ctx, d.value, "prototype");
        DCHECK(JS_VALUE_GET_PTR(pp) == JS_VALUE_GET_PTR(parent),
               "the `constructor` of an inherited interface prototype object is not its interface object — "
               "JS_SetConstructor links the two both ways, so something rewrote one of them");
        JS_FreeValue(ctx, pp);
        if (JS_IsObject(d.value)) JS_SetPrototype(ctx, ctor, d.value);
        JS_FreeValue(ctx, d.value);
    }
    JS_FreeValue(ctx, parent);
}

JSValue idl_interface_object(JSContext *ctx, const char *name, JSValueConst proto)
{
    JSValue ctor = JS_NewCFunction2(ctx, idl_illegal_ctor, name, 0, JS_CFUNC_constructor, 0);

    DCHECK(JS_IsObject(proto), "an interface object was built with no prototype behind it — §3.7.1 gives every "
                               "one a `prototype`, and a page brand-checks through it");
    CHECK(!JS_IsException(ctor), "an interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);   /* .prototype and .constructor, both directions, one call */
    return ctor;
}

/* §3.7 Interfaces' "corresponding property … on the realm's global object", asked through §3.3.7 [Exposed]'s
   one gate — see idl_args.h for why the exposure is the install's argument and never a caller's `if`.
   THE MINT IS INSIDE THE GATE. Building the interface object and then declining to install it would leave a
   §3.7.1 function object with this realm's prototype on it, reachable from nothing and freed immediately — a
   thing that exists in a realm the standard says it does not exist in, and the kind of half-state a later
   reader takes for a cache. Not exposed means not built. */
void idl_install_interface_object_exposed(JSContext *ctx, JSValueConst target, const char *name,
                                          JSValueConst proto, IdlExposure exposure)
{
    DCHECK(name != NULL && *name, "an interface object was installed with no identifier — §3.7 names the "
                                  "global's property after the interface, and there is nothing else to key it "
                                  "by");
#if APICLIENT_DEV
    /* THE ASK IS RECORDED BEFORE THE REFUSAL, and this is the entry where that matters: the door below records
       its own, but a construct §3.3.7 step 2 excludes never reaches it, and a component that asked and was
       refused by the standard is not a component that failed to ask. core/realm.h's owed-half assertion reads
       both censuses and would otherwise fire on every [SecureContext] interface in an insecure realm. */
    realm_note_property_reference_asked(ctx, name);
#endif
    if (!idl_exposed(ctx, exposure)) return;   /* §3.3.13: "there will be no \"X\" property on Window" */
    idl_define_global_property_reference(ctx, target, name, idl_interface_object(ctx, name, proto));
}

/* WEB IDL §3.8's `define the global property references`, for ONE identifier. See idl_args.h's
   IDL_INTERFACE_OBJECT_PROP_FLAGS for the descriptor and the two sentences it is derived from.
   THE WHOLE OF THIS ENTRY IS THAT IT IS A DEFINE AND NOT A SET, which is why it looks like it does nothing.
   §3.8 says DefineMethodProperty, and JS_SetPropertyStr is [[Set]] — the two agree on `value` and disagree on
   [[Enumerable]], so eighty-odd interface names were enumerable properties of the global in this engine and are
   not in any browser. A [[Set]] cannot express the difference at all: its create half hardcodes JS_PROP_C_W_E,
   so there is no argument a caller could have passed to get this right.
   IT ASSERTS THE OBJECT AND NOT ITS KIND. §3.8 reaches this call from five steps whose arguments are an
   interface object, a [LegacyWindowAlias] of one, a legacy factory function, a §3.11.1 legacy callback
   interface object and a §3.13.1 namespace object — four of which are function objects and the last of which is
   an ordinary one — so `is a function` would be an invariant this codebase's own callers legitimately violate,
   which is §Offensive-programming's assert-that-concedes-the-case. What every step DOES share is that the
   argument is an object, and that is what is checked. */
void idl_define_global_property_reference(JSContext *ctx, JSValueConst global, const char *id, JSValue object)
{
    int defined;

    DCHECK(id != NULL && *id, "a global property reference was defined with no identifier — §3.8 keys it by "
                              "the interface's identifier and there is nothing else to name it by");
    DCHECK(JS_IsObject(global), "a global property reference was defined on something that is not an object");
    DCHECK(JS_IsObject(object), "§3.8 defines the global's property over an interface object, a legacy factory "
                                "function, a legacy callback interface object or a namespace object, and every "
                                "one of those is an object — this was not one");
    /* WEB IDL §3.3.7 [Exposed] STEP 1, AT THE ONE PLACE A NAME REACHES A GLOBAL. §3.7 Interfaces says the
       property exists "For every interface that is exposed in a given realm", so a construct whose exposure
       set does not meet this realm's global names has no property here to define — `'X' in globalThis` is
       false, which is the same removal §3.3.13 performs one step further down the same algorithm.
       IT IS ASKED HERE AND NOT AT THE EIGHTY CALLERS for the reason idl_args.h gives for the whole family: a
       condition asked per install site is a condition each site re-derives, and every site added afterwards is
       exposed everywhere by default with nothing to say so. Here there is nothing to re-derive either — the
       exposure set comes from the corpus, keyed by the identifier this entry is already handed.
       THE OBJECT IS FREED RATHER THAN DEFINED, because this entry OWNS it on every path and a caller that
       could get it back would have two shapes to write instead of one.
       NAMED RESIDUAL — THE MINT STILL RUNS. WHAT IS NOT COVERED: the caller has already built the interface
       object and this realm's prototype for it, so a construct absent from this realm still costs its objects;
       `idl_install_interface_object_exposed`'s own note ("not exposed means not built") holds for the
       conditional-attribute axis and not yet for this one. WHAT THE NEXT DIFF BUILDS: the exposure question
       asked at the component's per-realm install, before the prototype is built, which is where the whole
       §3.7.3/§3.7.1 pair for an unexposed interface should be skipped. HOW ITS ABSENCE WOULD SHOW: a realm
       whose global names exclude most of the platform still allocates every interface prototype object in it,
       so its heap looks like a Window's while its global does not — measurable as allocation, never as a
       property a page can read, since nothing names an object no global property points at. */
#if APICLIENT_DEV
    /* THE ASK, RECORDED BEFORE STEP 1 REFUSES IT — see the note at idl_install_interface_object_exposed above
       and core/realm.h for why the census is of what was ASKED and never of what LANDED. Every §3.8 identifier
       passes here, an alias and a factory function and a namespace object included, so the census is a
       superset of the interface identifiers the owed-half assertion reads out of it. */
    realm_note_property_reference_asked(ctx, id);
#endif
    if (!idl_exposed_in_realm(ctx, id)) { JS_FreeValue(ctx, object); return; }
    defined = JS_DefinePropertyValueStr(ctx, global, id, object, IDL_INTERFACE_OBJECT_PROP_FLAGS);
    /* CHECK rather than DCHECK: the define consumes `object` on every path, so a release build that carried on
       past a failure would leave the interface UNREACHABLE under a name a page feature-detects, and the only
       way this fails on a fresh global is allocation. */
    CHECK(defined >= 0, "an interface's property could not be defined on the global");
}

/* THE SAME DOOR WITH §3.3.7's CONDITIONAL-ATTRIBUTE AXIS ASKED TOO — see idl_args.h for why an interface that
   declares a constructor and carries [SecureContext] had neither of the two entries above, and for why the
   caller-side `if` a reader reaches for instead is the one shape that aborts the dev build.
   THE ASK IS RECORDED BEFORE THE REFUSAL, exactly as idl_install_interface_object_exposed records its own and
   for the identical reason: core/realm.h's owed-half assertion reads the census of what was ASKED, and a
   component that asked and was refused BY THE STANDARD is not a component that failed to ask. The define below
   records it again for the identifiers that reach it, which is a set membership and not a count.
   THE OBJECT IS FREED ON THE REFUSAL, because this entry owns it on every path. */
void idl_define_global_property_reference_exposed(JSContext *ctx, JSValueConst global, const char *id,
                                                 JSValue object, IdlExposure exposure)
{
    DCHECK(id != NULL && *id, "a global property reference was defined with no identifier — §3.8 keys it by "
                              "the interface's identifier and there is nothing else to name it by");
#if APICLIENT_DEV
    realm_note_property_reference_asked(ctx, id);
#endif
    if (!idl_exposed(ctx, exposure)) {   /* §3.3.13: "there will be no \"X\" property on Window" */
        JS_FreeValue(ctx, object);
        return;
    }
    idl_define_global_property_reference(ctx, global, id, object);
}

/* WEB IDL §3.4.11 [LegacyWindowAlias], WHICH IS §3.8's STEP 3.1.4 — see idl_args.h for the sentences and for
   why the alias's value is the interface object itself. Web IDL §3.8 Platform objects implementing interfaces'
   step 3.1.4 reads "If the interface is declared with a
   [LegacyWindowAlias] extended attribute, and target implements the Window interface, then: for every
   identifier id in [LegacyWindowAlias]'s identifiers: Perform DefineMethodProperty(target, id, interfaceObject,
   false)" — one condition, one loop, one define, and this entry is the condition and the define with the loop
   left at the caller.

   THE WINDOW TEST IS WHAT MAKES A WORKER REALM STRUCTURALLY UNABLE TO SEE AN ALIAS, and it is deliberately not
   the only thing standing there. Two independent mechanisms refuse, from two different algorithms:
     - HERE, §3.8 step 3.1.4's own condition, asked of the realm's §3.3.8 [Global] global names. This is CODE.
       No table, no corpus row and no generator can defeat it, which is the property the phrase "Window-only by
       definition" has to cash out as.
     - AT THE DOOR, §3.3.7 [Exposed] step 1, keyed by the alias IDENTIFIER, over the row engine/idlgen.mjs now
       emits for every §3.4.11 identifier with IDL_GLOBAL_WINDOW as its set.
   BEFORE THE ROW EXISTED THE SECOND ONE ADMITTED RATHER THAN REFUSED, which is why it is named here and not
   assumed: idl_exposed_in_realm returns true for a name with no row (that is the sound direction and it is
   right), so an alias installed with no corpus row behind it would have been a Window-only name present in
   EVERY realm — the exact defect §3.8's one door was closed at eight sites to prevent, re-opened by the one
   kind of name the table was not keyed by.

   AND THE TWO ARE ASSERTED TO AGREE, WHICH IS NOT VACUOUS: one side is data from webref and the other is a
   constant of §3.8, so an identifier this engine aliases that the corpus does not declare — a hand-written
   name, a misspelling, an alias webref stopped shipping — makes them disagree, and the disagreement is exactly
   the state in which the door would have let this name into a worker. The DCHECK is asked only where the
   answer can be wrong: in a non-Window realm, where the door is what would have had to refuse. */
void idl_define_legacy_window_alias(JSContext *ctx, JSValueConst global, const char *id,
                                    JSValue interface_object)
{
    DCHECK(id != NULL && *id, "a [LegacyWindowAlias] was defined with no identifier — Web IDL §3.4.11 names the "
                              "Window property after the extended attribute's own identifier, and there is "
                              "nothing else to key it by");
    DCHECK(JS_IsObject(global), "a [LegacyWindowAlias] was defined on something that is not an object");
    /* SHARPER THAN THE DOOR'S ASSERT, AND ENTITLED TO BE. §3.8's door takes five kinds of argument and one of
       them is an ordinary object, so it can only check `is an object`; step 3.1.4.1.1's argument is
       `interfaceObject` and nothing else, and Web IDL §3.7.1 Interface object makes that a function object
       (Web IDL §3.7.1 Interface object: "The interface object for a given interface is a built-in function
       object"). The value is one this
       codebase minted, never bytes a stranger stated. */
    DCHECK(JS_IsFunction(ctx, interface_object),
           "a [LegacyWindowAlias] was defined over something that is not a function — Web IDL §3.8 step 3.1.4.1.1 "
           "defines the alias over `interfaceObject`, the same object step 3.1.2 created, and §3.7.1 Interface "
           "object makes every one of those a built-in function object");
    /* §3.8 STEP 3.1.4's "and target implements the Window interface". */
    if (!idl_global_names_are_window(realm_global_names(ctx))) {
        DCHECKF(!idl_exposed_in_realm(ctx, id),
                "`%s` is installed as a Web IDL §3.4.11 [LegacyWindowAlias] and browser/idl_exposure.h has no "
                "row excluding it from this realm — §3.8 step 3.1.4 refuses it here because this realm's global "
                "object does not implement Window, and §3.3.7 [Exposed] step 1 at the door would have ADMITTED "
                "it, since a name with no row is exposed. The alias identifier is missing from the generated "
                "table: engine/idlgen.mjs emits one IDL_GLOBAL_WINDOW row per [LegacyWindowAlias] identifier "
                "the corpus declares, so either this name is not one webref declares or the table is stale "
                "(`node engine/idlgen.mjs --regen`)", id);
        JS_FreeValue(ctx, interface_object);
        return;
    }
    /* §3.8 STEP 3.1.4.1.1's DefineMethodProperty, through the one door — the same call, the same descriptor and
       the same §3.3.7 step 1 gate step 3.1.3 went through one step earlier. */
    idl_define_global_property_reference(ctx, global, id, interface_object);
}

/* WEB IDL §3.11.1 "Legacy callback interface object". "For every callback interface that is exposed in a given
   realm and on which constants are defined, a corresponding property exists on the realm's global object …
   its value is an object called the legacy callback interface object", and that object is created by "Let
   steps be the following steps: Throw a TypeError. Let F be CreateBuiltinFunction(steps, 0, id, « », realm).
   Define the constants of interface on F". It is a FUNCTION, not an ordinary object — the section's own note
   says `typeof` answers "function" — and it is NOT a constructor: §3.7.1's interface object is the one built
   with [[Construct]], and `new NodeFilter()` is a TypeError either way.
   The whole of §3.11.1 is these three lines, so there is ONE of them for the same reason there is one
   idl_interface_object: a callback interface that hand-rolled its own would be free to build an ordinary
   object again, which is what DOM's NodeFilter did — `typeof NodeFilter` answered "object" in this engine and
   "function" in every browser. */
static JSValue idl_callback_iface_call(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    (void)this_val; (void)argc; (void)argv;
    return JS_ThrowTypeError(ctx, "Illegal invocation");
}

JSValue idl_callback_interface_object(JSContext *ctx, const char *name)
{
    JSValue f;

    DCHECK(name != NULL && *name, "a legacy callback interface object was built with no identifier — §3.11.1 "
                                  "names the function after the interface, and the global property after it");
    f = JS_NewCFunction2(ctx, idl_callback_iface_call, name, 0, JS_CFUNC_generic, 0);
    CHECK(!JS_IsException(f), "a legacy callback interface object could not be allocated");
    return f;
}

/* THE ONE MINT, and the one place §3.7.7 Operations' `length` is stated — see idl_member_length_of. A caller
   names the member and the pool answers how long it is; there is no argument for a caller to get wrong. */
static JSValue idl_mint_step(JSContext *ctx, const char *name, int stepid, JSCFunctionEnum cproto,
                             uint8_t sec_kind)
{
    int idx = idl_member_of_step(stepid);
    /* NAMING THE OFFENDER IS THE POINT. "some member was never declared" sends whoever hits it grepping every
       install site; the name is right here in the argument, so the assert says it. */
    if (idx < 0)
        DFAILF("step function '%s' was minted for a member this pool never declared — a step machine that is "
               "not an args-machine member installs through idl_install_step_method", name ? name : "?");
    DCHECK(name != NULL && *name, "a step function was minted with no name — the pool has nothing to call it");
    idl_member(idx)->name = name;
    /* THE KIND IS SET ON EVERY MINT AND MUST NOT DIFFER BETWEEN THEM. A member is minted once per REALM (each
       realm installs its own function object over one pool entry), so this runs many times for one member and
       writes the same value — and a stepid reaching here as an operation in one realm and as an attribute's
       setter in another would be one entry answering §7.2.1.1 Integration with IDL's `type` two ways. */
    DCHECK(idl_member(idx)->sec_kind == IDL_SEC_NONE || idl_member(idx)->sec_kind == sec_kind,
           "one pool entry was minted under two different Web IDL §3.5 Security types — the type is what "
           "HTML §7.2.1.1 Integration with IDL matches against CrossOriginProperties's [[NeedsGetter]] and "
           "[[NeedsSetter]], so a member that is an operation here and an attribute's accessor there decides "
           "a cross-origin access two ways");
    idl_member(idx)->sec_kind = sec_kind;
    /* WEB IDL §3.7.6 Attributes' NAME STEP, ASKED FROM THE KIND THE MINT ALREADY STATES rather than from a
       second list of which members are accessors. `sec_kind` is set one line above and is the same fact
       §3.5 Security asks about, so the day a member is minted as an accessor it is named as one — there is no
       parallel table to keep in step, which is what the §3.5 kind being declared at the mint buys twice.
       §3.7.7 Operations and §3.7.1 Interface object both mint with the bare `id`, so a method and a
       constructor fall through unprefixed, which is the whole of their rule. And the POOL entry above keeps
       `name` BARE — see idl_accessor_name for why HTML §7.2.1.1's cross-origin match depends on that. */
    {
        char nb[IDL_ACCESSOR_NAME_MAX];
        const char *fn = name;

        if (sec_kind == IDL_SEC_GETTER || sec_kind == IDL_SEC_SETTER)
            fn = idl_accessor_name(nb, sizeof nb, name,
                                   sec_kind == IDL_SEC_SETTER ? IDL_ACCESSOR_SET : IDL_ACCESSOR_GET);
        return JS_NewCFunction2(ctx, NULL, fn, idl_member_length_of(idl_member(idx)), cproto, stepid);
    }
}

/* AN ATTRIBUTE'S ACCESSOR, whose length is WEB IDL §3.7.6 Attributes' OWN number and not §3.7.7 Operations':
   create-an-attribute-getter ends "Let F be CreateBuiltinFunction(steps, 0, name, « », realm)" and
   create-an-attribute-setter ends with the same line carrying 1. Those are constants of the SECTION — every
   attribute getter is 0 and every setter is 1, whatever it is an attribute of — so this states them, and the
   derivation is asserted to agree rather than being trusted to: a getter is declared with no argument position
   and a setter with exactly one, so the two numbers coincide today, and the day a declaration stops agreeing
   is the day one of the two is wrong. Which one is then visible instead of silent.
   THE `name` IN THAT QUOTED LINE IS NOT THE IDENTIFIER, and reading it as one is how every mint in this file
   came to report an attribute's accessor under the member's own name. It is the value §3.7.6 binds one step
   EARLIER — "Let name be the string \"get \" prepended to attribute's identifier", and the setter's "Let name
   be the string \"set \" prepended to id" — so the length and the name are BOTH constants of this section and
   only the length was being read off it. idl_accessor_name performs the prepend, at the mint below. */
static JSValue idl_mint_accessor(JSContext *ctx, const char *name, int stepid, int expect)
{
    int idx = idl_member_of_step(stepid);

    DCHECKF(idx < 0 || idl_member_length_of(idl_member(idx)) == expect,
            "the Web IDL §3.7.6 Attributes %s for '%s' derives length %d from its declaration where §3.7.6 "
            "mints it with %d — an attribute getter declares no argument position and a setter declares "
            "exactly one, so a declaration that says otherwise is describing an operation and not an attribute",
            expect ? "setter" : "getter", name ? name : "?",
            idl_member_length_of(idl_member(idx)), expect);
    return idl_mint_step(ctx, name, stepid, JS_CFUNC_step, expect ? IDL_SEC_SETTER : IDL_SEC_GETTER);
}

/* MINT WITHOUT INSTALLING — for an internal door a C caller holds and calls rather than a property a page
   reads (core/html/focus.c's two, core/frame/remote_object.c's four proxy traps, core/timing/timer.c's §8.7
   Timers re-arm door). It carries the same derived §3.7.7 Operations length as an installed member, because it
   is the same member: a page that reaches one of these objects reads the same `length` off it. */
JSValue idl_step_function(JSContext *ctx, const char *name, int stepid)
{
    return idl_mint_step(ctx, name, stepid, JS_CFUNC_step, IDL_SEC_METHOD);
}

/* THE IDENTIFIERS THIS AGENT HAS MINTED WEB IDL §3.7.1 Interface object's CONSTRUCT STEPS UNDER, so that a
   claim about which cells of a row-filtered column reached the mint has something to be checked AGAINST rather
   than a second spelling of the loop that made it. It is read by idl_install_constructs_column below.
   IT IS RECORDED AT THE MINT BECAUSE THE MINT IS WHAT DECIDES THE QUESTION. A §3.7.1 interface object is a
   property on the global whichever population it belongs to, and what separates them is which callback the
   function object carries — a thing nothing downstream can ask it, and a thing `JS_IsConstructor` answers true
   for on both. engine/idl_installed.mjs's static reader of this engine keys its own answer on this same call
   for that same reason, so the two derivations cannot drift apart: one reads the source of the mint, this one
   watches it run.
   AN IDENTIFIER AND NOT AN INTERFACE, deliberately: Web IDL §3.7.2's legacy factory functions reach here under
   names no interface has (`Image`, `Audio`, `Option`), and each is exactly as much a statement that this engine
   gives that global name construct steps. The static reader's set holds them for the same reason.
   ONE ENTRY PER IDENTIFIER AND NOT ONE PER REALM — every realm this agent builds mints its own interface
   objects, and what is recorded is a fact about the ENGINE. That is also the limit of what it can be asked, and
   it is stated at the consumer rather than left for a reader to notice.
   THE NAMES ARE COPIED. Every caller today hands a string literal or a static table cell, but this entry's
   contract is that `name` NAMES THE FUNCTION OBJECT — it is consumed by the mint and nothing says it outlives
   the call — so storing the pointer would place a lifetime requirement on every existing call site after the
   fact, which is how a table comes to hold a pointer into something that has gone. */
#if APICLIENT_DEV
static char **g_ctor_minted;
static int    g_ctor_minted_n, g_ctor_minted_cap;

static bool idl_construct_minted(const char *id)
{
    int i;

    for (i = 0; i < g_ctor_minted_n; i++)
        if (strcmp(g_ctor_minted[i], id) == 0) return true;
    return false;
}

static void idl_note_construct_mint(const char *id)
{
    char *copy;

    if (idl_construct_minted(id)) return;
    if (g_ctor_minted_n == g_ctor_minted_cap) {
        int cap = g_ctor_minted_cap ? g_ctor_minted_cap * 2 : 64;
        char **t = lexbor_realloc(g_ctor_minted, (size_t)cap * sizeof *t);
        CHECK(t != NULL, "idl: OOM recording a §3.7.1 constructor mint — this record is what a column's "
                         "constructor-axis declaration is checked against, and a short one certifies a name "
                         "nothing minted");
        g_ctor_minted = t;
        g_ctor_minted_cap = cap;
    }
    copy = reclaim_strdup(id);
    CHECK(copy != NULL, "idl: OOM copying a §3.7.1 constructor mint's identifier");
    g_ctor_minted[g_ctor_minted_n++] = copy;
}
#endif

/* The same mint for a member reached with `new` — Web IDL §3.7.1 Interface object's `length`, which is the
   same sentence §3.7.7 states over the effective overload set for CONSTRUCTORS. JS_CFUNC_step_ctor differs
   only in how the receiver slot carries new.target; the pool entry and its name are the same thing. */
/* The mint both constructor spellings share; `constructs` is §3.7.1's default construct steps (IdlMember). */
static JSValue idl_constructor_mint(JSContext *ctx, const char *name, int stepid, bool constructs)
{
    DCHECK(idl_member_of_step(stepid) >= 0, "a step constructor was minted for a member this pool never "
                                            "declared");
    DCHECK(name != NULL && *name, "a step constructor was minted with no name");
    /* WEB IDL §3.5 Security HAS NO TYPE FOR A CONSTRUCTOR, and that is not an omission to paper over: §3.7.7
       Operations' create an operation function is what performs a security check, and §3.7.1 Interface
       object's construct steps are a different algorithm with no such step. The receiver slot of a
       JS_CFUNC_step_ctor call carries NEW.TARGET rather than a `this` value, so asking §7.2.1.1 Integration
       with IDL about it would be asking about the wrong object entirely. */
    /* AND §3.7's BRAND HAS NO PLACE HERE FOR THE SAME REASON, WHICH IS WHY IT IS ASSERTED AND NOT ASSUMED. Both
       halves of implementation-check read the receiver slot, and for a constructor that slot is new.target — so
       a declaration that stated a receiver interface would brand-check the CONSTRUCTOR the page reached the
       member through, and `new Iface()` would throw for a receiver §3.7.1 Interface object's construct steps
       never look at. The pool cannot see which mint a declaration will get, so the mint is where the pair is
       checked. */
    DCHECK(idl_member_of_step(stepid) < 0 ||
           idl_member(idl_member_of_step(stepid))->this_is == NULL,
           "a step CONSTRUCTOR declared a receiver interface with idl_this_iface — Web IDL §3.7.1 Interface "
           "object's construct steps run no implementation-check, and the receiver slot of a "
           "JS_CFUNC_step_ctor call carries new.target rather than a `this` value, so the brand would be "
           "asked of the wrong object");
#if APICLIENT_DEV
    /* THE RECORD ABOVE, WRITTEN WHERE THE DECISION IS MADE — after the checks, so a name no caller could have
       stated cannot enter it, and before the mint, which cannot fail in a way that unmakes this. */
    idl_note_construct_mint(name);
#endif
    if (constructs && g_atom_prototype == JS_ATOM_NULL) {
        g_atom_prototype = JS_NewAtom(ctx, "prototype");
        CHECK(g_atom_prototype != JS_ATOM_NULL, "idl: OOM interning `prototype`");
    }
    /* Many realms mint one pool entry, so this is written many times with one value — two would be one
       member performing §3.8's read in one realm and not in another. */
    DCHECK(!idl_member(idl_member_of_step(stepid))->ctor_minted ||
           idl_member(idl_member_of_step(stepid))->constructs == constructs,
           "one constructor member was minted with both Web IDL §3.7.1's default and overridden construct steps");
    idl_member(idl_member_of_step(stepid))->ctor_minted = true;
    idl_member(idl_member_of_step(stepid))->constructs = constructs;
    {
        /* §3.7.1's interface object is one per realm, so it is named `%<identifier>%` as an intrinsic is. */
        JSValue fn = idl_mint_step(ctx, name, stepid, JS_CFUNC_step_ctor, IDL_SEC_NONE);
        char spelled[JS_INTRINSIC_NAME_MAX];
        int n = snprintf(spelled, sizeof spelled, "%%%s%%", name);

        CHECK(n > 0 && (size_t)n < sizeof spelled, "idl: an interface name is longer than an intrinsic name");
        if (!JS_IsException(fn)) JS_SetFunctionDefName(ctx, fn, spelled);
        return fn;
    }
}

JSValue idl_step_constructor(JSContext *ctx, const char *name, int stepid)
{
    return idl_constructor_mint(ctx, name, stepid, true);
}

JSValue idl_step_constructor_overridden(JSContext *ctx, const char *name, int stepid)
{
    return idl_constructor_mint(ctx, name, stepid, false);
}

void idl_install_method_exposed_at(JSContext *ctx, JSValueConst target, const char *name, int stepid,
                                   IdlExposure exposure, const char *at_file, int at_line)
{
    /* §3.3.13: the member is simply NOT THERE — the same rule an attribute's install already states, asked at
       the same one place. A method needed it the moment an interface whose whole partial is [SecureContext]
       arrived (File System §3's `getDirectory`), and `'getDirectory' in navigator.storage` is exactly the
       feature detection the removal exists to answer honestly. */
    if (!idl_exposed(ctx, exposure)) return;
    /* THE CALLER'S PAIR AND NOT THIS LINE'S — see idl_install_accessor_exposed_at for why the macro must not
       be used here. */
    idl_install_method_at(ctx, target, name, stepid, at_file, at_line);
}

void idl_install_method_at(JSContext *ctx, JSValueConst target, const char *name, int stepid,
                           const char *at_file, int at_line)
{
    DCHECK(idl_declared_before_seal(stepid), name);
    DCHECK(stepid >= 0, "an IDL member was installed before it was declared");
    /* §3.7.7's CONTINUE-STEP — see idl_global_member_refused. The [SecureContext] operation form reaches it
       through here, so the two ask it once. */
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) return;
    IDL_NOTE_MEMBER(ctx, target, name);
    /* §3.7.7's `target`. The [SecureContext] form reaches this entry, so the two ask it once; the
       [LegacyUnforgeable] form below does NOT — it is the second operation entry, not a caller of this one. */
    IDL_RECEIVER_IS_TARGET(ctx, target, name, stepid, at_file, at_line);
    /* Web IDL §3.7.7 Operations, define the operations: DefinePropertyOrThrow(target, id, desc) with a modifiable
       desc, never a [[Set]], which on a [Global] target walks the prototype chain into WindowProperties. */
    CHECK(JS_DefinePropertyValueStr(ctx, (JSValue)target, name,
                                    idl_mint_step(ctx, name, stepid, JS_CFUNC_step, IDL_SEC_METHOD),
                                    JS_PROP_C_W_E) >= 0,
          "idl: an operation could not be defined on its target");
}

/* §3.7.7 "Operations"'s UNFORGEABLE HALF, which is the operation twin of idl_install_accessor_unforgeable and
   was the missing one. §3.7.7's define-the-operations reads "let modifiable be false if op is unforgeable and
   true otherwise" and then defines {[[Value]]: method, [[Writable]]: modifiable, [[Enumerable]]: true,
   [[Configurable]]: modifiable}, and §3.7.7's own opening sentence says WHERE: "Regular operations are exposed
   on the interface prototype object, UNLESS the operation is unforgeable … in which case they are exposed on
   every object that implements the interface." So it is the same two differences the attribute half already
   states — the INSTANCE rather than the prototype, and non-configurable — plus the non-writable that only an
   operation has, since a data property is what an operation is.
   THE ATTRIBUTE HALF EXISTING ALONE IS WHY THIS IS NOT A CONVENIENCE. HTML §7.2.4 marks `assign`, `replace`
   and `reload` [LegacyUnforgeable] for the same security reason it marks the attributes, and the only
   installer available was idl_install_method — a JS_SetPropertyStr, so configurable AND writable, which is
   precisely the forgery `[LegacyUnforgeable]` on a Location exists to prevent. A component reaching for the
   wrong installer would not fail; it would ship a Location whose `replace` a page can overwrite. */
void idl_install_method_unforgeable_at(JSContext *ctx, JSValueConst target, const char *name, int stepid,
                                       const char *at_file, int at_line)
{
    DCHECK(idl_declared_before_seal(stepid), name);
    DCHECK(stepid >= 0, "an unforgeable IDL operation was installed before it was declared");
    /* §3.7.7's CONTINUE-STEP — see idl_global_member_refused. §3.7.7 asks it of every operation it places,
       and [LegacyUnforgeable] changes the DESCRIPTOR rather than the question. */
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) return;
    IDL_NOTE_MEMBER(ctx, target, name);
    /* §3.7.7's `target`, asked here as well as at the entry above: §3.7.7 puts an unforgeable operation on the
       INSTANCE, which carries no §3.7.3 class string, so this call is normally skipped — and a component that
       reaches for this installer with a PROTOTYPE gets the same question every other operation gets. */
    IDL_RECEIVER_IS_TARGET(ctx, target, name, stepid, at_file, at_line);
    JS_DefinePropertyValueStr(ctx, (JSValue)target, name,
                              idl_mint_step(ctx, name, stepid, JS_CFUNC_step, IDL_SEC_METHOD),
                              JS_PROP_ENUMERABLE);
}

/* A DOM METHOD WHOSE ALGORITHM IS A STEP MACHINE BUT WHOSE ARGUMENTS ARE NOT THIS MACHINE'S. `click` and
   `dispatchEvent` register their own JSTrampStepDef and have no entry in this pool, so there is nothing here to
   name and nothing to convert — they are a genuinely different thing, not a member that skipped a step, and
   collapsing them into idl_install_method is what made a five-second member report itself as "(none)".
   Two installers because there are two kinds; each asserts it was handed its own kind, so neither can be used
   for the other by mistake. The IDL-shaped future for these is to declare their arguments through the args
   machine like every other member — at which point they move to idl_install_method and this loses a caller.
   RESIDUAL — THIS INSTALLER STILL TAKES `length` AND CANNOT DERIVE IT.
   NOT COVERED: every install reached from core/dom/observable.c and observable_ops.c, the five core/streams
   files, core/events/event_target.c, core/html/html_form.c and element_internals.c, core/idl_async_iter.c and
   core/idl_iter.c — each registers its algorithm with a raw JS_RegisterStepDef and has NO pool entry, so there
   is no declared arity for Web IDL §3.7.7 Operations' length to be computed from and the number at the call
   site is the ONLY statement of it. (A count is deliberately not written here: it is what grep answers, and it
   is wrong the first time one of those components converts.) That is why this is a residual and not a DFAIL: the
   code is correct for what it does, and the assert below is what keeps it from being reached by a member that
   COULD derive — a declared member cannot arrive here, and a raw one cannot reach idl_install_method.
   WHAT THE NEXT DIFF BUILDS: those members' arguments declared through this machine (idl_method_id_step and
   its siblings), one component at a time, at which point each moves to idl_install_method, loses its number,
   and this installer loses a caller — reaching zero, at which point it deletes.
   HOW ITS ABSENCE WOULD SHOW: a `length` a page reads off one of those members disagreeing with its
   IDL — `subscription.addTeardown.length`, `writer.write.length` — with nothing in this engine able to say so,
   which is exactly how seven mixin installs came to disagree with each other. */
void idl_install_step_method_at(JSContext *ctx, JSValueConst target, const char *name, int length, int stepid,
                                const char *at_file, int at_line)
{
    DCHECK(stepid >= 0, "a step method was installed before its definition was registered");
    DCHECK(idl_member_of_step(stepid) < 0,
           "a DECLARED IDL member was installed through idl_install_step_method — it has a pool entry, so it "
           "installs through idl_install_method, which is what names it");
    /* §3.7.7's CONTINUE-STEP — see idl_global_member_refused. A member with no pool entry is still a §3.7.7
       operation and owes the same step; what it lacks is a derived `length`, which is a different residual
       and is stated above. */
    if (idl_global_member_refused(ctx, target, name, at_file, at_line)) return;
    IDL_NOTE_MEMBER(ctx, target, name);
    /* §3.7.7's define the operations: a define, never a [[Set]] (see idl_install_method_at). */
    CHECK(JS_DefinePropertyValueStr(ctx, (JSValue)target, name,
                                    JS_NewCFunction2(ctx, NULL, name, length, JS_CFUNC_step, stepid),
                                    JS_PROP_C_W_E) >= 0,
          "idl: a step operation could not be defined on its target");
}

#if APICLIENT_DEV
/* Whether an object on `obj`'s prototype chain holds `prop` in its own storage: what an install wrote, asked
   without [[HasProperty]], which on a [Global] chain asks WindowProperties' named lookup. */
static int idl_chain_installs(JSContext *ctx, JSValueConst obj, JSAtom prop)
{
    JSValue o = JS_DupValue(ctx, obj), next;
    JSPropertyDescriptor d;
    int r = 0;

    while (JS_IsObject(o) && !r) {
        r = JS_GetOwnSlotDesc(ctx, &d, o, prop);
        CHECK(r >= 0, "idl: reading an installed member's slot threw");
        if (r) {
            JS_FreeValue(ctx, d.value);
            JS_FreeValue(ctx, d.getter);
            JS_FreeValue(ctx, d.setter);
            break;
        }
        next = JS_GetPrototype(ctx, o);
        CHECK(!JS_IsException(next), "idl: an install target's prototype could not be read");
        JS_FreeValue(ctx, o);
        o = next;
    }
    JS_FreeValue(ctx, o);
    return r;
}
#endif

/* WEB IDL SAYS THE MEMBER EXISTS; THE SPEC'S PROSE SAYS IT EXISTS ONLY UNDER A CONDITION THIS USER AGENT DOES
   NOT MEET. Both halves are true, and neither the IDL corpus nor a reader of this prototype can tell that state
   apart from a member nobody has written yet. §8.10.1.1's `taintEnabled()` and `oscpu` are the case: the
   published `html.idl` carries their partial FLAT, and the condition — "if the navigator compatibility mode is
   Gecko" — is a sentence above it. So the ENGINE states it, here, where the members would otherwise go, and
   this call is what makes the statement CODE rather than a comment: it asserts, per realm, that the prototype
   really does lack every name it claims to exclude. Re-add one and this fires at the origin.
   The IDL gap auditor reads the SAME call, so a name declared here leaves its ABSENT list — and the auditor
   checks the other direction, that each name is still a member of the interface in the current corpus, so an
   exclusion for a member the spec has dropped is a loud error rather than a line nobody revisits. That pair is
   the whole difference between this and an exclusion list: a list is unfalsifiable, and this is checked from
   both sides by things that are not this file. */
void idl_members_excluded(JSContext *ctx, JSValueConst proto, const char *iface,
                          const char *const *names, int n, const char *why)
{
    DCHECK(iface != NULL && why != NULL,
           "a conditional-member exclusion was declared with no interface or no reason — the reason IS the "
           "declaration, because it is the spec sentence the IDL could not carry");
    DCHECK(n > 0, "a conditional-member exclusion declared no members");
    DCHECK(JS_IsObject(proto), "a conditional-member exclusion was declared against no prototype");
#if APICLIENT_DEV
    {
        int i;
        for (i = 0; i < n; i++) {
            JSAtom a = JS_NewAtom(ctx, names[i]);
            int has;
            CHECK(a != JS_ATOM_NULL, "an excluded member's name could not be interned");
            has = idl_chain_installs(ctx, proto, a);
            JS_FreeAtom(ctx, a);
            /* The interface INSTALLS a member it declares this user agent cannot have. */
            DCHECK(has == 0, names[i]);
        }
    }
#else
    (void)ctx; (void)proto; (void)iface; (void)names; (void)n; (void)why;
#endif
}

/* THE COLUMN A ROW-FILTERED INSTALL LOOP COVERS — see idl_args.h for why this exists and why it is the RESULT
   that is declared rather than the filter. What is asserted here is exactly what the auditor credits: every
   name the column holds is an OWN property of the object the loop installed onto.
   OWN and not inherited, because the audit files a member under the interface ITS TARGET is: an inherited
   property would answer this question with a member the base interface installed, which is the false COMPLETE
   in a second costume. And the lookup runs NO page code — the object a realm's own install loop wrote on is one
   the engine built, and JS_GetOwnPropertyNoUserCode aborts rather than running a trap or an undeclared exotic
   hook in a C activation with no flow base under it.
   The name is what the DCHECK reports, because the name is the whole finding: it is the member the gap audit
   would have counted installed on the strength of this declaration and the page would not have found. */
void idl_install_covers_column(JSContext *ctx, JSValueConst target, const char *const *column,
                               int n, size_t stride, const char *why)
{
    DCHECK(why != NULL,
           "an install-coverage declaration carries no reason — the reason is the sentence saying why this "
           "loop's row filter cannot remove a NAME, and without it the declaration is an assertion of itself");
    DCHECK(column != NULL, "an install-coverage declaration named no column");
    DCHECK(n > 0, "an install-coverage declaration named an empty column — a loop that installs nothing is not "
                  "a subset the audit needs told, it is a site with no members to credit");
    DCHECK(stride >= sizeof(const char *),
           "an install-coverage declaration strides by less than the pointer it strides over, so it reads one "
           "row's name out of two rows' bytes");
    DCHECK(JS_IsObject(target), "an install-coverage declaration was made against something that is not an "
                                "object, so there is nothing the loop can have installed on");
#if APICLIENT_DEV
    {
        int i;
        for (i = 0; i < n; i++) {
            const char *name;
            JSAtom a;
            int has;
            /* the column is a FIELD of a wider row, so it is read by stride out of the row's bytes — through
               memcpy, because a pointer read out of a byte cursor is the strict-aliasing violation that
               passes at -O0 and segfaults a directory at -O1 */
            memcpy(&name, (const unsigned char *)column + (size_t)i * stride, sizeof name);
            CHECK(name != NULL, "an install-coverage declaration's column holds a NULL where a member name is");
            a = JS_NewAtom(ctx, name);
            CHECK(a != JS_ATOM_NULL, "a covered member's name could not be interned");
            has = JS_GetOwnPropertyNoUserCode(ctx, NULL, target, a);
            JS_FreeAtom(ctx, a);
            /* The loop's row filter removed a NAME, or this column is not the one it walked: the audit credits
               this member to the target's interface and the page cannot find it. */
            DCHECK(has == 1, name);
        }
    }
#else
    (void)ctx; (void)target; (void)column; (void)n; (void)stride; (void)why;
#endif
}

/* THE SAME COLUMN'S CONSTRUCTOR AXIS — see idl_args.h for what this declares and why the loop cannot be read
   for it. What is asserted here is the PARTITION the caller states: each name the column holds is a property of
   the object the loop installed onto, and it went through Web IDL §3.7.1 Interface object's declared
   constructor mint exactly when `refuses` does not name it.
   THE PRESENCE LOOKUP IS THIS CLAIM'S OWN PRECONDITION AND NOT A SECOND COPY OF THE COVERAGE AXIS. The record
   the mint keeps is a fact about the AGENT — an identifier minted in some realm — and this claim is about an
   interface object on THE TARGET IN FRONT OF IT, so a name with no property here carries no interface object
   for a construct-axis claim to be about and crediting it would be the false COMPLETE in a second costume. It
   is the same OWN and no-user-code lookup idl_install_covers_column performs, for the same two reasons: a
   member is filed under the interface its TARGET is, and the object a realm's own install loop wrote on is one
   the engine built, so the query may not run a trap in a C activation with no flow base under it.
   WHAT IS NOT LOOKED AT IS THE OBJECT'S OWN [[Construct]], because nothing can: both populations are minted
   with a constructing cproto and answer `JS_IsConstructor` true, and CALLING one to find out would run a
   sixteen-step algorithm from inside an assert. The engine's statement that an identifier has §3.7.1's
   construct steps is the MINT, so the mint is what is recorded and what is read back.
   ── THE NAMED RESIDUAL THAT STOOD HERE IS SPENT, AND TWO OF ITS THREE CLAUSES WERE WRONG ────────────────────
   What stood here said this engine's own Web IDL gap audit does not yet read this call, and named the reader it
   wanted. That reader is built. This is the RETIRED REASON REWRITTEN rather than deleted, because a reader who
   re-derives the clause it carried will build the mechanism it named, in the one direction that regresses.
   THE AUDIT READS THIS CALL. engine/idl_installed.mjs declares `CONSTRUCTS_COLUMN_FORM` beside `COVERS_FORM`
   and consumes THE DECLARATION rather than the filter: it matches this install's own arguments to the
   forwarded read the loop hands the mint — same function, same names in the same order, which is the same
   column — and resolves after the whole walk rather than inside one file, because the mint and the read sit in
   different files by construction. The TARGET is deliberately absent from that match key: a forwarded read is
   an argument to a mint and carries no target, so the per-realm presence lookup above is the ENGINE's half and
   is not restatable from source at all. Nothing on this axis is unfinished; the rest of this is the record of
   how the residual described what it was asking for, because the description was the part that was wrong.

   ITS `WHAT IS NOT COVERED` CLAUSE WAS FALSE OF THE LARGER HALF OF ITS OWN POPULATION. It said the audit
   abstains over EVERY name a filtered column hands to a shared constructing mint, so such a name is neither
   charged as a stray construct nor credited as constructing. Measured over the one such column in this tree at
   a5bd70b1, and re-derived from the C since: this file's element-interface table holds 71 DISTINCT interface
   names, of which HTMLElement is minted BY NAME beside the loop and is therefore a direct construct, leaving
   70 that reach the audit's constructing set through the forwarded read. Exactly ONE of those 70 was abstained
   on, because the abstention is reached only for a name the corpus declares with no constructor operation —
   and HTMLUnknownElement is the only one of the 70 the corpus so declares. The other 69 were CREDITED as
   constructing, on exactly the unproven read this declaration exists to prove. So the clause was false of 69
   of its own 70, and false in the direction that costs the most: crediting reports an interface constructible
   that a page cannot `new`. Its tell is the one this project names for a NOT-COVERED clause — it stated a
   POPULATION where the fact was a PROPERTY, and the population it named was not the one it described.
   RE-DERIVE IT RATHER THAN TRUSTING THOSE FIGURES, which is two reads and no build: the distinct cells of this
   file's interface-name column, less the names minted beside the loop, against whether the corpus declares
   each of them with a constructor operation.

   ITS `WHAT THE NEXT DIFF BUILDS` CLAUSE WAS NOT MERELY WRONG — FOLLOWED LITERALLY IT IS A REGRESSION. It said
   to make the audit's forwarded record resolve so that its abstention stops holding those names back, and
   being held back is the ONLY thing standing between that audit and a false charge against the one name in the
   band. That name sits in the constructing set on a read THIS declaration proves wrong for it, so clearing its
   unproven mark without also taking it out of that set hands it to the stray-construct category, whose two
   readings are a misspelled identifier and a legacy factory name the index does not carry — the population of
   Web IDL §3.7.2 "Legacy factory functions" — and neither is what happened here. Built and priced as a control
   at that same revision: FINDINGS 3 categories / 455 items became 4 / 456, against an engine already right.
   SO BOTH HALVES OF THIS PARTITION ARE LOAD-BEARING, which is the sentence the next reader actually needs. The
   refused half REMOVES the name from the audit's constructing set and does not merely un-hold it, and a name
   leaves that set only where EVERY forwarded read that contributed it is answered by a declaration refusing it
   AND no mint named it directly; anything else abstains, because a cell of two columns is a question about
   both.

   ITS `HOW ITS ABSENCE WOULD SHOW` CLAUSE HELD, and it is the clause this project rates reliable for the
   reason it held: it stated an OBSERVATION rather than a mechanism or a population. The band did carry a name
   of this declared column, and reading the declaration emptied it — at that revision BLIND SPOTS went 4
   categories / 341 items to 3 / 340 with FINDINGS unchanged at 3 / 455, the whole run diff being that row and
   its single line. It held at a scale of ONE rather than of a column, and that difference is the other two
   clauses' error rather than this one's. */
void idl_install_constructs_column(JSContext *ctx, JSValueConst target, const char *const *column,
                                   int n, size_t stride, const char *const *refuses, int n_refuses,
                                   const char *why)
{
    DCHECK(why != NULL,
           "a constructor-axis column declaration carries no reason — the reason is the sentence saying why "
           "this loop's row filter cannot move a name across the partition, and without it the declaration is "
           "an assertion of itself");
    DCHECK(column != NULL, "a constructor-axis column declaration named no column");
    DCHECK(n > 0, "a constructor-axis column declaration named an empty column — a loop that mints nothing has "
                  "no partition to state");
    DCHECK(stride >= sizeof(const char *),
           "a constructor-axis column declaration strides by less than the pointer it strides over, so it reads "
           "one row's name out of two rows' bytes");
    DCHECK(n_refuses >= 0 && (refuses != NULL) == (n_refuses > 0),
           "a constructor-axis column declaration's refusal list and its count disagree — a NULL list with a "
           "count would read names out of nothing, and a list with no count states nothing at all; a column "
           "where every name constructs passes NULL and 0");
    DCHECK(JS_IsObject(target), "a constructor-axis column declaration was made against something that is not "
                                "an object, so there is nothing the loop can have installed on");
#if APICLIENT_DEV
    {
        int i, j;

        /* THE REFUSALS ARE CHECKED BACK AGAINST THE COLUMN FIRST. A refusal for a name the column does not hold
           is a claim about a loop that never sees it, and it is the shape that rots silently: the row leaves
           the table, the exception outlives it, and the declaration goes on excusing nothing. */
        for (j = 0; j < n_refuses; j++) {
            int found = 0;
            CHECK(refuses[j] != NULL,
                  "a constructor-axis column declaration's refusal list holds a NULL where a name is");
            for (i = 0; i < n && !found; i++) {
                const char *cell;
                memcpy(&cell, (const unsigned char *)column + (size_t)i * stride, sizeof cell);
                if (cell != NULL && strcmp(cell, refuses[j]) == 0) found = 1;
            }
            DCHECKF(found,
                    "%s is declared to carry Web IDL §3.7.1's throw instead of construct steps, and the column "
                    "this declaration is about does not hold that name at all — the refusal outlived the row",
                    refuses[j]);
        }
        for (i = 0; i < n; i++) {
            const char *name;
            JSAtom a;
            int has, refused = 0;

            /* the column is a FIELD of a wider row, so it is read by stride out of the row's bytes — through
               memcpy, because a pointer read out of a byte cursor is the strict-aliasing violation that passes
               at -O0 and segfaults a directory at -O1 */
            memcpy(&name, (const unsigned char *)column + (size_t)i * stride, sizeof name);
            CHECK(name != NULL,
                  "a constructor-axis column declaration's column holds a NULL where a member name is");
            for (j = 0; j < n_refuses; j++)
                if (strcmp(name, refuses[j]) == 0) { refused = 1; break; }
            a = JS_NewAtom(ctx, name);
            CHECK(a != JS_ATOM_NULL, "a covered interface object's name could not be interned");
            has = JS_GetOwnPropertyNoUserCode(ctx, NULL, target, a);
            JS_FreeAtom(ctx, a);
            DCHECKF(has == 1,
                    "%s: this column's constructor-axis declaration is about the interface object under this "
                    "name and the target does not answer with one, so there is nothing for it to be about",
                    name);
            DCHECKF(idl_construct_minted(name) == (refused == 0),
                    "%s: the loop's row filter moved this name across Web IDL §3.7.1 Interface object's "
                    "partition — it %s reach the declared constructor mint and this declaration says it %s, so "
                    "what a page gets from `new %s()` is the opposite of what this file states about it",
                    name, refused ? "DID" : "did NOT", refused ? "does not" : "does", name);
        }
    }
#else
    (void)ctx; (void)target; (void)column; (void)n; (void)stride;
    (void)refuses; (void)n_refuses; (void)why;
#endif
}

/* THE POOL IS RELEASED IN TWO HALVES, BECAUSE THE TWO THINGS IT HOLDS HAVE DIFFERENT LIFETIMES and one call
 * could only ever get one of them right. It was one call, it ran BEFORE the frontier and before the runtime in
 * two of the three hosts, and both halves were wrong there at once:
 *
 *   the ATOMS are the RUNTIME's — JS_FreeAtom needs a live runtime, and JS_FreeRuntime's own atom walk reports
 *   one still held — so they go back while the runtime lives;
 *
 *   the BLOCKS are the RUNTIME's CREDITOR. Each holds the JSTrampStepDef that JS_RegisterStepDef BORROWED
 *   ("must outlive the runtime — static data, as the engine's own are"): every live machine names it through
 *   `hdr.def`, tramp_step_state_free_1 reads `def->fini` and `def->visit` through it to tear the machine down,
 *   and JS_FreeRuntime's [stepleak] census reads `def->steps` and `def->algorithm` to name each machine nobody
 *   finished. Freeing the blocks first is therefore a use-after-free of the runtime's own table, and it was
 *   reached the moment the smoke fixture ended with a real parked residue: a flow suspended inside an IDL
 *   member was released by flow_registry_free with the pool already gone, `idl_args_result` ran through the
 *   freed definition, and the ONLY thing that said so was the range assert at its first line finding g_n == 0.
 *   The three hosts disagreed about the order — the WPT runner had solver_agent_free FIRST and was correct by
 *   accident of position — which is exactly how a hand-copied teardown hides a contract violation.
 *
 * The ORDER between them is not prose either: the atom half asserts that no machine is live, so a host that
 * releases the pool with a flow still parked inside a member aborts AT THE RELEASE naming that, and the block
 * half asserts the atom half has run. */
void idl_args_free(JSContext *ctx)
{
    int i, k;

    /* NO MACHINE MAY BE LIVE WHEN THIS POOL STARTS GOING BACK. Every live step state — an IDL member's or any
       other — names a definition this pool may own and reads it at its teardown, so "the frontier is gone"
       (flow_registry_free asserts the same count for the same reason) is the precondition for touching the
       pool at all, and it is the ONE ordering statement a host has to get right. It is asked of the runtime the
       POOL's definitions were registered with rather than of the caller's realm: a host that declared no member
       has no definition anyone can be resting against, and it may not have a realm either. */
    DCHECK(g_rt == NULL || JS_StepMachineCount(g_rt) == 0,
           "the IDL member pool was released with STEP MACHINES still live — a flow parked inside an IDL member "
           "reads this pool at its teardown (its definition through hdr.def, its member through hdr.arg), so the "
           "pool must go back AFTER the frontier that holds those flows: release solver_agent_free first");
    for (i = 0; i < g_n; i++) {
        for (k = 0; k < idl_member(i)->dict_n; k++)
            JS_FreeAtom(ctx, idl_member(i)->dict_atoms[k]);
        free(idl_member(i)->dict_atoms);
        idl_member(i)->dict_atoms = NULL;
        idl_member(i)->dict_n = 0;
    }
    /* And the NESTED dictionaries' names, interned once per declaration rather than once per member — the same
       runtime-lifetime atoms, released with the runtime. */
    for (i = 0; i < g_ndicts; i++) {
        for (k = 0; k < g_dicts[i].d->n; k++)
            JS_FreeAtom(ctx, g_dicts[i].atoms[k]);
        free(g_dicts[i].atoms);
    }
    free(g_dicts);
    g_dicts = NULL;
    g_ndicts = 0;
    /* And §3.3.10 [PutForwards]'s two names per carrier, interned at the declaration for the same reason the
       dictionary members' are — a keyed request holds its atom across a suspension — and therefore given back
       here, with a runtime still to give them back to. */
    for (i = 0; i < g_pf_n; i++) {
        JS_FreeAtom(ctx, g_pf[i].attr);
        JS_FreeAtom(ctx, g_pf[i].forward);
    }
    free(g_pf);
    g_pf = NULL;
    g_pf_n = 0;
    if (g_atom_prototype != JS_ATOM_NULL) JS_FreeAtom(ctx, g_atom_prototype);
    g_atom_prototype = JS_ATOM_NULL;
    /* AND THE RUNTIME IS DONE WITH THIS POOL, which is the statement the block half rests on. */
    g_rt = NULL;
}

/* THE BLOCKS, AFTER JS_FreeRuntime — see above, and idl_async_iter_free, which is released beside this one for
   exactly the same reason. The member records and their definitions go together because they are allocated
   together and indexed identically. */
void idl_args_pool_free(void)
{
    int i;

    DCHECK(g_rt == NULL,
           "the IDL member pool's BLOCKS were released before its atoms were — the atom release is what states "
           "the runtime is done with this pool, and each block holds a JSTrampStepDef the runtime borrowed and "
           "requires to outlive it");
    for (i = 0; i < g_n; i++) {
        DCHECK(idl_member(i)->dict_atoms == NULL,
               "an IDL member still holds interned dictionary names at the pool's block release — the atoms are "
               "the runtime's half and there is no runtime left to give them back to");
        /* The declared type list, copied at the declaration and owned for the runtime's life — the third thing
           this pool allocates per member, and it is freed here beside the other two. */
        free(idl_member(i)->types);
        idl_member(i)->types = NULL;
        /* §3.6 steps 15.4.1 and 16.1's declared defaults — the strings themselves are the declaring
           component's statics;
           the array naming them is this pool's, allocated by the first default a member declared. */
        free(idl_member(i)->arg_dflts);
        idl_member(i)->arg_dflts = NULL;
        /* §3.2.26 step 1's declared T's — the array is this pool's, allocated by the first position a member
           stated one at, and it holds nothing but the enumerator and two flags. */
        free(idl_member(i)->arg_views);
        idl_member(i)->arg_views = NULL;
        /* §3.2.15's per-position `I` — the predicates and the identifiers are the declaring component's, and
           the array naming them is this pool's, allocated by the first position a member stated one at. */
        free(idl_member(i)->arg_ifaces);
        idl_member(i)->arg_ifaces = NULL;
        /* §3.2.18's per-position value lists — the lists themselves are the declaring component's statics, and
           the array naming them is this pool's, allocated by the first position a member stated one at. */
        free(idl_member(i)->arg_enums);
        idl_member(i)->arg_enums = NULL;
        /* The joined stage labels — the strings themselves are statics belonging to the member and to this
           file; the array that names them is this pool's, and it is part of the BORROWED definition. */
        free((void *)idl_member(i)->steps);
        idl_member(i)->steps = NULL;
    }
    for (i = 0; i < g_nchunks; i++)
        free(g_chunks[i]);
    free(g_chunks);
    g_chunks = NULL;
    g_nchunks = 0;
    g_n = 0;
    /* THE STEP-ID MAP, which no release had ever named. It is malloc'd and holds no JSValue, so it was
       invisible to both of JS_FreeRuntime's censuses and visible only to LeakSanitizer — and a next agent in
       this process would have read the previous one's member indices out of it. */
    free(g_step2mem);
    g_step2mem = NULL;
    g_step2mem_cap = 0;
    /* AND §3.7.6's GLOBAL ATTRIBUTE TABLE, for the same reason: it is malloc'd, holds no JSValue and no atom,
       and its entries name a previous agent's members. It goes back HERE rather than with the atoms above,
       because the function objects that carry indices into it are the realms', released with the runtime. */
    free(g_gattr);
    g_gattr = NULL;
    g_gattr_n = g_gattr_cap = 0;
    /* AND §3.4.2's [LegacyLenientSetter] TABLE, which is the same kind of table for the same reason — malloc'd,
       holding no JSValue and no atom, indexed by the `magic` of function objects the realms own. Released
       through its own entry rather than by touching the statics from here, so the one file that owns the table
       owns its lifetime. */
    idl_lenient_setters_free();
    /* AND §3.7.3's [Replaceable] TARGET TABLE, which is the same kind of table for the same reason and goes
       back through its own entry for the same one. */
    idl_replaceable_targets_free();
    /* AND §3.7.6's RECEIVER-STATING ATTRIBUTE TABLE, which is the same kind of table for the same reason and
       goes back through its own entry for the same one. */
    idl_this_getters_free();
#if APICLIENT_DEV
    /* AND THE §3.7.1 CONSTRUCTOR-MINT RECORD, which is the same kind of table again — malloc'd, holding no
       JSValue and no atom, and its entries naming a previous agent's identifiers. The strings are COPIES this
       file made (see idl_note_construct_mint), so they go back with it. */
    {
        int m;
        for (m = 0; m < g_ctor_minted_n; m++) free(g_ctor_minted[m]);
    }
    free(g_ctor_minted);
    g_ctor_minted = NULL;
    g_ctor_minted_n = g_ctor_minted_cap = 0;
#endif
    g_sealed = false;
    g_sealed_at = 0;
}
