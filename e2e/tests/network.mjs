import { readFileSync, existsSync, writeFileSync } from 'node:fs';
import dgram from 'node:dgram';
import { clipboard } from '../app.mjs';
import { assert, closeAll, online, open, remote, session, sh, sleep, until, node } from './common.mjs';

export default (feature, ctx) => {
  const A = 'Network';
  const saved = () => readFileSync(ctx.home + '/.config/DevQNTerm/sessions.json', 'utf8');
  const get = port => sh(`curl -s --noproxy '*' -m 5 http://127.0.0.1:${port}/ || true`);
  feature(A, 'tunnel to a service behind the server, without opening the session', async ({ app }) => {
    await session(app, { name: 'gate', port: 2299, user: 'tester', password: 'test123' });
    await app.click('Tunnels');
    if (await app.js(`return !!button('New tunnel')`)) await app.click('New tunnel');
    await app.fill('Go through', 'gate');
    await app.fill('Port to open here', '15001');
    await app.fill('Address of the service', '127.0.0.1');
    await app.fill('Port of the service', '18080');
    await app.fill('Name', 'thử');
    await app.click('Save and start');
    await sleep(600);
    if (await app.has('SHA256:')) await app.click('Trust and connect');
    await until(() => get(15001) === 'from-the-service', 'the service through the tunnel', 15000);
  });
  feature(A, 'a tunnel comes back after the connection drops, stops and can be edited', async ({ app }) => {
    sh('pkill -u tester sshd || true');
    await until(() => get(15001) === 'from-the-service', 'the tunnel to come back', 30000);
    await app.click('Copy 127.0.0.1:15001');
    await until(() => clipboard.read().includes('15001'), 'the address in the clipboard');
    await app.click('Stop');
    await until(() => get(15001) === '', 'the tunnel to stop');
    await app.click('Edit');
    await app.fill('Port to open here', '15002');
    await app.click('Save and start');
    await until(() => get(15002) === 'from-the-service', 'the new port', 15000);
    await app.click('Stop');
  });
  feature(A, 'SOCKS5 proxy and a port opened on the server', async ({ app }) => {
    await app.click('New tunnel');
    await app.js(`top().querySelectorAll('.kinds button')[2].click()`);
    await app.fill('Go through', 'gate');
    await app.fill('Port to open', '15003');
    await app.click('Save and start');
    await until(
      () =>
        sh(`curl -s --noproxy '' -m 5 --socks5-hostname 127.0.0.1:15003 http://127.0.0.1:18080/ || true`) ===
        'from-the-service',
      'SOCKS',
      15000
    );
    await app.click('New tunnel');
    await app.js(`top().querySelectorAll('.kinds button')[1].click()`);
    await app.fill('Go through', 'gate');
    await app.fill('Port to open there', '15004');
    await app.fill('Address of the service', '127.0.0.1');
    await app.fill('Port of the service', '18080');
    await app.click('Save and start');
    await until(() => get(15004) === 'from-the-service', 'the port on the server', 15000);
    for (let i = 0; i < 4; i++) if (await app.js(`const b = button('Stop'); b?.click(); return !!b`)) await sleep(400);
    await app.press('Escape');
  });
  feature(A, 'a server behind a jump host', async ({ app }) => {
    await session(
      app,
      { name: 'inner', port: 2298, user: 'tester', password: 'test123', more: { 'Connect through': 'gate' } },
      'Save and connect'
    );
    await sleep(1500);
    for (let i = 0; i < 2; i++)
      if (await app.has('SHA256:')) {
        await app.click('Trust and connect');
        await sleep(800);
      }
    await online(app, 'inner');
    await app.run('clear; echo ${SSH_CONNECTION##* }');
    await app.shows(/^2298$/);
    await closeAll(app);
  });
  feature(
    A,
    'the same address behind another jump host is another server, a changed key still warns',
    async ({ app }) => {
      const file = ctx.home + '/.config/DevQNTerm/trusted.json';
      const before = readFileSync(file, 'utf8');
      const plain = 'ssh 127.0.0.1:2298',
        behind = plain + ' via 127.0.0.1:2299';
      // As if this address had been met before in another network
      const { [behind]: _, ...others } = JSON.parse(before);
      writeFileSync(file, JSON.stringify({ ...others, [plain]: 'another key' }));
      await open(app, 'inner');
      await app.sees('SHA256:');
      assert(!(await app.has('has changed')), 'a false warning');
      await app.click('Trust and connect');
      await online(app, 'inner');
      await closeAll(app);
      assert.equal(JSON.parse(readFileSync(file, 'utf8'))[plain], 'another key');
      writeFileSync(file, JSON.stringify({ ...JSON.parse(before), [behind]: 'another key' }));
      await open(app, 'inner');
      await app.sees('has changed');
      await app.click('Cancel');
      await closeAll(app);
      // Trusted by a version that did not write down the jump host: the same key is not asked about again
      const key = JSON.parse(before)[behind] ?? JSON.parse(before)[plain];
      writeFileSync(file, JSON.stringify({ ...others, [plain]: key }));
      await open(app, 'inner');
      await online(app, 'inner');
      await closeAll(app);
      assert.equal(JSON.parse(readFileSync(file, 'utf8'))[behind], key);
    }
  );
  feature(A, 'one command on many servers', async ({ app }) => {
    await app.click('Run a command on many servers');
    await app.fill('Command', 'echo n-$((6*7)); test "$SSH_CONNECTION" != "${SSH_CONNECTION%2298}" && exit 3');
    await app.js(
      `for (const l of top().querySelectorAll('.host label')) { const i = l.querySelector('input'); if (/gate|inner/.test(l.textContent) !== i.checked) i.click() }`
    );
    await app.click('Run');
    await app.sees('n-42', 20000);
    await app.sees('exit code 3', 20000);
    await app.press('Escape');
  });
  feature(A, 'port scan, DNS and ping', async ({ app }) => {
    await app.click('Tools');
    await app.fill('Host or IP', '127.0.0.1');
    await app.fill('Ports to check', '2298-2299,1');
    await app.click('Scan ports');
    await until(
      () => app.js(`return /2298[^]*2299/.test(top().querySelector('pre')?.textContent ?? '')`),
      'the open ports'
    );
    await app.fill('Host or IP', 'localhost');
    await app.click('Look up DNS');
    await until(
      () => app.js(`return /127\\.0\\.0\\.1|::1/.test(top().querySelector('pre')?.textContent ?? '')`),
      'the address'
    );
    await app.click('Ping');
    await app.shows(/bytes from|ttl=/i, 0, 10000);
    await closeAll(app);
  });
  feature(A, 'Wake-on-LAN sends the right packet', async ({ app }) => {
    const s = dgram.createSocket({ type: 'udp4', reuseAddr: true });
    const got = new Promise(r => s.on('message', r));
    await new Promise(r => s.bind(9, '0.0.0.0', r));
    await app.click('Tools');
    await app.click('Wake on LAN');
    await app.fill('MAC address', '00:11:22:33:44:55');
    await app.click('Wake up');
    await app.sees('Signal sent');
    const m = await Promise.race([got, sleep(3000)]);
    s.close();
    assert(m, 'no packet arrived');
    assert.equal(m.subarray(0, 12).toString('hex'), 'ffffffffffff001122334455');
    assert.equal(m.length, 102);
    await app.press('Escape');
  });
  feature(A, 'create a key, install it on the server and sign in with it', async ({ app }) => {
    await open(app, 'gate');
    await online(app, 'gate');
    await app.click('Tools');
    await app.click('SSH key');
    await app.files(ctx.home + '/id_new');
    await app.click('Create an Ed25519 key');
    await until(() => existsSync(ctx.home + '/id_new.pub'), 'the key');
    assert.equal(sh(`stat -c %a ${ctx.home}/id_new`).trim(), '600');
    await app.click('Install on gate');
    await app.click('Use this key');
    await until(() => remote('cat ~/.ssh/authorized_keys').includes('ssh-ed25519'), 'the key on the server');
    await app.press('Escape');
    await closeAll(app);
    await until(() => saved().includes('id_new'), 'the key in the session');
    await app.invoke('delete_password', { id: JSON.parse(saved()).Sessions.find(s => s.Name === 'gate').Id });
    await open(app, 'gate');
    await online(app, 'gate');
    await closeAll(app);
  });
  feature(A, 'share a folder over HTTP, FTP and TFTP', async ({ app }) => {
    sh(`mkdir -p ${ctx.home}/share; echo shared-text > "${ctx.home}/share/a.txt"; echo x > /tmp/e2e-up.txt`);
    await app.click('Tools');
    await app.click('File servers');
    for (const [kind, port] of [
      ['HTTP', 18000],
      ['FTP', 12121],
      ['TFTP', 16969]
    ]) {
      await app.fill('Kind', kind);
      await app.fill('Port', String(port));
      await app.fill('Folder to share', ctx.home + '/share');
      if (kind !== 'HTTP') await app.fill('Allow uploads', kind === 'FTP');
      if (kind === 'FTP') await app.fill('Password', 'x');
      await app.click('Start');
      await sleep(400);
      assert.equal(await app.js(`return top().querySelector('.bad')?.textContent ?? ''`), '');
    }
    assert(get(18000).includes('a.txt'));
    assert.equal(sh(`curl -s --noproxy '*' http://127.0.0.1:18000/a.txt`), 'shared-text\n');
    assert.notEqual(
      sh(`curl -s -o /dev/null -w '%{http_code}' --noproxy '*' --path-as-is http://127.0.0.1:18000/../fz.xml`),
      '200'
    );
    assert.equal(sh(`curl -s --noproxy '*' ftp://x:x@127.0.0.1:12121/a.txt`), 'shared-text\n');
    sh(`curl -s --noproxy '*' -T /tmp/e2e-up.txt ftp://x:x@127.0.0.1:12121/up.txt`);
    assert.equal(readFileSync(ctx.home + '/share/up.txt', 'utf8'), 'x\n');
    sh(`cd /tmp && rm -f a.txt && tftp 127.0.0.1 16969 -c get a.txt`);
    assert.equal(readFileSync('/tmp/a.txt', 'utf8'), 'shared-text\n');
    for (let i = 0; i < 3; i++) {
      await app.click('Stop');
      await sleep(300);
    }
    assert.equal(get(18000), '');
    await app.press('Escape');
  });
};
