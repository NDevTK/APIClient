/* MessagePort AND MessageChannel — HTML §9.4.4 "Message ports" and §9.4.2 "Message channels".
 *
 * WHAT A PORT IS. Two ports are ENTANGLED: what you post into one is delivered at the other. That is the whole
 * of the interface, and it is the local half of every cross-document channel — an iframe or a popup is a second
 * document and therefore, under this engine's one-WASM-instance-per-document rule, a second agent; a port pair
 * is what a message crosses. Building the same-agent pair first is not a step toward the cross-agent one, it IS
 * the cross-agent one minus the transport: the queue, the enabling, the serialization and the delivery event
 * are identical, and what changes is where the second port lives.
 *
 * A MESSAGE IS SERIALIZED AT THE POST AND DESERIALIZED AT THE DELIVERY, which is why structured_clone.h has two
 * operations rather than one. The DataCloneError for an unclonable message is thrown at `postMessage` — the
 * caller sees it where it wrote its try/catch — while the copy the receiver gets is built in the delivery task.
 * A port that handed the same object reference across would not be a port; it would be a shared variable, and
 * the standard's own example of why is a page mutating the object after posting it.
 *
 * THE PORT MESSAGE QUEUE IS A TASK SOURCE, and it starts DISABLED. Nothing is delivered until `start()` runs or
 * an `onmessage` handler is set — that setter enabling the queue is a real HTML rule, not a convenience, and a
 * page that only calls addEventListener('message') and never start() receives nothing. Everything already
 * queued is delivered when the queue is enabled, in order.
 *
 * A PORT CROSSES A PORT. §9.4.4's transfer steps and transfer-receiving steps are below: `postMessage(m,
 * [port])` MOVES that port's queue and its entanglement onto a new object at the other end and detaches the
 * one that was sent, which is what fills the delivered event's `ports`. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/structured_clone.h"
#include "core/dom/document.h"   /* document_global_not_fully_active: HTML §8.1.7.1's runnable task */
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/events/message_event.h"
#include "core/events/message_port.h"
#include "solver/c_alloc.h"
#include "solver/concolic.h"
#include "solver/cow.h"
#include "solver/engine.h"   /* engine_record_head, engine_notice_clock, engine_host_notify: the routed record */
#include "solver/flow.h"   /* flow_running: the world a cross-instance message carries */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

typedef struct {
    JSValue entangled;   /* §9.4.4's entangled port, or JS_UNDEFINED once closed (owned) */
    /* §9.4.4's PORT MESSAGE QUEUE: an Array of ArrayBuffers, each one message as StructuredSerialize left it,
       and `head` how many have been taken. §4.2's stream queue is the same shape for the same reasons, and the
       reasons are why this is NOT the malloc'd linked list it started as:
         - A QUEUED MESSAGE IS FRONTIER DATA. It is immutable, it belongs to the flow that will read it, and it
           has to survive being parked to disk and resumed in another session. A malloc'd node can do none of
           that; a JS value is exactly what the snapshot machinery already carries.
         - IT HAS TO TIME-TRAVEL, and an Array does that for free — its mutations are property writes the COW
           delta already captures, so one forked arm's post is invisible to its sibling. The record's own head
           index rides the record capture. A raw `head`/`tail` pointer pair captured as bytes reverted the
           POINTERS on a context switch and left the NODES reachable from nothing: every message a flow queued
           was leaked when its delta was freed, and being C memory rather than GC objects, the runtime's own
           leak walk could not see it.
         - The collector owns the bytes, so there is no second ownership contract to get wrong. */
    JSValue queue;
    uint32_t head;
    /* HTML §9.4.4 Message ports' RELEVANT REALM — the realm this port was created in (§9.4.2's constructor
       steps are "Set this's port 1 to a new MessagePort in this's relevant realm"). The delivery task's step
       7.3 is "Let targetRealm be finalTargetPort's relevant realm", and finalTargetPort is NOT a synonym for
       the port posted to — step 7.1 defines it as "the MessagePort in whose port message queue the task now
       finds itself", which step's own note says "can be different from targetPort, if targetPort itself was
       transferred and thus all its tasks moved along with it". That is why the realm is read off the port the
       task arrives at rather than remembered at the post, and this file has transfer steps, so the difference
       is reachable here. The delivery task's callee is ONE function object for the agent, so the ctx it runs
       under is whichever realm minted that callee and never the port's. A port handed to a child document
       delivered every message as an event belonging to the parent.
       Not a counted reference: `global` below holds it up. */
    JSContext *realm;
    /* The port's relevant global object (owned), which is what makes `realm` safe: a port outlives its Document
       whenever another document holds it, and the global's C function members each hold a counted reference to
       the realm, so a live global is a live realm. A JSValue edge rather than a JS_DupContext, so the collector
       can still break the cycle through the realm's own list of entangled ports. A creation fact. */
    JSValue global;
    /* §9.4.4's message event target: where the delivery fires `message`, JS_UNDEFINED for the port itself. A
       Worker's outside port fires at the Worker and its inside port at the worker global scope (HTML §10.2.4
       Processing model, run a worker). Owned. */
    JSValue target;
    /* §9.4.4's entanglement with a port another instance holds: [pair, document] (owned), the pair name the
       trusted zone routes the channel by and the document whose instance held the other end when it crossed,
       or JS_UNDEFINED. A port is entangled through `entangled` or through this, never both. */
    JSValue remote;
    uint8_t enabled;     /* §9.4.4: the queue starts DISABLED */
    uint8_t detached;    /* §9.4.4's [[Detached]], set by close() and by the transfer steps */
    uint8_t transferred; /* the transfer steps ran on this port: its queue and entanglement move with the holder */
    uint8_t listed;      /* the port is on its realm's list of entangled ports (port_list_sync) */
} PortData;

static JSClassID g_port_class;
/* §9.4.2's MessageChannel HOLDS ITS TWO PORTS, which is the whole of its state: the constructor's steps are
   "Set this's port 1 to a new MessagePort", the same for port 2, and entangle them, and the `port1` getter
   steps are "return this's port 1". They are INTERNAL SLOTS, so they live in the class's record.
   THIS CLASS HELD NO RECORD AT ALL, on the reasoning that a channel is only its two ports — and the pair IS
   the state, so with nowhere to keep it the ports could only be own DATA properties of the channel, which is
   Web IDL §3.7.6 wrong twice over: an attribute is an ACCESSOR, and a regular attribute of an interface that
   is not [Global] lives on the INTERFACE PROTOTYPE OBJECT rather than on the instance.
   Both are page-observable, and the enumerability is the one to state carefully: at flags 0 the own property
   was NOT enumerable, and `Object.keys(new MessageChannel())` is `[]` in a browser too — because the members
   are on the PROTOTYPE, not because they are hidden. What differs is `for (const k in chan)`, which walks the
   chain and yields `port1` and `port2` in a browser and nothing here, and
   `Object.getOwnPropertyDescriptor(MessageChannel.prototype, "port1")`, which is a getter in a browser and
   was `undefined` here.
   THE RECORD IS WRITTEN ONCE, BY THE CONSTRUCTING FLOW, AND NEVER AGAIN — both members are readonly and there
   is no setter — so it needs no COW capture: the delta captures state a flow WRITES, and the object is
   flow-local at the one moment its ports are stored. */
typedef struct { JSValue port1, port2; } ChanData;

static JSClassID g_chan_class;
static JSRuntime *g_mp_rt;
static int       g_chan_ctor_stepid = -1;
static int       g_id_post = -1, g_id_start = -1, g_id_close = -1;   /* the AGENT's pool entries */
static int       g_deliver_stepid = -1;         /* §9.4.4's delivery task, as a machine */
static JSValue   g_deliver_fn = JS_UNDEFINED;   /* the queued delivery task's callee */
/* The ports of this agent entangled across instances, by pair name, and the messages a pair's end received
   before the receiving timeline's transfer-receiving steps made its port: two null-prototype objects built at
   init, so each flow's writes to them are its own (the COW delta captures them as any heap write) and a pair
   names a port only in the timelines that hold it. The table's reference is the strong one §9.4.6 Ports and
   garbage collection asks for an entangled port. A pair §9.4.4's disentangle steps ended in this timeline names
   JS_NULL: a message routed on it before the other end heard the disentangle has no port to reach. */
static JSValue   g_remote_ports = JS_UNDEFINED, g_remote_pending = JS_UNDEFINED;

/* THE RECORD TIME-TRAVELS. `enabled` and the queue head are state a flow writes where no property hook can see
   — a forked arm that called start() would have enabled the queue for its sibling, and an arm that received a
   message would have consumed it for every other. A write takes the record through port_of_for_write, which
   captures it first; a read captures nothing. The offset list is the same list the finalizer frees. */
#define MP_OFF(f) (uint16_t)offsetof(PortData, f)
static const uint16_t PORT_VALS[] = { MP_OFF(entangled), MP_OFF(queue), MP_OFF(target), MP_OFF(remote),
                                      MP_OFF(global) };
static const CowRecord PORT_REC = { sizeof(PortData), PORT_VALS, 5 };

/* WRITE ONE OF THE TWO, and never `JS_FreeValue(ctx, d->f); d->f = <build one>;` — see cow.h for the order and
   the defect. Both slots make the release side of it real: giving back `queue` releases every message still on
   it and giving back `entangled` may drop the last reference to the peer port, and a host finalizer reached
   either way is the page's platform code, which may allocate — and an allocation IS a collection (js_trigger_gc
   has exactly one caller, JS_NewObjectFromShape), which re-enters this record through port_gc_mark.
   The record and its layout are bound HERE rather than at each call, so no site can pass a slot from one record
   with the layout of another. port_new's mint does not come here, and that is the one honest exception: before
   JS_SetOpaque the record is unreachable by the collector and its calloc'd slots hold no value to release.
   A MOVE-OUT does not come here either, and it is not the same operation: §9.4.4's disentangle hands the slot's
   reference to the step state and clears the slot, so there is no release at all and no instant at which the
   slot names storage that has been given back. */
/* THE ADDRESS PASSES THROUGH: the asserts inside are about the SLOT, so they must name the WRITE and not this
   line — see cow.h's THE SITE TRAVELS WITH THE OPERATION. */
static void mp_set_at(JSContext *ctx, JSValueConst owner, PortData *d, JSValue *slot, JSValue v,
                      const char *file, int line)
{
    cow_record_set_at(ctx, owner, d, &PORT_REC, slot, v, file, line);
}
static PortData *port_of_for_write(JSValueConst v);
/* The write accessor and the write in one expansion, so a slot is never written through a record nobody captured. */
#define mp_set(ctx_, owner_, field_, v_)                                                                   \
    do {                                                                                                   \
        PortData *mp_set_d_ = port_of_for_write(owner_);                                                   \
                                                                                                           \
        DCHECK(mp_set_d_ != NULL, "a MessagePort record was written through something that is not a port"); \
        mp_set_at((ctx_), (owner_), mp_set_d_, &mp_set_d_->field_, (v_), __FILE__, __LINE__);              \
    } while (0)

