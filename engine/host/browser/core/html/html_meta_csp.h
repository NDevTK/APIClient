/* HTML §4.2.5.3 Pragma directives, the content security policy state (`http-equiv="content-security-policy"`),
   steps 1 to 4. See html_meta_csp.c. Step 5, enforcing the policy, is the caller's: core/dom/document.c's
   document_meta_csp_process, which knows the Document whose CSP list it appends to. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_META_CSP_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_META_CSP_H

#include <lexbor/dom/dom.h>

/* The policies that a node delivers, as a serialized list (CSP §2.2), which the caller frees. NULL for a node that
   delivers none: any node that is not a `<meta>` in this state is a valid argument. */
char *html_meta_csp_policies(const lxb_dom_node_t *node);

#endif
