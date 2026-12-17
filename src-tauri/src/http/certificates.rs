//! Personal, machine-local TLS verification policy for user-selected API and token endpoints.
//! Connections to a Fluxkit server never use it.
use crate::projects::store;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Read,
    net::IpAddr,
    path::Path,
    sync::Mutex,
    time::Duration,
};
use tauri::Manager;

pub const FILE: &str = "http-settings.json";
const LIMIT: u64 = 4096;
const READ_ERROR: &str = "The certificate setting could not be read, so certificates are always verified. Choose a setting to replace it.";
const WRITE_ERROR: &str = "Could not save the certificate setting. Check app-data permissions and disk space. The previous setting still applies.";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CertificatePolicy {
    #[default]
    Verify,
    IgnoreLocalhost,
    IgnoreAll,
}
impl CertificatePolicy {
    fn ignores(self, url: &Url) -> bool {
        match self {
            Self::Verify => false,
            Self::IgnoreLocalhost => is_localhost(url),
            Self::IgnoreAll => true,
        }
    }
}

/// Judged by the literal host only: a name that merely resolves to loopback is not trusted.
fn is_localhost(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if let Ok(address) = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
    {
        return address.is_loopback();
    }
    let host = host.strip_suffix('.').unwrap_or(host);
    host == "localhost" || host.ends_with(".localhost")
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stored {
    schema_version: u32,
    certificate_policy: CertificatePolicy,
}

pub fn load(root: &Path) -> Result<CertificatePolicy, String> {
    let path = root.join(FILE);
    match path.symlink_metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(CertificatePolicy::default())
        }
        Ok(metadata) if metadata.is_file() && metadata.len() <= LIMIT => {}
        _ => return Err(READ_ERROR.into()),
    }
    let mut bytes = Vec::new();
    File::open(&path)
        .and_then(|file| file.take(LIMIT).read_to_end(&mut bytes))
        .map_err(|_| READ_ERROR)?;
    let stored: Stored = serde_json::from_slice(&bytes).map_err(|_| READ_ERROR)?;
    if stored.schema_version != 1 {
        return Err(READ_ERROR.into());
    }
    Ok(stored.certificate_policy)
}
fn save(root: &Path, policy: CertificatePolicy) -> Result<(), String> {
    let mut bytes = serde_json::to_vec_pretty(&Stored {
        schema_version: 1,
        certificate_policy: policy,
    })
    .map_err(|_| WRITE_ERROR)?;
    bytes.push(b'\n');
    fs::create_dir_all(root).map_err(|_| WRITE_ERROR)?;
    store::safe(root, true).map_err(|_| WRITE_ERROR)?;
    store::atomic(&root.join(FILE), &bytes, false).map_err(|_| WRITE_ERROR.into())
}

/// Separate clients keep separate connection pools and TLS sessions, so a connection opened
/// without verification can never serve a request that requires it.
#[derive(Clone)]
pub struct Clients {
    pub verified: Client,
    unverified: Client,
    policy: CertificatePolicy,
}
impl Clients {
    pub fn new(policy: CertificatePolicy) -> Result<Self, String> {
        Ok(Self {
            verified: build(false)?,
            unverified: build(true)?,
            policy,
        })
    }
    /// Redirects are never followed, so the request URL alone decides.
    pub fn for_url(&self, url: &Url) -> &Client {
        if self.policy.ignores(url) {
            &self.unverified
        } else {
            &self.verified
        }
    }
}
fn build(ignore_certificates: bool) -> Result<Client, String> {
    let mut builder = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .no_proxy()
        .referer(false)
        .pool_max_idle_per_host(2)
        .pool_idle_timeout(Duration::from_secs(30));
    if ignore_certificates {
        builder = builder
            .tls_danger_accept_invalid_certs(true)
            .tls_danger_accept_invalid_hostnames(true);
    }
    builder
        .build()
        .map_err(|_| "Could not initialize the system TLS and HTTP client.".into())
}

/// Clients are built once; the policy is read for every operation. An unreadable setting
/// falls back to full verification, and the settings dialog reports it.
pub fn clients(cache: &Mutex<Option<Clients>>, root: &Path) -> Result<Clients, String> {
    let policy = load(root).unwrap_or_default();
    let mut cache = cache
        .lock()
        .map_err(|_| "HTTP client state is unavailable.")?;
    let mut clients = match cache.as_ref() {
        Some(clients) => clients.clone(),
        None => cache.insert(Clients::new(policy)?).clone(),
    };
    clients.policy = policy;
    Ok(clients)
}

#[tauri::command]
pub async fn certificate_policy_get(app: tauri::AppHandle) -> Result<CertificatePolicy, String> {
    let root = app.path().app_data_dir().map_err(|_| READ_ERROR)?;
    tauri::async_runtime::spawn_blocking(move || load(&root))
        .await
        .map_err(|_| READ_ERROR)?
}
#[tauri::command]
pub async fn certificate_policy_set(
    app: tauri::AppHandle,
    policy: CertificatePolicy,
) -> Result<(), String> {
    let root = app.path().app_data_dir().map_err(|_| WRITE_ERROR)?;
    tauri::async_runtime::spawn_blocking(move || save(&root, policy))
        .await
        .map_err(|_| WRITE_ERROR)?
}

#[cfg(test)]
mod tests;
