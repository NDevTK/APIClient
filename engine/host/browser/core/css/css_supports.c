/* CSS Conditional Rules Module Level 3 §6 "Feature queries: the @supports rule" and §6.1 "Definition of
 * support". See css_supports.h for the grammar, for why validity and truth are two answers, for why
 * `<general-enclosed>` is FALSE here where a media query's is unknown, and for why this is concrete and not
 * concolic. */
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/css/syntax/token.h>
#include <lexbor/css/syntax/tokenizer.h>

#include "check.h"
#include "core/css/css_font_selector.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_supports.h"
#include "core/dom/selector_match.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* ONE CONDITION BEING READ. `base`/`len` are the span the offsets below index — every token lexbor hands back
   names its own span inside the buffer it was given, which is how a nested `( … )`'s contents are taken as raw
   source and handed to a fresh reader rather than re-serialized from tokens.
   A nested condition is read over a span and not over one cursor, and that is what makes §6's
   `<supports-in-parens>` implementable at all: its three arms are tried in order over the same text —
   `( <supports-condition> )` first, then `( <declaration> )`, then `<general-enclosed>` — which a forward-only
   tokenizer cannot back up over. A span can be read three times; a cursor can be read once. core/css/
   media_query.c backtracks by copying its lexer struct instead, which is not available here: lexbor's
   tokenizer is not a value, so each nesting level opens one over its span. */
typedef struct {
    lxb_css_syntax_tokenizer_t *tkz;
    const char                 *base;
    size_t                      len;
} Sup;

static bool sup_open(Sup *p, const char *text, size_t len)
{
    DCHECK(text != NULL, "a `<supports-condition>` was read with no text — an EMPTY condition is a real span "
                         "that matches no production of §6's grammar, and the absence of one is a caller that "
                         "never asked the parse for it");
    p->base = text;
    p->len = len;
    p->tkz = lxb_css_syntax_tokenizer_create();
    CHECK(p->tkz != NULL, "cssom: the `<supports-condition>` tokenizer allocation failed");
    if (lxb_css_syntax_tokenizer_init(p->tkz) != LXB_STATUS_OK) {
        lxb_css_syntax_tokenizer_destroy(p->tkz);
        p->tkz = NULL;
        return false;
    }
    lxb_css_syntax_tokenizer_buffer_set(p->tkz, (const lxb_char_t *)text, len);
    return true;
}

static void sup_close(Sup *p)
{
    if (p->tkz) lxb_css_syntax_tokenizer_destroy(p->tkz);
    p->tkz = NULL;
}

/* The current token, never consumed. NULL is the tokenizer's own allocation failure, which every caller treats
   as "the grammar did not match" — a condition that could not be read is not a condition. */
static lxb_css_syntax_token_t *sup_peek(Sup *p) { return lxb_css_syntax_token(p->tkz); }

static void sup_take(Sup *p) { lxb_css_syntax_token_consume(p->tkz); }

static lxb_css_syntax_token_t *sup_peek_ws(Sup *p)
{
    lxb_css_syntax_token_t *t = sup_peek(p);

    while (t && t->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
        sup_take(p);
        t = sup_peek(p);
    }
    return t;
}

/* WHERE THIS TOKEN STARTS in the span, as an offset — lexbor stamps every token with a pointer into the very
   buffer it was handed, so this is subtraction and not a second cursor that could drift. */
static size_t sup_at(const Sup *p, lxb_css_syntax_token_t *t)
{
    const char *b = (const char *)lxb_css_syntax_token_base(t)->begin;

    DCHECK(b >= p->base && b <= p->base + p->len,
           "a CSS token names a span outside the `<supports-condition>` it was tokenized from — the "
           "tokenizer's buffer IS that string, so a pointer outside it means the buffer was set from "
           "something else");
    if (b < p->base || b > p->base + p->len) return p->len;
    return (size_t)(b - p->base);
}

/* An IDENT token's spelling, ASCII case-insensitively — CSS Syntax makes every keyword in this grammar
   case-insensitive, so `NOT (display:flex)` is a negation. */
static bool sup_name_is(lxb_css_syntax_token_t *t, const char *lower)
{
    const lxb_css_syntax_token_string_t *s = lxb_css_syntax_token_string(t);
    size_t i, n = strlen(lower);

    if (s->length != n) return false;
    for (i = 0; i < n; i++) {
        char c = (char)s->data[i];

        if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        if (c != lower[i]) return false;
    }
    return true;
}

