/* HTML §7.1.7 Policy containers, over CSP's policy and directive model (core/frame/csp_directive_list.h,
   core/frame/csp_source_list.h). See policy_container.h.

   A container holds §7.1.7's items and nothing else. A Document's sandboxing flags and opener policy are rows
   of HTML §7.5.1's creation table beside it; the container gives the flags only its CSP `sandbox` directive.

   The CSP list and the referrer policy are per flow, because a `<meta>` writes them after creation under
   whichever flow inserted it (HTML §4.2.5.3, §4.2.5.1). Each is a pointer to storage that never changes once
   built. A write builds the new target and moves the pointer after capturing it into the flow's delta
   (cow_capture_host_state), and a restore finds the old target alive because the container frees none before it
   is freed itself. The container belongs to its Document's realm for good, since a navigation makes a new
   Document in a new realm. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/fetch/fetch.h"
#include "core/fetch/integrity_policy.h"
#include "core/frame/csp_directive_list.h"
#include "core/frame/csp_source_list.h"
#include "core/frame/policy_container.h"
#include "core/frame/sandboxing.h"
#include "core/url/url.h"
#include "core/url/origin.h"
#include <lexbor/core/base.h>   /* the engine's allocator */
#include "solver/c_alloc.h"   /* c_alloc_record */
#include "solver/cow.h"   /* cow_capture_host_state */
#include "solver/reclaim.h"
#include "solver/solve.h"   /* solve_policy_refused */

/* One state of a container's CSP list, never changed once built. `text` is the serialized enforce policies, or
   NULL (owned). `list` is parsed over it and then over the container's report text, and its tokens are slices
   of the two. `base` is the state an append grew this one from, NULL for the creation's, and `added` the offset
   in `text` of the policy it appended. `built_after` chains every state of the container from the creation's,
   newest first; it alone is written later, and only the append and the free read it. */
typedef struct PolicyCspState PolicyCspState;
struct PolicyCspState {
    char                 *text;
    CspList               list;
    const PolicyCspState *base;
    size_t                added;
    PolicyCspState       *built_after;
};

struct PolicyContainer {
    /* The serialized report policies, or NULL (owned). Only a response header delivers them, so nothing writes
       them after creation. */
    char    *csp_report_text;
    /* The CSP list of the running flow, one of the chain's states. Per flow. */
    const PolicyCspState *csp;
    /* The creation's state, head of the chain (owned). A flow's delta can restore any state, so all are freed
       with the container. The chain is linked through the states, which every world reads alike, so that this
       record holds only world state and the record guard (solver/static_guard.h) covers it whole. */
    PolicyCspState *csp_root;
    /* A static token (fetch_referrer_policy_static). Per flow. */
    const char *referrer_policy;
    /* Owned. An owned field is filled by the constructor, copied by the clone and released by the free. An item
       of §7.1.7's also belongs in SerializedPolicyContainer, or a container that crosses an instance loses it. */
    EmbedderPolicy embedder;
    /* The `Integrity-Policy` header's text, or NULL (owned), and its parse, which points at nothing.

       Named residual. Not covered: §7.1.7's report-only integrity policy. Next diff builds: Subresource
       Integrity §3.8.3 Report violations over the Reporting standard, which reads it. Absence shows as: a
       ReportingObserver that receives no `integrity-violation` report. */
    char           *integrity_policy_text;
    IntegrityPolicy integrity_policy;
};

PolicyContainer *policy_container_new(const char *csp_text, const char *csp_report_text, const Origin *self_origin,
                                      const char *referrer_policy, SerializedEmbedderPolicy embedder,
                                      const char *integrity_policy_text)
{
    /* A flow's write to it that skips the capture of an item faults, in a native dev build. */
    PolicyContainer *p = c_alloc_record(sizeof *p);
    PolicyCspState *st = lexbor_calloc(1, sizeof *st);

    CHECK(st != NULL, "policy container: OOM");
    if (csp_text && *csp_text) {
        st->text = reclaim_strdup(csp_text);
        CHECK(st->text != NULL, "policy container: OOM copying a policy");
    }
    /* Parsed with or without text, since a list of no policies has a self-origin too. */
    csp_list_parse(&st->list, st->text, st->text ? strlen(st->text) : 0, self_origin, CSP_DISPOSITION_ENFORCE);
    /* CSP §2.2.2's second extraction, after the enforce policies. */
    if (csp_report_text && *csp_report_text) {
        p->csp_report_text = reclaim_strdup(csp_report_text);
        CHECK(p->csp_report_text != NULL, "policy container: OOM copying a report-only policy");
        csp_list_append(&st->list, p->csp_report_text, strlen(p->csp_report_text), CSP_DISPOSITION_REPORT);
    }
    p->csp = p->csp_root = st;
    p->referrer_policy =
        fetch_referrer_policy_static(referrer_policy ? referrer_policy : FETCH_DEFAULT_REFERRER_POLICY);
    DCHECK(p->referrer_policy != NULL,
           "a policy container was created with a referrer policy Referrer Policy §3 does not define — every "
           "creator states a parsed `Referrer-Policy` header, a creator's item or none");
    /* A copy, since the caller's strings belong to the operation creating the Document. */
    embedder_policy_adopt(&p->embedder, embedder);
    /* Parsed with or without text: a container whose response had no header holds SRI §3.8's new, empty policy. */
    if (integrity_policy_text && *integrity_policy_text) {
        p->integrity_policy_text = reclaim_strdup(integrity_policy_text);
        CHECK(p->integrity_policy_text != NULL, "policy container: OOM copying an integrity policy");
    }
    p->integrity_policy = integrity_policy_parse(p->integrity_policy_text,
                                                 p->integrity_policy_text ? strlen(p->integrity_policy_text) : 0);
    return p;
}

