<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import GccPage from '$lib/components/gcc/GccPage.svelte';
  import { day } from '$lib/components/gcc/format';
  import { listContent, type ContentPost } from '$lib/api/gcc';
  let posts = $state.raw<ContentPost[]>([]);
  const load = async () => { posts = await listContent(); };
</script>

<GccPage title={t('nav.content')} subtitle={t('gcc.contentSub')} {load}>
  <div class="panel scroll"><table>
    <thead><tr><th>{t('gcc.titleCol')}</th><th>{t('gcc.type')}</th><th>{t('gcc.statusCol')}</th><th>{t('gcc.date')}</th></tr></thead>
    <tbody>{#each posts as p (p.ID)}<tr><td>{p.Title || '-'}</td><td>{p.ContentType}</td><td>{p.Status}</td><td>{day(p.PublishedAt ?? p.ScheduledAt ?? p.CreatedAt)}</td></tr>
      {:else}<tr><td colspan="4" class="soft">{t('gcc.noContent')}</td></tr>{/each}</tbody></table></div>
</GccPage>
