#include "solver/engine.h"
/* The probe rows' shared half (test_forced_rows.h). */
#include <ctype.h>
#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/entry_point.h"
#include "solver/decide.h"
#include "solver/concolic.h"

/* The registered rows functions, sorted by their file; registration order breaks a tie. */
static struct { TfRowsFn fn; const char *file; } *g_tf_rows;
static size_t g_tf_rows_n, g_tf_rows_cap;

void tf_rows_register(TfRowsFn fn, const char *file) {
    size_t at;

    DCHECK(fn != NULL && file != NULL, "a rows function was registered without its function or its file");
    if (g_tf_rows_n == g_tf_rows_cap) {
        g_tf_rows_cap = g_tf_rows_cap ? g_tf_rows_cap * 2 : 64;
        g_tf_rows = realloc(g_tf_rows, g_tf_rows_cap * sizeof *g_tf_rows);
        CHECK(g_tf_rows != NULL, "test_forced: OOM registering a document's rows");
    }
    for (at = g_tf_rows_n; at > 0 && strcmp(g_tf_rows[at - 1].file, file) > 0; at--)
        g_tf_rows[at] = g_tf_rows[at - 1];
    g_tf_rows[at].fn = fn;
    g_tf_rows[at].file = file;
    g_tf_rows_n++;
}

size_t tf_rows_count(void) { return g_tf_rows_n; }

TfRowsFn tf_rows_at(size_t i) {
    DCHECK(i < g_tf_rows_n, "a rows function was asked for past the registered count");
    return g_tf_rows[i].fn;
}



/* Whether a line whose address begins with `prefix` was shown with witness mark `pinned` and, unless `prov` is
   NULL, provenance `prov`. */
int tf_seen_line(const char *prefix, const char *pinned, const char *prov) {
    for (int i = 0; i < g_tf_seen_n; i++)
        if (!strncmp(g_tf_seen[i].url, prefix, strlen(prefix)) && !strcmp(g_tf_seen[i].pinned, pinned) &&
            (!prov || !strcmp(g_tf_seen[i].prov, prov)))
            return 1;
    return 0;
}



int tf_seen_driven(const char *prefix, const char *driven) {
    for (int i = 0; i < g_tf_seen_n; i++)
        if (!strncmp(g_tf_seen[i].url, prefix, strlen(prefix)) && !strcmp(g_tf_seen[i].driven, driven)) return 1;
    return 0;
}

static int seen_is_unforced(const TfSeenLine *l) {
    return !strcmp(l->driven, PENDING_DRIVEN_NO) && !strcmp(l->pinned, PENDING_PINNED_NO) &&
           strcmp(l->prov, PENDING_PROVENANCE_FORCED) != 0;
}

int tf_seen_unforced(const char *prefix) {
    for (int i = 0; i < g_tf_seen_n; i++)
        if (!strncmp(g_tf_seen[i].url, prefix, strlen(prefix)) && seen_is_unforced(&g_tf_seen[i])) return 1;
    return 0;
}

/* Whether some request content the zone was shown holds both `address` and `entry`. */
int tf_seen_content(const char *address, const char *entry) {
    for (int i = 0; i < g_tf_content_n; i++)
        if (strstr(g_tf_content[i], address) && strstr(g_tf_content[i], entry)) return 1;
    return 0;
}



/* THE FOLD, WITH THE NAME KEPT. `ok` is the assertion, `what` is what it is about, and the FIRST failure is the
   one kept: a fold is a conjunction, so the first 0 is where the run stopped being right and everything after
   it is unconditioned on that. `why` is a LOCAL of the caller and not a static, because probes_eval runs at
   every sample of a live run — a static would pin the first sample's failure forever, and report a statement
   that had since become true. */
void fold_row(int *row, const char **why, int ok, const char *what) {
    /* A ROW THAT IS 0 AND CARRIES NO TEXT IS THE COUNT-WITH-NO-NAME-IN-IT THIS WHOLE MECHANISM EXISTS TO
       REFUSE, so it is caught at the fold rather than discovered as a blank column in a report. It matters
       most for a NESTED fold — a row whose clause is another row's boolean passes that row's OWN `why` up as
       the text, which is only sound because a 0 row always has one; this is where that is asserted. */
    DCHECK(ok || what != NULL,
           "a probe clause failed with no diagnostic: either a caller passed NULL for `what`, or it forwarded "
           "an inner row's `why` for an inner row that is 0 without having recorded one");
    if (ok) return;
    *row = 0;
    if (!*why) *why = what;
}



/* ─── ONE PARAM OF ONE ENDPOINT, READ OFF endpoint_json_array's OWN SHAPE ──────────────────────────────────
 *
 * A `strstr` over the whole result document cannot state a COUNT, and it cannot state WHICH endpoint carries
 * the byte it found, so a row written with one is a term that cannot fail. That is the objection these helpers
 * were written for, and THE MIRROR OF IT PUT THREE ROWS AT 0 FOR EVERY RUN THERE HAS EVER BEEN: a term that
 * cannot PASS. `hdr-seq`, `hdr-record` and `mp-escape` each spelled the assertion by hand as
 *     strstr(js, "\"bad\",\"validValues\":[\"threw\"]")
 * and endpoint_json_array writes `{"name":"bad","location":"query","validValues":["threw"]}` — the LOCATION
 * field sits between the two halves, so those six clauses matched nothing that file has ever emitted. Two of
 * the three rows name Web IDL conversions (§3.2.21 sequence<T>, §3.2.23 record<K, V>) that this engine builds
 * and drives (core/idl_iter.c, core/fetch/headers.c), so the 0 was read as an unbuilt capability and is not
 * about the engine at all.
 *
 * SO THE LAYOUT IS KNOWN IN EXACTLY ONE PLACE — here — AND THIS ASSERTS THAT IT STILL IS. A probe term that
 * silently stops matching is invisible: it reads 0, which is the same 0 as a real gap. The DCHECK below tells
 * the two apart at the origin, because a param whose `"name"` is present WITHOUT the `,"location":` that must
 * follow it is the emitter having moved under this reader and nothing else. */

/* ONE ENTRY of a validValues array, quote-aware — an escaped quote is a value's byte, not the entry's end, and
   a `]` inside a value is not the array's end either. `v` is a position inside the array; returns the position
   past the entry with [*pb, *pb + *pn) its raw JSON bytes, or NULL at the closing bracket. */
const char *param_value_next(const char *v, const char **pb, size_t *pn) {
    const char *b;

    while (*v == ',' || *v == ' ') v++;
    if (*v != '"') return NULL;          /* the ']' — or a shape endpoint_json_array does not write */
    b = ++v;
    for (; *v && *v != '"'; v++)
        if (*v == '\\' && v[1]) v++;
    if (*v != '"') return NULL;
    *pb = b;
    *pn = (size_t)(v - b);
    return v + 1;
}



/* ─── ONE RECORD'S OWN LAST BYTE — A NESTING SCAN, BECAUSE THE NEXT RECORD'S FIRST BYTES ARE NOT THIS ONE'S EDGE
 *
 * Locating a record's far edge by SEARCHING FOR THE NEXT ONE is wrong in two directions at once, and only the
 * first of them has an answer of that shape at all. Forwards, the span swallowed the next record's
 * `},{"method":"…",` preamble — bytes belonging to a different request. Backwards, THE LAST RECORD HAS NO NEXT
 * RECORD TO FIND, so its span was the whole remainder of the document: through the array's `]` and into
 * `securitySinks`, `pageErrors`, `pageErrorsRetracted` and every `_`-prefixed counter this document carries.
 * A row asking ONE endpoint whether it carries `64` (`/api/serdeep`), `121` (`/api/insertsteps`) or `448`
 * (`/api/bigparse`) is then answered by any counter whose decimal happens to contain those digits — and WHICH
 * record is last is the order the scheduler recorded them in, so the same row can pass on one schedule and
 * fail on another. That is a row that can pass WHILE THE ENGINE IS WRONG, which is worse than a row that
 * fails, and it is the one thing this file may never be: it is the only instrument that says whether the
 * solver found what it should.
 *
 * ONE SCAN FOR BOTH ARRAYS, BECAUSE THE DOCUMENT HAS TWO AND THEY HAD THE SAME DEFECT. `s_record` located an
 * @S entry's edge with `strstr(e + 1, ",{\"sink\":")` and fell back to `strlen` for the last entry, which is
 * this bug spelled a second time over a different producer. A private copy of a thing with exactly one correct
 * behaviour is one copy too many — the argument solve.c's own json_buf consolidation already made — so the
 * surface's NAME and the bytes that follow its array are PARAMETERS, and the crash below has an object rather
 * than a remedy with no site (CLAUDE.md §AN-ASSERT-THAT-NAMES-A-REMEDY: a shared helper reports its own line
 * for every caller, so what the caller is asking about has to travel with the call).
 *
 * THE EDGE IS A FACT ABOUT THIS RECORD AND IS READ OFF ITS OWN NESTING. `in` is a position INSIDE the record
 * and outside any string — the `"` of a key — and what the producer writes after it closes every bracket it
 * opens (endpoint_json_array: `"url":"…","provenance":"…","params":[…]`, then `,"headers":{…}` where there is
 * one, then `}`; solve_json_array: the sink's own fields, its `payloads`/`survivedBy`/`withdrawn` arrays and
 * its delivery object, then `}`). So the FIRST closer this scan meets at record depth IS the record's own
 * brace, whatever any value inside it spells.
 *
 * IT CANNOT BE FOOLED BY A VALUE, AND THAT IS A PROPERTY OF THE FORMAT RATHER THAN OF THIS FIXTURE. RFC 8259
 * §7 "Strings": "A string begins and ends with quotation marks. All Unicode characters may be placed within
 * the quotation marks, except for the characters that MUST be escaped: quotation mark, reverse solidus, and
 * the control characters (U+0000 through U+001F)." core/json_buf.c's json_buf_str writes exactly that, so a
 * `"` inside a value is always `\"`: the string state tracked here can never fall out of step with the
 * document's, and a `{`, `}`, `[` or `]` inside a value is never counted. That matters for an @S entry, whose
 * `poc` is an ATTACKER PAYLOAD this engine derived and may legitimately contain every one of them.
 * WHAT THE OLD SEARCHES WERE WRONG ABOUT WAS THE BOUND AND NOT THE MATCH, and saying otherwise would be an
 * over-claim: by that same escaping rule `"url":"` and `,{"sink":` carry unescaped quotes and so cannot occur
 * inside any VALUE either, which is the argument the readers below already make for their own needles. They
 * were wrong because a record's edge is not the next record's beginning — measured, not argued: run against a
 * two-record document, the endpoint search answers 1 for "/api/serdeep carries GET" when the only GET in the
 * document is the NEXT record's method, and the @S search answers 1 for "this parked sink carries
 * `\"resumed\":9`" when that 9 is result_cold_json's. The ONE thing a producer can still write that spells a
 * locator's pattern is a HEADER NAME, which endpoint_json_array passes through json_buf_str as a KEY — so an
 * endpoint carrying a header literally named `url` emits an unescaped `"url":"` inside its own record. That is
 * an exposure of the LOCATOR's pattern and not of this scan, which looks for no key at all.
 *
 * WHERE AN ARRAY ENDS IS ASSERTED FROM THE TWO PRODUCERS AND NOT PATTERN-MATCHED OFF THE OUTPUT. Each array's
 * own composer separates its records with a bare `,` and closes with `]`; solver/result.c's result_json then
 * composes the document as `{"facts":<rows>,"sets":<rows>,"fetchCallSites":<eps>,"securitySinks":…`. So a record's `}`
 * is followed by `,{` or by `]` plus the key `after_array` names, and by nothing else. That is the fact a span
 * may not reach past, it is stated nowhere else in this file, and a producer that changes either half crashes
 * HERE instead of silently handing every row below a span that is not a record. */
const char *emitted_rec_end(const char *in, const char *surface, const char *after_array) {
    const char *p = in;
    int depth = 0, instr = 0;

    DCHECK(surface != NULL && after_array != NULL,
           "a record edge was scanned without naming the surface it belongs to or the key that follows its "
           "array — both are what turn the asserts below into a crash somebody can act on");
    for (; *p; p++) {
        if (instr) {
            if (*p == '\\') {
                CHECKF(p[1] != '\0',
                       "a %s record's string value ends the result document on a reverse solidus — the escape "
                       "has no escapee, so this scan cannot know whether the next byte closes the string, and "
                       "every span it went on to hand out would be a guess", surface);
                p++;
                continue;
            }
            if (*p == '"') instr = 0;
            continue;
        }
        if (*p == '"') { instr = 1; continue; }
        if (*p == '{' || *p == '[') { depth++; continue; }
        if (*p != '}' && *p != ']') continue;
        if (depth > 0) { depth--; continue; }
        CHECKF(*p == '}',
               "a %s record closed with `]` at its own nesting depth — its composer writes every record as an "
               "OBJECT, so this scan is not standing where it believes it is and the span it would return "
               "begins inside one record and ends inside another", surface);
        break;
    }
    CHECKF(*p == '}',
           "a %s record is never closed anywhere in the result document — its composer writes a `}` for every "
           "record it opens, so a scan that walked to the end of the string would give this row a span running "
           "through the array's `]` and into whatever surfaces result_json composed after it, and the row "
           "would then be answerable by bytes belonging to none of its own", surface);
    DCHECKF(p[1] == ',' || p[1] == ']',
            "a %s record's closing `}` is followed by byte %d — its composer writes a bare `,` between records "
            "and a `]` after the last one, and nothing else, so this is not a record's edge and the span "
            "returned from here is not this record's",
            surface, (int)(unsigned char)p[1]);
    DCHECKF(p[1] != ',' || p[2] == '{',
            "a %s record is followed by a `,` that opens no further record — its composer writes that comma "
            "immediately before the next record's `{`, so a scan standing here has stopped inside some nested "
            "object and every span below it would begin in one record and end in another", surface);
    DCHECKF(p[1] != ']' || strncmp(p + 2, after_array, strlen(after_array)) == 0,
            "THE %s ARRAY DOES NOT END WHERE THIS READER BELIEVES IT DOES: its `]` is not followed by `%s`. "
            "solver/result.c's result_json composes the document as "
            "`{\"fetchCallSites\":<eps>,\"securitySinks\":<sinks>,\"securityRefires\":…`, so each array's close is "
            "followed by the next surface's key and by nothing else. THIS IS THE ASSERT THAT BOUNDS THE LAST "
            "RECORD: every other record is bounded by the one after it, and the last one is bounded only by "
            "where the array stops — which is why a far edge SEARCHED for rather than scanned ran off the end "
            "of the array and made a question about one record answerable by another surface's bytes",
            surface, after_array);
    return p;
}



/* EVERY MATCH OF ONE PATTERN, IN DOCUMENT ORDER. The pattern already carries `"url":"` and whatever the caller
   named after it, so this holds no opinion about whole-versus-prefix; `k` is its length, which is where each
   record's readable span begins. */
int emitted_records_by(const char *js, const char *pat, size_t k, EmittedRec *out, int cap) {
    const char *e = js, *end;
    int n = 0;

    DCHECK(out != NULL && cap > 0, "an endpoint statement was located with nowhere to put its records");
    while ((e = strstr(e, pat)) != NULL) {
        CHECKF(n < cap,
               "the address pattern `%s` matched more endpoint records than there are (grade, drive mark) pairs for "
               "one statement to be evidence at, so this walk would write past the caller's array. The "
               "surplus records differ by METHOD or by PARAM SET and are OTHER REQUESTS, which no row asking "
               "this address may be answered by — ask them apart", pat);
        out[n].at = e;
        out[n].b  = e + k;
        /* THIS record's own closing brace — never the next record's first bytes. `e` is the `"` opening this
           record's `"url"` key, which is inside the record and outside any string, and the endpoints array is
           what result_json writes `,"securitySinks":` immediately after. */
        end = emitted_rec_end(e, "endpoint", ",\"securitySinks\":");
        CHECKF(end > out[n].b,
               "the address pattern `%s` located an endpoint record whose closing brace stands at or before "
               "its own `url` — the span every reader below is asked inside would be empty or inverted, and "
               "an inverted one is a length no bound in this file can refuse", pat);
        out[n].n  = (size_t)(end - out[n].b);
        e = end;
        n++;
    }
    return n;
}



/* THE GRADE ONE RECORD IS EVIDENCE AT, read off the field endpoint_json_array writes IMMEDIATELY after the
   address and inside this record's own span. A url cannot contain the key's bytes unescaped — json_buf_str
   escapes an embedded quote — so the first occurrence at or after this record's `"url":"` is this record's.
   A CHECK because the field is written unconditionally (solver/endpoint.c) and because the grade is the whole
   of what tells two records of one address apart: a reader that cannot find it cannot say whether an address
   names one statement's arms or two different requests, which is the question every row below rests on. */
const char *emitted_rec_grade(const EmittedRec *r, size_t *n) {
    static const char key[] = ",\"provenance\":\"";
    const char *g = strstr(r->at, key), *q;

    CHECK(g != NULL && g < r->b + r->n,
          "an endpoint record carries no `provenance` inside its OWN extent — the span ends at this record's "
          "closing brace (emitted_rec_end), so a grade found past it belongs to another record or to another "
          "surface entirely. endpoint_json_array writes that field unconditionally and immediately after the "
          "url, and it is what tells one statement's arms apart from two different requests at one address");
    g += sizeof key - 1;
    q = memchr(g, '"', (size_t)(r->b + r->n - g));
    CHECK(q != NULL, "an endpoint record's `provenance` string is not terminated inside the record");
    *n = (size_t)(q - g);
    return g;
}



/* …and whose act the record is, the `driven` boolean endpoint_json_array writes right after the grade: 1 or 0.
   The second half of what tells one statement's records apart (a drive and the page reach one statement). */
int emitted_rec_driven(const EmittedRec *r) {
    static const char key[] = ",\"driven\":";
    const char *d = strstr(r->at, key);

    CHECK(d != NULL && d < r->b + r->n,
          "an endpoint record carries no `driven` inside its OWN extent — endpoint_json_array writes it "
          "unconditionally after the provenance");
    d += sizeof key - 1;
    CHECK(!strncmp(d, "true", 4) || !strncmp(d, "false", 5),
          "an endpoint record's `driven` is not a JSON boolean");
    return *d == 't';
}



