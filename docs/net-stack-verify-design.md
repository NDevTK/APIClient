# Certificate verification, as Chrome runs it

How each claim was obtained:
- **fetched**: read from bytes fetched with curl.
  - Chromium sources are at tag 155.0.8059.84, where these readings were taken; the port follows `tools/followed_chromium.json`, and each file's header names its tag.
  - BoringSSL sources are at b780f192ce515ed8ed358f6c0947bd7acce438b9, the boringssl_revision in that tag's DEPS. The pki/ sources likewise.
- **inferred**: stated as inferred.


## 0. Where the handshake asks

- The stack asks for a verdict. Every handshake pauses at `Wait::CertificateVerify`, and Ssl::do_handshake answers `HandshakeStatus::WantCertificateVerify`.
  - Where it pauses: TLS 1.2 after Certificate/CertificateStatus, again on resumption, and TLS 1.3 before CertificateVerify.
  - The caller reads `certificate_verify_session()` (the chain, the stapled OCSP response, the SCT list) and answers with `set_certificate_verify_result(Ok | Invalid { net_error })`.
  - This is SSL_CTX_set_custom_verify + ssl_verify_retry as Chrome uses them (SSLClientSocketImpl::VerifyCert / HandleVerifyResult, fetched).
  - An invalid answer is CERTIFICATE_VERIFY_FAILED with certificate_unknown, after the //net error.
- The verifier answers. The path to the verdict has no default "valid": every WantCertificateVerify is answered by its result.
- tools/chrome_root_store.mjs writes the store's TLS anchors as one PEM. It drops every per-root constraint. A PEM cannot carry them, so the verifier reads root_store.textproto's data instead (section 2).

## 1. CertVerifyProcBuiltin semantics to reproduce (net/cert/cert_verify_proc_builtin.cc, fetched)

### Inputs (CertVerifier::RequestParams)
- The leaf and the intermediates the server sent.
- The hostname.
- The flags.
- The stapled OCSP response and the SCT list.

### Path building (bssl::CertPathBuilder, pki/path_builder.cc)
- Target is the leaf.
- Issuers come from three sources:
  - the sent intermediates (CertIssuerSourceStatic);
  - under kVerifyQWACs, the EUTL store;
  - AIA (CertIssuerSourceAia), unless VERIFY_DISABLE_NETWORK_FETCHES.
- The trust store is CertVerifyProcTrustStore over SystemTrustStore. For Chrome on Linux, Windows and macOS this is the Chrome Root Store plus locally trusted roots. The locally trusted roots are the platform's, read as docs/net-stack-platform-trust-design.md designs.
- KeyPurpose::SERVER_AUTH.
- user_initial_policy_set is {anyPolicy}, or the EV policy OIDs on the EV attempt. InitialExplicitPolicy, InitialPolicyMappingInhibit and InitialAnyPolicyInhibit are all false.
- kPathBuilderIterationLimit = 20 (SetIterationLimit).
- kMaxVerificationTime = 60 s, a deadline (kDeadlineExceeded).
- The best path, even an invalid one, is kept for errors.
- The deadline is wall time. In this project it maps to the scheduler's work and is never a bound on solving. Section 4 says where it applies.

### Path checks (pki/verify_certificate_chain.cc, RFC 5280 §6.1 as BoringSSL implements it)
- Signatures.
- Validity at der_verification_time.
- Name chaining.
- Basic constraints and path length.
- Key usage.
- EKU: serverAuth, with BoringSSL's rule for intermediates.
- Name constraints: pki/name_constraints.cc, DNS/IP/directoryName.
- The full certificate-policy tree: certificate_policies.cc, policy mappings, inhibitAnyPolicy, requireExplicitPolicy.
- Trust anchor constraints: TrustStoreChrome's enforce_anchor_expiry and enforce_anchor_constraints flags.

