#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `platform` document. */
static void probes_platform(const char *js, Probe *tab, int *n) {
    /* The platform document's algorithms, each asked inside its own endpoint's record as NODE_ALGOS's are. */
    static const char *const PLATFORM_ALGOS[][2] = {
        { "/api/docnode",     "isnode"  },   /* Document IS a Node: nodeType 9, and contains() walks */
        { "/api/rootnode",    "isroot"  },   /* the option read parked on a page getter and resumed */
        { "/api/deepequal",  "isdeep"  },   /* …and a nested chain of it, parking at every pair */
        { "/api/normalize",   "AB"      },   /* two Text children merged into one */
        { "/api/insertbefore","isfirst" },
        { "/api/connected",   "isconn"  },
        /* the four arms of compareDocumentPosition the disconnected assertion never reached */
        { "/api/posbits",    "containedby" },
        /* normalize's inner run: 3 children left (the merged text, the <hr>, the merged tail), and the two
           merged strings are the 40 digits and the 5 z's — an off-by-one in the run gives a shorter one */
        { "/api/normrun",    "0123456789012345678901234567890123456789" },
        { "/api/event",       "isevent" },   /* new Event(type, EventInit) with a dictionary getter */
        { "/api/evcancel",    "iscancel"},   /* preventDefault over the canceled slot */
        { "/api/dispatch",    "isdispatch"},/* §2.9 synchronous dispatch, suspended inside a listener */
        { "/api/stopimmediate", "isstop" },
        { "/api/handler",     "ishandler"},  /* §8.1.7 the handler slot keeps its position */
        { "/api/handlernull", "isnull"  },
        { "/api/onglobal",    "isglobal"},   /* the mixins land on window and Document too */
        { "/api/iface2",     "isiface2"},   /* HTML's element-interface table, up the whole chain */
        /* HTML §3.2.2's steps, read off the class string the element actually carries. Every one of these six
           answered HTMLUnknownElement while the table held 71 of the standard's 141 rows and the resolver ran
           steps 4, 6 and 7 only, so the expected string is also the one that names which step is missing. */
        { "/api/ifacestep",
          "HTMLElement-HTMLElement-HTMLProgressElement-HTMLPreElement-HTMLUnknownElement-HTMLUnknownElement" },
        /* step 6's predicate is §4.13.3's five requirements and not a hyphen search */
        { "/api/ifacecename", "HTMLElement-HTMLUnknownElement-HTMLUnknownElement" },
        /* the namespace gate, and the named residual behind it: DOM §4.5's default, not SVGAElement */
        { "/api/ifacesvgns",  "Element" },
        /* §4.6.3: `a.href` is NOT the attribute — it RESOLVES against the document base and re-serialises, so
           `fetch(ia.href)` after `ia.href = '/api/reflected?v=isreflect'` requests the ABSOLUTE URL. This
           expected the relative one, which is what an attribute MIRROR answers and what a browser does not;
           the mirror is gone and the recorded endpoint is the resolved address. */
        { "https://x.test/api/reflected",  "isreflect"},
        { "/api/reflect2",   "isreflect2"},
        { "/api/reflectbool","isbool"  },   /* presence-based booleans, and removeAttribute */
        /* §2.6.1's URL reflection, which the audit cannot measure: absolute on read, raw in the attribute,
           path-relative resolved against the document's path, and an unparseable value read back verbatim. */
        { "/api/refurlabsent", "isempty" },
        { "/api/refurl",       "isabs"   },
        { "/api/refurlrel",    "isrel"   },
        { "/api/refurlbad",    "israw"   },
        { "/api/refurlproto",  "isone"   },
        /* §2.6.1's unsigned long: the range and the default are separate steps, overflow clamps rather than
           falling to the default, and the SETTER does neither. */
        { "/api/ulabsent",   "isdflt"   },
        { "/api/ulrange",    "isrange"  },
        { "/api/uldflt",     "isdflt2"  },
        { "/api/uloverflow", "isclamp"  },
        { "/api/ulset",      "isnoclamp"},
        { "/api/ulwindow",   "isdefaultwritten" },
        { "/api/ulmin",      "ismin"    },
        /* §4.10.13's current value and §4.10.14's low-bounded high boundary, as ONE token whose four numbers
           no other reading of either section produces: the value of the progress bar reads 5 here and the
           current value reads 2, and a high boundary clamped into [minimum, maximum] reads 2 where the
           section's own lower bound gives 8. */
        { "/api/gaugeorder", "2-1-8-5" },
        /* THE DERIVATIONS, ASSERTED AS TWO ROWS PER ENDPOINT BECAUSE THE CLAIM IS THAT BOTH OPERANDS ARE
           NAMED. Each read is computed from unknown external input on two attributes at once, so its shape
           must carry BOTH holes; a one-operand derivation renders exactly one of them and passes whichever
           row happens to name the operand it picked. No single row can say that, which is why there are
           four — and why the token is the HOLE and not a whole shape, which is composed by the sources'
           own spellers and is not this fixture's claim to make. */
        { "/api/gaugepos",   "{num}"   },   /* §4.10.13's maximum value, from the `max` attribute */
        { "/api/gaugepos",   "{state}" },   /* …and the `value` attribute, which the same read divides */
        { "/api/gaugemid",   "{state}" },   /* §4.10.14's minimum value, one half of the midpoint */
        { "/api/gaugemid",   "{num}"   },   /* …and the maximum value, the half a one-operand mint dropped */
        { "/api/click",      "isclick" },   /* §3.2.2 click() through the one dispatch machine */
        { "/api/cascade",    "isspec"  },   /* specificity beats document order — the cascade, not a list */
        { "/api/cssinline",  "isinline"},   /* inline layers over the author cascade */
        { "/api/cssua",      "isua"    },   /* the UA default, the initial value, and "" off the tree */
        /* css-fonts-4 §2.5's computed font-size, and css-values-4 §6.1.1's two font-size-relative units. The
           `larger`, the `150%` and the `1.5em` INSIDE font-size are all a ratio of the PARENT's size, while
           the `2em` in a margin is a ratio of the element's OWN — §6.1.1's font-affecting rule is the whole of
           the difference. /api/fontroot has no token: its base is CSS_ENV_DEFAULT_FONT_SIZE, so what it proves
           is that a `rem` on the root resolved against the INITIAL size instead of recursing into itself. */
        { "/api/fontsize",   "isfs"    },
        { "/api/fontrem",    "isrem"   },
        { "/api/cssset",     "isset"   },   /* writes land in the style attribute, [SameObject] holds */
        { "/api/cssdel",     "isdel"   },
        /* §6.6.1's `getter CSSOMString item(unsigned long index)` — the GETTER half, which is a lookup and not
           the method. Both entries have to hold: /api/cssidx reads the positions, the supported-property-index
           boundary (undefined and `!(3 in style)` where item(3) is the empty string), the array-index-property
           -name parse and Web IDL §3.7.9's @@iterator; /api/cssidxlive is what a snapshot taken at mint fails,
           because the indices shift when a declaration is removed. */
        { "/api/cssidx",     "isidx"   },
        { "/api/cssidxlive", "islive"  },
        { "/api/cssro",      "isro"    },   /* a computed declaration throws rather than silently ignoring */
        { "/api/dclbubble",  "isdcl"   },   /* the ENGINE's own fire walks the same path to the window */
        { "/api/abortsync",  "issync"  },   /* §3.2 abort() has run its listeners before it returns */
        { "/api/abortonce",  "isonce"  },   /* and a second abort() fires nothing */
        /* Web IDL §3.2.25 Union types step 4 at a `(boolean or D)` position, and the member-type half beside
           it. The token is a TEN-STEP TRANSITION SEQUENCE and not a boolean because each defect changes a
           different subset of it: the omitted and null rows are step 4's, the `{}` rows are
           IDL_BOOLEAN_NO_DEFAULT's, and the four explicit-boolean rows are the controls that refuse an engine
           which simply ignores `force`. A failure reports the sequence it actually produced. */
        { "/api/toggleforce", "istoggle" },
        { "/api/celife",     "isce"    },   /* §4.13 connectedCallback ran — code nothing else calls */
        { "/api/ceearly",    "isearly" },   /* the retroactive upgrade, and the wrapper's identity surviving */
        { "/api/ceasync",    "ceAWAIT" },   /* the reaction is a flow: it parked at a loop and at an await */
        { "/api/cename",     "issyntax"},   /* §4.13.3 a name with no hyphen is refused */
        /* …and the three requirements that refusal cannot speak for, told apart by the REASON the one
           SyntaxError carries. A row that only checked the throw stays green with these clauses deleted. */
        { "/api/cereserved", "SyntaxError-isreserved" },
        { "/api/ceupper",    "SyntaxError-isupper" },
        { "/api/celocal",    "SyntaxError-islocal" },
        /* …and the ACCEPTANCE no refusal can prove: an astral code point is a legal custom element name,
           because §4.13.3's first bullet is DOM §1.4's predicate and not a character class. */
        { "/api/ceuni",      "isuni"   },
        { "/api/ceget",      "isget"   },
        { "/api/ceext",      "isext"   },   /* a DOMString dictionary member, read AND coerced as requests */
        { "/api/cedeep",     "isdeep"  },   /* the insertion steps walk the SUBTREE, and insertBefore runs them */
        { "/api/cegone",     "isgone"  },   /* …and the removing steps run disconnectedCallback */
        { "/api/ceattr",     "data-w"  },   /* attributeChangedCallback, for the OBSERVED name only */
        { "/api/serialize",  "%3Cp%20class%3D%22q%22%3Ehi%3Cbr%3E%3C%2Fp%3E" },   /* §8.4, and `<br>` is void */
        { "/api/mixin",      "%3Cli%3E%3C%2Fli%3E%3Chr%3E%3Cli%3E%3C%2Fli%3E%3Cem%3E%3C%2Fem%3Etail" },
        { "/api/mixin2",     "%3Chr%3E%3Cli%3E%3C%2Fli%3E%3Cb%3E%3C%2Fb%3Etail" },
        { "/api/mixin3",     "%3Cspan%3E%3C%2Fspan%3E" },
        { "/api/variadic",   "%3Cli%3E%3C%2Fli%3En1770abcdefg" },   /* nine arguments, one a page toString */
        /* §4.2.6 moveBefore / §4.2.3 move — the three rows of the one block above. */
        { "/api/movebefore",      "ismoved" },       /* the reorder, and `moveBefore(n, n)` as a no-op */
        /* move's SIX validity steps where they diverge from pre-insert's eleven: step 1 first (which is why
           the fragment reads HierarchyRequestError and not step 4's), then step 3, then step 4's doctype. */
        { "/api/movebeforethrow",
          "HierarchyRequestError%3AHierarchyRequestError%3ANotFoundError%3AHierarchyRequestError" },
        { "/api/movebeforece",    "ispreserved" },   /* connectedMoveCallback ONLY — not the c/d pair */
        /* HTML §4.13.6 "Custom element reactions"' `enqueue a custom element callback reaction` list, step 3 —
           the ALGORITHM is named because MORE THAN ONE list in that section has a step 3, so a bare
           sub-number there is the unfalsifiable kind (every candidate reading confirms it) rather than the
           wrong kind; the count behind that is stated ONCE, at the `move-throw` ladder. The
           SAME move for a class with no connectedMoveCallback. `pair` is step
           3.4's synthesis in order (append 'c', move 'd' then 'c'); `none` is step 3.3's return, which
           enqueues nothing; `abandon` is 3.4.1's rethrow ending the synthesized callback, so 3.4.2 does not
           run and the trace stops at 'd' — 'cdc' there would be two queued reactions instead of one. */
        { "/api/movebeforesyn", "cdc-0-cd-moved" },
        /* DOM §4.9's ID at BOTH named doors, as two rows over one statement: `isidnshas` is the reachability
           witness (a plain `id` is found before and after, so its absence is the statement missing) and
           `isidnsns` is the claim — an element whose only `id`-named attribute is in a non-null namespace has
           no ID, so §4.2.4 and §4.2.10.2 must both answer null for it. */
        { "/api/idns",       "isidnshas" },
        { "/api/idns",       "isidnsns" },
        /* §4.2.10.2's step 1 and its step-2 namespace clause, as three rows over one statement: `isnsctl` is
           the reachability witness AND the proof the `name` clause still matches (an engine that stopped
           matching `name` altogether would satisfy the other two), `isnskey` is the empty-key answer that
           §4.9's unset step cannot supply, and `isnsns` is the element's-namespace gate. */
        { "/api/namedsteps", "isnsctl" },
        { "/api/namedsteps", "isnskey" },
        { "/api/namedsteps", "isnsns" },
        /* §4.2.6 installed from ONE place: Document gets the reads it never had, and the lookups scope to
           whichever node they were called on rather than to the global document */
        { "/api/parentmixin", "scoped" },
        /* §4.7's interface, its two mixins, and §4.12.3's [SameObject] content */
        { "/api/fragment",   "content" },
        /* the upgrade is done by the time appendChild returns, and one insert ran 121 elements' steps */
        { "/api/insertsteps", "121" },
        /* 17 <li>, 17 <b>, the tail element's class, and 448 bytes of markup = 448 suspensions in one parse */
        { "/api/bigparse",   "448" },
        /* one JS object per node, over 34 of them reached two different ways */
        { "/api/nodeident",  "same" },
        /* 3 <i>, 2 with class a, 1 with both, 4 elements — then one more of each after an insert */
        { "/api/byname",     "4:3:2:5" },
        /* Text nodes only: the comment and the <template>'s content are both absent from `aBc` */
        { "/api/textwalk",   "aBc" },
        /* §4.2.6 scoped matching, the SyntaxError all four members owe, and closest's inclusive walk */
        { "/api/scopesel",   "SyntaxError:SyntaxError" },
        /* §3.2.2's mapping both ways, its two refusals, [SameObject], and the deleter */
        { "/api/dataset",    "roleName,userId,x" },
        /* the map, its iterator, the value setter, the NotFoundError, and an Attr's node identity */
        { "/api/attrs",      "node" },
        /* 1 form -> 2 after an insert (live), the two hrefs, and a fragment that empties when appended */
        { "/api/docshort",   "/l1,/l2" },
        /* the index cache: forwards, backwards, and shifted by a front insertion between two reads */
        { "/api/idxcache",   "shifted" },
        { "/api/adjacent",   "%3Ci%3Ebb%3C%2Fi%3E%3Cp%3ET%3Cb%3Eab%3C%2Fb%3E%3Cu%3Ebe%3C%2Fu%3E%3Cq%3E%3C%2Fq%3E%3C%2Fp%3E%3Cs%3Eae%3C%2Fs%3E" },
        { "/api/fragctx",    "%3Ctd%3Ecell%3C%2Ftd%3E" },   /* §13.4: parsed in the ROW's context */
        { "/api/outerset",   "%3Ch1%3Ereplaced%3C%2Fh1%3E" },
        { "/api/adjbad",     "issyn"   },
        { "/api/heading",    "%3Ch1%3Ea%3C%2Fh1%3Etail" },   /* the heading CLOSES; `tail` is its sibling */
        /* §4.10 the walk LEAVES THE TREE for `<template>`'s content fragment and comes back, twice over. */
        { "/api/template",   "%3Ctemplate%3E%3Ci%3Ex%3C%2Fi%3E%3Ctemplate%3E%3Cb%3Ey%3C%2Fb%3E"
                                 "%3C%2Ftemplate%3Ez%3C%2Ftemplate%3Eafter" },
        { "/api/serdeep",    "64" },   /* 64 open, 64 close, the text once — 128 suspensions in one walk */
        /* §4.5's importNode. `impstayed` is the row's LAST token and is the one that separates an import from
           an adopt: the source is still in the document it came from, which an adopt would have moved. */
        { "/api/importdeep", "impstayed" },
        { "/api/importdeep", "%3Cp%20class%3D%22a%22%3Ex%3Cb%3Ey%3C%2Fb%3E%3C%2Fp%3E%3Ci%3Ez%3C%2Fi%3E" },
        /* step 1's two node kinds and the declaration's §3.2.15 refusal, in order */
        { "/api/importthrow", "NotSupportedError,NotSupportedError,TypeError" },
        { "/api/importreg",  "impscoped,impown" },
        /* a template's TWO child lists. The clone copies both — 1 ordinary child in, 1 out, and it is the <u>.
           The serialisation shows only the content, which is §13.3 replacing the template with its contents. */
        { "/api/tplboth",    "1:1" },
        { "/api/rejevent",  "isrej"   },   /* §8.1.4.7's cancelable event reached a page listener */
        { "/api/prereq",    "isreq"   },   /* a `required` dictionary member, enforced by the declaration */
        { "/api/prector",   "isctor"  },
    };
    const char *platalgo_why = NULL;
 int platalgo_tt = 1;
    /* The whole-document negative over this document's `wrong` tokens, as node-algo's is over its own; the
       message carries the record text before the first one, so the statement is named. */
    {
        static char wrongat[1400];
        const char *w = strstr(js, "wrong"), *api = w;

        while (api && api > js && memcmp(api, "\"/api/", 6) != 0) api--;
        if (w)
            snprintf(wrongat, sizeof wrongat, "a statement recorded `wrong` (or `-wrongreason`), in the record "
                     "%.*s", (int)(w - api + 12 < 1300 ? w - api + 12 : 1300), api);
        fold_row(&platalgo_tt, &platalgo_why, w == NULL, wrongat);
    }
    /* §4.13: the async reaction's loop ran to its END across the preempts, not to some suspended partial. */
    fold_row(&platalgo_tt, &platalgo_why, !!strstr(js, "\"44850\""),
             "§4.13 the async reaction's loop ran to its END across the preempts");
    /* The uncaught DOMException is NAMED in the report, not "an object with no own name/message". */
    fold_row(&platalgo_tt, &platalgo_why, !!strstr(js, "SyntaxError: not a valid custom element name"),
             "an uncaught DOMException is NAMED in the page-error report");
    /* …AND THE THREE SHAPES THAT ARE NOT A DOMException AND KEEP THEIR NAME SOMEWHERE AN OWN-PROPERTY READ
       CANNOT SEE. One row each, never folded into one clause, because they are three different derivations and
       a single 0 over them would name none: the PROTOTYPE accessor (a framework's error class), the error KIND
       on a prototype (every ECMAScript error), and an OWN accessor on a hand-built reason. The last of those
       also proves the reporter did NOT CALL the getter — a description that ran the page's code on the path
       that reports the page's error would be the one thing this surface must never do.
       THE PROXY HAS NO ROW OF ITS OWN BECAUSE IT CAN HAVE NONE: its description is a CLASS read, so it carries
       no token nothing else could produce, and a row asserting a string two shapes can answer would be the
       assert whose two sides cannot disagree. What it gets instead is the NEGATIVE below plus the fact that
       `TypeError: nonameKind`, rejected after it in the same script, is reported at all. */
    fold_row(&platalgo_tt, &platalgo_why, tf_err_listed(js, "pageErrors", "NonameProto"),
             "§8.1.4.6 a thrown object whose `message` is a PROTOTYPE accessor is reported as an anonymous "
             "object — its CONSTRUCTOR's name is a data property and names it");
    fold_row(&platalgo_tt, &platalgo_why, tf_err_listed(js, "pageErrors", "TypeError: nonameKind"),
             "§8.1.4.6 an uncaught TypeError is reported without its KIND — `name` lives on the prototype, so "
             "an own-property read sees the message alone and every error kind collapses into its text");
    fold_row(&platalgo_tt, &platalgo_why, tf_err_listed(js, "pageErrors", "nonameOwnAcc"),
             "§8.1.4.6 a reason whose own `message` is an ACCESSOR is not reported by the own `name` beside "
             "it — that read used to be a dev ABORT, so a page held a switch over this engine");
    fold_row(&platalgo_tt, &platalgo_why, !tf_err_listed(js, "pageErrors", "nonameGetterRan"),
             "§8.1.4.6 the reporter CALLED the page's `message` getter — a description that runs the code that "
             "went wrong is the one thing a host reporting an error may not depend on");
    fold_row(&platalgo_tt, &platalgo_why, !tf_err_listed(js, "pageErrors", "nonameTrapRan"),
             "§8.1.4.6 the reporter ran a thrown PROXY's trap — every own-property query on a Proxy is the "
             "page's handler, and the report path has no flow base to run one on");
    fold_row(&platalgo_tt, &platalgo_why,
             tf_err_listed(js, "pageErrors", "a function named `nonameFnNamed` was thrown, defined at "),
             "§8.1.4.6 a thrown FUNCTION is not described by its definition site — with no message and no frames "
             "that site is the only thing a reader can open");
    fold_row(&platalgo_tt, &platalgo_why,
             tf_err_listed(js, "pageErrors", "an anonymous function was thrown, defined at "),
             "§8.1.4.6 a thrown ANONYMOUS function is not reported — its empty `name` composed an empty "
             "description, and the report drops a value it has nothing to say about");
    fold_row(&platalgo_tt, &platalgo_why, !tf_err_listed(js, "pageErrors", "no own name/message"),
             "§8.1.4.6 some reported value still degenerates to the anonymous description — the row that was "
             "the LARGEST in a real application's page errors and named none of them");
    /* §8.4 outerHTML is the same serialiser over the element ITSELF — its own tag and attributes included. */
    fold_row(&platalgo_tt, &platalgo_why,
             !!strstr(js, "%3Csection%20data-k%3D%22v%22%3E%3Cp%20class%3D%22q%22%3Ehi%3Cbr%3E%3C%2Fp%3E%3C%2Fsection%3E"),
             "§8.4 outerHTML serialised the element ITSELF, tag and attributes included");
    /* §4.13.3: the old value, the new one, the removal's null — and NOTHING for the unobserved attribute. */
    /* THE OLD VALUE AND THE NEW ONE ARE TWO PARAMS OF ONE RECORD. The callback fetches `?n=&o=&v=`, so the
       second `setAttribute` puts `first` on `o` and `second` on `v` — and asked as two whole-document
       existences the pair could be answered by ANY statement carrying either word, including one record
       carrying both on the SAME param, which is precisely the reading (old and new arrived separately) the
       row exists to make. */
    fold_row(&platalgo_tt, &platalgo_why, param_value_is(js, "/api/ceattr", "o", "first"),
             "§4.13.3 attributeChangedCallback did not see the OLD value: /api/ceattr's `o` does not carry "
             "`first`");
    fold_row(&platalgo_tt, &platalgo_why, param_value_is(js, "/api/ceattr", "v", "second"),
             "§4.13.3 attributeChangedCallback did not see the NEW value: /api/ceattr's `v` does not carry "
             "`second`");
    fold_row(&platalgo_tt, &platalgo_why, !strstr(js, "data-ignored") && !strstr(js, "\"nope\""),
             "§4.13.3 the UNOBSERVED attribute produced no reaction");
    /* §8.1.4.7: the rejection handled a microtask later is NOT reported. */
    fold_row(&platalgo_tt, &platalgo_why, !strstr(js, "rejHANDLED"),
             "§8.1.4.7 the rejection handled a microtask later is NOT reported");
    /* …and the one a listener CANCELLED is not reported either — the page answered for it. */
    fold_row(&platalgo_tt, &platalgo_why, !strstr(js, "rejCANCEL"),
             "§8.1.4.7 the rejection a listener CANCELLED is not reported");
    for (unsigned ai = 0; ai < sizeof(PLATFORM_ALGOS) / sizeof(PLATFORM_ALGOS[0]); ai++)
        fold_row(&platalgo_tt, &platalgo_why,
                 emitted_record_has(js, PLATFORM_ALGOS[ai][0], PLATFORM_ALGOS[ai][1]), PLATFORM_ALGOS[ai][0]);
    /* The arms of importNode's `(boolean or ImportNodeOptions)`: omitted is 0 children, `{}` is 2, `{selfOnly:
       true}` is 0, explicit `true` is 2. An engine that read the omitted call as the dictionary arm answers
       `no=2` and every other digit the same, so the claim is all five params of the one statement, each the
       only value its param carries. A record lists its params apart, so no query-string needle can ask it. */
    fold_row(&platalgo_tt, &platalgo_why,
             param_value_only_all(js, "/api/importarm", "no", "0") && param_value_only_all(js, "/api/importarm", "dict", "2") &&
             param_value_only_all(js, "/api/importarm", "self", "0") &&
             param_value_only_all(js, "/api/importarm", "bool", "2") &&
             param_value_only_all(js, "/api/importarm", "attr", "impattr"),
             "/api/importarm");
    /* ---- §8.1.6.4 step 7.4: A REPORT THIS ENGINE TAKES BACK -------------------------------------------------
     *
     * THE FOUR STATES ARE FOUR ROWS AND NOT ONE, because they take four different actions. `node-algo` above is
     * one byte for every assertion folded into it, and this file already records what that costs a reader; a
     * retraction that silently stopped happening, one that fired with nothing to take back and one that erased
     * a report belonging to an occurrence nobody handled are three different defects on the retraction path,
     * and a single 0 over them would name none.
     *
     * EACH STATE IS ASKED OF BOTH ROUTES, BECAUSE NEITHER ROUTE CAN ANSWER IT ALONE. The DOCUMENT is per
     * MESSAGE and carries no count, so it separates `stands` from `was taken back` from `never recorded` and
     * nothing else. The STREAM is per (message, throw site) and carries both EDGES, so it is the only place
     * `reported twice and corrected once` differs from `reported once and never corrected`. A row that asked
     * one route would be a row that cannot see half of what it names.
     *
     * THE STREAM CLAUSES ARE RATIOS AND NEVER LITERALS. Forced multi-path execution runs the chunk in as many
     * flows as reach it, so an edge count is FLOW-COUNT × the per-flow figure — which is the scheduler's
     * answer and not this document's. What is invariant per flow is the RELATION between the two edges, and
     * that survives the multiplication: `stands == retracted` for a pair every report of which was taken back,
     * `stands > retracted` for one that was announced again after a correction, `retracted == 0` for one whose
     * row never fell to zero. A literal 2 would be a row about the frontier's shape wearing the latch's name. */
    /* THE ONE PAGE ERROR THIS DOCUMENT RAISES ITSELF, ASSERTED WHERE IT IS RATHER THAN RELOCATED.
     *
     * `x-throwmoved`'s `disconnectedCallback` throws on `moveBefore`, and that is the STANDARD's own
     * compatibility default rather than a defect: DOM §4.2.3's move step 24.3 enqueues a reaction, and
     * HTML §4.13.6 "Custom element reactions"' `enqueue a custom element callback reaction` list, step 3 —
     * the ALGORITHM is named rather than the sub-number left bare because MORE THAN ONE list in that section
     * has a step 3 — synthesizes a disconnected-then-connected body for a class declaring no
     * `connectedMoveCallback`. HTML §4.13.2.1 "Preserving custom element state when moved" states that
     * default in the standard's own words:
     * "by default, custom elements reset their state as if they were removed and re-inserted".
     * `connectedMoveCallback` is the author's OPT-IN out of that, so the throw is correct and the fixture owes
     * it an assertion, not a repair.
     * AND THE MISREADING IS NAMED HERE BECAUSE IT IS THE ONE A READER ARRIVES WITH — that `moveBefore` exists
     * so a node relocates WITHOUT the disconnect/reconnect pair, which makes a `disconnectedCallback` in its
     * frame list read as a fidelity defect and has been relayed as one. What the member makes a separate
     * primitive is the TREE EDIT: DOM §4.2.3 "Mutation algorithms"' move step 24.2 carries the note that it
     * "does not invoke the insertion steps or removing steps for inclusiveDescendant", which is what stops a
     * move destroying the state a remove-then-insert destroys. The CALLBACKS are the opposite default, by
     * §4.13.2.1's sentence above, and the engine reaching its own native member is the frame list SAYING so.
     * THE CENSUS BEHIND `MORE THAN ONE` LIVES HERE AND NOWHERE ELSE: the two sibling sites defer to this
     * paragraph rather than restate it, because they were three copies of one count that were wrong together,
     * which is the one shape no per-site reading can catch. Counting depth-1 `<ol>` elements between the
     * §4.13.6 and §4.13.7 headings of the document fetched from the registry's own `base` gives FIVE lists,
     * THREE of them carrying a step 3; the figure that stood at all three sites, EIGHT and FOUR, is wrong
     * against that document. What calibrates the count is not an argument here but a positive control: the
     * identical count reproduces the NINE this file states for DOM §4.2.3 exactly, and that sibling census is
     * right. Both repositories are shallow, so whether EIGHT was ever true is NOT ESTABLISHABLE from this
     * checkout and is not claimed. The CONCLUSION is untouched at three.
     * IT MAY NOT BE MOVED INTO A STAGED CHUNK, and this is measured rather than argued. `stages_page_error`
     * covers an ADDRESS, and the only address that could cover this throw is the document's own — which the
     * printer's paragraph refuses, because it would swallow every statement of a two-thousand-statement
     * program. The remaining relocation is into a chunk, and across five runs at the artifact stamped
     * 1d666bda every run printed exactly four page-error lines with the identical split: THREE staged
     * DECLARATIONS (cethrow.js, rejthrow.js, rejretract.js), printed from the table whatever happened, and
     * exactly ONE observed announcement — this one. Not one of the three staged chunks has ever raised its
     * error, and the rows that assert them — `rej-retract`, `rej-mute`, `rej-relapse`, `rej-count`,
     * `rej-nohandler`, `lazy` — read 0 in every run. Relocating this throw would move the only working
     * observation into a population that has produced none, and by the declaration's own contract that is not
     * a quiet loss: the chunk would carry a claim it does not meet, making a FOURTH row of a kind three are
     * already in.
     * WHY THE COUNT IS `> 0` AND NOT `== 1`: this table's own paragraph settles it — the counts are aggregated
     * over every flow that ran the statement, and how many that is is the scheduler's answer and never the
     * fixture's, so a literal would be a row about the frontier's shape. It reads 1 in all five runs measured
     * and that is a fact about those runs, not a claim this row is entitled to make.
     * AND THE ADDRESS IS THE HALF THE TOKEN CANNOT CARRY. `stands_here == stands` says every announcement of
     * this pair named THIS DOCUMENT as the throw site, which is what `report_exception_position`'s derivation
     * from the thrown value's own backtrace is FOR — a regression that reports a document throw from nowhere,
     * or from a chunk, passes a token check and fails this one. */
    const TfErrEdges *e_move = tf_err_edges("synmove");
    const char *movethrow_why = NULL;
 int movethrow_tt = 1;
    fold_row(&movethrow_tt, &movethrow_why, e_move->stands > 0,
             "NOT REACHED: the stream never announced `synmove`, so `x-throwmoved`'s disconnectedCallback "
             "did not throw on `moveBefore` — DOM §4.2.3 step 24.3 enqueues the reaction and HTML §4.13.6's "
             "`enqueue a custom element callback reaction` list, step 3, synthesizes the disconnected body "
             "for a class with no `connectedMoveCallback`, "
             "so an absent announcement is the move failing to run the reaction, never the move preserving "
             "state it is not asked to preserve");
    fold_row(&movethrow_tt, &movethrow_why, e_move->retracted == 0,
             "the stream printed a CORRECTION for `synmove` — an uncaught throw out of a custom-element "
             "reaction is not a rejection and has no handler that could arrive later, so a retraction here "
             "is this engine withdrawing a report the page's own code made");
    fold_row(&movethrow_tt, &movethrow_why, e_move->stands_here == e_move->stands,
             "`synmove` was announced from an address that is NOT this document's own — the throw is raised "
             "in a class this document defines, so §8.1.4.6 \"Runtime script errors\"' throw site is this "
             "document and a different one means the position was derived from something other than the "
             "thrown value's own backtrace");
    fold_row(&movethrow_tt, &movethrow_why, tf_err_listed(js, "pageErrors", "synmove"),
             "the stream announced `synmove` and the result document does not carry it in `pageErrors` — the "
             "two routes disagree about an error that stands, and a consumer reading only the document would "
             "be told this page raised nothing");
    /* The negative half of `declines-forced-pageerr`: a throw the page's own code raises on its observed path
       is the page's, so the provenance fold must not file it as this engine's exploration. */
    fold_row(&movethrow_tt, &movethrow_why, !tf_err_listed(js, "pageErrorsExplored", "synmove"),
             "`synmove` is in `pageErrorsExplored` — the page's own throw was filed as this engine's "
             "exploration, so solver/result.c read every occurrence of it as raised on a forced path; read "
             "result_page_error's provenance read and engine_prov_of_running_path");
    /* platform-turn-gap: no turn of this document holds the thread for a quantum between two offers
       (`sliceOverrunGapWork`). Its first turn is the classic program's compile, which offers a suspend point
       each budget period of work, so its stretch is a period plus one production step or codegen unit. */
    const char *gap_why = NULL, *gap_at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = gap_at ? strtol(gap_at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int gap_tt = 1;
    fold_row(&gap_tt, &gap_why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&gap_tt, &gap_why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: a compile stint ran a production "
             "step or a codegen unit longer than a quantum, or offered no suspend point each budget period");
    const Probe rows[] = {
        { "platform-turn-gap", gap_tt, "/api/docnode", SESS_EXPLORE, gap_why },
        { "platform-algo", platalgo_tt, "/api/docnode", SESS_EXPLORE, platalgo_why },
        /* THE UNSTAGED ONE, AND ITS ADDRESS COLUMN IS THE DOCUMENT'S BECAUSE THAT IS WHERE IT IS RAISED —
           the five rows above name a chunk, and naming one here would be the relocation this row exists to
           refuse. See its fold_row block for why staging it is measured to be wrong. */
        { "move-throw", movethrow_tt, "new Error('synmove')", SESS_EXPLORE, movethrow_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_platform);
