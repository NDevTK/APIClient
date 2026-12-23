#include "core/css/css_var.h"

#include "check.h"
#include "test_forced_selftest.h"

/* css-variables-1 §3 "Using Cascading Variables: the var() notation" over a source that is two tables of custom properties, a
 * parent's and its child's, and no element: strings, nesting, ident boundaries, scopes and cycles, which are answerable
 * before a runtime exists. What an element's cascade and registrations make of them is a document's (fixture/customprop.h). */
typedef struct { const char *name, *value; } TfVar;
static const TfVar TF_PARENT[] = {
    { "--set", "rgb(1, 2, 3)" }, { "--loop", "var(--loop)" },  { "--self", "var(--self, 1)" },
    { "--one", "var(--two, 1)" }, { "--two", "var(--one, 2)" }, { "--via", "var(--set)" },
    { "--bad", "var(--unset)" }, { "--n", "5" }, { "--e", "" }, { "--up", "var(--own)" }, { "--own", "up" },
    { "--late", "var(--n, var(--late))" }, { "--spaced", "var(--unset,  a  b )x" }, { "--px", "var(--n)px" },
    { "--quote", "\"a\"var(--n)" }, { "--note", "a/* it's var( */b" }, { "--esc", "var(--\\6e )" }, { NULL, NULL },
};
static const TfVar TF_CHILD[] = { { "--own", "down" }, { "--child", "var(--up) var(--own)" }, { NULL, NULL } };

static CssVarValue tf_var_value(void *scope, const char *name)
{
    const TfVar *const from[2] = { scope, TF_PARENT };

    for (size_t t = 0; t < 2; t++)
        for (const TfVar *v = from[t]; v->name != NULL; v++)
            if (strcmp(v->name, name) == 0) {
                char *text = strdup(v->value);

                CHECK(text != NULL, "OOM in the var() fixture's source");
                return (CssVarValue){ .scope = (void *)from[t], .text = text };
            }
    return (CssVarValue){ .scope = scope, .computed = true };
}

static CssVarValue tf_var_computed(void *asked, void *scope, const char *name, char *text)
{
    (void)asked; (void)name;
    return (CssVarValue){ .scope = scope, .text = text, .computed = true };
}

static const CssVarSource TF_SOURCE = { tf_var_value, tf_var_computed };

static void tf_var_check(const char *in, char *got, const char *want)
{
    CHECKF((got == NULL) == (want == NULL) && (got == NULL || strcmp(got, want) == 0),
           "css-variables-1 §3: `%s` is `%s` and was substituted to `%s`", in, want ? want : "(invalid)", got ? got : "(invalid)");
    free(got);
}

static void tf_var_is(const char *in, const char *want)
{
    tf_var_check(in, css_var_substitute(in, &TF_SOURCE, (void *)TF_CHILD), want);
}

static void tf_custom_is(const char *name, const char *want)
{
    tf_var_check(name, css_var_custom_computed(name, &TF_SOURCE, (void *)TF_CHILD), want);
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
    CHECK(css_var_references("env(q 1 2, 3px)") && !css_var_references("env()") && !css_var_references("env(q x)") &&
              !css_var_references("env(1q)") && !css_var_references("url(var(--x))") && !css_var_references("a/* var(--x) */"),
          "an env() must be read by its grammar, and nothing in an unquoted url or a comment is a function");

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
    tf_var_is("var(--two, red)", "red");
    /* A fallback that is not used makes no cycle. */
    tf_custom_is("--late", "5");

    /* An inherited value's var()s are the declaring element's, not the reader's. */
    tf_custom_is("--child", "up down");
    tf_var_is("var(--up)", "up");

    /* css-syntax-3 §9's comments, which a property that is not custom reads as spaces, and an escaped name. */
    tf_custom_is("--px", "5/**/px");
    tf_custom_is("--spaced", "a  b/**/x");
    tf_custom_is("--quote", "\"a\"5");
    tf_custom_is("--note", "a/* it's var( */b");
    tf_custom_is("--esc", "5");
    tf_var_is("var(--n)px", "5 px");
    tf_var_is("var(--n)var(--e)var(--n) -var(--n)", "5 5 -var(--n)");

    tf_var_is("calc(5px + env(safe-area-inset-top))", "calc(5px + 0px)");
    tf_var_is("env(q 0, var(--set))", "rgb(1, 2, 3)");
    tf_var_is("env(q)", NULL);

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
