/*
 * Copyright (C) 2020-2022 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#ifndef LEXBOR_CSS_SELECTORS_PSEUDO_H
#define LEXBOR_CSS_SELECTORS_PSEUDO_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/css/base.h"
#include "lexbor/css/syntax/parser.h"
#include "lexbor/css/selectors/base.h"


/* Selectors 4 §3.6.3 "Pseudo-classing Pseudo-elements": the families of pseudo-element a pseudo-class may
   follow. A pseudo-element's `follow` names its family (and LOGICAL, which :is(), :where() and :not() carry and
   every pseudo-element admits); a pseudo-class's names each family it may follow; it may follow the
   pseudo-element when the two masks meet. utils/lexbor/css/selectors/pseudo.py states whose rules these are. */
typedef enum {
    LXB_CSS_SELECTOR_FOLLOW_LOGICAL             = 1 << 0,
    LXB_CSS_SELECTOR_FOLLOW_USER_ACTION         = 1 << 1,
    LXB_CSS_SELECTOR_FOLLOW_ELEMENT_BACKED      = 1 << 2,
    LXB_CSS_SELECTOR_FOLLOW_SCROLLBAR           = 1 << 3,
    LXB_CSS_SELECTOR_FOLLOW_SELECTION           = 1 << 4,
    LXB_CSS_SELECTOR_FOLLOW_SEARCH_TEXT         = 1 << 5,
    LXB_CSS_SELECTOR_FOLLOW_SCROLL_MARKER       = 1 << 6,
    LXB_CSS_SELECTOR_FOLLOW_SCROLL_MARKER_GROUP = 1 << 7,
    LXB_CSS_SELECTOR_FOLLOW_SCROLL_BUTTON       = 1 << 8,
    LXB_CSS_SELECTOR_FOLLOW_VIEW_TRANSITION     = 1 << 9
}
lxb_css_selector_follow_t;

/* Selectors 4 §3.6.4 "Sub-pseudo-elements": the sets of sub-pseudo-elements a pseudo-element may originate.
   A pseudo-element's `sub` names the set that may follow it, its `sub_of` the sets it is a member of. */
typedef enum {
    LXB_CSS_SELECTOR_SUB_GENERATED = 1 << 0,
    LXB_CSS_SELECTOR_SUB_SLOTTED   = 1 << 1,
    LXB_CSS_SELECTOR_SUB_PART      = 1 << 2,
    LXB_CSS_SELECTOR_SUB_COLUMN    = 1 << 3
}
lxb_css_selector_sub_t;

typedef struct {
    lxb_char_t                          *name;
    size_t                              length;
    unsigned                            id;
    bool                                empty;
    lxb_css_selector_combinator_t       combinator;
    const lxb_css_syntax_cb_function_t  cb;
    bool                                forgiving;
    bool                                comma;
    unsigned                            follow;
}
lxb_css_selectors_pseudo_data_func_t;

typedef struct {
    lxb_char_t *name;
    size_t     length;
    unsigned   id;
    unsigned   follow;
}
lxb_css_selectors_pseudo_data_t;

typedef struct {
    lxb_char_t *name;
    size_t     length;
    unsigned   id;
    bool       legacy;   /* CSS 2's one-colon spelling names it (Selectors 4 §3.6.1) */
    unsigned   follow;
    unsigned   sub;
    unsigned   sub_of;
}
lxb_css_selectors_pseudo_element_data_t;


LXB_API const lxb_css_selectors_pseudo_data_t *
lxb_css_selector_pseudo_class_by_name(const lxb_char_t *name, size_t length);

LXB_API const lxb_css_selectors_pseudo_data_func_t *
lxb_css_selector_pseudo_class_function_by_name(const lxb_char_t *name,
                                               size_t length);

LXB_API const lxb_css_selectors_pseudo_data_func_t *
lxb_css_selector_pseudo_class_function_by_id(unsigned id);

/* Chrome 155 parses every `-webkit-` name the table lacks as one pseudo-element that matches nothing, so a
   lookup of such a name answers the row whose id is LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNKNOWN_WEBKIT. */
LXB_API const lxb_css_selectors_pseudo_element_data_t *
lxb_css_selector_pseudo_element_by_name(const lxb_char_t *name, size_t length);

LXB_API const lxb_css_selectors_pseudo_element_data_t *
lxb_css_selector_pseudo_element_by_id(unsigned id);

LXB_API const lxb_css_selectors_pseudo_data_func_t *
lxb_css_selector_pseudo_element_function_by_name(const lxb_char_t *name,
                                                 size_t length);

LXB_API const lxb_css_selectors_pseudo_data_func_t *
lxb_css_selector_pseudo_element_function_by_id(unsigned id);

LXB_API const lxb_css_selectors_pseudo_data_func_t *
lxb_css_selector_pseudo_function_by_id(unsigned id, bool is_class);

LXB_API bool
lxb_css_selector_pseudo_function_can_empty(unsigned id, bool is_class);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LEXBOR_CSS_SELECTORS_PSEUDO_H */
