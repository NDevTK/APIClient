// Subresource Integrity's answers in the engine and in Chrome: a page states 35 values of `integrity` on a script and on a fetch(),
// and right and wrong ones on a style sheet, a preload, a module, an import map's modules, a redirect, an opaque reply, a reply with
// no body and a data: URL, and says which of them loaded.
//
//   node testing/integrity_native.mjs --host <apiclient-host> (--engine <qjs.cwasm> | --engine-native <qjs-native-none>) --chrome <Chrome's binary>
"use strict";
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { launchChrome } from './chrome_launch.mjs';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.chrome || !(args.engine || args['engine-native'])) {
  console.log('usage: node testing/integrity_native.mjs --host <apiclient-host> (--engine <qjs.cwasm> | --engine-native <qjs-native-none>) --chrome <binary>');
  process.exit(2);
}
// Answers that differ from Chrome's for a reason stated at the site: a response the engine answers itself is compared with nothing.
const KNOWN = { data: 'ok', blob: 'ok', sdata: 'ok' };

const PAGE = `<!doctype html><meta charset=utf-8><body><p id=s>x</p><script>
const D=__D__, d=D.sha256.js, W='A'.repeat(43)+'=', out={};let n=0;const other='http://localhost:'+location.port;
const C={ok:'sha256-'+d,wrong:'sha256-'+W,strongok:'sha256-'+W+' sha384-'+D.sha384.js,strongbad:'sha256-'+d+' sha384-'+W,two:'sha256-'+W+' sha256-'+d,
 unknown:'md5-'+W,empty:'',spaces:'  ',noval:'sha256',dash:'sha256-',upper:'SHA256-'+W,upperok:'SHA256-'+d,hy:'sha-256-'+W,hyok:'sha-256-'+d,url:'sha512-'+D.sha512.url,std512:'sha512-'+D.sha512.js,
 nopad:'sha256-'+d.replace(/=+$/,''),opt:'sha256-'+d+'?x',opt2:'sha256-'+d+'?x?y',optbad:'sha256-'+W+'?x',tab:'md5-a\\tsha256-'+W+'\\n',vt:'md5-a\\vsha256-'+W,ff:'md5-a\\fsha256-'+W,
 badch:'sha256-!!!!',badchok:'sha256-!!!! sha256-'+d,badchstrong:'sha512-!!!! sha256-'+d,badchw:'sha512-!!!! sha256-'+W,extra:'sha256-'+d+'=',trail:'sha256-'+d+'-x',ed:'ed25519-'+W,edok:'ed25519-'+W+' sha256-'+d,qfirst:'?sha256-'+W,noalg:'-'+W,noval384:'sha384 sha256-'+d,nul:'sha256-'+d+'\\0x',short:'sha256-abcd'};
const f=(u,o)=>fetch(u,o).then(r=>'ok',e=>'fail');
const sc=(u,i,co)=>new Promise(r=>{const e=document.createElement('script');if(i!==undefined)e.setAttribute('integrity',i);if(co!==undefined)e.crossOrigin=co;e.onload=()=>r('ok');e.onerror=()=>r('fail');e.src=u+(u.includes('?')?'&':'?')+n++;document.head.append(e)});
const li=(rel,u,i,co,as)=>new Promise(r=>{const e=document.createElement('link');e.rel=rel;if(as)e.as=as;e.integrity=i;if(co!==undefined)e.crossOrigin=co;e.onload=()=>r('ok');e.onerror=()=>r('fail');e.href=u+(u.includes('?')?'&':'?')+n++;document.head.append(e);setTimeout(()=>r('none'),3000)});
const mo=(i)=>new Promise(r=>{const e=document.createElement('script');e.type='module';e.integrity=i;e.onload=()=>r('ok');e.onerror=()=>r('fail');e.src='/mod?'+n++;document.head.append(e)});
(async()=>{
 for(const k in C){out['f.'+k]=await f('/js?'+n++,{integrity:C[k]});out['s.'+k]=await sc('/js',C[k]);}
 const E='sha256-'+D.sha256.empty;
 out.nullbody=await f('/null',{integrity:E});out.nullwrong=await f('/null',{integrity:'sha256-'+W});out.nullunk=await f('/null',{integrity:'md5-x'});out.nullnone=await f('/null',{});
 out.head=await f('/js',{method:'HEAD',integrity:E});out.headunk=await f('/js',{method:'HEAD',integrity:'md5-x'});
 out.emptyok=await f('/empty',{integrity:E});out.emptybad=await f('/empty',{integrity:C.wrong});
 out.redir=await f('/redir',{integrity:C.ok});out.redirbad=await f('/redir',{integrity:C.wrong});
 out.opaque=await sc(other+'/js',C.ok);out.opaquenone=await sc(other+'/js');out.opaqueunk=await sc(other+'/js','md5-x');out.opaquews=await sc(other+'/js',' ');out.opaquecors=await sc(other+'/js?cors',C.ok);out.cors=await sc(other+'/js?cors',C.ok,'');out.corsbad=await sc(other+'/js?cors',C.wrong,'');
 out.fopaque=await f(other+'/js',{mode:'no-cors',integrity:C.ok});out.fopaqueunk=await f(other+'/js',{mode:'no-cors',integrity:'md5-x'});
 out.css=await li('stylesheet','/css','sha256-'+D.sha256.css);out.csscolor=getComputedStyle(s).color;out.cssbad=await li('stylesheet','/css',C.wrong);
 out.mp=await li('modulepreload','/mod','sha256-'+D.sha256.mod);out.mpbad=await li('modulepreload','/mod',C.wrong);
 out.pre=await li('preload','/js',C.ok,undefined,'script');out.prebad=await li('preload','/js',C.wrong,undefined,'script');
 out.mod=await mo('sha256-'+D.sha256.mod);out.modbad=await mo(C.wrong);
 const im=document.createElement('script');im.type='importmap';im.textContent=JSON.stringify({imports:{},integrity:{'/mod?im1':C.wrong,'/mod?im2':'sha256-'+D.sha256.mod,'/mod?im3':C.wrong,'/mod?im4':C.wrong,'/mod?im5':C.wrong,'/mod?im6':C.wrong}});document.head.append(im);
 out.im1=await import('/mod?im1').then(()=>'ok',()=>'fail');out.im2=await import('/mod?im2').then(()=>'ok',()=>'fail');
 const top=(u,i)=>new Promise(r=>{const e=document.createElement('script');e.type='module';if(i!==undefined)e.setAttribute('integrity',i);e.onload=()=>r('ok');e.onerror=()=>r('fail');e.src=u;document.head.append(e)});
 out.imtop=await top('/mod?im3');out.imempty=await top('/mod?im4','');
 const pre=(u,i)=>new Promise(r=>{const e=document.createElement('link');e.rel='modulepreload';if(i!==undefined)e.setAttribute('integrity',i);e.onload=()=>r('ok');e.onerror=()=>r('fail');e.href=u;document.head.append(e)});
 out.impre=await pre('/mod?im5');out.impreempty=await pre('/mod?im6','');
 out.data=await f('data:text/plain,hi',{integrity:C.wrong});out.blob=await f(URL.createObjectURL(new Blob(['x'])),{integrity:C.wrong});out.sdata=await sc('data:text/javascript,1//',C.wrong);
 out.ran=window.ran;
 fetch('/said', { method: 'POST', body: JSON.stringify(out) });
})();
</script>
`;
const JS = 'window.ran=(window.ran||0)+1;\n', CSS = '#s{color:rgb(1,2,3)}\n', MODULE = 'export default 7;\n';
const hash = (a, text, form = 'base64') => createHash(a).update(text).digest(form);

