/* The compiler's profile for the programs that a person downloads (packages.yml): how often each part of the engine ran on published apps, by which the
 * compiler lays out and inlines (rustc's `-Cprofile-generate` and `-Cprofile-use`). It is made anew for each release, of the revision that is built.
 *
 *   node testing/ci/profile.mjs take <dir>       builds the engine so that it counts, runs each app's solver and visit, and writes <dir>/profile.profdata and
 *                                                <dir>/visits
 *   node testing/ci/profile.mjs compare <dir>    a table of what the profile saves: the visits again by an engine built without it and by one built with it
 *
 * On Linux, as testing/heard.mjs keeps a visit there. testing/ci/same_names.rs says how it serves another system's build. */
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { serving } from '../app_server.mjs';
import { APPS, die, prepared } from '../published_apps.mjs';

/* Whose solver runs, and whose visit: Airflow's ends at once where nobody is signed in. */
const SOLVED = ['airflow', 'open-webui', 'directus'], VISITED = ['open-webui', 'directus', 'nocodb'];
const MILLIONS = 10;
const PROGRAMS = ['apiclient-host', 'apiclient-net-process', 'apiclient-renderer-process'];

const [what, given] = process.argv.slice(2);
if (!['take', 'compare'].includes(what) || !given) die('usage: node testing/ci/profile.mjs take|compare <dir>');
const dir = resolve(given), profile = join(dir, 'profile.profdata');
mkdirSync(join(dir, 'visits'), { recursive: true });

/* Runs a program to its end. */
function run(program, args, env = {}) {
  const begun = Date.now();
  const { status, signal, error, stdout } = spawnSync(program, args, { env: { ...process.env, ...env }, stdio: ['ignore', 'pipe', 'inherit'], encoding: 'utf8', maxBuffer: 1 << 28 });
  if (status !== 0) die(`${program} ${args[0]} ended with ${error?.message ?? signal ?? status}`);
  console.error(`[profile] ${Math.round((Date.now() - begun) / 1000)} s: ${program} ${args.slice(0, 4).join(' ')}`);
  return stdout;
}

const names = join(dir, 'same_names');
/* Builds these with the flags into a directory of their own, whose release directory it answers. */
function build(into, flags, targets) {
  if (!existsSync(names)) run('rustc', ['-O', 'testing/ci/same_names.rs', '-o', names]);
  run('cargo', ['build', '--locked', '--release', ...targets], { CARGO_TARGET_DIR: join(dir, into), RUSTC_WRAPPER: names, RUSTFLAGS: flags });
  return join(dir, into, 'release');
}
const HEARD = ['-p', 'apiclient-renderer-process', '--example', 'heard_renderer'];

if (what === 'take') {
  const raw = join(dir, 'raw');
  const counting = build('counting', `-Cprofile-generate=${raw}`, [...PROGRAMS.flatMap((of) => ['-p', of]), '--bins', '--example', 'heard_renderer', '-p', 'renderer-solver', '--example', 'explore']);
  // What cargo itself ran of it.
  rmSync(raw, { recursive: true, force: true });
  const heard = join(counting, 'examples/heard_renderer');
  run('node', ['testing/apps.mjs', '--explore', join(counting, 'examples/explore'), '--dir', join(dir, 'apps'), '--at', String(MILLIONS), ...SOLVED]);
  for (const name of VISITED) {
    const server = serving(join(prepared(name, join(dir, 'apps')), 'site')), visit = join(dir, 'visits', name);
    await new Promise((done) => server.listen(0, '127.0.0.1', done));
    const address = `http://127.0.0.1:${server.address().port}${APPS[name].page ?? '/'}`;
    const host = spawn('node', ['testing/heard.mjs', counting, heard, visit, address], { stdio: ['ignore', 'ignore', 'inherit'] });
    const code = await new Promise((done) => host.on('close', done));
    if (code !== 0) die(`the visit of ${name} was not kept`);
    server.close();
    server.closeAllConnections();
    run(heard, ['--again', visit]);
  }
  const root = run('rustc', ['--print', 'sysroot']).trim();
  const tool = readdirSync(join(root, 'lib/rustlib'), { recursive: true }).find((of) => of.endsWith('bin/llvm-profdata'));
  if (!tool) die('rustup component add llvm-tools');
  run(join(root, 'lib/rustlib', tool), ['merge', '-o', profile, ...readdirSync(raw).map((of) => join(raw, of))]);
}
if (what === 'compare') {
  const without = join(build('without', '', HEARD), 'examples/heard_renderer');
  const by = join(build('by', `-Cprofile-use=${profile}`, HEARD), 'examples/heard_renderer');
  /* The milliseconds that a visit has of a processor, the middle of so many. */
  const TIMES = 7;
  const spent = (renderer, visit) => {
    const timed = 'TIMEFORMAT="%U %S"; { time "$0" --again "$1" > /dev/null 2>&1; } 2>&1';
    const { status, stdout } = spawnSync('bash', ['-c', timed, renderer, visit], { encoding: 'utf8' });
    if (status !== 0) die(`${renderer} --again ${visit} ended with ${status}`);
    return stdout.trim().split(' ').reduce((sum, of) => sum + Math.round(Number(of) * 1000), 0);
  };
  console.log('| Visit | without a profile, ms | by it, ms | |\n|---|---|---|---|');
  for (const name of readdirSync(join(dir, 'visits'))) {
    const all = [[], []];
    for (let i = 0; i < TIMES; i++) for (const [of, renderer] of [without, by].entries()) all[of].push(spent(renderer, join(dir, 'visits', name)));
    const [plain, used] = all.map((of) => of.sort((a, b) => a - b)[TIMES >> 1]);
    console.log(`| ${name} | ${plain} | ${used} | ${plain ? ((100 * (used - plain)) / plain).toFixed(1) : '-'} % |`);
  }
}
