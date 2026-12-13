/* CSSOM §6.7.1 "Parsing CSS Values" over lexbor's property registry: a value's bytes against one property's
 * grammar, answered as lexbor's typed declaration. Every host reader of a value a registry row types asks here,
 * so lexbor's state for the row is the one grammar. */

#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_VALUE_PARSE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_VALUE_PARSE_H

#include <stddef.h>
#include <stdint.h>

#include <lexbor/css/css.h>

/* One parse session: a parser and the arena its declarations live in, made per session because a parser kept
   across calls is state the flow machinery would have to swap. */
typedef struct {
    lxb_css_parser_t *parser;
    lxb_css_memory_t *mem;
} CssValueParse;

void css_value_parse_begin(CssValueParse *s);

/* `text` (`len` bytes) against registry property `id`: the declaration, owned by the session, or NULL when the
   bytes are not one value of the property (trailing tokens, `!important` and an empty value included). */
const lxb_css_rule_declaration_t *css_value_parse(CssValueParse *s, uintptr_t id, const char *text, size_t len);

/* `style`, a value of registry property `id`, serialized by the registry with its numbers in `form`
   (lexbor/css/value.h). OWNED (lexbor_malloc, freed with free). */
char *css_value_parse_serialize(CssValueParse *s, const void *style, uintptr_t id, lxb_css_number_form_t form);

/* Frees every declaration the session returned. */
void css_value_parse_end(CssValueParse *s);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_CSS_VALUE_PARSE_H */
