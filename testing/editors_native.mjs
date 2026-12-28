// Real editors in the window, against real Chrome's: Quill, ProseMirror and Lexical from their published files. A person writes a line in each,
// has a word be bold, undoes, makes a list, copies and pastes, and behind each step what the editor's host has, where the selection is and
// what has the focus are compared. `--packages <node_modules>` names the directory that npm put these into, with what they need:
//
//   npm i --ignore-scripts quill@2.0.3 lexical@0.21.0 @lexical/rich-text@0.21.0 @lexical/history@0.21.0 @lexical/list@0.21.0
//     prosemirror-example-setup@1.2.3 prosemirror-schema-basic@1.2.3 prosemirror-schema-list@1.4.1 prosemirror-model@1.26.0
//     prosemirror-view@1.46.0 prosemirror-state@1.4.4 prosemirror-transform@1.14.0
//   node testing/editors_native.mjs --chrome <binary> --host <apiclient-host> --packages <node_modules> [--pictures <dir>] [--of <editor>]
"use strict";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('editors_native.mjs', ['chrome', 'host', 'packages'], ' [--pictures <dir>] [--of <editor>]');
const SIZE = [900, 700];
const TYPES = { '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css' };

/* The file that a package gives to who imports it. */
const entry = (name) => {
  const own = JSON.parse(readFileSync(join(args.packages, name, 'package.json'), 'utf8'));
  let of = own.exports?.['.'] ?? own.exports;
  while (of && typeof of === 'object') of = of.production ?? of.import ?? of.default;
  return `/npm/${name}/${normalize(of ?? own.module ?? own.main ?? 'index.js')}`;
};
const names = readdirSync(args.packages).filter((name) => !name.startsWith('.'));
const all = names.flatMap((name) => name.startsWith('@') ? readdirSync(join(args.packages, name)).map((of) => `${name}/${of}`) : [name]);
const imports = Object.fromEntries(all.filter((name) => /^(prosemirror|@?lexical|orderedmap|rope-sequence|crelt|w3c-keyname)/.test(name)).map((name) => [name, entry(name)]));