PolicyContainer *policy_container_clone(const PolicyContainer *src)
{
    /* Parsed again and not copied, because the parsed tokens point into the source's text. */
    DCHECK(src != NULL, "a policy container was cloned from nothing — every document has one, including the "
                        "initial about:blank, which is the whole reason this operation exists");
    DCHECK(src->embedder.endpoint != NULL && src->embedder.report_only_endpoint != NULL,
           "§7.1.7's clone-a-policy-container reached a container whose §7.1.4 EMBEDDER POLICY was never "
           "filled in — every container has one (initially a new embedder policy, whose endpoints are the "
           "EMPTY STRING and never null), so this container was built somewhere that does not go through "
           "policy_container_new, and the clone would carry an item the source does not have");
    {
        /* Compared as parsed, not as text, so a clone that copied the header and never parsed it is caught too. */
        PolicyContainer *clone = policy_container_new(src->csp->text, src->csp_report_text,
                                                     src->csp->list.self_origin,
                                                     src->referrer_policy,
                                                     serialized_embedder_policy_of(&src->embedder),
                                                     src->integrity_policy_text);
        DCHECK(clone->integrity_policy.sources_inline   == src->integrity_policy.sources_inline &&
               clone->integrity_policy.blocks_script    == src->integrity_policy.blocks_script &&
               clone->integrity_policy.blocks_style     == src->integrity_policy.blocks_style,
               "§7.1.7's clone-a-policy-container produced a container whose Subresource Integrity §3.8 "
               "INTEGRITY POLICY differs from the source's — the clone re-parses the item's text, so the two "
               "agree unless the text was not carried or was not parsed. A clone that drops an item does not "
               "crash and does not look wrong: the child simply loads a resource its creator's policy refuses "
               "while a sibling built the other way is refused it, and only comparing the two would ever "
               "show it. Carry the item at whichever seam lost it");
        return clone;
    }
}

