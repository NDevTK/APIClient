// Stands in place of WPT's resources/testdriver-vendor.js: what a page asks for as of a person becomes lines of the host's window script
// (host/window/src/scripted.rs), sent to a server of testing/wpt/run.mjs, which hands them to that window and answers once they are made.
//
// Residual. Not covered: what a person does not do at the page (cookies, windows, a permission that the browser has none of), and touch and pen, which the window has no
// act for: such a test fails. The next diff has these acts in the window. Absence shows as failed tests of /touch-events/.
(() => {
  const { fetch, setTimeout, Error, JSON, Math } = window, later = setTimeout.bind(window), frame = requestAnimationFrame.bind(window);
  const [WIDTH, HEIGHT] = [800, 600];
  const answers = location.protocol === 'https:' ? 'https://web-platform.test:8998' : 'http://web-platform.test:8999';
  /* The page's pixels in this window's terms, as pixels of the window's page. */
  const outer = ([x, y]) => {
    for (let at = window; at !== at.top; at = at.parent) {
      const { left, top } = at.frameElement.getBoundingClientRect();
      [x, y] = [x + left + at.frameElement.clientLeft, y + top + at.frameElement.clientTop];
    }
    if (x < 0 || y < 0 || x >= WIDTH || y >= HEIGHT) throw new Error('move target out of bounds');
    return [Math.floor(x), Math.floor(y)];
  };
  const does = async (lines) => {
    await fetch(answers, { method: 'POST', body: JSON.stringify(lines), mode: 'no-cors', cache: 'no-store' });
    await new Promise((done) => frame(() => frame(() => later(done))));
  };

  // WebDriver §17.4.2 Keyboard actions: "normalized key value", "code" and the key's code.
  const NAMED = {
    '\uE003': 'Backspace Backspace 8', '\uE004': 'Tab Tab 9', '\uE006': 'Enter Enter 13 \\r', '\uE007': 'Enter Enter 13 \\r', '\uE008': 'Shift ShiftLeft 16',
    '\uE009': 'Control ControlLeft 17', '\uE00A': 'Alt AltLeft 18', '\uE00C': 'Escape Escape 27', '\uE00D': '\\s Space 32 \\s', '\uE00E': 'PageUp PageUp 33',
    '\uE00F': 'PageDown PageDown 34', '\uE010': 'End End 35', '\uE011': 'Home Home 36', '\uE012': 'ArrowLeft ArrowLeft 37', '\uE013': 'ArrowUp ArrowUp 38',
    '\uE014': 'ArrowRight ArrowRight 39', '\uE015': 'ArrowDown ArrowDown 40', '\uE016': 'Insert Insert 45', '\uE017': 'Delete Delete 46',
    '\uE03D': 'Meta MetaLeft 91', '\uE050': 'Shift ShiftRight 16', '\uE051': 'Control ControlRight 17', '\uE052': 'Alt AltRight 18', '\uE053': 'Meta MetaRight 91',
    ' ': '\\s Space 32 \\s', '\n': 'Enter Enter 13 \\r', '\r': 'Enter Enter 13 \\r', '\t': 'Tab Tab 9',
  };
  for (let i = 0; i < 12; i++) NAMED[String.fromCharCode(0xE031 + i)] = `F${i + 1} F${i + 1} ${112 + i}`;
  const SIGNS = { '-': 'Minus 189', _: 'Minus 189', '=': 'Equal 187', '+': 'Equal 187', ',': 'Comma 188', '<': 'Comma 188', '.': 'Period 190', '>': 'Period 190',
    '/': 'Slash 191', '?': 'Slash 191', ';': 'Semicolon 186', ':': 'Semicolon 186', "'": 'Quote 222', '"': 'Quote 222', '[': 'BracketLeft 219', '{': 'BracketLeft 219',
    ']': 'BracketRight 221', '}': 'BracketRight 221', '\\': 'Backslash 220', '|': 'Backslash 220', '`': 'Backquote 192', '~': 'Backquote 192' };
  const DIGITS = ')!@#$%^&*(';
  const key = (c) => {
    if (c in NAMED) return NAMED[c];
    const upper = c.toUpperCase(), digit = DIGITS.indexOf(c);
    if (/^[A-Z]$/.test(upper)) return `${c} Key${upper} ${upper.charCodeAt()} ${c}`;
    if (/^\d$/.test(c) || digit >= 0) return `${c} Digit${digit < 0 ? c : digit} ${48 + (digit < 0 ? Number(c) : digit)} ${c}`;
    return `${c} ${SIGNS[c] ?? 'Unidentified 0'} ${c}`;
  };
  const HELD = ['\uE008', '\uE009', '\uE00A', '\uE03D', '\uE050', '\uE051', '\uE052', '\uE053'];

  /* WebDriver §17.5 Dispatching actions, a tick after the other: what each source does in it, and how long it lasts. */
  function lines(sources) {
    const said = [], ticks = Math.max(...sources.map(({ actions }) => actions.length)), BUTTONS = ['', ' auxiliary', ' secondary'];
    let pointer = [0, 0];
    const at = ({ x, y, origin }) => {
      if (origin === 'pointer') return outer([pointer[0] + x, pointer[1] + y]);
      if (!(origin instanceof Object)) return outer([x, y]);
      const { left, top, right, bottom } = origin.getClientRects()[0], [across, down] = [document.documentElement.clientWidth, document.documentElement.clientHeight];
      const middle = [(Math.max(0, left) + Math.min(across, right)) / 2, (Math.max(0, top) + Math.min(down, bottom)) / 2];
      return outer([middle[0] + x, middle[1] + y]);
    };
    for (let tick = 0; tick < ticks; tick++) {
      let took = 0;
      for (const { type, actions, parameters } of sources) {
        const act = actions[tick];
        if (!act) continue;
        took = Math.max(took, act.duration ?? 0);
        if (act.type === 'pause') continue;
        if (type === 'pointer' && parameters.pointerType !== 'mouse') throw new Error(`the window has no ${parameters.pointerType}`);
        if (act.type === 'pointerMove') { pointer = at(act); said.push(['move', ...pointer]); }
        if (act.type === 'pointerDown' || act.type === 'pointerUp') {
          if (!(act.button in BUTTONS)) throw new Error(`the window has no button ${act.button}`);
          said.push([(act.type === 'pointerDown' ? 'press' : 'release') + BUTTONS[act.button]]);
        }
        if (act.type === 'keyDown') said.push([`down ${key(act.value)}`]);
        if (act.type === 'keyUp') said.push([`up ${key(act.value).split(' ').slice(0, 3).join(' ')}`]);
        if (act.type === 'scroll') said.push(['move', ...at(act)], [`wheel ${Math.round(act.deltaX)} ${Math.round(act.deltaY)}`]);
      }
      if (took) said.push([`wait ${Math.ceil(took)}`]);
    }
    return said;
  }

  Object.assign(window.test_driver_internal, {
    in_automation: true,
    click: (_, { x, y }) => does([['move', ...outer([x, y])], ['press'], ['release']]),
    async send_keys(element, keys) {
      if (document.activeElement !== element) element.focus();
      const said = [], held = new Set();
      for (const c of keys) {
        if (!HELD.includes(c)) { said.push([`key ${key(c)}`]); continue; }
        said.push([`${held.has(c) ? 'up' : 'down'} ${key(c)}`]);
        if (!held.delete(c)) held.add(c);
      }
      await does([...said, ...[...held].map((c) => [`up ${key(c)}`])]);
    },
    action_sequence: async (sources) => does(lines(sources)),
    /* Of a page that sets none a read asks the person, and nobody answers, as in the runs of Chrome that wpt.fyi has. */
    async set_permission({ descriptor: { name }, state }) {
      // Every page may write there by an act of the person's, which nobody takes from it.
      if (name === 'clipboard-write' && state === 'granted') return;
      if (name !== 'clipboard-read' || location.origin === 'null') throw new Error(`the person can say nothing of ${name} as ${state}`);
      await does([[`permits ${location.origin} ${name} ${state}`]]);
    },
  });
})();
