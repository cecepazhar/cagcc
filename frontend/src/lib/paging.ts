export const PAGE_SIZES = [10, 25, 50];

export const pageCount = (total: number, size: number) => Math.max(1, Math.ceil(total / size));

/** Rows of one page; a page past the end (rows were deleted) falls back to the last one. */
export function pageRows<T>(rows: T[], page: number, size: number): T[] {
  const start = (Math.min(page, pageCount(rows.length, size)) - 1) * size;
  return rows.slice(start, start + size);
}

/** Distinct non-empty values, sorted, for filter dropdowns. */
export const distinct = (values: (string | null | undefined)[]) => [...new Set(values.filter((v): v is string => !!v))].sort();
