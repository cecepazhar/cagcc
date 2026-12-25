import { invoke } from '@tauri-apps/api/core';

// Mirrors caf_core::bitmyid.

export interface BitStatus { email: string | null }
export interface ShortLink { url: string; slug: string; reused: boolean }

export const bitStatus = () => invoke<BitStatus>('bitmyid_status');
export const bitLogin = (email: string, password: string) => invoke<BitStatus>('bitmyid_login', { email, password });
export const bitLogout = () => invoke<void>('bitmyid_logout');
/** Without `slug` the Rust side picks a random one and reuses an earlier link to the same place. */
export const shortenLink = (destination: string, slug: string | null, title: string) => invoke<ShortLink>('bitmyid_shorten', { destination, slug, title });
