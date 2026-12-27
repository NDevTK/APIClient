// Asks real Chrome which tree it builds of each case of html5lib's files and of random markup. The crate's runner then judges
// itself by the answers.
//
// Usage: node renderer/html/tests/chrome.mjs <chrome> <out.dat> [--random <count>] [--seed <n>] [<file.dat>...]
//   Writes the cases, in html5lib's form, with Chrome's trees as the expected ones, to <out.dat>. Then
//   cargo run --release -p renderer-html --example trees -- <out.dat>
//   names each case the crate builds another tree of.
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const args = process.argv.slice(2);
const option = (name, or) => {
  const at = args.indexOf(name);
  return at < 0 ? or : Number(args.splice(at, 2)[1]);
};
const random = option('--random', 0);
let seed = option('--seed', 1);
const [chrome, out, ...files] = args;
if (!out) throw new Error('usage: chrome.mjs <chrome> <out.dat> [--random <count>] [--seed <n>] [<file.dat>...]');

// The cases of a file: { data, context, on, off }, where `on` and `off` say in which scripting modes it runs.
function* cases(file) {
  const text = `\n${readFileSync(file, 'utf8')}`;
  for (const part of text.split('\n#data\n').slice(1)) {
    const errors = `\n${part}`.indexOf('\n#errors\n');
    const rest = `\n${part}`.slice(errors);
    const context = /\n#document-fragment\n(.*)\n/.exec(rest)?.[1] ?? null;
    yield { data: part.slice(0, Math.max(errors - 1, 0)), context, on: !rest.includes('\n#script-off\n'), off: !rest.includes('\n#script-on\n') };
  }
}

// Without selectedcontent, which the select element fills after the parser is done with an option.
const TAGS = ('a abbr address annotation-xml applet area article b base big body br button caption center circle code col colgroup dd desc ' +
  'details div dl dt em embed fieldset font foreignobject form frame frameset g h1 h3 head header hr html i iframe image img input keygen ' +
  'li link listing main malignmark marquee math menu menuitem meta mglyph mi mo mtext nav nobr noembed noframes noscript object ol optgroup ' +
  'option p param plaintext pre rb rp rt rtc ruby s script search section select small source span strike strong style sub ' +
  'summary svg table tbody td template textarea tfoot th thead title tr track tt u ul var wbr x-y xmp').split(' ');
const COMMON = 'a b i p div table tr td select option svg math template font form li button nobr'.split(' ');
const ATTRIBUTES = ['', '', '', '', '', ' a', ' a=1', ' a="1" b=\'2\'', ' type=hidden', ' TYPE=Hidden', ' color=red', ' encoding=text/html', ' href=x a',
  ' definitionurl=1 viewbox=2 xlink:href=3 xml:lang=4', ' xmlns=1', ' a=&amp;&notit;&not', ' a=1 A=2', ' =x', ' "', ' a = 1', '/', ' /', ' a=1/'];
const TEXTS = ['x', 'y', ' ', '\n', '\n\n', ' z ', '\0', '\r\n', '\r', '&amp;', '&lt', '&#65;', '&#x80;', '&#0;', '&notin;', '&notit;', '&no', '&', '\u00e9', '\u2019', '\u{1F600}',
  '<', '</', '</>', '<!', '<!-- c -->', '<!--->', '<!--a--!>', '<!-- <!-- -->', '<!--', '-->', '<!doctype html>', '<!DOCTYPE x PUBLIC "a" "b">', '<![CDATA[ c ]]>',
  '<![CDATA[', ']]>', '<?p i?>', '<?xml v?>', '<?p-i a="b">', '<? x>', '<?', '<3', '=', '"', '>'];
function* generated() {
  const below = (n) => (seed = (Math.imul(seed, 1103515245) + 12345) >>> 0, (seed >>> 8) % n);
  const pick = (list) => list[below(list.length)];
  const CONTEXTS = ['div', 'body', 'html', 'head', 'table', 'tbody', 'tr', 'td', 'caption', 'colgroup', 'select', 'option', 'template', 'frameset', 'title',
    'textarea', 'style', 'script', 'noscript', 'p', 'svg svg', 'svg desc', 'svg foreignObject', 'math math', 'math mi', 'math annotation-xml', 'form'];
  for (let i = 0; i < random; i++) {
    let data = below(4) ? '' : '<!doctype html>';
    for (let n = 2 + below(14); n > 0; n--) {
      const kind = below(10), tag = pick(below(2) ? COMMON : TAGS);
      const name = below(12) ? tag : tag.toUpperCase();
      data += kind < 5 ? `<${name}${pick(ATTRIBUTES)}>` : kind < 8 ? `</${name}>` : pick(TEXTS);
    }
    yield { data, context: below(3) ? null : pick(CONTEXTS), on: i % 2 === 0, off: i % 2 !== 0 };
  }
}

const asked = [...files.flatMap((f) => [...cases(f)]), ...generated()]
  .flatMap((c) => [false, true].filter((on) => (on ? c.on : c.off)).map((scripting) => ({ data: c.data, context: c.context, scripting })));

