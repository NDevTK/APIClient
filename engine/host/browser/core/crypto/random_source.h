/* core/crypto/random_source.h: the one source of every random value page script can see: ECMAScript §21.3.2.28
 * Math.random ( ), Web Cryptography API §10.1's members and key generation, and the ids the platform calls random
 * (a blob URL's, a navigation API key, a Web Locks client id, a multipart boundary).
 *
 * A draw's bytes are a keyed pseudorandom function of the draw's name: NIST SP 800-108r1 §4.1 "KDF in Counter Mode"
 * over HMAC-SHA-256. The key is this instance's (solver/env_record.h's ENV_RANDOM_KEY), which the zone derives from a
 * secret of the system's for each page a person opens, so nobody without the key can compute a draw, and a path that is
 * run again draws what it drew. Math.random has a key of its own, derived like the other from the instance's: a page
 * shows its numbers freely, and nothing about them bears on the numbers that become keys.
 *
 * A name is the API and the count of its draws on the running flow's path, or, with no flow running, the count of the
 * host's own draws of it: no two draws of one path share a name, in whichever realm of the agent each is made. */
#ifndef ENGINE_HOST_BROWSER_CORE_CRYPTO_RANDOM_SOURCE_H
#define ENGINE_HOST_BROWSER_CORE_CRYPTO_RANDOM_SOURCE_H

#include <stddef.h>
#include <stdint.h>

#include "solver/concolic.h"   /* ConcolicEnvCall, the APIs a path counts its calls of */

/* Fills `out` with the next draw of `api`, one of the random APIs, and answers the draw's count from 1. */
uint32_t random_source_draw(ConcolicEnvCall api, uint8_t *out, size_t n);

/* "Generate a random UUID" (Web Cryptography API §10.1.2 The randomUUID method): the next draw of `api` as the 36
   characters of a version 4 UUID and a NUL. */
#define RANDOM_UUID_SIZE 37
void random_source_uuid(ConcolicEnvCall api, char out[RANDOM_UUID_SIZE]);

/* The form of ENV_RANDOM_KEY: 32 bytes as lower-case hex. NULL when `v` is one, else why not. */
const char *random_key_form(const char *v);
/* ENV_RANDOM_KEY's draw, which no engine makes: a host that states no key is refused, in every build. */
char *random_key_draw(void);

/* Per agent: the two keys derived from the environment record's, before the first realm. */
void random_source_init(void);
void random_source_free(void);
/* The two keys derived from `hex`, of random_key_form's form: random_source_init's one step, and its unit test's. */
void random_source_key(const char *hex);

#endif
