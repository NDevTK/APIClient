/*
 * Copyright (C) 2018 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#ifndef LEXBOR_HTML_TREE_H
#define LEXBOR_HTML_TREE_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/dom/interfaces/node.h"
#include "lexbor/dom/interfaces/attr.h"
#include "lexbor/dom/interfaces/character_data.h"

#include "lexbor/html/base.h"
#include "lexbor/html/node.h"
#include "lexbor/html/tokenizer.h"
#include "lexbor/html/interfaces/document.h"
#include "lexbor/html/tag.h"
#include "lexbor/html/tree/error.h"


typedef bool
(*lxb_html_tree_insertion_mode_f)(lxb_html_tree_t *tree,
                                  lxb_html_token_t *token);

typedef lxb_status_t
(*lxb_html_tree_append_attr_f)(lxb_html_tree_t *tree,
                               lxb_dom_attr_t *attr, void *ctx);

/* An embedder's observer of the stack of open elements: called with every element popped off it, after the
   pop and before the next token, in pop order. */
typedef void
(*lxb_html_tree_popped_f)(lxb_html_tree_t *tree, lxb_dom_node_t *node,
                          void *ctx);

typedef struct {
    lexbor_array_obj_t *text_list;
    bool               have_non_ws;
}
lxb_html_tree_pending_table_t;

typedef enum {
    LXB_HTML_TREE_INSERTION_POSITION_CHILD  = 0x00,
    LXB_HTML_TREE_INSERTION_POSITION_BEFORE = 0x01
}
lxb_html_tree_insertion_position_t;

struct lxb_html_tree {
    lxb_html_tokenizer_t           *tkz_ref;

    lxb_html_document_t            *document;
    lxb_dom_node_t                 *fragment;

    lxb_html_form_element_t        *form;

    lexbor_array_t                 *open_elements;
    lexbor_array_t                 *active_formatting;
    lexbor_array_obj_t             *template_insertion_modes;

    lxb_html_tree_pending_table_t  pending_table;

    /* HTML 13.2.4's pending text: null while `pending_pos` is NULL, otherwise its insertion location as
       lxb_html_tree_appropriate_place_inserting_node answers one (`pending_pos`, `pending_ipos`) and its data,
       owned, in the parser's Document's text arena. It never outlives a chunk (lxb_html_tree_chunk). */
    lxb_dom_node_t                     *pending_pos;
    lxb_html_tree_insertion_position_t pending_ipos;
    lexbor_str_t                       pending_text;

    lexbor_array_obj_t             *parse_errors;

    /* How many elements this parse has named by their creation in it (the embedder's lxb_html_tree_node_created):
       the last ordinal given, 0 before the first. */
    uint32_t                       elements_named;

    bool                           foster_parenting;
    bool                           frameset_ok;
    bool                           scripting;
    bool                           allow_declarative_shadow_roots;   /* HTML 13.2.4.5, set by the opener */

    lxb_html_tree_insertion_mode_f mode;
    lxb_html_tree_insertion_mode_f original_mode;
    lxb_html_tree_append_attr_f    before_append_attr;
    lxb_html_tree_popped_f         popped;      /* NULL: nothing observes the pops */
    void                           *popped_ctx;

    lxb_status_t                   status;

    size_t                         ref_count;
};

/*
 * HTML 13.2.6 "Tree construction" -- its DOM writes are DOM 4.2.3 "Mutation algorithms"' append, insert and
 * remove (13.2.6.4.7's adoption agency, 13.2.6.4.1's DocumentType append and 13.2.6.1's insert at the adjusted
 * insertion location), made through the public mutators, which record themselves (lexbor/dom/capture.h).
 *
 * The embedder defines the functions below at link time: one definition per program, so no parse can
 * reach a default. Each is told the tree builder doing the parse, which names the document being built.
 */

/* 13.2.6 made `node`, before it is anywhere. A creation happens once, while 13.2.6.4.7's adoption agency
   inserts one node several times, so an embedder that owns what a parse built records it here and not at an
   insert. Every node 13.2.6 builds comes from lxb_html_tree_create_node, the one call site. */
