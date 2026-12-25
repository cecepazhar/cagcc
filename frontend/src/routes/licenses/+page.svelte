<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from '$lib/errors';
  import { showToast } from '$lib/stores/uiNotifications.svelte';
  import GccPage from '$lib/components/gcc/GccPage.svelte';
  import Dialog from '$lib/components/gcc/Dialog.svelte';
  import Pager from '$lib/components/Pager.svelte';
  import { distinct, pageRows } from '$lib/paging';
  import { day, matches } from '$lib/components/gcc/format';
  import { LIST_LIMIT, issueLicense, listLicenses, resendLicense, revokeLicense, today, type IssuedLicense, type License, type LicenseInput } from '$lib/api/gcc';

  // What the server can issue by hand today; any other product is refused there.
  const PRODUCTS = [['CATERM', 'CATerm'], ['CAMARK', 'CAMark'], ['CASHELL', 'CAShell'], ['CALAKON', 'CALakon Pro'], ['CASTUDIO', 'CAStudio Pro'], ['CASTUDIO_CALAKON', 'CAStudio Pro + CALakon Pro'], ['FOUNDER', 'Founder All-Package']];
  let page: GccPage;
  let licenses = $state.raw<License[]>([]);
  let query = $state('');
  let product = $state('');
  let status = $state('');
  let pageNo = $state(1);
  let size = $state(10);
  let form = $state<LicenseInput | null>(null);
  let issued = $state.raw<IssuedLicense | null>(null);
  let revoke = $state.raw<License | null>(null);
  let resend = $state.raw<License | null>(null);
  let reason = $state('');
  const load = async () => { licenses = await listLicenses(); };
  const shown = $derived(licenses.filter((l) => (!product || l.ProductSKU === product) && (!status || validity(l) === status) && matches(query, l.LicenseKey, l.ProductSKU, l.CustomerName, l.CustomerEmail, l.ChannelOrderID)));
  const rows = $derived(pageRows(shown, pageNo, size));
  const expired = (l: License) => !!l.ExpiresAt && Date.parse(l.ExpiresAt) < Date.now();
  const validity = (l: License) => (l.Status === 'revoked' ? 'revoked' : expired(l) ? 'expired' : 'active');

  function open() {
    // One order number per form: sending it twice returns the same licence instead of a second one.
    const order = `MANUAL-${today().replaceAll('-', '')}-${crypto.randomUUID().slice(0, 6).toUpperCase()}`;
    form = { product_sku: 'CATERM', plan_tier: 'lifetime', customer_name: '', customer_email: '', customer_phone: '', channel: 'manual', channel_order_id: order, net_amount: 0, currency: 'IDR', notes: '' };
  }
  async function submit() { issued = await issueLicense($state.snapshot(form!)); await page.reload(); }
  async function copy(text: string) {
    try { await navigator.clipboard.writeText(text); showToast(t('gcc.copied'), 'success'); } catch (e) { showToast(errorText(e), 'error'); }
  }
</script>

