// A site for testing/wire_capture.mjs --site: one page whose fetches make a client open new connections to the one
// server after the server closed the last, so a capture shows which connection offers a TLS 1.3 ticket from an
// earlier one (RFC 8446 §4.2.11 Pre-Shared Key Extension), with which psk_key_exchange_modes (§4.2.9), whether
// any ticket is offered twice, and whether a request in another credentials mode, whose connections and
// sessions Chrome keys apart (PrivacyMode in SSLClientSessionCache::Key), offers one. Each reply to a path
// starting /close ends its connection.
//
//   node testing/wire_capture.mjs --chrome <chrome> <out.jsonl> <port> --site testing/tls_resume_site.mjs
"use strict";

export const hosts = ['wire.test'];
export const start = '/';
export const wait = 12000;

const PAGE = `<!doctype html><meta charset=utf-8><title>tls resume</title>
<script>
(async () => {
  const get = async (path, init) => (await fetch(path, init)).text();
  await get('/close-1');
  await get('/after-1');
  await get('/omit', { credentials: 'omit' });
  await get('/close-2');
  await get('/after-2');
  await get('/close-3');
  await get('/after-3');
  await get('/done');
})();
</script>`;

export function reply({ path }) {
  if (path === '/') {
    return { status: 200, headers: [['content-type', 'text/html; charset=utf-8'], ['cache-control', 'no-store']], body: PAGE };
  }
  return { status: 200, headers: [['content-type', 'text/plain'], ['cache-control', 'no-store']], body: 'ok',
           close: path.startsWith('/close') };
}
