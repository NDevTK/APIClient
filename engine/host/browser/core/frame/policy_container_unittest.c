#include "core/frame/policy_container.h"

#include "check.h"
#include "core/dom/node_interface.h"
#include "core/html/html_parse.h"
#include "solver/dom_cow.h"
#include "core/dom/document.h"
#include "core/html/html_meta_csp.h"
#include "test_forced_selftest.h"

/* §4.2.3 asked with NO ELEMENT and an EMPTY SOURCE — the shape §4.2.4 uses when it runs the inline check
   "upon null" for a javascript: navigation, and the shape the solver asks about markup it has not inserted
   anywhere. Every assertion below that turns on a TYPE and a source LIST goes through it, so the few that
   carry a real element stay visibly different from the many that cannot. */
static bool csp_ok(const PolicyContainer *p, CspInlineType type)
{
    return policy_allows_inline(csp_reporter_none(), p, type, NULL, "", "", 0);
}

static void policy_container_selftest(void)
{
    PolicyContainer *none, *self_only, *inline_ok, *nonced, *evals, *child;
    /* CSP §2.2's SELF-ORIGIN for every list below. It is minted from a serialization rather than taken from
       origin_agent(), because these algorithms are answerable with no agent at all — which is the point of
       running them before the runtime exists. */
    const Origin *self_origin = origin_parse("https://x.test");

    none = policy_container_new(NULL, NULL, self_origin, NULL, serialized_embedder_policy_new(),
                                                         /*integrity policy*/ NULL);
    /* No policy is not an empty policy: a document with no Content-Security-Policy permits everything, which
       is the overwhelmingly common case and the one a wrong default would mis-report on every page. */
    CHECK(csp_ok(none, CSP_INLINE_SCRIPT_ATTRIBUTE), "no policy must permit an inline handler");
    CHECK(policy_allows_string_compilation(csp_reporter_none(), none, false, NULL, 0), "no policy must permit eval");

    self_only = policy_container_new("script-src 'self'", NULL, self_origin, NULL,
                                     serialized_embedder_policy_new(), /*integrity policy*/ NULL);
    /* §S's own example: an inline onerror is DEAD under `script-src 'self'`, and so is a javascript: URL. A
       host source never permits inline execution — that is what 'unsafe-inline' is for. */
    CHECK(!csp_ok(self_only, CSP_INLINE_SCRIPT_ATTRIBUTE), "'self' must not permit an inline handler");
    CHECK(!csp_ok(self_only, CSP_INLINE_NAVIGATION), "'self' must not permit a javascript: URL");
    CHECK(!policy_allows_string_compilation(csp_reporter_none(), self_only, false, NULL, 0), "'self' must not permit eval");

    inline_ok = policy_container_new("default-src 'none'; script-src 'unsafe-inline'", NULL, self_origin, NULL,
                                     serialized_embedder_policy_new(), /*integrity policy*/ NULL);
    CHECK(csp_ok(inline_ok, CSP_INLINE_SCRIPT_ATTRIBUTE), "'unsafe-inline' must permit an inline handler");
    CHECK(!policy_allows_string_compilation(csp_reporter_none(), inline_ok, false, NULL, 0), "'unsafe-inline' must not permit eval");

    /* CSP §6.1: a nonce source makes 'unsafe-inline' be IGNORED — the rule that makes adding a nonce to a
       legacy policy actually tighten it rather than widen it. A handler can carry no nonce, so it stays dead. */
    nonced = policy_container_new("script-src 'unsafe-inline' 'nonce-abc'", NULL, self_origin, NULL,
                                  serialized_embedder_policy_new(), /*integrity policy*/ NULL);
    CHECK(!csp_ok(nonced, CSP_INLINE_SCRIPT), "a nonce source must make 'unsafe-inline' ignored");
    CHECK(!csp_ok(nonced, CSP_INLINE_SCRIPT_ATTRIBUTE), "a handler carries no nonce, so it stays blocked");

    /* CSP §6.1: a present `script-src` REPLACES `default-src` for scripts rather than adding to it. The first
       version of this parser OR'd every script-governing directive's sources into one flag set, and this is
       the case that exposes it — the handler came out ALLOWED because `default-src`'s 'unsafe-inline' survived
       a `script-src` that does not carry it. */
    {
        PolicyContainer *overridden = policy_container_new("default-src 'unsafe-inline'; script-src 'self'", NULL, self_origin, NULL,
                                                           serialized_embedder_policy_new(),
                                                           /*integrity policy*/ NULL);
        CHECK(!csp_ok(overridden, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "a present script-src must REPLACE default-src for scripts, not inherit its 'unsafe-inline'");
        policy_container_free(overridden);
    }
    /* §6.8.2 + §6.8.4's granular forms, chosen per KIND: script-src-attr governs event handlers, script-src-
       elem governs script elements AND javascript: navigations, and eval reads script-src past both.
       The javascript: line is the one this suite had BACKWARDS. It asserted that script-src-attr governs a
       javascript: URL too, which is what policy_container.c's own enum comment claimed and what its directive
       choice implemented — so this policy reported a javascript: URL as blocked where a real browser runs it.
       §6.8.2 maps the inline type "navigation" to script-src-elem, and §6.1.11 says the same from the other
       side. The two lines below now differ, which is the whole content of the fix. */
    {
        PolicyContainer *granular =
            policy_container_new("script-src 'unsafe-inline' 'unsafe-eval'; script-src-attr 'none'", NULL, self_origin, NULL,
                                 serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        CHECK(!csp_ok(granular, CSP_INLINE_SCRIPT_ATTRIBUTE), "script-src-attr 'none' must kill a handler");
        CHECK(csp_ok(granular, CSP_INLINE_NAVIGATION),
              "§6.8.2 maps a `navigation` inline check to script-src-elem, so script-src-attr must not touch it");
        CHECK(csp_ok(granular, CSP_INLINE_SCRIPT),
              "script-src-attr must not govern a script ELEMENT — that is script-src-elem's fallback to script-src");
        CHECK(policy_allows_string_compilation(csp_reporter_none(), granular, false, NULL, 0),
              "eval has no granular form and reads script-src");
        policy_container_free(granular);
    }
    /* ...and the same policy with the granular form that DOES govern a navigation kills it, which is what
       makes the line above a statement about which directive rather than about which answer. */
    {
        PolicyContainer *elem =
            policy_container_new("script-src 'unsafe-inline'; script-src-elem 'none'", NULL, self_origin, NULL,
                                 serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        CHECK(!csp_ok(elem, CSP_INLINE_NAVIGATION), "script-src-elem 'none' must kill a javascript: URL");
        CHECK(!csp_ok(elem, CSP_INLINE_SCRIPT), "script-src-elem 'none' must kill a script element");
        CHECK(csp_ok(elem, CSP_INLINE_SCRIPT_ATTRIBUTE), "script-src-elem must not govern an event handler");
        policy_container_free(elem);
    }
    /* §6.7.3.2's OTHER two overrides of 'unsafe-inline', neither of which this file could answer before: a
       HASH source and 'strict-dynamic' both make the whole directive stop allowing all inline behavior. Every
       one of these policies used to ABORT the process — the old parser recorded any source expression it did
       not model and then DCHECKed on it, which is most of the real web. */
    {
        PolicyContainer *hashed =
            policy_container_new("script-src 'unsafe-inline' 'sha256-YWJj'", NULL, self_origin, NULL,
                                 serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        /* The SCRIPT-ATTRIBUTE type is the one this can assert, and the reason is §6.7.3.3's own step 5: its
           hash arm runs only when the type is "script" or "style" or the list carries 'unsafe-hashes', so a
           handler never reaches a digest and the answer is decided by §6.7.3.2 alone.
           THE `CSP_INLINE_SCRIPT` LINE THAT STOOD BESIDE THIS ONE IS DELETED RATHER THAN KEPT AS A PASSING
           ASSERTION, because it was right by accident: it asserted "Blocked" while the engine computed that
           from the hash merely being PRESENT, and the true answer is "Blocked unless sha256(source) is YWJj".
           §6.7.3.3 now reaches for the digest and DFAILs, which is the honest state — see
           csp_source_list.c's step 5.2.2. */
        CHECK(!csp_ok(hashed, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "a hash source overrides 'unsafe-inline' for the WHOLE directive, handlers included");
        policy_container_free(hashed);
    }
    {
        /* `'sha1-…'` is not a hash-source: §2.3.1's hash-algorithm is exactly sha256/sha384/sha512, so this is
           an unrecognised expression, which §6.7.3.2 IGNORES rather than treats as an override. The two lines
           differ by the digest length alone and must not agree. */
        PolicyContainer *not_a_hash = policy_container_new("script-src 'unsafe-inline' 'sha1-YWJj'", NULL, self_origin, NULL,
                                                           serialized_embedder_policy_new(),
                                                           /*integrity policy*/ NULL);
        CHECK(csp_ok(not_a_hash, CSP_INLINE_SCRIPT),
              "an expression outside the grammar must be ignored by §6.7.3.2, not read as a hash source");
        policy_container_free(not_a_hash);
    }
    {
        PolicyContainer *strict = policy_container_new("script-src 'unsafe-inline' 'strict-dynamic'", NULL, self_origin, NULL,
                                                       serialized_embedder_policy_new(),
                                                       /*integrity policy*/ NULL);
        CHECK(!csp_ok(strict, CSP_INLINE_SCRIPT), "'strict-dynamic' must override 'unsafe-inline'");
        CHECK(!csp_ok(strict, CSP_INLINE_NAVIGATION),
              "'strict-dynamic' covers the navigation type as well as script and script attribute");
        policy_container_free(strict);
    }
    /* ...AND THE SAME EXPRESSION OVER A STYLE DIRECTIVE MUST NOT OVERRIDE ANYTHING. §6.7.3.2's second test
       names three types — "script", "script attribute", "navigation" — and its own note says 'strict-dynamic'
       does not apply to other resource types. These two lines differ from the two above by the DIRECTIVE and
       the TYPE alone and must not agree; a copy of the script arm that forgot the type would silently refuse
       every page that pairs a style directive with 'strict-dynamic', which strict CSPs routinely do. */
    {
        PolicyContainer *sd = policy_container_new("style-src 'unsafe-inline' 'strict-dynamic'", NULL, self_origin, NULL,
                                                   serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        CHECK(csp_ok(sd, CSP_INLINE_STYLE), "'strict-dynamic' must not touch inline style");
        CHECK(csp_ok(sd, CSP_INLINE_STYLE_ATTRIBUTE), "nor a style attribute");
        policy_container_free(sd);
    }
    /* THE STYLE HALF OF §6.8.2 AND §6.8.3, which is the whole reason core/html/html_style_element.c can now
       run §4.2.6 step 5 at all. `style-src-elem` governs the ELEMENT, `style-src-attr` the ATTRIBUTE, both
       fall back through `style-src` and then `default-src`, and no script directive reaches either. */
    {
        PolicyContainer *d = policy_container_new("default-src 'unsafe-inline'", NULL, self_origin, NULL,
                                                  serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        PolicyContainer *g = policy_container_new("default-src 'unsafe-inline'; style-src-attr 'none'", NULL,
                                                 self_origin, NULL, serialized_embedder_policy_new(),
                                                                    /*integrity policy*/ NULL);
        PolicyContainer *s = policy_container_new("default-src 'unsafe-inline'; style-src 'none'", NULL,
                                                 self_origin, NULL, serialized_embedder_policy_new(),
                                                                    /*integrity policy*/ NULL);
        PolicyContainer *k = policy_container_new("script-src 'none'; style-src 'unsafe-inline'", NULL,
                                                 self_origin, NULL, serialized_embedder_policy_new(),
                                                                    /*integrity policy*/ NULL);

        CHECK(csp_ok(d, CSP_INLINE_STYLE) && csp_ok(d, CSP_INLINE_STYLE_ATTRIBUTE),
              "§6.8.3 falls back to default-src for both style types when no style directive is present");
        CHECK(csp_ok(g, CSP_INLINE_STYLE), "style-src-attr must not govern a style ELEMENT");
        CHECK(!csp_ok(g, CSP_INLINE_STYLE_ATTRIBUTE), "…which is exactly what it does govern");
        CHECK(!csp_ok(s, CSP_INLINE_STYLE) && !csp_ok(s, CSP_INLINE_STYLE_ATTRIBUTE),
              "a present style-src REPLACES default-src for both style types rather than adding to it");
        CHECK(csp_ok(k, CSP_INLINE_STYLE), "a script directive must not reach a style check");
        CHECK(!csp_ok(k, CSP_INLINE_SCRIPT), "…and the same policy still kills the script it names");
        policy_container_free(d);
        policy_container_free(g);
        policy_container_free(s);
        policy_container_free(k);
    }
    /* HOST AND SCHEME SOURCES ARE NOT AN INLINE ANSWER AT ALL — §6.7.3.2 never looks at them — so a policy
       made of them permits exactly what its keywords permit. This is the shape almost every real policy has,
       and it is the one the old parser aborted on. */
    {
        PolicyContainer *hosts =
            policy_container_new("script-src https: https://*.example.com:443/a/b 'unsafe-inline'", NULL, self_origin, NULL,
                                 serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        CHECK(csp_ok(hosts, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "host and scheme sources are invisible to §6.7.3.2, so 'unsafe-inline' still allows all inline");
        CHECK(!policy_allows_string_compilation(csp_reporter_none(), hosts, false, NULL, 0), "and none of them is 'unsafe-eval'");
        policy_container_free(hosts);
    }
    /* §2.2.1: within ONE policy a repeated directive is IGNORED, so the first wins... */
    {
        PolicyContainer *dup = policy_container_new("script-src 'unsafe-inline'; script-src 'self'", NULL, self_origin, NULL,
                                                    serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        CHECK(csp_ok(dup, CSP_INLINE_SCRIPT_ATTRIBUTE), "a repeated directive in one policy must be ignored");
        policy_container_free(dup);
    }
    /* ...and §2.2.1 lowercases the name before that containment test, so the repeat is a repeat however it is
       spelled — `script-SRC 'none'` and `ScRiPt-sRc 'none'` are the standard's own example of equivalence. */
    {
        PolicyContainer *cased = policy_container_new("SCRIPT-SRC 'unsafe-inline'; script-src 'none'", NULL, self_origin, NULL,
                                                      serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        CHECK(csp_ok(cased, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "a directive name is matched ASCII case-insensitively, so the second one is the ignored repeat");
        policy_container_free(cased);
    }
    /* ...but §2.2's policy LIST is comma-delimited and enforced INDEPENDENTLY, so the very same two directives
       as two POLICIES must intersect instead. These two lines differ by one character and must not agree. */
    {
        PolicyContainer *list = policy_container_new("script-src 'unsafe-inline', script-src 'self'", NULL, self_origin, NULL,
                                                     serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        CHECK(!csp_ok(list, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "policies in a list are enforced independently — a second policy can only NARROW");
        policy_container_free(list);
    }
    /* A policy that governs no script directive forbids nothing about scripts. */
    {
        PolicyContainer *unrelated = policy_container_new("img-src 'none'; frame-ancestors 'none'", NULL, self_origin, NULL,
                                                          serialized_embedder_policy_new(),
                                                          /*integrity policy*/ NULL);
        CHECK(csp_ok(unrelated, CSP_INLINE_SCRIPT_ATTRIBUTE), "img-src must not block a handler");
        CHECK(policy_allows_string_compilation(csp_reporter_none(), unrelated, false, NULL, 0),
              "frame-ancestors must not block eval");
        policy_container_free(unrelated);
    }

    evals = policy_container_new("script-src 'unsafe-eval'", NULL, self_origin, NULL,
                                 serialized_embedder_policy_new(), /*integrity policy*/ NULL);
    CHECK(policy_allows_string_compilation(csp_reporter_none(), evals, false, NULL, 0), "'unsafe-eval' must permit eval");
    CHECK(!csp_ok(evals, CSP_INLINE_SCRIPT_ATTRIBUTE), "'unsafe-eval' must not permit an inline handler");
    {
        /* CSP §4.4.1 step 4.2: 'trusted-types-eval' permits compilation only where the realm requires Trusted
           Types for 'script'. */
        PolicyContainer *tte = policy_container_new("script-src 'trusted-types-eval'", NULL, self_origin, NULL,
                                                    serialized_embedder_policy_new(), /*integrity policy*/ NULL);

        CHECK(policy_allows_string_compilation(csp_reporter_none(), tte, true, NULL, 0),
              "'trusted-types-eval' must permit eval where Trusted Types are required");
        CHECK(!policy_allows_string_compilation(csp_reporter_none(), tte, false, NULL, 0),
              "'trusted-types-eval' must not permit eval where Trusted Types are not required");
        policy_container_free(tte);
    }

    /* §7.4: the initial about:blank's container is a CLONE of its creator's — which is the whole of how a
       same-origin popup or iframe with no URL inherits CSP, and it is a deep copy so the child's answers do
       not move when the parent is navigated. */
    child = policy_container_clone(self_only);
    CHECK(!csp_ok(child, CSP_INLINE_SCRIPT_ATTRIBUTE), "a cloned container must carry the creator's policy");
    CHECK(policy_container_csp(child) != NULL &&
          policy_container_csp(child) != policy_container_csp(self_only),
          "a cloned container must own its own copy of the policy text");

    /* HTML §7.1.7 "Policy containers"' CLONE MOVES THE EMBEDDER POLICY TOO — "set clone's embedder policy to a
       COPY of policyContainer's embedder policy" — and this is the ITEM whose absence made every
       cross-origin-isolated response abort in this build. The check is the same shape as the policy text's
       above and for the same reason: an item that is EQUAL but SHARED is a clone that a later free turns into
       a dangling pointer in the source, and an item that is absent is a clone that silently downgrades a
       `require-corp` creator's child to `unsafe-none`. Both halves, because either alone passes. */
    {
        PolicyContainer *isolated =
            policy_container_new("script-src 'self'", NULL, self_origin, NULL,
                                 serialized_embedder_policy(EMBEDDER_POLICY_REQUIRE_CORP, "ep",
                                                            EMBEDDER_POLICY_CREDENTIALLESS, "ro"),
                                 /*integrity policy*/ NULL);
        PolicyContainer *copy = policy_container_clone(isolated);

        CHECK(policy_container_embedder(isolated)->value == EMBEDDER_POLICY_REQUIRE_CORP &&
              policy_container_embedder(isolated)->report_only_value == EMBEDDER_POLICY_CREDENTIALLESS,
              "§7.1.7's container must carry the §7.1.4 embedder policy it was created with — a container that "
              "answered `unsafe-none` for a response that opted into cross-origin isolation would have every "
              "no-CORS fetch it makes judged by the wrong rule");
        CHECK(policy_container_embedder(copy)->value == EMBEDDER_POLICY_REQUIRE_CORP &&
              policy_container_embedder(copy)->report_only_value == EMBEDDER_POLICY_CREDENTIALLESS &&
              !strcmp(policy_container_embedder(copy)->endpoint, "ep") &&
              !strcmp(policy_container_embedder(copy)->report_only_endpoint, "ro"),
              "§7.1.7's clone must move EVERY item of the embedder policy — an about:blank child of a "
              "`require-corp` creator inherits it, and a clone that dropped it would report the child under "
              "`unsafe-none` with no header anywhere to say so");
        CHECK(policy_container_embedder(copy)->endpoint != policy_container_embedder(isolated)->endpoint &&
              policy_container_embedder(copy)->report_only_endpoint !=
                  policy_container_embedder(isolated)->report_only_endpoint,
              "§7.1.7's clone must OWN both of §7.1.4's reporting endpoint strings — a clone that shared them "
              "leaves the source holding two dangling pointers the moment the clone is freed, which is the "
              "obligation every owned field of a copied struct creates");
        /* A CONTAINER BUILT WITH NO STATED POLICY STILL HAS THE ITEM — §7.1.7 makes it "initially a NEW
           embedder policy", whose endpoints §7.1.4 makes the EMPTY STRING and never null. This is the shape
           the clone-site assert in policy_container.c is written against. */
        CHECK(policy_container_embedder(none)->value == EMBEDDER_POLICY_UNSAFE_NONE &&
              policy_container_embedder(none)->endpoint != NULL &&
              *policy_container_embedder(none)->endpoint == 0,
              "a container built with §7.1.4's new embedder policy must hold `unsafe-none` and an EMPTY "
              "reporting endpoint — the section spells that absence as the empty string, and a NULL would be "
              "a second absence no reader has a rule for");
        policy_container_free(copy);
        policy_container_free(isolated);
    }

    policy_container_free(none);
    policy_container_free(self_only);
    policy_container_free(inline_ok);
    policy_container_free(nonced);
    policy_container_free(evals);
    policy_container_free(child);
}

TF_SELFTEST(policy_container_selftest);

/* CSP §6.7.2 — URL MATCHING, ONE SOURCE EXPRESSION AT A TIME.
 *
 * IT IS ASSERTED AT THE EXPRESSION rather than only through a container, because §6.7.2.8's five arms and the
 * four relations under them are where every real policy's answer is decided, and a container test can only
 * ever exercise one arm per policy it builds. The container half is asserted below it, over §4.1.2, which is
 * the composition and nothing more.
 *
 * EVERY PAIR OF LINES THAT MUST DISAGREE IS WRITTEN AS A PAIR. A matcher that answered "Matches" for
 * everything passes a suite that only checks the matches — the same shape of self-agreeing test §Security
 * names for the cross-origin filter — so each relation is stated in both directions. */
static void csp_url_matching_selftest(void)
{
    /* THE SELF-ORIGIN OF EVERY LIST BELOW, and the reason the fixture states TWO: `'self'` and a schemeless
       host-source are the two arms whose answer depends on it, and an http origin is what makes §6.7.2.9's
       secure upgrade observable. */
    const Origin *https_self = origin_parse("https://x.test");
    const Origin *http_self = origin_parse("http://x.test");
    /* An OPAQUE self-origin — HTML §7.1.1 Origins' "no serialization it can be recreated from" — which
       §2.2's own note says the field exists to carry. It matches nothing, and that must be a computed
       answer rather than a crash on reading components it does not have. */
    const Origin *opaque_self = origin_parse("null");
    struct { const char *expr, *url; const Origin *self; CspMatch want; const char *why; } CASES[] = {
        /* §6.7.2.8 step 1 — `*` is HTTP(S), or the self-origin's own scheme, and nothing else. */
        { "*", "https://any.example/x", https_self, CSP_MATCHES, "`*` matches any HTTP(S) URL" },
        { "*", "data:text/html,x", https_self, CSP_DOES_NOT_MATCH,
          "`*` is not a licence for `data:` — that is what the note about explicit schemes says" },
        /* §6.7.2.9 through a scheme-source, in BOTH directions: the relation is asymmetric. */
        { "http:", "https://a.test/x", https_self, CSP_MATCHES, "http: upgrades to https" },
        { "https:", "http://a.test/x", https_self, CSP_DOES_NOT_MATCH, "https: does NOT downgrade to http" },
        { "ws:", "https://a.test/x", https_self, CSP_DOES_NOT_MATCH, "a socket's scheme admits no other request" },
        { "ws:", "wss://a.test/x", https_self, CSP_MATCHES, "ws: upgrades to wss" },
        { "https:", "wss://a.test/x", https_self, CSP_DOES_NOT_MATCH, "and a request's scheme admits no socket" },
        { "*", "wss://a.test/x", https_self, CSP_MATCHES, "`*` matches a socket" },
        { "a.test", "wss://a.test/x", https_self, CSP_DOES_NOT_MATCH, "a schemeless host has the page's scheme" },
        { "'self'", "wss://x.test/x", https_self, CSP_MATCHES, "'self' admits a secure socket" },
        { "'self'", "ws://x.test/x", https_self, CSP_DOES_NOT_MATCH, "and an https page's no other" },
        /* §6.7.2.10 — the wildcard label, the exact host, and the asymmetry between them. */
        { "*.example.com", "https://www.example.com/x", https_self, CSP_MATCHES, "*. matches a subdomain" },
        { "*.example.com", "https://example.com/x", https_self, CSP_DOES_NOT_MATCH,
          "the dot in `remaining` is what stops *.example.com matching the bare domain" },
        { "*.example.com", "https://notexample.com/x", https_self, CSP_DOES_NOT_MATCH,
          "a suffix test WITHOUT the dot would match this, which is the bug the dot exists to prevent" },
        { "www.example.com", "https://www.example.com/x", https_self, CSP_MATCHES, "an exact host matches" },
        { "WWW.Example.COM", "https://www.example.com/x", https_self, CSP_MATCHES,
          "§6.7.2.10 step 4 is an ASCII case-insensitive match" },
        { "www.example.com", "https://sub.www.example.com/x", https_self, CSP_DOES_NOT_MATCH,
          "host-part matching is asymmetric — a host does not match a pattern naming its parent" },
        /* An IPv4 address is compared as text, as in Chrome 159, where §6.7.2.10 step 1 refuses it. */
        { "https://127.0.0.1", "https://127.0.0.1/x", https_self, CSP_MATCHES, "an IPv4 host-part" },
        { "*.0.0.1", "https://127.0.0.1/x", https_self, CSP_MATCHES, "and its wildcard" },
        { "https://[::1]", "https://[::1]/", https_self, CSP_DOES_NOT_MATCH, "host-char admits no bracket" },
        /* The port upgrades with the scheme, and neither alone. Each row was read in Chrome 159. */
        { "http://a.test:80", "https://a.test/x", https_self, CSP_MATCHES, "80 to 443 with http to https" },
        { "http://a.test:443", "https://a.test/x", https_self, CSP_MATCHES, "443 stays under the upgrade" },
        { "http://a.test:81", "https://a.test:81/x", https_self, CSP_DOES_NOT_MATCH, "no other port upgrades" },
        { "http://a.test", "https://a.test:444/x", https_self, CSP_DOES_NOT_MATCH, "nor a null one to 444" },
        { "a.test:80", "https://a.test/x", https_self, CSP_DOES_NOT_MATCH, "80 with no scheme to upgrade" },
        { "a.test:80", "https://a.test/x", http_self, CSP_MATCHES, "and with the http page's" },
        { "https://a.test:80", "https://a.test/x", https_self, CSP_DOES_NOT_MATCH, "https's port is not 80" },
        /* A path is decoded whole, and an expression's query and fragment are cut. */
        { "https://a.test/a%2Fb", "https://a.test/a/b", https_self, CSP_MATCHES, "an escaped solidus" },
        { "https://a.test/a/b", "https://a.test/a%2Fb", https_self, CSP_MATCHES, "on either side" },
        { "https://a.test/a?q=1", "https://a.test/a", https_self, CSP_MATCHES, "a query in an expression" },
        { "https://a.test/a/", "https://a.test/a", https_self, CSP_DOES_NOT_MATCH, "a prefix is not its parent" },
        /* §6.7.2.11 — null against null, an explicit port, a scheme default, and `*`. */
        { "a.test", "http://a.test/x", http_self, CSP_MATCHES,
          "a null port-part matches a URL whose port the parser dropped" },
        { "a.test", "http://a.test:8080/x", http_self, CSP_DOES_NOT_MATCH,
          "and refuses one that carries a port, which is the whole of what a portless expression means" },
        { "http://a.test:8080", "http://a.test:8080/x", http_self, CSP_MATCHES, "an explicit port matches" },
        { "https://a.test:443", "https://a.test/x", https_self, CSP_MATCHES,
          "§6.7.2.11 step 5: a null URL port IS the scheme's default port" },
        { "http://a.test:*", "http://a.test:9/x", http_self, CSP_MATCHES, "`*` is any port" },
        /* §6.7.2.12 — the trailing solidus decides prefix versus exact, and both directions are asserted. */
        { "https://a.test/a/", "https://a.test/a/b.js", https_self, CSP_MATCHES, "a trailing / is a PREFIX" },
        { "https://a.test/a/b.js", "https://a.test/a/b.js", https_self, CSP_MATCHES, "an exact path matches" },
        { "https://a.test/a/b.js", "https://a.test/a/b.js/c", https_self, CSP_DOES_NOT_MATCH,
          "no trailing solidus means EXACT, so a longer path is not a match" },
        { "https://a.test/a/", "https://a.test/b/c", https_self, CSP_DOES_NOT_MATCH, "a different prefix" },
        /* Step 8 compares PERCENT-DECODED segments, and the two sides must be spelled DIFFERENTLY for that to
           be what is under test: `~` is outside §4.4's path percent-encode set so the URL parser leaves it
           literal, while the expression writes it encoded. A byte comparison answers "Does Not Match" here. */
        { "https://a.test/a%7Eb", "https://a.test/a~b", https_self, CSP_MATCHES,
          "§6.7.2.12 step 8 compares percent-DECODED segments, so `%7E` and `~` are one path segment" },
        /* THE PATH IS NOT COMPARED ON A REDIRECTED REQUEST — asserted through the same expression, so the two
           lines differ in the redirect count alone. That case is the loop below's second pass. */
        /* §6.7.2.8 step 4 — `'self'`, both bullets and the opaque case. */
        { "'self'", "https://x.test/y", https_self, CSP_MATCHES, "'self' is the self-origin outright" },
        { "'self'", "https://other.test/y", https_self, CSP_DOES_NOT_MATCH, "and nothing else" },
        { "'self'", "https://x.test/y", http_self, CSP_MATCHES,
          "the second bullet: an http origin's 'self' UPGRADES to https on the same host at default ports" },
        { "'self'", "http://x.test/y", https_self, CSP_DOES_NOT_MATCH,
          "and never downgrades — an https origin's 'self' does not reach http" },
        { "'self'", "https://x.test/y", opaque_self, CSP_DOES_NOT_MATCH,
          "an OPAQUE self-origin is same origin with nothing and has no host to compare" },
        { "a.test", "https://a.test/x", opaque_self, CSP_DOES_NOT_MATCH,
          "and a SCHEMELESS host-source has no origin scheme to be measured against either" },
        /* §6.7.2.8 step 5 — every keyword, nonce and hash names no URL. */
        { "'unsafe-inline'", "https://x.test/y", https_self, CSP_DOES_NOT_MATCH,
          "'unsafe-inline' permits no LOAD at all, which is the answer that surprises policy authors" },
        { "'nonce-abc'", "https://x.test/y", https_self, CSP_DOES_NOT_MATCH, "nor does a nonce" },
        /* Expressions the grammar refuses, which must fall to step 5 rather than be read loosely. */
        { "*.", "https://x.test/y", https_self, CSP_DOES_NOT_MATCH,
          "`*.` has no label after it, so §2.3.1's `1*host-char` refuses it" },
        { "under_score.test", "https://under_score.test/y", https_self, CSP_DOES_NOT_MATCH,
          "host-char admits no underscore — §2.3.1 requires Punycode for anything outside it" },
    };
    size_t i;

    for (i = 0; i < sizeof CASES / sizeof *CASES; i++) {
        UrlRecord u;
        CspToken e;

        url_record_init(&u);
        CHECK(url_parse(&u, CASES[i].url, strlen(CASES[i].url), NULL),
              "the CSP matching fixture named a URL its own parser refuses");
        e.p = CASES[i].expr;
        e.n = strlen(CASES[i].expr);
        CHECK(csp_source_match_url(e, &u, CASES[i].self, 0) == CASES[i].want, CASES[i].why);
        url_record_free(&u);
    }

    /* §6.7.2.8's REDIRECT-COUNT CLAUSE, stated as one expression answered two ways: the path is compared on a
       fresh request and DROPPED once a redirect has happened, because the path a redirect landed on is the
       server's choice and not the policy author's. Two calls that differ in one argument and must disagree. */
    {
        UrlRecord u;
        CspToken e;

        url_record_init(&u);
        CHECK(url_parse(&u, "https://a.test/other", 20, NULL), "the redirect fixture's URL would not parse");
        e.p = "https://a.test/a/";
        e.n = 17;
        CHECK(csp_source_match_url(e, &u, https_self, 0) == CSP_DOES_NOT_MATCH,
              "an unredirected request is measured against the expression's path");
        CHECK(csp_source_match_url(e, &u, https_self, 1) == CSP_MATCHES,
              "and a redirected one is not — §6.7.2.8 drops the path comparison once redirect count is not 0");
        url_record_free(&u);
    }

    /* EVERY CSP ROW BELOW AND IN policy_container_selftest PASSES `csp_reporter_none()`, AND THAT IS A CLAIM
       ABOUT THIS FIXTURE RATHER THAN A CONVENIENCE. §4.1.2, §4.2.3 and §4.4.1 each end their per-policy
       arm in §5.5 "Report a violation", which fires at a global object's associated Document; these rows run
       BEFORE `main` creates a JSRuntime, deliberately, so that a source-list relation's failure is reported at
       the matcher's own row rather than inside whatever realm-owning algorithm first consults it — the same
       tiering `secure_hash_selftest` runs in front of the CSP element-matching rows for. There is no global
       object here for §2.4.1 to read a url off, and that is what the argument says.
       IT IS NOT A DEFAULT AND CANNOT BE FORGOTTEN: core/frame/csp_violation.h gives a reporter two
       constructors and a latch, so a zero-filled one aborts at the first walk handed it rather than deciding
       a request and reporting nothing.
       NAMED RESIDUAL — WHAT IS NOT COVERED: §5.5's own steps have no row in THIS fixture, because every one
       of them needs a realm and a document and these rows have neither. WHAT THE NEXT DIFF BUILDS: a row in
       the realm-owning half of this file — beside `exposure_selftest`, which already takes a `JSContext` —
       that gives a document a policy, provokes one refusal, and asserts the event's twelve attributes at a
       listener. HOW ITS ABSENCE WOULD SHOW: §5.5's composition is exercised only by a driven document, so a
       defect in it is reported by the live harness or by WPT rather than by this file's own row. */

    /* §6.7.2.7's THREE PRE-LOOP STEPS, over a real directive so the `'none'` rules are read off the parse. */
    {
        static const struct { const char *policy; const char *url; CspRequestVerdict want; const char *why; }
        LISTS[] = {
            { "connect-src", "https://x.test/a", CSP_REQUEST_BLOCKED,
              "§6.7.2.7 step 2: an EMPTY source list matches no URL — `connect-src` with no value is 'none'" },
            { "connect-src 'none'", "https://x.test/a", CSP_REQUEST_BLOCKED, "§6.7.2.7 step 3: 'none' alone" },
            { "connect-src 'none' https://x.test", "https://x.test/a", CSP_REQUEST_ALLOWED,
              "§6.7.2.7's second note: 'none' has NO effect when another expression is present" },
            /* §6.8.3/§6.8.4 through §4.1.2: default-src governs a fetch, and a present connect-src REPLACES
               it rather than adding to it. The two lines differ by the second directive alone. */
            { "default-src 'self'", "https://x.test/a", CSP_REQUEST_ALLOWED,
              "§6.8.3: connect-src falls back to default-src, and 'self' is this document's origin" },
            { "default-src 'self'", "https://other.test/a", CSP_REQUEST_BLOCKED,
              "and a cross-origin URL is not 'self'" },
            { "default-src https://other.test; connect-src 'self'", "https://other.test/a",
              CSP_REQUEST_BLOCKED,
              "§6.8.4: a present connect-src REPLACES default-src for a fetch rather than inheriting it" },
            /* A policy that governs nothing about this request says nothing about it. */
            { "img-src 'none'; frame-ancestors 'none'", "https://other.test/a", CSP_REQUEST_ALLOWED,
              "no directive of this policy is in connect-src's fallback list, so §6.8.4 answers No for all" },
            /* §2.2: two POLICIES intersect, so the second can only narrow. */
            { "connect-src *, connect-src 'self'", "https://other.test/a", CSP_REQUEST_BLOCKED,
              "policies in a list are enforced independently — the second refuses what the first permits" },
        };
        size_t k;

        for (k = 0; k < sizeof LISTS / sizeof *LISTS; k++) {
            PolicyContainer *p = policy_container_new(LISTS[k].policy, NULL, https_self, NULL,
                                                      serialized_embedder_policy_new(), /*integrity policy*/ NULL);
            UrlRecord u;

            url_record_init(&u);
            CHECK(url_parse(&u, LISTS[k].url, strlen(LISTS[k].url), NULL),
                  "the §4.1.2 fixture named a URL its own parser refuses");
            CHECK(policy_should_block_request(csp_reporter_none(), p, &u, "",
                                              csp_request_metadata_unstated(), 0) == LISTS[k].want,
                  LISTS[k].why);
            url_record_free(&u);
            policy_container_free(p);
        }
    }

    /* A DOCUMENT WITH NO POLICY BLOCKS NOTHING, which is the overwhelmingly common page and the one a wrong
       default would refuse every request on. */
    {
        PolicyContainer *none = policy_container_new(NULL, NULL, https_self, NULL,
                                                     serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        UrlRecord u;

        url_record_init(&u);
        CHECK(url_parse(&u, "https://anywhere.test/a", 23, NULL), "the no-policy fixture's URL would not parse");
        CHECK(policy_should_block_request(csp_reporter_none(), none, &u, "",
                                          csp_request_metadata_unstated(), 0) == CSP_REQUEST_ALLOWED,
              "a document with no Content-Security-Policy must permit every request");
        /* And §6.8.1's "report" destination is governed by no fetch directive even under `default-src 'none'`,
           which is what stops a report to a blocked endpoint from being blocked and never sent. */
        policy_container_free(none);
        none = policy_container_new("default-src 'none'", NULL, https_self, NULL, serialized_embedder_policy_new(),
                                                                            /*integrity policy*/ NULL);
        CHECK(policy_should_block_request(csp_reporter_none(), none, &u, "report",
                                          csp_request_metadata_unstated(), 0) == CSP_REQUEST_ALLOWED,
              "§6.8.1 returns null for the report destination, so no fetch directive governs it");
        CHECK(policy_should_block_request(csp_reporter_none(), none, &u, "",
                                          csp_request_metadata_unstated(), 0) == CSP_REQUEST_BLOCKED,
              "while the same policy blocks an ordinary fetch — the two lines differ in the destination alone");
        policy_container_free(none);
        /* CSP §2.2's DISPOSITION: the same policy delivered as `Content-Security-Policy-Report-Only` (§2.2.2's
           "a disposition of "report"") blocks nothing — §4.1.2 step 3.1 skips it — and the list holds it. */
        none = policy_container_new(NULL, "default-src 'none'", https_self, NULL, serialized_embedder_policy_new(),
                                    /*integrity policy*/ NULL);
        CHECK(policy_container_csp_list(none)->n_policies == 1 &&
              !csp_policy_is_enforced(&policy_container_csp_list(none)->policies[0]),
              "a report-only policy did not reach the CSP list with disposition \"report\"");
        CHECK(policy_should_block_request(csp_reporter_none(), none, &u, "",
                                          csp_request_metadata_unstated(), 0) == CSP_REQUEST_ALLOWED,
              "§4.1.2 blocked a request on a REPORT policy — step 3.1 skips every one");
        CHECK(policy_allows_inline(csp_reporter_none(), none, CSP_INLINE_SCRIPT, NULL, "", "", 0),
              "§4.2.3 blocked inline content on a REPORT policy — it reports and sets Blocked only for enforce");
        CHECK(policy_allows_string_compilation(csp_reporter_none(), none, false, NULL, 0),
              "§4.4.1 blocked string compilation on a REPORT policy");
        policy_container_free(none);
        /* Both halves together: the enforce policy still decides, and the report one is appended after it. */
        none = policy_container_new("default-src 'none'", "img-src 'none'", https_self, NULL,
                                    serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        CHECK(policy_container_csp_list(none)->n_policies == 2 &&
              csp_policy_is_enforced(&policy_container_csp_list(none)->policies[0]) &&
              !csp_policy_is_enforced(&policy_container_csp_list(none)->policies[1]),
              "§2.2.2 orders the enforce policies before the report ones, each with its disposition");
        CHECK(policy_should_block_request(csp_reporter_none(), none, &u, "",
                                          csp_request_metadata_unstated(), 0) == CSP_REQUEST_BLOCKED,
              "an enforce policy beside a report one stopped blocking");
        url_record_free(&u);
        policy_container_free(none);
    }

    /* §6.7.1.1 "Script directives pre-request check" STEPS 1.1, 1.2 AND 1.3, AND §6.1.14.1 "style-src-elem
       Pre-request Check" STEP 3 — every step of a pre-request check that reads the REQUEST rather than the
       URL, driven through §4.1.2 so that §6.8.1's destination dispatch is part of what is asserted. Every
       row here was an ABORT before the request's own fields reached the check: a policy carrying a
       nonce-source, a hash-source or 'strict-dynamic' could not be answered at all, and those are the two
       shapes CSP §8.5 "Strict CSP" tells authors to write.
       THE URL IS CROSS-ORIGIN AND MATCHES NO EXPRESSION IN THESE LISTS — with ONE deliberate exception,
       named at its own row. For every other row §6.7.2.5 answers "Does Not Match", so an ALLOWED verdict
       can only have come from the preliminary step under test and never from the source list underneath it;
       the exception runs the opposite experiment, listing a host source the URL DOES match so that a step
       1.3 which fell through to §6.7.2.5 would answer Allowed where the standard answers Blocked. A fixture
       in which every list refuses the URL cannot tell a RETURN from a fall-through. */
    {
        static const struct {
            const char *policy, *destination, *nonce, *integrity;
            CspParserMetadata parser;
            CspRequestVerdict want;
            const char *why;
        } REQ[] = {
            { "script-src 'nonce-abc'", "script", "abc", "", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_ALLOWED,
              "§6.7.1.1 step 1.1: a script whose cryptographic nonce metadata matches the list is Allowed "
              "before the source list is consulted at all" },
            { "script-src 'nonce-abc'", "script", "", "", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_BLOCKED,
              "§6.7.2.3 step 2: the empty string is every request's initial nonce and matches nothing" },
            { "script-src 'nonce-abc'", "script", "ABC", "", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_BLOCKED,
              "§6.7.2.3 step 3.1 compares nonces for IDENTITY — §2.3.1's note says the user agent does no "
              "decoding, so a case fold would admit an element the policy never named" },
            { "script-src 'nonce-abc' 'strict-dynamic'", "script", "abc", "",
              CSP_PARSER_METADATA_PARSER_INSERTED, CSP_REQUEST_ALLOWED,
              "§6.7.1.1 runs the nonce at step 1.1 and 'strict-dynamic' at step 1.3, so the policy shape §8.5 "
              "\"Strict CSP\" recommends returns before the parser-metadata arm is reached at all — which is why "
              "this row states the metadata step 1.3 would BLOCK on and expects Allowed anyway. Swap those two "
              "arms and every parser-inserted `<script src>` on such a page is refused, which is all of them" },
            /* §6.7.1.1 STEP 1.3, BOTH ARMS AND BOTH DIRECTIONS, AND EACH ROW SET AGAINST THE SOURCE LIST
               RATHER THAN BESIDE IT. The BLOCKED row lists `https://other.test`, which §6.7.2.8 MATCHES for
               this fixture's URL — scheme-part `https`, host-part `other.test`, no port-part and no
               path-part — so a step 1.3 that fell through to §6.7.2.5 would answer Allowed there; the
               ALLOWED row lists no host source at all, so a fall-through would answer Blocked. Each row
               therefore fails in the direction of the defect it is about, which a fixture whose lists all
               refuse the URL cannot do: it could not tell a RETURN from a fall-through. */
            { "script-src 'strict-dynamic' https://other.test", "script", "", "",
              CSP_PARSER_METADATA_PARSER_INSERTED, CSP_REQUEST_BLOCKED,
              "§6.7.1.1 step 1.3.1: \"If the request's parser metadata is \"parser-inserted\", return "
              "\"Blocked\".\" — and the host source that WOULD have matched at step 1.4 is never consulted, "
              "which is 'strict-dynamic' overriding a host list rather than adding to it" },
            { "script-src 'strict-dynamic'", "script", "", "",
              CSP_PARSER_METADATA_NOT_PARSER_INSERTED, CSP_REQUEST_ALLOWED,
              "step 1.3.1's \"Otherwise, return \"Allowed\".\" — a script-inserted load a list holding no "
              "host source at all would refuse at §6.7.2.5. This is the direction the keyword exists for and "
              "the one a fall-through to the source list inverts" },
            { "script-src 'strict-dynamic'", "script", "", "", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_ALLOWED,
              "§2.2.5's initial empty string is not \"parser-inserted\", so step 1.3.1 takes its Otherwise arm "
              "for it too — a request whose creating algorithm states no parser metadata is Allowed, which is "
              "the same answer as not-parser-inserted and a different claim" },
            { "style-src 'strict-dynamic'", "style", "", "", CSP_PARSER_METADATA_PARSER_INSERTED,
              CSP_REQUEST_BLOCKED,
              "§6.1.14.1 \"style-src-elem Pre-request Check\" has no 'strict-dynamic' arm — its steps are the "
              "nonce and then §6.7.2.5 — so a style request is decided by the source list whatever its parser "
              "metadata says, and 'strict-dynamic' is not a host source" },
            { "img-src 'strict-dynamic'", "image", "", "", CSP_PARSER_METADATA_PARSER_INSERTED,
              CSP_REQUEST_BLOCKED,
              "and §6.7.1.1 step 1 gates the whole algorithm on a SCRIPT-LIKE destination, so an image never "
              "reaches step 1.3 through §6.8.1's img-src at all" },
            { "default-src 'nonce-abc'", "image", "abc", "", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_BLOCKED,
              "§6.8.1 routes an image to img-src, whose §6.1.6.1 pre-request check has NO nonce arm — the "
              "nonce that allows the script one row up must not travel to a destination the standard does not "
              "give it, and §6.1.3.1 dispatches on the effective directive NAME rather than on default-src" },
            { "style-src 'nonce-abc'", "style", "abc", "", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_ALLOWED,
              "§6.1.14.1 step 3: the same field, reached through style-src-elem's fallback to style-src" },
            { "style-src 'nonce-abc'", "style", "xyz", "", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_BLOCKED,
              "and a style whose nonce is not the one the policy names falls to §6.7.2.5" },
            { "script-src 'sha256-abc123'", "script", "", "sha256-abc123", CSP_PARSER_METADATA_EMPTY,
              CSP_REQUEST_ALLOWED,
              "§6.7.1.1 step 1.2 into §6.7.2.4: the request's integrity metadata names the digest the policy "
              "lists, which is CSP §8.4 \"Allowing external JavaScript via hashes\"" },
            { "script-src 'sha256-abc123'", "script", "", "sha384-abc123", CSP_PARSER_METADATA_EMPTY,
              CSP_REQUEST_BLOCKED,
              "§6.7.2.4 step 6.1 matches the hash-algorithm as well as the value" },
            { "script-src 'sha256-abc123'", "script", "", "  sha256-abc123  ", CSP_PARSER_METADATA_EMPTY,
              CSP_REQUEST_ALLOWED,
              "SRI §3.3.2 step 2 strictly splits on U+0020, so the empty items around the value are items "
              "whose algorithm its step 2.6 refuses rather than a parse this has to trim" },
            { "script-src 'sha256-abc123'", "script", "", "sha256-abc123?opt", CSP_PARSER_METADATA_EMPTY,
              CSP_REQUEST_ALLOWED,
              "SRI §3.3.2 step 2.1 splits the options off before the algorithm is read" },
            { "script-src 'sha256-abc123' 'sha384-def456'", "script", "",
              "sha256-abc123 sha384-def456", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_ALLOWED,
              "every one of the request's integrity sources is listed, which is §6.7.2.4 step 7" },
            { "script-src 'sha256-abc123'", "script", "", "sha256-abc123 sha384-def456",
              CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_BLOCKED,
              "§6.7.2.4 step 6.1's quantifier is UNIVERSAL — ONE unlisted source refuses the whole request, "
              "which is the note's \"non-empty subset\" read from the other end" },
            { "script-src https: 'url-sha256-abcd'", "script", "", "", CSP_PARSER_METADATA_EMPTY,
              CSP_REQUEST_BLOCKED, "a URL's hash turns the list's hosts off" },
            { "script-src 'url-sha256-yqUZgVxSZbx2Hf7SGhxutz4E8Vizd0tf0IL+EqzLymM='", "script", "", "",
              CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_ALLOWED, "and admits the script at that address" },
            { "script-src 'strict-dynamic'", "worker", "", "", CSP_PARSER_METADATA_PARSER_INSERTED,
              CSP_REQUEST_ALLOWED, "'strict-dynamic' admits any worker" },
            { "script-src 'self'", "script", "", "sha256-abc123", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_BLOCKED,
              "§6.7.2.4 steps 2-3: a list holding no hash-source answers Does Not Match whatever the request "
              "carries, so the check falls through to §6.7.2.5 and a cross-origin URL is not 'self'" },
            { "script-src 'sha256-abc123'", "script", "", "", CSP_PARSER_METADATA_EMPTY, CSP_REQUEST_BLOCKED,
              "and §6.7.2.4 step 5: a request naming no digest is the empty set, which is the state EVERY "
              "request Fetch §2.2.5 does not state one for is in" },
        };
        size_t k;

        for (k = 0; k < sizeof REQ / sizeof *REQ; k++) {
            PolicyContainer *p = policy_container_new(REQ[k].policy, NULL, https_self, NULL,
                                                      serialized_embedder_policy_new(), /*integrity policy*/ NULL);
            CspRequestMetadata m = csp_request_metadata(REQ[k].nonce, strlen(REQ[k].nonce),
                                                        REQ[k].integrity, strlen(REQ[k].integrity),
                                                        REQ[k].parser);
            UrlRecord u;

            url_record_init(&u);
            CHECK(url_parse(&u, "https://other.test/a.js", 23, NULL),
                  "the §6.7.1.1 fixture named a URL its own parser refuses");
            CHECK(policy_should_block_request(csp_reporter_none(), p, &u, REQ[k].destination, m, 0) ==
                      REQ[k].want,
                  REQ[k].why);
            url_record_free(&u);
            policy_container_free(p);
        }
    }
}

TF_SELFTEST(csp_url_matching_selftest);

static void csp_element_matching_selftest(void)
{
    static const char *SRC =
        "<html><head>"
        "<style nonce=abc>p{color:red}</style>"
        "<style>p{color:blue}</style>"
        "</head><body></body></html>";
    lxb_html_document_t *dom = dom_document_create();
    lxb_dom_element_t *nonced = NULL, *bare = NULL;
    lxb_dom_node_t *child;
    const Origin *self_origin = origin_parse("https://x.test");
    const char *S = "p{color:red}";
    size_t slen = strlen(S);

    html_parse_document(dom, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED, (const lxb_char_t *)SRC, strlen(SRC));
    /* The two `<style>` elements are the head's only element children, in source order and with no whitespace
       text between them — which is why the fixture is written on one line. */
    for (child = lxb_dom_interface_node(lxb_html_document_head_element(dom))->first_child; child;
         child = child->next) {
        if (child->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        if (!nonced) nonced = lxb_dom_interface_element(child);
        else if (!bare) bare = lxb_dom_interface_element(child);
    }
    CHECK(nonced != NULL && bare != NULL, "the fixture's two <style> elements were not both parsed into head");

    CHECK(csp_element_is_nonceable(nonced) && !csp_element_is_nonceable(NULL),
          "§6.7.3.1 refuses the nonce of a script with dangling markup, of no element, and of no other");

    {
        PolicyContainer *pol = policy_container_new("style-src 'nonce-abc'", NULL, self_origin, NULL,
                                                    serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        PolicyContainer *other = policy_container_new("style-src 'nonce-xyz'", NULL, self_origin, NULL,
                                                      serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        PolicyContainer *cased = policy_container_new("style-src 'NONCE-abc'", NULL, self_origin, NULL,
                                                      serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        PolicyContainer *upper = policy_container_new("style-src 'nonce-ABC'", NULL, self_origin, NULL,
                                                      serialized_embedder_policy_new(), /*integrity policy*/ NULL);

        /* THE POINT OF THE WHOLE CHANGE: the nonced element runs and the identical element beside it does
           not, under one policy, decided by the element rather than by the policy alone. */
        CHECK(policy_allows_inline(csp_reporter_none(), pol, CSP_INLINE_STYLE, nonced, "abc", S, slen),
              "<style nonce=abc> under style-src 'nonce-abc' must be ALLOWED — §6.7.3.3's nonce arm");
        CHECK(!policy_allows_inline(csp_reporter_none(), pol, CSP_INLINE_STYLE, bare, "", S, slen),
              "…and the <style> beside it, with no nonce, must be Blocked by the same policy");
        CHECK(!policy_allows_inline(csp_reporter_none(), pol, CSP_INLINE_STYLE, NULL, "", S, slen),
              "…and so must an injected one, which has no element at all");
        CHECK(!policy_allows_inline(csp_reporter_none(), other, CSP_INLINE_STYLE, nonced, "abc", S, slen),
              "a nonce that does not match must not admit the element");
        /* §2.3.1's ABNF literal `'nonce-` is CASE-INSENSITIVE (RFC 5234 §2.3) and its base64-value is NOT:
           the value is data, not a keyword. These two lines differ only in which half is capitalised. */
        CHECK(policy_allows_inline(csp_reporter_none(), cased, CSP_INLINE_STYLE, nonced, "abc", S, slen),
              "the nonce-source PREFIX is matched ASCII case-insensitively");
        CHECK(!policy_allows_inline(csp_reporter_none(), upper, CSP_INLINE_STYLE, nonced, "abc", S, slen),
              "…while the base64-value is compared exactly, so 'nonce-ABC' must not admit a nonce of abc");
        /* §6.7.3.3's own note: "Nonces only apply to inline script and inline style, not to attributes of
           either element or to javascript: navigations." The element is the same one. */
        CHECK(!policy_allows_inline(csp_reporter_none(), pol, CSP_INLINE_STYLE_ATTRIBUTE, nonced, "abc", S, slen),
              "a nonce on the element must not admit a STYLE ATTRIBUTE — §6.7.3.3 step 2 excludes the type");
        policy_container_free(pol);
        policy_container_free(other);
        policy_container_free(cased);
        policy_container_free(upper);
    }

    /* §6.7.3.3 STEP 5.2.2 — THE HASH ARM, which used to be a DFAIL naming the digest to build. The expected
       values are the base64 of FIPS 180-4's digest over the same twelve bytes the fixture's first <style>
       carries, produced by an implementation cross-checked against RFC 6234's published vectors — the same
       oracle secure_hash_selftest above uses, and for the same reason.
       WHAT MAKES THIS THE TEST AND NOT A ROUND TRIP is the second half of each pair: ONE BYTE of the published
       hash is changed, and the identical element must then be Blocked. A hash arm that answered "Matches" for
       everything, or that compared lengths and nothing else, passes the first line of every pair. */
    {
        static const char S256[] = "style-src 'sha256-p0bF+un5yUb9MBO6xRb8kPHlY2BdpHVtLiFkDrZPF64='";
        static const char S384[] = "style-src 'sha384-fmjM3tAll81TWJvySQni8SaBymKJ5GlctvLrjS0TwyC8mMAW"
                                                    "6RDB6buj8mJRR2Dg'";
        static const char S512[] = "style-src 'sha512-ADKwpJY0f2osTsQ2rmUDaXZKZ3/ULiwyJYXVFAAUxw8Oh4Bq"
                                                    "MFlllZdCVwhLKbNk4+NFO7HzMJ3X7I4K69XhLQ=='";
        /* THE SAME SHA-512 HASH SPELLED IN BASE64URL — `/` written `_` and `+` written `-`, which is what
           §2.3.1's base64-value grammar admits and what §6.7.3.3 step 5.2.2's replacement normalises. The two policies
           must give the SAME verdict, and the vector was picked because its base64 contains both characters:
           a hash with neither would pass this line with no replacement implemented at all. */
        static const char S512URL[] = "style-src 'sha512-ADKwpJY0f2osTsQ2rmUDaXZKZ3_ULiwyJYXVFAAUxw8Oh4Bq"
                                                       "MFlllZdCVwhLKbNk4-NFO7HzMJ3X7I4K69XhLQ=='";
        /* The last character of the base64-value changed, and nothing else. */
        static const char S256BAD[] = "style-src 'sha256-p0bF+un5yUb9MBO6xRb8kPHlY2BdpHVtLiFkDrZPF65='";
        /* §2.3.1's ABNF literals are case-insensitive (RFC 5234 §2.3), which for a hash-source is the
           ALGORITHM half; step 5.2.2 says so again in its own words ("an ASCII case-insensitive match for
           "sha256""). The base64-value stays data. */
        static const char S256CASE[] = "style-src 'SHA256-p0bF+un5yUb9MBO6xRb8kPHlY2BdpHVtLiFkDrZPF64='";
        /* §2.3.1 admits sha256/sha384/sha512 and NOTHING ELSE, so this expression is not a hash-source at all:
           §6.7.3.2 therefore ignores it, `'unsafe-inline'` is NOT overridden, and the element runs. It is the
           one case where the grammar's exactness is observable from a policy. */
        static const char S1[] = "style-src 'unsafe-inline' 'sha1-b4xQTHDAiKMmuZc8XlQ3hGJcGh0='";
        static const struct { const char *policy; int expect; const char *why; } ROWS[] = {
            { S256,    1, "a <style> whose SHA-256 the policy publishes must RUN — the whole point of a hash "
                          "source, and the answer 'Does Not Match' would have blocked the page's own block" },
            { S384,    1, "the same, with §6.7.3.3 step 5.2.2's SHA-384 arm" },
            { S512,    1, "the same, with its SHA-512 arm" },
            { S512URL, 1, "a base64url-spelled hash must match the same block — step 5.2.2 replaces '-' with "
                          "'+' and '_' with '/' before comparing" },
            { "style-src 'sha256-p0bF+un5yUb9MBO6xRb8kPHlY2BdpHVtLiFkDrZPF64'", 1, "no padding is needed" },
            { "style-src 'sha-256-p0bF+un5yUb9MBO6xRb8kPHlY2BdpHVtLiFkDrZPF64='", 1, "nor sha256's spelling" },
            { "style-src 'unsafe-inline' 'sha256-abcde'", 1, "a value that does not decode is no hash-source" },
            { "style-src 'unsafe-inline' 'ed25519-abcd'", 0, "a public key overrides 'unsafe-inline'" },
            { "style-src 'unsafe-inline' 'url-sha256-abcd'", 1, "a URL's hash does not" },
            { "default-src 'unsafe-inline' 'strict-dynamic'", 0, "'strict-dynamic' in default-src does" },
            { "style-src 'unsafe-inline' 'strict-dynamic'", 1, "and in style-src does not" },
            { S256CASE,1, "the hash-algorithm part is matched ASCII case-insensitively" },
            { S256BAD, 0, "one byte of the published hash changed must BLOCK the identical element" },
            { S1,      1, "'sha1-…' is not a hash-source in §2.3.1's grammar, so §6.7.3.2 ignores it and the "
                          "'unsafe-inline' beside it is NOT overridden" },
        };
        size_t k;

        for (k = 0; k < sizeof ROWS / sizeof ROWS[0]; k++) {
            PolicyContainer *p = policy_container_new(ROWS[k].policy, NULL, self_origin, NULL,
                                                      serialized_embedder_policy_new(), /*integrity policy*/ NULL);

            CHECK(!!policy_allows_inline(csp_reporter_none(), p, CSP_INLINE_STYLE, bare, "", S, slen) ==
                      ROWS[k].expect,
                  ROWS[k].why);
            /* The ELEMENT is not what a hash arm reads — §6.7.3.3 step 5 is over `source` alone — so the
               nonce-less and the nonced element must answer alike under a hash policy. */
            CHECK(!!policy_allows_inline(csp_reporter_none(), p, CSP_INLINE_STYLE, nonced, "abc", S, slen) == ROWS[k].expect,
                  "§6.7.3.3's hash arm reads the SOURCE and not the element, so a nonce on the element must "
                  "not change its answer");
            policy_container_free(p);
        }

        /* §6.7.3.3 STEPS 3-4's 'unsafe-hashes' FLAG, which is the whole of what extends the hash arm past
           "script" and "style". Without it a STYLE ATTRIBUTE's source never reaches step 5 at all. */
        {
            PolicyContainer *plain = policy_container_new(S256, NULL, self_origin, NULL,
                                                          serialized_embedder_policy_new(),
                                                          /*integrity policy*/ NULL);
            PolicyContainer *hashes = policy_container_new(
                "style-src 'unsafe-hashes' 'sha256-p0bF+un5yUb9MBO6xRb8kPHlY2BdpHVtLiFkDrZPF64='", NULL,
                self_origin, NULL, serialized_embedder_policy_new(), /*integrity policy*/ NULL);

            CHECK(!policy_allows_inline(csp_reporter_none(), plain, CSP_INLINE_STYLE_ATTRIBUTE, bare, "", S, slen),
                  "a hash alone must NOT admit a style attribute — §6.7.3.3 step 5's condition is `type is "
                  "\"script\" or \"style\", or unsafe-hashes flag is true`");
            CHECK(policy_allows_inline(csp_reporter_none(), hashes, CSP_INLINE_STYLE_ATTRIBUTE, bare, "", S, slen),
                  "…and 'unsafe-hashes' beside it must, which is the only thing that flag does");
            policy_container_free(plain);
            policy_container_free(hashes);
        }
    }
    dom_document_destroy(dom);
}

TF_SELFTEST(csp_element_matching_selftest);

/* The container a parsed document ends up with: document_policy_new's created-with list, then HTML §4.2.5.3 step 5
   for each element in tree order, as core/dom/document.c's document_parsed performs it through
   document_meta_csp_process (these trees have no Document record to hold the container, so no object owns it,
   no flow runs, and the append's owner is JS_UNDEFINED). */
static PolicyContainer *tf_policy_parsed(lxb_html_document_t *dom, const char *csp, const char *csp_report_only,
                                         const Origin *self_origin, SerializedEmbedderPolicy embedder,
                                         const char *integrity_policy)
{
    PolicyContainer *p = document_policy_new(csp, csp_report_only, self_origin, embedder, integrity_policy, NULL);
    lxb_dom_node_t *cur;

    for (cur = lxb_dom_interface_node(dom)->first_child; cur; ) {
        char *delivered = html_meta_csp_policies(cur);

        if (delivered) { policy_container_enforce_policies(NULL, JS_UNDEFINED, p, delivered); free(delivered); }
        if (cur->first_child) { cur = cur->first_child; continue; }
        while (cur && !cur->next) cur = cur->parent;
        if (cur) cur = cur->next;
    }
    return p;
}

/* WHAT MAKES THE CONTAINER LOAD-BEARING, which the parser test above does not reach: the parse can be perfect
   and still answer for nothing if neither of the document's two policy sources gets to it — the response's
   header and its own `<meta>`. Its own tree, because that is what makes it exercisable at all. */
static void document_policy_selftest(void)
{
    static const char *SRC =
        "<html><head>"
        "<meta charset=utf-8>"
        "<meta http-equiv='Content-Security-Policy' content=\"script-src 'unsafe-inline'\">"
        "<meta http-equiv='refresh' content='0'>"
        /* CASE-INSENSITIVE, which is how a real page spells it, and a SECOND policy — CSP composes by
           INTERSECTION, so a later policy can only narrow. Taking the last one instead would have reported
           this page as permitting eval. */
        "<meta HTTP-EQUIV='content-security-policy' content=\"script-src 'self'\">"
        "</head><body></body></html>";
    lxb_html_document_t *dom = dom_document_create();
    PolicyContainer *p, *empty;
    lxb_html_document_t *plain;
    const Origin *self_origin = origin_parse("https://x.test");

    html_parse_document(dom, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED, (const lxb_char_t *)SRC, strlen(SRC));
    p = tf_policy_parsed(dom, NULL, NULL, self_origin, serialized_embedder_policy_new(), /*integrity policy*/ NULL);
    CHECK(policy_container_csp(p) != NULL, "the meta scan found no policy in a document that declares two");
    CHECK(!csp_ok(p, CSP_INLINE_SCRIPT_ATTRIBUTE),
          "two meta policies must INTERSECT — the second's 'self' forbids what the first's 'unsafe-inline' "
          "permits, and a scan that let the last one win would report a live handler on a page that blocks it");
    CHECK(!policy_allows_string_compilation(csp_reporter_none(), p, false, NULL, 0), "neither meta policy carries 'unsafe-eval'");

    /* A page with no CSP at all is the overwhelmingly common one, and the scan must not invent a policy for
       it — an empty container that answered "blocked" would suppress every real finding on every such page. */
    plain = dom_document_create();
    html_parse_document(plain, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED, (const lxb_char_t *)"<html><body></body></html>", 26);
    empty = tf_policy_parsed(plain, NULL, NULL, self_origin, serialized_embedder_policy_new(),
                                                          /*integrity policy*/ NULL);
    CHECK(csp_ok(empty, CSP_INLINE_SCRIPT_ATTRIBUTE), "a document with no meta CSP must permit everything");

    {
        /* §7.2.6's OTHER HALF. The response header and the `<meta>` policies are ONE LIST and every policy in
           it is enforced, so a header that forbids inline must still forbid it on a page whose meta permits it
           — which is exactly the page above. The engine's entry point used to drop the header, so this page
           reported a live inline handler that the real response kills. */
        PolicyContainer *hdr = tf_policy_parsed(plain, "script-src 'self'", NULL, self_origin,
        serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        PolicyContainer *both = tf_policy_parsed(dom, "default-src 'unsafe-inline'", NULL, self_origin,
        serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        CHECK(!csp_ok(hdr, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "a header-borne policy must be enforced on a document whose tree declares none");
        CHECK(!csp_ok(both, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "the header and the meta policies are ONE LIST — a permissive header cannot widen a narrow meta");
        policy_container_free(hdr);
        policy_container_free(both);
    }

    {
        /* HTML §4.2.5.3 "Pragma directives"' TWO REFUSALS, which are the two ways a browser enforces LESS than
           the markup says — and therefore the two ways an engine that skips them SUPPRESSES a real finding.
           Step 1 returns for a `meta` that is not a CHILD OF A `head`, which is exactly the shape an HTML
           injection produces; step 4 removes `report-uri`, `frame-ancestors` and `sandbox` before the policy
           is enforced, and `sandbox` is the one this engine could previously only assert about. */
        static const char *BODY_META =
            "<html><head></head><body>"
            "<meta http-equiv='Content-Security-Policy' content=\"script-src 'none'\">"
            "</body></html>";
        /* `sandbox` FIRST so that a build which merged it would carry it into the list's LAST sandbox
           directive, which is the one §7.1.5 reads; `frame-ancestors` and `report-uri` beside it because step
           4 names all three and a removal written for one of them would pass a fixture that tests one. */
        static const char *HEAD_STRIPPED =
            "<html><head>"
            "<meta http-equiv='Content-Security-Policy' "
            "content=\"sandbox allow-scripts; frame-ancestors 'none'; report-uri /r; script-src 'self'\">"
            "</head><body></body></html>";
        lxb_html_document_t *body_dom = dom_document_create();
        lxb_html_document_t *strip_dom = dom_document_create();
        PolicyContainer *body_p, *strip_p;
        const char *strip_text;

        html_parse_document(body_dom, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED,
                            (const lxb_char_t *)BODY_META, strlen(BODY_META));
        body_p = tf_policy_parsed(body_dom, NULL, NULL, self_origin, serialized_embedder_policy_new(),
                                                                  /*integrity policy*/ NULL);
        CHECK(policy_container_csp(body_p) == NULL,
              "a `<meta http-equiv=Content-Security-Policy>` in the BODY delivered a policy — §4.2.5.3 step 1 "
              "returns for a meta that is not a child of a head, so enforcing it judges the page under a "
              "policy no browser applies and drops every breakout that policy would have killed");
        CHECK(csp_ok(body_p, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "a body-placed meta policy blocked an inline handler that every browser runs");

        html_parse_document(strip_dom, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED,
                            (const lxb_char_t *)HEAD_STRIPPED, strlen(HEAD_STRIPPED));
        strip_p = tf_policy_parsed(strip_dom, NULL, NULL, self_origin, serialized_embedder_policy_new(),
                                                                    /*integrity policy*/ NULL);
        strip_text = policy_container_csp(strip_p);
        CHECK(strip_text != NULL, "the surviving directive of a stripped meta policy delivered nothing at all");
        CHECK(strstr(strip_text, "sandbox") == NULL && strstr(strip_text, "frame-ancestors") == NULL &&
              strstr(strip_text, "report-uri") == NULL,
              "§4.2.5.3 step 4's three directives survived into a document's CSP list — `sandbox` there is "
              "read by §7.1.5's CSP-derived sandboxing flags as if the server had sent it");
        CHECK(policy_csp_derived_sandboxing_flags(strip_text, strlen(strip_text)) == 0,
              "a `<meta>`-delivered `sandbox` sandboxed a Document whose response did not");
        CHECK(!csp_ok(strip_p, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "the directives step 4 does NOT remove must still be enforced — a removal that took the whole "
              "policy would report every gated sink on such a page as unblocked");

        {
            /* Chrome enforces a pragma's comma-delimited parts each as a policy, on any descendant of a `head`. */
            static const char *HEAD_COMMA =
                "<html><head><noscript>"
                "<meta http-equiv='Content-Security-Policy' content=\"img-src *, script-src 'self', sandbox\">"
                "</noscript></head><body></body></html>";
            lxb_html_document_t *comma_dom = dom_document_create();
            PolicyContainer *comma_p;

            html_parse_document(comma_dom, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED,
                                (const lxb_char_t *)HEAD_COMMA, strlen(HEAD_COMMA));
            comma_p = tf_policy_parsed(comma_dom, NULL, NULL, self_origin, serialized_embedder_policy_new(),
                                       /*integrity policy*/ NULL);
            CHECK(policy_container_csp_list(comma_p)->n_policies == 2,
                  "a `<meta>` of two policies and a `sandbox` did not deliver exactly two");
            CHECK(!csp_ok(comma_p, CSP_INLINE_SCRIPT_ATTRIBUTE),
                  "a `<meta>`'s second policy was not enforced");
            policy_container_free(comma_p);
            dom_document_destroy(comma_dom);
        }

        policy_container_free(body_p);
        policy_container_free(strip_p);
        dom_document_destroy(body_dom);
        dom_document_destroy(strip_dom);
    }

    {
        /* HTML §4.2.5.3 "Pragma directives"' STEP 5 AFTER THE DOCUMENT EXISTS — the delivery the batch walk
           above structurally cannot see. HTML puts it in its own words beside the steps ("prior to dynamically
           inserting a meta element with an http-equiv attribute in the Content security policy state"), and
           its cost is one-directional: a policy dropped here judges the page under a MORE PERMISSIVE list than
           it has, which is a breakout the real policy kills reported as a working exploit.
           THE PAIR OF POLICIES IS CSP §8.1 "The effect of multiple policies"' OWN EXAMPLE, one policy per
           delivery: "Enforcing both policies means that a potential connection would have to pass through both
           unscathed." So the container built from a permissive header must come out of the append REFUSING
           what the appended policy refuses — which a REPLACE would get backwards in one direction and a DROP
           in the other, and only running both catches both. */
        PolicyContainer *grown = tf_policy_parsed(plain, "script-src 'unsafe-inline'", NULL, self_origin,
                                                     serialized_embedder_policy_new(), /*integrity policy*/ NULL);
        const CspList *list;

        CHECK(csp_ok(grown, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "the header-delivered 'unsafe-inline' must permit an inline handler BEFORE anything is appended "
              "— a fixture that starts blocked cannot tell an append from a no-op");
        policy_container_enforce_policies(NULL, JS_UNDEFINED, grown, "script-src 'self'");
        list = policy_container_csp_list(grown);
        CHECK(list != NULL && list->n_policies == 2,
              "enforcing a policy on a container that already held one did not leave TWO — CSP §2.2 makes the "
              "list a LIST, and a count of one is the second delivery replacing the first or being dropped");
        CHECK(list->self_origin == self_origin,
              "the appended list lost CSP §2.2's SELF-ORIGIN — §2.2.2 states it from outside the bytes, so a "
              "re-parse cannot recover one and every `'self'` on the page would afterwards match nothing");
        CHECK(!csp_ok(grown, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "an appended `script-src 'self'` did not narrow a list whose first policy says 'unsafe-inline' "
              "— CSP §8.1 makes content run only if EVERY policy permits it, so this page's inline handler is "
              "dead in every browser and would be reported here as a live XSS");

        /* AND ONTO A CONTAINER THAT HELD NONE, which is the common shape: a page with no `Content-Security-
           Policy` header and no parsed `<meta>` whose script installs one. The empty container is a real
           container holding zero policies, so the append is the same operation and not a construction. */
        policy_container_enforce_policies(NULL, JS_UNDEFINED, empty, "script-src 'self'");
        CHECK(policy_container_csp_list(empty)->n_policies == 1,
              "enforcing the FIRST policy of a document's life left no policy — an empty list is a list, and a "
              "container that cannot take its first append is one no scripted policy ever reaches");
        CHECK(!csp_ok(empty, CSP_INLINE_SCRIPT_ATTRIBUTE),
              "a policy installed by script on a page that shipped none was not enforced — that page's inline "
              "handlers are dead in every browser");
        CHECK(policy_container_csp(empty) != NULL && strstr(policy_container_csp(empty), "script-src") != NULL,
              "the grown container reports no policy TEXT — it is what a report quotes as `cspBlocks` and what "
              "§7.1.7's clone travels as, so a list that grew without its text is a finding that names the "
              "policy blocking it as nothing at all");
        policy_container_free(grown);
    }

    policy_container_free(p);
    policy_container_free(empty);
    dom_document_destroy(dom);
    dom_document_destroy(plain);
}

TF_SELFTEST(document_policy_selftest);
