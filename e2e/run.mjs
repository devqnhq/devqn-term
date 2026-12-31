// End-to-end tests: every feature, used in the real app against real servers. See e2e/README.md.
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { App } from './app.mjs';

const only = process.argv.slice(2);
export const out = '/tmp/e2e-out',
  home = '/tmp/e2e-home';
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
rmSync(home, { recursive: true, force: true });
mkdirSync(home + '/work', { recursive: true });
const binary = process.env.APP ?? new URL('../src-tauri/target/debug/devqn-term', import.meta.url).pathname;

export const ctx = {
  app: null,
  home,
  out,
  start: async env => (ctx.app = await App.start(binary, home, env)),
  stop: () => ctx.app.stop()
};
const list = [];
/** `area` groups the report. Every test leaves the app without open dialogs. */
export const feature = (area, name, run) => list.push({ area, name, run });

for (const f of ['sessions', 'terminal', 'files', 'ftp', 'network', 'remote', 'keepass', 'update', 'settings']) {
  if (only.length && !only.includes(f)) continue;
  await import(`./tests/${f}.mjs`).then(m => m.default(feature, ctx));
}
const results = [];
await ctx.start();
for (const x of list) {
  const from = Date.now();
  let error = '';
  try {
    await x.run(ctx);
  } catch (e) {
    error = e.message;
    await ctx.app.shot(`${out}/${results.length + 1}.png`).catch(() => {});
  }
  results.push({ ...x, error });
  console.log(
    `${error ? 'FAIL' : 'ok  '} ${String(results.length).padStart(3)} ${x.area}: ${x.name} (${((Date.now() - from) / 1000).toFixed(1)} s)${error ? '\n          ' + error : ''}`
  );
  if (error) {
    // Back to a clean state, so one failure does not cause others
    await ctx.app.js(`document.activeElement?.blur()`).catch(() => {});
    for (let i = 0; i < 4; i++) await ctx.app.press('Escape').catch(() => {});
    await ctx.app
      .js(
        `if (document.querySelector('.view:not(.hide) .xterm')) document.querySelector('.view:not(.hide) .xterm textarea').focus()`
      )
      .catch(() => {});
    await ctx.app.press('Ctrl', 'c').catch(() => {});
  }
}
await ctx.stop();
const bad = results.filter(r => r.error);
writeFileSync(
  `${out}/results.json`,
  JSON.stringify(
    results.map(({ area, name, error }) => ({ area, name, error })),
    null,
    2
  )
);
console.log(`\n${results.length - bad.length} of ${results.length} features work`);
process.exit(bad.length ? 1 : 0);
