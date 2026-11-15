/* solver/attack.c — a fire-verified PoC's attack, composed from the candidate world the fire ran in.
 *
 * The record is what a reproduction performs, and both reproductions read it: the bytes of each step are the
 * bytes the engine's own reads of that source answered when the candidate fired, so live verify opens the address
 * the engine proved and composes nothing of its own.
 *
 * Named residual. Not covered: every act but the opening of the victim's address (the window name the attacker
 * opens it under, each post with its route, sender and data, the person's steps with their typed text and file
 * bytes, and the chain links that make the app write its own state). The next diff states the window name and
 * the posts as steps here, in the order the world delivered them. Absence shows as: a fired PoC whose `attack`
 * holds only its open step while its `pinnedSources` or `acts` state a delivery other than the address. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/frame/location.h"
#include "core/json_buf.h"
#include "solver/attack.h"
#include "solver/concolic.h"
#include "solver/reclaim.h"

/* The address one delivered source places into `ud` (an owned string, replaced). */
static void attack_place(void *ud, const char *src, const char *kind, const char *read)
{
    char **address = ud, *next;

    if (strcmp(kind, "address")) return;
    next = location_attack_address(*address, src, read);
    free(*address);
    *address = next;
}

char *attack_json(JSContext *ctx)
{
    JsonBuf b = { 0 };
    /* The navigation's address, not the document's current one: the attacker opens what the victim's navigation
       answered, and a page that rewrote its URL before the fire rewrote it after that open. */
    char *address = reclaim_strdup(document_creation_url(ctx)), *out;

    CHECK(address != NULL, "attack: OOM composing a PoC's address");
    DCHECK(concolic_candidate_delivered(), "an attack was composed for a world whose candidate has not delivered");
    concolic_delivered_each(attack_place, &address);
    json_buf_raw(&b, "[{");
    json_buf_key(&b, "step"); json_buf_str(&b, "open");
    json_buf_raw(&b, ","); json_buf_key(&b, "address"); json_buf_str(&b, address);
    json_buf_raw(&b, "}]");
    free(address);
    out = json_buf_take(&b);
    CHECK(out != NULL, "attack: OOM composing a PoC's attack");
    return out;
}
