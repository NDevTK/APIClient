/* HTML §7.1.7 Policy containers, and the questions CSP asks of one. See policy_container.c.

   A container is a flat parse over texts it owns, so it serializes to those texts and is rebuilt by parsing
   them again. §7.1.7's clone is that one operation in a heap, across instances (a cross-origin child's
   instance) and across sessions. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_POLICY_CONTAINER_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_POLICY_CONTAINER_H
#include <stdbool.h>
#include <stddef.h>

#include "core/frame/csp_directive_list.h"
#include "core/frame/csp_source_list.h"
#include "core/frame/csp_violation.h"
#include "core/frame/embedder_policy.h"
#include "core/frame/sandboxing.h"
#include "quickjs.h"

typedef struct PolicyContainer PolicyContainer;

/* A container stating its items. Every string is copied.
   - `csp_text` is a serialized CSP list (CSP §2.2, comma-delimited) of enforce policies. NULL or "" is none.
   - `self_origin` is the list's other half, which the text does not hold: the origin of the response's URL, or
     the creator's for a clone. Borrowed, since an origin lives for the agent.
   - `referrer_policy` is a Referrer Policy §3 token, or NULL for the default one.
   - `embedder` is §7.1.4's embedder policy; a caller with no response states serialized_embedder_policy_new().
   - `integrity_policy_text` is the `Integrity-Policy` header, or NULL. */
/* `csp_report_text` is the serialized list of report policies (CSP §2.2.2's
   `Content-Security-Policy-Report-Only`), parsed after `csp_text`'s into the same list. NULL or "" is none. */
PolicyContainer *policy_container_new(const char *csp_text, const char *csp_report_text, const Origin *self_origin,
                                      const char *referrer_policy, SerializedEmbedderPolicy embedder,
                                      const char *integrity_policy_text);

/* §7.1.7's clone a policy container: a deep copy with the source's CSP self-origin, so `'self'` in a policy
   that an about:blank child inherited still names the origin the policy came from. */
PolicyContainer *policy_container_clone(const PolicyContainer *src);
void policy_container_free(PolicyContainer *p);

/* HTML §4.2.5.3 Pragma directives, content security policy state step 5: append policies to the container's CSP
   list. Each policy is enforced independently, so an append can only narrow.

   The list is the running flow's. The append builds a new immutable list state and moves the container's
   pointer to it, after capturing the pointer into the flow's delta, held by `owner`, the JS object whose record
   owns the container. `owner` may be JS_UNDEFINED only for a container no flow can reach.

   `serialized_policies` is a serialized list (CSP §2.2), borrowed, not empty, with no `sandbox` directive (§4.2.5.3
   step 4 removes it, and the Document's flags were computed at its creation). */
void policy_container_enforce_policies(JSContext *ctx, JSValueConst owner, PolicyContainer *p,
                                       const char *serialized_policies);

/* The serialized enforce policies, as an append left them. Borrowed. NULL for none. */
const char *policy_container_csp(const PolicyContainer *p);
/* The serialized report policies. Borrowed. NULL for none. */
const char *policy_container_csp_report_only(const PolicyContainer *p);
/* The parsed CSP list, which every directive question is asked of. Borrowed. NULL only for no container, which
   answers as a list of no policies does. */
const CspList *policy_container_csp_list(const PolicyContainer *p);
/* Whether an enforced policy has the `upgrade-insecure-requests` directive. False for no container. */
bool policy_upgrades_insecure_requests(const PolicyContainer *p);
/* The CSP list's self-origin, for a caller that passes the container on. NULL only for no container. */
const Origin *policy_container_self_origin(const PolicyContainer *p);
/* §7.1.4's embedder policy, which §7.1.4.2's check reads off a child navigable's container document. Borrowed.
   NULL only for no container, which is not `unsafe-none`. */
const EmbedderPolicy *policy_container_embedder(const PolicyContainer *p);

/* §7.1.7's integrity policy, parsed (Subresource Integrity §3.8). NULL only for no container; a response with
   no header has §3.8's new, empty one. The struct is core/fetch/integrity_policy.h's, declared here and not
   included because that header includes fetch.h, which includes this one. */
struct IntegrityPolicy;
const struct IntegrityPolicy *policy_container_integrity_policy(const PolicyContainer *p);

/* §7.1.7's referrer policy item as the running flow holds it. Static storage. */
const char *policy_container_referrer_policy(const PolicyContainer *p);
/* HTML §4.2.5.1 Standard metadata names' `referrer` step 6. The write is captured into the running flow's delta
   first, held by `owner`. `policy` is a Referrer Policy §3 token. */
