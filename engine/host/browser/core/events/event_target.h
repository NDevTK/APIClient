/* EventTarget — DOM §2.7. See event_target.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_EVENT_TARGET_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_EVENT_TARGET_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <lexbor/dom/interfaces/element.h>

#include "quickjs.h"
#include "quickjs-step.h"   /* JSStepHdr: the dispatch machine an activation behaviour asks its questions on */
/* FOR `IDL_SITE`, WHICH THE INSTALL-SITE MACRO BELOW EXPANDS AT ITS CALLER. A macro body is expanded where it
   is USED, so the convention has to be visible to every caller of this header rather than only to this file —
   and spelling `__FILE__, __LINE__` here instead would be a second copy of a convention core/idl_args.h owns.
   No cycle: idl_args.h names this header only in prose. */
#include "core/idl_args.h"
#include "core/timing/task_source.h"   /* HTML §8.1.7.1's `source`: which task source queues a fire */

void event_target_init(JSContext *ctx);                          /* the private listener key (agent init) */
/* §2.7's PROTOTYPE FOR ONE REALM. Run it where a realm's other intrinsics are added — at the realm's creation,
   beside JS_AddIntrinsicDOMException — and exactly once per realm. The agent's first realm gets it from
   event_target_init, because every agent-scoped prototype in this engine chains to that realm's and so it has
   to exist before them; a child navigable's realm gets it from its host's realm builder. */
/* Release that key. A component that mints a RUNTIME-LIFETIME value owns it, and this one did not free its
   Symbol — so every instance leaked it. It was invisible while only the ABI entry installed listeners, because
   nothing there runs the leak check; the moment the fixture harness installed the same components it ships
   with, JS_FreeRuntime's gc_obj_list assert named it. */
/* IT TAKES THE RUNTIME, which is what an AGENT is — see core/platform.h's release column. Nothing it gives back
   is a realm's: the per-realm prototype is held in that realm's class-proto slot and goes with the context, and
   what is left is two Symbols, a marker object, a class id and five step ids, all of them registrations in the
   runtime. It was a line in each of three hosts' hand-written teardowns for no reason but this signature. */
void event_target_free(JSRuntime *rt);

/* WHAT THE EVENTS LAYER HAS TO ASK THE TREE. Two questions, and both are the DOM's rather than this file's, so
   the DOM registers them rather than this file naming node.c — which is what let the streams gate build with a
   real AbortSignal and no lexbor in it.
   `get_parent` IS §2.9's "get the parent": a node's is its parent, a DOCUMENT's is its window unless the event
   is `load` or it has no browsing context, and anything that is not in a tree answers NULL — which is §2.7's own
   default and gives a path of one. It replaced an "ancestors" list, and the difference is not a shape: the list
   could not say that a document's parent is a window while a DETACHED node's is nothing, so the walk appended
   the realm's window above every detached node and above a document dispatching `load`.
   `default_passive_target` is §2.7's default passive value, minus the type test this file makes: is this target
   the window, the node document, its document element, or its body. OWNED BY THE CALLER and must outlive the
   runtime — a static, as node.c's is. */
/* §4.8's MODE, asked of any EventTarget rather than of a shadow root, because §2.9 asks it of path entries it
   has not established are shadow roots at all. */
enum { EVENT_TREE_NOT_SHADOW_ROOT = -1, EVENT_TREE_SHADOW_OPEN = 0, EVENT_TREE_SHADOW_CLOSED = 1 };

/* AND THE SEVEN SHADOW FACTS §2.9's WALK AND §4.8's RETARGETING NEED, each one a DEFINED TERM of the standard
   rather than a decision.
   That split is the point: which COMBINATION of them retargets the event, hides a path entry or picks the
   activation target is §2.9's algorithm and stays in the dispatch machine; what a "shadow root", a "slot", an
   "assigned slottable" or a "shadow-including inclusive ancestor" IS belongs to the DOM, which is the only
   component that can answer it and the only one that may link lexbor to do so. A hook that answered a BRANCH
   instead ("does the event cross a boundary here") would put the standard's algorithm in node.c, where the step
   numbers it implements are invisible.
     `root` is §4.4's root — the topmost inclusive ancestor, which for a node inside a shadow tree is the SHADOW
       ROOT and not the document. OWNED; JS_NULL for anything that is not a node, which is also how the walk
       tells a Window from a node without a second question.
     `shadow_root_mode` answers EVENT_TREE_NOT_SHADOW_ROOT for everything that is not a shadow root.
     `is_window` is §2.9 step 6.9.6's first disjunct.
     `is_slot` is what step 6.9.1's assert is about.
     `is_assigned_slottable` is §4.2.2.2's "a slottable is assigned", which is also what makes a node's get the
       parent answer with its slot.
     `is_shadow_including_inclusive_ancestor` is §4.2's relation, asked as "is `a` one of `b`'s" — the relation
       that climbs from a shadow root to its HOST, which is why it cannot be a parent-chain walk in this file.
     `shadow_host` is §4.8's HOST of a shadow root, and it is the one fact none of the others can stand in for:
       §4.8's retargeting step 2 is "set A to A's root's host", the single CLIMB in the standard that leaves a
       tree for the thing containing it. `root` goes up INSIDE a tree and stops at its shadow root, and the
       ancestor relation only TESTS — so without this, retarget(A, B) can decide that A must be hidden and has
       nothing to answer with. OWNED; JS_NULL for anything that is not a shadow root. */
typedef struct EventTargetTree {
    JSValue (*get_parent)(JSContext *ctx, JSValueConst target, JSValueConst ev);
    bool    (*default_passive_target)(JSContext *ctx, JSValueConst target);
    JSValue (*root)(JSContext *ctx, JSValueConst target);
    int     (*shadow_root_mode)(JSContext *ctx, JSValueConst target);
    bool    (*is_window)(JSContext *ctx, JSValueConst target);
    bool    (*is_slot)(JSContext *ctx, JSValueConst target);
    bool    (*is_assigned_slottable)(JSContext *ctx, JSValueConst target);
    bool    (*is_shadow_including_inclusive_ancestor)(JSContext *ctx, JSValueConst a, JSValueConst b);
    JSValue (*shadow_host)(JSContext *ctx, JSValueConst shadow_root);
    /* Inner invoke step 2.8's two facts: the realm whose global is a node's node document's relevant global
       object (step 2.6's first arm; NULL for a non-node), and core/dom/document.h's
       document_global_not_fully_active. */
    JSContext *(*node_document_realm)(JSValueConst target);
    bool    (*global_not_fully_active)(JSContext *realm);
    bool    (*is_form)(JSContext *ctx, JSValueConst target);   /* an HTML form element */
} EventTargetTree;
/* ONE CLAIMANT, AND NULL GIVES IT BACK. The slot is this component's state and the walk is another component's
   code, so the claimant releases it at ITS release — which core/platform.c's reverse-declaration order runs
   first, and event_target_free asserts. */
