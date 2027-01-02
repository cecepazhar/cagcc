//! GCC server client (`gcc.fathforce.com`): sign-in, invoices, transactions, clients, licences.
//!
//! The server is the only source of truth; nothing is cached here. Rules the server's JSON API
//! does not enforce itself (editing a paid invoice, deleting a generated transaction, dropping a
//! discount on update) are enforced in this module, so no caller can skip them.
//!
//! With "remember me" the 24-hour login token is exchanged for an API key that is kept in the
//! encrypted vault database and deleted on the server at sign-out. The key never reaches the UI.

use crate::db;
use crate::error::{AuthError, CafError, DbError, IoError, ValidationError};
use chrono::NaiveDate;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

const DEFAULT_BASE_URL: &str = "https://gcc.fathforce.com";
const KV_KEY: &str = "gcc.api_key";
const KV_KEY_ID: &str = "gcc.api_key_id";
const KV_USER: &str = "gcc.user";
/// The server silently falls back to 50 rows for anything above 200.
pub const LIST_LIMIT: usize = 200;
/// Content posts have a lower cap; asking for more also falls back to 50.
pub const CONTENT_LIMIT: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GccUser {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: String,
}

#[derive(Clone)]
enum Credential {
    Bearer(String),
    ApiKey(String),
}

