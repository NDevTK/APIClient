/*
 * Copyright (C) 2020-2026 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#include "lexbor/css/css.h"
#include "lexbor/css/selectors/pseudo_state.h"
#include "lexbor/css/selectors/selectors.h"


static bool
lxb_css_selectors_state_pseudo_anb(lxb_css_parser_t *parser,
    const lxb_css_syntax_token_t *token, void *ctx);

static bool
lxb_css_selectors_state_pseudo_of_begin(lxb_css_parser_t *parser,
    const lxb_css_syntax_token_t *token, void *ctx);

static lxb_status_t
lxb_css_selectors_state_pseudo_of_end(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token,
                                      void *ctx, bool failed);
static bool
lxb_css_selectors_state_pseudo_of_back(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx);


static const lxb_css_syntax_cb_components_t lxb_css_selectors_comp = {
    .prelude = lxb_css_selectors_state_complex_list,
    .cb.failed = lxb_css_state_failed,
    .cb.end = lxb_css_selectors_state_pseudo_of_end
};


/* A function whose argument has been read holds nothing after it. */
lxb_inline bool
lxb_css_selectors_state_pseudo_argument_end(lxb_css_parser_t *parser)
{
    const lxb_css_syntax_token_t *token;

    lxb_css_parser_token_wo_ws_m(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN__END
        && token->type != LXB_CSS_SYNTAX_TOKEN__EOF)
    {
        parser->selectors->list = NULL;
        parser->selectors->list_last = NULL;

        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

lxb_inline bool
lxb_css_selectors_state_pseudo_anb_begin(lxb_css_parser_t *parser,
    const lxb_css_syntax_token_t *token, void *ctx)
{
    (void) lxb_css_selectors_state_pseudo_anb(parser, token, ctx);
    if (parser->status != LXB_STATUS_OK) {
        parser->selectors->list = NULL;
        parser->selectors->list_last = NULL;

        return lxb_css_parser_failed(parser);
    }

    parser->selectors->list = NULL;

    return lxb_css_selectors_state_pseudo_argument_end(parser);
}

/* The one identifier `:lang()` and `:dir()` take. Selectors 4 §7.2 lets :lang() take a list and strings, which are invalid in
   Chrome 159.0.8154.112. */
lxb_inline bool
lxb_css_selectors_state_pseudo_ident(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token)
{
    lexbor_str_t *name;
    lxb_css_selectors_t *selectors = parser->selectors;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
        lxb_css_syntax_parser_consume(parser);
        lxb_css_parser_token_m(parser, token);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        selectors->list = NULL;
        selectors->list_last = NULL;

        return lxb_css_parser_failed(parser);
    }

    name = lexbor_mraw_calloc(parser->memory->mraw, sizeof(lexbor_str_t));
    if (name == NULL
        || lxb_css_syntax_token_string_dup(lxb_css_syntax_token_string(token), name,
                                           parser->memory->mraw) != LXB_STATUS_OK)
    {
        return lxb_css_parser_memory_fail(parser);
    }

    selectors->list_last->last->u.pseudo.data = name;
    selectors->list = NULL;

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_selectors_state_pseudo_argument_end(parser);
}

bool
lxb_css_selectors_state_pseudo_class_function__undef(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_parser_fail(parser, LXB_STATUS_ERROR_UNEXPECTED_DATA);
}

bool
lxb_css_selectors_state_pseudo_class_function_current(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_parser_state_set(parser, lxb_css_selectors_state_complex_list);

    parser->selectors->list = NULL;
    parser->selectors->list_last = NULL;

    return true;
}

bool
lxb_css_selectors_state_pseudo_class_function_dir(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_ident(parser, token);
}

bool
lxb_css_selectors_state_pseudo_class_function_has(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_parser_state_set(parser, lxb_css_selectors_state_relative_list);

    parser->selectors->list = NULL;
    parser->selectors->list_last = NULL;

    return true;
}

bool
lxb_css_selectors_state_pseudo_class_function_is(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_parser_state_set(parser, lxb_css_selectors_state_complex_list);

    parser->selectors->list = NULL;
    parser->selectors->list_last = NULL;

    return true;
}

bool
lxb_css_selectors_state_pseudo_class_function__webkit_any(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_class_function_is(parser, token, ctx);
}

bool
lxb_css_selectors_state_pseudo_class_function_lang(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_ident(parser, token);
}

bool
lxb_css_selectors_state_pseudo_class_function_not(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_parser_state_set(parser, lxb_css_selectors_state_complex_list);

    parser->selectors->list = NULL;
    parser->selectors->list_last = NULL;

    return true;
}

bool
lxb_css_selectors_state_pseudo_class_function_nth_child(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_of_begin(parser, token, ctx);
}

bool
lxb_css_selectors_state_pseudo_class_function_nth_col(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_anb_begin(parser, token, ctx);
}

bool
lxb_css_selectors_state_pseudo_class_function_nth_last_child(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_of_begin(parser, token, ctx);
}

bool
lxb_css_selectors_state_pseudo_class_function_nth_last_col(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_anb_begin(parser, token, ctx);
}

bool
lxb_css_selectors_state_pseudo_class_function_nth_last_of_type(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_anb_begin(parser, token, ctx);
}

bool
lxb_css_selectors_state_pseudo_class_function_nth_of_type(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_anb_begin(parser, token, ctx);
}

bool
lxb_css_selectors_state_pseudo_class_function_where(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_parser_state_set(parser, lxb_css_selectors_state_complex_list);

    parser->selectors->list = NULL;
    parser->selectors->list_last = NULL;

    return true;
}

/* css-shadow-1 §3.2.3's :host() and :host-context() and §3.2.4's ::slotted() take a <compound-selector>, which
   lxb_css_selectors_state_function_compound checks once it is parsed. */
bool
lxb_css_selectors_state_pseudo_class_function_host(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_class_function_is(parser, token, ctx);
}

bool
lxb_css_selectors_state_pseudo_class_function_host_context(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_class_function_is(parser, token, ctx);
}

bool
lxb_css_selectors_state_pseudo_element_function_slotted(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_selectors_state_pseudo_class_function_is(parser, token, ctx);
}

/* css-shadow-parts-1 §3.1 "Selecting Parts": `::part() = ::part( <ident>+ )`, kept as the names between single spaces: a name
   with white space in it, which an escape can write, names no part. */
bool
lxb_css_selectors_state_pseudo_element_function_part(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    lexbor_str_t *names, name = {0};
    lexbor_mraw_t *mraw = parser->memory->mraw;
    lxb_css_selectors_t *selectors = parser->selectors;

    names = lexbor_mraw_calloc(mraw, sizeof(lexbor_str_t));
    if (names == NULL || lexbor_str_init(names, mraw, 16) == NULL) {
        return lxb_css_parser_memory_fail(parser);
    }

    selectors->list_last->last->u.pseudo.data = names;

    for (;;) {
        if (token->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
            lxb_css_syntax_parser_consume(parser);
            lxb_css_parser_token_m(parser, token);
        }

        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            break;
        }

        if (lxb_css_syntax_token_string_dup(lxb_css_syntax_token_string(token), &name, mraw) != LXB_STATUS_OK
            || (names->length != 0 && lexbor_str_append_one(names, mraw, ' ') == NULL)
            || lexbor_str_append(names, mraw, name.data, name.length) == NULL)
        {
            return lxb_css_parser_memory_fail(parser);
        }

        /* The next name is given a buffer of its own: the dup writes into the one it is handed. */
        lexbor_mraw_free(mraw, name.data);
        name = (lexbor_str_t) {0};
        lxb_css_syntax_parser_consume(parser);
        lxb_css_parser_token_m(parser, token);
    }

    selectors->list = NULL;

    if (names->length == 0) {
        selectors->list_last = NULL;

        return lxb_css_parser_failed(parser);
    }

    return lxb_css_selectors_state_pseudo_argument_end(parser);
}

