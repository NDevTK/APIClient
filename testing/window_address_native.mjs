// Whose page it is that the person sees, as the address bar says it, whatever the page does: an address that a page only goes to is not there before
// its document is, and one that the person goes to is. A page of 127.0.0.1 is the attacker, localhost is whom it plays, and never answers. The
// bar is compared as it is drawn, in a window without a screen.
//
//   node testing/window_address_native.mjs --host <apiclient-host>
"use strict";
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { ADDRESS, BACK, TOP, MIDDLE, click, command, type } from './window_places.mjs';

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
  const page = { '/': first, '/named': `<!doctype html><title>x</title><body>${link(0, `location = '${named}'; void 0`)}<script>${says} says('named', document.referrer.split('/').pop())</script>`, '/opens': link(0, "open('/plain', '_blank', 'popup,width=300,height=400'); void 0"), '/plain': `<!doctype html><title>x</title><script>${says} says('plain')</script>` }[pathname];
  res.writeHead(page ? 200 : 204, { 'content-type': 'text/html' }).end(page);
}, ['--host-resolver-rules', 'MAP * 127.0.0.1'], { size: [1000, 800] });
const slow = origin.replace('127.0.0.1', 'localhost') + '/slow';
// Without the sign beside it, which says that something loads.
const BAR = [130, MIDDLE - 14, 700, MIDDLE + 18], POPUP = [0, 0, 500, 26];
const T = 'key t KeyT 84';
const enter = [...type(slow), 'key Enter Enter 13 \\r', 'wait 700'];

await step('the page is there', [], ['there']);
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
// Of a page that came by HTTP the bar begins with the words for that, whatever its host is. The way to this machine itself is none that others are on.
const WORDS = [130, 44, 182, 76], port = new URL(origin).port;
const goes = (host, path) => [...ADDRESS, ...command('key a KeyA 65'), ...type(`http://${host}:${port}/${path}`), 'key Enter Enter 13 \\r', 'wait 1000', 'drawn', 'wait 600'];
const [one, other] = [await area([...command('key 1 Digit1 49'), ...goes('127.0.0.1', 'plain')], WORDS), await area(goes('localhost', 'plain'), WORDS)];
const [far, farther] = [await area(goes('shop.test', 'plain'), WORDS), await area(goes('another.name.test', 'plain'), WORDS)];
holds('a page that came by HTTP is said to be not secure', one === other && far === farther && far !== one);
// The words are part of the button, which shows what the site may do.
const under = [120, TOP, 500, 300], page = await area(['wait 300'], under);
holds('and the words show what the site may do', page !== await area([...click(190, MIDDLE), 'wait 900', 'drawn'], under));
holds('until Escape', page === await area(['key Escape Escape 27', 'wait 700', 'drawn'], under));
const opens = (host) => [...goes(host, 'opens'), ...click(200, TOP + 50)];
await step('one of a long name opens a popup', opens('a'.repeat(60) + '.test'), ['[window 3] @OPENED 0 0 300 434', 'plain']);
const long = await area(['window 3', 'drawn'], [0, 0, 80, 26]);
await step('and one of a short', ['window 1', ...opens('b.test')], ['[window 4] @OPENED 0 0 300 434', 'plain']);
holds('above which it is said too, however long the host is', long === await area(['window 4', 'drawn'], [0, 0, 80, 26]));
await step('the windows close', ['window 4', 'close', 'window 3', 'close', 'window 2', 'close', 'window 1', 'close'], ['[window 2] @CLOSED']);
await ends();