### Delegate (PathBuilderDelegateImpl)
- SimplePathBuilderDelegate with kMinRsaModulusLengthBits = 1024 and DigestPolicy::kStrong. kStrong rejects SHA-1 signatures; kWeakAllowSha1 is the only allow path (simple_path_builder_delegate.cc:93).
- CheckPathAfterVerification adds:
  - CheckChromeRootConstraints: per-root sct_not_after, sct_all_after, min_version / max_version_exclusive against the Chrome version, and permitted_dns_names. Failure is kChromeRootConstraintsFailed, which maps to AUTHORITY_INVALID.
  - EV/QWAC policy.
  - CRLSet (CheckChainRevocationUsingCRLSet).
  - Revocation per ChooseRevocationPolicy.
  - CT.

### Revocation as Chrome ships it
rev_checking_enabled is off unless an enterprise policy sets it. Fetched, chrome/browser/ssl/ssl_config_service_manager.cc at 155.0.8059.84:

```
  // rev_checking_enabled was formerly a user-settable preference, but now
  // it is managed-only.
  if (rev_checking_enabled_.IsManaged())
    config->rev_checking_enabled = rev_checking_enabled_.GetValue();
  else
    config->rev_checking_enabled = false;
```

The pref defaults come from net/cert/cert_verifier.h's Config (fetched): `bool enable_rev_checking = false;` and `bool require_rev_checking_local_anchors = false;`.

- So ChooseRevocationPolicy (cert_verify_proc_builtin.cc:1017, fetched) returns NoRevocationChecking: no OCSP or CRL fetch.
- The CRLSet is still consulted (REVOKED, GOOD, UNKNOWN).
- The stapled OCSP response is parsed for the verify result's stapled_ocsp_verify_result.
- VERIFY_REV_CHECKING_REQUIRED_LOCAL_ANCHORS (hard fail) applies only to non-public roots.

### CT (chrome_ct_policy_enforcer.cc, fetched)
- Compliance comes from the SCTs: embedded or in the TLS extension. Chrome 159 reads none from OCSP.
- They are checked against the built-in log list, Chrome's components/certificate_transparency data at the tag.
- The count and diversity policy depends on certificate lifetime, with 180 days as the boundary.
- Enforcement only while IsLogDataTimely: fewer than 70 days since log_list_date.
- Required for known roots (RequireCTDelegate).
- kCtRequirementsNotMet maps to CERT_STATUS_CERTIFICATE_TRANSPARENCY_REQUIRED.

### Results
- MapPathBuilderErrorsToCertStatus gives the cert_status bits.
- AssignVerifyResult gives the net error (ERR_CERT_*) and the verified chain.
- It also gives public_key_hashes, which HPKP (TransportSecurityState::CheckPublicKeyPins in HandleVerifyResult) reads.
- VerifyNameMatch(hostname) gives CERT_STATUS_COMMON_NAME_INVALID: SAN only, no CN fallback.
- Validity too long (MTC lifetime) and MTC revocation: pki/ has merkle_tree.cc and, at 159, path_builder_unittest/mtc_plants07; kVerifyMTCs is off.

### AIA (cert_issuer_source_aia.cc, fetched)
- At most kMaxFetchesPerCert = 5 URLs per certificate.
- kMaxResponseBytes = 65536.
- http only, through CertNetFetcher.

## 2. The Chrome Root Store with its constraints

root_store.textproto version_major 39, fetched; counts are line greps:
- 100 trust_anchors.
- 144 `eutl:` lines.
- 94 `constraints:` blocks, including 47 sct_not_after_sec, 47 min_version and 47 max_version_exclusive.
- 28 trust_anchor_id.
- 15 enforce_anchor_expiry, 15 enforce_anchor_constraints.
- 16 additional certs marked tls_trust_anchor.

The verifier needs each anchor with everything listed above, so tools/chrome_root_store.mjs changes from writing a PEM to writing a generated Rust table, as Chrome's own build turns the textproto into chrome-root-store-inc.cc. The table holds per anchor:
- SHA-256;
- DER;
- crs_root_id;
- constraints;
- ev_policy_oids;
- eutl;
- trust_anchor_id;
- the enforce flags.

