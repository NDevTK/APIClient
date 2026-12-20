/* Web Cryptography API §10 Crypto interface, and the Window member that answers with one.
 *
 *   partial interface mixin WindowOrWorkerGlobalScope {
 *     [SameObject] readonly attribute Crypto crypto;
 *   };
 *
 *   [Exposed=(Window,Worker)]
 *   interface Crypto {
 *     [SecureContext] readonly attribute SubtleCrypto subtle;
 *     ArrayBufferView getRandomValues(ArrayBufferView array);
 *     [SecureContext] DOMString randomUUID();
 *   };
 *
 * §10.2.1 The subtle attribute: "The subtle attribute provides an instance of the SubtleCrypto interface which
 * provides low-level cryptographic primitives and algorithms."
 *
 * WHY THIS IS ITS OWN FILE AND NOT PART OF THE ALGORITHM SURFACE. §10 is a two-member door and §14 is the
 * surface behind it; they are separate interfaces with separate exposure conditions (`Crypto` is exposed
 * everywhere and `subtle` is `[SecureContext]`), and the whole content of this component is object identity —
 * which object a realm answers `crypto` with, and which object that one answers `subtle` with. Folding it into
 * the algorithms would put a realm's identity question inside a file about hashing.
 *
 * WHAT §10.1 RETURNS, AND WHY IT IS A REPRODUCIBLE STREAM RATHER THAN ENTROPY. This paragraph used to say the
 * question was open and name three candidate answers — a deterministic stream, a concolic with no example, and
 * a fixed value. They are not three tastes; two of them are refuted by rules this project already holds, and
 * the argument is written out here because a value a solver INVENTS is exactly the thing §RUN, DON'T MATCH
 * exists to stop, so an unargued choice would be indistinguishable from one.
 *
 * NOT A CONCOLIC WITH NO EXAMPLE. §Headless is not valueless reserves opacity for the UNKNOWABLE — attacker
 * input and server-injected absent state — and says in as many words that it is never for "there is no
 * device". Random bytes are neither: no attacker chooses them and no server injects them, and what is missing
 * here is an entropy DEVICE, which is that excluded case exactly. The cost is not only fidelity. A
 * domain-carrying value FORKS control flow, so `if (buf[0] & 1)` would fork a world per bit of a nonce nobody
 * can steer — unbounded forking that reaches no attacker-reachable code while outranking work that would. And
 * an endpoint key built from an opaque nonce degrades to a SHAPE, losing the @H example for a value the page
 * COMPUTED, which is the one case §@H says must stay concrete.
 *
 * NOT A FIXED VALUE. Two failures, and both LOSE code paths rather than merely being unfaithful. §10.1.2's
 * UUID is an IDENTITY — bundles use one as a Map key, a request id, a list key — so a constant collapses N
 * distinct objects into one, and the flows that would have explored the Nth never exist. That is a
 * TRUNCATION, which §NO BOUNDS forbids by name. And a zero fill makes the ordinary rejection-sampling loop
 * `do { crypto.getRandomValues(b) } while (!b[0])` non-terminating — which this engine has no watchdog to cut
 * and must not grow one.
 *
 * SO: A REPRODUCIBLE STREAM, and the reason is the SCHEDULER rather than taste. §Time-travel resume's razor
 * says a resume that is not byte-identical is a CAP; an entropy source makes byte-identical resume impossible
 * BY CONSTRUCTION, because the same parked flow resumed tomorrow draws different bytes and takes a different
 * arm. Determinism is not a convenience here — it is what makes a snapshot a continuation. §Testing's solver
 * differential then wants one document under several schedules to emit the SAME findings, and a real RNG fails
 * that gate at random, which would destroy the only oracle the solver's own semantics have. What comes back is
 * still a REAL value in §Headless's sense: well-formed, distinct per call, carrying §10.1.2's version and
 * variant bits, so a bundle's UUID-shaped regex matches here exactly as it does in Chrome.
 *
 * THESE BYTES ARE NOT SECRET AND NO FINDING MAY REST ON THEIR UNPREDICTABILITY. A PoC that depends on
 * PREDICTING a value from here does not reproduce — the real page gets real entropy — so a draw from this
 * stream is never a solved value for an attacker-supplied slot. The generator is a counter mixer standing in
 * for a device, and it is NOT §Bind before build's banned hand-rolled crypto for that reason: it is not
 * cryptography, and it is not offered as any.
 *
 * A draw is named by its API (CryptoDraw) and that API's count of earlier draws, and its bytes are a function of
 * the name, so a build that draws differently elsewhere (at a realm's install, or another key length) names
 * every page draw alike. The counts are per realm, behind a class opaque, and each is captured at its mutation
 * (solver/cow.h): two arms of a fork draw from the counts the fork was taken at, and a context switch restores
 * them. Held in a module static they would answer every document's question with one counter.
 *
 * EVERY REALM'S STREAM STARTS AT THE SAME PLACE, AND THAT IS A CHOSEN TRADE RATHER THAN AN OVERSIGHT. Seeding
 * realms apart needs something realm-distinct, and the only such thing available is a creation ORDINAL — but
 * realms are created per FLOW, so that ordinal is a function of the SCHEDULE, and the finding set would become
 * schedule-dependent, failing the differential gate this engine's semantics are checked by. Schedule
 * independence is worth more than cross-realm distinctness: what it gives up is two DOCUMENTS drawing the same
 * first UUID, and what it keeps is distinctness WITHIN one document, which is where a page's own Map lives.
 *
 * IDENTITY IS PER REALM, and that is what `[SameObject]` means here: §3.7 gives every realm its own interface
 * prototype objects, a C member answers in the realm that DEFINED it (js_call_c_function takes `ctx` from the
 * function object), so a Crypto held in a module static would answer every document's `crypto === crypto` out
 * of whichever realm built it first. It is held in core/realm.h's per-realm value slot instead, built eagerly
 * with the realm rather than on the first read — a lazy build would place the object inside whichever FLOW
 * touched it first and each arm of a fork would get a private `crypto`. */