LXB_API void
lxb_html_tree_node_created(lxb_html_tree_t *tree, lxb_dom_node_t *node);

/* 13.2.6.1 "create an element for a token", once its step "For each attribute of attributes, append attribute
   to element" has run: DOM 4.9's append an attribute ends in handle attribute changes, whose attribute change
   steps an embedder runs here, because the attributes are written with `lxb_dom_attr_set_value_wo_copy`. */
LXB_API void
lxb_html_tree_element_created(lxb_html_tree_t *tree, lxb_dom_element_t *element);

/* 13.2.6.1 inserted `node` with DOM's insert: the embedder runs what its document owes an inserted node. */
LXB_API void
lxb_html_tree_node_inserted(lxb_html_tree_t *tree, lxb_dom_node_t *node);

/* 13.2.6.1 flush pending text is about to append to `text`'s data with DOM 4.10's replace data (offset its
   length, count 0): the embedder runs the steps around the write, from step 4's mutation record on. */
LXB_API void
lxb_html_tree_text_replacing(lxb_html_tree_t *tree, lxb_dom_character_data_t *text);

/* 13.2.6.4.4's template start tag once template is on the stack of open elements, asked only when the parser's
   allow declarative shadow roots is true and hostIsRoot is false: the embedder runs the steps from "If
   template's shadowrootmode attribute is not in the None state" through "Set shadow's declarative to true" and
   answers the shadow root it attached to `host`, which becomes template's template contents, or NULL when the
   template is to be inserted. */
LXB_API lxb_dom_node_t *
lxb_html_tree_declarative_shadow_root(lxb_html_tree_t *tree, lxb_dom_node_t *host,
                                      lxb_dom_element_t *template_element);


LXB_API lxb_html_tree_t *
lxb_html_tree_create(void);

LXB_API lxb_status_t
lxb_html_tree_init(lxb_html_tree_t *tree, lxb_html_tokenizer_t *tkz);

LXB_API lxb_html_tree_t *
lxb_html_tree_ref(lxb_html_tree_t *tree);

LXB_API lxb_html_tree_t *
lxb_html_tree_unref(lxb_html_tree_t *tree);

LXB_API void
lxb_html_tree_clean(lxb_html_tree_t *tree);

LXB_API lxb_html_tree_t *
lxb_html_tree_destroy(lxb_html_tree_t *tree);

LXB_API lxb_status_t
lxb_html_tree_stop_parsing(lxb_html_tree_t *tree);

LXB_API bool
lxb_html_tree_process_abort(lxb_html_tree_t *tree);

LXB_API void
lxb_html_tree_parse_error(lxb_html_tree_t *tree, lxb_html_token_t *token,
                          lxb_html_tree_error_id_t id);

LXB_API bool
lxb_html_tree_construction_dispatcher(lxb_html_tree_t *tree,
                                      lxb_html_token_t *token);

LXB_API lxb_dom_node_t *
lxb_html_tree_appropriate_place_inserting_node(lxb_html_tree_t *tree,
                                      lxb_dom_node_t *override_target,
                                      lxb_html_tree_insertion_position_t *ipos);

LXB_API lxb_html_element_t *
lxb_html_tree_insert_foreign_element(lxb_html_tree_t *tree,
                                     lxb_html_token_t *token, lxb_ns_id_t ns,
                                     bool only_add_stack);

/*
 * HTML §13.2.6.1 "Creating and inserting nodes"' create an element for a token, given the token, the namespace and
 * the intended parent, whose node document the element is created in ("Let document be targetParent's node
 * document"). A template's contents are a parent whose node document is its inert owner.
 */
LXB_API lxb_html_element_t *
lxb_html_tree_create_element_for_token(lxb_html_tree_t *tree,
                                       lxb_html_token_t *token, lxb_ns_id_t ns,
                                       lxb_dom_node_t *intended_parent);

LXB_API lxb_status_t
lxb_html_tree_append_attributes(lxb_html_tree_t *tree,
                                lxb_dom_element_t *element,
                                lxb_html_token_t *token, lxb_ns_id_t ns);

