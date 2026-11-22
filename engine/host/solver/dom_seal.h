/* The pre-boot baseline's names for the nodes of the root document's tree (solver/engine.c's seal), the DOM half
   of quickjs.h's JS_BaselineName: each node the seal finds, numbered from 1 in tree order. Another process of the
   same build parses the same document to the same tree before its own seal (cold.h's same-build verdict compares
   the trees' digest), so a name there is the same node. A node destroyed since the seal is named by nothing. */
#ifndef ENGINE_HOST_SOLVER_DOM_SEAL_H
#define ENGINE_HOST_SOLVER_DOM_SEAL_H

#include <stdint.h>
#include <lexbor/dom/dom.h>

/* A node made after the seal is named only while a park document describes it by content (solver/dom_cow.h's
   cross-session form): DOM_SEAL_BORN + k for the document's k-th such node in written order, which the reader of
   that document gives the node it builds k-th. A seal name is below DOM_SEAL_BORN. */
#define DOM_SEAL_BORN 0x80000000u

/* Names the tree under `root`, root first. Once per session, before dom_seal_free. */
void dom_seal_tree(lxb_dom_node_t *root);
/* `n`'s name, 0 for a node neither the seal nor a born name names, or one destroyed since. */
uint32_t dom_seal_name(const lxb_dom_node_t *n);
/* The node named `name`, NULL for none. */
lxb_dom_node_t *dom_seal_node(uint32_t name);
/* `n`, which no name names, takes the next born name, and answers it. */
uint32_t dom_seal_born(const lxb_dom_node_t *n);
/* How many born names are given; and the names above `count` taken back (a dry walk's, a document's end). */
uint32_t dom_seal_born_count(void);
void dom_seal_born_truncate(uint32_t count);
/* `n` is being destroyed (core/dom/node_interface.c's destroy dispatcher, core/dom/attr_list.c's attribute
   destroy): its name goes with it. */
void dom_seal_forget(const lxb_dom_node_t *n);
/* The session's names, released with its frontier. */
void dom_seal_free(void);

#endif
