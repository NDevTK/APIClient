// header Cross-Origin-Embedder-Policy: require-corp
// What a worker does with memory that agents share: it stands still in Atomics.wait and in memory.atomic.wait.
const tries=(f)=>{try{const v=f();return v&&typeof v==='object'?Object.prototype.toString.call(v):v}catch(e){return `${e.name}: ${e.message}`}};
const M=new WebAssembly.Memory({initial:1,maximum:2,shared:true}),i=new Int32Array(M.buffer);
postMessage([crossOriginIsolated,typeof SharedArrayBuffer,tries(()=>Atomics.wait(i,0,0,20)),tries(()=>Atomics.wait(i,0,1,20)),tries(()=>Atomics.wait(i,0,0,0))].join());
// A module of `w`, an i32 wait of an address, a number and nanoseconds, and `n`, a notify of an address and a count.
const mod=(flag)=>new Uint8Array([0,97,115,109,1,0,0,0, 1,14,2,0x60,3,0x7f,0x7f,0x7e,1,0x7f,0x60,2,0x7f,0x7f,1,0x7f, 2,9,1,1,109,1,109,2,flag,1,2, 3,3,2,0,1, 7,9,2,1,119,0,0,1,110,0,1, 10,25,2,12,0,0x20,0,0x20,1,0x20,2,0xfe,1,2,0,0x0b,10,0,0x20,0,0x20,1,0xfe,0,2,0,0x0b]);
const inst=(flag,memory)=>{const b=mod(flag);return new WebAssembly.Instance(new WebAssembly.Module(b),{m:{m:memory}}).exports};
let e;postMessage(String(tries(()=>{e=inst(3,M);return [e.w(0,0,5000000n),e.w(0,1,5000000n),e.w(0,0,0n),e.n(0,1)].join()})));
postMessage(String(tries(()=>inst(1,new WebAssembly.Memory({initial:1,maximum:2})).w(0,0,5000000n))));
onmessage=({data:{b,m}})=>{const i=new Int32Array(b);postMessage(['got',b.byteLength,m.buffer.byteLength,Object.prototype.toString.call(b)].join());let x;try{x=inst(3,m)}catch(e){x=String(e)};postMessage('waits');const r=Atomics.wait(i,0,0);i[5]=9;postMessage(r);postMessage(x.w(8,0,-1n));const t=performance.now(),e=Atomics.wait(i,7,0,40);postMessage([e,performance.now()-t>=39].join());const l=new BigInt64Array(b,512);postMessage(Atomics.wait(l,0,0n,30));Atomics.wait(i,9,0)};
