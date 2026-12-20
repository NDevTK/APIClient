# Platform trust anchors: the person's local anchors and distrusts, as Chrome 155 reads them

The product's verifier trusts what Chrome 155.0.8059.84 trusts on the same machine: the Chrome Root Store, and
the platform's locally added anchors and distrusts. This replaces docs/net-stack-verify-design.md §1's
"The local roots are none in this product".

How each claim was obtained:
- **fetched**: Chromium at tag 155.0.8059.84, checked against the tree's git blob ids. The files and their blobs:
  - net/cert/internal/trust_store_nss.cc 38b4b928
  - net/cert/internal/system_trust_store.cc ea8271f8
  - net/cert/internal/trust_store_win.cc 52a9e27d
  - net/cert/internal/trust_store_mac.cc 31a282a4
  - net/cert/internal/platform_trust_store.h 8a03d2c4
- **measured**: Chrome for Testing 155.0.8059.84 on a Linux development box (a fresh
  `HOME` and profile per case, NSS's `certutil` writing the user database).
  - Policies: the box's managed policies are present (the egress CA, the distrusted CAs, ECH off). None of
    them names the test certificates.
  - Profile: one fresh profile per case, and a fresh `HOME`, so `~/.pki/nssdb` is a new softokn database
    holding only the case's certificates. No proxy.
  - Chain: a local P-256 chain, root → intermediate → leaf, for `nss.test`, served by node https on
    127.0.0.1:8443. Chrome reaches it through `--host-resolver-rules`.
  - The verdict is read from the NetLog's CERT_VERIFY_PROC end event for host nss.test.
- **inferred**: marked as inferred.

## 1. What Chrome 155 does on Linux

### Measured

| case | user NSS DB (`certutil -t`) | net_error | cert_status | known root |
|---|---|---|---|---|
| none | — | -202 AUTHORITY_INVALID | 0x4 | false |
| root_C | root `C,,` | 0 | 0 | false |
| root_CT | root `CT,,` | 0 | 0 | false |
| root_email_only | root `,C,` | -202 | 0x4 | false |
| root_p | root `p,,` (distrust) | -202 | 0x4 | false |
| root_C_int_p | root `C,,`, intermediate `p,,` | -202 | 0x4 | false |
| int_C | intermediate `C,,` | 0 | 0 | false |
| leaf_P | leaf `P,,` (trusted peer) | 0 | 0 | false |
| root_C_leaf_p | root `C,,`, leaf `p,,` | -202 | 0x4 | false |

What the table shows:
- Chrome trusts the user database's SSL trust bits.
- A `p` (a terminal record with neither trust bit) distrusts that certificate wherever it sits in the
  path: root, intermediate or leaf. A distrusted certificate reads as AUTHORITY_INVALID.
- Email-only trust is ignored.
- Any certificate can be an anchor.
- A `P` leaf is trusted as a leaf.
- None of these is a known root (is_issued_by_known_root false). So CT is not required for them, and
  static pins do not apply, exactly as for Chrome's local anchors.

### From the code (fetched)

**Which slots.** TrustStoreNSS::GetTrust finds the certificate by exact DER in the default cert DB, then
looks at every slot of every loaded module that holds it (GetAllSlotsAndHandlesForCert walks
SECMOD_GetDefaultModuleList).
- It skips a slot where the certificate is Mozilla-CA-policy provided: PK11_HasRootCerts together with
  CKA_NSS_MOZILLA_CA_POLICY, which are libnssckbi's builtins. Chrome uses the Chrome Root Store instead.
- When every slot holding the certificate is allowed, the NSS-computed trust is used (GetTrustForNSSTrust
  over trustSSL):
  - TERMINAL_RECORD without TRUSTED_CA or TRUSTED is Distrusted.
  - TRUSTED_CA is ForTrustAnchor with EnforceAnchorConstraints and EnforceAnchorExpiry.
  - TRUSTED with TERMINAL_RECORD is ForTrustedLeaf.
  - Both are ForTrustAnchorOrLeaf, with the same enforcement.
- When the certificate is in both a builtin slot and another slot, the trust is computed by hand. The
  allowed slots are walked in module trustOrder. Their CKO_NSS_TRUST objects are matched by
  CKA_CERT_SHA1_HASH, and CKA_TRUST_SERVER_AUTH decides:
  - TRUSTED is a trusted leaf;
  - TRUSTED_DELEGATOR is an anchor with both enforcements;
  - NOT_TRUSTED is distrust;
  - MUST_VERIFY_TRUST and VALID_DELEGATOR are unspecified;
  - TRUST_UNKNOWN is skipped.
- So a person who marks a Mozilla builtin root `p,,` in their database distrusts it.

**Issuers.** SyncGetIssuersOf returns every certificate in the cert DB with the issuer's name
(CERT_CreateSubjectCertList on the raw issuer TLV), trusted or not. That makes untrusted user-DB
intermediates, and the builtins, issuer candidates in path building.

**Composition** (system_trust_store.cc). On Linux, SystemTrustStoreChrome is
TrustStoreCollection[TrustStoreNSS, TrustStoreChrome], with the platform store first.
- IsKnownRoot is the Chrome Root Store alone.
- IsLocallyTrustedRoot is the platform store alone.
- TrustStoreCollection::GetTrust: any store's distrust wins, and otherwise the last store with an
  opinion wins. host/net_stack/src/pki/trust_store_collection.rs already ports this.
- So a local distrust overrides a Chrome Root Store root.
- The override is from the code only. It is not measured: no chain to a real CRS root can be built
  locally.

**Not measured**:
- A distro whose libnssckbi.so is p11-kit-trust (Fedora, RHEL), where locally added system anchors
  (/etc/pki/ca-trust/source/anchors) show up through the root-certs module. Whether p11-kit marks them
  CKA_NSS_MOZILLA_CA_POLICY decides whether Chrome trusts them. The measured box's libnssckbi.so is libnss3's own
  (`dpkg -S`), so the question needs a Fedora runner.

### Windows and macOS (from the code; to be measured on the host-matrix runners)

**Windows** (TrustStoreWin). Its stores are gathered from these locations:
- LOCAL_MACHINE, LOCAL_MACHINE_GROUP_POLICY, LOCAL_MACHINE_ENTERPRISE, CURRENT_USER and
  CURRENT_USER_GROUP_POLICY;
- for each, the ROOT, CA, TrustedPeople and Disallowed stores.

How each store is read:
- ROOT is trust anchor or leaf.
- TrustedPeople is a trusted leaf that must be self-signed.
- Disallowed is distrust.
- CA is issuers only.
- Server-auth use is filtered by the EKU property intersected with the EKU extension
  (IsCertTrustedForServerAuth).

**macOS** (TrustStoreMac, kDomainCacheFullCerts). SecTrustSettingsCopyTrustSettings is read in the user
domain, then the admin domain. The user domain overrides the admin domain, and the system domain is not
read.
- kSecTrustSettingsResultDeny is distrust.
- TrustRoot is an anchor if the certificate is self-signed; TrustAsRoot is an anchor if it is not.
- A settings dictionary is skipped when it is limited to an application, to another policy string, or
  to a policy other than SSL.

## 2. Design: how the zone reads the platform's local anchors

### 2.1 What it reads, and where it lives

**The output.** A platform trust snapshot: how its store matches an issuer's name, and an ordered list of
records, each certificate once. A record holds:
- the certificate's DER;
- GetTrust's answer for it, a bssl CertificateTrust as the OS's store computes it: an anchor, an anchor or leaf,
  or a leaf with their enforcement flags, Distrusted, or Unspecified for a certificate held only as an issuer
  (Windows CA, untrusted NSS DB certificates, macOS keychain intermediates);
- whether SyncGetIssuersOf returns it.

The name match and the issuer flag are separate facts because the three stores differ on them (fetched):
- TrustStoreNSS and TrustStoreWin match the raw issuer TLV byte for byte (CERT_CreateSubjectCertList,
  CERT_FIND_SUBJECT_NAME); TrustStoreMac's sources are CertIssuerSourceStatic, which match normalized names.
- TrustStoreWin leaves Disallowed and TrustedPeople out of its issuer collection (InitializeAllCertsStore), so a
  Disallowed certificate is distrusted but never an issuer.
- TrustStoreNSS parses issuers with default `{}` options, so it drops one whose serial number is invalid, which
  DefaultParseCertificateOptions would accept; its GetTrust still answers for it by DER.

Record order is the OS's order of one subject's issuers. The path builder re-sorts issuers by priority,
self-issuance and validity (SortRemainingIssuers), so the order decides only among issuers of equal validity.

The slot or store class each record came from, for the census, joins the record with the first reader that
writes it (step 3).

A snapshot is identified by the SHA-256 of its bytes (net_stack's cert/internal/platform_trust_snapshot.rs):
the magic `ACPT`, a u16 version, the name match's byte, then per record its trust type, flags and issuer bytes
and its DER as a u64 length and the bytes, little-endian. The bytes are canonical: the parse refuses a
certificate held twice, a record that neither carries trust nor is an issuer, a flag its trust type does not
read, and any tag or length the format does not define, so one snapshot has one encoding. The parse reads no
DER; PlatformTrustStore then refuses a snapshot holding a certificate DefaultParseCertificateOptions rejects.

**Host state.** The snapshot is host state that a flow reads, so it is part of the recipe, like the
CRLSet (verify design §4):
- The zone records which snapshot digest each send verified under.
- The network process receives the bytes by digest, stored once.
- A replay verifies under the recorded snapshot, never under whatever the OS holds now.
- A change to the OS store is a new snapshot. When to re-read is a scheduler-free host policy: at start,
  and on the OS's change notification where one exists (Windows store monitoring, macOS
  kSecTrustSettingsChanged). NSS has no change API (trust_store_nss.cc says so), so on Linux the reader
  re-reads on the host's own start and on the person's request.

**The verifier side** is one platform-neutral component in net_stack: `cert/internal/platform_trust_store.rs`
(PlatformTrustStore), a bssl TrustStore over a snapshot.
- GetTrust is an exact-DER lookup.
- SyncGetIssuersOf returns the issuer records whose subject matches under the snapshot's name match, in record
  order.
- SystemTrustStoreChrome(platform, chrome) replaces create_chrome_only_system_trust_store. The order is
  [platform, chrome], and IsLocallyTrustedRoot reads the platform half, as system_trust_store.cc does.
- Each OS's own trust rules (sections 1.2 and 1.3) are applied by its reader when it writes a record's
  trust. So the verifier has no per-OS branch, and every OS-specific call stays in the platform layer.

### 2.2 The reader: a sandboxed role per OS behind host/sandbox's platform layer

**Why a sandbox.** Reading the store parses formats an untrusted party can write: certificate DER, NSS's
SQLite cert9.db and pkcs11.txt, Windows serialized stores, macOS trust-settings plists. A store is written
by software running as the person, so it is untrusted input, and the trusted zone never decodes it
(CLAUDE.md, the host's architecture). So the reading happens in a new sandbox role, `Role::PlatformTrust`.
- The role is spawned by the zone through host/sandbox, with a backend per OS. The API is one call:
  `apiclient_sandbox::platform_trust::read() -> Snapshot bytes`.
- It has no network and no write access. It answers one request over its channel and exits.
- The zone checks only the framing: lengths and the enum tags. It never parses DER, and it hashes the
  bytes to name the snapshot.
- The network process parses the DER, as it already parses untrusted DER inside its own sandbox. A reader
  parses too where its OS's rule needs a parsed certificate: TrustStoreMac's self-issued test and intermediate
  filter, and TrustStoreNSS's strict issuer parse.

**The established library each OS forces:**
- **Linux: system NSS (libnss3, C), loaded in the reader.** The requirement to read what Chrome reads forces
  it.
  - Chrome's answer depends on every module in the person's NSS configuration: softokn's cert9.db,
    p11-kit-trust, smart-card PKCS#11 modules. It also depends on their trustOrder, and on the
    CKO_NSS_TRUST objects matched by SHA-1.
  - Only NSS loading the same pkcs11.txt reproduces that. No Rust implementation of NSS's module and
    trust-object model exists.
  - Reading cert9.db with SQLite alone would cover only the softokn database. That is narrower, and it
    would also be C.
  - The reader ports TrustStoreNSS's two functions as they are, over NSS calls: GetTrustIgnoringSystemTrust
    and ListCertsIgnoringNSSRoots, plus every subject's certificates for the issuer source.
  - The sandbox is seccomp-bpf and Landlock, read-only. It grants `~/.pki/nssdb`, the module paths
    pkcs11.txt names, and /etc/pki/nssdb where present.
  - A smart-card module needs pcscd's socket. That is a named residual until a census page needs it.
  - Loading a PKCS#11 module runs that module's code. It runs inside this sandbox, which reaches nothing
    but its channel.
- **Windows: crypt32 (the OS's own API):** CertOpenStore over the five locations and four stores in 1.3,
  CertEnumCertificatesInStore, and CertGetEnhancedKeyUsage. It runs in a restricted-token process that may
  read the certificate-store registry keys and files. Whether a lowered token can still read the
  machine's enterprise stores is a probe the host-matrix job runs first.
- **macOS: Security.framework:** SecTrustSettingsCopyCertificates and SecTrustSettingsCopyTrustSettings
  over the user and admin domains. It runs under a Seatbelt profile that allows the mach-lookups trustd
  and securityd need, and nothing else.

No new third-party library is needed: each reader binds the OS's own trust API, which is the established
library Chrome itself calls.

### 2.3 What this changes in what the zone trusts

The product follows Chrome: the person's local anchors and distrusts apply to its sends, because the observed
world must be the one a person on Chrome gets.
- A local interception CA verifies as it does in Chrome. Its chains are not known roots, so CT and static pins
  are skipped for them, as in Chrome.
- Anything able to write the person's trust store can make the product accept its chains: the exposure Chrome
  has, and no more.
- There is no setting that ignores local anchors; it would be a second copy of the rule.
- Chrome's enterprise policy anchors (CACertificates, CADistrustedCertificates) are a different input: they
  reach CertVerifyProc as InstanceParams' additional_trust_anchors and distrusted_certs, configured in the
  zone by the person, not read from the OS.
- Distrust of a Chrome Root Store root through the platform store is code-read (TrustStoreCollection's
  distrust-wins rule), cited at the site, until a host-matrix runner measures it. The p11-kit-trust distros
  are unmeasured (§1).

### 2.4 Order of diffs
1. PlatformTrustStore over a snapshot in net_stack, with SystemTrustStoreChrome[platform, chrome], tested
   with bssl's trust_store_collection rows and with the nine measured rows above as fixtures. It needs no
   OS code.
2. The snapshot's wire format and its place on the Send and in the recipe, by digest.
3. The Linux reader role over NSS, with the measurement harness re-run against the product's verdicts on
   the same nine rows.
4. The Windows and macOS readers, each with its sandbox probe and a host-matrix measurement of Chrome on
   that OS.

Residuals each step leaves:
- smart-card modules;
- p11-kit distros until measured;
- Windows enterprise stores until probed.
