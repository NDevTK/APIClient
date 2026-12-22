#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* Does the one statement at `prefix` carry `needle` — the scoped form of what a bare prefix `strstr` beside a
   bare value `strstr` was standing in for. The two clauses named no record between them: the prefix said an
   address like this exists, the value said those bytes exist, and nothing said they were the same record. */
static int emitted_record_prefix_has(const char *js, const char *prefix, const char *needle) {
    EmittedRec r[EMITTED_REC_MAX];
    size_t m = strlen(needle);
    int n = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX), i;
    const char *p;

    for (i = 0; i < n; i++)
        for (p = r[i].b; p + m <= r[i].b + r[i].n; p++)
            if (memcmp(p, needle, m) == 0) return 1;
    return 0;
}

/* The rows of the `dom` document. */
static void probes_dom(const char *js, Probe *tab, int *n) {
    /* Web IDL §3.7.6 Attributes: an enumeration attribute's setter ignores a string outside the enumeration.
       The fixture assigns 'manual' then 'bogus' to `history.scrollRestoration`; each value names one outcome. */
    int scrign_tt = 1;
    const char *scrign_why = NULL;
    fold_row(&scrign_tt, &scrign_why, strstr(js, "\"/api/scrign\"") != NULL,
             "NOT REACHED: there is no /api/scrign record, so the enumeration setter statement did not run");
    fold_row(&scrign_tt, &scrign_why, !emitted_record_has(js, "/api/scrign", "threw"),
             "Web IDL §3.7.6's setter THREW on a string outside the enumeration; an attribute setter ignores "
             "it and only an operation argument throws");
    fold_row(&scrign_tt, &scrign_why, !emitted_record_has(js, "/api/scrign", "changed"),
             "Web IDL §3.7.6's setter STORED a string outside the enumeration; the attribute must keep 'manual'");
    fold_row(&scrign_tt, &scrign_why, emitted_record_has(js, "/api/scrign", "isignored"),
             "the /api/scrign record carries no `isignored` value");
    /* DOM §7.1 Interface DOMTokenList's `contains` OVER AN UNKNOWN TOKEN, in the three rows the three states
       need. `cl-unknown-ran` is
       the member answering a token the document DETERMINED, so its 0 is "this statement did not run" and
       nothing else. `cl-unknown-src` is the control `loc-hash-param` is for `idb-record-taint`: the same
       source reaching the same param list with no DOMTokenList in between, so a `v` carrying no shape is
       charged to DOM §7.1 Interface DOMTokenList rather than to a source that reaches no @H param at all. `cl-unknown` is the claim —
       the answer is an unknown naming its source, which is what keeps `if (classList.contains(x))` a fork. A
       collapse is not an absence: a decided answer emits a healthy record whose `v` reads `false`, so the
       claim is `valueClass: unknown` (the param holds a hole) beside the value DOM §7.1's contains steps give
       for the token's own example — `location.hash` is "" here, which is in no token set, so `false`. An
       emission that carried the shape instead would be the example withheld, not the hole kept. */
    int clunk_ran_tt = param_value_only_all(js, "/api/clunknown", "c", "true");
    int clunk_src_tt = param_value_is(js, "/api/clunknown", "h", LOCATION_HASH_SHAPE);
    int clunk_tt     = emitted_record_has(js, "/api/clunknown",
                                          "\"name\":\"v\",\"location\":\"query\",\"valueClass\":\"unknown\"") &&
                       param_value_is(js, "/api/clunknown", "v", "false");
    /* §2.7's FLATTENING OVER AN UNKNOWN OPTIONS BAG, and it is the SAME claim one level below the union arm:
       Web IDL §3.2.25 picks the arm, DOM §2.7's flatten options step 2 reads `capture` off it, and the value
       it reads is another unknown — so ONE registration is a capturing listener AND a bubbling one, which the
       dispatch distinguishes by the phase each runs at. Both phases present is the whole claim; either alone
       is a ToBoolean pinning the flag at the boundary, which is what the plain reader did and which made the
       arm fork above it half-useless. */
    const char *aelunk_why = NULL;
 int aelunk_tt = 1;
    FORK_ROW(js, &aelunk_tt, &aelunk_why, "/api/aelunk", "v",
             "DOM §2.7's flatten-options step 2 reading `capture` off an UNKNOWN options bag, which is one "
             "registration that must be both a capturing listener and a bubbling one",
             "aelcapturing", "aelbubbling");
    /* WEB IDL §3.2.3 boolean AT A DECLARED ARGUMENT POSITION, which is the row above's defect one layer out
       and at a different site: not a dictionary member the flattening reads, but the CONVERSION every member
       and every reflected setter declaring IDL_BOOLEAN shares. ECMAScript §7.1.2 ToBoolean ( arg ) ends
       "Return true" and a concolic wears an ordinary Object, so a single value per row is the collapse —
       and it is always the TRUE one, which is what makes the false marker the measurement rather than the
       endpoint's existence. Three routes reach the one conversion (a type-list argument, a `[Reflect]`ed
       boolean content attribute's setter, an argument on a step machine) and each must show BOTH.
       `boolctl` IS THE NEGATIVE CONTROL AND IT ASSERTS AN ABSENCE: `toggle('bctl', true)` is a value the page
       determined, so §3.2.3 runs the real coercion and no fork happens — `ctloff` appearing at all would mean
       the conversion forks concrete values too, which passes every positive row above while being wrong. */
    const char *boolarg_why = NULL;
 int boolarg_tt = 1;
    FORK_ROW(js, &boolarg_tt, &boolarg_why, "/api/boolarg", "v",
             "Web IDL §3.2.3 boolean at a TYPE-LIST ARGUMENT position over an unknown — ECMAScript §7.1.2 "
             "ToBoolean answers true for every concolic, so a single world is the collapse",
             "boolon", "booloff");
    const char *boolattr_why = NULL;
 int boolattr_tt = 1;
    FORK_ROW(js, &boolattr_tt, &boolattr_why, "/api/boolattr", "v",
             "Web IDL §3.2.3 boolean at a [Reflect]ed CONTENT ATTRIBUTE's setter over an unknown",
             "attrset", "attrclear");
    const char *boolclone_why = NULL;
 int boolclone_tt = 1;
    FORK_ROW(js, &boolclone_tt, &boolclone_why, "/api/boolclone", "v",
             "Web IDL §3.2.3 boolean at an argument of a STEP MACHINE (cloneNode's `deep`) over an unknown",
             "clonedeep", "cloneshallow");
    /* THE NEGATIVE CONTROL, WHICH IS NOT A FORK ROW: it asserts that exactly ONE world exists. `toggle('bctl',
       true)` is a value the page determined, so §3.2.3 runs the real coercion and no fork happens — `ctloff`
       appearing at all would mean the conversion forks concrete values too, which passes every positive row
       above while being wrong. The positive half is scoped like every other world clause; the negative half
       stays whole-document, because a superstring or a neighbouring record can only make it fail EARLY. */
    const char *boolctl_why = NULL;
 int boolctl_tt = 1;
    fold_row(&boolctl_tt, &boolctl_why, !!strstr(js, "\"/api/boolctl\""),
             "NOT REACHED: there is no /api/boolctl record at all, so the negative control did not run and "
             "says nothing about §3.2.3. That is the SCHEDULE");
    fold_row(&boolctl_tt, &boolctl_why, param_value_is(js, "/api/boolctl", "v", "ctlon"),
             "the statement RAN and /api/boolctl's `v` does not carry `ctlon` — `toggle('bctl', true)` did "
             "not put the class on, so the control asserts nothing about the conversion");
    fold_row(&boolctl_tt, &boolctl_why, !strstr(js, "ctloff"),
             "§3.2.3 forked a CONCRETE boolean: `ctloff` is in the document, so the conversion forks values "
             "the page determined and every positive boolean row above is passing for the wrong reason. "
             "Deliberately asked of the WHOLE document — that world existing anywhere is the finding");
    /* THE DOM INTERFACES. Each is one spec sentence the components used to get wrong, and each answers with a
       token that only the correct behaviour can produce — `percopy`/`wrong`/`child` are what the old code said.
       TWO OF THE FIVE COULD NOT FAIL. `shared` is a substring of `/api/shared`, the endpoint the promise-state
       statement learns in this same document, and `empty` is a substring of `isempty`, which the
       `/api/refurlabsent` statement emits as ITS passing value — so `dom-idl` was reporting three claims and
       calling it five. Each is now asked of its own endpoint's own param, and the negatives are asked of that
       param too: a value that is neither spelling is what a fork or a dropped param produces, and that is a
       finding, not a match. */
    const char *domproto_why = NULL;
 int domproto_tt = 1;
    fold_row(&domproto_tt, &domproto_why, !!strstr(js, "\"/api/protoid\""),
             "NOT REACHED: there is no /api/protoid record at all, so this run did not answer the statement");
    fold_row(&domproto_tt, &domproto_why, param_value_is(js, "/api/protoid", "v", "shared"),
             "§4.4 two elements do not share ONE function object: /api/protoid's `v` does not carry "
             "`shared` — the member is installed per instance rather than on the PROTOTYPE");
    fold_row(&domproto_tt, &domproto_why, param_value_count_of(js, "/api/protoid", "v", "percopy") == 0,
             "§4.4 a per-element copy of the member EXISTS: /api/protoid's `v` carries `percopy`, which is "
             "the answer the old code gave and must not be one this run can still produce");
    const char *cdnull_why = NULL;
 int cdnull_tt = 1;
    fold_row(&cdnull_tt, &cdnull_why, !!strstr(js, "\"/api/cdnull\""),
             "NOT REACHED: there is no /api/cdnull record at all, so this run did not answer the statement");
    fold_row(&cdnull_tt, &cdnull_why, param_value_is(js, "/api/cdnull", "v", "empty"),
             "§4.9.2 [LegacyNullToEmptyString] DOMString `data` set to null did not become \"\": "
             "/api/cdnull's `v` does not carry `empty`, so the four characters `null` were written instead");
    /* AND THE LAST THREE WERE THE SAME DEFECT AS THE TWO ABOVE, ONE AXIS OVER. `"null"` is the spelling of an
       ABSENT value and therefore the most widely emitted token this document has — asked of the whole
       document it was answered by any absent value anywhere, and what it appeared to assert (that THIS node's
       `nodeValue` read back null) was never measured. `nochild` and `tcSET` were unique bytes and still named
       no record, so a seam that filed either under another endpoint satisfied the row. */
    const char *tcnull_why = NULL;
 int tcnull_tt = 1;
    fold_row(&tcnull_tt, &tcnull_why, !!strstr(js, "\"/api/tcnull\""),
             "NOT REACHED: there is no /api/tcnull record at all, so this run did not answer the statement");
    fold_row(&tcnull_tt, &tcnull_why, param_value_is(js, "/api/tcnull", "v", "nochild"),
             "§4.9.3 `DOMString? textContent` set to null did not leave the element with NO child: "
             "/api/tcnull's `v` does not carry `nochild`");
    fold_row(&tcnull_tt, &tcnull_why, param_value_count_of(js, "/api/tcnull", "v", "child") == 0,
             "§4.9.3 textContent set to null left a child behind — /api/tcnull's `v` carries `child`, which "
             "is the four-character string `null` having been inserted as a text node");
    const char *nodeval_why = NULL;
 int nodeval_tt = 1;
    fold_row(&nodeval_tt, &nodeval_why, !!strstr(js, "\"/api/nodeval\""),
             "NOT REACHED: there is no /api/nodeval record at all, so this run did not answer the statement");
    fold_row(&nodeval_tt, &nodeval_why, param_value_is(js, "/api/nodeval", "v", "null"),
             "§4.4 `nodeValue` on an ELEMENT is not null: /api/nodeval's `v` does not carry `null`");
    const char *tcset_why = NULL;
 int tcset_tt = 1;
    fold_row(&tcset_tt, &tcset_why, !!strstr(js, "\"/api/tcset\""),
             "NOT REACHED: there is no /api/tcset record at all, so this run did not answer the statement");
    fold_row(&tcset_tt, &tcset_why, param_value_is(js, "/api/tcset", "v", "tcSET"),
             "§4.9.3 textContent did not read back what was just written to it: /api/tcset's `v` does not "
             "carry `tcSET`");
    /* §13.15.3 STEP 1.c OVER THE EXAMPLES, three separate claims. `addfork` is the INVARIANT: the sum stayed
       unknown, so both arms ran — a numeric arm that answered with a bare number would decide the branch and
       lose one endpoint. `addnum` is the MEASUREMENT: `num` cancels, so §6.1.6.1.7 Number::add ( x, y )
       leaves exactly `v1000000` in the path parameter endpoint.c aligns, where a string concatenation leaves
       `v19200998080` — the quoted match is exact, so the old answer cannot satisfy it, which is why the
       constant is one the two arms spell differently. `addstr` is the string arm, required to stay byte-for-
       byte what it was: a String on either side takes step 1.c whatever the other side's example is. */
    /* THE TWO ROWS BELOW ARE THE ONLY ONES WHOSE ADDRESS IS A PREFIX, and that is a fact about the STATEMENT
       rather than a licence: the endpoint's LAST SEGMENT is the value under test (`/api/addnum/v1000000` vs
       `/api/addnum/v19200998080`), so naming the whole address writes the answer into the question, and the
       hole path_scan mints is named out of the concolic's display shape, which nothing outside a run predicts.
       THEY WERE A PREFIX `strstr` BESIDE A VALUE `strstr` AND NAMED NO RECORD BETWEEN THEM — the first said an
       address like this exists, the second said those bytes exist somewhere, and a run that put `v1000000` on
       any other endpoint satisfied the pair exactly as the right one does. A declared-prefix marker made the
       CONTAINMENT axis stop reporting them and could say nothing about the join, which is the two axes being
       independent exactly as this file's banner states. `emitted_records_prefixed` is the locator that closes
       it, and its own DCHECK carries what the marker was for: a prefix matching two ADDRESSES names a SET OF
       STATEMENTS, and the row must stop answering rather than quietly widen.
       IT IS TWO ADDRESSES AND NOT TWO RECORDS, which is the correction the first form of that DCHECK cost a
       lane to learn: this `fetch` stands directly after `if (addn > 0)`, whose concrete example DECIDES it, so
       the contradicted sibling is a FORCED arm (solver/flow.h's flow_mark_forced_arm) and solver/endpoint.c's
       same_identity keeps a forced sighting out of a derived record on purpose. Both arms then emit at ONE
       address, and a check that counted RECORDS refused the statement it was written to read — offering two
       remedies neither of which exists, since one `fetch` cannot be named apart and the whole address reaches
       both arms exactly as the prefix does. */
    const char *addfork_why = NULL;
 int addfork_tt = 1;
    FORK_ROW(js, &addfork_tt, &addfork_why, "/api/addfork", "v",
             "§13.15.3 step 1.c keeping the SUM unknown — an arm that answered with a bare number would "
             "decide the branch and lose one of the two endpoints",
             "addpos", "addneg");
    const char *addnum_why = NULL;
 int addnum_tt = 1;
    fold_row(&addnum_tt, &addnum_why, emitted_record_prefix_has(js, "/api/addnum/", "\"v1000000\""),
             "§6.1.6.1.7 Number::add ( x, y ) did not leave `v1000000` on the /api/addnum/ record: either "
             "there is no such record at all (the statement never ran) or the segment came back "
             "`v19200998080`, which is what a STRING concatenation leaves when `num` did not cancel");
    const char *addstr_why = NULL;
 int addstr_tt = 1;
    fold_row(&addstr_tt, &addstr_why, emitted_record_prefix_has(js, "/api/addstr/", "\"r1920\""),
             "§13.15.3 step 1.c's STRING arm did not leave `r1920` on the /api/addstr/ record — a String on "
             "either side takes step 1.c whatever the other side's example is, so this must not move");
    /* The §4.4 algorithms, each proved by its own endpoint carrying a token only the right answer produces.
       READ INSIDE THE ENDPOINT'S OWN RECORD, which is what the address column is for and is the whole reason
       it is no longer written quoted. Spelled as two whole-document `strstr`s this was a hundred-odd
       two-clause rows whose second clause any OTHER statement could answer, and a scan of what the fixture
       can emit says so in numbers: `isiface` sits inside `/api/iface2`'s own `isiface2`, `isreflect` inside
       `isreflect2`, `isro` inside `isroot`, `iscl` inside `isclamp` and `isclick`, `issyn` inside `issync`
       and `issyntax`, `isdflt` inside `isdflt2`, `isonce` inside `isonce1`, `ismin` inside `isminwins`,
       `isce` inside `iscentred`, `AB` inside five values including `ABC` and `NOABORT`, `Element` inside the
       ifacestep chain, `node` inside seven other endpoints' addresses, `1:1` inside `2:1:1`, `64` inside a
       srcset's `640w`, `448` inside `44850`, and `base` inside `/api/baseuri` — the row's OWN address, which
       is why the record span starts past it. Every one of those rows could be answered by a world it never
       observed, and none of them could have said so. The claim each row makes is (this endpoint, this token),
       so the scope it is asked in is this endpoint's record and nothing wider; a row that can name WHICH
       PARAM carries the value belongs on param_value_is instead and several below already are. */
    static const char *const NODE_ALGOS[][2] = {
        { "/api/nodeconst",   "isconst" },   /* Node.ELEMENT_NODE, the constants on the interface object */
        { "/api/baseuri",     "base"    },
        { "/api/equalnode",   "iseq"    },   /* cloneNode(true) then isEqualNode/isSameNode */
        { "/api/position",    "isdisc"  },
        { "/api/iface",       "isiface" },   /* instanceof up the chain + inherited interface constants */
        { "/api/bubble",     "isbubble"},   /* §2.9's path: target fixed, currentTarget and phase moving */
        { "/api/nobubble",   "isnobub" },   /* a non-bubbling event, and stopPropagation */
        { "/api/capture",    "iscap"   },   /* the CAPTURING leg, before the target and before bubbling */
        { "/api/dedup",      "isdedup" },   /* §2.7's key is (type, callback, capture) */
        { "/api/once",       "isonce1" },   /* removed BEFORE the call, so a re-entrant fire cannot re-run it */
        /* …and the two guards on the OTHER member of that union shape, which the same change routes through
           the §3.2.17 walk for the first time: `capture` must still flatten to false on an omitted AND on a
           null options argument, and `passive` must still arrive ABSENT so §2.7's default passive value can
           fill it — true on the body, false on a `<section>`, from the same registration spelling. */
        { "/api/aelcapdef",  "iscapdef" },
        { "/api/aelunset",   "isunsetpassive" },
        /* …and CSSOM VIEW §6's `scrollIntoView`, asserted for REACHABILITY and the declaration rather than for
           the alignment: `ondbX` is four spellings that must not throw and one bogus enumeration that must,
           which is §3.2.18's membership test belonging to the declared member. The alignment itself is
           unobservable while the viewport's scrolling area equals the viewport — /api/scrollpos carries that
           measurement and is deliberately asserted by nothing. */
        { "/api/scrollarm",  "isscrollarm" },
        { "/api/scrolllong", "islongscroll" },   /* …settled over a 400-word context, which rests inside its fill */
        { "/api/formstate",  "isform"  },   /* a control's value state, the form's listed elements */
        { "/api/classlist",  "iscl"    },   /* §7.1 add/remove/toggle/replace over the class attribute */
        { "/api/clview",     "isview"  },   /* …and the list is a VIEW, with nothing to keep in step */
        { "/api/clindex",    "isindex" },   /* §3.9 list[i], and §3.7.9's @@iterator */
        { "/api/matches",    "ismatch" },   /* §4.9 matches, and closest walking INCLUSIVE ancestors */
        { "/api/matchbad",   "issyn"   },
        { "/api/live",       "islive"  },   /* childNodes and children track the tree; qSA does not */
        { "/api/named",      "isnamed" },
        { "/api/clone",      "untouched" },   /* §4.4: shallow/deep, attributes, detached, original intact */
        { "/api/clonetpl",   "%3Ctemplate%3E%3Cb%3Etc%3C%2Fb%3E%3C%2Ftemplate%3E" },
    };
    /* EVERY ONE OF THESE NAMES ITSELF NOW (fold_row above). They were a hundred bare `nodealgo_tt = 0`
       assignments, and the row is currently 0, so what the gate has been reporting for this whole session is
       "one of a hundred spec statements is wrong" with no way to ask which — while two of the hundred are the
       only reason anyone looks at it. */
    int nodealgo_tt = 1;
    const char *nodealgo_why = NULL;
    /* THE WEAKEST-NAMED ONE, AND IT IS FIRST DELIBERATELY. `wrong` is the failure token of dozens of
       independent fixture statements, so this assertion genuinely cannot localise further — which is exactly
       why it must say so rather than share the silence of the ones that can.
       IT IS ALSO THE ONE PLACE AN UNSCOPED NEEDLE IS THE RIGHT INSTRUMENT, AND THE DIRECTION IS WHY. Every
       other bare `strstr(js, …)` in this function is a POSITIVE world clause, where a token that is a
       substring of something else the document emits makes the term unable to FAIL. This one is a NEGATIVE
       over the whole document, so a superstring can only make it unable to PASS — it fires early, never late,
       and a false red is a reading somebody checks rather than a green nobody does. `-wrongreason` is exactly
       that superstring (the three §4.13.3 refusal statements emit it when the right exception carries the
       wrong reason), and it is itself a failure, so the message names both spellings rather than sending a
       reader to look for a bare `wrong` that is not there. */
    fold_row(&nodealgo_tt, &nodealgo_why, !strstr(js, "wrong"),
             "some statement of the fixture recorded its `wrong` token — or a §4.13.3 refusal recorded "
             "`-wrongreason`, which is the right exception raised for the wrong reason");
    /* §4.10: submit() derived the GET; the named field carries its SOURCE rather than an invented value; a
       DISABLED control contributed nothing and an UNCHECKED box contributed nothing, both of which only an
       absence can prove; and the second submit AFTER checking it does include it. */
    /* SCOPED TO THE FIELD'S OWN NAME, because "the named field carries its SOURCE" is a claim about the JOIN.
       The input is `fi.name = 'q'; fi.value = state.q`, so what §4.10's entry-list construction has to get
       right is that `q` — and not some other field, and not the address — carries `{state}.q`. Two unscoped
       clauses asserted only that the action was derived and that the shape reached the document; a submission
       that lost the value while any other statement carried that shape read green. Split in two so the
       absent-record reading and the wrong-value reading are not one 0. The address is the ABSOLUTE one:
       HTML §4.10.22.3 "Form submission algorithm" lets parsed action be "the result of encoding-parsing a
       URL given action, relative to submitter's node document", and that URL is what the request carries. */
    fold_row(&nodealgo_tt, &nodealgo_why, strstr(js, "\"https://x.test/api/search\"") != NULL,
             "§4.10 submit() derived the GET at all — NO /api/search record exists, so the form was never "
             "submitted and nothing below this is about the entry list");
    fold_row(&nodealgo_tt, &nodealgo_why, param_value_is(js, "https://x.test/api/search", "q", "{state}.q"),
             "§4.10 the record EXISTS and its `q` does not carry `{state}.q` as a whole value — the named "
             "field lost its SOURCE in the entry list, or an invented value stands where the source belongs");
    fold_row(&nodealgo_tt, &nodealgo_why, !strstr(js, "\"off\""),
             "§4.10 a DISABLED control contributed nothing");
    /* The two submissions go to two addresses, so each record answers for one of them: the first, with the
       box unchecked, carries no `agree`; the second, after checking it, does. */
    fold_row(&nodealgo_tt, &nodealgo_why, !emitted_record_has(js, "https://x.test/api/search", "\"agree\""),
             "§4.10 the UNCHECKED box contributed to the first submission");
    fold_row(&nodealgo_tt, &nodealgo_why, emitted_record_has(js, "https://x.test/api/consent", "\"agree\""),
             "§4.10 the box CHECKED before the second submit did not contribute to it");
    /* requestSubmit(): the CANCELLED form's action must never appear, and the uncancelled one's must. */
    fold_row(&nodealgo_tt, &nodealgo_why, !strstr(js, "/api/never"),
             "§4.10 requestSubmit()'s CANCELLED form never reached its action");
    fold_row(&nodealgo_tt, &nodealgo_why, !!strstr(js, "\"https://x.test/api/didsubmit\""),
             "§4.10 requestSubmit()'s uncancelled form reached its action");
    fold_row(&nodealgo_tt, &nodealgo_why, param_value_is(js, "https://x.test/api/didsubmit", "ok", "rs"),
             "§4.10 the uncancelled form's entry list carried the control's VALUE: /api/didsubmit's `ok` is "
             "not `rs`. Asked of this record's own param because `\"rs\"` unscoped was two bytes any other "
             "statement could answer, and the form reaching its action is the clause above it");
    for (unsigned ai = 0; ai < sizeof(NODE_ALGOS) / sizeof(NODE_ALGOS[0]); ai++)
        fold_row(&nodealgo_tt, &nodealgo_why,
                 emitted_record_has(js, NODE_ALGOS[ai][0], NODE_ALGOS[ai][1]), NODE_ALGOS[ai][0]);
    /* §8.1.4.6'S ERROR-REPORTING-MODE GUARD, READ FROM THE OUTSIDE — the half `/api/reporterrormode` cannot
     * see. That rung asserts the inner `reportError` fired NOTHING and returned `undefined`; this one asserts
     * the consequence that makes the guard observable to a page at all, which is that the inner exception is
     * REPORTED. Both are facts about one condition, and a build that skipped the fire and then ALSO swallowed
     * the exception would pass the inside rung and fail this one — which is precisely the regression a
     * fixture with only the inside rung cannot distinguish from correct behaviour.
     * IT IS NOT A NEW CAPABILITY AND WAS NOT A NEW DEFECT. This announcement has been in every run of this
     * fixture, counted as `1 UNSTAGED UNCAUGHT PAGE ERROR` because the edge table declared no pair for it, so
     * what landed here is a row where a standing unexplained line was — which is the better trade by this
     * file's own rule: a declaration EXCUSES an error and a row CHECKS it, and the two cost the same. */
    const TfErrEdges *e_remode = tf_err_edges("reentrant");
    const char *remodereport_why = NULL;
 int remodereport_tt = 1;
    fold_row(&remodereport_tt, &remodereport_why, e_remode->stands > 0,
             "NOT REACHED: the stream never announced `reentrant`, so the exception the INNER `reportError` "
             "was handed went unreported — HTML §8.1.4.6 \"Runtime script errors\" encloses the whole fire in "
             "\"if global is not in error reporting mode\", so a call made from inside an `error` listener "
             "offers no listener the chance to cancel and reaches the report with notHandled still true. An "
             "absent announcement is therefore either the inner call not running at all — which "
             "`/api/reporterrormode`'s own rung would also fail — or this engine swallowing an exception the "
             "standard reports");
    fold_row(&remodereport_tt, &remodereport_why, e_remode->retracted == 0,
             "the stream printed a CORRECTION for `reentrant` — a reported exception is not a rejection and "
             "has no handler that could arrive later, so a retraction here is this engine withdrawing a "
             "report §8.1.4.6 requires it to make");
    fold_row(&remodereport_tt, &remodereport_why, e_remode->stands_here == e_remode->stands,
             "`reentrant` was announced from an address that is NOT this document's own — the value is "
             "constructed and reported by a listener this document installs, so §8.1.4.6's throw site is this "
             "document and a different one means the position was derived from something other than the "
             "reported value's own backtrace");
    fold_row(&remodereport_tt, &remodereport_why, tf_err_listed(js, "pageErrors", "reentrant"),
             "the stream announced `reentrant` and the result document does not carry it in `pageErrors` — "
             "the two routes disagree about an error that stands, and a consumer reading only the document "
             "would be told this page reported nothing");
    /* FIVE INDEPENDENT SPEC SENTENCES UNDER ONE NAME, FOLDED so the 0 names which one. They are five different
       components and five different endpoints, so a bare `&&` chain printed one byte for five findings — the
       same count-with-no-name-in-it this file's own banner refuses one level up.
       EACH SUB-ROW'S OWN TEXT IS WHAT TRAVELS, not a summary of it written here. A one-line restatement at
       this level is a SECOND copy of the sub-row's claim, and the copy is the one that rots — it also cannot
       carry what the sub-row now separates, which is "the statement never ran" against "it ran and answered
       wrongly". Forwarding the inner `why` is sound because a 0 row always carries one, and `fold_row`'s own
       DCHECK is where that is asserted rather than assumed. */
    const char *domidl_why = NULL;
 int domidl_tt = 1;
    fold_row(&domidl_tt, &domidl_why, domproto_tt, domproto_why);
    fold_row(&domidl_tt, &domidl_why, cdnull_tt,   cdnull_why);
    fold_row(&domidl_tt, &domidl_why, tcnull_tt,   tcnull_why);
    fold_row(&domidl_tt, &domidl_why, nodeval_tt,  nodeval_why);
    fold_row(&domidl_tt, &domidl_why, tcset_tt,    tcset_why);
    /* §State-isolation's PER-FLOW COW DELTA OVER THE EDGE THE DELTA CANNOT SEE — the `nwisoel` statement,
       whose own banner in HTML_COLD holds the four-state verdict table these two rows are one reading of.
       THE `ok` IS THE ABSENCE OF A `-sees-` PATH, AND THE ASYMMETRY IS WHAT KEEPS THIS OFF THE FURNITURE
       LIST. A `-sees-` record is emitted only by an arm that RAN and found an expando it never wrote, so the
       record's own presence proves BOTH arms reached the statement — the first to arrive always reads
       undefined — and a red here is therefore a SCORED leak that can never be a reading about the schedule.
       THE GREEN DIRECTION IS THE WEAK ONE AND IS STATED AS SUCH rather than patched: an absence satisfies it
       identically to a fix, which is §Testing's prediction-of-an-absence, and `/api/nwiso/reach` is the
       reachability witness that separates the two. It is deliberately NOT folded in — folding it would make
       this row RED on any session that does not reach the statement, which is the furniture the statement's
       author declined to land and which this row exists to avoid re-creating.
       WHOLE-DOCUMENT AND UNSCOPED ON PURPOSE: both clauses are NEGATIVE, where a needle can only fire EARLY
       (a superstring makes it unable to pass, never unable to fail), which is the sign this file's own
       `strstr` rule names as correct for the whole-document form — and each is wrapped in its own JSON
       quotes, so it is a whole-token match besides. */
    /* §4.2.4'S VALUE SEAM, AS A TWO-RUNG LADDER, AND THE RUNGS ARE ENTAILED. `byid-seam-reach` is the
       statement having run at all and `byid-seam` is the fork having been taken, so the lower rung is implied
       by the upper one and the LOWEST 0 is the localisation — which is the whole reason this is two rows and
       not one. A folded row would read 0 for "the document never reached the statement" and for "the seam
       decided one arm" alike, and those take opposite work: the first is a schedule reading and the second is
       a defect in core/dom/node.c's byid_id_is.
       WHY `isnot` IS THE REACHABLE ONE rather than an arbitrary choice of control: it is outcome 0, so it is
       the ordinary completion the parent keeps, AND it is the answer every build gave before the seam
       existed — the tree holds concolic_shape_c's display shape for a concolic attribute write, so the
       comparison was against `{location.hash}.slice(1)` and answered false. A build with the seam compiled out
       therefore reads `reach 1 / seam 0`, which is a scored pre-seam reading and not a lost statement.
       THE UPPER RUNG IS BANDED BY THE LOWER, so a session that never reached the statement reports the row as
       unaskable rather than as red — the furniture `#nwisoel`'s author declined to land. */
    int byid_seam_reach = param_value_is(js, "/api/byidseam", "arm", "isnot");
    int byid_seam       = param_value_is(js, "/api/byidseam", "arm", "is");
    const Probe rows[] = {
        /* THE SAME QUESTION ONE MEMBER OVER: a gate the bundle asks of the DOM rather than of the navigator. */
        { "cl-unknown-ran", clunk_ran_tt, "/api/clunknown", SESS_EXPLORE },
        { "cl-unknown-src", clunk_src_tt, "/api/clunknown", SESS_EXPLORE },
        { "cl-unknown", clunk_tt, "/api/clunknown", SESS_EXPLORE },
        { "listener-options", aelunk_tt, "/api/aelunk", SESS_EXPLORE, aelunk_why },
        /* WEB IDL §3.2.3 boolean OVER UNKNOWN INPUT — one row per ROUTE to the one conversion, plus the
           control that says the fork is not firing on values the page determined. */
        { "bool-arg", boolarg_tt, "/api/boolarg", SESS_EXPLORE, boolarg_why },
        { "bool-reflect", boolattr_tt, "/api/boolattr", SESS_EXPLORE, boolattr_why },
        { "bool-stepmachine", boolclone_tt, "/api/boolclone", SESS_EXPLORE, boolclone_why },
        { "bool-concrete", boolctl_tt, "/api/boolctl", SESS_EXPLORE, boolctl_why },
        { "dom-idl", domidl_tt, "/api/protoid", SESS_EXPLORE, domidl_why },
        { "node-algo", nodealgo_tt, "/api/nodeconst", SESS_EXPLORE, nodealgo_why },
        /* …AND THE SECOND DOCUMENT-RAISED ONE, whose address column is the document's for the same reason. */
        { "remode-report", remodereport_tt, "https://x.test/p", SESS_EXPLORE, remodereport_why },
        { "add-fork", addfork_tt, "/api/addfork", SESS_EXPLORE, addfork_why },
        { "add-number", addnum_tt, "/api/addnum", SESS_EXPLORE, addnum_why },
        { "add-string", addstr_tt, "/api/addstr", SESS_EXPLORE, addstr_why },
        { "idl-enum-setter-ignores", scrign_tt, "/api/scrign", SESS_EXPLORE, scrign_why },
        /* §4.2.4's id comparison asked about an element whose `id` is a source. The lower rung FIRST, which
           is this table's own reading convention and what lets the gate below resolve. Keyed on the fetch
           this statement makes, which is the needle that says the document carrying it is this one. */
        { "byid-seam-reach", byid_seam_reach, "/api/byidseam?arm=", SESS_EXPLORE,
          "no `/api/byidseam?arm=isnot` record: the statement that writes a source into `#bidseed`'s `id` and "
          "then calls getElementById did not run, or ran and emitted nothing. That is a reading about the "
          "SCHEDULE and not about core/dom/node.c's value seam — `isnot` is outcome 0 and is also the answer "
          "every build gave before the seam existed, so its absence is the statement missing rather than the "
          "fork missing" },
        { "byid-seam", byid_seam, "/api/byidseam?arm=", SESS_EXPLORE,
          "`/api/byidseam?arm=is` is absent while `arm=isnot` is present: the walk met an element whose `id` "
          "THIS FLOW HAS NOT DETERMINED and DECIDED the comparison instead of forking it, so the world in "
          "which that source is `bidwant` was deleted along with every endpoint and sink behind "
          "`getElementById('bidwant').…`. core/dom/node.c's byid_id_is is the seam: check that "
          "attr_value_concolic answers a concolic for the `id` attribute (the `setAttribute('id', bidu)` "
          "stores it there), and that concolic_pin_bytes answers NULL "
          "— a non-NULL pin DECIDES the comparison correctly and legitimately, and would mean this flow's own "
          "predicate had already fixed the hash, which nothing in this statement does",
          .gate = "byid-seam-reach" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_dom);
