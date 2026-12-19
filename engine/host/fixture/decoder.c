#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `decoder` document. */
static void probes_decoder(const char *js, Probe *tab, int *n) {
    /* ENCODING §7.2's decode() AS A STEP MACHINE — see the fixture row for why each clause is here. The rungs
       are ordered so the FIRST failure names the most fundamental thing that went wrong: the record existing
       at all, then the page-sized walk, then the state the object keeps between calls, then the two abrupt
       exits. They are INDEPENDENT clauses and not an entailed ladder, so a 0 names the clause it is about and
       says nothing about the ones below it. */
    const char *tdstep_why = NULL;
 int tdstep_tt = 1;
    fold_row(&tdstep_tt, &tdstep_why, !!strstr(js, "\"/api/tdstep\""),
             "NOT REACHED: there is no /api/tdstep record at all, so Encoding §7.2's decode() was never "
             "observed from this document. That is the SCHEDULE and not the member — the row below cannot be "
             "read until this one is 1");
    fold_row(&tdstep_tt, &tdstep_why, param_value_is(js, "/api/tdstep", "big", "isbig"),
             "Encoding §7.2's decode() did not survive its own rest points. 196,608 bytes of `E4 B8 AD` is "
             "196,608 items of step 5's \"While true:\", and EVERY one of them is mid-sequence — a lead or a "
             "continuation — so §8.1.1's bytes-needed/bytes-seen/code-point/bound machine has to be carried "
             "across all of them. `len` names what came back: SHORT means the step state lost its cursor into "
             "the copy §7.2 step 3 took, LONG means a resume re-walked from the top, and a right length with "
             "0xFFFD at `x` means the decoder record on the receiver was reset or shared rather than carried");
    fold_row(&tdstep_tt, &tdstep_why, param_value_is(js, "/api/tdstep", "split", "issplit"),
             "a three-byte sequence cut across two `stream: true` calls did not resume in the middle. §7.2 "
             "step 1 rebuilds the decoder only when `do not flush` is FALSE, and the standard's own note says "
             "why — \"in a subsequent invocation this's decoder is not set anew in the first step of the "
             "algorithm and its state is preserved\". This is the clause that reddens if `this's decoder` was "
             "moved into the step machine's own state, where each call would start with a fresh one");
    fold_row(&tdstep_tt, &tdstep_why, param_value_is(js, "/api/tdstep", "item", "isitem"),
             "§7.2 step 5.3.3's TypeError did not arrive for a lone 0xFF in \"fatal\" error mode — \"otherwise, "
             "if result is error, throw a TypeError\". `nothrow` means the machine's mid-queue error arm "
             "returned a string instead of an abrupt completion; `other` means it threw something that is not "
             "a TypeError");
    fold_row(&tdstep_tt, &tdstep_why, param_value_is(js, "/api/tdstep", "end", "isend"),
             "the same TypeError did not arrive for `E4 B8` with no third byte, which is the OTHER stage: the "
             "END-OF-QUEUE item being processed rather than a byte of the input. §8.1.1 answers error for it "
             "(\"if byte is end-of-queue and UTF-8 bytes needed is not 0, then set UTF-8 bytes needed to 0 "
             "and return error\"), and a machine that threw from only the mid-queue arm would pass the clause "
             "above and fail this one");
    /* ENCODING §7.2's decode() over unknown bytes held across `stream: true` calls; see the fixture row. */
    const char *tdunk_why = NULL;
    int tdunk_tt = 1;
    fold_row(&tdunk_tt, &tdunk_why, !!strstr(js, "\"/api/tdunknown\""),
             "NOT REACHED: there is no /api/tdunknown record, so a `stream: true` decode over unknown bytes "
             "aborted or never ran");
    fold_row(&tdunk_tt, &tdunk_why,
             emitted_record_has_both(js, "/api/tdunknown",
                                     "\"addressRoot\":\"" LOCATION_HASH_SRC "\",\"attackerRooted\":{\"address\":\""
                                     LOCATION_HASH_SRC "\",\"victimAct\":false}",
                                     "\"params\":[{\"name\":\"u\",\"location\":\"query\",\"valueClass\":\"unknown\""),
             "the decode that completed a sequence held from unknown bytes was not derived from the fragment, so "
             "the held bytes' identity was lost between the two calls");
    /* ENCODING §7.1's SERIALIZE I/O QUEUE — see the fixture row for why each clause is here. They are
       INDEPENDENT clauses and not an entailed ladder, so a 0 names the clause it is about and says nothing
       about the ones below it. The first rung is the REACHABILITY WITNESS: without it an absent abort and an
       absent record read alike, and a clause that never ran would be read as a correct value. */
    const char *tdbom_why = NULL;
 int tdbom_tt = 1;
    fold_row(&tdbom_tt, &tdbom_why, !!strstr(js, "\"/api/tdbom\""),
             "NOT REACHED: there is no /api/tdbom record at all, so Encoding §7.1's serialize I/O queue was "
             "never observed from this document. That is the SCHEDULE and not the member — no clause below "
             "can be read until this one is 1, and an absent abort is not a correct value");
    fold_row(&tdbom_tt, &tdbom_why, param_value_is(js, "/api/tdbom", "gb", "iskept"),
             "a U+FEFF this engine DECODED was deleted. §7.1 drops a leading BOM only \"if decoder's "
             "encoding is UTF-8 or UTF-16BE/LE\", and gb18030 is none of the three — `84 31 95 33` is that "
             "encoding's four-byte form for U+FEFF, so a conforming decode answers ONE character. `len0` is "
             "the strip running for an encoding the standard excludes, which is what a test over the OUTPUT "
             "BYTES does and what a test over `d->enc` cannot: the output is UTF-8 whatever went in, so a "
             "produced U+FEFF and a BOM are the same three bytes and only the encoding separates them");
    fold_row(&tdbom_tt, &tdbom_why, param_value_is(js, "/api/tdbom", "u8", "isu8"),
             "the UTF-8 arm of that same test stopped stripping. `EF BB BF 41` under `utf-8` is the case the "
             "standard's own list admits, so this is the control that reddens when the strip was DELETED "
             "rather than conditioned — the over-wide repair of the clause above. `len2` is a BOM that "
             "survived into the string");
    fold_row(&tdbom_tt, &tdbom_why, param_value_is(js, "/api/tdbom", "le", "isle"),
             "the UTF-16LE arm is missing. §14.2 \"Common infrastructure for UTF-16BE/LE\" says "
             "\"UTF-16BE/LE is UTF-16BE or UTF-16LE\", so the admitted set is THREE encodings and not "
             "one: `FF FE 41 00` decodes to U+FEFF then U+0041 and the BOM goes. This clause and the one "
             "below are what redden when the encoding test was written too NARROW, which is the opposite "
             "error from the clause above and is why they are not folded together");
    fold_row(&tdbom_tt, &tdbom_why, param_value_is(js, "/api/tdbom", "be", "isbe"),
             "the UTF-16BE arm is missing, for the same reason and from the other byte order: `FE FF 00 41` "
             "is U+FEFF then U+0041. A test that named UTF-16LE alone would pass the clause above and fail "
             "this one, which is the whole reason §14.2's two ids are asserted separately");
    fold_row(&tdbom_tt, &tdbom_why, param_value_is(js, "/api/tdbom", "ig", "isignore"),
             "`ignoreBOM: true` stopped being honoured. It is the SECOND of §7.1's three conjuncts — "
             "\"and decoder's ignore BOM and BOM seen are false\" — so a decoder built with it keeps the "
             "BOM it was handed and answers TWO characters. `len1` is the BOM stripped from a decoder that "
             "asked for it, which is the conjunct a diff rewriting this condition drops while adding the "
             "encoding one");
    fold_row(&tdbom_tt, &tdbom_why, param_value_is(js, "/api/tdbom", "seen", "isseen"),
             "`BOM seen` is not carried between two `stream: true` calls. §7.1 sets the flag on the first "
             "item it tests and tests it on every item after, so a SECOND chunk's leading U+FEFF is a "
             "character rather than a BOM: `A`, then U+FEFF followed by `B`. `a1b1` means the second "
             "strip ran too — the flag was lost, reset, or written where this decoder's encoding no "
             "longer reaches it; `a2b2` means the first one did not run at all either");
    const Probe rows[] = {
        /* Encoding §7.2's decode() resting at its own back-edge — four clauses on one record, because they are
           four facts about ONE member and a reader wants them to redden together or not at all. */
        { "td-step", tdstep_tt, "/api/tdstep", SESS_EXPLORE, tdstep_why },
        /* §7.1's serialize I/O queue — SEVEN clauses on one record because they are seven facts about one
           algorithm's single conjunction, and a reader wants the encoding clause and its three controls to
           be readable against each other rather than spread over rows that can be scored apart. */
        { "td-bom", tdbom_tt, "/api/tdbom", SESS_EXPLORE, tdbom_why },
        { "td-unknown-held", tdunk_tt, "/api/tdunknown", SESS_EXPLORE, tdunk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_decoder);