bool
lxb_css_selectors_state_pseudo_element_function__undef(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    return true;
}

static bool
lxb_css_selectors_state_pseudo_anb(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token,
                                   void *ctx)
{
    lxb_css_selectors_t *selectors;
    lxb_css_selector_list_t *list;
    lxb_css_selector_anb_of_t *anbof;

    selectors = parser->selectors;

    anbof = lexbor_mraw_alloc(parser->memory->mraw,
                              sizeof(lxb_css_selector_anb_of_t));
    if (anbof == NULL) {
        return lxb_css_parser_memory_fail(parser);
    }

    parser->status = lxb_css_syntax_anb_handler(parser, token, &anbof->anb);
    if (parser->status != LXB_STATUS_OK) {
        lexbor_mraw_free(parser->memory->mraw, anbof);
        return true;
    }

    list = selectors->list_last;
    list->last->u.pseudo.data = anbof;

    anbof->of = NULL;

    return true;
}

static bool
lxb_css_selectors_state_pseudo_of_begin(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token,
                                        void *ctx)
{
    lxb_css_syntax_rule_t *rule;
    lxb_css_selectors_t *selectors;
    lxb_css_selector_list_t *list;
    lxb_css_syntax_token_ident_t *ident;

    static const lxb_char_t of[] = "of";

    selectors = parser->selectors;

    (void) lxb_css_selectors_state_pseudo_anb(parser, token, ctx);
    if (parser->status != LXB_STATUS_OK) {
        selectors->list = NULL;
        selectors->list_last = NULL;

        token = lxb_css_syntax_parser_token(parser);
        if (token == NULL) {
            return lxb_css_parser_memory_fail(parser);
        }

        if (token->type != LXB_CSS_SYNTAX_TOKEN__END) {
            if (lxb_css_syntax_token_error(parser, token, "Selectors") == NULL) {
                return lxb_css_parser_memory_fail(parser);
            }
        }

        return lxb_css_parser_failed(parser);
    }

    list = selectors->list_last;

    selectors->list = NULL;

    lxb_css_parser_token_wo_ws_m(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        ident = lxb_css_syntax_token_ident(token);

        /* In lowercase alone, as in Chrome 159.0.8154.112. */
        if (ident->length == sizeof(of) - 1
            && lexbor_str_data_ncmp(ident->data, of, ident->length))
        {
            lxb_css_syntax_token_consume(parser->tkz);

            selectors->list = NULL;
            selectors->list_last = NULL;

            token = lxb_css_syntax_parser_token(parser);
            if (token == NULL) {
                return lxb_css_parser_memory_fail(parser);
            }

            rule = lxb_css_syntax_parser_components_push(parser,
                                                         &lxb_css_selectors_comp,
                                                         lxb_css_selectors_state_pseudo_of_back,
                                                         list, LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS);
            if (rule == NULL) {
                lexbor_mraw_free(parser->memory->mraw,
                                 list->last->u.pseudo.data);
                return lxb_css_parser_memory_fail(parser);
            }

            lxb_css_parser_state_set(parser,
                                     lxb_css_selectors_state_complex_list);
            return true;
        }
    }

    return lxb_css_selectors_state_pseudo_argument_end(parser);
}

static lxb_status_t
lxb_css_selectors_state_pseudo_of_end(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token,
                                      void *ctx, bool failed)
{
    lxb_css_selector_anb_of_t *anbof;
    lxb_css_selector_list_t *list = ctx;

    anbof = list->last->u.pseudo.data;
    anbof->of = parser->selectors->list;

    parser->selectors->list = NULL;

    return LXB_STATUS_OK;
}

static bool
lxb_css_selectors_state_pseudo_of_back(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    parser->selectors->list = NULL;

    return lxb_css_parser_success(parser);
}
