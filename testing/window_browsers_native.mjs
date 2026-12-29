// The windows of the system that the person opens: by Ctrl+N, by a link with Shift, and by a tab that is taken off the strip of its window, whose page
// goes along as it stands, and into the strip of another. A loopback server serves the pages, and apiclient-host has windows without a screen, whose
// script says which one an act is for.
//
//   node testing/window_browsers_native.mjs --host <apiclient-host>
"use strict";
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { TOP, click, command } from './window_places.mjs';

const args = hostArguments('window_browsers_native.mjs', ['host']);

const page = (name, colour, more = '') => `<!doctype html><title>${name}</title><body style="background:${colour}">${more}<script>let count = 0;
  const says = (...of) => fetch('/told?' + encodeURIComponent(['${name}', ...of].join(' ')));
  onkeydown = (e) => { if (!e.ctrlKey && !e.metaKey && !['Control', 'Meta', 'Shift'].includes(e.key)) says('key', e.key, ++count); };
  document.onvisibilitychange = () => says(document.visibilityState);
  onresize = () => says('resized', outerWidth, outerHeight, screenX, screenY);
  says('loads', document.visibilityState, Boolean(opener), toolbar.visible);</script>`;
const link = (to, top) => `<a href="${to}" style="position:absolute;left:0;top:${top}px;width:400px;height:100px;background:#f00"></a>`;
const PAGES = { '/': page('first', '#00f', link('/apart', 0) + link('/taken', 100)), '/apart': page('apart', '#0a0'), '/taken': page('taken', '#0ff'), '/own': page('own', '#ff0') };

const { origin, step, seen, holds, startsAgain, ends } = await scripted(args.host, (pathname, res) => {
  const found = PAGES[pathname];
  return res.writeHead(found ? 200 : 204, { 'content-type': 'text/html' }).end(found);
}, [], { isSeeded: false, size: [1000, 700] });

const held = (name, ...acts) => [`down ${name}`, ...acts, `up ${name}`];
const SHIFT = 'Shift ShiftLeft 16';
const key = (name) => `key ${name} Key${name.toUpperCase()} ${name.toUpperCase().charCodeAt(0)} ${name}`;
const drag = (from, to) => [`move ${from}`, 'press', `move ${from.split(' ')[0]} 30`, `move ${to}`, 'release'];

await step('a start with no address has the person write it', [`copied ${origin}/`, ...command('key v KeyV 86'), 'key Enter Enter 13 \\r'], ['first loads visible false true']);
await step('Ctrl+N opens a window as large as the last', command('key n KeyN 78'), ['[window 2] @OPENED 0 0 1000 700'], ['first key n 1']);
await step('whose address the person writes', ['window 2', `copied ${origin}/own`, ...command('key v KeyV 86'), 'key Enter Enter 13 \\r'], ['own loads visible false true']);
await step('which has its keys', [key('a')], ['own key a 1']);
await step('the first goes on', ['window 1', key('b')], ['first key b 1']);
await step('Shift has a link open in a window of its own', held(SHIFT, ...click(200, TOP + 50)), ['[window 3] @OPENED 0 0 1000 700', 'apart loads visible false true'], ['first hidden']);
await step('Ctrl has one stand behind', command(...click(200, TOP + 150)), ['taken loads hidden false true']);
await step('the person goes to it', click(300, 18), ['taken visible', 'first hidden']);
await step('and has a key', [key('c')], ['taken key c 1']);
await step('its tab comes off the strip, with its page as it stands', drag('300 18', '500 400'), ['[window 4] @OPENED 440 382 1000 700', 'first visible'], ['taken loads visible false true', 'taken hidden']);
await seen('which is drawn there', ['window 4'], [[500, 400]], '1000x700 00ffff');
await step('and has not lost what it had', [key('d')], ['taken key d 2']);
await step('Ctrl+N opens another a little beside it', command('key n KeyN 78'), ['[window 5] @OPENED 450 392 1000 700']);
await step('which its button closes', ['window 5', 'close'], ['[window 5] @CLOSED']);
await seen('the first window shows the tab beside it', ['window 1'], [[500, 400]], '1000x700 0000ff');
await step('a tab alone goes into the strip of another window, whose own window closes', ['window 4', ...drag('60 18', '-300 -370')], ['[window 4] @CLOSED', 'first hidden'], ['taken loads visible false true', 'taken hidden']);
await step('and has the keys there', ['window 1', key('e')], ['taken key e 3']);
await seen('where it is drawn', [], [[500, 400]], '1000x700 00ffff');
await step('a tab alone takes its window along', ['window 2', ...drag('60 18', '160 118')], ['[window 2] @STANDS 100 100 1000 700']);
await step('a window with two tabs closes, and Ctrl+Shift+T has it again, of which one tab loads', ['window 1', 'close', 'wait 500', 'window 3', ...command(...held(SHIFT, 'key T KeyT 84'))], ['[window 6] @OPENED 0 0 1000 700', 'taken loads visible false true'], ['first loads visible false true', 'first loads hidden false true']);
await step('the other loads as the person goes to it', ['window 6', ...click(300, 18)], ['first loads visible false true', 'taken hidden']);
await step('a tab of it closes', command('key w KeyW 87'), ['taken visible']);
await step('and from another window comes back into it', ['window 3', ...command(...held(SHIFT, 'key T KeyT 84'))], ['first loads visible false true', '[window 6] @RAISED']);
await step('each window closes alone', ['window 2', 'close', 'window 6', 'close', 'window 3', key('f')], ['[window 2] @CLOSED', '[window 6] @CLOSED', 'apart key f 1']);
const second = startsAgain();
await step('a second start with no address opens a window', [], ['[window 7] @OPENED 0 0 1000 700'], ['[window 3] @RAISED']);
holds('and ends at once', await second === 0);
await step('whose button closes it', ['window 7', 'close', 'window 3'], ['[window 7] @CLOSED']);
await step('and the last ends the session', ['close'], ['[window 3] @CLOSED']);
await ends();
