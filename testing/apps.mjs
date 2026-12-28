/* How much of an app's API the solver learns logged out, against what the app's own archive says of it: published apps whose front end is
 * built and whose server states its endpoints, each explored as from a server that gives its files to anyone and refuses the rest with 401.
 *   node testing/apps.mjs --explore <program> --dir <directory> [--at 20,60,200] [--memory <MB>] [--defaults] [--read] [--list] [<app>...]
 * <program> is the solver's example `explore`; <directory> keeps the archives, each fetched once, and what each run said. A run is as long as
 * the last of --at, in millions of units of work, and is read at each. Of the endpoints that the server states:
 *   in scripts   those whose path and method the front end's files spell, the most that a run can come to
 *   named        those that a request of some path goes to, its method and its path
 *   usable       those of them with an example for each unknown of one such request, and with a body where the server takes one
 *   wrong        requests to the app's API that no endpoint takes: another path, or the path with another method
 * The others in scripts are counted by where they are spelled, and those not usable by what their best request lacks. */

/* --defaults gives the app's files to the visit alone, as the product does where nobody allowed more: a request of a forced path, for a further
 * file of the app too, is recorded and not sent. --read reads what the last run said without a new one. --list names each endpoint that is
 * counted, and the wrong requests. Where one in scripts that no request went to is spelled:
 *   called       some path called the function, and did not come to the request
 *   not called   the file came, and no path called the function
 *   not come     no path had the file */

import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { APPS, die, filesOf, prepared } from './published_apps.mjs';

const ORIGIN = 'https://app.test';

const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/* Where the scripts spell an endpoint: the own parts of its path, an expression or a name in braces for each parameter, behind the base
 * that they put before it, with its method beside that: that of the function of a client which takes it, or a member, and GET where they say none. */
