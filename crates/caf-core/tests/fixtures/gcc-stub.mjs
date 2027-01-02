// In-memory stand-in for the GCC server, for tests only. It copies the behaviour of the real
// handlers (gcc/apps/gcc/internal/handler/api_v1.go), including the surprising parts:
// create wants RFC 3339 and update a bare date, adding an item forces 11% tax, update accepts
// any status and drops the discount, clients are only deactivated, amounts are strings.
//   node gcc-stub.mjs [port]     prints the port; GET /__state shows the data
import http from 'node:http';
import { randomUUID as id } from 'node:crypto';

const USER = { id: id(), name: 'Pemilik Uji', email: 'uji@contoh.id', role: 'superadmin' };
const PASS = 'rahasia-uji', CODE = '123456';
const db = { tokens: new Set(), keys: [], invoices: [], items: [], transactions: [], clients: [], licenses: [], projects: [], posts: [], failItem: 0, requests: [] };
const now = () => new Date().toISOString();
const dec = n => String(+(+n).toFixed(2));
const NEXT = { draft: ['sent', 'cancelled'], sent: ['draft', 'approved', 'paid', 'cancelled', 'overdue'], approved: ['draft', 'paid', 'cancelled'], overdue: ['paid', 'cancelled'], paid: [], cancelled: [] };
const rfc = s => /^\d{4}-\d\d-\d\dT/.test(s) && !isNaN(Date.parse(s));
class E extends Error { constructor(status, m) { super(m); this.status = status; } }
const find = (list, i, what) => list.find(x => x.ID === i) ?? (() => { throw new E(404, `${what} tidak ditemukan`); })();

