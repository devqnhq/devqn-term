import { App, clipboard } from '../app.mjs';
import { assert, closeAll, online, open, session, sh, sleep, tabMenu, until } from './common.mjs';

export default (feature, ctx) => {
  const A = 'Remote desktop';
  /** How many different colors the picture has, to tell it from an empty one. */
  const colors = app =>
    app.js(`const c = [...document.querySelectorAll('.view:not(.hide) canvas')].filter(seen).sort((a, b) => b.width - a.width)[0]; if (!c || c.width < 100) return 0;
    const t = document.createElement('canvas'); t.width = c.width; t.height = c.height; const x = t.getContext('2d'); x.drawImage(c, 0, 0);
    const d = x.getImageData(0, 0, c.width, c.height).data; const s = new Set(); for (let i = 0; i < d.length; i += 4) s.add(d[i] << 16 | d[i + 1] << 8 | d[i + 2]); return s.size`);
  const picture = app =>
    app.js(
      `const c = [...document.querySelectorAll('.view:not(.hide) canvas')].filter(seen).sort((a, b) => b.width - a.width)[0]; let h = 0; const t = document.createElement('canvas'); t.width = c.width; t.height = c.height; const x = t.getContext('2d'); x.drawImage(c, 0, 0); const d = x.getImageData(0, 0, c.width, c.height).data; for (let i = 0; i < d.length; i += 4) h = (h * 31 + d[i] + d[i + 1]) | 0; return h`
    );
  const canvas = `return [...document.querySelectorAll('.view:not(.hide) canvas')].filter(seen).sort((a, b) => b.width - a.width)[0]`;
  feature(A, 'VNC: picture, keyboard and text to the server', async ({ app }) => {
    sh('rm -f /tmp/vnctyped; true');
    await session(app, { kind: 'VNC', name: 'vnc', port: 5907, password: 'vncpass' }, 'Save and connect');
    await online(app, 'vnc');
    await until(async () => (await colors(app)) > 1, 'a picture', 15000);
    const b = await app.box(canvas);
    await app.at(b[0] + b[2] / 3, b[1] + b[3] / 3);
    await sleep(600); // a server without a window manager gives the keyboard to what is under the mouse
    await app.type('touch vnctyped');
    await app.press('Enter');
    await until(() => sh('ls /tmp').includes('vnctyped'), 'the typed command');
    clipboard.write('from-here');
    await app.click('Send what I copied');
    await until(
      () => sh('DISPLAY=:7 timeout 2 xclip -o -selection clipboard || true') === 'from-here',
      'the clipboard of the server'
    );
    await closeAll(app);
  });
  feature(A, 'VNC: a wrong password is reported', async ({ app }) => {
    await session(app, { kind: 'VNC', name: 'vnc-bad', port: 5907, password: 'nope' }, 'Save and connect');
    await until(
      () =>
        app.js(
          `return !!document.querySelector('.tab i.off') || !!document.querySelector('dialog[open] input[type=password]')`
        ),
      'the refusal',
      15000
    );
    await closeAll(app);
  });
  feature(A, 'RDP: certificate, picture, keyboard and a new size', async ({ app }) => {
    sh(
      'rm -f /home/tester/rdptyped; printf "xterm -geometry 100x30+0+0\\n" > /home/tester/.xsession; chown tester /home/tester/.xsession; pkill -u tester Xorg || true'
    );
    await session(
      app,
      { kind: 'RDP', name: 'rdp', port: 3390, user: 'tester', password: 'test123' },
      'Save and connect'
    );
    await app.sees('is not verified', 20000);
    await app.click('Trust and connect');
    await online(app, 'rdp');
    await until(async () => (await colors(app)) > 2, 'a picture', 30000);
    await sleep(3000);
    const b = await app.box(canvas);
    await app.at(b[0] + 200, b[1] + 100);
    await sleep(500);
    await app.type('touch rdptyped');
    await app.press('Enter');
    await until(() => sh('ls /home/tester').includes('rdptyped'), 'the typed command');
    const width = () => app.js(`return (() => { ${canvas} })().width`);
    const before = await width();
    await app.drag([268, 400], [420, 400]); // a wider list of sessions leaves less room
    await until(async () => (await width()) !== before && (await width()) > 100, 'the new size', 20000);
    await until(async () => (await colors(app)) > 2, 'a picture after that', 15000);
    await app.drag([422, 400], [268, 400]);
    // To its own window and back: the same session, and the whole picture again
    const xorg = sh('pgrep -u tester -x Xorg').trim();
    await tabMenu(app, 'rdp', 'Open in its own window');
    await app.until(() => app.js(`return !!document.querySelector('.tab.out')`), 'the tab to leave', 20000);
    await app.at(...(await app.middle(`return document.querySelector('.tab.out span')`)));
    await app.sees('This tab is in its own window.');
    await sleep(3000);
    await app.js(`const c = (() => { ${canvas} })(); c.getContext('2d').clearRect(0, 0, c.width, c.height)`);
    await app.click('Bring back to this window');
    await until(async () => !(await app.has('This tab is in its own window.')), 'the tab to come back');
    await until(async () => (await colors(app)) > 2, 'the picture after coming back', 15000);
    assert.equal(sh('pgrep -u tester -x Xorg').trim(), xorg);
    await online(app, 'rdp');
    // The reason for a failure in that window comes back with the tab
    await tabMenu(app, 'rdp', 'Open in its own window');
    await app.until(() => app.js(`return !!document.querySelector('.tab.out')`), 'the tab to leave', 20000);
    await app.at(...(await app.middle(`return document.querySelector('.tab.out span')`)));
    await app.sees('This tab is in its own window.');
    await app.inOther(async () => {
      await until(async () => (await app.js(`return document.querySelector('canvas')?.width`)) > 100, 'the picture');
      sh('pkill -u tester Xorg || true');
      await app.sees('Reconnect', 30000);
      sh('pkill -x xrdp || true');
      await app.click('Reconnect');
      await app.sees('The computer refused the connection.', 30000);
    });
    await app.click('Bring back to this window');
    await until(async () => !(await app.has('This tab is in its own window.')), 'the tab to come back');
    await app.sees('The computer refused the connection.');
    await until(() => {
      sh('pgrep -x xrdp || { rm -f /run/xrdp/xrdp.pid /var/run/xrdp.pid; xrdp >/dev/null 2>&1; }');
      return sh('ss -ltn').includes(':3390');
    }, 'the server to start again');
    await app.click('Reconnect');
    await online(app, 'rdp');
    await closeAll(app);
  });
  feature(A, 'RDP: a password refused in its own window is asked for again after coming back', async ({ app }) => {
    await open(app, 'rdp');
    await online(app, 'rdp');
    await tabMenu(app, 'rdp', 'Open in its own window');
    await app.until(() => app.js(`return !!document.querySelector('.tab.out')`), 'the tab to leave', 20000);
    await app.at(...(await app.middle(`return document.querySelector('.tab.out span')`)));
    await app.inOther(async () => {
      await until(async () => (await app.js(`return document.querySelector('canvas')?.width`)) > 100, 'the picture');
      // xrdp shows its own form instead of refusing, so the answer of the app is replaced
      await app.js(`const f = window.fetch;
        window.fetch = (u, o) => /open_rdp/.test(decodeURIComponent(String(u.url ?? u)))
          ? Promise.resolve(new Response(JSON.stringify('Sign-in refused: check the user name, password and domain.'),
              { headers: { 'content-type': 'application/json', 'tauri-response': 'error' } }))
          : f(u, o)`);
      sh('pkill -u tester Xorg || true');
      await app.sees('Reconnect', 30000);
      await app.click('Reconnect');
      await app.sees('Sign-in refused');
    });
    await app.click('Bring back to this window');
    await until(async () => !(await app.has('This tab is in its own window.')), 'the tab to come back');
    await app.sees('Sign-in refused');
    await app.click('Reconnect');
    await app.sees('Enter the Windows password');
    await app.js(
      `const i = top().querySelector('input[type=password]'); i.value = 'test123'; i.dispatchEvent(new Event('input', { bubbles: true }))`
    );
    await app.click('Continue');
    await online(app, 'rdp');
    await until(async () => (await colors(app)) > 2, 'the picture', 30000);
    await closeAll(app);
  });
};
