<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from '$lib/errors';
  import { showToast } from '$lib/stores/uiNotifications.svelte';
  import { handleAuthError } from '$lib/stores/gccSession.svelte';
  import GccPage from '$lib/components/gcc/GccPage.svelte';
  import Dialog from '$lib/components/gcc/Dialog.svelte';
  import Pager from '$lib/components/Pager.svelte';
  import ShortenDialog from '$lib/components/ShortenDialog.svelte';
  import { copyText } from '$lib/utils/clipboard';
  import { distinct, pageRows } from '$lib/paging';
  import { day, matches, money } from '$lib/components/gcc/format';
  import {
    LIST_LIMIT, NEXT_STATUS, addDays, canDeleteInvoice, canEditInvoice, dayOf, deleteInvoice, deleteTransaction, downloadInvoicePdf, financeSummary, getInvoice,
    getInvoicePublicLink, isLate, isManual, listCatalog, listClients, listInvoices, listTransactions, nextInvoiceNumber, saveInvoice, saveTransaction, setInvoiceStatus, today,
    type CatalogEntry, type Client, type Invoice, type InvoiceInput, type InvoiceItem, type InvoiceStatus, type Transaction, type TransactionInput
  } from '$lib/api/gcc';

  let page: GccPage;
  let tab = $state<'invoices' | 'transactions'>('invoices');
  let query = $state('');
  let status = $state('');
  let type = $state('');
  let category = $state('');
  let month = $state('');
  let pageNo = $state(1);
  let size = $state(10);
  let invoices = $state.raw<Invoice[]>([]);
  let transactions = $state.raw<Transaction[]>([]);
  let clients = $state.raw<Client[]>([]);
  let catalog = $state.raw<CatalogEntry[]>([]);
  let form = $state<InvoiceInput | null>(null);
  let savedItems = $state.raw<InvoiceItem[]>([]);
  let txForm = $state<TransactionInput | null>(null);
  let ask = $state.raw<{ title: string; body: string; action: string; danger?: boolean; run: () => Promise<unknown> } | null>(null);

  let share = $state.raw<{ destination: string; title: string } | null>(null);

  async function load() { [invoices, transactions, clients] = await Promise.all([listInvoices(), listTransactions(), listClients()]); }
  const sum = $derived(financeSummary(invoices, transactions));
  const shownInvoices = $derived(invoices.filter((i) => (!status || i.Status === status) && (!month || dayOf(i.IssueDate).startsWith(month)) && matches(query, i.Number, i.ClientName, t(`gcc.status.${i.Status}`))));
  const shownTx = $derived(transactions.filter((x) => (!type || x.Type === type) && (!category || x.Category === category) && (!month || dayOf(x.TransactionDate).startsWith(month)) && matches(query, x.Category, x.Description)));
  const invoiceRows = $derived(pageRows(shownInvoices, pageNo, size));
  const txRows = $derived(pageRows(shownTx, pageNo, size));
  const filtered = $derived(!!(query || month || (tab === 'invoices' ? status : type || category)));
  const tone = (s: InvoiceStatus) => ({ paid: 'good', sent: 'wait', approved: 'wait', overdue: 'bad' } as Record<string, string>)[s] ?? '';
  const newTotal = $derived(form ? form.items.reduce((n, i) => n + (i.qty || 0) * (i.unit_price || 0), 0) + savedItems.reduce((n, i) => n + Number(i.Total), 0) : 0);
  const hasItems = $derived(!!form && (form.items.length > 0 || savedItems.length > 0));

  function fail(e: unknown) { if (!handleAuthError(e)) showToast(errorText(e), 'error'); }
  // Loaded when the form opens; without it the description can still be typed.
  function loadCatalog() { listCatalog().then((c) => (catalog = c)).catch(fail); }
  /** Picking a catalog name fills in its price. */
  function pickItem(item: InvoiceInput['items'][number]) {
    const price = catalog.find((c) => c.name === item.description)?.price;
    if (price != null) item.unit_price = price;
  }
  async function copyLink(i: Invoice) {
    try {
      const link = await getInvoicePublicLink(i.ID);
      if (await copyText(link)) showToast(t('gcc.linkCopied'), 'success');
      else showToast(link, 'info');
    } catch (e) { fail(e); }
  }
  function newInvoice() {
    loadCatalog();
    savedItems = [];
    form = { id: null, number: nextInvoiceNumber(invoices), client_name: '', amount: 0, tax: 0, issue_date: today(), due_date: addDays(today(), 7), notes: '', items: [{ description: '', qty: 1, unit_price: 0 }] };
  }
  async function editInvoice(i: Invoice) {
    loadCatalog();
    try {
      const d = await getInvoice(i.ID), v = d.invoice;
      savedItems = d.items ?? [];
      form = { id: v.ID, number: v.Number, client_name: v.ClientName, amount: Number(v.Amount), tax: Number(v.Tax), issue_date: dayOf(v.IssueDate), due_date: dayOf(v.DueDate), notes: v.Notes, items: [] };
    } catch (e) { fail(e); }
  }
  async function submitInvoice() {
    // Reload even after an error: a partly saved invoice must show up in the list.
    try { await saveInvoice($state.snapshot(form!)); showToast(t('gcc.saved'), 'success'); } finally { await page.reload(); }
  }
  async function submitTx() { await saveTransaction($state.snapshot(txForm!)); showToast(t('gcc.saved'), 'success'); await page.reload(); }
  async function pdf(i: Invoice) {
    try {
      const path = await save({ defaultPath: `invoice-${i.Number.replace(/[^\w.-]/g, '-')}.pdf`, filters: [{ name: 'PDF', extensions: ['pdf'] }] });
      if (!path) return;
      await downloadInvoicePdf(i.ID, path);
      showToast(t('gcc.pdfSaved', { path }), 'success');
    } catch (e) { fail(e); }
  }
  async function shortLink(i: Invoice) {
    try { share = { destination: await getInvoicePublicLink(i.ID), title: `Invoice ${i.Number}` }; } catch (e) { fail(e); }
  }
  function askStatus(i: Invoice, s: InvoiceStatus) {
    ask = { title: `${i.Number}: ${t(`gcc.status.${s}`)}`, body: s === 'paid' ? t('gcc.paidBody', { total: money(i.Total) }) : s === 'cancelled' ? t('gcc.cancelledBody') : s === 'sent' ? t('gcc.sentBody') : t('gcc.statusBody'), action: t('gcc.setStatus', { s: t(`gcc.status.${s}`) }), danger: s === 'cancelled', run: () => setInvoiceStatus(i.ID, s) };
  }
