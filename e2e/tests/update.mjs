// New versions, from a server of our own with a key of our own. Only builds for testing listen to DQT_UPDATE_*.
import { readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { assert, sh, sleep, until } from './common.mjs';

export default (feature, ctx) => {
  const A = 'New versions';
  const dir = ctx.home + '/update';
  const file = dir + '/setup.exe';
  let server, env, asked, offer;

  /** Signs the file for one version, and offers it as `version`. */
  const publish = (version, signedFor = version) => {
    writeFileSync(file, 'the installer '.repeat(5000));
    sh(`npm run -s tauri -- signer sign -f ${dir}/key -p '' --app-version ${signedFor} ${file}`);
    offer = {
      version,
      notes: '- Something better',
      platforms: {
        'linux-x86_64': {
          signature: readFileSync(file + '.sig', 'utf8').trim(),
          url: `http://127.0.0.1:${server.address().port}/setup.exe`
        }
      }
    };
  };
  const shown = () => ctx.app.js(`return document.querySelector('.news')?.innerText ?? ''`);
  const bar = text => until(async () => (await shown()).includes(text), `"${text}" in the bar`);
  const restart = async () => {
    await ctx.stop();
    asked = 0;
    return (ctx.app = await ctx.start(env));
  };

  feature(A, 'a new version is offered, downloaded and only installed after a question', async () => {
    sh(`mkdir -p ${dir}; npm run -s tauri -- signer generate --ci -f -p '' -w ${dir}/key`);
    server = createServer((q, r) => {
      if (q.url !== '/latest.json') return r.end(readFileSync(file));
      asked++;
      if (!offer) r.statusCode = 503;
      r.end(JSON.stringify(offer ?? {}));
    });
    server.unref();
    await new Promise(done => server.listen(0, '127.0.0.1', done));
    env = {
      DQT_UPDATE_URL: `http://127.0.0.1:${server.address().port}/latest.json`,
      DQT_UPDATE_KEY: readFileSync(dir + '/key.pub', 'utf8').trim()
    };
    publish('99.0.0');
    const app = await restart();
    await bar('Version 99.0.0 is available.');
    const gaps =
      await app.js(`const b = [...document.querySelectorAll('.news button')].map(x => x.getBoundingClientRect());
      return b.slice(1).map((r, i) => r.left - b[i].right)`);
    assert(gaps.length === 2 && gaps.every(g => g < 20), `the buttons are together: ${gaps}`);
    await app.click('What is new');
    await app.sees('Something better');
    await app.click('Close');
    await app.click('Update');
    await app.sees('Install version 99.0.0 now?');
    await app.click('Cancel');
    await bar('Version 99.0.0 is ready to install.');
    await app.click('Later');
    assert.equal(await shown(), '');
  });

  feature(A, 'a changed file is refused', async () => {
    publish('99.0.0');
    writeFileSync(file, 'something else');
    const app = await restart();
    await bar('is available');
    await app.click('Update');
    await app.sees('The update was not installed');
    await app.click('Close');
    await bar('is available');
  });

  feature(A, 'an old version that calls itself new is refused', async () => {
    publish('99.0.0', '1.0.0');
    const app = await restart();
    await bar('is available');
    await app.click('Update');
    await app.sees('The update was not installed');
    await app.click('Close');
  });

  feature(A, 'a failed look for a new version is explained in plain words', async () => {
    offer = null;
    const app = await restart();
    await until(() => asked === 1, 'the question to the server');
    await sleep(500);
    assert.equal(await shown(), '', 'the look at the start stays silent');
    await app.click('Settings');
    await app.click('Look now');
    await app.sees('GitHub did not answer. Check the network, or try again later.');
    await app.click('Close');
    await app.click('Done');
  });

  feature(A, 'the version in use is not offered, and the server is not asked once this is off', async () => {
    publish('0.0.1');
    let app = await restart();
    await until(() => asked === 1, 'the question to the server');
    await sleep(500);
    assert.equal(await shown(), '');
    await app.click('Settings');
    await app.click('Look now');
    await app.sees('You have the latest version.');
    await app.click('Close');
    await app.js(`field('Look for a new version').click()`);
    await app.click('Done');
    await sleep(600);
    app = await restart();
    await sleep(2500);
    assert.equal(asked, 0);
    await app.click('Settings');
    await app.js(`field('Look for a new version').click()`);
    await app.click('Done');
    await sleep(600);
    server.close();
    // The tests after this one use the app as everybody gets it
    await ctx.stop();
    await ctx.start();
  });
};
