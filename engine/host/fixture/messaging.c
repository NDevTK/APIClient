#include "test_forced_rows.h"
#include "test_forced_host.h"

/* The cross-origin peer post: the host raises the latch when the page asks `/api/xdready`, after its handlers are listening,
   and routes the post once. The peer is cross-origin and is not the origin either handler gates on, so the
   stamped origin is the example and both arms of each `event.origin ===` fork; the pinned arms are what the rows
   read. */
static char g_xd_dsrc[TF_DELIVERY_SRC_CAP], g_xd_osrc[TF_DELIVERY_SRC_CAP];
static int g_xd_ready, g_xd_routed;

static void messaging_asked(const TfAsk *a) {
    if (!strcmp(a->abs, "https://x.test/api/xdready")) g_xd_ready = 1;
}

/* At each consultation; the post is routed once the page asked /api/xdready. */
static void messaging_consult(JSContext *ctx) {
    if (g_xd_ready && !g_xd_routed) {
        g_xd_routed = 1;
        fixture_post_from_peer(ctx, "xpeer", "<b>xdpost</b>", "https://peer.example", g_xd_dsrc, g_xd_osrc, 0);
    }
}

static void probes_messaging(const char *js, Probe *tab, int *n) {
    const char *sc_msg_ran_why = NULL;
 int sc_msg_ran = 1;
    fold_row(&sc_msg_ran, &sc_msg_ran_why, param_value_is(js, "/api/scmsg", "v", "scENTER"),
             "NOT REACHED: there is no /api/scmsg record, so §9.3.3 step 8's delivery task never ran its "
             "handler's FIRST and unconditional emission. That is the SCHEDULE and not the serializer — the "
             "row gated on this one is unaskable until it answers");
    const char *sc_msg_fork_why = NULL;
 int sc_msg_fork = 1;
    fold_row(&sc_msg_fork, &sc_msg_fork_why,
             param_value_is(js, "/api/scfork", "w", "scADMIN") &&
             param_value_is(js, "/api/scfork", "w", "scPUBLIC"),
             "the handler ran and only ONE arm of `e.data === 'adminpanel'` is in this document: the posted "
             "`location.hash` arrived as its EXAMPLE and not as the triple, so the comparison was DECIDED "
             "where a concolic forks. The record's `symbols` is what carries the triple across the turn "
             "boundary — a live JSValue crosses neither a park, a session nor an instance — so a single arm "
             "says either that the array was not written, or that it was dropped between the enqueue and the "
             "delivery (PQ_SYMBOLS in core/frame/window_message.c is the one slot that carries it)");
    /* An exact origin check in front of a sink: the routed peer post takes each handler's pinned arm, and the
       markup sink behind `https://a.example` must report a parked search whose sender demand is that origin. */
    const char *xd_pin_a_why = NULL;
 int xd_pin_a = 1;
    fold_row(&xd_pin_a, &xd_pin_a_why, param_value_is(js, "/api/xdgate", "v", "xdA"),
             "NOT REACHED: the `https://a.example` arm never ran, so the routed peer post was not delivered or "
             "its origin arrived concrete and decided the check");
    const char *xd_pin_b_why = NULL;
 int xd_pin_b = 1;
    fold_row(&xd_pin_b, &xd_pin_b_why, param_value_is(js, "/api/xdgate", "v", "xdB"),
             "NOT REACHED: the `https://b.example` arm never ran, so the negative row beside it is unarmed");
    const char *xd_sender_why = NULL;
 int xd_sender = 1;
    {
        char need[160];

        /* In any place of the list: a path an earlier delivery's handlers ran on carries that delivery's pins too. */
        snprintf(need, sizeof need, "{\"principal\":\"%s\",\"equals\":\"https://a.example\"",
                 g_xd_osrc);
        fold_row(&xd_sender, &xd_sender_why,
                 *g_xd_dsrc && s_field(js, "innerHTML", g_xd_dsrc, "\"search\":\"parked\""),
                 "the pinned arm ran and the markup sink behind it has no parked search under this delivery's "
                 "data source: a finding behind an exact origin check was dropped rather than parked on a sender");
        fold_row(&xd_sender, &xd_sender_why, *g_xd_dsrc && s_field(js, "innerHTML", g_xd_dsrc, need),
                 "the parked search does not name `https://a.example` as the sender it waits on, through this "
                 "delivery's origin source, so a gadget search has no origin to look for");
    }
    const char *xd_nosink_why = NULL;
 int xd_nosink = 1;
    {
        char never[160];

        snprintf(never, sizeof never, "{\"principal\":\"%s\",\"equals\":\"https://b.example\"", g_xd_osrc);
        fold_row(&xd_nosink, &xd_nosink_why, !*g_xd_dsrc || !s_field(js, "innerHTML", g_xd_dsrc, never),
                 "the parked search names `https://b.example` as this delivery's sender, whose handler reaches no sink: a "
                 "pin is recorded as a demand only where an attacker value arrives at a sink");
    }
    const char *bc_msg_ran_why = NULL;
 int bc_msg_ran = 1;
    fold_row(&bc_msg_ran, &bc_msg_ran_why, param_value_is(js, "/api/bcmsg", "v", "bcENTER"),
             "NOT REACHED: there is no /api/bcmsg record, so §9.5 postMessage step 9's delivery task never ran "
             "its handler's FIRST and unconditional emission. Three things ahead of the serializer answer for "
             "that and the row below cannot tell them apart, which is why it is gated on this one: the two "
             "channels were never constructed, the registry never matched them by name, or the task was "
             "queued and the destination's closed flag was up when it ran");
    const char *bc_msg_fork_why = NULL;
 int bc_msg_fork = 1;
    fold_row(&bc_msg_fork, &bc_msg_fork_why,
             param_value_is(js, "/api/bcfork", "w", "bcADMIN") &&
             param_value_is(js, "/api/bcfork", "w", "bcPUBLIC"),
             "the handler ran and only ONE arm of `e.data === 'adminpanel'` is in this document: the posted "
             "`location.hash` arrived as its EXAMPLE and not as the triple, so the comparison was DECIDED "
             "where a concolic forks. §9.5's post carries the triples on its delivery task beside the bytes "
             "(index 2 of the task's arguments, written by js_chan_post and read at BD_DESERIALIZE), so a "
             "single arm says either that the record was serialized through the entry that has no `symbols` "
             "field — in which case the write hook would have ABORTED rather than delivered one arm, and this "
             "row would be unreachable along with every other — or that the array was dropped between the "
             "enqueue and the delivery. Compare with `sc-msg-fork`: the two reading differently localises the "
             "defect to §9.5's own carrier rather than to the serializer both posts share");
    const Probe rows[] = {
        { "sc-msg-ran", sc_msg_ran, "/api/scmsg", SESS_EXPLORE, sc_msg_ran_why },
        { "sc-msg-fork", sc_msg_fork, "/api/scfork", SESS_EXPLORE, sc_msg_fork_why, .gate = "sc-msg-ran" },
        { "xd-pin-a", xd_pin_a, "/api/xdgate", SESS_EXPLORE, xd_pin_a_why },
        { "xd-pin-b", xd_pin_b, "/api/xdgate", SESS_EXPLORE, xd_pin_b_why },
        { "xd-sender", xd_sender, "_xdSinkEl.innerHTML", SESS_EXPLORE, xd_sender_why, .gate = "xd-pin-a" },
        { "xd-nosink", xd_nosink, "_xdSinkEl", SESS_EXPLORE, xd_nosink_why, .reach = "xd-pin-b" },
        { "bc-msg-ran", bc_msg_ran, "/api/bcmsg", SESS_EXPLORE, bc_msg_ran_why },
        { "bc-msg-fork", bc_msg_fork, "/api/bcfork", SESS_EXPLORE, bc_msg_fork_why, .gate = "bc-msg-ran" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_messaging);
TF_HOST(messaging, .docs = TF_HOST_DOCS("messaging"), .asked = messaging_asked, .consult = messaging_consult);
