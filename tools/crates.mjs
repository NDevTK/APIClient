#!/usr/bin/env node
// The directories at the top that hold this project's crates, which Cargo.toml's list of members names. Who has something to do with all of the
// program's source asks here.
//
//   node tools/crates.mjs        prints them in one line
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

/** Those of the checkout at `root`. */
export function crates(root = join(dirname(fileURLToPath(import.meta.url)), '..')) {
  const [, members] = /^members = \[([^\]]*)\]/m.exec(readFileSync(join(root, 'Cargo.toml'), 'utf8'));
  return [...new Set([...members.matchAll(/"([^"/]+)[^"]*"/g)].map(([, name]) => name))].sort();
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) console.log(crates().join(' '));
