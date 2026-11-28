# APIClient

A spec-compliant concolic web browser. It loads a seed address as a browser would, runs the page's
unmodified bundle on a patched QuickJS over a Lexbor DOM under forced multi-path execution, and produces
the app's API surface (including endpoints the page never calls) and XSS findings proven by firing.

The product is moving to a native host: the host process, its UI, its network and storage, and the
engine instances are C, so that time travel covers the whole product. The previous README described the
Chrome extension, which is deprecated; that text remains in git history.

The rules every change follows are in `CLAUDE.md`. Build with `node engine/build.mjs`.
