<script lang="ts">
  import type { Snippet } from 'svelte';
  import { onMount } from 'svelte';
  import { PageContainer, PageHeader } from '@cecepazhar/caui';
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from '$lib/errors';
  import { askSignIn, getGcc, handleAuthError, noteResult } from '$lib/stores/gccSession.svelte';
  import '$lib/components/gcc/gcc.css';

  /** `load` fetches the page's data; it runs on mount, on refresh, and after every change. */
  let { title, subtitle, load, actions, children }: { title: string; subtitle: string; load: () => Promise<void>; actions?: Snippet; children: Snippet } = $props();

  const gcc = getGcc();
  let phase = $state<'loading' | 'ready' | 'error'>('loading');
  let busy = $state(false);
  let error = $state('');

  export async function reload() {
    if (gcc.status === 'local') return;
    busy = true;
    try { await load(); phase = 'ready'; error = ''; noteResult(); }
    catch (e) { noteResult(e); if (!handleAuthError(e)) { error = errorText(e); if (phase === 'loading') phase = 'error'; } }
    busy = false;
  }
  onMount(reload);
</script>

<PageContainer class="p-6 max-w-7xl mx-auto">
  <div class="gcc">
    <PageHeader {title} {subtitle} accent="neutral">
      {#snippet actions()}
        {#if gcc.status !== 'local'}
          <button class="btn" onclick={reload} disabled={busy}>{busy ? t('gcc.loading') : t('gcc.refresh')}</button>
          {#if phase === 'ready'}{@render actionsSlot()}{/if}
        {/if}
      {/snippet}
    </PageHeader>
    {#if gcc.status === 'local'}
      <div class="panel empty"><p><b>{t('gcc.localTitle')}</b></p><p class="soft">{t('gcc.localBody')}</p><button class="btn primary" onclick={askSignIn}>{t('gcc.signIn')}</button></div>
    {:else}
      {#if error}<p class="alert" role="alert">{error}</p>{/if}
      {#if phase === 'ready'}{@render children()}
      {:else}<div class="panel empty soft">{phase === 'loading' ? t('gcc.loading') : t('gcc.failed')}</div>{/if}
    {/if}
  </div>
</PageContainer>

{#snippet actionsSlot()}{@render actions?.()}{/snippet}
