/* DOM §4.5 "Interface Document" (Blink core/dom): the per-document record, the creation facts every Document
 * carries, and the Document members that read the tree. The metadata members (`cookie`, `referrer` and the rest)
 * are core/dom/document_metadata.c's. */
#include <stddef.h>   /* offsetof — DocAddress's CowRecord layout names its owned value by it */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/animation/animatable.h"
#include "core/animation/animation_timeline.h"
#include "core/animation/style_change_event.h"
#include "solver/dom_cow.h"   /* dom_cow_note_created — a created node belongs to the flow's delta */
#include "solver/c_alloc.h"   /* c_alloc_record: the address is a component record block */
#include "solver/cow.h"       /* cow_capture_host_record: a Document's address is per-flow state that owns a
                                 value, so it goes through the record arm, not the byte one */
#include "quickjs.h"
#include "solver/concolic.h"
#include "solver/engine.h"
#include "solver/flow.h"   /* the running flow whose world a child's load report carries */
#include "core/events/event.h"
#include "core/events/create_event.h"
#include "core/events/event_target.h"
#include "core/events/page_transition_event.h"
#include "core/events/report_exception.h"
#include "core/fullscreen/fullscreen.h"
#include "core/html/html_element.h"
#include "core/svg/svg_element.h"   /* svg_element_install: SVGElement and SVGAnimatedString */
#include "core/svg/svg_load_event.h"   /* the outermost svg elements' load before the window's */
#include "core/html/html_form.h"
#include "core/html/custom_elements.h"
#include "core/html/element_internals.h"
#include "core/html/html_iframe.h"
#include "core/html/media_element.h"
#include "core/html/event_handler_attribute.h"
#include "core/html/html_image.h"
#include "core/html/image_input_type.h"
#include "core/html/html_link.h"
#include "core/html/html_details.h"
#include "core/html/html_dialog.h"
#include "core/html/input_checkedness.h"
#include "core/html/html_style_element.h"
#include "core/html/dom_string_list.h"   /* §3.1.3's ancestor origins list is a DOMStringList */
#include "core/html/html_script.h"   /* §4.12.1.1's `force async`: the stamp every parser makes */
#include "core/html/html_base_element.h"   /* §4.2.3's frozen base URL, whose two facts this record holds */
#include "core/html/html_meta_csp.h"       /* §4.2.5.3's pragma: what one `<meta>` delivers to this container */
#include "core/html/html_meta_default_style.h"
#include "core/loader/http_refresh.h"
#include "core/html/html_meta_referrer.h"  /* §4.2.5.1's `referrer`: the referrer policy one `<meta>` sets */
#include "core/url/url.h"                  /* §2.4.3's fallback base URL asks whether an address matches about: */
#include "core/frame/fragment_scroll.h"
#include "core/frame/ancestor_throttle.h"
#include "core/dom/dom_token_list.h"
#include "core/dom/collections.h"
#include "core/html/html_options_collection.h"
#include "core/dom/mutation_observer.h"
#include "core/dom/attr.h"
#include "core/dom/attr_list.h"
#include "core/dom/selector_match.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_rule.h"
#include "core/css/css_font_feature_values.h"
#include "core/css/media_list.h"
#include "core/css/css_rule_list.h"
#include "core/css/css_style_sheet.h"
#include "core/css/style_sheet_list.h"
#include "core/encoding/encoding.h"   /* DOM §4.5's encoding is an id in Encoding §4.2's registry, asked of it by name */
#include "core/dom/document_named.h"   /* the named properties every Document wrapper carries */
#include "core/dom/document_view.h"
#include "core/dom/document.h"
#include "core/dom/document_current_script.h"
#include "core/dom/document_domain.h"
#include "core/dom/document_metadata.h"
#include "core/html/document_write.h"   /* §8.4's three members drive the parser, not the tree; see its header */
#include "core/html/document_open.h"   /* §13.2.7's premise: a script-created parser stands per timeline */
#include "solver/world.h"
#include "core/frame/location.h"      /* §4.5's URL of the active Document is §7.2.4's href */
#include "core/frame/secure_context.h"
#include "core/frame/window_proxy.h"
#include "core/frame/navigable.h"
#include "core/frame/location.h"
#include "core/frame/session_history.h"
#include "core/dom/page_visibility.h"
#include "core/loader/document_load_timing.h"
#include "core/timing/navigation_timing.h"
#include "core/dom/render_blocking.h"
#include "core/html/script_blocking_style_sheet.h"
#include "core/html/autofocus.h"
#include "core/dom/unknown_markup.h"
#include "core/loader/data_block.h"
#include "core/html/focus.h"
#include "core/dom/document_fragment.h"
#include "core/dom/shadow_root.h"
#include "core/dom/slot.h"
#include "core/dom/document_type.h"
#include "core/dom/dom_implementation.h"
#include "core/dom/names.h"      /* §1.4's validate-and-extract, createElementNS's step 1, one implementation */
#include "core/xml/xml_name.h"   /* XML 1.0 §2.3 [5] Name, which createProcessingInstruction's target fork asks */
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/reclaim.h"
#include "solver/rest_unit.h"   /* the load task's walk rests in stints of DOM nodes */

static const IdlArgType IDL_1STR[1] = { IDL_DOMSTRING };
static const IdlArgType IDL_2STR[2] = { IDL_DOMSTRING, IDL_DOMSTRING };
/* The namespace of createElementNS is nullable, so null is not converted to a string. */
static const IdlArgType IDL_NSSTR_STR[2] = { IDL_DOMSTRING_NULLABLE, IDL_DOMSTRING };
#include "core/dom/node_insert.h"
#include "core/dom/node_replace.h"
#include "core/dom/node.h"
#include <lexbor/css/css.h>
#include <lexbor/selectors/selectors.h>

#include "core/dom/element.h"
#include "core/dom/node_filter.h"
#include "core/dom/node_iterator.h"
#include "core/dom/tree_walker.h"
#include "core/dom/range.h"
#include "core/dom/selection.h"        /* Selection API §2's per-document selection, §4.1's getSelection */
#include "core/dom/selection_change.h"
#include "core/dom/node_interface.h"   /* the one place a Document is made; see that header */
#include <lexbor/core/base.h>   /* lexbor_realloc, lexbor_malloc */
#include "core/timing/hr_time.h"

/* The record of one document, on the Lexbor document's embedder slot. Documents of one agent share a heap, so
   what the whole agent shares (class ids, prototypes, the origin) is not here.

   A realm is the active document of one navigable, and its context opaque names that record. The realm may hold
   other documents, from createHTMLDocument, createDocument or `new Document()`: they have no browsing context,
   their nodes are this realm's objects, and their per-navigable fields are UNDEFINED. */

/* A document's address: DOM §4.5 "Interface Document"'s `URL`, not its base URL.

   `bytes` is its serialization, interned by doc_addr_intern and never NULL; the empty string is no address yet.
   `value` is what the bytes came from: a string, or an unknown whose example they are, so that a branch on
   `location.pathname` still forks. It is never UNDEFINED. `nav` says which components (DOCUMENT_URL_NAV_*)
   still hold the bytes of the navigation that made the document.

   One struct, so that a delta captures all three or none. It takes solver/cow.h's record arm, since a byte copy
   of a JSValue would be an uncounted reference. */
typedef struct DocAddress {
    const char *bytes;
    JSValue     value;
    unsigned    nav;
} DocAddress;

/* The counted field, for the delta's capture, as doc_rec_refs is for the collector. */
static const uint16_t DOC_ADDR_VALS[] = { (uint16_t)offsetof(DocAddress, value) };
static const CowRecord DOC_ADDR_REC = { sizeof(DocAddress), DOC_ADDR_VALS, 1 };

/* The `selection` slot as a record of one counted value: HTML §8.4.1's document open steps replace it within a
   flow. */
static const uint16_t DOC_SELECTION_VALS[] = { 0 };
static const CowRecord DOC_SELECTION_REC = { sizeof(JSValue), DOC_SELECTION_VALS, 1 };

/* The part of a record that grows after its birth and is alike in every world. It is outside the record, whose
   arena holds only fields that a flow writes through a capture. Allocated and freed with the record.

   `addrs` is every address the record has held (doc_addr_intern). `created` is on a realm's active record: the
   documents the realm created at baseline, newest first. */
typedef struct DocBook {
    char            **addrs;
    int               n_addrs;
    int               cap_addrs;
    struct Document  *created;
} DocBook;

typedef struct Document {
    JSContext           *realm;    /* the realm this document belongs to — every document has exactly one */
    uint32_t             doc;      /* this document's handle in the world registry; its name is what crosses */
    lxb_html_document_t *dom;
    int                  owned;    /* this record destroys `dom`: a baseline creation, or a child navigable's tree */
    PolicyContainer     *policy;    /* owned; NULL for a document with no browsing context */
    /* Permissions Policy §9.5's policy for the navigable the Document was created in: owned, NULL with no
       browsing context. It is the Document's and not the policy container's (Permissions Policy §10.1). */
    PermissionsPolicy   *permissions_policy;
    /* Permissions Policy §10.1's report-only policy, a second policy: §9.10 asks both, and the report-only
       header must not narrow the enforced one. */
    PermissionsPolicy   *report_only_permissions_policy;
    /* HTML §7.1.5's active sandboxing flag set. Written once, by document_install, so it is not captured. */
    SandboxFlags         sandbox_flags;
    bool                 embedder_upgrades_insecure;   /* document_upgrades_insecure_requests' inherited half */
    JSValue              doc_obj;   /* the `document` object: held, released by document_free */
    JSValue              win_obj;   /* this document's Window: held, UNDEFINED with no browsing context */
    /* The navigable's one WindowProxy (HTML §7.2.3), held; UNDEFINED with no browsing context. The realm
       releases it. */
    JSValue              proxy;
    /* §4.5's `implementation`, [SameObject]. */
    JSValue              impl;
    /* Selection API §2's unique selection. UNDEFINED with no browsing context, for which §4.1 answers null. */
    JSValue              selection;
    /* HTML §3.1.3 "Ancestor origins", a snapshot taken when the browsing context is created: the DOMStringList
       that `location.ancestorOrigins` returns ([SameObject]), and the internal list, serialized, which a child
       appends to its own. Removing the frame empties what `location` answers and not the list.

       An opaque origin serializes to `null`, so masking compares the parent's origin record; a peer instance's
       child has its list composed by its creator. */
    JSValue              ancestor_origins;
    JSValue              ancestor_origin_strings;
    /* In a block of its own (c_alloc_record), so the record guard sees a write that skips the capture. */
    DocAddress          *addr;
    /* HTML §8.1.3.1 "Environments"' creation URL: the address the navigation answered, which pushState does not
       change. One of the interned addresses, written once; NULL with no browsing context. */
    const char          *creation;
    /* HTML §2.4.3's document base URL. `frozen` is the frozen base URL of §4.2.3 and `frozen_el` its `base`
       element, which is compared and never dereferenced. `about` is §7.4's about base URL, which a document
       made at `about:blank` or `about:srcdoc` falls back to.

       Each is a scalar pointer that a flow captures on its own, so a flow that appends a `<base href>` moves
       only its own URLs. */
    struct {
        lxb_dom_element_t *frozen_el;
        const char        *frozen;   /* NULL exactly when `frozen_el` is — the pair is one fact */
        const char        *about;    /* NULL is §7.4's null about base URL */
    } base;
    /* Owned, written once by doc_rec_new. The addresses above point into it. */
    DocBook             *book;
    char                 content_type[32];   /* §4.5's content type */
    /* §4.5's type. It does not follow from the content type: HTML §7.5.4 makes an HTML document of a text response. */
    bool                 is_xml;
    /* §4.5's allow declarative shadow roots: true when a navigation or a browsing context's creation makes the
       document. HTML §8.4.1's document open steps read it. */
    bool                 allow_declarative_shadow_roots;
    /* The interface the document implements. It does not follow from the type: DOMParser and createDocument
       both make an XML document, and only the second makes an XMLDocument. */
    DocumentInterface    iface;
    /* HTML §4.8.5 "The iframe element"'s class: whether a `srcdoc` attribute's navigation made this document.
       The address cannot tell, since a DOMParser document inside a srcdoc frame copies it and `<iframe
       src="about:srcdoc">` has it too. Written once. */
    bool                 is_iframe_srcdoc;
    /* The document is drawn within its realm's active document (document_set_drawn). Written once. */
    bool                 drawn;
    /* §4.5's encoding, an id of core/encoding's registry, from the sniffing of the response. */
    int                  encoding;
    /* HTML §3.1.4's referrer, one of the interned texts, written once by the creator: "" for none, and NULL for a document
       that no document navigated to, whose referrer is whoever's will. */
    const char          *referrer;
    /* document_attacker_opened. Written by the creator. */
    bool                 attacker_opened;
    /* HTML §7.7's split `X-Frame-Options` header, NULL when there was none; `xfo_stated` once the creator has
       said which. Owned, set once. */
    char               **xfo;
    size_t               n_xfo;
    bool                 xfo_stated;
    /* The next document on the realm's `created` chain. A document that a flow creates is on no chain: its
       delta owns it. */
    struct Document     *next_created;
} Document;

/* The running realm's active document. NULL before the install. */
static Document *doc_of(JSContext *ctx)
{
    return (Document *)JS_GetContextOpaque(ctx);
}

/* A dedicated worker realm's environment record, defined with its accessors below. */
typedef struct WorkerEnvironment {
    uint32_t doc;              /* the world-registry handle its work is filed under (its owner's) */
    PolicyContainer *policy;   /* owned */
    char *url;                 /* the worker global scope's url, its API base URL and creation URL (owned) */
    JSContext *owner;          /* the outside settings' realm, a reference this record holds */
} WorkerEnvironment;
static WorkerEnvironment *worker_env_of(JSContext *ctx);

/* The same for a reader that needs one, by a CHECK, since every build dereferences it. A worker's realm has no
   Document, nor has the first realm of an agent that was brought up without a navigable. The macro passes the
   caller's site. */
/* Named residual. Not covered: naming a realm that has no Document to the scheduler, whose queue entries take a
   document's handle in the world registry. Next diff builds: the decision whether such an environment has a
   name there, and in which table. Absence shows as: this CHECK, with the asking component's file and line. */
static Document *doc_here_at(JSContext *ctx, const char *at_file, int at_line)
{
    Document *d = doc_of(ctx);

    CHECKF(d != NULL,
           "%s:%d asked a realm WHICH DOCUMENT it is in a realm that has none. TWO KINDS REACH HERE and this "
           "message used to name one. A WorkerGlobalScope realm is the first: core/realm.h's per-REALM column "
           "builds it and places every `[Exposed]` member on it. The second is the FIRST REALM OF AN AGENT A "
           "HOST BROUGHT UP WITH NO NAVIGABLE, which core/platform.c states is a `Window` realm and which has "
           "no Document either. Neither goes through document_install, so this realm has no Document and no "
           "world-registry handle — there is no answer to give and no default that would not answer for a "
           "different document. Either the asking member does not belong in a non-Window realm (Web IDL "
           "§3.3.7 \"[Exposed]\" decides that, from the corpus, at its own install), or the step it is running "
           "is conditioned on the global being a Window and this engine dropped the condition. If it belongs "
           "here, what must be built FIRST is not this handle but the decision the residual above names — what "
           "a non-Document realm's environment name IS and which table it holds it in — because no realm can "
           "state a name the world registry's DOCUMENT table has no kind for",
           at_file, at_line);
    return d;
}
#define doc_here(ctx_) doc_here_at((ctx_), IDL_SITE)

/* The record's addresses. An address is never freed before the record, so its pointer can be captured: a
   context switch may write an old one back. The list holds each distinct address once, since §4.2.3 freezes the
   same base URL again and again. */
static const char *doc_addr_intern(Document *d, const char *s)
{
    DocBook *b = d->book;
    char *copy;
    int i;

    DCHECK(s != NULL, "a Document address was interned from nothing — the ABSENCE of one of these three URLs "
                      "is a NULL field, which is the fact §2.4.3's steps test, and never a string to store");
    for (i = 0; i < b->n_addrs; i++)
        if (strcmp(b->addrs[i], s) == 0) return b->addrs[i];
    if (b->n_addrs == b->cap_addrs) {
        int cap = b->cap_addrs ? b->cap_addrs * 2 : 4;
        char **g = lexbor_realloc(b->addrs, (size_t)cap * sizeof *g);

        CHECK(g != NULL, "document: OOM recording a Document address — an address this record stops owning is "
                         "one a parked flow's delta still names, so the next context switch would write a "
                         "dangling pointer into the field every base-URL resolution reads");
        b->addrs = g;
        b->cap_addrs = cap;
    }
    copy = reclaim_strdup(s);
    CHECK(copy != NULL, "document: OOM copying a Document address");
    b->addrs[b->n_addrs++] = copy;
    return copy;
}

/* Whether the pointer is one of this record's addresses. */
static int doc_addr_owned(const Document *d, const char *p)
{
    int i;

    for (i = 0; i < d->book->n_addrs; i++)
        if (d->book->addrs[i] == p) return 1;
    return 0;
}

/* Frees each address once, when the record dies. */
static void doc_addrs_free(Document *d)
{
    DocBook *b = d->book;
    int i;

    DCHECK(b->n_addrs <= b->cap_addrs, "a Document's address list counts more entries than it has room for");
    DCHECK(d->addr->bytes == NULL || doc_addr_owned(d, d->addr->bytes),
           "a Document's ADDRESS was not one this record interned — the release is about to free the list and "
           "not this pointer, so the field named storage with a second owner or no owner at all");
    DCHECK(d->base.frozen == NULL || doc_addr_owned(d, d->base.frozen),
           "a Document's FROZEN BASE URL was not one this record interned");
    DCHECK(d->base.about == NULL || doc_addr_owned(d, d->base.about),
           "a Document's ABOUT BASE URL was not one this record interned");
    for (i = 0; i < b->n_addrs; i++) {
        DCHECK(b->addrs[i] != NULL, "a Document's address list holds an empty slot — every slot is written "
                                    "once by the intern and cleared only here, so an empty one has been freed "
                                    "already and this pass would free it twice");
        free(b->addrs[i]);
        b->addrs[i] = NULL;
    }
    free(b->addrs);
    b->addrs = NULL;
    b->n_addrs = b->cap_addrs = 0;
}

/* The record's counted references, for its release and for the collector's mark, which must agree. The record
   is C memory the collector does not see, and `win_obj` and `proxy` point back into the realm that owns it, so
   without the mark no child navigable's realm would be collected. */
typedef void DocRefFn(JSContext *ctx, JSValue *pv, void *arg);

static void doc_rec_refs(Document *d, DocRefFn *fn, void *arg)
{
    fn(d->realm, &d->impl, arg);
    fn(d->realm, &d->selection, arg);
    fn(d->realm, &d->ancestor_origins, arg);
    fn(d->realm, &d->ancestor_origin_strings, arg);
    fn(d->realm, &d->proxy, arg);
    fn(d->realm, &d->win_obj, arg);
    fn(d->realm, &d->doc_obj, arg);
    /* DOC_ADDR_VALS says the same to the delta. */
    fn(d->realm, &d->addr->value, arg);
}

/* The slot is left as it is: the record is unlinked already and is freed next. */
static void doc_ref_release(JSContext *ctx, JSValue *pv, void *arg)
{
    (void)arg;
    JS_FreeValue(ctx, *pv);
}

/* A struct, because C does not define converting a function pointer to `void *`. */
typedef struct { JSRuntime *rt; JS_MarkFunc *mark; } DocMarkArg;

static void doc_ref_mark(JSContext *ctx, JSValue *pv, void *arg)
{
    DocMarkArg *m = arg;

    (void)ctx;
    JS_MarkValue(m->rt, *pv, m->mark);
}

static Document *doc_inert_rec(const Document *d);
static void doc_rec_inert(Document *d);

/* A record's references, and those of its inert template document's record, which is on no chain. */
static void doc_rec_mark(Document *c, DocMarkArg *m)
{
    doc_rec_refs(c, doc_ref_mark, m);
    if (doc_inert_rec(c)) doc_rec_refs(doc_inert_rec(c), doc_ref_mark, m);
}

/* JS_SetContextMarkHook's hook: the references of the realm's active record and of the documents it created at
   baseline. Those of a document that a flow created belong to the flow's delta, and read as rooted from outside
   until it destroys them. */
static void document_realm_mark(JSRuntime *rt, JSContext *ctx, JS_MarkFunc *mark_func)
{
    DocMarkArg m;
    Document *c;

    m.rt = rt;
    m.mark = mark_func;
    if ((c = doc_of(ctx)) != NULL) {
        doc_rec_mark(c, &m);
        for (c = c->book->created; c; c = c->next_created) {
            DCHECK(c->realm == ctx,
                   "a document record on a realm's baseline chain names a DIFFERENT realm — the chain is what "
                   "that realm's teardown releases, so a foreign record on it would have its references reported "
                   "by one realm's collection and freed by another's teardown");
            doc_rec_mark(c, &m);
        }
    }
    node_wrap_realm_mark(rt, ctx, mark_func);   /* the identity map's references to this realm's wrappers */
}

/* The record for a DOM document, whatever realm is asking. NULL for a Lexbor document no record was built for, which
   is a solver scratch parse. */
static Document *doc_rec(const lxb_dom_document_t *dom)
{
    return dom ? (Document *)dom->user : NULL;
}

/* The record of HTML §4.12.3's inert template document of `d`'s document, NULL while it has none or no record yet. */
static Document *doc_inert_rec(const Document *d)
{
    return d->dom ? doc_rec(lxb_dom_interface_document(d->dom)->template_contents_owner) : NULL;
}

/* Whether the value is a Document, as the predicate of core/idl_args's idl_this_iface (Web IDL §3.7 "Interfaces"). */
bool document_is(JSValueConst v)
{
    const lxb_dom_node_t *n = node_of(v);

    return n != NULL && n->type == LXB_DOM_NODE_TYPE_DOCUMENT;
}

/* The record of the document a member was called on, which need not be the realm's active one. Throws a
   TypeError, and returns NULL, for a receiver that is no Document. */
static Document *doc_receiver(JSContext *ctx, JSValueConst this_val)
{
    lxb_dom_node_t *n = node_of(this_val);
    Document *d;

    if (!document_is(this_val)) {
        JS_ThrowTypeError(ctx, "this is not a Document");
        return NULL;
    }
    d = doc_rec(lxb_dom_interface_document(n));
    DCHECK(d != NULL, "a Document member ran on a Lexbor document with no record — document_install and "
                      "document_new are the two places one is built, and a tree that came from neither cannot "
                      "answer for its own address");
    return d;
}

/* querySelector, querySelectorAll, matches and closest (DOM §4.2.6, §4.9) as one machine. The members differ in
   where the cursor goes and in what a match does.

   A combinator is matched through the whole document and only the results are limited to the subtree, as §4.2.6's
   scoped matching is. Between rests the machine holds the compiled selector and a cursor, so it can be forked. */
enum { QS_FIRST = 0, QS_ALL, QS_MATCHES, QS_CLOSEST };

/* The parse is one stage, because Lexbor's selector parser has no smaller entry, so its length is the page's to
   choose. */
#define QS_STAGES(X) \
    X(QS_PARSE, "DOM §1.3 steps 1-2 / §4.9 steps 1-2 (parse a selector; SyntaxError if it is failure)") \
    X(QS_MATCH, "DOM §1.3 step 3 (match a selector against a tree) / §4.9 matches step 3 / closest steps 3-5, " \
                "one node per step")
