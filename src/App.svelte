<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { emit, listen } from '@tauri-apps/api/event';
  import { getVersion } from '@tauri-apps/api/app';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import AskDialog from './AskDialog.svelte';
  import ConflictDialog from './ConflictDialog.svelte';
  import HistoryDialog from './HistoryDialog.svelte';
  import Home from './Home.svelte';
  import Icon from './Icon.svelte';
  import ImportDialog from './ImportDialog.svelte';
  import KindIcon from './KindIcon.svelte';
  import Palette from './Palette.svelte';
  import RunDialog from './RunDialog.svelte';
  import Screen from './Screen.svelte';
  import SessionDialog from './SessionDialog.svelte';
  import SettingsDialog from './SettingsDialog.svelte';
  import SnippetDialog from './SnippetDialog.svelte';
  import Terminal from './Terminal.svelte';
  import ToolsDialog from './ToolsDialog.svelte';
  import Tree from './Tree.svelte';
  import { band, grips } from './band';
  import TunnelDialog from './TunnelDialog.svelte';
  import Vnc from './Vnc.svelte';
  import {
    address,
    app,
    asks,
    byId,
    chosen,
    closeTab,
    cycle,
    drag,
    fold,
    isSession,
    leaveStart,
    newNode,
    openShell,
    openTab,
    ownerOf,
    pickOne,
    pickTo,
    reconnect,
    rows,
    served,
    save,
    saveSettings,
    settings,
    show,
    showStart,
    split,
    toast,
    toasts,
    type,
    ui,
    unlock,
    unlockFor,
    walk
  } from './state.svelte';
  import { setupHistory, showHistory, view } from './history.svelte';
  import { setupKeePass } from './keepass.svelte';
  import { detect, setLanguage, t } from './i18n.svelte';
  import { launch, running } from './tunnels.svelte';
  import { queue, setup, transfers, unfinished } from './transfers.svelte';
  import { getUpdate, postpone, update, watchUpdates } from './update.svelte';
  import { colors, type Kind, type Node, type Settings, type Snippet, type Tab } from './types';

  type Panel = 'settings' | 'import' | 'tools' | 'snippets' | 'run' | 'palette' | 'tunnels';
  type Menu = {
    x: number;
    y: number;
    kind: 'node' | 'tab' | 'shells' | 'split' | 'tabs';
    node?: Node | null;
    tab?: Tab;
  };
  let filter = $state(''),
    quick = $state(''),
    findBox = $state<HTMLInputElement>()!,
    fatal = $state('');
  let panel = $state<Panel | null>(null),
    menu = $state<Menu | null>(null);
  let dialog = $state<{ node: Node; isNew: boolean; list: Node[] } | null>(null);
  let shells = $state<[string, string[]][]>([]);

  const q = $derived(fold(filter.trim()));
  const sessions = $derived([...walk(app.sessions)].filter(isSession));
  const shown = $derived(
    q ? sessions.filter(n => fold(`${n.Name}\n${n.Host}\n${n.User}\n${n.Note}`).includes(q)) : app.sessions
  );
  const current = $derived(app.tabs.find(x => x.id === app.active));

  // ---- Session tree ----
  function target() {
    const s = byId(app.selected);
    return !s ? app.sessions : s.Kind === 'Folder' ? s.Children : (ownerOf(s.Id) ?? app.sessions);
  }
  const create = () => (dialog = { node: newNode('Ssh'), isNew: true, list: target() });
  async function createFolder() {
    const list = target(),
      Name = await ui.prompt(t('Folder name'));
    if (Name) {
      list.push(newNode('Folder', { Name }));
      save();
    }
  }
  async function edit(n: Node) {
    if (n.Kind !== 'Folder') return void (dialog = { node: n, isNew: false, list: ownerOf(n.Id) ?? [] });
    const name = await ui.prompt(t('Folder name'), n.Name);
    if (name) {
      n.Name = name;
      save();
    }
  }
  function saved(n: Node, connect: boolean) {
    const d = dialog!;
    dialog = null;
    if (d.isNew) d.list.push(n);
    else Object.assign(d.node, { ...n, Children: d.node.Children });
    const written = save();
    // KeePass has it now. Only once the link is on the disk, or the session could end up with neither
    if (n.Opt.keepass)
      written
        .then(ok => ok && invoke('delete_password', { id: n.Id }))
        .catch(e => ui.alert(t('The old password was not deleted'), String(e)));
    const kept = connect && byId(n.Id);
    if (kept) openTab(kept);
  }
  async function duplicate(n: Node) {
    const copies: [string, string][] = [];
    const copy = (x: Node): Node => {
      const c = { ...x, Id: crypto.randomUUID(), Children: x.Children.map(copy) };
      c.Opt = { ...x.Opt, tunnels: x.Opt.tunnels.map(y => ({ ...y, id: crypto.randomUUID() })) };
      if (isSession(x)) copies.push([x.Id, c.Id]);
      return c;
    };
    const list = ownerOf(n.Id)!,
      c = copy($state.snapshot(n) as Node);
    c.Name += ' (2)';
    list.splice(list.findIndex(x => x.Id === n.Id) + 1, 0, c);
    save();
    try {
      if (copies.length && (await unlockFor(copies.map(x => x[0]))))
        for (const [from, to] of copies) await invoke('copy_password', { from, to });
    } catch (e) {
      ui.alert(t('The password was not saved'), String(e));
    }
  }
  async function remove(list: Node[]) {
    if (!list.length) return;
    const inside = [...walk(list)].filter(isSession);
    const one = list.length === 1 ? list[0] : null;
    const names = list.slice(0, 12).map(n => n.Name);
    if (list.length > 12) names.push(t('and {0} more', list.length - 12));
    const folder = list.some(n => n.Kind === 'Folder');
    const ok = await ui.confirm(
      !one
        ? t('Delete {0} selected items?', list.length)
        : folder
          ? t('Delete the folder "{0}"?', one.Name)
          : t('Delete the session "{0}"?', one.Name),
      (one ? '' : names.join('\n') + '\n\n') +
        (folder
          ? t('The {0} sessions inside and their saved passwords are deleted too.', inside.length)
          : one
            ? t('Its saved password is deleted too.')
            : t('Their saved passwords are deleted too.')),
      t('Delete'),
      true
    );
    if (!ok) return;
    for (const n of list) take(n);
    pickOne('');
    await save();
    for (const x of inside) invoke('delete_password', { id: x.Id }).catch(() => {});
  }
  /** Takes a node out of the list that contains it. */
  function take(n: Node): Node | undefined {
    const from = ownerOf(n.Id);
    return from?.splice(
      from.findIndex(x => x.Id === n.Id),
      1
    )[0];
  }
  async function group(list: Node[]) {
    const Name = await ui.prompt(t('Folder name'));
    if (!Name || !list.length) return;
    const into = ownerOf(list[0].Id) ?? app.sessions,
      at = into.findIndex(x => x.Id === list[0].Id);
    const folder = newNode('Folder', { Name, Children: list.map(take).filter(n => n !== undefined) });
    into.splice(Math.min(at, into.length), 0, folder);
    pickOne(folder.Id);
    save();
  }
  function openAll(n: Node) {
    for (const x of [...walk([n])]) if (isSession(x)) openTab(x);
  }
  /** Opens the files of an SSH session in their own tab. */
  const openFiles = (n: Node) => openTab({ ...($state.snapshot(n) as Node), Kind: 'Sftp' });

  // Pointer based: Tauri reserves HTML5 drag and drop for files dropped on the window
  let grabbed: { node: Node; x: number; y: number } | null = null;
  /** `ids` has everything that moves, also what is inside a folder. `over` is empty where it cannot be dropped. */
  let carried = $state.raw<{
    nodes: Node[];
    ids: Set<string>;
    x: number;
    y: number;
    over: string;
    top: boolean;
  } | null>(null);
  const nodeAt = (e: PointerEvent) =>
    document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-node]')?.dataset.node ?? '';
  function grab(e: PointerEvent, node: Node) {
    if (e.button === 0 && !q && grips(e, GRIP)) grabbed = { node, x: e.clientX, y: e.clientY };
  }
  const GRIP = '[data-node] :is(svg, .name)';
  let tree = $state<HTMLDivElement>()!,
    base: string[] = [];
  const square = band({
    grip: GRIP,
    begin: add => (base = add ? app.picked : []),
    over: (top, bottom) => {
      const y = tree.getBoundingClientRect().top - tree.scrollTop;
      const list = [...tree.querySelectorAll<HTMLElement>('[data-node]')]
        .filter(row => {
          const r = row.getBoundingClientRect();
          return r.top - y <= bottom && r.bottom - y >= top;
        })
        .map(row => row.dataset.node!);
      app.picked = [...new Set([...base, ...list])];
      app.selected = list[0] ?? base[0] ?? '';
    }
  });
  const hideName = $derived(settings.sidebarHidden ? t('Show the session list') : t('Hide the session list'));
  function hideList() {
    settings.sidebarHidden = !settings.sidebarHidden;
    saveSettings();
  }
  const sideName = $derived(settings.sidebarRight ? t('Move the list to the left') : t('Move the list to the right'));
  function moving(e: PointerEvent) {
    // The button was released where the window could not see it
    if (!e.buttons) grabbed = carried = null;
    if (!grabbed || (!carried && Math.hypot(e.clientX - grabbed.x, e.clientY - grabbed.y) < 6)) return;
    const { node } = grabbed;
    const nodes = carried?.nodes ?? (app.picked.includes(node.Id) ? chosen() : [node]);
    const ids = carried?.ids ?? new Set([...walk(nodes)].map(n => n.Id));
    const hit = nodeAt(e);
    const top = !hit && !!document.elementFromPoint(e.clientX, e.clientY)?.closest('.tree');
    carried = { nodes, ids, x: e.clientX, y: e.clientY, over: ids.has(hit) ? '' : hit, top };
  }
  function dropped(e: PointerEvent) {
    const d = carried;
    grabbed = carried = null;
    if (!d || !document.elementFromPoint(e.clientX, e.clientY)?.closest('.tree')) return;
    const hit = byId(nodeAt(e));
    if (hit && d.ids.has(hit.Id)) return;
    const to = !hit ? app.sessions : hit.Kind === 'Folder' ? hit.Children : ownerOf(hit.Id)!;
    const nodes = d.nodes.map(take).filter(n => n !== undefined);
    to.splice(hit && hit.Kind !== 'Folder' ? to.findIndex(x => x.Id === hit.Id) : to.length, 0, ...nodes);
    if (hit?.Kind === 'Folder') hit.IsExpanded = true;
    save();
  }

  // ---- Quick connect: [scheme:]user@host:port ----
  function connectQuick(e: SubmitEvent) {
    e.preventDefault();
    const text = quick.trim();
    if (!text) return;
    const m = text.match(
      /^(?:(ssh|sftp|ftp|rdp|vnc|telnet)(?::\/\/|:|\s+))?(?:(\S+)@)?(\[[^\]]+\]|[^:@\s]+)(?::(\d+))?$/i
    );
    const port = Number(m?.[4] ?? 0);
    if (!m || port > 65535)
      return void ui.alert(
        t('This address is not valid'),
        t('Type user@host or user@host:port. For other types, start with rdp:, vnc:, sftp:, ftp: or telnet:.')
      );
    const kind = ((m[1] ?? 'ssh')[0].toUpperCase() + (m[1] ?? 'ssh').slice(1).toLowerCase()) as Kind;
    const Host = m[3].replace(/^\[|\]$/g, '');
    const n = newNode(kind, { Host, Name: Host, User: m[2] ?? '' });
    if (port) n.Port = port;
    openTab(n, false);
    quick = '';
  }

  // ---- Tunnels ----
  let carrier = $state('');
  function tunnels(session = current?.node.Id ?? '') {
    carrier = session;
    panel = 'tunnels';
  }

  // ---- Snippets ----
  async function runSnippet(s: Snippet) {
    const tab = current;
    if (tab?.state !== 'on') return toast(t('Open a session first.'), true);
    let text = s.text;
    for (const name of new Set([...s.text.matchAll(/\{\{(.+?)\}\}/g)].map(m => m[1]))) {
      const v = await ui.push({ title: name, text: s.name, kind: 'text' });
      if (!v) return;
      text = text.replaceAll(`{{${name}}}`, v.text);
    }
    type(tab, text.replace(/\r?\n/g, '\r'));
  }
  async function stopRecording() {
    const text = (app.recording ?? '').replace(/\r/g, '\n');
    app.recording = null;
    if (!text) return;
    const name = await ui.prompt(t('Name of the snippet'));
    if (name) {
      settings.snippets.push({ id: crypto.randomUUID(), name, text });
      saveSettings();
    }
  }

  // ---- Keyboard and command palette ----
  const actions = $derived([
    { name: t('New session'), icon: 'plus', run: create, hint: 'Ctrl+Shift+N' },
    { name: hideName, icon: 'side', run: hideList, hint: 'Ctrl+Shift+B' },
    ...shells.map(([name, cmd]) => ({
      name: t('Terminal: {0}', t(name)),
      icon: 'ssh',
      run: () => void openShell(t(name), cmd)
    })),
    ...settings.snippets.map(s => ({
      name: t('Snippet: {0}', s.name),
      icon: 'snippet',
      run: () => void runSnippet(s)
    })),
    { name: t('Import sessions'), icon: 'import', run: () => (panel = 'import') },
    { name: t('Run a command on many servers'), icon: 'run', run: () => (panel = 'run') },
    { name: t('Snippets'), icon: 'snippet', run: () => (panel = 'snippets') },
    { name: t('Tools'), icon: 'tools', run: () => (panel = 'tools') },
    { name: t('Settings'), icon: 'gear', run: () => (panel = 'settings'), hint: 'Ctrl+,' },
    { name: t('Tunnels'), icon: 'tunnel', run: () => tunnels() },
    { name: t('History of all servers'), icon: 'undo', run: () => void showHistory() },
    ...[1, 2, 4].map(n => ({ name: n === 1 ? t('One pane') : t('{0} panes', n), icon: 'split', run: () => split(n) }))
  ]);
  function keys(e: KeyboardEvent) {
    if (document.querySelector('dialog[open], .palette')) return;
    const mod = (e.ctrlKey && e.shiftKey) || e.metaKey;
    if (mod && e.code === 'KeyN') create();
    else if (mod && e.code === 'KeyB') hideList();
    else if (mod && e.code === 'KeyP') panel = 'palette';
    else if (mod && e.code === 'KeyT') openShell(t(shells[0]?.[0] ?? 'Default shell'), shells[0]?.[1] ?? []);
    else if (mod && e.code === 'KeyW') {
      if (current) closeTab(current);
      else leaveStart();
    } else if ((e.ctrlKey || e.metaKey) && e.code === 'Comma') panel = 'settings';
    else if (e.ctrlKey && e.code === 'Tab') cycle(e.shiftKey ? -1 : 1);
    else if (e.key === 'F11') getCurrentWindow().setFullscreen((fullscreen = !fullscreen));
    else return;
    e.preventDefault();
  }
  function treeKeys(e: KeyboardEvent) {
    const n = byId(app.selected),
      all = rows();
    const go = (id: string | undefined) => {
      if (!id) return;
      if (e.shiftKey) pickTo(id);
      else pickOne(id);
      const row = document.querySelector<HTMLElement>(`.tree [data-node="${CSS.escape(id)}"]`);
      row?.focus();
      row?.scrollIntoView({ block: 'nearest' });
    };
    // With Shift the start stays, so step from the row that has the focus
    const at = all.indexOf((document.activeElement as HTMLElement | null)?.dataset.node ?? app.selected);
    if (e.key === 'Delete') remove(chosen());
    else if (n && e.key === 'F2') edit(n);
    else if ((e.ctrlKey || e.metaKey) && e.code === 'KeyA') app.picked = all;
    else if (e.key === 'Escape') pickOne('');
    else if (e.key === 'ArrowDown') go(all[at + 1]);
    else if (e.key === 'ArrowUp') go(all[at < 0 ? all.length - 1 : at - 1]);
    else if (e.key === 'Home') go(all[0]);
    else if (e.key === 'End') go(all.at(-1));
    else if (n?.Kind === 'Folder' && (e.key === 'ArrowRight' || e.key === 'ArrowLeft')) {
      n.IsExpanded = e.key === 'ArrowRight';
      save();
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }
  function openMenu(e: MouseEvent, m: Omit<Menu, 'x' | 'y'>) {
    e.preventDefault();
    e.stopPropagation();
    const r = m.kind !== 'node' && m.kind !== 'tab' ? (e.currentTarget as HTMLElement).getBoundingClientRect() : null;
    menu = {
      ...m,
      x: Math.min(r?.left ?? e.clientX, innerWidth - 220),
      y: Math.min(r ? r.bottom + 4 : e.clientY, innerHeight - 270)
    };
  }
  function moveTab(tab: Tab, step: number) {
    const i = app.tabs.findIndex(x => x.id === tab.id),
      j = i + step;
    if (j >= 0 && j < app.tabs.length) app.tabs.splice(j, 0, app.tabs.splice(i, 1)[0]);
  }
  async function renameTab(tab: Tab) {
    const name = await ui.prompt(t('Name of the tab'), tab.title ?? tab.node.Name);
    if (name) tab.title = name;
  }
  /** Closes several tabs after one question. */
  async function closeTabs(list: Tab[]) {
    const n = list.filter(x => x.state === 'on' && x.node.Kind !== 'Shell').length;
    if (n && !(await ui.confirm(t('Close {0} tabs?', list.length), t('{0} of them are connected.', n), t('Close'))))
      return;
    for (const x of list) await closeTab(x, false);
  }
  // ---- Tab bar: the wheel, the arrows and dragging a tab to the edge move it ----
  let bar = $state<HTMLDivElement>()!,
    before = $state(false),
    after = $state(false);
  function measure() {
    if (!bar) return;
    before = bar.scrollLeft > 1;
    after = bar.scrollLeft + bar.clientWidth < bar.scrollWidth - 1;
  }
  const watchBar = (el: HTMLElement) => {
    const o = new ResizeObserver(measure);
    o.observe(el);
    const wheel = (e: WheelEvent) => {
      if (!before && !after) return;
      e.preventDefault();
      const by = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      el.scrollLeft += e.deltaMode === 1 ? by * 40 : by;
    };
    el.addEventListener('wheel', wheel, { passive: false });
    return () => {
      o.disconnect();
      el.removeEventListener('wheel', wheel);
    };
  };
  $effect(() => {
    for (const x of app.tabs) void (x.title ?? x.node.Name);
    requestAnimationFrame(measure);
  });
  const slide = (way: number) => bar.scrollBy({ left: way * bar.clientWidth * 0.8, behavior: 'smooth' });
  // Tabs are dragged with the pointer, like the session tree
  let held = '';
  function dragTab(e: PointerEvent) {
    if (!held || !(e.buttons & 1)) return void (held = '');
    const r = bar.getBoundingClientRect();
    if (e.clientX < r.left + 24) bar.scrollLeft -= 12;
    else if (e.clientX > r.right - 24) bar.scrollLeft += 12;
    const id = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-tab]')?.dataset.tab;
    if (!id || id === held) return;
    const from = app.tabs.findIndex(x => x.id === held),
      to = app.tabs.findIndex(x => x.id === id);
    if (from >= 0 && to >= 0) app.tabs.splice(to, 0, app.tabs.splice(from, 1)[0]);
  }
  const markOf = (x: Tab) => colors[x.color ?? x.node.Opt.color] ?? 'transparent';
  let fullscreen = false;
  const visible = (id: string) => app.panes.includes(id);
  const reveal = (on: boolean) => (el: HTMLElement) => {
    if (on) el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  };

  const dark = matchMedia('(prefers-color-scheme: dark)');
  let systemDark = $state(dark.matches);
  $effect(() => {
    document.documentElement.dataset.theme =
      settings.theme === 'system' ? (systemDark ? 'dark' : 'light') : settings.theme;
  });

  /** What would be cut off if the app closed now. */
  function busy() {
    const n = app.tabs.filter(x => x.state === 'on' && x.node.Kind !== 'Shell').length;
    const files = transfers().filter(unfinished).length;
    const lines = Object.values(running.all).length;
    return [
      ...(n ? [t('{0} sessions are still connected.', n)] : []),
      ...(lines ? [t('{0} tunnels are running.', lines)] : []),
      ...(files ? [t('{0} files are not transferred yet.', files)] : []),
      ...(queue.leaving ? [t('Files dragged out of the window are still being copied.')] : [])
    ];
  }

  // ---- A tab in a window of its own, see Alone.svelte ----
  const canLeave = (x: Tab) => x.state === 'on' && !x.away && !x.moving && !['Sftp', 'Ftp', 'Vnc'].includes(x.node.Kind);
  async function detach(x: Tab) {
    x.files = false;
    const { id } = x;
    await invoke('open_window', { tab: id, title: x.title ?? x.node.Name }).catch(e => toast(String(e), true));
  }
  const recall = (x: Tab) => emit('away-recall', x.id);
  function away() {
    const find = (id: string) => app.tabs.find(x => x.id === id);
    listen<string>('away-ready', ({ payload: id }) => {
      const x = find(id);
      if (!x) return;
      // The connection was lost while the window opened
      if (x.state !== 'on') return recall(x);
      const tab = $state.snapshot(x);
      Object.assign(x, { away: true, crashed: false });
      // This window goes on with another tab, or with the start screen
      const pane = app.panes.indexOf(id);
      if (pane >= 0) app.panes[pane] = app.tabs.find(y => !y.away && !app.panes.includes(y.id))?.id ?? '';
      if (app.active === id) app.active = app.panes[Math.max(0, pane)];
      emit('away-take', { tab, sessions: $state.snapshot(app.sessions), settings: $state.snapshot(settings) });
    });
    type State = Pick<Tab, 'id' | 'state' | 'waiting' | 'why' | 'left'>;
    listen<State>('away-state', ({ payload: p }) => {
      const x = find(p.id);
      if (x?.away) Object.assign(x, { state: p.state, waiting: p.waiting, why: p.why });
    });
    listen<State>('away-home', ({ payload: p }) => {
      const x = find(p.id);
      if (!x?.away) return;
      Object.assign(x, { state: p.state, waiting: p.waiting, why: p.why, left: p.left, away: false });
      show(p.id);
    });
    // The window is gone. Usually its tab is back by now
    listen<string>('away-gone', ({ payload: id }) => {
      const x = find(id);
      if (x?.away) Object.assign(x, { away: false, crashed: true });
    });
  }

  onMount(() => {
    away();
    getVersion().then(v => getCurrentWindow().setTitle(`DevQN Term ${v}`));
    dark.addEventListener('change', e => (systemDark = e.matches));
    (async () => {
      await invoke('close_leftovers');
      Object.assign(settings, (await invoke<Partial<Settings> | null>('load_settings')) ?? {});
      settings.language ||= detect();
      await setLanguage(settings.language);
      setup();
      setupHistory();
      await setupKeePass(); // before any tab connects
      shells = await invoke('list_shells');
      try {
        const r = await invoke<{ sessions: Node[]; from_backup: boolean }>('load_sessions');
        app.sessions = r.sessions;
        app.loaded = true;
        if (r.from_backup)
          ui.alert(
            t('The backup was opened'),
            t(
              'The session file was damaged, so the latest backup is used. The damaged file is kept with the extension .broken.'
            )
          );
      } catch (e) {
        fatal = String(e);
        return;
      } // stop here, so the existing file is never overwritten
      if ((await invoke<{ locked: boolean }>('master_status')).locked)
        await unlock().catch(e => ui.alert(t('Notice'), String(e)));
      if (settings.restoreTabs) {
        const list = settings.openTabs.map(byId).filter(n => n !== null);
        const ids = list.map(n => openTab(n, true, 'idle'));
        if (ids.length) show(ids[0]);
      }
      launch();
      watchUpdates();
    })();
    listen<{
      id: number;
      tab: string;
      kind: 'confirm' | 'danger' | 'text' | 'password' | 'alert';
      title: string;
      text: string;
      save: boolean;
    }>('ask', async ({ payload: a }) => {
      // The window of that tab asks
      if (app.tabs.some(x => x.away && x.id === a.tab)) return;
      const reply = await ui.push({ title: a.title, text: a.text, kind: a.kind, save: a.save, tab: a.tab });
      invoke('answer', { id: a.id, reply });
    });
    listen<{ tab: string; name: string; error: string }>('edited', ({ payload: x }) =>
      x.error
        ? toast(t('{0} was not uploaded yet: {1}', x.name, x.error), true)
        : toast(t('{0} was saved to the server.', x.name))
    );
    listen<string>('served', e => {
      served.unshift(`${new Date().toLocaleTimeString()}  ${e.payload}`);
      served.length = Math.min(served.length, 200);
    });
    listen<string>('notice', e => ui.alert(t('Notice'), e.payload));
    getCurrentWindow().onCloseRequested(async e => {
      const why = busy();
      if (why.length && !(await ui.confirm(t('Quit DevQN Term?'), why.join('\n'), t('Quit')))) e.preventDefault();
    });
  });
  // Closing a tab closes its open questions
  let known: string[] = [];
  $effect(() => {
    const ids = app.tabs.map(x => x.id);
    const gone = known.filter(id => !ids.includes(id));
    known = ids;
    untrack(() => {
      for (const a of [...asks])
        if (a.tab && gone.includes(a.tab)) {
          asks.splice(asks.indexOf(a), 1);
          a.done(null);
        }
    });
  });
