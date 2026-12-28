// Whose page it is that the person sees, as the address bar says it, whatever the page does: an address that a page only goes to is not there before
// its document is, and one that the person goes to is. A page of 127.0.0.1 is the attacker, localhost is whom it plays, and never answers. The
// bar is compared as it is drawn, in a window without a screen.
//
//   node testing/window_address_native.mjs --host <apiclient-host>
"use strict";
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { BACK, TOP, click, command, type } from './window_places.mjs';

const args = hostArguments('window_address_native.mjs', ['host']);
const link = (top, does) => `<a href="javascript:${does}" style="position:absolute;left:0;top:${top}px;width:400px;height:100px;background:#f00"></a>`;
const says = "const says = (...of) => fetch(origin + '/told?' + encodeURIComponent(of.join(' ')));";
const { origin, step, area, holds, ends } = await scripted(args.host, (pathname, res) => {
  const host = `127.0.0.1:${res.socket.localPort}`;
  const other = `http://localhost:${res.socket.localPort}/slow`;
  const first = `<!doctype html><title>x</title><body>${link(0, `location = '${other}'; void says('goes')`)}${link(100, "w = open('/plain', '_blank', 'popup,width=500,height=400'); void 0")}
    ${link(200, `w.location = '${other}'; void says('sends it')`)}${link(300, `w = open('${other}'); w.document.body.innerHTML = 'log in'; void says('writes')`)}
    <a href="/named" style="position:absolute;left:0;top:500px;width:400px;height:100px;background:#00f"></a>
    <a href="${other}" target=_blank rel=noopener style="position:absolute;left:0;top:400px;width:400px;height:100px;background:#0f0"></a><script>${says} says('there')</script>`;
  if (pathname === '/slow') return;
  const named = `http://localhost%20%20:x@${host}/named`;
  const page = { '/': first, '/named': `<!doctype html><title>x</title><body>${link(0, `location = '${named}'; void 0`)}<script>${says} says('named', document.referrer.split('/').pop())</script>`, '/plain': `<!doctype html><title>x</title><script>${says} says('plain')</script>` }[pathname];
  res.writeHead(page ? 200 : 204, { 'content-type': 'text/html' }).end(page);
});
const slow = origin.replace('127.0.0.1', 'localhost') + '/slow';
// Without the sign beside it, which says that something loads.
const BAR = [130, 44, 700, 76], POPUP = [0, 0, 500, 26];
const T = 'key t KeyT 84';
const enter = [...type(slow), 'key Enter Enter 13 \\r', 'wait 700'];

await step('the page is there', ['resize 1000 800'], ['there']);
const own = await area(['drawn'], BAR);
await step('it goes to another page', click(200, TOP + 550), ['named ']);
const named = await area(['drawn'], BAR);
await step('and that to itself, with the name of a person that is one of a host', click(200, TOP + 50), ['named named']);
holds('which nobody sees above it', named === await area(['drawn'], BAR) && named !== own);
await step('the person goes back to the first', [...BACK, 'wait 700', ...BACK], ['there']);
await step('it goes to one that never answers', click(200, TOP + 50), ['goes']);
holds('and its own address stands above it', own === await area(['wait 700'], BAR));
await step('it opens a popup', click(200, TOP + 150), ['[window 2] @OPENED 0 0 500 434', 'plain']);
const popup = await area(['window 2', 'drawn'], POPUP);
await step('and sends that on', ['window 1', ...click(200, TOP + 250)], ['sends it']);
holds('whose own address stands there', popup === await area(['window 2', 'wait 700'], POPUP));
await step('it opens a tab for the address, and writes into the empty one', ['window 1', ...click(200, TOP + 350)], ['writes']);
const written = await area(['wait 700'], BAR);
const typed = await area([...command(T), ...enter], BAR);
holds('one that the person went to is there at once', typed !== own);
holds('and was not above what the page wrote', written !== typed && written !== own);
await area(command("key 1 Digit1 49"), BAR);
const alone = await area([...click(200, TOP + 450), 'wait 700'], BAR);
holds('a tab in which nothing stands says where it goes', alone === typed);
await step('the windows close', ['window 2', 'close', 'window 1', 'close'], ['[window 2] @CLOSED']);
await ends();
