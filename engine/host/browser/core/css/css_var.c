/* css-variables-1 §3 "Using Cascading Variables: the var() notation" and css-env-1's env(), the syntax half. See css_var.h. */
#include <ctype.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_var.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* ---- the scan ------------------------------------------------------------------------------------------- */

/* CSS Syntax 3 §4.2 "Definitions"' ident code point, or the start of an escape: a byte that continues an identifier. Every
   non-ASCII code point is one, so every byte of a UTF-8 sequence is. */
static bool cv_ident_byte(unsigned char c)
{
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') ||
           c == '_' || c == '-' || c == '\\' || c >= 0x80;
}

static bool cv_space(unsigned char c)
{
    return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f';
}

static bool cv_digit(char c) { return c >= '0' && c <= '9'; }

static bool cv_word_at(const char *s, size_t i, const char *lower)
{
    if (i > 0 && cv_ident_byte((unsigned char)s[i - 1])) return false;
    for (; *lower != '\0'; i++, lower++)
        if ((s[i] >= 'A' && s[i] <= 'Z' ? s[i] + ('a' - 'A') : s[i]) != *lower) return false;
    return true;
}

/* Past the string that opens at `i` (CSS Syntax 3 §4.3.5), whose enders are its quote and a newline. */
static size_t cv_skip_string(const char *s, size_t i)
{
    char q = s[i++];

    while (s[i] != '\0') {
        if (s[i] == '\\' && s[i + 1] != '\0') { i += 2; continue; }
        if (s[i] == '\n') return i;          /* the bad string token's newline is not consumed */
        if (s[i] == q) return i + 1;
        i++;
    }
    return i;
}

static bool cv_at_comment(const char *s, size_t i) { return s[i] == '/' && s[i + 1] == '*'; }

static size_t cv_skip_comment(const char *s, size_t i)
{
    const char *end = strstr(s + i + 2, "*/");

    return end != NULL ? (size_t)(end - s) + 2 : i + strlen(s + i);
}

/* Past the span at `i` in which no function stands: an escape, a string, a comment or an unquoted url. `i` for none. */
static size_t cv_skip_opaque(const char *s, size_t i)
{
    size_t k;

    if (s[i] == '\\') return s[i + 1] != '\0' ? i + 2 : i + 1;
    if (s[i] == '"' || s[i] == '\'') return cv_skip_string(s, i);
    if (cv_at_comment(s, i)) return cv_skip_comment(s, i);
    if (!cv_word_at(s, i, "url(")) return i;
    for (k = i + 4; cv_space((unsigned char)s[k]);) k++;
    if (s[k] == '"' || s[k] == '\'') return i;
    while (s[k] != '\0' && s[k] != ')') k += s[k] == '\\' && s[k + 1] != '\0' ? 2 : 1;
    return s[k] == ')' ? k + 1 : k;
}

/* The index of the `)` closing a `(` whose contents begin at `i`, or the end, which CSS Syntax 3 §5.4.1 closes it at. */
static size_t cv_match_paren(const char *s, size_t i)
{
    size_t depth = 1, to;

    while (s[i] != '\0') {
        to = cv_skip_opaque(s, i);
        if (to != i) { i = to; continue; }
        if (s[i] == '(') depth++;
        else if (s[i] == ')' && --depth == 0) return i;
        i++;
    }
    return i;
}

/* The index past the white space and comments from `i` on. */
static size_t cv_skip_space(const char *s, size_t i)
{
    for (;;) {
        if (cv_space((unsigned char)s[i])) i++;
        else if (cv_at_comment(s, i)) i = cv_skip_comment(s, i);
        else return i;
    }
}

typedef enum { CV_NO_FUNCTION = 0, CV_VAR, CV_ENV } CvFunction;

/* The substitution function whose token begins at `i`; its arguments begin four bytes on. */
static CvFunction cv_function_at(const char *s, size_t i)
{
    return cv_word_at(s, i, "var(") ? CV_VAR : cv_word_at(s, i, "env(") ? CV_ENV : CV_NO_FUNCTION;
}

