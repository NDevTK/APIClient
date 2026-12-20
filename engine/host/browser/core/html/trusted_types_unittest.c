#include "core/html/trusted_types.h"

#include "check.h"
#include "test_forced_selftest.h"

static void trusted_types_selftest(void)
{
    /* "No Content-Security-Policy" is the overwhelmingly common case, and a wrong default here would throw a
       TypeError out of every innerHTML assignment on the web. */
    CHECK(!trusted_types_required_by(NULL, TRUSTED_TYPE_HTML), "no policy must require no trusted type");
    CHECK(!trusted_types_required_by("script-src 'self'", TRUSTED_TYPE_HTML),
          "a policy without require-trusted-types-for must require no trusted type");
    CHECK(trusted_types_required_by("require-trusted-types-for 'script'", TRUSTED_TYPE_HTML),
          "require-trusted-types-for 'script' must require one at an HTML sink");
    /* CSP §2.2: directives are `;`-delimited within one policy, so the directive is found wherever it sits. */
    CHECK(trusted_types_required_by("script-src 'self'; require-trusted-types-for 'script'", TRUSTED_TYPE_SCRIPT),
          "a directive after another in the same policy must still be read");
    /* And POLICIES are `,`-delimited, enforced independently — so ANY of them requiring trusted types requires
       them, which is the opposite quantifier from policy_allows_inline and the one a copy of that loop would get
       wrong. */
    CHECK(trusted_types_required_by("default-src 'none', require-trusted-types-for 'script'",
                                    TRUSTED_TYPE_SCRIPT_URL),
          "a second policy in the list requiring trusted types must require them");
    /* The grammar writes a sink group as a QUOTED keyword. An unquoted token is not the keyword, and a
       directive with no value covers no group — the value IS the set it covers. */
    CHECK(!trusted_types_required_by("require-trusted-types-for script", TRUSTED_TYPE_HTML),
          "an unquoted sink group is not the keyword");
    CHECK(!trusted_types_required_by("require-trusted-types-for", TRUSTED_TYPE_HTML),
          "a directive with no value requires nothing");

    /* §3.10's four table rows and its event-handler rule. The sink NAME is checked as well as the type: it is
       what a violation report identifies, and two sinks reporting one name are one sink to whoever reads it. */
    {
        static const char *HTML_NS = "http://www.w3.org/1999/xhtml";
        static const char *SVG_NS = "http://www.w3.org/2000/svg";
        static const char *XLINK_NS = "http://www.w3.org/1999/xlink";
        TrustedTypeKind k;
        char sink[96];

        CHECK(trusted_types_attribute_data(HTML_NS, "iframe", NULL, "srcdoc", &k, sink, sizeof(sink)) &&
              k == TRUSTED_TYPE_HTML && strcmp(sink, "HTMLIFrameElement srcdoc") == 0,
              "an iframe's srcdoc is the TrustedHTML row");
        CHECK(trusted_types_attribute_data(HTML_NS, "script", NULL, "src", &k, sink, sizeof(sink)) &&
              k == TRUSTED_TYPE_SCRIPT_URL && strcmp(sink, "HTMLScriptElement src") == 0,
              "a script's src is the TrustedScriptURL row");
        CHECK(trusted_types_attribute_data(SVG_NS, "script", NULL, "href", &k, sink, sizeof(sink)) &&
              k == TRUSTED_TYPE_SCRIPT_URL, "an SVG script's href is the TrustedScriptURL row");
        CHECK(trusted_types_attribute_data(SVG_NS, "script", XLINK_NS, "href", &k, sink, sizeof(sink)) &&
              k == TRUSTED_TYPE_SCRIPT_URL, "an SVG script's xlink:href is its own TrustedScriptURL row");
        /* The INTERFACE is what the first column names, and an `iframe`'s src is not its srcdoc — a row read
           as "any element, this attribute" would make every `img.src` a Trusted Types sink. */
        CHECK(!trusted_types_attribute_data(HTML_NS, "iframe", NULL, "src", &k, sink, sizeof(sink)),
              "an iframe's src is not in the table");
        CHECK(!trusted_types_attribute_data(HTML_NS, "img", NULL, "src", &k, sink, sizeof(sink)),
              "an img's src is not the script row");
        CHECK(!trusted_types_attribute_data(SVG_NS, "script", NULL, "src", &k, sink, sizeof(sink)),
              "an SVG script's src is not its href row");
        /* STEP 2, which precedes the table and builds its sink name out of the attribute. */
        CHECK(trusted_types_attribute_data(HTML_NS, "div", NULL, "onclick", &k, sink, sizeof(sink)) &&
              k == TRUSTED_TYPE_SCRIPT && strcmp(sink, "Element onclick") == 0,
              "an event handler content attribute is a TrustedScript sink named after itself");
        CHECK(trusted_types_attribute_data(SVG_NS, "circle", NULL, "onload", &k, sink, sizeof(sink)) &&
              k == TRUSTED_TYPE_SCRIPT, "step 2 covers the SVG namespace as well as HTML");
        /* An attribute NAMESPACE is what step 2 requires to be null, and `ongoing` is not a handler name — a
           prefix match would make it one. */
        CHECK(!trusted_types_attribute_data(HTML_NS, "div", XLINK_NS, "onclick", &k, sink, sizeof(sink)),
              "a namespaced onclick is not an event handler content attribute");
        CHECK(!trusted_types_attribute_data(HTML_NS, "div", NULL, "ongoing", &k, sink, sizeof(sink)),
              "a name that merely starts like a handler is not one");
        CHECK(!trusted_types_attribute_data(HTML_NS, "div", NULL, "onclickx", &k, sink, sizeof(sink)),
              "a name that merely begins with a handler name is not one");
        CHECK(!trusted_types_attribute_data(HTML_NS, "div", NULL, "title", &k, sink, sizeof(sink)),
              "an ordinary attribute maps to nothing, which is nearly every attribute there is");
    }
}

TF_SELFTEST(trusted_types_selftest);
