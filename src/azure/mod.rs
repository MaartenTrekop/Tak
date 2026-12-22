//! Azure DevOps: the Git repositories of an organization (for the clone dialog) and the
//! pull requests the user created (for the Pull requests page).
//!
//! Talks to the Azure DevOps REST API over HTTPS with a personal access token (PAT).
//! The token comes from the caller; this module stores it nowhere and never puts it
//! in error messages. The same token can be handed to git for a clone over HTTPS
//! through the environment (see `git_auth_env`), so it never shows up in the
//! process list or in the repository's configuration.

use std::fmt;
use std::time::Duration;

use serde_json::Value;
use ureq::tls::{RootCerts, TlsConfig};

use crate::accounts::Provider;

/// The address of Azure DevOps Services.
pub const API: &str = "https://dev.azure.com";

/// The maximum size of a response that is read.
const BODY_BYTES: u64 = 16 * 1024 * 1024;

/// A Git repository in Azure DevOps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AzureRepo {
    pub id: String,
    pub name: String,
    pub project: String,
    /// `https://org@dev.azure.com/org/project/_git/name`
    pub remote_url: String,
    /// `git@ssh.dev.azure.com:v3/org/project/name`
    pub ssh_url: String,
    pub default_branch: String,
    /// Size in bytes, as Azure DevOps reports it.
    pub size: u64,
}

impl AzureRepo {
    /// `project/name`, as shown in the list.
    pub fn full_name(&self) -> String {
        format!("{}/{}", self.project, self.name)
    }

    /// The address to clone: over SSH or over HTTPS. `None` if the address Azure DevOps
    /// gave is not one Tak trusts to clone (another host, spaces, options).
    pub fn clone_url(&self, ssh: bool) -> Option<String> {
        let url = if ssh { &self.ssh_url } else { &self.remote_url };
        trusted_url(url, ssh).then(|| url.clone())
    }
}

/// Only addresses on Azure DevOps, in the expected form, without anything odd in them.
fn trusted_url(url: &str, ssh: bool) -> bool {
    if url.is_empty()
        || url.starts_with('-')
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
        || Provider::from_url(url) != Provider::AzureDevOps
    {
        return false;
    }
    if ssh {
        // git@ssh.dev.azure.com:v3/… or org@vs-ssh.visualstudio.com:v3/…
        url.split_once(':')
            .is_some_and(|(left, path)| left.contains('@') && path.starts_with("v3/"))
    } else {
        url.starts_with("https://") && url.contains("/_git/")
    }
}

/// An error from or on the way to Azure DevOps. Never contains the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// No connection, timeout or TLS error.
    Network(String),
    /// The token is invalid, expired or not valid for this organization.
    Unauthorized,
    /// 403: the token lacks a permission (Code: Read).
    Forbidden(String),
    /// 404: the organization does not exist.
    NotFound,
    /// A different response than expected.
    Status { status: u16, message: String },
    /// The response could not be read.
    Parse(String),
}

impl ApiError {
    /// Fixed code for the UI.
    pub fn code(&self) -> &'static str {
        match self {
            ApiError::Network(_) => "az_network",
            ApiError::Unauthorized => "az_unauthorized",
            ApiError::Forbidden(_) => "az_forbidden",
            ApiError::NotFound => "az_not_found",
            ApiError::Status { .. } => "az_failed",
            ApiError::Parse(_) => "az_parse",
        }
    }

    /// The variable part of the message.
    pub fn arg(&self) -> Option<String> {
        match self {
            ApiError::Network(m) | ApiError::Forbidden(m) | ApiError::Parse(m) => Some(m.clone()),
            ApiError::Status { status, message } => Some(format!("{status}: {message}")),
            ApiError::Unauthorized | ApiError::NotFound => None,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Network(m) => write!(f, "no connection to Azure DevOps: {m}"),
            ApiError::Unauthorized => write!(
                f,
                "Azure DevOps did not accept the token for this organization"
            ),
            ApiError::Forbidden(m) => write!(f, "the token lacks a permission: {m}"),
            ApiError::NotFound => write!(f, "this organization was not found on Azure DevOps"),
            ApiError::Status { status, message } => {
                write!(f, "Azure DevOps answered {status}: {message}")
            }
            ApiError::Parse(m) => write!(f, "unexpected answer from Azure DevOps: {m}"),
        }
    }
}

impl std::error::Error for ApiError {}

pub type Result<T> = std::result::Result<T, ApiError>;

/// Turns what the user typed into an organization name: the bare name, or the address
/// `https://dev.azure.com/org[/…]` or `https://org.visualstudio.com[/…]`.
pub fn organization(input: &str) -> Option<String> {
    let input = input.trim();
    let name = if let Some(rest) = input
        .strip_prefix("https://")
        .or_else(|| input.strip_prefix("http://"))
    {
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = host.rsplit('@').next()?.to_ascii_lowercase();
        if host == "dev.azure.com" {
            path.split('/').next()?.to_string()
        } else {
            host.strip_suffix(".visualstudio.com")?.to_string()
        }
    } else {
        input.to_string()
    };
    valid_organization(&name).then_some(name)
}

