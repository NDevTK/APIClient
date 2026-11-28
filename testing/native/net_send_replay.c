/* Sends the requests on stdin through net_send in one partition, for testing/wire_native.mjs to compare with what
   Chrome sent. One line per statement, tab-separated:

     endpoint <host:port:address> <ca pem>
     request <method> <url> <weight>
     header <name> <value>
     send

   Each send answers `reply <status> <protocol> <body bytes>`, or `error <message>`. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "net_send.h"

int main(int argc, char **argv) {
    CHECK(argc == 2, "usage: net_send_replay <top-level site>");
    NetPartition *p = net_partition_create(argv[1]);
    NetHeader headers[128];
    size_t nheaders = 0;
    char method[16] = "", url[4096] = "";
    int weight = 0;
    char *line = NULL;
    size_t cap = 0;
    ssize_t n;
    while ((n = getline(&line, &cap, stdin)) > 0) {
        if (line[n - 1] == '\n') line[--n] = '\0';
        char *rest = line, *verb = strsep(&rest, "\t");
        if (!strcmp(verb, "endpoint")) {
            char *hpa = strsep(&rest, "\t");
            CHECK(hpa && rest, "net_send_replay: an endpoint is <host:port:address> <ca pem>");
            net_partition_endpoint_for_test(p, hpa, rest);
        } else if (!strcmp(verb, "request")) {
            char *m = strsep(&rest, "\t"), *u = strsep(&rest, "\t");
            CHECK(m && u && rest && strlen(m) < sizeof method && strlen(u) < sizeof url,
                  "net_send_replay: a request is <method> <url> <weight>");
            strcpy(method, m);
            strcpy(url, u);
            weight = atoi(rest);
            nheaders = 0;
        } else if (!strcmp(verb, "header")) {
            char *name = strsep(&rest, "\t");
            CHECK(name && rest && nheaders < sizeof headers / sizeof *headers, "net_send_replay: a header is <name> <value>");
            headers[nheaders].name = strdup(name);
            headers[nheaders].value = strdup(rest);
            nheaders++;
        } else if (!strcmp(verb, "send")) {
            NetRequest r = { .method = method, .url = url, .headers = headers, .nheaders = nheaders,
                             .priority_weight = weight };
            NetReply out;
            char err[256];
            if (net_send(p, &r, &out, err, sizeof err)) printf("reply\t%ld\t%s\t%zu\n", out.status, out.protocol, out.body_len);
            else printf("error\t%s\n", err);
            fflush(stdout);
            net_reply_release(&out);
            for (size_t i = 0; i < nheaders; i++) { free(headers[i].name); free(headers[i].value); }
            nheaders = 0;
        } else CHECK_FAIL("net_send_replay: an unknown statement");
    }
    free(line);
    net_partition_destroy(p);
    return 0;
}
