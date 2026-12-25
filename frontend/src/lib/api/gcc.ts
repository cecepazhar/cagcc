import { invoke } from '@tauri-apps/api/core';

// Mirrors caf_core::gcc. Records keep the server's field names (Go structs, so PascalCase);
// amounts are decimal strings.

export interface GccUser { id: string; name: string; email: string; role: string }
export type LoginOutcome = { state: 'signed_in'; user: GccUser; remembered: boolean } | { state: 'two_factor'; user_id: string };
export type SessionResult = { state: 'signed_out' } | { state: 'online' | 'offline'; user: GccUser };

export type InvoiceStatus = 'draft' | 'sent' | 'approved' | 'overdue' | 'paid' | 'cancelled';
export interface Invoice {
  ID: string; Number: string; ClientName: string; Amount: string; Discount: string; Tax: string; Total: string;
  Status: InvoiceStatus; IssueDate: string; DueDate: string; Notes: string; PaidAt: string | null;
}
export interface InvoiceItem { ID: string; Description: string; Qty: number; UnitPrice: string; Total: string }
export interface InvoiceDetail { invoice: Invoice; items: InvoiceItem[] | null }
export interface ServiceItem { ID: string; Name: string; Description: string; UnitPrice: string; Unit: string; IsActive: boolean }
export interface Product { ID: string; SKU: string; Name: string; Price: string; Currency: string; IsActive: boolean }
export interface CatalogEntry { name: string; price: number | null; kind: 'service' | 'product' }
export interface Transaction { ID: string; Source: string; Type: 'income' | 'expense'; Category: string; Description: string; Amount: string; TransactionDate: string; Currency: string }
export interface Client { ID: string; Name: string; Email: string; Phone: string; Company: string; Status: string }
export interface License {
  ID: string; LicenseKey: string; ProductSKU: string; CustomerName: string; CustomerEmail: string; PlanTier: string;
  SourceChannel: string; ChannelOrderID: string; Status: string; MaxDevices: number; ExpiresAt: string | null; CreatedAt: string;
}
export interface Project { ID: string; Name: string; Description: string; Status: string; Priority: string; ClientID: string | null; ContractValue: string | null; Currency: string; StartDate: string | null; EndDate: string | null }
export interface ContentPost { ID: string; Title: string; Content: string; ContentType: string; Status: string; ScheduledAt: string | null; PublishedAt: string | null; CreatedAt: string }

export interface InvoiceInput {
  id: string | null; number: string; client_name: string; amount: number; tax: number; issue_date: string; due_date: string; notes: string;
  items: { description: string; qty: number; unit_price: number }[];
}
export interface TransactionInput { id: string | null; type: 'income' | 'expense'; category: string; description: string; amount: number; date: string }
export interface ClientInput { id: string | null; name: string; email: string; phone: string; company: string; status: string }
export interface LicenseInput {
  product_sku: string; plan_tier: string; customer_name: string; customer_email: string; customer_phone: string;
  channel: string; channel_order_id: string; net_amount: number; currency: string; notes: string;
}
export interface ProjectInput {
  id: string | null; name: string; description: string; status: string; priority: string; client_id: string | null;
  start_date: string; end_date: string; contract_value: number | null; currency: string;
}
export interface ContentInput { id: string | null; title: string; content: string; content_type: string; status: '' | 'draft' | 'scheduled'; scheduled_date: string }
export const PROJECT_STATUSES = ['plan', 'in_progress', 'review', 'revision', 'done', 'maintenance', 'cancel', 'archived'];
export const PRIORITIES = ['urgent', 'medium', 'low'];
export const CONTENT_TYPES = ['post', 'article', 'video', 'image'];
export interface IssuedLicense {
  already_processed?: boolean; license_key: string; product_sku: string; customer_email: string;
  pro_bridge_error?: string; member_account_error?: string;
  member_account?: { email: string; initial_password?: string; login_url: string; note?: string } | null;
}

/** The server returns at most this many rows, newest first, without paging. */
export const LIST_LIMIT = 200;
/** Content posts have a lower cap on the server. */
export const CONTENT_LIMIT = 100;

export const gccLogin = (email: string, password: string, remember: boolean) => invoke<LoginOutcome>('gcc_login', { email, password, remember });
export const gccLogin2fa = (userId: string, code: string, remember: boolean) => invoke<LoginOutcome>('gcc_login_2fa', { userId, code, remember });
export const gccSession = () => invoke<SessionResult>('gcc_session');
export const gccLogout = () => invoke<boolean>('gcc_logout');

const list = <T>(resource: string) => invoke<T[]>('gcc_list', { resource });
export const listInvoices = () => list<Invoice>('invoices');
export const listTransactions = () => list<Transaction>('transactions');
export const listClients = () => list<Client>('clients');
export const listLicenses = () => list<License>('licenses');
export const listProjects = () => list<Project>('projects');
export const listContent = () => list<ContentPost>('content');

