/* COOKIE STORE API §3 The CookieStore interface — the asynchronous read of the cookie store this agent already
 * has, over RFC 6265bis-22's jar in core/loader/cookie_jar.c.
 *
 * WHICH STANDARD THIS IS, BECAUSE IT MOVED. The Cookie Store API was developed in the W3C WICG and is now a
 * WHATWG Living Standard at https://cookiestore.spec.whatwg.org/, whose own intellectual-property boilerplate
 * records that move. Both old addresses 404 — wicg.github.io/cookie-store and w3c.github.io/webappsec-cookie-
 * store — so a reader correcting this URL from memory would break every citation below. Every citation in
 * this component is to the WHATWG document's section numbers.
 * THE BOILERPLATE IS PARAPHRASED HERE AND NOT QUOTED, AND THAT IS A RULE RATHER THAN A PREFERENCE. A
 * standard's front and back matter sits OUTSIDE every numbered section, so a section-keyed corpus cannot hold
 * it: a quoted run of it standing under this banner's §3 citation is checked against §3, is truthfully not
 * found there, and stays a finding for ever at a comment that is correct. That is the cry-wolf direction
 * CLAUDE.md rates worse than no citation at all — a permanent red teaches a reader to skim the category every
 * real finding sits in. So a sentence worth keeping from un-numbered matter is REPORTED, never quoted; only
 * text a section owns is quoted. Measured: this exact run was the single finding the cookiestore index
 * surfaced when it was added, and nothing at the site was wrong.
 *
 * WHAT THIS COMPONENT IS AND IS NOT. It is the whole of §3's four METHODS — §3.1's `get` and §3.2's `getAll`
 * over §7.1 "Query cookies", §3.3's `set` over §7.2 "Set a cookie" and §3.4's `delete` over §7.3 "Delete a
 * cookie" — and the §6.1 Window member that reaches them. §7.4 "Process changes" is this component's too and is
 * in process_changes.h, which states why it is its own file. What is NOT here is the `onchange` handler, which is
 * ONE member and the last of this API's subproblems; see the named residual in cookie_store.c.
 * THIS PARAGRAPH SAID §7.4 AND THE HANDLER WERE ABSENT TOGETHER AND THAT INSTALLING THE HANDLER WITHOUT §7.4
 * WOULD FLIP A PAGE'S `"onchange" in cookieStore` TRUE AND ABANDON NOTHING, AND IT IS REWRITTEN RATHER THAN
 * DELETED BECAUSE THE ORDER IT ARGUES IS THE DURABLE HALF. That argument was right and it is spent: §7.4
 * dispatches now, so the handler's true branch completes and what keeps it a separate landing is that it is a
 * separate member rather than a half of the dispatch.
 * THIS PARAGRAPH NAMED §5.1 "The CookieChangeEvent interface" AS ABSENT WITH THEM AND IS REWRITTEN RATHER THAN
 * DELETED, FOR THE REASON THE PARAGRAPH BELOW GIVES ABOUT ITS OWN TWICE-WRONG CLAIM: a reader who re-derives
 * the subproblem order from the query half landing first will group all three again. §5.1 is BUILT, in
 * core/events/cookie_change_event.c — it is an Event subclass, so it lives with the other Event subclasses and
 * is declared from core/events/event.c's list rather than from here, which is also why a reader arriving at it
 * never passes this header. It landed FIRST and alone because its own true branch COMPLETES: `new
 * CookieChangeEvent(…)` converts the page's dictionary and both attributes answer, where the handler's true
 * branch waits on a dispatch this engine does not yet perform.
 * THIS PARAGRAPH TWICE SAID A WRITER WAS UNBUILT AND IS REWRITTEN RATHER THAN DELETED, BECAUSE A READER WHO
 * RE-DERIVES THE SUBPROBLEM ORDER FROM THE QUERY HALF LANDING FIRST WILL RE-ADD EITHER CLAIM. It said §7.2 was
 * unbuilt, and then that §3.3 was; §7.2 is the algorithm BOTH writers reach — §7.3 step 4 is "Return the
 * results of running set a cookie with url, name, value, null, domain, path, "strict", partitioned, and 0" — so
 * it landed with `delete`, and `set` followed one diff later once its argument position had a declared type.
 * A reader who reads either sentence as "nothing writes this store" would build §7.2 a second time.
 * THIS SENTENCE USED TO NAME THE BLOCKER AS A REGISTRABLE-DOMAIN-SUFFIX PREDICATE THAT IS PRIVATE TO ANOTHER
 * COMPONENT, AND IT IS REWRITTEN RATHER THAN DELETED BECAUSE THE RETIRED HALF IS THE ONE A READER ACTS ON.
 * §7.2's step 12.3 does need that predicate, the predicate was private, and it is now
 * `registrable_domain_suffix_or_equal` in core/url/registrable_domain.h — whose own header names this
 * standard's step BY NAME as a second consumer. The extraction landed in the .c's header and left THIS file
 * asserting the privacy in the present tense, which is the direction that costs most: a reader opens the
 * header first (the .c's second line sends them here), is told the predicate cannot be reached, and either
 * stops or writes the second copy both files say must never exist. A stale blocker is not a stale label, it is
 * a standing reason not to do the work. RETIREMENT: this record goes when a blocker named in this component is
 * named by something a diff trips over rather than by prose in two files that can disagree.
 *
 * WHY THE JAR AND NOT A STORE OF ITS OWN. §2.2 "Cookie store" says the object is a view: this API and
 * `document.cookie` read ONE store, so a cookie written through either is a cookie the other reads. Two stores
 * would be two timelines wearing one name — the defect cookie_jar.h's header argues at length about one level
 * down, where the store was a realm's and an iframe's session token was invisible to its parent.
 *
 * THE VALUES IT HANDS A PAGE ARE CONCOLIC, through the same seam `document.cookie` uses and for the same
 * reason: a cookie is external input. See cs_item in cookie_store.c for which of the two strings is wrapped
 * and why the other is not. */