#ifndef ENGINE_HOST_BROWSER_CORE_CRYPTO_CRYPTO_H
#define ENGINE_HOST_BROWSER_CORE_CRYPTO_CRYPTO_H

#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"

/* The APIs that draw from a realm's stream, each counting its own draws. */
typedef enum {
    CRYPTO_DRAW_RANDOM_VALUES,   /* §10.1.1 getRandomValues */
    CRYPTO_DRAW_RANDOM_UUID,     /* §10.1.2 randomUUID */
    CRYPTO_DRAW_AES_KEY,         /* §29.4.3 Generate Key, step 3's key material */
    CRYPTO_DRAW_CLIENT_ID,       /* HTML's environment id, drawn at a realm's install (core/locks) */
    CRYPTO_DRAW_NAVIGATION_ID,   /* PERFORMANCE TIMELINE §2's current navigation id, drawn at a Window
                                    realm's install (core/timing/performance_entry.c) */
    CRYPTO_DRAW_N
} CryptoDraw;

/* Declared ONCE PER AGENT; the per-realm install registers itself through core/realm.h. */
void crypto_init(JSContext *ctx);
void crypto_free(void);

/* §10.1's STREAM, REACHED FROM A SIBLING INTERFACE RATHER THAN FROM A MEMBER OF THIS ONE.
 *
 * §14.3.6's generateKey runs on a SubtleCrypto and its algorithm steps say to generate key material —
 * Web Cryptography §29.4.3 "Generate Key" step 3 is "Generate an AES key of length equal to the length member
 * of normalizedAlgorithm" — so the one source this agent has must be reachable from outside §10's own members.
 *
 * IT DRAWS THROUGH THE SAME OBJECT THE `crypto` GETTER LATCHES ON, WHICH IS THE WHOLE OF WHY THIS IS AN ENTRY
 * AND NOT A SECOND HELPER. The draw position lives on the realm's Crypto and is captured against THAT object,
 * so a second source latched anywhere else would give the two members two streams: two flows forked above a
 * `generateKey` would then mint byte-identical key material where a rewound-and-replayed execution must see
 * the position the FORK was taken at. That is a solver defect and not a cryptographic one, which is exactly
 * why it has to be stated here rather than discovered — it shows as two arms nothing downstream of the key can
 * tell apart, never as a wrong ciphertext.
 *
 * `out` receives `n` bytes, the next draw of `draw`, whose count advances by one. The stream is a counter mixer
 * standing in for a device and everything the paragraphs above say about what must never rest on it holds here
 * unchanged: this is reproducible by construction, so a key drawn from it is a key a replay reproduces. */
void crypto_random_bytes(JSContext *ctx, CryptoDraw draw, uint8_t *out, size_t n);

#endif
