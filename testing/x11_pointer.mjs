// The pointer and the keys of an X server, and what its screen shows, for a check that needs what a person's hand does in real Chrome: an act by the DevTools protocol goes to one
// frame past the browser process, which tells the others that the pointer left them. X11's XTEST extension (xtestproto 2.2, FakeInput), as
// the protocol is spoken: the connection's setup, QueryExtension, GetImage and FakeInput, on the display of a running process.
"use strict";
import { readFileSync } from 'node:fs';
import { createConnection } from 'node:net';

/* The MIT-MAGIC-COOKIE-1 of a display in an Xauthority file: entries of a family and four texts, each behind its length. */
function cookie(file, display) {
  const bytes = readFileSync(file);
  for (let at = 0; at < bytes.length;) {
    at += 2;
    const texts = [0, 1, 2, 3].map(() => { const size = bytes.readUInt16BE(at); at += 2 + size; return bytes.subarray(at - size, at); });
    if (String(texts[1]) === display && String(texts[2]) === 'MIT-MAGIC-COOKIE-1') return texts[3];
  }
  return Buffer.alloc(0);
}

/** The pointer on the display that this process draws on: `move(x, y)`, `button(number, isDown)`, `key(code, isDown)` of a
 * keycode, and `close()`, with what is seen there as
 * `picture(x, y, width, height)`. `enters(code, signs)` has the key enter these keysyms, without and with Shift; `focus(width, height)` gives the
 * window of that size the keys, where nothing manages windows; and `env` is what another program finds the display by. */
export async function pointerOf(pid) {
  const env = Object.fromEntries(readFileSync(`/proc/${pid}/environ`, 'latin1').split('\0').map((of) => [of.split('=', 1)[0], of.slice(of.indexOf('=') + 1)]));
  const display = /:(\d+)/.exec(env.DISPLAY)[1], secret = cookie(env.XAUTHORITY, display);
  const socket = createConnection(`/tmp/.X11-unix/X${display}`);
  let had = Buffer.alloc(0), wake = () => {};
  socket.on('data', (bytes) => { had = Buffer.concat([had, bytes]); wake(); });
  const read = async (size) => { while (had.length < size) await new Promise((r) => { wake = r; }); const own = had.subarray(0, size); had = had.subarray(size); return own; };
  const name = Buffer.from('MIT-MAGIC-COOKIE-1'), pad = (of) => Buffer.concat([of, Buffer.alloc(-of.length & 3)]);
  const setup = Buffer.alloc(12);
  setup.write('l'); setup.writeUInt16LE(11, 2); setup.writeUInt16LE(name.length, 6); setup.writeUInt16LE(secret.length, 8);
  socket.write(Buffer.concat([setup, pad(name), pad(secret)]));
  const head = await read(8), more = await read(head.readUInt16LE(6) * 4);
  if (head[0] !== 1) throw new Error(`the X server refuses: ${more.toString('latin1')}`);
  // The first screen stands behind the vendor's name and the formats.
  const root = more.readUInt32LE(32 + ((more.readUInt16LE(16) + 3) & ~3) + 8 * more[21]);
  const query = Buffer.alloc(16);
  query[0] = 98; query.writeUInt16LE(4, 2); query.writeUInt16LE(5, 4); query.write('XTEST', 8);
  socket.write(query);
  const [, , , , , , , , isThere, opcode] = await read(32);
  if (!isThere) throw new Error('the X server has no XTEST');
  const fake = (type, detail, x = 0, y = 0) => {
    const of = Buffer.alloc(36);
    of[0] = opcode; of[1] = 2; of.writeUInt16LE(9, 2); of[4] = type; of[5] = detail; of.writeUInt32LE(root, 12); of.writeInt16LE(x, 24); of.writeInt16LE(y, 26);
    return new Promise((r) => socket.write(of, r));
  };
  /* An answer behind the events before it, and all of its bytes: the server tells every client of another keyboard. */
  const answer = async () => {
    let head = await read(32);
    while (head[0] > 1) head = await read(32);
    return [head, await read(head[0] ? head.readUInt32LE(4) * 4 : 0)];
  };
  /* ChangeKeyboardMapping of one key. */
  const enters = (code, signs) => {
    const of = Buffer.alloc(8 + 4 * signs.length);
    of[0] = 100; of[1] = 1; of.writeUInt16LE(of.length / 4, 2); of[4] = code; of[5] = signs.length;
    signs.forEach((sign, i) => of.writeUInt32LE(sign, 8 + 4 * i));
    return new Promise((r) => socket.write(of, r));
  };
  /* QueryTree of the screen, GetGeometry of each window and SetInputFocus to the one. Whether it is there. */
  const focus = async (width, height) => {
    const ask = (opcode, window) => { const of = Buffer.alloc(8); of[0] = opcode; of.writeUInt16LE(2, 2); of.writeUInt32LE(window, 4); socket.write(of); return answer(); };
    const [, tree] = await ask(15, root);
    for (let at = tree.length - 4; at >= 0; at -= 4) {
      const window = tree.readUInt32LE(at), [head] = await ask(14, window);
      if (head[0] !== 1 || head.readUInt16LE(16) !== width || head.readUInt16LE(18) !== height) continue;
      const of = Buffer.alloc(12);
      of[0] = 42; of[1] = 1; of.writeUInt16LE(3, 2); of.writeUInt32LE(window, 4);
      await new Promise((r) => socket.write(of, r));
      return true;
    }
    return false;
  };
  /* GetImage of the screen: a ZPixmap, whose pixels have blue first here. Three bytes each, red first. */
  const picture = async (x, y, width, height) => {
    const of = Buffer.alloc(20);
    of[0] = 73; of[1] = 2; of.writeUInt16LE(5, 2); of.writeUInt32LE(root, 4); of.writeInt16LE(x, 8); of.writeInt16LE(y, 10);
    of.writeUInt16LE(width, 12); of.writeUInt16LE(height, 14); of.writeUInt32LE(0xffffffff, 16);
    socket.write(of);
    const [head, all] = await answer();
    if (head[0] !== 1 || all.length !== width * height * 4) throw new Error(`no picture of the screen: ${head.toString('hex')}`);
    const out = Buffer.alloc(width * height * 3);
    for (let i = 0; i < width * height; i++) for (let k = 0; k < 3; k++) out[i * 3 + k] = all[i * 4 + 2 - k];
    return out;
  };
  return { picture, enters, focus, env: { DISPLAY: env.DISPLAY, ...env.XAUTHORITY && { XAUTHORITY: env.XAUTHORITY } }, move: (x, y) => fake(6, 0, x, y), button: (number, isDown) => fake(isDown ? 4 : 5, number), key: (code, isDown) => fake(isDown ? 2 : 3, code), close: () => socket.destroy() };
}
