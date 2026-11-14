/* The pre-boot baseline's names for the nodes of the root document's tree (solver/engine.c's seal), the DOM half
   of quickjs.h's JS_BaselineName: each node the seal finds, numbered from 1 in tree order. Another process of the
   same build parses the same document to the same tree before its own seal (cold.h's same-build verdict compares
   the trees' digest), so a name there is the same node. A node destroyed since the seal is named by nothing. */
#ifndef ENGINE_HOST_SOLVER_DOM_SEAL_H
#define ENGINE_HOST_SOLVER_DOM_SEAL_H

#include <stdint.h>
#include <lexbor/dom/dom.h>

/* Names the tree under `root`, root first. Once per session, before dom_seal_free. */
void dom_seal_tree(lxb_dom_node_t *root);
/* `n`'s name, 0 for a node the seal did not find or one destroyed since. */
uint32_t dom_seal_name(const lxb_dom_node_t *n);
/* The node named `name`, NULL for none. */
lxb_dom_node_t *dom_seal_node(uint32_t name);
/* `n` is being destroyed (core/dom/node_interface.c's destroy dispatcher): its name goes with it. */
void dom_seal_forget(const lxb_dom_node_t *n);
/* The session's names, released with its frontier. */
void dom_seal_free(void);

#endif