void policy_container_set_referrer_policy(JSContext *ctx, JSValueConst owner, PolicyContainer *p,
                                         const char *policy);

/* A policy container as it crosses a seam: a navigation's job, a `navigable.create` notice, the host's ABI. All
   of it is text and borrowed, so a receiver that outlives the call copies it.

   It is built only by the functions below, never by an initializer: they take every item, so an item added here
   stops each producer from compiling until it states one. */
typedef struct {
    const char *csp;           /* CSP §2.2's enforce policies. NULL or "" is none. */
    /* The report policies, apart because the serialization carries no disposition. NULL or "" is none. */
    const char *csp_report_only;
    /* The CSP list's self-origin, serialized. Its presence says that there is a container at all, since every
       CSP list has one whether or not it holds policies. Ask serialized_policy_container_exists. */
    const char *self_origin;
    /* §7.1.4's embedder policy. Always present. */
    SerializedEmbedderPolicy embedder;
    /* §7.1.7's integrity policy, as its header's text. NULL for a response with no `Integrity-Policy`. */
    const char *integrity_policy;
    /* §7.1.7's referrer policy, a Referrer Policy §3 token: §8.1's parse of the response's `Referrer-Policy`,
       "" when it names none. NULL where the creator states none, which is the default referrer policy. */
    const char *referrer_policy;
} SerializedPolicyContainer;

/* A container that exists. `self_origin` is required; a caller with no embedder policy to state passes
   serialized_embedder_policy_new(). */
SerializedPolicyContainer serialized_policy_container(const char *csp, const char *csp_report_only,
                                                      const char *self_origin,
                                                      SerializedEmbedderPolicy embedder,
                                                      const char *integrity_policy,
                                                      const char *referrer_policy);

/* §7.1.7's null container: a Document with no creator. */
SerializedPolicyContainer serialized_policy_container_none(void);

/* §7.1.7's container or null as it arrives from outside the engine, where an absent self-origin spells the
   null. The other items of an absent container are discarded. */
SerializedPolicyContainer serialized_policy_container_or_none(const char *csp, const char *csp_report_only,
                                                              const char *self_origin,
                                                              SerializedEmbedderPolicy embedder,
                                                              const char *integrity_policy,
                                                              const char *referrer_policy);

/* A live container's serialization, every item. `p` must exist. The bytes are borrowed from `p` and from the
   agent's origin records. */
SerializedPolicyContainer serialized_policy_container_of(const PolicyContainer *p);

/* §7.1.7's `is not null`. */
bool serialized_policy_container_exists(SerializedPolicyContainer c);

/* HTML §7.1.7's determine navigation params policy container. `response_url` is the address the Document is
   created at. `response` is the container of its own response, or for a Document with none a container with no
   policies and that address's origin; it always exists. `inherited` is the creator's container, or none, and
   stands for both the initiator's and the parent's. The answer is `inherited` for a local URL (`about`, `blob`
   or `data`, Fetch §2.1) and `response` for any other, even when that response stated no policy. */

/* Named residual. Not covered: the history policy container of step 1. Next diff builds: a container in the
   session history entry's document state (core/frame/session_history.c), stored for a URL that requires it.
   Absence shows as: a reloaded `about:` document keeps a policy that a script had added to it with a `<meta>`. */
SerializedPolicyContainer policy_container_determine_navigation_params(const char *response_url,
                                                                      SerializedPolicyContainer response,
                                                                      SerializedPolicyContainer inherited);

/* CSP §4.2.3 Should element's inline type behavior be blocked by Content Security Policy?, true for Allowed.
   Content runs only if every policy permits it. `element` is the one the content belongs to, where a violation is
   reported; for a `javascript:` navigation (§4.2.4) it is the frame's, or NULL. `nonce` is the element's
   (nonce_attribute_metadata), or "". `source` is borrowed and need not be NUL-terminated. Each policy that refuses is reported through `reporter`. */
bool policy_allows_inline(CspReporter reporter, const PolicyContainer *p, CspInlineType type,
                          const lxb_dom_element_t *element, const char *nonce, const char *source, size_t source_len);

/* CSP §4.4.1 EnsureCSPDoesNotBlockStringCompilation, for `eval`, `new Function` and `setTimeout` of a string:
   the walk over the policies. The Trusted Types steps before it are the caller's
   (core/html/ensure_can_compile_strings.h). `trusted_types_required` is whether the realm requires Trusted
   Types for 'script'. `source` is sourceString, which a violation samples. */
