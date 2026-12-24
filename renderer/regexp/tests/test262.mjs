// Runs test262's regular expression tests in real Chrome, notes every search they make, and compares the crate's answers.
//
// Usage: node renderer/regexp/tests/test262.mjs <chrome> <test262 directory> [<part of a path>]
//   A test runs with `RegExp.prototype.exec` replaced by one that notes the pattern, its flags, the text and `lastIndex`,
//   which every method and String.prototype's go through. What a test asserts is not looked at: that needs the whole engine.
"use strict";
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { answer, ask, compare, inChrome } from './oracle.mjs';

const [chrome, root, part = ''] = process.argv.slice(2);
if (!root) throw new Error('usage: test262.mjs <chrome> <test262 directory> [<part of a path>]');

const files = [];
const walk = (dir) => readdirSync(join(root, dir), { withFileTypes: true }).forEach((e) => {
  const path = `${dir}/${e.name}`;
  if (e.isDirectory()) walk(path);
  else if (/\.js$/.test(path) && !/_FIXTURE/.test(path) && path.includes(part)) files.push(path);
});
['test/built-ins/RegExp', 'test/built-ins/RegExpStringIteratorPrototype', 'test/built-ins/String/prototype/match', 'test/built-ins/String/prototype/matchAll',
  'test/built-ins/String/prototype/replace', 'test/built-ins/String/prototype/replaceAll', 'test/built-ins/String/prototype/search',
  'test/built-ins/String/prototype/split', 'test/language/literals/regexp', 'test/annexB/built-ins/RegExp', 'test/annexB/language/literals/regexp']
  .forEach(walk);

const harness = (name) => readFileSync(join(root, 'harness', name), 'utf8');
const tests = files.map((path) => {
  const text = readFileSync(join(root, path), 'utf8'), meta = /\/\*---([\s\S]*?)---\*\//.exec(text)?.[1] ?? '';
  const list = (key) => (new RegExp(`${key}:\\s*\\[([^\\]]*)\\]`).exec(meta)?.[1] ?? '').split(',').map((s) => s.trim()).filter(Boolean);
  const includes = [...list('includes'), ...(/includes:\s*\n((?:\s*- .*\n)+)/.exec(meta)?.[1].match(/[\w.]+\.js/g) ?? [])];
  return { path, text, includes, raw: list('flags').includes('raw') || /negative:/.test(meta), strict: list('flags').includes('onlyStrict') };
});

// Each test runs in a frame of its own; a question is noted once.
const notes = `async (tests) => {
  const asked = new Set(), ran = [];
  for (const { path, script } of tests) {
    const frame = document.createElement('iframe');
    document.body ?? document.documentElement.append(document.createElement('body'));
    document.body.append(frame);
    const world = frame.contentWindow, { RegExp: R } = world;
    const exec = R.prototype.exec, source = Object.getOwnPropertyDescriptor(R.prototype, 'source').get, inside = new world.WeakMap();
    const FLAGS = { d: 'hasIndices', g: 'global', i: 'ignoreCase', m: 'multiline', s: 'dotAll', u: 'unicode', v: 'unicodeSets', y: 'sticky' };
    const has = Object.entries(FLAGS).map(([l, n]) => [l, Object.getOwnPropertyDescriptor(R.prototype, n).get]);
    R.prototype.exec = function (text) {
      try {
        const flags = has.filter(([, get]) => get.call(this)).map(([l]) => l).join('');
        const at = /[gy]/.test(flags) ? Object.getOwnPropertyDescriptor(this, 'lastIndex').value : 0;
        if (typeof text === 'string' && Number.isInteger(at) && at >= 0 && at <= text.length) {
          asked.add(JSON.stringify([source.call(this), flags, text, at]));
        }
      } catch {}
      return exec.call(this, text);
    };
    let threw = '';
    world.addEventListener('error', (e) => { threw = e.message; e.preventDefault(); });
    const element = world.document.createElement('script');
    element.text = script;
    world.document.documentElement.append(element);
    ran.push([path, threw]);
    frame.remove();
  }
  return { asked: [...asked].map((q) => JSON.parse(q)), ran };
}`;

let same = true, asked = 0, ran = 0, threw = 0;
const seen = new Set();
const runnable = tests.filter((t) => !t.raw);
for (let i = 0, size; i < runnable.length; i += size) {
  size = runnable[i].path.includes('/property-escapes/generated/') ? 3 : 25;   // each of those searches megabytes of text
  const batch = runnable.slice(i, i + size).map(({ path, text, includes, strict }) => ({ path,
    script: `${strict ? '"use strict";\n' : ''}${['assert.js', 'sta.js', ...includes].map(harness).join('\n')}\n${text}` }));
  const result = await inChrome(chrome, notes, batch);
  ran += result.ran.length;
  threw += result.ran.filter(([, message]) => message).length;
  const questions = result.asked.filter((q) => { const key = createHash('sha256').update(JSON.stringify(q)).digest('base64'); return !seen.has(key) && seen.add(key); });
  asked += questions.length;
  if (!questions.length) continue;
  const answers = answer(questions);
  if (answers.includes('long')) console.log(`${answers.filter((a) => a === 'long').length} searches too long to finish`);
  const kept = questions.filter((_, j) => answers[j] !== 'long');
  same = compare(kept, await ask(chrome, kept), answers.filter((a) => a !== 'long')) && same;
}
console.log(`${tests.length} tests, ${ran} run in Chrome, of which ${threw} threw with exec replaced, ${tests.length - ran} not run for they are syntax errors or raw; ${
  asked} searches: ${same ? 'every answer is the same' : 'answers differ'}`);
process.exit(same && asked ? 0 : 1);