void policy_container_enforce_policy(JSContext *ctx, JSValueConst owner, PolicyContainer *p,
                                     const char *serialized_policy)
{
    const PolicyCspState *cur;
    PolicyCspState *st;
    size_t old_len, add_len;

    DCHECK(p != NULL,
           "a policy was enforced upon a container that does not exist — CSP §2.2 \"Policies\" gives the list "
           "it would be appended to no home, so the policy would be delivered and silently unenforced; the "
           "caller that has no container is looking at a Document this engine gave none");
    DCHECK(serialized_policy != NULL && *serialized_policy,
           "an EMPTY policy was enforced — CSP §2.2.2 \"Parse response's Content Security Policies\" appends a "
           "policy only when its directive set is not empty, and joining nothing into the list here would emit "
           "a stray U+002C that re-parses the list as one policy longer than it is");
    /* CSP §2.2's list delimiter. */

    /* Named residual. Not covered: a `<meta>` policy holding a comma, which is page input that this assert and
       the count's below stop a dev build on. Next diff builds: one append for each comma-delimited policy, in
       core/html/html_meta_csp.c. Chrome 159 enforces each as its own policy, and a release build does so
       because the text is parsed again as a list. Absence shows as: a dev run that ends at such a `<meta>`. */
    DCHECK(strchr(serialized_policy, ',') == NULL,
           "a serialized CSP LIST reached the entry that appends ONE policy — CSP §2.2 makes U+002C the list "
           "delimiter and §2.3's `directive-value` grammar excludes it from a policy, so this would be "
           "appended as several policies enforced independently and the Document would be narrowed by a "
           "directive its own markup never declared");
    add_len = strlen(serialized_policy);
    /* A Document's sandboxing flags were computed at its creation, so the directive would do nothing here. HTML
       §4.2.5.3 step 4 removes it from every `<meta>` policy. */
    DCHECK(policy_csp_derived_sandboxing_flags(serialized_policy, add_len) == 0,
           "a policy carrying a `sandbox` directive was enforced upon a Document that already exists — HTML "
           "§7.1.5 \"Sandboxing\" populates a Document's active sandboxing flag set from the navigation "
           "algorithm, which §7.4.5 \"Populating a session history entry\" runs ONCE before the Document is "
           "created, so this Document would keep running unsandboxed under a policy that sandboxes it; "
           "§4.2.5.3 \"Pragma directives\" step 4 strips the directive from every meta-delivered policy, so "
           "this one reached the list without going through that step");

    /* An append this container already made from this state gives that state again: a replay, or a sibling flow
       that runs the same parse. */
    cur = p->csp;
    for (st = p->csp_root; st; st = st->built_after)
        if (st->base == cur && !strcmp(st->text + st->added, serialized_policy)) break;
    if (!st) {
        old_len = cur->text ? strlen(cur->text) : 0;
        st = lexbor_calloc(1, sizeof *st);
        CHECK(st != NULL, "policy container: OOM enforcing a policy");
        st->text = lexbor_malloc(old_len + (old_len ? 1 : 0) + add_len + 1);
        CHECK(st->text != NULL, "policy container: OOM enforcing a policy");
        /* CSP §2.2's serialization of a list, the existing policies first. */
        if (old_len) {
            memcpy(st->text, cur->text, old_len);
            st->text[old_len++] = ',';
        }
        memcpy(st->text + old_len, serialized_policy, add_len + 1);
        st->base = cur;
        st->added = old_len;
        /* The self-origin is not in the text. The report policies follow the enforce ones again. */
        csp_list_parse(&st->list, st->text, old_len + add_len, cur->list.self_origin, CSP_DISPOSITION_ENFORCE);
        if (p->csp_report_text)
            csp_list_append(&st->list, p->csp_report_text, strlen(p->csp_report_text), CSP_DISPOSITION_REPORT);
        st->built_after = p->csp_root->built_after;
        p->csp_root->built_after = st;
    }
    /* One more, exactly: the policy has at least one directive. */
    DCHECK(st->list.n_policies == cur->list.n_policies + 1,
           "enforcing a policy did not GROW this Document's CSP list by exactly one — CSP §2.2 makes the list "
           "a LIST and §2.2.2 appends to it, so a count that stood still is a delivery that replaced or was "
           "dropped and a count that jumped is one policy re-parsed as several");
    DCHECK(st->list.self_origin == cur->list.self_origin,
           "a CSP list lost its §2.2 SELF-ORIGIN across an append — §2.2.2 states that origin from outside the "
           "bytes, so a re-parse cannot recover one and `'self'` would afterwards match nothing this Document "
           "could ever load");
    cow_capture_host_state(ctx, owner, &p->csp, sizeof p->csp);
    p->csp = st;
}

void policy_container_free(PolicyContainer *p)
{
    PolicyCspState *st, *older;

    if (!p) return;
    for (st = p->csp_root; st; st = older) {
        older = st->built_after;
        csp_list_free(&st->list);   /* the parse's arrays; its tokens are slices of `text` */
        free(st->text);
        free(st);
    }
    free(p->csp_report_text);
    embedder_policy_free(&p->embedder);
    free(p->integrity_policy_text);
    c_free_record(p);
}

const char *policy_container_csp(const PolicyContainer *p) { return p ? p->csp->text : NULL; }

const char *policy_container_csp_report_only(const PolicyContainer *p) { return p ? p->csp_report_text : NULL; }

const CspList *policy_container_csp_list(const PolicyContainer *p) { return p ? &p->csp->list : NULL; }

const Origin *policy_container_self_origin(const PolicyContainer *p) { return p ? p->csp->list.self_origin : NULL; }

const EmbedderPolicy *policy_container_embedder(const PolicyContainer *p) { return p ? &p->embedder : NULL; }

const char *policy_container_referrer_policy(const PolicyContainer *p)
{
    DCHECK(p != NULL && p->referrer_policy != NULL,
           "a policy container's referrer policy was read off no container, or off one whose creation did not "
           "set the item §7.1.7 gives every container");
    return p->referrer_policy;
}

void policy_container_set_referrer_policy(JSContext *ctx, JSValueConst owner, PolicyContainer *p,
                                         const char *policy)
{
    const char *token = fetch_referrer_policy_static(policy);

    DCHECK(p != NULL && token != NULL,
           "a referrer policy was set on no container, or as a token Referrer Policy §3 does not define");
    cow_capture_host_state(ctx, owner, &p->referrer_policy, sizeof p->referrer_policy);
    p->referrer_policy = token;
}

