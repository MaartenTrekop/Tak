//! GitHub Actions: runs bekijken, workflows starten, opnieuw draaien en annuleren.
//!
//! Praat met de REST-API van GitHub via HTTPS. Het token komt van de aanroeper; deze
//! module bewaart het nergens en zet het niet in foutmeldingen. Opgehaalde lijsten worden
//! met hun ETag onthouden: bij een volgende vraag stuurt de client `If-None-Match` mee,
//! en een onveranderd antwoord (304) kost dan geen verzoek van het tegoed bij GitHub.

use std::collections::HashMap;
use std::fmt;
use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use ureq::tls::{RootCerts, TlsConfig};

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

/// Praat met GitHub namens één token.
pub struct Client {
    agent: ureq::Agent,
    base: String,
    token: String,
    /// Laatste antwoord per adres, met zijn ETag.
    cache: Mutex<HashMap<String, (String, Value)>>,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Het token komt nooit in een debug-uitvoer.
        f.debug_struct("Client")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl Client {
    /// Een client voor github.com.
    pub fn new(token: &str) -> Client {
        Client::with_base(API, token)
    }

    /// Een client voor een ander adres, bijvoorbeeld een testserver.
    pub fn with_base(base: &str, token: &str) -> Client {
        let config = ureq::Agent::config_builder()
            // Statussen handelt de client zelf af, zodat 304 en 404 geen fouten van ureq zijn.
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(30)))
            .user_agent(concat!("tak/", env!("CARGO_PKG_VERSION")))
            // Certificaten uit het systeem, zodat het ook werkt achter een bedrijfsproxy.
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build();
        Client {
            agent: config.into(),
            base: base.trim_end_matches('/').to_string(),
            token: token.trim().to_string(),
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    fn auth(&self) -> String {
        format!("Bearer {}", self.token)
    }

    /// GET met ETag: een onveranderd antwoord komt uit het geheugen.
    fn get_json(&self, path: &str) -> Result<Value> {
        let url = self.url(path);
        let etag = self
            .cache
            .lock()
            .ok()
            .and_then(|c| c.get(&url).map(|(e, _)| e.clone()));
        let mut request = self
            .agent
            .get(&url)
            .header("Authorization", &self.auth())
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(etag) = &etag {
            request = request.header("If-None-Match", etag);
        }
        let mut response = request.call().map_err(network)?;
        let status = response.status().as_u16();
        if status == 304 {
            if let Some((_, value)) = self.cache.lock().ok().and_then(|c| c.get(&url).cloned()) {
                return Ok(value);
            }
        }
        let new_etag = header(&response, "etag");
        let text = read_text(response.body_mut())?;
        check(status, &response, &text)?;
        let value: Value =
            serde_json::from_str(&text).map_err(|e| ApiError::Parse(e.to_string()))?;
        if let (Some(etag), Ok(mut cache)) = (new_etag, self.cache.lock()) {
            cache.insert(url, (etag, value.clone()));
        }
        Ok(value)
    }

    fn post(&self, path: &str, body: Option<&Value>) -> Result<()> {
        let request = self
            .agent
            .post(&self.url(path))
            .header("Authorization", &self.auth())
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        let mut response = match body {
            Some(body) => request
                .header("Content-Type", "application/json")
                .send(body.to_string()),
            None => request.send_empty(),
        }
        .map_err(network)?;
        let status = response.status().as_u16();
        let text = read_text(response.body_mut())?;
        check(status, &response, &text)
    }

    /// De gebruikersnaam bij het token. Dient ook om een nieuw token te controleren.
    pub fn login(&self) -> Result<String> {
        let user = self.get_json("/user")?;
        str_field(&user, "login").ok_or_else(|| ApiError::Parse("no login".into()))
    }

    /// De repositories die het token kan zien (eigen, samenwerking en organisatie),
    /// laatst gepusht eerst. Hooguit 500.
    pub fn repos(&self) -> Result<Vec<RemoteRepo>> {
        let mut all = Vec::new();
        for page in 1..=REPO_PAGES {
            let value = self.get_json(&format!(
                "/user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member&page={page}"
            ))?;
            let items = value
                .as_array()
                .ok_or_else(|| ApiError::Parse("no list of repositories".into()))?;
            for r in items {
                let full_name = str_field(r, "full_name").unwrap_or_default();
                // Alleen namen die ook als remote kloppen; zo komt er niets vreemds in een adres.
                if repo_from_remote(&format!("https://github.com/{full_name}")).is_none() {
                    continue;
                }
                all.push(RemoteRepo {
                    name: str_field(r, "name").unwrap_or_default(),
                    owner: r
                        .get("owner")
                        .and_then(|o| str_field(o, "login"))
                        .unwrap_or_default(),
                    full_name,
                    description: str_field(r, "description").unwrap_or_default(),
                    private: r.get("private").and_then(Value::as_bool).unwrap_or(false),
                    fork: r.get("fork").and_then(Value::as_bool).unwrap_or(false),
                    archived: r.get("archived").and_then(Value::as_bool).unwrap_or(false),
                    pushed_at: str_field(r, "pushed_at").unwrap_or_default(),
                });
            }
            if items.len() < 100 {
                break;
            }
        }
        Ok(all)
    }

    /// De laatste runs, nieuwste eerst; met `branch` alleen die van een branch.
    pub fn runs(&self, repo: &RepoRef, branch: Option<&str>, count: u32) -> Result<Vec<Run>> {
        let mut path = format!(
            "/repos/{repo}/actions/runs?per_page={}",
            count.clamp(1, 100)
        );
        if let Some(branch) = branch {
            path.push_str("&branch=");
            path.push_str(&encode(branch));
        }
        let value = self.get_json(&path)?;
        list(&value, "workflow_runs")?
            .iter()
            .map(parse_run)
            .collect()
    }

    /// De jobs van een run, met hun stappen.
    pub fn jobs(&self, repo: &RepoRef, run: u64) -> Result<Vec<Job>> {
        let value = self.get_json(&format!(
            "/repos/{repo}/actions/runs/{run}/jobs?per_page=100"
        ))?;
        list(&value, "jobs")?.iter().map(parse_job).collect()
    }

    /// Het log van een job. GitHub geeft het pas als de job klaar is.
    pub fn job_log(&self, repo: &RepoRef, job: u64) -> Result<Log> {
        // Het adres stuurt door naar een tijdelijke downloadlink; ureq stuurt het token
        // bij zo'n doorverwijzing niet mee.
        let mut response = self
            .agent
            .get(&self.url(&format!("/repos/{repo}/actions/jobs/{job}/logs")))
            .header("Authorization", &self.auth())
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(network)?;
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        let mut reader = response.body_mut().as_reader();
        (&mut reader)
            .take(LOG_BYTES * 4)
            .read_to_end(&mut bytes)
            .map_err(|e| ApiError::Network(e.to_string()))?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if status >= 300 {
            check(status, &response, &text)?;
        }
        Ok(parse_log(&text))
    }

    /// De workflows van de repository.
    pub fn workflows(&self, repo: &RepoRef) -> Result<Vec<Workflow>> {
        let value = self.get_json(&format!("/repos/{repo}/actions/workflows?per_page=100"))?;
        list(&value, "workflows")?
            .iter()
            .map(|w| {
                Ok(Workflow {
                    id: num(w, "id")?,
                    name: str_field(w, "name").unwrap_or_default(),
                    path: str_field(w, "path").unwrap_or_default(),
                    state: str_field(w, "state").unwrap_or_default(),
                })
            })
            .collect()
    }

    /// De invoervelden van een workflow op een branch, of `None` als hij niet met de hand
    /// te starten is (geen `workflow_dispatch`).
    pub fn dispatch_inputs(
        &self,
        repo: &RepoRef,
        workflow_path: &str,
        git_ref: &str,
    ) -> Result<Option<Vec<Input>>> {
        let path = format!(
            "/repos/{repo}/contents/{}?ref={}",
            workflow_path
                .split('/')
                .map(encode)
                .collect::<Vec<_>>()
                .join("/"),
            encode(git_ref)
        );
        let value = self.get_json(&path)?;
        let content =
            str_field(&value, "content").ok_or_else(|| ApiError::Parse("no content".into()))?;
        let bytes = decode_base64(&content).ok_or_else(|| ApiError::Parse("bad base64".into()))?;
        let yaml = String::from_utf8_lossy(&bytes);
        dispatch_inputs(&yaml).map_err(ApiError::Parse)
    }

    /// Start een workflow met `workflow_dispatch`.
    pub fn dispatch(
        &self,
        repo: &RepoRef,
        workflow: u64,
        git_ref: &str,
        inputs: &[(String, String)],
    ) -> Result<()> {
        let inputs: serde_json::Map<String, Value> = inputs
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect();
        let body = serde_json::json!({ "ref": git_ref, "inputs": inputs });
        self.post(
            &format!("/repos/{repo}/actions/workflows/{workflow}/dispatches"),
            Some(&body),
        )
    }

    /// Draait een run opnieuw; met `failed_only` alleen de mislukte jobs.
    pub fn rerun(&self, repo: &RepoRef, run: u64, failed_only: bool) -> Result<()> {
        let what = if failed_only {
            "rerun-failed-jobs"
        } else {
            "rerun"
        };
        self.post(&format!("/repos/{repo}/actions/runs/{run}/{what}"), None)
    }

    /// Breekt een lopende run af.
    pub fn cancel(&self, repo: &RepoRef, run: u64) -> Result<()> {
        self.post(&format!("/repos/{repo}/actions/runs/{run}/cancel"), None)
    }
}

fn network(e: ureq::Error) -> ApiError {
    ApiError::Network(e.to_string())
}

fn header(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    response
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
}

fn read_text(body: &mut ureq::Body) -> Result<String> {
    body.with_config()
        .limit(LOG_BYTES)
        .read_to_string()
        .map_err(|e| ApiError::Network(e.to_string()))
}

/// Zet een foutstatus om naar een `ApiError`.
fn check(status: u16, response: &ureq::http::Response<ureq::Body>, text: &str) -> Result<()> {
    if (200..300).contains(&status) {
        return Ok(());
    }
    let message = serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| str_field(&v, "message"))
        .unwrap_or_default();
    let remaining = header(response, "x-ratelimit-remaining");
    let reset = header(response, "x-ratelimit-reset").and_then(|r| r.parse().ok());
    Err(match status {
        401 => ApiError::Unauthorized,
        403 | 429 if remaining.as_deref() == Some("0") || status == 429 => {
            ApiError::RateLimited { reset }
        }
        403 => ApiError::Forbidden(message),
        404 => ApiError::NotFound,
        _ => ApiError::Status { status, message },
    })
}

