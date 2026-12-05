/*
 * Copyright (C) 2022-2026 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#ifndef LXB_CSS_DECLARATION_H
#define LXB_CSS_DECLARATION_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/css/css.h"
#include "lexbor/core/mraw.h"


LXB_API lxb_css_rule_declaration_t *
lxb_css_declaration_create(lxb_css_parser_t *parser,
                           const lxb_char_t *name, size_t length,
                           const lxb_css_entry_data_t **out_entry);


LXB_API lxb_css_rule_declaration_list_t *
lxb_css_declaration_list_parse(lxb_css_parser_t *parser,
                               const lxb_char_t *data, size_t length);

/* CSSOM §6.7.1 "Parsing CSS Values": parse a CSS value `data` for the property `id`, which is CSS Syntax
 * §5.4.9 "Parse a list of component values" matched against the property's grammar (its state in
 * css/property/state.c). `*out` is a declaration of `id` holding the parsed value, in `parser->memory`, which
 * the caller destroys; it is NULL when the value does not match the grammar, which is the spec's null and not
 * an error. `!important` is not part of a property's value space, so a value carrying it does not match.
 * Requires `parser->memory`, a parser that is not running, and `id` a registry row other than __UNDEF and
 * __CUSTOM. A status other than LXB_STATUS_OK is a failure of the parser itself (memory, stage, arguments). */
LXB_API lxb_status_t
lxb_css_declaration_value_parse(lxb_css_parser_t *parser, uintptr_t id,
                                const lxb_char_t *data, size_t length,
                                lxb_css_rule_declaration_t **out);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LXB_CSS_DECLARATION_H */
