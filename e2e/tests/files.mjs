import { existsSync, readFileSync, writeFileSync, chmodSync, statSync } from 'node:fs';
import { App, clipboard } from '../app.mjs';
import { assert, closeAll, node, nodeMenu, online, open, remote, session, sh, sleep, tabs, until } from './common.mjs';

/** The same steps for every kind of server. `kind` is SFTP or FTP. */
export const steps = (feature, ctx, A, connect, D) => {
  const L = ctx.home + '/work/' + A.replace(/\W/g, '');
  const R = '/home/tester/' + D;
  const read = f => {
    try {
      return remote(`cat '${R}/${f}'`);
    } catch {
      return null;
    }
  };
  const here = f => {
    try {
      return readFileSync(`${L}/${f}`, 'utf8');
    } catch {
      return null;
    }
  };
  const toRight = async app => {
    await app.click('Copy to the right');
  };
  const toLeft = async app => {
    await app.click('Copy to the left');
  };
  const refresh = async app => {
    await app.js(`for (const s of [0, 1]) button('Refresh (F5)', pane(s)).click()`);
    await sleep(700);
  };
  const quiet = async app => {
    await until(
      () => app.js(`return !document.querySelector('.queue .row.active, .queue .row.waiting')`),
      'the transfers to end',
      30000
    );
    await sleep(900); // the panels read their folders again
  };

  feature(A, 'connect and open folders on both sides', async ({ app }) => {
    sh(
      `rm -rf ${L}; mkdir -p '${L}/thư mục/con'; cd ${L}; echo one > 1.txt; echo hai > 'thư mục/tiếng Việt.txt'; echo deep > 'thư mục/con/x'; head -c 3000000 /dev/urandom > big.bin`
    );
    remote(`rm -rf ${R}; mkdir -p ${R}`);
    await connect(app);
    await app.go(0, L);
    await app.go(1, R);
    assert((await app.names(0)).includes('1.txt'));
  });
  feature(A, 'upload files and folders with accents', async ({ app }) => {
    for (const n of ['1.txt', 'thư mục', 'big.bin']) {
      await app.pick(0, n);
      await toRight(app);
    }
    await quiet(app);
    assert.equal(read('1.txt'), 'one\n');
    assert.equal(read('thư mục/tiếng Việt.txt'), 'hai\n');
    assert.equal(read('thư mục/con/x'), 'deep\n');
    assert.equal(sh(`sha256sum < ${L}/big.bin`), remote(`sha256sum < ${R}/big.bin`));
  });
  feature(A, 'a download over an existing file asks: skip, keep both, replace', async ({ app }) => {
    await refresh(app);
    const again = async answer => {
      await app.pick(1, '1.txt');
      await toLeft(app);
      await app.sees('"1.txt" already exists');
      await app.click(answer);
      await quiet(app);
      await sleep(300);
    };
    writeFileSync(L + '/1.txt', 'mine\n');
    await again('Skip');
    assert.equal(here('1.txt'), 'mine\n');
    await again('Keep both');
    assert.equal(here('1 (1).txt'), 'one\n');
    assert.equal(here('1.txt'), 'mine\n');
    await again('Replace');
    assert.equal(here('1.txt'), 'one\n');
  });
  feature(A, 'an upload over an existing file asks: skip, keep both, replace', async ({ app }) => {
    const again = async answer => {
      await app.pick(0, '1.txt');
      await toRight(app);
      await app.sees('"1.txt" already exists');
      await app.click(answer);
      await quiet(app);
      await sleep(300);
    };
    writeFileSync(L + '/1.txt', 'changed\n');
    await again('Skip');
    assert.equal(read('1.txt'), 'one\n');
    await again('Keep both');
    assert.equal(read('1 (1).txt'), 'changed\n');
    assert.equal(read('1.txt'), 'one\n');
    await again('Replace');
    assert.equal(read('1.txt'), 'changed\n');
  });
  feature(A, 'one answer for many files', async ({ app }) => {
    sh(`cd ${L}; mkdir many; for i in 1 2 3 4 5; do echo new > many/$i; done`);
    remote(`mkdir ${R}/many; for i in 1 2 3 4 5; do echo old > ${R}/many/$i; done`);
    await refresh(app);
    await app.pick(0, 'many');
    await toRight(app);
    await app.sees('already exists');
    await app.fill('Do the same for the rest', true);
    await app.click('Replace');
    await quiet(app);
    assert.equal(remote(`cat ${R}/many/*`), 'new\n'.repeat(5));
  });
  feature(A, 'undo brings back what was replaced', async ({ app }) => {
    await app.click('Undo');
    await until(() => app.js(`return top().querySelectorAll('.set').length > 1`), 'the history');
    await app.js(`top().querySelector('.set button.head').click()`);
    await until(() => app.js(`return top().querySelectorAll('.item.ok').length === 5`), 'the check of five files');
    await app.js(`[...top().querySelectorAll('.set button')].find(b => b.textContent.trim() === 'Undo').click()`);
    await app.sees('go back to how they were');
    await app.click('Undo');
    await until(() => remote(`cat ${R}/many/*`) === 'old\n'.repeat(5), 'the old files');
    await app.press('Escape');
  });
  feature(A, 'new folder, new file, rename; names that exist are refused', async ({ app }) => {
    await refresh(app);
    await app.menu(1, null, 'New folder');
    await app.fill('Name of the new folder', 'mới');
    await app.click('Continue');
    await until(() => remote(`test -d ${R}/mới && echo y`) === 'y\n', 'the folder');
    await app.menu(1, null, 'New file');
    await app.fill('Name of the new file', '1.txt');
    await app.click('Continue');
    await app.sees('already exists');
    assert.equal(read('1.txt'), 'changed\n');
    await app.menu(1, null, 'New file');
    await app.fill('Name of the new file', 'rỗng.txt');
    await app.click('Continue');
    await until(() => read('rỗng.txt') === '', 'the file');
    await sleep(400);
    await app.pick(1, 'rỗng.txt');
    await app.press('F2');
    await app.fill('New name', 'tên mới.txt');
    await app.click('Continue');
    await until(() => read('tên mới.txt') === '' && read('rỗng.txt') === null, 'the new name');
  });
  feature(A, 'permissions, also for everything inside', async ({ app }) => {
    await sleep(400);
    await app.menu(1, 'thư mục', 'Permissions');
    await app.fill('As a number', '750');
    await app.fill('Apply to', 'Everything inside too');
    await app.click('Apply');
    await until(() => remote(`stat -c %a '${R}/thư mục/con/x' '${R}/thư mục'`) === '750\n750\n', 'the permissions');
  });
  feature(A, 'edit in the built-in editor and save', async ({ app }) => {
    await app.menu(1, '1.txt', 'View or edit');
    await app.until(() => app.js(`return !!document.querySelector('dialog .cm-content')`), 'the editor');
    await app.js(`document.querySelector('dialog .cm-content').focus()`);
    await app.press('Ctrl', 'a');
    await app.type('edited');
    await app.press('Ctrl', 's');
    await until(() => read('1.txt') === 'edited', 'the saved text');
    await app.press('Escape');
    if (await app.js(`return !!document.querySelector('dialog[open]')`)) await app.click('Close');
  });
  feature(A, 'earlier versions of a file: compare and save', async ({ app }) => {
    await sleep(300);
    await app.menu(1, '1.txt', 'Earlier versions');
    await app.sees('Earlier versions of 1.txt');
    await app.js(`top().querySelector('.set button.head').click()`);
    await app.click('Compare the old version');
    await until(
      () =>
        app.js(
          `return [...document.querySelectorAll('dialog .cm-content')].map(c => c.textContent).join('|') === 'changed|edited'`
        ),
      'both versions'
    );
    await app.press('Escape');
    await app.files(L + '/old-version.txt');
    await app.click('Save the old version');
    await until(() => here('old-version.txt') === 'changed\n', 'the old version');
    for (let i = 0; i < 2; i++) await app.press('Escape');
  });
  feature(A, 'delete a folder on the server and bring it back', async ({ app }) => {
    await app.pick(1, 'thư mục');
    await app.press('Delete');
    await app.sees('You can bring them back');
    await app.click('Delete');
    await until(() => remote(`test -e '${R}/thư mục' || echo gone`) === 'gone\n', 'the folder to go');
    await sleep(500);
    await app.press('Ctrl', 'z');
    await app.until(() => app.js(`return !!top().querySelector('.set')`), 'the history');
    await app.js(`[...top().querySelectorAll('.set button')].find(b => b.textContent.trim() === 'Undo').click()`);
    await app.sees('go back to how they were');
    await app.click('Undo');
    await until(
      () => read('thư mục/tiếng Việt.txt') === 'hai\n' && read('thư mục/con/x') === 'deep\n',
      'the folder to come back',
      15000
    );
    await app.press('Escape');
  });
  feature(A, 'drag files to the other side', async ({ app }) => {
    writeFileSync(L + '/drag.txt', 'dragged\n');
    await refresh(app);
    const b = await app.box(`return pane(1).querySelector('.rows')`);
    await app.drag(await app.grip(0, 'drag.txt'), [b[0] + b[2] / 2, b[1] + b[3] - 15]);
    await until(() => read('drag.txt') === 'dragged\n', 'the dragged file');
  });
  feature(A, 'drag files back from the other side', async ({ app }) => {
    remote(`echo back > ${R}/back.txt`);
    await refresh(app);
    const b = await app.box(`return pane(0).querySelector('.rows')`);
    await app.drag(await app.grip(1, 'back.txt'), [b[0] + b[2] / 2, b[1] + b[3] - 15]);
    await until(() => here('back.txt') === 'back\n', 'the dragged file');
  });
  feature(A, 'a square drawn with the mouse selects files', async ({ app }) => {
    sh(`mkdir -p ${L}/square/dir; cd ${L}/square; for i in $(seq 10 99); do echo $i > f$i.txt; done`);
    await app.go(0, L + '/square');
    const on = () => app.js(`return [...pane(0).querySelectorAll('.f.on .name b')].map(b => b.textContent)`);
    const note = () => app.js(`return pane(0).querySelector('.note').innerText`);
    // The empty part of a row, next to the size
    const spot = async name => {
      const b = await app.box(
        `return [...pane(0).querySelectorAll('.f')].find(f => f.querySelector('b').textContent === arguments[0])`,
        name
      );
      return [b[0] + b[2] - 30, b[1] + b[3] / 2];
    };
    const [a, b] = [await spot('dir'), await spot('f12.txt')];
    await app.mouse(App.to(...a), App.down(), App.to(a[0] - 40, a[1] + 20), App.to(b[0] - 150, b[1]));
    assert.deepEqual(await on(), ['dir', 'f10.txt', 'f11.txt', 'f12.txt']);
    assert(await app.js(`return !!document.querySelector('.band') && !document.querySelector('.ghost')`), 'a square');
    await app.shot(`${ctx.out}/square-files.png`);
    // Back a little: what is no longer covered is let go
    const c = await spot('f10.txt');
    await app.mouse(App.to(c[0] - 150, c[1]), App.up());
    assert.deepEqual(await on(), ['dir', 'f10.txt'], 'the click at the end changes nothing');
    assert(await app.js(`return !document.querySelector('.band')`), 'the square is gone');
    assert(existsSync(`${L}/square/f10.txt`), 'nothing moved into the folder');
    // What is selected moves from anywhere in its rows, as in Explorer
    await app.mouse(App.to(...c), App.down(), App.to(c[0] - 20, c[1] + 5), App.to(c[0] - 40, c[1] + 5));
    const held = await app.js(
      `return [document.querySelector('.ghost')?.innerText.trim(), !!document.querySelector('.band')]`
    );
    await app.mouse(App.up());
    assert.deepEqual(held, ['2 items', false], 'both files are dragged');
    await app.pick(0, 'f11.txt');
    assert.deepEqual(await on(), ['f11.txt'], 'the next click selects again');
    // Past the end of the panel the list goes on by itself
    const r = await app.box(`return pane(0).querySelector('.rows')`);
    await app.mouse(App.to(...a), App.down(), App.to(a[0] - 40, a[1] + 20), App.to(a[0] - 60, r[1] + r[3] + 25));
    await until(async () => (await note()).startsWith('91 '), 'the whole list to be selected');
    await app.mouse(App.up());
    assert((await note()).startsWith('91 '));
    await app.go(0, L);
  });
  feature(A, 'pause and continue a large upload', async ({ app }) => {
    sh(`head -c 40000000 /dev/urandom > ${L}/huge.bin`);
    await refresh(app);
    await app.js(
      `const s = document.querySelectorAll('.queue select')[1]; s.selectedIndex = [...s.options].findIndex(o => /^10(\\.0)? MB/.test(o.text)); s.dispatchEvent(new Event('change', { bubbles: true }))`
    );
    await app.pick(0, 'huge.bin');
    await toRight(app);
    await sleep(1500);
    await app.click('Pause');
    await sleep(700);
    const size = () => Number(remote(`stat -c %s ${R}/huge.bin`));
    const a = size();
    await sleep(700);
    assert(a > 1e6 && a < 39e6 && size() === a, `paused at ${a}`);
    await app.js(
      `const s = document.querySelectorAll('.queue select')[1]; s.selectedIndex = 0; s.dispatchEvent(new Event('change', { bubbles: true }))`
    );
    await app.click('Continue');
    await quiet(app);
    assert.equal(sh(`sha256sum < ${L}/huge.bin`), remote(`sha256sum < ${R}/huge.bin`));
    await app.click('Clear finished');
    await until(() => app.js(`return !document.querySelector('.queue .row')`), 'an empty list');
  });
  feature(A, 'sort, filter, hidden files, search in folders, copy the path', async ({ app }) => {
    remote(`echo h > ${R}/.hidden`);
    await refresh(app);
    const hides = !(await app.names(1)).includes('.hidden');
    assert(!hides || A !== 'SFTP');
    if (!hides) {
      await app.click('Hidden files');
      assert(!(await app.names(1)).includes('.hidden'));
      await app.click('Hidden files');
    }
    await app.js(`button('Size', pane(1)).click()`); // the largest first
    await sleep(200);
    const files = (await app.names(1)).filter(n => n.endsWith('.bin'));
    assert.deepEqual(files, ['huge.bin', 'big.bin']);
    await app.js(`button('Name', pane(1)).click()`);
    await app.js(`button('Filter this folder', pane(1)).click()`);
    await app.fill('Filter this folder', 'big');
    await until(async () => (await app.names(1)).join() === 'big.bin', 'the filter');
    await app.press('Escape');
    await app.menu(1, null, 'Search in this folder');
    await app.fill('Part of the name', '*Việt*');
    await app.js(`top().querySelector('form').requestSubmit()`);
    await app.sees('thư mục/tiếng Việt.txt');
    await app.click('Close');
    await app.menu(1, 'big.bin', 'Copy path');
    await until(() => clipboard.read() === `${R}/big.bin`, 'the path');
  });
  feature(A, 'show differences, browse both together', async ({ app }) => {
    await app.click('Show differences');
    await until(
      () =>
        app.js(
          `return [...pane(0).querySelectorAll('.f')].some(f => f.className.replace(/svelte-\\w+|\\b(f|on|cur|faint)\\b/g, '').trim())`
        ),
      'marks'
    );
    await app.click('Show differences');
    await app.click('Browse both together');
    await app.at(...(await app.file(0, 'thư mục')), 0, 2);
    await until(
      async () => (await app.names(1)).includes('tiếng Việt.txt') && (await app.names(0)).includes('tiếng Việt.txt'),
      'the same folder on both sides'
    );
    await app.click('Browse both together');
    await app.go(0, L);
    await app.go(1, R);
  });
  feature(A, 'compare two text files and take over a change', async ({ app }) => {
    sh(`printf 'a\\nb\\n' > ${L}/cmp.txt`);
    remote(`printf 'a\\nc\\n' > ${R}/cmp.txt`);
    await refresh(app);
    await app.pick(0, 'cmp.txt');
    await app.pick(1, 'cmp.txt');
    await app.click('Compare files');
    await app.until(() => app.js(`return document.querySelectorAll('dialog .cm-content').length === 2`), 'two texts');
    await app.until(
      () => app.js(`return !!document.querySelector('dialog .cm-merge-revert button')`),
      'the change',
      15000
    );
    await app.js(
      `[...document.querySelectorAll('dialog .cm-merge-revert button')][0].dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0 }))`
    );
    await app.js(
      `[...top().querySelectorAll('button')].filter(b => /^Save/.test(b.textContent.trim()) && !b.disabled).forEach(b => b.click())`
    );
    await until(() => read('cmp.txt') === here('cmp.txt'), 'equal files');
    await app.sees('Saved.');
    await sleep(300);
    await app.press('Escape');
    if (await app.js(`return !!document.querySelector('dialog[open]')`)) await app.click('Close');
  });
  feature(A, 'synchronize folders, also deleting what is extra', async ({ app }) => {
    sh(`mkdir -p ${L}/sync; echo a > ${L}/sync/renamed; echo s > ${L}/sync/same`);
    remote(`mkdir -p ${R}/sync; echo a > ${R}/sync/old-name; echo s > ${R}/sync/same`);
    await app.go(0, L + '/sync');
    await app.go(1, R + '/sync');
    await app.click('Synchronize');
    await app.fill('Also delete', true);
    await app.click('Compare');
    await app.sees('old-name');
    await app.js(`[...top().querySelectorAll('button.main')].at(-1).click()`);
    await app.click('Delete');
    await until(() => remote(`ls ${R}/sync`) === 'renamed\nsame\n', 'both folders to be equal');
  });
  feature(A, 'synchronizing keeps what changed while it was copying', async ({ app }) => {
    sh(`mkdir -p ${L}/late; head -c 40000000 /dev/urandom > ${L}/late/new`);
    remote(`mkdir -p ${R}/late; cd ${R}/late; echo 1 > back; echo 2 > edited; echo 3 > old`);
    await app.go(0, L + '/late');
    await app.go(1, R + '/late');
    const limit = on =>
      app.js(
        `const s = document.querySelectorAll('.queue select')[1]; s.selectedIndex = arguments[0] ? [...s.options].findIndex(o => /^10(\\.0)? MB/.test(o.text)) : 0; s.dispatchEvent(new Event('change', { bubbles: true }))`,
        on
      );
    await limit(true);
    try {
      await app.click('Synchronize');
      await app.fill('Also delete', true);
      await app.click('Compare');
      await app.sees('edited');
      await app.js(`[...top().querySelectorAll('button.main')].at(-1).click()`);
      await app.click('Delete');
      await sleep(1000);
      await app.click('Pause');
      // Still copying. One file is now at the source too, and one is not what the person agreed to delete
      sh(`echo 1 > ${L}/late/back`);
      remote(`echo longer > ${R}/late/edited`);
    } finally {
      await limit(false);
      if (await app.js(`return !!button('Continue', document)`)) await app.click('Continue');
    }
    await until(() => !remote(`ls ${R}/late`).split('\n').includes('old'), 'the old file to be deleted', 30000);
    assert.equal(remote(`ls ${R}/late`), 'back\nedited\nnew\n');
    await app.sees('Some items were not deleted');
    await app.click('Close');
    await app.go(0, L + '/sync');
    await app.go(1, R + '/sync');
  });
  feature(A, 'synchronizing deletes nothing when it cannot compare again', async ({ app }) => {
    sh(`mkdir -p ${L}/away`);
    remote(`mkdir -p ${R}/away; echo 1 > ${R}/away/old`);
    await app.go(0, L + '/away');
    await app.go(1, R + '/away');
    await app.click('Synchronize');
    await app.fill('Also delete', true);
    await app.click('Compare');
    await app.sees('1 to delete');
    sh(`rmdir ${L}/away`);
    await app.js(`[...top().querySelectorAll('button.main')].at(-1).click()`);
    await app.click('Delete');
    await app.sees('Nothing was deleted');
    await app.click('Close');
    assert.equal(remote(`ls ${R}/away`), 'old\n');
    await app.go(0, L + '/sync');
    await app.go(1, R + '/sync');
    remote(`rm -r ${R}/late ${R}/away`); // the next tests look for files that must be in sight
    sh(`rm -r ${L}/late`);
  });
  feature(A, 'auto upload: saving here puts it on the server', async ({ app }) => {
    await app.click('Auto upload');
    await sleep(400);
    if (await app.js(`return !!document.querySelector('dialog[open]')`))
      await app.js(`top().querySelector('button.main').click()`);
    await app.sees('Auto upload: ');
    sh(`mkdir -p ${L}/sync/in; echo auto > ${L}/sync/in/new.txt`);
    await until(() => read('sync/in/new.txt') === 'auto\n', 'the new file', 15000);
    await app.click('Auto upload');
    await sleep(300);
    if (await app.js(`return !!document.querySelector('dialog[open]')`))
      await app.js(`top().querySelector('button.main').click()`);
  });
  feature(A, 'edit in another program, uploaded on every save', async ({ app }) => {
    writeFileSync('/tmp/e2e-editor.sh', `#!/bin/bash\necho "$1" > /tmp/e2e-edited\n`);
    chmodSync('/tmp/e2e-editor.sh', 0o755);
    sh('rm -f /tmp/e2e-edited');
    await app.click('Settings');
    await app.fill('Editor for files', '/tmp/e2e-editor.sh');
    await app.click('Done');
    await app.go(1, R);
    await app.pick(1, 'drag.txt');
    await app.press('F4');
    const f = await until(() => sh('cat /tmp/e2e-edited').trim(), 'the program to start');
    assert.equal(readFileSync(f, 'utf8'), 'dragged\n');
    await sleep(1200);
    writeFileSync(f, 'from outside\n');
    await until(() => read('drag.txt') === 'from outside\n', 'the upload', 15000);
    await app.click('Settings');
    await app.fill('Editor for files', '');
    await app.click('Done');
  });
  feature(A, 'open with a chosen program, uploaded on every save', async ({ app }) => {
    writeFileSync('/tmp/e2e with.sh', `#!/bin/bash\necho "$1" > /tmp/e2e-with\n`);
    chmodSync('/tmp/e2e with.sh', 0o755);
    sh('rm -f /tmp/e2e-with');
    const started = () => until(() => sh('cat /tmp/e2e-with').trim(), 'the program to start');
    await app.go(1, R);
    await app.menu(1, 'drag.txt', 'Open with...');
    await sleep(500);
    assert(!existsSync('/tmp/e2e-with'), 'no program chosen, nothing opens');
    await app.files('/tmp/e2e with.sh');
    await app.menu(1, 'drag.txt', 'Open with...');
    const f = await started();
    await sleep(1200);
    writeFileSync(f, 'chosen program\n');
    await until(() => read('drag.txt') === 'chosen program\n', 'the upload', 15000);
    // Opened again it is the same copy, with what is on the server now. Two copies would replace each other
    await sleep(1500);
    remote(`echo by someone else > '${R}/drag.txt'`);
    sh('rm /tmp/e2e-with');
    await app.files('/tmp/e2e with.sh');
    await app.menu(1, 'drag.txt', 'Open with...');
    assert.equal(await started(), f);
    assert.equal(readFileSync(f, 'utf8'), 'by someone else\n');
    await sleep(2500);
    assert.equal(read('drag.txt'), 'by someone else\n', 'opening uploads nothing');
    // A file of this computer opens itself, not a copy
    sh(`rm /tmp/e2e-with; echo here > '${L}/0 with.txt'`);
    await app.go(0, L);
    await app.files('/tmp/e2e with.sh');
    await app.menu(0, '0 with.txt', 'Open with...');
    assert.equal(await started(), `${L}/0 with.txt`);
  });
  feature(A, 'recent folders', async ({ app }) => {
    await app.js(`button('Recent folders', pane(1)).click()`);
    await until(
      () => app.js(`return [...pane(1).querySelectorAll('.past')].some(p => p.textContent.includes('/sync'))`),
      'the folder of before'
    );
    await app.press('Escape');
  });
};

