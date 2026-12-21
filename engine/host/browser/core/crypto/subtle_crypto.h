/* Web Cryptography API §14 "SubtleCrypto interface": one object per realm, whose digest, sign, verify, encrypt,
   decrypt, importKey, exportKey and generateKey are performed, each a step machine (subtle_crypto.c). HMAC and
   AES-GCM are the registered algorithms, with the four SHA functions for digest.

   An algorithm that is not registered is a NotSupportedError, which §18.5.1 allows for any algorithm.

   Named residual. Not covered: deriveKey, deriveBits, wrapKey and unwrapKey, which are not installed. None of
   them waits for a primitive. HKDF (§33.4.1) and PBKDF2 (§34.4.1) derive bits with the MAC of FIPS 198-1, which
   hmac.h has, and wrapKey falls back to encrypt and exportKey (§14.3.11), which AES-GCM has. Next diff builds:
   importKey rows for HKDF and PBKDF2, their derive bits operations, and the two methods over them. Absence
   shows as: a TypeError where a page calls `crypto.subtle.deriveBits`.

   Named residual. Not covered: the other algorithms. AES-CTR needs only the cipher that core/crypto/aes.h has,
   AES-CBC and AES-KW need its inverse too, and the RSA and elliptic curve ones need bignum and field
   arithmetic. Next diff builds: AES-CTR and AES-CBC as registered rows. Absence shows as: a NotSupportedError
   from importKey for "AES-CBC". */
#ifndef ENGINE_HOST_BROWSER_CORE_CRYPTO_SUBTLE_CRYPTO_H
#define ENGINE_HOST_BROWSER_CORE_CRYPTO_SUBTLE_CRYPTO_H

#include "quickjs.h"

/* Once per agent; subtle_crypto_init declares the per-realm install through core/realm.h. */
void subtle_crypto_init(JSContext *ctx);
void subtle_crypto_free(void);

/* This realm's SubtleCrypto, which §10.2.1's `subtle` answers with on every read (owned). */
JSValue subtle_crypto_object(JSContext *ctx);

#endif
