// Who is signed in to the GCC server. `local` = the owner opened the app without GCC: only
// on-device features (Projects & Env, notes) work, and no server data is shown.
import { gccLogout, gccSession, type GccUser } from '$lib/api/gcc';
import { getProfile, saveProfile } from './profile.svelte';

export type GccStatus = 'checking' | 'signed_out' | 'online' | 'offline' | 'local';
let status = $state<GccStatus>('checking');
let user = $state<GccUser | null>(null);

export const getGcc = () => ({
  get status() { return status; },
  get user() { return user; },
  get inside() { return status === 'online' || status === 'offline' || status === 'local'; }
});

export function signedIn(next: GccUser) {
  user = next;
  status = 'online';
  if (next.name) saveProfile({ name: next.name, avatar: getProfile().avatar });
}
export function useLocally() { user = null; status = 'local'; }
export function askSignIn() { user = null; status = 'signed_out'; }

export async function restoreSession() {
  // Left over from the old login, which accepted anything.
  for (const s of [localStorage, sessionStorage]) { s.removeItem('cagcc_session'); s.removeItem('cagcc_api_token'); }
  try {
    const r = await gccSession();
    if (r.state === 'signed_out') return askSignIn();
    user = r.user;
    status = r.state;
  } catch { askSignIn(); }
}

/** Returns false when the key could not be deleted on the server. */
export async function signOut(): Promise<boolean> {
  try { return await gccLogout(); } catch { return false; } finally { askSignIn(); }
}

/** Keeps the status honest while the app stays open: `err` is what the last request ended with. */
export function noteResult(err?: unknown) {
  if (status !== 'online' && status !== 'offline') return;
  if (!err) status = 'online';
  else if (String((err as { message?: string }).message).includes('tidak bisa dihubungi')) status = 'offline';
}

/** GCC-AUTH-001: the stored sign-in is no longer accepted. */
export function handleAuthError(err: unknown): boolean {
  const expired = !!err && typeof err === 'object' && (err as { code?: string }).code === 'GCC-AUTH-001';
  if (expired && status !== 'local') askSignIn();
  return expired;
}
