/* The navigable notices' field tables: what `navigable.create`, `navigable.swap`, `navigable.navigate` and
 * `navigable.open` carry, in order, as one declaration every composer and reader derives its indices from.
 *
 * A notice is the operation name and then one TAB before each field (solver/engine.h's engine_notice_build).
 * The enumerators below are a field's position among the fields, which is the composer's array index; a reader
 * that splits the whole record on TAB finds field `i` at `1 + i`, after the operation name.
 * Each entry states its encoding. A TOKEN is written raw and its grammar holds no TAB. A BASE64 field is a
 * byte string written as RFC 4648 §4 base64 by the engine's codec (JS_Base64Encode), whose alphabet holds no
 * TAB, and a reader decodes it. So no field holds a TAB and every record has exactly its table's count.
 * The native host's reader (host/src/notice.rs) is held to these lists by its tables_are_the_headers test, and
 * engine/noticegen.mjs derives a node driver's table from this file. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGABLE_NOTICE_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGABLE_NOTICE_H

/* `navigable.create`: a navigable whose document another agent hosts (core/frame/navigable.c). Items of HTML
   §7.1.7's clone of the creator's container cross because the hosting instance cannot derive them. The two CSP
   texts are BASE64 because CSP's grammar admits a TAB (optional-ascii-whitespace includes %x09) and a
   violation report's original-policy is the policy as delivered, so the text is carried rather than
   re-serialized. Each field's grammar is stated at the composer.

   Two addresses name their own response, which no fetch makes, so the engine states it: an iframe srcdoc's (HTML
   §7.4.5's create navigation params from a srcdoc resource) and a `data:` URL's (Fetch §4.3), decoded by
   core/fetch/data_url.h. A `data:` address with an empty type is a load that failed. */
#define NAVIGABLE_CREATE_FIELDS(X)                                                                         \
    X(CHILD, child, TOKEN)                     /* the new document's world name */                               \
    X(CREATOR, creator, TOKEN)                 /* the creating document's world name */                          \
    X(ADDRESS, address, TOKEN)                 /* the address the navigable is navigated to */                   \
    X(ORIGIN, origin, TOKEN)                   /* that address's origin, serialized */                           \
    X(TOP_LEVEL_URL, topLevelUrl, TOKEN)       /* HTML §8.1.3.1's top-level creation URL */                      \
    X(CSP_SELF_ORIGIN, cspSelfOrigin, TOKEN)   /* CSP §2.2's self-origin of the creator's list */                \
    X(COEP, coep, TOKEN)                       /* HTML §7.1.4's embedder policy value */                         \
    X(COEP_ENDPOINT, coepEndpoint, TOKEN)      /* its reporting endpoint */                                      \
    X(COEP_REPORT_ONLY, coepReportOnly, TOKEN) /* its report-only value */                                       \
    X(COEP_REPORT_ONLY_ENDPOINT, coepReportOnlyEndpoint, TOKEN)                                                  \
    X(REFERRER_POLICY, referrerPolicy, TOKEN)  /* HTML §7.1.7's referrer policy item, Referrer Policy §3 */    \
    X(PARENT, parent, TOKEN)                   /* HTML §7.3.1.3's parent navigable (remote_object.h), or `u` */  \
    X(CONTAINER_POLICY, containerPolicy, TOKEN) /* Permissions Policy §9.5's result for the container */         \
    X(ANCESTOR_ORIGINS, ancestorOrigins, TOKEN) /* HTML §3.1.3's internal ancestor origin objects list */        \
    X(FRAME_OWNER, frameOwner, TOKEN)          /* HTML §15.3.2's container frame element margins */             \
    X(SANDBOX_FLAGS, sandboxFlags, TOKEN)      /* HTML §7.1.5's creation sandboxing flag set */                  \
    X(PROVENANCE, provenance, TOKEN)           /* what the navigation is evidence of (PENDING_PROVENANCE_*) */   \
    X(GROUP, group, TOKEN)                     /* `creator` or `new` browsing context group */                   \
    X(DRIVEN, driven, TOKEN)                   /* the drive mark (PENDING_DRIVEN_*) */                           \
    X(PINNED, pinned, TOKEN)                   /* the witness mark (PENDING_PINNED_*) */                         \
    X(OPENER, opener, TOKEN)                   /* HTML §7.2.2.4's opener (remote_object.h), or `N` */            \
    X(CLOCK, clock, TOKEN)                     /* the creating flow's reply clock (engine_notice_clock) */       \
    X(METHOD, method, TOKEN)                   /* §7.4.5 step 6: `GET`, or `POST` with a POST resource */        \
    X(CONTENT_TYPE, contentType, TOKEN)        /* a POST resource's request content-type, else empty */         \
    X(BODY, body, TOKEN)                       /* its request body as RFC 4648 §4 base64, else `-` */           \
    X(ABOUT_BASE_URL, aboutBaseUrl, TOKEN)     /* HTML §7.4.5's about base URL of a srcdoc document, else `-` */  \
    X(STATED_TYPE, statedType, BASE64)         /* the Content-Type of a response the address itself names, else empty */ \
    X(STATED_BODY, statedBody, BASE64)         /* …and its body */                                                \
    X(POLICY, policy, BASE64)                  /* the creator's CSP list's enforce policies (CSP §2.2) */        \
    X(POLICY_REPORT_ONLY, policyReportOnly, BASE64) /* …and its report policies */

