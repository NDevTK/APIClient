/* solver/attack.c — a fire-verified PoC's attack, composed from the candidate world the fire ran in.
 *
 * The record is what a reproduction performs, and both reproductions read it: the bytes of each step are the
 * bytes the engine's own reads of that source answered when the candidate fired, so live verify opens the address
 * the engine proved and composes nothing of its own.
 *
 * Named residual. Not covered: every act but the opening of the victim's address under its window name from its
 * referring address (each post with its route, sender and data, the person's steps with their typed text and
 * file bytes, and the chain links that make the app write its own state). The next diff states the posts as
 * steps here, in the order the world delivered them. Absence shows as: a fired PoC whose `attack` holds only its
 * open step while its `pinnedSources` or `acts` state a delivery other than the address, the window name or the
 * referrer. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/frame/location.h"
#include "core/json_buf.h"
#include "solver/attack.h"
#include "solver/concolic.h"
#include "solver/reclaim.h"

/* The open step's fields the delivered sources compose: the address; for a window-name delivery, the name
   HTML §7.2.2.1 "Opening and closing windows"' window open steps take as the target the victim is opened under;
   and for a referrer delivery, the address of the attacker document the victim is opened from, the bytes
   `document.referrer` answered (HTML §3.1.4 "Resource metadata management"). All owned; `name` and `referrer`
   NULL where no source delivers one. */
typedef struct { char *address; char *name; char *referrer; } AttackOpen;

static void attack_place(void *ud, const char *src, const char *kind, const char *read)
{
    AttackOpen *o = ud;
    char *next;

    if (!strcmp(kind, "navigable-name")) {
        DCHECK(o->name == NULL, "two delivered sources each name the window the attack opens");
        o->name = reclaim_strdup(read);
        CHECK(o->name != NULL, "attack: OOM composing a PoC's window name");
        return;
    }
    if (!strcmp(kind, "referring-address")) {
        DCHECK(o->referrer == NULL, "two delivered sources each name the document the attack opens the victim from");
        o->referrer = reclaim_strdup(read);
        CHECK(o->referrer != NULL, "attack: OOM composing a PoC's referrer");
        return;
    }
    if (strcmp(kind, "address")) return;
    next = location_attack_address(o->address, src, read);
    free(o->address);
    o->address = next;
}

char *attack_json(JSContext *ctx)
{
    JsonBuf b = { 0 };
    /* The navigation's address, not the document's current one: the attacker opens what the victim's navigation
       answered, and a page that rewrote its URL before the fire rewrote it after that open. */
    AttackOpen o = { reclaim_strdup(document_creation_url(ctx)), NULL, NULL };
    char *out;

    CHECK(o.address != NULL, "attack: OOM composing a PoC's address");
    DCHECK(concolic_candidate_delivered(), "an attack was composed for a world whose candidate has not delivered");
    concolic_delivered_each(attack_place, &o);
    json_buf_raw(&b, "[{");
    json_buf_key(&b, "step"); json_buf_str(&b, "open");
    json_buf_raw(&b, ","); json_buf_key(&b, "address"); json_buf_str(&b, o.address);
    if (o.name) { json_buf_raw(&b, ","); json_buf_key(&b, "name"); json_buf_str(&b, o.name); }
    if (o.referrer) { json_buf_raw(&b, ","); json_buf_key(&b, "referrer"); json_buf_str(&b, o.referrer); }
    json_buf_raw(&b, "}]");
    free(o.address);
    free(o.name);
    free(o.referrer);
    out = json_buf_take(&b);
    CHECK(out != NULL, "attack: OOM composing a PoC's attack");
    return out;
}
