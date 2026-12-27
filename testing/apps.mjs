/* How much of an app's API the solver learns logged out, against what the app's own archive says of it: published apps whose front end is
 * built and whose server states its endpoints, each explored as from a server that gives its files to anyone and refuses the rest with 401.
 *   node testing/apps.mjs --explore <program> --dir <directory> [--at 20,60,200] [--memory <MB>] [--defaults] [--list] [<app>...]
 * <program> is the solver's example `explore`, and <directory> keeps the archives, each fetched once, and what each run said. A run is as
 * long as the last of --at, in millions of units of work, and is read at each. Of the endpoints that the server states:
 *   in scripts   those whose path and method the front end's files spell, the most that a run can come to
 *   named        those that a request of some path goes to, its method and its path
 *   usable       those of them with an example for each unknown of one such request
 *   wrong        requests to the app's API that no endpoint takes: another path, or the path with another method
 * Of those in scripts that the run did not come to, by where they are spelled:
 *   called       some path called the function, and did not come to the request
 *   not called   the file came, and no path called the function
 *   not come     no path had the file
 * With --defaults the app's files are given to the visit alone, as the product does where nobody allowed more: a request of a forced path, for
 * a further file of the app too, is recorded and not sent. --list names each of them, and the wrong ones. */

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';

const die = (said) => { console.error('[apps] ' + said); process.exit(2); };

const METHODS = ['get', 'post', 'put', 'patch', 'delete'];

/* The endpoints of an OpenAPI file in YAML as FastAPI writes it: a path at two spaces, a method at four. */
function ofOpenApi(file) {
  const all = [];
  let path = null;
  for (const line of readFileSync(file, 'utf8').split('\n')) {
    if (/^\S/.test(line)) path = null;
    const at = /^ {2}(\/.*):$/.exec(line);
    if (at) path = at[1];
    const method = /^ {4}([a-z]+):$/.exec(line);
    if (path && method && METHODS.includes(method[1])) all.push([method[1].toUpperCase(), path]);
  }
  if (!all.length) die(`${file} states no endpoint`);
  return all;
}

/* The endpoints of a FastAPI program by its decorators: a file's `router`, under the prefix that who includes it gives it. */
function ofFastApi(root) {
  const all = [];
  const read = (file, name, prefix) => {
    const text = readFileSync(file, 'utf8');
    const decorated = new RegExp(`^@${name}\\.(${METHODS.join('|')})\\(\\s*(['"])(.*?)\\2`, 'gm');
    for (const [, method, , path] of text.matchAll(decorated)) all.push([method.toUpperCase(), prefix + path]);
    const included = new RegExp(`^ *${name}\\.include_router\\(\\s*(\\w+?)(?:\\.router|_router)(?:, prefix=(['"])(.*?)\\2)?`, 'gm');
    for (const [, module, , under] of text.matchAll(included)) {
      const places = [join(root, 'routers', `${module}.py`), join(root, 'routers', module, '__init__.py'), join(dirname(file), `${module}.py`)];
      const place = places.find((of) => existsSync(of));
      if (place && place !== file) read(place, 'router', prefix + (under ?? ''));
    }
  };
  read(join(root, 'main.py'), 'app', '');
  if (!all.length) die(`${root} states no endpoint`);
  return all;
}

/* The endpoints of an OpenAPI file in JSON. */
function ofJson(file) {
  const { paths } = JSON.parse(readFileSync(file, 'utf8'));
  return Object.entries(paths).flatMap(([path, of]) => METHODS.filter((method) => of[method]).map((method) => [method.toUpperCase(), path]));
}

/* Each app: its archives, by their addresses and SHA-256, with the parts of each that are wanted; the site as its server gives it, made in
 * `site` of what they hold; where its page is, if not at the root; its endpoints; and which paths are of its API. */
