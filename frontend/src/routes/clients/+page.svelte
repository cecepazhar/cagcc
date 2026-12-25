<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { showToast } from '$lib/stores/uiNotifications.svelte';
  import GccPage from '$lib/components/gcc/GccPage.svelte';
  import Dialog from '$lib/components/gcc/Dialog.svelte';
  import Pager from '$lib/components/Pager.svelte';
  import { pageRows } from '$lib/paging';
  import { matches } from '$lib/components/gcc/format';
  import { LIST_LIMIT, deactivateClient, listClients, saveClient, type Client, type ClientInput } from '$lib/api/gcc';

  let page: GccPage;
  let clients = $state.raw<Client[]>([]);
  let query = $state('');
  let status = $state('');
  let pageNo = $state(1);
  let size = $state(10);
  let form = $state<ClientInput | null>(null);
  let off = $state.raw<Client | null>(null);
  const load = async () => { clients = await listClients(); };
  const shown = $derived(clients.filter((c) => (!status || (c.Status === 'inactive') === (status === 'inactive')) && matches(query, c.Name, c.Company, c.Email, c.Phone)));
  const rows = $derived(pageRows(shown, pageNo, size));
  const edit = (c: Client) => (form = { id: c.ID, name: c.Name, email: c.Email, phone: c.Phone, company: c.Company, status: c.Status });
  async function submit() { try { await saveClient($state.snapshot(form!)); showToast(t('gcc.saved'), 'success'); } finally { await page.reload(); } }
</script>

<GccPage bind:this={page} title={t('nav.clients')} subtitle={t('gcc.clientsSub')} {load}>
  {#snippet actions()}<button class="btn primary" onclick={() => (form = { id: null, name: '', email: '', phone: '', company: '', status: 'active' })}>{t('gcc.newClient')}</button>{/snippet}
  <div class="bar"><input class="search" type="search" bind:value={query} placeholder={t('gcc.search')} aria-label={t('gcc.search')} />
    <select bind:value={status} aria-label={t('gcc.statusCol')}><option value="">{t('list.allStatus')}</option><option value="active">{t('gcc.active')}</option><option value="inactive">{t('gcc.inactive')}</option></select></div>
  <div class="panel scroll">
    <table>
      <thead><tr><th>{t('gcc.name')}</th><th>{t('gcc.company')}</th><th>Email</th><th>{t('gcc.phone')}</th><th>{t('gcc.statusCol')}</th><th></th></tr></thead>
      <tbody>
        {#each rows as c (c.ID)}
          <tr><td>{c.Name}</td><td>{c.Company || '-'}</td><td>{c.Email || '-'}</td><td>{c.Phone || '-'}</td>
            <td><span class="tag {c.Status === 'inactive' ? '' : 'good'}">{t(c.Status === 'inactive' ? 'gcc.inactive' : 'gcc.active')}</span></td>
            <td class="acts"><button class="link" onclick={() => edit(c)}>{t('gcc.edit')}</button>{#if c.Status !== 'inactive'}<button class="link danger" onclick={() => (off = c)}>{t('gcc.deactivate')}</button>{/if}</td></tr>
        {:else}<tr><td colspan="6" class="soft">{t(query || status ? 'gcc.noMatch' : 'gcc.noClients')}</td></tr>{/each}
      </tbody>
    </table>
  </div>
  <Pager bind:page={pageNo} bind:size total={shown.length} key={query + status} />
  {#if clients.length >= LIST_LIMIT}<p class="soft">{t('gcc.limited', { n: LIST_LIMIT })}</p>{/if}

  {#if form}
    <Dialog title={t(form.id ? 'gcc.editClient' : 'gcc.newClient')} action={t('gcc.save')} {submit} onClose={() => (form = null)}>
      <div class="form">
        <label>{t('gcc.name')}<input bind:value={form.name} required /></label>
        <label>{t('gcc.company')}<input bind:value={form.company} /></label>
        <label>Email<input type="email" bind:value={form.email} /></label>
        <label>{t('gcc.phone')}<input bind:value={form.phone} /></label>
        {#if form.id}<label>{t('gcc.statusCol')}<select bind:value={form.status}><option value="active">{t('gcc.active')}</option><option value="inactive">{t('gcc.inactive')}</option></select></label>{/if}
      </div>
    </Dialog>
  {/if}
  {#if off}
    <Dialog title={t('gcc.deactivateTitle', { n: off.Name })} action={t('gcc.deactivate')} danger submit={async () => { await deactivateClient(off!.ID); await page.reload(); }} onClose={() => (off = null)}><p>{t('gcc.deactivateBody')}</p></Dialog>
  {/if}
</GccPage>
