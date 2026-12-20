/* The test oracle for host/net_stack/src/dns/public/res_state.rs, never shipped: glibc's res_ninit on this
   process's /etc/resolv.conf, printing the fields Chromium's ConvertResStateToDnsConfig and GetNameservers
   read as one JSON line, every byte string and the scope in hex. */
#include <gnu/libc-version.h>
#include <netinet/in.h>
#include <resolv.h>
#include <stdio.h>
#include <string.h>

static void hex(const unsigned char *bytes, size_t size) {
  putchar('"');
  for (size_t i = 0; i < size; i++) printf("%02x", bytes[i]);
  putchar('"');
}

int main(int argc, char **argv) {
  if (argc == 2 && strcmp(argv[1], "--version") == 0) {
    printf("%s\n", gnu_get_libc_version());
    return 0;
  }
  struct __res_state state;
  memset(&state, 0, sizeof state);
  if (res_ninit(&state) != 0) {
    printf("null\n");
    return 0;
  }
  printf("{\"options\":%lu,\"ndots\":%u,\"retrans\":%d,\"retry\":%d,\"nameservers\":[", (unsigned long)state.options,
         state.ndots, state.retrans, state.retry);
  for (int i = 0; i < state.nscount; i++) {
    if (i) putchar(',');
    const struct sockaddr_in6 *v6 = state._u._ext.nsaddrs[i];
    if (state.nsaddr_list[i].sin_family) {
      printf("{\"v4\":");
      hex((const unsigned char *)&state.nsaddr_list[i].sin_addr, 4);
      printf(",\"port\":%d}", ntohs(state.nsaddr_list[i].sin_port));
    } else if (v6) {
      printf("{\"v6\":");
      hex(v6->sin6_addr.s6_addr, 16);
      printf(",\"port\":%d,\"scope_id\":\"%08x\"}", ntohs(v6->sin6_port), v6->sin6_scope_id);
    } else {
      printf("\"neither\"");
    }
  }
  printf("],\"dnsrch\":[");
  for (int i = 0; i < MAXDNSRCH && state.dnsrch[i]; i++) {
    if (i) putchar(',');
    hex((const unsigned char *)state.dnsrch[i], strlen(state.dnsrch[i]));
  }
  printf("]}\n");
  res_nclose(&state);
  return 0;
}
