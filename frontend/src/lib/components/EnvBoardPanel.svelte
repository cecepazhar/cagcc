<script lang="ts">
  import { t, intlLocale } from '$lib/i18n/index.svelte';
  import type { EnvBoard } from '$lib/api/envHub';

  let { board, name = '' }: { board: EnvBoard; name?: string } = $props();

  const stamp = (ts?: number | null) =>
    ts ? new Date(ts).toLocaleString(intlLocale(), { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' }) : '-';
  const dateOnly = (iso: string) => new Date(`${iso}T00:00:00`).toLocaleDateString(intlLocale(), { day: 'numeric', month: 'short', year: 'numeric' });
  const monthOnly = (m: string) => new Date(`${m}-01T00:00:00`).toLocaleDateString(intlLocale(), { month: 'long', year: 'numeric' });
  const rupiah = (n: number) => new Intl.NumberFormat(intlLocale(), { style: 'currency', currency: 'IDR', maximumFractionDigits: 0 }).format(n);
  const pad = (n: number) => String(n).padStart(2, '0');
  const today = () => { const d = new Date(); return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`; };

  const sum = $derived(board.phases?.reduce((a, f) => ({ done: a.done + f.done, total: a.total + f.total }), { done: 0, total: 0 }));
  const late = $derived((board.posts ?? []).filter((p) => p.state !== 'terbit' && p.date < today()));
  const upcoming = $derived((board.posts ?? []).filter((p) => p.state !== 'terbit' && p.date >= today()));
  const published = $derived((board.posts ?? []).filter((p) => p.state === 'terbit').length);
</script>

<article class="board">
  <header>
    <h3>{name ? `${name}: ${board.title}` : board.title}</h3>
    <p class="soft">{[sum?.total ? t('env.board.tasks', { done: sum.done, total: sum.total }) : '', t('env.board.updated', { time: stamp(board.at) })].filter(Boolean).join(', ')}</p>
    <p class="path">{board.file}</p>
  </header>

  {#if board.error}
    <p role="alert">{t('env.board.error', { msg: board.error })}</p>
  {:else}
    {#if board.summary}<p>{board.summary}</p>{/if}
    {#if board.now}<p><strong>{t('env.board.now')}</strong> {board.now.text} <span class="soft">({stamp(board.now.at)})</span></p>{/if}
    {#if board.gate}<p><strong>{t(board.gate.ok ? 'env.board.gateOk' : 'env.board.gateFail')}</strong> {board.gate.text} <span class="soft">({stamp(board.gate.at)})</span></p>{/if}

    {#if board.phases.length}
      <div class="phases">
        {#each board.phases as f (f.id)}
          <div>
            <span class="row"><span class="ph" title={f.title}><b>{f.id}</b> {f.title}</span><span class="num">{f.done}/{f.total}</span></span>
            <span class="bar"><i style="width:{f.total ? (100 * f.done) / f.total : 0}%"></i></span>
          </div>
        {/each}
      </div>
    {/if}

    {#if board.questions.length}
      <h4>{t('env.board.questions')} ({board.questions.length})</h4>
      <ul>
        {#each board.questions as q}
          <li><b>{q.id}</b> {q.text}
            {#if q.detail}<br /><span class="soft">{q.detail}</span>{/if}
            {#if q.advice}<br /><span class="soft">{t('env.board.advice')} {q.advice}</span>{/if}
            {#if q.blocks.length}<br /><span class="soft">{t('env.board.blocks', { ids: q.blocks.join(', ') })}</span>{/if}</li>
        {/each}
      </ul>
    {/if}

    {#if board.approvals.length}
      <h4>{t('env.board.approvals')}</h4>
      <ul>{#each board.approvals as a}<li><b>{a.key}</b> {a.value}{#if a.note}<br /><span class="soft">{a.note}</span>{/if}</li>{/each}</ul>
    {/if}

    {#if board.sales?.months.length}
      <h4>{t('env.board.sales')}</h4>
      <ul>{#each board.sales.months as m}<li class="row"><span>{monthOnly(m.month)}</span><span class="num">{t('env.board.salesRow', { actual: rupiah(m.actual), target: rupiah(m.target) })}</span></li>{/each}</ul>
      <p class="soft">{board.sales.ok ? t('env.board.salesHow', { file: board.sales.file }) : t('env.board.salesBroken', { file: board.sales.file })}</p>
    {/if}

    {#if board.posts?.length}
      <h4>{t('env.board.posts', { n: published, total: board.posts.length })}</h4>
      <ul>
        {#each [...late, ...upcoming].slice(0, 10) as p}
          <li class="row"><span>{p.title}{#if p.state === 'diproduksi'} <span class="soft">({t('env.board.inProduction')})</span>{/if}</span><span class="num">{dateOnly(p.date)}{#if p.date < today()}<b class="late">{t('env.board.late')}</b>{/if}</span></li>
        {/each}
      </ul>
    {/if}

    {#if board.products?.length}
      <h4>{t('env.board.products')}</h4>
      {#if board.target}<p class="soft">{t('env.board.target', { n: rupiah(board.target) })}</p>{/if}
      <div class="scroll">
        <table>
          <thead><tr>{#each ['product', 'tier', 'ready', 'next'] as c}<th>{t(`env.board.${c}`)}</th>{/each}</tr></thead>
          <tbody>
            {#each board.products as p (p.name)}
              <tr>
                <td><b>{p.name}</b><br /><span class="soft">{p.status}</span></td>
                <td title={p.tierLabel}>{p.tier}</td>
                <td class="num">{p.ready == null ? '-' : `${p.ready}%`}</td>
                <td>{p.next || '-'}{#if p.missing.length}<details><summary>{t('env.board.missing', { n: p.missing.length })}</summary><span class="soft">{p.missing.join('; ')}</span></details>{/if}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if board.events?.length}<p class="soft">{board.events.map((e) => `${dateOnly(e.date)}: ${e.name}`).join('; ')}</p>{/if}
    {/if}

    {#if board.decisions.length}
      <details><summary>{t('env.board.decisions')} ({board.decisions.length})</summary>
        <ul>{#each board.decisions as d}<li><b>{d.id}</b> {d.text}</li>{/each}</ul></details>
    {/if}
    {#if board.log.length}
      <details><summary>{t('env.board.log', { n: board.log.length })}</summary>
        <ul>{#each board.log as l}<li><span class="soft">{stamp(l.t)}</span><br />{l.text}</li>{/each}</ul></details>
    {/if}
  {/if}
</article>

<style>
  .board { display: grid; gap: 10px; padding: 16px; font-size: 14px; min-width: 0; }
  header > * { margin: 0; }
  h3 { font-size: 15px; font-weight: 600; }
  h4 { font-size: 13px; font-weight: 600; margin: 6px 0 -4px; }
  p, li, td { overflow-wrap: anywhere; }
  .soft { color: var(--soft); font-size: 12px; }
  .path { font-family: ui-monospace, Consolas, monospace; font-size: 12px; color: var(--soft); }
  .num { font-variant-numeric: tabular-nums; }
  .phases { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 10px 24px; }
  .row { display: flex; justify-content: space-between; gap: 12px; }
  .row > .num { flex: none; }
  .late { margin-left: 8px; }
  .ph { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
  .bar { display: block; height: 6px; margin-top: 4px; border-radius: 3px; background: rgb(14 165 233 / 0.15); overflow: hidden; }
  .bar i { display: block; height: 100%; border-radius: 3px; background: #0ea5e9; }
  li { padding: 5px 0; border-top: 1px solid var(--edge); }
  li:first-child { border-top: 0; }
  summary { cursor: pointer; font-size: 13px; font-weight: 600; padding: 4px 0; }
  td summary { font-weight: 400; font-size: 12px; color: var(--soft); }
  .scroll { overflow-x: auto; }
  table { width: 100%; min-width: 560px; border-collapse: collapse; font-size: 13px; }
  th { text-align: left; font-weight: 600; font-size: 12px; color: var(--soft); }
  th, td { padding: 6px 14px 6px 0; border-top: 1px solid var(--edge); vertical-align: top; }
  thead th { border-top: 0; }
</style>