void event_target_set_tree(const EventTargetTree *tree);

/* The script name an event handler's compiled body carries. HTML §8.1.8.1 "Event handlers" step 3.11 sets
   the handler's [[ScriptOrModule]] to null; this engine's script-or-module is the bytecode's name, so this
   name is that null, and core/loader/module_loader.c resolves a specifier under it against the current
   settings object's API base URL. */
#define EVENT_HANDLER_SCRIPT_NAME "<event handler>"

/* THE `is_window` PREDICATE ABOVE, ASKED OF ONE TARGET — the registered answer, reachable by the algorithms
   that need it rather than only by the walk that happens to hold the struct. IT ANSWERS ONE QUESTION AND THE
   STANDARD ASKS IT IN THOSE WORDS: HTML §8.1.8.1 Event handlers' get the current value of the event handler
   step 3.1 partitions its target with "Otherwise, eventTarget is a Window object", and that step's 3.9 selects
   the five-parameter sourceText and ParameterList "If name is onerror and eventTarget is a Window object" —
   twice, once for each. Determine the target of an event handler's step 4 answers "eventTarget's node
   document's relevant global object", which is a Window and is asserted to be one.
   IT IS NOT §8.1.8.1 STEP 4's QUESTION, and the pair below is why: that step reads "event's currentTarget
   implements the WindowOrWorkerGlobalScope mixin", whose implementers HTML §8.2 The WindowOrWorkerGlobalScope
   mixin declares as TWO — `Window includes WindowOrWorkerGlobalScope;` and `WorkerGlobalScope includes
   WindowOrWorkerGlobalScope;`. One predicate for both sentences answers the wider one with the narrower one's
   brand.
   False when no component has claimed the tree, which is the same answer §2.9's walk takes for a host with no
   tree at all: a target that is not in anyone's tree is not a global either. */
bool event_target_is_window(JSContext *ctx, JSValueConst target);
/* THE OTHER IMPLEMENTER OF HTML §8.2's MIXIN, STATED BY THE COMPONENT THAT OWNS THE BRAND — Web IDL §3.8 Platform
   objects implementing interfaces' does-this-value-implement-this-interface test, asked of WorkerGlobalScope.
   It arrives as a registered predicate for the reason HTML §6.5 Activation behavior of elements' click()
   step 1 term does: naming core/workers/ from this file would make every host that installs events link the
   worker interfaces, and a host with no worker realms has no object the question is about. NULL is the
   RELEASE and there is one claimant at a time; the answer is a brand and runs none of the page's code.
   UNREGISTERED IS A POSITIVE ANSWER, not a hole: a host with no WorkerGlobalScope has no second implementer,
   so the mixin's set is Window alone and the predicate below is `is_window`. */
void event_target_set_worker_global_scope_terms(bool (*implements)(JSContext *ctx, JSValueConst target));
/* DOM §2.7's get the parent for the targets that are not nodes and have one: an Indexed Database request's
   transaction and a transaction's connection. `parent_of` answers the parent (owned), or JS_NULL for any other
   target. One claimant, and NULL gives it back. */
void event_target_set_object_parent(JSValue (*parent_of)(JSContext *ctx, JSValueConst target));
/* HTML §8.1.8.1's event handler processing algorithm STEP 4, THIRD CONJUNCT — "event's currentTarget
   implements the WindowOrWorkerGlobalScope mixin". THE DISJUNCTION OF THE TWO FACTS ABOVE, because HTML
   §8.2 declares exactly two includes statements for that mixin and each brand is owned by a different component:
   the Window one by the tree core/dom/node.c registers, the WorkerGlobalScope one by core/workers/.
   IT READS THE FIRST QUESTION'S FACT RATHER THAN COPYING IT, which is what keeps a split from becoming two
   bits that can disagree: there is one Window brand and both predicates ask it. The second fact is a
   DIFFERENT brand, not a second copy of the first, so no object can make the pair inconsistent.
   WHY A SPLIT AND NOT A WIDENING OF `event_target_is_window`. Its three callers each quote the narrower
   sentence, and one of them is an ASSERT — determine the target of an event handler's step 4 answer is a
   Document's relevant global object, which is never a WorkerGlobalScope, so a widened predicate would have
   left that DCHECK strictly weaker while nothing anywhere said the question had changed. What the wider
   question buys is what the narrower one cannot say: special error event handling selects
   `OnErrorEventHandlerNonNull`'s FIVE-argument invocation and step 6's INVERTED reading (true cancels), and
   HTML §10.2.1.1 The WorkerGlobalScope common interface declares `attribute OnErrorEventHandler onerror` on
   WorkerGlobalScope, so a worker global's `onerror` is owed both and the Window brand denies it both. */
bool event_target_implements_window_or_worker_global_scope(JSContext *ctx, JSValueConst target);

/* DOM §4.8's RETARGETING ALGORITHM — "to retarget an object A against an object B", the operation that decides
   what an object inside a shadow tree is CALLED when it is reported to something outside it. It is not an event
   algorithm and does not belong to any one caller: §2.9 runs it four times (the event's relatedTarget and each
   of its touch targets, against the target and then against every ancestor) and Fullscreen runs it too, and the
   standard states it ONCE. It lives in this file because the tree is registered here and the algorithm is three
   tree questions and one climb — nothing else of it is this component's.
   `a` is a potential event target and so is the ANSWER, which is OWNED. Never inline it at a call site: every
   site would then have to know that "A is not a node" is answered by A having no root and that the climb is a
   LOOP, and the first site to get either wrong reports a node out of a closed tree to a listener that must not
   see it. */
JSValue event_target_retarget(JSContext *ctx, JSValueConst a, JSValueConst b);
/* WEB IDL §3.2.15's `EventTarget?` MEMBER, READ OFF THE CONVERTED DICTIONARY — over the ONE value DOM §2.2
   gives every Event, the associated relatedTarget, which §2.9 step 4 retargets and which MouseEventInit and
   FocusEventInit each declare a member over. It is stated HERE, once, because which shapes a converted
   `EventTarget?` member may hold is this component's question and neither event interface's.
   IT PERFORMS NO CONVERSION AND CANNOT THROW, which is the difference from the body-side conversion it
   replaced. The member is declared IDL_INTERFACE_NULLABLE with `iface_is` = event_target_is_value, so Web IDL
   §3.2.17 Dictionary types step 4.1.4.1 has already run §3.2.15's brand and §3.2.20's null rule at the
   member's own place in the read order — before the next member's step 4.1.3.1 Get and long before any body is
   entered. What is left for a body is to READ what the declaration placed, which is what this does.
   THE ONE SHAPE THE DECLARATION DOES NOT ANSWER FOR is an ABSENT DICTIONARY — DOM §2.5's create an event
   passes JS_UNDEFINED as the init, so no walk ran and no §3.2.17 step 4.1.5 default was placed. That
   `undefined` is the un-initialized value §2.2 states as null, and answering it is this function's other half.
   `member` NAMES THE MEMBER on the dictionary ("relatedTarget"); the DCHECK below is the only reader of it,
   and it is what makes a declaration that did not brand this member crash at the body rather than hand a
   listener a relatedTarget that is not an EventTarget.
   Answers JS_NULL or an owned dup. */