<GccPage bind:this={page} title={t('nav.licenses')} subtitle={t('gcc.licensesSub')} {load}>
  {#snippet actions()}<button class="btn primary" onclick={open}>{t('gcc.issue')}</button>{/snippet}
  <div class="bar"><input class="search" type="search" bind:value={query} placeholder={t('gcc.search')} aria-label={t('gcc.search')} />
    <select bind:value={product} aria-label={t('gcc.product')}><option value="">{t('list.allProducts')}</option>{#each distinct(licenses.map((l) => l.ProductSKU)) as v (v)}<option value={v}>{v}</option>{/each}</select>
    <select bind:value={status} aria-label={t('gcc.statusCol')}><option value="">{t('list.allStatus')}</option>{#each ['active', 'expired', 'revoked'] as v (v)}<option value={v}>{t(`gcc.lic.${v}`)}</option>{/each}</select></div>
  <div class="panel scroll">
    <table>
      <thead><tr><th>{t('gcc.licenseKey')}</th><th>{t('gcc.product')}</th><th>{t('gcc.customer')}</th><th>{t('gcc.order')}</th><th>{t('gcc.validUntil')}</th><th>{t('gcc.statusCol')}</th><th></th></tr></thead>
      <tbody>
        {#each rows as l (l.ID)}
          <tr><td class="mono">{l.LicenseKey}</td><td>{l.ProductSKU || '-'}<br /><span class="soft">{l.PlanTier}</span></td><td>{l.CustomerName || '-'}<br /><span class="soft">{l.CustomerEmail}</span></td>
            <td>{l.SourceChannel}<br /><span class="soft">{l.ChannelOrderID}</span></td><td>{l.ExpiresAt ? day(l.ExpiresAt) : t('gcc.forever')}</td>
            <td><span class="tag {{ active: 'good', expired: 'wait', revoked: 'bad' }[validity(l)]}">{t(`gcc.lic.${validity(l)}`)}</span></td>
            <td class="acts"><button class="link" onclick={() => copy(l.LicenseKey)}>{t('gcc.copy')}</button>
              {#if l.Status !== 'revoked'}<button class="link" onclick={() => (resend = l)}>{t('gcc.resend')}</button><button class="link danger" onclick={() => { reason = ''; revoke = l; }}>{t('gcc.revoke')}</button>{/if}</td></tr>
        {:else}<tr><td colspan="7" class="soft">{t(query || product || status ? 'gcc.noMatch' : 'gcc.noLicenses')}</td></tr>{/each}
      </tbody>
    </table>
  </div>
  <Pager bind:page={pageNo} bind:size total={shown.length} key={query + product + status} />
  {#if licenses.length >= LIST_LIMIT}<p class="soft">{t('gcc.limited', { n: LIST_LIMIT })}</p>{/if}

  {#if form}
    <Dialog title={t('gcc.issue')} action={t('gcc.issue')} {submit} onClose={() => (form = null)}>
      <div class="form">
        <label>{t('gcc.product')}<select bind:value={form.product_sku}>{#each PRODUCTS as [v, n]}<option value={v}>{n}</option>{/each}</select></label>
        {#if form.product_sku !== 'FOUNDER'}<label>{t('gcc.term')}<select bind:value={form.plan_tier}>{#each ['lifetime', 'annual', 'monthly'] as p}<option value={p}>{t(`gcc.plan.${p}`)}</option>{/each}</select></label>{/if}
        <label>{t('gcc.customer')}<input bind:value={form.customer_name} required /></label>
        <label>Email<input type="email" bind:value={form.customer_email} required /></label>
        <label>{t('gcc.phone')}<input bind:value={form.customer_phone} /></label>
        <label>{t('gcc.channel')}<select bind:value={form.channel}><option value="manual">Manual</option><option value="shopee">Shopee</option><option value="mayar">Mayar</option></select></label>
        <label>{t('gcc.order')}<input bind:value={form.channel_order_id} maxlength="100" required /></label>
        <label>{t('gcc.net')}<input type="number" min="0" step="any" bind:value={form.net_amount} required /></label>
        <label>{t('gcc.currency')}<select bind:value={form.currency}><option>IDR</option><option>USD</option></select></label>
        <label class="wide">{t('gcc.notes')}<input bind:value={form.notes} /></label>
        <p class="wide soft">{t('gcc.issueNote')}</p>
      </div>
    </Dialog>
  {/if}
  {#if issued}
    <Dialog title={t(issued.already_processed ? 'gcc.issuedBefore' : 'gcc.issuedOk')} onClose={() => (issued = null)}>
      <div style="display:grid;gap:12px">
        <div class="bar"><span class="mono">{issued.license_key}</span><button type="button" class="btn end" onclick={() => copy(issued!.license_key)}>{t('gcc.copy')}</button></div>
        {#if issued.member_account?.initial_password}
          <div class="bar"><span>{t('gcc.initialPassword')} <span class="mono">{issued.member_account.initial_password}</span></span><button type="button" class="btn end" onclick={() => copy(issued!.member_account!.initial_password!)}>{t('gcc.copy')}</button></div>
          <p class="soft">{t('gcc.onceOnly', { url: issued.member_account.login_url })}</p>
        {/if}
        {#each [issued.member_account_error, issued.pro_bridge_error].filter(Boolean) as e}<p class="alert">{e}</p>{/each}
      </div>
    </Dialog>
  {/if}
  {#if resend}
    <Dialog title={t('gcc.resendTitle')} action={t('gcc.resend')} submit={async () => { await resendLicense(resend!.ID); showToast(t('gcc.resent'), 'success'); }} onClose={() => (resend = null)}><p>{t('gcc.resendBody', { n: resend.CustomerName || resend.CustomerEmail })}</p></Dialog>
  {/if}
  {#if revoke}
    <Dialog title={t('gcc.revokeTitle')} action={t('gcc.revoke')} danger submit={async () => { await revokeLicense(revoke!.ID, reason); await page.reload(); }} onClose={() => (revoke = null)}>
      <p style="margin-bottom:12px"><span class="mono">{revoke.LicenseKey}</span><br />{t('gcc.revokeBody', { n: revoke.CustomerName || revoke.CustomerEmail })}</p>
      <label>{t('gcc.reason')}<input bind:value={reason} required /></label>
    </Dialog>
  {/if}
</GccPage>
