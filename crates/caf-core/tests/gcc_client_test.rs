//! The GCC client against `fixtures/gcc-stub.mjs`, which copies the real handlers' behaviour.
//! One test, because session and data directory are process-wide.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use caf_core::gcc::{self, *};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

struct Stub(Child, String);
impl Drop for Stub {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Stub {
    fn start() -> Self {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/gcc-stub.mjs");
        let mut child = Command::new("node")
            .arg(file)
            .stdout(Stdio::piped())
            .spawn()
            .expect("node is needed for this test");
        let mut port = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut port)
            .unwrap();
        Self(child, format!("http://127.0.0.1:{}", port.trim()))
    }
    fn state(&self) -> Value {
        let mut r = ureq::get(format!("{}/__state", self.1)).call().unwrap();
        serde_json::from_str(&r.body_mut().read_to_string().unwrap()).unwrap()
    }
    fn set(&self, v: Value) {
        ureq::post(format!("{}/__set", self.1)).send_json(v).unwrap();
    }
}

fn invoice(number: &str, items: Vec<InvoiceItemInput>) -> InvoiceInput {
    InvoiceInput {
        id: None, number: number.into(), client_name: "Klien Uji".into(), amount: 1_000_000.0, tax: 0.0,
        issue_date: "2026-12-23".into(), due_date: "2026-12-30".into(), notes: String::new(), items,
    }
}
fn item(d: &str, qty: u32, unit_price: f64) -> InvoiceItemInput {
    InvoiceItemInput { description: d.into(), qty, unit_price }
}
fn err<T: std::fmt::Debug>(r: Result<T, caf_core::CafError>) -> String {
    r.expect_err("should fail").to_string()
}

