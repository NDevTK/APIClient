/* THE @S JS-CONTEXT BREAKOUT, CONSTRUCTED — see solve_js.h for why there is no payload list here.
   Every production named below is ECMAScript §12, the Lexical Grammar
   (https://tc39.es/ecma262/multipage/ecmascript-language-lexical-grammar.html); the escape for each state is
   that state's own exit, not a vector chosen beside it. */
#include "solver/solve_js.h"
#include "solver/solve.h"
#include "check.h"
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "solver/reclaim.h"

/* THE §12 STATE the attacker's bytes are in. Named after the grammar's own productions because the escape is
   that production's exit — the names ARE the derivation, not documentation of it.
   THE SECOND GROUP IS THE STATES WITH NO ESCAPE, AND THAT IS A FIRST-CLASS ANSWER RATHER THAN A GAP. Each is a
   state §12 defines and out of which §12 defines no exit that could carry a firing call, so `construct` returns
   ZERO for it — the same answer, for the same reason, that solve_html.c's §13.2.5.5 PLAINTEXT arm returns:
   "not one this file has not built yet, one that does not exist — so the search is honestly parked with
   nothing tried". CLAUDE.md §Offensive programming names an unsolved @S sink as explicitly NOT a `@WHY`, and
   an abort here would cost the WHOLE DOCUMENT — every other finding of the run — to report one sink's
   unsolvability. What each of the three states is unable to do differs and is written at its own arm. */
typedef enum {
    JS_SOURCE = 0,      /* §12 Lexical Grammar, between input elements — the bytes ARE source (NOT §12.6
                           Tokens, which is what stood here: an input element is §12's own unit, and the
                           difference is the §12.10.1 boundary construct now has to answer) */
    JS_STR_SINGLE,      /* §12.9.4 SingleStringCharacters */
    JS_STR_DOUBLE,      /* §12.9.4 DoubleStringCharacters */
    JS_TEMPLATE,        /* §12.9.6 TemplateCharacters */
    JS_COMMENT_LINE,    /* §12.4 SingleLineComment, §12.5 HashbangComment, Annex B.1.1's two HTML-like ones */
    JS_COMMENT_BLOCK,   /* §12.4 MultiLineComment */
    JS_RE_BODY,         /* §12.9.5 RegularExpressionChars */
    JS_RE_BODY_FIRST,   /* §12.9.5 RegularExpressionFirstChar — the body is still EMPTY at the hole */
    JS_RE_CLASS,        /* §12.9.5 RegularExpressionClassChars */
    JS_RE_FLAGS,        /* §12.9.5 RegularExpressionFlags */

    JS_IN_IDENT,        /* §12.7 Names and Keywords, inside an IdentifierName token */
    JS_IN_NUMBER,       /* §12.9.3 Numeric Literals, inside a NumericLiteral token */
    JS_IN_PRIVATE,      /* §12.7 Names and Keywords, inside a PrivateIdentifier whose name is not yet empty
                           (§12.6 Tokens, which is what stood here, only LISTS PrivateIdentifier as a
                           CommonToken alternative — `PrivateIdentifier :: # IdentifierName` is §12.7's) */

    JS_IN_PRIVATE_FIRST,/* §12.7, and the name is still EMPTY at the hole — no escape, see construct */
    JS_GOAL_AMBIGUOUS,  /* §12 the goal symbol at a `/` is a fact about the SYNTACTIC grammar. NOT §12.1, which
                           is "Unicode Format-Control Characters"; the multiple-goal-symbols paragraph is §12
                           ECMAScript Language: Lexical Grammar's own opening */
    JS_NOT_A_SCRIPT     /* the sink output is not a parseable Script prefix, so §12 defines no state at the hole */
} HoleState;

/* WHERE THE HOLE IS, and the DEBT an unfinished escape sequence has left it holding. That debt is orthogonal
   to the state because §12.9.4/.6/.9.5 each admit a backslash inside them, so it multiplies the state rather
   than being one of them — and it changes the escape only by the bytes the sequence still owes.
   `esc` IS THE ONE-CHARACTER CASE AND `owed`/`close` ARE THE REST OF THE SAME FACT. The hole's first byte is
   either the single character a `\` consumes (§12.9.4 SingleEscapeCharacter and its neighbours — `esc`), or it
   is inside the DIGITS of a §12.9.4 HexEscapeSequence or UnicodeEscapeSequence, past that character. The
   second used to be its own HoleState and it should never have been one: a hole inside `\x4` is still inside
   the STRING, left by the string's own quote, and the sequence is a prefix the escape pays off — so the state
   is the literal's and the debt rides beside it, which is what makes every literal arm below work unchanged. */
/* …AND, FOR A HOLE BETWEEN TOKENS, THE TWO FACTS §12.10.1 DECIDES ON. A hole in a STATE is left by that
   state's own exit and nothing else matters; a hole at a token BOUNDARY has no state to leave, and what can
   still go wrong there is the boundary itself — whether the grammar accepts the injected call juxtaposed
   against the token before it, which §12.10.1 answers from the previous token and from whether a
   LineTerminator separates them. Carried on the hole because the scan is the only thing that knows them and
   construct is the only thing that needs them. */
/* `key` says the hole's token is where an object literal reads a property name. */
typedef struct { HoleState st; int esc; int owed; int close; int prev; int sol; int key; } Hole;

/* WHAT THE PREVIOUS INPUT ELEMENT DECIDES ABOUT A `/`. §12 opens with the reason this exists: "There are
   several situations where the identification of lexical input elements is sensitive to the syntactic grammar
   context that is consuming the input elements. This requires multiple goal symbols for the lexical grammar."
   So a scanner cannot always answer it — and where it cannot, this file CRASHES rather than guessing, because
   guessing wrong reports a state the page is not in and the search then never says what it failed to escape.
   (quickjs's own `is_regexp_allowed` guesses `}` and carries an `XXX: regexp may occur after` at that line; it
   is a lookahead heuristic for `js_parse_skip_parens_token`, not the real parse, which asks the parser.) */
enum { PREV_NONE = 0, PREV_OPERAND, PREV_OPERATOR, PREV_AMBIG };

/* What stands open around the hole: one entry a bracket, the program itself the first. The kind of a brace and of a
   parenthesis follows from the token before it, and it decides what a token after the closing one may be, so a `/` after
   `)` or `}` is told apart as the parser tells it. */
typedef enum {
    NEST_PROGRAM = 0,   /* no bracket */
    NEST_PAREN,         /* a call, a group or a parameter list */
    NEST_HEAD,          /* §14's `if`, `while`, `with`, `switch` or `catch` head */
    NEST_FOR,           /* §14.7.4's `for` head */
    NEST_BRACKET,
    NEST_OBJECT,        /* §13.2.5 Object Initializer */
    NEST_BLOCK,         /* §14.2 Block, also the body of a statement */
    NEST_SWITCH,        /* §14.12's CaseBlock */
    NEST_FUNCTION,      /* the body of a function, a method or an arrow function */
    NEST_CLASS,
    NEST_SUBST          /* §12.9.6 a template's substitution */
} NestKind;
typedef struct {
    NestKind    kind;
    const char *word;    /* the keyword the bracket belongs to, "" for none */
    int         quest;   /* `?` with their `:` still owed */
    int         label;   /* a `case` or `default` with its `:` still owed */
    int         clas;    /* a class head whose body is still owed */
    int         decl;    /* the function or class begun last in here began a statement */
    const char *body;    /* the statement begun last in here is the body, without a block, of this keyword's; or NULL */
    int         stands;  /* the bracket stands as its own statement: a declaration's body */
} Nest;