enum { IDL_STEP_STAGE_BASE(QS_STAGES) QS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const QS_STEPS[] = { QS_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The two completions of a predicate over an undetermined value. 0 is step_fork_run's ordinary one, does not hold. */
enum { QS_PRED_FALSE = 0, QS_PRED_TRUE, QS_PRED_OUTCOMES };

typedef struct {
    SelectorList *compiled;   /* the parsed selector, shared by reference with every arm of a fork */
    lxb_dom_node_t *root, *cursor;   /* `root` is the receiver: the query's subtree and the scoping root */
    JSValue arr;      /* QS_ALL's collected matches (owned) */
    uint32_t n;
    /* The predicate this walk is asking, kept until the cursor moves: the driver reads its key after the
       machine has returned. */
    SelectorPred asking;
} QsState;

/* The compiled selector is read-only and shared by reference, so interior pointers stay valid in both arms of a
   fork. */
static void qs_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    QsState *s = st;
    v->val(ctx, &s->arr);
    selector_pred_visit(ctx, &s->asking, v);
    v->shared(ctx, (void **)&s->compiled, s->compiled ? &s->compiled->refs : NULL, selector_list_destroy);
}

static int js_document_qs(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                          JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    QsState *s = st;
    int magic = idl_step_magic(hdr);
    bool matched;

    (void)out_cb; (void)out_argc;
    /* This machine makes no request that delivers a value. */
    JS_FreeValue(ctx, cb_result);

    if (hdr->stage == QS_PARSE) {
        lxb_dom_node_t *n = node_of(hdr->this_val);
        const char *sel;

        DCHECK(n != NULL && argc >= 1,
               "a selector member ran on a receiver that is no Node, or short of its declared argument — every "
               "declaration of this machine states idl_this_iface (node.c's NODE_HOST, element.c's matches and "
               "closest) and §3.6's arity");
        sel = concolic_name_cstr(ctx, argv[0]);   /* an unknown argument passes as itself, so its name is its shape */
        if (!sel) return JS_STEP_ABRUPT;
        s->compiled = selector_list_compile(sel);
        JS_FreeCString(ctx, sel);
        if (!s->compiled) {
            /* §4.2.6 and §4.9: an unparseable selector is a SyntaxError from all four members. */
            JS_ThrowDOMException(ctx, "SyntaxError", "not a valid selector");
            return JS_STEP_ABRUPT;
        }
        s->root = n;
        selector_pred_init(&s->asking);
        /* A subtree for the two queries, the node for matches, the node and its ancestors for closest. */
        s->cursor = (magic == QS_FIRST || magic == QS_ALL) ? node_next_in(n, n) : n;
        if (magic == QS_ALL) {
            s->arr = JS_NewArray(ctx);
            CHECK(!JS_IsException(s->arr), "querySelectorAll could not allocate its result");
        }
        hdr->stage = QS_MATCH;
        return JS_STEP_YIELD;
    }

    DCHECK(hdr->stage == QS_MATCH, "a selector walk resumed into a stage its algorithm does not have");
    if (!s->cursor) {
        /* Ran out without a match. */
        switch (magic) {
        case QS_ALL:
            /* A static NodeList. */
            *presult = collections_static(ctx, s->arr);
            s->arr = JS_UNDEFINED;
            break;
        case QS_MATCHES: *presult = JS_FALSE; break;
        default:         *presult = JS_NULL;  break;
        }
        return JS_STEP_DONE;
    }

    /* Match this one node, and fork where the answer is undetermined. The matcher stops at the first simple
       selector it cannot decide, so each turn of the loop settles one predicate, which the next match reads
       from the flow's constraint. Matching again runs no page code. */
    for (;;) {
        SelectorUndet u;
        int arm, rc;

        if (!step_fork_pending(hdr)) {
            matched = selector_match_node(s->cursor, s->root, s->compiled->list, NULL, &u);
            /* A definite answer. */
            if (!u.undetermined) break;
            /* What selector_match_node has already aborted on in dev. `matched` is the answer when the test
               does not hold. */
            if (!u.forkable) break;
            /* The constraint should have answered it. Without this the loop would fork it for ever. */
            if (s->asking.held && selector_pred_same(ctx, &s->asking, &u)) {
                DFAILF("DOM §1.3 step 3's walk answered `[%.*s\"%.*s\"]` and the next match declined on that "
                       "same predicate: core/dom/selector_match.c's host_attr_value_read reads a settled fork "
                       "under the predicate's key and the value's identity, so the match read a value or a key "
                       "the fork was not about", (int)u.attr_len, (const char *)u.attr, (int)u.operand_len,
                       (const char *)u.operand);
                break;
            }
            selector_pred_release(ctx, &s->asking);
            selector_pred_keep(ctx, &s->asking, &u);   /* owned: the park and a fork carry it */
        }
        /* Named residual. Not covered: which arm the operand's example takes, so neither arm is marked forced. Next
           diff builds: a probe at host_attr_value_read that hands over the example for one ask. Absence shows as: a
           forced request whose provenance says that no arm was forced, on a page whose attribute has an example. */
        rc = step_fork_run(ctx, hdr, s->asking.over, s->asking.key, QS_PRED_OUTCOMES, JS_OUTCOME_REAL_UNSTATED,
                           &arm);
        if (rc) return rc;   /* parked at the fork; the sibling resumes at this stage with the other completion */
        DCHECKF(arm == QS_PRED_FALSE || arm == QS_PRED_TRUE,
                "DOM §1.3 step 3's walk was answered with a completion it never declared (%d) — a §6 predicate "
                "has two and the numbering is `does not hold` first", arm);
        selector_pred_settle(ctx, &s->asking, arm == QS_PRED_TRUE);
    }

    if (matched) {
        switch (magic) {
        case QS_ALL:
            /* Defined and not set: a [[Set]] past the end would reach %Array.prototype%, which is the page's. */
            CHECK(JS_DefinePropertyValueUint32(ctx, s->arr, s->n++, node_wrap(ctx, s->cursor), JS_PROP_C_W_E) >= 0,
                  "querySelectorAll could not grow its result");
            break;
        case QS_MATCHES:
            *presult = JS_TRUE;
            return JS_STEP_DONE;
        default:
            *presult = node_wrap(ctx, s->cursor);   /* the first in tree order, or the nearest ancestor */
            return JS_STEP_DONE;
        }
    }

    selector_pred_release(ctx, &s->asking);
    switch (magic) {
    case QS_FIRST:
    case QS_ALL:     s->cursor = node_next_in(s->cursor, s->root); break;
    case QS_MATCHES: s->cursor = NULL;                             break;   /* this node alone */
    default:         s->cursor = s->cursor->parent;                break;   /* inclusive ancestors */
    }
    return JS_STEP_YIELD;
}

/* No `release`: qs_visit names everything the machine owns. */
static const IdlStepDecl QS_STEP = { js_document_qs, sizeof(QsState), qs_visit, NULL,
                                     "DOM §1.3 scope-match a selectors string / §4.9 Element.matches, closest",
                                     QS_STEPS };

const IdlStepDecl *document_qs_decl(void) { return &QS_STEP; }

/* HTML §3.1.7 "DOM tree accessors"' forms, images, scripts, embeds and links: magic 0 to 4. */
static JSValue js_doc_shortcut(JSContext *ctx, JSValueConst this_val, int magic)
{
    static const char *const TAGS[] = { "form", "img", "script", "embed" };
    if (magic == 4) return collections_links(ctx, this_val);
    DCHECK(magic >= 0 && magic < (int)(sizeof(TAGS) / sizeof(TAGS[0])),
           "a document element-shortcut ran with a magic it does not have");
    return collections_by_name(ctx, this_val, TAGS[magic], false);
}

/* HTML §3.1.7's getElementsByName: a live NodeList. */
static JSValue js_doc_by_element_name(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                      int magic)
{
    const char *name;
    JSValue r;

    (void)magic;
    DCHECK(argc >= 1, "getElementsByName reached its body with no argument — its declaration states one "
                      "REQUIRED DOMString and no idl_optional_from, so Web IDL §3.6's argument-count "
                      "TypeError did not run for it");
    /* An unknown name stands as its shape. */
    name = concolic_name_cstr(ctx, argv[0]);
    if (!name) return JS_EXCEPTION;
    r = collections_by_element_name(ctx, this_val, name);
    JS_FreeCString(ctx, name);
    return r;
}

static JSValue js_doc_create_fragment(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                      int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    lxb_dom_document_fragment_t *frag;

    (void)argc; (void)argv; (void)magic;
    DCHECK(n != NULL, "createDocumentFragment ran on a receiver that is not a Document — the declaration states "
                      "Web IDL §3.7 Interfaces' implementation check, so reaching the body means "
                      "idl_implementation_check did not run for it");
    frag = lxb_dom_document_fragment_interface_create(n->owner_document);
    CHECK(frag != NULL, "createDocumentFragment: the Lexbor fragment allocation failed");
    /* The delta owns it: no tree ever reaches a fragment. */
    dom_cow_note_created(lxb_dom_interface_node(frag));
    return node_wrap(ctx, lxb_dom_interface_node(frag));
}

#define DOC_NS_HTML "http://www.w3.org/1999/xhtml"

/* DOM §4.5 createElement step 1: whether the string is a valid element local name. */
static bool doc_string_is_valid_local_name(JSContext *ctx, JSValueConst v)
{
    size_t len = 0;
    const char *b = JS_ToCStringLen(ctx, &len, v);
    bool ok;

    CHECK(b != NULL, "createElement could not read the bytes of a string it was handed");
    ok = dom_valid_element_local_name(b, len);
    JS_FreeCString(ctx, b);
    return ok;
}

static JSValue js_doc_create_element(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    const char *tag;
    size_t tag_len = 0;
    char *folded = NULL;
    const char *local, *ns;
    lxb_dom_element_t *el;
    lxb_dom_document_t *dom;
    Document *d;
    JSValue r;

    if (argc < 1) return JS_NULL;
    /* An unknown name, in the arm where it is valid: js_doc_create_element_step has forked step 1. The answer
       derives from the name, and its example is the element that the name's example creates, if that is a valid
       name. */
    if (concolic_is(argv[0])) {
        JSValue ex = concolic_example(ctx, argv[0]), real = JS_UNDEFINED;
        if (JS_IsString(ex) && doc_string_is_valid_local_name(ctx, ex)) {
            JSValueConst a2[1];
            a2[0] = ex;
            real = js_doc_create_element(ctx, this_val, 1, a2, magic);
            CHECK(!JS_IsException(real), "createElement refused a local name step 1 accepted");
        }
        JS_FreeValue(ctx, ex);
        return concolic_builtin_hook(ctx, argv[0], "createElement", real);
    }
    /* With its length: a name may hold a U+0000. */
    tag = JS_ToCStringLen(ctx, &tag_len, argv[0]);
    if (!tag) return JS_EXCEPTION;
    /* Step 5: the element is the receiver's document's. */
    d = doc_receiver(ctx, this_val);
    if (!d) { JS_FreeCString(ctx, tag); return JS_EXCEPTION; }
    dom = lxb_dom_interface_document(d->dom);
    local = tag;
    if (!d->is_xml) {                                               /* step 2 */
        size_t i;
        folded = js_malloc(ctx, tag_len + 1);
        CHECK(folded != NULL,
              "createElement could not copy its own local name — §4.5 step 2 folds it and the argument's bytes "
              "belong to the JSString, which this must not write through");
        for (i = 0; i < tag_len; i++)
            folded[i] = (tag[i] >= 'A' && tag[i] <= 'Z') ? (char)(tag[i] - 'A' + 'a') : tag[i];
        folded[tag_len] = '\0';
        local = folded;
    }
    /* Step 4. */
    ns = (!d->is_xml || strcmp(d->content_type, "application/xhtml+xml") == 0) ? DOC_NS_HTML : NULL;
    el = element_create_ns(dom, ns, ns ? sizeof(DOC_NS_HTML) - 1 : 0, local, tag_len, NULL, 0);
    js_free(ctx, folded);
    JS_FreeCString(ctx, tag);
    /* element_create_ns picks the element's C struct from the namespace id it interns. */
    DCHECK(lxb_dom_interface_node(el)->ns == (ns != NULL ? LXB_NS_HTML : LXB_NS__UNDEF),
           "DOM §4.5 \"Interface Document\"'s createElement step 4 chose a namespace and the element came back "
           "in another one — the element's C struct is picked from the interned namespace id, so the two "
           "disagreeing means the node reports a namespace its own interface does not implement");
    dom_cow_note_created(lxb_dom_interface_node(el));   /* the delta owns it */
    r = element_wrap(ctx, el);
    return r;
}

/* DOM §4.5 createElement over §4.9 "create an element" with synchronousCustomElements true. Step 5.1.4.1
   constructs the page's class, so the construct is a request this machine rests on.

   A constructor that throws, or that returns the wrong node, is caught (IdlStepDecl::catches_abrupt): its
   exception is reported and the answer is an HTMLUnknownElement whose custom element state is "failed". */
#define DCE_STAGES(X) \
    X(DCE_LOOKUP,    "DOM §4.5 steps 1-5 into §4.9 steps 1-3 (the local name, and looking up a custom element " \
                     "definition for it), §4.9 step 6 when there is none, and §4.9 steps 5.1.1-5.1.3 (the " \
                     "active custom element constructor map entry the Construct runs under) when there is") \
    X(DCE_UPGRADE,   "DOM §4.9 step 4.3's catching list (upgrade result using definition — HTML §4.13.5, " \
                     "which parks on the page's constructor at its own step 10.3)") \
    X(DCE_UP_REPORT, "DOM §4.9 step 4.3's threw-list (report the exception the upgrade threw), which is HTML " \
                     "§8.1.4.6 report an exception") \
    X(DCE_CONSTRUCT, "DOM §4.9 step 5.1.4.1 (constructing C with no arguments — the page's constructor)") \
    X(DCE_CHECKS,    "DOM §4.9 steps 5.1.4.2-11 (what the constructor returned, checked against what this " \
                     "operation asked for)") \
    X(DCE_REPORT,    "DOM §4.9 step 5.1.4's exception arm (report the exception the construct or the checks " \
                     "threw), which is HTML §8.1.4.6 report an exception")
enum { IDL_STEP_STAGE_BASE(DCE_STAGES) DCE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DCE_STEPS[] = { DCE_STAGES(JS_STEP_STAGE_LABEL) NULL };
/* The question §4.5 step 1 asks of an unknown local name; completion 0 is the valid name, 1 InvalidCharacterError. */
#define DCE_NAME_OP "DOM §4.5 createElement step 1 (localName is a valid element local name)"

/* §4.5's flatten element creation options. It returns the registry, a CustomElementRegistry or JS_NULL, and in
   `*pis` the is value, a string or JS_NULL; both owned. On JS_EXCEPTION `*pis` is JS_NULL.

   Step 1 looks the registry up on the receiver's document, which has none unless it is a Window's. */
static JSValue flatten_creation_options(JSContext *ctx, JSValueConst doc_wrap, JSValueConst options,
                                        JSValue *pis)
{
    JSValue registry = custom_elements_node_registry(ctx, doc_wrap);   /* step 1 */
    JSValue is_v, reg_v;

    *pis = JS_NULL;                                                    /* step 2: "Let is be null" */

    /* Step 3. The declaration has made a dictionary of everything but an unknown, which counts as absent. */
    if (!JS_IsObject(options) || concolic_is(options)) return registry;
    is_v = idl_dict_get(ctx, options, "is");                           /* step 3.1 */
    reg_v = idl_dict_get(ctx, options, "customElementRegistry");
    /* The brand of the member's declared type, before step 3.2.1. */

    /* Named residual. Not covered: the order, since a browser throws this before it reads `is`. Next diff
       builds: the member declared with IdlDictMember's `iface_is` and `iface_name`. Absence shows as: an `is`
       getter that runs before the TypeError. */
    if (!JS_IsUndefined(reg_v) && !JS_IsNull(reg_v) && !custom_elements_is_registry(reg_v)) {
        JS_FreeValue(ctx, is_v);
        JS_FreeValue(ctx, reg_v);
        JS_FreeValue(ctx, registry);
        return JS_ThrowTypeError(ctx, "ElementCreationOptions's customElementRegistry is not a "
                                      "CustomElementRegistry");
    }
    if (!JS_IsUndefined(reg_v)) {                                      /* step 3.2: the member exists */
        if (!JS_IsUndefined(is_v)) {                                   /* step 3.2.1 */
            JS_FreeValue(ctx, is_v);
            JS_FreeValue(ctx, reg_v);
            JS_FreeValue(ctx, registry);
            return JS_ThrowDOMException(ctx, "NotSupportedError",
                                        "an element creation cannot name both `is` and "
                                        "`customElementRegistry`");
        }
        JS_FreeValue(ctx, registry);
        registry = reg_v;                                              /* step 3.2.2; the reference moves */
    } else {
        JS_FreeValue(ctx, reg_v);
    }
    /* Step 3.1's answer. */
    if (JS_IsUndefined(is_v)) JS_FreeValue(ctx, is_v);
    else *pis = is_v;
    /* Step 3.3: a registry that is neither scoped nor the document's own. */
    if (JS_IsObject(registry) && !custom_elements_registry_is_scoped(ctx, registry)) {
        JSValue doc_reg = custom_elements_node_registry(ctx, doc_wrap);
        bool same = JS_VALUE_GET_PTR(doc_reg) == JS_VALUE_GET_PTR(registry);

        JS_FreeValue(ctx, doc_reg);
        if (!same) {
            JS_FreeValue(ctx, registry);
            JS_FreeValue(ctx, *pis);
            *pis = JS_NULL;
            return JS_ThrowDOMException(ctx, "NotSupportedError",
                                        "an element creation was given a custom element registry that is "
                                        "neither scoped nor this document's");
        }
    }
    return registry;
}

typedef struct {
    uint8_t phase;      /* the construct request's own cursor */
    JSValue cb[1];      /* [ctor] */
    JSValue def;        /* step 3's definition (owned) */
    /* The element made before step 3's lookup, which reads it. It is the answer unless a constructor returns
       one. Owned. */
    JSValue el;
    JSValue local;      /* the local name (owned), for step 5.1.4.8 */
    JSValue result;     /* what the page's constructor answered (owned) */
    JSValue exc;        /* step 5.1.4's caught exception (owned) */
    /* Step 5.1.1's C, held across the construct because a `define` may replace the definition's entry
       meanwhile. Owned. */
    JSValue ctor;
    /* Whether the active custom element constructor map holds this creation's entry. The construct asserts it:
       HTML §3.2.3 "HTML element constructors" step 3 reads the registry there. */
    uint8_t entered;
    ReportExceptionWork rw;
    /* HTML §4.13.5's upgrade, for a customized built-in element (step 4.3). */
    CeUpgrade up;
} DocCreateElState;

static void doc_create_el_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DocCreateElState *s = st;
    v->val(ctx, &s->cb[0]);
    v->val(ctx, &s->def);
    v->val(ctx, &s->el);
    v->val(ctx, &s->local);
    v->val(ctx, &s->result);
    v->val(ctx, &s->exc);
    v->val(ctx, &s->ctor);
    report_exception_work_visit(ctx, &s->rw, v);
    custom_elements_upgrade_visit(ctx, &s->up, v);
}

/* DOM §4.9's restore of the active custom element constructor map, which is a stack here. It runs on every live
   exit after the entry was made. */
static void dce_restore(JSContext *ctx, DocCreateElState *s)
{
    DCHECK(s->entered, "DOM §4.9's restore of the active custom element constructor map ran for a creation that "
                       "did not set it, or ran twice");
    custom_elements_active_ctor_leave(ctx, s->ctor);
    s->entered = 0;
}

static int js_doc_create_element_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                      JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DocCreateElState *s = st;
    int r;

    if (hdr->stage == DCE_LOOKUP) {
        JSValue registry, is;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Every owned field before the first thing that can throw: the failure path runs the visit over them. */
        s->cb[0] = s->def = s->el = s->local = s->result = s->exc = s->ctor = JS_UNDEFINED;
        s->entered = 0;
        report_exception_work_start(&s->rw);
        custom_elements_upgrade_init(&s->up);
        /* §4.5 step 3, whatever the local name. */
        registry = flatten_creation_options(ctx, hdr->this_val, argc > 1 ? argv[1] : JS_UNDEFINED, &is);
        if (JS_IsException(registry)) return -1;      /* `is` is JS_NULL on that exit and owns nothing */
        /* Step 1 over an unknown name forks: it is valid, or an InvalidCharacterError. The state is complete
           here, and a re-entry comes back to this point having done nothing twice. */
        if (concolic_is(argv[0])) {
            JSValue ex = concolic_example(ctx, argv[0]);
            int real = JS_IsString(ex) ? !doc_string_is_valid_local_name(ctx, ex) : JS_OUTCOME_REAL_UNSTATED;
            int rc, arm = 0;

            JS_FreeValue(ctx, ex);
            JS_FreeValue(ctx, registry);
            JS_FreeValue(ctx, is);
            rc = step_fork_run(ctx, hdr, argv[0], DCE_NAME_OP, 2, real, &arm);
            if (rc)
                return rc;
            DCHECKF(arm == 0 || arm == 1, "createElement's step 1 fork answered completion %d", arm);
            if (arm == 1) {
                JS_ThrowDOMException(ctx, "InvalidCharacterError", "not a valid element local name");
                return -1;
            }
            *presult = js_doc_create_element(ctx, hdr->this_val, argc, argv, 0);
            return JS_IsException(*presult) ? -1 : 0;
        }
        /* An unknown `is` is looked up by its example. */
        if (concolic_is(is)) {
            JSValue ex = concolic_example(ctx, is);

            if (JS_IsString(ex)) {
                JS_FreeValue(ctx, is);
                is = ex;
            } else {
                /* Without one it stays unknown. Null would say that the element is no customized built-in;
                   custom_elements.c's readers of the bytes have residuals of their own. */
                JS_FreeValue(ctx, ex);
            }
        }
        /* Create an element internal, before step 3's lookup, which reads the registry, the namespace and the
           names off an element. */
        s->el = js_doc_create_element(ctx, hdr->this_val, argc, argv, 0);
        if (JS_IsException(s->el)) {
            s->el = JS_UNDEFINED;
            JS_FreeValue(ctx, registry);
            JS_FreeValue(ctx, is);
            return -1;
        }
        custom_elements_node_associate_registry(ctx, s->el, registry);
        /* The is value, before the lookup's step 4 reads it. That entry also applies step 6.3's test of the
           namespace. */
        if (JS_IsString(is) || concolic_is(is)) {
            lxb_dom_node_t *made = node_of(s->el);
            size_t ilen = 0;
            const char *iv;

            DCHECK(made != NULL && made->type == LXB_DOM_NODE_TYPE_ELEMENT,
                   "DOM §4.9 create an element internal answered with something that is not an element, and "
                   "the is value about to be written is a fact about an ELEMENT — the cast below would "
                   "otherwise read another node kind's struct as one");
            /* A known value goes as bytes. An unknown one goes as itself, since a conversion would store its
               shape as a plausible string. */
            if (concolic_is(is)) {
                custom_elements_created_with_is_value(lxb_dom_interface_element(made), NULL, 0, is);
            } else {
                iv = JS_ToCStringLen(ctx, &ilen, is);
                if (!iv) { JS_FreeValue(ctx, registry); JS_FreeValue(ctx, is); return -1; }
                custom_elements_created_with_is_value(lxb_dom_interface_element(made), iv, ilen, JS_UNDEFINED);
                JS_FreeCString(ctx, iv);
            }
        }
        JS_FreeValue(ctx, is);
        s->def = custom_elements_definition_lookup_for_element(ctx, s->el);   /* §4.9 step 3 */
        if (!JS_IsObject(s->def)) {                  /* §4.9 step 6: not a custom element */
            JS_FreeValue(ctx, registry);
            *presult = s->el;
            s->el = JS_UNDEFINED;
            return 0;
        }
        /* §4.9 step 4: a customized built-in element, whose element this stage has made already. It is upgraded
           and not constructed, and HTML §4.13.5 enters and restores its own map entry, so steps 5.1.1 to 5.1.3
           are not for it. */
        if (custom_elements_definition_is_customized_builtin(ctx, s->def)) {
            JS_FreeValue(ctx, registry);
            STEP_GOTO(hdr->stage, DCE_UPGRADE, &s->phase, NULL);
            goto upgrade;
        }
        /* Step 5.1.1. */
        s->ctor = custom_elements_definition_constructor(ctx, s->def);
        /* Steps 5.1.2 and 5.1.3: how HTML §3.2.3 "HTML element constructors" step 3 finds the registry of the
           element that `super()` makes. */
        custom_elements_active_ctor_enter(ctx, s->ctor, registry);
        s->entered = 1;
        JS_FreeValue(ctx, registry);
        /* The name that step 5.1.4.8 compares with. */
        s->local = JS_DupValue(ctx, argv[0]);
        STEP_GOTO(hdr->stage, DCE_CONSTRUCT, &s->phase, NULL);
    }
upgrade:
    /* Step 4.3's catching list: HTML §4.13.5 "Upgrades", run now rather than queued, since
       synchronousCustomElements is true. */
    if (hdr->stage == DCE_UPGRADE) {
        JSValue thrown = JS_UNDEFINED;

        r = custom_elements_upgrade_run(ctx, &s->up, s->el, s->def, cb_result, out_cb, out_argc, &thrown);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;                          /* parked inside §4.13.5 step 10.3's Construct */
        if (!JS_IsUndefined(thrown)) {
            s->exc = thrown;
            STEP_GOTO(hdr->stage, DCE_UP_REPORT, &s->phase, NULL);
        } else {
            /* Step 7: the element this stage made. */
            *presult = s->el;
            s->el = JS_UNDEFINED;
            return 0;
        }
    }
    if (hdr->stage == DCE_UP_REPORT) {
        /* Step 4.3's threw-list. The answer is the element being upgraded, in the state "failed", and not an
           HTMLUnknownElement. */
        r = report_exception_run(ctx, &s->rw, s->exc, cb_result, out_cb, out_argc);
        if (r > 0) return r;                          /* parked inside the `error` event's own dispatch */
        JS_FreeValue(ctx, s->exc);
        s->exc = JS_UNDEFINED;
        DCHECK(JS_IsObject(s->el),
               "DOM §4.9 step 4.3's threw-list has no element to set a custom element state on — step 4.2's "
               "element is created before step 3's lookup and held for exactly these two exits, so a report "
               "reached without one came from a stage that never made it");
        custom_elements_mark_failed(ctx, s->el);
        *presult = s->el;
        s->el = JS_UNDEFINED;
        return 0;
    }
    if (hdr->stage == DCE_CONSTRUCT) {
        /* Step 5.1.4.1. C comes from the state, so step 5.1.6 restores the entry it was entered under. */
        JSValue made = JS_UNDEFINED;

        DCHECK(s->entered, "DOM §4.9 step 5.1.4 was reached without steps 5.1.2-5.1.3 — the Construct below is "
                           "what that pair brackets, so an unentered map means HTML §3.2.3 \"HTML element "
                           "constructors\" step 3 is about to answer out of the document's registry for a "
                           "creation that may have named a scoped one");
        r = step_construct_run(ctx, &s->phase, STEP_CB(s->cb), s->ctor, 0, NULL, cb_result, &made,
                               out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;                          /* parked on the page's constructor */
        /* Step 5.1.4's catch: thrown at once, or delivered as JS_EXCEPTION. */
        if (r < 0 || JS_IsException(made)) {
            JS_FreeValue(ctx, made);
            s->exc = JS_GetException(ctx);
            STEP_GOTO(hdr->stage, DCE_REPORT, &s->phase, NULL);
            goto report;
        }
        s->result = made;
        STEP_GOTO(hdr->stage, DCE_CHECKS, &s->phase, NULL);
    }
    if (hdr->stage == DCE_CHECKS) {
        size_t len = 0;
        const char *local = JS_ToCStringLen(ctx, &len, s->local);
        Document *d = doc_receiver(ctx, hdr->this_val);

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        if (!local || !d) { if (local) JS_FreeCString(ctx, local); dce_restore(ctx, s); return -1; }
        r = custom_elements_created_check(ctx, s->result,
                                          lxb_dom_interface_document(d->dom), local, len);
        JS_FreeCString(ctx, local);
        /* The checks are inside the catch too. */
        if (r < 0) {
            s->exc = JS_GetException(ctx);
            STEP_GOTO(hdr->stage, DCE_REPORT, &s->phase, NULL);
            goto report;
        }
        dce_restore(ctx, s);
        *presult = s->result;
        s->result = JS_UNDEFINED;
        return 0;
    }
report:
    DCHECK(hdr->stage == DCE_REPORT, "document.createElement resumed into a stage DOM §4.9 does not have");
    r = report_exception_run(ctx, &s->rw, s->exc, cb_result, out_cb, out_argc);
    if (r > 0) return r;                              /* parked inside the `error` event's own dispatch */
    JS_FreeValue(ctx, s->exc);
    s->exc = JS_UNDEFINED;
    /* Step 5.1.4's failure arm: an element with the requested name that implements HTMLUnknownElement. */
    {
        /* The element the lookup stage made, with the registry this step names. */
        JSValue el = s->el;
        JSValue proto;

        s->el = JS_UNDEFINED;
        DCHECK(JS_IsObject(el), "DOM §4.9 step 5.1.4's failure arm has no element to answer with — the element "
                                "is created before step 3's lookup precisely so this arm and step 6 share one, "
                                "and a report reached without one came from a stage that never made it");
        proto = html_unknown_element_proto(ctx);
        JS_SetPrototype(ctx, el, proto);
        JS_FreeValue(ctx, proto);
        custom_elements_mark_failed(ctx, el);
        *presult = el;
    }
    dce_restore(ctx, s);
    return 0;
}

static const IdlStepDecl DOC_CREATE_EL_STEP = {
    js_doc_create_element_step, sizeof(DocCreateElState), doc_create_el_visit, NULL,
    "DOM §4.5 Document.createElement, over §4.9 create an element", DCE_STEPS,
    /* The construct's exception is this algorithm's value. */
    .catches_abrupt = 1
};

/* DOM §4.9's create an element internal in this realm's document, where HTML §3.2.3 step 9.2 creates. The
   member above creates in its receiver's. */
JSValue document_create_element_internal(JSContext *ctx, const char *local, size_t len)
{
    /* In the HTML namespace, the only one a custom element name is for. The callers pass a name already in
       lowercase, which is asserted, since §4.5 step 2's folding is not done here. */
    lxb_dom_element_t *el;
    size_t i;

    for (i = 0; i < len; i++)
        DCHECK(!(local[i] >= 'A' && local[i] <= 'Z'),
               "DOM §4.5 step 2's ASCII-lowercase fold is not performed here, and a local name carrying an "
               "ASCII upper alpha reached it — every caller is required to pass a name that is already folded");
    el = document_create_element_html(lxb_dom_interface_document(doc_here(ctx)->dom), local, len);

    dom_cow_note_created(lxb_dom_interface_node(el));   /* this flow made it: the delta owns it */
    return element_wrap(ctx, el);
}

/* The bytes of a DOMString a factory puts in the tree. An unknown gives its shape, which is what such a node
   carries (node.c's js_cd_set_data does the same). `*owned` says whether the caller frees the string. */
static const char *doc_domstring_bytes(JSContext *ctx, JSValueConst v, size_t *len, int *owned)
{
    const char *s;

    *owned = 0;
    if (concolic_is(v)) {
        s = concolic_shape_c(v);
        DCHECK(s != NULL, "a concolic value answered no display shape to a node factory — concolic_shape_c is "
                          "declared to answer for every concolic, so a NULL here is a value that passed "
                          "concolic_is and cannot say what it is");
        *len = s ? strlen(s) : 0;
        return s ? s : "";
    }
    *owned = 1;
    return JS_ToCStringLen(ctx, len, v);
}

/* §4.5's createTextNode and, below, createComment. */
static JSValue js_doc_create_text(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    const char *s;
    size_t len = 0;
    int owned = 0;
    lxb_dom_text_t *t;
    Document *d = doc_receiver(ctx, this_val);

    if (!d) return JS_EXCEPTION;
    s = doc_domstring_bytes(ctx, argc >= 1 ? argv[0] : JS_UNDEFINED, &len, &owned);
    if (!s) return JS_EXCEPTION;
    t = lxb_dom_document_create_text_node(lxb_dom_interface_document(d->dom), (const lxb_char_t *)s, len);
    dom_cow_note_created(t ? lxb_dom_interface_node(t) : NULL);   /* this flow made it */
    if (owned) JS_FreeCString(ctx, s);
    DCHECK(t != NULL, "createTextNode produced no node — a page building its DOM would silently build nothing");
    return node_wrap(ctx, lxb_dom_interface_node(t));
}

/* §4.5's `new Document()`: no tree, URL about:blank, content type application/xml, type xml. It is no XMLDocument. */
static JSValue js_doc_ctor(JSContext *ctx, JSValueConst new_target, int argc, JSValueConst *argv, int magic)
{
    lxb_html_document_t *dom;

    (void)new_target; (void)argc; (void)argv; (void)magic;
    dom = dom_document_create();
    CHECK(dom != NULL, "new Document(): OOM building a second Document");
    /* document_new takes the origin from the constructing realm's document. */
    return document_new(ctx, dom, "about:blank", DOCUMENT_IFACE_DOCUMENT,
                        document_kind(/*is_xml*/true, "application/xml"));
}

/* §4.5's createCDATASection and createProcessingInstruction, once their tests over unknown strings are decided.
   The second is node.c's create a processing instruction node, in the receiver's document. magic 0 =
   createCDATASection, 1 = createProcessingInstruction. */
static JSValue doc_create_xml_node(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic, bool target_decided, bool data_decided)
{
    Document *d = doc_receiver(ctx, this_val);
    lxb_dom_document_t *dom;
    const char *data, *target = NULL;
    size_t dlen = 0, tlen = 0;
    lxb_dom_cdata_section_t *c;
    lxb_dom_node_t *made = NULL;
    JSValue r;

    if (!d) return JS_EXCEPTION;
    dom = lxb_dom_interface_document(d->dom);
    DCHECK(argc >= (magic == 0 ? 1 : 2),
           "a §4.5 XML node factory reached its body short of its declared arguments — both declare every "
           "position REQUIRED, so Web IDL §3.6 Overload resolution algorithm's arity check has already thrown "
           "for a call that passed fewer");
    if (magic == 1) {
        /* The second has no refusal of an HTML document. */
        target = JS_ToCStringLen(ctx, &tlen, argv[0]);
        if (!target) return JS_EXCEPTION;
        data = JS_ToCStringLen(ctx, &dlen, argv[1]);
        if (!data) { JS_FreeCString(ctx, target); return JS_EXCEPTION; }
        r = node_pi_create_decided(ctx, dom, target, tlen, data, dlen, target_decided, data_decided);
        JS_FreeCString(ctx, data);
        JS_FreeCString(ctx, target);
        return r;
    }
    /* Step 1. §4.5 defines an HTML document over the type, not the content type. */
    if (!d->is_xml)
        return JS_ThrowDOMException(ctx, "NotSupportedError", "an HTML document has no CDATA sections");
    data = JS_ToCStringLen(ctx, &dlen, argv[0]);
    if (!data) return JS_EXCEPTION;
    /* Step 2, over the whole length, since a DOMString may hold a U+0000. */
    if (!data_decided && dlen >= 3 && memmem(data, dlen, "]]>", 3) != NULL) {
        JS_FreeCString(ctx, data);
        return JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                    "a CDATA section cannot contain \"]]>\"");
    }
    c = lxb_dom_document_create_cdata_section(dom, (const lxb_char_t *)data, dlen);
    CHECK(c != NULL, "createCDATASection: the Lexbor node allocation failed");
    made = lxb_dom_interface_node(c);
    dom_cow_note_created(made);   /* this flow made it; detached until the page inserts it */
    JS_FreeCString(ctx, data);
    r = node_wrap(ctx, made);
    return r;
}

/* The two factories as the page calls them. Each test of a string forks when the string is unknown: the target
   against XML's Name and the data against `?>`, or the data against `]]>`. A passing arm makes the node over
   the unknown's shape. createCDATASection's refusal of an HTML document reads no string and comes first. */
#define XN_ALGORITHM "DOM §4.5 Interface Document createCDATASection / createProcessingInstruction"
#define XN_STAGES(X)                                                                                         \
    X(XN_TARGET, "DOM §4.13 create a processing instruction node step 1 (the target matches XML's Name)")     \
    X(XN_DATA,   "DOM §4.13 step 2 / §4.5 createCDATASection step 2 (the data contains the closing sequence)") \
    X(XN_CREATE, XN_ALGORITHM " (create the node)")