JSValue event_target_nullable_of_dict(JSContext *ctx, JSValueConst init, const char *member);
/* THE TYPE TEST ALONE — Web IDL §3.2.15's "If V implements I", with no null rule and no throw, which is what a
   DECLARED argument position asks for: the argument machine resolves §3.2.20's `?` before any brand is read
   and throws the TypeError itself, so a position declared `EventTarget?` states this predicate through
   idl_arg_iface and nothing else. `EventTarget` is one of the interfaces no JSClassID can name — see the
   paragraph above — so this is stated as a predicate rather than as a class, and it takes a JSContext because
   the answer is a walk to THIS realm's EventTarget.prototype. Side-effect-free: it touches no Proxy, so it
   runs none of the page's code. */
bool event_target_is_value(JSContext *ctx, JSValueConst v);
/* §2.7's INTERFACE PROTOTYPE OBJECT, where addEventListener, removeEventListener and dispatchEvent live.
   An interface that INHERITS EventTarget — Node, AbortSignal, MessagePort, BroadcastChannel, Window — chains
   its own prototype to this one; it does not install the three members again. That is not a saving, it is the
   spec: `EventTarget.prototype` is where they are declared, `Node.prototype` is not, and the corpus checks
   both. PER REALM — §3.7 gives each its own, and here that decides ANSWERS and not just identities, because a
   C member runs in the realm that defined it (see event_target.c). OWNED: the caller frees. */
JSValue event_target_proto(JSContext *ctx);
/* `interface X : EventTarget` — X's INTERFACE PROTOTYPE OBJECT, CREATED over §2.7's, in `ctx`'s realm. OWNED:
   the caller frees.
   IT CREATES RATHER THAN RE-PARENTS, and that is the whole point of it. Web IDL §3.7.3 Interface prototype
   object establishes the link AT CONSTRUCTION — "set proto to the interface prototype object in realm of that
   inherited interface", then "Set interfaceProtoObj to OrdinaryObjectCreate(proto)" — so there is no instant at
   which the object exists outside its chain. This was a JS_SetPrototype applied AFTER the object was built and
   tagged, which is observably the same only because nothing happened to read in between; the fourteen
   components that spelled it that way each had a window in which `X.prototype` answered Object.prototype, and
   idl_args.c's §3.7.3 proto-step assertion — which reads the parent's class string at the tag — is what made
   that window matter. */
JSValue event_target_derived_proto(JSContext *ctx);

/* HTML §8.1.8.1 Event handlers' EVENT HANDLER IDL ATTRIBUTES — `onclick`, `onload`, `onabort`. Which set a
   target carries is which MIXIN its IDL includes (§8.1.8.2.1 IDL definitions), so the caller names the mixin
   rather than the members.
   THE SECTION NUMBER WAS §8.1.7.2 HERE AND ONE LINE BELOW, and §8.1.7.2 is `Queuing tasks` — a real section
   about the event loop's task queues, which is what makes a wrong number worse than none: it reads as
   authoritative and sends the next reader to text that says nothing about event handlers. */
/* EH_XHR is XHR §3.3's set on XMLHttpRequestEventTarget — the seven a page uses to watch a transfer; it is a
   MIXIN's set, so XMLHttpRequestUpload gets exactly the same members by inheritance. EH_XHR_READYSTATE is the
   ONE §3.3 puts "solely" on XMLHttpRequest, which is why it cannot ride the same bit. */
/* EH_SHADOW_ROOT is DOM §4.8's `onslotchange`, which that interface declares ON ITSELF. It is also one of
   GlobalEventHandlers' names, so the one entry carries both bits — the mask is which MIXIN a target includes,
   and a name declared by two mixins is installed by both. */
/* EH_VISUAL_VIEWPORT is CSSOM VIEW §12's three, which that interface declares ON ITSELF. All three are also
   GlobalEventHandlers names, so each entry carries both bits — the mask is which MIXIN a target includes, and a
   name declared by two mixins is installed by both. */
/* EH_PERMISSION_STATUS is Permissions §6.3's `onchange`, which that interface declares ON ITSELF — a third
   owner of the same name, which is exactly what a bitmask is for. */
/* EH_NAVIGATION is HTML §7.2.6.2's set on Navigation and EH_NAVIGATION_HISTORY_ENTRY is §7.2.6.5's one on
   NavigationHistoryEntry, each declared ON its own interface. Neither name belongs to any other mixin, so
   `oncurrententrychange` and `ondispose` arrive in the one X-list through these two bits — and only the
   handlers whose events something actually fires are listed there, because an event handler IDL attribute for
   an event no algorithm dispatches is the shape-only member the IDL audit exists to expose. */
/* EH_IDB_REQUEST is Indexed Database §4.1's two on IDBRequest and EH_IDB_TRANSACTION is §4.10's three on
   IDBTransaction, each declared ON its own interface. `onerror` belongs to both AND to GlobalEventHandlers
   and XHR, and `onabort` to three owners already — which is exactly what a bitmask is for. */
/* EH_IDB_OPEN_REQUEST is §4.1's two on IDBOpenDBRequest — the "extended interface to allow listening to the
   blocked and upgradeneeded events", which is a SEPARATE bit from EH_IDB_REQUEST because the two names belong
   to the derived interface alone: an ordinary `store.get()` request must not answer `onupgradeneeded`.
   EH_IDB_DATABASE is §4.4's four, of which `close` is fired only by a forced close, which nothing performs. */
/* EH_FILE_READER is File API §6.2.1 Event Handler Content Attributes' six on FileReader, which that section
   declares ON that interface ("the event handler content attributes … that user agents must support on
   FileReader as DOM attributes"). All six names already belong to GlobalEventHandlers and/or XHR §3.3's mixin,
   so each entry carries one more bit — which is exactly what a bitmask is for, and which is why a FileReader
   does NOT get them by including some other mixin: it includes none. */
/* EH_WINDOW_REFLECTING IS NOT A MIXIN AND IS THE ONE BIT NOBODY INSTALLS BY. It is HTML §8.1.8.2 Event handlers
   on elements, Document objects, and Window objects' WINDOW-REFLECTING BODY ELEMENT EVENT HANDLER SET — "the
   set of the names of the event handlers listed in the first column of this table", the table of the six that
   every HTML element OTHER THAN body and frameset supports as its own and that a `body`/`frameset` instead
   exposes on behalf of its Window. All six are GlobalEventHandlers names too, so they are installed by
   EH_GLOBAL exactly as before and this bit adds no member anywhere; what it marks is MEMBERSHIP, because
   §8.1.8.1's determine the target of an event handler step 2 tests the name against this set and against
   WindowEventHandlers' members (EH_WINDOW) and against nothing else. §4.3.1 The body element says those six,
   exposed on the body, "replace the generic event handlers with the same names normally supported by HTML
   elements" — REPLACE, not shadow: one accessor per name, whose target the determination decides. */
