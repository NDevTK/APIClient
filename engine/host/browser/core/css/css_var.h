/* css-variables-1 §3 "Using Cascading Variables: the var() notation" and css-env-1 §3 "Using Environment Variables: the env()
 * notation", as css-values-5's "Appendix A: Arbitrary Substitution Functions" puts them into a value: the syntax half, which
 * finds the functions, splices in what they stand for and finds the cycles. What a custom property's value is on an element
 * is the caller's source's (core/css/css_custom_property.h).
 *
 * Named residual. Not covered: the other substitution functions css-values-5 defines (attr(), if(), inherit(), dashed
 * functions). Next diff builds: each as an arm beside env()'s. Absence shows as: a declaration that holds one computing as if
 * it were not there. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_VAR_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_VAR_H
#include <stdbool.h>
#include <stddef.h>

/* Whether `value` holds a var() or an env() and every one in it is valid by its own argument grammar, which css-values-5
   "Resolving in Properties" asks before it assumes the value valid at parse time; `var(b)` leaves a value to its property's
   grammar. A `var(` in a string or a comment is no function, nor is the end of a longer ident. */
bool css_var_references(const char *value);

/* Where a custom property's value stands for an element. */
typedef struct {
    void *scope;      /* the element whose declaration `text` is: its var()s name that element's properties */
    char *text;       /* owned; NULL for css-variables-1 §2.2's guaranteed-invalid value, which `computed` goes with */
    bool  computed;   /* `text` is the computed value, in which nothing is substituted again */
} CssVarValue;

/* What a walk asks of the tree; `name` is unescaped and has its two dashes. */
typedef struct {
    CssVarValue (*value)(void *scope, const char *name);
    /* The walk ended the value `scope` declares: `text`, taken, is it substituted, or NULL where that failed or it is in a
       cycle. Answers the computed value, or the value to go on with in its place where the property defaults instead.
       `asked` is the element `value` was asked on. */
    CssVarValue (*computed)(void *asked, void *scope, const char *name, char *text);
} CssVarSource;

/* `value`, declared by the element `scope` for a property that is not custom, with its functions replaced and its comments
   made spaces. OWNED; NULL where it is invalid at computed-value time, which is `unset` and no earlier declaration. */
char *css_var_substitute(const char *value, const CssVarSource *source, void *scope);

/* The computed value of the custom property `name` on `scope`: its tokens after substitution, a comment between two that
   would else be read as one (css-syntax-3 §9 "Serialization"). OWNED; NULL for the guaranteed-invalid value. */
char *css_var_custom_computed(const char *name, const CssVarSource *source, void *scope);

#endif