const SAYS = `<script>
const place = (host, node, at) => { const path = []; let r = node; for (; r && r !== host; r = r.parentNode) path.unshift([...r.parentNode?.childNodes ?? []].indexOf(r)); return (r ? '' : 'away ') + path.join('.') + ':' + at; };
const said = [], failed = [];
addEventListener('error', (e) => failed.push(e.message));
addEventListener('keydown', (e) => {
  if (e.key !== 'F8') return;
  e.preventDefault(); e.stopImmediatePropagation();
  const host = document.querySelector('[contenteditable=true]'), of = getSelection(), at = document.activeElement;
  said.push([host.innerHTML, of.rangeCount ? place(host, of.anchorNode, of.anchorOffset) + ' ' + place(host, of.focusNode, of.focusOffset) : 'none', at === host ? 'host' : at.localName, failed.splice(0).join('; ')]);
  fetch('/said', { method: 'POST', body: JSON.stringify(said) });
}, true);
</script>`;
const page = (head, body) => `<!doctype html><meta charset="utf-8"><title>editor</title><style>body { margin: 0; font: 16px/20px Arial } #e { width: 600px; height: 300px }</style><script type="importmap">${JSON.stringify({ imports })}</script>${head}${SAYS}<body>${body}`;
const PAGES = {
  quill: page('<link rel=stylesheet href="/npm/quill/dist/quill.snow.css"><script src="/npm/quill/dist/quill.js"></script>',
    '<div id=e></div><script>window.editor = new Quill("#e", { theme: "snow", modules: { toolbar: [["bold", "italic"], [{ list: "ordered" }, { list: "bullet" }]] } })</script>'),
  prosemirror: page(['view', 'menu', 'example-setup'].map((of) => `<link rel=stylesheet href="/npm/prosemirror-${of}/style/${of === 'view' ? 'prosemirror' : of === 'menu' ? 'menu' : 'style'}.css">`).join(''),
    `<div id=e></div><script type=module>
import { EditorState } from 'prosemirror-state'; import { EditorView } from 'prosemirror-view'; import { Schema } from 'prosemirror-model';
import { schema } from 'prosemirror-schema-basic'; import { addListNodes } from 'prosemirror-schema-list'; import { exampleSetup } from 'prosemirror-example-setup';
const own = new Schema({ nodes: addListNodes(schema.spec.nodes, 'paragraph block*', 'block'), marks: schema.spec.marks });
window.editor = new EditorView(document.getElementById('e'), { state: EditorState.create({ schema: own, plugins: exampleSetup({ schema: own }) }) });</script>`),
  lexical: page('', `<div id=e contenteditable=true style="outline: 0"></div><script type=module>
import { createEditor, KEY_DOWN_COMMAND, COMMAND_PRIORITY_HIGH, UNDO_COMMAND, FORMAT_TEXT_COMMAND } from 'lexical'; import { registerRichText, HeadingNode, QuoteNode } from '@lexical/rich-text';
import { registerHistory, createEmptyHistoryState } from '@lexical/history'; import { ListNode, ListItemNode, INSERT_UNORDERED_LIST_COMMAND, insertList } from '@lexical/list';
const editor = createEditor({ nodes: [HeadingNode, QuoteNode, ListNode, ListItemNode], onError: (e) => { throw e; }, theme: { text: { bold: 'bold' } } });
editor.setRootElement(document.getElementById('e')); registerRichText(editor); registerHistory(editor, createEmptyHistoryState(), 300);
editor.registerCommand(INSERT_UNORDERED_LIST_COMMAND, () => { insertList(editor, 'bullet'); return true; }, 1);
addEventListener('keydown', (e) => { if (e.key === 'F9') { e.preventDefault(); editor.dispatchCommand(INSERT_UNORDERED_LIST_COMMAND); } });
window.editor = editor;</script>`),
};
/* How each makes a list where the caret is. */
const LISTS = { quill: ['type - '], prosemirror: ['type - '], lexical: ['key F9'] };
const steps = (editor) => [
  ['a press in it', ['press 60 60']],
  ['a line', ['type hello wide world']],
  ['a word chosen by keys', ['key Control+Shift+ArrowLeft']],
  ['bold', ['key Control+b']],
  ['behind it', ['key ArrowRight', 'type !']],
  ['undone', ['key Control+z']],
  ['undone again', ['key Control+z']],
  ['done again', ['key Control+Shift+z']],
  ['a paragraph', ['key End', 'key Enter', 'type two']],
  ['parted', ['key ArrowLeft', 'key Enter']],
  ['joined', ['key Backspace']],
  ['a list', ['key End', 'key Enter', ...LISTS[editor], 'type one']],
  ['its next item', ['key Enter', 'type more']],
  ['an empty one', ['key Enter']],
  ['out of it', ['key Enter', 'type last']],
  ['deleted', ['key Backspace', 'key Backspace', 'key Backspace', 'key Backspace', 'key Backspace']],
  ['a word of the first line gone', ['key Control+Home', 'key Control+Delete']],
  ['all copied and pasted behind it', ['key Control+a', 'key Control+c', 'key Control+End', 'key Control+v']],
  ['all gone', ['key Control+a', 'key Backspace']],
  ['written once more', ['type end']],
];