const struct IntegrityPolicy *policy_container_integrity_policy(const PolicyContainer *p)
{
    return p ? &p->integrity_policy : NULL;
}

SerializedPolicyContainer serialized_policy_container(const char *csp, const char *csp_report_only,
                                                     const char *self_origin,
                                                     SerializedEmbedderPolicy embedder,
                                                     const char *integrity_policy,
                                                     const char *referrer_policy)
{
    SerializedPolicyContainer out;

    DCHECK(self_origin != NULL && *self_origin,
           "§7.1.7's policy container was built with no CSP §2.2 SELF-ORIGIN — every CSP list has one and it "
           "cannot be recovered from the policy text (§2.2.2 states it from outside the bytes), so a container "
           "without one resolves `'self'` against nothing and reports the document's own scripts as blocked by "
           "its own policy; the ABSENCE of a container is serialized_policy_container_none");
    out.csp = csp;
    out.csp_report_only = csp_report_only;
    out.self_origin = self_origin;
    out.embedder = embedder;
    out.integrity_policy = integrity_policy;
    DCHECK(referrer_policy == NULL || fetch_is_referrer_policy(referrer_policy),
           "§7.1.7's referrer policy item was stated as a token Referrer Policy §3 does not define — every "
           "producer states §8.1's parse, a live container's item, or NULL for none");
    out.referrer_policy = referrer_policy;
    return out;
}

SerializedPolicyContainer serialized_policy_container_none(void)
{
    SerializedPolicyContainer out;

    out.csp = NULL;
    out.csp_report_only = NULL;
    out.self_origin = NULL;
    /* Every member is filled with its item's initial value, though only the self-origin is read for an absent
       container. */
    out.embedder = serialized_embedder_policy_new();
    out.integrity_policy = NULL;
    out.referrer_policy = NULL;
    return out;
}

SerializedPolicyContainer serialized_policy_container_or_none(const char *csp, const char *csp_report_only,
                                                              const char *self_origin,
                                                              SerializedEmbedderPolicy embedder,
                                                              const char *integrity_policy,
                                                              const char *referrer_policy)
{
    /* Policies with no self-origin are a relay that stopped writing the field, never the absence of a container. */
    DCHECK(!((csp != NULL && *csp) || (csp_report_only != NULL && *csp_report_only)) ||
           (self_origin != NULL && *self_origin),
           "a §7.1.7 policy container arrived from outside this engine with POLICIES and no CSP §2.2 "
           "SELF-ORIGIN — the two halves of one CSP list travel together (§2.2 makes the list a struct of "
           "both), so this is a relay that stopped writing the origin field and not a document with no "
           "container; `'self'` would resolve against this document's own address instead of the creator's");
    if (!(self_origin != NULL && *self_origin)) return serialized_policy_container_none();
    return serialized_policy_container(csp, csp_report_only, self_origin, embedder, integrity_policy,
                                       referrer_policy);
}

SerializedPolicyContainer serialized_policy_container_of(const PolicyContainer *p)
{
    DCHECK(p != NULL,
           "§7.1.7's policy container was serialized from nothing — every Document has one, including the "
           "initial about:blank §7.3.2.1 clones the creator's into, which is why the clone is an ordinary rule "
           "rather than an inheritance rule written for CSP; the ABSENCE is serialized_policy_container_none");
    /* Asked here so that a failure names the container, not origin_serialized's argument. */
    DCHECK(policy_container_self_origin(p) != NULL,
           "a policy container's CSP list has no CSP §2.2 SELF-ORIGIN to serialize — every list has one and "
           "policy_container_new parses it in whether or not there is policy text, so a container without one "
           "was built somewhere that did not state it");
    return serialized_policy_container(policy_container_csp(p), policy_container_csp_report_only(p),
                                       origin_serialized(policy_container_self_origin(p)),
                                       serialized_embedder_policy_of(policy_container_embedder(p)),
                                       p->integrity_policy_text,
                                       policy_container_referrer_policy(p));
}

bool serialized_policy_container_exists(SerializedPolicyContainer c)
{
    return c.self_origin != NULL && *c.self_origin;
}

