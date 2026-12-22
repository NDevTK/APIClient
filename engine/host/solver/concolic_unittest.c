#include "solver/concolic.h"

#include "check.h"
#include "solver/witness_set.h"
#include "solver/assumption_log.h"
#include "test_forced_selftest.h"

/* ─── A PIN IS A VALUE AND NOT ITS SPELLING ────────────────────────────────────────────────────────────────
 * §Solver-half's CONCRETIZE-ON-PIN: "once `x==='admin'` pins the value, a later READ of that source returns
 * the pinned bytes, so a later branch on it is decided by RUNNING the real predicate on a real string and
 * does not fork at all". The argument holds exactly while the pinned bytes ARE the value, and a pin token is
 * §7.1.19 ToString ( arg ) of the operand the page wrote — which flattens `undefined`, `null`, `0` and
 * `false` onto text that is ALSO a legal String operand. The store's read-back therefore had to be told what
 * the bytes spell, and until it was, every one of those pinned as a string.
 *
 * THIS FIXTURE ASKS THE QUESTION THAT DISTINGUISHES A VALUE FROM ITS DISPLAY, which is why it tests §7.1.2
 * ToBoolean and the type rather than the characters: `undefined` is FALSY and the nine-character string
 * "undefined" is TRUTHY, so a flow that took the true arm of `x === undefined` and then wrote `if (x)` used
 * to take the arm its own gate had just disproved — not a missing narrowing (which forks and explores both
 * worlds) but a decided arm nothing can contradict. `0` is the same shape one type over.
 *
 * IT DRIVES `concolic_new` BECAUSE THAT IS THE READ-BACK A SOURCE GOES THROUGH — the same entry every
 * declared source's per-read mint reaches, so what this asserts is the production path and not a helper. */