/* THESE RECORDS ARE ONE STATEMENT'S ARMS AND NOT SEVERAL REQUESTS — the assert that makes a set answerable.
   `what` is the address or prefix the row named, so the crash has an object rather than a remedy with none. */
void emitted_recs_one_statement(const EmittedRec *r, int n, const char *what) {
    int i, j;

    for (i = 1; i < n; i++)
        for (j = 0; j < i; j++) {
            size_t an, bn;
            const char *ga = emitted_rec_grade(&r[i], &an), *gb = emitted_rec_grade(&r[j], &bn);

            DCHECKF(an != bn || memcmp(ga, gb, an) != 0 || emitted_rec_driven(&r[i]) != emitted_rec_driven(&r[j]),
                    "two endpoint records at `%s` carry the SAME provenance grade `%.*s` and the same drive mark, "
                    "so that address names a SET OF REQUESTS rather than one statement's arms — every question "
                    "asked through it would be answered by whichever member carries the bytes. "
                    "solver/endpoint.c's same_identity tells one statement's records apart BY GRADE AND DRIVE "
                    "MARK, so a repeat means these two differ by METHOD or by PARAM SET: ask them apart", what,
                    (int)an, ga);
        }
}



/* EVERY RECORD OF THE STATEMENT AT `url`. */
int emitted_records(const char *js, const char *url, EmittedRec *out, int cap) {
    char pat[160];
    int k = snprintf(pat, sizeof pat, "\"url\":\"%s\"", url), n;

    CHECK(k > 0 && (size_t)k < sizeof pat,
          "an endpoint row's url pattern did not fit its buffer — a truncated pattern matches a PREFIX of the "
          "address, so the row would read a field out of some other endpoint's record");
    n = emitted_records_by(js, pat, (size_t)k, out, cap);
    emitted_recs_one_statement(out, n, url);
    return n;
}



/* EVERY RECORD OF THE ONE STATEMENT WHOSE ADDRESS BEGINS WITH `prefix` — for the statement whose LAST SEGMENT
   is the thing under test, so the row cannot name the whole address without writing the answer into the
   question. `/api/addnum/v1000000` and `/api/addnum/v19200998080` are the two spellings §13.15.3 step 1.c
   decides between, and path_scan re-spells whichever one it got into a template whose hole it NAMES out of the
   concolic's display shape — a name nothing outside a run can predict. So the prefix is the only part of the
   address a row may state.
   THE ONE-ADDRESS CHECK IS THE WHOLE OF WHAT MAKES THIS A LOCATOR AND NOT A `strstr`, AND IT IS OVER THE
   ADDRESS RATHER THAN OVER THE COUNT. Two matches are two ARMS when their addresses agree and two STATEMENTS
   when they do not, and only the second is a set a row must stop answering — an earlier form of this check
   counted records instead, so it refused the arms and offered two remedies neither of which exists for them:
   two records of one address cannot be named apart by any fixture edit (they are one `fetch`), and asking the
   whole address reaches both exactly as the prefix does. It is asserted here rather than declared at the call,
   for the reason the `probegate:prefix` marker is CHECKED rather than obeyed: the day a second STATEMENT
   shares the prefix, the row must stop answering instead of quietly widening. */
int emitted_records_prefixed(const char *js, const char *prefix, EmittedRec *out, int cap) {
    char pat[160];
    int k = snprintf(pat, sizeof pat, "\"url\":\"%s", prefix), n, i;

    CHECK(k > 0 && (size_t)k < sizeof pat,
          "an endpoint row's url PREFIX pattern did not fit its buffer — a truncated prefix matches a shorter "
          "address than the row named, which is a wider set and not a smaller one");
    n = emitted_records_by(js, pat, (size_t)k, out, cap);
    for (i = 1; i < n; i++) {
        /* `at + 7` is the address's first byte, past `"url":"`, and it runs to the quote that closes it —
           which json_buf_str never writes unescaped inside a string, so that quote is the address's end. */
        const char *a = out[0].at + 7, *b = out[i].at + 7;
        const char *ea = strchr(a, '"'), *eb = strchr(b, '"');

        CHECK(ea != NULL && eb != NULL, "an endpoint record's url string is not terminated");
        DCHECKF((size_t)(ea - a) == (size_t)(eb - b) && memcmp(a, b, (size_t)(ea - a)) == 0,
                "an address PREFIX matched two DIFFERENT endpoint addresses, `%.*s` and `%.*s`, so the row "
                "asking through it names a SET OF STATEMENTS rather than one — every question below it would "
                "be answered by whichever statement carries the bytes. Extend the prefix until it names one "
                "address; naming the RECORDS apart is not the remedy here, because two records of ONE address "
                "are one fetch's derived and forced arms and no fixture edit separates them",
                (int)(ea - a), a, (int)(eb - b), b);
    }
    emitted_recs_one_statement(out, n, prefix);
    return n;
}



/* DOES ANY RECORD OF THE STATEMENT AT `url` CARRY `needle` — the scope a row whose claim is (this endpoint,
   this token) and no finer. It is what the two-column probe table needs and the whole-document `strstr` it
   replaced could not give: the cross-STATEMENT axis is gone by construction, because no byte of another
   statement's record is in the range. It remains a substring test WITHIN this statement, so a row that can say
   WHICH PARAM carries the value says so through param_value_is instead — a claim about a value is not a claim
   about a record. */
/* Whether `r`, its assumptions written out (rec_stated), holds every one of `x` and `y` (NULL for none). */
static int rec_stated_holds(const char *js, const EmittedRec *r, const char *x, const char *y) {
    size_t m;
    char *b = rec_stated(js, r, &m);
    int ok = memmem(b, m, x, strlen(x)) != NULL && (!y || memmem(b, m, y, strlen(y)) != NULL);

    free(b);
    return ok;
}
int emitted_record_has(const char *js, const char *url, const char *needle) {
    return emitted_record_has_both(js, url, needle, NULL);
}



/* Does the statement at `url` have a record at the provenance `grade` that carries `needle` — a claim about one
   arm's record, for a row whose subject is the grade itself (a page only a forced arm reaches is `forced`, and
   the same address at another grade is the defect). */
int emitted_record_graded_has(const char *js, const char *url, const char *grade, const char *needle) {
    EmittedRec r[EMITTED_REC_MAX];
    size_t gm = strlen(grade), gn;
    int n = emitted_records(js, url, r, EMITTED_REC_MAX), i;

    for (i = 0; i < n; i++) {
        const char *g = emitted_rec_grade(&r[i], &gn);

        if (gn == gm && memcmp(g, grade, gm) == 0 && rec_stated_holds(js, &r[i], needle, NULL)) return 1;
    }
    return 0;
}



/* Does ONE record of the statement at `url` carry both `a` and `b` — a claim joining two of one arm's facts
   (a value and the timeline kind that produced it), which two separate scoped tests cannot make. */
int emitted_record_has_both(const char *js, const char *url, const char *a, const char *b) {
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records(js, url, r, EMITTED_REC_MAX), i;

    for (i = 0; i < n; i++)
        if (rec_stated_holds(js, &r[i], a, b)) return 1;
    return 0;
}



/* The method of the record whose `"url"` key begins at `u`, its length into `*len`: the record opens at the
   nearest `{"identity":"` before `u`, never at the nearest brace, since a method that is a shape spells its
   holes in braces; an identity is novelty_id_spell's text, which holds no quote. */
const char *emitted_record_method_at(const char *js, const char *u, size_t *len) {
    const char *o, *m;

    for (o = u; o > js && strncmp(o, "{\"identity\":\"", 13) != 0; o--) { }
    m = strncmp(o, "{\"identity\":\"", 13) == 0 ? strchr(o + 13, '"') : NULL;
    DCHECK(m && strncmp(m, "\",\"method\":\"", 12) == 0 && u >= m + 14 && u[-1] == ',' && u[-2] == '"',
           "endpoint_row_json writes a record whose `\"url\"` is not immediately preceded by `\"identity\"` "
           "and then `\"method\"`, the fields this reader reads, so every method probe reads 0 for a reason "
           "that is not about what the engine recorded");
    *len = (size_t)(u - 2 - (m + 12));
    return m + 12;
}



/* ONE ENDPOINT'S REQUEST METHOD — the one field of a record that no reader above can reach, because it is the
   one field that sits BEFORE the address. endpoint_row_json writes `{"identity":..,"method":..,"url":..`
   (solver/endpoint.c), and an `EmittedRec`'s readable span deliberately begins PAST the url because an address
   is not an observation — so the method is outside every scope this file could state, and a row about it had
   no spelling but a whole-document one.
   THAT WHOLE-DOCUMENT SPELLING IS A COLLISION THE WHOLE-JSON RULE CANNOT SEE, WHICH IS WHY THIS IS A READER AND
   NOT A LONGER `strstr`. `strstr(js, "\"POST\"")` is a needle whose own two quote bytes are token boundaries,
   so the containment axis rules it safe and is right to: nothing CONTAINS it. It is answered instead by
   EQUALITY, from every other POST record in the document — and this fixture emits several — so the clause that
   read "this request was recorded as a POST" was satisfied by any POST anywhere, whatever method this one
   carried. A token that many records emit is a join defect and not a containment one.
   THE WALK BACK IS WHAT MAKES IT AN ASSERTION RATHER THAN A LONGER PATTERN. Spelling the pair as one
   `snprintf("\"method\":\"%s\",\"url\":\"%s\"")` matches exactly and says nothing when it does not: a wrong
   method and an emitter that moved the field read the same 0. Locating the record by its address and then
   requiring the field to be there is what tells those apart at the origin.
   ASKED OF EVERY ARM OF THE STATEMENT, for the reason the banner above gives: a verb is a fact about what the
   `fetch` IS, and which of its arms happened to be emitted first is not a fact about the verb. */
int emitted_record_method(const char *js, const char *url, const char *method) {
    EmittedRec r[EMITTED_REC_MAX];
    size_t n = strlen(method);
    int cnt = emitted_records(js, url, r, EMITTED_REC_MAX), i;

    for (i = 0; i < cnt; i++) {
        size_t vn;
        const char *v = emitted_record_method_at(js, r[i].at, &vn);

        if (vn == n && memcmp(v, method, n) == 0) return 1;
    }
    return 0;
}



/* The first byte INSIDE one param's validValues array WITHIN ONE RECORD, or NULL when that record does not
   carry the param. The record is the CALLER'S because a statement has several and each reader below walks
   them: a param whose value one arm computed is on that arm's record and on no other. */
const char *param_values_in(const EmittedRec *r, const char *pname) {
    char pat[160];
    const char *e = r->b, *end = r->b + r->n, *p, *v;

    snprintf(pat, sizeof pat, "\"name\":\"%s\",\"location\":", pname);
    p = strstr(e, pat);
    if (!p || p >= end) {
        snprintf(pat, sizeof pat, "\"name\":\"%s\"", pname);
        p = strstr(e, pat);
        /* a member of the record's body (solver/body_node.h), which holds no param of that name */
        while (p && (!strncmp(p + strlen(pat), ",\"type\":", 8) || !strncmp(p + strlen(pat), ",\"nameSpans\":", 13)))
            p = strstr(p + 1, pat);
        DCHECK(!p || p >= end,
               "endpoint_json_array writes a param object this reader cannot parse: the `\"name\"` is there and "
               "the `,\"location\":` that must follow it is not, so every probe term over this param's values "
               "reads 0 for a reason that is not about the engine");
        return NULL;
    }
    v = strstr(p, "\"validValues\":[");
    DCHECK(v != NULL && v < end,
           "a param object carried a name and a location and no validValues array — endpoint_json_array emits "
           "all three of them unconditionally");
    if (!v || v >= end) return NULL;
    return v + strlen("\"validValues\":[");
}



/* HOW MANY VALUES ONE PARAM OF ONE STATEMENT CARRIES — for a row whose claim is about one ("this param carries
   more than one value, therefore the walk forked instead of deciding a bound"). 0 = no such endpoint, or no
   such param on it. Summed over the statement's records, because a second value reached by a second ARM is
   exactly the fork such a row is about and a per-record count could not see it. */
int param_value_count(const char *js, const char *url, const char *pname) {
    EmittedRec r[EMITTED_REC_MAX];
    const char *v, *b;
    size_t n;
    int cnt = emitted_records(js, url, r, EMITTED_REC_MAX), i, k = 0;

    for (i = 0; i < cnt; i++)
        for (v = param_values_in(&r[i], pname); v && (v = param_value_next(v, &b, &n)) != NULL; ) k++;
    return k;
}



/* ONE PARAM OF ONE STATEMENT CARRIES `val` AS ONE OF ITS VALUES, MATCHED WHOLE — the primitive a MERGED param
   needs and the one this file did not have. `_only` is the wrong instrument wherever the fixture SAYS the
   param carries several values (a fork's two arms reaching the sink is the headline claim of this document,
   not a finding against it) — and whether those arms land in ONE record or in one per provenance grade is
   solver/endpoint.c's business and not a row's, which is why this asks the STATEMENT and not a record.
   Whole-entry equality is what "this arm emitted" means, and it is the
   ONLY primitive over a param's values here: the containment twin that used to stand beside it is gone,
   because a containment test cannot fail for exactly the two things a probe most needs to refuse. An arm that
   emitted `adminX` satisfies a claim about `admin`; and — the one that is not obvious and is why every
   surviving caller is an equality — a DERIVED unknown's display shape is composed OVER its operand's
   (`"%s.%s()"` and `"%s.%s"`, solver/concolic.c), so a claim about a SOURCE is satisfied by any value derived
   from that source, and the control asking for the bare source and the row asking for what a member did to it
   read the same 1. A row whose claim really is about a substring of a RECORD says so through emitted_record_has,
   which names the scope it is asking in; there is no substring reader over a VALUE.
   The escape check is `param_value_only_all`'s and is here for the same reason — a `val` needing a JSON escape is
   being compared against a spelling json_buf_str never writes, which reads as a row stuck at 0.
   IT IS A QUESTION ASKED OF THE COUNTER BELOW AND NOT A SECOND WALK, because "is this value here" and "how
   many times is it here" over one array is one question with two answers, and two right answers to one
   question is the shape that drifts. */

int page_verdict(const char *js, const char *url, const char *name) {
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records(js, url, r, EMITTED_REC_MAX), i, ok = 0;
    size_t m = strlen(name), gn;
    const char *p, *g;

    for (i = 0; i < n; i++) {
        g = emitted_rec_grade(&r[i], &gn);
        if (gn == 6 && memcmp(g, "forced", 6) == 0) continue;
        for (p = r[i].b; p + m + 3 <= r[i].b + r[i].n; p++) {
            if (memcmp(p, name, m) != 0) continue;
            if (memcmp(p + m, "BAD", 3) == 0) return 0;
            if (memcmp(p + m, "OK", 2) == 0) ok = 1;
        }
    }
    return ok;
}

int body_field_is(const char *js, const char *url, const char *name, const char *text) {
    char member[160], known[160];

    snprintf(member, sizeof member, "{\"name\":\"%s\",\"type\":\"string\",\"spans\":[{\"text\":\"%s\"}]", name, text);
    snprintf(known, sizeof known, "{\"name\":\"%s\",\"type\":\"number\",\"spans\":[{\"text\":\"%s\"}]", name, text);
    return emitted_record_has(js, url, member) || emitted_record_has(js, url, known);
}

/* Whether `r`'s param `pname` has `val` among its values. */
static int rec_holds(const EmittedRec *r, const char *pname, const char *val) {
    const char *v = param_values_in(r, pname), *b;
    size_t n, m = strlen(val);

    while (v && (v = param_value_next(v, &b, &n)) != NULL)
        if (n == m && memcmp(b, val, m) == 0) return 1;
    return 0;
}

typedef enum { REC_ASSUMES_NOTHING, REC_ASSUMES_ENVIRONMENT, REC_ASSUMES_OTHER } RecAssumes;

/* Row `n` of the document's table whose rows begin `{"<name>":<n>,`, past that number and its comma. */
static const char *rows_numbered(const char *js, const char *name, long n) {
    char pat[48];
    int k = snprintf(pat, sizeof pat, "{\"%s\":%ld,", name, n);
    const char *p;

    CHECK(k > 0 && (size_t)k < sizeof pat, "a table row's pattern did not fit its buffer");
    p = strstr(js, pat);
    CHECKF(p != NULL, "the result document names %s %ld and states no such row", name, n);
    return p + k;
}

/* The number at `p`, or 0 for `null`; `*end` is past it. */
static long set_number(const char *p, const char **end) {
    char *e;
    long n;

    if (!strncmp(p, "null", 4)) { *end = p + 4; return 0; }
    n = strtol(p, &e, 10);
    CHECK(e > p && n > 0, "a set of assumptions is named by neither a number nor null");
    *end = e;
    return n;
}

/* What the worlds of `r` assume, from its `assumes`, one set of assumptions a world: nothing where some set is empty, an
   environment fact where every set's chain names one. */
static RecAssumes rec_assumes(const char *js, const EmittedRec *r) {
    static const char key[] = "\"assumes\":[", env[] = "\"kind\":\"environment-arm\"";
    const char *p = strstr(r->b, key), *end = r->b + r->n;
    int all = 1, any = 0;

    CHECK(p != NULL && p < end, "an endpoint record carries no `assumes`, which endpoint_json_array writes for each");
    for (p += sizeof key - 1; *p != ']'; p += *p == ',') {
        long set = set_number(p, &p);
        int has = 0;

        if (!set) return REC_ASSUMES_NOTHING;
        any = 1;
        while (set && !has) {
            const char *at, *row = rows_numbered(js, "set", set) + 7, *fact;

            set = set_number(row, &at);
            fact = rows_numbered(js, "fact", strtol(at + 8, NULL, 10));
            has = !strncmp(fact, env, sizeof env - 1);
        }
        all &= has;
    }
    return all && any ? REC_ASSUMES_ENVIRONMENT : REC_ASSUMES_OTHER;
}

/* States a refused value once a process, on the line a red row's reader looks for beside it. */
static void refused(const char *url, const char *pname, const char *val) {
    static char **seen;
    static size_t n, cap;
    char line[512];

    snprintf(line, sizeof line, "%s %s=%s", url, pname, val);
    for (size_t i = 0; i < n; i++)
        if (!strcmp(seen[i], line)) return;
    if (n == cap) {
        cap = cap ? cap * 2 : 16;
        seen = realloc(seen, cap * sizeof *seen);
        CHECK(seen != NULL, "out of memory recording a refused value");
    }
    seen[n] = strdup(line);
    CHECK(seen[n] != NULL, "out of memory recording a refused value");
    n++;
    printf("@REFUSED %s: only a world that assumes an environment fact sent it so far. A row about what the engine computed "
           "reads param_unforced_is, one about that arm param_env_arm_is\n", line);
    fflush(stdout);
}