/* A BIT IS TWO EDITS AND THE SECOND ONE IS NOT HERE. Adding a member to this enum names nothing on its own:
   what a bit SELECTS is the rows of event_target.c's handler list that carry it, so a bit added here and
   handed to event_target_install_handlers without those rows installs no member and returns exactly as a
   successful install does. That entry asserts it — a mask whose bits no row carries ABORTS there naming the
   stray bits in decimal, which is what this enum spells them in — so the half-wired state is loud rather than
   a prototype quietly missing the members its IDL declares. */
enum { EH_GLOBAL = 1, EH_WINDOW = 2, EH_DOCUMENT = 4, EH_SIGNAL = 8, EH_PORT = 16,
       EH_MEDIA_QUERY_LIST = 32, EH_XHR = 64, EH_XHR_READYSTATE = 128, EH_SHADOW_ROOT = 256,
       EH_VISUAL_VIEWPORT = 512, EH_PERMISSION_STATUS = 1024, EH_NAVIGATION = 2048,
       EH_NAVIGATION_HISTORY_ENTRY = 4096, EH_IDB_REQUEST = 8192, EH_IDB_TRANSACTION = 16384,
       EH_IDB_OPEN_REQUEST = 32768, EH_IDB_DATABASE = 65536, EH_FILE_READER = 131072,
       EH_WINDOW_REFLECTING = 262144,
       /* HTML §6.10.3 The CloseWatcher interface's OWN two, `oncancel` and `onclose`, which that interface
          declares on itself ("the event handlers … that must be supported, as event handler IDL attributes, by
          all objects implementing the CloseWatcher interface"). Both names belong to GlobalEventHandlers as
          well, so each is one more bit on an entry that already exists — a name declared by two mixins is
          installed by both, which is exactly what the mask is for. A bit of its own is what keeps the pair off
          every other prototype: a CloseWatcher includes no mixin at all. */
       EH_CLOSE_WATCHER = 1048576,
       /* HTML §10.2.1.1 The WorkerGlobalScope common interface's OWN SIX, which that interface writes in its
          own IDL block and reaches through no mixin at all: "The following are the event handlers (and their
          corresponding event handler event types) that must be supported, as event handler IDL attributes, by
          objects implementing the WorkerGlobalScope interface". Its two includes statements are
          `WorkerGlobalScope includes WindowOrWorkerGlobalScope` (HTML §8.2 The WindowOrWorkerGlobalScope
          mixin) and `WorkerGlobalScope includes FontFaceSource`, and NEITHER mixin declares an event handler
          — so unlike EH_XHR or EH_PORT this bit is an interface's own set rather than a mixin's.
          A BIT OF ITS OWN IS THE ONLY WAY TO SPELL THAT SET, and the reason is arithmetic rather than taste.
          All six names already ride a bit here — `onerror` on EH_GLOBAL (GlobalEventHandlers') and the other
          five on EH_WINDOW (WindowEventHandlers') — and each of those two carries DOZENS of names beside
          them, so installing by either would put a whole mixin's set on WorkerGlobalScope.prototype, whose
          IDL includes neither mixin. A name declared by two interfaces is installed by both and each carries
          only its own set, which is exactly what a bitmask over names is for.
          IT INSTALLS, as every bit here but EH_WINDOW_REFLECTING does: core/workers/worker_global_scope.c passes
          it alone, at Web IDL §3.7.3 Interface prototype object's not-[Global] arm, because WorkerGlobalScope
          is `[Exposed=Worker]` and is not the [Global] interface — DedicatedWorkerGlobalScope is. */
       EH_WORKER_GLOBAL_SCOPE = 2097152,
       /* HTML §10.2.6.1 The AbstractWorker mixin's one handler, `onerror`, which Worker and SharedWorker include;
          its own bit because neither interface includes GlobalEventHandlers. */
       EH_ABSTRACT_WORKER = 4194304,
       /* Web Animations §6.4's `onfinish` and `oncancel`, which the Animation interface declares itself. */
       EH_ANIMATION = 8388608,
       /* WebSockets §3.1 "Interface definition"'s four on WebSocket: `onopen`, `onmessage`, `onerror`,
          `onclose`. Its own bit because the interface includes no handler mixin. */
       EH_WEB_SOCKET = 16777216,
       /* HTML §9.2.2 "The EventSource interface"'s three: `onopen`, `onmessage`, `onerror`. Its own bit because
          the interface includes no handler mixin. */
       EH_EVENT_SOURCE = 33554432,
       EH_PERFORMANCE = 67108864,   /* Resource Timing §3.5's onresourcetimingbufferfull */
       /* No mixin, and installed by none: a GlobalEventHandlers name Chrome 159 has as an IDL attribute alone. HTML
          §8.1.8.2's `onbeforematch` and CSS Transitions §6.3's four are content attributes too in their standards;
          in Chrome 159.0.8154.112 `setAttribute` with one leaves the handler null, so a page keeps the attribute and
          no script comes of it. */
       EH_NO_CONTENT_ATTRIBUTE = 134217728 };
/* HTML §6.5 Activation behavior of elements' click() — whose step 4, "Fire a synthetic pointer event named
   click at this element, with the not trusted flag set", IS DOM §2.9 dispatch, so it is the same machine under
   a second entry rather than a second implementation of it. The method's other four steps ride that entry:
   steps 1-3 at the machine's DISPATCH_INIT and step 5 in its teardown, where a re-entrancy guard belongs. */
void event_target_install_click(JSContext *ctx, JSValueConst target);
/* HTML §6.5 Activation behavior of elements' click() STEP 1 — "If this element is a form control that is
   disabled, then return." — ASKED OF WHOEVER OWNS FORM CONTROLS, for the reason §2.9's tree walk is asked of
   whoever owns the tree: naming the HTML form layer from this file would make every host that installs events
   link it, and a host with no form controls has no element the question is about. NULL is the RELEASE, and one
   claimant at a time; the answer is a fact about the element's markup, so it runs none of the page's code and
   forks nothing. */
void event_target_set_click_terms(bool (*is_disabled_form_control)(JSContext *ctx, JSValueConst el));
/* THE INSTALL SITE TRAVELS THROUGH THIS HELPER, which is why it is a macro over an `_at` function exactly as
   core/idl_args.h's twelve entries are. It is the SHARED INSTALLER for HTML §8.1.8.2's handler attributes —
   one line of C installs up to a hundred and twenty members — so without the pair every one of them reports
   its address as this file's own install loop, which is the shared-helper address idl_args.h's IDL_SITE block
   exists to remove. On the realm's GLOBAL that is not a detail: core/frame/window.c's one call places 116 of
   the members §3.7.6's [Global] arm puts there, and it is the caller that a reader needs named. */
