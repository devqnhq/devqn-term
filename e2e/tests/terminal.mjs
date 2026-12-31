import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { App, clipboard } from '../app.mjs';
import {
  assert,
  closeAll,
  node,
  nodeMenu,
  online,
  open,
  remote,
  session,
  sh,
  sleep,
  tabMenu,
  tabs,
  until
} from './common.mjs';

export default (feature, ctx) => {
  const A = 'Terminal';
  const settings = () => JSON.parse(readFileSync(ctx.home + '/.config/DevQNTerm/settings.json', 'utf8'));
  /** Middle of the row with this text, and the left edge. */
  const row = (app, text) =>
    app.until(
      () =>
        app.js(
          `const r = [...document.querySelectorAll('.view:not(.hide) .xterm-rows > div')].filter(r => r.textContent.trim() === arguments[0]).at(-1)?.getBoundingClientRect(); return r && [r.x + 2, r.y + r.height / 2]`,
          text
        ),
      text
    );
  const select = async (app, text) => {
    const [x, y] = await row(app, text);
    await app.mouse(App.to(x, y), App.down(), App.to(x + 60, y), App.to(x + 300, y), App.up());
    await sleep(200);
  };
  const termMenu = async (app, item) => {
    await app.js(
      `const e = document.querySelector('.view:not(.hide) .term'); const r = e.getBoundingClientRect(); e.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, ctrlKey: true, clientX: r.x + 100, clientY: r.y + 60 }))`
    );
    await app.click(item);
  };
  feature(A, 'a tab moves to its own window and back, and the session stays connected', async ({ app }) => {
    await session(app, { name: 'away', port: 2299, user: 'tester', password: 'test123' }, 'Save and connect');
    await until(
      async () => (await app.has('SHA256:')) || (await app.js(`return !!document.querySelector('.tab i.on')`)),
      'an answer'
    );
    if (await app.has('SHA256:')) await app.click('Trust and connect');
    await online(app, 'away');
    await app.run('rm -f away.txt; echo "before: đường"; echo pid=$$');
    const pid = (await until(async () => (await app.rows()).find(r => /^pid=\d+$/.test(r)), 'the shell')).slice(4);
    // Prints while no window or the other one is looking
    await app.run('for i in $(seq 1 60); do echo line-$i; sleep 0.1; done; echo end > away.txt');
    await tabMenu(app, 'away', 'Open in its own window');
    await app.until(() => app.js(`return !!document.querySelector('.tab.out')`), 'the tab to leave', 20000);
    // The main window goes on: its start screen, buttons and session list can be used
    assert.equal(await app.has('This tab is in its own window.'), false);
    await app.click('Settings');
    await app.until(() => app.js(`return !!document.querySelector('dialog[open]')`), 'the settings');
    await app.press('Escape');
    await app.at(...(await app.middle(`return document.querySelector('.tab.out span')`)));
    await app.sees('This tab is in its own window.');
    // The note covers the place of the tab, and nothing else
    assert.deepEqual(
      await app.js(
        `const at = q => { const r = document.querySelector(q).getBoundingClientRect(); return !!document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.closest(q) }; return ['.top .main', '.tree', '.tab.out', '.away'].map(at)`
      ),
      [true, true, true, true]
    );
    // The note hides the old text completely
    assert.match(await app.js(`return getComputedStyle(document.querySelector('.away')).backgroundColor`), /^rgb\(/);
    await until(() => remote('cat ~/away.txt').includes('end'), 'the command to go on', 20000);
    await sleep(1000);
    await app.click('Bring back to this window');
    await until(async () => !(await app.has('This tab is in its own window.')), 'the tab to come back');
    await app.shows('line-60');
    // Nothing is missing, twice or in another order
    const lines = await until(async () => {
      const l = (await app.rows()).filter(r => /^line-\d+$/.test(r));
      return l.length > 10 && l;
    }, 'the lines');
    const first = Number(lines[0].slice(5));
    assert.deepEqual(
      lines,
      Array.from({ length: 61 - first }, (_, i) => `line-${first + i}`)
    );
    await app.run('clear; echo again=$$');
    await app.shows(`again=${pid}`);
    // Closing the tab here closes its window too
    await tabMenu(app, 'away', 'Open in its own window');
    await app.until(() => app.js(`return !!document.querySelector('.tab.out')`), 'the tab to leave', 20000);
    await closeAll(app);
    await until(() => sh(`ps -p ${pid} -o pid= || true`).trim() === '', 'the shell to end');
  });
  feature(A, 'SSH: typing, Vietnamese, colors and the size of the window', async ({ app }) => {
    await session(
      app,
      {
        name: 'ssh',
        port: 2299,
        user: 'tester',
        password: 'test123',
        more: { 'Run after sign-in': 'echo started-$((40+2))' }
      },
      'Save and connect'
    );
    await sleep(500);
    if (await app.has('SHA256:')) await app.click('Trust and connect');
    await online(app, 'ssh');
    await app.shows('started-42');
    await app.run('clear; echo tiếng Việt: đường phố');
    await app.shows(/^tiếng Việt: đường phố$/);
    await app.run('stty size');
    const r = await app.until(async () => (await app.rows()).find(x => /^\d+ \d+$/.test(x)), 'the size');
    assert(Number(r.split(' ')[0]) > 20 && Number(r.split(' ')[1]) > 60, r);
  });
  feature(A, 'the right button copies a selection, and pastes only without one', async ({ app }) => {
    clipboard.write('OLD');
    await app.run('clear; echo copy-me');
    await select(app, 'copy-me');
    await app.at(...(await app.middle(`return document.querySelector('.view:not(.hide) .xterm-screen')`)), 2);
    await until(() => clipboard.read() === 'copy-me', 'the clipboard');
    assert(!(await app.rows()).at(-1).includes('copy-me'));
    await app.at(...(await app.middle(`return document.querySelector('.view:not(.hide) .xterm-screen')`)), 2);
    await app.shows(/\$ copy-me$/);
    await app.press('Ctrl', 'c');
  });
  feature(A, 'Ctrl+C copies a selection and interrupts without one; Ctrl+Shift+C and V', async ({ app }) => {
    clipboard.write('OLD');
    await app.run('clear; echo word; sleep 60');
    await select(app, 'word');
    await app.press('Ctrl', 'c');
    await until(() => clipboard.read() === 'word', 'the clipboard');
    assert(!(await app.rows()).some(r => r.includes('^C')));
    await app.press('Ctrl', 'c');
    await app.shows('^C');
    clipboard.write('pasted-text');
    await app.press('Ctrl', 'Shift', 'v');
    await app.shows('pasted-text');
    await app.press('Ctrl', 'c');
  });
  feature(A, 'pasting several lines asks first', async ({ app }) => {
    await app.run('clear');
    clipboard.write('echo line-a\necho line-b\n');
    await app.press('Ctrl', 'Shift', 'v');
    await app.sees('Paste 2 lines');
    await app.click('Cancel');
    assert(!(await app.rows()).some(r => r.includes('line-a')));
    await app.focusTerm();
    await app.press('Ctrl', 'Shift', 'v');
    await app.click('Paste');
    await app.press('Enter');
    await app.shows(/^line-b$/);
  });
  feature(A, 'find, zoom, select all, save the output, clear', async ({ app }) => {
    await app.run('clear; seq 1 300; echo needle');
    await app.shows(/^needle$/);
    await app.press('Ctrl', 'Shift', 'f');
    await app.fill('Find:', '150');
    await app.press('Enter');
    await app.shows(/^150$/);
    await app.press('Escape');
    const size = settings().fontSize ?? 14;
    await app.js(
      `document.querySelector('.view:not(.hide) .term').dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, ctrlKey: true, deltaY: -100 }))`
    );
    await until(() => settings().fontSize === size + 1, 'larger text');
    await app.focusTerm();
    await app.press('Ctrl', '0');
    await until(() => settings().fontSize === 14, 'the normal size');
    await app.files(ctx.home + '/output.txt');
    await termMenu(app, 'Save the output to a file');
    await until(
      () => /(^|\n)1\n2\n3\n[^]*\n300\nneedle/.test(readFileSync(ctx.home + '/output.txt', 'utf8')),
      'the file'
    );
    await termMenu(app, 'Select all');
    await termMenu(app, 'Copy');
    await until(() => clipboard.read().includes('needle'), 'everything in the clipboard');
    await termMenu(app, 'Clear the scrollback');
    await until(async () => (await app.rows()).length <= 2, 'an empty terminal');
    await app.focusTerm();
  });
  feature(A, 'new output is followed after clearing the scrollback from further up', async ({ app }) => {
    await app.run('clear; seq 1 300; echo filled');
    await app.shows(/^filled$/);
    await app.press('Ctrl', 'Shift', 'f');
    await app.fill('Find:', '150');
    await app.press('Enter');
    await until(async () => !(await app.rows()).includes('filled'), 'the older lines');
    await app.press('Escape');
    await termMenu(app, 'Clear the scrollback');
    await app.run('seq 1000 1500; echo newest');
    await app.shows(/^newest$/);
  });
  feature(A, 'a lot of output arrives completely', async ({ app }) => {
    await app.run('clear; seq 1 200000 | tail -n 200000; echo the-end');
    await app.shows(/^the-end$/, 0, 40000);
    await app.shows(/^200000$/);
  });
  feature(A, 'load of the server', async ({ app }) => {
    await app.sees('Server ssh', 15000);
    await app.until(
      () => app.js(`return /\\d+%/.test(document.querySelector('.monitor').innerText)`),
      'the numbers',
      15000
    );
  });
  feature(A, 'files next to the terminal, following its folder; upload and download there', async ({ app }) => {
    remote('rm -rf ~/site; mkdir -p ~/site/sub; echo hi > ~/site/index.html');
    if (await app.js(`return !!button('Show files')`)) await app.click('Show files');
    await app.click('Follow the folder of the terminal');
    await app.run('clear; cd ~/site');
    await until(async () => (await app.names(0)).includes('index.html'), 'the folder of the terminal', 15000);
    await app.click('Follow the folder of the terminal');
    sh(`echo up > ${ctx.home}/work/side.txt`);
    await app.files([ctx.home + '/work/side.txt']);
    await app.click('Upload files');
    await until(() => remote('cat ~/site/side.txt') === 'up\n', 'the upload');
    await app.pick(0, 'index.html');
    await app.files(ctx.home + '/work');
    await app.click('Download');
    await until(() => readFileSync(ctx.home + '/work/index.html', 'utf8') === 'hi\n', 'the download');
    await app.click('Hide files');
  });
  feature(A, 'split into panes, and type into all SSH tabs at once', async ({ app }) => {
    await tabMenu(app, 'ssh', 'Duplicate');
    await until(async () => (await tabs(app)).length === 2, 'the second tab');
    await sleep(1500);
    await app.click('Split the window');
    await app.click('2 panes');
    await app.js(
      `[...document.querySelectorAll('.tab')][0].click(); [...document.querySelectorAll('.tab')][1].click()`
    );
    await until(
      () => app.js(`return document.querySelectorAll('.view:not(.hide) .xterm').length === 2`),
      'two terminals'
    );
    await app.click('Type into all SSH tabs at once');
    await app.sees('Everything you type goes to every connected SSH tab');
    await app.run('clear; echo both-$((1+1))', 0);
    await app.shows('both-2', 0);
    await app.shows('both-2', 1);
    await app.click('Turn off');
    await app.run('echo single', 0);
    await sleep(500);
    assert(!(await app.rows(1)).some(r => r.includes('single')));
    await app.click('Split the window');
    await app.click('One pane');
  });
  feature(A, 'Ctrl+Tab in the terminal goes to the next tab, one at a time', async ({ app }) => {
    const on = () => app.js(`return [...document.querySelectorAll('.tab')].findIndex(t => t.classList.contains('on'))`);
    await app.focusTerm();
    const a = await on();
    await app.press('Ctrl', 'Tab');
    assert.equal(await on(), 1 - a);
    await app.press('Ctrl', 'Shift', 'Tab');
    assert.equal(await on(), a);
    await app.js(`[...document.querySelectorAll('.tab .x')].at(-1).click()`);
    if (await app.js(`return !!document.querySelector('dialog[open]')`)) await app.click('Close');
    await until(async () => (await tabs(app)).length === 1, 'one tab');
  });
  feature(A, 'the plus button shows the start screen, and what is opened there takes its place', async ({ app }) => {
    const start = () => app.js(`return !!document.querySelector('.blank .home')`);
    const on = () => app.js(`return document.querySelector('.tab.on span').textContent`);
    const [first] = await tabs(app);
    await app.click('New tab');
    assert(await start());
    assert.equal(await on(), 'New tab');
    assert.deepEqual(await tabs(app), [first, 'New tab']);
    await app.press('Ctrl', 'Shift', 'w');
    assert(!(await start()), 'Ctrl+Shift+W leaves it');
    assert.deepEqual(await tabs(app), [first], 'the open tab stays');
    await app.click('New tab');
    await app.click('Terminal on this computer');
    await until(async () => !(await start()), 'the terminal in its place');
    assert.equal((await tabs(app)).length, 2);
    const shell = await on();
    assert.notEqual(shell, 'New tab');
    const go = name =>
      app.js(`[...document.querySelectorAll('.tab')].find(x => x.innerText.trim() === arguments[0]).click()`, name);
    await go(first);
    await app.click('New tab');
    await app.js(`document.querySelector('.tab.on .x').click()`);
    const back = await on();
    await app.click('New tab');
    await app.click('Split the window');
    await app.click('One pane');
    const after = await on();
    assert.deepEqual([back, after], [first, first], 'back to the tab from before, and a tab on screen has the focus');
    await go(shell);
    await app.js(`document.querySelector('.tab.on .x').click()`);
    await until(async () => (await tabs(app)).length === 1, 'one tab');
    assert.equal(await on(), first);
  });
  feature(A, 'snippets with questions, and recording what is typed', async ({ app }) => {
    await app.focusTerm();
    await app.click('Snippets');
    await app.click('New snippet');
    await app.fill('Name', 'Chào');
    await app.fill('Text to type', 'echo hello-{{who}}\n');
    await app.click('Save');
    await app.click('Run');
    await app.fill('who', 'dev');
    await app.click('Continue');
    await app.shows(/^hello-dev$/);
    await app.click('Snippets');
    await app.click('Record typing');
    await app.run('echo recorded');
    await app.click('Stop and save');
    await app.fill('Name of the snippet', 'Ghi lại');
    await app.click('Continue');
    await until(
      () => settings().snippets.some(s => s.name === 'Ghi lại' && s.text === 'echo recorded\n'),
      'the recording'
    );
    await app.click('Snippets');
    await app.click('Delete');
    if (await app.js(`return document.querySelectorAll('dialog[open]').length > 1`)) await app.click('Delete');
    await until(() => settings().snippets.length === 1, 'one snippet');
    await app.press('Escape');
  });
  feature(A, 'keys that reload a web page do not drop the connection', async ({ app }) => {
    await app.focusTerm();
    await app.run('clear; MARK=still-here');
    await app.press('F5');
    await app.press('Ctrl', 'r');
    await sleep(800);
    await app.press('Ctrl', 'c');
    await app.run('echo $MARK');
    await app.shows(/^still-here$/);
  });
  feature(A, 'a dropped connection comes back by itself, with R as well', async ({ app }) => {
    await closeAll(app);
    await session(
      app,
      {
        name: 'auto',
        port: 2299,
        user: 'tester',
        password: 'test123',
        more: { 'Reconnect automatically': true, 'Write everything on screen': true }
      },
      'Save and connect'
    );
    await online(app, 'auto');
    await app.run('echo logged-line');
    await app.shows(/^logged-line$/);
    sh(`pkill -u tester sshd || true`);
    await app.shows('Reconnecting in 5 seconds');
    await online(app, 'auto');
    await app.run('clear; exit');
    await app.shows('Press R to reconnect');
    await app.focusTerm();
    await app.type('r');
    await online(app, 'auto');
  });
  feature(A, 'a tab that comes back while it waits to reconnect connects once', async ({ app }) => {
    await closeAll(app);
    await open(app, 'auto');
    await online(app, 'auto');
    // Printed while the tab is in the other window
    await app.run('clear; sleep 4; echo there-$((40+2))');
    await tabMenu(app, 'auto', 'Open in its own window');
    await app.until(() => app.js(`return !!document.querySelector('.tab.out')`), 'the tab to leave', 20000);
    await app.at(...(await app.middle(`return document.querySelector('.tab.out span')`)));
    await app.sees('This tab is in its own window.');
    await sleep(5000);
    sh(`pkill -u tester sshd || true`);
    await app.until(() => app.js(`return !document.querySelector('.tab.out i.on')`), 'the connection to drop');
    // Late enough that the other window would reconnect too, if it still could
    await sleep(3300);
    await app.click('Bring back to this window');
    await online(app, 'auto');
    await app.shows(/^there-42$/);
    await sleep(4000);
    await app.run('clear; echo mine-$((40+2))');
    await app.shows(/^mine-42$/);
    assert.equal(sh(`pgrep -u tester -x bash | wc -l`).trim(), '1');
  });
  feature(A, 'a connection that is lost while the window opens is noticed there', async ({ app }) => {
    await closeAll(app);
    await open(app, 'auto');
    await online(app, 'auto');
    await app.run('clear; echo here-$((40+2))');
    await app.shows(/^here-42$/);
    // The message comes after the new window asked for the tab, and before it shows it
    await app.js(`const { invoke, transformCallback } = window.__TAURI_INTERNALS__;
      const handler = transformCallback(({ payload: tab }) =>
        invoke('plugin:event|emit', { event: 'closed', payload: { tab, reason: 'Lost early', lost: true } }), true);
      invoke('plugin:event|listen', { event: 'away-ready', target: { kind: 'Any' }, handler })`);
    await tabMenu(app, 'auto', 'Open in its own window');
    await app.until(() => app.js(`return !!document.querySelector('.tab.out')`), 'the tab to leave', 20000);
    await app.until(
      () => app.js(`return !document.querySelector('.tab.out i.on')`),
      'the other window to notice',
      5000
    );
    await app.at(...(await app.middle(`return document.querySelector('.tab.out span')`)));
    await app.click('Bring back to this window');
    await online(app, 'auto');
    // With what was on the screen before, and the reason
    await app.shows(/^here-42$/);
    await app.shows(/^Lost early$/);
  });
  const out = async (app, name) => {
    await tabMenu(app, name, 'Open in its own window');
    await app.until(() => app.js(`return !!document.querySelector('.tab.out')`), 'the tab to leave', 20000);
    await app.at(...(await app.middle(`return document.querySelector('.tab.out span')`)));
    await app.sees('This tab is in its own window.');
  };
  /** Call it in the other window: that one has the tab. */
  const ready = async app => {
    await app.until(() => app.js(`return !!document.querySelector('main .xterm textarea')`), 'the terminal');
    await sleep(1500);
  };
  const back = app =>
    until(() => app.js(`return !document.querySelector('.tab.out')`), 'the tab to come back', 20000);
  feature(A, 'a tab that comes back while the server is down goes on trying', async ({ app }) => {
    await closeAll(app);
    await open(app, 'auto');
    await online(app, 'auto');
    await out(app, 'auto');
    await app.inOther(() => ready(app));
    sh('kill $(cat /run/sshd.pid); pkill -u tester sshd || true');
    try {
      await app.until(() => app.js(`return !document.querySelector('.tab.out i.on')`), 'the connection to drop');
      await app.click('Bring back to this window');
      await back(app);
      await sleep(7000); // at least one attempt fails here
    } finally {
      sh(
        `/usr/sbin/sshd -p 2299 -o ListenAddress=127.0.0.1 -o PasswordAuthentication=yes -o UsePAM=yes -o X11Forwarding=yes -o X11UseLocalhost=yes -o GatewayPorts=no -o 'Subsystem=sftp internal-sftp'`
      );
    }
    await online(app, 'auto');
  });
  feature(A, 'a connection that is lost on the way back is noticed', async ({ app }) => {
    await closeAll(app);
    await open(app, 'auto');
    await online(app, 'auto');
    const bash = sh('pgrep -u tester -x bash').trim();
    await out(app, 'auto');
    await app.inOther(async () => {
      await ready(app);
      // The message that gives the tab back takes three seconds
      await app.js(`const f = window.fetch; window.fetch = async (u, o) => {
        if (/plugin:event.emit/.test(decodeURIComponent(String(u.url ?? u))) && String(o?.body).includes('away-home'))
          await new Promise(r => setTimeout(r, 3000));
        return f(u, o); }`);
    });
    await app.click('Bring back to this window');
    await sleep(1000);
    sh('pkill -u tester sshd || true');
    await back(app);
    await until(() => ![bash, ''].includes(sh('pgrep -u tester -x bash || true').trim()), 'a new shell', 20000);
    await online(app, 'auto');
    await app.run('clear; echo again-$((40+2))');
    await app.shows(/^again-42$/);
  });
  feature(A, 'a tab that is called back before its window is ready still works', async ({ app }) => {
    await closeAll(app);
    await open(app, 'auto');
    await online(app, 'auto');
    await app.js(`const { invoke, transformCallback } = window.__TAURI_INTERNALS__;
      const f = window.fetch;
      window.fetch = async (u, o) => {
        if (/plugin:event.emit/.test(decodeURIComponent(String(u.url ?? u))) && String(o?.body).includes('away-take'))
          await new Promise(r => setTimeout(r, window.__slow));
        return f(u, o);
      };
      const handler = transformCallback(({ payload }) => window.__recall && invoke('plugin:event|emit', { event: 'away-recall', payload }), false);
      invoke('plugin:event|listen', { event: 'away-ready', target: { kind: 'Any' }, handler });
      window.__recall = true`);
    // Right after the new window has the tab, and before
    for (const slow of [0, 1500]) {
      await app.js(`window.__slow = arguments[0]`, slow);
      await app.run(`clear; echo before-${slow}`);
      await app.shows(new RegExp(`^before-${slow}$`));
      await tabMenu(app, 'auto', 'Open in its own window');
      await until(async () => (await app.call('GET', '/window/handles')).length > 1, 'the window');
      await until(async () => (await app.call('GET', '/window/handles')).length === 1, 'the window to close', 20000);
      await back(app);
      await app.at(
        ...(await app.middle(
          `return [...document.querySelectorAll('.tab span')].find(x => x.textContent === 'auto')`
        ))
      );
      await app.shows(new RegExp(`^before-${slow}$`));
      await app.run(`echo after-${slow}`);
      await app.shows(new RegExp(`^after-${slow}$`));
    }
    await app.js(`window.__recall = false; window.__slow = 0`);
  });
  feature(A, 'session log', async () => {
    const dir = ctx.home + '/.config/DevQNTerm/logs';
    const all = readdirSync(dir)
      .filter(f => f.startsWith('auto'))
      .map(f => readFileSync(`${dir}/${f}`, 'utf8'))
      .join('');
    assert(all.includes('logged-line'));
  });
  feature(A, 'local terminal', async ({ app }) => {
    await closeAll(app);
    await app.click('Terminal on this computer');
    await app.until(async () => (await app.rows()).length, 'a prompt');
    await app.run('echo local-$((3*3))');
    await app.shows(/^local-9$/);
    await closeAll(app);
  });
  feature(A, 'a very long scrollback goes to the other window and back', async ({ app }) => {
    const lines = async n => {
      await app.click('Settings');
      if (!(await app.has('Lines to keep'))) await app.click('Terminal');
      await app.fill('Lines to keep', String(n));
      await app.press('Escape');
    };
    await lines(100000);
    await app.click('Terminal on this computer');
    await app.until(async () => (await app.rows()).length, 'a prompt');
    await app.run(
      `clear; seq -f 'line %.0f aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj' 1 90000; echo done-$((40+2))`
    );
    await until(async () => (await app.rows()).includes('done-42'), 'the output', 60000);
    const [name] = await tabs(app);
    await tabMenu(app, name, 'Open in its own window');
    await app.until(() => app.js(`return !!document.querySelector('.tab.out')`), 'the tab to leave', 20000);
    await app.at(...(await app.middle(`return document.querySelector('.tab.out span')`)));
    // At once, while the text is still on its way
    await app.click('Bring back to this window');
    await until(async () => !(await app.has('This tab is in its own window.')), 'the tab to come back', 60000);
    await until(async () => (await app.rows()).includes('done-42'), 'the text to come back', 60000);
    const file = ctx.home + '/work/long.txt';
    await app.files(file);
    await app.js(
      `document.querySelector('.view:not(.hide) .term').dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, ctrlKey: true, clientX: 500, clientY: 300 }))`
    );
    await app.click('Save the output to a file');
    await until(() => readFileSync(file, 'utf8').includes('done-42'), 'the file');
    assert.equal(readFileSync(file, 'utf8').match(/^line \d+ /gm).length, 90000);
    await closeAll(app);
    await lines(20000);
  });
  feature(A, 'graphical programs of the server (X11)', async ({ app }) => {
    await session(
      app,
      { name: 'x11', port: 2299, user: 'tester', password: 'test123', more: { 'Show graphical programs': true } },
      'Save and connect'
    );
    await online(app, 'x11');
    await app.run('clear; echo d=$DISPLAY; xclock -title e2e-clock &');
    await app.shows(/^d=localhost:1\d/);
    await until(() => sh('xwininfo -root -tree').includes('e2e-clock'), 'the window of xclock', 15000);
    await app.run('kill %1');
    await closeAll(app);
  });
  feature(A, 'Telnet', async ({ app }) => {
    const { createServer } = await import('node:net');
    const s = createServer(c => {
      c.write('login: ');
      c.on('data', d => /\r|\n/.test(d.toString('latin1')) && c.write('\r\nhello from telnet\r\n'));
      c.on('error', () => {});
    }).listen(2323, '127.0.0.1');
    try {
      await session(app, { kind: 'Telnet', name: 'tel', port: 2323 }, 'Save and connect');
      await app.shows('login:');
      await app.run('bob');
      await app.shows('login: bob');
      await app.shows('hello from telnet');
      await closeAll(app);
    } finally {
      s.close();
    }
  });
  feature(A, 'serial line, and the port is free again afterwards', async ({ app }) => {
    const dev = sh('readlink -f /tmp/e2e-serial').trim();
    await app.click('New session');
    await app.click('Serial');
    await app.fill('Device', dev);
    await app.fill('Name', 'com');
    await app.click('Save and connect');
    await online(app, 'com');
    await app.focusTerm();
    await app.type('ping');
    await app.press('Enter');
    await app.shows('got-ping');
    await closeAll(app);
    await until(
      () => !sh(`for p in $(pgrep -x devqn-term); do ls -l /proc/$p/fd; done; true`).includes(dev),
      'the port to be free'
    );
  });
};
