<script lang="ts">
  import { onMount } from 'svelte';
  import { PageContainer, PageHeader } from '@cecepazhar/caui';
  import { t, intlLocale } from '$lib/i18n/index.svelte';
  import { errorText } from '$lib/errors';
  import EnvBoardPanel from '$lib/components/EnvBoardPanel.svelte';
  import { showToast } from '$lib/stores/uiNotifications.svelte';
  import {
    getEnvState, getProjectContext, gitSummary, ownerQuestions, rescanEnv,
    type EnvFinding, type EnvHubStatus, type EnvMeta, type EnvProject, type EnvSnapshot, type Level, type ProjectStatus
  } from '$lib/api/envHub';

  type View = 'projects' | 'boards' | 'mine' | 'findings' | 'commits';
  const VIEWS: View[] = ['projects', 'boards', 'mine', 'findings', 'commits'];
  const LEVELS: Level[] = ['tinggi', 'sedang', 'rendah'];
  const SECTIONS: ProjectStatus[] = ['aktif', 'jeda', 'macet', 'belum', 'catatan'];
  const DOT: Record<string, string> = {
    aktif: 'bg-emerald-500', jeda: 'bg-amber-400', macet: 'bg-red-500',
    tinggi: 'bg-red-500', sedang: 'bg-amber-400', ok: 'bg-emerald-500'
  };
  const dot = (k: string) => DOT[k] ?? 'bg-neutral-400 dark:bg-neutral-600';

  let status = $state<EnvHubStatus>('starting');
  let meta = $state.raw<EnvMeta | null>(null);
  let data = $state.raw<EnvSnapshot | null>(null);
  let error = $state('');
  let view = $state<View>('projects');
  let only = $state<ProjectStatus | null>(null);
  let query = $state('');
  let open = $state<Record<string, boolean>>({});
  let full = $state<Record<string, boolean>>({});
  let showNotes = $state(false);
  let scanning = $state(false);
  let now = $state(Date.now());

  async function pull(): Promise<number> {
    try {
      const s = await getEnvState(meta?.ver);
      status = s.status;
      error = '';
      if (s.status !== 'ready' || !s.meta) return s.status === 'starting' ? 1500 : 10000;
      if (s.data) data = s.data;
      meta = s.meta;
      const wait = s.meta.next - Date.now() + 600;
      return Math.min(s.meta.interval * 1000, Math.max(1000, wait));
    } catch (e) {
      error = errorText(e);
      return 5000;
    }
  }

  onMount(() => {
    let alive = true;
    let timer: ReturnType<typeof setTimeout>;
    const loop = async () => {
      const wait = await pull();
      if (alive) timer = setTimeout(loop, wait);
    };
    loop();
    const clock = setInterval(() => (now = Date.now()), 1000);
    return () => { alive = false; clearTimeout(timer); clearInterval(clock); };
  });

  async function rescan() {
    scanning = true;
    try { await rescanEnv(); await pull(); } catch (e) { showToast(errorText(e), 'error'); }
    scanning = false;
  }
  async function copyContext(id: string) {
    try {
      await navigator.clipboard.writeText(await getProjectContext(id));
      showToast(t('env.copied'), 'success');
    } catch (e) { showToast(errorText(e), 'error'); }
  }

  function ago(ts: number | null | undefined): string {
    if (!ts) return '-';
    const s = Math.max(0, (now - ts) / 1000);
    const f = new Intl.RelativeTimeFormat(intlLocale(), { numeric: 'auto' });
    if (s < 60) return t('env.justNow');
    if (s < 3600) return f.format(-Math.floor(s / 60), 'minute');
    if (s < 86400) return f.format(-Math.floor(s / 3600), 'hour');
    return f.format(-Math.floor(s / 86400), 'day');
  }
  const day = (ts?: number | null) => (ts ? new Date(ts).toLocaleDateString(intlLocale(), { day: 'numeric', month: 'short', year: 'numeric' }) : '-');
  const plain = (s?: string) => (s ?? '').replaceAll('`', '');
  const mine = (p: EnvProject) => p.tasks.filter((x) => x.owner);

  const q = $derived(query.trim().toLowerCase());
  const hit = (...parts: (string | undefined)[]) => !q || parts.join(' ').toLowerCase().includes(q);
  const byProject = $derived.by(() => {
    const out: Record<string, EnvFinding[]> = {};
    for (const f of data?.findings ?? []) if (f.project) (out[f.project] ??= []).push(f);
    return out;
  });
  const findingsOf = (id: string) => byProject[id] ?? [];
  const worst = (id: string) => LEVELS.find((l) => findingsOf(id).some((f) => f.level === l)) ?? '';

  const questions = $derived((data?.projects ?? []).flatMap((p) => ownerQuestions(p).map((x) => ({ p, x }))));
  const boards = $derived((data?.projects ?? []).flatMap((p) => (p.boards ?? []).map((b) => ({ p, b }))));
  const live = $derived((data?.projects ?? []).filter((p) => p.status !== 'catatan'));
  const counts = $derived({
    aktif: live.filter((p) => p.status === 'aktif').length,
    jeda: live.filter((p) => p.status === 'jeda').length,
    macet: live.filter((p) => p.status === 'macet').length,
    left: live.filter((p) => p.status === 'aktif').reduce((n, p) => n + p.count.left, 0),
    mine: live.reduce((n, p) => n + mine(p).length, 0) + questions.length,
    high: (data?.findings ?? []).filter((f) => f.level === 'tinggi').length
  });
  const sections = $derived(
    SECTIONS.filter((s) => (only ? s === only : s !== 'catatan' || showNotes || !!q)).map((s) => ({
      status: s,
      rows: (data?.projects ?? [])
        .filter((p) => p.status === s && hit(p.name, p.id, ...p.repos.map((r) => r.name), ...p.commits.map((c) => c.s), ...p.tasks.map((x) => x.title)))
        .sort((a, b) => (b.activity ?? b.noteDate ?? 0) - (a.activity ?? a.noteDate ?? 0))
    })).filter((s) => s.rows.length)
  );
  const noteCount = $derived((data?.projects ?? []).filter((p) => p.status === 'catatan').length);
  const myTasks = $derived(live.flatMap((p) => mine(p).map((x) => ({ p, x }))).filter(({ p, x }) => hit(p.name, x.title)));
  const commits = $derived(
    (data?.projects ?? []).flatMap((p) => p.commits.map((c) => ({ p, c }))).filter(({ p, c }) => hit(p.name, c.s)).sort((a, b) => b.c.t - a.c.t).slice(0, 80)
  );
  const stale = $derived(!!meta && now - meta.at > 90000);
  const tiles = $derived([
    { k: 'aktif', n: counts.aktif, dot: 'aktif', go: () => pick('aktif') },
    { k: 'jeda', n: counts.jeda, dot: 'jeda', go: () => pick('jeda') },
    { k: 'macet', n: counts.macet, dot: 'macet', go: () => pick('macet') },
    { k: 'left', n: counts.left, dot: '', go: () => pick('aktif') },
    { k: 'mine', n: counts.mine, dot: '', go: () => (view = 'mine') },
    { k: 'high', n: counts.high, dot: counts.high ? 'tinggi' : 'ok', go: () => (view = 'findings') }
  ]);
  function pick(s: ProjectStatus) { only = view === 'projects' && only === s ? null : s; view = 'projects'; }