void event_target_install_handlers_at(JSContext *ctx, JSValueConst target, int mask,
                                      const char *at_file, int at_line);
#define event_target_install_handlers(ctx, target, mask) \
    event_target_install_handlers_at((ctx), (target), (mask), IDL_SITE)
/* IS THIS THE NAME OF AN EVENT HANDLER CONTENT ATTRIBUTE? Trusted Types §3.10 Get Trusted Type data for
   attribute step 2 is the caller: a name in this set maps to TrustedScript whatever the element is.
   IT IS NOT "IS THIS ONE OF THE HANDLER LIST'S NAMES", AND THE TWO ARE NOT THE SAME QUESTION — this used to
   answer with the second, which is the one-bit-two-questions defect: the X-list is every event handler IDL
   ATTRIBUTE this engine installs anywhere, and §8.1.8.1's "an event handler content attribute is a content
   attribute for a specific event handler" reaches only the handlers some standard exposes THAT way. HTML
   §8.1.8.2's first table gives its rows "as both event handler content attributes and event handler IDL
   attributes" and its third exposes WindowEventHandlers' names as content attributes on body and frameset;
   its FOURTH says `onreadystatechange` and `onvisibilitychange` "must be supported on Document objects as
   event handler IDL attributes" — IDL only — and XHR's, IndexedDB's and Navigation's rows are IDL attributes
   of interfaces that are not elements at all. Fourteen of the list's rows are therefore content attributes
   NOWHERE, and answering yes for them was wrong in both callers at once: Trusted Types threw on
   `el.setAttribute("onupgradeneeded", s)` under `require-trusted-types-for 'script'` where a browser does
   not, and the Sanitizer stripped fourteen attributes a browser keeps. */
bool event_target_is_handler_attribute(const char *name);
/* THE HANDLER LIST'S ROWS, ENUMERATED — every event handler IDL attribute, content attribute or not. HTML
   §8.6.2's remove-unsafe needs "for each attribute that is an event handler content attribute", which is a
   deny-list it must BUILD, and a caller that can only ask "is this one" can filter an allow-list it already
   holds but cannot produce that. So the caller walks these rows and asks
   event_target_handler_attribute_on_element below which of them are content attributes — one question per
   row, answered here, rather than a filtered enumeration that would hide the distinction the fourteen rows
   above make. The names are static. */
int         event_target_handler_attribute_count(void);
const char *event_target_handler_attribute_at(int i);
/* …AND WHICH MIXINS ROW `i` CARRIES, so a component that installed by a bit can AUDIT WHAT THAT BIT PLACED
   without restating the names. An install names a MIXIN and never a member list — that is the whole point of
   the mask — so a caller checking Web IDL §3.7.3 Interface prototype object's placement of what it installed
   has no set to walk unless it spells the names again, and a hand-copied list beside this file's own table is
   the second copy every note in this enum argues against. Reading the rows back is the same derivation the
   mask assertion at event_target_install_handlers makes: the rule is DERIVED from the list that owns it.
   IT IS NOT A SECOND `event_target_is_handler_attribute`. That entry answers a question about §8.1.8.1 Event
   handlers' CONTENT attributes and deliberately says no for the rows its own note enumerates; this hands back
   the row's mixin membership unchanged, which is the only thing a placement audit can key on. */
int         event_target_handler_attribute_mask(int i);

/* ---- THE CONTENT-ATTRIBUTE HALF OF §8.1.8.1, whose ALGORITHM lives in core/html/event_handler_attribute.c ---
 *
 * "Event handlers are exposed in TWO WAYS. The first way, common to all event handlers, is as an event handler
 * IDL attribute. The second way is as an event handler CONTENT attribute." The two ways write ONE handler — the
 * same entry of the same event handler map, whose §8.1.8.1 `value` is "either null, a callback object, or an
 * INTERNAL RAW UNCOMPILED HANDLER" — so a page that sets `<div onclick="a()">` and then `div.onclick = f` has
 * replaced one handler and not shadowed it, and the marker listener keeps the position the first write gave it.
 *
 * THE ALGORITHM IS NOT HERE AND THE PRIMITIVES ARE, and that split is the one this file already makes for
 * §2.9's propagation path. §8.1.8.1's attribute change steps need an ELEMENT (step 1's name test is per
 * element), a POLICY CONTAINER (step 5.1's "Should element's inline behavior be blocked by Content Security
 * Policy?") and a document — none of which this component may name: a `#include` of the DOM here made every
 * host that installs events link lexbor with it. So the steps live beside the element, in the HTML layer, where
 * their numbers are all visible in one function, and what crosses is the three algorithms §8.1.8.1 names in
 * their own right — determine the target, deactivate, and the map write that "activate an event handler"
 * follows. A hook answering "is this element a body" would have put HTML's algorithm here with nothing naming
 * its steps, which is the shape event_target_set_handler_terms below was written to avoid. */
/* WHICH ROW OF §8.1.8.2's TABLES `name` IS, or -1. ASCII case-insensitive, because `setAttributeNS` performs
   none of DOM §4.9 step 2's lowercasing and `onClick` in an XML document is not one of these names.
   (name, name_len) AND NEVER A NUL-TERMINATED NAME ALONE, because an attribute's local name is a (pointer,
   length) out of lexbor's own storage — a caller with one would otherwise have to copy it into a buffer whose
   size is a second, silent statement of how long the longest handler name is. */
int event_target_handler_attribute_index(const char *name, size_t name_len);
/* That row's name. */
const char *event_target_handler_attribute_name(int index);
/* …AND WHETHER THAT NAME IS A CONTENT ATTRIBUTE ON AN ELEMENT, which is step 1's "localName is not the name of
   an event handler content attribute ON ELEMENT" and is NOT the same question as being one of the names.
   §8.1.8.2's FIRST table is "the event handlers … that must be supported by all HTML elements, as both event
   handler content attributes and event handler IDL attributes"; its THIRD is the eighteen WindowEventHandlers
   names, exposed as content attributes on body and frameset elements ALONE. So `<div onunload="x">` is an
   ordinary attribute in every browser and `<body onunload="x">` is a handler, and a test that asked only
   whether the name is in the list would have made the first one a handler on an object nothing dispatches
   `unload` at. §8.1.8.2's SECOND table needs no term of its own: all six of its names are GlobalEventHandlers
   members, so the first table already contains them and what that table decides is only their TARGET.
   `body_or_frameset` TRUE ALSO ANSWERS THE NAME-LEVEL QUESTION, and that is arithmetic rather than a second
   meaning: the union of the two tables IS the set of names that are content attributes on SOME element, so a
   caller with no element in hand — Trusted Types §3.10, HTML §8.6.2's remove-unsafe — asks with true and gets
   exactly that union. Two questions over ONE set of bits, which is what keeps them from ever disagreeing. */
