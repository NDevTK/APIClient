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
- **local capture**: read in a capture of CfT 155.0.8059.84 on the development box, whose managed policies
  set nothing HTTP/2 framing reads; the command is stated with the reading.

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
| quiche/http2/ | quiche/http2 core, decoder and hpack at the DEPS revision | HTTP/2 framing and HPACK, the tree mirroring quiche's |
| spdy/ | net/spdy (BufferedSpdyFramer, SpdySession, SpdyStream, SpdyHttpStream) | HTTP/2 sessions and streams |
| quic/, http3/ | net/quic, quiche QpackEncoder | QUIC and HTTP/3 |

The network process links the crate. The zone links only the state types that cross the protocol (§3).

## 2. Dependencies: the project's own code, a library only as it is

The stack is the project's own code, ported from the sources Chrome 155 links. Under CLAUDE.md (e6b2f4b71):
- a library is used only as it is, and only where that has no downside, with the reason stated where it is used;
- a library that would need a fork or customizing to fit a rule here is written as our own code;
- a common task is no reason for a dependency;
- a cryptographic primitive keeps its crate only where doing better in our own code is hard. Better means
  constant time where a secret is involved, BoringSSL's results on its test vectors, and no loss of speed against
  the crate. The crypto rows below are judged one primitive at a time on that test.

Each crate host/net_stack depends on today, beside what Chrome links in its place:

