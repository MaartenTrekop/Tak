//! De git-laag: de enige plek waar `git` wordt uitgevoerd.
//!
//! Elk commando draait zonder shell (argumenten gaan als losse waarden mee),
//! zonder interactieve prompts en met een vaste taal, zodat de uitvoer
//! betrouwbaar te parsen is.

mod branches;
mod cleanup;
mod diff;
pub mod graph;
mod inspect;
mod log;
mod manage;
mod patch;
mod refs;
mod status;
mod write;

pub use branches::{Branch, BranchKind, Tracking};
pub use cleanup::{
    CleanupAction, CleanupCommit, CleanupInfo, CleanupPreview, CleanupResult, CleanupStep,
    ResultCommit,
};
pub use diff::{DiffLine, FileDiff, LineKind};
pub use inspect::{
    Blame, BlameCommit, BlameLine, CommitDetails, FileChange, FileCommit, FileStatus, SearchField,
};
pub use log::Commit;
pub use manage::{
    ConflictFile, ConflictSegment, DeleteCheck, MergeCheck, Operation, OperationKind, Outcome,
    PushState, RemoveCheck, ResetCheck, ResetMode, Side, StashEntry, StashScope,
};
pub use refs::TrialMerge;
pub use status::{Change, ChangeKind, Status};
pub use write::PullOutcome;

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug)]
pub enum GitError {
    /// `git` kon niet gestart worden (niet geïnstalleerd of niet in PATH).
    Spawn(std::io::Error),
    /// `git` draaide, maar gaf een foutcode terug.
    Failed {
        args: Vec<String>,
        code: Option<i32>,
        stderr: String,
        /// Wat git op de standaarduitvoer schreef; soms staat daar het eigenlijke antwoord.
        stdout: String,
    },
    /// De uitvoer van `git` had een onverwachte vorm.
    Parse(String),
    /// Tak voert de actie niet uit, bijvoorbeeld committen zonder gestagede bestanden.
    Refused(Refusal),
}

/// Waarom Tak een actie weigert. Elke reden heeft een vaste code, zodat het
/// scherm de melding in de taal van de gebruiker kan tonen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NoRemote,
    DetachedHead,
    NoUpstream,
    EmptyMessage,
    NothingStaged,
    UnresolvedConflicts,
    UnknownBranch(String),
    /// De mapnaam voor een kloon is leeg of bevat tekens die niet mogen.
    CloneName(String),
    /// Op de plek van de kloon staat al iets.
    CloneTarget(String),
    /// Het adres om te klonen is geen https- of ssh-adres.
    CloneUrl,
    /// Geen geldige commit-id.
    BadCommit(String),
    /// Geen pad binnen de werkmap.
    BadPath(String),
    /// Een lege of te lange zoekopdracht.
    BadQuery,
    /// Geen geldige naam voor een branch.
    BadBranchName(String),
    /// Er bestaat al een branch met deze naam.
    BranchExists(String),
    /// De uitgecheckte branch kan niet verwijderd worden.
    CurrentBranch(String),
    /// Geen geldige naam voor een remote.
    BadRemoteName(String),
    /// Er bestaat al een remote met deze naam.
    RemoteExists(String),
    /// Deze remote bestaat niet.
    UnknownRemote(String),
    /// Er loopt geen merge, rebase, cherry-pick of revert.
    NoOperation,
    /// Er loopt al een merge, rebase, cherry-pick of revert.
    OperationInProgress,
    /// Stagen per regel kan niet bij dit bestand (binair, hernoemd of te groot).
    PartialNotPossible(String),
    /// De gekozen regels horen niet bij een wijziging.
    NothingSelected,
    /// De lijst met opzijgezette wijzigingen is veranderd sinds hij getoond werd.
    StashMoved,
    /// Er is niets om op te slaan of weg te gooien.
    NothingToSave,
    /// De keuzes passen niet bij de conflicten in het bestand.
    ConflictChoices,
    /// De upstream is veranderd sinds de controle; eerst opnieuw kijken.
    LeaseChanged,
    /// Er zit een mergecommit tussen de commits die opgeschoond worden.
    MergeInRange,
    /// De eerste commit van de repository kan niet meegenomen worden.
    RootCommit,
    /// De branch is veranderd sinds het plan gemaakt werd.
    PlanStale,
    /// Het plan klopt niet: samenvoegen zonder commit eronder, of commits die ontbreken.
    BadPlan,
    /// Er zijn lokale wijzigingen; eerst committen of opzijzetten.
    LocalChanges,
}

