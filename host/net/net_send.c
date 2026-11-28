#include "net_send.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <curl/curl.h>

#include "check.h"
#include "chrome_wire.h"

/* One easy handle per partition: curl keeps a handle's connection cache and TLS session cache on the handle, so
   reusing it pools connections within the partition and never across one. */
struct NetPartition {
    char *top_level_site;
    CURL *h;
    struct curl_slist *resolve;
};

NetPartition *net_partition_create(const char *top_level_site) {
    static bool global_init = false;
    if (!global_init) {
        CHECK(curl_global_init(CURL_GLOBAL_DEFAULT) == CURLE_OK, "libcurl's global initialization failed");
        global_init = true;
    }
    NetPartition *p = calloc(1, sizeof *p);
    CHECK(p != NULL, "out of memory creating a network partition");
    p->top_level_site = strdup(top_level_site);
    p->h = curl_easy_init();
    CHECK(p->top_level_site != NULL && p->h != NULL, "out of memory creating a network partition");
    chrome_wire_apply(p->h);
    /* curl's own cookie engine stays off (no CURLOPT_COOKIEFILE): the zone's jar for this partition writes the
       Cookie header and reads Set-Cookie from the reply. Content coding is returned as sent. */
    CHECK(curl_easy_setopt(p->h, CURLOPT_HTTP_CONTENT_DECODING, 0L) == CURLE_OK &&
          curl_easy_setopt(p->h, CURLOPT_HTTP_TRANSFER_DECODING, 1L) == CURLE_OK &&
          curl_easy_setopt(p->h, CURLOPT_FOLLOWLOCATION, 0L) == CURLE_OK,
          "libcurl refused a partition option");
    return p;
}

void net_partition_destroy(NetPartition *p) {
    curl_easy_cleanup(p->h);
    curl_slist_free_all(p->resolve);
    free(p->top_level_site);
    free(p);
}

void net_partition_endpoint_for_test(NetPartition *p, const char *host_port_address, const char *ca_pem) {
    p->resolve = curl_slist_append(p->resolve, host_port_address);
    CHECK(p->resolve != NULL && curl_easy_setopt(p->h, CURLOPT_RESOLVE, p->resolve) == CURLE_OK &&
          curl_easy_setopt(p->h, CURLOPT_CAINFO, ca_pem) == CURLE_OK,
          "libcurl refused a test endpoint");
}

typedef struct Collect {
    NetReply *out;
    size_t cap_headers, cap_body;
} Collect;

static size_t on_body(char *data, size_t size, size_t n, void *ctx) {
    Collect *c = ctx;
    size_t len = size * n;
    if (c->out->body_len + len > c->cap_body) {
        c->cap_body = (c->out->body_len + len) * 2;
        c->out->body = realloc(c->out->body, c->cap_body);
        CHECK(c->out->body != NULL, "out of memory receiving a reply body");
    }
    memcpy(c->out->body + c->out->body_len, data, len);
    c->out->body_len += len;
    return len;
}

/* Each header line of the final response; an interim (1xx) response's lines are discarded when the next status
   line starts. */
static size_t on_header(char *data, size_t size, size_t n, void *ctx) {
    Collect *c = ctx;
    size_t len = size * n;
    while (len > 0 && (data[len - 1] == '\n' || data[len - 1] == '\r')) len--;
    if (len >= 5 && strncmp(data, "HTTP/", 5) == 0) {
        for (size_t i = 0; i < c->out->nheaders; i++) {
            free(c->out->headers[i].name);
            free(c->out->headers[i].value);
        }
        c->out->nheaders = 0;
        return size * n;
    }
    const char *colon = memchr(data, ':', len);
    if (len == 0 || colon == NULL) return size * n;
    if (c->out->nheaders == c->cap_headers) {
        c->cap_headers = c->cap_headers ? c->cap_headers * 2 : 16;
        c->out->headers = realloc(c->out->headers, c->cap_headers * sizeof *c->out->headers);
        CHECK(c->out->headers != NULL, "out of memory receiving reply headers");
    }
    const char *v = colon + 1, *end = data + len;
    while (v < end && (*v == ' ' || *v == '\t')) v++;
    NetHeader *h = &c->out->headers[c->out->nheaders++];
    h->name = strndup(data, (size_t) (colon - data));
    h->value = strndup(v, (size_t) (end - v));
    CHECK(h->name != NULL && h->value != NULL, "out of memory receiving reply headers");
    return size * n;
}

static bool listed_header(const NetRequest *r, const char *name) {
    for (size_t i = 0; i < r->nheaders; i++)
        if (strcasecmp(r->headers[i].name, name) == 0) return true;
    return false;
}

