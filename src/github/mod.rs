//! GitHub Actions: view runs, start workflows, re-run and cancel.
//!
//! Talks to GitHub's REST API over HTTPS. The token comes from the caller; this
//! module stores it nowhere and never puts it in error messages. Fetched lists are
//! remembered with their ETag: on the next request the client sends `If-None-Match`,
//! and an unchanged response (304) then does not count against the GitHub rate limit.

use std::fmt;

mod client;
mod parse;

pub use client::Client;
#[cfg(test)]
use parse::*;
pub use parse::{dispatch_inputs, parse_log};

/// The API address of github.com.
pub const API: &str = "https://api.github.com";

/// The maximum amount of a log that is read; the rest is dropped from the start.
const LOG_BYTES: u64 = 8 * 1024 * 1024;
/// How many lines of a log the UI gets (the last ones).
const LOG_LINES: usize = 600;

/// A repository on GitHub: `owner/name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoRef {
    pub owner: String,
    pub name: String,
}

impl fmt::Display for RepoRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)
    }
}

/// Extracts the GitHub repository from the URL of a remote. Works for HTTPS
/// (`https://github.com/o/r.git`), SSH (`git@github.com:o/r.git`, `ssh://git@github.com/o/r`)
/// and SSH aliases starting with `github.com-`. Returns `None` for other servers.
pub fn repo_from_remote(url: &str) -> Option<RepoRef> {
    let url = url.trim();
    let (host, path) = if let Some(rest) = url.split_once("://").map(|(_, r)| r) {
        // https://[user@]host[:port]/path
        let (authority, path) = rest.split_once('/')?;
        let host = authority.rsplit('@').next()?;
        (host.split(':').next()?, path)
    } else {
        // scp form: [user@]host:path
        let (left, path) = url.split_once(':')?;
        (left.rsplit('@').next()?, path)
    };
    let host = host.to_ascii_lowercase();
    if host != "github.com" && host != "www.github.com" && !host.starts_with("github.com-") {
        return None;
    }
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    if parts.next().is_some() || !valid_part(owner) || !valid_part(name) {
        return None;
    }
    Some(RepoRef {
        owner: owner.to_string(),
        name: name.to_string(),
    })
}

fn valid_part(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// An error from or on the way to GitHub. Never contains the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// No connection, timeout or TLS error.
    Network(String),
    /// 401: the token is invalid or expired.
    Unauthorized,
    /// 403 without the rate limit being exhausted: the token lacks a permission.
    Forbidden(String),
    /// The request quota is used up; `reset` is the moment (Unix time) it refills.
    RateLimited { reset: Option<i64> },
    /// 404: the repository, run or workflow does not exist or is not visible to this token.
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
            ApiError::Network(_) => "gh_network",
            ApiError::Unauthorized => "gh_unauthorized",
            ApiError::Forbidden(_) => "gh_forbidden",
            ApiError::RateLimited { .. } => "gh_rate_limited",
            ApiError::NotFound => "gh_not_found",
            ApiError::Status { .. } => "gh_failed",
            ApiError::Parse(_) => "gh_parse",
        }
    }

    /// The variable part of the message.
    pub fn arg(&self) -> Option<String> {
        match self {
            ApiError::Network(m) | ApiError::Forbidden(m) | ApiError::Parse(m) => Some(m.clone()),
            ApiError::RateLimited { reset } => reset.map(|r| r.to_string()),
            ApiError::Status { status, message } => Some(format!("{status}: {message}")),
            ApiError::Unauthorized | ApiError::NotFound => None,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Network(m) => write!(f, "could not reach GitHub: {m}"),
            ApiError::Unauthorized => write!(f, "GitHub did not accept the token"),
            ApiError::Forbidden(m) => write!(f, "the token may not do this: {m}"),
            ApiError::RateLimited { .. } => {
                write!(f, "too many requests to GitHub; try again later")
            }
            ApiError::NotFound => write!(f, "not found on GitHub, or not visible to this token"),
            ApiError::Status { status, message } => {
                write!(f, "GitHub answered {status}: {message}")
            }
            ApiError::Parse(m) => write!(f, "unreadable answer from GitHub: {m}"),
        }
    }
}

impl std::error::Error for ApiError {}

pub type Result<T> = std::result::Result<T, ApiError>;

/// One run of a workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: u64,
    /// Name of the workflow.
    pub workflow: String,
    pub workflow_id: u64,
    /// Title of the run, usually the commit message.
    pub title: String,
    pub number: u64,
    /// What started the run: `push`, `pull_request`, `workflow_dispatch`, …
    pub event: String,
    /// `queued`, `in_progress`, `completed`, `waiting`, `requested` or `pending`.
    pub status: String,
    /// Only for `completed`: `success`, `failure`, `cancelled`, `skipped`, …
    pub conclusion: Option<String>,
    pub branch: String,
    pub sha: String,
    pub actor: String,
    pub created_at: String,
    pub started_at: String,
    pub updated_at: String,
    pub url: String,
}

impl Run {
    /// Is the run still going (or still waiting)?
    pub fn active(&self) -> bool {
        self.status != "completed"
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub number: u64,
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: u64,
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub url: String,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    pub id: u64,
    pub name: String,
    /// Path of the file, such as `.github/workflows/ci.yml`.
    pub path: String,
    /// `active`, `disabled_manually`, …
    pub state: String,
}

/// Type of a `workflow_dispatch` input field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputKind {
    String,
    Boolean,
    Number,
    Choice(Vec<String>),
    Environment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub name: String,
    pub description: String,
    pub required: bool,
    pub default: Option<String>,
    pub kind: InputKind,
}

/// A repository the token can see, for cloning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteRepo {
    /// `owner/name`
    pub full_name: String,
    pub name: String,
    pub owner: String,
    pub description: String,
    pub private: bool,
    pub fork: bool,
    pub archived: bool,
    pub pushed_at: String,
}

/// The maximum number of pages of 100 repositories the list fetches.
const REPO_PAGES: u32 = 5;

/// Kind of line in a log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Normal,
    /// Start of a collapsed group in GitHub (`##[group]`).
    Group,
    /// A command the runner executes (`[command]`).
    Command,
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    pub kind: LogKind,
    pub text: String,
}

/// The log of a job: the last lines, and whether something was left out at the start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Log {
    pub lines: Vec<LogLine>,
    pub truncated: bool,
}

#[cfg(test)]
mod tests;
