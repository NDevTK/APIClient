#include "test_forced_rows.h"

/* The rows of the `idlindex` document. */
static void probes_idlindex(const char *js, Probe *tab, int *n) {
    /* ONE UNKNOWN INDEX THROUGH TWO MEMBERS OF THE `unsigned long index` FAMILY: every flow's two answers agree.
       THE NEGATIVE IS THE ROW AND THE POSITIVE IS ONLY ITS DENOMINATOR. `agree` says the statement ran and some
       world reached the fetch; `split` is the claim, and it is one no consistent world can make — the NodeList
       is built two longer than `document.styleSheets`, so an index inside the short one is inside the long one
       whatever it is. A single `split` record is a flow that answered `index == k` at StyleSheetList and then
       answered the SAME question differently at NodeList, which is what a constraint key naming the MEMBER
       instead of the PREDICATE permits (core/idl_index_arg.h's IDL_INDEX_PREDICATE). */
    const char *idxkey_why = NULL;
 int idxkey_tt = 1;
    fold_row(&idxkey_tt, &idxkey_why, !!strstr(js, "\"/api/idxkey\""),
             "NOT REACHED: there is no /api/idxkey record at all, so no world got through both `item(index)` "
             "chains. That is the SCHEDULE, and it is also what an ABORT inside either chain looks like");
    fold_row(&idxkey_tt, &idxkey_why, param_value_is(js, "/api/idxkey", "v", "agree"),
             "/api/idxkey was recorded and never with `agree` — every world that reached it contradicted "
             "itself, so this is the row below with nothing left to compare against");
    fold_row(&idxkey_tt, &idxkey_why, param_value_count_of(js, "/api/idxkey", "v", "split") == 0,
             "a flow read one unknown `index` as INSIDE document.styleSheets and PAST THE END of a NodeList "
             "built two longer — no world admits both, so this flow answered `index == k` one way at CSSOM "
             "§6.2.2's item(index) and another way at DOM §4.2.10's. The elimination chain's constraint key is "
             "naming the MEMBER and not the PREDICATE (core/idl_index_arg.h's IDL_INDEX_PREDICATE)");
    /* THE SAME TWO MEMBERS OVER AN INDEX THAT CARRIES AN EXAMPLE: the COMPLETION half of the fork key.
       THE PREMISE IS MEASURED AND NOT ASSUMED, WHICH IS THE FIRST ROW. `split` is impossible only because both
       collections are eight long, and a fixture whose two collections came out different lengths would emit a
       `split` that means nothing — so the statement reports both lengths and this row refuses anything but
       eight. That is the difference between an arithmetic impossibility and a length somebody guessed.
       THE NEGATIVE IS THE ROW AND THE POSITIVE IS ONLY ITS DENOMINATOR, as above. `split` claims one index is
       PAST THE END of an eight-element NodeList and INSIDE an eight-rule CSSRuleList at once. What
       produces it is solver/decide.c's outcome walk asking about the machine's REAL completion first, so the
       completion in the key is the operand's own EXAMPLE — and this seam's decide_note_forced_arm takes that
       example away from the sibling it mints, after which the same flow composes the other spelling of a
       question its own path has answered, re-forks it, and the arm minted there stands on both. */
    const char *pkkey_why = NULL;
 int pkkey_tt = 1;
    fold_row(&pkkey_tt, &pkkey_why, !!strstr(js, "\"/api/pkkey\""),
             "NOT REACHED: there is no /api/pkkey record at all, so no world got through both `item(index)` "
             "chains over an index carrying an example. That is the SCHEDULE, and it is also what an ABORT "
             "inside either chain looks like — AND IT IS WHAT AN EXAMPLE-FREE `screen.width` LOOKS LIKE, "
             "which is the one way the row below could pass while asserting nothing. That premise is not "
             "checkable from the page (an unknown with an example and one without walk the same positions and "
             "emit the same tokens; only the KEY differs, which is the thing under test), so it is carried by "
             "the ReadableStream statement's own DFAIL further down: that arm aborts the instance if "
             "`screen.width & 7` reaches it carrying no number, and a discarded instance records no /api/pkkey "
             "at all, which is this row");
    fold_row(&pkkey_tt, &pkkey_why,
             param_value_is(js, "/api/pkkey", "n", "8") && param_value_is(js, "/api/pkkey", "c", "8"),
             "the two collections this statement compares did NOT both come out eight long, so the claim below "
             "is not an arithmetic impossibility and this row is asserting nothing — fix the statement's "
             "construction rather than reading its verdict");
    fold_row(&pkkey_tt, &pkkey_why, param_value_is(js, "/api/pkkey", "v", "agree"),
             "/api/pkkey was recorded and never with `agree` — every world that reached it contradicted "
             "itself, so this is the row below with nothing left to compare against");
    fold_row(&pkkey_tt, &pkkey_why, param_value_count_of(js, "/api/pkkey", "v", "split") == 0,
             "a flow read one unknown `index` as PAST THE END of an eight-element NodeList and INSIDE an "
             "eight-rule CSSRuleList — no index admits both, so this flow answered `index == e` one way at "
             "DOM §4.2.10 Old-style collections' item(index) and the other way at CSSOM §6.4.1 The CSSRuleList "
             "Interface's. The "
             "outcome walk's constraint key "
             "is naming the machine's EXAMPLE and not the question (solver/decide.c's outcome_settle): at "
             "n == 2 the completion asked about first IS `real`, so `is it completion 1` and `is it "
             "completion 0` are one binary fact under two keys, and the seam's own contradicted-example drop "
             "is what walks a single flow from one spelling to the other");
    /* ONE UNKNOWN INDEX THROUGH THE TWO MEMBERS OF THAT FAMILY WHOSE COLLECTIONS HANG OFF ONE ELEMENT.
       IT IS FIRST A ROW ABOUT THE MEMBERS EXISTING AT ALL. Both DOM §7.1's `item` and DOM §4.9.1's REFUSED an
       unknown index by name until they became step machines, so a NOT REACHED here is the ordinary reading of
       an unconverted member: the DCHECK fires, the document goes down, and nothing after it emits.
       THE PREMISE IS MEASURED AND NOT ASSUMED, which is the second row. `split` is impossible only because the
       token set is two long and the attribute list five; a run where they came out otherwise would emit a
       `split` that means nothing, so the lengths are refused before the verdict is read.
       THE NEGATIVE IS THE ROW AND THE POSITIVE IS ONLY ITS DENOMINATOR. `split` claims one index is INSIDE a
       two-token set and PAST THE END of a five-attribute map — no index admits both, so a flow that emits it
       answered `index == k` one way at §7.1's item(index) and another way at §4.9.1's, which is what a
       constraint key naming the MEMBER instead of the PREDICATE permits (core/idl_index_arg.h's
       IDL_INDEX_PREDICATE). */
    const char *nnmkey_why = NULL;
 int nnmkey_tt = 1;
    fold_row(&nnmkey_tt, &nnmkey_why, !!strstr(js, "\"/api/nnmkey\""),
             "NOT REACHED: there is no /api/nnmkey record at all, so no world got through both `item(index)` "
             "chains. That is the SCHEDULE, and it is also what an unconverted DOMTokenList or NamedNodeMap "
             "looks like — each refused an unknown index with a DCHECK, which takes the document down");
    fold_row(&nnmkey_tt, &nnmkey_why,
             param_value_is(js, "/api/nnmkey", "t", "2") && param_value_is(js, "/api/nnmkey", "a", "5"),
             "the two collections this statement compares did NOT come out two and five long, so the claim "
             "below is not an arithmetic impossibility and this row is asserting nothing — fix the statement's "
             "construction rather than reading its verdict");
    fold_row(&nnmkey_tt, &nnmkey_why, param_value_is(js, "/api/nnmkey", "v", "agree"),
             "/api/nnmkey was recorded and never with `agree` — every world that reached it contradicted "
             "itself, so this is the row below with nothing left to compare against");
    fold_row(&nnmkey_tt, &nnmkey_why, param_value_count_of(js, "/api/nnmkey", "v", "split") == 0,
             "a flow read one unknown `index` as INSIDE a two-token DOMTokenList and PAST THE END of a "
             "five-attribute NamedNodeMap — no index admits both, so this flow answered `index == k` one way "
             "at DOM §7.1 Interface DOMTokenList's item(index) and another way at DOM §4.9.1 Interface "
             "NamedNodeMap's. The elimination chain's constraint key is naming the MEMBER and not the "
             "PREDICATE (core/idl_index_arg.h's IDL_INDEX_PREDICATE)");
    /* CSSOM §6.6.1's item(index) OVER AN UNKNOWN INDEX, AND ITS TERMINAL — the one member of that family whose
       past-the-end answer is the empty string rather than null.
       THE ROW IS THE EMITTED SET AND NOT A VERDICT, so no length can make it pass while asserting nothing. One
       value means the member DECIDED the index instead of forking it (or refused it, which is the NOT REACHED
       above); several mean the chain walked, and `past` among them means the parent reached exhaustion and
       answered §6.6.1's own empty string there. `null` among them is the wrong terminal spelled out — the
       statement's `=== ''` is false for null, so a member answering the family's usual null lands in the
       record as those four characters and cannot pass for the empty string. */
    const char *cssditem_why = NULL;
 int cssditem_tt = 1;
    fold_row(&cssditem_tt, &cssditem_why, !!strstr(js, "\"/api/cssditem\""),
             "NOT REACHED: there is no /api/cssditem record at all. That is the SCHEDULE, and it is also what "
             "an unconverted CSSStyleDeclaration looks like — its `item` refused an unknown index with a "
             "DCHECK, which takes the document down");
    fold_row(&cssditem_tt, &cssditem_why, param_value_is(js, "/api/cssditem", "n", "2"),
             "the declaration block this statement asks about did not come out two long, so the emitted set "
             "below cannot be read against it — fix the statement's construction rather than its verdict");
    fold_row(&cssditem_tt, &cssditem_why, param_value_count(js, "/api/cssditem", "v") > 1,
             "/api/cssditem's `v` carries ONE value, so §6.6.1's item(index) answered an unknown index from a "
             "single world — the elimination chain either did not run or decided the index instead of asking "
             "it (core/idl_index_arg.h's idl_index_chain_run)");
    fold_row(&cssditem_tt, &cssditem_why, param_value_is(js, "/api/cssditem", "v", "past"),
             "the chain forked and NO world reached the past-the-end answer, so the parent never walked its "
             "two positions to exhaustion — §6.6.1's \"If there is no indexth object in the collection, then "
             "the method must return the empty string\" is the terminal and nothing emitted it");
    fold_row(&cssditem_tt, &cssditem_why, param_value_count_of(js, "/api/cssditem", "v", "null") == 0,
             "a world past the end of the declaration block answered NULL where §6.6.1 says the empty string — "
             "the chain's past-the-end flag was given this family's usual answer instead of this member's, "
             "which is the one thing core/idl_index_arg.c does not decide and every caller states itself");
    /* ONE UNKNOWN OFFSET THROUGH DOM §4.11's `splitText` AND DOM §4.10's `substringData`.
       IT IS FIRST A ROW ABOUT THE MEMBERS EXISTING AT ALL. Both DFAILed on an unknown `unsigned long` until
       they became step machines, so a NOT REACHED here is the ordinary reading of an unconverted member: the
       abort fires, the document goes down, and nothing after it emits.
       THE PREMISE IS MEASURED AND NOT ASSUMED. `split` is impossible only because the two Text nodes are two
       and nine units long; a run where they came out otherwise would emit a `split` that means nothing, so the
       lengths are refused before the verdict is read.
       THE NEGATIVE IS THE ROW AND THE POSITIVE IS ONLY ITS DENOMINATOR. `split` claims one offset is WITHIN a
       two-unit node and PAST THE END of a nine-unit one — no offset admits both, so a flow that emits it
       answered `offset == k` one way at §4.11's step 2 and another way at §4.10's, which is what a constraint
       key naming the MEMBER instead of the PREDICATE permits (core/idl_index_arg.h's IDL_INDEX_PREDICATE). */
    const char *cdsplit_why = NULL;
 int cdsplit_tt = 1;
    fold_row(&cdsplit_tt, &cdsplit_why, !!strstr(js, "\"/api/cdsplit\""),
             "NOT REACHED: there is no /api/cdsplit record at all, so no world got through both step 2 chains. "
             "That is the SCHEDULE, and it is also what an unconverted `splitText` or `substringData` looks "
             "like — each refused an unknown offset with a DFAIL, which takes the document down");
    fold_row(&cdsplit_tt, &cdsplit_why,
             param_value_is(js, "/api/cdsplit", "a", "2") && param_value_is(js, "/api/cdsplit", "b", "9"),
             "the two Text nodes this statement compares did NOT come out two and nine units long, so the "
             "claim below is not an arithmetic impossibility and this row is asserting nothing — fix the "
             "statement's construction rather than reading its verdict");
    fold_row(&cdsplit_tt, &cdsplit_why, param_value_is(js, "/api/cdsplit", "v", "agree"),
             "/api/cdsplit was recorded and never with `agree` — every world that reached it contradicted "
             "itself, so this is the row below with nothing left to compare against");
    fold_row(&cdsplit_tt, &cdsplit_why, param_value_count_of(js, "/api/cdsplit", "v", "split") == 0,
             "a flow read one unknown `offset` as WITHIN a two-unit Text node and PAST THE END of a nine-unit "
             "one — no offset admits both, so this flow answered `offset == k` one way at DOM §4.11 Interface "
             "Text's split a Text node step 2 and another way at DOM §4.10 Interface CharacterData's substring "
             "data step 2. The elimination chain's constraint key is naming the MEMBER and not the PREDICATE "
             "(core/idl_index_arg.h's IDL_INDEX_PREDICATE)");
    /* §4.10's `substringData(offset, count)` WITH BOTH OPERANDS UNKNOWN — the row for the SECOND chain.
       THE ROW IS THE EMITTED SET AND NOT A VERDICT. Steps 3-4 make the returned string exactly
       `min(count, length - offset)` code units long, so over a three-unit node the value `2` is reachable ONLY
       from a world that answered `count == 2` — every world in which the count chain did not run carries step
       3's clamp, which is `length - offset` and never 2 while offset is 0 or 1 and the count is unknown. So
       `2` present is the count chain having run, and `throw` present is the OFFSET chain having reached step
       2's IndexSizeError at exhaustion. One value alone means neither chain asked anything. */
    const char *cdsub_why = NULL;
 int cdsub_tt = 1;
    fold_row(&cdsub_tt, &cdsub_why, !!strstr(js, "\"/api/cdsub\""),
             "NOT REACHED: there is no /api/cdsub record at all. That is the SCHEDULE, and it is also what an "
             "unconverted `substringData` looks like — it refused an unknown operand with a DFAIL, which takes "
             "the document down");
    fold_row(&cdsub_tt, &cdsub_why, param_value_is(js, "/api/cdsub", "n", "3"),
             "the Text node this statement asks about did not come out three units long, so the emitted set "
             "below cannot be read against it — fix the statement's construction rather than its verdict");
    fold_row(&cdsub_tt, &cdsub_why, param_value_count(js, "/api/cdsub", "v") > 1,
             "/api/cdsub's `v` carries ONE value, so §4.10's substringData answered two unknown operands from "
             "a single world — neither elimination chain ran, or one decided its operand instead of asking it "
             "(core/idl_index_arg.h's idl_index_chain_run)");
    fold_row(&cdsub_tt, &cdsub_why, param_value_is(js, "/api/cdsub", "v", "throw"),
             "no world reached §4.10's substring data step 2 — the OFFSET chain never walked its four "
             "positions to exhaustion, so \"If offset is greater than length, then throw an \"IndexSizeError\" "
             "DOMException\" was never the answer and the past-the-end world is unexplored");
    fold_row(&cdsub_tt, &cdsub_why, param_value_is(js, "/api/cdsub", "v", "2"),
             "no world returned a TWO-unit substring of a three-unit node, which is reachable only from "
             "`count == 2` — so the COUNT chain did not run and §4.10's second `unsigned long` was answered "
             "from step 3's clamp alone. That operand names no position in any collection, which is exactly "
             "the case core/idl_index_arg.c's banner had to state before it could be a member");
    /* WEB IDL §3.7.9 STEP 1.1 ON HTMLFormElement AND HTMLSelectElement, whose indexed getters HTML §4.10.3 and
       §4.10.7 declare: their prototypes carry %Array.prototype.values% as @@iterator (idl_interface_tag runs the
       step from browser/idl_indexed_getters.h), and their wrappers answer the indices it walks. One row per
       fact, each behind the same reach clause, so every fact is read on its own. */
    const int iter_reached = !!strstr(js, "\"/api/iterable\"");
    static const char ITER_UNREACHED[] = "NOT REACHED: there is no /api/iterable record, and the statement is "
                                         "the script's first, so boot itself did not reach it";
    const char *iterid_why = NULL, *iterform_why = NULL, *itersel_why = NULL, *iterusp_why = NULL;
    int iterid_tt = 1, iterform_tt = 1, itersel_tt = 1, iterusp_tt = 1;
    fold_row(&iterid_tt, &iterid_why, iter_reached, ITER_UNREACHED);
    fold_row(&iterid_tt, &iterid_why, param_value_is(js, "/api/iterable", "i", "truetruetrue"),
             "HTMLFormElement.prototype, HTMLSelectElement.prototype or NodeList.prototype does not carry the "
             "realm's own %Array.prototype.values% as its @@iterator — Web IDL §3.7.9 step 1.1, which "
             "idl_interface_tag performs for every row of browser/idl_indexed_getters.h");
    fold_row(&iterform_tt, &iterform_why, iter_reached, ITER_UNREACHED);
    fold_row(&iterform_tt, &iterform_why, param_value_is(js, "/api/iterable", "f", "2"),
             "`[...form]` over a form owning an input and a select did not answer two — the form's indexed "
             "getter (HTML §4.10.3, over the `elements` list) or its @@iterator is missing");
    fold_row(&itersel_tt, &itersel_why, iter_reached, ITER_UNREACHED);
    fold_row(&itersel_tt, &itersel_why, param_value_is(js, "/api/iterable", "o", "3"),
             "`for…of` over a select holding three options did not walk three options — the select's indexed "
             "getter (HTML §4.10.7, over the list of options) or its @@iterator is missing");
    fold_row(&iterusp_tt, &iterusp_why, iter_reached, ITER_UNREACHED);
    fold_row(&iterusp_tt, &iterusp_why, param_value_is(js, "/api/iterable", "u", "TypeError"),
             "`new URLSearchParams(form)` did not throw TypeError: an iterable form takes the sequence arm, "
             "and its first control is not a sequence. Chromium throws TypeError here");
    const Probe rows[] = {
        { "idl-iterable-intrinsic", iterid_tt, "/api/iterable", SESS_EXPLORE, iterid_why },
        { "idl-iterable-form-spread", iterform_tt, "/api/iterable", SESS_EXPLORE, iterform_why },
        { "idl-iterable-select-forof", itersel_tt, "/api/iterable", SESS_EXPLORE, itersel_why },
        { "idl-iterable-urlsp-form", iterusp_tt, "/api/iterable", SESS_EXPLORE, iterusp_why },
        { "idl-index-key-one-predicate", idxkey_tt, "/api/idxkey", SESS_EXPLORE, idxkey_why },
        { "outcome-key-one-predicate", pkkey_tt, "/api/pkkey", SESS_EXPLORE, pkkey_why },
        { "idl-index-one-element-two-members", nnmkey_tt, "/api/nnmkey", SESS_EXPLORE, nnmkey_why },
        { "idl-index-empty-string-terminal", cssditem_tt, "/api/cssditem", SESS_EXPLORE, cssditem_why },
        { "chardata-offset-two-members", cdsplit_tt, "/api/cdsplit", SESS_EXPLORE, cdsplit_why },
        { "chardata-count-chain", cdsub_tt, "/api/cdsub", SESS_EXPLORE, cdsub_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idlindex);
