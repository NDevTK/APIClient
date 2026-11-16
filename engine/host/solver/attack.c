/* solver/attack.c — a fire-verified PoC's attack, composed from the candidate world the fire ran in.
 *
 * The record is what a reproduction performs, and both reproductions read it: the bytes of each step are the
 * bytes the engine's own reads of that source answered when the candidate fired, so live verify opens the address
 * the engine proved, posts the messages it delivered, and composes nothing of its own.
 *
 * Named residual. Not covered: the person's steps with their typed text and file bytes, and the chain links that
 * make the app write its own state. The next diff states each typing act's text beside the source it delivers.
 * Absence shows as: a fired PoC whose `acts` type into a field while its `attack` names no text for it. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/frame/location.h"
#include "core/json_buf.h"
#include "core/fetch/reply_source.h"
#include "solver/act_list.h"
#include "solver/attack.h"
#include "solver/concolic.h"
#include "solver/flow.h"
#include "solver/reclaim.h"

/* The open step's fields the delivered sources compose: the address; for a window-name delivery, the name
   HTML §7.2.2.1 "Opening and closing windows"' window open steps take as the target the victim is opened under;
   and for a referrer delivery, the address of the attacker document the victim is opened from, the bytes
   `document.referrer` answered (HTML §3.1.4 "Resource metadata management"). All owned; `name` and `referrer`
   NULL where no source delivers one. */
typedef struct { char *address; char *name; char *referrer; JsonBuf serve; } AttackOpen;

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
    if (!strcmp(kind, "attacker-server")) {
        char *request = reply_source_attacker_request(src);

        /* The request must reach the attacker's server for its answer to be read, and the address that makes it
           do so is the request class's delivery for the same request, which this open step does not yet carry. */
        if (strchr(request, '{'))
            DFAIL("a PoC's serve act answers a request whose address is still an unknown — compose the open "
                  "step's address from the request class's fired delivery for that request, so the attack "
                  "points the request at the attacker's server before its answer is served");
        json_buf_raw(&o->serve, ",{");
        json_buf_key(&o->serve, "step"); json_buf_str(&o->serve, "serve");
        json_buf_raw(&o->serve, ","); json_buf_key(&o->serve, "request"); json_buf_str(&o->serve, request);
        json_buf_raw(&o->serve, ","); json_buf_key(&o->serve, "body"); json_buf_str(&o->serve, read);
        json_buf_raw(&o->serve, "}");
        free(request);
        return;
    }
    if (strcmp(kind, "address")) return;
    next = location_attack_address(o->address, src, read);
    free(o->address);
    o->address = next;
}

/* One post step: HTML §9.3.3 "Posting messages" from the attacker window on `route`, after `after` of the
   person's acts. */
static void attack_post(void *ud, int after, const char *route, const char *origin, const char *owned,
                        const char *data)
{
    JsonBuf *b = ud;

    json_buf_raw(b, ",{");
    json_buf_key(b, "step"); json_buf_str(b, "post");
    json_buf_raw(b, ","); json_buf_key(b, "route"); json_buf_str(b, route);
    if (origin) {
        json_buf_raw(b, ","); json_buf_key(b, "origin"); json_buf_raw(b, origin);
        json_buf_raw(b, ","); json_buf_key(b, "originOwned"); json_buf_str(b, owned);
    }
    if (data) { json_buf_raw(b, ","); json_buf_key(b, "data"); json_buf_raw(b, data); }
    json_buf_raw(b, ","); json_buf_key(b, "after"); json_buf_printf(b, "%d", after);
    json_buf_raw(b, "}");
}

char *attack_json(JSContext *ctx, const Flow *f)
{
    JsonBuf b = { 0 };
    /* The navigation's address, not the document's current one: the attacker opens what the victim's navigation
       answered, and a page that rewrote its URL before the fire rewrote it after that open. */
    AttackOpen o = { reclaim_strdup(document_creation_url(ctx)), NULL, NULL, { 0 } };
    char *out;

    CHECK(o.address != NULL, "attack: OOM composing a PoC's address");
    DCHECK(concolic_candidate_delivered(), "an attack was composed for a world whose candidate has not delivered");
    DCHECK(f == flow_running(), "an attack was composed from a flow that is not the world switched in");
    concolic_delivered_each(attack_place, &o);
    json_buf_raw(&b, "[{");
    json_buf_key(&b, "step"); json_buf_str(&b, "open");
    json_buf_raw(&b, ","); json_buf_key(&b, "address"); json_buf_str(&b, o.address);
    if (o.name) { json_buf_raw(&b, ","); json_buf_key(&b, "name"); json_buf_str(&b, o.name); }
    if (o.referrer) { json_buf_raw(&b, ","); json_buf_key(&b, "referrer"); json_buf_str(&b, o.referrer); }
    json_buf_raw(&b, "}");
    json_buf_splice(&b, &o.serve);
    act_list_each_post(f, attack_post, &b);
    json_buf_raw(&b, "]");
    free(o.address);
    free(o.name);
    free(o.referrer);
    out = json_buf_take(&b);
    CHECK(out != NULL, "attack: OOM composing a PoC's attack");
    return out;
}
