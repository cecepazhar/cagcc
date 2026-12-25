<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import Logo from './Logo.svelte';
  import { APP_VERSION } from '$lib/appInfo';
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from '$lib/errors';
  import { gccLogin, gccLogin2fa } from '$lib/api/gcc';
  import { signedIn, useLocally } from '$lib/stores/gccSession.svelte';
  import { showToast } from '$lib/stores/uiNotifications.svelte';

  let email = $state('');
  let password = $state('');
  let remember = $state(true);
  let showPassword = $state(false);
  let isLoading = $state(false);
  let errorMsg = $state('');

  let twoFactorUser = $state('');
  let code = $state('');

  onMount(() => { email = localStorage.getItem('cagcc_last_email') ?? ''; });

  /** Local data is encrypted with a key on this device; it has to be open before anything is stored. */
  const openVault = () => invoke('auto_unlock_vault');

  async function handleLogin(e: Event) {
    e.preventDefault();
    if (isLoading) return;
    errorMsg = '';
    isLoading = true;
    try {
      await openVault();
      // Only the GCC server decides. There is deliberately no fallback here.
      const r = twoFactorUser ? await gccLogin2fa(twoFactorUser, code, remember) : await gccLogin(email.trim(), password, remember);
      if (r.state === 'two_factor') { twoFactorUser = r.user_id; return; }
      localStorage.setItem('cagcc_last_email', email.trim());
      if (remember && !r.remembered) showToast(t('gcc.notRemembered'), 'info');
      signedIn(r.user);
    } catch (err) {
      errorMsg = errorText(err);
      code = '';
    } finally {
      isLoading = false;
    }
  }

  async function openLocally() {
    try { await openVault(); useLocally(); } catch (err) { errorMsg = errorText(err); }
  }

  function startDragging(e: MouseEvent) {
    const target = e.target as HTMLElement | null;
    if (target?.closest('button, input, textarea, a, select, [role="button"], .no-drag')) {
      return;
    }
    invoke('window_start_dragging').catch(() => {});
  }

  function minimizeWindow() {
    invoke('window_minimize').catch(() => {});
  }

  function maximizeWindow() {
    invoke('window_maximize').catch(() => {});
  }

  function closeWindow() {
    invoke('window_close').catch(() => {});
  }
</script>

<div
  class="fixed inset-0 z-50 flex flex-col justify-between bg-[#080b11] text-slate-100 select-none font-sans overflow-hidden"
  data-tauri-drag-region
  onmousedown={startDragging}
