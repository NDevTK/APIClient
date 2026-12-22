/* The operations a request states (docs/spec/tool-output.md): what a server that answers every request at one address
   reads to tell them apart, as the protocol the body or the query is written in names it, where the page's own bytes
   determine it.
     GraphQL over HTTP, "GraphQL-over-HTTP Request": the `operationName`, else the name of the one operation the `query`
       document defines; and where a client sends a hash in the document's place, `extensions.persistedQuery.sha256Hash`.
     JSON-RPC 2.0, §4 "Request object": the `method`.
   A batch, which is an array of such requests, states each one's (JSON-RPC 2.0 §6 "Batch"). */
#ifndef ENGINE_HOST_SOLVER_OPERATION_H
#define ENGINE_HOST_SOLVER_OPERATION_H

#include "solver/body_node.h"

/* One operation: the member that names it, static, and its value, owned by the list. */
typedef struct { const char *member; char *value; } Operation;
typedef struct { Operation *op; int n; } Operations;

/* The operations `body` states, NULL for none, each once and sorted by value and then member. */
Operations operations_of_body(const BodyNode *body);
/* The one a query's `name` and percent-encoded `value` state, added to `ops`.
   Named residual. Not covered: a hash in a GET's `extensions` whose request has no `operationName`. Next diff: the
   parameter's text read as JSON (solver/body_text.h) and asked as a body is. Absence shows as: GETs of different
   `sha256Hash` at one address listed as one endpoint. */
void operations_of_query(Operations *ops, const char *name, const char *value);
void operations_free(Operations *ops);

#endif