bool net_send(NetPartition *p, const NetRequest *r, NetReply *out, char *err, size_t errlen) {
    CHECK(r->method != NULL && r->url != NULL && r->priority_weight >= 1 && r->priority_weight <= 256 &&
          (r->body != NULL || r->body_len == 0),
          "a send was asked for without a method, a URL, an HTTP/2 weight in 1..256, or with a length and no body");
    memset(out, 0, sizeof *out);
    struct curl_slist *list = NULL;
    size_t order_len = 1;
    for (size_t i = 0; i < r->nheaders; i++) {
        /* `name;` is curl's spelling of a header with an empty value; `name:` would remove it. */
        size_t n = strlen(r->headers[i].name) + strlen(r->headers[i].value) + 3;
        char *line = malloc(n);
        CHECK(line != NULL, "out of memory composing a request");
        if (r->headers[i].value[0] == '\0') snprintf(line, n, "%s;", r->headers[i].name);
        else snprintf(line, n, "%s: %s", r->headers[i].name, r->headers[i].value);
        list = curl_slist_append(list, line);
        free(line);
        order_len += strlen(r->headers[i].name) + 1;
    }
    /* What curl would add of its own to a request the zone composed without it. */
    static const char *const CURL_DEFAULTS[] = { "Accept", "Content-Type", "Expect" };
    for (size_t i = 0; i < sizeof CURL_DEFAULTS / sizeof *CURL_DEFAULTS; i++) {
        if (listed_header(r, CURL_DEFAULTS[i])) continue;
        char line[32];
        snprintf(line, sizeof line, "%s:", CURL_DEFAULTS[i]);
        list = curl_slist_append(list, line);
    }
    char *order = malloc(order_len);
    CHECK(order != NULL, "out of memory composing a request");
    order[0] = '\0';
    for (size_t i = 0; i < r->nheaders; i++) {
        if (i) strcat(order, ",");
        for (const char *c = r->headers[i].name; *c; c++) {
            char lc[2] = { (char) (*c >= 'A' && *c <= 'Z' ? *c + 32 : *c), 0 };
            strcat(order, lc);
        }
    }
    Collect c = { .out = out };
    CURL *h = p->h;
    bool get = strcmp(r->method, "GET") == 0, head = strcmp(r->method, "HEAD") == 0;
    CHECK(curl_easy_setopt(h, CURLOPT_URL, r->url) == CURLE_OK &&
          curl_easy_setopt(h, CURLOPT_HTTPHEADER, list) == CURLE_OK &&
          curl_easy_setopt(h, CURLOPT_HTTPHEADER_ORDER, order) == CURLE_OK &&
          curl_easy_setopt(h, CURLOPT_STREAM_WEIGHT, (long) r->priority_weight) == CURLE_OK &&
          curl_easy_setopt(h, CURLOPT_WRITEFUNCTION, on_body) == CURLE_OK &&
          curl_easy_setopt(h, CURLOPT_WRITEDATA, &c) == CURLE_OK &&
          curl_easy_setopt(h, CURLOPT_HEADERFUNCTION, on_header) == CURLE_OK &&
          curl_easy_setopt(h, CURLOPT_HEADERDATA, &c) == CURLE_OK &&
          curl_easy_setopt(h, CURLOPT_NOBODY, head ? 1L : 0L) == CURLE_OK,
          "libcurl refused a request option");
    if (get || head) {
        CHECK(curl_easy_setopt(h, CURLOPT_HTTPGET, 1L) == CURLE_OK, "libcurl refused GET");
        CHECK(r->body == NULL, "a GET or HEAD carries no body (Fetch §5.4 Request class)");
    } else {
        CHECK(curl_easy_setopt(h, CURLOPT_POSTFIELDSIZE_LARGE, (curl_off_t) r->body_len) == CURLE_OK &&
              curl_easy_setopt(h, CURLOPT_POSTFIELDS, r->body != NULL ? (const char *) r->body : "") == CURLE_OK,
              "libcurl refused a request body");
    }
    CHECK(curl_easy_setopt(h, CURLOPT_CUSTOMREQUEST, get || head ? NULL : r->method) == CURLE_OK,
          "libcurl refused the method");
    CURLcode rc = curl_easy_perform(h);
    curl_slist_free_all(list);
    free(order);
    if (rc != CURLE_OK) {
        snprintf(err, errlen, "%s", curl_easy_strerror(rc));
        net_reply_release(out);
        return false;
    }
    long version = 0;
    CHECK(curl_easy_getinfo(h, CURLINFO_RESPONSE_CODE, &out->status) == CURLE_OK &&
          curl_easy_getinfo(h, CURLINFO_HTTP_VERSION, &version) == CURLE_OK, "libcurl answered no status");
    out->protocol = version == CURL_HTTP_VERSION_2_0 ? "h2" : "http/1.1";
    return true;
}

void net_reply_release(NetReply *r) {
    for (size_t i = 0; i < r->nheaders; i++) {
        free(r->headers[i].name);
        free(r->headers[i].value);
    }
    free(r->headers);
    free(r->body);
    memset(r, 0, sizeof *r);
}