SerializedPolicyContainer policy_container_determine_navigation_params(const char *response_url,
                                                                      SerializedPolicyContainer response,
                                                                      SerializedPolicyContainer inherited)
{
    UrlRecord rec;
    bool parsed, local, srcdoc;
    bool has_inherited = serialized_policy_container_exists(inherited);

    DCHECK(response_url != NULL && *response_url,
           "§7.1.7's determine-navigation-params-policy-container was asked without a responseURL — its third "
           "step turns on whether that URL is LOCAL (Fetch §2.1), so without it there is no algorithm to run");
    /* Step 4's container, or step 5's new one, whose list needs a self-origin too. */
    DCHECK(serialized_policy_container_exists(response),
           "a Document was created with no origin for its own CSP list — §2.2.2 makes that origin the list's "
           "self-origin and §7.1.7 step 5's new container needs one just as a response-delivered list does, so "
           "without it a `'self'` in this document's own policy matches nothing it could ever load");

    url_record_init(&rec);
    parsed = url_parse(&rec, response_url, strlen(response_url), NULL);
    /* Every caller has parsed this address already to derive the Document's origin. */
    CHECK(parsed, "policy container: the address a Document is being created at does not parse, so §7.1.7's "
                  "local-URL step has nothing to ask");
    local  = url_scheme_is_local(rec.scheme);
    /* Step 2, about:srcdoc, answers the parent's container, which is `inherited` here. */
    srcdoc = url_matches_about(&rec, "srcdoc", true);
    url_record_free(&rec);

    DCHECK(!srcdoc || has_inherited,
           "§7.1.7 step 2 reached an `about:srcdoc` Document with no parent policy container — the standard "
           "ASSERTS one is there, because a srcdoc Document is created by its parent and has no response of "
           "its own; the caller that named this address did not carry the container that goes with it");

    /* Step 3, then steps 4 and 5. One container is returned whole. */
    return (local && has_inherited) ? inherited : response;
}

SandboxFlags policy_csp_derived_sandboxing_flags(const char *serialized_csp_list, size_t len)
{
    /* HTML §7.1.5's algorithm: the last `sandbox` directive of the enforce policies decides, where every other
       CSP question is answered by all the policies together. The directive's value is a token set and not a
       source list, so its raw text is parsed. An empty value sets every flag and an absent directive none. */
    CspList list;
    SandboxFlags out = 0;
    size_t i;

    memset(&list, 0, sizeof list);
    /* No self-origin, since this list never matches a URL. */
    csp_list_parse(&list, serialized_csp_list, len, NULL, CSP_DISPOSITION_ENFORCE);
    for (i = 0; i < list.n_policies; i++) {
        const CspDirective *d;

        if (!csp_policy_is_enforced(&list.policies[i])) continue;
        d = csp_policy_directive(&list.policies[i], "sandbox");
        if (d)
            out = sandbox_parse_directive(d->value_text.p, d->value_text.n);
    }
    csp_list_free(&list);
    return out;
}

/* CSP §4.4.1's steps for one policy. 'trusted-types-eval' permits compilation only where the realm requires
   Trusted Types for 'script', since only then did the steps before the walk run the source through them. */
static bool policy_permits_compilation(const CspPolicy *policy, bool trusted_types_required)
{
    const CspDirective *d = csp_policy_string_compilation_directive(policy);

    /* A policy with neither directive says nothing about compilation. */
    if (!d) return true;
    if (trusted_types_required && csp_source_list_contains(d, "'trusted-types-eval'")) return true;
    return csp_source_list_contains(d, "'unsafe-eval'");
}

/* CSP §4.2.3's inner loop for one policy, as one lookup. Every directive with an inline check first asks §6.8.2
   for the effective directive of the type and §6.8.4 whether it is the one to run for it, which at most one
   directive of a policy is. That check is then §6.7.3.3 over its own value. */
static bool policy_permits_inline(const CspPolicy *policy, CspInlineType type,
                                  const lxb_dom_element_t *element, const char *source, size_t source_len)
{
    const CspDirective *d =
        csp_policy_governing_directive(policy, csp_effective_directive_for_inline_checks(type));

    /* `img-src 'none'` alone blocks no inline content. */
    if (!d) return true;
    return csp_element_match_source_list(d, element, type, source, source_len) == CSP_MATCHES;
}

/* The @S sink that a refusal of this inline type closes. */
static SolveDoor policy_inline_door(CspInlineType type)
{
    switch (type) {
    case CSP_INLINE_SCRIPT:
    case CSP_INLINE_SCRIPT_ATTRIBUTE: return SOLVE_DOOR_MARKUP;
    case CSP_INLINE_NAVIGATION:       return SOLVE_DOOR_NAVIGATION;
    case CSP_INLINE_STYLE:
    case CSP_INLINE_STYLE_ATTRIBUTE:  return SOLVE_DOOR_NONE;
    }
    DFAIL("an inline check was asked for a type CSP §4.2.3 and §4.2.4 do not name");
    return SOLVE_DOOR_NONE;
}

