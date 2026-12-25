<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import '$lib/components/gcc/gcc.css';
</script>

<!-- Off the menu until it has a real data source; it used to show made-up numbers. -->
<div class="gcc"><div class="panel empty"><p><b>{t('gcc.noSource')}</b></p><p class="soft">{t('gcc.noSourceBody')}</p></div></div>
