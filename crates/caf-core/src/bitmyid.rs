//! bit.my.id client: sign-in and link shortening.
//!
//! bit.my.id's `/api/v1/links` routes are placeholders that answer "ok" without saving anything,
//! so this drives the same form endpoints as its web pages: `POST /auth/login` answers with a
//! `token` cookie, `POST /links` redirects to `/links?created=<slug>` on success.
//!
//! Only the 7-day token is stored (in the encrypted vault database), never the password.

use crate::db;
use crate::error::{CafError, DbError, IoError, ValidationError};
use base64::Engine;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::time::Duration;

const DEFAULT_BASE_URL: &str = "https://bit.my.id";
const KV_TOKEN: &str = "bitmyid.token";
const KV_EMAIL: &str = "bitmyid.email";
/// Remembered short links, so the same destination is not shortened twice.
const KV_LINK_PREFIX: &str = "bitmyid.link.";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BitStatus {
    pub email: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ShortLink {
    pub url: String,
    pub slug: String,
    /// The link already existed for this destination.
    pub reused: bool,
}

fn invalid(msg: impl Into<String>) -> CafError {
    CafError::Validation(ValidationError::Generic(msg.into()))
}
fn io_err(msg: impl Into<String>) -> CafError {
    CafError::Io(IoError::Generic(msg.into()))
}
fn db_err(e: impl ToString) -> CafError {
    CafError::Db(DbError::Generic(e.to_string()))
}
/// A validation error on purpose: an auth error would be read as "the GCC session ended".
fn signed_out() -> CafError {
    invalid("Sesi bit.my.id habis. Masuk lagi.")
}

/// `BITMYID_BASE_URL` overrides the server for tests. HTTPS only, except exact loopback hosts.
fn base_url() -> Result<String, CafError> {
    let url = std::env::var("BITMYID_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
    let url = url.trim_end_matches('/').to_string();
    let loopback = url
        .strip_prefix("http://")
        .and_then(|rest| rest.split([':', '/']).next())
        .is_some_and(|host| host == "127.0.0.1" || host == "localhost");
    if url.starts_with("https://") || loopback {
        Ok(url)
    } else {
        Err(io_err("Alamat bit.my.id harus memakai HTTPS"))
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        // Success is signalled by the redirect itself, and the token must not follow one.
        .max_redirects(0)
        .build()
        .new_agent()
}

fn unreachable_server(e: ureq::Error) -> CafError {
    io_err(format!("bit.my.id tidak bisa dihubungi ({e})"))
}

fn header<'a>(resp: &'a ureq::http::Response<ureq::Body>, name: &str) -> &'a str {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}

fn token_from_cookies(resp: &ureq::http::Response<ureq::Body>) -> Option<String> {
    resp.headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|c| {
            let value = c.strip_prefix("token=")?.split(';').next()?;
            (!value.is_empty()).then(|| value.to_string())
        })
}

/// The JWT's `exp` claim; the signature is the server's business.
fn expired(token: &str, now: i64) -> bool {
    token
        .split('.')
        .nth(1)
        .and_then(|p| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(p)
                .ok()
        })
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("exp").and_then(serde_json::Value::as_i64))
        .is_some_and(|exp| exp <= now)
}

// ---- storage ----

fn kv_get(key: &str) -> Result<Option<String>, CafError> {
    let conn = db::open()?;
    let mut stmt = conn
        .prepare("SELECT value FROM app_kv WHERE key = ?1")
        .map_err(db_err)?;
    let mut rows = stmt.query([key]).map_err(db_err)?;
    match rows.next().map_err(db_err)? {
        Some(row) => row.get(0).map(Some).map_err(db_err),
        None => Ok(None),
    }
}

fn kv_set(key: &str, value: &str) -> Result<(), CafError> {
    db::open()?
        .execute(
            "INSERT OR REPLACE INTO app_kv (key, value) VALUES (?1, ?2)",
            [key, value],
        )
        .map_err(db_err)?;
    Ok(())
}

/// Forgets the token and the remembered links, which belong to that account.
fn clear_stored() -> Result<(), CafError> {
    db::open()?
        .execute("DELETE FROM app_kv WHERE key LIKE 'bitmyid.%'", [])
        .map_err(db_err)?;
    Ok(())
}