/* CSP §4.2.3. The walk goes on past a refusal, because each policy that refuses reports its own violation. */

/* Named residual. Not covered: a `style` attribute ("style attribute"), which CSSOM §7.1's block and
   core/css/css_style_declaration.c's cascade read unasked. Next diff builds: this question at the attribute's change
   steps. Absence shows as: `style="..."` applied, and no securitypolicyviolation event, under `style-src 'none'`,
   which Chrome 159 blocks. */
bool policy_allows_inline(CspReporter reporter, const PolicyContainer *p, CspInlineType type,
                          const lxb_dom_element_t *element, const char *source, size_t source_len)
{
    bool allowed = true;
    size_t i;

    if (!p) return true;
    for (i = 0; i < p->csp->list.n_policies; i++)
        if (!policy_permits_inline(&p->csp->list.policies[i], type, element, source, source_len)) {
            /* The directive reported is §6.8.2's for the type, the one policy_permits_inline asked about. */
            csp_report_violation_for_global(reporter, &p->csp->list.policies[i],
                                            csp_effective_directive_for_inline_checks(type),
                                            CSP_RESOURCE_INLINE, source, source_len, element);
            if (csp_policy_is_enforced(&p->csp->list.policies[i])) {
                allowed = false;
                if (reporter.ctx)
                    solve_policy_refused(reporter.ctx, policy_inline_door(type),
                                         csp_effective_directive_for_inline_checks(type),
                                         &p->csp->list.policies[i], source, source_len);
            }
        }
    return allowed;
}

/* CSP §4.4.1's walk. It too goes on past a refusal, and the caller throws the EvalError after it. */
bool policy_allows_string_compilation(CspReporter reporter, const PolicyContainer *p, bool trusted_types_required,
                                      const char *source, size_t source_len)
{
    bool allowed = true;
    size_t i;

    if (!p) return true;
    for (i = 0; i < p->csp->list.n_policies; i++)
        if (!policy_permits_compilation(&p->csp->list.policies[i], trusted_types_required)) {
            /* The violation is the literal "script-src"'s. csp_violation.c takes the sample. */
            csp_report_violation_for_global(reporter, &p->csp->list.policies[i], "script-src", CSP_RESOURCE_EVAL,
                                            source, source_len, NULL);
            if (csp_policy_is_enforced(&p->csp->list.policies[i])) {
                allowed = false;
                if (reporter.ctx)
                    solve_policy_refused(reporter.ctx, SOLVE_DOOR_COMPILE, "script-src", &p->csp->list.policies[i],
                                         source, source_len);
            }
        }
    return allowed;
}

/* CSP §6.7.2.1 Does request violate policy? for one policy, as one lookup. Every directive with a pre-request
   check first asks §6.8.1 for the request's effective directive and §6.8.4 whether it is the one to run for it,
   which at most one directive of a policy is.

   Which check runs follows `effective` and never the governing directive's own name: `default-src` and
   `child-src` run the check of the effective directive over their own value (§6.1.3.1, §6.1.1.1). For a script
   it is §6.7.1.1. For a style, §6.1.14.1 asks the nonce first. The others are §6.7.2.5 alone. */

/* Named residual. Not covered: 'strict-dynamic' for a worker. Chrome 159 lets any worker load where the list
   that governs `worker-src` holds it. Next diff builds: that test for the effective directive `worker-src`.
   Absence shows as: `new Worker("/w.js")` refused under `script-src 'strict-dynamic' 'nonce-x'`. */
static bool policy_blocks_request(const CspPolicy *policy, const UrlRecord *url, const char *effective,
                                  const char *destination, CspRequestMetadata metadata,
                                  const Origin *self_origin, int redirect_count)
{
    const CspDirective *d = csp_policy_governing_directive(policy, effective);

    /* `img-src 'none'` alone blocks no `fetch()`. */
    if (!d)
        return false;
    if (!strcmp(effective, "script-src-elem")) {
        /* §6.7.1.1 step 1's condition. Of the destinations §6.8.1 gives to `script-src-elem`, `xslt` is not
           script-like, and the algorithm allows it. */
        if (!fetch_is_script_like(destination))
            return false;
        /* Step 1.1, the nonce, which comes before 'strict-dynamic' and so admits a parser-inserted `<script
           nonce src>`. */
        if (csp_nonce_match_source_list(d, metadata.nonce, metadata.nonce_len) == CSP_MATCHES)
            return false;
        /* Step 1.2. Over an unknown it is undecided wherever the list holds a hash-source. */
        if (metadata.integrity_unknown)
            DFAIL("CSP §6.7.1.1 step 1.2 asked §6.7.2.4 Does integrity metadata match source list? of a script "
                  "request whose integrity metadata is unknown external input with no example. Build the fork "
                  "over its two completions at the request's creating algorithm, which holds the unknown");
        else if (csp_integrity_match_source_list(d, metadata.integrity, metadata.integrity_len) == CSP_MATCHES)
            return false;
        /* Step 1.3. 'strict-dynamic' decides the request outright, and the list's hosts are never asked. */
        if (csp_source_list_contains(d, "'strict-dynamic'"))
            return metadata.parser == CSP_PARSER_METADATA_PARSER_INSERTED;
    } else if (!strcmp(effective, "style-src-elem")) {
        /* §6.1.14.1 step 3. */
        if (csp_nonce_match_source_list(d, metadata.nonce, metadata.nonce_len) == CSP_MATCHES)
            return false;
    }
    if (csp_source_list_match_url(d, url, self_origin, redirect_count) == CSP_MATCHES)
        return false;
    return true;
}

