import { describe, it, expect, vi } from 'vitest';
import { getEnvState, getProjectContext, gitSummary, type EnvProject, type EnvRepo } from './envHub';

const mockInvoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => mockInvoke(...args) }));

const repo = (r: Partial<EnvRepo>): EnvRepo => ({ name: 'a', path: '/a', exists: true, git: true, source: 'git', remote: 'x', branches: [], unmerged: [], ...r });
const project = (...repos: EnvRepo[]) => ({ repos }) as EnvProject;

describe('envHub API', () => {
  it('sends camelCase arguments Tauri understands', async () => {
    mockInvoke.mockResolvedValue({ status: 'ready', meta: {}, data: null });
    await getEnvState('v1');
    expect(mockInvoke).toHaveBeenLastCalledWith('env_hub_state', { version: 'v1' });
    await getProjectContext('bit.my.id');
    expect(mockInvoke).toHaveBeenLastCalledWith('env_hub_project_context', { projectId: 'bit.my.id' });
  });

  it('summarises git without claiming what it cannot know', () => {
    expect(gitSummary(project())).toEqual({ kind: 'none' });
    expect(gitSummary(project(repo({ empty: true })))).toEqual({ kind: 'empty' });
    expect(gitSummary(project(repo({ source: 'reflog' })))).toEqual({ kind: 'unknown' });
    expect(
      gitSummary(project(repo({ dirty: 30, eolOnly: 25, branches: [{ name: 'main', up: 'o/main', ahead: 2 }, { name: 'x', up: null, ahead: 0 }], unmerged: ['x'] })))
    ).toEqual({ kind: 'ok', dirty: 5, ahead: 2, localBranches: 1, noRemote: false });
  });
});
