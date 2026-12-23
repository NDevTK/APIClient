/* Which elements' styles the running flow's cascade writes may have moved, write by write: what a style change event visits instead
 * of every element of its document (Blink's pending style invalidations). It is part of the flow's kept layout
 * (core/layout/layout_job.h) and holds as long as that does: a write that says which elements it reaches keeps the layout, and any
 * other drops it, this with it. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_STYLE_WRITE_LOG_H
#define ENGINE_HOST_BROWSER_CORE_CSS_STYLE_WRITE_LOG_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/dom/element_table.h"

/* The writes numbered past `from` up to `to` by the flow's count of its cascade inputs (solver/flow.h's cascade_inputs). */
typedef struct {
    uint64_t from, to;
    struct { uint64_t write; lxb_dom_element_t *el; } *v;
    size_t n, cap;
} StyleWriteLog;

void style_write_log_release(StyleWriteLog *l);
/* Write `write` may have moved the styles of the `reached` elements and of what is below each in the flat tree, no others. */
void style_write_log_add(StyleWriteLog *l, uint64_t write, const ElementTable *reached);
/* The elements of `doc` the writes past `since` up to `now` reached, into `out`; false where the log does not say. */
bool style_write_log_since(const StyleWriteLog *l, const lxb_dom_document_t *doc, uint64_t since, uint64_t now, ElementTable *out);
bool style_write_log_names(const StyleWriteLog *l, const lxb_dom_element_t *el);
/* A style change event of `doc` ran at `now`, so no later one asks of a write before it. */
void style_write_log_resolved(StyleWriteLog *l, const lxb_dom_document_t *doc, uint64_t now);

#endif
