/* A published app's files on loopback, and 401 for the rest, as a person without an account finds it. */
import { existsSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, sep } from 'node:path';

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml',
  '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.ico': 'image/x-icon', '.woff2': 'font/woff2', '.woff': 'font/woff', '.wasm': 'application/wasm' };

/* `slowly`: each file comes in so many parts with 50 ms between them. */
async function sends(res, bytes, slowly) {
  const length = Math.ceil(bytes.length / slowly) || 1;
  for (let at = 0; at < bytes.length && !res.destroyed; at += length) {
    if (at) await new Promise((done) => setTimeout(done, 50));
    res.write(bytes.subarray(at, at + length));
  }
  res.end();
}

/* What an address of a request names on the server, or none where it spells nothing: a page asks for `//` and `/%zz` too. */
export const named = (address) => {
  try { return decodeURIComponent(address.split(/[?#]/)[0]); } catch { return undefined; }
};

export const serving = (site, slowly = 1) => createServer((req, res) => {
  const path = named(req.url);
  if (path === undefined) return res.writeHead(400).end();
  let file = join(site, path);
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html');
  if (file.startsWith(site + sep) && existsSync(file)) {
    res.writeHead(200, { 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream' });
    return sends(res, readFileSync(file), slowly);
  }
  return res.writeHead(401, { 'Content-Type': 'application/json' }).end('{"detail":"Not authenticated"}');
});