int param_value_is(const char *js, const char *url, const char *pname, const char *val) {
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records(js, url, r, EMITTED_REC_MAX);

    if (param_value_count_of(js, url, pname, val) == 0) return 0;
    for (int i = 0; i < n; i++)
        if (rec_holds(&r[i], pname, val) && rec_assumes(js, &r[i]) != REC_ASSUMES_ENVIRONMENT) return 1;
    refused(url, pname, val);
    return 0;
}

int param_env_arm_is(const char *js, const char *url, const char *pname, const char *val) {
    return param_value_count_of(js, url, pname, val) > 0;
}

static int hex_digit(char c) {
    return c >= '0' && c <= '9' ? c - '0' : (c | 0x20) >= 'a' && (c | 0x20) <= 'f' ? (c | 0x20) - 'a' + 10 : -1;
}

/* Whether the `n` bytes at `q`, a query's value, are `val`, as they stand or percent-decoded. */
static int query_value_is(const char *q, size_t n, const char *val) {
    size_t i, m = strlen(val), k = 0;

    if (n == m && memcmp(q, val, n) == 0) return 1;
    for (i = 0; i < n; i++, k++) {
        int c = (unsigned char)q[i];

        if (c == '%' && i + 2 < n && hex_digit(q[i + 1]) >= 0 && hex_digit(q[i + 2]) >= 0) {
            c = hex_digit(q[i + 1]) * 16 + hex_digit(q[i + 2]);
            i += 2;
        }
        if (k >= m || (unsigned char)val[k] != c) return 0;
    }
    return k == m;
}

int param_unforced_is(const char *js, const char *url, const char *pname, const char *val) {
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records(js, url, r, EMITTED_REC_MAX), i;
    size_t m = strlen(pname), gn;

    for (i = 0; i < n; i++) {
        const char *g = emitted_rec_grade(&r[i], &gn);

        if ((gn != 6 || memcmp(g, "forced", 6) != 0) && rec_assumes(js, &r[i]) == REC_ASSUMES_NOTHING &&
            rec_holds(&r[i], pname, val))
            return 1;
    }
    for (i = 0; i < g_tf_seen_n; i++) {
        const char *u = g_tf_seen[i].url, *path = strstr(u, "://"), *q;

        path = path != NULL && url[0] == '/' ? strchr(path + 3, '/') : u;
        if (path == NULL || strncmp(path, url, strlen(url)) != 0 || path[strlen(url)] != '?' ||
            !seen_is_unforced(&g_tf_seen[i]))
            continue;
        for (q = path + strlen(url); *q == '?' || *q == '&'; q += strcspn(q, "&#")) {
            q++;
            if (strncmp(q, pname, m) == 0 && q[m] == '=' && query_value_is(q + m + 1, strcspn(q + m + 1, "&#"), val))
                return 1;
        }
    }
    return 0;
}



/* HOW MANY OF ONE PARAM'S VALUE ENTRIES ARE `val` — summed over the statement's records for the reason
   `param_value_count` is, that an arm told apart by its provenance grade lands on its OWN record.
   WHAT THE COUNT BUYS THAT THE BOOLEAN CANNOT IS THE THIRD STATE, and it is the state a two-armed claim is
   most often actually in. A param carrying one arm's literal ALONE and one carrying that literal ALONGSIDE
   something else read the same 1 from `param_value_is` and the same 0 from a `both arms` conjunction — so a
   ladder built out of those two primitives prints "only one arm reached the sink" for both, and they take
   OPPOSITE work: one is a gate that was DECIDED (a branch that never forked, which is what §Solver-half
   forbids for server-injected absent state) and the other is a gate that FORKED whose sibling's value never
   became a literal (a concretization failure, one mechanism further on, with the fork working). Neither the
   total nor the membership test can separate them; the difference is entries that are NEITHER literal, which
   is this count subtracted from `param_value_count` and has no other spelling in this file. */
int param_value_count_of(const char *js, const char *url, const char *pname, const char *val) {
    EmittedRec r[EMITTED_REC_MAX];
    const char *v, *b, *c;
    size_t n, m = strlen(val);
    int cnt, i, k = 0, plain = 1;

    for (c = val; *c; c++)
        if (*c == '"' || *c == '\\' || (unsigned char)*c < 0x20) plain = 0;
    DCHECK(plain, "a probe's expected param value carries a byte json_buf_str escapes, so it is being compared "
                  "against a spelling the emitter never writes");
    cnt = emitted_records(js, url, r, EMITTED_REC_MAX);
    for (i = 0; i < cnt; i++)
        for (v = param_values_in(&r[i], pname); v && (v = param_value_next(v, &b, &n)) != NULL; )
            if (n == m && memcmp(b, val, m) == 0) k++;
    return k;
}



/* MEMBERSHIP IN ONE OF THE RESULT DOCUMENT'S TWO DISJOINT PAGE-ERROR ARRAYS, SCOPED TO THE ARRAY — because
   the two carry OPPOSITE claims about the same message and a whole-document `strstr` cannot tell them apart.
   solver/result.c composes `pageErrors` from the messages with a STANDING occurrence and `pageErrorsRetracted`
   from the ones with none and at least one retracted, and their disjointness is the whole reason an empty one
   is readable — so a probe that asked the document rather than the array would read the same 1 for "the page
   raised this" and "this engine named it and took it back".
   IT WALKS THE JSON RATHER THAN LOOKING FOR THE CLOSING BRACKET, and that is not fastidiousness: a page-error
   message is a description plus §8.1.4.6 "Runtime script errors"' first two backtrace frames, which
   result_error_text appends inside `[` and `]` — so the `]` a naive scan would stop at is INSIDE the first
   element of the array, and every message after it would read absent. The scan tracks the string state and
   its escapes and stops at the first `]` outside one, which is the array's own end.
   THE FIELD'S ABSENCE IS ASSERTED AND NOT RETURNED AS A 0. result_json writes both keys unconditionally, so a
   missing one is a producer contract that has changed under a reader that would otherwise report every one of
   these rows as a fact about the page. */
int tf_err_listed(const char *js, const char *field, const char *tok) {
    char pat[64];
    const char *p;
    size_t tn = strlen(tok);
    int instr = 0;
    int k = snprintf(pat, sizeof pat, "\"%s\":[", field);

    CHECK(k > 0 && (size_t)k < sizeof pat,
          "a page-error array's key did not fit this reader's buffer — a truncated pattern matches a PREFIX of "
          "the key, and `pageErrors` is a prefix of `pageErrorsRetracted`, so the row would read the wrong "
          "array and report the opposite claim");
    p = strstr(js, pat);
    DCHECKF(p != NULL, "the result document carries no `%s` array — solver/result.c writes it unconditionally "
                       "beside its sibling, so a reader that answered 0 here would be reporting its own "
                       "absence as a statement about the page", field);
    if (!p) return 0;
    for (p += k; *p; p++) {
        if (!instr) {
            if (*p == ']') return 0;   /* the array's own end: the token is not in it */
            if (*p == '"') instr = 1;
            continue;
        }
        if (*p == '\\' && p[1]) { p++; continue; }
        if (*p == '"') { instr = 0; continue; }
        if (!strncmp(p, tok, tn)) return 1;
    }
    return 0;
}



/* 0 = the frontier has DRAINED (no member left to run); 1 = live, and some member has never been handed the
   thread; 2 = live, and every member has been handed it at least once.
   `vis_max` RIDES ALONG AND IS A DIFFERENT QUESTION FROM THE STATE, which is why it is an out-param rather
   than folded into the return: the state is about who has been SERVED, and `visits` is about who has
   FINISHED something (flow.h — "a count of COMPLETED UNITS OF WORK AND NOT A CLOCK"). A frontier can be
   entirely served and finish nothing, and those take opposite work. */
int probe_frontier_state(long *never, long *members, long long *vis_max) {
    DCHECK(g_probe_frontier_gen != 0,
           "a probe row asked how much of the frontier has never been handed the thread before any table had "
           "taken that reading — the answer would be a zeroed struct, which reads as `the frontier drained "
           "and nobody was starved` and is the strongest of the three verdicts this rung exists to withhold");
    *never = g_probe_frontier.never_picked;
    *members = g_probe_frontier.members;
    *vis_max = (long long)g_probe_frontier.vis_max;
    if (g_probe_frontier.members == 0) return 0;
    return g_probe_frontier.never_picked > 0 ? 1 : 2;
}



void fork_row_impl(const char *js, int *row, const char **why,
                          const char *url, const char *pname, const char *subject,
                          const char *const *worlds, int nworlds, char *buf, size_t bufsz)
{
    char q[128];
    long never = 0, members = 0;
    long long vis_max = 0;
    int state = probe_frontier_state(&never, &members, &vis_max);
    int i;

    DCHECK(nworlds >= 2, "a fork row was declared with fewer than two worlds — a row naming one world makes no "
                         "two-world claim and cannot say that a sibling was lost, so it must not be spelled as "
                         "one; give it the worlds it asserts or use fold_row directly");
    DCHECK(strlen(url) + 3 <= sizeof q,
           "a fork row's endpoint does not fit the quoted-URL needle buffer — raise q[] here rather than "
           "shortening the endpoint, which is what the emitted record is keyed by");
    snprintf(q, sizeof q, "\"%s\"", url);
    if (!strstr(js, q)) {
        *row = 0;
        if (!*why) {
            /* A DIAGNOSTIC CUT IN HALF IS THE FOLDED ANSWER THIS TABLE EXISTS TO REFUSE, one level below
               probes_report's own room CHECK — and it is a DCHECK rather than a CHECK because `snprintf`
               bounds the write, so a release build loses a clause where the caller's buffer there would lose
               bytes it does not own. Nothing announces a cut: the row still prints, still names the endpoint,
               and drops whichever clause ran past the end. On THIS message the clause that runs past the end
               is the LAST one, and the last clause is the whole of how a reader tells "this run never got
               here" from "this world was lost" — so a silent cut deletes exactly the distinction the row
               exists to make, which is three states behind one answer arriving through the sentence written
               to separate them.
               THE RETURN VALUE IS THE LENGTH THE MESSAGE WANTED, so the assert is about the DECLARATION and
               not about the text: a `subject` too long for fr_why_[] is either a subject to shorten or a
               buffer to raise, and the abort stands at the row that asked. */
            /* …AND THE SCHEDULE IS NOW MEASURED RATHER THAN INFERRED. The tail of this message used to tell
               the reader to compare this row against the other multi-world rows and decide by eye whether the
               run had stopped — an inference over a table, held in a file that cannot check it, when the
               frontier's own standing is one call away. */
            int k = snprintf(buf, bufsz,
                     "NOT REACHED: there is no %s record at all, so this run did not answer the statement. "
                     "That is the SCHEDULE and says nothing about %s — and the schedule is measured here "
                     "rather than inferred from the other rows: %ld of this frontier's %ld members have never "
                     "once been handed the thread",
                     url, subject, never, members);

            DCHECK(k > 0 && (size_t)k < bufsz,
                   "a fork row's NOT-REACHED diagnostic did not fit its buffer and was CUT — the tail of this "
                   "message is what says how to read the 0, so what survived is a row naming an endpoint and "
                   "no longer naming the two states it separates; shorten the row's `subject` or raise "
                   "fr_why_[] in FORK_ROW");
            *why = buf;
        }
        return;
    }
    for (i = 0; i < nworlds; i++) {
        if (param_env_arm_is(js, url, pname, worlds[i])) continue;
        *row = 0;
        if (!*why) {
            /* The same assert, for the same reason, over the message whose last clause is the SUBJECT itself:
               a cut here leaves a row saying a world was lost and no longer saying lost from WHAT.
               THREE MESSAGES FOR THE THREE STATES, and the SUBJECT is the object of exactly one of them —
               see probe_frontier_state for why naming it in the other two was a diagnosis the run could not
               make. The strongest sentence is the DRAINED one and it is the only one that says LOST. */
            int k = state == 0
                ? snprintf(buf, bufsz,
                     "the statement RAN and %s's `%s` never carried `%s`: THAT WORLD WAS LOST — this frontier "
                     "has DRAINED, so nothing is left that could still produce it and the sibling ran without "
                     "surviving %s", url, pname, worlds[i], subject)
                : state == 1
                ? snprintf(buf, bufsz,
                     "the statement RAN and %s's `%s` never carried `%s` — AND THIS RUN CANNOT SAY WHY: %ld of "
                     "this frontier's %ld members have never once been handed the thread (the furthest member "
                     "has completed %lld units of work), so the flow carrying that world may be one of them. "
                     "This is NOT evidence about %s, which is named only where the never-picked count is 0",
                     url, pname, worlds[i], never, members, vis_max, subject)
                : snprintf(buf, bufsz,
                     "the statement RAN and %s's `%s` never carried `%s` — and this frontier is STILL LIVE: "
                     "each of its %ld members has been handed the thread at least once, so nothing is starved, "
                     "but the furthest of them has completed only %lld units of work, so the arm carrying that "
                     "world may be short of its own sink. It becomes a statement about %s when the frontier "
                     "drains", url, pname, worlds[i], members, vis_max, subject);

            DCHECK(k > 0 && (size_t)k < bufsz,
                   "a fork row's LOST-WORLD diagnostic did not fit its buffer and was CUT — the `subject` is "
                   "the tail of this message, so what survived names the world that is missing and not the "
                   "statement it is missing from; shorten the row's `subject` or raise fr_why_[] in FORK_ROW");
            *why = buf;
        }
    }
}



/* EVERY VALUE ENTRY OF ONE PARAM OF ONE STATEMENT IS `val` — the claim the three rows above were trying to
   make, and the one an `strstr` up to a literal `]` was standing in for. One value is the whole assertion for
   a statement whose value the code DETERMINED: an entry that is NOT `val` means the flow forked where the
   fixture says it cannot, which is a finding and not a match.
   IT IS A QUESTION ABOUT THE VALUE SET AND NOT ABOUT THE NUMBER OF ENTRIES, AND THAT IS A CORRECTION. What
   stood here counted ENTRIES over the statement's records and returned 0 at the second one WHATEVER IT
   CARRIED. Its argument is rewritten rather than deleted, because a reader who re-derives it will re-introduce
   it: "a fork whose arms are told apart by their provenance grade puts each arm's value on its OWN record
   (solver/endpoint.c's same_identity), so a per-record count reads exactly-one for precisely the split this
   row exists to refuse — the second value is not missing, it is one record along". THE PREMISE IS EXACTLY
   RIGHT AND IS WHY THIS STILL WALKS EVERY RECORD; the conclusion does not follow from it, because it assumes
   the second record carries a DIFFERENT value, and nothing makes it.
   A STATEMENT DOWNSTREAM OF A VALUED BRANCH IS REACHED BY BOTH ARMS AND ONE OF THEM IS FORCED. The arm that
   contradicts its operand's example is marked by solver/decide.c, and that mark is monotone and
   fork-inherited (solver/flow.h's flow_mark_forced_arm), so every request the arm builds afterwards is graded
   FORCED and same_identity files it as its OWN record. Where the value depends on nothing that branch decided,
   the two records carry the SAME one — param_add_val dedups WITHIN a record and emitted_recs_one_statement
   refuses two records at one grade, so N identical entries is exactly N GRADES AGREEING. That is the engine
   being RIGHT, and the old spelling read it as a fork.
   THE MECHANISM IS STRUCTURAL AND ITS FIRST CANDIDATE INSTANCE WAS REFUTED, AND THE SECOND HALF IS THE ONE A
   READER WOULD OTHERWISE INHERIT. `/api/bodybytes` stands in the same <script> as `if (addn > 0)`, whose
   operand is minted carrying the example 1920, and all four of its values are read off one reply and depend on
   nothing that branch decides — so it read as the worked example, and `add-fork` at 1 in the same census IS
   that forced arm emitting at its own next statement. IT DOES NOT EXPLAIN THAT ROW. Five `_only` rows over
   SYNCHRONOUS statements of the same <script> and the same stretch — `hdrs`, `hdr-proxy`, `hdr-iter`,
   `hdr-seq`, `hdr-record`, at document lines that BRACKET this one — all read 1 in the same terminal census,
   and this mechanism would have turned every one of them 0 with it; `clone-body`, which asks
   `param_value_is` and is immune to entry counting, reads 0 in the same shape beside them. So the forced arm
   is starved between its own branch and this stretch, and what those two rows share is the REPLY path and not
   this predicate. THE REPAIR STANDS ON THE READING AND NOT ON THAT CENSUS — same_identity, the grade stamped
   on every request an arm builds, param_add_val's dedup, and the one-grade-per-record refusal — and the day a
   forced arm is served past its own branch is the day the old spelling would have reddened all five at once.
   The addnum rows already record this mechanism one level up — a check counting RECORDS refused the statement
   it was written to read — and it survived here because that repair was made where it was found rather than at
   every site asking the same question the same wrong way.
   ASKED AS THE TWO COUNTS ABOVE RATHER THAN AS A THIRD WALK, which is param_value_count_of's own instruction:
   the entries that are NEITHER literal are that count subtracted from param_value_count, and have no other
   spelling in this file. The escape assertion rides in with it instead of being restated here.
   A 0 here is TWO findings that take different work: the param carries no `val` at all, so the value came out
   WRONG; or it carries `val` ALONGSIDE something else, so the flow forked where the statement says it cannot.
   fold_value_only folds them as two rungs, so a row keeps whichever happened.
   Named residual. Not covered: a row that combines several of these answers with `&&` before folding still reads
   one 0 for both states. Next diff builds: those rows folded one value per rung through fold_value_only. Absence
   shows as: such a row's reason naming a wrong value where another value arrived beside the right one. */
/* Over every record: the page's own run, its forced worlds and its driven calls. */
int param_value_only_all(const char *js, const char *url, const char *pname, const char *val) {
    const int mine = param_value_count_of(js, url, pname, val);

    return mine > 0 && mine == param_value_count(js, url, pname);
}



/* param_value_only_all as two rungs of `row`: `missing` (the caller's text) when no record of `url` carries `val`
   for `pname`, and the fork's own text when some carry it beside another value. */
