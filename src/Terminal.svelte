<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { Channel, invoke } from '@tauri-apps/api/core';
  import { emit, listen } from '@tauri-apps/api/event';
  import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { Terminal } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import { SearchAddon } from '@xterm/addon-search';
  import { SerializeAddon } from '@xterm/addon-serialize';
  import { WebLinksAddon } from '@xterm/addon-web-links';
  import { WebglAddon } from '@xterm/addon-webgl';
  import { save as saveFile } from '@tauri-apps/plugin-dialog';
  import FileManager from './FileManager.svelte';
  import Files from './Files.svelte';
  import Icon from './Icon.svelte';
  import Monitor from './Monitor.svelte';
  import {
    address,
    alone,
    app,
    chain,
    drag,
    early,
    saveSettings,
    settings,
    toast,
    type,
    ui,
    withUser
  } from './state.svelte';
  import { t } from './i18n.svelte';
  import { highlighter } from './highlight';
  import { themes } from './themes';
  import type { Closed, Shown, Tab } from './types';

  let { tab, active, visible, single }: { tab: Tab; active: boolean; visible: boolean; single: boolean } = $props();
  // svelte-ignore state_referenced_locally
  const kind = tab.node.Kind;
  const filesOnly = kind === 'Sftp' || kind === 'Ftp';
  let host: HTMLDivElement,
    findBox = $state<HTMLInputElement>();
  let finding = $state(false),
    query = $state(''),
    menu = $state<{ x: number; y: number } | null>(null),
    start = $state(''),
    why = $state(''),
    mounted = $state(false);

  const term = new Terminal({ cursorBlink: true, allowProposedApi: true, macOptionIsMeta: true });
  const fit = new FitAddon(),
    search = new SearchAddon(),
    serial = new SerializeAddon();
  term.loadAddon(fit);
  term.loadAddon(search);
  term.loadAddon(serial);
  term.loadAddon(
    new WebLinksAddon((e, url) => {
      if (e.ctrlKey || e.metaKey) openUrl(url);
    })
  );

  const refit = () => {
    if (host?.clientWidth > 40 && host.clientHeight > 40) fit.fit();
  };
  const canFocus = () => active && !filesOnly && !tab.files && !document.querySelector('dialog[open], .palette');

  $effect(() => {
    term.options.theme = (themes[settings.termTheme] ?? themes.devqn).colors;
    term.options.fontFamily = `${settings.font ? `'${settings.font}', ` : ''}'Cascadia Mono', 'SF Mono', Menlo, Consolas, 'DejaVu Sans Mono', monospace`;
    term.options.fontSize = settings.fontSize;
    term.options.scrollback = settings.scrollback;
    refit();
  });

  // ---- Moving to another window: the session stays connected, only its output goes somewhere else ----
  /** Output that came before the text of the other window. Null if nothing is awaited. */
  let held: Uint8Array[] | null = alone ? [] : null;
  /** The connection ended before that text came, which would replace the message about it. */
  let ended: Closed | undefined;
  /** False in a new window until it has the text of the main one. */
  let whole = !alone;
  /** The last end of the connection while another window had the tab. */
  let missed: Closed | undefined;
  let dropAttach = () => {};
  const write = (b: Uint8Array) => term.write(b, () => invoke('term_ack', { tab: tab.id, n: b.length }));
  /** An empty message is the last one: from now on another window gets the output. */
  const receive = (b: Uint8Array) => (b.length ? write(b) : term.write('', handOver));
  function output() {
    return new Channel<ArrayBuffer>(b => {
      const bytes = new Uint8Array(b);
      if (held) held.push(bytes);
      else receive(bytes);
    });
  }
  const content = (): Shown => ({ text: serial.serialize(), cols: term.cols, rows: term.rows });
  /** What the main window goes on with. Nothing if that window still has more than this one. */
  export const shown = () => (whole ? content() : undefined);
  /** Same size first, so that long lines break where they did. */
  function put(s: Shown, then: () => void) {
    term.reset();
    term.resize(s.cols, s.rows);
    term.write(s.text, then);
  }
  async function handOver() {
    await emit('away-text', { id: tab.id, ...content() });
    window.dispatchEvent(new Event('handed'));
  }
  function release() {
    const list = held ?? [];
    held = null;
    list.forEach(receive);
    refit();
    invoke('term_resize', { tab: tab.id, cols: term.cols, rows: term.rows });
    if (canFocus()) term.focus();
    if (ended) stop(ended.reason, ended.lost);
    ended = undefined;
    tab.moving = false;
    window.dispatchEvent(new Event('settled'));
  }
  async function attach() {
    held = [];
    tab.moving = true;
    ended ??= early.closed;
    let late = 0;
    const off = await listen<Shown & { id: string }>('away-text', ({ payload: p }) => {
      if (p.id !== tab.id) return;
      clearTimeout(late);
      off();
      put(p, () => {
        whole = true;
        release();
      });
    });
    // 200000 lines need many seconds. Nothing comes from a window that crashed
    late = window.setTimeout(
      () => {
        off();
        release();
      },
      tab.crashed ? 0 : 60000
    );
    dropAttach = () => {
      clearTimeout(late);
      off();
    };
    const connected = await invoke<boolean | null>('move_output', { tab: tab.id, out: output() });
    // It ended on the way, when neither window was listening for this one
    if (connected === false && missed && tab.state === 'on') {
      if (held) ended ??= missed;
      else stop(missed.reason, missed.lost);
    }
    if (connected !== null) return;
    // Never connected, so no text will come
    dropAttach();
    if (held) release();
  }
  // svelte-ignore state_referenced_locally
  let was = !!tab.away;
  $effect(() => {
    const away = !!tab.away;
    if (away === was) return;
    was = away;
    if (away) return void (missed = undefined);
    untrack(() => {
      const { left } = tab;
      tab.left = undefined;
      if (tab.state !== 'connecting' && !tab.waiting) return void attach();
      // This window goes on trying, also if the server is still down
      retrying = !!tab.node.Opt.auto;
      if (left)
        put(left, () => {
          refit();
          connect();
        });
      else connect();
    });
  });

  let retry = 0;
  async function connect() {
    clearTimeout(retry);
    tab.waiting = false;
    tab.state = 'connecting';
    why = '';
    const node =
      kind === 'Ssh' || filesOnly
        ? await withUser(tab.node, tab.id, kind === 'Ftp' ? 'anonymous' : 'root')
        : ($state.snapshot(tab.node) as Tab['node']);
    if (!node) return stop(t('Cancelled.'), false);
    if (kind !== 'Shell') term.write(`\x1b[90m${t('Connecting to {0}...', address(node))}\x1b[0m\r\n`);
    const out = output();
    try {
      await invoke('open_terminal', {
        tab: tab.id,
        node,
        via: chain(tab.node),
        stored: tab.stored,
        cols: term.cols,
        rows: term.rows,
        out
      });
      tab.state = 'on';
      invoke('term_resize', { tab: tab.id, cols: term.cols, rows: term.rows });
      if (canFocus()) term.focus();
    } catch (e) {
      // Who has just said no is not asked again every five seconds
      const no = [t('Cancelled.'), t('KeePass is locked.')].some(x => String(e).includes(x));
      stop(String(e), retrying && !no);
    }
  }
  let retrying = false;
  function stop(reason: string, lost: boolean) {
    clearTimeout(retry);
    tab.state = 'off';
    why = reason;
    term.write(`\r\n\x1b[33m${reason.replace(/\n/g, '\r\n')}\x1b[0m\r\n`);
    retrying = lost && tab.node.Opt.auto;
    tab.waiting = retrying;
    if (retrying) {
      term.write(`\x1b[90m${t('Reconnecting in 5 seconds...')}\x1b[0m\r\n`);
      retry = window.setTimeout(connect, 5000);
    } else term.write(`\x1b[90m${t('Press R to reconnect.')}\x1b[0m\r\n`);
    if (canFocus()) term.focus();
  }
  async function paste() {
    if (tab.state !== 'on') return;
    const text = await readText().catch(() => '');
    if (!text) return;
    const lines = text.replace(/[\r\n]+$/, '').split('\n').length;
    if (
      settings.confirmPaste &&
      lines > 1 &&
      !(await ui.confirm(
        t('Paste {0} lines into the terminal?', lines),
        t('The server may run each line right away.'),
        t('Paste')
      ))
    )
      return;
    term.paste(text);
    term.focus();
  }
  const copy = () => {
    const s = term.getSelection();
    if (s) writeText(s);
  };
  /** Copies and drops the selection, so that the next right-click pastes and the next Ctrl+C interrupts. */
  const take = () => {
    copy();
    term.clearSelection();
  };
  /** Everything in the scrollback as plain text. */
  async function saveOutput() {
    const path = await saveFile({ defaultPath: `${tab.node.Name.replace(/[^\p{L}\p{N}._ -]/gu, '_')}.txt` });
    if (!path) return;
    const b = term.buffer.normal,
      out: string[] = [];
    for (let i = 0; i < b.length; i++) {
      const line = b.getLine(i);
      const text = line?.translateToString(true) ?? '';
      if (line?.isWrapped && out.length) out[out.length - 1] += text;
      else out.push(text);
    }
    try {
      await invoke('fs_write', { tab: '', path, content: out.join('\n').trimEnd() + '\n' });
      toast(t('Saved to {0}', path));
    } catch (e) {
      ui.alert(t('Not saved: {0}', path), String(e));
    }
  }
  function find() {
    finding = true;
    setTimeout(() => findBox?.select());
  }
  function openMenu(e: MouseEvent) {
    menu = { x: Math.min(e.clientX, innerWidth - 260), y: Math.max(8, Math.min(e.clientY, innerHeight - 370)) };
  }
  function showFiles(on: boolean) {
    settings.filePanel = on;
    saveSettings();
  }
  function zoom(step: number) {
    settings.fontSize = step ? Math.min(40, Math.max(7, settings.fontSize + step)) : 14;
    saveSettings();
  }

  term.attachCustomKeyEventHandler(e => {
    const hit = (run: () => void) => {
      e.preventDefault();
      if (e.type === 'keydown') run();
      return false;
    };
    const mod = (e.ctrlKey && e.shiftKey) || e.metaKey;
    if (mod && e.code === 'KeyC') return hit(copy);
    // Like Windows Terminal: with a selection it copies, without one it interrupts
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.code === 'KeyC' && term.hasSelection()) return hit(take);
    if ((mod && e.code === 'KeyV') || (e.shiftKey && !e.ctrlKey && e.code === 'Insert')) return hit(paste);
    if (mod && e.code === 'KeyF') return hit(find);
    // The window changes the tab. Doing it here as well skipped one
    if (e.ctrlKey && e.code === 'Tab') return false;
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.code === 'Digit0') return hit(() => zoom(0));
    // Leave the app shortcuts to the window
    return !(mod && ['KeyN', 'KeyP', 'KeyW', 'KeyT', 'KeyB'].includes(e.code)) && e.key !== 'F11';
  });
  term.onData(data => {
    if (tab.state === 'off') {
      if (data === 'r' || data === 'R') connect();
    } else if (tab.state === 'on') type(tab, data);
  });
  term.onResize(s => {
    if (!tab.away && !held) invoke('term_resize', { tab: tab.id, cols: s.cols, rows: s.rows });
  });

  onMount(() => {
    term.open(host);
    refit();
    const observer = new ResizeObserver(refit);
    observer.observe(host);
    const off = listen<Closed>('closed', ({ payload: p }) => {
      if (p.tab !== tab.id) return;
      if (tab.away) missed = p;
      else if (held) ended = p;
      else stop(p.reason, p.lost);
    });
    off.then(() => (mounted = true));
    return () => {
      clearTimeout(retry);
      dropAttach();
      observer.disconnect();
      off.then(f => f());
      term.dispose();
    };
  });
  // Restored tabs connect when first shown
  let started = -1;
  $effect(() => {
    const n = tab.restart;
    if (mounted && visible && started !== n) {
      const take = alone && started < 0;
      started = n;
      if (take) attach();
      else connect();
    }
  });
  $effect(() => {
    if (!settings.highlight || filesOnly) return;
    return highlighter(term, () => settings.termTheme === 'paper');
  });
  // Browsers allow about 16 WebGL contexts, so only visible terminals get one
  $effect(() => {
    if (!visible || filesOnly) return;
    let gl: WebglAddon | undefined;
    try {
      gl = new WebglAddon();
      gl.onContextLoss(() => {
        gl?.dispose();
        gl = undefined;
      });
      term.loadAddon(gl);
    } catch {
      gl = undefined;
    }
    requestAnimationFrame(refit);
    return () => gl?.dispose();
  });
  $effect(() => {
    if (!active || !visible || app.overlays || tab.files) return;
    // Repaint too: a WebKit terminal can stay stale after a dialog covered it
    requestAnimationFrame(() => {
      if (canFocus()) term.focus();
      term.refresh(0, term.rows - 1);
    });
  });
