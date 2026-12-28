import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { App } from '../app.mjs';
import { assert, closeAll, node, online, open, session, sh, sleep, tabs, until } from './common.mjs';

export default (feature, ctx) => {
  const A = 'Settings';
  const dir = ctx.home + '/.config/DevQNTerm';
  const settings = () => JSON.parse(readFileSync(dir + '/settings.json', 'utf8'));
  feature(A, 'language, light and dark, terminal colors and font', async ({ app }) => {
    await app.click('Settings');
    await app.fill('Language', 'vi');
    await app.sees('Cài đặt');
    await app.fill('Ngôn ngữ', 'en');
    await app.sees('Appearance');
    await app.fill('Appearance', 'Light');
    await until(() => app.js(`return document.documentElement.dataset.theme === 'light'`), 'the light look');
    await app.fill('Appearance', 'Dark');
    const names = await app.js(`return [...field('Terminal colors').options].map(o => o.text)`);
    for (const n of names) await app.fill('Terminal colors', n);
    await app.fill('Terminal colors', names[0]);
    await app.fill('Font size', '18');
    await app.click('Done');
    await until(() => settings().fontSize === 18 && settings().theme === 'dark', 'the saved settings');
    await app.click('Settings');
    await app.fill('Font size', '14');
    await app.click('Done');
  });
  feature(A, 'the session list moves to the right, keeps its handle, and stays there', async ({ app }) => {
    const box = c => app.box(`return document.querySelector('.body > ${c}')`);
    const left = await box('aside');
    assert.equal(left[0], 0);
    await app.click('Move the list to the right');
    const width = await app.js(`return innerWidth`);
    const right = await box('aside');
    assert.equal(Math.round(right[0] + right[2]), width, 'at the right edge');
    assert.equal((await box('main'))[0], 0, 'the tabs begin at the left edge');
    const s = await box('.split');
    assert(s[0] + s[2] <= right[0] + 1, 'the handle is between them');
    await app.shot(`${ctx.out}/right.png`);
    await app.drag([s[0] + 2, 400], [s[0] - 98, 400]);
    const wide = (await box('aside'))[2];
    assert(Math.abs(wide - right[2] - 100) < 5, `pulling to the left makes it wider: ${right[2]} to ${wide}`);
    await until(() => settings().sidebarRight && settings().sidebar > left[2] + 90, 'the saved settings');
    await ctx.stop();
    app = await ctx.start();
    await until(async () => (await box('main'))[0] === 0, 'the list on the right after a restart');
    await app.click('Move the list to the left');
    assert.equal((await box('aside'))[0], 0);
    const back = await box('.split');
    await app.drag([back[0] + 2, 400], [back[0] - 98, 400]);
    assert(Math.abs((await box('aside'))[2] - left[2]) < 5, 'the handle works the usual way again');
  });
  feature(A, 'the session list hides with the button and the keys, and stays hidden', async ({ app }) => {
    const width = () => app.js(`return document.querySelector('.body > aside').offsetWidth`);
    const all = () => app.js(`return document.querySelector('.body > main').offsetWidth === innerWidth`);
    const before = await width();
    for (const name of ['Hide the session list', 'Move the list to the right']) {
      const at = await app.box(`return document.querySelector('[aria-label="${name}"]')`);
      await app.mouse(App.to(at[0] + at[2] / 2, at[1] + at[3] / 2));
      await sleep(200);
      const tip = await app.js(
        `return getComputedStyle(document.querySelector('[aria-label="${name}"]'), '::after').content`
      );
      assert(tip.includes(name), `the name shows under the pointer: ${tip}`);
      await app.shot(`${ctx.out}/tip-${name[0]}.png`);
    }
    await app.click('Hide the session list');
    assert.equal(await width(), 0);
    assert(await all(), 'the rest takes the whole window');
    await until(() => settings().sidebarHidden, 'the saved settings');
    await ctx.stop();
    app = await ctx.start();
    await until(all, 'the hidden list after a restart');
    await app.click('Terminal');
    await app.js(`document.querySelector('.menu button').click()`);
    await app.until(() => app.js(`return document.activeElement?.closest('.xterm') !== null`), 'the terminal');
    await app.press('Ctrl', 'Shift', 'b');
    await until(async () => (await width()) === before, 'the list, from inside a terminal');
    await closeAll(app);
  });
  feature(A, 'tabs come back after a restart, and settings are kept', async ({ app }) => {
    await session(app, { name: 'kept', port: 2299, user: 'tester', password: 'test123' }, 'Save and connect');
    // Asked only when no test before this one trusted the server
    const known = () => app.js(`return !!document.querySelector('.tab i.on')`);
    await until(async () => (await app.has('SHA256:')) || (await known()), 'the question or the connection');
    if (await app.has('SHA256:')) await app.click('Trust and connect');
    await online(app, 'kept');
    await sleep(500);
    await ctx.stop();
    app = await ctx.start();
    await online(app, 'kept');
    await closeAll(app);
  });
  feature(A, 'a master password encrypts the saved ones and is asked at the start', async ({ app }) => {
    const answer = async text => {
      await app.until(() => app.js(`return !!top().querySelector('input[type=password]')`), 'the question');
      await app.js(
        `const i = top().querySelector('input[type=password]'); i.value = arguments[0]; i.dispatchEvent(new Event('input', { bubbles: true }))`,
        text
      );
      await app.click('Continue');
      await sleep(900);
    };
    await app.click('Settings');
    await app.click('Set a master password');
    await answer('ngắn');
    await app.sees('Too short');
    await app.click('Close');
    await app.click('Set a master password');
    await answer('chủ nhà 123');
    await answer('chủ nhà 123');
    await app.sees('Change the master password');
    await app.click('Done');
    await ctx.stop();
    app = await ctx.start();
    await app.sees('Enter the master password');
    await answer('sai mật khẩu');
    await app.sees('Wrong master password');
    await answer('chủ nhà 123');
    await open(app, 'kept');
    await online(app, 'kept');
    await closeAll(app);
    await app.click('Settings');
    await app.click('Remove it');
    await sleep(500);
    if (await app.js(`return document.querySelectorAll('dialog[open]').length > 1`))
      await app.js(`[...top().querySelectorAll('.actions button')].at(-1).click()`);
    await app.sees('Set a master password');
    await app.click('Done');
    await open(app, 'kept');
    await online(app, 'kept');
    await closeAll(app);
  });
  feature(A, 'empty the history of undo', async ({ app }) => {
    await app.click('Settings');
    await app.click('Empty the history');
    await sleep(300);
    await app.js(`[...top().querySelectorAll('.actions button')].at(-1).click()`);
    await app.sees('In use: 0 B');
    await app.click('Done');
  });
  feature(A, 'a damaged session list is replaced by its backup', async ({ app }) => {
    await session(app, { name: 'second', port: 2299, user: 'tester' });
    await sleep(500);
    await ctx.stop();
    writeFileSync(dir + '/sessions.json', '{"broken');
    app = await ctx.start();
    await app.sees('The backup was opened');
    await app.click('Close');
    await app.middle(node('kept'));
  });
  feature(A, 'portable: a folder named data next to the program keeps everything', async () => {
    await ctx.stop();
    sh(`rm -rf ${ctx.home}/usb; mkdir -p ${ctx.home}/usb/data`);
    sh(
      `cp --reflink=auto ${process.env.APP ?? new URL('../../src-tauri/target/debug/devqn-term', import.meta.url).pathname} ${ctx.home}/usb/devqn-term`
    );
    const app = (ctx.app = await App.start(ctx.home + '/usb/devqn-term', ctx.home));
    await session(app, { name: 'on-usb', port: 22, user: 'u' });
    await until(
      () => readFileSync(ctx.home + '/usb/data/sessions.json', 'utf8').includes('on-usb'),
      'the session in that folder'
    );
    assert(!readFileSync(dir + '/sessions.json', 'utf8').includes('on-usb'));
  });
};