void fold_value_only(int *row, const char **why, const char *js, const char *url, const char *pname,
                            const char *val, const char *missing) {
    const int mine = param_value_count_of(js, url, pname, val);

    fold_row(row, why, mine > 0, missing);
    fold_row(row, why, mine == param_value_count(js, url, pname),
             "the param carries the expected value and another beside it: the run forked where the statement "
             "is determined (param_values_other names the others)");
}



/* The values of one param of one statement that are not `val`, spelled into `buf` (at most `cap` bytes,
   comma-separated, truncated), for a row's reason to name what arrived in the expected value's place. Answers
   how many there were. */
int param_values_other(const char *js, const char *url, const char *pname, const char *val,
                              char *buf, size_t cap)
{
    EmittedRec r[EMITTED_REC_MAX];
    const char *v, *b;
    size_t n, m = strlen(val), at = 0;
    int cnt = emitted_records(js, url, r, EMITTED_REC_MAX), i, k = 0;

    DCHECK(cap > 0, "a value list was asked into no buffer");
    buf[0] = '\0';
    for (i = 0; i < cnt; i++)
        for (v = param_values_in(&r[i], pname); v && (v = param_value_next(v, &b, &n)) != NULL; ) {
            if (n == m && memcmp(b, val, m) == 0) continue;
            if (at + n + 2 < cap) {
                if (at) buf[at++] = ',';
                memcpy(buf + at, b, n);
                at += n;
                buf[at] = '\0';
            }
            k++;
        }
    return k;
}


/* The count below, over every undriven record or (`skip_forced`) over those no forced world made. */
int param_undriven_count_of(const char *js, const char *url, const char *pname, const char *val,
                                   bool skip_forced) {
    EmittedRec r[EMITTED_REC_MAX];
    const char *v, *b;
    size_t n, m = val ? strlen(val) : 0;
    int cnt = emitted_records(js, url, r, EMITTED_REC_MAX), i, k = 0;

    for (i = 0; i < cnt; i++) {
        if (!memmem(r[i].b, r[i].n, "\"driven\":false", 14)) {
            DCHECK(memmem(r[i].b, r[i].n, "\"driven\":true", 13) != NULL,
                   "endpoint_json_array writes a record with no `driven` field — it emits one on every record");
            continue;
        }
        if (skip_forced && memmem(r[i].b, r[i].n, FORCED_PROV, strlen(FORCED_PROV))) continue;
        for (v = param_values_in(&r[i], pname); v && (v = param_value_next(v, &b, &n)) != NULL; )
            if (!val || (n == m && memcmp(b, val, m) == 0)) k++;
    }
    return k;
}



int param_undriven_count(const char *js, const char *url, const char *pname, const char *val) {
    return param_undriven_count_of(js, url, pname, val, false);
}



/* The values of one param over the undriven records, comma-separated into `buf` (at most `cap` bytes,
   truncated); answers how many there were. */
int param_undriven_values(const char *js, const char *url, const char *pname, char *buf, size_t cap) {
    EmittedRec r[EMITTED_REC_MAX];
    const char *v, *b;
    size_t n, at = 0;
    int cnt = emitted_records(js, url, r, EMITTED_REC_MAX), i, k = 0;

    DCHECK(cap > 0, "a value list was asked into no buffer");
    buf[0] = '\0';
    for (i = 0; i < cnt; i++) {
        if (!memmem(r[i].b, r[i].n, "\"driven\":false", 14)) continue;
        for (v = param_values_in(&r[i], pname); v && (v = param_value_next(v, &b, &n)) != NULL; k++) {
            if (at + n + 2 >= cap) continue;
            if (at) buf[at++] = ',';
            memcpy(buf + at, b, n);
            at += n;
            buf[at] = '\0';
        }
    }
    return k;
}



/* `param_value_only_all` over the undriven records no forced world made, of which there is at least one: the
   observed run's answer, which is the one Chrome's is compared with. A forced world reads its own delivery. */
int param_value_only_observed(const char *js, const char *url, const char *pname, const char *val) {
    const int mine = param_undriven_count_of(js, url, pname, val, true);

    return mine > 0 && mine == param_undriven_count_of(js, url, pname, NULL, true);
}



/* `param_value_only_all` over the undriven records, of which there is at least one. */
int param_value_only_undriven(const char *js, const char *url, const char *pname, const char *val) {
    const int mine = param_undriven_count(js, url, pname, val);

    return mine > 0 && mine == param_undriven_count(js, url, pname, NULL);
}



/* THE NEXT @S ENTRY FOR `sink` AT OR AFTER `from` (NULL: the array's start) whose source is `src` (`exact`) or
 * begins with it: its opening brace, with `*key` at its `"sink"` key, or NULL. A fired entry opens with its
 * `identity` (solve.c's finding_row_json) and a parked one with its sink, so the key is searched and the brace
 * found behind it. The search stops at the securitySinks array's end, where the re-fire records, which state
 * the same two keys, begin. */
const char *s_entry(const char *js, const char *from, const char *sink, const char *src, int exact,
                           const char **key) {
    static const char ARRAY[] = "\"securitySinks\":[", AFTER[] = ",\"securityRefires\":";
    const char *b = strstr(js, ARRAY), *end, *p;
    char pat[1024];
    int k = snprintf(pat, sizeof pat, "\"sink\":\"%s\",\"source\":\"%s%s", sink, src, exact ? "\"" : "");

    CHECK(k > 0 && (size_t)k < sizeof pat,
          "an @S entry pattern did not fit its buffer — a truncated pattern matches a PREFIX of the record key, "
          "so the row would read a field out of some other sink's entry");
    DCHECK(b != NULL, "an @S entry was looked for in a result document that carries no securitySinks array");
    if (!b) return NULL;
    end = strstr(b, AFTER);
    CHECK(end != NULL, "the result document's securitySinks array is not followed by securityRefires — "
                       "result_json writes the two adjacent, so this is not a result document");
    for (p = from && from > b ? from : b; p < end && (p = memmem(p, (size_t)(end - p), pat, (size_t)k)); p++) {
        const char *open = p - 1;

        if (*open == ',')
            while (open > b && *open != '{') open--;
        if (*open != '{') continue;   /* the key text inside another value: json_buf_str escapes its quotes */
        DCHECK(open == p - 1 || !strncmp(open, "{\"identity\":\"", 13),
               "an @S entry's `sink` key follows a field other than its `identity` — finding_row_json writes "
               "identity first and the parked composer writes sink first, and nothing else");
        *key = p;
        return open;
    }
    return NULL;
}



/* ONE @S RECORD'S OWN BOUNDS, which every reader below is a question asked INSIDE. An entry runs from its
 * opening brace (s_entry) to its own closing brace, and that is the whole of what makes an answer a measurement rather than
 * a match: a loose `strstr` over the array reaches a field from ANY record, which is exactly how the URL row
 * came to be satisfied out of a different search's candidate list. Answers the record's start and writes its
 * span, or NULL when this (sink, source) has no entry at all.
 * THE EDGE IS SCANNED AND NOT SEARCHED FOR, WHICH IS THE ENDPOINT SPAN'S FIX ARRIVING AT ITS TWIN. This read
 * `strstr(e + 1, ",{\"sink\":")` and fell back to `strlen(e)`, so THE LAST @S ENTRY'S SPAN RAN TO THE END OF
 * THE WHOLE DOCUMENT — through `pageErrors`, `pageErrorsRetracted` and every `_`-prefixed counter — and every
 * reader here is a substring or `,"key":` test inside that span. It was latent and not live (none of the six
 * keys s_num and s_arraylen ask for, and none of the four needles s_field carries, is emitted by any surface
 * result_json composes after this array), but latency here is luck rather than design: the four `s_field`
 * needles are `"key":"value"` pairs and the next census field to collide with one would answer a security
 * question out of a scheduler counter. Measured on a two-entry document: the old edge answers 1 for "this
 * parked sink carries `\"resumed\":9`" when that 9 is result_cold_json's, one surface along.
 * IT WAS NOT ALSO A MATCHING DEFECT, and claiming so would be the over-claim a grep refutes: `,{"sink":`
 * carries unescaped quotes, and json_buf_str escapes every quote inside a value, so no `poc` this search ever
 * derives can spell it. The edge was wrong about WHERE a record ends, not about what a value may say. */
const char *s_record(const char *js, const char *sink, const char *src, size_t *span) {
    const char *e, *key, *end;

    DCHECK(span != NULL, "an @S record was located with nowhere to put its bounds");
    if (!(e = s_entry(js, NULL, sink, src, 1, &key))) return NULL;
    /* `key` is the `"` opening this entry's `"sink"` key — inside the record and outside any string, which is
       what the scan's own contract asks for. The span is INCLUSIVE of the closing brace. */
    end = emitted_rec_end(key, "@S sink", ",\"securityRefires\":");
    *span = (size_t)(end - e) + 1;
    return e;
}



/* A NUMERIC FIELD OF ONE RECORD. THE ABSENT KEY IS A CRASH AND NOT A ZERO, which is the whole reason this is a
 * function: `atoi` of a pointer nobody found is 0, and a 0 here is a REAL value every one of these fields must
 * be able to say — `turns:0` is "the WFQ has never scheduled this search" and is precisely the reading this
 * fixture exists to take. A default would make the row report the producer's silence as the producer's answer,
 * which is the defect CLAUDE.md §Architecture names and which put seven live product bugs behind plausible
 * data. Asked only of a PARKED entry: the fired shape carries `searched` in place of these, so the caller
 * establishes the shape first (s_stage does, and the rows read it through s_stage's own ladder). */
int s_num(const char *js, const char *sink, const char *src, const char *key) {
    char k[64];
    const char *e, *p;
    size_t span;
    int w = snprintf(k, sizeof k, ",\"%s\":", key);

    CHECK(w > 0 && (size_t)w < sizeof k, "an @S numeric field's key did not fit its buffer");
    /* CHECK and not DCHECK, for the reason solve.c states about its own two: `span` is written by the call and
       both are read immediately below, so a DCHECK alone turns a dev-mode abort into a release walk over an
       uninitialised length. */
    e = s_record(js, sink, src, &span);
    CHECK(e != NULL, "a numeric field was read from an @S record this document does not carry — the caller "
                     "establishes the record exists before asking it anything");
    for (p = e; p + (size_t)w <= e + span; p++)
        if (!memcmp(p, k, (size_t)w)) return atoi(p + w);
    /* THE RECORD IS NAMED, NOT ONLY THE KEY. This reader has one line and, since the middle rungs are read for
       every derived search rather than for one of them, many callers — so a message naming only the field says
       "some @S entry lost a count" and leaves the reader to open all of them. `witnessed` is emitted only where
       the search holds a probe (solve.c reads `cand_probes`), so the FIRST way this fires is a caller asking it
       of a single-context class or of a search no detection has opened, identified by exactly this pair. */
    DFAILF("the parked @S entry %s <- %s carries no `%s` — solve.h declares the parked shape and every count in "
           "it is emitted unconditionally for the classes that have it, so an absent one is either the "
           "producer's shape having moved under this reader or this key being asked of a class that does not "
           "emit it, and reading it as 0 would state a measurement the run never took", sink, src, key);
    return 0;
}

/* THE STAGE AN @S SEARCH REACHED, read off the entry the report already carries. ONE boolean per sink
 * collapses four mechanisms — detection, the context probe, the derivation, the fire — so its 0 names none of
 * them, which is the defect `idb-record` and the taint row were each split for. It is not a theoretical
 * objection here: the SAME five rows read 1 over HTML_MIN and 0 over HTML at one commit, and nothing about
 * them says which stage the two documents differ at.
 *
 * NOTHING IS ADDED TO THE ENGINE TO ANSWER IT — every stage is already a fact of the emitted entry, and
 * solve.h declares exactly two entry shapes: a sink no attacker source reached has NO entry, a parked entry
 * carries `tried` (candidates seeded) and `reached` (candidates whose bytes arrived at the sink), and only a
 * fired one carries a `poc`.
 *
 * S_UNSEEN IS TWO FACTS AND THEY ARE TOLD APART, which is the whole point of splitting a row: "no attacker
 * source reached this sink" and "the report format moved under this reader" would otherwise both be 0 here,
 * and the second is not a measurement at all. The sink NAMES are the engine's own table, so a document that
 * emitted no entry for one still emitted entries — the assert is that the array this is reading is an @S
 * array at all. */
int s_stage(const char *js, const char *sink, const char *src) {
    static const char *const UNFIRED[] = { ",\"search\":\"parked\",\"tried\":", ",\"search\":\"over\",\"tried\":" };
    size_t shape = 0;
    const char *e;

    if (!s_entry(js, NULL, sink, src, 1, &e)) return S_UNSEEN;
    e += strlen("\"sink\":\"\",\"source\":\"\"") + strlen(sink) + strlen(src);
    if (!strncmp(e, ",\"poc\":", 7)) return S_FIRED;
    while (shape < COUNTOF(UNFIRED) && strncmp(e, UNFIRED[shape], strlen(UNFIRED[shape]))) shape++;
    DCHECK(shape < COUNTOF(UNFIRED),
           "an @S entry is neither of the two shapes solve.h declares — it carries no `poc` and no unfired "
           "search, so the report has a third state this row would silently score as never having run");
    if (s_num(js, sink, src, "escaped") > 0) return S_ESCAPED;
    if (s_num(js, sink, src, "reached") > 0) return S_ARRIVED;
    if (s_num(js, sink, src, "turns")   > 0) return S_RAN;
    return atoi(e + strlen(UNFIRED[shape])) > 0 ? S_SEEDED : S_SEEN;
}



/* A FIRE-VERIFIED PoC IS A FIELD OF ITS OWN RECORD, NEVER A SUBSTRING OF THE DOCUMENT — and reading it the
 * other way made the fixture's ONE passing @S row a false green, in a run that had fired nothing at all.
 *
 * THE CONTRADICTION IS IN THE SMOKE LINE ITSELF AND NEEDS NO NEW MEASUREMENT: `s-url=1` stood beside
 * `s-url-atsink=0`, and `s_stage` returns S_FIRED — which is >= S_ARRIVED — for exactly the records that carry
 * a `poc`. So `s-url-atsink=0` says that record has none, while `s-url=1` said a URL breakout was fire-verified.
 * Both rows were computed from the same bytes by the same function call, and they cannot both be true.
 * WHAT SATISFIED THE OLD ROW was three loose `strstr`s over the WHOLE @S array — the class name, the source,
 * and the payload text — and solve_json_array prints a parked search's OWN CANDIDATE LIST (`payloads`, which
 * for SINK_URL is `javascript:W` and `javascript:W//`, its two written-down vectors). So a search that
 * had never once arrived at its sink satisfied every conjunct out of its own to-do list. That is the exact
 * defect CLAUDE.md §Architecture names: a plausible datum is indistinguishable from a measurement, and this
 * one was worse than a 0 row because it was the only @S row reading green.
 * The pattern below is the record shape solve.h declares, in order, with the PoC anchored to its own key — so
 * a payload can only satisfy it from the `poc` of the (sink, source) record it belongs to. It is a PREFIX
 * match on the payload because a class with several vectors may fire any of them, and prefixing is what lets
 * the row name the vector without claiming which one. */
/* A FIELD OF ONE @S RECORD, NEVER A SUBSTRING OF THE DOCUMENT — the rule s_poc states, applied to a field that
 * is not the record's first. `sourceEncodes` and `sourceDelivers` sit at the TAIL of an entry, past a variable
 * number of counts, so no single anchored pattern reaches them from the record's head; a loose `strstr` over the
 * whole array reaches them from ANY record, which is exactly how the URL row came to be satisfied out of a
 * different search's candidate list. The record's own bounds are what makes the answer a measurement: an entry
 * runs from its `{"sink":` to the next one. */
int s_field(const char *js, const char *sink, const char *src, const char *needle) {
    const char *e, *p;
    size_t nl = strlen(needle), span;

    if (!(e = s_record(js, sink, src, &span))) return 0;
    if (span < nl) return 0;
    for (p = e; p + nl <= e + span; p++) if (!memcmp(p, needle, nl)) return 1;
    return 0;
}



int s_poc(const char *js, const char *sink, const char *src, const char *poc) {
    char pat[1024];
    const char *key;
    int k = snprintf(pat, sizeof pat, "\"sink\":\"%s\",\"source\":\"%s\",\"poc\":\"%s", sink, src, poc);

    CHECK(k > 0 && (size_t)k < sizeof pat,
          "an @S PoC row's expected record did not fit its buffer — a truncated pattern matches a PREFIX of "
          "the record, so the row would assert less than it names and report green for a payload it never saw");
    return s_entry(js, NULL, sink, src, 1, &key) && !strncmp(key, pat, (size_t)k);
}

/* The search of `src` at `sink` fired and is no finding: its record states `why` `forced`, a payload beginning with
   `poc` (NULL for any) and exactly `missing`, the JSON list of what the fire rested on. */
int s_forced(const char *js, const char *sink, const char *src, const char *poc, const char *missing) {
    char pat[1024];
    int k = snprintf(pat, sizeof pat, "\"forcedPoc\":\"%s", poc ? poc : "");
    int ok = s_field(js, sink, src, "\"why\":\"forced\"") && s_field(js, sink, src, pat);

    CHECK(k > 0 && (size_t)k < sizeof pat, "a forced fire's expected payload did not fit its buffer");
    k = snprintf(pat, sizeof pat, "\"missing\":%s", missing);
    CHECK(k > 0 && (size_t)k < sizeof pat, "a forced fire's expected list did not fit its buffer");
    return ok && s_field(js, sink, src, pat);
}



/* The highest @S stage any record for `sink` whose source begins with `prefix` reached, with that record's
   source copied into `src` (empty where none matched). A delivery source carries a per-record id and a member
   read a derivation after its root, neither of which a row can spell before the run. */
int s_stage_prefix(const char *js, const char *sink, const char *prefix, char *src, size_t cap) {
    const char *e = NULL, *key;
    int best = S_UNSEEN;

    *src = 0;
    while (s_entry(js, e, sink, prefix, 0, &key)) {
        const char *b = key + strlen("\"sink\":\"\",\"source\":\"") + strlen(sink), *q;
        char one[1024];
        int st;

        /* The source as the document spells it, to its closing quote: a `\"` inside is part of it. */
        for (q = b; *q && *q != '"'; q++)
            if (*q == '\\' && q[1]) q++;
        if (!*q) break;
        CHECK((size_t)(q - b) < sizeof one, "an @S source under a stage prefix is longer than the walk's buffer");
        {
            memcpy(one, b, (size_t)(q - b));
            one[q - b] = 0;
            st = s_stage(js, sink, one);
            if (st > best) { best = st; snprintf(src, cap, "%s", one); }
        }
        e = q;
    }
    return best;
}