</script>

{#snippet meter(p: EnvProject)}
  {#if p.count.total}
    <span class="flex items-center gap-2 text-xs tabular-nums">
      <span class="flex-1 h-1.5 rounded-full bg-sky-500/15 overflow-hidden"><span class="block h-full rounded-full bg-sky-500" style="width:{p.count.pct}%"></span></span>
      {p.count.done}/{p.count.total}
    </span>
  {:else}
    <span class="text-xs muted">{t('env.noTasks')}</span>
  {/if}
{/snippet}

{#snippet git(p: EnvProject)}
  {@const g = gitSummary(p)}
  <span class="text-xs muted leading-snug">
    {#if g.kind === 'ok'}
      {g.dirty ? t('env.git.dirty', { n: g.dirty }) : t('env.git.clean')}<br />
      {g.noRemote ? t('env.git.noRemote') : g.ahead ? t('env.git.ahead', { n: g.ahead }) : g.localBranches ? t('env.git.local', { n: g.localBranches }) : t('env.git.pushed')}
    {:else}
      {t(`env.git.${g.kind}`)}
    {/if}
  </span>
{/snippet}

{#snippet detail(p: EnvProject)}
  {@const list = full[p.id] ? p.tasks : p.tasks.slice(0, 15)}
  <div class="grid lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] gap-x-8 px-4 pl-9 pb-5 text-sm">
    <div>
      <h4>{t('env.openTasks')} ({p.count.left})</h4>
      {#if list.length}
        <ul class="dl">
          {#each list as x}
            <li class="grid grid-cols-[6.5rem_1fr] gap-2">
              <span class="text-xs muted pt-0.5">{t(`env.state.${x.state}`)}</span>
              <span>{plain(x.title)}{#if x.owner}<span class="ml-2 text-xs font-semibold border border-current rounded px-1 whitespace-nowrap">{t('env.needsYou')}</span>{/if}
                {#if x.note && x.state !== 'open'}<br /><span class="text-xs muted">{plain(x.note)}</span>{/if}</span>
            </li>
          {/each}
        </ul>
        {#if p.tasks.length > list.length}
          <button class="link" onclick={() => (full[p.id] = true)}>{t('env.showMore', { n: p.tasks.length - list.length })}</button>
        {/if}
      {:else}
        <p class="muted">{p.count.total ? t('env.allDone') : t('env.noTasksLong')}</p>
      {/if}
      <h4>{t('env.sources')}</h4>
      <ul class="dl">
        {#each p.sources.filter((s) => s.main) as s}
          <li><span class="path">{s.file}</span><br /><span class="text-xs muted">{s.c.done}/{s.c.total}, {day(s.updated ?? s.date)}{s.current ? `. ${plain(s.current)}` : ''}</span></li>
        {:else}<li class="muted">-</li>{/each}
      </ul>
    </div>
    <div>
      <h4>{t('env.location')}</h4>
      <ul class="dl">
        {#each p.repos as r}
          <li><span class="path">{r.path}</span><br /><span class="text-xs muted">{r.exists ? [r.git === false ? t('env.git.none') : r.branch, r.version?.v, r.tag].filter(Boolean).join(', ') : t('env.missing')}</span></li>
        {/each}
        {#each p.notes as n}<li class="path">{n}</li>{/each}
      </ul>
      <button class="btn mt-3" onclick={() => copyContext(p.id)}>{t('env.copy')}</button>
      {#if findingsOf(p.id).length}
        <h4>{t('env.view.findings')} ({findingsOf(p.id).length})</h4>
        <ul class="dl">{#each findingsOf(p.id) as f}<li><span class="dot {dot(f.level)}"></span> {plain(f.text)}<br /><span class="text-xs muted">{plain(f.ev)}</span></li>{/each}</ul>
      {/if}
      {#if p.commits.length}
        <h4>{t('env.view.commits')}</h4>
        <ul class="dl">{#each p.commits.slice(0, 6) as c}<li>{plain(c.s)}<br /><span class="text-xs muted">{ago(c.t)}, {c.repo} {c.h}</span></li>{/each}</ul>
      {/if}
    </div>
  </div>
{/snippet}

<PageContainer class="p-6 max-w-7xl mx-auto">
  <div class="env space-y-5">
  <PageHeader title={t('env.title')} subtitle={data ? t('env.subtitle', { host: data.host, n: data.projects.length }) : t('env.subtitleEmpty')} accent="neutral">
    {#snippet actions()}
      {#if meta}
        <span class="flex items-center gap-2 text-xs muted tabular-nums">
          <span class="dot {dot(stale || error ? 'macet' : 'ok')}"></span>
          {t('env.scanned', { time: new Date(meta.at).toLocaleTimeString(intlLocale()), s: meta.interval })}
        </span>
      {/if}
      <button class="btn" onclick={rescan} disabled={scanning || status !== 'ready'}>{scanning ? t('env.scanning') : t('env.scan')}</button>
    {/snippet}
  </PageHeader>

  {#if error || meta?.error || meta?.wrote?.error || (data && !data.git)}
    <div role="alert" class="rounded-xl border border-red-500/40 bg-red-500/10 px-4 py-2.5 text-sm">
      {#each [error, meta?.error, meta?.wrote?.error, data && !data.git ? t('env.noGit') : ''].filter(Boolean) as m}<p>{m}</p>{/each}
    </div>
  {/if}

  {#if !data}
    <div class="panel px-6 py-14 text-center">
      <p class="font-semibold">{t(`env.status.${error ? 'start_failed' : status}`)}</p>
      <p class="text-sm muted mt-1 max-w-lg mx-auto">{t(`env.statusHelp.${error ? 'start_failed' : status}`)}</p>
    </div>
  {:else}
    <div class="panel grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6">
      {#each tiles as x}
        <button class="px-4 py-3 text-left hover:bg-neutral-500/5" onclick={x.go}>
          <span class="block text-2xl font-semibold tabular-nums">{x.n.toLocaleString(intlLocale())}</span>
          <span class="flex items-center gap-1.5 text-xs muted">{#if x.dot}<span class="dot {dot(x.dot)}"></span>{/if}{t(`env.tile.${x.k}`)}</span>
        </button>
      {/each}
    </div>

    <div class="flex flex-wrap items-center gap-1 border-b line" role="tablist">
      {#each VIEWS as v}
        <button role="tab" aria-selected={view === v} class="px-3 py-2 -mb-px border-b-2 text-sm {view === v ? 'border-current font-semibold' : 'border-transparent muted'}" onclick={() => (view = v)}>
          {t(`env.view.${v}`)}{v === 'boards' && boards.length ? ` (${boards.length})` : v === 'mine' && counts.mine ? ` (${counts.mine})` : v === 'findings' && data.findings.length ? ` (${data.findings.length})` : ''}
        </button>
      {/each}
      <input type="search" bind:value={query} placeholder={t('env.search')} aria-label={t('env.search')} class="ml-auto mb-1.5 h-9 w-full sm:w-60 rounded-xl border line bg-transparent px-3 text-sm" />
    </div>

    {#if view === 'projects'}
      {#each sections as s (s.status)}
        <section>
          <h3 class="text-sm font-semibold mb-2">{t(`env.section.${s.status}`)} <span class="font-normal muted">{s.rows.length}</span></h3>
          <div class="panel overflow-hidden">
            <div class="cols head text-xs muted">
              {#each ['project', 'activity', 'commits14', 'progress', 'leftCol', 'needsYou', 'gitCol', 'findingsCol'] as c, i}<span class:text-right={[4, 5, 7].includes(i)}>{t(`env.${c}`)}</span>{/each}
            </div>
            {#each s.rows as p (p.id)}
              {@const c = p.commits[0]}
              {@const max = Math.max(1, ...p.days)}
              {@const total = p.days.reduce((a, b) => a + b, 0)}
              <div class="border-t line">
                <button class="cols w-full text-left hover:bg-neutral-500/5" aria-expanded={!!open[p.id]} onclick={() => (open[p.id] = !open[p.id])}>
                  <span class="flex items-center gap-2 min-w-0 font-semibold text-sm"><span class="dot {dot(p.status)}"></span><span class="truncate">{p.name}</span></span>
                  <span class="min-w-0 wide"><span class="block truncate text-sm">{plain(c?.s) || t('env.notesUpdated')}</span><span class="text-xs muted">{ago(p.activity ?? p.noteDate)}</span></span>
                  <span class="spark" role="img" aria-label={t('env.commitsLabel', { n: total })} title={t('env.commitsLabel', { n: total })}>
                    {#each p.days as n}<i class={n ? 'bg-sky-500' : 'bg-neutral-500/25'} style="height:{n ? Math.max(14, (100 * n) / max) : 8}%"></i>{/each}
                  </span>
                  {@render meter(p)}
                  <span class="text-right tabular-nums text-sm">{p.count.total ? p.count.left : '-'}</span>
                  <span class="text-right tabular-nums text-sm">{mine(p).length || '-'}</span>
                  <span class="gitcol">{@render git(p)}</span>
                  <span class="flex items-center justify-end gap-1.5 tabular-nums text-sm">{#if findingsOf(p.id).length}<span class="dot {dot(worst(p.id))}"></span>{findingsOf(p.id).length}{:else}-{/if}</span>
                </button>
                {#if open[p.id]}{@render detail(p)}{/if}
              </div>
            {/each}
          </div>
        </section>
      {:else}<p class="panel px-4 py-8 text-center text-sm muted">{t('env.empty')}</p>{/each}
      {#if only}
        <button class="link" onclick={() => (only = null)}>{t('env.showAll')}</button>
      {:else if noteCount && !q}
        <button class="link" onclick={() => (showNotes = !showNotes)}>{t(showNotes ? 'env.hideNotes' : 'env.showNotes', { n: noteCount })}</button>
      {/if}
    {:else if view === 'boards'}
      {#each boards.filter(({ p, b }) => hit(p.name, b.title)) as { p, b } (p.id + b.file)}
        <div class="panel"><EnvBoardPanel board={b} name={p.name} /></div>
      {:else}<p class="panel px-4 py-8 text-center text-sm muted">{t('env.empty')}</p>{/each}
    {:else if view === 'mine'}
      <ul class="panel rows">
        {#each questions.filter(({ p, x }) => hit(p.name, x.text)) as { p, x }}
          <li><span class="font-semibold">{p.name}</span><div>{x.id} · {plain(x.text)}<br /><span class="text-xs muted">{t('env.board.question')}{x.advice ? `. ${plain(x.advice)}` : ''}</span></div></li>
        {/each}
        {#each myTasks as { p, x }}
          <li><span class="font-semibold">{p.name}</span><div>{plain(x.title)}<br /><span class="text-xs muted">{t(`env.state.${x.state}`)}{x.note ? `. ${plain(x.note)}` : ''}</span><br /><span class="path">{x.src}{x.line ? `:${x.line}` : ''}</span></div></li>
        {:else}{#if !questions.length}<li class="muted">{t('env.empty')}</li>{/if}{/each}
      </ul>
    {:else if view === 'findings'}
      {#each LEVELS as l}
        {@const fs = data.findings.filter((f) => f.level === l && hit(f.name, f.text, f.ev))}
        {#if fs.length}
          <section>
            <h3 class="flex items-center gap-2 text-sm font-semibold mb-2"><span class="dot {dot(l)}"></span>{t(`env.level.${l}`)} <span class="font-normal muted">{fs.length}</span></h3>
            <ul class="panel rows">{#each fs as f}<li><span class="font-semibold">{f.name}</span><div>{plain(f.text)}<br /><span class="path">{plain(f.ev)}</span></div></li>{/each}</ul>
          </section>
        {/if}
      {/each}
    {:else}
      <ul class="panel rows">
        {#each commits as { p, c }}<li><span class="font-semibold">{p.name}</span><div>{plain(c.s)}<br /><span class="text-xs muted">{ago(c.t)}, {c.repo} {c.h}</span></div></li>{:else}<li class="muted">{t('env.empty')}</li>{/each}
      </ul>
    {/if}
  {/if}
  </div>
</PageContainer>

<style>
  .env { --surface: #fff; --edge: #e5e5e5; --soft: #636363; container-type: inline-size; }
  :global(html.dark) .env { --surface: #1c1c1c; --edge: #303030; --soft: #a3a3a3; }
  .muted { color: var(--soft); }
  .line { border-color: var(--edge); }
  .panel { background: var(--surface); border: 1px solid var(--edge); border-radius: 12px; }
  .dot { display: inline-block; width: 9px; height: 9px; border-radius: 50%; flex: none; }
  .path { font-family: ui-monospace, Consolas, monospace; font-size: 12px; color: var(--soft); overflow-wrap: anywhere; }
  .btn { height: 36px; padding: 0 14px; border: 1px solid var(--edge); border-radius: 12px; font-size: 13px; font-weight: 600; background: var(--surface); }
  .btn:hover { filter: brightness(0.97); }
  .btn:disabled { opacity: 0.55; }
  .link { color: #0284c7; font-size: 14px; padding: 6px 0; }
  :global(html.dark) .link { color: #38bdf8; }
  .cols { display: grid; grid-template-columns: minmax(130px, 1.1fr) minmax(160px, 2fr) 104px minmax(130px, 1fr) 44px 76px 108px 64px; gap: 14px; align-items: center; padding: 9px 16px; }
  .head { padding-block: 7px; }
  .spark { display: flex; align-items: flex-end; gap: 2px; height: 24px; }
  .spark i { flex: 1; border-radius: 2px 2px 0 0; }
  h4 { font-size: 13px; font-weight: 600; margin: 14px 0 4px; }
  li { overflow-wrap: anywhere; }
  .dl > li { padding: 4px 0; border-top: 1px solid var(--edge); }
  .dl > li:first-child { border-top: 0; }
  .rows > li { display: grid; grid-template-columns: 150px minmax(0, 1fr); gap: 16px; padding: 9px 16px; border-top: 1px solid var(--edge); font-size: 14px; }
  .rows > li:first-child { border-top: 0; }
  @container (max-width: 960px) {
    .cols { grid-template-columns: minmax(120px, 1fr) minmax(130px, 1.7fr) minmax(120px, 0.9fr) 36px 72px 104px 58px; gap: 12px; }
    .spark, .head > :nth-child(3) { display: none; }
  }
  @container (max-width: 740px) {
    .head { display: none; }
    .cols { grid-template-columns: 1fr auto auto auto; }
    .wide { grid-column: 1 / -1; order: 1; }
    .gitcol { display: none; }
  }
  @container (max-width: 560px) { .rows > li { grid-template-columns: minmax(0, 1fr); gap: 2px; } }
</style>