#[derive(Clone)]
struct Session {
    credential: Credential,
    key_id: Option<String>,
    user: GccUser,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LoginOutcome {
    /// `remembered` is false when the user did not ask for it, or the server refused the key.
    SignedIn { user: GccUser, remembered: bool },
    TwoFactor { user_id: String },
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SessionState {
    SignedOut,
    Online { user: GccUser },
    /// A stored sign-in exists but the server could not be reached.
    Offline { user: GccUser },
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Resource {
    Invoices,
    Transactions,
    Clients,
    Licenses,
    Projects,
    Content,
    Services,
    Products,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InvoiceItemInput {
    pub description: String,
    pub qty: u32,
    pub unit_price: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InvoiceInput {
    pub id: Option<String>,
    pub number: String,
    pub client_name: String,
    /// Used when the invoice has no items; otherwise the items decide.
    pub amount: f64,
    pub tax: f64,
    pub issue_date: String,
    pub due_date: String,
    pub notes: String,
    /// Items to add. Saved items cannot be changed through the server's API.
    pub items: Vec<InvoiceItemInput>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TransactionInput {
    pub id: Option<String>,
    pub r#type: String,
    pub category: String,
    pub description: String,
    pub amount: f64,
    pub date: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClientInput {
    pub id: Option<String>,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub company: String,
    pub status: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LicenseInput {
    pub product_sku: String,
    pub plan_tier: String,
    pub customer_name: String,
    pub customer_email: String,
    pub customer_phone: String,
    pub channel: String,
    pub channel_order_id: String,
    pub net_amount: f64,
    pub currency: String,
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProjectInput {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    /// Empty keeps the saved status.
    pub status: String,
    pub priority: String,
    /// The server overwrites client and dates on every update, so send what should stay.
    pub client_id: Option<String>,
    pub start_date: String,
    pub end_date: String,
    pub contract_value: Option<f64>,
    pub currency: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContentInput {
    pub id: Option<String>,
    pub title: String,
    pub content: String,
    pub content_type: String,
    /// `draft` or `scheduled`; empty keeps the saved status of an existing post.
    pub status: String,
    pub scheduled_date: String,
}

// ---- helpers ----

fn invalid(msg: impl Into<String>) -> CafError {
    CafError::Validation(ValidationError::Generic(msg.into()))
}
fn io_err(msg: impl Into<String>) -> CafError {
    CafError::Io(IoError::Generic(msg.into()))
}
fn required(value: &str, label: &str) -> Result<String, CafError> {
    let v = value.trim();
    if v.is_empty() {
        return Err(invalid(format!("{label} wajib diisi")));
    }
    Ok(v.to_string())
}
fn money(value: f64, label: &str, allow_zero: bool) -> Result<f64, CafError> {
    let ok = value.is_finite() && value <= 1e13 && (value > 0.0 || (allow_zero && value == 0.0));
    ok.then_some(value)
        .ok_or_else(|| invalid(format!("{label} tidak valid")))
}
fn date(value: &str, label: &str) -> Result<NaiveDate, CafError> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
        .map_err(|_| invalid(format!("{label} harus berformat YYYY-MM-DD")))
}
/// Create endpoints want RFC 3339, update endpoints a bare date.
fn rfc3339(d: NaiveDate) -> String {
    format!("{d}T00:00:00+07:00")
}
fn id_ok(id: &str) -> Result<&str, CafError> {
    uuid::Uuid::parse_str(id)
        .map(|_| id)
        .map_err(|_| invalid("ID tidak valid"))
}
fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}
/// Amounts arrive as decimal strings.
fn number(v: &Value, key: &str) -> f64 {
    match v.get(key) {
        Some(Value::String(s)) => s.parse().unwrap_or(0.0),
        Some(n) => n.as_f64().unwrap_or(0.0),
        None => 0.0,
    }
}

/// `GCC_BASE_URL` overrides the server for tests. HTTPS only, except exact loopback hosts.
fn base_url() -> Result<String, CafError> {
    let url = std::env::var("GCC_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
    let url = url.trim_end_matches('/').to_string();
    let loopback = url
        .strip_prefix("http://")
        .and_then(|rest| rest.split([':', '/']).next())
        .is_some_and(|host| host == "127.0.0.1" || host == "localhost");
    if url.starts_with("https://") || loopback {
        Ok(url)
    } else {
        Err(io_err("Alamat server GCC harus memakai HTTPS"))
    }
}

fn agent(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout)))
        .http_status_as_error(false)
        // Credentials must never follow a redirect to another host.
        .max_redirects(0)
        .build()
        .new_agent()
}

struct Reply {
    status: u16,
    body: Vec<u8>,
}

fn send(
    method: &str,
    path: &str,
    body: Option<&Value>,
    auth: Option<&Credential>,
) -> Result<Reply, CafError> {
    let payload = match body {
        Some(v) => serde_json::to_vec(v).map_err(|e| io_err(e.to_string()))?,
        None => Vec::new(),
    };
    let mut req = ureq::http::Request::builder()
        .method(method)
        .uri(format!("{}/api/v1{path}", base_url()?))
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("X-CA-App-Id", "com.fathforce.cagcc");
    req = match auth {
        Some(Credential::Bearer(t)) => req.header("Authorization", format!("Bearer {t}")),
        Some(Credential::ApiKey(k)) => req.header("X-API-Key", k),
        None => req,
    };
    let req = req.body(payload).map_err(|e| io_err(e.to_string()))?;
    // The start-up check must not hold the window for long when the network is down.
    let timeout = if path == "/auth/me" { 8 } else { 30 };
    let mut resp = agent(timeout).run(req).map_err(|e| {
        let hint = if method == "GET" {
            ""
        } else {
            " Status permintaan ini belum pasti: muat ulang daftar sebelum mencoba lagi."
        };
        // The app recognises "offline" by the words "tidak bisa dihubungi" (gccSession.svelte.ts).
        io_err(format!("Server GCC tidak bisa dihubungi ({e}).{hint}"))
    })?;
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| io_err(format!("Jawaban GCC terputus: {e}")))?;
    Ok(Reply { status, body })
}

/// Unwraps `{success, data}` / `{success, error}`.
fn unwrap_reply(reply: &Reply) -> Result<Value, CafError> {
    let parsed: Option<Value> = serde_json::from_slice(&reply.body).ok();
    if (200..300).contains(&reply.status) {
        let mut v = parsed.ok_or_else(|| io_err("Jawaban GCC bukan JSON"))?;
        return Ok(v.get_mut("data").map(Value::take).unwrap_or(v));
    }
    let message = parsed
        .as_ref()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.get("message"))
                .or_else(|| v.get("error"))
        })
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("GCC menjawab dengan status {}", reply.status));
    Err(match reply.status {
        401 => CafError::Auth(AuthError::Generic(message)),
        403 => CafError::Auth(AuthError::Generic(format!("Akses ditolak: {message}"))),
        400 | 409 | 422 => invalid(message),
        _ => io_err(format!("{message} (HTTP {})", reply.status)),
    })
}

fn current() -> Result<Session, CafError> {
    SESSION
        .lock()
        .clone()
        .ok_or(CafError::Auth(AuthError::Unauthorized))
}

fn call_raw(method: &str, path: &str, body: Option<&Value>) -> Result<Reply, CafError> {
    let session = current()?;
    let reply = send(method, path, body, Some(&session.credential))?;
    if reply.status == 401 {
        // Distinct code (GCC-AUTH-001) so the UI can ask to sign in again.
        return Err(CafError::Auth(AuthError::Unauthorized));
    }
    Ok(reply)
}
fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value, CafError> {
    unwrap_reply(&call_raw(method, path, body)?)
}

// ---- stored sign-in ----

fn kv_get(key: &str) -> Result<Option<String>, CafError> {
    let conn = db::open()?;
    let mut stmt = conn
        .prepare("SELECT value FROM app_kv WHERE key = ?1")
        .map_err(|e| CafError::Db(DbError::Generic(e.to_string())))?;
    let mut rows = stmt
        .query([key])
        .map_err(|e| CafError::Db(DbError::Generic(e.to_string())))?;
    match rows.next() {
        Ok(Some(row)) => row
            .get(0)
            .map(Some)
            .map_err(|e| CafError::Db(DbError::Generic(e.to_string()))),
        Ok(None) => Ok(None),
        Err(e) => Err(CafError::Db(DbError::Generic(e.to_string()))),
    }
}

fn store_session(key: &str, key_id: &str, user: &GccUser) -> Result<(), CafError> {
    let user = serde_json::to_string(user).map_err(|e| io_err(e.to_string()))?;
    db::open()?
        .execute(
            "INSERT OR REPLACE INTO app_kv (key, value) VALUES (?1, ?2), (?3, ?4), (?5, ?6)",
            [KV_KEY, key, KV_KEY_ID, key_id, KV_USER, &user],
        )
        .map_err(|e| CafError::Db(DbError::Generic(e.to_string())))?;
    Ok(())
}

fn clear_stored() -> Result<(), CafError> {
    db::open()?
        .execute(
            "DELETE FROM app_kv WHERE key IN (?1, ?2, ?3)",
            [KV_KEY, KV_KEY_ID, KV_USER],
        )
        .map_err(|e| CafError::Db(DbError::Generic(e.to_string())))?;
    Ok(())
}

// ---- sign-in ----

fn device_name() -> String {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| std::env::consts::OS.to_string());
    format!("CAGCC {host}")
}

