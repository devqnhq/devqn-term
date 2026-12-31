import { copyFileSync, readFileSync, rmSync, statSync } from 'node:fs';
import { assert, closeAll, node, nodeMenu, online, open, session, sh, sleep, until } from './common.mjs';

export default (feature, ctx) => {
  const A = 'KeePass';
  const file = ctx.home + '/work/kho.kdbx';
  const sample = new URL('../../src-tauri/tests/keepass/test.kdbx', import.meta.url).pathname;
  const PASS = 'kho thử 123';
  const QUESTION = 'Enter the password of the KeePass file';
  const dir = ctx.home + '/.config/DevQNTerm/';
  const saved = name => {
    const all = list => list.flatMap(n => [n, ...all(n.Children)]);
    return all(JSON.parse(readFileSync(dir + 'sessions.json', 'utf8')).Sessions).find(n => n.Name === name);
  };
  const answer = async (app, text) => {
    await app.until(() => app.js(`return !!top().querySelector('input[type=password]')`), 'the question');
    await app.js(
      `const i = top().querySelector('input[type=password]'); i.value = arguments[0]; i.dispatchEvent(new Event('input', { bubbles: true }))`,
      text
    );
    await app.click('Continue');
  };
  /** Asked only when no test before this one trusted the server. */
  const connected = async (app, name) => {
    const on = () => app.js(`return !!document.querySelector('.tab i.on')`);
    await until(async () => (await app.has('SHA256:')) || (await on()), 'the question or the connection', 20000);
    if (await app.has('SHA256:')) await app.click('Trust and connect');
    await online(app, name);
  };
  const lock = async app => {
    await app.click('Settings');
    await app.click('Lock KeePass');
    await app.click('Done');
  };

  feature(A, 'a session takes its password from the file, which stays as it is', async ({ app }) => {
    copyFileSync(sample, file);
    const before = statSync(file).mtimeMs;
    await app.click('Settings');
    await app.files(file);
    await app.js(
      `[...top().querySelectorAll('label')].find(l => own(l).startsWith('KeePass file')).querySelector('button').click()`
    );
    await app.click('Unlock KeePass');
    await answer(app, 'sai');
    await app.sees('Wrong password or key file', 20000);
    await answer(app, PASS);
    await app.until(() => app.js(`return !!button('Lock KeePass')`), 'the open file', 20000);
    await app.click('Done');

    // With a saved password first, which has to go
    await session(app, { name: 'kp', port: 2299, password: 'old' });
    await until(() => saved('kp'), 'the session');
    const id = saved('kp').Id;
    await until(() => app.invoke('has_password', { id }), 'the saved password');
    await nodeMenu(app, 'kp', 'Edit');
    await app.click('Take it from KeePass');
    await app.sees('màn hình');
    assert(!(await app.has('xóa rồi')), 'the recycle bin is not offered');
    await app.fill('Search KeePass', 'may chu tester');
    await app.click('web');
    assert.equal(await app.value('User name'), 'tester');
    await app.sees('KeePass: web');
    await app.click('Save and connect');
    await connected(app, 'kp');
    assert.equal(await app.invoke('has_password', { id }), false);
    assert(!readFileSync(dir + 'sessions.json', 'utf8').includes('test123'));
    assert(!readFileSync(dir + 'settings.json', 'utf8').includes(PASS));
    assert.equal(statSync(file).mtimeMs, before);
    assert(readFileSync(file).equals(readFileSync(sample)));
    await closeAll(app);
  });

  feature(A, 'after a restart the file is asked for once, and again after locking', async ({ app }) => {
    await ctx.stop();
    app = await ctx.start();
    await app.middle(node('kp'));
    await closeAll(app);
    await open(app, 'kp');
    await app.sees(QUESTION);
    await answer(app, 'sai');
    await app.sees('Wrong password or key file', 20000);
    await answer(app, PASS);
    await online(app, 'kp');
    await closeAll(app);
    await open(app, 'kp');
    await online(app, 'kp');
    await closeAll(app);
    await lock(app);
    await open(app, 'kp');
    await app.sees(QUESTION);
    await app.click('Cancel');
    await app.sees('KeePass is locked.');
    assert(!(await app.js(`return !!document.querySelector('.tab i.on')`)));
    await closeAll(app);
  });

  feature(A, 'two connections at once ask for the file once, and both get the password', async ({ app }) => {
    assert.equal(await app.invoke('keepass_open'), false);
    await app.js(
      `window.__ran = null;
      const go = tab => window.__TAURI_INTERNALS__.invoke('run_command', { tab, node: arguments[0], via: [], command: 'echo hi' });
      Promise.all([go('one'), go('two')]).then(r => (window.__ran = r.map(x => x.output.trim())), e => (window.__ran = String(e)))`,
      saved('kp')
    );
    await app.sees(QUESTION);
    await answer(app, PASS);
    const ran = await app.until(() => app.js('return window.__ran'), 'both commands', 20000);
    assert.deepEqual(ran, ['hi', 'hi']);
    assert(!(await app.js(`return !!document.querySelector('dialog[open]')`)));
  });

  feature(A, 'FTP behind a jump host: both take their passwords from the file', async ({ app }) => {
    await session(app, { kind: 'FTP', name: 'kp-ftp', port: 2121, more: { 'Connect through': 'kp' } });
    await nodeMenu(app, 'kp-ftp', 'Edit');
    await app.click('Take it from KeePass');
    await app.sees('màn hình');
    await app.click('web');
    await app.click('Save and connect');
    await online(app, 'kp-ftp');
    await closeAll(app);
  });

  feature(A, 'a tunnel does not come back while KeePass is locked, and asks nothing by itself', async ({ app }) => {
    const get = () => sh(`curl -s --noproxy '*' -m 5 http://127.0.0.1:15009/ || true`);
    await app.click('Tunnels');
    if (await app.js(`return !!button('New tunnel')`)) await app.click('New tunnel');
    await app.fill('Go through', 'kp');
    await app.fill('Port to open here', '15009');
    await app.fill('Address of the service', '127.0.0.1');
    await app.fill('Port of the service', '18080');
    await app.click('Save and start');
    await until(() => get() === 'from-the-service', 'the service through the tunnel', 15000);
    // "Lock now" of the master password does this
    await app.invoke('master_lock');
    assert.equal(await app.invoke('keepass_open'), false);
    sh('pkill -u tester sshd || true');
    await app.sees('KeePass is locked.', 20000);
    assert(!(await app.js(`return !!top().querySelector('input[type=password]')`)), 'no question');
    assert.equal(get(), '');
    assert.equal(await app.invoke('keepass_unlock', { password: PASS }), true);
    await until(() => get() === 'from-the-service', 'the tunnel to come back', 40000);
    await app.click('Stop');
    await app.press('Escape');
  });

  feature(A, 'VNC takes its password from the file too', async ({ app }) => {
    await session(app, { kind: 'VNC', name: 'kp-vnc', port: 5907 });
    await nodeMenu(app, 'kp-vnc', 'Edit');
    await app.click('Take it from KeePass');
    await app.sees('màn hình', 20000);
    await app.click('màn hình');
    await app.click('Save and connect');
    await online(app, 'kp-vnc');
    await closeAll(app);
  });

  feature(A, 'without the file it says so, and the password can be typed but not saved', async ({ app }) => {
    rmSync(file);
    await open(app, 'kp');
    await app.sees('Cannot read the KeePass file');
    await app.click('Close');
    await app.sees('Enter the password');
    assert(!(await app.has('Save in the system keychain')));
    await answer(app, 'test123');
    await online(app, 'kp');
    await closeAll(app);
    await app.click('Settings');
    await app.click('Do not use');
    await sleep(500);
    await app.click('Done');
    assert.equal(JSON.parse(readFileSync(dir + 'settings.json', 'utf8')).keepass, '');
    await nodeMenu(app, 'kp', 'Edit');
    await app.click('Do not use KeePass');
    await app.click('Save');
    await until(() => saved('kp').Opt.keepass === '', 'the session without KeePass');
  });
};