/* Past the ident code point or the escape at `i`, whose hexadecimal digits end with the one white space that may follow them
   (CSS Syntax 3 §4.3.7 "Consume an escaped code point"). */
static size_t cv_skip_ident_part(const char *s, size_t i)
{
    size_t digits = 0;

    if (s[i] != '\\' || s[i + 1] == '\0') return i + 1;
    while (digits < 6 && isxdigit((unsigned char)s[i + 1 + digits])) digits++;
    if (digits == 0) return i + 2;
    i += 1 + digits;
    return cv_space((unsigned char)s[i]) ? i + 1 : i;
}

/* Past the ident at `i`; `i` where none starts (CSS Syntax 3 §4.3.9 "Check if three code points would start an ident
   sequence"). */
static size_t cv_skip_ident(const char *s, size_t i)
{
    size_t k = i;

    if (s[k] == '-') k++;
    if (!cv_ident_byte((unsigned char)s[k]) || cv_digit(s[k]) || (s[k] == '\\' && s[k + 1] == '\0')) return i;
    while (cv_ident_byte((unsigned char)s[k])) k = cv_skip_ident_part(s, k);
    return k;
}

/* Whether the arguments of the function `fn` that begin at `i` are its grammar's: `var( <custom-property-name> ,
   <declaration-value>? )` and `env( <custom-ident> <integer [0,∞]>* , <declaration-value>? )`. Its name is
   `s[*name, *name_end)`, whether an integer follows it `*indexed`, and what follows those begins at `*next`. */
static bool cv_arguments(const char *s, size_t i, CvFunction fn, size_t *name, size_t *name_end, bool *indexed, size_t *next)
{
    *name = cv_skip_space(s, i);
    *name_end = cv_skip_ident(s, *name);
    if (*name_end == *name) return false;
    if (fn == CV_VAR && (s[*name] != '-' || s[*name + 1] != '-' || *name_end == *name + 2)) return false;
    *next = cv_skip_space(s, *name_end);
    *indexed = false;
    while (fn == CV_ENV && cv_digit(s[*next])) {
        size_t k = *next;

        while (cv_digit(s[k])) k++;
        if (cv_ident_byte((unsigned char)s[k]) || s[k] == '.' || s[k] == '%') return false;
        *next = cv_skip_space(s, k);
        *indexed = true;
    }
    return s[*next] == ',' || s[*next] == ')' || s[*next] == '\0';
}

bool css_var_references(const char *value)
{
    size_t i = 0, to, name, name_end;
    bool found = false, indexed;

    if (value == NULL) return false;
    while (value[i] != '\0') {
        CvFunction fn = cv_function_at(value, i);

        if (fn != CV_NO_FUNCTION) {
            if (!cv_arguments(value, i + 4, fn, &name, &name_end, &indexed, &i)) return false;
            found = true;
            continue;
        }
        to = cv_skip_opaque(value, i);
        i = to != i ? to : i + 1;
    }
    return found;
}

/* ---- the output, and css-syntax-3 §9 "Serialization"'s comments --------------------------------------------- */

typedef struct { char *p; size_t n, cap; } CvBuf;

static void cv_put(CvBuf *b, const char *s, size_t n)
{
    if (b->n + n + 1 > b->cap) {
        size_t want = b->cap ? b->cap * 2 : 64;

        while (want < b->n + n + 1) want *= 2;
        b->p = lexbor_realloc(b->p, want);
        CHECK(b->p != NULL, "css-variables-1 §3: OOM composing a substituted value");
        b->cap = want;
    }
    memcpy(b->p + b->n, s, n);
    b->n += n;
    b->p[b->n] = '\0';
}

