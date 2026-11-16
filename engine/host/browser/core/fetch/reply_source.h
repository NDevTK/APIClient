/* WHAT A REPLY'S BYTES ARE CALLED — ONE spelling, for every interface that hands a page a byte sequence a
   SERVER filled. See reply_source.c for why it is one and why it is percent-encoded. */
#ifndef ENGINE_HOST_BROWSER_CORE_FETCH_REPLY_SOURCE_H
#define ENGINE_HOST_BROWSER_CORE_FETCH_REPLY_SOURCE_H
#include <stddef.h>

/* NAME A REPLY AFTER THE ADDRESS ITS BYTES CAME FROM. `url` is the reply's own URL, serialized — Fetch's
   `response.url` and XHR §3.6.1 The responseURL getter are the same fact through two doors, and both are
   already in hand at the two call sites, so nothing is plumbed to reach this.
   Returns a MALLOC'D name the caller frees, or NULL when there is no address — which is the POSITIVE
   statement that these bytes are not a server's (a `new Response("x")` the page built has no URL), never a
   hole a default fills. */
char *reply_source_name(const char *url, size_t len);

/* A reply's bytes, named `name` (reply_source_name), as the precondition they are: server-held application state
   whose value the observed world holds (concolic_declare_observed_precondition), so a sink they reach is that
   precondition's result and never an attacker PoC. Called where a reply's received bytes become a value;
   idempotent. reply_source_free gives every such row back. */
void  reply_source_declare(const char *name);
/* The body the attacker's server answers the request named `request` (its display shape) with, as the attacker
   source it is (SRC_DELIVER_ATTACKER_SERVER): the name, malloc'd, declared on first use. A row of its own and
   never the observed precondition reply_source_declare names, because these bytes are the attacker's act and
   those a server's answer the world observed. */
char *reply_source_attacker(const char *request);
/* Declares the attacker-server row named `src` on first use, for a name read from a recipe's serve act, which is
   input: answers 0, declaring nothing, for a name that is not one reply_source_attacker spells. */
int   reply_source_attacker_declare(const char *src);
void  reply_source_free(void);

#endif
