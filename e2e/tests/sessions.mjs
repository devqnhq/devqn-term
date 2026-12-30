import { readFileSync, writeFileSync } from 'node:fs';
import { App } from '../app.mjs';
import {
  assert,
  closeAll,
  grip,
  node,
  nodeMenu,
  online,
  open,
  session,
  sh,
  sleep,
  tabMenu,
  tabs,
  until
} from './common.mjs';

export default (feature, ctx) => {
  const A = 'Sessions';
  const saved = () => JSON.parse(readFileSync(ctx.home + '/.config/DevQNTerm/sessions.json', 'utf8'));
  feature(
    A,
    'a new session asks to trust the server, signs in, and saves the password in the keychain only',
    async ({ app }) => {
      await session(app, { name: 'web', port: 2299, user: 'tester', password: 'test123' }, 'Save and connect');
      await app.sees('SHA256:');
      await app.click('Trust and connect');
      await online(app, 'web');
      await app.shows('tester@');
      const text = readFileSync(ctx.home + '/.config/DevQNTerm/sessions.json', 'utf8');
      assert(text.includes('2299') && !text.includes('test123'));
      // Once trusted and saved, nothing is asked any more
      await closeAll(app);
      await open(app, 'web');
      await online(app, 'web');
      await closeAll(app);
    }
  );
  feature(A, 'a wrong password is asked for again', async ({ app }) => {
    await session(app, { name: 'wrong', port: 2299, user: 'tester', password: 'nope' }, 'Save and connect');
    await app.until(
      // The session form has a password too, and stays open until the keychain has answered
      () => app.js(`return !!field('Save in the system keychain') && !!top().querySelector('input[type=password]')`),
      'the question'
    );
    await app.js(
      `const i = top().querySelector('input[type=password]'); i.value = 'test123'; i.dispatchEvent(new Event('input', { bubbles: true }))`
    );
    await app.fill('Save in the system keychain', true);
    await app.click('Continue');
    await online(app, 'wrong');
    await closeAll(app);
  });
  feature(A, 'a typed password can be shown after leaving the field, a saved one cannot', async ({ app }) => {
    const type = () => app.js(`return field('Password').type`);
    await app.click('New session');
    await app.fill('Password', 'first');
    await app.fill('Name', 'elsewhere');
    await app.js(`field('Password').focus()`);
    assert((await type()) === 'password');
    await app.click('Show the password');
    assert((await type()) === 'text' && (await app.value('Password')) === 'first');
    await app.click('Hide the password');
    assert((await type()) === 'password' && (await app.value('Password')) === 'first');
    await app.press('Escape');
    await nodeMenu(app, 'web', 'Edit');
    await app.click('Show the password');
    assert((await app.value('Password')) === '');
    await app.press('Escape');
  });
  feature(A, 'edit, duplicate, folder, note, color and filter', async ({ app }) => {
    await nodeMenu(app, 'wrong', 'Edit');
    await app.fill('Name', 'Máy kế toán');
    await app.fill('Note', 'tầng hai');
    if (!(await app.js(`return top().querySelector('details').open`))) await app.click('More options');
    await app.js(`top().querySelectorAll('.dot')[2].click()`);
    await app.click('Save');
    await nodeMenu(app, 'Máy kế toán', 'Duplicate');
    await app.middle(node('Máy kế toán (2)'));
    await app.at(...(await app.middle(node('web'))));
    await nodeMenu(app, 'web', 'New folder here');
    await app.fill('Folder name', 'Công ty');
    await app.click('Continue');
    await app.fill('Filter sessions', 'may ke toan');
    await until(
      async () => (await app.js(`return document.querySelectorAll('.tree [data-node]').length`)) === 2,
      'the filter without accents'
    );
    await app.fill('Filter sessions', 'tang hai');
    await app.middle(node('Máy kế toán'));
    await app.fill('Filter sessions', '');
    const s = saved().Sessions;
    const x = s.find(n => n.Name === 'Máy kế toán');
    assert(x.Note === 'tầng hai' && x.Opt.color && s.some(n => n.Kind === 'Folder' && n.Name === 'Công ty'));
  });
  feature(A, 'dragging shows what moves and where it would go', async ({ app }) => {
    const from = await app.middle(grip('Máy kế toán'));
    const move = async to => {
      await app.mouse(App.to(...to), App.to(to[0] + 1, to[1]));
      await sleep(100);
      return app.js(`const names = c => [...document.querySelectorAll('.tree .' + c)].map(x => x.innerText.trim()).join();
        return { ghost: document.querySelector('.ghost')?.innerText.trim(), moved: names('moved'), into: names('into'),
          before: names('before'), top: !!document.querySelector('.tree.outside') }`);
    };
    const idle = { ghost: null, moved: '', into: '', before: '', top: false };
    const held = { ...idle, ghost: 'Máy kế toán', moved: 'Máy kế toán' };
    const before = JSON.stringify(saved().Sessions);
    await app.mouse(App.to(...from), App.down());
    assert.deepEqual(await move([from[0] + 2, from[1]]), idle, 'a click is not a drag');
    const folder = await app.middle(node('Công ty'));
    assert.deepEqual(await move(folder), { ...held, into: 'Công ty' });
    await app.shot(`${ctx.out}/drag.png`);
    assert.deepEqual(await move(await app.middle(node('web'))), { ...held, before: 'web' });
    const b = await app.box(`return document.querySelector('.tree')`);
    assert.deepEqual(await move([b[0] + 80, b[1] + b[3] - 60]), { ...held, top: true });
    assert.deepEqual(await move(from), held, 'it cannot go into itself');
    await app.mouse(App.up());
    await sleep(300);
    assert.deepEqual(await move(from), idle, 'nothing is left after the drop');
    assert.equal(JSON.stringify(saved().Sessions), before);
  });
  feature(A, 'a square drawn with the mouse selects sessions', async ({ app }) => {
    const all = await app.js(`return [...document.querySelectorAll('.tree .name')].map(x => x.textContent)`);
    const on = () => app.js(`return [...document.querySelectorAll('.tree .sel .name')].map(x => x.textContent)`);
    const before = JSON.stringify(saved().Sessions);
    const spot = async name => {
      const b = await app.box(node(name));
      return [b[0] + b[2] - 6, b[1] + b[3] / 2];
    };
    assert(all.length >= 3, `enough sessions: ${all}`);
    const [a, b] = [await spot(all[0]), await spot(all[2])];
    await app.mouse(App.to(...a), App.down(), App.to(a[0] - 20, a[1] + 10), App.to(b[0] - 60, b[1]));
    assert.deepEqual(await on(), all.slice(0, 3));
    await app.shot(`${ctx.out}/square-sessions.png`);
    await app.mouse(App.to(b[0] - 60, a[1] + 8), App.up());
    assert.deepEqual(await on(), all.slice(0, 1), 'the click at the end changes nothing');
    const t = await app.box(`return document.querySelector('.tree')`);
    // What is selected moves from anywhere in its row. Outside of the list it is let go
    await app.mouse(App.to(...a), App.down(), App.to(a[0] - 20, a[1] + 5), App.to(t[0] + t[2] + 150, a[1] + 100));
    const held = await app.js(
      `return [document.querySelector('.ghost')?.innerText.trim(), !!document.querySelector('.band')]`
    );
    await app.mouse(App.up());
    assert.deepEqual(held, [all[0], false], 'the session is dragged');
    // From the empty space below, upwards
    const low = [t[0] + 80, t[1] + t[3] - 60];
    const last = await spot(all.at(-1));
    await app.mouse(App.to(...low), App.down(), App.to(low[0], low[1] - 20), App.to(low[0] + 30, last[1]), App.up());
    assert.deepEqual(await on(), all.slice(-1));
    assert.equal(JSON.stringify(saved().Sessions), before, 'nothing moved, opened or closed');
    await app.press('Escape');
  });
  feature(A, 'drag into a folder, select several, delete with the keyboard', async ({ app }) => {
    await app.drag(await app.middle(grip('Máy kế toán')), await app.middle(node('Công ty')));
    await until(
      () => saved().Sessions.find(n => n.Name === 'Công ty').Children.length === 1,
      'the session in the folder'
    );
    await app.at(...(await app.middle(node('Máy kế toán (2)'))));
    await app.press('Delete');
    await app.click('Delete');
    await until(() => !JSON.stringify(saved()).includes('(2)'), 'the session to go');
    await app.at(...(await app.middle(node('web'))));
    await app.js(
      `const e = (() => { ${node('Công ty')} })(); e.dispatchEvent(new MouseEvent('click', { bubbles: true, ctrlKey: true }))`
    );
    await nodeMenu(app, 'web', 'Put into a new folder');
    await app.fill('Folder name', 'Tất cả');
    await app.click('Continue');
    await until(() => saved().Sessions.length === 1 && saved().Sessions[0].Children.length === 2, 'the new folder');
    // Back to the top
    const b = await app.box(`return document.querySelector('.tree')`);
    await app.drag(await app.middle(grip('web')), [b[0] + 80, b[1] + b[3] - 60]);
    await until(() => saved().Sessions.length === 2, 'web at the top');
  });
  feature(A, 'connect to all sessions in a folder', async ({ app }) => {
    await nodeMenu(app, 'Tất cả', 'Connect to all inside');
    await online(app, 'Máy kế toán');
    await closeAll(app);
  });
  feature(A, 'quick connect, and an address that is not valid', async ({ app }) => {
    await app.fill('Quick connect', 'a b c');
    await app.js(`field('Quick connect').form.requestSubmit()`);
    await app.sees('This address is not valid');
    await app.click('Close');
    await app.fill('Quick connect', 'tester@127.0.0.1:2299');
    await app.js(`field('Quick connect').form.requestSubmit()`);
    await app.until(() => app.js(`return !!top().querySelector('input[type=password]')`), 'the password');
    await app.js(
      `const i = top().querySelector('input[type=password]'); i.value = 'test123'; i.dispatchEvent(new Event('input', { bubbles: true }))`
    );
    await app.click('Continue');
    await online(app, '127.0.0.1');
    assert(!JSON.stringify(saved()).includes('"Name": "127.0.0.1"'));
    await closeAll(app);
  });
  feature(A, 'tabs: rename, duplicate, move, color, close the others, Ctrl+Tab, middle click', async ({ app }) => {
    await open(app, 'web');
    await online(app, 'web');
    await tabMenu(app, 'web', 'Rename');
    await app.fill('Name of the tab', 'một');
    await app.click('Continue');
    await tabMenu(app, 'một', 'Duplicate');
    await online(app, 'web');
    await tabMenu(app, 'web', 'Move left');
    assert.deepEqual(await tabs(app), ['web', 'một']);
    await tabMenu(app, 'web');
    await app.js(`document.querySelectorAll('.menu .dots button')[1].click()`);
    await until(
      () =>
        app.js(
          `return getComputedStyle(document.querySelector('.tab')).getPropertyValue('--mark').trim() !== 'transparent'`
        ),
      'the color'
    );
    const on = () => app.js(`return document.querySelector('.tab.on span').textContent`);
    const before = await on();
    await app.press('Ctrl', 'Tab');
    assert.notEqual(await on(), before);
    await tabMenu(app, 'một', 'Close the others');
    if (await app.js(`return !!document.querySelector('dialog[open]')`)) await app.click('Close');
    await until(async () => (await tabs(app)).length === 1, 'one tab');
    await app.js(
      `document.querySelector('.tab').dispatchEvent(new MouseEvent('auxclick', { bubbles: true, button: 1 }))`
    );
    await until(
      async () => (await tabs(app)).length === 0 || (await app.js(`return !!document.querySelector('dialog[open]')`)),
      'the tab to close'
    );
    await closeAll(app);
  });
  feature(A, 'search everything with Ctrl+Shift+P, without accents', async ({ app }) => {
    await app.press('Ctrl', 'Shift', 'p');
    await app.fill('Search sessions', 'may ke');
    await app.sees('Máy kế toán');
    await app.press('Enter');
    await online(app, 'Máy kế toán');
    await closeAll(app);
    await app.press('Ctrl', 'Shift', 'p');
    await app.fill('Search sessions', 'settings');
    await app.press('Enter');
    await app.sees('Appearance');
    await app.click('Done');
  });
  feature(A, 'import from a file, and export', async ({ app }) => {
    writeFileSync(
      ctx.home + '/fz.xml',
      `<?xml version="1.0"?><FileZilla3><Servers><Server><Host>10.0.0.9</Host><Port>21</Port><Protocol>0</Protocol><User>u</User><Pass encoding="base64">c2VjcmV0</Pass><Name>Từ FileZilla</Name></Server></Servers></FileZilla3>`
    );
    await app.files(ctx.home + '/fz.xml');
    await app.click('Import');
    await app.click('Open file');
    await until(() => JSON.stringify(saved()).includes('Từ FileZilla'), 'the imported session');
    assert(!JSON.stringify(saved()).includes('secret'));
    for (let i = 0; i < 2; i++) await app.press('Escape');
    await app.files(ctx.home + '/export.json');
    await app.click('Settings');
    await app.click('Export sessions');
    await until(() => readFileSync(ctx.home + '/export.json', 'utf8').includes('Từ FileZilla'), 'the export');
    for (let i = 0; i < 2; i++) await app.press('Escape');
  });
  feature(A, 'import finds the sessions of OpenSSH by itself', async ({ app }) => {
    sh(
      `mkdir -p ${ctx.home}/.ssh; printf 'Host tu-openssh\\n  HostName 10.0.0.8\\n  User root\\n' > ${ctx.home}/.ssh/config`
    );
    await app.click('Import');
    await app.sees('Found on this computer');
    await app.click('Import');
    await until(() => JSON.stringify(saved()).includes('tu-openssh'), 'the session');
    for (let i = 0; i < 2; i++) await app.press('Escape');
  });
};