/* THE PROBE ROWS, ONE FUNCTION PER FIXTURE DOCUMENT. Each computes its document's rows from `js` and
   appends their table entries to probes_eval's table; documents whose rows share a computation share one.
   They are separate functions, and kept out of line, because a single body holding every row's locals was
   most of this translation unit's compile memory: clang's debug-variable passes run per function and grow
   with its variables times its blocks. Each entry and the statements that compute it are unchanged. */
void probes_append(Probe *tab, int *n, const Probe *rows, int k) {
    /* THE TABLE FITS probes_report's Probe rows[PROBE_MAX]. Every function appends every one of its rows
       on every call, so this fires on the first table that outgrows the cap, in dev and release alike. */
    CHECK(*n + k <= PROBE_MAX,
          "the probe table declares more rows than PROBE_MAX, which is the room probes_report's stack array "
          "gives them — a run selecting them all would write past the end of that array. Raise PROBE_MAX");
    memcpy(tab + *n, rows, (size_t)k * sizeof *rows);
    *n += k;
}



/* The rows of the CSS parse twin document (fixture/cssparsetwin.h). css-parse-twin-armed: a flow was charged a
   sheet parse unit as the parse table recorded it, another flow having run it (`_cssParseUnitsReplayed`).
   css-parse-twin-equal: each arm reported on a record of its own, with the sheet's color resolved, and the two
   durations (in tenths of a millisecond) are within one grid step of each other, so the arm that found the parse
   held was charged what the arm that ran it was. */
int tf_cpt_value(const EmittedRec *r, const char *pname, char *out, size_t cap) {
    const char *v = param_values_in(r, pname), *b;
    size_t m;

    if (v == NULL || (v = param_value_next(v, &b, &m)) == NULL || m + 1 > cap) return 0;
    memcpy(out, b, m);
    out[m] = '\0';
    return param_value_next(v, &b, &m) == NULL;   /* exactly one value */
}






/* The forks the result document's `_forkAt` census counts under predicate rows whose key holds `a` and, where
   `b` is not NULL, `b` (`at_end`: whose key ends with `a`, b NULL); -1 when the document carries no census. A key
   is the predicate's identity. */
long tf_fork_walk(const char *js, const char *a, const char *b, int at_end) {
    const char *p = strstr(js, "\"_forkAt\":{");
    long sum = 0;

    if (p == NULL) return -1;
    p += strlen("\"_forkAt\":{");
    while (*p == '"') {
        const char *k = ++p, *e;
        size_t kn;
        int hit;

        while (*p != '"') p += *p == '\\' ? 2 : 1;
        kn = (size_t)(p - k);
        hit = at_end ? kn >= strlen(a) && memcmp(k + kn - strlen(a), a, strlen(a)) == 0
                     : kn >= strlen(a) && memmem(k, kn, a, strlen(a)) != NULL &&
                           (b == NULL || memmem(k, kn, b, strlen(b)) != NULL);
        DCHECK(p[1] == ':', "a `_forkAt` member is not a key and a count");
        e = p + 2;
        if (hit) sum += strtol(e, NULL, 10);
        p = e + strspn(e, "-0123456789");
        if (*p == ',') p++;
    }
    return sum;
}



/* How many steps took step unit `unit`, read off the result document's last `stepUnitRuns` object, or -1 where
   the document has none. Other census objects are keyed by the same unit names, so the read stays inside it. */
long tf_step_unit_runs(const char *js, const char *unit) {
    static const char OBJ[] = "\"stepUnitRuns\":{";
    char pat[96];
    const char *p, *last = NULL, *end, *hit;
    int k = snprintf(pat, sizeof pat, "\"%s\":", unit);

    CHECK(k > 0 && (size_t)k < sizeof pat, "a step unit's name did not fit its pattern buffer");
    for (p = strstr(js, OBJ); p; p = strstr(p + 1, OBJ)) last = p;
    if (last == NULL) return -1;
    end = strchr(last, '}');
    hit = strstr(last, pat);
    return hit && end && hit < end ? strtol(hit + k, NULL, 10) : -1;
}



/* Whether the `n` bytes at `b` contain `root` as they stand or percent-decoded once. */
static int spelled_holds(const char *b, size_t n, const char *root) {
    char *d = malloc(n + 1);
    size_t k = 0;
    int hit;

    CHECK(d != NULL, "out of memory decoding an @S record's source");
    for (size_t i = 0; i < n; i++) {
        char hex[3] = "";

        if (b[i] == '%' && i + 2 < n && isxdigit((unsigned char)b[i + 1]) && isxdigit((unsigned char)b[i + 2])) {
            memcpy(hex, b + i + 1, 2);
            i += 2;
        }
        d[k++] = hex[0] ? (char)strtol(hex, NULL, 16) : b[i];
    }
    hit = memmem(b, n, root, strlen(root)) != NULL || memmem(d, k, root, strlen(root)) != NULL;
    free(d);
    return hit;
}

/* The source identity of the first @S record at `sink` whose source contains `root`, copied as the result
   document spells it (JSON-escaped) into `out`, or 0 when no such record exists. A derived source's identity
   is composed by solver/concolic.c, so a row names its root and reads the composition off the run; an attacker
   server's names its address percent-encoded, so the root is looked for decoded too. */
int s_rooted_source(const char *js, const char *sink, const char *root, char *out, size_t cap) {
    const char *e = NULL, *q, *key;

    while (s_entry(js, e, sink, "", 0, &key)) {
        const char *b = key + strlen("\"sink\":\"\",\"source\":\"") + strlen(sink);

        e = key + 1;
        for (q = b; *q && *q != '"'; q++)
            if (*q == '\\' && q[1]) q++;
        CHECK(*q == '"', "an @S record's source string is not terminated");
        if (spelled_holds(b, (size_t)(q - b), root)) {
            CHECK((size_t)(q - b) < cap, "an @S record rooted where the row asks has a source longer than the row's "
                                        "buffer — skipping it would read as NOT REACHED; size the buffer");
            memcpy(out, b, (size_t)(q - b));
            out[q - b] = 0;
            return 1;
        }
    }
    return 0;
}



/* Whether the @S record at (`sink`, `src`) names `first` and, after it, `second`: the acts a reproduction must
   perform in order, read by the handlers' own names because the record spells no step list of its own. */
int s_names_in_order(const char *js, const char *sink, const char *src, const char *first,
                            const char *second) {
    size_t span;
    const char *e = s_record(js, sink, src, &span), *a;

    if (!e) return 0;
    a = memmem(e, span, first, strlen(first));
    return a && memmem(a + strlen(first), span - (size_t)(a + strlen(first) - e), second, strlen(second));
}



/* Whether some fired @S record of `sink` holds every one of `needles` and, where `first` is given, `first` and
   after it `second`: the record the run composed, found by what its PoC states rather than by the identity the
   search was keyed at, since a joined value is searched at whichever member owns its identity. */
int s_fired_stating(const char *js, const char *sink, const char *const *needles, int nn, const char *first,
                           const char *second) {
    const char *at = NULL, *key;

    while (s_entry(js, at, sink, "", 0, &key)) {
        const char *b = key + strlen("\"sink\":\"\",\"source\":\"") + strlen(sink), *q, *a;
        char one[1024];
        size_t span;
        int all = 1;

        at = key + 1;
        for (q = b; *q && *q != '"'; q++)
            if (*q == '\\' && q[1]) q++;
        CHECK(*q == '"' && (size_t)(q - b) < sizeof one, "an @S record's source is unterminated or too long");
        memcpy(one, b, (size_t)(q - b));
        one[q - b] = 0;
        if (s_stage(js, sink, one) != S_FIRED) continue;
        const char *e = s_record(js, sink, one, &span);
        for (int i = 0; i < nn && all; i++) all = memmem(e, span, needles[i], strlen(needles[i])) != NULL;
        if (all && first) {
            a = memmem(e, span, first, strlen(first));
            all = a && memmem(a + strlen(first), span - (size_t)(a + strlen(first) - e), second, strlen(second));
        }
        if (all) return 1;
    }
    return 0;
}



/* How the records of the one address beginning `prefix` state `attackerRooted`: `*seen` is the record count,
   `*marked` how many carry the mark, `*plain` how many state `false`. */
void rq_marks(const char *js, const char *prefix, int *seen, int *marked, int *plain) {
    EmittedRec r[EMITTED_REC_MAX];
    static const char mk[] = "\"attackerRooted\":{", pl[] = "\"attackerRooted\":false";
    int n = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX), i;

    *seen = n; *marked = 0; *plain = 0;
    for (i = 0; i < n; i++) {
        *marked += memmem(r[i].b, r[i].n, mk, sizeof mk - 1) != NULL;
        *plain += memmem(r[i].b, r[i].n, pl, sizeof pl - 1) != NULL;
    }
}



/* Whether some record of the address beginning `prefix` carries `piece` inside its mark. */
int rq_mark_has(const char *js, const char *prefix, const char *piece) {
    static const char mk[] = "\"attackerRooted\":{";
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX), i;

    for (i = 0; i < n; i++) {
        const char *m = memmem(r[i].b, r[i].n, mk, sizeof mk - 1), *end;

        if (!m) continue;
        end = memmem(m, (size_t)(r[i].b + r[i].n - m), "\"victimAct\":", 12);
        if (end && memmem(m, (size_t)(end - m), piece, strlen(piece))) return 1;
    }
    return 0;
}



/* Whether some record of the address beginning `prefix` is marked with `victimAct` as `want` states it. */
int rq_victim_act(const char *js, const char *prefix, int want) {
    EmittedRec r[EMITTED_REC_MAX];
    static const char yes[] = "\"victimAct\":true}", no[] = "\"victimAct\":false}";
    int n = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX), i;

    for (i = 0; i < n; i++)
        if (memmem(r[i].b, r[i].n, want ? yes : no, want ? sizeof yes - 1 : sizeof no - 1)) return 1;
    return 0;
}



/* Whether some record of the address beginning `prefix` holds a witness whose own object carries `with` and,
   where `also` is not NULL, `also`: one sighting's statement, so two sightings' facts never combine. */
int sq_witness_has(const char *js, const char *prefix, const char *with, const char *also) {
    static const char W[] = "{\"verification\":";
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX), i;

    for (i = 0; i < n; i++) {
        const char *end = r[i].b + r[i].n, *w = memmem(r[i].b, r[i].n, W, sizeof W - 1);
        while (w) {
            const char *next = memmem(w + 1, (size_t)(end - w - 1), W, sizeof W - 1), *stop = next ? next : end;
            size_t len = (size_t)(stop - w);
            if (memmem(w, len, with, strlen(with)) && (!also || memmem(w, len, also, strlen(also)))) return 1;
            w = next;
        }
    }
    return 0;
}



int rows_count(const char *b, const char *end, const char *pat) {
    int n = 0;

    while ((b = memmem(b, (size_t)(end - b), pat, strlen(pat))) != NULL) { n++; b++; }
    return n;
}

Sightings emitted_sightings(const char *js, const char *url, const char *grade) {
    static const char KEY[] = "\"sightings\":";
    EmittedRec r[EMITTED_REC_MAX];
    Sightings s = { 0, 0 };
    int n = emitted_records(js, url, r, EMITTED_REC_MAX);

    for (int i = 0; i < n; i++) {
        size_t gn;
        const char *g = emitted_rec_grade(&r[i], &gn), *at;

        if (grade && (gn != strlen(grade) || memcmp(g, grade, gn))) continue;
        at = memmem(r[i].b, r[i].n, KEY, sizeof KEY - 1);
        CHECK(at != NULL, "a record states no `sightings`");
        s.asked += strtol(at + sizeof KEY - 1, NULL, 10);
        s.kept += rows_count(r[i].b, r[i].b + r[i].n, "{\"verification\":");
    }
    return s;
}

typedef struct { char *b; size_t n, cap; } RowsText;
static void rows_put(RowsText *t, const char *p, size_t n) {
    if (t->n + n + 1 > t->cap) {
        t->cap = 2 * (t->n + n + 1);
        t->b = realloc(t->b, t->cap);
        CHECK(t->b != NULL, "a record's assumptions could not be written out");
    }
    memcpy(t->b + t->n, p, n);
    t->n += n;
    t->b[t->n] = 0;
}

/* Set `set`'s facts as a JSON array, nearest first. */
static void rows_put_set(RowsText *t, const char *js, long set) {
    int first = 1;

    rows_put(t, "[", 1);
    while (set) {
        const char *row = rows_numbered(js, "set", set), *at, *fact, *end;

        CHECK(!strncmp(row, "\"from\":", 7), "a set row does not state the set it extends");
        set = set_number(row + 7, &at);
        CHECK(!strncmp(at, ",\"fact\":", 8), "a set row does not state the fact it adds");
        fact = rows_numbered(js, "fact", strtol(at + 8, NULL, 10));
        end = emitted_rec_end(fact, "fact", ",\"sets\":");
        if (!first) rows_put(t, ",", 1);
        first = 0;
        rows_put(t, "{", 1);
        rows_put(t, fact, (size_t)(end - fact) + 1);
    }
    rows_put(t, "]", 1);
}

char *rec_stated(const char *js, const EmittedRec *r, size_t *n) {
    static const char SET[] = "\"set\":", ASSUMES[] = "\"assumes\":[";
    const char *p = r->b, *end = r->b + r->n;
    RowsText t = { 0 };

    rows_put(&t, "", 0);
    while (p < end) {
        const char *s = memmem(p, (size_t)(end - p), SET, sizeof SET - 1);
        const char *a = memmem(p, (size_t)(end - p), ASSUMES, sizeof ASSUMES - 1);

        if (s && (!a || s < a)) {
            rows_put(&t, p, (size_t)(s - p));
            rows_put(&t, "\"assumed\":", 10);
            rows_put_set(&t, js, set_number(s + sizeof SET - 1, &p));
        } else if (a) {
            const char *q = a + sizeof ASSUMES - 1;

            rows_put(&t, p, (size_t)(q - p));
            for (p = q; *p != ']'; p += *p == ',') {
                if (p != q) rows_put(&t, ",", 1);
                rows_put_set(&t, js, set_number(p, &p));
            }
        } else {
            rows_put(&t, p, (size_t)(end - p));
            p = end;
        }
    }
    *n = t.n;
    return t.b;
}

/* Whether some record of the address beginning `prefix` holds every one of `needles` (NULL-terminated), a needle
   written `!x` holding where `x` is absent from that record, its assumptions written out (rec_stated). */
int rr_has(const char *js, const char *prefix, const char *const *needles) {
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX), i, k;

    for (i = 0; i < n; i++) {
        size_t m;
        char *b = rec_stated(js, &r[i], &m);

        for (k = 0; needles[k]; k++) {
            int neg = needles[k][0] == '!';
            const char *x = needles[k] + neg;
            if ((memmem(b, m, x, strlen(x)) == NULL) != neg) break;
        }
        free(b);
        if (!needles[k]) return 1;
    }
    return 0;
}



/* `why` followed by what the first record of `prefix` states from its mark through its assumptions, into `buf`, so
   a red row says what the record does say. */
const char *rr_why(const char *js, const char *prefix, const char *why, char *buf, size_t cap) {
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX);
    const char *a = n ? memmem(r[0].b, r[0].n, "\"attackerRooted\"", 16) : NULL;
    const char *z = a ? memmem(a, (size_t)(r[0].b + r[0].n - a), "\"params\"", 8) : NULL;

    snprintf(buf, cap, "%s; the record states %.*s", why, a && z ? (int)(z - a) : 9, a && z ? a : "no record");
    return buf;
}



/* Whether some witness of the record at `url` names `with` and not `without`: one world's assumptions, read
   inside that witness's own object, so two worlds' facts never combine into one answer. */
int cl_witness_without(const char *js, const char *url, const char *with, const char *without)
{
    static const char W[] = "{\"verification\":";
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records(js, url, r, EMITTED_REC_MAX), i, found = 0;

    for (i = 0; i < n && !found; i++) {
        size_t m;
        char *b = rec_stated(js, &r[i], &m);
        const char *end = b + m, *w = memmem(b, m, W, sizeof W - 1);

        while (w && !found) {
            const char *next = memmem(w + 1, (size_t)(end - w - 1), W, sizeof W - 1), *stop = next ? next : end;
            size_t len = (size_t)(stop - w);
            found = memmem(w, len, with, strlen(with)) && !memmem(w, len, without, strlen(without));
            w = next;
        }
        free(b);
    }
    return found;
}



/* A census count of the result document, or -1 where the document states none. */
long sr_census(const char *js, const char *key) {
    char pat[64];
    const char *p;
    int k = snprintf(pat, sizeof pat, "\"%s\":", key);

    CHECK(k > 0 && (size_t)k < sizeof pat, "a census key did not fit its pattern buffer");
    p = strstr(js, pat);
    return p ? strtol(p + k, NULL, 10) : -1;
}



int src_fired(const char *js, const char *token, int exact) {
    char src[1024];
    size_t span = 0;
    const char *rec;

    if (exact) snprintf(src, sizeof src, "%s", token);
    else if (!s_rooted_source(js, "innerHTML", token, src, sizeof src)) return -1;
    if (!(rec = s_record(js, "innerHTML", src, &span))) return -1;
    return memmem(rec, span, "\"poc\":\"", 7) != NULL;
}

void src_reach_rows(const char *js, const SrcReach *t, int count, Probe *tab, int *n) {
    int i;

    for (i = 0; i < count; i++) {
        const char *why = NULL, *key;
        char q[48], src[1024];
        int tt = 1;

        snprintf(q, sizeof q, "\"%s\"", t[i].arm);
        fold_row(&tt, &why, !!strstr(js, q), "NOT REACHED: the arm of this statement that holds a value never ran");
        fold_row(&tt, &why, t[i].exact ? s_entry(js, NULL, "innerHTML", t[i].token, 1, &key) != NULL
                                       : s_rooted_source(js, "innerHTML", t[i].token, src, sizeof src),
                 "the value arm ran and no markup @S record carries the source this statement's derivation spells");
        const Probe row = { t[i].row, tt, t[i].key, SESS_EXPLORE, why };
        probes_append(tab, n, &row, 1);
    }
}

