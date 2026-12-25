import { describe, expect, it } from 'vitest';
import { addDays, canEditInvoice, dayOf, financeSummary, isLate, nextInvoiceNumber, toCatalog, type Invoice, type Transaction } from './gcc';

const inv = (o: Partial<Invoice>) => ({ Number: 'INV-202612-0001', Status: 'sent', Total: '100', Discount: '0', DueDate: '2026-12-30T00:00:00Z', ...o }) as Invoice;
const tx = (o: Partial<Transaction>) => ({ Type: 'income', Amount: '10', Currency: 'IDR', TransactionDate: '2026-12-05T00:00:00Z', ...o }) as Transaction;

describe('gcc helpers', () => {
  it('offers active services and products, filling only IDR prices', () => {
    const s = (o: object) => ({ Name: 'Desain', UnitPrice: '500000', IsActive: true, ...o }) as never;
    const p = (o: object) => ({ Name: 'CATerm Pro', Price: '10', Currency: 'USD', IsActive: true, ...o }) as never;
    expect(toCatalog([s({}), s({ IsActive: false })], [p({}), p({ Name: 'CALakon', Price: '99000', Currency: 'IDR' })])).toEqual([
      { name: 'Desain', price: 500000, kind: 'service' },
      { name: 'CATerm Pro', price: null, kind: 'product' },
      { name: 'CALakon', price: 99000, kind: 'product' }
    ]);
  });
  it('uses Jakarta days', () => {
    expect(dayOf('2026-12-22T17:00:00Z')).toBe('2026-12-23');
    expect(addDays('2026-12-28', 7)).toBe('2027-01-04');
  });
  it('sums only open invoices and this month in IDR', () => {
    const s = financeSummary(
      [inv({}), inv({ Status: 'paid' }), inv({ Status: 'draft' }), inv({ Status: 'overdue', Total: '50', DueDate: '2026-12-01T00:00:00Z' })],
      [tx({}), tx({ Type: 'expense', Amount: '4' }), tx({ Currency: 'USD' }), tx({ TransactionDate: '2026-11-30T00:00:00Z' }), tx({ TransactionDate: '2026-11-30T18:00:00Z' })],
      '2026-12-23'
    );
    expect(s).toEqual({ receivable: 150, late: 1, income: 20, expense: 4, otherCurrency: 1 });
  });
  it('is late only after the due day', () => {
    expect(isLate(inv({}), '2026-12-30')).toBe(false);
    expect(isLate(inv({}), '2026-12-31')).toBe(true);
  });
  it('continues the highest number of the month', () => {
    expect(nextInvoiceNumber([inv({}), inv({ Number: 'INV-202612-0009' }), inv({ Number: 'INV-202611-0044' })], '2026-12-23')).toBe('INV-202612-0010');
    expect(nextInvoiceNumber([], '2027-01-01')).toBe('INV-202701-0001');
  });
  it('blocks edits the server would get wrong', () => {
    expect(canEditInvoice(inv({ Discount: '5' }))).toBe(false);
    expect(canEditInvoice(inv({ Status: 'paid' }))).toBe(false);
    expect(canEditInvoice(inv({}))).toBe(true);
  });
});

describe('gcc session', () => {
  it('goes offline and back, and only an expired sign-in signs out', async () => {
    const s = await import('$lib/stores/gccSession.svelte');
    s.signedIn({ id: '1', name: '', email: 'a@contoh.id', role: 'superadmin' } as Parameters<typeof s.signedIn>[0]);
    s.noteResult({ code: 'GCC-IO-000', message: 'io: Server GCC tidak bisa dihubungi (x).' });
    expect(s.getGcc().status).toBe('offline');
    s.noteResult({ code: 'GCC-VAL-000', message: 'validation: nomor dipakai' });
    expect(s.getGcc().status).toBe('offline');
    s.noteResult();
    expect(s.getGcc().status).toBe('online');
    expect(s.handleAuthError({ code: 'GCC-AUTH-001' })).toBe(true);
    expect(s.getGcc().inside).toBe(false);
  });
});