fn parse_user(v: &Value) -> Result<GccUser, CafError> {
    serde_json::from_value(v.clone()).map_err(|_| io_err("Data akun dari GCC tidak lengkap"))
}

/// Opens the session; with `remember` also stores an API key for the next start.
fn establish(data: &Value, remember: bool) -> Result<LoginOutcome, CafError> {
    let token = text(data, "token");
    let user = parse_user(data.get("user").unwrap_or(&Value::Null))?;
    if token.is_empty() {
        return Err(io_err("GCC tidak mengirim token masuk"));
    }
    let bearer = Credential::Bearer(token);
    let mut session = Session {
        credential: bearer.clone(),
        key_id: None,
        user: user.clone(),
    };
    let mut remembered = false;
    if remember {
        let body = json!({"name": device_name(), "role": user.role});
        let made = send("POST", "/api-keys", Some(&body), Some(&bearer))
            .and_then(|r| unwrap_reply(&r));
        if let Ok(key) = made {
            let (secret, id) = (text(&key, "key"), text(&key, "id"));
            if !secret.is_empty() && store_session(&secret, &id, &user).is_ok() {
                session.credential = Credential::ApiKey(secret);
                session.key_id = Some(id);
                remembered = true;
            }
        }
    }
    *SESSION.lock() = Some(session);
    Ok(LoginOutcome::SignedIn { user, remembered })
}

pub fn login(email: &str, password: &str, remember: bool) -> Result<LoginOutcome, CafError> {
    let body = json!({
        "email": required(email, "Email")?,
        "password": password,
        "remember": remember,
    });
    if password.is_empty() {
        return Err(invalid("Password wajib diisi"));
    }
    let data = unwrap_reply(&send("POST", "/auth/login", Some(&body), None)?)?;
    if data.get("two_factor_required").and_then(Value::as_bool) == Some(true) {
        return Ok(LoginOutcome::TwoFactor {
            user_id: text(&data, "user_id"),
        });
    }
    establish(&data, remember)
}

