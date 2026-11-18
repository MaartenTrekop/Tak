//! De git-laag: de enige plek waar `git` wordt uitgevoerd.
//!
//! Elk commando draait zonder shell (argumenten gaan als losse waarden mee),
//! zonder interactieve prompts en met een vaste taal, zodat de uitvoer
//! betrouwbaar te parsen is.

mod branches;
mod cleanup;
mod clone;
mod diff;
mod error;
pub mod graph;
mod inspect;
mod log;
mod manage;
mod patch;
mod refs;
mod run;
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

use std::path::{Path, PathBuf};

pub use clone::clone;
use clone::clone_url_allowed;
pub use error::{GitError, Refusal, Result};
use run::run_in;
pub(crate) use run::{absent_on, run_env_input, run_input, run_plain};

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