/* `navigable.swap` (HTML §7.1.3.2's browsing context group swap, core/frame/browsing_context_group.c) and
   `navigable.navigate` (a navigable navigated into a peer, core/frame/navigable.c): one record. A nested
   navigable's carries the facts its container holds, computed where the container is, in the create notice's
   grammars; a top-level traversable's states each grammar's word for none (`-`, `u`, Permissions Policy's no
   container, `none`, `-,-`). Every record carries HTML §7.1.7's clone of the initiator's policy container the
   load job holds, in the create notice's grammars. It is asked as a rendezvous, not told (core/frame/navigable_provision.h), and every
   arm forked while it is out asks again under the same document name, which the zone answers from its one
   provisioning. */
#define NAVIGABLE_PROVISION_FIELDS(X)                                                                      \
    X(DOCUMENT, document, TOKEN)               /* the new document's world name */                               \
    X(ADDRESS, address, TOKEN)                 /* the address loaded */                                          \
    X(ORIGIN, origin, TOKEN)                   /* that address's origin, serialized */                           \
    X(PROVENANCE, provenance, TOKEN)           /* what the load is evidence of (PENDING_PROVENANCE_*) */         \
    X(DRIVEN, driven, TOKEN)                   /* the drive mark (PENDING_DRIVEN_*) */                           \
    X(PINNED, pinned, TOKEN)                   /* the witness mark (PENDING_PINNED_*) */                         \
    X(ISSUER, issuer, TOKEN)                   /* HTML §7.4.2.2's sourceDocument, by its world name */         \
    X(OPENER, opener, TOKEN)                   /* the engine's claim of §7.2.2.4's opener (remote_object.h), or `N` */ \
    X(HELD, held, TOKEN)                       /* the zone's token for the response it holds for this load, or `-` */ \
    X(CLOCK, clock, TOKEN)                     /* the issuing flow's reply clock (engine_notice_clock) */       \
    X(METHOD, method, TOKEN)                   /* for HELD `-`: §7.4.5 step 6's `GET` or `POST`; else `-` */      \
    X(CONTENT_TYPE, contentType, TOKEN)        /* a POST resource's request content-type, else empty */         \
    X(BODY, body, TOKEN)                       /* its request body as RFC 4648 §4 base64, else `-` */ \
    X(SANDBOX_FLAGS, sandboxFlags, TOKEN)      /* HTML §7.1.5's set the engine states for the new document */    \
    X(TOP_LEVEL_URL, topLevelUrl, TOKEN)       /* HTML §8.1.3.1's top-level creation URL a nested one keeps */   \
    X(PARENT, parent, TOKEN)                   /* HTML §7.3.1.3's parent navigable (remote_object.h), or `u` */  \
    X(CONTAINER_POLICY, containerPolicy, TOKEN) /* Permissions Policy §9.5's result for the container */         \
    X(ANCESTOR_ORIGINS, ancestorOrigins, TOKEN) /* HTML §3.1.3's internal ancestor origin objects list */        \
    X(FRAME_OWNER, frameOwner, TOKEN)          /* HTML §15.3.2's container frame element margins */           \
    X(CSP_SELF_ORIGIN, cspSelfOrigin, TOKEN)   /* CSP §2.2's self-origin of the initiator's list */            \
    X(COEP, coep, TOKEN)                       /* HTML §7.1.4's embedder policy value */                         \
    X(COEP_ENDPOINT, coepEndpoint, TOKEN)      /* its reporting endpoint */                                      \
    X(COEP_REPORT_ONLY, coepReportOnly, TOKEN) /* its report-only value */                                       \
    X(COEP_REPORT_ONLY_ENDPOINT, coepReportOnlyEndpoint, TOKEN)                                                  \
    X(REFERRER_POLICY, referrerPolicy, TOKEN)  /* HTML §7.1.7's referrer policy item, Referrer Policy §3 */    \
    X(ABOUT_BASE_URL, aboutBaseUrl, TOKEN)     /* HTML §7.4.5's about base URL of a srcdoc document, else `-` */  \
    X(STATED_TYPE, statedType, BASE64)         /* the Content-Type of a response the address itself names, else empty */ \
    X(STATED_BODY, statedBody, BASE64)         /* …and its body */                                                \
    X(POLICY, policy, BASE64)                  /* the initiator's CSP list's enforce policies (CSP §2.2) */      \
    X(POLICY_REPORT_ONLY, policyReportOnly, BASE64) /* …and its report policies */