typedef struct {
    const char *s;
    size_t      n, at;
    int         prev;
    int         sol;      /* no token yet on this line — Annex B.1.1's `-->` is a comment only there */
    int         stmt;     /* the next token begins a statement */
    int         key;      /* the next token begins a property of the object literal */
    int         member;   /* the last token was `.` or `?.`, after which any word is a name */
    int         arrow;    /* the last token was `=>` */
    const char *word;     /* the keyword the last token was, or "" */
    const char *head;     /* where the last token closed a head, its keyword, or "" for another `)`; NULL otherwise */
    Nest       *nest;     /* the open brackets, outermost first */
    int         nn, ncap;
} Scan;

static Nest *nest_top(const Scan *z) { return &z->nest[z->nn - 1]; }
static void nest_open(Scan *z, NestKind kind, const char *word, int stands) {
    if (z->nn >= z->ncap) {
        z->ncap = z->ncap ? z->ncap * 2 : 8;
        z->nest = realloc(z->nest, (size_t)z->ncap * sizeof *z->nest);
        CHECK(z->nest, "solve_js: OOM recording a program's open brackets");
    }
    z->nest[z->nn++] = (Nest){ .kind = kind, .word = word, .stands = stands };
}
static void scan_begin(Scan *z, const char *s, size_t n, size_t at) {
    *z = (Scan){ .s = s, .n = n, .at = at, .prev = PREV_NONE, .sol = 1, .stmt = 1, .word = "" };
    nest_open(z, NEST_PROGRAM, "", 0);
}
static void scan_end(Scan *z) { free(z->nest); }

/* Whether statements stand directly inside `kind`, rather than an expression's parts. */
static int nest_holds_statements(NestKind kind) {
    return kind == NEST_PROGRAM || kind == NEST_BLOCK || kind == NEST_SWITCH || kind == NEST_FUNCTION;
}

/* A token has been read that leaves `prev` behind it. */
static void token_read(Scan *z, int prev) {
    z->prev = prev;
    z->sol = z->stmt = z->key = z->member = z->arrow = 0;
    z->word = "";
    z->head = NULL;
}

/* §12.2 Table 31 (WhiteSpace) and §12.3 (LineTerminator), DECODED rather than assumed. U+2028 and U+2029 end a
   §12.4 SingleLineComment, so a scanner that treated every non-ASCII byte as ordinary would run a `//` comment
   past its real end and then report the wrong state for everything after it. */
static uint32_t cp_at(const char *s, size_t n, size_t i, size_t *len) {
    const unsigned char *u = (const unsigned char *)s + i;
    size_t avail = n - i;

    if (u[0] < 0x80)                          { *len = 1; return u[0]; }
    if ((u[0] & 0xE0) == 0xC0 && avail >= 2)  { *len = 2; return ((uint32_t)(u[0] & 0x1F) << 6) | (u[1] & 0x3F); }
    if ((u[0] & 0xF0) == 0xE0 && avail >= 3)  { *len = 3; return ((uint32_t)(u[0] & 0x0F) << 12) | ((uint32_t)(u[1] & 0x3F) << 6) | (u[2] & 0x3F); }
    if ((u[0] & 0xF8) == 0xF0 && avail >= 4)  { *len = 4; return ((uint32_t)(u[0] & 0x07) << 18) | ((uint32_t)(u[1] & 0x3F) << 12) | ((uint32_t)(u[2] & 0x3F) << 6) | (u[3] & 0x3F); }
    *len = 1; return 0xFFFD;                  /* an ill-formed byte is one SourceCharacter's worth of nothing */
}
static int is_lt(uint32_t c) { return c == 0x0A || c == 0x0D || c == 0x2028 || c == 0x2029; }
static int is_ws(uint32_t c) {
    return c == 0x09 || c == 0x0B || c == 0x0C || c == 0x20 || c == 0xA0 || c == 0xFEFF ||
           c == 0x1680 || (c >= 0x2000 && c <= 0x200A) || c == 0x202F || c == 0x205F || c == 0x3000;
}
/* §12.7 IdentifierStart/IdentifierPart are UAX #31's ID_Start/ID_Continue, and this file does not carry that
   table: every state it NAMES is opened and closed by ASCII (`'`, `"`, a backtick, `/`, `\`, `#!`, `<!--`), so
   whether a non-ASCII code point is an identifier character or an illegal SourceCharacter cannot move the hole
   from one named state into another — it can only end a token one code point early or late, and the hole's own
   first byte is ASCII alphanumeric by SOLVE_JS_LOCATOR's construction (asserted at the entry point). */
static int is_id_part(uint32_t c) {
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') ||
           c == '$' || c == '_' || (c >= 0x80 && !is_ws(c) && !is_lt(c));
}
static int is_id_start(uint32_t c) { return is_id_part(c) && !(c >= '0' && c <= '9'); }

/* §12.9.4 EscapeSequence / LineContinuation, and §12.9.6 TemplateEscapeSequence — the span the `\` at `k`
   consumes. This is what decides where the LITERAL ends, which is the only thing the scan needs from it. */
static size_t esc_span(const char *s, size_t n, size_t k) {
    size_t j = k + 1, l = 0;
    uint32_t c;

    if (j >= n) return n;
    if (s[j] == 'u') {                                     /* UnicodeEscapeSequence */
        j++;
        if (j < n && s[j] == '{') { while (j < n && s[j] != '}') j++; return j < n ? j + 1 : n; }
        return j + 4 <= n ? j + 4 : n;
    }
    if (s[j] == 'x') { j++; return j + 2 <= n ? j + 2 : n; }   /* HexEscapeSequence */
    c = cp_at(s, n, j, &l);
    if (c == 0x0D && j + l < n && s[j + l] == 0x0A) return j + l + 1;   /* <CR><LF> is ONE LineTerminatorSequence */
    return j + l;
}

/* …AND WHAT THAT SEQUENCE STILL OWES when the hole sits at `at`, past the character the backslash consumes.
   DERIVED FROM esc_span RATHER THAN FROM A SECOND COPY OF §12.9.4's ARITIES, which is the whole reason it is
   spelled this way: `HexEscapeSequence :: x HexDigit HexDigit` and `UnicodeEscapeSequence :: u Hex4Digits`
   are fixed widths, so every byte from the first digit to the span's END is a HexDigit and the debt is simply
   the distance to that end — a second function counting 2 and 4 again would be a second copy of one fact,
   free to disagree with the one the scan is steering by.
   `u{` IS THE ONE THAT IS NOT A WIDTH. §12.9.4 spells it `u{ CodePoint }` and §12.9.6 defines
   `CodePoint :: HexDigits[~Sep] but only if the MV of HexDigits ≤ 0x10FFFF`, so what it owes is the `}` —
   plus ONE HexDigit when the hole stands exactly where the first one would, because CodePoint derives
   HexDigits and HexDigits is not empty. Where digits are ALREADY written the debt is the `}` alone, and that
   is not thrift: appending a digit to a code point the page began could push its MV over 0x10FFFF, which
   §12.9.4.1 Static Semantics: Early Errors makes a SyntaxError, so paying only what is owed is what keeps the
   escape parseable. Returns the HexDigit count; sets *close when a `}` is owed too. */
static int esc_owed(const char *s, size_t n, size_t k, size_t at, int *close) {
    size_t e;

    if (k + 2 < n && s[k + 1] == 'u' && s[k + 2] == '{') { *close = 1; return at > k + 3 ? 0 : 1; }
    *close = 0;
    e = esc_span(s, n, k);
    return at < e ? (int)(e - at) : 0;
}

/* THE DEEP-ESCAPE INVARIANT, EXPANDED AT EACH SITE RATHER THAN CALLED. §12.9.4's sequence is part of a
   Single/DoubleStringCharacter and §12.9.6's of a TemplateCharacter, so a hole inside its digits is still
   inside the LITERAL and is left by the literal's own terminator — the debt is a prefix the escape pays, not
   a state of its own. Two scanners reach that conclusion and a shared FUNCTION would stamp ITS line on both
   crashes; a macro stamps the caller's, which is the one a reader has to open. */