pub fn login_2fa(user_id: &str, code: &str, remember: bool) -> Result<LoginOutcome, CafError> {
    let body = json!({"user_id": id_ok(user_id)?, "code": required(code, "Kode 2FA")?});
    let data = unwrap_reply(&send("POST", "/auth/login/2fa", Some(&body), None)?)?;
    establish(&data, remember)
}

/// Restores the stored sign-in and checks it against the server.
pub fn session() -> Result<SessionState, CafError> {
    if SESSION.lock().is_none() {
        let stored = (kv_get(KV_KEY)?, kv_get(KV_USER)?);
        let (Some(key), Some(user)) = stored else {
            return Ok(SessionState::SignedOut);
        };
        let Ok(user) = serde_json::from_str::<GccUser>(&user) else {
            return Ok(SessionState::SignedOut);
        };
        *SESSION.lock() = Some(Session {
            credential: Credential::ApiKey(key),
            key_id: kv_get(KV_KEY_ID)?,
            user,
        });
    }
    let known = current()?.user;
    match call("GET", "/auth/me", None) {
        Ok(me) => {
            let user = parse_user(&me)?;
            if let Some(s) = SESSION.lock().as_mut() {
                s.user = user.clone();
            }
            Ok(SessionState::Online { user })
        }
        Err(CafError::Auth(_)) => {
            *SESSION.lock() = None;
            clear_stored()?;
            Ok(SessionState::SignedOut)
        }
        Err(_) => Ok(SessionState::Offline { user: known }),
    }
}

/// Signs out here in every case. Returns false when the API key could not be deleted on the server.
pub fn logout() -> Result<bool, CafError> {
    let session = SESSION.lock().take();
    clear_stored()?;
    let Some(Session {
        credential,
        key_id: Some(id),
        ..
    }) = session
    else {
        return Ok(true);
    };
    let path = format!("/api-keys/{}", id_ok(&id)?);
    Ok(send("DELETE", &path, None, Some(&credential)).is_ok_and(|r| r.status == 200))
}

// ---- lists ----

pub fn list(resource: Resource) -> Result<Vec<Value>, CafError> {
    let path = match resource {
        Resource::Invoices => "/finance/invoices",
        Resource::Transactions => "/finance/transactions",
        Resource::Clients => "/clients",
        Resource::Licenses => "/licenses",
        Resource::Projects => "/projects",
        Resource::Content => "/content/posts",
        Resource::Services => "/finance/services",
        Resource::Products => "/products",
    };
    let limit = match resource {
        Resource::Content => CONTENT_LIMIT,
        _ => LIST_LIMIT,
    };
    let data = call("GET", &format!("{path}?limit={limit}"), None)?;
    let rows = match data {
        Value::Object(mut o) => o.remove("items").unwrap_or(Value::Null),
        other => other,
    };
    match rows {
        Value::Array(rows) => Ok(rows),
        Value::Null => Ok(Vec::new()),
        _ => Err(io_err("Bentuk daftar dari GCC tidak dikenali")),
    }
}

// ---- invoices ----

pub fn invoice_get(id: &str) -> Result<Value, CafError> {
    call("GET", &format!("/finance/invoices/{}", id_ok(id)?), None)
}

fn check_items(items: &[InvoiceItemInput]) -> Result<f64, CafError> {
    let mut sum = 0.0;
    for (n, item) in items.iter().enumerate() {
        required(&item.description, &format!("Deskripsi item {}", n + 1))?;
        if item.qty == 0 {
            return Err(invalid(format!("Jumlah item {} minimal 1", n + 1)));
        }
        sum += money(item.unit_price, &format!("Harga item {}", n + 1), true)?
            * f64::from(item.qty);
    }
    Ok(sum)
}

/// Adds items, then restores amount, tax and dates: the server recomputes them with a fixed
/// 11% tax after every added item.
fn add_items(id: &str, items: &[InvoiceItemInput], body: &Value) -> Result<(), CafError> {
    let path = format!("/finance/invoices/{id}");
    let mut failed = None;
    for (n, item) in items.iter().enumerate() {
        let payload = json!({"description": item.description.trim(), "qty": item.qty, "unit_price": item.unit_price});
        if let Err(e) = call("POST", &format!("{path}/items"), Some(&payload)) {
            failed = Some((n, e));
            break;
        }
    }
    let Some((done, error)) = failed else {
        return call("PUT", &path, Some(body)).map(|_| ());
    };
    Err(io_err(format!(
        "Invoice sudah tersimpan, tetapi baru {done} dari {} item masuk: {error}. Buka invoice itu dan tambahkan sisanya; total dan pajaknya juga perlu disimpan ulang.",
        items.len()
    )))
}