/* CONSUME A BALANCED BLOCK whose opening token — `(`, `[`, `{`, or a FUNCTION token, which CSS Syntax says
 * opens a block just as `(` does — is the CURRENT token, and report the span STRICTLY INSIDE it.
 *
 * IT IS ALSO THE `<any-value>` CHECK, because those are one walk and not two. Media Queries Level 4 §3
 * "Syntax" builds `<general-enclosed>` out of `<any-value>`, and CSS Values names exactly what that production
 * refuses: a `<bad-string-token>`, a `<bad-url-token>`, and an unmatched `)`, `]` or `}`. A walk that has to
 * find the matching close already sees every one of those, so refusing them here is free and asking a second
 * pass for them would be a second chance to disagree about where the block ends.
 *
 * False is "this is not a balanced block", which makes the enclosing production fail and therefore makes the
 * whole at-rule invalid — §6's own answer for `@supports (display:flex` and for `@supports ([)`. */
static bool sup_block(Sup *p, size_t *pbegin, size_t *pend)
{
    lxb_css_syntax_token_t *t = sup_peek(p);
    int depth = 0;

    if (!t) return false;
    if (t->type != LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS && t->type != LXB_CSS_SYNTAX_TOKEN_FUNCTION)
        return false;
    depth = 1;
    sup_take(p);
    t = sup_peek(p);
    *pbegin = t ? sup_at(p, t) : p->len;
    for (;;) {
        if (!t) return false;
        switch (t->type) {
        case LXB_CSS_SYNTAX_TOKEN__EOF:
            return false;   /* the block never closed */
        case LXB_CSS_SYNTAX_TOKEN_BAD_STRING:
        case LXB_CSS_SYNTAX_TOKEN_BAD_URL:
            return false;   /* `<any-value>` admits neither */
        case LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS:
        case LXB_CSS_SYNTAX_TOKEN_FUNCTION:
        case LXB_CSS_SYNTAX_TOKEN_LS_BRACKET:
        case LXB_CSS_SYNTAX_TOKEN_LC_BRACKET:
            depth++;
            break;
        case LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS:
            depth--;
            if (depth == 0) {
                *pend = sup_at(p, t);
                sup_take(p);
                DCHECK(*pbegin <= *pend,
                       "a balanced `( … )` closed before it opened — the two offsets come from one forward "
                       "walk of one buffer, so a close standing before the first inner token means the "
                       "tokenizer handed back a span from a different buffer");
                return true;
            }
            break;
        /* A `]` or `}` that closes the block THIS walk is inside is an unmatched closer as far as
           `<any-value>` is concerned — the opener was a `(` and CSS Syntax closes it with `)` alone — so the
           nesting count is not decremented past a mismatch, it fails. Tracking WHICH bracket each level was
           opened by would be the same refusal reached one step later. */
        case LXB_CSS_SYNTAX_TOKEN_RS_BRACKET:
        case LXB_CSS_SYNTAX_TOKEN_RC_BRACKET:
            depth--;
            if (depth <= 0) return false;
            break;
        default:
            break;
        }
        sup_take(p);
        t = sup_peek(p);
    }
}

static bool css_supports_declaration(const char *decl, size_t len);

/* One `<supports-condition>` being read over its span (`p`), as a frame of the walk in sup_condition. */
typedef enum {
    SUP_BEGIN,   /* the span is not open yet */
    SUP_WANT,    /* a `<supports-in-parens>` is next */
    SUP_CHILD,   /* the frame above reads the `( … )` at [b, e) as a `<supports-condition>` */
    SUP_GOT      /* `term` is the `<supports-in-parens>` just read */
} SupState;

typedef struct {
    Sup      p;
    SupState state;
    bool     neg;    /* the `not <supports-in-parens>` alternative: one term, negated, then the end */
    bool     first;  /* no term has been read yet */
    int      op;     /* 0 = no operator yet, 'a' = this chain is `and`, 'o' = `or` */
    bool     acc, term;
    size_t   b, e;
} SupFrame;

/* The test a feature function's name asks for, or NULL for a name that is none of css-conditional-5 §2's.
   Named residual. Not covered: `at-rule()`, which Chrome 159.0.8154.112 answers, and `named-feature()`. Next diff: at-rule
   names out of core/css/css_rule.c's parser. Absence shows as: `@supports at-rule(@scope)` applying nothing. */