enum { IDL_STEP_STAGE_BASE(XN_STAGES) XN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const XN_STEPS[] = { XN_STAGES(JS_STEP_STAGE_LABEL) NULL };
#define XN_TARGET_OP "DOM §4.13 create a processing instruction node step 1 (target matches the XML Name production)"
static const char *const XN_DATA_OP[2] = {
    "DOM §4.5 createCDATASection step 2 (data contains ]]>)",
    "DOM §4.13 create a processing instruction node step 2 (data contains ?>)",
};

typedef struct { bool target_decided, data_decided; } XnState;   /* the passing arms taken; nothing owned */
static void xn_visit(JSContext *ctx, void *state, JSStepVisit *v) { (void)ctx; (void)state; (void)v; }

/* Which completion a test reaches on the unknown's example: 0 passes, 1 throws. */
static int xn_real(JSContext *ctx, JSValueConst v, bool target, int magic)
{
    JSValue ex = concolic_example(ctx, v);
    int real = JS_OUTCOME_REAL_UNSTATED;

    if (JS_IsString(ex)) {
        size_t len = 0;
        const char *b = JS_ToCStringLen(ctx, &len, ex);

        CHECK(b != NULL, "an XML node factory could not read the bytes of a string it was handed");
        if (target)
            real = xml_name_is_name(b, len) ? 0 : 1;
        else if (magic == 0)
            real = (len >= 3 && memmem(b, len, "]]>", 3) != NULL) ? 1 : 0;
        else
            real = (len >= 2 && memmem(b, len, "?>", 2) != NULL) ? 1 : 0;
        JS_FreeCString(ctx, b);
    }
    JS_FreeValue(ctx, ex);
    return real;
}

static int js_doc_create_xml_node_step(JSContext *ctx, JSStepHdr *hdr, void *state, int argc,
                                       JSValueConst *argv, JSValue cb_result, JSValue *presult,
                                       JSValue **out_cb, int *out_argc)
{
    XnState *s = state;
    int magic = idl_step_magic(hdr), di = magic == 0 ? 0 : 1, rc, arm = 0;
    JSValueConst a2[2];
    JSValue shapes[2] = { JS_UNDEFINED, JS_UNDEFINED }, r;
    int i;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(magic == 0 || magic == 1, "an XML node factory was declared with a magic this file does not name");
    DCHECK(argc == di + 1, "an XML node factory reached its body with an argument count its declaration does not produce");
    if (hdr->stage == XN_TARGET) {
        Document *d = doc_receiver(ctx, hdr->this_val);

        if (!d) return JS_STEP_ABRUPT;
        if (magic == 0 && !d->is_xml) {   /* createCDATASection step 1, before the string it tests */
            JS_ThrowDOMException(ctx, "NotSupportedError", "an HTML document has no CDATA sections");
            return JS_STEP_ABRUPT;
        }
        if (magic == 1 && concolic_is(argv[0])) {
            rc = step_fork_run(ctx, hdr, argv[0], XN_TARGET_OP, 2, xn_real(ctx, argv[0], true, magic), &arm);
            if (rc)
                return rc;
            if (arm != 0) {
                JS_ThrowDOMException(ctx, "InvalidCharacterError",
                                     "a processing instruction target must match the XML Name production");
                return JS_STEP_ABRUPT;
            }
            s->target_decided = true;
        }
        hdr->stage = XN_DATA;
    }
    if (hdr->stage == XN_DATA) {
        if (concolic_is(argv[di])) {
            rc = step_fork_run(ctx, hdr, argv[di], XN_DATA_OP[magic], 2, xn_real(ctx, argv[di], false, magic), &arm);
            if (rc)
                return rc;
            if (arm != 0) {
                JS_ThrowDOMException(ctx, "InvalidCharacterError", "the data contains the node's closing sequence");
                return JS_STEP_ABRUPT;
            }
            s->data_decided = true;
        }
        hdr->stage = XN_CREATE;
    }
    DCHECK(hdr->stage == XN_CREATE, "an XML node factory resumed into a stage its declaration does not have");
    /* An unknown string the arms decided stands as its shape, a real string. */
    for (i = 0; i <= di; i++) {
        if (concolic_is(argv[i])) {
            const char *sh = concolic_shape_c(argv[i]);

            DCHECK(sh != NULL, "an unknown string answered no display shape");
            shapes[i] = JS_NewString(ctx, sh);
            CHECK(!JS_IsException(shapes[i]), "an XML node factory could not make a string of a shape");
            a2[i] = shapes[i];
        } else {
            a2[i] = argv[i];
        }
    }
    r = doc_create_xml_node(ctx, hdr->this_val, argc, a2, magic, s->target_decided, s->data_decided);
    JS_FreeValue(ctx, shapes[0]);
    JS_FreeValue(ctx, shapes[1]);
    if (JS_IsException(r))
        return JS_STEP_ABRUPT;
    *presult = r;
    return JS_STEP_DONE;
}

static const IdlStepDecl XN_DECL = {
    js_doc_create_xml_node_step, sizeof(XnState), xn_visit, NULL, XN_ALGORITHM, XN_STEPS, 0, NULL
};

static JSValue js_doc_create_comment(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    const char *s;
    size_t len = 0;
    int owned = 0;
    lxb_dom_comment_t *c;
    Document *d = doc_receiver(ctx, this_val);

    if (!d) return JS_EXCEPTION;
    s = doc_domstring_bytes(ctx, argc >= 1 ? argv[0] : JS_UNDEFINED, &len, &owned);
    if (!s) return JS_EXCEPTION;
    c = lxb_dom_document_create_comment(lxb_dom_interface_document(d->dom), (const lxb_char_t *)s, len);
    dom_cow_note_created(c ? lxb_dom_interface_node(c) : NULL);   /* this flow made it */
    if (owned) JS_FreeCString(ctx, s);
    DCHECK(c != NULL, "createComment produced no node — a page building its DOM would silently build nothing");
    return node_wrap(ctx, lxb_dom_interface_node(c));
}

/* §4.5's internal createElementNS steps. core/dom/names.c validates and extracts, with an element's rules. */
static JSValue js_doc_create_element_ns(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    const char *ns = NULL, *qname;
    size_t ns_len = 0, qname_len = 0;
    DomQName qn;
    lxb_dom_element_t *el;
    Document *d = doc_receiver(ctx, this_val);
    JSValue r;

    if (!d) return JS_EXCEPTION;
    if (argc < 2) return JS_ThrowTypeError(ctx, "createElementNS requires a namespace and a qualified name");
    if (!JS_IsNull(argv[0]) && !JS_IsUndefined(argv[0])) {
        ns = JS_ToCStringLen(ctx, &ns_len, argv[0]);
        if (!ns) return JS_EXCEPTION;
    }
    /* With their lengths: §1.4 decides about a U+0000. */
    qname = JS_ToCStringLen(ctx, &qname_len, argv[1]);
    if (!qname) { if (ns) JS_FreeCString(ctx, ns); return JS_EXCEPTION; }

    if (!dom_validate_and_extract(ctx, ns, ns_len, qname, qname_len, DOM_NAME_ELEMENT, &qn)) {
        if (ns) JS_FreeCString(ctx, ns);
        JS_FreeCString(ctx, qname);
        return JS_EXCEPTION;          /* the DOMException §1.4's step names is already thrown */
    }
    /* Not lxb_dom_element_create, whose name tables fold case. */
    el = element_create_ns(lxb_dom_interface_document(d->dom),
                           qn.ns, qn.ns_len, qn.local, qn.local_len, qn.prefix, qn.prefix_len);
    /* The caller notes it, not element_create_ns: §4.4's clone notes only the root of what it creates. */
    dom_cow_note_created(lxb_dom_interface_node(el));
    if (ns) JS_FreeCString(ctx, ns);
    JS_FreeCString(ctx, qname);
    r = element_wrap(ctx, el);
    return r;
}

/* DOM §4.5 createElementNS as the page calls it. An unknown qualified name forks over what §1.4's validate and
   extract can answer: an element, an InvalidCharacterError or a NamespaceError, each possible under every
   namespace. The element arm derives from the name, and its example is the element that the name's example
   creates. */

/* Named residual. Not covered: an unknown namespace beside the name, and the names of §4.5.1's createDocument
   and createDocumentType. Next diff builds: the same fork at each, over dom_qname_outcome or the entry's own
   test. Absence shows as: a @WHY that names ToString over unknown external input at one of them. */
#define CEN_ALGORITHM "DOM §4.5 Interface Document createElementNS(namespace, qualifiedName)"
#define CEN_OP "DOM §1.4 validate and extract a namespace and qualifiedName"
#define CEN_STAGES(X) X(CEN_CREATE, CEN_ALGORITHM " (the internal createElementNS steps)")
enum { IDL_STEP_STAGE_BASE(CEN_STAGES) CEN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CEN_STEPS[] = { CEN_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { int unused; } CenState;   /* the header holds the fork's request */
static void cen_visit(JSContext *ctx, void *state, JSStepVisit *v) { (void)ctx; (void)state; (void)v; }

/* Which completion the name's example reaches, for step_fork_run's `real`. */
static int cen_real(JSContext *ctx, JSValueConst ns_v, JSValueConst name)
{
    JSValue ex = concolic_example(ctx, name);
    const char *ns = NULL, *q, *why = NULL;
    size_t ns_len = 0, q_len = 0;
    DomQName qn;
    int real = JS_OUTCOME_REAL_UNSTATED;

    if (JS_IsString(ex)) {
        if (!JS_IsNull(ns_v) && !JS_IsUndefined(ns_v)) ns = JS_ToCStringLen(ctx, &ns_len, ns_v);
        q = JS_ToCStringLen(ctx, &q_len, ex);
        CHECK(q != NULL && (ns != NULL || JS_IsNull(ns_v) || JS_IsUndefined(ns_v)),
              "createElementNS could not read the bytes of a string it was handed");
        real = (int)dom_qname_outcome(ns, ns_len, q, q_len, DOM_NAME_ELEMENT, &qn, &why);
        JS_FreeCString(ctx, q);
        if (ns) JS_FreeCString(ctx, ns);
    }
    JS_FreeValue(ctx, ex);
    return real;
}

static JSValue js_doc_create_element_ns(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                        int magic);

static int js_doc_create_element_ns_step(JSContext *ctx, JSStepHdr *hdr, void *state, int argc,
                                         JSValueConst *argv, JSValue cb_result, JSValue *presult,
                                         JSValue **out_cb, int *out_argc)
{
    JSValue r;

    (void)state; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == CEN_CREATE, "createElementNS resumed into a stage its declaration does not have");
    DCHECK(argc == 2, "createElementNS reached its body with an argument count its declaration does not produce");
    if (concolic_is(argv[1])) {
        int rc, arm = 0;
        JSValue ex, made = JS_UNDEFINED;

        DCHECK(!concolic_is(argv[0]),
               "createElementNS was handed an unknown namespace beside an unknown qualified name — the "
               "completion then depends on both, so build the fork over the pair (concolic_new_rel) here");
        rc = step_fork_run(ctx, hdr, argv[1], CEN_OP, DOM_QNAME_OUTCOMES, cen_real(ctx, argv[0], argv[1]), &arm);
        if (rc)
            return rc;
        DCHECKF(arm >= 0 && arm < DOM_QNAME_OUTCOMES, "createElementNS's fork answered completion %d", arm);
        if (arm != DOM_QNAME_VALID) {
            JS_ThrowDOMException(ctx, dom_qname_outcome_exception((DomQNameOutcome)arm),
                                 "the qualified name is not one validate and extract accepts");
            return JS_STEP_ABRUPT;
        }
        ex = concolic_example(ctx, argv[1]);
        if (JS_IsString(ex) && cen_real(ctx, argv[0], argv[1]) == DOM_QNAME_VALID) {
            JSValueConst a2[2];

            a2[0] = argv[0];
            a2[1] = ex;
            made = js_doc_create_element_ns(ctx, hdr->this_val, 2, a2, 0);
            CHECK(!JS_IsException(made), "createElementNS refused a qualified name validate and extract accepted");
        }
        JS_FreeValue(ctx, ex);
        *presult = concolic_builtin_hook(ctx, argv[1], "createElementNS", made);
        return JS_STEP_DONE;
    }
    r = js_doc_create_element_ns(ctx, hdr->this_val, argc, argv, 0);
    if (JS_IsException(r))
        return JS_STEP_ABRUPT;
    *presult = r;
    return JS_STEP_DONE;
}

static const IdlStepDecl CEN_DECL = {
    js_doc_create_element_ns_step, sizeof(CenState), cen_visit, NULL, CEN_ALGORITHM, CEN_STEPS, 0, NULL
};

/* See document.h. */
JSValue document_create_element_ns(JSContext *ctx, JSValueConst doc, int argc, JSValueConst *argv)
{
    return js_doc_create_element_ns(ctx, doc, argc, argv, 0);
}

/* §4.5's adoptNode, over node_remove.h's and node_adopt.h's machines. It runs in the receiver document's realm:
   adopt step 3 makes wrappers and reads records of the document adopted into. */
#define DOC_ADOPT_STAGES(X) \
    X(DAN_CHECK,  "DOM §4.5 adoptNode steps 1-2 (a Document or a shadow root is refused)") \
    NODE_REMOVE_ALGO_STAGES(X, DAN_RM, "DOM §4.5 adoptNode step 3 → adopt step 2") \
    X(DAN_ADOPT,  "DOM §4.5 adoptNode step 3 → adopt step 1 and step 3's condition") \
    X(DAN_WALK,   "DOM §4.5 adoptNode step 3 → adopt step 3 (one shadow-including inclusive descendant per step)") \
    X(DAN_RETURN, "DOM §4.5 adoptNode step 4 (return node)")
enum { IDL_STEP_STAGE_BASE(DOC_ADOPT_STAGES) DOC_ADOPT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DOC_ADOPT_STEPS[] = { DOC_ADOPT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    NodeRemoveState rm;
    NodeAdoptState adopt;
} DocAdoptState;

static void doc_adopt_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    node_adopt_visit(ctx, &((DocAdoptState *)st)->adopt, v);
}

static int js_doc_adopt_node(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DocAdoptState *s = st;
    Document *d = doc_receiver(ctx, hdr->this_val);
    lxb_dom_node_t *n;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    if (!d) return JS_STEP_ABRUPT;
    DCHECK(argc == 1, "adoptNode reached its body without its declared argument");
    n = node_of(argv[0]);
    DCHECK(n != NULL, "adoptNode was handed something that is not a Node — the declaration brands it");
    STEP_DISPATCH(DOC_ADOPT_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DAN_CHECK);
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) {                               /* step 1 */
        JS_ThrowDOMException(ctx, "NotSupportedError", "a Document cannot be adopted");
        return JS_STEP_ABRUPT;
    }
    if (shadow_root_is(n)) {                                                    /* step 2 */
        JS_ThrowDOMException(ctx, "HierarchyRequestError", "a shadow root cannot be adopted");
        return JS_STEP_ABRUPT;
    }
    if (n->parent) {                                                            /* step 3: adopt step 2 */
        node_remove_start(hdr, &s->rm, n, /*suppress_observers*/ false, DAN_RM_RANGES, DAN_ADOPT);
        return JS_STEP_YIELD;
    }
    hdr->stage = DAN_ADOPT;
    return JS_STEP_YIELD;

    NODE_REMOVE_ALGO_STAGES(JS_STEP_STAGE_ARM, DAN_RM, "")
    return node_remove_run(ctx, hdr, &s->rm, DAN_RM_RANGES);

    STEP_ARM(DAN_ADOPT);
    node_adopt_start(d->realm, &s->adopt, n, lxb_dom_interface_document(d->dom));
    hdr->stage = DAN_WALK;
    return JS_STEP_YIELD;

    STEP_ARM(DAN_WALK);
    if (node_adopt_step(d->realm, &s->adopt)) return JS_STEP_YIELD;
    hdr->stage = DAN_RETURN;
    return JS_STEP_YIELD;

    STEP_ARM(DAN_RETURN);
    *presult = JS_DupValue(ctx, argv[0]);                                      /* step 4 */
    return JS_STEP_DONE;
}

static const IdlStepDecl DOC_ADOPT_STEP = {
    js_doc_adopt_node, sizeof(DocAdoptState), doc_adopt_visit, NULL,
    "DOM §4.5 Document.adoptNode (over §4.5 adopt)", DOC_ADOPT_STEPS
};

/* §4.5's importNode: node_clone_run's machine with the receiver as the document. It refuses a document or a
   shadow root (step 1) and a registry that is neither scoped nor the receiver's (step 5.3). */
#define DIN_STAGES(X) \
    X(DIN_CHECK, "DOM §4.5 importNode steps 1-6 (refuse a document or a shadow root, then resolve `subtree` " \
                 "and `registry` from the `(boolean or ImportNodeOptions)` union)") \
    NODE_CLONE_ALGO_STAGES(X, DIN, "DOM §4.5 importNode step 7") \
    X(DIN_RETURN, "DOM §4.5 importNode step 7 (return the `clone a node` result)")
enum { IDL_STEP_STAGE_BASE(DIN_STAGES) DIN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DIN_STEPS[] = { DIN_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void doc_import_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    node_clone_visit_state(ctx, st, v);
}

/* Steps 2 to 6: `subtree`, and the registry, the receiver's where the options name none. `*pregistry` is OWNED. True to go on,
   false with an exception live. */
static bool doc_import_options(JSContext *ctx, JSValueConst this_val, JSValueConst options, bool *psubtree, JSValue *pregistry)
{
    JSValue reg_v, registry, doc_reg;
    bool same;

    *psubtree = false;                                                 /* step 2: "Let subtree be false" */
    *pregistry = JS_NULL;
    /* Step 4. An omitted argument arrives here as false, so the import is shallow; a null is the dictionary
       arm, which is deep. */
    if (JS_IsBool(options)) {
        *psubtree = JS_ToBool(ctx, options) != 0;
        *pregistry = custom_elements_node_registry(ctx, this_val);     /* step 6 */
        return true;
    }
    if (concolic_is(options)) {
        DFAIL("DOM §4.5's importNode reached step 4 with UNKNOWN EXTERNAL INPUT that Web IDL §3.2.25 \"Union "
              "types\" placed on the BOOLEAN arm of `(boolean or ImportNodeOptions)`, and step 4 reads that "
              "boolean's VALUE: `true` is a deep import and `false` is one node, which are two different trees "
              "and therefore two worlds. The union's ARM was already forked by the conversion "
              "(IDL_BOOL_OR_DICT is IDL_CONCOLIC_FORKS); what is missing is the fork over the boolean's own "
              "TRUTH, and it is missing for every member that declares this row — CSSOM VIEW §6's "
              "scrollIntoView and HTML §4.12.4's togglePopover carry the same gap and say so. BUILD IT AT THE "
              "CONVERSION, not here: idl_args.c's plain IDL_BOOLEAN position already asks step_tobool_run at "
              "the BRANCH seam, keyed by the value's own branch identity, so `if (cfg.deep)` and "
              "`importNode(n, cfg.deep)` are ONE gate and one constraint entry — a fork asked in this body "
              "would file a second independent entry over one predicate. The arm that places the boolean is "
              "the IDL_BOOL_OR_DICT branch of idl_dict_walk_run's position loop");
        return false;
    }
    /* Step 5. Its sub-steps are siblings, so a null registry reaches step 5.3 and passes. */
    DCHECK(JS_IsObject(options),
           "§3.2.25's union placed something at importNode's `options` that is neither the boolean it converted "
           "nor the dictionary it built — the two member types are all the algorithm has, and a third value "
           "means the position is no longer declared IDL_BOOL_OR_DICT");
    /* Step 5.1. An unknown `selfOnly` was forked at the conversion. */
    *psubtree = !idl_dict_bool(ctx, options, "selfOnly");
    /* Step 5.2. */
    reg_v = idl_dict_get(ctx, options, "customElementRegistry");
    /* The brand of the member's declared type. It is tested after `selfOnly` was read, where a browser tests it
       before: core/dom/shadow_root.c's residual covers this member too. */
    if (!JS_IsUndefined(reg_v) && !custom_elements_is_registry(reg_v)) {
        JS_FreeValue(ctx, reg_v);
        JS_ThrowTypeError(ctx, "ImportNodeOptions's customElementRegistry is not a CustomElementRegistry");
        return false;
    }
    registry = reg_v;                                                  /* step 5.2; the reference moves */
    /* Step 5.3, over the receiver's registry. */
    if (JS_IsObject(registry) && !custom_elements_registry_is_scoped(ctx, registry)) {
        doc_reg = custom_elements_node_registry(ctx, this_val);
        same = JS_VALUE_GET_PTR(doc_reg) == JS_VALUE_GET_PTR(registry);
        JS_FreeValue(ctx, doc_reg);
        if (!same) {
            JS_FreeValue(ctx, registry);
            JS_ThrowDOMException(ctx, "NotSupportedError",
                                 "importNode was given a custom element registry that is neither scoped nor "
                                 "this document's");
            return false;
        }
    }
    *pregistry = JS_IsObject(registry) ? registry : custom_elements_node_registry(ctx, this_val);   /* step 6 */
    return true;
}

static int js_doc_import_node(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                              JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NodeCloneState *s = st;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);

    STEP_DISPATCH(DIN_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DIN_CHECK);
    {
        Document *d = doc_receiver(ctx, hdr->this_val);
        lxb_dom_node_t *n;
        JSValue registry;
        bool subtree;

        /* The receiver was branded before the arguments were converted. */
        if (!d) return JS_STEP_ABRUPT;
        DCHECK(argc == 2, "§4.5 declares `importNode(Node node, optional (boolean or ImportNodeOptions) "
                          "options = false)` — two positions, with the default materialized by the argument "
                          "machine — so a body seeing any other count is a declaration that grew without this");
        n = node_of(argv[0]);
        DCHECK(n != NULL, "importNode was handed something that is not a Node — the argument is an INTERFACE "
                          "type and the declaration brands it, so a non-Node is a TypeError before this body "
                          "runs");
        /* Step 1. */
        if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT || shadow_root_is(n)) {
            JS_ThrowDOMException(ctx, "NotSupportedError",
                                 n->type == LXB_DOM_NODE_TYPE_DOCUMENT
                                     ? "a Document cannot be imported"
                                     : "a shadow root cannot be imported");
            return JS_STEP_ABRUPT;
        }
        if (!doc_import_options(ctx, hdr->this_val, argv[1], &subtree, &registry))   /* steps 2-6 */
            return JS_STEP_ABRUPT;
        /* Step 7. */
        node_clone_start(hdr, s, n, lxb_dom_interface_document(d->dom), subtree, registry, DIN_ROOT, DIN_RETURN);
        return JS_STEP_YIELD;
    }

    /* Step 7's stages, named one by one, so that a stage added to NODE_CLONE_ALGO_STAGES needs an arm here. */
    STEP_ARM(DIN_ROOT);
    STEP_ARM(DIN_COPY);
    STEP_ARM(DIN_TEMPLATE);
    STEP_ARM(DIN_CHILDREN);
    STEP_ARM(DIN_SHADOW);
    STEP_ARM(DIN_LEAVE);
    return node_clone_run(ctx, hdr, s, DIN_ROOT);

    STEP_ARM(DIN_RETURN);
    DCHECK(s->copy != NULL, "`clone a node` finished without a copy — its step 7 is what sets the answer, and "
                            "the caller is only ever resumed from there");
    *presult = node_wrap(ctx, s->copy);
    return JS_STEP_DONE;
}

static const IdlStepDecl DOC_IMPORT_NODE_STEP = {
    js_doc_import_node, sizeof(NodeCloneState), doc_import_visit, NULL,
    "DOM §4.5 Document.importNode (over §4.4's `clone a node` concept)", DIN_STEPS
};

/* §4.5's `implementation`. */
static JSValue js_doc_implementation(JSContext *ctx, JSValueConst this_val, int magic)
{
    Document *d = doc_receiver(ctx, this_val);

    (void)magic;
    if (!d) return JS_EXCEPTION;
    DCHECK(JS_IsObject(d->impl),
           "a document answered for its `implementation` with no object — it is built WITH the document, so a "
           "document that has one and cannot say so came from neither document_install nor document_new");
    return JS_DupValue(ctx, d->impl);
}

/* The document element of the realm's document. NULL before the install, and once the page has removed its root. */
lxb_dom_node_t *document_root_node(JSContext *ctx)
{
    Document *d = doc_of(ctx);
    return d ? document_document_element_of(lxb_dom_interface_node(d->dom)) : NULL;
}

/* This realm's associated document, which is there when its document element is not. NULL when the realm never
   had one. */
lxb_dom_document_t *document_associated(JSContext *ctx)
{
    Document *d = doc_of(ctx);

    return d ? lxb_dom_interface_document(d->dom) : NULL;
}

/* HTML §2.4.3 "Document base URLs". core/html/html_base_element.c decides when §4.2.3 freezes one; the record
   stores it. */

/* The fallback base URL of a Document, against which §4.2.3 freezes a `<base href>`. Borrowed. */
const char *document_fallback_base_url_of(const lxb_dom_document_t *dom)
{
    const Document *d = doc_rec(dom);

    DCHECK(d != NULL, "§2.4.3's fallback base URL was asked of a document with no record — a tree that came "
                      "from neither document_install nor document_new has no address, no about base URL and "
                      "no way to answer");
    /* Step 1 asks how the document was made and not what its URL is; see the record's field. */
    if (d->is_iframe_srcdoc) {
        DCHECK(d->base.about != NULL,
               "§2.4.3 step 1's assert failed: an iframe srcdoc Document has a NULL about base URL. A srcdoc "
               "document has no address of its own to fall back to — every relative URL in it, and every "
               "`<base href>` it carries, would resolve against `about:srcdoc`, whose opaque path cannot be a "
               "base — so whoever created this Document must give it §7.4's about base URL (the srcdoc "
               "iframe's node document's base URL). core/frame/navigable.c asserts the same pairing at the "
               "one call every load converges on, where §4.8.5's resource and that base URL are both in hand");
        return d->base.about;
    }
    /* Step 2. A document made from a response has no about base URL, so it is spared the parse. */
    if (d->base.about) {
        UrlRecord u;
        bool about;

        url_record_init(&u);
        CHECK(url_parse(&u, d->addr->bytes, strlen(d->addr->bytes), NULL),
              "a document's own address is not a URL — §2.4.3 asks whether it MATCHES about:blank, which is a "
              "question about a URL record, and this record's address never parsed");
        /* A document made at about:blank whose address history.pushState has moved no longer matches. */
        about = url_matches_about(&u, "blank", /*query_must_be_null*/ false);
        url_record_free(&u);
        if (about) return d->base.about;
    }
    return d->addr->bytes;   /* step 3 */
}

/* The document base URL of a Document. Borrowed. */
const char *document_base_url_of(const lxb_dom_document_t *dom)
{
    const Document *d = doc_rec(dom);

    DCHECK(d != NULL, "§2.4.3's document base URL was asked of a document with no record");
    /* Step 1, then step 2. */
    if (!d->base.frozen_el) return document_fallback_base_url_of(dom);
    DCHECK(d->base.frozen != NULL && d->base.frozen[0] != '\0',
           "a document names a base element whose FROZEN BASE URL is absent or empty — §4.2.3's set the "
           "frozen base URL ends in either a serialized URL record or the document's fallback base URL, and "
           "neither is empty, so this pair was written by something that is not that algorithm");
    return d->base.frozen;
}

const char *document_base_url(JSContext *ctx)
{
    Document *d;

    /* HTML §10.2.6.2 Script settings for workers: a worker's API base URL is its global scope's url. */
    if (!doc_of(ctx)) return worker_env_of(ctx)->url;
    d = doc_here(ctx);
    DCHECK(d->addr->bytes[0] != '\0', "this realm's API base URL was read before its document was installed");
    return document_base_url_of(lxb_dom_interface_document(d->dom));
}

/* The address of this realm's active document (§4.5's `document.URL`), which a `<base href>` does not change. */
const char *document_url(JSContext *ctx)
{
    Document *d = doc_here(ctx);

    DCHECK(d->addr->bytes[0] != '\0', "this realm's document address was read before its document was installed");
    return d->addr->bytes;
}

const char *document_about_base_url(JSContext *ctx) { return doc_here(ctx)->base.about; }
bool document_is_iframe_srcdoc(JSContext *ctx) { return doc_here(ctx)->is_iframe_srcdoc; }

const char *document_creation_url(JSContext *ctx)
{
    Document *d = doc_here(ctx);

    DCHECK(d->creation != NULL && d->creation[0] != '\0',
           "an environment's creation URL was read of a document document_install did not install");
    return d->creation;
}

lxb_dom_element_t *document_frozen_base_element(const lxb_dom_document_t *dom)
{
    const Document *d = doc_rec(dom);

    DCHECK(d != NULL, "§4.2.3's frozen base element was asked of a document with no record");
    return d->base.frozen_el;
}

/* Stores §4.2.3's frozen base URL and its element. Both NULL is no `base` element with an `href`. */
void document_set_frozen_base_url(lxb_dom_document_t *dom, lxb_dom_element_t *el, const char *url)
{
    Document *d = doc_rec(dom);

    DCHECK(d != NULL, "§4.2.3's frozen base URL was set on a document with no record");
    DCHECK((el == NULL) == (url == NULL),
           "§4.2.3's frozen base URL was set with an element and no URL, or a URL and no element — the pair is "
           "one fact ('a base element … HAS a frozen base URL'), and a document that held half of it would "
           "either answer §2.4.3 step 2 with nothing or hold a base URL belonging to no element");
    DCHECK(url == NULL || url[0] != '\0',
           "§4.2.3's frozen base URL was set to the empty string — the algorithm ends in either a serialized "
           "URL record or the document's fallback base URL, and neither is ever empty");
    DCHECK(JS_IsObject(d->doc_obj),
           "§4.2.3's frozen base URL was set before the document's `document` object existed — the object is "
           "what owns the storage the flow's delta captures, so there would be nothing to keep the address "
           "alive for a parked flow");
    /* Two captures of one fact; a delta reverts both. */
    cow_capture_host_state(d->realm, d->doc_obj, &d->base.frozen_el, sizeof d->base.frozen_el);
    cow_capture_host_state(d->realm, d->doc_obj, &d->base.frozen, sizeof d->base.frozen);
    d->base.frozen_el = el;
    /* The old URL stays on the record's list, since a delta may name it. */
    d->base.frozen = url ? doc_addr_intern(d, url) : NULL;
    DCHECK((d->base.frozen_el == NULL) == (d->base.frozen == NULL),
           "§4.2.3's frozen base URL and the element it belongs to disagree about whether this document has "
           "one — they are captured as two entries and reverted as one fact, so a document holding half the "
           "pair has had one of them written outside this setter");
}

/* §7.4's about base URL has no setter: doc_rec_new takes it, because the parse asks for the base URL at the
   first `<base>` or `<iframe>` it inserts. */

/* DOM §4.5's encoding of this realm's active document. See document.h. */
int document_encoding(JSContext *ctx)
{
    Document *d = doc_here(ctx);

    DCHECK(d->encoding >= 0,
           "a document's encoding was read before the record carried one — DOM §4.5 gives every Document an "
           "encoding and doc_rec_new writes it, so a negative id is a record some other path built");
    return d->encoding;
}

/* The same of any Document: a form's node document need not be the realm's active one. */
int document_encoding_of(const lxb_dom_document_t *dom)
{
    const Document *d = doc_rec(dom);

    DCHECK(d != NULL, "DOM §4.5's encoding was asked of a document with no record");
    DCHECK(d->encoding >= 0,
           "a document's encoding was read before the record carried one — DOM §4.5 gives every Document an "
           "encoding and doc_rec_new writes it, so a negative id is a record some other path built");
    return d->encoding;
}

void document_state_x_frame_options(JSContext *ctx, char *const *values, size_t n)
{
    Document *d = doc_here(ctx);
    size_t i;

    DCHECK(!d->xfo_stated, "a Document's X-Frame-Options was stated twice — it is a fact about the one response "
                           "the Document was created from, stated by the operation that created it");
    DCHECK((values == NULL) == (n == 0), "a Document's X-Frame-Options was stated with a count that disagrees "
                                         "with its values — get, decode, and split answers null or a list");
    if (values) {
        d->xfo = lexbor_malloc(n * sizeof *d->xfo);
        CHECK(d->xfo != NULL, "document: OOM holding X-Frame-Options");
        for (i = 0; i < n; i++) {
            d->xfo[i] = reclaim_strdup(values[i]);
            CHECK(d->xfo[i] != NULL, "document: OOM holding X-Frame-Options");
        }
    }
    d->n_xfo = n;
    d->xfo_stated = true;
}

void document_state_referrer(JSContext *ctx, const char *referrer)
{
    Document *d = doc_here(ctx);

    DCHECK(d->referrer != NULL && !*d->referrer, "a Document's referrer was stated twice: its creator states it once");
    d->referrer = referrer ? doc_addr_intern(d, referrer) : NULL;
}

const char *document_referrer(const lxb_dom_document_t *dom)
{
    const Document *d = doc_rec(dom);

    DCHECK(d != NULL, "the referrer of a document with no record was asked");
    return d->referrer;
}

bool document_attacker_opened(const lxb_dom_document_t *dom)
{
    const Document *d = doc_rec(dom);

    DCHECK(d != NULL, "a document with no record was asked whether the attacker opened it");
    return d->attacker_opened;
}

void document_state_attacker_opened(JSContext *ctx) { doc_here(ctx)->attacker_opened = true; }

bool document_embeddable_cross_origin(JSContext *ctx, const UrlRecord *ancestor)
{
    Document *d = doc_here(ctx);
    UrlRecord own;
    const char *u = document_url(ctx);
    const Origin *self;
    char *from;
    bool parsed, admits;

    DCHECK(d->xfo_stated, "a Document's embeddability was asked before its creating operation stated the "
                          "response's X-Frame-Options (document_state_x_frame_options)");
    url_record_init(&own);
    parsed = url_parse(&own, u, strlen(u), NULL);
    /* CSP §6.4.2.1 step 1: a local URL is always allowed. */
    if (!parsed || url_scheme_is_local(own.scheme)) {
        url_record_free(&own);
        return true;
    }
    self = origin_same_as_url(origin_agent(), &own) ? origin_agent() : origin_of_url(&own);
    url_record_free(&own);
    from = url_serialize_origin(ancestor);
    CHECK(from != NULL, "document: OOM naming a page that would embed this one");
    admits = ancestor_throttle_admits(self, policy_container_csp_list(d->policy), d->xfo, d->n_xfo, from);
    free(from);
    return admits;
}

char *document_framing_ancestors(JSContext *ctx)
{
    Document *d = doc_here(ctx);
    const char *own = origin_serialized(window_proxy_origin(document_window_proxy(ctx)));
    char *above = document_ancestor_origins_serialize(ctx, d->ancestor_origin_strings), *out;

    if (!document_ancestor_origins_serialized_has_ancestors(above)) above[0] = '\0';
    out = lexbor_malloc(strlen(own) + strlen(above) + 2);
    CHECK(out != NULL, "document: OOM naming a frame's ancestors");
    strcpy(out, own);
    if (*above) {
        strcat(out, " ");
        strcat(out, above);
    }
    free(above);
    return out;
}

/* See document.h. */

/* Named residual. Not covered: the opener policy of a nested navigable's Document, which §7.4.5 obtains only
   for a top-level one, so `opener` is false for it. Next diff builds: the policy of every response, so that a
   top-level load of the same address can be judged. Absence shows as: a framed document's message sink with a
   frame route and no opener route. */
void document_message_routes(JSContext *ctx, bool *frame, bool *opener)
{
    JSValueConst proxy = document_window_proxy(ctx);
    UrlRecord attacker;

    url_record_init(&attacker);
    CHECK(url_parse(&attacker, concolic_attacker_page(), strlen(concolic_attacker_page()), NULL),
          "document: the attacker page's own address did not parse");
    *frame = document_embeddable_cross_origin(ctx, &attacker);
    url_record_free(&attacker);
    *opener = window_proxy_is_top_level(proxy) && window_proxy_opener_policy(proxy) == OPENER_POLICY_UNSAFE_NONE;
}

/* Writes §4.5's encoding, which doc_rec_new made UTF-8. Per flow. */
static void doc_write_encoding(JSContext *ctx, Document *d, int encoding)
{
    DCHECK(encoding >= 0,
           "a Document's encoding was set to a failure — §13.2.3.2's last step is a DEFAULT and therefore "
           "always answers, so a negative id here is a caller that skipped the algorithm and passed on a raw "
           "`get an encoding` result instead");
    DCHECK(JS_IsObject(d->doc_obj),
           "a Document's encoding was set before its `document` object existed — the object is what owns the "
           "storage the flow's delta captures, so there would be nothing to keep the value alive for a flow "
           "that parks inside this load");
    cow_capture_host_state(ctx, d->doc_obj, &d->encoding, sizeof d->encoding);
    d->encoding = encoding;
}

void document_set_encoding(JSContext *ctx, int encoding)
{
    doc_write_encoding(ctx, doc_here(ctx), encoding);
}

void document_set_encoding_of(JSContext *ctx, const lxb_dom_document_t *dom, int encoding)
{
    Document *d = doc_rec(dom);

    DCHECK(d != NULL, "DOM §4.5's encoding was set on a document with no record");
    doc_write_encoding(ctx, d, encoding);
}

/* The bytes an address value stands for, for every arrival. See document.h. document_address_propose has given
   an example to a read that had none, so an unknown without one stops here: its display shape is an address no
   server has. */