pub fn invoice_save(input: &InvoiceInput) -> Result<Value, CafError> {
    let issue = date(&input.issue_date, "Tanggal terbit")?;
    let due = date(&input.due_date, "Jatuh tempo")?;
    if due < issue {
        return Err(invalid("Jatuh tempo tidak boleh sebelum tanggal terbit"));
    }
    let added = check_items(&input.items)?;
    let tax = money(input.tax, "Pajak", true)?;
    let mut body = json!({
        "number": required(&input.number, "Nomor invoice")?,
        "client_name": required(&input.client_name, "Nama klien")?,
        "tax": tax, "status": "draft", "notes": input.notes.trim(),
        "issue_date": issue.to_string(), "due_date": due.to_string(),
    });
    let Some(id) = &input.id else {
        let amount = if input.items.is_empty() { input.amount } else { added };
        body["amount"] = json!(money(amount, "Nilai invoice", false)?);
        let mut create = body.clone();
        create["issue_date"] = json!(rfc3339(issue));
        create["due_date"] = json!(rfc3339(due));
        let made = call("POST", "/finance/invoices", Some(&create))?;
        let id = text(&made, "ID");
        if !input.items.is_empty() {
            add_items(id_ok(&id)?, &input.items, &body)?;
        }
        return invoice_get(&id);
    };
    let old = invoice_get(id)?;
    let inv = old.get("invoice").unwrap_or(&Value::Null);
    let status = text(inv, "Status");
    if status == "paid" || status == "cancelled" {
        return Err(invalid("Invoice yang sudah lunas atau dibatalkan tidak bisa diubah"));
    }
    if number(inv, "Discount") != 0.0 {
        return Err(invalid(
            "Invoice ini punya diskon. Ubah lewat GCC web, karena API akan menghapus diskonnya dari total",
        ));
    }
    let saved: f64 = old
        .get("items")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|i| number(i, "Total")).sum())
        .unwrap_or(0.0);
    let has_items = saved > 0.0 || !input.items.is_empty();
    let amount = if has_items { saved + added } else { input.amount };
    body["amount"] = json!(money(amount, "Nilai invoice", false)?);
    // The update endpoint writes whatever status it gets; keep the real one.
    body["status"] = json!(status);
    if input.items.is_empty() {
        call("PUT", &format!("/finance/invoices/{id}"), Some(&body))?;
    } else {
        add_items(id, &input.items, &body)?;
    }
    invoice_get(id)
}

/// The customer-facing page of an invoice. An invoice without a token gets one; an existing
/// token is kept, because replacing it would break links already shared.
pub fn invoice_public_link(id: &str) -> Result<String, CafError> {
    let detail = invoice_get(id)?;
    let mut token = text(detail.get("invoice").unwrap_or(&Value::Null), "PublicToken");
    if token.is_empty() {
        let path = format!("/finance/invoices/{id}/public-token");
        token = text(&call("POST", &path, None)?, "public_token");
    }
    // The token goes into a URL the user hands to someone else.
    // GCC encodes the token with base64.URLEncoding, so it may end with '=' padding.
    if token.is_empty()
        || !token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '=')
    {
        return Err(io_err("GCC tidak memberi link publik untuk invoice ini"));
    }
    Ok(format!("{}/p/inv/{token}", base_url()?))
}

pub fn invoice_status(id: &str, status: &str) -> Result<Value, CafError> {
    let path = format!("/finance/invoices/{}/status", id_ok(id)?);
    call("POST", &path, Some(&json!({"status": status, "note": "CAGCC"})))
}

pub fn invoice_delete(id: &str) -> Result<(), CafError> {
    call("DELETE", &format!("/finance/invoices/{}", id_ok(id)?), None).map(|_| ())
}

