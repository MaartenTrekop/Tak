//! De HTTPS-client voor de REST-API van GitHub, met ETags per adres.

use std::collections::HashMap;
use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use ureq::tls::{RootCerts, TlsConfig};

use super::parse::*;
use super::*;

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
