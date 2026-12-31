import assert from 'node:assert/strict';
import { execFileSync, execSync } from 'node:child_process';
import { sleep } from '../app.mjs';
export { assert, sleep };
export const sh = cmd => execSync(cmd, { encoding: 'utf8', shell: '/bin/bash', stdio: ['ignore', 'pipe', 'pipe'] });
/** Runs something as the user of the test server. */
export const remote = cmd =>
  execFileSync('su', ['tester', '-c', cmd], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
export const until = async (f, what, ms = 10000) => {
  const end = Date.now() + ms;
  for (;;) {
    let v;
    try {
      v = await f();
    } catch {}
    if (v) return v;
    if (Date.now() > end) throw new Error(`waited for ${what}`);
    await sleep(150);
  }
};
/** Fills in the session form. */
export async function session(
  app,
  { kind = 'SSH', name, host = '127.0.0.1', port, user, password, more = {} },
  save = 'Save'
) {
  await app.click('New session');
  await app.click(kind);
  if (host !== null) await app.fill('Host or IP', host);
  if (port) await app.fill('Port', String(port));
  await app.fill('Name', name);
  if (user) await app.fill('User name', user);
  if (password) await app.fill('Password', password);
  if (Object.keys(more).length) {
    if (!(await app.js(`return top().querySelector('details')?.open`))) await app.click('More options');
    for (const [k, v] of Object.entries(more)) await app.fill(k, v);
  }
  await app.click(save);
}
/** A row of the session tree, scrolled into view: the list gets longer than the window. */
export const node = name =>
  `return (n => (n?.scrollIntoView({ block: 'nearest' }), n))([...document.querySelectorAll('.tree [data-node]')].find(n => n.querySelector('.name').textContent === ${JSON.stringify(name)}))`;
/** The name of a session, which moves it when dragged. */
export const grip = name => node(name) + `?.querySelector('.name')`;
export async function nodeMenu(app, name, item) {
  await app.at(...(await app.middle(node(name))), 2);
  await app.click(item);
}
export async function open(app, name) {
  await app.at(...(await app.middle(node(name))), 0, 2);
}
export const tabs = app => app.js(`return [...document.querySelectorAll('.tab span')].map(x => x.textContent)`);
export async function tabMenu(app, name, item) {
  await app.at(
    ...(await app.middle(
      `return [...document.querySelectorAll('.tab')].find(x => x.querySelector('span').textContent === arguments[0])`,
      name
    )),
    2
  );
  if (item) await app.click(item);
}
export async function closeAll(app) {
  for (let i = 0; i < 3; i++) await app.press('Escape');
  if (!(await tabs(app)).length) return;
  await app.click('All tabs');
  await app.click('Close all tabs');
  if (await app.js(`return !!document.querySelector('dialog[open]')`)) await app.click('Close');
  await until(async () => !(await tabs(app)).length, 'all tabs to close');
}
export const online = (app, name) =>
  app.until(
    () =>
      app.js(
        `return [...document.querySelectorAll('.tab')].some(x => x.querySelector('span').textContent === arguments[0] && x.querySelector('i.on'))`,
        name
      ),
    `${name} to connect`,
    20000
  );
