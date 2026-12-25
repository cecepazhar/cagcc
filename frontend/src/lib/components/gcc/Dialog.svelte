<script lang="ts">
  import type { Snippet } from 'svelte';
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from '$lib/errors';
  import { handleAuthError } from '$lib/stores/gccSession.svelte';

  /** Modal form or confirmation. `submit` keeps the dialog open and shows the error when it throws. */
  let { title, action, danger = false, keepOpen = false, submit, onClose, children }: {
    title: string; action?: string; danger?: boolean; submit?: () => Promise<void>; keepOpen?: boolean; onClose: () => void; children: Snippet;
  } = $props();
  let el: HTMLDialogElement;
  let busy = $state(false);
  let error = $state('');
  $effect(() => { el.showModal(); });

  async function send(e: SubmitEvent) {
    e.preventDefault();
    if (busy || !submit) return;
    busy = true;
    error = '';
    try { await submit(); if (!keepOpen) onClose(); }
    catch (err) { if (!handleAuthError(err)) error = errorText(err); }
    busy = false;
  }
</script>

<dialog bind:this={el} oncancel={(e) => { if (busy) e.preventDefault(); }} onclose={onClose} aria-label={title}>
  <form onsubmit={send}>
    <h2>{title}</h2>
    {@render children()}
    {#if error}<p class="alert" role="alert" style="margin-top:14px">{error}</p>{/if}
    <div class="foot">
      <button type="button" class="btn" onclick={onClose} disabled={busy}>{submit ? t('gcc.cancel') : t('gcc.close')}</button>
      {#if submit}<button type="submit" class="btn {danger ? 'danger' : 'primary'}" disabled={busy}>{busy ? t('gcc.saving') : action}</button>{/if}
    </div>
  </form>
</dialog>