StoredSend stored_send(const char *js, const char *prefix, int again) {
    static const char open_act[] = "\"kind\":\"open\",\"target\":\"address\"";
    static const char any_mark[] = "\"attackerRooted\":{";
    StoredSend s = { 1, 1, 1, 1, NULL, NULL, NULL, NULL };
    EmittedRec r[EMITTED_REC_MAX];
    int k = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX), j, any = 0;

    for (j = 0; j < k; j++) any += memmem(r[j].b, r[j].n, any_mark, sizeof any_mark - 1) != NULL;
    fold_row(&s.reached_tt, &s.reached_why, k > 0, "NOT REACHED: there is no record of this address");
    fold_row(&s.marked_tt, &s.marked_why, any > 0,
             "no record of this request carries the security-relevant mark, though the value it sends is one the page "
             "stored from an attacker source");
    if (!again)
        fold_row(&s.marked_tt, &s.marked_why, rq_victim_act(js, prefix, 0),
                 "no mark of the request a timer of the same load sends states that it needs no victim act");
    fold_row(&s.verified_tt, &s.verified_why,
             sq_witness_has(js, prefix, "{\"verification\":\"verified\"", again ? open_act : NULL),
             "no witness of this request's record is verified by re-running to the request with the stored value's "
             "delivery, so the record does not state how an attacker reaches it");
    if (again)
        fold_row(&s.open_tt, &s.open_why, sq_witness_has(js, prefix, open_act, NULL),
                 "no witness of this request's record states the attacker opening the address again, the act by which a "
                 "second load reads the value the first one stored");
    return s;
}

/* Whether the re-fire record for `marker` in `js` carries `needle` in its `poc` (in_attack 0) or its `attack`
   (in_attack 1); -1 for no such record. The record is `{"marker":M,"poc":…[,"acts":…],"attack":[…]}`, and its
   attack ends at the first `}]}` after the key. */
int rf_record_has(const char *js, const char *marker, int in_attack, const char *needle) {
    char key[64];
    const char *at, *attack, *end, *from, *to;

    snprintf(key, sizeof key, "{\"marker\":\"%s\"", marker);
    if (!(at = strstr(js, key)) || !(attack = strstr(at, "\"attack\":[")) || !(end = strstr(attack, "}]}")))
        return -1;
    from = in_attack ? attack : at;
    to = in_attack ? end : attack;
    return memmem(from, (size_t)(to - from), needle, strlen(needle)) != NULL;
}



/* How many of `url`'s `pname` values list one `-`-separated key twice: a value is one world's accumulator, and
   §14.7.5.9 returns a name at most once per enumeration. *nvals receives the number of values read. */
int param_values_repeating(const char *js, const char *url, const char *pname, int *nvals) {
    EmittedRec r[EMITTED_REC_MAX];
    const char *v, *b;
    size_t n;
    int cnt, i, reps = 0;

    *nvals = 0;
    cnt = emitted_records(js, url, r, EMITTED_REC_MAX);
    for (i = 0; i < cnt; i++)
        for (v = param_values_in(&r[i], pname); v && (v = param_value_next(v, &b, &n)) != NULL; ) {
            const char *t[64];
            size_t tl[64];
            int nt = 0, dup = 0, x, y;
            size_t at = 0;

            (*nvals)++;
            while (at <= n && nt < 64) {
                size_t e = at;

                while (e < n && b[e] != '-') e++;
                t[nt] = b + at; tl[nt] = e - at; nt++;
                at = e + 1;
            }
            DCHECK(at > n, "a probed accumulator held more than 64 keys, past what this check splits");
            for (x = 0; x < nt && !dup; x++)
                for (y = x + 1; y < nt && !dup; y++)
                    dup = tl[x] == tl[y] && memcmp(t[x], t[y], tl[x]) == 0;
            reps += dup;
        }
    return reps;
}



/* How many of `url`'s `pname` values are none of the `n` strings in `allowed`; *nvals receives the number read. */
int param_values_outside(const char *js, const char *url, const char *pname, const char *const *allowed,
                                int n, int *nvals) {
    EmittedRec r[EMITTED_REC_MAX];
    const char *v, *b;
    size_t len;
    int cnt, i, k, out = 0;

    *nvals = 0;
    cnt = emitted_records(js, url, r, EMITTED_REC_MAX);
    for (i = 0; i < cnt; i++)
        for (v = param_values_in(&r[i], pname); v && (v = param_value_next(v, &b, &len)) != NULL; ) {
            int hit = 0;

            (*nvals)++;
            for (k = 0; k < n && !hit; k++)
                hit = strlen(allowed[k]) == len && memcmp(allowed[k], b, len) == 0;
            out += !hit;
        }
    return out;
}



/* The row of a key-order document (fixture/cowkeyorder.h) reporting at `url`, both static strings: each world
   reads each shared object's keys in the order its own writes created them, whichever world the scheduler ran in
   between. */
void cowkeyorder_rows(const char *js, Probe *tab, int *n, const char *url, const char *name) {
    static const char *const pn[3] = { "o", "q", "r" };
    static const char *const ok[3][2] = { { "a-b", "b" }, { "x", "x-y-z" }, { "a-b", "b-c-a" } };
    const char *why = NULL;
    int tt = 1, i, nv, outside = 0;
    Probe rows[1];

    for (i = 0; i < 3; i++) outside += param_values_outside(js, url, pn[i], ok[i], 2, &nv);
    fold_row(&tt, &why, param_env_arm_is(js, url, "o", "a-b") && param_env_arm_is(js, url, "o", "b"),
             "NOT REACHED: the two worlds did not both read o");
    fold_row(&tt, &why, outside == 0, "a world read a shared object's keys in an order its own writes did not make");
    rows[0] = (Probe){ name, tt, url, SESS_EXPLORE, why };
    probes_append(tab, n, rows, 1);
}



/* The rows of a keyed-capture document (fixture/domundo.h) reporting at `url`, named from `names`, all static:
   each world reads its own values of the state both arms share, and the observed arm's 5000 writes to each shared
   key took one entry while its writes to its own element took none. */