#define SOLVE_JS_DEEP_DCHECK                                                                            \
    DCHECK(k + 1 < n && (s[k + 1] == 'x' || s[k + 1] == 'u'),                                            \
           "a §12.9.4 escape sequence was reported as holding the hole inside its DIGITS while its "     \
           "second character is neither `x` nor `u` — every other EscapeSequence spans ONE code point "  \
           "past the backslash, and the locator's first byte is ASCII alphanumeric (asserted at both "   \
           "entry points), so it can be neither a continuation byte of a multi-byte SourceCharacter nor " \
           "the <LF> of a LineContinuation's <CR><LF>. A hole deep inside any other sequence therefore " \
           "means the span and the hole were measured against different strings")

/* §12.9.4 StringLiteral opened by `q` at `i`. Returns the offset past the closing quote; sets *hit when the
   hole is inside. */
static size_t str_end(Scan *z, size_t i, char q, Hole *h, int *hit) {
    const char *s = z->s;
    size_t n = z->n, k = i + 1;
    HoleState st = q == '\'' ? JS_STR_SINGLE : JS_STR_DOUBLE;

    *hit = 1;
    while (k < n) {
        size_t l = 0;
        uint32_t c;

        if (k == z->at) { h->st = st; h->esc = 0; return k; }
        if (s[k] == '\\') {
            size_t e = esc_span(s, n, k);
            if (z->at == k + 1) { h->st = st; h->esc = 1; return e; }
            if (z->at > k + 1 && z->at < e) {
                SOLVE_JS_DEEP_DCHECK;
                h->st = st; h->esc = 0; h->owed = esc_owed(s, n, k, z->at, &h->close);
                return e;
            }
            k = e;
            continue;
        }
        if (s[k] == q) { *hit = 0; return k + 1; }
        c = cp_at(s, n, k, &l);
        /* §12.9.4: SingleStringCharacter admits <LS>/<PS> but NOT <LF>/<CR>. One here means the literal is
           unterminated, so the parser fails before the hole and there is no §12 state to report. */
        if (c == 0x0A || c == 0x0D) { h->st = JS_NOT_A_SCRIPT; h->esc = 0; return k; }
        k += l;
    }
    h->st = JS_NOT_A_SCRIPT; h->esc = 0;
    return n;
}

/* §12.9.6 TemplateCharacters from `k` (just past a backtick, or past a substitution's `}`). Returns the offset
   past whichever terminator it found, and sets *sub when that terminator was `${`. */
static size_t tmpl_chars(Scan *z, size_t k, int *sub, Hole *h, int *hit) {
    const char *s = z->s;
    size_t n = z->n;

    *sub = 0; *hit = 1;
    while (k < n) {
        size_t l = 0;

        if (k == z->at) { h->st = JS_TEMPLATE; h->esc = 0; return k; }
        if (s[k] == '\\') {
            size_t e = esc_span(s, n, k);
            if (z->at == k + 1) { h->st = JS_TEMPLATE; h->esc = 1; return e; }
            if (z->at > k + 1 && z->at < e) {
                SOLVE_JS_DEEP_DCHECK;
                h->st = JS_TEMPLATE; h->esc = 0; h->owed = esc_owed(s, n, k, z->at, &h->close);
                return e;
            }
            k = e;
            continue;
        }
        if (s[k] == '`') { *hit = 0; return k + 1; }
        if (s[k] == '$' && k + 1 < n && s[k + 1] == '{') { *sub = 1; *hit = 0; return k + 2; }
        cp_at(s, n, k, &l);
        k += l;
    }
    h->st = JS_NOT_A_SCRIPT; h->esc = 0;
    return n;
}

/* §12.9.5 RegularExpressionLiteral opened at `i`. The caller has already taken both comment openers, and that
   is a §12.9.5 fact rather than an ordering convenience: RegularExpressionFirstChar admits neither `/` nor `*`,
   so a slash followed by either can only be a §12.4 Comment under EVERY goal symbol — which is why the goal
   ambiguity is only ever asked about a slash followed by a third byte. */
static size_t regexp_end(Scan *z, size_t i, Hole *h, int *hit) {
    const char *s = z->s;
    size_t n = z->n, k = i + 1;
    int cls = 0;

    *hit = 1;
    while (k < n) {
        size_t l = 0;
        uint32_t c;

        /* §12.9.5 splits RegularExpressionFirstChar from RegularExpressionChar, and Note 2 says why it matters
           here: "regular expression literals may not be empty; instead […] the code unit sequence // starts a
           single-line comment". So a hole sitting at the FIRST body character has a different exit from one
           with characters already behind it — closing there would write `//` and comment the fire out. */
        if (k == z->at) {
            h->st = cls ? JS_RE_CLASS : (k == i + 1 ? JS_RE_BODY_FIRST : JS_RE_BODY);
            h->esc = 0;
            return k;
        }
        if (s[k] == '\\') {
            /* §12.9.5 RegularExpressionBackslashSequence is `\` and EXACTLY ONE RegularExpressionNonTerminator
               — there is no \u/\x span here to be deeper inside, unlike §12.9.4's EscapeSequence. */
            if (z->at == k + 1) { h->st = cls ? JS_RE_CLASS : JS_RE_BODY; h->esc = 1; return k + 2; }
            k++;
            if (k >= n) break;
            c = cp_at(s, n, k, &l);
            if (is_lt(c)) { h->st = JS_NOT_A_SCRIPT; h->esc = 0; return k; }
            k += l;
            continue;
        }
        c = cp_at(s, n, k, &l);
        /* §12.9.5 RegularExpressionNonTerminator :: SourceCharacter but not LineTerminator. */
        if (is_lt(c)) { h->st = JS_NOT_A_SCRIPT; h->esc = 0; return k; }
        if (!cls && c == '[') cls = 1;                       /* §12.9.5 RegularExpressionClass */
        else if (cls && c == ']') cls = 0;
        else if (!cls && c == '/') { k += l; break; }
        k += l;
    }
    /* §12.9.5 RegularExpressionFlags :: RegularExpressionFlags IdentifierPartChar */
    while (k < n) {
        size_t l = 0;
        uint32_t c = cp_at(s, n, k, &l);

        if (!is_id_part(c)) break;
        if (k == z->at) { h->st = JS_RE_FLAGS; h->esc = 0; return k; }
        k += l;
    }
    *hit = 0;
    return k;
}

/* §12.4 MultiLineComment. *lf reports whether it contained a LineTerminator, because §12.4 then makes the whole
   comment count as one — which is what Annex B.1.1's `-->` reads to decide it starts a line. */
static size_t block_comment_end(Scan *z, size_t i, int *lf, Hole *h, int *hit) {
    const char *s = z->s;
    size_t n = z->n, k = i + 2;

    *lf = 0; *hit = 1;
    while (k < n) {
        size_t l = 0;
        uint32_t c;

        if (k == z->at) { h->st = JS_COMMENT_BLOCK; h->esc = 0; return k; }
        if (s[k] == '*' && k + 1 < n && s[k + 1] == '/') { *hit = 0; return k + 2; }
        c = cp_at(s, n, k, &l);
        if (is_lt(c)) *lf = 1;
        k += l;
    }
    h->st = JS_NOT_A_SCRIPT; h->esc = 0;   /* §12.4 has no production for an unterminated MultiLineComment */
    return n;
}

/* §12.4 SingleLineComment / §12.5 HashbangComment / Annex B.1.1's two HTML-like ones — one production tail,
   SingleLineCommentChars, so one scanner. `skip` is the marker's length. §12.4: "the LineTerminator at the end
   of the line is not considered to be part of the single-line comment". */