const char *document_address_example(JSContext *ctx, JSValueConst address)
{
    const char *bytes;

    DCHECK(!JS_IsUndefined(address) && !JS_IsNull(address),
           "a Document address value was asked for its bytes and there is no value — an address is a VALUE in "
           "this engine and every producer of one states it, so an absent value is a caller that built an "
           "address out of a slot it never wrote rather than a Document that has no address (which is the "
           "EMPTY STRING here, and a string is a value)");
    if (concolic_is(address)) {
        JSValue ex = concolic_example(ctx, address);
        int has_example = !JS_IsUndefined(ex);

        if (has_example) {
            bytes = JS_ToCString(ctx, ex);
            JS_FreeValue(ctx, ex);
            CHECK(bytes != NULL, "document: an address value's example could not be read as bytes");
            return bytes;
        }
        JS_FreeValue(ctx, ex);
        /* Unknown in its fragment alone: the page's own bytes, with an empty fragment where it is non-null in every
           world. A load, a request and an origin read no fragment, and a reader of its units reads the value. */
        {
            char *page = url_unknown_in_fragment_alone(ctx, address);

            if (page) {
                JSValue s = JS_NewString(ctx, page);

                free(page);
                CHECK(!JS_IsException(s), "document: OOM spelling an address unknown in its fragment alone");
                bytes = JS_ToCString(ctx, s);
                JS_FreeValue(ctx, s);
                CHECK(bytes != NULL, "document: OOM reading an address unknown in its fragment alone");
                return bytes;
            }
        }
        DFAILF("a Document's address is unknown input `%s` holding no example, and it is not a source's own read "
               "or a concatenation of them whose string domains proposed one (document_address_propose, asked by "
               "every arrival before its bytes): a derivation of a read by another operation "
               "(`x.slice(1)`, `encodeURIComponent(x)`) or a read whose domain proposed nothing. Its bytes would "
               "be the Document's address at HTML §7.4.4 \"Non-fragment synchronous \\\"navigations\\\"\" step 8. "
               "BUILD: the proposal at that derivation's source, so the page's own operations re-derive the "
               "address from the proposed read",
               concolic_shape_c(address) ? concolic_shape_c(address) : "{}");
    }
    bytes = JS_ToCString(ctx, address);
    /* Fatal: an allocation failure, or a release build, where the arm above does not stop. */
    CHECK(bytes != NULL,
          "a Document address value would not convert to bytes: either the allocation failed, or this is a "
          "release build and the address is unknown external input, whose ToString has no concolic semantics — "
          "a dev build names the capability to build at the arm above this line");
    return bytes;
}

bool document_address_unstated(JSContext *ctx, JSValueConst address)
{
    char *page;

    if (!concolic_is(address) || concolic_example_present(address)) return false;
    page = url_unknown_in_fragment_alone(ctx, address);
    free(page);
    return page == NULL;
}

/* See document.h. The proposal is made at the source, so every later read on this path gives the same bytes. */

/* Named residual. Not covered: the questions an arrival asks of the address (§7.2.2.1 step 3's empty string, a
   failed parse, pushState's can have its URL rewritten), which the one proposal answers and nothing forks. Next
   diff builds: each question as a decision over the value before the proposal. Absence shows as: a window.open
   over such a read that never reaches its SyntaxError. */
bool document_address_propose(JSValueConst address, unsigned *asked)
{
    if (!concolic_is(address) || concolic_example_present(address)) return false;
    return concolic_propose_hole(address, asked) != 0;
}

/* The two halves of an address agree, asserted at every write. */
static void doc_addr_assert_agrees(JSContext *ctx, const Document *d)
{
#if APICLIENT_DEV
    int same = 0;

    APICLIENT_UNPRICED_BLOCK {
        const char *ex = document_address_example(ctx, d->addr->value);

        same = strcmp(ex, d->addr->bytes) == 0;
        JS_FreeCString(ctx, ex);
    }
    DCHECK(same,
           "a Document's ADDRESS and the VALUE it was computed out of disagree — the bytes are what "
           "solver/route_seed.h declares and what every base-URL resolution in the page resolves against, and "
           "the value is what a `location.pathname` branch forks on, so a record holding two different "
           "addresses reports one page to the trusted zone and explores another");
#else
    (void)ctx; (void)d;
#endif
}

/* HTML §2.4.3's set the URL, step 1. The bytes are derived here from the value.

   Per flow, through the record arm, so a context switch restores all fields of the address or none. The old
   string stays on the record's list; the old value is released here, and the delta holds its own reference. */
void document_set_url(JSContext *ctx, JSValue address, unsigned nav)
{
    Document *d = doc_here(ctx);
    const char *url;

    CHECK(!JS_IsException(address), "document: a Document's address could not be built");
    DCHECKF(!(nav & ~(unsigned)DOCUMENT_URL_NAV_ALL),
            "a Document's address was set with the provenance %#x, which names a component other than the path, "
            "the query and the fragment", nav);
    url = document_address_example(ctx, address);
    DCHECK(url[0] != '\0',
           "a Document's URL was set to nothing — every caller of this has already parsed and serialized a URL "
           "record, and an empty address is what a document with no browsing context has rather than something "
           "an algorithm assigns");
    DCHECK(JS_IsObject(d->doc_obj),
           "a Document's URL was set before its `document` object existed — the object is what owns the "
           "storage the flow's delta captures, so there would be nothing to keep the address alive for a "
           "parked flow");
    cow_capture_host_record(d->doc_obj, d->addr, &DOC_ADDR_REC);
    d->addr->bytes = doc_addr_intern(d, url);
    d->addr->nav = nav;
    /* Stored before the old value is released: the release may run a finalizer that allocates and so collects,
       and the collector walks this slot. */
    {
        JSValue prev = d->addr->value;

        d->addr->value = address;                   /* consumed */
        JS_FreeValue(ctx, prev);
    }
    JS_FreeCString(ctx, url);
    DCHECK(doc_addr_owned(d, d->addr->bytes),
           "a Document's address is not one this record interned — the delta captured the POINTER, so the "
           "field may only ever name storage this record owns and releases");
    doc_addr_assert_agrees(ctx, d);
}

unsigned document_url_nav(JSContext *ctx)
{
    return doc_here(ctx)->addr->nav;
}

/* The address as a value, so that a branch on `location.pathname` forks. See document.h. */
JSValue document_url_value(JSContext *ctx)
{
    Document *d = doc_here(ctx);

    DCHECK(!JS_IsUndefined(d->addr->value),
           "a Document's address was read as a value and the record holds none — doc_rec_new writes a string "
           "at the record's birth and document_set_url writes one at every change, so an absent value is a "
           "record some other path built, and a reader defaulting past it would report a COMPUTED address as "
           "a concrete fact");
    return JS_DupValue(ctx, d->addr->value);
}

/* The slot of a realm's load record: HTML §3.1.5's current document readiness (`stage`), and the flags and
   times read below. It is a baseline record that no page reaches, written with ordinary property writes, so
   each arm of a fork has its own load. */
static JSClassID g_ready_slot = JS_INVALID_CLASS_ID;

/* HTML §3.1.5's three readiness values, in the enum's order: the strings `readyState` answers with. */
static const char *const DOC_READINESS[3] = { "loading", "interactive", "complete" };

static int document_readiness(JSContext *ctx);
static void document_set_dcl_queued(JSContext *ctx, bool on);
static void completely_finish_loading(JSContext *ctx);
static void ready_flag_set(JSContext *ctx, const char *name, bool on);
static int32_t document_load_delays_add(JSContext *realm, int by);

/* §3.1.5's update the current document readiness, steps 1 to 3. False when the readiness is `stage` already. A
   realm's record starts at "loading", before its Document exists. */
static bool document_ready_write(JSContext *ctx, int stage)
{
    JSValue rec;

    DCHECK(stage >= 0 && stage <= 2, "a document readiness HTML does not define");
    if (document_readiness(ctx) == stage) return false;                           /* step 1 */
    rec = realm_value_get(ctx, g_ready_slot);
    DCHECK(JS_IsObject(rec), "a realm answered for its document readiness with no record");
    JS_SetPropertyStr(ctx, rec, "stage", JS_NewInt32(ctx, stage));                /* step 2 */
    JS_FreeValue(ctx, rec);
    document_load_timing_readiness(ctx, stage);                                   /* step 3 */
    DCHECK(JS_IsObject(doc_here(ctx)->doc_obj),
           "a document's readiness moved before its `document` object existed — §3.1.5 step 4 fires "
           "`readystatechange` AT the document, so there would be no target for the event the page listens for");
    return true;
}

/* The whole update, inside a machine that owns `fphase`, `cb` and `*ev`: step 4's `readystatechange` is
   dispatched in place, so its listeners run within the algorithm that asked. Returns above 0 while parked, 0
   when done, -1 having thrown. `in` is consumed. */
static int doc_ready_update_run(JSContext *realm, uint8_t *fphase, JSValue *cb, int cb_cap, JSValue *ev, int stage,
                                JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValueConst doc = doc_here(realm)->doc_obj;
    int r;

    if (*fphase == 0) {
        DCHECK(JS_IsUndefined(*ev), "§3.1.5's update was entered with a `readystatechange` still in flight");
        if (!document_ready_write(realm, stage)) {                                /* steps 1-3 */
            JS_FreeValue(realm, in);
            return 0;
        }
        *ev = event_new(realm, "readystatechange", /*bubbles*/ false, /*cancelable*/ false);
        if (JS_IsException(*ev)) { *ev = JS_UNDEFINED; JS_FreeValue(realm, in); return -1; }
    }
    r = event_target_fire_run(realm, fphase, cb, cb_cap, doc, *ev, JS_UNDEFINED, in, NULL,   /* step 4 */
                              out_cb, out_argc);
    if (r > 0) return r;   /* parked inside the dispatch: a listener is the page's code */
    JS_FreeValue(realm, *ev);
    *ev = JS_UNDEFINED;
    return r;
}

/* The update as a machine of its own, over the Document object and the readiness as an integer. */
#define DOC_READY_STAGES(X) \
    X(DOC_READY_FIRE, "HTML §3.1.5 \"Reporting document loading status\" update the current document readiness")
enum { DOC_READY_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const doc_ready_steps[] = { DOC_READY_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;       /* first — the driver writes the def and the operand bounds through it */
    uint8_t     fphase;    /* the dispatch's own phase, held across a suspension */
    uint8_t     started;
    JSValue     ev;        /* the `readystatechange` being dispatched (owned) */
    EventFireCb cb;        /* §2.9's dispatch request buffer */
} DocReadyRun;

static void doc_ready_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DocReadyRun *s = st;
    int k;

    if (!s->started) return;   /* the zeroed state owns nothing before its first step */
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static int doc_ready_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    DocReadyRun *s = st;
    int32_t stage = -1;
    int r;

    STEP_DISPATCH(DOC_READY_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DOC_READY_FIRE);
        if (!s->started) {
            int k;

            s->started = 1;
            s->fphase = 0;
            s->ev = JS_UNDEFINED;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            DCHECK(JS_IsSameValue(ctx, step_arg(&s->hdr, 0), doc_here(ctx)->doc_obj) &&
                   JS_IsNumber(step_arg(&s->hdr, 1)),
                   "§3.1.5's machine was called with a target that is not its realm's Document, or no readiness");
        }
        JS_ToInt32(ctx, &stage, step_arg(&s->hdr, 1));
        r = doc_ready_update_run(ctx, &s->fphase, STEP_CB(s->cb), &s->ev, stage, cb_result, out_cb, out_argc);
        if (r > 0) return r;
        return r < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const JSTrampStepDef doc_ready_def = {
    sizeof(DocReadyRun), doc_ready_step, NULL, 0,
    .visit = doc_ready_visit,
    .algorithm = "HTML §3.1.5 \"Reporting document loading status\" update the current document readiness",
    .steps = doc_ready_steps,
    .host_steps = 1   /* the call root document_readiness_run mints for §13.2.7 step 4 */
};

static int g_doc_ready_stepid = -1;

/* A call of §3.1.5's machine over `realm`'s Document moving to `stage`, as a preemptible base (owned). */
static JSValue *document_readiness_run(JSContext *realm, int stage)
{
    JSValue fn, argv[2];
    JSValue *base;

    DCHECK(g_doc_ready_stepid >= 0, "§3.1.5's machine was called before document_init registered it");
    fn = JS_NewCFunction2(realm, NULL, "updateReadiness", 2, JS_CFUNC_step, g_doc_ready_stepid);
    CHECK(!JS_IsException(fn), "§3.1.5: the readiness update's callee could not be allocated");
    argv[0] = doc_here(realm)->doc_obj;
    argv[1] = JS_NewInt32(realm, stage);
    base = JS_FlowNewCall(realm, fn, JS_UNDEFINED, 2, (JSValueConst *)argv, false);
    JS_FreeValue(realm, fn);
    CHECK(base != NULL, "§3.1.5: the readiness update's frame could not be allocated");
    return base;
}

/* HTML §8.4.1 step 18: document.open() makes a finished Document load again, so §13.2.7's two tasks are owed
   once more. */
int document_readiness_loading_run(JSContext *realm, uint8_t *fphase, JSValue *cb, int cb_cap, JSValue *ev,
                                   JSValue in, JSValue **out_cb, int *out_argc)
{
    if (*fphase == 0) {
        document_set_dcl_queued(realm, false);
        ready_flag_set(realm, "load", false);
    }
    return doc_ready_update_run(realm, fphase, cb, cb_cap, ev, 0, in, out_cb, out_argc);
}

/* See document.h. The readiness cannot say it: §13.2.7 step 4 makes it "interactive" before step 7 runs the
   deferred scripts. */
bool document_dcl_queued(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_ready_slot), v;
    bool on;

    DCHECK(JS_IsObject(rec), "a realm answered for its DOMContentLoaded latch with no record");
    v = JS_GetPropertyStr(ctx, rec, "dcl");
    DCHECK(JS_IsBool(v), "a document's readiness record holds no DOMContentLoaded latch");
    on = JS_ToBool(ctx, v) != 0;
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    return on;
}

static void document_set_dcl_queued(JSContext *ctx, bool on)
{
    JSValue rec = realm_value_get(ctx, g_ready_slot);

    DCHECK(JS_IsObject(rec), "a realm was asked to set a DOMContentLoaded latch it has no record for");
    JS_SetPropertyStr(ctx, rec, "dcl", JS_NewBool(ctx, on));
    JS_FreeValue(ctx, rec);
}

/* A boolean of the realm's load record. */
static bool ready_flag(JSContext *ctx, const char *name)
{
    JSValue rec = realm_value_get(ctx, g_ready_slot), v;
    bool on;

    DCHECK(JS_IsObject(rec), "a realm answered for its document readiness with no record");
    v = JS_GetPropertyStr(ctx, rec, name);
    DCHECKF(JS_IsBool(v), "a document's readiness record holds no `%s` flag", name);
    on = JS_ToBool(ctx, v) != 0;
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    return on;
}

static void ready_flag_set(JSContext *ctx, const char *name, bool on)
{
    JSValue rec = realm_value_get(ctx, g_ready_slot);

    DCHECK(JS_IsObject(rec), "a realm was asked to set a readiness flag it has no record for");
    JS_SetPropertyStr(ctx, rec, name, JS_NewBool(ctx, on));
    JS_FreeValue(ctx, rec);
}

/* See document.h. The flags live in the readiness record, so each arm of a fork holds its own. */
void document_load_parser_stand(JSContext *ctx, bool standing)
{
    DCHECK(ready_flag(ctx, "parser") != standing,
           "a Document's load parser was opened while one stands, or ended while none did");
    DCHECK(!standing || !ready_flag(ctx, "aborted"),
           "a load parser was opened on a Document whose active parser was aborted — a load parses a Document "
           "§7.5.1 has just created, and only §7.5.11 sets the flag");
    ready_flag_set(ctx, "parser", standing);
}

bool document_load_parser_standing(JSContext *ctx)
{
    return ready_flag(ctx, "parser");
}

bool document_active_parser_was_aborted(JSContext *ctx)
{
    return ready_flag(ctx, "aborted");
}

/* See document.h. Abort a parser's steps 3 and 8 are the parser's own. */
int document_active_parser_abort_run(JSContext *realm, uint8_t *step, uint8_t *fphase, JSValue *cb, int cb_cap,
                                     JSValue *ev, JSValue in, JSValue **out_cb, int *out_argc)
{
    if (*step == 0) {
        DCHECK(!ready_flag(realm, "aborted"),
               "abort a parser step 1: the parser's aborted is false — this Document's active parser was aborted "
               "already, and an aborted parser is not active");
        ready_flag_set(realm, "aborted", true);   /* §7.5.11 step 4.1 */
        ready_flag_set(realm, "parser", false);
        script_blocking_parser_aborted(realm);
        *step = 9;
    }
    DCHECK(*step == 9, "abort a parser's readiness update was resumed at a step it does not have");
    return doc_ready_update_run(realm, fphase, cb, cb_cap, ev, 2, in, out_cb, out_argc);        /* step 9 */
}

bool document_completely_loaded(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_ready_slot), v;
    bool loaded;

    DCHECK(JS_IsObject(rec), "a realm answered whether its document is completely loaded with no record");
    v = JS_GetPropertyStr(ctx, rec, "loadedAt");
    DCHECK(JS_IsNull(v) || JS_IsNumber(v), "a completely loaded time that is neither null nor a time");
    loaded = !JS_IsNull(v);
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    return loaded;
}

/* This document's readiness: 0 loading, 1 interactive, 2 complete. */
static int document_readiness(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_ready_slot), v;
    int32_t r = 0;

    DCHECK(JS_IsObject(rec), "a realm answered for its document readiness with no record");
    v = JS_GetPropertyStr(ctx, rec, "stage");
    JS_ToInt32(ctx, &r, v);
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    DCHECK(r >= 0 && r <= 2, "a document's readiness record holds a stage HTML does not define");
    return r;
}

/* See document.h. */
void document_initial_about_blank_loaded(JSContext *realm)
{
    DCHECK(!window_proxy_ever_navigated(doc_here(realm)->proxy) && document_readiness(realm) == 0,
           "a Document other than a navigable's initial about:blank was stated completely loaded at its creation");
    document_ready_write(realm, 1);
    document_load_timing_mark(realm, DOCUMENT_LOAD_TIMING_DCL_EVENT_START);
    document_load_timing_mark(realm, DOCUMENT_LOAD_TIMING_DCL_EVENT_END);
    document_ready_write(realm, 2);
    document_set_dcl_queued(realm, true);
    ready_flag_set(realm, "load", true);
    document_load_timing_mark(realm, DOCUMENT_LOAD_TIMING_LOAD_EVENT_START);
    document_load_timing_mark(realm, DOCUMENT_LOAD_TIMING_LOAD_EVENT_END);
    completely_finish_loading(realm);
    navigation_timing_queue(realm);
}

/* The readiness of the receiver's document. One with no browsing context is "complete", §3.1.5's initial value;
   document_install starts the others at "loading". */
const char *document_readiness_of(const lxb_dom_node_t *doc)
{
    JSContext *realm = document_active_realm_of(doc);

    return realm ? DOC_READINESS[document_readiness(realm)] : DOC_READINESS[2];
}

/* HTML §7.5.9's page showing, which keeps `pageshow` and `pagehide` in turn. In a baseline record, like the
   readiness. */
static JSClassID g_showing_slot = JS_INVALID_CLASS_ID;

bool document_page_showing(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_showing_slot), v;
    int32_t on = 0;

    DCHECK(JS_IsObject(rec), "a realm answered for its document's page showing with no record");
    v = JS_GetPropertyStr(ctx, rec, "showing");
    JS_ToInt32(ctx, &on, v);
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    return on != 0;
}

void document_page_showing_set(JSContext *ctx, bool showing)
{
    JSValue rec = realm_value_get(ctx, g_showing_slot);

    DCHECK(JS_IsObject(rec), "a realm was asked to set a page showing it has no record for");
    JS_SetPropertyStr(ctx, rec, "showing", JS_NewInt32(ctx, showing ? 1 : 0));
    JS_FreeValue(ctx, rec);
}

/* HTML §7.5.8 "Finishing the loading process"' completely finish loading: this is where the `load` of an
   `iframe` comes from. */
/* Step 2's time is the engine's one current time value (core/timing/hr_time.h); the host's tab reads whether it
 * is set (document_completely_loaded), as §7.2.4's Location-object navigate does.
 * This is the load event steps' caller for a document a navigation produced, and only that. §4.8.5's other caller,
 * "process the iframe attributes" with initialInsertion true over an about:blank url, is core/html/html_iframe.c's;
 * the arm below reads §7.4.4's "is initial about:blank" and returns, so a frame gets its `load` from exactly one.
 * `ctx` is the child's realm, and the fire is enqueued in the container's: §7.5.8's element task has the element's
 * node document's relevant global, the parent's, where the listener was registered. A container in a peer's agent
 * runs steps 3-4 there (document_peer_child_loaded), told by document_report_load_to_container. */
static void document_report_load_to_container(JSContext *ctx, JSValueConst proxy);

static void completely_finish_loading(JSContext *ctx)
{
    JSValueConst proxy = doc_here(ctx)->proxy;
    JSValue container;
    lxb_dom_node_t *cn;
    JSContext *cctx;

    /* Step 1. A document with no navigable never gets here: document_lifecycle_step walks navigables. */
    DCHECK(window_proxy_is(proxy),
           "§7.5.8's completely-finish-loading was reached by a Document with no navigable — §13.2.7 \"The "
           "end\" runs for the documents of this agent's navigables, so a Document that has none has no "
           "loading process for this algorithm to finish");
    {
        JSValue rec = realm_value_get(ctx, g_ready_slot);                                    /* step 2 */

        DCHECK(JS_IsObject(rec), "a realm finished loading its document with no readiness record");
        JS_SetPropertyStr(ctx, rec, "loadedAt", JS_NewFloat64(ctx, hr_time_current_time_value(ctx)));
        JS_FreeValue(ctx, rec);
    }
    http_refresh_document_loaded(ctx);
    container = window_proxy_container(ctx, proxy);                                          /* step 3 */
    cn = node_of(container);
    /* The container is in a peer's agent. A navigation produced this document, since an initial about:blank
       stays with the container's agent. */
    if (!cn) {
        JS_FreeValue(ctx, container);
        if (window_proxy_parent_is_peer(proxy)) document_report_load_to_container(ctx, proxy);
        return;
    }
    /* The initial about:blank of a child, whose container §7.5.8 finds null. Its `load` was fired at the
       insertion, by html_iframe.c. The link is there already in this engine, so the fact is asked directly. */
    if (!window_proxy_ever_navigated(proxy)) { JS_FreeValue(ctx, container); return; }
    /* Only an `iframe` or a `frame` contains a navigable here, and step 5's fire at a `frame` is what a page sees of the
       iframe load event steps, so step 5 is an assert. */
    DCHECK(frame_owner_element_is(cn),
           "§7.5.8 step 5 — a navigable's container that is not an `<iframe>` finished loading. Content "
           "navigables belong to `<iframe>` and `<frame>` alone in this engine, so building §4.8.6's `<embed>` or §4.8.7's "
           "`<object>` as navigable containers means teaching this site step 5: queue an element task on the "
           "DOM manipulation task source given container to FIRE `load` AT IT, which is not the same algorithm "
           "as §4.8.5's iframe load event steps");
    /* The container's realm, in which the event is fired. */
    cctx = document_realm_of(cn);
    DCHECK(cctx != NULL,
           "§7.5.8 reached a container element whose document has no realm — an element that presents a "
           "navigable is an element in a document a flow ran the insertion steps in, so its realm is the one "
           "that ran them");
    iframe_run_load_event_steps(cctx, container);                                            /* step 4 */
    JS_FreeValue(ctx, container);
}

/* The record `windowproxy.load <parent's document> <world> <marks> <this document>` and the running flow's
   clock, for the agent that holds the container. A message and not a question: that agent may be waiting for
   one of this one's answers. */
static void document_report_load_to_container(JSContext *ctx, JSValueConst proxy)
{
    Flow *f = flow_running();
    JSValue parent = window_proxy_parent_navigable(ctx, proxy);
    const char *child = world_doc_name(window_proxy_doc(proxy));
    char clock[ENGINE_CLOCK_TOKEN_CAP], *head, *notice;
    size_t cap;

    CHECK(f != NULL, "§7.5.8 reported a child's load to a peer's container outside a flow — there is no world to "
                     "carry and no point on a path to place its arrival by");
    DCHECK(window_proxy_is(parent) && window_proxy_is_remote(parent),
           "§7.5.8's container is a peer's, and this navigable's parent navigable is not a peer's");
    head = engine_record_head(DOCUMENT_LOAD_ROUTED_OP, world_doc_name(window_proxy_doc(parent)), f);
    JS_FreeValue(ctx, parent);
    engine_notice_clock(clock);
    cap = strlen(head) + strlen(child) + sizeof clock + 3;
    notice = lexbor_malloc(cap);
    CHECK(notice != NULL, "document: OOM building a child's load report — a dropped one is an `<iframe>` whose "
                          "`load` never fires at its container");
    snprintf(notice, cap, "%s\t%s\t%s", head, child, clock);
    engine_routed_notify(ctx, notice);
    lexbor_free(notice);
    free(head);
}

bool document_peer_child_loaded(JSContext *ctx, const char *name)
{
    JSValue kid = *name ? window_proxy_remote_child(ctx, world_doc_intern(name)) : JS_UNDEFINED;
    JSValue container;
    lxb_dom_node_t *cn;

    if (JS_IsUndefined(kid)) return false;
    /* The child no longer delays this document's `load`. */
    window_proxy_set_peer_loaded(kid);
    container = window_proxy_container(ctx, kid);                                            /* step 3 */
    JS_FreeValue(ctx, kid);
    cn = node_of(container);
    /* A container that this timeline removed is null. */
    if (cn) {
        DCHECK(frame_owner_element_is(cn),
               "§7.5.8 step 5 — a peer's document finished loading in a navigable whose container is not an "
               "`<iframe>`; completely_finish_loading's assert names the step this site must learn with it");
        iframe_run_load_event_steps(document_realm_of(cn), container);                         /* step 4 */
    }
    JS_FreeValue(ctx, container);
    return cn != NULL;
}

/* HTML §13.2.7 "The end" step 11's task, over the Document object. Each event is dispatched in place, so the
   steps after it wait for its listeners. Steps 11.6, 11.7 and 11.13 are WebDriver BiDi's and Navigation
   Timing's, which are not built.

   The `load` of the outermost `svg` elements (SVG 2 §15.2) comes between steps 11.1 and 11.5, as in Chrome.
   They are collected first and then dispatched one by one, so a listener cannot move the walk. */
#define DOC_LOAD_STAGES(X) \
    X(DOC_LOAD_READY,    "HTML §13.2.7 \"The end\" step 11.1") \
    X(DOC_LOAD_CONTEXT,  "HTML §13.2.7 \"The end\" steps 11.2-11.4, one O(1) test of the browsing context") \
    X(DOC_LOAD_SVG_WALK, "SVG 2 §15.2 \"Supported events\" load: the outermost svg elements, a stint of nodes") \
    X(DOC_LOAD_SVG_FIRE, "SVG 2 §15.2 \"Supported events\" load: one outermost svg element's dispatch") \
    X(DOC_LOAD_WINDOW,   "HTML §13.2.7 \"The end\" step 11.5") \
    X(DOC_LOAD_PAGESHOW, "HTML §13.2.7 \"The end\" steps 11.9-11.11") \
    X(DOC_LOAD_FINISH,   "HTML §13.2.7 \"The end\" step 11.12")
enum { DOC_LOAD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const doc_load_steps[] = { DOC_LOAD_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr       hdr;      /* first — the driver writes the def and the operand bounds through it */
    uint8_t         started;
    uint8_t         fphase;   /* the dispatch's own phase, held across a suspension */
    JSValue         ev;       /* the event being dispatched (owned), or JS_UNDEFINED */
    EventFireCb     cb;       /* §2.9's dispatch request buffer */
    lxb_dom_node_t *next;     /* the svg walk's next node, NULL once every node is read */
    JSValue         svgs;     /* the outermost svg elements' wrappers in tree order, an Array (owned) */
    uint32_t        n_svgs, svg_i;
} DocLoadRun;

static void doc_load_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DocLoadRun *s = st;
    int k;

    if (!s->started) return;   /* the zeroed state owns nothing before its first step */
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    v->val(ctx, &s->svgs);
}

/* One dispatch of `s->ev` (built by the caller on the first leg) at `target`, then the event is released. */
static int doc_load_fire(JSContext *ctx, DocLoadRun *s, JSValueConst target, JSValueConst target_override,
                         JSValue in, JSValue **out_cb, int *out_argc)
{
    int r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), target, s->ev, target_override, in, NULL,
                                  out_cb, out_argc);

    if (r > 0) return r;
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    return r;
}

static int doc_load_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    DocLoadRun *s = st;
    Document *d = doc_here(ctx);
    int r;

    STEP_DISPATCH(DOC_LOAD_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DOC_LOAD_READY);
        if (!s->started) {
            int k;

            s->started = 1;
            s->ev = JS_UNDEFINED;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            s->svgs = JS_NewArray(ctx);
            CHECK(!JS_IsException(s->svgs), "§13.2.7 step 11: OOM opening the outermost svg elements' list");
            DCHECK(JS_IsSameValue(ctx, step_arg(&s->hdr, 0), d->doc_obj),
                   "§13.2.7 step 11's task was queued for an object that is not its realm's Document");
        }
        r = doc_ready_update_run(ctx, &s->fphase, STEP_CB(s->cb), &s->ev, 2, cb_result, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        STEP_GOTO(s->hdr.stage, DOC_LOAD_CONTEXT, &s->fphase, NULL);
        return JS_STEP_YIELD;

    STEP_ARM(DOC_LOAD_CONTEXT);
        /* Step 11.2. Destroyed and not closing: a closing traversable still has its browsing context. */
        if (window_proxy_is(d->proxy) && window_proxy_destroyed(d->proxy)) return JS_STEP_DONE;
        s->next = node_of(d->doc_obj);   /* step 11.3's window is d->win_obj */
        STEP_GOTO(s->hdr.stage, DOC_LOAD_SVG_WALK, &s->fphase, NULL);
        return JS_STEP_YIELD;

    STEP_ARM(DOC_LOAD_SVG_WALK);
        {
            bool more;

            rest_unit_begin(REST_UNIT_DOM_NODES);
            more = svg_load_walk_step(ctx, node_of(d->doc_obj), &s->next, s->svgs, &s->n_svgs,
                                      rest_unit_items(REST_UNIT_DOM_NODES));
            rest_unit_end();
            if (more) return JS_STEP_YIELD;
        }
        STEP_GOTO(s->hdr.stage, DOC_LOAD_SVG_FIRE, &s->fphase, NULL);
        return JS_STEP_YIELD;

    STEP_ARM(DOC_LOAD_SVG_FIRE);
        if (s->svg_i < s->n_svgs) {
            JSValue el = JS_UNDEFINED;

            if (s->fphase == 0) {
                el = JS_GetPropertyUint32(ctx, s->svgs, s->svg_i);
                s->ev = event_new(ctx, "load", /*bubbles*/ false, /*cancelable*/ false);
                if (JS_IsException(s->ev)) {
                    s->ev = JS_UNDEFINED;
                    JS_FreeValue(ctx, el);
                    JS_FreeValue(ctx, cb_result);
                    return JS_STEP_ABRUPT;
                }
            }
            r = doc_load_fire(ctx, s, el, JS_UNDEFINED, cb_result, out_cb, out_argc);
            JS_FreeValue(ctx, el);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
            s->svg_i++;
            return JS_STEP_YIELD;
        }
        STEP_GOTO(s->hdr.stage, DOC_LOAD_WINDOW, &s->fphase, NULL);
        return JS_STEP_YIELD;

    STEP_ARM(DOC_LOAD_WINDOW);
        /* Step 11.5, with the legacy target override flag, so `e.target` is the document. Step 11.4's time is
           taken after the `svg` events, right before this one. */
        if (s->fphase == 0) {
            document_load_timing_mark(ctx, DOCUMENT_LOAD_TIMING_LOAD_EVENT_START);       /* step 11.4 */
            s->ev = event_new(ctx, "load", /*bubbles*/ false, /*cancelable*/ false);
            if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; JS_FreeValue(ctx, cb_result); return JS_STEP_ABRUPT; }
        }
        r = doc_load_fire(ctx, s, d->win_obj, d->doc_obj, cb_result, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        document_load_timing_mark(ctx, DOCUMENT_LOAD_TIMING_LOAD_EVENT_END);             /* step 11.8 */
        STEP_GOTO(s->hdr.stage, DOC_LOAD_PAGESHOW, &s->fphase, NULL);
        return JS_STEP_YIELD;

    STEP_ARM(DOC_LOAD_PAGESHOW);
        /* Steps 11.9 to 11.11 when page showing is false, where the standard asserts that it is:
           document.open() brings a document that is showing back here. Step 11.5's `load` is fired again then,
           as in a browser. */
        if (s->fphase == 0) {
            if (document_page_showing(ctx)) {
                STEP_GOTO(s->hdr.stage, DOC_LOAD_FINISH, &s->fphase, NULL);
                return JS_STEP_YIELD;
            }
            document_page_showing_set(ctx, true);
            s->ev = page_transition_event_new(ctx, "pageshow", /*persisted*/ false);
            if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; JS_FreeValue(ctx, cb_result); return JS_STEP_ABRUPT; }
        }
        r = doc_load_fire(ctx, s, d->win_obj, d->doc_obj, cb_result, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        STEP_GOTO(s->hdr.stage, DOC_LOAD_FINISH, &s->fphase, NULL);
        return JS_STEP_YIELD;

    STEP_ARM(DOC_LOAD_FINISH);
        completely_finish_loading(ctx);                                          /* step 11.12 */
        navigation_timing_queue(ctx);                                            /* step 11.13 */
        fragment_scroll_try(ctx, /*loaded*/ true);
        return JS_STEP_DONE;
}