const APPS = {
  'open-webui': {
    archives: [[
      'https://files.pythonhosted.org/packages/06/c0/fdead379a6be2bb2a9b3af4ac1d6486e58af909b8194a9882960750020e8/open_webui-0.14.3-py3-none-any.whl',
      '3ac23e4b582f73fafa2ad3c91a1798ede29821b1531b893c46ed701b0289a2d6',
      ['open_webui/frontend/*', 'open_webui/routers/*', 'open_webui/main.py'],
    ]],
    site: (of, site) => cpSync(join(of, 'open_webui/frontend'), site, { recursive: true }),
    endpoints: (of) => ofFastApi(join(of, 'open_webui')),
    api: /^\/(api|ollama|openai|oauth)\//,
  },
  airflow: {
    archives: [[
      'https://files.pythonhosted.org/packages/6f/f1/0e03c01c210bb50296da1d838d5780a2eb2a07e1c2f2bf50533ad6a8b798/apache_airflow_core-3.4.1-py3-none-any.whl',
      '4559a86cb0de1725abbe5edf32c19407ce5fdcf4f2dea262007e65e705ca474f',
      ['airflow/ui/dist/*', 'airflow/api_fastapi/*.yaml'],
    ]],
    /* The page is a template of Jinja2, with the address of the server and what a plugin adds, which is nothing. */
    site: (of, site) => {
      cpSync(join(of, 'airflow/ui/dist'), join(site, 'static'), { recursive: true });
      const page = readFileSync(join(site, 'static/index.html'), 'utf8');
      const said = page.replace(/\{% for[^]*?endfor %\}/, '').replace('{{ backend_server_base_url }}', '/');
      writeFileSync(join(site, 'index.html'), said);
    },
    endpoints: (of) => ['core_api/openapi/v2-rest-api-generated.yaml', 'core_api/openapi/_private_ui.yaml']
      .flatMap((file) => ofOpenApi(join(of, 'airflow/api_fastapi', file))),
    api: /^\/(api|ui)\//,
  },
  /* Vue, with a file for each view; the archives of its app and of its specification are two. */
  directus: {
    archives: [
      ['https://registry.npmjs.org/@directus/app/-/app-19.3.0.tgz', '2fc7892f3c6a3572d4a32d8c20971567c012cb6be6a191fcbe14083092347859'],
      ['https://registry.npmjs.org/@directus/specs/-/specs-16.0.1.tgz', '866c9dfaaf839b4be828ebd3ad7e122d83d61a34199563d7b2049b1a97cce1b4'],
    ],
    page: '/admin/',
    site: (of, site) => {
      cpSync(join(of, 'app-19.3.0/package/dist'), join(site, 'admin'), { recursive: true });
      const page = join(site, 'admin/index.html');
      writeFileSync(page, readFileSync(page, 'utf8').replace('<base />', '<base href="/admin/" />'));
    },
    endpoints: (of) => ofJson(join(of, 'specs-16.0.1/package/dist/openapi.json')),
    api: /^\/(?!admin\/)/,
  },
  /* Vue of another making, whose API is a class of the client that its server's description was made into. */
  nocodb: {
    archives: [
      ['https://registry.npmjs.org/nc-lib-gui/-/nc-lib-gui-0.301.3.tgz', '70357247a2fa347a7b4b658d71f65c5067f7a671dffb9eeb10f8fda5848064a6'],
      ['https://registry.npmjs.org/nocodb-sdk/-/nocodb-sdk-0.301.3.tgz', '05463a315f7b44335306b1ea8f0601beee1936ca9a2fcac6d9adeb5a002610be'],
    ],
    page: '/dashboard/',
    site: (of, site) => cpSync(join(of, 'nc-lib-gui-0.301.3/package/lib/dist'), join(site, 'dashboard'), { recursive: true }),
    endpoints: (of) => {
      const text = readFileSync(join(of, 'nocodb-sdk-0.301.3/package/build/module/lib/Api.js'), 'utf8');
      return [...text.matchAll(/@request ([A-Z]+):(\S+)/g)].map(([, method, path]) => [method, path]);
    },
    api: /^\/(?!dashboard\/)/,
  },
};

const ORIGIN = 'https://app.test';

function filesOf(dir) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((of) => of.isFile()).map((of) => join(of.parentPath, of.name));
}

/* The app's directory, with `site` and `archive` in it, made once. */
function prepared(name, dir) {
  const app = APPS[name];
  const own = join(dir, name);
  if (existsSync(join(own, 'site'))) return own;
  const fresh = join(dir, `${name}.new`);
  rmSync(fresh, { recursive: true, force: true });
  mkdirSync(join(fresh, 'archive'), { recursive: true });
  for (const [address, sha256, parts] of app.archives) {
    const file = join(fresh, basename(address));
    const curl = spawnSync('curl', ['-sSfL', '--retry', '3', '-o', file, address], { stdio: 'inherit' });
    if (curl.status !== 0) die(`${address} did not come`);
    const digest = createHash('sha256').update(readFileSync(file)).digest('hex');
    if (digest !== sha256) die(`${address} has the SHA-256 ${digest}, and not ${sha256}`);
    /* npm calls the directory in each of its archives the same, so each has one of its own. */
    const into = join(fresh, 'archive', file.endsWith('.tgz') ? basename(file, '.tgz') : '');
    mkdirSync(into, { recursive: true });
    const [program, given] = file.endsWith('.tgz') ? ['tar', ['-xzf', file, '-C', into]] : ['unzip', ['-q', file, ...parts, '-d', into]];
    if (spawnSync(program, given, { stdio: 'inherit' }).status !== 0) die(`${file} was not unpacked`);
    rmSync(file);
  }
  app.site(join(fresh, 'archive'), join(fresh, 'site'));
  renameSync(fresh, own);
  return own;
}

