import { intlLocale } from '$lib/i18n/index.svelte';
import { dayOf } from '$lib/api/gcc';

export const money = (v: string | number, currency = 'IDR') =>
  new Intl.NumberFormat(intlLocale(), { style: 'currency', currency: currency || 'IDR', maximumFractionDigits: currency === 'USD' ? 2 : 0 }).format(Number(v));
export const day = (iso: string | null) =>
  iso ? new Date(`${dayOf(iso)}T00:00:00Z`).toLocaleDateString(intlLocale(), { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }) : '-';
export const matches = (q: string, ...parts: (string | null | undefined)[]) => parts.join(' ').toLowerCase().includes(q.trim().toLowerCase());