LXB_API lxb_status_t
lxb_html_tree_append_attributes_from_element(lxb_html_tree_t *tree,
                                             lxb_dom_element_t *element,
                                             lxb_dom_element_t *from,
                                             lxb_ns_id_t ns);

LXB_API lxb_status_t
lxb_html_tree_adjust_mathml_attributes(lxb_html_tree_t *tree,
                                       lxb_dom_attr_t *attr, void *ctx);

LXB_API lxb_status_t
lxb_html_tree_adjust_svg_attributes(lxb_html_tree_t *tree,
                                    lxb_dom_attr_t *attr, void *ctx);

LXB_API lxb_status_t
lxb_html_tree_adjust_foreign_attributes(lxb_html_tree_t *tree,
                                        lxb_dom_attr_t *attr, void *ctx);

/* HTML 13.2.6.1 insert a character, with the token's text as data. */
LXB_API lxb_status_t
lxb_html_tree_insert_character(lxb_html_tree_t *tree, lxb_html_token_t *token);

/* HTML 13.2.6.1 insert a character, given `str` as data, which it takes: appended to the pending text, or
   destroyed when there is nowhere to insert it. */
LXB_API lxb_status_t
lxb_html_tree_insert_character_for_data(lxb_html_tree_t *tree,
                                        lexbor_str_t *str);

/* HTML 13.2.6.1 flush pending text: the pending text becomes previousSibling's data through DOM 4.10's replace
   data, or a new Text node inserted at its insertion location. */
LXB_API lxb_status_t
lxb_html_tree_flush_pending_text(lxb_html_tree_t *tree);

LXB_API lxb_dom_comment_t *
lxb_html_tree_insert_comment(lxb_html_tree_t *tree,
                             lxb_html_token_t *token, lxb_dom_node_t *pos);

LXB_API lxb_dom_document_type_t *
lxb_html_tree_create_document_type_from_token(lxb_html_tree_t *tree,
                                              lxb_html_token_t *token);

LXB_API void
lxb_html_tree_node_delete_deep(lxb_html_tree_t *tree, lxb_dom_node_t *node);

LXB_API lxb_html_element_t *
lxb_html_tree_generic_rawtext_parsing(lxb_html_tree_t *tree,
                                      lxb_html_token_t *token);

LXB_API lxb_html_element_t *
lxb_html_tree_generic_rcdata_parsing(lxb_html_tree_t *tree,
                                     lxb_html_token_t *token);

LXB_API void
lxb_html_tree_generate_implied_end_tags(lxb_html_tree_t *tree,
                                        lxb_tag_id_t ex_tag, lxb_ns_id_t ex_ns);

LXB_API void
lxb_html_tree_generate_all_implied_end_tags_thoroughly(lxb_html_tree_t *tree,
                                                       lxb_tag_id_t ex_tag,
                                                       lxb_ns_id_t ex_ns);

LXB_API void
lxb_html_tree_reset_insertion_mode_appropriately(lxb_html_tree_t *tree);

LXB_API lxb_dom_node_t *
lxb_html_tree_element_in_scope(lxb_html_tree_t *tree, lxb_tag_id_t tag_id,
                               lxb_ns_id_t ns, lxb_html_tag_category_t ct);

LXB_API lxb_dom_node_t *
lxb_html_tree_element_in_scope_by_node(lxb_html_tree_t *tree,
                                       lxb_dom_node_t *by_node,
                                       lxb_html_tag_category_t ct);

LXB_API lxb_dom_node_t *
lxb_html_tree_element_in_scope_h123456(lxb_html_tree_t *tree);

LXB_API lxb_dom_node_t *
lxb_html_tree_element_in_scope_tbody_thead_tfoot(lxb_html_tree_t *tree);

LXB_API lxb_dom_node_t *
lxb_html_tree_element_in_scope_td_th(lxb_html_tree_t *tree);

LXB_API lxb_dom_node_t *
lxb_html_tree_element_in_scope_option_optgroup(lxb_html_tree_t *tree);