>
  <!-- Window Drag Header with Controls -->
  <header
    class="min-h-[2.75rem] h-11 flex items-center justify-between px-3 shrink-0 cursor-default"
    data-tauri-drag-region
  >
    <div class="flex items-center gap-2 pl-1" data-tauri-drag-region>
      <Logo size={20} />
      <span class="text-xs font-bold tracking-wider text-slate-300 uppercase">CAGCC</span>
      <span class="text-[10px] px-1.5 py-0.5 rounded bg-emerald-500/10 text-emerald-400 font-mono border border-emerald-500/20">v{APP_VERSION}</span>
    </div>

    <!-- Window Controls -->
    <div class="flex items-center gap-1 no-drag">
      <button
        type="button"
        onclick={minimizeWindow}
        class="w-7 h-7 flex items-center justify-center rounded-md hover:bg-white/10 text-slate-400 hover:text-white transition-colors"
        title="Minimize"
      >
        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <line x1="5" y1="12" x2="19" y2="12" />
        </svg>
      </button>
      <button
        type="button"
        onclick={maximizeWindow}
        class="w-7 h-7 flex items-center justify-center rounded-md hover:bg-white/10 text-slate-400 hover:text-white transition-colors"
        title="Maximize"
      >
        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <rect x="3" y="3" width="18" height="18" rx="2" ry="2" />
        </svg>
      </button>
      <button
        type="button"
        onclick={closeWindow}
        class="w-7 h-7 flex items-center justify-center rounded-md hover:bg-rose-500/20 text-slate-400 hover:text-rose-400 transition-colors"
        title="Close"
      >
        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <line x1="18" y1="6" x2="6" y2="18" />
          <line x1="6" y1="6" x2="18" y2="18" />
        </svg>
      </button>
    </div>
  </header>

  <!-- Glow and grid ambient backdrop -->
  <div class="absolute inset-0 pointer-events-none -z-10 flex items-center justify-center">
    <div class="w-[500px] h-[500px] bg-emerald-600/10 rounded-full blur-[140px] absolute -top-20"></div>
    <div class="w-[450px] h-[450px] bg-blue-600/10 rounded-full blur-[140px] absolute -bottom-20"></div>
    <div class="absolute inset-0 bg-[linear-gradient(to_right,#1e293b0f_1px,transparent_1px),linear-gradient(to_bottom,#1e293b0f_1px,transparent_1px)] bg-[size:32px_32px]"></div>
  </div>

  <!-- Center Login Card -->
  <div class="flex-1 flex items-center justify-center p-6">
    <div class="w-full max-w-sm no-drag">
      <!-- Brand Icon & Headings -->
      <div class="text-center mb-8">
        <div class="inline-flex items-center justify-center p-3 rounded-2xl bg-gradient-to-br from-slate-900 to-slate-950 border border-slate-800 shadow-2xl shadow-emerald-500/10 mb-4 ring-1 ring-white/10">
          <Logo size={48} />
        </div>
        <h1 class="text-2xl font-black tracking-tight text-white flex items-center justify-center gap-1.5">
          Global Command Center
        </h1>
        <p class="text-xs text-slate-400 mt-1 font-medium tracking-wide">
          {t('gcc.tagline')}
        </p>
      </div>

      <!-- Login Form Card -->
      <div class="bg-slate-900/80 backdrop-blur-xl border border-slate-800/80 rounded-2xl p-6 sm:p-7 shadow-2xl relative overflow-hidden">
        {#if errorMsg}
          <div class="mb-5 p-3 rounded-xl bg-rose-500/10 border border-rose-500/20 text-rose-300 text-xs flex items-center gap-2">
            <svg class="w-4 h-4 shrink-0 text-rose-400" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <circle cx="12" cy="12" r="10" stroke-width="2" />
              <line x1="12" y1="8" x2="12" y2="12" stroke-width="2" />
              <line x1="12" y1="16" x2="12.01" y2="16" stroke-width="2" />
            </svg>
            <span>{errorMsg}</span>
          </div>
        {/if}

        <form onsubmit={handleLogin} class="space-y-4">
          {#if twoFactorUser}
            <div>
              <label for="login-code" class="block text-[11px] font-semibold text-slate-300 uppercase tracking-wider mb-1.5">{t('gcc.code2fa')}</label>
              <input id="login-code" bind:value={code} inputmode="numeric" autocomplete="one-time-code" required
                class="w-full px-3.5 py-2.5 bg-slate-950/60 border border-slate-800 rounded-xl text-sm text-white focus:outline-none focus:border-emerald-500 focus:ring-1 focus:ring-emerald-500 font-mono tracking-widest" />
              <button type="button" class="mt-2 text-xs text-slate-400 hover:text-slate-200 underline" onclick={() => { twoFactorUser = ''; code = ''; password = ''; }}>{t('gcc.otherAccount')}</button>
            </div>
          {:else}
          <!-- Email / Username -->
          <div>
            <label for="login-email" class="block text-[11px] font-semibold text-slate-300 uppercase tracking-wider mb-1.5">
              {t('gcc.email')}
            </label>
            <div class="relative">
              <input
                id="login-email"
                type="text"
                bind:value={email}
                placeholder="nama@fathforce.com"
                required
                autocomplete="username"
                class="w-full px-3.5 py-2.5 bg-slate-950/60 border border-slate-800 rounded-xl text-sm text-white placeholder-slate-500 focus:outline-none focus:border-emerald-500 focus:ring-1 focus:ring-emerald-500 transition-all font-sans"
              />
            </div>
          </div>

          <!-- Password with Eye Toggle -->
          <div>
            <div class="flex items-center justify-between mb-1.5">
              <label for="login-password" class="block text-[11px] font-semibold text-slate-300 uppercase tracking-wider">
                Password
              </label>
            </div>
            <div class="relative">
              <input
                id="login-password"
                type={showPassword ? 'text' : 'password'}
                bind:value={password}
                placeholder="••••••••••••"
                required
                autocomplete="current-password"
                class="w-full px-3.5 py-2.5 pr-10 bg-slate-950/60 border border-slate-800 rounded-xl text-sm text-white placeholder-slate-500 focus:outline-none focus:border-emerald-500 focus:ring-1 focus:ring-emerald-500 transition-all font-sans font-mono tracking-wider"
              />
              <button
                type="button"
                onclick={() => (showPassword = !showPassword)}
                class="absolute right-2.5 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-200 p-1 rounded-md transition-colors"
                title={t(showPassword ? 'gcc.hidePassword' : 'gcc.showPassword')}
              >
                {#if showPassword}
                  <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13.875 18.825A10.05 10.05 0 0112 19c-4.478 0-8.268-2.943-9.543-7a9.97 9.97 0 011.563-3.029m5.858.908a3 3 0 114.243 4.243M9.878 9.878l4.242 4.242M9.88 9.88l-3.29-3.29m7.532 7.532l3.29 3.29M3 3l18 18" />
                  </svg>
                {:else}
                  <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z" />
                    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M2.458 12C3.732 7.943 7.523 5 12 5c4.478 0 8.268 2.943 9.542 7-1.274 4.057-5.064 7-9.542 7-4.477 0-8.268-2.943-9.542-7z" />
                  </svg>
                {/if}
              </button>
            </div>
          </div>

          {/if}
          <!-- Remember me & server badge -->
          <div class="flex items-center justify-between text-xs pt-1">
            <label class="flex items-center gap-2 cursor-pointer text-slate-300">
              <input
                type="checkbox"
                bind:checked={remember}
                class="w-4 h-4 rounded border-slate-700 bg-slate-950 text-emerald-500 focus:ring-emerald-500 focus:ring-offset-0 focus:ring-1"
              />
              <span>{t('gcc.remember')}</span>
            </label>
            <span class="text-[11px] text-slate-500 font-mono">
              gcc.fathforce.com
            </span>
          </div>

          <!-- Submit Button -->
          <button
            type="submit"
            disabled={isLoading}
            class="w-full mt-3 py-2.5 px-4 rounded-xl font-semibold text-sm bg-gradient-to-r from-emerald-500 to-teal-600 hover:from-emerald-400 hover:to-teal-500 text-slate-950 shadow-lg shadow-emerald-500/20 focus:outline-none focus:ring-2 focus:ring-emerald-500 focus:ring-offset-2 focus:ring-offset-slate-900 transition-all flex items-center justify-center gap-2 disabled:opacity-60 cursor-pointer"
          >
            {#if isLoading}
              <svg class="w-4 h-4 animate-spin text-slate-950" viewBox="0 0 24 24" fill="none">
                <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"></circle>
                <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"></path>
              </svg>
              <span>{t('gcc.saving')}</span>
            {:else}
              <span>{t('gcc.signIn')}</span>
              <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14 5l7 7m0 0l-7 7m7-7H3" />
              </svg>
            {/if}
          </button>
          <button type="button" onclick={openLocally} disabled={isLoading} class="w-full text-xs text-slate-400 hover:text-slate-200 underline underline-offset-2">{t('gcc.openLocal')}</button>
        </form>
      </div>

      <!-- Footer Info -->
      <div class="text-center mt-6 text-xs text-slate-500">
        <span>{t('gcc.rememberHint')}</span>
      </div>
    </div>
  </div>

  <!-- Bottom status info -->
  <footer class="h-8 px-4 flex items-center justify-between text-[11px] text-slate-600 border-t border-slate-900">
    <span>{t('gcc.storedHow')}</span>
    <span>Fathforce Global Ecosystem</span>
  </footer>
</div>