static size_t line_comment_end(Scan *z, size_t i, size_t skip, Hole *h, int *hit) {
    const char *s = z->s;
    size_t n = z->n, k = i + skip;

    *hit = 1;
    while (k < n) {
        size_t l = 0;
        uint32_t c;

        if (k == z->at) { h->st = JS_COMMENT_LINE; h->esc = 0; return k; }
        c = cp_at(s, n, k, &l);
        if (is_lt(c)) break;
        k += l;
    }
    *hit = 0;
    return k;
}

/* §12.7 IdentifierName — IdentifierPart runs, plus the `\ UnicodeEscapeSequence` spelling §12.7 Note 1 admits. */
static size_t ident_end(const char *s, size_t n, size_t i) {
    size_t k = i;

    while (k < n) {
        size_t l = 0;
        uint32_t c;

        /* §12.7 Note 1: an IdentifierName may contain `\ UnicodeEscapeSequence` and nothing else — a backslash
           followed by anything else is not part of the name, and treating it as one would run the token past
           its real end. The caller turns a name of length zero into JS_NOT_A_SCRIPT. */
        if (s[k] == '\\' && k + 1 < n && s[k + 1] == 'u') { k = esc_span(s, n, k); continue; }
        c = cp_at(s, n, k, &l);
        if (!is_id_part(c)) break;
        k += l;
    }
    return k;
}

/* §12.9.3 NumericLiteral, including the NonDecimalIntegerLiteral radix prefixes (whose digit sets swallow the
   locator's leading letters — `0x` followed by it is a hole INSIDE the literal, not one after it), the §12.9.3
   NumericLiteralSeparator, an exponent, and the BigIntLiteralSuffix. */
static size_t num_end(const char *s, size_t n, size_t i) {
    size_t k = i;

    if (s[k] == '0' && k + 1 < n && (s[k + 1] == 'x' || s[k + 1] == 'X' || s[k + 1] == 'o' || s[k + 1] == 'O' ||
                                     s[k + 1] == 'b' || s[k + 1] == 'B')) {
        int hex = s[k + 1] == 'x' || s[k + 1] == 'X';
        k += 2;
        while (k < n && (s[k] == '_' || (s[k] >= '0' && s[k] <= '9') ||
                         (hex && ((s[k] >= 'a' && s[k] <= 'f') || (s[k] >= 'A' && s[k] <= 'F'))))) k++;
    } else {
        while (k < n && ((s[k] >= '0' && s[k] <= '9') || s[k] == '_' || s[k] == '.')) k++;
        if (k < n && (s[k] == 'e' || s[k] == 'E')) {
            size_t j = k + 1;
            if (j < n && (s[j] == '+' || s[j] == '-')) j++;
            /* ExponentPart needs at least one SignedInteger digit; without one the `e` starts an
               IdentifierName instead and the literal ended at `k`. */
            if (j < n && s[j] >= '0' && s[j] <= '9') {
                k = j;
                while (k < n && ((s[k] >= '0' && s[k] <= '9') || s[k] == '_')) k++;
            }
        }
    }
    if (k < n && s[k] == 'n') k++;   /* BigIntLiteralSuffix */
    return k;
}

/* §12.8 Punctuator / DivPunctuator / RightBracePunctuator, longest match — §12 scans "repeatedly taking the
   longest possible sequence of code points as the next input element". `/`, `{` and `}` are handled by the
   caller (a comment, a regular expression literal, and §12.9.6's substitution tail all begin with one). */
static const char *const PUNCT[] = {
    /* `?\?=` NOT `??=`: the latter is C's trigraph for `#`, so a compiler in a mode that honours trigraphs
       reads this entry as the one-character string "#" and §12.8's longest match then never sees the nullish
       assignment operator — the hole would land in `a ??= tainted` looking like an unrecognised punctuator.
       GNU mode ignores trigraphs and warns, which is why this is a latent semantic change rather than a live
       defect; the escape makes the bytes say what they mean under either mode. */
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "?\?=",
    "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "++", "--", "+=", "-=", "*=", "%=", "**", "<<", ">>",
    "&=", "|=", "^=",
    "(", ")", "[", "]", ".", ";", ",", "<", ">", "+", "-", "*", "%", "&", "|", "^", "!", "~", "?", ":", "="
};
#define PUNCT_N ((int)(sizeof PUNCT / sizeof PUNCT[0]))

static size_t punct_len(const char *s, size_t n, size_t i) {
    int p;

    /* §12.8 OptionalChainingPunctuator :: `?.` [lookahead ∉ DecimalDigit] — `x?.5:y` is `?` then `.5`. */
    if (s[i] == '?' && i + 1 < n && s[i + 1] == '.' &&
        !(i + 2 < n && s[i + 2] >= '0' && s[i + 2] <= '9')) return 2;
    for (p = 0; p < PUNCT_N; p++) {
        size_t l = strlen(PUNCT[p]);
        if (i + l <= n && !memcmp(s + i, PUNCT[p], l)) return l;
    }
    return 0;
}

/* What a punctuator leaves behind for the next `/`; the brackets are the caller's. A RegularExpressionLiteral is not a
   valid assignment target, so `++` and `--` before one can only be postfix. */
static int punct_prev(const char *p, size_t l) {
    if (l == 2 && (!memcmp(p, "++", 2) || !memcmp(p, "--", 2))) return PREV_OPERAND;
    return PREV_OPERATOR;
}

/* §12.7.2 ReservedWord, split by what each leaves behind for a following `/`. A reserved word is an operator
   position (`return /re/`, `typeof /re/`, `case /re/`), EXCEPT the five that are themselves primary
   expressions. `of`, `yield` and `await` are the words whose reading depends on the [Yield]/[Await] grammar
   parameters and on `for`'s own production, which is the syntactic grammar — so they are AMBIGUOUS. */
static const char *const KW_OPERAND[] = { "this", "super", "null", "true", "false" };
static const char *const KW_AMBIG[]   = { "of", "yield", "await" };
static const char *const RESERVED[]   = {
    "await", "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do",
    "else", "enum", "export", "extends", "false", "finally", "for", "function", "if", "import", "in",
    "instanceof", "new", "null", "return", "super", "switch", "this", "throw", "true", "try", "typeof",
    "var", "void", "while", "with", "yield"
};
static int in_list(const char *const *list, int n, const char *p, size_t l) {
    int i;
    for (i = 0; i < n; i++) if (strlen(list[i]) == l && !memcmp(list[i], p, l)) return 1;
    return 0;
}
static int word_prev(const char *p, size_t l) {
    if (in_list(KW_AMBIG,   (int)(sizeof KW_AMBIG   / sizeof KW_AMBIG[0]),   p, l)) return PREV_AMBIG;
    if (in_list(KW_OPERAND, (int)(sizeof KW_OPERAND / sizeof KW_OPERAND[0]), p, l)) return PREV_OPERAND;
    if (in_list(RESERVED,   (int)(sizeof RESERVED   / sizeof RESERVED[0]),   p, l)) return PREV_OPERATOR;
    return PREV_OPERAND;   /* an IdentifierReference; a `/` after one is §12.8's DivPunctuator */
}

/* The keywords a bracket after them, or a statement, is read by, as static strings; "" for any other word. */
static const char *word_kept(const char *p, size_t l) {
    static const char *const KEPT[] = { "if", "while", "with", "switch", "catch", "for", "do", "else", "try", "finally" };
    int i;

    for (i = 0; i < (int)(sizeof KEPT / sizeof KEPT[0]); i++)
        if (strlen(KEPT[i]) == l && !memcmp(KEPT[i], p, l)) return KEPT[i];
    return "";
}
static int word_is(const char *p, size_t l, const char *w) { return strlen(w) == l && !memcmp(p, w, l); }

