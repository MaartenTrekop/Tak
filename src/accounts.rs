//! Accounts: profielen (werk, persoonlijk) en de koppeling van een repository aan een profiel.
//!
//! Een profiel bevat geen geheimen. Het bevat alleen wie je bent (naam, e-mail) en
//! welke SSH-sleutel of gebruikersnaam erbij hoort. De sleutel zelf blijft bij de
//! SSH-agent en tokens blijven bij git's credential helper.
//!
//! Profielen staan in één bestand in git-config-formaat en worden gelezen en
//! geschreven met `git config --file`, zodat er geen eigen bestandsformaat nodig is.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::git::{absent_on, run_plain, GitError, Repo};

#[derive(Debug)]
pub enum AccountError {
    Git(GitError),
    Io(std::io::Error),
    /// Een veld van het profiel is ongeldig.
    Invalid(Problem),
    /// Er bestaat geen profiel met deze naam.
    Unknown(String),
}

/// Wat er mis is met een profiel. Elke soort heeft een vaste code voor vertaling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// De korte naam bevat andere tekens dan kleine letters, cijfers en streepjes.
    Id,
    /// Een verplicht veld is leeg.
    Empty(&'static str),
    /// Een veld bevat een regeleinde of begint met een streepje.
    ForbiddenChars(&'static str),
    EmailWithoutAt,
    /// Een pad is geen geldige tekst.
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
    /// Vaste code van de fout, voor vertaling in het scherm.
    pub fn code(&self) -> &'static str {
        match self {
            AccountError::Git(e) => e.code(),
            AccountError::Io(_) => "account_file",
            AccountError::Invalid(problem) => problem.code(),
            AccountError::Unknown(_) => "account_unknown",
        }
    }

    /// Het veranderlijke deel van de melding: het veld of de naam van het account.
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

    /// Leidt de provider af uit een remote-URL, in elk van de drie gangbare vormen:
    /// `https://host/pad`, `ssh://git@host/pad` en `git@host:pad`.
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
        // scp-vorm: git@host:pad
        None => url.split_once(':')?.0,
    };
    let host = rest.rsplit_once('@').map_or(rest, |(_, h)| h);
    let host = host.split(':').next()?; // poortnummer weg
    (!host.is_empty()).then_some(host)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Korte naam zoals `werk` of `prive`: kleine letters, cijfers en streepjes.
    pub id: String,
    /// Naam die in commits komt.
    pub name: String,
    /// E-mailadres dat in commits komt.
    pub email: String,
    pub provider: Provider,
    /// Pad naar de private SSH-sleutel van dit account. Alleen het pad; de sleutel wordt niet gelezen.
    pub ssh_key: Option<PathBuf>,
    /// Gebruikersnaam voor HTTPS, zodat de credential helper het juiste account kiest.
    pub username: Option<String>,
}

/// Iets wat niet fout is, maar waarschijnlijk niet gaat werken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// Het sleutelbestand bestaat niet.
    KeyMissing(PathBuf),
    /// Azure DevOps accepteert via SSH alleen RSA-sleutels.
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

/// Waarden gaan als los argument naar git. Regeleinden en een streepje vooraan
/// houden we tegen, zodat een waarde nooit als optie of als tweede regel gelezen wordt.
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

    /// Controleert de sleutel zonder de private sleutel te openen: alleen of het
    /// bestand bestaat en, via het `.pub`-bestand ernaast, van welk type hij is.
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

    /// De waarde voor `core.sshCommand`. `IdentitiesOnly` zorgt dat ssh alleen deze
    /// sleutel aanbiedt, ook als de agent er meer heeft; anders kiest de server
    /// het account van de eerste sleutel die past.
    fn ssh_command(&self) -> Option<String> {
        let key = self.ssh_key.as_ref()?.to_str()?;
        Some(format!("ssh -i {} -o IdentitiesOnly=yes", shell_quote(key)))
    }
}

/// Kloont met de sleutel en de HTTPS-gebruikersnaam van `account` en koppelt de
/// nieuwe repository meteen aan dat account. Geeft de repository en eventuele
/// waarschuwingen over het account terug.
pub fn clone_as(
    account: &Account,
    url: &str,
    parent: &Path,
    name: &str,
) -> Result<(Repo, Vec<Warning>)> {
    account.validate()?;
    let mut config = Vec::new();
    if let Some(command) = account.ssh_command() {
        config.push(format!("core.sshCommand={command}"));
    }
    if let Some(user) = &account.username {
        config.push(format!("credential.username={user}"));
    }
    let repo = crate::git::clone(url, parent, name, &config)?;
    let warnings = repo.apply_account(account)?;
    Ok((repo, warnings))
}

/// git voert `core.sshCommand` uit via een shell, dus het pad moet als één woord gequote zijn.
fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// De opgeslagen profielen.
#[derive(Debug, Clone)]
pub struct AccountStore {
    file: PathBuf,
}

impl AccountStore {
    pub fn at(file: impl Into<PathBuf>) -> AccountStore {
        AccountStore { file: file.into() }
    }

    /// De standaardplek: `TAK_CONFIG` als die gezet is, anders de configuratiemap van de gebruiker.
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
        // Met --null is elk record "sleutel\nwaarde", afgesloten met een NUL.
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

    /// Voegt een profiel toe of overschrijft het profiel met dezelfde naam.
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

/// Naam en e-mail waarmee git in deze repository commits zou maken.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Identity {
    pub name: Option<String>,
    pub email: Option<String>,
}