</script>

<GccPage bind:this={page} title={t('nav.finance')} subtitle={t('gcc.financeSub')} {load}>
  {#snippet actions()}
    <button class="btn primary" onclick={() => (tab === 'invoices' ? newInvoice() : (txForm = { id: null, type: 'income', category: '', description: '', amount: 0, date: today() }))}>{t(tab === 'invoices' ? 'gcc.newInvoice' : 'gcc.newTx')}</button>
  {/snippet}

  <div class="panel tiles">
    <div><b>{money(sum.receivable)}</b><span class="soft">{t('gcc.receivable')}</span></div>
    <div><b>{sum.late}</b><span class="soft">{t('gcc.late')}</span></div>
    <div><b>{money(sum.income)}</b><span class="soft">{t('gcc.incomeMonth')}</span></div>
    <div><b>{money(sum.expense)}</b><span class="soft">{t('gcc.expenseMonth')}</span></div>
  </div>
  {#if sum.otherCurrency}<p class="soft">{t('gcc.otherCurrency', { n: sum.otherCurrency })}</p>{/if}

  <div class="bar" role="tablist">
    <button class="tab" role="tab" aria-selected={tab === 'invoices'} onclick={() => (tab = 'invoices')}>{t('gcc.invoices')} ({invoices.length})</button>
    <button class="tab" role="tab" aria-selected={tab === 'transactions'} onclick={() => (tab = 'transactions')}>{t('gcc.transactions')} ({transactions.length})</button>
    <input class="search grow" type="search" bind:value={query} placeholder={t('gcc.search')} aria-label={t('gcc.search')} />
  </div>

  <div class="bar">
    {#if tab === 'invoices'}
      <select bind:value={status} aria-label={t('gcc.statusCol')}><option value="">{t('list.allStatus')}</option>{#each Object.keys(NEXT_STATUS) as s (s)}<option value={s}>{t(`gcc.status.${s}`)}</option>{/each}</select>
    {:else}
      <select bind:value={type} aria-label={t('gcc.type')}><option value="">{t('list.allTypes')}</option><option value="income">{t('gcc.income')}</option><option value="expense">{t('gcc.expense')}</option></select>
      <select bind:value={category} aria-label={t('gcc.category')}><option value="">{t('list.allCategories')}</option>{#each distinct(transactions.map((x) => x.Category)) as v (v)}<option value={v}>{v}</option>{/each}</select>
    {/if}
    <input type="month" bind:value={month} aria-label={t('list.month')} />
  </div>

  <div class="panel scroll">
    {#if tab === 'invoices'}
      <table>
        <thead><tr><th>{t('gcc.number')}</th><th>{t('gcc.client')}</th><th>{t('gcc.due')}</th><th>{t('gcc.statusCol')}</th><th class="num">{t('gcc.total')}</th><th></th></tr></thead>
        <tbody>
          {#each invoiceRows as i (i.ID)}
            <tr>
              <td class="mono">{i.Number}</td><td>{i.ClientName}</td>
              <td>{day(i.DueDate)}{#if isLate(i)} <b>{t('gcc.isLate')}</b>{/if}</td>
              <td>{#if NEXT_STATUS[i.Status]?.length}<select aria-label={t('gcc.statusCol')} value={i.Status} onchange={(e) => { const s = e.currentTarget.value as InvoiceStatus; e.currentTarget.value = i.Status; askStatus(i, s); }}>
                {#each [i.Status, ...NEXT_STATUS[i.Status]] as s}<option value={s}>{t(`gcc.status.${s}`)}</option>{/each}</select>
                {:else}<span class="tag {tone(i.Status)}">{t(`gcc.status.${i.Status}`)}</span>{/if}</td>
              <td class="num">{money(i.Total)}</td>
              <td class="acts"><button class="link" onclick={() => pdf(i)}>PDF</button>
                <button class="link" onclick={() => copyLink(i)}>{t('gcc.copyLink')}</button>
                <button class="link" onclick={() => shortLink(i)}>{t('bit.invoiceLink')}</button>
                {#if canEditInvoice(i)}<button class="link" onclick={() => editInvoice(i)}>{t('gcc.edit')}</button>{/if}
                {#if canDeleteInvoice(i)}<button class="link danger" onclick={() => (ask = { title: t('gcc.deleteInvoice', { n: i.Number }), body: t('gcc.deleteInvoiceBody'), action: t('gcc.delete'), danger: true, run: () => deleteInvoice(i.ID) })}>{t('gcc.delete')}</button>{/if}</td>
            </tr>
          {:else}<tr><td colspan="6" class="soft">{t(filtered ? 'gcc.noMatch' : 'gcc.noInvoices')}</td></tr>{/each}
        </tbody>
      </table>
    {:else}
      <table>
        <thead><tr><th>{t('gcc.date')}</th><th>{t('gcc.category')}</th><th>{t('gcc.description')}</th><th class="num">{t('gcc.amount')}</th><th></th></tr></thead>
        <tbody>
          {#each txRows as x (x.ID)}
            <tr>
              <td>{day(x.TransactionDate)}</td><td><span class="tag {x.Type === 'income' ? 'good' : 'bad'}">{x.Category}</span></td><td>{x.Description || '-'}</td>
              <td class="num">{x.Type === 'expense' ? '-' : ''}{money(x.Amount, x.Currency)}</td>
              <td class="acts">{#if isManual(x)}<button class="link" onclick={() => (txForm = { id: x.ID, type: x.Type, category: x.Category, description: x.Description, amount: Number(x.Amount), date: dayOf(x.TransactionDate) })}>{t('gcc.edit')}</button>
                <button class="link danger" onclick={() => (ask = { title: t('gcc.deleteTx'), body: `${x.Category}, ${money(x.Amount, x.Currency)}, ${day(x.TransactionDate)}`, action: t('gcc.delete'), danger: true, run: () => deleteTransaction(x.ID) })}>{t('gcc.delete')}</button>
                {:else}<span class="soft">{t('gcc.automatic')}</span>{/if}</td>
            </tr>
          {:else}<tr><td colspan="5" class="soft">{t(filtered ? 'gcc.noMatch' : 'gcc.noTx')}</td></tr>{/each}
        </tbody>
      </table>
    {/if}
  </div>
  <Pager bind:page={pageNo} bind:size total={tab === 'invoices' ? shownInvoices.length : shownTx.length} key={tab + query + status + type + category + month} />
  {#if (tab === 'invoices' ? invoices : transactions).length >= LIST_LIMIT}<p class="soft">{t('gcc.limited', { n: LIST_LIMIT })}</p>{/if}

  {#if form}
    <Dialog title={form.id ? t('gcc.editInvoice', { n: form.number }) : t('gcc.newInvoice')} action={t('gcc.save')} submit={submitInvoice} onClose={() => (form = null)}>
      <div class="form">
        <label>{t('gcc.number')}<input bind:value={form.number} required /></label>
        <label>{t('gcc.client')}<input bind:value={form.client_name} list="gcc-clients" required /></label>
        <datalist id="gcc-clients">{#each clients.filter((c) => c.Status !== 'inactive') as c}<option value={c.Company || c.Name}></option>{/each}</datalist>
        <label>{t('gcc.issued')}<input type="date" bind:value={form.issue_date} required /></label>
        <label>{t('gcc.due')}<input type="date" bind:value={form.due_date} min={form.issue_date} required /></label>
        <div class="wide" style="display:grid;gap:8px">
          <div class="items soft" aria-hidden="true"><span>{t('gcc.items')}</span><span>{t('gcc.qty')}</span><span>{t('gcc.price')}</span><span></span></div>
          {#each savedItems as i}<div class="items"><span>{i.Description}</span><span class="num">{i.Qty}</span><span class="num">{money(i.UnitPrice)}</span><span></span></div>{/each}
          {#if savedItems.length}<span class="soft">{t('gcc.itemsLocked')}</span>{/if}
          {#each form.items as item, n}
            <div class="items">
              <input bind:value={item.description} list="gcc-catalog" oninput={() => pickItem(item)} placeholder={t('gcc.description')} aria-label={t('gcc.description')} required />
              <input type="number" min="1" step="1" bind:value={item.qty} aria-label={t('gcc.qty')} required />
              <input type="number" min="0" step="any" bind:value={item.unit_price} aria-label={t('gcc.price')} required />
              <button type="button" class="link danger" onclick={() => form!.items.splice(n, 1)}>{t('gcc.remove')}</button>
            </div>
          {/each}
          <datalist id="gcc-catalog">{#each catalog as c}<option value={c.name} label={`${t(`gcc.${c.kind}`)}${c.price != null ? ` · ${money(c.price)}` : ''}`}></option>{/each}</datalist>
          <div><button type="button" class="link" onclick={() => form!.items.push({ description: '', qty: 1, unit_price: 0 })}>{t('gcc.addItem')}</button></div>
        </div>
        {#if hasItems}<div><span class="soft">{t('gcc.subtotal')}</span><br /><b>{money(newTotal)}</b></div>
        {:else}<label>{t('gcc.amount')}<input type="number" min="1" step="any" bind:value={form.amount} required /></label>{/if}
        <label>{t('gcc.tax')}<input type="number" min="0" step="any" bind:value={form.tax} required />
          <button type="button" class="link" style="justify-self:start" onclick={() => (form!.tax = Math.round((hasItems ? newTotal : form!.amount) * 0.11))}>{t('gcc.tax11')}</button></label>
        <label class="wide">{t('gcc.notes')}<textarea rows="2" bind:value={form.notes}></textarea></label>
        <p class="wide"><span class="soft">{t('gcc.total')}</span> <b>{money((hasItems ? newTotal : form.amount || 0) + (form.tax || 0))}</b></p>
      </div>
    </Dialog>
  {/if}
  {#if txForm}
    <Dialog title={t(txForm.id ? 'gcc.editTx' : 'gcc.newTx')} action={t('gcc.save')} submit={submitTx} onClose={() => (txForm = null)}>
      <div class="form">
        <label>{t('gcc.type')}<select bind:value={txForm.type}><option value="income">{t('gcc.income')}</option><option value="expense">{t('gcc.expense')}</option></select></label>
        <label>{t('gcc.date')}<input type="date" bind:value={txForm.date} required /></label>
        <label>{t('gcc.category')}<input bind:value={txForm.category} list="gcc-cats" required /></label>
        <datalist id="gcc-cats">{#each new Set(transactions.map((x) => x.Category)) as c}<option value={c}></option>{/each}</datalist>
        <label>{t('gcc.amount')}<input type="number" min="1" step="any" bind:value={txForm.amount} required /></label>
        <label class="wide">{t('gcc.description')}<input bind:value={txForm.description} /></label>
      </div>
    </Dialog>
  {/if}
  {#if share}<ShortenDialog destination={share.destination} title={share.title} onClose={() => (share = null)} />{/if}
  {#if ask}
    <Dialog title={ask.title} action={ask.action} danger={ask.danger} submit={async () => { await ask!.run(); await page.reload(); }} onClose={() => (ask = null)}><p>{ask.body}</p></Dialog>
  {/if}
</GccPage>