fn list<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| ApiError::Parse(format!("no {key}")))
}

fn str_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn num(value: &Value, key: &str) -> Result<u64> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| ApiError::Parse(format!("no {key}")))
}

fn parse_run(r: &Value) -> Result<Run> {
    let sha = str_field(r, "head_sha").unwrap_or_default();
    Ok(Run {
        id: num(r, "id")?,
        workflow: str_field(r, "name").unwrap_or_default(),
        workflow_id: r.get("workflow_id").and_then(Value::as_u64).unwrap_or(0),
        title: str_field(r, "display_title").unwrap_or_default(),
        number: r.get("run_number").and_then(Value::as_u64).unwrap_or(0),
        event: str_field(r, "event").unwrap_or_default(),
        status: str_field(r, "status").unwrap_or_default(),
        conclusion: str_field(r, "conclusion"),
        branch: str_field(r, "head_branch").unwrap_or_default(),
        sha: sha.chars().take(7).collect(),
        actor: r
            .get("actor")
            .and_then(|a| str_field(a, "login"))
            .unwrap_or_default(),
        created_at: str_field(r, "created_at").unwrap_or_default(),
        started_at: str_field(r, "run_started_at")
            .or_else(|| str_field(r, "created_at"))
            .unwrap_or_default(),
        updated_at: str_field(r, "updated_at").unwrap_or_default(),
        url: str_field(r, "html_url").unwrap_or_default(),
    })
}