function spelledAt([method, path], scripts, spells) {
  if (spells) {
    const found = spells(path).map((of) => scripts.flatMap(({ file, text }) => [...text.matchAll(escaped(of))].map(({ index }) => ({ file, at: index }))));
    return found.find((all) => all.length) ?? [];
  }
  const segments = path.split('/').slice(1);
  const own = segments.findIndex((of) => !/^(api|v\d+)$/.test(of));
  const spelled = segments.slice(Math.max(own, 0))
    .map((of) => (of.startsWith('{') ? '(?:\\$\\{[^`]{1,80}?\\}|\\{\\w+\\})' : escaped(of)));
  /* Some spell a path without the slash that it begins with, behind a base that ends in one: a word alone is a path only where a client is given it. */
  const pattern = new RegExp(`(?:/|(?<=["'\`]))${spelled.join('/')}(?=["'\`?]|\\$\\{\\w+\\}["'\`])`, 'g');
  const says = /(?:method: ?|\.open\()["'`](\w+)["'`]/;
  const client = /\.(get|post|put|patch|delete)\(["'`][^"'`]{0,60}$/;
  return scripts.flatMap(({ file, text }) => [...text.matchAll(pattern)].map((of) => of.index).filter((at) => {
    const taken = client.exec(text.slice(Math.max(0, at - 80), at));
    if (text[at] !== '/' && spelled.length === 1 && !taken) return false;
    const beside = taken ?? says.exec(text.slice(at, at + 300)) ?? says.exec(text.slice(Math.max(0, at - 40), at));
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

/* What a request says no value of, each as where it stands and what it comes from: an argument of a function that nobody called, a reply that was
 * made up, or another source. */
function lacking(record, segments, takesBody) {
  const source = ({ from }) => {
    const names = from.map(([name]) => name);
    if (names.some((name) => name.startsWith('arguments of '))) return 'an argument';
    if (names.some((name) => name.startsWith('reply'))) return 'a reply';
    return names.length ? names[0] : 'what the page made of nothing';
  };
  const runs = (record.body ?? []).filter((of) => of.from.length && !of.text);
  const isWhole = record.body?.length === 1 && runs.length === 1;
  const path = segments.filter((of) => !of.isKnown);
  const from = record.address.filter((of) => of.from.length && !of.text);
  return [
    ...path.map((of, i) => `a part of the path, of ${from[i] ? source(from[i]) : 'what the page made of nothing'}`),
    ...runs.map((of) => `${isWhole ? 'the whole body' : 'a member of the body'}, of ${source(of)}`),
    ...(takesBody && !record.body ? ['a body at all'] : []),
  ];
}

/* What a run said until so much work. */
function read(records, endpoints, app, most) {
  const [named, usable, wrong, bodies, lacks] = [new Map(), new Set(), new Set(), new Set(), new Map()];
  const takes = new Set(endpoints.filter((of) => of[2]).map((of) => `${of[0]} ${of[1]}`));
  for (const record of records.filter((of) => of.at <= most)) {
    const segments = pathOf(record);
    const method = record.method.map((of) => of.text ?? '').join('');
    const path = segments && '/' + segments.map((of) => (of.isUnknown ? '{}' : of.text)).join('/');
    if (!segments || !app.api.test(path)) continue;
    let [best, most] = [null, -1];
    for (const of of endpoints) {
      const same = of[0] === method || of[0] === '*' ? fits(of[1], segments) : -1;
      if (same > most) [best, most] = [`${of[0]} ${of[1]}`, same];
    }
    if (!best) {
      wrong.add(`${method} ${path}`);
      continue;
    }
    if (!named.has(best)) named.set(best, record.at);
    const values = [...segments, ...(record.body ?? []).map((of) => ({ isKnown: !of.from.length || !!of.text }))];
    if (record.body) bodies.add(best);
    if (values.every((of) => of.isKnown) && (record.body || !takes.has(best))) usable.add(best);
    const lacked = lacking(record, segments, takes.has(best));
    /* A body whose members have names says more than one that is all unknown, and that more than none. */
    const rank = (of) => of.length + (of.includes('a body at all') ? 1000 : 0) + (of.some((one) => one.startsWith('the whole body')) ? 100 : 0);
    if (!lacks.has(best) || rank(lacks.get(best)) > rank(lacked)) lacks.set(best, lacked);
  }
  const bodiless = [...named.keys()].filter((of) => takes.has(of) && !bodies.has(of)).length;
  return { named, usable, wrong, bodiless, lacks };
}

const given = process.argv.slice(2);
const option = (name, otherwise) => {
  const at = given.indexOf(name);
  return at < 0 ? otherwise : given.splice(at, 2)[1] ?? die(`${name} wants a value`);
};
const flag = (name) => given.includes(name) && given.splice(given.indexOf(name), 1).length > 0;
const isListed = flag('--list');
const isDefault = flag('--defaults');
const isRead = flag('--read');
const explore = isRead ? '' : resolve(option('--explore') ?? die('--explore <program> is needed'));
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
  const stated = new Map(app.endpoints(join(own, 'archive')).map((of) => [`${of[0]} ${of[1]}`, of]));
  const endpoints = [...stated.values()].filter((of) => app.api.test(of[1] + '/'));
  const files = filesOf(site).filter((of) => of.endsWith('.js'));
  const scripts = files.map((of) => ({ file: `${ORIGIN}/${relative(site, of)}`, text: readFileSync(of, 'utf8') }));
  const all = endpoints.map((of) => [`${of[0]} ${of[1]}`, spelledAt(of, scripts, app.spells)]);
  const spelled = new Map(all.filter(([, places]) => places.length));
  const said = join(own, 'said.txt');
  const page = app.page ?? '/';
  const sources = { href: ORIGIN + page, protocol: 'https:', host: 'app.test', hostname: 'app.test', origin: ORIGIN, pathname: page, search: '', hash: '' };
  const given = Object.entries(sources).map(([of, text]) => `location.${of}=${text}`);
  const run = isRead ? { status: 'unknown' } : spawnSync('/bin/sh', ['-c', 'exec "$@" > "$0" 2>&1', said, explore, join(site, page, 'index.html'), ...given,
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
    console.log(`  ${most}M: ${last.named.size} named, ${known} of those in scripts (${share}%), ${last.usable.size} usable, ${last.bodiless} without the body that they take, ${last.wrong.size} wrong`);
  }
  const functions = lines.filter((line) => line.startsWith('{"came":')).map((line) => JSON.parse(line));
  const came = new Map(functions.map((of) => [of.came, of.functions]));
  const missed = [...spelled].filter(([of]) => !last.named.has(of)).map(([of, places]) => [reached(places, came), of]);
  const count = (how) => missed.filter(([of]) => of === how).length;
  console.log(`  not reached: ${['called', 'not called', 'not come'].map((how) => `${count(how)} ${how}`).join(', ')}`);
  const groups = new Map();
  for (const [of, lacked] of last.lacks) {
    if (last.usable.has(of) || !lacked.length) continue;
    const group = [...new Set(lacked)].sort().join(' and ');
    groups.set(group, [...groups.get(group) ?? [], of]);
  }
  for (const [group, all] of [...groups].sort((a, b) => b[1].length - a[1].length)) {
    console.log(`  not usable, lacks ${group}: ${all.length}`);
    if (isListed) for (const of of all.sort()) console.log(`    ${of}`);
  }
  if (isListed) {
    for (const [how, of] of missed.sort()) console.log(`  ${how}: ${of}`);
    for (const of of [...last.wrong].sort()) console.log(`  wrong: ${of}`);
  }
}
