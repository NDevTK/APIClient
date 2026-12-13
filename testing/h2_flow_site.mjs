// A site for testing/wire_capture.mjs --site: one page whose load sends a request body and reads a response body
// larger than every HTTP/2 flow-control window a client opens, so a capture shows the frame order around a
// request body (RFC 9113 §8.1 HTTP Message Framing), the client's WINDOW_UPDATE schedule (§6.9 WINDOW_UPDATE),
// and how two concurrent request bodies of different priorities share the connection.
//
//   node testing/wire_capture.mjs --chrome <chrome> <out.jsonl> <port> --site testing/h2_flow_site.mjs
//   node testing/wire_capture.mjs <port> <out.jsonl> --site testing/h2_flow_site.mjs   (for another client)
"use strict";

export const hosts = ['wire.test'];
export const start = '/';
export const wait = 15000;

// The request body and the response body, in bytes. 20 MiB exceeds Chrome's connection window (15 MiB) and
// its stream window (6 MiB) more than once.
export const POST_BYTES = 100000;
export const BIG_BYTES = 20 * 1024 * 1024;

const PAGE = `<!doctype html><meta charset=utf-8><title>h2 flow</title>
<script>
(async () => {
  await (await fetch('/upload', { method: 'POST', body: 'x'.repeat(${POST_BYTES}) })).text();
  const n = (await (await fetch('/big')).arrayBuffer()).byteLength;
  await Promise.all([fetch('/up-low', { method: 'POST', body: 'l'.repeat(${POST_BYTES * 2}), priority: 'low' }),
                     fetch('/up-high', { method: 'POST', body: 'h'.repeat(${POST_BYTES * 2}), priority: 'high' })]);
  await fetch('/done?' + n);
})();
</script>`;

export function reply({ method, path }) {
  if (path === '/') return { status: 200, headers: [['content-type', 'text/html; charset=utf-8']], body: PAGE };
  if (path === '/big') {
    return { status: 200, headers: [['content-type', 'application/octet-stream']], body: 'b'.repeat(BIG_BYTES) };
  }
  return { status: 200, headers: [['content-type', 'text/plain']], body: method + ' ok' };
}
