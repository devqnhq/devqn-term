<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import Icon from './Icon.svelte';
  import { t } from './i18n.svelte';

  // The eye that Edge draws goes away once the field loses the focus, and other systems have none
  let { value = $bindable(''), ...rest }: Omit<HTMLInputAttributes, 'type' | 'value'> & { value?: string } = $props();
  let shown = $state(false);
  const label = $derived(shown ? t('Hide the password') : t('Show the password'));
</script>

<span>
  <input {...rest} type={shown ? 'text' : 'password'} bind:value spellcheck="false" autocapitalize="off" />
  <button
    class="flat"
    type="button"
    title={label}
    aria-label={label}
    aria-pressed={shown}
    onmousedown={e => e.preventDefault()}
    onclick={() => (shown = !shown)}
  >
    <Icon name="eye" color={shown ? 'var(--teal)' : 'currentColor'} />
  </button>
</span>

<style>
  span {
    display: block;
    position: relative;
  }
  input {
    padding-right: 36px;
  }
  input::-ms-reveal {
    display: none;
  }
  button {
    position: absolute;
    right: 3px;
    top: 50%;
    transform: translateY(-50%);
    display: flex;
  }
</style>