fn stored_token() -> Result<Option<String>, CafError> {
    Ok(kv_get(KV_TOKEN)?.filter(|t| !expired(t, chrono::Utc::now().timestamp())))
}

// ---- requests ----

fn request_token(email: &str, password: &str) -> Result<String, CafError> {
    let resp = agent()
        .post(format!("{}/auth/login", base_url()?))
        .send_form([("email", email), ("password", password)])
        .map_err(unreachable_server)?;
    match resp.status().as_u16() {
        302 | 303 => {
            token_from_cookies(&resp).ok_or_else(|| io_err("bit.my.id tidak mengirim token masuk"))
        }
        401 => Err(invalid("Email atau password bit.my.id salah")),
        429 => Err(invalid("Terlalu banyak percobaan. Tunggu satu menit.")),
        s => Err(io_err(format!("bit.my.id menjawab dengan status {s}"))),
    }
}

enum Created {
    Yes,
    SlugTaken,
}

fn post_link(token: &str, destination: &str, slug: &str, title: &str) -> Result<Created, CafError> {
    let mut resp = agent()
        .post(format!("{}/links", base_url()?))
        .header("Authorization", format!("Bearer {token}"))
        .send_form([
            ("slug", slug),
            ("destination", destination),
            ("title", title),
        ])
        .map_err(unreachable_server)?;
    let status = resp.status().as_u16();
    let location = header(&resp, "location").to_string();
    match status {
        302 | 303 if location.contains("created=") => Ok(Created::Yes),
        302 | 303 if location.contains("/auth/login") => Err(signed_out()),
        401 => Err(signed_out()),
        400 => {
            let page = resp.body_mut().read_to_string().unwrap_or_default();
            if page.contains("Terpakai") || page.contains("Tidak Diizinkan") {
                Ok(Created::SlugTaken)
            } else {
                Err(invalid("bit.my.id menolak tautan ini"))
            }
        }
        s => Err(io_err(format!("bit.my.id menjawab dengan status {s}"))),
    }
}

/// True when the slug is still in use, i.e. the link was not deleted on bit.my.id.
fn slug_in_use(token: &str, slug: &str) -> Result<bool, CafError> {
    let mut resp = agent()
        .get(format!("{}/api/v1/links/check-slug", base_url()?))
        .query("slug", slug)
        .header("Authorization", format!("Bearer {token}"))
        .call()
        .map_err(unreachable_server)?;
    match resp.status().as_u16() {
        200 => {
            let body = resp.body_mut().read_to_string().unwrap_or_default();
            let v: serde_json::Value =
                serde_json::from_str(&body).map_err(|_| io_err("Jawaban bit.my.id bukan JSON"))?;
            Ok(v.get("available").and_then(serde_json::Value::as_bool) == Some(false))
        }
        401 => Err(signed_out()),
        s => Err(io_err(format!("bit.my.id menjawab dengan status {s}"))),
    }
}

// ---- input rules ----

/// bit.my.id rewrites anything that is not http(s) when redirecting, so only those work.
fn check_destination(url: &str) -> Result<&str, CafError> {
    let url = url.trim();
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let ok = rest.is_some_and(|r| !r.is_empty() && !r.starts_with('/'))
        && url.len() <= 2048
        && !url.chars().any(|c| c.is_whitespace() || c.is_control());
    ok.then_some(url)
        .ok_or_else(|| invalid("Tautan tujuan harus diawali http:// atau https://"))
}

fn check_slug(slug: &str) -> Result<String, CafError> {
    let slug = slug.trim().to_lowercase();
    let ok = (2..=50).contains(&slug.len())
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !slug.starts_with('-')
        && !slug.ends_with('-');
    ok.then_some(slug).ok_or_else(|| {
        invalid("Nama pendek: 2-50 huruf kecil, angka, atau tanda hubung (tidak di ujung)")
    })
}

/// Unguessable, because a destination such as a public invoice is only protected by its address.
fn random_slug() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..10].to_string()
}

