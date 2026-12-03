//! Accounts: profiles (work, personal) and linking a repository to a profile.
//!
//! A profile holds no secrets. It only holds who you are (name, email) and
//! which SSH key or username goes with it. The key itself stays with the
//! SSH agent and tokens stay with git's credential helper.
//!
//! Profiles live in a single file in git-config format and are read and
//! written with `git config --file`, so no custom file format is needed.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::git::{absent_on, run_plain, GitError, Repo};

#[derive(Debug)]
pub enum AccountError {
    Git(GitError),
    Io(std::io::Error),
    /// A field of the profile is invalid.
    Invalid(Problem),
    /// There is no profile with this name.
    Unknown(String),
}

/// What is wrong with a profile. Each kind has a fixed code for translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The short name contains characters other than lowercase letters, digits and dashes.
    Id,
    /// A required field is empty.
    Empty(&'static str),
    /// A field contains a line break or starts with a dash.
    ForbiddenChars(&'static str),
    EmailWithoutAt,
    /// A path is not valid text.
    PathNotText,
}

impl Problem {
    pub fn code(&self) -> &'static str {
        match self {
            Problem::Id => "account_id",
            Problem::Empty(_) => "account_empty",
            Problem::ForbiddenChars(_) => "account_chars",
            Problem::EmailWithoutAt => "account_email",
            Problem::PathNotText => "account_path",
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Id => write!(
                f,
                "the short name may only contain lowercase letters, digits and dashes"
            ),
            Problem::Empty(field) => write!(f, "{field} is empty"),
            Problem::ForbiddenChars(field) => {
                write!(f, "{field} contains characters that are not allowed")
            }
            Problem::EmailWithoutAt => write!(f, "the email address has no @"),
            Problem::PathNotText => write!(f, "the path is not valid text"),
        }
    }
}

impl AccountError {
    /// Fixed code of the error, for translation in the UI.
    pub fn code(&self) -> &'static str {
        match self {
            AccountError::Git(e) => e.code(),
            AccountError::Io(_) => "account_file",
            AccountError::Invalid(problem) => problem.code(),
            AccountError::Unknown(_) => "account_unknown",
        }
    }

    /// The variable part of the message: the field or the name of the account.
    pub fn arg(&self) -> Option<String> {
        match self {
            AccountError::Git(e) => e.arg(),
            AccountError::Invalid(Problem::Empty(field) | Problem::ForbiddenChars(field)) => {
                Some(field.to_string())
            }
            AccountError::Unknown(id) => Some(id.clone()),
            _ => None,
        }
    }
}

impl fmt::Display for AccountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AccountError::Git(e) => write!(f, "{e}"),
            AccountError::Io(e) => write!(f, "cannot reach the accounts file: {e}"),
            AccountError::Invalid(problem) => write!(f, "invalid account: {problem}"),
            AccountError::Unknown(id) => write!(f, "unknown account: {id}"),
        }
    }
}

impl std::error::Error for AccountError {}

impl From<GitError> for AccountError {
    fn from(e: GitError) -> Self {
        AccountError::Git(e)
    }
}

impl From<std::io::Error> for AccountError {
    fn from(e: std::io::Error) -> Self {
        AccountError::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, AccountError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    GitHub,
    AzureDevOps,
    Other,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Provider::GitHub => "github",
            Provider::AzureDevOps => "azure",
            Provider::Other => "other",
        }
    }

    pub fn parse(text: &str) -> Option<Provider> {
        match text.to_ascii_lowercase().as_str() {
            "github" => Some(Provider::GitHub),
            "azure" | "azure-devops" | "azuredevops" => Some(Provider::AzureDevOps),
            "other" | "anders" => Some(Provider::Other),
            _ => None,
        }
    }

    /// Derives the provider from a remote URL, in each of the three common forms:
    /// `https://host/path`, `ssh://git@host/path` and `git@host:path`.
    pub fn from_url(url: &str) -> Provider {
        let host = host_of(url).unwrap_or("").to_ascii_lowercase();
        if host == "github.com" || host.ends_with(".github.com") {
            Provider::GitHub
        } else if host == "dev.azure.com"
            || host == "ssh.dev.azure.com"
            || host.ends_with(".visualstudio.com")
        {
            Provider::AzureDevOps
        } else {
            Provider::Other
        }
    }
}

