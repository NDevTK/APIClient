// Every test of the browser's window that this directory has, testing/window_*_native.mjs and window_native.mjs, and what the solver sends beside a
// visit, solving_sends_native.mjs, several at a time, each with a host and a profile of its own. A new one is run from the day that it is there. One
// that takes the screen from all others comes last and alone.
//
//   node testing/window_tests.mjs --host <apiclient-host> [--chrome <Chrome's binary>] [--at-once <2>] [--only <name,name>] [--most <900 seconds>]
//
// Three things come of one: it passes, it is red (host_watch.mjs says where one stood that did not come to its end), or it says why it cannot run here
// (`notRun` of host_session.mjs), which is counted apart. It ends with how many there were of each, for GitHub as an annotation too, which
// testing/ci/results_site.mjs reads, and is red where one is.
"use strict";
import { spawn } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { NOT_RUN, hostArguments } from './host_session.mjs';

const args = hostArguments('window_tests.mjs', ['host'], " [--chrome <Chrome's binary>] [--at-once <2>] [--only <name,name>] [--most <900 seconds>]");
const directory = dirname(fileURLToPath(import.meta.url)), only = args.only?.split(',');
const all = readdirSync(directory).map((file) => /^(window(?:_\w+)?|solving_sends)_native\.mjs$/.exec(file)?.[1]).filter((name) => name && (!only || only.includes(name)));
if (!all.length) { console.log('no test has such a name'); process.exit(2); }
/* The most that one takes on a machine that has others beside it. */
const most = Number(args.most ?? 15 * 60);
const given = ['host', 'chrome'].flatMap((name) => (args[name] ? [`--${name}`, args[name]] : []));

/** Of a process of Linux and of those under it: what each is, in which state, and what of the system it waits in. It asks none of them. */
function stands(pid, depth = 1) {
  const read = (file) => { try { return readFileSync(`/proc/${pid}/${file}`, 'latin1').trim(); } catch { return ''; } };
  const threads = (() => { try { return readdirSync(`/proc/${pid}/task`); } catch { return []; } })();
  const waits = threads.map((of) => `${read(`task/${of}/comm`)} ${/\) (\S)/.exec(read(`task/${of}/stat`))?.[1] ?? '?'} in ${read(`task/${of}/wchan`) || '?'}, call ${read(`task/${of}/syscall`).split(' ')[0] || '?'}`);
  const under = threads.flatMap((of) => read(`task/${of}/children`).split(' ').filter(Boolean));
  const own = `${'  '.repeat(depth)}${pid} ${read('cmdline').replaceAll('\0', ' ').slice(0, 160)}: ${waits.slice(0, 12).join('; ')}`;
  return [own, ...under.flatMap((of) => stands(of, depth + 1))];
}

const runs = (name) => new Promise((done) => {
  const began = Date.now(), test = spawn(process.execPath, ['--import', pathToFileURL(join(directory, 'host_watch.mjs')).href, join(directory, `${name}_native.mjs`), ...given], { stdio: ['ignore', 'pipe', 'pipe', 'ipc'] });
  let said = '';
  test.stdout.on('data', (of) => { said += of; });
  test.stderr.on('data', (of) => { said += of; });
  // It says where it stands (host_watch.mjs), where it is not so that it hears nothing.
  const late = setTimeout(() => {
    said += `\nit was ended after ${most} seconds, and stood here:\n`;
    const before = said.length;
    test.send('where');
    // One that does not even answer is looked at from outside.
    setTimeout(() => { if (said.length === before) said += `  it does not answer:\n${stands(test.pid).join('\n')}\n`; }, 3000);
    setTimeout(() => test.kill('SIGKILL'), 5000);
  }, most * 1000);
  test.on('close', (code) => {
    clearTimeout(late);
    done({ name, said, came: { 0: 'passed', [NOT_RUN]: 'not run' }[code] ?? 'red', seconds: Math.round((Date.now() - began) / 1000) });
  });
});

const LAST = 'window_away', came = [];
const goes = (waits, atOnce) => Promise.all(Array.from({ length: atOnce }, async () => {
  for (let name; (name = waits.shift());) {
    const of = await runs(name);
    came.push(of);
    const lines = of.said.trim().split('\n');
    const more = { 'passed': [], 'not run': lines.slice(-1), 'red': lines.filter((line) => !/^ *PASS|chrome_launch/.test(line)).slice(0, 150) }[of.came];
    // What a test measured is said, whatever came of it.
    lines.filter((line) => line.startsWith('::notice')).forEach((line) => console.log(line));
    console.log([`${of.came.toUpperCase()} ${name} (${of.seconds} s)`, ...more.map((line) => `    ${line.slice(0, 1000)}`)].join('\n'));
  }
}));
await goes(all.filter((name) => name !== LAST), Number(args['at-once'] ?? Math.max(1, availableParallelism() >> 1)));
await goes(all.filter((name) => name === LAST), 1);
const names = (which) => came.filter((of) => of.came === which).map((of) => of.name).sort();
const [passed, red, not] = ['passed', 'red', 'not run'].map(names);
const sum = `${passed.length} passed, ${red.length} red${red.length ? ` (${red.join(', ')})` : ''}, ${not.length} not run${not.length ? ` (${not.join(', ')})` : ''}, of ${all.length}`;
console.log(sum);
if (process.env.GITHUB_ACTIONS) console.log(`::notice title=Tests of the window::${sum}`);
process.exit(red.length ? 1 : 0);
