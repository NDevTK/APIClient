/* See operation.h. */
#include "solver/operation.h"

#include <ctype.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/reclaim.h"

/* `value`, taken, as `member`'s, at its place in the order; freed where the list holds it. */
static void operation_add(Operations *ops, const char *member, char *value)
{
    int at = 0;

    CHECK(value, "operation: OOM copying an operation's name");
    for (; at < ops->n; at++) {
        int c = strcmp(ops->op[at].value, value);

        if (!c) c = strcmp(ops->op[at].member, member);
        if (!c) { free(value); return; }
        if (c > 0) break;
    }
    ops->op = realloc(ops->op, (size_t)(ops->n + 1) * sizeof *ops->op);
    CHECK(ops->op, "operation: OOM listing a request's operations");
    memmove(ops->op + at + 1, ops->op + at, (size_t)(ops->n - at) * sizeof *ops->op);
    ops->op[at] = (Operation){ member, value };
    ops->n++;
}

static const char *name_end(const char *p)
{
    while (isalnum((unsigned char)*p) || *p == '_') p++;
    return p;
}

/* `p` past what GraphQL §2.1.7 "Insignificant Commas" and the ignored tokens beside it are. */
static const char *skip_ignored(const char *p)
{
    for (;;) {
        if (*p == '#') p += strcspn(p, "\r\n");
        else if (*p && strchr(" \t\r\n,", *p)) p++;
        else if (!strncmp(p, "\xef\xbb\xbf", 3)) p += 3;
        else return p;
    }
}

/* `p`, at a `"`, past the string (GraphQL §2.9.4 "String Value"). */
static const char *skip_string(const char *p)
{
    if (!strncmp(p, "\"\"\"", 3)) {
        for (p += 3; *p && strncmp(p, "\"\"\"", 3); p++)
            if (!strncmp(p, "\\\"\"\"", 4)) p += 3;
        return *p ? p + 3 : p;
    }
    for (p++; *p && *p != '"' && *p != '\n'; p++) if (*p == '\\' && p[1]) p++;
    return *p ? p + 1 : p;
}

/* The name of the one operation the document `p` defines (GraphQL §2.3 "Operations"), owned, or NULL where it defines
   none, several, or one with no name. */
static char *document_operation(const char *p)
{
    const char *name = NULL;
    size_t n = 0;
    int operations = 0, depth = 0;

    while (*(p = skip_ignored(p))) {
        if (*p == '"') { p = skip_string(p); continue; }
        if (*p == '{') {
            /* The `query` shorthand is a selection set with no keyword before it. */
            if (!depth++ && !operations) operations = 1;
        } else if (*p == '(') {
            depth++;
        } else if (*p == '}' || *p == ')') {
            depth--;
        } else if (!depth && isalpha((unsigned char)*p)) {
            const char *e = name_end(p);
            const size_t k = (size_t)(e - p);

            if ((k == 5 && !strncmp(p, "query", k)) || (k == 8 && !strncmp(p, "mutation", k)) ||
                (k == 12 && !strncmp(p, "subscription", k))) {
                const char *s = skip_ignored(e);

                operations++;
                name = s;
                n = (size_t)(name_end(s) - s);
                e = s + n;
            } else if (k == 8 && !strncmp(p, "fragment", k)) {
                /* A definition of its own up to its selection set's end, which is no operation's. */
                p = e;
                while (*(p = skip_ignored(p))) {
                    if (*p == '"') { p = skip_string(p); continue; }
                    if (*p == '{') depth++;
                    if (*p++ == '}' && --depth <= 0) break;
                }
                depth = 0;
                continue;
            }
            p = e;
            continue;
        }
        p++;
    }
    if (operations != 1 || !n) return NULL;
    name = reclaim_strndup(name, n);
    CHECK(name, "operation: OOM copying an operation's name");
    return (char *)name;
}

static const char *known(const BodyNode *object, const char *name)
{
    const BodyNode *v = body_node_get(object, name);

    return v ? body_node_known(v) : NULL;
}

/* The operation one request object states. */
static void operation_of(Operations *ops, const BodyNode *request)
{
    const char *name = known(request, "operationName"), *rpc = known(request, "jsonrpc");
    const char *query = known(request, "query"), *method = known(request, "method");
    const BodyNode *x = body_node_get(request, "extensions");
    const BodyNode *persisted = x ? body_node_get(x, "persistedQuery") : NULL;
    const char *hash = persisted ? known(persisted, "sha256Hash") : NULL;
    char *own;

    if (name && name[0]) operation_add(ops, "operationName", reclaim_strdup(name));
    else if (query && (own = document_operation(query)) != NULL) operation_add(ops, "query", own);
    else if (hash && hash[0]) operation_add(ops, "sha256Hash", reclaim_strdup(hash));
    else if (rpc && !strcmp(rpc, "2.0") && method && method[0]) operation_add(ops, "method", reclaim_strdup(method));
}

Operations operations_of_body(const BodyNode *body)
{
    Operations ops = { 0 };
    const BodyNode *item;

    if (!body) return ops;
    operation_of(&ops, body);
    if (!body_node_name(body, 0))
        for (int i = 0; (item = body_node_item(body, i)) != NULL; i++) operation_of(&ops, item);
    return ops;
}

void operations_of_query(Operations *ops, const char *name, const char *value)
{
    if (!strcmp(name, "operationName") && value[0]) operation_add(ops, "operationName", reclaim_strdup(value));
}

void operations_free(Operations *ops)
{
    for (int i = 0; i < ops->n; i++) free(ops->op[i].value);
    free(ops->op);
    *ops = (Operations){ 0 };
}