/* HOW MANY MESSAGES THE QUEUE HOLDS, building the Array on first use. Lazy because most ports never receive
   one and an Array per port is not free; the record's slot is JS_UNDEFINED until then. Returns 0 with an
   exception live. */
static const PortData *port_of(JSValueConst v);
static int port_queue_len(JSContext *ctx, JSValueConst port, uint32_t *pn)
{
    const PortData *d = port_of(port);
    JSValue len;
    if (JS_IsUndefined(d->queue)) {
        JSValue q = JS_NewArray(ctx);
        /* BUILT INTO A LOCAL AND THEN PUBLISHED, so the exception marker never reaches the record's slot at all
           — port_gc_mark walks that slot, and a marker there is a value the walk has no answer for. */
        if (JS_IsException(q)) return 0;
        mp_set(ctx, port, queue, q);
    }
    len = JS_GetPropertyStr(ctx, d->queue, "length");
    if (JS_IsException(len)) return 0;
    *pn = 0;
    if (JS_ToUint32(ctx, pn, len) < 0) { JS_FreeValue(ctx, len); return 0; }
    JS_FreeValue(ctx, len);
    return 1;
}

static const PortData *port_of(JSValueConst v)
{
    const PortData *p = JS_GetOpaque(v, g_port_class);
    return p;
}

/* The write accessor: captures the record into the running flow's head before answering it mutable. */
static PortData *port_of_for_write(JSValueConst v)
{
    PortData *p = JS_GetOpaque(v, g_port_class);
    if (p) cow_capture_host_record(v, p, &PORT_REC);
    return p;
}

bool message_port_is(JSValueConst v)
{
    return g_port_class != 0 && JS_GetOpaque(v, g_port_class) != NULL;
}

/* Each realm's entangled ports, held as a JS Array in a per-realm slot. HTML §9.4.6 "Ports and garbage
 * collection": "When a MessagePort object o is entangled, user agents must either act as if o's entangled
 * MessagePort object has a strong reference to o, or as if o's relevant global object has a strong reference
 * to o." This list is the second arm, kept beside the first so the destruction of a Document can find its
 * ports (message_port_document_destroyed). A port is on it exactly while it is entangled, locally or through a
 * pair another instance holds; port_list_sync is the one writer, run after every entanglement write.
 * An Array rather than a C table because membership is per flow: the COW delta captures its element writes,
 * so a sibling arm's port is never on this timeline's list. */
static JSClassID g_entangled_slot = JS_INVALID_CLASS_ID;

static JSValue port_realm_list(JSContext *realm)
{
    JSValue l = realm_value_get(realm, g_entangled_slot);

    DCHECK(JS_IsArray(l), "a realm has no list of entangled MessagePorts — message_port_install_realm builds one");
    return l;
}

static uint32_t port_list_len(JSContext *ctx, JSValueConst l)
{
    JSValue lv = JS_GetPropertyStr(ctx, l, "length");
    uint32_t n = 0;

    CHECK(JS_ToUint32(ctx, &n, lv) == 0, "message port: a realm's port list has no length");
    JS_FreeValue(ctx, lv);
    return n;
}

/* Puts `port` on its realm's list or takes it off, to match whether it is entangled now. Removal moves the
   last element into the hole, so the list stays dense and its order means nothing. */
static void port_list_sync(JSContext *ctx, JSValueConst port)
{
    const PortData *d = port_of(port);
    bool entangled = !JS_IsUndefined(d->entangled) || !JS_IsUndefined(d->remote);
    JSValue l;
    uint32_t n, i;

    if (entangled == (d->listed != 0)) return;
    port_of_for_write(port)->listed = entangled;
    l = port_realm_list(d->realm);
    n = port_list_len(ctx, l);
    if (entangled) {
        JS_DefinePropertyValueUint32(ctx, l, n, JS_DupValue(ctx, port), JS_PROP_C_W_E);
    } else {
        for (i = 0; i < n; i++) {
            JSValue e = JS_GetPropertyUint32(ctx, l, i);
            bool hit = JS_VALUE_GET_PTR(e) == JS_VALUE_GET_PTR(port);

            JS_FreeValue(ctx, e);
            if (hit) break;
        }
        DCHECK(i < n, "a MessagePort marked as listed is not on its realm's list of entangled ports");
        if (i + 1 < n) JS_DefinePropertyValueUint32(ctx, l, i, JS_GetPropertyUint32(ctx, l, n - 1), JS_PROP_C_W_E);
        CHECK(JS_SetPropertyStr(ctx, l, "length", JS_NewUint32(ctx, n - 1)) >= 0,
              "message port: a realm's port list could not be shortened");
    }
    JS_FreeValue(ctx, l);
}

/* The two entanglement writes, each followed by the list's. */
static void port_set_entangled(JSContext *ctx, JSValueConst port, JSValue other)
{
    mp_set(ctx, port, entangled, other);
    port_list_sync(ctx, port);
}

static void port_set_remote(JSContext *ctx, JSValueConst port, JSValue desc)
{
    mp_set(ctx, port, remote, desc);
    port_list_sync(ctx, port);
}

/* THE FOUR COLLECTOR ENTRIES BELOW REACH THEIR RECORD FROM THE OBJECT AND READ NO STATIC OF THIS FILE — see
   core/agent_state.h on what a release owes a finalizer. message_port_free is a row on core/platform.h's
   release column and gives g_port_class and g_chan_class back to 0, and platform_agent_free runs BEFORE the
   collection that finalizes the page's object graph, so every one of these four ran with both ids already
   zero for a page that still held a port. JS_GetOpaque(val, 0) answers NULL for such an object, and the two
   halves fail differently: the finalizers would leak the record and never subtract its references, while the
   MARKS are worse — an unmarked child keeps the internal reference gc_decref exists to subtract, so gc_scan
   reads it as rooted from outside the heap and it is never collected at all. JS_GetAnyOpaque asks the OBJECT,
   which is the question the collector already answered by dispatching here: each of these two classes names
   its own pair of entries, so the id is a fact none of them has to look up and none of them may. */
static void port_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    PortData *d = JS_GetAnyOpaque(val, &id);

    (void)id;
    /* NOT `if (!d) return;`. port_new attaches the record with nothing between JS_NewObjectProtoClass and
       JS_SetOpaque that allocates on the JS heap or returns, so a MessagePort with no record has never
       existed and a NULL here is an object of this class built somewhere that is not this file. */
    DCHECK(d != NULL, "a MessagePort was finalized with no record — port_new attaches one before the object "
                      "can reach a collection or an entanglement");
    JS_FreeValueRT(rt, d->entangled);
    JS_FreeValueRT(rt, d->queue);
    JS_FreeValueRT(rt, d->target);
    JS_FreeValueRT(rt, d->remote);
    JS_FreeValueRT(rt, d->global);
    c_free_record(d);
}

/* §9.4.2's two slots are OWNED by the channel, so they are released with it and marked while it lives — the
   ports outlive the channel in every page that keeps one, and a mark that missed them would collect a port a
   page still holds through `chan.port1`. */
static void chan_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    ChanData *d = JS_GetAnyOpaque(val, &id);

    (void)id;
    DCHECK(d != NULL, "a MessageChannel was finalized with no record — §9.4.2's constructor attaches one, with "
                      "both slots undefined, BEFORE it mints the pair that fills them");
    JS_FreeValueRT(rt, d->port1);
    JS_FreeValueRT(rt, d->port2);
    free(d);
}

static void chan_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    ChanData *d = JS_GetAnyOpaque(val, &id);

    (void)id;
    /* Reachable only if the record could be attached late — §9.4.2's constructor mints two MessagePorts, and
       minting a JS object is where a collection can begin. It attaches the record first for exactly that
       reason, so this holds and the mark below always has two slots to read. */
    DCHECK(d != NULL, "a MessageChannel was marked with no record — §9.4.2's constructor attaches one before "
                      "it mints the ports, which is the step that can start a collection");
    JS_MarkValue(rt, d->port1, mark_func);
    JS_MarkValue(rt, d->port2, mark_func);
}

static void port_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    const PortData *d = JS_GetAnyOpaque(val, &id);

    (void)id;
    DCHECK(d != NULL, "a MessagePort was marked with no record — port_new attaches one before the object can "
                      "reach a collection");
    /* THE PAIR IS A CYCLE: each port holds the other. Without this, an entangled pair is unreachable to the
       collector and every MessageChannel a page makes is a leak the runtime's own walk reports. */
    JS_MarkValue(rt, d->entangled, mark_func);
    JS_MarkValue(rt, d->queue, mark_func);
    JS_MarkValue(rt, d->target, mark_func);
    JS_MarkValue(rt, d->remote, mark_func);
    JS_MarkValue(rt, d->global, mark_func);
}

/* HTML §8.1.7.1 Definitions: "A task is runnable if its document is either null or fully active", and §9.4.4
   associates a port message queue's tasks with the port's relevant global object's associated Document when
   that global is a Window. This engine keeps no Document that stops being fully active and later becomes so
   again (no back/forward cache), so a delivery to such a port never runs: it is not queued, and one queued
   earlier ends without taking its message. A worker realm has no Document and answers runnable. */
static bool port_task_runnable(const PortData *d)
{
    return !document_global_not_fully_active(d->realm);
}

/* ---- delivery ----------------------------------------------------------------------------------------------
 *
 * §9.4.4's delivery task: deserialize, then fire `message` at the port. It is a TASK on the port message queue
 * — HTML's own words — so it is enqueued through the task half of the event loop and every microtask
 * outstanding runs before it, which is what a page observes when it posts and then awaits.
 *
 * THE FIRE IS INSIDE THE TASK, WHICH IS WHY THIS IS A STEP MACHINE. §9.4.4's message port post message steps
 * step 7 queues ONE task and its last step is "fire an event named message at messageEventTarget" — the same
 * task the deserialize happened in — so the dispatch is event_target_fire_run, the request reach into §2.9,
 * and not a second enqueue. Enqueued a second time, the listener ran behind every task already standing:
 * `port.postMessage(x); setTimeout(f, 0)` ran `f` FIRST, which is the reverse of the standard and of every
 * browser. A plain C callee had no other option, because a fire it cannot park on is a fire it must queue —
 * so the task's callee is a machine, exactly as §4.11.4's dialog toggle task is. */

#define PORT_DELIVER_STAGES(X) \
    X(PD_TAKE, "HTML §9.4.4 the message port post message steps step 7.1-7.6 (take the message off the port " \
               "message queue and StructuredDeserializeWithTransfer it into the port's relevant realm)") \
    X(PD_FIRE, "HTML §9.4.4 the message port post message steps step 7.7 (fire an event named message at the " \
               "message event target, using MessageEvent)")