bool event_target_handler_attribute_on_element(int index, bool body_or_frameset);
/* §8.1.8.1's DETERMINE THE TARGET OF AN EVENT HANDLER, by row rather than by name — the same four steps the IDL
   accessors run, so `<body onload=…>` and `document.body.onload = …` cannot land on different objects. OWNED,
   and JS_NULL is step 3's own third outcome rather than an error. */
JSValue event_target_determine_handler_target(JSContext *ctx, JSValueConst exposed, int index);
/* §8.1.8.1's DEACTIVATE AN EVENT HANDLER — set the handler's value to null and remove its listener. It is the
   attribute change steps' step 4 (a REMOVED attribute) and the IDL setter's step 3 (`el.onclick = null`), one
   algorithm reached two ways. `target` is the DETERMINED target, never the object the handler is exposed on. */
void event_target_deactivate_handler(JSContext *ctx, JSValueConst target, int index);
/* §8.1.8.1's attribute change steps 5.2, 5.3, 5.5 and 5.6 — "let handlerMap be eventTarget's event handler
   map", "let eventHandler be handlerMap[localName]", "set eventHandler's value to the INTERNAL RAW UNCOMPILED
   HANDLER value/location", "activate an event handler". Steps 5.1 (CSP) and 5.4 (the location) are the
   caller's, because both are facts about the element and the script that wrote the attribute rather than about
   the handler map. `target` is the DETERMINED target. `body` is BORROWED and is not NUL-terminated — an
   attribute value is a (pointer, length) out of the DOM, and a handler body may legitimately contain U+0000.
   `unknown` is the attribute's concolic value (borrowed), JS_UNDEFINED where its bytes are its value.
   NOTHING COMPILES IT YET: §8.1.8.1's "get the current value of the event handler" step 3 is what turns this
   value into a function, and reading one before that exists CRASHES by name rather than answering. */
void event_target_set_uncompiled_handler(JSContext *ctx, JSValueConst target, int index,
                                         const char *body, size_t body_n, JSValueConst unknown);

/* A handler attribute whose SETTER has a side effect. HTML has one: §9.4.2's `onmessage` on a MessagePort also
   starts the port, which is why assigning it is enough and addEventListener alone is not. The hook runs AFTER
   the handler is registered — start() delivers what is already queued, and delivering it first would fire at a
   target with no listener yet — and it is given the target and the attribute name so the registering component
   decides with its own brand test rather than this file knowing what a MessagePort is. */
void event_target_set_handler_hook(void (*after_set)(JSContext *ctx, JSValueConst target, const char *name));

/* HTML §8.1.8.1 Event handlers' DEFINED TERMS — the questions that section's algorithms ask of the TREE,
 * registered the way §2.9's propagation path is and for the same reason: the ALGORITHMS stay here where their
 * step numbers are visible, and the questions they ask of the tree are answered by the component that can
 * answer them. A hook that answered "does this delegate" instead would put HTML's algorithm in the HTML layer
 * with nothing naming the steps.
 *
 * THE FIRST THREE ARE DETERMINE THE TARGET OF AN EVENT HANDLER'S, and what THAT is for: "Most of the time, the
 * object that exposes an event handler is the same as the object on
 * which the corresponding event listener is added. However, the body and frameset elements expose several
 * event handlers that ACT UPON THE ELEMENT'S Window OBJECT, if one exists." Without the determination,
 * `document.body.onload = f` registers a `load` listener ON THE BODY — and §13.2.7 "The end" step 11.5 fires
 * `load` AT THE WINDOW with the legacy target override flag, a dispatch whose propagation path the body is not
 * on at all. So the handler is never invoked and the page's entry point never runs; `<body onload="init()">`
 * and `document.body.onload = init` are two of the commonest ways a bundle starts.
 *
 *   `is_body_or_frameset` is step 1's test — "eventTarget is not a body element or a frameset element". It is
 *     the ELEMENT TYPE and not the document's `body`: §8.1.8.1's own note says a body element created with
 *     `createElement()` in an active document and never connected still has that document's Window as its
 *     target, so a `document.body ===` test would answer no for exactly that case.
 *   `node_document_is_active` is step 3's — HTML §7.3.1 Navigables' ACTIVE DOCUMENT, asked of eventTarget's
 *     node document. False makes the determination answer NULL, which is a THIRD outcome and not a fallback to
 *     the element: the getter then returns null and the setter does nothing at all, so a handler assigned to a
 *     body in a `DOMParser` document is silently dropped exactly as a browser drops it.
 *   `node_document_global` is step 4's answer — "eventTarget's node document's relevant global object".
 *     BORROWED; the realm owns its global.
 *
 * THE OTHER THREE BELONG TO A DIFFERENT ALGORITHM OF THE SAME SECTION, and the struct is named for the
 * SECTION rather than for either of them because that is what it now holds. §8.1.8.1's GET THE CURRENT VALUE
 * OF THE EVENT HANDLER step 3.1 partitions its target — "If eventTarget is an element, then let element be
 * eventTarget, and document be element's node document. Otherwise, eventTarget is a Window object, let element
 * be null, and document be eventTarget's associated Document." — and step 3.9's SCOPE is built from what that
 * partition names. This struct used to be called EventHandlerTargetTerms; three terms about the element half of
 * step 3.1 would have made that name a claim about the wrong algorithm.
 *
 *   `is_element` is step 3.1's FIRST arm, asked POSITIVELY. `!event_target_is_window` is not the same question:
 *     a Document is neither, and step 3.1 has no arm for one. The compile asserts the partition with this
 *     rather than inferring an element from the absence of a Window.
 *   `node_document` is the same arm's `document` — the ELEMENT's node document, which step 3.9's scope substep
 *     3 layers. OWNED; the caller frees. It is deliberately not `node_document_global`'s Document: that one is
 *     borrowed and answers about a Window, and this one is the object the scope layer is BUILT OVER.
 *   `form_owner` is step 3.5 — "If element is not null and element has a form owner, let form owner be that
 *     form owner. Otherwise, let form owner be null." OWNED, and JS_NULL is the standard's own answer for an
 *     element that has none, which step 3.9's scope substep 4 then reads as "no layer".
 *
 * All seven or none, and a host that registers none has no elements to ask about, which is the same answer
 * event_target_is_window takes for a host with no tree. */
typedef struct EventHandlerTerms {
    bool         (*is_body_or_frameset)(JSContext *ctx, JSValueConst target);
    bool         (*node_document_is_active)(JSContext *ctx, JSValueConst target);
    JSValueConst (*node_document_global)(JSContext *ctx, JSValueConst target);
    bool         (*is_element)(JSContext *ctx, JSValueConst target);
    JSValue      (*node_document)(JSContext *ctx, JSValueConst target);
    JSValue      (*form_owner)(JSContext *ctx, JSValueConst target);
    bool         (*scripts_refused)(JSContext *ctx, JSValueConst target);   /* get the current value step 3.2 */
    /* An element target's node, NULL for a Window: what names the attribute a handler is written in. */
    const lxb_dom_element_t *(*element_of)(JSContext *ctx, JSValueConst target);
} EventHandlerTerms;
/* ONE CLAIMANT, AND NULL GIVES IT BACK — see event_target_set_tree for why the two are one call. */
void event_target_set_handler_terms(const EventHandlerTerms *terms);

