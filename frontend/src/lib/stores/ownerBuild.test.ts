import { get } from 'svelte/store';
import { describe, expect, it } from 'vitest';
import { OWNER_BUILD } from '$lib/ownerBuild';
import { getPro } from './pro.svelte';
import { getProfile } from './profile.svelte';
import { billingStore, isPro } from './billing.svelte';

describe('owner build', () => {
  it('is Pro everywhere without a licence or backend', async () => {
    expect(OWNER_BUILD).toBe(true);
    expect(getPro().isPro).toBe(true);
    expect(getProfile().plan).toBe('pro');
    expect(get(isPro)).toBe(true);
    expect((await billingStore.refresh()).tier).toBe('pro');
  });
});