const routes = [
  ['POST', /^\/auth\/login$/, ({ b }) => {
    if (b.password !== PASS || ![USER.email, '2fa@contoh.id'].includes(b.email)) throw new E(401, 'email atau password salah');
    if (b.email === '2fa@contoh.id') return { two_factor_required: true, user_id: USER.id };
    const token = 'jwt-' + id(); db.tokens.add(token); return { token, user: { ...USER, language: 'id' } };
  }, 'open'],
  ['POST', /^\/auth\/login\/2fa$/, ({ b }) => { if (b.code !== CODE) throw new E(401, 'kode 2FA salah'); const token = 'jwt-' + id(); db.tokens.add(token); return { token, user: USER }; }, 'open'],
  ['GET', /^\/auth\/me$/, () => ({ ...USER, phone: '', is_active: true })],
  ['POST', /^\/api-keys$/, ({ b }) => { const k = { id: id(), name: b.name, key: 'gcc_' + id().replaceAll('-', ''), role: b.role }; db.keys.push(k); return k; }],
  ['DELETE', /^\/api-keys\/(.+)$/, ({ p }) => { db.keys = db.keys.filter(k => k.id !== p[1]); return {}; }],
  ['GET', /^\/finance\/invoices$/, () => [...db.invoices].reverse()],
  ['POST', /^\/finance\/invoices$/, ({ b }) => {
    if (!b.number?.trim() || !b.client_name?.trim() || !(b.amount > 0)) throw new E(400, 'number, client_name, amount wajib valid');
    for (const k of ['issue_date', 'due_date']) if (!rfc(b[k])) throw new E(400, `${k} harus format RFC3339`);
    if (db.invoices.some(i => i.Number === b.number)) throw new E(500, 'gagal menyimpan invoice');
    const v = { ID: id(), Number: b.number, ClientName: b.client_name, Amount: dec(b.amount), Discount: '0', Tax: dec(b.tax), Total: dec(b.amount + b.tax), Status: b.status || 'draft', IssueDate: b.issue_date, DueDate: b.due_date, Notes: b.notes, PaidAt: null, CreatedAt: now() };
    db.invoices.push(v); return v;
  }],
  ['GET', /^\/finance\/invoices\/([^/]+)$/, ({ p }) => ({ invoice: find(db.invoices, p[1], 'invoice'), items: db.items.filter(i => i.InvoiceID === p[1]) })],
  ['PUT', /^\/finance\/invoices\/([^/]+)$/, ({ p, b }) => {
    const v = find(db.invoices, p[1], 'invoice');
    Object.assign(v, { Number: b.number, ClientName: b.client_name, Amount: dec(b.amount), Tax: dec(b.tax), Total: dec(b.amount + b.tax), Status: b.status, Notes: b.notes });
    for (const [k, f] of [['issue_date', 'IssueDate'], ['due_date', 'DueDate']]) if (/^\d{4}-\d\d-\d\d$/.test(b[k])) v[f] = b[k] + 'T00:00:00Z';
    return v;
  }],
  ['DELETE', /^\/finance\/invoices\/([^/]+)$/, ({ p }) => { const v = find(db.invoices, p[1], 'invoice'); if (!['draft', 'cancelled'].includes(v.Status)) throw new E(422, 'Only draft or cancelled invoices can be deleted'); db.invoices = db.invoices.filter(x => x !== v); return { deleted: true }; }],
  ['POST', /^\/finance\/invoices\/([^/]+)\/items$/, ({ p, b }) => {
    const v = find(db.invoices, p[1], 'invoice'); if (!b.description) throw new E(400, 'description wajib diisi');
    if (db.failItem && --db.failItem === 0) throw new E(500, 'gagal menyimpan item');
    const it = { ID: id(), InvoiceID: v.ID, Description: b.description, Qty: b.qty, UnitPrice: dec(b.unit_price), Total: dec(b.qty * b.unit_price) }; db.items.push(it);
    const sum = db.items.filter(i => i.InvoiceID === v.ID).reduce((a, i) => a + +i.Total, 0);
    Object.assign(v, { Amount: dec(sum), Tax: dec(sum * 0.11), Total: dec(sum * 1.11) }); return it;
  }],
  ['POST', /^\/finance\/invoices\/([^/]+)\/status$/, ({ p, b }) => {
    const v = find(db.invoices, p[1], 'invoice'); if (!NEXT[v.Status].includes(b.status)) throw new E(422, `transition not allowed: ${v.Status} -> ${b.status}`);
    v.Status = b.status;
    if (b.status === 'paid') { v.PaidAt = now(); db.transactions.push({ ID: id(), InvoiceID: v.ID, Source: 'invoice', Type: 'income', Category: 'Invoice Payment', Description: `Payment for ${v.Number}`, Amount: v.Total, TransactionDate: now(), Currency: 'IDR' }); }
    return v;
  }],
  ['GET', /^\/finance\/invoices\/([^/]+)\/download$/, ({ p }) => { find(db.invoices, p[1], 'invoice'); return Buffer.from('%PDF-1.4\n% stub\n%%EOF\n'); }],
  ['POST', /^\/finance\/invoices\/([^/]+)\/public-token$/, ({ p }) => { const v = find(db.invoices, p[1], 'invoice'); v.PublicToken = `tok${db.requests.length}=`; return { public_token: v.PublicToken }; }],
  ['GET', /^\/finance\/transactions$/, () => [...db.transactions].sort((a, b) => b.TransactionDate.localeCompare(a.TransactionDate))],
  ['POST', /^\/finance\/transactions$/, ({ b }) => { if (!rfc(b.transaction_date)) throw new E(400, 'transaction_date harus format RFC3339'); const t = { ID: id(), Source: 'manual', Type: b.type, Category: b.category, Description: b.description, Amount: dec(b.amount), TransactionDate: b.transaction_date, Currency: 'IDR' }; db.transactions.push(t); return t; }],
  ['GET', /^\/finance\/transactions\/([^/]+)$/, ({ p }) => find(db.transactions, p[1], 'transaksi')],
  ['PUT', /^\/finance\/transactions\/([^/]+)$/, ({ p, b }) => { const t = find(db.transactions, p[1], 'transaksi'); Object.assign(t, { Type: b.type, Category: b.category, Description: b.description, Amount: dec(b.amount) }); if (/^\d{4}-\d\d-\d\d$/.test(b.transaction_date)) t.TransactionDate = b.transaction_date + 'T00:00:00Z'; return t; }],
  ['DELETE', /^\/finance\/transactions\/([^/]+)$/, ({ p }) => { const t = find(db.transactions, p[1], 'transaksi'); db.transactions = db.transactions.filter(x => x !== t); return { deleted: true }; }],
  ['GET', /^\/clients$/, () => ({ items: [...db.clients].reverse() })],
  ['POST', /^\/clients$/, ({ b }) => { if (!b.name) throw new E(400, 'nama client wajib diisi'); const c = { ID: id(), Name: b.name, Email: b.email, Phone: b.phone, Company: b.company, Status: b.status || 'active', CreatedAt: now() }; db.clients.push(c); return c; }],
  ['PUT', /^\/clients\/([^/]+)$/, ({ p, b }) => { const c = find(db.clients, p[1], 'client'); for (const [k, f] of [['name', 'Name'], ['email', 'Email'], ['phone', 'Phone'], ['company', 'Company'], ['status', 'Status']]) if (b[k]) c[f] = b[k]; return c; }],
  ['DELETE', /^\/clients\/([^/]+)$/, ({ p }) => { find(db.clients, p[1], 'client').Status = 'inactive'; return { message: 'client dinonaktifkan' }; }],
  ['GET', /^\/licenses$/, () => ({ items: [...db.licenses].reverse() })],
  ['POST', /^\/licenses\/issue$/, ({ b }) => {
    if (!['shopee', 'manual', 'mayar'].includes(b.channel)) throw new E(400, 'channel tidak valid');
    if (!/^\S+@\S+\.\S+$/.test(b.customer_email)) throw new E(400, 'customer_email yang valid wajib diisi (dipakai sebagai akun member.fathforce.com)');
    const old = db.licenses.find(l => l.SourceChannel === b.channel && l.ChannelOrderID === b.channel_order_id);
    if (old) return { success: true, already_processed: true, license_key: old.LicenseKey, product_sku: old.ProductSKU, plan_tier: old.PlanTier, customer_email: old.CustomerEmail };
    const founder = b.license_type === 'founder';
    if (!founder && !['CATERM', 'CAMARK', 'CASHELL', 'CALAKON', 'CASTUDIO', 'CASTUDIO_CALAKON'].includes(b.product_sku)) throw new E(400, 'product_sku wajib diisi: CATERM, CAMARK, CASHELL, CALAKON, CASTUDIO, atau CASTUDIO_CALAKON');
    const l = { ID: id(), LicenseKey: `UJI-${id().slice(0, 13).toUpperCase()}`, ProductSKU: b.product_sku, CustomerName: b.customer_name, CustomerEmail: b.customer_email, CustomerPhone: b.customer_phone, PlanTier: b.plan_tier, SourceChannel: b.channel, ChannelOrderID: b.channel_order_id, Status: 'active', MaxDevices: founder ? 7 : 1, ExpiresAt: null, CreatedAt: now() };
    db.licenses.push(l); db.transactions.push({ ID: id(), Source: 'license_sale', Type: 'income', Category: 'Software License', Description: `License ${l.ProductSKU}`, Amount: dec(b.net_amount), TransactionDate: now(), Currency: b.currency });
    return { success: true, license_key: l.LicenseKey, product_sku: l.ProductSKU, plan_tier: l.PlanTier, max_devices: l.MaxDevices, customer_email: l.CustomerEmail, member_account: { email: l.CustomerEmail, created: true, initial_password: 'sekali-lihat', login_url: 'https://member.contoh.id' }, member_account_error: '' };
  }],
  ['PUT', /^\/licenses\/([^/]+)\/revoke$/, ({ p, b }) => { Object.assign(find(db.licenses, p[1], 'lisensi'), { Status: 'revoked', RevokedReason: b.reason }); return { message: 'lisensi direvoke' }; }],
  ['POST', /^\/licenses\/([^/]+)\/resend$/, ({ p }) => { find(db.licenses, p[1], 'lisensi'); return { message: 'lisensi terkirim' }; }],
  ['GET', /^\/projects$/, () => [...db.projects].reverse()],
  ['POST', /^\/projects$/, ({ b }) => { if (!b.name) throw new E(400, 'name wajib diisi'); const p = { ID: id(), Name: b.name, Description: b.description, Status: b.status || 'plan', Priority: b.priority || 'medium', ClientID: b.client_id || null, StartDate: b.start_date || null, EndDate: b.end_date || null, ContractValue: null, Currency: 'IDR' }; db.projects.push(p); return p; }],
  ['PUT', /^\/projects\/([^/]+)$/, ({ p, b }) => { const v = find(db.projects, p[1], 'project'); for (const [k, f] of [['name', 'Name'], ['description', 'Description'], ['status', 'Status'], ['priority', 'Priority']]) if (b[k]) v[f] = b[k]; Object.assign(v, { ClientID: b.client_id || null, StartDate: b.start_date || null, EndDate: b.end_date || null }); return v; }],
  ['PATCH', /^\/projects\/([^/]+)\/contract-value$/, ({ p, b }) => { Object.assign(find(db.projects, p[1], 'project'), { ContractValue: b.contract_value == null ? null : dec(b.contract_value), Currency: b.currency }); return {}; }],
  ['POST', /^\/projects\/([^/]+)\/archive$/, ({ p }) => { find(db.projects, p[1], 'project').Status = 'archived'; return {}; }],
  ['GET', /^\/content\/posts$/, () => (db.posts.length ? [...db.posts].reverse() : null)],
  ['POST', /^\/content\/posts$/, ({ b }) => { if (!b.title) throw new E(400, 'title wajib diisi'); const c = { ID: id(), Title: b.title, Content: b.content, ContentType: b.content_type, MediaType: '', Status: b.status || 'draft', ScheduledAt: b.scheduled_at ?? null, PublishedAt: null, CreatedAt: now() }; db.posts.push(c); return c; }],
  ['GET', /^\/content\/posts\/([^/]+)$/, ({ p }) => ({ post: find(db.posts, p[1], 'konten'), platforms: [] })],
  ['PUT', /^\/content\/posts\/([^/]+)$/, ({ p, b }) => { const c = find(db.posts, p[1], 'konten'); Object.assign(c, { Content: b.content ?? '', ContentType: b.content_type ?? '', MediaType: b.media_type ?? '' }); if (b.title) c.Title = b.title; if (b.status) c.Status = b.status; if (b.scheduled_at) c.ScheduledAt = b.scheduled_at; return {}; }],
  ['POST', /^\/content\/posts\/([^/]+)\/publish$/, ({ p }) => { Object.assign(find(db.posts, p[1], 'konten'), { Status: 'published', PublishedAt: now() }); return {}; }],
  ['DELETE', /^\/content\/posts\/([^/]+)$/, ({ p }) => { db.posts = db.posts.filter(c => c.ID !== p[1]); return {}; }],
];

