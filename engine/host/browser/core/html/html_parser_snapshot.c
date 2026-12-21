/* The HTML parser's between-writes state as a value — see html_parser_snapshot.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/html/html.h>
#include <lexbor/html/token_attr.h>
#include <lexbor/html/tokenizer.h>
#include <lexbor/html/tree/insertion_mode.h>

#include "check.h"
#include "quickjs.h"
#include "core/html/html_parser_snapshot.h"
#include "solver/dom_cow.h"   /* the parse declaration a sibling's close released */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* The fixed part of a snapshot. Its sections follow it in this order: the open-elements and active-formatting
   lists (node addresses), the template insertion modes (their records), the temporary buffer's bytes, the current
   token's attributes (an HtmlParserSnapshotAttr each, followed by its value's bytes when it has one), and the
   pending table character tokens (a length and its bytes each). */
typedef struct {
    /* HTML §13.2.5 Tokenization: the state, the return state, and what a state carries across a chunk boundary
       in lexbor — a keyword's partial match, the character reference's table entries and offsets into the
       temporary buffer, and a UTF-8 sequence the input check holds. The pointers into input (`markup` can be
       one, `temp`, `begin`, `last`) name bytes of an earlier chunk and are only compared or recorded, never read
       through. */
    lxb_html_tokenizer_state_f        state, state_return;
    const lxb_char_t                 *markup, *temp, *begin, *last;
    lxb_tag_id_t                      tmp_tag_id;
    const lexbor_sbst_entry_static_t *entity, *entity_match;
    uintptr_t                         entity_start, entity_end;
    uint32_t                          entity_length, entity_number;
    bool                              is_attribute;
    lxb_html_tokenizer_opt_t          opt;
    lxb_char_t                        utf8_buf[4];
    unsigned                          utf8_buf_len;
    size_t                            temp_len;
    /* The token under construction. */
    const lxb_char_t                 *tok_begin, *tok_end;
    size_t                            tok_null_count, n_attr;
    lxb_tag_id_t                      tok_tag_id;
    lxb_html_token_type_t             tok_type;
    /* HTML §13.2.4 Parse state. */
    lxb_html_form_element_t          *form;
    bool                              foster_parenting, frameset_ok, have_non_ws;
    uint32_t                          elements_named;
    lxb_html_tree_insertion_mode_f    mode, original_mode;
    size_t                            n_open, n_active, n_template, template_size, n_pending;
} HtmlParserSnapshot;

/* One attribute of the token under construction. `name` is interned in the document's attribute hash. */
typedef struct {
    const lxb_char_t           *name_begin, *name_end, *value_begin, *value_end;
    const lxb_dom_attr_data_t  *name;
    size_t                      value_size;
    bool                        has_value;   /* the value has left the temporary buffer: value_size bytes follow */
    lxb_html_token_attr_type_t  type;
} HtmlParserSnapshotAttr;

/* HTML §13.2.6.4.10 'The "in table text" insertion mode': the pending table character tokens are the tree
   builder's own only in that mode. The flush leaves lexbor's list holding entries the DOM adopted or freed, and
   the list is emptied on the mode's next entry. */
static size_t pending_table_text_n(const lxb_html_tree_t *tree)
{
    return tree->mode == lxb_html_tree_insertion_mode_in_table_text ? tree->pending_table.text_list->length : 0;
}

static uint8_t *snap_put(uint8_t *w, const void *src, size_t n)
{
    memcpy(w, src, n);
    return w + n;
}

static const uint8_t *snap_get(const uint8_t *r, const uint8_t *end, void *dst, size_t n)
{
    DCHECK(n <= (size_t)(end - r), "a parser snapshot ends inside a section its header counts");
    memcpy(dst, r, n);
    return r + n;
}

