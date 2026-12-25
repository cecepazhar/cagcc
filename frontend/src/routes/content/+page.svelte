<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { showToast } from '$lib/stores/uiNotifications.svelte';
  import GccPage from '$lib/components/gcc/GccPage.svelte';
  import Dialog from '$lib/components/gcc/Dialog.svelte';
  import Pager from '$lib/components/Pager.svelte';
  import { distinct, pageRows } from '$lib/paging';
  import { day, matches } from '$lib/components/gcc/format';
  import { CONTENT_LIMIT, CONTENT_TYPES, dayOf, deleteContent, listContent, publishContent, saveContent, type ContentInput, type ContentPost } from '$lib/api/gcc';

  let page: GccPage;
  let posts = $state.raw<ContentPost[]>([]);
  let query = $state('');
  let status = $state('');
  let type = $state('');
  let pageNo = $state(1);
  let size = $state(10);
  let form = $state<ContentInput | null>(null);
  let published = $state(false);
  let ask = $state.raw<{ title: string; body: string; action: string; danger?: boolean; run: () => Promise<unknown> } | null>(null);
  const load = async () => { posts = await listContent(); };
  const shown = $derived(posts.filter((p) => (!status || p.Status === status) && (!type || p.ContentType === type) && matches(query, p.Title, p.Content)));
  const rows = $derived(pageRows(shown, pageNo, size));
  const label = (group: string, value: string) => { const key = `list.${group}.${value}`; const text = t(key); return text === key ? value : text; };

  function create() {
    published = false;
    form = { id: null, title: '', content: '', content_type: 'post', status: 'draft', scheduled_date: '' };
  }
  function edit(p: ContentPost) {
    // Only drafts and scheduled posts can change status here; publishing has its own button.
    published = p.Status !== 'draft' && p.Status !== 'scheduled';
    form = { id: p.ID, title: p.Title, content: p.Content, content_type: p.ContentType || 'post', status: published ? '' : (p.Status as 'draft' | 'scheduled'), scheduled_date: dayOf(p.ScheduledAt) };
  }
  async function submit() { await saveContent($state.snapshot(form!)); showToast(t('gcc.saved'), 'success'); await page.reload(); }
</script>

<GccPage bind:this={page} title={t('nav.content')} subtitle={t('gcc.contentSub')} {load}>
  {#snippet actions()}<button class="btn primary" onclick={create}>{t('list.newContent')}</button>{/snippet}
  <div class="bar">
    <input class="search" type="search" bind:value={query} placeholder={t('gcc.search')} aria-label={t('gcc.search')} />
    <select bind:value={status} aria-label={t('gcc.statusCol')}><option value="">{t('list.allStatus')}</option>{#each distinct(posts.map((p) => p.Status)) as v (v)}<option value={v}>{label('contentStatus', v)}</option>{/each}</select>
    <select bind:value={type} aria-label={t('gcc.type')}><option value="">{t('list.allTypes')}</option>{#each distinct(posts.map((p) => p.ContentType)) as v (v)}<option value={v}>{label('ctype', v)}</option>{/each}</select>
  </div>
  <div class="panel scroll"><table>
    <thead><tr><th>{t('gcc.titleCol')}</th><th>{t('gcc.type')}</th><th>{t('gcc.statusCol')}</th><th>{t('gcc.date')}</th><th></th></tr></thead>
    <tbody>
      {#each rows as p (p.ID)}
        <tr><td>{p.Title || '-'}</td><td>{label('ctype', p.ContentType)}</td><td>{label('contentStatus', p.Status)}</td><td>{day(p.PublishedAt ?? p.ScheduledAt ?? p.CreatedAt)}</td>
          <td class="acts"><button class="link" onclick={() => edit(p)}>{t('gcc.edit')}</button>
            {#if p.Status !== 'published'}<button class="link" onclick={() => (ask = { title: t('list.publishTitle', { n: p.Title }), body: t('list.publishBody'), action: t('list.publish'), run: () => publishContent(p.ID) })}>{t('list.publish')}</button>{/if}
            <button class="link danger" onclick={() => (ask = { title: t('list.deleteContent', { n: p.Title }), body: t('list.deleteContentBody'), action: t('gcc.delete'), danger: true, run: () => deleteContent(p.ID) })}>{t('gcc.delete')}</button></td></tr>
      {:else}<tr><td colspan="5" class="soft">{t(query || status || type ? 'gcc.noMatch' : 'gcc.noContent')}</td></tr>{/each}
    </tbody>
  </table></div>
  <Pager bind:page={pageNo} bind:size total={shown.length} key={query + status + type} />
  {#if posts.length >= CONTENT_LIMIT}<p class="soft">{t('gcc.limited', { n: CONTENT_LIMIT })}</p>{/if}

  {#if form}
    <Dialog title={t(form.id ? 'list.editContent' : 'list.newContent')} action={t('gcc.save')} {submit} onClose={() => (form = null)}>
      <div class="form">
        <label class="wide">{t('gcc.titleCol')}<input bind:value={form.title} required /></label>
        <label>{t('gcc.type')}<select bind:value={form.content_type}>{#each CONTENT_TYPES.includes(form.content_type) ? CONTENT_TYPES : [form.content_type, ...CONTENT_TYPES] as v (v)}<option value={v}>{label('ctype', v)}</option>{/each}</select></label>
        {#if !published}
          <label>{t('gcc.statusCol')}<select bind:value={form.status}><option value="draft">{t('list.contentStatus.draft')}</option><option value="scheduled">{t('list.contentStatus.scheduled')}</option></select></label>
          {#if form.status === 'scheduled'}<label>{t('list.schedule')}<input type="date" bind:value={form.scheduled_date} required /></label>{/if}
        {/if}
        <label class="wide">{t('list.body')}<textarea rows="8" bind:value={form.content}></textarea></label>
      </div>
    </Dialog>
  {/if}
  {#if ask}
    <Dialog title={ask.title} action={ask.action} danger={ask.danger} submit={async () => { await ask!.run(); await page.reload(); }} onClose={() => (ask = null)}><p>{ask.body}</p></Dialog>
  {/if}
</GccPage>