fn parse_job(j: &Value) -> Result<Job> {
    let steps = j
        .get("steps")
        .and_then(Value::as_array)
        .map(|steps| {
            steps
                .iter()
                .map(|s| Step {
                    number: s.get("number").and_then(Value::as_u64).unwrap_or(0),
                    name: str_field(s, "name").unwrap_or_default(),
                    status: str_field(s, "status").unwrap_or_default(),
                    conclusion: str_field(s, "conclusion"),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Job {
        id: num(j, "id")?,
        name: str_field(j, "name").unwrap_or_default(),
        status: str_field(j, "status").unwrap_or_default(),
        conclusion: str_field(j, "conclusion"),
        started_at: str_field(j, "started_at"),
        completed_at: str_field(j, "completed_at"),
        url: str_field(j, "html_url").unwrap_or_default(),
        steps,
    })
}

/// Maakt een log leesbaar: tijdstempels en kleurcodes eruit, groepen en fouten herkend,
/// en alleen de laatste regels.
pub fn parse_log(text: &str) -> Log {
    let all: Vec<&str> = text.lines().collect();
    let skip = all.len().saturating_sub(LOG_LINES);
    let mut lines = Vec::new();
    for raw in &all[skip..] {
        let line = strip_ansi(strip_timestamp(raw.trim_end_matches('\r')));
        let (kind, text) = if let Some(rest) = line.strip_prefix("##[group]") {
            (LogKind::Group, rest.to_string())
        } else if line.starts_with("##[endgroup]") {
            continue;
        } else if let Some(rest) = line.strip_prefix("##[error]") {
            (LogKind::Error, rest.to_string())
        } else if let Some(rest) = line.strip_prefix("##[warning]") {
            (LogKind::Warning, rest.to_string())
        } else if let Some(rest) = line.strip_prefix("[command]") {
            (LogKind::Command, rest.to_string())
        } else {
            (LogKind::Normal, line)
        };
        lines.push(LogLine { kind, text });
    }
    Log {
        lines,
        truncated: skip > 0,
    }
}

/// `2026-11-17T10:00:00.1234567Z tekst` wordt `tekst`.
fn strip_timestamp(line: &str) -> &str {
    match line.split_once(' ') {
        Some((stamp, rest))
            if stamp.len() >= 20
                && stamp.ends_with('Z')
                && stamp.as_bytes().get(4) == Some(&b'-')
                && stamp.as_bytes().get(10) == Some(&b'T') =>
        {
            rest
        }
        _ => line,
    }
}

/// Haalt kleur- en opmaakcodes (ESC [ … letter) uit een regel.
fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Leest de invoervelden van `workflow_dispatch` uit een workflowbestand.
/// `Ok(None)` betekent dat de workflow niet met de hand te starten is.
pub fn dispatch_inputs(yaml: &str) -> std::result::Result<Option<Vec<Input>>, String> {
    use yaml_rust2::{Yaml, YamlLoader};
    let docs = YamlLoader::load_from_str(yaml).map_err(|e| e.to_string())?;
    let Some(doc) = docs.first() else {
        return Ok(None);
    };
    // YAML 1.1 leest `on` soms als `true`; beide vormen tellen.
    let on = match (&doc["on"], doc.as_hash()) {
        (Yaml::BadValue, Some(map)) => map.get(&Yaml::Boolean(true)).unwrap_or(&Yaml::BadValue),
        (other, _) => other,
    };
    let trigger = match on {
        Yaml::String(s) if s == "workflow_dispatch" => return Ok(Some(Vec::new())),
        Yaml::Array(items) => {
            let has = items
                .iter()
                .any(|i| i.as_str() == Some("workflow_dispatch"));
            return Ok(has.then(Vec::new));
        }
        Yaml::Hash(map) => match map.get(&Yaml::String("workflow_dispatch".into())) {
            Some(t) => t,
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    let mut inputs = Vec::new();
    if let Yaml::Hash(fields) = &trigger["inputs"] {
        for (name, spec) in fields {
            let Some(name) = name.as_str() else { continue };
            let text = |key: &str| match &spec[key] {
                Yaml::String(s) => Some(s.clone()),
                Yaml::Boolean(b) => Some(b.to_string()),
                Yaml::Integer(i) => Some(i.to_string()),
                Yaml::Real(r) => Some(r.clone()),
                _ => None,
            };
            let kind = match text("type").as_deref() {
                Some("boolean") => InputKind::Boolean,
                Some("number") => InputKind::Number,
                Some("environment") => InputKind::Environment,
                Some("choice") => InputKind::Choice(
                    spec["options"]
                        .as_vec()
                        .map(|o| {
                            o.iter()
                                .filter_map(|v| match v {
                                    Yaml::String(s) => Some(s.clone()),
                                    Yaml::Integer(i) => Some(i.to_string()),
                                    Yaml::Boolean(b) => Some(b.to_string()),
                                    _ => None,
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                ),
                _ => InputKind::String,
            };
            inputs.push(Input {
                name: name.to_string(),
                description: text("description").unwrap_or_default(),
                required: matches!(spec["required"], Yaml::Boolean(true)),
                default: text("default"),
                kind,
            });
        }
    }
    Ok(Some(inputs))
}

/// Codeert een stuk van een adres (pad of zoekwaarde).
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Base64 zoals GitHub het voor bestandsinhoud gebruikt (met regeleinden ertussen).
fn decode_base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(owner: &str, name: &str) -> Option<RepoRef> {
        Some(RepoRef {
            owner: owner.into(),
            name: name.into(),
        })
    }

    #[test]
    fn herkent_github_remotes() {
        assert_eq!(
            repo_from_remote("https://github.com/MaartenTrekop/git-client-rust.git"),
            r("MaartenTrekop", "git-client-rust")
        );
        assert_eq!(repo_from_remote("https://github.com/a/b"), r("a", "b"));
        assert_eq!(
            repo_from_remote("https://user@github.com/a/b.git/"),
            r("a", "b")
        );
        assert_eq!(repo_from_remote("git@github.com:a/b.git"), r("a", "b"));
        assert_eq!(repo_from_remote("ssh://git@github.com/a/b"), r("a", "b"));
        assert_eq!(
            repo_from_remote("ssh://git@github.com:22/a/b.git"),
            r("a", "b")
        );
        assert_eq!(repo_from_remote("git@github.com-werk:a/b.git"), r("a", "b"));
        assert_eq!(repo_from_remote("https://GitHub.com/a/b.git"), r("a", "b"));
    }

    #[test]
    fn negeert_andere_servers_en_rare_paden() {
        assert_eq!(
            repo_from_remote("https://dev.azure.com/org/proj/_git/repo"),
            None
        );
        assert_eq!(repo_from_remote("git@gitlab.com:a/b.git"), None);
        assert_eq!(repo_from_remote("https://github.com/a"), None);
        assert_eq!(repo_from_remote("https://github.com/a/b/c"), None);
        assert_eq!(repo_from_remote("https://github.com/../b"), None);
        assert_eq!(repo_from_remote("https://github.com/a/b%20c"), None);
        assert_eq!(repo_from_remote("/pad/naar/repo"), None);
    }

    #[test]
    fn leest_dispatch_invoer() {
        let yaml = "name: Deploy\non:\n  push:\n  workflow_dispatch:\n    inputs:\n      omgeving:\n        description: Waarheen\n        required: true\n        type: choice\n        options: [test, acceptatie]\n        default: test\n      snel:\n        type: boolean\n        default: false\n      versie:\n        description: Versie\njobs: {}\n";
        let inputs = dispatch_inputs(yaml).unwrap().unwrap();
        assert_eq!(inputs.len(), 3);
        assert_eq!(inputs[0].name, "omgeving");
        assert!(inputs[0].required);
        assert_eq!(inputs[0].default.as_deref(), Some("test"));
        assert_eq!(
            inputs[0].kind,
            InputKind::Choice(vec!["test".into(), "acceptatie".into()])
        );
        assert_eq!(inputs[1].kind, InputKind::Boolean);
        assert_eq!(inputs[1].default.as_deref(), Some("false"));
        assert_eq!(inputs[2].kind, InputKind::String);
        assert!(!inputs[2].required);
    }

    #[test]
    fn herkent_alle_vormen_van_on() {
        assert_eq!(
            dispatch_inputs("on: workflow_dispatch\n").unwrap(),
            Some(vec![])
        );
        assert_eq!(
            dispatch_inputs("on: [push, workflow_dispatch]\n").unwrap(),
            Some(vec![])
        );
        assert_eq!(
            dispatch_inputs("on:\n  workflow_dispatch:\n").unwrap(),
            Some(vec![])
        );
        assert_eq!(dispatch_inputs("on: push\n").unwrap(), None);
        assert_eq!(
            dispatch_inputs("on:\n  push:\n    tags: ['v*']\n").unwrap(),
            None
        );
        assert!(dispatch_inputs("on: [\n").is_err());
    }

    #[test]
    fn maakt_een_log_leesbaar() {
        let text = "2026-11-17T10:00:00.1234567Z ##[group]Run cargo test\r\n2026-11-17T10:00:00.2Z [command]cargo test\n\u{1b}[36;1mgekleurd\u{1b}[0m\n##[endgroup]\n2026-11-17T10:00:01.0000000Z ##[error]Process completed with exit code 101.\n##[warning]let op\n";
        let log = parse_log(text);
        assert!(!log.truncated);
        let kinds: Vec<_> = log
            .lines
            .iter()
            .map(|l| (l.kind, l.text.as_str()))
            .collect();
        assert_eq!(
            kinds,
            vec![
                (LogKind::Group, "Run cargo test"),
                (LogKind::Command, "cargo test"),
                (LogKind::Normal, "gekleurd"),
                (LogKind::Error, "Process completed with exit code 101."),
                (LogKind::Warning, "let op"),
            ]
        );
        let long = (0..1000)
            .map(|i| format!("regel {i}\n"))
            .collect::<String>();
        let log = parse_log(&long);
        assert!(log.truncated);
        assert_eq!(log.lines.len(), LOG_LINES);
        assert_eq!(log.lines.last().unwrap().text, "regel 999");
    }

    #[test]
    fn codeert_en_decodeert() {
        assert_eq!(encode("feature/team x"), "feature%2Fteam%20x");
        assert_eq!(
            decode_base64("b246IHdv\ncmtmbG93X2Rpc3BhdGNo\n").unwrap(),
            b"on: workflow_dispatch"
        );
        assert_eq!(decode_base64("YQ==").unwrap(), b"a".to_vec());
        assert!(decode_base64("!!").is_none());
    }

    #[test]
    fn foutcodes_zonder_token() {
        let e = ApiError::Status {
            status: 422,
            message: "No ref found for: x".into(),
        };
        assert_eq!(e.code(), "gh_failed");
        assert_eq!(e.arg().as_deref(), Some("422: No ref found for: x"));
        let client = Client::new("ghp_geheim");
        assert!(!format!("{client:?}").contains("geheim"));
    }
}
