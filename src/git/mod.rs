//! De git-laag: de enige plek waar `git` wordt uitgevoerd.
//!
//! Elk commando draait zonder shell (argumenten gaan als losse waarden mee),
//! zonder interactieve prompts en met een vaste taal, zodat de uitvoer
//! betrouwbaar te parsen is.

mod branches;
pub mod graph;
mod log;
mod status;
mod write;

pub use branches::{Branch, BranchKind, Tracking};
pub use log::Commit;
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
}

impl Refusal {
    pub fn code(&self) -> &'static str {
        match self {
            Refusal::NoRemote => "no_remote",
            Refusal::DetachedHead => "detached_head",
            Refusal::NoUpstream => "no_upstream",
            Refusal::EmptyMessage => "empty_message",
            Refusal::NothingStaged => "nothing_staged",
            Refusal::UnresolvedConflicts => "unresolved_conflicts",
            Refusal::UnknownBranch(_) => "unknown_branch",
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
            GitError::Refused(Refusal::UnknownBranch(name)) => Some(name.clone()),
            _ => None,
        }
    }
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::Spawn(e) => write!(f, "could not start git: {e}"),
            GitError::Failed { args, code, stderr } => {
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

    fn is_unborn(&self) -> bool {
        self.run(&["rev-parse", "--verify", "--quiet", "HEAD"])
            .is_err()
    }

    pub(crate) fn run(&self, args: &[&str]) -> Result<String> {
        run_in(&self.root, args)
    }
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
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
