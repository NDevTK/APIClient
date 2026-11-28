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

struct lxb_html_tree {
    lxb_html_tokenizer_t           *tkz_ref;

    lxb_html_document_t            *document;
    lxb_dom_node_t                 *fragment;

    lxb_html_form_element_t        *form;

    lexbor_array_t                 *open_elements;
    lexbor_array_t                 *active_formatting;
    lexbor_array_obj_t             *template_insertion_modes;

    lxb_html_tree_pending_table_t  pending_table;

    lexbor_array_obj_t             *parse_errors;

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

typedef enum {
    LXB_HTML_TREE_INSERTION_POSITION_CHILD  = 0x00,
    LXB_HTML_TREE_INSERTION_POSITION_BEFORE = 0x01
}
lxb_html_tree_insertion_position_t;

/*
 * HTML 13.2.6 "Tree construction" -- ITS DOM WRITES, AS ONE INTERPOSABLE INTERFACE.
 *
 * Tree construction reached the DOM through the `_wo_events` primitives at eight sites and, for the character
 * merge of 13.2.6.1 "Creating and inserting nodes", through `lexbor_str_append` into a Text node's own
 * `char_data.data` -- which is not a mutator call at all and so has no interception point in any version. An
 * embedder that keeps per-flow undo state over this document cannot see any of it, and neither can the
 * document's own `mutation` table, which those sites opt out of by construction.
 *
 * THE `_wo_events` USE IS ALSO A SPEC DEVIATION ON ITS OWN, INDEPENDENTLY OF ANY EMBEDDER. 13.2.6.4.7 'The "in
 * body" insertion mode's adoption agency algorithm says "Append lastNode to node", "If lastNode's parent is
 * non-null, then remove lastNode", "Insert lastNode at adjustedInsertionLocation", "Take all of the child
 * nodes of furthestBlock and append them to the element created in the last step" and "Append that new element
 * to furthestBlock" -- every one of those is DOM 4.2.3 "Mutation algorithms"' append/insert/remove, which runs
 * the insertion and removing steps. 13.2.6.4.1 'The "initial" insertion mode' appends the DocumentType to the
 * Document the same way, and 13.2.6.1's foster-parented insert is an ordinary insert at a position. So the
 * DEFAULT implementation below is the public mutator, and the interface is what an embedder replaces.
 *
 * `append_data` IS SEPARATE FROM `insert_child` BECAUSE THE STANDARD MAKES IT SEPARATE. 13.2.6.1's "insert a
 * character" step 3 says "If there is a Text node immediately before insertionLocation, then append data to
 * that Text node's data" -- and "data" there links DOM's CharacterData `data` concept, NOT 4.10 "Interface
 * CharacterData"'s "replace data" algorithm. So the merge queues no "characterData" mutation record (that is
 * replace data's step 4) and adjusts no live range: it is a direct write of the node's data, and an interface
 * that routed it through a replace would be a fidelity bug in both directions.
 *
 * ONE POINTER, NEVER A CHOICE AT THE WRITE SITE. There is no NULL branch and no per-site test: the pointer
 * starts at lexbor's own table and an embedder swaps it whole. A site that could pick between two
 * implementations is a site that silently keeps the old one for whatever it fails to recognise.
 */
/*
 * `create` IS NOT ONE OF THE WRITES AND THAT IS WHY IT IS HERE. The four members below are MUTATIONS of a tree
 * that already exists; this one is the moment 13.2.6 MAKES a node, before it is anywhere. An embedder keeping
 * per-flow undo state needs both halves and they are not interchangeable: the mutation tells it what to put
 * back, and the creation tells it what to DESTROY when the flow that built it is thrown away. Without it a
 * parse into a shared tree leaves every element, comment, Text node and DocumentType it built owned by nobody
 * -- detached by the undo and freed by no one.
 *
 * IT CANNOT BE INFERRED FROM `insert_child`, which is the tempting place to put it. 13.2.6.4.7 'The "in body"
 * insertion mode's adoption agency algorithm REMOVES a node and INSERTS it again, several times for one node,
 * so an ownership record taken at the insert is taken more than once for one node -- and two records that each
 * destroy it is a double free. A creation happens exactly once, which is the property the record needs.
 *
 * ONE FACTORY, so one call site: every node 13.2.6 builds comes from `lxb_html_tree_create_node` below --
 * `create_element_for_token`, the Text node of "insert a character", the comment, the DocumentType, and the
 * `html` element the "before html" insertion mode makes -- and the hook is called there rather than at those
 * five, so a sixth cannot forget it.
 */
/*
 * `declarative_shadow_root` is HTML 13.2.6.4.4's template start tag once template is on the stack of open
 * elements, asked only when the parser's allow declarative shadow roots is true and hostIsRoot is false: the
 * embedder runs the steps from "If template's shadowrootmode attribute is not in the None state" through "Set
 * shadow's declarative to true" and answers the shadow root it attached to `host`, which becomes template's
 * template contents, or NULL when the template is to be inserted.
 */
/*
 * `element_created` is 13.2.6.1 "create an element for a token" once its step "For each attribute of
 * attributes, append attribute to element" has run. DOM 4.9's append an attribute ends in handle attribute
 * changes, whose attribute change steps an embedder runs here, because the attributes are written with
 * `lxb_dom_attr_set_value_wo_copy` and reach no DOM mutation algorithm.
 */
typedef struct {
    void (*create)(lxb_html_tree_t *tree, lxb_dom_node_t *node);
    void (*element_created)(lxb_html_tree_t *tree, lxb_dom_element_t *element);
    void (*insert_child)(lxb_html_tree_t *tree, lxb_dom_node_t *to,
                         lxb_dom_node_t *node);
    void (*insert_before)(lxb_html_tree_t *tree, lxb_dom_node_t *to,
                          lxb_dom_node_t *node);
    void (*remove)(lxb_html_tree_t *tree, lxb_dom_node_t *node);
    lxb_status_t (*append_data)(lxb_html_tree_t *tree,
                                lxb_dom_character_data_t *chrs,
                                const lxb_char_t *data, size_t len);
    lxb_dom_node_t *(*declarative_shadow_root)(lxb_html_tree_t *tree, lxb_dom_node_t *host,
                                               lxb_dom_element_t *template_element);
}
lxb_html_tree_dom_cb_t;

LXB_API const lxb_html_tree_dom_cb_t *
lxb_html_tree_dom(void);

LXB_API void
lxb_html_tree_dom_set(const lxb_html_tree_dom_cb_t *cb);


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

LXB_API lxb_status_t
lxb_html_tree_insert_character(lxb_html_tree_t *tree, lxb_html_token_t *token,
                               lxb_dom_node_t **ret_node);

LXB_API lxb_status_t
lxb_html_tree_insert_character_for_data(lxb_html_tree_t *tree,
                                        lexbor_str_t *str,
                                        lxb_dom_node_t **ret_node);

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
    return lxb_html_tokenizer_chunk(tree->tkz_ref, html, size);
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
 * 13.2.6's ONE NODE FACTORY -- see `create` in lxb_html_tree_dom_cb_t for why the hook is here and not at the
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
        lxb_html_tree_dom()->create(tree, node);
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
    const lxb_html_tree_dom_cb_t *dom = lxb_html_tree_dom();

    if (ipos == LXB_HTML_TREE_INSERTION_POSITION_BEFORE) {
        dom->insert_before(tree, to, node);
        return;
    }

    dom->insert_child(tree, to, node);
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