fn host_of(url: &str) -> Option<&str> {
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest.split('/').next()?,
        // scp form: git@host:path
        None => url.split_once(':')?.0,
    };
    let host = rest.rsplit_once('@').map_or(rest, |(_, h)| h);
    let host = host.split(':').next()?; // drop the port number
    (!host.is_empty()).then_some(host)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Short name such as `work` or `personal`: lowercase letters, digits and dashes.
    pub id: String,
    /// Name that goes into commits.
    pub name: String,
    /// Email address that goes into commits.
    pub email: String,
    pub provider: Provider,
    /// Path to the private SSH key of this account. Only the path; the key is never read.
    pub ssh_key: Option<PathBuf>,
    /// Username for HTTPS, so the credential helper picks the right account.
    pub username: Option<String>,
}

/// Something that is not wrong, but probably will not work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// The key file does not exist.
    KeyMissing(PathBuf),
    /// Azure DevOps only accepts RSA keys over SSH.
    AzureNeedsRsa { found: String },
}

impl Warning {
    pub fn code(&self) -> &'static str {
        match self {
            Warning::KeyMissing(_) => "key_missing",
            Warning::AzureNeedsRsa { .. } => "azure_needs_rsa",
        }
    }

    pub fn arg(&self) -> String {
        match self {
            Warning::KeyMissing(p) => p.display().to_string(),
            Warning::AzureNeedsRsa { found } => found.clone(),
        }
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::KeyMissing(p) => write!(f, "the key file does not exist: {}", p.display()),
            Warning::AzureNeedsRsa { found } => {
                write!(
                    f,
                    "Azure DevOps only accepts RSA keys over SSH; this key is of type {found}"
                )
            }
        }
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Values go to git as a separate argument. We reject line breaks and a leading
/// dash, so a value is never read as an option or as a second line.
fn check_value(field: &'static str, value: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(AccountError::Invalid(Problem::Empty(field)));
    }
    if value.starts_with('-') || value.contains(['\n', '\r', '\0']) {
        return Err(AccountError::Invalid(Problem::ForbiddenChars(field)));
    }
    Ok(())
}

impl Account {
    pub fn validate(&self) -> Result<()> {
        if !valid_id(&self.id) {
            return Err(AccountError::Invalid(Problem::Id));
        }
        check_value("name", &self.name)?;
        check_value("email", &self.email)?;
        if !self.email.contains('@') {
            return Err(AccountError::Invalid(Problem::EmailWithoutAt));
        }
        if let Some(key) = &self.ssh_key {
            let key = key
                .to_str()
                .ok_or(AccountError::Invalid(Problem::PathNotText))?;
            check_value("key path", key)?;
        }
        if let Some(user) = &self.username {
            check_value("username", user)?;
        }
        Ok(())
    }

    /// Checks the key without opening the private key: only whether the
    /// file exists and, via the `.pub` file next to it, what type it is.
    pub fn warnings(&self) -> Vec<Warning> {
        let mut warnings = Vec::new();
        let Some(key) = &self.ssh_key else {
            return warnings;
        };
        if !key.exists() {
            warnings.push(Warning::KeyMissing(key.clone()));
            return warnings;
        }
        if self.provider == Provider::AzureDevOps {
            let mut public = key.clone().into_os_string();
            public.push(".pub");
            if let Ok(text) = std::fs::read_to_string(public) {
                if let Some(kind) = text.split_whitespace().next() {
                    if kind != "ssh-rsa" {
                        warnings.push(Warning::AzureNeedsRsa {
                            found: kind.to_string(),
                        });
                    }
                }
            }
        }
        warnings
    }

    /// The value for `core.sshCommand`. `IdentitiesOnly` makes ssh offer only this
    /// key, even if the agent holds more; otherwise the server picks
    /// the account of the first key that matches.
    fn ssh_command(&self) -> Option<String> {
        let key = self.ssh_key.as_ref()?.to_str()?;
        Some(format!("ssh -i {} -o IdentitiesOnly=yes", shell_quote(key)))
    }
}

/// Clones with the key and HTTPS username of `account` and links the
/// new repository to that account right away. Returns the repository and any
/// warnings about the account.
pub fn clone_as(
    account: &Account,
    url: &str,
    parent: &Path,
    name: &str,
) -> Result<(Repo, Vec<Warning>)> {
    clone_as_with_env(account, url, parent, name, &[])
}