LXB_API bool
lxb_html_tree_check_scope_element(lxb_html_tree_t *tree);

LXB_API lxb_status_t
lxb_html_tree_close_p_element(lxb_html_tree_t *tree, lxb_html_token_t *token);

LXB_API bool
lxb_html_tree_adoption_agency_algorithm(lxb_html_tree_t *tree,
                                        lxb_html_token_t *token,
                                        lxb_status_t *status);

LXB_API bool
lxb_html_tree_html_integration_point(lxb_dom_node_t *node);

LXB_API lxb_status_t
lxb_html_tree_adjust_attributes_mathml(lxb_html_tree_t *tree,
                                       lxb_dom_attr_t *attr, void *ctx);

LXB_API lxb_status_t
lxb_html_tree_adjust_attributes_svg(lxb_html_tree_t *tree,
                                    lxb_dom_attr_t *attr, void *ctx);


/*
 * Inline functions
 */
lxb_inline lxb_status_t
lxb_html_tree_begin(lxb_html_tree_t *tree, lxb_html_document_t *document)
{
    tree->document = document;

    return lxb_html_tokenizer_begin(tree->tkz_ref);
}

lxb_inline lxb_status_t
lxb_html_tree_chunk(lxb_html_tree_t *tree, const lxb_char_t *html, size_t size)
{
    lxb_status_t status = lxb_html_tokenizer_chunk(tree->tkz_ref, html, size);
    lxb_status_t flushed;

    /* Chromium flushes the pending text whenever its parser yields, and a chunk's end is a yield: measured in
       Chrome 155, text split by a network chunk boundary or by the end of a document.write() is one Text node
       whose second half arrives as a characterData record. HTML 13.2.6 Tree construction keeps it pending until
       the next non-character token; a page observes the difference, so this follows Chromium.
       Named residual. Not covered: a chunk is the engine's rest unit, not the network's chunk or the whole
       document.write() string Chromium pumps at once. Next diff: deliver a reply in the chunks the network
       received, recorded so a replay delivers the same ones, and carry pending text in the parser snapshot
       across the units of one write. Absent, a MutationObserver sees a characterData record where Chromium's
       chunking and the engine's rest unit split a text run differently. */
    flushed = lxb_html_tree_flush_pending_text(tree);

    return status != LXB_STATUS_OK ? status : flushed;
}

lxb_inline lxb_status_t
lxb_html_tree_end(lxb_html_tree_t *tree)
{
    if (tree->document->done != NULL) {
        tree->document->done(tree->document);
    }

    return lxb_html_tokenizer_end(tree->tkz_ref);
}

lxb_inline lxb_status_t
lxb_html_tree_build(lxb_html_tree_t *tree, lxb_html_document_t *document,
                    const lxb_char_t *html, size_t size)
{
    tree->status = lxb_html_tree_begin(tree, document);
    if (tree->status != LXB_STATUS_OK) {
        return tree->status;
    }

    tree->status = lxb_html_tree_chunk(tree, html, size);
    if (tree->status != LXB_STATUS_OK) {
        return tree->status;
    }

    return lxb_html_tree_end(tree);
}

/*
 * 13.2.6's ONE NODE FACTORY -- see lxb_html_tree_node_created for why the hook is here and not at the
 * five callers. The hook runs only on a node that was actually made; a NULL is an allocation failure and there
 * is nothing to own. `document` is the node document 13.2.6.1 names: its target parent's, which is not the
 * parser's Document inside a template's contents.
 */
lxb_inline lxb_dom_node_t *
lxb_html_tree_create_node(lxb_html_tree_t *tree, lxb_dom_document_t *document,
                          lxb_tag_id_t tag_id, lxb_ns_id_t ns)
{
    lxb_dom_node_t *node;

    node = (lxb_dom_node_t *) lxb_html_interface_create(lxb_html_interface_document(document),
                                                        tag_id, ns);
    if (node != NULL) {
        lxb_html_tree_node_created(tree, node);
    }

    return node;
}