/* `navigable.open`: an auxiliary navigable this agent created and holds (HTML §7.3.1.7 step 8), so the zone has
   its own record of it before any navigation of it reaches a peer: who created it, under which record (the
   zone composes it from the creator's, docRecordAuxiliary, and refuses one §7.1.5 forbids), and its opener,
   which the zone accepts only as `N` or as the creator. Each field's grammar is the create notice's. */
#define NAVIGABLE_OPEN_FIELDS(X)                                                                           \
    X(CHILD, child, TOKEN)                     /* the new navigable's document's world name */                   \
    X(CREATOR, creator, TOKEN)                 /* the creating document's world name */                          \
    X(OPENER, opener, TOKEN)                   /* the engine's claim of §7.2.2.4's opener (remote_object.h), or `N` */ \
    X(SANDBOX_FLAGS, sandboxFlags, TOKEN)      /* HTML §7.1.5's creation sandboxing flag set, the engine's */    \
    X(PROVENANCE, provenance, TOKEN)           /* what the creating path is evidence of (PENDING_PROVENANCE_*) */ \
    X(DRIVEN, driven, TOKEN)                   /* the drive mark (PENDING_DRIVEN_*) */                           \
    X(PINNED, pinned, TOKEN)                   /* the witness mark (PENDING_PINNED_*) */

/* `navigable.child`: a child navigable this agent created and holds (HTML §7.3.1.3 create a new child navigable),
   so the zone records it before any of its documents asks for a fetch: the document a navigation of it supersedes
   is then one the zone knows to be a child navigable's, not its creator's. Each field's grammar is the create
   notice's. */
#define NAVIGABLE_CHILD_FIELDS(X)                                                                          \
    X(CHILD, child, TOKEN)                     /* the new navigable's document's world name */                   \
    X(CREATOR, creator, TOKEN)                 /* the creating document's world name, the container's */         \
    X(CONTAINER_POLICY, containerPolicy, TOKEN) /* Permissions Policy §9.5's answer for the child's origin */     \
    X(SANDBOX_FLAGS, sandboxFlags, TOKEN)      /* HTML §7.1.5's creation sandboxing flag set, the engine's */    \
    X(PROVENANCE, provenance, TOKEN)           /* what the creating path is evidence of (PENDING_PROVENANCE_*) */ \
    X(DRIVEN, driven, TOKEN)                   /* the drive mark (PENDING_DRIVEN_*) */                           \
    X(PINNED, pinned, TOKEN)                   /* the witness mark (PENDING_PINNED_*) */

enum { NAVIGABLE_NOTICE_TOKEN, NAVIGABLE_NOTICE_BASE64 };

#define NAVIGABLE_NOTICE_ENUM_CREATE(id, js, enc) NAVIGABLE_CREATE_##id,
#define NAVIGABLE_NOTICE_ENUM_PROVISION(id, js, enc) NAVIGABLE_PROVISION_##id,
#define NAVIGABLE_NOTICE_ENUM_OPEN(id, js, enc) NAVIGABLE_OPEN_##id,
#define NAVIGABLE_NOTICE_ENUM_CHILD(id, js, enc) NAVIGABLE_CHILD_##id,
enum { NAVIGABLE_CREATE_FIELDS(NAVIGABLE_NOTICE_ENUM_CREATE) NAVIGABLE_CREATE_N };
enum { NAVIGABLE_PROVISION_FIELDS(NAVIGABLE_NOTICE_ENUM_PROVISION) NAVIGABLE_PROVISION_N };
enum { NAVIGABLE_OPEN_FIELDS(NAVIGABLE_NOTICE_ENUM_OPEN) NAVIGABLE_OPEN_N };
enum { NAVIGABLE_CHILD_FIELDS(NAVIGABLE_NOTICE_ENUM_CHILD) NAVIGABLE_CHILD_N };
#undef NAVIGABLE_NOTICE_ENUM_CREATE
#undef NAVIGABLE_NOTICE_ENUM_PROVISION
#undef NAVIGABLE_NOTICE_ENUM_OPEN
#undef NAVIGABLE_NOTICE_ENUM_CHILD

/* A create field's encoding, NAVIGABLE_NOTICE_TOKEN or NAVIGABLE_NOTICE_BASE64; -1 for a position the table
   does not declare, which a caller asserts against. */
#define NAVIGABLE_NOTICE_ENCODING_CASE(id, js, enc) case NAVIGABLE_CREATE_##id: return NAVIGABLE_NOTICE_##enc;
static inline int navigable_create_encoding(int field)
{
    switch (field) {
        NAVIGABLE_CREATE_FIELDS(NAVIGABLE_NOTICE_ENCODING_CASE)
    default:
        return -1;
    }
}
#undef NAVIGABLE_NOTICE_ENCODING_CASE

#endif
