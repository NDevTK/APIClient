// An element that has the whole screen: for whose act it gets it, how large its page is then, what the browser says over it, and what takes it back. A
// loopback server serves the pages, one with frames of another origin and one of its own, and apiclient-host has windows without a screen.
//
//   node testing/window_full_screen_native.mjs --host <apiclient-host>
//
// What elements, frames and events are in it was asked of Chrome 159.0.8154.112 (renderer/page/tests/cases/full-screen.html).
"use strict";
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { TOP, click, command } from './window_places.mjs';

const args = hostArguments('window_full_screen_native.mjs', ['host']);

const COMMON = `const says = (...of) => fetch('/told?' + encodeURIComponent(of.join(' ')));
const has = () => [document.fullscreenElement?.id ?? 'none', innerWidth + 'x' + innerHeight, matchMedia('(display-mode: fullscreen)').matches].join(' ');
const asks = (r) => r.requestFullscreen().catch((why) => says(name_, 'refused', why.message));
document.onfullscreenchange = () => says(name_, 'change', has());`;
/* Each click on the first page does the next of these. */
const DOES = ['asks(a)', 'asks(a)', 'asks(a)', `asks(a); setTimeout(() => says('answered', alert('x')), 900)`, 'asks(a)', `asks(a); setTimeout(() => { location = '/next' }, 900)`];
const PLACES = { f: 0, g: 400, h: 800 };
const inner = (id, more = '', host = 'http://localhost:PORT') => `<iframe id=${id} src="${host}/inner" ${more} style="position:absolute;top:300px;left:${PLACES[id]}px;width:300px;height:200px;border:0"></iframe>`;
const PAGES = {
  '/': `<!doctype html><title>First</title><body style="background:#00f;margin:0"><div id=a style="background:#0a0;height:100px"></div>${inner('f', 'allow=fullscreen')}${inner('g')}${inner('h', '', '')}
    <script>const name_ = 'page'; ${COMMON} const does = [${DOES.map((of) => `() => { ${of} }`)}]; onclick = () => does.shift()(); asks(a);</script>`,
  '/inner': `<!doctype html><body style="background:#a00;margin:0"><p id=p style="background:#aa0;height:100px;margin:0"></p>
    <script>const name_ = 'frame'; ${COMMON} onclick = () => document.fullscreenElement ? document.exitFullscreen() : asks(p);</script>`,
  '/next': `<!doctype html><title>Next</title><script>const name_ = 'next'; ${COMMON} addEventListener('load', () => setTimeout(() => says('next', has()), 900)); onclick = () => { location = '/late' };</script>`,
  '/late': `<!doctype html><title>Late</title><body style="margin:0"><div id=r style="height:100px"></div>${inner('f', 'allow=fullscreen')}<script>const name_ = 'late'; ${COMMON} onclick = () => asks(r); for (const kind of ['resize', 'fullscreenchange']) addEventListener(kind, () => { for (const until = performance.now() + 900; performance.now() < until;); }); addEventListener('load', () => setTimeout(() => says('late'), 900));</script>`,
};

const { step, seen, ends } = await scripted(args.host, (pathname, res) => {
  const page = PAGES[pathname]?.replaceAll('PORT', res.socket.localPort);
  return res.writeHead(page ? 200 : 204, { 'content-type': 'text/html' }).end(page);
}, ['--host-resolver-rules', 'MAP * 127.0.0.1']);

const page = click(700, TOP + 50), ESCAPE = ['key Escape Escape 27'], OFF = `page change none 1400x${900 - TOP} false`, ON = 'page change a 1400x900 true';
await step('nobody has it without an act', [], ['page refused Permissions check failed']);
await step('an element has all of the window', page, [ON]);
await seen('and the browser says so above it', [], [[700, 5], [700, 50], [700, 600], [5, 895]], '1400x900 00aa00 202124 00aa00 00aa00');
await step('until Escape', ESCAPE, [OFF]);
await seen('by which all is as before', [], [[700, 5], [700, TOP + 50], [1390, TOP + 600]], '1400x900 d3e3fd 00aa00 0000ff');
await step('the document in a frame may where its container says so', click(150, TOP + 350), ['page change f 1400x900 true', 'frame change p 1400x900 true']);
await seen('and is all that is seen', [], [[5, 5], [1390, 895]], '1400x900 aaaa00 aaaa00');
await step('and gives it back itself', click(700, 600), ['frame change none 300x200 false', OFF]);
await step('not where it says nothing', click(550, TOP + 350), ['frame refused Disallowed by permissions policy'], ['page change g 1400x900 true']);
await step('one of the page\'s own origin may, and hears of it', click(950, TOP + 350), ['page change h 1400x900 true', 'frame change p 1400x900 true']);
await step('and gives it back itself', click(700, 600), ['frame change none 300x200 false', OFF]);
await step('F11 is for both', [...page, 'wait 700', 'key F11 F11 122'], [ON, OFF]);
// A page that nobody sees has no frame, and so no event.
await step('another tab takes it', [...page, 'wait 700', ...command('key t KeyT 84'), 'wait 700', ...command('key w KeyW 87')], [ON, OFF]);
await step('so does a question of the page', [...page, 'wait 2500', 'key Enter Enter 13'], [ON, 'answered ', OFF]);
await step('a page that has it stands above no other', [...page, 'wait 300', ...ESCAPE], [ON, OFF]);
await step('and the next one has its own size', page, [ON, `next none 1400x${900 - TOP} false`]);
await step('a page', page, ['late']);
// A window that a system makes larger, and back, long after the bars of the browser are gone, and a page that is long at the event.
const LATE = 'fills 1600 1000 700';
await step('it hears of it with the size that the window has then', [LATE, ...click(700, TOP + 50)], ['late change r 1600x1000 true']);
await step('and once it has it no more', ESCAPE, [`late change none 1400x${900 - TOP} false`]);
// The one around the frame is still long at hearing that it has the screen no more as this one asks for it.
await step('and so does the document in a frame, behind a page that takes its time', click(150, TOP + 350), ['late change f 1600x1000 true', 'frame change p 1600x1000 true']);
await step('both ways', click(700, 600), [`late change none 1400x${900 - TOP} false`, 'frame change none 300x200 false']);
await ends();
