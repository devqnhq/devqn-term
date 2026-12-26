import { assert, closeAll, online, session, sleep } from './common.mjs';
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
};