/* Beyond the visit there are flags, counts and the walk's next node, which the flow's DOM delta keeps alive. */
static const JSTrampStepDef doc_load_def = {
    sizeof(DocLoadRun), doc_load_step, NULL, 0,
    .visit = doc_load_visit,
    .algorithm = "HTML §13.2.7 \"The end\" step 11's task",
    .steps = doc_load_steps,
    .plain_rest = 1,
    .host_steps = 1   /* a task's callee document_load_task_queue mints */
};

static int g_doc_load_stepid = -1;

/* §13.2.7 step 8's task, over the Document object. Steps 8.4 and 8.5 are service workers' and WebDriver BiDi's,
   which are not built. */
#define DOC_DCL_STAGES(X) \
    X(DOC_DCL_FIRE, "HTML §13.2.7 \"The end\" step 8's task") \
    X(DOC_DCL_STYLE, "HTML §13.2.7 \"The end\" step 8's task, at its end — the style change event Chrome runs before " \
                     "step 10 asks what delays the load event, which the images it fetches do")
enum { DOC_DCL_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const doc_dcl_steps[] = { DOC_DCL_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;       /* first — the driver writes the def and the operand bounds through it */
    uint8_t     started;
    uint8_t     fphase;    /* the dispatch's own phase, held across a suspension */
    bool        owed;      /* the task is the style change event an earlier one owed, and fires nothing */
    JSValue     ev;        /* the event being dispatched (owned), or JS_UNDEFINED */
    EventFireCb cb;        /* §2.9's dispatch request buffer */
    StyleChangeWalk *walk; /* the style change event's, a re-derivable cache */
} DocDclRun;

static void doc_dcl_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DocDclRun *s = st;
    int k;

    if (!s->started) return;   /* the zeroed state owns nothing before its first step */
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    v->cache(ctx, (void **)&s->walk, style_change_walk_destroy);
}

static int doc_dcl_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    DocDclRun *s = st;
    Document *d = doc_here(ctx);
    int r;

    STEP_DISPATCH(DOC_DCL_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DOC_DCL_FIRE);
        if (!s->started) {
            int k;

            s->started = 1;
            s->fphase = 0;
            s->ev = JS_UNDEFINED;
            s->walk = NULL;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            DCHECK(JS_IsSameValue(ctx, step_arg(&s->hdr, 0), d->doc_obj),
                   "§13.2.7 step 8's task was queued for an object that is not its realm's Document");
            s->owed = JS_ToBool(ctx, step_arg(&s->hdr, 1)) != 0;
            if (s->owed) {
                JS_FreeValue(ctx, cb_result);
                STEP_GOTO(s->hdr.stage, DOC_DCL_STYLE, NULL);
                return JS_STEP_YIELD;
            }
        }
        if (s->fphase == 0) {
            document_load_timing_mark(ctx, DOCUMENT_LOAD_TIMING_DCL_EVENT_START);         /* step 8.1 */
            /* It bubbles, so a listener on the window hears it. */
            s->ev = event_new(ctx, "DOMContentLoaded", /*bubbles*/ true, /*cancelable*/ false);
            if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; JS_FreeValue(ctx, cb_result); return JS_STEP_ABRUPT; }
        }
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), d->doc_obj, s->ev, JS_UNDEFINED, cb_result,
                                  NULL, out_cb, out_argc);                                  /* step 8.2 */
        if (r > 0) return r;
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        if (r < 0) return JS_STEP_ABRUPT;
        document_load_timing_mark(ctx, DOCUMENT_LOAD_TIMING_DCL_EVENT_END);                /* step 8.3 */
        STEP_GOTO(s->hdr.stage, DOC_DCL_STYLE, NULL);
        return JS_STEP_YIELD;

    STEP_ARM(DOC_DCL_STYLE);
        JS_FreeValue(ctx, cb_result);
        /* A render-blocked document has no style yet, as Chrome computes none while a render-blocking sheet loads: a style
           made without that sheet would be the before-change one of a transition to the page's first. The event is owed
           until nothing blocks rendering, and delays the load event as the sheet does. */
        if (s->walk == NULL && !s->owed && render_blocking_document_render_blocked(ctx)) {
            if (!ready_flag(ctx, "style")) {
                document_load_delays_add(ctx, 1);
                ready_flag_set(ctx, "style", true);
            }
            fragment_scroll_try(ctx, /*loaded*/ false);
            return JS_STEP_DONE;
        }
        r = style_change_event_run_loading(ctx, &s->hdr, &s->walk, ctx);
        if (r != 0) return r;
        if (s->owed) document_load_delays_add(ctx, -1);
        fragment_scroll_try(ctx, /*loaded*/ false);
        return JS_STEP_DONE;
}

static const JSTrampStepDef doc_dcl_def = {
    sizeof(DocDclRun), doc_dcl_step, NULL, 0,
    .visit = doc_dcl_visit,
    .algorithm = "HTML §13.2.7 \"The end\" step 8's task",
    .steps = doc_dcl_steps,
    .host_steps = 1   /* a task's callee document_dcl_task_queue mints */
};

static int g_doc_dcl_stepid = -1;

/* §13.2.7 step 8's task, or with `owed` the style change event its end left for when nothing blocks rendering. */
static void document_dcl_task_queue(JSContext *realm, bool owed)
{
    JSValue fn;
    JSValueConst argv[2];

    DCHECK(document_readiness(realm) == 1,
           "§13.2.7 step 8's DOMContentLoaded task was queued before step 4 made the readiness interactive");
    DCHECK(g_doc_dcl_stepid >= 0, "§13.2.7 step 8's task was queued before document_init registered its machine");
    if (owed) ready_flag_set(realm, "style", false);
    else document_set_dcl_queued(realm, true);
    fn = JS_NewCFunction2(realm, NULL, "documentContentLoaded", 2, JS_CFUNC_step, g_doc_dcl_stepid);
    CHECK(!JS_IsException(fn), "§13.2.7 step 8: the DOMContentLoaded task's callee could not be allocated");
    argv[0] = doc_here(realm)->doc_obj;
    argv[1] = JS_NewBool(realm, owed);
    JS_EnqueueCallTask(realm, fn, 2, argv, TASK_SOURCE_DOM_MANIPULATION);
    JS_FreeValue(realm, fn);
}

/* §13.2.7 step 11. document_lifecycle_step has asked steps 9 and 10. */
static void document_load_task_queue(JSContext *realm)
{
    JSValue fn;
    JSValueConst argv[1];

    DCHECK(g_doc_load_stepid >= 0, "§13.2.7 step 11's task was queued before document_init registered its machine");
    ready_flag_set(realm, "load", true);
    fn = JS_NewCFunction2(realm, NULL, "documentLoad", 1, JS_CFUNC_step, g_doc_load_stepid);
    CHECK(!JS_IsException(fn), "§13.2.7 step 11: the load task's callee could not be allocated");
    argv[0] = doc_here(realm)->doc_obj;
    JS_EnqueueCallTask(realm, fn, 1, argv, TASK_SOURCE_DOM_MANIPULATION);
    JS_FreeValue(realm, fn);
}

/* The count of the delays document_load_event_delay_raise holds against this realm's Document, moved by `by`. */
static int32_t document_load_delays_add(JSContext *realm, int by)
{
    JSValue rec = realm_value_get(realm, g_ready_slot), v;
    int32_t n = -1;

    DCHECK(JS_IsObject(rec), "a realm answered for its load-event delays with no readiness record");
    v = JS_GetPropertyStr(realm, rec, "delays");
    DCHECK(JS_IsNumber(v), "a document's readiness record holds no load-event delay count");
    JS_ToInt32(realm, &n, v);
    JS_FreeValue(realm, v);
    DCHECKF(n + by >= 0, "a Document's load-event delay count went from %d to %d: a source lowered a delay it "
                         "never raised, or lowered one token twice", (int)n, (int)(n + by));
    if (by != 0) JS_SetPropertyStr(realm, rec, "delays", JS_NewInt32(realm, n + by));
    JS_FreeValue(realm, rec);
    return n + by;
}

/* See document.h. */
JSValue document_child_frames(JSContext *realm)
{
    JSValue rec = realm_value_get(realm, g_ready_slot), v = JS_GetPropertyStr(realm, rec, "frames");

    DCHECK(JS_IsObject(v), "a document's readiness record holds no list of its frames");
    JS_FreeValue(realm, rec);
    return v;
}

/* See document.h. The token is the Document. One that is no longer active has no load event to delay. */
JSValue document_load_event_delay_raise(JSContext *ctx, const lxb_dom_node_t *node)
{
    const lxb_dom_node_t *doc;
    JSContext *realm;

    DCHECK(node != NULL, "a load-event delay was raised for no node");
    doc = node->type == LXB_DOM_NODE_TYPE_DOCUMENT ? node : lxb_dom_interface_node(node->owner_document);
    realm = document_active_realm_of(doc);
    if (!realm) return JS_NULL;
    document_load_delays_add(realm, 1);
    return JS_DupValue(ctx, doc_here(realm)->doc_obj);
}

void document_load_event_delay_lower(JSContext *ctx, JSValue token)
{
    lxb_dom_node_t *doc = node_of(token);
    JSContext *realm;

    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "a load-event delay was lowered with a token document_load_event_delay_raise did not return");
    realm = document_active_realm_of(doc);
    if (realm) document_load_delays_add(realm, -1);
    JS_FreeValue(ctx, token);
}

/* HTML §13.2.7 step 10 for one document: whether something delays its load event. That is what holds a token of
   document_load_event_delay_raise, a child navigable that is delaying load events or whose document is a peer's
   and has not reported its `load`, or a descendant navigable whose document is not complete (HTML §4.8.5 "The
   iframe element"). A `fetch()` or an `import()` delays nothing.

   A document that has loaded may hold a child that navigates again, so a descendant's children are asked too. */
/* Named residual. Not covered: a child is ready for post-load tasks once step 11 has queued its task (step 13),
   and here only when that task has run. Next diff builds: step 13's flag on the load record, never reset, with
   an answer for the initial about:blank and for a document whose parser was aborted. Absence shows as: a task
   queued by a child's `load` listener that runs before its parent's `load`. */
/* Whether a child of the document in `realm` is delaying load events, or holds a peer's document that has not
   reported its `load`. A destroyed one is not waited for. */
static bool child_loading_visit(JSContext *ctx, JSValueConst kid, void *ud)
{
    (void)ctx;
    return *(bool *)ud = !window_proxy_destroyed(kid) &&
                         (window_proxy_delaying_load_events(kid) ||
                          (window_proxy_is_remote(kid) && !window_proxy_peer_loaded(kid)));
}

static bool document_child_loading(JSContext *realm)
{
    bool loading = false;

    iframe_each_child_navigable(realm, child_loading_visit, &loading);
    return loading;
}

static bool document_load_event_delayed(JSContext *ctx, JSValueConst docs, uint32_t n, JSValueConst self)
{
    uint32_t j;

    if (document_load_delays_add(window_proxy_realm(ctx, self), 0) > 0)   /* the tokens */
        return true;
    if (document_child_loading(window_proxy_realm(ctx, self))) return true;
    for (j = 0; j < n; j++) {
        JSValue other = JS_GetPropertyUint32(ctx, docs, j);
        JSValue up;
        bool below = false;

        if (JS_IsSameValue(ctx, other, self)) { JS_FreeValue(ctx, other); continue; }
        /* Whether `self` is an ancestor of `other`. A popup is in another tree and delays nobody. */
        up = window_proxy_parent_navigable(ctx, other);
        while (!JS_IsUndefined(up) && !JS_IsNull(up)) {
            JSValue next;
            if (JS_IsSameValue(ctx, up, self)) { below = true; break; }
            next = window_proxy_parent_navigable(ctx, up);
            JS_FreeValue(ctx, up);
            up = next;
        }
        JS_FreeValue(ctx, up);
        if (below && (document_readiness(window_proxy_realm(ctx, other)) < 2 ||
                      document_child_loading(window_proxy_realm(ctx, other)))) {
            JS_FreeValue(ctx, other);
            return true;
        }
        JS_FreeValue(ctx, other);
    }
    return false;
}

/* Whether the parse has stopped, in the running timeline: neither the load's parser nor document.open()'s
   stands. The readiness cannot say it, since document.open() sets it back, nor can Lexbor's parser, which holds
   the state of whichever arm wrote last. */
bool document_parse_stopped(JSContext *realm)
{
    const Document *d = doc_of(realm);

    return d == NULL ||
           (!document_load_parser_standing(realm) && !document_open_stream_standing(realm, d->doc_obj));
}

/* The first document, in tree order, whose parse has stopped while its readiness is "loading": §13.2.7 step 4
   is owed to it. */
static JSContext *document_parse_end_owed(JSContext *ctx)
{
    JSValue docs = navigable_tree_order(ctx), len;
    JSContext *owed = NULL;
    uint32_t n = 0, i;

    len = JS_GetPropertyStr(ctx, docs, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n && !owed; i++) {
        JSValue proxy = JS_GetPropertyUint32(ctx, docs, i);
        JSContext *realm = window_proxy_realm(ctx, proxy);

        if (document_readiness(realm) == 0 && document_parse_stopped(realm))
            owed = realm;
        JS_FreeValue(ctx, proxy);
    }
    JS_FreeValue(ctx, docs);
    return owed;
}

/* See document.h. */
int document_parse_end_due(JSContext *ctx)
{
    return document_parse_end_owed(ctx) != NULL;
}

/* See document.h. Steps 1 to 3, 5 and 6 have nothing to do here. */
JSValue *document_parse_end_step(JSContext *ctx, JSContext **realm)
{
    JSContext *owed = document_parse_end_owed(ctx);

    DCHECK(owed != NULL, "§13.2.7 step 4 was performed with no document owing it — the scheduler asks "
                         "document_parse_end_due and performs only on its yes");
    *realm = owed;
    return document_readiness_run(owed, 1);   /* step 4, whose §3.1.5 step 4 fires `readystatechange` */
}

int document_lifecycle_step(JSContext *ctx)
{
    JSValue docs = navigable_tree_order(ctx), len;
    uint32_t n = 0, i;
    int did = 0;

    len = JS_GetPropertyStr(ctx, docs, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n && !did; i++) {          /* DOMContentLoaded, in tree order */
        JSValue proxy = JS_GetPropertyUint32(ctx, docs, i);
        JSContext *realm = window_proxy_realm(ctx, proxy);
        /* Steps 7 and 8: this document's deferred scripts have run. */
        if (document_readiness(realm) == 1 && !document_dcl_queued(realm) &&
            !engine_document_dcl_scripts_held(document_doc(realm))) {
            document_dcl_task_queue(realm, false);
            DCHECK(document_dcl_queued(realm),
                   "a document's DOMContentLoaded stage ran and left its latch where it was — this walk "
                   "would then pick the same document for ever, queueing its listeners again every turn, which "
                   "is a live-lock the scheduler cannot tell from progress");
            did = 1;
        } else if (document_readiness(realm) == 1 && ready_flag(realm, "style") &&
                   !render_blocking_document_render_blocked(realm)) {
            document_dcl_task_queue(realm, true);
            did = 1;
        }
        JS_FreeValue(ctx, proxy);
    }
    for (i = n; i > 0 && !did; i--) {          /* `load`, in reverse tree order, so a child's comes before its
                                                  parent's */
        JSValue proxy = JS_GetPropertyUint32(ctx, docs, i - 1);
        JSContext *realm = window_proxy_realm(ctx, proxy);
        /* Step 10. A script's own flag is not asked for: a script that is fetching is on a list that step 7 or
           step 9 waits for. A media element's flag is media_element.c's residual. */
        /* Step 9: the two as-soon-as-possible lists. */
        if (document_readiness(realm) == 1 && document_dcl_queued(realm) && !ready_flag(realm, "load") &&
            !engine_document_load_scripts_held(document_doc(realm)) &&
            !document_load_event_delayed(ctx, docs, n, proxy)) {
            document_load_task_queue(realm);
            DCHECK(ready_flag(realm, "load"),
                   "a document's `load` task was queued and its latch left where it was — as above, the walk "
                   "would queue it again every turn");
            did = 1;
        }
        JS_FreeValue(ctx, proxy);
    }
    JS_FreeValue(ctx, docs);
    return did;
}

/* HTML §3.1.1's `location`: this realm's Location, asked of location.c. `window.location` is an accessor, which
   a read from C cannot run. */

/* Named residual. Not covered: a Document that was active and no longer is, for which the standard answers null
   and this answers the Location. Next diff builds: document_fully_active asked here, of the receiver's realm.
   Absence shows as: `frame.contentDocument.location`, kept from a removed frame, that is not null. */
static JSValue js_doc_location(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    /* A document with no browsing context has none. */
    Document *d = doc_receiver(ctx, this_val);

    if (!d) return JS_EXCEPTION;
    if (JS_IsUndefined(d->proxy))
        return JS_NULL;
    return location_object(ctx);
}


/* DOM §4.2.1 "Document tree"'s document element. NULL when the document has none. */
lxb_dom_node_t *document_document_element_of(const lxb_dom_node_t *doc)
{
    if (!doc || doc->type != LXB_DOM_NODE_TYPE_DOCUMENT)
        return NULL;
    return lxb_dom_interface_node(lxb_dom_document_element(lxb_dom_interface_document((lxb_dom_node_t *)doc)));
}

/* HTML §3.1.7's body element, for other components. */
lxb_dom_node_t *document_body_of(const lxb_dom_node_t *doc)
{
    if (!doc || doc->type != LXB_DOM_NODE_TYPE_DOCUMENT)
        return NULL;
    return lxb_dom_interface_node(lxb_html_document_body_element(lxb_html_interface_document((lxb_dom_node_t *)doc)));
}

/* The three nodes of DOM §2.7's default passive value. The fourth target, the Window, is answered where the
   listener is added. */
bool document_is_passive_default_node(const lxb_dom_node_t *n)
{
    lxb_dom_node_t *doc;

    if (!n)
        return false;
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT)
        return true;
    doc = n->owner_document ? lxb_dom_interface_node(n->owner_document) : NULL;
    return n == document_document_element_of(doc) || n == document_body_of(doc);
}

/* The Document's Window, which DOM §2.9 puts above it in the event path. Borrowed; JS_NULL with no browsing
   context. */
JSValueConst document_window_of(const lxb_dom_node_t *n)
{
    Document *d = n ? doc_rec(n->owner_document) : NULL;

    if (!d || !JS_IsObject(d->win_obj))
        return JS_NULL;
    return d->win_obj;
}

/* documentElement, body, head and doctype, read from the receiver's tree. Every Document here is an
   lxb_html_document_t, so Lexbor's HTML accessors apply to all. magic 0 = documentElement, 1 = body, 2 = head,
   3 = doctype. */
static JSValue js_doc_tree(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *doc = node_of(this_val), *root;

    /* A TypeError, as in doc_receiver. */
    if (!doc || doc->type != LXB_DOM_NODE_TYPE_DOCUMENT)
        return JS_ThrowTypeError(ctx, "this is not a Document");
    root = document_document_element_of(doc);
    switch (magic) {
    case 0:
        return node_wrap(ctx, root);
    case 1:
        /* A `body` or a `frameset`. */
        return node_wrap(ctx, document_body_of(doc));
    case 2:
        return node_wrap(ctx, lxb_dom_interface_node(lxb_html_document_head_element(lxb_html_interface_document(doc))));
    default:
        DCHECK(magic == 3, "a Document tree accessor was declared with a magic this table does not name");
        return node_wrap(ctx, lxb_dom_interface_node(lxb_dom_document_doctype(lxb_dom_interface_document(doc))));
    }
}

/* The receiver's strings. magic 0 = URL and documentURI, 1 = contentType, 2 = compatMode, 3 = characterSet,
   charset and inputEncoding. */
static JSValue js_doc_strings(JSContext *ctx, JSValueConst this_val, int magic)
{
    Document *d = doc_receiver(ctx, this_val);

    if (!d) return JS_EXCEPTION;
    switch (magic) {
    /* The address as a value. The realm's active document was loaded by a navigation, whose query and fragment
       are the attacker's, so it answers what `location.href` does. */
    case 0:
        DCHECK(!JS_IsUndefined(d->addr->value),
               "§4.5's `URL` was read off a record holding no address value — doc_rec_new writes one at the "
               "record's birth, so this is a record some other path built and the member would report a "
               "COMPUTED address as `undefined` rather than as the address it is");
        if (d == doc_of(ctx)) return location_address_value(ctx);
        return JS_DupValue(ctx, d->addr->value);
    case 1:
        return JS_NewString(ctx, d->content_type);
    case 2:
        /* The parser's answer. */
        return JS_NewString(ctx, d->dom->dom_document.compat_mode == LXB_DOM_DOCUMENT_CMODE_QUIRKS
                                     ? "BackCompat" : "CSS1Compat");
    default:
        DCHECK(magic == 3, "a Document string accessor was declared with a magic this table does not name");
        /* The encoding's name in Encoding §4.2's own case, not TextDecoder's lowercase one. */
        return JS_NewString(ctx, encoding_name(d->encoding));
    }
}

/* The first element of `root`'s subtree, in tree order, with this namespace and qualified name. */
static lxb_dom_node_t *doc_first_in_tree(lxb_dom_node_t *root, lxb_ns_id_t ns, const char *name)
{
    lxb_dom_node_t *n;
    size_t nlen = strlen(name);

    for (n = root ? node_next_in(root, root) : NULL; n; n = node_next_in(n, root)) {
        size_t qn = 0;
        const lxb_char_t *q;
        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != ns) continue;
        q = lxb_dom_element_qualified_name(lxb_dom_interface_element(n), &qn);
        if (q && qn == nlen && !memcmp(q, name, qn)) return n;
    }
    return NULL;
}

/* The first child of `parent` with this namespace and qualified name. */
static lxb_dom_node_t *doc_first_child_ns(lxb_dom_node_t *parent, lxb_ns_id_t ns, const char *name)
{
    lxb_dom_node_t *n;
    size_t nlen = strlen(name);

    for (n = parent ? parent->first_child : NULL; n; n = n->next) {
        size_t qn = 0;
        const lxb_char_t *q;
        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != ns) continue;
        q = lxb_dom_element_qualified_name(lxb_dom_interface_element(n), &qn);
        if (q && qn == nlen && !memcmp(q, name, qn)) return n;
    }
    return NULL;
}

/* The child text content of `el` with its whitespace stripped and collapsed, for the title: owned,
   NUL-terminated, `*len` bytes. Empty when `el` is NULL. */
static char *doc_child_text_stripped(lxb_dom_node_t *el, size_t *len)
{
    lxb_dom_node_t *n;
    char *acc = lexbor_malloc(1);
    bool pending_space = false, any = false;

    CHECK(acc != NULL, "document.title: OOM collapsing the title's text");
    *len = 0;
    for (n = el ? el->first_child : NULL; n; n = n->next) {
        const lxb_dom_character_data_t *cd = (const lxb_dom_character_data_t *)n;
        size_t dn, i;
        const lxb_char_t *d;
        if (n->type != LXB_DOM_NODE_TYPE_TEXT) continue;
        d = cd->data.data;
        dn = cd->data.length;
        if (!d) continue;
        for (i = 0; i < dn; i++) {
            char c = (char)d[i];
            if (c == ' ' || c == '\t' || c == '\n' || c == '\f' || c == '\r') {
                pending_space = any;      /* leading whitespace is dropped */
                continue;
            }
            {
                char *grown = lexbor_realloc(acc, *len + 3);
                CHECK(grown != NULL, "document.title: OOM collapsing the title's text");
                acc = grown;
            }
            if (pending_space) { acc[(*len)++] = ' '; pending_space = false; }
            acc[(*len)++] = c;
            any = true;
        }
    }
    acc[*len] = '\0';
    return acc;
}

char *document_title(lxb_dom_node_t *doc, size_t *len)
{
    lxb_dom_node_t *de;

    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT, "a title was asked of a node that is no document");
    de = document_document_element_of(doc);
    /* HTML §3.1.7's title getter, step 1. */
    if (de && de->ns == LXB_NS_SVG) return doc_child_text_stripped(doc_first_child_ns(de, LXB_NS_SVG, "title"), len);
    /* Step 2. */
    return doc_child_text_stripped(doc_first_in_tree(doc, LXB_NS_HTML, "title"), len);
}

enum { DOC_TITLE = 0, DOC_DIR, DOC_DEFAULT_VIEW };

static JSValue js_doc_html_members(JSContext *ctx, JSValueConst this_val, int magic)
{
    Document *d = doc_receiver(ctx, this_val);
    lxb_dom_node_t *doc, *de;

    if (!d) return JS_EXCEPTION;
    /* HTML §7.2.2's defaultView. */
    if (magic == DOC_DEFAULT_VIEW)
        return JS_IsUndefined(d->proxy) ? JS_NULL : JS_DupValue(ctx, d->proxy);

    doc = lxb_dom_interface_node(d->dom);
    de = document_document_element_of(doc);
    if (magic == DOC_DIR) {
        /* HTML §3.2.6.4 "The dir attribute": the html element's `dir`, limited to its known values. */
        static const char *const KNOWN[3] = { "ltr", "rtl", "auto" };
        size_t vl = 0;
        const lxb_char_t *v;
        int i;

        if (!de || de->ns != LXB_NS_HTML) return JS_NewStringLen(ctx, "", 0);
        v = lxb_dom_element_get_attribute(lxb_dom_interface_element(de), (const lxb_char_t *)"dir", 3, &vl);
        for (i = 0; v && i < 3; i++) {
            size_t k, kl = strlen(KNOWN[i]);
            if (vl != kl) continue;
            for (k = 0; k < kl; k++) {
                char c = (char)v[k];
                if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
                if (c != KNOWN[i][k]) break;
            }
            if (k == kl) return JS_NewString(ctx, KNOWN[i]);
        }
        return JS_NewStringLen(ctx, "", 0);
    }
    DCHECK(magic == DOC_TITLE, "a Document HTML-member getter was declared with a magic this table does not name");
    {
        size_t len;
        char *t = document_title(doc, &len);
        JSValue out = JS_NewStringLen(ctx, t, len);

        free(t);
        CHECK(!JS_IsException(out), "document.title: the title could not be allocated");
        return out;
    }
}

/* The `dir` setter. The attribute takes the string as written; the getter filters. With no html element it does
   nothing. */
static JSValue js_doc_set_html_member(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    Document *d = doc_receiver(ctx, this_val);
    lxb_dom_node_t *de;
    const char *s;
    size_t len = 0;

    if (!d) return JS_EXCEPTION;
    DCHECK(magic == DOC_DIR, "a Document string setter was declared with a magic this table does not name");
    DCHECK(JS_IsString(val) || concolic_is(val),
           "a Document string setter reached its body unconverted — the IDL declaration is what converts it, "
           "and running the page's toString from here is the drive-to-completion the flow machinery avoids");
    de = document_document_element_of(lxb_dom_interface_node(d->dom));
    if (concolic_is(val)) {
        s = concolic_shape_c(val);
        if (!s) s = "";
        len = strlen(s);
    } else {
        s = JS_ToCStringLen(ctx, &len, val);
        if (!s) return JS_EXCEPTION;
    }
    if (de && de->ns == LXB_NS_HTML)
        dom_cow_set_attribute(lxb_dom_interface_element(de), "dir", s, len, JS_UNDEFINED);
    if (!concolic_is(val)) JS_FreeCString(ctx, s);
    return JS_UNDEFINED;
}

/* HTML §3.1.7's title setter, over node_insert.h's machine for a created title element and node_replace.h's for
   its text, so it rests per node. */
#define DOC_TITLE_SET_STAGES(X) \
    X(DTS_START, "HTML §3.1.7 title setter (the matching condition; the title element; DOM §4.4 string " \
                 "replace all steps 1-2)") \
    NODE_INSERT_ALGO_STAGES(X, DTS_IN, "HTML §3.1.7 title setter (insert or append the created title element)") \
    X(DTS_REPLACE, "HTML §3.1.7 title setter → DOM §4.4 string replace all step 3") \
    NODE_REPLACE_ALL_ALGO_STAGES(X, DTS_RA, "HTML §3.1.7 title setter → DOM §4.4 string replace all step 3") \
    X(DTS_DONE,  "HTML §3.1.7 title setter (done)")
enum { IDL_STEP_STAGE_BASE(DOC_TITLE_SET_STAGES) DOC_TITLE_SET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DOC_TITLE_SET_STEPS[] = { DOC_TITLE_SET_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    lxb_dom_node_t *el, *text;   /* the title element; string replace all's node, NULL for the empty string */
    NodeInsertState in;
    NodeReplaceAllState ra;
} DocTitleSetState;

static void doc_title_set_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DocTitleSetState *s = st;

    node_insert_visit(ctx, &s->in, v);
    node_replace_all_visit(ctx, &s->ra, v);
}

static const char *doc_title_set_script_forbidden(int stage, const void *st)
{
    const char *why;

    (void)st;
    if ((why = node_insert_script_forbidden(stage, DTS_IN_TAKE))) return why;
    return node_replace_all_script_forbidden(stage, DTS_RA_RM_RANGES);
}

static int js_doc_set_title(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DocTitleSetState *s = st;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(DOC_TITLE_SET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DTS_START);
    {
        Document *d = doc_receiver(ctx, hdr->this_val);
        lxb_dom_node_t *doc, *de, *into = NULL, *ref = NULL;
        JSValueConst val;
        const char *str;
        size_t len = 0;

        if (!d) return JS_STEP_ABRUPT;
        DCHECK(argc == 1, "document.title= reached its body without the value its declaration converts");
        val = argv[0];
        DCHECK(JS_IsString(val) || concolic_is(val),
               "document.title= reached its body unconverted — the IDL declaration is what converts it");
        doc = lxb_dom_interface_node(d->dom);
        de = document_document_element_of(doc);
        if (de && de->ns == LXB_NS_SVG) {
            /* The first SVG `title` child, or a new one as the first child. */
            s->el = doc_first_child_ns(de, LXB_NS_SVG, "title");
            if (!s->el) {
                s->el = lxb_dom_interface_node(element_create_ns(lxb_dom_interface_document(d->dom),
                                                                 "http://www.w3.org/2000/svg", 26, "title", 5,
                                                                 NULL, 0));
                dom_cow_note_created(s->el);
                into = de;
                ref = de->first_child;
            }
        } else if (de && de->ns == LXB_NS_HTML) {
            lxb_dom_node_t *head = lxb_dom_interface_node(lxb_html_document_head_element(
                lxb_html_interface_document(doc)));

            s->el = doc_first_in_tree(doc, LXB_NS_HTML, "title");
            /* No title element and no head: return. */
            if (!s->el && !head) return JS_STEP_DONE;
            if (!s->el) {
                s->el = lxb_dom_interface_node(document_create_element_html(lxb_dom_interface_document(d->dom),
                                                                            "title", 5));
                dom_cow_note_created(s->el);
                into = head;
            }
        } else {
            return JS_STEP_DONE;   /* the last arm: do nothing */
        }
        /* An unknown gives its shape, as for `textContent`. */
        if (concolic_is(val)) {
            str = concolic_shape_c(val);
            if (!str) str = "";
            len = strlen(str);
        } else {
            str = JS_ToCStringLen(ctx, &len, val);
            if (!str) return JS_STEP_ABRUPT;
        }
        if (len) {                                            /* string replace all steps 1 and 2 */
            lxb_dom_text_t *t = lxb_dom_document_create_text_node(s->el->owner_document,
                                                                  (const lxb_char_t *)str, len);

            CHECK(t != NULL, "document.title=: the title's Text node could not be allocated");
            s->text = lxb_dom_interface_node(t);
            dom_cow_note_created(s->text);
        }
        if (!concolic_is(val)) JS_FreeCString(ctx, str);
        if (into) {
            node_insert_start(hdr, &s->in, s->el, into, ref, /*suppress_observers*/ false, DTS_IN_TAKE,
                              DTS_REPLACE);
            return JS_STEP_YIELD;
        }
        hdr->stage = DTS_REPLACE;
        return JS_STEP_YIELD;
    }

    NODE_INSERT_ALGO_STAGES(JS_STEP_STAGE_ARM, DTS_IN, "")
    return node_insert_run(ctx, hdr, &s->in, DTS_IN_TAKE);

    STEP_ARM(DTS_REPLACE);
    node_replace_all_start(hdr, &s->ra, s->text, s->el, DTS_RA_RM_RANGES, DTS_DONE);   /* step 3 */
    return JS_STEP_YIELD;

    NODE_REPLACE_ALL_ALGO_STAGES(JS_STEP_STAGE_ARM, DTS_RA, "")
    return node_replace_all_run(ctx, hdr, &s->ra, DTS_RA_RM_RANGES);

    STEP_ARM(DTS_DONE);
    return JS_STEP_DONE;
}