/// Saves the server-rendered PDF to a path the user picked.
pub fn invoice_pdf(id: &str, target: &Path) -> Result<(), CafError> {
    let is_pdf = target
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    if !target.is_absolute() || !is_pdf {
        return Err(invalid("Lokasi simpan harus berkas .pdf"));
    }
    let path = format!("/finance/invoices/{}/download", id_ok(id)?);
    let reply = call_raw("GET", &path, None)?;
    if reply.status != 200 || !reply.body.starts_with(b"%PDF") {
        unwrap_reply(&reply)?;
        return Err(io_err("GCC tidak mengirim berkas PDF"));
    }
    std::fs::write(target, &reply.body).map_err(|e| io_err(format!("Gagal menyimpan PDF: {e}")))
}

// ---- transactions ----

/// Rows created by an invoice payment or a licence sale belong to that record.
fn manual_transaction(id: &str) -> Result<String, CafError> {
    let path = format!("/finance/transactions/{}", id_ok(id)?);
    let source = text(&call("GET", &path, None)?, "Source");
    if source.is_empty() || source == "manual" {
        return Ok(path);
    }
    Err(invalid(
        "Transaksi ini dibuat otomatis dari invoice atau penjualan lisensi, jadi tidak bisa diubah di sini",
    ))
}

pub fn transaction_save(input: &TransactionInput) -> Result<Value, CafError> {
    if input.r#type != "income" && input.r#type != "expense" {
        return Err(invalid("Jenis transaksi harus pemasukan atau pengeluaran"));
    }
    let day = date(&input.date, "Tanggal")?;
    let mut body = json!({
        "type": input.r#type, "category": required(&input.category, "Kategori")?,
        "description": input.description.trim(), "amount": money(input.amount, "Nilai", false)?,
        "transaction_date": day.to_string(),
    });
    match &input.id {
        Some(id) => call("PUT", &manual_transaction(id)?, Some(&body)),
        None => {
            body["transaction_date"] = json!(rfc3339(day));
            call("POST", "/finance/transactions", Some(&body))
        }
    }
}

pub fn transaction_delete(id: &str) -> Result<(), CafError> {
    call("DELETE", &manual_transaction(id)?, None).map(|_| ())
}

// ---- clients ----

pub fn client_save(input: &ClientInput) -> Result<Value, CafError> {
    let body = json!({
        "name": required(&input.name, "Nama klien")?, "email": input.email.trim().to_lowercase(),
        "phone": input.phone.trim(), "company": input.company.trim(), "status": input.status,
    });
    let Some(id) = &input.id else {
        return call("POST", "/clients", Some(&body));
    };
    let saved = call("PUT", &format!("/clients/{}", id_ok(id)?), Some(&body))?;
    // The server ignores empty fields instead of clearing them.
    for (sent, stored, label) in [("email", "Email", "email"), ("phone", "Phone", "telepon"), ("company", "Company", "perusahaan")] {
        if text(&body, sent).is_empty() && !text(&saved, stored).is_empty() {
            return Err(invalid(format!(
                "Perubahan lain tersimpan, tetapi GCC tidak bisa mengosongkan {label}"
            )));
        }
    }
    Ok(saved)
}

/// The server has no hard delete: the client becomes inactive.
pub fn client_deactivate(id: &str) -> Result<(), CafError> {
    call("DELETE", &format!("/clients/{}", id_ok(id)?), None).map(|_| ())
}

// ---- licences ----

/// Safe to repeat: the server answers a known channel + order number with the existing licence.
pub fn license_issue(input: &LicenseInput) -> Result<Value, CafError> {
    required(&input.product_sku, "Produk")?;
    required(&input.customer_name, "Nama pembeli")?;
    required(&input.customer_email, "Email pembeli")?;
    required(&input.channel_order_id, "Nomor pesanan")?;
    money(input.net_amount, "Nilai penjualan", true)?;
    let mut body = serde_json::to_value(input).map_err(|e| io_err(e.to_string()))?;
    if input.product_sku == "FOUNDER" {
        body["product_sku"] = json!("ALL_ACCESS");
        body["plan_tier"] = json!("founder");
        body["license_type"] = json!("founder");
    }
    call("POST", "/licenses/issue", Some(&body))
}

pub fn license_revoke(id: &str, reason: &str) -> Result<(), CafError> {
    let body = json!({"reason": required(reason, "Alasan")?});
    call("PUT", &format!("/licenses/{}/revoke", id_ok(id)?), Some(&body)).map(|_| ())
}

