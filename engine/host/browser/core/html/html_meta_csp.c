/* HTML §4.2.5.3 Pragma directives' content security policy state. See html_meta_csp.h. */

/* Named residual. Not covered: which `<meta>` Chrome 159 reads, and when. It takes any descendant of a `head`
   element, where step 1 asks for a child, and reads the pragma again when `content` or `http-equiv` changes on
   an inserted element. Next diff builds: the ancestor test in place of step 1's, and this called from the
   attribute change steps. Absence shows as: a policy that a script completes with `meta.content = "script-src
   'none'"` after the insertion is not enforced, so a finding is stated that Chrome blocks. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/ns/ns.h>
#include <lexbor/tag/const.h>

#include "check.h"
#include "core/frame/csp_directive_list.h"
#include "core/html/html_meta_csp.h"

char *html_meta_csp_policy(const lxb_dom_node_t *node)
{
    lxb_dom_element_t *meta;
    const lxb_char_t *equiv, *content;
    size_t equiv_len = 0, content_len = 0;
    CspPolicy policy;
    char *serialized;

    DCHECK(node != NULL,
           "§4.2.5.3's content security policy state was asked of no node — the pragma is selected off an "
           "element's own `http-equiv`, so every caller is standing at a node when it asks and an absent one "
           "is a walk that reached past its own tree");
    /* An SVG or MathML element named `meta` is in no state. */
    if (node->type != LXB_DOM_NODE_TYPE_ELEMENT || node->local_name != LXB_TAG_META || node->ns != LXB_NS_HTML)
        return NULL;
    meta = lxb_dom_interface_element((lxb_dom_node_t *)node);
    equiv = lxb_dom_element_get_attribute(meta, (const lxb_char_t *)"http-equiv", 10, &equiv_len);
    if (!equiv || equiv_len != 23 || strncasecmp((const char *)equiv, "content-security-policy", 23) != 0)
        return NULL;

    /* Step 1. A policy in the body, where an injection puts one, does nothing in a browser either. */
    if (!node->parent || node->parent->type != LXB_DOM_NODE_TYPE_ELEMENT ||
        node->parent->local_name != LXB_TAG_HEAD || node->parent->ns != LXB_NS_HTML)
        return NULL;

    content = lxb_dom_element_get_attribute(meta, (const lxb_char_t *)"content", 7, &content_len);
    if (!content || content_len == 0)
        return NULL;

    /* Step 3. The attribute's value has been through the HTML parser, so its character references are decoded. */
    memset(&policy, 0, sizeof policy);
    csp_policy_parse(&policy, (const char *)content, content_len, CSP_DISPOSITION_ENFORCE);

    /* Step 4. HTML §7.1.5's CSP-derived sandboxing flags are computed from a list that no longer says which
       policy a `<meta>` delivered, so they rely on `sandbox` being gone. */
    csp_policy_remove_directive(&policy, "report-uri");
    csp_policy_remove_directive(&policy, "frame-ancestors");
    csp_policy_remove_directive(&policy, "sandbox");

    /* NULL when step 4 took the last directive. */
    serialized = csp_policy_serialize(&policy);
    csp_policy_free(&policy);
    DCHECK(serialized == NULL || *serialized != 0,
           "§4.2.5.3 produced an EMPTY policy string — a policy with no directives serializes as NULL, so an "
           "empty string here is a serialization that measured a directive and wrote none, and a caller "
           "joining it into a CSP list would emit a stray delimiter");
    return serialized;
}