enum { PORT_DELIVER_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const PORT_DELIVER_STEPS[] = { PORT_DELIVER_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;
    uint8_t     fphase;   /* the fire request's own phase */
    JSValue     ev;       /* the MessageEvent, minted at PD_TAKE and held across the suspension (owned) */
    EventFireCb cb;       /* the fire request's buffer — the type carries §2.9's argument count */
} PortDeliverTask;

static int js_port_deliver_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    PortDeliverTask *s = st;
    JSValueConst port = step_arg(&s->hdr, 0);
    const PortData *d = port_of(port);
    JSContext *rctx;
    int r;

    STEP_DISPATCH(PORT_DELIVER_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(PD_TAKE);
    {
        JSValue data, entry, buf, org, noid, ports = JS_UNDEFINED;
        StructuredWithTransfer swt;
        uint32_t n = 0;
        size_t blen = 0;
        int k;

        JS_FreeValue(ctx, cb_result);
        /* EVERY OWNED FIELD IS ON THE STATE BEFORE ANYTHING THAT CAN FAIL — the failure path tears this
           machine down through js_port_deliver_visit, which frees exactly what the state holds, and a zeroed
           block is not a block of JS_UNDEFINEDs. */
        s->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->fphase = 0;
        /* The port may have been closed, or its queue disabled again, between the enqueue and now — the task
           is in the queue and the state is the port's, so the state is what decides. */
        if (!d || !d->enabled || !port_task_runnable(d) || !port_queue_len(ctx, port, &n) || d->head >= n)
            return JS_STEP_DONE;
        entry = JS_GetPropertyUint32(ctx, d->queue, d->head);
        port_of_for_write(port)->head++;
        /* The Array's own elements, read with no page code in the way: this component built them and nothing
           else can reach them. The bytes are BORROWED for the deserialize — the buffer owns them. */
        buf = JS_GetPropertyUint32(ctx, entry, 0);
        swt.holders = JS_GetPropertyUint32(ctx, entry, 1);
        swt.symbols = JS_GetPropertyUint32(ctx, entry, 2);
        JS_FreeValue(ctx, entry);
        swt.data.buf = JS_GetArrayBuffer(ctx, &blen, buf);
        swt.data.len = blen;
        DCHECK(swt.data.buf != NULL, "a port's queue held something that is not the serialized message it stored");
        /* §9.4.4: THE DESERIALIZE AND THE EVENT BELONG TO THE PORT'S REALM, not to whichever realm minted the
           one delivery callee this agent has. */
        rctx = d->realm;
        DCHECK(rctx != NULL, "a port was delivered to without the realm it was created in");
        data = structured_deserialize_transfer(rctx, &swt, &ports);
        JS_FreeValue(ctx, buf);
        JS_FreeValue(ctx, swt.holders);
        JS_FreeValue(ctx, swt.symbols);
        /* §9.4.4 fires the event with NO `origin` — the port message queue's steps name `data` and `ports` and
           nothing else, so §9.1's member keeps the empty string its IDL gives it. It is spelled as a VALUE
           because that is what the mint takes, and it is minted ONCE for both arms below: the empty origin is
           the same fact whether the deserialize succeeded or not, and two mints would be two places to get it
           wrong. Not a default filling a hole — a positive statement that a port has no sending origin, which
           is the whole difference between §9.4.4's delivery and §9.3.3's. */
        org = JS_NewString(rctx, "");
        CHECK(!JS_IsException(org), "§9.4.4: a port delivery's empty origin could not be allocated");
        /* §9.1's `lastEventId`, and §9.4.4 gives a port delivery none — its steps name `data` and `ports`
           and nothing else, so the member keeps the empty string its IDL gives it. Minted separately from the
           empty `origin` above even though the two bytes are equal: they are different members of §9.1, and
           one local standing for both is the shape where a later diff that gives one of them a value silently
           gives it to the other. Stated at the call rather than defaulted inside the mint, for the reason the
           origin's own paragraph gives. */
        noid = JS_NewString(rctx, "");
        CHECK(!JS_IsException(noid), "§9.4.4: a port delivery's empty last event ID could not be allocated");
        if (JS_IsException(data)) {
            /* §9.4.4: a message that cannot be deserialized fires `messageerror` rather than `message`. This
               engine's deserializer only fails where its own writer and reader disagree, which crashes instead
               — so reaching here means the exception came from somewhere else and is the page's to see. */
            JS_FreeValue(rctx, JS_GetException(rctx));
            JS_FreeValue(rctx, ports);
            s->ev = message_event_new(rctx, "messageerror", JS_UNDEFINED, org, noid, JS_UNDEFINED,
                                      JS_UNDEFINED);
        } else {
            /* §9.4.4: `ports` is `newPorts` — the MessagePorts among the [[TransferredValues]] that ARRIVED
               with this message, in order. A transferred ArrayBuffer is in the same list and is not one. */
            JSValue new_ports = message_event_ports_of(rctx, ports);
            JS_FreeValue(rctx, ports);
            if (JS_IsException(new_ports)) { JS_FreeValue(rctx, org); JS_FreeValue(rctx, noid);
                                             JS_FreeValue(rctx, data); return JS_STEP_ABRUPT; }
            s->ev = message_event_new(rctx, "message", data, org, noid, JS_UNDEFINED, new_ports);
            JS_FreeValue(rctx, data);
            JS_FreeValue(rctx, new_ports);
        }
        JS_FreeValue(rctx, org);
        JS_FreeValue(rctx, noid);
        if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        STEP_GOTO(s->hdr.stage, PD_FIRE, &s->fphase, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(PD_FIRE);
    DCHECK(d != NULL, "§9.4.4's delivery resumed at its fire with no port record — the take stage is the only "
                      "way to this stage and it answers DONE for a port that has none");
    rctx = d->realm;
    DCHECK(JS_IsObject(s->ev), "§9.4.4's delivery resumed at its fire with no MessageEvent to dispatch");
    r = event_target_fire_run(rctx, &s->fphase, STEP_CB(s->cb), JS_IsUndefined(d->target) ? port : d->target,
                              s->ev, JS_UNDEFINED, cb_result, NULL, out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    JS_FreeValue(rctx, s->ev);
    s->ev = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static void js_port_deliver_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    PortDeliverTask *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static const JSTrampStepDef js_port_deliver_def = {
    sizeof(PortDeliverTask), js_port_deliver_step, NULL, 0,
    .visit = js_port_deliver_visit,
    .algorithm = "HTML §9.4.4 the port message queue delivery task",
    .steps = PORT_DELIVER_STEPS,
    .host_steps = 1   /* g_deliver_fn is only ever a queued task's callee */
};

/* Enqueue one delivery task for `port`. One task per message, so a queue enabled with three messages in it
   delivers three times and each is its own turn of the event loop, which is what the standard's "add a task"
   per message means. */
static void port_enqueue_delivery(JSContext *ctx, JSValueConst port)
{
    JSValueConst args[1];
    const PortData *d = port_of(port);

    args[0] = port;
    DCHECK(JS_IsFunction(ctx, g_deliver_fn), "a port delivery was queued before message_port_init built it");
    DCHECK(d != NULL && d->realm != NULL, "a delivery was queued for a port with no relevant realm");
    if (!port_task_runnable(d)) return;
    /* On the port's own relevant realm, so the task joins the queue of that realm's agent: a Worker's inside
       port is delivered on the worker's event loop, not on the poster's. */
    JS_EnqueueCallTask(d->realm, g_deliver_fn, 1, args, TASK_SOURCE_PORT_MESSAGE_QUEUE);
}

/* §9.4.4's "enable this's port message queue": everything already in it becomes a task, in order. */
static void port_enable(JSContext *ctx, JSValueConst port)
{
    const PortData *d = port_of(port);
    uint32_t n = 0, i;
    if (d->enabled) return;
    port_of_for_write(port)->enabled = 1;
    if (!port_queue_len(ctx, port, &n)) return;
    for (i = d->head; i < n; i++)
        port_enqueue_delivery(ctx, port);
}

/* ---- the members -------------------------------------------------------------------------------------------- */

/* §9.4.4 step 7 across instances: the task is added to the port message queue of a targetPort that another
 * instance holds, so the message crosses as the routed one-way record
 * `messageport.post\t<document>\t<world>\t<marks>\t<pair>\t<base64>`, its notice ending in the posting flow's
 * clock as windowproxy.post's does. The trusted zone routes it by its registry of which instance holds each end
 * of `pair` and stamps the sender's origin; the bytes are the examples, as a routed window message's are. */
static void port_send_remote(JSContext *ctx, const PortData *d, const StructuredWithTransfer *swt)
{
    JSValue pv = JS_GetPropertyUint32(ctx, d->remote, 0), dv = JS_GetPropertyUint32(ctx, d->remote, 1);
    const char *pair = JS_ToCString(ctx, pv), *doc = JS_ToCString(ctx, dv);
    StructuredData plain = { NULL, 0 };
    const uint8_t *bytes = swt->data.buf;
    size_t blen = swt->data.len, n, cap;
    char *head, *b64, *notice, clock[ENGINE_CLOCK_TOKEN_CAP];
    Flow *f = flow_running();

    CHECK(pair != NULL && doc != NULL, "message port: OOM reading a port's remote end");
    CHECK(f != NULL, "a port message crossed an instance outside a flow, so it has no world to carry");
    if (structured_transfer_len(ctx, swt->holders) > 0) {
        DFAIL("HTML §9.4.4 message port post message steps step 5: a message posted to a port another instance "
              "holds transfers objects. Build the holders' wire forms on this record as windowproxy.post has them");
        goto out;
    }
    if (structured_transfer_len(ctx, swt->symbols) > 0) {
        CHECK(structured_examples_serialize(ctx, swt, &plain) == 0,
              "message port: a posted message's examples could not be serialized again");
        bytes = plain.buf;
        blen = plain.len;
    }
    head = engine_record_head("messageport.post", doc, f);
    cap = JS_Base64EncodedSize(blen) + 1;
    b64 = lexbor_malloc(cap);
    CHECK(b64 != NULL, "message port: OOM encoding a cross-instance port message");
    n = JS_Base64Encode(b64, cap, bytes, blen);
    b64[n] = 0;
    engine_notice_clock(clock);
    cap = strlen(head) + strlen(pair) + n + sizeof clock + 4;
    notice = lexbor_malloc(cap);
    CHECK(notice != NULL, "message port: OOM building a cross-instance port message");
    snprintf(notice, cap, "%s\t%s\t%s\t%s", head, pair, b64, clock);
    engine_routed_notify(ctx, notice);
    free(notice);
    free(b64);
    free(head);
out:
    if (plain.buf) structured_data_free(ctx, &plain);
    JS_FreeCString(ctx, pair);
    JS_FreeCString(ctx, doc);
    JS_FreeValue(ctx, pv);
    JS_FreeValue(ctx, dv);
}

/* §9.4.4's MESSAGE PORT POST MESSAGE STEPS, in the standard's order — and the order is the algorithm.
 *
 * targetPort IS READ AT STEP 1, before anything is transferred, because the transfer list may CONTAIN it: the
 * standard's step 4 calls that case `doomed`, transfers the port anyway and then delivers nothing, which is a
 * different thing from "there was no target". Reading `entangled` back after the transfer steps had already
 * disentangled it happened to answer the same way for the shapes tried so far, and would have stopped the
 * moment anything else moved that field — §scheduler's rule that an operation takes its inputs with it.
 *
 * ONE BODY FOR BOTH OVERLOADS, WHICH IS WHAT §9.4.4 ITSELF WRITES. The `(message, options)` entry's method
 * steps run the message port post message steps with `options`; the `(message, transfer)` entry's steps say
 * "Let options be «[ "transfer" → transfer ]»" and then run the SAME steps — so there is one algorithm and its
 * step 1 is `options["transfer"]`. The wrapping is all that differs, and it is three lines below. */
static JSValue js_port_post(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const PortData *d = port_of(this_val), *t;
    JSValueConst second = argc > 1 ? argv[1] : JS_UNDEFINED;
    StructuredWithTransfer swt;
    JSValue transfer, target;
    uint32_t n, i;
    bool doomed = false;

    (void)magic;
    if (!d)
        return JS_ThrowTypeError(ctx, "not a MessagePort");
    /* §9.4.4 STEP 1 of `postMessage`: targetPort is the port this one is entangled with, TAKEN NOW. */
    target = JS_DupValue(ctx, d->entangled);

    /* THE OVERLOAD, READ BACK OFF THE CONVERTED VALUE — never duck-typed off the page's. This body used to
       perform §3.6's whole resolution itself: `JS_IsArray(opts)` on the page's own object (which is not the
       algorithm's test — §3.6 step 12 asks `? GetMethod(V, %Symbol.iterator%)`, so every non-Array iterable
       took the dictionary arm and had `transfer` read off it), then a `length`-and-indices walk that is the
       array-like algorithm rather than §3.2.21's iterator protocol, run from an activation with no flow base
       under the page's getters. IDL_SEQUENCE_OBJECT_OR_DICT performs it on the tramp now, so what arrives here
       is one of exactly two ENGINE-BUILT values: §3.2.21's materialized Array, or the converted
       StructuredSerializeOptions. Asking which is reading an arm off a value this engine made.
       It is materialized once for the reason it always was: the three questions below and §2.7.8's two loops
       are five walks of one list, and a page-supplied one can answer each of them differently.
       AND UNKNOWN EXTERNAL INPUT DOES NOT CROSS THIS POSITION, WHICH IS WHY THERE IS NO THIRD STATE TO READ
       BACK AND NO CRASH HERE SAYING SO. Step 4 removes neither entry, so the whole decision is step 12's
       clause chain reading the VALUE, and over an unknown THREE of its clauses stay feasible: step 12.10
       takes the `sequence<object>` entry for an Object whose `Let method be ? GetMethod(V,
       %Symbol.iterator%)` is not undefined, step 12.11 takes `StructuredSerializeOptions` for any other
       Object, and step 12.20's "Otherwise: throw a TypeError" is where an unknown standing for a string or a
       number lands — `port.postMessage(m, "x")` throws where the same call on a Window names a target origin.
       IDL_SEQUENCE_OBJECT_OR_DICT answers idl_concolic_rule IDL_CONCOLIC_FORKS and forks over exactly those
       three at its own resolution site (core/idl_args.c), with the dictionary as outcome 0 — so the ordinary
       completion reaches this body holding what it always did, the TypeError world is the page's own
       throw, and the sequence world is §3.2.21's list built over the unknown (idl_args.c's idl_seq_unknown).
       None of the three delivers a concolic here, and neither does the member road: a `transfer` member
       holding one is converted by the same sequence conversion. */
    DCHECK(JS_IsObject(second),
           "postMessage's second argument reached the body as neither a materialized sequence nor a "
           "dictionary — IDL_SEQUENCE_OBJECT_OR_DICT resolves to exactly those two, and an OMITTED one is the "
           "`optional StructuredSerializeOptions options = {}` dictionary rather than an absent argument");
    transfer = JS_IsArray(second) ? JS_DupValue(ctx, second)      /* «[ "transfer" → transfer ]» */
                                  : idl_dict_get(ctx, second, "transfer");
    if (JS_IsException(transfer)) { JS_FreeValue(ctx, target); return JS_EXCEPTION; }
    /* `sequence<object> transfer = []`: an options dictionary carrying no `transfer` member IS a transfer list
       of nothing. That is the IDL's own default and not a hole a reader fills — the absence is the positive
       statement — and js_structured_clone and js_window_post make the same sentence about the same member. */
    if (JS_IsUndefined(transfer)) {
        transfer = JS_NewArray(ctx);
        if (JS_IsException(transfer)) { JS_FreeValue(ctx, target); return JS_EXCEPTION; }
    }
    DCHECK(JS_IsArray(transfer), "postMessage's transfer list is not the materialized sequence — "
                                 "IDL_SEQUENCE_OBJECT is what §3.2.21 builds, and reading the page's object "
                                 "again here would run its iterator a second time");

    /* §9.4.4 STEPS 2-4. A transfer list naming THIS port is a DataCloneError; one naming the TARGET dooms the
       message. Both are here rather than in the transfer steps because only the post knows which ports it is
       between, and both precede any detaching — a page that catches the error still has a working port. */
    n = structured_transfer_len(ctx, transfer);
    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, transfer, i);
        bool self = JS_VALUE_GET_PTR(e) == JS_VALUE_GET_PTR(this_val);

        if (!JS_IsUndefined(target) && JS_VALUE_GET_PTR(e) == JS_VALUE_GET_PTR(target))
            doomed = true;
        JS_FreeValue(ctx, e);
        if (self) {
            JS_FreeValue(ctx, transfer);
            JS_FreeValue(ctx, target);
            return JS_ThrowDOMException(ctx, "DataCloneError",
                                        "a port cannot be transferred through itself");
        }
    }

    /* §9.4.4 STEP 5: SERIALIZE NOW, and run the transfer steps. The throw belongs to this call, not to the
       delivery task — a page's try/catch around postMessage is where the standard puts the DataCloneError. It
       happens even when there is no target, which is why it precedes the null check.
       `message` IS PRESENT, and this asserts it rather than defaulting it: `any message` is not optional, so
       §3.6 step 4 removes both entries at argcount 0 and step 5 throws before this body runs. The
       `argc > 0 ? … : JS_UNDEFINED` that stood here read as prudence and was a consumer-side default over a
       producer that cannot omit — the shape §Offensive-programming names, one call site at a time. */
    DCHECK(argc >= 1, "MessagePort.postMessage ran with no message — `any message` is a required argument, so "
                      "§3.6 step 5 is the declaration's and idl_optional_from names position 1 as the first "
                      "optional one");
    if (structured_serialize_transfer(ctx, argv[0], transfer, &swt) < 0) {
        JS_FreeValue(ctx, transfer);
        JS_FreeValue(ctx, target);
        return JS_EXCEPTION;
    }
    JS_FreeValue(ctx, transfer);

    /* §9.4.4 step 7's task belongs on the port message queue of a targetPort another instance holds. */
    if (JS_IsUndefined(target) && !JS_IsUndefined(d->remote)) {
        port_send_remote(ctx, d, &swt);
        structured_with_transfer_free(ctx, &swt);
        return JS_UNDEFINED;
    }

    /* §9.4.4 STEP 6: a port with nothing on the other end posts into nowhere, and neither does a doomed one —
       and neither is an error. The transfer has still HAPPENED in both cases: the standard detaches before it
       looks at the target, so a page that transfers into a closed port does not get its port back. */
    t = JS_IsUndefined(target) ? NULL : port_of(target);
    if (!t || doomed) {
        structured_with_transfer_free(ctx, &swt);
        JS_FreeValue(ctx, target);
        return JS_UNDEFINED;
    }

    {
        /* ONE QUEUE ENTRY IS THE MESSAGE AND ITS TRANSFER HOLDERS. The bytes become an ArrayBuffer the collector
           owns — see the queue's comment; NewArrayBufferCopy rather than adopting the block, because the block
           is js_malloc'd and an adopting ArrayBuffer frees with its own allocator. */
        JSValue buf = JS_NewArrayBufferCopy(ctx, swt.data.buf, swt.data.len);
        JSValue entry;
        uint32_t qn = 0;
        if (JS_IsException(buf)) { structured_with_transfer_free(ctx, &swt); JS_FreeValue(ctx, target); return JS_EXCEPTION; }
        entry = JS_NewArray(ctx);
        if (JS_IsException(entry)) {
            JS_FreeValue(ctx, buf);
            structured_with_transfer_free(ctx, &swt);
            JS_FreeValue(ctx, target);
            return JS_EXCEPTION;
        }
        JS_DefinePropertyValueUint32(ctx, entry, 0, buf, JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, entry, 1, JS_DupValue(ctx, swt.holders), JS_PROP_C_W_E);
        /* INDEX 2 IS THE TRIPLES, and a position is a fact here because this set is this component's own and
           fixed at its definition: these three writes and the three reads in PD_TAKE are the only spellers.
           Carrying it is what keeps a concolic posted through a port a concolic -- dropping it would deliver
           the example alone, and the receiver would DECIDE a branch the sender forked. */
        JS_DefinePropertyValueUint32(ctx, entry, 2, JS_DupValue(ctx, swt.symbols), JS_PROP_C_W_E);
        structured_with_transfer_free(ctx, &swt);
        if (!port_queue_len(ctx, target, &qn)) { JS_FreeValue(ctx, entry); JS_FreeValue(ctx, target); return JS_EXCEPTION; }
        JS_DefinePropertyValueUint32(ctx, t->queue, qn, entry, JS_PROP_C_W_E);
    }
    if (t->enabled)
        port_enqueue_delivery(ctx, target);
    JS_FreeValue(ctx, target);
    return JS_UNDEFINED;
}

/* §9.4.4's `start()`. */
static JSValue js_port_start(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const PortData *d = port_of(this_val);
    (void)argc; (void)argv; (void)magic;
    if (!d) return JS_ThrowTypeError(ctx, "not a MessagePort");
    port_enable(ctx, this_val);
    return JS_UNDEFINED;
}

/* Disentangles `port` from its entangled port, if it has one: §9.4.4's disentangle steps, both sides cleared. */
static void port_disentangle(JSContext *ctx, JSValueConst port)
{
    PortData *d = port_of_for_write(port);
    JSValue other = d->entangled;

    if (JS_IsUndefined(other)) return;
    DCHECK(port_of(other) != NULL, "HTML §9.4.4's disentangle steps assert otherPort exists, and this port "
                                   "was entangled with something that is not a MessagePort");
    /* The slot's reference moves to `other` and is released after the other side is cleared. */
    d->entangled = JS_UNDEFINED;
    port_list_sync(ctx, port);
    port_set_entangled(ctx, other, JS_UNDEFINED);
    JS_FreeValue(ctx, other);
}

/* §9.4.4's disentangle steps for a port entangled with a port another instance holds: otherPort is the pair's other
 * end, so its half crosses as the routed one-way record `messageport.close\t<document>\t<world>\t<marks>\t<pair>`,
 * its notice ending in the disentangling flow's clock as port_send_remote's does, and this timeline's end of the
 * pair names no port from here on. The trusted zone routes it to the instance holding the other end and drops the
 * pair from its registry, so neither end's later message crosses. */
static void port_disentangle_remote(JSContext *ctx, JSValueConst port)
{
    const PortData *d = port_of(port);
    JSValue pv = JS_GetPropertyUint32(ctx, d->remote, 0), dv = JS_GetPropertyUint32(ctx, d->remote, 1);
    const char *pair = JS_ToCString(ctx, pv), *doc = JS_ToCString(ctx, dv);
    char *head, *notice, clock[ENGINE_CLOCK_TOKEN_CAP];
    size_t cap;
    Flow *f = flow_running();

    CHECK(pair != NULL && doc != NULL, "message port: OOM reading a port's remote end");
    CHECK(f != NULL, "a port was disentangled across an instance outside a flow, so it has no world to carry");
    head = engine_record_head("messageport.close", doc, f);
    engine_notice_clock(clock);
    cap = strlen(head) + strlen(pair) + sizeof clock + 3;
    notice = lexbor_malloc(cap);
    CHECK(notice != NULL, "message port: OOM building a cross-instance disentangle record");
    snprintf(notice, cap, "%s\t%s\t%s", head, pair, clock);
    engine_routed_notify(ctx, notice);
    free(notice);
    free(head);
    JS_SetPropertyStr(ctx, g_remote_ports, pair, JS_NULL);
    port_set_remote(ctx, port, JS_UNDEFINED);
    JS_FreeCString(ctx, pair);
    JS_FreeCString(ctx, doc);
    JS_FreeValue(ctx, pv);
    JS_FreeValue(ctx, dv);
}

/* The disentangle that close() and the destruction of the port's Document both run. A transferred port's
   entanglement belongs to the data holder in flight, which the transfer-receiving steps hand to the new port:
   disentangling it would leave the kept end's later messages nowhere, and Chrome 155.0.8059.84 delivers them to
   the port that arrives (measured headless: close() on the transferred object between the post and the
   receive, then two posts from the kept end; both arrive). */
static void port_drop_entanglement(JSContext *ctx, JSValueConst port)
{
    const PortData *d = port_of(port);

    if (d->transferred) return;
    if (!JS_IsUndefined(d->remote)) {
        port_disentangle_remote(ctx, port);
        return;
    }
    port_disentangle(ctx, port);
}

/* §9.4.4's `close()` and the disentangle steps it runs: "Set this's [[Detached]] internal slot value to true. If
 * this is entangled, disentangle it", and the disentangle steps take otherPort, assert it exists, and leave the
 * two no longer entangled. Entanglement is symmetric, so both sides are cleared.
 * No event is fired: the steps fire none, MessagePort declares no `onclose`, and Chrome 155.0.8059.84 agrees
 * (measured headless: `'onclose' in MessagePort.prototype` is false, and a `close` listener on
 * otherPort runs neither for a same-agent channel nor for a port held by a cross-origin frame). */
static JSValue js_port_close(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    PortData *d = port_of_for_write(this_val);

    (void)argc; (void)argv; (void)magic;
    if (!d) return JS_ThrowTypeError(ctx, "close called on something that is not a MessagePort");
    d->detached = 1;
    port_drop_entanglement(ctx, this_val);
    return JS_UNDEFINED;
}

/* §9.4.4: setting `onmessage` ENABLES the port message queue. It is the platform's one event handler attribute
   whose setter has a side effect, and it is why a page that assigns onmessage never has to call start() while
   a page that only uses addEventListener('message') must. The BRAND TEST is here rather than in event_target.c
   so that file does not have to know what a MessagePort is — every other target's handlers reach this and are
   left alone. */
static void port_handler_set(JSContext *ctx, JSValueConst target, const char *name)
{
    const PortData *d;
    if (strcmp(name, "onmessage") != 0)
        return;
    d = port_of(target);   /* NULL for every target that is not a port, which is most of them */
    if (d)
        port_enable(ctx, target);
}

/* ---- §9.4.4's TRANSFER STEPS ---------------------------------------------------------------------------------
 *
 * A transferred port is MOVED, not copied: the queue and the entanglement leave the old object and arrive at a
 * new one, and the old one is detached. The holder is an Array — the queue, how much of it has been taken, and
 * the port the transfer steps ran on — because a holder is a value that rides the frontier like everything else.
 *
 * The entanglement stays on the old port until the receive, as the transfer steps leave it: a message the other
 * end posts in between lands on the old port's queue, which is the holder's queue, so the new port receives it
 * in order (wpt/webmessaging/Channel_postMessage_with_transfer_incoming_messages.any.js and Chrome 155). The
 * transfer-receiving steps then entangle the new port with the old port's entangled port at the receive, where
 * §9.4.4 names dataHolder.[[RemotePort]], the one taken at the transfer. The two differ only when that port has
 * itself moved since, and Chrome 155.0.8059.84 follows the port that moved (measured headless: both ends of a
 * channel transferred, then the first receiver posts to the second; the message arrives), as
 * wpt/webmessaging/Channel_postMessage_with_transfer_entangled.any.js asserts. */

enum { TH_QUEUE = 0, TH_HEAD, TH_FROM, TH_N };

static JSValue port_transfer_out(JSContext *ctx, JSValueConst v, StructuredRecordSymbols *symbols)
{
    (void)symbols;   /* a port's holder carries no value */
    PortData *d = port_of_for_write(v);
    uint32_t qn = 0;
    JSValue h;

    DCHECK(d != NULL, "the port transfer steps ran on something that is not a MessagePort");
    /* §9.4.4: transferring a detached port is a DataCloneError. So is transferring the port a message is being
       posted THROUGH, which the caller checks — it has the source in hand and this does not. */
    if (d->detached)
        return JS_ThrowDOMException(ctx, "DataCloneError", "the port has been closed");
    if (!JS_IsUndefined(d->remote)) {
        DFAIL("HTML §9.4.4 transfer steps: this port is entangled with a port another instance holds, so its "
              "dataHolder.[[RemotePort]] is that port. Build the re-transfer, which moves the pair's end in the "
              "trusted zone's registry");
        port_set_remote(ctx, v, JS_UNDEFINED);
    }
    /* The queue the holder carries is the old port's own, built now if no message made it yet, so a message
       posted to the old port before the receive is on it. */
    if (!port_queue_len(ctx, v, &qn)) return JS_EXCEPTION;
    h = JS_NewArray(ctx);
    if (JS_IsException(h)) return h;
    JS_DefinePropertyValueUint32(ctx, h, TH_QUEUE, JS_DupValue(ctx, d->queue), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, h, TH_HEAD, JS_NewUint32(ctx, d->head), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, h, TH_FROM, JS_DupValue(ctx, v), JS_PROP_C_W_E);
    /* The old object delivers nothing more: its queue is disabled, so a delivery task already queued for it
       finds nothing, and the tasks move with the holder (wpt/webmessaging's
       Channel_postMessage_transfer_xsite_incoming_messages.window.js, an enabled port's queued message). */
    d->enabled = 0;
    d->detached = 1;
    d->transferred = 1;
    return h;
}

static JSValue port_new(JSContext *ctx);

static JSValue port_transfer_in(JSContext *ctx, JSValueConst holder, StructuredRecordSymbols *symbols)
{
    (void)symbols;
    JSValue obj = port_new(ctx), remote;
    PortData *d;
    uint32_t head = 0;

    if (JS_IsException(obj)) return obj;
    d = port_of_for_write(obj);
    mp_set(ctx, obj, queue, JS_GetPropertyUint32(ctx, holder, TH_QUEUE));
    { JSValue hv = JS_GetPropertyUint32(ctx, holder, TH_HEAD);
      JS_ToUint32(ctx, &head, hv);
      JS_FreeValue(ctx, hv); }
    d->head = head;
    /* §9.4.4: the arriving port's queue starts DISABLED however full it is — the receiver must start() it or
       set onmessage, exactly as for a port it made itself. */
    d->enabled = 0;
    remote = JS_GetPropertyUint32(ctx, holder, TH_FROM);
    /* A holder that crossed an instance names its [[RemotePort]] by the pair (message_port_holder_landed). */
    if (JS_IsArray(remote)) {
        JSValue pv = JS_GetPropertyUint32(ctx, remote, 0);
        JSAtom pair = JS_ValueToAtom(ctx, pv);
        JSValue early = JS_GetProperty(ctx, g_remote_pending, pair);
        uint32_t qn = 0, en = 0, i;

        CHECK(pair != JS_ATOM_NULL, "message port: OOM naming a landed port's pair");
        {
            JSValue was = JS_GetProperty(ctx, g_remote_ports, pair);

            /* The other end ran the disentangle steps before this timeline made the port: it lands free. */
            if (!JS_IsNull(was)) {
                port_set_remote(ctx, obj, JS_DupValue(ctx, remote));
                JS_SetProperty(ctx, g_remote_ports, pair, JS_DupValue(ctx, obj));
            }
            JS_FreeValue(ctx, was);
        }
        /* Messages the pair's other end posted before this timeline made the port follow the shipped queue. */
        if (JS_IsArray(early)) {
            JSValue lv = JS_GetPropertyStr(ctx, early, "length");

            CHECK(JS_ToUint32(ctx, &en, lv) == 0 && port_queue_len(ctx, obj, &qn),
                  "message port: a landed port's queue could not be read");
            JS_FreeValue(ctx, lv);
            for (i = 0; i < en; i++)
                JS_DefinePropertyValueUint32(ctx, port_of(obj)->queue, qn + i, JS_GetPropertyUint32(ctx, early, i),
                                             JS_PROP_C_W_E);
            JS_DeleteProperty(ctx, g_remote_pending, pair, 0);
        }
        JS_FreeValue(ctx, early);
        JS_FreeAtom(ctx, pair);
        JS_FreeValue(ctx, pv);
    } else if (!JS_IsUndefined(remote)) {
        /* The transferred port: the port entangled with it now is the one the new port entangles with, and the
           entangle steps disentangle the two first. */
        const PortData *from = port_of(remote);
        JSValue other;

        DCHECK(from != NULL && from->transferred, "a port's data holder names no port its transfer steps ran on");
        other = JS_DupValue(ctx, from->entangled);
        mp_set(ctx, remote, queue, JS_UNDEFINED);
        if (!JS_IsUndefined(other)) {
            port_disentangle(ctx, remote);
            message_port_entangle(ctx, obj, other);
        }
        JS_FreeValue(ctx, other);
    }
    JS_FreeValue(ctx, remote);
    return obj;
}

/* §2.7.8's `interfaceName` for this interface's data holders, which is the identifier of §9.4.4's primary
   interface and nothing else — §2.7.9 picks these two steps back out by it. */
static const StructuredTransferable PORT_TRANSFERABLE = {
    "MessagePort", message_port_is, port_transfer_out, port_transfer_in
};

/* Appends `src` to the growing wire text `*w`. */
static void port_wire_put(char **w, size_t *len, size_t *cap, const char *src, size_t n)
{
    if (*len + n + 1 > *cap) {
        size_t c = (*len + n + 1) * 2;
        char *g = lexbor_realloc(*w, c);

        CHECK(g != NULL, "message port: OOM writing a port's wire form");
        *w = g;
        *cap = c;
    }
    memcpy(*w + *len, src, n);
    *len += n;
    (*w)[*len] = 0;
}

char *message_port_holder_ship(JSContext *ctx, JSValueConst holder, const char *pair, const char *peer_doc)
{
    JSValue from = JS_GetPropertyUint32(ctx, holder, TH_FROM), queue = JS_GetPropertyUint32(ctx, holder, TH_QUEUE);
    JSValue hv = JS_GetPropertyUint32(ctx, holder, TH_HEAD), kept;
    const PortData *f = port_of(from), *k;
    uint32_t head = 0, n = 0, i, shipped = 0;
    size_t len = 0, cap = 0;
    char *w = NULL;

    DCHECK(pair != NULL && *pair && strspn(pair, "0123456789abcdef.") == strlen(pair) && peer_doc && *peer_doc,
           "a port was shipped under a pair name outside the wire grammar or to no document");
    DCHECK(f != NULL && f->transferred, "a port's data holder names no port its transfer steps ran on");
    /* The kept end is the port entangled with the transferred one now: a message it posted since the transfer is
       on the holder's queue below, and one it posts from here on crosses as messageport.post. */
    kept = JS_DupValue(ctx, f->entangled);
    k = port_of(kept);
    DCHECK(JS_IsUndefined(kept) || k != NULL, "a transferred port is entangled with something that is not a port");
    port_disentangle(ctx, from);
    CHECK(JS_ToUint32(ctx, &head, hv) == 0, "message port: a data holder's queue head could not be read");
    JS_FreeValue(ctx, hv);
    port_wire_put(&w, &len, &cap, pair, strlen(pair));
    port_wire_put(&w, &len, &cap, k ? ":e:" : ":n:", 3);
    if (k) {
        /* The kept end is entangled with the pair from here on: its messages go to whichever instance the
           trusted zone records as holding the shipped end. */
        JSValue desc = JS_NewArray(ctx);

        CHECK(!JS_IsException(desc), "message port: OOM naming a port's remote end");
        DCHECK(JS_IsUndefined(k->entangled) && JS_IsUndefined(k->remote),
               "the kept end of a shipped port is still entangled after its disentangle from the transferred port");
        JS_DefinePropertyValueUint32(ctx, desc, 0, JS_NewString(ctx, pair), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, desc, 1, JS_NewString(ctx, peer_doc), JS_PROP_C_W_E);
        port_set_remote(ctx, kept, desc);
        JS_SetPropertyStr(ctx, g_remote_ports, pair, JS_DupValue(ctx, kept));
    }
    if (!JS_IsUndefined(queue)) {
        JSValue lv = JS_GetPropertyStr(ctx, queue, "length");

        CHECK(JS_ToUint32(ctx, &n, lv) == 0, "message port: a port message queue's length could not be read");
        JS_FreeValue(ctx, lv);
    }
    /* The transfer-receiving steps move every task still on the queue, in order. */
    for (i = head; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, queue, i), buf = JS_GetPropertyUint32(ctx, e, 0);
        StructuredWithTransfer swt = { { NULL, 0 }, JS_GetPropertyUint32(ctx, e, 1), JS_GetPropertyUint32(ctx, e, 2) };
        StructuredData plain = { NULL, 0 };
        const uint8_t *bytes;
        size_t blen = 0, b64n;
        char *b64;

        swt.data.buf = JS_GetArrayBuffer(ctx, &blen, buf);
        swt.data.len = blen;
        DCHECK(swt.data.buf != NULL, "a port's queue held something that is not the serialized message it stored");
        if (structured_transfer_len(ctx, swt.holders) > 0) {
            DFAIL("HTML §9.4.4 transfer-receiving steps: a message queued on a port crossing an instance itself "
                  "transfers objects. Build the nested ship, each holder in its interface's wire form");
            JS_FreeValue(ctx, swt.holders);
            JS_FreeValue(ctx, swt.symbols);
            JS_FreeValue(ctx, buf);
            JS_FreeValue(ctx, e);
            continue;
        }
        bytes = swt.data.buf;
        /* The examples, as window_message.c sends a routed message's: no symbol identity leaves the instance. */
        if (structured_transfer_len(ctx, swt.symbols) > 0) {
            CHECK(structured_examples_serialize(ctx, &swt, &plain) == 0,
                  "message port: a queued message's examples could not be serialized again");
            bytes = plain.buf;
            blen = plain.len;
        }
        b64 = lexbor_malloc(JS_Base64EncodedSize(blen) + 1);
        CHECK(b64 != NULL, "message port: OOM encoding a shipped port's queued message");
        b64n = JS_Base64Encode(b64, JS_Base64EncodedSize(blen) + 1, bytes, blen);
        if (shipped++) port_wire_put(&w, &len, &cap, ";", 1);
        port_wire_put(&w, &len, &cap, b64, b64n);
        free(b64);
        if (plain.buf) structured_data_free(ctx, &plain);
        JS_FreeValue(ctx, swt.holders);
        JS_FreeValue(ctx, swt.symbols);
        JS_FreeValue(ctx, buf);
        JS_FreeValue(ctx, e);
    }
    mp_set(ctx, from, queue, JS_UNDEFINED);
    JS_FreeValue(ctx, queue);
    JS_FreeValue(ctx, kept);
    JS_FreeValue(ctx, from);
    return w;
}

int message_port_route(JSContext *ctx, const char *tail)
{
    const char *tab = strchr(tail, '\t');
    size_t b64n, cap, blen;
    uint8_t *bytes;
    JSValue e, buf, port;
    JSAtom pair;
    int err = 0, queued = 0;

    DCHECK(tab != NULL && tab > tail && tab[1] != 0, "a routed port message is not `<pair>\t<base64>` — "
                                                     "port_send_remote wrote it and the trusted zone judged it");
    b64n = strlen(tab + 1);
    cap = JS_Base64DecodedMax(b64n) + 1;
    bytes = lexbor_malloc(cap);
    CHECK(bytes != NULL, "message port: OOM receiving a routed port message");
    blen = JS_Base64Decode(bytes, cap, tab + 1, b64n, &err);
    CHECK(err == 0, "a routed port message did not survive the text channel it crossed");
    buf = JS_NewArrayBufferCopy(ctx, bytes, blen);
    free(bytes);
    e = JS_NewArray(ctx);
    CHECK(!JS_IsException(buf) && !JS_IsException(e), "message port: OOM receiving a routed port message");
    /* [bytes, holders, symbols], as js_port_post queues one: the bytes are examples and move nothing.
       Named residual. Not covered: a message from another instance is delivered as its example, never as the
       unknown input a cross-origin sender's data is. Next diff builds: the delivery minting the data as a
       source, as window_message_deliver_remote does for a routed window message. Absence shows as: a port
       message handler that branches on a routed message's data forking no arm. */
    JS_DefinePropertyValueUint32(ctx, e, 0, buf, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, e, 1, JS_UNDEFINED, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, e, 2, JS_UNDEFINED, JS_PROP_C_W_E);
    pair = JS_NewAtomLen(ctx, tail, (size_t)(tab - tail));
    CHECK(pair != JS_ATOM_NULL, "message port: OOM naming a routed port message's pair");
    port = JS_GetProperty(ctx, g_remote_ports, pair);
    if (JS_IsNull(port)) {
        /* The pair was disentangled in this timeline: the message has no port message queue to join. */
        JS_FreeValue(ctx, e);
    } else if (message_port_is(port)) {
        const PortData *d = port_of(port);
        uint32_t qn = 0;

        CHECK(port_queue_len(ctx, port, &qn), "message port: a port's queue could not be read");
        JS_DefinePropertyValueUint32(ctx, d->queue, qn, e, JS_PROP_C_W_E);
        if (d->enabled) {
            port_enqueue_delivery(ctx, port);
            queued = 1;
        }
    } else {
        /* The task is added to the port message queue the transfer-receiving steps will move to this timeline's
           port, which its delivery task has not made yet. */
        JSValue early = JS_GetProperty(ctx, g_remote_pending, pair);
        uint32_t en = 0;

        DCHECK(JS_IsUndefined(port), "a pair names something that is not a port");
        if (!JS_IsArray(early)) {
            JS_FreeValue(ctx, early);
            early = JS_NewArray(ctx);
            CHECK(!JS_IsException(early), "message port: OOM holding an early port message");
            JS_SetProperty(ctx, g_remote_pending, pair, JS_DupValue(ctx, early));
        } else {
            JSValue lv = JS_GetPropertyStr(ctx, early, "length");

            CHECK(JS_ToUint32(ctx, &en, lv) == 0, "message port: an early message list could not be read");
            JS_FreeValue(ctx, lv);
        }
        JS_DefinePropertyValueUint32(ctx, early, en, e, JS_PROP_C_W_E);
        JS_FreeValue(ctx, early);
    }
    JS_FreeValue(ctx, port);
    JS_FreeAtom(ctx, pair);
    return queued;
}

void message_port_route_close(JSContext *ctx, const char *tail)
{
    JSAtom pair;
    JSValue port;

    DCHECK(*tail && strchr(tail, '\t') == NULL,
           "a routed disentangle record is not `<pair>` — port_disentangle_remote wrote it and the trusted zone "
           "judged it");
    pair = JS_NewAtom(ctx, tail);
    CHECK(pair != JS_ATOM_NULL, "message port: OOM naming a routed disentangle record's pair");
    port = JS_GetProperty(ctx, g_remote_ports, pair);
    DCHECK(JS_IsUndefined(port) || JS_IsNull(port) || message_port_is(port),
           "a pair names something that is not a port");
    /* §9.4.4's disentangle steps step 3, at otherPort: no longer entangled with the port that ran them. A pair
       this timeline has not landed yet lands disentangled, holding the messages that arrived before this. */
    if (message_port_is(port)) port_set_remote(ctx, port, JS_UNDEFINED);
    JS_SetProperty(ctx, g_remote_ports, pair, JS_NULL);
    JS_FreeValue(ctx, port);
    JS_FreeAtom(ctx, pair);
}

JSValue message_port_holder_landed(JSContext *ctx, const char *wire, const char *sender_doc)
{
    const char *c1 = strchr(wire, ':'), *m;
    JSValue holder = JS_NewArray(ctx), queue;
    uint32_t q = 0;

    DCHECK(c1 != NULL && (c1[1] == 'e' || c1[1] == 'n') && c1[2] == ':' && sender_doc && *sender_doc,
           "a shipped port's wire form is not `<pair>:<e|n>:<messages>` — message_port_holder_ship wrote it and the "
           "trusted zone judged it, so the two halves of the format disagree");
    CHECK(!JS_IsException(holder), "message port: OOM receiving a shipped port");
    queue = JS_NewArray(ctx);
    CHECK(!JS_IsException(queue), "message port: OOM receiving a shipped port");
    for (m = c1 + 3; *m; ) {
        const char *end = strchr(m, ';');
        size_t b64n = end ? (size_t)(end - m) : strlen(m), blen;
        size_t bcap = JS_Base64DecodedMax(b64n) + 1;
        uint8_t *bytes = lexbor_malloc(bcap);
        JSValue e, buf;
        int err = 0;

        CHECK(bytes != NULL, "message port: OOM receiving a shipped port's queued message");
        blen = JS_Base64Decode(bytes, bcap, m, b64n, &err);
        CHECK(err == 0, "a shipped port's queued message did not survive the text channel it crossed");
        buf = JS_NewArrayBufferCopy(ctx, bytes, blen);
        free(bytes);
        e = JS_NewArray(ctx);
        CHECK(!JS_IsException(buf) && !JS_IsException(e), "message port: OOM receiving a shipped port");
        /* [bytes, holders, symbols], as js_port_post queues one; the residual at message_port_route covers these. */
        JS_DefinePropertyValueUint32(ctx, e, 0, buf, JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, e, 1, JS_UNDEFINED, JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, e, 2, JS_UNDEFINED, JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, queue, q++, e, JS_PROP_C_W_E);
        m = end ? end + 1 : m + b64n;
    }
    JS_DefinePropertyValueUint32(ctx, holder, TH_QUEUE, queue, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, holder, TH_HEAD, JS_NewUint32(ctx, 0), JS_PROP_C_W_E);
    if (c1[1] == 'e') {
        JSValue desc = JS_NewArray(ctx);

        CHECK(!JS_IsException(desc), "message port: OOM naming a shipped port's remote end");
        JS_DefinePropertyValueUint32(ctx, desc, 0, JS_NewStringLen(ctx, wire, (size_t)(c1 - wire)), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, desc, 1, JS_NewString(ctx, sender_doc), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, holder, TH_FROM, desc, JS_PROP_C_W_E);
    } else {
        JS_DefinePropertyValueUint32(ctx, holder, TH_FROM, JS_UNDEFINED, JS_PROP_C_W_E);
    }
    return holder;
}

/* ---- MessageChannel ------------------------------------------------------------------------------------------ */

static JSValue port_new(JSContext *ctx)
{

    JSValue proto = JS_GetClassProto(ctx, g_port_class);
    JSValue obj;
    PortData *d;

    DCHECK(!JS_IsNull(proto), "a MessagePort was minted in a realm that never ran its install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_port_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) return obj;
    d = c_alloc_record(sizeof *d);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
    d->entangled = d->queue = d->target = d->remote = JS_UNDEFINED;
    d->realm = ctx;   /* §9.4.4's relevant realm, taken where the port is created */
    d->global = JS_GetGlobalObject(ctx);
    JS_SetOpaque(obj, d);
    return obj;
}

JSValue message_port_pair(JSContext *ctx, JSValue *port2)
{
    JSValue p1 = port_new(ctx), p2;
    if (JS_IsException(p1)) return p1;
    p2 = port_new(ctx);
    if (JS_IsException(p2)) { JS_FreeValue(ctx, p1); return p2; }
    /* ENTANGLE. Each holds the other, which is the cycle port_gc_mark exists for. */
    port_set_entangled(ctx, p1, JS_DupValue(ctx, p2));
    port_set_entangled(ctx, p2, JS_DupValue(ctx, p1));
    *port2 = p2;
    return p1;
}

JSValue message_port_new_in(JSContext *realm)
{
    return port_new(realm);
}

void message_port_entangle(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    const PortData *da = port_of(a), *db = port_of(b);

    DCHECK(da != NULL && db != NULL && JS_IsUndefined(da->entangled) && JS_IsUndefined(db->entangled),
           "§9.4.4's entangle was asked of something that is not a pair of free MessagePorts");
    port_set_entangled(ctx, a, JS_DupValue(ctx, b));
    port_set_entangled(ctx, b, JS_DupValue(ctx, a));
}

void message_port_document_destroyed(JSContext *realm)
{
    JSValue l = port_realm_list(realm), *ports;
    uint32_t n = port_list_len(realm, l), i;

    /* A copy, since each disentangle edits the list it would be walking. */
    ports = js_malloc(realm, (n ? n : 1) * sizeof *ports);
    CHECK(ports != NULL, "message port: OOM listing a destroyed Document's entangled ports");
    for (i = 0; i < n; i++) ports[i] = JS_GetPropertyUint32(realm, l, i);
    for (i = 0; i < n; i++) {
        DCHECK(port_of(ports[i]) != NULL && port_of(ports[i])->realm == realm,
               "a realm's list of entangled ports holds a port of another realm");
        port_drop_entanglement(realm, ports[i]);
        JS_FreeValue(realm, ports[i]);
    }
    js_free(realm, ports);
    JS_FreeValue(realm, l);
}

void message_port_set_message_event_target(JSContext *ctx, JSValueConst port, JSValueConst target)
{
    const PortData *d = port_of(port);

    DCHECK(d != NULL && JS_IsUndefined(d->target) && JS_IsObject(target),
           "a message event target was set on something that is not a MessagePort, twice, or to a non-object");
    mp_set(ctx, port, target, JS_DupValue(ctx, target));
}

void message_port_enable(JSContext *ctx, JSValueConst port)
{
    const PortData *d = port_of(port);

    DCHECK(d != NULL, "§9.4.4's enable was asked of something that is not a MessagePort");
    port_enable(ctx, port);
}

JSValue message_port_post_message(JSContext *ctx, JSValueConst port, int argc, JSValueConst *argv)
{
    DCHECK(port_of(port) != NULL, "§9.4.4's post message steps were run on something that is not a MessagePort");
    return js_port_post(ctx, port, argc, argv, 0);
}

/* §9.4.2's `port1` and `port2` getter steps — "return this's port 1" / "return this's port 2", which are the
   two slots the channel holds. ONE getter with the magic naming which, because they are one algorithm over
   two slots and a second copy is a second place to be wrong.
   THE BRAND CHECK IS THE SPEC'S: §3.7.6's getter throws a TypeError when the receiver does not implement the
   interface, and `MessageChannel.prototype.port1` read off the prototype itself is exactly that case — the
   prototype is an ordinary object and carries no channel record. */
static JSValue js_chan_port(JSContext *ctx, JSValueConst this_val, int magic)
{
    ChanData *d = JS_GetOpaque(this_val, g_chan_class);

    if (!d)
        return JS_ThrowTypeError(ctx, "Illegal invocation");
    DCHECK(magic == 0 || magic == 1, "§9.4.2 declares two ports and this getter was minted for a third");
    return JS_DupValue(ctx, magic ? d->port2 : d->port1);
}

/* WHERE THIS MACHINE RESTS. §9.4.2's constructor is three steps, none of which can reach the page's code —
   two new MessagePorts and the entanglement — so the machine has one stage and never returns to it. */
#define CHAN_CTOR_STAGES(X) \
    X(CHAN_CTOR_PAIR = IDL_STEP_FIRST, \
      "HTML §9.4.2 new MessageChannel() steps 1-3 (this's port 1 and port 2, then entangle them)")
enum { CHAN_CTOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CHAN_CTOR_STEPS[] = { CHAN_CTOR_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { int unused; } JSChanCtorState;
static void js_chan_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

/* §9.4.2's `new MessageChannel()`. It takes no arguments and reads nothing of the page's, so its body runs to
   completion; it is declared through the IDL machine because that is how a constructor is declared here. */
static int js_chan_ctor_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSValue obj, p1, p2;
    ChanData *d;

    (void)st; (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == CHAN_CTOR_PAIR, "the MessageChannel constructor resumed at a stage §9.4.2 does not have");
    {
        JSValue proto = JS_GetClassProto(ctx, g_chan_class);
        DCHECK(!JS_IsNull(proto), "a MessageChannel was constructed in a realm that never ran its install");
        obj = JS_NewObjectProtoClass(ctx, proto, g_chan_class);
        JS_FreeValue(ctx, proto);
    }
    if (JS_IsException(obj)) return -1;
    /* THE RECORD IS COMPLETE BEFORE THE FIRST STEP THAT CAN ALLOCATE — the same ownership rule §C-stack states
       for a step state, and here it is the COLLECTOR that reads the half-built object rather than an unwind.
       "Set this's port 1 to a new MessagePort" mints a JS object, which is where a collection can begin, and
       chan_gc_mark would then be handed a channel whose opaque was still NULL; the same object reaches
       chan_finalizer on the failure path below. A calloc'd block is not a block of JS_UNDEFINEDs, so the two
       slots are written before the record is attached. */
    d = lexbor_calloc(1, sizeof *d);
    CHECK(d != NULL, "message port: OOM building a MessageChannel");
    d->port1 = d->port2 = JS_UNDEFINED;
    JS_SetOpaque(obj, d);
    p1 = message_port_pair(ctx, &p2);
    if (JS_IsException(p1)) { JS_FreeValue(ctx, obj); return -1; }
    /* §9.4.2 steps 1-2: "Set this's port 1 to a new MessagePort in this's relevant realm", the same for port 2.
       The channel OWNS both from here; chan_finalizer releases them and §3.7.6's two accessors on the prototype
       read them. `d` survives the mint above because `obj` is held on this stack, so nothing can collect the
       object the record hangs off. */
    d->port1 = p1;
    d->port2 = p2;
    *presult = obj;
    return 0;
}

static const IdlStepDecl js_chan_ctor_decl = {
    js_chan_ctor_step, sizeof(JSChanCtorState), js_chan_visit, NULL,
    "HTML §9.4.2 new MessageChannel()", CHAN_CTOR_STEPS
};

/* ---- install -------------------------------------------------------------------------------------------- */

void message_port_init(JSContext *ctx)
{
    JSClassDef pd = { "MessagePort", .finalizer = port_finalizer, .gc_mark = port_gc_mark };
    JSClassDef cd = { "MessageChannel", .finalizer = chan_finalizer, .gc_mark = chan_gc_mark };
    JSRuntime *rt = JS_GetRuntime(ctx);

    /* NOT `if (g_mp_rt == rt) return;`. This component has exactly ONE declaration site — core/platform.c's
       row — so the test could never be true, and what it could do was hand a second agent the class ids, the
       pool entries and the delivery callee a dead runtime issued. See core/agent_state.h. */
    DCHECK(g_mp_rt == NULL, "message_port_init ran twice — §9.4.4's classes are declared once per AGENT");
    g_mp_rt = rt;
    JS_NewClassID(rt, &g_port_class);
    JS_NewClass(rt, g_port_class, &pd);
    JS_NewClassID(rt, &g_chan_class);
    JS_NewClass(rt, g_chan_class, &cd);

    {
        /* §9.4.4's TWO OVERLOADS, AS ONE DECLARATION:

               undefined postMessage(any message, sequence<object> transfer);
               undefined postMessage(any message, optional StructuredSerializeOptions options = {});

           BOTH type lists are TWO long, so §3.6 step 4 removes neither at any arity and the split is decided
           entirely at position 1 — by `? GetMethod(V, %Symbol.iterator%)`, which is the page's code and
           therefore a rest point. IDL_SEQUENCE_OBJECT_OR_DICT is that split (see core/idl_args.h); position 1
           was IDL_ANY, which declared no conversion at all and left the body performing the resolution, the
           iteration and the element type check from C. */
        static const IdlArgType POST_ARGS[2] = { IDL_ANY, IDL_SEQUENCE_OBJECT_OR_DICT };
        /* §9.4.4's `dictionary StructuredSerializeOptions { sequence<object> transfer = []; };` — one member,
           declared HERE because §9.4.4 is where the standard writes it, and it is the same dictionary
           `structuredClone` takes and the one `WindowPostMessageOptions` inherits from. */
        static const IdlDictMember POST_OPTS[] = { { "transfer", IDL_SEQUENCE_OBJECT, false, NULL, 0 } };

        g_id_post = idl_method_id_dict(ctx, POST_ARGS, 2, POST_OPTS,
                                       (int)(sizeof POST_OPTS / sizeof POST_OPTS[0]), js_port_post, 0);
        idl_optional_from(1);   /* the dictionary entry's `optional … options = {}` — §3.6 step 12's first
                                   clause reads it, which is what makes `postMessage(m, undefined)` that arm */
        g_id_start = idl_method_id(ctx, NULL, 0, js_port_start, 0);
        g_id_close = idl_method_id(ctx, NULL, 0, js_port_close, 0);
    }
    g_chan_ctor_stepid = idl_method_id_step(ctx, NULL, 0, NULL, 0, &js_chan_ctor_decl, 0);
    g_entangled_slot = realm_value_declare(ctx, "HTML §9.4.6 Ports and garbage collection this realm's entangled "
                                                "MessagePorts");
    realm_declare_intrinsic(message_port_install_realm);

    g_deliver_stepid = JS_RegisterStepDef(rt, &js_port_deliver_def);
    DCHECK(g_deliver_stepid >= 0, "§9.4.4's delivery machine could not be declared against this runtime");
    g_deliver_fn = JS_NewCFunction2(ctx, NULL, "", 1, JS_CFUNC_step, g_deliver_stepid);
    CHECK(JS_IsFunction(ctx, g_deliver_fn), "the port delivery task's callee could not be allocated");
    g_remote_ports = JS_NewObjectProto(ctx, JS_NULL);
    g_remote_pending = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(g_remote_ports) && !JS_IsException(g_remote_pending),
          "the cross-instance pair tables could not be allocated");
    event_target_set_handler_hook(port_handler_set);
    /* §9.4.4's interface is [Transferable], and this is where it says so. The registry is
       core/structured_clone.c's own state and that component releases it whole — a row is a pointer to the
       `static const` above and this file allocated nothing. */
    structured_register_transferable(&PORT_TRANSFERABLE);
    agent_state_ptr("message_port", &g_mp_rt, "the runtime §9.4.4's classes were declared in, and the latch");
    agent_state_class("message_port", &g_port_class, "§9.4.4's MessagePort class");
    agent_state_class("message_port", &g_chan_class, "§9.4.2's MessageChannel class");
    agent_state_value("message_port", &g_deliver_fn, "the queued port delivery task's callee");
    agent_state_value("message_port", &g_remote_ports, "the ports entangled across instances, by pair");
    agent_state_value("message_port", &g_remote_pending, "the messages a pair's end received before its port");
    agent_state_id("message_port", &g_chan_ctor_stepid, "§9.4.2's constructor machine");
    agent_state_id("message_port", &g_deliver_stepid, "§9.4.4's port delivery task machine");
    agent_state_id("message_port", &g_id_post, "§9.4.4's postMessage declaration");
    agent_state_id("message_port", &g_id_start, "§9.4.4's start declaration");
    agent_state_id("message_port", &g_id_close, "§9.4.4's close declaration");
    agent_state_realm_slot("message_port", &g_entangled_slot, "the per-realm slot a realm's entangled ports are in");
}

/* §9.4.4's AND §9.4.2's INTERFACE PROTOTYPE OBJECTS AND THEIR §3.8 PROPERTY REFERENCES, FOR ONE REALM.
   `postMessage` is the member that makes this an answer and not an identity: a shared one would serialize and
   deliver under the realm that built it, so a port handed to a child document would carry the parent's realm
   into every message it sent.
   THE INTERFACE OBJECTS ARE HERE BECAUSE §3.8 IS GIVEN A REALM. `define the global property references` is "To
   define the global property references on target, given realm realm", step 1 being "Let interfaces be a
   list that contains every interface that is exposed in realm" — the population is a REALM's and the algorithm
   names no Document. Both identifiers are `[Exposed=(Window,Worker)]` in the corpus (MessagePort additionally
   AudioWorklet), so both belong in a WORKER realm — and while they were installed from core/platform.c's
   per-document column, a worker realm, which reaches no platform_document_install, got neither. */
void message_port_install_realm(JSContext *ctx)
{
    JSValue port_p, chan_p, prev;

    DCHECK(g_port_class != 0, "a realm asked for MessagePort.prototype before the class was declared");
    prev = JS_GetClassProto(ctx, g_port_class);
    DCHECK(JS_IsNull(prev), "message_port_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);

    /* §9.4.4: `interface MessagePort : EventTarget` — the listeners and the two handler attributes. */
    port_p = event_target_derived_proto(ctx);
    idl_interface_tag(ctx, port_p, "MessagePort");
    /* §9.4.3's MessageEventTarget mixin: `onmessage` and `onmessageerror`. */
    event_target_install_handlers(ctx, port_p, EH_PORT);
    idl_install_method(ctx, port_p, "postMessage", g_id_post);
    idl_install_method(ctx, port_p, "start", g_id_start);
    idl_install_method(ctx, port_p, "close", g_id_close);

    chan_p = JS_NewObject(ctx);
    CHECK(!JS_IsException(chan_p), "MessageChannel.prototype could not be allocated");
    idl_interface_tag(ctx, chan_p, "MessageChannel");
    /* §9.4.2's two members, where Web IDL §3.7.6 puts a regular attribute of an interface that is not
       [Global]: on the INTERFACE PROTOTYPE OBJECT. They were own data properties of each channel. */
    idl_install_accessor(ctx, chan_p, "port1", js_chan_port, 0, -1);
    idl_install_accessor(ctx, chan_p, "port2", js_chan_port, 1, -1);

    /* §3.7.1's TWO INTERFACE OBJECTS AND §3.8's PROPERTY REFERENCES FOR THEM, over the two prototypes built
       above and BEFORE either is handed to its class. The two class-proto READS the separate per-document entry
       used to make are gone: the prototypes are already in hand here, so re-reading them would be a second
       answer to a question this function has just settled. JS_SetClassProto CONSUMES its argument, which is
       why both hand-offs now happen last — that keeps every reference in this block an owned one.
       THE EXPOSURE IS THE DOOR'S ANSWER, NOT A CONDITION HERE: idl_define_global_property_reference asks
       §3.3.7 [Exposed] step 1 against this realm's §3.3.8 [Global] global names, keyed by the identifier it is
       already handed, so nothing at this site re-derives what the corpus states. */
    {
        JSValue global = JS_GetGlobalObject(ctx);
        JSValue ctor;

        DCHECK(g_chan_ctor_stepid >= 0, "MessageChannel was installed before message_port_init declared it");
        ctor = idl_interface_object(ctx, "MessagePort", port_p);
        idl_define_global_property_reference(ctx, global, "MessagePort", ctor);

        ctor = idl_step_constructor(ctx, "MessageChannel", g_chan_ctor_stepid);
        CHECK(!JS_IsException(ctor), "the MessageChannel interface object could not be allocated");
        JS_SetConstructor(ctx, ctor, chan_p);
        idl_define_global_property_reference(ctx, global, "MessageChannel", ctor);
        JS_FreeValue(ctx, global);
    }
    JS_SetClassProto(ctx, g_port_class, port_p);    /* the realm owns them from here */
    JS_SetClassProto(ctx, g_chan_class, chan_p);
    {
        JSValue l = JS_NewArray(ctx);

        CHECK(!JS_IsException(l), "a realm's list of entangled MessagePorts could not be allocated");
        realm_value_set(ctx, g_entangled_slot, l);
    }
}

void message_port_free(JSRuntime *rt)
{
    /* NOT `if (!g_mp_rt) return;`. The release is the inverse of the DECLARATION and rides the same row of
       core/platform.c's one list, whose declare pass is unconditional and whose table asserts that a release
       row has a declare. */
    DCHECK(g_mp_rt == rt, "§9.4.4's port machinery was released against a runtime that is not the one it "
                          "declared in — every value below would have its reference subtracted from a runtime "
                          "that never took it");
    /* §8.1.7.2'S HANDLER-SET HOOK IS GIVEN BACK BY THE COMPONENT THAT CLAIMED IT, which is this one. The slot
       is core/events/event_target.c's and it names `port_handler_set` in THIS file, so a release that kept it
       would leave the events layer calling into a component whose classes and delivery callee are gone — the
       defect core/agent_state.h found in idb_transaction. event_target_free asserts it, and reverse
       declaration order is what runs this row first. */
    event_target_set_handler_hook(NULL);
    JS_FreeValueRT(rt, g_deliver_fn);
    JS_FreeValueRT(rt, g_remote_ports);
    JS_FreeValueRT(rt, g_remote_pending);
    g_remote_ports = g_remote_pending = JS_UNDEFINED;
    g_deliver_fn = JS_UNDEFINED;   /* the prototypes are the REALMS' — released with their contexts */
    g_mp_rt = NULL;
    /* THE TWO CLASS IDS COME BACK — core/agent_state.h requires it, so a second agent's init cannot read a
       handle this runtime issued — and the four collector entries above therefore read neither of them: the
       collection that finalizes a port runs AFTER this call, so a class id is the one thing that cannot
       identify one by then. */
    g_port_class = g_chan_class = 0;
    g_entangled_slot = JS_INVALID_CLASS_ID;   /* the lists themselves are the realms', freed with them */
    g_id_post = g_id_start = g_id_close = -1;
    g_chan_ctor_stepid = g_deliver_stepid = -1;
}