pub fn license_resend(id: &str) -> Result<(), CafError> {
    call("POST", &format!("/licenses/{}/resend", id_ok(id)?), Some(&json!({}))).map(|_| ())
}

// ---- projects ----

fn optional_date(value: &str, label: &str) -> Result<Option<NaiveDate>, CafError> {
    if value.trim().is_empty() {
        return Ok(None);
    }
    date(value, label).map(Some)
}

/// Returns a warning when the project was saved but part of the change was not.
pub fn project_save(input: &ProjectInput) -> Result<Option<String>, CafError> {
    let start = optional_date(&input.start_date, "Tanggal mulai")?;
    let end = optional_date(&input.end_date, "Tanggal selesai")?;
    if let (Some(s), Some(e)) = (start, end)
        && e < s
    {
        return Err(invalid("Tanggal selesai tidak boleh sebelum tanggal mulai"));
    }
    if let Some(v) = input.contract_value {
        money(v, "Nilai kontrak", true)?;
    }
    let client = match input.client_id.as_deref() {
        Some(c) if !c.is_empty() => id_ok(c)?,
        _ => "",
    };
    let body = json!({
        "name": required(&input.name, "Nama project")?, "description": input.description.trim(),
        "status": input.status, "priority": input.priority, "client_id": client,
        "start_date": start.map(|d| d.to_string()).unwrap_or_default(),
        "end_date": end.map(|d| d.to_string()).unwrap_or_default(),
    });
    let mut warning = None;
    let id = match &input.id {
        Some(id) => {
            let saved = call("PUT", &format!("/projects/{}", id_ok(id)?), Some(&body))?;
            if input.description.trim().is_empty() && !text(&saved, "Description").is_empty() {
                warning = Some("GCC tidak bisa mengosongkan deskripsi".to_string());
            }
            id.clone()
        }
        None => text(&call("POST", "/projects", Some(&body))?, "ID"),
    };
    // The contract value has its own endpoint; null clears it.
    if input.id.is_some() || input.contract_value.is_some() {
        let currency = match input.currency.trim() {
            "" => "IDR",
            c => c,
        };
        let value = json!({"contract_value": input.contract_value, "currency": currency});
        let path = format!("/projects/{}/contract-value", id_ok(&id)?);
        if let Err(e) = call("PATCH", &path, Some(&value)) {
            warning = Some(format!("Nilai kontrak belum tersimpan: {e}"));
        }
    }
    Ok(warning)
}

/// The server has no delete for projects through this API: they are archived.
pub fn project_archive(id: &str) -> Result<(), CafError> {
    let path = format!("/projects/{}/archive", id_ok(id)?);
    call("POST", &path, Some(&json!({}))).map(|_| ())
}

// ---- content ----

pub fn content_save(input: &ContentInput) -> Result<(), CafError> {
    let status = input.status.as_str();
    if !matches!(status, "" | "draft" | "scheduled") {
        return Err(invalid("Status konten harus draf atau terjadwal"));
    }
    let mut body = json!({
        "title": required(&input.title, "Judul")?, "content": input.content.trim(),
        "content_type": required(&input.content_type, "Jenis konten")?, "status": status,
    });
    if status == "scheduled" {
        body["scheduled_at"] = json!(rfc3339(date(&input.scheduled_date, "Tanggal jadwal")?));
    }
    let Some(id) = &input.id else {
        return call("POST", "/content/posts", Some(&body)).map(|_| ());
    };
    let path = format!("/content/posts/{}", id_ok(id)?);
    // The update writes media_type even when it is not sent.
    let old = call("GET", &path, None)?;
    body["media_type"] = json!(text(old.get("post").unwrap_or(&Value::Null), "MediaType"));
    call("PUT", &path, Some(&body)).map(|_| ())
}

pub fn content_publish(id: &str) -> Result<(), CafError> {
    let path = format!("/content/posts/{}/publish", id_ok(id)?);
    call("POST", &path, Some(&json!({}))).map(|_| ())
}

pub fn content_delete(id: &str) -> Result<(), CafError> {
    call("DELETE", &format!("/content/posts/{}", id_ok(id)?), None).map(|_| ())
}
