# The network process's own Rust stack: plan and switch gates

This is the plan for replacing libcurl-impersonate in the network process with host/net_stack, and the gates
that must hold before the switch. Certificate verification, the G2 work, has its own design in
docs/net-stack-verify-design.md.

How each claim was obtained:
- **fetched**: read from bytes fetched with curl at the named revision: Chromium tag 155.0.8059.84, and
  BoringSSL b780f192ce515ed8ed358f6c0947bd7acce438b9, the `boringssl_revision` in that tag's DEPS.
- **crate**: read in the .crate source from static.crates.io.
- **capture**: read in a CI Chrome capture: CfT 155.0.8059.84 under stock policy, from the host-matrix
  measure job.

## 1. Where the code lives

`host/net_stack` (apiclient-net-stack) is pure Rust, with no FFI and no I/O of its own:
- Every component is a state machine over byte buffers. The network process drives them over the
  connection the zone hands it.
- Modules follow //net's directories, one file per Chromium or BoringSSL component, named as there.

| module | counterpart | job |
|---|---|---|
| ssl/ | BoringSSL ssl/ (handshake_client, tls13_client, tls_record, extensions, ...), net/ssl | the TLS client: ClientHello, TLS 1.2 and 1.3, record layer, key schedule, error mapping (openssl_ssl_util) |
| socket/ | net/socket (SSLClientSocketImpl, SocketBIOAdapter, StreamSocket) | the TLS socket over a transport, and its verify callback |
| pki/, cert/ | BoringSSL pki/, net/cert | verification (docs/net-stack-verify-design.md) |
| base/, url/ | net/base, url/ | net errors, IP addresses, host canonicalization, registry-controlled domains |
| http/ | net/http/http_stream_parser.cc | HTTP/1.1 over a stream |
| spdy/ | quiche HpackEncoder, net/spdy (SpdySession, SpdyStream) | HTTP/2 |
| quic/, http3/ | net/quic, quiche QpackEncoder | QUIC and HTTP/3 |

The network process links the crate. The zone links only the state types that cross the protocol (§3).

## 2. Crates (bind before build)

**Crypto primitives** are all pure Rust, from RustCrypto and dalek:
- x25519-dalek, ml-kem, p256, p384 and p521;
- aes-gcm, chacha20poly1305, aes with hmac and sha1 for the TLS 1.2 CBC suites;
- hkdf, sha2;
- rsa (public-key operations only), ml-dsa (verify only);
- brotli-decompressor, for certificate decompression;
- getrandom, as the CSPRNG.

The stack's randomness (client random, GREASE, extension permutation, key shares) is not a recipe input:
no page-observable value depends on it.

**The protocol code is a port of the code Chrome runs**, cited per site. It is not a fork of a Rust
protocol crate.

*TLS: not rustls.* Evidence (crate, capture):
- rustls lacks the TLS 1.2 CBC and static-RSA suites Chrome offers. Those are 0xc013, 0xc014, 0x009c,
  0x009d, 0x002f and 0x0035.
- It lacks False Start.
- It lacks BoringSSL's extension permutation, GREASE, ALPS, trust_anchors and server_padding.

*HPACK: ported from quiche's HpackEncoder, not h2's encoder.*
- Chrome's representation choices are `:path` without indexing, everything else incremental, and Huffman
  when shorter (capture).
- Its HEADERS frames carry PRIORITY (capture).

*QUIC: quinn-proto, forked into host/third_party/quinn-proto.* The fork adds:
- Chrome's transport parameters and their order;
- its connection-ID lengths and its Initial padding;
- a TLS session supplied by net_stack's QUIC-mode handshake.

*HTTP/3 framing and QPACK* (a port of quiche's QpackEncoder) are built in http3/.

*Verification: a port of BoringSSL pki/.* No verifier crate is forked (docs/net-stack-verify-design.md §3).

## 3. Where state lives

Host state a flow reads is part of its recipe.
- The network process keeps only live connections.
- Cross-request state lives in the zone. A Send carries the state it may use, and a Reply returns what
  the send learnt.

The zone's state:
- **TLS sessions.** SSLClientSessionCache, keyed as GetSessionCacheKey: host:port, partition and privacy
  mode. A Send carries the session to offer. A Reply returns the sessions that NewSessionTicket and TLS 1.2
  resumption made.
- **The HTTP/2 and QUIC session pools.** The zone holds the key → connection index and names the
  connection a Send may reuse, so a pool hit is a zone decision recorded with the flow.
- **Alt-Svc and broken-alternative state** (HttpServerProperties), **HSTS** (TransportSecurityState with
  the preload list), **static key pins**, and **HTTPS RR results.** These are read where the zone decides
  the send.
- **The verification time, the CRLSet version and the certificate verifier's cache**
  (docs/net-stack-verify-design.md §4).

The process opens nothing on its own: no speculative connect, no preconnect, and no AIA socket. A
QUIC/TCP race is two connects the zone decides.

## 4. Order of work

Each step is its own commits, each with its readings.
1. The ClientHello builder, compared with Chrome's capture, the permutation compared as a set.
2. The TLS client:
   - the TLS 1.3 key schedule (RFC 8448 vectors), the record layer and the TLS 1.3 handshake;
   - TLS 1.2: ECDHE AEAD, ECDHE CBC, static RSA, False Start and renegotiation.
3. Verification's core: docs/net-stack-verify-design.md §3, its steps 1 to 5 (the pki/ port, CertVerifyProc
   and the Chrome Root Store with its constraints).
