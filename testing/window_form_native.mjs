// Whether a form of a page that came by https: goes out in the clear, in a window with no screen: the browser asks before that, also behind a redirect that
// would have it go so, and nothing leaves until the person says it. When it asks is what InsecureFormNavigationThrottle of Chrome 159.0.8154.112 does.
//
//   node testing/window_form_native.mjs --host <apiclient-host>
"use strict";
import { hostArguments } from './host_session.mjs';
import { plainAndSecure } from './plain_and_secure.mjs';
import { scripted } from './scripted_windows.mjs';
import { IS_MAC, TOP, click, command } from './window_places.mjs';

const args = hostArguments('window_form_native.mjs', ['host']);

/* Each is a row of the page, whose button it is: how the form is sent, and where. */
const PLAIN = 'http://b.test:PORT', FORMS = [
  ['post', `${PLAIN}/post`], ['get', `${PLAIN}/get`], ['post', '/307'], ['get', '/302'], ['post', '/303'], ['post', 'https://b.test:PORT/secure'],
  ['post', 'http://localhost:PORT/own'], ['link', `${PLAIN}/link?a=1`],
];
const row = ([how, to], i) => {
  const style = `style="position:absolute;left:0;top:${i * 50}px;width:300px;height:50px"`;
  return how === 'link' ? `<a href="${to}" ${style}>link</a>` : `<form method=${how} action="${to}"><input type=hidden name=a value=1><button ${style}>${how}</button></form>`;
};
const PAGE = `<!doctype html><title>forms</title><body style="margin:0">${FORMS.map(row).join('')}<script>
fetch('http://127.0.0.1:TOLD/told?ready', { mode: 'no-cors' });</script>`;

let told;
const says = (what) => fetch(`${told}/told?${encodeURIComponent(what)}`);
const server = await plainAndSecure(['a.test', 'b.test'], (scheme) => (req, res) => {
  const { pathname, search } = new URL(req.url, 'http://x'), port = req.headers.host.split(':')[1];
  const page = PAGE.replaceAll('PORT', port).replaceAll('TOLD', new URL(told).port);
  if (pathname === '/') return res.writeHead(200, { 'content-type': 'text/html' }).end(page);
  if (pathname === '/favicon.ico') return res.writeHead(404).end();
  let body = '';
  return req.on('data', (of) => { body += of; }).on('end', async () => {
    await says(`${req.method} ${scheme} ${pathname}${search} ${body}`.trim());
    const status = Number(pathname.slice(1));
    if (status) return res.writeHead(status, { location: `${PLAIN.replace('PORT', port)}/moved${search}` }).end();
    return res.writeHead(200, { 'content-type': 'text/html' }).end(`<script>fetch('http://127.0.0.1:${new URL(told).port}/told?there', { mode: 'no-cors' })</script>`);
  });
});

const start = await scripted(args.host, (pathname, res) => res.writeHead(200, { 'content-type': 'text/html' }).end(`<script>location = 'https://a.test:${server.port}/'</script>`),
  ['--host-resolver-rules', 'MAP * 127.0.0.1', ...server.host]);
const { step, ends, origin, told: told_ } = start;
told = origin;

const press = (i) => [...click(150, TOP + i * 50 + 25), 'wait 700'];
const SENDS = ['key Tab Tab 9', 'key Tab Tab 9', 'key Enter Enter 13'], ESCAPE = ['key Escape Escape 27', 'wait 300'];
const LEFT = 'key ArrowLeft ArrowLeft 37', BACK = ['wait 300', ...IS_MAC ? command(LEFT) : ['down Alt AltLeft 18', LEFT, 'up Alt AltLeft 18']];
await step('the page is there', [], ['ready']);
await step('a form is not sent before the person says so', press(0), [], ['POST http /post a=1']);
await step('nor by Enter alone', ['key Enter Enter 13', 'wait 300'], [], ['POST http /post a=1']);
await step('nor when they leave the question', ESCAPE, [], ['POST http /post a=1']);
await step('it goes where they say so', [...press(0), ...SENDS], ['POST http /post a=1', 'there']);
await step('and back', BACK, ['ready']);
await step('one in the address is asked for too', press(1), [], ['GET http /get?a=1']);
await step('and goes', SENDS, ['GET http /get?a=1', 'there']);
await step('and back again', BACK, ['ready']);
await step('a redirect that has the body go along', press(2), ['POST https /307 a=1'], ['POST http /moved a=1']);
await step('and goes on', SENDS, ['POST http /moved a=1', 'there']);
await step('back once more', BACK, ['ready']);
await step('one that has the address go along', press(3), ['GET https /302?a=1'], ['GET http /moved?a=1']);
await step('and goes on too', SENDS, ['GET http /moved?a=1', 'there']);
await step('back again', BACK, ['ready']);
await step('a redirect that has none go along', press(4), ['POST https /303 a=1', 'GET http /moved', 'there']);
await step('back from it', BACK, ['ready']);
await step('a form that goes by https: is not asked for', press(5), ['POST https /secure a=1', 'there']);
await step('back from there', BACK, ['ready']);
await step('nor one to this machine', press(6), ['POST http /own a=1', 'there']);
await step('back from here', BACK, ['ready']);
await step('nor a link', press(7), ['GET http /link?a=1', 'there']);
const sent = told_().filter((of) => /^(POST|GET) http /.test(of));
start.holds('and nothing else went out in the clear', sent.length === 7, sent.join('; '));
server.closes();
await ends();