/// Sleutels die Tak in de lokale git-config van een repository zet.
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

    /// Koppelt deze repository aan een account. Schrijft alleen in de lokale
    /// config van deze repository; de globale git-config blijft onaangeroerd.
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

    /// De naam van het account waaraan deze repository gekoppeld is.
    pub fn account_id(&self) -> Result<Option<String>> {
        self.config_get(&["--local"], MARKER)
    }

    /// Maakt de koppeling ongedaan. Doet niets als Tak deze repository niet gekoppeld heeft,
    /// zodat instellingen die je zelf hebt gezet blijven staan.
    pub fn clear_account(&self) -> Result<bool> {
        if self.account_id()?.is_none() {
            return Ok(false);
        }
        for key in MANAGED {
            self.config_unset(key)?;
        }
        Ok(true)
    }

    /// De identiteit die git hier zou gebruiken, inclusief wat uit de globale config komt.
    pub fn identity(&self) -> Result<Identity> {
        Ok(Identity {
            name: self.config_get(&[], "user.name")?,
            email: self.config_get(&[], "user.email")?,
        })
    }
}

/// Accounts die bij de remote van een repository passen, op basis van de provider.
/// `origin` gaat voor; zonder herkenbare remote is het resultaat leeg.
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

/// De id's uit [`suggest`], maar alleen voor een repository die nog niet gekoppeld is.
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

/// Aan welk account een repository bij het openen gekoppeld moet worden. Een repository
/// hoort altijd bij een account, dus `None` alleen als hij al aan een bestaand account
/// hangt of als er geen accounts zijn.
///
/// Volgorde: het account waar de gebruiker om vroeg, dan het enige account dat bij de
/// remote past, dan het actieve account, en anders het eerste account.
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
mod tests {
    use super::*;

    fn account(id: &str, provider: Provider) -> Account {
        Account {
            id: id.into(),
            name: "Test Persoon".into(),
            email: "test@example.invalid".into(),
            provider,
            ssh_key: None,
            username: None,
        }
    }

    #[test]
    fn herkent_provider_uit_url() {
        assert_eq!(
            Provider::from_url("https://github.com/naam/repo.git"),
            Provider::GitHub
        );
        assert_eq!(
            Provider::from_url("git@github.com:naam/repo.git"),
            Provider::GitHub
        );
        assert_eq!(
            Provider::from_url("ssh://git@github.com:22/naam/repo.git"),
            Provider::GitHub
        );
        assert_eq!(
            Provider::from_url("https://org@dev.azure.com/org/project/_git/repo"),
            Provider::AzureDevOps
        );
        assert_eq!(
            Provider::from_url("git@ssh.dev.azure.com:v3/org/project/repo"),
            Provider::AzureDevOps
        );
        assert_eq!(
            Provider::from_url("https://org.visualstudio.com/project/_git/repo"),
            Provider::AzureDevOps
        );
        assert_eq!(
            Provider::from_url("https://gitlab.com/naam/repo.git"),
            Provider::Other
        );
        // Een host die alleen op github lijkt, telt niet.
        assert_eq!(
            Provider::from_url("https://github.com.example.org/naam/repo.git"),
            Provider::Other
        );
        assert_eq!(Provider::from_url("/lokaal/pad/repo"), Provider::Other);
    }

    #[test]
    fn keurt_ongeldige_velden_af() {
        assert!(account("werk", Provider::GitHub).validate().is_ok());
        assert!(account("Werk", Provider::GitHub).validate().is_err());
        assert!(account("werk plek", Provider::GitHub).validate().is_err());
        assert!(account("-werk", Provider::GitHub).validate().is_err());
        let mut a = account("werk", Provider::GitHub);
        a.email = "geen-apenstaartje".into();
        assert!(a.validate().is_err());
        a.email = "a@b.example\nuser.name=x".into();
        assert!(a.validate().is_err());
        a.email = "a@b.example".into();
        a.name = "--global".into();
        assert!(a.validate().is_err());
    }

    #[test]
    fn quote_het_sleutelpad_voor_de_shell() {
        assert_eq!(
            shell_quote("/home/ik/.ssh/id werk"),
            "'/home/ik/.ssh/id werk'"
        );
        assert_eq!(shell_quote("/pad/o'brien"), r"'/pad/o'\''brien'");
        let mut a = account("werk", Provider::GitHub);
        a.ssh_key = Some("/home/ik/.ssh/id; rm -rf x".into());
        assert_eq!(
            a.ssh_command().unwrap(),
            "ssh -i '/home/ik/.ssh/id; rm -rf x' -o IdentitiesOnly=yes"
        );
    }

    #[test]
    fn stelt_accounts_voor_op_provider() {
        let accounts = vec![
            account("werk", Provider::AzureDevOps),
            account("prive", Provider::GitHub),
        ];
        let remotes = vec![
            (
                "upstream".to_string(),
                "https://dev.azure.com/org/p/_git/r".to_string(),
            ),
            (
                "origin".to_string(),
                "git@github.com:naam/repo.git".to_string(),
            ),
        ];
        let found = suggest(&accounts, &remotes);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "prive");
        assert!(suggest(&accounts, &[]).is_empty());
        assert!(suggest(
            &accounts,
            &[("origin".into(), "https://gitlab.com/x/y".into())]
        )
        .is_empty());
    }
}
