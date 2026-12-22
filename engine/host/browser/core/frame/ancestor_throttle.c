/* See ancestor_throttle.h. A framing refusal is of the response and never of the request, so the server has answered. */
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/dom/document.h"   /* DOCUMENT_ANCESTOR_ORIGINS_SERIALIZED_NONE */
#include "core/frame/ancestor_throttle.h"
#include "core/frame/csp_directive_list.h"
#include "core/frame/csp_source_list.h"
#include "core/url/origin.h"

/* CSP §6.4.2.1 step 2 over one policy: every ancestor's origin, as a URL, matches the directive's list. An opaque one has no
   URL, so it matches nothing. */
static bool at_directive_admits(const CspDirective *directive, const Origin *self, const char *ancestors)
{
    const char *p = ancestors;

    while (*p) {
        size_t n = strcspn(p, " ");
        UrlRecord at;
        bool matches;

        url_record_init(&at);
        matches = url_parse(&at, p, n, NULL) && csp_source_list_match_url(directive, &at, self, 0) == CSP_MATCHES;
        url_record_free(&at);
        if (!matches) return false;
        p += n;
        while (*p == ' ') p++;
    }
    return true;
}

static bool at_same_origin_with_all(const char *self, const char *ancestors)
{
    const char *p = ancestors;

    while (*p) {
        size_t n = strcspn(p, " ");

        if (strlen(self) != n || strncmp(self, p, n) != 0) return false;
        p += n;
        while (*p == ' ') p++;
    }
    return true;
}

/* HTML §7.7's steps 3 to 11. */
static bool at_x_frame_options_admit(char *const *xfo, size_t n_xfo, const char *self, const char *ancestors)
{
    bool deny = false, allowall = false, sameorigin = false;
    size_t i, j, distinct = 0;

    if (!xfo) return true;                                                      /* step 3 */
    for (i = 0; i < n_xfo; i++) {                                               /* steps 4-5: a set, lowercase */
        for (j = 0; j < i && strcasecmp(xfo[j], xfo[i]) != 0; j++) {}
        if (j < i) continue;
        distinct++;
        deny |= !strcasecmp(xfo[i], "deny");
        allowall |= !strcasecmp(xfo[i], "allowall");
        sameorigin |= !strcasecmp(xfo[i], "sameorigin");
    }
    if (distinct > 1) return !(deny || allowall || sameorigin);                 /* steps 6-7 */
    if (deny) return false;                                                     /* step 8 */
    return !sameorigin || at_same_origin_with_all(self, ancestors);             /* steps 9-10 */
}

bool ancestor_throttle_admits(const Origin *self, const CspList *list, char *const *xfo, size_t n_xfo,
                              const char *ancestors)
{
    bool stated = false;

    DCHECK(self != NULL && list != NULL && ancestors != NULL && *ancestors,
           "a response's framing was judged without its origin, its policies or the ancestors");
    DCHECK((xfo == NULL) == (n_xfo == 0), "X-Frame-Options was stated with a count that disagrees with its values");
    if (!strcmp(ancestors, DOCUMENT_ANCESTOR_ORIGINS_SERIALIZED_NONE)) return true;   /* not in a frame */
    for (size_t i = 0; i < list->n_policies; i++) {
        const CspDirective *d;

        if (!csp_policy_is_enforced(&list->policies[i])) continue;
        if ((d = csp_policy_directive(&list->policies[i], "frame-ancestors")) == NULL) continue;
        stated = true;
        if (!at_directive_admits(d, self, ancestors)) return false;
    }
    /* HTML §7.7 step 2: a policy that states frame-ancestors decides alone. */
    return stated || at_x_frame_options_admit(xfo, n_xfo, origin_serialized(self), ancestors);
}
