<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import GccPage from '$lib/components/gcc/GccPage.svelte';
  import { day, money } from '$lib/components/gcc/format';
  import { financeSummary, isLate, listClients, listInvoices, listLicenses, listTransactions, type Client, type Invoice, type License, type Transaction } from '$lib/api/gcc';

  let invoices = $state.raw<Invoice[]>([]);
  let transactions = $state.raw<Transaction[]>([]);
  let clients = $state.raw<Client[]>([]);
  let licenses = $state.raw<License[]>([]);
  const load = async () => { [invoices, transactions, clients, licenses] = await Promise.all([listInvoices(), listTransactions(), listClients(), listLicenses()]); };
  const sum = $derived(financeSummary(invoices, transactions));
  const late = $derived(invoices.filter((i) => isLate(i)).sort((a, b) => a.DueDate.localeCompare(b.DueDate)).slice(0, 8));
</script>

<GccPage title={t('nav.dashboard')} subtitle={t('gcc.dashboardSub')} {load}>
  <div class="panel tiles">
    <div><b>{money(sum.receivable)}</b><span class="soft">{t('gcc.receivable')}</span></div>
    <div><b>{sum.late}</b><span class="soft">{t('gcc.late')}</span></div>
    <div><b>{money(sum.income)}</b><span class="soft">{t('gcc.incomeMonth')}</span></div>
    <div><b>{money(sum.expense)}</b><span class="soft">{t('gcc.expenseMonth')}</span></div>
    <div><b>{licenses.filter((l) => l.Status === 'active').length}</b><span class="soft">{t('gcc.activeLicenses')}</span></div>
    <div><b>{clients.filter((c) => c.Status !== 'inactive').length}</b><span class="soft">{t('gcc.activeClients')}</span></div>
  </div>
  {#if sum.otherCurrency}<p class="soft">{t('gcc.otherCurrency', { n: sum.otherCurrency })}</p>{/if}
  <section><p style="margin-bottom:8px"><b>{t('gcc.lateList')}</b></p>
    <div class="panel scroll"><table><tbody>
      {#each late as i (i.ID)}<tr><td class="mono">{i.Number}</td><td>{i.ClientName}</td><td>{day(i.DueDate)}</td><td class="num">{money(i.Total)}</td></tr>
      {:else}<tr><td class="soft">{t('gcc.noLate')}</td></tr>{/each}</tbody></table></div></section>
  <section><p style="margin-bottom:8px"><b>{t('gcc.latestTx')}</b></p>
    <div class="panel scroll"><table><tbody>
      {#each transactions.slice(0, 8) as x (x.ID)}<tr><td>{day(x.TransactionDate)}</td><td><span class="tag {x.Type === 'income' ? 'good' : 'bad'}">{x.Category}</span></td><td>{x.Description || '-'}</td><td class="num">{x.Type === 'expense' ? '-' : ''}{money(x.Amount, x.Currency)}</td></tr>
      {:else}<tr><td class="soft">{t('gcc.noTx')}</td></tr>{/each}</tbody></table></div></section>
</GccPage>