/* The table's rows: a token that may run into the next one. */
typedef enum { CV_T_NONE = 0, CV_T_IDENT, CV_T_NAMED /* at-keyword, hash, dimension, `#`, `-` */, CV_T_NUMBER, CV_T_AT,
               CV_T_POINT /* `.`, `+` */, CV_T_SLASH } CvTail;

/* Past the number at `i` (CSS Syntax 3 §4.3.13 "Consume a number"), which cv_starts_number answered for. */
static size_t cv_skip_number(const char *s, size_t i)
{
    size_t e;

    if (s[i] == '+' || s[i] == '-') i++;
    while (cv_digit(s[i])) i++;
    if (s[i] == '.' && cv_digit(s[i + 1])) for (i++; cv_digit(s[i]);) i++;
    e = i + 1;
    if (s[e] == '+' || s[e] == '-') e++;
    if ((s[i] == 'e' || s[i] == 'E') && cv_digit(s[e])) for (i = e; cv_digit(s[i]);) i++;
    return i;
}

static bool cv_starts_number(const char *s)
{
    if (*s == '+' || *s == '-') s++;
    return cv_digit(*s) || (*s == '.' && cv_digit(s[1]));
}

static bool cv_starts_ident(const char *s) { return cv_skip_ident(s, 0) != 0; }

/* The last token of `s[0, n)`, found from the start of the run of characters that could be in it. */
static CvTail cv_tail(const char *s, size_t n)
{
    size_t i = n;
    CvTail t = CV_T_NONE;

    if (n >= 2 && s[n - 2] == '*' && s[n - 1] == '/') return CV_T_NONE;   /* a comment is there already */
    if (n >= 1 && s[n - 1] == '/') return CV_T_SLASH;
    while (i > 0 && (cv_ident_byte((unsigned char)s[i - 1]) || strchr(".%#@+", s[i - 1]) != NULL)) i--;
    while (i < n) {
        if (cv_starts_number(s + i)) {
            i = cv_skip_number(s, i);
            t = CV_T_NUMBER;
            if (s[i] == '%') { i++; t = CV_T_NONE; }
            else if (cv_starts_ident(s + i)) { i = cv_skip_ident(s, i); t = CV_T_NAMED; }
        } else if ((s[i] == '#' && cv_ident_byte((unsigned char)s[i + 1])) || (s[i] == '@' && cv_starts_ident(s + i + 1))) {
            for (i++; cv_ident_byte((unsigned char)s[i]);) i = cv_skip_ident_part(s, i);
            t = CV_T_NAMED;
        } else if (cv_starts_ident(s + i)) {
            i = cv_skip_ident(s, i);
            t = CV_T_IDENT;
        } else {
            t = s[i] == '#' || s[i] == '-' ? CV_T_NAMED : s[i] == '@' ? CV_T_AT : s[i] == '.' || s[i] == '+' ? CV_T_POINT
                                                                                                             : CV_T_NONE;
            i++;
        }
    }
    return t;
}

/* Puts a comment at the end of `b` where the token there and the one `next` begins with would be read as one. */
static void cv_separate(CvBuf *b, const char *next)
{
    bool ident = cv_starts_ident(next), number = cv_starts_number(next), cdc = strncmp(next, "-->", 3) == 0,
         minus = *next == '-' && !ident && !number && !cdc, need = false;

    if (*next == '\0' || b->n == 0) return;
    switch (cv_tail(b->p, b->n)) {
    case CV_T_IDENT:  need = ident || number || cdc || minus || *next == '('; break;
    case CV_T_NAMED:  need = ident || number || cdc || minus; break;
    case CV_T_NUMBER: need = ident || number || cdc || *next == '%'; break;
    case CV_T_AT:     need = ident || cdc || minus; break;
    case CV_T_POINT:  need = number; break;
    case CV_T_SLASH:  need = *next == '*'; break;
    case CV_T_NONE:   break;
    }
    if (need) cv_put(b, "/**/", 4);
}

