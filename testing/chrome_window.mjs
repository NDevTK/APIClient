// Real Chrome's window on an X server, whose page has a size that is asked for, for a check that compares its pixels and what a person's hand
// does in it: the page by Chrome's DevTools protocol, the pointer as `x11_pointer.mjs` has it.
"use strict";
import { launchChrome } from './chrome_launch.mjs';
import { notRun } from './host_session.mjs';
import { pointerOf } from './x11_pointer.mjs';

const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (what, ms) => { for (const end = Date.now() + ms; !what() && Date.now() < end;) await nap(100); return what(); };

/** `send(method, params)`, `evaluate(expression)`, `pointer`, where the page begins on the screen as `corner`, and `stop()`. */
export async function chromeWindow(chrome, SIZE, flags = []) {
  if (process.platform !== 'linux') notRun("the hand in Chrome's window is one of X11 (x11_pointer.mjs)");
  const devtools = 20000 + (process.pid % 20000);
  const c = launchChrome(chrome, 'about:blank', ['--no-proxy-server', '--host-resolver-rules=MAP * 127.0.0.1', '--site-per-process', '--disable-smooth-scrolling', '--disable-lcd-text', `--remote-debugging-port=${devtools}`, ...flags]);
  let target = null;
  await until(() => { fetch(`http://127.0.0.1:${devtools}/json`).then((r) => r.json()).then((all) => { target ??= all.find((of) => of.type === 'page'); }, () => {}); return target; }, 30000);
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r) => { socket.onopen = r; });
  let count = 0;
  const waits = new Map();
  socket.onmessage = ({ data }) => { const { id, result } = JSON.parse(data); waits.get(id)?.(result); };
  const send = (method, params = {}) => new Promise((r) => { waits.set(++count, r); socket.send(JSON.stringify({ id: count, method, params })); });
  await send('Page.bringToFront');
  const evaluate = async (of) => JSON.parse((await send('Runtime.evaluate', { expression: `JSON.stringify(${of})` })).result.value);
  const { windowId } = await send('Browser.getWindowForTarget');
  const bounds = (width, height) => send('Browser.setWindowBounds', { windowId, bounds: { left: 0, top: 0, width, height } });
  let place = null;
  for (let left = 40; left && `${place?.slice(0, 2)}` !== `${SIZE}`; left--) {
    // The page follows its window after a while, and what is around it is known once it is there.
    const [outer, inner] = await evaluate('[[outerWidth, outerHeight], [innerWidth, innerHeight]]');
    if (outer[0] > inner[0] - 1 && outer[1] > inner[1]) await bounds(SIZE[0] + outer[0] - inner[0], SIZE[1] + outer[1] - inner[1]);
    await nap(500);
    place = await evaluate('[innerWidth, innerHeight, screenX + (outerWidth - innerWidth) / 2, screenY + outerHeight - innerHeight]');
  }
  if (`${place.slice(0, 2)}` !== `${SIZE}`) { await c.stop(); throw new Error(`Chrome's page is ${place}`); }
  const pointer = await pointerOf(c.pid());
  return { send, evaluate, pointer, corner: place.slice(2), stop: async () => { pointer.close(); await c.stop(); } };
}