impl Refusal {
    /// Het veranderlijke deel van de melding, bijvoorbeeld de naam van de branch.
    /// Bewust zonder `_`: een nieuwe reden moet hier een keuze krijgen.
    pub fn arg(&self) -> Option<String> {
        match self {
            Refusal::UnknownBranch(value)
            | Refusal::CloneName(value)
            | Refusal::CloneTarget(value)
            | Refusal::BadCommit(value)
            | Refusal::BadPath(value)
            | Refusal::BadBranchName(value)
            | Refusal::BranchExists(value)
            | Refusal::CurrentBranch(value)
            | Refusal::BadRemoteName(value)
            | Refusal::RemoteExists(value)
            | Refusal::UnknownRemote(value)
            | Refusal::PartialNotPossible(value) => Some(value.clone()),
            Refusal::NoRemote
            | Refusal::DetachedHead
            | Refusal::NoUpstream
            | Refusal::EmptyMessage
            | Refusal::NothingStaged
            | Refusal::UnresolvedConflicts
            | Refusal::CloneUrl
            | Refusal::BadQuery
            | Refusal::NoOperation
            | Refusal::OperationInProgress
            | Refusal::NothingSelected
            | Refusal::StashMoved
            | Refusal::NothingToSave
            | Refusal::ConflictChoices
            | Refusal::LeaseChanged
            | Refusal::MergeInRange
            | Refusal::RootCommit
            | Refusal::PlanStale
            | Refusal::BadPlan
            | Refusal::LocalChanges => None,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Refusal::NoRemote => "no_remote",
            Refusal::DetachedHead => "detached_head",
            Refusal::NoUpstream => "no_upstream",
            Refusal::EmptyMessage => "empty_message",
            Refusal::NothingStaged => "nothing_staged",
            Refusal::UnresolvedConflicts => "unresolved_conflicts",
            Refusal::UnknownBranch(_) => "unknown_branch",
            Refusal::CloneName(_) => "clone_name",
            Refusal::CloneTarget(_) => "clone_target",
            Refusal::CloneUrl => "clone_url",
            Refusal::BadCommit(_) => "bad_commit",
            Refusal::BadPath(_) => "bad_path",
            Refusal::BadQuery => "bad_query",
            Refusal::BadBranchName(_) => "bad_branch_name",
            Refusal::BranchExists(_) => "branch_exists",
            Refusal::CurrentBranch(_) => "current_branch",
            Refusal::BadRemoteName(_) => "bad_remote_name",
            Refusal::RemoteExists(_) => "remote_exists",
            Refusal::UnknownRemote(_) => "unknown_remote",
            Refusal::NoOperation => "no_operation",
            Refusal::OperationInProgress => "operation_in_progress",
            Refusal::PartialNotPossible(_) => "partial_not_possible",
            Refusal::NothingSelected => "nothing_selected",
            Refusal::StashMoved => "stash_moved",
            Refusal::NothingToSave => "nothing_to_save",
            Refusal::ConflictChoices => "conflict_choices",
            Refusal::LeaseChanged => "lease_changed",
            Refusal::MergeInRange => "merge_in_range",
            Refusal::RootCommit => "root_commit",
            Refusal::PlanStale => "plan_stale",
            Refusal::BadPlan => "bad_plan",
            Refusal::LocalChanges => "local_changes",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoRemote => write!(f, "this repository has no remote"),
            Refusal::DetachedHead => write!(f, "HEAD is detached; switch to a branch first"),
            Refusal::NoUpstream => write!(f, "this branch has no upstream; push it first"),
            Refusal::EmptyMessage => write!(f, "the commit message is empty"),
            Refusal::NothingStaged => write!(f, "nothing is staged"),
            Refusal::UnresolvedConflicts => {
                write!(f, "there are unresolved conflicts; resolve them first")
            }
            Refusal::UnknownBranch(name) => write!(f, "branch does not exist: {name}"),
            Refusal::CloneName(name) => write!(f, "not a usable folder name: {name}"),
            Refusal::CloneTarget(path) => write!(f, "something already exists at {path}"),
            Refusal::CloneUrl => write!(f, "only https and ssh addresses can be cloned"),
            Refusal::BadCommit(rev) => write!(f, "not a commit id: {rev}"),
            Refusal::BadPath(path) => write!(f, "not a path inside the working tree: {path}"),
            Refusal::BadQuery => write!(f, "the search text is empty or too long"),
            Refusal::BadBranchName(n) => write!(f, "not a valid branch name: {n}"),
            Refusal::BranchExists(n) => write!(f, "a branch with this name already exists: {n}"),
            Refusal::CurrentBranch(n) => {
                write!(f, "{n} is checked out; switch to another branch first")
            }
            Refusal::BadRemoteName(n) => write!(f, "not a valid remote name: {n}"),
            Refusal::RemoteExists(n) => write!(f, "a remote with this name already exists: {n}"),
            Refusal::UnknownRemote(n) => write!(f, "unknown remote: {n}"),
            Refusal::NoOperation => {
                write!(f, "no merge, rebase, cherry-pick or revert is in progress")
            }
            Refusal::OperationInProgress => write!(
                f,
                "a merge, rebase, cherry-pick or revert is in progress; finish or abort it first"
            ),
            Refusal::PartialNotPossible(p) => {
                write!(f, "this file can only be staged as a whole: {p}")
            }
            Refusal::NothingSelected => write!(f, "no changed lines are selected"),
            Refusal::StashMoved => write!(f, "the list of stashes changed; look again"),
            Refusal::NothingToSave => write!(f, "there is nothing to save"),
            Refusal::ConflictChoices => {
                write!(f, "the choices do not match the conflicts in the file")
            }
            Refusal::LeaseChanged => write!(
                f,
                "the branch on the remote changed since the check; look again"
            ),
            Refusal::MergeInRange => write!(f, "there is a merge commit among these commits"),
            Refusal::RootCommit => {
                write!(f, "the first commit of the repository cannot be included")
            }
            Refusal::PlanStale => {
                write!(f, "the branch changed since the plan was made; look again")
            }
            Refusal::BadPlan => write!(f, "the plan does not match the commits"),
            Refusal::LocalChanges => {
                write!(f, "there are local changes; commit or stash them first")
            }
        }
    }
}

