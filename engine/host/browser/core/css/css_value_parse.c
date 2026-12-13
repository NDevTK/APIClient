/* A value parse over lexbor's registry — see core/css/css_value_parse.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_value_parse.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

void css_value_parse_begin(CssValueParse *s)
{
    DCHECK(s != NULL, "a value parse session was begun with nowhere to keep it");
    s->parser = lxb_css_parser_create();
    CHECK(s->parser != NULL && lxb_css_parser_init(s->parser, NULL) == LXB_STATUS_OK,
          "css: a CSS parser for a value could not be created");
    s->mem = lxb_css_memory_create();
    CHECK(s->mem != NULL && lxb_css_memory_init(s->mem, 64) == LXB_STATUS_OK,
          "css: a CSS arena for a value could not be created");
}

const lxb_css_rule_declaration_t *css_value_parse(CssValueParse *s, uintptr_t id, const char *text, size_t len)
{
    lxb_css_rule_declaration_t *d = NULL;
    lxb_status_t status;

    DCHECK(s != NULL && s->parser != NULL && text != NULL, "a value was parsed outside a session or from no text");
    DCHECKF(lxb_css_property_by_id(id) != NULL && id != LXB_CSS_PROPERTY__UNDEF && id != LXB_CSS_PROPERTY__CUSTOM,
            "a value was parsed against registry id %u, which is no property row", (unsigned)id);
    lxb_css_parser_memory_set(s->parser, s->mem);
    status = lxb_css_declaration_value_parse(s->parser, id, (const lxb_char_t *)text, len, &d);
    lxb_css_parser_memory_set(s->parser, NULL);
    CHECK(status == LXB_STATUS_OK, "css: lexbor's value parse failed as a run (memory, stage or arguments), "
                                   "which is not a value that does not match");
    DCHECKF(d == NULL || d->type == id, "lexbor's value parse for registry id %u answered a declaration of id %u",
            (unsigned)id, d != NULL ? (unsigned)d->type : 0u);
    return d;
}

/* The serialization's bytes, grown as the registry writes them. */
typedef struct {
    char   *s;
    size_t n, cap;
} CssVpBuf;

static lxb_status_t css_vp_buf_put(const lxb_char_t *data, size_t len, void *ctx)
{
    CssVpBuf *b = ctx;

    if (b->n + len + 1 > b->cap) {
        size_t cap = (b->n + len + 1) * 2;
        char *grown = lexbor_realloc(b->s, cap);

        CHECK(grown != NULL, "css: OOM serializing a value");
        b->s = grown;
        b->cap = cap;
    }
    memcpy(b->s + b->n, data, len);
    b->n += len;
    b->s[b->n] = '\0';
    return LXB_STATUS_OK;
}

char *css_value_parse_serialize(CssValueParse *s, const void *style, uintptr_t id, lxb_css_number_form_t form)
{
    CssVpBuf b = { NULL, 0, 0 };
    lxb_css_number_exact_sink_t exact = { css_vp_buf_put, &b };

    DCHECK(s != NULL && s->mem != NULL && style != NULL, "a value was serialized outside a session or from none");
    DCHECK(form == LXB_CSS_NUMBER_FORM_CSSOM || form == LXB_CSS_NUMBER_FORM_EXACT,
           "a value was serialized in a number form that is not one");
    css_vp_buf_put((const lxb_char_t *)"", 0, &b);
    CHECK((form == LXB_CSS_NUMBER_FORM_EXACT ? lxb_css_property_serialize(style, id, lxb_css_number_exact_cb, &exact)
                                             : lxb_css_property_serialize(style, id, css_vp_buf_put, &b))
              == LXB_STATUS_OK,
          "css: lexbor could not serialize a value");
    return b.s;
}

void css_value_parse_end(CssValueParse *s)
{
    DCHECK(s != NULL && s->parser != NULL && s->mem != NULL, "a value parse session was ended twice or never begun");
    lxb_css_memory_destroy(s->mem, true);
    lxb_css_parser_destroy(s->parser, true);
    s->parser = NULL;
    s->mem = NULL;
}
