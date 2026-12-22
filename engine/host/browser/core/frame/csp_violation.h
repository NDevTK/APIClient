/* CSP §2.4 Violations, §5.2 Obtain the blockedURI of a violation's resource, §5.4 Strip URL for use in reports
   and §5.5 Report a violation. See csp_violation.c.

   It is apart from the walk that decides (core/frame/policy_container.c), which needs a policy and a URL and no
   realm. A report reads the global object, and fires at its Document. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_CSP_VIOLATION_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_CSP_VIOLATION_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/frame/csp_directive_list.h"

/* §2.4's resource where it is not a URL. Its null value lasts only while a violation is populated and so has no
   member here. */
typedef enum {
    CSP_RESOURCE_INLINE = 0,
    CSP_RESOURCE_EVAL,
    CSP_RESOURCE_WASM_EVAL,
    CSP_RESOURCE_TRUSTED_TYPES_POLICY,
    CSP_RESOURCE_TRUSTED_TYPES_SINK,
    CSP_RESOURCE_COUNT,
} CspResourceKind;

/* Whose global object a violation is reported for, or that nothing is reported. It is built only by the two
   functions below: a zero-filled one has `stated` false, which the reports assert against, so a caller that
   never considered reporting does not pass for one that asked for none. */
typedef struct {
    JSContext *ctx;    /* the realm of §2.4.1's global. NULL only from csp_reporter_none */
    bool       stated; /* set by both constructors */
} CspReporter;

/* `ctx` may not be NULL. */
CspReporter csp_reporter(JSContext *ctx);
/* For a caller that asks for the decision alone, outside any global object: the solver's question about a
   breakout, the host's about a request, and the tests that run before a JSRuntime exists. */
CspReporter csp_reporter_none(void);

/* The report of one policy that the serialized `url` violates, whose resource that URL is: a request (§2.4.2, then
   §5.5), a form's action or a base URL. `effective_directive` is the directive asked for it. */
void csp_report_violation_for_url(CspReporter r, const CspPolicy *policy, const char *effective_directive,
                                  const char *url);

/* The report of a violation about content (§2.4.1, then §5.5): §4.2.3 and §4.4.1.

   - `effective_directive` is §6.8.2's name for the inline type, or "script-src".
   - `source` is the whole content, not the sample, which is taken here because it depends on the directive's
     'report-sample'.
   - `element` decides the event's target, and is NULL where there is none. */
void csp_report_violation_for_global(CspReporter r, const CspPolicy *policy, const char *effective_directive,
                                     CspResourceKind resource, const char *source, size_t source_len,
                                     const lxb_dom_element_t *element);

/* Trusted Types §4.2.4's report: `sink` is the sink's name, and `source` the text it was given, whose first 40
   characters the sample holds after the name. */
void csp_report_violation_for_trusted_type_sink(CspReporter r, const CspPolicy *policy, const char *sink,
                                                const char *source, size_t source_len);
/* Trusted Types §4.2.5's report of a refused policy name. */
void csp_report_violation_for_trusted_type_policy(CspReporter r, const CspPolicy *policy, const char *name,
                                                  size_t name_len);

/* How many reports have been asked for in this process. A caller that asks for a decision alone asserts that it
   does not move. */
unsigned long csp_violation_reports(void);
/* §5.5's task, declared once per agent beside SecurityPolicyViolationEvent (core/events/event.c) and released
   with it. */
void csp_violation_init(JSContext *ctx);
void csp_violation_free(JSRuntime *rt);

#endif
