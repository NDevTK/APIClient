/* The trusted zone's send: one request, as the egress decision admitted it, through libcurl-impersonate (curl over
   BoringSSL and nghttp2, configured to the followed Chrome's wire by chrome_wire.c). The zone computes every header
   for the one request, Origin, Referer and Cookie included; this file adds none, keeps no cookies and decodes no
   content coding, so what leaves is what the zone composed and what returns is what the server sent.
   Named residual. Not covered: linking into apiclient-host, which compiles the .c files directly in host/ and builds no stack.
   Next diff: engine/native_host.mjs builds libcurl-impersonate from its pinned source, and this file and
   chrome_wire.c move into host/. Its absence shows as an apiclient-host that sends nothing. */
#ifndef APICLIENT_HOST_NET_SEND_H
#define APICLIENT_HOST_NET_SEND_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct NetHeader {
    char *name;
    char *value;
} NetHeader;

/* One request. `headers` is in wire order with names as the wire spells them; `priority_weight` is the HTTP/2
   stream weight (RFC 9113 §5.3.2) Chrome derives from the request's priority, 1 to 256. */
typedef struct NetRequest {
    const char *method;
    const char *url;
    const NetHeader *headers;
    size_t nheaders;
    const uint8_t *body;
    size_t body_len;
    int priority_weight;
} NetRequest;

/* One reply, owned by the caller and released with net_reply_release: the status, the header fields in the order
   they arrived (Set-Cookie among them, for the zone's jar), and the body bytes as sent. */
typedef struct NetReply {
    long status;
    const char *protocol;          /* "h2" or "http/1.1"; static */
    NetHeader *headers;
    size_t nheaders;
    uint8_t *body;
    size_t body_len;
} NetReply;

/* The sends of one network partition (Fetch §2.8 network partition keys: here the top-level site), which own its
   connections, so no connection, session ticket or pooled stream is shared across partitions. */
typedef struct NetPartition NetPartition;

NetPartition *net_partition_create(const char *top_level_site);
void net_partition_destroy(NetPartition *p);

/* Sends `r` in `p`. Returns false with a message in `err` for a network error, which Fetch answers with a network
   error; `out` is then empty. Redirects are not followed: a 3xx is a reply, and the zone judges the next hop. */
bool net_send(NetPartition *p, const NetRequest *r, NetReply *out, char *err, size_t errlen);
void net_reply_release(NetReply *r);

/* Test endpoints only: resolve `host:port:address` in this partition (curl's CURLOPT_RESOLVE) and verify the
   endpoint against the one certificate in `ca_pem` instead of the system's roots. The product never calls it. */
void net_partition_endpoint_for_test(NetPartition *p, const char *host_port_address, const char *ca_pem);

#endif