/* §2.7's "add an event listener" AND "remove an event listener", reached from C with the type already a real
   string. The callers are members of OTHER standards that the spec DEFINES as those algorithms rather than as
   lists of their own: CSSOM VIEW §4.2's `MediaQueryList.addListener(callback)` IS `addEventListener("change",
   callback)`, which is why `mql.addListener(f)` and `mql.removeEventListener("change", f)` name one
   registration in every browser. A component keeping its own list would answer that pair with two.
   The CALLBACK is the page's value and is stored as-is; nothing here runs it, so neither of these can reach the
   page's code and neither needs to be a request.

   THE ADD TAKES THE WHOLE LISTENER, not a callback and three defaults. §2.7's listener is five fields, and a C
   caller that could only ever register (capture false, once false, passive default, no signal) could not
   express the one registration another standard actually asks for: the Observable standard's §3 `when()` names
   FOUR of the five explicitly — its `capture` and `passive` come from an `ObservableEventListenerOptions`
   dictionary, and its `signal` is the subscription controller's, which is the entire mechanism by which
   unsubscribing removes the listener. Narrowing the entry point to the fields the first caller happened to
   need is how a component ends up keeping a listener list of its own.
   `passive` is the TRISTATE the flatten-more-options algorithm makes it: -1 means the caller did not say, and
   §2.7's step 4 then fills it from the default passive value for the type. `signal` may be undefined. */
void event_target_add_listener(JSContext *ctx, JSValueConst target, const char *type, JSValueConst cb,
                               bool capture, bool once, int passive, JSValueConst signal);
void event_target_remove_listener(JSContext *ctx, JSValueConst target, const char *type, JSValueConst cb);

/* IS ANYTHING REGISTERED ON THIS TARGET AT ALL — §2.7's event listener list, asked as "is it non-empty" for
   ANY type. XHR §3.5.6 step 5 is the caller and the question is exactly that: "if one or more event listeners
   are registered on this's upload object", which is what sets the upload listener flag and, in a real browser,
   what makes the request CORS-preflighted. It is asked of this file rather than counted by the caller because
   an event handler attribute (`upload.onprogress = f`) registers a listener too, and a component keeping its
   own count would answer no for exactly the way most pages write it. */
bool event_target_has_any_listener(JSContext *ctx, JSValueConst target);
/* Whether `target`'s event listener list holds a live listener for `type`, a capture one only when
   `capture_only`. Reads the list's own records and runs no page code. */
bool event_target_has_listener_for(JSContext *ctx, JSValueConst target, const char *type, bool capture_only);
/* Whether a target on the path `ev` would take from `target` holds a live listener for `type` that is not passive, so
   that dispatching it can cancel. Runs no page code. */
bool event_target_path_blocks(JSContext *ctx, JSValueConst target, JSValueConst ev, const char *type);
/* Whether a target on that path holds a live listener for `type` at all. Runs no page code. */
bool event_target_path_listens(JSContext *ctx, JSValueConst target, JSValueConst ev, const char *type);
/* The same for the `n` types of `types`, each with the legacy type DOM §2.9 "Dispatching events" invokes it under again. */
bool event_target_path_listens_any(JSContext *ctx, JSValueConst target, JSValueConst ev, const char *const *types, size_t n);
/* The type under which `fn` is a live listener on `target`, or NULL; the first match in list order. malloc'd. */
char *event_target_listener_type_of(JSContext *ctx, JSValueConst target, JSValueConst fn);
/* Hands each live listener on `target` to `visit` with its type, in the order event_target_listener_type_of
   searches (types in registration order, each type's list in order), until `visit` answers true; answers whether
   it did. `type` and `cb` are borrowed for the call. */
bool event_target_listeners_each(JSContext *ctx, JSValueConst target,
                                 bool (*visit)(void *arg, const char *type, JSValueConst cb), void *arg);

/* An inline handler (HTML §8.1.8.1) is source text until something asks for its value, which compiles it. The first
   answers whether `cb`, as event_target_listeners_each hands it, is such a handler that a compile may give a function.
   The second builds the call that compiles the handler of `target` for `type`, a flow's next frame that runs no page
   code. A handler that does not parse is left as it was, for the event that reaches it to report.
   The third is the source text of `fn`, a function with a body, where a handler's compile made it; NULL for any other,
   malloc'd.
   Named residual. Not covered: the compile puts the handler's form owner and document of that moment in its scope,
   where a browser takes those of the first event. Next diff builds: the compile on the arm that performs the act.
   Absence shows as: a button moved to another form before its first click, whose `onclick="fetch(name)"` reads the
   first form's name. */
bool event_target_handler_uncompiled(JSContext *ctx, JSValueConst cb);
JSValue *event_target_handler_compile_flow(JSContext *ctx, JSValueConst target, const char *type);
char *event_target_handler_text(JSContext *ctx, JSValueConst fn);
/* The name of an inline handler whose text an attacker's bytes are part of, in the world that holds them as an unknown and
   in a candidate's that delivers them, 0 for any other function: its source is another text in each world, so the
   locator of its body names a different function (JS_OrphanHash), and an act recorded in one names it in the other. */
uint64_t event_target_handler_attacker_name(JSContext *ctx, JSValueConst fn);

/* DOM §2.7 Interface EventTarget's "ERASE ALL EVENT LISTENERS AND HANDLERS, given an EventTarget eventTarget" —
   both maps, in one call, because §8.1.8.1's handler lives in both of them. HTML §8.4.1 "Opening the input
   stream" steps 9 and 10 are the caller: every shadow-including inclusive descendant of the document, and then
   the relevant global object. See the body for why it replaces the maps rather than deleting the slots. */
void event_target_erase_all(JSContext *ctx, JSValueConst target);

/* DOM §2.9's activation behaviour: what makes a click on an `<a href>` follow the link, on a `<form>`'s submit
   button submit, on a checkbox toggle it. It is not a listener and a page cannot register one: the dispatch picks
   an activation target while it builds the propagation path (the nearest entry, target first, that has one) and
   runs it after the walk, only if nothing called preventDefault, which is the whole of what `preventDefault`
   means on a click.
   The members are declared by whoever owns the element, as the tree walk is: `has` answers whether that element
   has one; `run` performs it as a step (§4.6.5's is a navigation, and a fetch suspends the asking flow), with a
   step's return contract (JS_STEP_YIELD to be re-entered, JS_STEP_DONE when finished) and its own state on the
   dispatch machine, which holds the suspension: `phase` and `req`, and `ua_phase`, its byte for a question over
   §6.4.1's activation state (user_activation.h), which forks on `h`, the dispatch machine's header, as
   §7.3.1.7 step 8's popup blocker does. A behaviour that runs the page's code parks on a call (step_call_run)
   in the request buffer `cb` (`cb_cap` slots) under `call_phase`, answering JS_STEP_CALL with `out_cb` and
   `out_argc` set; `in` is the answer a re-entry carries, which `run` consumes on every entry. */
