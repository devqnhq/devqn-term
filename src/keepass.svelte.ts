import { invoke } from '@tauri-apps/api/core';
import { settings, ui } from './state.svelte';
import { t } from './i18n.svelte';

/** An entry of the KeePass file. The page never gets its password. */
export interface KeePassItem {
  id: string;
  title: string;
  user: string;
  group: string;
}

export const setupKeePass = () =>
  invoke('keepass_setup', { file: settings.keepass, keyFile: settings.keepassKey }).catch(e =>
    ui.alert(t('Notice'), String(e))
  );

/** All entries. Asks for the password of the file if it is locked. Null if the person gives up. */
export async function keepassItems(): Promise<KeePassItem[] | null> {
  for (let title = t('Enter the password of the KeePass file'); ;) {
    const list = await invoke<KeePassItem[] | null>('keepass_list');
    if (list) return list;
    const r = await ui.push({ title, text: settings.keepass, kind: 'password' });
    if (!r) return null;
    if (!(await invoke<boolean>('keepass_unlock', { password: r.text })))
      title = t('Wrong password or key file, try again');
  }
}
