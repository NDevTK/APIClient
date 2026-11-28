/* The egress decision as a process: one zone, built from the statements on stdin, answering each question in
   safe-fetch.js's vocabulary. testing/egress_native.mjs drives it with the questions the egress row tables ask,
   so the native component answers the same rows as the JavaScript oracle. One line per statement, tab-separated:

     attacker-site <site>
     row <origin> <signal or site setting> <value,value,...>
     stated
     permit <origin> <signal> <value> <allow|withdraw>
     widen <origin>
     unwiden <origin>
     decide url=<href> destination=<d> provenance=<p> doc=<reach>,<driven>,<pinned> pinned=<m> actor=<a>
            driven=<m> address=<c> body=<c> method=<verb> credentialed=<yes|no> headers=<absent|class,class,...>
     cross <target origin> <marks> <reach>,<driven>,<pinned>

   Each question answers `vector <signal>=<value>...` and then `admitted default <arm> <why>`,
   `admitted widened <origin>`, or `refused <signal>=<value>`. Input is this project's own runner's, so a malformed line is a CHECK. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "egress_policy.h"

static int word(const char *const *words, const char *w) {
    for (int i = 0; words[i] != NULL; i++)
        if (strcmp(words[i], w) == 0) return i;
    CHECK_FAIL("egress_answer: a fact word outside its vocabulary");
}

static const char *const REACH[] = { "observed", "derived", "forced", NULL };
static const char *const PINNED[] = { "pinned", "unpinned", "unstated", NULL };
static const char *const ACTOR[] = { "page", "tool", NULL };
static const char *const DRIVEN[] = { "driven", "undriven", "unstated", NULL };
static const char *const BYTES[] = { "concrete", "example", "unknown", "unstated", NULL };
static const char *const BODY[] = { "none", "concrete", "example", "unknown", NULL };

static EgressDocRecord doc_of(char *s) {
    char *reach = strtok(s, ","), *driven = strtok(NULL, ","), *pinned = strtok(NULL, ",");
    CHECK(reach && driven && pinned, "egress_answer: a document record is <reach>,<driven>,<pinned>");
    EgressDocRecord d = { (EgressReach) word(REACH, reach), strcmp(driven, "driven") == 0,
                          strcmp(pinned, "pinned") == 0 };
    CHECK((d.driven || strcmp(driven, "undriven") == 0) && (d.pinned || strcmp(pinned, "unpinned") == 0),
          "egress_answer: a document record's marks are driven|undriven and pinned|unpinned");
    return d;
}

static void answer(EgressDecision d) {
    fputs("vector", stdout);
    for (int s = 0; s < EGRESS_SIGNAL_COUNT; s++)
        printf("\t%s=%s", egress_signal_name((EgressSignal) s), egress_signal_value_name((EgressSignal) s, d.vector.value[s]));
    if (d.admitted == EGRESS_ADMIT_DEFAULT) printf("\nadmitted\tdefault\t%d\t%s\n", d.arm, d.why);
    else if (d.admitted == EGRESS_ADMIT_WIDENED) printf("\nadmitted\twidened\t%s\n", d.origin);
    else printf("\nrefused\t%s=%s\n", egress_signal_name(d.refused),
                egress_signal_value_name(d.refused, d.vector.value[d.refused]));
}

static void decide(EgressZone *z, char *rest) {
    EgressFacts f = { 0 };
    EgressBytes classes[256];
    char *field;
    int seen = 0;
    while ((field = strsep(&rest, "\t")) != NULL) {
        char *eq = strchr(field, '=');
        CHECK(eq != NULL, "egress_answer: a decide field is name=value");
        *eq = '\0';
        const char *k = field;
        char *v = eq + 1;
        seen++;
        if (!strcmp(k, "url")) f.url = v;
        else if (!strcmp(k, "destination")) f.destination = v;
        else if (!strcmp(k, "provenance")) f.provenance = (EgressReach) word(REACH, v);
        else if (!strcmp(k, "doc")) f.doc = doc_of(v);
        else if (!strcmp(k, "pinned")) f.pinned = (EgressPinned) word(PINNED, v);
        else if (!strcmp(k, "actor")) f.actor = (EgressActor) word(ACTOR, v);
        else if (!strcmp(k, "driven")) f.driven = (EgressDriven) word(DRIVEN, v);
        else if (!strcmp(k, "address")) f.address = (EgressBytes) word(BYTES, v);
        else if (!strcmp(k, "body")) f.body = (EgressBody) word(BODY, v);
        else if (!strcmp(k, "method")) f.method = v;
        else if (!strcmp(k, "credentialed")) f.credentialed = !strcmp(v, "yes");
        else if (!strcmp(k, "headers")) {
            f.has_headers = strcmp(v, "absent") != 0;
            if (f.has_headers && *v != '\0') {
                char *c;
                while ((c = strsep(&v, ",")) != NULL) {
                    CHECK(f.header_count < sizeof classes / sizeof *classes, "egress_answer: too many headers");
                    classes[f.header_count++] = (EgressBytes) word(BYTES, c);
                }
            }
            f.header_classes = classes;
        } else CHECK_FAIL("egress_answer: an unknown decide field");
    }
    CHECK(seen == 12, "egress_answer: a decide line states every one of its twelve facts");
    answer(egress_decide(z, &f));
}

int main(void) {
    EgressZone *z = egress_zone_create();
    char *line = NULL;
    size_t cap = 0;
    ssize_t n;
    while ((n = getline(&line, &cap, stdin)) > 0) {
        if (line[n - 1] == '\n') line[--n] = '\0';
        char *rest = line, *verb = strsep(&rest, "\t");
        if (!strcmp(verb, "attacker-site")) egress_zone_set_attacker_site(z, rest);
        else if (!strcmp(verb, "stated")) egress_zone_stated(z);
        else if (!strcmp(verb, "row")) {
            char *origin = strsep(&rest, "\t"), *name = strsep(&rest, "\t");
            const char *values[64];
            size_t nv = 0;
            char *v;
            CHECK(origin && name && rest, "egress_answer: a row is <origin> <name> <values>");
            while (rest && *rest && (v = strsep(&rest, ",")) != NULL) {
                CHECK(nv < 64, "egress_answer: too many values in a row");
                values[nv++] = v;
            }
            egress_zone_state_row(z, origin, name, values, nv);
        } else if (!strcmp(verb, "permit")) {
            char *origin = strsep(&rest, "\t"), *signal = strsep(&rest, "\t"), *value = strsep(&rest, "\t");
            CHECK(origin && signal && value && rest, "egress_answer: a permit is <origin> <signal> <value> <allow>");
            egress_zone_permit(z, origin, signal, value, !strcmp(rest, "allow"));
        } else if (!strcmp(verb, "widen")) egress_zone_widen(z, rest);
        else if (!strcmp(verb, "unwiden")) egress_zone_unwiden(z, rest);
        else if (!strcmp(verb, "decide")) decide(z, rest);
        else if (!strcmp(verb, "cross")) {
            char *target = strsep(&rest, "\t"), *marks = strsep(&rest, "\t");
            CHECK(target && marks && rest, "egress_answer: a cross is <target origin> <marks> <doc>");
            answer(egress_decide_cross_document(z, target, marks, doc_of(rest)));
        } else CHECK_FAIL("egress_answer: an unknown statement");
    }
    free(line);
    egress_zone_destroy(z);
    return 0;
}
