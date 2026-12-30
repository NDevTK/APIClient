// A sound server for checks of what a browser lets be heard: it says what PulseAudio 0.9.11 does (src/pulsecore/protocol-native.c, version 13 of the protocol), has one
// device, plays by the machine's clock what it is given, and keeps that. A program finds it by `PULSE_SERVER=unix:<path>`.
"use strict";
import { createServer } from 'node:net';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

export const RATE = 48000;
const REPLY = 2, REQUEST = 61, NOBODY = 0xffffffff;
const COMMAND = { create: 3, deletes: 4, auth: 8, name: 9, latency: 14, server: 20, sink: 21, sinks: 22, source: 23, sources: 24, cork: 41, flush: 42 };

/* What a message has: its values by their letters (src/pulsecore/tagstruct.c). */
function values(bytes) {
  const all = [];
  for (let at = 0; at < bytes.length;) {
    const letter = String.fromCharCode(bytes[at++]);
    const take = (size) => bytes.subarray(at, at += size);
    if (letter === 'L') all.push(take(4).readUInt32BE());
    else if (letter === 'B') all.push(take(1)[0]);
    else if ('URr'.includes(letter)) all.push(take(8).readBigInt64BE());
    else if (letter === 'T') all.push(take(8));
    else if (letter === 't') { all.push(take(bytes.indexOf(0, at) - at).toString()); at++; }
    else if (letter === 'N') all.push(null);
    else if ('10'.includes(letter)) all.push(letter === '1');
    else if (letter === 'x') all.push(take(take(4).readUInt32BE()));
    else if (letter === 'a') { const [format, channels] = take(2); all.push({ format, channels, rate: take(4).readUInt32BE() }); }
    else if (letter === 'm') all.push([...take(take(1)[0])]);
    else if (letter === 'v') all.push(take(4 * take(1)[0]));
    else if (letter === 'P') { while (at < bytes.length && bytes[at] !== 0x4e) { at++; const name = take(bytes.indexOf(0, at) - at).toString(); at += 7; all.push([name, take(take(4).readUInt32BE()).toString()]); } at++; }
    else throw new Error(`a value of ${letter}`);
  }
  return all;
}
const number = (of) => { const all = Buffer.alloc(5, 'L'); all.writeUInt32BE(of >>> 0, 1); return all; };
const long = (letter, of) => { const all = Buffer.alloc(9, letter); all.writeBigInt64BE(BigInt(Math.round(of)), 1); return all; };
const text = (of) => Buffer.from(`t${of}\0`), truth = (of) => Buffer.from(of ? '1' : '0');
const spec = (format) => { const all = Buffer.from([0x61, format, 2, 0, 0, 0, 0]); all.writeUInt32BE(RATE, 3); return all; };
const FLOATS = 5, WORDS = 3, STEREO = Buffer.from([0x6d, 2, 1, 2]), LOUD = Buffer.from([0x76, 2, 0, 1, 0, 0, 0, 1, 0, 0]);
/* What it says of its device, and of what hears that. */
const device = [number(0), text('own'), text('Own'), spec(FLOATS), STEREO, number(NOBODY), LOUD, truth(false), number(0), text('own.monitor'), long('U', 0), text('own'), number(0), Buffer.from('PN'), long('U', 0)];