bool policy_allows_string_compilation(CspReporter reporter, const PolicyContainer *p, bool trusted_types_required,
                                      const char *source, size_t source_len);

/* CSP §4.1.2 Should request be blocked by Content Security Policy?, which Fetch §4.1 Main fetch step 7 asks. A
   request is blocked if any enforced policy is violated. `url` is the request's current URL, `destination` its
   Fetch §2.2.5 destination string and `redirect_count` its redirect count. */
typedef enum {
    CSP_REQUEST_ALLOWED = 0,
    CSP_REQUEST_BLOCKED = 1,
} CspRequestVerdict;

/* The fields of a Fetch §2.2.5 request that CSP reads besides its URL, destination and redirect count. The
   strings carry their length and need no terminator. A request's initial value for each field is the empty
   string, so NULL is never a request's state, and a zero-filled struct is told apart from every legal one. It
   is built only by the functions below. */
/* Fetch §2.2.5's parser metadata. The first member is not one of its values: it is what a zero-filled struct holds. */
typedef enum {
    CSP_PARSER_METADATA_UNPLACED = 0,
    /* The initial value: the algorithm that made the request stated none. */
    CSP_PARSER_METADATA_EMPTY,
    CSP_PARSER_METADATA_PARSER_INSERTED,
    CSP_PARSER_METADATA_NOT_PARSER_INSERTED,
} CspParserMetadata;

typedef struct {
    const char *nonce;        /* cryptographic nonce metadata, borrowed */
    size_t      nonce_len;
    const char *integrity;    /* integrity metadata, borrowed */
    size_t      integrity_len;
    CspParserMetadata parser;
    /* The integrity metadata is an unknown with no example (Fetch §5.4's init["integrity"]). `integrity` is
       then "" and says nothing. */
    bool        integrity_unknown;
    /* The request's first URL, serialized and borrowed, which §2.4.2 reports; NULL where the URL asked about is it. */
    const char *first_url;
} CspRequestMetadata;

/* All three fields stated. Neither pointer may be NULL. */
CspRequestMetadata csp_request_metadata(const char *nonce, size_t nonce_len,
                                        const char *integrity, size_t integrity_len,
                                        CspParserMetadata parser);

/* The three initial values, for a request whose algorithm sets none of the fields. A caller names that algorithm. */
CspRequestMetadata csp_request_metadata_unstated(void);

/* As csp_request_metadata, with the integrity metadata an unknown with no example. */
CspRequestMetadata csp_request_metadata_integrity_unknown(const char *nonce, size_t nonce_len,
                                                          CspParserMetadata parser);

CspRequestVerdict policy_should_block_request(CspReporter reporter, const PolicyContainer *p,
                                              const UrlRecord *url, const char *destination,
                                              CspRequestMetadata metadata, int redirect_count);

/* CSP §4.1.1 Report Content Security Policy violations for request: each report policy the request violates is
   reported, and nothing is blocked. */
void policy_report_violations_for_request(CspReporter reporter, const PolicyContainer *p, const UrlRecord *url,
                                          const char *destination, CspRequestMetadata metadata,
                                          int redirect_count);

/* CSP §6.4.1.1 form-action Pre-Navigation Check over the policies of the form's document, true for "Allowed". `url` is
   the submission's address, and `redirect_count` how many redirects led to it. Each policy that refuses reports. */
bool policy_allows_form_action(CspReporter reporter, const PolicyContainer *p, const UrlRecord *url,
                               const char *reported_url, int redirect_count);

/* CSP §4.1.2's answer alone: nothing is reported. `*governing` is the §6.8.4 directive of the first enforced
   policy that refuses, or NULL when the answer is Allowed. `governing` may not be NULL. */
CspRequestVerdict policy_request_verdict(const PolicyContainer *p, const UrlRecord *url, const char *destination,
                                         CspRequestMetadata metadata, int redirect_count,
                                         const CspDirective **governing);

/* HTML §7.1.5 Sandboxing's CSP-derived sandboxing flags of a serialized list of enforce policies: the last
   `sandbox` directive's flags, or none. It takes text because a navigation asks before the container exists.
   The text must hold no `<meta>` policy, whose `sandbox` directive counts for nothing (HTML §4.2.5.3 step 4
   removes it). */
SandboxFlags policy_csp_derived_sandboxing_flags(const char *serialized_csp_list, size_t len);

#endif
