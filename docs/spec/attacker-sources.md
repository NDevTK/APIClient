# Attacker sources, values and discovery

This file holds rules moved verbatim from CLAUDE.md, which points here. They bind every change in this area; read this file before working in it.

- Each attacker source carries its real browser constraints (origin forgeability, per-component percent-encoding). Deliver candidates through the source's real transform.
- The attacker sets only the URL (its components), `window.name`, `postMessage` from a window it can reach under COOP and framing, `document.referrer` as Referrer Policy derives it from the attacker page's own URL and policy, and the victim's ordinary interaction (clicks, typing, drops, scrolls, close requests); forcing any of them never skips a rule the browser applies on the way. Storage, cookies and other app state are forked to explore code, but a PoC that depends on them includes every link of the chain back to one of those sources, the app's own write included; without it the result is a precondition, not a PoC.
- Run, don't match: values are computed by QuickJS, never pattern-matched. Absent injected app state is symbolic; app-owned resources are loaded and executed; config loaded for examples still forks branches.
- Active discovery from the learning document, CORS-bounded and one per endpoint. Static assets are not endpoints.
- A request carries the provenance of its values (observed, derived, forced) and its reply inherits it; forced replies are never merged into observed data. A request whose address the attacker can steer to an origin it owns, as Fetch's own same-origin test decides it, has a forced reply carrying the address's provenance and the CORS headers the attacker's server writes; a fetch pinned to the document's origin reaches no attacker bytes.
- Passive discovery (the observed world's own traffic, the person's browsing included, as the host's egress observes it) is shown beside the solver's surface, never merged into its results. A seed is an address, never fetched bytes.
