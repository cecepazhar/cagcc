<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { showToast } from '$lib/stores/uiNotifications.svelte';
  import GccPage from '$lib/components/gcc/GccPage.svelte';
  import Dialog from '$lib/components/gcc/Dialog.svelte';
  import Pager from '$lib/components/Pager.svelte';
  import { pageRows } from '$lib/paging';
  import { day, matches, money } from '$lib/components/gcc/format';
  import { LIST_LIMIT, PRIORITIES, PROJECT_STATUSES, archiveProject, dayOf, listClients, listProjects, saveProject, type Client, type Project, type ProjectInput } from '$lib/api/gcc';

  let page: GccPage;
  let projects = $state.raw<Project[]>([]);
  let clients = $state.raw<Client[]>([]);
  let query = $state('');
  let status = $state('');
  let priority = $state('');
  let pageNo = $state(1);
  let size = $state(10);
  let form = $state<ProjectInput | null>(null);
  let archive = $state.raw<Project | null>(null);
  const load = async () => { [projects, clients] = await Promise.all([listProjects(), listClients()]); };
  const clientName = (id: string | null) => { const c = clients.find((x) => x.ID === id); return c ? c.Company || c.Name : '-'; };
  // Archived projects only show when asked for.
  const shown = $derived(projects.filter((p) => (status ? p.Status === status : p.Status !== 'archived') && (!priority || p.Priority === priority) && matches(query, p.Name, p.Description, clientName(p.ClientID))));
  const rows = $derived(pageRows(shown, pageNo, size));
  const label = (group: string, value: string) => { const key = `list.${group}.${value}`; const text = t(key); return text === key ? value : text; };
  /** Keeps a value this app does not know selectable, so saving does not change it. */
  const options = (known: string[], value: string) => (known.includes(value) ? known : [value, ...known]);

  function create() {
    form = { id: null, name: '', description: '', status: 'plan', priority: 'medium', client_id: null, start_date: '', end_date: '', contract_value: null, currency: 'IDR' };
  }
  function edit(p: Project) {
    form = { id: p.ID, name: p.Name, description: p.Description, status: p.Status, priority: p.Priority, client_id: p.ClientID, start_date: dayOf(p.StartDate), end_date: dayOf(p.EndDate), contract_value: p.ContractValue ? Number(p.ContractValue) : null, currency: p.Currency || 'IDR' };
  }
  async function submit() {
    const warning = await saveProject($state.snapshot(form!));
    showToast(warning ?? t('gcc.saved'), warning ? 'error' : 'success');
    await page.reload();
  }
</script>

<GccPage bind:this={page} title={t('nav.projects')} subtitle={t('gcc.projectsSub')} {load}>
  {#snippet actions()}<button class="btn primary" onclick={create}>{t('list.newProject')}</button>{/snippet}
  <div class="bar">
    <input class="search" type="search" bind:value={query} placeholder={t('gcc.search')} aria-label={t('gcc.search')} />
    <select bind:value={status} aria-label={t('gcc.statusCol')}><option value="">{t('list.allStatus')}</option>{#each PROJECT_STATUSES as v (v)}<option value={v}>{label('projStatus', v)}</option>{/each}</select>
    <select bind:value={priority} aria-label={t('list.priorityCol')}><option value="">{t('list.allPriorities')}</option>{#each PRIORITIES as v (v)}<option value={v}>{label('prio', v)}</option>{/each}</select>
  </div>
  <div class="panel scroll"><table>
    <thead><tr><th>{t('gcc.name')}</th><th>{t('gcc.client')}</th><th>{t('gcc.statusCol')}</th><th>{t('list.priorityCol')}</th><th>{t('gcc.ends')}</th><th class="num">{t('gcc.contract')}</th><th></th></tr></thead>
    <tbody>
      {#each rows as p (p.ID)}
        <tr><td>{p.Name}</td><td>{clientName(p.ClientID)}</td><td>{label('projStatus', p.Status)}</td><td>{label('prio', p.Priority)}</td><td>{day(p.EndDate)}</td><td class="num">{p.ContractValue ? money(p.ContractValue, p.Currency) : '-'}</td>
          <td class="acts"><button class="link" onclick={() => edit(p)}>{t('gcc.edit')}</button>{#if p.Status !== 'archived'}<button class="link danger" onclick={() => (archive = p)}>{t('list.archive')}</button>{/if}</td></tr>
      {:else}<tr><td colspan="7" class="soft">{t(query || status || priority ? 'gcc.noMatch' : 'gcc.noProjects')}</td></tr>{/each}
    </tbody>
  </table></div>
  <Pager bind:page={pageNo} bind:size total={shown.length} key={query + status + priority} />
  {#if projects.length >= LIST_LIMIT}<p class="soft">{t('gcc.limited', { n: LIST_LIMIT })}</p>{/if}

  {#if form}
    <Dialog title={t(form.id ? 'list.editProject' : 'list.newProject')} action={t('gcc.save')} {submit} onClose={() => (form = null)}>
      <div class="form">
        <label class="wide">{t('gcc.name')}<input bind:value={form.name} required /></label>
        <label>{t('gcc.client')}<select bind:value={form.client_id}><option value={null}>-</option>
          {#if form.client_id && !clients.some((c) => c.ID === form!.client_id)}<option value={form.client_id}>{form.client_id}</option>{/if}
          {#each clients as c (c.ID)}<option value={c.ID}>{c.Company || c.Name}</option>{/each}</select></label>
        <label>{t('gcc.statusCol')}<select bind:value={form.status}>{#each options(PROJECT_STATUSES, form.status) as v (v)}<option value={v}>{label('projStatus', v)}</option>{/each}</select></label>
        <label>{t('list.priorityCol')}<select bind:value={form.priority}>{#each options(PRIORITIES, form.priority) as v (v)}<option value={v}>{label('prio', v)}</option>{/each}</select></label>
        <label>{t('list.start')}<input type="date" bind:value={form.start_date} /></label>
        <label>{t('gcc.ends')}<input type="date" bind:value={form.end_date} min={form.start_date} /></label>
        <label>{t('gcc.contract')}<input type="number" min="0" step="any" bind:value={form.contract_value} /></label>
        <label>{t('gcc.currency')}<select bind:value={form.currency}>{#each options(['IDR', 'USD'], form.currency) as v (v)}<option>{v}</option>{/each}</select></label>
        <label class="wide">{t('gcc.description')}<textarea rows="3" bind:value={form.description}></textarea></label>
      </div>
    </Dialog>
  {/if}
  {#if archive}
    <Dialog title={t('list.archiveTitle', { n: archive.Name })} action={t('list.archive')} danger submit={async () => { await archiveProject(archive!.ID); await page.reload(); }} onClose={() => (archive = null)}><p>{t('list.archiveBody')}</p></Dialog>
  {/if}
</GccPage>