JSValue html_parser_snapshot_take(JSContext *ctx, const lxb_html_parser_t *parser)
{
    const lxb_html_tokenizer_t *tkz = parser->tkz;
    const lxb_html_tree_t *tree = parser->tree;
    const lxb_html_token_t *tok;
    const lxb_html_token_attr_t *a;
    const lexbor_str_t *s;
    HtmlParserSnapshot h;
    size_t open_n, active_n, tmpl_n, total, i;
    uint8_t *buf, *w;
    JSValue ab;

    DCHECK(tkz != NULL && tree != NULL && tree->tkz_ref == tkz,
           "a parser snapshot was taken of a parser without its tokenizer and tree builder paired");
    tok = tkz->token;
    DCHECK(!tkz->pause && !tkz->is_eof,
           "a parser snapshot was taken inside a chunk — the pause is lowered before a write returns, and "
           "end-of-file stands only inside lxb_html_tokenizer_end");
    DCHECK(tree->pending_pos == NULL,
           "a parser snapshot was taken with pending text — lxb_html_tree_chunk flushes it at every chunk's end, "
           "so between writes it is null");
    DCHECK(tok->text_start == NULL && tok->text_end == NULL && tok->base_element == NULL,
           "a parser snapshot was taken of a token with a text range or a base element — the tokenizer sets the "
           "range just before an emission, which cleans the token, and only the tree builder's own tokens carry "
           "a base element");
    memset(&h, 0, sizeof h);
    h.state = tkz->state;
    h.state_return = tkz->state_return;
    h.markup = tkz->markup;
    h.temp = tkz->temp;
    h.begin = tkz->begin;
    h.last = tkz->last;
    h.tmp_tag_id = tkz->tmp_tag_id;
    h.entity = tkz->entity;
    h.entity_match = tkz->entity_match;
    h.entity_start = tkz->entity_start;
    h.entity_end = tkz->entity_end;
    h.entity_length = tkz->entity_length;
    h.entity_number = tkz->entity_number;
    h.is_attribute = tkz->is_attribute;
    h.opt = tkz->opt;
    memcpy(h.utf8_buf, tkz->utf8_buf, sizeof h.utf8_buf);
    h.utf8_buf_len = tkz->utf8_buf_len;
    h.temp_len = (size_t)(tkz->pos - tkz->start);
    h.tok_begin = tok->begin;
    h.tok_end = tok->end;
    h.tok_null_count = tok->null_count;
    h.tok_tag_id = tok->tag_id;
    h.tok_type = tok->type;
    h.form = tree->form;
    h.foster_parenting = tree->foster_parenting;
    h.frameset_ok = tree->frameset_ok;
    h.elements_named = tree->elements_named;
    h.have_non_ws = tree->pending_table.have_non_ws;
    h.mode = tree->mode;
    h.original_mode = tree->original_mode;
    h.n_open = open_n = tree->open_elements->length;
    h.n_active = active_n = tree->active_formatting->length;
    h.n_template = tmpl_n = tree->template_insertion_modes->length;
    h.template_size = tree->template_insertion_modes->struct_size;
    h.n_pending = pending_table_text_n(tree);
    total = sizeof h + (open_n + active_n) * sizeof(void *) + tmpl_n * h.template_size + h.temp_len;
    for (a = tok->attr_first; a != NULL; a = a->next) {
        h.n_attr++;
        total += sizeof(HtmlParserSnapshotAttr) + (a->value != NULL ? a->value_size : 0);
    }
    for (i = 0; i < h.n_pending; i++) {
        s = lexbor_array_obj_get(tree->pending_table.text_list, i);
        DCHECK(s->data != NULL, "a pending table character token holds no bytes — the mode pops an empty one");
        total += sizeof s->length + s->length;
    }
    buf = lexbor_malloc(total);
    CHECK(buf != NULL, "html-parse-oom: a parser snapshot could not be allocated");
    w = snap_put(buf, &h, sizeof h);
    w = snap_put(w, tree->open_elements->list, open_n * sizeof(void *));
    w = snap_put(w, tree->active_formatting->list, active_n * sizeof(void *));
    w = snap_put(w, tree->template_insertion_modes->list, tmpl_n * h.template_size);
    w = snap_put(w, tkz->start, h.temp_len);
    for (a = tok->attr_first; a != NULL; a = a->next) {
        HtmlParserSnapshotAttr ra = {
            a->name_begin, a->name_end, a->value_begin, a->value_end, a->name, a->value_size, a->value != NULL,
            a->type,
        };

        w = snap_put(w, &ra, sizeof ra);
        if (ra.has_value) w = snap_put(w, a->value, a->value_size);
    }
    for (i = 0; i < h.n_pending; i++) {
        s = lexbor_array_obj_get(tree->pending_table.text_list, i);
        w = snap_put(w, &s->length, sizeof s->length);
        w = snap_put(w, s->data, s->length);
    }
    DCHECK(w == buf + total, "a parser snapshot's sections do not fill the size counted for them");
    ab = JS_NewArrayBufferCopy(ctx, buf, total);
    free(buf);
    CHECK(!JS_IsException(ab), "html-parse-oom: a parser snapshot's buffer could not be allocated");
    return ab;
}

/* The token, its attributes and the pending table text the live parser holds are the last writer's, and that
   timeline's own snapshot holds their copies; their allocations are freed. A value belongs to its token and a
   pending text to the list until tree construction adopts it, which it has not for a token under construction
   or a list the "in table text" mode still holds. */