static const IdlStepDecl DOC_TITLE_SET_STEP = {
    js_doc_set_title, sizeof(DocTitleSetState), doc_title_set_visit, NULL,
    "HTML §3.1.7 Document.title setter (over DOM §4.2.3 insert and string replace all)", DOC_TITLE_SET_STEPS,
    .script_forbidden = doc_title_set_script_forbidden
};

/* §4.5's createNodeIterator and createTreeWalker: magic 0 and 1. Neither runs page code. */
static JSValue js_doc_create_traverser(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                       int magic)
{
    JSValueConst root = argc > 0 ? argv[0] : JS_UNDEFINED, filter = JS_NULL;
    uint32_t what = 0xFFFFFFFFu;

    DCHECK(document_is(this_val), "a traverser factory ran on a receiver that is not a Document — the "
                                  "declaration states Web IDL §3.7 Interfaces' implementation check, so "
                                  "reaching the body means idl_implementation_check did not run for it");
    if (!node_of(root))
        return JS_ThrowTypeError(ctx, "createNodeIterator/createTreeWalker requires a Node root");
    /* The IDL's defaults, applied here. */
    if (argc > 1 && !JS_IsUndefined(argv[1]) && JS_ToUint32(ctx, &what, argv[1]) < 0)
        return JS_EXCEPTION;
    if (argc > 2 && !JS_IsUndefined(argv[2])) filter = argv[2];
    return magic == 0 ? node_iterator_new(ctx, root, what, filter)
                      : tree_walker_new(ctx, root, what, filter);
}

/* §4.5's createRange, at the start of the receiver. */
static JSValue js_doc_create_range(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic)
{
    (void)argc; (void)argv; (void)magic;
    DCHECK(document_is(this_val), "createRange ran on a receiver that is not a Document — the declaration "
                                  "states Web IDL §3.7 Interfaces' implementation check, so reaching the body "
                                  "means idl_implementation_check did not run for it");
    return range_new_at(ctx, this_val);
}

/* §4.5's createEvent. core/events/create_event.c has the table; the realm decides which interfaces are exposed. */
static JSValue js_doc_create_event(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic)
{
    JSValue global, r;
    const char *iface;

    (void)this_val; (void)argc; (void)magic;
    iface = JS_ToCString(ctx, argv[0]);
    if (!iface) return JS_EXCEPTION;
    global = JS_GetGlobalObject(ctx);
    r = create_event(ctx, global, iface);
    JS_FreeValue(ctx, global);
    JS_FreeCString(ctx, iface);
    return r;
}

/* Declared once per agent, installed per realm. */
static JSClassID g_document_class;   /* the prototype's slot, per realm */
/* The same for XMLDocument, which is a second prototype: every node wrapper is of node.c's one class. */
static JSClassID g_xml_document_class;
/* The runtime this component declared into, and so its latch. */
static JSRuntime *g_document_rt;
static int g_id_create_element = -1, g_id_create_text = -1, g_id_create_comment = -1,
           g_id_create_fragment = -1, g_id_create_element_ns = -1, g_id_create_iterator = -1,
           g_id_create_walker = -1, g_id_create_range = -1, g_id_create_event = -1,
           g_id_create_cdata = -1, g_id_create_pi = -1, g_id_doc_ctor = -1, g_id_adopt_node = -1,
           g_id_title_set = -1, g_id_dir_set = -1, g_id_location_set = -1, g_id_by_element_name = -1, g_id_import_node = -1;
/* Touch Events Level 2: GlobalEventHandlers has them only where touch is supported, as in html_element.c. The
   list is repeated because idl_members_excluded resolves its table per file. */
static const char *const TOUCH_EXCLUDED[] = { "ontouchstart", "ontouchend", "ontouchmove", "ontouchcancel" };


static void document_declare_members(JSContext *ctx)
{
    /* §4.5's createElement. The union and the dictionary's members are conversions, each a rest point. */
    {
        static const IdlArgType CREATE_EL[2] = { IDL_DOMSTRING, IDL_STRING_OR_DICT };
        /* ElementCreationOptions, in the IDL's order. flatten_creation_options tests the registry's brand. */
        static const IdlDictMember ELEMENT_CREATION_OPTIONS[] = {
            { "customElementRegistry", IDL_ANY,       false, NULL, 0 },
            { "is",                    IDL_DOMSTRING, false, NULL, 0 },
        };
        g_id_create_element = idl_method_id_step(ctx, CREATE_EL, 2, ELEMENT_CREATION_OPTIONS,
                                                 (int)(sizeof ELEMENT_CREATION_OPTIONS /
                                                       sizeof ELEMENT_CREATION_OPTIONS[0]),
                                                 &DOC_CREATE_EL_STEP, 0);
        idl_optional_from(1);
        idl_this_iface(document_is, "Document");
    }
    g_id_create_text = idl_method_id(ctx, IDL_1STR, 1, js_doc_create_text, 0);
    idl_this_iface(document_is, "Document");
    g_id_create_comment = idl_method_id(ctx, IDL_1STR, 1, js_doc_create_comment, 0);
    idl_this_iface(document_is, "Document");
    g_id_create_cdata = idl_method_id_step(ctx, IDL_1STR, 1, NULL, 0, &XN_DECL, 0);
    idl_this_iface(document_is, "Document");
    g_id_create_pi = idl_method_id_step(ctx, IDL_2STR, 2, NULL, 0, &XN_DECL, 1);
    idl_this_iface(document_is, "Document");
    g_id_doc_ctor = idl_method_id(ctx, NULL, 0, js_doc_ctor, 0);
    g_id_create_fragment = idl_method_id(ctx, NULL, 0, js_doc_create_fragment, 0);
    idl_this_iface(document_is, "Document");
    g_id_by_element_name = idl_method_id(ctx, IDL_1STR, 1, js_doc_by_element_name, 0);
    idl_this_iface(document_is, "Document");
    g_id_create_element_ns = idl_method_id_step(ctx, IDL_NSSTR_STR, 2, NULL, 0, &CEN_DECL, 0);
    idl_this_iface(document_is, "Document");
    {
        static const IdlArgType TRAVERSER[3] = { IDL_INTERFACE, IDL_UNSIGNED_LONG,
                                                 IDL_CALLBACK_INTERFACE_NULLABLE };
        g_id_create_iterator = idl_method_id(ctx, TRAVERSER, 3, js_doc_create_traverser, 0);
        idl_iface_brand(node_class_id());
        idl_optional_from(1);
        idl_this_iface(document_is, "Document");
        g_id_create_walker = idl_method_id(ctx, TRAVERSER, 3, js_doc_create_traverser, 1);
        idl_iface_brand(node_class_id());
        idl_optional_from(1);
        idl_this_iface(document_is, "Document");
    }
    g_id_create_range = idl_method_id(ctx, NULL, 0, js_doc_create_range, 0);
    idl_this_iface(document_is, "Document");
    g_id_create_event = idl_method_id(ctx, IDL_1STR, 1, js_doc_create_event, 0);
    idl_this_iface(document_is, "Document");
    {
        /* §4.5's importNode. Its default is the boolean false, a shallow import, where a union with a
           dictionary usually defaults to `{}`. */
        static const IdlArgType IMPORT_NODE[2] = { IDL_INTERFACE, IDL_BOOL_OR_DICT };
        /* ImportNodeOptions, in the IDL's order. doc_import_options tests the registry's brand. */
        static const IdlDictMember IMPORT_NODE_OPTIONS[] = {
            { "customElementRegistry", IDL_ANY,     false, NULL, 0 },
            { "selfOnly",              IDL_BOOLEAN, false, NULL, 0, NULL, IDL_DEFAULT_FALSE, NULL },
        };
        g_id_import_node = idl_method_id_step(ctx, IMPORT_NODE, 2, IMPORT_NODE_OPTIONS,
                                              (int)(sizeof IMPORT_NODE_OPTIONS /
                                                    sizeof IMPORT_NODE_OPTIONS[0]),
                                              &DOC_IMPORT_NODE_STEP, 0);
        idl_iface_brand(node_class_id());
        idl_optional_from(1);
        idl_arg_default(1, IDL_DEFAULT_FALSE, NULL);
        idl_this_iface(document_is, "Document");
    }
    {
        /* §4.5's adoptNode. The epilogue drains the adoptedCallback reactions before the value returns. */
        static const IdlArgType ONE_NODE[1] = { IDL_INTERFACE };
        g_id_adopt_node = idl_method_id_step(ctx, ONE_NODE, 1, NULL, 0, &DOC_ADOPT_STEP, 0);
        idl_iface_brand(node_class_id());
        idl_this_iface(document_is, "Document");
    }
    /* [CEReactions]: the epilogue drains the reactions. */
    g_id_title_set = idl_setter_id_step(ctx, IDL_DOMSTRING, false, &DOC_TITLE_SET_STEP, DOC_TITLE);
    g_id_dir_set = idl_setter_id(ctx, IDL_DOMSTRING, false, js_doc_set_html_member, DOC_DIR);
    /* [PutForwards=href], as on Window. */
    g_id_location_set = idl_setter_id_put_forwards(ctx, "location", "href");
    /* A pool entry is the agent's, so each is declared for its release (core/agent_state.h). */
    agent_state_id("document", &g_id_create_element, "§4.5's createElement machine");
    agent_state_id("document", &g_id_create_text, "§4.5's createTextNode");
    agent_state_id("document", &g_id_create_comment, "§4.5's createComment");
    agent_state_id("document", &g_id_create_cdata, "§4.5's createCDATASection");
    agent_state_id("document", &g_id_create_pi, "§4.5's createProcessingInstruction");
    agent_state_id("document", &g_id_doc_ctor, "§4.5's `new Document()`");
    agent_state_id("document", &g_id_create_fragment, "§4.5's createDocumentFragment");
    agent_state_id("document", &g_id_by_element_name, "HTML §3.1.7's getElementsByName");
    agent_state_id("document", &g_id_create_element_ns, "§4.5's createElementNS");
    agent_state_id("document", &g_id_create_iterator, "§4.5's createNodeIterator");
    agent_state_id("document", &g_id_create_walker, "§4.5's createTreeWalker");
    agent_state_id("document", &g_id_create_range, "§4.5's createRange");
    agent_state_id("document", &g_id_create_event, "§4.5's createEvent");
    agent_state_id("document", &g_id_import_node, "§4.5's importNode machine");
    agent_state_id("document", &g_id_adopt_node, "§4.5's adoptNode");
    agent_state_id("document", &g_id_title_set, "§3.1.7's `title` setter");
    agent_state_id("document", &g_id_dir_set, "§3.2.6.4's `dir` setter");
    agent_state_id("document", &g_id_location_set, "§3.1.1's `location` [PutForwards=href] setter");
}

static void document_install_members(JSContext *ctx, JSValueConst proto)
{
    idl_install_method(ctx, proto, "createElement", g_id_create_element);
    idl_install_method(ctx, proto, "createTextNode", g_id_create_text);
    idl_install_method(ctx, proto, "createComment", g_id_create_comment);
    idl_install_method(ctx, proto, "createCDATASection", g_id_create_cdata);
    idl_install_method(ctx, proto, "createProcessingInstruction", g_id_create_pi);
    idl_install_method(ctx, proto, "createDocumentFragment", g_id_create_fragment);
    idl_install_method(ctx, proto, "getElementsByName", g_id_by_element_name);
    {
        static const char *const NAMES[] = { "forms", "images", "scripts", "embeds", "links" };
        unsigned k;
        for (k = 0; k < sizeof(NAMES) / sizeof(NAMES[0]); k++)
            idl_install_accessor(ctx, proto, NAMES[k], js_doc_shortcut, (int)k, -1);
    }
    idl_install_method(ctx, proto, "createElementNS", g_id_create_element_ns);
    idl_install_method(ctx, proto, "importNode", g_id_import_node);
    idl_install_method(ctx, proto, "adoptNode", g_id_adopt_node);
    document_view_install(ctx, proto);
    /* §4.5's attribute factories, attr.c's. */
    attr_install_document_members(ctx, proto);
    idl_install_method(ctx, proto, "createNodeIterator", g_id_create_iterator);
    idl_install_method(ctx, proto, "createTreeWalker", g_id_create_walker);
    idl_install_method(ctx, proto, "createRange", g_id_create_range);
    idl_install_method(ctx, proto, "createEvent", g_id_create_event);
    /* The tree accessors and the strings. */

    /* Named residual. Not covered: the `body` setter, `plugins`, `execCommand`,
       `designMode`, `fonts`, `evaluate`, `hasStorageAccess` and the obsolete members of HTML §16.3, which no
       component installs. Next diff builds: the setter, then `execCommand`, whose
       absence is the one a page does not test for. Absence shows as: a TypeError at
       `document.execCommand("copy")`. */
    idl_install_accessor(ctx, proto, "documentElement", js_doc_tree, 0, -1);
    idl_install_accessor(ctx, proto, "body",           js_doc_tree, 1, -1);
    idl_install_accessor(ctx, proto, "head",           js_doc_tree, 2, -1);
    idl_install_accessor(ctx, proto, "doctype",        js_doc_tree, 3, -1);
    idl_install_accessor(ctx, proto, "URL",            js_doc_strings, 0, -1);
    idl_install_accessor(ctx, proto, "documentURI",    js_doc_strings, 0, -1);
    idl_install_accessor(ctx, proto, "contentType",    js_doc_strings, 1, -1);
    idl_install_accessor(ctx, proto, "compatMode",     js_doc_strings, 2, -1);
    idl_install_accessor(ctx, proto, "characterSet",   js_doc_strings, 3, -1);
    idl_install_accessor(ctx, proto, "charset",        js_doc_strings, 3, -1);
    idl_install_accessor(ctx, proto, "inputEncoding",  js_doc_strings, 3, -1);
    idl_install_accessor(ctx, proto, "implementation", js_doc_implementation, 0, -1);
    idl_install_accessor(ctx, proto, "title",       js_doc_html_members, DOC_TITLE, g_id_title_set);
    idl_install_accessor(ctx, proto, "dir",         js_doc_html_members, DOC_DIR,   g_id_dir_set);
    idl_install_accessor(ctx, proto, "defaultView", js_doc_html_members, DOC_DEFAULT_VIEW, -1);
    /* HTML §3.1.4's metadata, `cookie` and `referrer` among them, and §3.1.5's `readyState`. */
    document_metadata_install(ctx, proto);
    /* HTML §7.1.1.2's `domain`. */
    document_domain_install(ctx, proto);
    /* HTML §8.4's `write`, `writeln` and `close`. */
    document_write_install(ctx, proto);
    /* CSSOM §6.2.3's `styleSheets` and `adoptedStyleSheets`, which ShadowRoot installs too. */
    style_sheet_list_install_mixin(ctx, proto);
    /* DOM §4.2.5's `customElementRegistry`, which ShadowRoot has too. */
    custom_elements_install_document_or_shadow_root_member(ctx, proto);
}

/* HTML §7.1.7's policy container for a new Document. `csp` is the response's `Content-Security-Policy`, or the
   creator's list for a document made from no response; `csp_report_only` is the report-only header. A `<meta>`
   policy is appended later, by document_meta_csp_process. */
PolicyContainer *document_policy_new(const char *csp, const char *csp_report_only, const Origin *self_origin,
                                     SerializedEmbedderPolicy embedder, const char *integrity_policy,
                                     const char *referrer_policy)
{
    /* One self-origin for the list, since a `<meta>` policy comes inside the same response. */
    return policy_container_new(csp && *csp ? csp : NULL, csp_report_only, self_origin, referrer_policy, embedder,
                                integrity_policy);
}


const PolicyContainer *document_policy(JSContext *ctx)
{
    Document *d = doc_of(ctx);

    return d ? d->policy : worker_env_of(ctx)->policy;   /* a worker realm has its container in its environment
                                                            record */
}

bool document_upgrades_insecure_requests(JSContext *ctx)
{
    const Document *d = doc_of(ctx);

    return (d && d->embedder_upgrades_insecure) || policy_upgrades_insecure_requests(document_policy(ctx));
}

/* The container of any Document. NULL with no browsing context, which has no policies. */
const PolicyContainer *document_policy_of(const lxb_dom_document_t *dom)
{
    const Document *d = doc_rec(dom);

    DCHECK(d != NULL, "a document's policy container was asked of a tree with no record");
    return d->policy;
}

/* HTML §4.2.5.3 "Pragma directives"' content security policy state, run at the insertion of every element,
   whether the parser or a script inserts it, and, as Chrome 159.0.8154.112 does, at every change of an inserted
   `<meta>`'s `content` or `http-equiv`, each adding what the element then says. The policy is enforced on the
   element's node document, which need not be the realm's active one. */
void document_meta_csp_process(lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n;
    Document *d;
    char *delivered;

    DCHECK(el != NULL, "§4.2.5.3's content security policy state ran for no element — DOM §4.2.3's insertion "
                       "steps are given a node, so an absent one is a walk that reached past its own tree");
    n = lxb_dom_interface_node(el);
    d = doc_rec(n->owner_document);
    DCHECK(d != NULL,
           "§4.2.5.3's content security policy state ran in a document with no record — the insertion seam has "
           "already asserted a realm for this node's document, and a realm is a record, so an absence here is "
           "a node inserted into a tree nothing owns");
    /* Steps 1 to 4. NULL when this element delivers no policy. */
    delivered = html_meta_csp_policies(n);
    if (!delivered)
        return;
    if (!d->policy) {
        /* A document with no browsing context has no container, and nothing to enforce on. */
        DCHECK(document_active_realm_of((const lxb_dom_node_t *)n->owner_document) == NULL,
               "a `<meta>` delivered a policy to a Document that is a realm's ACTIVE document and holds no "
               "§7.1.7 policy container — every such Document gets one at document_install, so this is a "
               "creation path that did not run it, and the policy the page just installed would be enforced "
               "nowhere while every breakout was measured against a list that does not exist");
        free(delivered);
        return;
    }
    /* Step 5. The `document` object owns the storage that the flow's delta captures. */
    DCHECK(JS_IsObject(d->doc_obj),
           "a `<meta http-equiv>` enforced a policy upon a Document before its `document` object existed");
    policy_container_enforce_policies(d->realm, d->doc_obj, d->policy, delivered);
    free(delivered);
}

void document_meta_referrer_changed(lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n;
    Document *d;
    const char *policy;

    DCHECK(el != NULL, "§4.2.5.1's referrer steps ran for no element");
    n = lxb_dom_interface_node(el);
    policy = html_meta_referrer_policy(n);
    if (!policy) return;
    d = doc_rec(n->owner_document);
    DCHECK(d != NULL, "§4.2.5.1's referrer steps ran in a document with no record");
    /* No container, as above. */
    if (!d->policy) {
        DCHECK(document_active_realm_of((const lxb_dom_node_t *)n->owner_document) == NULL,
               "a `<meta name=referrer>` reached a Document that is a realm's ACTIVE document and holds no "
               "§7.1.7 policy container — document_install builds one for every such Document");
        return;
    }
    /* Step 6 of §4.2.5.1. */
    DCHECK(JS_IsObject(d->doc_obj),
           "a `<meta name=referrer>` set a Document's referrer policy before its `document` object existed");
    policy_container_set_referrer_policy(d->realm, d->doc_obj, d->policy, policy);
}

SandboxFlags document_active_sandbox_flags(JSContext *ctx) { return doc_here(ctx)->sandbox_flags; }

const PermissionsPolicy *document_permissions_policy(JSContext *ctx) { return doc_here(ctx)->permissions_policy; }

/* HTML §3.1.3 "Ancestor origins"' internal ancestor origin objects list creation steps, for a child being
   created by this instance, which holds the parent, the container and the child's origin. For a child in a peer
   instance the result crosses.

   A masked origin is replaced by an opaque one and not dropped, so the length is still the depth. Two opaque
   origins both serialize to `null` and are not same origin, so step 12.1 compares text only when the parent's
   origin is a tuple. */
/* Named residual. Not covered: the referrer policy at the start of the navigation. It is read from the
   container now, where §7.4.2.2 step 17 takes it into the target snapshot params with the sandboxing flags.
   Next diff builds: that record, passed in here. Absence shows as: an ancestor's origin unmasked after a page
   changed `referrerpolicy` while the frame was loading. */
static JSValue doc_compose_ancestor_origins(JSContext *ctx, JSValueConst parent_nav, JSValueConst container,
                                            const Origin *child_origin)
{
    JSValue out = JS_NewArray(ctx);
    uint32_t n = 0, i, nout = 0;
    JSContext *prealm;
    Document *pd;
    const Origin *porigin;
    const char *pser;
    bool masked = false, popaque;
    const char *rp;   /* borrowed */
    JSValue len;

    CHECK(!JS_IsException(out), "§3.1.3's ancestor origins list could not be allocated");
    DCHECK(window_proxy_is(parent_nav) && !window_proxy_is_remote(parent_nav),
           "§3.1.3's internal ancestor origin objects list creation steps were run against a parent navigable "
           "this instance does not hold — step 5 reads the parent Document's own list and steps 9, 11 and 12.1 read "
           "its ORIGIN RECORD, and neither exists in this heap for a peer's navigable. The composition belongs in "
           "the instance that holds the ancestors and its RESULT crosses as text");
    /* Step 5. */
    prealm = window_proxy_realm(ctx, parent_nav);
    pd = doc_here(prealm);
    DCHECK(pd != NULL && JS_IsArray(pd->ancestor_origin_strings),
           "§3.1.3's step 5 read a parent Document that has no INTERNAL ancestor origin objects list — every "
           "Document of this agent is given one by this same function at its creation, so a parent without one "
           "was installed past it and this child's list would silently start from nothing");
    porigin = window_proxy_origin(pd->proxy);
    DCHECK(porigin != NULL, "§3.1.3's step 11 needs the parent Document's origin and its navigable has none");
    popaque = origin_is_opaque(porigin);
    pser = origin_serialized(porigin);
    /* Steps 6 to 9. */
    rp = iframe_element_referrer_policy(container);
    DCHECK(rp != NULL, "§7.1.6 answered with no keyword — its two arms both return one (a state's corresponding "
                       "keyword, or the empty string), so a NULL is an arm that returned nothing at all and "
                       "steps 8-9 would read it as 'no policy' rather than crashing");
    if (!strcmp(rp, "no-referrer")) {
        masked = true;                                                              /* step 8 */
    } else if (!strcmp(rp, "same-origin")) {                                        /* step 9 */
        DCHECK(child_origin != NULL,
               "§3.1.3's step 9 compares this Document's origin against its parent's and the navigable being "
               "created has none — every navigable is created with the origin its Document will have, so an "
               "absent one is a create that had not computed it yet rather than a Document without one");
        masked = !origin_same(porigin, child_origin);
    }
    /* Steps 10 and 11, of which exactly one runs. */
    JS_DefinePropertyValueUint32(ctx, out, nout++,
                                 JS_NewString(ctx, masked ? "null" : (pser ? pser : "null")), JS_PROP_C_W_E);
    /* Step 12: the parent's own ancestors. */
    len = JS_GetPropertyStr(ctx, pd->ancestor_origin_strings, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue a = JS_GetPropertyUint32(ctx, pd->ancestor_origin_strings, i);
        const char *s = JS_ToCString(ctx, a);

        if (masked && !popaque && s && pser && !strcmp(s, pser)) {
            JS_DefinePropertyValueUint32(ctx, out, nout++, JS_NewString(ctx, "null"), JS_PROP_C_W_E);
        } else {
            /* Masking ends at the first ancestor that is not the parent's origin. */
            JS_DefinePropertyValueUint32(ctx, out, nout++, JS_DupValue(ctx, a), JS_PROP_C_W_E);
            masked = false;
        }
        JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, a);
    }
    /* A child's list is never empty. An empty one means that there is no parent, in the text that crosses
       instances too. */
    DCHECK(nout >= 1, "§3.1.3's steps returned an EMPTY list for a navigable that has a parent — steps 10-11 "
                      "append unconditionally (exactly one of the two runs), so an empty output is these steps having skipped it and the "
                      "child would report itself top-level");
    return out;
}

/* Gives the document its two lists. When the parent is a peer's, the creator composed the list and the record
   that made this instance carries it: an install cannot suspend for a cross-instance read. */
static void doc_create_ancestor_origins(JSContext *ctx, Document *d, JSValueConst nav_proxy)
{
    JSValue parent_nav = JS_UNDEFINED, container, out;

    /* A document with no browsing context has neither, which UNDEFINED says. An empty list would say that it is
       at the top. */
    if (!window_proxy_is(nav_proxy)) return;
    /* Steps 2 and 3: a top-level document has no ancestors. */
    /* Asked of the navigable, since the baseline holds no proxy for a peer's. */
    const bool peer_parent = window_proxy_parent_is_peer(nav_proxy);

    if (!peer_parent) parent_nav = window_proxy_parent_navigable(ctx, nav_proxy);
    if (!peer_parent && !window_proxy_is(parent_nav)) {
        out = JS_NewArray(ctx);
        CHECK(!JS_IsException(out), "§3.1.3's ancestor origins list could not be allocated");
    } else if (peer_parent) {
        const char *carried = window_proxy_remote_ancestor_origins(nav_proxy);

        DCHECK(carried != NULL,
               "§3.1.3's internal ancestor origin objects list is being created for a navigable whose PARENT "
               "is in another WASM instance, and the record that provisioned this instance stated NOTHING "
               "about it — the ancestors live in that peer, so its create ran these steps and the finished "
               "list is what crosses. Reading the silence as an empty list would make this Document report "
               "itself TOP-LEVEL to every `location.ancestorOrigins` read, which is a different fact and one "
               "no page can tell from the truth. The statement exists (core/frame/navigable.h's "
               "navigable_root_ancestor_origins, beside navigable_root_container) and this host did not make "
               "it: carry the notice's ancestor-origins field to it");
        DCHECK(document_ancestor_origins_serialized_has_ancestors(carried),
               "a navigable whose §7.3.1.3 PARENT is in another WASM instance was provisioned with §3.1.3's "
               "EMPTY list — the section's step 3 returns an empty output only when there is no container "
               "document, and §7.3.1.3 makes a navigable with a parent a CHILD navigable that has one. The "
               "two statements on that record contradict each other and one of them is about a different "
               "navigable");
        out = document_ancestor_origins_deserialize(ctx, carried);
    } else {
        container = window_proxy_container(ctx, nav_proxy);
        out = doc_compose_ancestor_origins(ctx, parent_nav, container, window_proxy_origin(nav_proxy));
        JS_FreeValue(ctx, container);
    }
    JS_FreeValue(ctx, parent_nav);
    d->ancestor_origin_strings = out;
    /* The public list, of the same strings. */
    d->ancestor_origins = dom_string_list_new(ctx, JS_DupValue(ctx, out));
}

bool document_has_trustworthy_ancestor(JSContext *ctx)
{
    const Document *d = doc_here(ctx);
    uint32_t n = 0;
    bool found = false;
    JSValue len;

    if (!JS_IsArray(d->ancestor_origin_strings)) return false;   /* no browsing context */
    len = JS_GetPropertyStr(ctx, d->ancestor_origin_strings, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (uint32_t i = 0; i < n && !found; i++) {
        JSValue v = JS_GetPropertyUint32(ctx, d->ancestor_origin_strings, i);
        const char *s = JS_ToCString(ctx, v);

        CHECK(s != NULL, "§3.1.3: OOM reading an ancestor's origin");
        found = strcmp(s, "null") != 0 && secure_context_url_potentially_trustworthy(s);
        JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, v);
    }
    return found;
}

/* The list that `location.ancestorOrigins` returns, [SameObject]. */
JSValue document_ancestor_origins(JSContext *ctx)
{
    Document *d = doc_here(ctx);

    DCHECK(!JS_IsUndefined(d->ancestor_origins),
           "§7.2.4's ancestorOrigins was asked of a Document with no ANCESTOR ORIGINS LIST — §7.3.2.1 gives "
           "one to every Document it creates, so a Document without one reached its realm by some other route "
           "and its ancestry was never recorded");
    return JS_DupValue(ctx, d->ancestor_origins);
}

/* The internal list as it crosses instances. See document.h. */
char *document_ancestor_origins_serialize(JSContext *ctx, JSValueConst list)
{
    uint32_t n = 0, i;
    size_t cap = 1;
    char *out;
    JSValue len;

    DCHECK(JS_IsArray(list),
           "§3.1.3's internal ancestor origin objects list was serialized for a peer instance from something "
           "that is not the list — every Document of this agent holds one as an Array of serialized origins "
           "and there is nothing else this record can be made of");
    len = JS_GetPropertyStr(ctx, list, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    /* A word and not an empty field, so a host that left the field out is told from a navigable with no ancestors. */
    if (n == 0) {
        out = reclaim_strdup(DOCUMENT_ANCESTOR_ORIGINS_SERIALIZED_NONE);
        CHECK(out != NULL, "document: OOM stating §3.1.3's empty ancestor list to a peer instance");
        return out;
    }
    for (i = 0; i < n; i++) {
        JSValue a = JS_GetPropertyUint32(ctx, list, i);
        const char *s = JS_ToCString(ctx, a);

        CHECK(s != NULL, "document: OOM reading §3.1.3's list to serialize it for a peer instance");
        cap += strlen(s) + 1;
        JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, a);
    }
    out = lexbor_malloc(cap);
    CHECK(out != NULL, "document: OOM serializing §3.1.3's ancestor list for a peer instance");
    out[0] = '\0';
    for (i = 0; i < n; i++) {
        JSValue a = JS_GetPropertyUint32(ctx, list, i);
        const char *s = JS_ToCString(ctx, a);

        CHECK(s != NULL, "document: OOM reading §3.1.3's list to serialize it for a peer instance");
        /* An origin's serialization holds no space: URL §3.2 "Host miscellaneous" forbids one in a host. */
        DCHECK(strchr(s, ' ') == NULL,
               "§7.1.1's serialization of an origin contains a SPACE and this record is space-separated — URL "
               "§3.2 \"Host miscellaneous\" makes SPACE a forbidden host code point, so a byte that reached "
               "here came from an origin record built somewhere that did not parse its host, and the peer "
               "would read one ancestor as two");
        DCHECK(*s != '\0' && strcmp(s, DOCUMENT_ANCESTOR_ORIGINS_SERIALIZED_NONE) != 0,
               "§3.1.3's list holds an entry that is empty or is this grammar's word for the EMPTY LIST — "
               "every entry is §7.1.1's serialization of an origin, which is `null` or a scheme-and-host, so "
               "an entry spelling the absence would make a one-ancestor list unreadable from a no-ancestor one");
        if (i != 0) strcat(out, " ");
        strcat(out, s);
        JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, a);
    }
    return out;
}

bool document_ancestor_origins_serialized_has_ancestors(const char *text)
{
    /* A CHECK, since the record comes from another instance. */
    CHECK(text != NULL && *text != '\0',
          "§3.1.3's internal ancestor origin objects list was read off a record that states NOTHING for it — "
          "an empty list and a list of ancestors are both answers a provisioning record makes, so an absent "
          "field is a host that stopped writing one, and reading it as the empty list tells a cross-origin "
          "frame it is the top of its own tree");
    return strcmp(text, DOCUMENT_ANCESTOR_ORIGINS_SERIALIZED_NONE) != 0;
}