/** Starts one. */
export async function soundServer() {
  const dir = mkdtempSync(join(tmpdir(), 'sound-')), path = join(dir, 'native');
  /* The samples of each channel by when they were heard: the first of all is of `began`, and there is one of each moment since. */
  let began = 0, heard = [[], []];
  const now = () => performance.timeOrigin + performance.now();
  const streams = new Set();
  let last = 0;
  /* Each stream has what it was given, and is where the clock is: without samples it goes on, and those that come too late are never heard. */
  function plays() {
    const until = Math.floor((now() - began) / 1000 * RATE), from = heard[0].length;
    for (const all of heard) for (let i = from; i < until; i++) all.push(0);
    for (const of of streams) {
      if (of.isCorked) continue;
      const size = 2 * of.width;
      for (let i = from; i < until; i++, of.read += size) {
        const at = of.read - of.gone;
        if (of.read >= of.written) continue;
        for (const channel of [0, 1]) heard[channel][i] += of.width === 4 ? of.bytes.readFloatLE(at + 4 * channel) : of.bytes.readInt16LE(at + 2 * channel) / 32768;
      }
      const behind = Math.min(of.read, of.written) - of.gone;
      of.bytes = of.bytes.subarray(behind);
      of.gone += behind;
      asks(of);
    }
  }
  /* It is to have `target` bytes ahead. */
  function asks(of) {
    const wanted = of.read + of.target - of.written - of.owed;
    if (wanted < of.least) return;
    of.owed += wanted;
    of.says([number(REQUEST), number(NOBODY), number(of.id), number(wanted)]);
  }
  const server = createServer((socket) => {
    let came = Buffer.alloc(0);
    const own = new Map();
    const says = (parts) => { const all = Buffer.concat(parts), head = Buffer.alloc(20); head.writeUInt32BE(all.length); head.writeUInt32BE(NOBODY, 4); socket.write(Buffer.concat([head, all])); };
    const ends = (id) => { streams.delete(own.get(id)); own.delete(id); };
    function hears(message) {
      const [command, tag, ...rest] = values(message), reply = (...parts) => says([number(REPLY), number(tag), ...parts]);
      if (command === COMMAND.auth) return reply(number(13));
      if (command === COMMAND.name) return reply(number(1));
      if (command === COMMAND.server) return reply(...['own', '0.9.11', 'own', 'own'].map(text), spec(FLOATS), text('own'), text('own.monitor'), number(1));
      if ([COMMAND.sink, COMMAND.sinks, COMMAND.source, COMMAND.sources].includes(command)) return reply(...device);
      if (command === COMMAND.create) {
        const [{ format, channels, rate }, , , , most, isCorked, target, , least] = rest;
        if (channels !== 2 || rate !== RATE || ![FLOATS, WORDS].includes(format)) throw new Error(`a stream of ${JSON.stringify(rest[0])}`);
        const width = format === FLOATS ? 4 : 2, size = 2 * width, or = (of, by) => (of === NOBODY || !of ? by : of);
        const of = { id: ++last, says, width, isCorked, bytes: Buffer.alloc(0), gone: 0, read: 0, written: 0, target: or(target, RATE / 25 * size), least: or(least, RATE / 100 * size) };
        of.owed = of.target;
        own.set(of.id, of);
        plays();
        streams.add(of);
        return reply(number(of.id), number(of.id), number(of.owed), number(or(most, 1 << 22)), number(of.target), number(0), number(of.least), spec(format), STEREO, number(0), text('own'), truth(false), long('U', 0));
      }
      const of = own.get(rest[0]);
      if (command === COMMAND.deletes) ends(rest[0]);
      if (command === COMMAND.cork) { plays(); of.isCorked = rest[1]; }
      if (command === COMMAND.flush) { of.bytes = Buffer.alloc(0); of.gone = of.read = of.written; }
      if (command === COMMAND.latency) {
        plays();
        return reply(long('U', 0), long('U', 0), truth(!of.isCorked), Buffer.concat([Buffer.from('T'), rest[1]]), Buffer.concat([Buffer.from('T'), rest[1]]), long('r', of.written), long('r', of.read), long('R', 0), long('R', 0));
      }
      return reply();
    }
    socket.on('data', (bytes) => {
      came = Buffer.concat([came, bytes]);
      while (came.length >= 20 && came.length >= 20 + came.readUInt32BE()) {
        const size = came.readUInt32BE(), channel = came.readUInt32BE(4), message = came.subarray(20, 20 + size);
        came = came.subarray(20 + size);
        const of = own.get(channel);
        if (channel === NOBODY) hears(message);
        else if (of) { of.bytes = Buffer.concat([of.bytes, message]); of.written += size; of.owed = Math.max(0, of.owed - size); }
      }
    });
    socket.on('close', () => [...own.keys()].forEach(ends));
    socket.on('error', () => { /* it closes */ });
  });
  began = now();
  await new Promise((r) => server.listen(path, r));
  const clock = setInterval(plays, 5);
  return {
    env: { PULSE_SERVER: `unix:${path}`, PULSE_COOKIE: '/nowhere' },
    /** What was heard between these two times of `Date.now()`, by channel. */
    heard(from, to) { plays(); return heard.map((all) => Float64Array.from(all.slice(...[from, to].map((of) => Math.max(0, Math.round((of - began) / 1000 * RATE)))))); },
    streams: () => streams.size,
    ends() { clearInterval(clock); server.close(); rmSync(dir, { recursive: true, force: true }); },
  };
}

/** How loud a tone is in these samples, and how loud all is that is not that tone. */
export function tone(samples, pitch) {
  let [a, b] = [0, 0];
  const turn = 2 * Math.PI * pitch / RATE, count = samples.length;
  samples.forEach((of, i) => { a += of * Math.cos(turn * i); b += of * Math.sin(turn * i); });
  [a, b] = [2 * a / count, 2 * b / count];
  let rest = 0;
  samples.forEach((of, i) => { rest += (of - a * Math.cos(turn * i) - b * Math.sin(turn * i)) ** 2; });
  return [Math.hypot(a, b), Math.sqrt(2 * rest / count)];
}