static bool (*sup_function(lxb_css_syntax_token_t *t))(const char *)
{
    if (sup_name_is(t, "selector")) return selector_supported;
    if (sup_name_is(t, "font-tech")) return css_font_selector_tech_supported;
    if (sup_name_is(t, "font-format")) return css_font_selector_format_supported;
    return NULL;
}

/* `test` of the function's argument, with the white space around it taken off. */
static bool sup_test(bool (*test)(const char *), const char *text, size_t len)
{
    char *arg;
    bool is;

    while (len > 0 && strchr(" \t\r\n\f", text[len - 1]) != NULL) len--;
    while (len > 0 && strchr(" \t\r\n\f", *text) != NULL) { text++; len--; }
    arg = lexbor_malloc(len + 1);
    CHECK(arg != NULL, "cssom: OOM reading a feature function's argument");
    memcpy(arg, text, len);
    arg[len] = '\0';
    is = test(arg);
    lexbor_free(arg);
    return is;
}

typedef enum { SUP_STEP_NEST, SUP_STEP_MATCHED, SUP_STEP_REFUSED } SupStep;

/* Runs frame `f` forward until it ends (MATCHED, with its boolean in `acc`, or REFUSED: not this production)
   or until its next `<supports-in-parens>` is a `( … )` whose contents are first tried as a
   `<supports-condition>` (NEST, the span at [b, e) of `f->p`). */
static SupStep sup_frame_step(SupFrame *f, const char *text, size_t len)
{
    lxb_css_syntax_token_t *t;
    size_t b = 0, e = 0;

    for (;;) {
        switch (f->state) {
        case SUP_BEGIN:
            if (!sup_open(&f->p, text, len)) return SUP_STEP_REFUSED;
            t = sup_peek_ws(&f->p);
            if (!t) return SUP_STEP_REFUSED;
            /* `not <supports-in-parens>` — the whole of the first alternative, which admits no trailing
               `and`/`or` (§6's three alternatives are alternatives, and mixing takes a layer of parentheses). */
            if (t->type == LXB_CSS_SYNTAX_TOKEN_IDENT && sup_name_is(t, "not")) {
                sup_take(&f->p);
                f->neg = true;
            }
            f->state = SUP_WANT;
            break;
        case SUP_WANT:
            t = sup_peek_ws(&f->p);
            if (!t) return SUP_STEP_REFUSED;
            /* A function token is css-conditional-5 §2 "Extensions to the @supports rule"'s feature test of its name,
               or `<general-enclosed>`, whose result is false. An unclosed block makes the whole rule invalid. */
            if (t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
                bool (*test)(const char *) = sup_function(t);

                if (!sup_block(&f->p, &b, &e)) return SUP_STEP_REFUSED;
                f->term = test != NULL && sup_test(test, f->p.base + b, e - b);
                f->state = SUP_GOT;
                break;
            }
            if (t->type != LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS) return SUP_STEP_REFUSED;
            if (!sup_block(&f->p, &f->b, &f->e)) return SUP_STEP_REFUSED;
            f->state = SUP_CHILD;
            return SUP_STEP_NEST;
        case SUP_CHILD:
            DFAIL("a `<supports-condition>` frame was stepped while the frame above it still reads its "
                  "parenthesized term; sup_condition steps only the top frame");
            return SUP_STEP_REFUSED;
        case SUP_GOT:
            if (f->neg) {
                f->acc = !f->term;
                t = sup_peek_ws(&f->p);
                return t && t->type == LXB_CSS_SYNTAX_TOKEN__EOF ? SUP_STEP_MATCHED : SUP_STEP_REFUSED;
            }
            /* Every term is parsed, and therefore every term is evaluated. Short-circuiting an `or` whose first
               term is true would skip the parse of the rest, and the rest is what decides whether the rule
               exists at all — `(display:block) or (!!!)` is invalid and its contents are dropped, however true
               the first term was. */
            f->acc = f->first ? f->term : (f->op == 'a' ? (f->acc && f->term) : (f->acc || f->term));
            f->first = false;
            t = sup_peek_ws(&f->p);
            if (!t) return SUP_STEP_REFUSED;
            if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) return SUP_STEP_MATCHED;
            if (t->type != LXB_CSS_SYNTAX_TOKEN_IDENT) return SUP_STEP_REFUSED;
            if (sup_name_is(t, "and")) {
                if (f->op == 'o') return SUP_STEP_REFUSED;   /* §6: `and` and `or` may not be mixed */
                f->op = 'a';
            } else if (sup_name_is(t, "or")) {
                if (f->op == 'a') return SUP_STEP_REFUSED;
                f->op = 'o';
            } else {
                return SUP_STEP_REFUSED;
            }
            sup_take(&f->p);
            f->state = SUP_WANT;
            break;
        }
    }
}

