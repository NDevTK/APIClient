# The network process's own Rust stack: plan and switch gates

This is the plan of host/net_stack, the network process's own stack, which replaced libcurl-impersonate in the
switch commit (step 9), and the gates the switch was to meet. Certificate verification, the G2 work, has its own design in
docs/net-stack-verify-design.md.

How each claim was obtained:
- **fetched**: read from bytes fetched with curl at the named revision: Chromium tag 155.0.8059.84, and
  BoringSSL b780f192ce515ed8ed358f6c0947bd7acce438b9, the `boringssl_revision` in that tag's DEPS. The port
  follows `tools/followed_chromium.json`, and each file's header names its tag.
- **crate**: read in the .crate source from static.crates.io.
- **capture**: read in a CI Chrome capture: CfT 155.0.8059.84 under stock policy, from the host-matrix
  measure job.
- **local capture**: read in a capture of CfT 155.0.8059.84 on the development box, whose managed policies
  set nothing HTTP/2 framing reads; the command is stated with the reading.

## 1. Where the code lives

`host/net_stack` (apiclient-net-stack) is pure Rust, and holds what Chromium keeps in //net and //base:
- Every protocol component is a state machine over byte buffers. The network process drives them over the
  connection the zone hands it.
- Its only OS calls are base/message_loop's IO pump, one per OS as Chrome's (MessagePumpEpoll on Linux,
  MessagePumpKqueue on macOS, MessagePumpForIO on Windows, with base/win's ObjectWatcher), and
  socket/'s TCP client socket over a connection the zone connected and handed over. It opens no socket and
  resolves no name.
- Modules follow //net's directories, one file per Chromium or BoringSSL component, named as there.
- host/net_process is the process around it: its main, the broker that asks the zone for connections, the
  request checks, and the loader (url_loader.rs), as Chrome's network service is the process around //net and
  its URLLoader turns a mojom request into a URLRequest. The loader alone reads the zone's protocol types; the
  transport pool states what the zone keeps as PoolNotice, and the protocol re-exports the pool's connect types
  (ConnectCause, Handed, Tls, NoConnection).

| module | counterpart | job |
|---|---|---|
| ssl/ | BoringSSL ssl/ (handshake_client, tls13_client, tls_record, extensions, ...), net/ssl | the TLS client: ClientHello, TLS 1.2 and 1.3, record layer, key schedule, error mapping (openssl_ssl_util) |
| socket/ | net/socket (TCPClientSocket, SSLClientSocketImpl, SocketBIOAdapter, StreamSocket) | the TCP socket over a handed connection, the TLS socket over a transport, and its verify callback |
| pki/, cert/ | BoringSSL pki/, net/cert | verification (docs/net-stack-verify-design.md) |
| base/ | net/base, base/ (message_loop, task runner, time, weak_ptr), url/scheme_host_port | net errors and MapSystemError, IP addresses, the tuple of a URL's scheme, host and port (addresses and hosts are read by `url/` at the top of the repository, as the zone reads them), registry-controlled domains, the IO pump |
| http/ | net/http/http_stream_parser.cc | HTTP/1.1 over a stream |
| quiche/http2/ | quiche/http2 core, decoder and hpack at the DEPS revision | HTTP/2 framing and HPACK, the tree mirroring quiche's |
| spdy/ | net/spdy (BufferedSpdyFramer, SpdySession, SpdyStream, SpdyHttpStream) | HTTP/2 sessions and streams |
| quiche/quic/ | quiche/quic core, crypto, frames, congestion_control, http and qpack at the DEPS revision | QUIC transport and HTTP/3, the tree mirroring quiche's |
| quic/ | net/quic (QuicChromiumClientSession, QuicSessionPool, QuicHttpStream) | QUIC sessions, the pool and the HTTP stream |
| brotli/ | third_party/brotli's c/dec and c/common, google/brotli cfa184a9 as README.chromium records | the RFC 7932 decoder, streaming: RFC 8879 CompressedCertificate, and Content-Encoding br and dcb once net/filter is ported |

The network process links the crate. The zone links only the state types that cross the protocol (§3).

## 2. Dependencies: the project's own code, and no new library

The stack is the project's own code, ported from the sources the followed Chrome links. Under CLAUDE.md:
- no new library is taken on; an OS's own system calls and interfaces, and declarations of them, are the platform;
- behaviour a page or a peer can observe is never left to a library, the C library included;
- a crate already here stays only where the table below says why our own would be worse, and may otherwise serve
  only as a test's oracle;
- a cryptographic primitive keeps its crate only where doing better in our own code is hard. Better means
  constant time where a secret is involved, BoringSSL's results on its test vectors, and no loss of speed against
  the crate. The crypto rows below are judged one primitive at a time on that test.

Each crate host/net_stack depends on today, beside what Chrome links in its place:

| crate | Chrome's counterpart | disposition |
|---|---|---|
| getrandom | BoringSSL RAND_bytes over the OS source (getrandom(2) on Linux, ProcessPrng on Windows, getentropy on macOS) | stays: used as it is, with no downside. It reaches the OS's own entropy API, which no port can replace. |
| yoke | none: C++ lets ParsedCertificate's der::Input spans point into its own CRYPTO_BUFFER | stays: used as it is, with no downside. Without it, ParsedCertificate's self-reference needs hand-written unsafe, offset spans unlike der::Input, or copies of bytes Chrome does not copy. |
| x25519-dalek, subtle | BoringSSL crypto/curve25519 (X25519 over fiat-crypto's curve25519_64 field, with fiat_curve25519_adx_mul.S and _square.S on x86_64), crypto/internal.h's constant-time helpers | goes: port. The field arithmetic is fiat-crypto's verified straight-line output, constant time by construction, and fiat-crypto emits the same arithmetic as safe Rust. The two ADX routines are not ported: inline assembly is unsafe code in the host, against its memory-safety rule. The decision rests on a measurement against the crate, whose ladder runs on curve25519-dalek's serial 51-bit field (montgomery.rs, field.rs): on x86_64 the port's ladder takes no more CPU time than the crate's, and its public value, computed on the Edwards curve with BoringSSL's precomputed base-point table, takes no more than the crate's with its precomputed-tables feature on. net_stack built the crate with default features off, which multiplies the base point as a variable point and takes more. subtle's ct_eq is replaced by CRYPTO_memcmp and CBS_mem_equal; subtle stays in the lock as a dependency of the RustCrypto crates that remain (crypto-bigint, elliptic-curve and others). |
| sha2, sha1 | BoringSSL crypto/fipsmodule/sha (sha1.cc.inc, sha256.cc.inc, sha512.cc.inc, and internal.h's dispatch) with its perlasm. sha512-x86_64.pl, built with `$avx = 1;` and `$shaext = 1;`, gives SHA-256 the SHA extensions path, AVX (Intel CPUs only) and SSSE3, and gives SHA-512 AVX (Intel only): its SSSE3 code is under `if ($SZ==4) {	# SHA256 only`, and its AVX2 code under `if ($avx>1) {{` is switched off. sha1-x86_64.pl, built with `$avx = 2;` and `$shaext=1;`, gives SHA-1 the SHA extensions path, AVX2, AVX (Intel only) and SSSE3. sha1-armv8.pl and sha512-armv8.pl give the ARMv8 SHA-1, SHA-256 and SHA-512 extensions. | goes: port. Hashing has no secret-dependent branch or index, so constant time is structural. Each hardware path is a fixed instruction sequence that core::arch intrinsics express one for one, which is what the crate's x86_sha.rs, x86_avx2.rs and aarch64_sha2.rs already do. The portable code and each hardware path are in the crate `crypto` (crypto/src/sha and crypto/src/asm), each path measured against the crate. Both crates have left net_stack's Cargo.toml, and sha1 the lock; sha2 0.11 stays in the lock as a dependency of p256, p384 and p521 (whose `ecdsa` feature enables it), until those crates go. |
| aes, aes-gcm | BoringSSL crypto/fipsmodule/aes: aesni-x86_64.pl, vpaes-*.pl, and the stitched AES+GHASH assembly aesni-gcm-x86_64.pl, aes-gcm-avx2-x86_64.pl, aes-gcm-avx512-x86_64.pl and aesv8-gcm-armv8.pl | goes: port. AES is constant time only on hardware AES or bitsliced software: the crate `crypto` has both, aes_nohw with gcm_nohw as portable Rust and the CPU's instructions as core::arch intrinsics, which are fixed sequences: AES-NI with PCLMULQDQ, VAES with VPCLMULQDQ on 256 bits, and ARMv8's AES with PMULL, eight blocks at a time and the hash between the rounds. vpaes, the AVX-512 and the EOR3 paths are not ported, since the CPUs that would run them run a path that is measured to be no slower than the crate. Both crates have left the lock. |
| chacha20poly1305 | BoringSSL crypto/chacha (chacha-x86_64.pl, SSSE3/AVX2/AVX-512), crypto/poly1305 (poly1305_vec.cc), crypto/cipher/asm/chacha20_poly1305_x86_64.pl | goes: port. Neither half has a branch or an index that depends on a secret, so constant time is structural. `crypto` takes eight blocks at a time with AVX2 and four with SSSE3 or NEON, and Poly1305 three limbs of 64 bits, and four blocks at a time with AVX2. The stitched assembly and AVX-512 are not ported: the two halves one after the other are measured to be no slower than the crate. It has left the lock with chacha20, poly1305, aead, cipher and what only they took. |
| p256, ecdsa, elliptic-curve | BoringSSL crypto/fipsmodule/ec: p256-nistz (p256-x86_64-asm.pl, p256-armv8-asm.pl) on x86_64 and aarch64, p256.cc.inc (fiat-crypto) elsewhere; ecdsa | stays: hard. P-256 computes ECDH with a secret scalar (a key share after HelloRetryRequest, TLS 1.2 ECDHE), so it must be constant time. Chrome's x86_64 and aarch64 speed is the nistz assembly, with its constant-time table selection. A port of the portable fiat path alone has nothing showing it beats the crate, so doing better means porting that assembly. |
| p384, p521 | BoringSSL crypto/fipsmodule/ec: EC_GFp_mont_method over BIGNUM Montgomery multiplication (bn/asm x86_64-mont.pl, armv8-mont.pl) | stays: hard. BoringSSL's speed for these curves is the Montgomery assembly. The crates use fixed-size fiat-crypto fields (arithmetic/field.rs), so a port without that assembly would be slower and one with it is an assembly port. P-384 also computes ECDH with a secret scalar (src/ssl/key_share.rs), which the crate's fiat field keeps constant time. |
| rand_core | none: the trait getrandom and the curve crates share | stays with the curve crates |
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
- It lacks BoringSSL's extension permutation, GREASE, ALPS, trust_anchors and server_padding.

*HTTP/2: quiche's http2 and net/spdy, not h2.* The measured differences are in step 6 of §4.

*QUIC and HTTP/3: quiche's QUIC and net/quic, not quinn-proto.*
- The port covers quiche/quic/core at the DEPS revision: the connection, framer, streams,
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
- **TLS sessions.** SSLClientSessionCache (ssl/ssl_client_session_cache.rs), keyed as GetSessionCacheKey:
  the server's host and port, the peer's address for a session an RSA key exchange made, the network
  anonymization key, the privacy mode, the session usage and the proxy chain. The session a connection offers
  is looked up when the zone hands it the connection, and each session the connection makes returns to the zone
  against that connection (§4 step 7). No flow reads the cache: §4 step 7 says why it is live-network state.
  A session holds a resumption secret, so it is a credential-class value, as HTTP authentication's are below:
  its encoded bytes (SSL_SESSION_to_bytes, ssl/ssl_session_asn1.rs) live in the zone, cross the boundary only
  inside the Connected of the one connection that offers that session, and come back only against the
  connection that made them. The send's credential state sets the key's privacy mode (§4 step 7), so a send
  that may not carry credentials never offers a session a credentialed send made.
- Not zone state: the connection pools (HTTP/1.1 idle sockets, HTTP/2 and QUIC sessions). They live in the
  process beside the sockets, as Chrome's live in its network service (§4 step 9 says why).
- **HTTP authentication** (HttpAuthCache, http/http_auth_cache.rs, and HttpAuthController,
  http/http_auth_controller.rs, with the handlers). The cache's entries are the person's credentials.
  - Where: the zone holds the cache in its network-process client (host/net/src/proxy_auth.rs, beside the TLS
    session cache), and runs the controller for each send's target, proxy or server, its handler included (a connection-based scheme's handler is kept against
    the connection the zone handed). The network process never holds the cache, a credential or a handler: a
    Send carries the `Authorization` field the zone computed for that one request, and a Connect through an HTTP
    proxy carries the `Proxy-Authorization` field for that one CONNECT.
  - Which sends carry one: the egress policy's credential-state signal decides it in the zone (SECURITY.md,
    egress_policy.rs), for server and proxy credentials alike. The zone computes the field only for a send the
    policy admits as credentialed: the page's own act on its unforced run, or a forced or tool-composed request
    to an origin the person widened. Any other send carries none and meets its challenge without an answer.
  - The flow. A 401, or a CONNECT's 407 (HttpProxyClientSocket's ERR_PROXY_AUTH_REQUESTED, the response
    already through SanitizeProxyAuth), returns to the zone with the connection kept in the process. The zone's
    controller runs HandleAuthChallenge: an identity from the cache, from the URL, or from the person (the UI
    prompts with the AuthChallengeInfo, as Chrome's LoginHandler does) leads to the zone computing the next
    field and asking the process to restart on the same connection with it (RestartWithAuth, which drains the
    challenge's body first); no identity leaves the challenge as the result (a tunnel's fails as Chrome's
    does). In the process, HttpProxyClientSocket's DoGenerateAuthToken and DoCalculateHeaders take the field
    the zone sends for the round, answering ERR_IO_PENDING until it arrives, and its 407 is HandleAuthChallenge's
    input in the zone; the switch commit makes that cut and names it at the socket.
  - Recording: a send's record states that it carried an authorization field and from which identity source,
    never the field or the credentials. The cache is not in any recipe, snapshot or park store, and that keeps
    "host state a flow reads is part of its recipe" rather than excepting it: no flow reads the cache, as no flow
    reads the TLS session cache (§4 step 7). A re-execution never re-sends; it answers each send from its
    recorded reply, the 401 or 407 rounds included, so a replay after the person changed their credentials
    serves the recorded replies and neither prompts nor reads the cache. Only a send that goes live (a forked
    flow's new send the egress policy admits) reads the cache as it is then, and prompts as any live send does.
    The cache's persistence, with the password store, lands with the profile's stores.
- **Alt-Svc, broken-alternative and HTTP/1.1-required state** (HttpServerProperties,
  http/http_server_properties.rs, with AlternativeService and BrokenAlternativeServices).
  - Where: the zone holds it in ZoneFetch (host/src/fetch.rs) beside the cookie store, the HTTP cache and the
    CORS-preflight cache, and reads it where it decides a send's route: an alternative service to try, or
    HTTP/1.1 alone after HTTP_1_1_REQUIRED.
  - Why a flow's input. Unlike a TLS session, what it decides is observable to the page: the protocol a reply
    came over (Resource Timing's nextHopProtocol) and a retry over HTTP/1.1. So the observed world's writes go to
    the zone's copy, and a forced world's writes are kept in that world's delta and read only by that world's
    later sends, as the cookie store's forced writes are planned to be (fetch.rs's document_view_pairs). A
    re-execution never reads it: each send is answered from its record, which states the protocol it used. A
    world's properties are a function of its recorded replies and its clock, so its recipe re-derives them.
  - Writers. A session's ALTSVC frame and HTTP_1_1_REQUIRED, and a reply's Alt-Svc field, are learnt in the
    network process. A session writes through HttpServerPropertiesWriter, a trait: the network process's
    implementation returns each write in the Reply of the send that learnt it, and the session's tests pass
    HttpServerProperties itself, whose state they read as Chrome's do.
  - Not here. ALPS ACCEPT_CH is the session's own state in Chrome (SpdySession's
    accept_ch_entries_received_via_alps_), so it stays with the session. CanPool reads TransportSecurityState,
    the certificate's status and client certificates, not these properties, and lands with
    TransportSecurityState; an ALTSVC frame on stream 0 waits on it, since CanPool gates that frame's origin.
  - Persistence across sessions (HttpServerPropertiesManager's Network Persistent State file) lands with the
    profile's stores.
- **HSTS** (TransportSecurityState with the preload list), **static key pins**, and **HTTPS RR results.**
  These are read where the zone decides the send.
- **The verification time, the CRLSet version and the certificate verifier's cache**
  (docs/net-stack-verify-design.md §4).

The process opens nothing on its own: no speculative connect, no preconnect, and no AIA socket. A
QUIC/TCP race is two connects the zone decides.

## 4. Order of work

Each step is its own commits, each with its readings.
1. The ClientHello builder, compared with Chrome's capture, the permutation compared as a set.
2. The TLS client:
   - the TLS 1.3 key schedule (RFC 8448 vectors), the record layer and the TLS 1.3 handshake;
   - TLS 1.2: ECDHE AEAD, ECDHE CBC, static RSA and renegotiation.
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
   - The body crosses the process boundary as its Send's body kind and length, then UploadChunk messages that
     each fit one frame (host/net/src/protocol.rs, version 7). The process joins a body of known length before
     its stream reads it, since Chrome's network service reads a body of bytes through an in-memory element
     (fetched: services/network/url_loader_util.cc, CreateUploadDataStream's BytesElementReader).
   - The response head is read through HttpResponseHeaders::TryToCreate, and the parser has a fuzz target that
     runs a reply once whole and once split across reads.
   - The network process moves its sends onto this stream in the switch commit (step 9); until then it runs in
     the crate's tests and testing/native/tls_client.rs.
6. HTTP/2, a port of what Chrome links: quiche's http2 core, decoder and HPACK at
   the DEPS revision, under net/spdy's BufferedSpdyFramer and SpdySession.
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
        (SpdyHeadersHandlerInterface and RecordingHeadersHandler), with hpack_round_trip_test. The adapter's
        test and the round-trip test include the encoder, so both are ported after member 4, whole.
        NoOpHeadersHandler and HeaderByteListenerInterface are not ported: quiche's adapter reports to its
        NoOpHeadersHandler only while no handler is bound, and the port's adapter borrows the handler on each
        call; OgHttp2Session, the other user, is not on net/spdy's path.
     6. spdy_protocol, SpdyFrameBuilder, SpdyFramer, Http2DecoderAdapter and the ALTSVC wire format.
     7. net/spdy: BufferedSpdyFramer, HeaderCoalescer, SpdyBuffer, SpdyWriteQueue, SpdyReadQueue,
        Http2PriorityDependencies and spdy_http_utils.
     8. SpdySession, SpdyStream and SpdyHttpStream. The session pool lives in the network process beside the
        sockets (§3; net_stack/src/spdy/spdy_session_pool.rs).
        - The object graph is Chrome's. Each session, stream, stream delegate and HTTP stream lives in an Rc,
          and methods take &self over Cell and RefCell fields, because calls re-enter the object that made them:
          a delegate's OnClose closes its own stream, and a buffer's Discard callback resumes stalled sends. No
          borrow is held across a call that can re-enter, so a re-entry Chrome does not make fails at the
          borrow. A CompletionOnceCallback is a boxed FnOnce, run where Chrome runs it.
        - Destruction. Where Chrome deletes an object (DeleteStream, RemoveUnavailableSession), its owner runs
          the destructor's checks and drops its WeakPtrFactory. Each WeakPtr is base's (base/weak_ptr.rs), a Weak
          plus that factory's validity flag, since a caller's temporary Rc may keep the object allocated past
          the deletion, and a std Weak would still resolve. SpdyWriteQueue's streams move to it with the
          session.
        - The deframer and the serializer. BufferedSpdyFramer keeps its deframer (Http2DecoderAdapter and the
          frame fields it holds) and its serializer (SpdyFramer with the HPACK encoder) in two cells, and its
          methods take &self. A deframer callback then serializes as SpdySession's do (CreateWindowUpdate,
          CreatePingFrame, SerializeFrame, UpdateHeaderEncoderTableSize), and re-entering the deframer from its
          own callback fails at its borrow. frames_received is a Cell beside them, since IsReused may be asked
          from a callback. The session's visitor borrows the session and is also the deframer's debug visitor,
          which records last_compressed_frame_len_. The serializer's debug visitor only feeds a histogram
          (Net.SpdyHeadersCompressionPercentage), so none is set.
        - Tasks and time. Chrome's PostTask, PostDelayedTask and OneShotTimer go to a task runner the session
          is given, which runs due tasks in posting order. The network process's loop runs it on the process's
          monotonic clock (§4 step 9), and the tests run it on mock time, as TaskEnvironment's MOCK_TIME does.
        - The pool's calls a session makes (MakeSessionUnavailable, RemoveUnavailableSession) are a trait the
          network process implements, which tells the zone.
        - Pieces, in order, each with its unittest cases:
          1. spdy_session's error maps, MapFramerErrorToNetError and MapNetErrorToGoAwayStatus, with their
             tests. SpdyProtocolErrorDetails and its two maps feed only a histogram, so they are not ported.
          2. BufferedSpdyFramer's two cells, with its unittest's cases unchanged.
          3. base's task runner and OneShotTimer, with mock time for the tests, and base's WeakPtr.
          4. alps_decoder with alps_decoder_test, which ParseAlps reads.
          5. The test tools: spdy_test_util_common (SpdyTestUtil's frames, the session parameters
             SpdySessionDependencies sets, CreateSpdySession over a SequencedSocketData and a test pool) and
             spdy_stream_test_util's delegates.
          6. SpdySession, SpdyStream and SpdyStreamRequest, which call each other, with spdy_stream_unittest and
             spdy_session_unittest's stream, GOAWAY and PING cases.
          7. The rest of spdy_session_unittest, by area: flow control and stalls, read yielding, broken
             connection detection, initial SETTINGS, ALTSVC and ALPS, greased frames and PRIORITY_UPDATE.
          8. MultiplexedSessionHandle, MultiplexedHttpStream and SpdyHttpStream, with spdy_http_stream_unittest.
             - HttpStream is a trait (http/http_stream.rs), Chrome's interface. HttpNetworkTransaction drives every
               protocol's stream through it, and so will the network process's send (step 9), over HTTP/1.1,
               HTTP/2 or HTTP/3; spdy_http_stream_unittest's load timing checks take any stream. Its methods take
               &self and its implementors live in an Rc, since SpdyHttpStream is its SpdyStream's delegate and
               the session's loop re-enters it. An operation answers OK, an error, or ERR_IO_PENDING and then runs
               its CompletionOnceCallback, as Chrome's do. The request is an Rc<HttpRequestInfo> that the stream
               lets go where Chrome nulls its pointer, and the response an Rc<RefCell<HttpResponseInfo>> the
               caller shares. Where Chrome deletes the stream, its owner calls destroy, as for the session.
             - HttpBasicStream implements the trait. Its parser returns a pending operation's result from the
               socket signal the owner forwards, and the stream then runs the operation's callback, which it holds
               where Chrome's parser holds callback_, once every borrow of its state ends. An upload read that
               answered ERR_IO_PENDING completes through the body's owner (base/upload_data_stream.rs), who hands
               the result to the stream that reads the body: HttpBasicStream's OnIOComplete, or SpdyHttpStream's
               OnRequestBodyReadCompleted, the callbacks Chrome binds.
             - MultiplexedSession is a trait SpdySession implements, as QuicChromiumClientSession will (step 10);
               MultiplexedSessionHandle holds a WeakPtr to it, through base's WeakPtr upcast. MultiplexedHttpStream
               is the part of SpdyHttpStream that QuicHttpStream shares.
             - LoadTimingInfo (base/load_timing_info.rs) holds the fields a stream computes: the reuse flag, the
               ConnectTiming and the response's start times. The request, proxy and send times that
               HttpNetworkTransaction and URLRequestHttpJob set are its named residual, built with step 9's send.
             - The session takes its connection as a StreamSocketHandle (InitializeWithSocketHandle), the path
               Chrome 155 runs: HttpStreamFactory::Job creates a session with CreateAvailableSessionFromSocketHandle,
               and InitializeWithSocket's owned socket is HttpStreamPool's, under kHappyEyeballsV3, disabled by
               default. The handle carries the reuse type and its connect's ConnectTiming, which IsReused and
               GetLoadTimingInfo read.
        - A case that reads only the NetLog or a histogram, or the pool's own state (aliases,
          CloseOneIdleConnection, CanPool over TransportSecurityState), is listed in its test file as not
          ported, with that reason; the pool's cases land with the zone's pool.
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
7. Tickets and resumption as zone state (§3).
   - The cache is a port of net/ssl/ssl_client_session_cache.cc with its unittests, less the memory-pressure
     flushes (the host machine's memory is no flow's input) and ClearEarlyData (its caller runs only under
     kEnableTLS13EarlyData, disabled by default). A key holds two sessions: a TLS 1.3 session is single-use
     (RFC 8446 §C.4), so a second ticket waits behind the newest and a ticket is never offered twice.
   - SSLClientSocketImpl's two calls into the cache are the zone's, in socket/ssl_client_socket_impl.rs: Init's
     lookup (`lookup_session`: the key, then the key with the peer's address) when it hands a connection over,
     and NewSessionCallback's key (`new_session_cache_key`) for each session the connection reports. The zone
     reads the cache's generation number with the lookup and inserts the connection's sessions with it.
   - Chrome 155 against one server, which closes the connection after `/close-*` replies (local capture, one
     run, under the development box's managed policies, EncryptedClientHelloEnabled false among them, which no
     row below reads; `node testing/wire_capture.mjs --chrome /opt/chrome-for-testing-155.0.8059.84/chrome
     <out> 18533 --site testing/tls_resume_site.mjs`):

     | connection | ClientHello | server |
     |---|---|---|
     | the navigation's | no pre_shared_key; psk_key_exchange_modes psk_dhe_ke (1) alone | full handshake |
     | after the first close | pre_shared_key last: one identity (a 208-byte ticket), one 32-byte binder; modes 1 | resumed |
     | a `credentials: 'omit'` fetch | a connection of its own, no pre_shared_key | full handshake |
     | after the second close | a ticket not offered before; modes 1 | resumed |
     | after the third close | no pre_shared_key | full handshake |

     The server (Node's OpenSSL) issues two tickets after a full handshake and none after a resumption, as
     testing/tls_server_oracle.mjs's TLS 1.3 rows count them, so the third credentialed connection resumes with
     the first connection's other ticket and the fourth has none left. Those rows read the same pattern from the
     stack's handshakes through the cache.
   - The protocol (host/net/src/protocol.rs, version 11). A TLS send's Connected numbers its connection and
     carries the session the zone looked up for it. The process states each session the connection makes
     (Sessions) at any time while it lives, since a TLS 1.3 ticket can follow any reply, and states its end once
     (Released). The zone keeps, per connection it handed, its key, the generation number and the peer's address
     (host/net/src/tls_sessions.rs), and refuses a session for a connection it did not hand, one that does not
     decode, or one at a version other than TLS 1.2 or 1.3. The cache lives in the zone's NetProcess, which builds
     each Connected, and so ends with the network process it serves, as Chrome's ends with its network service.
   - The key's fields as the zone fills them: the send's URL host and port; its partition as the network
     anonymization key's top-frame site (base/network_anonymization_key.rs names what that key lacks); the
     privacy mode from the send's credentials, which the `omit` row above shows keyed apart; session usage
     kDestination and proxy_chain_index the chain's length, the zone's proxies being HTTP and SOCKS5 only.
   - Recording. A re-execution never re-sends (docs/spec/time-travel-resume.md); it answers each send from its
     recorded reply, so no flow reads the cache, and a forked flow's send that goes live draws from the same
     cache as every other live send, as two tabs of one Chrome do. The cache is the live network's state:
     sessions hold resumption secrets and are never written to a recipe, a snapshot or the park store, as
     Chrome never persists them. A send's record is to state whether its connection resumed (SSLInfo's
     handshake type) once the switch commit's sends report it. No replay sends the recorded bytes: the hello's
     randomness is not a recipe input (§2), and a recorded TLS 1.3 ticket was spent when it was sent. A live
     verify starts with an empty cache and offers what its own sends earned, as a fresh Chrome would.
8. Verification's remaining inputs, which G2 needs:
   - the platform trust anchors (docs/net-stack-platform-trust-design.md §2.4);
   - CT: the SCT parse, MultiLogCTVerifier over Chrome's log list, ChromeCTPolicyEnforcer and the
     RequireCTDelegate (verify design step 6);
   - the component CRLSet, stapled OCSP and AIA through the zone (step 7);
   - MTC (step 8).
9. **The switch commit**, once G1 to G4 hold (§5):
   - the network process runs net_stack, as below;
   - curl-impersonate, its BoringSSL, the curl build and patch steps, `--curl-env`, the object-store pins
     and every curl-shaped residual are deleted;
   - the chrome_root_store PEM bundle goes with them;
   - the commit asserts that every WantCertificateVerify is answered by the verifier's result;
   - Linux wire readings read 0 differences against Chrome.
   - The send. The zone hands one fully computed Send and takes back the reply's status, fields and body (its
     content codings decoded) with what the send learnt. The process does what HttpNetworkTransaction does below
     URLRequestHttpJob, and nothing the zone decides:
     - Head. BuildRequestHeaders (fetched, http_network_transaction.cc): `Host`, `Connection: keep-alive` (or
       `Proxy-Connection` through an HTTP proxy without a tunnel), `Content-Length` from the body, then the zone's
       list merged in (HttpRequestHeaders::MergeFrom keeps a name's first position). Over HTTP/2,
       CreateSpdyHeadersFromHttpRequest makes the pseudo-headers, drops the connection fields and appends
       `priority`. So the Send carries the RequestPriority and the incremental flag, and the zone stops composing
       `priority`, the weight and `Content-Length`.
     - Connections. A send takes an idle socket of its group (ClientSocketPool's GroupId: the destination, the
       privacy mode, the network anonymization key from the Send's partition, the proxy chain; six per group, as
       now) or an available SpdySession by its SpdySessionKey; otherwise it asks the zone a Connect and the
       zone's broker hands a connected socket, as now. The pool lives in the process: only the process sees a
       server close an idle connection, a compromised process already holds every socket it was handed (the
       broker, not the pool, bounds which peers it reaches), and no flow reads the pool, since a re-execution
       answers each send from its record, as for the TLS session cache (step 7). The Reply states whether the
       connection was reused, which the record keeps. The Send gains the privacy mode, which both keys need.
       SpdySession aliasing by IP (CanPool) waits on TransportSecurityState, as the session's residual says.
     - TLS. SSLClientSocketImpl over the handed socket, with the verifier (CertVerifyProcBuiltin over the
       compiled Chrome Root Store, the CRLSet and CT, verify design §4) in the process. The verification time
       comes on the Send. Connected carries the session the zone looked up and the process returns each new
       session against its connection (step 7's protocol), which needs BoringSSL's SSL_SESSION_to_bytes codec
       (ssl_asn1.cc). A test's extra root is InstanceParams' additional trust anchor, as an enterprise policy adds
       one; the PEM bundle argument goes.
     - Protocol. ALPN `h2` makes a SpdySession over the socket (InitializeWithSocketHandle, its pool a process
       object that reports MakeSessionUnavailable and RemoveUnavailableSession), and the send a SpdyHttpStream on
       it; `http/1.1` or no ALPN, and every cleartext send, an HttpBasicStream. One ClientHello offers both, so
       TLS sends over HTTP/1.1 and over HTTP/2 switch in one diff; cleartext HTTP/1.1 switches first.
     - Proxies. HttpProxyClientSocket's CONNECT tunnel and SOCKS5ClientSocket under the TLS socket, and an
       HTTP proxy's absolute-form request for cleartext, ported; the zone keeps the proxy decision (proxy.rs); a 407's
       answer is the zone's, with the credentials (§3, HTTP authentication).
     - Body. URLRequestHttpJob's SetUpSourceStream chain from net/filter: FilterSourceStream with
       GzipSourceStream (over a port of third_party/zlib's inflate), BrotliSourceStream (over a port of brotli) and
       ZstdSourceStream (over a port of zstd's decoder at DEPS 10da6ba6), the three ports in host/compression.
     - What a send learnt. The process's HttpServerPropertiesWriter queues each SetAlternativeServices and
       SetHTTP11Required of a session, and the next answer of any send on that session carries the queue; the
       zone applies it to the sending world's HttpServerProperties: ZoneFetch's copy for the observed world, a
       `fork` per forced world.
     - The loop. One thread reads the channel as now; the stack's thread runs the pump Chrome runs on the OS
       (net_stack/src/base/message_loop: MessagePumpEpoll on Linux, MessagePumpKqueue on macOS, MessagePumpForIO
       on Windows), whose waits take the handed sockets' watches, the wake event and
       the task runner's next due time, since the sealed policy allows no new thread. The runner's clock is the
       process's monotonic clock: a connection's timers (PING, small-window buffering) are live-network behaviour
       no flow replays.
   - Order, each a diff of its own: net/filter (brotli, then gzip with zlib, then zstd); the proxy sockets; the
     loop with cleartext HTTP/1.1, deleting curl's cleartext path; TLS over HTTP/1.1 and HTTP/2 with the session
     protocol, deleting curl, its build, pins and license rows; the zone's HttpServerProperties per world.
10. QUIC, HTTP/3 and Alt-Svc, a port of what Chrome links: quiche/quic at the DEPS revision, under net/quic's
   session, pool and stream, with the QUIC transport parameters measured against Chrome.
   - What runs. Chrome's client runs QUIC version 1 alone: net/quic/quic_context.h's DefaultSupportedQuicVersions
     returns RFCv1, and an Alt-Svc `h3` names it. quiche's flags take their external values in Chrome
     (quiche_flags_impl.cc, from quiche_feature_flags_list.h) unless a field trial sets them, so the port fixes each
     flag at that value, and code under the other value is not ported. The congestion controller is therefore
     Cubic (QuicConnection's GetDefaultCongestionControlType with quic_default_to_bbr and quic_default_to_bbr_v2
     off), and a client chooses its own: QuicSentPacketManager reads only the options the client itself sent.
   - Size, non-blank non-comment C++ lines of the fetched, blob-checked sources:
     - the quiche files net/quic reaches through includes, a reached header's .cc counted as reached:
       602 files, 97,573 lines. Of these, 115 files (13,410 lines) are quiche/http2, which step 6 ports, and 64
       (3,741 lines) are platform and container code that Rust's own types replace (the platform API, logging,
       flags, arenas, QuicheCircularDeque, QuicheLinkedHashMap, QuicheMemSlice and the like).
     - net/quic's own files in //net's `net` component: 91 files, 19,963 lines.
     - Not ported, because Chrome's client never runs them with its defaults:
       - gQUIC's QUIC_CRYPTO handshake and framing, only reached under version Q046: QuicCryptoClientHandshaker,
         CryptoFramer, CryptoHandshakeMessage, the gQUIC key exchanges and AEADs, QuicHKDF, the null crypters,
         CertCompressor, QuicHeadersStream and LegacyQuicStreamIdManager (41 files, 3,376 lines).
       - BBR, BBRv2, BBR3 and Prague with BandwidthSampler and WindowedFilter (21 files, 5,571 lines).
       ParsedQuicVersion keeps every version quiche names, as data, so a Version Negotiation packet listing one
       reads as it does in Chrome.
   - Members, in order. Each lands with its quiche or net unittests, case for case, run over the versions the
     port supports (RFCv1). A case that runs only for a version without IETF frames is listed in the test file as
     not ported, with that reason.
     1. The wire primitives and frames (13,206 lines, quic_framer's 6,375 among them, shared with member 2):
        quiche_endian, QuicheDataReader and QuicheDataWriter with RFC 9000 §16's variable-length integers,
        QuicDataReader and QuicDataWriter, QuicConnectionId, QuicPacketNumber with §17.1's packet number encoding
        and decoding, QuicTag, QuicTime, QuicInterval and QuicIntervalSet, the parts of quic_types, quic_constants
        and quic_error_codes the frames use, quic/core/frames, and QuicFramer's frame codec for the frames Chrome's
        client sends and receives (RFC 9000 §19, and the DATAGRAM, ACK_FREQUENCY, IMMEDIATE_ACK and
        RESET_STREAM_AT extensions). With a fuzz target over frames (gate G4).
     2. Packets and their protection (4,354 lines): QuicFramer's packet half (long and short headers, Version
        Negotiation, Retry, stateless resets, coalesced packets), quic_versions, QuicheIpAddress and
        QuicheSocketAddress (SerializedPacket and QuicCoalescedPacket carry socket addresses, so they land first),
        quic_packets, QuicCoalescedPacket, and the version 1 AEADs and header protection (AES-128-GCM, AES-256-GCM and
        ChaCha20-Poly1305 over net_stack's crypto) with CryptoUtils' Initial secrets, Retry integrity and key
        update. RFC 9001 Appendix A's packets are added as vectors. With a fuzz target over packets. Its pieces
        land in this order: quic_versions, the socket addresses, quic_packets, the framer's packet writers, its
        packet readers, the AEADs and header protection, CryptoUtils, QuicCoalescedPacket and the fuzz target.
        QuicCoalescedPacket is the send side's coalescer, which QuicPacketCreator and QuicConnection (member 6)
        use; the read side's coalesced packets are the framer's.
     3. Transport parameters and QuicConfig (3,640 lines): TransportParameters with its parse, serialize and
        GREASE, crypto_protocol's connection-option tags and QuicConfig.
        The wire-test rows below hold. With a fuzz target over transport parameters (Chrome's
        net_quic_transport_parameters_fuzzer).
     4. Loss recovery and congestion control (5,949 lines): RttStats, QuicUnackedPacketMap,
        QuicSentPacketManager, UberLossAlgorithm and GeneralLossAlgorithm, TcpCubicSenderBytes with CubicBytes,
        HybridSlowStart, PrrSender and PacingSender, QuicReceivedPacketManager and UberReceivedPacketManager.
     5. Streams and flow control (4,504 lines): QuicStreamSequencer and its buffer, QuicStreamSendBufferInlining,
        QuicIntervalDeque, QuicFlowController, QuicStreamIdManager and UberQuicStreamIdManager,
        QuicWriteBlockedList, QuicStreamPriority with structured headers, QuicControlFrameManager and
        QuicDatagramQueue. A test that needs a connection or session mock lands with member 6 or 7.
     6. The connection (13,279 lines): QuicPacketCreator, QuicChaosProtector, QuicConnection with its alarms,
        QuicConnectionIdManager, QuicPathValidator, MTU discovery, the ping manager, the idle and blackhole
        detectors, its stats and context, and QuicUtils.
     7. The session and the TLS handshake (10,000 lines): QuicSession, QuicStream, QuicCryptoStream,
        QuicCryptoClientStream, TlsConnection, TlsClientConnection, TlsHandshaker and TlsClientHandshaker over
        net_stack's ssl/, which gains BoringSSL's QUIC mode (SSL_set_quic_method's secrets and CRYPTO data in
        place of records, the quic_transport_parameters extension, early data), QuicCryptoClientConfig's TLS half
        and QuicClientSessionCache, whose sessions are zone state (§3).
     8. HTTP/3 and QPACK (10,442 lines): quic/core/http (HttpDecoder, HttpEncoder, QuicSpdySession,
        QuicSpdyStream, the control streams, SpdyUtils and QuicSpdyClientSessionBase, which
        QuicChromiumClientSession derives from) and quic/core/qpack, over step 6's HPACK Huffman and varint code and HttpHeaderBlock. With fuzz targets over
        HTTP/3 frames and QPACK (gate G4).
     9. net/quic: QuicChromiumClientSession, QuicChromiumClientStream, QuicHttpStream, QuicSessionPool (in the network
        process beside the sockets, §3), the packet reader and writer, the connection helper, alarm
        factory and clock over the network process's loop, ProofVerifierChromium over net_stack's verifier,
        QuicSessionKey, and Alt-Svc through step 6's SpdyAltSvcWireFormat into HttpServerProperties in the zone.
        wire_capture's comparison gains the QUIC rows below, and wire_native reads 0 differences over QUIC.
     10. WebTransport over HTTP/3 and MASQUE proxying (6,101 lines): WebTransportHttp3, capsules,
        DedicatedWebTransportHttp3Client, QuicProxyClientSocket and QuicProxyDatagramClientSocket, with what
        only they reach (QuicSpdyClientSession, QuicSpdyClientStream, QuicConnectionMigrationManager), ordered
        among the other steps by what swept pages reach.
   - The wire tests. These rows are read from three local captures over two runs of
     `node testing/wire_capture.mjs --chrome /opt/chrome-for-testing-155.0.8059.84/chrome <out> <port> --quic`,
     with the box's managed policies (EncryptedClientHelloEnabled false, so its QUIC ClientHello carries no ECH
     GREASE where stock Chrome's may). Nothing answers, so they cover the client's first flight and its
     retransmissions.

     | fact | Chrome 155 | source of Chrome's behaviour |
     |---|---|---|
     | transport parameters | 13, in a fresh random order per connection: initial_source_connection_id (empty), initial_max_streams_bidi 100, initial_max_streams_uni 103, max_udp_payload_size 1472, initial_max_data 15728640, initial_max_stream_data_bidi_local, _bidi_remote and _uni 6291456 each, max_idle_timeout 30000, google_connection_options [ORIG], max_datagram_frame_size 65536, version_information, and one GREASE parameter (identifier 31N+27, 1, 8 and 14 bytes seen) | SerializeTransportParameters (the shuffle, GREASE under kMaxGreaseLength 16); quic_context.cc's InitializeQuicConfig (kQuicSessionMaxRecvWindowSize, kQuicStreamMaxRecvWindowSize, GetIdleConnectionTimeout); kDefaultMaxStreamsPerConnection, plus kHttp3StaticUnidirectionalStreamCount for uni streams; kMaxV4PacketSize; kMaxAcceptedDatagramFrameSize; ORIG from features::kQuicOptions under kTryQuicByDefault, added by QuicSessionPool |
     | version_information | chosen 0x00000001; available 0x00000001 and one GREASE version 0x?a?a?a?a at a random index | DefaultSupportedQuicVersions; TransportParameters' version GREASE |
     | Initial datagrams | 1250 bytes each; one Initial packet per datagram; DCID 8 random bytes, SCID empty, no token | kDefaultMaxPacketSize |
     | packet numbers | 1 and 2 carry the ClientHello; retransmissions 4, 6, 8 and 9; lengths 1 byte for 1, 4, 6 and 8 and 2 bytes for 2 and 9 | FirstSendingPacketNumber; QuicConnection::OnRetransmissionTimeout skips one per PTO; QuicPacketCreator's packet number length |
     | Initial frames | the ClientHello cut into CRYPTO frames out of offset order, among PING frames and PADDING runs, in both packets | QuicChaosProtector |
     | ClientHello | 1682 to 1695 bytes; TLS 1.3 alone; suites 0x1301 0x1302 0x1303 with no GREASE; extensions permuted per connection and no GREASE extension: supported_groups (X25519MLKEM768, X25519, P-256, P-384), key_share (X25519MLKEM768, X25519), supported_versions, psk_key_exchange_modes, server_name, ALPN h3, ALPS 0x44cd h3, compress_certificate brotli, signature_algorithms, trust anchors 0xca34 and quic_transport_parameters | QuicCryptoClientConfig's SSL_CTX and TlsClientHandshaker |
11. The crates §2 marks "goes", each replaced by its port in its own commit, with the corpus that checks it:
   Wycheproof and ACVP for the crypto (G3).
12. Name resolution: a port of what Chrome runs on Linux (fetched).
   - What runs. net/base/features.cc enables kAsyncDns by default on Linux. So HostResolverManager's
     CreateTaskSequence resolves an address query with its own client first: a DnsTask over DnsTransaction, on
     the DnsConfig that DnsConfigServiceLinux reads from resolv.conf, nsswitch.conf and the hosts file.
   - The system resolver (HostResolverSystemTask's SystemHostResolverCall) is used in three places:
     - as that task's fallback;
     - where the configuration is one the client does not handle;
     - for a `*.local` name, or a query asking the canonical name.
     On Linux that call runs out of the network service, in the browser process (SystemDnsResolver).
   - Built: SystemHostResolverCall and AddressInfo in the zone (host/net/src/host_resolver_system_task.rs), which
     the broker's lookup calls.
   - Members, in order:
     1. DnsQuery, DnsResponse, DnsRecordParser and record_rdata, with their unittests and a fuzz target over
        responses (gate G4).
     2. HostsParser and DnsConfigServiceLinux's resolv.conf and nsswitch readers.
     3. DnsTransaction's UDP and TCP attempts, DnsSession and ResolveContext, over the DNS socket process.
     4. HostResolverManager's task sequence: the IPv6 reachability and loopback-only probes, ServeLocalhost and
        the hosts file, then the DnsTask, the HTTPS query beside it, and the system task as its fallback.
     5. HostCache as zone state.
   - The cut. The client (DnsTransaction, DnsSession, ResolveContext) runs in the zone, and a DNS socket process
     (`apiclient-net-process --type=dns-sockets`) makes its exchanges.
     - What is sent, to whom and when is a network decision, so the zone makes it: the server, the name, the
       attempt, its ID and its timers.
     - The zone opens each socket, as it opens the network process's: UDP bound as UDPSocketPosix::RandomBind binds
       it, since the source port is on the wire and DnsUdpTracker reads it, one socket per attempt; TCP connected
       with Chrome's client options. It then hands the socket over and keeps no copy, so it never holds a socket it
       could read a peer's bytes from.
     - The DNS socket process writes and reads those sockets and parses nothing. It is not the network process,
       because the broker bounds that process to the peers its sends' names resolve to: one that also carried the
       replies to those lookups could, once a server's bytes compromised it, resolve them to any address. One
       process serves every lookup; it holds no cookie, page data or credential.
     - A connected datagram socket still sends to any address a call names, which a stream does not, so the network
       role's seccomp filter allows sendto(2) only without an address, and neither sendmsg(2) nor connect(2).
     - The zone parses the replies, in safe Rust (dns_response.rs, fuzzed by gate G4): it acts on the addresses they
       hold, so another process's parse would have to be trusted as much as the bytes. It connects only to addresses
       from a reply its own client matched to a query, the hosts file, or the system resolver.
     - Behind a proxy the destination is the proxy's to resolve, and the client looks up the proxy's name alone.

## 5. Gates for the switch commit

Each gate must hold before curl is deleted. A logic bug in TLS verification or in the handshake state
machine is a MITM that no sandbox contains.

- **G1: BoGo.** BoringSSL's ssl/test/runner at the followed Chrome's revision against the net_stack shim (testing/bogo.sh,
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
