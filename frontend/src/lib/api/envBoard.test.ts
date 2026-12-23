import { describe, expect, it } from 'vitest';
import { ownerQuestions, type EnvBoard, type EnvProject } from './envHub';

const q = (id: string, owner: boolean) => ({ id, text: id, detail: '', advice: '', owner, blocks: [] });
const board = (over: Partial<EnvBoard>) => ({ title: 't', file: 'f', at: null, phases: [], now: null, gate: null, approvals: [], decisions: [], questions: [], log: [], ...over }) as EnvBoard;

describe('ownerQuestions', () => {
  it('keeps only the owner questions of readable boards', () => {
    const boards = [board({ questions: [q('Q1', true), q('Q2', false)] }), { title: 'x', file: 'y', error: 'rusak' } as EnvBoard];
    expect(ownerQuestions({ boards } as EnvProject).map((x) => x.id)).toEqual(['Q1']);
  });
  it('works with an env-context that sends no boards', () => {
    expect(ownerQuestions({} as EnvProject)).toEqual([]);
  });
});