/* §6's `<supports-condition>` over a whole span. The author's bracket nesting is walked on a heap stack of
   frames, one per `( … )` being tried as a `<supports-condition>`, so its depth costs no C stack. A frame that
   ends hands its parent the term §6's `<supports-in-parens>` reads in the grammar's own order: the nested
   condition's boolean when it matched, and otherwise `<supports-feature>` = `( <declaration> )`, §6.1's
   definition of support over the same span. A span that is not one declaration answers false there, which is
   the answer `<general-enclosed>` carries, so those two arms need not be told apart. */
static bool sup_condition(const char *text, size_t len, bool *matches)
{
    SupFrame *v = NULL, *f;
    size_t n = 0, cap = 0;
    const char *at = text;
    size_t at_len = len;
    SupStep r;
    bool push = true, ok, value;

    for (;;) {
        if (push) {
            if (n == cap) {
                cap = cap ? 2 * cap : 8;
                v = lexbor_realloc(v, cap * sizeof *v);
                CHECK(v != NULL, "cssom: OOM growing the `<supports-condition>` walk");
            }
            memset(&v[n], 0, sizeof v[n]);
            v[n].state = SUP_BEGIN;
            v[n].first = true;
            n++;
        }
        f = &v[n - 1];
        r = sup_frame_step(f, at, at_len);
        push = r == SUP_STEP_NEST;
        if (push) {
            at = f->p.base + f->b;
            at_len = f->e - f->b;
            continue;
        }
        ok = r == SUP_STEP_MATCHED;
        value = f->acc;
        sup_close(&f->p);
        n--;
        if (n == 0) break;
        f = &v[n - 1];
        DCHECK(f->state == SUP_CHILD,
               "a nested `<supports-condition>` ended into a frame that was not reading a parenthesized term");
        f->term = ok ? value : css_supports_declaration(f->p.base + f->b, f->e - f->b);
        f->state = SUP_GOT;
    }
    free(v);
    if (ok) *matches = value;
    return ok;
}

bool css_supports_condition(const char *text, size_t len, bool *matches)
{
    DCHECK(matches != NULL, "a `<supports-condition>` was evaluated with nowhere to report its result — §6's "
                            "terms each carry a boolean and the caller is what acts on it");
    return sup_condition(text, len, matches);
}

/* §6.1's definition of support over ONE declaration's text — `display: flex`, with no surrounding parentheses
 * and no trailing `;`. This is `<supports-decl>`'s leaf, and it is what §7.5 "The CSS namespace, and the
 * supports() function"'s ONE-ARGUMENT `CSS.supports(conditionText)` reaches through `css_supports_condition`
 * — including that overload's second attempt, which retries the argument "wrapped in parentheses and then
 * parsed and evaluated as a `<supports-condition>`", so `CSS.supports("display:flex")` arrives here.
 *
 * IT IS NOT WHAT THE TWO-ARGUMENT OVERLOAD ASKS, AND THE SENTENCE THAT SAID IT WAS — "what §7.5's
 * `CSS.supports(property, value)` asks once it has joined its two arguments with a colon" — IS REFUTED BY
 * §7.5'S OWN TWO NOTES. That is why it is corrected here rather than deleted: a reader who re-derives the
 * colon-join will re-introduce it, because it is the obvious reading and it is nearly right.
 *   - "No CSS escape or whitespace processing is performed on the property name, so CSS.supports(" width",
 *     "5px") will return false, as " width" isn't the name of any property due to the leading space." A join
 *     makes that ` width: 5px`, whose leading whitespace the tokenizer consumes before the property name, so
 *     this entry answers TRUE where the spec requires FALSE.
 *   - "!important flags are not part of property grammars, and will cause value to parse as invalid, just as
 *     they would in the value argument to element.style.setProperty()." A join makes that
 *     `width: 5px !important`, which IS one declaration §6.1 supports, so again TRUE for a required FALSE.
 * §7.5's two-argument steps are a DIFFERENT algorithm and are stated in two halves: "If property is an ASCII
 * case-insensitive match for any defined CSS property that the UA supports, or is a custom property name
 * string, and value successfully parses according to that property's grammar, return true." The first half is
 * CSSOM §2 Terminology's "supported CSS property" set — which core/css/css_style_declaration.c already walks
 * for §6.6.1's per-property IDL attributes — asked of the argument's LITERAL bytes, which is what makes
 * `" width"` false at the step rather than at the parse. The second half is CSSOM §6.7.1 "Parsing CSS Values",
 * whose own Note carries the `!important` rule ("\"!important\" declarations are not part of the property
 * value space and will therefore cause parse a CSS value to return null") and which
 * core/css/css_style_declaration.c answers for `setProperty` already. So the member, when it lands, is those
 * two entries and NOT this one; this entry is the one-argument overload's.
 *
 * FALSE FOR ANYTHING THAT IS NOT ONE DECLARATION, which is what keeps `<supports-decl>` and
 * `<general-enclosed>` from having to be told apart by the caller: a text holding a top-level `;` is two
 * declarations or one and a fragment, so it is not a `<declaration>` and this answers false — the same answer
 * `<general-enclosed>` carries, which is why the grammar's two arms need no separate result here. */
