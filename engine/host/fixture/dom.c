#include "test_forced_rows.h"

/* The rows of the `dom` document. */
static void probes_dom(const char *js, Probe *tab, int *n) {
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
    for (unsigned ai = 0; ai < sizeof(NODE_ALGOS) / sizeof(NODE_ALGOS[0]); ai++)
        fold_row(&nodealgo_tt, &nodealgo_why,
                 emitted_record_has(js, NODE_ALGOS[ai][0], NODE_ALGOS[ai][1]), NODE_ALGOS[ai][0]);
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
    const Probe rows[] = {
        { "dom-idl", domidl_tt, "/api/protoid", SESS_EXPLORE, domidl_why },
        { "node-algo", nodealgo_tt, "/api/nodeconst", SESS_EXPLORE, nodealgo_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_dom);