/* The bracket tokens. Each answers 0 where the bracket closes none that is open. */
static void paren_open(Scan *z) {
    const char *w = z->word;
    NestKind kind = !strcmp(w, "for") ? NEST_FOR
                  : !strcmp(w, "if") || !strcmp(w, "while") || !strcmp(w, "with") || !strcmp(w, "switch") ||
                    !strcmp(w, "catch") ? NEST_HEAD : NEST_PAREN;

    nest_open(z, kind, w, 0);
    token_read(z, PREV_OPERATOR);
}
static int paren_close(Scan *z) {
    Nest top = *nest_top(z);

    if (top.kind != NEST_PAREN && top.kind != NEST_HEAD && top.kind != NEST_FOR) return 0;
    z->nn--;
    token_read(z, top.kind == NEST_PAREN ? PREV_OPERAND : PREV_OPERATOR);
    z->stmt = top.kind != NEST_PAREN;
    z->head = top.word;
    return 1;
}
static void brace_open(Scan *z) {
    Nest *top = nest_top(z);
    const char *w = z->head ? z->head : z->word;
    int stands = 0;
    NestKind kind;

    if (top->clas) { kind = NEST_CLASS; top->clas = 0; stands = top->decl; }
    else if (z->head) {
        kind = !strcmp(w, "switch") ? NEST_SWITCH : *w ? NEST_BLOCK : NEST_FUNCTION;
        stands = kind != NEST_FUNCTION || top->decl;
    } else if (z->arrow) kind = NEST_FUNCTION;
    else if (z->stmt || !strcmp(w, "try") || !strcmp(w, "finally") || !strcmp(w, "catch")) { kind = NEST_BLOCK; stands = 1; }
    else kind = NEST_OBJECT;
    if (kind == NEST_FUNCTION || kind == NEST_CLASS) top->decl = 0;
    nest_open(z, kind, kind == NEST_BLOCK ? w : "", stands);
    token_read(z, PREV_OPERATOR);
    z->stmt = nest_holds_statements(kind);
    z->key = kind == NEST_OBJECT;
}
static int brace_close(Scan *z) {
    Nest top = *nest_top(z);

    if (top.kind != NEST_OBJECT && top.kind != NEST_CLASS && (top.kind == NEST_PROGRAM || !nest_holds_statements(top.kind)))
        return 0;
    z->nn--;
    token_read(z, top.stands ? PREV_OPERATOR : PREV_OPERAND);
    z->stmt = top.stands;
    return 1;
}
/* A word, read as a name where one is expected. */
static void word_read(Scan *z, const char *p, size_t l) {
    const int stmt = z->stmt, name = z->member || z->key;
    Nest *top = nest_top(z);

    token_read(z, name ? PREV_OPERAND : word_prev(p, l));
    if (name) return;
    z->word = word_kept(p, l);
    if (!strcmp(z->word, "else") || !strcmp(z->word, "do")) z->stmt = 1;
    else if (word_is(p, l, "function")) top->decl = stmt;
    else if (word_is(p, l, "class")) { top->clas = 1; top->decl = stmt; }
    else if (word_is(p, l, "async")) z->stmt = stmt;   /* before `function`; as a name it is followed by an operator */
    else if (word_is(p, l, "case") || word_is(p, l, "default")) top->label = 1;
}
static void punct_read(Scan *z, const char *p, size_t l) {
    Nest *top = nest_top(z);

    token_read(z, punct_prev(p, l));
    if (word_is(p, l, ".") || word_is(p, l, "?.")) z->member = 1;
    else if (word_is(p, l, "=>")) z->arrow = 1;
    else if (word_is(p, l, ";")) { z->stmt = nest_holds_statements(top->kind); top->body = NULL; }
    else if (word_is(p, l, ",")) z->key = top->kind == NEST_OBJECT;
    else if (word_is(p, l, "?")) top->quest++;
    else if (word_is(p, l, ":")) {
        if (top->quest) top->quest--;
        else if (top->kind != NEST_OBJECT) { top->label = 0; z->stmt = nest_holds_statements(top->kind); }
    }
}
/* THE SCAN. §12: "The source text […] is first converted into a sequence of input elements […] scanned from
   left to right, repeatedly taking the longest possible sequence of code points as the next input element."
   So this consumes ONE input element per turn and answers with the state the moment the hole is inside one —
   or with JS_SOURCE the moment an element BEGINS exactly at the hole, which is what a hole between tokens is. */