static bool css_supports_declaration(const char *decl, size_t len)
{
    Sup p = { NULL, NULL, 0 };
    lxb_css_syntax_token_t *t;
    int depth = 0;
    char *serialized;
    bool one = true;

    DCHECK(decl != NULL, "§6.1's definition of support was asked about no declaration at all");
    /* ONE `<declaration>`, WHICH IS WHAT THE SEMICOLON DECIDES. CSS Syntax's `<declaration>` is a single
       property and value with no terminator in it, so a top-level `;` means the parenthesized text is two
       declarations (or one and a fragment) and is therefore `<general-enclosed>` rather than
       `<supports-decl>`. It has to be refused HERE, before the serializer below, because that serializer
       parses a declaration BLOCK: handed `display:flex; color:red` it returns both, and "something survived"
       would then read as support for a construct §6's own at-supports-038 requires to be false. A `;` inside a
       function or a block is part of a value and is not this. */
    if (!sup_open(&p, decl, len)) return false;
    for (t = sup_peek(&p); t; sup_take(&p), t = sup_peek(&p)) {
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type == LXB_CSS_SYNTAX_TOKEN_BAD_STRING || t->type == LXB_CSS_SYNTAX_TOKEN_BAD_URL) {
            one = false;
            break;
        }
        if (t->type == LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS || t->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION ||
            t->type == LXB_CSS_SYNTAX_TOKEN_LS_BRACKET || t->type == LXB_CSS_SYNTAX_TOKEN_LC_BRACKET) {
            depth++;
        } else if (t->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS ||
                   t->type == LXB_CSS_SYNTAX_TOKEN_RS_BRACKET ||
                   t->type == LXB_CSS_SYNTAX_TOKEN_RC_BRACKET) {
            /* An UNMATCHED closer, which `<any-value>` refuses outright. Reaching one through the
               `<supports-decl>` arm is impossible — that span is the inside of a block `sup_block` already
               balanced — but this entry is also §7.5's, whose argument comes straight from the page. */
            if (--depth < 0) { one = false; break; }
        } else if (t->type == LXB_CSS_SYNTAX_TOKEN_SEMICOLON && depth == 0) {
            one = false;
            break;
        }
    }
    if (!t) one = false;
    sup_close(&p);
    if (!one) return false;
    /* §6.1: "A CSS processor is considered to support a declaration ... if it ACCEPTS that declaration (rather
       than discarding it as a parse error) WITHIN A STYLE RULE." So the context is the unrestricted one — a
       style rule's — and not §4.3's page context or CSS Animations §3's keyframe block, whose restrictions are
       about where a declaration is WRITTEN and not about whether this processor implements it. What comes back
       is NULL when nothing parsed, which IS the discarding §6.1 names. */
    serialized = cssom_serialize_declarations(decl, len, CSSOM_BLOCK_UNRESTRICTED);
    if (!serialized) return false;
    free(serialized);
    return true;
}
