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

    // ------------------------------------------------------------- Repository verwijderen

    /// Wat er alleen in deze map staat: lokale wijzigingen, ongepushte commits en stashes.
    pub fn remove_check(&self) -> Result<RemoveCheck> {
        let mut unpushed = Vec::new();
        for b in self
            .branches()?
            .into_iter()
            .filter(|b| b.kind == BranchKind::Local)
        {
            let own = format!("refs/heads/{}", b.name);
            let n = count(&self.run(&["rev-list", "--count", &own, "--not", "--remotes"])?);
            if n > 0 {
                unpushed.push((b.name, n));
            }
        }
        Ok(RemoveCheck {
            changes: self.status()?.changes.len(),
            unpushed,
            stashes: self.stashes()?.len(),
        })
    }

    // ------------------------------------------------------------- Branches

    /// Maakt een branch vanaf `start` (branch, remote branch, HEAD of commit-id), zonder
    /// upstream. Met `checkout` wisselt Tak er meteen naartoe.
    pub fn create_branch(&self, name: &str, start: &str, checkout: bool) -> Result<()> {
        check_branch_name(self, name)?;
        self.check_start(start)?;
        if self.local_branch_exists(name)? {
            return Err(refused(Refusal::BranchExists(name.to_string())));
        }
        self.run(&["branch", "--no-track", name, start])?;
        if checkout {
            self.run(&["switch", "--quiet", name])?;
        }
        Ok(())
    }

    /// Zet een lokale branch op de remote en stelt de upstream in.
    pub fn publish_branch(&self, name: &str) -> Result<String> {
        check_branch_name(self, name)?;
        let remote = self.default_remote_name()?;
        self.run(&["push", "--quiet", "--set-upstream", &remote, name])?;
        Ok(format!("{remote}/{name}"))
    }

    fn default_remote_name(&self) -> Result<String> {
        let remotes = self.remote_urls()?;
        remotes
            .iter()
            .find(|(n, _)| n == "origin")
            .or_else(|| remotes.first())
            .map(|(n, _)| n.clone())
            .ok_or_else(|| refused(Refusal::NoRemote))
    }

    /// Hernoemt een lokale branch. Met `on_remote` krijgt ook de remote de nieuwe naam:
    /// de nieuwe naam wordt gepusht, de oude verwijderd en de upstream bijgewerkt.
    pub fn rename_branch(&self, old: &str, new: &str, on_remote: bool) -> Result<()> {
        if !self.local_branch_exists(old)? {
            return Err(refused(Refusal::UnknownBranch(old.to_string())));
        }
        check_branch_name(self, new)?;
        if self.local_branch_exists(new)? {
            return Err(refused(Refusal::BranchExists(new.to_string())));
        }
        let upstream = self.upstream_parts(old);
        self.run(&["branch", "--move", old, new])?;
        if let (true, Some((remote, remote_name))) = (on_remote, upstream) {
            self.run(&["push", "--quiet", "--set-upstream", &remote, new])?;
            self.run(&["push", "--quiet", &remote, "--delete", &remote_name])?;
        }
        Ok(())
    }

    /// Wat verloren gaat als een branch verwijderd wordt.
    pub fn delete_check(&self, name: &str) -> Result<DeleteCheck> {
        if !self.local_branch_exists(name)? {
            return Err(refused(Refusal::UnknownBranch(name.to_string())));
        }
        let own = format!("refs/heads/{name}");
        // Bij --branches staat het patroon zonder "refs/heads/".
        let exclude = format!("--exclude={name}");
        let only_here = self.log_of(&[&own, "--not", &exclude, "--branches", "--remotes"])?;
        Ok(DeleteCheck {
            only_here,
            is_current: self.status()?.branch.as_deref() == Some(name),
            upstream: self.upstream_of(name),
        })
    }

    /// Verwijdert een lokale branch en geeft de commit terug waar hij stond, zodat hij
    /// terug te zetten is. Met `on_remote` ook de upstream op de remote.
    pub fn delete_branch(&self, name: &str, on_remote: bool) -> Result<String> {
        let check = self.delete_check(name)?;
        if check.is_current {
            return Err(refused(Refusal::CurrentBranch(name.to_string())));
        }
        let tip = self.run(&["rev-parse", &format!("refs/heads/{name}")])?;
        let upstream = self.upstream_parts(name);
        self.run(&["branch", "--delete", "--force", name])?;
        if let (true, Some((remote, remote_name))) = (on_remote, upstream) {
            self.run(&["push", "--quiet", &remote, "--delete", &remote_name])?;
        }
        Ok(tip.trim().to_string())
    }

    /// Verwijdert een branch op de remote, bijvoorbeeld `origin/feature/x`.
    pub fn delete_remote_branch(&self, full: &str) -> Result<()> {
        let branch = self
            .branches()?
            .into_iter()
            .find(|b| b.kind == BranchKind::Remote && b.name == full)
            .ok_or_else(|| refused(Refusal::UnknownBranch(full.to_string())))?;
        let (remote, name) = branch
            .name
            .split_once('/')
            .ok_or_else(|| refused(Refusal::UnknownBranch(full.to_string())))?;
        if !self.remote_urls()?.iter().any(|(n, _)| n == remote) {
            return Err(refused(Refusal::UnknownRemote(remote.to_string())));
        }
        self.run(&["push", "--quiet", remote, "--delete", name])?;
        Ok(())
    }

    // ------------------------------------------------------------- Remotes

    fn remote_exists(&self, name: &str) -> Result<bool> {
        Ok(self.remote_urls()?.iter().any(|(n, _)| n == name))
    }

    fn check_url(url: &str) -> Result<()> {
        if clone_url_allowed(url) {
            Ok(())
        } else {
            Err(refused(Refusal::CloneUrl))
        }
    }

    pub fn add_remote(&self, name: &str, url: &str) -> Result<()> {
        check_remote_name(name)?;
        Self::check_url(url)?;
        if self.remote_exists(name)? {
            return Err(refused(Refusal::RemoteExists(name.to_string())));
        }
        self.run(&["remote", "add", name, url])?;
        Ok(())
    }

    pub fn set_remote_url(&self, name: &str, url: &str) -> Result<()> {
        Self::check_url(url)?;
        if !self.remote_exists(name)? {
            return Err(refused(Refusal::UnknownRemote(name.to_string())));
        }
        self.run(&["remote", "set-url", name, url])?;
        Ok(())
    }

    pub fn rename_remote(&self, old: &str, new: &str) -> Result<()> {
        check_remote_name(new)?;
        if !self.remote_exists(old)? {
            return Err(refused(Refusal::UnknownRemote(old.to_string())));
        }
        if self.remote_exists(new)? {
            return Err(refused(Refusal::RemoteExists(new.to_string())));
        }
        self.run(&["remote", "rename", old, new])?;
        Ok(())
    }

    pub fn remove_remote(&self, name: &str) -> Result<()> {
        if !self.remote_exists(name)? {
            return Err(refused(Refusal::UnknownRemote(name.to_string())));
        }
        self.run(&["remote", "remove", name])?;
        Ok(())
    }

    // ------------------------------------------------------------- Pushen met force

    /// Hoe de huidige branch zich tot zijn upstream verhoudt, en wat een force-push zou overschrijven.
    pub fn push_state(&self) -> Result<PushState> {
        let status = self.status()?;
        if status.branch.is_none() {
            return Err(refused(Refusal::DetachedHead));
        }
        let Some(upstream) = status.upstream else {
            return Ok(PushState {
                ahead: status.ahead,
                behind: 0,
                needs_force: false,
                overwritten: Vec::new(),
                expected: None,
            });
        };
        let expected = self.run(&["rev-parse", &upstream])?.trim().to_string();
        let needs_force = status.ahead > 0 && status.behind > 0;
        let overwritten = if needs_force {
            self.log_of(&[&expected, "--not", "HEAD"])?
        } else {
            Vec::new()
        };
        Ok(PushState {
            ahead: status.ahead,
            behind: status.behind,
            needs_force,
            overwritten,
            expected: Some(expected),
        })
    }

    /// Pusht met force, maar alleen als de remote nog op `expected` staat (de stand die de
    /// gebruiker zag). Heeft iemand anders intussen gepusht, dan weigert git en verandert er niets.
    pub fn push_force_with_lease(&self, expected: &str) -> Result<()> {
        check_rev(expected)?;
        let branch = self.current_branch()?;
        let (remote, remote_name) = self
            .upstream_parts(&branch)
            .ok_or_else(|| refused(Refusal::NoUpstream))?;
        let lease = format!("--force-with-lease=refs/heads/{remote_name}:{expected}");
        let target = format!("HEAD:refs/heads/{remote_name}");
        match self.run(&["push", "--quiet", &lease, &remote, &target]) {
            Err(GitError::Failed { stderr, .. }) if stderr.contains("stale info") => {
                Err(refused(Refusal::LeaseChanged))
            }
            other => other.map(drop),
        }
    }

    // ------------------------------------------------------------- Amend

    /// Het bericht van de laatste commit en of die al gepusht is.
    pub fn last_commit(&self) -> Result<(String, bool)> {
        let message = self.run(&["log", "-1", "--format=%B"])?;
        let pushed = self
            .run(&["merge-base", "--is-ancestor", "HEAD", "@{upstream}"])
            .is_ok();
        Ok((message.trim_end().to_string(), pushed))
    }

    /// Past de laatste commit aan: nieuw bericht en wat er nu gestaged is.
    pub fn amend(&self, message: &str) -> Result<String> {
        if message.trim().is_empty() {
            return Err(refused(Refusal::EmptyMessage));
        }
        if self.status()?.changes.iter().any(|c| c.conflicted) {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        self.run(&["commit", "--quiet", "--amend", "-m", message])?;
        Ok(self.run(&["rev-parse", "HEAD"])?.trim().to_string())
    }

    // ------------------------------------------------------------- Opzijzetten en weggooien

    pub fn stashes(&self) -> Result<Vec<StashEntry>> {
        let out = self.run(&["stash", "list", "--format=%gd%x1f%H%x1f%ct%x1f%gs"])?;
        let mut list = Vec::new();
        for line in out.lines().filter(|l| !l.is_empty()) {
            let f: Vec<&str> = line.splitn(4, '\x1f').collect();
            if f.len() != 4 {
                continue;
            }
            let index = f[0]
                .strip_prefix("stash@{")
                .and_then(|r| r.strip_suffix('}'))
                .and_then(|n| n.parse().ok());
            if let Some(index) = index {
                list.push(StashEntry {
                    index,
                    id: f[1].to_string(),
                    time: f[2].parse().unwrap_or(0),
                    message: f[3].to_string(),
                });
            }
        }
        Ok(list)
    }

    /// `stash@{n}`, maar alleen als die nog naar `id` wijst.
    fn stash_ref(&self, index: usize, id: &str) -> Result<String> {
        check_rev(id)?;
        let name = format!("stash@{{{index}}}");
        let current = self
            .run(&["rev-parse", "--verify", "--quiet", &name])
            .unwrap_or_default();
        if current.trim() != id {
            return Err(refused(Refusal::StashMoved));
        }
        Ok(name)
    }

    /// Zet wijzigingen opzij. Geeft `false` als er niets was.
    pub fn stash_push(&self, message: &str, scope: StashScope) -> Result<bool> {
        let changes = self.status()?.changes;
        if changes.iter().any(|c| c.conflicted) {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        let before = self.stashes()?.len();
        let mut args = vec!["stash", "push", "--quiet"];
        match scope {
            StashScope::All {
                include_untracked,
                keep_index,
            } => {
                if include_untracked {
                    args.push("--include-untracked");
                }
                if keep_index {
                    args.push("--keep-index");
                }
            }
            StashScope::Staged => {
                if !changes.iter().any(|c| c.staged.is_some()) {
                    return Ok(false);
                }
                args.push("--staged");
            }
        }
        let message = message.trim();
        if !message.is_empty() {
            args.extend(["--message", message]);
        }
        self.run(&args)?;
        Ok(self.stashes()?.len() > before)
    }

    /// Zet opzijgezette wijzigingen terug en haalt ze uit de lijst. Bij conflicten
    /// blijven ze in de lijst staan.
    pub fn stash_pop(&self, index: usize, id: &str) -> Result<Outcome> {
        let name = self.stash_ref(index, id)?;
        match self.run(&["stash", "pop", "--quiet", &name]) {
            Ok(_) => Ok(Outcome::Done),
            Err(e) => {
                let conflicts = self.conflicted_files()?;
                if conflicts.is_empty() {
                    Err(e)
                } else {
                    Ok(Outcome::Conflicts(conflicts))
                }
            }
        }
    }

    pub fn stash_drop(&self, index: usize, id: &str) -> Result<()> {
        let name = self.stash_ref(index, id)?;
        self.run(&["stash", "drop", "--quiet", &name])?;
        Ok(())
    }

    /// Gooit de wijzigingen in deze bestanden weg (gestaged en niet gestaged, ook nieuwe
    /// bestanden). Ze gaan eerst naar de opzijgezette wijzigingen, zodat ze terug te halen zijn.
    pub fn discard(&self, paths: &[&str]) -> Result<()> {
        for p in paths {
            check_path(p)?;
        }
        if paths.is_empty() {
            return Err(refused(Refusal::NothingToSave));
        }
        let status = self.status()?;
        if status
            .changes
            .iter()
            .any(|c| c.conflicted && paths.contains(&c.path.as_str()))
        {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        let names: Vec<&str> = paths.iter().take(3).copied().collect();
        let more = if paths.len() > 3 {
            format!(" +{}", paths.len() - 3)
        } else {
            String::new()
        };
        let message = format!("Discarded by Tak: {}{more}", names.join(", "));
        let before = self.stashes()?.len();
        let mut args = vec![
            "--literal-pathspecs",
            "stash",
            "push",
            "--quiet",
            "--include-untracked",
            "--message",
            &message,
            "--",
        ];
        args.extend_from_slice(paths);
        self.run(&args)?;
        if self.stashes()?.len() == before {
            return Err(refused(Refusal::NothingToSave));
        }
        Ok(())
    }

    /// Gooit alle lokale wijzigingen weg, met een kopie bij de opzijgezette wijzigingen.
    pub fn discard_all(&self) -> Result<()> {
        if self.status()?.changes.iter().any(|c| c.conflicted) {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        if !self.stash_push(
            "Discarded by Tak: everything",
            StashScope::All {
                include_untracked: true,
                keep_index: false,
            },
        )? {
            return Err(refused(Refusal::NothingToSave));
        }
        Ok(())
    }

    /// Bewaart de huidige werkmap als opzijgezette wijzigingen zonder iets te veranderen.
    pub(super) fn backup(&self, message: &str) -> Result<()> {
        let id = self.run(&["stash", "create", message])?;
        let id = id.trim();
        if !id.is_empty() {
            self.run(&["stash", "store", "--quiet", "--message", message, id])?;
        }
        Ok(())
    }

    // ------------------------------------------------------------- Reset

    pub fn reset_check(&self, target: &str) -> Result<ResetCheck> {
        check_rev(target)?;
        let range = format!("{target}..HEAD");
        let removed = self.log_of(&[&range])?;
        let pushed = match self.status()?.upstream {
            Some(up) => {
                let total = count(&self.run(&["rev-list", "--count", &range])?);
                let local = count(&self.run(&[
                    "rev-list",
                    "--count",
                    "HEAD",
                    &format!("^{target}"),
                    &format!("^{up}"),
                ])?);
                total.saturating_sub(local)
            }
            None => 0,
        };
        Ok(ResetCheck {
            removed,
            pushed,
            dirty: !self.status()?.changes.is_empty(),
        })
    }

    /// Zet de huidige branch op `target`. Bij een harde reset gaan lokale wijzigingen eerst
    /// naar de opzijgezette wijzigingen.
    pub fn reset(&self, target: &str, mode: ResetMode) -> Result<()> {
        check_rev(target)?;
        self.no_operation()?;
        let flag = match mode {
            ResetMode::Soft => "--soft",
            ResetMode::Mixed => "--mixed",
            ResetMode::Hard => "--hard",
        };
        if mode == ResetMode::Hard && !self.status()?.changes.is_empty() {
            let short: String = target.chars().take(7).collect();
            self.stash_push(
                &format!("Saved by Tak before reset to {short}"),
                StashScope::All {
                    include_untracked: true,
                    keep_index: false,
                },
            )?;
        }
        self.run(&["reset", "--quiet", flag, target])?;
        Ok(())
    }

    // ------------------------------------------------------------- Cherry-pick en revert

    pub(super) fn parents_of(&self, rev: &str) -> Result<Vec<String>> {
        Ok(self
            .run(&["show", "-s", "--format=%P", rev, "--"])?
            .split_whitespace()
            .map(String::from)
            .collect())
    }

    /// Bestanden met conflicten als `rev` op de huidige branch wordt overgenomen (of teruggedraaid).
    pub fn pick_check(&self, rev: &str, revert: bool) -> Result<Vec<String>> {
        check_rev(rev)?;
        let parents = self.parents_of(rev)?;
        let Some(parent) = parents.first() else {
            return Ok(Vec::new());
        };
        let (base, other) = if revert {
            (rev, parent.as_str())
        } else {
            (parent.as_str(), rev)
        };
        let merge_base = format!("--merge-base={base}");
        self.tree_conflicts(&[&merge_base, "HEAD", other])
    }

    fn tree_conflicts(&self, args: &[&str]) -> Result<Vec<String>> {
        Ok(match self.trial_merge_with(args)? {
            super::TrialMerge::Clean { .. } => Vec::new(),
            super::TrialMerge::Conflicts(files) => files,
        })
    }

    pub(super) fn no_operation(&self) -> Result<()> {
        if self.operation()?.is_some() {
            return Err(refused(Refusal::OperationInProgress));
        }
        Ok(())
    }

    /// Voert een actie uit die kan stoppen op conflicten.
    pub(super) fn with_conflicts(&self, args: &[&str]) -> Result<Outcome> {
        match self.run(args) {
            Ok(_) => Ok(Outcome::Done),
            Err(e) => {
                let conflicts = self.conflicted_files()?;
                if conflicts.is_empty() {
                    Err(e)
                } else {
                    Ok(Outcome::Conflicts(conflicts))
                }
            }
        }
    }

    /// Neemt een commit over op de huidige branch. Bij een merge-commit telt de eerste ouder.
    pub fn cherry_pick(&self, rev: &str) -> Result<Outcome> {
        check_rev(rev)?;
        self.no_operation()?;
        let mut args = vec!["-c", "core.editor=true", "cherry-pick"];
        if self.parents_of(rev)?.len() > 1 {
            args.extend(["-m", "1"]);
        }
        args.push(rev);
        self.with_conflicts(&args)
    }

    /// Maakt een commit die `rev` ongedaan maakt.
    pub fn revert(&self, rev: &str) -> Result<Outcome> {
        check_rev(rev)?;
        self.no_operation()?;
        let mut args = vec!["-c", "core.editor=true", "revert", "--no-edit"];
        if self.parents_of(rev)?.len() > 1 {
            args.extend(["-m", "1"]);
        }
        args.push(rev);
        self.with_conflicts(&args)
    }

    // ------------------------------------------------------------- Merge en rebase

    fn check_branch_ref(&self, name: &str) -> Result<()> {
        if self.branches()?.iter().any(|b| b.name == name) {
            Ok(())
        } else {
            Err(refused(Refusal::UnknownBranch(name.to_string())))
        }
    }

    /// Wat mergen of rebasen met `other` zou doen.
    pub fn merge_check(&self, other: &str) -> Result<MergeCheck> {
        self.check_branch_ref(other)?;
        let incoming = count(&self.run(&["rev-list", "--count", &format!("HEAD..{other}")])?);
        let outgoing = count(&self.run(&["rev-list", "--count", &format!("{other}..HEAD")])?);
        let outgoing_pushed = match self.status()?.upstream {
            Some(up) => {
                let local = count(&self.run(&[
                    "rev-list",
                    "--count",
                    "HEAD",
                    &format!("^{other}"),
                    &format!("^{up}"),
                ])?);
                outgoing.saturating_sub(local)
            }
            None => 0,
        };
        let conflicts = if incoming > 0 && outgoing > 0 {
            self.tree_conflicts(&["HEAD", other])?
        } else {
            Vec::new()
        };
        Ok(MergeCheck {
            incoming,
            outgoing,
            outgoing_pushed,
            conflicts,
            dirty: !self.status()?.changes.is_empty(),
            fast_forward: outgoing == 0,
        })
    }

    pub fn merge(&self, other: &str) -> Result<Outcome> {
        self.check_branch_ref(other)?;
        self.no_operation()?;
        self.with_conflicts(&["-c", "core.editor=true", "merge", "--no-edit", other])
    }

    pub fn rebase(&self, onto: &str) -> Result<Outcome> {
        self.check_branch_ref(onto)?;
        self.no_operation()?;
        self.with_conflicts(&["-c", "core.editor=true", "rebase", onto])
    }

    pub(super) fn git_dir(&self) -> Result<std::path::PathBuf> {
        Ok(std::path::PathBuf::from(
            self.run(&["rev-parse", "--absolute-git-dir"])?.trim(),
        ))
    }

    /// De merge, rebase, cherry-pick of revert die loopt, als die er is.
    pub fn operation(&self) -> Result<Option<Operation>> {
        let dir = self.git_dir()?;
        let first_line = |name: &str| {
            std::fs::read_to_string(dir.join(name))
                .ok()
                .and_then(|t| t.lines().next().map(str::to_string))
                .unwrap_or_default()
        };
        let number = |p: &Path| {
            std::fs::read_to_string(p)
                .ok()
                .and_then(|t| t.trim().parse().ok())
        };
        let kind = if dir.join("rebase-merge").is_dir() || dir.join("rebase-apply").is_dir() {
            OperationKind::Rebase
        } else if dir.join("MERGE_HEAD").is_file() {
            OperationKind::Merge
        } else if dir.join("CHERRY_PICK_HEAD").is_file() {
            OperationKind::CherryPick
        } else if dir.join("REVERT_HEAD").is_file() {
            OperationKind::Revert
        } else {
            return Ok(None);
        };
        let step = if kind == OperationKind::Rebase {
            let base = if dir.join("rebase-merge").is_dir() {
                dir.join("rebase-merge")
            } else {
                dir.join("rebase-apply")
            };
            let (now, end) = if base.ends_with("rebase-merge") {
                ("msgnum", "end")
            } else {
                ("next", "last")
            };
            match (number(&base.join(now)), number(&base.join(end))) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            }
        } else {
            None
        };
        Ok(Some(Operation {
            kind,
            conflicts: self.conflicted_files()?,
            step,
            message: first_line("MERGE_MSG"),
        }))
    }

    pub(super) fn conflicted_files(&self) -> Result<Vec<String>> {
        Ok(self
            .status()?
            .changes
            .into_iter()
            .filter(|c| c.conflicted)
            .map(|c| c.path)
            .collect())
    }

    /// Rondt de lopende actie af nadat alle conflicten zijn opgelost. Een rebase kan bij
    /// de volgende commit weer op conflicten stoppen.
    pub fn continue_operation(&self) -> Result<Outcome> {
        let op = self
            .operation()?
            .ok_or_else(|| refused(Refusal::NoOperation))?;
        if !op.conflicts.is_empty() {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        let verb = match op.kind {
            OperationKind::Merge => "merge",
            OperationKind::Rebase => "rebase",
            OperationKind::CherryPick => "cherry-pick",
            OperationKind::Revert => "revert",
        };
        self.with_conflicts(&["-c", "core.editor=true", verb, "--continue"])
    }

    /// Breekt de lopende actie af; alles staat daarna weer zoals ervoor.
    pub fn abort_operation(&self) -> Result<()> {
        let op = self
            .operation()?
            .ok_or_else(|| refused(Refusal::NoOperation))?;
        let verb = match op.kind {
            OperationKind::Merge => "merge",
            OperationKind::Rebase => "rebase",
            OperationKind::CherryPick => "cherry-pick",
            OperationKind::Revert => "revert",
        };
        self.run(&[verb, "--abort"])?;
        Ok(())
    }

    // ------------------------------------------------------------- Conflicten oplossen

    /// Een bestand met conflicten, opgedeeld in gewone tekst en conflictblokken.
    pub fn conflict_file(&self, path: &str) -> Result<ConflictFile> {
        check_path(path)?;
        let stages = self.run(&["--literal-pathspecs", "ls-files", "--unmerged", "--", path])?;
        let has = |n: &str| {
            stages
                .lines()
                .any(|l| l.split_whitespace().nth(2) == Some(n))
        };
        let (has_ours, has_theirs) = (has("2"), has("3"));
        let bytes = std::fs::read(self.root().join(path)).unwrap_or_default();
        let segments = if bytes.iter().take(8000).any(|b| *b == 0) {
            Vec::new()
        } else {
            parse_conflicts(&String::from_utf8_lossy(&bytes))
        };
        let has_conflict = segments
            .iter()
            .any(|s| matches!(s, ConflictSegment::Conflict { .. }));
        Ok(ConflictFile {
            path: path.to_string(),
            segments: if has_conflict { segments } else { Vec::new() },
            has_ours,
            has_theirs,
        })
    }

    /// Lost elk conflictblok op met de gekozen kant, schrijft het bestand en markeert het als opgelost.
    pub fn resolve_blocks(&self, path: &str, choices: &[Side]) -> Result<()> {
        let file = self.conflict_file(path)?;
        let blocks = file
            .segments
            .iter()
            .filter(|s| matches!(s, ConflictSegment::Conflict { .. }))
            .count();
        if blocks == 0 || blocks != choices.len() {
            return Err(refused(Refusal::ConflictChoices));
        }
        let mut out = String::new();
        let mut i = 0;
        for seg in &file.segments {
            match seg {
                ConflictSegment::Text(t) => out.push_str(t),
                ConflictSegment::Conflict { ours, theirs, .. } => {
                    match choices[i] {
                        Side::Ours => out.push_str(ours),
                        Side::Theirs => out.push_str(theirs),
                        Side::Both => {
                            out.push_str(ours);
                            out.push_str(theirs);
                        }
                    }
                    i += 1;
                }
            }
        }
        self.resolve_text(path, &out)
    }

    /// Schrijft de opgeloste inhoud en markeert het bestand als opgelost.
    pub fn resolve_text(&self, path: &str, content: &str) -> Result<()> {
        check_path(path)?;
        std::fs::write(self.root().join(path), content).map_err(GitError::Spawn)?;
        self.run(&["--literal-pathspecs", "add", "--", path])?;
        Ok(())
    }

    /// Kiest voor het hele bestand één kant. Bestaat die kant niet (verwijderd), dan
    /// wordt het bestand verwijderd.
    pub fn resolve_side(&self, path: &str, side: Side) -> Result<()> {
        let file = self.conflict_file(path)?;
        let (flag, exists) = match side {
            Side::Ours => ("--ours", file.has_ours),
            Side::Theirs => ("--theirs", file.has_theirs),
            Side::Both => return Err(refused(Refusal::ConflictChoices)),
        };
        if exists {
            self.run(&["--literal-pathspecs", "checkout", flag, "--", path])?;
            self.run(&["--literal-pathspecs", "add", "--", path])?;
        } else {
            self.run(&["--literal-pathspecs", "rm", "--quiet", "--", path])?;
        }
        Ok(())
    }
}

/// Deelt tekst met conflictmarkeringen op. Regeleinden blijven zoals ze waren.
pub(super) fn parse_conflicts(text: &str) -> Vec<ConflictSegment> {
    #[derive(PartialEq)]
    enum Part {
        Text,
        Ours,
        Base,
        Theirs,
    }
    let mut segments = Vec::new();
    let mut text_buf = String::new();
    let (mut ours, mut base, mut theirs) = (String::new(), None::<String>, String::new());
    let mut ours_label = String::new();
    let mut part = Part::Text;
    let marker = |line: &str, m: &str| {
        let body = line.trim_end_matches(['\n', '\r']);
        body == m || body.starts_with(&format!("{m} "))
    };
    for line in text.split_inclusive('\n') {
        match part {
            Part::Text if marker(line, "<<<<<<<") => {
                if !text_buf.is_empty() {
                    segments.push(ConflictSegment::Text(std::mem::take(&mut text_buf)));
                }
                ours_label = line.trim_end_matches(['\n', '\r'])[7..].trim().to_string();
                part = Part::Ours;
            }
            Part::Text => text_buf.push_str(line),
            Part::Ours if marker(line, "|||||||") => {
                base = Some(String::new());
                part = Part::Base;
            }
            Part::Ours | Part::Base if marker(line, "=======") => part = Part::Theirs,
            Part::Ours => ours.push_str(line),
            Part::Base => base.get_or_insert_with(String::new).push_str(line),
            Part::Theirs if marker(line, ">>>>>>>") => {
                let theirs_label = line.trim_end_matches(['\n', '\r'])[7..].trim().to_string();
                segments.push(ConflictSegment::Conflict {
                    ours: std::mem::take(&mut ours),
                    base: base.take(),
                    theirs: std::mem::take(&mut theirs),
                    ours_label: std::mem::take(&mut ours_label),
                    theirs_label,
                });
                part = Part::Text;
            }
            Part::Theirs => theirs.push_str(line),
        }
    }
    // Een onaf blok (geen afsluitende markering) blijft gewone tekst.
    if part != Part::Text {
        text_buf.push_str(&format!("<<<<<<< {ours_label}\n{ours}"));
        if let Some(b) = base {
            text_buf.push_str(&format!("|||||||\n{b}"));
        }
        if part == Part::Theirs {
            text_buf.push_str(&format!("=======\n{theirs}"));
        }
    }
    if !text_buf.is_empty() {
        segments.push(ConflictSegment::Text(text_buf));
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deelt_conflicten_op() {
        let text = "a\n<<<<<<< HEAD\nmijn\r\n=======\nhun\n>>>>>>> main\nb\n<<<<<<< HEAD\nx\n||||||| basis\no\n=======\ny\n>>>>>>> main\n";
        let s = parse_conflicts(text);
        assert_eq!(s.len(), 4);
        assert_eq!(s[0], ConflictSegment::Text("a\n".into()));
        assert_eq!(
            s[1],
            ConflictSegment::Conflict {
                ours: "mijn\r\n".into(),
                base: None,
                theirs: "hun\n".into(),
                ours_label: "HEAD".into(),
                theirs_label: "main".into()
            }
        );
        assert_eq!(s[2], ConflictSegment::Text("b\n".into()));
        match &s[3] {
            ConflictSegment::Conflict { base, .. } => assert_eq!(base.as_deref(), Some("o\n")),
            _ => panic!(),
        }
        // Zonder markeringen: één stuk tekst. "=======" alleen is geen conflict.
        assert_eq!(
            parse_conflicts("x\n=======\ny\n"),
            vec![ConflictSegment::Text("x\n=======\ny\n".into())]
        );
    }

    #[test]
    fn namen_van_remotes() {
        for ok in ["origin", "upstream", "fork-2", "a.b_c"] {
            assert!(check_remote_name(ok).is_ok(), "{ok}");
        }
        for bad in ["", "-x", ".x", "a b", "a/b", "é"] {
            assert!(check_remote_name(bad).is_err(), "{bad}");
        }
    }
}