typedef int (*EventActivationRun)(JSContext *ctx, JSStepHdr *h, JSValueConst el, JSValueConst ev,
                                  JSValueConst pre_state, uint8_t *phase, uint8_t *ua_phase, uint8_t *call_phase,
                                  JSValue *cb, int cb_cap, JSValue in, uint32_t *req, JSValue **out_cb,
                                  int *out_argc);
/* `pre` is the legacy-pre-activation behavior (step 6.12), before any listener runs, and `canceled` the
   legacy-canceled-activation behavior (step 12.2), in place of `run` for a canceled event. `pre` returns what
   the other two need of the state it changed (owned; JS_UNDEFINED for an element with no such behavior), which
   the dispatch holds and hands them as `pre_state`. Neither runs the page's code. */
typedef struct {
    bool (*has)(JSContext *ctx, JSValueConst el);
    JSValue (*pre)(JSContext *ctx, JSValueConst el);
    void (*canceled)(JSContext *ctx, JSValueConst el, JSValueConst pre_state);
    EventActivationRun run;
} EventActivation;
/* `ops` is static storage. One claimant, and NULL gives it back (see event_target_set_tree). */
void event_target_set_activation(const EventActivation *ops);
/* The ENGINE firing its own event at `target`, ON A TASK SOURCE. One §2.9 dispatch, and the caller's standard
   is what selects this reach rather than the request one below: it is for a caller whose spec says "QUEUE a
   task … to fire an event named X" and for no other. A fire the standard states as a bare synchronous step —
   HTML §3.1.5 "Reporting document loading status"' `readystatechange`, §6.2 "Page visibility"'s
   `visibilitychange`, the fires INSIDE the queued task of §9.3.3 "Posting messages", §9.4.4 "Message ports"
   and §9.5 "Broadcasting to other browsing contexts" — belongs to event_target_fire_run, whose caller is
   already a step machine. Queuing one of those here does not make it "asynchronous rather than synchronous",
   it puts the page's listener AFTER work the standard puts it before.
   The propagation path is derived from the target's ancestors — there is no
   `bubble_to` to pass, because the window is the document's parent and the spec already says so.
   It takes the EVENT, not a type and two flags: §2.9 dispatches an event, and a caller with a DERIVED one
   (PromiseRejectionEvent) has no way to hand it over if this mints its own. `ev` is CONSUMED. */
/* `target_override` is §2.9 step 2's targetOverride — JS_UNDEFINED for an ordinary dispatch. HTML gives one
   for `pagehide`, `pageshow`, `unload` and `beforeunload`, which are fired AT the Window with the DOCUMENT as
   their target (what the spec spells as the legacy target override flag). It is the VALUE rather than a
   boolean because the flag's whole content is "the target's associated Document" and the caller holds it;
   asked as a boolean this component would have to resolve a Window whose realm it may not own. */
/* `src` IS §8.1.7.1's TASK SOURCE, AND IT IS A PARAMETER BECAUSE THIS IS A SHARED HELPER WHOSE CALLERS DO NOT
   AGREE ABOUT IT. Twelve standards reach this one queue — §13.2.7 "The end" and §12.2.1 "The Storage
   interface" on the DOM manipulation task source, §4.10.5.4 "Common input element APIs" and §6.2 "Page
   visibility" on the user interaction one, Permissions §3.4 on its own, CSP §5.5 "Report a violation" naming
   none at all — so a constant here would state one file's answer for every caller, which is exactly the
   two-carriers-one-source defect one level down. A caller whose standard states the fire as a BARE synchronous
   step says TASK_SOURCE_NOT_A_TASK, which is the positive statement that nothing queued it. That is what
   turns this component's own paragraph above — the one saying that queuing a bare fire here does not make it
   asynchronous rather than synchronous but puts the page's listener after work the standard puts it before —
   into a GREPPABLE population rather than prose: `TASK_SOURCE_NOT_A_TASK` at a call of this function IS the
   list of callers that owe the request reach, and it cannot go stale behind a caller added later. */
void event_target_fire(JSContext *ctx, JSValueConst target, JSValue ev, JSValueConst target_override,
                       TaskSource src);
/* THE FIRE REQUEST BUFFER, AS A TYPE. §2.9's dispatcher takes THREE arguments (target, event, targetOverride)
   and step_call_run's operand shape is [this, func, args…], so the buffer is 2 + 3 slots wide.
   IT IS A TYPE BECAUSE A WIDTH EVERY CALLER RESTATES IS A WIDTH EVERY CALLER IS FREE TO BE BEHIND ON.
   `target_override` was added to the dispatch as a third argument and its own doc-comment went on saying FOUR
   slots, so fifteen callers declared `JSValue cb[4]` for a call needing five and the FIRST fire of the run —
   the document's own `DOMContentLoaded` — dupped the override one slot past the end of the array, over
   whatever struct field happened to follow it. It aborted in step_call_run's capacity DCHECK, which is the
   lucky version; the unlucky one is a buffer whose neighbour is padding and which corrupts nothing until a
   fork copies it. A caller that names this type cannot be an argument behind the algorithm, because there is
   no number at the call site to be behind with. */
#define EVENT_FIRE_CB_SLOTS (2 + 3)
/* §2.9's dispatcher as a function of this realm, called as `dispatcher(target, event, targetOverride)`, for a
   caller that builds the call itself (solver/engine.c's listener act); the event's isTrusted is the caller's.
   A new reference. */
JSValue event_target_dispatcher_new(JSContext *ctx);
typedef JSValue EventFireCb[EVENT_FIRE_CB_SLOTS];

/* THE SAME FIRE for a caller that can park — §2.9 is synchronous, and §3.2's `abort` is specified that way. One
   dispatch, two reaches: this is the REQUEST form, event_target_fire is the queued one. `phase` and `cb` belong
   to the calling machine; `cb` is an `EventFireCb` passed through STEP_CB so its capacity travels with it, as a
   forwarded buffer can no longer be measured. `ev` is the caller's too: the CALLER owns it and holds it across
   the suspension, because §2.9 dispatches an event that exists rather than one the dispatch invents. Returns
   JS_STEP_CALL (return it) or 0 when it has answered. */
int  event_target_fire_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst target,
                           JSValueConst ev, JSValueConst target_override, JSValue in,
                           bool *pnot_canceled, JSValue **out_cb, int *out_argc);
/* The same request for the click `ev` that the engine performs on `target` for another element's activation
   behavior (HTML §4.10.4's label), under HTML §6.5's click() steps 1 to 3 and 5: nothing on a disabled form
   control or while a click on `target` is in progress. */
int  event_target_simulated_click_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst target,
                                      JSValueConst ev, JSValue in, JSValue **out_cb, int *out_argc);

#endif
