/* Fetch §2.9 Port blocking: the table of bad ports and the algorithm that reads it. */

/* Named residual. Not covered: Chrome 159's table, which has neither 4190 nor 6679. Next diff builds: those two
   rows taken out, with the measurement cited. Absence shows as: `fetch("http://h:4190/")` rejected before it is
   sent, where Chrome connects. */
#include <stdint.h>
#include <string.h>

#include "check.h"
#include "core/fetch/port_blocking.h"

/* §2.9's table in its own order, with its "Typical service" column. The search asserts that it ascends. */
static const uint16_t k_bad_ports[] = {
    0,      /* (none)       */
    1,      /* tcpmux       */
    7,      /* echo         */
    9,      /* discard      */
    11,     /* systat       */
    13,     /* daytime      */
    15,     /* netstat      */
    17,     /* qotd         */
    19,     /* chargen      */
    20,     /* ftp-data     */
    21,     /* ftp          */
    22,     /* ssh          */
    23,     /* telnet       */
    25,     /* smtp         */
    37,     /* time         */
    42,     /* name         */
    43,     /* nicname      */
    53,     /* domain       */
    69,     /* tftp         */
    77,     /* (none)       */
    79,     /* finger       */
    87,     /* (none)       */
    95,     /* supdup       */
    101,    /* hostname     */
    102,    /* iso-tsap     */
    103,    /* gppitnp      */
    104,    /* acr-nema     */
    109,    /* pop2         */
    110,    /* pop3         */
    111,    /* sunrpc       */
    113,    /* auth         */
    115,    /* sftp         */
    117,    /* uucp-path    */
    119,    /* nntp         */
    123,    /* ntp          */
    135,    /* epmap        */
    137,    /* netbios-ns   */
    139,    /* netbios-ssn  */
    143,    /* imap         */
    161,    /* snmp         */
    179,    /* bgp          */
    389,    /* ldap         */
    427,    /* svrloc       */
    465,    /* submissions  */
    512,    /* exec         */
    513,    /* login        */
    514,    /* shell        */
    515,    /* printer      */
    526,    /* tempo        */
    530,    /* courier      */
    531,    /* chat         */
    532,    /* netnews      */
    540,    /* uucp         */
    548,    /* afp          */
    554,    /* rtsp         */
    556,    /* remotefs     */
    563,    /* nntps        */
    587,    /* submission   */
    601,    /* syslog-conn  */
    636,    /* ldaps        */
    989,    /* ftps-data    */
    990,    /* ftps         */
    993,    /* imaps        */
    995,    /* pop3s        */
    1719,   /* h323gatestat */
    1720,   /* h323hostcall */
    1723,   /* pptp         */
    2049,   /* nfs          */
    3659,   /* apple-sasl   */
    4045,   /* npp          */
    4190,   /* sieve        */
    5060,   /* sip          */
    5061,   /* sips         */
    6000,   /* x11          */
    6566,   /* sane-port    */
    6665,   /* ircu         */
    6666,   /* ircu         */
    6667,   /* ircu         */
    6668,   /* ircu         */
    6669,   /* ircu         */
    6679,   /* osaut        */
    6697,   /* ircs-u       */
    10080,  /* amanda       */
};

FetchPortVerdict fetch_block_bad_port(const UrlRecord *url)
{
    size_t i;

    DCHECK(url != NULL,
           "§2.9 was asked about no URL — step 1 is `let url be request's current URL`, and a request that has "
           "reached main fetch has one");
    DCHECK(url->scheme != NULL,
           "§2.9 was handed a URL record with no scheme — a record the basic URL parser produced always has "
           "one, so this came from a parse that FAILED and whose failure the caller read as success");
    DCHECK(url->port >= -1 && url->port <= 65535,
           "§2.9 was handed a URL record whose port is outside §4.1's range — a URL's port is null or a 16-bit "
           "unsigned integer, so this record was written by something that is not the URL parser");

    /* Only an HTTP(S) URL has bad ports. */
    if (strcmp(url->scheme, "http") && strcmp(url->scheme, "https"))
        return FETCH_PORT_ALLOWED;

    /* A linear search needs no order, so a misplaced row cannot open a port. A null port (-1) matches no row. */
    for (i = 0; i < sizeof k_bad_ports / sizeof k_bad_ports[0]; i++) {
        DCHECK(i == 0 || k_bad_ports[i] > k_bad_ports[i - 1],
               "the §2.9 bad port table is not strictly ascending — it is transcribed row by row in the "
               "standard's own order, so a duplicate or a transposition here is a mis-transcription of a "
               "normative table and the row it displaced is a port this engine would fetch");
        if (url->port == (int)k_bad_ports[i])
            return FETCH_PORT_BLOCKED;
    }
    return FETCH_PORT_ALLOWED;
}
