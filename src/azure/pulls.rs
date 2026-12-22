//! The pull requests the user created or has to review, in every project of the organization.
//!
//! Azure DevOps lists pull requests per project, so Tak first asks which projects have
//! repositories the token can see (the same request as the clone dialog, so the token
//! needs no other scope than *Code: Read*), then asks each project for the pull requests
//! created by, or with as a reviewer, the owner of the token. The projects and the id of the
//! owner hardly ever change, so the caller can keep them in a [`Directory`].

use std::collections::{BTreeSet, HashMap};
use std::thread;

use serde_json::Value;

use super::{ApiError, AzureRepo, Client, Result};

/// At most this many pull requests per project and request.
const PER_PROJECT: usize = 100;

/// At most this many projects are asked at the same time.
const PARALLEL: usize = 4;

/// Whose pull requests to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrRole {
    /// Created by the owner of the token.
    Mine,
    /// With the owner of the token as a reviewer.
    Review,
}

impl PrRole {
    fn criterion(self) -> &'static str {
        match self {
            PrRole::Mine => "creatorId",
            PrRole::Review => "reviewerId",
        }
    }

    /// From the UI; anything unknown is `None`.
    pub fn parse(text: &str) -> Option<PrRole> {
        match text {
            "mine" => Some(PrRole::Mine),
            "review" => Some(PrRole::Review),
            _ => None,
        }
    }
}

/// Who owns the token and which repositories it can see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    pub user: String,
    pub repos: Vec<AzureRepo>,
}

/// Which pull requests to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Active,
    Completed,
    Abandoned,
    All,
}

impl PrState {
    /// The value of `searchCriteria.status`.
    pub fn query(self) -> &'static str {
        match self {
            PrState::Active => "active",
            PrState::Completed => "completed",
            PrState::Abandoned => "abandoned",
            PrState::All => "all",
        }
    }

    /// From the UI; anything unknown is `None`.
    pub fn parse(text: &str) -> Option<PrState> {
        match text {
            "active" => Some(PrState::Active),
            "completed" => Some(PrState::Completed),
            "abandoned" => Some(PrState::Abandoned),
            "all" => Some(PrState::All),
            _ => None,
        }
    }
}

/// The vote of a reviewer, as Azure DevOps counts it (10, 5, 0, -5, -10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vote {
    Approved,
    ApprovedWithSuggestions,
    None,
    WaitingForAuthor,
    Rejected,
}

impl Vote {
    fn from_number(n: i64) -> Vote {
        match n {
            n if n >= 10 => Vote::Approved,
            n if n > 0 => Vote::ApprovedWithSuggestions,
            0 => Vote::None,
            n if n > -10 => Vote::WaitingForAuthor,
            _ => Vote::Rejected,
        }
    }

    /// Fixed code for the UI.
    pub fn code(self) -> &'static str {
        match self {
            Vote::Approved => "approved",
            Vote::ApprovedWithSuggestions => "suggestions",
            Vote::None => "none",
            Vote::WaitingForAuthor => "waiting",
            Vote::Rejected => "rejected",
        }
    }

    /// Approved, with or without suggestions.
    pub fn approves(self) -> bool {
        matches!(self, Vote::Approved | Vote::ApprovedWithSuggestions)
    }
}

/// A reviewer of a pull request: a person or a group (a team).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reviewer {
    pub id: String,
    pub name: String,
    pub vote: Vote,
    /// Required by a branch policy.
    pub required: bool,
    /// A group or team rather than a person.
    pub group: bool,
}

/// A pull request, as far as the list needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequest {
    pub id: u64,
    pub title: String,
    /// Azure DevOps cuts this off at 400 characters in lists.
    pub description: String,
    pub project: String,
    pub repository: String,
    pub repository_id: String,
    /// Without `refs/heads/`.
    pub source_branch: String,
    pub target_branch: String,
    /// `active`, `completed` or `abandoned`.
    pub status: String,
    pub draft: bool,
    /// `succeeded`, `conflicts`, `queued`, `failure`, `rejectedByPolicy` or `notSet`.
    pub merge_status: String,
    /// ISO 8601.
    pub created: String,
    pub closed: Option<String>,
    pub reviewers: Vec<Reviewer>,
    /// The vote of the owner of the token; `None` if not a reviewer.
    pub my_vote: Option<Vote>,
    /// The page of the pull request; empty if the repository is not in the list of the
    /// organization's repositories.
    pub web_url: String,
    /// The addresses of the repository, to find it among the remotes of a local repository.
    pub remote_url: String,
    pub ssh_url: String,
}

