#include <stdlib.h>
#include <string.h>

#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/framenav.h"

/* The first `navigable.navigate` record the host answered, owned; NULL before one. */
static char *g_fn_navigate;

static void framenav_host_request(const char *op, size_t len) {
    if (g_fn_navigate != NULL || len < 19 || memcmp(op, "navigable.navigate\t", 19)) return;
    g_fn_navigate = strndup(op, len);
    CHECK(g_fn_navigate != NULL, "the framenav fixture could not copy a provision record");
}

/* Field `i` of the record (0 is the operation name), copied into `out` (`cap` bytes); "" past its end. */
static const char *fn_field(int i, char *out, size_t cap) {
    const char *at = g_fn_navigate, *end;
    size_t n;

    for (; at != NULL && i > 0; i--) {
        at = strchr(at, '\t');
        if (at) at++;
    }
    if (at == NULL) return strcpy(out, "");
    end = strchr(at, '\t');
    n = end ? (size_t)(end - at) : strlen(at);
    if (n >= cap) n = cap - 1;
    memcpy(out, at, n);
    out[n] = '\0';
    return out;
}

/* The rows of the `framenav` document (fixture/framenav.h): the provision record's nesting and container fields,
   in navigable_notice.h's order after its fourteen others, and the parent's view of the frame after the move. */
static void probes_framenav(const char *js, Probe *tab, int *n) {
    char tlu[64], parent[16], policy[16], ancestors[64], owner[16], self[64], coep[32];
    const char *rec_why = NULL, *rem_why = NULL;
    int rec_tt = 1, rem_tt = 1;

    fold_row(&rec_tt, &rec_why, g_fn_navigate != NULL,
             "NOT REACHED: no navigable.navigate record, so the nested navigable's cross-origin load did not go "
             "to a peer");
    fn_field(15, tlu, sizeof tlu);
    fn_field(16, parent, sizeof parent);
    fn_field(17, policy, sizeof policy);
    fn_field(18, ancestors, sizeof ancestors);
    fn_field(19, owner, sizeof owner);
    fn_field(20, self, sizeof self);
    fn_field(21, coep, sizeof coep);
    fold_row(&rec_tt, &rec_why, !strcmp(tlu, "https://x.test/p") && parent[0] == 'W' &&
                                strcmp(policy, "null") && !strcmp(ancestors, "https://x.test") &&
                                !strcmp(owner, "7,5"),
             "the record's nesting fields are not the container's: top-level creation URL https://x.test/p, a "
             "parent identity, a §9.5 answer, ancestor origins https://x.test and margins 7,5");
    fold_row(&rec_tt, &rec_why, !strcmp(self, "https://x.test") && !strcmp(coep, "unsafe-none"),
             "the record's container is not the initiator's clone: CSP self-origin https://x.test, embedder policy "
             "unsafe-none");
    fold_row(&rem_tt, &rem_why, param_value_is(js, "/api/fn-remote", "par", "true"),
             "no /api/fn-remote record reads par=true: after the provision the iframe still had a content "
             "document, or its content window's parent was not this window");
    const Probe rows[] = {
        { "fn-nested-record", rec_tt, "/api/fn-remote", SESS_EXPLORE, rec_why },
        { "fn-remote-frame", rem_tt, "/api/fn-remote", SESS_EXPLORE, rem_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framenav);
TF_HOST(framenav, .docs = TF_HOST_DOCS("framenav"), .host_request = framenav_host_request);