#ifndef ENGINE_HOST_BROWSER_CORE_COOKIE_STORE_COOKIE_STORE_H
#define ENGINE_HOST_BROWSER_CORE_COOKIE_STORE_COOKIE_STORE_H

#include "quickjs.h"
#include "core/url/url.h"

/* Declared ONCE PER AGENT; the per-realm install is declared from here through core/realm.h's one list. It also
   declares this component's §7.4 half — see process_changes.h, whose init and release this one reaches for the
   reason core/events/event.c reaches every Event subclass's: one row in core/platform.c, one declaration pass. */
void cookie_store_init(JSContext *ctx);
/* Agent teardown: the class and the declared ids are the agent's. */
void cookie_store_free(void);

/* ---- THE THREE ALGORITHMS §7.4 "Process changes" SHARES WITH §3's MEMBERS ----------------------------------
 *
 * Each of these was private while §3's four methods were its only caller, and each is declared now because §7.4
 * is a SECOND consumer of the same step rather than because a file wanted reaching into. That is the line
 * core/loader/cookie_jar.h draws for `cookie_jar_default_path` — "two standards share one definition and this
 * tree holds one implementation of it" — and the alternative at each is a second copy that can drift. */

/* §3.1 "The get() method" step 4's `settings's creation URL`, as the retrieval URI RFC 6265bis-22 §5.8.3
 * "Retrieval Algorithm" is computed against: THIS realm's document address. Returns false for a document with no usable
 * address; `*rec` is initialised either way and the caller ALWAYS frees it.
 *
 * FALSE IS A POSITIVE ANSWER AND NOT A FAILURE, which is what §7.4's second consumer reads it for. The cookie
 * store is reached for http(s) alone — the same condition HTML §3.1.4 "Resource metadata management"'s
 * cookie-averse test applies to `document.cookie` — so a Window sitting at `about:blank` has no request-host,
 * §5.8.3 step 3's requirements are not evaluable for it, and its observable change set is empty by that rather
 * than by a filter. §7.4 step 1 walks "every Window window" and this is how it skips one. */
bool cookie_store_request_uri(JSContext *ctx, UrlRecord *rec);

/* §7.1 "Query cookies"' `create a CookieListItem`, over one « name, value, identity » entry of the jar's
 * cookie-list — two members and no more, because step 3 returns «[ "name" → name, "value" → value ]» and that
 * standard's own Note records that the wider item of earlier drafts is gone. The VALUE is minted at the concolic
 * seam as the source the entry's identity names, unless this flow stored it from an unknown, and the name is
 * not; cookie_store.c's own comment at the body says why. */
JSValue cookie_store_list_item(JSContext *ctx, JSValueConst pair);

/* §6.1 "The Window interface"' "A Window has an associated CookieStore, which is a CookieStore" — THIS realm's,
 * which is the object §7.4 step 1.4 dispatches at. OWNED; the caller frees.
 *
 * IT EXISTS IN EVERY REALM THIS COMPONENT INSTALLED INTO, INCLUDING A NON-SECURE ONE, and that is not a gap in
 * the [SecureContext] gate. §3's interface and §6.1's member are both `[SecureContext]`, so Web IDL §3.3.13
 * "[SecureContext]" REMOVES the page's ROUTE to this object in a non-secure realm — `"cookieStore" in window` is
 * false there. What it does not remove is §6.1's associated CookieStore, which that section states
 * unconditionally, and §7.4 step 1 states no secure-context condition of its own. So a non-secure Window is
 * dispatched at like any other, at an object no script in it can name. */
JSValue cookie_store_of_realm(JSContext *ctx);

#endif