fn cache_key(destination: &str) -> String {
    let digest = Sha256::digest(destination.as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("{KV_LINK_PREFIX}{hex}")
}

fn link(base: &str, slug: String, reused: bool) -> ShortLink {
    ShortLink {
        url: format!("{base}/{slug}"),
        slug,
        reused,
    }
}

// ---- public ----

pub fn status() -> Result<BitStatus, CafError> {
    let email = match stored_token()? {
        Some(_) => kv_get(KV_EMAIL)?,
        None => None,
    };
    Ok(BitStatus { email })
}

pub fn login(email: &str, password: &str) -> Result<BitStatus, CafError> {
    let email = email.trim().to_lowercase();
    if email.is_empty() || password.is_empty() {
        return Err(invalid("Email dan password wajib diisi"));
    }
    let token = request_token(&email, password)?;
    // Another account must not inherit this one's remembered links.
    if kv_get(KV_EMAIL)?.is_some_and(|old| old != email) {
        clear_stored()?;
    }
    kv_set(KV_TOKEN, &token)?;
    kv_set(KV_EMAIL, &email)?;
    Ok(BitStatus { email: Some(email) })
}

pub fn logout() -> Result<(), CafError> {
    clear_stored()
}

/// Without `slug` a random one is used, and an earlier link for the same destination is returned.
pub fn shorten(destination: &str, slug: Option<&str>, title: &str) -> Result<ShortLink, CafError> {
    let destination = check_destination(destination)?;
    let custom = slug
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(check_slug)
        .transpose()?;
    let token = stored_token()?.ok_or_else(signed_out)?;
    let base = base_url()?;
    let key = cache_key(destination);

    if let Some(slug) = custom {
        return match post_link(&token, destination, &slug, title.trim())? {
            Created::Yes => Ok(link(&base, slug, false)),
            Created::SlugTaken => Err(invalid(
                "Nama pendek itu sudah terpakai atau tidak diizinkan",
            )),
        };
    }
    if let Some(slug) = kv_get(&key)?
        && slug_in_use(&token, &slug)?
    {
        return Ok(link(&base, slug, true));
    }
    for _ in 0..3 {
        let slug = random_slug();
        if let Created::Yes = post_link(&token, destination, &slug, title.trim())? {
            kv_set(&key, &slug)?;
            return Ok(link(&base, slug, false));
        }
    }
    Err(io_err("bit.my.id terus menolak nama pendek acak"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destination_must_be_web_url() {
        assert!(check_destination(" https://gcc.fathforce.com/p/inv/abc ").is_ok());
        for bad in [
            "",
            "https://",
            "mailto:a@b.c",
            "javascript:alert(1)",
            "ftp://x",
            "https://a b",
        ] {
            assert!(check_destination(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn slug_rules_match_the_server() {
        assert_eq!(check_slug(" Promo-1 ").unwrap(), "promo-1");
        for bad in ["a", "-ab", "ab-", "a_b", "a/b"] {
            assert!(check_slug(bad).is_err(), "{bad}");
        }
        assert!(check_slug(&random_slug()).is_ok());
        assert_ne!(random_slug(), random_slug());
    }

    #[test]
    fn expiry_comes_from_the_token() {
        let body = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"exp":100}"#);
        let token = format!("h.{body}.s");
        assert!(expired(&token, 100));
        assert!(!expired(&token, 99));
        assert!(!expired("opaque", 100));
    }

    /// Against a real bit.my.id running locally; see `BITMYID_BASE_URL`. Uses no database.
    #[test]
    #[ignore = "needs a local bit.my.id (DEV_MODE=true)"]
    fn live_login_and_create() {
        assert!(
            base_url().unwrap().starts_with("http://"),
            "local server only"
        );
        let email = std::env::var("BITMYID_TEST_EMAIL").unwrap();
        let password = std::env::var("BITMYID_TEST_PASSWORD").unwrap();
        assert!(request_token(&email, "salah-sekali").is_err());
        let token = request_token(&email, &password).unwrap();
        let slug = random_slug();
        assert!(!slug_in_use(&token, &slug).unwrap());
        let dest = "https://example.com/p/inv/abc?x=1&y=2";
        assert!(matches!(
            post_link(&token, dest, &slug, "Uji").unwrap(),
            Created::Yes
        ));
        assert!(slug_in_use(&token, &slug).unwrap());
        assert!(matches!(
            post_link(&token, dest, &slug, "Uji").unwrap(),
            Created::SlugTaken
        ));
        let resp = agent()
            .get(format!("{}/{slug}", base_url().unwrap()))
            .call()
            .unwrap();
        assert_eq!(header(&resp, "location"), dest);
        assert!(post_link("bukan-token", dest, &random_slug(), "Uji").is_err());
    }
}
