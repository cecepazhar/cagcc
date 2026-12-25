<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import GccPage from '$lib/components/gcc/GccPage.svelte';
  import { day, money } from '$lib/components/gcc/format';
  import { listProjects, type Project } from '$lib/api/gcc';
  let projects = $state.raw<Project[]>([]);
  const load = async () => { projects = await listProjects(); };
</script>

<GccPage title={t('nav.projects')} subtitle={t('gcc.projectsSub')} {load}>
  <div class="panel scroll"><table>
    <thead><tr><th>{t('gcc.name')}</th><th>{t('gcc.statusCol')}</th><th>{t('gcc.ends')}</th><th class="num">{t('gcc.contract')}</th></tr></thead>
    <tbody>{#each projects as p (p.ID)}<tr><td>{p.Name}</td><td>{p.Status}</td><td>{day(p.EndDate)}</td><td class="num">{p.ContractValue ? money(p.ContractValue, p.Currency) : '-'}</td></tr>
      {:else}<tr><td colspan="4" class="soft">{t('gcc.noProjects')}</td></tr>{/each}</tbody></table></div>
</GccPage>
