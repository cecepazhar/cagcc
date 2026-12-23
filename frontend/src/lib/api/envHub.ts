import {
  cmdEnvHubProjectContext,
  cmdEnvHubRescan,
  cmdEnvHubState,
  type EnvHubStatus
} from '$lib/generated/commands';

export type { EnvHubStatus };
export type ProjectStatus = 'aktif' | 'jeda' | 'macet' | 'catatan' | 'belum' | 'arsip';
export type TaskState = 'doing' | 'blocked' | 'verify' | 'open';
export type Level = 'tinggi' | 'sedang' | 'rendah';

export interface EnvTask { title: string; state: TaskState; owner?: boolean; note?: string; src: string; line?: number }
export interface EnvCommit { t: number; h: string; s: string; repo: string }
export interface EnvBranch { name: string; up: string | null; ahead: number }
export interface EnvRepo {
  name: string; path: string; exists: boolean; git?: boolean; linked?: boolean; empty?: boolean; source?: 'git' | 'reflog';
  branch?: string; dirty?: number; eolOnly?: number; remote?: string | null; branches?: EnvBranch[]; unmerged?: string[];
  tag?: string | null; version?: { v: string } | null;
}
export interface EnvSource { file: string; main?: boolean; c: { done: number; total: number }; date: number; updated?: number | null; current?: string }
export interface EnvQuestion { id: string; text: string; detail: string; advice: string; owner: boolean; blocks: string[] }
/** What the old per-project dashboards showed beyond the task list. Read-only. */
export interface EnvBoard {
  title: string; file: string; at: number | null; error?: string; summary?: string;
  phases: { id: string; title: string; done: number; total: number }[];
  now: { text: string; at: number | null } | null;
  gate: { ok: boolean; text: string; at: number | null } | null;
  approvals: { key: string; value: string; note: string }[];
  decisions: { id: string; text: string }[];
  questions: EnvQuestion[];
  log: { t: number | null; text: string }[];
  posts?: { date: string; title: string; state: 'terbit' | 'diproduksi' | 'belum' }[];
  sales?: { months: { month: string; target: number; actual: number }[]; count: number; ok: boolean; file: string };
  target?: number | null;
  events?: { date: string; name: string }[];
  products?: { name: string; tier: string; tierLabel: string; status: string; ready: number | null; missing: string[]; next: string }[];
}
export interface EnvProject {
  id: string; name: string; group: string; status: ProjectStatus; activity: number | null; noteDate: number | null;
  repos: EnvRepo[]; notes: string[]; days: number[]; commits: EnvCommit[]; tasks: EnvTask[]; sources: EnvSource[]; boards?: EnvBoard[];
  count: { done: number; total: number; left: number; pct: number | null };
}
export interface EnvFinding { level: Level; kind: string; project: string | null; name: string; text: string; ev?: string }
export interface EnvSnapshot { host: string; git: boolean; projects: EnvProject[]; findings: EnvFinding[] }
export interface EnvMeta { ver: string; at: number; ms: number; next: number; interval: number; error?: string | null; wrote?: { error?: string } | null }
export interface EnvState { status: EnvHubStatus; meta: EnvMeta | null; data: EnvSnapshot | null }

/** Pass the last `meta.ver`; `data` comes back null when nothing changed since. */
export async function getEnvState(version?: string): Promise<EnvState> {
  return (await cmdEnvHubState({ version: version ?? null })) as EnvState;
}
export const rescanEnv = (): Promise<void> => cmdEnvHubRescan();
export const getProjectContext = (projectId: string): Promise<string> => cmdEnvHubProjectContext({ projectId });

/** Open questions only the owner can answer, from boards that could be read. */
export const ownerQuestions = (p: EnvProject): EnvQuestion[] =>
  (p.boards ?? []).flatMap((b) => (b.error ? [] : b.questions.filter((q) => q.owner)));

export type GitSummary =
  | { kind: 'none' | 'empty' | 'unknown' }
  | { kind: 'ok'; dirty: number; ahead: number; localBranches: number; noRemote: boolean };

/** One honest line about git: never "pushed" when that could not be read. */
export function gitSummary(p: EnvProject): GitSummary {
  const present = p.repos.filter((r) => r.exists && !r.linked);
  const used = present.filter((r) => !r.empty);
  if (!used.length) return { kind: present.length ? 'empty' : 'none' };
  const repos = used.filter((r) => r.git !== false);
  if (!repos.length) return { kind: 'none' };
  if (repos.some((r) => r.source !== 'git')) return { kind: 'unknown' };
  const sum = (f: (r: EnvRepo) => number) => repos.reduce((n, r) => n + f(r), 0);
  return {
    kind: 'ok',
    dirty: sum((r) => (r.dirty ?? 0) - (r.eolOnly ?? 0)),
    ahead: sum((r) => (r.branches ?? []).reduce((n, b) => n + b.ahead, 0)),
    localBranches: sum((r) => (r.branches ?? []).filter((b) => !b.up && (r.unmerged ?? []).includes(b.name)).length),
    noRemote: repos.some((r) => !r.remote)
  };
}
