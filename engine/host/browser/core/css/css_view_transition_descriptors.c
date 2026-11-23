/* CSS View Transitions 2 §8.3.1 "The @view-transition rule"'s descriptors. See css_view_transition_descriptors.h.
   The values are tokenized with lexbor's CSS tokenizer, so an escaped identifier (`abc\ xyz`) is one
   `<custom-ident>` whose value is `abc xyz`, as CSS Syntax 3 decides it. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_malloc, lexbor_realloc: the allocator the engine gives its refusal edge */
#include <lexbor/css/syntax/token.h>
#include <lexbor/css/syntax/tokenizer.h>

#include "check.h"
#include "core/css/css_defaulting.h"   /* CSS Values 4 §4.2's `<custom-ident>` exclusions */
#include "core/css/css_serialize.h"
#include "core/css/css_view_transition_descriptors.h"

/* An ASCII case-insensitive match against a lowercase keyword, which is how CSS compares keywords. */
static bool vt_keyword_is(const char *s, const char *lower)
{
    size_t i;

    for (i = 0; lower[i]; i++) {
        char c = s[i];

        if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        if (c != lower[i]) return false;
    }
    return s[i] == '\0';
}

bool css_view_transition_descriptor(const char *name)
{
    DCHECK(name != NULL, "an @view-transition descriptor was asked about no name");
    return strcmp(name, "navigation") == 0 || strcmp(name, "types") == 0;
}

/* Every identifier `value` holds, in order, unescaped; false when it holds any other component value (a
   comma, a number, a delimiter, a function), which no grammar here admits. Whitespace and comments separate
   the identifiers and are not components. Nothing is allocated on false. */
static bool vt_idents(const char *value, size_t len, CssViewTransitionTypes *out)
{
    lxb_css_syntax_tokenizer_t *tkz = lxb_css_syntax_tokenizer_create();
    CssViewTransitionTypes got = { NULL, 0 };
    bool ok = false;

    CHECK(tkz != NULL, "cssom: the @view-transition descriptor tokenizer allocation failed");
    if (lxb_css_syntax_tokenizer_init(tkz) != LXB_STATUS_OK) goto done;
    lxb_css_syntax_tokenizer_buffer_set(tkz, (const lxb_char_t *)value, len);
    for (;;) {
        lxb_css_syntax_token_t *t = lxb_css_syntax_token(tkz);
        const lxb_css_syntax_token_string_t *s;
        char *one, **grown;

        if (t == NULL) goto done;
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE || t->type == LXB_CSS_SYNTAX_TOKEN_COMMENT) {
            lxb_css_syntax_token_consume(tkz);
            continue;
        }
        if (t->type != LXB_CSS_SYNTAX_TOKEN_IDENT) goto done;
        /* The token's cooked bytes live in the tokenizer's buffer only until the next token is asked for. */
        s = lxb_css_syntax_token_string(t);
        one = lexbor_malloc(s->length + 1);
        CHECK(one != NULL, "cssom: OOM copying an @view-transition descriptor's identifier");
        memcpy(one, s->data, s->length);
        one[s->length] = '\0';
        grown = lexbor_realloc(got.v, (size_t)(got.n + 1) * sizeof(*grown));
        CHECK(grown != NULL, "cssom: OOM collecting an @view-transition descriptor's identifiers");
        got.v = grown;
        got.v[got.n++] = one;
        lxb_css_syntax_token_consume(tkz);
    }
    ok = true;

done:
    lxb_css_syntax_tokenizer_destroy(tkz);
    if (ok) *out = got;
    else css_view_transition_types_free(&got);
    return ok;
}

void css_view_transition_types_free(CssViewTransitionTypes *t)
{
    unsigned i;

    DCHECK(t != NULL, "an @view-transition types list was freed through no list");
    for (i = 0; i < t->n; i++) free(t->v[i]);
    free(t->v);
    t->v = NULL;
    t->n = 0;
}

bool css_view_transition_types(const char *value, size_t len, CssViewTransitionTypes *out)
{
    CssViewTransitionTypes got;
    unsigned i;

    DCHECK(value != NULL && out != NULL, "the @view-transition types grammar was asked about no value");
    if (!vt_idents(value, len, &got)) return false;
    if (got.n == 1 && vt_keyword_is(got.v[0], "none")) {
        css_view_transition_types_free(&got);
        *out = got;
        return true;
    }
    /* `<view-transition-type>+`: one or more, each a `<custom-ident>` (CSS Values 4 §4.2 excludes the
       CSS-wide keywords and `default`), not `none`, and not starting with the string "-ua-" — a string
       prefix, so `-uA-x` is a type. */
    for (i = 0; i < got.n; i++)
        if (css_custom_ident_excluded(got.v[i]) || vt_keyword_is(got.v[i], "none") ||
            strncmp(got.v[i], "-ua-", 4) == 0)
            break;
    if (got.n == 0 || i < got.n) {
        css_view_transition_types_free(&got);
        return false;
    }
    *out = got;
    return true;
}

/* The `types` value serialized: `none`, or each type through CSSOM §2.1's "serialize an identifier" joined
   by single spaces. Owned. */
static char *vt_types_text(const CssViewTransitionTypes *t)
{
    size_t n = 0, at = 0;
    char **parts;
    char *out;
    unsigned i;

    if (t->n == 0) {
        out = lexbor_malloc(sizeof "none");
        CHECK(out != NULL, "cssom: OOM serializing an @view-transition types value");
        memcpy(out, "none", sizeof "none");
        return out;
    }
    parts = lexbor_malloc(t->n * sizeof(*parts));
    CHECK(parts != NULL, "cssom: OOM serializing an @view-transition types value");
    for (i = 0; i < t->n; i++) {
        parts[i] = css_serialize_identifier(t->v[i], strlen(t->v[i]));
        n += strlen(parts[i]) + 1;
    }
    out = lexbor_malloc(n);
    CHECK(out != NULL, "cssom: OOM serializing an @view-transition types value");
    for (i = 0; i < t->n; i++) {
        size_t pl = strlen(parts[i]);

        if (i) out[at++] = ' ';
        memcpy(out + at, parts[i], pl);
        at += pl;
        free(parts[i]);
    }
    out[at] = '\0';
    free(parts);
    return out;
}

char *css_view_transition_descriptor_value(const char *name, const char *value, size_t len)
{
    CssViewTransitionTypes t;
    char *out;

    DCHECK(css_view_transition_descriptor(name),
           "an @view-transition descriptor value was asked for a name that is not one of the rule's descriptors");
    if (strcmp(name, "types") == 0) {
        if (!css_view_transition_types(value, len, &t)) return NULL;
        out = vt_types_text(&t);
        css_view_transition_types_free(&t);
        return out;
    }
    /* CSS View Transitions 2 §8.3.2's `navigation`: exactly one of its two keywords, serialized lowercase. */
    if (!vt_idents(value, len, &t)) return NULL;
    out = NULL;
    if (t.n == 1 && (vt_keyword_is(t.v[0], "auto") || vt_keyword_is(t.v[0], "none"))) {
        out = lexbor_malloc(sizeof "auto");
        CHECK(out != NULL, "cssom: OOM serializing an @view-transition navigation value");
        memcpy(out, vt_keyword_is(t.v[0], "auto") ? "auto" : "none", sizeof "auto");
    }
    css_view_transition_types_free(&t);
    return out;
}