</script>

<svelte:window
  onkeydown={keys}
  onclick={() => (menu = null)}
  onblur={() => (menu = null)}
  onpointermove={e => {
    moving(e);
    dragTab(e);
  }}
  onpointerup={dropped}
  oncontextmenu={e => {
    // Without selected text, the menu of the web view offers to reload the page
    const at = e.target as HTMLElement;
    if (!at.closest('input, textarea, .cm-editor') && !(at.closest('pre') && getSelection()?.toString()))
      e.preventDefault();
  }}
/>

{#if fatal}
  <main class="fatal">
    <h1>{t('The session list could not be read')}</h1>
    <p>{fatal}</p>
    <p>
      {t(
        'The app stops here so your file is not overwritten. Back it up, repair or move it, then start the app again.'
      )}
    </p>
  </main>
{:else if app.loaded}
  <div class="top">
    <button
      class={['flat', { on: !settings.sidebarHidden }]}
      title="{hideName} (Ctrl+Shift+B)"
      aria-label={hideName}
      onclick={hideList}
    >
      <Icon name={settings.sidebarRight ? 'sideRight' : 'side'} size={17} />
    </button>
    <button class="main" onclick={create} title="Ctrl+Shift+N"><Icon name="plus" /> {t('New session')}</button>
    <button onclick={e => openMenu(e, { kind: 'shells' })}><Icon name="ssh" /> {t('Terminal')}</button>
    <form onsubmit={connectQuick}>
      <input
        bind:value={quick}
        placeholder={t('Quick connect: root@10.0.0.5 or rdp:admin@10.0.0.6')}
        aria-label={t('Quick connect')}
        spellcheck="false"
      />
    </form>
    <div class="icons">
      {#snippet tool(name: string, title: string, run: (e: MouseEvent) => void, label: string, on = false)}<button
          class={['flat', { hot: on && name === 'multi', on, text: settings.toolbarText }]}
          {title}
          aria-label={title}
          aria-pressed={on}
          onclick={run}
        >
          <Icon {name} size={17} />{#if settings.toolbarText}<small>{label}</small>{/if}
        </button>{/snippet}
      {@render tool('search', t('Search everything') + ' (Ctrl+Shift+P)', () => (panel = 'palette'), t('Search'))}
      {@render tool(
        'multi',
        t('Type into all SSH tabs at once'),
        () => (app.broadcast = !app.broadcast),
        t('Type in all'),
        app.broadcast
      )}
      {@render tool('split', t('Split the window'), e => openMenu(e, { kind: 'split' }), t('Split'))}
      {@render tool(
        'folder',
        t('File manager'),
        () => {
          if (current?.away) return;
          if (current?.node.Kind === 'Ssh') current.files = !current.files;
          else if (current?.node.Kind !== 'Sftp' && current?.node.Kind !== 'Ftp')
            toast(t('Open an SSH session first.'), true);
        },
        t('Files'),
        current?.node.Kind === 'Sftp' || current?.node.Kind === 'Ftp' || (current?.files && current.node.Kind === 'Ssh')
      )}
      {@render tool('tunnel', t('Tunnels'), () => tunnels(), t('Tunnels'), Object.keys(running.all).length > 0)}
      {@render tool('snippet', t('Snippets'), () => (panel = 'snippets'), t('Snippets'))}
      {@render tool('run', t('Run a command on many servers'), () => (panel = 'run'), t('Run on many'))}
      {@render tool('tools', t('Tools'), () => (panel = 'tools'), t('Tools'))}
      {@render tool('import', t('Import sessions'), () => (panel = 'import'), t('Import'))}
      {@render tool('gear', t('Settings'), () => (panel = 'settings'), t('Settings'))}
    </div>
  </div>
  {#if update.state !== 'none'}<div class="warn news" role="status">
      {#if update.state === 'loading'}{t('Downloading version {0}: {1}%', update.version, update.percent)}
      {:else}
        {update.state === 'ready'
          ? t('Version {0} is ready to install.', update.version)
          : t('Version {0} is available.', update.version)}
        {#if update.notes}<button onclick={() => ui.alert(t('What is new in {0}', update.version), update.notes)}>
            {t('What is new')}
          </button>{/if}
        <button onclick={() => getUpdate(busy)}>
          {update.state === 'ready'
            ? t('Restart and install')
            : update.mode === 'page'
              ? t('Open the download page')
              : t('Update')}
        </button>
        <button onclick={postpone}>{t('Later')}</button>
      {/if}
    </div>{/if}
  {#if app.broadcast}<div class="warn">
      {t('Everything you type goes to every connected SSH tab.')}<button onclick={() => (app.broadcast = false)}>
        {t('Turn off')}
      </button>
    </div>{/if}
  {#if app.recording !== null}<div class="warn">
      {t('Recording what you type. Do not type passwords.')}<button onclick={stopRecording}>
        {t('Stop and save')}
      </button>
    </div>{/if}
  {#if carried}<div class="ghost" style:left="{carried.x + 14}px" style:top="{carried.y + 10}px">
      {carried.nodes.length > 1 ? t('{0} items', carried.nodes.length) : carried.nodes[0].Name}
    </div>{/if}
  <div class={['body', { right: settings.sidebarRight, alone: settings.sidebarHidden }]}>
    <aside style:width="{settings.sidebar}px">
      <input
        class="search"
        bind:this={findBox}
        bind:value={filter}
        placeholder={t('Filter sessions')}
        aria-label={t('Filter sessions')}
        onkeydown={e => {
          if (e.key === 'Enter' && q && shown[0]) openTab(shown[0]);
          if (e.key === 'Escape') filter = '';
        }}
      />
      <div
        class={['tree', { carrying: carried, outside: carried?.top }]}
        role="tree"
        tabindex="-1"
        bind:this={tree}
        {@attach square}
        onkeydown={treeKeys}
        oncontextmenu={e => {
          if (!(e.target as HTMLElement).closest('[data-node]')) {
            pickOne('');
            openMenu(e, { kind: 'node', node: null });
          }
        }}
      >
        <Tree
          list={shown}
          over={carried?.over ?? ''}
          moved={carried?.ids}
          ongrab={grab}
          onmenu={(e, node) => openMenu(e, { kind: 'node', node })}
        />
        {#if q && !shown.length}<p class="empty">{t('No session matches.')}</p>
        {:else if !shown.length}<div class="start">
            <p>{t('No sessions yet. Create one, or bring them over from MobaXterm, PuTTY, mRemoteNG and others.')}</p>
            <button class="main" onclick={() => (panel = 'import')}>{t('Import sessions')}</button>
          </div>{/if}
      </div>
      <div class="count">
        {t('{0} sessions', sessions.length)}
        <button
          class="flat"
          aria-label={sideName}
          title={sideName}
          onclick={() => {
            settings.sidebarRight = !settings.sidebarRight;
            saveSettings();
          }}
        >
          <Icon name={settings.sidebarRight ? 'side' : 'sideRight'} />
        </button>
      </div>
    </aside>
    <div
      class="split"
      onpointerdown={e => {
        const w = settings.sidebar;
        drag(e, d => {
          settings.sidebar = Math.min(520, Math.max(170, settings.sidebarRight ? w - d : w + d));
          saveSettings();
        });
      }}
      role="separator"
      aria-orientation="vertical"
    ></div>
    <main>
      {#if app.tabs.length}
        <div class="tabbar">
          {#if before || after}<button
              class="flat"
              aria-label={t('Earlier tabs')}
              title={t('Earlier tabs')}
              disabled={!before}
              onclick={() => slide(-1)}
            >
              <Icon name="left" />
            </button>{/if}
          <div class="tabs" role="tablist" bind:this={bar} {@attach watchBar} onscroll={measure}>
            {#each app.tabs as x, i (x.id)}
              <div
                class={['tab', { on: x.id === app.active, seen: visible(x.id), out: x.away }]}
                role="tab"
                tabindex="0"
                aria-selected={x.id === app.active}
                {@attach reveal(x.id === app.active)}
                title={address(x.node)}
                style:--mark={markOf(x)}
                data-tab={x.id}
                onpointerdown={e => {
                  if (e.button === 0) held = x.id;
                }}
                ondblclick={() => renameTab(app.tabs[i])}
                onclick={() => show(x.id)}
                onkeydown={e => {
                  if (e.key === 'Enter') show(x.id);
                }}
                onauxclick={e => {
                  if (e.button === 1) closeTab(x);
                }}
                oncontextmenu={e => openMenu(e, { kind: 'tab', tab: x })}
              >
                <i class={x.state}></i><KindIcon kind={x.node.Kind} size={13} /><span>{x.title ?? x.node.Name}</span>
                <button
                  class="flat x"
                  aria-label={t('Close "{0}"?', x.node.Name)}
                  onclick={e => {
                    e.stopPropagation();
                    closeTab(x);
                  }}
                >
                  <Icon name="close" size={11} />
                </button>
              </div>
            {/each}
            {#if !current}<div class="tab on" role="tab" tabindex="0" aria-selected="true" {@attach reveal(true)}>
                <Icon name="plus" size={13} /><span>{t('New tab')}</span>
                <button class="flat x" aria-label={t('Close')} onclick={leaveStart}>
                  <Icon name="close" size={11} />
                </button>
              </div>{/if}
          </div>
          {#if before || after}<button
              class="flat"
              aria-label={t('Later tabs')}
              title={t('Later tabs')}
              disabled={!after}
              onclick={() => slide(1)}
            >
              <Icon name="right" />
            </button>{/if}
          <button class="flat" aria-label={t('New tab')} title={t('New tab')} onclick={showStart}>
            <Icon name="plus" />
          </button>
          <button
            class="flat last"
            aria-label={t('All tabs')}
            title={t('All tabs')}
            onclick={e => openMenu(e, { kind: 'tabs' })}
          >
            <Icon name="down" />
          </button>
        </div>
      {/if}
      <div class={['views', `n${app.panes.length}`]}>
        {#each app.tabs as x, i (x.id)}
          {const pane = $derived(app.panes.indexOf(x.id))}
          <div
            class={['view', { hide: pane < 0, focus: x.id === app.active && app.panes.length > 1 }]}
            style:grid-area={pane < 0 ? 'a' : 'abcd'[pane]}
            style:--mark={markOf(x)}
            onpointerdowncapture={() => (app.active = x.id)}
          >
            {#if x.node.Kind === 'Rdp'}<Screen
                tab={app.tabs[i]}
                active={x.id === app.active && !x.away}
                visible={pane >= 0 && !x.away}
              />
            {:else if x.node.Kind === 'Vnc'}<Vnc tab={app.tabs[i]} active={x.id === app.active} visible={pane >= 0} />
            {:else}<Terminal
                tab={app.tabs[i]}
                active={x.id === app.active && !x.away}
                visible={pane >= 0 && !x.away}
                single={app.panes.length === 1}
              />{/if}
          </div>
          {#if x.away && pane >= 0}<div class="away" style:grid-area={'abcd'[pane]}>
              <p>{t('This tab is in its own window.')}</p>
              <div>
                <button class="main" onclick={() => detach(x)}>{t('Go to that window')}</button>
                <button onclick={() => recall(x)}>{t('Bring back to this window')}</button>
              </div>
            </div>{/if}
        {/each}
        {#each app.panes as p, i}{#if !p}<div class="blank" style:grid-area={'abcd'[i]}>
              <Home
                oncreate={create}
                onshell={() => openShell(t(shells[0]?.[0] ?? 'Default shell'), shells[0]?.[1] ?? [])}
                onimport={() => (panel = 'import')}
                onsearch={() => (panel = 'palette')}
              />
            </div>{/if}{/each}
      </div>
    </main>
  </div>
{/if}

{#if menu}
  <div class="menu" style:left="{menu.x}px" style:top="{menu.y}px">
    {#if menu.kind === 'shells'}
      {#each shells as [name, cmd]}<button onclick={() => openShell(t(name), cmd)}>{t(name)}</button>{/each}
    {:else if menu.kind === 'split'}
      <button onclick={() => split(1)}>{t('One pane')}</button><button onclick={() => split(2)}>
        {t('{0} panes', 2)}
      </button><button onclick={() => split(4)}>{t('{0} panes', 4)}</button>
    {:else if menu.kind === 'tabs'}
      <div class="every">
        {#each app.tabs as x (x.id)}<button class={{ now: x.id === app.active }} onclick={() => show(x.id)}>
            <i class={x.state}></i><KindIcon kind={x.node.Kind} size={13} /><span>{x.title ?? x.node.Name}</span>
          </button>{/each}
      </div>
      <hr />
      <button onclick={() => closeTabs([...app.tabs])}>{t('Close all tabs')}</button>
    {:else if menu.kind === 'tab' && menu.tab}
      {const x = $derived(menu.tab)}
      {#if x.away}<button onclick={() => recall(x)}>{t('Bring back to this window')}</button>
      {:else}<button onclick={() => reconnect(x)}>
          {t('Reconnect')}
        </button>{/if}{#if canLeave(x)}<button onclick={() => detach(x)}>
          {t('Open in its own window')}
        </button>{/if}<button onclick={() => openTab(x.node, x.stored)}>{t('Duplicate')}</button>
      <button onclick={() => renameTab(x)}>{t('Rename')}</button>
      <div class="dots">
        {#each ['', ...Object.keys(colors)] as c}<button
            aria-label={c ? t('Color') : t('No color')}
            style:background={colors[c] ?? 'var(--raise)'}
            onclick={() => (x.color = c)}
          ></button>{/each}
      </div>
      {#if x.node.Kind === 'Ssh' && !x.away}<button
          onclick={() => {
            x.files = !x.files;
            show(x.id);
          }}
        >
          {x.files ? t('Back to the terminal') : t('File manager')}
        </button><button
          onclick={() => {
            show(x.id);
            tunnels(x.node.Id);
          }}
        >
          {t('Tunnels')}
        </button>{/if}
      <hr />
      <button onclick={() => moveTab(x, -1)}>{t('Move left')}</button><button onclick={() => moveTab(x, 1)}>
        {t('Move right')}
      </button>
      <hr />
      <button onclick={() => closeTab(x)}>{t('Close')}</button><button
        onclick={() => closeTabs(app.tabs.filter(y => y.id !== x.id))}
      >
        {t('Close the others')}
      </button><button onclick={() => closeTabs(app.tabs.slice(app.tabs.findIndex(y => y.id === x.id) + 1))}>
        {t('Close the ones to the right')}
      </button><button onclick={() => closeTabs([...app.tabs])}>{t('Close all tabs')}</button>
    {:else if menu.kind === 'node'}
      {const n = $derived(menu.node)}
      {const many = $derived(n ? chosen() : [])}
      {#if many.length > 1}
        <button onclick={() => many.forEach(openAll)}>{t('Connect to {0} selected', many.length)}</button>
        <button onclick={() => group(many)}>{t('Put into a new folder')}</button>
        <button onclick={() => remove(many)}>{t('Delete {0} selected', many.length)}<kbd>Del</kbd></button>
        <hr />
      {:else if n}
        <button onclick={() => openAll(n)}>{n.Kind === 'Folder' ? t('Connect to all inside') : t('Connect')}</button>
        {#if n.Kind === 'Ssh'}<button onclick={() => openFiles(n)}>{t('Open files only')}</button><button
            onclick={() => tunnels(n.Id)}
          >
            {t('Tunnels')}
          </button>{/if}
        <button onclick={() => edit(n)}>{n.Kind === 'Folder' ? t('Rename') : t('Edit')}</button><button
          onclick={() => duplicate(n)}
        >
          {t('Duplicate')}
        </button><button onclick={() => remove([n])}>{t('Delete')}</button>
        <hr />
      {/if}
      <button onclick={create}>{t('New session here')}</button><button onclick={createFolder}>
        {t('New folder here')}
      </button>
    {/if}
  </div>
{/if}
{#if dialog}<SessionDialog
    node={dialog.node}
    isNew={dialog.isNew}
    onclose={() => (dialog = null)}
    onsave={saved}
  />{/if}
{#if panel === 'settings'}<SettingsDialog onclose={() => (panel = null)} />
{:else if panel === 'import'}<ImportDialog onclose={() => (panel = null)} />
{:else if panel === 'tools'}<ToolsDialog onclose={() => (panel = null)} />
{:else if panel === 'snippets'}<SnippetDialog onclose={() => (panel = null)} run={runSnippet} />
{:else if panel === 'run'}<RunDialog onclose={() => (panel = null)} />
{:else if panel === 'palette'}<Palette {actions} onclose={() => (panel = null)} />
{:else if panel === 'tunnels'}<TunnelDialog from={carrier} onclose={() => (panel = null)} />{/if}
{#if view.now}<HistoryDialog place={view.now.place} path={view.now.path} onclose={() => (view.now = null)} />{/if}
<ConflictDialog />
{#if toasts.length}<div class="toasts" role="status">
    {#each toasts as x (x.id)}<div class={{ bad: x.bad }}>{x.text}</div>{/each}
  </div>{/if}
{#if asks.length}{#key asks[asks.length - 1]}<AskDialog ask={asks[asks.length - 1]} />{/key}{/if}

<style>
  :global(#app) {
    display: flex;
    flex-direction: column;
  }
  .top {
    display: flex;
    gap: 6px;
    padding: 7px 10px;
    background: var(--bar);
    border-bottom: 1px solid var(--line);
  }
  .top form {
    flex: 1;
    min-width: 120px;
    max-width: 520px;
    margin-left: 6px;
  }
  .icons {
    display: flex;
    margin-left: auto;
  }
  .icons .on {
    color: var(--teal);
  }
  .text {
    display: grid;
    justify-items: center;
    gap: 1px;
    padding: 2px 8px;
  }
  .text small {
    font-size: 11.5px;
    color: var(--soft);
  }
  .top > button,
  .top form {
    align-self: center;
  }
  @media (max-width: 1180px) {
    .text small {
      display: none;
    }
    .text {
      padding: 6px 7px;
    }
  }
  .dots {
    display: flex;
    gap: 7px;
    padding: 5px 10px;
  }
  .dots button {
    width: 17px;
    height: 17px;
    padding: 0;
    border-radius: 50%;
  }
  .away {
    z-index: 2;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 14px;
    background: var(--term);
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
    box-shadow: 0 6px 20px #0005;
    overflow-wrap: anywhere;
  }
  .toasts .bad {
    border-left-color: var(--red);
  }
  .hot,
  .hot:hover {
    background: #b45309 !important;
    color: #fff;
  }
  .warn {
    background: #9a3412;
    color: #fff;
    padding: 4px 8px 4px 14px;
    display: flex;
    align-items: center;
  }
  .news {
    background: var(--raise);
    color: inherit;
    border-bottom: 1px solid var(--line);
    gap: 8px;
  }
  .warn button {
    margin-left: auto;
    background: #fff2;
    color: #fff;
    padding: 2px 10px;
  }
  .news button {
    margin-left: 0;
    background: var(--line);
    color: inherit;
  }
  .news button:first-of-type {
    margin-left: auto;
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .alone > aside,
  .alone > .split {
    display: none;
  }
  .body.right {
    flex-direction: row-reverse;
  }
  aside {
    display: flex;
    flex-direction: column;
    flex: none;
  }
  .search {
    margin: 8px;
    width: auto;
  }
  .tree {
    flex: 1;
    overflow: auto;
    padding: 0 6px;
  }
  .carrying {
    cursor: grabbing;
  }
  .outside {
    box-shadow: inset 0 0 0 2px var(--teal);
    border-radius: 6px;
  }
  .tree > p,
  .start {
    padding: 6px 10px;
  }
  .start p {
    color: var(--dim);
    margin: 0 0 12px;
  }
  .count {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 3px 6px 3px 14px;
    color: var(--dim);
    font-size: 12.5px;
    border-top: 1px solid var(--line);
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
  main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--term);
  }
  .tabbar {
    display: flex;
    align-items: center;
    background: var(--bar);
    flex: none;
  }
  .tabbar > button {
    flex: none;
    padding: 5px 7px;
  }
  .tabs {
    display: flex;
    overflow-x: auto;
    scrollbar-width: none;
    min-width: 0;
  }
  .tabbar > .last {
    margin-left: auto;
  }
  .every {
    max-height: min(60vh, 520px);
    overflow-y: auto;
  }
  .every button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    max-width: 320px;
  }
  .every span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .every .now {
    background: var(--pick);
  }
  .tabs::-webkit-scrollbar {
    display: none;
  }
  .tab {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 4px 5px 5px 12px;
    max-width: 230px;
    color: var(--dim);
    border-radius: 7px 7px 0 0;
    margin-top: 4px;
    flex: none;
    border-top: 2px solid var(--mark);
  }
  .tab:hover,
  .seen {
    color: var(--ink);
  }
  .on {
    background: var(--term);
  }
  .out span {
    font-style: italic;
    opacity: 0.6;
  }
  .tab:focus-visible {
    outline-offset: -2px;
  }
  .tab span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .x {
    padding: 5px;
  }
  i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex: none;
    background: #d9a441;
  }
  i.idle {
    background: none;
    box-shadow: inset 0 0 0 1.5px var(--dim);
  }
  i.on {
    background: #4ade80;
  }
  i.off {
    background: #e06468;
  }
  .views {
    flex: 1;
    min-height: 0;
    display: grid;
    gap: 2px;
    background: var(--line);
    grid: 'a' minmax(0, 1fr) / minmax(0, 1fr);
  }
  .n2 {
    grid: 'a b' minmax(0, 1fr) / minmax(0, 1fr) minmax(0, 1fr);
  }
  .n4 {
    grid: 'a b' minmax(0, 1fr) 'c d' minmax(0, 1fr) / minmax(0, 1fr) minmax(0, 1fr);
  }
  .view {
    min-width: 0;
    min-height: 0;
    background: var(--term);
    border-top: 2px solid var(--mark);
  }
  .n1 .view {
    border-top: 0;
  }
  .focus {
    box-shadow: 0 0 0 2px var(--teal);
    z-index: 1;
  }
  .hide {
    visibility: hidden;
    pointer-events: none;
  }
  .blank {
    min-height: 0;
    background: var(--term);
  }
  h1 {
    font-size: 20px;
    font-weight: 600;
    margin: 0 0 8px;
  }
  .fatal {
    padding: 40px;
    user-select: text;
  }
  .fatal p {
    max-width: 70ch;
  }
</style>
