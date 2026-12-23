//! Env Hub — live view over every project on this machine.
//!
//! The scanning itself is done by `env-context` (a dependency-free Node service that lives in the
//! owner's notes vault). This module only talks to it over loopback, and starts it when it is
//! not running yet. No project data is stored here or in the repository.

use crate::error::{CafError, IoError, ValidationError};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const DEFAULT_PORT: u16 = 7717;
const REL_DIR: &str = "12 - AI Context/env-context";
/// Exit code `env-context` uses when its port is taken.
const EXIT_PORT_BUSY: i32 = 3;

static CHILD: Mutex<Option<Child>> = Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvHubStatus {
    Ready,
    Starting,
    NotInstalled,
    NodeMissing,
    PortBusy,
    StartFailed,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnvHubState {
    pub status: EnvHubStatus,
    /// Scan metadata (`ver`, `at`, `ms`, …); null until `status` is `ready`.
    pub meta: Value,
    /// Full snapshot, or null when the caller already holds version `meta.ver`.
    pub data: Value,
}

impl EnvHubState {
    fn pending(status: EnvHubStatus) -> Self {
        Self {
            status,
            meta: Value::Null,
            data: Value::Null,
        }
    }
}

enum Reply {
    Unreachable,
    Http(u16, String),
}

fn io_err(msg: impl Into<String>) -> CafError {
    CafError::Io(IoError::Generic(msg.into()))
}

fn port() -> u16 {
    std::env::var("GCC_ENV_CONTEXT_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

fn valid_token(s: &str) -> Result<&str, CafError> {
    let ok = !s.is_empty()
        && s.len() <= 80
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    ok.then_some(s)
        .ok_or(CafError::Validation(ValidationError::InvalidFormat))
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        // Loopback only: never send project data through a configured system proxy.
        .proxy(None)
        .build()
        .new_agent()
}

fn read(result: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Reply, CafError> {
    match result {
        Ok(mut resp) => {
            let status = resp.status().as_u16();
            let body = resp
                .body_mut()
                .with_config()
                .limit(32 * 1024 * 1024)
                .read_to_string()
                .map_err(|e| io_err(format!("env-context: {e}")))?;
            Ok(Reply::Http(status, body))
        }
        Err(ureq::Error::Io(_) | ureq::Error::ConnectionFailed) => Ok(Reply::Unreachable),
        Err(e) => Err(io_err(format!("env-context: {e}"))),
    }
}

fn get(port: u16, path: &str) -> Result<Reply, CafError> {
    let url = format!("http://127.0.0.1:{port}{path}");
    read(agent(Duration::from_secs(10)).get(&url).call())
}

fn base_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if cfg!(windows) {
        dirs.push(PathBuf::from("C:/Notes/notes"));
    }
    if let Some(base) = directories::BaseDirs::new() {
        dirs.push(base.home_dir().join("Notes/notes"));
        dirs.push(base.home_dir().join("Notes"));
    }
    dirs
}

/// `GCC_ENV_CONTEXT_DIR` wins; otherwise the usual vault locations. Deliberately not settable
/// from the UI: whatever is found here gets executed.
fn locate(override_dir: Option<PathBuf>, bases: &[PathBuf]) -> Option<PathBuf> {
    override_dir
        .into_iter()
        .chain(bases.iter().map(|b| b.join(REL_DIR)))
        .find(|d| d.join("server.mjs").is_file())
}

fn node_binary() -> PathBuf {
    if cfg!(windows) {
        let installed = std::env::var_os("ProgramFiles")
            .map(|p| PathBuf::from(p).join("nodejs").join("node.exe"))
            .filter(|p| p.is_file());
        if let Some(path) = installed {
            return path;
        }
    }
    PathBuf::from("node")
}

fn spawn(node: &Path, dir: &Path) -> std::io::Result<Child> {
    let mut cmd = Command::new(node);
    // `--parent` makes the service exit together with this app, even after a crash.
    cmd.arg("server.mjs")
        .arg("--parent")
        .arg(std::process::id().to_string())
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn()
}

fn ensure_started() -> EnvHubStatus {
    let mut slot = CHILD.lock();
    if let Some(child) = slot.as_mut() {
        match child.try_wait() {
            Ok(None) => return EnvHubStatus::Starting,
            Ok(Some(exit)) => {
                // Report the failure once; the next poll tries again.
                *slot = None;
                return if exit.code() == Some(EXIT_PORT_BUSY) {
                    EnvHubStatus::PortBusy
                } else {
                    EnvHubStatus::StartFailed
                };
            }
            Err(_) => *slot = None,
        }
    }
    let override_dir = std::env::var_os("GCC_ENV_CONTEXT_DIR").map(PathBuf::from);
    let Some(dir) = locate(override_dir, &base_dirs()) else {
        return EnvHubStatus::NotInstalled;
    };
    match spawn(&node_binary(), &dir) {
        Ok(child) => {
            *slot = Some(child);
            EnvHubStatus::Starting
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => EnvHubStatus::NodeMissing,
        Err(_) => EnvHubStatus::StartFailed,
    }
}

fn parse_state(status: u16, body: &str) -> Result<EnvHubState, CafError> {
    if status == 503 {
        return Ok(EnvHubState::pending(EnvHubStatus::Starting));
    }
    let foreign = || io_err("port env-context dipakai aplikasi lain");
    if status != 200 {
        return Err(foreign());
    }
    let mut json: Value = serde_json::from_str(body).map_err(|_| foreign())?;
    let meta = json.get_mut("meta").map(Value::take).unwrap_or(Value::Null);
    if !meta.is_object() {
        return Err(foreign());
    }
    Ok(EnvHubState {
        status: EnvHubStatus::Ready,
        meta,
        data: json.get_mut("data").map(Value::take).unwrap_or(Value::Null),
    })
}

fn state_at(port: u16, version: Option<&str>) -> Result<Option<EnvHubState>, CafError> {
    let known = version.filter(|v| !v.is_empty()).map(valid_token).transpose()?;
    match get(port, &format!("/api/state?v={}", known.unwrap_or_default()))? {
        Reply::Unreachable => Ok(None),
        Reply::Http(status, body) => parse_state(status, &body).map(Some),
    }
}

/// Current snapshot. `version` is the last `meta.ver` the caller holds; unchanged data is omitted.
pub fn get_state(version: Option<&str>) -> Result<EnvHubState, CafError> {
    match state_at(port(), version)? {
        Some(state) => Ok(state),
        None => Ok(EnvHubState::pending(ensure_started())),
    }
}

/// Forces a scan now and returns once it is finished.
pub fn rescan() -> Result<(), CafError> {
    let url = format!("http://127.0.0.1:{}/api/scan", port());
    let sent = agent(Duration::from_secs(120))
        .post(&url)
        .header("x-env", "1")
        .send_empty();
    match read(sent)? {
        Reply::Http(200, _) => Ok(()),
        Reply::Http(code, _) => Err(io_err(format!("env-context: HTTP {code}"))),
        Reply::Unreachable => Err(io_err("env-context belum berjalan")),
    }
}

/// Markdown brief for one project, ready to paste into an AI agent.
pub fn project_context(project_id: &str) -> Result<String, CafError> {
    let id = valid_token(project_id)?;
    match get(port(), &format!("/api/context?id={id}"))? {
        Reply::Http(200, body) => Ok(body),
        Reply::Http(404, _) => Err(CafError::Io(IoError::FileNotFound)),
        Reply::Http(code, _) => Err(io_err(format!("env-context: HTTP {code}"))),
        Reply::Unreachable => Err(io_err("env-context belum berjalan")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn serve_once(status: &'static str, body: &'static str) -> (u16, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).unwrap();
            write!(
                sock,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            String::from_utf8_lossy(&buf[..n]).to_string()
        });
        (port, handle)
    }

    #[test]
    fn ready_state_passes_meta_and_data_through() {
        let (port, req) = serve_once("200 OK", r#"{"meta":{"ver":"ab1"},"data":{"projects":[]}}"#);
        let s = state_at(port, Some("old9")).unwrap().unwrap();
        assert_eq!(s.status, EnvHubStatus::Ready);
        assert_eq!(s.meta["ver"], "ab1");
        assert!(s.data["projects"].is_array());
        assert!(req.join().unwrap().starts_with("GET /api/state?v=old9 "));
    }

    #[test]
    fn first_scan_is_reported_as_starting() {
        let (port, _req) = serve_once("503 Service Unavailable", r#"{"error":"x"}"#);
        let s = state_at(port, None).unwrap().unwrap();
        assert_eq!(s.status, EnvHubStatus::Starting);
    }

    #[test]
    fn another_app_on_the_port_is_an_error_not_data() {
        let (port, _req) = serve_once("200 OK", "<html>hello</html>");
        assert!(state_at(port, None).is_err());
    }

    #[test]
    fn closed_port_means_not_running() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(state_at(port, None).unwrap().is_none());
    }

    #[test]
    fn ids_cannot_smuggle_query_or_path() {
        for bad in ["", "a&b=1", "../x", "a b", "a#b"] {
            assert!(valid_token(bad).is_err(), "{bad}");
        }
        assert!(valid_token("bit.my.id").is_ok());
    }

    #[test]
    fn locate_requires_the_service_file() {
        let tmp = tempfile::tempdir().unwrap();
        let bases = [tmp.path().to_path_buf()];
        assert!(locate(None, &bases).is_none());
        let dir = tmp.path().join(REL_DIR);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("server.mjs"), "").unwrap();
        assert_eq!(locate(None, &bases), Some(dir.clone()));
        assert_eq!(locate(Some(tmp.path().join("nope")), &bases), Some(dir));
    }
}
