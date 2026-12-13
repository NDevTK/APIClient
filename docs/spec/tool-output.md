# What the tool produces

This file holds rules moved verbatim from CLAUDE.md, which points here. They bind every change in this area; read this file before working in it.

- Records come in four classes, and only these group them:
  - A plain API record: a request no attacker source roots, or one that can change or reach nothing. A forced call of code the page never ran (an orphan drive) is API learning: it states the logged-out surface, not a security fact.
  - A security-relevant API record: a request whose address, a header or its body an attacker source roots, whether the page sends it unprompted or after the victim's ordinary acts, which its recipe lists exactly as a PoC's acts are, since the attacker induces those acts for a request as for a sink.
  - A request-class finding: a request whose origin an attacker source chooses, as Fetch's own same-origin test decides it. It names no endpoint of the app to learn; any victim act is part of its proof, which is the request observed leaving the engine with the attacker-rooted part.
  - A sink finding: an attacker source reaching a DOM or script sink, proven by firing.
- Every record states computed facts, never a rank: what an attacker source roots, the egress signals (destination, method, credential state, URL-carried authority), the attacker's route and the victim acts it needs, its minimal input class (per attacker source it depends on, the weakest constraint its witness needed from that source: any value, a type, a string domain, or one exact value), and the application state it assumed. The reader filters and sorts by them.
- The API surface covers JavaScript entry points (message handlers, sinks) as well as network requests, and every record carries how it is reached, built and verified exactly as a PoC is: a delivery composed from the domains of every declared source it depends on (URL components, a postMessage's route and data, window.name, the referrer, victim acts), sent through each source's real transform, and verified by re-running to the request or entry point; so the surface states what a given input makes reachable, not only what exists.
- Target JS-heavy app pages. Learning is measured by novel identities and verified records, never by a count that grows with repeats.