static Hole scan(Scan *z) {
    const char *s = z->s;
    size_t n = z->n, i = 0, e;
    Hole h;
    int hit = 0, sub = 0, lf = 0;

    /* EVERY FIELD, at the one declaration, because this function returns from a dozen places and a state that
       does not care about the boundary fields would otherwise return whatever the stack held — which
       construct's JS_SOURCE arm would then read as a real answer. */
    h.st = JS_NOT_A_SCRIPT; h.esc = 0; h.owed = 0; h.close = 0; h.prev = PREV_NONE; h.sol = 1; h.key = 0;
    while (i < n) {
        size_t l = 0;
        uint32_t c;

        DCHECK(i <= z->at,
               "a §12 input element was consumed past the @S hole without reporting the state it was in — every "
               "scanner here must answer when the hole falls inside its element, so an overshoot means one "
               "production consumed bytes it never examined and the state reported next belongs to the wrong "
               "element entirely");
        h.prev = z->prev; h.sol = z->sol; h.key = z->key;
        if (i == z->at) { h.st = JS_SOURCE; h.esc = 0; return h; }

        c = cp_at(s, n, i, &l);
        if (is_ws(c)) { i += l; continue; }
        if (is_lt(c)) { i += l; z->sol = 1; continue; }
        if (z->head && *z->head && c != '{' && c != '/' &&
            (!nest_top(z)->body || !strcmp(nest_top(z)->body, "if")))   /* a loop around an `if` admits its `break` */
            nest_top(z)->body = z->head;

        if (c == '/') {
            if (i + 1 < n && s[i + 1] == '*') {
                e = block_comment_end(z, i, &lf, &h, &hit);
                if (hit) return h;
                if (lf) z->sol = 1;
                i = e; continue;
            }
            if (i + 1 < n && s[i + 1] == '/') {
                e = line_comment_end(z, i, 2, &h, &hit);
                if (hit) return h;
                i = e; continue;
            }
            if (z->prev == PREV_AMBIG) { h.st = JS_GOAL_AMBIGUOUS; h.esc = 0; return h; }
            if (z->prev == PREV_OPERAND) {                       /* §12.8 DivPunctuator :: `/` | `/=` */
                i += (i + 1 < n && s[i + 1] == '=') ? 2 : 1;
                token_read(z, PREV_OPERATOR); continue;
            }
            e = regexp_end(z, i, &h, &hit);
            if (hit) return h;
            i = e; token_read(z, PREV_OPERAND); continue;
        }
        if (c == '\'' || c == '"') {
            e = str_end(z, i, (char)c, &h, &hit);
            if (hit) return h;
            i = e; token_read(z, PREV_OPERAND); continue;
        }
        if (c == '`') {
            e = tmpl_chars(z, i + 1, &sub, &h, &hit);
            if (hit) return h;
            if (sub) nest_open(z, NEST_SUBST, "", 0);
            token_read(z, sub ? PREV_OPERATOR : PREV_OPERAND);
            i = e; continue;
        }
        if (c == '}') {
            /* §12.9.6: a `}` closing a substitution is scanned under the InputElementTemplateTail goal and is a
               TemplateMiddle/TemplateTail, not §12.8's RightBracePunctuator. */
            if (nest_top(z)->kind == NEST_SUBST) {
                e = tmpl_chars(z, i + 1, &sub, &h, &hit);
                if (hit) return h;
                if (!sub) z->nn--;
                token_read(z, sub ? PREV_OPERATOR : PREV_OPERAND);
                i = e; continue;
            }
            if (!brace_close(z)) { h.st = JS_NOT_A_SCRIPT; h.esc = 0; return h; }
            i++; continue;
        }
        if (c == '{') { brace_open(z); i++; continue; }
        if (c == '(') { paren_open(z); i++; continue; }
        if (c == '[') { nest_open(z, NEST_BRACKET, "", 0); token_read(z, PREV_OPERATOR); i++; continue; }
        if (c == ')' || c == ']') {
            if (c == ')' ? !paren_close(z) : nest_top(z)->kind != NEST_BRACKET) { h.st = JS_NOT_A_SCRIPT; h.esc = 0; return h; }
            if (c == ']') { z->nn--; token_read(z, PREV_OPERAND); }
            i++; continue;
        }
        if (c == '#') {
            if (i == 0 && n > 1 && s[1] == '!') {                /* §12.5 HashbangComment */
                e = line_comment_end(z, i, 2, &h, &hit);
                if (hit) return h;
                i = e; continue;
            }
            /* §12.7 `PrivateIdentifier :: # IdentifierName` — the `#` alone is not the token, so WHETHER ANY
               NAME PRECEDES THE HOLE decides whether there is an escape at all, exactly as §12.9.5's empty
               body does one production over. `construct` answers the two differently and says why. */
            e = ident_end(s, n, i + 1);
            if (z->at < e) {
                h.st = z->at == i + 1 ? JS_IN_PRIVATE_FIRST : JS_IN_PRIVATE;
                h.esc = 0; h.sol = 0;
                return h;
            }
            i = e; token_read(z, PREV_OPERAND); continue;
        }
        /* Annex B.1.1, which this engine's own tokenizer implements (`allow_html_comments`), so the derivation
           must agree with the parser that will actually run the payload: `<!--` opens a single-line comment
           anywhere, and `-->` does so only where nothing but white space and comments precede it on the line. */
        if (c == '<' && i + 4 <= n && !memcmp(s + i, "<!--", 4)) {
            e = line_comment_end(z, i, 4, &h, &hit);
            if (hit) return h;
            i = e; continue;
        }
        if (c == '-' && z->sol && i + 3 <= n && !memcmp(s + i, "-->", 3)) {
            e = line_comment_end(z, i, 3, &h, &hit);
            if (hit) return h;
            i = e; continue;
        }
        if (c >= '0' && c <= '9') {
            e = num_end(s, n, i);
            if (z->at < e) { h.st = JS_IN_NUMBER; h.esc = 0; return h; }
            i = e; token_read(z, PREV_OPERAND); continue;
        }
        if (c == '.' && i + 1 < n && s[i + 1] >= '0' && s[i + 1] <= '9') {
            e = num_end(s, n, i);
            if (z->at < e) { h.st = JS_IN_NUMBER; h.esc = 0; return h; }
            i = e; token_read(z, PREV_OPERAND); continue;
        }
        if (is_id_start(c) || c == '\\') {
            e = ident_end(s, n, i);
            /* A BACKSLASH THAT OPENS NO §12.7 UnicodeEscapeSequence IS NOT AN IdentifierStart, and the guard is
               not defensive: without it the scan would consume nothing and turn on the spot, so an eval sink
               handed a stray backslash would HANG the derivation instead of reporting an unparseable Script. */
            if (e == i) { h.st = JS_NOT_A_SCRIPT; h.esc = 0; return h; }
            if (z->at < e) {
                /* THE EXIT ENDS THE TOKEN, SO THE HOLE IS AT A TOKEN BOUNDARY AND `prev` IS THE SAME FACT IT
                   IS AT JS_SOURCE — what the injected call is juxtaposed against. The token it is juxtaposed
                   against is the page's PREFIX ALONE (`retur` of `return`, `typeof` of `typeofX`), so the
                   classification is asked of `at - i` bytes and not of the whole name the page would have
                   had: which of those two the exit leaves behind is the entire difference between `;W`
                   and ` W`, and §12.7.2's ReservedWord list is what tells them apart.
                   `sol` IS 0 BY CONSTRUCTION and is written rather than left: a token began before the hole
                   and §12.3's LineTerminator would have ended it, so nothing separates the call from it and
                   §12.10.1 supplies no semicolon. */
                h.st = JS_IN_IDENT; h.esc = 0;
                h.prev = z->member ? PREV_OPERAND : word_prev(s + i, z->at - i);
                h.sol = 0;
                return h;
            }
            word_read(z, s + i, e - i);
            i = e; continue;
        }
        l = punct_len(s, n, i);
        if (l == 0) { h.st = JS_NOT_A_SCRIPT; h.esc = 0; return h; }
        punct_read(z, s + i, l);
        i += l;
    }
    /* Asked of the whole text (script_is_whole): it ends between input elements, with what is open left in `z`. */
    if (z->at == n) { h.st = JS_SOURCE; h.esc = 0; return h; }
    DFAIL("the §12 scan reached the end of an eval sink's argument without ever covering the hole — the caller "
          "found the locator inside that same string, so the offset it asked about is one the scan skipped");
    h.st = JS_NOT_A_SCRIPT; h.esc = 0;
    return h;
}

/* A breakout being written. `ok` falls to 0 at a place no spelling is known for. */
typedef struct { char *b; size_t n, cap; int ok; } Text;
static void put(Text *x, const char *s) {
    size_t l = strlen(s);

    if (x->n + l + 1 > x->cap) {
        x->cap = (x->n + l + 1) * 2;
        x->b = reclaim_realloc(x->b, x->cap);
        CHECK(x->b != NULL, "solve_js: OOM writing a breakout");
    }
    memcpy(x->b + x->n, s, l + 1);
    x->n += l;
}

/* An escape the source cannot carry is not emitted: its run would arrive with a byte changed. Answers whether it was. */
static int emit_text(Text *x, const SolveDelivered *d, SolveJsEmit emit, void *user) {
    int sent = x->ok && solve_delivered_ok(d, x->b);

    if (sent) emit(user, x->b);
    free(x->b);
    return sent;
}

/* What ends each open bracket so that the program up to here is whole, innermost first: the `:` a conditional or a `case`
   still owes, then the bracket's own closer. */
static void put_closers(Text *x, const Scan *z) {
    int i, k;

    for (i = z->nn - 1; i >= 0; i--) {
        const Nest *e = &z->nest[i];

        for (k = 0; k < e->quest; k++) put(x, ":0");
        if (e->label) put(x, ":");
        switch (e->kind) {
        case NEST_PROGRAM: break;
        case NEST_PAREN:   put(x, ")"); break;
        case NEST_HEAD:    /* a loop's test is made to end it */
            put(x, !strcmp(e->word, "catch") || !strcmp(e->word, "switch") ? "){}" : !strcmp(e->word, "while") ? "&&0);" : ");");
            break;
        case NEST_FOR:     x->ok = 0; break;      /* a `for` head's own parts are not known here */
        case NEST_BRACKET: put(x, "]"); break;
        case NEST_SUBST:   put(x, "}`"); break;
        case NEST_BLOCK:   put(x, !strcmp(e->word, "try") ? "}catch(e){}" : !strcmp(e->word, "do") ? "}while(0);" : "}"); break;
        case NEST_OBJECT: case NEST_SWITCH: case NEST_FUNCTION: case NEST_CLASS: put(x, "}"); break;
        }
    }
}

/* What opens the same brackets again, outermost first, so that the rest of the page's program closes them. A body that
   would run a second time does not run, where the grammar allows it. Without a space, which a URL does not carry.
   Named residual. Not covered: a `for` head, and a rest that names what only the bracket's own surroundings define: a label,
   or `super` of an extended class. Next diff builds: the page's own openers read off its text. Absence shows as: a parked
   eval search whose hole stands in a labelled block that does not run. */