/* `s`, taken, with each comment outside a string made a space. */
static char *cv_strip_comments(char *s)
{
    size_t i = 0, out = 0, to;

    while (s[i] != '\0') {
        if (cv_at_comment(s, i)) {
            i = cv_skip_comment(s, i);
            s[out++] = ' ';
            continue;
        }
        to = cv_skip_opaque(s, i);
        if (to == i) to = i + 1;
        while (i < to) s[out++] = s[i++];
    }
    s[out] = '\0';
    return s;
}

/* ---- css-env-1 §2 "Environment Variables" ------------------------------------------------------------------- */

/* The value of environment variable `s[0, n)`, NULL for one that is not defined: what Chrome 159.0.8154.112 answers in a
   window of a desktop, with no safe area inset, no virtual keyboard and text at its own scale. Each is a <length> or a
   number of no dimensions, so an indexed one is not defined. */
static const char *cv_environment(const char *s, size_t n)
{
    static const char *const ZERO[] = { "safe-area-inset-top", "safe-area-inset-right", "safe-area-inset-bottom",
                                        "safe-area-inset-left", "safe-area-max-inset-bottom", "keyboard-inset-top",
                                        "keyboard-inset-right", "keyboard-inset-bottom", "keyboard-inset-left",
                                        "keyboard-inset-width", "keyboard-inset-height" };
    static const char SCALE[] = "preferred-text-scale";
    size_t i;

    for (i = 0; i < sizeof ZERO / sizeof ZERO[0]; i++)
        if (strlen(ZERO[i]) == n && memcmp(ZERO[i], s, n) == 0) return "0px";
    return n == sizeof SCALE - 1 && memcmp(SCALE, s, n) == 0 ? "1" : NULL;
}

/* ---- the substitution ---------------------------------------------------------------------------------------- */

typedef enum {
    CV_TOP,        /* the value of a property that is not custom */
    CV_PROPERTY,   /* the value `scope` declares for the custom property `name` */
    CV_FALLBACK    /* a function's fallback, of its parent's scope */
} CvKind;

/* One text being substituted. `text` is owned except CV_TOP's, `name` is owned; `next` and `close` are the function at the
   cursor whose substitution a child computes. */
typedef struct {
    CvKind kind;
    void  *scope, *asked;
    char  *name, *text;
    size_t i, next, close;
    bool   joint;           /* what is appended next follows a substitution */
    CvBuf  out;
} CvFrame;

typedef struct {
    const CssVarSource *source;
    CvFrame            *v;
    size_t              n, cap;
    size_t              cycle;   /* while a cycle fails: the frame of its first property, whose failure ends it; else SIZE_MAX */
} CvWalk;

typedef enum { CV_DONE, CV_FAIL, CV_PUSHED } CvStep;

static void cv_push(CvWalk *w, CvKind kind, void *scope, void *asked, char *name, char *text)
{
    CvFrame *f;

    if (w->n == w->cap) {
        CvFrame *grown;

        w->cap = w->cap ? 2 * w->cap : 8;
        grown = lexbor_realloc(w->v, w->cap * sizeof *grown);
        CHECK(grown != NULL, "css-variables-1 §3: OOM growing the substitution walk");
        w->v = grown;
    }
    f = &w->v[w->n++];
    *f = (CvFrame){ .kind = kind, .scope = scope, .asked = asked, .name = name, .text = text };
    cv_put(&f->out, "", 0);   /* a value that is entirely one empty substitution still owns a buffer */
}

