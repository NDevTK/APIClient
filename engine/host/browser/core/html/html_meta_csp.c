/* HTML §4.2.5.3 Pragma directives' content security policy state. See html_meta_csp.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>
#include <lexbor/dom/dom.h>
#include <lexbor/ns/ns.h>
#include <lexbor/tag/const.h>

#include "check.h"
#include "core/frame/csp_directive_list.h"
#include "core/html/html_meta_csp.h"

/* Whether the node is in a document tree, below a `head` element. */
static bool meta_in_document_head(const lxb_dom_node_t *node)
{
    const lxb_dom_node_t *n = node;
    bool head = false;

    for (; n->parent; n = n->parent)
        head |= n->parent->type == LXB_DOM_NODE_TYPE_ELEMENT && n->parent->local_name == LXB_TAG_HEAD &&
                n->parent->ns == LXB_NS_HTML;
    return head && n->type == LXB_DOM_NODE_TYPE_DOCUMENT;
}

char *html_meta_csp_policies(const lxb_dom_node_t *node)
{
    lxb_dom_element_t *meta;
    const lxb_char_t *equiv, *content;
    size_t equiv_len = 0, content_len = 0, i;
    CspList list;
    char *out = NULL;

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

    /* Step 1 returns for an element that is no child of a `head`; Chrome 159.0.8154.112 takes any descendant of one in
       the document tree. A policy in the body, where an injection puts one, does nothing. */
    if (!meta_in_document_head(node)) return NULL;

    content = lxb_dom_element_get_attribute(meta, (const lxb_char_t *)"content", 7, &content_len);
    if (!content || content_len == 0)
        return NULL;

    /* Step 3. The attribute's value has been through the HTML parser, so its character references are decoded. It is
       one policy by CSP §2.2.1, where a comma is part of a directive's value; Chrome enforces each part that commas
       delimit as a policy of its own. */
    memset(&list, 0, sizeof list);
    csp_list_parse(&list, (const char *)content, content_len, /*self_origin*/ NULL, CSP_DISPOSITION_ENFORCE);
    for (i = 0; i < list.n_policies; i++) {
        char *one;

        /* Step 4. HTML §7.1.5's CSP-derived sandboxing flags are computed from a list that no longer says which
           policy a `<meta>` delivered, so they rely on `sandbox` being gone. */
        csp_policy_remove_directive(&list.policies[i], "report-uri");
        csp_policy_remove_directive(&list.policies[i], "frame-ancestors");
        csp_policy_remove_directive(&list.policies[i], "sandbox");
        one = csp_policy_serialize(&list.policies[i]);   /* NULL when that took the last directive */
        if (!one) continue;
        if (!out) {
            out = one;
        } else {
            size_t n = strlen(out);

            out = lexbor_realloc(out, n + 1 + strlen(one) + 1);
            CHECK(out != NULL, "HTML §4.2.5.3: OOM joining a pragma's policies");
            out[n] = ',';
            strcpy(out + n + 1, one);
            free(one);
        }
    }
    csp_list_free(&list);
    return out;
}