/// Like `clone_as`, with extra environment variables for the clone only
/// (see `git::clone_with_env`).
pub fn clone_as_with_env(
    account: &Account,
    url: &str,
    parent: &Path,
    name: &str,
    env: &[(&str, &str)],
) -> Result<(Repo, Vec<Warning>)> {
    account.validate()?;
    let mut config = Vec::new();
    if let Some(command) = account.ssh_command() {
        config.push(format!("core.sshCommand={command}"));
    }
    if let Some(user) = &account.username {
        config.push(format!("credential.username={user}"));
    }
    let repo = crate::git::clone_with_env(url, parent, name, &config, env)?;
    let warnings = repo.apply_account(account)?;
    Ok((repo, warnings))
}

/// git runs `core.sshCommand` through a shell, so the path must be quoted as one word.
fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The stored profiles.
#[derive(Debug, Clone)]
pub struct AccountStore {
    file: PathBuf,
}

impl AccountStore {
    pub fn at(file: impl Into<PathBuf>) -> AccountStore {
        AccountStore { file: file.into() }
    }

    /// The default location: `TAK_CONFIG` if set, otherwise the user's config directory.
    pub fn default_path() -> Option<PathBuf> {
        let env = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        if let Some(file) = env("TAK_CONFIG") {
            return Some(file);
        }
        let base = env("XDG_CONFIG_HOME")
            .or_else(|| env("APPDATA"))
            .or_else(|| env("HOME").map(|h| h.join(".config")))?;
        Some(base.join("tak").join("accounts"))
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    fn file_arg(&self) -> Result<&str> {
        self.file
            .to_str()
            .ok_or(AccountError::Invalid(Problem::PathNotText))
    }

    pub fn list(&self) -> Result<Vec<Account>> {
        if !self.file.exists() {
            return Ok(Vec::new());
        }
        let out = run_plain(&["config", "--file", self.file_arg()?, "--null", "--list"])?;
        let mut accounts: Vec<Account> = Vec::new();
        // With --null every record is "key\nvalue", terminated by a NUL.
        for record in out.split('\0').filter(|r| !r.is_empty()) {
            let (key, value) = record.split_once('\n').unwrap_or((record, ""));
            let Some(rest) = key.strip_prefix("account.") else {
                continue;
            };
            let Some((id, var)) = rest.rsplit_once('.') else {
                continue;
            };
            let index = match accounts.iter().position(|a| a.id == id) {
                Some(i) => i,
                None => {
                    accounts.push(Account {
                        id: id.to_string(),
                        name: String::new(),
                        email: String::new(),
                        provider: Provider::Other,
                        ssh_key: None,
                        username: None,
                    });
                    accounts.len() - 1
                }
            };
            let account = &mut accounts[index];
            match var {
                "name" => account.name = value.to_string(),
                "email" => account.email = value.to_string(),
                "provider" => account.provider = Provider::parse(value).unwrap_or(Provider::Other),
                "sshkey" => account.ssh_key = Some(PathBuf::from(value)),
                "username" => account.username = Some(value.to_string()),
                _ => {}
            }
        }
        accounts.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(accounts)
    }

    pub fn get(&self, id: &str) -> Result<Account> {
        self.list()?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(|| AccountError::Unknown(id.to_string()))
    }

    /// Adds a profile or overwrites the profile with the same name.
    pub fn save(&self, account: &Account) -> Result<()> {
        account.validate()?;
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = self.file_arg()?;
        let key = |var: &str| format!("account.{}.{var}", account.id);
        let set = |var: &str, value: &str| {
            run_plain(&["config", "--file", file, &key(var), value]).map(drop)
        };
        let unset = |var: &str| {
            absent_on(
                5,
                run_plain(&["config", "--file", file, "--unset", &key(var)]),
            )
            .map(drop)
        };

        set("name", &account.name)?;
        set("email", &account.email)?;
        set("provider", account.provider.as_str())?;
        match account.ssh_key.as_ref().and_then(|k| k.to_str()) {
            Some(k) => set("sshkey", k)?,
            None => unset("sshkey")?,
        }
        match &account.username {
            Some(u) => set("username", u)?,
            None => unset("username")?,
        }
        Ok(())
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        self.get(id)?;
        let section = format!("account.{id}");
        run_plain(&[
            "config",
            "--file",
            self.file_arg()?,
            "--remove-section",
            &section,
        ])?;
        Ok(())
    }
}

/// Name and email git would use for commits in this repository.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Identity {
    pub name: Option<String>,
    pub email: Option<String>,
}

