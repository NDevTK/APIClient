// A window that the system draws no frame for, as on GNOME under Wayland: the browser's own buttons at the end of the tab strip, and the strip that the
// person takes it by. A loopback server serves the pages, and apiclient-host has windows without a screen, which say what the system is to do.
//
//   node testing/window_frame_native.mjs --host <apiclient-host>
"use strict";
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { TOP, click, command } from './window_places.mjs';

const args = hostArguments('window_frame_native.mjs', ['host']);
const page = (name, more = '') => `<!doctype html><title>${name}</title><body style="background:#0f0">${more}<script>
  const says = (...of) => fetch('/told?' + encodeURIComponent(['${name}', ...of].join(' ')));
  onresize = () => says('resized', innerWidth); says('loads', innerWidth);</script>`;
const PAGES = {
  '/': page('first', '<button style="position:absolute;left:0;top:0;width:300px;height:100px" onclick="open(\'/popup\', \'\', \'width=400,height=300\')">popup</button>'),
  '/popup': page('popup'),
};
const { step, seen, ends } = await scripted(args.host, (pathname, res) => {
  const found = PAGES[pathname];
  return res.writeHead(found ? 200 : 204, { 'content-type': 'text/html' }).end(found);
}, [], { size: [1000, 700] });

/* How far each of the buttons is from the right edge, and a place of the strip that no tab and no button has. */
const LESS = 85, LARGE = 51, CLOSE = 17, GRIP = 700;
const does = (what, window = '') => `[window${window}] @FRAMES ${what}`;
const drag = (x, y, far) => [`move ${x} ${y}`, 'press', `move ${x + far} ${y}`];

await step('the first page', [], ['first loads 1000']);
await step('a frame of the system leaves the strip alone', [...drag(GRIP, 18, 20), 'release', ...click(1000 - CLOSE, 18)], [], [does('moves')]);
await step('the browser draws its own', ['unframed'], []);
await seen('with its buttons', ['drawn'], [[1000 - CLOSE, 19], [1000 - LARGE, 19]], '1000x700 202124 d3e3fd');
await step('the strip moves the window once it is dragged', drag(GRIP, 18, 8), [], [does('moves')]);
await step('so far', [`move ${GRIP + 9} 18`], [does('moves')]);
await step('a tab that is alone does so too', drag(60, 18, 20), [does('moves')]);
await step('two presses enlarge it', [`move ${GRIP} 18`, 'press', 'release', 'press', 'release'], [does('enlarges')]);
await step('and its button has it as it was', click(1000 - LARGE, 18), [does('enlarges')]);
await step('a button that is left does nothing', [`move ${1000 - LESS} 18`, 'press', `move ${GRIP} 300`, 'release'], [], [does('minimises'), does('moves')]);
await step('one that is let go acts', click(1000 - LESS, 18), [does('minimises')]);
await step('the second button has the menu of the system', [`move ${GRIP} 18`, 'press secondary', 'release secondary'], [does(`menu ${GRIP} 18`)]);
await step('a second tab', command('key t KeyT 84'), []);
await step('one of two moves no window', [...drag(300, 18, 20), 'release'], [], [does('moves')]);
await step('which closes', command('key w KeyW 87'), []);
await seen('and the first page is there', ['drawn'], [[500, 400]], '1000x700 00ff00');
await step('a popup', click(150, TOP + 50), ['[window 2] @OPENED 0 0 400 334', 'popup loads 400']);
await step('has them beside its address', ['window 2', 'unframed', ...drag(200, 17, 20)], [does('moves', ' 2')]);
await step('and closes by its own', click(400 - CLOSE, 17), ['[window 2] @CLOSED']);
await step('so does the last', ['window 1', ...click(1000 - CLOSE, 18)], []);
await ends();
