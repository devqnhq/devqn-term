<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { emit, listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import AskDialog from './AskDialog.svelte';
  import Screen from './Screen.svelte';
  import Terminal from './Terminal.svelte';
  import { alone, app, asks, byId, early, settings, toasts, ui } from './state.svelte';
  import { setLanguage } from './i18n.svelte';
  import type { Closed, Node, Settings, Tab } from './types';

  // A window with one tab of the main window. That window keeps the tab, the session list and the settings; this one
  // only shows it, and gives it back when it closes.
  const tab = $derived(app.tabs[0] as Tab | undefined);
  let term = $state<ReturnType<typeof Terminal>>();

  $effect(() => {
    if (tab) emit('away-state', { id: alone, state: tab.state, waiting: !!tab.waiting, why: tab.why });
  });

  let leaving = false;
  /** This window has the output and the text. Handing them back before that would mix up the two windows. */
  const settled = new Promise(r => window.addEventListener('settled', r, { once: true }));
  async function leave() {
    if (leaving) return;
    leaving = true;
    // The main window still has everything, and notices that this one is gone
    if (!tab) return getCurrentWindow().destroy();
    await settled;
    const { state, why } = tab,
      waiting = !!tab.waiting;
    if (waiting || state === 'connecting') {
      // Nothing to hand over: the main window connects. Without its tab this one can no longer do the same
      const left = term?.shown();
      app.tabs = [];
      await invoke('close_tab', { tab: alone, keep: true });
      await emit('away-home', { id: alone, state, waiting, why, left });
      return getCurrentWindow().destroy();
    }
    // The main window takes over the output, then this one hands over the text that is on screen
    const handed = new Promise(r => {
      window.addEventListener('handed', r, { once: true });
      setTimeout(r, 60000); // a long scrollback needs many seconds
    });
    await emit('away-home', { id: alone, state, waiting, why });
    await handed;
    await getCurrentWindow().destroy();
  }

  interface Question {
    id: number;
    tab: string;
    kind: 'confirm' | 'danger' | 'text' | 'password' | 'alert';
    title: string;
    text: string;
    save: boolean;
  }
  onMount(() => {
    getCurrentWindow().onCloseRequested(e => {
      e.preventDefault();
      leave();
    });
    listen<string>('away-recall', e => {
      if (e.payload === alone) leave();
    });
    // Edited in the main window. An old address would get the password of the new one
    listen<Node[]>('away-sessions', ({ payload }) => {
      app.sessions = payload;
      const node = tab && byId(tab.node.Id);
      if (node) Object.assign(tab.node, node);
    });
    listen<Question>('ask', async ({ payload: a }) => {
      if (a.tab !== alone) return;
      const reply = await ui.push({ title: a.title, text: a.text, kind: a.kind, save: a.save, tab: a.tab });
      invoke('answer', { id: a.id, reply });
    });
    listen<Closed>('closed', e => {
      if (e.payload.tab === alone) early.closed = e.payload;
    });
    listen<{ tab: Tab; sessions: Node[]; settings: Settings }>('away-take', async ({ payload: p }) => {
      if (p.tab.id !== alone || app.tabs.length || leaving) return;
      Object.assign(settings, p.settings);
      const dark = matchMedia('(prefers-color-scheme: dark)').matches;
      document.documentElement.dataset.theme = settings.theme === 'system' ? (dark ? 'dark' : 'light') : settings.theme;
      app.sessions = p.sessions;
      app.tabs = [p.tab];
      app.active = alone;
      await setLanguage(settings.language);
    }).then(() => emit('away-ready', alone));
  });
</script>

<svelte:window
  oncontextmenu={e => {
    if (!(e.target as HTMLElement).closest('input, textarea')) e.preventDefault();
  }}
/>
<main>
  {#if tab?.node.Kind === 'Rdp'}<Screen tab={app.tabs[0]} active visible />
  {:else if tab}<Terminal bind:this={term} tab={app.tabs[0]} active visible single={false} />{/if}
</main>
{#if toasts.length}<div class="toasts" role="status">
    {#each toasts as x (x.id)}<div class={{ bad: x.bad }}>{x.text}</div>{/each}
  </div>{/if}
{#if asks.length}{#key asks[asks.length - 1]}<AskDialog ask={asks[asks.length - 1]} />{/key}{/if}

<style>
  main {
    height: 100vh;
  }
  .toasts {
    position: fixed;
    right: 18px;
    bottom: 40px;
    z-index: 70;
    display: grid;
    gap: 8px;
    max-width: 420px;
  }
  .toasts div {
    background: var(--raise);
    border: 1px solid var(--line);
    border-left: 3px solid var(--teal);
    border-radius: 7px;
    padding: 9px 14px;
    overflow-wrap: anywhere;
  }
  .toasts .bad {
    border-left-color: var(--red);
  }
</style>