static void html_parser_discard_partial(lxb_html_tokenizer_t *tkz, lxb_html_tree_t *tree)
{
    lexbor_mraw_t *text = tree->document->dom_document.text;
    lxb_html_token_attr_t *a, *next;
    size_t i;

    for (a = tkz->token->attr_first; a != NULL; a = next) {
        next = a->next;
        if (a->value != NULL) (void)lexbor_mraw_free(tkz->attrs_mraw, a->value);
        lxb_html_token_attr_destroy(a, tkz->dobj_token_attr);
    }
    lxb_html_token_clean(tkz->token);
    for (i = 0; i < pending_table_text_n(tree); i++)
        lexbor_str_destroy(lexbor_array_obj_get(tree->pending_table.text_list, i), text, false);
    tree->pending_table.text_list->length = 0;
}

void html_parser_snapshot_restore(JSContext *ctx, lxb_html_parser_t *parser, JSValueConst snap)
{
    lxb_html_tokenizer_t *tkz = parser->tkz;
    lxb_html_tree_t *tree = parser->tree;
    lexbor_array_obj_t *pending = tree->pending_table.text_list;
    HtmlParserSnapshot h;
    const uint8_t *buf, *r, *end;
    size_t len = 0, i;

    buf = JS_GetArrayBuffer(ctx, &len, snap);
    DCHECK(buf != NULL && len >= sizeof h, "a parser snapshot is not the buffer html_parser_snapshot_take made");
    end = buf + len;
    r = snap_get(buf, end, &h, sizeof h);
    DCHECK(h.template_size == tree->template_insertion_modes->struct_size,
           "a parser snapshot's template insertion mode records are not this tree builder's");
    DCHECK(tree->pending_pos == NULL,
           "a parser snapshot was restored over pending text — every chunk's end flushes it, so a parser between "
           "writes holds none");
    /* A sibling's §8.4.2 close ran §13.2.7 over this parser (lxb_html_parse_chunk_end): the tree builder
       popped its open elements, the tokenizer went back to its original tree and the parser to END, and the
       parse's declaration was released. This arm's stream is still open, so all four are undone first. */
    if (parser->state != LXB_HTML_PARSER_STATE_PROCESS) {
        lxb_html_tokenizer_tree_set(tkz, tree);
        parser->state = LXB_HTML_PARSER_STATE_PROCESS;
        parser->status = LXB_STATUS_OK;
        dom_cow_parse_declare(tree, lxb_dom_interface_node(tree->document), DOM_PARSE_ROOT_SHARED);
    }
    html_parser_discard_partial(tkz, tree);
    tkz->state = h.state;
    tkz->state_return = h.state_return;
    tkz->markup = h.markup;
    tkz->temp = h.temp;
    tkz->begin = h.begin;
    tkz->last = h.last;
    tkz->tmp_tag_id = h.tmp_tag_id;
    tkz->entity = h.entity;
    tkz->entity_match = h.entity_match;
    tkz->entity_start = h.entity_start;
    tkz->entity_end = h.entity_end;
    tkz->entity_length = h.entity_length;
    tkz->entity_number = h.entity_number;
    tkz->is_attribute = h.is_attribute;
    tkz->opt = h.opt;
    memcpy(tkz->utf8_buf, h.utf8_buf, sizeof tkz->utf8_buf);
    tkz->utf8_buf_len = h.utf8_buf_len;
    tree->form = h.form;
    tree->foster_parenting = h.foster_parenting;
    tree->frameset_ok = h.frameset_ok;
    tree->elements_named = h.elements_named;
    tree->pending_table.have_non_ws = h.have_non_ws;
    tree->mode = h.mode;
    tree->original_mode = h.original_mode;
    if (h.n_open > tree->open_elements->size)
        CHECK(lexbor_array_expand(tree->open_elements, h.n_open) != NULL,
              "html-parse-oom: the stack of open elements could not hold a restored parser's");
    r = snap_get(r, end, tree->open_elements->list, h.n_open * sizeof(void *));
    tree->open_elements->length = h.n_open;
    if (h.n_active > tree->active_formatting->size)
        CHECK(lexbor_array_expand(tree->active_formatting, h.n_active) != NULL,
              "html-parse-oom: the active formatting list could not hold a restored parser's");
    r = snap_get(r, end, tree->active_formatting->list, h.n_active * sizeof(void *));
    tree->active_formatting->length = h.n_active;
    if (h.n_template > tree->template_insertion_modes->size)
        CHECK(lexbor_array_obj_expand(tree->template_insertion_modes, h.n_template) != NULL,
              "html-parse-oom: the template insertion modes could not hold a restored parser's");
    r = snap_get(r, end, tree->template_insertion_modes->list, h.n_template * h.template_size);
    tree->template_insertion_modes->length = h.n_template;
    tkz->pos = tkz->start;
    if (h.temp_len > (size_t)(tkz->end - tkz->start))
        CHECK(lxb_html_tokenizer_temp_realloc(tkz, h.temp_len) == LXB_STATUS_OK,
              "html-parse-oom: the temporary buffer could not hold a restored tokenizer's");
    r = snap_get(r, end, tkz->start, h.temp_len);
    tkz->pos = tkz->start + h.temp_len;
    tkz->token->begin = h.tok_begin;
    tkz->token->end = h.tok_end;
    tkz->token->null_count = h.tok_null_count;
    tkz->token->tag_id = h.tok_tag_id;
    tkz->token->type = h.tok_type;
    for (i = 0; i < h.n_attr; i++) {
        HtmlParserSnapshotAttr ra;
        lxb_html_token_attr_t *a;

        r = snap_get(r, end, &ra, sizeof ra);
        a = lxb_html_token_attr_append(tkz->token, tkz->dobj_token_attr);
        CHECK(a != NULL, "html-parse-oom: a restored token's attribute could not be allocated");
        a->name_begin = ra.name_begin;
        a->name_end = ra.name_end;
        a->value_begin = ra.value_begin;
        a->value_end = ra.value_end;
        a->name = ra.name;
        a->value_size = ra.value_size;
        a->type = ra.type;
        if (!ra.has_value) continue;
        /* A fresh allocation per restore: tree construction adopts a value without copying it. */
        a->value = lexbor_mraw_alloc(tkz->attrs_mraw, ra.value_size + 1);
        CHECK(a->value != NULL, "html-parse-oom: a restored token's attribute value could not be allocated");
        r = snap_get(r, end, a->value, ra.value_size);
        a->value[ra.value_size] = 0x00;
    }
    DCHECK(h.n_pending == 0 || h.mode == lxb_html_tree_insertion_mode_in_table_text,
           "a parser snapshot holds pending table character tokens outside the \"in table text\" insertion mode");
    for (i = 0; i < h.n_pending; i++) {
        lexbor_str_t *s = lexbor_array_obj_push(pending);
        size_t n;

        CHECK(s != NULL, "html-parse-oom: a restored pending table character token could not be allocated");
        r = snap_get(r, end, &n, sizeof n);
        DCHECK(n <= (size_t)(end - r), "a parser snapshot ends inside a pending table character token");
        CHECK(lexbor_str_init_append(s, tree->document->dom_document.text, r, n) != NULL,
              "html-parse-oom: a restored pending table character token's bytes could not be allocated");
        r += n;
    }
    DCHECK(r == end, "a parser snapshot holds bytes past the sections its header counts");
}

