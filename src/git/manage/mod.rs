//! Acties die de repository veranderen, met een controle vooraf waar dat kan:
//! branches, remotes, opzijzetten (stash), weggooien, amend, force-push met lease,
//! reset, cherry-pick, revert, merge, rebase en het oplossen van conflicten.
//!
//! Uitgangspunten:
//! - elke naam, commit-id en elk pad wordt gecontroleerd voordat het naar git gaat;
//! - weggooien en een harde reset bewaren eerst een kopie bij de opzijgezette wijzigingen;
//! - force-pushen alleen met een lease op de stand die de gebruiker heeft gezien;
//! - nooit een editor: berichten worden meegegeven of hergebruikt.

use std::path::Path;

use super::inspect::{check_path, check_rev};
use super::{clone_url_allowed, log, BranchKind, Commit, GitError, Refusal, Repo, Result};

fn refused(reason: Refusal) -> GitError {
    GitError::Refused(reason)
}

/// Hoe een actie afliep die conflicten kan geven.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// Er zijn conflicten in deze bestanden; de actie wacht op oplossen, afronden of afbreken.
    Conflicts(Vec<String>),
}

/// Wat er gebeurt als een branch verwijderd wordt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteCheck {
    /// Commits die alleen op deze branch staan (niet op een andere branch of remote).
    pub only_here: Vec<Commit>,
    pub is_current: bool,
    /// De upstream, bijvoorbeeld `origin/feature/x`.
    pub upstream: Option<String>,
}

/// De stand van de huidige branch ten opzichte van zijn upstream, voor het pushen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushState {
    pub ahead: u32,
    pub behind: u32,
    /// Lokaal en remote zijn uiteengelopen: pushen kan alleen met force.
    pub needs_force: bool,
    /// De commits op de remote die bij een force-push verdwijnen.
    pub overwritten: Vec<Commit>,
    /// De stand van de upstream die de gebruiker zag; de lease bij force-pushen.
    pub expected: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

/// Wat een reset weghaalt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetCheck {
    /// Commits die na de reset niet meer op de branch staan.
    pub removed: Vec<Commit>,
    /// Hoeveel daarvan al gepusht zijn (dan is daarna een force-push nodig).
    pub pushed: u32,
    /// Er zijn lokale wijzigingen.
    pub dirty: bool,
}

/// Wat een merge of rebase met een andere branch doet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeCheck {
    /// Commits van de andere branch die er nog niet in zitten.
    pub incoming: u32,
    /// Eigen commits die de andere branch niet heeft (bij rebasen worden die herschreven).
    pub outgoing: u32,
    /// Hoeveel eigen commits al gepusht zijn.
    pub outgoing_pushed: u32,
    /// Bestanden waarin conflicten te verwachten zijn.
    pub conflicts: Vec<String>,
    pub dirty: bool,
    /// Alleen vooruitzetten is genoeg (geen eigen commits).
    pub fast_forward: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

/// Een merge, rebase, cherry-pick of revert die op conflicten wacht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub kind: OperationKind,
    /// Bestanden die nog conflicten hebben.
    pub conflicts: Vec<String>,
    /// Bij een rebase: bij welke commit (1-based) en hoeveel in totaal.
    pub step: Option<(u32, u32)>,
    /// De eerste regel van het bericht dat git klaarzet, bijvoorbeeld "Merge branch 'main'".
    pub message: String,
}

/// Een stuk van een bestand met conflicten: gewone tekst of een conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictSegment {
    Text(String),
    Conflict {
        ours: String,
        base: Option<String>,
        theirs: String,
        ours_label: String,
        theirs_label: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictFile {
    pub path: String,
    /// Leeg als het bestand geen tekstconflict heeft (bijvoorbeeld aan één kant verwijderd).
    pub segments: Vec<ConflictSegment>,
    /// Welke versies bestaan: de eigen (`ours`) en de inkomende (`theirs`).
    pub has_ours: bool,
    pub has_theirs: bool,
}

/// Welke kant van een conflict blijft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
    Both,
}

/// Een opzijgezette set wijzigingen.
/// Wat [`Repo::stash_push`] opzijzet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StashScope {
    /// Alle wijzigingen; de werkmap is daarna schoon. `keep_index` laat het gestagede
    /// ook staan (en bewaart het toch).
    All {
        include_untracked: bool,
        keep_index: bool,
    },
    /// Alleen wat gestaged is (`git stash push --staged`); de rest blijft staan.
    Staged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StashEntry {
    pub index: usize,
    pub id: String,
    pub time: i64,
    /// Bijvoorbeeld "On main: WIP status" of "WIP on main: a41c9e2 …".
    pub message: String,
}

/// Wat er verloren kan gaan als een repository verdwijnt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveCheck {
    /// Aantal bestanden met lokale wijzigingen.
    pub changes: usize,
    /// Per lokale branch het aantal commits dat nergens anders staat.
    pub unpushed: Vec<(String, u32)>,
    /// Aantal opzijgezette wijzigingen.
    pub stashes: usize,
}

/// Een naam voor een branch: geen optie, geen spaties, en goedgekeurd door git zelf.
fn check_branch_name(repo: &Repo, name: &str) -> Result<()> {
    let bad = name.is_empty()
        || name.len() > 200
        || name.starts_with('-')
        || name.chars().any(|c| c.is_whitespace() || c.is_control());
    if bad || repo.run(&["check-ref-format", "--branch", name]).is_err() {
        return Err(refused(Refusal::BadBranchName(name.to_string())));
    }
    Ok(())
}

fn check_remote_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name.len() <= 100
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok {
        Ok(())
    } else {
        Err(refused(Refusal::BadRemoteName(name.to_string())))
    }
}

fn count(out: &str) -> u32 {
    out.trim().parse().unwrap_or(0)
}

mod branches;
mod conflicts;
mod history;
mod merge;
mod push;
mod stash;
#[cfg(test)]
mod tests;

#[cfg(test)]
use conflicts::parse_conflicts;

impl Repo {
    fn log_of(&self, args: &[&str]) -> Result<Vec<Commit>> {
        let mut all = vec!["log", log::FORMAT, "-n200"];
        all.extend_from_slice(args);
        all.push("--");
        log::parse(&self.run(&all)?)
    }

    fn local_branch_exists(&self, name: &str) -> Result<bool> {
        Ok(self
            .branches()?
            .iter()
            .any(|b| b.kind == BranchKind::Local && b.name == name))
    }

    /// Een vertrekpunt: een bestaande branch (lokaal of remote), HEAD of een commit-id.
    fn check_start(&self, start: &str) -> Result<()> {
        if start == "HEAD" || self.branches()?.iter().any(|b| b.name == start) {
            return Ok(());
        }
        check_rev(start)
    }

    fn upstream_of(&self, branch: &str) -> Option<String> {
        self.run(&[
            "rev-parse",
            "--abbrev-ref",
            &format!("{branch}@{{upstream}}"),
        ])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    }

    /// Remote en branchnaam op de remote voor de upstream van een lokale branch.
    fn upstream_parts(&self, branch: &str) -> Option<(String, String)> {
        let remote = self
            .run(&["config", "--get", &format!("branch.{branch}.remote")])
            .ok()?;
        let merge = self
            .run(&["config", "--get", &format!("branch.{branch}.merge")])
            .ok()?;
        let name = merge.trim().strip_prefix("refs/heads/")?.to_string();
        Some((remote.trim().to_string(), name))
    }

    pub(super) fn current_branch(&self) -> Result<String> {
        self.status()?
            .branch
            .ok_or_else(|| refused(Refusal::DetachedHead))
    }
}
