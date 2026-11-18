//! Fouten van de git-laag en de redenen waarom Tak een actie weigert.

use std::fmt;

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
