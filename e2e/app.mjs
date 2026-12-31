// Drives the real app through WebKitWebDriver, the way a person would: by the text on the buttons and with the mouse.
import { spawn, execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';

export const sleep = ms => new Promise(r => setTimeout(r, ms));
const PORT = 4455;
const CTRL = '\ue009',
  SHIFT = '\ue008',
  ALT = '\ue00a';
const named = {
  Enter: '\ue007',
  Escape: '\ue00c',
  Tab: '\ue004',
  Delete: '\ue017',
  Down: '\ue015',
  Up: '\ue013',
  Backspace: '\ue003',
  F2: '\ue032',
  F4: '\ue034',
  F5: '\ue035',
  F7: '\ue037',
  F11: '\ue03b',
  Ctrl: CTRL,
  Shift: SHIFT,
  Alt: ALT
};

/** Runs in the page. Finds what is visible in the topmost layer. */
const inPage = `
  const dialogs = [...document.querySelectorAll('dialog[open]')];
  const seen = e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(e).visibility !== 'hidden'; };
  const top = () => document.querySelector('.palette') ?? dialogs.at(-1) ?? document.body;
  const own = e => { const c = e.cloneNode(true); c.querySelectorAll('kbd,input,select,textarea,datalist,option').forEach(k => k.remove()); return c.textContent.trim().replace(/\\s+/g, ' '); };
  const button = (text, root = top()) => {
    const all = [...root.querySelectorAll('button,[role=tab],[role=option],summary')].filter(seen);
    const names = e => [own(e), e.title, e.dataset.tip ?? '', e.getAttribute('aria-label') ?? ''];
    return all.find(e => names(e).includes(text)) ?? all.find(e => names(e).some(n => n.startsWith(text)));
  };
  const field = (text, root = top()) => {
    const l = [...root.querySelectorAll('label')].filter(seen).find(l => own(l).startsWith(text));
    return l?.querySelector('input,select,textarea') ?? [...root.querySelectorAll('input,textarea,select')].filter(seen)
      .find(e => (e.placeholder ?? '').startsWith(text) || (e.getAttribute('aria-label') ?? '').startsWith(text));
  };
  const pane = side => [...document.querySelectorAll('.view:not(.hide) [data-pane]')].filter(seen)[side];
`;

export class App {
  /** Starts the app with its own home folder, so it never sees the data of the person who runs the tests. */
  static async start(binary, home, env = {}) {
    const a = new App();
    a.env = { ...process.env, HOME: home, TAURI_WEBVIEW_AUTOMATION: 'true', LIBGL_ALWAYS_SOFTWARE: '1', ...env };
    for (const k of ['XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'SSL_CERT_FILE', 'SSL_CERT_DIR']) delete a.env[k];
    a.driver = spawn('WebKitWebDriver', [`--port=${PORT}`], { env: a.env, stdio: 'ignore' });
    await sleep(700);
    const caps = { alwaysMatch: { 'webkitgtk:browserOptions': { binary, args: [] } } };
    a.id = (await a.call('POST', '/session', { capabilities: caps })).sessionId;
    // Text in the DOM instead of WebGL, and answers for the file dialogs of the system
    await a.js(`
      const get = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (k, ...r) { return /webgl/.test(k) ? null : get.call(this, k, ...r) };
      window.__files = [];
      const f = window.fetch;
      window.fetch = (u, o) => {
        const url = decodeURIComponent(String(u.url ?? u));
        if (/plugin:dialog\\|(open|save)/.test(url)) {
          const v = window.__files.shift() ?? null;
          return Promise.resolve(new Response(JSON.stringify(v), { headers: { 'content-type': 'application/json', 'tauri-response': 'ok' } }));
        }
        return f(u, o);
      };`);
    await a.until(
      () =>
        a.js(
          `return !!document.querySelector('.top')||!!document.querySelector('.fatal')||!!document.querySelector('dialog[open]')`
        ),
      'the app to start'
    );
    return a;
  }
  async stop() {
    await this.call('DELETE', '').catch(() => {});
    this.driver.kill();
    await sleep(800);
  }
  async call(method, path, body) {
    const r = await fetch(`http://127.0.0.1:${PORT}${this.id ? '/session/' + this.id : ''}${path}`, {
      method,
      body: body && JSON.stringify(body),
      headers: { 'content-type': 'application/json' }
    });
    const { value } = await r.json();
    if (value?.error) throw new Error(`${value.error}: ${value.message}`);
    return value;
  }
  js(script, ...args) {
    return this.call('POST', '/execute/sync', { script: inPage + script, args });
  }
  async shot(file) {
    writeFileSync(file, Buffer.from(await this.call('GET', '/screenshot'), 'base64'));
  }
  async until(f, what, ms = 10000) {
    const end = Date.now() + ms;
    for (;;) {
      const v = await f();
      if (v) return v;
      if (Date.now() > end) throw new Error(`waited for ${what}`);
      await sleep(120);
    }
  }
  /** Runs `f` in the window of a single tab, then goes back to the main one. */
  async inOther(f) {
    const main = await this.call('GET', '/window');
    const other = await this.until(
      async () => (await this.call('GET', '/window/handles')).find(h => h !== main),
      'the other window'
    );
    await this.call('POST', '/window', { handle: other });
    try {
      return await f();
    } finally {
      await this.call('POST', '/window', { handle: main });
    }
  }
  // ---- By text ----
  async click(text) {
    await this.until(
      () => this.js(`const b = button(arguments[0]); if (!b || b.disabled) return false; b.click(); return true`, text),
      `the button "${text}"`,
      6000
    );
    await sleep(150);
  }
  has(text) {
    return this.js(`return top().innerText.includes(arguments[0])`, text);
  }
  sees(text, ms) {
    return this.until(
      () =>
        this.js(
          `return document.body.innerText.includes(arguments[0]) || [...document.querySelectorAll('input')].some(i=>i.value===arguments[0])`,
          text
        ),
      `the text "${text}"`,
      ms
    );
  }
  async fill(label, value) {
    await this.until(
      () =>
        this.js(
          `
      const e = field(arguments[0]); if (!e) return false;
      const v = arguments[1];
      if (e.type === 'checkbox') { if (e.checked !== v) e.click(); return true }
      if (e.tagName === 'SELECT') {
        const o = [...e.options].find(o => o.text.trim().startsWith(v) || o.value === v); if (!o) return false;
        e.value = o.value; e.selectedIndex = [...e.options].indexOf(o); e.dispatchEvent(new Event('change', { bubbles: true })); return true
      }
      e.focus(); e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); return true`,
          label,
          value
        ),
      `the field "${label}"`,
      6000
    );
    await sleep(80);
  }
  value(label) {
    return this.js(`const e = field(arguments[0]); return e && (e.type === 'checkbox' ? e.checked : e.value)`, label);
  }
  /** The next file dialogs get these answers. */
  files(...paths) {
    return this.js(`window.__files.push(...arguments[0])`, paths);
  }
  async invoke(cmd, args = {}) {
    const r = await this.call('POST', '/execute/async', {
      script: `const d = arguments[2]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(v => d({ v }), e => d({ e: String(e) }))`,
      args: [cmd, args]
    });
    if (r.e) throw new Error(r.e);
    return r.v;
  }
  // ---- Mouse and keyboard ----
  mouse(...actions) {
    return this.call('POST', '/actions', {
      actions: [{ type: 'pointer', id: 'm', parameters: { pointerType: 'mouse' }, actions }]
    });
  }
  static to = (x, y) => ({ type: 'pointerMove', duration: 60, x: Math.round(x), y: Math.round(y), origin: 'viewport' });
  static down = (button = 0) => ({ type: 'pointerDown', button });
  static up = (button = 0) => ({ type: 'pointerUp', button });
  async at(x, y, button = 0, times = 1) {
    // The simulated right button also takes the focus from the window, which closes menus. So only the event is sent
    if (button === 2) {
      await this.js(
        `document.elementFromPoint(arguments[0], arguments[1])?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2, clientX: arguments[0], clientY: arguments[1] }))`,
        x,
        y
      );
      return sleep(150);
    }
    const c = Array.from({ length: times }, () => [App.down(button), App.up(button)]).flat();
    await this.mouse(App.to(x, y), ...c);
    await sleep(150);
  }
  async drag(from, to) {
    const mid = [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2];
    await this.mouse(
      App.to(...from),
      App.down(),
      App.to(from[0] + 10, from[1] + 4),
      App.to(...mid),
      App.to(...to),
      App.to(to[0] + 1, to[1]),
      App.up()
    );
    await sleep(300);
  }
  async type(text) {
    const actions = [...text].flatMap(c => [
      { type: 'keyDown', value: c },
      { type: 'keyUp', value: c }
    ]);
    for (let i = 0; i < actions.length; i += 80)
      await this.call('POST', '/actions', { actions: [{ type: 'key', id: 'k', actions: actions.slice(i, i + 80) }] });
  }
  /** Text into the terminal the way an input method gives it. The driver has no keys for "$" or "ế" on every layout. */
  input(text) {
    return this.js(
      `document.activeElement.dispatchEvent(new InputEvent('input', { data: arguments[0], inputType: 'insertText', bubbles: true }))`,
      text
    );
  }
  /** press('Ctrl', 'Shift', 'p') */
  async press(...keys) {
    const v = keys.map(k => named[k] ?? k);
    await this.call('POST', '/actions', {
      actions: [
        {
          type: 'key',
          id: 'k',
          actions: [
            ...v.map(value => ({ type: 'keyDown', value })),
            ...v.reverse().map(value => ({ type: 'keyUp', value }))
          ]
        }
      ]
    });
    await sleep(200);
  }
  box(script, ...args) {
    return this.js(
      `const e = (() => { ${script} })(); if (!e) return null; const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]`,
      ...args
    );
  }
  async middle(script, ...args) {
    const b = await this.until(() => this.box(script, ...args), 'an element');
    return [b[0] + b[2] / 2, b[1] + b[3] / 2];
  }
  // ---- Terminal of the pane with the focus ----
  rows(view = 0) {
    return this.js(
      `const v = [...document.querySelectorAll('.view:not(.hide)')].filter(seen)[arguments[0]];
      return [...(v?.querySelectorAll('.xterm-rows > div') ?? [])].map(r => r.innerText.replace(/\\u00a0/g, ' ').trimEnd()).filter(Boolean)`,
      view
    );
  }
  async focusTerm(view = 0) {
    await this.at(
      ...(await this.middle(
        `return [...document.querySelectorAll('.view:not(.hide)')].filter(seen)[arguments[0]]?.querySelector('.xterm-screen')`,
        view
      ))
    );
  }
  async shows(text, view = 0, ms = 10000) {
    return this.until(
      async () => (await this.rows(view)).some(r => (text instanceof RegExp ? text.test(r) : r.includes(text))),
      `"${text}" in the terminal`,
      ms
    );
  }
  async run(line, view = 0) {
    await this.focusTerm(view);
    await this.input(line);
    await this.press('Enter');
  }
  // ---- File panels: 0 is left, 1 is right ----
  names(side) {
    return this.js(
      `return [...(pane(arguments[0])?.querySelectorAll('.f:not(.back) .name b') ?? [])].map(b => b.textContent)`,
      side
    );
  }
  async go(side, path) {
    await this.js(
      `const i = pane(arguments[0]).querySelector('input[aria-label="Path"]'); i.focus(); i.value = arguments[1]; i.dispatchEvent(new Event('input', { bubbles: true }))`,
      side,
      path
    );
    await this.press('Enter');
    await this.until(
      () =>
        this.js(
          `return pane(arguments[0]).querySelector('.rows').getAttribute('aria-label') === arguments[1]`,
          side,
          path
        ),
      `the folder ${path}`
    );
    await sleep(500);
  }
  file(side, name) {
    return this.middle(
      `return [...pane(arguments[0]).querySelectorAll('.f')].find(f => f.querySelector('.name b').textContent === arguments[1])`,
      side,
      name
    );
  }
  /** The name of a file, which moves it when dragged, also when it is not selected. */
  grip(side, name) {
    return this.middle(
      `return [...pane(arguments[0]).querySelectorAll('.f .name b')].find(b => b.textContent === arguments[1])`,
      side,
      name
    );
  }
  async pick(side, name) {
    await this.at(...(await this.file(side, name)));
  }
  async menu(side, name, item) {
    if (name) await this.at(...(await this.file(side, name)), 2);
    else {
      const b = await this.box(`return pane(arguments[0]).querySelector('.rows')`, side);
      await this.at(b[0] + b[2] / 2, b[1] + b[3] - 8, 2);
    }
    await this.click(item);
  }
}
export const clipboard = {
  read: () => {
    try {
      return execFileSync('timeout', ['2', 'xclip', '-o', '-selection', 'clipboard'], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'ignore']
      });
    } catch {
      return '';
    }
  },
  write: text =>
    execFileSync('xclip', ['-selection', 'clipboard'], { input: text, stdio: ['pipe', 'ignore', 'ignore'] })
};