impl AzureRepo {
    /// `https://dev.azure.com/org/project/_git/name`: the remote address without the user name.
    pub fn web_url(&self) -> String {
        let Some(rest) = self.remote_url.strip_prefix("https://") else {
            return String::new();
        };
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = host.rsplit('@').next().unwrap_or(host);
        format!("https://{host}/{path}")
    }
}

/// Reads the id of the owner of the token from `GET {org}/_apis/connectionData`.
pub fn parse_user_id(text: &str) -> Result<String> {
    let value: Value = serde_json::from_str(text).map_err(|e| ApiError::Parse(e.to_string()))?;
    value
        .get("authenticatedUser")
        .and_then(|u| u.get("id"))
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .ok_or_else(|| ApiError::Parse("no authenticated user".into()))
}

/// Reads the answer of `GET {org}/{project}/_apis/git/pullrequests`.
/// The addresses (`web_url`, `remote_url`, `ssh_url`) stay empty; the caller fills them in.
pub fn parse_pulls(text: &str) -> Result<Vec<PullRequest>> {
    let value: Value = serde_json::from_str(text).map_err(|e| ApiError::Parse(e.to_string()))?;
    let items = value
        .get("value")
        .and_then(Value::as_array)
        .ok_or_else(|| ApiError::Parse("no list of pull requests".into()))?;
    let s = |v: &Value, key: &str| {
        v.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let flag = |v: &Value, key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(false);
    let branch = |v: &Value, key: &str| s(v, key).trim_start_matches("refs/heads/").to_string();
    let empty = Value::Null;
    Ok(items
        .iter()
        .filter_map(|pr| {
            let id = pr.get("pullRequestId").and_then(Value::as_u64)?;
            let repo = pr.get("repository").unwrap_or(&empty);
            let reviewers = pr
                .get("reviewers")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .map(|r| Reviewer {
                            id: s(r, "id"),
                            name: s(r, "displayName"),
                            vote: Vote::from_number(
                                r.get("vote").and_then(Value::as_i64).unwrap_or(0),
                            ),
                            required: flag(r, "isRequired"),
                            group: flag(r, "isContainer"),
                        })
                        .filter(|r| !r.name.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let closed = s(pr, "closedDate");
            Some(PullRequest {
                id,
                title: s(pr, "title"),
                description: s(pr, "description"),
                project: repo
                    .get("project")
                    .map(|p| s(p, "name"))
                    .unwrap_or_default(),
                repository: s(repo, "name"),
                repository_id: s(repo, "id"),
                source_branch: branch(pr, "sourceRefName"),
                target_branch: branch(pr, "targetRefName"),
                status: s(pr, "status"),
                draft: flag(pr, "isDraft"),
                merge_status: s(pr, "mergeStatus"),
                created: s(pr, "creationDate"),
                // Azure DevOps sends 0001-01-01 for a pull request that is still open.
                closed: (!closed.is_empty() && !closed.starts_with("0001")).then_some(closed),
                reviewers,
                my_vote: None,
                web_url: String::new(),
                remote_url: String::new(),
                ssh_url: String::new(),
            })
        })
        .collect())
}

/// A path segment with everything but letters, digits and `-._~` percent-encoded.
fn encode_segment(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| (b as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `(organization, project, repository)` in lower case from an Azure DevOps address over
/// HTTPS or SSH, in the dev.azure.com or the older visualstudio.com form. `None` for any other address.
pub fn repo_key(url: &str) -> Option<(String, String, String)> {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    let parts: Vec<String> = if let Some(rest) = url.strip_prefix("https://") {
        let (host, path) = rest.split_once('/')?;
        let host = host.rsplit('@').next()?.to_ascii_lowercase();
        let path: Vec<&str> = path.split('/').collect();
        let git = path.iter().position(|p| *p == "_git")?;
        let name = *path.get(git + 1)?;
        if git + 2 != path.len() {
            return None;
        }
        if host == "dev.azure.com" {
            // org/project/_git/name, or org/_git/name when project and repository share a name.
            match &path[..git] {
                [org, project] => vec![org.to_string(), project.to_string(), name.to_string()],
                [org] => vec![org.to_string(), name.to_string(), name.to_string()],
                _ => return None,
            }
        } else {
            let org = host.strip_suffix(".visualstudio.com")?.to_string();
            let mut before: Vec<&str> = path[..git].to_vec();
            if before
                .first()
                .is_some_and(|p| p.eq_ignore_ascii_case("DefaultCollection"))
            {
                before.remove(0);
            }
            match before[..] {
                [project] => vec![org, project.to_string(), name.to_string()],
                [] => vec![org, name.to_string(), name.to_string()],
                _ => return None,
            }
        }
    } else {
        // git@ssh.dev.azure.com:v3/org/project/name or org@vs-ssh.visualstudio.com:v3/org/project/name
        let rest = url.strip_prefix("ssh://").unwrap_or(url);
        let (left, path) = rest.split_once(':')?;
        let host = left.rsplit('@').next()?.to_ascii_lowercase();
        if host != "ssh.dev.azure.com" && host != "vs-ssh.visualstudio.com" {
            return None;
        }
        let path: Vec<&str> = path.strip_prefix("v3/")?.split('/').collect();
        match path[..] {
            [org, project, name] => vec![org.to_string(), project.to_string(), name.to_string()],
            _ => return None,
        }
    };
    let mut parts = parts.into_iter().map(|p| percent_decode(&p).to_lowercase());
    let key = (parts.next()?, parts.next()?, parts.next()?);
    (!key.0.is_empty() && !key.1.is_empty() && !key.2.is_empty()).then_some(key)
}

/// The pull requests, and the projects that did not answer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PullList {
    pub pulls: Vec<PullRequest>,
    pub skipped: Vec<String>,
}

impl Client {
    /// The id of the owner of the token.
    pub fn user_id(&self) -> Result<String> {
        parse_user_id(&self.get("_apis/connectionData")?)
    }

    /// The owner of the token and the repositories, for [`Client::pulls`].
    pub fn directory(&self) -> Result<Directory> {
        Ok(Directory {
            repos: self.repos()?,
            user: self.user_id()?,
        })
    }

    /// Pull requests in one project created by `user`, or with `user` as a reviewer.
    pub fn project_pulls(
        &self,
        project: &str,
        user: &str,
        role: PrRole,
        state: PrState,
    ) -> Result<Vec<PullRequest>> {
        let path = format!(
            "{}/_apis/git/pullrequests?searchCriteria.{}={}&searchCriteria.status={}&$top={PER_PROJECT}&api-version=7.1",
            encode_segment(project),
            role.criterion(),
            encode_segment(user),
            state.query()
        );
        parse_pulls(&self.get(&path)?)
    }

    /// The pull requests of the owner of the token, in every project with a repository
    /// the token can see, newest first. The addresses come from the list of repositories.
    /// A project that does not answer is skipped and reported; an error only if none does.
    pub fn pulls(&self, directory: &Directory, role: PrRole, state: PrState) -> Result<PullList> {
        let Directory { user, repos } = directory;
        let projects: Vec<String> = repos
            .iter()
            .map(|r| r.project.clone())
            .filter(|p| !p.is_empty())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut pulls = Vec::new();
        let mut failed: Vec<(String, ApiError)> = Vec::new();
        for chunk in projects.chunks(PARALLEL) {
            let answers: Vec<Result<Vec<PullRequest>>> = thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|p| scope.spawn(|| self.project_pulls(p, user, role, state)))
                    .collect();
                handles
                    .into_iter()
                    .map(|h| {
                        h.join()
                            .unwrap_or_else(|_| Err(ApiError::Parse("request stopped".into())))
                    })
                    .collect()
            });
            for (project, answer) in chunk.iter().zip(answers) {
                match answer {
                    Ok(found) => pulls.extend(found),
                    Err(e) => failed.push((project.clone(), e)),
                }
            }
        }
        if !failed.is_empty() && failed.len() == projects.len() {
            return Err(failed.remove(0).1);
        }
        let by_id: HashMap<&str, &AzureRepo> = repos.iter().map(|r| (r.id.as_str(), r)).collect();
        for pr in &mut pulls {
            pr.my_vote = pr
                .reviewers
                .iter()
                .find(|r| r.id.eq_ignore_ascii_case(user))
                .map(|r| r.vote);
            if let Some(repo) = by_id.get(pr.repository_id.as_str()) {
                let web = repo.web_url();
                if !web.is_empty() {
                    pr.web_url = format!("{web}/pullrequest/{}", pr.id);
                }
                pr.remote_url = repo.remote_url.clone();
                pr.ssh_url = repo.ssh_url.clone();
            }
        }
        sort_newest_first(&mut pulls);
        Ok(PullList {
            pulls,
            skipped: failed.into_iter().map(|(project, _)| project).collect(),
        })
    }
}

/// Newest first; ISO 8601 in UTC sorts as text.
pub fn sort_newest_first(pulls: &mut [PullRequest]) {
    pulls.sort_by(|a, b| b.created.cmp(&a.created).then(b.id.cmp(&a.id)));
}

#[cfg(test)]
mod tests;