void html_parser_arm_enter(JSContext *ctx, lxb_html_document_t *document, JSValueConst snap, uint64_t epoch)
{
    lxb_html_parser_t *parser = (lxb_html_parser_t *)lxb_dom_interface_document(document)->parser;

    DCHECK(parser != NULL && JS_IsObject(snap) && epoch != 0,
           "an arm entered a shared parser with no record of it — html_parser_arm_leave records the open itself, "
           "so an arm holding none never opened the load it is filling");
    if (epoch == parser->write_epoch) return;
    html_parser_snapshot_restore(ctx, parser, snap);
}

void html_parser_arm_leave(JSContext *ctx, lxb_html_document_t *document, JSValue *snap, uint64_t *epoch)
{
    lxb_html_parser_t *parser = (lxb_html_parser_t *)lxb_dom_interface_document(document)->parser;

    DCHECK(parser != NULL && snap != NULL && epoch != NULL, "an arm left a shared parser with nowhere to record it");
    parser->write_epoch++;
    *epoch = parser->write_epoch;
    JS_FreeValue(ctx, *snap);
    *snap = html_parser_snapshot_take(ctx, parser);
}

void html_parser_arm_set_aside(JSContext *ctx, lxb_html_document_t *document)
{
    lxb_html_parser_t *parser = (lxb_html_parser_t *)lxb_dom_interface_document(document)->parser;

    (void)ctx;
    DCHECK(parser != NULL && parser->state == LXB_HTML_PARSER_STATE_PROCESS,
           "a sibling arm's parser was set aside with no stream open");
    html_parser_discard_partial(parser->tkz, parser->tree);
    dom_cow_parse_release(parser->tree);
    parser->state = LXB_HTML_PARSER_STATE_END;
    parser->write_epoch++;
}

void html_parser_arm_closed(lxb_html_document_t *document)
{
    lxb_html_parser_t *parser = (lxb_html_parser_t *)lxb_dom_interface_document(document)->parser;

    DCHECK(parser != NULL && parser->state != LXB_HTML_PARSER_STATE_PROCESS,
           "an arm counted a close of a parser whose stream is still open");
    parser->write_epoch++;
}