/// Keys Tak sets in the local git config of a repository.
const MARKER: &str = "tak.account";
const MANAGED: [&str; 5] = [
    "user.name",
    "user.email",
    "core.sshCommand",
    "credential.username",
    MARKER,
];

impl Repo {
    fn config_get(&self, scope: &[&str], key: &str) -> Result<Option<String>> {
        let mut args = vec!["config"];
        args.extend_from_slice(scope);
        args.extend_from_slice(&["--get", key]);
        Ok(absent_on(1, self.run(&args))?.map(|v| v.trim_end_matches(['\n', '\r']).to_string()))
    }

    fn config_unset(&self, key: &str) -> Result<()> {
        absent_on(5, self.run(&["config", "--local", "--unset", key]))?;
        Ok(())
    }

    /// Links this repository to an account. Only writes to the local
    /// config of this repository; the global git config is left untouched.
    pub fn apply_account(&self, account: &Account) -> Result<Vec<Warning>> {
        account.validate()?;
        self.run(&["config", "--local", "user.name", &account.name])?;
        self.run(&["config", "--local", "user.email", &account.email])?;
        match account.ssh_command() {
            Some(command) => self
                .run(&["config", "--local", "core.sshCommand", &command])
                .map(drop)?,
            None => self.config_unset("core.sshCommand")?,
        }
        match &account.username {
            Some(user) => self
                .run(&["config", "--local", "credential.username", user])
                .map(drop)?,
            None => self.config_unset("credential.username")?,
        }
        self.run(&["config", "--local", MARKER, &account.id])?;
        Ok(account.warnings())
    }

    /// The name of the account this repository is linked to.
    pub fn account_id(&self) -> Result<Option<String>> {
        self.config_get(&["--local"], MARKER)
    }

    /// Removes the link. Does nothing if Tak did not link this repository,
    /// so settings you made yourself stay in place.
    pub fn clear_account(&self) -> Result<bool> {
        if self.account_id()?.is_none() {
            return Ok(false);
        }
        for key in MANAGED {
            self.config_unset(key)?;
        }
        Ok(true)
    }

    /// The identity git would use here, including what comes from the global config.
    pub fn identity(&self) -> Result<Identity> {
        Ok(Identity {
            name: self.config_get(&[], "user.name")?,
            email: self.config_get(&[], "user.email")?,
        })
    }
}

/// Accounts that match the remote of a repository, based on the provider.
/// `origin` comes first; without a recognisable remote the result is empty.
pub fn suggest<'a>(accounts: &'a [Account], remotes: &[(String, String)]) -> Vec<&'a Account> {
    let url = remotes
        .iter()
        .find(|(name, _)| name == "origin")
        .or_else(|| remotes.first())
        .map(|(_, url)| url.as_str());
    let Some(url) = url else { return Vec::new() };
    let provider = Provider::from_url(url);
    if provider == Provider::Other {
        return Vec::new();
    }
    accounts.iter().filter(|a| a.provider == provider).collect()
}

/// The ids from [`suggest`], but only for a repository that is not linked yet.
pub fn suggested_ids(
    accounts: &[Account],
    linked: Option<&str>,
    remotes: &[(String, String)],
) -> Vec<String> {
    if linked.is_some() {
        return Vec::new();
    }
    suggest(accounts, remotes)
        .iter()
        .map(|a| a.id.clone())
        .collect()
}

/// Which account a repository should be linked to when it is opened. A repository
/// always belongs to an account, so `None` only if it is already linked to an existing
/// account or if there are no accounts.
///
/// Order: the account the user asked for, then the only account that matches the
/// remote, then the active account, and otherwise the first account.
pub fn link_target<'a>(
    accounts: &'a [Account],
    linked: Option<&str>,
    remotes: &[(String, String)],
    requested: Option<&str>,
    active: Option<&str>,
) -> Option<&'a Account> {
    let find = |id: Option<&str>| id.and_then(|id| accounts.iter().find(|a| a.id == id));
    if find(linked).is_some() {
        return None;
    }
    let suggested = suggest(accounts, remotes);
    let only_match = match suggested.as_slice() {
        [one] => Some(*one),
        _ => None,
    };
    find(requested)
        .or(only_match)
        .or_else(|| find(active))
        .or_else(|| accounts.first())
}

#[cfg(test)]
mod tests;