export default (feature, ctx) => {
  steps(
    feature,
    ctx,
    'SFTP',
    async app => {
      await session(
        app,
        { kind: 'SFTP', name: 'files', port: 2299, user: 'tester', password: 'test123' },
        'Save and connect'
      );
      await sleep(600);
      if (await app.has('SHA256:')) await app.click('Trust and connect');
      await online(app, 'files');
    },
    'e2e/sftp'
  );
  feature('SFTP', 'bookmarks', async ({ app }) => {
    await app.click('Bookmarks');
    await app.click('Bookmark these two folders');
    await sleep(300);
    if (await app.js(`return !!document.querySelector('dialog[open]')`)) await app.click('Continue');
    await app.go(1, '/tmp');
    await app.click('Bookmarks');
    await app.js(`document.querySelector('.menu .mark button').click()`);
    await until(async () => (await app.names(1)).includes('drag.txt'), 'the bookmarked folder');
  });
  feature('SFTP', 'two servers side by side, copying directly between them', async ({ app }) => {
    remote('rm -rf ~/e2e/two; mkdir ~/e2e/two; echo direct > ~/e2e/two/d.txt; mkdir ~/e2e/two/to');
    await session(
      app,
      { kind: 'SFTP', name: 'other', port: 2298, user: 'tester', password: 'test123' },
      'Save and connect'
    );
    await until(() => app.has('SHA256:'), 'the question about the new server', 20000);
    await app.click('Trust and connect');
    await online(app, 'other');
    await app.js(
      `const s = [...document.querySelectorAll('select[aria-label="Left side"]')].filter(seen)[0]; s.selectedIndex = [...s.options].findIndex(o => o.text === 'files'); s.dispatchEvent(new Event('change', { bubbles: true }))`
    );
    await sleep(800);
    await app.go(0, '/home/tester/e2e/two');
    await app.go(1, '/home/tester/e2e/two/to');
    await app.pick(0, 'd.txt');
    await app.click('Copy to the right');
    await until(() => remote('cat ~/e2e/two/to/d.txt') === 'direct\n', 'the copy');
    // Both sessions show the same computer: copying onto itself must not empty the file
    await app.go(1, '/home/tester/e2e/two');
    await app.pick(0, 'd.txt');
    await app.click('Copy to the right');
    await app.click('Replace');
    await sleep(1500);
    assert.equal(remote('cat ~/e2e/two/d.txt'), 'direct\n');
    await closeAll(app);
  });
};
