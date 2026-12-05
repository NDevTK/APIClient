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

char *css_value_parse_serialize(CssValueParse *s, const void *style, uintptr_t id)
{
    lexbor_str_t str = { 0 };
    char *out;

    DCHECK(s != NULL && s->mem != NULL && style != NULL, "a value was serialized outside a session or from none");
    CHECK(lxb_css_property_serialize_str(style, id, s->mem->mraw, &str) == LXB_STATUS_OK,
          "css: lexbor could not serialize a value");
    out = lexbor_malloc(str.length + 1);
    CHECK(out != NULL, "css: OOM copying a serialized value");
    memcpy(out, str.data, str.length);
    out[str.length] = '\0';
    return out;
}

void css_value_parse_end(CssValueParse *s)
{
    DCHECK(s != NULL && s->parser != NULL && s->mem != NULL, "a value parse session was ended twice or never begun");
    lxb_css_memory_destroy(s->mem, true);
    lxb_css_parser_destroy(s->parser, true);
    s->parser = NULL;
    s->mem = NULL;
}
