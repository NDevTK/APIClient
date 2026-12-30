/* How much of an app's API the solver learns logged out, against what the app's own archive says of it: published apps whose front end is
 * built and whose server states its endpoints, each explored as from a server that gives its files, and what it says before anybody signs in,
 * to anyone and refuses the rest with 401.
 *   node testing/apps.mjs --explore <program> --dir <directory> [--at 20,60,200] [--memory <MB>] [--gone <M>] [--seed <n>,<n>] [--defaults] [--read] [--list] [<app>...]
 * <program> is the solver's example `explore`; <directory> keeps the archives, each fetched once, and what each run said. A run is as long as
 * the last of --at, in millions of units of work, and is read at each. Of the endpoints that the server states:
 *   in scripts   those whose path and method the front end's files spell, the most that a run can come to
 *   named        those that a request of some path goes to, its method and its path
 *   usable       those of them of which one request is whole: the page names each part of its path and each value of its body, if the server takes
 *                one. None is whole with an object of a caller's, nor with nothing where another request of the endpoint has members
 *   with an id   those that are, or would be once somebody took a value for each unknown part of the path from a list: one that the record
 *                names, or a GET of the path before that part
 *   wrong        requests to the app's API that no endpoint takes, another path or the path with another method, and that the scripts do not
 *                spell either: what they spell is no invention, whatever the archive says of it
 * The others in scripts are counted by where they are spelled, and those not usable by what their best request lacks. */

/* A body names a field where one of its members has a name, which nothing says of a client's method that no fetched script calls. `ran` counts
 * the scripts that came of which some path called a function, and those functions: what stands behind a screen that no path draws is in none.
 * Of the request of each endpoint that says the most: how many are whole but for identifiers that the server gives, which nobody
 * has while logged out: the number to raise; how many of its
 * bodies are JSON as they are written with what the record puts where no path had a value, and how many of them have members that only the
 * function's caller knows, which is no empty body; and of each value of a body and each part of an address that a path computed whether it is
 * `known`, an `example` (another request or a reply had it, the page compares it with that, or its code has it there), `optional` (a parameter
 * of the query that the page leaves out where it has none), an `identifier` of the server, or `made up`. */

