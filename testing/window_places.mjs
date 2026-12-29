// Where the parts of the host's window are for a --scripted-window script, in a window of the scale 1: host/src/{toolbar,screen}.rs lay them out.

// The first pixel below the toolbar, where the page and the panel begin, the middle of the toolbar, and the width that the panel has by itself.
export const TOP = 84, MIDDLE = TOP - 22;
const PANEL = 640;

// What the browser's own keys and its links are pressed with: Command on a Mac, and Ctrl elsewhere.
export const IS_MAC = process.platform === 'darwin';
const COMMAND = IS_MAC ? 'Meta MetaLeft 91' : 'Control ControlLeft 17';
export const command = (...acts) => [`down ${COMMAND}`, ...acts, `up ${COMMAND}`];

export const click = (x, y) => [`move ${x} ${y}`, 'press', 'release'];
const bar = (x) => click(x, MIDDLE);
export const BACK = bar(25), FORWARD = bar(59), RELOAD = bar(93), ADDRESS = bar(300);
export const type = (text) => [...text].map((c) => `key ${c} Unidentified 0 ${c}`);
export const go = (address) => [...ADDRESS, ...type(address), 'key Enter Enter 13'];

// A tab among so many in a window so wide, at its place from 0 on: the pointer on its title and on its cross.
export function tab(place, tabs, width = 1400) {
  const own = Math.min(238, (width - 52) / tabs), left = 12 + place * own;
  const at = (x) => `move ${Math.round(x)} 20`;
  return { on: at(left + 0.4 * own), cross: at(left + own - 22) };
}

// The panel of a window so wide: its edge, its four tabs, and the first button of a detail (host/src/panel_page/panel.html).
export function panel(width) {
  const left = width - PANEL, at = (x, y) => click(left + x, TOP + y);
  return { edge: left - 1, tabs: { findings: at(40, 20), api: at(115, 20), held: at(185, 20), gaps: at(270, 20) }, first: at(40, 120) };
}