/* CSS Syntax 3 §4.3.7 "Consume an escaped code point" over the ident `s[0, n)`. OWNED. */
static char *cv_name(const char *s, size_t n)
{
    char *out = lexbor_malloc(n + 1);
    size_t i = 0, at = 0;

    CHECK(out != NULL, "css-variables-1 §3: OOM naming a custom property");
    while (i < n) {
        uint32_t cp = 0;
        size_t digits = 0;

        if (s[i] != '\\') { out[at++] = s[i++]; continue; }
        for (i++; i < n && digits < 6; i++, digits++) {
            char c = s[i];
            int d = cv_digit(c) ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;

            if (d < 0) break;
            cp = cp << 4 | (uint32_t)d;
        }
        if (digits == 0) { if (i < n) out[at++] = s[i++]; continue; }
        if (i < n && cv_space((unsigned char)s[i])) i++;
        if (cp == 0 || cp > 0x10ffff || (cp >= 0xd800 && cp < 0xe000)) cp = 0xfffd;
        /* The escape is at least as long as its code point in UTF-8: `\80` is three bytes for two. */
        if (cp < 0x80) out[at++] = (char)cp;
        else {
            int k = cp < 0x800 ? 1 : cp < 0x10000 ? 2 : 3;

            DCHECK(at + (size_t)k < i, "an escaped code point's UTF-8 is longer than its escape");
            out[at++] = (char)((k == 1 ? 0xc0 : k == 2 ? 0xe0 : 0xf0) | cp >> (6 * k));
            while (k-- > 0) out[at++] = (char)(0x80 | (cp >> (6 * k) & 0x3f));
        }
    }
    out[at] = '\0';
    return out;
}

/* Puts `text`, which stands for the function at the top frame's cursor, and moves the cursor past it. */
static void cv_splice(CvFrame *f, const char *text)
{
    cv_separate(&f->out, text);
    cv_put(&f->out, text, strlen(text));
    f->i = f->text[f->close] == ')' ? f->close + 1 : f->close;
    f->joint = true;
}

/* css-values-5's arm for a function whose value is guaranteed-invalid: its fallback, with its surrounding white space off, is
   substituted in its place, and without one the whole value is invalid at computed-value time. */
static CvStep cv_fallback(CvWalk *w)
{
    CvFrame *f = &w->v[w->n - 1];
    size_t from = f->next + 1, to = f->close;
    char *fb;

    if (f->next >= f->close || f->text[f->next] != ',') return CV_FAIL;
    while (from < to && cv_space((unsigned char)f->text[from])) from++;
    while (to > from && cv_space((unsigned char)f->text[to - 1])) to--;
    fb = lexbor_malloc(to - from + 1);
    CHECK(fb != NULL, "css-variables-1 §3: OOM taking a fallback");
    memcpy(fb, f->text + from, to - from);
    fb[to - from] = '\0';
    cv_push(w, CV_FALLBACK, f->scope, NULL, NULL, fb);
    return CV_PUSHED;
}

/* Goes on with what stands for the var(`name`, taken) at the top frame's cursor: the computed value, spliced; a value still
   to substitute, pushed; or the fallback. CV_DONE is a splice. */
static CvStep cv_take(CvWalk *w, void *asked, char *name, CssVarValue v)
{
    if (!v.computed) {
        DCHECK(v.text != NULL, "a custom property's value is neither computed nor any text to substitute");
        cv_push(w, CV_PROPERTY, v.scope, asked, name, v.text);
        return CV_PUSHED;
    }
    free(name);
    if (v.text == NULL) return cv_fallback(w);
    cv_splice(&w->v[w->n - 1], v.text);
    free(v.text);
    return CV_DONE;
}

/* Scans the top frame of `w` until its text is done or fails, or a child is pushed. A var() naming a property already on the
   chain for the same element makes a cycle of every property from that one on (css-variables-1 §2.3 "Resolving Dependency
   Cycles"), and each of them is guaranteed-invalid whatever fallback it holds. */