let said = [], seen = 0;
const server = createServer((req, res) => {
  const body = [];
  req.on('data', (of) => body.push(of)).on('end', () => {
    const path = decodeURIComponent(req.url);
    if (path === '/said') { said = JSON.parse(Buffer.concat(body)); seen++; return res.end(); }
    const file = path.startsWith('/npm/') && !path.includes('..') ? join(args.packages, path.slice(5)) : null;
    const text = file ? existsSync(file) && readFileSync(file) : PAGES[path.slice(1)];
    if (!text) { res.writeHead(404); return res.end(); }
    res.writeHead(200, { 'content-type': file ? TYPES[extname(file)] ?? 'application/octet-stream' : 'text/html', 'cache-control': 'no-store' });
    return res.end(text);
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

const NUMBERS = { Control: 17, Shift: 16, ArrowLeft: 37, ArrowRight: 39, Backspace: 8, Delete: 46, Enter: 13, End: 35, Home: 36, F8: 119, F9: 120, ' ': 32, '!': 49, '-': 189 };
const CODES = { Control: 'ControlLeft', Shift: 'ShiftLeft', ' ': 'Space', '!': 'Digit1', '-': 'Minus' };
const typed = (key) => ({ key, code: CODES[key] ?? (key.length > 1 ? key : `Key${key.toUpperCase()}`), number: NUMBERS[key] ?? key.toUpperCase().charCodeAt(0) });
/* The keys of an act, each with what is held and the text that it writes. */
const keysOf = (act) => {
  if (act.startsWith('type ')) return [...act.slice(5)].map((key) => ({ ...typed(key), held: [], text: key }));
  const held = act.slice(4).split('+'), key = held.pop();
  const own = held.includes('Shift') && key.length === 1 ? key.toUpperCase() : key;
  return [{ ...typed(own), held, text: held.includes('Control') ? '' : key === 'Enter' ? '\r' : key.length === 1 ? own : '' }];
};

const rows = [];
let last;
for (const name of Object.keys(PAGES).filter((name) => !args.of || args.of === name)) {
  const own = steps(name), seed = `http://a.test:${server.address().port}/${name}`;
  said = [];
  const { send, pointer, corner, stop } = await chromeWindow(args.chrome, SIZE);
  await pointer.move(0, 0);
  await send('Page.navigate', { url: seed });
  await nap(3000);
  for (const [i, [, acts]] of own.entries()) {
    for (const act of [...acts, 'key F8']) {
      if (act.startsWith('press ')) {
        const [x, y] = act.split(' ').slice(1).map(Number);
        await pointer.move(x + corner[0], y + corner[1]); await pointer.button(1, true); await pointer.button(1, false);
        await nap(300);
        continue;
      }
      if (act === 'key F8') await nap(400);
      for (const { key, code, number, held, text } of keysOf(act)) {
        const modifiers = (held.includes('Control') ? 2 : 0) + (held.includes('Shift') ? 8 : 0);
        const event = { key, code, windowsVirtualKeyCode: number, modifiers };
        await send('Input.dispatchKeyEvent', { type: text ? 'keyDown' : 'rawKeyDown', ...event, text: text || undefined });
        await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
        await nap(30);
      }
    }
    for (let left = 50; said.length <= i && left; left--) await nap(100);
    if (args.pictures) writeFileSync(join(args.pictures, `${name}-${i}-chrome.ppm`), Buffer.concat([Buffer.from(`P6\n${SIZE.join(' ')}\n255\n`), await pointer.picture(...corner, ...SIZE)]));
  }
  await stop();
  const chrome = said;
  said = [];
  const dir = mkdtempSync(join(tmpdir(), 'editors-')), script = join(dir, 'script');
  const lineOf = ({ key, code, number, held, text }) => [...held.map((of) => `down ${of} ${CODES[of]} ${NUMBERS[of]}`),
    `key ${key === ' ' ? '\\s' : key} ${code} ${number} ${text === ' ' ? '\\s' : text === '\r' ? '\\r' : text}`.trim(), ...held.reverse().map((of) => `up ${of} ${CODES[of]} ${NUMBERS[of]}`)];
  const lines = own.flatMap(([, acts], i) => [...acts.flatMap((act) => {
    if (act.startsWith('press ')) { const [x, y] = act.split(' ').slice(1).map(Number); return [`move ${x} ${y + TOP}`, 'press', 'release', 'wait 300']; }
    return keysOf(act).flatMap((of) => [...lineOf(of), 'wait 30']);
  }), 'wait 400', 'key F8 F8 119', 'wait 400', ...(args.pictures ? [`picture ${join(args.pictures, `${name}-${i}-host.ppm`)}`] : [])]);
  writeFileSync(script, ['wait 500', 'drawn', 'wait 3000', ...lines, 'wait 60000'].join('\n') + '\n');
  last = await hostSession(args, seed, { done: () => said.length === own.length, ms: 120000, extra: ['--disable-solver', '--scripted-window', script, `--window-size=${SIZE[0]},${SIZE[1] + TOP}`] });
  rmSync(dir, { recursive: true, force: true });
  for (const [i, [step]] of own.entries()) {
    const [want, got] = [chrome[i], said[i]].map((of) => JSON.stringify(of));
    rows.push([`${name}: ${step}`, want === got && want !== undefined, want === got ? '' : `Chrome ${want}; host ${got}`]);
  }
}
server.close();
report(rows, last);
