// Asks real Chrome which of many patterns are wrong and with which message, and compares the crate's answers.
//
// Usage: node renderer/regexp/tests/chrome.mjs <chrome> [--patterns <file>]
//   Without --patterns the patterns are every text of up to three pieces of the grammar, alone and inside what gives them
//   another meaning, and random longer ones. With it they are the file's, a JSON list of [pattern, flags].
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const args = process.argv.slice(2);
const chrome = args.shift();
if (!chrome || (args.length && (args[0] !== '--patterns' || args.length !== 2))) throw new Error('usage: chrome.mjs <chrome> [--patterns <file>]');

const LETTERS = [...'ab|()?:*+{}1,2[]^-\\&<>=!kcu08xq/.$dpi'];
const FRAMES = [['', ''], ['[', ']'], ['[^', ']'], ['[a-', ']'], ['(?<a>.)', ''], ['(?<', '>.)'], ['a{', '}'], ['\\u{', '}'], ['\\p{', '}'],
  ['[\\q{', '}]'], ['(?=a)', ''], ['(?<=', ')'], ['(?', ')'], ['[a&&', ']'], ['[a--', ']'], ['(a)\\', '']];
const FRAGMENTS = [...LETTERS, '(?:', '(?=', '(?!', '(?<=', '(?<!', '(?<a>', '(?<b>', '(?i:', '(?-s:', '(?m-i:', '\\k<a>', '\\k<b>', '\\1', '\\2',
  '\\b', '\\B', '\\d', '\\W', '\\p{L}', '\\P{Lu}', '\\p{RGI_Emoji}', '\\p{sc=Grek}', '\\u0061', '\\u{61}', '\\ud83d', '\\ude00', '\u{1F600}',
  '\ud83d', '\\x41', '\\cA', '\\c', '\\07', '\\377', '\\400', '{1,2}', '{2,1}', '{3}', '{0,}', '*?', '+?', '[a-z]', '[^', '[]', '&&', '--', '\\q{ab|c}',
  '\\q{x}', '\\-', '\\/', '\\&', '!!', '\u00e9', '\u4e00', '\n'];

function* patterns() {
  for (const a of ['', ...LETTERS]) for (const b of a ? ['', ...LETTERS] : ['']) for (const c of b ? ['', ...LETTERS] : ['']) {
    for (const [i, [before, after]] of FRAMES.entries()) if (i < 3 || !c) yield before + a + b + c + after;
  }
  // The same texts on every run: a linear congruential generator, and no more random than the choice of fragments needs.
  let seed = 1;
  const below = (n) => (seed = (Math.imul(seed, 1103515245) + 12345) >>> 0, (seed >>> 8) % n);
  for (let i = 0; i < 150000; i++) yield Array.from({ length: 2 + below(9) }, () => FRAGMENTS[below(FRAGMENTS.length)]).join('');
}

const asked = args.length ? JSON.parse(readFileSync(args[1], 'utf8')) : [...patterns()].flatMap((p) => ['', 'u', 'v'].map((f) => [p, f]));
const page = `<!doctype html><script type=module>
const asked = await (await fetch('/asked')).json();
const answers = asked.map(([p, f]) => { try { new RegExp(p, f); return ''; } catch (e) { return e.message; } });
await fetch('/answers', { method: 'POST', body: JSON.stringify(answers) });
</script>`;
let done;
const answers = new Promise((resolve) => { done = resolve; });
const server = createServer((req, res) => {
  if (req.method === 'POST') {
    const body = [];
    req.on('data', (d) => body.push(d)).on('end', () => { res.end(); done(JSON.parse(Buffer.concat(body).toString('utf8'))); });
    return;
  }
  res.setHeader('content-type', req.url === '/asked' ? 'application/json' : 'text/html; charset=utf-8');
  res.end(req.url === '/asked' ? JSON.stringify(asked) : page);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const profile = mkdtempSync(join(tmpdir(), 'regexp-'));
const child = spawn(chrome, ['--headless=new', '--no-sandbox', '--no-proxy-server', `--user-data-dir=${profile}`,
  `http://127.0.0.1:${server.address().port}/`], { stdio: 'ignore' });
const gone = new Promise((r) => child.on('exit', () => r(null)));
const theirs = await Promise.race([answers, gone]);
child.kill();
await gone;
server.close();
rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
if (!theirs) throw new Error('Chrome ended without an answer');

const hex = (s) => Array.from({ length: s.length }, (_, i) => s.charCodeAt(i).toString(16).padStart(4, '0')).join('');
const crate = join(dirname(fileURLToPath(import.meta.url)), '..');
const run = spawnSync('cargo', ['run', '-q', '--release', '--example', 'check'], { cwd: crate, encoding: 'utf8', maxBuffer: 1 << 30,
  input: asked.map(([p, f]) => `${hex(p)}\t${f}\n`).join(''), stdio: ['pipe', 'pipe', 'inherit'] });
if (run.status !== 0) throw new Error(`the crate's run ended with ${run.status}`);
const ours = run.stdout.split('\n').slice(0, -1).map((l) => l.replace(/..../g, (d) => String.fromCharCode(parseInt(d, 16))));
if (ours.length !== asked.length) throw new Error(`${ours.length} answers to ${asked.length} patterns`);

// A pattern that is wrong for one and right for the other is a fault. Two messages that differ are one too, counted apart.
let verdicts = 0, messages = 0;
for (const [i, [p, f]] of asked.entries()) {
  if (ours[i] === theirs[i]) continue;
  const verdict = !ours[i] !== !theirs[i];
  if ((verdict ? ++verdicts : ++messages) > 40) continue;
  const tail = (m) => (m ? m.slice(m.lastIndexOf(': ') + 2) : 'right');
  console.log(`${verdict ? 'VERDICT' : 'message'} /${JSON.stringify(p).slice(1, -1)}/${f}: Chrome ${tail(theirs[i])}, here ${tail(ours[i])}`);
}
const wrong = theirs.filter(Boolean).length;
console.log(`${asked.length} patterns, ${wrong} wrong in Chrome: ${verdicts} other verdicts, ${messages} other messages`);
process.exit(verdicts + messages ? 1 : 0);
