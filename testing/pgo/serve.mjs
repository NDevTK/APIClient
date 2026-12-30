// serve.mjs <directory> <port>: the files of an app, and 401 for whatever else it asks
import { existsSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, resolve, sep } from 'node:path';
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.woff2': 'font/woff2', '.woff': 'font/woff' };
const dir = resolve(process.argv[2]);
createServer((q, r) => {
  let f = join(dir, decodeURIComponent(new URL(q.url, 'http://a.t').pathname));
  if (existsSync(f) && statSync(f).isDirectory()) f = join(f, 'index.html');
  if (f.startsWith(dir + sep) && existsSync(f)) { r.writeHead(200, { 'content-type': TYPES[extname(f)] ?? 'application/octet-stream' }); return void r.end(readFileSync(f)); }
  r.writeHead(401, { 'content-type': 'application/json' }).end('{"detail":"Not authenticated"}');
}).listen(Number(process.argv[3]), '127.0.0.1');
