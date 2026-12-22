#include "test_forced_rows.h"

/* The rows of the `forms` document. */
static void probes_forms(const char *js, Probe *tab, int *n) {
    /* ─── WEB IDL §3.7.2's THREE FACTORIES AND §3.6's "missing", AS ELEVEN ROWS ──────────────────────────────
     *
     * ONE ADDRESS PER ALGORITHM, so a 0 names a spec section, and the record's own `v` names the CLAUSE. Every
     * one of these is a fold of exactly the two questions this table keeps apart everywhere else: is there a
     * record at all (the SCHEDULE, which says nothing about the engine), and does that record's `v` carry the
     * statement's success token.
     * THE THIRD READING IS IN THE VALUE AND NOT IN A ROW, which is the one design choice here worth stating.
     * `absent` — the `typeof` guard having refused — must never read as the same 0 as a wrong answer, and it
     * cannot be a row of its own because the two are mutually exclusive answers to ONE statement rather than two
     * statements. So the failure branch emits it, the wrong-value message below names it, and a reader with the
     * result document in hand can tell an unbuilt name from a built one that lies.
     * `param_value_is` AND NOT A WHOLE-DOCUMENT `strstr`: the success tokens share no bytes with each other,
     * but `absent` and the clause letters are emitted by EVERY one of these statements, so an unscoped test
     * would be answerable out of a neighbour's record — the join defect this file's readers exist to refuse. */
    const char *lfafnaud_why = NULL;
 int lfafnaud_tt = 1;
    fold_row(&lfafnaud_tt, &lfafnaud_why, !!strstr(js, "\"/api/lfafnaud\""),
             "NOT REACHED: there is no /api/lfafnaud record at all, so Web IDL §3.7.2's `Audio` function "
             "object was never asked about. That is the SCHEDULE");
    fold_row(&lfafnaud_tt, &lfafnaud_why, param_value_is(js, "/api/lfafnaud", "v", "isfnaud"),
             "Web IDL §3.7.2's `Audio` FUNCTION OBJECT is wrong, or `Audio`/`HTMLAudioElement` is not on the "
             "global at all — the record's `v` says WHICH: `faabsent` is the guard having refused, and `fa` "
             "followed by `lpcdt` with the failing letters UPPERCASED names the clause. l=`Audio.length` is 0 "
             "(every position of the factory is optional, so §3.7.2's \"length of the shortest argument list\" "
             "is 0); p=`Audio.prototype` IS `HTMLAudioElement.prototype`; c=`HTMLAudioElement.prototype."
             "constructor` is still `HTMLAudioElement` and NOT the factory (§3.7.2 defines no back-pointer, so "
             "a JS_SetConstructor here would answer `Audio` and nothing else would notice); d=the `prototype` "
             "descriptor's writable/enumerable/configurable are all false; t=`Audio()` without `new` throws a "
             "TypeError, which is step 1 of the function's steps");
    const char *lfafnimg_why = NULL;
 int lfafnimg_tt = 1;
    fold_row(&lfafnimg_tt, &lfafnimg_why, !!strstr(js, "\"/api/lfafnimg\""),
             "NOT REACHED: there is no /api/lfafnimg record at all, so Web IDL §3.7.2's `Image` function "
             "object was never asked about. That is the SCHEDULE");
    fold_row(&lfafnimg_tt, &lfafnimg_why, param_value_is(js, "/api/lfafnimg", "v", "isfnimg"),
             "Web IDL §3.7.2's `Image` FUNCTION OBJECT is wrong, or `Image`/`HTMLImageElement` is not on the "
             "global — `fiabsent` is the guard, and `fi` + `lpcdt` uppercased names the clause; the letters "
             "are the ones spelled out under /api/lfafnaud, read against HTMLImageElement");
    const char *lfafnopt_why = NULL;
 int lfafnopt_tt = 1;
    fold_row(&lfafnopt_tt, &lfafnopt_why, !!strstr(js, "\"/api/lfafnopt\""),
             "NOT REACHED: there is no /api/lfafnopt record at all, so Web IDL §3.7.2's `Option` function "
             "object was never asked about. That is the SCHEDULE");
    fold_row(&lfafnopt_tt, &lfafnopt_why, param_value_is(js, "/api/lfafnopt", "v", "isfnopt"),
             "Web IDL §3.7.2's `Option` FUNCTION OBJECT is wrong, or `Option`/`HTMLOptionElement` is not on "
             "the global — `foabsent` is the guard, and `fo` + `lpcdt` uppercased names the clause; the "
             "letters are the ones spelled out under /api/lfafnaud, read against HTMLOptionElement. `l` is "
             "the one worth naming twice here: `Option` declares FOUR positions and all four are optional, so "
             "its length is 0 and not 4");
    /* §4.8.9's own five steps, and §3.6's "missing" at the one optional position. */
    const char *lfaudio_why = NULL;
 int lfaudio_tt = 1;
    fold_row(&lfaudio_tt, &lfaudio_why, !!strstr(js, "\"/api/lfaudio\""),
             "NOT REACHED: there is no /api/lfaudio record at all, so HTML §4.8.9 \"The audio element\"'s "
             "factory steps were never observed. That is the SCHEDULE");
    fold_row(&lfaudio_tt, &lfaudio_why, param_value_is(js, "/api/lfaudio", "v", "islfaudio"),
             "HTML §4.8.9 \"The audio element\"'s legacy factory function answered wrong — `auabsent` is the "
             "`typeof` guard, and `au` + `iapsrhm` with the failing letters UPPERCASED names the step. "
             "i=`new Audio()` is an HTMLAudioElement; a=step 3 put the `preload` CONTENT ATTRIBUTE at `auto` "
             "UNCONDITIONALLY (this is what tells the factory apart from createElement('audio')); p=§4.8.11's "
             "reflection of that attribute reads `auto` (a separate question from `a`, so an absent member "
             "cannot redden a row about step 3); s=`new Audio()` has NO `src` attribute — step 4 is \"if src "
             "is given\"; r=`new Audio('a.mp3')` set it; h=the serialization is byte-for-byte "
             "`<audio preload=\"auto\"></audio>`; m=`new Audio(undefined)` serializes IDENTICALLY to "
             "`new Audio()`, which is Web IDL §3.6 step 15.4.2's \"missing\" — an `argc` test answers "
             "\"given\" for exactly that call and puts `src=\"undefined\"` on the element, and M is that "
             "regression returning");
    /* §4.8.3's five steps, and §3.6's "missing" at BOTH of its optional positions. */
    const char *lfaimage_why = NULL;
 int lfaimage_tt = 1;
    fold_row(&lfaimage_tt, &lfaimage_why, !!strstr(js, "\"/api/lfaimage\""),
             "NOT REACHED: there is no /api/lfaimage record at all, so HTML §4.8.3 \"The img element\"'s "
             "factory steps were never observed. That is the SCHEDULE");
    fold_row(&lfaimage_tt, &lfaimage_why, param_value_is(js, "/api/lfaimage", "v", "islfaimage"),
             "HTML §4.8.3 \"The img element\"'s legacy factory function answered wrong — `imabsent` is the "
             "guard, and `im` + `inmwh` uppercased names the step. i=`new Image()` is an HTMLImageElement; "
             "n=it serializes as `<img>` with NO attribute, where a defaulted 0 would write `width=\"0\"`; "
             "m=`new Image(undefined)` serializes IDENTICALLY — the §3.6 \"missing\" clause, which read "
             "`<img width=\"undefined\">` while the body tested `argc`; w=`new Image(5, undefined)` is ONE "
             "attribute and not two, which is the mixed call a count cannot express at all; h=`new Image(5,6)` "
             "writes both, in that order");
    /* §4.10.10's SEVEN steps, its step 6 override, and §3.6's "missing" at `value`. */
    const char *lfaoption_why = NULL;
 int lfaoption_tt = 1;
    fold_row(&lfaoption_tt, &lfaoption_why, !!strstr(js, "\"/api/lfaoption\""),
             "NOT REACHED: there is no /api/lfaoption record at all, so HTML §4.10.10 \"The option element\"'s "
             "factory steps were never observed. That is the SCHEDULE");
    fold_row(&lfaoption_tt, &lfaoption_why, param_value_is(js, "/api/lfaoption", "v", "islfaoption"),
             "HTML §4.10.10 \"The option element\"'s legacy factory function answered wrong — `opabsent` is "
             "the guard, and `op` + `ievudasf` uppercased names the step. i=`new Option()` is an "
             "HTMLOptionElement; e=step 3's \"if text is not the empty string\" left NO child node; "
             "v=`new Option('a','b')` serializes `<option value=\"b\">a</option>`; u=`new Option('a',undefined)` "
             "serializes `<option>a</option>` — §3.6's \"missing\", and a `value=\"undefined\"` is U; "
             "d/a=step 5 set `defaultSelected` and the `selected` ATTRIBUTE for a third argument of true; "
             "s=STEP 6, the whole reason this component exists — selectedness is set EXPLICITLY after step 5 "
             "added the attribute whose change steps set it, so `new Option('a','b',true).selected` is FALSE; "
             "f=the fourth argument is what sets it true. S is the one to read first: it means step 5's "
             "attribute write decided selectedness and step 6 never overrode it");
    /* §4.10.10's dirtiness, both halves. */
    const char *lfadirty_why = NULL;
 int lfadirty_tt = 1;
    fold_row(&lfadirty_tt, &lfadirty_why, !!strstr(js, "\"/api/lfadirty\""),
             "NOT REACHED: there is no /api/lfadirty record at all, so §4.10.10's DIRTINESS was never "
             "observed. That is the SCHEDULE");
    fold_row(&lfadirty_tt, &lfadirty_why, param_value_is(js, "/api/lfadirty", "v", "islfadirty"),
             "§4.10.10's DIRTINESS is wrong — `dyabsent` is the guard, and `dy` + `abcde` uppercased names "
             "the clause. a=the `selected` SETTER set selectedness; b=it wrote NO content attribute (B means "
             "one appeared, which is the setter reaching for the attribute instead of the slot); c=the option "
             "is now DIRTY, so a later add AND remove of `selected` do not move selectedness; d/e=a CLEAN "
             "option DOES track the attribute at an add and at a remove. Both halves are asserted because "
             "either alone is unfalsifiable: an engine whose selectedness never tracked the attribute at all "
             "satisfies `c` while being wrong about everything, and `d`/`e` are what refuse that");
    /* §4.10.7's two steps through §4.10.10's member. */
    const char *lfareset_why = NULL;
 int lfareset_tt = 1;
    fold_row(&lfareset_tt, &lfareset_why, !!strstr(js, "\"/api/lfareset\""),
             "NOT REACHED: there is no /api/lfareset record at all, so §4.10.7 \"The select element\"'s "
             "selectedness setting algorithm was never observed through the member. That is the SCHEDULE");
    fold_row(&lfareset_tt, &lfareset_why, param_value_is(js, "/api/lfareset", "v", "islfareset"),
             "§4.10.7's SELECTEDNESS SETTING ALGORITHM is wrong — `seabsent` is the guard, and `se` + `pqrs` "
             "uppercased names the step. p=step 1 made the FIRST non-disabled option selected on a select "
             "whose display size is 1 with nothing selected; q=it did so WITHOUT any `selected` attribute "
             "appearing (Q means the algorithm wrote a content attribute, which it never names); r/s=step 2 — "
             "assigning `selected = true` to the SECOND option leaves it true and the first FALSE, because "
             "\"all but the last\" are cleared. S is the interesting failure: two options selected at once on "
             "a single-select is the state step 2 exists to make unreachable");
    /* …and the same two steps as §4.10.22.4's ENTRY LIST, which is the half a member read cannot state. The
       negative clause is the assertion in each: step 1 picks `a` AND NOT `b`, step 2 keeps `b` AND NOT `a`. It
       is spelled as an equality plus a refusal rather than as param_value_only_all, because two provenance grades
       of ONE statement legitimately carry the same value twice and `only` would read that as a fork. The
       address is the resolved one, which is what a form submission requests. */
    const char *lfasel1_why = NULL;
 int lfasel1_tt = 1;
    fold_row(&lfasel1_tt, &lfasel1_why, !!strstr(js, "\"https://x.test/api/lfasel1\""),
             "NOT REACHED: there is no /api/lfasel1 record at all, so the select's ENTRY LIST was never "
             "derived — `submit()` did not run, or the form was not connected. That is the SCHEDULE");
    fold_row(&lfasel1_tt, &lfasel1_why, param_value_is(js, "https://x.test/api/lfasel1", "sc", "a"),
             "§4.10.7 step 1 + §4.10.22.4 step 5.6: `<select name=x><option>a<option>b</select>` must submit "
             "`x=a` with no `selected` attribute anywhere, and this record's `sc` does not carry `a` — either "
             "step 1 selected nothing (the entry list is then EMPTY, which is the same 0 as selecting the "
             "wrong option and is why the clause below is separate) or the option's value did not fall back "
             "to its collected text");
    fold_row(&lfasel1_tt, &lfasel1_why, param_value_count_of(js, "https://x.test/api/lfasel1", "sc", "b") == 0,
             "§4.10.7 step 1 selected MORE than the first option, or the wrong one: `sc` carries `b`, so the "
             "entry list has an option step 1 never names — it selects the FIRST non-disabled one and returns");
    const char *lfasel2_why = NULL;
 int lfasel2_tt = 1;
    fold_row(&lfasel2_tt, &lfasel2_why, !!strstr(js, "\"https://x.test/api/lfasel2\""),
             "NOT REACHED: there is no /api/lfasel2 record at all, so step 2's entry list was never derived. "
             "That is the SCHEDULE");
    fold_row(&lfasel2_tt, &lfasel2_why, param_value_is(js, "https://x.test/api/lfasel2", "sd", "b"),
             "§4.10.7 step 2 + §4.10.22.4 step 5.6: with BOTH options made selected by the factory's fourth "
             "argument, a single-select submits the LAST one alone, and this record's `sd` does not carry "
             "`b` — step 2 cleared the wrong end of the list, or it cleared everything");
    fold_row(&lfasel2_tt, &lfasel2_why, param_value_count_of(js, "https://x.test/api/lfasel2", "sd", "a") == 0,
             "§4.10.7 step 2 did not run: `sd` carries `a` as well as `b`, so TWO options were selected on a "
             "select with no `multiple` attribute — \"set the selectedness of all but the last option element "
             "with its selectedness set to true … to false\" is exactly what did not happen");
    /* THE CONTROL — Web IDL §3.6's DECLARED-DEFAULT arm, whose answers must NOT have moved. */
    const char *lfadefault_why = NULL;
 int lfadefault_tt = 1;
    fold_row(&lfadefault_tt, &lfadefault_why, !!strstr(js, "\"/api/lfadefault\""),
             "NOT REACHED: there is no /api/lfadefault record at all, so Web IDL §3.6's DECLARED-DEFAULT arm "
             "was never observed. That is the SCHEDULE");
    fold_row(&lfadefault_tt, &lfadefault_why, param_value_is(js, "/api/lfadefault", "v", "islfadefault"),
             "Web IDL §3.6's DECLARED-DEFAULT arm moved — `tdabsent` is the guard, and `td` + `abcd` "
             "uppercased names the clause. a/b=`new TextEncoder().encode()` and `.encode(undefined)` are BOTH "
             "the empty result, because `encode(optional USVString input = \"\")` sends both of §3.6 steps "
             "16.1 and 15.4.1 to the DECLARED default and neither to 15.4.2's \"missing\"; c/d=`new "
             "TextDecoder().encoding` and `new TextDecoder(undefined).encoding` are BOTH `utf-8`, for the same "
             "reason at `constructor(optional DOMString label = \"utf-8\", …)`. THIS ROW ASSERTS AN EQUALITY "
             "AND NOT A DIFFERENCE: it is the control for the three above, and it reddens when the \"missing\" "
             "primitive has been mistaken for a rule about every optional position");
    const Probe rows[] = {
        /* Web IDL §3.7.2's three legacy factory functions and §3.6's "missing" — one row per algorithm, keyed
           on the address of its own statement. See their computation for why `absent` is in the VALUE and not
           in a row of its own, and for what each letter of the emitted code is. */
        { "lfa-fn-audio", lfafnaud_tt, "/api/lfafnaud", SESS_EXPLORE, lfafnaud_why },
        { "lfa-fn-image", lfafnimg_tt, "/api/lfafnimg", SESS_EXPLORE, lfafnimg_why },
        { "lfa-fn-option", lfafnopt_tt, "/api/lfafnopt", SESS_EXPLORE, lfafnopt_why },
        { "lfa-audio", lfaudio_tt, "/api/lfaudio", SESS_EXPLORE, lfaudio_why },
        { "lfa-image", lfaimage_tt, "/api/lfaimage", SESS_EXPLORE, lfaimage_why },
        { "lfa-option", lfaoption_tt, "/api/lfaoption", SESS_EXPLORE, lfaoption_why },
        { "lfa-dirty", lfadirty_tt, "/api/lfadirty", SESS_EXPLORE, lfadirty_why },
        { "lfa-reset", lfareset_tt, "/api/lfareset", SESS_EXPLORE, lfareset_why },
        { "lfa-select-1", lfasel1_tt, "/api/lfasel1", SESS_EXPLORE, lfasel1_why },
        { "lfa-select-2", lfasel2_tt, "/api/lfasel2", SESS_EXPLORE, lfasel2_why },
        { "lfa-default", lfadefault_tt, "/api/lfadefault", SESS_EXPLORE, lfadefault_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_forms);
