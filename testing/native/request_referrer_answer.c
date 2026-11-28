/* request_referrer.c as a process, for testing/referrer_native_rows.mjs: one question per tab-separated line,
     referrer <referrer> <policy> <client url> <current url>
     origin <serialized origin> <method> <mode> <url> <policy>
   each answered with the header value, or `-` for none. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "request_referrer.h"

int main(void) {
    char *line = NULL;
    size_t cap = 0;
    ssize_t n;
    while ((n = getline(&line, &cap, stdin)) > 0) {
        if (line[n - 1] == '\n') line[--n] = '\0';
        char *f[6] = { 0 }, *rest = line;
        int k = 0;
        while (k < 6 && (f[k] = strsep(&rest, "\t")) != NULL) k++;
        char *v = NULL;
        if (k == 5 && !strcmp(f[0], "referrer")) {
            int p = referrer_policy_named(f[2]);
            CHECK(p >= 0, "request_referrer_answer: not a referrer policy");
            v = request_referrer(f[1], (ReferrerPolicy) p, f[3], f[4]);
        } else if (k == 6 && !strcmp(f[0], "origin")) {
            int p = referrer_policy_named(f[5]);
            CHECK(p >= 0, "request_referrer_answer: not a referrer policy");
            v = request_origin_header(f[1], f[2], f[3], f[4], (ReferrerPolicy) p);
        } else CHECK_FAIL("request_referrer_answer: an unknown question");
        printf("%s\n", v ? v : "-");
        free(v);
    }
    free(line);
    return 0;
}