| crate | Chrome's counterpart | disposition |
|---|---|---|
| getrandom | BoringSSL RAND_bytes over the OS source (getrandom(2) on Linux, ProcessPrng on Windows, getentropy on macOS) | stays: used as it is, with no downside. It reaches the OS's own entropy API, which no port can replace. |
| yoke | none: C++ lets ParsedCertificate's der::Input spans point into its own CRYPTO_BUFFER | stays: used as it is, with no downside. Without it, ParsedCertificate's self-reference needs hand-written unsafe, offset spans unlike der::Input, or copies of bytes Chrome does not copy. |
| x25519-dalek, subtle | BoringSSL crypto/curve25519 (X25519 over fiat-crypto's curve25519_64 field, with fiat_curve25519_adx_mul.S and _square.S on x86_64), crypto/internal.h's constant-time helpers | goes, on a measurement: port. The field arithmetic is fiat-crypto's verified straight-line output, constant time by construction, and fiat-crypto emits the same arithmetic as safe Rust. The two ADX routines are not ported: inline assembly is unsafe code in the host, against its memory-safety rule. The port is measured against the crate's ladder, which runs on curve25519-dalek's serial 51-bit field (montgomery.rs, field.rs). If safe Rust cannot match it, x25519 stays with its crate, and that measurement is recorded here. |
| ml-kem | BoringSSL crypto/fipsmodule/mlkem/mlkem.cc.inc | goes: port. It is portable scalar C with no assembly in the directory, so a port runs the same algorithm at the same speed and checks against its keygen, encap and decap vector files (crypto/mlkem/mlkem768_*_tests.txt). Its constant-time discipline is crypto/internal.h's constant_time_* masks and value barriers. Their port must be safe Rust, since inline assembly is unsafe code in the host, so the port is checked for secret-dependent branches in its compiled output. |
| ml-dsa | BoringSSL crypto/fipsmodule/mldsa/mldsa.cc.inc | goes: port. The stack only verifies, which reads public data alone, and the code is portable C with no assembly in the directory. |
| rsa | BoringSSL crypto/fipsmodule/rsa (RSA_verify, PKCS#1 v1.5 and PSS padding) over bn Montgomery exponentiation | goes: port. Verification takes only public inputs, so constant time is not at stake, and a public exponent of 65537 costs 17 modular multiplications. The port gives BoringSSL's own key checks (rsa_check_public_key) and padding checks, where the crate computes over constant-time crypto-bigint. |
| hkdf, hmac | BoringSSL crypto/fipsmodule/hkdf, hmac | goes: port. Each is a few dozen lines of portable C over the hash, so its speed and constant-time behaviour are the hash's, and RFC 5869 and Wycheproof vectors check it. |
| sha2, sha1 | BoringSSL crypto/fipsmodule/sha, with sha512-x86_64.pl (SHA-NI for SHA-256; SSSE3 and AVX for SHA-512, its AVX2 path switched off with `$avx = 1`), sha1-x86_64.pl and the ARMv8 files | goes: port. Hashing has no secret-dependent branch or index, so constant time is structural. Each hardware path is a fixed instruction sequence that core::arch intrinsics express one for one, which is what the crate's x86_sha.rs, x86_avx2.rs and aarch64_sha2.rs already do. |
| aes, aes-gcm | BoringSSL crypto/fipsmodule/aes: aesni-x86_64.pl, vpaes-*.pl, and the stitched AES+GHASH assembly aesni-gcm-x86_64.pl, aes-gcm-avx2-x86_64.pl, aes-gcm-avx512-x86_64.pl and aesv8-gcm-armv8.pl | stays: hard. AES is constant time only on hardware AES or bitsliced software, and BoringSSL's speed is vectorised perlasm. The crate already has AES-NI, VAES-256, VAES-512, ARMv8 and fixsliced backends, and CLMUL/PMULL GHASH through polyval. Matching it means porting that assembly. |
| chacha20poly1305 | BoringSSL crypto/chacha (chacha-x86_64.pl, SSSE3/AVX2/AVX-512), crypto/poly1305 (poly1305_vec.cc), crypto/cipher/asm/chacha20_poly1305_x86_64.pl | stays: hard. The speed is vectorised: the crate has SSE2, AVX2, AVX-512 and NEON ChaCha20 backends and an AVX2 Poly1305. Matching BoringSSL means porting its stitched assembly. |
| p256, ecdsa, elliptic-curve | BoringSSL crypto/fipsmodule/ec: p256-nistz (p256-x86_64-asm.pl, p256-armv8-asm.pl) on x86_64 and aarch64, p256.cc.inc (fiat-crypto) elsewhere; ecdsa | stays: hard. P-256 computes ECDH with a secret scalar (a key share after HelloRetryRequest, TLS 1.2 ECDHE), so it must be constant time. Chrome's x86_64 and aarch64 speed is the nistz assembly, with its constant-time table selection. A port of the portable fiat path alone has nothing showing it beats the crate, so doing better means porting that assembly. |
| p384, p521 | BoringSSL crypto/fipsmodule/ec: EC_GFp_mont_method over BIGNUM Montgomery multiplication (bn/asm x86_64-mont.pl, armv8-mont.pl) | stays: hard. BoringSSL's speed for these curves is the Montgomery assembly. The crates use fixed-size fiat-crypto fields (arithmetic/field.rs), so a port without that assembly would be slower and one with it is an assembly port. P-384 also computes ECDH with a secret scalar (src/ssl/key_share.rs), which the crate's fiat field keeps constant time. |
| rand_core | none: the trait getrandom and the curve crates share | stays with the curve crates |
| brotli-decompressor | third_party/brotli's decoder | goes: port. It is a parser of server bytes and a common task. |
| idna, icu_normalizer, icu_properties | url_idna_icu.cc over third_party/icu's UTS 46 and normalization data | goes: port of ICU's uts46 and its data. Matching Chrome already needs customizing: the ICU4X data is pinned to Chrome's Unicode version, and url_idna.rs re-applies ICU's Punycode length limits around the mapper. |
| url | url/ (GURL, url_canon) | goes: url/ is already partly ported here, and GURL's canonicalization is the one Chrome sends |
| base64 | base/base64 | goes: a common task |
| serde_json (tests only) | base/json/json_reader | goes: a common task |

A crate leaves in the commit whose port replaces it. Until then each is in the tree, not a decision for the
next component.

The stack's randomness (client random, GREASE, extension permutation, key shares) is not a recipe input:
no page-observable value depends on it.

**The protocol code is a port of the code Chrome runs**, cited per site.

*TLS: not rustls.* Evidence (crate, capture):
- rustls lacks the TLS 1.2 CBC and static-RSA suites Chrome offers. Those are 0xc013, 0xc014, 0x009c,
  0x009d, 0x002f and 0x0035.
- It lacks False Start.
- It lacks BoringSSL's extension permutation, GREASE, ALPS, trust_anchors and server_padding.

*HTTP/2: quiche's http2 and net/spdy, not h2.* The measured differences are in step 6 of §4.

*QUIC and HTTP/3: quiche's QUIC and net/quic, not quinn-proto.*
- The port covers quiche/quic/core at the DEPS revision 0b2bc13f: the connection, framer, streams,
  congestion control, crypto streams, and http/ and qpack/.
- Above it sit net/quic's QuicChromiumClientSession, QuicSessionPool and QuicHttpStream.
- The QUIC-mode TLS handshake is net_stack's own ssl/.
- The transport parameters, their order, the connection-ID lengths and the Initial padding are then the ones
  Chrome sends, because the code that sends them is ported. They are measured against Chrome like every other
  wire fact.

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
6. HTTP/2, a port of what Chrome 155 links: quiche's http2 core, decoder and HPACK at
   0b2bc13f4fdad122a0ffc163b182a9b0f9cfdfbd (DEPS), under net/spdy's BufferedSpdyFramer and SpdySession.
   - Why a port. Chrome's split is quiche for framing and HPACK, and net/spdy for the session: flow control,
     the write queue, priorities, pings and GOAWAY. hyperium h2 does both jobs in one crate. Against Chrome
     (table below), h2 0.4.12 would need its own versions of several parts replaced: the pseudo-header order,
     PRIORITY emission, the HPACK Huffman and indexing policy, the write scheduler (proto/streams/prioritize.rs),
     the window-update rule and the DATA chunk size. Those parts are SpdySession's job, so a fork of h2 would be
     a port with extra steps. Since e78f24b8d, CLAUDE.md also adds no external dependency where a port can meet
     the requirement.
   - Size, non-blank non-comment C++ lines of the fetched, blob-checked sources:
     - the quiche files net/spdy reaches through includes: 111 files, 12,758 lines (core 5,094, decoder 2,640,
       hpack 5,024);
     - net/spdy's session layer: 6,341 lines (SpdySession, SpdyStream, SpdyHttpStream, BufferedSpdyFramer,
       spdy_http_utils, Http2PriorityDependencies, the read and write queues, SpdyBuffer, HeaderCoalescer).
   - Members, in order. Each lands with its quiche or net unittests, case for case:
     1. core/http2_constants and http2_structures, decoder/decode_buffer and decode_http2_structures, with the
        test tools they need (Http2Random, Http2FrameBuilder, Randomize).
     2. The frame decoder: decode_status, Http2StructureDecoder, FrameDecoderState, the payload decoders and
        Http2FrameDecoder, with a fuzz target over frames (gate G4).
     3. The HPACK decoder through HpackDecoder (varint, Huffman, string and entry decoders, the block
        decoder, the whole-entry buffer, the decoder state and tables), plus the varint encoder, HpackEntry
        and the static table, with a fuzz target over header blocks.
     4. The HPACK encoder: the Huffman encoder, HpackOutputStream, HpackHeaderTable, quiche/common's
        HttpHeaderBlock (hpack_encoder.h includes it and the encoder's API takes it) and HpackEncoder.
     5. HpackDecoderAdapter and the headers-handler interface of quiche/http2/core
        (SpdyHeadersHandlerInterface, NoOpHeadersHandler, RecordingHeadersHandler), with
        hpack_round_trip_test. The adapter's test and the round-trip test include the encoder, so both are
        ported after member 4, whole.
     6. spdy_protocol, SpdyFrameBuilder, SpdyFramer, Http2DecoderAdapter and the ALTSVC wire format.
     7. net/spdy: BufferedSpdyFramer, HeaderCoalescer, SpdyBuffer, SpdyWriteQueue, SpdyReadQueue,
        Http2PriorityDependencies and spdy_http_utils.
     8. SpdySession, SpdyStream and SpdyHttpStream. The session pool's key → connection index stays in the
        zone (§3).
     - wire_capture's comparison gains the request-body, DATA-size and WINDOW_UPDATE rows below.
     - wire_native over testing/h2_flow_site.mjs reads 0 differences.
   - The wire tests. These rows are measured from a local capture, one run, with this command:
     `node testing/wire_capture.mjs --chrome /opt/chrome-for-testing-155.0.8059.84/chrome <out> 18471
     --site testing/h2_flow_site.mjs`
     The h2 column comes from a scratch h2 0.4.12 client (rustls 0.23.49) sending the same requests, set to
     Chrome's SETTINGS and connection window.

     | fact | Chrome 155 | h2 0.4.12 configured | source of Chrome's behaviour |
     |---|---|---|---|
     | preamble | SETTINGS 1:65536 2:0 4:6291456 6:262144, then WINDOW_UPDATE 0 +15663105, before the first HEADERS | the same (by default: empty SETTINGS, no WINDOW_UPDATE) | SpdySession::SendInitialData |
     | pseudo-header order | :method :authority :scheme :path | :method :scheme :authority :path | spdy_http_utils CreateSpdyHeadersFromHttpRequest |
     | HEADERS flags | END_HEADERS\|PRIORITY, plus END_STREAM without a body (37, 36) | no PRIORITY (5, 4) | SpdySession::CreateHeaders |
     | priority | exclusive; parent is the newest open stream of the same or higher priority; weights 256, 220, 147 | none | Http2PriorityDependencies, Spdy3PriorityToHttp2Weight |
     | HPACK | full static match indexed; pseudo-headers other than :authority without indexing; else incremental; Huffman only when shorter | the same indexing on these fields; Huffman always (4 of Chrome's first request's fields differ) | HpackEncoder DefaultPolicy, EmitString |
     | request body | HEADERS without END_STREAM, then DATA of at most 16375 bytes; a frame cut by the window (35) is followed by the rest of its buffer (16340) | DATA of 16384 | kMaxSpdyFrameChunkSize, SpdyHttpStream::kRequestBodyBufferSize |
     | two bodies at once | the high-priority one's HEADERS first though issued second, and most of its DATA ahead | issue order, round-robin DATA | SpdyWriteQueue by priority |
     | stream WINDOW_UPDATE | +3.146–3.153 MB each, once consumed-but-unacked bytes exceed half of 6291456 | +2.1–3.9 MB | SpdyStream::IncreaseRecvWindowSize |
     | connection WINDOW_UPDATE | +7.864–7.869 MB, past half of 15728640 | +4.7–6.4 MB | SpdySession::IncreaseRecvWindowSize |

   - Not reached by these captures:
     - the 5-second rule that sends a smaller WINDOW_UPDATE to a slow reader (kDefaultTimeToBufferSmallWindowUpdates);
     - PRIORITY frames on a priority change;
     - ping-based connection checks;
     - cookie crumbling;
     - SETTINGS GREASE (off by default);
     - GOAWAY and RST_STREAM codes on malformed server frames. Those rows come from the ported unittests and a
       differential fuzz of the decoder.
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
10. QUIC, HTTP/3 and Alt-Svc, a port of quiche/quic at 0b2bc13f under net/quic's session, pool and
   stream, with the QUIC transport parameters measured against Chrome.
11. The crates §2 marks "goes", each replaced by its port in its own commit, with the corpus that checks it:
   Wycheproof and ACVP for the crypto (G3), the url and IDNA unittests for url/.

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