const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/* Where the scripts spell an endpoint: the own parts of its path, an expression or a name in braces for each parameter, behind the base
 * that they put before it, with its method beside that, which is GET where they say none. */
function spelledAt([method, path], scripts) {
  const segments = path.split('/').slice(1);
  const own = segments.findIndex((of) => !/^(api|v\d+)$/.test(of));
  const spelled = segments.slice(Math.max(own, 0))
    .map((of) => (of.startsWith('{') ? '(?:\\$\\{[^`]{1,80}?\\}|\\{\\w+\\})' : escaped(of)));
  const pattern = new RegExp(`/${spelled.join('/')}(?=["'\`?]|\\$\\{\\w+\\}["'\`])`, 'g');
  const says = /(?:method: ?|\.open\()["'`](\w+)["'`]/;
  return scripts.flatMap(({ file, text }) => [...text.matchAll(pattern)].map((of) => of.index).filter((at) => {
    const beside = says.exec(text.slice(at, at + 300)) ?? says.exec(text.slice(Math.max(0, at - 40), at));
    return (beside?.[1].toUpperCase() ?? 'GET') === method;
  }).map((at) => ({ file, at })));
}

/* How far a run came with an endpoint that it did not name, by the places where that is spelled. */
function reached(places, came) {
  const each = places.map(({ file, at }) => {
    const functions = came.get(file);
    if (!functions) return 'not come';
    if (!functions.length) return 'not called';
    const around = functions.filter(([from, to]) => from <= at && at < to);
    const inner = around.reduce((a, b) => (b[1] - b[0] < a[1] - a[0] ? b : a));
    return inner[2] ? 'called' : 'not called';
  });
  return ['called', 'not called', 'not come'].find((of) => each.includes(of));
}

/* The segments of a request's path, each with its text and whether an unknown is in it, or null where that is no address of the app. */
function pathOf(record) {
  let at = 0;
  const marked = record.address.map(({ text, from }) => {
    const is = { text: text ?? '', start: at, isUnknown: from.length > 0 || text === null, isKnown: text !== null && text !== '' };
    at += is.text.length;
    return is;
  });
  const whole = marked.map((of) => of.text).join('');
  if (!whole.startsWith(ORIGIN + '/')) return null;
  const end = whole.search(/[?#]/);
  const segments = [];
  let start = ORIGIN.length + 1;
  for (const text of whole.slice(start, end < 0 ? undefined : end).split('/')) {
    const stop = start + text.length;
    const inside = marked.filter((of) => of.isUnknown && of.start <= stop && of.start + of.text.length >= start
      && (of.text !== '' ? of.start < stop && of.start + of.text.length > start : true));
    segments.push({
      text,
      isUnknown: inside.length > 0 || /^(undefined|null|NaN|\[object%20Object\])$/.test(text),
      isKnown: inside.every((of) => of.isKnown) && !/^(undefined|null|NaN|\[object%20Object\]|)$/.test(text),
    });
    start = stop + 1;
  }
  return segments;
}

/* How many of the endpoint's own segments the request has, or -1 where it does not go there. */
function fits(path, segments) {
  const own = path.split('/').slice(1);
  const isLong = own.some((of) => of.endsWith(':path}'));
  if (own.length !== segments.length && !(isLong && segments.length > own.length)) return -1;
  let same = 0;
  let k = 0;
  for (const of of own) {
    if (of.startsWith('{')) {
      if (segments[k].text === '' && !segments[k].isUnknown) return -1;
      k += of.endsWith(':path}') ? segments.length - own.length + 1 : 1;
      continue;
    }
    if (segments[k].isUnknown || segments[k].text !== of) return -1;
    same += 1;
    k += 1;
  }
  return same;
}

/* What a run said until so much work. */
function read(records, endpoints, app, most) {
  const [named, usable, wrong] = [new Map(), new Set(), new Set()];
  for (const record of records.filter((of) => of.at <= most)) {
    const segments = pathOf(record);
    const method = record.method.map((of) => of.text ?? '').join('');
    const path = segments && '/' + segments.map((of) => (of.isUnknown ? '{}' : of.text)).join('/');
    if (!segments || !app.api.test(path)) continue;
    let [best, most] = [null, -1];
    for (const of of endpoints) {
      const same = of[0] === method ? fits(of[1], segments) : -1;
      if (same > most) [best, most] = [of.join(' '), same];
    }
    if (!best) {
      wrong.add(`${method} ${path}`);
      continue;
    }
    if (!named.has(best)) named.set(best, record.at);
    const values = [...segments, ...(record.body ?? []).map((of) => ({ isKnown: !of.from.length || !!of.text }))];
    if (values.every((of) => of.isKnown)) usable.add(best);
  }
  return { named, usable, wrong };
}

const given = process.argv.slice(2);
const option = (name, otherwise) => {
  const at = given.indexOf(name);
  return at < 0 ? otherwise : given.splice(at, 2)[1] ?? die(`${name} wants a value`);
};
const flag = (name) => given.includes(name) && given.splice(given.indexOf(name), 1).length > 0;
const isListed = flag('--list');
const isDefault = flag('--defaults');
const explore = resolve(option('--explore') ?? die('--explore <program> is needed'));
const dir = resolve(option('--dir') ?? die('--dir <directory> is needed'));
const marks = option('--at', '20,60,200').split(',').map(Number);
const memory = option('--memory', '4000');
const names = given.length ? given : Object.keys(APPS);
if (!marks.every((of) => of > 0)) die('--at wants numbers of millions of units');
mkdirSync(dir, { recursive: true });

for (const name of names) {
  const app = APPS[name] ?? die(`no app is called ${name}: ${Object.keys(APPS).join(', ')}`);
  const own = prepared(name, dir);
  const site = join(own, 'site');
  const stated = new Map(app.endpoints(join(own, 'archive')).map((of) => [of.join(' '), of]));
  const endpoints = [...stated.values()].filter((of) => app.api.test(of[1] + '/'));
  const files = filesOf(site).filter((of) => of.endsWith('.js'));
  const scripts = files.map((of) => ({ file: `${ORIGIN}/${relative(site, of)}`, text: readFileSync(of, 'utf8') }));
  const all = endpoints.map((of) => [of.join(' '), spelledAt(of, scripts)]);
  const spelled = new Map(all.filter(([, places]) => places.length));
  const said = join(own, 'said.txt');
  const page = app.page ?? '/';
  const sources = { href: ORIGIN + page, protocol: 'https:', host: 'app.test', hostname: 'app.test', origin: ORIGIN, pathname: page, search: '', hash: '' };
  const given = Object.entries(sources).map(([of, text]) => `location.${of}=${text}`);
  const run = spawnSync('/bin/sh', ['-c', 'exec "$@" > "$0" 2>&1', said, explore, join(site, page, 'index.html'), ...given,
    'document.referrer=', 'window.name=', `^${site}`, `+${memory}`, ...(isDefault ? ['visit'] : []), 'json', String(Math.max(...marks))]);
  const lines = readFileSync(said, 'utf8').split('\n');
  const records = lines.filter((line) => line.startsWith('{"at":')).map((line) => JSON.parse(line));
  const work = lines.map((line) => /^\d+ records, (\d+) work$/.exec(line)).find((of) => of)?.[1];
  const end = work ? `${Math.floor(work / 1e6)}M units` : `ended early: ${run.signal ?? `exit ${run.status}`}`;
  console.log(`${name}: ${endpoints.length} endpoints stated, ${spelled.size} in scripts, ${end}${isDefault ? ', its files for the visit alone' : ''}, in ${said}`);
  let last;
  for (const most of marks) {
    last = read(records, endpoints, app, most * 1e6);
    const known = [...last.named.keys()].filter((of) => spelled.has(of)).length;
    const share = Math.round((known / spelled.size) * 1000) / 10;
    console.log(`  ${most}M: ${last.named.size} named, ${known} of those in scripts (${share}%), ${last.usable.size} usable, ${last.wrong.size} wrong`);
  }
  const functions = lines.filter((line) => line.startsWith('{"came":')).map((line) => JSON.parse(line));
  const came = new Map(functions.map((of) => [of.came, of.functions]));
  const missed = [...spelled].filter(([of]) => !last.named.has(of)).map(([of, places]) => [reached(places, came), of]);
  const count = (how) => missed.filter(([of]) => of === how).length;
  console.log(`  not reached: ${['called', 'not called', 'not come'].map((how) => `${count(how)} ${how}`).join(', ')}`);
  if (isListed) {
    for (const [how, of] of missed.sort()) console.log(`  ${how}: ${of}`);
    for (const of of [...last.wrong].sort()) console.log(`  wrong: ${of}`);
  }
}