A test's or an intercepting proxy's root reaches the verifier as
InstanceParams.additional_trust_anchors (the zone's Configure, host/net/src/protocol.rs).

How a constraint is evaluated:
- A min/max_version constraint is evaluated against the followed Chrome version, a constant beside the table.
- sct_not_after is evaluated against the SCTs' timestamps.
- So the same anchor answers as the followed Chrome does.

### The CRLSet, beside the Root Store
The Root Store is a build constant: the tables above, generated at the followed tag and checked in. The CRLSet is not at the tag; it is component data. Fetched at 155.0.8059.84:
- Chrome compiles in only CRLSet::BuiltinCRLSet (net/cert/crl_set.cc): sequence 0, holding the SPKI block lists of net/cert/cert_verify_proc_blocklist.inc, which every parsed set also carries. CertVerifyProc's ImplParams start with it (cert_verify_proc.cc).
- The component updater installs the current set later (chrome/browser/component_updater/crl_set_component_installer.cc): a CRX whose signing key hashes to kCrlSetPublicKeySHA256, the component id hfnkpimlhhgieaddgfemjhofmfblmnib (derived from that hash; computed). Its `crl-set` file goes to CertVerifierServiceFactoryImpl::UpdateCRLSet, which parses it and keeps it only when its sequence is higher than the current one (OnCRLSetParsed, services/cert_verifier/cert_verifier_service_factory.cc).

Here:
- **Where it comes from.** The person installs a set: fetched as the component updater fetches it, its CRX3 signature checked against kCrlSetPublicKeySHA256 as ComponentInstaller checks it, and its `crl-set` file stored by content digest with its sequence. An engine run never fetches one: the unconfigured egress default sends only the seed's own loads, and a component update is not a page's act.
- **How it is updated.** Installing again stores a newer set; a downgrade is refused by sequence, as OnCRLSetParsed refuses it.
- **What a verification is given.** The zone gives a session the newest installed set, and BuiltinCRLSet until one is installed, as Chrome holds it until its component arrives. Each flow records the digest it verified with (section 4), so a replayed flow verifies with the same set.
- The network process parses the file (CRLSet::Parse, with base::JSONReader for its header), as the bytes are a parser's input wherever they came from.

## 3. A port of BoringSSL's pki/

The verifier is `host/net_stack/src/pki`, ported file by file from BoringSSL's pki/, with Chromium's net/cert above it. A library for the
job (rustls-webpki 0.103.17 was read) has no certificate policies, no constraints of an anchor and no enforcement of its expiry, no AIA, no
OCSP, no Merkle tree certificates, another way of building paths, and answers with its first error, where Chrome's status and the error it
shows come from the best path that failed.

## 4. Where it runs and where its state lives

### The verifier runs in the sandboxed network process, beside the stack
- Its input is untrusted DER from a server. The trusted zone never decodes an untrusted complex format (CLAUDE.md Architecture).
- Chrome runs CertVerifyProcBuiltin in the network service, inferred from net/ being a network-service component.

### Zone state, carried on the Send and part of the flow's recipe
- **The verification time.** It is an environment value, recorded by API and call like the clock, so a replayed flow verifies at the time it first did.
- **The CRLSet** (Chrome's component-updated CRLSet; where it comes from is in section 2). It is versioned by its sequence number. The zone holds the version a flow saw. The process gets the bytes by content digest, stored once.
- **The CT log list and its log_list_date**: zone state the product ships, a build constant as the Chrome Root Store is. IsLogDataTimely compares the date with the recorded verification time.
  - Where it comes from (fetched): components/certificate_transparency/data/log_list.json at the tag, version 91.11, log_list_timestamp 2026-09-20T13:35:40Z. tools/ct_known_logs_list.mjs fetches its directory pinned by tree id and writes components/certificate_transparency/data/log_list_inc.rs, as Chrome's build runs tools/make_ct_known_logs_list.py into log_list-inc.cc. The zone reads the shipped table and its timestamp.
  - How it is updated: by regenerating the table from a fetched log_list.json, checked with `--check`.
  - Decision: no run-time fetch of the PKI Metadata component (pki_metadata_component_installer.cc, fetched), through which Chrome replaces the list. A component update is a request the browser makes, and the unconfigured egress default sends nothing but the page's own acts.
  - So a stale shipped list answers CT_POLICY_BUILD_NOT_TIMELY, which meets CT requirements, exactly as a Chrome without component updates does. The 70-day rule shows it: the tag's list is timely until 2026-11-29T13:35:40Z.
  - Chrome enables CT only in Google Chrome-branded builds (kCertificateTransparencyAskBeforeEnabling, fetched), and Chrome for Testing is not one (build/config/chrome_build.gni asserts is_chrome_for_testing excludes is_chrome_branded). A CfT oracle row for CT needs that feature enabled (inferred: CfT reads --enable-features as any build does) and a verification time within the list's 70 days.
- **The Chrome Root Store table.** A build constant, generated at the tag (section 2).

### The verify result is returned to the zone on the Reply and cached there
- The result is cert_status, the net error, the verified chain, public_key_hashes, ct compliance and the stapled OCSP result.
- The cache is Chrome's CachingCertVerifier, keyed by RequestParams: chain, hostname, flags, OCSP, SCTs.
- The cache is zone state, so a cache hit is a zone decision recorded with the flow, as the session cache is (docs/net-stack-design.md §3).

### AIA fetching is a send the zone decides
- When the path builder asks CertIssuerSourceAia for a URL, the process suspends verification. The handshake is already waiting on CertificateVerify, so this costs no new state machine.
- It hands the zone a request: http, at most 5 per certificate, a 64 KiB reply cap.
- An AIA fetch is the browser's own act on behalf of the request whose handshake needed it. It inherits that request's egress discriminator and gets no arm of its own in the policy:
  - the unforced run's request is sent;
  - a forced request is recorded and not sent, but for a script, which goes without cookies.
  The zone site that builds it states this.
- The reply comes back as a recorded reply by request identity. Verification resumes from it.
- The process opens no socket for AIA.

### The deadline
- kMaxVerificationTime is Chrome's wall-clock deadline. Here, verification is host work charged in the opcode unit by its input, per the Scheduler section.
- The 60 s deadline is reproduced only as Chrome's observable result: the iteration limit, which is a count, gives the same answer on every host.
- The deadline itself becomes a named residual at its site. Reaching it on a real site would show as kDeadlineExceeded in Chrome where we continue; the oracle in section 5 reads whether any case does.

### Wire placement
- The verdict gates the handshake exactly where BoringSSL's callback does (section 0).
- A refusal is certificate_unknown on the wire, as Chrome sends it. Chrome's callback sets no alert, and its error path goes through OpenSSLPutNetError.

## 5. The oracle

| Corpus | Contents | Use |
|---|---|---|
| BoringSSL pki/testdata (fetched listing) | verify_certificate_chain_unittest (71 entries), path_builder_unittest (14), name_constraints_unittest (108), nist-pkits (PKITS certs and CRLs with pkits_testcases-inl.h), certificate_policies_unittest, crl_unittest, ocsp_unittest, verify_name_match_unittest, verify_signed_data_unittest, parse_certificate_unittest, verify_unittest | Each case names its expected errors. The ported module runs them as Rust tests, with expectations read from the files, not retyped. |
| Chromium net/data at 155.0.8059.84 | ssl/certificates (206 entries, fetched listing), cert_issuer_source_aia_unittest (15), and the chrome_root_store data | Run through CertVerifyProcBuiltin with the expected cert_status and net error from net/cert/cert_verify_proc_unittest.cc, to be fetched with the step that needs it. |
| Differential against Chrome 155 | testing/tls_server_oracle-style rows, a local server per chain, with Chrome for Testing as the reference | Compares the net error Chrome shows with ours per chain: expired, wrong host, SHA-1 intermediate, name-constrained, policy-constrained, CT-missing on a known root (via a test root marked known), AIA-missing intermediate. Real sites come last, as wire_native readings. |
| Gate G4 | A cargo-fuzz target per parser: parse_certificate, parse_name, general_names, name_constraints, certificate_policies, ocsp, crl, SCT list, CRLSet | Added as each lands. |

It holds when:
- every pki/testdata case and net/data case the ported scope covers agrees;
- excluded cases are listed with reasons (for example, client-auth-only cases);
- the differential rows read 0 differences.