</script>

<svelte:window onclick={() => (menu = null)} />
<div class="wrap">
  <div class="body">
    {#if filesOnly}
      <div class="files wide">
        <FileManager {tab} {active} />
        {#if tab.state === 'off'}<div class="over">
            <p>{why}</p>
            <button class="main" onclick={connect}>{t('Reconnect')}</button>
          </div>{/if}
      </div>
    {:else if tab.files}
      <div class="files wide"><FileManager {tab} {active} {start} onback={() => (tab.files = false)} /></div>
    {:else if kind === 'Ssh' && single && settings.filePanel}
      <div class="files" style:width="{settings.filePanelWidth}px">
        <Files
          {tab}
          {active}
          onhide={() => showFiles(false)}
          onmanager={path => {
            start = path;
            tab.files = true;
          }}
        />
      </div>
      <div
        class="split"
        onpointerdown={e => {
          const w = settings.filePanelWidth;
          drag(e, d => {
            settings.filePanelWidth = Math.min(800, Math.max(200, w + d));
            saveSettings();
          });
        }}
        role="separator"
        aria-orientation="vertical"
      ></div>
    {:else if kind === 'Ssh' && single}
      <button class="flat show" title={t('Show files')} onclick={() => showFiles(true)}><Icon name="side" /></button>
    {/if}
    <div
      class={['term', { gone: filesOnly || tab.files }]}
      style:background={(themes[settings.termTheme] ?? themes.devqn).colors.background}
      bind:this={host}
      role="presentation"
      onmouseup={() => settings.copyOnSelect && copy()}
      oncontextmenu={e => {
        e.preventDefault();
        if (!settings.rightClickPaste || e.ctrlKey || e.shiftKey) openMenu(e);
        else if (term.hasSelection()) take();
        else paste();
      }}
      onwheelcapture={e => {
        if (e.ctrlKey) {
          e.preventDefault();
          e.stopPropagation();
          zoom(e.deltaY < 0 ? 1 : -1);
        }
      }}
    ></div>
    {#if finding}
      <input
        class="find"
        bind:this={findBox}
        bind:value={query}
        placeholder={t('Find: Enter for previous, Shift+Enter for next')}
        onkeydown={e => {
          e.stopPropagation();
          if (e.key === 'Escape') {
            finding = false;
            search.clearDecorations();
            term.focus();
          } else if (e.key === 'Enter' && query) e.shiftKey ? search.findNext(query) : search.findPrevious(query);
        }}
      />
    {/if}
  </div>
  {#if menu}
    <div class="menu" style:left="{menu.x}px" style:top="{menu.y}px">
      <button onclick={copy} disabled={!term.hasSelection()}>{t('Copy')}<kbd>Ctrl+Shift+C</kbd></button>
      <button onclick={paste}>{t('Paste')}<kbd>Ctrl+Shift+V</kbd></button>
      <button onclick={() => term.selectAll()}>{t('Select all')}</button>
      <button onclick={find}>{t('Find')}<kbd>Ctrl+Shift+F</kbd></button>
      <hr />
      <button onclick={saveOutput}>{t('Save the output to a file')}</button>
      <button
        onclick={() => {
          // Otherwise xterm keeps thinking that older lines are being read, and does not follow new output
          term.scrollToBottom();
          term.clear();
        }}
      >
        {t('Clear the scrollback')}
      </button>
      <button
        onclick={() => {
          term.reset();
          invoke('term_input', { tabs: [tab.id], data: '\f' });
        }}
      >
        {t('Reset the terminal')}
      </button>
      <hr />
      <button
        onclick={() => {
          settings.highlight = !settings.highlight;
          saveSettings();
        }}
      >
        {settings.highlight ? t('Stop coloring errors and addresses') : t('Color errors and addresses')}
      </button>
      {#if !alone}<button
          onclick={() => (app.recording = app.recording === null ? '' : app.recording)}
          disabled={app.recording !== null}
        >
          {t('Record what I type')}
        </button>{/if}
      {#if kind === 'Ssh' && !alone}<button onclick={() => (tab.files = true)}>{t('File manager')}</button>{/if}
    </div>
  {/if}
  {#if kind === 'Ssh' && !tab.node.Opt.noMonitor && tab.state === 'on'}<Monitor {tab} {visible} />{/if}
</div>

<style>
  .wrap {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    position: relative;
    background: var(--term);
  }
  .files {
    flex: none;
    background: var(--side);
    position: relative;
  }
  .wide {
    flex: 1;
  }
  .split {
    width: 5px;
    cursor: col-resize;
    background: var(--bar);
    touch-action: none;
  }
  .split:hover {
    background: var(--deep);
  }
  .term {
    flex: 1;
    min-width: 0;
    padding: 6px 0 4px 10px;
  }
  .gone {
    display: none;
  }
  .show {
    align-self: start;
    margin: 6px 0 0 6px;
  }
  .find {
    position: absolute;
    top: 10px;
    right: 26px;
    width: 300px;
    z-index: 5;
    background: var(--bar);
  }
  .over {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 14px;
    background: color-mix(in srgb, var(--side) 88%, transparent);
  }
  kbd {
    margin-left: auto;
    padding-left: 24px;
    font: inherit;
    font-size: 12px;
    color: var(--dim);
  }
  .menu {
    min-width: 250px;
  }
  p {
    max-width: 520px;
    margin: 0;
    text-align: center;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