lxb_inline bool
lxb_html_tree_node_is(const lxb_dom_node_t *node, lxb_tag_id_t tag_id)
{
    return node->local_name == tag_id && node->ns == LXB_NS_HTML;
}

lxb_inline lxb_dom_node_t *
lxb_html_tree_current_node(lxb_html_tree_t *tree)
{
    if (tree->open_elements->length == 0) {
        return NULL;
    }

    return (lxb_dom_node_t *)
        tree->open_elements->list[ (tree->open_elements->length - 1) ];
}

lxb_inline lxb_dom_node_t *
lxb_html_tree_adjusted_current_node(lxb_html_tree_t *tree)
{
    if(tree->fragment != NULL && tree->open_elements->length == 1) {
        return lxb_dom_interface_node(tree->fragment);
    }

    return lxb_html_tree_current_node(tree);
}

lxb_inline lxb_html_element_t *
lxb_html_tree_insert_html_element(lxb_html_tree_t *tree,
                                  lxb_html_token_t *token)
{
    return lxb_html_tree_insert_foreign_element(tree, token, LXB_NS_HTML,
                                                false);
}

/*
 * 13.2.6.1 "Creating and inserting nodes" -- "insert `node` at the adjusted insertion location", whose two
 * positions are the two arms below. `tree` is taken because the write belongs to a PARSE and an interposing
 * embedder has to know which one: the tree is what names the document being built into, and every other
 * `lxb_html_tree_*` entry takes it for the same reason.
 */
lxb_inline void
lxb_html_tree_insert_node(lxb_html_tree_t *tree, lxb_dom_node_t *to,
                          lxb_dom_node_t *node,
                          lxb_html_tree_insertion_position_t ipos)
{
    if (ipos == LXB_HTML_TREE_INSERTION_POSITION_BEFORE) {
        lxb_dom_node_insert_before(to, node);
    }
    else {
        lxb_dom_node_insert_child(to, node);
    }

    lxb_html_tree_node_inserted(tree, node);
}

/* TODO: if we not need to save parse errors?! */
lxb_inline void
lxb_html_tree_acknowledge_token_self_closing(lxb_html_tree_t *tree,
                                             lxb_html_token_t *token)
{
    if ((token->type & LXB_HTML_TOKEN_TYPE_CLOSE_SELF) == 0) {
        return;
    }

    bool is_void = lxb_html_tag_is_void(token->tag_id);

    if (!is_void) {
        lxb_html_tree_parse_error(tree, token,
                                  LXB_HTML_RULES_ERROR_NOVOHTELSTTAWITRSO);
    }
}

lxb_inline bool
lxb_html_tree_mathml_text_integration_point(lxb_dom_node_t *node)
{
    if (node->ns == LXB_NS_MATH) {
        switch (node->local_name) {
            case LXB_TAG_MI:
            case LXB_TAG_MO:
            case LXB_TAG_MN:
            case LXB_TAG_MS:
            case LXB_TAG_MTEXT:
                return true;
        }
    }

    return false;
}

lxb_inline bool
lxb_html_tree_scripting(lxb_html_tree_t *tree)
{
    return tree->scripting;
}

lxb_inline void
lxb_html_tree_scripting_set(lxb_html_tree_t *tree, bool scripting)
{
    tree->scripting = scripting;
}

lxb_inline void
lxb_html_tree_attach_document(lxb_html_tree_t *tree, lxb_html_document_t *doc)
{
    tree->document = doc;
}

lxb_inline bool
lxb_html_tree_is_fragment(lxb_html_tree_t *tree)
{
    return tree->fragment != NULL;
}

lxb_inline bool
lxb_html_tree_is_fragment_element(lxb_html_tree_t *tree,
                                  lxb_tag_id_t tag_id, lxb_ns_id_t ns)
{
    lxb_dom_node_t *fragment = tree->fragment;

    return lxb_html_tree_is_fragment(tree)
            && fragment->local_name == tag_id && fragment->ns == ns;
}

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LEXBOR_HTML_TREE_H */