static CvStep cv_scan(CvWalk *w)
{
    for (;;) {
        CvFrame *f = &w->v[w->n - 1];
        const char *value = f->text, *env;
        size_t i = f->i, to, name, name_end, k;
        bool indexed;
        char *ident;
        CvFunction fn;
        CvStep r;

        if (value[i] == '\0') return CV_DONE;
        fn = cv_function_at(value, i);
        if (fn == CV_NO_FUNCTION) {
            if (f->joint) cv_separate(&f->out, value + i);
            f->joint = false;
            to = cv_skip_opaque(value, i);
            f->i = to != i ? to : i + 1;
            cv_put(&f->out, value + i, f->i - i);
            continue;
        }
        if (!cv_arguments(value, i + 4, fn, &name, &name_end, &indexed, &f->next)) return CV_FAIL;
        f->close = cv_match_paren(value, i + 4);
        if (fn == CV_ENV) {
            env = indexed ? NULL : cv_environment(value + name, name_end - name);
            if (env != NULL) { cv_splice(f, env); continue; }
            return cv_fallback(w);
        }
        ident = cv_name(value + name, name_end - name);
        for (k = 0; k < w->n; k++)
            if (w->v[k].kind == CV_PROPERTY && w->v[k].scope == f->scope && strcmp(w->v[k].name, ident) == 0) {
                w->cycle = k;
                free(ident);
                return CV_FAIL;
            }
        r = cv_take(w, f->scope, ident, w->source->value(f->scope, ident));
        if (r != CV_DONE) return r;
    }
}

/* Runs the walk from the frame pushed on it to that frame's text, taken from it, or NULL where it failed. The texts are on a
   heap stack, so a deep chain of properties or of fallbacks costs no C stack. */
static char *cv_run(CvWalk *w)
{
    CvStep r = cv_scan(w);

    for (;;) {
        CvFrame f;
        char *out;

        if (r == CV_PUSHED) { r = cv_scan(w); continue; }
        f = w->v[--w->n];
        out = f.out.p;
        if (r == CV_FAIL) { free(out); out = NULL; }
        if (f.kind != CV_TOP) free(f.text);
        if (f.kind == CV_PROPERTY) {
            CssVarValue v = w->source->computed(f.asked, f.scope, f.name, out);

            DCHECK(w->cycle == SIZE_MAX || w->cycle <= w->n, "a cycle's first property ended before its last");
            if (w->n == 0) {
                if (v.computed) { free(f.name); return v.text; }
                cv_push(w, CV_PROPERTY, v.scope, f.asked, f.name, v.text);
                r = CV_PUSHED;
                w->cycle = SIZE_MAX;
                continue;
            }
            if (w->cycle != SIZE_MAX && w->cycle < w->n) {   /* the next frame down is in the cycle too */
                free(f.name);
                free(v.text);
                r = CV_FAIL;
                continue;
            }
            w->cycle = SIZE_MAX;
            r = cv_take(w, f.asked, f.name, v);
            if (r == CV_DONE) r = CV_PUSHED;   /* spliced: the frame below is scanned on */
            continue;
        }
        if (w->n == 0) return out;
        if (out == NULL) continue;             /* a fallback that failed fails the value it is of */
        cv_splice(&w->v[w->n - 1], out);
        free(out);
        r = CV_PUSHED;
    }
}

char *css_var_substitute(const char *value, const CssVarSource *source, void *scope)
{
    CvWalk w = { .source = source, .cycle = SIZE_MAX };
    char *out;

    DCHECK(value != NULL && source != NULL, "a value was substituted from no text or from no source");
    cv_push(&w, CV_TOP, scope, NULL, NULL, (char *)value);
    out = cv_run(&w);
    free(w.v);
    return out != NULL ? cv_strip_comments(out) : NULL;
}

char *css_var_custom_computed(const char *name, const CssVarSource *source, void *scope)
{
    CvWalk w = { .source = source, .cycle = SIZE_MAX };
    CssVarValue v = source->value(scope, name);
    char *id, *out;

    if (v.computed) return v.text;
    id = lexbor_malloc(strlen(name) + 1);
    CHECK(id != NULL, "css-variables-1 §2: OOM naming a custom property");
    strcpy(id, name);
    cv_push(&w, CV_PROPERTY, v.scope, scope, id, v.text);
    out = cv_run(&w);
    free(w.v);
    return out;
}
