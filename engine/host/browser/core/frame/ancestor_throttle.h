/* Whether a response may be shown in a frame: CSP §6.4.2.1's frame-ancestors navigation response check, and HTML §7.7 The
   `X-Frame-Options` header's check a navigation response's adherence to it. Asked of every nested navigation's response
   before a Document is created from it, by the instance that would create it, and of a Document that a page of the
   attacker's might embed (document_embeddable_cross_origin). */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_ANCESTOR_THROTTLE_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_ANCESTOR_THROTTLE_H

#include <stdbool.h>
#include <stddef.h>

#include "core/frame/csp_directive_list.h"
#include "core/url/origin.h"

/* `self` is the origin of the response's URL, `list` its CSP list and `xfo` the `n_xfo` values of its X-Frame-Options,
   after Fetch §2.2.2's get, decode, and split (NULL for no header). `ancestors` holds the origin of each ancestor
   Document, serialized and separated by spaces, or document.h's word for none. */
bool ancestor_throttle_admits(const Origin *self, const CspList *list, char *const *xfo, size_t n_xfo,
                              const char *ancestors);

#endif
