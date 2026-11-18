//! GitHub Actions: runs bekijken, workflows starten, opnieuw draaien en annuleren.
//!
//! Praat met de REST-API van GitHub via HTTPS. Het token komt van de aanroeper; deze
//! module bewaart het nergens en zet het niet in foutmeldingen. Opgehaalde lijsten worden
//! met hun ETag onthouden: bij een volgende vraag stuurt de client `If-None-Match` mee,
//! en een onveranderd antwoord (304) kost dan geen verzoek van het tegoed bij GitHub.

use std::fmt;

mod client;
mod parse;

pub use client::Client;
#[cfg(test)]
use parse::*;
pub use parse::{dispatch_inputs, parse_log};

/// Het adres van de API van github.com.
pub const API: &str = "https://api.github.com";

/// Hoeveel van een log maximaal wordt gelezen; de rest valt af aan het begin.
const LOG_BYTES: u64 = 8 * 1024 * 1024;
/// Hoeveel regels van een log het scherm krijgt (de laatste).
const LOG_LINES: usize = 600;

/// Een repository op GitHub: `eigenaar/naam`.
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

/// Haalt de repository op GitHub uit de URL van een remote. Werkt voor HTTPS
/// (`https://github.com/o/r.git`), SSH (`git@github.com:o/r.git`, `ssh://git@github.com/o/r`)
/// en SSH-aliassen die met `github.com-` beginnen. Geeft `None` voor andere servers.
pub fn repo_from_remote(url: &str) -> Option<RepoRef> {
    let url = url.trim();
    let (host, path) = if let Some(rest) = url.split_once("://").map(|(_, r)| r) {
        // https://[gebruiker@]host[:poort]/pad
        let (authority, path) = rest.split_once('/')?;
        let host = authority.rsplit('@').next()?;
        (host.split(':').next()?, path)
    } else {
        // scp-vorm: [gebruiker@]host:pad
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

/// Een fout van of op weg naar GitHub. Bevat nooit het token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// Geen verbinding, time-out of TLS-fout.
    Network(String),
    /// 401: het token is ongeldig of verlopen.
    Unauthorized,
    /// 403 zonder dat het tegoed op is: het token mist een recht.
    Forbidden(String),
    /// Het tegoed aan verzoeken is op; `reset` is het moment (Unix-tijd) waarop het weer aanvult.
    RateLimited { reset: Option<i64> },
    /// 404: de repository, run of workflow bestaat niet of is niet zichtbaar voor dit token.
    NotFound,
    /// Een ander antwoord dan verwacht.
    Status { status: u16, message: String },
    /// Het antwoord was niet te lezen.
    Parse(String),
}

impl ApiError {
    /// Vaste code voor het scherm.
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

    /// Het veranderlijke deel van de melding.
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

/// Eén run van een workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: u64,
    /// Naam van de workflow.
    pub workflow: String,
    pub workflow_id: u64,
    /// Titel van de run, meestal het commitbericht.
    pub title: String,
    pub number: u64,
    /// Waardoor de run startte: `push`, `pull_request`, `workflow_dispatch`, …
    pub event: String,
    /// `queued`, `in_progress`, `completed`, `waiting`, `requested` of `pending`.
    pub status: String,
    /// Alleen bij `completed`: `success`, `failure`, `cancelled`, `skipped`, …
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
    /// Loopt de run nog (of wacht hij nog)?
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
    /// Pad van het bestand, zoals `.github/workflows/ci.yml`.
    pub path: String,
    /// `active`, `disabled_manually`, …
    pub state: String,
}

/// Soort van een invoerveld van `workflow_dispatch`.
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

/// Een repository die het token kan zien, om te klonen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteRepo {
    /// `eigenaar/naam`
    pub full_name: String,
    pub name: String,
    pub owner: String,
    pub description: String,
    pub private: bool,
    pub fork: bool,
    pub archived: bool,
    pub pushed_at: String,
}

/// Hoeveel pagina's van 100 repositories de lijst maximaal ophaalt.
const REPO_PAGES: u32 = 5;

/// Soort regel in een log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Normal,
    /// Begin van een ingeklapte groep in GitHub (`##[group]`).
    Group,
    /// Een commando dat de runner uitvoert (`[command]`).
    Command,
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    pub kind: LogKind,
    pub text: String,
}

/// Het log van een job: de laatste regels, en of er aan het begin iets is weggelaten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Log {
    pub lines: Vec<LogLine>,
    pub truncated: bool,
}

#[cfg(test)]
mod tests;