/* --gone lets the worlds of all paths go each time so many millions of units were done, as where memory is short: each is made again, and a run
 * where one went another way than before ends early. The program exits with 1 where a run ended early.
 * A reply comes behind some work, as in a browser, and not in the order of the requests: --seed draws another one, and has
 * the paths take turns at other places. With several of them each has
 * a run, and it is said how far these lie apart: a change of the solver that moves a number by no more than that shows nothing. How many
 * seeds each of two programs needs for a gain of 5 % to be seen comes of that: 2 (1.96 s / d)^2, of the deviation s and the difference d.
 * With several apps their sums are said too, seed by seed: one app says little by itself. Each run names its program by the
 * beginning of the SHA-256 of the file: two of one name are one program, whatever their commits say.
 * --defaults gives a forced path no file of the app but its scripts, as the product does where nobody allowed more: any other request of such a
 * path is recorded and not sent. --read reads what the last run said without a new one. --list names each endpoint that is
 * counted, and the wrong requests. Where one in scripts that no request went to is spelled:
 *   called       some path called the function, and did not come to the request
 *   not called   the file came, and no path called the function
 *   not come     no path had the file */

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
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
  /* Few files have the longest of its own parts, which is found much sooner than the pattern. */
  const parts = segments.slice(Math.max(own, 0)).join('/').split(/\{[^}]*\}/);
  const word = parts.reduce((a, b) => (b.length > a.length ? b : a));
  return scripts.filter(({ text }) => text.includes(word)).flatMap(({ file, text }) => [...text.matchAll(pattern)].map((of) => of.index).filter((at) => {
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
  const listed = new Set(record.holes.filter((of) => of.why === 'server' && of.said).map((of) => of.run - record.method.length));
  const marked = record.address.map(({ text, from }, i) => {
    const is = { text: text ?? '', start: at, isUnknown: from.length > 0 || text === null, isKnown: text !== null && text !== '', isListed: listed.has(i) };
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
      isListed: inside.every((of) => of.isKnown || of.isListed),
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
    if (names.some((name) => /^(arguments|scope) of /.test(name))) return 'an argument';
    if (names.some((name) => name.startsWith('reply'))) return 'a reply';
    return names.length ? names[0] : 'what the page made of nothing';
  };
  const all = runsOf(record.body);
  const runs = all.filter((of) => of.from.length && !of.text);
  const isWhole = all.length === 1 && runs.length === 1;
  const path = segments.filter((of) => !of.isKnown);
  const from = record.address.filter((of) => of.from.length && !of.text);
  return [
    ...path.map((of, i) => `a part of the path, of ${from[i] ? source(from[i]) : 'what the page made of nothing'}`),
    ...runs.map((of) => `${isWhole ? 'the whole body' : 'a member of the body'}, of ${source(of)}`),
    ...(record.body?.nodes?.some((of) => of.open && !of.count) ? ['the members of an object of the caller'] : []),
    ...(takesBody && !record.body ? ['a body at all'] : []),
  ];
}

/* The runs of a body, a name's before its value's and that before a file's name. */
function runsOf(body) {
  if (body?.nodes) return body.nodes.flatMap((of) => [...of.name ?? [], ...of.runs ?? []]);
  if (body?.entries) return body.entries.flatMap((of) => [...of.name, ...of.runs, ...of.file ?? []]);
  return body?.text ?? [];
}

/* What stands in the parts of a request that a path computed or did not have, and in the values of its body, each `known`, `example` or `made up`;
 * its body as JSON, with that in it, where it is such a one; and the fields of the body, by their names. A member that an object of a caller's has
 * for no more than that something asked for it, whose value nobody had, is no field. */
function written(record) {
  const holes = new Map(record.holes.map((of) => [of.run, of]));
  const worst = (runs, first) => {
    const all = runs.map((of, i) => (of.text !== null ? 'known' : holes.get(first + i).optional ? 'optional' : { made: 'made up', server: 'identifier' }[holes.get(first + i).why] ?? 'example'));
    return ['made up', 'optional', 'identifier', 'example', 'known'].find((of) => all.includes(of)) ?? 'known';
  };
  const text = (runs, first) => runs.map((of, i) => of.text ?? holes.get(first + i).text).join('');
  let at = record.method.length;
  const address = record.address.flatMap((of, i) => (of.from.length ? [worst([of], at + i)] : []));
  at += record.address.length + record.headers.reduce((sum, [, runs]) => sum + runs.length, 0);
  const [values, fields] = [[], []];
  const named = (runs) => runs.every((run) => run.text !== null) && runs.map((run) => run.text).join('');
  const key = (path) => path?.split('/').at(-1).replaceAll('~1', '/').replaceAll('~0', '~');
  if (record.body?.entries) {
    for (const { name, runs, file } of record.body.entries) {
      fields.push(named(name));
      values.push(worst(runs, at + name.length));
      at += name.length + runs.length + (file?.length ?? 0);
    }
  }
  if (!record.body?.nodes) return { address, values, fields: fields.filter(Boolean), json: null, isOpen: false };
  let json = '';
  const open = [];
  for (const { name, is, runs, count, open: isOpen } of record.body.nodes) {
    const holder = open.at(-1);
    const own = name && named(name);
    if (holder?.isBehind) json += ',';
    if (holder) [holder.left, holder.isBehind] = [holder.left - 1, true];
    if (name) json += `${JSON.stringify(text(name, at))}:`;
    at += name?.length ?? 0;
    if (runs) {
      const [kind, value] = [is ?? holes.get(at).kind, text(runs, at)];
      json += kind === 'Text' ? JSON.stringify(value) : value;
      const how = worst(runs, at);
      values.push(how);
      const isAsked = holder?.isOpen && how === 'made up' && runs.some((run) => run.from.some(([, place]) => key(place) === own));
      if (!isAsked) fields.push(own);
      at += runs.length;
    } else {
      if (!(holder?.isOpen && isOpen && !count)) fields.push(own);
      json += is === 'list' ? '[' : '{';
      open.push({ end: is === 'list' ? ']' : '}', left: count, isBehind: false, isOpen });
    }
    while (open.at(-1)?.left === 0) json += open.pop().end;
  }
  const [root] = record.body.nodes;
  /* An argument that is sent as it is, or an object that has members of a caller's. */
  return { address, values, fields: fields.filter(Boolean), json, isOpen: record.body.nodes.some((of) => of.open) || (root.is === null && json === '{}') };
}

/* The fields of a request's query and body, each with how the page names a value of it: `sent` where its code has it there, as a default or in another
 * request of `endpoint`, `compared` where it asked whether it is that, `offered` where a control has a list, and null where it names none, as of what
 * a person types: what another endpoint has under the name says nothing of this one. The items of a list are one field, and what an object of a caller's has
 * for no more than that something asked for it is none. Beside them whether the body is whole, and whether a person typed a part of it. */
function valued(record, endpoint) {
  const isSent = ({ why, said }) => why === 'page' || (why === 'elsewhere' && said === endpoint);
  const whys = new Map(record.holes.map((of) => [of.run, isSent(of) ? 'sent' : of.why === 'asked' ? 'compared' : undefined]));
  const hows = (runs) => runs.map(({ text, from, at }) => {
    if (from.some(([source]) => record.offers.includes(source))) return 'offered';
    if (from.some(([source]) => source.startsWith('typed in '))) return 'typed';
    if (text === null) return whys.get(at);
    return from.length ? 'compared' : 'sent';
  });
  const how = (runs) => {
    const all = hows(runs);
    if (runs.every((of) => of.text === '') || all.includes(undefined) || all.includes('typed')) return null;
    return ['offered', 'compared', 'sent'].find((of) => all.includes(of));
  };
  let count = record.method.length;
  const numbered = (runs) => (runs ?? []).map((of) => ({ ...of, at: count++ }));
  const named = (runs) => (runs.every((of) => of.text !== null) ? runs.map((of) => of.text).join('') : '{}');
  const fields = [];
  let [name, value, isQuery] = [[], null, false];
  const ends = () => {
    if (isQuery && name.length) fields.push([`?${named(name)}`, how(value ?? [])]);
    [name, value] = [[], null];
  };
  for (const run of numbered(record.address)) {
    for (const text of run.text?.split(/([?&#=])/).filter(Boolean) ?? [null]) {
      if (text === '#' || (text === '&' && isQuery) || (text === '?' && !isQuery)) {
        ends();
        isQuery = text !== '#';
      } else if (text === '=' && isQuery && !value) value = [];
      else (value ?? name).push({ ...run, text });
    }
  }
  ends();
  for (const [, runs] of record.headers) numbered(runs);
  let [isWhole, isTyped] = [true, false];
  const ofBody = (runs) => {
    const all = numbered(runs);
    isWhole &&= !hows(all).includes(undefined);
    isTyped ||= hows(all).includes('typed');
    return all;
  };
  ofBody(record.body?.text);
  const { entries, nodes, fields: wired } = record.body ?? {};
  for (const { name, runs, file } of entries ?? []) {
    fields.push([named(ofBody(name)), how(ofBody(runs))]);
    ofBody(file);
  }
  const key = (path) => path?.split('/').at(-1).replaceAll('~1', '/').replaceAll('~0', '~');
  const open = [];
  for (const { name, tag, is, runs, count: left, open: isOpen } of nodes ?? wired ?? []) {
    const holder = open.at(-1);
    if (holder) holder.left -= 1;
    const own = nodes ? name && named(ofBody(name)) : tag;
    const path = [...open.map((of) => of.name), own ?? (holder ? '*' : '')].filter(Boolean).join('.');
    if (runs) {
      const is = how(ofBody(runs));
      const isAsked = holder?.isOpen && !is && runs.some((run) => run.from.some(([, place]) => key(place) === own));
      if (own !== null && !isAsked || holder?.isList) fields.push([path, is]);
    } else isWhole &&= !isOpen;
    if (!runs) open.push({ name: own ?? (holder ? '*' : ''), left, isOpen, isList: is === 'list' });
    while (open.at(-1)?.left === 0) open.pop();
  }
  return { fields, isWhole, isTyped };
}

/* The numbers of a table, by what they are of. */
const listed = (of) => Object.entries(of).map(([name, count]) => `${count} ${name}`).join(', ');

/* What a run said until so much work. */
function read(records, endpoints, app, scripts, most, calls) {
  const called = new Set();
  const [named, usable, wrong, bodies, lacks] = [new Map(), new Set(), new Set(), new Set(), new Map()];
  const [lists, picked, whole, bestOf, fields] = [new Set(), [], [], new Map(), new Map()];
  const takes = new Set(endpoints.filter((of) => of[2]).map((of) => `${of[0]} ${of[1]}`));
  const values = new Map();
  for (const record of records.filter((of) => of.at <= most)) {
    const segments = pathOf(record);
    const method = record.method.map((of) => of.text ?? '').join('');
    const path = segments && '/' + segments.map((of) => (of.isUnknown ? '{}' : of.text)).join('/');
    if (!segments || !app.api.test(path)) continue;
    const { fields: found, isWhole, isTyped } = valued(record, `${method} ${path}`);
    for (const [name, how] of found) {
      const field = `${method} ${path} ${name}`;
      values.set(field, [values.get(field), how].find((of) => of === 'sent') ?? values.get(field) ?? how);
    }
    if (method === 'GET') lists.add(path.replace(/\/$/, ''));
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
    if (record.body) bodies.add(best);
    if (record.body && (!record.uncalled || calls.has(record.number))) called.add(best);
    const says = written(record);
    if (record.body?.nodes || record.body?.entries) fields.set(best, new Set([...fields.get(best) ?? [], ...says.fields]));
    /* The one whose body has the most values, and of those the one with the fewest that are made up. */
    const madeUp = (of) => [...of.address, ...of.values].filter((how) => how === 'made up').length;
    const saysMost = (of) => [of.record.body ? 1 + of.says.values.length : 0, -madeUp(of.says)];
    const was = bestOf.has(best) ? saysMost(bestOf.get(best)) : [-1, 0];
    const now = saysMost({ record, says });
    if (now[0] > was[0] || (now[0] === was[0] && now[1] > was[1])) bestOf.set(best, { record, says });
    if ((record.body || !takes.has(best)) && isWhole) {
      const isEmpty = ['{}', '[]'].includes(says.json);
      if (segments.every((of) => of.isKnown)) whole.push([best, isEmpty, isTyped]);
      const parts = path.split('/');
      if (!isTyped) picked.push([best, isEmpty, segments.flatMap((of, i) => (of.isKnown || of.isListed ? [] : [parts.slice(0, i + 1).join('/')]))]);
    }
    const lacked = lacking(record, segments, takes.has(best));
    /* A body whose members have names says more than one that is all unknown, and that more than none. */
    const rank = (of) => of.length + (of.includes('a body at all') ? 1000 : 0) + (of.some((one) => one.startsWith('the whole body')) ? 100 : 0);
    if (!lacks.has(best) || rank(lacks.get(best)) > rank(lacked)) lacks.set(best, lacked);
  }
  const bodiless = [...named.keys()].filter((of) => takes.has(of) && !bodies.has(of)).length;
  const isOne = ([best, isEmpty]) => !isEmpty || !bestOf.get(best).says.values.length;
  const typed = new Set();
  for (const of of whole.filter(isOne)) (of[2] ? typed : usable).add(of[0]);
  const withId = new Set(picked.filter((of) => isOne(of) && of[2].every((path) => lists.has(path))).map(([best]) => best));
  const isSpelled = (of) => {
    const [method, path] = of.split(' ');
    return /\/[^{/]/.test(path.replace(/^(\/(api|v\d+))+(?=\/)/, '')) && spelledAt([method, path], scripts, app.spells).length > 0;
  };
  const unstated = new Set([...wrong].filter(isSpelled));
  for (const of of unstated) wrong.delete(of);
  const count = (all) => all.reduce((sum, how) => ({ ...sum, [how]: sum[how] + 1 }), { known: 0, example: 0, optional: 0, identifier: 0, 'made up': 0 });
  const says = [...bestOf.values()].map((of) => of.says);
  const isJson = (text) => {
    try {
      return [JSON.parse(text)].length > 0;
    } catch {
      return false;
    }
  };
  const json = says.filter((of) => of.json !== null);
  const holds = {
    json: json.length, isJson: json.filter((of) => isJson(of.json)).length, open: says.filter((of) => of.isOpen).length, empty: says.filter((of) => of.json === '{}' && !of.isOpen).length,
    whole: says.filter((of) => !of.isOpen && ![...of.address, ...of.values].includes('made up')).length,
    sure: says.filter((of) => !of.isOpen && [...of.address, ...of.values].every((how) => ['known', 'example', 'optional'].includes(how))).length,
    fields: [...fields.values()].filter((of) => of.size).length, bodied: fields.size, names: [...fields.values()].reduce((sum, of) => sum + of.size, 0),
    called: [...fields].filter(([of, names]) => names.size || called.has(of)).length,
    forms: [...bestOf.values()].filter((of) => of.record.body?.entries).length,
    address: count(says.flatMap((of) => of.address)), values: count(says.flatMap((of) => of.values)),
  };
  return { named, usable, withId, wrong, unstated, bodiless, lacks, holds, values, typed: [...typed].filter((of) => !usable.has(of)) };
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
const gone = option('--gone', null);
const seeds = option('--seed', '0').split(',');
const names = given.length ? given : Object.keys(APPS);
if (!marks.every((of) => of > 0)) die('--at wants numbers of millions of units');
mkdirSync(dir, { recursive: true });

const program = isRead ? 'an earlier program' : createHash('sha256').update(readFileSync(explore)).digest('hex').slice(0, 12);
const sums = new Map();

/* How far the seeds lie apart. */
function says(counts, of) {
  if (seeds.length < 2) return console.log(`  one seed: how far two of them lie apart is not known, and --seed 0,1 says it`);
  for (const [most, all] of counts) {
    const each = ['named', 'usable', 'fields with a value'].map((what, i) => {
      const numbers = all.map((one) => one[i]);
      const mean = numbers.reduce((a, b) => a + b) / numbers.length;
      const deviation = Math.sqrt(numbers.reduce((a, b) => a + (b - mean) ** 2, 0) / (numbers.length - 1));
      const needs = Math.max(2, Math.ceil(2 * (1.96 * deviation / (0.05 * mean)) ** 2));
      return `${Math.min(...numbers)} to ${Math.max(...numbers)} ${what} (mean ${mean.toFixed(1)}, 5 % is seen with ${mean ? needs : 'no'} seeds)`;
    });
    console.log(`  ${most}M, ${of}, seeds ${seeds.join(', ')}: ${each.join(', ')}`);
  }
}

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
  const page = app.page ?? '/';
  const sources = { href: ORIGIN + page, protocol: 'https:', host: 'app.test', hostname: 'app.test', origin: ORIGIN, pathname: page, search: '', hash: '' };
  const given = Object.entries(sources).map(([of, text]) => `location.${of}=${text}`);
  const list = join(own, 'open.list');
  const open = Object.entries(app.open ?? {}).map(([path, reply], i) => {
    const file = join(own, `open-${i}.json`);
    writeFileSync(file, JSON.stringify(reply));
    return `${ORIGIN}${path}\t${file}\n`;
  });
  writeFileSync(list, open.join(''));
  const counts = new Map(marks.map((most) => [most, []]));
  for (const seed of seeds) {
    const said = join(own, seed === seeds[0] ? 'said.txt' : `said-${seed}.txt`);
    const run = isRead ? { status: 'unknown' } : spawnSync('/bin/sh', ['-c', 'exec "$@" > "$0" 2>&1', said, explore, join(site, page, 'index.html'), ...given,
      'document.referrer=', 'window.name=', `@${list}`, `^${site}`, `+${memory}`, `~${seed}`, ...(gone ? [`!${gone}`] : []), ...(isDefault ? ['visit'] : []), 'json', String(Math.max(...marks))]);
    const lines = readFileSync(said, 'utf8').split('\n');
    const records = lines.filter((line) => line.startsWith('{"at":')).map((line) => JSON.parse(line));
    const numbered = new Map(records.map((of) => [of.number, of]));
    for (const { better, at, hole } of lines.filter((line) => line.startsWith('{"better":')).map((line) => JSON.parse(line))) {
      if (at > Math.max(...marks) * 1e6) continue;
      const { holes } = numbered.get(better);
      holes[holes.findIndex((of) => of.run === hole.run)] = hole;
    }
    const work = lines.map((line) => /^\d+ records, (\d+) work$/.exec(line)).find((of) => of)?.[1];
    const why = lines.map((line) => /^it ended as (.+)$/.exec(line)?.[1]).find((of) => of);
    const took = lines.map((line) => /^(\d+ MB) of memory at most$/.exec(line)?.[1]).find((of) => of);
    const end = work ? `${Math.floor(work / 1e6)}M units${took ? `, ${took} at most` : ''}${why ? `, where ${why}` : ''}` : `ended early: ${run.signal ?? `exit ${run.status}`}`;
    console.log(`${name}: ${endpoints.length} endpoints stated, ${spelled.size} in scripts, ${end}${isDefault ? ', its files but the scripts for the visit alone' : ''}, in ${said}, by ${program}`);
    if (!work && !isRead) process.exitCode = 1;
    const panics = lines.findIndex((line) => line.includes(' panicked at '));
    if (panics !== -1) console.log(lines.slice(panics, panics + 3).map((line) => `  ${line}`).join('\n'));
    const functions = lines.filter((line) => line.startsWith('{"came":')).map((line) => JSON.parse(line));
    const came = new Map(functions.map((of) => [of.came, of.functions]));
    const fetched = scripts.filter(({ file }) => came.has(file)).map(({ text }) => text);
    /* The records whose function some fetched script calls: one that ran, or one whose text has the call. */
    const spelledIn = new Map();
    const isCalled = ({ callers, member }) => {
      if (callers || !member?.includes('.')) return callers > 0;
      const call = member.replace(/\$/g, '\\$&').replace('.', '(\\?\\.|\\.)');
      const pattern = new RegExp(`\\b${call}(\\?\\.)?\\(`);
      const name = `.${member.split('.')[1]}`;
      if (!spelledIn.has(member)) spelledIn.set(member, fetched.some((text) => text.includes(name) && pattern.test(text)));
      return spelledIn.get(member);
    };
    const calls = new Set(lines.filter((line) => line.startsWith('{"callers":')).map((line) => JSON.parse(line)).filter(isCalled).map((of) => of.of));
    let last;
    for (const most of marks) {
      last = read(records, endpoints, app, scripts, most * 1e6, calls);
      const known = [...last.named.keys()].filter((of) => spelled.has(of)).length;
      const share = Math.round((known / spelled.size) * 1000) / 10;
      const valued = [...last.values.values()].filter(Boolean).length;
      console.log(`  ${most}M: ${last.named.size} named, ${known} of those in scripts (${share}%), ${last.usable.size} usable, ${last.withId.size} with an id from a list, ${last.bodiless} without the body that they take, ${last.wrong.size} wrong, ${last.unstated.size} that only the scripts state, ${valued} of ${last.values.size} fields with a value that the page names`);
      counts.get(most).push([last.named.size, last.usable.size, valued]);
    }
    const { holds } = last;
    console.log(`  bodies: ${holds.json} of JSON, ${holds.isJson} valid, ${holds.open} with members that only the caller knows, ${holds.empty} that the page makes empty; ${holds.forms} forms`);
    console.log(`  fields of bodies: ${holds.fields} of ${holds.called} name one that the page or some fetched script sends, ${holds.names} in all; ${holds.bodied} bodies`);
    const by = (how) => [...last.values].filter(([, of]) => of === how);
    console.log(`  fields of queries and bodies: ${last.values.size}, of them ${['sent', 'compared', 'offered'].map((how) => `${by(how).length} ${how}`).join(', ')}, ${by(null).length} without a value that the page names`);
    if (isListed) for (const [of, how] of [...last.values].sort()) console.log(`  field: ${of}: ${how ?? 'none'}`);
    const { size } = last.named;
    const share = (of) => `${of} of ${size} named (${Math.round((of / size) * 1000) / 10}%)`;
    console.log(`  whole but for what a person types: ${last.typed.length}`);
    if (isListed) for (const of of last.typed.sort()) console.log(`    ${of}`);
    console.log(`  whole but for identifiers of the server: ${share(holds.whole)}; without those too: ${share(holds.sure)}`);
    console.log(`  values of bodies: ${listed(holds.values)}; parts of addresses: ${listed(holds.address)}`);
    const missed = [...spelled].filter(([of]) => !last.named.has(of)).map(([of, places]) => [reached(places, came), of]);
    const count = (how) => missed.filter(([of]) => of === how).length;
    const ran = [...came.values()].filter((of) => of.length);
    const within = ran.flat();
    console.log(`  ran: ${ran.length} of ${came.size} scripts that came; ${within.filter((of) => of[2]).length} of their ${within.length} functions`);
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
      for (const of of [...last.unstated].sort()) console.log(`  only in the scripts: ${of}`);
    }
  }
  says(counts, name);
  if (seeds.length > 1) for (const [most, all] of counts) sums.set(most, all.map((of, i) => of.map((n, k) => n + (sums.get(most)?.[i][k] ?? 0))));
}
if (names.length > 1 && seeds.length > 1) says(sums, `the sum of ${names.length} apps`);
