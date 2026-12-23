/* See style_write_log.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/style_write_log.h"

void style_write_log_release(StyleWriteLog *l)
{
    free(l->v);
    memset(l, 0, sizeof *l);
}

void style_write_log_add(StyleWriteLog *l, uint64_t write, const ElementTable *reached)
{
    /* A write between two of them that this was not told of. */
    if (l->to != write - 1) {
        l->from = write - 1;
        l->n = 0;
    }
    l->to = write;
    for (size_t i = 0; i < reached->cap; i++) {
        if (reached->v[i] == NULL) continue;
        if (l->n == l->cap) {
            l->cap = l->cap ? l->cap * 2 : 16;
            l->v = realloc(l->v, l->cap * sizeof *l->v);
            CHECK(l->v != NULL, "out of memory keeping which styles a write moved");
        }
        l->v[l->n].write = write;
        l->v[l->n++].el = reached->v[i];
    }
}

bool style_write_log_since(const StyleWriteLog *l, const lxb_dom_document_t *doc, uint64_t since, uint64_t now, ElementTable *out)
{
    if (l->to != now || since < l->from) return false;
    for (size_t i = 0; i < l->n; i++)
        if (l->v[i].write > since && lxb_dom_interface_node(l->v[i].el)->owner_document == doc)
            (void)element_table_put(out, l->v[i].el);
    return true;
}

bool style_write_log_names(const StyleWriteLog *l, const lxb_dom_element_t *el)
{
    for (size_t i = 0; i < l->n; i++)
        if (l->v[i].el == el) return true;
    return false;
}

void style_write_log_resolved(StyleWriteLog *l, const lxb_dom_document_t *doc, uint64_t now)
{
    size_t kept = 0;

    for (size_t i = 0; i < l->n; i++)
        if (l->v[i].write > now || lxb_dom_interface_node(l->v[i].el)->owner_document != doc) l->v[kept++] = l->v[i];
    l->n = kept;
}
