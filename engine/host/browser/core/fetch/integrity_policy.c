/* Subresource Integrity §3.8 Integrity-Policy and §3.8.2. See integrity_policy.h. */
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/fetch/integrity_policy.h"
#include "core/fetch/structured_fields.h"
#include "core/fetch/subresource_integrity.h"
#include "core/realm.h"
#include "core/url/url.h"

IntegrityPolicy integrity_policy_new(void)
{
    IntegrityPolicy p;

    memset(&p, 0, sizeof p);
    return p;
}

bool integrity_policy_is_empty(const IntegrityPolicy *p)
{
    DCHECK(p != NULL, "§3.8.2's empty-integrity-policy test was asked about no policy — every policy container "
                      "has one (a new integrity policy when no header stated it), so a NULL here is a "
                      "container built somewhere that does not go through policy_container_new");
    return !p->sources_inline && !p->blocks_script && !p->blocks_style;
}

/* §3.8's question whether a member's value contains a token. A value written as a bare item
   (`blocked-destinations=script`) is no inner list, and contains none. */
static bool member_contains_token(const SfMember *m, const char *want)
{
    int i;

    if (!m->inner_list) return false;
    for (i = 0; i < m->n_items; i++) {
        const SfBareItem *b = &m->items[i].item;
        if (b->kind == SF_TOKEN && b->text && !strcmp(b->text, want)) return true;
    }
    return false;
}

static const SfMember *dict_get(const SfDictionary *d, const char *key)
{
    int i;

    for (i = 0; i < d->n_members; i++)
        if (d->members[i].key && !strcmp(d->members[i].key, key)) return &d->members[i].value;
    return NULL;
}

IntegrityPolicy integrity_policy_parse(const char *text, size_t len)
{
    IntegrityPolicy p = integrity_policy_new();
    SfDictionary d;
    const SfMember *m;

    /* No such header. */
    if (!text || !len) return p;

    /* Step 2. A value that does not parse is a server's input, and leaves the new policy. */
    if (!sf_parse_dictionary(text, len, &d)) return p;

    /* Step 3. A header with no `sources` has the source "inline". */
    m = dict_get(&d, "sources");
    if (!m || member_contains_token(m, "inline")) p.sources_inline = true;

    /* Step 4. Any other token is no destination. */
    m = dict_get(&d, "blocked-destinations");
    if (m) {
        if (member_contains_token(m, "script")) p.blocks_script = true;
        if (member_contains_token(m, "style"))  p.blocks_style  = true;
    }
    sf_dictionary_free(&d);
    return p;
}

/* §3.8.2 steps 4 to 15, for a request that step 3 did not allow. */
static IntegrityPolicyVerdict integrity_policy_after_step3(JSContext *ctx, const IntegrityPolicy *policy,
                                                           const UrlRecord *url, const char *destination)
{
    if (url && url->scheme && url_scheme_is_local(url->scheme)) return INTEGRITY_POLICY_ALLOWED;

    /* Steps 5 to 7, with the report-only policy taken as empty (integrity_policy.h's residual). */
    if (integrity_policy_is_empty(policy)) return INTEGRITY_POLICY_ALLOWED;

    /* Steps 8 and 9. A worklet's is the one global that is neither a Window's nor a worker's. */
    if (realm_global_is_worklet(ctx)) return INTEGRITY_POLICY_ALLOWED;

    /* Steps 10 to 13, for the enforced policy. */
    if (policy->sources_inline &&
        ((policy->blocks_script && !strcmp(destination, "script")) ||
         (policy->blocks_style  && !strcmp(destination, "style"))))
        return INTEGRITY_POLICY_BLOCKED;
    return INTEGRITY_POLICY_ALLOWED;
}

IntegrityPolicyVerdict integrity_policy_should_block_request(JSContext *ctx, const IntegrityPolicy *policy,
                                                            const UrlRecord *url, const char *destination,
                                                            const char *integrity, size_t integrity_len,
                                                            bool integrity_unknown, FetchMode mode)
{
    SriMetadataParse it;
    SriHashExpression e;
    bool parsed_metadata_non_empty, mode_admits;
    IntegrityPolicyVerdict verdict;

    DCHECK(policy != NULL,
           "§3.8.2 was asked about a request whose policy container states no integrity policy — every "
           "container has one (core/frame/policy_container.h), so a NULL is a container that did not come "
           "through policy_container_new rather than a document whose response carried no header");
    DCHECK(destination != NULL,
           "§3.8.2 was asked about a request stating no DESTINATION — Fetch §2.2.5 \"Requests\" gives every "
           "request one and step 12 tests this policy's blocked destinations for membership of it, so a "
           "request without one would be compared against a pointer nobody wrote");
    DCHECK(integrity != NULL,
           "§3.8.2 was asked about a request whose integrity metadata is a NULL rather than the EMPTY STRING "
           "— Fetch §2.2.5 makes the empty string that field's initial value, which step 2's parse reads as "
           "the empty set, so a NULL is a producer that dropped the field and not a request without one");
    DCHECK(mode != FETCH_MODE_UNPLACED,
           "§3.8.2 step 3 was asked of a request stating NO MODE — Fetch §2.2.5 \"Requests\" gives every "
           "request one, and this step's early-allow arm is a conjunction with it, so an unstated mode does "
           "not fail open here: it silently REFUSES a request carrying integrity metadata that a browser "
           "loads. State the mode the algorithm creating this request names (HTML §2.5.1's create a "
           "potential-CORS request answers it from the element's `crossorigin` state — "
           "core/html/cors_settings_attribute.h)");

    /* Steps 2 and 3, which read only whether the metadata parses to the empty set. */
    mode_admits = mode == FETCH_MODE_CORS || mode == FETCH_MODE_SAME_ORIGIN;
    if (!integrity_unknown) {
        sri_parse_metadata(&it, integrity, integrity_len);
        parsed_metadata_non_empty = sri_parse_metadata_next(&it, &e);
        if (parsed_metadata_non_empty && mode_admits) return INTEGRITY_POLICY_ALLOWED;
        return integrity_policy_after_step3(ctx, policy, url, destination);
    }
    /* Over unknown metadata step 3 allows in one arm and goes on in the other, so the verdict is decided when
       steps 4 to 15 allow as well. */
    verdict = integrity_policy_after_step3(ctx, policy, url, destination);
    if (mode_admits && verdict == INTEGRITY_POLICY_BLOCKED)
        DFAIL("SRI §3.8.2 step 3 was asked whether unknown integrity metadata parses to the empty set, and its "
              "two arms differ: the non-empty arm is Allowed and steps 4-15 block. Build the fork over step "
              "3's two completions at the request's creating algorithm, which holds the unknown");
    return verdict;
}