/// Organization names: letters, digits and dashes, at most 50, no dash at either end.
fn valid_organization(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 50
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A token is one word of visible ASCII characters; anything else is surely a paste error.
pub fn plausible_token(token: &str) -> bool {
    !token.is_empty() && token.len() <= 1024 && token.chars().all(|c| c.is_ascii_graphic())
}

/// The value of the Authorization header: Basic with an empty user name.
fn basic_auth(token: &str) -> String {
    format!("Basic {}", base64(format!(":{}", token.trim()).as_bytes()))
}

/// Environment variables that make git send the token as an Authorization header.
/// git reads `GIT_CONFIG_COUNT`/`KEY_n`/`VALUE_n` as extra configuration: it applies to
/// that one git call, is not written to any file and does not appear in the
/// process list the way `-c` would.
pub fn git_auth_env(token: &str) -> Vec<(&'static str, String)> {
    vec![
        ("GIT_CONFIG_COUNT", "1".to_string()),
        ("GIT_CONFIG_KEY_0", "http.extraHeader".to_string()),
        (
            "GIT_CONFIG_VALUE_0",
            format!("Authorization: {}", basic_auth(token)),
        ),
    ]
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Reads the answer of `GET {org}/_apis/git/repositories`. Disabled repositories and
/// repositories in maintenance cannot be cloned and are left out. Sorted by project, then name.
pub fn parse_repos(text: &str) -> Result<Vec<AzureRepo>> {
    let value: Value = serde_json::from_str(text).map_err(|e| ApiError::Parse(e.to_string()))?;
    let items = value
        .get("value")
        .and_then(Value::as_array)
        .ok_or_else(|| ApiError::Parse("no list of repositories".into()))?;
    let s = |v: &Value, key: &str| {
        v.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let flag = |v: &Value, key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(false);
    let mut repos: Vec<AzureRepo> = items
        .iter()
        .filter(|r| !flag(r, "isDisabled") && !flag(r, "isInMaintenance"))
        .map(|r| AzureRepo {
            id: s(r, "id"),
            name: s(r, "name"),
            project: r.get("project").map(|p| s(p, "name")).unwrap_or_default(),
            remote_url: s(r, "remoteUrl"),
            ssh_url: s(r, "sshUrl"),
            default_branch: s(r, "defaultBranch")
                .trim_start_matches("refs/heads/")
                .to_string(),
            size: r.get("size").and_then(Value::as_u64).unwrap_or(0),
        })
        .filter(|r| !r.id.is_empty() && !r.name.is_empty())
        .collect();
    repos.sort_by(|a, b| {
        (a.project.to_lowercase(), a.name.to_lowercase())
            .cmp(&(b.project.to_lowercase(), b.name.to_lowercase()))
    });
    Ok(repos)
}

/// Talks to Azure DevOps on behalf of one token and one organization.
pub struct Client {
    agent: ureq::Agent,
    base: String,
    organization: String,
    token: String,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The token never ends up in debug output.
        f.debug_struct("Client")
            .field("base", &self.base)
            .field("organization", &self.organization)
            .finish_non_exhaustive()
    }
}

impl Client {
    /// A client for dev.azure.com.
    pub fn new(organization: &str, token: &str) -> Client {
        Client::with_base(API, organization, token)
    }

    /// A client for another address, for example a test server.
    pub fn with_base(base: &str, organization: &str, token: &str) -> Client {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            // A wrong token gets a redirect to a sign-in page; that must not count as an answer.
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(30)))
            .user_agent(concat!("tak/", env!("CARGO_PKG_VERSION")))
            // Certificates from the system, so it also works behind a corporate proxy.
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build();
        Client {
            agent: config.into(),
            base: base.trim_end_matches('/').to_string(),
            organization: organization.to_string(),
            token: token.trim().to_string(),
        }
    }

    pub fn organization(&self) -> &str {
        &self.organization
    }

    /// The Git repositories in all projects of the organization that the token can see.
    /// Also used to check a new token.
    pub fn repos(&self) -> Result<Vec<AzureRepo>> {
        let text = self.get("_apis/git/repositories?api-version=7.1")?;
        parse_repos(&text)
    }

    /// `GET {base}/{organization}/{path}` with the token; the body of a good answer.
    pub(crate) fn get(&self, path: &str) -> Result<String> {
        if !valid_organization(&self.organization) {
            return Err(ApiError::NotFound);
        }
        let url = format!("{}/{}/{}", self.base, self.organization, path);
        let mut response = self
            .agent
            .get(&url)
            .header("Authorization", &basic_auth(&self.token))
            .header("Accept", "application/json")
            .call()
            .map_err(|e| ApiError::Network(e.to_string()))?;
        let status = response.status().as_u16();
        let json = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("json"));
        let text = response
            .body_mut()
            .with_config()
            .limit(BODY_BYTES)
            .read_to_string()
            .map_err(|e| ApiError::Network(e.to_string()))?;
        check(status, json, &text)?;
        Ok(text)
    }
}

/// Turns an answer into an error where needed. Azure DevOps answers a token it does not
/// accept with 401, or with 203 or a redirect to an HTML sign-in page.
fn check(status: u16, json: bool, text: &str) -> Result<()> {
    let message = || {
        serde_json::from_str::<Value>(text)
            .ok()
            .and_then(|v| v.get("message").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default()
    };
    match status {
        200 if json => Ok(()),
        200 | 203 | 300..=399 | 401 => Err(ApiError::Unauthorized),
        403 => Err(ApiError::Forbidden(message())),
        404 => Err(ApiError::NotFound),
        _ => Err(ApiError::Status {
            status,
            message: message(),
        }),
    }
}

mod pulls;
pub use pulls::{repo_key, Directory, PrRole, PrState, PullList, PullRequest, Reviewer, Vote};

#[cfg(test)]
mod tests;
