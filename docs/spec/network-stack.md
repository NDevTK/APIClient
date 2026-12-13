# The host's network stack

This file holds rules moved verbatim from CLAUDE.md, which points here. They bind every change in this area; read this file before working in it.

- The host's network stack is its own Rust, ported from the followed Chromium's own sources rather than built on external crates; a cryptographic primitive keeps its crate only where doing better in our own code is hard, and its sends are indistinguishable on the wire from the Chromium version the engine follows (TLS handshake, HTTP/2 settings and frame order, QUIC transport parameters, header order and casing): a site must see the client a person on Chrome would be, so the observed world is the one real users get. Each difference is measured against real Chrome and is a defect.
