<script lang="ts">
  import Modal from './Modal.svelte';
  import { focused, fold } from './state.svelte';
  import { t } from './i18n.svelte';
  import type { KeePassItem } from './keepass.svelte';

  let { items, onclose, onpick }: { items: KeePassItem[]; onclose: () => void; onpick: (i: KeePassItem) => void } =
    $props();
  let search = $state('');
  const found = $derived.by(() => {
    const words = fold(search).split(/\s+/).filter(Boolean);
    return items.filter(i => words.every(w => fold(`${i.title} ${i.user} ${i.group}`).includes(w)));
  });
</script>

<Modal title={t('Choose a KeePass entry')} width={480} {onclose}>
  <form
    onsubmit={e => {
      e.preventDefault();
      // Enter takes the entry only if there is no doubt which one
      if (found.length === 1) onpick(found[0]);
    }}
  >
    <input
      bind:value={search}
      {@attach focused}
      placeholder={t('Search KeePass')}
      aria-label={t('Search KeePass')}
      spellcheck="false"
    />
  </form>
  <div class="list">
    {#each found as i (i.id)}
      <button type="button" class="flat" onclick={() => onpick(i)}>
        <b>{i.title || t('No title')}</b>
        <span>{[i.user, i.group].filter(Boolean).join(' · ')}</span>
      </button>
    {:else}<p>{t('Nothing found.')}</p>{/each}
  </div>
  <div class="actions"><button type="button" onclick={onclose}>{t('Cancel')}</button></div>
</Modal>

<style>
  .list {
    height: 45vh;
    overflow: auto;
    margin: 10px 0;
  }
  .list button {
    display: block;
    width: 100%;
    text-align: left;
    overflow-wrap: anywhere;
  }
  b {
    display: block;
    font-weight: 500;
  }
  span,
  p {
    color: var(--soft);
  }
</style>