function inPage() {
  const SVG = 'http://www.w3.org/2000/svg', MATH = 'http://www.w3.org/1998/Math/MathML', HTML = 'http://www.w3.org/1999/xhtml';
  const PREFIX = { 'http://www.w3.org/1999/xlink': 'xlink ', 'http://www.w3.org/XML/1998/namespace': 'xml ', 'http://www.w3.org/2000/xmlns/': 'xmlns ' };
  const inert = new DOMParser().parseFromString('<!doctype html>', 'text/html');
  const show = (root) => {
    const lines = [], stack = [...root.childNodes].reverse().map((n) => [n, 0]);
    while (stack.length) {
      const [node, depth] = stack.pop(), line = (text, more = 0) => lines.push(`| ${'  '.repeat(depth + more)}${text}`);
      if (typeof node === 'string') { line(node); continue; }
      if (node.nodeType === 1) {
        line(`<${node.namespaceURI === SVG ? 'svg ' : node.namespaceURI === MATH ? 'math ' : ''}${node.localName}>`);
        const names = [...node.attributes].map((a) => [PREFIX[a.namespaceURI] ? PREFIX[a.namespaceURI] + a.localName : a.name, a.value]);
        for (const [n, v] of names.sort(([a], [b]) => (a < b ? -1 : 1))) line(`${n}="${v}"`, 1);
        for (const c of [...node.childNodes].reverse()) stack.push([c, depth + 1]);
        if (node.namespaceURI === HTML && node.localName === 'template') {
          for (const c of [...node.content.childNodes].reverse()) stack.push([c, depth + 2]);
          stack.push(['content', depth + 1]);
        }
      } else if (node.nodeType === 3) line(`"${node.data}"`);
      else if (node.nodeType === 8) line(`<!-- ${node.data} -->`);
      else if (node.nodeType === 7) line(`<?${node.target} ${node.data}?>`);
      else if (node.nodeType === 10) line(`<!DOCTYPE ${node.name}${node.publicId || node.systemId ? ` "${node.publicId}" "${node.systemId}"` : ''}>`);
      else throw new Error(`a node of type ${node.nodeType}`);
    }
    return lines.join('\n');
  };
  return ({ data, context, scripting }) => {
    if (context === null) {
      if (!scripting) return show(new DOMParser().parseFromString(data, 'text/html'));
      const frame = document.body.appendChild(document.createElement('iframe'));
      const inside = frame.contentDocument;
      inside.open();
      inside.write(data);
      inside.close();
      const tree = show(inside);
      frame.remove();
      return tree;
    }
    const [, ns, name] = /^(?:(svg|math) )?(.*)$/.exec(context);
    const element = (scripting ? document : inert).createElementNS(ns === 'svg' ? SVG : ns === 'math' ? MATH : HTML, name);
    element.innerHTML = data;
    return show(element.content ?? element);
  };
}

// The cases go to one document after the other, since Chrome's process ends over tens of thousands of frames in one.
const BATCH = 250;
const page = `<!doctype html><body><script type=module>
const tree = (${inPage})();
const at = Number(location.pathname.slice(1));
const asked = await (await fetch('/asked/' + at)).json();
await fetch('/answers', { method: 'POST', body: JSON.stringify(asked.map((c) => { try { return tree(c); } catch (e) { return 'threw ' + e; } })) });
location.href = '/' + (at + ${BATCH});
</script>`;
let done;
const theirs = [];
const answered = new Promise((resolve) => { done = resolve; });
const server = createServer((req, res) => {
  if (req.method === 'POST') {
    const body = [];
    req.on('data', (d) => body.push(d)).on('end', () => {
      res.end();
      theirs.push(...JSON.parse(Buffer.concat(body).toString('utf8')));
      if (theirs.length >= asked.length) done(true);
    });
    return;
  }
  const batch = /^\/asked\/(\d+)$/.exec(req.url);
  res.setHeader('content-type', batch ? 'application/json' : 'text/html; charset=utf-8');
  res.end(batch ? JSON.stringify(asked.slice(Number(batch[1]), Number(batch[1]) + BATCH)) : page);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const profile = mkdtempSync(join(tmpdir(), 'trees-'));
const child = spawn(chrome, ['--headless=new', '--no-sandbox', '--no-proxy-server', '--host-resolver-rules=MAP * 127.0.0.1', `--user-data-dir=${profile}`,
  `http://127.0.0.1:${server.address().port}/0`], { stdio: 'ignore' });
const gone = new Promise((r) => child.on('exit', () => r(false)));
// A batch that takes this long ended its process, which Chrome tells nobody.
const silent = new Promise((r) => {
  let before = -1;
  const look = setInterval(() => {
    if (theirs.length === before) r(false);
    before = theirs.length;
  }, 20000);
  answered.then(() => clearInterval(look));
});
const whole = await Promise.race([answered, gone, silent]);
child.kill();
await gone;
server.close();
rmSync(profile, { recursive: true, force: true, maxRetries: 50 });
if (!whole) throw new Error(`Chrome ended over the cases from ${theirs.length} on`);
if (theirs.length !== asked.length) throw new Error(`${theirs.length} answers to ${asked.length} cases`);
writeFileSync(out, asked.map((c, i) => `#data\n${c.data}\n#errors\n${c.context === null ? '' : `#document-fragment\n${c.context}\n`}` +
  `#script-${c.scripting ? 'on' : 'off'}\n#document\n${theirs[i]}\n`).join('\n'));
console.log(`${asked.length} trees of Chrome in ${out}`);
