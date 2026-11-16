/* The request class's breakout: an address whose scheme and host the attacker's bytes decide, derived from
 * the request a real run handed the engine, with a locator standing where those bytes landed.
 *
 * The context is a URL §4.4 "URL parsing" state: the state the basic URL parser is in when its pointer reaches
 * the locator, read with core/url's own parser (url_prefix_state) over the bytes before it, resolved against
 * the document's base. The breakout is the shortest input that state's transitions carry to a host the
 * attacker owns (concolic_attacker_site(), or a name under it). A state past the authority decides the host, so it
 * has no breakout, and the search parks.
 *
 * The witness carries the base beside the request's input, because a relative input's parse depends on it and
 * the derivation runs where no realm is at hand. */
#ifndef ENGINE_HOST_SOLVER_SOLVE_URL_H
#define ENGINE_HOST_SOLVER_SOLVE_URL_H

#include "solver/solve_filter.h"

/* The context probe injected at the source. ASCII alphanumeric, so it moves no §4.4 state and survives every
   percent-encode set unchanged. */
#define SOLVE_URL_LOCATOR "apiclientaddress"

/* The witness for one observed request: `base` (the document base URL the input resolves against) and
   `input` (the address bytes the page handed the request, before parsing), composed into one owned string. */
char *solve_url_witness(const char *base, const char *input);

typedef void (*SolveUrlEmit)(void *user, const char *breakout);
/* Derive the breakouts for one witness and hand each one `d` delivers to `emit`. Returns how many were
   emitted. A witness without the locator emits nothing (the probe did not reach this request). */
int solve_url_breakouts(const char *witness, const SolveDelivered *d, SolveUrlEmit emit, void *user);
/* The script class's breakouts: the same addresses with the witness as their path, the program the attacker's
   server serves at that path (its virtual origin's rule: a path that is a witness is answered with that witness
   as JavaScript). The fire is that program, loaded by the page's own script fetch, posting the marker. */
int solve_url_script_breakouts(const char *witness, const SolveDelivered *d, SolveUrlEmit emit, void *user);

/* The navigation class's context probe, distinct from the request class's so each probe is routed to its own
   derivation. ASCII alphanumeric for SOLVE_URL_LOCATOR's reason. */
#define SOLVE_NAV_LOCATOR "apiclientnavigate"

/* Derive the breakouts of a navigation (a `location` or `href` write) from one witness in solve_url_witness's
   form, holding SOLVE_NAV_LOCATOR where the attacker's bytes landed. A navigation runs script only for a
   `javascript:` URL (HTML §7.4.2.3.2), so the context is the §4.4 state at the locator: at scheme start the
   attacker's bytes are the scheme, in the scheme state they complete one the buffer begins, and past it under the
   `javascript` scheme they are in the script source, whose ECMAScript §12 state solve_js derives. Any other state
   has decided another scheme, so it has no breakout and the search parks. Hands each one `d` delivers to `emit`
   and returns how many. `*why` is set to the context that has none (a static token: `scheme-decided`,
   `scheme-not-javascript`, `script-no-escape`), or NULL where the context has one. */
int solve_url_nav_breakouts(const char *witness, const SolveDelivered *d, SolveUrlEmit emit, void *user,
                            const char **why);

#endif
