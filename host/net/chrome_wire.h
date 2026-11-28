/* The followed Chrome's wire, as libcurl-impersonate options: the TLS ClientHello, the HTTP/2 preface and the
   stream priority Chrome 155 (CfT 155.0.8059.84, testing/harness.js) sends. Each value is measured against that
   Chrome with testing/wire_capture.mjs; a difference the stack cannot express is named at its option. */
#ifndef APICLIENT_HOST_NET_CHROME_WIRE_H
#define APICLIENT_HOST_NET_CHROME_WIRE_H

#include <curl/curl.h>

/* Applies the wire to `h`, a handle with no other TLS or HTTP/2 option set. CHECKs each option took. */
void chrome_wire_apply(CURL *h);

#endif
