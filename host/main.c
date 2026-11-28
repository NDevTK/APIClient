/* The native host's first member: one engine instance of the shipped WASM build, seated at one document and
   stepped until its frontier is done, its result document printed as `@RESULT <json>`.
     apiclient-host --engine <qjs.wasm>   < one `document` record
   The record is test_forced.c's `--abi` document record (engine/top_level_facts.mjs's documentRecord composes
   it), so the native engine build and this host are seated from one statement of the document and its facts,
   and their answers are compared over identical inputs. Fields are tab-separated; bytes cross base64'd. */
#include <limits.h>
#include <openssl/evp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "engine_abi.h"
#include "engine_instance.h"
#include "qjs_abi.h"
#include "solver/step_answer.h"

static char *read_record(void)
{
    char *line = NULL;
    size_t cap = 0;
    ssize_t n = getline(&line, &cap, stdin);

    CHECK(n > 0, "this host was started with no document record on its standard input");
    if (line[n - 1] == '\n') line[n - 1] = 0;
    return line;
}

/* One field; a missing one is a writer and this reader disagreeing about the grammar, refused. */
static char *take(char **p, const char *what)
{
    char *f = *p, *tab;

    CHECKF(f != NULL, "the document record carries no field where its %s belongs", what);
    tab = strchr(f, '\t');
    if (tab) { *tab = 0; *p = tab + 1; } else *p = NULL;
    return f;
}

/* A field carrying bytes: RFC 4648 §4 base64 with padding, as Node's Buffer writes it. EVP_DecodeBlock answers
   whole 3-byte groups, so the pad characters' zero bytes are dropped. A guard NUL follows the bytes. */
static char *take_bytes(char **p, const char *what, size_t *len)
{
    const char *b64 = take(p, what);
    size_t n = strlen(b64), pad = 0;
    char *out;
    int got;

    CHECKF(n % 4 == 0, "the %s field's base64 is %zu characters, not whole quanta", what, n);
    CHECKF(n / 4 * 3 < INT_MAX, "the %s field is longer than the decoder takes", what);
    out = malloc(n / 4 * 3 + 1);
    CHECK(out != NULL, "OOM decoding a document record field");
    got = n ? EVP_DecodeBlock((unsigned char *)out, (const unsigned char *)b64, (int)n) : 0;
    CHECKF(got >= 0, "the %s field is not base64", what);
    if (n && b64[n - 1] == '=') pad++;
    if (n > 1 && b64[n - 2] == '=') pad++;
    *len = (size_t)got - pad;
    out[*len] = 0;
    return out;
}

/* The test_forced.c abi_main order: init, load to completion, the peer reference and arrival, begin. */
static void seat(char *rec)
{
    char *p = rec, *headers, *html, *csp, *csp_ro;
    const char *url, *doc_id, *top, *self, *coep, *coep_ep, *coep_ro, *coep_ro_ep, *referrer_policy;
    const char *parent, *opener, *container, *ancestors, *frame_owner, *sandbox, *referenced, *arrival;
    size_t html_n, n;
    int r;

    CHECK(!strcmp(take(&p, "verb"), "document"), "the record is not a `document` record");
    url = take(&p, "address");
    doc_id = take(&p, "document name");
    headers = take_bytes(&p, "response header block", &n);
    html = take_bytes(&p, "document bytes", &html_n);
    CHECK(html_n <= UINT_MAX, "the document is longer than qjs_init's length parameter names");
    top = take(&p, "top-level creation URL");
    csp = take_bytes(&p, "inherited CSP list", &n);
    csp_ro = take_bytes(&p, "inherited CSP report-only list", &n);
    self = take(&p, "inherited CSP self-origin");
    coep = take(&p, "inherited embedder policy");
    coep_ep = take(&p, "inherited embedder policy reporting endpoint");
    coep_ro = take(&p, "inherited embedder policy report-only value");
    coep_ro_ep = take(&p, "inherited embedder policy report-only endpoint");
    referrer_policy = take(&p, "inherited referrer policy");
    parent = take(&p, "parent navigable");
    opener = take(&p, "opener navigable");
    container = take(&p, "container permissions policy");
    ancestors = take(&p, "ancestor origins");
    frame_owner = take(&p, "container frame element margins");
    sandbox = take(&p, "creation sandboxing flags");
    referenced = take(&p, "peer reference");
    arrival = take(&p, "arrival grade");
    CHECKF(p == NULL, "the document record carries a field after its last: [%s]", p ? p : "");
    CHECKF(!strcmp(referenced, "0") || !strcmp(referenced, "1"), "the peer reference `%s` is neither 0 nor 1",
           referenced);
    r = qjs_init(html, (unsigned)html_n, url, doc_id, headers, top, csp, csp_ro, self, coep, coep_ep, coep_ro,
                 coep_ro_ep, referrer_policy, parent, opener, container, ancestors, frame_owner, sandbox);
    DCHECKF(r == 0, "qjs_init refused the document (%d)", r);
    while ((r = qjs_load()) == 1) {}
    DCHECKF(r == 0, "qjs_load answered %d, neither 1 (more) nor 0 (installed)", r);
    qjs_set_referenced(referenced[0] == '1');
    qjs_set_arrival(arrival);
    qjs_begin("", "");
    free(html);
    free(headers);
    free(csp);
    free(csp_ro);
}

/* Steps the frontier until it is done or stalls unpaid. This member has no egress and no peer: a request the
   frontier owes or a cross-instance notice is a capability this host does not have yet. */
static void run(void)
{
    for (;;) {
        int step = qjs_step();

        if (*qjs_host_notices() != '\0') {
            DFAIL("the engine posted a cross-instance notice and this host has no instance registry to route it; "
                  "build the registry that holds one instance per agent cluster");
            return;
        }
        if (step == ENGINE_STEP_DONE) return;
        DCHECKF(step == ENGINE_STEP_YIELD || step == ENGINE_STEP_STALLED, "qjs_step answered %d", step);
        if (*qjs_pending() != '\0' || *qjs_host_requests() != '\0') {
            DFAIL("the frontier owes a request and this host has no egress decision or send; build the trusted "
                  "zone's network half and pay the pending list through qjs_provide or qjs_decline");
            return;
        }
        if (step == ENGINE_STEP_STALLED) return;
    }
}

int main(int argc, char **argv)
{
    const char *wasm = NULL;
    EngineInstance *inst;
    char *rec;

    for (int i = 1; i + 1 < argc; i++)
        if (!strcmp(argv[i], "--engine")) wasm = argv[++i];
    CHECK(wasm != NULL, "usage: apiclient-host --engine <qjs.wasm> < document-record");
    inst = engine_instance_new(wasm);
    engine_abi_bind(inst);
    rec = read_record();
    seat(rec);
    run();
    printf("@RESULT %s", qjs_result());
    for (const char *page = qjs_result_next(); *page; page = qjs_result_next()) fputs(page, stdout);
    printf("\n");
    fflush(stdout);
    qjs_teardown();
    free(rec);
    engine_abi_unbind();
    engine_instance_delete(inst);
    return 0;
}