static void pin_kind_selftest(JSContext *ctx)
{
    JSValue v;

    /* THE UNDEFINED PIN. `x === undefined` on its true arm determines the value: §7.2.14 IsStrictlyEqual
       ( x, y ) step 1 returns false unless SameType, and its last step returns SameValueNonNumber, so the arm
       is reachable only where the operand IS undefined. A pin, not an invention. */
    concolic_pin_store("{pinkind.u}", "{pinkind.u}", CONCOLIC_LIT_UNDEFINED, "undefined", JS_CONCOLIC_EQ_STRICT);
    v = concolic_new(ctx, "{pinkind.u}", "{pinkind.u}", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    CHECK(JS_IsUndefined(v),
          "a source pinned to `undefined` read back as something else — the pin store spells its value with "
          "§7.1.19 ToString, so a read that answers the SPELLING hands the interpreter the nine-character "
          "string, which §7.1.2 ToBoolean calls true where the flow proved the value false");
    CHECK(!JS_ToBool(ctx, v),
          "a source pinned to `undefined` read back TRUTHY — every later `if (x)` on this flow then takes the "
          "arm its own equality gate disproved, and no later observation can contradict it");
    JS_FreeValue(ctx, v);
    concolic_clear_pins();

    /* THE NUMERIC PIN, whose read-back is §7.1.4 ToNumber over the spelling — the engine's own inverse of the
       §7.1.19 ToString that produced it, rather than a parser this file rolled. `0` is the number a bundle
       actually gates on, and it is the one whose spelling is truthy. */
    concolic_pin_store("{pinkind.n}", "{pinkind.n}", CONCOLIC_LIT_NUMBER, "0", JS_CONCOLIC_EQ_STRICT);
    v = concolic_new(ctx, "{pinkind.n}", "{pinkind.n}", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    CHECK(JS_IsNumber(v) && !JS_ToBool(ctx, v),
          "a source pinned to the number 0 read back as the one-character STRING \"0\" — `typeof` answers "
          "\"string\", `if (x)` answers true, and `x + 1` composes \"01\" rather than computing 1, so every "
          "@H value this flow goes on to build out of the source is text the run never computed");
    JS_FreeValue(ctx, v);
    concolic_clear_pins();

    /* AND THE STRING PIN IS UNCHANGED, asserted in the same breath because a fix that had broken it would
       have deleted the ordinary case this mechanism exists for. */
    concolic_pin_store("{pinkind.s}", "{pinkind.s}", CONCOLIC_LIT_STRING, "admin", JS_CONCOLIC_EQ_STRICT);
    v = concolic_new(ctx, "{pinkind.s}", "{pinkind.s}", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    {
        const char *s = JS_ToCString(ctx, v);
        CHECK(JS_IsString(v) && s && !strcmp(s, "admin"),
              "a source pinned to a string no longer reads back as that string — this is the case "
              "§Solver-half names by name, and a typed read-back that lost it would have traded one wrong "
              "answer for another");
        if (s) JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, v);
    concolic_clear_pins();

    /* A KIND THE STORE MAY NOT HOLD RECORDS NOTHING, WHICH IS SOUND AND IS NOT A SILENT DEFAULT — see
       concolic.h's named residual. A refused pin leaves the source unpinned, so its next gate FORKS and both
       worlds are explored; what must never happen is an entry whose read-back cannot state a value. */
    concolic_pin_store("{pinkind.g}", "{pinkind.g}", CONCOLIC_LIT_BIGINT, "5", JS_CONCOLIC_EQ_STRICT);
    v = concolic_new(ctx, "{pinkind.g}", "{pinkind.g}", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    CHECK(concolic_is(v),
          "a BigInt pin was recorded after all — the store accepts only what its read-back can mint back as a "
          "value, and an entry it cannot mint answers with a type the page never compared against");
    JS_FreeValue(ctx, v);
    concolic_clear_pins();
}

TF_SELFTEST_CTX(pin_kind_selftest);

/* ─── A witness states each pinned source once, at its nearest copy, and shares what is frozen ────────────────────────────
 * concolic_witness_set covers the head and every frozen segment. A pin re-taken after a freeze is copied up into
 * the head, so the segment's older value for the same source is replaced; a second witness over the same frozen
 * segment adds only the head's entries and holds the segment's by reference. */
static void pins_each_selftest(void)
{
    void *frozen;
    long v1, v2;
    WitSet *w1, *w2;
    const WitEntry **e;
    int n;

    concolic_clear_pins();
    concolic_pin_store("{pinseach.a}", "{pinseach.a}", CONCOLIC_LIT_STRING, "one", JS_CONCOLIC_EQ_STRICT);
    concolic_pin_store("{pinseach.b}", "{pinseach.b}", CONCOLIC_LIT_STRING, "two", JS_CONCOLIC_EQ_STRICT);
    frozen = concolic_pins_suspend();   /* the head becomes a frozen segment the flow keeps standing on */
    concolic_pin_store("{pinseach.a}", "{pinseach.a}", CONCOLIC_LIT_STRING, "uno", JS_CONCOLIC_EQ_STRICT);
    concolic_pin_store("{pinseach.c}", "{pinseach.c}", CONCOLIC_LIT_STRING, "three", JS_CONCOLIC_EQ_STRICT);
    w1 = concolic_witness_set(&v1);
    w2 = concolic_witness_set(&v2);
    e = wit_set_sorted(w1, &n);
    CHECK(n == 3 && e && e[0]->what == WIT_PIN && !strcmp(e[0]->subject, "{pinseach.a}") &&
          !strcmp(e[1]->subject, "{pinseach.b}") && !strcmp(e[2]->subject, "{pinseach.c}"),
          "the witness did not state each pinned source exactly once across a frozen segment");
    CHECK(!strcmp(e[0]->value, "uno"), "the witness stated a source with the value a nearer copy shadows");
    CHECK(v1 == 4 && v2 == 2 && wit_set_equal(w1, w2),
          "a second witness over the same frozen segment re-added the segment's entries or stated other ones");
    /* In the assumption log each is one path's chain: a, b, the nearer a, c. */
    CHECK(wit_set_log(w1) == wit_set_log(w2), "two witnesses of one path are two sets of the assumption log");
    {
        static const char *const from_tip[] = { "three", "uno", "two", "one" };
        int at = wit_set_log(w1), k = 0;

        for (; at; at = assumption_log_set(at).from, k++)
            CHECK(k < 4 && !strcmp(assumption_log_fact(assumption_log_set(at).fact)->value, from_tip[k]),
                  "a witness's chain does not hold its path's pins in the order it took them");
        CHECK(k == 4, "a witness's chain lost a pin of its path");
    }
    free(e);
    wit_set_unref(w1);
    wit_set_unref(w2);
    concolic_clear_pins();
    concolic_pins_blob_free(frozen);
}

TF_SELFTEST(pins_each_selftest);

/* ─── A LOOSE EQUALITY BOUNDS THE OPERAND AND DOES NOT DETERMINE IT ────────────────────────────────────────
 * The fixture above asks whether a pinned source reads back as the VALUE rather than as its spelling. This
 * one asks the question one level before that: whether the arm was entitled to pin at all.
 *
 * §7.2.14 IsStrictlyEqual ( x, y ) step 1 is "If SameType(x, y) is false, return false", so a `===` that HELD
 * is reachable only where the operand IS the token — a determination, and §Solver-half's CONCRETIZE-ON-PIN
 * rests on exactly that. §7.2.13 IsLooselyEqual ( x, y ) coerces instead, and its holding arm leaves a SET:
 * step 2 is "If x is null and y is undefined, return true" and step 3 its converse, so `x == undefined` holds
 * for BOTH of two values; step 6 admits a numeric String against a Number token, steps 9 and 10 a Boolean
 * through ToNumber, steps 7 and 13 a BigInt, and step 12 — "If x is an Object and y is either a String, a
 * Number, a BigInt, or a Symbol, return ! IsLooselyEqual(? ToPrimitive(x), y)" — an Object against every
 * token kind there is, by running the page's own valueOf. There is no spellable kind whose loose holding arm
 * is a singleton.
 *
 * SO A LOOSE PIN PICKS A WITNESS, AND CONCRETIZE-ON-PIN SPENDS IT. §@H's line is "whether a VALUE was
 * determined, never whether a constraint was", and choosing `undefined` out of {undefined, null} is the same
 * fabrication as inventing 6 for `x > 5` — with the difference that a pinned source reads back as the pinned
 * value, so the witness does not merely reach the report: every LATER branch over that source is decided from
 * it and the sibling world the run never contradicted is deleted. An absent pin forks and explores both.
 *
 * IT DRIVES `concolic_new` FOR pin_kind_selftest's REASON — that is the read-back a declared source's own
 * per-read mint goes through, so what this asserts is the production path and not a helper. A refused pin
 * leaves a CONCOLIC standing there, which is the observable: the next gate over it forks. */
static void pin_algo_selftest(JSContext *ctx)
{
    JSValue v;

    /* THE LOOSE ARM DETERMINES NOTHING. `x == undefined` on its true arm leaves the operand in
       {undefined, null} by §7.2.13 steps 2 and 3 alone, before step 12's objects are counted. */
    concolic_pin_store("{pinalgo.u}", "{pinalgo.u}", CONCOLIC_LIT_UNDEFINED, "undefined", JS_CONCOLIC_EQ_LOOSE);
    v = concolic_new(ctx, "{pinalgo.u}", "{pinalgo.u}", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    CHECK(concolic_is(v),
          "the true arm of `x == undefined` concretized the source — §7.2.13 step 3 makes that arm reachable "
          "with the operand `null`, so the store has recorded one of two worlds as the value and every later "
          "branch over this source now decides out of a witness nothing observed");
    JS_FreeValue(ctx, v);
    concolic_clear_pins();

    /* …AND A NUMERIC TOKEN IS THE SAME, which is worth its own case because it is the one whose set is
       INFINITE rather than two-membered: §7.2.13 step 6 sends a String operand through ToNumber, so
       `x == 0` holds for "0", "0.0", "0x0", " 0 " and the empty string, and step 9 adds `false`. */
    concolic_pin_store("{pinalgo.n}", "{pinalgo.n}", CONCOLIC_LIT_NUMBER, "0", JS_CONCOLIC_EQ_LOOSE);
    v = concolic_new(ctx, "{pinalgo.n}", "{pinalgo.n}", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    CHECK(concolic_is(v),
          "the true arm of `x == 0` concretized the source to the number 0 — §7.2.13 step 6 makes that arm "
          "reachable for every String whose ToNumber is 0 and step 9 for `false`, so this pins one member of "
          "an unbounded set and reports it as a value the run computed");
    JS_FreeValue(ctx, v);
    concolic_clear_pins();

    /* AND THE STRICT ARM STILL PINS, asserted in the same breath because the failure this fixture guards
       against is not only the loose pin — it is also the over-correction that refuses `==` and `===` alike.
       §7.2.14 step 1 makes the strict arm a real determination and §Solver-half's CONCRETIZE-ON-PIN is built
       on it, so a diff that bought soundness by deleting it would have traded one defect for a larger one. */
    concolic_pin_store("{pinalgo.s}", "{pinalgo.s}", CONCOLIC_LIT_UNDEFINED, "undefined", JS_CONCOLIC_EQ_STRICT);
    v = concolic_new(ctx, "{pinalgo.s}", "{pinalgo.s}", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    CHECK(JS_IsUndefined(v),
          "the true arm of `x === undefined` stopped concretizing the source — §7.2.14 step 1 returns false "
          "unless SameType, so that arm IS a determination, and refusing it deletes the mechanism "
          "§Solver-half names by name rather than the unsound half of it");
    JS_FreeValue(ctx, v);
    concolic_clear_pins();
}

TF_SELFTEST_CTX(pin_algo_selftest);

/* ─── …AND THE SET IT LEAVES IS A NARROWING THIS FLOW OBSERVED ─────────────────────────────────────────────
 * The fixture above asserts that a loose equality's holding arm records NO VALUE. That is only half a
 * mechanism: §@H says a shape states PROVENANCE and DOMAIN and that "the failure is asymmetric — a shape
 * carrying provenance alone renders an UNCONSTRAINED parameter and a range-gated one with identical bytes,
 * so its silence about the gate is read as the positive statement 'anything goes'". So the arm that may not
 * PIN must still FILE, and this fixture is the statement that it does.
 *
 * ITS THREE ASSERTIONS ARE THE THREE WAYS THIS DIFF CAN BE WRONG, and each names one:
 *   (1) THE FACT IS RECORDED. A loose equality that held is readable back under the hole the emission looks
 *       a domain up by. Falsified by `concolic_looseeq_read` answering 0 after a filing — the residual's own
 *       "how its absence would show", which was the whole defect.
 *   (2) THE KIND IS PART OF THE FACT. §7.1.19 ToString ( arg ) flattens `undefined` onto text a String
 *       operand can also spell, so `x == undefined` and `x == "undefined"` are TWO gates: §7.2.13
 *       IsLooselyEqual ( x, y ) steps 2 and 3 make the first hold for null, and neither step admits the
 *       nine-character string. Falsified by a store that deduped them into one row — the pin's own
 *       spelling-versus-value defect, arriving one recorder over.
 *   (3) THE HOLE IS NOT THE EXCLUSION'S. `!= "admin"` and `== "admin"` are the SAME operand under the SAME
 *       operator on OPPOSITE arms, so a shared key would state that one value both is and is not the token.
 *       Falsified by either read seeing the other's row.
 * AND THE OVER-CORRECTION IS ASSERTED IN THE SAME BREATH, because it is the other failure: a STRICT equality
 * must record NOTHING here — its holding arm determined a value and `concolic_pin` is where that goes, so a
 * recorder that also filed strict gates would report `== "admin"` as a domain on a parameter whose value the
 * run had actually determined, which is a weaker claim rendered beside a stronger one.
 *
 * IT DRIVES THE STORE DIRECTLY rather than through decide.c, for pin_kind_selftest's reason inverted: what is
 * under test here is the RECORD and its keying, and a fixture that reached it through a branch would be
 * asserting the branch as well and could not tell which of the two had failed. The arm-selection half is
 * decide.c's `eq_holds`/`eq_fails` pair, which its own DCHECK states. */
static void looseeq_selftest(void)
{
    const ConcolicLooseEq *rows;
    const char *const *ex;
    int n = -1;
    /* Each row is keyed by a value's identity; these are the identities concolic_new composes for a read of a
       source of that name (`s` over it). */
    const char *const LEQ_N = "1:s5:leq.n", *const LEQ_U = "1:s5:leq.u", *const LEQ_ABSENT = "1:s10:leq.absent",
                      *const LEQ_S = "1:s5:leq.s";

    /* (1) THE FACT IS RECORDED, AND ITS TWO HALVES COME BACK TOGETHER. */
    concolic_looseeq(LEQ_N, CONCOLIC_LIT_NUMBER, "0");
    rows = concolic_looseeq_read(LEQ_N, &n);
    CHECK(rows && n == 1 && rows[0].kind == (signed char)CONCOLIC_LIT_NUMBER && !strcmp(rows[0].tok, "0"),
          "a loose equality that HELD was not readable back under its own hole — this is the whole of the "
          "defect: `concolic_pin` refuses the value for §7.2.13's arm and is right to, and if nothing files "
          "the narrowing then the true arm of `x == 0` emits its parameter with the same bytes as a "
          "parameter nothing ever tested, while the sibling flow's exclusion carries the same gate's other "
          "arm — two arms of one observation disagreeing about whether a gate was seen at all");

    /* AN EXACT REPEAT IS ONE FACT. A bundle tests the same flag over and over, and a set that grew per
       sighting would render one gate as several. */
    concolic_looseeq(LEQ_N, CONCOLIC_LIT_NUMBER, "0");
    rows = concolic_looseeq_read(LEQ_N, &n);
    CHECK(rows && n == 1,
          "the same loose equality recorded twice became two rows — within one flow these CONJOIN, so a "
          "repeat of one gate is one fact and a report listing it twice states a narrowing the run made once");

    /* (2) THE KIND IS PART OF THE FACT. `x == undefined` admits null by §7.2.13 step 3; `x == "undefined"`
       admits neither undefined nor null, because step 1 hands two Strings to §7.2.14 IsStrictlyEqual. Two
       gates, and §7.1.19 ToString gives them one spelling — so a store keyed on the spelling alone would
       report one and mean the other. */
    concolic_looseeq(LEQ_U, CONCOLIC_LIT_UNDEFINED, "undefined");
    concolic_looseeq(LEQ_U, CONCOLIC_LIT_STRING, "undefined");
    rows = concolic_looseeq_read(LEQ_U, &n);
    CHECK(rows && n == 2,
          "`x == undefined` and `x == \"undefined\"` deduped into one row — their §7.2.13 holding sets have "
          "nothing in common (steps 2 and 3 admit null for the first; step 1 sends two Strings straight to "
          "§7.2.14 for the second), so one row states one of them and a reviewer sends the other");
    CHECK(rows[0].kind != rows[1].kind,
          "two loose-equality rows over one hole came back with one kind — the kind is what the report "
          "prints beside the operand, so two rows that agree on it are two claims a reviewer cannot tell "
          "apart and one of the two gates is unrepresented");

    /* (3) THE HOLE IS NOT THE EXCLUSION'S. These are the two ARMS of one gate, and a shared key would state
       that the value both is and is not the token — the one collision this recorder's own tag exists for. */
    concolic_exclude(LEQ_N, "0");
    rows = concolic_looseeq_read(LEQ_N, &n);
    CHECK(rows && n == 1,
          "an exclusion recorded over one hole appeared in that hole's LOOSE-EQUALITY set — `!= 0` and "
          "`== 0` are the same operand under the same operator on opposite arms, so one key for both would "
          "publish a domain saying the value both is and is not the token");
    ex = concolic_excluded(LEQ_N, &n);
    CHECK(ex && n == 1 && !strcmp(ex[0], "0"),
          "a loose equality recorded over one hole displaced that hole's EXCLUSION set — the two arms of "
          "one gate are two facts, and a recorder that overwrote the other would delete the arm this tool "
          "exists to explore");

    /* A HOLE NOTHING TESTED ANSWERS ZERO, WHICH IS A POSITIVE STATEMENT AND NOT A HOLE — the same reading
       `concolic_excluded`'s zero has, asserted so a consumer's absence-is-the-statement rule stands on a
       producer that means it. */
    n = -1;
    rows = concolic_looseeq_read(LEQ_ABSENT, &n);
    CHECK(rows == NULL && n == 0,
          "a hole no loose equality was ever recorded against answered with rows or with an unset count — "
          "the emission omits the key entirely on a zero and a consumer reads that omission as 'this run "
          "proved nothing here', so a count left unwritten would publish whatever the caller's stack held");

    /* AND THE OVER-CORRECTION: A STRICT EQUALITY MUST STILL PIN AND MUST FILE NOTHING HERE. `concolic_pin`
       is where §7.2.14's determination goes, and a domain row beside it would state the weaker claim next
       to the stronger one. The pin is asserted through the store it writes, which is the principal pin's twin
       one key over — the value itself is pin_kind_selftest's subject and is not re-asserted here. */
    concolic_pin_store("leq.s", "leq.s", CONCOLIC_LIT_STRING, "admin", JS_CONCOLIC_EQ_STRICT);
    n = -1;
    rows = concolic_looseeq_read(LEQ_S, &n);
    CHECK(rows == NULL && n == 0,
          "a STRICT equality's holding arm filed a loose-equality domain — §7.2.14 IsStrictlyEqual ( x, y ) "
          "step 1 makes that arm a DETERMINATION, so the value belongs in the pin and a domain row beside it "
          "reports `== \"admin\"` as a constraint on a parameter whose value this run actually computed");

    concolic_clear_pins();
}

TF_SELFTEST(looseeq_selftest);

/* A pin names the value the page compared, and never a source that value was derived from. Driven through the
 * interpreter's own hooks (`+`, `*`, `===`) and decide.c's entry, concolic_pin, so what this asserts is the
 * production path: `t === 'dark'` pins `t` (the positive control), while `'x-' + t === 'x-dark'` and
 * `x * 2 === 10` pin nothing and leave `t` and `x` reading their own examples. */
static JSValue pin_subject_eq(JSContext *ctx, JSValue subject, JSValue tok)
{
    JSValue sp[2];

    sp[0] = subject;
    sp[1] = tok;
    concolic_cmp_hook(ctx, sp + 2, 0, JS_CONCOLIC_EQ_STRICT);
    return sp[0];
}

static void pin_subject_example_is(JSContext *ctx, JSValueConst v, const char *want, const char *what)
{
    JSValue ex = concolic_example(ctx, v);
    const char *s = JS_ToCString(ctx, ex);

    CHECK(s && !strcmp(s, want), what);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, ex);
}

static void pin_subject_selftest(JSContext *ctx)
{
    JSValue t, d, cmp, v, sp[2];

    /* POSITIVE: the subject IS the source, so the source is pinned and its next read is the token. */
    t = concolic_new(ctx, "{pinsubj.t}", "pinsubj.t", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_STRING, JS_NewString(ctx, "light"));
    cmp = pin_subject_eq(ctx, t, JS_NewString(ctx, "dark"));
    CHECK(concolic_pin(cmp) == 1, "`t === 'dark'` holding determined nothing about `t`");
    JS_FreeValue(ctx, cmp);
    v = concolic_new(ctx, "{pinsubj.t}", "pinsubj.t", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_STRING, JS_NewString(ctx, "light"));
    {
        const char *s = JS_ToCString(ctx, v);

        CHECK(!concolic_is(v) && s && !strcmp(s, "dark"),
              "a source this flow pinned by `t === 'dark'` did not read back as the token");
        JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, v);
    concolic_clear_pins();

    /* NEGATIVE: a concatenation is compared, so nothing about `t` itself was determined. */
    t = concolic_new(ctx, "{pinsubj.t}", "pinsubj.t", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_STRING, JS_NewString(ctx, "light"));
    sp[0] = JS_NewString(ctx, "x-");
    sp[1] = t;
    CHECK(!concolic_add_hook(ctx, sp + 2, JS_CONCOLIC_ADD_PLUS), "`'x-' + t` threw over a two-unit bound");
    d = sp[0];
    cmp = pin_subject_eq(ctx, JS_DupValue(ctx, d), JS_NewString(ctx, "x-dark"));
    CHECK(concolic_pin(cmp) == 0, "`'x-' + t === 'x-dark'` wrote a pin, and the only key it has is `t`'s");
    JS_FreeValue(ctx, cmp);
    JS_FreeValue(ctx, d);
    v = concolic_new(ctx, "{pinsubj.t}", "pinsubj.t", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_STRING, JS_NewString(ctx, "light"));
    CHECK(concolic_is(v), "`'x-' + t === 'x-dark'` pinned `t` itself — the token is the concatenation's");
    pin_subject_example_is(ctx, v, "light", "`t` lost its own example to a pin about `'x-' + t`");
    JS_FreeValue(ctx, v);
    concolic_clear_pins();

    /* NEGATIVE, ARITHMETIC: `x * 2 === 10` leaves `x` its example. */
    t = concolic_new(ctx, "{pinsubj.x}", "pinsubj.x", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_NUMBER, JS_NewInt32(ctx, 5));
    sp[0] = t;
    sp[1] = JS_NewInt32(ctx, 2);
    concolic_arith_hook(ctx, sp + 2, JS_CARITH_MUL, 2);
    cmp = pin_subject_eq(ctx, sp[0], JS_NewInt32(ctx, 10));
    CHECK(concolic_pin(cmp) == 0, "`x * 2 === 10` wrote a pin, and the only key it has is `x`'s");
    JS_FreeValue(ctx, cmp);
    v = concolic_new(ctx, "{pinsubj.x}", "pinsubj.x", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_NUMBER, JS_NewInt32(ctx, 5));
    CHECK(concolic_is(v), "`x * 2 === 10` pinned `x` itself — the token is the product's");
    pin_subject_example_is(ctx, v, "5", "`x` lost its own example to a pin about `x * 2`");
    JS_FreeValue(ctx, v);
    concolic_clear_pins();
}

TF_SELFTEST_CTX(pin_subject_selftest);

/* JS_STRING_LEN_MAX over the concolic `+`: where the operands' length bounds sum past it, every world throws the
 * RangeError. `t` holds no example, so the doublings allocate nothing: `t + "a"` bounds 1 unit, the 28th doubling
 * 2^28, which mints (the negative control), and the 29th 2^29, the first past 2^29 - 24, which throws. */
static void string_limit_concat_selftest(JSContext *ctx)
{
    JSValue s, sp[2], e, name, msg;
    const char *n, *m;
    int i;

    s = concolic_new(ctx, "{strlim.t}", "strlim.t", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_STRING, JS_UNDEFINED);
    sp[0] = s;
    sp[1] = JS_NewString(ctx, "a");
    CHECK(!concolic_add_hook(ctx, sp + 2, JS_CONCOLIC_ADD_PLUS), "`t + 'a'` threw over a one-unit bound");
    s = sp[0];
    for (i = 1; i <= 29; i++) {
        sp[0] = JS_DupValue(ctx, s);
        sp[1] = s;
        if (concolic_add_hook(ctx, sp + 2, JS_CONCOLIC_ADD_PLUS)) break;
        s = sp[0];
    }
    CHECKF(i == 29, "the concolic `+` threw at doubling %d (30: never), where the length bound first passes "
                    "2^29 - 24 at the 29th", i);
    CHECK(JS_IsUndefined(sp[0]) && JS_IsUndefined(sp[1]), "a concatenation that threw left an operand slot set");
    /* The name and message are read as data properties: JS_ToCString over the Error object would run its
       toString, which a byte consumer refuses. */
    e = JS_GetException(ctx);
    name = JS_GetPropertyStr(ctx, e, "name");
    msg = JS_GetPropertyStr(ctx, e, "message");
    n = JS_IsString(name) ? JS_ToCString(ctx, name) : NULL;
    m = JS_IsString(msg) ? JS_ToCString(ctx, msg) : NULL;
    CHECKF(JS_IsError(e) && n && !strcmp(n, "RangeError") && m && !strcmp(m, "Invalid string length"),
           "the concatenation past the limit threw `%s: %s`, not Chromium's RangeError", n ? n : "(no name)",
           m ? m : "(no message)");
    JS_FreeCString(ctx, n);
    JS_FreeCString(ctx, m);
    JS_FreeValue(ctx, name);
    JS_FreeValue(ctx, msg);
    JS_FreeValue(ctx, e);
}

TF_SELFTEST_CTX(string_limit_concat_selftest);

/* A nameless value's reason reaches what is read off it: `new URL(x).origin`'s receiver is a derivation over an
 * operand with no creation ordinal, and its member and a call of it state that operand's reason, never UNNOTED.
 * The object below is made with no page frame, so it has no creation ordinal. concolic_ident_c is not asked of
 * the derivation before the read: it notes the reason itself, which would stand in for the read's own carry. */
static void nameless_carry_selftest(JSContext *ctx)
{
    JSValue x, o, d, m;
    JSValueConst ops[2];
    const char *tag = NULL;

    x = concolic_new(ctx, "{nameless.x}", "nameless.x", CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_STRING,
                     JS_NewString(ctx, "a"));
    o = JS_NewObject(ctx);
    CHECK(!JS_IsException(o), "the nameless-carry self-test could not make its object");
    ops[0] = o;
    ops[1] = x;
    d = concolic_new_derived(ctx, "nameless", ops, 2, JS_UNDEFINED);
    CHECKF(concolic_is(d) && concolic_nameless(d, &tag) == CONCOLIC_NAMELESS_NO_ORDINAL,
           "a derivation over an object with no creation ordinal states reason %d, not NO_ORDINAL",
           concolic_is(d) ? (int)concolic_nameless(d, &tag) : -1);
    m = JS_GetPropertyStr(ctx, d, "origin");
    CHECKF(concolic_is(m) && concolic_nameless(m, &tag) == CONCOLIC_NAMELESS_NO_ORDINAL,
           "a member read off a derivation whose reason is NO_ORDINAL states reason %d: the read composed its "
           "identity from the parent's field and did not carry the parent's reason to its mint",
           concolic_is(m) ? (int)concolic_nameless(m, &tag) : -1);
    JS_FreeValue(ctx, m);
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, o);
    JS_FreeValue(ctx, x);
}

TF_SELFTEST_CTX(nameless_carry_selftest);