JSValue document_ancestor_origins_deserialize(JSContext *ctx, const char *text)
{
    JSValue out;
    uint32_t nout = 0;
    const char *p;

    /* Each refusal here is a CHECK, since the bytes come from another instance. */
    CHECK(document_ancestor_origins_serialized_has_ancestors(text),
          "§3.1.3's list was rebuilt from a record that says there are NO ancestors — the empty list is a "
          "decision the READER of this record takes (a navigable with no parent has no container document, so "
          "step 3 returns an empty output), not a list to build, and a caller that reached here has not asked "
          "whether its navigable has a parent at all");
    out = JS_NewArray(ctx);
    CHECK(!JS_IsException(out), "§3.1.3's ancestor origins list could not be allocated");
    for (p = text; *p != '\0'; ) {
        const char *end = strchr(p, ' ');
        size_t n = end ? (size_t)(end - p) : strlen(p);

        CHECK(n > 0,
              "§3.1.3's list arrived from a peer instance with an EMPTY entry — every entry is §7.1.1's "
              "serialization of an origin, which is never the empty string, so a record holding one has a "
              "separator where an origin should be and every ancestor after it is at the wrong depth");
        JS_DefinePropertyValueUint32(ctx, out, nout++, JS_NewStringLen(ctx, p, n), JS_PROP_C_W_E);
        p = end ? end + 1 : p + n;
    }
    /* The composer's invariant, at this end. */
    CHECK(nout >= 1,
          "§3.1.3's list arrived from a peer instance stating that there ARE ancestors and parsed to none — "
          "the two ends of this record disagree about its grammar, and the answer it would install is the "
          "one an absent field would have given");
    return out;
}

/* See document.h. */
char *document_ancestor_origins_for_child(JSContext *ctx, JSValueConst container, const Origin *child_origin)
{
    /* The parent is this realm's navigable. Borrowed. */
    JSValueConst parent_nav = document_window_proxy(ctx);
    JSValue list;
    char *text;

    DCHECK(JS_IsObject(container),
           "§3.1.3's list was composed for a cross-instance child with no CONTAINER ELEMENT — §7.3.1.3's "
           "create-a-new-child-navigable is handed one and step 6 reads it, and an AUXILIARY navigable has no "
           "container document at all so its list is the EMPTY one and never this call's answer");
    list = doc_compose_ancestor_origins(ctx, parent_nav, container, child_origin);
    text = document_ancestor_origins_serialize(ctx, list);
    JS_FreeValue(ctx, list);
    return text;
}

/* Permissions Policy §7.2 "The permissionsPolicy object"'s declared origin of an element, which `'src'` in an
   `allow` attribute stands for. It is read off the element, so a frame that redirected to another origin is not
   given the feature. Each opaque arm makes a fresh origin, which matches nothing. */
static const Origin *doc_declared_origin(lxb_dom_node_t *el, SandboxFlags document_flags,
                                         const Origin *document_origin)
{
    lxb_dom_element_t *e = (lxb_dom_element_t *)el;
    const lxb_char_t  *v;
    size_t             n = 0;
    UrlRecord          url, base;
    const char        *base_url;
    bool               have_base;
    const Origin      *o;

    /* Presence decides at all three attributes. */
    if (document_flags & SANDBOX_ORIGIN)                                    /* step 1 */
        return origin_opaque_new();
    if (lxb_dom_element_has_attribute(e, (const lxb_char_t *)"sandbox", 7)) {
        v = lxb_dom_element_get_attribute(e, (const lxb_char_t *)"sandbox", 7, &n);
        if (sandbox_parse_directive(v ? (const char *)v : "", v ? n : 0) & SANDBOX_ORIGIN)   /* step 2 */
            return origin_opaque_new();
    }
    if (lxb_dom_element_has_attribute(e, (const lxb_char_t *)"srcdoc", 6))
        return document_origin;                                             /* step 3 */
    if (!lxb_dom_element_has_attribute(e, (const lxb_char_t *)"src", 3))
        return document_origin;                                             /* step 5 */
    n = 0;
    v = lxb_dom_element_get_attribute(e, (const lxb_char_t *)"src", 3, &n);
    /* An empty `src` is parsed too: a `<base href>` can move it off the document's origin. */
    base_url = document_base_url_of(el->owner_document);
    url_record_init(&base);
    have_base = base_url && *base_url && url_parse(&base, base_url, strlen(base_url), NULL);
    o = url_parse(&url, v ? (const char *)v : "", v ? n : 0, have_base ? &base : NULL)   /* step 4 */
        ? origin_of_url(&url) : document_origin;                            /* or step 5 on a failure */
    url_record_free(&url);
    url_record_free(&base);
    return o;
}

/* Permissions Policy §9.5's policy for a navigable with this container, read off the element and its node
   document. Only an `iframe` has a container policy (§9.4 step 1). A null container is a top-level one, for
   which every feature is enabled, so a container in a peer's instance must not come here as null: the caller
   below tells the two apart. */
PermissionsPolicy *document_permissions_policy_for_container(JSValueConst container, const Origin *origin)
{
    const PermissionsPolicy *container_doc_policy = NULL;
    const Origin *container_doc_origin = NULL;
    const Origin *container_declared_origin = NULL;
    const lxb_char_t *allow = NULL;
    size_t allow_len = 0;
    bool allowfullscreen = false;

    if (JS_IsObject(container)) {
        lxb_dom_node_t *el = node_of(container);
        Document *cd;

        DCHECK(el != NULL && el->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "§7.3.1.3's container of this navigable is not an ELEMENT — §9.4's process-permissions-policy-"
               "attributes reads an `allow` attribute off it and §9.7 reads its node document, and a container "
               "that is not an element is a navigable whose creating operation recorded something else");
        cd = doc_rec(el->owner_document);
        DCHECK(cd != NULL && !JS_IsUndefined(cd->proxy),
               "§9.7's \"container's node document\" has no record with a navigable — the container element is "
               "in this heap, so the document holding it is a Document of this agent and every such Document is "
               "installed with its §7.2.3 WindowProxy; without one there is no origin for step 7 to compare");
        container_doc_policy = cd->permissions_policy;
        container_doc_origin = window_proxy_origin(cd->proxy);
        DCHECK(container_doc_policy != NULL,
               "§9.7's \"container's node document\" holds no permissions policy while holding a navigable — "
               "§9.5 runs for every Document a navigable is given, so a container document without one was "
               "installed past it and its own inheritance is unknown rather than empty");
        /* §9.4. The declared origin is read by a directive with no target list too. */
        if (lxb_html_tree_node_is(el, LXB_TAG_IFRAME)) {
            allow = lxb_dom_element_get_attribute((lxb_dom_element_t *)el, (const lxb_char_t *)"allow", 5,
                                                  &allow_len);
            /* §9.4 step 3: a boolean attribute, so its presence counts. */
            allowfullscreen = lxb_dom_element_has_attribute((lxb_dom_element_t *)el,
                                                           (const lxb_char_t *)"allowfullscreen", 15);
            container_declared_origin = doc_declared_origin(el, cd->sandbox_flags, container_doc_origin);
        }
    }
    return permissions_policy_create(container_doc_policy, container_doc_origin, (const char *)allow,
                                     allow_len, allowfullscreen, container_declared_origin, origin);
}

/* Permissions Policy §9.6 "Create a Permissions Policy for a navigable from response". `header_value` is
   `Permissions-Policy`, or `Permissions-Policy-Report-Only` for the report-only policy.

   Step 1 is about the container. When that is in a peer's instance, the creator ran §9.5 and the record that
   made this instance carries the answer. */
static PermissionsPolicy *document_create_permissions_policy(JSContext *ctx, JSValueConst nav_proxy,
                                                             const char *header_value)
{
    JSValue container = window_proxy_container(ctx, nav_proxy);
    PermissionsPolicy *policy;

    if (!JS_IsObject(container)) {
        if (window_proxy_parent_is_peer(nav_proxy)) {
            const char *carried = window_proxy_remote_container(nav_proxy);

            DCHECK(carried != NULL,
                   "Permissions Policy §9.5 is creating a policy for a navigable whose §7.3.1.3 CONTAINER is "
                   "in another WASM instance, and the record that provisioned this instance stated NOTHING "
                   "about it — this navigable has a parent, so §7.3.1.3 makes it a CHILD NAVIGABLE and a child "
                   "navigable has a container. Reading that silence as a null container takes §9.7 step 1 and "
                   "returns `Enabled` for every supported feature, which hands a cross-origin child the "
                   "`cross-origin-isolated` capability its embedder was never asked about. The statement "
                   "exists (core/frame/navigable.h's navigable_root_container, beside navigable_root) and this "
                   "host did not make it: carry the notice's container field to it");
            DCHECK(permissions_policy_serialized_has_container(carried),
                   "a navigable whose §7.3.1.3 PARENT is in another WASM instance was provisioned with §9.5's "
                   "\"container is null\" — the section defines a CHILD NAVIGABLE as one whose parent is "
                   "non-null and gives it a container element, so the two statements on that record "
                   "contradict each other and one of them is about a different navigable");
            JS_FreeValue(ctx, container);
            /* Step 1's answer, carried. Steps 2 to 4 are about this document's response. */
            policy = permissions_policy_deserialize(carried);
            permissions_policy_apply_response(policy, header_value, window_proxy_origin(nav_proxy));
            return policy;
        }
    }
    /* Step 1. */
    policy = document_permissions_policy_for_container(container, window_proxy_origin(nav_proxy));
    JS_FreeValue(ctx, container);
    /* Steps 2 to 4. */
    permissions_policy_apply_response(policy, header_value, window_proxy_origin(nav_proxy));
    return policy;
}

/* HTML §4.8.5's allowed to use. See document.h. */
bool document_allowed_to_use(JSContext *ctx, PermissionsPolicyFeature feature)
{
    Document *d = doc_here(ctx);

    /* Step 1. */
    if (d->permissions_policy == NULL)
        return false;
    /* Step 2. */
    if (!document_fully_active(ctx))
        return false;
    /* Step 3, and step 4 otherwise. */
    {
        const Origin *origin = window_proxy_origin(d->proxy);

        return permissions_policy_is_feature_enabled_in_document(d->permissions_policy,
                                                                 d->report_only_permissions_policy, feature,
                                                                 origin, origin, true) == PP_ENABLED;
    }
}

JSValueConst document_window_proxy(JSContext *ctx)
{
    Document *d;

    /* A dedicated worker answers with its owner's navigable. */
    if (!doc_of(ctx)) return document_window_proxy(worker_env_of(ctx)->owner);
    d = doc_here(ctx);
    DCHECK(!JS_IsUndefined(d->proxy), "this realm's WindowProxy was read before its Document was installed — "
                                      "§7.2.3 gives a navigable ONE, and it is minted with the realm");
    return d->proxy;
}

bool document_realm_actively_needed(JSContext *ctx)
{
    if (!doc_of(ctx)) return document_realm_actively_needed(worker_env_of(ctx)->owner);
    return document_fully_active(ctx);
}

bool document_fully_active(JSContext *ctx)
{
    Document *d = doc_here(ctx);
    JSValue cur;
    bool ok = true;

    /* A document with no browsing context has no Window that could be inactive, so its algorithms go on. */
    if (!window_proxy_is(d->proxy))
        return true;
    /* A navigation has moved the navigable to another document, while a flow still runs in this one's realm.
       Per flow. */
    if (window_proxy_doc(d->proxy) != d->doc)
        return false;
    cur = JS_DupValue(ctx, d->proxy);
    for (;;) {
        JSValue parent;
        if (window_proxy_closed(ctx, cur)) { ok = false; break; }
        /* HTML §7.3.3 "Fully active documents", over the navigable tree of this timeline. The container
           document is the parent's active document, whose realm this must not create. */

        /* Named residual. Not covered: a parent held by another instance, where the walk ends as at a top-level
           navigable. Next diff builds: the question asked of that instance, a suspend point. Absence shows as:
           a cross-origin frame that is still fully active after an ancestor of its container was removed. */
        parent = window_proxy_parent_navigable(ctx, cur);
        if (!window_proxy_is(parent) || window_proxy_is_remote(parent)) {
            JS_FreeValue(ctx, parent);
            break;
        }
        JS_FreeValue(ctx, cur);
        cur = parent;
    }
    JS_FreeValue(ctx, cur);
    return ok;
}

bool document_global_not_fully_active(JSContext *realm)
{
    DCHECK(realm != NULL, "a realm's global was asked whether its Document is fully active with no realm named");
    return doc_of(realm) != NULL && !document_fully_active(realm);
}

uint32_t document_doc(JSContext *ctx) { return doc_here(ctx)->doc; }

/* A dedicated worker realm's environment record, in a realm value whose object has it as its opaque. */

static JSClassID g_env_slot = JS_INVALID_CLASS_ID, g_env_class;
/* Web IDL §3.7.1 "Interface object"'s [[Unforgeables]] of Document, per realm. */
static JSClassID g_unforgeables_slot = JS_INVALID_CLASS_ID;

static void worker_env_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id;
    WorkerEnvironment *e = JS_GetAnyOpaque(val, &id);

    (void)rt;
    if (!e) return;
    policy_container_free(e->policy);
    free(e->url);
    JS_FreeContext(e->owner);
    free(e);
}

static WorkerEnvironment *worker_env_of(JSContext *ctx)
{
    JSValue v = realm_value_get(ctx, g_env_slot);
    WorkerEnvironment *e = JS_GetOpaque(v, g_env_class);

    JS_FreeValue(ctx, v);   /* the realm's slot keeps the object */
    DCHECK(e != NULL, "a worker realm's environment slot holds no environment record");
    return e;
}

uint32_t document_environment_doc(JSContext *ctx)
{
    Document *d = doc_of(ctx);

    return d ? d->doc : worker_env_of(ctx)->doc;
}

void document_set_worker_environment(JSContext *ctx, JSContext *owner, const char *url)
{
    WorkerEnvironment *e;
    JSValue obj;

    DCHECK(doc_of(ctx) == NULL, "a realm with its own Document was given a worker's environment");
    e = lexbor_calloc(1, sizeof *e);
    CHECK(e != NULL, "document: OOM building a worker's environment record");
    e->doc = document_environment_doc(owner);
    e->url = reclaim_strdup(url);
    CHECK(e->url != NULL, "document: OOM copying a worker's url");
    e->owner = JS_DupContext(owner);
    /* HTML §7.1.7: a worker from a blob URL has its owner's policy container. */

    /* Named residual. Not covered: a worker fetched over HTTP(S), whose policy is its own response's. Next diff
       builds: the container set from that response when the worker's script arrives. Absence shows as: such a
       worker held to its owner's CSP. */
    e->policy = policy_container_clone(document_policy(owner));
    obj = JS_NewObjectProtoClass(ctx, JS_NULL, g_env_class);
    CHECK(!JS_IsException(obj), "document: OOM holding a worker's environment record");
    JS_SetOpaque(obj, e);
    realm_value_set(ctx, g_env_slot, obj);
}

JSValueConst document_object(JSContext *ctx) { return doc_here(ctx)->doc_obj; }

/* Selection API §4.1's getSelection, for the receiver. */
JSValue document_selection(JSContext *ctx, JSValueConst doc)
{
    Document *d = doc_receiver(ctx, doc);

    if (!d) return JS_EXCEPTION;
    DCHECK(JS_IsUndefined(d->selection) == JS_IsUndefined(d->win_obj),
           "a Document has a browsing context and no selection, or a selection and no browsing context — "
           "Selection API §2 gives one to exactly the documents that have one, and document_install is the "
           "single line that builds both");
    if (JS_IsUndefined(d->selection)) return JS_NULL;
    return JS_DupValue(ctx, d->selection);
}

/* Selection API §2: document.open() gives the document a new selection. It is the running flow's write: a
   sibling that opened nothing keeps the old one, which the delta holds. A document with no browsing context
   still has none. */
void document_replace_selection(JSContext *ctx, JSValueConst doc)
{
    Document *d = doc_receiver(ctx, doc);
    JSValue fresh;

    if (!d) return;
    if (JS_IsUndefined(d->selection)) return;
    cow_capture_host_record(d->doc_obj, &d->selection, &DOC_SELECTION_REC);
    fresh = selection_new(ctx, doc);
    DCHECK(!JS_IsException(fresh),
           "Selection API §2's replacement could not mint the new selection — §8.4.1's steps have already "
           "emptied the tree by the time this runs, so leaving the old one would hold a Selection over a tree "
           "that no longer exists, which is the state this replacement exists to end");
    cow_record_set(ctx, d->doc_obj, &d->selection, &DOC_SELECTION_REC, &d->selection, fresh);
}

/* The agent's half: the classes, the member declarations, and the sub-components whose installs
   document_install_proto runs. */
void document_init(JSContext *ctx)
{
    /* A Document has named properties, so its wrappers are Web IDL §3.9's legacy platform objects.
       XMLDocument's class is only a prototype's slot. */
    JSClassDef d = { "Document", .exotic = document_named_exotic() };

    DCHECK(g_document_rt == NULL,
           "document_init ran twice — §4.5's interface, its fifteen member declarations and the ten "
           "sub-components below are declared once per AGENT, and a second declaration re-mints the class every "
           "wrapper of the first agent is already branded with");
    g_document_rt = JS_GetRuntime(ctx);
    JS_NewClassID(JS_GetRuntime(ctx), &g_document_class);
    JS_NewClass(JS_GetRuntime(ctx), g_document_class, &d);
    node_claim_type(LXB_DOM_NODE_TYPE_DOCUMENT, g_document_class);
    node_set_document_class(g_document_class);   /* its wrappers' class */
    {
        /* XMLDocument does not claim the node type: the record decides between the two interfaces. */
        JSClassDef xd = { "XMLDocument" };
        JS_NewClassID(JS_GetRuntime(ctx), &g_xml_document_class);
        JS_NewClass(JS_GetRuntime(ctx), g_xml_document_class, &xd);
    }
    /* Before any record exists; doc_rec_new asserts it. */
    JS_SetContextMarkHook(JS_GetRuntime(ctx), document_realm_mark);
    g_ready_slot = realm_value_declare(ctx, "HTML current document readiness");
    g_showing_slot = realm_value_declare(ctx, "HTML §7.5.9 page showing");
    g_env_slot = realm_value_declare(ctx, "a dedicated worker realm's environment record");
    g_unforgeables_slot = realm_value_declare(ctx, "Web IDL §3.7.1 Document's [[Unforgeables]]");
    {
        JSClassDef ed = { "WorkerEnvironment", .finalizer = worker_env_finalizer };
        JS_NewClassID(JS_GetRuntime(ctx), &g_env_class);
        CHECK(JS_NewClass(JS_GetRuntime(ctx), g_env_class, &ed) == 0,
              "the worker environment record's class could not be registered");
    }
    document_declare_members(ctx);
    document_metadata_init(ctx);
    document_view_init(ctx);
    document_domain_init(ctx);
    document_write_init(ctx);
    document_current_script_init(ctx);
    document_fragment_init(ctx);   /* before a fragment is wrapped */
    shadow_root_init(ctx);         /* after DocumentFragment, whose prototype it inherits */
    slot_init(ctx);
    document_type_init(ctx);       /* before a doctype is wrapped */
    dom_implementation_init(ctx);
    /* After element_init, which declares the Range class that addRange brands against. */
    selection_init(ctx);
    selection_change_declare(ctx);
    page_visibility_init(ctx);
    /* HTML §3.1.5's document load timing info is a Document's, built by document_install_proto below. */
    document_load_timing_init(ctx);
    /* HTML §3.1.6's render-blocking element set is a Document's, built by document_install_proto below. */
    render_blocking_init(ctx);
    script_blocking_init(ctx);   /* HTML §4.2.7 */
    /* HTML §6.6's focused area is a Document's state too, and focus_install_document_members runs from
       document_install_proto below, so its declaration is paired here. */
    focus_init(ctx);
    autofocus_init(ctx);
    http_refresh_init(ctx);
    /* The regions of unknown markup, which HTML §7.2.2.3's named access asks. */
    unknown_markup_init(ctx);
    data_block_init(ctx);
    fullscreen_init(ctx);
    document_named_init(ctx);
    realm_declare_intrinsic(document_install_proto);
    /* One claim for the agent: document_lifecycle_step answers for every document of it. document_agent_free
       gives it back. */
    engine_set_document_done_hook(document_lifecycle_step);
    engine_set_parse_end_hooks(document_parse_end_due, document_parse_end_step);   /* §13.2.7 step 4 */
    DCHECK(g_doc_ready_stepid < 0 && g_doc_load_stepid < 0 && g_doc_dcl_stepid < 0,
           "§3.1.5's readiness machine or one of §13.2.7's task machines was registered twice in one agent");
    g_doc_ready_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &doc_ready_def);
    CHECK(g_doc_ready_stepid >= 0, "§3.1.5's readiness machine could not be registered with this runtime");
    agent_state_id("document", &g_doc_ready_stepid, "§3.1.5's readiness update machine");
    g_doc_load_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &doc_load_def);
    CHECK(g_doc_load_stepid >= 0, "§13.2.7 step 11's task machine could not be registered with this runtime");
    agent_state_id("document", &g_doc_load_stepid, "§13.2.7 step 11's load task machine");
    g_doc_dcl_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &doc_dcl_def);
    CHECK(g_doc_dcl_stepid >= 0, "§13.2.7 step 8's task machine could not be registered with this runtime");
    agent_state_id("document", &g_doc_dcl_stepid, "§13.2.7 step 8's DOMContentLoaded task machine");
    agent_state_ptr("document", &g_document_rt,
                    "the runtime §4.5's interface and its ten sub-components declared into, and the latch");
    agent_state_class("document", &g_document_class, "§4.5's interface prototype slot and brand");
    agent_state_class("document", &g_xml_document_class, "DOM §4.5's XMLDocument interface prototype slot");
    agent_state_realm_slot("document", &g_env_slot, "a dedicated worker realm's environment record");
    agent_state_realm_slot("document", &g_unforgeables_slot, "the per-realm slot Document's [[Unforgeables]] lives in");
    agent_state_class("document", &g_env_class, "a dedicated worker realm's environment record class");
    agent_state_realm_slot("document", &g_ready_slot,
                           "the per-realm slot §3.1.5's current document readiness lives in");
    agent_state_realm_slot("document", &g_showing_slot, "the per-realm slot §7.5.9's page showing lives in");
}

/* Document.prototype and the records of a realm that has no document yet. */
void document_install_proto(JSContext *ctx)
{
    JSValue proto, base, prev;

    prev = JS_GetClassProto(ctx, g_document_class);
    DCHECK(JS_IsNull(prev), "document_install_proto ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = node_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "Document.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "Document");
    document_install_members(ctx, proto);
    {
        /* Web IDL §3.7.1's [[Unforgeables]]: `location`, whose assignment is forwarded to its `href`. Built
           with the realm, so every Document shares the functions. */
        JSValue unforgeables = JS_NewObjectProto(ctx, JS_NULL);

        CHECK(!JS_IsException(unforgeables), "Document's [[Unforgeables]] could not be allocated");
        idl_install_accessor_unforgeable(ctx, unforgeables, "location", js_doc_location, 0, g_id_location_set);
        realm_value_set(ctx, g_unforgeables_slot, unforgeables);
    }
    event_target_install_handlers(ctx, proto, EH_GLOBAL | EH_DOCUMENT);
    idl_members_excluded(ctx, proto, "Document", TOUCH_EXCLUDED,
                         (int)(sizeof(TOUCH_EXCLUDED) / sizeof(TOUCH_EXCLUDED[0])),
                         "Touch Events Level 2, `Extensions to the GlobalEventHandlers mixin`: \"For user "
                         "agents where expose legacy touch event APIs is false, this mixin must not be "
                         "implemented.\" This agent's `expose legacy touch event APIs` is false — TouchEvent, "
                         "Touch and TouchList are absent, so a touch handler would have nothing to be handed");
    /* Not ChildNode: a document has no parent. */
    node_install_parent_mixin(ctx, proto, document_is, "Document");
    node_install_by_name_lookups(ctx, proto, document_is, "Document");
    node_install_nonelement_parent_mixin(ctx, proto, document_is, "Document");
    page_visibility_install(ctx, proto);
    document_load_timing_install(ctx);
    render_blocking_install(ctx);
    script_blocking_install(ctx);
    /* HTML §6.6.6's `activeElement` (DocumentOrShadowRoot) and `hasFocus()`, and this realm's initial focused area,
       the viewport, built with the realm so it is baseline. */
    focus_install_document_members(ctx, proto);
    selection_install_document_members(ctx, proto);
    fullscreen_install_document_members(ctx, proto);
    animation_timeline_install_document_members(ctx, proto);
    animatable_install_document_or_shadow_root_members(ctx, proto);
    document_current_script_install(ctx, proto);
    /* With the realm, so that a flow finds the lists there. */
    autofocus_install_document(ctx);
    http_refresh_install_document(ctx);
    unknown_markup_install_document(ctx);
    data_block_install_document(ctx);
    {
        /* XMLDocument.prototype, which has no members of its own. Before JS_SetClassProto takes `proto`. */
        JSValue xproto = JS_NewObjectProto(ctx, proto);

        CHECK(!JS_IsException(xproto), "XMLDocument.prototype could not be allocated");
        idl_interface_tag(ctx, xproto, "XMLDocument");
        JS_SetClassProto(ctx, g_xml_document_class, xproto);
    }
    JS_SetClassProto(ctx, g_document_class, proto);
    /* The realm's load record (see g_ready_slot), built with the realm so that it is baseline. */
    {
        JSValue rec = JS_NewObjectProto(ctx, JS_NULL);
        CHECK(!JS_IsException(rec), "this realm's document-readiness record could not be allocated");
        JS_SetPropertyStr(ctx, rec, "stage", JS_NewInt32(ctx, 0));
        JS_SetPropertyStr(ctx, rec, "dcl", JS_FALSE);
        JS_SetPropertyStr(ctx, rec, "load", JS_FALSE);
        JS_SetPropertyStr(ctx, rec, "parser", JS_FALSE);
        JS_SetPropertyStr(ctx, rec, "style", JS_FALSE);
        JS_SetPropertyStr(ctx, rec, "aborted", JS_FALSE);
        JS_SetPropertyStr(ctx, rec, "loadedAt", JS_NULL);   /* null until the document is completely loaded */
        JS_SetPropertyStr(ctx, rec, "delays", JS_NewInt32(ctx, 0));
        JS_SetPropertyStr(ctx, rec, "frames", JS_NewObjectProto(ctx, JS_NULL));   /* document_child_frames */
        realm_value_set(ctx, g_ready_slot, rec);
    }
    /* Page showing, also baseline. */
    {
        JSValue rec = JS_NewObjectProto(ctx, JS_NULL);
        CHECK(!JS_IsException(rec), "this realm's §7.5.9 page-showing record could not be allocated");
        JS_SetPropertyStr(ctx, rec, "showing", JS_NewInt32(ctx, 0));
        realm_value_set(ctx, g_showing_slot, rec);
    }
}

/* DOM §4.5's type and content type as one value. See document.h. */
DocumentKind document_kind(bool is_xml, const char *content_type)
{
    DocumentKind k;

    DCHECK(content_type != NULL && content_type[0] != '\0',
           "a Document was created with no content type — §4.5 gives every document one and every algorithm "
           "that creates a Document states it (HTML §7.5.2's literal \"text/html\", §7.5.3's and §7.5.4's "
           "computed type, §4.5.1's own arguments), so an absent one is a creation that skipped its own step");
    DCHECK(strlen(content_type) < sizeof k.content_type,
           "a Document's content type does not fit the record — §4.2 \"MIME type\"'s essence is what a "
           "creation states here and this buffer was sized for one, so a longer string is either a full "
           "serialization (parameters and all, which §7.5.1 does not pass) or a type this build should size "
           "for; truncating it would store bytes no MIME type parse produced");
    k.is_xml = is_xml;
    snprintf(k.content_type, sizeof k.content_type, "%s", content_type);
    return k;
}

/* The type of the initial about:blank, which has no response (HTML §7.3.2.1). */
DocumentKind document_kind_initial_about_blank(void)
{
    return document_kind(/*is_xml*/false, "text/html");
}

/* A document's record, linked from the Lexbor document's `user` slot, which Lexbor keeps for its embedder. */
static Document *doc_rec_new(JSContext *ctx, lxb_html_document_t *dom, const char *url, DocumentInterface iface,
                             DocumentKind kind, const char *about_base_url, bool is_iframe_srcdoc)
{
    lxb_dom_document_t *dd = lxb_dom_interface_document(dom);
    Document *d;
    const char *type = kind.content_type;

    DCHECK(dom != NULL, "a document record was built for no document");
    DCHECK(type != NULL && type[0] != '\0',
           "a document record was built with no content type — §4.5's `contentType` is state every document "
           "has, and a record that never received one would answer for its document with an empty string that "
           "no parse, no createDocument and no clone could have produced");
    DCHECK(dd->user == NULL, "a second record was built for one Lexbor document — the first would be leaked and "
                             "every node of the tree would answer through whichever won");
    /* Without the hook the realm could not be collected; see doc_rec_refs. */
    DCHECK(JS_GetContextMarkHook(JS_GetRuntime(ctx)) == document_realm_mark,
           "a Document record was built in a runtime that does not report this component's records to the "
           "collector — document_init declares document_realm_mark, and without it every reference the record "
           "holds is one gc_decref cannot subtract, so the realm the record points back into is a cycle with an "
           "invisible edge and is uncollectable for the life of the runtime");
    d = c_alloc_record(sizeof *d);
    d->book = lexbor_calloc(1, sizeof *d->book);
    CHECK(d->book != NULL, "document: OOM naming a document");
    d->addr = c_alloc_record(sizeof *d->addr);
    d->realm = ctx;
    d->dom = dom;
    d->doc_obj = JS_UNDEFINED;
    d->win_obj = JS_UNDEFINED;
    d->proxy = JS_UNDEFINED;
    d->impl = JS_UNDEFINED;
    /* document_install builds one for a document with a browsing context. */
    d->selection = JS_UNDEFINED;
    d->ancestor_origins = JS_UNDEFINED;
    d->ancestor_origin_strings = JS_UNDEFINED;
    /* A zeroed JSValue is the integer 0. */
    d->addr->value = JS_UNDEFINED;
    /* The first address, a string: the document was made from it. A computed one comes through
       document_set_url. */
    d->addr->bytes = doc_addr_intern(d, url ? url : "");
    d->addr->value = JS_NewString(ctx, url ? url : "");
    CHECK(!JS_IsException(d->addr->value), "document: OOM naming a document's address");
    d->addr->nav = 0;
    doc_addr_assert_agrees(ctx, d);
    /* §7.4's about base URL, which has no setter: the parse asks for a base URL at the first `<base>` or
       `<iframe>` it inserts. No flow can read it yet, so nothing is captured. */
    DCHECK(about_base_url == NULL || about_base_url[0] != '\0',
           "§7.4's about base URL was stated as the EMPTY STRING at a Document's creation — a null one is the "
           "ABSENCE of the fact, which is what every Document created from a response has, and §2.4.3 "
           "\"Document base URLs\" tests the stored value for null rather than for emptiness, so an empty one "
           "would be returned as this Document's fallback base URL and every relative URL in it would resolve "
           "against nothing");
    if (about_base_url) d->base.about = doc_addr_intern(d, about_base_url);
    /* Asserted here, where the caller can be named, and not at §2.4.3 step 1's read. */
    DCHECK(!is_iframe_srcdoc || about_base_url != NULL,
           "an IFRAME SRCDOC DOCUMENT was created with no about base URL. HTML §4.8.5 \"The `iframe` "
           "element\"'s process-the-iframe-attributes step 1 confers this class on the Document its srcdoc "
           "navigation produces, and §2.4.3 \"Document base URLs\"' fallback base URL step 1 asserts a "
           "non-null about base URL for exactly it — a srcdoc document has no address of its own to fall back "
           "to, so without one every relative URL in it resolves against `about:srcdoc`, whose opaque path "
           "cannot be a base. Pass §7.4.2.2 \"Beginning navigation\"'s initiatorBaseURLSnapshot beside the "
           "resource: the two are rows of ONE constructor (§7.4.5's create navigation params from a srcdoc "
           "resource reads the body AND the about base URL off the same entry), and a creation carrying one "
           "of them is half of it");
    d->is_iframe_srcdoc = is_iframe_srcdoc;
    d->referrer = doc_addr_intern(d, "");
    snprintf(d->content_type, sizeof d->content_type, "%s", type);
    d->is_xml = kind.is_xml;
    d->iface = iface;
    /* The default. document_set_encoding writes what the sniffing found. */
    d->encoding = encoding_utf8();
    dd->user = d;
    return d;
}

