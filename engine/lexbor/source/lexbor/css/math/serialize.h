/*
 * css-values-4 §10.13 Serialization of the calculation tree lexbor/css/math/parse.h builds.
 */

#ifndef LXB_CSS_MATH_SERIALIZE_H
#define LXB_CSS_MATH_SERIALIZE_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/core/serialize.h"
#include "lexbor/css/math/parse.h"


/* §10.13's "serialize a math function" over the tree rooted at `root`, as it stands: simplifying it first
   (§10.10.1) is the caller's, so a tree read straight from the parser writes the calculation the page wrote.
   The tree must be one lxb_css_math_parse built over a known unit for every dimension. */
LXB_API lxb_status_t
lxb_css_math_serialize(const lxb_css_math_node_t *root, lexbor_serialize_cb_f cb, void *ctx);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LXB_CSS_MATH_SERIALIZE_H */
