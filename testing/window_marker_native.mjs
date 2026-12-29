// The marker that the person gives an origin: it stands before the address of its pages and on their tabs, in a popup's too, and nowhere else. Two
// names of a loopback server are two origins, and apiclient-host has windows without a screen.
//
//   node testing/window_marker_native.mjs --host <apiclient-host>
"use strict";
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { BACK, MIDDLE, TOP, click, command, type } from './window_places.mjs';

const args = hostArguments('window_marker_native.mjs', ['host']);
const { origin, step, seen, holds, told, ends } = await scripted(args.host, (pathname, res) => {
  const other = `http://localhost:${new URL(origin).port}/other`;
  const link = (to, top, more = '') => `<a href="${to}" ${more} style="position:absolute;left:0;top:${top}px;width:300px;height:100px;background:#0f0"></a>`;
  res.writeHead(200, { 'content-type': 'text/html' }).end(`<!doctype html><title>${pathname}</title>${link(other, 0)}${link('/popup', 100, `onclick="open(this.href, '', 'width=400,height=300'); return false"`)}<script>
    const says = (...of) => fetch('/told?' + encodeURIComponent([location.pathname, ...of].join(' ')));
    onkeydown = (e) => { if (!['Control', 'Shift'].includes(e.key)) says('key', e.key); }; says('loads');</script>`);
}, [], { size: [1000, 700] });

/* Before the address: the label or the marker, and beneath it the colours. Beside the page's title: its colour on the tab. */
const PLACE = click(158, MIDDLE), IN = [152, MIDDLE], ON_TAB = [26, 21], colour = (at) => ['wait 200', ...click(148 + 6 + 26 * at + 13, MIDDLE + 35)];
const NONE = 'edf1f7', GLOBE = '5f6368', RED = 'fad2cf', GREEN = 'ceead6', has = (ground, tab) => `1000x700 ${ground} ${tab}`;
const looks = (what, acts, ground, tab) => seen(what, [...acts, 'wait 200'], [IN, ON_TAB], has(ground, tab));

await step('the first page', [], ['/ loads']);
await looks('has none', [], NONE, GLOBE);
await looks('one is written, with a colour', [...PLACE, ...type('bank'), ...colour(1), 'key Enter Enter 13'], RED, 'd93025');
await step('and the page has the keys again', [...type('k')], ['/ key k']);
holds('but heard none of the words', !told().some((of) => /key [ban]/.test(of)));
await looks('Escape leaves it as it was', [...PLACE, ...type('other'), ...colour(3), 'key Escape Escape 27'], RED, 'd93025');
await step('a popup of the origin', click(150, TOP + 150), ['/popup loads']);
// Behind the button for its site.
await seen('has it before its address', ['window 2', 'drawn'], [[36, 16]], '400x334 fad2cf');
await step('another origin', ['close', 'window 1', ...click(150, TOP + 50)], ['/other loads']);
await looks('has none of it', [], NONE, GLOBE);
await looks('the keys for it write another, which a press on the page keeps', [...command('down Shift ShiftLeft 16', 'key L KeyL 76', 'up Shift ShiftLeft 16'), ...type('two'), ...colour(3), ...click(500, 400)], GREEN, '1e8e3e');
await step('back', BACK, ['/ loads']);
await looks('is the first', [], RED, 'd93025');
await looks('no words are no marker', [...PLACE, 'key Delete Delete 46', 'key Enter Enter 13'], NONE, GLOBE);
await ends();
