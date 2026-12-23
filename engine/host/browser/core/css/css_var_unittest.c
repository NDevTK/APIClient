#include "core/css/css_var.h"

#include "check.h"
#include "test_forced_selftest.h"

/* css-variables-1 §3 "Using Cascading Variables: the var() notation" — the substitution, over a lookup that is
 * a table of custom properties and no element at all. The questions below are about strings, nesting, ident
 * boundaries and cycles, and every one of them is answerable before a runtime exists. What this fixture cannot
 * reach is the policy half — §7.2's inheritance of a custom property and the `unset` a failed substitution
 * becomes — because each of those needs a tree; they are exercised by a document.
 */
static char *tf_var_lookup(void *ud, const char *name, size_t name_n)
{
    /* Every other name is css-variables-1 §2.2's guaranteed-invalid value, which is what an undeclared custom
       property is. */
    static const char *const TABLE[][2] = {
        { "set", "rgb(1, 2, 3)" },     { "loop", "var(--loop)" },   { "self", "var(--self, 1)" },
        { "one", "var(--two)" },       { "two", "var(--one)" },     { "via", "var(--set)" },
        { "bad", "var(--unset)" },
    };
    size_t i;
    char *v;

    (void)ud;
    for (i = 0; i < COUNTOF(TABLE); i++)
        if (strlen(TABLE[i][0]) == name_n && strncmp(name, TABLE[i][0], name_n) == 0) {
            v = strdup(TABLE[i][1]);
            CHECK(v != NULL, "OOM in the var() fixture's lookup");
            return v;
        }
    return NULL;
}

static void tf_var_is(const char *in, const char *want)
{
    char *got = css_var_substitute(in, tf_var_lookup, NULL);

    if (want == NULL) {
        CHECKF(got == NULL,
               "css-variables-1 §3: `%s` must be INVALID AT COMPUTED-VALUE TIME and this substitution answered "
               "`%s`. A NULL here is what core/css/css_computed_value.c turns into CSS Cascade 5 §7.3.3's "
               "`unset`; a value instead would reach a property grammar that cannot parse it", in, got);
        return;
    }
    CHECKF(got != NULL,
           "css-variables-1 §3: `%s` must substitute to `%s` and answered INVALID AT COMPUTED-VALUE TIME. That "
           "is the arm that makes a whole declaration fall to its initial value, so answering it for a value "
           "that HAS a substitution is how a styled page renders unstyled", in, want);
    CHECKF(strcmp(got, want) == 0,
           "css-variables-1 §3: `%s` substituted to `%s` and must be `%s`", in, got, want);
    free(got);
}

static void css_var_selftest(void)
{
    /* THE SCAN. A `var(` is a FUNCTION TOKEN, so it is one only at an ident boundary and only outside a
       string — and each of these would otherwise corrupt a value that has nothing to do with this file. */
    CHECK(!css_var_references("rgb(1, 2, 3)"), "a value with no var() must not be reported as having one");
    CHECK(!css_var_references("\"var(--x)\""), "a var( inside a STRING is not a function token");
    CHECK(!css_var_references("-var(--x)"), "the tail of a longer ident is not a `var` function token");
    CHECK(css_var_references("var(--x)"), "a bare var() must be found");
    CHECK(css_var_references("calc(var(--w) * 2)"), "a nested var() must be found");
    CHECK(css_var_references("url(a) var(--x)"), "a var() after a url() must be found");
    CHECK(css_var_references("var( --x /**/ , var(--y,) )"), "white space, a comment and an empty fallback must be admitted");
    CHECK(css_var_references("var(--x"), "the end of the value closes a var()");
    CHECK(!css_var_references("var(x)") && !css_var_references("var()") && !css_var_references("var(--x y)") &&
              !css_var_references("var(--)") && !css_var_references("var(--x, var(y))"),
          "a var() whose arguments are not its grammar's makes the value none of a substitution's");

    /* §3's two shapes, which is the whole of what this landing claims. */
    tf_var_is("var(--set)", "rgb(1, 2, 3)");
    tf_var_is("var(--unset, rgb(1, 2, 3))", "rgb(1, 2, 3)");
    /* A DECLARED property WINS over the fallback — the fallback is used "instead", not as a default. */
    tf_var_is("var(--set, red)", "rgb(1, 2, 3)");
    /* §2.2: guaranteed-invalid with nothing to fall back to is where the DECLARATION dies. */
    tf_var_is("var(--unset)", NULL);
    /* A custom property's own var()s are substituted too, and one that does not substitute is guaranteed-invalid,
       so the var() naming it takes its fallback. */
    tf_var_is("var(--via)", "rgb(1, 2, 3)");
    tf_var_is("var(--bad, red)", "red");
    tf_var_is("var(--bad)", NULL);
    /* A property in a cycle computes to the guaranteed-invalid value: its own fallback is not used, and the
       var() that named it takes its own. */
    tf_var_is("var(--loop)", NULL);
    tf_var_is("var(--loop, red)", "red");
    tf_var_is("var(--self, 2)", "2");
    tf_var_is("var(--one, red)", "red");

    /* SUBSTITUTION IS INTO A VALUE AND NOT OVER ONE, so the text around it survives and a var() inside a
       function is spliced where it stood. */
    tf_var_is("1px solid var(--set)", "1px solid rgb(1, 2, 3)");
    tf_var_is("rgb(var(--unset, 1), 2, 3)", "rgb(1, 2, 3)");
    tf_var_is("var(--set) var(--set)", "rgb(1, 2, 3) rgb(1, 2, 3)");
    /* A value may legitimately name one property twice, and the cycle chain must not call the repeat a cycle —
       which is why it is a stack and not a seen-set. */
    tf_var_is("var(--via) var(--via)", "rgb(1, 2, 3) rgb(1, 2, 3)");

    /* The fallback is `<declaration-value>`, so it carries its own commas and its own var()s. */
    tf_var_is("var(--unset, a, b)", "a, b");
    tf_var_is("var(--unset, var(--set))", "rgb(1, 2, 3)");
    tf_var_is("var(--unset, var(--alsounset, fine))", "fine");

    /* A STRING IS NOT SCANNED, so a page's own text is never rewritten. */
    tf_var_is("\"var(--set)\"", "\"var(--set)\"");

    /* §3's first argument is a `<custom-property-name>` and nothing else. Each of these is a value this
       engine cannot compute, and passing the text through would hand a property grammar a function it will
       read as a keyword rather than as the failure it is. */
    tf_var_is("var(width)", NULL);
    tf_var_is("var(--)", NULL);
    tf_var_is("var()", NULL);
}

TF_SELFTEST(css_var_selftest);
