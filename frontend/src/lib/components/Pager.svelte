<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { PAGE_SIZES, pageCount } from '$lib/paging';

  /** `key` holds the filters in use: when it changes, the list starts at page 1 again. */
  let { total, page = $bindable(1), size = $bindable(10), key = '' }: { total: number; page?: number; size?: number; key?: string } = $props();
  const pages = $derived(pageCount(total, size));
  const current = $derived(Math.min(page, pages));
  $effect(() => {
    void key;
    void size;
    page = 1;
  });
  const BTN = 'h-8 px-3 rounded-lg border border-neutral-300 dark:border-neutral-700 font-semibold disabled:opacity-40 enabled:hover:bg-neutral-100 dark:enabled:hover:bg-neutral-800';
</script>

{#if total > PAGE_SIZES[0]}
  <nav class="flex flex-wrap items-center justify-between gap-3 text-xs text-neutral-500 dark:text-neutral-400" aria-label={t('list.pagination')}>
    <span class="tabular-nums" aria-live="polite">{t('list.range', { from: (current - 1) * size + 1, to: Math.min(current * size, total), total })}</span>
    <div class="flex items-center gap-2">
      <div class="flex items-center gap-1.5"><span aria-hidden="true">{t('list.perPage')}</span>
        <select bind:value={size} aria-label={t('list.perPage')} class="h-8 rounded-lg border border-neutral-300 dark:border-neutral-700 bg-white dark:bg-neutral-900 px-2" style="width:auto;min-height:0;padding-block:0">
          {#each PAGE_SIZES as n (n)}<option value={n}>{n}</option>{/each}
        </select>
      </div>
      <button type="button" class={BTN} disabled={current <= 1} onclick={() => (page = current - 1)}>{t('list.prev')}</button>
      <span class="tabular-nums">{current} / {pages}</span>
      <button type="button" class={BTN} disabled={current >= pages} onclick={() => (page = current + 1)}>{t('list.next')}</button>
    </div>
  </nav>
{/if}