/** Active services and products, offered as invoice item descriptions. */
export async function listCatalog(): Promise<CatalogEntry[]> {
  const [services, products] = await Promise.all([list<ServiceItem>('services'), list<Product>('products')]);
  return toCatalog(services, products);
}
/** Invoices are in IDR, so a price in another currency is not filled in. */
export function toCatalog(services: ServiceItem[], products: Product[]): CatalogEntry[] {
  return [
    ...services.filter((s) => s.IsActive).map((s) => ({ name: s.Name, price: Number(s.UnitPrice), kind: 'service' as const })),
    ...products.filter((p) => p.IsActive).map((p) => ({ name: p.Name, price: (p.Currency || 'IDR') === 'IDR' ? Number(p.Price) : null, kind: 'product' as const }))
  ];
}

export const getInvoicePublicLink = (id: string) => invoke<string>('gcc_invoice_public_link', { id });
export const getInvoice = (id: string) => invoke<InvoiceDetail>('gcc_invoice_get', { id });
export const saveInvoice = (input: InvoiceInput) => invoke<InvoiceDetail>('gcc_invoice_save', { input });
export const setInvoiceStatus = (id: string, status: InvoiceStatus) => invoke<Invoice>('gcc_invoice_status', { id, status });
export const deleteInvoice = (id: string) => invoke<void>('gcc_invoice_delete', { id });
export const downloadInvoicePdf = (id: string, path: string) => invoke<void>('gcc_invoice_pdf', { id, path });
export const saveTransaction = (input: TransactionInput) => invoke<Transaction>('gcc_transaction_save', { input });
export const deleteTransaction = (id: string) => invoke<void>('gcc_transaction_delete', { id });
export const saveClient = (input: ClientInput) => invoke<Client>('gcc_client_save', { input });
export const deactivateClient = (id: string) => invoke<void>('gcc_client_deactivate', { id });
export const issueLicense = (input: LicenseInput) => invoke<IssuedLicense>('gcc_license_issue', { input });
export const revokeLicense = (id: string, reason: string) => invoke<void>('gcc_license_revoke', { id, reason });
export const resendLicense = (id: string) => invoke<void>('gcc_license_resend', { id });

/** Returns a warning when only part of the change was saved. */
export const saveProject = (input: ProjectInput) => invoke<string | null>('gcc_project_save', { input });
export const archiveProject = (id: string) => invoke<void>('gcc_project_archive', { id });
export const saveContent = (input: ContentInput) => invoke<void>('gcc_content_save', { input });
export const publishContent = (id: string) => invoke<void>('gcc_content_publish', { id });
export const deleteContent = (id: string) => invoke<void>('gcc_content_delete', { id });

// ---- shared rules and formatting ----

/** Same map as `allowedInvoiceTransitions` on the server. */
export const NEXT_STATUS: Record<InvoiceStatus, InvoiceStatus[]> = {
  draft: ['sent', 'cancelled'], sent: ['paid', 'approved', 'overdue', 'draft', 'cancelled'], approved: ['paid', 'draft', 'cancelled'],
  overdue: ['paid', 'cancelled'], paid: [], cancelled: []
};
export const canEditInvoice = (i: Invoice) => i.Status !== 'paid' && i.Status !== 'cancelled' && Number(i.Discount) === 0;
export const canDeleteInvoice = (i: Invoice) => i.Status === 'draft' || i.Status === 'cancelled';
export const isManual = (x: Transaction) => !x.Source || x.Source === 'manual';

const wib = new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Jakarta' });
/** Calendar day in Jakarta, `YYYY-MM-DD`. */
export const dayOf = (iso: string | Date | null): string => (iso ? wib.format(new Date(iso)) : '');
export const today = () => dayOf(new Date());
export const addDays = (day: string, n: number) => new Date(Date.parse(`${day}T00:00:00Z`) + n * 864e5).toISOString().slice(0, 10);

const isOpen = (i: Invoice) => ['sent', 'approved', 'overdue'].includes(i.Status);
export const isLate = (i: Invoice, day = today()) => isOpen(i) && dayOf(i.DueDate) < day;

/** Totals in IDR. Rows in another currency are counted separately, never added up. */
export function financeSummary(invoices: Invoice[], transactions: Transaction[], day = today()) {
  const month = day.slice(0, 7);
  const inMonth = transactions.filter((x) => dayOf(x.TransactionDate).startsWith(month));
  const idr = inMonth.filter((x) => (x.Currency || 'IDR') === 'IDR');
  const sum = (rows: { v: string }[]) => rows.reduce((n, r) => n + Number(r.v), 0);
  const of = (type: string) => sum(idr.filter((x) => x.Type === type).map((x) => ({ v: x.Amount })));
  return {
    receivable: sum(invoices.filter(isOpen).map((i) => ({ v: i.Total }))),
    late: invoices.filter((i) => isLate(i, day)).length,
    income: of('income'), expense: of('expense'), otherCurrency: inMonth.length - idr.length
  };
}

/** Next `INV-YYYYMM-NNNN` after the highest one in the list. */
export function nextInvoiceNumber(invoices: Invoice[], day = today()): string {
  const prefix = `INV-${day.slice(0, 7).replace('-', '')}-`;
  const max = Math.max(0, ...invoices.filter((i) => i.Number.startsWith(prefix)).map((i) => parseInt(i.Number.slice(prefix.length), 10) || 0));
  return prefix + String(max + 1).padStart(4, '0');
}
