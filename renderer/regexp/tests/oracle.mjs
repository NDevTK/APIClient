// Asks real Chrome and the crate the same questions about patterns, for chrome.mjs and test262.mjs. A question is [pattern,
// flags], what is wrong with the pattern, or [pattern, flags, text, lastIndex], what it matches there.
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

// Runs `work`, an async function's text, on `data` in a page of a fresh Chrome and returns what it returns.
export async function inChrome(chrome, work, data) {
  const page = `<!doctype html><meta charset=utf-8><script type=module>
const answer = await (${work})(await (await fetch('/data')).json());
await fetch('/answer', { method: 'POST', body: JSON.stringify(answer) });
</script>`;
  let done;
  const answer = new Promise((resolve) => { done = resolve; });
  const server = createServer((req, res) => {
    if (req.method === 'POST') {
      const body = [];
      req.on('data', (d) => body.push(d)).on('end', () => { res.end(); done(JSON.parse(Buffer.concat(body).toString('utf8'))); });
      return;
    }
    res.setHeader('content-type', req.url === '/data' ? 'application/json' : 'text/html; charset=utf-8');
    res.end(req.url === '/data' ? JSON.stringify(data) : page);
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const profile = mkdtempSync(join(tmpdir(), 'regexp-'));
  const child = spawn(chrome, ['--headless=new', '--no-sandbox', '--no-proxy-server', `--user-data-dir=${profile}`,
    `http://127.0.0.1:${server.address().port}/`], { stdio: 'ignore', detached: true });
  const gone = new Promise((r) => child.on('exit', () => r(null)));
  const theirs = await Promise.race([answer, gone]);
  // Its helpers go with it, so that nothing writes to the profile any more.
  try { process.kill(-child.pid, 'SIGKILL'); } catch (e) { if (e.code !== 'ESRCH') throw e; }
  await gone;
  server.close();
  rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
  if (!theirs) throw new Error('Chrome ended without an answer');
  return theirs;
}

// Chrome's answers: `''` for a pattern that is right, the bounds of a match, or what an error says.
export const ask = (chrome, questions) => inChrome(chrome, `(questions) => questions.map(([p, f, text, at]) => {
  let re;
  try { re = new RegExp(p, f); } catch (e) { return e.message; }
  if (text === undefined) return '';
  re = new RegExp(p, f.replace(/[dg]/g, '') + 'dg');
  re.lastIndex = at;
  const found = re.exec(text);
  return found ? Array.from(found.indices, (i) => i ? i.join() : '-').join(' ') : 'none';
})`, questions);

// The crate's, in the same words, and `long` for a search it gave up.
export function answer(questions) {
  const hex = (s) => Array.from({ length: s.length }, (_, i) => s.charCodeAt(i).toString(16).padStart(4, '0')).join('');
  const lines = questions.map(([p, f, text, at]) => `${hex(p)}\t${f}${text === undefined ? '' : `\t${hex(text)}\t${at}`}\n`);
  const crate = join(dirname(fileURLToPath(import.meta.url)), '..');
  const run = spawnSync('cargo', ['run', '-q', '--release', '--example', 'check'], { cwd: crate, encoding: 'utf8', maxBuffer: 1 << 30,
    input: lines.join(''), stdio: ['pipe', 'pipe', 'inherit'] });
  if (run.status !== 0) throw new Error(`the crate's run ended with ${run.status}`);
  const ours = run.stdout.split('\n').slice(0, -1);
  if (ours.length !== questions.length) throw new Error(`${ours.length} answers to ${questions.length} questions`);
  return ours.map((l) => (/^([0-9a-f]{4})+$/.test(l) ? l.replace(/..../g, (d) => String.fromCharCode(parseInt(d, 16))) : l));
}

// Compares two answers to each question. A pattern that is wrong for one and right for the other is a fault, and so are two
// matches or two messages that differ.
export function compare(questions, theirs, ours) {
  const wrong = (a) => a.startsWith('Invalid ');
  const count = { verdict: 0, match: 0, message: 0 };
  for (const [i, [p, f, text, at]] of questions.entries()) {
    if (ours[i] === theirs[i]) continue;
    const kind = wrong(ours[i]) !== wrong(theirs[i]) ? 'verdict' : wrong(ours[i]) ? 'message' : 'match';
    if (++count[kind] > 25) continue;
    const said = (a) => (wrong(a) ? a.slice(a.lastIndexOf(': ') + 2) : a || 'right');
    const where = text === undefined ? '' : ` in ${JSON.stringify(text.slice(0, 80))} from ${at}`;
    console.log(`${kind} /${JSON.stringify(p).slice(1, -1)}/${f}${where}: Chrome ${said(theirs[i])}, here ${said(ours[i])}`);
  }
  const matches = theirs.filter((a) => /\d/.test(a) && !wrong(a)).length;
  console.log(`${questions.length} questions, ${theirs.filter(wrong).length} patterns wrong in Chrome, ${matches} matches: ${
    count.verdict} other verdicts, ${count.match} other matches, ${count.message} other messages`);
  return count.verdict + count.match + count.message === 0;
}