#[test]
fn sign_in_and_crud_follow_the_server_rules() {
    let dir = std::env::temp_dir().join(format!("caf_gcc_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    caf_core::paths::set_custom_data_dir(dir.clone()).unwrap();
    caf_core::vault::ensure_unlocked_key().unwrap();
    let stub = Stub::start();
    // SAFETY: the only test in this binary; no other thread reads the environment yet.
    unsafe { std::env::set_var("GCC_BASE_URL", &stub.1) };

    // Wrong credentials never open a session, whatever the email or password length.
    assert_eq!(gcc::session().unwrap(), SessionState::SignedOut);
    assert!(err(gcc::login("uji@contoh.id", "password-salah", true)).contains("email atau password salah"));
    assert!(gcc::login("cecep@contoh.id", "123456789", true).is_err());
    assert_eq!(gcc::session().unwrap(), SessionState::SignedOut);
    assert_eq!(gcc::list(Resource::Invoices).unwrap_err().code(), "GCC-AUTH-001");

    // Two-factor, then a remembered sign-in that keeps an API key and survives a restart.
    let LoginOutcome::TwoFactor { user_id } = gcc::login("2fa@contoh.id", "rahasia-uji", false).unwrap() else { panic!("2FA expected") };
    assert!(gcc::login_2fa(&user_id, "000000", false).is_err());
    assert!(matches!(gcc::login_2fa(&user_id, "123456", false).unwrap(), LoginOutcome::SignedIn { remembered: false, .. }));
    assert!(matches!(gcc::login("uji@contoh.id", "rahasia-uji", true).unwrap(), LoginOutcome::SignedIn { remembered: true, .. }));
    assert_eq!(stub.state()["keys"].as_array().unwrap().len(), 1);
    assert!(matches!(gcc::session().unwrap(), SessionState::Online { .. }));

    // Invoice with items: the tax we ask for wins over the server's fixed 11%.
    let mut input = invoice("INV-202612-0001", vec![item("Desain", 2, 500_000.0), item("Hosting", 1, 250_000.0)]);
    input.tax = 50_000.0;
    let made = gcc::invoice_save(&input).unwrap();
    let inv = &made["invoice"];
    assert_eq!((inv["Amount"].as_str(), inv["Tax"].as_str(), inv["Total"].as_str()), (Some("1250000"), Some("50000"), Some("1300000")));
    assert_eq!(made["items"].as_array().unwrap().len(), 2);
    assert_eq!(&inv["DueDate"].as_str().unwrap()[..10], "2026-12-30");
    let id = inv["ID"].as_str().unwrap().to_string();

    // The public link gets a token once and then keeps it.
    let link = gcc::invoice_public_link(&id).unwrap();
    assert!(link.starts_with(&format!("{}/p/inv/tok", stub.1)), "{link}");
    assert!(link.ends_with('='), "base64url padding must be kept: {link}");
    assert_eq!(gcc::invoice_public_link(&id).unwrap(), link);

    // Editing keeps the status and existing items, and can add one.
    gcc::invoice_status(&id, "sent").unwrap();
    input.id = Some(id.clone());
    input.items = vec![item("Domain", 1, 150_000.0)];
    let edited = gcc::invoice_save(&input).unwrap();
    assert_eq!((edited["invoice"]["Status"].as_str(), edited["invoice"]["Total"].as_str()), (Some("sent"), Some("1450000")));
    assert!(gcc::invoice_delete(&id).is_err(), "a sent invoice must not be deletable");

    // Paid: creates one income row, then neither can be edited.
    gcc::invoice_status(&id, "paid").unwrap();
    assert!(err(gcc::invoice_save(&input)).contains("lunas"));
    let tx = gcc::list(Resource::Transactions).unwrap();
    assert_eq!((tx.len(), tx[0]["Amount"].as_str()), (1, Some("1450000")));
    assert!(err(gcc::transaction_delete(tx[0]["ID"].as_str().unwrap())).contains("otomatis"));

    // A failing item is reported, never hidden.
    stub.set(json!({"failItem": 2}));
    let msg = err(gcc::invoice_save(&invoice("INV-202612-0002", vec![item("a", 1, 1.0), item("b", 1, 1.0)])));
    assert!(msg.contains("baru 1 dari 2 item"), "{msg}");

    // A discount set on the web is protected.
    let mut state = stub.state();
    state["invoices"][1]["Discount"] = json!("5000");
    let discounted = state["invoices"][1]["ID"].as_str().unwrap().to_string();
    stub.set(json!({"invoices": state["invoices"]}));
    let mut disc = invoice("INV-202612-0002", vec![]);
    disc.id = Some(discounted.clone());
    assert!(err(gcc::invoice_save(&disc)).contains("diskon"));
    gcc::invoice_delete(&discounted).unwrap();

    // PDF goes only to an absolute .pdf path.
    assert!(gcc::invoice_pdf(&id, &dir.join("x.txt")).is_err());
    gcc::invoice_pdf(&id, &dir.join("x.pdf")).unwrap();
    assert!(std::fs::read(dir.join("x.pdf")).unwrap().starts_with(b"%PDF"));

    // Transactions and clients.
    let mut t = TransactionInput { id: None, r#type: "expense".into(), category: "Server".into(), description: String::new(), amount: 99_000.0, date: "2026-12-01".into() };
    let saved = gcc::transaction_save(&t).unwrap();
    t.id = saved["ID"].as_str().map(str::to_string);
    t.amount = 100_000.0;
    assert_eq!(gcc::transaction_save(&t).unwrap()["Amount"], "100000");
    gcc::transaction_delete(t.id.as_deref().unwrap()).unwrap();
    let mut c = ClientInput { id: None, name: "PT Uji".into(), email: "A@Uji.id".into(), phone: "0812".into(), company: String::new(), status: "active".into() };
    let saved = gcc::client_save(&c).unwrap();
    assert_eq!(saved["Email"], "a@uji.id");
    c.id = saved["ID"].as_str().map(str::to_string);
    c.phone = String::new();
    assert!(err(gcc::client_save(&c)).contains("mengosongkan telepon"));
    gcc::client_deactivate(c.id.as_deref().unwrap()).unwrap();
    assert_eq!(gcc::list(Resource::Clients).unwrap()[0]["Status"], "inactive");

    // Licences: repeating an order returns the same key; unknown products are refused.
    let mut l = LicenseInput { product_sku: "CATERM".into(), plan_tier: "lifetime".into(), customer_name: "Pembeli".into(), customer_email: "beli@uji.id".into(), customer_phone: String::new(), channel: "manual".into(), channel_order_id: "ORD-1".into(), net_amount: 299_000.0, currency: "IDR".into(), notes: String::new() };
    let first = gcc::license_issue(&l).unwrap();
    let again = gcc::license_issue(&l).unwrap();
    assert_eq!((again["already_processed"].as_bool(), &again["license_key"]), (Some(true), &first["license_key"]));
    (l.product_sku, l.channel_order_id) = ("FOUNDER".into(), "ORD-2".into());
    assert_eq!(gcc::license_issue(&l).unwrap()["max_devices"], 7);
    (l.product_sku, l.channel_order_id) = ("SAPTADAYA".into(), "ORD-3".into());
    assert!(gcc::license_issue(&l).is_err());
    let rows = gcc::list(Resource::Licenses).unwrap();
    assert_eq!(rows.len(), 2);
    let lic = rows[0]["ID"].as_str().unwrap();
    assert!(gcc::license_revoke(lic, " ").is_err());
    gcc::license_revoke(lic, "refund").unwrap();
    assert_eq!(gcc::list(Resource::Content).unwrap().len(), 0);

    projects_and_content(&stub);

    // Path injection through an ID is impossible.
    assert!(gcc::invoice_delete("../clients").is_err());

    // Sign-out deletes the key on the server; an unreachable or non-HTTPS server is an error.
    assert!(gcc::logout().unwrap());
    assert_eq!(stub.state()["keys"].as_array().unwrap().len(), 0);
    assert_eq!(gcc::session().unwrap(), SessionState::SignedOut);
    gcc::login("uji@contoh.id", "rahasia-uji", true).unwrap();
    drop(stub);
    assert!(matches!(gcc::session().unwrap(), SessionState::Offline { .. }));
    assert!(err(gcc::client_save(&c)).contains("belum pasti"));
    unsafe { std::env::set_var("GCC_BASE_URL", "http://localhost.jahat.id") };
    assert!(err(gcc::login("a@b.id", "x", false)).contains("HTTPS"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Part of the one test above: same stub and data directory, its own unremembered sign-in.
fn projects_and_content(stub: &Stub) {
    let mut project = ProjectInput {
        id: None, name: "Situs".into(), description: "Awal".into(), status: "plan".into(), priority: "medium".into(),
        client_id: None, start_date: "2026-12-01".into(), end_date: "2026-12-31".into(),
        contract_value: Some(2_000_000.0), currency: "IDR".into(),
    };
    assert_eq!(gcc::project_save(&project).unwrap(), None);
    let saved = stub.state()["projects"][0].clone();
    assert_eq!(saved["ContractValue"], "2000000");

    // Clearing the value works; the server cannot clear a description and we say so.
    project.id = saved["ID"].as_str().map(str::to_string);
    project.description = String::new();
    project.contract_value = None;
    assert!(gcc::project_save(&project).unwrap().unwrap().contains("deskripsi"));
    assert_eq!(stub.state()["projects"][0]["ContractValue"], Value::Null);
    gcc::project_archive(project.id.as_deref().unwrap()).unwrap();
    assert_eq!(stub.state()["projects"][0]["Status"], "archived");

    let mut post = ContentInput {
        id: None, title: "Judul".into(), content: "Isi".into(), content_type: "post".into(),
        status: "scheduled".into(), scheduled_date: String::new(),
    };
    assert!(err(gcc::content_save(&post)).contains("Tanggal jadwal"));
    post.scheduled_date = "2027-01-05".into();
    gcc::content_save(&post).unwrap();
    let id = stub.state()["posts"][0]["ID"].as_str().unwrap().to_string();
    gcc::content_publish(&id).unwrap();

    // Editing a published post keeps its status.
    post.id = Some(id.clone());
    post.status = String::new();
    post.title = "Judul baru".into();
    gcc::content_save(&post).unwrap();
    let now = stub.state()["posts"][0].clone();
    assert_eq!((now["Title"].as_str(), now["Status"].as_str()), (Some("Judul baru"), Some("published")));
    gcc::content_delete(&id).unwrap();
    assert_eq!(gcc::list(Resource::Content).unwrap().len(), 0);
}