const ours = await answers((port) => {
  const profile = mkdtempSync(join(tmpdir(), 'integrity-')), env = { ...process.env };
  for (const k of Object.keys(env)) if (/^https?_proxy$/i.test(k)) delete env[k];
  const engine = args.engine ? ['--engine', args.engine] : ['--engine-native', args['engine-native']];
  const host = spawn(args.host, [...engine, '--net-process', join(dirname(args.host), 'apiclient-net-process'), '--user-data-dir', profile,
                                 '--host-resolver-rules', 'MAP * 127.0.0.1', '--seed', `http://127.0.0.1:${port}/`],
                     { stdio: ['ignore', 'ignore', 'ignore'], env });
  const ended = new Promise((r) => host.on('close', r));
  return async () => { host.kill('SIGTERM'); await ended; rmSync(profile, { recursive: true, force: true }); };
}, 240000);
const theirs = await answers((port) => {
  const c = launchChrome(args.chrome, `http://127.0.0.1:${port}/`, ['--host-resolver-rules=MAP * 127.0.0.1', '--no-proxy-server']);
  return () => c.stop();
}, 60000);

let failed = !ours || !theirs;
if (failed) console.log(`  FAIL ${ours ? 'Chrome' : 'the engine'} said nothing`);
else {
  const names = Object.keys(theirs).filter((k) => k !== 'ran'), other = names.filter((k) => ours[k] !== theirs[k] && ours[k] !== KNOWN[k]);
  failed = other.length > 0;
  console.log(`  ${failed ? 'FAIL' : 'PASS'} ${names.length} loads: what each states and Chrome's answer to it`);
  for (const k of names.filter((n) => ours[n] !== theirs[n])) console.log(`    ${k}: Chrome ${theirs[k]}, ours ${ours[k]}${k in KNOWN ? ' (known)' : ''}`);
}
process.exit(failed ? 1 : 0);

/** What the page said in the browser that `open` starts, or null when `ms` went by. */
async function answers(open, ms) {
  let said;
  const word = new Promise((r) => { said = r; });
  const server = createServer((req, res) => {
    let body = '';
    req.on('data', (d) => { body += d; });
    req.on('end', () => {
      const url = new URL(req.url, 'http://x');
      if (url.pathname === '/said') { res.writeHead(204); res.end(); return said(JSON.parse(body)); }
      if (url.pathname === '/null') { res.writeHead(204); return res.end(); }
      if (url.pathname === '/redir') { res.writeHead(302, { Location: '/js?' }); return res.end(); }
      if (url.pathname === '/') {
        const d = Object.fromEntries(['sha256', 'sha384', 'sha512'].map((a) =>
          [a, { js: hash(a, JS), css: hash(a, CSS), mod: hash(a, MODULE), empty: hash(a, ''), url: hash(a, JS, 'base64url') }]));
        res.writeHead(200, { 'Content-Type': 'text/html' });
        return res.end(PAGE.replace('__D__', JSON.stringify(d)));
      }
      const [type, text] = { '/css': ['text/css', CSS], '/mod': ['text/javascript', MODULE], '/empty': ['text/javascript', ''] }[url.pathname]
        ?? ['text/javascript', JS];
      const headers = { 'Content-Type': type, 'Content-Length': Buffer.byteLength(text) };
      if (url.searchParams.has('cors')) headers['Access-Control-Allow-Origin'] = '*';
      res.writeHead(200, headers);
      res.end(req.method === 'HEAD' ? undefined : text);
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const close = open(server.address().port);
  const answer = await Promise.race([word, new Promise((r) => setTimeout(() => r(null), ms))]);
  await close();
  server.closeAllConnections();
  server.close();
  return answer;
}