impl GitError {
    /// Vaste code van de fout, voor vertaling in het scherm.
    pub fn code(&self) -> &'static str {
        match self {
            GitError::Spawn(_) => "git_missing",
            GitError::Failed { .. } => "git_failed",
            GitError::Parse(_) => "git_parse",
            GitError::Refused(r) => r.code(),
        }
    }

    /// Het veranderlijke deel van de melding, bijvoorbeeld de naam van de branch.
    pub fn arg(&self) -> Option<String> {
        match self {
            GitError::Refused(reason) => reason.arg(),
            GitError::Spawn(_) | GitError::Failed { .. } | GitError::Parse(_) => None,
        }
    }
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::Spawn(e) => write!(f, "could not start git: {e}"),
            GitError::Failed {
                args, code, stderr, ..
            } => {
                let code = code.map_or("none".to_string(), |c| c.to_string());
                write!(
                    f,
                    "git {} failed (exit code {code}): {}",
                    args.join(" "),
                    stderr.trim()
                )
            }
            GitError::Parse(msg) => write!(f, "unexpected output from git: {msg}"),
            GitError::Refused(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for GitError {}

pub type Result<T> = std::result::Result<T, GitError>;

/// Een geopende repository. Bewaart alleen het pad; elke aanroep leest de actuele staat.
#[derive(Debug, Clone)]
pub struct Repo {
    root: PathBuf,
}

impl Repo {
    /// Opent de repository waar `path` in ligt. Faalt als `path` geen git-repository is.
    pub fn open(path: impl AsRef<Path>) -> Result<Repo> {
        let out = run_in(path.as_ref(), &["rev-parse", "--show-toplevel"])?;
        let root = out.trim_end_matches(['\n', '\r']);
        if root.is_empty() {
            return Err(GitError::Parse("empty path from rev-parse".into()));
        }
        Ok(Repo {
            root: PathBuf::from(root),
        })
    }

    /// De hoofdmap van de werkmap.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Lokale wijzigingen plus de stand van de huidige branch.
    pub fn status(&self) -> Result<Status> {
        // --no-optional-locks: lezen op de achtergrond mag een lopend git-commando
        // van de gebruiker niet in de weg zitten.
        let out = self.run(&[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--untracked-files=all",
            "--branch",
            "-z",
        ])?;
        status::parse(&out)
    }

    /// Alle lokale en remote branches.
    pub fn branches(&self) -> Result<Vec<Branch>> {
        let out = self.run(&[
            "for-each-ref",
            branches::FORMAT,
            "refs/heads",
            "refs/remotes",
        ])?;
        branches::parse(&out)
    }

    /// De laatste `limit` commits over alle branches, nieuwste eerst.
    pub fn log(&self, limit: usize) -> Result<Vec<Commit>> {
        let n = format!("-n{limit}");
        let out = self.run(&[
            "log",
            "--date-order",
            log::FORMAT,
            &n,
            "--branches",
            "--remotes",
            "HEAD",
            "--",
        ]);
        match out {
            Ok(out) => log::parse(&out),
            // Een repository zonder commits heeft nog geen HEAD: dat is een lege historie, geen fout.
            Err(GitError::Failed { .. }) if self.is_unborn() => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    /// Remotes met hun URL, bijvoorbeeld `("origin", "git@github.com:naam/repo.git")`.
    pub fn remote_urls(&self) -> Result<Vec<(String, String)>> {
        let out = absent_on(
            1,
            self.run(&["config", "--local", "--get-regexp", r"^remote\..*\.url$"]),
        )?;
        let mut remotes = Vec::new();
        for line in out.unwrap_or_default().lines() {
            let Some((key, url)) = line.split_once(' ') else {
                continue;
            };
            let Some(name) = key
                .strip_prefix("remote.")
                .and_then(|k| k.strip_suffix(".url"))
            else {
                continue;
            };
            remotes.push((name.to_string(), url.to_string()));
        }
        Ok(remotes)
    }

    /// De wijzigingen in één bestand ten opzichte van de laatste commit, gestaged en
    /// niet gestaged samen. Een nieuw bestand dat git nog niet kent, komt als geheel toegevoegd.
    pub fn diff(&self, path: &str) -> Result<FileDiff> {
        // Alleen paden binnen de werkmap: geen absoluut pad en geen stap omhoog.
        let relative = Path::new(path);
        if !relative
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return Ok(FileDiff::default());
        }
        let status = self.status()?;
        let change = status.changes.iter().find(|c| c.path == path);
        let untracked =
            change.is_some_and(|c| c.staged.is_none() && c.unstaged == Some(ChangeKind::Untracked));
        if untracked {
            return Ok(std::fs::read(self.root.join(relative))
                .map(|bytes| diff::from_new_file(&bytes))
                .unwrap_or_default());
        }
        let against = if self.is_unborn() { "--cached" } else { "HEAD" };
        let mut args = vec![
            "--literal-pathspecs",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "-M",
            against,
            "--",
        ];
        // Bij een hernoeming hoort het oude pad erbij, anders lijkt het een nieuw bestand.
        if let Some(original) = change.and_then(|c| c.original_path.as_deref()) {
            args.push(original);
        }
        args.push(path);
        Ok(diff::parse(&self.run(&args)?))
    }

    /// Voert git uit en geeft ook bij een foutcode de uitvoer terug, voor commando's
    /// waarbij de code een antwoord is (bijvoorbeeld "er zijn conflicten").
    pub(crate) fn run_status(&self, args: &[&str]) -> Result<(i32, String)> {
        match self.run(args) {
            Ok(out) => Ok((0, out)),
            Err(GitError::Failed {
                code: Some(code),
                stdout,
                ..
            }) => Ok((code, stdout)),
            Err(e) => Err(e),
        }
    }

    fn is_unborn(&self) -> bool {
        self.run(&["rev-parse", "--verify", "--quiet", "HEAD"])
            .is_err()
    }

    pub(crate) fn run(&self, args: &[&str]) -> Result<String> {
        run_in(&self.root, args)
    }
}

/// Kloont `url` naar de map `name` in `parent` en opent het resultaat.
/// `config` zijn extra instellingen voor het klonen zelf, zoals `core.sshCommand=…`.
/// Alleen https- en ssh-adressen; de mapnaam is één eenvoudig woord en mag nog niet bestaan.
pub fn clone(url: &str, parent: &Path, name: &str, config: &[String]) -> Result<Repo> {
    if !clone_url_allowed(url) {
        return Err(GitError::Refused(Refusal::CloneUrl));
    }
    clone_to(url, parent, name, config)
}

fn clone_url_allowed(url: &str) -> bool {
    if url.starts_with('-') || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if url.starts_with("https://") || url.starts_with("ssh://") {
        return true;
    }
    // scp-vorm: gebruiker@host:pad (zonder schema, met een @ vóór de dubbele punt)
    match url.split_once(':') {
        Some((left, path)) => left.contains('@') && !left.contains('/') && !path.is_empty(),
        None => false,
    }
}

/// Een mapnaam die op elk systeem werkt: letters, cijfers, punt, streepje en liggend streepje,
/// niet beginnend met een punt of streepje en niet eindigend op een punt.
fn clone_name_allowed(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with(['.', '-'])
        && !name.ends_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn clone_to(url: &str, parent: &Path, name: &str, config: &[String]) -> Result<Repo> {
    if !clone_name_allowed(name) {
        return Err(GitError::Refused(Refusal::CloneName(name.to_string())));
    }
    let target = parent.join(name);
    if target.exists() {
        return Err(GitError::Refused(Refusal::CloneTarget(
            target.display().to_string(),
        )));
    }
    let mut args: Vec<&str> = Vec::new();
    for setting in config {
        args.push("-c");
        args.push(setting);
    }
    args.extend(["clone", "--quiet", "--", url, name]);
    run_in(parent, &args)?;
    Repo::open(&target)
}

fn run_in(dir: &Path, args: &[&str]) -> Result<String> {
    run(Some(dir), args)
}

/// Voert git uit zonder repository, bijvoorbeeld voor `git config --file`.
pub(crate) fn run_plain(args: &[&str]) -> Result<String> {
    run(None, args)
}

/// Maakt van "sleutel bestaat niet" (foutcode `code`) een `None` in plaats van een fout.
pub(crate) fn absent_on(code: i32, result: Result<String>) -> Result<Option<String>> {
    match result {
        Ok(out) => Ok(Some(out)),
        Err(GitError::Failed { code: Some(c), .. }) if c == code => Ok(None),
        Err(e) => Err(e),
    }
}

/// Voert git uit in een repository en stuurt `input` naar de standaardinvoer,
/// bijvoorbeeld een patch voor `git apply`.
pub(crate) fn run_input(dir: &Path, args: &[&str], input: &[u8]) -> Result<String> {
    run_env_input(dir, args, &[], input)
}

/// Als `run_input`, met extra omgevingsvariabelen (bijvoorbeeld de auteur voor commit-tree).
pub(crate) fn run_env_input(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    input: &[u8],
) -> Result<String> {
    use std::io::Write;
    let mut command = Command::new("git");
    command.envs(env.iter().copied());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .arg("-C")
        .arg(dir)
        .args(["-c", "core.quotepath=false"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(GitError::Spawn)?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input).map_err(GitError::Spawn)?;
    }
    let output = child.wait_with_output().map_err(GitError::Spawn)?;
    if !output.status.success() {
        return Err(GitError::Failed {
            args: args.iter().map(|a| a.to_string()).collect(),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn run(dir: Option<&Path>, args: &[&str]) -> Result<String> {
    let mut command = Command::new("git");
    // Vanuit een programma met een venster zou Windows voor elke git-aanroep
    // kort een zwart consolevenster tonen. Deze vlag voorkomt dat.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    if let Some(dir) = dir {
        command.arg("-C").arg(dir);
    }
    let output = command
        // Paden met niet-ASCII-tekens ongewijzigd teruggeven in plaats van als \303\251.
        .args(["-c", "core.quotepath=false"])
        .args(args)
        // Nooit op invoer wachten: een leeslaag mag niet blijven hangen op een wachtwoordvraag.
        .env("GIT_TERMINAL_PROMPT", "0")
        // Vaste taal, zodat teksten als "ahead 2, behind 3" niet vertaald worden.
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(GitError::Spawn)?;

    if !output.status.success() {
        return Err(GitError::Failed {
            args: args.iter().map(|a| a.to_string()).collect(),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod clone_tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tak-clone-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn alleen_https_en_ssh() {
        for ok in [
            "https://github.com/o/r.git",
            "ssh://git@github.com/o/r.git",
            "git@github.com:o/r.git",
            "git@ssh.dev.azure.com:v3/org/proj/repo",
        ] {
            assert!(clone_url_allowed(ok), "{ok}");
        }
        for bad in [
            "",
            "file:///etc",
            "/tmp/repo",
            "C:/repo",
            "ext::sh -c touch% /tmp/x",
            "-uhttps://x",
            "https://github.com/o/r .git",
            "http://github.com/o/r",
            "github.com:o/r",
        ] {
            assert!(!clone_url_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn veilige_mapnamen() {
        for ok in ["git-client-rust", "Repo_2", "a.b"] {
            assert!(clone_name_allowed(ok), "{ok}");
        }
        for bad in [
            "", ".", "..", ".git", "-x", "a/b", "a\\b", "a b", "con.", "é",
        ] {
            assert!(!clone_name_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn kloont_en_weigert_een_bestaande_map() {
        let dir = temp("echt");
        let source = dir.join("bron");
        std::fs::create_dir_all(&source).unwrap();
        run_in(&source, &["init", "--quiet", "-b", "main"]).unwrap();
        std::fs::write(source.join("a.txt"), "hallo").unwrap();
        run_in(&source, &["add", "a.txt"]).unwrap();
        run_in(
            &source,
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.invalid",
                "commit",
                "--quiet",
                "-m",
                "eerste",
            ],
        )
        .unwrap();
        let url = source.to_str().unwrap();
        // Een lokaal pad mag niet via de openbare functie.
        assert!(matches!(
            clone(url, &dir, "kopie", &[]),
            Err(GitError::Refused(Refusal::CloneUrl))
        ));
        let repo = clone_to(url, &dir, "kopie", &["core.autocrlf=false".to_string()]).unwrap();
        assert_eq!(
            std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
            "hallo"
        );
        let again = clone_to(url, &dir, "kopie", &[]).unwrap_err();
        assert_eq!(again.code(), "clone_target");
        assert!(again.arg().unwrap().ends_with("kopie"));
        assert_eq!(
            clone_to(url, &dir, "../uit", &[]).unwrap_err().code(),
            "clone_name"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