static void put_openers(Text *x, const Scan *z, int key) {
    int i, k;

    for (i = 0; i < z->nn; i++) {
        const Nest *e = &z->nest[i];
        const int inner = i == z->nn - 1;

        /* An object or a function expression would begin a statement of its own. */
        if (i > 0 && nest_holds_statements(z->nest[i - 1].kind) &&
            (e->kind == NEST_OBJECT || ((e->kind == NEST_FUNCTION || e->kind == NEST_CLASS) && !e->stands)))
            put(x, "0,");
        switch (e->kind) {
        case NEST_PROGRAM:  break;
        case NEST_PAREN:    put(x, "("); break;
        case NEST_HEAD:     put(x, !strcmp(e->word, "catch") ? "try{}catch" : e->word); put(x, "("); break;
        case NEST_FOR:      x->ok = 0; break;
        case NEST_BRACKET:  put(x, "["); break;
        case NEST_SUBST:    put(x, "`${"); break;
        case NEST_OBJECT:   put(x, inner && key ? "{" : "{a:"); break;
        case NEST_SWITCH:   put(x, e->label ? "switch(0){case/**/" : "switch(0){case/**/1:"); break;
        case NEST_FUNCTION: put(x, i > 0 && z->nest[i - 1].kind == NEST_CLASS ? "async*a(){" : "async/**/function*a(){"); break;
        case NEST_CLASS:    put(x, "class/**/a{"); break;
        case NEST_BLOCK:
            put(x, !strcmp(e->word, "if") || !strcmp(e->word, "else") ? "if(0){"
                 : !strcmp(e->word, "for") || !strcmp(e->word, "while") ? "while(0){"
                 : !strcmp(e->word, "do") ? "do{" : !strcmp(e->word, "try") ? "try{" : "{");
            break;
        }
        if (e->body) put(x, !strcmp(e->body, "if") ? "if(0)" : !strcmp(e->body, "with") ? "with(0)" : "while(0)");
        for (k = 0; k < e->quest; k++) put(x, "0?");
    }
}

/* Whether the page's program is one with the locator in it: every literal ends and every bracket is closed.
   Named residual. Not covered: a program that is none for another reason, as `f('x') g`, whose breakouts then all leave its
   rest standing. Next diff builds: the engine's own compile of the text. Absence shows as: a parked eval search on a page
   whose eval throws a SyntaxError in every run. */
static int script_is_whole(const char *s, size_t n) {
    Scan z;
    Hole h;
    int whole;

    scan_begin(&z, s, n, n);
    h = scan(&z);
    whole = h.st == JS_SOURCE && z.nn == 1 && !z.nest[0].quest;
    scan_end(&z);
    return whole;
}

/* The breakouts of one hole, from its place in the program. `out` is the state's own exit and `in` what enters it again, so
   that the rest of the page's program reads as before. Three facts decide what stands between them:
     - where the hole's code runs, the witness is written into the expression or the statement the hole is part of;
     - where it does not (a function nobody calls, an arm not taken), the breakout closes every open bracket, runs the
       witness as a statement of the program and opens the same brackets again;
     - where the page's program is none whatever stands in the hole, or the state cannot be entered again, it closes the
       brackets and leaves the rest of the line in a comment.
   The first two are both written, since whether the code runs is no fact of the text. */
static int construct(Hole h, const Scan *z, const SolveDelivered *d, SolveJsEmit emit, void *user) {
    const NestKind here = nest_top(z)->kind;
    const int statements = nest_holds_statements(here);
    const char *out = "", *in = "", *stay[2] = { NULL, NULL }, *after = "", *fin = "", *begin = "";
    char pend[8], quote[2] = { 0, 0 };
    Text x;
    int n = 0, k = 0, whole, owed;

    /* The bytes a pending escape sequence still owes, before the state's exit is read: `n` after a lone backslash, which is
       a SingleEscapeCharacter and a ControlEscape, `0` for each digit, and `}`. */
    if (h.esc) pend[k++] = 'n';
    DCHECK(h.owed >= 0 && h.owed <= 4, "an escape sequence was reported owing more digits than any of §12.9.4's has");
    for (owed = h.owed; owed > 0; owed--) pend[k++] = '0';
    if (h.close) pend[k++] = '}';
    pend[k] = 0;

    switch (h.st) {
    case JS_STR_SINGLE:
    case JS_STR_DOUBLE:
        quote[0] = h.st == JS_STR_SINGLE ? '\'' : '"';
        out = in = quote;
        /* The page writes a backslash before the quote: one of the attacker's own takes it, and the quote then ends the
           literal. No quote enters it again. */
        if (solve_delivered_escaped(d, quote[0])) { out = quote[0] == '\'' ? "\\'" : "\\\""; in = NULL; }
        if (h.key) { stay[0] = ":"; after = ","; fin = ":0"; }
        else       { stay[0] = after = "-"; }
        break;
    case JS_TEMPLATE:                       /* §12.9.6: `${` enters an expression and `}` returns */
        out = in = "`"; stay[0] = "${"; after = "}";
        break;
    case JS_RE_BODY:       out = "/";  in = "/a"; stay[0] = after = "-"; break;
    case JS_RE_BODY_FIRST: out = "a/"; in = "/a"; stay[0] = after = "-"; break;   /* §12.9.5: the body is not empty */
    case JS_RE_CLASS:      out = "]/"; in = "/["; stay[0] = after = "-"; break;
    case JS_COMMENT_LINE:
        out = "\n"; in = "//";
        goto comment;
    case JS_COMMENT_BLOCK:
        out = "*/"; in = "/*";
    comment:
        /* Inside an expression the comment stands beside an operand, or for one. */
        if (!statements && h.prev == PREV_OPERAND) in = h.st == JS_COMMENT_LINE ? "0//" : "0/*";
        if (!statements && h.prev != PREV_OPERAND) begin = "0";
        if (statements) { stay[0] = h.prev == PREV_OPERAND ? ";" : ""; after = h.st == JS_COMMENT_LINE ? "//" : ";"; }
        break;
    case JS_IN_NUMBER:     out = "0";  in = "0";  h.prev = PREV_OPERAND; goto boundary;   /* every radix has the digit 0 */
    case JS_RE_FLAGS:      in = "a";   h.prev = PREV_OPERAND; goto boundary;
    case JS_IN_IDENT:
    case JS_IN_PRIVATE:
        in = "a";
        if (h.st == JS_IN_PRIVATE) h.prev = PREV_OPERAND;
        goto boundary;
    case JS_SOURCE:
        in = "0";
    boundary:
        /* Between tokens the token before decides: §12.10 supplies no semicolon on one line. After `of`, `yield` and
           `await`, a name or an operator as the syntactic grammar has it, both are written. */
        if (h.key)                         { stay[0] = "a:"; after = ",a"; }
        else if (h.prev == PREV_OPERATOR || h.prev == PREV_NONE || (h.sol && statements)) stay[0] = h.st == JS_IN_IDENT ? "/**/" : "";
        else                               stay[0] = statements ? ";" : "-";
        if (h.prev == PREV_AMBIG)          stay[1] = "/**/";
        begin = h.key ? "a:0" : h.prev == PREV_OPERATOR && !z->stmt ? "/**/0" : "";
        break;
    case JS_IN_PRIVATE_FIRST:   /* §12.7: a `#` begins a name the class body declares, and none is known */
    case JS_GOAL_AMBIGUOUS:     /* §12's goal symbol after `of`, `yield` or `await` is the syntactic grammar's */
    case JS_NOT_A_SCRIPT:       /* the program throws before it runs */
        return 0;
    }
    whole = in != NULL && script_is_whole(z->s, z->n);
    for (k = 0; k < 2 && whole; k++) {
        if (!stay[k]) continue;
        x = (Text){ .ok = 1 };
        put(&x, pend);
        if (h.st != JS_TEMPLATE) put(&x, out);
        put(&x, stay[k]); put(&x, solve_witness()); put(&x, after);
        if (h.st == JS_STR_SINGLE || h.st == JS_STR_DOUBLE || h.st == JS_RE_BODY || h.st == JS_RE_BODY_FIRST ||
            h.st == JS_RE_CLASS || h.st == JS_COMMENT_BLOCK)
            put(&x, in);
        n += emit_text(&x, d, emit, user);
    }
    /* A hole that is a statement of the program itself has nothing to leave. */
    if (whole && !(z->nn == 1 && h.st == JS_SOURCE && !nest_top(z)->quest)) {
        x = (Text){ .ok = 1 };
        put(&x, pend); put(&x, out); put(&x, begin); put(&x, fin);
        put_closers(&x, z);
        put(&x, ";"); put(&x, solve_witness()); put(&x, ";");
        put_openers(&x, z, h.key);
        put(&x, in);
        n += emit_text(&x, d, emit, user);
    }
    if (!whole) {
        x = (Text){ .ok = 1 };
        put(&x, pend); put(&x, out); put(&x, begin); put(&x, fin);
        put_closers(&x, z);
        put(&x, ";"); put(&x, solve_witness()); put(&x, SOLVE_JS_INERT_RESUME);
        n += emit_text(&x, d, emit, user);
    }
    return n;
}

