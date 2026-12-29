import { spawn } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { assert, closeAll, online, open, remote, session, sh, sleep, until } from './common.mjs';
import { steps } from './files.mjs';

export default (feature, ctx) => {
  steps(
    feature,
    ctx,
    'FTP',
    async app => {
      await closeAll(app);
      await session(
        app,
        { kind: 'FTP', name: 'ftp', port: 2121, user: 'tester', password: 'test123' },
        'Save and connect'
      );
      await online(app, 'ftp');
      await app.sees('Not encrypted');
    },
    'e2e/ftp'
  );
  steps(
    feature,
    ctx,
    'FTPS',
    async app => {
      await closeAll(app);
      await session(
        app,
        {
          kind: 'FTP',
          name: 'ftps',
          port: 2121,
          user: 'tester',
          password: 'test123',
          more: { 'Encrypt with TLS': true }
        },
        'Save and connect'
      );
      await sleep(1000);
      if (await app.has('SHA-256')) await app.click('Trust and connect');
      await online(app, 'ftps');
      assert(!(await app.has('Not encrypted')));
    },
    'e2e/ftps'
  );

  const A = 'FTPS behind a jump host';
  const who = 'ftp 127.0.0.1:2121',
    behind = who + ' via 127.0.0.1:2299';
  const file = ctx.home + '/.config/DevQNTerm/trusted.json';
  const trusted = () => JSON.parse(readFileSync(file, 'utf8'));
  const trust = changes => writeFileSync(file, JSON.stringify({ ...trusted(), ...changes }));
  let key;
  feature(A, 'the same address met elsewhere gives no false warning', async ({ app }) => {
    await closeAll(app);
    await session(app, { name: 'ftps door', port: 2299, user: 'tester', password: 'test123' }, 'Save and connect');
    await sleep(1000);
    if (await app.has('SHA256:')) await app.click('Trust and connect');
    await online(app, 'ftps door');
    await closeAll(app);
    trust({ [who]: 'another key', [behind]: undefined });
    await session(
      app,
      {
        kind: 'FTP',
        name: 'far ftps',
        port: 2121,
        user: 'tester',
        password: 'test123',
        more: { 'Encrypt with TLS': true, 'Connect through': 'ftps door' }
      },
      'Save and connect'
    );
    await app.sees('SHA-256');
    assert(!(await app.has('has changed')), 'a false warning');
    await app.click('Trust and connect');
    await online(app, 'far ftps');
    assert(!(await app.has('Not encrypted')));
    key = trusted()[behind];
    assert(key && key !== 'another key' && trusted()[who] === 'another key');
  });
  feature(A, 'files go both ways, and only through the jump host', async ({ app }) => {
    const L = ctx.home + '/work/jump',
      R = '/home/tester/e2e/jump';
    sh(`rm -rf ${L}; mkdir -p ${L}; head -c 30000000 /dev/urandom > ${L}/up.bin`);
    remote(`rm -rf ${R}; mkdir -p ${R}; head -c 30000000 /dev/urandom > ${R}/down.bin`);
    await app.go(0, L);
    await app.go(1, R);
    // Connections to the FTP server, on its port for commands and on those for data. The ones that the jump host opens
    // belong to the user who signed in there, those of the app to root
    const uid = sh('id -u tester').trim();
    const seen = '/tmp/e2e-jump.txt';
    const watch = spawn(
      'bash',
      [
        '-c',
        `while :; do ss -tneH state established '( dport = :2121 or dport >= :30000 and dport <= :30100 )'; done > ${seen}`
      ],
      { stdio: 'ignore' }
    );
    try {
      for (const [side, name, way] of [
        [0, 'up.bin', 'Copy to the right'],
        [1, 'down.bin', 'Copy to the left']
      ]) {
        await app.pick(side, name);
        await app.click(way);
        await until(
          () => sh(`sha256sum < ${L}/${name}`) === remote(`sha256sum < ${R}/${name}`),
          `${name} on the other side`,
          60000
        );
      }
    } finally {
      watch.kill();
    }
    const lines = readFileSync(seen, 'utf8').split('\n').filter(Boolean);
    const [commands, data] = [lines.filter(l => /:2121\s/.test(l)), lines.filter(l => /:30[01]\d\d\s/.test(l))];
    assert(commands.length && data.length, `both kinds of connections were seen: ${lines.slice(0, 3).join('\n')}`);
    const other = lines.filter(l => !l.includes(`uid:${uid} `));
    assert.deepEqual(other.slice(0, 3), [], 'nothing goes around the jump host');
  });
  feature(A, 'a changed certificate warns, the known one does not ask', async ({ app }) => {
    await closeAll(app);
    trust({ [behind]: 'another key' });
    await open(app, 'far ftps');
    await app.sees('has changed');
    await app.click('Cancel');
    await closeAll(app);
    // Trusted by a version that did not write down the jump host
    trust({ [who]: key, [behind]: undefined });
    await open(app, 'far ftps');
    await online(app, 'far ftps');
    assert.equal(trusted()[behind], key);
    await closeAll(app);
  });
};