void domundo_rows(const char *js, Probe *tab, int *n, const char *url, const char *const names[3]) {
    static const char *const pn[6] = { "a", "t", "l", "d", "m", "n" };
    static const char *const ok[6][2] = { { "t0", "v4999" }, { "x", "w4999" }, { "en", "l4999" },
                                          { "none", "u4999" }, { "m0", "null" }, { "null", "m0" } };
    const int reached = param_env_arm_is(js, url, "a", "t0") && param_env_arm_is(js, url, "a", "v4999");
    const char *iso_why = NULL, *held_why = NULL, *own_why = NULL;
    int iso_tt = 1, held_tt = 1, own_tt = 1, i, nv, outside = 0;

    for (i = 0; i < 6; i++) outside += param_values_outside(js, url, pn[i], ok[i], 2, &nv);
    fold_row(&iso_tt, &iso_why, reached, "NOT REACHED: the two worlds did not both read `a`");
    fold_row(&iso_tt, &iso_why, outside == 0, "a world read a shared value its own writes did not leave");
    fold_row(&held_tt, &held_why, reached, "NOT REACHED: the two worlds did not both read `a`");
    fold_row(&held_tt, &held_why, tf_census_row(js, "_swap", "domAttrHeld") >= 2 * 5000 - 2,
             "`_swap.domAttrHeld` is under the arm's repeat writes to `title` and `lang`: a write to an "
             "attribute the head already holds pushed another entry");
    fold_row(&held_tt, &held_why, tf_census_row(js, "_swap", "domTextHeld") >= 5000 - 1,
             "`_swap.domTextHeld` is under the arm's repeat writes to the text node: a write to text the head "
             "already holds pushed another entry");
    fold_row(&own_tt, &own_why, reached, "NOT REACHED: the two worlds did not both read `a`");
    fold_row(&own_tt, &own_why, tf_census_row(js, "_swap", "domAttrOwn") >= 5000,
             "`_swap.domAttrOwn` is under the arm's writes to the element it created: a write to the flow's own "
             "element pushed an entry");
    fold_row(&own_tt, &own_why, tf_census_row(js, "_swap", "domAttrNodeOwn") >= 5000 - 1,
             "`_swap.domAttrNodeOwn` is under the arm's removals of a `lang` it had set: the detach of an "
             "attribute the flow created pushed an entry");
    const Probe rows[] = {
        { names[0], iso_tt, url, SESS_EXPLORE, iso_why },
        { names[1], held_tt, url, SESS_EXPLORE, held_why },
        { names[2], own_tt, url, SESS_EXPLORE, own_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}



/* The row `key` of the result document's census object `census` (`_heap`, `_cold`), or -2 when the document
   carries none. */
long tf_census_row(const char *js, const char *census, const char *key) {
    const char *h, *p;
    char k[64];

    snprintf(k, sizeof k, "\"%s\":{", census);
    h = strstr(js, k);
    if (h == NULL) return -2;
    snprintf(k, sizeof k, "\"%s\":", key);
    p = strstr(h, k);
    return p != NULL ? strtol(p + strlen(k), NULL, 10) : -2;
}



/* Whether some fired @S record of `sink` (one carrying a `poc`) holds every one of `needles`, read within that
   record's own object. */
int s_fired_with(const char *js, const char *sink, const char *const *needles, int n)
{
    const char *at, *key = NULL;

    while ((at = s_entry(js, key ? key + 1 : NULL, sink, "", 0, &key))) {
        size_t len = (size_t)(emitted_rec_end(key, "@S sink", ",\"securityRefires\":") - at) + 1;
        int all = memmem(at, len, "\"poc\":", 6) != NULL;

        for (int i = 0; i < n && all; i++) all = memmem(at, len, needles[i], strlen(needles[i])) != NULL;
        if (all) return 1;
    }
    return 0;
}

/* The row of one compile-rest document (fixture/compile*rest.h): the eval's answer reached its record at `url`,
   carrying `val` in `key`, and no turn of the document held the thread for a quantum between two offers
   (`sliceOverrunGapWork`), so the compile rested inside the stint the document makes long. `gapwhy` says what
   that stint was. */
void tf_compile_rest_row(const char *js, Probe *tab, int *n, const char *row, const char *url, const char *key,
                         const char *val, const char *gapwhy) {
    long gap = tf_result_long(js, "sliceOverrunGapWork");
    char reach[64];
    const char *why = NULL;
    int tt = 1;

    snprintf(reach, sizeof reach, "\"%s\"", url);
    fold_row(&tt, &why, !!strstr(js, reach), "NOT REACHED: the eval's record is absent");
    fold_row(&tt, &why, param_unforced_is(js, url, key, val),
             "the eval's answer is not the program's: the compile did not finish with the source it began");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK, gapwhy);
    const Probe rows[] = { { row, tt, url, SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}






/* The octets of the `recipe` hex string that follows the first `"recipe":"` in `js`, malloc'd with `*n`; NULL for
   none. */
char *rf_recipe_of(const char *js, size_t *n) {
    const char *at = strstr(js, "\"recipe\":\""), *end;
    char *out;

    if (!at) return NULL;
    at += sizeof "\"recipe\":\"" - 1;
    end = strchr(at, '"');
    CHECK(end && (end - at) % 2 == 0, "a finding's recipe is not whole octets of hex");
    *n = (size_t)(end - at) / 2;
    out = malloc(*n + 1);
    CHECK(out, "the fixture could not hold a finding's recipe");
    for (size_t i = 0; i < *n; i++) {
        unsigned v;

        CHECK(sscanf(at + 2 * i, "%2x", &v) == 1, "a finding's recipe is not hex");
        out[i] = (char)v;
    }
    out[*n] = 0;
    return out;
}

/* The rows of one cut-source document (fixture/cutname.h, fixture/cutref.h, fixture/cutpeer.h): its markup search
   over its one attacker source `src` fires after the document's long setup (row `fired`, anchored at
   `fired_anchor`), from a snapshot taken before that source's first read (row `cut`, at `cut_anchor`). Each
   document reads one source, so its cut census is that source's. */
void tf_cut_source_rows(const char *js, Probe *tab, int *n, const char *src, const char *fired, const char *cut,
                        const char *fired_anchor, const char *cut_anchor) {
    char hs[1024] = "";
    int has = s_rooted_source(js, "innerHTML", src, hs, sizeof hs);
    const char *fw_why = NULL, *ac_why = NULL;
    int fw_tt = 1, ac_tt = 1;

    fold_row(&fw_tt, &fw_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in this document's attacker source");
    fold_row(&fw_tt, &fw_why, has && s_stage(js, "innerHTML", hs) == S_FIRED,
             "the innerHTML search over this document's attacker source did not fire a PoC");
    fold_row(&ac_tt, &ac_why, sr_census(js, "taken") > 0,
             "NOT REACHED: no snapshot was taken before the first read of this document's attacker source");
    fold_row(&ac_tt, &ac_why, sr_census(js, "armsSeeded") > 0,
             "no candidate was forked off a snapshot: every candidate re-ran the setup from the baseline");
    const Probe rows[] = {
        { fired, fw_tt, fired_anchor, SESS_EXPLORE, fw_why },
        { cut, ac_tt, cut_anchor, SESS_EXPLORE, ac_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

/* One nested layout document's row (fixture/flexnest.h, fixture/gridnest.h): its address `w[0].addr` was reached,
   then each `w[i].key` its record carries is `w[i].want`, else `w[i].why`. Folds into `*tt` and `*why`. */
void tf_nest_fold(const char *js, const TfNestWant *w, size_t nw, int *tt, const char **why) {
    DCHECK(nw > 0, "a nested layout row was folded with no value to read");
    fold_row(tt, why, tf_result_has_string(js, w[0].addr), "NOT REACHED: there is no record of the document's address, so it aborted before its fetch");
    for (size_t i = 0; i < nw; i++) fold_row(tt, why, param_unforced_is(js, w[i].addr, w[i].key, w[i].want), w[i].why);
}

/* The result document parsed (RFC 8259): one tree per text, rebuilt when the text a reader is handed differs from
   the one parsed last. The document is this engine's own composition, so text that is not JSON is a broken
   composer and fatal. */
typedef struct {
    const char *s, *end, *base;
} TfJsonIn;

static TfJson *tf_json_value(TfJsonIn *in);

static void tf_json_ws(TfJsonIn *in) {
    while (in->s < in->end && (*in->s == ' ' || *in->s == '\t' || *in->s == '\n' || *in->s == '\r')) in->s++;
}

static void tf_json_expect(TfJsonIn *in, char c) {
    tf_json_ws(in);
    CHECKF(in->s < in->end && *in->s == c, "the result document is not JSON: `%c` expected at byte %td", c,
           in->s - in->base);
    in->s++;
}

static void tf_json_put_utf8(char **o, unsigned cp) {
    if (cp < 0x80) { *(*o)++ = (char)cp; return; }
    if (cp < 0x800) { *(*o)++ = (char)(0xC0 | cp >> 6); *(*o)++ = (char)(0x80 | (cp & 0x3F)); return; }
    if (cp < 0x10000) {
        *(*o)++ = (char)(0xE0 | cp >> 12);
        *(*o)++ = (char)(0x80 | (cp >> 6 & 0x3F));
        *(*o)++ = (char)(0x80 | (cp & 0x3F));
        return;
    }
    *(*o)++ = (char)(0xF0 | cp >> 18);
    *(*o)++ = (char)(0x80 | (cp >> 12 & 0x3F));
    *(*o)++ = (char)(0x80 | (cp >> 6 & 0x3F));
    *(*o)++ = (char)(0x80 | (cp & 0x3F));
}

static unsigned tf_json_hex4(TfJsonIn *in) {
    unsigned v = 0;

    CHECK(in->end - in->s >= 4, "the result document is not JSON: a \\u escape is cut short");
    for (int i = 0; i < 4; i++) {
        const char c = *in->s++;
        const int d = c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10
                    : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;

        CHECK(d >= 0, "the result document is not JSON: a \\u escape is not hex");
        v = v * 16 + (unsigned)d;
    }
    return v;
}

/* RFC 8259 §7 "Strings": the string at `in`, decoded to UTF-8 (a lone surrogate is kept as its three bytes). */
static char *tf_json_string(TfJsonIn *in) {
    const char *at;
    char *out, *o;

    tf_json_expect(in, '"');
    at = in->s;
    while (in->s < in->end && *in->s != '"') in->s += *in->s == '\\' ? 2 : 1;
    CHECK(in->s < in->end, "the result document is not JSON: a string is not closed");
    out = o = malloc((size_t)(in->s - at) + 1);
    CHECK(out != NULL, "test_forced: OOM parsing the result document");
    in->s = at;
    while (*in->s != '"') {
        char c = *in->s++;
        unsigned cp;

        if (c != '\\') { *o++ = c; continue; }
        c = *in->s++;
        switch (c) {
        case '"': case '\\': case '/': *o++ = c; break;
        case 'b': *o++ = '\b'; break;
        case 'f': *o++ = '\f'; break;
        case 'n': *o++ = '\n'; break;
        case 'r': *o++ = '\r'; break;
        case 't': *o++ = '\t'; break;
        case 'u':
            cp = tf_json_hex4(in);
            if (cp >= 0xD800 && cp < 0xDC00 && in->end - in->s >= 6 && in->s[0] == '\\' && in->s[1] == 'u') {
                TfJsonIn peek = { in->s + 2, in->end, in->base };
                unsigned lo = tf_json_hex4(&peek);

                if (lo >= 0xDC00 && lo < 0xE000) { cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00); in->s = peek.s; }
            }
            tf_json_put_utf8(&o, cp);
            break;
        default:
            CHECK_FAILF("the result document is not JSON: `\\%c` is no escape RFC 8259 §7 defines", c);
        }
    }
    in->s++;
    *o = 0;
    return out;
}

static TfJson *tf_json_node(TfJsonType type) {
    TfJson *v = calloc(1, sizeof *v);

    CHECK(v != NULL, "test_forced: OOM parsing the result document");
    v->type = type;
    return v;
}

static void tf_json_push(TfJson *parent, TfJson *kid, size_t *cap) {
    if (parent->n == *cap) {
        *cap = *cap ? *cap * 2 : 8;
        parent->kids = realloc(parent->kids, *cap * sizeof *parent->kids);
        CHECK(parent->kids != NULL, "test_forced: OOM parsing the result document");
    }
    parent->kids[parent->n++] = kid;
}

static TfJson *tf_json_value(TfJsonIn *in) {
    TfJson *v;
    size_t cap = 0;

    tf_json_ws(in);
    CHECK(in->s < in->end, "the result document is not JSON: it ends where a value is expected");
    switch (*in->s) {
    case '{':
    case '[': {
        const int obj = *in->s == '{';

        v = tf_json_node(obj ? TF_JSON_OBJECT : TF_JSON_ARRAY);
        in->s++;
        tf_json_ws(in);
        if (in->s < in->end && *in->s == (obj ? '}' : ']')) { in->s++; return v; }
        for (;;) {
            char *key = NULL;
            TfJson *kid;

            if (obj) { key = tf_json_string(in); tf_json_expect(in, ':'); }
            kid = tf_json_value(in);
            kid->key = key;
            tf_json_push(v, kid, &cap);
            tf_json_ws(in);
            CHECK(in->s < in->end, "the result document is not JSON: an object or array is not closed");
            if (*in->s == ',') { in->s++; continue; }
            tf_json_expect(in, obj ? '}' : ']');
            return v;
        }
    }
    case '"':
        v = tf_json_node(TF_JSON_STRING);
        v->str = tf_json_string(in);
        return v;
    case 't': case 'f': case 'n': {
        const char *word = *in->s == 't' ? "true" : *in->s == 'f' ? "false" : "null";
        const size_t wn = strlen(word);

        CHECKF((size_t)(in->end - in->s) >= wn && !memcmp(in->s, word, wn),
               "the result document is not JSON: a literal is not `%s`", word);
        in->s += wn;
        v = tf_json_node(*word == 'n' ? TF_JSON_NULL : TF_JSON_BOOL);
        v->num = *word == 't';
        return v;
    }
    default: {
        /* RFC 8259 §6 "Numbers"; the text is kept beside the value, for a reader that wants the digits. */
        const char *at = in->s;
        char *end;

        v = tf_json_node(TF_JSON_NUMBER);
        v->num = strtod(at, &end);
        CHECKF(end > at, "the result document is not JSON: byte `%c` begins no value", *at);
        in->s = end;
        v->str = strndup(at, (size_t)(end - at));
        CHECK(v->str != NULL, "test_forced: OOM parsing the result document");
        return v;
    }
    }
}

static void tf_json_free(TfJson *v) {
    if (!v) return;
    for (size_t i = 0; i < v->n; i++) tf_json_free(v->kids[i]);
    free(v->kids);
    free((char *)v->key);
    free((char *)v->str);
    free(v);
}

/* The text parsed last, kept whole: a reader handed the same bytes reads the same tree. */
static struct { char *text; size_t len; TfJson *root; } g_tf_result;

const TfJson *tf_result(const char *js) {
    size_t len;
    TfJsonIn in;

    DCHECK(js != NULL, "a result reader was handed no document");
    len = strlen(js);
    in = (TfJsonIn){ js, js + len, js };
    if (g_tf_result.text && g_tf_result.len == len && !memcmp(g_tf_result.text, js, len)) return g_tf_result.root;
    tf_json_free(g_tf_result.root);
    free(g_tf_result.text);
    g_tf_result.text = strndup(js, len);
    CHECK(g_tf_result.text != NULL, "test_forced: OOM keeping the result document");
    g_tf_result.len = len;
    g_tf_result.root = tf_json_value(&in);
    tf_json_ws(&in);
    CHECKF(in.s == in.end, "the result document is not JSON: %td bytes follow its value", in.end - in.s);
    return g_tf_result.root;
}

const TfJson *tf_json_find(const TfJson *at, const char *key) {
    for (size_t i = 0; at && i < at->n; i++) {
        const TfJson *hit;

        if (at->kids[i]->key && !strcmp(at->kids[i]->key, key)) return at->kids[i];
        if ((hit = tf_json_find(at->kids[i], key)) != NULL) return hit;
    }
    return NULL;
}

long tf_result_long(const char *js, const char *key) {
    const TfJson *v = tf_json_find(tf_result(js), key);

    if (!v) return -1;
    DCHECKF(v->type == TF_JSON_NUMBER, "the result document's first `%s` is not a number", key);
    return v->type == TF_JSON_NUMBER ? strtol(v->str, NULL, 10) : -1;
}

static int tf_json_has_string(const TfJson *v, const char *s) {
    if (v->type == TF_JSON_STRING && !strcmp(v->str, s)) return 1;
    for (size_t i = 0; i < v->n; i++)
        if (tf_json_has_string(v->kids[i], s)) return 1;
    return 0;
}

int tf_result_has_string(const char *js, const char *s) { return tf_json_has_string(tf_result(js), s); }

/* The entry point rows the take handed out: each identity's latest line, owned, in the order identities were first
   taken. */
static struct { char *identity, *line; } *g_tf_entries;
static size_t g_tf_entries_n, g_tf_entries_cap;

/* The row line `line` of `n` bytes, kept over its identity's earlier line. */
static void tf_entry_keep(const char *line, size_t n) {
    static const char K[] = "{\"identity\":\"";
    const char *id = line + sizeof K - 1, *q = n > sizeof K - 1 ? memchr(id, '"', n - (sizeof K - 1)) : NULL;
    char *kept = strndup(line, n), *ident;
    size_t r;

    CHECKF(q && !strncmp(line, K, sizeof K - 1), "an entry point row does not open with its identity: %.*s",
           (int)n, line);
    ident = strndup(id, (size_t)(q - id));
    CHECK(kept && ident, "test_forced: OOM keeping an entry point row");
    for (r = 0; r < g_tf_entries_n && strcmp(g_tf_entries[r].identity, ident); r++) {}
    if (r < g_tf_entries_n) {
        free(ident);
        free(g_tf_entries[r].line);
        g_tf_entries[r].line = kept;
        return;
    }
    if (g_tf_entries_n == g_tf_entries_cap) {
        g_tf_entries_cap = g_tf_entries_cap ? 2 * g_tf_entries_cap : 16;
        g_tf_entries = realloc(g_tf_entries, g_tf_entries_cap * sizeof *g_tf_entries);
        CHECK(g_tf_entries, "test_forced: OOM keeping an entry point row");
    }
    g_tf_entries[g_tf_entries_n].identity = ident;
    g_tf_entries[g_tf_entries_n++].line = kept;
}

const char *tf_entry_row(const char *const *needles, int n) {
    const char *page, *hit = NULL;

    while (*(page = entry_point_take())) {
        const char *p = strchr(page, '\n');

        CHECKF(p && (size_t)(p - page) == strlen(ENTRY_TAKE_SPELLING) &&
                   !strncmp(page, ENTRY_TAKE_SPELLING, (size_t)(p - page)),
               "an entry point take page does not open with " ENTRY_TAKE_SPELLING ": %.40s", page);
        for (p++; *p;) {
            const char *e = strchr(p, '\n');

            CHECK(e, "an entry point take page's last row has no line end");
            tf_entry_keep(p, (size_t)(e - p));
            p = e + 1;
        }
    }
    for (size_t r = 0; r < g_tf_entries_n; r++) {
        int k = 0;

        while (k < n && strstr(g_tf_entries[r].line, needles[k])) k++;
        if (k < n) continue;
        DCHECKF(!hit, "two entry point rows hold the needles a row names one entry point by: %s and %s", hit,
                g_tf_entries[r].line);
        hit = g_tf_entries[r].line;
    }
    return hit;
}

/* HOW MANY ELEMENTS A NUMERIC ARRAY FIELD OF ONE RECORD HAS — `survivedBy`, which solve.h declares as one entry
 * per `payloads` entry and in the same order. It is read for its LENGTH: `payloads` holds the candidate TEXTS,
 * so counting its elements means counting commas that are not inside a JSON string, while `survivedBy` is
 * integers and commas alone. The two lengths are the same by construction (push_breakout grows them together),
 * so the cheap one is the one to count. */
static int s_arraylen(const char *js, const char *sink, const char *src, const char *key) {
    char k[64];
    const char *e, *p;
    size_t span;
    int w = snprintf(k, sizeof k, ",\"%s\":[", key);

    CHECK(w > 0 && (size_t)w < sizeof k, "an @S array field's key did not fit its buffer");
    e = s_record(js, sink, src, &span);
    DCHECK(e != NULL, "an array field was read from an @S record this document does not carry");
    for (p = e; p + (size_t)w <= e + span; p++)
        if (!memcmp(p, k, (size_t)w)) {
            const char *q = p + w;
            int n;

            if (*q == ']') return 0;
            for (n = 1; q < e + span && *q != ']'; q++) {
                DCHECK(*q == ',' || (*q >= '0' && *q <= '9') || *q == '-',
                       "a byte that is neither a digit nor a separator appeared in an @S numeric array — this "
                       "reader counts elements by their separators and a string in there would be counted by "
                       "whatever commas its bytes happen to contain");
                if (*q == ',') n++;
            }
            DCHECK(q < e + span && *q == ']',
                   "an @S numeric array ran past the end of its own record without closing — the count would "
                   "be taken over bytes belonging to the next entry");
            return n;
        }
    DFAILF("the parked @S entry %s <- %s carries no `%s` — solve.h declares that array for every parked entry, "
           "so the shape has moved under this reader and a length read off it would be a fact about nothing",
           sink, src, key);
    return 0;
}

/* The distinct sink writes a deriving search's probe reached. A search that has pushed no probe (one the cold tier
   rebuilt and no pick has run) emits `probes:0` and no `witnessed`, as solve.c decides both on cand_probes. */
int s_nwit(const char *js, const char *sink, const char *src) {
    return s_num(js, sink, src, "probes") > 0 ? s_num(js, sink, src, "witnessed") : 0;
}
/* THE TWO RUNGS BETWEEN `RAN` AND `ARRIVED`, AND THEY ARE READ FOR EVERY DERIVED SEARCH RATHER THAN FOR ONE.
 * A DERIVED class builds nothing until its CONTEXT PROBE reaches the sink — the §12 / §13.2.5 state is read off
 * the string a REAL run handed the write and there is no other observation to read one off — so `-atsink=0`
 * stands for FOUR facts that take four different actions: never scheduled, scheduled and never got to the sink,
 * got there and built no escape, built one that never arrived. `-seen`/`-ran` split the first off. These two
 * split the rest, and they were computed for exactly ONE of the five derived searches this fixture drives while
 * the producer emitted them for all of them — a rung whose ABSENCE and whose ZERO read alike, which is the tell
 * §@S names, present in the very instrument built to end it.
 * THE FACTS ARE THE PRODUCER'S AND ARE NOT RE-DERIVED HERE. solve.h declares `witnessed` as the number of
 * DISTINCT sink writes whose string this search stored (learn_witness dedups by text), `probes` as how many of
 * `payloads`' LEADING entries are inert locators, and `survivedBy` as one entry per `payloads` entry — so
 * `survivedBy` length past `probes` IS "this search has constructed an escape", stated at the field's own
 * declaration and asserted at queue_derived. Deciding either from POSITION would be a view restating a producer
 * fact it cannot check.
 * THE FIRED ARM IS A POSITIVE STATEMENT AND NOT A HOLE: a fired record carries the reproduction envelope in
 * place of the search's counters, and a search that fired has BY CONSTRUCTION witnessed a context and built the
 * escape that fired. S_UNSEEN is the other end — there is no record to ask, and asking one would abort inside
 * s_num for a document that simply never detected this sink.
 * ASKED ONLY OF A DERIVING CLASS. `witnessed` is emitted where the search holds a probe, so a single-context
 * class (SINK_URL states its two written-down vectors at detection and runs no probe at all) has no such field,
 * and a 0 read for one would say "the probe never arrived" about a search that has none. s_num aborts there by
 * name rather than defaulting, which is what keeps that a routing question and not a silent zero. */
int s_witnessed(const char *js, const char *sink, const char *src, int stage) {
    if (stage == S_FIRED)  return 1;
    if (stage == S_UNSEEN) return 0;
    return s_nwit(js, sink, src) > 0;
}
int s_derived(const char *js, const char *sink, const char *src, int stage) {
    if (stage == S_FIRED)  return 1;
    if (stage == S_UNSEEN) return 0;
    return s_arraylen(js, sink, src, "survivedBy") > s_num(js, sink, src, "probes");
}

/* THE TWO RUNGS BELOW `-witnessed`, AND THE LOWER OF THEM IS THE ONLY ONE ON THE RUNWAY. §@S(i) requires every
 * rung to have an observation site STRICTLY BEFORE the thing it is a distance to, and names the failure by
 * name: a fitness whose sites all sit at or past the sink "is not a distance at all, it is the outcome
 * restated". Read against this file that was exact — `-seeded` is flow creation and `-ran` is a switch-in, and
 * then the ladder jumped straight to `-witnessed`, which is the CONTEXT PROBE arriving AT the sink. Everything
 * between "the WFQ gave this search the thread" and "its bytes were in a string a sink was handed" was one
 * unmeasured gap, and every 0 above `-ran` sat behind it.
 * `substituted` IS THE RUNG IN THAT GAP AND THE PRODUCER HAS EMITTED IT ALL ALONG. solve.c raises it from
 * solve_observe_substitution, which solver/concolic.c calls at the moment it performs the substitution — the
 * SOURCE READ, which is the last point in the program strictly before any sink — and solve.h declares it
 * unconditional on every parked entry. Nothing in this file read it, so `-ran=1, -witnessed=0` went on saying
 * two opposite things at once:
 *   substituted:0  the candidate flows held the thread and none of them reached its own source read. A
 *                  question about the PATH IN FRONT OF THE SOURCE — a gate turning the flows away — and
 *                  nothing whatever about the payload, the filter or the sink.
 *   substituted:D  the bytes ARE in the page's own program and the distance question begins there.
 * That is CLAUDE.md's own tell (an observation with a computed writer and no reader is not a mechanism) inside
 * the instrument built to end it, and it is the one rung a search sitting at `turns:0` would report differently
 * from a search whose flows run and are turned back.
 * `sinkStrings` IS THE NEXT ONE UP AND ITS SITE IS AT A SINK, WHICH IS WHY IT IS A SEPARATE ROW AND NOT THIS
 * ONE. It counts every string a code-execution sink was handed while this search's substitution was live —
 * class-independently, on the RUNNING FLOW'S search, wherever the bytes surface — so it is what splits
 * `substituted:D, -witnessed=0` into "no sink has run at all while these bytes were live" (a distance question)
 * and "sinks RAN and this search's probe was in none of their strings" (a question about the page's own
 * transform or routing). Those take opposite work.
 * THE FIRED ARM IS A POSITIVE STATEMENT FOR BOTH, on the same ground s_witnessed states it: a fired record
 * carries the reproduction envelope in place of the search's counters, and a PoC exists only because a breakout
 * arrived at a sink — breakout_arrived DCHECKs `substituted > 0` at the arrival and filter_survived raises
 * `sinkStrings` on the same string one call earlier, at all three sink classes. S_UNSEEN is the other end:
 * there is no record to ask.
 * ASKED OF EVERY CLASS, WHICH IS THE ONE PLACE THESE DIFFER FROM `witnessed`. solve.c emits `witnessed` only
 * where `derive != SINK_DERIVE_NONE`, so the single-context URL search has no such field and no such row; both
 * of these are emitted unconditionally for every parked entry, and solve.c says why in as many words — "the
 * zero is the load-bearing reading in both cases, so there is no absence here to read positively". So the URL
 * search gains both rungs, and it is the search for which they say the most: it has no derivation to wait on,
 * so `-ran=1, -substituted=0` on it is a pure statement about the path to the source read. */
int s_substituted(const char *js, const char *sink, const char *src, int stage) {
    if (stage == S_FIRED)  return 1;
    if (stage == S_UNSEEN) return 0;
    return s_num(js, sink, src, "substituted") > 0;
}
int s_sinkstrings(const char *js, const char *sink, const char *src, int stage) {
    if (stage == S_FIRED)  return 1;
    if (stage == S_UNSEEN) return 0;
    return s_num(js, sink, src, "sinkStrings") > 0;
}

/* AND THE ONE RUNG BELOW `-substituted`, WHICH IS THE FIRST THING IN THIS FILE OBSERVED STRICTLY BEFORE THE
 * SOURCE READ. Every rung above it — the delivery, the survival fraction, the two sink booleans — has its site
 * AT or PAST a point the candidate has to arrive at, so with all of them at 0 this fixture could say only that
 * the runs "ended before their own source read" and nothing whatever about how far they got. On a runway of
 * hundreds of statements that is the whole remaining question, and it is §@S(i)'s own objection ("a candidate
 * 800 gates into its replay and one that has not yet reached its own SOURCE READ both stand at exactly 0")
 * arriving in the instrument rather than in the comparator.
 * THE FACT IS THE PRODUCER'S. solve.c emits `runwayPerMille` as the search's BEST reading of flow.h's
 * `cand_replay` — the fraction of a candidate's own recorded decision path that a run has REPLAYED, written by
 * flow.c's flow_observe_replay one arm at a time and pinned to 1.0 at the delivery — so this row is a read and
 * not a re-derivation. THE BOOLEAN IS `> 0` AND NOT `== 1000` because a saturation row would be a
 * second question and the number itself is in the document for whoever is asking it.
 * THE SENTENCE HERE SAID THERE ARE TWO STATES THAT TAKE OPPOSITE WORK — "the replay was turned back at its
 * first arm" and "it moved at all" — AND THERE ARE THREE. The third is a search that was never OFFERED an
 * arm: flow_observe_replay is reached only from the one line that CONSUMES a recorded arm, so a candidate
 * with no recorded path to replay never reaches the observation site at all and this fraction stays at its
 * initial 0, byte-identical to a first-arm refusal. That is a question about the DETECTION rather than about
 * any gate, and the two take opposite work.
 * IT IS STILL CORRECT ABOUT THIS ROW, WHICH IS WHY IT IS REWRITTEN RATHER THAN DELETED: `> 0` over `== 1000`
 * is an argument about the SATURATION end, and the third state sits at the zero end, so the boolean this row
 * computes is unchanged. What was wrong is the count of what its 0 covers.
 * THE DISCRIMINATORS ARE IN THE DOCUMENT AND NOT IN THIS ROW. solve.c emits `runwayArms` beside the fraction
 * — the length of the frozen re-injection path, so 0 there is "no candidate had anything to replay" and N
 * there beside a 0 fraction is the first-arm reading — and `runwayWalked`/`runwayOf`, the fraction's own
 * operands, which separate a consumed arm from one the per-mille conversion rounded away.
 * A ROW ASSERTING `runwayArms > 0` IS NOT ADDED, AND DELIBERATELY: for a source read with no gate in front of
 * it a zero-length frozen path is the CORRECT answer, so such a row would fail by design on exactly the
 * population this fixture binds to `location.hash`, which is the wrong shape for a gate.
 * THE FIRED AND UNSEEN ARMS ARE s_substituted's, on its ground exactly: a fired record carries the reproduction
 * envelope instead of the counters, and a search that fired has by construction delivered, which pins this rung
 * to its ceiling; S_UNSEEN has no record to ask and s_num would abort rather than default. */
int s_runway(const char *js, const char *sink, const char *src, int stage) {
    if (stage == S_FIRED)  return 1;
    if (stage == S_UNSEEN) return 0;
    return s_num(js, sink, src, "runwayPerMille") > 0;
}

/* HOW MANY TIMES THIS SEARCH'S DELIVERY PROBE REACHED A SINK, AND -1 WHERE IT HOLDS NONE — the reader
 * `deliveryProbed` was emitted for and did not have.
 * THE FIELD IS CONDITIONAL, SO THE ABSENCE IS PART OF THE ANSWER AND MUST NOT BE COLLAPSED INTO THE ZERO. That
 * is the whole defect it was added to close one level down: solve.h declares it ABSENT where the search holds
 * no delivery probe and `0` where it holds one that has not arrived, and those are a ROUTING fact and a
 * DISTANCE fact. Reading an absent key as 0 would state that a class which runs no such probe has one that
 * never arrived — so presence is asked first, with s_field over the key's own bytes, and s_num (which aborts by
 * name on an absent key) is only reached once the key is known to be there.
 * -1 AND NOT A BOOLEAN PAIR, because the two questions want two rows off ONE read: a second call would ask the
 * same record twice and could answer a different instant of a live run, which is the reading-two-moments defect
 * this file already refuses one row up (see the frontier census taken once per table). */
int s_delivery_probed(const char *js, const char *sink, const char *src) {
    if (!s_field(js, sink, src, ",\"deliveryProbed\":")) return -1;
    return s_num(js, sink, src, "deliveryProbed");
}

/* One JSON string starting at its opening quote `p`, decoded into `out`; answers the byte past its closing
   quote. Decodes the escapes json_buf_str writes for ASCII; anything else is refused by name. */
static const char *s_json_str(const char *p, const char *end, char *out, size_t cap) {
    size_t o = 0;

    CHECK(p < end && *p == '"', "an @S string field was read from a byte that does not open a JSON string");
    for (p++; p < end && *p != '"'; p++) {
        char c = *p;
        if (c == '\\') {
            p++;
            CHECK(p < end, "an @S JSON string ends inside an escape");
            switch (*p) {
            case '"': case '\\': case '/': c = *p; break;
            case 'n': c = '\n'; break;
            case 't': c = '\t'; break;
            case 'u': {
                unsigned v = 0;
                CHECK(p + 4 < end && sscanf(p + 1, "%4x", &v) == 1 && v < 0x80,
                      "an @S JSON string carries a \\u escape outside ASCII, which no fixture payload holds");
                c = (char)v; p += 4; break;
            }
            default: CHECK_FAIL("an @S JSON string carries an escape json_buf_str does not write");
            }
        }
        CHECK(o + 1 < cap, "an @S JSON string does not fit its reader's buffer — a truncated payload would be "
                           "judged on a prefix of its bytes");
        out[o++] = c;
    }
    CHECK(p < end, "an @S JSON string ran past the end of its record");
    out[o] = 0;
    return p + 1;
}

/* HOW MANY ESCAPES A PARKED SEARCH STILL HOLDS AS DELIVERABLE WHILE CARRYING A BYTE ITS SOURCE DECLARES THE
   BROWSER PERCENT-ENCODES. solve.h declares `payloads` and `withdrawn` one entry per candidate, in one order,
   with the `probes` inert locators leading; an escape the delivery table contradicts is withdrawn. A kept
   escape holding a declared byte is a breakout the browser cannot carry, judged deliverable anyway. */
int s_kept_undeliverable(const char *js, const char *sink, const char *src) {
    static const char PL[] = ",\"payloads\":[", WD[] = ",\"withdrawn\":[", ENC[] = ",\"sourceEncodes\":";
    char enc[64], pay[512];
    const char *e, *end, *p, *w, *x;
    size_t span;
    int i, probes = s_num(js, sink, src, "probes"), bad = 0;

    e = s_record(js, sink, src, &span);
    CHECK(e != NULL, "the deliverable-escape census was asked of an @S record this document does not carry");
    end = e + span;
    for (x = e; x + sizeof ENC - 1 <= end && memcmp(x, ENC, sizeof ENC - 1); x++) {}
    CHECK(x + sizeof ENC - 1 <= end, "a parked @S search over a percent-encoding source carries no `sourceEncodes`");
    s_json_str(x + sizeof ENC - 1, end, enc, sizeof enc);
    for (p = e; p + sizeof PL - 1 <= end && memcmp(p, PL, sizeof PL - 1); p++) {}
    for (w = e; w + sizeof WD - 1 <= end && memcmp(w, WD, sizeof WD - 1); w++) {}
    CHECK(p + sizeof PL - 1 <= end && w + sizeof WD - 1 <= end,
          "a parked @S record carries no `payloads` or no `withdrawn` — solve.h declares both on every one");
    p += sizeof PL - 1; w += sizeof WD - 1;
    for (i = 0; *p != ']'; i++) {
        char *wend;
        long kept;

        if (i) { CHECK(*p == ',' && *w == ',', "an @S candidate array is not comma-separated"); p++; w++; }
        p = s_json_str(p, end, pay, sizeof pay);
        kept = strtol(w, &wend, 10);
        CHECK(wend != w, "`withdrawn` holds fewer entries than `payloads` — solve.h declares them one per candidate");
        w = wend;
        if (i >= probes && kept == 0 && strpbrk(pay, enc)) bad++;
    }
    CHECK(*w == ']', "`withdrawn` holds more entries than `payloads` — solve.h declares them one per candidate");
    return bad;
}

/* One composer's bytes flattened for a fixture's string reads; NULL when the allocator refused them. */
static char *tf_take(int (*compose)(JsonBuf *)) {
    JsonBuf b = JSON_BUF_AT_REST;

    compose(&b);
    return json_buf_take(&b);
}

/* The `boot-fork` row's census reading: folds its clauses into `row` and `why`, and answers whether this run
   decided `state.admin`'s branch rather than forking it, the state the rows of `isolation` and
   `accessorfork` route on. */
int tf_boot_fork(int *row, const char **why) {
    /* ─── DID THE BRANCH FORK AT ALL — THE ONE BIT NO ROW IN THIS DOCUMENT MEASURED ────────────────────────
       Every row about `if (cfg.admin)` — the seven above, and every `*fork` row in this file — asks whether an
       ARM EMITTED, and an arm emits only if its flow was created AND scheduled AND ran to its own sink. So all
       of them go 0 together for a branch that never forked, for a sibling never handed the thread, and for a
       delta that was lost, and none of them can name the first. That first state is the one §Solver-half
       forbids by name: server-injected absent state stays SYMBOLIC and "a loaded `features.admin:false` must
       NOT concretize the gate, or the admin endpoint is lost". A concretized gate is not a slow arm — it is
       the headline claim of this tool, "learn the LOGGED-IN API surface WHILE LOGGED OUT", not happening.
       IT IS A BIT THE SCHEDULE CANNOT MOVE ONLY IN ONE DIRECTION, AND THIS PARAGRAPH USED TO CLAIM BOTH. The
       fork census is keyed by the PREDICATE (solver/decide.h: "two forks at one source and operation are one
       row however many call sites spell it"), so a row APPEARS the instant the branch forks — that half is
       true and is what makes a 1 here mean the fork happened whatever the sibling later does. What stood
       beside it was "and stands there whether the sibling ever runs, emits, parks or is outranked", and that
       is FALSE: it enumerates four ways a row might be thought to vanish and misses the one the table is
       built on. `g_fork_keys` is SPACE-SAVING at DECIDE_FORK_KEYS=64 rows, and ss_admit's third case is that
       on a full table "the LIGHTEST row gives up its NAME" — so residency is a frequency question, and the
       schedule decides which OTHER predicates run how often, which decides what evicts what.
       AND THIS KEY IS THE MOST EVICTABLE ROW THE TABLE CAN HOLD, which is why the omission lands exactly
       here rather than somewhere harmless. `state.admin` is minted ONCE (absent.c reads it at `var cfg = {
       admin: state.admin };` and the object literal holds that one value), so every later `cfg.admin` site
       shares its key and the FIRST fork is the only one that files: a flow that has decided the branch does
       not re-ask it. A count-1 row admitted during boot is the argmin of a filling table, so it is the first
       name evicted — the one row of this census whose absence a reader must NOT read as never-filed.
       So absence is two states and the census publishes the discriminator. decide_fork_json
       writes `_the most any site this table is not holding can have taken` on every object that has rows at
       all, and its own note states the bit this row needs: "`spill == 0` IS `every key ever seen is
       resident`". Above zero, absence is Space-Saving's silence and this row may say nothing about the
       branch. A 1 here beside a 0 on `role-public` still separates (fork happened, arm did not arrive) from (no
       fork); what the clauses below add is that a 0 no longer collapses those last two into the first.
       THE NEEDLES ARE COMPOSED BY THE ENGINE'S OWN SPELLER, never typed as bytes: `concolic_ident_compose` is
       the ONE encoding every constraint key is written in, so a probe that restated `<len>:<bytes>` here would
       be the second copy of a fact concolic.c owns and would silently read a name nothing writes the day the
       encoding moves. What is typed is `state` and `admin`, which are this fixture's own program text one
       screen up (`var cfg = { admin: state.admin };`) — absent.c spells an injected member's `src` UNBRACED
       (`{state}` is the display SHAPE and `state` is the identity), which is why the first field is not the
       braced form the emitted records carry.
       CLAUSE 1 IS THE CONTROL AND IT IS WHAT MAKES CLAUSE 2 READABLE. If no key in the table names this source
       at all, then either no gate over the whole injected-state surface forked — which is a bigger finding
       than this row's own and is stated as such — or the source tag is not what this probe composed, and
       either way clause 2's silence is not evidence about the branch. Only with clause 1 green does clause 2's
       absence mean the predicate is missing from a table that holds its siblings.
       RESIDUAL. WHAT IS NOT COVERED: the ENCODING is derived and the three TAGS are restated — `"s"`
       (concolic.c's concolic_new, a source read), `"."` (its concolic_exotic_get, a member read) and
       `"branch"` (decide.c's decide_key, which wraps the branch identity before the census files it). Clause 1
       covers the first, because a wrong `"s"` makes it red; a change to either of the other two would redden
       clause 2 exactly as a branch that did not fork does. WHAT THE NEXT DIFF BUILDS: an accessor on
       solver/decide.h that hands a probe the CONSTRAINT KEY of a named source member — `decide_key_of_member(
       "state", "admin")`, composed by the same three calls the engine makes — so all three tags are asked of
       the files that own them exactly as the encoding already is. HOW ITS ABSENCE WOULD SHOW: clause 1 green
       and clause 2 red on a run whose `role-public` is 1 — a branch that demonstrably forked while this row
       says it did not, which is impossible if the composed key is right. That combination is the falsifier to
       check FIRST if this row ever reads 0 on a run where any arm of this gate emitted. */
    const char *bootfork_why = *why;
    int bootfork_tt = *row;
    /* THE ONE OF `boot-fork`'s FAILING STATES THAT SPEAKS FOR THE ROWS BELOW IT, hoisted because they
       must ROUTE on it rather than on the row. A branch this run DECIDED has no sibling, so every
       schedule sentence under `role-public` is about nothing; a branch that forked and was EVICTED
       from a full census, or filed under a shape, has one — and reading those two as `no sibling`
       is the misdirection this repair exists to remove, since it withholds the schedule reading in
       exactly the state where the schedule is the answer. */
    int bootfork_decided = 0;
    {
        char *fa = tf_take(decide_fork_json);
        const char *sfield[1], *mfield[2], *bfield[1];
        char *sid, *mid, *key;
        char q[256];
        int qn;
        /* THE CENSUS'S OWN STATEMENT ABOUT THE KEYS IT IS NOT HOLDING, and it is READ rather than assumed
           because the alternative is this row accusing the engine of concretizing §Boot's gate on the
           evidence that a 64-slot table evicted a count-1 name. It is decide_fork_json's own literal and is
           the one fact this block restates from that file — see the residual under the ladder. */
        static const char BOUND[] =
            "\"_the most any site this table is not holding can have taken\":";
        const char *bp;
        int complete, named, resident;

        CHECK(fa, "the fork census could not render — this row's whole claim is a function of that table, and "
                  "the question it answers (did §Boot's own gate fork) has no other statement anywhere in "
                  "this document");
        sfield[0] = FIXTURE_STATE_SRC;
        sid = concolic_ident_compose("s", sfield, 1);          /* concolic.c's concolic_new: a source read */
        mfield[0] = sid; mfield[1] = "admin";
        mid = sid ? concolic_ident_compose(".", mfield, 2) : NULL;  /* its concolic_exotic_get member read */
        /* …AND THE THIRD WRAP, WHICH IS THE ONE A TWO-LEVEL COMPOSITION WOULD HAVE MISSED SILENTLY. The census
           is filed under decide.c's `decide_key`, which is `compose("branch", {branch identity}, 1)` and NOT
           the identity itself — so a needle built to the value's own key is a SUBSTRING of the real one, the
           quoted match fails, and this row would have accused the branch of never forking on every run there
           has ever been. It is in the diff because it was caught by reading decide_key rather than by the
           row going red, which is the direction that does not announce itself. */
        bfield[0] = mid;
        key = mid ? concolic_ident_compose("branch", bfield, 1) : NULL;
        DCHECK(sid != NULL && mid != NULL && key != NULL,
               "the engine's own identity speller refused one of the three compositions that build the "
               "constraint key of `state.admin`, every field of which is a present literal — "
               "concolic_ident_compose returns NULL only for an ABSENT member, so this is the speller's "
               "contract having changed under a probe that reads it");
        qn = snprintf(q, sizeof q, "\"%s\"", key);
        DCHECK(qn > 0 && (size_t)qn < sizeof q,
               "the quoted constraint key did not fit its needle buffer — a truncated key is a PREFIX match "
               "against a table whose keys are length-prefixed, so this row would answer about some other "
               "predicate; raise q[] here");
        named    = !!strstr(fa, sid);
        resident = !!strstr(fa, q);
        bp       = strstr(fa, BOUND);
        /* decide_fork_json emits that member with EVERY non-empty object — its own comment says a member
           that came and went "cannot be told from a member a PRODUCER PREDATING IT never wrote" — and rows
           exist only where forks were counted. So rows without the bound is this probe and that writer
           disagreeing about the object's shape, not a census with nothing to say. */
        DCHECK(!named || bp != NULL,
               "the fork census published ROWS and not the bound on the keys it is not holding — that member "
               "is written with every non-empty object precisely so a reader can tell an EVICTED key from one "
               "never seen, so its absence beside rows means this probe is reading a census shape "
               "decide_fork_json no longer writes, and the clauses below would silently go back to reading "
               "Space-Saving's silence as a concretized gate");
        complete = bp != NULL && strtol(bp + sizeof BOUND - 1, NULL, 10) == 0;
        fold_row(&bootfork_tt, &bootfork_why, named,
                 "NO PREDICATE OVER THE `state` SOURCE FORKED IN THIS RUN: the fork census names that source "
                 "in no key at all. Either the whole injected-state surface is being DECIDED rather than "
                 "forked — which §Solver-half forbids and which would cost this document every gated arm it "
                 "has, not just the boot one — or this probe composed a source identity the engine does not "
                 "use, and the clauses below are then silent about the branch rather than negative about it");
        /* THE ACCUSATION IS NOW THE NARROWEST CLAUSE AND NOT THE WIDEST, which is the whole of this repair.
           It stood as `strstr(fa, q)` alone and therefore fired on two states — a gate that was decided and a
           name a full table evicted — of which only the first is the thing it names. `fold_row` keeps the
           FIRST failing clause, so the order below is what routes each of them to its own sentence: this clause
           can only be reached when the census is COMPLETE (nothing has ever been excluded) and the branch has no
           row, which is the one state in which "it did not fork" is the only reading left. */
        bootfork_decided = named && !resident && complete;
        fold_row(&bootfork_tt, &bootfork_why, resident || !complete,
                 "the `state` source forks elsewhere, this census has NEVER EXCLUDED A KEY, and `state.admin` "
                 "is not in the predicate table: §Boot's own `if(cfg.admin)` was "
                 "DECIDED by a concrete operand rather than forked into two arms. That is the concretized "
                 "gate §Solver-half forbids for server-injected absent state, and it is upstream of every "
                 "`*fork` row in this file — a sibling that was never created cannot be starved, lost or "
                 "short of its sink");
        fold_row(&bootfork_tt, &bootfork_why, resident,
                 "THIS RUN CANNOT SAY: `state.admin` is not in the fork table and the census reports that it "
                 "has EXCLUDED keys, so Space-Saving's silence and a branch that never forked are the same "
                 "absence here. This key is the most evictable row the table can hold — it is filed once, at "
                 "boot, and every later `cfg.admin` site shares it — so an eviction is the LIKELIER of the "
                 "two and the concretized-gate reading above is withheld rather than published. Read the "
                 "census's own bound beside this row; raise DECIDE_FORK_KEYS to resolve it");
        /* Named residual. Not covered: `BOUND` is decide.c's literal restated here, which is the second copy
           of a fact that file owns — the same debt the three tags above carry, one level out. Next diff
           builds: `decide_fork_bound()` on solver/decide.h, answering the excluded-mass bound as a long
           from the table itself. How its absence would show: the DCHECK above fires the day decide_fork_json
           renames that member, because rows without it is a shape that writer does not produce. */
        free(key); free(mid); free(sid); free(fa);
    }
    *row = bootfork_tt;
    *why = bootfork_why;
    return bootfork_decided;
}