int solve_js_breakouts(const char *output, const SolveDelivered *d, SolveJsEmit emit, void *user) {
    size_t loclen = sizeof SOLVE_JS_LOCATOR - 1, olen;
    const char *p;
    int n = 0;

    DCHECK(output != NULL && emit != NULL && d != NULL,
           "the JS breakout derivation was asked for the context of nothing, with nowhere to put what it "
           "derives, or with no statement of which bytes this source can carry — the constraint is half the "
           "solve (see solve_js.h), so a derivation without one constructs escapes that cannot arrive");
    DCHECK(strstr(output, SOLVE_JS_LOCATOR) != NULL,
           "the JS breakout derivation was handed an eval sink's argument that does not carry the context "
           "locator — the probe candidate substitutes it AT THE SOURCE, so an argument without it is a call the "
           "probe never reached and there is no context in it to read");
    olen = strlen(output);
    for (p = output; (p = strstr(p, SOLVE_JS_LOCATOR)) != NULL; p += loclen) {
        Scan z;
        Hole h;

        /* EACH OCCURRENCE IS SCANNED IN ITS OWN STATE, from the start of the string every time — a page that
           writes the source's value twice puts it in two §12 states, and one payload has to break out of
           whichever one it is read in, so each contributes its own candidate and the ONE that fires is the
           verified PoC. Nothing is renamed to do it (see solve_js.h): the scan is addressed by OFFSET. */
        scan_begin(&z, output, olen, (size_t)(p - output));
        DCHECK((*p >= 'a' && *p <= 'z') || (*p >= 'A' && *p <= 'Z') || (*p >= '0' && *p <= '9'),
               "the @S JS context locator's first byte is not ASCII alphanumeric — every scanner here reads "
               "that byte as an ordinary character of whatever state it is in, so a locator that could open a "
               "string, a comment or an escape would change the very scan it is measuring");
        h = scan(&z);
        n += construct(h, &z, d, emit, user);
        scan_end(&z);
    }
    return n;
}

/* §@S's CONTEXT-ESCAPED RUNG — see solve_js.h. The scan is the derivation's, unchanged; only the question is
   different, and it is the one JS_SOURCE already answers. `construct` is deliberately not reached: its DFAILs
   name the states this file cannot build an escape OUT of, and being unable to build one is not a reason to
   crash while merely asking whether a candidate already got out. */
int solve_js_at_source(const char *output, size_t at) {
    Scan z;
    Hole h;

    DCHECK(output != NULL, "the @S context-escape rung was asked about the lexical state of nothing");
    scan_begin(&z, output, strlen(output), at);
    DCHECK(at < z.n,
           "the @S context-escape rung was asked about an offset past the end of the sink's own argument — the "
           "caller found its marker INSIDE that string, so an offset outside it is one computed against a "
           "different string entirely");
    DCHECK((output[at] >= 'a' && output[at] <= 'z') || (output[at] >= 'A' && output[at] <= 'Z') ||
           (output[at] >= '0' && output[at] <= '9'),
           "the @S context-escape rung was asked about an offset whose byte is not ASCII alphanumeric — every "
           "scanner here reads that byte as an ordinary character of whatever state it is in, and a byte that "
           "could open a string, a comment or an escape would change the very scan being used to measure it. "
           "It is the same requirement SOLVE_JS_LOCATOR is built around; the fire marker satisfies it, and a "
           "caller passing anything else is addressing the scan with something that is not a marker");
    h = scan(&z);
    scan_end(&z);
    return h.st == JS_SOURCE;
}

/* The §12 state at `mark` (an ASCII alphanumeric offset) of `s`. */
static Hole state_at(const char *s, size_t mark) {
    Scan z;
    Hole h;

    scan_begin(&z, s, strlen(s), mark);
    h = scan(&z);
    scan_end(&z);
    return h;
}

/* `output` with the locator at `off` replaced by `ins` followed by `mark`, owned; `*at` is where `mark` stands. */
static char *substitute(const char *output, size_t off, const char *ins, size_t ins_n, const char *mark,
                        size_t *at) {
    size_t loclen = sizeof SOLVE_JS_LOCATOR - 1, n = strlen(output), mn = strlen(mark);
    char *t = reclaim_malloc(n - loclen + ins_n + mn + 1);

    CHECK(t != NULL, "solve_js: OOM substituting a payload into an eval witness");
    memcpy(t, output, off);
    memcpy(t + off, ins, ins_n);
    memcpy(t + off + ins_n, mark, mn);
    memcpy(t + off + ins_n + mn, output + off + loclen, n - off - loclen + 1);
    *at = off + ins_n;
    return t;
}

static int same_hole(Hole a, Hole b) { return a.st == b.st && a.esc == b.esc && a.owed == b.owed; }

/* One occurrence of the locator at `off`: does `payload` there leave the program as the original was, or
   inert behind a SingleLineComment? */
static int admits_at(const char *output, size_t off, const char *payload) {
    static const char mark[] = "apiclientjsmark";
    size_t pn = strlen(payload), at, i, k;
    Hole h0 = state_at(output, off), hi = h0;
    char *t;

    for (i = 1; i <= pn; i++) {
        t = substitute(output, off, payload, i, mark, &at);
        hi = state_at(t, at);
        free(t);
        if (!same_hole(hi, h0)) break;
    }
    if (i > pn) return 1;   /* every byte stayed in the hole's own state, so the page's suffix reads as before */
    /* The first byte that left the state must land between input elements, and the two after it must open a
       §12.4 SingleLineComment, which absorbs everything up to a LineTerminator: the rest of the payload and the
       page's own terminator for the literal. No LineTerminator may follow, in the payload or after the hole. */
    if (hi.st != JS_SOURCE || pn - i < 2 || memcmp(payload + i, SOLVE_JS_INERT_RESUME, 2) != 0) return 0;
    t = substitute(output, off, payload, i + 2, mark, &at);
    hi = state_at(t, at);
    free(t);
    if (hi.st != JS_COMMENT_LINE) return 0;
    for (k = i + 2; k < pn; k++)
        if (payload[k] == '\n' || payload[k] == '\r') return 0;
    for (k = off + sizeof SOLVE_JS_LOCATOR - 1; output[k]; k++) {
        size_t l = 0;
        if (is_lt(cp_at(output, strlen(output), k, &l))) return 0;
    }
    return 1;
}

int solve_js_admits(const char *output, const char *payload) {
    size_t loclen = sizeof SOLVE_JS_LOCATOR - 1;
    const char *p;

    DCHECK(output && payload && strstr(output, SOLVE_JS_LOCATOR),
           "the JS admissibility question was asked of no witness, no payload, or a witness without the locator");
    for (p = output; (p = strstr(p, SOLVE_JS_LOCATOR)) != NULL; p += loclen)
        if (!admits_at(output, (size_t)(p - output), payload)) return 0;
    return 1;
}
