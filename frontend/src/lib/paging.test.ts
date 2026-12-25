import { describe, expect, it } from 'vitest';
import { distinct, pageCount, pageRows } from './paging';

const rows = Array.from({ length: 23 }, (_, i) => i);

describe('paging', () => {
  it('cuts rows into pages', () => {
    expect(pageCount(23, 10)).toBe(3);
    expect(pageCount(0, 10)).toBe(1);
    expect(pageRows(rows, 3, 10)).toEqual([20, 21, 22]);
  });
  it('shows the last page when the current one is gone', () => {
    expect(pageRows(rows.slice(0, 10), 2, 10)).toHaveLength(10);
    expect(pageRows([], 4, 10)).toEqual([]);
  });
  it('lists filter values once', () => {
    expect(distinct(['b', '', 'a', 'b', null])).toEqual(['a', 'b']);
  });
});
