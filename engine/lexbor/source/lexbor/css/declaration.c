/*
 * Copyright (C) 2022-2026 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#include "lexbor/css/declaration.h"
#include "lexbor/css/state.h"


static bool
lxb_css_declaration_value_begin(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx);

static lxb_status_t
lxb_css_declaration_value_end(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token,
                              void *ctx, bool failed);


static const lxb_css_syntax_cb_components_t lxb_css_declaration_value_cb = {
    .prelude = lxb_css_declaration_value_begin,
    .cb.failed = lxb_css_state_failed,
    .cb.end = lxb_css_declaration_value_end
};


lxb_css_rule_declaration_t *
lxb_css_declaration_create(lxb_css_parser_t *parser,
                           const lxb_char_t *name, size_t length,
                           const lxb_css_entry_data_t **out_entry)
{
    void *prop;
    const lxb_css_entry_data_t *entry;
    lxb_css_property__custom_t *custom;
    lxb_css_rule_declaration_t *declar;

    declar = lxb_css_rule_declaration_create(parser->memory);
    if (declar == NULL) {
        return NULL;
    }

    entry = lxb_css_property_by_name(name, length);
    if (entry == NULL) {
        entry = lxb_css_property_by_id(LXB_CSS_PROPERTY__CUSTOM);

        prop = entry->create(parser->memory);
        if (prop == NULL) {
            goto failed;
        }

        custom = prop;

        (void) lexbor_str_init(&custom->name, parser->memory->mraw, length);
        if (custom->name.data == NULL) {
            goto failed;
        }

        memcpy(custom->name.data, name, length);

        custom->name.length = length;
        custom->name.data[custom->name.length] = 0x00;
    }
    else {
        prop = entry->create(parser->memory);
        if (prop == NULL) {
            goto failed;
        }
    }

    declar->type = entry->unique;
    declar->u.user = prop;

    if (out_entry != NULL) {
        *out_entry = entry;
    }

    return declar;

failed:

    if (prop != NULL) {
        (void) entry->destroy(parser->memory, prop, true);
    }

    if (declar != NULL) {
        (void) lxb_css_rule_declaration_destroy(declar, true);
    }

    if (out_entry != NULL) {
        *out_entry = NULL;
    }

    return NULL;
}

lxb_css_rule_declaration_list_t *
lxb_css_declaration_list_parse(lxb_css_parser_t *parser,
                               const lxb_char_t *data, size_t length)
{
    return lxb_css_syntax_parse_declarations(parser,
                                             lxb_css_state_cb_declarations(),
                                             data, length);
}

lxb_status_t
lxb_css_declaration_value_parse(lxb_css_parser_t *parser, uintptr_t id,
                                const lxb_char_t *data, size_t length,
                                lxb_css_rule_declaration_t **out)
{
    const lxb_css_entry_data_t *entry;
    lxb_css_rule_declaration_t *declar;
    lxb_css_syntax_rule_t *rule;

    *out = NULL;

    if (id <= LXB_CSS_PROPERTY__CUSTOM || id >= LXB_CSS_PROPERTY__LAST_ENTRY
        || parser->memory == NULL)
    {
        return LXB_STATUS_ERROR_WRONG_ARGS;
    }

    if (lxb_css_parser_is_running(parser)) {
        return LXB_STATUS_ERROR_WRONG_STAGE;
    }

    entry = lxb_css_property_by_id(id);

    lxb_css_parser_clean(parser);
    lxb_css_parser_buffer_set(parser, data, length);

    declar = lxb_css_declaration_create(parser, entry->name, entry->length,
                                        NULL);
    if (declar == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    rule = lxb_css_syntax_parser_components_push(parser,
                                                 &lxb_css_declaration_value_cb,
                                                 NULL, declar,
                                                 LXB_CSS_SYNTAX_TOKEN_UNDEF);
    if (rule == NULL) {
        (void) lxb_css_rule_declaration_destroy(declar, true);
        parser->stage = LXB_CSS_PARSER_END;
        return parser->status;
    }

    parser->tkz->with_comment = false;
    parser->stage = LXB_CSS_PARSER_RUN;

    parser->status = lxb_css_syntax_parser_run(parser);
    parser->stage = LXB_CSS_PARSER_END;

    if (parser->status != LXB_STATUS_OK
        || declar->type == LXB_CSS_PROPERTY__UNDEF)
    {
        (void) lxb_css_rule_declaration_destroy(declar, true);
        return parser->status;
    }

    *out = declar;

    return LXB_STATUS_OK;
}

/* CSS Syntax §5.4.9 keeps whitespace in the list, and a property's grammar is matched with the whitespace
   around the value discarded, so leading whitespace is consumed here and the property's own state takes the
   first other token. */
static bool
lxb_css_declaration_value_begin(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
        lxb_css_syntax_parser_consume(parser);
        return true;
    }

    lxb_css_parser_current_rule(parser)->state =
                                    lxb_css_property_by_id(declar->type)->state;
    return false;
}

/* A value that did not match leaves the declaration typed __UNDEF with no value, which the parse above answers
   as the spec's null. */
static lxb_status_t
lxb_css_declaration_value_end(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token,
                              void *ctx, bool failed)
{
    lxb_css_rule_declaration_t *declar = ctx;

    if (failed) {
        (void) lxb_css_rule_declaration_destroy(declar, false);
        declar->type = LXB_CSS_PROPERTY__UNDEF;
    }

    return LXB_STATUS_OK;
}
