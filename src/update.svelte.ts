import { Channel, invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { t } from './i18n.svelte';
import { settings, ui } from './state.svelte';

const page = 'https://github.com/devqnhq/devqn-term/releases/latest';
export const update = $state({
  mode: 'off' as 'off' | 'page' | 'install',
  state: 'none' as 'none' | 'found' | 'loading' | 'ready',
  version: '',
  notes: '',
  percent: 0
});
/** The version the user does not want to hear about until the next start. */
let later = '';

/** Looks for a new version now. Returns whether there is one. */
export async function check() {
  if (update.state === 'loading' || update.state === 'ready') return true;
  const r = await invoke<{ version: string; notes: string } | null>('update_check');
  if (r) Object.assign(update, { state: 'found', ...r });
  return !!r;
}
/** At the start and once a day. Without a network it stays silent. */
export async function watchUpdates() {
  update.mode = await invoke('update_mode');
  if (update.mode === 'off') return;
  const look = async () => {
    if (!settings.updates || update.state !== 'none') return;
    await check().catch(() => {});
    if (update.version === later) update.state = 'none';
  };
  setInterval(look, 24 * 3600 * 1000);
  await look();
}
export function postpone() {
  later = update.version;
  update.state = 'none';
}
/** `busy` tells what would be cut off by the restart. */
export async function getUpdate(busy: () => string[]) {
  if (update.mode === 'page') return openUrl(page);
  if (update.state === 'found') {
    Object.assign(update, { state: 'loading', percent: 0 });
    const progress = new Channel<number>();
    progress.onmessage = p => (update.percent = p);
    try {
      await invoke('update_download', { progress });
      update.state = 'ready';
    } catch (e) {
      update.state = 'found';
      return ui.alert(t('The update was not installed'), String(e));
    }
  }
  const text = [t('The app closes and opens again.'), ...busy()].join('\n');
  if (!(await ui.confirm(t('Install version {0} now?', update.version), text, t('Restart and install')))) return;
  await invoke('update_install').catch(e => ui.alert(t('The update was not installed'), String(e)));
}