/* Release a record and what it holds, but not the tree. The wrappers of the tree's nodes are in the identity
   map, so the references go back before the tree is freed. Nothing is written into the record: a release can
   run inside a flow. */
static void doc_rec_release(Document *d)
{
    JSContext *ctx = d->realm;

    /* First, so that a finalizer below that asks for this document's record gets none. */
    if (d->dom)
        lxb_dom_interface_document(d->dom)->user = NULL;
    /* Before the references: a DOMImplementation that the page kept outlives this record and points at the
       Lexbor document. */
    dom_implementation_detach(ctx, d->impl);
    doc_rec_refs(d, doc_ref_release, NULL);
    /* The inert template document's record goes with this one; its tree goes with this tree. */
    if (doc_inert_rec(d)) doc_rec_release(doc_inert_rec(d));
    doc_addrs_free(d);
    DCHECK(d->book->created == NULL,
           "a Document record was released with the realm's baseline chain still on it — document_free releases "
           "the chain before the active record, so the documents on it would be leaked with their trees");
    free(d->book);
    c_free_record(d->addr);
    policy_container_free(d->policy);
    permissions_policy_free(d->permissions_policy);
    permissions_policy_free(d->report_only_permissions_policy);
    header_values_free(d->xfo, d->n_xfo);
    c_free_record(d);
}

/* For a document that a flow's delta owns and is about to destroy. */
void document_record_release(lxb_html_document_t *dom)
{
    Document *d = doc_rec(lxb_dom_interface_document(dom));

    if (!d) return;   /* the realm's path has released it */
    DCHECK(!d->owned, "a document the REALM owns was destroyed through the delta's path — two owners for one "
                      "tree is one free too many");
    doc_rec_release(d);
}

/* Whether the record is still there to release. See document.h. */
bool document_record_names(lxb_html_document_t *dom)
{
    return dom && doc_rec(lxb_dom_interface_document(dom)) != NULL;
}

/* For a document that the realm owns. The record goes first, so the destroy finds nothing to release. */
static void doc_rec_free(JSContext *ctx, Document *d)
{
    lxb_html_document_t *dom = d->owned ? d->dom : NULL;

    (void)ctx;
    doc_rec_release(d);
    if (dom)
        dom_cow_destroy_document(dom);
}

/* Puts a document made at baseline on the realm's chain. One made in a flow belongs to its delta instead. */
static void doc_realm_owns(JSContext *ctx, Document *d)
{
    Document *active = doc_of(ctx);

    DCHECK(active != NULL, "a document was created in a realm that has none — the chain that owns a baseline "
                           "creation hangs off the realm's ACTIVE document, and there is none to hang it on");
    d->owned = 1;
    d->next_created = active->book->created;
    active->book->created = d;
}

void document_own_active_tree(JSContext *ctx, lxb_html_document_t *dom)
{
    Document *d = doc_of(ctx);

    DCHECK(d != NULL && d->dom == dom && !d->owned,
           "a realm was handed a tree that is not its active document's, or one its record already destroys — a "
           "tree has one owner");
    d->owned = 1;
}

bool document_active_takes_tree(lxb_html_document_t *dom)
{
    Document *d = doc_rec(lxb_dom_interface_document(dom));

    if (!d || doc_of(d->realm) != d) return false;
    DCHECK(!d->owned, "a realm's active record already destroys the tree a flow's delta made — a tree has one owner");
    d->owned = 1;
    return true;
}

/* The wrapper, and the `implementation` object. Returns the wrapper, owned. */
static JSValue doc_finish(JSContext *ctx, Document *d)
{
    JSValue doc = node_wrap(ctx, lxb_dom_interface_node(d->dom));

    CHECK(JS_IsObject(doc), "a created Document's wrapper allocation failed");
    d->doc_obj = JS_DupValue(ctx, doc);
    d->impl = dom_implementation_new(ctx, doc);
    return doc;
}

/* A second document in this realm (see document.h). */
JSValue document_new(JSContext *ctx, lxb_html_document_t *dom, const char *url, DocumentInterface iface,
                     DocumentKind kind)
{
    /* Neither fact is copied from the source, even inside a srcdoc frame: only a navigation gives them. */
    Document *d = doc_rec_new(ctx, dom, url, iface, kind, /*about_base_url*/ NULL, /*is_iframe_srcdoc*/ false);

    /* A document made in a flow is destroyed with that flow's delta. One made while capture is off is the realm's. */
    if (!dom_cow_note_created_document(dom)) doc_realm_owns(ctx, d);
    {
        /* HTML §4.2.3 for a tree that was parsed before it had a record. After doc_finish, since the freeze
           captures against the `document` object. */
        JSValue w = doc_finish(ctx, d);

        doc_rec_inert(d);
        html_base_element_parsed(ctx, lxb_dom_interface_node(dom));
        return w;
    }
}

/* The record of HTML §4.12.3's inert template document, built once both `d`'s record and that document exist. */
static void doc_rec_inert(Document *d)
{
    lxb_dom_document_t *owner = lxb_dom_interface_document(d->dom)->template_contents_owner;
    Document *inert;
    JSValue global;
    uint32_t born, gen;

    if (owner == NULL || doc_rec(owner) != NULL) return;
    /* Every world shares it, whichever asked first. So it is born at its realm's generation, which lets a
       flow's expando on it be captured, and as a realization, so that no path's ordinals depend on who asked. */
    global = JS_GetGlobalObject(d->realm);
    born = JS_ObjFlowGen(global);
    JS_FreeValue(d->realm, global);
    gen = JS_FlowRealizeBegin(born);
    inert = doc_rec_new(d->realm, lxb_html_interface_document(owner), "about:blank", DOCUMENT_IFACE_DOCUMENT,
                        document_kind(d->is_xml, d->is_xml ? "application/xml" : "text/html"),
                        /*about_base_url*/ NULL, /*is_iframe_srcdoc*/ false);
    /* The record holds the wrapper. */
    JS_FreeValue(d->realm, doc_finish(d->realm, inert));
    JS_FlowRealizeEnd(born, gen);
}

/* HTML §4.12.3's appropriate template contents owner document. The inert document is made at the first ask and
   shared by every world; the DOM delta captures the writes to its tree. It borrows `doc`'s name tables, because
   the parser compares its tokens' names with those of the elements it makes in there. */
lxb_dom_document_t *document_template_contents_owner(lxb_dom_document_t *doc)
{
    lxb_html_document_t *dom;
    lxb_dom_document_t *inert;

    DCHECK(doc != NULL && doc->node.owner_document == doc,
           "HTML §4.12.3 was asked for the template contents owner of a document that is not its own nodes' "
           "document (a fragment parse's scratch document), whose templates' contents belong to the context's");
    if (doc->inert_template) return doc;   /* `doc` is an inert template document itself */
    if (doc->template_contents_owner == NULL) {
        dom = dom_document_create();
        CHECK(dom != NULL, "HTML §4.12.3: OOM creating an inert template document");
        inert = lxb_dom_interface_document(dom);
        inert->inert_template = true;
        lxb_dom_document_names_borrow(inert, doc);
        doc->template_contents_owner = inert;
        if (doc_rec(doc)) doc_rec_inert(doc_rec(doc));
    }
    return doc->template_contents_owner;
}

const char *document_url_of(const lxb_dom_document_t *dom)
{
    Document *d = doc_rec(dom);

    DCHECK(d != NULL, "a document's ADDRESS was read in a document with no record — a tree that came from "
                      "neither document_install nor document_new has none");
    return d->addr->bytes;
}

char *document_referrer_source(JSContext *ctx)
{
    const lxb_dom_document_t *dom;
    Document *d;

    /* Referrer Policy §8.3: a worker's referrer source is its creation URL. */
    if (!doc_of(ctx)) {
        char *src = reclaim_strdup(worker_env_of(ctx)->url);
        CHECK(src != NULL, "document: OOM copying a worker's referrer source");
        return src;
    }
    dom = lxb_dom_interface_document(doc_here(ctx)->dom);
    d = doc_rec(dom);

    /* An opaque origin has no referrer. The agent is keyed by the document's origin. */
    if (origin_is_opaque(origin_agent())) return NULL;
    /* A srcdoc document's referrer source is its container's document, which has the same origin and so is in
       this instance. */
    while (d->is_iframe_srcdoc) {
        JSValue container = window_proxy_container(ctx, d->proxy);
        lxb_dom_node_t *cn = node_of(container);

        JS_FreeValue(ctx, container);
        CHECK(cn != NULL && cn->owner_document != NULL,
              "an iframe srcdoc document has no navigable container — HTML §4.8.5 \"The iframe element\" makes "
              "it the document of an iframe's content navigable, so its container's node document is the "
              "referrer source Referrer Policy §8.3 names");
        dom = cn->owner_document;
        d = doc_rec(dom);
        CHECK(d != NULL, "an iframe srcdoc document's container is in a document with no record");
    }
    {
        char *src = reclaim_strdup(document_url_of(dom));
        CHECK(src != NULL, "document: OOM copying a referrer source");
        return src;
    }
}

bool document_allow_declarative_shadow_roots_of(const lxb_dom_document_t *dom)
{
    Document *d = doc_rec(dom);

    DCHECK(d != NULL, "a document's allow declarative shadow roots was read from a document with no record");
    return d->allow_declarative_shadow_roots;
}

void document_set_allow_declarative_shadow_roots(const lxb_dom_document_t *dom, bool allow)
{
    Document *d = doc_rec(dom);

    DCHECK(d != NULL, "a document's allow declarative shadow roots was written on a document with no record");
    d->allow_declarative_shadow_roots = allow;
}

const char *document_content_type_of(const lxb_dom_document_t *dom)
{
    Document *d = doc_rec(dom);

    DCHECK(d != NULL, "a document's CONTENT TYPE was read from a document with no record — the string is set "
                      "once, by whichever of document_install and document_new created the document, and a "
                      "tree that came from neither never had one to answer with");
    return d->content_type;
}

bool document_is_xml_of(const lxb_dom_document_t *dom)
{
    Document *d = doc_rec(dom);

    DCHECK(d != NULL, "a document's §4.5 TYPE was read from a document with no record — the type is set once, "
                      "by whichever of document_install and document_new created the document, and a tree "
                      "that came from neither never had one to answer with. It is asked BEFORE any HTML "
                      "parse-boundary correction runs over a tree, so a caller reaching here with no record "
                      "is one whose correction would run over a tree nothing has classified");
    return d->is_xml;
}

DocumentInterface document_interface_of(const lxb_dom_document_t *dom)
{
    Document *d = doc_rec(dom);

    DCHECK(d != NULL, "DOM §4.5's INTERFACE was read from a document with no record — \"create a document that "
                      "implements an interface\" is what states it, and the two entries that run it are "
                      "document_install and document_new, so a tree that came from neither never received one. "
                      "It is read at the wrapper and by §4.4's clone, so a document reaching here with no "
                      "record is one whose wrapper would have no prototype to wear");
    return d->iface;
}

/* XMLDocument.prototype of this realm. Owned. */
static JSValue xml_document_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_xml_document_class);

    DCHECK(!JS_IsNull(proto),
           "XMLDocument.prototype was asked for in a realm that never ran document_install_proto — DOM §4.5 "
           "declares XMLDocument beside Document and the two prototypes are built in one breath, so a realm "
           "with one and not the other cannot exist; a document created implementing XMLDocument in such a "
           "realm would wear no prototype at all");
    return proto;
}

JSValue document_interface_proto(JSContext *ctx, const lxb_dom_document_t *dom)
{
    if (document_interface_of(dom) == DOCUMENT_IFACE_XML_DOCUMENT)
        return xml_document_proto(ctx);
    return node_type_proto(ctx, LXB_DOM_NODE_TYPE_DOCUMENT);
}

void document_define_unforgeables(JSContext *rctx, JSValueConst instance)
{
    JSValue unforgeables = realm_value_get(rctx, g_unforgeables_slot);
    JSPropertyEnum *keys;
    uint32_t n, i;

    DCHECK(JS_GetClassID(instance) == g_document_class,
           "Document's unforgeable members were defined on an object that is not a Document wrapper");
    /* Web IDL §3.8's definition of the unforgeable members on a new instance. */
    CHECK(JS_GetOwnPropertyNames(rctx, &keys, &n, unforgeables, JS_GPN_STRING_MASK | JS_GPN_SYMBOL_MASK) == 0,
          "OOM listing Document's [[Unforgeables]]");
    for (i = 0; i < n; i++) {
        JSPropertyDescriptor d;
        int got = JS_GetOwnSlotDesc(rctx, &d, unforgeables, keys[i].atom);

        CHECK(got == 1, "a key Document's [[Unforgeables]] listed has no own slot");
        CHECK(JS_DefineProperty(rctx, instance, keys[i].atom, d.value, d.getter, d.setter,
                                d.flags | JS_PROP_HAS_CONFIGURABLE | JS_PROP_HAS_ENUMERABLE |
                                    ((d.flags & JS_PROP_GETSET) ? JS_PROP_HAS_GET | JS_PROP_HAS_SET
                                                                : JS_PROP_HAS_VALUE | JS_PROP_HAS_WRITABLE) |
                                    JS_PROP_THROW) == 1,
              "DefinePropertyOrThrow of an unforgeable member on a fresh Document wrapper failed");
        JS_FreeValue(rctx, d.value);
        JS_FreeValue(rctx, d.getter);
        JS_FreeValue(rctx, d.setter);
    }
    JS_FreePropertyEnum(rctx, keys, n);
    JS_FreeValue(rctx, unforgeables);
}

bool document_unforgeable_name(JSContext *rctx, JSAtom prop)
{
    JSValue unforgeables = realm_value_get(rctx, g_unforgeables_slot);
    JSPropertyDescriptor d;
    int got = JS_GetOwnSlotDesc(rctx, &d, unforgeables, prop);

    CHECK(got >= 0, "OOM reading Document's [[Unforgeables]]");
    if (got == 1) {
        JS_FreeValue(rctx, d.value);
        JS_FreeValue(rctx, d.getter);
        JS_FreeValue(rctx, d.setter);
    }
    JS_FreeValue(rctx, unforgeables);
    return got == 1;
}

/* An element in the HTML namespace. See document.h. */
lxb_dom_element_t *document_create_element_html(lxb_dom_document_t *dom, const char *local, size_t local_len)
{
    DCHECK(dom != NULL && local != NULL && local_len != 0,
           "§4.9's create-an-element was asked for an element with no document or no local name — every one of "
           "the four algorithms that reach this passes a literal name and the document its own step names");
    return element_create_ns(dom, DOC_NS_HTML, sizeof(DOC_NS_HTML) - 1, local, local_len, NULL, 0);
}

void document_install(JSContext *ctx, JSValueConst global, lxb_html_document_t *dom, const char *url,
                      DocumentKind kind, SerializedPolicyContainer policy,
                      SerializedResponsePermissionsPolicy permissions_policy, SandboxFlags sandbox_flags,
                      uint32_t doc_id, JSValueConst nav_proxy, const char *about_base_url,
                      bool is_iframe_srcdoc)
{
    Document *d;
    JSValue doc;

    DCHECK(dom != NULL, "the Document install was handed no parsed document");
    /* Once per realm. A second document here would be a navigation, whose record is per flow and whose realm is
       a new one. */
    DCHECK(doc_of(ctx) == NULL,
           "a document was installed twice into one realm — that is a NAVIGATION, and its container is "
           "per-flow state: build it as a COW record (like ProxyData's PROXY_REC) captured by its write accessor, so "
           "the flow that navigated and the sibling that did not each read their own");
    /* Document, also for an XML response: HTML §7.5.3 names the type `xml`, not the interface XMLDocument. */
    d = doc_rec_new(ctx, dom, url, DOCUMENT_IFACE_DOCUMENT, kind, about_base_url, is_iframe_srcdoc);
    d->allow_declarative_shadow_roots = true;
    d->doc = doc_id;
    d->creation = d->addr->bytes;
    /* CSP §2.2's self-origin. "null" makes an opaque origin, which matches nothing. */
    DCHECK(serialized_policy_container_exists(policy),
           "a Document was installed with NO §7.1.7 POLICY CONTAINER — every Document has one, and CSP §2.2 "
           "gives its CSP list a self-origin which §2.2.2 states from the response's URL; a document without "
           "one cannot resolve `'self'` and would report every one of its own scripts as blocked by its own "
           "policy. §7.1.7's determine step answers this for every creating operation and always with a "
           "container, so an absence here is a caller that did not run it");
    /* A `<meta name=referrer>` changes the policy later. */
    d->policy = document_policy_new(policy.csp, policy.csp_report_only, origin_parse(policy.self_origin),
                                    policy.embedder, policy.integrity_policy, policy.referrer_policy);
    /* §7.1.5's flags, as the creating operation decided them. The container gives only the CSP `sandbox` directive. */
    d->sandbox_flags = sandbox_flags;
    {
        JSValue container = window_proxy_container(ctx, nav_proxy);

        if (JS_IsObject(container))
            d->embedder_upgrades_insecure =
                document_upgrades_insecure_requests(document_realm_of(node_of(container)));
        JS_FreeValue(ctx, container);
    }
    /* The realm's active document from here on. */
    JS_SetContextOpaque(ctx, d);
    /* window_proxy_realm_of_document answers which realm a document has, from the navigable and for the
       timeline that asks. */
    /* The navigable was made before its realm, with its parent and opener, so its owner passes its WindowProxy in. */
    DCHECK(window_proxy_is(nav_proxy),
           "a Document was installed for a realm with no navigable — §7.2.3's proxy belongs to the navigable "
           "and the navigable exists before its realm, so the caller that owns it passes it in");
    d->proxy = JS_DupValue(ctx, nav_proxy);
    /* HTML §8.1.3.1: the WindowProxy is this realm's global `this`, before any code of the document runs. */
    JS_SetGlobalThisValue(ctx, JS_DupValue(ctx, nav_proxy));
    /* Permissions Policy §9.5, now, because removing the element severs a navigable from its container. */
    d->permissions_policy = document_create_permissions_policy(ctx, nav_proxy, permissions_policy.enforced);
    /* The same for the report-only policy (Permissions Policy §10.1). */
    d->report_only_permissions_policy =
        document_create_permissions_policy(ctx, nav_proxy, permissions_policy.report_only);
    /* Snapshots of the container relation too. */
    doc_create_ancestor_origins(ctx, d, nav_proxy);
    DCHECK(url != NULL && *url,
           "a Document was installed with no address — platform_document_install refuses one, and §7.5.1 "
           "creates every Document with its creation URL");

    doc = node_wrap(ctx, lxb_dom_interface_node(dom));
    CHECK(JS_IsObject(doc), "the Document wrapper allocation failed");
    d->impl = dom_implementation_new(ctx, doc);
    if (window_proxy_attacker_opens(nav_proxy, url)) {
        d->attacker_opened = true;
        d->addr->nav = DOCUMENT_URL_NAV_ALL;   /* before the first session history entry, which copies it */
    }
    /* At the install, so it is baseline and not some flow's. */
    d->selection = selection_new(ctx, doc);

    /* [LegacyUnforgeable]. */
    idl_install_value_attribute(ctx, (JSValue)global, "document", JS_DupValue(ctx, doc), IDL_ATTR_UNFORGEABLE);
    /* The record keeps this reference; the global has one of its own. `win_obj` is held likewise, since `load`
       is fired at it long after. */
    d->doc_obj = doc;
    /* The realm's load record was built at "loading". */
    DCHECK(document_readiness(ctx) == 0,
           "a Document was installed into a realm whose readiness had already moved — the readiness record is "
           "built at \"loading\" with the realm and only §3.1.5's update writes it, so a realm that is past "
           "\"loading\" before it has a Document has run a lifecycle for a document it did not have");
    d->win_obj = JS_DupValue(ctx, global);
    /* HTML §7.4.1's first session history entry. It needs the document's URL, id and origin, so it is made
       here; it is baseline. */
    session_history_install_document(ctx);
    /* The interface objects, Node's first, since the others inherit from it. */
    node_install_interfaces(ctx, global);
    {
        JSValue ep = element_proto(ctx);
        node_install_interface(ctx, global, "Element", ep);
        JS_FreeValue(ctx, ep);
    }
    html_element_install(ctx, global);   /* HTMLElement and every per-tag interface object */
    svg_element_install(ctx, global);    /* SVG 2's SVGElement and SVGAnimatedString */
    cssom_install(ctx, global);          /* CSSStyleDeclaration, and getComputedStyle on the Window */
    css_style_sheet_install(ctx, global); /* CSSOM §6.1.1 StyleSheet and §6.1.2 CSSStyleSheet */
    style_sheet_list_install(ctx, global); /* CSSOM §6.2.2 StyleSheetList */
    media_list_install(ctx, global);     /* CSSOM §4.4 MediaList, which §7.3's `media` hands back */
    /* for `instanceof`; it has no constructor */
    css_font_feature_values_install(ctx, global);
    css_rule_install(ctx, global);       /* CSSOM §6.4's five rule interfaces, §7.2 and §7.3 included */
    css_rule_list_install(ctx, global);  /* CSSOM §6.4.1 CSSRuleList */
    custom_elements_install(ctx, global);   /* §4.13.4 window.customElements */
    element_internals_install(ctx, global);  /* §4.13.7 ElementInternals, CustomStateSet, ValidityState */
    dom_token_list_install(ctx, global);    /* §7.1 DOMTokenList */
    node_filter_install(ctx, global);       /* §6.3 NodeFilter, the constants every traverser is read with */
    node_iterator_install(ctx, global);     /* §6.1 NodeIterator */
    tree_walker_install(ctx, global);       /* §6.2 TreeWalker */
    range_install(ctx, global);             /* §5.3 AbstractRange, §5.5 StaticRange, §5.6 Range */
    selection_install(ctx, global);         /* Selection API §3 Selection, its interface object */
    collections_install(ctx, global);       /* §4.2.10.1 Interface NodeList, §4.2.10.2 Interface HTMLCollection */
    html_options_collection_install(ctx, global);   /* HTML §2.6.4.3 HTMLOptionsCollection */
    mutation_observer_install(ctx, global); /* §4.3.1 MutationObserver, §4.3.3 MutationRecord */
    attr_install(ctx, global);              /* §4.9.1/§4.9.2 NamedNodeMap and Attr */
    document_fragment_install(ctx, global); /* §4.7 DocumentFragment, which is constructible */
    shadow_root_install(ctx, global);      /* §4.8 ShadowRoot */
    document_type_install(ctx, global);     /* §4.6 DocumentType */
    dom_implementation_install(ctx, global);/* §4.5.1 DOMImplementation */
    {
        /* It has a constructor. */
        JSValue dp = node_type_proto(ctx, LXB_DOM_NODE_TYPE_DOCUMENT);
        node_install_interface_ctor(ctx, global, "Document", dp,
                                    idl_step_constructor(ctx, "Document", g_id_doc_ctor));
        JS_FreeValue(ctx, dp);
    }
    {
        /* XMLDocument has no constructor, so calling it throws. Its [[Prototype]] is the `Document` object (Web
           IDL §3.7.1), read back off the global, so this comes after the block above. */
        JSValue xdp = xml_document_proto(ctx);
        JSValue xctor = idl_interface_object(ctx, "XMLDocument", xdp);
        JSValue base = JS_GetPropertyStr(ctx, global, "Document");

        DCHECK(JS_IsFunction(ctx, base),
               "Web IDL §3.7.1's constructorProto for XMLDocument is \"the interface object of P in realm\" and "
               "this realm's global has no `Document` function to be it — the Document interface object is "
               "installed by the block directly above, so a failure here means that install stopped happening "
               "or this one moved in front of it");
        JS_SetPrototype(ctx, xctor, base);
        JS_FreeValue(ctx, base);
        JS_FreeValue(ctx, xdp);
        idl_define_global_property_reference(ctx, global, "XMLDocument", xctor);
    }
    doc_rec_inert(d);   /* a tree parsed before its install */
}

static void document_parsed_steps(JSContext *ctx, lxb_html_document_t *dom, bool unstepped)
{
    const Document *d = doc_of(ctx);

    DCHECK(d != NULL && d->dom == dom && JS_IsObject(d->doc_obj),
           "the steps for a parsed tree ran over a document that is not this realm's installed one — "
           "document_install creates the Document and its wrapper before the parse is walked");
    /* The policies of `<meta>` elements, in tree order, before any walk below that may fetch. A stepped parse
       ran them at each insert. */
    if (unstepped) {
        lxb_dom_node_t *cur;
        for (cur = lxb_dom_interface_node(dom)->first_child; cur; ) {
            if (cur->type == LXB_DOM_NODE_TYPE_ELEMENT) {
                document_meta_csp_process(lxb_dom_interface_element(cur));
                document_meta_referrer_changed(lxb_dom_interface_element(cur));
                html_meta_default_style_changed(lxb_dom_interface_element(cur));
                http_refresh_meta_changed(lxb_dom_interface_element(cur));
            }
            if (cur->first_child) { cur = cur->first_child; continue; }
            while (cur && !cur->next) cur = cur->parent;
            if (cur) cur = cur->next;
        }
    }
    /* HTML §4.12.1.1's `force async`, set to false on the scripts the parser made, before the first of them can
       read `async`. */
    html_script_parsed(ctx, lxb_dom_interface_node(dom), /*inert*/false, /*markup*/ JS_UNDEFINED);
    /* HTML §4.8.11.2: a media element made with a `src` runs resource selection at once. The walk includes
       shadow trees. */
    media_element_parsed(ctx, lxb_dom_interface_node(dom));
    /* HTML §4.8.4.3.2: the img element insertion steps. A stepped parse ran them; a second run could fire a
       second `error`. */
    if (unstepped) html_image_parsed(ctx, lxb_dom_interface_node(dom));
    /* HTML §4.10.5.1.19 for the same tree: an Image Button's type is "first set to the Image Button state
       (possibly when the element is first created)", which for a parsed element is a creation no attribute
       change step sees. */
    image_input_parsed(ctx, lxb_dom_interface_node(dom), lxb_dom_interface_node(dom));
    /* HTML §4.2.6 for the tree the parser built: "the element is popped off the stack of open elements of an HTML
       parser" is update a style block's first trigger, which an HTML parse with a realm ran at each pop
       (html_style_element_parser_popped), so this walk is the trigger for every `<style>` that has no sheet yet:
       an unstepped or XML parse's. The walk is shadow-including, as the media walk is. */
    html_style_element_parsed(ctx, lxb_dom_interface_node(dom), /*popped*/!unstepped);
    /* HTML §4.11.4: the dialog insertion steps, which give a `<dialog open>` its close watcher. The walk
       includes shadow trees. */
    if (unstepped) html_dialog_parsed(ctx, lxb_dom_interface_node(dom));
    /* HTML §4.10.5.1.16's radio button groups and §4.11.1's details steps, in the order a stepped parse runs them
       at each insert. */
    if (unstepped) {
        lxb_dom_node_t *root = lxb_dom_interface_node(dom), *n;

        for (n = root; n; n = node_next_in(n, root)) {
            if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
            input_checkedness_group_changed(ctx, lxb_dom_interface_element(n));
            html_details_parser_attributes(ctx, n);
            html_details_insertion_steps(ctx, lxb_dom_interface_element(n));
        }
    }
    /* The `on…` attributes. Before the iframe walk, whose child can fire a `load` at an element of this tree. */
    if (unstepped) event_handler_attribute_parsed(ctx, lxb_dom_interface_node(dom));
    /* The iframe post-connection steps. Every wrapper and prototype must exist by now. */
    if (unstepped) iframe_document_parsed(ctx);
    /* HTML §6.6.7: `autofocus` in the page's markup. After the iframe walk, since an `<iframe autofocus>`
       designates its content navigable's document. */
    autofocus_document_parsed(ctx);
}

void document_parsed(JSContext *ctx, lxb_html_document_t *dom)
{
    document_parsed_steps(ctx, dom, /*unstepped*/ false);
}

void document_parsed_unstepped(JSContext *ctx, lxb_html_document_t *dom)
{
    document_parsed_steps(ctx, dom, /*unstepped*/ true);
}

/* The realm of the node's document, in which its insertion and removing steps run. It need not be the caller's:
   one flow can write into a same-origin frame's tree. */
JSContext *document_realm_of(const lxb_dom_node_t *n)
{
    Document *d = n ? doc_rec(n->owner_document) : NULL;
    return d ? d->realm : NULL;
}

void document_set_drawn(const lxb_dom_node_t *doc)
{
    Document *d = doc_rec(doc->owner_document);

    DCHECK(d != NULL && document_active_realm_of(doc) == NULL, "a document a navigable presents, or one with no record, was "
                                                               "made one that is drawn in another");
    d->drawn = true;
}

bool document_is_drawn(const lxb_dom_node_t *doc)
{
    const Document *d = doc != NULL ? doc_rec(doc->owner_document) : NULL;

    return d != NULL && d->drawn;
}

JSContext *document_style_realm_of(const lxb_dom_node_t *doc)
{
    return document_is_drawn(doc) ? document_realm_of(doc) : document_active_realm_of(doc);
}

/* The realm whose active document this is, or NULL. See document.h. */
JSContext *document_active_realm_of(const lxb_dom_node_t *doc)
{
    JSContext *realm;

    if (!doc || doc->type != LXB_DOM_NODE_TYPE_DOCUMENT) return NULL;
    realm = document_realm_of(doc);
    if (!realm) return NULL;
    return node_of(document_object(realm)) == (lxb_dom_node_t *)doc ? realm : NULL;
}

void document_free(JSContext *ctx)
{
    Document *d = doc_of(ctx), *c, *next;

    if (!d) return;   /* a realm that never had a document: the runner builds one per component test */
    /* First, so that a collection during the releases below finds no chain to walk. */
    JS_SetContextOpaque(ctx, NULL);
    /* They hold wrappers of this realm, and the chain is on the active record. */
    c = d->book->created;
    d->book->created = NULL;
    for (; c; c = next) { next = c->next_created; doc_rec_free(ctx, c); }
    doc_rec_free(ctx, d);
}

/* The agent's half. It frees none of the records: a child navigable's is released when its JSContext dies, inside
   JS_RunGC or JS_FreeRuntime, which come later. document_free reads no static of this file, so that is safe. */

/* The collector's mark hook stays, since those records need it until then; it is the runtime's and dies with it. */
void document_agent_free(JSRuntime *rt)
{
    DCHECK(rt == g_document_rt,
           "the Document component was released against a runtime that is not the one it declared in — every "
           "atom and every value the sub-components below give back would have its reference subtracted from a "
           "runtime that never took it, and JS_FreeValueRT reports nothing at all when it is the wrong one");
    /* The claims on the frontier go first: the next call can run a finalizer. */
    engine_set_document_done_hook(NULL);
    engine_set_parse_end_hooks(NULL, NULL);
    /* The reverse of document_init's order: a later component may hold what an earlier one made. */
    document_named_free();
    fullscreen_free(rt);
    unknown_markup_free();
    data_block_free(rt);
    http_refresh_free();
    autofocus_free();
    focus_free();
    render_blocking_free();
    script_blocking_free();
    page_visibility_free();
    document_load_timing_free();
    selection_change_free();
    selection_free();
    dom_implementation_free();
    document_type_free();
    slot_free(rt);
    shadow_root_free(rt);
    document_fragment_free();
    document_current_script_free();
    document_domain_free();
    document_write_free(rt);
    document_metadata_free();
    document_view_free();
    node_document_class_free();
    DCHECK(JS_GetContextMarkHook(rt) == document_realm_mark,
           "§gc's realm-mark hook was given back at the Document component's agent release — it must NOT be, "
           "and this is where that is checked. The records it reports outlive this call (a child navigable's is "
           "released from quickjs's realm-teardown hook, which fires inside JS_RunGC or JS_FreeRuntime), and "
           "each of them holds four counted references back INTO its own realm. With the hook gone gc_decref "
           "cannot subtract them, the realm reads as externally rooted, and the collection that would have "
           "freed the record is the one the record prevents — which is exactly the cycle doc_rec_new asserts "
           "the hook's presence to make impossible. Its storage is rt->ctx_mark and JS_FreeRuntime releases it");
    /* Resets every handle declared under this row (core/agent_state.h). Last, since the asserts above read
       them. It drops no reference, so the frees above do that. */
    agent_state_undo("document");
}