CspRequestMetadata csp_request_metadata(const char *nonce, size_t nonce_len,
                                        const char *integrity, size_t integrity_len,
                                        CspParserMetadata parser)
{
    CspRequestMetadata m;

    DCHECK(nonce != NULL && integrity != NULL,
           "a request's CSP metadata was stated with a NULL field. Fetch §2.2.5 gives every request both a "
           "cryptographic nonce metadata and an integrity metadata and makes the empty string their initial "
           "value, so a caller with nothing to carry states an empty string with a zero length — and a caller "
           "whose OPERATION sets neither field says so with csp_request_metadata_unstated, which is a "
           "different claim about a named algorithm and reads as one");
    DCHECK(parser == CSP_PARSER_METADATA_EMPTY || parser == CSP_PARSER_METADATA_PARSER_INSERTED ||
           parser == CSP_PARSER_METADATA_NOT_PARSER_INSERTED,
           "a request's CSP metadata was stated with a parser metadata outside Fetch §2.2.5's domain — \"A "
           "request has associated parser metadata which is the empty string, \"parser-inserted\", or "
           "\"not-parser-inserted\".\" and nothing else, so a fourth value is a zero-filled or miscast "
           "struct rather than a request state");
    m.nonce = nonce;
    m.nonce_len = nonce_len;
    m.integrity = integrity;
    m.integrity_len = integrity_len;
    m.parser = parser;
    m.integrity_unknown = false;
    return m;
}

CspRequestMetadata csp_request_metadata_integrity_unknown(const char *nonce, size_t nonce_len,
                                                          CspParserMetadata parser)
{
    CspRequestMetadata m = csp_request_metadata(nonce, nonce_len, "", 0, parser);

    m.integrity_unknown = true;
    return m;
}

CspRequestMetadata csp_request_metadata_unstated(void)
{
    return csp_request_metadata("", 0, "", 0, CSP_PARSER_METADATA_EMPTY);
}

CspRequestVerdict policy_should_block_request(CspReporter reporter, const PolicyContainer *p,
                                              const UrlRecord *url, const char *destination,
                                              CspRequestMetadata metadata, int redirect_count)
{
    CspRequestVerdict result = CSP_REQUEST_ALLOWED;
    const char *effective;
    char *serialized = NULL;
    size_t i;

    /* A NULL field is a struct that no constructor built. */
    DCHECK(metadata.nonce != NULL && metadata.integrity != NULL &&
           metadata.parser != CSP_PARSER_METADATA_UNPLACED,
           "§4.1.2 was entered with a CSP request metadata whose fields were never placed — Fetch §2.2.5 makes "
           "the two metadata strings, with the empty string as their initial value, and gives parser metadata "
           "a three-member domain the empty string is the initial member of, so a NULL and an UNPLACED are "
           "neither of them a request state. Build the value with csp_request_metadata or "
           "csp_request_metadata_unstated; a designated initializer zero-fills what it does not name and is "
           "what this catches");

    if (!p)
        return CSP_REQUEST_ALLOWED;
    effective = csp_effective_directive_for_request(destination);
    /* §6.8.1 gives a violation report's upload no directive, so nothing can block it. */
    if (!effective)
        return CSP_REQUEST_ALLOWED;
    /* CSP §4.1.2 step 3. The walk goes on past a violation, because each policy violated reports its own. */

    /* Named residual. Not covered: a redirect. The host follows one itself (host/src/fetch.rs), where Fetch
       §4.5 HTTP-redirect fetch runs Main fetch, and so this check, again for the new URL with a redirect count
       of 1 or more. Next diff builds: each hop asked of the engine before it is sent, with the request's first
       URL carried beside its current one, since §2.4.2 reports the first. Absence shows as: a reply delivered
       from a host that the page's `connect-src` refuses, reached through a redirect. */
    for (i = 0; i < p->csp->list.n_policies; i++)
        if (csp_policy_is_enforced(&p->csp->list.policies[i]) &&
            policy_blocks_request(&p->csp->list.policies[i], url, effective, destination, metadata,
                                  p->csp->list.self_origin, redirect_count)) {
            /* CSP §2.4.2's resource, serialized only once something violates. */
            if (!serialized) {
                serialized = url_serialize(url, /*exclude_fragment*/ false);
                CHECK(serialized != NULL,
                      "§2.4.2's resource could not be serialized — an allocation failure while composing a "
                      "violation for a request this walk has already refused");
            }
            csp_report_violation_for_url(reporter, &p->csp->list.policies[i], effective, serialized);
            result = CSP_REQUEST_BLOCKED;
        }
    free(serialized);
    return result;
}

