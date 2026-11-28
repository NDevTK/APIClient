/* The row driver for testing/lexbor_url_rows.mjs: one URL record per line of stdin, parsed by Lexbor's URL
   module and answered as its serializations. A line is `<input hex>\t<base hex or ->`; the answer is
   `failure`, or `<href hex>\t<search hex>\t<hash hex>`, where search and hash are URL §6.1's getters over
   lxb_url_serialize_query and lxb_url_serialize_fragment. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "lexbor/url/url.h"

typedef struct Buf { unsigned char *p; size_t n, cap; } Buf;

static lxb_status_t put(const lxb_char_t *data, size_t len, void *ctx) {
    Buf *b = ctx;
    if (b->n + len > b->cap) {
        b->cap = (b->n + len) * 2 + 16;
        b->p = realloc(b->p, b->cap);
        if (b->p == NULL) abort();
    }
    if (len) memcpy(b->p + b->n, data, len);
    b->n += len;
    return LXB_STATUS_OK;
}

static void hex_out(const Buf *b) {
    for (size_t i = 0; i < b->n; i++) printf("%02x", b->p[i]);
}

static size_t unhex(const char *s, size_t n, unsigned char *out) {
    for (size_t i = 0; i + 1 < n; i += 2) sscanf(s + i, "%2hhx", &out[i / 2]);
    return n / 2;
}

/* URL §6.1 URL class, the search and hash getters: "" when the component is null or empty, else the
   component after its delimiter. */
static void getter(lxb_status_t (*ser)(const lxb_url_t *, lexbor_serialize_cb_f, void *), const lxb_url_t *u,
                   const char *delim, Buf *out) {
    Buf c = { 0 };
    ser(u, put, &c);
    if (c.n > 0) { put((const lxb_char_t *) delim, 1, out); put(c.p, c.n, out); }
    free(c.p);
}

int main(void) {
    char *line = NULL;
    size_t cap = 0;
    ssize_t len;
    while ((len = getline(&line, &cap, stdin)) > 0) {
        if (line[len - 1] == '\n') line[--len] = '\0';
        char *tab = strchr(line, '\t');
        if (tab == NULL) return 2;
        *tab = '\0';
        unsigned char *in = malloc(strlen(line) / 2 + 1), *bs = malloc(strlen(tab + 1) / 2 + 1);
        size_t nin = unhex(line, strlen(line), in);
        lxb_url_parser_t *parser = lxb_url_parser_create();
        if (parser == NULL || lxb_url_parser_init(parser, NULL) != LXB_STATUS_OK) return 3;
        lxb_url_t *base = NULL;
        int failed = 0;
        if (strcmp(tab + 1, "-") != 0) {
            size_t nbs = unhex(tab + 1, strlen(tab + 1), bs);
            base = lxb_url_parse(parser, NULL, bs, nbs);
            failed = base == NULL;
            lxb_url_parser_clean(parser);
        }
        lxb_url_t *u = failed ? NULL : lxb_url_parse(parser, base, in, nin);
        if (u == NULL) printf("failure\n");
        else {
            Buf href = { 0 }, search = { 0 }, hash = { 0 };
            lxb_url_serialize(u, put, &href, false);
            getter(lxb_url_serialize_query, u, "?", &search);
            getter(lxb_url_serialize_fragment, u, "#", &hash);
            hex_out(&href); printf("\t"); hex_out(&search); printf("\t"); hex_out(&hash); printf("\n");
            free(href.p); free(search.p); free(hash.p);
        }
        lxb_url_parser_memory_destroy(parser);
        lxb_url_parser_destroy(parser, true);
        free(in);
        free(bs);
    }
    free(line);
    return 0;
}
