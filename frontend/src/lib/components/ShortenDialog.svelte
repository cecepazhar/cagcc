<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from '$lib/errors';
  import { showToast } from '$lib/stores/uiNotifications.svelte';
  import { bitLogin, bitLogout, bitStatus, shortenLink, type ShortLink } from '$lib/api/bitmyid';
  import { copyText } from '$lib/utils/clipboard';
  import Dialog from '$lib/components/gcc/Dialog.svelte';
  import '$lib/components/gcc/gcc.css';

  let { destination = '', title = '', onClose }: { destination?: string; title?: string; onClose: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let target = $state(destination);
  let slug = $state('');
  let email = $state('');
  let password = $state('');
  let account = $state<string | null>(null);
  let ready = $state(false);
  let result = $state.raw<ShortLink | null>(null);
  let problem = $state('');

  onMount(async () => {
    try { account = (await bitStatus()).email; } catch (e) { problem = errorText(e); }
    ready = true;
  });

  async function copy(url: string) {
    showToast((await copyText(url)) ? t('bit.copied') : t('bit.copyFailed'), 'info');
  }
  async function submit() {
    problem = '';
    if (!account) {
      account = (await bitLogin(email, password)).email;
      password = '';
      return;
    }
    try {
      result = await shortenLink(target, slug.trim() || null, title);
    } catch (e) {
      // An expired session sends the user back to the sign-in fields.
      account = (await bitStatus()).email;
      throw e;
    }
    await copy(result.url);
  }
  async function signOut() {
    try { await bitLogout(); account = null; } catch (e) { problem = errorText(e); }
  }
</script>

<div class="gcc">
  <Dialog title={t('bit.title')} action={account ? t('bit.shorten') : t('bit.signIn')} submit={ready && !result ? submit : undefined} keepOpen {onClose}>
    {#if !ready}
      <p class="soft">{t('gcc.loading')}</p>
    {:else if result}
      <div style="display:grid;gap:10px">
        <div class="bar"><span class="mono">{result.url}</span><button type="button" class="btn end" onclick={() => copy(result!.url)}>{t('gcc.copy')}</button></div>
        {#if result.reused}<p class="soft">{t('bit.reused')}</p>{/if}
      </div>
    {:else if !account}
      <div class="form">
        <p class="wide soft">{t('bit.signInHint')}</p>
        <label class="wide">{t('gcc.email')}<input type="email" bind:value={email} autocomplete="username" required /></label>
        <label class="wide">Password<input type="password" bind:value={password} autocomplete="current-password" required /></label>
      </div>
    {:else}
      <div class="form">
        <label class="wide">{t('bit.destination')}<input type="url" bind:value={target} placeholder="https://" readonly={!!destination} required /></label>
        <label class="wide">{t('bit.name')}<input bind:value={slug} maxlength="50" placeholder={t('bit.random')} /></label>
        {#if destination}<p class="wide soft">{t('bit.publicNote')}</p>{/if}
        <p class="wide soft">{t('bit.signedInAs', { email: account })} <button type="button" class="link" onclick={signOut}>{t('bit.signOut')}</button></p>
      </div>
    {/if}
    {#if problem}<p class="alert" role="alert">{problem}</p>{/if}
  </Dialog>
</div>