void policy_report_violations_for_request(CspReporter reporter, const PolicyContainer *p, const UrlRecord *url,
                                          const char *destination, CspRequestMetadata metadata,
                                          int redirect_count)
{
    const char *effective;
    char *serialized = NULL;
    size_t i;

    DCHECK(metadata.nonce != NULL && metadata.integrity != NULL &&
           metadata.parser != CSP_PARSER_METADATA_UNPLACED,
           "§4.1.1 was entered with a CSP request metadata whose fields were never placed — build it with "
           "csp_request_metadata or csp_request_metadata_unstated, as §4.1.2's own entry requires");
    if (!p)
        return;
    effective = csp_effective_directive_for_request(destination);
    if (!effective)
        return;   /* as in policy_should_block_request */
    for (i = 0; i < p->csp->list.n_policies; i++) {
        if (csp_policy_is_enforced(&p->csp->list.policies[i]))
            continue;
        if (!policy_blocks_request(&p->csp->list.policies[i], url, effective, destination, metadata,
                                   p->csp->list.self_origin, redirect_count))
            continue;
        if (!serialized) {
            serialized = url_serialize(url, /*exclude_fragment*/ false);
            CHECK(serialized != NULL, "§2.4.2's resource could not be serialized — an allocation failure while "
                                      "composing a report-only violation");
        }
        csp_report_violation_for_url(reporter, &p->csp->list.policies[i], effective, serialized);
    }
    free(serialized);
}

CspRequestVerdict policy_request_verdict(const PolicyContainer *p, const UrlRecord *url, const char *destination,
                                         CspRequestMetadata metadata, int redirect_count,
                                         const CspDirective **governing)
{
    const char *effective = csp_effective_directive_for_request(destination);
    CspRequestVerdict verdict;
    size_t i;

    DCHECK(governing != NULL, "policy_request_verdict was asked for no governing directive out-parameter");
    *governing = NULL;
    verdict = policy_should_block_request(csp_reporter_none(), p, url, destination, metadata, redirect_count);
    if (verdict == CSP_REQUEST_ALLOWED)
        return verdict;
    /* The loop's predicate again, to name the first policy that refused. */
    for (i = 0; i < p->csp->list.n_policies && !*governing; i++)
        if (csp_policy_is_enforced(&p->csp->list.policies[i]) &&
            policy_blocks_request(&p->csp->list.policies[i], url, effective, destination, metadata,
                                  p->csp->list.self_origin, redirect_count))
            *governing = csp_policy_governing_directive(&p->csp->list.policies[i], effective);
    DCHECK(*governing != NULL,
           "CSP §4.1.2 answered Blocked and no policy of the list is violated under §6.7.2.1 — the two walks ask "
           "one predicate of one list, and a violated policy always has the §6.8.4 directive that refused it");
    return verdict;
}

/* CSP §6.4.1.1 form-action Pre-Navigation Check, over every policy. A directive with no fallback: a policy without
   it says nothing. */
bool policy_allows_form_action(CspReporter reporter, const PolicyContainer *p, const UrlRecord *url,
                               int redirect_count)
{
    bool allowed = true;
    size_t i;

    if (!p) return true;
    for (i = 0; i < p->csp->list.n_policies; i++) {
        const CspPolicy *policy = &p->csp->list.policies[i];
        const CspDirective *d = csp_policy_directive(policy, "form-action");
        char *serialized;

        if (!d || csp_source_list_match_url(d, url, p->csp->list.self_origin, redirect_count) == CSP_MATCHES)
            continue;
        serialized = url_serialize(url, /*exclude_fragment*/ false);
        CHECK(serialized != NULL, "CSP §6.4.1.1's violation could not be given its URL");
        csp_report_violation_for_url(reporter, policy, "form-action", serialized);
        free(serialized);
        if (csp_policy_is_enforced(policy)) allowed = false;
    }
    return allowed;
}