http.createServer((req, res) => {
  let raw = ''; req.on('data', d => (raw += d)); req.on('end', () => {
    const url = new URL(req.url, 'http://x'), out = (s, v) => { res.writeHead(s, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(v)); };
    if (url.pathname === '/__state') return out(200, { ...db, tokens: db.tokens.size });
    if (url.pathname === '/__set') { Object.assign(db, JSON.parse(raw)); return out(200, {}); }
    const path = url.pathname.replace(/^\/api\/v1/, ''); db.requests.push(`${req.method} ${path}${url.search}`);
    try {
      for (const [m, re, fn, open] of routes) {
        const p = m === req.method && path.match(re); if (!p) continue;
        const key = req.headers['x-api-key'], jwt = (req.headers.authorization || '').replace('Bearer ', '');
        if (!open && !(key ? db.keys.some(k => k.key === key) : db.tokens.has(jwt))) throw new E(401, 'unauthorized');
        const data = fn({ p, b: raw ? JSON.parse(raw) : {} });
        if (Buffer.isBuffer(data)) { res.writeHead(200, { 'Content-Type': 'application/pdf' }); return res.end(data); }
        return out(200, { success: true, data });
      }
      throw new E(404, 'rute tidak ada');
    } catch (e) { out(e.status || 500, { success: false, error: { message: e.message } }); }
  });
}).listen(+process.argv[2] || 0, '127.0.0.1', function () { console.log(this.address().port); });