4. The TLS socket over a transport: SSLClientSocketImpl's Connect, ReadIfReady and Write through
   SocketBIOAdapter, with //net's error mapping.
5. The network process's sends through that socket, over the connection the zone hands it, and HTTP/1.1
   over the stream: HttpBasicStream over HttpStreamParser, over SSLClientSocketImpl for https and the
   transport itself for http.
   - The parser's Read is made of ReadIfReady, as TCPSocket's is: a read that answered ERR_IO_PENDING is issued
     again into the same buffer on the socket's readiness, which the owner forwards with each Write's and
     upload read's completion.
   - A request body is an UploadDataStream: ElementsUploadDataStream over the bytes the zone computed, merged
     into the head's write when small, or ChunkedUploadDataStream.
   - The response head is read through HttpResponseHeaders::TryToCreate, and the parser has a fuzz target that
     runs a reply once whole and once split across reads.
   - The network process moves its sends onto this stream in the switch commit (step 9); until then it runs in
     the crate's tests and testing/native/tls_client.rs.
6. HTTP/2:
   - SETTINGS 1:65536 2:0 4:6291456 6:262144 and WINDOW_UPDATE 15663105;
   - pseudo-header order :method :authority :scheme :path;
   - PRIORITY from the request priority;
   - quiche's HPACK policy;
   - wire_native reads 0 differences.
7. Tickets and resumption as zone state (§3): the protocol gains the session fields.
8. Verification's remaining inputs, which G2 needs:
   - the platform trust anchors (docs/net-stack-platform-trust-design.md §2.4);
   - CT: the SCT parse, MultiLogCTVerifier over Chrome's log list, ChromeCTPolicyEnforcer and the
     RequireCTDelegate (verify design step 6);
   - the component CRLSet, stapled OCSP and AIA through the zone (step 7);
   - MTC (step 8).
9. **The switch commit**, once G1 to G4 hold (§5):
   - the network process runs net_stack;
   - curl-impersonate, its BoringSSL, the curl build and patch steps, `--curl-env`, the object-store pins
     and every curl-shaped residual are deleted;
   - the chrome_root_store PEM bundle goes with them;
   - the commit asserts that every WantCertificateVerify is answered by the verifier's result;
   - Linux wire readings read 0 differences against Chrome.
10. QUIC, HTTP/3 and Alt-Svc on the quinn-proto fork, with the QUIC transport parameters measured against
   Chrome.

## 5. Gates for the switch commit

Each gate must hold before curl is deleted. A logic bug in TLS verification or in the handshake state
machine is a MITM that no sandbox contains.

- **G1: BoGo.** BoringSSL's ssl/test/runner at b780f192 against the net_stack shim (testing/bogo.sh,
  testing/native/bogo_shim.rs).
  - It gives a pass/fail census with its denominator.
  - Excluded tests are listed with their reasons (server-side tests and the like) in
    testing/bogo_config.json.
  - It is run whenever the TLS path changes, and a new FAIL is a red.
- **G2: verification.** Run against Chromium's net/data and BoringSSL's pki/testdata chains, and differential
  against Chrome 155 on chains and real sites. Its criteria are in docs/net-stack-verify-design.md §5.
- **G3: crypto vectors.** Every crypto primitive the stack uses runs on Wycheproof vectors where they exist,
  and on NIST ACVP/KAT vectors for ML-KEM and ML-DSA (src/vectors.rs, testing/net_stack_vectors.sh).
- **G4: fuzzing.** A cargo-fuzz target for every parser of server bytes, in host/net_stack/fuzz.
  - The parsers: the record layer, the handshake messages, certificate DER and the pki parsers, HTTP/1.1
    heads, HTTP/2 frames, HPACK, QUIC frames and QPACK.
  - Each target has a bounded CI smoke run, longer local runs and a checked-in corpus.
  - A target lands with the parser it covers.
